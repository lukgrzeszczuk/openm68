//! The settings window. Runs as its own process, so its memory is freed when it closes.
//! All communication with the mouse happens on one worker thread.

use crate::system::{self, ShowUpdate};
use crate::{tray, updater};
use m68::hid::{Connection, Finder, HidLink};
use m68::hook::keys_down;
use m68::mouse::{self, Edit};
use m68::protocol::{reports_battery, Settings, MAX_DPI, MIN_DPI};
use m68::remap::{keys_label, keys_text, parse_keys, Config, Recorded, Recorder, BUTTONS};
use m68::{backup, protocol::Stage};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The battery level changes slowly, so it is read again only this often.
const BATTERY_INTERVAL: Duration = Duration::from_secs(60);

slint::include_modules!();

enum Command {
    /// Look for the mouse and read it again.
    Check,
    Edit(Edit),
    Undo,
    Retry,
    Restore,
    Dismiss,
    Stop,
}

/// A value typed into a DPI field but not saved yet.
#[derive(Clone)]
struct Draft {
    index: usize,
    axis: i32,
    text: String,
}

pub fn run() -> Result<(), slint::PlatformError> {
    let window = MainWindow::new()?;
    system::stop_raw_input();
    window.set_stages(ModelRc::new(VecModel::<StageRow>::default()));
    window.set_app_version(env!("CARGO_PKG_VERSION").into());
    window.set_autostart(system::autostart_enabled());
    window.global::<Theme>().set_choice(system::load_theme());
    show_backup(&window);
    show_buttons(&window);
    if let Some((when, settings)) = system::load_last_read() {
        window.set_last_when(when.into());
        window.set_last_settings(summary(&settings).into());
    }
    if let Some((level, when)) = system::load_battery() {
        window.set_battery(level as i32);
        window.set_battery_when(when.into());
    }

    if let Some(on) = updater::daily() {
        window.set_update_choice(on as i32);
    }
    let show_update = ShowUpdate::open();
    show_updates(&window, &show_update);

    let (send, receive) = channel();
    let checking = Arc::new(AtomicBool::new(true));
    let worker = {
        let (window, checking) = (window.as_weak(), checking.clone());
        std::thread::spawn(move || Worker::new(window).run(receive, &checking))
    };
    let _ = send.send(Command::Check);

    let draft = Rc::new(RefCell::new(None));
    connect(&window, &send, &draft);

    // Notices the cable and changes made with the mouse's own button. Only runs while
    // the window is open.
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_secs(2), {
        let (send, window) = (send.clone(), window.as_weak());
        move || {
            if let Some(window) = window.upgrade() {
                show_updates(&window, &show_update);
                show_buttons(&window); // the tray menu can switch remapping off
            }
            if !checking.swap(true, Ordering::Relaxed) {
                let _ = send.send(Command::Check);
            }
        }
    });

    window.run()?;

    // Save a valid value that is still being typed, then let pending changes finish.
    timer.stop();
    if let Some(edit) = draft.borrow_mut().take().and_then(|d| draft_edit(&window, &d)) {
        let _ = send.send(Command::Edit(edit));
    }
    let _ = send.send(Command::Stop);
    let _ = worker.join();
    // Never stop while the files of the app are being replaced. The lock is kept until the
    // process ends, so that this cannot start now either.
    std::mem::forget(updater::wait_until_replaced());
    Ok(())
}

