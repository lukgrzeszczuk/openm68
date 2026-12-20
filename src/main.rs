//! Started normally, the app adds its tray icon and opens the settings window.
//! `--tray` starts only the icon; `--window` runs only the window.
#![windows_subsystem = "windows"]

#[cfg(windows)]
mod system;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    let option = std::env::args().nth(1);
    if option.as_deref() == Some("--window") {
        if !system::claim("openm68-window") {
            tray::open_settings();
        } else if window::run().is_err() {
            std::process::exit(1);
        }
        return;
    }
    if option.as_deref() != Some("--tray") {
        tray::open_settings();
    }
    if system::claim("openm68-tray") {
        system::migrate_autostart();
        tray::run();
    }
}

#[cfg(not(windows))]
fn main() {}
