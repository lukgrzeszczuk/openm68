//! Prototype for button remapping with a Windows mouse hook. Not part of a release.
//! Sends nothing to the mouse. Results are in docs/remapping.md.

const USAGE: &str = "Usage:
  m68remap selftest               check hook and Raw Input with synthetic input only
  m68remap watch [seconds]        show button presses and which mouse they came from
  m68remap run [seconds] RULE...  remap buttons of the M68 Pro, for example back=ctrl+c

Default 60 seconds. Buttons: middle, back, forward.";

#[cfg(windows)]
mod hook {
    use m68::remap::{is_extended, Action, Button, Remapper, Rule};
    use std::cell::RefCell;
    use std::collections::{HashMap, VecDeque};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{channel, Sender};
    use std::time::{Duration, Instant};
    use std::sync::Mutex;
    use std::{mem, ptr, thread};
    use windows_sys::Win32::Foundation::{FILETIME, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::Console::{SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_C_EVENT};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentThread, GetProcessTimes, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::Input::{
        GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT, RAWINPUT,
        RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK, RIDI_DEVICENAME, RID_INPUT, RIM_TYPEMOUSE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const INSTALL_HOOK: u32 = WM_APP + 1;
    const FINISH: u32 = WM_APP + 2;
    /// Marks this program's own synthetic input.
    const MARK: usize = 0x4D36_3852;
    /// How long a button event may be held up to learn which mouse it came from.
    const LONGEST_WAIT: Duration = Duration::from_millis(20);

    #[derive(PartialEq)]
    enum Mode {
        SelfTest,
        Watch,
        Run,
    }

    struct RawButton {
        button: Button,
        down: bool,
        device: usize,
        marked: bool,
    }

    struct State {
        mode: Mode,
        remapper: Remapper,
        keys: Sender<(Vec<u16>, bool)>,
        names: HashMap<usize, String>,
        /// Raw Input button events that no hook event has been matched to yet.
        waiting: VecDeque<RawButton>,
        /// Button events that were given up on: drop their Raw Input when it does come, so it
        /// is not taken for a later click.
        late: Vec<(Button, bool, bool)>,
        waits: u32,
        longest_wait: Duration,
        hook: HHOOK,
        moves: u64,
        callback_total: Duration,
        callback_longest: Duration,
        /// Button events in the hook whose mouse was known / not known at that moment.
        known: u32,
        unknown: u32,
        /// Raw Input events for synthetic clicks. The hook hides all of those clicks.
        raw_marked: u32,
    }

    impl State {
        /// The oldest matching Raw Input event. Older ones are dropped too, because the hook
        /// sees button events in the same order.
        fn take(&mut self, button: Button, down: bool, marked: bool) -> Option<RawButton> {
            let i = self
                .waiting
                .iter()
                .position(|r| r.button == button && r.down == down && r.marked == marked)?;
            self.waiting.drain(..=i).next_back()
        }
    }

    thread_local! {
        static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    }
    static STOP_MOVES: AtomicBool = AtomicBool::new(false);
    /// Keys this program holds down right now.
    static DOWN: Mutex<Vec<u16>> = Mutex::new(Vec::new());

    /// A remapped Ctrl+C must not stop the program. If the window is closed instead, let go
    /// of any key first.
    unsafe extern "system" fn on_console(event: u32) -> i32 {
        if event == CTRL_C_EVENT || event == CTRL_BREAK_EVENT {
            return 1;
        }
        let down = DOWN.lock().map(|d| d.clone()).unwrap_or_default();
        send_keys(&down, false);
        0
    }

    pub fn self_test() -> Result<(), String> {
        session(Mode::SelfTest, Vec::new(), 0)
    }

    pub fn watch(seconds: u32) -> Result<(), String> {
        session(Mode::Watch, Vec::new(), seconds)
    }

    pub fn run(rules: Vec<Rule>, seconds: u32) -> Result<(), String> {
        session(Mode::Run, rules, seconds)
    }

    fn session(mode: Mode, rules: Vec<Rule>, seconds: u32) -> Result<(), String> {
        // Keys are sent from another thread, so the hook can return at once.
        let (keys, jobs) = channel::<(Vec<u16>, bool)>();
        let sender = thread::spawn(move || {
            for (keys, down) in jobs {
                send_keys(&keys, down);
            }
        });
        let testing = mode == Mode::SelfTest;
        if mode == Mode::Run {
            unsafe { SetConsoleCtrlHandler(Some(on_console), 1) };
            println!("To stop early, close this window. Ctrl+C is ignored, because a button may send it.");
        }
        STATE.set(Some(State {
            mode,
            remapper: Remapper::new(rules),
            keys,
            names: HashMap::new(),
            waiting: VecDeque::new(),
            late: Vec::new(),
            waits: 0,
            longest_wait: Duration::ZERO,
            hook: ptr::null_mut(),
            moves: 0,
            callback_total: Duration::ZERO,
            callback_longest: Duration::ZERO,
            known: 0,
            unknown: 0,
            raw_marked: 0,
        }));
        let started = Instant::now();
        unsafe {
            let window = create_window()?;
            let mouse = RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x02,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: window,
            };
            if RegisterRawInputDevices(&mouse, 1, mem::size_of::<RAWINPUTDEVICE>() as u32) == 0 {
                return Err("Windows refused to pass mouse input to this program.".into());
            }
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            if testing {
                let target = window as isize;
                thread::spawn(move || synthetic(target));
            } else {
                install()?;
                SetTimer(window, 1, seconds * 1000, None);
                println!("Running for {seconds} seconds. Use this window only to read.");
            }
            let mut msg: MSG = mem::zeroed();
            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
        }
        let mut state = STATE.take().ok_or("Lost the results.")?;
        unsafe { UnhookWindowsHookEx(state.hook) };
        let _ = state.keys.send((state.remapper.release_all(), false));
        report(&state, started.elapsed());
        drop(state);
        let _ = sender.join();
        Ok(())
    }

    unsafe fn create_window() -> Result<HWND, String> {
        let instance = GetModuleHandleW(ptr::null());
        let name: Vec<u16> = "OpenM68Remap\0".encode_utf16().collect();
        let class = WNDCLASSW {
            lpfnWndProc: Some(handle),
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            ..mem::zeroed()
        };
        RegisterClassW(&class);
        let window = CreateWindowExW(
            0, name.as_ptr(), ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, ptr::null_mut(), instance, ptr::null(),
        );
        if window.is_null() {
            return Err("Could not create the window that receives mouse input.".into());
        }
        Ok(window)
    }

    unsafe fn install() -> Result<(), String> {
        let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), GetModuleHandleW(ptr::null()), 0);
        if hook.is_null() {
            return Err("Windows refused the mouse hook.".into());
        }
        with_state(|s| s.hook = hook);
        Ok(())
    }

    fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
        STATE.with_borrow_mut(|s| s.as_mut().map(f))
    }

    unsafe extern "system" fn handle(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match msg {
            WM_INPUT => received(l as HRAWINPUT),
            INSTALL_HOOK => {
                if let Err(e) = install() {
                    eprintln!("{e}");
                    PostQuitMessage(1);
                }
            }
            WM_TIMER | FINISH => PostQuitMessage(0),
            _ => {}
        }
        DefWindowProcW(window, msg, w, l)
    }

    /// Notes button events and the mouse they came from.
    unsafe fn received(input: HRAWINPUT) {
        let mut raw: RAWINPUT = mem::zeroed();
        let mut size = mem::size_of::<RAWINPUT>() as u32;
        let header = mem::size_of::<RAWINPUTHEADER>() as u32;
        let got = GetRawInputData(input, RID_INPUT, &mut raw as *mut _ as *mut _, &mut size, header);
        if got == u32::MAX || raw.header.dwType != RIM_TYPEMOUSE {
            return;
        }
        let mouse = raw.data.mouse;
        let flags = mouse.Anonymous.Anonymous.usButtonFlags as u32;
        let device = raw.header.hDevice as usize;
        let marked = mouse.ulExtraInformation as usize == MARK;
        with_state(|s| {
            for (flag, button, down) in [
                (RI_MOUSE_MIDDLE_BUTTON_DOWN, Button::Middle, true),
                (RI_MOUSE_MIDDLE_BUTTON_UP, Button::Middle, false),
                (RI_MOUSE_BUTTON_4_DOWN, Button::Back, true),
                (RI_MOUSE_BUTTON_4_UP, Button::Back, false),
                (RI_MOUSE_BUTTON_5_DOWN, Button::Forward, true),
                (RI_MOUSE_BUTTON_5_UP, Button::Forward, false),
            ] {
                if flags & flag == 0 {
                    continue;
                }
                s.names.entry(device).or_insert_with(|| device_name(raw.header.hDevice));
                s.raw_marked += marked as u32;
                if let Some(i) = s.late.iter().position(|l| *l == (button, down, marked)) {
                    s.late.remove(i);
                    continue;
                }
                s.waiting.push_back(RawButton { button, down, device, marked });
                if s.waiting.len() > 32 {
                    s.waiting.pop_front();
                }
            }
        });
    }

    unsafe extern "system" fn on_mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        if code != HC_ACTION as i32 {
            return CallNextHookEx(ptr::null_mut(), code, w, l);
        }
        let start = Instant::now();
        let info = &*(l as *const MSLLHOOKSTRUCT);
        let message = w as u32;
        let hide = if message == WM_MOUSEMOVE {
            with_state(|s| s.moves += 1);
            false
        } else {
            on_button(message, info)
        };
        let spent = start.elapsed();
        with_state(|s| {
            s.callback_total += spent;
            s.callback_longest = s.callback_longest.max(spent);
        });
        if hide {
            1
        } else {
            CallNextHookEx(ptr::null_mut(), code, w, l)
        }
    }

    /// True if the event must be hidden from everyone else.
    unsafe fn on_button(message: u32, info: &MSLLHOOKSTRUCT) -> bool {
        let extra = info.mouseData >> 16;
        let (button, down) = match (message, extra) {
            (WM_MBUTTONDOWN, _) => (Button::Middle, true),
            (WM_MBUTTONUP, _) => (Button::Middle, false),
            (WM_XBUTTONDOWN, 1) => (Button::Back, true),
            (WM_XBUTTONUP, 1) => (Button::Back, false),
            (WM_XBUTTONDOWN, 2) => (Button::Forward, true),
            (WM_XBUTTONUP, 2) => (Button::Forward, false),
            _ => return false,
        };
        // Raw Input may already be queued for this thread: read it now to learn which mouse
        // this is. Only Raw Input messages are taken, so nothing else can run in between.
        // Now and then it comes a little later, so wait for it, but never long enough to be
        // felt or for Windows to give up on the hook.
        let marked = info.dwExtraInfo == MARK;
        let start = Instant::now();
        let mut waited = false;
        let found = loop {
            let mut msg: MSG = mem::zeroed();
            while PeekMessageW(&mut msg, ptr::null_mut(), WM_INPUT, WM_INPUT, PM_REMOVE | (QS_RAWINPUT << 16)) != 0 {
                DispatchMessageW(&msg);
            }
            let found = with_state(|s| s.take(button, down, marked)).flatten();
            let left = LONGEST_WAIT.saturating_sub(start.elapsed()).as_millis() as u32;
            if found.is_some() || left == 0 {
                break found;
            }
            waited = true;
            MsgWaitForMultipleObjectsEx(0, ptr::null(), left, QS_RAWINPUT, MWMO_INPUTAVAILABLE);
        };
        with_state(|s| {
            if waited {
                s.waits += 1;
                s.longest_wait = s.longest_wait.max(start.elapsed());
            }
            if found.is_none() {
                s.late.push((button, down, marked));
            }
            if s.mode == Mode::SelfTest {
                if marked {
                    if found.is_some() { s.known += 1 } else { s.unknown += 1 }
                }
                return marked;
            }
            if found.is_some() { s.known += 1 } else { s.unknown += 1 }
            let name = found.and_then(|r| s.names.get(&r.device).cloned());
            let ours = name.as_deref().is_some_and(is_m68);
            if s.mode == Mode::Watch {
                let from = match name.as_deref() {
                    None => "mouse not known in time",
                    Some("") => "another program (synthetic)",
                    Some(n) if n.contains("PID_0331") && ours => "M68 Pro, wireless",
                    Some(_) if ours => "M68 Pro, cable",
                    Some(_) => "another mouse",
                };
                println!("{button:?} {}: {from}", if down { "pressed" } else { "released" });
                return false;
            }
            match s.remapper.handle(button, down, ours) {
                Action::Pass => false,
                Action::Tap(keys) => {
                    let up = keys.iter().rev().copied().collect();
                    s.keys.send((keys, true)).is_ok() && s.keys.send((up, false)).is_ok()
                }
                Action::Press(keys) => s.keys.send((keys, true)).is_ok(),
                Action::Release(keys) => s.keys.send((keys, false)).is_ok(),
            }
        })
        .unwrap_or(false)
    }

    fn is_m68(name: &str) -> bool {
        name.contains("VID_046A&PID_0331") || name.contains("VID_046A&PID_0335")
    }

    fn device_name(device: HANDLE) -> String {
        if device.is_null() {
            return String::new();
        }
        unsafe {
            let mut len = 0u32;
            GetRawInputDeviceInfoW(device, RIDI_DEVICENAME, ptr::null_mut(), &mut len);
            let mut name = vec![0u16; len as usize];
            if GetRawInputDeviceInfoW(device, RIDI_DEVICENAME, name.as_mut_ptr() as *mut _, &mut len) == u32::MAX {
                return "unknown".into();
            }
            String::from_utf16_lossy(&name).trim_end_matches('\0').to_uppercase()
        }
    }

    fn send_keys(keys: &[u16], down: bool) {
        if keys.is_empty() {
            return;
        }
        let inputs: Vec<INPUT> = keys
            .iter()
            .map(|&key| {
                let mut flags = if down { 0 } else { KEYEVENTF_KEYUP };
                if is_extended(key) {
                    flags |= KEYEVENTF_EXTENDEDKEY;
                }
                let scan = unsafe { MapVirtualKeyW(key as u32, MAPVK_VK_TO_VSC) } as u16;
                let ki = KEYBDINPUT { wVk: key, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: MARK };
                INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
            })
            .collect();
        let mut held = DOWN.lock().unwrap_or_else(|e| e.into_inner());
        held.retain(|k| !keys.contains(k));
        if down {
            held.extend(keys);
        }
        unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), mem::size_of::<INPUT>() as i32) };
    }

    fn send_mouse(dx: i32, flags: u32, data: u32) {
        let mi = MOUSEINPUT { dx, dy: 0, mouseData: data, dwFlags: flags, time: 0, dwExtraInfo: MARK };
        let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } };
        unsafe { SendInput(1, &input, mem::size_of::<INPUT>() as i32) };
    }

    const CLICKS: u32 = 100;

    /// The self-test's input: one-pixel moves back and forth, and Back clicks the hook hides.
    fn synthetic(window: isize) {
        let post = |message| unsafe { PostMessageW(window as HWND, message, 0, 0) };
        thread::sleep(Duration::from_millis(300));
        time_moves("Without the hook");
        post(INSTALL_HOOK);
        thread::sleep(Duration::from_millis(300));
        time_moves("With the hook   ");
        clicks();
        println!("  sent {CLICKS} clicks while the mouse was still");
        let mover = thread::spawn(|| {
            let mut dx = 1;
            while !STOP_MOVES.load(Ordering::Relaxed) || dx == -1 {
                let next = Instant::now() + Duration::from_micros(125);
                send_mouse(dx, MOUSEEVENTF_MOVE, 0);
                dx = -dx;
                while Instant::now() < next {
                    std::hint::spin_loop();
                }
            }
        });
        clicks();
        STOP_MOVES.store(true, Ordering::Relaxed);
        let _ = mover.join();
        println!("  sent {CLICKS} clicks during about 8000 moves per second");
        thread::sleep(Duration::from_millis(300));
        post(FINISH);
    }

    fn clicks() {
        for _ in 0..CLICKS {
            send_mouse(0, MOUSEEVENTF_XDOWN, XBUTTON1 as u32);
            thread::sleep(Duration::from_millis(7));
            send_mouse(0, MOUSEEVENTF_XUP, XBUTTON1 as u32);
            thread::sleep(Duration::from_millis(7));
        }
    }

    fn time_moves(label: &str) {
        let mut times: Vec<f64> = (0..8000)
            .map(|i| {
                let start = Instant::now();
                send_mouse(if i % 2 == 0 { 1 } else { -1 }, MOUSEEVENTF_MOVE, 0);
                start.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!(
            "{label}: one move takes {:.1} us typically, {:.1} us at the 99th percentile, {:.0} us at most",
            times[4000], times[7920], times[7999]
        );
    }

    fn cpu_seconds() -> f64 {
        unsafe {
            let mut t: [FILETIME; 4] = mem::zeroed();
            let [a, b, kernel, user] = &mut t;
            GetProcessTimes(GetCurrentProcess(), a, b, kernel, user);
            let ticks = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64;
            (ticks(kernel) + ticks(user)) / 1e7
        }
    }

    fn report(s: &State, elapsed: Duration) {
        println!();
        let events = (s.moves + (s.known + s.unknown) as u64).max(1);
        println!(
            "Hook: {} moves; {:.1} us per event on average, {:.0} us at most",
            s.moves,
            s.callback_total.as_secs_f64() * 1e6 / events as f64,
            s.callback_longest.as_secs_f64() * 1e6
        );
        println!("Button events: mouse known in time for {}, not known for {}", s.known, s.unknown);
        println!("Waited for {} of them, {:.1} ms at most", s.waits, s.longest_wait.as_secs_f64() * 1e3);
        if s.mode == Mode::SelfTest {
            println!(
                "Raw Input still received {} of {} hidden button events",
                s.raw_marked,
                CLICKS * 4
            );
        } else {
            println!(
                "CPU: {:.2} s of {:.0} s ({:.1}% of one core)",
                cpu_seconds(),
                elapsed.as_secs_f64(),
                cpu_seconds() * 100.0 / elapsed.as_secs_f64()
            );
        }
    }

    const RI_MOUSE_MIDDLE_BUTTON_DOWN: u32 = 0x10;
    const RI_MOUSE_MIDDLE_BUTTON_UP: u32 = 0x20;
    const RI_MOUSE_BUTTON_4_DOWN: u32 = 0x40;
    const RI_MOUSE_BUTTON_4_UP: u32 = 0x80;
    const RI_MOUSE_BUTTON_5_DOWN: u32 = 0x100;
    const RI_MOUSE_BUTTON_5_UP: u32 = 0x200;
}

#[cfg(windows)]
fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, mut rest) = args.split_first().ok_or(USAGE)?;
    let mut seconds = 60;
    if let Some(n) = rest.first().and_then(|s| s.parse::<u32>().ok()) {
        if !(1..=3600).contains(&n) {
            return Err(USAGE.into());
        }
        seconds = n;
        rest = &rest[1..];
    }
    match (command.as_str(), rest) {
        ("selftest", []) => hook::self_test(),
        ("watch", []) => hook::watch(seconds),
        ("run", [_, ..]) => {
            let rules = rest.iter().map(|r| m68::remap::parse_rule(r)).collect::<Result<_, _>>()?;
            hook::run(rules, seconds)
        }
        _ => Err(USAGE.into()),
    }
}

#[cfg(not(windows))]
fn run() -> Result<(), String> {
    Err(format!("This program only works on Windows.\n{USAGE}"))
}

fn main() {
    if let Err(message) = run() {
        eprintln!("{message}");
        std::process::exit(1);
    }
}
