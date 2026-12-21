//! What remapped mouse buttons do, and how that is saved. Only the rules: `hook.rs` has the
//! Windows side.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Middle,
    Back,
    Forward,
}

/// In the order the window shows them.
pub const BUTTONS: [Button; 3] = [Button::Middle, Button::Back, Button::Forward];

impl Button {
    fn name(self) -> &'static str {
        match self {
            Button::Middle => "middle",
            Button::Back => "back",
            Button::Forward => "forward",
        }
    }

    fn from_name(name: &str) -> Option<Button> {
        BUTTONS.into_iter().find(|b| b.name() == name)
    }
}

/// A button and the Windows virtual-key codes it presses, modifiers first. Without keys the
/// button does nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub button: Button,
    pub keys: Vec<u16>,
}

/// Choices for one app, used while it is in front.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    /// File name in lower case, such as `chrome.exe`.
    pub exe: String,
    /// For people, such as `Google Chrome`.
    pub name: String,
    pub enabled: bool,
    /// Buttons that differ from the choices for all apps. `None` is the button's normal job.
    pub buttons: Vec<(Button, Option<Vec<u16>>)>,
}

impl App {
    /// `None` means that this app has no choice of its own for the button.
    pub fn choice(&self, button: Button) -> Option<&Option<Vec<u16>>> {
        self.buttons.iter().find(|b| b.0 == button).map(|b| &b.1)
    }

    pub fn set(&mut self, button: Button, choice: Option<Option<Vec<u16>>>) {
        self.buttons.retain(|b| b.0 != button);
        self.buttons.extend(choice.map(|c| (button, c)));
    }
}

/// The saved choices. `buttons.txt` has a `button=keys` line for each remapped button. Lines
/// for one app have four parts with tabs between them, because file names can contain anything
/// else, and because version 0.4.0 skips such lines: `app`, the file name, what, and the value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub enabled: bool,
    /// For all apps without a choice of their own.
    pub rules: Vec<Rule>,
    pub apps: Vec<App>,
}

impl Default for Config {
    fn default() -> Self {
        Config { enabled: true, rules: Vec::new(), apps: Vec::new() }
    }
}

const NORMAL: &str = "normal";

impl Config {
    /// Lines that make no sense, for example from a later version, are skipped.
    pub fn from_text(text: &str) -> Self {
        let mut config = Config::default();
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("enabled=") {
                config.enabled = value.trim() != "0";
            } else if let ["app", exe, what, value] = line.split('\t').collect::<Vec<_>>()[..] {
                let app = config.add_app(exe, exe);
                match what {
                    "name" => app.name = value.into(),
                    "remap" => app.enabled = value != "0",
                    _ if value == NORMAL => {
                        if let Some(button) = Button::from_name(what) {
                            app.set(button, Some(None));
                        }
                    }
                    _ => {
                        if let (Some(button), Ok(keys)) = (Button::from_name(what), parse_keys(value)) {
                            app.set(button, Some(Some(keys)));
                        }
                    }
                }
            } else if let Ok(rule) = parse_rule(line) {
                config.set(rule.button, Some(rule.keys));
            }
        }
        config
    }

    pub fn to_text(&self) -> String {
        let mut text = format!("enabled={}\n", self.enabled as u8);
        for rule in &self.rules {
            text += &format!("{}={}\n", rule.button.name(), keys_text(&rule.keys));
        }
        for app in &self.apps {
            let mut line = |what: &str, value: &str| text += &format!("app\t{}\t{what}\t{value}\n", app.exe);
            line("name", &app.name);
            line("remap", if app.enabled { "1" } else { "0" });
            for (button, keys) in &app.buttons {
                line(button.name(), &keys.as_ref().map_or(NORMAL.into(), |k| keys_text(k)));
            }
        }
        text
    }

    /// `None` gives the button its normal job back.
    pub fn set(&mut self, button: Button, keys: Option<Vec<u16>>) {
        self.rules.retain(|r| r.button != button);
        if let Some(keys) = keys {
            self.rules.push(Rule { button, keys });
        }
    }

    pub fn keys(&self, button: Button) -> Option<&[u16]> {
        self.rules.iter().find(|r| r.button == button).map(|r| r.keys.as_slice())
    }

    pub fn app(&self, exe: &str) -> Option<&App> {
        self.apps.iter().find(|a| a.exe == exe)
    }

    pub fn app_mut(&mut self, exe: &str) -> Option<&mut App> {
        self.apps.iter_mut().find(|a| a.exe == exe)
    }

    /// Adds an app, or returns the one that is there already.
    pub fn add_app(&mut self, exe: &str, name: &str) -> &mut App {
        let clean = |text: &str| text.replace(['\t', '\r', '\n'], " ");
        let exe = clean(exe).to_lowercase();
        let i = self.apps.iter().position(|a| a.exe == exe).unwrap_or_else(|| {
            self.apps.push(App { exe, name: clean(name), enabled: true, buttons: Vec::new() });
            self.apps.len() - 1
        });
        &mut self.apps[i]
    }

    /// The rules while this app is in front. `None` is an app that could not be identified.
    pub fn rules_for(&self, exe: Option<&str>) -> Vec<Rule> {
        let app = exe.and_then(|e| self.app(e));
        if !self.enabled || app.is_some_and(|a| !a.enabled) {
            return Vec::new();
        }
        let keys = |button| match app.and_then(|a| a.choice(button)) {
            Some(choice) => choice.clone(),
            None => self.keys(button).map(Into::into),
        };
        BUTTONS.into_iter().filter_map(|button| Some(Rule { button, keys: keys(button)? })).collect()
    }

    /// Whether any button is remapped anywhere, also while `enabled` is off.
    pub fn has_rules(&self) -> bool {
        !self.rules.is_empty() || self.apps.iter().any(|a| a.enabled && a.buttons.iter().any(|b| b.1.is_some()))
    }
}

