//! Colours for Rust code in the Code view.
//!
//! A small scanner and not a parser: it only has to colour what the generator writes, and it must
//! never fail on any text. It needs no dependency, so it works in the browser too.

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId};

/// What a stretch of code is, for choosing its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Plain,
    Comment,
    Str,
    Number,
    Keyword,
    Type,
    Function,
    Macro,
    Lifetime,
}

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while",
];

fn is_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_part(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn push_piece<'a>(out: &mut Vec<(Kind, &'a str)>, kind: Kind, s: &'a str) {
    if !s.is_empty() {
        out.push((kind, s));
    }
}

/// Splits `code` into stretches with a kind each. Together they are exactly `code`.
pub(crate) fn tokens(code: &str) -> Vec<(Kind, &str)> {
    let mut out: Vec<(Kind, &str)> = Vec::new();
    let mut push = |kind: Kind, s| push_piece(&mut out, kind, s);
    let mut i = 0;
    while i < code.len() {
        let rest = &code[i..];
        let Some(c) = rest.chars().next() else {
            break;
        };
        let end = if rest.starts_with("//") {
            let n = rest.find('\n').unwrap_or(rest.len());
            push(Kind::Comment, &rest[..n]);
            n
        } else if rest.starts_with("/*") {
            let n = rest.find("*/").map_or(rest.len(), |p| p + 2);
            push(Kind::Comment, &rest[..n]);
            n
        } else if c == '"' {
            let mut n = 1;
            let mut chars = rest[1..].chars();
            while let Some(ch) = chars.next() {
                n += ch.len_utf8();
                match ch {
                    '\\' => {
                        if let Some(next) = chars.next() {
                            n += next.len_utf8();
                        }
                    }
                    '"' => break,
                    _ => {}
                }
            }
            push(Kind::Str, &rest[..n]);
            n
        } else if c == '\'' {
            // A character ('x', '\n') or a lifetime ('a).
            let mut it = rest[1..].char_indices();
            match it.next() {
                Some((_, '\\')) => {
                    let n = rest[1..].find('\'').map_or(rest.len(), |p| p + 2);
                    push(Kind::Str, &rest[..n]);
                    n
                }
                Some((_, first)) if rest[1 + first.len_utf8()..].starts_with('\'') => {
                    let n = 2 + first.len_utf8();
                    push(Kind::Str, &rest[..n]);
                    n
                }
                Some((_, first)) if is_start(first) => {
                    let n = 1 + rest[1..]
                        .find(|ch: char| !is_part(ch))
                        .unwrap_or(rest.len() - 1);
                    push(Kind::Lifetime, &rest[..n]);
                    n
                }
                _ => {
                    push(Kind::Plain, "'");
                    1
                }
            }
        } else if c.is_ascii_digit() {
            let n = rest
                .find(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '.'))
                .unwrap_or(rest.len());
            // `1..2` and `x.0.len()` are not one number: stop a dot that isn't followed by a digit.
            let mut n = n;
            if let Some(dot) = rest[..n].find('.')
                && !rest[dot + 1..n].starts_with(|ch: char| ch.is_ascii_digit())
            {
                n = dot;
            }
            push(Kind::Number, &rest[..n]);
            n
        } else if is_start(c) {
            let n = rest.find(|ch: char| !is_part(ch)).unwrap_or(rest.len());
            let word = &rest[..n];
            let after = &rest[n..];
            let kind = if KEYWORDS.contains(&word) {
                Kind::Keyword
            } else if after.starts_with('!') && !after.starts_with("!=") {
                Kind::Macro
            } else if word.starts_with(char::is_uppercase) {
                Kind::Type
            } else if after.starts_with('(') {
                Kind::Function
            } else {
                Kind::Plain
            };
            push(kind, word);
            n
        } else {
            let n = rest
                .find(|ch: char| {
                    ch == '/' || ch == '"' || ch == '\'' || is_start(ch) || ch.is_ascii_digit()
                })
                .filter(|&p| p > 0)
                .unwrap_or(c.len_utf8());
            push(Kind::Plain, &rest[..n]);
            n
        };
        debug_assert!(end > 0);
        i += end.max(1);
    }
    out
}

