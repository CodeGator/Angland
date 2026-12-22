//! The inspector: the selected widget's name and properties.

use angland_model::{
    Align, Border, Condition, Flow, Gate, Kind, NumberType, Prop, Sides, Size, Style, Test,
    TextRole, Theme, ValueKind,
};
use egui::{ComboBox, DragValue, Grid, Ui};

use crate::app::App;
use crate::theme_ui::{base_colors, optional_color, optional_number};

impl App {
    /// Edits the selected widget.
    pub(crate) fn inspector_ui(&mut self, ui: &mut Ui) {
        if self.selection().len() > 1 {
            self.multi_inspector_ui(ui);
            return;
        }
        let Some(id) = self.selected else {
            self.findings_ui(ui, None);
            ui.weak("Select a widget on the canvas or in the list.");
            return;
        };
        self.findings_ui(ui, Some(id));
        let is_root = id == self.top_id();
        if self.selected_use().is_some() {
            self.use_inspector_ui(ui, id);
            ui.separator();
        }
        // What the parent does decides which layout settings mean anything.
        let parent_flow = self
            .doc
            .parent_of(id)
            .and_then(|(parent, _)| self.doc.get(parent))
            .and_then(|p| p.widget.flow());
        // Whether the parent places its children by Align (and if so, in a row): a row, a column or
        // a group, but not a grid, a collapsing header or a scroll area.
        let parent_places = self
            .doc
            .parent_of(id)
            .and_then(|(parent, _)| self.doc.get(parent))
            .and_then(|p| match p.widget.kind() {
                Kind::Horizontal => Some(true),
                Kind::Vertical | Kind::Group => Some(false),
                _ => None,
            });
        let theme_spacing = self.doc.theme.item_spacing;
        let theme = self.doc.theme.clone();
        let images: Vec<String> = self.doc.images.iter().map(|i| i.name.clone()).collect();
        let mut import_image = false;
        let testable = self.doc.testable_bindings_from(Some(id));
        // The Labels a widget can take its accessible name from: the ones in this design (or in
        // this component), with the words they show.
        let mut labels: Vec<(angland_model::NodeId, String)> = Vec::new();
        self.top().walk(&mut |n| {
            if let angland_model::Widget::Label { text, .. } = &n.widget
                && n.id != id
            {
                labels.push((n.id, format!("{}: {text}", n.name)));
            }
        });
        // The properties a check is about are marked, and the one just opened is scrolled to.
        let marked: Vec<&str> = self.findings.properties_of(id).collect();
        let mut focus = self.focus_property.take();
        let Some(node) = self.doc.get_mut(id) else {
            return;
        };
        let places = matches!(
            node.widget.kind(),
            Kind::Vertical | Kind::Horizontal | Kind::Group
        );

        Grid::new("props")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label("Kind");
                ui.label(node.widget.kind().name());
                ui.end_row();

                ui.label("Name");
                ui.text_edit_singleline(&mut node.name);
                ui.end_row();

                if !node.widget.is_container() {
                    ui.label("Tooltip")
                        .on_hover_text("Text shown when the pointer rests on it (in Preview and in the program)");
                    ui.text_edit_singleline(&mut node.tooltip);
                    ui.end_row();

                    property_label(ui, "Accessible name", &marked, &mut focus).on_hover_text(
                        "What a screen reader says for it, where its own text would not do (a picture, a slider, a text box with no hint)",
                    );
                    ui.text_edit_singleline(&mut node.accessible_name);
                    ui.end_row();

                    property_label(ui, "Labelled by", &marked, &mut focus).on_hover_text(
                        "Takes the accessible name from a label, so it stays right when the label's words change or are translated. A name typed above is used instead",
                    );
                    let shown = node
                        .labelled_by
                        .map_or("(none)".to_owned(), |t| {
                            labels
                                .iter()
                                .find(|(l, _)| *l == t)
                                .map_or("(a widget that is gone)".to_owned(), |(_, s)| s.clone())
                        });
                    ComboBox::from_id_salt(("labelled-by", id.0))
                        .selected_text(shown)
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut node.labelled_by, None, "(none)");
                            for (label, text) in &labels {
                                ui.selectable_value(&mut node.labelled_by, Some(*label), text);
                            }
                        });
                    ui.end_row();
                }

                for prop in node.widget.props_mut() {
                    match prop {
                        Prop::Text { label, value } => {
                            property_label(ui, label, &marked, &mut focus);
                            if label == "Shortcut" {
                                // Said as it is typed: a mistake is ignored when the program runs.
                                ui.vertical(|ui| {
                                    ui.text_edit_singleline(value)
                                        .on_hover_text("Such as Ctrl+S or F5");
                                    if !value.trim().is_empty()
                                        && let Err(why) = angland_model::parse_shortcut(value)
                                    {
                                        ui.colored_label(
                                            ui.visuals().warn_fg_color,
                                            format!("Not used: {why}"),
                                        );
                                    }
                                });
                            } else {
                                ui.text_edit_singleline(value);
                            }
                        }
                        Prop::Flag { label, value } => {
                            ui.label(label);
                            ui.checkbox(value, "");
                        }
                        Prop::Number {
                            label,
                            value,
                            min,
                            max,
                            speed,
                        } => {
                            ui.label(label);
                            ui.add(DragValue::new(value).range(min..=max).speed(speed));
                        }
                        Prop::Count {
                            label,
                            value,
                            min,
                            max,
                        } => {
                            ui.label(label);
                            ui.add(DragValue::new(value).range(min..=max));
                        }
                        Prop::OptionalNumber {
                            label,
                            value,
                            min,
                            max,
                            speed,
                        } => {
                            ui.label(label);
                            ui.horizontal(|ui| {
                                let mut own = value.is_some();
                                let toggle = ui
                                    .checkbox(&mut own, "")
                                    .on_hover_text("Off: whatever the theme says");
                                if toggle.changed() {
                                    *value = own.then_some(theme_spacing);
                                }
                                match value {
                                    Some(v) => {
                                        ui.add(DragValue::new(v).range(min..=max).speed(speed));
                                    }
                                    None => {
                                        ui.weak("from the theme");
                                    }
                                }
                            });
                        }
                        Prop::Color { label, value } => {
                            ui.label(label);
                            egui::color_picker::color_edit_button_srgb(ui, &mut value.0);
                        }
                        Prop::Side { label, value } => {
                            ui.label(label);
                            ComboBox::from_id_salt(("side", id.0))
                                .selected_text(value.name())
                                .show_ui(ui, |ui| {
                                    for side in angland_model::PanelSide::ALL {
                                        ui.selectable_value(value, side, side.name());
                                    }
                                });
                        }
                        Prop::Role { label, value } => {
                            ui.label(label);
                            ComboBox::from_id_salt(("role", id.0))
                                .selected_text(value.name())
                                .show_ui(ui, |ui| {
                                    for role in TextRole::ALL {
                                        ui.selectable_value(value, role, role.name());
                                    }
                                });
                        }
                        Prop::NumberKind { label, value } => {
                            ui.label(label).on_hover_text(
                                "The Rust type generated code keeps the value in. The designer's preview always uses f32.",
                            );
                            ComboBox::from_id_salt(("number", id.0))
                                .selected_text(value.rust())
                                .show_ui(ui, |ui| {
                                    for t in NumberType::ALL {
                                        ui.selectable_value(value, t, t.rust());
                                    }
                                });
                        }
                        Prop::Runs { label, value } => {
                            ui.label(label);
                            runs_ui(ui, id.0, value);
                        }
                        Prop::Lines { label, value } => {
                            ui.label(label).on_hover_text("One item to a line");
                            let mut text = value.join("\n");
                            let edit = egui::TextEdit::multiline(&mut text).desired_rows(4);
                            if ui.add(edit).changed() {
                                *value = if text.is_empty() {
                                    Vec::new()
                                } else {
                                    text.split('\n').map(str::to_owned).collect()
                                };
                            }
                        }
                    }
                    ui.end_row();
                }
            });

        if matches!(node.widget, angland_model::Widget::Image { .. }) {
            ui.add_space(4.0);
            if ui
                .button("Keep a picture in the document…")
                .on_hover_text("PNG or JPEG, up to 4 MB. Name it above to use one already kept.")
                .clicked()
            {
                import_image = true;
            }
            if !images.is_empty() {
                ui.weak(format!("Kept: {}", images.join(", ")));
            }
        }

        if !node.widget.is_floating() {
            ui.add_space(8.0);
            ui.separator();
            ui.strong("Behaviour");
            ui.weak("Hidden widgets take no room; widgets that are off are greyed. Both show, dimmed, in Design.");
            ui.add_space(2.0);
            Grid::new("behaviour")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    property_label(ui, "Shown", &marked, &mut focus);
                    gate_row(ui, ("visible", id.0), &mut node.visible, &testable);
                    property_label(ui, "Enabled", &marked, &mut focus);
                    gate_row(ui, ("enabled", id.0), &mut node.enabled, &testable);
                });
        }

        ui.add_space(8.0);
        ui.separator();
        ui.strong("Layout");
        ui.add_space(2.0);
        let is_layout = node.widget.is_container();
        Grid::new("layout")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                size_row(ui, "Width", id.0, &mut node.layout.width);
                size_row(ui, "Height", id.0, &mut node.layout.height);
                // In a row, column or group only: a grid's cells have nothing to align to.
                if let Some(row) = parent_places {
                    ui.label("Align").on_hover_text(if row {
                        "Where it sits up and down in its row, over what the row asks. It only shows when the row is taller than it."
                    } else {
                        "Where it sits across its column, over what the column asks. It only shows when the column is wider than it: give it a Fixed or Fill width."
                    });
                    ComboBox::from_id_salt(("align", id.0))
                        .selected_text(node.layout.align.name_on(!row))
                        .show_ui(ui, |ui| {
                            for a in Align::ALL {
                                ui.selectable_value(&mut node.layout.align, a, a.name_on(!row));
                            }
                        });
                    ui.end_row();
                }
                sides_rows(ui, "Margin", &mut node.layout.margin);
                if is_layout {
                    sides_rows(ui, "Padding", &mut node.layout.padding);
                }
            });
        if parent_flow == Some(Flow::Grid) {
            ui.weak("In a grid, Fill is the same as Natural.");
        }
        if let Some(flow @ (Flow::Row | Flow::Column)) = node.widget.flow().filter(|_| places) {
            let row = flow == Flow::Row;
            ui.add_space(8.0);
            ui.separator();
            ui.strong("Content");
            ui.weak("Where what is inside sits.");
            ui.add_space(2.0);
            Grid::new("content")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Along").on_hover_text(if row {
                        "Where the row's items sit as a group, left to right. It needs the row to be wider than them: give it a Fixed or Fill width."
                    } else {
                        "Where the column's items sit as a group, top to bottom. It needs the column to be taller than them: give it a Fixed or Fill height."
                    });
                    ComboBox::from_id_salt(("along", id.0))
                        .selected_text(node.layout.content.along.name_on(row))
                        .show_ui(ui, |ui| {
                            for a in Align::ALL {
                                ui.selectable_value(&mut node.layout.content.along, a, a.name_on(row));
                            }
                        });
                    ui.end_row();
                    ui.label("Across").on_hover_text(
                        "Where each item sits across the layout, unless it has an Align of its own.",
                    );
                    ComboBox::from_id_salt(("across", id.0))
                        .selected_text(node.layout.content.across.name_on(!row))
                        .show_ui(ui, |ui| {
                            for a in Align::ALL {
                                ui.selectable_value(&mut node.layout.content.across, a, a.name_on(!row));
                            }
                        });
                    ui.end_row();
                });
        }

        ui.add_space(8.0);
        ui.separator();
        ui.strong("Style");
        ui.weak("Over the theme. Text and corners pass down to what is inside.");
        ui.add_space(2.0);
        let has_body = node.widget.kind().has_body();
        let (.., text, fill) = base_colors(theme.base);
        Grid::new("style")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                optional_color(ui, "Text color", &mut node.style.text_color, text);
                optional_number(
                    ui,
                    "Text size",
                    &mut node.style.text_size,
                    theme.text.body,
                    Theme::TEXT_RANGE.0..=Theme::TEXT_RANGE.1,
                );
                optional_number(
                    ui,
                    "Corners",
                    &mut node.style.rounding,
                    theme.rounding,
                    0.0..=Style::ROUNDING_MAX,
                );
                if has_body {
                    optional_color(ui, "Fill", &mut node.style.fill, fill);
                    ui.label("Border");
                    ui.horizontal(|ui| {
                        let mut on = node.style.border.is_some();
                        if ui.checkbox(&mut on, "").changed() {
                            node.style.border = on.then_some(Border {
                                color: theme.accent,
                                width: 1.0,
                            });
                        }
                        match &mut node.style.border {
                            Some(b) => {
                                egui::color_picker::color_edit_button_srgb(ui, &mut b.color.0);
                                ui.add(
                                    DragValue::new(&mut b.width)
                                        .range(0.0..=Style::BORDER_MAX)
                                        .speed(0.1)
                                        .suffix(" pt"),
                                );
                            }
                            None => {
                                ui.weak("none");
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        if !has_body {
            ui.weak("This widget has no body to fill or outline.");
        }
        if !node.style.is_default() && ui.small_button("Clear style").clicked() {
            node.style = Style::default();
        }

        ui.add_space(8.0);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!is_root, egui::Button::new("Move up"))
                .clicked()
            {
                self.shift_selected(-1);
            }
            if ui
                .add_enabled(!is_root, egui::Button::new("Move down"))
                .clicked()
            {
                self.shift_selected(1);
            }
            if ui
                .add_enabled(!is_root, egui::Button::new("Duplicate"))
                .clicked()
            {
                self.duplicate_selected();
            }
            if ui
                .add_enabled(!is_root, egui::Button::new("Delete"))
                .clicked()
            {
                self.delete_selected();
            }
        });
        if import_image {
            self.import_image(ui.ctx());
        }
    }
}

