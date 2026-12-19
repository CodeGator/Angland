//! The wrappers around a node: margin, alignment and size.

use super::*;

pub(super) fn margin_of(sides: Sides) -> Margin {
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
pub(super) fn margined(
    ui: &mut Ui,
    l: &Layout,
    body: impl FnOnce(&mut Ui) -> Rect,
) -> (Rect, Rect) {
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
pub(super) fn aligned(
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

pub(super) fn aligned_in_column(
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

pub(super) fn aligned_in_row(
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
pub(super) fn extent(size: Size, room: f32) -> Option<f32> {
    match size {
        Size::Fixed(v) => Some(v),
        Size::Fill if room.is_finite() && room > 1.0 => Some(room),
        _ => None,
    }
}

/// A widget with nothing inside it, in the size it was asked for.
pub(super) fn sized_leaf(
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
