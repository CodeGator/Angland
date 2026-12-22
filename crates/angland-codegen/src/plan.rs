//! Deciding the names before any code is written: the state's fields, the actions, the functions.

use std::collections::{HashMap, HashSet};

use angland_model::{
    Condition, Document, Gate, Node, NodeId, NumberType, Test, ValueKind, Widget, is_binding_path,
    is_function_path, is_type_path, is_variant_name,
};

use crate::names::{Unique, camel, snake};
use crate::{Out, Warning, fl};

/// What a value is, which decides its Rust type.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Ty {
    Text,
    Flag,
    Number(NumberType),
    /// A colour, as red, green and blue.
    Color,
    Choice,
    /// One of the program's own enums, by the path to its type.
    Enum(String),
}

impl Ty {
    fn rust(&self) -> String {
        match self {
            Ty::Text => "String".to_owned(),
            Ty::Flag => "bool".to_owned(),
            Ty::Color => "[u8; 3]".to_owned(),
            Ty::Number(t) => t.rust().to_owned(),
            Ty::Choice => "usize".to_owned(),
            Ty::Enum(path) => path.clone(),
        }
    }

    fn suffix(&self) -> String {
        match self {
            Ty::Text => "text".to_owned(),
            Ty::Flag => "flag".to_owned(),
            Ty::Color => "color".to_owned(),
            Ty::Number(t) => t.rust().to_owned(),
            Ty::Choice | Ty::Enum(_) => "choice".to_owned(),
        }
    }
}

/// A number as a literal of `t`: a fraction for a float, and for a whole-number type the nearest
/// whole number that fits.
pub(crate) fn number_literal(v: f32, t: NumberType) -> String {
    if t.is_float() {
        return fl(v);
    }
    let (lo, hi) = t.whole_range();
    #[allow(clippy::cast_possible_truncation)]
    let whole = if v.is_finite() { v.round() as i64 } else { 0 };
    whole.clamp(lo, hi).to_string()
}

struct Field {
    name: String,
    ty: Ty,
    init: String,
    /// Which widget came first, to keep fields in the order of the design.
    order: usize,
}

/// The names for one document.
pub(crate) struct Plan {
    fields: Vec<Field>,
    node_field: HashMap<NodeId, String>,
    actions: Vec<String>,
    node_action: HashMap<NodeId, String>,
    functions: HashMap<NodeId, String>,
    pub(crate) warnings: Vec<Warning>,
    /// The type the bindings are fields of, when the document names one.
    root: Option<String>,
    /// The program's function that translates the text the user reads, when the document names one.
    translate: Option<String>,
    /// For each choice widget that keeps an enum of the program's own: its type and the variant
    /// of each item.
    enums: HashMap<NodeId, (String, Vec<String>)>,
    /// Where each widget's value is: a place in the state, or a variable of its own.
    place: HashMap<NodeId, String>,
    /// The Rust condition for each widget's visibility (`true`) or being enabled (`false`), where
    /// it is not simply always.
    gates: HashMap<(NodeId, bool), String>,
    /// Each picture of the document: the file it is written to, relative to the code, and how
    /// many bytes it is.
    images: HashMap<String, (String, usize)>,
    /// The line that makes a widget's own variable, for a widget with no field to keep its value in.
    prelude: HashMap<NodeId, String>,
    /// For each widget inside repeated rows, the path of the list they repeat for.
    rows: HashMap<NodeId, String>,
    /// Repeated rows that can't be drawn (no root type, or no usable list); what is in them is
    /// left out of everything.
    dead: HashSet<NodeId>,
    /// The actions that say which row they came from.
    row_actions: HashSet<String>,
    /// The Rust for the keyboard shortcut of each button that has a usable one.
    shortcuts: HashMap<NodeId, String>,
}

/// The range a slider or drag value runs over, never empty, whatever was typed.
pub(crate) fn limits(min: f32, max: f32) -> (f32, f32) {
    let (lo, hi) = (min.min(max), min.max(max));
    if lo.is_finite() && hi.is_finite() && hi > lo {
        (lo, hi)
    } else if lo.is_finite() {
        (lo, lo + 1.0)
    } else {
        (0.0, 1.0)
    }
}

