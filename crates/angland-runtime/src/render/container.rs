//! Layouts, floating widgets and the placing of children.

use super::*;

/// What a row asks of its children across it: the layout's own setting, or the top if any child has
/// an Align of its own. `Auto` is egui's own row, which puts items at the top apart from centring
/// the ones of ordinary height; the rest are laid out from the top and moved down by what they ask.
pub(super) fn row_cross(n: &Node) -> Align {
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
pub(super) fn children(ui: &mut Ui, n: &Node, state: &mut State, options: Options) -> Rect {
    let flow = n.widget.flow().unwrap_or(Flow::Column);
    let columns = match n.widget {
        Widget::Grid { columns, .. } => Some(columns.max(1)),
        _ => None,
    };
    let header = matches!(n.widget, Widget::Grid { header: true, .. });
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
        let rect = match columns {
            // The first row of a table: its texts in the strong colour.
            Some(columns) if header && i < columns => {
                ui.scope(|ui| {
                    ui.visuals_mut().override_text_color = Some(ui.visuals().strong_text_color());
                    node(ui, child, state, options, around)
                })
                .inner
            }
            _ => node(ui, child, state, options, around),
        };
        used = used.union(rect);
        if let Some(columns) = columns
            && (i + 1) % columns == 0
        {
            ui.end_row();
        }
    }
    if options.design && n.children.is_empty() {
        // Room to aim at, and a hint of what the box is for. Inside a use there is nothing to
        // drop on: it says the component is empty.
        let inside = n.id.is_inside_use();
        let (rect, _) = ui.allocate_exact_size(vec2(96.0, 28.0), Sense::hover());
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            if inside { "empty" } else { "drop here" },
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
pub(super) fn place_children(ui: &mut Ui, n: &Node, state: &mut State, options: Options, fit: Fit) {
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
pub(super) fn set_spacing(ui: &mut Ui, spacing: Option<f32>) {
    if let Some(s) = spacing {
        ui.spacing_mut().item_spacing = vec2(s, s);
    }
}

/// Gives a layout's inside the size it was asked for.
pub(super) fn fit_inside(ui: &mut Ui, fit: Fit) {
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
pub(super) fn container(
    ui: &mut Ui,
    n: &Node,
    state: &mut State,
    options: Options,
    fit: Fit,
) -> Rect {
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
pub(super) fn floating(ui: &mut Ui, n: &Node, state: &mut State, options: Options) {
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
pub(super) fn page_holding(tabs: &Node, id: NodeId) -> Option<usize> {
    fn has(n: &Node, id: NodeId) -> bool {
        n.id == id || n.children.iter().any(|c| has(c, id))
    }
    tabs.children.iter().position(|page| has(page, id))
}

/// Each kind of layout draws itself its own way.
pub(super) fn lay_out(
    ui: &mut Ui,
    n: &Node,
    state: &mut State,
    options: Options,
    fit: Fit,
) -> Rect {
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
        Widget::Grid {
            spacing, striped, ..
        } => {
            ui.scope(|ui| {
                fit_inside(ui, fit);
                let gap = spacing.unwrap_or(ui.spacing().item_spacing.x);
                egui::Grid::new(n.id.0)
                    .spacing([gap, gap])
                    .striped(*striped)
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
        Widget::MenuBar if options.design => {
            // A plain row, so that every menu in it can be pointed at.
            ui.horizontal(|ui| {
                fit_inside(ui, fit);
                place_children(ui, n, state, options, fit);
            })
            .response
            .rect
        }
        Widget::MenuBar => {
            egui::MenuBar::new()
                .ui(ui, |ui| {
                    fit_inside(ui, fit);
                    place_children(ui, n, state, options, fit);
                })
                .response
                .rect
        }
        Widget::Menu { title } if options.design => {
            // Drawn open, like a collapsing header, or what is in it couldn't be pointed at.
            ui.group(|ui| {
                ui.vertical(|ui| {
                    fit_inside(ui, fit);
                    ui.strong(title.as_str());
                    ui.separator();
                    place_children(ui, n, state, options, fit);
                })
            })
            .response
            .rect
        }
        Widget::Menu { title } => {
            ui.menu_button(title.as_str(), |ui| {
                place_children(ui, n, state, options, fit);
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
