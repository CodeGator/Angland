//! A document's theme, as egui sees it: a style, and the fonts to go with it.
//!
//! The style is applied only to the UI that [`show`](crate::show) draws, not to the program around
//! it, so a designer's own menus keep their look. Fonts are the exception: egui keeps them for the
//! whole program. Angland adds its fonts as named families and leaves the default ones alone.

use std::sync::Arc;

use angland_model::{BUNDLED_FONTS, Base, DEFAULT_FONT, EmbeddedFont, Rgb, Theme};
use egui::epaint::text::{FontData, FontDefinitions, FontFamily};
use egui::{Color32, Context, FontId, Stroke, Style, TextStyle, Visuals, vec2};
use skrifa::MetadataProvider as _;
use skrifa::string::StringId;

/// The fonts that come with Angland: name and file.
#[must_use]
pub fn bundled_fonts() -> &'static [(&'static str, &'static [u8])] {
    angland_model::bundled_font_files()
}

/// What is wrong with a font file, if anything: whether egui could use it.
///
/// # Errors
/// A sentence saying why the file is not a usable font.
pub fn check_font(data: &[u8]) -> Result<(), String> {
    if data.len() > angland_model::MAX_FONT_BYTES {
        return Err("the font is too big to keep in a document".into());
    }
    if data.starts_with(b"ttcf") {
        return Err("font collections (.ttc) are not supported".into());
    }
    let font = skrifa::FontRef::new(data).map_err(|e| format!("not a font: {e}"))?;
    // Every table has to be there in full: a font that was cut short would fail later, somewhere
    // less able to say why.
    for table in font.table_directory.table_records() {
        let end = u64::from(table.offset()) + u64::from(table.length());
        if end > data.len() as u64 {
            return Err("the font file is incomplete".into());
        }
    }
    if font.charmap().mappings().next().is_none() {
        return Err("the font has no characters".into());
    }
    // The size every measurement is a fraction of; text is scaled by dividing by it.
    let units = skrifa::raw::TableProvider::head(&font)
        .map(|head| head.units_per_em())
        .map_err(|_| "the font has no head table".to_owned())?;
    if !(16..=16384).contains(&units) {
        return Err("the font does not say how big its units are".into());
    }
    #[cfg(not(target_arch = "wasm32"))]
    if !shapes_can_be_read(data) {
        return Err("the shapes of the characters are damaged".into());
    }
    Ok(())
}

/// Whether every glyph's outline can be read without the reader giving up. A font whose directory
/// is whole can still have glyph data that sends the reader's own code out of bounds, which would
/// take the program down when the text is drawn; drawing them all once here finds that where it
/// can be said.
///
/// Not on the web, where a panic cannot be caught: a damaged font there is not found this way.
#[cfg(not(target_arch = "wasm32"))]
fn shapes_can_be_read(data: &[u8]) -> bool {
    use skrifa::instance::{LocationRef, Size};
    use skrifa::outline::{DrawSettings, OutlinePen};

    struct Nothing;
    impl OutlinePen for Nothing {
        fn move_to(&mut self, _: f32, _: f32) {}
        fn line_to(&mut self, _: f32, _: f32) {}
        fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {}
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
        fn close(&mut self) {}
    }
    std::panic::catch_unwind(|| {
        let Ok(font) = skrifa::FontRef::new(data) else {
            return;
        };
        for (_, glyph) in font.outline_glyphs().iter() {
            // An error is a glyph the reader refuses, and egui leaves it out; only a panic is bad.
            let _ = glyph.draw(
                DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
                &mut Nothing,
            );
        }
    })
    .is_ok()
}

