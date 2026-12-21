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
}

/// A button and the Windows virtual-key codes it presses, modifiers first. Without keys the
/// button does nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub button: Button,
    pub keys: Vec<u16>,
}

/// The saved choices. `buttons.txt` has one `button=keys` line for each remapped button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub enabled: bool,
    pub rules: Vec<Rule>,
}

impl Default for Config {
    fn default() -> Self {
        Config { enabled: true, rules: Vec::new() }
    }
}

impl Config {
    /// Lines that make no sense, for example from a later version, are skipped.
    pub fn from_text(text: &str) -> Self {
        let mut config = Config::default();
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("enabled=") {
                config.enabled = value.trim() != "0";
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

    /// The rules to apply now.
    pub fn active(&self) -> &[Rule] {
        if self.enabled { &self.rules } else { &[] }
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
    rules: Vec<Rule>,
    /// Buttons whose press was replaced, so their release must be too.
    held: Vec<Rule>,
}

impl Remapper {
    pub fn new(rules: Vec<Rule>) -> Self {
        Self { rules, held: Vec::new() }
    }

    /// `ours` says whether the event came from the M68 Pro. A release follows what its
    /// press did, whatever `ours` says, so no key can stay down.
    pub fn handle(&mut self, button: Button, down: bool, ours: bool) -> Action {
        if !down {
            return match self.held.iter().position(|r| r.button == button) {
                Some(i) => Action::Release(reversed(self.held.remove(i).keys)),
                None => Action::Pass,
            };
        }
        if !ours || self.held.iter().any(|r| r.button == button) {
            return Action::Pass;
        }
        match self.rules.iter().find(|r| r.button == button) {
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
    let button = BUTTONS
        .into_iter()
        .find(|b| b.name() == name)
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

    fn remapper(rule: &str) -> Remapper {
        Remapper::new(vec![parse_rule(rule).unwrap()])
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
        assert!(config.active().is_empty());
        assert_eq!(config.keys(Button::Middle), None);
        assert_eq!(config.keys(Button::Forward), Some(&[][..]));
    }

    #[test]
    fn skips_lines_it_does_not_know() {
        let config = Config::from_text("back=launch:calc\nwheel=x\n\nforward=f5\r\nforward=f6\n");
        assert_eq!(config.active(), [Rule { button: Button::Forward, keys: vec![0x75] }]);
        assert_eq!(Config::from_text(""), Config::default());
    }

    #[test]
    fn taps_shortcuts_and_holds_single_keys() {
        let mut r = remapper("back=ctrl+c");
        assert_eq!(r.handle(Button::Back, true, true), Action::Tap(vec![0xA2, 0x43]));
        assert!(r.held[0].keys.is_empty());
        assert_eq!(r.handle(Button::Back, false, true), Action::Release(vec![]));
        assert_eq!(r.handle(Button::Back, false, true), Action::Pass);

        let mut r = remapper("forward=f13");
        assert_eq!(r.handle(Button::Forward, true, true), Action::Press(vec![0x7C]));
        assert_eq!(r.handle(Button::Forward, false, true), Action::Release(vec![0x7C]));
    }

    #[test]
    fn leaves_other_mice_and_buttons_alone() {
        let mut r = remapper("back=ctrl+c");
        assert_eq!(r.handle(Button::Back, true, false), Action::Pass);
        assert_eq!(r.handle(Button::Back, false, false), Action::Pass);
        assert_eq!(r.handle(Button::Forward, true, true), Action::Pass);
    }

    #[test]
    fn never_leaves_a_key_down() {
        let mut r = remapper("back=shift");
        r.handle(Button::Back, true, true);
        assert_eq!(r.handle(Button::Back, false, false), Action::Release(vec![0xA0]));
        r.handle(Button::Back, true, true);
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
