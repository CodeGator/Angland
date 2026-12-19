//! The Theme tab: the look of the whole document.

use angland_model::{Base, Rgb, Theme};
use egui::{ComboBox, DragValue, Grid, RichText, Ui};

use crate::app::App;

impl App {
    /// Edits the document's theme.
    pub(crate) fn theme_ui(&mut self, ui: &mut Ui) {
        ui.heading("Theme");
        ui.weak("The look of the whole design. It is saved in the file.");
        ui.add_space(6.0);

        let mut import = false;
        let mut remove = None;
        let mut reset = false;
        let theme = &mut self.doc.theme;

        ui.strong("Colors");
        Grid::new("theme-colors")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label("Base");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut theme.base, Base::Dark, Base::Dark.name());
                    ui.selectable_value(&mut theme.base, Base::Light, Base::Light.name());
                });
                ui.end_row();

                ui.label("Accent")
                    .on_hover_text("Selection, focus, links, sliders and progress");
                egui::color_picker::color_edit_button_srgb(ui, &mut theme.accent.0);
                ui.end_row();

                let base = base_colors(theme.base);
                optional_color(ui, "Background", &mut theme.background, base.0);
                optional_color(ui, "Surface", &mut theme.surface, base.1);
                optional_color(ui, "Inputs", &mut theme.input, base.2);
                optional_color(ui, "Text", &mut theme.text_color, base.3);
            });

        ui.add_space(10.0);
        ui.strong("Text");
        let choices = theme.font_choices();
        Grid::new("theme-text")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                font_row(ui, "Text font", &choices, &mut theme.text_font);
                font_row(ui, "Code font", &choices, &mut theme.code_font);
                size_row(ui, "Body", &mut theme.text.body);
                size_row(ui, "Heading", &mut theme.text.heading);
                size_row(ui, "Button", &mut theme.text.button);
                size_row(ui, "Small", &mut theme.text.small);
                size_row(ui, "Code", &mut theme.text.monospace);
            });

        ui.add_space(10.0);
        ui.strong("Spacing and shape");
        Grid::new("theme-shape")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label("Gap")
                    .on_hover_text("Between widgets, unless a layout sets its own");
                ui.add(
                    DragValue::new(&mut theme.item_spacing)
                        .range(0.0..=Theme::SPACE_MAX)
                        .speed(0.25)
                        .suffix(" pt"),
                );
                ui.end_row();

                ui.label("Button padding")
                    .on_hover_text("Across and down, around a caption");
                ui.horizontal(|ui| {
                    for v in &mut theme.button_padding {
                        ui.add(DragValue::new(v).range(0.0..=Theme::SPACE_MAX).speed(0.25));
                    }
                });
                ui.end_row();

                ui.label("Corners");
                ui.add(
                    DragValue::new(&mut theme.rounding)
                        .range(0.0..=32.0)
                        .speed(0.25)
                        .suffix(" pt"),
                );
                ui.end_row();
            });

        ui.add_space(10.0);
        ui.strong("Fonts in this document");
        ui.weak("Inter and JetBrains Mono come with Angland. Fonts you import are kept inside the file.");
        for font in &theme.fonts {
            ui.horizontal(|ui| {
                ui.label(&font.name);
                ui.weak(format!("{} KB", font.data.len().div_ceil(1024)));
                if ui.small_button("Remove").clicked() {
                    remove = Some(font.name.clone());
                }
            });
            if let Err(why) = angland_runtime::check_font(&font.data) {
                ui.colored_label(ui.visuals().warn_fg_color, format!("Can't be used: {why}."));
            }
        }
        if ui.button("Import font…").clicked() {
            import = true;
        }
        ui.weak("Make sure the font's licence lets you keep a copy inside a file you share.");

        ui.add_space(10.0);
        ui.separator();
        if ui.button("Reset theme").clicked() {
            reset = true;
        }

        if let Some(name) = remove {
            self.doc.theme.remove_font(&name);
        }
        if reset {
            // Back to the starting look, but the fonts the user brought stay.
            let fonts = std::mem::take(&mut self.doc.theme.fonts);
            self.doc.theme = Theme {
                fonts,
                ..Theme::default()
            };
        }
        if import {
            self.import_font(ui.ctx());
        }
    }
}

/// A color that may be left to the base: a check box to say so, and the color if it is set.
pub(crate) fn optional_color(ui: &mut Ui, label: &str, value: &mut Option<Rgb>, start: Rgb) {
    ui.label(label);
    ui.horizontal(|ui| {
        let mut custom = value.is_some();
        if ui
            .checkbox(&mut custom, "")
            .on_hover_text("Off: the base's own")
            .changed()
        {
            *value = custom.then_some(start);
        }
        match value {
            Some(c) => {
                egui::color_picker::color_edit_button_srgb(ui, &mut c.0);
            }
            None => {
                ui.weak("from the base");
            }
        }
    });
    ui.end_row();
}

fn font_row(ui: &mut Ui, label: &str, choices: &[String], value: &mut String) {
    ui.label(label);
    ComboBox::from_id_salt(label)
        .selected_text(value.as_str())
        .show_ui(ui, |ui| {
            for name in choices {
                ui.selectable_value(value, name.clone(), RichText::new(name));
            }
        });
    ui.end_row();
}

fn size_row(ui: &mut Ui, label: &str, value: &mut f32) {
    ui.label(label);
    ui.add(
        DragValue::new(value)
            .range(Theme::TEXT_RANGE.0..=Theme::TEXT_RANGE.1)
            .speed(0.25)
            .suffix(" pt"),
    );
    ui.end_row();
}

/// What the base itself uses, to start a custom color from: background, surface, input, text and
/// the fill of a button.
pub(crate) fn base_colors(base: Base) -> (Rgb, Rgb, Rgb, Rgb, Rgb) {
    let from = if base == Base::Dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let rgb = |c: egui::Color32| Rgb::new(c.r(), c.g(), c.b());
    (
        rgb(from.panel_fill),
        rgb(from.window_fill),
        rgb(from.extreme_bg_color),
        rgb(from.widgets.noninteractive.fg_stroke.color),
        rgb(from.widgets.inactive.weak_bg_fill),
    )
}

/// A number that may be left to the theme, with a check box to say so.
pub(crate) fn optional_number(
    ui: &mut Ui,
    label: &str,
    value: &mut Option<f32>,
    start: f32,
    range: std::ops::RangeInclusive<f32>,
) {
    ui.label(label);
    ui.horizontal(|ui| {
        let mut own = value.is_some();
        if ui
            .checkbox(&mut own, "")
            .on_hover_text("Off: from the theme or the layout around")
            .changed()
        {
            *value = own.then_some(start);
        }
        match value {
            Some(v) => {
                ui.add(DragValue::new(v).range(range).speed(0.25).suffix(" pt"));
            }
            None => {
                ui.weak("inherited");
            }
        }
    });
    ui.end_row();
}
