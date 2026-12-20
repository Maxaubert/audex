//! The tray menu: a small drawn panel above the icon, in its own short-lived process
//! (`--menu`), so the tray never loads the drawing libraries.

mod draw;
mod look;

use crate::app::{TRAY_CLASS, WM_MENU_CLOSED, open_settings};
use crate::{files, panel};
use draw::{Button, Canvas, HEIGHT, MARGIN, View, WIDTH};
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromRect,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, Result, w};

const MENU_CLASS: PCWSTR = w!("audex-menu");
const TICK: usize = 1;
const TICK_MS: u32 = 33;
const OPEN_MS: f32 = 140.0;
/// Space between the panel and the icon, and the edge of the screen. Pixels at 100%.
const GAP: f32 = 10.0;

struct Menu {
    canvas: Canvas,
    view: View,
    scale: f32,
    at: POINT,
    opened: u64,
    ticks: u32,
    /// Windows is set to show no animations.
    still: bool,
    leaving: bool,
}

thread_local! {
    static MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
}

/// Where the panel goes: centred over the icon, on the side of it that has room,
/// and always inside the work area. Everything in screen pixels.
fn place(icon: &RECT, work: &RECT, width: i32, height: i32, gap: i32) -> POINT {
    let low = |edge: i32, size: i32, end: i32| (end - size - gap).max(edge + gap);
    let x = (icon.left + icon.right - width) / 2;
    let above = icon.top.min(work.bottom) - height - gap;
    let y = if above >= work.top {
        above
    } else {
        icon.bottom.max(work.top) + gap
    };
    POINT {
        x: x.clamp(work.left + gap, low(work.left, width, work.right)),
        y: y.clamp(work.top + gap, low(work.top, height, work.bottom)),
    }
}

fn read_status() -> Option<panel::Status> {
    let text = std::fs::read_to_string(files::status_path()).ok()?;
    serde_json::from_str(&text).ok()
}

