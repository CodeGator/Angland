//! The document: a tree of nodes, the operations that edit it and the file format.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::component::{
    Component, ComponentId, MAX_COMPONENTS, MAX_EXPANDED_NODES, MAX_PARAMS, Param, ParamKind,
    is_param_name,
};
use crate::gate::Gate;
use crate::layout::{Layout, Size};
use crate::paths::is_binding_path;
use crate::style::Style;
use crate::theme::Theme;
use crate::widget::{Kind, Widget};

/// The version written to files. A file with a newer one is refused rather than half-read.
pub const FORMAT_VERSION: u32 = 1;

/// Identifies a node for as long as the document lives. Ids are never reused within a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub u64);

/// A picture that is kept inside the document, so it travels with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbeddedImage {
    /// The name an image widget uses for it.
    pub name: String,
    /// The `.png` or `.jpg` file, written to a document as base64 text.
    #[serde(with = "crate::theme::base64_bytes")]
    pub data: std::sync::Arc<[u8]>,
}

/// The file extension for a picture the designer can use, from what the bytes start with: `png`
/// or `jpg`; `None` for anything else.
#[must_use]
pub fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else {
        None
    }
}

/// How many layouts may be inside one another, below the top layout. Files are read by something
/// that recurses, and so is drawing them, so the depth has to have an end; the designer stops
/// short of it, so what it saves can be opened again.
pub const MAX_DEPTH: usize = 64;

/// The largest document text that is read: a bigger file is refused before it is parsed.
pub const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;
/// The largest picture kept in a document, in bytes.
pub const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
/// The largest picture kept in a document, in pixels along either side. Decoding a picture takes
/// memory for every pixel, whatever size its file is.
pub const MAX_IMAGE_SIDE: u32 = 8192;
/// The most fonts a document may carry.
pub const MAX_FONTS: usize = 16;

/// The width and height in pixels a PNG or JPEG file says it has, read from its header without
/// decoding it. `None` if the bytes are neither, or the header is cut short.
#[must_use]
pub fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    match image_extension(bytes)? {
        "png" => {
            // Signature (8), then the IHDR chunk: length (4), "IHDR" (4), width (4), height (4).
            let ihdr = bytes.get(12..24)?;
            if &ihdr[..4] != b"IHDR" {
                return None;
            }
            let be = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
            Some((be(&ihdr[4..8]), be(&ihdr[8..12])))
        }
        _ => {
            let mut i = 2;
            while i + 4 <= bytes.len() {
                if bytes[i] != 0xFF {
                    i += 1;
                    continue;
                }
                let marker = bytes[i + 1];
                if marker == 0xFF || marker == 0x00 || (0xD0..=0xD9).contains(&marker) {
                    // Padding, an escaped 0xFF, or a marker with no length.
                    i += if marker == 0xFF { 1 } else { 2 };
                    continue;
                }
                let len = usize::from(u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]));
                let is_frame =
                    (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
                if is_frame {
                    let f = bytes.get(i + 5..i + 9)?;
                    let height = u32::from(u16::from_be_bytes([f[0], f[1]]));
                    let width = u32::from(u16::from_be_bytes([f[2], f[3]]));
                    return Some((width, height));
                }
                i += 2 + len.max(2);
            }
            None
        }
    }
}

/// What can go wrong reading, writing or editing a document.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The text is not a valid document.
    #[error("not a valid Angland file: {0}")]
    Parse(#[from] ron::error::SpannedError),
    /// The document could not be turned into text.
    #[error("could not write the file: {0}")]
    Write(#[from] ron::Error),
    /// The file was made by a newer Angland.
    #[error("the file is version {0}, newer than this Angland understands ({FORMAT_VERSION})")]
    Version(u32),
    /// The file parsed but does not make sense.
    #[error("the file is damaged: {0}")]
    Invalid(String),
    /// What was pasted is not something copied from Angland, or can't be used.
    #[error("{0}")]
    Clip(String),
    /// An edit named a node that is not there.
    #[error("there is no such widget")]
    NoSuchNode,
    /// An edit asked for something the tree does not allow.
    #[error("{0}")]
    NotAllowed(&'static str),
}

/// One widget in the tree, with its children.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// Identifies the node.
    pub id: NodeId,
    /// The name the designer shows, and the code generator will use.
    pub name: String,
    /// What the node is.
    pub widget: Widget,
    /// How it is sized and placed in its parent.
    #[serde(default, skip_serializing_if = "Layout::is_default")]
    pub layout: Layout,
    /// How it differs from the theme.
    #[serde(default, skip_serializing_if = "Style::is_default")]
    pub style: Style,
    /// Whether the widget is shown. A hidden widget takes no room.
    #[serde(default, skip_serializing_if = "Gate::is_default")]
    pub visible: Gate,
    /// Whether the widget can be used. One that cannot is drawn greyed and does nothing.
    #[serde(default, skip_serializing_if = "Gate::is_default")]
    pub enabled: Gate,
    /// Text shown when the pointer rests on the widget. Empty: none. Only widgets with nothing
    /// inside them show one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tooltip: String,
    /// What a screen reader says for the widget, where its own text would not do: a picture, a
    /// slider, a text box with no hint. Empty: nothing is added. Only widgets with nothing inside
    /// them use one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub accessible_name: String,
    /// A Label whose text is the accessible name, when none is typed: it stays right when the
    /// label's text is changed or translated. A typed name wins. The label has to be in the same
    /// design (or the same component).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labelled_by: Option<NodeId>,
    /// The nodes inside this one. Only containers have any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

impl Node {
    /// The children in the order they are drawn when the design runs: panels first, because what
    /// is left of the screen is for what comes after them, and the rest as they are listed.
    pub fn drawn_in_order(&self) -> impl Iterator<Item = &Node> {
        fn is_panel(n: &&Node) -> bool {
            matches!(n.widget, Widget::Panel { .. })
        }
        self.children
            .iter()
            .filter(is_panel)
            .chain(self.children.iter().filter(|n| !is_panel(n)))
    }

    /// Gives each widget that has no accessible name of its own, and is labelled by a Label in
    /// this tree, the text of that Label as its name. A link to something that is not a Label
    /// here, or to a Label with no text, changes nothing.
    pub fn resolve_label_links(&mut self) {
        let mut texts = std::collections::HashMap::new();
        self.walk(&mut |n| {
            if let Widget::Label { text, .. } = &n.widget
                && !text.trim().is_empty()
            {
                texts.insert(n.id, text.clone());
            }
        });
        if texts.is_empty() {
            return;
        }
        fn apply(n: &mut Node, texts: &std::collections::HashMap<NodeId, String>) {
            if n.accessible_name.is_empty()
                && let Some(text) = n.labelled_by.and_then(|t| texts.get(&t))
            {
                n.accessible_name.clone_from(text);
            }
            for c in &mut n.children {
                apply(c, texts);
            }
        }
        apply(self, &texts);
    }

    fn find(&self, id: NodeId) -> Option<&Node> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(id))
    }

    /// The nodes from here down to `id`, this one first and `id` last.
    fn path_to(&self, id: NodeId) -> Option<Vec<&Node>> {
        if self.id == id {
            return Some(vec![self]);
        }
        self.children.iter().find_map(|c| {
            let mut path = c.path_to(id)?;
            path.insert(0, self);
            Some(path)
        })
    }

    /// Like `walk`, but does not go inside repeated rows: what is there is a field of an element
    /// of a list, not a value of its own.
    pub fn walk_outside_rows<'a>(&'a self, f: &mut impl FnMut(&'a Node)) {
        f(self);
        if matches!(self.widget, Widget::Repeat { .. }) {
            return;
        }
        for c in &self.children {
            c.walk_outside_rows(f);
        }
    }

    fn find_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(id))
    }

    /// How many levels this node and what is inside it make: 1 for a node with no children.
    pub(crate) fn levels(&self) -> usize {
        1 + self.children.iter().map(Node::levels).max().unwrap_or(0)
    }

    pub(crate) fn clamp_layouts(&mut self) {
        self.layout.clamp();
        self.style.clamp();
        if let Widget::Repeat { rows, .. } = &mut self.widget {
            *rows = (*rows).clamp(1, Widget::MAX_ROWS);
        }
        if let Widget::RichLabel { runs } = &mut self.widget {
            runs.truncate(crate::Run::MAX);
            for run in runs {
                run.clamp();
            }
        }
        for c in &mut self.children {
            c.clamp_layouts();
        }
    }

    /// Calls `f` on this node and everything inside it, parents before children.
    pub fn walk<'a>(&'a self, f: &mut impl FnMut(&'a Node)) {
        f(self);
        for c in &self.children {
            c.walk(f);
        }
    }
}

