//! Components: a piece of design made once and used many times (a header, a labelled field).
//!
//! A [`Component`] is a small tree with a name and its inputs ([`Param`]s). A `Use` widget places
//! one, giving each input an [`Arg`]. The designer draws a use by copying the component's tree with
//! the inputs filled in ([`Component::expand`]); generated code makes one function of each
//! component, which takes the values and a `&mut` for each data slot.

use serde::{Deserialize, Serialize};

use crate::document::Node;
use crate::gate::Gate;
use crate::paths::is_binding_path;
use crate::widget::Widget;

/// The most components a document may hold.
pub const MAX_COMPONENTS: usize = 256;
/// The most inputs one component may have.
pub const MAX_PARAMS: usize = 32;
/// The most nodes a design may come to once every use has been replaced by what it stands for.
/// Components may be used inside one another, so a small file could otherwise ask for a huge tree.
pub const MAX_EXPANDED_NODES: usize = 20_000;

/// Identifies a component for as long as the document lives. Ids start at 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ComponentId(pub u64);

/// What kind of input a component has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamKind {
    /// A text: put wherever a widget's text says `{name}`.
    Text,
    /// A place for data: the component's widgets bind to the name, and each use says which of the
    /// program's own fields it stands for.
    Slot,
}

/// One input of a component.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Param {
    /// The name: a Rust name, since generated code takes it as an argument.
    pub name: String,
    /// What kind of input it is.
    pub kind: ParamKind,
    /// For a text: what a use starts with.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub default: String,
}

/// What one use of a component gives one of its inputs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arg {
    /// The input's name.
    pub param: String,
    /// For a text, the text; for a slot, the path of the field it stands for, in the program's own
    /// type (or, inside repeated rows, in the row's element). Empty: not given.
    pub value: String,
}

/// A piece of design that can be used in many places.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Component {
    /// Identifies it.
    pub id: ComponentId,
    /// The name the designer shows, and generated code makes a function name of.
    pub name: String,
    /// Its inputs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<Param>,
    /// What it is made of; always a layout.
    pub root: Node,
    /// The file it was brought in from (as the design's imports name it), for a component that is
    /// not made in this design. Such a component is read-only here and is not saved with the
    /// design: only the import is, and it is read again when the design is opened.
    #[serde(skip)]
    pub from: Option<String>,
}

/// Whether `name` can be an input's name: one Rust name, with no dots.
#[must_use]
pub fn is_param_name(name: &str) -> bool {
    is_binding_path(name) && !name.contains('.')
}

impl Component {
    /// The input called `name`.
    #[must_use]
    pub fn param(&self, name: &str) -> Option<&Param> {
        self.params.iter().find(|p| p.name == name)
    }

    /// The tree this component stands for in a use that gives `args`: its own tree, with each text
    /// input put in place of `{name}` in the widgets' texts, and each data slot's name replaced by
    /// the field it was given (`slot.field` becoming `field_path.field`). A slot not given leaves
    /// the widget keeping its own value. Nodes keep the ids they have in the component.
    ///
    /// `kind_of` says what kind of input a component's input is, for the uses of other components
    /// inside this one, whose arguments are passed on.
    #[must_use]
    pub fn expand(
        &self,
        args: &[Arg],
        kind_of: &dyn Fn(ComponentId, &str) -> Option<ParamKind>,
    ) -> Node {
        let value_of = |p: &Param| {
            let given = args
                .iter()
                .find(|a| a.param == p.name)
                .map(|a| a.value.as_str());
            match p.kind {
                ParamKind::Text => given.map_or(p.default.as_str(), |g| g).to_owned(),
                ParamKind::Slot => given.unwrap_or_default().to_owned(),
            }
        };
        let texts: Vec<(String, String)> = self
            .params
            .iter()
            .filter(|p| p.kind == ParamKind::Text)
            .map(|p| (format!("{{{}}}", p.name), value_of(p)))
            .collect();
        let slots: Vec<(&str, String)> = self
            .params
            .iter()
            .filter(|p| p.kind == ParamKind::Slot)
            .map(|p| (p.name.as_str(), value_of(p)))
            .collect();
        let mut root = self.root.clone();
        fill(&mut root, &texts, &slots, kind_of);
        root
    }
}

/// The text with each `{name}` replaced.
fn substitute(text: &mut String, texts: &[(String, String)]) {
    if !text.contains('{') {
        return;
    }
    for (from, to) in texts {
        if text.contains(from.as_str()) {
            *text = text.replace(from.as_str(), to);
        }
    }
}

/// The binding with its slot's name replaced by the field the slot stands for.
fn rebind(binding: &mut String, slots: &[(&str, String)]) {
    for (slot, field) in slots {
        let rest = if binding == slot {
            Some("")
        } else {
            binding.strip_prefix(slot).filter(|r| r.starts_with('.'))
        };
        if let Some(rest) = rest {
            *binding = if field.is_empty() {
                String::new()
            } else {
                format!("{field}{rest}")
            };
            return;
        }
    }
}

fn fill(
    node: &mut Node,
    texts: &[(String, String)],
    slots: &[(&str, String)],
    kind_of: &dyn Fn(ComponentId, &str) -> Option<ParamKind>,
) {
    substitute(&mut node.tooltip, texts);
    substitute(&mut node.accessible_name, texts);
    node.widget.for_each_text_mut(&mut |t| substitute(t, texts));
    if let Some(binding) = node.widget.binding_mut() {
        rebind(binding, slots);
    }
    for gate in [&mut node.visible, &mut node.enabled] {
        if let Gate::When(condition) = gate {
            rebind(&mut condition.binding, slots);
        }
    }
    if let Widget::Use { component, args } = &mut node.widget {
        // A use inside the component passes on what it was given.
        for arg in args {
            match kind_of(*component, &arg.param) {
                Some(ParamKind::Text) => substitute(&mut arg.value, texts),
                Some(ParamKind::Slot) => rebind(&mut arg.value, slots),
                None => {}
            }
        }
    }
    for c in &mut node.children {
        fill(c, texts, slots, kind_of);
    }
}
