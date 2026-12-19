//! The parts of the designer's state that go together, kept out of [`App`](crate::app::App) so
//! that it holds the document and the views and not every flag besides.

use std::ops::{Deref, DerefMut};

use angland_model::{Document, History};

use crate::app::{DropHint, Leave};

/// A value that counts how many times it has been borrowed mutably.
///
/// Reading it through `&` costs nothing; anything that can change it has to go through
/// [`DerefMut`], so the count moves whenever a change was *possible*. If it has not moved, the
/// value is certainly as it was, and a slow comparison with a copy can be skipped. If it has, the
/// value may still be the same (something took `&mut` and changed nothing), so the comparison is
/// still how a change is told.
///
/// Not `Clone` on purpose: `tracked.clone()` then clones what is inside.
pub(crate) struct Tracked<T> {
    value: T,
    revision: u64,
}

impl<T> Tracked<T> {
    pub(crate) fn new(value: T) -> Self {
        Self { value, revision: 0 }
    }

    /// How many times the value has been borrowed mutably (or replaced).
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
}

impl<T> Deref for Tracked<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for Tracked<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.revision += 1;
        &mut self.value
    }
}

impl<T: PartialEq> PartialEq for Tracked<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for Tracked<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.value.fmt(f)
    }
}

/// The editing history: what is needed to undo and redo.
pub(crate) struct Edits {
    /// The document as it was at the end of the last frame, to notice changes.
    pub(crate) baseline: Document,
    pub(crate) history: History<Document>,
    /// The state before the edit now under way. It joins the history once the pointer is up and
    /// no text box has focus, so dragging a slider or typing a name is one step to undo.
    pub(crate) edit_base: Option<Document>,
    /// The document's revision when it was last compared with `baseline`: while it is the same,
    /// nothing can have changed the document, so the comparison is not made.
    pub(crate) checked: u64,
}

impl Edits {
    /// A history that starts from `doc`.
    pub(crate) fn new(doc: &Document) -> Self {
        Self {
            baseline: doc.clone(),
            history: History::new(),
            edit_base: None,
            checked: 0,
        }
    }
}

/// Where the document is kept, and whether that is up to date.
#[derive(Default)]
pub(crate) struct FileState {
    /// The name shown in the title: the file's, or none for a new document.
    pub(crate) name: Option<String>,
    /// Where it is saved, natively. A browser has no paths.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) path: Option<std::path::PathBuf>,
    /// Changed since it was opened or saved.
    pub(crate) dirty: bool,
    /// The document as it was when the save now under way was asked for. A save dialog can stay
    /// open while the user keeps editing, so a finished save only makes the document clean if it
    /// still equals this.
    pub(crate) saving: Option<Document>,
    /// What the user is being asked about, while the unsaved-changes question is up.
    pub(crate) ask: Option<Leave>,
    /// What to do once the save the user asked for has finished.
    pub(crate) after_save: Option<Leave>,
    /// The user has said the window may close, whatever is unsaved.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) may_close: bool,
}

/// What a drag in progress knows about where it would land.
#[derive(Default)]
pub(crate) struct DragState {
    /// Where a drop would go, as found this frame. The widget list is drawn before the canvas, so
    /// the canvas sees the list's answer at once and the list sees the canvas's a frame late.
    pub(crate) hint: Option<DropHint>,
    /// What `hint` was on the frame before.
    pub(crate) prev_hint: Option<DropHint>,
    /// Where the palette drew each of its buttons, so tests can aim at them.
    pub(crate) palette_rects: Vec<(angland_model::Kind, egui::Rect)>,
}

/// The window's title, made again only when what it shows (the name and whether there are unsaved
/// changes) is not what it was made from, instead of formatted every frame.
#[derive(Default)]
pub(crate) struct Title {
    /// What `text` was made from.
    made_from: Option<(Option<String>, bool)>,
    text: String,
    /// Whether the window has been given `text` as its title.
    sent: bool,
}

impl Title {
    /// The title for a document called `name` (none: untitled), changed or not.
    pub(crate) fn text(&mut self, name: Option<&str>, dirty: bool) -> &str {
        let current = self
            .made_from
            .as_ref()
            .is_some_and(|(n, d)| n.as_deref() == name && *d == dirty);
        if !current {
            let shown = name.unwrap_or("Untitled");
            let mark = if dirty { "*" } else { "" };
            self.text = format!("{shown}{mark} - Angland");
            self.made_from = Some((name.map(str::to_owned), dirty));
            self.sent = false;
        }
        &self.text
    }

    /// The title, if the window has not been given it yet; asking marks it as given.
    pub(crate) fn unsent(&mut self, name: Option<&str>, dirty: bool) -> Option<String> {
        let text = self.text(name, dirty).to_owned();
        let was_sent = std::mem::replace(&mut self.sent, true);
        (!was_sent).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tracked_value_counts_only_the_borrows_that_could_change_it() {
        let mut v = Tracked::new(vec![1]);
        assert_eq!((v.len(), v.revision()), (1, 0), "reading is free");
        v.push(2);
        assert_eq!(v.revision(), 1);
        *v = vec![];
        assert_eq!(v.revision(), 2, "replacing counts too");
        assert_eq!(v.clone(), Vec::<i32>::new(), "clone is the inside's");
    }

    #[test]
    fn the_title_is_made_again_only_when_what_it_shows_changes() {
        let mut title = Title::default();
        assert_eq!(title.text(None, false), "Untitled - Angland");
        let first = title.text(None, false).as_ptr();
        assert_eq!(
            title.text(None, false).as_ptr(),
            first,
            "kept, not made again"
        );
        assert_eq!(title.text(Some("a.frx"), true), "a.frx* - Angland");
        assert_eq!(title.text(Some("a.frx"), false), "a.frx - Angland");
    }

    #[test]
    fn the_window_is_given_a_title_once_for_each_change() {
        let mut title = Title::default();
        assert_eq!(
            title.unsent(None, false).as_deref(),
            Some("Untitled - Angland")
        );
        assert_eq!(title.unsent(None, false), None);
        // Even if the status bar looked at the new title first.
        assert_eq!(title.text(None, true), "Untitled* - Angland");
        assert_eq!(
            title.unsent(None, true).as_deref(),
            Some("Untitled* - Angland")
        );
        assert_eq!(title.unsent(None, true), None);
    }
}
