//! A document with one of every widget, shared by the build script and the tests.

#![allow(missing_docs, unreachable_pub)]

/// One of every widget, in layouts of every kind, with styles, a theme and an imported font.
pub fn everything() -> angland_model::Document {
    use angland_model::{Align, Border, Document, Kind, Rgb, Size, TextRole, Widget};

    let mut doc = Document::new();
    doc.theme.base = angland_model::Base::Light;
    doc.theme.accent = Rgb::new(200, 60, 90);
    doc.theme.background = Some(Rgb::new(245, 245, 235));
    doc.theme.text_color = Some(Rgb::new(30, 30, 40));
    doc.theme.rounding = 10.0;
    doc.theme.item_spacing = 6.0;
    doc.theme.text.heading = 30.0;
    doc.theme.text_font = "JetBrains Mono".into();
    doc.theme.code_font = "Inter".into();

    let root = doc.root.id;
    let layouts = [
        Kind::Vertical,
        Kind::Horizontal,
        Kind::Grid,
        Kind::Group,
        Kind::Collapsing,
        Kind::ScrollArea,
        Kind::Tabs,
        Kind::Window,
        Kind::Modal,
        Kind::Panel,
    ];
    for (i, layout) in layouts.into_iter().enumerate() {
        let mut container = doc.create(layout);
        // Content placement, in every direction the layouts that take it can use.
        match layout {
            Kind::Horizontal => {
                container.layout.width = Size::Fixed(1500.0);
                container.layout.content.along = Align::Center;
                container.layout.content.across = Align::End;
            }
            Kind::Vertical => {
                container.layout.height = Size::Fixed(900.0);
                container.layout.content.along = Align::Center;
                container.layout.content.across = Align::Center;
            }
            _ => {}
        }
        if layout == Kind::Group {
            container.layout.content.along = Align::End;
            container.layout.content.across = Align::Center;
            container.layout.height = Size::Fixed(900.0);
            container.layout.align = Align::Center;
            container.layout.margin.left = 8.0;
            container.layout.padding.top = 4.0;
            container.layout.width = Size::Fixed(300.0);
        }
        match &mut container.widget {
            Widget::Window { open, binding, .. } => {
                *open = true;
                *binding = "show window".into();
            }
            Widget::Modal { open, .. } => *open = true,
            Widget::Grid {
                striped, header, ..
            } => {
                *striped = true;
                *header = true;
            }
            _ => {}
        }
        if layout == Kind::ScrollArea {
            container.layout.height = Size::Fixed(80.0);
        }
        if layout == Kind::Collapsing {
            container.style.fill = Some(Rgb::new(250, 230, 230));
            container.style.border = Some(Border {
                color: Rgb::new(200, 60, 90),
                width: 2.0,
            });
        }
        let cid = container.id;
        doc.insert(root, i, container).unwrap();
        for (at, kind) in Kind::ALL
            .into_iter()
            .filter(|k| !k.is_container())
            // A window grows by whatever fills it, frame after frame, so only widgets that ask for a size of their own go in one.
            .filter(|k| {
                !matches!(layout, Kind::Window | Kind::Modal)
                    || matches!(
                        k,
                        Kind::Label | Kind::Button | Kind::Checkbox | Kind::Hyperlink
                    )
            })
            .enumerate()
        {
            let mut node = doc.create(kind);
            node.tooltip = format!("About the {}", kind.name());
            node.accessible_name = format!("Name of the {}", kind.name());
            // Bindings, actions and values of every kind, some shared between widgets.
            match &mut node.widget {
                Widget::TextEdit { binding, .. } => *binding = "user name".into(),
                Widget::Slider { binding, .. } | Widget::DragValue { binding, .. } => {
                    *binding = "amount".into();
                }
                Widget::Button { action, .. } => *action = format!("go {i}"),
                Widget::Label { role, look, .. } => {
                    *role = TextRole::Heading;
                    *look = angland_model::TextLook {
                        strong: true,
                        italic: true,
                        underline: i % 2 == 0,
                        strikethrough: i % 2 == 1,
                    };
                }
                Widget::Hyperlink { url, .. } => *url = "https://example.com".into(),
                Widget::Custom { function } => *function = "crate::draw_custom".into(),
                _ => {}
            }
            if kind == Kind::Label || kind == Kind::Button {
                node.style.text_color = Some(Rgb::new(10, 100, 10));
                node.style.text_size = Some(18.0);
                node.style.rounding = Some(2.0);
                node.style.fill = Some(Rgb::new(220, 240, 220));
                node.style.border = Some(Border {
                    color: Rgb::new(0, 90, 0),
                    width: 1.5,
                });
            }
            // Conditions of every kind, true and false: a button that waits for a name, a link that
            // is shown while a number is over a limit, a hidden separator, a check box that is
            // switched off, and a condition about nothing (which is ignored).
            use angland_model::{Condition, Gate, Test};
            let when = |binding: &str, test: Test, value: &str| {
                Gate::When(Condition {
                    binding: binding.into(),
                    test,
                    value: value.into(),
                })
            };
            match kind {
                Kind::Button => node.enabled = when("user name", Test::NotEmpty, ""),
                Kind::Hyperlink => node.visible = when("amount", Test::Greater, "-1"),
                Kind::Separator => node.visible = Gate::Never,
                Kind::Checkbox => node.enabled = Gate::Never,
                Kind::Spinner => node.visible = when("amount", Test::Less, "-1"),
                Kind::Spacer => node.enabled = when("nothing", Test::Ticked, ""),
                _ => {}
            }
            if kind == Kind::TextEdit {
                node.layout.width = Size::Fill;
            }
            // A different number type for each layout, so every one is compiled.
            if let Widget::Slider { number, .. } | Widget::DragValue { number, .. } =
                &mut node.widget
            {
                *number = angland_model::NumberType::ALL[i % angland_model::NumberType::ALL.len()];
            }
            if kind == Kind::Slider {
                node.layout.width = Size::Fixed(200.0);
                node.layout.align = Align::End;
            }
            doc.insert(cid, at, node).unwrap();
        }
    }
    // Text and names that would break code written carelessly.
    let at = doc.root.children.len();
    let mut nasty = doc.create(Kind::Label);
    nasty.name = "fn".into();
    nasty.widget = Widget::Label {
        text: "He said \"hi\"\n\\ {} {:?} \u{0} \u{1F600} \r\t // /* '".into(),
        role: TextRole::Body,
        look: angland_model::TextLook::default(),
    };
    doc.insert(root, at, nasty).unwrap();
    let mut keyword = doc.create(Kind::TextEdit);
    keyword.name = "self".into();
    keyword.widget = Widget::TextEdit {
        binding: "type".into(),
        hint: "\"quoted\" hint".into(),
        multiline: true,
    };
    doc.insert(root, at + 1, keyword).unwrap();
    // The same binding for two widgets, and some names that repeat.
    for (i, text) in ["A", "B"].into_iter().enumerate() {
        let mut check = doc.create(Kind::Checkbox);
        check.widget = Widget::Checkbox {
            text: text.into(),
            binding: "user name".into(),
        };
        doc.insert(root, at + 2 + i, check).unwrap();
    }
    for (i, action) in ["!!!", "go 0", "", "Go0"].into_iter().enumerate() {
        let mut button = doc.create(Kind::Button);
        button.name = "same name".into();
        button.widget = Widget::Button {
            text: "Go".into(),
            action: action.into(),
            shortcut: if i == 1 {
                "Ctrl+Shift+F5".into()
            } else {
                String::new()
            },
        };
        doc.insert(root, at + 4 + i, button).unwrap();
    }
    doc
}

