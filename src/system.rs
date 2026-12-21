//! Small Windows helpers: starting with Windows, saved app options and single instances.

use m68::backup::{data_dir, from_text, to_text};
use m68::protocol::Settings;
use m68::remap::Config;
use m68::store;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, io, ptr, thread};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HANDLE, HWND, SYSTEMTIME, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentProcessId, SetEvent, WaitForSingleObject, CREATE_NO_WINDOW,
};
use windows_sys::Win32::UI::Input::{RegisterRawInputDevices, RAWINPUTDEVICE, RIDEV_REMOVE};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, GetWindowThreadProcessId, SW_SHOWNORMAL,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "OpenM68";
/// Written by the installer (tools/installer/openm68.nsi).
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenM68";
/// The class name winit gives its windows.
const WINDOW_CLASS: &str = "Window Class";
const WINDOW_TITLE: &str = "OpenM68";

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// A name that only one process can hold at a time. Released when dropped or on exit.
pub struct Claim(HANDLE);

// Safe because a handle belongs to the whole process.
unsafe impl Send for Claim {}

impl Claim {
    /// Holds the name until the process has ended, when its windows are gone too.
    pub fn keep(self) {
        std::mem::forget(self);
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

/// Claims a name, unless it is taken.
pub fn claim(name: &str) -> Option<Claim> {
    unsafe {
        let handle = CreateMutexW(ptr::null(), 0, wide(name).as_ptr());
        let taken = GetLastError() == ERROR_ALREADY_EXISTS;
        (!handle.is_null()).then_some(Claim(handle)).filter(|_| !taken)
    }
}

/// Claims a name, waiting up to 30 seconds for another process to release it.
pub fn wait_to_claim(name: &str) -> Option<Claim> {
    for _ in 0..300 {
        if let Some(claim) = claim(name) {
            return Some(claim);
        }
        thread::sleep(Duration::from_millis(100));
    }
    None
}

/// Lets the tray ask the settings window to show the update.
pub struct ShowUpdate(HANDLE);

// Safe because an event can be used from any thread.
unsafe impl Send for ShowUpdate {}
unsafe impl Sync for ShowUpdate {}

impl ShowUpdate {
    /// The request is kept only while a process has this open, so the tray never drops it.
    pub fn open() -> Self {
        ShowUpdate(unsafe { CreateEventW(ptr::null(), 0, 0, wide("openm68-show-update").as_ptr()) })
    }

    pub fn ask(&self) {
        unsafe { SetEvent(self.0) };
    }

    /// True once after each request.
    pub fn asked(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

/// Opens a web page in the default browser.
pub fn open_page(address: &str) {
    let (verb, address) = (wide("open"), wide(address));
    unsafe {
        ShellExecuteW(ptr::null_mut(), verb.as_ptr(), address.as_ptr(), ptr::null(), ptr::null(), SW_SHOWNORMAL)
    };
}

/// Runs a command-line program without showing its window.
pub fn hidden(command: &mut Command) -> &mut Command {
    command.creation_flags(CREATE_NO_WINDOW)
}

pub fn unix_time() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

pub fn settings_window() -> Option<HWND> {
    let window = unsafe { FindWindowW(wide(WINDOW_CLASS).as_ptr(), wide(WINDOW_TITLE).as_ptr()) };
    (!window.is_null()).then_some(window)
}

/// Stops the copy of all mouse and keyboard input (Raw Input) that the window library, winit,
/// asks Windows for when it starts. The window does not use it, and at high polling rates it
/// slows down the whole PC's mouse input while the window is in front.
pub fn stop_raw_input() {
    let stop = |usage| RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: usage,
        dwFlags: RIDEV_REMOVE,
        hwndTarget: ptr::null_mut(),
    };
    let devices = [stop(0x02), stop(0x06)]; // mouse and keyboard
    unsafe { RegisterRawInputDevices(devices.as_ptr(), 2, std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
}

/// Whether the window in front belongs to this process.
pub fn settings_in_front() -> bool {
    let mut process = 0;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut process);
        process == GetCurrentProcessId()
    }
}

/// Waits up to 5 seconds, so that a closing window is not mistaken for an open one.
pub fn wait_until_window_closed() {
    for _ in 0..50 {
        if settings_window().is_none() {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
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
            write_text(RUN_KEY, RUN_NAME, &format!("\"{}\" --tray", program.display()));
        }
    }
}

/// Keeps the version in Windows' list of installed apps right after the app updated itself.
/// Does nothing for a copy that was not put there by the installer (docs/installer.md).
pub fn record_version() {
    let program = std::env::current_exe().ok();
    let Some(folder) = program.as_ref().and_then(|p| p.parent()).and_then(|f| f.to_str()) else { return };
    let installed = read_text(UNINSTALL_KEY, "InstallLocation");
    if !installed.is_some_and(|i| i.to_lowercase() == folder.to_lowercase()) {
        return;
    }
    let version = env!("CARGO_PKG_VERSION");
    if read_text(UNINSTALL_KEY, "DisplayVersion").as_deref() != Some(version) {
        write_text(UNINSTALL_KEY, "DisplayVersion", version);
    }
}

fn read_text(key: &str, name: &str) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut size = std::mem::size_of_val(&text) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            text.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let end = text.iter().position(|c| *c == 0)?;
    (result == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&text[..end]))
}

fn write_text(key: &str, name: &str, text: &str) {
    let text = wide(text);
    let size = (text.len() * 2) as u32;
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            REG_SZ,
            text.as_ptr().cast(),
            size,
        )
    };
}

pub fn save(name: &str, text: &str) {
    // Losing these files only affects convenience, so errors are not shown.
    if let Some(dir) = data_dir() {
        let _ = fs::create_dir_all(&dir);
        let _ = fs::write(dir.join(name), text);
    }
}

pub fn load(name: &str) -> Option<String> {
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

/// The button choices. An error means that there may be some, so they must not be replaced.
pub fn load_buttons() -> io::Result<Config> {
    Ok(store::read(&buttons_file()?)?.map(|t| Config::from_text(&t)).unwrap_or_default())
}

/// Changes the saved button choices, unless they cannot be read or written.
pub fn change_buttons(change: impl FnOnce(&mut Config)) -> io::Result<()> {
    let mut config = load_buttons()?;
    change(&mut config);
    store::write(&buttons_file()?, &config.to_text())
}

fn buttons_file() -> io::Result<PathBuf> {
    Ok(data_dir().ok_or(io::ErrorKind::NotFound)?.join("buttons.txt"))
}

fn now() -> String {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    let month = MONTHS.get((t.wMonth as usize).wrapping_sub(1)).unwrap_or(&"?");
    format!("{} {} {}, {:02}:{:02}", t.wDay, month, t.wYear, t.wHour, t.wMinute)
}