/// A whole designed UI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    version: u32,
    /// What the document looks like.
    #[serde(default, skip_serializing_if = "Theme::is_default")]
    pub theme: Theme,
    /// The Rust type that the widgets' bindings are fields of, such as `crate::Settings`. Empty:
    /// generated code makes a `State` of its own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub root_type: String,
    /// The program's function that turns the text of a widget into the user's language, such as
    /// `crate::translate`, of type `fn(&str) -> String`. Generated code calls it with each text
    /// the user reads, so the text written in the designer is the key. Empty: text is used as it is.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub translate_with: String,
    /// Pictures kept in the document, for image widgets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<EmbeddedImage>,
    /// Pieces of design made once and used many times (see [`Component`]). Those brought in from
    /// other files are not saved here (see `imports`).
    #[serde(
        default,
        serialize_with = "crate::imports::own_only",
        skip_serializing_if = "crate::imports::none_own"
    )]
    pub(crate) components: Vec<Component>,
    /// Other design files whose components this one uses (see [`Import`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) imports: Vec<crate::imports::Import>,
    /// The top of the tree; always a container.
    pub root: Node,
    #[serde(skip)]
    pub(crate) next_id: u64,
    #[serde(skip)]
    pub(crate) next_component: u64,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// An empty document: just a vertical layout.
    #[must_use]
    pub fn new() -> Self {
        Self {
            version: FORMAT_VERSION,
            theme: Theme::default(),
            root_type: String::new(),
            translate_with: String::new(),
            images: Vec::new(),
            components: Vec::new(),
            imports: Vec::new(),
            root: Node {
                id: NodeId(0),
                name: "Root".into(),
                widget: Widget::new(Kind::Vertical),
                // The top layout fills the window, so that what is aligned in it has a middle.
                layout: Layout {
                    width: Size::Fill,
                    ..Layout::default()
                },
                style: Style::default(),
                visible: Gate::Always,
                enabled: Gate::Always,
                tooltip: String::new(),
                accessible_name: String::new(),
                labelled_by: None,
                children: Vec::new(),
            },
            next_id: 1,
            next_component: 1,
        }
    }

    /// The repeated rows (a Repeat) that `id` is inside, the nearest one. A Repeat is not inside
    /// itself.
    #[must_use]
    pub fn repeat_of(&self, id: NodeId) -> Option<&Node> {
        let path = self.roots().find_map(|r| r.path_to(id))?;
        path[..path.len() - 1]
            .iter()
            .rev()
            .find(|n| matches!(n.widget, Widget::Repeat { .. }))
            .copied()
    }

    /// The first widget that keeps its value under `binding`, not counting those in repeated rows
    /// (what they are bound to is a field of an element, which only the rows can see).
    #[must_use]
    pub fn binding_node(&self, binding: &str) -> Option<&Node> {
        self.binding_node_from(None, binding)
    }

    /// The widget a condition on the widget `from` means by `binding`: one in the same repeated
    /// rows if there is one (the row's own field), otherwise one outside any rows.
    #[must_use]
    pub fn binding_node_from(&self, from: Option<NodeId>, binding: &str) -> Option<&Node> {
        let binding = binding.trim();
        if binding.is_empty() {
            return None;
        }
        let keeps = |n: &Node| n.widget.binding().is_some_and(|b| b.trim() == binding);
        if let Some(rows) = from.and_then(|f| self.repeat_of(f)) {
            let mut found = None;
            for c in &rows.children {
                c.walk(&mut |n| {
                    if found.is_none() && keeps(n) {
                        found = Some(n.id);
                    }
                });
            }
            if let Some(id) = found {
                return self.get(id);
            }
        }
        let mut found = None;
        self.root.walk_outside_rows(&mut |n| {
            if found.is_none() && keeps(n) {
                found = Some(n.id);
            }
        });
        found.and_then(|id| self.get(id))
    }

    /// The bindings a condition can test, each once, with the kind of value it keeps, in the
    /// order they come in the document. Outside repeated rows.
    #[must_use]
    pub fn testable_bindings(&self) -> Vec<(String, crate::gate::ValueKind)> {
        self.testable_bindings_from(None)
    }

    /// The bindings a condition on the widget `from` can test: the fields of its own repeated rows
    /// first, if it is in some, then those outside.
    #[must_use]
    pub fn testable_bindings_from(
        &self,
        from: Option<NodeId>,
    ) -> Vec<(String, crate::gate::ValueKind)> {
        let mut out: Vec<(String, crate::gate::ValueKind)> = Vec::new();
        let mut add = |n: &Node| {
            if let (Some(b), Some(kind)) = (n.widget.binding(), n.widget.value_kind()) {
                let b = b.trim();
                if !b.is_empty() && !out.iter().any(|(name, _)| name == b) {
                    out.push((b.to_owned(), kind));
                }
            }
        };
        if let Some(rows) = from.and_then(|f| self.repeat_of(f)) {
            for c in &rows.children {
                c.walk(&mut |n| add(n));
            }
        }
        self.root.walk_outside_rows(&mut |n| add(n));
        out
    }

    /// How many layouts are above `id`: 0 for the top layout (and for an id that is not there).
    fn depth_of(&self, id: NodeId) -> usize {
        let mut depth = 0;
        let mut at = id;
        while let Some((parent, _)) = self.parent_of(at) {
            depth += 1;
            at = parent;
        }
        depth
    }

    /// The component whose tree holds `id`, if it is in one.
    fn component_holding(&self, id: NodeId) -> Option<ComponentId> {
        self.components
            .iter()
            .find(|c| c.root.find(id).is_some())
            .map(|c| c.id)
    }

    /// Whether the component `from` is, or uses (through other components too), the component
    /// `target`.
    fn component_reaches(&self, from: ComponentId, target: ComponentId) -> bool {
        let mut seen = HashSet::new();
        let mut todo = vec![from];
        while let Some(id) = todo.pop() {
            if id == target {
                return true;
            }
            if !seen.insert(id) {
                continue;
            }
            if let Some(c) = self.component(id) {
                c.root.walk(&mut |n| {
                    if let Widget::Use { component, .. } = n.widget {
                        todo.push(component);
                    }
                });
            }
        }
        false
    }

    /// Why `node` can't go inside `parent`, if it can't: repeated rows hold neither more rows nor
    /// anything that floats over the rest (it would be there once for every row).
    fn placement_problem(&self, node: &Node, parent: NodeId) -> Option<&'static str> {
        if self.depth_of(parent) + node.levels() > MAX_DEPTH {
            return Some("layouts can't be nested that deep");
        }
        if let Some(why) = menu_problem(self.get(parent).map(|p| &p.widget), node) {
            return Some(why);
        }
        if let Some(inside) = self.component_holding(parent) {
            // A component is used many times over, and can't hold what is drawn once, or rows
            // (whose list the component has no way to name), or itself.
            let mut problem = None;
            node.walk(&mut |n| {
                if n.widget.is_floating() || matches!(n.widget, Widget::Repeat { .. }) {
                    problem = Some("a component can't hold a window, dialog, panel or rows");
                } else if let Widget::Use { component, .. } = n.widget
                    && self.component_reaches(component, inside)
                {
                    problem = Some("a component can't be used inside itself");
                }
            });
            if problem.is_some() {
                return problem;
            }
        }
        let in_rows = self
            .get(parent)
            .is_some_and(|p| matches!(p.widget, Widget::Repeat { .. }))
            || self.repeat_of(parent).is_some();
        if !in_rows {
            return None;
        }
        let (mut rows, mut floating) = (false, false);
        node.walk(&mut |n| {
            rows |= matches!(n.widget, Widget::Repeat { .. });
            floating |= n.widget.is_floating();
        });
        if rows {
            Some("repeated rows can't go inside repeated rows")
        } else if floating {
            Some("a window, dialog or panel can't go inside repeated rows")
        } else {
            None
        }
    }

    /// Whether a new widget of `kind` may go inside `parent`, as far as the rules for menus say
    /// (the other rules are checked when it is put there). For the palette to refuse a drop
    /// before it is made.
    #[must_use]
    pub fn kind_fits_in(&self, kind: Kind, parent: NodeId) -> bool {
        let probe = Node {
            id: NodeId(u64::MAX),
            name: String::new(),
            widget: Widget::new(kind),
            layout: Layout::default(),
            style: Style::default(),
            visible: Gate::Always,
            enabled: Gate::Always,
            tooltip: String::new(),
            accessible_name: String::new(),
            labelled_by: None,
            children: Vec::new(),
        };
        menu_problem(self.get(parent).map(|p| &p.widget), &probe).is_none()
    }

    /// Keeps a picture in the document under a name no other picture has, and returns the name.
    pub fn add_image(&mut self, wanted: &str, data: std::sync::Arc<[u8]>) -> String {
        let base = match wanted.trim() {
            "" => "Image",
            w => w,
        };
        let taken = |name: &str| {
            self.images
                .iter()
                .any(|i| i.name.eq_ignore_ascii_case(name))
        };
        let mut name = base.to_owned();
        let mut n = 2;
        while taken(&name) {
            name = format!("{base} ({n})");
            n += 1;
        }
        self.images.push(EmbeddedImage {
            name: name.clone(),
            data,
        });
        name
    }

    /// A new node of `kind`, not yet in the tree, with an id of its own.
    pub fn create(&mut self, kind: Kind) -> Node {
        Node {
            id: self.fresh_id(),
            name: self.unique_name(kind),
            widget: Widget::new(kind),
            layout: Layout::starting(kind),
            style: Style::default(),
            visible: Gate::Always,
            enabled: Gate::Always,
            tooltip: String::new(),
            accessible_name: String::new(),
            labelled_by: None,
            children: Vec::new(),
        }
    }

    /// A name for a new widget of `kind` that no node has yet: "Button 1", "Button 2" and so on.
    #[must_use]
    pub fn unique_name(&self, kind: Kind) -> String {
        let mut taken = HashSet::new();
        self.walk_all(|n| {
            taken.insert(n.name.as_str());
        });
        let mut number = 1;
        loop {
            let name = format!("{} {number}", kind.name());
            if !taken.contains(name.as_str()) {
                return name;
            }
            number += 1;
        }
    }

    pub(crate) fn fresh_id(&mut self) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        id
    }

    /// The node with this id.
    #[must_use]
    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.roots().find_map(|r| r.find(id))
    }

    /// The node with this id, for editing its name or widget. Don't change `children` directly:
    /// use [`Document::insert`] and the other operations, which keep the tree valid.
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        if self.root.find(id).is_some() {
            return self.root.find_mut(id);
        }
        self.components.iter_mut().find_map(|c| c.root.find_mut(id))
    }

    /// The parent of a node and the node's position among its siblings. The root has none.
    #[must_use]
    pub fn parent_of(&self, id: NodeId) -> Option<(NodeId, usize)> {
        let mut found = None;
        self.walk_all(|n| {
            if let Some(i) = n.children.iter().position(|c| c.id == id) {
                found = Some((n.id, i));
            }
        });
        found
    }

    /// Calls `f` on every node of the design itself, parents before children. What is inside the
    /// components is not included (see [`Document::walk_all`]).
    pub fn walk<'a>(&'a self, mut f: impl FnMut(&'a Node)) {
        self.root.walk(&mut f);
    }

    /// Calls `f` on every node of the design and of every component.
    pub fn walk_all<'a>(&'a self, mut f: impl FnMut(&'a Node)) {
        for r in self.roots() {
            r.walk(&mut f);
        }
    }

    /// The top of the design, then the top of each component.
    fn roots(&self) -> impl Iterator<Item = &Node> {
        std::iter::once(&self.root).chain(self.components.iter().map(|c| &c.root))
    }

    /// Calls `f` on every node that is not inside repeated rows (the Repeat itself is called, what
    /// is in it is not).
    pub fn walk_outside_rows<'a>(&'a self, mut f: impl FnMut(&'a Node)) {
        self.root.walk_outside_rows(&mut f);
    }

    /// Whether `ancestor` is `id` or contains it.
    #[must_use]
    pub fn contains(&self, ancestor: NodeId, id: NodeId) -> bool {
        self.get(ancestor).is_some_and(|a| a.find(id).is_some())
    }

    /// Puts `node` inside `parent` at `index` (past the end means last).
    ///
    /// # Errors
    /// If `parent` is missing or is not a container, or an id in `node` is already used.
    pub fn insert(&mut self, parent: NodeId, index: usize, node: Node) -> Result<(), Error> {
        let mut used = HashSet::new();
        self.walk_all(|n| {
            used.insert(n.id);
        });
        let mut clash = false;
        node.walk(&mut |n| clash |= used.contains(&n.id));
        if clash {
            return Err(Error::NotAllowed("that widget's id is already in use"));
        }
        if matches!(node.widget, Widget::Panel { .. }) && parent != self.root.id {
            return Err(Error::NotAllowed("a panel can only go in the top layout"));
        }
        if let Some(why) = self.placement_problem(&node, parent) {
            return Err(Error::NotAllowed(why));
        }
        let p = self.get_mut(parent).ok_or(Error::NoSuchNode)?;
        if !p.widget.is_container() {
            return Err(Error::NotAllowed("only layouts can hold widgets"));
        }
        let index = index.min(p.children.len());
        p.children.insert(index, node);
        Ok(())
    }

    /// Takes a node out of the tree and returns it, with everything inside it. The root stays.
    pub fn remove(&mut self, id: NodeId) -> Option<Node> {
        let (parent, index) = self.parent_of(id)?;
        let p = self.get_mut(parent)?;
        Some(p.children.remove(index))
    }

    /// Moves a node to `index` inside `new_parent`. `index` counts the new parent's children as
    /// they are before the move, so "drop before the third child" is always `2`.
    ///
    /// # Errors
    /// If either node is missing, the target is not a container, or the node would end up inside
    /// itself.
    pub fn move_node(&mut self, id: NodeId, new_parent: NodeId, index: usize) -> Result<(), Error> {
        let (old_parent, old_index) = self.check_move(id, new_parent)?;
        let index = if old_parent == new_parent && index > old_index {
            index - 1
        } else {
            index
        };
        let node = self.remove(id).ok_or(Error::NoSuchNode)?;
        self.insert(new_parent, index, node)
    }

    /// Whether `id` could be moved inside `new_parent`, and if so where it is now (its parent and
    /// place). Checked before anything is taken out: a node that fails to go in would be lost.
    fn check_move(&self, id: NodeId, new_parent: NodeId) -> Result<(NodeId, usize), Error> {
        if self.get(id).is_none() || self.get(new_parent).is_none() {
            return Err(Error::NoSuchNode);
        }
        if self.contains(id, new_parent) {
            return Err(Error::NotAllowed("a widget can't go inside itself"));
        }
        let from = self
            .parent_of(id)
            .ok_or(Error::NotAllowed("the top layout can't be moved"))?;
        if !self
            .get(new_parent)
            .is_some_and(|p| p.widget.is_container())
        {
            return Err(Error::NotAllowed("only layouts can hold widgets"));
        }
        if new_parent != self.root.id
            && self
                .get(id)
                .is_some_and(|n| matches!(n.widget, Widget::Panel { .. }))
        {
            return Err(Error::NotAllowed("a panel can only go in the top layout"));
        }
        if let Some(why) = self
            .get(id)
            .and_then(|n| self.placement_problem(n, new_parent))
        {
            return Err(Error::NotAllowed(why));
        }
        Ok(from)
    }

    /// Whether `id` may be moved inside `new_parent`.
    #[must_use]
    pub fn can_move(&self, id: NodeId, new_parent: NodeId) -> bool {
        self.check_move(id, new_parent).is_ok()
    }

    /// Moves several nodes together to `index` inside `new_parent`, keeping the order they have in
    /// the document. `index` counts the new parent's children as they are before the move, as for
    /// [`move_node`](Self::move_node). Either all move or none does.
    ///
    /// # Errors
    /// If any of them could not be moved there (see `move_node`).
    pub fn move_nodes(
        &mut self,
        ids: &[NodeId],
        new_parent: NodeId,
        index: usize,
    ) -> Result<(), Error> {
        let mut ordered = Vec::new();
        self.walk_all(|n| {
            if ids.contains(&n.id) {
                ordered.push(n.id);
            }
        });
        let mut before = 0;
        for &id in &ordered {
            let (parent, at) = self.check_move(id, new_parent)?;
            if parent == new_parent && at < index {
                before += 1;
            }
        }
        // A node's place is only known once those before it have gone, so take them all out first.
        let mut nodes = Vec::new();
        for &id in &ordered {
            nodes.push(self.remove(id).ok_or(Error::NoSuchNode)?);
        }
        let at = index.saturating_sub(before);
        for (k, node) in nodes.into_iter().enumerate() {
            self.insert(new_parent, at.saturating_add(k), node)?;
        }
        Ok(())
    }

    /// Moves a node `delta` places among its siblings (negative is earlier), stopping at the ends.
    /// Returns whether it moved.
    pub fn shift(&mut self, id: NodeId, delta: isize) -> bool {
        let Some((parent, index)) = self.parent_of(id) else {
            return false;
        };
        let Some(p) = self.get_mut(parent) else {
            return false;
        };
        let target = index
            .saturating_add_signed(delta)
            .min(p.children.len().saturating_sub(1));
        if target == index {
            return false;
        }
        let node = p.children.remove(index);
        p.children.insert(target, node);
        true
    }

    /// Copies a node, and everything inside it, to just after the original. The copies get new ids.
    /// Returns the copy's id.
    pub fn duplicate(&mut self, id: NodeId) -> Option<NodeId> {
        let (parent, index) = self.parent_of(id)?;
        let mut copy = self.get(id)?.clone();
        self.renumber(&mut copy);
        let new_id = copy.id;
        self.insert(parent, index + 1, copy).ok()?;
        Some(new_id)
    }

    pub(crate) fn renumber(&mut self, node: &mut Node) {
        let mut map = std::collections::HashMap::new();
        self.renumber_into(node, &mut map);
        remap_links(node, &map);
    }

    fn renumber_into(
        &mut self,
        node: &mut Node,
        map: &mut std::collections::HashMap<NodeId, NodeId>,
    ) {
        let old = node.id;
        node.id = self.fresh_id();
        map.insert(old, node.id);
        for c in &mut node.children {
            self.renumber_into(c, map);
        }
    }

    /// Refuses fonts and pictures bigger than the designer would have kept: a file can hold
    /// anything, and they are decoded as soon as they are drawn.
    fn check_embedded(&self) -> Result<(), Error> {
        if self.theme.fonts.len() > MAX_FONTS {
            return Err(Error::Invalid(format!("more than {MAX_FONTS} fonts")));
        }
        if let Some(f) = self
            .theme
            .fonts
            .iter()
            .find(|f| f.data.len() > crate::theme::MAX_FONT_BYTES)
        {
            return Err(Error::Invalid(format!(
                "the font \"{}\" is too big",
                f.name
            )));
        }
        for i in &self.images {
            let too_big = |why: &str| Error::Invalid(format!("the picture \"{}\" {why}", i.name));
            if i.data.len() > MAX_IMAGE_BYTES {
                return Err(too_big("is too big"));
            }
            match image_size(&i.data) {
                Some((w, h)) if w <= MAX_IMAGE_SIDE && h <= MAX_IMAGE_SIDE => {}
                Some(_) => return Err(too_big("has too many pixels")),
                None => return Err(too_big("is not a PNG or JPEG")),
            }
        }
        Ok(())
    }

    /// Writes the document as RON text.
    ///
    /// # Errors
    /// If serializing fails, which a valid document does not do.
    pub fn to_ron(&self) -> Result<String, Error> {
        let config = ron::ser::PrettyConfig::new()
            .indentor("    ".to_owned())
            .struct_names(true);
        Ok(ron::ser::to_string_pretty(self, config)?)
    }

    /// Reads a document from RON text, checking it makes sense.
    ///
    /// # Errors
    /// If the text is not RON of this shape, is from a newer Angland, or breaks the tree's rules
    /// (repeated ids, children inside something that is not a layout).
    pub fn from_ron(text: &str) -> Result<Self, Error> {
        if text.len() > MAX_FILE_BYTES {
            return Err(Error::Invalid(format!(
                "the file is {} MB, more than the {} MB Angland opens",
                text.len() / (1024 * 1024),
                MAX_FILE_BYTES / (1024 * 1024)
            )));
        }
        // `implicit_some` lets a number stand where an optional one is expected, so files from
        // before a number became optional (a layout's spacing) still load.
        // A node is about four levels of RON, so the reader's usual limit (128) would refuse a design
        // only a few dozen layouts deep. `MAX_DEPTH` is the limit that counts, and is checked below.
        let mut doc: Document = ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
            .with_recursion_limit(512)
            .from_str(text)?;
        if doc.version > FORMAT_VERSION {
            return Err(Error::Version(doc.version));
        }
        doc.version = FORMAT_VERSION;
        doc.check_embedded()?;
        if doc.root.levels() > MAX_DEPTH + 1 {
            return Err(Error::Invalid(format!(
                "layouts are nested more than {MAX_DEPTH} deep"
            )));
        }
        if !doc.root.widget.is_container() {
            return Err(Error::Invalid("the top widget is not a layout".into()));
        }
        let mut seen = HashSet::new();
        let mut problem = None;
        let mut max = 0;
        doc.theme.clamp();
        doc.root.clamp_layouts();
        for c in &mut doc.components {
            c.root.clamp_layouts();
        }
        doc.check_components()?;
        doc.check_imports()?;
        let root_id = doc.root.id;
        doc.walk_all(|n| {
            if n.id != root_id
                && n.children
                    .iter()
                    .any(|c| matches!(c.widget, Widget::Panel { .. }))
            {
                problem = Some(format!(
                    "\"{}\" has a panel inside it, which can only go in the top layout",
                    n.name
                ));
            }
            if matches!(n.widget, Widget::Repeat { .. }) {
                for c in &n.children {
                    c.walk(&mut |inner| {
                        if matches!(inner.widget, Widget::Repeat { .. }) {
                            problem = Some(format!(
                                "\"{}\" has repeated rows inside it, inside \"{}\"'s rows",
                                inner.name, n.name
                            ));
                        } else if inner.widget.is_floating() {
                            problem = Some(format!(
                                "\"{}\" is a window, dialog or panel inside repeated rows",
                                inner.name
                            ));
                        }
                    });
                }
            }
            if !seen.insert(n.id) {
                problem = Some(format!("the id {} is used twice", n.id.0));
            }
            if !n.widget.is_container() && !n.children.is_empty() {
                problem = Some(format!(
                    "\"{}\" is not a layout but has widgets inside",
                    n.name
                ));
            }
            max = max.max(n.id.0);
        });
        if let Some(p) = problem {
            return Err(Error::Invalid(p));
        }
        doc.next_id = max + 1;
        doc.next_component = doc
            .components
            .iter()
            .map(|c| c.id.0)
            .chain(
                doc.imports
                    .iter()
                    .flat_map(|i| i.components.iter().map(|n| n.id.0)),
            )
            .max()
            .unwrap_or(0)
            + 1;
        Ok(doc)
    }

    // ----- Components -----

    /// The components, in the order they were made.
    #[must_use]
    pub fn components(&self) -> &[Component] {
        &self.components
    }

    /// The component with this id.
    #[must_use]
    pub fn component(&self, id: ComponentId) -> Option<&Component> {
        self.components.iter().find(|c| c.id == id)
    }

    /// The component with this id, to change its name. Its inputs are changed with
    /// [`Document::set_params`] and what is in it with the operations on nodes.
    pub fn component_mut(&mut self, id: ComponentId) -> Option<&mut Component> {
        self.components.iter_mut().find(|c| c.id == id)
    }

    /// The component whose tree starts at `root`.
    #[must_use]
    pub fn component_rooted_at(&self, root: NodeId) -> Option<&Component> {
        self.components.iter().find(|c| c.root.id == root)
    }

    /// Makes a component of `root`, a layout that is not in the tree and has ids of its own, and
    /// gives its id.
    ///
    /// # Errors
    /// If the name is empty or taken, there are too many components, `root` is not a layout, an id
    /// in it is in use, or it holds a window, dialog, panel or rows.
    pub fn add_component(&mut self, name: &str, root: Node) -> Result<ComponentId, Error> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::NotAllowed("a component needs a name"));
        }
        if self.component_name_taken(name, None) {
            return Err(Error::NotAllowed("another component has that name"));
        }
        if self.components.len() >= MAX_COMPONENTS {
            return Err(Error::NotAllowed("there are too many components"));
        }
        if !root.widget.is_container() {
            return Err(Error::NotAllowed("a component is made of a layout"));
        }
        if matches!(root.widget, Widget::Repeat { .. }) || root.widget.is_floating() {
            return Err(Error::NotAllowed(
                "a component can't be a window, dialog, panel or rows",
            ));
        }
        let mut used = HashSet::new();
        self.walk_all(|n| {
            used.insert(n.id);
        });
        let mut problem = None;
        root.walk(&mut |n| {
            if used.contains(&n.id) {
                problem = Some("that widget's id is already in use");
            } else if n.widget.is_floating() || matches!(n.widget, Widget::Repeat { .. }) {
                problem = Some("a component can't hold a window, dialog, panel or rows");
            } else if let Widget::Use { component, .. } = n.widget
                && self.component(component).is_none()
            {
                problem = Some("that widget uses a component that is not there");
            }
        });
        if let Some(why) = problem {
            return Err(Error::NotAllowed(why));
        }
        let id = ComponentId(self.next_component);
        self.next_component += 1;
        self.components.push(Component {
            id,
            name: name.to_owned(),
            params: Vec::new(),
            root,
            from: None,
        });
        Ok(id)
    }

    /// Makes a component of the widgets `ids`, which must be in the same layout, and puts a use of
    /// it where the first of them was. One layout alone becomes the component's top; anything
    /// else is put in a vertical layout that does. Every value the widgets keep (and every value
    /// their conditions test) becomes a data slot named for the first part of its binding
    /// (`account` for `account.name`), which the use points at that same field, so that the design
    /// looks and works just as it did. Gives the component's id and the use's.
    ///
    /// # Errors
    /// If `ids` is empty, holds the top layout, is not all in one layout, or the widgets can't make
    /// a component (see [`Document::add_component`]); then nothing is changed.
    pub fn make_component(
        &mut self,
        ids: &[NodeId],
        name: &str,
    ) -> Result<(ComponentId, NodeId), Error> {
        // In the order they are in, with nothing that is inside another of them.
        let mut chosen: Vec<NodeId> = Vec::new();
        self.walk_all(|n| {
            let inside_another = ids
                .iter()
                .any(|other| *other != n.id && self.contains(*other, n.id));
            if ids.contains(&n.id) && !inside_another {
                chosen.push(n.id);
            }
        });
        if chosen.is_empty() {
            return Err(Error::NotAllowed(
                "select the widgets to make a component of",
            ));
        }
        let mut places = Vec::new();
        for id in &chosen {
            let (parent, index) = self.parent_of(*id).ok_or(Error::NotAllowed(
                "the top layout can't be made a component",
            ))?;
            places.push((parent, index));
        }
        let mut has_widget = false;
        for id in &chosen {
            if let Some(n) = self.get(*id) {
                n.walk(&mut |inner| has_widget |= !inner.widget.is_container());
            }
        }
        if !has_widget {
            return Err(Error::NotAllowed(
                "there is nothing in them to make a component of: add widgets first",
            ));
        }
        let parent = places[0].0;
        if places.iter().any(|(p, _)| *p != parent) {
            return Err(Error::NotAllowed(
                "the widgets to make a component of must be in the same layout",
            ));
        }
        let first_index = places.iter().map(|(_, i)| *i).min().unwrap_or(0);
        // Out they come, last first, so that the places stay right; they go back if it fails.
        let mut taken: Vec<(usize, Node)> = Vec::new();
        for (id, (_, index)) in chosen.iter().zip(&places).rev() {
            let node = self.remove(*id).ok_or(Error::NoSuchNode)?;
            taken.push((*index, node));
        }
        taken.reverse();
        let put_back = |doc: &mut Document, taken: Vec<(usize, Node)>| {
            for (index, node) in taken {
                let _ = doc.insert(parent, index, node);
            }
        };
        let root = if let [(_, only)] = taken.as_slice()
            && only.widget.is_container()
            && !only.widget.is_floating()
            && !matches!(only.widget, Widget::Repeat { .. })
        {
            only.clone()
        } else {
            let mut wrapper = self.create(Kind::Vertical);
            wrapper.children = taken.iter().map(|(_, n)| n.clone()).collect();
            wrapper
        };
        let slots = slots_of(&root);
        let id = match self.add_component(name, root) {
            Ok(id) => id,
            Err(e) => {
                put_back(self, taken);
                return Err(e);
            }
        };
        if self
            .set_params(
                id,
                slots
                    .iter()
                    .map(|s| Param {
                        name: s.clone(),
                        kind: ParamKind::Slot,
                        default: String::new(),
                    })
                    .collect(),
            )
            .is_err()
        {
            // Not possible with names that were checked; but if so, nothing is left half done.
            let _ = self.remove_component(id);
            put_back(self, taken);
            return Err(Error::NotAllowed("the component's inputs are not valid"));
        }
        let mut used = self.create_use(id).ok_or(Error::NoSuchNode)?;
        used.widget = Widget::Use {
            component: id,
            args: slots
                .into_iter()
                .map(|s| crate::component::Arg {
                    param: s.clone(),
                    value: s,
                })
                .collect(),
        };
        let use_id = used.id;
        self.insert(parent, first_index, used)?;
        Ok((id, use_id))
    }

    /// The tree of a component with the uses inside it put in, as it is drawn while the component
    /// is being edited (see [`Document::expanded_root`]).
    #[must_use]
    pub fn expanded_component(&self, id: ComponentId) -> Option<Node> {
        Some(self.expand_node(&self.component(id)?.root, 0))
    }

    /// Gives a component another name.
    ///
    /// # Errors
    /// If there is no such component, or the name is empty or another component has it.
    pub fn rename_component(&mut self, id: ComponentId, name: &str) -> Result<(), Error> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::NotAllowed("a component needs a name"));
        }
        if self.component_name_taken(name, Some(id)) {
            return Err(Error::NotAllowed("another component has that name"));
        }
        let component = self.component_mut(id).ok_or(Error::NoSuchNode)?;
        if component.from.is_some() {
            return Err(Error::NotAllowed(
                "the component comes from another file: rename it there",
            ));
        }
        name.clone_into(&mut component.name);
        Ok(())
    }

    /// Whether a component other than `except` is called `name` (the case of letters is ignored).
    #[must_use]
    pub fn component_name_taken(&self, name: &str, except: Option<ComponentId>) -> bool {
        self.components
            .iter()
            .any(|c| Some(c.id) != except && c.name.eq_ignore_ascii_case(name))
    }

    /// Takes a component away, and gives it back with what is in it.
    ///
    /// # Errors
    /// If there is no such component or it is still used somewhere.
    pub fn remove_component(&mut self, id: ComponentId) -> Result<Component, Error> {
        let index = self
            .components
            .iter()
            .position(|c| c.id == id)
            .ok_or(Error::NoSuchNode)?;
        if self.components[index].from.is_some() {
            return Err(Error::NotAllowed(
                "the component comes from another file: remove the import instead",
            ));
        }
        if !self.uses_of(id).is_empty() {
            return Err(Error::NotAllowed("the component is still used"));
        }
        Ok(self.components.remove(index))
    }

    /// Every use of the component, wherever it is.
    #[must_use]
    pub fn uses_of(&self, id: ComponentId) -> Vec<NodeId> {
        let mut found = Vec::new();
        self.walk_all(|n| {
            if matches!(n.widget, Widget::Use { component, .. } if component == id) {
                found.push(n.id);
            }
        });
        found
    }

    /// Gives a component new inputs. What the uses were given for an input that has gone is
    /// forgotten; the widgets inside the component keep the names they have.
    ///
    /// # Errors
    /// If there is no such component, there are too many inputs, a name is not a Rust name or is
    /// used twice.
    pub fn set_params(&mut self, id: ComponentId, params: Vec<Param>) -> Result<(), Error> {
        check_params(&params).map_err(Error::Invalid)?;
        if self.component(id).is_some_and(|c| c.from.is_some()) {
            return Err(Error::NotAllowed(
                "the component comes from another file: change it there",
            ));
        }
        self.component_mut(id)
            .ok_or(Error::NoSuchNode)?
            .params
            .clone_from(&params);
        let mut uses = self.uses_of(id);
        uses.dedup();
        for use_id in uses {
            if let Some(Widget::Use { args, .. }) = self.get_mut(use_id).map(|n| &mut n.widget) {
                args.retain(|a| params.iter().any(|p| p.name == a.param));
            }
        }
        Ok(())
    }

    /// A new use of a component, not yet in the tree, with an id of its own.
    pub fn create_use(&mut self, component: ComponentId) -> Option<Node> {
        self.component(component)?;
        let mut node = self.create(Kind::Use);
        // Named for the component (with a number if another widget has that name already).
        let wanted = self.component(component)?.name.clone();
        let mut taken = HashSet::new();
        self.walk_all(|n| {
            taken.insert(n.name.clone());
        });
        node.name.clone_from(&wanted);
        let mut number = 2;
        while taken.contains(&node.name) {
            node.name = format!("{wanted} {number}");
            number += 1;
        }
        node.widget = Widget::Use {
            component,
            args: Vec::new(),
        };
        Some(node)
    }

    /// The tree a use stands for: its component's, with the use's inputs filled in. `None` for a
    /// node that is not a use of a component that is there.
    #[must_use]
    pub fn expand_use(&self, node: &Node) -> Option<Node> {
        let Widget::Use { component, args } = &node.widget else {
            return None;
        };
        let c = self.component(*component)?;
        Some(c.expand(args, &|id, name| {
            self.component(id)?.param(name).map(|p| p.kind)
        }))
    }

    /// The design as it is drawn and as code is made of it: each use of a component (also inside
    /// the components) replaced by what it stands for. The use stays as a vertical layout round
    /// what it stands for, with its own size, margin, style, conditions and id, named after the
    /// component. The widgets inside get ids made from the use's and their own, so that every use
    /// has widgets of its own ([`NodeId::is_inside_use`] tells them from the design's).
    #[must_use]
    pub fn expanded_root(&self) -> Node {
        let mut root = self.expand_node(&self.root, 0);
        root.resolve_label_links();
        root
    }

    /// Whether any widget takes its accessible name from a label. (Code is then made from
    /// [`Document::expanded`], where the name is in each widget.)
    #[must_use]
    pub fn has_label_links(&self) -> bool {
        let mut any = self.root.labelled_by.is_some();
        self.walk_all(|n| any |= n.labelled_by.is_some());
        any
    }

    /// For each widget that is inside a use of a component in the design, the use it is inside
    /// (the outermost, when uses are inside uses). Such a widget has an id of the expanded design
    /// (see [`Document::expanded_root`]) that nothing in the design itself has, so this is how
    /// something said about it is shown on the use.
    #[must_use]
    pub fn use_owners(&self) -> std::collections::HashMap<NodeId, NodeId> {
        fn go(
            n: &Node,
            owner: Option<NodeId>,
            uses: &HashSet<NodeId>,
            map: &mut std::collections::HashMap<NodeId, NodeId>,
        ) {
            let owner = owner.or_else(|| uses.contains(&n.id).then_some(n.id));
            if let Some(o) = owner
                && n.id != o
            {
                map.insert(n.id, o);
            }
            for c in &n.children {
                go(c, owner, uses, map);
            }
        }
        let mut uses = HashSet::new();
        self.walk(|n| {
            if matches!(n.widget, Widget::Use { .. }) {
                uses.insert(n.id);
            }
        });
        let mut map = std::collections::HashMap::new();
        if !uses.is_empty() {
            go(&self.expanded_root(), None, &uses, &mut map);
        }
        map
    }

    /// A copy of the document with every use put in (see [`Document::expanded_root`]), and so no
    /// components: what code is generated from.
    #[must_use]
    pub fn expanded(&self) -> Document {
        let mut copy = self.clone();
        copy.root = self.expanded_root();
        copy.components.clear();
        copy
    }

    fn expand_node(&self, n: &Node, depth: usize) -> Node {
        let mut copy = n.clone();
        if matches!(n.widget, Widget::Use { .. }) && depth < MAX_USE_DEPTH {
            if let Some(mut inner) = self.expand_use(n) {
                renumber_inside(&mut inner, n.id.0);
                if let Widget::Use { component, .. } = n.widget
                    && let Some(c) = self.component(component)
                {
                    copy.name = format!("{}: {}", c.name, n.name);
                }
                copy.widget = Widget::Vertical { spacing: Some(0.0) };
                copy.children = vec![self.expand_node(&inner, depth + 1)];
            }
            return copy;
        }
        copy.children = n
            .children
            .iter()
            .map(|c| self.expand_node(c, depth))
            .collect();
        copy
    }

    /// Looks over the components and what uses them, on loading.
    fn check_components(&self) -> Result<(), Error> {
        let bad = |why: String| Err(Error::Invalid(why));
        if self.components.len() > MAX_COMPONENTS {
            return bad(format!("more than {MAX_COMPONENTS} components"));
        }
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for c in &self.components {
            if c.id.0 == 0 || !ids.insert(c.id) {
                return bad(format!("the component id {} is used twice", c.id.0));
            }
            if c.name.trim().is_empty() || !names.insert(c.name.to_ascii_lowercase()) {
                return bad(format!(
                    "the component name \"{}\" is empty or used twice",
                    c.name
                ));
            }
            check_params(&c.params)
                .map_err(|e| Error::Invalid(format!("component \"{}\": {e}", c.name)))?;
            if !c.root.widget.is_container() {
                return bad(format!(
                    "the component \"{}\" is not made of a layout",
                    c.name
                ));
            }
            if c.root.levels() > MAX_DEPTH + 1 {
                return bad(format!("the component \"{}\" is nested too deep", c.name));
            }
            let mut problem = None;
            c.root.walk(&mut |n| {
                if n.widget.is_floating() || matches!(n.widget, Widget::Repeat { .. }) {
                    problem = Some(format!(
                        "\"{}\" is a window, dialog, panel or rows inside component \"{}\"",
                        n.name, c.name
                    ));
                }
            });
            if let Some(p) = problem {
                return bad(p);
            }
        }
        // Every use names a component that is there, and gives only inputs it has.
        let mut problem = None;
        self.walk_all(|n| {
            let Widget::Use { component, args } = &n.widget else {
                return;
            };
            let Some(c) = self.component(*component) else {
                // One from an import that has not been read (yet) is drawn as a note.
                if !self.names_import(*component) {
                    problem = Some(format!("\"{}\" uses a component that is not there", n.name));
                }
                return;
            };
            for a in args {
                match c.param(&a.param) {
                    None => {
                        problem = Some(format!(
                            "\"{}\" gives \"{}\", which component \"{}\" does not have",
                            n.name, a.param, c.name
                        ));
                    }
                    Some(p)
                        if p.kind == ParamKind::Slot
                            && !a.value.is_empty()
                            && !is_binding_path(&a.value) =>
                    {
                        problem = Some(format!(
                            "\"{}\" gives \"{}\" the field \"{}\", which is not a name",
                            n.name, a.param, a.value
                        ));
                    }
                    Some(_) => {}
                }
            }
        });
        if let Some(p) = problem {
            return bad(p);
        }
        // No component uses itself, and what it all comes to is not huge.
        let mut done: std::collections::HashMap<ComponentId, usize> =
            std::collections::HashMap::new();
        let mut open = Vec::new();
        for c in &self.components {
            self.expanded_size(c.id, &mut done, &mut open)?;
        }
        let mut total = 0usize;
        let mut problem = None;
        self.root.walk(&mut |n| {
            total = total.saturating_add(1);
            if let Widget::Use { component, .. } = n.widget {
                match self.expanded_size(component, &mut done, &mut open) {
                    Ok(size) => total = total.saturating_add(size),
                    Err(e) => problem = Some(e),
                }
            }
        });
        if let Some(e) = problem {
            return Err(e);
        }
        if total > MAX_EXPANDED_NODES {
            return bad(format!(
                "the design comes to more than {MAX_EXPANDED_NODES} widgets once its components are put in"
            ));
        }
        Ok(())
    }

    /// How many widgets a component comes to with the components it uses put in; an error if it
    /// uses itself or comes to too many.
    fn expanded_size(
        &self,
        id: ComponentId,
        done: &mut std::collections::HashMap<ComponentId, usize>,
        open: &mut Vec<ComponentId>,
    ) -> Result<usize, Error> {
        if let Some(&size) = done.get(&id) {
            return Ok(size);
        }
        let Some(c) = self.component(id) else {
            return Ok(0);
        };
        if open.contains(&id) {
            return Err(Error::Invalid(format!(
                "the component \"{}\" uses itself",
                c.name
            )));
        }
        open.push(id);
        let mut size = 0usize;
        let mut failed = None;
        c.root.walk(&mut |n| {
            size = size.saturating_add(1);
            if let Widget::Use { component, .. } = n.widget {
                match self.expanded_size(component, done, open) {
                    Ok(inner) => size = size.saturating_add(inner),
                    Err(e) => failed = Some(e),
                }
            }
        });
        open.pop();
        if let Some(e) = failed {
            return Err(e);
        }
        if size > MAX_EXPANDED_NODES {
            return Err(Error::Invalid(format!(
                "the component \"{}\" comes to more than {MAX_EXPANDED_NODES} widgets",
                c.name
            )));
        }
        done.insert(id, size);
        Ok(size)
    }
}

