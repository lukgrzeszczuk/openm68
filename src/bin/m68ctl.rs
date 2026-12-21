//! Command-line version of the app, also used for testing.

const USAGE: &str = "Usage:
  m68ctl status              show the current settings
  m68ctl dpi 400,800,1600    set the DPI stages
  m68ctl stage 2             choose the active DPI stage, starting at 1
  m68ctl rate 1000           set the polling rate in Hz
  m68ctl scroll-accel on|off
  m68ctl motion-sync on|off
  m68ctl restore             restore the settings from before the first change";

#[cfg(windows)]
fn run() -> Result<(), String> {
    use m68::protocol::{Settings, Stage};
    use m68::{backup, hid::Finder, mouse};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let usage = || USAGE.to_string();
    if !matches!(
        args[..],
        ["status"] | ["restore"] | ["dpi" | "stage" | "rate" | "scroll-accel" | "motion-sync", _]
    ) {
        return Err(usage());
    }

    let mut link = Finder::new()?.open()?;
    let mut s: Settings = mouse::read_settings(&mut link)?;
    match args[..] {
        ["dpi", list] => {
            let dpi: Result<Vec<u16>, _> = list.split(',').map(|v| v.trim().parse()).collect();
            s.stages = dpi.map_err(|_| usage())?.into_iter().map(|d| Stage { x: d, y: d }).collect();
            s.active = s.active.min(s.stages.len().saturating_sub(1) as u8);
        }
        ["stage", n] => {
            s.active = n.parse::<u8>().ok().and_then(|n| n.checked_sub(1)).ok_or_else(usage)?
        }
        ["rate", hz] => s.rate = hz.parse().map_err(|_| usage())?,
        ["scroll-accel", v] => s.scroll_acceleration = on_off(v).ok_or_else(usage)?,
        ["motion-sync", v] => s.motion_sync = on_off(v).ok_or_else(usage)?,
        ["restore"] => s = backup::load()?,
        _ => {}
    }
    if args[0] != "status" {
        s = mouse::apply(&mut link, &s, backup::save_once)?;
    }

    println!("Firmware: {}", mouse::read_version(&mut link)?);
    for (i, stage) in s.stages.iter().enumerate() {
        let mark = if i == s.active as usize { "  (active)" } else { "" };
        println!("DPI stage {}: {} x {}{}", i + 1, stage.x, stage.y, mark);
    }
    println!("Polling rate: {} Hz", s.rate);
    println!("Scroll acceleration: {}", if s.scroll_acceleration { "on" } else { "off" });
    println!("MotionSync: {}", if s.motion_sync { "on" } else { "off" });
    Ok(())
}

#[cfg(windows)]
fn on_off(value: &str) -> Option<bool> {
    match value {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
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
