//! Names of Rust things a document can point at: the fields its widgets keep their values in, and
//! the type that has them.

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "try", "typeof", "unsized", "virtual", "yield",
];

fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
        && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
        && s != "_"
}

/// Whether `s` is a path of fields such as `volume` or `account.name`: names joined by dots, none of
/// them a Rust keyword.
#[must_use]
pub fn is_binding_path(s: &str) -> bool {
    !s.is_empty() && s.split('.').all(|p| is_name(p) && !KEYWORDS.contains(&p))
}

/// Whether `s` is a path to a function such as `crate::widgets::chart`: the same shape as a path
/// to a type.
#[must_use]
pub fn is_function_path(s: &str) -> bool {
    is_type_path(s)
}

/// Whether `s` is the name of one enum variant, such as `Light`.
#[must_use]
pub fn is_variant_name(s: &str) -> bool {
    is_name(s) && !KEYWORDS.contains(&s)
}

/// Whether `s` is a path to a type such as `crate::Settings` or `app::Settings`: names joined by
/// `::`, where `crate`, `self` and `super` may lead.
#[must_use]
pub fn is_type_path(s: &str) -> bool {
    let parts: Vec<&str> = s.split("::").collect();
    let last = parts.len() - 1;
    parts.iter().enumerate().all(|(i, p)| {
        is_name(p)
            && (!KEYWORDS.contains(p) || (i < last && matches!(*p, "crate" | "self" | "super")))
    }) && !matches!(parts[last], "crate" | "self" | "super")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binding_paths_are_fields_joined_by_dots() {
        for ok in ["volume", "account.name", "_x", "a1.b_2"] {
            assert!(is_binding_path(ok), "{ok}");
        }
        for bad in [
            "",
            ".",
            "a.",
            ".a",
            "a..b",
            "1a",
            "user name",
            "type",
            "a.fn",
            "_",
            "é",
        ] {
            assert!(!is_binding_path(bad), "{bad}");
        }
    }

    #[test]
    fn variant_names_are_single_names() {
        assert!(is_variant_name("Light") && is_variant_name("_x"));
        for bad in ["", "a.b", "a::b", "Self", "fn", "a b", "1x"] {
            assert!(!is_variant_name(bad), "{bad}");
        }
    }

    #[test]
    fn type_paths_are_names_joined_by_colons() {
        for ok in [
            "Settings",
            "crate::Settings",
            "super::app::Settings",
            "self::A",
        ] {
            assert!(is_type_path(ok), "{ok}");
        }
        for bad in [
            "",
            "::",
            "crate",
            "a::",
            "a:b",
            "crate::self",
            "fn::A",
            "a b",
            "Vec<u8>",
        ] {
            assert!(!is_type_path(bad), "{bad}");
        }
    }
}
