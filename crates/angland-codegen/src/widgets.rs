//! The code for what is inside a node's wrappers: a widget, or a layout and its children.
//!
//! Each writes the body of a closure that ends in the `Rect` it used, as the designer's
//! renderer does.

use angland_model::{Align, Flow, Node, PanelSide, Size, TextRole, Widget, is_function_path};

use crate::plan::{Plan, limits, number_literal};
use crate::{Around, Out, dim, effective_align, fl, lit, margin, row_cross};

/// How much of a slider's width is taken by the box that shows its number, in points.
const VALUE_BOX: f32 = 60.0;

/// A layout: its padding and frame if it has them, and then the layout itself.
pub(crate) fn container(out: &mut Out, plan: &Plan, n: &Node, width: Size, height: Size) {
    let padding = n.layout.padding;
    let painted = n.style.fill.is_some() || n.style.border.is_some();
    let framed = !padding.is_zero() || painted;
    if framed {
        let fill = n.style.fill.map_or("None".to_owned(), |c| {
            format!(
                "Some(Color32::from_rgb({}, {}, {}))",
                c.0[0], c.0[1], c.0[2]
            )
        });
        let border = n.style.border.map_or("None".to_owned(), |b| {
            format!(
                "Some((Color32::from_rgb({}, {}, {}), {}))",
                b.color.0[0],
                b.color.0[1],
                b.color.0[2],
                fl(b.width)
            )
        });
        out.open(&format!(
            "framed(ui, {}, {fill}, {border}, |ui| {{",
            margin(padding)
        ));
    }
    lay_out(out, plan, n, width, height);
    if framed {
        out.close("})");
    }
}

/// A window or modal dialog, drawn over the rest while its flag is true.
pub(crate) fn floating(out: &mut Out, plan: &Plan, n: &Node) {
    if let Widget::Panel {
        side,
        size,
        resizable,
    } = &n.widget
    {
        let across = matches!(side, PanelSide::Left | PanelSide::Right);
        // egui takes a panel's default size as a width to wrap at, and then fits it to its
        // contents; a size that holds is the contents' smallest size, or an exact one.
        out.line("let frame = egui::Frame::side_top_panel(ui.style());");
        out.line(&format!(
            "let inner = ({} - frame.total_margin().sum()[{}]).max(0.0);",
            fl(*size),
            usize::from(!across)
        ));
        out.open(&format!(
            "egui::Panel::{}(egui::Id::new((\"angland-panel\", {}u64)))",
            side.constructor(),
            n.id.0
        ));
        if *resizable {
            out.line(&format!(".default_size({})", fl(*size)));
            out.line(".resizable(true)");
        } else {
            out.line(&format!(".exact_size({})", fl(*size)));
            out.line(".resizable(false)");
        }
        out.line(".frame(frame)");
        out.open(".show(ui, |ui| {");
        out.line(&format!(
            "ui.set_min_{}(inner);",
            if across { "width" } else { "height" }
        ));
        out.open("ui.vertical(|ui| {");
        place_children(out, plan, n, Size::Natural, Size::Natural);
        out.close("});");
        out.close("});");
        out.dedent();
        return;
    }
    let field = plan.place(n.id);
    out.line(&format!("let mut open = {field};"));
    out.open("if open {");
    // What is drawn over the rest is the context's, not this ui's (the title bar and the room
    // around the contents come from its style), so the context has the document's style for as
    // long as it takes to draw.
    out.line("let style = ui.style().clone();");
    out.line("let ctx = ui.ctx().clone();");
    out.line("let before = ctx.global_style();");
    out.line("ctx.set_global_style(style.clone());");
    match &n.widget {
        Widget::Window { title, .. } => {
            out.open(&format!("egui::Window::new({})", plan.text(title)));
            out.line(&format!(
                ".id(egui::Id::new((\"angland-window\", {}u64)))",
                n.id.0
            ));
            out.line(".frame(egui::Frame::window(&style))");
            out.line(".open(&mut open)");
            out.open(".show(&ctx, |ui| {");
            out.open("ui.vertical(|ui| {");
            place_children(out, plan, n, Size::Natural, Size::Natural);
            out.close("});");
            out.close("});");
            out.dedent();
        }
        Widget::Modal { width, .. } => {
            out.open(&format!(
                "let response = egui::Modal::new(egui::Id::new((\"angland-modal\", {}u64)))",
                n.id.0
            ));
            out.line(".frame(egui::Frame::popup(&style))");
            out.open(".show(&ctx, |ui| {");
            out.line(&format!("ui.set_width({});", fl(width.clamp(80.0, 2000.0))));
            out.open("ui.vertical(|ui| {");
            place_children(out, plan, n, Size::Natural, Size::Natural);
            out.close("});");
            out.close("});");
            out.dedent();
            out.open("if response.should_close() {");
            out.line("open = false;");
            out.close("}");
        }
        _ => {}
    }
    out.line("ctx.set_global_style(before);");
    out.line(&format!("{field} = open;"));
    out.close("}");
}

