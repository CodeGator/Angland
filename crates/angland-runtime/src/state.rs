//! What the runtime remembers between frames.

use std::collections::HashMap;

use angland_model::{Node, NodeId, Widget};
use egui::{Pos2, Rect};

/// The values the user has typed or ticked, by binding name.
#[derive(Clone, Debug, Default)]
pub struct Values {
    /// Text boxes.
    pub text: HashMap<String, String>,
    /// Check boxes.
    pub flags: HashMap<String, bool>,
    /// Sliders, drag values and progress bars.
    pub numbers: HashMap<String, f64>,
    /// Colour pickers, as red, green and blue.
    pub colors: HashMap<String, [u8; 3]>,
    /// Combo boxes and radio groups: the number of the chosen item.
    pub choices: HashMap<String, usize>,
}

/// Everything [`show`](crate::show) keeps: values going in, and what happened coming out.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// The values of bound and unbound widgets.
    pub values: Values,
    /// The actions raised since they were last taken, in order (button `action` names).
    pub fired: Vec<String>,
    /// Where each widget was drawn on the last frame. Children come before their parent.
    pub(crate) rects: Vec<(NodeId, Rect)>,
}

impl State {
    /// The screen rectangle a widget was drawn in on the last frame.
    #[must_use]
    pub fn rect_of(&self, id: NodeId) -> Option<Rect> {
        self.rects.iter().find(|(i, _)| *i == id).map(|(_, r)| *r)
    }

    /// The innermost widget drawn under `pos` on the last frame.
    #[must_use]
    pub fn node_at(&self, pos: Pos2) -> Option<NodeId> {
        self.smallest(pos, |_| true)
    }

    /// The innermost widget under `pos` that satisfies `keep`.
    pub(crate) fn smallest(&self, pos: Pos2, keep: impl Fn(NodeId) -> bool) -> Option<NodeId> {
        let mut best: Option<(NodeId, f32)> = None;
        for (id, rect) in &self.rects {
            if rect.contains(pos) && keep(*id) {
                let area = rect.area();
                // `<`, not `<=`: on a tie the earlier entry is the child.
                if best.is_none_or(|(_, a)| area < a) {
                    best = Some((*id, area));
                }
            }
        }
        best.map(|(id, _)| id)
    }

    /// Records a widget's place; used by the renderer.
    pub(crate) fn record(&mut self, id: NodeId, rect: Rect) {
        self.rects.push((id, rect));
    }

    /// The key a widget's value is kept under: its binding, or one made from its id.
    pub(crate) fn key(node: &Node) -> String {
        let binding = Widget::binding(&node.widget).unwrap_or("");
        if binding.is_empty() {
            format!("#{}", node.id.0)
        } else {
            binding.to_owned()
        }
    }

    /// Builds a state with rectangles you choose, for tests of the designer's geometry.
    #[doc(hidden)]
    #[must_use]
    pub fn with_rects(rects: Vec<(NodeId, Rect)>) -> Self {
        Self {
            rects,
            ..Self::default()
        }
    }
}
