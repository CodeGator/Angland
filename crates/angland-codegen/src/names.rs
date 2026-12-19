//! Turning what the user typed into names Rust accepts.

use std::collections::HashSet;

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
    "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "try", "typeof", "unsized", "virtual", "yield",
];

/// The words in `text`: runs of letters and digits, any others being the gaps.
fn words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            word.push(c);
        } else if !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

fn avoid_keyword(mut name: String) -> String {
    if KEYWORDS.contains(&name.as_str()) {
        name.push('_');
    }
    name
}

/// A field or function name: `snake_case`, never empty, never starting with a digit or being a
/// keyword. A name that is only `_` is not allowed in Rust either.
pub(crate) fn snake(text: &str, fallback: &str) -> String {
    let parts: Vec<String> = words(text).iter().map(|w| w.to_ascii_lowercase()).collect();
    let mut name = parts.join("_");
    if name.is_empty() {
        fallback.clone_into(&mut name);
    }
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert_str(0, "n_");
    }
    avoid_keyword(name)
}

/// An enum variant: `UpperCamelCase`.
pub(crate) fn camel(text: &str) -> Option<String> {
    let mut name = String::new();
    for word in words(text) {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            name.push(first.to_ascii_uppercase());
            name.extend(chars);
        }
    }
    if name.is_empty() {
        return None;
    }
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert(0, 'A');
    }
    Some(avoid_keyword(name))
}

/// Remembers the names given out, and gives each only once: a repeat gets `_2`, `_3` and so on.
#[derive(Default)]
pub(crate) struct Unique {
    taken: HashSet<String>,
}

impl Unique {
    /// Keeps `name` for itself, or the first of its numbered forms that is free.
    pub(crate) fn take(&mut self, name: &str) -> String {
        let mut candidate = name.to_owned();
        let mut n = 2;
        while !self.taken.insert(candidate.clone()) {
            candidate = format!("{name}_{n}");
            n += 1;
        }
        candidate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_snake_case_that_rust_accepts() {
        assert_eq!(snake("User Name", "x"), "user_name");
        assert_eq!(snake("Button 1", "x"), "button_1");
        assert_eq!(snake("  --  ", "value"), "value");
        assert_eq!(snake("2nd try", "x"), "n_2nd_try");
        assert_eq!(snake("type", "x"), "type_");
        assert_eq!(snake("Größe", "x"), "gr_e");
        assert_eq!(snake("self", "x"), "self_");
    }

    #[test]
    fn actions_become_variants() {
        assert_eq!(camel("create"), Some("Create".into()));
        assert_eq!(camel("sign_in"), Some("SignIn".into()));
        assert_eq!(camel("sign in!"), Some("SignIn".into()));
        assert_eq!(camel("3d"), Some("A3d".into()));
        assert_eq!(camel("self"), Some("Self_".into()));
        assert_eq!(camel("!!!"), None);
    }

    #[test]
    fn repeats_are_numbered() {
        let mut u = Unique::default();
        assert_eq!(u.take("a"), "a");
        assert_eq!(u.take("a"), "a_2");
        assert_eq!(u.take("a"), "a_3");
    }
}