/// The family name written inside a font file, to name an imported font after.
#[must_use]
pub fn family_name(data: &[u8]) -> Option<String> {
    let font = skrifa::FontRef::new(data).ok()?;
    let name: String = font
        .localized_strings(StringId::FAMILY_NAME)
        .next()?
        .chars()
        .collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// What a font is, for noticing that the set of embedded fonts has changed.
fn signature(fonts: &[EmbeddedFont]) -> u64 {
    // FNV-1a over names, sizes, where each file is kept and a few of its bytes: cheap enough for
    // every frame. A font replaced by another is another allocation, so the address tells them
    // apart where the bytes at the ends may not.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for b in bytes {
            hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for font in fonts {
        feed(font.name.as_bytes());
        feed(&font.data.len().to_le_bytes());
        feed(&(font.data.as_ptr() as usize).to_le_bytes());
        feed(&font.data[..font.data.len().min(64)]);
        feed(&font.data[font.data.len().saturating_sub(64)..]);
    }
    hash
}

/// A change the program around the designer makes to egui's fonts, such as adding an icon font.
pub type FontHook = fn(&mut FontDefinitions);

/// The id the hooks are kept under.
fn hooks_id() -> egui::Id {
    egui::Id::new("angland-font-hooks")
}

/// Asks that `hook` be applied whenever Angland sets egui's fonts, so that what it adds is not lost
/// when a document's theme changes them. It is applied now, too.
///
/// Angland replaces egui's fonts as a whole (egui has no way to change one font), so a program
/// that wants a font of its own beside the designer's must give it here and not to `set_fonts`.
pub fn add_font_hook(ctx: &Context, hook: FontHook) {
    let mut hooks: Vec<FontHook> = ctx.data(|d| d.get_temp(hooks_id())).unwrap_or_default();
    hooks.push(hook);
    ctx.data_mut(|d| d.insert_temp(hooks_id(), hooks));
    ensure_fonts(ctx, &Theme::default());
}

/// Makes the fonts a theme names available to egui, if they aren't already. egui picks up new fonts
/// on the next frame, so a font is first used a frame after it is added (see [`family_for`]).
pub(crate) fn ensure_fonts(ctx: &Context, theme: &Theme) {
    let hooks: Vec<FontHook> = ctx.data(|d| d.get_temp(hooks_id())).unwrap_or_default();
    let wanted = signature(&theme.fonts) ^ (hooks.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let key = egui::Id::new("angland-fonts");
    if ctx.data(|d| d.get_temp::<u64>(key)) == Some(wanted) {
        return;
    }
    let mut definitions = FontDefinitions::default();
    // The program's own first, so that the fonts made below fall back to them as well.
    for hook in hooks {
        hook(&mut definitions);
    }
    let fallbacks = |defs: &FontDefinitions, mono: bool| {
        let family = if mono {
            FontFamily::Monospace
        } else {
            FontFamily::Proportional
        };
        defs.families.get(&family).cloned().unwrap_or_default()
    };
    let add = |defs: &mut FontDefinitions, name: &str, data: FontData, mono: bool| {
        // The font first, then egui's own, for the characters it lacks (symbols, emoji).
        let mut chain = vec![name.to_owned()];
        chain.extend(fallbacks(defs, mono));
        defs.font_data.insert(name.to_owned(), Arc::new(data));
        defs.families.insert(FontFamily::Name(name.into()), chain);
    };
    for (name, bytes) in bundled_fonts().iter().copied() {
        add(
            &mut definitions,
            name,
            FontData::from_static(bytes),
            name == BUNDLED_FONTS[1],
        );
    }
    for font in &theme.fonts {
        if check_font(&font.data).is_ok() {
            add(
                &mut definitions,
                &font.name,
                FontData::from_owned(font.data.to_vec()),
                false,
            );
        }
    }
    ctx.set_fonts(definitions);
    ctx.data_mut(|d| d.insert_temp(key, wanted));
    ctx.request_repaint();
}

/// The family to draw with for a font name: the named one if egui has it by now, otherwise
/// `fallback`. egui refuses (by panicking) to draw with a family it doesn't have.
fn family_for(ctx: &Context, name: &str, fallback: FontFamily) -> FontFamily {
    // egui has no fonts to ask before its first frame.
    if name == DEFAULT_FONT || ctx.cumulative_pass_nr() == 0 {
        return fallback;
    }
    let family = FontFamily::Name(name.into());
    let bound = ctx.fonts(|f| f.definitions().families.contains_key(&family));
    if bound { family } else { fallback }
}

fn color(rgb: Rgb) -> Color32 {
    let [r, g, b] = rgb.0;
    Color32::from_rgb(r, g, b)
}

/// Black or white, whichever reads on `ground`.
fn on(ground: Color32) -> Color32 {
    let [r, g, b, _] = ground.to_array();
    let luma = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
    if luma > 150.0 {
        Color32::from_gray(20)
    } else {
        Color32::WHITE
    }
}

/// `from` moved part of the way to `to`.
fn mix(from: Color32, to: Color32, amount: f32) -> Color32 {
    from.lerp_to_gamma(to, amount)
}

/// The egui style a theme means.
///
/// Flat and quiet: no borders on buttons until they are touched, the accent for selection and
/// focus, and rounded corners by the theme's amount.
#[must_use]
pub fn style_of(ctx: &Context, theme: &Theme) -> Style {
    style_with_base(ctx, theme, theme.base)
}

/// Like [`style_of`], but dark or light as `base` says, whatever the theme's own is. The colours
/// the theme sets itself (background, text and so on) stay as they are.
#[must_use]
pub fn style_with_base(ctx: &Context, theme: &Theme, base: Base) -> Style {
    let dark = base == Base::Dark;
    let mut style = Style {
        visuals: if dark {
            Visuals::dark()
        } else {
            Visuals::light()
        },
        ..Style::default()
    };
    let accent = color(theme.accent);
    let v = &mut style.visuals;

    // The accent: selection, focus, progress, links.
    v.selection.bg_fill = accent;
    v.selection.stroke = Stroke::new(1.0, on(accent));
    v.hyperlink_color = if dark {
        mix(accent, Color32::WHITE, 0.3)
    } else {
        mix(accent, Color32::BLACK, 0.25)
    };

    // Flat: widgets have no outline at rest, a faint one when touched, the accent when pressed.
    v.widgets.noninteractive.expansion = 0.0;
    for state in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        state.expansion = 0.0;
    }
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, accent.gamma_multiply(0.7));
    v.widgets.active.bg_stroke = Stroke::new(1.0, accent);
    v.widgets.open.bg_stroke = Stroke::new(1.0, accent.gamma_multiply(0.7));

    // Colors the theme sets itself.
    if let Some(c) = theme.background {
        v.panel_fill = color(c);
    }
    if let Some(c) = theme.surface {
        v.window_fill = color(c);
    }
    if let Some(c) = theme.input {
        v.extreme_bg_color = color(c);
    }
    if let Some(c) = theme.text_color {
        v.override_text_color = Some(color(c));
    }

    // Shape.
    let radius = crate::look::radius(theme.rounding);
    for state in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        state.corner_radius = radius;
    }
    v.window_corner_radius = radius;
    v.menu_corner_radius = radius;

    // Space.
    style.spacing.item_spacing = vec2(theme.item_spacing, theme.item_spacing);
    style.spacing.button_padding = vec2(theme.button_padding[0], theme.button_padding[1]);

    // Text.
    let text = family_for(ctx, &theme.text_font, FontFamily::Proportional);
    let code = family_for(ctx, &theme.code_font, FontFamily::Monospace);
    let sizes = theme.text;
    for (style_name, size, family) in [
        (TextStyle::Body, sizes.body, &text),
        (TextStyle::Heading, sizes.heading, &text),
        (TextStyle::Button, sizes.button, &text),
        (TextStyle::Small, sizes.small, &text),
        (TextStyle::Monospace, sizes.monospace, &code),
    ] {
        style
            .text_styles
            .insert(style_name, FontId::new(size, family.clone()));
    }
    style
}

