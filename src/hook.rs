//! Remaps mouse buttons with a Windows mouse hook. The hook is not told which mouse was used,
//! so Raw Input, which reports the same clicks, supplies that. While the app in front has no
//! remapped buttons, neither of them runs. See `docs/remapping.md`.

use crate::apps;
use crate::remap::{is_extended, key_codes, Action, Button, Config, Keys, Remapper, Rule};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use std::{mem, ptr, thread};
use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE,
    RAWINPUTHEADER, RIDEV_INPUTSINK, RIDEV_REMOVE, RIDI_DEVICENAME, RID_INPUT, RIM_TYPEMOUSE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// How long a button event may be held up to learn which mouse it came from. It normally
/// takes no time; Windows removes hooks that take much longer.
const LONGEST_WAIT: Duration = Duration::from_millis(20);
/// A click that Raw Input reported but the hook has not seen after this long means that
/// Windows has removed the hook.
const HOOK_LOST_MS: u32 = 500;
const LOSE_HOOK: u32 = WM_APP + 1;
/// Timers: a click the hook has not seen, and a regular look at the app in front. Windows can
/// also report changes (EVENT_SYSTEM_FOREGROUND), but it leaves some out.
const LOST: usize = 1;
const LOOK: usize = 2;
const LOOK_MS: u32 = 250;
/// Between the steps of a macro, so that programs can keep up.
const STEP_PAUSE: Duration = Duration::from_millis(30);

/// True for the M68 Pro, over the receiver or the cable.
pub fn is_m68(device: &str) -> bool {
    device.contains("VID_046A&PID_0331") || device.contains("VID_046A&PID_0335")
}

/// Remapping that runs until this is dropped.
pub struct Hook {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl Hook {
    /// `ours` decides from a device name whether its buttons are remapped. The name is empty
    /// for input made by programs.
    pub fn start(config: Config, ours: fn(&str) -> bool) -> Result<Hook, String> {
        let (ready, started) = channel();
        let thread = thread::spawn(move || {
            // Keys are sent from another thread, so the hook can return at once.
            let (keys, jobs) = channel::<Strokes>();
            let sender = thread::spawn(move || {
                for strokes in jobs {
                    strokes.send();
                }
            });
            unsafe {
                match set_up(config, ours, keys) {
                    Ok(()) => {
                        let _ = ready.send(Ok(GetCurrentThreadId()));
                        let mut msg: MSG = mem::zeroed();
                        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                            if msg.message == LOSE_HOOK {
                                with_state(|s| UnhookWindowsHookEx(s.hook as HHOOK));
                            }
                            DispatchMessageW(&msg);
                        }
                    }
                    Err(e) => {
                        let _ = ready.send(Err(e));
                    }
                }
                clean_up();
            }
            let _ = sender.join();
        });
        match started.recv() {
            Ok(Ok(thread_id)) => Ok(Hook { thread_id, thread: Some(thread) }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("The button remapping could not start.".into()),
        }
    }

    /// Makes Windows forget the hook, as it does with a slow one. Only for tests.
    pub fn lose(&self) {
        unsafe { PostThreadMessageW(self.thread_id, LOSE_HOOK, 0, 0) };
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Keys to press and release in one go, so that nothing can come in between.
#[derive(Default)]
struct Strokes {
    down: Keys,
    up: Keys,
}

impl Strokes {
    fn tap(keys: &[u16]) -> Strokes {
        Strokes { down: keys.into(), up: keys.iter().rev().copied().collect() }
    }

    fn send(&self) {
        let inputs: Vec<INPUT> =
            self.down.iter().map(|&k| input(k, 0)).chain(self.up.iter().map(|&k| input(k, KEYEVENTF_KEYUP))).collect();
        if !inputs.is_empty() {
            unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), mem::size_of::<INPUT>() as i32) };
        }
    }
}

/// Plays one macro at a time on its own thread, so that other buttons keep working.
#[derive(Default)]
struct Player {
    playing: Option<(JoinHandle<()>, Arc<AtomicBool>)>,
}