/// What to do with one button press or release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Let Windows handle it as usual.
    Pass,
    /// Hide it, and press and release these keys at once. Used for shortcuts such as Ctrl+C,
    /// so that Ctrl cannot stay down if the program is stopped before the button is released.
    Tap(Vec<u16>),
    /// Hide it, and hold this single key until the button is released.
    Press(Vec<u16>),
    /// Hide it, and release these keys, already in release order.
    Release(Vec<u16>),
}

#[derive(Default)]
pub struct Remapper {
    /// Buttons whose press was replaced, so their release must be too.
    held: Vec<Rule>,
}

impl Remapper {
    /// `rules` are the ones for this mouse and the app in front. A release follows what its
    /// press did, whatever the rules are by then, so no key can stay down.
    pub fn handle(&mut self, button: Button, down: bool, rules: &[Rule]) -> Action {
        if !down {
            return match self.held.iter().position(|r| r.button == button) {
                Some(i) => Action::Release(reversed(self.held.remove(i).keys)),
                None => Action::Pass,
            };
        }
        if self.held.iter().any(|r| r.button == button) {
            return Action::Pass;
        }
        match rules.iter().find(|r| r.button == button) {
            Some(rule) => {
                let keys = rule.keys.clone();
                let tap = keys.len() > 1;
                // After a tap there is nothing left to release, only the button to hide.
                self.held.push(Rule { button, keys: if tap { Vec::new() } else { keys.clone() } });
                if tap { Action::Tap(keys) } else { Action::Press(keys) }
            }
            None => Action::Pass,
        }
    }

    /// Keys still down, in release order. For stopping while a button is held.
    pub fn release_all(&mut self) -> Vec<u16> {
        reversed(self.held.drain(..).flat_map(|r| r.keys).collect())
    }
}

fn reversed(mut keys: Vec<u16>) -> Vec<u16> {
    keys.reverse();
    keys
}

/// Reads a rule such as `back=ctrl+c`, or `back=none` for a button that does nothing.
pub fn parse_rule(text: &str) -> Result<Rule, String> {
    let (button, keys) = text.split_once('=').ok_or(format!("'{text}' is not like back=ctrl+c"))?;
    let name = button.trim().to_lowercase();
    let button = Button::from_name(&name)
        .ok_or(format!("unknown button '{name}': use middle, back or forward"))?;
    Ok(Rule { button, keys: parse_keys(keys)? })
}