/// What a widget keeps in the state: its kind of value, the name it was bound to and where it
/// starts.
fn value_of<'a>(
    n: &'a Node,
    enums: &HashMap<NodeId, (String, Vec<String>)>,
) -> Option<(Ty, &'a str, String)> {
    let widget = &n.widget;
    Some(match widget {
        Widget::TextEdit { binding, .. } => (Ty::Text, binding, "String::new()".to_owned()),
        Widget::Checkbox { binding, .. } => (Ty::Flag, binding, "false".to_owned()),
        Widget::Window { binding, open, .. } | Widget::Modal { binding, open, .. } => {
            (Ty::Flag, binding, open.to_string())
        }
        Widget::Tabs {
            binding, selected, ..
        } => (
            Ty::Choice,
            binding,
            (*selected)
                .min(n.children.len().saturating_sub(1))
                .to_string(),
        ),
        Widget::ColorPicker { binding, value } => (
            Ty::Color,
            binding,
            format!("[{}, {}, {}]", value.0[0], value.0[1], value.0[2]),
        ),
        Widget::Slider {
            binding,
            min,
            max,
            value,
            number,
            ..
        }
        | Widget::DragValue {
            binding,
            min,
            max,
            value,
            number,
            ..
        } => {
            let (lo, hi) = limits(*min, *max);
            let v = if value.is_finite() {
                value.clamp(lo, hi)
            } else {
                lo
            };
            (Ty::Number(*number), binding, number_literal(v, *number))
        }
        Widget::ComboBox {
            binding,
            options,
            selected,
            ..
        }
        | Widget::RadioGroup {
            binding,
            options,
            selected,
            ..
        } => {
            let at = (*selected).min(options.len().saturating_sub(1));
            match enums.get(&n.id) {
                Some((ty, variants)) => (
                    Ty::Enum(ty.clone()),
                    binding,
                    format!("{ty}::{}", variants[at]),
                ),
                None => (Ty::Choice, binding, at.to_string()),
            }
        }
        Widget::ProgressBar { binding, value, .. } => {
            let v = if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                0.0
            };
            (Ty::Number(NumberType::F32), binding, fl(v))
        }
        _ => return None,
    })
}

fn nodes<'a>(n: &'a Node, dead: &HashSet<NodeId>, out: &mut Vec<&'a Node>) {
    out.push(n);
    if dead.contains(&n.id) {
        return;
    }
    for c in &n.children {
        nodes(c, dead, out);
    }
}

