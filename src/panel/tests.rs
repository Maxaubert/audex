use super::*;
use crate::core::Device;

const A50: &str = "{1}.USB\\VID_046D&PID_0B1C&MI_04\\9&59BC529&0&0004";

fn entry(flow: Flow, id: &str, ignored: bool) -> Entry {
    Entry {
        flow,
        names: vec![format!("{id} name")],
        ids: vec![id.into(), format!("{id}-old")],
        ignored,
    }
}

fn row(id: &str, adapter: &str) -> Row {
    Row {
        device: Device {
            id: id.into(),
            name: format!("{id} name"),
            flow: Flow::Output,
            adapter: adapter.into(),
        },
        voice: None,
    }
}

/// Ranked a50, tv, gone (not connected), pc; with a mic and an ignored one in between.
fn entries() -> Vec<Entry> {
    vec![
        entry(Flow::Output, "a50", false),
        entry(Flow::Mic, "mic", false),
        entry(Flow::Output, "tv", false),
        entry(Flow::Output, "steam", true),
        entry(Flow::Output, "gone", false),
        entry(Flow::Output, "pc", false),
    ]
}

fn rows() -> Vec<Row> {
    vec![
        row("steam", ""),
        row("pc", ""),
        row("a50", A50),
        row("tv", ""),
    ]
}

fn states(current: &str, headset: Headset) -> Vec<State> {
    let l = lane(&entries(), &rows(), Flow::Output, current, &headset);
    assert_eq!(l.now.unwrap().title, format!("{current} name"));
    l.items.iter().map(|i| i.state).collect()
}

fn order(entries: &[Entry]) -> String {
    let ids: Vec<&str> = entries.iter().map(|e| e.ids[0].as_str()).collect();
    ids.join(" ")
}

fn reordered(keys: &[&str]) -> String {
    let mut e = entries();
    let command = Command::Order {
        flow: Flow::Output,
        keys: keys.iter().map(|k| k.to_string()).collect(),
    };
    apply(&mut e, &rows(), &command);
    order(&e)
}

#[test]
fn shows_what_is_in_use_and_what_comes_next() {
    use State::*;
    assert_eq!(
        states("a50", Headset::default()),
        [Live, Next, Ready, Gone, Ready]
    );
}

#[test]
fn a_docked_headset_is_away() {
    use State::*;
    let docked = Headset {
        docked: Some(true),
        state: Some(5),
    };
    assert_eq!(states("tv", docked), [Away, Live, Ready, Gone, Next]);
}

/// Another program may have set it, or the loop guard may be standing down.
#[test]
fn the_windows_default_is_in_use_even_when_ranked_low_or_ignored() {
    use State::*;
    let h = Headset::default();
    assert_eq!(states("pc", h), [Ready, Ready, Ready, Gone, Live]);
    assert_eq!(states("steam", h), [Next, Ready, Live, Gone, Ready]);
}

#[test]
fn order_keeps_other_flows_and_ignored_devices_in_place() {
    assert_eq!(
        reordered(&["pc", "gone", "a50", "tv"]),
        "pc mic gone steam a50 tv"
    );
}

#[test]
fn an_order_from_an_out_of_date_window_loses_nothing() {
    // A former id, an unknown one, one of the other flow, and a repeat.
    assert_eq!(
        reordered(&["pc", "tv-old", "never", "mic", "pc"]),
        "pc mic tv steam a50 gone"
    );
}

#[test]
fn ignore_and_put_back_keep_the_rank() {
    let mut e = entries();
    for on in [true, false] {
        let command = Command::Ignore {
            flow: Flow::Output,
            key: "tv".into(),
            on,
        };
        apply(&mut e, &rows(), &command);
        assert_eq!(e[2].ignored, on);
    }
    assert_eq!(order(&e), order(&entries()));
}

#[test]
fn only_a_device_that_is_not_connected_can_be_forgotten() {
    let mut e = entries();
    for key in ["tv", "gone"] {
        let command = Command::Forget {
            flow: Flow::Output,
            key: key.into(),
        };
        apply(&mut e, &rows(), &command);
    }
    assert_eq!(order(&e), "a50 mic tv steam pc");
}

#[test]
fn reads_the_commands_the_window_sends() {
    let read = |s: &str| serde_json::from_str::<Command>(s).unwrap();
    assert_eq!(read(r#"{"do":"refresh"}"#), Command::Refresh);
    assert_eq!(
        read(r#"{"do":"ignore","flow":"Mic","key":"m","on":true}"#),
        Command::Ignore {
            flow: Flow::Mic,
            key: "m".into(),
            on: true
        }
    );
    assert!(serde_json::from_str::<Command>(r#"{"do":"format"}"#).is_err());
}

#[test]
fn names_the_headset_change() {
    let h = |docked, state| Headset { docked, state };
    let on = h(Some(false), Some(0));
    let off = h(Some(false), Some(5));
    let docked = h(Some(true), Some(5));
    assert_eq!(headset_change(&on, &docked), "headset docked");
    assert_eq!(headset_change(&on, &off), "headset switched off");
    assert_eq!(headset_change(&docked, &on), "headset lifted");
    assert_eq!(headset_change(&off, &on), "headset switched on");
    let words = [h(None, None), on, off, docked].map(|h| headset_word(&h));
    assert_eq!(words, ["none", "in use", "off", "docked"]);
}

#[test]
fn devices_with_the_same_short_title_show_their_full_names() {
    let name = |kind: &str| format!("{kind} (Realtek(R) Audio)");
    let mut entries = vec![
        entry(Flow::Output, "a", false),
        entry(Flow::Output, "b", false),
    ];
    let mut rows = vec![row("a", ""), row("b", "")];
    for (i, kind) in ["Speakers", "Headphones"].into_iter().enumerate() {
        entries[i].names = vec![name(kind)];
        rows[i].device.name = name(kind);
    }
    let l = lane(&entries, &rows, Flow::Output, "a", &Headset::default());
    assert_eq!(l.now.unwrap().title, name("Speakers"));
    assert_eq!(l.items[1].face.title, name("Headphones"));
}
