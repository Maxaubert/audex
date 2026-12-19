//! Config, log, start with Windows and self-install.

use crate::core::{Entry, import_audiodeck};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::{PCWSTR, w};

const NAME: &str = "audiodeck-mini";
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("audiodeck-mini");
const LOG_LIMIT: u64 = 64 * 1024;

fn folder(variable: &str, name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(variable).unwrap_or_default()).join(name)
}

#[derive(Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub entries: Vec<Entry>,
}

fn config_path() -> PathBuf {
    folder("APPDATA", NAME).join("config.json")
}

/// The saved order; on the first run AudioDeck's order, if it is there.
pub fn load() -> Config {
    match std::fs::read_to_string(config_path()) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
            // Keep the unreadable file for the user instead of writing over it.
            log(&format!(
                "config unreadable ({e}), saved as config.bad.json"
            ));
            _ = std::fs::rename(
                config_path(),
                config_path().with_file_name("config.bad.json"),
            );
            Config::default()
        }),
        Err(_) => {
            let old = std::fs::read_to_string(folder("APPDATA", "audiodeck").join("config.json"));
            Config {
                entries: old.map(|t| import_audiodeck(&t)).unwrap_or_default(),
            }
        }
    }
}

/// Write beside the file, then swap, so a crash never leaves half a config.
pub fn save(config: &Config) {
    let path = config_path();
    let result = (|| -> std::io::Result<()> {
        std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
        let temp = path.with_extension("tmp");
        std::fs::write(&temp, serde_json::to_vec_pretty(config)?)?;
        std::fs::rename(temp, &path)
    })();
    if let Err(e) = result {
        log(&format!("config not saved: {e}"));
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
    folder("LOCALAPPDATA", NAME).join("audiodeck-mini.exe")
}

pub fn autostart() -> bool {
    // SAFETY: a size-only query of our own value.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            RUN_VALUE,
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
            let command = format!("\"{}\"", installed_exe().display());
            let wide: Vec<u16> = command.encode_utf16().chain([0]).collect();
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
    std::fs::create_dir_all(there.parent().unwrap_or(&there))?;
    std::fs::copy(&here, &there)?;
    if first {
        set_autostart(true);
    }
    std::process::Command::new(there).spawn()?;
    Ok(true)
}