impl App {
    /// Several widgets are selected: what they share (size, margin, text and fill) is edited
    /// here, and what is changed is set on all of them. The rest is for one widget at a time.
    fn multi_inspector_ui(&mut self, ui: &mut Ui) {
        let ids = self.selection();
        let Some(primary) = self.selected.and_then(|id| self.doc.get(id)) else {
            return;
        };
        let (was_layout, was_style) = (primary.layout, primary.style);
        let (mut layout, mut style) = (was_layout, was_style);
        let theme = self.doc.theme.clone();
        let has_body = ids.iter().any(|id| {
            self.doc
                .get(*id)
                .is_some_and(|n| n.widget.kind().has_body())
        });

        ui.strong(format!("{} widgets selected", ids.len()));
        ui.weak("What you change below is set on all of them. It starts from the widget you picked last.");
        ui.add_space(8.0);
        ui.separator();
        ui.strong("Layout");
        ui.add_space(2.0);
        Grid::new("multi-layout")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                size_row(ui, "Width", 0, &mut layout.width);
                size_row(ui, "Height", 1, &mut layout.height);
                sides_rows(ui, "Margin", &mut layout.margin);
            });
        ui.add_space(8.0);
        ui.separator();
        ui.strong("Style");
        ui.add_space(2.0);
        let (.., text, fill) = base_colors(theme.base);
        Grid::new("multi-style")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                optional_color(ui, "Text color", &mut style.text_color, text);
                optional_number(
                    ui,
                    "Text size",
                    &mut style.text_size,
                    theme.text.body,
                    Theme::TEXT_RANGE.0..=Theme::TEXT_RANGE.1,
                );
                optional_number(
                    ui,
                    "Corners",
                    &mut style.rounding,
                    theme.rounding,
                    0.0..=Style::ROUNDING_MAX,
                );
                if has_body {
                    optional_color(ui, "Fill", &mut style.fill, fill);
                }
            });

        apply_common(
            &mut self.doc,
            &ids,
            (was_layout, was_style),
            (layout, style),
        );

        ui.add_space(8.0);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui.button("Duplicate").clicked() {
                self.duplicate_selected();
            }
            if ui.button("Delete").clicked() {
                self.delete_selected();
            }
            if ui.button("Select only the last").clicked() {
                self.select_only(self.selected);
            }
        });
        ui.weak("Drag one of them to move them all.");
    }
}

