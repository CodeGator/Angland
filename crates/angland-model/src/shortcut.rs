//! Keyboard shortcuts for buttons, written as text (`Ctrl+S`, `F5`, `Ctrl+Shift+Delete`).
//!
//! The model knows nothing of egui, so a shortcut is parsed to the names egui uses for its keys;
//! the runtime and the generated code turn those into `egui::Key` values.

/// A keyboard shortcut: a key and the modifiers held with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    /// Ctrl, or Cmd on a Mac (egui's "command").
    pub command: bool,
    /// Alt.
    pub alt: bool,
    /// Shift.
    pub shift: bool,
    /// The name of the key as egui's `Key` enum has it (`S`, `Num5`, `F5`, `ArrowUp`).
    pub key: &'static str,
}

/// How each key may be written, and the name egui gives it.
const NAMED: [(&str, &str); 17] = [
    ("enter", "Enter"),
    ("return", "Enter"),
    ("escape", "Escape"),
    ("esc", "Escape"),
    ("space", "Space"),
    ("tab", "Tab"),
    ("backspace", "Backspace"),
    ("delete", "Delete"),
    ("del", "Delete"),
    ("insert", "Insert"),
    ("home", "Home"),
    ("end", "End"),
    ("pageup", "PageUp"),
    ("pagedown", "PageDown"),
    ("up", "ArrowUp"),
    ("down", "ArrowDown"),
    ("left", "ArrowLeft"),
];

const LETTERS: [&str; 26] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z",
];
const DIGITS: [&str; 10] = [
    "Num0", "Num1", "Num2", "Num3", "Num4", "Num5", "Num6", "Num7", "Num8", "Num9",
];
const FUNCTION: [&str; 12] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
];

fn key_named(word: &str) -> Option<&'static str> {
    let lower = word.to_ascii_lowercase();
    if lower == "right" {
        return Some("ArrowRight");
    }
    if let Some((_, key)) = NAMED.iter().find(|(name, _)| *name == lower) {
        return Some(key);
    }
    if let [c] = lower.as_bytes() {
        if c.is_ascii_lowercase() {
            return Some(LETTERS[usize::from(c - b'a')]);
        }
        if c.is_ascii_digit() {
            return Some(DIGITS[usize::from(c - b'0')]);
        }
    }
    let number = lower.strip_prefix('f')?.parse::<usize>().ok()?;
    FUNCTION.get(number.checked_sub(1)?).copied()
}

/// Reads a shortcut written as `Ctrl+Shift+S`: modifiers (`Ctrl` or `Cmd`, `Alt`, `Shift`) and a
/// key, joined by `+`, in any case. A letter or digit needs Ctrl or Alt, since the key alone would
/// also fire while a text box is being typed in.
///
/// # Errors
/// A sentence saying what is wrong with it.
pub fn parse_shortcut(text: &str) -> Result<Shortcut, String> {
    let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let word = parts.pop().unwrap_or("");
    if word.is_empty() {
        return Err("no key".to_owned());
    }
    let (mut command, mut alt, mut shift) = (false, false, false);
    for part in parts {
        let seen = match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "command" => &mut command,
            "alt" => &mut alt,
            "shift" => &mut shift,
            other => return Err(format!("\"{other}\" is not Ctrl, Alt or Shift")),
        };
        if std::mem::replace(seen, true) {
            return Err(format!("\"{part}\" is there twice"));
        }
    }
    let key = key_named(word).ok_or_else(|| format!("\"{word}\" is not a key I know"))?;
    let types = LETTERS.contains(&key) || DIGITS.contains(&key);
    if types && !command && !alt {
        return Err(
            "a letter or digit needs Ctrl or Alt too, or typing would trigger it".to_owned(),
        );
    }
    Ok(Shortcut {
        command,
        alt,
        shift,
        key,
    })
}

impl Shortcut {
    /// The shortcut as it is written to be read: `Ctrl+Shift+S`.
    #[must_use]
    pub fn label(&self) -> String {
        let key = self.key.strip_prefix("Num").unwrap_or(self.key);
        let key = key.strip_prefix("Arrow").unwrap_or(key);
        let mut out = String::new();
        for (on, name) in [
            (self.command, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if on {
                out.push_str(name);
            }
        }
        out.push_str(key);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_are_read_in_any_case_and_any_order_of_modifiers() {
        let want = Shortcut {
            command: true,
            alt: false,
            shift: true,
            key: "S",
        };
        for text in [
            "Ctrl+Shift+S",
            "shift + ctrl + s",
            "Cmd+Shift+s",
            " CONTROL+SHIFT+S ",
        ] {
            assert_eq!(parse_shortcut(text), Ok(want), "{text}");
        }
        assert_eq!(parse_shortcut("F5").unwrap().key, "F5");
        assert_eq!(parse_shortcut("Alt+1").unwrap().key, "Num1");
        assert_eq!(parse_shortcut("Esc").unwrap().key, "Escape");
        assert_eq!(parse_shortcut("Ctrl+Right").unwrap().key, "ArrowRight");
        assert_eq!(
            parse_shortcut("Ctrl+Shift+PageDown").unwrap().key,
            "PageDown"
        );
    }

    #[test]
    fn what_is_wrong_is_said_in_a_sentence() {
        for (text, wanted) in [
            ("", "no key"),
            ("Ctrl+", "no key"),
            ("Ctrl+Hyper+S", "not Ctrl, Alt or Shift"),
            ("Ctrl+Ctrl+S", "twice"),
            ("Ctrl+F13", "not a key"),
            ("Ctrl+Banana", "not a key"),
            ("S", "needs Ctrl or Alt"),
            ("Shift+7", "needs Ctrl or Alt"),
        ] {
            let err = parse_shortcut(text).unwrap_err();
            assert!(err.contains(wanted), "{text}: {err}");
        }
        // Keys that don't type can stand alone.
        assert!(parse_shortcut("Delete").is_ok() && parse_shortcut("Shift+F2").is_ok());
    }

    #[test]
    fn a_label_reads_back_to_the_same_shortcut() {
        for text in ["Ctrl+S", "Ctrl+Alt+Shift+Delete", "F12", "Alt+4", "Ctrl+Up"] {
            let s = parse_shortcut(text).unwrap();
            assert_eq!(parse_shortcut(&s.label()), Ok(s), "{text} -> {}", s.label());
        }
        assert_eq!(
            parse_shortcut("shift+ctrl+4").unwrap().label(),
            "Ctrl+Shift+4"
        );
    }
}
