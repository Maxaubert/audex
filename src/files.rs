//! Config, log, start with Windows and self-install.

use crate::core::{Entry, import_audiodeck};
use crate::panel::Theme;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, MB_ICONINFORMATION, MB_OK, MessageBoxW, PostMessageW, WM_CLOSE,
};
use windows::core::{PCWSTR, w};

const NAME: &str = "audex";
/// What this program was called before 0.3.0.
const OLD_NAME: &str = "audiodeck-mini";
const OLD_VALUE: PCWSTR = w!("audiodeck-mini");
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("audex");
/// Where Task Manager and Windows Settings keep "off" for a program; the Run value stays.
const BLOCK_KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const LOG_LIMIT: u64 = 64 * 1024;

fn folder(variable: &str, name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(variable).unwrap_or_default()).join(name)
}

#[derive(Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub theme: Theme,
    /// Taken over from AudioDeck and not yet written to disk.
    #[serde(skip)]
    pub imported: bool,
    /// The file is there but cannot be read now, so it must not be written over.
    #[serde(skip)]
    pub read_only: bool,
}

/// What the tray tells the settings window.
pub fn status_path() -> PathBuf {
    folder("APPDATA", NAME).join("status.json")
}

/// Where the settings window's web view keeps its own files.
pub fn webview_dir() -> PathBuf {
    folder("LOCALAPPDATA", NAME).join("webview")
}

fn config_path() -> PathBuf {
    folder("APPDATA", NAME).join("config.json")
}

/// The saved order; on the first run AudioDeck's order, if it is there.
pub fn load() -> Config {
    use std::io::ErrorKind;
    let bad = |why: String| {
        // Keep the unreadable file for the user instead of writing over it.
        log(&format!(
            "config unreadable ({why}), saved as config.bad.json"
        ));
        _ = std::fs::rename(
            config_path(),
            config_path().with_file_name("config.bad.json"),
        );
        Config::default()
    };
    match std::fs::read_to_string(config_path()) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| bad(e.to_string())),
        Err(e) if e.kind() == ErrorKind::InvalidData => bad(e.to_string()),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let old = std::fs::read_to_string(folder("APPDATA", "audiodeck").join("config.json"));
            let entries = old.map(|t| import_audiodeck(&t)).unwrap_or_default();
            Config {
                imported: !entries.is_empty(),
                entries,
                ..Config::default()
            }
        }
        Err(e) => {
            log(&format!(
                "config cannot be read, changes are not saved: {e}"
            ));
            Config {
                read_only: true,
                ..Config::default()
            }
        }
    }
}

/// Write beside the file, then swap, so nobody ever reads half a file. False if it failed.
pub fn write_json(path: PathBuf, value: &impl Serialize) -> bool {
    let result = (|| -> std::io::Result<()> {
        std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
        let temp = path.with_extension("tmp");
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(&serde_json::to_vec_pretty(value)?)?;
        // Without this a power cut can keep the swap and lose the contents.
        file.sync_all()?;
        drop(file);
        std::fs::rename(temp, &path)
    })();
    if let Err(e) = &result {
        log(&format!("{} not saved: {e}", path.display()));
    }
    result.is_ok()
}

pub fn save(config: &Config) {
    if !config.read_only {
        write_json(config_path(), config);
    }
}

pub fn log(line: &str) {
    let dir = folder("APPDATA", NAME);
    let path = dir.join("log.txt");
    _ = std::fs::create_dir_all(&dir);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > LOG_LIMIT) {
        _ = std::fs::rename(&path, dir.join("log.old.txt"));
    }
    // SAFETY: returns a plain struct.
    let t = unsafe { GetLocalTime() };
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        _ = writeln!(
            file,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {line}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
        );
    }
}

pub fn installed_exe() -> PathBuf {
    folder("LOCALAPPDATA", NAME).join("audex.exe")
}

pub fn autostart() -> bool {
    starts(RUN_VALUE)
}

