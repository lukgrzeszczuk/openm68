//! Small Windows helpers: starting with Windows, saved app options and single instances.

use m68::backup::{data_dir, from_text, to_text};
use m68::protocol::Settings;
use std::{fs, ptr};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HWND, SYSTEMTIME};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "OpenM68";
/// The class name winit gives its windows.
const WINDOW_CLASS: &str = "Window Class";
const WINDOW_TITLE: &str = "OpenM68";

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// True for the first process that claims this name. The claim lasts until it exits.
pub fn claim(name: &str) -> bool {
    // The handle is deliberately kept open for the life of the process.
    unsafe {
        let handle = CreateMutexW(ptr::null(), 0, wide(name).as_ptr());
        !handle.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
    }
}

pub fn settings_window() -> Option<HWND> {
    let window = unsafe { FindWindowW(wide(WINDOW_CLASS).as_ptr(), wide(WINDOW_TITLE).as_ptr()) };
    (!window.is_null()).then_some(window)
}

pub fn autostart_enabled() -> bool {
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            wide(RUN_NAME).as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
        ) == ERROR_SUCCESS
    }
}

/// Moves the "Start with Windows" entry of early test builds, called M68 Control.
pub fn migrate_autostart() {
    let (key, old) = (wide(RUN_KEY), wide("M68 Control"));
    let had_old = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            old.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
        ) == ERROR_SUCCESS
    };
    if had_old {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), old.as_ptr()) };
        set_autostart(true);
    }
}

pub fn set_autostart(on: bool) {
    let (key, name) = (wide(RUN_KEY), wide(RUN_NAME));
    unsafe {
        if !on {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
        } else if let Ok(program) = std::env::current_exe() {
            let command = wide(&format!("\"{}\" --tray", program.display()));
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * 2) as u32,
            );
        }
    }
}

fn save(name: &str, text: &str) {
    // Losing these files only affects convenience, so errors are not shown.
    if let Some(dir) = data_dir() {
        let _ = fs::create_dir_all(&dir);
        let _ = fs::write(dir.join(name), text);
    }
}

fn load(name: &str) -> Option<String> {
    fs::read_to_string(data_dir()?.join(name)).ok()
}

pub fn load_theme() -> i32 {
    load("theme.txt").and_then(|t| t.trim().parse().ok()).filter(|t| (0..=2).contains(t)).unwrap_or(0)
}

pub fn save_theme(choice: i32) {
    save("theme.txt", &choice.to_string());
}

/// Remembers the settings so they can be shown over wireless. Returns the time used.
pub fn save_last_read(settings: &Settings) -> String {
    let when = now();
    save("last-read.txt", &format!("when={when}\n{}", to_text(settings)));
    when
}

pub fn load_last_read() -> Option<(String, Settings)> {
    let text = load("last-read.txt")?;
    let when = text.lines().next()?.strip_prefix("when=")?.to_string();
    Some((when, from_text(&text)?))
}

/// Remembers the last battery level, shared by the window and the tray. Returns the time used.
pub fn save_battery(level: u8) -> String {
    let when = now();
    save("battery.txt", &format!("level={level}\nwhen={when}\n"));
    when
}

/// The last battery level read and when it was read.
pub fn load_battery() -> Option<(u8, String)> {
    let text = load("battery.txt")?;
    let mut lines = text.lines();
    let level = lines.next()?.strip_prefix("level=")?.parse().ok().filter(|l| *l <= 100)?;
    let when = lines.next()?.strip_prefix("when=")?.to_string();
    Some((level, when))
}

fn now() -> String {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    let month = MONTHS.get((t.wMonth as usize).wrapping_sub(1)).unwrap_or(&"?");
    format!("{} {} {}, {:02}:{:02}", t.wDay, month, t.wYear, t.wHour, t.wMinute)
}
