//! The texts of a design that generated code hands to the program's translate function.
//!
//! They are the keys the program's function is asked for, so this is the list a translator needs.
//! It is the same set the code generator translates: what each widget shows, tooltips, the pages of
//! a tab widget (named by their layouts), and the items of a combo box or radio group.

use std::collections::HashMap;

use angland_model::{Document, Node, Widget};

/// Each text the design shows, once, in the order it first appears. Components are written out
/// where they are used, as the generated code has them.
#[must_use]
pub fn texts(doc: &Document) -> Vec<String> {
    let expanded;
    let doc = if doc.components().is_empty() {
        doc
    } else {
        expanded = doc.expanded();
        &expanded
    };
    let mut found: Vec<String> = Vec::new();
    doc.walk(|n| collect(n, &mut found));
    found
}

fn collect(n: &Node, found: &mut Vec<String>) {
    let mut add = |t: &str| {
        if !t.is_empty() && !found.iter().any(|f| f == t) {
            found.push(t.to_owned());
        }
    };
    let mut widget: Widget = n.widget.clone();
    widget.for_each_text_mut(&mut |t| add(t));
    add(&n.tooltip);
    add(&n.accessible_name);
    if matches!(n.widget, Widget::Tabs { .. }) {
        for page in &n.children {
            add(&page.name);
        }
    }
}

/// `texts` as a JSON object that maps each text to itself, which a translator replaces with the
/// translation, one to a line.
#[must_use]
pub fn texts_json(doc: &Document) -> String {
    let texts = texts(doc);
    if texts.is_empty() {
        return "{}\n".to_owned();
    }
    let lines: Vec<String> = texts
        .iter()
        .map(|t| format!("  {}: {}", json_string(t), json_string(t)))
        .collect();
    format!("{{\n{}\n}}\n", lines.join(",\n"))
}

/// `texts` as a gettext template (`.pot`): one entry for each text, with an empty translation,
/// for Poedit or any other translation tool.
#[must_use]
pub fn texts_pot(doc: &Document) -> String {
    let mut out = String::from(
        "msgid \"\"\nmsgstr \"\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n\"MIME-Version: 1.0\\n\"\n",
    );
    for t in texts(doc) {
        out.push_str(&format!("\nmsgid {}\nmsgstr \"\"\n", po_string(&t)));
    }
    out
}

/// A `.po` string literal: quoted, with the escapes gettext uses. A text with a line break is
/// written as the empty string followed by one line to each line, as the tools do.
fn po_string(s: &str) -> String {
    let escape = |part: &str| {
        let mut out = String::new();
        for c in part.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c => out.push(c),
            }
        }
        out
    };
    if !s.contains('\n') {
        return format!("\"{}\"", escape(s));
    }
    let mut out = String::from("\"\"");
    for line in s.split_inclusive('\n') {
        let line = line
            .strip_suffix('\n')
            .map_or_else(|| escape(line), |body| format!("{}\\n", escape(body)));
        out.push_str(&format!("\n\"{line}\""));
    }
    out
}

