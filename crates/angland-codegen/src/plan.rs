//! Deciding the names before any code is written: the state's fields, the actions, the functions.

use std::collections::HashMap;

use angland_model::{Document, Node, NodeId, Widget};

use crate::names::{Unique, camel, snake};
use crate::{Out, fl};

/// What a value is, which decides its Rust type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Ty {
    Text,
    Flag,
    Number,
    Choice,
}

impl Ty {
    fn rust(self) -> &'static str {
        match self {
            Ty::Text => "String",
            Ty::Flag => "bool",
            Ty::Number => "f32",
            Ty::Choice => "usize",
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Ty::Text => "text",
            Ty::Flag => "flag",
            Ty::Number => "number",
            Ty::Choice => "choice",
        }
    }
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
    pub(crate) warnings: Vec<String>,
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
fn value_of(widget: &Widget) -> Option<(Ty, &str, String)> {
    Some(match widget {
        Widget::TextEdit { binding, .. } => (Ty::Text, binding, "String::new()".to_owned()),
        Widget::Checkbox { binding, .. } => (Ty::Flag, binding, "false".to_owned()),
        Widget::Slider {
            binding,
            min,
            max,
            value,
            ..
        }
        | Widget::DragValue {
            binding,
            min,
            max,
            value,
            ..
        } => {
            let (lo, hi) = limits(*min, *max);
            let v = if value.is_finite() {
                value.clamp(lo, hi)
            } else {
                lo
            };
            (Ty::Number, binding, fl(v))
        }
        Widget::ComboBox {
            binding,
            options,
            selected,
        }
        | Widget::RadioGroup {
            binding,
            options,
            selected,
            ..
        } => (
            Ty::Choice,
            binding,
            (*selected).min(options.len().saturating_sub(1)).to_string(),
        ),
        Widget::ProgressBar { binding, value, .. } => {
            let v = if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                0.0
            };
            (Ty::Number, binding, fl(v))
        }
        _ => return None,
    })
}

fn nodes<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
    out.push(n);
    for c in &n.children {
        nodes(c, out);
    }
}

impl Plan {
    pub(crate) fn new(doc: &Document) -> Self {
        let mut all = Vec::new();
        nodes(&doc.root, &mut all);
        let mut plan = Plan {
            fields: Vec::new(),
            node_field: HashMap::new(),
            actions: Vec::new(),
            node_action: HashMap::new(),
            functions: HashMap::new(),
            warnings: Vec::new(),
        };

        // Fields. Names the user chose come first, so that one made up from a widget's name never
        // takes what a binding asked for.
        let mut taken = Unique::default();
        let mut by_binding: HashMap<(String, Ty), String> = HashMap::new();
        for (order, n) in all.iter().enumerate() {
            let Some((ty, binding, init)) = value_of(&n.widget) else {
                continue;
            };
            if binding.trim().is_empty() {
                continue;
            }
            if let Some(name) = by_binding.get(&(binding.to_owned(), ty)) {
                plan.node_field.insert(n.id, name.clone());
                continue;
            }
            let base = snake(binding, "value");
            // The same name for two kinds of value can't share a field.
            let wanted = if by_binding.keys().any(|(b, t)| b == binding && *t != ty) {
                plan.warnings.push(format!(
                    "The binding \"{binding}\" is used for different kinds of value; this one is `{base}_{}`.",
                    ty.suffix()
                ));
                format!("{base}_{}", ty.suffix())
            } else {
                base
            };
            let name = taken.take(&wanted);
            by_binding.insert((binding.to_owned(), ty), name.clone());
            plan.node_field.insert(n.id, name.clone());
            plan.fields.push(Field {
                name,
                ty,
                init,
                order,
            });
        }
        for (order, n) in all.iter().enumerate() {
            let Some((ty, binding, init)) = value_of(&n.widget) else {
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

        // Actions.
        for n in &all {
            let Widget::Button { action, .. } = &n.widget else {
                continue;
            };
            if action.trim().is_empty() {
                continue;
            }
            match camel(action) {
                Some(variant) => {
                    if !plan.actions.contains(&variant) {
                        plan.actions.push(variant.clone());
                    }
                    plan.node_action.insert(n.id, variant);
                }
                None => plan.warnings.push(format!(
                    "The action \"{action}\" has no letters or digits, so the button \"{}\" raises nothing.",
                    n.name
                )),
            }
        }

        // Functions: one for each node, named after it.
        let mut functions = Unique::default();
        for n in &all {
            let name = functions.take(&format!("draw_{}", snake(&n.name, "widget")));
            plan.functions.insert(n.id, name);
        }
        plan
    }

    /// The field a widget's value is kept in.
    pub(crate) fn field(&self, id: NodeId) -> &str {
        self.node_field.get(&id).map_or("value", String::as_str)
    }

    /// The variant a button raises, if it raises one.
    pub(crate) fn action(&self, id: NodeId) -> Option<&str> {
        self.node_action.get(&id).map(String::as_str)
    }

    /// The function that draws a node.
    pub(crate) fn function(&self, id: NodeId) -> &str {
        self.functions
            .get(&id)
            .map_or("draw_widget", String::as_str)
    }

    pub(crate) fn emit_state(&self, out: &mut Out) {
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
            out.line(&format!("{a},"));
        }
        out.close("}");
        out.line("");
    }
}