impl Plan {
    pub(crate) fn new(doc: &Document) -> Self {
        let mut plan = Plan {
            fields: Vec::new(),
            node_field: HashMap::new(),
            actions: Vec::new(),
            node_action: HashMap::new(),
            functions: HashMap::new(),
            warnings: Vec::new(),
            root: None,
            translate: None,
            enums: HashMap::new(),
            place: HashMap::new(),
            prelude: HashMap::new(),
            images: HashMap::new(),
            gates: HashMap::new(),
            rows: HashMap::new(),
            dead: HashSet::new(),
            row_actions: HashSet::new(),
            shortcuts: HashMap::new(),
        };

        if !doc.root_type.trim().is_empty() {
            if is_type_path(doc.root_type.trim()) {
                plan.root = Some(doc.root_type.trim().to_owned());
            } else {
                plan.warn(None, format!(
                    "The root type \"{}\" is not a path to a type (such as crate::Settings), so the code makes a State of its own.",
                    doc.root_type
                ));
            }
        }
        if !doc.translate_with.trim().is_empty() {
            if is_type_path(doc.translate_with.trim()) {
                plan.translate = Some(doc.translate_with.trim().to_owned());
            } else {
                plan.warn(None, format!(
                    "The translate function \"{}\" is not a path to a function (such as crate::translate), so the text is used as written.",
                    doc.translate_with
                ));
            }
        }
        plan.find_rows(doc);
        let mut all = Vec::new();
        nodes(&doc.root, &plan.dead, &mut all);
        for (i, picture) in doc.images.iter().enumerate() {
            let slug: String = picture
                .name
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() {
                        c.to_ascii_lowercase()
                    } else {
                        '_'
                    }
                })
                .collect();
            let ext = angland_model::image_extension(&picture.data).unwrap_or("png");
            plan.images.insert(
                picture.name.clone(),
                (format!("images/{i}_{slug}.{ext}"), picture.data.len()),
            );
        }
        plan.find_enums(&all);
        if plan.root.is_some() {
            plan.plan_paths(&all);
            plan.plan_names(&all);
            plan.plan_gates(doc, &all);
            return plan;
        }

        // Fields. Names the user chose come first, so that one made up from a widget's name never
        // takes what a binding asked for.
        let mut taken = Unique::default();
        let mut by_binding: HashMap<(String, Ty), String> = HashMap::new();
        for (order, n) in all.iter().enumerate() {
            let Some((ty, binding, init)) = value_of(n, &plan.enums) else {
                continue;
            };
            if binding.trim().is_empty() {
                continue;
            }
            if let Some(name) = by_binding.get(&(binding.to_owned(), ty.clone())) {
                plan.node_field.insert(n.id, name.clone());
                continue;
            }
            let base = snake(binding, "value");
            // The same name for two kinds of value can't share a field.
            let wanted = if by_binding.keys().any(|(b, t)| b == binding && *t != ty) {
                plan.warn_on(n.id, "Binding", format!(
                    "The binding \"{binding}\" is used for different kinds of value; this one is `{base}_{}`.",
                    ty.suffix()
                ));
                format!("{base}_{}", ty.suffix())
            } else {
                base
            };
            let name = taken.take(&wanted);
            by_binding.insert((binding.to_owned(), ty.clone()), name.clone());
            plan.node_field.insert(n.id, name.clone());
            plan.fields.push(Field {
                name,
                ty,
                init,
                order,
            });
        }
        for (order, n) in all.iter().enumerate() {
            let Some((ty, binding, init)) = value_of(n, &plan.enums) else {
                continue;
            };
            if !binding.trim().is_empty() {
                continue;
            }
            let name = taken.take(&snake(&n.name, "value"));
            plan.node_field.insert(n.id, name.clone());
            plan.fields.push(Field {
                name,
                ty,
                init,
                order,
            });
        }
        plan.fields.sort_by_key(|f| f.order);

        plan.plan_names(&all);
        plan.plan_gates(doc, &all);
        plan
    }

    /// Finds the repeated rows, which of them can be drawn, and what is inside each.
    fn find_rows(&mut self, doc: &Document) {
        doc.walk_outside_rows(|n| {
            let Widget::Repeat { list, .. } = &n.widget else {
                return;
            };
            let list = list.trim();
            if self.root.is_none() {
                self.warn_on(n.id, "List", format!(
                    "The repeated rows \"{}\" need a root type (the list is a field of it), so they are left out.",
                    n.name
                ));
            } else if !is_binding_path(list) {
                self.warn_on(n.id, "List", format!(
                    "The list \"{list}\" of the repeated rows \"{}\" is not a path of fields (such as todos), so they are left out.",
                    n.name
                ));
            } else {
                for child in &n.children {
                    child.walk(&mut |inner| {
                        self.rows.insert(inner.id, list.to_owned());
                    });
                }
                return;
            }
            self.dead.insert(n.id);
        });
    }

    /// Finds the choice widgets that keep one of the program's own enums, and says about those
    /// that name one wrongly (they keep the number of the item instead).
    fn find_enums(&mut self, all: &[&Node]) {
        for n in all {
            let (Widget::ComboBox {
                options,
                enum_type,
                variants,
                ..
            }
            | Widget::RadioGroup {
                options,
                enum_type,
                variants,
                ..
            }) = &n.widget
            else {
                continue;
            };
            let enum_type = enum_type.trim();
            if enum_type.is_empty() {
                continue;
            }
            let variants: Vec<String> = variants.iter().map(|v| v.trim().to_owned()).collect();
            let problem = if !is_type_path(enum_type) {
                Some(format!("\"{enum_type}\" is not a path to a type"))
            } else if options.is_empty() {
                Some("it has no items".to_owned())
            } else if variants.len() != options.len() {
                Some(format!(
                    "it has {} items and {} variants",
                    options.len(),
                    variants.len()
                ))
            } else {
                variants
                    .iter()
                    .find(|v| !is_variant_name(v))
                    .map(|bad| format!("\"{bad}\" is not the name of a variant"))
            };
            match problem {
                Some(problem) => self.warn_on(
                    n.id,
                    "Enum",
                    format!(
                        "The choice \"{}\" keeps the number of the item, not an enum: {problem}.",
                        n.name
                    ),
                ),
                None => {
                    self.enums.insert(n.id, (enum_type.to_owned(), variants));
                }
            }
        }
    }

    /// What a choice widget keeps, when it is one of the program's own enums: the type, and the
    /// variant of each item.
    pub(crate) fn enum_of(&self, id: NodeId) -> Option<(&str, &[String])> {
        self.enums.get(&id).map(|(t, v)| (t.as_str(), v.as_slice()))
    }

    /// Notes something about the design, with the widget it is about, if there is one.
    pub(crate) fn warn(&mut self, node: Option<NodeId>, text: String) {
        self.warnings.push(Warning {
            node,
            property: None,
            text,
        });
    }

    /// A warning about one property of a widget, which the designer can point at.
    pub(crate) fn warn_on(&mut self, node: NodeId, property: &'static str, text: String) {
        self.warnings.push(Warning {
            node: Some(node),
            property: Some(property),
            text,
        });
    }

    /// The names of the actions and of the functions that draw each node.
    fn plan_names(&mut self, all: &[&Node]) {
        // Custom nodes.
        for n in all {
            let Widget::Custom { function } = &n.widget else {
                continue;
            };
            let function = function.trim();
            if function.is_empty() {
                self.warn_on(
                    n.id,
                    "Function",
                    format!(
                        "The custom widget \"{}\" has no function, so it draws a note instead.",
                        n.name
                    ),
                );
            } else if !is_function_path(function) {
                self.warn_on(n.id, "Function", format!(
                    "The function \"{function}\" of the custom widget \"{}\" is not a path (such as crate::widgets::chart), so it draws a note instead.",
                    n.name
                ));
            }
        }

        // Widgets a screen reader could not describe.
        for n in all {
            if !n.accessible_name.trim().is_empty() {
                continue;
            }
            if n.labelled_by.is_some() {
                // The link would have given the name, so it is not to a Label that has text.
                self.warn_on(n.id, "Labelled by", format!(
                    "The \"{}\" is labelled by a widget that is gone, is not a label, or has no text, so a screen reader has no name for it.",
                    n.name
                ));
            } else if n.widget.needs_accessible_name() {
                self.warn_on(n.id, "Accessible name", format!(
                    "The {} \"{}\" shows no text of its own, so a screen reader can't say what it is. Give it an accessible name.",
                    n.widget.kind().name().to_lowercase(),
                    n.name
                ));
            }
        }

        // Actions. One raised in repeated rows says which row, so it carries the row's number.
        for n in all {
            if let Widget::Button { action, .. } = &n.widget
                && self.rows.contains_key(&n.id)
                && let Some(variant) = camel(action)
            {
                self.row_actions.insert(variant);
            }
        }
        for n in all {
            let Widget::Button { action, .. } = &n.widget else {
                continue;
            };
            if action.trim().is_empty() {
                continue;
            }
            match camel(action) {
                Some(variant) => {
                    if self.row_actions.contains(&variant) && !self.rows.contains_key(&n.id) {
                        self.warn_on(n.id, "Action", format!(
                            "The action \"{action}\" is raised inside repeated rows, where it says which row; the button \"{}\" outside them raises nothing.",
                            n.name
                        ));
                        continue;
                    }
                    if !self.actions.contains(&variant) {
                        self.actions.push(variant.clone());
                    }
                    self.node_action.insert(n.id, variant);
                }
                None => self.warn_on(n.id, "Action", format!(
                    "The action \"{action}\" has no letters or digits, so the button \"{}\" raises nothing.",
                    n.name
                )),
            }
        }

        // Shortcuts.
        let mut taken: HashMap<String, String> = HashMap::new();
        for n in all {
            let Widget::Button {
                action, shortcut, ..
            } = &n.widget
            else {
                continue;
            };
            if shortcut.trim().is_empty() {
                continue;
            }
            let shortcut =
                match angland_model::parse_shortcut(shortcut) {
                    Ok(s) => s,
                    Err(why) => {
                        self.warn_on(n.id, "Shortcut", format!(
                        "The shortcut \"{shortcut}\" of the button \"{}\" is ignored: {why}.",
                        n.name
                    ));
                        continue;
                    }
                };
            if !self.node_action.contains_key(&n.id) {
                self.warn_on(n.id, "Shortcut", format!(
                    "The button \"{}\" has the shortcut {} but raises no action ({}), so the shortcut does nothing.",
                    n.name,
                    shortcut.label(),
                    if action.trim().is_empty() { "none is named" } else { "its name has no letters or digits" }
                ));
                continue;
            }
            if let Some(first) = taken.get(&shortcut.label()) {
                self.warn_on(n.id, "Shortcut", format!(
                    "The shortcut {} is also the shortcut of \"{first}\"; only the one drawn first answers to it.",
                    shortcut.label()
                ));
            } else {
                taken.insert(shortcut.label(), n.name.clone());
            }
            let mut modifiers: Vec<&str> = Vec::new();
            if shortcut.command {
                modifiers.push("egui::Modifiers::COMMAND");
            }
            if shortcut.alt {
                modifiers.push("egui::Modifiers::ALT");
            }
            if shortcut.shift {
                modifiers.push("egui::Modifiers::SHIFT");
            }
            let modifiers = if modifiers.is_empty() {
                "egui::Modifiers::NONE".to_owned()
            } else {
                modifiers.join(" | ")
            };
            self.shortcuts.insert(
                n.id,
                format!(
                    "egui::KeyboardShortcut::new({modifiers}, egui::Key::{})",
                    shortcut.key
                ),
            );
        }

        // Functions: one for each node, named after it.
        let mut functions = Unique::default();
        for n in all {
            let name = functions.take(&format!("draw_{}", snake(&n.name, "widget")));
            self.functions.insert(n.id, name);
        }
    }

    /// Where each widget's value is when the bindings are fields of a type of the program's own:
    /// the path the binding says. A widget with no usable binding gets a variable of its own, which
    /// draws but keeps nothing between frames.
    fn plan_paths(&mut self, all: &[&Node]) {
        let mut types: HashMap<String, (String, String)> = HashMap::new();
        let mut unbound = Unique::default();
        for n in all {
            let Some((ty, binding, init)) = value_of(n, &self.enums) else {
                continue;
            };
            let binding = binding.trim();
            if is_binding_path(binding) {
                // In repeated rows the binding is a field of the element, not of the state.
                let (key, place) = match self.rows.get(&n.id) {
                    Some(list) => (
                        format!("{list}[].{binding}"),
                        format!("state.{list}[row].{binding}"),
                    ),
                    None => (binding.to_owned(), format!("state.{binding}")),
                };
                match types.get(&key) {
                    Some((other, first)) if *other != ty.rust() => self.warn_on(n.id, "Binding", format!(
                        "The binding \"{binding}\" is a {other} for \"{first}\" and a {} for \"{}\"; one of them will not compile.",
                        ty.rust(),
                        n.name
                    )),
                    Some(_) => {}
                    None => {
                        types.insert(key, (ty.rust(), n.name.clone()));
                    }
                }
                self.place.insert(n.id, place);
                continue;
            }
            self.warn_on(n.id, "Binding", if binding.is_empty() {
                format!(
                    "The {} \"{}\" has no binding, so what is typed or chosen in it is not kept.",
                    n.widget.kind().name().to_lowercase(),
                    n.name
                )
            } else {
                format!(
                    "The binding \"{binding}\" of \"{}\" is not a path of fields (such as account.name), so what is typed or chosen in it is not kept.",
                    n.name
                )
            });
            let var = unbound.take(&format!("own_{}", snake(&n.name, "value")));
            self.prelude
                .insert(n.id, format!("let mut {var}: {} = {init};", ty.rust()));
            self.place.insert(n.id, var);
        }
        // `account` and `account.name` can't both be values (nor `todos[].done` and `todos[].done.x`).
        let mut paths: Vec<&String> = types.keys().collect();
        paths.sort();
        for p in &paths {
            if let Some(longer) = paths.iter().find(|q| q.starts_with(&format!("{p}."))) {
                self.warn(None, format!(
                    "The binding \"{p}\" is a value, and \"{longer}\" is a field inside it; one of them will not compile."
                ));
            }
        }
    }

    /// The place a widget's value is read and written: a field of the state, or a variable.
    pub(crate) fn place(&self, id: NodeId) -> String {
        if let Some(p) = self.place.get(&id) {
            return p.clone();
        }
        format!(
            "state.{}",
            self.node_field.get(&id).map_or("value", String::as_str)
        )
    }

    /// The line that makes the variable of a widget that has no field, if it needs one.
    pub(crate) fn prelude(&self, id: NodeId) -> Option<&str> {
        self.prelude.get(&id).map(String::as_str)
    }

    /// The Rust condition under which a widget is shown (`visible`) or can be used, if it is not
    /// always.
    pub(crate) fn gate(&self, id: NodeId, visible: bool) -> Option<&str> {
        self.gates.get(&(id, visible)).map(String::as_str)
    }

    /// Writes the conditions of every widget as Rust, and says about those that make no sense (they
    /// are left out, so that a mistake never hides anything).
    fn plan_gates(&mut self, doc: &Document, all: &[&Node]) {
        for n in all {
            if n.widget.is_floating() {
                continue;
            }
            for (visible, gate, what) in [
                (true, &n.visible, "visible"),
                (false, &n.enabled, "enabled"),
            ] {
                let code = match gate {
                    Gate::Always => continue,
                    Gate::Never => Ok("false".to_owned()),
                    Gate::When(c) => self.condition(doc, n.id, c),
                };
                match code {
                    Ok(code) => {
                        self.gates.insert((n.id, visible), code);
                    }
                    Err(why) => self.warn_on(
                        n.id,
                        if visible { "Shown" } else { "Enabled" },
                        format!("The {what} condition of \"{}\" is ignored: {why}.", n.name),
                    ),
                }
            }
        }
    }

    /// A condition as a Rust expression.
    fn condition(&self, doc: &Document, from: NodeId, c: &Condition) -> Result<String, String> {
        let node = doc.binding_node_from(Some(from), &c.binding);
        let kind = node.and_then(|n| n.widget.value_kind());
        c.check(kind)?;
        let (Some(node), Some(kind)) = (node, kind) else {
            return Err("there is no such value".to_owned());
        };
        let place = self.place(node.id);
        Ok(match kind {
            ValueKind::Flag if c.test == Test::Ticked => place,
            ValueKind::Flag => format!("!{place}"),
            ValueKind::Text => match c.test {
                Test::Empty => format!("{place}.is_empty()"),
                Test::NotEmpty => format!("!{place}.is_empty()"),
                Test::Equals => format!("{place} == {}", crate::lit(&c.value)),
                _ => format!("{place} != {}", crate::lit(&c.value)),
            },
            ValueKind::Number | ValueKind::Choice => {
                if self.enums.contains_key(&node.id) {
                    return Err(
                        "the value is one of the program's own enums, which a condition cannot compare"
                            .to_owned(),
                    );
                }
                let op = match c.test {
                    Test::Equals => "==",
                    Test::NotEquals => "!=",
                    Test::Greater => ">",
                    _ => "<",
                };
                format!("({place} as f64) {op} {:?}", c.number().unwrap_or(0.0))
            }
        })
    }

    /// Where a picture is written and how big it is, by its name.
    pub(crate) fn image(&self, name: &str) -> Option<&(String, usize)> {
        self.images.get(name)
    }

    /// Rust for a text the user reads: the literal, or the program's translate function called on it.
    pub(crate) fn text(&self, text: &str) -> String {
        self.translated(&crate::lit(text))
    }

    /// Like [`text`](Self::text), as a `&str`: a translated text is a `String`, so it is borrowed.
    pub(crate) fn text_ref(&self, text: &str) -> String {
        let t = self.text(text);
        if self.translate.is_some() {
            format!("&{t}")
        } else {
            t
        }
    }

    /// Rust for `expr`, a `&str`, translated when the document names a function to do it.
    pub(crate) fn translated(&self, expr: &str) -> String {
        match &self.translate {
            Some(f) => format!("{f}({expr})"),
            None => expr.to_owned(),
        }
    }

    /// What the program's own type is called, when the bindings are fields of one.
    pub(crate) fn root(&self) -> Option<&str> {
        self.root.as_deref()
    }

    /// What a button pushes onto the actions, if it raises one: `Save`, or `Delete(row)` in rows.
    pub(crate) fn action(&self, id: NodeId) -> Option<String> {
        let variant = self.node_action.get(&id)?;
        Some(if self.rows.contains_key(&id) {
            format!("{variant}(row)")
        } else {
            variant.clone()
        })
    }

    /// The Rust for a button's keyboard shortcut, if it has a usable one.
    pub(crate) fn shortcut(&self, id: NodeId) -> Option<&str> {
        self.shortcuts.get(&id).map(String::as_str)
    }

    /// Whether a widget is inside repeated rows, so that its function is told which row.
    pub(crate) fn in_row(&self, id: NodeId) -> bool {
        self.rows.contains_key(&id)
    }

    /// The call that draws a node, from the function of its parent.
    pub(crate) fn call(&self, id: NodeId) -> String {
        let row = if self.in_row(id) { ", row" } else { "" };
        format!("{}(ui, state, actions{row})", self.function(id))
    }

    /// Whether repeated rows can't be drawn, so that nothing in them is.
    pub(crate) fn is_dead(&self, id: NodeId) -> bool {
        self.dead.contains(&id)
    }

    /// The list a Repeat draws a row for, as a place in the state.
    pub(crate) fn list_of(&self, n: &Node) -> String {
        match &n.widget {
            Widget::Repeat { list, .. } => format!("state.{}", list.trim()),
            _ => "state".to_owned(),
        }
    }

    /// What the program's own function is given for a widget: the state, or the element of the row
    /// it is in.
    pub(crate) fn subject(&self, id: NodeId) -> String {
        match self.rows.get(&id) {
            Some(list) => format!("&mut state.{list}[row]"),
            None => "state".to_owned(),
        }
    }

    /// The function that draws a node.
    pub(crate) fn function(&self, id: NodeId) -> &str {
        self.functions
            .get(&id)
            .map_or("draw_widget", String::as_str)
    }

    pub(crate) fn emit_state(&self, out: &mut Out) {
        if let Some(root) = &self.root {
            out.line(
                "/// The type the widgets' values are fields of: your own, named in the design.",
            );
            out.line(&format!("pub use {root} as State;"));
            out.line("");
            return;
        }
        out.line("/// The values the widgets keep. Read and set them from your program.");
        out.line("#[derive(Clone, Debug)]");
        out.open("pub struct State {");
        for f in &self.fields {
            out.line(&format!("pub {}: {},", f.name, f.ty.rust()));
        }
        out.close("}");
        out.line("");
        out.open("impl Default for State {");
        out.open("fn default() -> Self {");
        out.open("Self {");
        for f in &self.fields {
            out.line(&format!("{}: {},", f.name, f.init));
        }
        out.close("}");
        out.close("}");
        out.close("}");
        out.line("");
    }

    pub(crate) fn emit_actions(&self, out: &mut Out) {
        out.line(
            "/// What the user did that your program should act on: a button that was clicked.",
        );
        out.line("#[derive(Clone, Copy, Debug, PartialEq, Eq)]");
        out.open("pub enum Action {");
        for a in &self.actions {
            if self.row_actions.contains(a) {
                out.line("/// From the row with this number in the list.");
                out.line(&format!("{a}(usize),"));
            } else {
                out.line(&format!("{a},"));
            }
        }
        out.close("}");
        out.line("");
    }
}
