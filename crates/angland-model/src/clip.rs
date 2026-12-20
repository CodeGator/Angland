//! Copying widgets out of a document as text, and pasting them into the same one or another.
//!
//! What is copied is the widgets (with everything inside them) and the pictures they use. The
//! theme and fonts are not: what is pasted takes the look of where it lands.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::document::{Document, EmbeddedImage, Error, Node, NodeId};
use crate::widget::Widget;

/// The first line of copied text, so that anything else on the clipboard is left alone.
const MARK: &str = "// angland-clip 1";

#[derive(Serialize, Deserialize)]
struct Clip {
    nodes: Vec<Node>,
    #[serde(default)]
    images: Vec<EmbeddedImage>,
}

/// Whether `text` is something [`Document::copy_nodes`] made.
#[must_use]
pub fn is_clip(text: &str) -> bool {
    text.trim_start().starts_with(MARK)
}

fn image_names(node: &Node, out: &mut HashSet<String>) {
    if let Widget::Image { image } = &node.widget {
        out.insert(image.clone());
    }
    for c in &node.children {
        image_names(c, out);
    }
}

fn set_images(node: &mut Node, rename: &dyn Fn(&str) -> String) {
    if let Widget::Image { image } = &mut node.widget {
        *image = rename(image);
    }
    for c in &mut node.children {
        set_images(c, rename);
    }
}

impl Document {
    /// The widgets `ids` as text to put on the clipboard, with what is inside them and the
    /// pictures they use, in document order. A widget inside another of them is not copied twice,
    /// and the top layout is not copied. `None` if nothing is left.
    #[must_use]
    pub fn copy_nodes(&self, ids: &[NodeId]) -> Option<String> {
        let mut nodes: Vec<Node> = Vec::new();
        let mut names = HashSet::new();
        self.walk(|n| {
            let inside_another = ids
                .iter()
                .any(|other| *other != n.id && self.contains(*other, n.id));
            if ids.contains(&n.id) && n.id != self.root.id && !inside_another {
                image_names(n, &mut names);
                nodes.push(n.clone());
            }
        });
        if nodes.is_empty() {
            return None;
        }
        let images = self
            .images
            .iter()
            .filter(|i| names.contains(&i.name))
            .cloned()
            .collect();
        let clip = Clip { nodes, images };
        let config = ron::ser::PrettyConfig::new()
            .indentor("  ".to_owned())
            .struct_names(true);
        let body = ron::ser::to_string_pretty(&clip, config).ok()?;
        Some(format!("{MARK}\n{body}"))
    }

