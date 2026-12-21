//! What a remapped mouse button does. Only the rules: the Windows side is separate.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Middle,
    Back,
    Forward,
}

/// A button and the Windows virtual-key codes it presses, modifiers first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub button: Button,
    pub keys: Vec<u16>,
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

/// Reads a rule such as `back=ctrl+c`.
pub fn parse_rule(text: &str) -> Result<Rule, String> {
    let (button, keys) = text.split_once('=').ok_or(format!("'{text}' is not like back=ctrl+c"))?;
    let button = match button.trim().to_lowercase().as_str() {
        "middle" => Button::Middle,
        "back" => Button::Back,
        "forward" => Button::Forward,
        other => return Err(format!("unknown button '{other}': use middle, back or forward")),
    };
    let mut codes = Vec::new();
    for name in keys.split('+') {
        let name = name.trim().to_lowercase();
        let code = key_code(&name).ok_or(format!("unknown key '{name}'"))?;
        if codes.contains(&code) {
            return Err(format!("key '{name}' is there twice"));
        }
        codes.push(code);
    }
    Ok(Rule { button, keys: codes })
}

fn key_code(name: &str) -> Option<u16> {
    if let [c @ (b'a'..=b'z' | b'0'..=b'9')] = name.as_bytes() {
        return Some(c.to_ascii_uppercase() as u16);
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
        return (1..=24).contains(&n).then_some(0x6F + n);
    }
    Some(match name {
        "ctrl" => 0xA2,
        "shift" => 0xA0,
        "alt" => 0xA4,
        "win" => 0x5B,
        "backspace" => 0x08,
        "tab" => 0x09,
        "enter" => 0x0D,
        "esc" => 0x1B,
        "space" => 0x20,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "end" => 0x23,
        "home" => 0x24,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "insert" => 0x2D,
        "delete" => 0x2E,
        "mute" => 0xAD,
        "volumedown" => 0xAE,
        "volumeup" => 0xAF,
        "next" => 0xB0,
        "previous" => 0xB1,
        "play" => 0xB3,
        _ => return None,
    })
}

/// Keys that Windows expects to be sent with the "extended" flag.
pub fn is_extended(key: u16) -> bool {
    matches!(key, 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0xAD..=0xB3)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remapper() -> Remapper {
        Remapper::new(vec![parse_rule("back=ctrl+c").unwrap()])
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
    fn taps_shortcuts_and_holds_single_keys() {
        let mut r = remapper();
        assert_eq!(r.handle(Button::Back, true, true), Action::Tap(vec![0xA2, 0x43]));
        assert!(r.held[0].keys.is_empty());
        assert_eq!(r.handle(Button::Back, false, true), Action::Release(vec![]));
        assert_eq!(r.handle(Button::Back, false, true), Action::Pass);

        let mut r = Remapper::new(vec![parse_rule("forward=f13").unwrap()]);
        assert_eq!(r.handle(Button::Forward, true, true), Action::Press(vec![0x7C]));
        assert_eq!(r.handle(Button::Forward, false, true), Action::Release(vec![0x7C]));
    }

    #[test]
    fn leaves_other_mice_and_buttons_alone() {
        let mut r = remapper();
        assert_eq!(r.handle(Button::Back, true, false), Action::Pass);
        assert_eq!(r.handle(Button::Back, false, false), Action::Pass);
        assert_eq!(r.handle(Button::Forward, true, true), Action::Pass);
    }

    #[test]
    fn never_leaves_a_key_down() {
        let mut r = Remapper::new(vec![parse_rule("back=shift").unwrap()]);
        r.handle(Button::Back, true, true);
        assert_eq!(r.handle(Button::Back, false, false), Action::Release(vec![0xA0]));
        r.handle(Button::Back, true, true);
        assert_eq!(r.release_all(), vec![0xA0]);
        assert!(r.release_all().is_empty());
    }
}
