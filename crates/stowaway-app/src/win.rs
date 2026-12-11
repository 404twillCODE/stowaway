//! Minimal Win32 helpers for hiding/showing the main window (needed for the tray, because a
//! hidden window receives no redraws and so cannot service its own "show" request).

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub const TITLE: &str = "Launched";

fn find() -> HWND {
    let t = wide(TITLE);
    unsafe { FindWindowW(std::ptr::null(), t.as_ptr()) }
}

pub fn hide_window() {
    let h = find();
    if !h.is_null() {
        unsafe { ShowWindow(h, SW_HIDE) };
    }
}

pub fn show_window() {
    let h = find();
    if !h.is_null() {
        unsafe {
            ShowWindow(h, SW_SHOW);
            ShowWindow(h, SW_RESTORE);
            SetForegroundWindow(h);
        }
    }
}

/// Refresh rate of the primary display in Hz (60 when it cannot be read).
pub fn refresh_rate_hz() -> u32 {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS,
    };
    // SAFETY: DEVMODEW is plain data; dmSize is set as the API requires.
    unsafe {
        let mut dm: DEVMODEW = std::mem::zeroed();
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut dm) != 0
            && dm.dmDisplayFrequency > 1
        {
            return dm.dmDisplayFrequency;
        }
    }
    60
}