/// Reads keys such as `ctrl+c`. `none` means no keys.
pub fn parse_keys(text: &str) -> Result<Vec<u16>, String> {
    let mut codes = Vec::new();
    if text.trim().eq_ignore_ascii_case("none") {
        return Ok(codes);
    }
    for name in text.split('+') {
        let name = name.trim().to_lowercase();
        let code = known_keys().find(|k| k.1 == name).ok_or(format!("unknown key '{name}'"))?.0;
        if codes.contains(&code) {
            return Err(format!("key '{name}' is there twice"));
        }
        codes.push(code);
    }
    Ok(codes)
}

/// The opposite of `parse_keys`.
pub fn keys_text(keys: &[u16]) -> String {
    if keys.is_empty() {
        return "none".into();
    }
    names(keys, |k| k.1).join("+")
}

/// For people: `Ctrl + C`.
pub fn keys_label(keys: &[u16]) -> String {
    if keys.is_empty() {
        return "Nothing".into();
    }
    names(keys, |k| k.2).join(" + ")
}

fn names(keys: &[u16], pick: fn((u16, String, String)) -> String) -> Vec<String> {
    keys.iter().filter_map(|&code| known_keys().find(|k| k.0 == code)).map(pick).collect()
}

const MODIFIERS: [u16; 4] = [0xA2, 0xA0, 0xA4, 0x5B];

/// Code, name in the file and name for people.
const NAMED: [(u16, &str, &str); 48] = [
    (0xA2, "ctrl", "Ctrl"),
    (0xA0, "shift", "Shift"),
    (0xA4, "alt", "Alt"),
    (0x5B, "win", "Win"),
    (0x08, "backspace", "Backspace"),
    (0x09, "tab", "Tab"),
    (0x0D, "enter", "Enter"),
    (0x1B, "esc", "Esc"),
    (0x20, "space", "Space"),
    (0x21, "pageup", "Page Up"),
    (0x22, "pagedown", "Page Down"),
    (0x23, "end", "End"),
    (0x24, "home", "Home"),
    (0x25, "left", "Left"),
    (0x26, "up", "Up"),
    (0x27, "right", "Right"),
    (0x28, "down", "Down"),
    (0x2D, "insert", "Insert"),
    (0x2E, "delete", "Delete"),
    (0x60, "num0", "Num 0"),
    (0x61, "num1", "Num 1"),
    (0x62, "num2", "Num 2"),
    (0x63, "num3", "Num 3"),
    (0x64, "num4", "Num 4"),
    (0x65, "num5", "Num 5"),
    (0x66, "num6", "Num 6"),
    (0x67, "num7", "Num 7"),
    (0x68, "num8", "Num 8"),
    (0x69, "num9", "Num 9"),
    (0x6A, "multiply", "Num *"),
    (0x6B, "add", "Num +"),
    (0x6D, "subtract", "Num -"),
    (0x6E, "decimal", "Num ."),
    (0x6F, "divide", "Num /"),
    (0xAD, "mute", "Mute"),
    (0xAE, "volumedown", "Volume down"),
    (0xAF, "volumeup", "Volume up"),
    (0xB0, "next", "Next track"),
    (0xB1, "previous", "Previous track"),
    (0xB3, "play", "Play / pause"),
    // Named after the US keyboard; Windows gives them other symbols on some layouts.
    (0xBA, "semicolon", ";"),
    (0xBB, "equals", "="),
    (0xBC, "comma", ","),
    (0xBD, "minus", "-"),
    (0xBE, "period", "."),
    (0xBF, "slash", "/"),
    (0xC0, "backquote", "`"),
    (0xDE, "quote", "'"),
];

fn known_keys() -> impl Iterator<Item = (u16, String, String)> {
    let plain = (b'0'..=b'9').chain(b'A'..=b'Z').map(|c| {
        let c = c as char;
        (c as u16, c.to_lowercase().to_string(), c.to_string())
    });
    let function = (1..=24).map(|n| (0x6F + n, format!("f{n}"), format!("F{n}")));
    let brackets = [(0xDB, "leftbracket", "["), (0xDC, "backslash", "\\"), (0xDD, "rightbracket", "]")];
    let named = NAMED.into_iter().chain(brackets).map(|(k, n, l)| (k, n.to_string(), l.to_string()));
    named.chain(plain).chain(function)
}

