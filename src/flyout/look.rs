//! How the tray menu looks in each theme. The values follow ui/src/themes/*.css.

use crate::panel::Theme;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{PCWSTR, w};

#[derive(Clone, Copy)]
pub struct Font {
    pub family: PCWSTR,
    pub weight: DWRITE_FONT_WEIGHT,
    pub size: f32,
    pub spacing: f32,
}

const fn font(family: PCWSTR, weight: DWRITE_FONT_WEIGHT, size: f32) -> Font {
    Font {
        family,
        weight,
        size,
        spacing: 0.0,
    }
}

/// What is behind everything.
pub enum Scene {
    Plain,
    /// Paper hills with a sun, from the back to the front: top, bottom, edge.
    Hills {
        sun: u32,
        edge: f32,
        hills: [[u32; 3]; 4],
    },
    Lights,
    /// Rays and printed dots.
    Print,
}

/// The card of the device in use.
#[derive(Clone, Copy, PartialEq)]
pub enum Plate {
    DoubleEdge,
    Solid,
    CutOut,
    Foil,
    Paper,
    Ink,
}

/// The line in the middle of the cable.
pub enum Core {
    None,
    Light,
    Stitches,
}

pub struct Look {
    pub files: &'static [&'static [u8]],
    pub name: &'static str,
    pub heading: Font,
    pub title: Font,
    pub label: Font,
    pub small: Font,

    /// The background, from top to bottom.
    pub body: [u32; 3],
    pub scene: Scene,
    pub text: u32,
    pub dim: u32,
    pub sound: u32,
    pub mic: u32,

    pub plate: Plate,
    pub corner: f32,
    /// On the plate: the icon and the name, then "Playing on" (the lane's colour if none).
    pub ink: u32,
    pub words: Option<u32>,
    /// The plate when there is nothing to use.
    pub empty: u32,

    pub cable: f32,
    pub core: Core,
    pub glow: bool,
    /// Drawn under the cable and the branch: colour and how much wider.
    pub under: Option<(u32, f32)>,
    /// The branch to the next device: colour, width, dotted.
    pub branch: (u32, f32, bool),
    /// Its edge: colour, strength, how much wider.
    pub rim: Option<(u32, f32, f32)>,
    /// The light that runs along the cable.
    pub light: u32,
    /// Edge, fill and dot of the start of the cable; none is the lane's colour.
    pub hub: [Option<u32>; 3],

    /// The "else" sign: fill, edge, text, corner.
    pub sign: (Option<u32>, Option<u32>, u32, f32),
    /// The buttons are this colour, very thin.
    pub button: u32,
    /// Under that, for a background that would show through the words.
    pub paper: Option<u32>,
    pub quit: u32,
}

macro_rules! font_file {
    ($name:literal) => {
        include_bytes!(concat!("../../ui/node_modules/@fontsource/", $name)).as_slice()
    };
}

// The same files the settings window uses. The family is the name inside the file, which is
// not always the name on the box.
const OUTFIT: PCWSTR = w!("Outfit Thin");
const OUTFIT_FILES: &[&[u8]] = &[
    font_file!("outfit/files/outfit-latin-600-normal.woff2"),
    font_file!("outfit/files/outfit-latin-700-normal.woff2"),
];
const BRICOLAGE: PCWSTR = w!("Bricolage Grotesque 96pt ExtraBold 14pt");
const BRICOLAGE_FILES: &[&[u8]] = &[
    font_file!("bricolage-grotesque/files/bricolage-grotesque-latin-700-normal.woff2"),
    font_file!("bricolage-grotesque/files/bricolage-grotesque-latin-800-normal.woff2"),
];
const TEKTUR: PCWSTR = w!("Tektur");
const TEKTUR_FILES: &[&[u8]] = &[
    font_file!("tektur/files/tektur-latin-500-normal.woff2"),
    font_file!("tektur/files/tektur-latin-700-normal.woff2"),
];
const SERIF: PCWSTR = w!("Young Serif");
const NUNITO: PCWSTR = w!("Nunito ExtraLight");
const STORY_FILES: &[&[u8]] = &[
    font_file!("young-serif/files/young-serif-latin-400-normal.woff2"),
    font_file!("nunito/files/nunito-latin-800-normal.woff2"),
];