    /// Puts what [`copy_nodes`](Self::copy_nodes) made inside `parent` at `index`, with new ids,
    /// and returns the ids of the widgets that went in. The pictures come too, under the same name
    /// if this document has that picture and under a free one if it has another of that name.
    /// Either everything goes in or nothing does.
    ///
    /// # Errors
    /// If the text is not a copy, or a widget may not go there (a panel not in the top layout, rows
    /// in rows, and so on).
    pub fn paste(
        &mut self,
        text: &str,
        parent: NodeId,
        index: usize,
    ) -> Result<Vec<NodeId>, Error> {
        if !is_clip(text) {
            return Err(Error::Clip(
                "that is not something copied from Angland".into(),
            ));
        }
        let clip: Clip = ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
            .from_str(text.trim_start().trim_start_matches(MARK))
            .map_err(|e| Error::Clip(format!("that copy can't be read: {e}")))?;
        let mut trial = self.clone();
        // Pictures first, so the widgets can be pointed at the names they ended up with.
        let mut renamed: Vec<(String, String)> = Vec::new();
        for image in &clip.images {
            let name = if trial
                .images
                .iter()
                .any(|i| i.name == image.name && i.data == image.data)
            {
                image.name.clone()
            } else {
                trial.add_image(&image.name, image.data.clone())
            };
            renamed.push((image.name.clone(), name));
        }
        let rename = |old: &str| {
            renamed
                .iter()
                .find(|(from, _)| from == old)
                .map_or_else(|| old.to_owned(), |(_, to)| to.clone())
        };
        let mut ids = Vec::new();
        for (k, mut node) in clip.nodes.into_iter().enumerate() {
            let mut bad = None;
            node.walk(&mut |n| {
                if !n.widget.is_container() && !n.children.is_empty() {
                    bad = Some(n.name.clone());
                }
            });
            if let Some(name) = bad {
                return Err(Error::Clip(format!(
                    "that copy is damaged: \"{name}\" is not a layout but has widgets inside"
                )));
            }
            let mut missing = false;
            node.walk(&mut |n| {
                if let Widget::Use { component, .. } = n.widget {
                    missing |= self.component(component).is_none();
                }
            });
            if missing {
                return Err(Error::Clip(
                    "that copy uses a component this document does not have".into(),
                ));
            }
            node.clamp_layouts();
            set_images(&mut node, &rename);
            trial.renumber(&mut node);
            ids.push(node.id);
            trial.insert(parent, index.saturating_add(k), node)?;
        }
        *self = trial;
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::Kind;

    /// A tiny PNG's signature is all `add_image` needs to be given.
    fn png(extra: u8) -> std::sync::Arc<[u8]> {
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        bytes.push(extra);
        bytes.into()
    }

    /// A document with a group holding a label and a picture, and a button after it.
    fn source() -> (Document, NodeId, NodeId) {
        let mut doc = Document::new();
        let root = doc.root.id;
        let group = doc.create(Kind::Vertical);
        let group_id = group.id;
        doc.insert(root, 0, group).unwrap();
        let label = doc.create(Kind::Label);
        doc.insert(group_id, 0, label).unwrap();
        let name = doc.add_image("Logo", png(1));
        let mut picture = doc.create(Kind::Image);
        picture.widget = Widget::Image { image: name };
        doc.insert(group_id, 1, picture).unwrap();
        let button = doc.create(Kind::Button);
        let button_id = button.id;
        doc.insert(root, 1, button).unwrap();
        (doc, group_id, button_id)
    }

    #[test]
    fn what_is_copied_can_be_pasted_into_the_same_document_with_new_ids() {
        let (mut doc, group, button) = source();
        let text = doc.copy_nodes(&[button, group]).unwrap();
        assert!(is_clip(&text) && !is_clip("Angland"));
        let root = doc.root.id;
        let before = doc.root.children.len();
        let ids = doc.paste(&text, root, usize::MAX).unwrap();
        assert_eq!(ids.len(), 2);
        assert_eq!(doc.root.children.len(), before + 2);
        // In document order, whichever order they were asked for, each with new ids all through.
        assert_eq!(doc.get(ids[0]).unwrap().widget.kind(), Kind::Vertical);
        assert_eq!(doc.get(ids[1]).unwrap().widget.kind(), Kind::Button);
        let mut seen = HashSet::new();
        doc.walk(|n| assert!(seen.insert(n.id), "{:?} twice", n.id));
        // The same picture is not kept twice.
        assert_eq!(doc.images.len(), 1);
    }

    #[test]
    fn it_goes_into_another_document_with_its_pictures_and_a_clash_gets_a_new_name() {
        let (doc, group, _) = source();
        let text = doc.copy_nodes(&[group]).unwrap();
        let mut other = Document::new();
        let root = other.root.id;
        other.paste(&text, root, 0).unwrap();
        assert_eq!(other.images.len(), 1);
        let used = |d: &Document| -> Vec<String> {
            let mut v = Vec::new();
            d.walk(|n| {
                if let Widget::Image { image } = &n.widget {
                    v.push(image.clone());
                }
            });
            v
        };
        assert_eq!(used(&other), [other.images[0].name.clone()]);
        // A different picture with the same name there: the pasted one is kept under another name.
        let mut third = Document::new();
        third.add_image("Logo", png(99));
        let root = third.root.id;
        third.paste(&text, root, 0).unwrap();
        assert_eq!(third.images.len(), 2);
        assert_eq!(used(&third), [third.images[1].name.clone()]);
        assert_ne!(third.images[0].name, third.images[1].name);
        assert_eq!(third.images[1].data, png(1));
    }

    #[test]
    fn a_paste_that_cannot_go_there_changes_nothing() {
        let (mut doc, group, _) = source();
        let panel = doc.create(Kind::Panel);
        let panel_id = panel.id;
        let root = doc.root.id;
        doc.insert(root, 0, panel).unwrap();
        let text = doc.copy_nodes(&[panel_id]).unwrap();
        let before = doc.clone();
        // A panel can't go inside the group; the label that went with it must not stay behind.
        let both = doc
            .copy_nodes(&[panel_id, doc.get(group).unwrap().children[0].id])
            .unwrap();
        assert!(doc.paste(&text, group, 0).is_err());
        assert!(doc.paste(&both, group, 0).is_err());
        assert_eq!(doc, before);
        assert!(doc.paste("hello", root, 0).is_err());
        assert!(doc.paste(&format!("{MARK}\nnot a copy"), root, 0).is_err());
        assert_eq!(doc, before);
    }

    #[test]
    fn nothing_to_copy_is_none_and_the_top_layout_is_not_copied() {
        let (doc, ..) = source();
        assert!(doc.copy_nodes(&[]).is_none());
        assert!(doc.copy_nodes(&[doc.root.id]).is_none());
    }
}
