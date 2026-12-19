//! A node's own style, put over the style it is drawn in.
//!
//! egui styles already pass down into whatever is drawn inside a scope, so text color, text size
//! and rounding reach a layout's children without any bookkeeping here. A fill and a border are
//! for the widget itself: a layout paints them as a frame, other widgets take them as the colors
//! of their body.

use angland_model::{Rgb, Style as NodeStyle};
use egui::{Color32, CornerRadius, Stroke, Style};

fn color(rgb: Rgb) -> Color32 {
    let [r, g, b] = rgb.0;
    Color32::from_rgb(r, g, b)
}

/// The corner radius a number of points means.
pub(crate) fn radius(points: f32) -> CornerRadius {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to 0..=32
    CornerRadius::same(points.round().clamp(0.0, 32.0) as u8)
}

/// What a node sets that passes down, put over `style`.
pub(crate) fn apply_inherited(style: &mut Style, s: &NodeStyle) {
    if let Some(c) = s.text_color {
        let c = color(c);
        style.visuals.override_text_color = Some(c);
        style.visuals.hyperlink_color = c;
    }
    if let Some(size) = s.text_size {
        // Body text takes the size; every other kind keeps its proportion to it.
        let body = style
            .text_styles
            .get(&egui::TextStyle::Body)
            .map_or(14.0, |f| f.size)
            .max(1.0);
        let ratio = size / body;
        for font in style.text_styles.values_mut() {
            font.size = (font.size * ratio).clamp(1.0, 400.0);
        }
    }
    if let Some(r) = s.rounding {
        let r = radius(r);
        let w = &mut style.visuals.widgets;
        for state in [
            &mut w.noninteractive,
            &mut w.inactive,
            &mut w.hovered,
            &mut w.active,
            &mut w.open,
        ] {
            state.corner_radius = r;
        }
    }
}

/// What a widget with a body of its own takes from a node's fill and border.
pub(crate) fn apply_body(style: &mut Style, s: &NodeStyle) {
    if let Some(fill) = s.fill {
        let fill = color(fill);
        let text = style.visuals.text_color();
        let hover = fill.lerp_to_gamma(text, 0.12);
        let press = fill.lerp_to_gamma(text, 0.22);
        // Buttons use the weak fill, boxes and bars the strong one; the extreme one is the inside
        // of text boxes, sliders' rails and progress bars.
        let w = &mut style.visuals.widgets;
        for (state, c) in [
            (&mut w.inactive, fill),
            (&mut w.hovered, hover),
            (&mut w.active, press),
            (&mut w.open, hover),
        ] {
            state.bg_fill = c;
            state.weak_bg_fill = c;
        }
        style.visuals.extreme_bg_color = fill;
    }
    if let Some(b) = s.border {
        let stroke = Stroke::new(b.width, color(b.color));
        let w = &mut style.visuals.widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            state.bg_stroke = stroke;
        }
    }
}

/// The frame a layout draws behind and round itself: its fill, its border and its corners.
pub(crate) fn frame_for(style: &Style, s: &NodeStyle) -> egui::Frame {
    let rounding = style.visuals.widgets.noninteractive.corner_radius;
    let mut frame = egui::Frame::NONE.corner_radius(rounding);
    if let Some(fill) = s.fill {
        frame = frame.fill(color(fill));
    }
    if let Some(b) = s.border {
        frame = frame.stroke(Stroke::new(b.width, color(b.color)));
    }
    frame
}

#[cfg(test)]
mod tests {
    use angland_model::Border;

    use super::*;

    fn base() -> Style {
        let mut s = Style::default();
        for (style, size) in [
            (egui::TextStyle::Body, 14.0),
            (egui::TextStyle::Heading, 28.0),
            (egui::TextStyle::Small, 7.0),
        ] {
            s.text_styles
                .insert(style, egui::FontId::proportional(size));
        }
        s
    }

    #[test]
    fn text_size_scales_every_kind_of_text_together() {
        let mut s = base();
        apply_inherited(
            &mut s,
            &NodeStyle {
                text_size: Some(28.0),
                ..NodeStyle::default()
            },
        );
        assert_eq!(s.text_styles[&egui::TextStyle::Body].size, 28.0);
        assert_eq!(s.text_styles[&egui::TextStyle::Heading].size, 56.0);
        assert_eq!(s.text_styles[&egui::TextStyle::Small].size, 14.0);
    }

    #[test]
    fn a_nested_size_is_taken_from_what_the_container_set() {
        let mut s = base();
        let size = |v| NodeStyle {
            text_size: Some(v),
            ..NodeStyle::default()
        };
        apply_inherited(&mut s, &size(28.0));
        apply_inherited(&mut s, &size(7.0));
        assert_eq!(s.text_styles[&egui::TextStyle::Body].size, 7.0);
        assert_eq!(s.text_styles[&egui::TextStyle::Heading].size, 14.0);
    }

    #[test]
    fn color_and_rounding_are_set_and_a_fill_stays_off_text() {
        let mut s = base();
        let st = NodeStyle {
            text_color: Some(Rgb::new(9, 8, 7)),
            rounding: Some(12.0),
            fill: Some(Rgb::new(1, 2, 3)),
            ..NodeStyle::default()
        };
        apply_inherited(&mut s, &st);
        assert_eq!(
            s.visuals.override_text_color,
            Some(Color32::from_rgb(9, 8, 7))
        );
        assert_eq!(
            s.visuals.widgets.hovered.corner_radius,
            CornerRadius::same(12)
        );
        assert_ne!(
            s.visuals.widgets.inactive.weak_bg_fill,
            Color32::from_rgb(1, 2, 3)
        );
        apply_body(&mut s, &st);
        assert_eq!(
            s.visuals.widgets.inactive.weak_bg_fill,
            Color32::from_rgb(1, 2, 3)
        );
        assert_ne!(
            s.visuals.widgets.hovered.weak_bg_fill,
            Color32::from_rgb(1, 2, 3)
        );
    }

    #[test]
    fn a_border_goes_on_every_state_of_the_body() {
        let mut s = base();
        apply_body(
            &mut s,
            &NodeStyle {
                border: Some(Border {
                    color: Rgb::new(255, 0, 0),
                    width: 3.0,
                }),
                ..NodeStyle::default()
            },
        );
        for stroke in [
            s.visuals.widgets.inactive.bg_stroke,
            s.visuals.widgets.hovered.bg_stroke,
            s.visuals.widgets.active.bg_stroke,
        ] {
            assert_eq!(stroke, Stroke::new(3.0, Color32::from_rgb(255, 0, 0)));
        }
    }
}
