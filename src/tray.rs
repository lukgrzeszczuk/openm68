//! The small program that stays in the notification area. It talks to the mouse only to
//! read the battery level, once a minute, while the cable is connected and the settings
//! window is closed (the window reads it itself while open). It also remaps the buttons.

use crate::system::{self, wide, ShowUpdate};
use crate::updater;
use m68::hid::{Connection, Finder};
use m68::hook::{is_m68, Hook};
use m68::mouse;
use m68::protocol::reports_battery;
use std::cell::{Cell, RefCell};
use std::sync::OnceLock;
use std::time::Duration;
use std::{mem, ptr, thread};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_USER, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETVERSION, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TRAY_EVENT: u32 = WM_APP + 1;
/// Sent by the battery thread after each check, so the tooltip is refreshed.
const BATTERY_CHECKED: u32 = WM_APP + 2;
/// Sent by the update thread when there is a version the user has not been told about.
const UPDATE_FOUND: u32 = WM_APP + 3;
/// Sent by the settings window after an update, so the new version can take over.
const STOP: u32 = WM_APP + 4;
/// Sent by the settings window when the remapped buttons have changed.
const BUTTONS_CHANGED: u32 = WM_APP + 5;
const CLASS: &str = "OpenM68Tray";
const BATTERY_INTERVAL: Duration = Duration::from_secs(60);
/// How often to see whether the daily check is due.
const UPDATE_INTERVAL: Duration = Duration::from_secs(60 * 60);
const SELECTED: u32 = WM_USER; // NIN_SELECT
const KEY_SELECTED: u32 = WM_USER + 1; // NIN_KEYSELECT
const NOTICE_CLICKED: u32 = WM_USER + 5; // NIN_BALLOONUSERCLICK
const OPEN: usize = 1;
const AUTOSTART: usize = 2;
const EXIT: usize = 3;
const UPDATE: usize = 4;
const REMAP: usize = 5;

thread_local! {
    /// Set while buttons are remapped. Without rules there is no hook, so it costs nothing.
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
    /// Set when the saved choices could not be read, to try again later.
    static UNREAD: Cell<bool> = const { Cell::new(false) };
}

/// Opens the settings window, or brings it to the front if it is already open.
pub fn open_settings() {
    if let Some(window) = system::settings_window() {
        unsafe {
            if IsIconic(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            }
            SetForegroundWindow(window);
        }
    } else if let Ok(program) = std::env::current_exe() {
        let _ = std::process::Command::new(program).arg("--window").spawn();
    }
}

pub fn run() {
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        let class_name = wide(CLASS);
        let class = WNDCLASSW {
            lpfnWndProc: Some(handle),
            hInstance: instance,
            lpszClassName: class_name.as_ptr(),
            ..mem::zeroed()
        };
        RegisterClassW(&class);
        // A normal hidden window, because message-only windows miss "TaskbarCreated".
        let window = CreateWindowExW(
            0,
            class_name.as_ptr(),
            ptr::null(),
            0,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            instance,
            ptr::null(),
        );
        if window.is_null() {
            return;
        }
        add_icon(window);
        apply_buttons();
        // A window handle is not Send, so the thread gets it as a number.
        let target = window as isize;
        thread::spawn(move || watch_battery(target));
        thread::spawn(move || watch_updates(target));
        let mut message: MSG = mem::zeroed();
        while GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        HOOK.take(); // lets go of any key that a button holds down
    }
}

/// Starts, changes or stops button remapping to match the saved choices.
fn apply_buttons() {
    let config = system::load_buttons();
    UNREAD.set(config.is_err());
    let Ok(config) = config else { return }; // keep what works now
    HOOK.take(); // the old one must be gone first
    if config.enabled && config.has_rules() {
        HOOK.set(Hook::start(config, is_m68).ok());
    }
}

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = unsafe { mem::zeroed() };
    data.cbSize = mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window;
    data.uID = 1;
    data
}

unsafe fn add_icon(window: HWND) {
    let mut data = icon_data(window);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    data.uCallbackMessage = TRAY_EVENT;
    let size = GetSystemMetrics(SM_CXSMICON);
    // Resource 1 is the icon added by build.rs.
    data.hIcon = LoadImageW(GetModuleHandleW(ptr::null()), 1 as _, IMAGE_ICON, size, size, 0);
    if data.hIcon.is_null() {
        data.hIcon = LoadIconW(ptr::null_mut(), IDI_APPLICATION);
    }
    set_tip(&mut data);
    Shell_NotifyIconW(NIM_ADD, &data);
    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    Shell_NotifyIconW(NIM_SETVERSION, &data);
}

/// "OpenM68", plus the last battery level read and when.
fn tooltip() -> String {
    match system::load_battery() {
        Some((level, when)) => format!("OpenM68\nBattery {level}% ({when})"),
        None => "OpenM68".into(),
    }
}

fn set_tip(data: &mut NOTIFYICONDATAW) {
    fill(&mut data.szTip, &tooltip());
}

/// Copies text into a fixed space, shortened if needed, keeping the final 0.
fn fill(space: &mut [u16], text: &str) {
    space.fill(0);
    let room = space.len() - 1;
    for (out, c) in space[..room].iter_mut().zip(wide(text)) {
        *out = c;
    }
}

unsafe fn update_tip(window: HWND) {
    let mut data = icon_data(window);
    data.uFlags = NIF_TIP | NIF_SHOWTIP;
    set_tip(&mut data);
    Shell_NotifyIconW(NIM_MODIFY, &data);
}

