//! audiodeck-mini: switch Windows speakers and microphone by priority.
#![windows_subsystem = "windows"]

mod a50;
mod app;
mod audio;
mod core;
mod face;
mod files;
mod flyout;
mod panel;
mod settings;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, RECT};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::core::w;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    // The settings window is its own process. It comes first: its web view needs a
    // single-threaded COM apartment, and it must not install or become a second tray.
    if has("--settings") {
        settings::run();
        return;
    }
    // Multithreaded, so COM calls never pump window messages in the middle of a switch.
    // SAFETY: first COM call on this thread.
    unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) };
    // Without this Windows stretches the menu and icon as a bitmap on scaled screens.
    // SAFETY: called once, before any window exists.
    unsafe { _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };

    // The tray starts this with the place of its icon: left, top, right, bottom.
    if has("--menu") {
        let n: Vec<i32> = args.iter().filter_map(|a| a.parse().ok()).collect();
        if let [left, top, right, bottom] = n[..] {
            let icon = RECT {
                left,
                top,
                right,
                bottom,
            };
            if let Err(e) = flyout::run(icon) {
                files::log(&format!("tray menu not opened: {e}"));
            }
        }
        return;
    }
    if has("--list") {
        if let Err(e) = app::report(std::time::Duration::from_secs(2)) {
            println!("error: {e}");
        }
        return;
    }
    // --portable runs from where it is, without installing.
    if !has("--portable") {
        match files::install() {
            Ok(true) => return,
            Ok(false) => {}
            Err(e) => files::log(&format!("not installed ({e}); running from here")),
        }
    }
    // SAFETY: a named mutex held until the process ends.
    let _single = unsafe {
        let handle = CreateMutexW(None, true, w!("Local\\audiodeck-mini"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        handle
    };
    if let Err(e) = app::run() {
        files::log(&format!("stopped: {e}"));
    }
}
