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
    derived(ui.ctx(), doc);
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
        node(ui, &doc.root, state, options, top);
    });
}

/// What is worked out from a document, and kept while the document stays as it is.
struct Derived {
    /// The document this was worked out from.
    doc: Document,
    /// The pictures of image widgets.
    pictures: Vec<Picture>,
    /// What each binding keeps and starts as, for the conditions that test them.
    bound: HashMap<String, Bound>,
}

/// A picture kept in the document, and the name egui knows it by.
struct Picture {
    name: String,
    data: std::sync::Arc<[u8]>,
    /// Made from what the picture is, so that a changed picture is a new one to egui, and one
    /// that is gone can be forgotten.
    uri: String,
}

fn derived_id() -> egui::Id {
    egui::Id::new("angland-derived")
}

/// The [`Derived`] for `doc`, made again only if the document is not the one it was made from.
fn derived(ctx: &egui::Context, doc: &Document) -> std::sync::Arc<Derived> {
    use std::hash::{Hash, Hasher};

    let old: Option<std::sync::Arc<Derived>> = ctx.data(|d| d.get_temp(derived_id()));
    if let Some(old) = &old
        && old.doc == *doc
    {
        return std::sync::Arc::clone(old);
    }
    let pictures: Vec<Picture> = doc
        .images
        .iter()
        .map(|i| {
            let mut hasher = std::hash::DefaultHasher::new();
            i.data.hash(&mut hasher);
            Picture {
                name: i.name.clone(),
                data: i.data.clone(),
                uri: format!("bytes://angland/{}/{:016x}", i.name, hasher.finish()),
            }
        })
        .collect();
    // egui keeps every picture it was given until told to let it go.
    for gone in old.iter().flat_map(|o| &o.pictures) {
        if !pictures.iter().any(|p| p.uri == gone.uri) {
            ctx.forget_image(&gone.uri);
        }
    }
    let mut bound: HashMap<String, Bound> = HashMap::new();
    let mut add = |n: &Node| {
        if let (Some(binding), Some(kind)) = (n.widget.binding(), n.widget.value_kind())
            && !binding.trim().is_empty()
        {
            bound
                .entry(binding.trim().to_owned())
                .or_insert_with(|| Bound {
                    key: binding.to_owned(),
                    kind,
                    start: start_of(n),
                });
        }
    };
    doc.walk_outside_rows(|n| {
        add(n);
        // Each drawn row has values of its own, under names made from its place in the list.
        if let Widget::Repeat { rows, .. } = &n.widget {
            for i in 0..(*rows).max(1) {
                for child in &row_copy(n, i).children {
                    child.walk(&mut |inner| add(inner));
                }
            }
        }
    });
    let made = std::sync::Arc::new(Derived {
        doc: doc.clone(),
        pictures,
        bound,
    });
    ctx.data_mut(|d| d.insert_temp(derived_id(), std::sync::Arc::clone(&made)));
    made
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

/// The rows of a Repeat as the Repeat's `i`th row has them: the same widgets, each bound to the
/// `i`th element's field (`todos[2].done`), so that rows keep values of their own, and conditions
/// that mean a field of the row say so too.
fn row_copy(n: &Node, i: usize) -> Node {
    fn rewrite(n: &mut Node, list: &str, i: usize, mine: &HashSet<String>) {
        let id = n.id.0;
        if let Some(binding) = n.widget.binding_mut() {
            let name = binding.trim();
            *binding = if name.is_empty() {
                format!("{list}[{i}]#{id}")
            } else {
                format!("{list}[{i}].{name}")
            };
        }
        for gate in [&mut n.visible, &mut n.enabled] {
            if let Gate::When(c) = gate
                && mine.contains(c.binding.trim())
            {
                c.binding = format!("{list}[{i}].{}", c.binding.trim());
            }
        }
        for child in &mut n.children {
            rewrite(child, list, i, mine);
        }
    }
    let Widget::Repeat { list, .. } = &n.widget else {
        return n.clone();
    };
    let list = list.trim().to_owned();
    let mut mine = HashSet::new();
    for child in &n.children {
        child.walk(&mut |inner| {
            if let Some(b) = inner.widget.binding()
                && !b.trim().is_empty()
            {
                mine.insert(b.trim().to_owned());
            }
        });
    }
    let mut copy = n.clone();
    for child in &mut copy.children {
        rewrite(child, &list, i, &mine);
    }
    copy
}

/// Whether the shortcut written as `text` was pressed this frame (and is used up, so that nothing
/// else answers to it). One that can't be read is never pressed.
fn shortcut_pressed(ui: &Ui, text: &str) -> bool {
    if text.trim().is_empty() {
        return false;
    }
    let Ok(shortcut) = angland_model::parse_shortcut(text) else {
        return false;
    };
    let Some(key) = egui::Key::ALL
        .iter()
        .find(|k| format!("{k:?}") == shortcut.key)
    else {
        return false;
    };
    let mut modifiers = egui::Modifiers::NONE;
    if shortcut.command {
        modifiers |= egui::Modifiers::COMMAND;
    }
    if shortcut.alt {
        modifiers |= egui::Modifiers::ALT;
    }
    if shortcut.shift {
        modifiers |= egui::Modifiers::SHIFT;
    }
    ui.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(modifiers, *key)))
}

/// A widget a condition can test: where its value is kept, what kind it is and what it starts as
/// (a flag as 0 or 1).
#[derive(Clone)]
struct Bound {
    key: String,
    kind: ValueKind,
    start: f64,
}

/// What a widget's value is before it has been drawn.
fn start_of(n: &Node) -> f64 {
    match &n.widget {
        Widget::Window { open, .. } | Widget::Modal { open, .. } => f64::from(u8::from(*open)),
        Widget::Slider {
            min, max, value, ..
        }
        | Widget::DragValue {
            min, max, value, ..
        } => {
            let (lo, hi) = limits(*min, *max);
            f64::from(*value).clamp(lo, hi)
        }
        Widget::ProgressBar { value, .. } => f64::from(*value).clamp(0.0, 1.0),
        Widget::ComboBox {
            options, selected, ..
        }
        | Widget::RadioGroup {
            options, selected, ..
        } => (*selected).min(options.len().saturating_sub(1)) as f64,
        Widget::Tabs { selected, .. } => (*selected).min(n.children.len().saturating_sub(1)) as f64,
        _ => 0.0,
    }
}

/// Whether a condition holds now. One that makes no sense (no such value, the wrong test for it)
/// holds, so that a mistake never hides anything.
#[allow(clippy::float_cmp)]
fn condition_holds(c: &Condition, ctx: &egui::Context, state: &State) -> bool {
    let bound = ctx
        .data(|d| d.get_temp::<std::sync::Arc<Derived>>(derived_id()))
        .and_then(|all| all.bound.get(c.binding.trim()).cloned());
    let Some(bound) = bound else {
        return true;
    };
    if c.check(Some(bound.kind)).is_err() {
        return true;
    }
    let values = &state.values;
    let number = match bound.kind {
        ValueKind::Number => values
            .numbers
            .get(&bound.key)
            .copied()
            .unwrap_or(bound.start),
        ValueKind::Choice => values
            .choices
            .get(&bound.key)
            .map_or(bound.start, |v| *v as f64),
        _ => 0.0,
    };
    let wanted = c.number().unwrap_or(0.0);
    match (bound.kind, c.test) {
        (ValueKind::Flag, test) => {
            let on = values
                .flags
                .get(&bound.key)
                .copied()
                .unwrap_or(bound.start != 0.0);
            on == (test == Test::Ticked)
        }
        (ValueKind::Text, test) => {
            let text = values.text.get(&bound.key).map_or("", String::as_str);
            match test {
                Test::Empty => text.is_empty(),
                Test::NotEmpty => !text.is_empty(),
                Test::Equals => text == c.value,
                _ => text != c.value,
            }
        }
        (_, Test::Equals) => number == wanted,
        (_, Test::NotEquals) => number != wanted,
        (_, Test::Greater) => number > wanted,
        _ => number < wanted,
    }
}