fn connect(window: &MainWindow, send: &Sender<Command>, draft: &Rc<RefCell<Option<Draft>>>) {
    // Saves the value being typed, if any, so later actions apply to the right stage.
    let commit: Rc<dyn Fn()> = Rc::new({
        let (window, send, draft) = (window.as_weak(), send.clone(), draft.clone());
        move || {
            let (Some(d), Some(window)) = (draft.borrow_mut().take(), window.upgrade()) else {
                return;
            };
            match draft_edit(&window, &d) {
                Some(edit) => {
                    let _ = send.send(Command::Edit(edit));
                }
                None => {
                    window.set_invalid_axis(d.axis);
                    window.set_invalid_stage(d.index as i32);
                }
            }
        }
    });
    let action = |make: fn(i32) -> Command| {
        let (send, commit) = (send.clone(), commit.clone());
        move |value: i32| {
            commit();
            let _ = send.send(make(value));
        }
    };

    connect_updates(window, commit.clone());
    connect_buttons(window);

    window.on_draft({
        let (window, draft) = (window.as_weak(), draft.clone());
        move |index, axis, text| {
            if let Some(window) = window.upgrade() {
                window.set_invalid_stage(-1);
            }
            *draft.borrow_mut() = Some(Draft { index: index as usize, axis, text: text.into() });
        }
    });
    window.on_commit_draft({
        let commit = commit.clone();
        move || commit()
    });
    window.on_cancel_draft({
        let (window, draft) = (window.as_weak(), draft.clone());
        move || {
            draft.borrow_mut().take();
            if let Some(window) = window.upgrade() {
                window.set_invalid_stage(-1);
            }
        }
    });

    window.on_use_stage(action(|i| Command::Edit(Edit::Use(i as usize))));
    window.on_remove_stage({
        let (window, remove) = (window.as_weak(), action(|i| Command::Edit(Edit::RemoveStage(i as usize))));
        move |index| {
            remove(index);
            if let Some(window) = window.upgrade() {
                window.set_invalid_stage(-1); // the stage numbers are about to shift
            }
        }
    });
    window.on_set_rate(action(|hz| Command::Edit(Edit::Rate(hz as u16))));
    let simple = |make: fn(i32) -> Command| {
        let run = action(make);
        move || run(0)
    };
    window.on_add_stage(simple(|_| Command::Edit(Edit::AddStage)));
    window.on_undo(simple(|_| Command::Undo));
    window.on_retry(simple(|_| Command::Retry));
    window.on_dismiss(simple(|_| Command::Dismiss));
    window.on_check_again(simple(|_| Command::Check));
    window.on_restore(simple(|_| Command::Restore));
    window.on_toggle_acceleration({
        let (window, run) = (window.as_weak(), action(|on| Command::Edit(Edit::ScrollAcceleration(on != 0))));
        move || {
            if let Some(window) = window.upgrade() {
                run(!window.get_acceleration() as i32);
            }
        }
    });
    window.on_toggle_motion_sync({
        let (window, run) = (window.as_weak(), action(|on| Command::Edit(Edit::MotionSync(on != 0))));
        move || {
            if let Some(window) = window.upgrade() {
                run(!window.get_motion_sync() as i32);
            }
        }
    });
    window.on_toggle_separate({
        let (window, send, commit) = (window.as_weak(), send.clone(), commit.clone());
        move || {
            commit();
            let Some(window) = window.upgrade() else { return };
            let separate = !window.get_separate();
            window.set_separate(separate);
            window.set_invalid_stage(-1);
            if !separate && window.get_stages().iter().any(|s| s.x != s.y) {
                let _ = send.send(Command::Edit(Edit::JoinAxes));
            }
        }
    });
    window.on_choose_theme({
        let window = window.as_weak();
        move |choice| {
            if let Some(window) = window.upgrade() {
                window.global::<Theme>().set_choice(choice);
            }
            system::save_theme(choice);
        }
    });
    window.on_toggle_autostart({
        let window = window.as_weak();
        move || {
            if let Some(window) = window.upgrade() {
                system::set_autostart(!window.get_autostart());
                window.set_autostart(system::autostart_enabled());
            }
        }
    });
}

fn show_buttons(window: &MainWindow) {
    let config = system::load_buttons();
    let row = |button| match config.keys(button) {
        Some(keys) => ButtonRow { keys: keys_text(keys).into(), label: keys_label(keys).into() },
        None => ButtonRow { keys: "".into(), label: "Normal".into() },
    };
    let rows: Vec<ButtonRow> = BUTTONS.into_iter().map(row).collect();
    if !window.get_buttons().iter().eq(rows.iter().cloned()) {
        window.set_buttons(ModelRc::new(VecModel::from(rows)));
    }
    window.set_remap(config.enabled);
    window.set_autostart(system::autostart_enabled());
}

fn change_buttons(window: &slint::Weak<MainWindow>, change: impl FnOnce(&mut Config)) {
    let mut config = system::load_buttons();
    change(&mut config);
    system::save_buttons(&config);
    tray::buttons_changed();
    if let Some(window) = window.upgrade() {
        show_buttons(&window);
    }
}

