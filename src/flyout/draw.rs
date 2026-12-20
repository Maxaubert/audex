//! Draws the tray menu with Direct2D into a bitmap. Sizes are pixels at 100% scaling,
//! measured from the top left corner of the panel.

use crate::face::Face;
use crate::panel::{Lane, State, Status};
use std::collections::HashMap;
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
const SOUND: u32 = 0xff4fd8;
const MIC: u32 = 0x35e6ff;
const TEXT: u32 = 0xe8f6ff;
const DIM: u32 = 0x9fb1c4;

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

const TITLE: Font = Font {
    family: w!("Chakra Petch"),
    weight: DWRITE_FONT_WEIGHT_SEMI_BOLD,
    size: 14.5,
    spacing: 0.0,
};
const HEADING: Font = Font {
    weight: DWRITE_FONT_WEIGHT_BOLD,
    size: 12.5,
    spacing: 1.7,
    ..TITLE
};
const LABEL: Font = Font {
    size: 13.0,
    ..TITLE
};
const MONO: Font = Font {
    family: w!("JetBrains Mono"),
    weight: DWRITE_FONT_WEIGHT_NORMAL,
    size: 10.5,
    spacing: 0.0,
};
const CAPS: Font = Font {
    weight: DWRITE_FONT_WEIGHT_SEMI_BOLD,
    size: 9.0,
    spacing: 1.0,
    ..MONO
};

#[derive(Clone, Copy)]
struct Font {
    family: windows::core::PCWSTR,
    weight: DWRITE_FONT_WEIGHT,
    size: f32,
    spacing: f32,
}

macro_rules! font_file {
    ($name:literal) => {
        include_bytes!(concat!("../../ui/node_modules/@fontsource/", $name)).as_slice()
    };
}

/// The same files the settings window uses.
const FONTS: [&[u8]; 4] = [
    font_file!("chakra-petch/files/chakra-petch-latin-600-normal.woff2"),
    font_file!("chakra-petch/files/chakra-petch-latin-700-normal.woff2"),
    font_file!("jetbrains-mono/files/jetbrains-mono-latin-400-normal.woff2"),
    font_file!("jetbrains-mono/files/jetbrains-mono-latin-600-normal.woff2"),
];

