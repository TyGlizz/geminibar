//! Keys that are pressed together, written the way Discord shows them: `Ctrl+Shift+F9`.
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// The number Windows has for the key.
    pub key: u16,
}

const F1: u16 = 0x70;
const NAMED: [(&str, u16); 10] =
    [("Insert", 0x2D), ("Home", 0x24), ("End", 0x23), ("PageUp", 0x21), ("PageDown", 0x22), ("Pause", 0x13), ("ScrollLock", 0x91), ("Up", 0x26), ("Down", 0x28), ("Space", 0x20)];

impl Chord {
    /// Nothing that would type something, or that Windows itself listens to.
    pub fn parse(s: &str) -> Option<Chord> {
        let mut c = Chord { ctrl: false, alt: false, shift: false, key: 0 };
        for part in s.split('+').map(str::trim) {
            let on = match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => &mut c.ctrl,
                "alt" => &mut c.alt,
                "shift" => &mut c.shift,
                _ if c.key != 0 => return None,
                k => {
                    c.key = key(k)?;
                    continue;
                }
            };
            if std::mem::replace(on, true) {
                return None;
            }
        }
        let f = (F1..F1 + 24).contains(&c.key);
        let taken = c.alt && !c.ctrl && (c.key == F1 + 3 || c.key == 0x20) || c.ctrl && !c.alt && !c.shift && (0x30..=0x5A).contains(&c.key);
        (c.key != 0 && (f || c.ctrl || c.alt) && !taken).then_some(c)
    }
}
fn key(k: &str) -> Option<u16> {
    if let [b] = k.as_bytes() {
        return b.is_ascii_alphanumeric().then(|| b.to_ascii_uppercase() as u16);
    }
    if let Some(n) = k.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
        return (1..=24).contains(&n).then_some(F1 + n - 1);
    }
    NAMED.iter().find(|n| n.0.eq_ignore_ascii_case(&k.replace(' ', ""))).map(|n| n.1)
}
impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (on, name) in [(self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
            f.write_str(if on { name } else { "" })?;
        }
        match self.key {
            k if (F1..F1 + 24).contains(&k) => write!(f, "F{}", k - F1 + 1),
            k => match NAMED.iter().find(|n| n.1 == k) {
                Some(n) => f.write_str(n.0),
                None => write!(f, "{}", k as u8 as char),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_written_is_what_is_pressed() {
        for (a, b) in [("ctrl+shift+f9", "Ctrl+Shift+F9"), (" Shift + Control + m ", "Ctrl+Shift+M"), ("F13", "F13"), ("alt+page up", "Alt+PageUp"), ("ctrl+alt+7", "Ctrl+Alt+7")] {
            let c = Chord::parse(a).unwrap();
            assert_eq!(c.to_string(), b);
            assert_eq!(Chord::parse(b), Some(c));
        }
        assert_eq!(Chord::parse("Ctrl+Shift+F9"), Some(Chord { ctrl: true, alt: false, shift: true, key: 0x78 }));
    }
    #[test]
    fn keys_that_would_do_something_else_are_refused() {
        for s in ["", "m", "Shift+M", "Ctrl", "Ctrl+", "Ctrl+M+N", "Ctrl+Ctrl+F9", "Win+F9", "F25", "F0", "Alt+F4", "Alt+Space", "Ctrl+C", "Ctrl+W", "Ctrl+Delete", "Ctrl+ł"] {
            assert_eq!(Chord::parse(s), None, "{s}");
        }
    }
}
