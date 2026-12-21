//! Started normally, the app adds its tray icon and opens the settings window.
//! `--tray` starts only the icon; `--window` runs only the window. `--updated` is used by
//! the version being replaced: it starts normally once that version has closed.
#![windows_subsystem = "windows"]

#[cfg(windows)]
mod system;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod updater;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    const TRAY: &str = "openm68-tray";
    const WINDOW: &str = "openm68-window";
    let option = std::env::args().nth(1);
    let option = option.as_deref();
    if option == Some("--window") {
        let Some(claim) = system::claim(WINDOW) else { return tray::open_settings() };
        claim.keep();
        if window::run().is_err() {
            std::process::exit(1);
        }
        return;
    }
    let updated = option == Some("--updated");
    if updated {
        drop(system::wait_to_claim(WINDOW));
        system::wait_until_window_closed();
    }
    if option != Some("--tray") {
        tray::open_settings();
    }
    let claim = if updated { system::wait_to_claim(TRAY) } else { system::claim(TRAY) };
    if let Some(claim) = claim {
        claim.keep();
        system::migrate_autostart();
        system::record_version();
        tray::run();
    }
}

#[cfg(not(windows))]
fn main() {}