/// Sets on every widget in `ids` what was changed between `was` and `now` (the shared settings:
/// size, margin, text and fill), leaving the rest of each as it is.
fn apply_common(
    doc: &mut angland_model::Document,
    ids: &[angland_model::NodeId],
    was: (angland_model::Layout, Style),
    now: (angland_model::Layout, Style),
) {
    let ((was_layout, was_style), (layout, style)) = (was, now);
    for id in ids {
        let Some(node) = doc.get_mut(*id) else {
            continue;
        };
        if layout.width != was_layout.width {
            node.layout.width = layout.width;
        }
        if layout.height != was_layout.height {
            node.layout.height = layout.height;
        }
        if layout.margin != was_layout.margin {
            node.layout.margin = layout.margin;
        }
        if style.text_color != was_style.text_color {
            node.style.text_color = style.text_color;
        }
        if style.text_size != was_style.text_size {
            node.style.text_size = style.text_size;
        }
        if style.rounding != was_style.rounding {
            node.style.rounding = style.rounding;
        }
        if style.fill != was_style.fill && node.widget.kind().has_body() {
            node.style.fill = style.fill;
        }
    }
}

/// A size: Natural, Fixed (with its number) or Fill.
fn size_row(ui: &mut Ui, label: &str, id: u64, size: &mut Size) {
    ui.label(label);
    ui.horizontal(|ui| {
        ComboBox::from_id_salt((label, id))
            .selected_text(size.name())
            .width(80.0)
            .show_ui(ui, |ui| {
                for kind in [Size::Natural, Size::Fixed(0.0), Size::Fill] {
                    let chosen = size.name() == kind.name();
                    if ui.selectable_label(chosen, kind.name()).clicked() && !chosen {
                        *size = size.with_kind_of(kind);
                    }
                }
            });
        if let Size::Fixed(value) = size {
            ui.add(
                DragValue::new(value)
                    .range(1.0..=Size::MAX_FIXED)
                    .speed(1.0)
                    .suffix(" pt"),
            );
        }
    });
    ui.end_row();
}

