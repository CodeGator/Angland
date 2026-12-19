//! Turning nodes into egui widgets.
//!
//! Each node is drawn inside a few wrappers, outermost first: its margin, its alignment in a
//! vertical parent, and its size. What is inside them is the widget itself ([`leaf`]) or a layout
//! ([`container`]).

use angland_model::{Align, Document, Flow, Layout, Node, Sides, Size, TextRole, Widget};
use egui::{Color32, Frame, Margin, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

use crate::state::State;

/// How [`show`] draws.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Draw for editing: outline layouts, give empty ones some room and keep collapsing headers
    /// open, so that each is something to aim at. Sizes stay as they will be.
    pub design: bool,
}

/// Draws the document into `ui`. Widgets take their values from `state` and write them back;
/// clicked buttons add their action name to [`State::fired`].
///
/// The document's theme applies to what is drawn here and nothing else.
pub fn show(ui: &mut Ui, doc: &Document, state: &mut State, options: Options) {
    state.rects.clear();
    crate::theme::ensure_fonts(ui.ctx(), &doc.theme);
    let style = std::sync::Arc::new(crate::theme::style_of(ui.ctx(), &doc.theme));
    ui.scope(|ui| {
        ui.set_style(style.clone());
        // The ground, under everything and across the whole visible area.
        ui.painter()
            .rect_filled(ui.clip_rect(), 0.0, style.visuals.panel_fill);
        node(ui, &doc.root, state, options, Flow::Column);
    });
}

/// A node's width and height as they apply here.
#[derive(Clone, Copy)]
struct Fit {
    width: Size,
    height: Size,
}

fn node(ui: &mut Ui, n: &Node, state: &mut State, options: Options, parent: Flow) {
    let l = n.layout;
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
    let rect = margined(ui, &l, |ui| {
        aligned(ui, n, parent, |ui| {
            styled(ui, n, |ui| {
                if n.widget.is_container() {
                    container(ui, n, state, options, fit)
                } else {
                    sized_leaf(ui, n, state, options, fit)
                }
            })
        })
    });
    // What is cut off by a scroll area can't be pointed at, so it is not a place either.
    state.record(n.id, rect.intersect(ui.clip_rect()));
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

/// Space outside the widget.
fn margined(ui: &mut Ui, l: &Layout, body: impl FnOnce(&mut Ui) -> Rect) -> Rect {
    if l.margin.is_zero() {
        return body(ui);
    }
    let mut rect = Rect::NOTHING;
    Frame::NONE
        .outer_margin(margin_of(l.margin))
        .show(ui, |ui| rect = body(ui));
    rect
}

/// Puts the widget at the left, middle or right of a vertical parent.
///
/// egui has no way to centre what hasn't been drawn, so this goes by the widget's width on the
/// frame before; the first frame puts it at the left and asks for another.
fn aligned(ui: &mut Ui, n: &Node, parent: Flow, body: impl FnOnce(&mut Ui) -> Rect) -> Rect {
    let align = n.layout.align;
    if parent != Flow::Column || !matches!(align, Align::Center | Align::End) {
        return body(ui);
    }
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
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), body)
                .inner
        })
        .inner;
    if before.is_none_or(|w| (w - rect.width()).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(key, rect.width()));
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
fn sized_leaf(ui: &mut Ui, n: &Node, state: &mut State, options: Options, fit: Fit) -> Rect {
    let room = ui.available_size();
    let (w, h) = (extent(fit.width, room.x), extent(fit.height, room.y));
    if w.is_none() && h.is_none() {
        return leaf(ui, n, state, options, None, None);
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
            leaf(ui, n, state, options, w, h)
        },
    )
    .inner
}

/// A widget with nothing inside it. `w` and `h` are the size it is to be, where one was set.
fn leaf(
    ui: &mut Ui,
    n: &Node,
    state: &mut State,
    options: Options,
    w: Option<f32>,
    h: Option<f32>,
) -> Rect {
    let key = State::key(n);
    match &n.widget {
        Widget::Label { text, role } => {
            let style = match role {
                TextRole::Body => egui::TextStyle::Body,
                TextRole::Heading => egui::TextStyle::Heading,
                TextRole::Small => egui::TextStyle::Small,
                TextRole::Monospace => egui::TextStyle::Monospace,
            };
            ui.label(egui::RichText::new(text.as_str()).text_style(style))
                .rect
        }
        Widget::Button { text, action } => {
            let response = ui.button(text.as_str());
            if response.clicked() && !action.is_empty() {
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
            ..
        } => {
            let (lo, hi) = limits(*min, *max);
            let v = state
                .values
                .numbers
                .entry(key)
                .or_insert_with(|| f64::from(*value).clamp(lo, hi));
            let mut slider = egui::Slider::new(v, lo..=hi);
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
            ..
        } => {
            let (lo, hi) = limits(*min, *max);
            let v = state
                .values
                .numbers
                .entry(key)
                .or_insert_with(|| f64::from(*value).clamp(lo, hi));
            ui.add(
                egui::DragValue::new(v)
                    .range(lo..=hi)
                    .speed(f64::from(*speed)),
            )
            .rect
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
        Widget::Spacer { size } => {
            let before = ui.next_widget_position();
            ui.add_space(*size);
            let after = ui.next_widget_position();
            // A gap has no widget to measure, so it is the ground the space covered.
            Rect::from_two_pos(before, after).expand(3.0)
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

/// Draws a node's children, one after another.
fn children(ui: &mut Ui, n: &Node, state: &mut State, options: Options) {
    let flow = n.widget.flow().unwrap_or(Flow::Column);
    let columns = match n.widget {
        Widget::Grid { columns, .. } => Some(columns.max(1)),
        _ => None,
    };
    for (i, child) in n.children.iter().enumerate() {
        node(ui, child, state, options, flow);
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

/// Each kind of layout draws itself its own way.
fn lay_out(ui: &mut Ui, n: &Node, state: &mut State, options: Options, fit: Fit) -> Rect {
    match &n.widget {
        Widget::Vertical { spacing } => {
            ui.vertical(|ui| {
                set_spacing(ui, *spacing);
                fit_inside(ui, fit);
                children(ui, n, state, options);
            })
            .response
            .rect
        }
        Widget::Horizontal { spacing } => {
            ui.horizontal(|ui| {
                set_spacing(ui, *spacing);
                fit_inside(ui, fit);
                children(ui, n, state, options);
            })
            .response
            .rect
        }
        Widget::Group { spacing } => {
            // A group's children stack, whatever way the row or column it sits in runs.
            ui.group(|ui| {
                ui.vertical(|ui| {
                    set_spacing(ui, *spacing);
                    fit_inside(ui, fit);
                    children(ui, n, state, options);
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
        let ctx = egui::Context::default();
        let mut state = State::default();
        for _ in 0..4 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, 400.0))),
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
        let design = draw(&doc, Options { design: true });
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
                let state = draw(&doc, Options { design });
                assert!(state.rect_of(id).is_some(), "{kind:?}");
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
}
