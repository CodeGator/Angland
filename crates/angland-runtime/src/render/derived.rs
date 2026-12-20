//! What is worked out from a document once, and kept while it stays as it is.

use super::*;

/// What is worked out from a document, and kept while the document stays as it is.
pub(super) struct Derived {
    /// The document this was worked out from.
    pub(super) doc: Document,
    /// The design as it is drawn: each use of a component replaced by what it stands for.
    pub(super) root: Node,
    /// The pictures of image widgets.
    pub(super) pictures: Vec<Picture>,
    /// What each binding keeps and starts as, for the conditions that test them.
    pub(super) bound: HashMap<String, Bound>,
}

/// A picture kept in the document, and the name egui knows it by.
pub(super) struct Picture {
    pub(super) name: String,
    pub(super) data: std::sync::Arc<[u8]>,
    /// Made from what the picture is, so that a changed picture is a new one to egui, and one
    /// that is gone can be forgotten.
    pub(super) uri: String,
}

pub(super) fn derived_id() -> egui::Id {
    egui::Id::new("angland-derived")
}

/// The [`Derived`] for `doc`, made again only if the document is not the one it was made from.
pub(super) fn derived(ctx: &egui::Context, doc: &Document) -> std::sync::Arc<Derived> {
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
    let root = expand_uses(doc, &doc.root, 0);
    root.walk_outside_rows(&mut |n| {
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
        root,
        pictures,
        bound,
    });
    ctx.data_mut(|d| d.insert_temp(derived_id(), std::sync::Arc::clone(&made)));
    made
}

/// How many uses inside uses are put in: more is left as the `?` they would be without a component.
/// (A document the designer made can't have uses without end; one built some other way might.)
const MAX_USE_DEPTH: usize = 64;

/// What the id of a widget inside a use is drawn under: made from the use's and its own, so that
/// every use of a component has widgets of its own (their values, and what the layouts remember),
/// and so that it can be told from the id of a widget in the design, which never has the top bit
/// set.
fn inside(use_id: u64, id: u64) -> u64 {
    let mut x = use_id.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ id.wrapping_mul(0xBF58_476D_1CE4_E5B9).rotate_left(17);
    x ^= x >> 31;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 29;
    x | (1 << 63)
}

/// Whether a node is part of what a use stands for, and not a widget of the design itself.
pub(super) fn is_inside_use(id: NodeId) -> bool {
    id.0 >> 63 == 1
}

fn renumber_inside(n: &mut Node, use_id: u64) {
    n.id = NodeId(inside(use_id, n.id.0));
    for c in &mut n.children {
        renumber_inside(c, use_id);
    }
}

/// `n` with each use of a component in it (and in what that holds) replaced by what it stands for.
/// The use itself stays as a layout round it, keeping its own size, margin, style and conditions
/// and the id it has in the design.
pub(super) fn expand_uses(doc: &Document, n: &Node, depth: usize) -> Node {
    let mut copy = n.clone();
    if matches!(n.widget, Widget::Use { .. }) && depth < MAX_USE_DEPTH {
        if let Some(mut inner) = doc.expand_use(n) {
            renumber_inside(&mut inner, n.id.0);
            copy.widget = Widget::Vertical { spacing: Some(0.0) };
            copy.children = vec![expand_uses(doc, &inner, depth + 1)];
        }
        return copy;
    }
    copy.children = n
        .children
        .iter()
        .map(|c| expand_uses(doc, c, depth))
        .collect();
    copy
}

/// The rows of a Repeat as the Repeat's `i`th row has them: the same widgets, each bound to the
/// `i`th element's field (`todos[2].done`), so that rows keep values of their own, and conditions
/// that mean a field of the row say so too.
pub(super) fn row_copy(n: &Node, i: usize) -> Node {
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

/// A widget a condition can test: where its value is kept, what kind it is and what it starts as
/// (a flag as 0 or 1).
#[derive(Clone)]
pub(super) struct Bound {
    pub(super) key: String,
    pub(super) kind: ValueKind,
    pub(super) start: f64,
}

/// What a widget's value is before it has been drawn.
pub(super) fn start_of(n: &Node) -> f64 {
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