/// Why `node` can't go inside a parent whose widget is `parent`, by the rules for menus: a menu
/// goes only in a menu bar or another menu (and so does nothing else of the kind), a menu bar not
/// in either, and a menu bar holds menus and plain widgets, not other layouts. Everything inside
/// `node` is held to the same rules.
fn menu_problem(parent: Option<&Widget>, node: &Node) -> Option<&'static str> {
    let in_menus = matches!(parent, Some(Widget::MenuBar | Widget::Menu { .. }));
    let is_menu = matches!(node.widget, Widget::Menu { .. });
    let is_bar = matches!(node.widget, Widget::MenuBar);
    if is_menu && !in_menus {
        return Some("a menu can only go in a menu bar or in another menu");
    }
    if is_bar && in_menus {
        return Some("a menu bar can't go inside a menu bar or a menu");
    }
    if matches!(parent, Some(Widget::MenuBar)) && node.widget.is_container() && !is_menu {
        return Some("a menu bar holds menus and plain widgets, not other layouts");
    }
    let inside = Some(&node.widget);
    for c in &node.children {
        if let Some(why) = menu_problem(inside, c) {
            return Some(why);
        }
    }
    None
}

/// How many uses inside uses are put in: more is left as it is. (A document read from a file
/// can't have uses without end; one made some other way might.)
const MAX_USE_DEPTH: usize = 64;

