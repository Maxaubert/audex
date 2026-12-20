//! Draws the tray menu with Direct2D into a bitmap. Sizes are pixels at 100% scaling,
//! measured from the top left corner of the panel.

use super::look::{Core, Font, Look, Plate, Scene, look};
use crate::face::Face;
use crate::panel::{Lane, State, Status, Theme};
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use windows::Win32::Foundation::{RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::core::{Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

pub const WIDTH: f32 = 304.0;
pub const HEIGHT: f32 = 290.0;
/// Room around the panel for its shadow.
pub const MARGIN: f32 = 28.0;

const FOOT: f32 = HEIGHT - 54.0;
const LANES: [f32; 2] = [52.0, 144.0];
const PLATE: f32 = 50.0;
const FOIL: [(f32, u32); 6] = [
    (0.0, 0xff7de4),
    (0.22, 0xb58cff),
    (0.42, 0x6fb6ff),
    (0.58, 0x7af5ee),
    (0.76, 0xb8a0ff),
    (1.0, 0xff9be0),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Settings,
    Quit,
}

impl Button {
    pub const ALL: [Button; 2] = [Button::Settings, Button::Quit];

    fn area(self) -> D2D_RECT_F {
        let (left, right) = match self {
            Button::Settings => (10.0, 184.0),
            Button::Quit => (190.0, WIDTH - 10.0),
        };
        rect(left, FOOT + 9.0, right, HEIGHT - 9.0)
    }

    pub fn holds(self, x: f32, y: f32) -> bool {
        let a = self.area();
        x >= a.left && x < a.right && y >= a.top && y < a.bottom
    }
}

pub struct View {
    pub status: Status,
    pub hover: Option<Button>,
    pub focus: Option<Button>,
    /// Seconds since the menu opened. 0 shows no moving light.
    pub time: f32,
}

/// Everything the picture depends on, apart from the moving lights.
type Still = (Status, Option<Button>, Option<Button>);

impl View {
    pub fn new(status: Status) -> Self {
        Self {
            status,
            hover: None,
            focus: None,
            time: 0.0,
        }
    }
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

/// Where the device in use is shown, for a lane that starts at `top`.
fn plate(top: f32) -> D2D_RECT_F {
    rect(64.0, top, WIDTH - 16.0, top + PLATE)
}

fn round(rect: D2D_RECT_F, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect,
        radiusX: radius,
        radiusY: radius,
    }
}

fn at(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

fn colour(rgb: u32, a: f32) -> D2D1_COLOR_F {
    let part = |shift: u32| ((rgb >> shift) & 0xff) as f32 / 255.0;
    D2D1_COLOR_F {
        r: part(16),
        g: part(8),
        b: part(0),
        a,
    }
}

/// Windows can draw these fonts from memory once the web packing is taken off.
fn load_fonts(write: &IDWriteFactory5, files: &[&[u8]]) -> Result<IDWriteFontCollection1> {
    // SAFETY: the sizes match the buffers; the loader copies the data it is given.
    unsafe {
        let loader = write.CreateInMemoryFontFileLoader()?;
        write.RegisterFontFileLoader(&loader)?;
        let set = write.CreateFontSetBuilder()?;
        for packed in files {
            let stream = write.UnpackFontFile(
                DWRITE_CONTAINER_TYPE_WOFF2,
                packed.as_ptr().cast(),
                packed.len() as u32,
            )?;
            let size = stream.GetFileSize()?;
            let mut start = std::ptr::null_mut();
            let mut context = std::ptr::null_mut();
            stream.ReadFileFragment(&mut start, 0, size, &mut context)?;
            let file = loader.CreateInMemoryFontFileReference(write, start, size as u32, None);
            stream.ReleaseFileFragment(context);
            set.AddFontFile(&file?)?;
        }
        write.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)
    }
}

/// A bitmap in memory that a window can be updated from.
struct Bitmap {
    dc: HDC,
    handle: HBITMAP,
    old: HGDIOBJ,
    size: SIZE,
    bits: *mut u32,
}

impl Bitmap {
    fn new(width: i32, height: i32) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: everything made here is released in drop.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let handle = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
                .inspect_err(|_| _ = DeleteDC(dc))?;
            Ok(Self {
                dc,
                handle,
                old: SelectObject(dc, handle.into()),
                size: SIZE {
                    cx: width,
                    cy: height,
                },
                bits: bits.cast(),
            })
        }
    }
}

