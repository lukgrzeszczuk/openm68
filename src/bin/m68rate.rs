//! Measures how many reports per second each mouse really sends, using Windows Raw Input.
//! Reads nothing from the mouse and changes nothing: it only counts what Windows receives.

const USAGE: &str = "Usage:
  m68rate [seconds]   count mouse reports for this long after the first movement (default 10)

To check a polling rate over wireless: set it with the cable (for example m68ctl rate 8000),
unplug the cable, run m68rate and move the mouse in fast circles until it finishes.";

#[cfg(windows)]
mod measure {
    use m68::rate::{likely_rate, summarize};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::time::Instant;
    use std::{mem, ptr};
    use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, DrawTextW, EndPaint, COLOR_WINDOW, DT_WORDBREAK, HBRUSH, PAINTSTRUCT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::{
        GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT,
        RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK, RIDI_DEVICENAME, RID_HEADER, RIM_TYPEMOUSE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    struct Device {
        name: String,
        times: Vec<f64>,
        last_second: u32,
    }

    #[derive(Default)]
    struct State {
        start: Option<Instant>,
        seconds: u32,
        background_seconds: u32,
        devices: HashMap<usize, Device>,
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::new(State::default());
    }

    pub fn run(seconds: u32) -> Result<(), String> {
        STATE.with(|s| s.borrow_mut().seconds = seconds);
        unsafe {
            let instance = GetModuleHandleW(ptr::null());
            let class_name = wide("OpenM68Rate");
            let class = WNDCLASSW {
                lpfnWndProc: Some(handle),
                hInstance: instance,
                lpszClassName: class_name.as_ptr(),
                hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                hbrBackground: (COLOR_WINDOW + 1) as usize as HBRUSH,
                ..mem::zeroed()
            };
            RegisterClassW(&class);
            // A visible window that must stay in front: Windows 11 passes a background
            // program only about 125 mouse reports per second, whatever the mouse sends.
            let title = wide("m68rate");
            let window = CreateWindowExW(
                WS_EX_TOPMOST,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                520,
                180,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            );
            if window.is_null() {
                return Err("Could not create the window that receives mouse input.".into());
            }
            ShowWindow(window, SW_SHOW);
            SetForegroundWindow(window);
            // Generic desktop page, mouse usage. INPUTSINK keeps the counts coming if the
            // window loses focus; the per-second lines then warn that they are limited.
            let mouse = RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x02,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: window,
            };
            if RegisterRawInputDevices(&mouse, 1, mem::size_of::<RAWINPUTDEVICE>() as u32) == 0 {
                return Err("Windows refused to pass mouse input to this program.".into());
            }
            println!("Click the m68rate window if it is not in front, then move the mouse in fast");
            println!("circles over it. Counting starts with the first movement.");
            SetTimer(window, 1, 1000, None);
            let mut msg: MSG = mem::zeroed();
            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        report();
        Ok(())
    }

    unsafe extern "system" fn handle(window: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_INPUT => received(lparam as HRAWINPUT),
            WM_TIMER => {
                if tick(GetForegroundWindow() == window) {
                    DestroyWindow(window);
                }
            }
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = mem::zeroed();
                let dc = BeginPaint(window, &mut paint);
                let mut text = wide(
                    "Keep this window in front and move the mouse in fast circles over it \
                     until it closes.\n\nWindows passes a program in the background only about \
                     125 mouse reports per second, so the count is only right while this \
                     window is in front.",
                );
                let mut area = mem::zeroed();
                GetClientRect(window, &mut area);
                area.left += 16;
                area.top += 16;
                area.right -= 16;
                DrawTextW(dc, text.as_mut_ptr(), -1, &mut area, DT_WORDBREAK);
                EndPaint(window, &paint);
                return 0;
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => {}
        }
        DefWindowProcW(window, msg, wparam, lparam)
    }

    unsafe fn received(input: HRAWINPUT) {
        let now = Instant::now();
        let mut header: RAWINPUTHEADER = mem::zeroed();
        let mut size = mem::size_of::<RAWINPUTHEADER>() as u32;
        let got = GetRawInputData(
            input,
            RID_HEADER,
            &mut header as *mut _ as *mut _,
            &mut size,
            mem::size_of::<RAWINPUTHEADER>() as u32,
        );
        if got == u32::MAX || header.dwType != RIM_TYPEMOUSE {
            return;
        }
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            let start = *s.start.get_or_insert(now);
            let device = s.devices.entry(header.hDevice as usize).or_insert_with(|| Device {
                name: device_name(header.hDevice),
                times: Vec::new(),
                last_second: 0,
            });
            device.times.push(now.duration_since(start).as_secs_f64());
        });
    }

    /// Prints each device's count for the second just ended. True when time is up.
    fn tick(in_front: bool) -> bool {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            let Some(start) = s.start else { return false };
            if !in_front {
                s.background_seconds += 1;
            }
            let elapsed = start.elapsed().as_secs_f64();
            let mut line = format!("{:>4.0} s:", elapsed);
            for device in s.devices.values_mut() {
                let total = device.times.len() as u32;
                line += &format!("  {} {}/s", short(&device.name), total - device.last_second);
                device.last_second = total;
            }
            if !in_front {
                line += "  (window not in front: limited by Windows)";
            }
            println!("{line}");
            elapsed >= s.seconds as f64
        })
    }

    fn report() {
        STATE.with(|s| {
            let s = s.borrow();
            println!();
            if s.devices.is_empty() {
                println!("No mouse movement was received.");
            }
            if s.background_seconds > 0 {
                println!(
                    "The window was not in front for {} s, so these numbers are too low. Run it again.",
                    s.background_seconds
                );
            }
            for device in s.devices.values() {
                let summary = summarize(&device.times);
                let verdict = match likely_rate(summary.peak) {
                    Some(hz) => format!("works at {hz} Hz"),
                    None => "too few reports to tell".into(),
                };
                println!("{}: {verdict}", describe(&device.name));
                println!(
                    "  {} reports; best second {}, typical {} per second",
                    summary.reports, summary.peak, summary.typical
                );
            }
        });
    }

    fn device_name(device: HANDLE) -> String {
        unsafe {
            let mut len = 0u32;
            GetRawInputDeviceInfoW(device, RIDI_DEVICENAME, ptr::null_mut(), &mut len);
            let mut name = vec![0u16; len as usize];
            if GetRawInputDeviceInfoW(device, RIDI_DEVICENAME, name.as_mut_ptr() as *mut _, &mut len)
                == u32::MAX
            {
                return String::new();
            }
            String::from_utf16_lossy(&name).trim_end_matches('\0').to_uppercase()
        }
    }

    fn short(name: &str) -> &'static str {
        if name.contains("VID_046A&PID_0331") {
            "receiver"
        } else if name.contains("VID_046A&PID_0335") {
            "cable"
        } else {
            "other"
        }
    }

    fn describe(name: &str) -> String {
        match short(name) {
            "receiver" => "M68 Pro over the wireless receiver (046A:0331)".into(),
            "cable" => "M68 Pro over the cable (046A:0335)".into(),
            _ if name.is_empty() => "Other mouse".into(),
            _ => format!("Other mouse ({name})"),
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }
}

#[cfg(windows)]
fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds = match args.as_slice() {
        [] => 10,
        [s] => match s.parse::<u32>() {
            Ok(n) if (1..=120).contains(&n) => n,
            _ => return Err(USAGE.into()),
        },
        _ => return Err(USAGE.into()),
    };
    measure::run(seconds)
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