/// Whether a gate is open now.
fn gate_holds(gate: &Gate, ctx: &egui::Context, state: &State) -> bool {
    match gate {
        Gate::Always => true,
        Gate::Never => false,
        Gate::When(c) => condition_holds(c, ctx, state),
    }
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
    // What is cut off by a scroll area can't be pointed at, so it is not a place either.
    state.record(n.id, rect.intersect(ui.clip_rect()));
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

fn margin_of(sides: Sides) -> Margin {
    // Sides are kept within 0 to 120, so the conversion cannot wrap.
    #[allow(clippy::cast_possible_truncation)]
    let to_i8 = |v: f32| v.round().clamp(0.0, 127.0) as i8;
    Margin {
        left: to_i8(sides.left),
        right: to_i8(sides.right),
        top: to_i8(sides.top),
        bottom: to_i8(sides.bottom),
    }
}

/// Space outside the widget. Returns the rect with the margin and the rect without.
fn margined(ui: &mut Ui, l: &Layout, body: impl FnOnce(&mut Ui) -> Rect) -> (Rect, Rect) {
    if l.margin.is_zero() {
        let rect = body(ui);
        return (rect, rect);
    }
    let mut inner = Rect::NOTHING;
    let outer = Frame::NONE
        .outer_margin(margin_of(l.margin))
        .show(ui, |ui| inner = body(ui))
        .response
        .rect;
    (outer, inner)
}

/// Puts the widget across its parent: at the left, middle or right of a column, or at the top,
/// middle or bottom of a row.
///
/// egui has no way to centre what hasn't been drawn, so this goes by the widget's size on the
/// frame before (and a row's height); the first frame puts it at the start and asks for another.
fn aligned(
    ui: &mut Ui,
    n: &Node,
    around: Around,
    align: Align,
    body: impl FnOnce(&mut Ui) -> Rect,
) -> Rect {
    if !matches!(align, Align::Center | Align::End) {
        return body(ui);
    }
    match around.flow {
        Flow::Column => aligned_in_column(ui, n, align, body),
        Flow::Row => aligned_in_row(ui, n, around.id, align, body),
        Flow::Grid => body(ui),
    }
}

fn aligned_in_column(
    ui: &mut Ui,
    n: &Node,
    align: Align,
    body: impl FnOnce(&mut Ui) -> Rect,
) -> Rect {
    let key = egui::Id::new(("angland-width", n.id));
    let before: Option<f32> = ui.data(|d| d.get_temp(key));
    let room = ui.available_width();
    let offset = match (align, before) {
        (Align::Center, Some(w)) => (room - w) / 2.0,
        (Align::End, Some(w)) => room - w,
        _ => 0.0,
    }
    .max(0.0);
    let rect = ui
        .with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
            // No gap between the offset and the widget, but what is inside keeps its own.
            let gap = ui.spacing().item_spacing;
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(offset);
            ui.spacing_mut().item_spacing = gap;
            // Only the offset runs sideways: what is aligned lays itself out as it would anywhere.
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                // Wrap at the width of the whole column, not at what is left after the gap: a
                // widget that has just got wider (the real font arriving) would otherwise wrap,
                // measure the width it was given, and stay wrapped for ever.
                ui.set_max_width(room);
                body(ui)
            })
            .inner
        })
        .inner;
    if before.is_none_or(|w| (w - rect.width()).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(key, rect.width()));
        ui.ctx().request_repaint();
    }
    rect
}

fn aligned_in_row(
    ui: &mut Ui,
    n: &Node,
    row: u64,
    align: Align,
    body: impl FnOnce(&mut Ui) -> Rect,
) -> Rect {
    let key = egui::Id::new(("angland-height", n.id));
    let before: Option<f32> = ui.data(|d| d.get_temp(key));
    let row_height: Option<f32> =
        ui.data(|d| d.get_temp(egui::Id::new(("angland-row-height", row))));
    let offset = match (align, before, row_height) {
        (Align::Center, Some(h), Some(row)) => (row - h) / 2.0,
        (Align::End, Some(h), Some(row)) => row - h,
        _ => 0.0,
    }
    .max(0.0);
    let rect = ui
        .vertical(|ui| {
            ui.add_space(offset);
            body(ui)
        })
        .inner;
    if before.is_none_or(|h| (h - rect.height()).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(key, rect.height()));
        ui.ctx().request_repaint();
    }
    rect
}

/// The size a leaf is given along one direction, if it is given one.
fn extent(size: Size, room: f32) -> Option<f32> {
    match size {
        Size::Fixed(v) => Some(v),
        Size::Fill if room.is_finite() && room > 1.0 => Some(room),
        _ => None,
    }
}

/// A widget with nothing inside it, in the size it was asked for.
fn sized_leaf(
    ui: &mut Ui,
    n: &Node,
    state: &mut State,
    options: Options,
    fit: Fit,
    parent: Flow,
) -> Rect {
    let room = ui.available_size();
    let (w, h) = (extent(fit.width, room.x), extent(fit.height, room.y));
    if w.is_none() && h.is_none() {
        return leaf(ui, n, state, options, parent, None, None);
    }
    // A cell of the size, in which the widget stretches to fill whatever direction was set.
    let layout = egui::Layout::top_down(egui::Align::Min)
        .with_cross_justify(w.is_some())
        .with_main_justify(h.is_some());
    ui.allocate_ui_with_layout(
        vec2(w.unwrap_or(room.x), h.unwrap_or(room.y)),
        layout,
        |ui| {
            ui.set_min_size(vec2(w.unwrap_or(0.0), h.unwrap_or(0.0)));
            leaf(ui, n, state, options, parent, w, h)
        },
    )
    .inner
}

/// A widget with nothing inside it, and the tooltip it was given, which shows in the preview. (On
/// the canvas the pointer is for selecting.)
fn leaf(
    ui: &mut Ui,
    n: &Node,
    state: &mut State,
    options: Options,
    parent: Flow,
    w: Option<f32>,
    h: Option<f32>,
) -> Rect {
    let rect = leaf_body(ui, n, state, options, parent, w, h);
    if !n.tooltip.is_empty() && !options.design {
        // Over the widget, which still gets its own hovering and clicks.
        let id = ui.id().with(("angland-tooltip", n.id));
        ui.interact(rect, id, Sense::hover())
            .on_hover_text(n.tooltip.as_str());
    }
    rect
}

/// What the widget itself draws. `w` and `h` are the size it is to be, where one was set.
fn leaf_body(
    ui: &mut Ui,
    n: &Node,
    state: &mut State,
    options: Options,
    parent: Flow,
    w: Option<f32>,
    h: Option<f32>,
) -> Rect {
    let key = State::key(n);
    match &n.widget {
        Widget::Label { text, role, look } => {
            let style = match role {
                TextRole::Body => egui::TextStyle::Body,
                TextRole::Heading => egui::TextStyle::Heading,
                TextRole::Small => egui::TextStyle::Small,
                TextRole::Monospace => egui::TextStyle::Monospace,
            };
            let mut rich = egui::RichText::new(text.as_str()).text_style(style);
            if look.strong {
                rich = rich.strong();
            }
            if look.italic {
                rich = rich.italics();
            }
            if look.underline {
                rich = rich.underline();
            }
            if look.strikethrough {
                rich = rich.strikethrough();
            }
            ui.label(rich).rect
        }
        Widget::Button {
            text,
            action,
            shortcut,
        } => {
            let response = ui.button(text.as_str());
            // Only the running program answers to keys; the designer's canvas is for editing.
            let pressed = !options.design && ui.is_enabled() && shortcut_pressed(ui, shortcut);
            if (response.clicked() || pressed) && !action.is_empty() {
                state.fired.push(action.clone());
            }
            response.rect
        }
        Widget::TextEdit {
            hint, multiline, ..
        } => {
            let buffer = state.values.text.entry(key).or_default();
            let mut edit = if *multiline {
                egui::TextEdit::multiline(buffer)
            } else {
                egui::TextEdit::singleline(buffer)
            };
            if !hint.is_empty() {
                edit = edit.hint_text(hint.as_str());
            }
            if let Some(w) = w {
                edit = edit.desired_width(w);
            }
            if let Some(h) = h {
                edit = edit.min_size(vec2(0.0, h));
            }
            ui.add(edit).rect
        }
        Widget::Checkbox { text, .. } => {
            let flag = state.values.flags.entry(key).or_default();
            ui.checkbox(flag, text.as_str()).rect
        }
        Widget::Image { image } => {
            let found = ui
                .ctx()
                .data(|d| d.get_temp::<std::sync::Arc<Derived>>(derived_id()))
                .and_then(|all| {
                    all.pictures
                        .iter()
                        .find(|p| p.name == *image)
                        .map(|p| (p.uri.clone(), p.data.clone()))
                });
            match found {
                Some((uri, data)) => {
                    let picture = egui::Image::from_bytes(uri, egui::load::Bytes::from(data))
                        .max_size(vec2(w.unwrap_or(f32::INFINITY), h.unwrap_or(f32::INFINITY)));
                    ui.add(picture).rect
                }
                None => ui.weak("(no image)").rect,
            }
        }
        Widget::ColorPicker { value, .. } => {
            let rgb = state.values.colors.entry(key).or_insert(value.0);
            egui::color_picker::color_edit_button_srgb(ui, rgb).rect
        }
        Widget::Hyperlink { text, url } => {
            // Only web addresses are opened: a file from elsewhere shouldn't be able to point a
            // click at anything else.
            if url.starts_with("https://") || url.starts_with("http://") {
                ui.hyperlink_to(text.as_str(), url.as_str()).rect
            } else {
                ui.label(egui::RichText::new(text.as_str()).underline())
                    .on_hover_text("Not a web address")
                    .rect
            }
        }
        Widget::Slider {
            min,
            max,
            value,
            vertical,
            number,
            ..
        } => {
            let (lo, hi) = limits(*min, *max);
            let v = state
                .values
                .numbers
                .entry(key)
                .or_insert_with(|| f64::from(*value).clamp(lo, hi));
            let mut slider = egui::Slider::new(v, lo..=hi);
            if !number.is_float() {
                // What generated code with a whole-number type shows.
                slider = slider.integer();
            }
            if *vertical {
                slider = slider.vertical();
                if let Some(h) = h {
                    ui.spacing_mut().slider_width = (h - VALUE_BOX).max(20.0);
                }
            } else if let Some(w) = w {
                // The slider's own length, without the box that shows its number.
                ui.spacing_mut().slider_width = (w - VALUE_BOX).max(20.0);
            }
            ui.add(slider).rect
        }
        Widget::DragValue {
            min,
            max,
            value,
            speed,
            number,
            ..
        } => {
            let (lo, hi) = limits(*min, *max);
            let v = state
                .values
                .numbers
                .entry(key)
                .or_insert_with(|| f64::from(*value).clamp(lo, hi));
            let mut drag = egui::DragValue::new(v)
                .range(lo..=hi)
                .speed(f64::from(*speed));
            if !number.is_float() {
                drag = drag.fixed_decimals(0);
            }
            ui.add(drag).rect
        }
        Widget::ComboBox {
            options: items,
            selected,
            ..
        } => {
            let chosen = (*state.values.choices.entry(key).or_insert(*selected))
                .min(items.len().saturating_sub(1));
            let mut now = chosen;
            let mut combo = egui::ComboBox::from_id_salt(n.id.0)
                .selected_text(items.get(chosen).map_or("", String::as_str));
            if let Some(w) = w {
                combo = combo.width(w);
            }
            let response = combo.show_ui(ui, |ui| {
                for (i, item) in items.iter().enumerate() {
                    ui.selectable_value(&mut now, i, item.as_str());
                }
            });
            if now != chosen {
                state.values.choices.insert(State::key(n), now);
            }
            response.response.rect
        }
        Widget::RadioGroup {
            options: items,
            selected,
            horizontal,
            ..
        } => {
            let mut now = (*state.values.choices.entry(key.clone()).or_insert(*selected))
                .min(items.len().saturating_sub(1));
            let mut radios = |ui: &mut Ui| {
                for (i, item) in items.iter().enumerate() {
                    ui.radio_value(&mut now, i, item.as_str());
                }
            };
            let rect = if *horizontal {
                ui.horizontal(&mut radios).response.rect
            } else {
                ui.vertical(&mut radios).response.rect
            };
            state.values.choices.insert(key, now);
            rect
        }
        Widget::ProgressBar {
            value,
            show_percentage,
            ..
        } => {
            let v = *state
                .values
                .numbers
                .entry(key)
                .or_insert_with(|| f64::from(*value));
            #[allow(clippy::cast_possible_truncation)] // a fraction between 0 and 1
            let mut bar = egui::ProgressBar::new(v.clamp(0.0, 1.0) as f32);
            if *show_percentage {
                bar = bar.show_percentage();
            }
            if let Some(w) = w {
                bar = bar.desired_width(w);
            }
            if let Some(h) = h {
                bar = bar.desired_height(h);
            }
            ui.add(bar).rect
        }
        Widget::Spinner => {
            if options.design {
                // The real one redraws every frame, for ever: not worth it while editing.
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                ui.painter().circle_stroke(
                    rect.center(),
                    7.0,
                    Stroke::new(2.0, ui.visuals().text_color()),
                );
                rect
            } else {
                ui.add(egui::Spinner::new()).rect
            }
        }
        Widget::Separator { vertical } => {
            let separator = if *vertical {
                egui::Separator::default().vertical()
            } else {
                egui::Separator::default().horizontal()
            };
            ui.add(separator).rect
        }
        Widget::Spacer { size } if parent == Flow::Grid => {
            // egui can't add space in a grid, so the gap is a cell of its own.
            ui.allocate_exact_size(vec2(*size, *size), Sense::hover()).0
        }
        Widget::Spacer { size } => {
            let before = ui.next_widget_position();
            ui.add_space(*size);
            let after = ui.next_widget_position();
            // A gap has no widget to measure, so it is the ground the space covered.
            Rect::from_two_pos(before, after).expand(3.0)
        }
        Widget::Custom { function } => {
            // The program's own code draws this, which the designer can't run: a labelled box
            // where it goes, as big as it was asked to be.
            let size = vec2(w.unwrap_or(160.0), h.unwrap_or(80.0));
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let color = ui.visuals().weak_text_color();
            ui.painter().rect_stroke(
                rect.shrink(0.5),
                4.0,
                Stroke::new(1.0, color),
                egui::StrokeKind::Inside,
            );
            let name = if function.trim().is_empty() {
                "Custom"
            } else {
                function.trim()
            };
            ui.painter().with_clip_rect(rect).text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                name,
                egui::TextStyle::Small.resolve(ui.style()),
                color,
            );
            rect
        }
        _ => ui.label("?").rect,
    }
}

