use super::*;

fn usb(mi: &str, instance: &str) -> String {
    format!("{{1}}.USB\\VID_046D&PID_0B1C&MI_{mi}\\{instance}&00{mi}")
}

fn dev(id: &str, name: &str, flow: Flow, adapter: &str) -> Device {
    Device {
        id: id.into(),
        name: name.into(),
        flow,
        adapter: adapter.into(),
    }
}

fn out(id: &str, name: &str) -> Device {
    dev(id, name, Flow::Output, "")
}

fn game() -> Device {
    dev(
        "g",
        "Headphones (2- A50 Game)",
        Flow::Output,
        &usb("04", "9&59BC529&0"),
    )
}

fn voice() -> Device {
    dev(
        "v",
        "Headset Earphone (2- A50 Voice)",
        Flow::Output,
        &usb("00", "9&59BC529&0"),
    )
}

#[test]
fn reads_usb_parts() {
    assert_eq!(
        usb_parts(&usb("04", "9&59BC529&0")),
        Some(("vid_046d&pid_0b1c".into(), "9&59bc529&0".into()))
    );
    assert_eq!(usb_parts("{1}.HDAUDIO\\FUNC_01"), None);
}

#[test]
fn folds_voice_into_game_of_the_same_device() {
    let rows = fold(vec![voice(), game()]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].device.id, "g");
    assert_eq!(rows[0].voice.as_deref(), Some("v"));
}

#[test]
fn keeps_a_voice_output_without_a_game_sibling() {
    let other = dev(
        "o",
        "Headphones (A50 Game)",
        Flow::Output,
        &usb("04", "A&29944B1C&0"),
    );
    assert_eq!(fold(vec![voice(), other]).len(), 2);
    assert_eq!(fold(vec![voice()]).len(), 1);
}

#[test]
fn name_key_drops_the_windows_counter() {
    assert_eq!(
        name_key("Headphones (2- A50 Game)"),
        name_key("Headphones (A50 Game)")
    );
    assert_ne!(
        name_key("Speakers (3D Audio)"),
        name_key("Speakers (Audio)")
    );
}

#[test]
fn new_devices_go_to_the_bottom_and_new_ids_are_remembered() {
    let mut entries = Vec::new();
    assert!(sync(&mut entries, &fold(vec![out("tv1", "LG")])));
    assert!(sync(
        &mut entries,
        &fold(vec![out("tv2", "LG"), out("s", "Speakers")])
    ));
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].ids, ["tv2", "tv1"]);
    assert!(!sync(&mut entries, &fold(vec![out("tv2", "LG")])));
}

#[test]
fn a_renamed_device_keeps_its_rank_by_id() {
    let mut entries = Vec::new();
    sync(
        &mut entries,
        &fold(vec![out("tv", "LG"), out("s", "Speakers")]),
    );
    sync(&mut entries, &fold(vec![out("tv", "LG TV SSCR2")]));
    sync(&mut entries, &fold(vec![out("tv9", "LG")]));
    assert_eq!(entries.len(), 2);
}

#[test]
fn highest_ranked_usable_device_wins() {
    let rows = fold(vec![out("s", "Speakers"), out("tv", "LG"), game()]);
    let mut entries = Vec::new();
    sync(
        &mut entries,
        &fold(vec![game(), out("tv", "LG"), out("s", "Speakers")]),
    );
    let pick = |entries: &[Entry], away: bool| {
        target(entries, &rows, Flow::Output, |r| away && r.device.id == "g")
            .map(|r| r.device.id.clone())
    };
    assert_eq!(pick(&entries, false).as_deref(), Some("g"));
    assert_eq!(pick(&entries, true).as_deref(), Some("tv"));
    entries[1].ignored = true;
    assert_eq!(pick(&entries, true).as_deref(), Some("s"));
    assert!(target(&entries, &rows, Flow::Mic, |_| false).is_none());
}

#[test]
fn shift_moves_within_the_same_flow_and_skips_ignored() {
    let entry = |flow, name: &str, ignored| Entry {
        flow,
        names: vec![name.into()],
        ids: vec![],
        ignored,
    };
    let mut e = vec![
        entry(Flow::Output, "a", false),
        entry(Flow::Mic, "m", false),
        entry(Flow::Output, "x", true),
        entry(Flow::Output, "b", false),
        entry(Flow::Output, "c", false),
    ];
    let order = |e: &[Entry]| {
        e.iter()
            .map(|x| x.names[0].clone())
            .collect::<Vec<_>>()
            .join("")
    };
    shift(&mut e, 3, Move::Up);
    assert_eq!(order(&e), "bmxac");
    shift(&mut e, 0, Move::Down);
    assert_eq!(order(&e), "amxbc");
    shift(&mut e, 4, Move::Top);
    assert_eq!(order(&e), "camxb");
    shift(&mut e, 0, Move::Up);
    assert_eq!(order(&e), "camxb");
}

#[test]
fn guard_stands_down_after_repeated_reverts() {
    let mut g = Guard::default();
    assert!(g.allow("a", 0));
    assert!(g.allow("a", 1_000));
    assert!(g.allow("a", 2_000));
    assert!(!g.just_stopped());
    assert!(!g.allow("a", 3_000));
    assert!(g.just_stopped());
    assert!(!g.just_stopped());
    assert!(!g.allow("a", 30_000));
    assert!(g.allow("a", 65_000));
}

