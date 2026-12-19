//! The parts of the designer's state that go together, kept out of [`App`](crate::app::App) so
//! that it holds the document and the views and not every flag besides.

use angland_model::{Document, History};

use crate::app::{DropHint, Leave};

/// The editing history: what is needed to undo and redo.
pub(crate) struct Edits {
    /// The document as it was at the end of the last frame, to notice changes.
    pub(crate) baseline: Document,
    pub(crate) history: History<Document>,
    /// The state before the edit now under way. It joins the history once the pointer is up and
    /// no text box has focus, so dragging a slider or typing a name is one step to undo.
    pub(crate) edit_base: Option<Document>,
}

impl Edits {
    /// A history that starts from `doc`.
    pub(crate) fn new(doc: &Document) -> Self {
        Self {
            baseline: doc.clone(),
            history: History::new(),
            edit_base: None,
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
