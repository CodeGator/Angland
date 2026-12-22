//! The widgets that hold no others.

use super::*;

/// A widget with nothing inside it, and the tooltip it was given, which shows in the preview. (On
/// the canvas the pointer is for selecting.)
pub(super) fn leaf(
    ui: &mut Ui,
    n: &Node,
    state: &mut State,
    options: Options,
    parent: Flow,
    w: Option<f32>,
    h: Option<f32>,
) -> Rect {
    // The id the widget about to be drawn is given, which is how it is found again.
    let (first, before) = (ui.next_auto_id(), widgets_so_far(ui));
    let rect = leaf_body(ui, n, state, options, parent, w, h);
    if !n.accessible_name.is_empty() && !matches!(n.widget, Widget::RadioGroup { .. }) {
        name_for_screen_reader(ui, before, first, &n.accessible_name);
    }
    if !n.tooltip.is_empty() && !options.design {
        // Over the widget, which still gets its own hovering and clicks.
        let id = ui.id().with(("angland-tooltip", n.id));
        ui.interact(rect, id, Sense::hover())
            .on_hover_text(n.tooltip.as_str());
    }
    rect
}

/// How many widgets (and uis) have been put down so far this pass in the layer `ui` draws in.
pub(super) fn widgets_so_far(ui: &Ui) -> usize {
    ui.ctx()
        .viewport(|v| v.this_pass.widgets.get_layer(ui.layer_id()).count())
}

/// Gives the widget drawn since `before` widgets had been put down the name a screen reader
/// says: the first that can be used (clicked, dragged or focused), or else the one that was
/// first given an id by `ui`, which is how a picture or a bar is found. Does nothing if neither
/// was drawn.
pub(super) fn name_for_screen_reader(ui: &Ui, before: usize, first: egui::Id, name: &str) {
    let found = ui.ctx().viewport(|v| {
        let widgets = &v.this_pass.widgets;
        widgets
            .get_layer(ui.layer_id())
            .skip(before)
            .find(|w| w.sense.interactive() || w.sense.is_focusable())
            .map(|w| w.id)
            .or_else(|| widgets.contains(first).then_some(first))
    });
    if let Some(id) = found {
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_label(name));
    }
}

/// What the widget itself draws. `w` and `h` are the size it is to be, where one was set.
pub(super) fn leaf_body(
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
        Widget::RichLabel { runs } => {
            // Runs one after another with no gap, wrapping where the line runs out.
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for run in runs {
                    let mut rich = egui::RichText::new(run.text.as_str());
                    if run.monospace {
                        rich = rich.monospace();
                    }
                    if run.look.strong {
                        rich = rich.strong();
                    }
                    if run.look.italic {
                        rich = rich.italics();
                    }
                    if run.look.underline {
                        rich = rich.underline();
                    }
                    if run.look.strikethrough {
                        rich = rich.strikethrough();
                    }
                    if let Some(angland_model::Rgb([r, g, b])) = run.color {
                        rich = rich.color(Color32::from_rgb(r, g, b));
                    }
                    if let Some(size) = run.size {
                        rich = rich.size(size);
                    }
                    if run.link.starts_with("https://") || run.link.starts_with("http://") {
                        ui.hyperlink_to(rich, run.link.as_str());
                    } else {
                        ui.label(rich);
                    }
                }
            })
            .response
            .rect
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
            let group = if *horizontal {
                ui.horizontal(&mut radios).response
            } else {
                ui.vertical(&mut radios).response
            };
            if !n.accessible_name.is_empty() {
                // The buttons are the group's own: the name belongs to the set of them.
                ui.ctx().accesskit_node_builder(group.id, |node| {
                    node.set_role(egui::accesskit::Role::RadioGroup);
                    node.set_label(n.accessible_name.as_str());
                });
            }
            state.values.choices.insert(key, now);
            group.rect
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
pub(super) const VALUE_BOX: f32 = 60.0;

/// An ordered range that is never empty, whatever was typed.
pub(super) fn limits(min: f32, max: f32) -> (f64, f64) {
    let (lo, hi) = (f64::from(min.min(max)), f64::from(min.max(max)));
    if hi > lo { (lo, hi) } else { (lo, lo + 1.0) }
}