const BANGERS: PCWSTR = w!("Bangers");
const COMIC: PCWSTR = w!("Comic Neue");
const COMIC_FILES: &[&[u8]] = &[
    font_file!("bangers/files/bangers-latin-400-normal.woff2"),
    font_file!("comic-neue/files/comic-neue-latin-700-normal.woff2"),
];

const REGULAR: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_NORMAL;
const MEDIUM: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_MEDIUM;
const SEMI: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_SEMI_BOLD;
const BOLD: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_BOLD;
const HEAVY: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_EXTRA_BOLD;

const DARK: Look = Look {
    files: OUTFIT_FILES,
    name: "Audex",
    heading: font(OUTFIT, BOLD, 17.0),
    title: font(OUTFIT, SEMI, 15.0),
    label: font(OUTFIT, SEMI, 13.0),
    small: font(OUTFIT, SEMI, 11.5),
    body: [0x000000; 3],
    scene: Scene::Plain,
    text: 0xf5f5f7,
    dim: 0x9c9ca7,
    sound: 0xff8a3d,
    mic: 0x45b4ff,
    plate: Plate::DoubleEdge,
    corner: 10.0,
    ink: 0xf5f5f7,
    words: None,
    empty: 0x111114,
    cable: 4.0,
    core: Core::Light,
    glow: true,
    under: None,
    branch: (0x4a4a56, 2.6, true),
    rim: None,
    light: 0xffffff,
    hub: [None, Some(0x000000), None],
    sign: (None, None, 0x9c9ca7, 4.0),
    button: 0xffffff,
    paper: None,
    quit: 0xff8f8f,
};

const LIGHT: Look = Look {
    body: [0xffffff; 3],
    text: 0x17171b,
    dim: 0x5f5f6b,
    sound: 0xcc4f06,
    mic: 0x1767d2,
    plate: Plate::Solid,
    corner: 15.0,
    ink: 0xffffff,
    words: Some(0xffffff),
    empty: 0xf0f0f3,
    cable: 7.0,
    core: Core::None,
    glow: false,
    branch: (0xe3e3e9, 7.0, false),
    hub: [None, Some(0xffffff), None],
    sign: (Some(0xe6e6ec), None, 0x33333b, 8.0),
    button: 0x17171b,
    quit: 0xb3261e,
    ..DARK
};

const CUTOUT: Look = Look {
    files: BRICOLAGE_FILES,
    heading: font(BRICOLAGE, HEAVY, 18.0),
    title: font(BRICOLAGE, HEAVY, 15.5),
    label: font(BRICOLAGE, BOLD, 13.0),
    small: font(BRICOLAGE, BOLD, 11.5),
    body: [0x08080d, 0x0b0a11, 0x0d0c15],
    scene: Scene::Hills {
        sun: 0xff4fd8,
        edge: 0.85,
        hills: [
            [0x1c1b26, 0x13121a, 0xd76de0],
            [0x181721, 0x100f16, 0xae8be8],
            [0x100f17, 0x0a0a0f, 0x5dc8f7],
            [0x08080c, 0x040406, 0x35e6ff],
        ],
    },
    text: 0xf4f1f8,
    dim: 0xbab5c8,
    sound: 0xff4fd8,
    mic: 0x2fd9f5,
    plate: Plate::CutOut,
    corner: 11.0,
    ink: 0x12060f,
    words: Some(0x12060f),
    empty: 0x06060a,
    cable: 6.0,
    core: Core::None,
    glow: false,
    under: Some((0x000000, 5.0)),
    branch: (0x000000, 6.0, false),
    // Thin and light, so a black groove shows on black paper.
    rim: Some((0xffffff, 0.14, 1.6)),
    light: 0x0c0710,
    hub: [Some(0x000000), None, Some(0x000000)],
    sign: (Some(0x1c1a26), None, 0xf4f1f8, 5.0),
    ..DARK
};