/// The id of a widget inside a use: made from the use's and its own, with the top bit set, which
/// no id of the design has.
fn inside(use_id: u64, id: u64) -> u64 {
    let mut x = use_id.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ id.wrapping_mul(0xBF58_476D_1CE4_E5B9).rotate_left(17);
    x ^= x >> 31;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 29;
    x | (1 << 63)
}

/// Points each label link in `node`'s tree at the new id of what it pointed at, where `map` has
/// one. A link to something outside the tree is left as it was.
pub(crate) fn remap_links(node: &mut Node, map: &std::collections::HashMap<NodeId, NodeId>) {
    if let Some(target) = node.labelled_by
        && let Some(new) = map.get(&target)
    {
        node.labelled_by = Some(*new);
    }
    for c in &mut node.children {
        remap_links(c, map);
    }
}

fn renumber_inside(n: &mut Node, use_id: u64) {
    n.id = NodeId(inside(use_id, n.id.0));
    n.labelled_by = n.labelled_by.map(|t| NodeId(inside(use_id, t.0)));
    for c in &mut n.children {
        renumber_inside(c, use_id);
    }
}

impl NodeId {
    /// Whether this is the id of a widget inside a use (see [`Document::expanded_root`]), and not
    /// of one in the design or in a component.
    #[must_use]
    pub fn is_inside_use(self) -> bool {
        self.0 >> 63 == 1
    }
}