#[test]
fn guard_never_blocks_a_new_target() {
    let mut g = Guard::default();
    for t in 0..6 {
        g.allow("a", t);
    }
    assert!(g.allow("b", 10));
    assert!(g.allow("a", 11));
}

fn frame(bytes: &[u8]) -> [u8; 64] {
    let mut f = [0u8; 64];
    f[..bytes.len()].copy_from_slice(bytes);
    f
}

/// Frames captured from the A50 base on 2026-12-19.
#[test]
fn follows_captured_dock_and_lift_frames() {
    let mut h = Headset::default();
    assert!(!h.away());
    h.apply(&frame(&[0x02, 0x0c, 0x04, 0, 0x0a, 0, 0x06]));
    h.apply(&frame(&[0x02, 0x0c, 0x04, 0, 0x12, 0, 0x05]));
    h.apply(&frame(&[0x02, 0x0c, 0x06, 0, 0x06, 0, 0x5c, 0x5f, 0x01]));
    assert_eq!(
        h,
        Headset {
            docked: Some(true),
            state: Some(5)
        }
    );
    assert!(h.away());
    h.apply(&frame(&[0x02, 0x0c, 0x04, 0, 0x12, 0, 0x00]));
    h.apply(&frame(&[0x02, 0x0c, 0x06, 0, 0x06, 0, 0x5c, 0x5f, 0x00]));
    assert!(!h.away());
}

#[test]
fn power_off_counts_as_away_and_an_ack_changes_nothing() {
    let mut h = Headset::default();
    assert!(h.apply(&frame(&[0x02, 0x0c, 0x04, 0, 0x12, 0, 0x05])));
    assert!(h.away());
    assert!(!h.apply(&frame(&[0x02, 0x0c, 0x03, 0, 0x12, 0x0c])));
    assert!(h.away());
}

#[test]
fn other_state_values_leave_the_headset_in_place() {
    for value in [0, 1, 2] {
        let mut h = Headset::default();
        h.apply(&frame(&[0x02, 0x0c, 0x04, 0, 0x12, 0, value]));
        assert!(!h.away(), "{value}");
    }
}

#[test]
fn imports_one_entry_per_device_from_audiodeck() {
    let json = r#"{
        "outputPriority": ["a", "b", "c", "d", "e"],
        "micPriority": ["m"],
        "excluded": {"output": ["x"], "mic": []},
        "rankNames": {
            "a": "Headset Earphone (2- A50 Voice)",
            "b": "Headphones (2- A50 Game)",
            "c": "Headphones (A50 Game)",
            "d": "LG (NVIDIA High Definition Audio)",
            "m": "Microphone (DJI MIC MINI)",
            "x": "Speakers (Steam Streaming Speakers)"
        },
        "customizations": {"d": {"fingerprint": "LG TV SSCR2 (NVIDIA High Definition Audio)"}}
    }"#;
    let e = import_audiodeck(json);
    let first: Vec<&str> = e.iter().map(|x| x.names[0].as_str()).collect();
    assert_eq!(
        first,
        [
            "Headphones (2- A50 Game)",
            "LG (NVIDIA High Definition Audio)",
            "Speakers (Steam Streaming Speakers)",
            "Microphone (DJI MIC MINI)"
        ]
    );
    assert_eq!(e[0].ids, ["c", "b"]);
    assert_eq!(e[1].names.len(), 2);
    assert!(e[2].ignored);
    // AudioDeck keeps no name for a removed device.
    let json = r#"{"outputPriority": [], "excluded": {"output": ["gone"]}}"#;
    let e = import_audiodeck(json);
    assert_eq!((e[0].ids[0].as_str(), e[0].ignored), ("gone", true));
    assert!(import_audiodeck("not json").is_empty());
}

#[test]
fn twins_connected_together_get_an_entry_each() {
    let rows = fold(vec![
        out("a", "Speakers (USB Audio Device)"),
        out("b", "Speakers (2- USB Audio Device)"),
    ]);
    let mut entries = Vec::new();
    sync(&mut entries, &rows);
    assert_eq!(entries.len(), 2);
    assert_eq!(assign(&entries, &rows), [Some(0), Some(1)]);
}

#[test]
fn the_current_default_is_listed_first() {
    let mut rows = fold(vec![out("m", "Monitor"), out("h", "Headset")]);
    defaults_first(&mut rows, &["h".to_string()]);
    assert_eq!(rows[0].device.id, "h");
}

#[test]
fn lifting_off_clears_a_missed_off_message() {
    let mut h = Headset::default();
    h.apply(&frame(&[0x02, 0x0c, 0x04, 0, 0x12, 0, 0x05]));
    h.apply(&frame(&[0x02, 0x0c, 0x06, 0, 0x06, 0, 0x5c, 0x5f, 0x01]));
    h.apply(&frame(&[0x02, 0x0c, 0x06, 0, 0x06, 0, 0x5c, 0x5f, 0x00]));
    assert!(!h.away());
}
