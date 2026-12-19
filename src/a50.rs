//! Listens to the Astro A50 base. It opens that one HID interface and no other, so a
//! stuck controller elsewhere on USB cannot block it.

use crate::core::{A50_USB, Headset};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE, HWND, LPARAM,
    WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{GUID, PCWSTR, Result};

const HID_INTERFACE: GUID = GUID::from_u128(0x4d1e55b2_f16f_11cf_88cb_001111000030);
const REPORT: usize = 64;
/// The only question this program asks: battery and dock state. Never ask for type 0x12: on
/// 2026-12-19 the headset went silent on the PC both times it was asked. Only listen for it.
const BATTERY: u8 = 0x06;
/// The base reports changes itself; this query is only the safety net.
const ASK_EVERY: Duration = Duration::from_secs(5);

/// The path of the base's control interface, found by name only: no device is opened.
fn find_path() -> Option<Vec<u16>> {
    let wanted = format!("{A50_USB}&mi_08");
    // SAFETY: SetupDi calls with buffers sized by the first call.
    unsafe {
        let set = SetupDiGetClassDevsW(
            Some(&HID_INTERFACE),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .ok()?;
        let mut found = None;
        for index in 0.. {
            let mut item = SP_DEVICE_INTERFACE_DATA {
                cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(set, None, &HID_INTERFACE, index, &mut item).is_err() {
                break;
            }
            let mut size = 0;
            _ = SetupDiGetDeviceInterfaceDetailW(set, &item, None, 0, Some(&mut size), None);
            let mut buffer = vec![0u32; (size as usize).div_ceil(4).max(2)];
            let detail = buffer
                .as_mut_ptr()
                .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &item, Some(detail), size, None, None).is_ok()
            {
                let start = std::ptr::addr_of!((*detail).DevicePath).cast::<u16>();
                let len = (0..).take_while(|&i| *start.add(i) != 0).count();
                let path = std::slice::from_raw_parts(start, len);
                if String::from_utf16_lossy(path)
                    .to_ascii_lowercase()
                    .contains(&wanted)
                {
                    found = Some(path.iter().copied().chain([0]).collect());
                    break;
                }
            }
        }
        _ = SetupDiDestroyDeviceInfoList(set);
        found
    }
}

/// An overlapped call is under way if it finished or is pending. After any other
/// error its event never fires, so it must not be waited for.
fn started(call: Result<()>) -> bool {
    call.map_or_else(|e| e.code() == ERROR_IO_PENDING.to_hresult(), |()| true)
}

struct Base {
    device: HANDLE,
    read_done: HANDLE,
    write_done: HANDLE,
}

impl Drop for Base {
    fn drop(&mut self) {
        // SAFETY: handles we opened and have not closed.
        unsafe {
            _ = CancelIoEx(self.device, None);
            _ = CloseHandle(self.device);
            _ = CloseHandle(self.read_done);
            _ = CloseHandle(self.write_done);
        }
    }
}

impl Base {
    fn open(path: &[u16]) -> Result<Self> {
        // SAFETY: `path` is a terminated string.
        unsafe {
            let device = CreateFileW(
                PCWSTR(path.as_ptr()),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            )?;
            Ok(Self {
                device,
                read_done: CreateEventW(None, true, false, PCWSTR::null())?,
                write_done: CreateEventW(None, true, false, PCWSTR::null())?,
            })
        }
    }

    /// A read-only GET. Gives up after a second so a stuck base cannot hang us.
    fn ask(&self, kind: u8) -> bool {
        let mut query = [0u8; REPORT];
        query[..6].copy_from_slice(&[0x02, 0x0c, 0x03, 0x00, kind, 0x0c]);
        let mut io = OVERLAPPED {
            hEvent: self.write_done,
            ..Default::default()
        };
        // SAFETY: `query` and `io` live until the write finished or was cancelled and reaped.
        unsafe {
            _ = ResetEvent(self.write_done);
            if !started(WriteFile(self.device, Some(&query), None, Some(&mut io))) {
                return false;
            }
            if WaitForSingleObject(self.write_done, 1000) != WAIT_OBJECT_0 {
                _ = CancelIoEx(self.device, Some(&io));
            }
            let mut written = 0;
            GetOverlappedResult(self.device, &io, &mut written, true).is_ok()
        }
    }

    /// Read reports until the device fails, keeping `state` current.
    fn listen(&self, state: &Mutex<Headset>, notify: &dyn Fn()) {
        if !self.ask(BATTERY) {
            return;
        }
        let mut buffer = [0u8; REPORT];
        let mut io = OVERLAPPED {
            hEvent: self.read_done,
            ..Default::default()
        };
        let mut pending = false;
        let mut next_ask = Instant::now() + ASK_EVERY;
        // SAFETY: `buffer` and `io` outlive the pending read; it is cancelled and reaped before return.
        unsafe {
            loop {
                if !pending {
                    _ = ResetEvent(self.read_done);
                    if !started(ReadFile(
                        self.device,
                        Some(&mut buffer),
                        None,
                        Some(&mut io),
                    )) {
                        return;
                    }
                    pending = true;
                }
                let wait = next_ask
                    .saturating_duration_since(Instant::now())
                    .as_millis() as u32;
                if WaitForSingleObject(self.read_done, wait) == WAIT_OBJECT_0 {
                    let mut read = 0;
                    pending = false;
                    if GetOverlappedResult(self.device, &io, &mut read, false).is_err() {
                        return;
                    }
                    let changed = state
                        .lock()
                        .is_ok_and(|mut s| s.apply(&buffer[..read as usize]));
                    if changed {
                        notify();
                    }
                } else {
                    if !self.ask(BATTERY) {
                        break;
                    }
                    next_ask = Instant::now() + ASK_EVERY;
                }
            }
            if pending {
                _ = CancelIoEx(self.device, Some(&io));
                let mut read = 0;
                _ = GetOverlappedResult(self.device, &io, &mut read, true);
            }
        }
    }
}

/// Run the listener on its own thread; post `message` to `window` on every change.
pub fn spawn(window: isize, message: u32) -> Arc<Mutex<Headset>> {
    let state = Arc::new(Mutex::new(Headset::default()));
    let shared = state.clone();
    std::thread::spawn(move || {
        let notify = || {
            // SAFETY: posting to a window handle is safe from any thread.
            unsafe {
                _ = PostMessageW(Some(HWND(window as *mut _)), message, WPARAM(0), LPARAM(0))
            };
        };
        loop {
            if let Some(Ok(base)) = find_path().map(|p| Base::open(&p)) {
                base.listen(&shared, &notify);
                // Unplugged or asleep: forget what it said.
                if let Ok(mut s) = shared.lock()
                    && *s != Headset::default()
                {
                    *s = Headset::default();
                    notify();
                }
            }
            std::thread::sleep(ASK_EVERY);
        }
    });
    state
}
