//! Finds, downloads and installs new versions. `docs/updates.md` describes the process.
//!
//! The tray looks for updates once a day if the user agreed to that, and only tells them.
//! Installing happens in the settings window, after a click on Update.

use crate::system::{self, wide, Claim};
use m68::update::{self, Release, Swap, SwapError, Version, FILE_NAME, MAX_ZIP, PUBLIC_KEY};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use std::{fs, mem, ptr, thread};
use windows_sys::Win32::Networking::WinHttp::*;

pub const RELEASES_PAGE: &str = "https://github.com/lukgrzeszczuk/openm68/releases/latest";
/// Only another address for testing the updater with a local server; see docs/updates.md.
const TEST_SERVER: Option<&str> = option_env!("OPENM68_TEST_UPDATE_URL");
const RELEASES: &str = "https://github.com/lukgrzeszczuk/openm68/releases";
/// Holds the downloaded and the replaced files, next to the app so they are on one drive.
const WORK_FOLDER: &str = ".openm68-update";
/// Held while the work folder is in use.
const CLAIM: &str = "openm68-update";
const DAY: u64 = 24 * 60 * 60;

/// Held while files are being replaced, so the window does not close halfway.
static REPLACING: Mutex<()> = Mutex::new(());

/// Files that a failed update could not put back yet. The claim stops the tray from deleting
/// them, and the next try starts by putting them back.
static UNFINISHED: Mutex<Option<(Swap, Claim)>> = Mutex::new(None);

pub fn wait_until_replaced() -> MutexGuard<'static, ()> {
    REPLACING.lock().unwrap_or_else(|e| e.into_inner())
}

/// A newer version found by an earlier check.
pub fn found() -> Option<Version> {
    Version::parse(system::load("update-found.txt")?.trim()).filter(|v| *v > Version::current())
}

/// Whether to look for updates every day, or `None` if the user has not chosen yet.
pub fn daily() -> Option<bool> {
    match system::load("update-check.txt")?.trim() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

pub fn set_daily(on: bool) {
    system::save("update-check.txt", if on { "on" } else { "off" });
}

/// True if daily checks are on and the last one was at least a day ago.
pub fn due() -> bool {
    let last = system::load("update-checked.txt").and_then(|t| t.trim().parse::<u64>().ok()).unwrap_or(0);
    let now = system::unix_time();
    // A last check in the future means that the clock was changed.
    daily() == Some(true) && (now < last || now - last >= DAY)
}

/// True the first time it is called for each version.
pub fn first_notice(version: Version) -> bool {
    let text = version.to_string();
    let first = system::load("update-notified.txt").is_none_or(|t| t.trim() != text);
    if first {
        system::save("update-notified.txt", &text);
    }
    first
}

/// Asks GitHub for the latest release. Returns it if it is newer than this version.
pub fn check() -> Result<Option<Release>, String> {
    let url = match TEST_SERVER {
        Some(server) => format!("{server}/{FILE_NAME}"),
        None => format!("{RELEASES}/latest/download/{FILE_NAME}"),
    };
    let answer = download(&url, 4096, |_| ());
    // An unusable answer also counts as the check of the day. Only without a connection does
    // the tray try again sooner.
    if !matches!(&answer, Err(Failure { answered: false, .. })) {
        system::save("update-checked.txt", &system::unix_time().to_string());
    }
    let text = String::from_utf8(answer?).unwrap_or_default();
    let release = Release::open(&text, PUBLIC_KEY)?;
    let newer = release.version > Version::current();
    system::save("update-found.txt", &if newer { release.version.to_string() } else { String::new() });
    Ok(newer.then_some(release))
}

/// Downloads and installs the latest release and starts it. The new app waits for this
/// process to exit, so the caller must close the window after `Ok(true)`. `Ok(false)` means
/// there was nothing newer. After an error the installed files are as they were, unless the
/// message says otherwise.
pub fn install(progress: impl Fn(String)) -> Result<bool, String> {
    let mut unfinished = UNFINISHED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((swap, _)) = unfinished.as_mut() {
        let _replacing = wait_until_replaced();
        swap.undo()?;
        *unfinished = None;
    }
    let claim = system::claim(CLAIM).ok_or("Another update is still finishing. Try again in a moment.")?;
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let folder = program.parent().ok_or("The app's folder was not found.")?;
    let name = program.file_name().and_then(|n| n.to_str()).ok_or("The app's name was not found.")?;

    progress("Checking...".into());
    let Some(release) = check()? else { return Ok(false) };
    // Made before downloading, to find out early whether the folder can be changed.
    let work = folder.join(WORK_FOLDER);
    remove(&work, folder, name)?;
    fs::create_dir(&work).map_err(|_| "OpenM68 is not allowed to change files in its folder.")?;
    let result = prepare(&release, &work, &progress).map_err(SwapError::from).and_then(|new| {
        let _replacing = wait_until_replaced();
        progress("Installing...".into());
        let mut swap = update::swap(&new, folder, &work.join("old"), name)?;
        let Err(error) = start(&program) else { return Ok(()) };
        let message = match swap.undo() {
            Ok(()) => format!("The new version did not start, so the old one was put back. {error}"),
            Err(more) => format!("The new version did not start. {error} {more}"),
        };
        Err(SwapError { message, left: swap })
    });
    let Err(error) = result else { return Ok(true) };
    if error.left.is_empty() {
        let _ = remove(&work, folder, name);
    } else {
        *unfinished = Some((error.left, claim));
    }
    Err(error.message)
}

/// Downloads, checks and unpacks a release. Returns the folder with its files.
fn prepare(release: &Release, work: &Path, progress: &impl Fn(String)) -> Result<PathBuf, String> {
    let package = release.version.package();
    let url = match TEST_SERVER {
        Some(server) => format!("{server}/{package}.zip"),
        None => format!("{RELEASES}/download/v{}/{package}.zip", release.version),
    };
    let zip = download(&url, MAX_ZIP, |read| {
        progress(format!("Downloading... {}%", (read * 100 / release.size.max(1)).min(100)));
    })?;
    if !release.matches(&zip) {
        return Err("The downloaded file is not the one that was signed, so it was not used.".into());
    }
    progress("Unpacking...".into());
    let failed = |e: std::io::Error| format!("The update could not be unpacked: {e}");
    fs::write(work.join("update.zip"), zip).map_err(failed)?;
    // Windows 10 and 11 include tar, which also reads zip files. It runs inside the folder,
    // because it does not accept every character in a path.
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or(r"C:\Windows".into());
    let mut tar = Command::new(system.join(r"System32\tar.exe"));
    let status = system::hidden(tar.args(["-xf", "update.zip"]).current_dir(work)).status().map_err(failed)?;
    if !status.success() {
        return Err("The update could not be unpacked.".into());
    }
    Ok(work.join(package))
}

/// Starts the new version, which waits for this one to exit, and tells the old tray to stop.
fn start(program: &Path) -> Result<(), String> {
    let mut app: Child = Command::new(program).arg("--updated").spawn().map_err(|e| e.to_string())?;
    // Windows or a virus scanner may still stop it.
    for _ in 0..15 {
        thread::sleep(Duration::from_millis(100));
        if app.try_wait().map_err(|e| e.to_string())?.is_some() {
            return Err("It closed straight away.".into());
        }
    }
    crate::tray::stop();
    Ok(())
}

/// Removes what the last update left behind: a program cannot delete its own old file.
pub fn clean_up() {
    let Ok(program) = std::env::current_exe() else { return };
    let (Some(folder), Some(name)) = (program.parent(), program.file_name().and_then(|n| n.to_str())) else { return };
    let work = folder.join(WORK_FOLDER);
    for _ in 0..10 {
        if !work.exists() {
            return;
        }
        if let Some(_claim) = system::claim(CLAIM) {
            let _ = remove(&work, folder, name);
        }
        thread::sleep(Duration::from_secs(1));
    }
}

/// Deletes the work folder, after putting back files that an interrupted update left in it.
fn remove(work: &Path, folder: &Path, name: &str) -> Result<(), String> {
    let result = update::put_back_missing(&work.join("old"), folder, name).and_then(|_| fs::remove_dir_all(work));
    match result {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("Files of an earlier update could not be removed: {e}"))
        }
        _ => Ok(()),
    }
}

