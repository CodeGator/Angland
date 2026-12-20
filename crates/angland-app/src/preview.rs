//! The Preview tab: the design as a program would show it, in dark or light and at a window size
//! you choose.

use angland_model::Base;
use angland_runtime::Options;
use egui::{ComboBox, DragValue, Sense, Stroke, StrokeKind, UiBuilder, Vec2};

use crate::app::App;

/// Whether to draw dark or light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Look {
    /// As the document's theme says.
    #[default]
    Document,
    /// Light, whatever the theme says.
    Light,
    /// Dark, whatever the theme says.
    Dark,
}

impl Look {
    const ALL: [Look; 3] = [Look::Document, Look::Light, Look::Dark];

    fn name(self) -> &'static str {
        match self {
            Look::Document => "Theme's own",
            Look::Light => "Light",
            Look::Dark => "Dark",
        }
    }

    /// What to tell the runtime.
    pub(crate) fn base(self) -> Option<Base> {
        match self {
            Look::Document => None,
            Look::Light => Some(Base::Light),
            Look::Dark => Some(Base::Dark),
        }
    }
}

/// How big the window the design is drawn in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Size {
    /// As much as the tab has.
    #[default]
    Fit,
    Phone,
    Tablet,
    Laptop,
    Desktop,
    /// The width and height typed in.
    Custom,
}

impl Size {
    const ALL: [Size; 6] = [
        Size::Fit,
        Size::Phone,
        Size::Tablet,
        Size::Laptop,
        Size::Desktop,
        Size::Custom,
    ];

    fn name(self) -> &'static str {
        match self {
            Size::Fit => "Fit to tab",
            Size::Phone => "Phone 390 × 844",
            Size::Tablet => "Tablet 820 × 1180",
            Size::Laptop => "Laptop 1280 × 800",
            Size::Desktop => "Desktop 1920 × 1080",
            Size::Custom => "Custom",
        }
    }

    /// The size in points, or `None` to take the whole tab.
    pub(crate) fn dimensions(self, custom: Vec2) -> Option<Vec2> {
        match self {
            Size::Fit => None,
            Size::Phone => Some(Vec2::new(390.0, 844.0)),
            Size::Tablet => Some(Vec2::new(820.0, 1180.0)),
            Size::Laptop => Some(Vec2::new(1280.0, 800.0)),
            Size::Desktop => Some(Vec2::new(1920.0, 1080.0)),
            Size::Custom => Some(custom),
        }
    }
}

/// What the Preview tab is set to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub(crate) look: Look,
    pub(crate) size: Size,
    /// The size `Size::Custom` means.
    pub(crate) custom: Vec2,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            look: Look::Document,
            size: Size::Fit,
            custom: Vec2::new(600.0, 400.0),
        }
    }
}

impl App {
    pub(crate) fn preview_ui(&mut self, ui: &mut egui::Ui) {
        self.preview_bar(ui);
        ui.separator();
        let options = Options {
            base: self.preview_settings.look.base(),
            ..Options::default()
        };
        let size = self
            .preview_settings
            .size
            .dimensions(self.preview_settings.custom);
        // Copied only while a language is chosen, and only for as long as Preview is open.
        let shown = self
            .translations
            .as_ref()
            .map(|(_, map)| angland_codegen::translated(&self.doc, map));
        let doc = shown.as_ref().unwrap_or(&self.doc);
        egui::ScrollArea::both()
            .auto_shrink(false)
            .show(ui, |ui| match size {
                None => angland_runtime::show(ui, doc, &mut self.preview, options),
                Some(size) => {
                    // A window of that size, with what doesn't fit cut off as it would be.
                    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                    let mut window = ui.new_child(UiBuilder::new().max_rect(rect));
                    window.set_clip_rect(rect.intersect(ui.clip_rect()));
                    angland_runtime::show(&mut window, doc, &mut self.preview, options);
                    ui.painter().rect_stroke(
                        rect,
                        0.0,
                        Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
                        StrokeKind::Outside,
                    );
                }
            });
        if let Some(last) = self.preview.fired.pop() {
            self.preview.fired.clear();
            self.status = format!("Action raised: {last}");
        }
    }

