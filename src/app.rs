//! The hidden window, the tray icon and its menu, and the decision to switch.

use crate::audio::Audio;
use crate::core::{self, Entry, Flow, Guard, Headset, Row};
use crate::panel::{self, Command, Status};
use crate::{a50, files};
use std::cell::RefCell;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Media::Audio::{eCommunications, eConsole, eMultimedia};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

/// How the settings window finds the tray, and marks the messages it sends.
pub const TRAY_CLASS: PCWSTR = w!("audiodeck-mini");
pub const WINDOW_DATA: usize = 0x4144_4d31;
/// The drawn menu closed because something else was clicked.
pub const WM_MENU_CLOSED: u32 = WM_APP + 4;
/// A click on the icon closes an open menu first. Do not open it again for the same click.
const SAME_CLICK_MS: u64 = 400;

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
/// Try again to add the tray icon.
const TRAY_TIMER: usize = 4;
/// The dock state can follow the power state by a moment; the reason is corrected until then.
const REASON_MS: u64 = 3_000;

struct App {
    audio: Audio,
    config: files::Config,
    headset: Arc<Mutex<Headset>>,
    seen: Headset,
    guards: [Guard; 2],
    /// Since when an A50 has been listed with its base still silent.
    unknown_since: Option<u64>,
    taskbar_created: u32,
    last_switch: Option<Switch>,
    /// What the status file says now.
    told: Option<Status>,
    menu_closed: u64,
}