fn starts(value: PCWSTR) -> bool {
    let mut block = [0u8; 64];
    let mut size = block.len() as u32;
    // SAFETY: a size-only query of our own value, and a read into a buffer of `size` bytes.
    unsafe {
        let blocked = RegGetValueW(
            HKEY_CURRENT_USER,
            BLOCK_KEY,
            value,
            RRF_RT_REG_BINARY,
            None,
            Some(block.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .is_ok()
            && block[0] % 2 == 1;
        !blocked
            && RegGetValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                value,
                RRF_RT_REG_SZ,
                None,
                None,
                None,
            )
            .is_ok()
    }
}

pub fn set_autostart(on: bool) {
    // SAFETY: the value is a terminated UTF-16 string and its length is given in bytes.
    let result = unsafe {
        if on {
            // Run with --portable and never installed: start this copy, not a missing file.
            let exe = Some(installed_exe()).filter(|p| p.exists());
            let exe = exe.or_else(|| std::env::current_exe().ok());
            let command = format!("\"{}\"", exe.unwrap_or_default().display());
            let wide: Vec<u16> = command.encode_utf16().chain([0]).collect();
            // Not being there is the normal case.
            _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, BLOCK_KEY, RUN_VALUE);
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                RUN_VALUE,
                REG_SZ.0,
                Some(wide.as_ptr().cast()),
                (wide.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE)
        }
    };
    if result.is_err() {
        log(&format!("start with Windows not changed: {result:?}"));
    }
}

/// Try for up to five seconds: a program that is closing holds its files for a moment.
fn patiently(mut done: impl FnMut() -> bool) -> bool {
    (0..100).any(|_| {
        done() || {
            std::thread::sleep(Duration::from_millis(50));
            false
        }
    })
}

/// Move the saved order from the old name's folder, unless there is one already.
fn keep_data(old: &Path, new: &Path) -> bool {
    !old.exists() || new.exists() || patiently(|| std::fs::rename(old, new).is_ok())
}

/// Replace a copy installed under the old name: close it, keep its order and remove it.
/// Returns if it started with Windows, or None when there is no such copy.
fn take_over() -> Option<bool> {
    let home = folder("LOCALAPPDATA", OLD_NAME);
    if !home.is_absolute() || !home.join("audiodeck-mini.exe").exists() {
        return None;
    }
    let closed = patiently(|| {
        // SAFETY: asks a window to close; if it is gone, the call only fails.
        unsafe {
            FindWindowW(OLD_VALUE, PCWSTR::null())
                .map(|old| _ = PostMessageW(Some(old), WM_CLOSE, WPARAM(0), LPARAM(0)))
                .is_err()
        }
    });
    let kept = keep_data(&folder("APPDATA", OLD_NAME), &folder("APPDATA", NAME));
    let started = starts(OLD_VALUE);
    // SAFETY: deletes our own values by their constant names.
    unsafe {
        _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, OLD_VALUE);
        _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, BLOCK_KEY, OLD_VALUE);
    }
    let removed = patiently(|| std::fs::remove_dir_all(&home).is_ok());
    log(&format!(
        "taken over from {OLD_NAME}: closed={closed} order kept={kept} removed={removed}"
    ));
    Some(started)
}

/// Run from a download: copy into place, start that copy, and tell the caller to exit.
/// Returns false when already running from the installed place.
pub fn install() -> std::io::Result<bool> {
    let here = std::env::current_exe()?;
    let there = installed_exe();
    if here
        .to_string_lossy()
        .eq_ignore_ascii_case(&there.to_string_lossy())
    {
        return Ok(false);
    }
    let first = !there.exists();
    let started = take_over();
    std::fs::create_dir_all(there.parent().unwrap_or(&there))?;
    if let Err(e) = std::fs::copy(&here, &there) {
        if first {
            return Err(e);
        }
        // SAFETY: constant strings.
        unsafe {
            MessageBoxW(
                None,
                w!("Choose Quit in the Audex tray menu, then run this file again."),
                w!("Audex is still running"),
                MB_OK | MB_ICONINFORMATION,
            )
        };
        return Ok(true);
    }
    if first && started.unwrap_or(true) {
        set_autostart(true);
    }
    std::process::Command::new(there).spawn()?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_moves_to_the_new_name_once() {
        let root = std::env::temp_dir().join(format!("audex-test-{}", std::process::id()));
        let (old, new) = (root.join("old"), root.join("new"));
        let order = new.join("config.json");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("config.json"), "first").unwrap();
        assert!(keep_data(&old, &new));
        assert_eq!(std::fs::read_to_string(&order).unwrap(), "first");
        assert!(!old.exists());
        // An old copy that shows up later must not replace the order in use.
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("config.json"), "second").unwrap();
        assert!(keep_data(&old, &new));
        assert_eq!(std::fs::read_to_string(&order).unwrap(), "first");
        std::fs::remove_dir_all(root).unwrap();
    }
}