/// A document with a picture in it, to compile what is generated for one. (Not drawn and compared:
/// a picture is decoded on another thread, so when it shows is not up to the code.)
pub fn images() -> angland_model::Document {
    // A PNG of one pixel.
    const PIXEL: [u8; 67] = [
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
        0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 15, 4, 0, 9,
        251, 3, 253, 227, 85, 242, 156, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96,
    ];
    let mut doc = angland_model::Document::new();
    let name = doc.add_image("Logo \"1\"", PIXEL.to_vec().into());
    let root = doc.root.id;
    let mut picture = doc.create(angland_model::Kind::Image);
    if let angland_model::Widget::Image { image } = &mut picture.widget {
        *image = name;
    }
    picture.layout.width = angland_model::Size::Fixed(64.0);
    doc.insert(root, 0, picture).unwrap();
    let missing = doc.create(angland_model::Kind::Image);
    doc.insert(root, 1, missing).unwrap();
    doc
}

/// The smallest document, in egui's own fonts and the dark base, which takes other paths than
/// the one above.
pub fn plain() -> angland_model::Document {
    let mut doc = angland_model::Document::new();
    doc.theme.text_font = angland_model::DEFAULT_FONT.into();
    doc.theme.code_font = angland_model::DEFAULT_FONT.into();
    let root = doc.root.id;
    let label = doc.create(angland_model::Kind::Label);
    doc.insert(root, 0, label).unwrap();
    let button = doc.create(angland_model::Kind::Button);
    doc.insert(root, 1, button).unwrap();
    doc
}

