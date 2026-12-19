//! The rules, with no Windows calls: which device wins, and what the headset says.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const A50_USB: &str = "vid_046d&pid_0b1c";

/// How long the loop guard stands down, and the window it counts reverts in.
/// The message type 0x12 value seen when the headset is docked or switched off.
const POWER_OFF: u8 = 5;
pub const GUARD_MS: u64 = 60_000;
const GUARD_REVERTS: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Flow {
    Output,
    Mic,
}

/// One active Windows audio endpoint.
#[derive(Clone, Debug)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub flow: Flow,
    /// PKEY_AudioEndpoint_Association: names the adapter the endpoint hangs off.
    pub adapter: String,
}

/// What the user sees: one row per device, with a headset's Voice output folded in.
#[derive(Clone, Debug)]
pub struct Row {
    pub device: Device,
    pub voice: Option<String>,
}

/// ("vid_xxxx&pid_xxxx", instance) for a USB adapter interface.
pub fn usb_parts(adapter: &str) -> Option<(String, String)> {
    let a = adapter.to_ascii_lowercase();
    let rest = &a[a.find("usb\\")? + 4..];
    let (ids, tail) = rest.split_once("\\")?;
    let (usb, _interface) = ids.split_once("&mi_")?;
    let (instance, _) = tail.rsplit_once('&')?;
    Some((usb.to_string(), instance.to_string()))
}

fn has_word(name: &str, word: &str) -> bool {
    name.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w == word)
}

/// Fold a headset's Voice (or Chat) output into the Game output of the same USB device.
pub fn fold(devices: Vec<Device>) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut voices: Vec<Device> = Vec::new();
    for d in devices {
        let voice =
            d.flow == Flow::Output && (has_word(&d.name, "voice") || has_word(&d.name, "chat"));
        if voice && usb_parts(&d.adapter).is_some() {
            voices.push(d);
        } else {
            rows.push(Row {
                device: d,
                voice: None,
            });
        }
    }
    for v in voices {
        let key = usb_parts(&v.adapter);
        let game = rows.iter_mut().find(|r| {
            r.device.flow == Flow::Output
                && r.voice.is_none()
                && has_word(&r.device.name, "game")
                && usb_parts(&r.device.adapter) == key
        });
        match game {
            Some(row) => row.voice = Some(v.id),
            None => rows.push(Row {
                device: v,
                voice: None,
            }),
        }
    }
    rows
}

/// Name without the "2- " Windows adds when it sees the same hardware again.
pub fn name_key(name: &str) -> String {
    let lower = name.to_lowercase();
    let Some(open) = lower.find('(') else {
        return lower;
    };
    let (head, inside) = lower.split_at(open + 1);
    let trimmed = inside.trim_start_matches(|c: char| c.is_ascii_digit());
    match trimmed.strip_prefix("- ") {
        Some(rest) if trimmed.len() < inside.len() => format!("{head}{rest}"),
        _ => lower,
    }
}

/// One ranked device. Windows changes ids and names, so it remembers several of each.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub flow: Flow,
    pub names: Vec<String>,
    #[serde(default)]
    pub ids: Vec<String>,
    #[serde(default)]
    pub ignored: bool,
}

impl Entry {
    fn has_name(&self, name: &str) -> bool {
        let key = name_key(name);
        self.names.iter().any(|n| name_key(n) == key)
    }
}

/// The entry that stands for each row: by id first, then by name. A name never gives a
/// second connected device to an entry that already has one, so twins stay apart.
pub fn assign(entries: &[Entry], rows: &[Row]) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = rows
        .iter()
        .map(|r| {
            entries
                .iter()
                .position(|e| e.flow == r.device.flow && e.ids.contains(&r.device.id))
        })
        .collect();
    let mut taken: Vec<usize> = out.iter().flatten().copied().collect();
    for (slot, row) in out.iter_mut().zip(rows) {
        if slot.is_some() {
            continue;
        }
        let d = &row.device;
        *slot = (0..entries.len()).find(|&i| {
            entries[i].flow == d.flow && entries[i].has_name(&d.name) && !taken.contains(&i)
        });
        taken.extend(*slot);
    }
    out
}

/// Put the current defaults first, so devices new to the list start below them.
pub fn defaults_first(rows: &mut [Row], defaults: &[String]) {
    rows.sort_by_key(|r| !defaults.contains(&r.device.id));
}

fn remember(list: &mut Vec<String>, value: &str, keep: usize) -> bool {
    if list.iter().any(|v| v == value) {
        return false;
    }
    list.insert(0, value.to_string());
    list.truncate(keep);
    true
}

/// Add new devices at the bottom and record new ids and names. True when anything changed.
pub fn sync(entries: &mut Vec<Entry>, rows: &[Row]) -> bool {
    let mut changed = false;
    for (n, row) in rows.iter().enumerate() {
        let d = &row.device;
        match assign(entries, rows)[n] {
            Some(i) => {
                changed |= remember(&mut entries[i].ids, &d.id, 8);
                changed |= remember(&mut entries[i].names, &d.name, 4);
            }
            None => {
                entries.push(Entry {
                    flow: d.flow,
                    names: vec![d.name.clone()],
                    ids: vec![d.id.clone()],
                    ignored: false,
                });
                changed = true;
            }
        }
    }
    changed
}

/// The highest ranked device that can be used now.
pub fn target<'a>(
    entries: &[Entry],
    rows: &'a [Row],
    flow: Flow,
    away: impl Fn(&Row) -> bool,
) -> Option<&'a Row> {
    assign(entries, rows)
        .into_iter()
        .zip(rows)
        .filter(|(_, r)| r.device.flow == flow && !away(r))
        .filter_map(|(i, r)| i.map(|i| (i, r)))
        .filter(|(i, _)| !entries[*i].ignored)
        .min_by_key(|(i, _)| *i)
        .map(|(_, r)| r)
}