/// A distance on each side: left, top, right, bottom.
fn sides_rows(ui: &mut Ui, label: &str, sides: &mut Sides) {
    let field = |ui: &mut Ui, name: &str, value: &mut f32| {
        ui.label(egui::RichText::new(name).weak().small());
        ui.add(DragValue::new(value).range(0.0..=Sides::MAX).speed(0.5));
    };
    ui.label(label);
    ui.horizontal(|ui| {
        field(ui, "L", &mut sides.left);
        field(ui, "T", &mut sides.top);
        field(ui, "R", &mut sides.right);
        field(ui, "B", &mut sides.bottom);
    });
    ui.end_row();
}

/// One row of the Behaviour section: "always", "never", or "when a value passes a test".
/// A property's name, marked if a check is about it, and scrolled into view if it is the one the
/// user just came for.
fn property_label(
    ui: &mut Ui,
    label: &str,
    marked: &[&str],
    focus: &mut Option<&'static str>,
) -> egui::Response {
    let response = if marked.contains(&label) {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!("{} {label}", egui_phosphor::regular::WARNING),
        )
    } else {
        ui.label(label)
    };
    if *focus == Some(label) {
        response.scroll_to_me(Some(egui::Align::Center));
        *focus = None;
    }
    response
}

fn gate_row(ui: &mut Ui, salt: (&str, u64), gate: &mut Gate, testable: &[(String, ValueKind)]) {
    ui.vertical(|ui| {
        let name = match gate {
            Gate::Always => "Always",
            Gate::Never => "Never",
            Gate::When(_) => "When…",
        };
        ComboBox::from_id_salt(salt)
            .selected_text(name)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(*gate == Gate::Always, "Always")
                    .clicked()
                {
                    *gate = Gate::Always;
                }
                if ui.selectable_label(*gate == Gate::Never, "Never").clicked() {
                    *gate = Gate::Never;
                }
                let when = matches!(gate, Gate::When(_));
                if ui
                    .add_enabled(
                        !testable.is_empty(),
                        egui::Button::selectable(when, "When…"),
                    )
                    .on_disabled_hover_text("No widget has a value to test yet")
                    .clicked()
                    && !when
                    && let Some((binding, kind)) = testable.first()
                {
                    *gate = Gate::When(Condition {
                        binding: binding.clone(),
                        test: first_test(*kind),
                        value: String::new(),
                    });
                }
            });
        let Gate::When(c) = gate else {
            return;
        };
        let kind = testable
            .iter()
            .find(|(b, _)| *b == c.binding.trim())
            .map(|(_, k)| *k);
        ComboBox::from_id_salt((salt.0, salt.1, "binding"))
            .selected_text(if c.binding.is_empty() {
                "(a value)"
            } else {
                &c.binding
            })
            .show_ui(ui, |ui| {
                for (binding, kind) in testable {
                    if ui
                        .selectable_label(c.binding == *binding, binding)
                        .clicked()
                    {
                        c.binding.clone_from(binding);
                        if !c.test.applies_to(*kind) {
                            c.test = first_test(*kind);
                        }
                    }
                }
            });
        match kind {
            Some(kind) => {
                ComboBox::from_id_salt((salt.0, salt.1, "test"))
                    .selected_text(c.test.name())
                    .show_ui(ui, |ui| {
                        for test in Test::ALL.into_iter().filter(|t| t.applies_to(kind)) {
                            ui.selectable_value(&mut c.test, test, test.name());
                        }
                    });
                if c.test.needs_value() {
                    ui.text_edit_singleline(&mut c.value);
                    if let Err(why) = c.check(Some(kind)) {
                        ui.colored_label(ui.visuals().warn_fg_color, why);
                    }
                }
            }
            None => {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "No widget keeps this value, so the condition is ignored.",
                );
            }
        }
    });
    ui.end_row();
}

