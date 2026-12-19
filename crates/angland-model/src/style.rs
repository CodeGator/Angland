//! Per-widget looks, laid over the document's theme.

use serde::{Deserialize, Serialize};

use crate::theme::Rgb;
use crate::widget::Kind;

/// An outline.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Border {
    /// Its color.
    pub color: Rgb,
    /// Its thickness, in points.
    pub width: f32,
}

/// What a node changes about the theme, for itself and (for some things) for what is inside it.
///
/// Everything is optional: `None` means the theme's, or what the container around it set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Style {
    /// The color of text. Passes down to everything inside a layout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_color: Option<Rgb>,
    /// The size of body text, in points; other text keeps its proportion to it. Passes down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_size: Option<f32>,
    /// How round corners are. Passes down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounding: Option<f32>,
    /// The color behind the widget. Only the widget itself, not what is inside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Rgb>,
    /// An outline round the widget. Only the widget itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<Border>,
}

impl Style {
    /// The thickest border, in points.
    pub const BORDER_MAX: f32 = 16.0;
    /// The most rounded a corner can be, in points.
    pub const ROUNDING_MAX: f32 = 32.0;

    /// Whether nothing is set, which isn't worth writing to a file.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Brings numbers within what can be drawn, as a hand-edited file may not; drops what is
    /// not a number at all.
    pub fn clamp(&mut self) {
        let (lo, hi) = crate::Theme::TEXT_RANGE;
        self.text_size = self
            .text_size
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(lo, hi));
        self.rounding = self
            .rounding
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.0, Self::ROUNDING_MAX));
        self.border = self.border.filter(|b| b.width.is_finite()).map(|b| Border {
            width: b.width.clamp(0.0, Self::BORDER_MAX),
            ..b
        });
    }
}

impl Kind {
    /// Whether a fill and a border show on this kind: it has a body of its own to color.
    #[must_use]
    pub fn has_body(self) -> bool {
        self.is_container()
            || matches!(
                self,
                Kind::Button
                    | Kind::TextEdit
                    | Kind::Checkbox
                    | Kind::Slider
                    | Kind::DragValue
                    | Kind::ComboBox
                    | Kind::ProgressBar
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_style_is_default() {
        assert!(Style::default().is_default());
        let s = Style {
            fill: Some(Rgb::new(1, 2, 3)),
            ..Style::default()
        };
        assert!(!s.is_default());
    }

    #[test]
    fn wild_numbers_are_tamed() {
        let mut s = Style {
            text_size: Some(f32::NAN),
            rounding: Some(1.0e9),
            border: Some(Border {
                color: Rgb::new(0, 0, 0),
                width: -4.0,
            }),
            ..Style::default()
        };
        s.clamp();
        assert_eq!(s.text_size, None);
        assert_eq!(s.rounding, Some(Style::ROUNDING_MAX));
        assert_eq!(s.border.unwrap().width, 0.0);
    }

    #[test]
    fn only_widgets_with_a_body_take_a_fill() {
        assert!(Kind::Button.has_body() && Kind::Group.has_body() && Kind::TextEdit.has_body());
        assert!(!Kind::Label.has_body() && !Kind::Spacer.has_body());
    }
}