fn fit(out: &mut Out, width: Size, height: Size) {
    if width != Size::Natural || height != Size::Natural {
        out.line(&format!("fit_inside(ui, {}, {});", dim(width), dim(height)));
    }
}

fn children(out: &mut Out, plan: &Plan, n: &Node) {
    let columns = match n.widget {
        Widget::Grid { columns, .. } => Some(columns.max(1)),
        _ => None,
    };
    let header = matches!(n.widget, Widget::Grid { header: true, .. });
    for (i, child) in n.drawn_in_order().enumerate() {
        match columns {
            Some(columns) if header && i < columns => {
                out.open("ui.scope(|ui| {");
                out.line("ui.visuals_mut().override_text_color = Some(ui.visuals().strong_text_color());");
                out.line(&format!("{};", plan.call(child.id)));
                out.close("});");
            }
            _ => out.line(&format!("{};", plan.call(child.id))),
        }
        if let Some(columns) = columns
            && (i + 1) % columns == 0
        {
            out.line("ui.end_row();");
        }
    }
}

/// The children of a row, column or group, placed as the layout's content settings say.
fn place_children(out: &mut Out, plan: &Plan, n: &Node, width: Size, height: Size) {
    let flow = n.widget.flow().unwrap_or(Flow::Column);
    let along = n.layout.content.along;
    // Spare room only means something when the layout has a size of its own along its length.
    let sized = match flow {
        Flow::Row => matches!(width, Size::Fixed(_) | Size::Fill),
        Flow::Column => matches!(height, Size::Fixed(_) | Size::Fill),
        Flow::Grid => false,
    };
    if sized && matches!(along, Align::Center | Align::End) {
        let place = if along == Align::Center {
            "Center"
        } else {
            "End"
        };
        out.open(&format!(
            "along(ui, {}, {}, Place::{place}, |ui| {{",
            n.id.0,
            flow == Flow::Row
        ));
        out.line("let mut used = Rect::NOTHING;");
        for child in n.drawn_in_order() {
            out.line(&format!("used = used.union({});", plan.call(child.id)));
        }
        out.line("used");
        out.close("});");
    } else {
        children(out, plan, n);
    }
    let inside = Around::of(n);
    if flow == Flow::Row
        && n.children
            .iter()
            .any(|c| matches!(effective_align(c, inside), Align::Center | Align::End))
    {
        out.line(&format!("remember_row_height(ui, {});", n.id.0));
    }
}