/// How much of a slider's width is taken by the box that shows its number, in points.
const VALUE_BOX: f32 = 60.0;

/// An ordered range that is never empty, whatever was typed.
fn limits(min: f32, max: f32) -> (f64, f64) {
    let (lo, hi) = (f64::from(min.min(max)), f64::from(min.max(max)));
    if hi > lo { (lo, hi) } else { (lo, lo + 1.0) }
}

/// What a row asks of its children across it: the layout's own setting, or the top if any child has
/// an Align of its own. `Auto` is egui's own row, which puts items at the top apart from centring
/// the ones of ordinary height; the rest are laid out from the top and moved down by what they ask.
fn row_cross(n: &Node) -> Align {
    let set = n.layout.content.across;
    if !set.is_auto() {
        set
    } else if n.children.iter().any(|c| !c.layout.align.is_auto()) {
        Align::Start
    } else {
        Align::Auto
    }
}

/// Draws a node's children, one after another, and says what space they took up together.
fn children(ui: &mut Ui, n: &Node, state: &mut State, options: Options) -> Rect {
    let flow = n.widget.flow().unwrap_or(Flow::Column);
    let columns = match n.widget {
        Widget::Grid { columns, .. } => Some(columns.max(1)),
        _ => None,
    };
    let cross = match flow {
        Flow::Row => row_cross(n),
        Flow::Column => n.layout.content.across,
        Flow::Grid => Align::Auto,
    };
    let around = Around {
        flow,
        cross,
        id: n.id.0,
    };
    let mut used = Rect::NOTHING;
    // Running, panels come first (they take their edge of what is left); in the designer they are
    // boxes in the list, in the order listed.
    let order: Vec<&Node> = if options.design {
        n.children.iter().collect()
    } else {
        n.drawn_in_order().collect()
    };
    for (i, child) in order.into_iter().enumerate() {
        used = used.union(node(ui, child, state, options, around));
        if let Some(columns) = columns
            && (i + 1) % columns == 0
        {
            ui.end_row();
        }
    }
    if options.design && n.children.is_empty() {
        // Room to aim at, and a hint of what the box is for.
        let (rect, _) = ui.allocate_exact_size(vec2(96.0, 28.0), Sense::hover());
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "drop here",
            egui::FontId::proportional(11.0),
            ui.visuals().weak_text_color(),
        );
    }
    used
}

/// The children of a row, column or group, placed as the layout's content settings say.
///
/// Placing them as a group along the layout needs to know how much room they take, which is only
/// known once they are drawn, so it goes by the frame before.
fn place_children(ui: &mut Ui, n: &Node, state: &mut State, options: Options, fit: Fit) {
    let flow = n.widget.flow().unwrap_or(Flow::Column);
    let along = n.layout.content.along;
    // Spare room only means something when the layout has a size of its own along its length.
    let sized = match flow {
        Flow::Row => matches!(fit.width, Size::Fixed(_) | Size::Fill),
        Flow::Column => matches!(fit.height, Size::Fixed(_) | Size::Fill),
        Flow::Grid => false,
    };
    let wants = sized && matches!(along, Align::Center | Align::End);
    let key = egui::Id::new(("angland-along", n.id));
    let before: Option<f32> = ui.data(|d| d.get_temp(key));
    if wants && let Some(used) = before {
        let room = if flow == Flow::Row {
            ui.available_width()
        } else {
            ui.available_height()
        };
        if room.is_finite() {
            let spare = (room - used).max(0.0);
            ui.add_space(if along == Align::Center {
                spare / 2.0
            } else {
                spare
            });
        }
    }
    let used = children(ui, n, state, options);
    if wants && used.is_positive() {
        let size = if flow == Flow::Row {
            used.width()
        } else {
            used.height()
        };
        if before.is_none_or(|b| (b - size).abs() > 0.5) {
            ui.data_mut(|d| d.insert_temp(key, size));
            ui.ctx().request_repaint();
        }
    }
    if flow == Flow::Row {
        // Children that sit in the middle or at the bottom of the row go by its height.
        let height = ui.min_rect().height();
        let row_key = egui::Id::new(("angland-row-height", n.id.0));
        let known: Option<f32> = ui.data(|d| d.get_temp(row_key));
        if known.is_none_or(|k| (k - height).abs() > 0.5) {
            ui.data_mut(|d| d.insert_temp(row_key, height));
            ui.ctx().request_repaint();
        }
    }
}

/// Sets the gap between a layout's children, unless it is left to the theme.
fn set_spacing(ui: &mut Ui, spacing: Option<f32>) {
    if let Some(s) = spacing {
        ui.spacing_mut().item_spacing = vec2(s, s);
    }
}

/// Gives a layout's inside the size it was asked for.
fn fit_inside(ui: &mut Ui, fit: Fit) {
    match fit.width {
        Size::Fixed(w) => ui.set_width(w),
        Size::Fill => ui.set_min_width(ui.available_width()),
        Size::Natural => {}
    }
    match fit.height {
        Size::Fixed(h) => ui.set_height(h),
        Size::Fill if ui.available_height().is_finite() => {
            ui.set_min_height(ui.available_height());
        }
        _ => {}
    }
}

/// A layout, with its padding.
fn container(ui: &mut Ui, n: &Node, state: &mut State, options: Options, fit: Fit) -> Rect {
    let padding = n.layout.padding;
    let painted = n.style.fill.is_some() || n.style.border.is_some();
    let rect = if padding.is_zero() && !painted {
        lay_out(ui, n, state, options, fit)
    } else {
        crate::look::frame_for(ui.style(), &n.style)
            .inner_margin(margin_of(padding))
            .show(ui, |ui| lay_out(ui, n, state, options, fit))
            .response
            .rect
    };
    if options.design {
        ui.painter().rect_stroke(
            rect,
            2.0,
            Stroke::new(1.0, Color32::from_gray(128).gamma_multiply(0.6)),
            StrokeKind::Inside,
        );
    }
    rect
}