/// Why a download failed, and whether the server answered at all.
struct Failure {
    message: String,
    answered: bool,
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure { message, answered: false }
    }
}

impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        message.to_string().into()
    }
}

impl From<Failure> for String {
    fn from(failure: Failure) -> Self {
        failure.message
    }
}

/// Closes a WinHTTP handle when dropped.
struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> Result<Handle, String> {
        if handle.is_null() { Err(network_error()) } else { Ok(Handle(handle)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn network_error() -> String {
    let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    format!("GitHub could not be reached. Check the internet connection. (Error {code})")
}

/// Fetches a file with Windows' own HTTP client, which checks certificates, follows
/// redirects (never from https to http) and uses the proxy set in Windows.
fn download(url: &str, limit: u64, progress: impl Fn(u64)) -> Result<Vec<u8>, Failure> {
    let (scheme, rest) = url.split_once("://").ok_or("Bad address.")?;
    let (host, path) = rest.split_once('/').ok_or("Bad address.")?;
    let secure = scheme == "https";
    let (host, port) = match host.split_once(':') {
        Some((host, port)) => (host, port.parse().map_err(|_| "Bad address.")?),
        None => (host, if secure { 443 } else { 80 }),
    };
    let ok = |result: i32| if result == 0 { Err(Failure::from(network_error())) } else { Ok(()) };
    unsafe {
        let session = Handle::new(WinHttpOpen(
            wide("OpenM68").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        ))?;
        ok(WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 15_000))?;
        let connection = Handle::new(WinHttpConnect(session.0, wide(host).as_ptr(), port, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            wide("GET").as_ptr(),
            wide(&format!("/{path}")).as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            if secure { WINHTTP_FLAG_SECURE } else { 0 },
        ))?;
        ok(WinHttpSendRequest(request.0, ptr::null(), 0, ptr::null(), 0, 0, 0))?;
        ok(WinHttpReceiveResponse(request.0, ptr::null_mut()))?;

        let mut status = 0u32;
        let mut size = mem::size_of::<u32>() as u32;
        ok(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            (&mut status as *mut u32).cast(),
            &mut size,
            ptr::null_mut(),
        ))?;
        if status != 200 {
            let message = format!("GitHub did not provide the update information. (Status {status})");
            return Err(Failure { message, answered: true });
        }

        let mut data = Vec::new();
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0;
            ok(WinHttpReadData(request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut read))?;
            if read == 0 {
                return Ok(data);
            }
            data.extend_from_slice(&buffer[..read as usize]);
            if data.len() as u64 > limit {
                let message = "The download is larger than expected, so it was stopped.".into();
                return Err(Failure { message, answered: true });
            }
            progress(data.len() as u64);
        }
    }
}