/// Windows can draw these fonts from memory once the web packing is taken off.
fn load_fonts(write: &IDWriteFactory5) -> Result<IDWriteFontCollection1> {
    // SAFETY: the sizes match the buffers; the loader copies the data it is given.
    unsafe {
        let loader = write.CreateInMemoryFontFileLoader()?;
        write.RegisterFontFileLoader(&loader)?;
        let set = write.CreateFontSetBuilder()?;
        for packed in FONTS {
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
    factory: ID2D1Factory,
    target: ID2D1DCRenderTarget,
    write: IDWriteFactory5,
    fonts: IDWriteFontCollection1,
    icons: HashMap<String, ID2D1PathGeometry>,
    line: ID2D1StrokeStyle,
    dots: ID2D1StrokeStyle,
    bitmap: Option<Bitmap>,
    /// The picture without the moving lights. Drawing all of it for every frame took
    /// more than half of a processor core.
    still: Option<(Still, Vec<u32>)>,
}

impl Canvas {
    pub fn new() -> Result<Self> {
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
            let fonts = load_fonts(&write)?;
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
            let paths: HashMap<String, String> =
                serde_json::from_str(include_str!("../../ui/src/lib/icons.json"))
                    .unwrap_or_default();
            let mut icons = HashMap::new();
            for (name, path) in paths {
                icons.insert(name, geometry(&factory, &path)?);
            }
            Ok(Self {
                factory,
                target,
                write,
                fonts,
                icons,
                line,
                dots,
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
        // SAFETY: the device context and its bitmap live longer than this call.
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

    /// The lights that move: along the cable, and around the plate.
    fn lights(&self, view: &View) -> Result<()> {
        let run = (view.time * 1.4).fract();
        for (lane, top) in [&view.status.sound, &view.status.mic]
            .into_iter()
            .zip(LANES)
        {
            if lane.now.is_some() {
                self.disc(
                    40.0 + run * 24.0,
                    top + PLATE / 2.0,
                    2.4,
                    0xffffff,
                    1.0 - run * 0.3,
                )?;
                self.comet(plate(top), view.time)?;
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
        self.backdrop(body)?;

        // SAFETY: drawing calls between BeginDraw and EndDraw, as in all of these methods.
        unsafe {
            // The patch board's holes, as in the settings window.
            for row in 0..((FOOT / 18.0) as i32) {
                for column in 0..16 {
                    let hole = D2D1_ELLIPSE {
                        point: at(17.0 + column as f32 * 18.0, 14.0 + row as f32 * 18.0),
                        radiusX: 1.5,
                        radiusY: 1.5,
                    };
                    self.target.FillEllipse(&hole, &self.brush(0x000000, 0.55)?);
                }
            }
        }

        self.text("AUDIODECK-MINI", HEADING, TEXT, 18.0, 26.0, 160.0)?;
        self.dock(&view.status.headset)?;
        let status = &view.status;
        self.lane(&status.sound, "PLAYING ON", SOUND, LANES[0])?;
        self.lane(&status.mic, "HEARING FROM", MIC, LANES[1])?;

        for button in Button::ALL {
            self.button(button, view)?;
        }
        self.outline(
            rect(0.5, 0.5, WIDTH - 0.5, HEIGHT - 0.5),
            11.5,
            0xffffff,
            0.14,
            1.0,
        )
    }

    fn backdrop(&self, body: D2D_RECT_F) -> Result<()> {
        let stop = |position, rgb| D2D1_GRADIENT_STOP {
            position,
            color: colour(rgb, 1.0),
        };
        let stops = [
            stop(0.0, 0x18212d),
            stop(0.55, 0x0e131a),
            stop(1.0, 0x0a0d13),
        ];
        // SAFETY: see `draw`.
        unsafe {
            let stops = self.target.CreateGradientStopCollection(
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            let down = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: at(0.0, 0.0),
                endPoint: at(0.0, HEIGHT),
            };
            let brush = self.target.CreateLinearGradientBrush(&down, None, &stops)?;
            self.target.FillRoundedRectangle(&round(body, 12.0), &brush);
        }
        Ok(())
    }

    /// The light and words for where the headset is, at the top right.
    fn dock(&self, headset: &str) -> Result<()> {
        let (words, lamp) = match headset {
            "in use" => ("headset lifted", 0x39d98a),
            "docked" => ("on the dock", 0xffb454),
            "off" => ("headset off", 0x6a7788),
            _ => return Ok(()),
        };
        let end = WIDTH - 18.0;
        let width = self.measure(words, MONO)?;
        self.text(words, MONO, DIM, end - width, 26.0, width + 2.0)?;
        self.disc(end - width - 11.0, 26.5, 6.0, lamp, 0.22)?;
        self.disc(end - width - 11.0, 26.5, 3.0, lamp, 1.0)
    }

    /// The device in use on a lit plate, and under it the one that takes over.
    fn lane(&self, lane: &Lane, words: &str, rgb: u32, top: f32) -> Result<()> {
        let (x, middle) = (28.0, top + PLATE / 2.0);
        let plate = plate(top);
        let next = lane
            .items
            .iter()
            .find(|i| i.state == State::Next && !i.ignored);

        let below = top + PLATE + 18.0;
        let branch = format!("M{x} {middle}V{}a8 8 0 0 0 8 8H62", below - 8.0);
        let branch = geometry(&self.factory, &branch)?;
        self.stroke(&branch, 0x05080c, 1.0, 6.0, &self.line)?;
        self.stroke(&branch, 0x4a5d78, 1.0, 2.6, &self.dots)?;

        if let Some(face) = &lane.now {
            let cable = geometry(&self.factory, &format!("M{x} {middle}H64"))?;
            for i in 1..6 {
                self.stroke(&cable, rgb, 0.09, 3.0 + i as f32 * 2.4, &self.line)?;
            }
            self.stroke(&cable, rgb, 1.0, 4.0, &self.line)?;
            self.stroke(&cable, 0xffffff, 0.85, 1.2, &self.line)?;
            for i in 1..9 {
                self.outline(plate, 10.0, rgb, 0.055, i as f32 * 2.4)?;
            }
            self.fill(plate, 10.0, 0x151b24, 1.0)?;
            self.outline(plate, 10.0, rgb, 1.0, 1.5)?;
            self.device(face, words, rgb, top)?;
        } else {
            self.fill(plate, 10.0, 0x0d1117, 1.0)?;
            self.outline(plate, 10.0, 0x2a3542, 1.0, 1.0)?;
            self.text("No device available", LABEL, DIM, 80.0, middle, 190.0)?;
        }
        self.disc(
            x,
            middle,
            9.5,
            if lane.now.is_some() { rgb } else { 0x4a5d78 },
            1.0,
        )?;
        self.disc(x, middle, 7.3, 0x05080c, 1.0)?;
        self.disc(
            x,
            middle,
            3.4,
            if lane.now.is_some() { rgb } else { 0x4a5d78 },
            1.0,
        )?;

        let chip = rect(64.0, below - 8.0, 96.0, below + 8.0);
        self.fill(chip, 4.0, 0x0a0d13, 1.0)?;
        self.outline(chip, 4.0, 0x4a5a70, 1.0, 1.0)?;
        self.text("else", MONO, 0xd5e4f4, 67.4, below, 30.0)?;
        let then = next.map_or("nothing else to use", |i| &i.face.title);
        self.text(then, LABEL, DIM, 104.0, below, WIDTH - 104.0 - 16.0)
    }

    /// A light that runs along the edge of the plate.
    fn comet(&self, area: D2D_RECT_F, time: f32) -> Result<()> {
        // SAFETY: see `draw`.
        unsafe {
            let edge = self
                .factory
                .CreateRoundedRectangleGeometry(&round(area, 10.0))?;
            let length = edge.ComputeLength(None, 0.25)?;
            let head = (time / 2.6).fract() * length;
            let mut from = None;
            for i in 0..=24 {
                let along = (head - i as f32 * 2.2).rem_euclid(length);
                let mut to = Vector2::default();
                edge.ComputePointAtLength(along, None, 0.25, Some(&mut to), None)?;
                if let Some(from) = from {
                    let brush = self.brush(0xffffff, 1.0 - i as f32 / 25.0)?;
                    // Flat ends: round ones overlap and show as beads.
                    self.target.DrawLine(from, to, &brush, 2.0, None);
                }
                from = Some(to);
            }
        }
        Ok(())
    }

    fn device(&self, face: &Face, words: &str, rgb: u32, top: f32) -> Result<()> {
        self.icon(&face.icon, 0xffffff, 75.0, top + 12.0, 26.0)?;
        self.text(words, CAPS, rgb, 112.0, top + 16.0, 160.0)?;
        self.text(
            &face.title,
            TITLE,
            TEXT,
            112.0,
            top + 32.5,
            WIDTH - 112.0 - 26.0,
        )
    }

    fn button(&self, button: Button, view: &View) -> Result<()> {
        let area = button.area();
        let hover = view.hover == Some(button);
        let (words, icon, lit) = match button {
            Button::Settings => ("Settings", "settings", 0xffffff),
            Button::Quit => ("Quit", "quit", 0xff8f8f),
        };
        self.fill(area, 8.0, lit, if hover { 0.13 } else { 0.045 })?;
        self.outline(area, 8.0, lit, if hover { 0.35 } else { 0.1 }, 1.0)?;
        if view.focus == Some(button) {
            self.outline(area, 8.0, 0xffffff, 1.0, 2.0)?;
        }
        let ink = if hover { lit } else { 0xc3d2e2 };
        let width = 16.0 + 8.0 + self.measure(words, LABEL)?;
        let left = (area.left + area.right - width) / 2.0;
        let middle = (area.top + area.bottom) / 2.0;
        self.icon(icon, ink, left, middle - 8.0, 16.0)?;
        self.text(words, LABEL, ink, left + 24.0, middle, 80.0)
    }

    fn brush(&self, rgb: u32, a: f32) -> Result<ID2D1SolidColorBrush> {
        // SAFETY: see `draw`.
        unsafe { self.target.CreateSolidColorBrush(&colour(rgb, a), None) }
    }

    fn fill(&self, area: D2D_RECT_F, radius: f32, rgb: u32, a: f32) -> Result<()> {
        let brush = self.brush(rgb, a)?;
        // SAFETY: see `draw`.
        unsafe {
            self.target
                .FillRoundedRectangle(&round(area, radius), &brush)
        };
        Ok(())
    }

    fn outline(&self, area: D2D_RECT_F, radius: f32, rgb: u32, a: f32, width: f32) -> Result<()> {
        let brush = self.brush(rgb, a)?;
        // SAFETY: see `draw`.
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
        // SAFETY: see `draw`.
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
        // SAFETY: see `draw`.
        unsafe { self.target.DrawGeometry(path, &brush, width, style) };
        Ok(())
    }

    /// Icons are drawn on a 48 pixel grid.
    fn icon(&self, name: &str, rgb: u32, x: f32, y: f32, size: f32) -> Result<()> {
        let Some(path) = self.icons.get(name) else {
            return Ok(());
        };
        let s = size / 48.0;
        // SAFETY: see `draw`.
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
        // SAFETY: see `draw`.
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
                    sink.BeginFigure(p, D2D1_FIGURE_BEGIN_HOLLOW);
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

    /// Draws the menu in a few situations. With AUDIODECK_MENU_IMAGES set to a folder it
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
            headset: "in use".into(),
            ..Default::default()
        };
        let long = "Speakers (A really long device name that cannot possibly fit in here)";
        let docked = Status {
            sound: lane(Some(long), Some(long), false),
            mic: lane(Some("マイク (ワイヤレス)"), None, true),
            headset: "docked".into(),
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
        for (name, view, scale) in views {
            let mut canvas = Canvas::new().unwrap();
            let (_, size) = canvas.paint(&view, scale).unwrap();
            // SAFETY: a 32 bit bitmap of exactly this many pixels.
            let pixels = canvas.bitmap.as_mut().unwrap().pixels();
            if let Ok(folder) = std::env::var("AUDIODECK_MENU_IMAGES") {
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
}