/// The test a condition starts as for a value of `kind`.
fn first_test(kind: ValueKind) -> Test {
    Test::ALL
        .into_iter()
        .find(|t| t.applies_to(kind))
        .unwrap_or_default()
}

// Edits the runs of a rich label: the text of each, how it is marked, its colour and size, and
/// the order they come in.
fn runs_ui(ui: &mut Ui, id: u64, runs: &mut Vec<angland_model::Run>) {
    use angland_model::{Rgb, Run};
    ui.vertical(|ui| {
        let (mut up, mut down, mut remove) = (None, None, None);
        let count = runs.len();
        for (i, run) in runs.iter_mut().enumerate() {
            ui.push_id((id, i), |ui| {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(
                        egui::TextEdit::singleline(&mut run.text)
                            .desired_width(f32::INFINITY)
                            .hint_text("Text"),
                    );
                    ui.horizontal(|ui| {
                        let marks = [
                            ("B", "Bold", &mut run.look.strong),
                            ("I", "Italic", &mut run.look.italic),
                            ("U", "Underline", &mut run.look.underline),
                            ("S", "Strikethrough", &mut run.look.strikethrough),
                            ("M", "Monospace", &mut run.monospace),
                        ];
                        for (name, tip, on) in marks {
                            if ui.selectable_label(*on, name).on_hover_text(tip).clicked() {
                                *on = !*on;
                            }
                        }
                    });
                    ui.add(
                        egui::TextEdit::singleline(&mut run.link)
                            .desired_width(f32::INFINITY)
                            .hint_text("Link (https://…), if it is one"),
                    );
                    ui.horizontal(|ui| {
                        let mut own = run.color.is_some();
                        if ui
                            .checkbox(&mut own, "")
                            .on_hover_text("Off: the colour the text has anyway")
                            .changed()
                        {
                            run.color = own.then_some(Rgb::new(200, 60, 60));
                        }
                        match &mut run.color {
                            Some(c) => {
                                egui::color_picker::color_edit_button_srgb(ui, &mut c.0);
                            }
                            None => {
                                ui.weak("colour");
                            }
                        }
                        let mut own = run.size.is_some();
                        if ui
                            .checkbox(&mut own, "")
                            .on_hover_text("Off: the size the text has anyway")
                            .changed()
                        {
                            run.size = own.then_some(14.0);
                        }
                        match &mut run.size {
                            Some(s) => {
                                ui.add(DragValue::new(s).range(Run::SIZES.0..=Run::SIZES.1));
                            }
                            None => {
                                ui.weak("size");
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                i > 0,
                                egui::Button::new(egui_phosphor::regular::ARROW_UP).small(),
                            )
                            .on_hover_text("Move earlier")
                            .clicked()
                        {
                            up = Some(i);
                        }
                        if ui
                            .add_enabled(
                                i + 1 < count,
                                egui::Button::new(egui_phosphor::regular::ARROW_DOWN).small(),
                            )
                            .on_hover_text("Move later")
                            .clicked()
                        {
                            down = Some(i);
                        }
                        if ui
                            .add_enabled(
                                count > 1,
                                egui::Button::new(egui_phosphor::regular::X).small(),
                            )
                            .on_hover_text("Remove this run")
                            .clicked()
                        {
                            remove = Some(i);
                        }
                    });
                })
            });
        }
        if let Some(i) = up {
            runs.swap(i, i - 1);
        } else if let Some(i) = down {
            runs.swap(i, i + 1);
        } else if let Some(i) = remove {
            runs.remove(i);
        }
        if ui
            .add_enabled(runs.len() < Run::MAX, egui::Button::new("Add a run"))
            .clicked()
        {
            runs.push(Run::plain("text"));
        }
    });
}