fn lay_out(out: &mut Out, plan: &Plan, n: &Node, width: Size, height: Size) {
    match &n.widget {
        Widget::Vertical { spacing } | Widget::Horizontal { spacing } => {
            let call = if matches!(n.widget, Widget::Vertical { .. }) {
                "vertical"
            } else {
                "horizontal"
            };
            // A row that asks for something is laid out from the top, and each item is moved down
            // as far as it asks.
            let call = if call == "horizontal" && !row_cross(n).is_auto() {
                "horizontal_top"
            } else {
                call
            };
            out.open(&format!("ui.{call}(|ui| {{"));
            if let Some(s) = spacing {
                out.line(&format!("set_spacing(ui, {});", fl(*s)));
            }
            fit(out, width, height);
            place_children(out, plan, n, width, height);
            out.close("})");
            out.line(".response");
            out.line(".rect");
        }
        Widget::Group { spacing } => {
            // A group's children stack, whatever way the row or column it sits in runs.
            out.open("ui.group(|ui| {");
            out.open("ui.vertical(|ui| {");
            if let Some(s) = spacing {
                out.line(&format!("set_spacing(ui, {});", fl(*s)));
            }
            fit(out, width, height);
            place_children(out, plan, n, width, height);
            out.close("})");
            out.close("})");
            out.line(".response");
            out.line(".rect");
        }
        Widget::MenuBar => {
            out.open("egui::MenuBar::new().ui(ui, |ui| {");
            fit(out, width, height);
            place_children(out, plan, n, width, height);
            out.close("})");
            out.line(".response");
            out.line(".rect");
        }
        Widget::Menu { title } => {
            out.open(&format!("ui.menu_button({}, |ui| {{", plan.text(title)));
            place_children(out, plan, n, width, height);
            out.close("})");
            out.line(".response");
            out.line(".rect");
        }
        Widget::Grid {
            spacing, striped, ..
        } => {
            out.open("ui.scope(|ui| {");
            fit(out, width, height);
            match spacing {
                Some(s) => out.line(&format!("let gap = {};", fl(*s))),
                None => out.line("let gap = ui.spacing().item_spacing.x;"),
            }
            out.open(&format!(
                "egui::Grid::new({}).spacing([gap, gap]).striped({striped}).show(ui, |ui| {{",
                n.id.0
            ));
            children(out, plan, n);
            out.close("});");
            out.close("})");
            out.line(".response");
            out.line(".rect");
        }
        Widget::Repeat { spacing, .. } => {
            if plan.is_dead(n.id) {
                out.line("ui.label(\"(no list)\").rect");
                return;
            }
            out.open("ui.vertical(|ui| {");
            if let Some(s) = spacing {
                out.line(&format!("set_spacing(ui, {});", fl(*s)));
            }
            fit(out, width, height);
            out.open(&format!("for row in 0..{}.len() {{", plan.list_of(n)));
            out.open("ui.push_id(row, |ui| {");
            children(out, plan, n);
            out.close("});");
            out.close("}");
            out.close("})");
            out.line(".response");
            out.line(".rect");
        }
        Widget::Collapsing { title, open } => {
            out.open(&format!(
                "let response = egui::CollapsingHeader::new({})",
                plan.text(title)
            ));
            out.line(&format!(".id_salt({})", n.id.0));
            out.line(&format!(".default_open({open})"));
            out.open(".show(ui, |ui| {");
            fit(out, width, height);
            children(out, plan, n);
            out.close("});");
            out.dedent();
            out.open("match &response.body_response {");
            out.line("Some(body) => response.header_response.rect.union(body.rect),");
            out.line("None => response.header_response.rect,");
            out.close("}");
        }
        // Drawn over the rest, not here: see `floating`.
        Widget::Window { .. } | Widget::Modal { .. } | Widget::Panel { .. } => {}
        Widget::Tabs { .. } => {
            let field = plan.place(n.id);
            out.open("ui.vertical(|ui| {");
            fit(out, width, height);
            out.open("ui.horizontal_wrapped(|ui| {");
            for (i, page) in n.children.iter().enumerate() {
                out.line(&format!(
                    "ui.selectable_value(&mut {field}, {i}, {});",
                    plan.text(&page.name)
                ));
            }
            out.close("});");
            out.line("ui.separator();");
            out.open(&format!("match {field} {{"));
            for (i, page) in n.children.iter().enumerate() {
                out.line(&format!("{i} => {{ {}; }}", plan.call(page.id)));
            }
            out.line("_ => {}");
            out.close("}");
            out.close("})");
            out.line(".response");
            out.line(".rect");
        }
        Widget::ScrollArea => {
            out.line("let room = ui.available_size();");
            out.line("let mut area = egui::ScrollArea::vertical()");
            out.indent();
            out.line(&format!(".id_salt({})", n.id.0));
            out.line(&format!(
                ".auto_shrink([false, {}]);",
                matches!(height, Size::Natural)
            ));
            out.dedent();
            if let Size::Fixed(w) = width {
                out.line(&format!("area = area.max_width({});", fl(w)));
            }
            match height {
                Size::Fixed(h) => out.line(&format!("area = area.max_height({});", fl(h))),
                Size::Fill => {
                    out.open("if room.y.is_finite() {");
                    out.line("area = area.max_height(room.y);");
                    out.close("}");
                }
                Size::Natural => {}
            }
            out.open("area.show(ui, |ui| {");
            children(out, plan, n);
            out.close("})");
            out.line(".inner_rect");
        }
        _ => out.line("ui.label(\"?\").rect"),
    }
}

