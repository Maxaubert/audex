//! What the tray and the settings window say to each other: the status the tray writes,
//! and the changes the window asks for. No Windows calls.

use crate::core::{Entry, Flow, Headset, Row, assign};
use crate::face::{Face, face};
use serde::{Deserialize, Serialize};

/// The settings window's title, which is also how the tray finds it.
pub const TITLE: &str = "Audex settings";
pub const MENU_TITLE: &str = "Audex menu";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Windows uses it now.
    Live,
    /// Takes over if the one in use goes away.
    Next,
    Ready,
    /// Connected, but the headset is on its base or switched off.
    Away,
    /// Not connected.
    Gone,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Item {
    pub key: String,
    pub name: String,
    #[serde(flatten)]
    pub face: Face,
    pub state: State,
    pub ignored: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Lane {
    /// The device Windows uses, also when it is ignored or not in the order.
    pub now: Option<Face>,
    pub items: Vec<Item>,
}

/// How the window and the menu look. The names are also in ui/src/lib/tray.ts.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", from = "String")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    Cutout,
    Foil,
    Storybook,
    Comic,
}

impl From<String> for Theme {
    /// A name from a newer version must not make the whole config unreadable.
    fn from(name: String) -> Self {
        match name.as_str() {
            "light" => Theme::Light,
            "cutout" => Theme::Cutout,
            "foil" => Theme::Foil,
            "storybook" => Theme::Storybook,
            "comic" => Theme::Comic,
            _ => Theme::Dark,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Status {
    pub sound: Lane,
    pub mic: Lane,
    pub autostart: bool,
    #[serde(default)]
    pub theme: Theme,
}

/// A change the user made in the window. Devices are named by key, never by position,
/// because the tray's list can change while the window is being used.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Command {
    /// The window has opened and needs a status.
    Refresh,
    Order {
        flow: Flow,
        keys: Vec<String>,
    },
    Ignore {
        flow: Flow,
        key: String,
        on: bool,
    },
    Forget {
        flow: Flow,
        key: String,
    },
    Autostart {
        on: bool,
    },
    Theme {
        theme: Theme,
    },
}

fn key(entry: &Entry) -> String {
    let first = entry.ids.first().or(entry.names.first());
    first.cloned().unwrap_or_default()
}

fn find(entries: &[Entry], flow: Flow, key: &str) -> Option<usize> {
    let has = |list: &[String]| list.iter().any(|v| v == key);
    entries
        .iter()
        .position(|e| e.flow == flow && (has(&e.ids) || has(&e.names)))
}

/// One flow as the window shows it. `current` is the id of the Windows default.
pub fn lane(entries: &[Entry], rows: &[Row], flow: Flow, current: &str, headset: &Headset) -> Lane {
    let owners = assign(entries, rows);
    let mut items: Vec<Item> = Vec::new();
    for (index, e) in entries.iter().enumerate().filter(|(_, e)| e.flow == flow) {
        let row = owners
            .iter()
            .position(|o| *o == Some(index))
            .map(|n| &rows[n]);
        let state = match row {
            None => State::Gone,
            Some(r) if r.device.id == current => State::Live,
            Some(r) if headset.away() && r.is_a50() => State::Away,
            Some(_) => State::Ready,
        };
        let name = row.map(|r| &r.device.name).or(e.names.first());
        let name = name.map_or("Unknown device", String::as_str);
        items.push(Item {
            key: key(e),
            name: name.to_string(),
            face: face(name, flow == Flow::Mic),
            state,
            ignored: e.ignored,
        });
    }
    let live = items
        .iter()
        .position(|i| i.state == State::Live && !i.ignored);
    if let Some(next) = items
        .iter_mut()
        .skip(live.map_or(0, |i| i + 1))
        .find(|i| i.state == State::Ready && !i.ignored)
    {
        next.state = State::Next;
    }
    let now = rows.iter().find(|r| r.device.id == current);
    let mut now = now.map(|r| (&r.device.name, face(&r.device.name, flow == Flow::Mic)));
    // Two outputs of one sound chip have the same short title: show their full names.
    let titles: Vec<String> = items.iter().map(|i| i.face.title.clone()).collect();
    let shared = |title: &String| titles.iter().filter(|t| *t == title).count() > 1;
    let whole = |face: &mut Face, name: &str| {
        if shared(&face.title) {
            face.title = name.into();
            face.detail.clear();
        }
    };
    for item in &mut items {
        whole(&mut item.face, &item.name);
    }
    if let Some((name, face)) = &mut now {
        whole(face, name);
    }
    Lane {
        now: now.map(|(_, face)| face),
        items,
    }
}

/// Put the ranked devices of a flow in the given order. Devices the window did not know
/// about stay behind the ones it named; ignored ones keep their place.
fn reorder(entries: &mut [Entry], flow: Flow, keys: &[String]) {
    let places: Vec<usize> = (0..entries.len())
        .filter(|&i| entries[i].flow == flow && !entries[i].ignored)
        .collect();
    let named = keys.iter().filter_map(|k| find(entries, flow, k));
    let mut order: Vec<usize> = Vec::new();
    for i in named.chain(places.iter().copied()) {
        if places.contains(&i) && !order.contains(&i) {
            order.push(i);
        }
    }
    let moved: Vec<Entry> = order.iter().map(|&i| entries[i].clone()).collect();
    for (place, entry) in places.into_iter().zip(moved) {
        entries[place] = entry;
    }
}

/// Carry out a change to the list. `rows` are the devices connected now.
pub fn apply(entries: &mut Vec<Entry>, rows: &[Row], command: &Command) {
    match command {
        Command::Order { flow, keys } => reorder(entries, *flow, keys),
        Command::Ignore { flow, key, on } => {
            if let Some(i) = find(entries, *flow, key) {
                entries[i].ignored = *on;
            }
        }
        Command::Forget { flow, key } => {
            // A connected device would only come back at the bottom of the list.
            if let Some(i) = find(entries, *flow, key)
                && !assign(entries, rows).contains(&Some(i))
            {
                entries.remove(i);
            }
        }
        Command::Refresh | Command::Autostart { .. } | Command::Theme { .. } => {}
    }
}

#[cfg(test)]
mod tests;