/// Tells the user about a new version. Clicking the notice opens the settings window.
unsafe fn show_notice(window: HWND) {
    let Some(version) = updater::found() else { return };
    let mut data = icon_data(window);
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = NIIF_USER;
    fill(&mut data.szInfoTitle, &format!("OpenM68 {version} is available"));
    fill(&mut data.szInfo, "Click here to see it and update.");
    Shell_NotifyIconW(NIM_MODIFY, &data);
}

/// Opens the settings window at the update.
fn show_update() {
    static SIGNAL: OnceLock<ShowUpdate> = OnceLock::new();
    SIGNAL.get_or_init(ShowUpdate::open).ask();
    open_settings();
}

/// Closes the tray of the version that was just replaced.
pub fn stop() {
    tell(STOP);
}

/// Makes the tray use the buttons that were just saved.
pub fn buttons_changed() {
    tell(BUTTONS_CHANGED);
}

fn tell(message: u32) {
    unsafe {
        let window = FindWindowW(wide(CLASS).as_ptr(), ptr::null());
        if !window.is_null() {
            PostMessageW(window, message, 0, 0);
        }
    }
}

/// Runs on its own thread for the life of the tray. Looks for a new version once a day, if
/// the user agreed to that. Without a connection it simply tries again an hour later.
fn watch_updates(window: isize) {
    updater::clean_up();
    thread::sleep(Duration::from_secs(60)); // stay out of the way while Windows starts
    loop {
        if updater::due() {
            let _ = updater::check();
        }
        // An open settings window shows the update itself.
        if system::settings_window().is_none() && updater::daily() == Some(true) {
            if let Some(version) = updater::found() {
                if updater::first_notice(version) {
                    unsafe { PostMessageW(window as HWND, UPDATE_FOUND, 0, 0) };
                }
            }
        }
        thread::sleep(UPDATE_INTERVAL);
    }
}

/// Runs on its own thread for the life of the tray.
fn watch_battery(window: isize) {
    let mut finder = None;
    thread::sleep(Duration::from_secs(5)); // let a settings window opened at start appear
    loop {
        read_battery(&mut finder);
        unsafe { PostMessageW(window as HWND, BATTERY_CHECKED, 0, 0) };
        thread::sleep(BATTERY_INTERVAL);
    }
}

/// Saves the battery level if the mouse is on the cable. Any failure is simply skipped.
fn read_battery(finder: &mut Option<Finder>) {
    if system::settings_window().is_some() {
        return;
    }
    if finder.is_none() {
        *finder = Finder::new().ok();
    }
    let Some(finder) = finder.as_mut() else { return };
    if finder.connection() != Connection::Cable {
        return;
    }
    let Ok(mut link) = finder.open() else { return };
    let supported = mouse::read_version(&mut link).is_ok_and(|v| reports_battery(&v));
    if supported {
        if let Ok(level) = mouse::read_battery(&mut link) {
            system::save_battery(level);
        }
    }
}

unsafe fn show_menu(window: HWND) {
    let menu = CreatePopupMenu();
    let checked = if system::autostart_enabled() { MF_CHECKED } else { 0 };
    AppendMenuW(menu, MF_STRING, OPEN, wide("Open OpenM68").as_ptr());
    if let Some(version) = updater::found() {
        AppendMenuW(menu, MF_STRING, UPDATE, wide(&format!("Update to {version}...")).as_ptr());
    }
    if let Some(buttons) = system::load_buttons().ok().filter(|b| b.has_rules()) {
        let checked = if buttons.enabled { MF_CHECKED } else { 0 };
        AppendMenuW(menu, MF_STRING | checked, REMAP, wide("Remap buttons").as_ptr());
    }
    AppendMenuW(menu, MF_STRING | checked, AUTOSTART, wide("Start with Windows").as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    AppendMenuW(menu, MF_STRING, EXIT, wide("Exit").as_ptr());
    SetMenuDefaultItem(menu, OPEN as u32, 0);
    let mut at = POINT { x: 0, y: 0 };
    GetCursorPos(&mut at);
    // Without this the menu would stay open when clicking elsewhere.
    SetForegroundWindow(window);
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        at.x,
        at.y,
        0,
        window,
        ptr::null(),
    );
    DestroyMenu(menu);
    match choice as usize {
        OPEN => open_settings(),
        UPDATE => show_update(),
        REMAP => {
            let _ = system::change_buttons(|c| c.enabled = !c.enabled);
            apply_buttons();
        }
        AUTOSTART => system::set_autostart(!system::autostart_enabled()),
        EXIT => {
            if let Some(settings) = system::settings_window() {
                PostMessageW(settings, WM_CLOSE, 0, 0);
            }
            DestroyWindow(window);
        }
        _ => {}
    }
}

unsafe extern "system" fn handle(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        TRAY_EVENT => match (l as u32) & 0xFFFF {
            SELECTED | KEY_SELECTED => open_settings(),
            WM_CONTEXTMENU => show_menu(window),
            NOTICE_CLICKED => show_update(),
            _ => {}
        },
        BATTERY_CHECKED => {
            update_tip(window);
            if UNREAD.get() {
                apply_buttons();
            }
        }
        UPDATE_FOUND => show_notice(window),
        BUTTONS_CHANGED => apply_buttons(),
        STOP => {
            DestroyWindow(window);
        }
        WM_DESTROY => {
            Shell_NotifyIconW(NIM_DELETE, &icon_data(window));
            PostQuitMessage(0);
        }
        // Explorer restarted, so the icon has to be added again.
        _ if message != 0 && message == RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) => {
            add_icon(window)
        }
        _ => return DefWindowProcW(window, message, w, l),
    }
    0
}