/// A window or modal dialog, drawn over the rest while its flag is true.
fn floating(ui: &mut Ui, n: &Node, state: &mut State, options: Options) {
    if let Widget::Panel {
        side,
        size,
        resizable,
    } = &n.widget
    {
        let id = egui::Id::new(("angland-panel", n.id.0));
        let panel = match side {
            PanelSide::Top => egui::Panel::top(id),
            PanelSide::Bottom => egui::Panel::bottom(id),
            PanelSide::Left => egui::Panel::left(id),
            PanelSide::Right => egui::Panel::right(id),
        };
        let fit = Fit {
            width: Size::Natural,
            height: Size::Natural,
        };
        // egui takes a panel's default size as a width to wrap at, and then fits it to its
        // contents; a size that holds is the contents' smallest size, or an exact one.
        let frame = egui::Frame::side_top_panel(ui.style());
        let across = matches!(side, PanelSide::Left | PanelSide::Right);
        let inner = (*size - frame.total_margin().sum()[usize::from(!across)]).max(0.0);
        let panel = if *resizable {
            panel.default_size(*size).resizable(true)
        } else {
            panel.exact_size(*size).resizable(false)
        };
        let shown = panel.frame(frame).show(ui, |ui| {
            if across {
                ui.set_min_width(inner);
            } else {
                ui.set_min_height(inner);
            }
            ui.vertical(|ui| place_children(ui, n, state, options, fit));
        });
        state.record(n.id, shown.response.rect);
        return;
    }
    let key = State::key(n);
    let start = matches!(
        n.widget,
        Widget::Window { open: true, .. } | Widget::Modal { open: true, .. }
    );
    let mut open = *state.values.flags.entry(key.clone()).or_insert(start);
    if !open {
        return;
    }
    // The window is the context's, not this ui's, so it is given the document's look.
    let style = ui.style().clone();
    let fit = Fit {
        width: Size::Natural,
        height: Size::Natural,
    };
    // What is drawn over the rest is the context's, not this ui's (the title bar and the room
    // around the contents come from its style), so the context has the document's style for as
    // long as it takes to draw.
    let ctx = ui.ctx().clone();
    let before = ctx.global_style();
    ctx.set_global_style(style.clone());
    match &n.widget {
        Widget::Window { title, .. } => {
            egui::Window::new(title.as_str())
                .id(egui::Id::new(("angland-window", n.id.0)))
                .frame(egui::Frame::window(&style))
                .open(&mut open)
                .show(&ctx, |ui| {
                    ui.vertical(|ui| place_children(ui, n, state, options, fit));
                });
        }
        Widget::Modal { width, .. } => {
            let response = egui::Modal::new(egui::Id::new(("angland-modal", n.id.0)))
                .frame(egui::Frame::popup(&style))
                .show(&ctx, |ui| {
                    ui.set_width(width.clamp(80.0, 2000.0));
                    ui.vertical(|ui| place_children(ui, n, state, options, fit));
                });
            if response.should_close() {
                open = false;
            }
        }
        _ => {}
    }
    ctx.set_global_style(before);
    state.values.flags.insert(key, open);
}

/// The number of the page of `tabs` that is, or holds, the widget `id`.
fn page_holding(tabs: &Node, id: NodeId) -> Option<usize> {
    fn has(n: &Node, id: NodeId) -> bool {
        n.id == id || n.children.iter().any(|c| has(c, id))
    }
    tabs.children.iter().position(|page| has(page, id))
}