impl Player {
    /// Plays the steps, or stops the macro that is still playing.
    fn toggle(&mut self, steps: Vec<Keys>) {
        if self.playing.as_ref().is_some_and(|p| !p.0.is_finished()) {
            return self.stop();
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = thread::spawn(move || {
            for step in steps {
                if stopped.load(Ordering::Relaxed) {
                    return;
                }
                Strokes::tap(&step).send();
                thread::sleep(STEP_PAUSE);
            }
        });
        self.playing = Some((thread, stop));
    }

    fn stop(&self) {
        if let Some((_, stop)) = &self.playing {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

struct RawButton {
    button: Button,
    down: bool,
    device: usize,
}

struct State {
    ours: fn(&str) -> bool,
    config: Config,
    /// The window in front and the rules for its app. The window is 0 until it is known.
    front: (isize, Vec<Rule>),
    /// True while the app in front has no rules, so that nothing watches the mouse.
    paused: bool,
    remapper: Remapper,
    keys: Sender<Strokes>,
    player: Player,
    /// Whether each device's buttons are remapped.
    devices: HashMap<usize, bool>,
    /// Raw Input button events that the hook has not seen yet.
    waiting: VecDeque<RawButton>,
    /// Button events that were given up on: drop their Raw Input when it does come, so it is
    /// not taken for a later click.
    late: Vec<(Button, bool)>,
    window: isize,
    hook: isize,
}

impl State {
    /// The oldest matching Raw Input event. Older ones are dropped too, because the hook sees
    /// button events in the same order.
    fn take(&mut self, button: Button, down: bool) -> Option<RawButton> {
        let i = self.waiting.iter().position(|r| r.button == button && r.down == down)?;
        self.waiting.drain(..=i).next_back()
    }
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with_borrow_mut(|s| s.as_mut().map(f))
}

unsafe fn set_up(config: Config, ours: fn(&str) -> bool, keys: Sender<Strokes>) -> Result<(), String> {
    let instance = GetModuleHandleW(ptr::null());
    let name: Vec<u16> = "OpenM68Buttons\0".encode_utf16().collect();
    let class = WNDCLASSW {
        lpfnWndProc: Some(handle),
        hInstance: instance,
        lpszClassName: name.as_ptr(),
        ..mem::zeroed()
    };
    RegisterClassW(&class); // fails harmlessly when remapping is started again
    let window = CreateWindowExW(
        0, name.as_ptr(), ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, ptr::null_mut(), instance, ptr::null(),
    );
    if window.is_null() {
        return Err("Could not create the window that receives mouse input.".into());
    }
    STATE.set(Some(State {
        ours,
        config,
        front: (0, Vec::new()),
        paused: true,
        remapper: Remapper::default(),
        keys,
        player: Player::default(),
        devices: HashMap::new(),
        waiting: VecDeque::new(),
        late: Vec::new(),
        window: window as isize,
        hook: 0,
    }));
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
    // Try both now, so that a refusal is noticed whatever app is in front.
    if !raw_input(window as isize) {
        return Err("Windows refused to pass mouse input to this program.".into());
    }
    if !install() {
        return Err("Windows refused the mouse hook.".into());
    }
    with_state(|s| s.paused = false);
    SetTimer(window, LOOK, LOOK_MS, None);
    look_at_front();

    Ok(())
}

/// Asks Windows for a copy of the mouse input, or stops that when `window` is 0.
unsafe fn raw_input(window: isize) -> bool {
    let flags = if window == 0 { RIDEV_REMOVE } else { RIDEV_INPUTSINK };
    let mouse = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x02, dwFlags: flags, hwndTarget: window as HWND };
    RegisterRawInputDevices(&mouse, 1, mem::size_of::<RAWINPUTDEVICE>() as u32) != 0
}

/// Finds the rules for the app in front, and pauses or resumes to match.
unsafe fn look_at_front() {
    let window = GetForegroundWindow() as isize;
    // There is briefly no window in front while switching.
    if window == 0 || with_state(|s| s.front.0) == Some(window) {
        return;
    }
    let exe = apps::exe_of(window as HWND);
    let change = with_state(|s| {
        // An app that is not known yet is looked at again next time.
        s.front = (if exe.is_some() { window } else { 0 }, s.config.rules_for(exe.as_deref()));
        let pause = s.front.1.is_empty();
        // A macro may open another app itself, but must never go on in one without remapping.
        if exe.as_deref().and_then(|e| s.config.app(e)).is_some_and(|a| !a.enabled) {
            s.player.stop();
        }
        if mem::replace(&mut s.paused, pause) == pause {
            return None;
        }
        s.waiting.clear();
        s.late.clear();
        let up = if pause { s.remapper.release_all() } else { Vec::new() };
        let _ = s.keys.send(Strokes { up, ..Strokes::default() });
        let hook = if pause { mem::take(&mut s.hook) } else { 0 };
        Some((pause, s.window, hook))
    });
    match change.flatten() {
        Some((true, window, hook)) => {
            UnhookWindowsHookEx(hook as HHOOK);
            raw_input(0);
            KillTimer(window as HWND, LOST);
        }
        Some((false, window, _)) => {
            raw_input(window);
            install();
        }
        None => {}
    }
}

/// Removes the hook and lets go of every key. Dropping the state also ends the key thread.
unsafe fn clean_up() {
    let Some(mut state) = STATE.take() else { return };
    UnhookWindowsHookEx(state.hook as HHOOK);
    raw_input(0);
    let _ = state.keys.send(Strokes { up: state.remapper.release_all(), ..Strokes::default() });
    state.player.stop();
    if let Some((thread, _)) = state.player.playing.take() {
        let _ = thread.join();
    }
    DestroyWindow(state.window as HWND);
}

/// Sets the hook, replacing an old one.
unsafe fn install() -> bool {
    let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), GetModuleHandleW(ptr::null()), 0) as isize;
    if let Some(old) = with_state(|s| mem::replace(&mut s.hook, hook)) {
        if old != 0 {
            UnhookWindowsHookEx(old as HHOOK);
        }
    }
    hook != 0
}

unsafe extern "system" fn handle(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_INPUT => received(l as HRAWINPUT),
        WM_TIMER if w == LOOK => look_at_front(),
        WM_TIMER => {
            KillTimer(window, w);
            let lost = with_state(|s| {
                let lost = !s.waiting.is_empty() && !s.paused;
                s.waiting.clear();
                lost
            });
            if lost == Some(true) {
                install();
            }
        }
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
    let flags = raw.data.mouse.Anonymous.Anonymous.usButtonFlags;
    // RI_MOUSE_... values: middle, back and forward, each down and up.
    for (flag, button, down) in [
        (0x10, Button::Middle, true),
        (0x20, Button::Middle, false),
        (0x40, Button::Back, true),
        (0x80, Button::Back, false),
        (0x100, Button::Forward, true),
        (0x200, Button::Forward, false),
    ] {
        if flags & flag == 0 {
            continue;
        }
        with_state(|s| {
            if let Some(i) = s.late.iter().position(|l| *l == (button, down)) {
                s.late.remove(i);
                return;
            }
            s.waiting.push_back(RawButton { button, down, device: raw.header.hDevice as usize });
            SetTimer(s.window as HWND, LOST, HOOK_LOST_MS, None);
        });
    }
}

unsafe extern "system" fn on_mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let message = w as u32;
    if code == HC_ACTION as i32 && message != WM_MOUSEMOVE {
        let extra = (*(l as *const MSLLHOOKSTRUCT)).mouseData >> 16;
        let event = match (message, extra) {
            (WM_MBUTTONDOWN, _) => Some((Button::Middle, true)),
            (WM_MBUTTONUP, _) => Some((Button::Middle, false)),
            (WM_XBUTTONDOWN, 1) => Some((Button::Back, true)),
            (WM_XBUTTONUP, 1) => Some((Button::Back, false)),
            (WM_XBUTTONDOWN, 2) => Some((Button::Forward, true)),
            (WM_XBUTTONUP, 2) => Some((Button::Forward, false)),
            _ => None,
        };
        if event.is_some_and(|(button, down)| on_button(button, down)) {
            return 1;
        }
    }
    CallNextHookEx(ptr::null_mut(), code, w, l)
}