fn connect_buttons(window: &MainWindow) {
    window.on_toggle_remap({
        let window = window.as_weak();
        move || change_buttons(&window, |c| c.enabled = !c.enabled)
    });
    window.on_set_button({
        let window = window.as_weak();
        // Empty text gives the button its normal job back.
        move |index, keys| {
            let keys = if keys.is_empty() { None } else { parse_keys(&keys).ok() };
            change_buttons(&window, |c| c.set(BUTTONS[index as usize], keys));
        }
    });
    // The keys are read from Windows rather than from key events, because those carry the
    // typed character, which depends on Shift and the keyboard layout.
    let timer = Rc::new(slint::Timer::default());
    window.on_record({
        let (window, timer) = (window.as_weak(), timer.clone());
        move |index| {
            let (window, recorder, stop) = (window.clone(), RefCell::new(Recorder::default()), timer.clone());
            timer.start(slint::TimerMode::Repeated, Duration::from_millis(10), move || {
                let Some(shown) = window.upgrade() else { return };
                let result = if shown.get_recording() != index || !system::settings_in_front() {
                    Some(Recorded::Cancelled)
                } else {
                    recorder.borrow_mut().step(&keys_down())
                };
                let Some(result) = result else { return };
                stop.stop();
                if shown.get_recording() == index {
                    shown.set_recording(-1);
                }
                if let Recorded::Keys(keys) = result {
                    change_buttons(&window, |c| c.set(BUTTONS[index as usize], Some(keys)));
                }
            });
        }
    });
}

/// Shows a version found by the tray, and turns to it if the user asked for that there.
fn show_updates(window: &MainWindow, show_update: &ShowUpdate) {
    let found = updater::found().map(|v| v.to_string()).unwrap_or_default();
    if window.get_update_version() != found.as_str() {
        window.set_update_version(found.into());
        // The result of an earlier check no longer applies.
        if window.get_update_state() != UpdateState::Busy {
            window.set_update_state(UpdateState::Idle);
            window.set_update_text("".into());
        }
    }
    if show_update.asked() {
        window.set_page(2);
    }
}

fn connect_updates(window: &MainWindow, commit: Rc<dyn Fn()>) {
    window.on_open_release(|| system::open_page(updater::RELEASES_PAGE));
    window.on_choose_updates({
        let window = window.as_weak();
        move |on| {
            updater::set_daily(on);
            if let Some(window) = window.upgrade() {
                window.set_update_choice(on as i32);
                if on {
                    window.invoke_check_updates();
                }
            }
        }
    });
    window.on_check_updates({
        let window = window.as_weak();
        move || update_task(&window, |_| updater::check().map(|_| false))
    });
    window.on_install_update({
        let window = window.as_weak();
        move || {
            commit();
            update_task(&window, |progress| updater::install(progress));
        }
    });
}

/// Runs one update task at a time, away from the window. A task returns true if a new version
/// has been started, which waits for this window to close.
fn update_task(
    window: &slint::Weak<MainWindow>,
    task: impl FnOnce(Box<dyn Fn(String)>) -> Result<bool, String> + Send + 'static,
) {
    let Some(shown) = window.upgrade().filter(|w| w.get_update_state() != UpdateState::Busy) else { return };
    let show = |window: &MainWindow, state: UpdateState, text: String| {
        window.set_update_text(text.into());
        window.set_update_state(state);
    };
    show(&shown, UpdateState::Busy, "Checking...".into());
    let window = window.clone();
    std::thread::spawn(move || {
        let progress = {
            let (window, last) = (window.clone(), RefCell::new(String::new()));
            move |text: String| {
                if last.replace(text.clone()) != text {
                    let _ = window.upgrade_in_event_loop(move |w| w.set_update_text(text.into()));
                }
            }
        };
        let result = task(Box::new(progress));
        if result == Ok(true) {
            let _ = slint::quit_event_loop();
            return;
        }
        let _ = window.upgrade_in_event_loop(move |w| {
            let found = updater::found();
            w.set_update_version(found.map(|v| v.to_string()).unwrap_or_default().into());
            match result {
                Err(message) => show(&w, UpdateState::Failed, message),
                Ok(_) if found.is_some() => show(&w, UpdateState::Idle, String::new()),
                Ok(_) => show(&w, UpdateState::Idle, "This is the latest version.".into()),
            }
        });
    });
}

