//! The document: a tree of nodes, the operations that edit it and the file format.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::gate::Gate;
use crate::layout::{Layout, Size};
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
    /// The top of the tree; always a container.
    pub root: Node,
    #[serde(skip)]
    next_id: u64,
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
                children: Vec::new(),
            },
            next_id: 1,
        }
    }

    /// The repeated rows (a Repeat) that `id` is inside, the nearest one. A Repeat is not inside
    /// itself.
    #[must_use]
    pub fn repeat_of(&self, id: NodeId) -> Option<&Node> {
        let path = self.root.path_to(id)?;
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

    /// Why `node` can't go inside `parent`, if it can't: repeated rows hold neither more rows nor
    /// anything that floats over the rest (it would be there once for every row).
    fn placement_problem(&self, node: &Node, parent: NodeId) -> Option<&'static str> {
        if self.depth_of(parent) + node.levels() > MAX_DEPTH {
            return Some("layouts can't be nested that deep");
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
            children: Vec::new(),
        }
    }

    /// A name for a new widget of `kind` that no node has yet: "Button 1", "Button 2" and so on.
    #[must_use]
    pub fn unique_name(&self, kind: Kind) -> String {
        let mut taken = HashSet::new();
        self.walk(|n| {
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
        self.root.find(id)
    }

    /// The node with this id, for editing its name or widget. Don't change `children` directly:
    /// use [`Document::insert`] and the other operations, which keep the tree valid.
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.root.find_mut(id)
    }

    /// The parent of a node and the node's position among its siblings. The root has none.
    #[must_use]
    pub fn parent_of(&self, id: NodeId) -> Option<(NodeId, usize)> {
        let mut found = None;
        self.root.walk(&mut |n| {
            if let Some(i) = n.children.iter().position(|c| c.id == id) {
                found = Some((n.id, i));
            }
        });
        found
    }

    /// Calls `f` on every node, parents before children.
    pub fn walk<'a>(&'a self, mut f: impl FnMut(&'a Node)) {
        self.root.walk(&mut f);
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
        self.walk(|n| {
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
        self.walk(|n| {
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
        node.id = self.fresh_id();
        for c in &mut node.children {
            self.renumber(c);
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
        let root_id = doc.root.id;
        doc.walk(|n| {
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
        Ok(doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            doc.insert(root, usize::MAX, node).unwrap();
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
}