impl Bitmap {
    fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: a 32 bit bitmap of exactly this size; the flush ends any drawing on it.
        unsafe {
            _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.size.cx * self.size.cy) as usize)
        }
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: made in `new`, released once.
        unsafe {
            SelectObject(self.dc, self.old);
            _ = DeleteObject(self.handle.into());
            _ = DeleteDC(self.dc);
        }
    }
}

pub struct Canvas {
    look: &'static Look,
    factory: ID2D1Factory,
    target: ID2D1DCRenderTarget,
    write: IDWriteFactory5,
    fonts: IDWriteFontCollection1,
    icons: HashMap<String, ID2D1PathGeometry>,
    line: ID2D1StrokeStyle,
    dots: ID2D1StrokeStyle,
    stitches: ID2D1StrokeStyle,
    bitmap: Option<Bitmap>,
    /// The picture without the moving lights. Drawing all of it for every frame took
    /// more than half of a processor core.
    still: Option<(Still, Vec<u32>)>,
}

impl Canvas {
    pub fn new(theme: Theme) -> Result<Self> {
        let look = look(theme);
        // SAFETY: plain object creation with constant descriptions.
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                // A few small frames: the processor is ready sooner than the graphics card.
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                ..Default::default()
            })?;
            // ClearType needs a solid background, and this one has soft edges.
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let write: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
            let fonts = load_fonts(&write, look.files)?;
            let ends = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                ..Default::default()
            };
            let line = factory.CreateStrokeStyle(&ends, None)?;
            let dotted = D2D1_STROKE_STYLE_PROPERTIES {
                dashStyle: D2D1_DASH_STYLE_CUSTOM,
                ..ends
            };
            let dots = factory.CreateStrokeStyle(&dotted, Some(&[0.0, 2.4]))?;
            let sewn = D2D1_STROKE_STYLE_PROPERTIES {
                dashStyle: D2D1_DASH_STYLE_CUSTOM,
                ..Default::default()
            };
            let stitches = factory.CreateStrokeStyle(&sewn, Some(&[3.0, 3.0]))?;
            let paths: HashMap<String, String> =
                serde_json::from_str(include_str!("../../ui/src/lib/icons.json"))
                    .unwrap_or_default();
            let mut icons = HashMap::new();
            for (name, path) in paths {
                icons.insert(name, geometry(&factory, &path)?);
            }
            Ok(Self {
                look,
                factory,
                target,
                write,
                fonts,
                icons,
                line,
                dots,
                stitches,
                bitmap: None,
                still: None,
            })
        }
    }

    /// Draw the menu. The bitmap stays valid until the next call.
    pub fn paint(&mut self, view: &View, scale: f32) -> Result<(HDC, SIZE)> {
        let side = |v: f32| ((v + 2.0 * MARGIN) * scale).ceil() as i32;
        let mut bitmap = match self.bitmap.take() {
            Some(b) => b,
            None => Bitmap::new(side(WIDTH), side(HEIGHT))?,
        };
        let all = RECT {
            left: 0,
            top: 0,
            right: bitmap.size.cx,
            bottom: bitmap.size.cy,
        };
        let key = (view.status.clone(), view.hover, view.focus);
        if !self.still.as_ref().is_some_and(|(k, _)| *k == key) {
            self.frame(bitmap.dc, &all, scale, || {
                // SAFETY: between BeginDraw and EndDraw.
                unsafe { self.target.Clear(None) };
                self.draw(view)
            })?;
            self.still = Some((key, bitmap.pixels().to_vec()));
        } else if let Some((_, still)) = &self.still {
            bitmap.pixels().copy_from_slice(still);
        }
        if view.time > 0.0 {
            self.frame(bitmap.dc, &all, scale, || self.lights(view))?;
        }
        let out = (bitmap.dc, bitmap.size);
        self.bitmap = Some(bitmap);
        Ok(out)
    }

    fn frame(
        &self,
        dc: HDC,
        all: &RECT,
        scale: f32,
        draw: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        // SAFETY: the device context and its bitmap live longer than this call. Everything
        // that draws is called from here, between BeginDraw and EndDraw.
        unsafe {
            self.target.BindDC(dc, all)?;
            self.target.SetDpi(96.0 * scale, 96.0 * scale);
            self.target.BeginDraw();
            self.target
                .SetTransform(&Matrix3x2::translation(MARGIN, MARGIN));
            let drawn = draw();
            self.target.EndDraw(None, None)?;
            drawn
        }
    }

    /// The light that runs along each cable.
    fn lights(&self, view: &View) -> Result<()> {
        let run = (view.time * 1.4).fract();
        for (lane, top) in [&view.status.sound, &view.status.mic]
            .into_iter()
            .zip(LANES)
        {
            if lane.now.is_some() {
                let x = 40.0 + run * 21.0;
                self.disc(x, top + PLATE / 2.0, 2.2, self.look.light, 1.0)?;
            }
        }
        Ok(())
    }

    fn draw(&self, view: &View) -> Result<()> {
        let body = rect(0.0, 0.0, WIDTH, HEIGHT);
        for i in 0..14 {
            let grow = i as f32;
            let shade = rect(-grow, 8.0 - grow, WIDTH + grow, HEIGHT + 8.0 + grow);
            self.fill(shade, 12.0 + grow, 0x000000, 0.045)?;
        }
        let [top, middle, bottom] = self.look.body;
        let down = (at(0.0, 0.0), at(0.0, HEIGHT));
        let stops = [(0.0, top, 1.0), (0.55, middle, 1.0), (1.0, bottom, 1.0)];
        self.blend(body, 12.0, &stops, down)?;
        self.inside(body, 12.0, || self.scene())?;

        let look = self.look;
        self.text(look.name, look.heading, look.text, 18.0, 26.0, 160.0)?;
        let status = &view.status;
        self.lane(&status.sound, "Playing on", look.sound, LANES[0])?;
        self.lane(&status.mic, "Hearing from", look.mic, LANES[1])?;

        for button in Button::ALL {
            self.button(button, view)?;
        }
        let edge = rect(0.5, 0.5, WIDTH - 0.5, HEIGHT - 0.5);
        self.outline(edge, 11.5, look.button, 0.16, 1.0)
    }

    fn scene(&self) -> Result<()> {
        let all = rect(0.0, 0.0, WIDTH, HEIGHT);
        match &self.look.scene {
            Scene::Plain => Ok(()),
            Scene::Hills { sun, edge, hills } => {
                for i in 0..12 {
                    self.disc(244.0, 52.0, 26.0 + i as f32 * 5.0, *sun, 0.028)?;
                }
                self.disc(244.0, 52.0, 25.0, *sun, 1.0)?;
                for (n, [top, bottom, rim]) in hills.iter().enumerate() {
                    let base = 92.0 + n as f32 * 48.0;
                    let wave = |x: f32| {
                        let turn = n as f32 * 2.1;
                        (x * 0.017 + turn).sin() * 11.0 + (x * 0.041 + turn * 1.7).sin() * 4.5
                    };
                    let mut line = format!("M-4 {}", base + wave(-4.0));
                    for x in (0..=WIDTH as i32 + 8).step_by(4) {
                        line += &format!("L{x} {:.2}", base + wave(x as f32));
                    }
                    let hill = geometry(
                        &self.factory,
                        &format!("{line}L{} {HEIGHT}L-4 {HEIGHT}Z", WIDTH + 8.0),
                    )?;
                    // Its shadow on the paper behind.
                    for i in 1..6 {
                        self.stroke(&hill, 0x05020f, 0.07, i as f32 * 4.0, &self.line)?;
                    }
                    let stops = [(0.0, *top, 1.0), (1.0, *bottom, 1.0)];
                    let brush =
                        self.gradient(&stops, (at(0.0, base - 15.0), at(0.0, base + 70.0)))?;
                    // SAFETY: see `frame`.
                    unsafe { self.target.FillGeometry(&hill, &brush, None) };
                    let line = geometry(&self.factory, &line)?;
                    self.stroke(&line, *rim, *edge, 1.2, &self.line)?;
                }
                Ok(())
            }
            Scene::Print => {
                let sun = at(262.0, -20.0);
                for i in 0..20 {
                    let turn = |n: f32| {
                        let a = (i as f32 + n) * 0.157;
                        (sun.X + a.cos() * 480.0, sun.Y + a.sin() * 480.0)
                    };
                    let ((a, b), (c, d)) = (turn(0.0), turn(0.5));
                    let ray = format!("M{} {}L{a} {b}L{c} {d}Z", sun.X, sun.Y);
                    let ray = geometry(&self.factory, &ray)?;
                    let brush = self.brush(0xffe65c, 1.0)?;
                    // SAFETY: see `frame`.
                    unsafe { self.target.FillGeometry(&ray, &brush, None) };
                }
                // Rows of dots that grow to the bottom, every other row half a step aside.
                for row in 0..36 {
                    let y = row as f32 * 8.5;
                    let size = 1.1 + 2.5 * (y / HEIGHT).powi(2);
                    for n in 0..20 {
                        let x = (n as f32 + 0.5 * (row % 2) as f32) * 17.0;
                        self.disc(x, y, size, 0xfa7a1c, 1.0)?;
                    }
                }
                Ok(())
            }
            Scene::Lights => {
                let bands = [
                    (0.02, 0xff38c7, 0.0),
                    (0.16, 0xb840ff, 0.55),
                    (0.3, 0x2973ff, 0.12),
                    (0.46, 0x2973ff, 0.62),
                    (0.6, 0x1fe6ff, 0.5),
                    (0.74, 0x1fe6ff, 0.0),
                    (0.95, 0xff38c7, 0.7),
                    (1.0, 0xb840ff, 0.6),
                ];
                self.blend(all, 0.0, &bands, (at(0.0, 0.0), at(WIDTH, 70.0)))?;
                let dark = self.look.body[2];
                let fade = [(0.0, dark, 0.0), (0.62, dark, 0.9), (1.0, dark, 1.0)];
                self.blend(all, 0.0, &fade, (at(40.0, 0.0), at(0.0, HEIGHT)))
            }
        }
    }

    /// The device in use on its plate, and under it the one that takes over.
    fn lane(&self, lane: &Lane, words: &str, rgb: u32, top: f32) -> Result<()> {
        let look = self.look;
        let (x, middle) = (28.0, top + PLATE / 2.0);
        let plate = plate(top);
        let next = lane
            .items
            .iter()
            .find(|i| i.state == State::Next && !i.ignored);

        let below = top + PLATE + 18.0;
        let branch = format!("M{x} {middle}V{}a8 8 0 0 0 8 8H62", below - 8.0);
        let branch = geometry(&self.factory, &branch)?;
        let (grey, wide, dotted) = look.branch;
        if let Some((edge, strength, more)) = look.rim {
            self.stroke(&branch, edge, strength, wide + more, &self.line)?;
        }
        let style = if dotted { &self.dots } else { &self.line };
        self.stroke(&branch, grey, 1.0, wide, style)?;

        if let Some(face) = &lane.now {
            let cable = geometry(&self.factory, &format!("M{x} {middle}H64"))?;
            if look.glow {
                for i in 1..6 {
                    self.stroke(&cable, rgb, 0.09, 3.0 + i as f32 * 2.4, &self.line)?;
                }
            }
            if let Some((under, more)) = look.under {
                self.stroke(&cable, under, 1.0, look.cable + more, &self.line)?;
            }
            self.stroke(&cable, rgb, 1.0, look.cable, &self.line)?;
            match look.core {
                Core::None => {}
                Core::Light => self.stroke(&cable, 0xffffff, 0.85, 1.2, &self.line)?,
                Core::Stitches => self.stroke(&cable, 0x4a2f3f, 0.7, 1.4, &self.stitches)?,
            }
            self.plate(plate, rgb)?;
            self.device(face, words, rgb, top)?;
        } else {
            self.fill(plate, look.corner, look.empty, 1.0)?;
            self.outline(plate, look.corner, look.button, 0.18, 1.0)?;
            self.text(
                "No device available",
                look.label,
                look.dim,
                80.0,
                middle,
                190.0,
            )?;
        }
        let rgb = if lane.now.is_some() { rgb } else { 0x777785 };
        for (size, part) in [9.5, 7.0, 3.4].into_iter().zip(look.hub) {
            self.disc(x, middle, size, part.unwrap_or(rgb), 1.0)?;
        }

        let (fill, edge, ink, corner) = look.sign;
        let wide = self.measure("else", look.small)?;
        let sign = rect(64.0, below - 8.0, 64.0 + wide + 12.0, below + 8.0);
        if let Some(fill) = fill {
            self.fill(sign, corner, fill, 1.0)?;
        }
        if let Some(edge) = edge {
            self.outline(sign, corner, edge, 1.0, 1.0)?;
        }
        self.text("else", look.small, ink, 70.0, below, 40.0)?;
        let then = next.map_or("nothing else to use", |i| &i.face.title);
        let left = sign.right + 8.0;
        self.text(then, look.label, look.dim, left, below, WIDTH - left - 16.0)
    }

    fn plate(&self, area: D2D_RECT_F, rgb: u32) -> Result<()> {
        let corner = self.look.corner;
        let grown = |by: f32| {
            rect(
                area.left - by,
                area.top - by,
                area.right + by,
                area.bottom + by,
            )
        };
        let down = (at(0.0, area.top), at(0.0, area.bottom));
        if self.look.glow {
            for i in 1..9 {
                let light = grown(if self.look.plate == Plate::DoubleEdge {
                    4.0
                } else {
                    0.0
                });
                self.outline(light, corner + 2.0, rgb, 0.05, i as f32 * 2.4)?;
            }
        }
        match self.look.plate {
            Plate::DoubleEdge => {
                self.fill(grown(4.0), corner + 4.0, self.look.body[0], 1.0)?;
                self.outline(grown(4.5), corner + 4.5, rgb, 0.6, 1.0)?;
                self.fill(area, corner, 0x050507, 1.0)?;
                self.outline(area, corner, rgb, 1.0, 1.6)
            }
            Plate::Solid => self.fill(area, corner, rgb, 1.0),
            Plate::Ink => {
                let shade = rect(
                    area.left - 1.0,
                    area.top + 1.0,
                    area.right + 6.0,
                    area.bottom + 6.0,
                );
                self.fill(shade, corner + 1.0, 0x15120f, 1.0)?;
                self.fill(grown(2.5), corner + 2.5, 0x15120f, 1.0)?;
                self.fill(area, corner, rgb, 1.0)
            }
            Plate::CutOut => {
                // The paper around the hole: lit below, its shadow falls in from above.
                let lit = rect(area.left, area.top, area.right, area.bottom + 1.2);
                self.fill(lit, corner, 0xffffff, 0.28)?;
                self.fill(area, corner, rgb, 1.0)?;
                let shade = [
                    (0.0, 0, 0.75),
                    (0.1, 0, 0.42),
                    (0.26, 0, 0.14),
                    (0.5, 0, 0.0),
                ];
                self.blend(area, corner, &shade, down)
            }
            Plate::Foil => {
                let stops = FOIL.map(|(place, rgb)| (place, rgb, 1.0));
                let across = (
                    at(area.left, area.top),
                    at(area.right, area.top + (area.right - area.left) * 0.47),
                );
                self.blend(area, corner, &stops, across)?;
                self.inside(area, corner, || {
                    let mut x = area.left - 24.0;
                    let brush = self.brush(0xffffff, 0.24)?;
                    while x < area.right {
                        let (from, to) = (at(x, area.bottom), at(x + 24.0, area.top));
                        // SAFETY: see `frame`.
                        unsafe { self.target.DrawLine(from, to, &brush, 2.0, None) };
                        x += 10.0;
                    }
                    Ok(())
                })
            }
            Plate::Paper => {
                for i in 0..6 {
                    let by = i as f32;
                    let shade = rect(
                        area.left - by,
                        area.top + 5.0 - by,
                        area.right + by,
                        area.bottom + 5.0 + by,
                    );
                    self.fill(shade, corner + by, 0x1c0b35, 0.09)?;
                }
                self.fill(grown(2.5), corner + 2.5, rgb, 1.0)?;
                self.blend(
                    area,
                    corner,
                    &[(0.0, 0xfff4e2, 1.0), (1.0, 0xf6dfc4, 1.0)],
                    down,
                )
            }
        }
    }

    fn device(&self, face: &Face, words: &str, rgb: u32, top: f32) -> Result<()> {
        let look = self.look;
        let over = look.words.unwrap_or(rgb);
        self.icon(&face.icon, look.ink, 75.0, top + 12.0, 26.0)?;
        self.text(words, look.small, over, 112.0, top + 16.0, 160.0)?;
        let room = WIDTH - 112.0 - 26.0;
        self.text(&face.title, look.title, look.ink, 112.0, top + 32.5, room)
    }

    fn button(&self, button: Button, view: &View) -> Result<()> {
        let area = button.area();
        let hover = view.hover == Some(button);
        let (words, icon, lit) = match button {
            Button::Settings => ("Settings", "settings", self.look.button),
            Button::Quit => ("Quit", "quit", self.look.quit),
        };
        let edge = if let Some(paper) = self.look.paper {
            self.fill(area, 8.0, paper, 1.0)?;
            1.0
        } else if hover {
            0.35
        } else {
            0.1
        };
        self.fill(area, 8.0, lit, if hover { 0.2 } else { 0.07 })?;
        self.outline(area, 8.0, lit, edge, 1.0)?;
        if view.focus == Some(button) {
            self.outline(area, 8.0, self.look.button, 1.0, 2.0)?;
        }
        let ink = if hover { lit } else { self.look.text };
        let width = 16.0 + 8.0 + self.measure(words, self.look.label)?;
        let left = (area.left + area.right - width) / 2.0;
        let middle = (area.top + area.bottom) / 2.0;
        self.icon(icon, ink, left, middle - 8.0, 16.0)?;
        self.text(words, self.look.label, ink, left + 24.0, middle, 80.0)
    }

    fn brush(&self, rgb: u32, a: f32) -> Result<ID2D1SolidColorBrush> {
        // SAFETY: see `frame`.
        unsafe { self.target.CreateSolidColorBrush(&colour(rgb, a), None) }
    }

    /// A brush that goes over the given colours: place from 0 to 1, colour, strength.
    fn gradient(
        &self,
        stops: &[(f32, u32, f32)],
        (from, to): (Vector2, Vector2),
    ) -> Result<ID2D1LinearGradientBrush> {
        let stops: Vec<D2D1_GRADIENT_STOP> = stops
            .iter()
            .map(|&(position, rgb, a)| D2D1_GRADIENT_STOP {
                position,
                color: colour(rgb, a),
            })
            .collect();
        let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: from,
            endPoint: to,
        };
        // SAFETY: see `frame`.
        unsafe {
            let stops = self.target.CreateGradientStopCollection(
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            self.target.CreateLinearGradientBrush(&line, None, &stops)
        }
    }

    fn blend(
        &self,
        area: D2D_RECT_F,
        radius: f32,
        stops: &[(f32, u32, f32)],
        line: (Vector2, Vector2),
    ) -> Result<()> {
        let brush = self.gradient(stops, line)?;
        // SAFETY: see `frame`.
        unsafe {
            self.target
                .FillRoundedRectangle(&round(area, radius), &brush)
        };
        Ok(())
    }

    /// Draw only inside a shape with round corners.
    fn inside(
        &self,
        area: D2D_RECT_F,
        radius: f32,
        draw: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        // SAFETY: see `frame`. The mask is released after the layer has been taken off.
        unsafe {
            let shape = self
                .factory
                .CreateRoundedRectangleGeometry(&round(area, radius))?;
            let mut layer = D2D1_LAYER_PARAMETERS {
                contentBounds: area,
                geometricMask: ManuallyDrop::new(Some(shape.cast()?)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                ..Default::default()
            };
            self.target.PushLayer(&layer, None);
            let drawn = draw();
            self.target.PopLayer();
            ManuallyDrop::drop(&mut layer.geometricMask);
            drawn
        }
    }

    fn fill(&self, area: D2D_RECT_F, radius: f32, rgb: u32, a: f32) -> Result<()> {
        let brush = self.brush(rgb, a)?;
        // SAFETY: see `frame`.
        unsafe {
            self.target
                .FillRoundedRectangle(&round(area, radius), &brush)
        };
        Ok(())
    }

    fn outline(&self, area: D2D_RECT_F, radius: f32, rgb: u32, a: f32, width: f32) -> Result<()> {
        let brush = self.brush(rgb, a)?;
        // SAFETY: see `frame`.
        unsafe {
            self.target
                .DrawRoundedRectangle(&round(area, radius), &brush, width, None)
        };
        Ok(())
    }

    fn disc(&self, x: f32, y: f32, radius: f32, rgb: u32, a: f32) -> Result<()> {
        let disc = D2D1_ELLIPSE {
            point: at(x, y),
            radiusX: radius,
            radiusY: radius,
        };
        let brush = self.brush(rgb, a)?;
        // SAFETY: see `frame`.
        unsafe { self.target.FillEllipse(&disc, &brush) };
        Ok(())
    }

    fn stroke(
        &self,
        path: &ID2D1PathGeometry,
        rgb: u32,
        a: f32,
        width: f32,
        style: &ID2D1StrokeStyle,
    ) -> Result<()> {
        let brush = self.brush(rgb, a)?;
        // SAFETY: see `frame`.
        unsafe { self.target.DrawGeometry(path, &brush, width, style) };
        Ok(())
    }

    /// Icons are drawn on a 48 pixel grid.
    fn icon(&self, name: &str, rgb: u32, x: f32, y: f32, size: f32) -> Result<()> {
        let Some(path) = self.icons.get(name) else {
            return Ok(());
        };
        let s = size / 48.0;
        // SAFETY: see `frame`.
        unsafe {
            let mut before = Matrix3x2::default();
            self.target.GetTransform(&mut before);
            self.target.SetTransform(&Matrix3x2 {
                M11: s,
                M22: s,
                M31: MARGIN + x,
                M32: MARGIN + y,
                ..Default::default()
            });
            // Small icons need a slightly heavier line to stay clear.
            let drawn = self.stroke(
                path,
                rgb,
                1.0,
                if size < 20.0 { 4.2 } else { 2.8 },
                &self.line,
            );
            self.target.SetTransform(&before);
            drawn
        }
    }

    fn layout(&self, words: &str, font: Font, width: f32) -> Result<IDWriteTextLayout> {
        let text: Vec<u16> = words.encode_utf16().collect();
        // SAFETY: the strings are terminated constants; the layout copies the text.
        unsafe {
            let format = self.write.CreateTextFormat(
                font.family,
                &self.fonts,
                font.weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                font.size,
                w!("en"),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let dots = self.write.CreateEllipsisTrimmingSign(&format)?;
            let trim = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                ..Default::default()
            };
            format.SetTrimming(&trim, &dots)?;
            let layout = self.write.CreateTextLayout(&text, &format, width, 100.0)?;
            if font.spacing != 0.0 {
                layout.cast::<IDWriteTextLayout1>()?.SetCharacterSpacing(
                    0.0,
                    font.spacing,
                    0.0,
                    DWRITE_TEXT_RANGE {
                        startPosition: 0,
                        length: text.len() as u32,
                    },
                )?;
            }
            Ok(layout)
        }
    }

    fn measure(&self, words: &str, font: Font) -> Result<f32> {
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: fills the structure.
        unsafe { self.layout(words, font, 1000.0)?.GetMetrics(&mut metrics)? };
        Ok(metrics.widthIncludingTrailingWhitespace)
    }

    /// One line of text, centred on `middle` from top to bottom, cut with "…" at `width`.
    fn text(
        &self,
        words: &str,
        font: Font,
        rgb: u32,
        x: f32,
        middle: f32,
        width: f32,
    ) -> Result<()> {
        let layout = self.layout(words, font, width)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        let brush = self.brush(rgb, 1.0)?;
        // SAFETY: see `frame`.
        unsafe {
            layout.GetMetrics(&mut metrics)?;
            self.target.DrawTextLayout(
                at(x, middle - metrics.height / 2.0),
                &layout,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
        }
        Ok(())
    }
}

/// Split an SVG path into commands with their numbers.
fn commands(path: &str) -> Vec<(char, Vec<f32>)> {
    let mut out: Vec<(char, Vec<f32>)> = Vec::new();
    let mut number = String::new();
    let end = |number: &mut String, out: &mut Vec<(char, Vec<f32>)>| {
        if let (Ok(n), Some((_, list))) = (number.parse(), out.last_mut()) {
            list.push(n);
        }
        number.clear();
    };
    for c in path.chars() {
        let splits = match c {
            '-' => !number.is_empty(),
            '.' => number.contains('.'),
            _ => !c.is_ascii_digit(),
        };
        if splits {
            end(&mut number, &mut out);
        }
        if c.is_ascii_alphabetic() {
            out.push((c, Vec::new()));
        } else if c.is_ascii_digit() || c == '-' || c == '.' {
            number.push(c);
        }
    }
    end(&mut number, &mut out);
    out
}

/// Turn the part of SVG path language our icons use (M L H V C A Z, both cases) into a shape.
fn geometry(factory: &ID2D1Factory, path: &str) -> Result<ID2D1PathGeometry> {
    // SAFETY: the sink is used in the order Direct2D asks for: begin, add, end, close.
    unsafe {
        let shape = factory.CreatePathGeometry()?;
        let sink = shape.Open()?;
        let (mut p, mut first, mut open) = (at(0.0, 0.0), at(0.0, 0.0), false);
        for (name, n) in commands(path) {
            let origin = if name.is_ascii_lowercase() {
                p
            } else {
                at(0.0, 0.0)
            };
            let to = |x: f32, y: f32| at(origin.X + x, origin.Y + y);
            let kind = name.to_ascii_uppercase();
            let each = match kind {
                'H' | 'V' => 1,
                'C' => 6,
                'A' => 7,
                _ => 2,
            };
            if kind == 'Z' && open {
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                (p, open) = (first, false);
            }
            for n in n.chunks_exact(each) {
                if kind == 'M' {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    p = to(n[0], n[1]);
                    first = p;
                    sink.BeginFigure(p, D2D1_FIGURE_BEGIN_FILLED);
                    open = true;
                    continue;
                }
                match kind {
                    'H' => p.X = origin.X + n[0],
                    'V' => p.Y = origin.Y + n[0],
                    'C' => p = to(n[4], n[5]),
                    'A' => p = to(n[5], n[6]),
                    _ => p = to(n[0], n[1]),
                }
                match kind {
                    'C' => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: to(n[0], n[1]),
                        point2: to(n[2], n[3]),
                        point3: p,
                    }),
                    'A' => sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: p,
                        size: D2D_SIZE_F {
                            width: n[0],
                            height: n[1],
                        },
                        rotationAngle: n[2],
                        sweepDirection: if n[4] != 0.0 {
                            D2D1_SWEEP_DIRECTION_CLOCKWISE
                        } else {
                            D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                        },
                        arcSize: if n[3] != 0.0 {
                            D2D1_ARC_SIZE_LARGE
                        } else {
                            D2D1_ARC_SIZE_SMALL
                        },
                    }),
                    _ => sink.AddLine(p),
                }
            }
        }
        if open {
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        sink.Close()?;
        Ok(shape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::face::face;
    use crate::panel::Item;

    #[test]
    fn splits_paths_the_way_svg_does() {
        assert_eq!(
            commands("M10.5 27a4.5 4.5 0 0 1-9 0z"),
            [
                ('M', vec![10.5, 27.0]),
                ('a', vec![4.5, 4.5, 0.0, 0.0, 1.0, -9.0, 0.0]),
                ('z', vec![])
            ]
        );
    }

    fn lane(now: Option<&str>, next: Option<&str>, mic: bool) -> Lane {
        Lane {
            now: now.map(|n| face(n, mic)),
            items: next
                .map(|n| Item {
                    key: n.into(),
                    name: n.into(),
                    face: face(n, mic),
                    state: State::Next,
                    ignored: false,
                })
                .into_iter()
                .collect(),
        }
    }

    /// Draws the menu in a few situations. With AUDEX_MENU_IMAGES set to a folder it
    /// also saves the pictures there, to look at.
    #[test]
    fn draws_every_situation() {
        let used = Status {
            sound: lane(
                Some("Headphones (2- A50 Game)"),
                Some("LG (NVIDIA High Definition Audio)"),
                false,
            ),
            mic: lane(
                Some("Headset Microphone (2- A50 Mic)"),
                Some("Microphone (DJI MIC MINI)"),
                true,
            ),
            ..Default::default()
        };
        let long = "Speakers (A really long device name that cannot possibly fit in here)";
        let docked = Status {
            sound: lane(Some(long), Some(long), false),
            mic: lane(Some("マイク (ワイヤレス)"), None, true),
            ..Default::default()
        };
        let mut hover = View::new(docked);
        (hover.hover, hover.focus) = (Some(Button::Quit), Some(Button::Settings));
        let mut moving = View::new(used.clone());
        moving.time = 0.4;
        let views = [
            ("used", moving, 2.25),
            ("hover", hover, 2.25),
            ("empty", View::new(Status::default()), 2.25),
            ("small", View::new(used), 1.0),
        ];
        for theme in [
            Theme::Dark,
            Theme::Light,
            Theme::Cutout,
            Theme::Foil,
            Theme::Storybook,
            Theme::Comic,
        ] {
            for (name, view, scale) in &views {
                draws(theme, &format!("{theme:?}-{name}"), view, *scale);
            }
        }
    }

    fn draws(theme: Theme, name: &str, view: &View, scale: f32) {
        let mut canvas = Canvas::new(theme).unwrap();
        // Windows takes another font without a word when a name is wrong.
        let look = canvas.look;
        for font in [look.heading, look.title, look.label, look.small] {
            let (mut place, mut found) = (0, Default::default());
            // SAFETY: fills the two values.
            unsafe {
                let family = font.family;
                canvas
                    .fonts
                    .FindFamilyName(family, &mut place, &mut found)
                    .unwrap();
                assert!(found.as_bool(), "{name}: {}", family.display());
            }
        }
        let (_, size) = canvas.paint(view, scale).unwrap();
        // SAFETY: a 32 bit bitmap of exactly this many pixels.
        let pixels = canvas.bitmap.as_mut().unwrap().pixels();
        if let Ok(folder) = std::env::var("AUDEX_MENU_IMAGES") {
            let mut file = b"BM".to_vec();
            for n in [54 + pixels.len() as u32 * 4, 0, 54, 40] {
                file.extend(n.to_le_bytes());
            }
            file.extend(size.cx.to_le_bytes());
            file.extend((-size.cy).to_le_bytes());
            file.extend([1, 0, 32, 0]);
            file.extend([0; 24]);
            file.extend(pixels.iter().flat_map(|p| p.to_le_bytes()));
            std::fs::write(format!("{folder}/{name}.bmp"), file).unwrap();
        }
        let middle = pixels[(size.cy / 2 * size.cx + size.cx / 2) as usize];
        assert_eq!(middle >> 24, 0xff, "{name}: the panel must be solid");
        assert_eq!(pixels[0] >> 24, 0, "{name}: the corner must be clear");
    }
}
