//! Finds out which program is in front and which ones are running, for button choices that
//! belong to one app. An app is known by its file name in lower case, such as `chrome.exe`.

use std::ffi::c_void;
use std::path::Path;
use std::{mem, ptr};
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OPENFILENAMEW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
    GWL_EXSTYLE, WS_EX_TOOLWINDOW,
};

/// Windows shows Store apps inside a window of this program.
const FRAME: &str = "applicationframehost.exe";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// File name in lower case.
    pub exe: String,
    /// For people, such as `Google Chrome`.
    pub name: String,
}

impl Program {
    pub fn from_path(path: &str) -> Option<Program> {
        let path_of = Path::new(path);
        let exe = path_of.file_name()?.to_str()?.to_lowercase();
        let name = description(path)
            .map(|d| d.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|d| !d.is_empty())
            .or_else(|| Some(path_of.file_stem()?.to_str()?.to_string()))?;
        Some(Program { exe, name })
    }
}

/// The file name of the program that owns a window, or `None` if it cannot be told (yet).
pub fn exe_of(window: HWND) -> Option<String> {
    let path = path_of_window(window)?;
    Some(Path::new(&path).file_name()?.to_str()?.to_lowercase())
}

/// Programs that have a window now, by name.
pub fn running() -> Vec<Program> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> BOOL {
        let list = &mut *(list as *mut Vec<HWND>);
        let mut cloaked = 0u32; // set for Store apps that are not really open
        DwmGetWindowAttribute(window, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as *mut c_void, 4);
        let tool = GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0;
        if IsWindowVisible(window) != 0 && GetWindowTextLengthW(window) > 0 && !tool && cloaked == 0 {
            list.push(window);
        }
        1
    }
    let mut windows: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(each), &mut windows as *mut _ as LPARAM) };
    let own = unsafe { GetCurrentProcessId() };
    let mut programs: Vec<Program> = Vec::new();
    for window in windows {
        if process_of(window) == own {
            continue;
        }
        if let Some(program) = path_of_window(window).and_then(|p| Program::from_path(&p)) {
            if !programs.iter().any(|p| p.exe == program.exe) {
                programs.push(program);
            }
        }
    }
    programs.sort_by_key(|p| p.name.to_lowercase());
    programs
}

/// Lets the user pick a program file. Blocks until the dialog is closed.
pub fn browse(owner: Option<HWND>) -> Option<Program> {
    let filter: Vec<u16> = "Programs (*.exe)\0*.exe\0\0".encode_utf16().collect();
    let title: Vec<u16> = "Choose an app\0".encode_utf16().collect();
    let mut file = vec![0u16; 32768];
    let mut dialog: OPENFILENAMEW = unsafe { mem::zeroed() };
    dialog.lStructSize = mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = owner.unwrap_or(ptr::null_mut());
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrTitle = title.as_ptr();
    dialog.lpstrFile = file.as_mut_ptr();
    dialog.nMaxFile = file.len() as u32;
    dialog.Flags = OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        return None;
    }
    let path = text(&file);
    path.to_lowercase().ends_with(".exe").then(|| Program::from_path(&path)).flatten()
}

fn process_of(window: HWND) -> u32 {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(window, &mut id) };
    id
}

fn path_of_window(window: HWND) -> Option<String> {
    let process = process_of(window);
    let path = path_of(process)?;
    if !path.to_lowercase().ends_with(FRAME) {
        return Some(path);
    }
    // The app itself owns a window inside the frame.
    unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
        let found = &mut *(found as *mut (u32, u32));
        found.1 = process_of(window);
        (found.1 == found.0) as BOOL
    }
    let mut found = (process, process);
    unsafe { EnumChildWindows(window, Some(each), &mut found as *mut _ as LPARAM) };
    if found.1 == process { None } else { path_of(found.1) }
}

fn path_of(process: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
        if handle.is_null() {
            return None;
        }
        let mut path = vec![0u16; 32768];
        let mut length = path.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut length) != 0;
        CloseHandle(handle);
        ok.then(|| text(&path))
    }
}

/// The name a program file gives itself.
fn description(path: &str) -> Option<String> {
    let wide = |t: &str| -> Vec<u16> { t.encode_utf16().chain(Some(0)).collect() };
    unsafe {
        let path = wide(path);
        let size = GetFileVersionInfoSizeW(path.as_ptr(), ptr::null_mut());
        if size == 0 {
            return None;
        }
        let mut info = vec![0u8; size as usize];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, info.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let query = |what: &str| -> Option<(*const u16, usize)> {
            let (mut value, mut length) = (ptr::null_mut(), 0);
            let ok = VerQueryValueW(info.as_ptr().cast(), wide(what).as_ptr(), &mut value, &mut length) != 0;
            (ok && length > 0 && !value.is_null()).then_some((value as *const u16, length as usize))
        };
        // The first language in the file: two numbers of two bytes; here the length is in bytes.
        let (language, length) = query(r"\VarFileInfo\Translation")?;
        if length < 4 {
            return None;
        }
        let (a, b) = (language.read_unaligned(), language.add(1).read_unaligned());
        let (value, length) = query(&format!(r"\StringFileInfo\{a:04x}{b:04x}\FileDescription"))?;
        Some(text(std::slice::from_raw_parts(value, length)))
    }
}

/// Text up to the first 0.
fn text(wide: &[u16]) -> String {
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}