const FOIL: Look = Look {
    files: TEKTUR_FILES,
    name: "AUDEX",
    heading: Font {
        spacing: 1.2,
        ..font(TEKTUR, BOLD, 16.0)
    },
    title: font(TEKTUR, BOLD, 14.0),
    label: font(TEKTUR, MEDIUM, 13.0),
    small: font(TEKTUR, MEDIUM, 11.5),
    body: [0x08080c, 0x08080c, 0x07070b],
    scene: Scene::Lights,
    text: 0xf6f6ff,
    dim: 0xb4b8d6,
    sound: 0xff63dc,
    mic: 0x4be3ff,
    plate: Plate::Foil,
    corner: 8.0,
    ink: 0x100c1e,
    words: Some(0x2c2547),
    empty: 0x0c0d15,
    cable: 5.0,
    branch: (0x555a80, 2.6, true),
    light: 0x100c1e,
    hub: [None, Some(0x0a0b12), Some(0xffffff)],
    sign: (Some(0x10111c), Some(0x8f8cff), 0xf6f6ff, 3.0),
    ..DARK
};

const STORYBOOK: Look = Look {
    files: STORY_FILES,
    heading: font(SERIF, REGULAR, 18.0),
    title: font(SERIF, REGULAR, 15.5),
    label: font(NUNITO, HEAVY, 13.0),
    small: font(NUNITO, HEAVY, 11.5),
    body: [0x3b1f5e, 0x8a3f7c, 0xc46a78],
    scene: Scene::Hills {
        sun: 0xffc690,
        edge: 0.24,
        hills: [
            [0x9556a0, 0x673a85, 0xffdeec],
            [0x6d4196, 0x472a72, 0xffdeec],
            [0x4b2f82, 0x2f1e5c, 0xffdeec],
            [0x1f1648, 0x120d30, 0xffdeec],
        ],
    },
    text: 0xfff3e2,
    dim: 0xffe6e4,
    sound: 0xffb861,
    mic: 0x8fe3cf,
    plate: Plate::Paper,
    corner: 7.0,
    ink: 0x3b1c4e,
    words: Some(0x75527f),
    empty: 0x6f4a84,
    cable: 5.5,
    core: Core::Stitches,
    glow: false,
    branch: (0xf1dcec, 1.8, true),
    light: 0xfff6e8,
    hub: [None, Some(0xfff4e2), Some(0x3b1c4e)],
    sign: (Some(0xfff4e2), None, 0x3b1c4e, 3.0),
    ..DARK
};

const COMIC_BOOK: Look = Look {
    files: COMIC_FILES,
    heading: Font {
        spacing: 0.8,
        ..font(BANGERS, REGULAR, 23.0)
    },
    title: Font {
        spacing: 0.5,
        ..font(BANGERS, REGULAR, 18.0)
    },
    label: font(COMIC, BOLD, 13.0),
    small: font(COMIC, BOLD, 12.0),
    body: [0xffd51a; 3],
    scene: Scene::Print,
    text: 0x15120f,
    dim: 0x15120f,
    sound: 0xe8202f,
    mic: 0x0b84dd,
    plate: Plate::Ink,
    corner: 4.0,
    ink: 0xffffff,
    words: Some(0xffffff),
    empty: 0xd9d2c2,
    cable: 6.0,
    core: Core::Light,
    glow: false,
    under: Some((0x15120f, 5.0)),
    branch: (0xffffff, 5.0, false),
    rim: Some((0x15120f, 1.0, 5.0)),
    hub: [Some(0x15120f), Some(0xffffff), None],
    sign: (Some(0xffffff), Some(0x15120f), 0x15120f, 8.0),
    button: 0x15120f,
    paper: Some(0xffffff),
    quit: 0xb00d1b,
    ..DARK
};

pub fn look(theme: Theme) -> &'static Look {
    match theme {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
        Theme::Cutout => &CUTOUT,
        Theme::Foil => &FOIL,
        Theme::Storybook => &STORYBOOK,
        Theme::Comic => &COMIC_BOOK,
    }
}
