//! The texts of a design that generated code hands to the program's translate function.
//!
//! They are the keys the program's function is asked for, so this is the list a translator needs.
//! It is the same set the code generator translates: what each widget shows, tooltips, the pages of
//! a tab widget (named by their layouts), and the items of a combo box or radio group.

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
