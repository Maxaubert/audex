//! How a device is shown: a short title, the rest of its name, and an icon.

use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Face {
    pub title: String,
    pub detail: String,
    /// A name in ui/src/lib/icons.json.
    pub icon: String,
}

/// Words Windows puts before the parentheses that do not tell devices apart.
const GENERIC: [&str; 11] = [
    "",
    "headphone",
    "headphones",
    "speaker",
    "speakers",
    "microphone",
    "headset",
    "headset earphone",
    "headset microphone",
    "line",
    "line in",
];

/// "Headphones (2- A50 Game)" becomes "A50 Game" and "Headphones".
fn split(name: &str) -> (&str, &str) {
    let Some((before, inside)) = name
        .strip_suffix(')')
        .and_then(|n| n.split_once('('))
        .map(|(b, i)| (b.trim(), i))
    else {
        return (name, "");
    };
    // The "2- " Windows adds when it sees the same hardware again.
    let digits = inside.trim_start_matches(|c: char| c.is_ascii_digit());
    let inside = match digits.strip_prefix("- ") {
        Some(rest) if digits.len() < inside.len() => rest,
        _ => inside,
    };
    if GENERIC.contains(&before.to_lowercase().as_str()) && !inside.is_empty() {
        (inside, before)
    } else {
        (before, inside)
    }
}

/// Windows does not say what a device looks like, so the name has to do.
fn icon(name: &str, mic: bool) -> &'static str {
    let name = name.to_lowercase();
    let part = |list: &[&str]| list.iter().any(|w| name.contains(w));
    let word = |list: &[&str]| {
        name.split(|c: char| !c.is_alphanumeric())
            .any(|w| list.contains(&w))
    };
    if mic {
        return if word(&["dji", "rode", "lavalier"]) {
            "clip"
        } else {
            "mic"
        };
    }
    if part(&["airpods", "buds"]) {
        "buds"
    } else if part(&["nvidia", "amd high definition", "display", "monitor"])
        || word(&["tv", "hdmi"])
    {
        "tv"
    } else if part(&["headphone", "headset", "earphone"])
        || word(&["arctis", "a50", "oculus", "quest"])
    {
        "headset"
    } else {
        "speaker"
    }
}

pub fn face(name: &str, mic: bool) -> Face {
    let (title, detail) = split(name);
    Face {
        title: title.into(),
        detail: detail.into(),
        icon: icon(name, mic).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_the_part_that_tells_devices_apart_first() {
        for (name, title, detail) in [
            ("Headphones (2- A50 Game)", "A50 Game", "Headphones"),
            (
                "LG (NVIDIA High Definition Audio)",
                "LG",
                "NVIDIA High Definition Audio",
            ),
            (
                "Headset Microphone (2- A50 Mic)",
                "A50 Mic",
                "Headset Microphone",
            ),
            ("Speakers (3D Audio)", "3D Audio", "Speakers"),
            ("Speakers ()", "Speakers", ""),
            ("Plain", "Plain", ""),
        ] {
            assert_eq!(split(name), (title, detail), "{name}");
        }
    }

    #[test]
    fn picks_an_icon_that_exists() {
        let icons = include_str!("../ui/src/lib/icons.json");
        for (name, mic, want) in [
            ("Apple (My AirPods Pro - Find My)", false, "buds"),
            ("LG (NVIDIA High Definition Audio)", false, "tv"),
            ("Headphones (2- A50 Game)", false, "headset"),
            ("Speakers (Steam Streaming Speakers)", false, "speaker"),
            ("Microphone (DJI MIC MINI)", true, "clip"),
            ("Headset Microphone (2- A50 Mic)", true, "mic"),
        ] {
            assert_eq!(icon(name, mic), want, "{name}");
            assert!(icons.contains(&format!("\"{want}\"")));
        }
    }
}