/// A widget with nothing inside it, in the size it was asked for.
pub(crate) fn leaf(out: &mut Out, plan: &Plan, n: &Node, parent: Flow, width: Size, height: Size) {
    let sized = width != Size::Natural || height != Size::Natural;
    if sized {
        out.open(&format!(
            "sized_leaf(ui, {}, {}, |ui, w, h| {{",
            dim(width),
            dim(height)
        ));
    } else {
        out.line("let (w, h): (Option<f32>, Option<f32>) = (None, None);");
    }
    let tooltip = !n.tooltip.is_empty();
    if tooltip {
        out.open(&format!(
            "tooltip(ui, {}, {}, |ui| {{",
            n.id.0,
            plan.text_ref(&n.tooltip)
        ));
    }
    // A set of radio buttons names its group itself, since its buttons are not the group.
    let named = !n.accessible_name.is_empty() && !matches!(n.widget, Widget::RadioGroup { .. });
    if named {
        out.open(&format!(
            "accessible(ui, {}, |ui| {{",
            plan.text_ref(&n.accessible_name)
        ));
    }
    body(out, plan, n, parent);
    if named {
        out.close("})");
    }
    if tooltip {
        out.close("})");
    }
    if sized {
        out.close("})");
    }
}

fn items(options: &[String]) -> String {
    let list: Vec<String> = options.iter().map(|o| lit(o)).collect();
    format!("const ITEMS: &[&str] = &[{}];", list.join(", "))
}

/// Writes the items, and says what holds the number of the chosen one: the field itself, or when
/// the field is one of the program's own enums, a number worked out from it.
fn choice_value(out: &mut Out, plan: &Plan, n: &Node, options: &[String], field: &str) -> String {
    out.line(&items(options));
    let Some((ty, variants)) = plan.enum_of(n.id) else {
        out.line(&format!(
            "{field} = {field}.min(ITEMS.len().saturating_sub(1));"
        ));
        return field.to_owned();
    };
    let values: Vec<String> = variants.iter().map(|v| format!("{ty}::{v}")).collect();
    out.line(&format!(
        "const VALUES: &[{ty}] = &[{}];",
        values.join(", ")
    ));
    out.line(&format!(
        "let mut choice: usize = VALUES.iter().position(|v| *v == {field}).unwrap_or(0);"
    ));
    "choice".to_owned()
}

/// Puts the chosen item back in the field, when that is one of the program's own enums.
fn choice_write_back(out: &mut Out, plan: &Plan, n: &Node, field: &str) {
    if plan.enum_of(n.id).is_some() {
        out.line(&format!("{field} = VALUES[choice];"));
    }
}