#[derive(Clone, Copy, Debug)]
pub enum Move {
    Up,
    Down,
    Top,
}

/// Reorder among the ranked (not ignored) entries of the same flow.
pub fn shift(entries: &mut Vec<Entry>, index: usize, how: Move) {
    if index >= entries.len() {
        return;
    }
    let flow = entries[index].flow;
    let peers: Vec<usize> = (0..entries.len())
        .filter(|&i| entries[i].flow == flow && !entries[i].ignored)
        .collect();
    let Some(at) = peers.iter().position(|&i| i == index) else {
        return;
    };
    match how {
        Move::Up if at > 0 => entries.swap(index, peers[at - 1]),
        Move::Down if at + 1 < peers.len() => entries.swap(index, peers[at + 1]),
        Move::Top if at > 0 => {
            let entry = entries.remove(index);
            entries.insert(peers[0], entry);
        }
        _ => {}
    }
}

/// Stops a tug of war: another program putting its own device back again and again.
#[derive(Default)]
pub struct Guard {
    last: String,
    reverts: Vec<u64>,
    until: u64,
    tripped: bool,
}

impl Guard {
    /// True once after the guard has just stood down, for the log.
    pub fn just_stopped(&mut self) -> bool {
        std::mem::take(&mut self.tripped)
    }

    /// Ask before switching to `target`. False means stand down for now.
    pub fn allow(&mut self, target: &str, now: u64) -> bool {
        if self.last != target {
            self.last = target.to_string();
            self.reverts.clear();
            self.until = 0;
            return true;
        }
        if now < self.until {
            return false;
        }
        self.reverts.retain(|t| now - t < GUARD_MS);
        self.reverts.push(now);
        if self.reverts.len() >= GUARD_REVERTS {
            self.tripped = true;
            self.until = now + GUARD_MS;
            self.reverts.clear();
            return false;
        }
        true
    }
}

/// What the A50 base has told us. None means not heard yet.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Headset {
    pub docked: Option<bool>,
    /// Message type 0x12. 5 means off or docked; 0, 1 and 2 were all seen while it was on.
    pub state: Option<u8>,
}

impl Headset {
    /// Unknown counts as present, so a silent base never takes the headset away.
    pub fn away(&self) -> bool {
        self.docked == Some(true) || self.state == Some(POWER_OFF)
    }

    /// Read one input report. True when something changed.
    pub fn apply(&mut self, frame: &[u8]) -> bool {
        // 02 0c LEN 00 TYPE HANDLE payload. LEN 3 is a bare acknowledgement.
        if frame.len() < 9 || frame[0] != 0x02 || frame[1] != 0x0c {
            return false;
        }
        let before = *self;
        match frame[4] {
            0x06 if frame[2] >= 6 => {
                let docked = frame[8] != 0;
                // Lifted off: forget "off", in case the message saying so was missed.
                if self.docked == Some(true) && !docked {
                    self.state = None;
                }
                self.docked = Some(docked);
            }
            0x12 if frame[2] >= 4 => self.state = Some(frame[6]),
            _ => {}
        }
        *self != before
    }
}

/// Take over AudioDeck's order, one entry per device.
pub fn import_audiodeck(json: &str) -> Vec<Entry> {
    let Ok(root) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let strings = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut entries: Vec<Entry> = Vec::new();
    for (flow, list, excluded) in [
        (Flow::Output, "outputPriority", "output"),
        (Flow::Mic, "micPriority", "mic"),
    ] {
        let ignored = strings(&root["excluded"][excluded]);
        for id in strings(&root[list]).into_iter().chain(ignored.clone()) {
            let names: Vec<String> = [
                &root["rankNames"][&id],
                &root["customizations"][&id]["fingerprint"],
            ]
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect();
            let is_ignored = ignored.contains(&id);
            if names.is_empty() {
                // AudioDeck drops the name of a removed device; its id still says which.
                if is_ignored {
                    entries.push(Entry {
                        flow,
                        names,
                        ids: vec![id],
                        ignored: true,
                    });
                }
                continue;
            }
            match entries
                .iter_mut()
                .find(|e| e.flow == flow && names.iter().any(|n| e.has_name(n)))
            {
                Some(e) => {
                    remember(&mut e.ids, &id, 8);
                    for n in &names {
                        if !e.names.contains(n) {
                            e.names.push(n.clone());
                        }
                    }
                }
                None => entries.push(Entry {
                    flow,
                    names,
                    ids: vec![id],
                    ignored: is_ignored,
                }),
            }
        }
    }
    // A Voice output is folded into its Game output, so it gets no entry of its own.
    let games: Vec<String> = entries
        .iter()
        .flat_map(|e| e.names.iter())
        .filter(|n| has_word(n, "game"))
        .map(|n| adapter_label(n).replace(" game", ""))
        .collect();
    entries.retain(|e| {
        !(e.flow == Flow::Output
            && e.names.iter().any(|n| {
                has_word(n, "voice") && games.contains(&adapter_label(n).replace(" voice", ""))
            }))
    });
    entries
}

/// The part in parentheses of "Headphones (A50 Game)", lower case, without "2- ".
fn adapter_label(name: &str) -> String {
    let key = name_key(name);
    key.split_once('(')
        .map(|(_, rest)| rest.trim_end_matches(')').to_string())
        .unwrap_or(key)
}

#[cfg(test)]
mod tests;