/// Turns typed text into a change, or `None` if it is not a valid DPI value.
fn draft_edit(window: &MainWindow, draft: &Draft) -> Option<Edit> {
    let dpi = draft.text.trim().parse::<u16>().ok()?;
    if !(MIN_DPI..=MAX_DPI).contains(&dpi) {
        return None;
    }
    let (x, y) = match (window.get_separate(), draft.axis) {
        (false, _) => (Some(dpi), Some(dpi)),
        (true, 0) => (Some(dpi), None),
        (true, _) => (None, Some(dpi)),
    };
    Some(Edit::Dpi { index: draft.index, x, y })
}

fn summary(s: &Settings) -> String {
    let dpi: Vec<String> = s
        .stages
        .iter()
        .map(|&Stage { x, y }| if x == y { x.to_string() } else { format!("{x} x {y}") })
        .collect();
    format!(
        "DPI {} (stage {} in use), {} Hz, scroll acceleration {}, MotionSync {}",
        dpi.join(", "),
        s.active + 1,
        s.rate,
        if s.scroll_acceleration { "on" } else { "off" },
        if s.motion_sync { "on" } else { "off" }
    )
}

fn show_backup(window: &MainWindow) {
    let text = if backup::exists() { backup::load().map(|s| summary(&s)).unwrap_or_default() } else { String::new() };
    window.set_backup(text.into());
}

fn show_settings(window: &MainWindow, s: &Settings) {
    // Update rows in place, so the field being edited keeps its focus.
    let model = window.get_stages();
    if let Some(rows) = model.as_any().downcast_ref::<VecModel<StageRow>>() {
        for (i, stage) in s.stages.iter().enumerate() {
            let row = StageRow { x: stage.x as i32, y: stage.y as i32 };
            match rows.row_data(i) {
                Some(old) if old == row => {}
                Some(_) => rows.set_row_data(i, row),
                None => rows.push(row),
            }
        }
        while rows.row_count() > s.stages.len() {
            rows.remove(rows.row_count() - 1);
        }
    }
    if s.stages.iter().any(|s| s.x != s.y) {
        window.set_separate(true);
    }
    window.set_active(s.active as i32);
    window.set_rate(s.rate as i32);
    window.set_acceleration(s.scroll_acceleration);
    window.set_motion_sync(s.motion_sync);
}

struct Worker {
    window: slint::Weak<MainWindow>,
    finder: Option<Finder>,
    link: Option<HidLink>,
    known: Option<Settings>,
    undo: Option<Settings>,
    failed: Option<Edit>,
    /// Whether the connected mouse's firmware reports a usable battery level.
    battery_supported: bool,
    /// When the battery was last read over the current connection.
    battery_read: Option<Instant>,
}

impl Worker {
    fn new(window: slint::Weak<MainWindow>) -> Self {
        Worker {
            window,
            finder: None,
            link: None,
            known: None,
            undo: None,
            failed: None,
            battery_supported: false,
            battery_read: None,
        }
    }

    fn run(mut self, commands: Receiver<Command>, checking: &AtomicBool) {
        for command in commands {
            match command {
                Command::Check => {
                    self.check();
                    checking.store(false, Ordering::Relaxed);
                }
                Command::Edit(edit) => self.edit(edit, true),
                Command::Undo => {
                    if let Some(previous) = self.undo.take() {
                        self.edit(Edit::Replace(previous), false);
                    }
                }
                Command::Retry => {
                    if let Some(edit) = self.failed.take() {
                        self.edit(edit, true);
                    }
                }
                Command::Restore => match backup::load() {
                    Ok(settings) => self.edit(Edit::Replace(settings), true),
                    Err(message) => self.status(Status::Error, message),
                },
                Command::Dismiss => {
                    self.failed = None;
                    self.status(Status::Idle, String::new());
                }
                Command::Stop => return,
            }
        }
    }

    fn ui(&self, update: impl FnOnce(MainWindow) + Send + 'static) {
        let _ = self.window.upgrade_in_event_loop(update);
    }

    fn status(&self, status: Status, text: String) {
        let can_undo = self.undo.is_some();
        self.ui(move |w| {
            w.set_status_text(text.into());
            w.set_status(status);
            w.set_can_undo(can_undo);
        });
    }

