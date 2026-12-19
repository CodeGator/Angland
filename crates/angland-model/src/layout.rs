//! How a widget is sized and placed in its parent: separate from what the widget is.

use serde::{Deserialize, Serialize};

use crate::widget::Kind;

/// How big a widget is along one direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Size {
    /// As big as its contents.
    #[default]
    Natural,
    /// This many points, margins and padding not counted.
    Fixed(f32),
    /// All the room that is left in the parent in that direction. In a grid, and where the parent
    /// has no known size in that direction, it is the natural size.
    Fill,
}

impl Size {
    /// The largest size a fixed value may have, in points.
    pub const MAX_FIXED: f32 = 4096.0;

    /// Whether this is the starting size.
    #[must_use]
    pub fn is_natural(&self) -> bool {
        *self == Size::Natural
    }

    /// The name shown to the user.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Size::Natural => "Natural",
            Size::Fixed(_) => "Fixed",
            Size::Fill => "Fill",
        }
    }

    /// The same kind of size changed to `other`'s kind, keeping a fixed value if there was one.
    #[must_use]
    pub fn with_kind_of(self, other: Size) -> Size {
        match (self, other) {
            (Size::Fixed(v), Size::Fixed(_)) => Size::Fixed(v),
            (_, Size::Fixed(_)) => Size::Fixed(100.0),
            (_, other) => other,
        }
    }
}

/// Where a widget sits across the width of a vertical parent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    /// What the parent does by default: the left.
    #[default]
    Auto,
    /// Against the left edge.
    Start,
    /// In the middle.
    Center,
    /// Against the right edge.
    End,
}

impl Align {
    /// Every choice, in the order the inspector lists them.
    pub const ALL: [Align; 4] = [Align::Auto, Align::Start, Align::Center, Align::End];

    /// Whether this is the starting choice.
    #[must_use]
    pub fn is_auto(&self) -> bool {
        *self == Align::Auto
    }

    /// The name shown to the user.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Align::Auto => "Auto",
            Align::Start => "Left",
            Align::Center => "Center",
            Align::End => "Right",
        }
    }

    /// The name shown to the user for a direction: left, centre and right along the horizontal,
    /// top, middle and bottom along the vertical.
    #[must_use]
    pub fn name_on(self, horizontal: bool) -> &'static str {
        match (self, horizontal) {
            (Align::Start, false) => "Top",
            (Align::Center, false) => "Middle",
            (Align::End, false) => "Bottom",
            _ => self.name(),
        }
    }
}

/// How a layout places what is inside it.
///
/// Both use [`Align`]: `Auto` and `Start` are the beginning of the direction (left, top), `Center`
/// the middle and `End` the far side (right, bottom).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Content {
    /// The way the layout runs (across a row, down a column): where the children sit as a group.
    /// It needs room to show: the layout must be Fixed or Fill along that direction.
    #[serde(default, skip_serializing_if = "Align::is_auto")]
    pub along: Align,
    /// The other way: where each child sits, unless it has an Align of its own. Auto is egui's own
    /// way: the left in a column, the top in a row.
    #[serde(default, skip_serializing_if = "Align::is_auto")]
    pub across: Align,
}

impl Content {
    /// Whether nothing is set, which isn't worth writing to a file.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// A distance on each side, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sides {
    /// On the left.
    pub left: f32,
    /// At the top.
    pub top: f32,
    /// On the right.
    pub right: f32,
    /// At the bottom.
    pub bottom: f32,
}

impl Sides {
    /// The largest a side may be, in points.
    pub const MAX: f32 = 120.0;

    /// The same distance on all four sides.
    #[must_use]
    pub fn all(v: f32) -> Self {
        Self {
            left: v,
            top: v,
            right: v,
            bottom: v,
        }
    }

    /// Whether every side is nothing.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        *self == Self::default()
    }
}

/// Size, placement and spacing of one widget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// Across.
    #[serde(default, skip_serializing_if = "Size::is_natural")]
    pub width: Size,
    /// Down.
    #[serde(default, skip_serializing_if = "Size::is_natural")]
    pub height: Size,
    /// Where it sits across its parent (left, middle, right in a column; top, middle, bottom in a
    /// row). Auto follows the parent's `content.across`.
    #[serde(default, skip_serializing_if = "Align::is_auto")]
    pub align: Align,
    /// Space outside the widget.
    #[serde(default, skip_serializing_if = "Sides::is_zero")]
    pub margin: Sides,
    /// Space between a layout's edge and what is inside it. Only layouts use it.
    #[serde(default, skip_serializing_if = "Sides::is_zero")]
    pub padding: Sides,
    /// Where a layout puts what is inside it. Only rows, columns and groups use it.
    #[serde(default, skip_serializing_if = "Content::is_default")]
    pub content: Content,
}

impl Layout {
    /// The layout a new widget of `kind` starts with. A scroll area has to be given a height, or
    /// it would just grow and never scroll.
    #[must_use]
    pub fn starting(kind: Kind) -> Self {
        match kind {
            Kind::ScrollArea => Self {
                height: Size::Fixed(200.0),
                ..Self::default()
            },
            _ => Self::default(),
        }
    }

    /// Whether this is the starting layout, which isn't worth writing to a file.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Brings every number within what can be drawn, as a hand-edited file may not.
    pub fn clamp(&mut self) {
        for size in [&mut self.width, &mut self.height] {
            if let Size::Fixed(v) = size {
                *v = if v.is_finite() {
                    v.clamp(1.0, Size::MAX_FIXED)
                } else {
                    100.0
                };
            }
        }
        for sides in [&mut self.margin, &mut self.padding] {
            for side in [
                &mut sides.left,
                &mut sides.top,
                &mut sides.right,
                &mut sides.bottom,
            ] {
                *side = if side.is_finite() {
                    side.clamp(0.0, Sides::MAX)
                } else {
                    0.0
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_alignment_is_written_only_when_set() {
        assert!(Content::default().is_default());
        let mut l = Layout::default();
        l.content.along = Align::Center;
        assert!(!l.is_default());
        let text = ron::to_string(&l).unwrap();
        assert!(text.contains("along"), "{text}");
        assert!(!text.contains("across"), "{text}");
        let back: Layout = ron::from_str(&text).unwrap();
        assert_eq!(back, l);
    }

    #[test]
    fn the_starting_layout_is_default() {
        assert!(Layout::default().is_default());
        let mut l = Layout::default();
        l.margin.top = 4.0;
        assert!(!l.is_default());
    }

    #[test]
    fn clamping_tames_a_hand_edited_file() {
        let mut l = Layout {
            width: Size::Fixed(f32::NAN),
            height: Size::Fixed(1.0e9),
            margin: Sides::all(-5.0),
            padding: Sides::all(1.0e9),
            ..Layout::default()
        };
        l.clamp();
        assert_eq!(l.width, Size::Fixed(100.0));
        assert_eq!(l.height, Size::Fixed(Size::MAX_FIXED));
        assert_eq!(l.margin, Sides::default());
        assert_eq!(l.padding, Sides::all(Sides::MAX));
    }

    #[test]
    fn changing_the_kind_of_size_keeps_a_fixed_value() {
        assert_eq!(
            Size::Fixed(40.0).with_kind_of(Size::Fixed(0.0)),
            Size::Fixed(40.0)
        );
        assert_eq!(
            Size::Natural.with_kind_of(Size::Fixed(0.0)),
            Size::Fixed(100.0)
        );
        assert_eq!(Size::Fixed(40.0).with_kind_of(Size::Fill), Size::Fill);
    }
}
