//! Turning nodes into egui widgets.
//!
//! Each node is drawn inside a few wrappers, outermost first: its margin, its alignment in a
//! vertical parent, and its size. What is inside them is the widget itself ([`leaf`]) or a layout
//! ([`container`]).

use std::collections::{HashMap, HashSet};

use angland_model::{
    Align, Condition, Document, Flow, Gate, Layout, Node, NodeId, PanelSide, Sides, Size, Test,
    TextRole, ValueKind, Widget,
};
use egui::{Color32, Frame, Margin, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

use crate::state::State;

mod container;
mod derived;
mod gate;
mod leaf;
#[cfg(test)]
mod tests;
mod wrap;

use container::*;
use derived::*;
use gate::*;
use leaf::*;
use wrap::*;

/// How [`show`] draws.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// In the designer, the widget that is selected. A tabs widget shows the page it is on, so
    /// that it can be seen and edited.
    pub reveal: Option<NodeId>,
    /// Draw for editing: outline layouts, give empty ones some room and keep collapsing headers
    /// open, so that each is something to aim at. Sizes stay as they will be.
    pub design: bool,
    /// Draw dark or light whatever the document's theme says (to see how a design looks both
    /// ways). Colours the theme sets itself stay.
    pub base: Option<angland_model::Base>,
    /// In the designer, draw this component's own tree instead of the design: the component is
    /// being edited. (Uses inside it are put in as usual.)
    pub component: Option<angland_model::ComponentId>,
}

/// Draws the document into `ui`. Widgets take their values from `state` and write them back;
/// clicked buttons add their action name to [`State::fired`].
///
/// The document's theme applies to what is drawn here and nothing else.
pub fn show(ui: &mut Ui, doc: &Document, state: &mut State, options: Options) {
    state.rects.clear();
    crate::theme::ensure_fonts(ui.ctx(), &doc.theme);
    // The pictures of image widgets (egui reads them from bytes, with its loaders installed) and
    // what each binding keeps: worked out when the document changes, not every frame.
    egui_extras::install_image_loaders(ui.ctx());
    let drawn = derived(ui.ctx(), doc);
    let style = std::sync::Arc::new(crate::theme::style_with_base(
        ui.ctx(),
        &doc.theme,
        options.base.unwrap_or(doc.theme.base),
    ));
    ui.scope(|ui| {
        ui.set_style(style.clone());
        // The ground, under everything and across the whole visible area.
        ui.painter()
            .rect_filled(ui.clip_rect(), 0.0, style.visuals.panel_fill);
        let top = Around {
            flow: Flow::Column,
            cross: Align::Auto,
            id: u64::MAX,
        };
        // A component being edited is drawn instead of the design.
        let editing = options.component.and_then(|c| doc.expanded_component(c));
        node(
            ui,
            editing.as_ref().unwrap_or(&drawn.root),
            state,
            options,
            top,
        );
    });
}

/// A node's width and height as they apply here.
#[derive(Clone, Copy)]
struct Fit {
    width: Size,
    height: Size,
}

/// What a node's parent is to it: which way it runs, what it asks of children that don't ask for
/// anything themselves, and who it is (rows remember their height under it).
#[derive(Clone, Copy)]
struct Around {
    flow: Flow,
    /// Where a child sits across, unless it has an Align of its own. `Auto`: as egui does it.
    cross: Align,
    id: u64,
}

/// Draws a node, and says what space it took up, margins included. A node that is hidden takes
/// none, and one that is turned off is drawn greyed and does nothing. (In the designer both are
/// drawn, dimmed, so they can still be selected.)
fn node(ui: &mut Ui, n: &Node, state: &mut State, options: Options, around: Around) -> Rect {
    if n.widget.is_floating() || (n.visible.is_default() && n.enabled.is_default()) {
        return node_drawn(ui, n, state, options, around);
    }
    let visible = gate_holds(&n.visible, ui.ctx(), state);
    let enabled = gate_holds(&n.enabled, ui.ctx(), state);
    if options.design {
        if visible && enabled {
            return node_drawn(ui, n, state, options, around);
        }
        return ui
            .scope(|ui| {
                ui.set_opacity(0.4);
                node_drawn(ui, n, state, options, around)
            })
            .inner;
    }
    if !visible {
        return Rect::NOTHING;
    }
    if !enabled {
        return ui
            .add_enabled_ui(false, |ui| node_drawn(ui, n, state, options, around))
            .inner;
    }
    node_drawn(ui, n, state, options, around)
}

/// Draws a node as it is, the conditions having been seen to.
fn node_drawn(ui: &mut Ui, n: &Node, state: &mut State, options: Options, around: Around) -> Rect {
    if n.widget.is_floating() && !options.design {
        // Over the rest, not in the layout: the place it was put in only says where it is in the
        // tree.
        floating(ui, n, state, options);
        return Rect::NOTHING;
    }
    let parent = around.flow;
    let l = n.layout;
    let align = if l.align.is_auto() {
        around.cross
    } else {
        l.align
    };
    // A grid's cells are as wide as their widest, so "the room that is left" means nothing there.
    let neutral = |size: Size| {
        if parent == Flow::Grid && size == Size::Fill {
            Size::Natural
        } else {
            size
        }
    };
    let fit = Fit {
        width: neutral(l.width),
        height: neutral(l.height),
    };
    let (outer, rect) = margined(ui, &l, |ui| {
        aligned(ui, n, around, align, |ui| {
            styled(ui, n, |ui| {
                if n.widget.is_container() {
                    container(ui, n, state, options, fit)
                } else {
                    sized_leaf(ui, n, state, options, fit, parent)
                }
            })
        })
    });
    // What is cut off by a scroll area can't be pointed at, so it is not a place either, nor is
    // what is inside a use: it can only be pointed at as the use.
    if !n.id.is_inside_use() {
        state.record(n.id, rect.intersect(ui.clip_rect()));
    }
    outer
}

/// Draws a node in its own style: what it sets passes down to what is inside it, and for a widget
/// with a body of its own (not a layout, which paints a frame) its fill and border too.
fn styled(ui: &mut Ui, n: &Node, body: impl FnOnce(&mut Ui) -> Rect) -> Rect {
    if n.style.is_default() {
        return body(ui);
    }
    ui.scope(|ui| {
        let mut style = (**ui.style()).clone();
        crate::look::apply_inherited(&mut style, &n.style);
        if !n.widget.is_container() {
            crate::look::apply_body(&mut style, &n.style);
        }
        ui.set_style(style);
        body(ui)
    })
    .inner
}