/// Codes a shortcut can be recorded from.
pub fn key_codes() -> Vec<u16> {
    known_keys().map(|k| k.0).collect()
}

/// Keys that Windows expects to be sent with the "extended" flag.
pub fn is_extended(key: u16) -> bool {
    matches!(key, 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0x6F | 0xAD..=0xB3)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Recorded {
    Keys(Vec<u16>),
    Cancelled,
}

/// Turns the keys held down, looked at many times a second, into a shortcut.
#[derive(Default)]
pub struct Recorder {
    /// Set once every key has been up, so the key that started recording is not recorded.
    ready: bool,
    modifiers: Vec<u16>,
}

impl Recorder {
    /// `down` has the known keys that are down now. Finishes at the first normal key, or when
    /// a modifier is let go without one, which records the modifiers alone.
    pub fn step(&mut self, down: &[u16]) -> Option<Recorded> {
        if !self.ready {
            self.ready = down.is_empty();
            return None;
        }
        let modifiers: Vec<u16> = MODIFIERS.into_iter().filter(|m| down.contains(m)).collect();
        if let Some(&key) = down.iter().find(|k| !MODIFIERS.contains(k)) {
            if key == 0x1B && modifiers.is_empty() {
                return Some(Recorded::Cancelled);
            }
            return Some(Recorded::Keys(modifiers.into_iter().chain([key]).collect()));
        }
        if modifiers.len() < self.modifiers.len() {
            return Some(Recorded::Keys(std::mem::take(&mut self.modifiers)));
        }
        self.modifiers = modifiers;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(rule: &str) -> Vec<Rule> {
        vec![parse_rule(rule).unwrap()]
    }

    #[test]
    fn reads_rules() {
        let rule = parse_rule("Back = Ctrl+Shift+F12").unwrap();
        assert_eq!(rule, Rule { button: Button::Back, keys: vec![0xA2, 0xA0, 0x7B] });
        for bad in ["back", "left=a", "back=", "back=ctrl+", "back=f25", "back=f0", "back=a+a", "back=é"] {
            assert!(parse_rule(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn every_key_has_its_own_code_and_name() {
        let codes = key_codes();
        for (i, code) in codes.iter().enumerate() {
            assert!(!codes[..i].contains(code), "{code:#x} is there twice");
            assert_eq!(parse_keys(&keys_text(&[*code])), Ok(vec![*code]));
        }
        assert_eq!(keys_label(&[0xA2, 0x43]), "Ctrl + C");
        assert_eq!(keys_label(&[]), "Nothing");
    }

    #[test]
    fn saves_and_loads_choices() {
        let mut config = Config::default();
        config.set(Button::Back, Some(vec![0xA2, 0x43]));
        config.set(Button::Forward, Some(vec![]));
        config.set(Button::Middle, Some(vec![0x20]));
        config.set(Button::Middle, None);
        config.enabled = false;
        assert_eq!(config.to_text(), "enabled=0\nback=ctrl+c\nforward=none\n");
        assert_eq!(Config::from_text(&config.to_text()), config);
        assert!(config.rules_for(None).is_empty());
        assert_eq!(config.keys(Button::Middle), None);
        assert_eq!(config.keys(Button::Forward), Some(&[][..]));
    }

    #[test]
    fn skips_lines_it_does_not_know() {
        let config = Config::from_text("back=launch:calc\nwheel=x\n\nforward=f5\r\nforward=f6\n");
        assert_eq!(config.rules_for(None), [Rule { button: Button::Forward, keys: vec![0x75] }]);
        assert_eq!(Config::from_text(""), Config::default());
    }

    #[test]
    fn apps_can_differ_from_the_choices_for_all_apps() {
        let mut config = Config::default();
        config.set(Button::Back, Some(vec![0x43]));
        config.set(Button::Forward, Some(vec![0x56]));
        let app = config.add_app("Chrome.exe", "Google\tChrome");
        app.set(Button::Back, Some(None));
        app.set(Button::Middle, Some(Some(vec![])));
        config.add_app("game.exe", "A = Game").enabled = false;
        config.add_app("game.exe", "again");

        let config = Config::from_text(&config.to_text());
        assert_eq!(config.apps.len(), 2);
        assert_eq!(config.apps[0].name, "Google Chrome");
        assert_eq!(config.apps[1].name, "A = Game");
        let rule = |button, keys: &[u16]| Rule { button, keys: keys.into() };
        let normal = [rule(Button::Back, &[0x43]), rule(Button::Forward, &[0x56])];
        assert_eq!(config.rules_for(None), normal);
        assert_eq!(config.rules_for(Some("other.exe")), normal);
        assert_eq!(config.rules_for(Some("chrome.exe")), [rule(Button::Middle, &[]), rule(Button::Forward, &[0x56])]);
        assert!(config.rules_for(Some("game.exe")).is_empty());
    }

    #[test]
    fn knows_whether_anything_is_remapped() {
        let mut config = Config::default();
        config.add_app("a.exe", "A").set(Button::Back, Some(None));
        assert!(!config.has_rules());
        config.app_mut("a.exe").unwrap().set(Button::Back, Some(Some(vec![0x43])));
        assert!(config.has_rules());
        assert!(config.rules_for(None).is_empty());
        config.app_mut("a.exe").unwrap().enabled = false;
        assert!(!config.has_rules());
    }

    #[test]
    fn version_0_4_0_skips_the_lines_for_apps() {
        // It reads every line but `enabled=` as button=keys, so none of these may be that.
        let mut config = Config::default();
        config.add_app("back=a.exe", "back=b").set(Button::Back, Some(Some(vec![0x43])));
        assert!(config.to_text().lines().skip(1).all(|line| parse_rule(line).is_err()));
    }

    #[test]
    fn taps_shortcuts_and_holds_single_keys() {
        let (mut r, copy) = (Remapper::default(), rules("back=ctrl+c"));
        assert_eq!(r.handle(Button::Back, true, &copy), Action::Tap(vec![0xA2, 0x43]));
        assert!(r.held[0].keys.is_empty());
        assert_eq!(r.handle(Button::Back, false, &copy), Action::Release(vec![]));
        assert_eq!(r.handle(Button::Back, false, &copy), Action::Pass);

        let f13 = rules("forward=f13");
        assert_eq!(r.handle(Button::Forward, true, &f13), Action::Press(vec![0x7C]));
        assert_eq!(r.handle(Button::Forward, false, &f13), Action::Release(vec![0x7C]));
    }

    #[test]
    fn leaves_other_buttons_alone() {
        let (mut r, copy) = (Remapper::default(), rules("back=ctrl+c"));
        assert_eq!(r.handle(Button::Back, true, &[]), Action::Pass);
        assert_eq!(r.handle(Button::Back, false, &[]), Action::Pass);
        assert_eq!(r.handle(Button::Forward, true, &copy), Action::Pass);
    }

    #[test]
    fn never_leaves_a_key_down() {
        let (mut r, shift) = (Remapper::default(), rules("back=shift"));
        r.handle(Button::Back, true, &shift);
        // The app in front changed before the button was released.
        assert_eq!(r.handle(Button::Back, false, &[]), Action::Release(vec![0xA0]));
        r.handle(Button::Back, true, &shift);
        assert_eq!(r.release_all(), vec![0xA0]);
        assert!(r.release_all().is_empty());
    }

    #[test]
    fn records_a_shortcut() {
        let mut r = Recorder::default();
        // Space is still down from pressing the record button.
        for down in [&[0x20][..], &[], &[0xA0], &[0xA0, 0xA2]] {
            assert_eq!(r.step(down), None);
        }
        assert_eq!(r.step(&[0x43, 0xA0, 0xA2]), Some(Recorded::Keys(vec![0xA2, 0xA0, 0x43])));
    }

    #[test]
    fn records_a_modifier_alone_and_cancels_with_esc() {
        let mut r = Recorder::default();
        assert_eq!(r.step(&[]), None);
        assert_eq!(r.step(&[0xA0]), None);
        assert_eq!(r.step(&[]), Some(Recorded::Keys(vec![0xA0])));

        let mut r = Recorder::default();
        r.step(&[]);
        assert_eq!(r.step(&[0x1B]), Some(Recorded::Cancelled));
    }
}