struct Switch {
    tick: u64,
    clock: String,
    reason: &'static str,
    by_headset: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn away(headset: Headset) -> impl Fn(&Row) -> bool {
    move |row| headset.away() && row.is_a50()
}

fn find(title: &str) -> Option<HWND> {
    // SAFETY: the title is a terminated string that lives through the call.
    unsafe { FindWindowW(PCWSTR::null(), &HSTRING::from(title)) }.ok()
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
    fn evaluate(&mut self, window: HWND, mut reason: &'static str) {
        let headset = self.headset.lock().map(|h| *h).unwrap_or_default();
        // SAFETY: returns a number.
        let now = unsafe { GetTickCount64() };
        let by_headset = headset.away() != self.seen.away();
        if by_headset {
            reason = panel::headset_change(&self.seen, &headset);
        } else if headset.docked == Some(true)
            && let Some(last) = &mut self.last_switch
            && last.by_headset
            && now - last.tick < REASON_MS
        {
            last.reason = panel::headset_change(&self.seen, &headset);
        }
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
        if headset.docked.is_none() && rows.iter().any(Row::is_a50) {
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
            if waiting && row.is_a50() {
                // SAFETY: timer on our own window.
                unsafe { SetTimer(Some(window), GRACE_TIMER, GRACE_MS as u32, None) };
                continue;
            }
            let (main, calls) = self.audio.defaults(flow);
            let id = &row.device.id;
            let voice = row.voice.as_ref().unwrap_or(id);
            let media = self.audio.default(flow, eMultimedia);
            if &main == id && &media == id && &calls == voice {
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
            if &main != id || &media != id {
                files::log(&format!("{flow:?} -> {}", row.device.name));
                result = self.audio.set_default(id, &[eConsole, eMultimedia]);
                if result.is_ok() && &main != id {
                    self.last_switch = Some(Switch {
                        tick: now,
                        clock: files::clock(),
                        reason,
                        by_headset,
                    });
                }
            }
            if result.is_ok() && &calls != voice {
                result = self.audio.set_default(voice, &[eCommunications]);
            }
            if let Err(e) = result {
                files::log(&format!("cannot switch {flow:?}: {e}"));
            }
        }
    }

    /// Write the status for the window and the menu, if one is open.
    fn tell(&mut self) {
        if find(panel::TITLE).is_some() || find(panel::MENU_TITLE).is_some() {
            self.write_status();
        }
    }

    fn write_status(&mut self) {
        let rows = self.rows();
        let lane = |flow| {
            let (main, _) = self.audio.defaults(flow);
            panel::lane(&self.config.entries, &rows, flow, &main, &self.seen)
        };
        let last = self.last_switch.as_ref();
        let status = Status {
            sound: lane(Flow::Output),
            mic: lane(Flow::Mic),
            headset: panel::headset_word(&self.seen).into(),
            autostart: files::autostart(),
            last_switch: last.map(|s| format!("{}, {}", s.clock, s.reason)),
        };
        if self.told.as_ref() != Some(&status) {
            self.told = files::write_json(files::status_path(), &status).then_some(status);
        }
    }

    /// Carry out a change from the settings window.
    fn apply(&mut self, command: &Command) {
        match command {
            // A new window: write the file even if nothing changed since the last one.
            Command::Refresh => self.told = None,
            Command::Autostart { on } => files::set_autostart(*on),
            _ => {
                let rows = self.rows();
                panel::apply(&mut self.config.entries, &rows, command);
                files::save(&self.config);
            }
        }
    }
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

/// Start this program again as one of its windows.
fn start(args: &[String]) {
    let started =
        std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(args).spawn());
    match started {
        // SAFETY: lets the new window come to the front, because this click asked for it.
        Ok(child) => unsafe { _ = AllowSetForegroundWindow(child.id()) },
        Err(e) => files::log(&format!("window not started: {e}")),
    }
}

/// Bring the settings window to the front, or start it.
pub fn open_settings() {
    if let Some(open) = find(panel::TITLE) {
        // SAFETY: a window found a moment ago; if it is gone, the calls only fail.
        unsafe {
            _ = ShowWindow(open, SW_RESTORE);
            _ = SetForegroundWindow(open);
        }
        return;
    }
    start(&["--settings".into()]);
}

/// Open the drawn menu at the icon, or close it.
fn open_menu(window: HWND) {
    if let Some(open) = find(panel::MENU_TITLE) {
        // SAFETY: asks the menu to close; if it is gone, the call only fails.
        unsafe { _ = PostMessageW(Some(open), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        return;
    }
    let again = APP.with_borrow_mut(|app| {
        app.as_mut().is_none_or(|a| {
            a.write_status();
            // SAFETY: returns a number.
            let now = unsafe { GetTickCount64() };
            now - a.menu_closed < SAME_CLICK_MS
        })
    });
    if again {
        return;
    }
    let icon = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: window,
        uID: 1,
        ..Default::default()
    };
    // SAFETY: plain queries; the pointer is the click, when the icon's place is not known.
    let at = unsafe {
        Shell_NotifyIconGetRect(&icon).unwrap_or_else(|_| {
            let mut p = POINT::default();
            _ = GetCursorPos(&mut p);
            RECT {
                left: p.x,
                top: p.y,
                right: p.x,
                bottom: p.y,
            }
        })
    };
    let numbers = [at.left, at.top, at.right, at.bottom].map(|n| n.to_string());
    start(&[&["--menu".to_string()][..], &numbers].concat());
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

/// Add the icon. Explorer can be too busy to answer at sign-in, so keep trying.
fn add_icon(window: HWND) {
    // A call that timed out may have worked, and then adding fails but changing does not.
    if !tray(window, NIM_MODIFY) && !tray(window, NIM_ADD) {
        // SAFETY: timer on our own window.
        unsafe { SetTimer(Some(window), TRAY_TIMER, 2000, None) };
    }
}

fn tray(window: HWND, action: NOTIFY_ICON_MESSAGE) -> bool {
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
        let done = Shell_NotifyIconW(action, &data).as_bool();
        _ = DestroyIcon(data.hIcon);
        done
    }
}

fn evaluate(window: HWND, reason: &'static str) {
    APP.with(|app| {
        if let Ok(mut app) = app.try_borrow_mut()
            && let Some(app) = app.as_mut()
        {
            app.evaluate(window, reason);
            app.tell();
        }
    });
}

/// Take a command from the settings window. False when it is not one.
/// # Safety
/// `lparam` must come from WM_COPYDATA.
unsafe fn receive(window: HWND, lparam: LPARAM) -> bool {
    // SAFETY: Windows copied the structure and its bytes into this process for this call.
    let bytes = unsafe {
        let Some(data) = (lparam.0 as *const COPYDATASTRUCT).as_ref() else {
            return false;
        };
        if data.dwData != WINDOW_DATA || data.lpData.is_null() {
            return false;
        }
        std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize)
    };
    let Ok(command) = serde_json::from_slice::<Command>(bytes) else {
        return false;
    };
    let taken = APP.with(|app| {
        app.try_borrow_mut()
            .is_ok_and(|mut app| app.as_mut().map(|a| a.apply(&command)).is_some())
    });
    if taken {
        evaluate(window, "order changed");
    }
    taken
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
            WM_HEADSET => evaluate(window, "headset found"),
            WM_COPYDATA => return LRESULT(receive(window, lparam) as isize),
            WM_TIMER => {
                _ = KillTimer(Some(window), wparam.0);
                match wparam.0 {
                    TRAY_TIMER => add_icon(window),
                    _ => evaluate(window, "devices changed"),
                }
            }
            WM_TRAY if lparam.0 as u32 == WM_LBUTTONUP => open_settings(),
            WM_TRAY if lparam.0 as u32 == WM_RBUTTONUP => open_menu(window),
            WM_MENU_CLOSED => {
                APP.with(|a| {
                    if let Ok(mut a) = a.try_borrow_mut()
                        && let Some(a) = a.as_mut()
                    {
                        a.menu_closed = GetTickCount64();
                    }
                });
            }
            WM_DESTROY => {
                // The windows are of no use without the tray.
                for title in [panel::TITLE, panel::MENU_TITLE] {
                    if let Some(open) = find(title) {
                        _ = PostMessageW(Some(open), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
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
                    add_icon(window);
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
        let class = TRAY_CLASS;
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
            last_switch: None,
            told: None,
            menu_closed: 0,
        };
        APP.set(Some(app));
        add_icon(window);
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