/// The slots a component made of `root` needs: the first part of each value the widgets keep or
/// their conditions test, once each, in the order they come.
fn slots_of(root: &Node) -> Vec<String> {
    let mut slots: Vec<String> = Vec::new();
    root.walk(&mut |n| {
        let mut names: Vec<&str> = n.widget.binding().into_iter().collect();
        for gate in [&n.visible, &n.enabled] {
            if let Gate::When(c) = gate {
                names.push(&c.binding);
            }
        }
        for name in names {
            let first = name.trim().split('.').next().unwrap_or_default();
            if is_param_name(first) && !slots.iter().any(|s| s == first) {
                slots.push(first.to_owned());
            }
        }
    });
    slots.truncate(MAX_PARAMS);
    slots
}

/// Whether `params` are fit to be a component's inputs; why not if they are not.
fn check_params(params: &[Param]) -> Result<(), String> {
    if params.len() > MAX_PARAMS {
        return Err(format!("more than {MAX_PARAMS} inputs"));
    }
    let mut seen = HashSet::new();
    for p in params {
        if !is_param_name(&p.name) {
            return Err(format!("\"{}\" is not a name an input can have", p.name));
        }
        if !seen.insert(p.name.as_str()) {
            return Err(format!("the input \"{}\" is there twice", p.name));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component::Arg;

    /// A document with a Label and a Horizontal layout holding a Button, under the root.
    fn sample() -> (Document, NodeId, NodeId, NodeId) {
        let mut doc = Document::new();
        let label = doc.create(Kind::Label);
        let row = doc.create(Kind::Horizontal);
        let button = doc.create(Kind::Button);
        let (l, r, b) = (label.id, row.id, button.id);
        doc.insert(doc.root.id, 0, label).unwrap();
        doc.insert(doc.root.id, 1, row).unwrap();
        doc.insert(r, 0, button).unwrap();
        (doc, l, r, b)
    }

    /// The root holding a Repeat with a text box "title" and a check box "done" in it, and a
    /// check box "done" outside, which is another value.
    fn rows() -> (Document, NodeId, NodeId, NodeId, NodeId) {
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut outside = doc.create(Kind::Checkbox);
        if let Widget::Checkbox { binding, .. } = &mut outside.widget {
            *binding = "done".into();
        }
        let outside_id = outside.id;
        let repeat = doc.create(Kind::Repeat);
        let repeat_id = repeat.id;
        doc.insert(root, 0, outside).unwrap();
        doc.insert(root, 1, repeat).unwrap();
        let mut inside = doc.create(Kind::Checkbox);
        if let Widget::Checkbox { binding, .. } = &mut inside.widget {
            *binding = "done".into();
        }
        let inside_id = inside.id;
        doc.insert(repeat_id, 0, inside).unwrap();
        let mut title = doc.create(Kind::TextEdit);
        if let Widget::TextEdit { binding, .. } = &mut title.widget {
            *binding = "title".into();
        }
        let title_id = title.id;
        doc.insert(repeat_id, 1, title).unwrap();
        (doc, repeat_id, outside_id, inside_id, title_id)
    }

    #[test]
    fn several_nodes_move_together_in_document_order() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut ids = Vec::new();
        for i in 0..5 {
            let node = doc.create(Kind::Label);
            ids.push(node.id);
            doc.insert(root, i, node).unwrap();
        }
        let group = doc.create(Kind::Vertical);
        let group_id = group.id;
        doc.insert(root, 5, group).unwrap();
        let order = |doc: &Document, parent| -> Vec<NodeId> {
            doc.get(parent)
                .unwrap()
                .children
                .iter()
                .map(|c| c.id)
                .collect()
        };
        // Given out of order, they arrive in the document's order, in the new place.
        doc.move_nodes(&[ids[3], ids[1]], group_id, 0).unwrap();
        assert_eq!(order(&doc, group_id), [ids[1], ids[3]]);
        assert_eq!(order(&doc, root), [ids[0], ids[2], ids[4], group_id]);
        // Within the same parent, "before the group" is still before it, as it was counted.
        doc.move_nodes(&[ids[0], ids[2]], root, 3).unwrap();
        assert_eq!(order(&doc, root), [ids[4], ids[0], ids[2], group_id]);
        // One that can't go stops them all, and nothing is lost.
        let panel = doc.create(Kind::Panel);
        let panel_id = panel.id;
        doc.insert(root, 0, panel).unwrap();
        let before = doc.clone();
        assert!(doc.move_nodes(&[ids[4], panel_id], group_id, 0).is_err());
        assert!(doc.move_nodes(&[group_id], group_id, 0).is_err());
        assert_eq!(doc, before);
        assert!(doc.can_move(ids[4], group_id) && !doc.can_move(panel_id, group_id));
    }

    #[test]
    fn rows_hold_neither_rows_nor_things_that_float() {
        let (mut doc, repeat, _, inside, _) = rows();
        let root = doc.root.id;
        for kind in [Kind::Repeat, Kind::Window, Kind::Modal] {
            let node = doc.create(kind);
            assert!(doc.insert(repeat, 0, node).is_err(), "{kind:?}");
        }
        // Deeper in the rows too, and by moving.
        let group = doc.create(Kind::Group);
        let group_id = group.id;
        doc.insert(repeat, 0, group).unwrap();
        let node = doc.create(Kind::Modal);
        assert!(doc.insert(group_id, 0, node).is_err());
        let window = doc.create(Kind::Window);
        let window_id = window.id;
        doc.insert(root, 0, window).unwrap();
        assert!(doc.move_node(window_id, group_id, 0).is_err());
        assert!(doc.get(window_id).is_some(), "a refused move loses nothing");
        // Rows with a window in them can't be moved in either, and an ordinary widget can.
        assert!(doc.move_node(inside, group_id, 0).is_ok());
        let rows = doc.create(Kind::Repeat);
        assert!(doc.insert(group_id, 0, rows).is_err());
    }

    #[test]
    fn a_file_with_rows_inside_rows_is_refused() {
        let (mut doc, repeat, ..) = rows();
        // Built by hand, since the editing operations refuse it.
        let inner = doc.create(Kind::Repeat);
        doc.get_mut(repeat).unwrap().children.push(inner);
        let text = doc.to_ron().unwrap();
        assert!(Document::from_ron(&text).is_err());
    }

    #[test]
    fn a_condition_in_rows_means_the_rows_own_field_first() {
        let (doc, repeat, outside, inside, title) = rows();
        // From outside: the value outside. From a row: the row's own.
        assert_eq!(doc.binding_node("done").unwrap().id, outside);
        assert_eq!(
            doc.binding_node_from(Some(title), "done").unwrap().id,
            inside
        );
        assert_eq!(
            doc.binding_node_from(Some(outside), "done").unwrap().id,
            outside
        );
        // The rows' fields can't be reached from outside, and the Repeat itself is outside them.
        assert!(doc.binding_node("title").is_none());
        assert!(doc.binding_node_from(Some(repeat), "title").is_none());
        assert!(doc.binding_node_from(Some(title), "title").is_some());
        let names = |from| -> Vec<String> {
            doc.testable_bindings_from(from)
                .into_iter()
                .map(|(n, _)| n)
                .collect()
        };
        assert_eq!(names(None), ["done"]);
        assert_eq!(names(Some(title)), ["done", "title"]);
        assert_eq!(doc.repeat_of(title).unwrap().id, repeat);
        assert!(doc.repeat_of(repeat).is_none());
    }

    #[test]
    fn every_kind_survives_a_round_trip() {
        let mut doc = Document::new();
        let root = doc.root.id;
        for kind in Kind::ALL {
            let node = doc.create(kind);
            let id = node.id;
            let mut parent = root;
            if kind == Kind::Menu {
                let bar = doc.create(Kind::MenuBar);
                parent = bar.id;
                doc.insert(root, usize::MAX, bar).unwrap();
            }
            doc.insert(parent, usize::MAX, node).unwrap();
            if kind.is_container() {
                let inner = doc.create(Kind::Label);
                doc.insert(id, 0, inner).unwrap();
            }
        }
        let back = Document::from_ron(&doc.to_ron().unwrap()).unwrap();
        assert_eq!(doc.root, back.root);
    }

    #[test]
    fn layouts_are_saved_only_when_they_differ() {
        use crate::layout::Align;
        let (mut doc, label, ..) = sample();
        let plain = doc.to_ron().unwrap();
        // Only the root has one: a starting layout is left out.
        assert_eq!(plain.matches("layout:").count(), 1, "{plain}");

        let node = doc.get_mut(label).unwrap();
        node.layout.width = Size::Fixed(120.0);
        node.layout.align = Align::Center;
        node.layout.margin.left = 6.0;
        let text = doc.to_ron().unwrap();
        assert_eq!(text.matches("layout:").count(), 2);
        let back = Document::from_ron(&text).unwrap();
        assert_eq!(
            back.get(label).unwrap().layout,
            doc.get(label).unwrap().layout
        );
    }

    #[test]
    fn a_file_with_wild_layout_numbers_loads_tamed() {
        use crate::layout::Size;
        let (mut doc, label, ..) = sample();
        doc.get_mut(label).unwrap().layout.width = Size::Fixed(1.0e12);
        let back = Document::from_ron(&doc.to_ron().unwrap()).unwrap();
        assert_eq!(
            back.get(label).unwrap().layout.width,
            Size::Fixed(Size::MAX_FIXED)
        );
    }

    #[test]
    fn the_theme_is_saved_only_when_it_differs() {
        use crate::theme::{Base, Rgb};
        let (mut doc, ..) = sample();
        assert!(
            !doc.to_ron().unwrap().contains("theme"),
            "the starting theme is left out"
        );

        doc.theme.base = Base::Light;
        doc.theme.accent = Rgb::new(255, 0, 128);
        doc.theme.background = Some(Rgb::new(250, 250, 240));
        doc.theme.rounding = 2.0;
        let name = doc
            .theme
            .add_font("My font", vec![0, 1, 2, 250, 251].into());
        doc.theme.text_font = name;
        let text = doc.to_ron().unwrap();
        assert!(
            text.contains("#ff0080"),
            "colors are written as hex:
{text}"
        );
        let back = Document::from_ron(&text).unwrap();
        assert_eq!(back.theme, doc.theme);
        assert_eq!(&*back.theme.fonts[0].data, &[0, 1, 2, 250, 251]);
    }

    #[test]
    fn a_theme_with_wild_numbers_loads_tamed() {
        let (mut doc, ..) = sample();
        doc.theme.text.body = 1.0e9;
        doc.theme.rounding = -1.0;
        let back = Document::from_ron(&doc.to_ron().unwrap()).unwrap();
        assert_eq!(back.theme.text.body, crate::theme::Theme::TEXT_RANGE.1);
        assert_eq!(back.theme.rounding, 0.0);
    }

    #[test]
    fn a_file_from_before_spacing_was_optional_still_loads() {
        let (doc, _, row, _) = sample();
        let text = doc.to_ron().unwrap();
        // The old format wrote the number bare.
        let old = text.replace("spacing: None", "spacing: 8.0");
        assert_ne!(
            old, text,
            "there was a spacing to change:
{text}"
        );
        let back = Document::from_ron(&old).unwrap();
        match back.get(row).unwrap().widget {
            crate::Widget::Horizontal { spacing } => assert_eq!(spacing, Some(8.0)),
            _ => panic!("not a row"),
        }
    }

    #[test]
    fn styles_are_saved_only_when_set_and_come_back() {
        use crate::style::Border;
        use crate::theme::Rgb;
        let (mut doc, label, ..) = sample();
        assert!(!doc.to_ron().unwrap().contains("style"));
        let s = &mut doc.get_mut(label).unwrap().style;
        s.text_color = Some(Rgb::new(255, 0, 0));
        s.text_size = Some(30.0);
        s.border = Some(Border {
            color: Rgb::new(0, 255, 0),
            width: 2.0,
        });
        let text = doc.to_ron().unwrap();
        assert_eq!(text.matches("style:").count(), 1, "{text}");
        let back = Document::from_ron(&text).unwrap();
        assert_eq!(
            back.get(label).unwrap().style,
            doc.get(label).unwrap().style
        );
    }

    #[test]
    fn new_widgets_get_names_not_yet_used() {
        let mut doc = Document::new();
        let a = doc.create(Kind::Button);
        assert_eq!(a.name, "Button 1");
        doc.insert(doc.root.id, 0, a).unwrap();
        assert_eq!(doc.create(Kind::Button).name, "Button 2");
        assert_eq!(doc.create(Kind::Label).name, "Label 1");
    }

    #[test]
    fn round_trips_through_ron() {
        let (doc, ..) = sample();
        let text = doc.to_ron().unwrap();
        let back = Document::from_ron(&text).unwrap();
        assert_eq!(doc.root, back.root);
    }

    #[test]
    fn new_ids_after_loading_do_not_clash() {
        let (doc, ..) = sample();
        let mut back = Document::from_ron(&doc.to_ron().unwrap()).unwrap();
        let n = back.create(Kind::Label);
        assert!(back.get(n.id).is_none());
    }

    #[test]
    fn leaves_cannot_hold_children() {
        let (mut doc, label, ..) = sample();
        let extra = doc.create(Kind::Label);
        assert!(doc.insert(label, 0, extra).is_err());
    }

    #[test]
    fn insert_refuses_an_id_already_in_the_tree() {
        let (mut doc, label, ..) = sample();
        let clone = doc.get(label).unwrap().clone();
        assert!(doc.insert(doc.root.id, 0, clone).is_err());
    }

    #[test]
    fn move_reorders_within_a_parent() {
        let (mut doc, label, row, _) = sample();
        // Dropping the label "after the row" is index 2 before the move.
        doc.move_node(label, doc.root.id, 2).unwrap();
        let ids: Vec<_> = doc.root.children.iter().map(|c| c.id).collect();
        assert_eq!(ids, vec![row, label]);
    }

    #[test]
    fn move_into_itself_is_refused() {
        let (mut doc, _, row, button) = sample();
        assert!(doc.move_node(row, row, 0).is_err());
        assert!(doc.move_node(row, button, 0).is_err());
        assert_eq!(doc.parent_of(row).map(|p| p.0), Some(doc.root.id));
    }

    #[test]
    fn move_into_another_layout() {
        let (mut doc, label, row, button) = sample();
        doc.move_node(label, row, 0).unwrap();
        let kids: Vec<_> = doc
            .get(row)
            .unwrap()
            .children
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(kids, vec![label, button]);
    }

    #[test]
    fn the_root_cannot_move_or_go() {
        let (mut doc, _, row, _) = sample();
        assert!(doc.move_node(doc.root.id, row, 0).is_err());
        assert!(doc.remove(doc.root.id).is_none());
    }

    #[test]
    fn shift_stops_at_the_ends() {
        let (mut doc, label, row, _) = sample();
        assert!(!doc.shift(label, -1));
        assert!(doc.shift(label, 1));
        assert_eq!(doc.root.children[0].id, row);
        assert!(!doc.shift(label, 1));
    }

    #[test]
    fn duplicate_gives_the_copy_new_ids() {
        let (mut doc, _, row, button) = sample();
        let copy = doc.duplicate(row).unwrap();
        assert_ne!(copy, row);
        assert_eq!(doc.root.children[2].id, copy);
        let copied_button = doc.get(copy).unwrap().children[0].id;
        assert_ne!(copied_button, button);
        let mut ids = HashSet::new();
        doc.walk(|n| assert!(ids.insert(n.id), "id used twice"));
    }

    #[test]
    fn damaged_files_are_refused() {
        assert!(matches!(
            Document::from_ron("nonsense"),
            Err(Error::Parse(_))
        ));
        let (doc, ..) = sample();
        let text = doc.to_ron().unwrap().replace("version: 1", "version: 99");
        assert!(matches!(Document::from_ron(&text), Err(Error::Version(99))));
    }

    #[test]
    fn a_repeated_id_is_refused() {
        let (doc, label, ..) = sample();
        let text = doc.to_ron().unwrap();
        // Give the Button the Label's id.
        let broken = text.replace("id: 3", &format!("id: {}", label.0));
        assert!(matches!(
            Document::from_ron(&broken),
            Err(Error::Invalid(_))
        ));
    }

    #[test]
    fn the_root_type_and_number_types_are_written_only_when_set() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let slider = doc.create(Kind::Slider);
        let id = slider.id;
        doc.insert(root, 0, slider).unwrap();
        let plain = doc.to_ron().unwrap();
        assert!(
            !plain.contains("root_type") && !plain.contains("number"),
            "{plain}"
        );

        doc.root_type = "crate::Settings".into();
        doc.translate_with = "crate::translate".into();
        if let Some(Widget::Slider { number, .. }) = doc.get_mut(id).map(|n| &mut n.widget) {
            *number = crate::NumberType::U8;
        }
        let text = doc.to_ron().unwrap();
        assert!(
            text.contains("root_type")
                && text.contains("number: U8")
                && text.contains("translate_with"),
            "{text}"
        );
        assert_eq!(Document::from_ron(&text).unwrap(), doc);
        // A file from before these existed still opens.
        assert_eq!(Document::from_ron(&plain).unwrap().root_type, "");
        assert!(!plain.contains("translate_with"));
    }

    #[test]
    fn an_enum_for_a_choice_is_written_only_when_set() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let combo = doc.create(Kind::ComboBox);
        let id = combo.id;
        doc.insert(root, 0, combo).unwrap();
        let plain = doc.to_ron().unwrap();
        assert!(
            !plain.contains("enum_type") && !plain.contains("variants"),
            "{plain}"
        );
        if let Some(Widget::ComboBox {
            enum_type,
            variants,
            ..
        }) = doc.get_mut(id).map(|n| &mut n.widget)
        {
            *enum_type = "crate::Mode".into();
            *variants = vec!["A".into(), "B".into(), "C".into()];
        }
        let text = doc.to_ron().unwrap();
        assert_eq!(Document::from_ron(&text).unwrap(), doc);
        assert!(Document::from_ron(&plain).is_ok());
    }

    #[test]
    fn a_panel_only_goes_in_the_top_layout() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let group = doc.create(Kind::Group);
        let group_id = group.id;
        doc.insert(root, 0, group).unwrap();
        let panel = doc.create(Kind::Panel);
        let panel_id = panel.id;
        assert!(doc.insert(group_id, 0, panel.clone()).is_err());
        doc.insert(root, 0, panel).unwrap();
        assert!(doc.move_node(panel_id, group_id, 0).is_err());
        // Panels are drawn before everything else.
        let order: Vec<NodeId> = doc.root.drawn_in_order().map(|n| n.id).collect();
        assert_eq!(order, [panel_id, group_id]);
    }

    #[test]
    fn a_file_with_a_panel_inside_a_group_is_refused() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let group = doc.create(Kind::Group);
        let group_id = group.id;
        doc.insert(root, 0, group).unwrap();
        // Put it there behind the checks' backs, as a hand-edited file could.
        let panel = doc.create(Kind::Panel);
        doc.get_mut(group_id).unwrap().children.push(panel);
        let text = doc.to_ron().unwrap();
        assert!(Document::from_ron(&text).is_err());
    }

    /// The start of a PNG of the size given: enough for its header to be read.
    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&width.to_be_bytes());
        b.extend_from_slice(&height.to_be_bytes());
        b
    }

    #[test]
    fn a_picture_declaring_too_many_pixels_is_refused_on_open() {
        assert_eq!(image_size(&png_header(640, 480)), Some((640, 480)));
        // A JPEG: start, a comment segment, then the frame header (height 300, width 200).
        let jpg = [
            0xFF, 0xD8, 0xFF, 0xFE, 0x00, 0x04, b'h', b'i', 0xFF, 0xC0, 0x00, 0x11, 8, 0x01, 0x2C,
            0x00, 0xC8,
        ];
        assert_eq!(image_size(&jpg), Some((200, 300)));
        assert_eq!(image_size(&jpg[..10]), None);
        let mut doc = Document::new();
        doc.add_image("big", png_header(MAX_IMAGE_SIDE + 1, 10).into());
        let err = Document::from_ron(&doc.to_ron().unwrap()).unwrap_err();
        assert!(err.to_string().contains("too many pixels"), "{err}");
        let mut doc = Document::new();
        doc.add_image("ok", png_header(MAX_IMAGE_SIDE, MAX_IMAGE_SIDE).into());
        assert!(Document::from_ron(&doc.to_ron().unwrap()).is_ok());
    }

    #[test]
    fn a_file_over_the_size_limit_is_refused_before_it_is_read() {
        let text = " ".repeat(MAX_FILE_BYTES + 1);
        let err = Document::from_ron(&text).unwrap_err();
        assert!(err.to_string().contains("more than"), "{err}");
    }

    #[test]
    fn too_many_sample_rows_are_brought_down_on_open() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let repeat = doc.create(Kind::Repeat);
        let id = repeat.id;
        doc.insert(root, 0, repeat).unwrap();
        if let Some(Widget::Repeat { rows, .. }) = doc.get_mut(id).map(|n| &mut n.widget) {
            *rows = 4_000_000_000;
        }
        let back = Document::from_ron(&doc.to_ron().unwrap()).unwrap();
        assert!(matches!(
            back.get(id).map(|n| &n.widget),
            Some(Widget::Repeat { rows, .. }) if *rows == Widget::MAX_ROWS
        ));
        if let Some(Widget::Repeat { rows, .. }) = doc.get_mut(id).map(|n| &mut n.widget) {
            *rows = 0;
        }
        let back = Document::from_ron(&doc.to_ron().unwrap()).unwrap();
        assert!(matches!(
            back.get(id).map(|n| &n.widget),
            Some(Widget::Repeat { rows: 1, .. })
        ));
    }

    #[test]
    fn pictures_are_kept_under_their_own_names_and_survive_a_save() {
        let png = png_header(1, 1);
        assert_eq!(image_extension(&png), Some("png"));
        assert_eq!(image_extension(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(image_extension(b"GIF89a"), None);
        let mut doc = Document::new();
        assert_eq!(doc.add_image("Logo", png.to_vec().into()), "Logo");
        assert_eq!(doc.add_image("logo", png.to_vec().into()), "logo (2)");
        assert_eq!(doc.add_image(" ", png.to_vec().into()), "Image");
        let back = Document::from_ron(&doc.to_ron().unwrap()).unwrap();
        assert_eq!(back.images, doc.images);
    }

    #[test]
    fn conditions_are_kept_in_a_file_and_the_starting_ones_are_not_written() {
        use crate::gate::{Condition, Gate, Test};
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut b = doc.create(Kind::Button);
        let plain = doc.to_ron().unwrap();
        assert!(!plain.contains("visible") && !plain.contains("enabled"));
        b.enabled = Gate::When(Condition {
            binding: "name".into(),
            test: Test::NotEmpty,
            value: String::new(),
        });
        b.visible = Gate::Never;
        doc.insert(root, 0, b).unwrap();
        let back = Document::from_ron(&doc.to_ron().unwrap()).unwrap();
        assert_eq!(back.root.children[0].enabled, doc.root.children[0].enabled);
        assert_eq!(back.root.children[0].visible, Gate::Never);
    }

    // ----- Components -----

    /// A document with a component "Field" (a label saying `{caption}` and a text box bound to the
    /// slot `value`), and a use of it in the root giving "Name" and the field `user.name`.
    fn with_field() -> (Document, ComponentId, NodeId) {
        let mut doc = Document::new();
        let mut body = doc.create(Kind::Horizontal);
        let mut label = doc.create(Kind::Label);
        if let Widget::Label { text, .. } = &mut label.widget {
            *text = "{caption}:".into();
        }
        let mut edit = doc.create(Kind::TextEdit);
        if let Widget::TextEdit { binding, hint, .. } = &mut edit.widget {
            *binding = "value".into();
            *hint = "Type {caption}".into();
        }
        body.children.push(label);
        body.children.push(edit);
        let id = doc.add_component("Field", body).unwrap();
        doc.set_params(
            id,
            vec![
                Param {
                    name: "caption".into(),
                    kind: ParamKind::Text,
                    default: "Value".into(),
                },
                Param {
                    name: "value".into(),
                    kind: ParamKind::Slot,
                    default: String::new(),
                },
            ],
        )
        .unwrap();
        let mut used = doc.create_use(id).unwrap();
        used.widget = Widget::Use {
            component: id,
            args: vec![
                Arg {
                    param: "caption".into(),
                    value: "Name".into(),
                },
                Arg {
                    param: "value".into(),
                    value: "user.name".into(),
                },
            ],
        };
        let use_id = used.id;
        doc.insert(doc.root.id, 0, used).unwrap();
        (doc, id, use_id)
    }

    #[test]
    fn a_use_stands_for_its_component_with_the_inputs_filled_in() {
        let (doc, id, use_id) = with_field();
        let expanded = doc.expand_use(doc.get(use_id).unwrap()).unwrap();
        assert!(
            matches!(&expanded.children[0].widget, Widget::Label { text, .. } if text == "Name:")
        );
        match &expanded.children[1].widget {
            Widget::TextEdit { binding, hint, .. } => {
                assert_eq!(
                    (binding.as_str(), hint.as_str()),
                    ("user.name", "Type Name")
                );
            }
            other => panic!("{other:?}"),
        }
        // The component itself is not changed, and a use that gives nothing has the default text
        // and keeps its own value.
        let bare = doc.component(id).unwrap().expand(&[], &|_, _| None);
        assert!(matches!(&bare.children[0].widget, Widget::Label { text, .. } if text == "Value:"));
        assert!(
            matches!(&bare.children[1].widget, Widget::TextEdit { binding, .. } if binding.is_empty())
        );
        assert!(
            matches!(&doc.component(id).unwrap().root.children[0].widget,
            Widget::Label { text, .. } if text == "{caption}:")
        );
    }

    #[test]
    fn a_slot_names_a_whole_field_path_and_a_condition_follows_it() {
        let mut doc = Document::new();
        let mut body = doc.create(Kind::Vertical);
        let mut edit = doc.create(Kind::TextEdit);
        if let Widget::TextEdit { binding, .. } = &mut edit.widget {
            *binding = "account.name".into();
        }
        edit.visible = Gate::When(crate::gate::Condition {
            binding: "account.name".into(),
            test: crate::gate::Test::NotEmpty,
            value: String::new(),
        });
        body.children.push(edit);
        let id = doc.add_component("Account", body).unwrap();
        doc.set_params(
            id,
            vec![Param {
                name: "account".into(),
                kind: ParamKind::Slot,
                default: String::new(),
            }],
        )
        .unwrap();
        let args = [Arg {
            param: "account".into(),
            value: "users.first".into(),
        }];
        let out = doc
            .component(id)
            .unwrap()
            .expand(&args, &|_, _| Some(ParamKind::Slot));
        let child = &out.children[0];
        assert_eq!(child.widget.binding(), Some("users.first.name"));
        assert!(matches!(&child.visible, Gate::When(c) if c.binding == "users.first.name"));
    }

    #[test]
    fn components_are_saved_and_read_back_and_nodes_in_them_are_found_like_any_other() {
        let (doc, id, use_id) = with_field();
        let text = doc.to_ron().unwrap();
        let back = Document::from_ron(&text).unwrap();
        assert_eq!(back, doc);
        let inner = back.component(id).unwrap().root.children[0].id;
        assert!(back.get(inner).is_some());
        assert_eq!(
            back.parent_of(inner).map(|p| p.0),
            Some(back.component(id).unwrap().root.id)
        );
        assert_eq!(back.uses_of(id), vec![use_id]);
        // New ids do not clash with those inside components.
        let mut back = back;
        let fresh = back.create(Kind::Label);
        assert!(back.get(fresh.id).is_none());
        let mut seen = HashSet::new();
        back.walk_all(|n| assert!(seen.insert(n.id)));
        assert!(!seen.contains(&fresh.id));
    }

    #[test]
    fn what_is_in_a_component_can_be_edited_with_the_usual_operations() {
        let (mut doc, id, _) = with_field();
        let root = doc.component(id).unwrap().root.id;
        let button = doc.create(Kind::Button);
        let button_id = button.id;
        doc.insert(root, 1, button).unwrap();
        assert_eq!(doc.component(id).unwrap().root.children.len(), 3);
        assert!(doc.duplicate(button_id).is_some());
        doc.shift(button_id, -1);
        assert!(doc.remove(button_id).is_some());
        // Nothing that is drawn once, or is rows, goes in.
        for kind in [Kind::Window, Kind::Modal, Kind::Panel, Kind::Repeat] {
            let node = doc.create(kind);
            assert!(doc.insert(root, 0, node).is_err(), "{kind:?}");
        }
        // A component is not used inside itself, or inside one that uses it.
        let own = doc.create_use(id).unwrap();
        assert!(doc.insert(root, 0, own).is_err());
        let outer_root = doc.create(Kind::Vertical);
        let outer = doc.add_component("Outer", outer_root).unwrap();
        let outer_root = doc.component(outer).unwrap().root.id;
        let field_use = doc.create_use(id).unwrap();
        doc.insert(outer_root, 0, field_use).unwrap();
        let outer_use = doc.create_use(outer).unwrap();
        assert!(doc.insert(root, 0, outer_use).is_err());
    }

    #[test]
    fn a_component_in_use_is_not_removed_and_a_removed_input_is_forgotten() {
        let (mut doc, id, use_id) = with_field();
        assert!(doc.remove_component(id).is_err());
        doc.set_params(
            id,
            vec![Param {
                name: "caption".into(),
                kind: ParamKind::Text,
                default: String::new(),
            }],
        )
        .unwrap();
        assert!(matches!(&doc.get(use_id).unwrap().widget,
            Widget::Use { args, .. } if args.len() == 1 && args[0].param == "caption"));
        doc.remove(use_id).unwrap();
        assert!(doc.remove_component(id).is_ok());
        assert!(doc.components().is_empty());
    }

    #[test]
    fn components_with_bad_names_or_inputs_are_refused() {
        let mut doc = Document::new();
        let body = || {
            let mut d = Document::new();
            d.create(Kind::Vertical)
        };
        assert!(doc.add_component("  ", body()).is_err());
        let first = doc.create(Kind::Vertical);
        let id = doc.add_component("Card", first).unwrap();
        let same = doc.create(Kind::Vertical);
        assert!(doc.add_component("card", same).is_err());
        let leaf = doc.create(Kind::Label);
        assert!(doc.add_component("Leaf", leaf).is_err());
        for bad in ["", "a.b", "fn", "1x", "a b"] {
            let params = vec![Param {
                name: bad.into(),
                kind: ParamKind::Text,
                default: String::new(),
            }];
            assert!(doc.set_params(id, params).is_err(), "{bad}");
        }
        let twice = vec![
            Param {
                name: "a".into(),
                kind: ParamKind::Text,
                default: String::new(),
            },
            Param {
                name: "a".into(),
                kind: ParamKind::Slot,
                default: String::new(),
            },
        ];
        assert!(doc.set_params(id, twice).is_err());
    }

    #[test]
    fn a_file_with_broken_components_is_refused() {
        let (doc, id, use_id) = with_field();
        let refuse = |edit: &dyn Fn(&mut Document), why: &str| {
            let mut bad = doc.clone();
            edit(&mut bad);
            let text = bad.to_ron().unwrap();
            let err = Document::from_ron(&text).expect_err(why).to_string();
            assert!(err.contains(why), "{why}: {err}");
        };
        refuse(
            &|d| {
                d.get_mut(use_id).unwrap().widget = Widget::Use {
                    component: ComponentId(99),
                    args: vec![],
                }
            },
            "not there",
        );
        refuse(
            &|d| {
                d.get_mut(use_id).unwrap().widget = Widget::Use {
                    component: id,
                    args: vec![Arg {
                        param: "nope".into(),
                        value: "x".into(),
                    }],
                }
            },
            "does not have",
        );
        refuse(
            &|d| {
                d.get_mut(use_id).unwrap().widget = Widget::Use {
                    component: id,
                    args: vec![Arg {
                        param: "value".into(),
                        value: "not a name!".into(),
                    }],
                }
            },
            "not a name",
        );
        refuse(
            &|d| d.components[0].name = String::new(),
            "empty or used twice",
        );
        refuse(
            &|d| d.components[0].root.children[0].id = d.root.id,
            "used twice",
        );
        refuse(
            &|d| {
                let panel = d.create(Kind::Panel);
                d.components[0].root.children.push(panel);
            },
            "inside component",
        );
        // A component that uses itself.
        refuse(
            &|d| {
                let own = d.create_use(id).unwrap();
                d.components[0].root.children.push(own);
            },
            "uses itself",
        );
    }

    #[test]
    fn components_that_use_one_another_without_end_are_refused_before_they_are_drawn() {
        // Each of 12 components uses the one before it three times: 3^12 widgets once all is put
        // in, from a file of a few hundred.
        let mut doc = Document::new();
        let first = doc.create(Kind::Vertical);
        let mut previous = doc.add_component("C0", first).unwrap();
        for n in 1..12 {
            let mut body = doc.create(Kind::Vertical);
            for _ in 0..3 {
                body.children.push(doc.create_use(previous).unwrap());
            }
            previous = doc.add_component(&format!("C{n}"), body).unwrap();
        }
        let top = doc.create_use(previous).unwrap();
        doc.insert(doc.root.id, 0, top).unwrap();
        let err = Document::from_ron(&doc.to_ron().unwrap())
            .unwrap_err()
            .to_string();
        assert!(err.contains("more than"), "{err}");
    }

    #[test]
    fn a_document_without_components_is_written_as_it_always_was() {
        let (doc, ..) = sample();
        assert!(!doc.to_ron().unwrap().contains("components"));
    }

    /// The bindings of the widgets in the design as it is drawn, in order.
    fn drawn_bindings(doc: &Document) -> Vec<String> {
        let mut found = Vec::new();
        doc.expanded_root().walk(&mut |n| {
            if let Some(b) = n.widget.binding() {
                found.push(b.to_owned());
            }
        });
        found
    }

    /// A root holding a label, a text box bound to `user.name` and a check box bound to `agree`
    /// that is shown while `agree` is not ticked, then a button. Gives the document and the ids of
    /// the first three.
    fn form() -> (Document, [NodeId; 3]) {
        let mut doc = Document::new();
        let label = doc.create(Kind::Label);
        let mut edit = doc.create(Kind::TextEdit);
        if let Widget::TextEdit { binding, .. } = &mut edit.widget {
            *binding = "user.name".into();
        }
        let mut check = doc.create(Kind::Checkbox);
        if let Widget::Checkbox { binding, .. } = &mut check.widget {
            *binding = "agree".into();
        }
        check.visible = Gate::When(crate::gate::Condition {
            binding: "extra".into(),
            test: crate::gate::Test::NotEmpty,
            value: String::new(),
        });
        let ids = [label.id, edit.id, check.id];
        let button = doc.create(Kind::Button);
        for (i, n) in [label, edit, check, button].into_iter().enumerate() {
            doc.insert(doc.root.id, i, n).unwrap();
        }
        (doc, ids)
    }

    #[test]
    fn making_a_component_of_some_widgets_leaves_the_design_as_it_was() {
        let (mut doc, ids) = form();
        let before = drawn_bindings(&doc);
        let (id, use_id) = doc.make_component(&ids, "Agreement").unwrap();
        // The use is where the first was, and the button is still after it.
        assert_eq!(doc.root.children.len(), 2);
        assert_eq!(doc.root.children[0].id, use_id);
        assert!(matches!(doc.root.children[1].widget, Widget::Button { .. }));
        let c = doc.component(id).unwrap();
        assert_eq!(c.root.children.len(), 3);
        let slots: Vec<&str> = c.params.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(slots, ["user", "agree", "extra"]);
        // It draws, and works, as before: each slot points at the name it came from.
        assert_eq!(drawn_bindings(&doc), before);
        let drawn = doc.expanded_root();
        let check = drawn.children[0].children[0].children[2].clone();
        assert!(matches!(&check.visible, Gate::When(c) if c.binding == "extra"));
        assert!(Document::from_ron(&doc.to_ron().unwrap()).is_ok());
    }

    #[test]
    fn a_layout_alone_becomes_the_component_itself() {
        let mut doc = Document::new();
        let mut row = doc.create(Kind::Horizontal);
        let label = doc.create(Kind::Label);
        row.children.push(label);
        let row_id = row.id;
        doc.insert(doc.root.id, 0, row).unwrap();
        let (id, _) = doc.make_component(&[row_id], "Row").unwrap();
        assert_eq!(doc.component(id).unwrap().root.id, row_id);
        assert!(doc.component(id).unwrap().params.is_empty());
        assert_eq!(doc.root.children.len(), 1);
    }

    #[test]
    fn a_component_that_cannot_be_made_leaves_everything_where_it_was() {
        let (mut doc, ids) = form();
        let before = doc.clone();
        // Not in one layout.
        let mut group = doc.create(Kind::Group);
        let inner = doc.create(Kind::Label);
        let inner_id = inner.id;
        group.children.push(inner);
        let group_id = group.id;
        doc.insert(doc.root.id, 4, group).unwrap();
        let with_group = doc.clone();
        assert!(doc.make_component(&[ids[0], inner_id], "X").is_err());
        assert_eq!(doc.root, with_group.root);
        // A window can't be in one.
        let mut window = doc.create(Kind::Window);
        let w = doc.create(Kind::Label);
        window.children.push(w);
        let window_id = window.id;
        doc.insert(doc.root.id, 5, window).unwrap();
        let with_window = doc.clone();
        assert!(doc.make_component(&[ids[0], window_id], "X").is_err());
        assert_eq!(doc.root, with_window.root);
        // Nothing, the top layout, a name that is empty.
        assert!(doc.make_component(&[], "X").is_err());
        assert!(doc.make_component(&[doc.root.id], "X").is_err());
        assert!(doc.make_component(&[ids[0]], " ").is_err());
        assert_eq!(doc.root, with_window.root);
        assert!(doc.components().is_empty());
        let _ = (before, group_id);
    }

    #[test]
    fn what_is_in_a_component_can_be_made_a_component_too() {
        let (mut doc, ids) = form();
        let (outer, _) = doc.make_component(&ids, "Outer").unwrap();
        let inner_label = doc.component(outer).unwrap().root.children[0].id;
        let edit = doc.component(outer).unwrap().root.children[1].id;
        let (inner, use_id) = doc.make_component(&[inner_label, edit], "Inner").unwrap();
        assert_ne!(inner, outer);
        assert_eq!(doc.uses_of(inner), vec![use_id]);
        assert!(Document::from_ron(&doc.to_ron().unwrap()).is_ok());
    }

    #[test]
    fn a_component_is_expanded_for_editing_and_renamed() {
        let (mut doc, id, _) = with_field();
        let editing = doc.expanded_component(id).unwrap();
        assert_eq!(editing.id, doc.component(id).unwrap().root.id);
        assert!(doc.rename_component(id, " ").is_err());
        doc.rename_component(id, "Labelled").unwrap();
        assert_eq!(doc.component(id).unwrap().name, "Labelled");
        let other = doc.create(Kind::Vertical);
        let b = doc.add_component("Other", other).unwrap();
        assert!(doc.rename_component(b, "labelled").is_err());
        assert!(doc.rename_component(b, "Other").is_ok());
    }

    #[test]
    fn a_use_copied_to_another_document_is_refused_unless_it_has_the_component() {
        let (doc, _, use_id) = with_field();
        let text = doc.copy_nodes(&[use_id]).unwrap();
        let mut elsewhere = Document::new();
        let root = elsewhere.root.id;
        let err = elsewhere.paste(&text, root, 0).unwrap_err().to_string();
        assert!(err.contains("component"), "{err}");
        assert!(elsewhere.root.children.is_empty());
        let mut same = doc;
        let root = same.root.id;
        assert_eq!(same.paste(&text, root, 0).unwrap().len(), 1);
    }

    #[test]
    fn a_component_cannot_be_made_of_nothing_and_a_use_is_named_for_it() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let empty = doc.create(Kind::Vertical);
        let empty_id = empty.id;
        doc.insert(root, 0, empty).unwrap();
        let err = doc.make_component(&[empty_id], "Nothing").unwrap_err();
        assert!(err.to_string().contains("nothing"), "{err}");
        assert!(doc.components().is_empty());
        assert!(doc.get(empty_id).is_some(), "nothing was changed");

        let label = doc.create(Kind::Label);
        let label_id = label.id;
        doc.insert(root, 1, label).unwrap();
        let (c, use_id) = doc.make_component(&[label_id], "Title").unwrap();
        assert_eq!(doc.get(use_id).unwrap().name, "Title");
        let second = doc.create_use(c).unwrap();
        assert_eq!(second.name, "Title 2");
    }

    #[test]
    fn a_menu_goes_only_in_a_menu_bar_or_a_menu_and_a_bar_holds_no_layouts() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let make = |doc: &mut Document, kind| {
            let n = doc.create(kind);
            (n.id, n)
        };
        let (bar, n) = make(&mut doc, Kind::MenuBar);
        doc.insert(root, 0, n).unwrap();
        let (menu, n) = make(&mut doc, Kind::Menu);
        doc.insert(bar, 0, n).unwrap();
        let (sub, n) = make(&mut doc, Kind::Menu);
        doc.insert(menu, 0, n).unwrap();
        let (item, n) = make(&mut doc, Kind::Button);
        doc.insert(sub, 0, n).unwrap();
        // A button, and a layout with a button in it, go in a menu; a layout does not go in a bar.
        let (column, n) = make(&mut doc, Kind::Vertical);
        doc.insert(menu, 1, n).unwrap();
        let (_, n) = make(&mut doc, Kind::Label);
        doc.insert(bar, 1, n).unwrap();
        let (_, n) = make(&mut doc, Kind::Horizontal);
        assert!(doc.insert(bar, 2, n).is_err(), "a layout in a bar");

        // A menu is not for the top layout, or a layout inside a menu.
        let (_, n) = make(&mut doc, Kind::Menu);
        let err = doc.insert(root, 1, n).unwrap_err().to_string();
        assert!(err.contains("menu bar"), "{err}");
        let (_, n) = make(&mut doc, Kind::Menu);
        assert!(doc.insert(column, 0, n).is_err());
        // A bar is not for a bar or a menu.
        let (_, n) = make(&mut doc, Kind::MenuBar);
        assert!(doc.insert(bar, 0, n).is_err());
        let (_, n) = make(&mut doc, Kind::MenuBar);
        assert!(doc.insert(menu, 0, n).is_err());
        // The same goes for what is inside what is put in: a layout holding a menu.
        let (holder, mut n) = make(&mut doc, Kind::Vertical);
        let (_, inner) = make(&mut doc, Kind::Menu);
        n.children.push(inner);
        assert!(doc.insert(root, 1, n).is_err(), "{holder:?}");
        // Moving follows the rules too.
        assert!(doc.can_move(sub, bar), "a submenu can become a menu");
        assert!(!doc.can_move(sub, root));
        assert!(!doc.can_move(menu, column));
        assert!(doc.can_move(item, menu));
    }

    #[test]
    fn the_palette_can_ask_whether_a_kind_fits_before_it_is_made() {
        let mut doc = Document::new();
        let root = doc.root.id;
        let bar = doc.create(Kind::MenuBar);
        let bar_id = bar.id;
        doc.insert(root, 0, bar).unwrap();
        assert!(!doc.kind_fits_in(Kind::Menu, root));
        assert!(doc.kind_fits_in(Kind::Menu, bar_id));
        assert!(doc.kind_fits_in(Kind::MenuBar, root));
        assert!(!doc.kind_fits_in(Kind::MenuBar, bar_id));
        assert!(doc.kind_fits_in(Kind::Button, bar_id));
        assert!(!doc.kind_fits_in(Kind::Grid, bar_id));
    }

    /// A design of a Label saying "Volume" and a Slider labelled by it, and their ids.
    fn labelled_slider() -> (Document, NodeId, NodeId) {
        let mut doc = Document::new();
        let mut label = doc.create(Kind::Label);
        label.widget = Widget::Label {
            text: "Volume".into(),
            role: crate::widget::TextRole::Body,
            look: crate::widget::TextLook::default(),
        };
        let mut slider = doc.create(Kind::Slider);
        slider.labelled_by = Some(label.id);
        let (l, s) = (label.id, slider.id);
        doc.insert(doc.root.id, 0, label).unwrap();
        doc.insert(doc.root.id, 1, slider).unwrap();
        (doc, l, s)
    }

    fn name_of(root: &Node, id: NodeId) -> String {
        let mut found = String::new();
        root.walk(&mut |n| {
            if n.id == id {
                found.clone_from(&n.accessible_name);
            }
        });
        found
    }

    #[test]
    fn a_widget_labelled_by_a_label_is_named_with_its_words_unless_a_name_is_typed() {
        let (mut doc, label, slider) = labelled_slider();
        assert!(doc.has_label_links());
        assert_eq!(name_of(&doc.expanded_root(), slider), "Volume");
        // The label's words change, and so does the name.
        if let Some(Widget::Label { text, .. }) = doc.get_mut(label).map(|n| &mut n.widget) {
            *text = "Loudness".into();
        }
        assert_eq!(name_of(&doc.expanded_root(), slider), "Loudness");
        // A typed name wins; nothing is written back into the design itself.
        doc.get_mut(slider).unwrap().accessible_name = "Mine".into();
        assert_eq!(name_of(&doc.expanded_root(), slider), "Mine");
        doc.get_mut(slider).unwrap().accessible_name.clear();
        assert_eq!(doc.get(slider).unwrap().accessible_name, "");
        // A link to something that is not a label with words gives nothing, and is not an error.
        doc.get_mut(slider).unwrap().labelled_by = Some(slider);
        assert_eq!(name_of(&doc.expanded_root(), slider), "");
        doc.get_mut(slider).unwrap().labelled_by = Some(NodeId(999));
        assert_eq!(name_of(&doc.expanded_root(), slider), "");
        // It is saved and read back.
        let (doc, _, slider) = labelled_slider();
        let back = Document::from_ron(&doc.to_ron().unwrap()).unwrap();
        assert_eq!(back, doc);
        assert!(back.get(slider).unwrap().labelled_by.is_some());
    }

    #[test]
    fn a_copy_of_a_labelled_widget_and_its_label_is_labelled_by_the_copy() {
        let (mut doc, label, slider) = labelled_slider();
        // Both in a group, which is copied whole.
        let group = doc.create(Kind::Group);
        let group_id = group.id;
        doc.insert(doc.root.id, 2, group).unwrap();
        doc.move_node(label, group_id, 0).unwrap();
        doc.move_node(slider, group_id, 1).unwrap();
        let copy = doc.duplicate(group_id).unwrap();
        let copied = doc.get(copy).unwrap();
        let (new_label, new_slider) = (copied.children[0].id, &copied.children[1]);
        assert_ne!(new_label, label);
        assert_eq!(new_slider.labelled_by, Some(new_label));
        // The original still points at its own.
        assert_eq!(doc.get(slider).unwrap().labelled_by, Some(label));
    }

    #[test]
    fn each_use_of_a_component_has_its_widgets_named_by_its_own_label() {
        let (mut doc, label, slider) = labelled_slider();
        let (_, first_use) = doc.make_component(&[label, slider], "Volume row").unwrap();
        let second_use = doc.duplicate(first_use).unwrap();
        let drawn = doc.expanded_root();
        let mut names = Vec::new();
        drawn.walk(&mut |n| {
            if matches!(n.widget, Widget::Slider { .. }) {
                names.push((n.id, n.accessible_name.clone(), n.labelled_by));
            }
        });
        assert_eq!(names.len(), 2);
        for (id, name, link) in &names {
            assert_eq!(name, "Volume");
            // The link leads to a label in the same use, not to the other's.
            let target = link.unwrap();
            assert_ne!(target, *id);
            assert!(target.is_inside_use());
        }
        assert_ne!(names[0].2, names[1].2);
        let _ = second_use;
    }
}