/// A document of every widget whose every text (names, captions, hints, tooltips, items, bindings,
/// actions) is something that would break generated code if it were pasted in unescaped: quotes,
/// backslashes, braces, comment marks, code, and text that is not English.
pub fn hostile() -> angland_model::Document {
    use angland_model::{Document, Kind, Prop};

    const NASTY: [&str; 12] = [
        "quote \" and \\ backslash",
        "{} {0} {name} {{}} %s %d",
        "line one\nline two\ttab",
        "*/ /* // end of comment",
        "\"); std::process::exit(1); //",
        "'a' '\\'' '",
        "}\n}\nfn evil() {}\n//",
        "r#\"raw\"# and r\"raw\"",
        "ünï 日本語 😀 \u{202e}rtl",
        "$crate ${x} #[derive(Debug)] <script>",
        "\\u{41} \\x41 \\n \\\\\\\\ \\",
        "",
    ];
    let mut doc = Document::new();
    let root = doc.root.id;
    let mut n = 0;
    let mut next = || {
        n += 1;
        NASTY[n % NASTY.len()].to_owned()
    };
    // Rows need a type of the program's to be drawn, and a custom widget its function, so the
    // designer and generated code are meant to differ for them; their names are checked elsewhere.
    let kinds = Kind::ALL
        .into_iter()
        // A menu only goes in a menu bar, so it is put in the one made below.
        .filter(|k| !matches!(k, Kind::Repeat | Kind::Custom | Kind::Menu));
    for (at, kind) in kinds.enumerate() {
        let mut node = doc.create(kind);
        node.name = next();
        node.tooltip = next();
        node.accessible_name = next();
        for prop in node.widget.props_mut() {
            match prop {
                Prop::Text { value, .. } => *value = next(),
                Prop::Lines { value, .. } => {
                    *value = NASTY.iter().map(|s| (*s).to_owned()).collect()
                }
                _ => {}
            }
        }
        let id = node.id;
        doc.insert(root, at, node).unwrap();
        if kind.is_container() {
            for (i, inner) in [Kind::Label, Kind::Button].into_iter().enumerate() {
                let mut child = doc.create(inner);
                child.name = next();
                child.tooltip = next();
                for prop in child.widget.props_mut() {
                    if let Prop::Text { value, .. } = prop {
                        *value = next();
                    }
                }
                doc.insert(id, i, child).unwrap();
            }
        }
        if kind == Kind::MenuBar {
            let mut menu = doc.create(Kind::Menu);
            menu.name = next();
            for prop in menu.widget.props_mut() {
                if let Prop::Text { value, .. } = prop {
                    *value = next();
                }
            }
            let menu_id = menu.id;
            doc.insert(id, 0, menu).unwrap();
            let mut item = doc.create(Kind::Button);
            item.name = next();
            doc.insert(menu_id, 0, item).unwrap();
        }
    }
    doc
}
