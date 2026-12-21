//! Checks the button remapping on a real Windows desktop with synthetic clicks. Not part of a
//! release. It uses the same hook as the app, and exits with an error if anything is wrong.
//! The clicks go to its own small window at the pointer, so no other program reacts to them.

#[cfg(windows)]
mod test {
    use m68::apps;
    use m68::hook::{is_m68, Hook};
    use m68::remap::{parse_rule, Config, Job};
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use std::{mem, ptr, thread};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const F24: i32 = 0x87;
    const CTRL: i32 = 0xA2;
    /// Back presses and releases that got past the hook.
    static ARRIVED: AtomicU32 = AtomicU32::new(0);
    /// Keys that the test window has received while in front.
    static TYPED: Mutex<Vec<u16>> = Mutex::new(Vec::new());
    static STOP_MOVES: AtomicBool = AtomicBool::new(false);

    pub fn run() -> Result<(), String> {
        unsafe {
            let instance = GetModuleHandleW(ptr::null());
            let name: Vec<u16> = "OpenM68RemapTest\0".encode_utf16().collect();
            let class = WNDCLASSW {
                lpfnWndProc: Some(handle),
                hInstance: instance,
                lpszClassName: name.as_ptr(),
                ..mem::zeroed()
            };
            RegisterClassW(&class);
            let window = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                name.as_ptr(), ptr::null(), WS_POPUP, 0, 0, 200, 200,
                ptr::null_mut(), ptr::null_mut(), instance, ptr::null(),
            );
            if window.is_null() {
                return Err("Could not create the test window.".into());
            }
            ShowWindow(window, SW_SHOWNOACTIVATE);
            let target = window as isize;
            let tests = thread::spawn(move || {
                let result = steps(target);
                PostMessageW(target as HWND, WM_CLOSE, 0, 0);
                result
            });
            let mut msg: MSG = mem::zeroed();
            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
            tests.join().map_err(|_| "The test crashed.".to_string())?
        }
    }

    unsafe extern "system" fn handle(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match msg {
            WM_XBUTTONDOWN | WM_XBUTTONUP => {
                ARRIVED.fetch_add(1, Ordering::SeqCst);
                return 1;
            }
            WM_KEYDOWN => {
                if let Ok(mut typed) = TYPED.lock() {
                    typed.push(w as u16);
                }
                return 0;
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => {}
        }
        DefWindowProcW(window, msg, w, l)
    }

    fn check(what: &str, ok: bool) -> Result<(), String> {
        println!("{} {what}", if ok { "ok    " } else { "FAILED" });
        if ok { Ok(()) } else { Err(format!("Failed: {what}")) }
    }

    fn start(rule: &str, ours: fn(&str) -> bool) -> Result<Hook, String> {
        Hook::start(config(rule)?, ours)
    }

    fn config(rule: &str) -> Result<Config, String> {
        Ok(Config { rules: vec![parse_rule(rule)?], ..Config::default() })
    }

    /// Synthetic input has no device, so its name is empty.
    fn synthetic(device: &str) -> bool {
        device.is_empty()
    }

    fn steps(window: isize) -> Result<(), String> {
        let arrived = || ARRIVED.swap(0, Ordering::SeqCst);
        pressed(F24);

        let hook = start("back=f24", is_m68)?;
        press(window, true);
        let sent = pressed(F24);
        press(window, false);
        check("another mouse's button is left alone", !sent && arrived() == 2)?;
        drop(hook);

        let hook = start("back=f24", synthetic)?;
        check("50 clicks hold and release a single key", holds(window, 50) && arrived() == 0)?;
        let mover = thread::spawn(move_fast);
        let ok = holds(window, 100);
        STOP_MOVES.store(true, Ordering::SeqCst);
        let moves = mover.join().unwrap_or(0);
        check(&format!("the same for 100 clicks during {moves} moves per second"), ok && arrived() == 0)?;

        hook.lose();
        thread::sleep(Duration::from_millis(100));
        press(window, true);
        press(window, false);
        check("a lost hook lets the button do its normal job", arrived() == 2 && !pressed(F24))?;
        thread::sleep(Duration::from_millis(800));
        check("and is replaced", holds(window, 5) && arrived() == 0)?;

        press(window, true);
        let held = is_down(F24);
        drop(hook);
        check("stopping lets go of a held key", held && !is_down(F24))?;
        press(window, false);
        arrived();
        pressed(F24);

        let hook = start("back=ctrl+f24", synthetic)?;
        press(window, true);
        // Read once: looking at a key also resets whether it has been pressed.
        let state = unsafe { GetAsyncKeyState(F24) } as u16;
        let released = state & 0x8000 == 0 && !is_down(CTRL);
        let sent = state & 1 != 0;
        press(window, false);
        check("a shortcut is pressed and released at once", released && sent && arrived() == 0)?;
        drop(hook);

        let hook = start("back=none", synthetic)?;
        press(window, true);
        press(window, false);
        check("a button can do nothing", arrived() == 0 && !pressed(F24))?;
        drop(hook);

        press(window, true);
        press(window, false);
        check("the button is normal again afterwards", arrived() == 2 && !pressed(F24))?;
        profiles(window)
    }

    /// Switches between the app in front, which is probably a terminal, and this test's own
    /// window, which has remapping off.
    fn profiles(window: isize) -> Result<(), String> {
        let arrived = || ARRIVED.swap(0, Ordering::SeqCst);
        let before = unsafe { GetForegroundWindow() } as isize;
        let other = apps::exe_of(before as HWND);
        println!("       in front: {other:?}; {} apps have a window", apps::running().len());
        let own = apps::exe_of(window as HWND).unwrap_or_default();
        check("programs are recognised", own == "m68remap.exe" && other.as_ref().is_some_and(|o| *o != own))?;

        let mut config = config("back=f24")?;
        config.add_app(&own, "This test").enabled = false;
        let hook = Hook::start(config.clone(), synthetic)?;
        check("an app without choices uses the ones for all apps", holds(window, 3) && arrived() == 0)?;

        // Hold the button while switching: the key must be let go of.
        press(window, true);
        let held = is_down(F24);
        activate(window);
        let front = unsafe { GetForegroundWindow() } as isize == window;
        check("the test window came to the front", front)?;
        check("switching to an app without remapping lets go of the key", held && !is_down(F24))?;
        press(window, false);
        pressed(F24);
        arrived();
        press(window, true);
        press(window, false);
        check("and its buttons are normal", arrived() == 2 && !pressed(F24))?;

        unsafe { SetForegroundWindow(before as HWND) };
        thread::sleep(Duration::from_millis(400));
        check("remapping resumes after switching back", holds(window, 3) && arrived() == 0)?;
        drop(hook);

        config.app_mut(&own).ok_or("lost the app")?.enabled = true;
        config.set(m68::remap::Button::Back, None);
        config.app_mut(&own).ok_or("lost the app")?.set(m68::remap::Button::Back, Some(Some(Job::Keys(vec![F24 as u16]))));
        let hook = Hook::start(config, synthetic)?;
        press(window, true);
        press(window, false);
        let elsewhere = arrived() == 2 && !pressed(F24);
        activate(window);
        let ok = elsewhere && holds(window, 3) && arrived() == 0;
        drop(hook);
        check("an app can have remapping of its own", ok)?;
        let result = macros(window, before, &own);
        unsafe { SetForegroundWindow(before as HWND) };
        result
    }

    /// Plays macros into the test window, which is in front.
    fn macros(window: isize, before: isize, own: &str) -> Result<(), String> {
        let typed = || TYPED.lock().map(|mut t| mem::take(&mut *t)).unwrap_or_default();
        let click = || {
            press(window, true);
            press(window, false);
        };
        let wait = |ms| thread::sleep(Duration::from_millis(ms));
        typed();
        let hook = start("back=f24 shift+f23 f24 f22", synthetic)?;
        click();
        wait(500);
        let keys = typed();
        check(&format!("a macro plays its steps in order: {keys:x?}"), keys == [0x87, 0x10, 0x86, 0x87, 0x85])?;
        click();
        wait(500);
        check("and again with the next click", typed().len() == 5 && !is_down(0xA0))?;
        drop(hook);

        let long = format!("back={}", "f24 ".repeat(100));
        let hook = start(&long, synthetic)?;
        click();
        wait(300);
        click();
        wait(100);
        let count = typed().len();
        wait(400);
        check(&format!("a second click stops it, after {count} of 100 steps"), (3..60).contains(&count) && typed().is_empty())?;

        click();
        wait(300);
        drop(hook);
        let count = typed().len();
        wait(400);
        check("stopping the remapping stops it", (3..60).contains(&count) && typed().is_empty() && !is_down(F24))?;

        // Start it in the other app, then switch to this one, which has remapping off.
        let mut off = config(&long)?;
        off.add_app(own, "This test").enabled = false;
        unsafe { SetForegroundWindow(before as HWND) };
        wait(400);
        let hook = Hook::start(off, synthetic)?;
        click();
        activate(window);
        typed();
        wait(400);
        let ok = typed().is_empty();
        drop(hook);
        check("switching to an app without remapping stops it", ok && !is_down(F24))
    }

    /// Brings the test window to the front with a real click on it.
    fn activate(window: isize) {
        unsafe {
            let style = GetWindowLongW(window as HWND, GWL_EXSTYLE);
            SetWindowLongW(window as HWND, GWL_EXSTYLE, style & !(WS_EX_NOACTIVATE as i32));
        }
        send_mouse(0, MOUSEEVENTF_LEFTDOWN, 0);
        send_mouse(0, MOUSEEVENTF_LEFTUP, 0);
        thread::sleep(Duration::from_millis(400)); // the hook looks four times a second
    }

    fn holds(window: isize, clicks: u32) -> bool {
        (0..clicks).all(|_| {
            press(window, true);
            let down = is_down(F24);
            press(window, false);
            pressed(F24);
            down && !is_down(F24)
        })
    }

    fn is_down(key: i32) -> bool {
        unsafe { GetAsyncKeyState(key) as u16 & 0x8000 != 0 }
    }

    /// Whether the key has been pressed since the last look.
    fn pressed(key: i32) -> bool {
        unsafe { GetAsyncKeyState(key) as u16 & 1 != 0 }
    }

    /// Presses or releases Back over the test window, and gives the result time to arrive.
    fn press(window: isize, down: bool) {
        unsafe {
            let mut at = POINT { x: 0, y: 0 };
            GetCursorPos(&mut at);
            let flags = SWP_NOSIZE | SWP_NOACTIVATE;
            SetWindowPos(window as HWND, HWND_TOPMOST, at.x - 100, at.y - 100, 0, 0, flags);
        }
        send_mouse(0, if down { MOUSEEVENTF_XDOWN } else { MOUSEEVENTF_XUP }, XBUTTON1 as u32);
        thread::sleep(Duration::from_millis(20));
    }

    /// One-pixel moves back and forth, about as many as the mouse sends at 8000 Hz.
    fn move_fast() -> u64 {
        let start = Instant::now();
        let (mut dx, mut moves) = (1, 0);
        while !STOP_MOVES.load(Ordering::Relaxed) || dx == -1 {
            let next = Instant::now() + Duration::from_micros(125);
            send_mouse(dx, MOUSEEVENTF_MOVE, 0);
            dx = -dx;
            moves += 1;
            while Instant::now() < next {
                std::hint::spin_loop();
            }
        }
        (moves as f64 / start.elapsed().as_secs_f64()) as u64
    }

    fn send_mouse(dx: i32, flags: u32, data: u32) {
        let mi = MOUSEINPUT { dx, dy: 0, mouseData: data, dwFlags: flags, time: 0, dwExtraInfo: 0 };
        let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } };
        unsafe { SendInput(1, &input, mem::size_of::<INPUT>() as i32) };
    }
}

#[cfg(windows)]
fn main() {
    if let Err(message) = test::run() {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {}