#[cfg(test)]
mod tests {
    use angland_model::{Document, Kind, NodeId, TextRole, Widget};
    use egui::{CornerRadius, Pos2, RawInput, Rect};

    use super::*;
    use crate::{Options, State, show};

    /// Draws a document for a few frames, which fonts need to get going.
    fn draw(ctx: &Context, doc: &Document) -> State {
        let mut state = State::default();
        for _ in 0..4 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| show(ui, doc, &mut state, Options::default()));
            out.textures_delta.clear();
        }
        state
    }

    fn with_label(role: TextRole) -> (Document, NodeId) {
        let mut doc = Document::new();
        let mut node = doc.create(Kind::Label);
        node.widget = Widget::Label {
            text: "Hamburgefonstiv".into(),
            role,
            look: angland_model::TextLook::default(),
        };
        let id = node.id;
        let root = doc.root.id;
        doc.insert(root, 0, node).unwrap();
        (doc, id)
    }

    fn bound(ctx: &Context, name: &str) -> bool {
        ctx.fonts(|f| {
            f.definitions()
                .families
                .contains_key(&FontFamily::Name(name.into()))
        })
    }

    #[test]
    fn the_bundled_fonts_are_good_fonts() {
        for (name, data) in bundled_fonts() {
            assert_eq!(check_font(data), Ok(()), "{name}");
            let family = family_name(data).expect("a name");
            assert!(
                family.starts_with(name.split(' ').next().unwrap()),
                "{name} is called {family}"
            );
        }
    }

    #[test]
    fn what_is_not_a_font_is_refused() {
        assert!(check_font(b"").is_err());
        assert!(check_font(b"plainly not a font").is_err());
        assert!(check_font(&[0u8; 1000]).is_err());
        assert!(
            check_font(b"ttcfxxxxxxxx")
                .unwrap_err()
                .contains("collections")
        );
        let (_, inter) = bundled_fonts()[0];
        assert!(
            check_font(&inter[..inter.len() / 3]).is_err(),
            "a cut-off font"
        );
    }

    #[test]
    fn the_bundled_fonts_are_ready_after_the_first_frames() {
        let ctx = Context::default();
        draw(&ctx, &Document::new());
        assert!(bound(&ctx, "Inter") && bound(&ctx, "JetBrains Mono"));
    }

    #[test]
    fn headings_are_bigger_than_body_text() {
        let ctx = Context::default();
        let (body, b) = with_label(TextRole::Body);
        let (heading, h) = with_label(TextRole::Heading);
        let (small, s) = with_label(TextRole::Small);
        let size = |doc, id| draw(&ctx, doc).rect_of(id).unwrap().size();
        let (b, h, s) = (size(&body, b), size(&heading, h), size(&small, s));
        assert!(h.y > b.y && h.x > b.x, "heading {h:?} vs body {b:?}");
        assert!(s.y < b.y && s.x < b.x, "small {s:?} vs body {b:?}");
    }

    #[test]
    fn the_fonts_chosen_are_the_fonts_drawn() {
        let ctx = Context::default();
        let (mut doc, id) = with_label(TextRole::Body);
        doc.theme.text_font = DEFAULT_FONT.into();
        let plain = draw(&ctx, &doc).rect_of(id).unwrap().width();
        doc.theme.text_font = "Inter".into();
        let inter = draw(&ctx, &doc).rect_of(id).unwrap().width();
        doc.theme.text_font = "JetBrains Mono".into();
        let mono = draw(&ctx, &doc).rect_of(id).unwrap().width();
        assert!((plain - inter).abs() > 1.0, "{plain} vs {inter}");
        assert!((inter - mono).abs() > 1.0, "{inter} vs {mono}");
    }

    #[test]
    fn an_imported_font_is_used_once_egui_has_it() {
        let ctx = Context::default();
        let (mut doc, id) = with_label(TextRole::Body);
        // The monospace font, imported as if it were the user's own.
        let (_, bytes) = bundled_fonts()[1];
        let name = doc.theme.add_font("Mine", bytes.into());
        doc.theme.text_font = "Inter".into();
        let before = draw(&ctx, &doc).rect_of(id).unwrap().width();
        doc.theme.text_font = name.clone();
        let after = draw(&ctx, &doc).rect_of(id).unwrap().width();
        assert!(bound(&ctx, &name));
        assert!((before - after).abs() > 1.0, "{before} vs {after}");
    }

    #[test]
    fn a_broken_font_in_a_document_cannot_crash_it() {
        let ctx = Context::default();
        let (mut doc, id) = with_label(TextRole::Body);
        let name = doc.theme.add_font("Broken", vec![1u8; 500].into());
        doc.theme.text_font = name.clone();
        doc.theme.code_font = name.clone();
        let state = draw(&ctx, &doc);
        assert!(state.rect_of(id).is_some());
        assert!(!bound(&ctx, &name), "egui was never given it");
    }

    #[test]
    fn a_font_asked_for_before_egui_has_it_falls_back() {
        // The very first frame: nothing is installed yet. Using a named family now would panic.
        let ctx = Context::default();
        let (doc, id) = with_label(TextRole::Heading);
        let mut state = State::default();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| show(ui, &doc, &mut state, Options::default()));
        out.textures_delta.clear();
        assert!(state.rect_of(id).is_some());
    }

    #[test]
    fn the_theme_decides_the_style() {
        let ctx = Context::default();
        // Before any frame has run there are no fonts to ask about; it must still work.
        let _ = style_of(&ctx, &Theme::default());
        draw(&ctx, &Document::new());
        let mut theme = Theme {
            accent: Rgb::new(200, 30, 90),
            rounding: 11.0,
            item_spacing: 13.0,
            button_padding: [17.0, 9.0],
            background: Some(Rgb::new(1, 2, 3)),
            text_color: Some(Rgb::new(250, 240, 230)),
            ..Theme::default()
        };
        theme.text.heading = 40.0;
        let style = style_of(&ctx, &theme);
        assert_eq!(
            style.visuals.selection.bg_fill,
            Color32::from_rgb(200, 30, 90)
        );
        assert_eq!(
            style.visuals.widgets.inactive.corner_radius,
            CornerRadius::same(11)
        );
        assert_eq!(style.spacing.item_spacing, vec2(13.0, 13.0));
        assert_eq!(style.spacing.button_padding, vec2(17.0, 9.0));
        assert_eq!(style.text_styles[&TextStyle::Heading].size, 40.0);
        assert_eq!(style.visuals.panel_fill, Color32::from_rgb(1, 2, 3));
        assert_eq!(
            style.visuals.override_text_color,
            Some(Color32::from_rgb(250, 240, 230))
        );
        assert!(style.visuals.dark_mode);

        theme.base = Base::Light;
        assert!(!style_of(&ctx, &theme).visuals.dark_mode);
    }

    #[test]
    fn the_theme_does_not_leak_out_of_the_design() {
        let ctx = Context::default();
        let mut doc = Document::new();
        doc.theme.base = Base::Light;
        doc.theme.rounding = 20.0;
        let mut state = State::default();
        let mut outside = None;
        let mut around = None;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            around = Some(ui.visuals().dark_mode);
            show(ui, &doc, &mut state, Options::default());
            outside = Some((
                ui.visuals().dark_mode,
                ui.visuals().widgets.inactive.corner_radius,
            ));
        });
        out.textures_delta.clear();
        assert_eq!(around, Some(true));
        let (dark, radius) = outside.unwrap();
        assert!(dark, "the program around the design is still dark");
        assert_ne!(radius, CornerRadius::same(20));
    }

    #[test]
    fn a_layout_follows_the_theme_s_spacing_unless_it_sets_its_own() {
        let ctx = Context::default();
        let mut doc = Document::new();
        let root = doc.root.id;
        let (a, b) = (doc.create(Kind::Label), doc.create(Kind::Label));
        let (a_id, b_id) = (a.id, b.id);
        doc.insert(root, 0, a).unwrap();
        doc.insert(root, 1, b).unwrap();
        let gap = |doc: &Document| {
            let s = draw(&ctx, doc);
            s.rect_of(b_id).unwrap().min.y - s.rect_of(a_id).unwrap().max.y
        };
        doc.theme.item_spacing = 20.0;
        assert!((gap(&doc) - 20.0).abs() < 1.0, "{}", gap(&doc));
        doc.theme.item_spacing = 4.0;
        assert!((gap(&doc) - 4.0).abs() < 1.0);
        if let Widget::Vertical { spacing } = &mut doc.get_mut(root).unwrap().widget {
            *spacing = Some(30.0);
        }
        assert!((gap(&doc) - 30.0).abs() < 1.0, "the layout's own wins");
    }

    /// `data` with the contents of the table at `table` filled by `fill`, its directory untouched,
    /// so that the font still looks whole to anything that reads only the directory.
    fn with_table_spoiled(data: &[u8], table: usize, fill: u8) -> (Vec<u8>, String) {
        let font = skrifa::FontRef::new(data).expect("a font");
        let record = &font.table_directory.table_records()[table];
        let (start, len) = (record.offset() as usize, record.length() as usize);
        let tag = record.tag().to_string();
        let mut spoiled = data.to_vec();
        let mut noise: u32 = 0x1234_5678 ^ table as u32;
        for (i, byte) in spoiled[start..start + len].iter_mut().enumerate() {
            *byte = match fill {
                // Noise: a different byte each time, from a fixed start so it can be repeated.
                0 => {
                    noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (noise >> 24) as u8
                }
                // A table that is the right size and says nothing but extremes.
                1 => 0xFF,
                2 => 0x00,
                _ => (i % 251) as u8,
            };
        }
        (spoiled, tag)
    }

    #[test]
    fn a_font_with_a_good_directory_and_spoiled_tables_never_takes_the_program_down() {
        use std::panic::{AssertUnwindSafe, catch_unwind};

        let mut crashed = Vec::new();
        let mut refused = 0;
        let mut tried = 0;
        for (name, good) in bundled_fonts() {
            let tables = skrifa::FontRef::new(good)
                .expect("a font")
                .table_directory
                .table_records()
                .len();
            for table in 0..tables {
                for fill in 0..4 {
                    let (spoiled, tag) = with_table_spoiled(good, table, fill);
                    tried += 1;
                    // What the designer does with a font it is given: check it, and only then
                    // keep it in the document and draw with it.
                    if check_font(&spoiled).is_err() {
                        refused += 1;
                        continue;
                    }
                    let (mut doc, _) = with_label(TextRole::Body);
                    let kept = doc.theme.add_font("Spoiled", spoiled.into());
                    doc.theme.text_font = kept;
                    let drawn = catch_unwind(AssertUnwindSafe(|| draw(&Context::default(), &doc)));
                    if drawn.is_err() {
                        crashed.push(format!("{name}: table {tag}, filled {fill}"));
                    }
                }
            }
        }
        eprintln!("{tried} spoiled fonts: {refused} refused by check_font, the rest drawn");
        assert!(
            crashed.is_empty(),
            "drawing with these fonts panicked even though check_font let them in:
{}",
            crashed.join(
                "
"
            )
        );
    }
}
