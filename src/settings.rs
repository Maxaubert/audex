//! The settings window: a separate process (`--settings`) that lives only while it is open.
//! It reads the tray's status file and sends the tray what the user changed.

use crate::app::{TRAY_CLASS, WINDOW_DATA};
use crate::{files, panel};
use std::time::Duration;
use tauri::{Emitter, WebviewUrl, WebviewWindowBuilder};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COPYDATA,
};
use windows::core::{PCWSTR, w};

fn tray_window() -> Option<HWND> {
    // SAFETY: constant class name.
    unsafe { FindWindowW(TRAY_CLASS, PCWSTR::null()) }.ok()
}

/// The status as JSON text, or null when the tray is not running.
#[tauri::command(async)]
fn status() -> Option<String> {
    tray_window()?;
    std::fs::read_to_string(files::status_path()).ok()
}

/// Hand a change to the tray. It has been carried out when this returns.
#[tauri::command(async)]
fn send(command: panel::Command) -> Result<(), String> {
    let tray = tray_window().ok_or("audiodeck-mini is not running")?;
    let text = serde_json::to_vec(&command).map_err(|e| e.to_string())?;
    let data = COPYDATASTRUCT {
        dwData: WINDOW_DATA,
        cbData: text.len() as u32,
        lpData: text.as_ptr() as *mut _,
    };
    let mut taken = 0;
    // SAFETY: `data` and `text` outlive the call, which waits for the answer.
    unsafe {
        SendMessageTimeoutW(
            tray,
            WM_COPYDATA,
            WPARAM(0),
            LPARAM(&raw const data as isize),
            SMTO_ABORTIFHUNG,
            5000,
            Some(&mut taken),
        )
    };
    if taken == 1 {
        Ok(())
    } else {
        Err("audiodeck-mini did not answer".into())
    }
}

pub fn run() {
    // SAFETY: a named mutex held until the process ends.
    unsafe {
        let _single = CreateMutexW(None, true, w!("Local\\audiodeck-mini-settings"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
    }
    let result = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![status, send])
        .setup(|app| {
            WebviewWindowBuilder::new(app, "settings", WebviewUrl::default())
                .title(panel::TITLE)
                .inner_size(960.0, 640.0)
                .resizable(false)
                .maximizable(false)
                .decorations(false)
                .center()
                .background_color(tauri::window::Color(10, 13, 19, 255))
                .data_directory(files::webview_dir())
                .build()?;
            let handle = app.handle().clone();
            // The file changes only when something happened, so this is a cheap look.
            std::thread::spawn(move || {
                let mut last = status();
                loop {
                    std::thread::sleep(Duration::from_millis(200));
                    let now = status();
                    if now != last {
                        _ = handle.emit("status", &now);
                        last = now;
                    }
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = result {
        files::log(&format!("settings window: {e}"));
    }
}
