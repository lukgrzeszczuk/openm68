//! The small program that stays in the notification area. It never talks to the mouse.

use crate::system::{self, wide};
use std::{mem, ptr};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_SETVERSION, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TRAY_EVENT: u32 = WM_APP + 1;
const SELECTED: u32 = WM_USER; // NIN_SELECT
const KEY_SELECTED: u32 = WM_USER + 1; // NIN_KEYSELECT
const OPEN: usize = 1;
const AUTOSTART: usize = 2;
const EXIT: usize = 3;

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
        let class_name = wide("OpenM68Tray");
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
        let mut message: MSG = mem::zeroed();
        while GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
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
    for (out, c) in data.szTip.iter_mut().zip(wide("OpenM68")) {
        *out = c;
    }
    Shell_NotifyIconW(NIM_ADD, &data);
    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    Shell_NotifyIconW(NIM_SETVERSION, &data);
}

unsafe fn show_menu(window: HWND) {
    let menu = CreatePopupMenu();
    let checked = if system::autostart_enabled() { MF_CHECKED } else { 0 };
    AppendMenuW(menu, MF_STRING, OPEN, wide("Open OpenM68").as_ptr());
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
            _ => {}
        },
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