    /// Opens the mouse if needed and reads its settings.
    fn read(&mut self) -> Result<Settings, String> {
        if self.link.is_none() {
            if self.finder.is_none() {
                self.finder = Some(Finder::new()?);
            }
            if let Some(finder) = &mut self.finder {
                let mut link = finder.open()?;
                let version = mouse::read_version(&mut link)?;
                let supported = reports_battery(&version);
                self.battery_supported = supported;
                self.battery_read = None;
                self.ui(move |w| {
                    w.set_firmware(version.into());
                    w.set_battery_supported(supported);
                });
                self.link = Some(link);
            }
        }
        let link = self.link.as_mut().ok_or("The mouse is not connected.")?;
        let result = mouse::read_settings(link);
        if result.is_err() {
            self.link = None;
        }
        result
    }

    fn check(&mut self) {
        // One retry, because an open connection goes stale when the cable is replugged.
        let was_open = self.link.is_some();
        let mut result = self.read();
        if result.is_err() && was_open {
            result = self.read();
        }
        match result {
            Ok(settings) => {
                if self.known.as_ref() != Some(&settings) {
                    // First read, or changed on the mouse itself: undo would be misleading.
                    if self.known.is_some() && self.undo.take().is_some() {
                        self.status(Status::Idle, String::new());
                    }
                    self.show(settings);
                }
                self.update_battery();
            }
            Err(message) => self.disconnected(message),
        }
    }

    /// Reads the battery level if the firmware reports it and it has not been read recently.
    /// A failure here is not shown: the settings were just read, so the link works.
    fn update_battery(&mut self) {
        if !self.battery_supported || self.battery_read.is_some_and(|t| t.elapsed() < BATTERY_INTERVAL) {
            return;
        }
        let Some(link) = self.link.as_mut() else { return };
        if let Ok(level) = mouse::read_battery(link) {
            self.battery_read = Some(Instant::now());
            let when = system::save_battery(level);
            self.ui(move |w| {
                w.set_battery(level as i32);
                w.set_battery_when(when.into());
                w.set_battery_live(true);
            });
        }
    }

    fn show(&mut self, settings: Settings) {
        self.known = Some(settings.clone());
        let when = system::save_last_read(&settings);
        self.ui(move |w| {
            show_settings(&w, &settings);
            show_backup(&w); // m68ctl may have made one
            w.set_last_when(when.into());
            w.set_last_settings(summary(&settings).into());
            w.set_link(Link::Ready);
        });
    }

    fn disconnected(&mut self, message: String) {
        let had_undo = self.undo.take().is_some();
        self.known = None;
        self.battery_read = None;
        let link = match self.finder.as_mut().map(Finder::connection) {
            Some(Connection::Cable) | None => Link::Failed,
            Some(Connection::ReceiverOnly) => Link::Receiver,
            Some(Connection::None) => Link::None,
        };
        self.ui(move |w| {
            w.set_link(link);
            w.set_battery_live(false);
            w.set_link_error(message.into());
            w.set_invalid_stage(-1);
            w.set_can_undo(false);
            if had_undo && w.get_status() == Status::Saved {
                w.set_status(Status::Idle);
            }
        });
    }

    fn edit(&mut self, edit: Edit, undoable: bool) {
        self.status(Status::Busy, "Saving to the mouse...".into());
        let result = self.try_edit(&edit);
        match result {
            Ok((before, after)) => {
                self.failed = None;
                let changed = before != after;
                if undoable && changed {
                    self.undo = Some(before);
                }
                self.show(after);
                let text = match (undoable, changed) {
                    (false, _) => "Change undone",
                    (true, true) => "Saved on the mouse",
                    (true, false) => "Already saved on the mouse",
                };
                self.status(Status::Saved, text.into());
            }
            Err(message) => {
                self.failed = Some(edit);
                self.undo = None;
                self.known = None;
                self.check(); // show what the mouse really uses now
                let text = if self.known.is_some() {
                    format!("The change was not saved. {message} The settings shown are the ones on the mouse.")
                } else {
                    "The connection was lost before the change could be checked. Reconnect the cable to see the current settings.".into()
                };
                self.status(Status::Error, text);
            }
        }
        self.ui(|w| {
            show_backup(&w);
            w.set_revision(w.get_revision() + 1); // refreshes the number fields
        });
    }

    fn try_edit(&mut self, edit: &Edit) -> Result<(Settings, Settings), String> {
        let before = self.read()?;
        let wanted = edit.apply_to(&before);
        let link = self.link.as_mut().ok_or("The mouse is not connected.")?;
        let after = mouse::apply(link, &wanted, backup::save_once)?;
        Ok((before, after))
    }
}
