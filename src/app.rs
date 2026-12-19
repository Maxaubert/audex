//! The hidden window, the tray icon and its menu, and the decision to switch.

use crate::audio::Audio;
use crate::core::{self, A50_USB, Entry, Flow, Guard, Headset, Move, Row};
use crate::{a50, files};
use std::cell::RefCell;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Media::Audio::{eCommunications, eConsole, eMultimedia};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

const WM_DEVICES: u32 = WM_APP + 1;
const WM_HEADSET: u32 = WM_APP + 2;
const WM_TRAY: u32 = WM_APP + 3;
/// Device changes come in bursts; act once they settle.
const SETTLE_TIMER: usize = 1;
const SETTLE_MS: u32 = 300;
/// Look again when the loop guard has stood down.
const RETRY_TIMER: usize = 2;
/// How long to wait for the headset base to say where the headset is.
const GRACE_TIMER: usize = 3;
const GRACE_MS: u64 = 8_000;

struct App {
    audio: Audio,
    config: files::Config,
    headset: Arc<Mutex<Headset>>,
    seen: Headset,
    guards: [Guard; 2],
    /// Since when an A50 has been listed with its base still silent.
    unknown_since: Option<u64>,
    taskbar_created: u32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy)]
enum Action {
    Shift(usize, Move),
    Ignore(usize, bool),
    Autostart,
    Quit,
}

fn is_a50(row: &Row) -> bool {
    core::usb_parts(&row.device.adapter).is_some_and(|(usb, _)| usb == A50_USB)
}

fn away(headset: Headset) -> impl Fn(&Row) -> bool {
    move |row| headset.away() && is_a50(row)
}

impl App {
    fn rows(&self) -> Vec<Row> {
        match self.audio.list() {
            Ok(devices) => core::fold(devices),
            Err(e) => {
                files::log(&format!("cannot list devices: {e}"));
                Vec::new()
            }
        }
    }

    /// Put the best available device in place for speakers and microphone.
    fn evaluate(&mut self, window: HWND) {
        let headset = self.headset.lock().map(|h| *h).unwrap_or_default();
        if headset != self.seen {
            files::log(&format!(
                "headset docked={:?} state={:?}",
                headset.docked, headset.state
            ));
            self.seen = headset;
        }
        let mut rows = self.rows();
        let defaults = [Flow::Output, Flow::Mic].map(|f| self.audio.defaults(f).0);
        core::defaults_first(&mut rows, &defaults);
        // SAFETY: returns a number.
        let now = unsafe { GetTickCount64() };
        if headset.docked.is_none() && rows.iter().any(is_a50) {
            self.unknown_since.get_or_insert(now);
        } else {
            self.unknown_since = None;
        }
        let waiting = self.unknown_since.is_some_and(|t| now - t < GRACE_MS);
        if core::sync(&mut self.config.entries, &rows) {
            files::save(&self.config);
        }
        for (index, flow) in [Flow::Output, Flow::Mic].into_iter().enumerate() {
            let Some(row) = core::target(&self.config.entries, &rows, flow, away(headset)) else {
                continue;
            };
            // Better to wait than to switch to a headset that may be on its base.
            if waiting && is_a50(row) {
                // SAFETY: timer on our own window.
                unsafe { SetTimer(Some(window), GRACE_TIMER, GRACE_MS as u32, None) };
                continue;
            }
            let (main, calls) = self.audio.defaults(flow);
            let id = &row.device.id;
            let voice = row.voice.as_ref().unwrap_or(id);
            if &main == id && &calls == voice {
                continue;
            }
            if !self.guards[index].allow(id, now) {
                if self.guards[index].just_stopped() {
                    files::log(&format!(
                        "{flow:?}: another program keeps changing the default, waiting 60 s"
                    ));
                }
                // SAFETY: timer on our own window.
                unsafe {
                    SetTimer(
                        Some(window),
                        RETRY_TIMER,
                        core::GUARD_MS as u32 + 1000,
                        None,
                    )
                };
                continue;
            }
            let mut result = Ok(());
            if &main != id {
                files::log(&format!("{flow:?} -> {}", row.device.name));
                result = self.audio.set_default(id, &[eConsole, eMultimedia]);
            }
            if result.is_ok() && &calls != voice {
                result = self.audio.set_default(voice, &[eCommunications]);
            }
            if let Err(e) = result {
                files::log(&format!("cannot switch {flow:?}: {e}"));
            }
        }
    }

    /// Returns false when the app should quit.
    fn apply(&mut self, action: Action) -> bool {
        match action {
            Action::Shift(i, how) => core::shift(&mut self.config.entries, i, how),
            Action::Ignore(i, on) => {
                if let Some(e) = self.config.entries.get_mut(i) {
                    e.ignored = on;
                }
            }
            Action::Autostart => files::set_autostart(!files::autostart()),
            Action::Quit => return false,
        }
        files::save(&self.config);
        true
    }
}

fn wide(text: &str) -> Vec<u16> {
    // "&" marks a shortcut letter in menus, so a device name must double it.
    text.replace('&', "&&").encode_utf16().chain([0]).collect()
}