impl Menu {
    fn paint(&mut self, window: HWND) -> Result<()> {
        // SAFETY: returns a number.
        let age = unsafe { GetTickCount64() } - self.opened;
        let shown = if self.still {
            1.0
        } else {
            1.0 - (1.0 - (age as f32 / OPEN_MS).min(1.0)).powi(3)
        };
        self.view.time = if self.still { 0.0 } else { age as f32 / 1000.0 };
        let (dc, size) = self.canvas.paint(&self.view, self.scale)?;
        let margin = (MARGIN * self.scale) as i32;
        let at = POINT {
            x: self.at.x - margin,
            y: self.at.y - margin + ((1.0 - shown) * 10.0 * self.scale) as i32,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: (shown * 255.0) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        // SAFETY: `dc` holds a bitmap of `size`; every pointer lives through the call.
        unsafe {
            UpdateLayeredWindow(
                window,
                None,
                Some(&at),
                Some(&size),
                Some(dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }

    fn point(&self, lparam: LPARAM) -> (f32, f32) {
        let x = (lparam.0 & 0xffff) as i16 as f32 / self.scale - MARGIN;
        let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32 / self.scale - MARGIN;
        (x, y)
    }

    fn button_at(&self, lparam: LPARAM) -> Option<Button> {
        let (x, y) = self.point(lparam);
        Button::ALL.into_iter().find(|b| b.holds(x, y))
    }

    /// The shadow is part of the window, but a click there is meant for what is under it.
    fn on_shadow(&self, lparam: LPARAM) -> bool {
        let (x, y) = self.point(lparam);
        !(0.0..WIDTH).contains(&x) || !(0.0..HEIGHT).contains(&y)
    }
}

fn with<T>(work: impl FnOnce(&mut Menu) -> T) -> Option<T> {
    MENU.with(|m| m.try_borrow_mut().ok()?.as_mut().map(work))
}

fn paint(window: HWND) {
    if let Some(Err(e)) = with(|m| m.paint(window)) {
        files::log(&format!("tray menu not drawn: {e}"));
        close(window);
    }
}

fn close(window: HWND) {
    // Closing takes the focus away, which would ask to close again.
    with(|m| m.leaving = true);
    // SAFETY: our own window.
    unsafe { _ = DestroyWindow(window) };
}

/// Something else was clicked. The tray hears about it, because that click may be on its
/// icon, and then must not open the menu again.
fn click_away(window: HWND) {
    // SAFETY: posts to the tray's window.
    unsafe {
        if let Ok(tray) = FindWindowW(TRAY_CLASS, PCWSTR::null()) {
            _ = PostMessageW(Some(tray), WM_MENU_CLOSED, WPARAM(0), LPARAM(0));
        }
    }
    close(window);
}

fn press(window: HWND, button: Button) {
    match button {
        Button::Settings => open_settings(),
        // SAFETY: asks the tray's window to close, which ends the tray.
        Button::Quit => unsafe {
            if let Ok(tray) = FindWindowW(TRAY_CLASS, PCWSTR::null()) {
                _ = PostMessageW(Some(tray), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        },
    }
    close(window);
}

fn tick(window: HWND) {
    let outside = with(|m| {
        m.ticks += 1;
        if m.ticks % 6 == 0
            && let Some(status) = read_status()
        {
            m.view.status = status;
        }
    })
    // SAFETY: plain state queries. Windows may refuse to give us the focus; then a click
    // elsewhere does not reach us as a lost focus, so look for it here.
    .is_some_and(|()| unsafe {
        let down = |key: VIRTUAL_KEY| GetAsyncKeyState(key.0 as i32) < 0;
        let mut at = POINT::default();
        GetForegroundWindow() != window
            && (down(VK_LBUTTON) || down(VK_RBUTTON))
            && GetCursorPos(&mut at).is_ok()
            && WindowFromPoint(at) != window
    });
    if outside {
        click_away(window);
    } else {
        paint(window);
    }
}

fn key(window: HWND, key: VIRTUAL_KEY) {
    let chosen = with(|m| match key {
        VK_TAB | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => {
            m.view.focus = Some(match m.view.focus {
                Some(Button::Settings) => Button::Quit,
                _ => Button::Settings,
            });
            None
        }
        VK_RETURN | VK_SPACE => m.view.focus,
        _ => None,
    });
    match chosen.flatten() {
        Some(button) => press(window, button),
        None if key == VK_ESCAPE => close(window),
        None => paint(window),
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: standard window procedure on our own window.
    unsafe {
        match message {
            WM_TIMER => tick(window),
            WM_MOUSEMOVE => {
                let hit = with(|m| {
                    let hit = m.button_at(lparam);
                    let changed = m.view.hover != hit;
                    m.view.hover = hit;
                    (hit, changed)
                });
                let (hit, changed) = hit.unwrap_or_default();
                let cursor = if hit.is_some() { IDC_HAND } else { IDC_ARROW };
                SetCursor(LoadCursorW(None, cursor).ok());
                if changed {
                    _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: window,
                        dwHoverTime: 0,
                    });
                    paint(window);
                }
            }
            WM_MOUSELEAVE => {
                with(|m| m.view.hover = None);
                paint(window);
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN if with(|m| m.on_shadow(lparam)) == Some(true) => {
                click_away(window)
            }
            WM_LBUTTONUP => {
                if let Some(button) = with(|m| m.button_at(lparam)).flatten() {
                    press(window, button);
                }
            }
            WM_KEYDOWN => key(window, VIRTUAL_KEY(wparam.0 as u16)),
            WM_ACTIVATE if wparam.0 as u32 & 0xffff == WA_INACTIVE => {
                if with(|m| !m.leaving) == Some(true) {
                    click_away(window);
                }
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(window, message, wparam, lparam),
        }
        LRESULT(0)
    }
}

/// `icon` is the tray icon's place on the screen.
pub fn run(icon: RECT) -> Result<()> {
    // SAFETY: creates one window and runs its message loop.
    unsafe {
        // Two quick clicks: one menu is enough.
        if FindWindowW(MENU_CLASS, PCWSTR::null()).is_ok() {
            return Ok(());
        }
        let monitor = MonitorFromRect(&icon, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        _ = GetMonitorInfoW(monitor, &mut info);
        let (mut dpi, mut dpi_y) = (96, 96);
        _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        let scale = dpi as f32 / 96.0;
        let pixels = |v: f32| (v * scale).round() as i32;

        let mut animate = BOOL(1);
        _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut animate).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let status = read_status().unwrap_or_default();
        let menu = Menu {
            canvas: Canvas::new(status.theme)?,
            view: View::new(status),
            scale,
            at: place(
                &icon,
                &info.rcWork,
                pixels(WIDTH),
                pixels(HEIGHT),
                pixels(GAP),
            ),
            opened: GetTickCount64(),
            ticks: 0,
            still: !animate.as_bool(),
            leaving: false,
        };
        MENU.set(Some(menu));

        let instance = GetModuleHandleW(None)?;
        let class = MENU_CLASS;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        });
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class,
            &HSTRING::from(panel::MENU_TITLE),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        paint(window);
        _ = ShowWindow(window, SW_SHOW);
        _ = SetForegroundWindow(window);
        SetTimer(Some(window), TICK, TICK_MS, None);

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        MENU.set(None);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: RECT = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };

    fn at(left: i32, top: i32, work: RECT) -> (i32, i32) {
        let icon = RECT {
            left,
            top,
            right: left + 24,
            bottom: top + 40,
        };
        let p = place(&icon, &work, 300, 280, 10);
        (p.x, p.y)
    }

    #[test]
    fn opens_above_an_icon_at_the_bottom() {
        assert_eq!(at(1000, 1040, SCREEN), (862, 750));
    }

    #[test]
    fn stays_on_the_screen_at_the_right_edge() {
        assert_eq!(at(1890, 1040, SCREEN), (1610, 750));
    }

    #[test]
    fn opens_below_an_icon_at_the_top_and_works_left_of_the_main_screen() {
        let work = RECT {
            left: -1920,
            top: 40,
            right: 0,
            bottom: 1080,
        };
        assert_eq!(at(-1000, 0, work), (-1138, 50));
    }

    #[test]
    fn a_screen_smaller_than_the_menu_does_not_crash() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 200,
            bottom: 100,
        };
        assert_eq!(at(100, 60, work), (10, 10));
    }
}