#[cfg(test)]
mod tests {
    use angland_model::{Document, Kind, Rgb, Size, Style};

    use super::*;

    #[test]
    fn only_what_was_changed_reaches_the_others_and_a_fill_only_a_widget_with_a_body() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut ids = Vec::new();
        for (i, kind) in [Kind::Button, Kind::Label, Kind::TextEdit]
            .into_iter()
            .enumerate()
        {
            let mut node = doc.create(kind);
            node.layout.height = Size::Fixed(10.0 * (i + 1) as f32);
            ids.push(node.id);
            doc.insert(root, i, node).unwrap();
        }
        let was = (doc.get(ids[0]).unwrap().layout, Style::default());
        let mut layout = was.0;
        layout.width = Size::Fixed(200.0);
        let style = Style {
            fill: Some(Rgb::new(1, 2, 3)),
            text_size: Some(20.0),
            ..Style::default()
        };
        apply_common(&mut doc, &ids, was, (layout, style));
        for (i, id) in ids.iter().enumerate() {
            let n = doc.get(*id).unwrap();
            assert_eq!(n.layout.width, Size::Fixed(200.0));
            // Their own heights were not touched.
            assert_eq!(n.layout.height, Size::Fixed(10.0 * (i + 1) as f32));
            assert_eq!(n.style.text_size, Some(20.0));
        }
        // A label has no body to fill.
        assert_eq!(doc.get(ids[0]).unwrap().style.fill, Some(Rgb::new(1, 2, 3)));
        assert_eq!(doc.get(ids[1]).unwrap().style.fill, None);
        assert_eq!(doc.get(ids[2]).unwrap().style.fill, Some(Rgb::new(1, 2, 3)));
    }
}