/// Each kind of layout draws itself its own way.
fn lay_out(ui: &mut Ui, n: &Node, state: &mut State, options: Options, fit: Fit) -> Rect {
    match &n.widget {
        Widget::Vertical { spacing } => {
            ui.vertical(|ui| {
                set_spacing(ui, *spacing);
                fit_inside(ui, fit);
                place_children(ui, n, state, options, fit);
            })
            .response
            .rect
        }
        Widget::Horizontal { spacing } => {
            let contents = |ui: &mut Ui| {
                set_spacing(ui, *spacing);
                fit_inside(ui, fit);
                place_children(ui, n, state, options, fit);
            };
            // A row that asks for something is laid out from the top, and each item is moved down
            // as far as it asks.
            if row_cross(n).is_auto() {
                ui.horizontal(contents).response.rect
            } else {
                ui.horizontal_top(contents).response.rect
            }
        }
        Widget::Group { spacing } => {
            // A group's children stack, whatever way the row or column it sits in runs.
            ui.group(|ui| {
                ui.vertical(|ui| {
                    set_spacing(ui, *spacing);
                    fit_inside(ui, fit);
                    place_children(ui, n, state, options, fit);
                })
            })
            .response
            .rect
        }
        Widget::Grid { spacing, .. } => {
            ui.scope(|ui| {
                fit_inside(ui, fit);
                let gap = spacing.unwrap_or(ui.spacing().item_spacing.x);
                egui::Grid::new(n.id.0)
                    .spacing([gap, gap])
                    .show(ui, |ui| children(ui, n, state, options));
            })
            .response
            .rect
        }
        Widget::Repeat { rows, spacing, .. } => {
            ui.vertical(|ui| {
                set_spacing(ui, *spacing);
                fit_inside(ui, fit);
                // Empty, one "drop here" is enough.
                let rows = if n.children.is_empty() {
                    1
                } else {
                    (*rows).max(1)
                };
                for i in 0..rows {
                    let copy = row_copy(n, i);
                    let before = state.rects.len();
                    ui.push_id(i, |ui| {
                        if i > 0 && options.design {
                            // The first row is the one to edit; the rest only show how it repeats.
                            ui.set_opacity(0.5);
                        }
                        children(ui, &copy, state, options);
                    });
                    if i > 0 {
                        // Only the first row can be pointed at, so a widget is one place.
                        state.rects.truncate(before);
                    }
                }
            })
            .response
            .rect
        }
        Widget::Collapsing { title, open } => {
            let mut header = egui::CollapsingHeader::new(title.as_str())
                .id_salt(n.id.0)
                .default_open(*open);
            if options.design {
                // Closed, its contents couldn't be pointed at.
                header = header.open(Some(true));
            }
            let response = header.show(ui, |ui| {
                fit_inside(ui, fit);
                children(ui, n, state, options);
            });
            match &response.body_response {
                Some(body) => response.header_response.rect.union(body.rect),
                None => response.header_response.rect,
            }
        }
        Widget::Window { .. } | Widget::Modal { .. } | Widget::Panel { .. } => {
            // Only in the designer: a box where it was put, to edit it in.
            let what = match &n.widget {
                Widget::Window { title, .. } => format!("Window: {title}"),
                Widget::Panel { side, .. } => format!("Panel: {}", side.name().to_lowercase()),
                _ => "Modal dialog".to_owned(),
            };
            ui.group(|ui| {
                ui.vertical(|ui| {
                    fit_inside(ui, fit);
                    ui.strong(what);
                    ui.separator();
                    place_children(ui, n, state, options, fit);
                })
            })
            .response
            .rect
        }
        Widget::Tabs { selected, .. } => {
            let key = State::key(n);
            let last = n.children.len().saturating_sub(1);
            let mut at = *state
                .values
                .choices
                .entry(key.clone())
                .or_insert((*selected).min(last));
            if options.design
                && let Some(page) = options.reveal.and_then(|id| page_holding(n, id))
            {
                at = page;
            }
            let rect = ui
                .vertical(|ui| {
                    fit_inside(ui, fit);
                    ui.horizontal_wrapped(|ui| {
                        for (i, page) in n.children.iter().enumerate() {
                            ui.selectable_value(&mut at, i, page.name.as_str());
                        }
                    });
                    ui.separator();
                    match n.children.get(at) {
                        Some(page) => {
                            let around = Around {
                                flow: Flow::Column,
                                cross: n.layout.content.across,
                                id: n.id.0,
                            };
                            node(ui, page, state, options, around);
                        }
                        None if options.design => {
                            ui.weak("drop a page here");
                        }
                        None => {}
                    }
                })
                .response
                .rect;
            state.values.choices.insert(key, at);
            rect
        }
        Widget::ScrollArea => {
            let room = ui.available_size();
            let mut area = egui::ScrollArea::vertical()
                .id_salt(n.id.0)
                .auto_shrink([false, matches!(fit.height, Size::Natural)]);
            if let Size::Fixed(w) = fit.width {
                area = area.max_width(w);
            }
            match fit.height {
                Size::Fixed(h) => area = area.max_height(h),
                Size::Fill if room.y.is_finite() => area = area.max_height(room.y),
                _ => {}
            }
            area.show(ui, |ui| children(ui, n, state, options))
                .inner_rect
        }
        _ => ui.label("?").rect,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_changed_picture_is_a_new_one_to_egui_even_at_the_same_size() {
        let ctx = egui::Context::default();
        let mut doc = Document::new();
        doc.add_image("logo", vec![1, 2, 3].into());
        let first = derived(&ctx, &doc).pictures[0].uri.clone();
        doc.images[0].data = vec![3, 2, 1].into();
        let second = derived(&ctx, &doc).pictures[0].uri.clone();
        assert_ne!(first, second);
        assert!(std::sync::Arc::ptr_eq(
            &derived(&ctx, &doc),
            &derived(&ctx, &doc)
        ));
    }

    use angland_model::{Document, Kind, NodeId, Rgb, Sides};
    use egui::{Pos2, RawInput};

    use super::*;

    const WIDTH: f32 = 600.0;

    /// A document of one widget of `kind` in the root, and its id.
    fn one(kind: Kind, edit: impl FnOnce(&mut Layout)) -> (Document, NodeId) {
        let mut doc = Document::new();
        let node = doc.create(kind);
        let id = node.id;
        let root = doc.root.id;
        doc.insert(root, 0, node).unwrap();
        edit(&mut doc.get_mut(id).unwrap().layout);
        (doc, id)
    }

    /// Draws a few frames (alignment needs two) at a known width.
    fn draw(doc: &Document, options: Options) -> State {
        draw_in(doc, options, vec2(WIDTH, 400.0))
    }

    /// The same, in a window of the size given.
    fn draw_in(doc: &Document, options: Options, screen: egui::Vec2) -> State {
        let ctx = egui::Context::default();
        let mut state = State::default();
        for _ in 0..4 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| show(ui, doc, &mut state, options));
            output.textures_delta.clear();
        }
        state
    }

    fn rect(state: &State, id: NodeId) -> Rect {
        state.rect_of(id).expect("drawn")
    }

    /// A Repeat of `rows` rows in the root, holding a check box bound to `done` and a label that is
    /// shown while `done` is ticked. Returns the document and the ids of the three.
    fn rows_of(rows: usize) -> (Document, NodeId, NodeId, NodeId) {
        use angland_model::{Condition, Gate, Test, Widget};
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut repeat = doc.create(Kind::Repeat);
        let repeat_id = repeat.id;
        repeat.widget = Widget::Repeat {
            list: "todos".into(),
            rows,
            spacing: None,
        };
        doc.insert(root, 0, repeat).unwrap();
        let mut check = doc.create(Kind::Checkbox);
        let check_id = check.id;
        if let Widget::Checkbox { binding, .. } = &mut check.widget {
            *binding = "done".into();
        }
        doc.insert(repeat_id, 0, check).unwrap();
        let mut label = doc.create(Kind::Label);
        let label_id = label.id;
        label.visible = Gate::When(Condition {
            binding: "done".into(),
            test: Test::Ticked,
            value: String::new(),
        });
        doc.insert(repeat_id, 1, label).unwrap();
        (doc, repeat_id, check_id, label_id)
    }

    fn draw_with(doc: &Document, state: &mut State) {
        let ctx = egui::Context::default();
        for _ in 0..4 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, 600.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                show(ui, doc, state, Options::default());
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn repeated_rows_draw_the_children_once_for_each_row() {
        let height = |rows| {
            let (doc, repeat, ..) = rows_of(rows);
            rect(&draw(&doc, Options::default()), repeat).height()
        };
        let (one, three) = (height(1), height(3));
        assert!(one > 10.0, "{one}");
        assert!(
            three > one * 2.5,
            "three rows are about three times one: {three} vs {one}"
        );
    }

    #[test]
    fn each_row_keeps_its_own_values_and_its_own_conditions() {
        let (doc, repeat, ..) = rows_of(3);
        let mut state = State::default();
        draw_with(&doc, &mut state);
        let none_ticked = rect(&state, repeat).height();
        // Tick the second row only: its label appears, and the others' do not.
        let mut state = State::default();
        state.values.flags.insert("todos[1].done".into(), true);
        draw_with(&doc, &mut state);
        let one_ticked = rect(&state, repeat).height();
        assert!(
            one_ticked > none_ticked + 10.0,
            "{one_ticked} vs {none_ticked}"
        );
        let mut all = State::default();
        for i in 0..3 {
            all.values.flags.insert(format!("todos[{i}].done"), true);
        }
        draw_with(&doc, &mut all);
        let all_ticked = rect(&all, repeat).height();
        assert!(
            ((all_ticked - none_ticked) - 3.0 * (one_ticked - none_ticked)).abs() < 2.0,
            "{all_ticked} {one_ticked} {none_ticked}"
        );
    }

    #[test]
    fn only_the_first_row_can_be_pointed_at() {
        let (doc, repeat, check, _) = rows_of(3);
        let state = draw(&doc, Options::default());
        let (first, all) = (rect(&state, check), rect(&state, repeat));
        assert!(
            (first.top() - all.top()).abs() < 12.0,
            "the first row's check box"
        );
        assert_eq!(state.rects.iter().filter(|(id, _)| *id == check).count(), 1);
    }

    #[test]
    fn a_fixed_size_is_the_size() {
        let (doc, id) = one(Kind::Button, |l| {
            l.width = Size::Fixed(200.0);
            l.height = Size::Fixed(48.0);
        });
        let r = rect(&draw(&doc, Options::default()), id);
        assert!((r.width() - 200.0).abs() < 1.0, "width {}", r.width());
        assert!((r.height() - 48.0).abs() < 1.0, "height {}", r.height());
    }

    #[test]
    fn fixed_width_alone_leaves_the_height_natural() {
        let (plain, id) = one(Kind::Button, |_| {});
        let natural = rect(&draw(&plain, Options::default()), id).height();
        let (doc, id) = one(Kind::Button, |l| l.width = Size::Fixed(150.0));
        let r = rect(&draw(&doc, Options::default()), id);
        assert!((r.width() - 150.0).abs() < 1.0);
        assert!(
            (r.height() - natural).abs() < 1.0,
            "{} vs {natural}",
            r.height()
        );
    }

    #[test]
    fn fill_takes_the_room_across_a_column() {
        let (doc, id) = one(Kind::TextEdit, |l| l.width = Size::Fill);
        let state = draw(&doc, Options::default());
        let (r, root) = (rect(&state, id), rect(&state, doc.root.id));
        assert!(
            (r.width() - root.width()).abs() < 1.0,
            "{} vs {}",
            r.width(),
            root.width()
        );
        assert!(r.width() > WIDTH * 0.8, "it really is wide: {}", r.width());
    }

    #[test]
    fn fill_in_a_grid_is_only_natural() {
        let mut doc = Document::new();
        let grid = doc.create(Kind::Grid);
        let (grid_id, root) = (grid.id, doc.root.id);
        doc.insert(root, 0, grid).unwrap();
        let edit = doc.create(Kind::TextEdit);
        let edit_id = edit.id;
        doc.insert(grid_id, 0, edit).unwrap();
        doc.get_mut(edit_id).unwrap().layout.width = Size::Fill;
        let r = rect(&draw(&doc, Options::default()), edit_id);
        assert!(
            r.width() < WIDTH * 0.8,
            "a cell is not as wide as the window: {}",
            r.width()
        );
    }

    #[test]
    fn a_margin_moves_the_widget_in() {
        let (plain, id) = one(Kind::Label, |_| {});
        let at = rect(&draw(&plain, Options::default()), id).min;
        let (doc, id) = one(Kind::Label, |l| {
            l.margin = Sides {
                left: 20.0,
                top: 10.0,
                right: 0.0,
                bottom: 0.0,
            };
        });
        let moved = rect(&draw(&doc, Options::default()), id).min;
        assert!((moved.x - at.x - 20.0).abs() < 1.0);
        assert!((moved.y - at.y - 10.0).abs() < 1.0);
    }

    #[test]
    fn a_margin_pushes_the_next_widget_away() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let (a, b) = (doc.create(Kind::Label), doc.create(Kind::Label));
        let (a_id, b_id) = (a.id, b.id);
        doc.insert(root, 0, a).unwrap();
        doc.insert(root, 1, b).unwrap();
        let gap = |doc: &Document| {
            let s = draw(doc, Options::default());
            rect(&s, b_id).min.y - rect(&s, a_id).max.y
        };
        let before = gap(&doc);
        doc.get_mut(a_id).unwrap().layout.margin.bottom = 30.0;
        assert!((gap(&doc) - before - 30.0).abs() < 1.0);
    }

    #[test]
    fn padding_makes_a_layout_bigger_than_what_is_inside() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let group = doc.create(Kind::Vertical);
        let (group_id, label) = (group.id, doc.create(Kind::Label));
        let label_id = label.id;
        doc.insert(root, 0, group).unwrap();
        doc.insert(group_id, 0, label).unwrap();
        let size = |doc: &Document| rect(&draw(doc, Options::default()), group_id).size();
        let bare = size(&doc);
        doc.get_mut(group_id).unwrap().layout.padding = Sides::all(10.0);
        let padded = size(&doc);
        assert!((padded.x - bare.x - 20.0).abs() < 1.0 && (padded.y - bare.y - 20.0).abs() < 1.0);
        let s = draw(&doc, Options::default());
        assert!((rect(&s, label_id).min.x - rect(&s, group_id).min.x - 10.0).abs() < 1.0);
    }

    #[test]
    fn centred_and_right_aligned_widgets_sit_where_asked() {
        let place = |align| {
            let (doc, id) = one(Kind::Button, |l| l.align = align);
            let s = draw(&doc, Options::default());
            (rect(&s, id), rect(&s, doc.root.id))
        };
        let (left, root) = place(Align::Auto);
        let (middle, _) = place(Align::Center);
        let (right, _) = place(Align::End);
        assert!((left.min.x - root.min.x).abs() < 1.0);
        let root_middle = (root.min.x + root.max.x) / 2.0;
        assert!(
            (middle.center().x - root_middle).abs() < 1.5,
            "{middle:?} in {root:?}"
        );
        assert!(
            (right.max.x - root.max.x).abs() < 1.5,
            "{right:?} in {root:?}"
        );
    }

    #[test]
    fn a_fixed_layout_is_that_wide_and_its_fill_children_fill_it() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let group = doc.create(Kind::Group);
        let (group_id, edit) = (group.id, doc.create(Kind::TextEdit));
        let edit_id = edit.id;
        doc.insert(root, 0, group).unwrap();
        doc.insert(group_id, 0, edit).unwrap();
        doc.get_mut(group_id).unwrap().layout.width = Size::Fixed(300.0);
        doc.get_mut(edit_id).unwrap().layout.width = Size::Fill;
        let s = draw(&doc, Options::default());
        let inner = rect(&s, edit_id).width();
        assert!(
            (inner - 300.0).abs() < 1.5,
            "the content is 300 wide: {inner}"
        );
    }

    #[test]
    fn the_canvas_shows_real_sizes() {
        // A layout holding one button is as small as the button, in design as in preview: the
        // wider place to drop on is the designer's business, not drawn.
        let mut doc = Document::new();
        let root = doc.root.id;
        let row = doc.create(Kind::Horizontal);
        let (row_id, button) = (row.id, doc.create(Kind::Button));
        let button_id = button.id;
        doc.insert(root, 0, row).unwrap();
        doc.insert(row_id, 0, button).unwrap();
        let design = draw(
            &doc,
            Options {
                design: true,
                ..Options::default()
            },
        );
        let preview = draw(&doc, Options::default());
        assert!((rect(&design, row_id).width() - rect(&design, button_id).width()).abs() < 2.0);
        assert!((rect(&design, row_id).width() - rect(&preview, row_id).width()).abs() < 2.0);
    }

    #[test]
    fn text_size_set_on_a_layout_reaches_what_is_inside_and_not_what_is_outside() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let row = doc.create(Kind::Horizontal);
        let (inside, outside) = (doc.create(Kind::Label), doc.create(Kind::Label));
        let (row_id, inside_id, outside_id) = (row.id, inside.id, outside.id);
        doc.insert(root, 0, row).unwrap();
        doc.insert(row_id, 0, inside).unwrap();
        doc.insert(root, 1, outside).unwrap();
        let before = draw(&doc, Options::default());
        doc.get_mut(row_id).unwrap().style.text_size = Some(28.0);
        let after = draw(&doc, Options::default());
        let h = |s: &State, id| s.rect_of(id).unwrap().height();
        assert!(h(&after, inside_id) > h(&before, inside_id) * 1.5);
        assert!((h(&after, outside_id) - h(&before, outside_id)).abs() < 0.5);
    }

    #[test]
    fn a_filled_layout_keeps_its_size_and_still_draws() {
        let (mut doc, id) = one(Kind::Group, |_| {});
        let plain = draw(&doc, Options::default()).rect_of(id).unwrap();
        doc.get_mut(id).unwrap().style.fill = Some(angland_model::Rgb::new(10, 80, 10));
        let filled = draw(&doc, Options::default());
        assert!(filled.rect_of(id).is_some());
        let rect = filled.rect_of(id).unwrap();
        assert!((rect.width() - plain.width()).abs() < 1.0);
    }

    #[test]
    fn every_kind_draws_with_every_style_set() {
        for kind in Kind::ALL {
            let (mut doc, id) = one(kind, |_| {});
            doc.get_mut(id).unwrap().style = angland_model::Style {
                text_color: Some(angland_model::Rgb::new(200, 100, 50)),
                text_size: Some(20.0),
                rounding: Some(14.0),
                fill: Some(angland_model::Rgb::new(30, 60, 90)),
                border: Some(angland_model::Border {
                    color: Rgb::new(255, 255, 0),
                    width: 2.0,
                }),
            };
            for design in [true, false] {
                let state = draw(
                    &doc,
                    Options {
                        design,
                        ..Options::default()
                    },
                );
                // A window or dialog has no place in the layout when it is shown.
                if design || !kind.is_container() || !doc.get(id).unwrap().widget.is_floating() {
                    assert!(state.rect_of(id).is_some(), "{kind:?}");
                }
            }
        }
    }

    #[test]
    fn a_centred_row_keeps_the_gap_between_its_children() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut row = doc.create(Kind::Horizontal);
        row.layout.align = angland_model::Align::Center;
        let (a, b) = (doc.create(Kind::Button), doc.create(Kind::Button));
        let (row_id, a_id, b_id) = (row.id, a.id, b.id);
        doc.insert(root, 0, row).unwrap();
        doc.insert(row_id, 0, a).unwrap();
        doc.insert(row_id, 1, b).unwrap();
        doc.theme.item_spacing = 12.0;
        let s = draw(&doc, Options::default());
        let gap = s.rect_of(b_id).unwrap().min.x - s.rect_of(a_id).unwrap().max.x;
        assert!((gap - 12.0).abs() < 1.0, "gap was {gap}");
    }

    #[test]
    fn a_group_stacks_its_children_even_when_centred_or_in_a_row() {
        for in_row in [false, true] {
            let mut doc = Document::new();
            let root = doc.root.id;
            let mut group = doc.create(Kind::Group);
            group.layout.align = angland_model::Align::Center;
            let (a, b) = (doc.create(Kind::Label), doc.create(Kind::Label));
            let (group_id, a_id, b_id) = (group.id, a.id, b.id);
            let parent = if in_row {
                let row = doc.create(Kind::Horizontal);
                let row_id = row.id;
                doc.insert(root, 0, row).unwrap();
                row_id
            } else {
                root
            };
            doc.insert(parent, 0, group).unwrap();
            doc.insert(group_id, 0, a).unwrap();
            doc.insert(group_id, 1, b).unwrap();
            let s = draw(&doc, Options::default());
            let (ra, rb) = (s.rect_of(a_id).unwrap(), s.rect_of(b_id).unwrap());
            assert!(
                rb.min.y >= ra.max.y - 0.5,
                "in a row: {in_row}; {ra:?} {rb:?}"
            );
        }
    }

    #[test]
    fn a_spacer_in_a_grid_is_a_cell_and_not_a_crash() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let grid = doc.create(Kind::Grid);
        let (a, gap, b) = (
            doc.create(Kind::Label),
            doc.create(Kind::Spacer),
            doc.create(Kind::Label),
        );
        let (grid_id, gap_id) = (grid.id, gap.id);
        doc.insert(root, 0, grid).unwrap();
        for (i, n) in [a, gap, b].into_iter().enumerate() {
            doc.insert(grid_id, i, n).unwrap();
        }
        let state = draw(&doc, Options::default());
        let r = state.rect_of(gap_id).unwrap();
        assert!(r.width() >= 16.0 && r.height() >= 16.0, "{r:?}");
    }

    /// A layout of `kind` in the root, holding `count` buttons, which `edit` may change.
    fn layout_of(
        kind: Kind,
        count: usize,
        edit: impl FnOnce(&mut Node),
    ) -> (Document, NodeId, Vec<NodeId>) {
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut layout = doc.create(kind);
        edit(&mut layout);
        let id = layout.id;
        doc.insert(root, 0, layout).unwrap();
        let mut kids = Vec::new();
        for i in 0..count {
            let b = doc.create(Kind::Button);
            kids.push(b.id);
            doc.insert(id, i, b).unwrap();
        }
        (doc, id, kids)
    }

    /// The gaps between a layout's edge and its first and last child, along x.
    fn gaps_x(s: &State, layout: NodeId, kids: &[NodeId]) -> (f32, f32) {
        let l = s.rect_of(layout).unwrap();
        let (first, last) = (
            s.rect_of(kids[0]).unwrap(),
            s.rect_of(*kids.last().unwrap()).unwrap(),
        );
        (first.min.x - l.min.x, l.max.x - last.max.x)
    }

    fn gaps_y(s: &State, layout: NodeId, kids: &[NodeId]) -> (f32, f32) {
        let l = s.rect_of(layout).unwrap();
        let (first, last) = (
            s.rect_of(kids[0]).unwrap(),
            s.rect_of(*kids.last().unwrap()).unwrap(),
        );
        (first.min.y - l.min.y, l.max.y - last.max.y)
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1.5
    }

    #[test]
    fn a_row_places_its_children_as_a_group_along_itself() {
        for (along, left_is_zero, right_is_zero, even) in [
            (Align::Start, true, false, false),
            (Align::Center, false, false, true),
            (Align::End, false, true, false),
        ] {
            let (doc, row, kids) = layout_of(Kind::Horizontal, 3, |n| {
                n.layout.width = Size::Fixed(400.0);
                n.layout.content.along = along;
            });
            let (left, right) = gaps_x(&draw(&doc, Options::default()), row, &kids);
            assert_eq!(near(left, 0.0), left_is_zero, "{along:?}: {left} {right}");
            assert_eq!(near(right, 0.0), right_is_zero, "{along:?}: {left} {right}");
            assert_eq!(near(left, right), even, "{along:?}: {left} {right}");
        }
    }

    #[test]
    fn a_column_places_its_children_as_a_group_down_itself() {
        for (along, top_is_zero, bottom_is_zero, even) in [
            (Align::Start, true, false, false),
            (Align::Center, false, false, true),
            (Align::End, false, true, false),
        ] {
            let (doc, col, kids) = layout_of(Kind::Vertical, 3, |n| {
                n.layout.height = Size::Fixed(300.0);
                n.layout.content.along = along;
            });
            let (top, bottom) = gaps_y(&draw(&doc, Options::default()), col, &kids);
            assert_eq!(near(top, 0.0), top_is_zero, "{along:?}: {top} {bottom}");
            assert_eq!(
                near(bottom, 0.0),
                bottom_is_zero,
                "{along:?}: {top} {bottom}"
            );
            assert_eq!(near(top, bottom), even, "{along:?}: {top} {bottom}");
        }
    }

    #[test]
    fn along_does_nothing_in_a_layout_with_no_size_of_its_own() {
        let (doc, row, kids) = layout_of(Kind::Horizontal, 2, |n| {
            n.layout.content.along = Align::Center;
        });
        let (left, _) = gaps_x(&draw(&doc, Options::default()), row, &kids);
        assert!(
            near(left, 0.0),
            "a natural row is as wide as its children: {left}"
        );
    }

    #[test]
    fn a_groups_content_is_placed_inside_its_frame() {
        let (doc, group, kids) = layout_of(Kind::Group, 2, |n| {
            n.layout.width = Size::Fixed(300.0);
            n.layout.content.along = Align::Center;
            n.layout.content.across = Align::Center;
        });
        let s = draw(&doc, Options::default());
        let g = s.rect_of(group).unwrap();
        // A group is a column: across centres each child between its edges.
        for k in &kids {
            let r = s.rect_of(*k).unwrap();
            assert!(near(r.min.x - g.min.x, g.max.x - r.max.x), "{g:?} {r:?}");
        }
    }

    #[test]
    fn margins_count_as_part_of_what_is_centred() {
        let (mut doc, row, kids) = layout_of(Kind::Horizontal, 2, |n| {
            n.layout.width = Size::Fixed(400.0);
            n.layout.content.along = Align::Center;
        });
        doc.get_mut(kids[0]).unwrap().layout.margin.left = 30.0;
        let (left, right) = gaps_x(&draw(&doc, Options::default()), row, &kids);
        assert!(
            near(left - right, 30.0),
            "the margin is inside the group: {left} {right}"
        );
    }

    /// A row of a label and a tall button, which `edit` sets up.
    fn mixed_row(edit: impl FnOnce(&mut Node)) -> (Document, NodeId, NodeId, NodeId) {
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut row = doc.create(Kind::Horizontal);
        edit(&mut row);
        let row_id = row.id;
        doc.insert(root, 0, row).unwrap();
        let label = doc.create(Kind::Label);
        let mut tall = doc.create(Kind::Button);
        tall.layout.height = Size::Fixed(80.0);
        let (l, t) = (label.id, tall.id);
        doc.insert(row_id, 0, label).unwrap();
        doc.insert(row_id, 1, tall).unwrap();
        (doc, row_id, l, t)
    }

    #[test]
    fn a_row_lines_its_items_up_at_the_top_middle_or_bottom() {
        for (across, check) in [
            (Align::Auto, "top"),
            (Align::Center, "middle"),
            (Align::Start, "top"),
            (Align::End, "bottom"),
        ] {
            let (doc, _, label, tall) = mixed_row(|n| n.layout.content.across = across);
            let s = draw(&doc, Options::default());
            let (l, t) = (s.rect_of(label).unwrap(), s.rect_of(tall).unwrap());
            match check {
                "top" => assert!(near(l.min.y, t.min.y), "{across:?}: {l:?} {t:?}"),
                "bottom" => assert!(near(l.max.y, t.max.y), "{across:?}: {l:?} {t:?}"),
                _ => assert!(near(l.center().y, t.center().y), "{across:?}: {l:?} {t:?}"),
            }
        }
    }

    #[test]
    fn a_widgets_own_align_beats_what_its_layout_asks() {
        // The layout says bottom; the label says top.
        let (mut doc, _, label, tall) = mixed_row(|n| n.layout.content.across = Align::End);
        doc.get_mut(label).unwrap().layout.align = Align::Start;
        let s = draw(&doc, Options::default());
        let (l, t) = (s.rect_of(label).unwrap(), s.rect_of(tall).unwrap());
        assert!(near(l.min.y, t.min.y), "{l:?} {t:?}");

        // With the layout on Auto, one widget that asks for the bottom moves alone.
        let (mut doc, _, label, tall) = mixed_row(|_| {});
        doc.get_mut(label).unwrap().layout.align = Align::End;
        let s = draw(&doc, Options::default());
        let (l, t) = (s.rect_of(label).unwrap(), s.rect_of(tall).unwrap());
        assert!(near(l.max.y, t.max.y), "{l:?} {t:?}");
    }

    #[test]
    fn a_column_puts_its_children_left_centre_or_right_unless_they_say_otherwise() {
        for (across, want) in [
            (Align::Auto, "left"),
            (Align::Start, "left"),
            (Align::Center, "middle"),
            (Align::End, "right"),
        ] {
            let (doc, col, kids) = layout_of(Kind::Vertical, 1, |n| {
                n.layout.width = Size::Fixed(400.0);
                n.layout.content.across = across;
            });
            let (left, right) = gaps_x(&draw(&doc, Options::default()), col, &kids);
            match want {
                "left" => assert!(near(left, 0.0), "{across:?}: {left} {right}"),
                "right" => assert!(near(right, 0.0), "{across:?}: {left} {right}"),
                _ => assert!(near(left, right), "{across:?}: {left} {right}"),
            }
        }
        let (mut doc, col, kids) = layout_of(Kind::Vertical, 1, |n| {
            n.layout.width = Size::Fixed(400.0);
            n.layout.content.across = Align::End;
        });
        doc.get_mut(kids[0]).unwrap().layout.align = Align::Start;
        let (left, _) = gaps_x(&draw(&doc, Options::default()), col, &kids);
        assert!(near(left, 0.0), "its own Align wins: {left}");
    }

    #[test]
    fn an_old_file_with_no_content_settings_draws_as_it_did() {
        // Nothing set: as egui lays a row out, which is from the top.
        let (doc, _, label, tall) = mixed_row(|_| {});
        let s = draw(&doc, Options::default());
        let (l, t) = (s.rect_of(label).unwrap(), s.rect_of(tall).unwrap());
        assert!(near(l.min.y, t.min.y), "{l:?} {t:?}");
    }

    /// The ids of the nodes with `name`, in the order they are in the document.
    fn named(doc: &Document, name: &str) -> Vec<NodeId> {
        let mut ids = Vec::new();
        doc.walk(|n| {
            if n.name == name {
                ids.push(n.id);
            }
        });
        ids
    }

    #[test]
    fn the_alignment_sample_shows_what_it_says() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/alignment.frx");
        let doc = Document::from_ron(&std::fs::read_to_string(path).unwrap()).unwrap();
        let s = draw_in(&doc, Options::default(), vec2(WIDTH, 1200.0));
        let rect = |name: &str| s.rect_of(named(&doc, name)[0]).unwrap();

        // The button bar is centred and the toolbar is against the right.
        let (bar, cancel, apply) = (rect("Button bar"), rect("Cancel"), rect("Apply"));
        assert!(
            near(cancel.min.x - bar.min.x, bar.max.x - apply.max.x),
            "{bar:?} {cancel:?} {apply:?}"
        );
        let (toolbar, close) = (rect("Toolbar"), rect("Close"));
        assert!(near(toolbar.max.x, close.max.x), "{toolbar:?} {close:?}");

        // Top, middle and bottom.
        let (top, tall1) = (rect("Top label"), rect("Tall 1"));
        assert!(near(top.min.y, tall1.min.y));
        let (mid, tall2) = (rect("Middle label"), rect("Tall 2"));
        assert!(near(mid.center().y, tall2.center().y));
        let (bottom, tall3) = (rect("Bottom label"), rect("Tall 3"));
        assert!(near(bottom.max.y, tall3.max.y));

        // The card's contents are centred both ways.
        let (card, welcome, start) = (rect("Card"), rect("Welcome"), rect("Get started"));
        assert!(
            near(welcome.center().x, card.center().x) && near(start.center().x, card.center().x)
        );
        let (above, below) = (welcome.min.y - card.min.y, card.max.y - start.max.y);
        assert!(near(above, below), "{card:?} {welcome:?} {start:?}");

        // A column centres its children, except the one with an Align of its own.
        let (column, centred, right) = (rect("Column"), rect("Centred"), rect("Right"));
        assert!(
            near(centred.center().x, column.center().x),
            "{column:?} {centred:?}"
        );
        assert!(near(right.max.x, column.max.x), "{column:?} {right:?}");
    }

    #[test]
    fn text_pushed_to_the_right_edge_does_not_wrap() {
        // The room left is exactly the text's width, so rounding the gap up would wrap the text.
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut col = doc.create(Kind::Vertical);
        col.layout.width = Size::Fixed(400.0);
        col.layout.content.across = Align::End;
        let col_id = col.id;
        doc.insert(root, 0, col).unwrap();
        let mut labels = Vec::new();
        for (i, text) in [
            "Right, by its own Align",
            "Another line that is a bit longer",
        ]
        .into_iter()
        .enumerate()
        {
            let mut label = doc.create(Kind::Label);
            label.widget = Widget::Label {
                text: text.into(),
                role: angland_model::TextRole::Body,
                look: angland_model::TextLook::default(),
            };
            labels.push(label.id);
            doc.insert(col_id, i, label).unwrap();
        }
        let one_line = {
            let (single, id) = one(Kind::Label, |_| {});
            draw(&single, Options::default())
                .rect_of(id)
                .unwrap()
                .height()
        };
        let s = draw(&doc, Options::default());
        for id in labels {
            let r = s.rect_of(id).unwrap();
            assert!(
                near(r.height(), one_line),
                "wrapped: {r:?}, one line is {one_line}"
            );
        }
    }

    /// Draws a button with `shortcut` raising `go`, and presses `key` with `modifiers`; says what
    /// was raised.
    fn pressing(
        shortcut: &str,
        modifiers: egui::Modifiers,
        key: egui::Key,
        options: Options,
        enabled: bool,
    ) -> Vec<String> {
        let (mut doc, id) = one(Kind::Button, |_| {});
        if let Widget::Button {
            action,
            shortcut: s,
            ..
        } = &mut doc.get_mut(id).unwrap().widget
        {
            *action = "go".into();
            *s = shortcut.into();
        }
        let ctx = egui::Context::default();
        let mut state = State::default();
        for frame in 0..3 {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, 400.0))),
                ..Default::default()
            };
            if frame == 2 {
                input.events.push(egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    repeat: false,
                    modifiers,
                });
            }
            let mut output = ctx.run_ui(input, |ui| {
                ui.add_enabled_ui(enabled, |ui| show(ui, &doc, &mut state, options));
            });
            output.textures_delta.clear();
        }
        state.fired
    }

    #[test]
    fn a_shortcut_raises_the_action_like_a_click_but_only_in_a_running_program() {
        use egui::{Key, Modifiers};
        let run = Options::default();
        let go = vec!["go".to_owned()];
        assert_eq!(
            pressing("Ctrl+S", Modifiers::COMMAND, Key::S, run, true),
            go
        );
        assert_eq!(pressing("f5", Modifiers::NONE, Key::F5, run, true), go);
        assert_eq!(
            pressing(
                "Ctrl+Shift+4",
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::Num4,
                run,
                true
            ),
            go
        );
        // Another key, or no shortcut, or one that can't be read: nothing.
        assert!(pressing("Ctrl+S", Modifiers::COMMAND, Key::D, run, true).is_empty());
        assert!(pressing("", Modifiers::COMMAND, Key::S, run, true).is_empty());
        assert!(pressing("S", Modifiers::NONE, Key::S, run, true).is_empty());
        // Turned off, or in the designer's canvas: nothing.
        assert!(pressing("Ctrl+S", Modifiers::COMMAND, Key::S, run, false).is_empty());
        let design = Options {
            design: true,
            ..run
        };
        assert!(pressing("Ctrl+S", Modifiers::COMMAND, Key::S, design, true).is_empty());
    }

    #[test]
    fn a_tooltip_does_not_take_the_clicks_from_its_widget() {
        let (mut doc, id) = one(Kind::Button, |_| {});
        let node = doc.get_mut(id).unwrap();
        node.tooltip = "Does it".into();
        if let Widget::Button { action, .. } = &mut node.widget {
            *action = "go".into();
        }
        let ctx = egui::Context::default();
        let mut state = State::default();
        let run = |ctx: &egui::Context, state: &mut State, events: Vec<egui::Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| show(ui, &doc, state, Options::default()));
            out.textures_delta.clear();
        };
        for _ in 0..2 {
            run(&ctx, &mut state, vec![]);
        }
        let at = state.rect_of(id).unwrap().center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        run(&ctx, &mut state, vec![egui::Event::PointerMoved(at)]);
        run(&ctx, &mut state, vec![button(true)]);
        run(&ctx, &mut state, vec![button(false)]);
        assert_eq!(state.fired, ["go"]);
    }

    #[test]
    fn tabs_show_one_page_and_the_designer_shows_the_page_you_are_on() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let tabs = doc.create(Kind::Tabs);
        let tabs_id = tabs.id;
        doc.insert(root, 0, tabs).unwrap();
        let mut pages = Vec::new();
        for (i, name) in ["One", "Two"].into_iter().enumerate() {
            let mut page = doc.create(Kind::Vertical);
            page.name = name.into();
            let id = page.id;
            doc.insert(tabs_id, i, page).unwrap();
            let label = doc.create(Kind::Label);
            pages.push((id, label.id));
            doc.insert(id, 0, label).unwrap();
        }
        let shown = draw(&doc, Options::default());
        assert!(
            shown.rect_of(pages[0].1).is_some(),
            "the first page is shown"
        );
        assert!(shown.rect_of(pages[1].1).is_none(), "and only that");

        let design = draw(
            &doc,
            Options {
                design: true,
                reveal: Some(pages[1].1),
                ..Options::default()
            },
        );
        assert!(
            design.rect_of(pages[1].1).is_some(),
            "the page of the selection"
        );
        assert!(design.rect_of(pages[0].1).is_none());
    }

    #[test]
    fn a_window_and_a_modal_draw_their_contents_while_their_flag_is_true() {
        for kind in [Kind::Window, Kind::Modal] {
            let mut doc = Document::new();
            let root = doc.root.id;
            let mut shell = doc.create(kind);
            match &mut shell.widget {
                Widget::Window { open, .. } | Widget::Modal { open, .. } => *open = true,
                _ => {}
            }
            let shell_id = shell.id;
            doc.insert(root, 0, shell).unwrap();
            let mut label = doc.create(Kind::Label);
            if let Widget::Label { text, .. } = &mut label.widget {
                *text = "Hello there".into();
            }
            let label_id = label.id;
            doc.insert(shell_id, 0, label).unwrap();

            let state = draw(&doc, Options::default());
            let rect = state
                .rect_of(label_id)
                .unwrap_or_else(|| panic!("{kind:?}: the label is drawn"));
            assert!(
                rect.height() < 30.0 && rect.width() > 60.0,
                "{kind:?}: the label is on one line, but is {rect:?}"
            );
            // In the designer it is a box in the layout instead, and shows without a flag.
            let design = draw(
                &doc,
                Options {
                    design: true,
                    ..Options::default()
                },
            );
            assert!(design.rect_of(label_id).is_some());
        }
    }

    #[test]
    fn a_panel_takes_its_edge_first_and_the_rest_is_what_is_left() {
        let mut doc = Document::new();
        let root = doc.root.id;
        // The label is listed first, the panel after it: the panel is still drawn first.
        let label = doc.create(Kind::Label);
        let label_id = label.id;
        doc.insert(root, 0, label).unwrap();
        let mut panel = doc.create(Kind::Panel);
        if let Widget::Panel { side, size, .. } = &mut panel.widget {
            *side = angland_model::PanelSide::Left;
            *size = 150.0;
        }
        let panel_id = panel.id;
        doc.insert(root, 1, panel).unwrap();
        let inside = doc.create(Kind::Button);
        let inside_id = inside.id;
        doc.insert(panel_id, 0, inside).unwrap();

        let shown = draw(&doc, Options::default());
        assert!(shown.rect_of(panel_id).is_some(), "the panel is drawn");
        let label_at = shown.rect_of(label_id).expect("the label is drawn");
        let button_at = shown
            .rect_of(inside_id)
            .expect("the panel's button is drawn");
        assert!(
            button_at.min.x < 40.0,
            "{button_at:?}: the panel is at the left edge"
        );
        assert!(
            label_at.min.x >= 140.0,
            "{label_at:?}: the label is in what the panel left"
        );

        // In the designer it is a box in the list, in order.
        let design = draw(
            &doc,
            Options {
                design: true,
                ..Options::default()
            },
        );
        assert!(design.rect_of(label_id).unwrap().min.x < 40.0);
    }

    #[test]
    fn a_widget_is_shown_and_enabled_while_its_condition_holds() {
        use angland_model::{Condition, Gate, Test};
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut name = doc.create(Kind::TextEdit);
        if let Widget::TextEdit { binding, .. } = &mut name.widget {
            *binding = "name".into();
        }
        let mut tick = doc.create(Kind::Checkbox);
        if let Widget::Checkbox { binding, .. } = &mut tick.widget {
            *binding = "more".into();
        }
        let save = doc.create(Kind::Button);
        let (save_id, name_id, tick_id) = (save.id, name.id, tick.id);
        let extra = doc.create(Kind::Label);
        let extra_id = extra.id;
        doc.insert(root, 0, name).unwrap();
        doc.insert(root, 1, tick).unwrap();
        doc.insert(root, 2, save).unwrap();
        doc.insert(root, 3, extra).unwrap();
        let condition = |binding: &str, test| {
            Gate::When(Condition {
                binding: binding.into(),
                test,
                value: String::new(),
            })
        };
        doc.get_mut(save_id).unwrap().enabled = condition("name", Test::NotEmpty);
        doc.get_mut(extra_id).unwrap().visible = condition("more", Test::Ticked);

        let ctx = egui::Context::default();
        let mut state = State::default();
        let frame = |ctx: &egui::Context, state: &mut State, options: Options| {
            for _ in 0..2 {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| show(ui, &doc, state, options));
                out.textures_delta.clear();
            }
        };
        frame(&ctx, &mut state, Options::default());
        assert!(
            state.rect_of(extra_id).is_none(),
            "hidden while the box is not ticked"
        );
        assert!(state.rect_of(save_id).is_some(), "disabled is still drawn");
        let _ = (name_id, tick_id);

        state.values.flags.insert("more".into(), true);
        frame(&ctx, &mut state, Options::default());
        assert!(state.rect_of(extra_id).is_some(), "shown once it is ticked");

        // In the designer both are drawn whatever the values are.
        state.values.flags.insert("more".into(), false);
        frame(
            &ctx,
            &mut state,
            Options {
                design: true,
                ..Options::default()
            },
        );
        assert!(state.rect_of(extra_id).is_some());
    }
}