fn body(out: &mut Out, plan: &Plan, n: &Node, parent: Flow) {
    let field = plan.place(n.id);
    if let Some(line) = plan.prelude(n.id) {
        out.line(line);
    }
    match &n.widget {
        Widget::Label { text, role, look } => {
            let style = match role {
                TextRole::Body => "Body",
                TextRole::Heading => "Heading",
                TextRole::Small => "Small",
                TextRole::Monospace => "Monospace",
            };
            let mut marks = String::new();
            if look.strong {
                marks.push_str(".strong()");
            }
            if look.italic {
                marks.push_str(".italics()");
            }
            if look.underline {
                marks.push_str(".underline()");
            }
            if look.strikethrough {
                marks.push_str(".strikethrough()");
            }
            out.line(&format!(
                "ui.label(egui::RichText::new({}).text_style(egui::TextStyle::{style}){marks}).rect",
                plan.text(text)
            ));
        }
        Widget::RichLabel { runs } => {
            out.open("ui.horizontal_wrapped(|ui| {");
            out.line("ui.spacing_mut().item_spacing.x = 0.0;");
            for run in runs {
                let mut marks = String::new();
                if run.monospace {
                    marks.push_str(".monospace()");
                }
                if run.look.strong {
                    marks.push_str(".strong()");
                }
                if run.look.italic {
                    marks.push_str(".italics()");
                }
                if run.look.underline {
                    marks.push_str(".underline()");
                }
                if run.look.strikethrough {
                    marks.push_str(".strikethrough()");
                }
                if let Some(angland_model::Rgb([r, g, b])) = run.color {
                    marks.push_str(&format!(".color(egui::Color32::from_rgb({r}, {g}, {b}))"));
                }
                if let Some(size) = run.size {
                    marks.push_str(&format!(".size({})", fl(size)));
                }
                if run.link.starts_with("https://") || run.link.starts_with("http://") {
                    out.line(&format!(
                        "ui.hyperlink_to(egui::RichText::new({}){marks}, {});",
                        plan.text(&run.text),
                        lit(&run.link)
                    ));
                } else {
                    out.line(&format!(
                        "ui.label(egui::RichText::new({}){marks});",
                        plan.text(&run.text)
                    ));
                }
            }
            out.close("})");
            out.line(".response");
            out.line(".rect");
        }
        Widget::Button { text, .. } => {
            out.line(&format!("let response = ui.button({});", plan.text(text)));
            if let Some(action) = plan.action(n.id) {
                // A shortcut counts as a click, when the button is shown and not turned off.
                let pressed = plan.shortcut(n.id).map_or(String::new(), |s| {
                    format!(" || (ui.is_enabled() && ui.input_mut(|i| i.consume_shortcut(&{s})))")
                });
                out.open(&format!("if response.clicked(){pressed} {{"));
                out.line(&format!("actions.push(Action::{action});"));
                out.close("}");
            }
            out.line("response.rect");
        }
        Widget::TextEdit {
            hint, multiline, ..
        } => {
            let kind = if *multiline {
                "multiline"
            } else {
                "singleline"
            };
            out.line(&format!(
                "let mut edit = egui::TextEdit::{kind}(&mut {field});"
            ));
            if !hint.is_empty() {
                out.line(&format!("edit = edit.hint_text({});", plan.text(hint)));
            }
            out.line("if let Some(w) = w {");
            out.line("    edit = edit.desired_width(w);");
            out.line("}");
            out.line("if let Some(h) = h {");
            out.line("    edit = edit.min_size(egui::vec2(0.0, h));");
            out.line("}");
            out.line("ui.add(edit).rect");
        }
        Widget::Checkbox { text, .. } => {
            out.line(&format!(
                "ui.checkbox(&mut {field}, {}).rect",
                plan.text(text)
            ));
        }
        Widget::Image { image } => match plan.image(image) {
            Some((path, len)) => {
                out.line(&format!(
                    "ui.add(egui::Image::from_bytes({}, include_bytes!({})).max_size(egui::vec2(w.unwrap_or(f32::INFINITY), h.unwrap_or(f32::INFINITY)))).rect",
                    lit(&format!("bytes://angland/{image}/{len}")),
                    lit(path)
                ));
            }
            None => out.line("ui.weak(\"(no image)\").rect"),
        },
        Widget::ColorPicker { .. } => {
            out.line(&format!(
                "egui::color_picker::color_edit_button_srgb(ui, &mut {field}).rect"
            ));
        }
        Widget::Hyperlink { text, url } => {
            // Only web addresses are opened, as in the designer.
            if url.starts_with("https://") || url.starts_with("http://") {
                out.line(&format!(
                    "ui.hyperlink_to({}, {}).rect",
                    plan.text(text),
                    lit(url)
                ));
            } else {
                out.line(&format!(
                    "ui.label(egui::RichText::new({}).underline()).on_hover_text(\"Not a web address\").rect",
                    plan.text(text)
                ));
            }
        }
        Widget::Slider {
            min,
            max,
            vertical,
            number,
            ..
        } => {
            let (lo, hi) = limits(*min, *max);
            out.line(&format!(
                "let mut slider = egui::Slider::new(&mut {field}, {}..={});",
                number_literal(lo, *number),
                number_literal(hi, *number)
            ));
            if *vertical {
                out.line("slider = slider.vertical();");
                out.open("if let Some(h) = h {");
                out.line(&format!(
                    "ui.spacing_mut().slider_width = (h - {}).max(20.0);",
                    fl(VALUE_BOX)
                ));
                out.close("}");
            } else {
                out.open("if let Some(w) = w {");
                out.line("// The slider's own length, without the box that shows its number.");
                out.line(&format!(
                    "ui.spacing_mut().slider_width = (w - {}).max(20.0);",
                    fl(VALUE_BOX)
                ));
                out.close("}");
            }
            out.line("ui.add(slider).rect");
        }
        Widget::DragValue {
            min,
            max,
            speed,
            number,
            ..
        } => {
            let (lo, hi) = limits(*min, *max);
            out.line(&format!(
                "ui.add(egui::DragValue::new(&mut {field}).range({}..={}).speed({})).rect",
                number_literal(lo, *number),
                number_literal(hi, *number),
                fl(*speed)
            ));
        }
        Widget::ComboBox { options, .. } => {
            let value = choice_value(out, plan, n, options, &field);
            out.line("let mut combo = egui::ComboBox::from_id_salt(");
            out.line(&format!("    {},", n.id.0));
            out.line(&format!(
                ").selected_text({});",
                plan.translated(&format!("ITEMS.get({value}).copied().unwrap_or(\"\")"))
            ));
            out.line("if let Some(w) = w {");
            out.line("    combo = combo.width(w);");
            out.line("}");
            out.open("let response = combo.show_ui(ui, |ui| {");
            out.open("for (i, item) in ITEMS.iter().enumerate() {");
            out.line(&format!(
                "ui.selectable_value(&mut {value}, i, {});",
                plan.translated("*item")
            ));
            out.close("}");
            out.close("});");
            choice_write_back(out, plan, n, &field);
            out.line("response.response.rect");
        }
        Widget::RadioGroup {
            options,
            horizontal,
            ..
        } => {
            let value = choice_value(out, plan, n, options, &field);
            out.open("let radios = |ui: &mut Ui| {");
            out.open("for (i, item) in ITEMS.iter().enumerate() {");
            out.line(&format!(
                "ui.radio_value(&mut {value}, i, {});",
                plan.translated("*item")
            ));
            out.close("}");
            out.close("};");
            let call = if *horizontal {
                "horizontal"
            } else {
                "vertical"
            };
            let named = !n.accessible_name.is_empty();
            if plan.enum_of(n.id).is_some() || named {
                out.line(&format!("let group = ui.{call}(radios).response;"));
                if named {
                    out.line(&format!(
                        "accessible_group(ui, group.id, {});",
                        plan.text_ref(&n.accessible_name)
                    ));
                }
                if plan.enum_of(n.id).is_some() {
                    choice_write_back(out, plan, n, &field);
                }
                out.line("group.rect");
            } else {
                out.line(&format!("ui.{call}(radios).response.rect"));
            }
        }
        Widget::ProgressBar {
            show_percentage, ..
        } => {
            out.line(&format!(
                "let mut bar = egui::ProgressBar::new({field}.clamp(0.0, 1.0));"
            ));
            if *show_percentage {
                out.line("bar = bar.show_percentage();");
            }
            out.line("if let Some(w) = w {");
            out.line("    bar = bar.desired_width(w);");
            out.line("}");
            out.line("if let Some(h) = h {");
            out.line("    bar = bar.desired_height(h);");
            out.line("}");
            out.line("ui.add(bar).rect");
        }
        Widget::Spinner => out.line("ui.add(egui::Spinner::new()).rect"),
        Widget::Separator { vertical } => {
            let dir = if *vertical { "vertical" } else { "horizontal" };
            out.line(&format!("ui.add(egui::Separator::default().{dir}()).rect"));
        }
        Widget::Spacer { size } if parent == Flow::Grid => {
            // egui can't add space in a grid, so the gap is a cell of its own.
            out.line(&format!(
                "ui.allocate_exact_size(egui::vec2({0}, {0}), egui::Sense::hover()).0",
                fl(*size)
            ));
        }
        Widget::Spacer { size } => {
            out.line("let before = ui.next_widget_position();");
            out.line(&format!("ui.add_space({});", fl(*size)));
            out.line("let after = ui.next_widget_position();");
            out.line("// A gap has no widget to measure, so it is the ground the space covered.");
            out.line("Rect::from_two_pos(before, after).expand(3.0)");
        }
        Widget::Custom { function } => {
            let function = function.trim();
            if is_function_path(function) {
                // The program's own code draws in a ui of the size asked for, and what it used is
                // what was placed.
                out.line(&format!(
                    "let rect = ui.scope(|ui| {function}(ui, {})).response.rect;",
                    plan.subject(n.id)
                ));
                out.line(
                    "rect.union(Rect::from_min_size(rect.min, egui::vec2(w.unwrap_or(0.0), h.unwrap_or(0.0))))",
                );
            } else {
                out.line("ui.label(\"(no function)\").rect");
            }
        }
        _ => out.line("ui.label(\"?\").rect"),
    }
}