/// True if the event must be hidden from other programs.
unsafe fn on_button(button: Button, down: bool) -> bool {
    let start = Instant::now();
    let found = loop {
        // Raw Input for this event is normally queued already. Only Raw Input messages are
        // taken, so nothing else can run in between.
        let mut msg: MSG = mem::zeroed();
        while PeekMessageW(&mut msg, ptr::null_mut(), WM_INPUT, WM_INPUT, PM_REMOVE | (QS_RAWINPUT << 16)) != 0 {
            DispatchMessageW(&msg);
        }
        let found = with_state(|s| s.take(button, down)).flatten();
        let left = LONGEST_WAIT.saturating_sub(start.elapsed()).as_millis() as u32;
        if found.is_some() || left == 0 {
            break found;
        }
        MsgWaitForMultipleObjectsEx(0, ptr::null(), left, QS_RAWINPUT, MWMO_INPUTAVAILABLE);
    };
    if down {
        look_at_front(); // normally known already
    }
    with_state(|s| {
        let ours = match found {
            Some(raw) => {
                let ours = s.ours;
                *s.devices.entry(raw.device).or_insert_with(|| ours(&device_name(raw.device as HANDLE)))
            }
            None => {
                s.late.push((button, down));
                false
            }
        };
        let rules = if ours { s.front.1.as_slice() } else { &[] };
        let strokes = match s.remapper.handle(button, down, rules) {
            Action::Pass => return false,
            Action::Play(steps) => {
                s.player.toggle(steps);
                return true;
            }
            Action::Tap(keys) => Strokes::tap(&keys),
            Action::Press(down) => Strokes { down, ..Strokes::default() },
            Action::Release(up) => Strokes { up, ..Strokes::default() },
        };
        s.keys.send(strokes).is_ok()
    })
    .unwrap_or(false)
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

fn input(key: u16, mut flags: u32) -> INPUT {
    if is_extended(key) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    let scan = unsafe { MapVirtualKeyW(key as u32, MAPVK_VK_TO_VSC) } as u16;
    let ki = KEYBDINPUT { wVk: key, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
}

/// The known keys that are down now, for recording a shortcut. Right-hand modifiers count as
/// the left-hand ones.
pub fn keys_down() -> Vec<u16> {
    let down = |key: u16| unsafe { GetAsyncKeyState(key as i32) as u16 & 0x8000 != 0 };
    key_codes()
        .into_iter()
        .filter(|&key| {
            down(key)
                || match key {
                    0xA2 => down(0xA3),
                    0xA0 => down(0xA1),
                    0xA4 => down(0xA5),
                    0x5B => down(0x5C),
                    _ => false,
                }
        })
        .collect()
}
