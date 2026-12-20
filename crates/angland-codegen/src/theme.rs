//! The theme as code: the fonts to load and the style to set.
//!
//! This follows `angland-runtime`'s `style_of` step for step.

use angland_model::{BUNDLED_FONTS, Base, DEFAULT_FONT, Rgb, Theme};

use crate::names::{Unique, snake};
use crate::{FontFile, Out, Warning, fl, lit};

/// The code for `apply_theme`, and the fonts it reads.
pub(crate) struct Emitted {
    pub(crate) code: String,
    pub(crate) fonts: Vec<FontFile>,
}

fn color(rgb: Rgb) -> String {
    format!(
        "Color32::from_rgb({}, {}, {})",
        rgb.0[0], rgb.0[1], rgb.0[2]
    )
}

/// Whether `data` begins like a font egui can read.
fn looks_like_a_font(data: &[u8]) -> bool {
    matches!(data.get(..4), Some([0, 1, 0, 0] | b"OTTO" | b"true"))
}

pub(crate) fn emit(
    theme: &Theme,
    bundled: &[(&str, &[u8])],
    warnings: &mut Vec<Warning>,
) -> Emitted {
    // The fonts the theme actually uses: the file is only written for these.
    let mut used: Vec<(String, Vec<u8>, bool)> = Vec::new();
    let mut files = Unique::default();
    let mut fonts = Vec::new();
    let mut resolve = |name: &str| -> Option<String> {
        if name == DEFAULT_FONT {
            return None;
        }
        if used.iter().any(|(n, ..)| n == name) {
            return Some(name.to_owned());
        }
        let data = if let Some((_, d)) = bundled.iter().find(|(n, _)| *n == name) {
            Some(d.to_vec())
        } else {
            theme
                .fonts
                .iter()
                .find(|f| f.name == name)
                .map(|f| f.data.to_vec())
        };
        match data {
            Some(d) if looks_like_a_font(&d) => {
                used.push((name.to_owned(), d, name == BUNDLED_FONTS[1]));
                Some(name.to_owned())
            }
            Some(_) => {
                warnings.push(Warning::general(format!(
                    "The font \"{name}\" is not a font file, so the default is used."
                )));
                None
            }
            None => {
                warnings.push(Warning::general(format!(
                    "The font \"{name}\" is not available, so the default is used."
                )));
                None
            }
        }
    };
    let text_font = resolve(&theme.text_font);
    let code_font = resolve(&theme.code_font);
    let mut includes = Vec::new();
    for (name, data, mono) in &used {
        let ext = if data.starts_with(b"OTTO") {
            "otf"
        } else {
            "ttf"
        };
        let file = files.take(&format!("{}.{ext}", snake(name, "font")));
        // `take` numbers a repeat after the extension; keep the extension last.
        let file = match file.rsplit_once('.') {
            Some((stem, e)) if e != ext => format!("{stem}.{ext}"),
            _ => file,
        };
        includes.push((name.clone(), file.clone(), *mono));
        fonts.push(FontFile {
            path: format!("fonts/{file}"),
            data: data.clone(),
        });
    }

    let mut o = Out::default();
    let names: Vec<String> = used.iter().map(|(n, ..)| lit(n)).collect();
    o.line("/// Gives egui this design's look: its colors, text, spacing, corners and fonts.");
    o.line("///");
    o.line(
        "/// Call it every frame before drawing. It does nothing once the theme is in place, which",
    );
    o.line(
        "/// takes a frame or two when there are fonts, because egui takes fonts in a frame later.",
    );
    o.open("pub fn apply_theme(ctx: &egui::Context) {");
    o.line("let id = egui::Id::new(\"angland-generated-theme\");");
    o.line("let stage: u8 = ctx.data(|d| d.get_temp(id)).unwrap_or(0);");
    o.open("if stage >= 2 {");
    o.line("return;");
    o.close("}");
    if includes.is_empty() {
        o.line("ctx.set_global_style(build_style(false));");
        o.line("ctx.data_mut(|d| d.insert_temp(id, 2u8));");
    } else {
        o.open("if stage == 0 {");
        o.line("ctx.set_fonts(fonts());");
        o.line("ctx.data_mut(|d| d.insert_temp(id, 1u8));");
        o.line("ctx.request_repaint();");
        o.close("}");
        o.line(&format!(
            "let ready = fonts_ready(ctx, &[{}]);",
            names.join(", ")
        ));
        o.line("ctx.set_global_style(build_style(ready));");
        o.open("if ready {");
        o.line("ctx.data_mut(|d| d.insert_temp(id, 2u8));");
        o.close("} else {");
        o.indent();
        o.line("ctx.request_repaint();");
        o.close("}");
    }
    o.close("}");
    o.line("");

    if !includes.is_empty() {
        o.open("fn fonts() -> egui::FontDefinitions {");
        o.line("let mut defs = egui::FontDefinitions::default();");
        for (name, file, mono) in &includes {
            o.line(&format!(
                "add_font(&mut defs, {}, include_bytes!({}), {mono});",
                lit(name),
                lit(&format!("fonts/{file}"))
            ));
        }
        o.line("defs");
        o.close("}");
        o.line("");
    }

    // The style. `named` says whether egui has the fonts yet.
    let dark = theme.base == Base::Dark;
    let t = theme.text;
    let family = |font: &Option<String>, fallback: &str| match font {
        Some(name) => format!(
            "if named {{ egui::FontFamily::Name({}.into()) }} else {{ egui::FontFamily::{fallback} }}",
            lit(name)
        ),
        None => format!("egui::FontFamily::{fallback}"),
    };
    o.open("fn build_style(named: bool) -> egui::Style {");
    o.open("let mut style = egui::Style {");
    o.line(&format!(
        "visuals: egui::Visuals::{}(),",
        if dark { "dark" } else { "light" }
    ));
    o.line("..egui::Style::default()");
    o.close("};");
    o.line(&format!("let accent = {};", color(theme.accent)));
    o.line("let v = &mut style.visuals;");
    o.line("v.selection.bg_fill = accent;");
    o.line("v.selection.stroke = Stroke::new(1.0, on(accent));");
    if dark {
        o.line("v.hyperlink_color = accent.lerp_to_gamma(Color32::WHITE, 0.3);");
    } else {
        o.line("v.hyperlink_color = accent.lerp_to_gamma(Color32::BLACK, 0.25);");
    }
    o.line("v.widgets.noninteractive.expansion = 0.0;");
    o.open("for state in [");
    o.line("&mut v.widgets.inactive,");
    o.line("&mut v.widgets.hovered,");
    o.line("&mut v.widgets.active,");
    o.line("&mut v.widgets.open,");
    o.close("] {");
    o.indent();
    o.line("state.expansion = 0.0;");
    o.close("}");
    o.line("v.widgets.inactive.bg_stroke = Stroke::NONE;");
    o.line("v.widgets.hovered.bg_stroke = Stroke::new(1.0, accent.gamma_multiply(0.7));");
    o.line("v.widgets.active.bg_stroke = Stroke::new(1.0, accent);");
    o.line("v.widgets.open.bg_stroke = Stroke::new(1.0, accent.gamma_multiply(0.7));");
    if let Some(c) = theme.background {
        o.line(&format!("v.panel_fill = {};", color(c)));
    }
    if let Some(c) = theme.surface {
        o.line(&format!("v.window_fill = {};", color(c)));
    }
    if let Some(c) = theme.input {
        o.line(&format!("v.extreme_bg_color = {};", color(c)));
    }
    if let Some(c) = theme.text_color {
        o.line(&format!("v.override_text_color = Some({});", color(c)));
    }
    o.line(&format!("let radius = radius({});", fl(theme.rounding)));
    o.open("for state in [");
    o.line("&mut v.widgets.noninteractive,");
    o.line("&mut v.widgets.inactive,");
    o.line("&mut v.widgets.hovered,");
    o.line("&mut v.widgets.active,");
    o.line("&mut v.widgets.open,");
    o.close("] {");
    o.indent();
    o.line("state.corner_radius = radius;");
    o.close("}");
    o.line("v.window_corner_radius = radius;");
    o.line("v.menu_corner_radius = radius;");
    o.line(&format!(
        "style.spacing.item_spacing = egui::vec2({0}, {0});",
        fl(theme.item_spacing)
    ));
    o.line(&format!(
        "style.spacing.button_padding = egui::vec2({}, {});",
        fl(theme.button_padding[0]),
        fl(theme.button_padding[1])
    ));
    o.line(&format!(
        "let text = {};",
        family(&text_font, "Proportional")
    ));
    o.line(&format!("let code = {};", family(&code_font, "Monospace")));
    o.open("for (name, size, family) in [");
    o.line(&format!(
        "(egui::TextStyle::Body, {}, text.clone()),",
        fl(t.body)
    ));
    o.line(&format!(
        "(egui::TextStyle::Heading, {}, text.clone()),",
        fl(t.heading)
    ));
    o.line(&format!(
        "(egui::TextStyle::Button, {}, text.clone()),",
        fl(t.button)
    ));
    o.line(&format!("(egui::TextStyle::Small, {}, text),", fl(t.small)));
    o.line(&format!(
        "(egui::TextStyle::Monospace, {}, code),",
        fl(t.monospace)
    ));
    o.close("] {");
    o.indent();
    o.line("style.text_styles.insert(name, egui::FontId::new(size, family));");
    o.close("}");
    o.line("style");
    o.close("}");
    o.line("");

    Emitted {
        code: o.text,
        fonts,
    }
}