/// # Safety
/// `menu` must be a menu handle from CreatePopupMenu.
unsafe fn item(menu: HMENU, flags: MENU_ITEM_FLAGS, id: usize, text: &str) {
    let text = wide(text);
    // SAFETY: the menu copies the string.
    unsafe { _ = AppendMenuW(menu, flags, id, PCWSTR(text.as_ptr())) };
}

/// Menu ids are positions in `actions`, plus one (zero means "nothing chosen").
/// # Safety
/// As for `item`.
unsafe fn command(
    menu: HMENU,
    actions: &mut Vec<Action>,
    flags: MENU_ITEM_FLAGS,
    text: &str,
    action: Action,
) {
    actions.push(action);
    // SAFETY: passed through.
    unsafe { item(menu, flags, actions.len(), text) };
}

fn label(entry: &Entry, rows: &[Row], index: usize, entries: &[Entry]) -> String {
    let owners = core::assign(entries, rows);
    let live = rows
        .iter()
        .zip(owners)
        .find_map(|(r, i)| (i == Some(index)).then_some(r));
    match live {
        Some(r) => r.device.name.clone(),
        None => format!(
            "{} (not connected)",
            entry.names.first().map_or("unknown device", String::as_str)
        ),
    }
}

/// # Safety
/// The returned menu must be destroyed by the caller.
unsafe fn build_menu(app: &App, actions: &mut Vec<Action>) -> Result<HMENU> {
    let rows = app.rows();
    let entries = &app.config.entries;
    // SAFETY: menus are created here and attached to `menu`, which the caller destroys.
    unsafe {
        let menu = CreatePopupMenu()?;
        for (flow, title) in [(Flow::Output, "Speaker order"), (Flow::Mic, "Mic order")] {
            let (main, _) = app.audio.defaults(flow);
            let current = rows
                .iter()
                .find(|r| r.device.id == main)
                .map_or("none", |r| r.device.name.as_str());
            item(
                menu,
                MF_GRAYED,
                0,
                &format!(
                    "{}: {current}",
                    if flow == Flow::Output {
                        "Speakers"
                    } else {
                        "Mic"
                    }
                ),
            );

            let order = CreatePopupMenu()?;
            let ignored = CreatePopupMenu()?;
            let mut number = 0;
            let mut skipped = 0;
            for (i, e) in entries.iter().enumerate().filter(|(_, e)| e.flow == flow) {
                let name = label(e, &rows, i, entries);
                if e.ignored {
                    skipped += 1;
                    command(
                        ignored,
                        actions,
                        MF_STRING,
                        &format!("Use again: {name}"),
                        Action::Ignore(i, false),
                    );
                    continue;
                }
                number += 1;
                let sub = CreatePopupMenu()?;
                command(
                    sub,
                    actions,
                    MF_STRING,
                    "Move up",
                    Action::Shift(i, Move::Up),
                );
                command(
                    sub,
                    actions,
                    MF_STRING,
                    "Move down",
                    Action::Shift(i, Move::Down),
                );
                command(
                    sub,
                    actions,
                    MF_STRING,
                    "Move to top",
                    Action::Shift(i, Move::Top),
                );
                command(sub, actions, MF_STRING, "Ignore", Action::Ignore(i, true));
                item(
                    order,
                    MF_POPUP,
                    sub.0 as usize,
                    &format!("{number}. {name}"),
                );
            }
            if skipped > 0 {
                item(order, MF_SEPARATOR, 0, "");
                item(order, MF_POPUP, ignored.0 as usize, "Ignored");
            } else {
                _ = DestroyMenu(ignored);
            }
            item(menu, MF_POPUP, order.0 as usize, title);
        }
        item(menu, MF_SEPARATOR, 0, "");
        let checked = if files::autostart() {
            MF_CHECKED
        } else {
            MF_UNCHECKED
        };
        command(
            menu,
            actions,
            checked,
            "Start with Windows",
            Action::Autostart,
        );
        command(menu, actions, MF_STRING, "Quit", Action::Quit);
        Ok(menu)
    }
}

/// The menu runs its own message loop, so nothing is borrowed while it is open.
fn show_menu(window: HWND) {
    let mut actions = Vec::new();
    // SAFETY: the menu is destroyed below.
    let menu = APP.with_borrow(|app| {
        app.as_ref()
            .and_then(|a| unsafe { build_menu(a, &mut actions) }.ok())
    });
    let Some(menu) = menu else { return };
    // SAFETY: standard tray menu sequence on our own window.
    let chosen = unsafe {
        let mut at = POINT::default();
        _ = GetCursorPos(&mut at);
        _ = SetForegroundWindow(window);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            at.x,
            at.y,
            None,
            window,
            None,
        );
        _ = DestroyMenu(menu);
        id.0 as usize
    };
    let Some(&action) = chosen.checked_sub(1).and_then(|i| actions.get(i)) else {
        return;
    };
    let keep = APP.with_borrow_mut(|app| app.as_mut().is_none_or(|a| a.apply(action)));
    // SAFETY: our own window.
    unsafe {
        if keep {
            _ = PostMessageW(Some(window), WM_HEADSET, WPARAM(0), LPARAM(0));
        } else {
            _ = DestroyWindow(window);
        }
    }
}