    fn preview_bar(&mut self, ui: &mut egui::Ui) {
        let settings = &mut self.preview_settings;
        let ctx = ui.ctx().clone();
        let (files, translations) = (&self.files, &mut self.translations);
        ui.horizontal_wrapped(|ui| {
            ui.label("Look");
            for look in Look::ALL {
                let response = ui.selectable_value(&mut settings.look, look, look.name());
                if look != Look::Document {
                    response.on_hover_text(
                        "Draws it with this base. Colours the Theme tab sets stay as they are.",
                    );
                }
            }
            ui.separator();
            ui.label("Size");
            ComboBox::from_id_salt("preview-size")
                .selected_text(settings.size.name())
                .show_ui(ui, |ui| {
                    for size in Size::ALL {
                        ui.selectable_value(&mut settings.size, size, size.name());
                    }
                })
                .response
                .on_hover_text("The window the design is drawn in. Windows and dialogs it opens still appear over the whole designer.");
            if settings.size == Size::Custom {
                ui.add(
                    DragValue::new(&mut settings.custom.x)
                        .range(100.0..=4000.0)
                        .suffix(" wide"),
                );
                ui.add(
                    DragValue::new(&mut settings.custom.y)
                        .range(100.0..=4000.0)
                        .suffix(" high"),
                );
            }
            ui.separator();
            ui.label("Language");
            let name = translations
                .as_ref()
                .map_or("As written", |(name, _)| name.as_str());
            ui.label(name);
            if ui
                .button("Load .po…")
                .on_hover_text("Shows the design in the language of a .po file")
                .clicked()
            {
                files.open_translations(&ctx);
            }
            if translations.is_some() && ui.button("As written").clicked() {
                *translations = None;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use angland_model::Kind;
    use egui::{Pos2, RawInput, Rect};

    use super::*;

    /// An app whose document has one button in the root, drawn in the Preview tab for a few
    /// frames with `settings`. Returns the app and the colour the ground was painted.
    fn drawn(settings: Settings) -> (App, Option<egui::Color32>) {
        let mut app = App::blank();
        let button = app.doc.create(Kind::Button);
        let root = app.doc.root.id;
        app.doc.insert(root, 0, button).unwrap();
        app.preview_settings = settings;
        let ctx = egui::Context::default();
        let mut ground = None;
        for _ in 0..3 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(2200.0, 1300.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.preview_ui(ui));
            output.textures_delta.clear();
            ground = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(r)
                        if r.rect.width() > 300.0 && r.fill != egui::Color32::TRANSPARENT =>
                    {
                        Some(r.fill)
                    }
                    _ => None,
                });
        }
        (app, ground)
    }

    #[test]
    fn a_chosen_size_is_the_size_the_design_is_drawn_in() {
        for (size, wide) in [
            (Size::Phone, 390.0),
            (Size::Tablet, 820.0),
            (Size::Laptop, 1280.0),
        ] {
            let (app, _) = drawn(Settings {
                size,
                ..Settings::default()
            });
            let root = app.preview.rect_of(app.doc.root.id).expect("drawn");
            assert!(
                (root.width() - wide).abs() < 2.0,
                "{size:?}: the top layout is {} wide, not {wide}",
                root.width()
            );
        }
        let (app, _) = drawn(Settings {
            size: Size::Custom,
            custom: Vec2::new(500.0, 300.0),
            ..Settings::default()
        });
        let root = app.preview.rect_of(app.doc.root.id).expect("drawn");
        assert!((root.width() - 500.0).abs() < 2.0, "{}", root.width());
        // Fit takes what the tab has, which is more than a phone.
        let (fit, _) = drawn(Settings::default());
        assert!(fit.preview.rect_of(fit.doc.root.id).unwrap().width() > 1000.0);
    }

    #[test]
    fn preview_shows_a_loaded_language_and_leaves_the_document_as_written() {
        let mut app = App::blank();
        let button = app.doc.create(Kind::Button);
        let root = app.doc.root.id;
        app.doc.insert(root, 0, button).unwrap();
        let before = (*app.doc).clone();
        app.load_translations("fr.po", "msgid \"Button\"\nmsgstr \"Bouton\"\n");
        assert!(app.translations.is_some());
        let ctx = egui::Context::default();
        let mut shown = String::new();
        let mut output = None;
        for _ in 0..2 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| app.preview_ui(ui));
            out.textures_delta.clear();
            output = Some(out);
        }
        let output = output.unwrap();
        for clipped in &output.shapes {
            if let egui::Shape::Text(t) = &clipped.shape {
                shown.push_str(&t.galley.job.text);
            }
        }
        assert!(shown.contains("Bouton"), "{shown:?}");
        assert!(*app.doc == before, "the document was changed");
        app.load_translations("bad.po", "this is nothing");
        assert!(
            app.translations.is_some(),
            "a bad file keeps the old language"
        );
    }

    #[test]
    fn the_look_overrides_the_themes_base_and_the_documents_theme_is_left_alone() {
        let ground = |look| {
            drawn(Settings {
                look,
                ..Settings::default()
            })
            .1
            .expect("a ground")
        };
        let (own, light, dark) = (
            ground(Look::Document),
            ground(Look::Light),
            ground(Look::Dark),
        );
        // The document's own theme is dark by default.
        assert_eq!(own, dark);
        assert_ne!(light, dark);
        assert!(light.r() > 200 && dark.r() < 60, "{light:?} {dark:?}");
        let (app, _) = drawn(Settings {
            look: Look::Light,
            ..Settings::default()
        });
        assert_eq!(app.doc.theme.base, Base::Dark, "only the preview changed");
    }
}