fn color(kind: Kind, dark: bool) -> Color32 {
    let (d, l) = match kind {
        Kind::Plain => ((212, 212, 212), (40, 40, 40)),
        Kind::Comment => ((106, 153, 85), (90, 130, 70)),
        Kind::Str => ((206, 145, 120), (163, 21, 21)),
        Kind::Number => ((181, 206, 168), (9, 134, 88)),
        Kind::Keyword => ((86, 156, 214), (0, 0, 190)),
        Kind::Type => ((78, 201, 176), (38, 127, 153)),
        Kind::Function => ((220, 220, 170), (121, 94, 38)),
        Kind::Macro => ((197, 134, 192), (175, 0, 219)),
        Kind::Lifetime => ((86, 156, 214), (0, 0, 190)),
    };
    let (r, g, b) = if dark { d } else { l };
    Color32::from_rgb(r, g, b)
}

/// `code` laid out in colour, wrapping at `wrap_width`.
pub(crate) fn layout(code: &str, font: FontId, dark: bool, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    for (kind, text) in tokens(code) {
        job.append(
            text,
            0.0,
            TextFormat {
                font_id: font.clone(),
                color: color(kind, dark),
                ..Default::default()
            },
        );
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(code: &str) -> Vec<(Kind, &str)> {
        tokens(code)
            .into_iter()
            .filter(|(k, s)| *k != Kind::Plain || !s.trim().is_empty() && s.trim() != *s)
            .collect()
    }

    fn has(code: &str, kind: Kind, text: &str) -> bool {
        tokens(code).contains(&(kind, text))
    }

    #[test]
    fn the_pieces_are_exactly_the_text() {
        for code in [
            "",
            "fn main() { let x = 1.5; } // done",
            "/* open",
            "\"open string",
            "'a 'b' '\\n' ' é ü 日本 \u{1F600}",
            "x.0.len() 1..2 0xFF_u8 1e3",
            "a != b !c println!(\"{}\", 1)",
        ] {
            let joined: String = tokens(code).into_iter().map(|(_, s)| s).collect();
            assert_eq!(joined, code);
        }
    }

    #[test]
    fn it_tells_the_kinds_apart() {
        assert!(has("let x", Kind::Keyword, "let"));
        assert!(has("Vec2::new(1.0)", Kind::Type, "Vec2"));
        assert!(has("Vec2::new(1.0)", Kind::Function, "new"));
        assert!(has("Vec2::new(1.0)", Kind::Number, "1.0"));
        assert!(has("format!(\"a\")", Kind::Macro, "format"));
        assert!(has("\"a \\\" b\" x", Kind::Str, "\"a \\\" b\""));
        assert!(has("// note\nfn", Kind::Comment, "// note"));
        assert!(has("/// doc\nfn", Kind::Comment, "/// doc"));
        assert!(has("&'a str", Kind::Lifetime, "'a"));
        assert!(has("'x'", Kind::Str, "'x'"));
        assert!(has("a != b", Kind::Plain, "a"));
        assert!(has("1..2", Kind::Number, "1"));
        assert!(!kinds("x").iter().any(|(k, _)| *k == Kind::Keyword));
    }

    #[test]
    fn what_the_generator_writes_is_coloured_without_trouble() {
        let doc = angland_model::Document::new();
        let code = angland_codegen::generate(&doc, angland_runtime::bundled_fonts()).code;
        let joined: String = tokens(&code).into_iter().map(|(_, s)| s).collect();
        assert_eq!(joined, code);
        assert!(has(&code, Kind::Keyword, "fn"));
        assert!(has(&code, Kind::Comment, "// Generated by Angland."));
    }
}