/// Three bars of falling length (a ranked list), drawn at the tray's own size.
fn make_icon() -> Result<HICON> {
    // SAFETY: returns a number.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as usize;
    // Measured on a 32 pixel grid and scaled, so every bar lands on whole pixels.
    let at = |v: usize| (v * size + 16) / 32;
    let mut colour = vec![0u8; size * size * 4];
    for (top, width) in [(5, 26), (13, 19), (21, 12)] {
        for y in at(top)..at(top + 6) {
            for x in at(3)..at(3 + width) {
                colour[(y * size + x) * 4..][..4].copy_from_slice(&[0x55, 0xb4, 0xff, 0xff]);
            }
        }
    }
    // One bit per pixel, each row padded to 16 bits.
    let mask = vec![0u8; size.div_ceil(16) * 2 * size];
    let side = size as i32;
    // SAFETY: both buffers have the size an icon of this side needs.
    unsafe { CreateIcon(None, side, side, 1, 32, mask.as_ptr(), colour.as_ptr()) }
}

fn tray(window: HWND, action: NOTIFY_ICON_MESSAGE) {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: make_icon().unwrap_or_default(),
        ..Default::default()
    };
    for (to, from) in data.szTip.iter_mut().zip("audiodeck-mini".encode_utf16()) {
        *to = from;
    }
    // SAFETY: `data` is fully initialised; the shell copies the icon.
    unsafe {
        _ = Shell_NotifyIconW(action, &data);
        _ = DestroyIcon(data.hIcon);
    }
}

fn evaluate(window: HWND) {
    APP.with(|app| {
        if let Ok(mut app) = app.try_borrow_mut()
            && let Some(app) = app.as_mut()
        {
            app.evaluate(window);
        }
    });
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: standard window procedure; every call is on our own window.
    unsafe {
        match message {
            WM_DEVICES => {
                SetTimer(Some(window), SETTLE_TIMER, SETTLE_MS, None);
            }
            WM_HEADSET => evaluate(window),
            WM_TIMER => {
                _ = KillTimer(Some(window), wparam.0);
                evaluate(window);
            }
            WM_TRAY if matches!(lparam.0 as u32, WM_RBUTTONUP | WM_LBUTTONUP) => show_menu(window),
            WM_DESTROY => {
                tray(window, NIM_DELETE);
                PostQuitMessage(0);
            }
            other => {
                // Explorer restarted: the icon is gone and must be added again.
                let restarted = APP.with(|a| {
                    a.try_borrow()
                        .is_ok_and(|a| a.as_ref().is_some_and(|a| a.taskbar_created == other))
                });
                if restarted {
                    tray(window, NIM_ADD);
                }
                return DefWindowProcW(window, message, wparam, lparam);
            }
        }
        LRESULT(0)
    }
}

pub fn run() -> Result<()> {
    // SAFETY: registers and creates one hidden window, then runs its message loop.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = w!("audiodeck-mini");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        });
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            class,
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        let handle = window.0 as isize;
        let mut audio = Audio::new()?;
        audio.watch(handle, WM_DEVICES)?;
        let config = files::load();
        // Keep the imported order even if AudioDeck is removed before anything changes.
        if config.imported {
            files::save(&config);
        }
        let app = App {
            audio,
            config,
            headset: a50::spawn(handle, WM_HEADSET),
            seen: Headset::default(),
            guards: Default::default(),
            unknown_since: None,
            taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
        };
        APP.set(Some(app));
        tray(window, NIM_ADD);
        files::log("started");
        // Give the headset base a moment to answer before the first switch.
        SetTimer(Some(window), SETTLE_TIMER, 1000, None);

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        APP.set(None);
    }
    Ok(())
}

/// `--list`: print what would happen and change nothing.
pub fn report(wait_for_headset: std::time::Duration) -> Result<()> {
    let audio = Audio::new()?;
    let mut config = files::load();
    let state = a50::spawn(0, WM_HEADSET);
    std::thread::sleep(wait_for_headset);
    let headset = state.lock().map(|h| *h).unwrap_or_default();
    let rows = core::fold(audio.list()?);
    core::sync(&mut config.entries, &rows);
    println!(
        "headset: docked={:?} state={:?}",
        headset.docked, headset.state
    );
    for flow in [Flow::Output, Flow::Mic] {
        println!("{flow:?} order:");
        for (i, e) in config
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.flow == flow)
        {
            let note = if e.ignored { " [ignored]" } else { "" };
            println!("  {}{note}", label(e, &rows, i, &config.entries));
        }
        let (main, _) = audio.defaults(flow);
        let name = |id: &str| {
            rows.iter()
                .find(|r| r.device.id == id)
                .map_or("none", |r| r.device.name.as_str())
        };
        let pick = core::target(&config.entries, &rows, flow, away(headset));
        println!("  now: {}", name(&main));
        println!(
            "  would use: {}",
            pick.map_or("none", |r| r.device.name.as_str())
        );
    }
    Ok(())
}