/// The translations in a `.po` file: each message's text and what it was translated to. Messages
/// with no translation (an empty `msgstr`), the header, and entries marked `fuzzy` are left out,
/// so a text without a translation stays as written. Plural forms are not used.
///
/// # Errors
/// A line that is not part of a `.po` file, or a string that is not closed.
pub fn parse_po(text: &str) -> Result<HashMap<String, String>, String> {
    #[derive(PartialEq)]
    enum Part {
        None,
        Id,
        Str,
        Other,
    }
    let mut map = HashMap::new();
    let (mut id, mut msg, mut fuzzy) = (String::new(), String::new(), false);
    let mut part = Part::None;
    let mut have = false;
    let mut finish = |id: &mut String, msg: &mut String, fuzzy: &mut bool, have: &mut bool| {
        if *have && !id.is_empty() && !msg.is_empty() && !*fuzzy {
            map.insert(std::mem::take(id), std::mem::take(msg));
        }
        id.clear();
        msg.clear();
        *fuzzy = false;
        *have = false;
    };
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        let fail = |what: &str| format!("line {}: {what}", n + 1);
        if line.is_empty() {
            finish(&mut id, &mut msg, &mut fuzzy, &mut have);
            part = Part::None;
        } else if let Some(flags) = line.strip_prefix("#,") {
            if flags.split(',').any(|f| f.trim() == "fuzzy") {
                fuzzy = true;
            }
        } else if line.starts_with('#') {
        } else if let Some(rest) = line.strip_prefix("msgid_plural") {
            let _ = rest;
            part = Part::Other;
        } else if let Some(rest) = line.strip_prefix("msgid") {
            if have {
                finish(&mut id, &mut msg, &mut fuzzy, &mut have);
            }
            have = true;
            part = Part::Id;
            id.push_str(&unquote(rest.trim()).ok_or_else(|| fail("a string was expected"))?);
        } else if line.starts_with("msgctxt") {
            part = Part::Other;
        } else if let Some(rest) = line.strip_prefix("msgstr[") {
            let _ = rest;
            part = Part::Other;
        } else if let Some(rest) = line.strip_prefix("msgstr") {
            part = Part::Str;
            msg.push_str(&unquote(rest.trim()).ok_or_else(|| fail("a string was expected"))?);
        } else if line.starts_with('"') {
            let piece = unquote(line).ok_or_else(|| fail("a string is not closed"))?;
            match part {
                Part::Id => id.push_str(&piece),
                Part::Str => msg.push_str(&piece),
                Part::None | Part::Other => {}
            }
        } else {
            return Err(fail("this is not part of a .po file"));
        }
    }
    finish(&mut id, &mut msg, &mut fuzzy, &mut have);
    Ok(map)
}

/// The text inside a `"..."` literal, with its escapes undone.
fn unquote(s: &str) -> Option<String> {
    let inner = s.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            c @ ('"' | '\\') => out.push(c),
            other => {
                out.push('\\');
                out.push(other);
            }
        }
    }
    Some(out)
}

/// A copy of the design with each text that has a translation replaced by it, for showing the
/// design in another language. Components are put in first, so the texts are the ones the
/// generated code translates.
#[must_use]
pub fn translated(doc: &Document, translations: &HashMap<String, String>) -> Document {
    let mut copy = if doc.components().is_empty() {
        doc.clone()
    } else {
        doc.expanded()
    };
    translate_node(&mut copy.root, translations);
    copy
}

fn translate_node(n: &mut Node, tr: &HashMap<String, String>) {
    let swap = |t: &mut String| {
        if let Some(to) = tr.get(t.as_str()) {
            t.clone_from(to);
        }
    };
    n.widget.for_each_text_mut(&mut |t| swap(t));
    swap(&mut n.tooltip);
    swap(&mut n.accessible_name);
    if matches!(n.widget, Widget::Tabs { .. }) {
        for page in &mut n.children {
            swap(&mut page.name);
        }
    }
    for child in &mut n.children {
        translate_node(child, tr);
    }
}

fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use angland_model::Kind;

    fn with(kind: Kind, edit: impl FnOnce(&mut Node)) -> Document {
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut node = doc.create(kind);
        edit(&mut node);
        doc.insert(root, 0, node).unwrap();
        doc
    }

    #[test]
    fn every_text_is_listed_once_in_order_with_tooltips_and_rich_runs() {
        let mut doc = with(Kind::RichLabel, |n| n.tooltip = "Tip".into());
        let root = doc.root.id;
        let mut again = doc.create(Kind::Label);
        again.widget = Widget::Label {
            text: "rich".into(),
            role: angland_model::TextRole::Body,
            look: angland_model::TextLook::default(),
        };
        doc.insert(root, 1, again).unwrap();
        assert_eq!(texts(&doc), ["Some ", "rich", " text", "Tip"]);
    }

    #[test]
    fn the_pages_of_tabs_and_the_items_of_a_combo_box_are_texts() {
        let mut doc = with(Kind::Tabs, |_| {});
        let tabs = doc.root.children[0].id;
        let mut page = doc.create(Kind::Vertical);
        page.name = "First page".into();
        doc.insert(tabs, 0, page).unwrap();
        let root = doc.root.id;
        let combo = doc.create(Kind::ComboBox);
        doc.insert(root, 1, combo).unwrap();
        assert_eq!(texts(&doc), ["First page", "One", "Two", "Three"]);
    }

    #[test]
    fn a_design_with_nothing_to_translate_gives_an_empty_object() {
        assert_eq!(texts_json(&Document::new()), "{}\n");
    }

    #[test]
    fn the_json_escapes_quotes_backslashes_and_new_lines() {
        let doc = with(Kind::Button, |n| {
            if let Widget::Button { text, .. } = &mut n.widget {
                *text = "Say \"hi\"\\\n".into();
            }
        });
        assert_eq!(
            texts_json(&doc),
            "{\n  \"Say \\\"hi\\\"\\\\\\n\": \"Say \\\"hi\\\"\\\\\\n\"\n}\n"
        );
    }
    #[test]
    fn the_template_lists_each_text_with_an_empty_translation_and_escapes_them() {
        let doc = with(Kind::Button, |n| {
            if let Widget::Button { text, .. } = &mut n.widget {
                *text = "Say \"hi\"\\\nbye".into();
            }
        });
        let pot = texts_pot(&doc);
        assert!(
            pot.starts_with("msgid \"\"\nmsgstr \"\"\n\"Content-Type"),
            "{pot}"
        );
        assert!(
            pot.contains("msgid \"\"\n\"Say \\\"hi\\\"\\\\\\n\"\n\"bye\"\nmsgstr \"\"\n"),
            "{pot}"
        );
    }

    #[test]
    fn translations_are_read_back_and_what_is_untranslated_or_fuzzy_is_left_out() {
        let doc = with(Kind::Button, |n| {
            if let Widget::Button { text, .. } = &mut n.widget {
                *text = "Say \"hi\"\nbye".into();
            }
        });
        let mut doc = doc;
        let root = doc.root.id;
        let mut other = doc.create(Kind::Label);
        other.tooltip = "Tip".into();
        doc.insert(root, 1, other).unwrap();
        let po = format!(
            "{}\n# note\n#, fuzzy\nmsgid \"Tip\"\nmsgstr \"Maybe\"\n\nmsgid \"Untranslated\"\nmsgstr \"\"\n",
            texts_pot(&doc).replace("msgstr \"\"\n\"\n\"bye\"\nmsgstr \"\"", "")
        );
        // The template's own message, filled in by hand, as a translator's tool writes it.
        let filled = po.replace(
            "msgid \"\"\n\"Say \\\"hi\\\"\\n\"\n\"bye\"\nmsgstr \"\"\n",
            "msgid \"\"\n\"Say \\\"hi\\\"\\n\"\n\"bye\"\nmsgstr \"\"\n\"Dis \\\"salut\\\"\\n\"\n\"au revoir\"\n",
        );
        let map = parse_po(&filled).unwrap();
        assert_eq!(
            map.get("Say \"hi\"\nbye").map(String::as_str),
            Some("Dis \"salut\"\nau revoir"),
            "{filled}\n{map:?}"
        );
        assert!(!map.contains_key("Tip") && !map.contains_key("Untranslated"));
        let shown = translated(&doc, &map);
        let mut seen = Vec::new();
        shown.walk(|n| {
            let mut w = n.widget.clone();
            w.for_each_text_mut(&mut |t| seen.push(t.clone()));
        });
        assert!(
            seen.contains(&"Dis \"salut\"\nau revoir".to_owned()),
            "{seen:?}"
        );
        assert!(parse_po("this is nothing").is_err());
        assert!(parse_po("msgid \"open").is_err());
    }

    #[test]
    fn what_generated_code_translates_is_what_is_listed() {
        let mut doc = Document::new();
        let root = doc.root.id;
        for (at, kind) in Kind::ALL
            .into_iter()
            .filter(|k| !matches!(k, Kind::Use | Kind::Menu | Kind::Custom))
            .enumerate()
        {
            let mut node = doc.create(kind);
            node.tooltip = format!("Tip {at}");
            if matches!(
                kind,
                Kind::Window | Kind::Modal | Kind::Panel | Kind::MenuBar
            ) {
                continue;
            }
            doc.insert(root, at, node).unwrap();
        }
        doc.translate_with = "crate::i18n::tr".into();
        let code = crate::generate(&doc, &[]).code;
        let listed = texts(&doc);
        let mut seen = 0;
        for piece in code.split("crate::i18n::tr(\"").skip(1) {
            let literal = piece.split("\")").next().unwrap();
            seen += 1;
            assert!(
                listed.iter().any(|t| t == literal),
                "{literal} is not listed"
            );
        }
        assert!(seen > 10, "only {seen} texts were found in the code");
    }
}
