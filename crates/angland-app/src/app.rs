//! The application: its state, menus, shortcuts and the editing history.

use angland_model::{ComponentId, Document, Kind, NodeId};
use angland_runtime::State;
use egui::{Key, KeyboardShortcut, Modifiers};

use crate::files::{Event, Files};
use crate::session::{DragState, Edits, FileState, Title, Tracked};

#[cfg(not(target_arch = "wasm32"))]
mod updating;
mod welcome;

/// What is being dragged: a new widget from the palette, or one already in the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Payload {
    /// A new widget of this kind.
    New(Kind),
    /// An existing widget, to be moved.
    Move(NodeId),
    /// A new use of this component.
    Use(ComponentId),
}

/// Which view of the document the pointer is over while dragging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum View {
    /// The canvas.
    Canvas,
    /// The widget list.
    Tree,
}

/// Where a drop would go right now, shown in both views so the user sees it in each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DropHint {
    /// The layout that would receive the widget.
    pub(crate) parent: NodeId,
    /// Its position among that layout's children (past the end means last).
    pub(crate) index: usize,
    /// The view the pointer is over, which works this out; the other one only draws it.
    pub(crate) from: View,
}

/// Something that would throw away the document as it is now, and so needs the user's say-so
/// when there are unsaved changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leave {
    /// Start a new document.
    New,
    /// Open another file.
    Open,
    /// Close the program. (A browser tab can't be held back, so only on desktop.)
    #[cfg(not(target_arch = "wasm32"))]
    Quit,
    /// Close the program for an update to be installed.
    #[cfg(not(target_arch = "wasm32"))]
    Update,
}

impl Leave {
    fn verb(self) -> &'static str {
        match self {
            Leave::New => "start a new document",
            Leave::Open => "open another file",
            #[cfg(not(target_arch = "wasm32"))]
            Leave::Quit => "close Angland",
            #[cfg(not(target_arch = "wasm32"))]
            Leave::Update => "install the update",
        }
    }
}

/// The answer to the unsaved-changes question.
enum Choice {
    Save,
    Discard,
    Cancel,
}

/// What the Code view's laid-out text depends on besides the code: dark or light, the font size,
/// the pixel density, and the wrap width (as bits).
pub(crate) type CodeGalleyKey = ((bool, u32, u32), u32);

/// Something that went wrong, shown in red in the status bar.
pub(crate) struct Problem {
    pub(crate) text: String,
    /// When it was first drawn, in egui's seconds; filled in by the first frame that shows it.
    pub(crate) since: Option<f64>,
}

/// How long a problem stays in the status bar if it is not dismissed, in seconds.
const PROBLEM_SECONDS: f64 = 10.0;

/// The designer.
pub struct App {
    pub(crate) doc: Tracked<Document>,
    /// The undo and redo history.
    edits: Edits,
    pub(crate) selected: Option<NodeId>,
    /// The other selected widgets (see `selection.rs`).
    pub(crate) more: Vec<NodeId>,
    /// The component whose own tree the canvas shows, instead of the design.
    pub(crate) editing: Option<ComponentId>,
    /// Its name and inputs as they are being typed.
    pub(crate) draft: Option<crate::components_ui::ComponentDraft>,
    /// The name being asked for a component about to be made.
    pub(crate) naming: Option<String>,
    /// Whether the window of imported files is open.
    pub(crate) show_imports: bool,
    /// What the checks say about the design.
    pub(crate) findings: crate::findings::Findings,
    /// The errors that were reported, newest first.
    pub(crate) log: Vec<crate::problems_ui::Logged>,
    /// Which list the Problems pane shows.
    pub(crate) problems_tab: crate::problems_ui::ProblemsTab,
    /// Bring the Problems pane forward, on this list, at the next frame.
    pub(crate) reveal_problems: Option<crate::problems_ui::ProblemsTab>,
    /// What the user has chosen in Preferences.
    pub(crate) settings: crate::settings::Settings,
    /// Whether the Preferences window is open.
    pub(crate) show_preferences: bool,
    /// The welcome tour, while it is under way, and the user's own work put aside for it.
    pub(crate) tour: Option<crate::tour::Tour>,
    stash: Option<welcome::Stash>,
    /// Preferences asked for the tour to start.
    start_tour: bool,
    /// Where the panels are.
    pub(crate) dock: egui_dock::DockState<crate::dock::Pane>,
    /// The splash screen shown when the program starts (in the browser; see `splash::run`).
    #[cfg(target_arch = "wasm32")]
    splash: crate::splash::Splash,
    /// What a drag in progress knows about where it would land.
    pub(crate) drag: DragState,
    /// Where the canvas drew each widget.
    pub(crate) design: State,
    pub(crate) preview: State,
    /// How the Preview tab draws: dark or light, and how big.
    pub(crate) preview_settings: crate::preview::Settings,
    /// The translations Preview shows the design in, and the name of the file they came from.
    /// The property the inspector should scroll to and mark, once, after a check was opened.
    pub(crate) focus_property: Option<&'static str>,
    pub(crate) translations: Option<(String, std::collections::HashMap<String, String>)>,
    pub(crate) files: Files,
    /// The Rust made from the document, and the document it was made from.
    pub(crate) code: Option<(Document, std::sync::Arc<angland_codegen::Generated>)>,
    /// The Code view's highlighted text, and what it was laid out for.
    /// The document's revision when `code` was last known to match it.
    pub(crate) code_revision: u64,
    pub(crate) code_galley: Option<(CodeGalleyKey, std::sync::Arc<egui::Galley>)>,
    /// Where the document is kept, and whether that is up to date.
    pub(crate) source: FileState,
    pub(crate) status: String,
    /// The last thing that went wrong, kept in view until it is dismissed or has been there a
    /// while, since `status` is replaced by the next thing the user does.
    pub(crate) problem: Option<Problem>,
    title: Title,
    /// Help > User guide.
    pub(crate) guide: crate::guide::Guide,
    /// Help > Check for updates, while its window is open.
    #[cfg(not(target_arch = "wasm32"))]
    update_check: Option<crate::updates::UpdateCheck>,
    /// Where updates come from and how they are installed.
    #[cfg(not(target_arch = "wasm32"))]
    updater: crate::updates::Setup,
    /// An update that has been downloaded and checked, waiting for unsaved work to be dealt with.
    #[cfg(not(target_arch = "wasm32"))]
    update_ready: Option<crate::updates::Ready>,
    /// Another copy of the program is running, so the update waits to be asked again.
    #[cfg(not(target_arch = "wasm32"))]
    update_blocked: bool,
    /// Whether the About window is open.
    pub(crate) show_about: bool,
    /// Which tab of it is up, and what it has read.
    pub(crate) about: crate::about::AboutState,
}

impl App {
    /// A designer with an empty document.
    #[must_use]
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // The icons of the palette and the widget list are letters of a font.
        angland_runtime::add_font_hook(&cc.egui_ctx, |fonts| {
            egui_phosphor::add_to_fonts(fonts, egui_phosphor::Variant::Regular);
        });
        let mut app = Self::blank();
        let used_before = cc
            .storage
            .is_some_and(|s| s.get_string(crate::dock::LAYOUT_KEY).is_some());
        if let Some(dock) = crate::dock::restore(cc.storage) {
            app.dock = dock;
        }
        app.settings = crate::settings::Settings::restore(cc.storage, used_before);
        app.start_tour_if_new();
        app
    }

    /// Opens the file at `path` when the first frame is drawn, as if it had been picked in the
    /// open dialog: for a file the program was started with (a double-clicked `.frx`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_file(&mut self, path: &std::path::Path) {
        // A file asked for wins over the tour.
        self.end_tour();
        self.files.open_path(path);
    }

    pub(crate) fn blank() -> Self {
        let doc = Document::new();
        Self {
            edits: Edits::new(&doc),
            doc: Tracked::new(doc),
            selected: None,
            more: Vec::new(),
            editing: None,
            draft: None,
            naming: None,
            show_imports: false,
            findings: crate::findings::Findings::default(),
            log: Vec::new(),
            problems_tab: crate::problems_ui::ProblemsTab::default(),
            reveal_problems: None,
            settings: crate::settings::Settings::default(),
            show_preferences: false,
            tour: None,
            stash: None,
            start_tour: false,
            dock: crate::dock::default_layout(),
            #[cfg(target_arch = "wasm32")]
            splash: crate::splash::Splash::new(),
            drag: DragState::default(),
            design: State::default(),
            preview: State::default(),
            preview_settings: crate::preview::Settings::default(),
            translations: None,
            focus_property: None,
            files: Files::new(),
            code: None,
            code_revision: 0,
            code_galley: None,
            source: FileState::default(),
            status: "Drag a widget from the palette onto the canvas, or click one to add it."
                .into(),
            problem: None,
            title: Title::default(),
            guide: crate::guide::Guide::default(),
            #[cfg(not(target_arch = "wasm32"))]
            update_check: None,
            #[cfg(not(target_arch = "wasm32"))]
            updater: crate::updates::Setup::default(),
            #[cfg(not(target_arch = "wasm32"))]
            update_ready: None,
            #[cfg(not(target_arch = "wasm32"))]
            update_blocked: false,
            show_about: false,
            about: crate::about::AboutState::default(),
        }
    }

    /// Reports that something failed: in the status bar like anything else, and in red there until
    /// the user dismisses it or it has been up a while.
    pub(crate) fn problem(&mut self, text: String) {
        self.status.clone_from(&text);
        self.log_problem(&text, None);
        self.problem = Some(Problem { text, since: None });
    }

    // ----- Documents -----

    /// Replaces the document with one from elsewhere (new, opened), forgetting the history.
    #[cfg(test)]
    pub(crate) fn load_for_picture(&mut self, doc: Document) {
        self.load(doc);
    }

    fn load(&mut self, doc: Document) {
        self.edits.baseline = doc.clone();
        *self.doc = doc;
        self.edits.history.clear();
        self.edits.edit_base = None;
        self.select_only(None);
        self.editing = None;
        self.draft = None;
        self.design = State::default();
        self.preview = State::default();
        self.source.dirty = false;
        self.source.saving = None;
    }

    /// Does `leave`, or asks first if there are unsaved changes.
    pub(crate) fn request(&mut self, ctx: &egui::Context, leave: Leave) {
        // What is asked about is the user's own work, not the tour's example.
        self.end_tour();
        if self.source.dirty {
            self.source.ask = Some(leave);
        } else {
            self.leave(ctx, leave);
        }
    }

    fn leave(&mut self, ctx: &egui::Context, leave: Leave) {
        self.source.ask = None;
        self.source.after_save = None;
        match leave {
            Leave::New => self.new_document(),
            Leave::Open => self.files.open(ctx),
            #[cfg(not(target_arch = "wasm32"))]
            Leave::Quit => {
                self.source.may_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            #[cfg(not(target_arch = "wasm32"))]
            Leave::Update => self.install_update(ctx),
        }
    }

    /// Asks what to do with unsaved changes, when something would lose them.
    fn leave_prompt(&mut self, ctx: &egui::Context) {
        // The window's close button: hold it back, once, while the user is asked.
        #[cfg(not(target_arch = "wasm32"))]
        if ctx.input(|i| i.viewport().close_requested())
            && self.source.dirty
            && !self.source.may_close
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.source.ask = Some(Leave::Quit);
        }
        let Some(leave) = self.source.ask else {
            return;
        };
        let name = self.source.name.as_deref().unwrap_or("Untitled").to_owned();
        let mut choice = None;
        let modal = egui::Modal::new(egui::Id::new("unsaved-changes")).show(ctx, |ui| {
            ui.set_max_width(340.0);
            ui.heading("Unsaved changes");
            ui.add_space(4.0);
            ui.label(format!(
                "{name} has changes that are not saved. Save them before you {}?",
                leave.verb()
            ));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    choice = Some(Choice::Save);
                }
                if ui.button("Don't save").clicked() {
                    choice = Some(Choice::Discard);
                }
                if ui.button("Cancel").clicked() {
                    choice = Some(Choice::Cancel);
                }
            });
        });
        if modal.should_close() && choice.is_none() {
            choice = Some(Choice::Cancel);
        }
        match choice {
            Some(Choice::Save) => {
                self.source.ask = None;
                self.source.after_save = Some(leave);
                self.save(ctx);
            }
            Some(Choice::Discard) => self.leave(ctx, leave),
            Some(Choice::Cancel) => self.source.ask = None,
            None => {}
        }
    }

    fn new_document(&mut self) {
        self.load(Document::new());
        self.source.name = None;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.source.path = None;
        }
        self.status = "New document.".into();
    }

    fn save(&mut self, ctx: &egui::Context) {
        let text = match self.doc.to_ron() {
            Ok(t) => t,
            Err(e) => {
                self.problem(e.to_string());
                return;
            }
        };
        self.source.saving = Some(self.doc.clone());
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = &self.source.path {
            self.files.save_to(ctx, path, text);
            return;
        }
        self.save_as_text(ctx, text);
    }

    fn save_as(&mut self, ctx: &egui::Context) {
        match self.doc.to_ron() {
            Ok(text) => {
                self.source.saving = Some(self.doc.clone());
                self.save_as_text(ctx, text);
            }
            Err(e) => self.problem(e.to_string()),
        }
    }

    fn save_as_text(&self, ctx: &egui::Context, text: String) {
        let name = self.source.name.as_deref().unwrap_or("ui.frx");
        self.files.save_as(ctx, text, name);
    }

    /// Takes in what finished file dialogs report.
    fn handle_files(&mut self, ctx: &egui::Context) {
        for event in self.files.poll() {
            match event {
                Event::Opened { name, path, text } => match Document::from_ron(&text) {
                    Ok(mut doc) => {
                        self.read_imports(&mut doc, path.as_deref());
                        self.load(doc);
                        self.status = format!("Opened {name}.");
                        self.source.name = Some(name);
                        #[cfg(not(target_arch = "wasm32"))]
                        {
                            self.source.path = path;
                        }
                        #[cfg(target_arch = "wasm32")]
                        let _ = path;
                    }
                    Err(e) => self.problem(format!("Could not open {name}: {e}")),
                },
                Event::Saved { name, path } => {
                    // Edits made while the dialog was open are not in the file.
                    let unchanged = self
                        .source
                        .saving
                        .take()
                        .is_none_or(|saved| saved == *self.doc);
                    self.status = format!("Saved {name}.");
                    // Before what comes next, which may need to know where the file is.
                    self.source.name = Some(name.clone());
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        self.source.path = path;
                    }
                    #[cfg(target_arch = "wasm32")]
                    let _ = path;
                    if unchanged {
                        self.source.dirty = false;
                        if let Some(next) = self.source.after_save.take() {
                            self.leave(ctx, next);
                        }
                    } else {
                        self.source.after_save = None;
                        self.status = format!("Saved {name}, but the document changed since.");
                    }
                }
                Event::FontOpened { file_name, bytes } => self.add_font(&file_name, bytes),
                Event::ImportOpened {
                    file_name,
                    path,
                    text,
                } => self.import_file(&file_name, path.as_deref(), &text),
                Event::TranslationsOpened { file_name, text } => {
                    self.load_translations(&file_name, &text);
                }
                Event::ImageOpened { file_name, bytes } => self.add_image(&file_name, bytes),
                Event::Exported { folder, files } => {
                    self.status = format!("Exported {files} file(s) to {folder}.");
                }
                Event::SaveCancelled => {
                    self.source.saving = None;
                    self.source.after_save = None;
                }
                Event::Failed(message) => {
                    self.source.saving = None;
                    self.source.after_save = None;
                    self.problem(message);
                }
            }
        }
    }

    // ----- Editing -----

    /// Asks the user for a font file to keep in the theme.
    pub(crate) fn import_font(&self, ctx: &egui::Context) {
        self.files.open_font(ctx);
    }

    /// Asks the user for a picture to keep in the document.
    pub(crate) fn import_image(&self, ctx: &egui::Context) {
        self.files.open_image(ctx);
    }

    /// Keeps a picture in the document, and gives it to the selected image widget.
    pub(crate) fn add_image(&mut self, file_name: &str, bytes: Vec<u8>) {
        // Pictures are kept inside the file, so a huge one would make every save slow; and a
        // file with one too big to open again is no use.
        let Some((w, h)) = angland_model::image_size(&bytes) else {
            self.problem(format!(
                "Could not use {file_name}: only PNG and JPEG pictures."
            ));
            return;
        };
        if bytes.len() > angland_model::MAX_IMAGE_BYTES {
            self.problem(format!(
                "{file_name} is bigger than 4 MB, so it was not kept."
            ));
            return;
        }
        let side = angland_model::MAX_IMAGE_SIDE;
        if w > side || h > side {
            self.problem(format!(
                "{file_name} is {w} by {h} pixels; the most is {side}."
            ));
            return;
        }
        let stem = std::path::Path::new(file_name)
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let name = self.doc.add_image(&stem, bytes.into());
        if let Some(angland_model::Widget::Image { image }) = self
            .selected
            .and_then(|id| self.doc.get_mut(id))
            .map(|n| &mut n.widget)
        {
            image.clone_from(&name);
        }
        self.status = format!("Kept the picture {name} in the document.");
    }

    /// Keeps a font file in the document's theme, if it is a font egui can use.
    pub(crate) fn add_font(&mut self, file_name: &str, bytes: Vec<u8>) {
        if self.doc.theme.fonts.len() >= angland_model::MAX_FONTS {
            self.problem(format!(
                "A document can keep {} fonts; remove one before importing another.",
                angland_model::MAX_FONTS
            ));
            return;
        }
        if let Err(why) = angland_runtime::check_font(&bytes) {
            self.problem(format!("Could not use {file_name}: {why}."));
            return;
        }
        let stem = std::path::Path::new(file_name)
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let wanted = angland_runtime::family_name(&bytes).unwrap_or(stem);
        let name = self.doc.theme.add_font(&wanted, bytes.into());
        self.status = format!("Imported the font {name}. Choose it under Text in the theme.");
    }

    /// Puts a new widget of `kind` where a click on the palette means: inside the selected
    /// layout, or after the selected widget, or at the end of the top layout.
    pub(crate) fn add_widget(&mut self, kind: Kind) {
        if kind == Kind::Panel {
            // A panel is against an edge of the whole design, so it only goes in the top layout.
            self.add_widget_at(kind, self.top_id(), usize::MAX);
            return;
        }
        if kind == Kind::Menu {
            // A menu goes in a menu bar, so it goes in the bar of the selection, or the first.
            match self.menu_parent() {
                Some(bar) => self.add_widget_at(kind, bar, usize::MAX),
                None => self.problem("A menu goes in a menu bar: add a Menu bar first.".into()),
            }
            return;
        }
        let (parent, index) = self.insertion_point();
        self.add_widget_at(kind, parent, index);
    }

    /// Where a new menu goes: the selected menu bar or menu, or the nearest one around the
    /// selection, or else the first menu bar of what the canvas shows.
    fn menu_parent(&self) -> Option<NodeId> {
        let holds_menus = |id: NodeId| {
            self.doc.get(id).is_some_and(|n| {
                matches!(
                    n.widget,
                    angland_model::Widget::MenuBar | angland_model::Widget::Menu { .. }
                )
            })
        };
        let mut at = self.selected;
        while let Some(id) = at {
            if holds_menus(id) {
                return Some(id);
            }
            at = self.doc.parent_of(id).map(|(p, _)| p);
        }
        let mut first = None;
        self.top().walk(&mut |n| {
            if first.is_none() && matches!(n.widget, angland_model::Widget::MenuBar) {
                first = Some(n.id);
            }
        });
        first
    }

    /// Where something added or pasted goes: inside the selected layout, after the selected
    /// widget, or at the end of the top layout.
    pub(crate) fn insertion_point(&self) -> (NodeId, usize) {
        match self.selected.and_then(|id| self.doc.get(id)) {
            Some(n) if n.widget.is_container() => (n.id, usize::MAX),
            Some(n) => self
                .doc
                .parent_of(n.id)
                .map_or((self.top_id(), usize::MAX), |(p, i)| (p, i + 1)),
            None => (self.top_id(), usize::MAX),
        }
    }

    /// Puts the selected widgets on the clipboard as text, to paste here or in another document.
    pub(crate) fn copy_selection(&mut self, ctx: &egui::Context) -> bool {
        let Some(text) = self.doc.copy_nodes(&self.selection()) else {
            return false;
        };
        ctx.copy_text(text);
        let n = self.selection().len();
        self.status = if n == 1 {
            "Copied the widget.".into()
        } else {
            format!("Copied {n} widgets.")
        };
        true
    }

    /// Copies the selected widgets and takes them out.
    pub(crate) fn cut_selection(&mut self, ctx: &egui::Context) {
        if self.copy_selection(ctx) {
            self.delete_selected();
            self.status = "Cut to the clipboard.".into();
        }
    }

    /// Pastes what was copied (`text`) where an added widget would go, and selects it.
    pub(crate) fn paste_text(&mut self, text: &str) {
        let (parent, index) = self.insertion_point();
        match self.doc.paste(text, parent, index) {
            Ok(ids) => {
                self.status = if ids.len() == 1 {
                    "Pasted the widget.".into()
                } else {
                    format!("Pasted {} widgets.", ids.len())
                };
                self.select_all_of(&ids);
            }
            Err(e) => self.problem_with(format!("Could not paste: {e}"), parent),
        }
    }

    /// Puts a new widget of `kind` inside `parent` at `index`, and selects it.
    pub(crate) fn add_widget_at(&mut self, kind: Kind, parent: NodeId, index: usize) {
        let node = self.doc.create(kind);
        let id = node.id;
        let name = node.name.clone();
        let place = self
            .doc
            .get(parent)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        match self.doc.insert(parent, index, node) {
            Ok(()) => {
                self.select_only(Some(id));
                self.status = format!("Added {name} to {place}.");
            }
            Err(e) => self.problem_with(format!("Could not add {name}: {e}"), parent),
        }
    }

    /// Whether `payload` may be dropped inside `parent`: a widget can't go inside itself.
    pub(crate) fn can_drop(&self, payload: Payload, parent: NodeId) -> bool {
        let is_panel = |kind: Kind| kind == Kind::Panel;
        let panel_ok = |is_panel: bool| !is_panel || parent == self.top_id();
        match payload {
            Payload::New(kind) => panel_ok(is_panel(kind)) && self.doc.kind_fits_in(kind, parent),
            Payload::Use(c) => self.editing != Some(c),
            Payload::Move(id) => self
                .moved_with(id)
                .iter()
                .all(|moved| self.doc.can_move(*moved, parent)),
        }
    }

    /// Carries out a drop: adds the new widget, or moves the existing one.
    pub(crate) fn drop_payload(&mut self, payload: Payload, parent: NodeId, index: usize) {
        match payload {
            Payload::New(kind) => self.add_widget_at(kind, parent, index),
            Payload::Use(c) => self.add_use_at(c, parent, index),
            Payload::Move(id) => {
                let group = self.moved_with(id);
                let result = if group.len() > 1 {
                    self.doc.move_nodes(&group, parent, index)
                } else {
                    self.doc.move_node(id, parent, index)
                };
                match result {
                    Ok(()) => {
                        if group.len() > 1 {
                            self.status = format!(
                                "Moved {} widgets to {}.",
                                group.len(),
                                self.doc
                                    .get(parent)
                                    .map(|p| p.name.clone())
                                    .unwrap_or_default()
                            );
                        } else {
                            self.select_only(Some(id));
                            let name = self.doc.get(id).map(|n| n.name.clone()).unwrap_or_default();
                            let place = self
                                .doc
                                .get(parent)
                                .map(|p| p.name.clone())
                                .unwrap_or_default();
                            self.status = format!("Moved {name} to {place}.");
                        }
                    }
                    Err(e) => self.problem_with(format!("Could not move it: {e}"), id),
                }
            }
        }
    }

    /// A label that follows the pointer while something is dragged.
    fn drag_label(&self, ctx: &egui::Context) {
        let Some(payload) = egui::DragAndDrop::payload::<Payload>(ctx) else {
            return;
        };
        let Some(pos) = ctx.pointer_latest_pos() else {
            return;
        };
        let text = match *payload {
            Payload::New(kind) => kind.name().to_owned(),
            Payload::Use(c) => self
                .doc
                .component(c)
                .map(|c| c.name.clone())
                .unwrap_or_default(),
            Payload::Move(id) => match self.moved_with(id).len() {
                1 => self.doc.get(id).map(|n| n.name.clone()).unwrap_or_default(),
                many => format!("{many} widgets"),
            },
        };
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("angland-drag-label"),
        ));
        let galley = painter.layout_no_wrap(
            text,
            egui::FontId::proportional(13.0),
            ctx.global_style().visuals.strong_text_color(),
        );
        let at = pos + egui::vec2(14.0, 14.0);
        let back = egui::Rect::from_min_size(at, galley.size()).expand(4.0);
        painter.rect_filled(back, 3.0, ctx.global_style().visuals.window_fill());
        painter.galley(at, galley, egui::Color32::PLACEHOLDER);
    }

    /// What a drag that starts on `id` carries: everything selected, if `id` is one of several
    /// selected widgets, else only `id`.
    pub(crate) fn moved_with(&self, id: NodeId) -> Vec<NodeId> {
        let selection = self.selection();
        if selection.len() > 1 && selection.contains(&id) {
            selection
        } else {
            vec![id]
        }
    }

    pub(crate) fn delete_selected(&mut self) {
        let top = self.top_id();
        let removed = self
            .selection()
            .into_iter()
            .filter(|id| *id != top && self.doc.remove(*id).is_some())
            .count();
        if removed > 0 {
            self.select_only(None);
            if removed > 1 {
                self.status = format!("Deleted {removed} widgets.");
            }
        }
    }

    pub(crate) fn duplicate_selected(&mut self) {
        let copies: Vec<NodeId> = self
            .selection()
            .into_iter()
            .filter_map(|id| self.doc.duplicate(id))
            .collect();
        if !copies.is_empty() {
            self.select_all_of(&copies);
        }
    }

    pub(crate) fn shift_selected(&mut self, delta: isize) {
        if let Some(id) = self.selected {
            self.doc.shift(id, delta);
        }
    }

    fn undo(&mut self) {
        self.flush_edit();
        if let Some(previous) = self.edits.history.undo(self.doc.clone()) {
            self.edits.baseline = previous.clone();
            *self.doc = previous;
            self.source.dirty = true;
        }
    }

    fn redo(&mut self) {
        self.flush_edit();
        if let Some(next) = self.edits.history.redo(self.doc.clone()) {
            self.edits.baseline = next.clone();
            *self.doc = next;
            self.source.dirty = true;
        }
    }

    /// Ends the edit under way, so that it is a step of its own.
    fn flush_edit(&mut self) {
        if let Some(before) = self.edits.edit_base.take() {
            self.edits.history.record(before);
        }
    }

    /// Notices what the frame changed in the document, and files it in the history.
    fn track_changes(&mut self, ctx: &egui::Context) {
        // Nothing borrowed the document mutably since the last look: nothing can have changed.
        let possibly_changed = self.doc.revision() != self.edits.checked;
        self.edits.checked = self.doc.revision();
        if possibly_changed && *self.doc != self.edits.baseline {
            if self.edits.edit_base.is_none() {
                self.edits.edit_base = Some(self.edits.baseline.clone());
            }
            self.edits.baseline = self.doc.clone();
            self.source.dirty = true;
        }
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input();
        if !busy {
            self.flush_edit();
        }
        if self.selected.is_some() {
            self.tidy_selection();
        }
    }

    // ----- Interface -----

    fn shortcuts(&mut self, ctx: &egui::Context) {
        // While the update's window is up, the rest of the program waits.
        #[cfg(not(target_arch = "wasm32"))]
        if self.updating() {
            return;
        }
        const CMD: Modifiers = Modifiers::COMMAND;
        // The more specific shortcut first: Ctrl+Shift+Z would also match Ctrl+Z.
        let redo = KeyboardShortcut::new(CMD | Modifiers::SHIFT, Key::Z);
        let redo_y = KeyboardShortcut::new(CMD, Key::Y);
        let undo = KeyboardShortcut::new(CMD, Key::Z);
        let duplicate = KeyboardShortcut::new(CMD, Key::D);
        let save_as = KeyboardShortcut::new(CMD | Modifiers::SHIFT, Key::S);
        let save = KeyboardShortcut::new(CMD, Key::S);
        let open = KeyboardShortcut::new(CMD, Key::O);
        let new = KeyboardShortcut::new(CMD, Key::N);
        let delete = KeyboardShortcut::new(Modifiers::NONE, Key::Delete);
        let pressed = |s: &KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(s));

        if pressed(&save_as) {
            self.save_as(ctx);
        } else if pressed(&save) {
            self.save(ctx);
        } else if pressed(&open) {
            self.request(ctx, Leave::Open);
        } else if pressed(&new) {
            self.request(ctx, Leave::New);
        }
        // While a text box has the keyboard, these belong to it.
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        // The clipboard keys arrive as events, with the text for a paste.
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            match event {
                egui::Event::Copy => {
                    self.copy_selection(ctx);
                }
                egui::Event::Cut => self.cut_selection(ctx),
                egui::Event::Paste(text) if angland_model::is_clip(&text) => {
                    self.paste_text(&text);
                }
                egui::Event::Paste(_) => {
                    self.status = "The clipboard has nothing copied from Angland.".into();
                }
                _ => {}
            }
        }
        if pressed(&redo) || pressed(&redo_y) {
            self.redo();
        } else if pressed(&undo) {
            self.undo();
        } else if pressed(&duplicate) {
            self.duplicate_selected();
        } else if pressed(&delete) {
            self.delete_selected();
        }
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("New").clicked() {
                    self.request(&ctx, Leave::New);
                    ui.close();
                }
                if ui.button("Open…").clicked() {
                    self.request(&ctx, Leave::Open);
                    ui.close();
                }
                ui.separator();
                let save_label = if cfg!(target_arch = "wasm32") {
                    "Download"
                } else {
                    "Save"
                };
                if ui.button(save_label).clicked() {
                    self.save(&ctx);
                    ui.close();
                }
                if !cfg!(target_arch = "wasm32") && ui.button("Save as…").clicked() {
                    self.save_as(&ctx);
                    ui.close();
                }
                ui.separator();
                let export_label = if cfg!(target_arch = "wasm32") {
                    "Download Rust (zip)…"
                } else {
                    "Export Rust…"
                };
                if ui.button(export_label).clicked() {
                    self.export_rust(&ctx);
                    ui.close();
                }
                if ui.button("Copy as Rust").clicked() {
                    self.copy_code(&ctx);
                    ui.close();
                }
                if ui
                    .button("Export texts…")
                    .on_hover_text("Every text the design shows, as JSON for a translator")
                    .clicked()
                {
                    self.export_texts(&ctx);
                    ui.close();
                }
                if ui
                    .button("Export texts for gettext…")
                    .on_hover_text("The same texts as a .pot template, for Poedit and other tools")
                    .clicked()
                {
                    self.export_texts_pot(&ctx);
                    ui.close();
                }
                ui.separator();
                if ui.button("Preferences…").clicked() {
                    self.show_preferences = true;
                    ui.close();
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui
                    .add_enabled(
                        self.edits.history.can_undo() || self.edits.edit_base.is_some(),
                        egui::Button::new("Undo"),
                    )
                    .clicked()
                {
                    self.undo();
                    ui.close();
                }
                if ui
                    .add_enabled(self.edits.history.can_redo(), egui::Button::new("Redo"))
                    .clicked()
                {
                    self.redo();
                    ui.close();
                }
                ui.separator();
                let has_selection = self.selection().iter().any(|id| *id != self.top_id());
                if ui
                    .add_enabled(has_selection, egui::Button::new("Copy"))
                    .clicked()
                {
                    self.copy_selection(&ctx);
                    ui.close();
                }
                if ui
                    .add_enabled(has_selection, egui::Button::new("Cut"))
                    .clicked()
                {
                    self.cut_selection(&ctx);
                    ui.close();
                }
                if ui.button("Paste").clicked() {
                    // The clipboard can only be read by asking; the text comes back as an event.
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                    ui.close();
                }
                ui.separator();
                if ui
                    .add_enabled(has_selection, egui::Button::new("Duplicate"))
                    .clicked()
                {
                    self.duplicate_selected();
                    ui.close();
                }
                if ui
                    .add_enabled(has_selection, egui::Button::new("Delete"))
                    .clicked()
                {
                    self.delete_selected();
                    ui.close();
                }
                ui.separator();
                if ui
                    .add_enabled(has_selection, egui::Button::new("Make component..."))
                    .on_hover_text(
                        "Turn the selected widgets into a component that can be used again",
                    )
                    .clicked()
                {
                    self.start_make_component();
                    ui.close();
                }
                if ui
                    .button("Imported files…")
                    .on_hover_text("Use components made in other design files")
                    .clicked()
                {
                    self.show_imports = true;
                    ui.close();
                }
                if ui
                    .add_enabled(
                        self.selected_use().is_some(),
                        egui::Button::new("Edit component"),
                    )
                    .clicked()
                {
                    if let Some(c) = self.selected_use() {
                        self.edit_component(c);
                    }
                    ui.close();
                }
                if ui
                    .add_enabled(
                        self.editing.is_some(),
                        egui::Button::new("Back to the design"),
                    )
                    .clicked()
                {
                    self.leave_component();
                    ui.close();
                }
            });
            ui.menu_button("View", |ui| {
                // A tick for each panel that is open; clicking one closes or opens it.
                for pane in crate::dock::Pane::ALL {
                    let mut open = self.dock.find_tab(&pane).is_some();
                    if ui.checkbox(&mut open, pane.title()).clicked() {
                        crate::dock::toggle(&mut self.dock, pane);
                    }
                }
                ui.separator();
                if ui.button("Reset layout").clicked() {
                    self.dock = crate::dock::default_layout();
                    ui.close();
                }
            });
            ui.menu_button("Help", |ui| {
                if ui
                    .add(egui::Button::new("User guide").shortcut_text("F1"))
                    .clicked()
                {
                    self.guide.bring_up(&ctx);
                    ui.close();
                }
                if ui.button("Welcome tour").clicked() {
                    self.start_tour = true;
                    ui.close();
                }
                #[cfg(not(target_arch = "wasm32"))]
                if ui.button("Check for updates…").clicked() {
                    if self.update_check.is_none() {
                        self.update_check = Some(crate::updates::UpdateCheck::start(
                            &ctx,
                            &self.updater.latest,
                        ));
                    }
                    ui.close();
                }
                if ui.button("About Angland").clicked() {
                    self.show_about = true;
                    ui.close();
                }
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Natively the splash screen has been and gone before this window was made (`main`). In
        // the browser it is drawn here, and the program is not drawn until it is over.
        #[cfg(target_arch = "wasm32")]
        {
            let ctx = ui.ctx().clone();
            if self.splash.show(&ctx) {
                return;
            }
        }
        self.show(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, crate::dock::LAYOUT_KEY, &self.dock);
        eframe::set_value(storage, crate::settings::SETTINGS_KEY, &self.settings);
    }
}

impl App {
    /// One frame of the whole interface.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.drag.prev_hint = self.drag.hint.take();
        crate::tour::forget_marks(&ctx);
        self.handle_files(&ctx);
        // While the tour is up its keys are its own (it takes them when it is drawn).
        if self.tour.is_none() {
            // The guide is wanted anywhere, also while typing.
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
                self.guide.bring_up(&ctx);
            }
            self.shortcuts(&ctx);
        }
        // Closing the window puts the user's work back first, so that it is the work asked about.
        if self.tour.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            self.end_tour();
        }
        self.check_editing();
        self.refresh_findings();
        if let Some(tab) = self.reveal_problems.take() {
            self.problems_tab = tab;
            crate::dock::show_problems(&mut self.dock);
        }
        self.leave_prompt(&ctx);
        self.make_component_window(&ctx);
        self.imports_window(&ctx);
        self.about_window(&ctx);
        self.guide.show(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.update_dialogs(&ctx);

        let menu = egui::Panel::top("menu").show(ui, |ui| self.menu(ui));
        crate::tour::mark(&ctx, crate::tour::Spot::Menu, menu.response.rect);
        let now = ctx.input(|i| i.time);
        if let Some(p) = &mut self.problem {
            let since = *p.since.get_or_insert(now);
            if now - since >= PROBLEM_SECONDS {
                self.problem = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                    PROBLEM_SECONDS - (now - since),
                ));
            }
        }
        let title = self
            .title
            .text(self.source.name.as_deref(), self.source.dirty);
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(p) = &self.problem {
                    ui.colored_label(ui.visuals().error_fg_color, &p.text);
                    if ui.small_button("×").on_hover_text("Dismiss").clicked() {
                        self.problem = None;
                    }
                }
                if self.problem.as_ref().is_none_or(|p| p.text != self.status) {
                    if self.problem.is_some() {
                        ui.separator();
                    }
                    ui.label(&self.status);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(title);
                    let count = self.findings.count();
                    if count > 0 {
                        let mut all = self.findings.general.clone();
                        all.extend(self.findings.by_node.values().flatten().cloned());
                        ui.separator();
                        let label = egui::Label::new(
                            egui::RichText::new(format!(
                                "{} {count} {}",
                                egui_phosphor::regular::WARNING,
                                if count == 1 { "check" } else { "checks" }
                            ))
                            .color(ui.visuals().warn_fg_color),
                        )
                        .sense(egui::Sense::click());
                        if ui
                            .add(label)
                            .on_hover_text(format!("{}\nClick to open the list", all.join("\n")))
                            .clicked()
                        {
                            self.reveal_problems = Some(crate::problems_ui::ProblemsTab::Checks);
                        }
                    }
                });
            });
        });
        self.dock_ui(ui);

        self.drag_label(&ctx);
        self.preferences_window(&ctx);
        self.show_tour(&ctx);
        if self.drag.hint != self.drag.prev_hint {
            // The other view draws it on the next frame; make sure there is one.
            ctx.request_repaint();
        }
        self.track_changes(&ctx);
        if let Some(title) = self
            .title
            .unsent(self.source.name.as_deref(), self.source.dirty)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};

    use super::*;

    /// Runs frames of an app with scripted input.
    struct Harness {
        ctx: egui::Context,
        time: f64,
    }

    impl Harness {
        fn new() -> Self {
            Self {
                ctx: egui::Context::default(),
                time: 0.0,
            }
        }

        /// Runs a frame and says what the app asked to be put on the clipboard, if anything.
        fn frame_copying(&mut self, app: &mut App, events: Vec<Event>) -> Option<String> {
            self.time += 0.05;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let mut output = self.ctx.run_ui(input, |ui| app.show(ui));
            output.textures_delta.clear();
            output
                .platform_output
                .commands
                .iter()
                .find_map(|c| match c {
                    egui::OutputCommand::CopyText(t) => Some(t.clone()),
                    _ => None,
                })
        }

        fn frame(&mut self, app: &mut App, events: Vec<Event>) {
            self.time += 0.05;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let mut output = self.ctx.run_ui(input, |ui| app.show(ui));
            output.textures_delta.clear();
        }

        /// Runs frames until `done` holds, for answers that come from a thread of their own.
        fn frames_until(&mut self, app: &mut App, done: impl Fn(&App) -> bool) {
            for _ in 0..500 {
                self.frame(app, vec![]);
                if done(app) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            panic!("the answer never came");
        }

        fn move_to(&mut self, app: &mut App, pos: Pos2) {
            self.frame(app, vec![Event::PointerMoved(pos)]);
        }

        fn button(&mut self, app: &mut App, pos: Pos2, pressed: bool) {
            self.frame(
                app,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
    }

    #[test]
    fn the_palette_lights_up_the_kind_of_what_is_selected() {
        let mut app = App::blank();
        let root = app.doc.root.id;
        let button = app.doc.create(Kind::Button);
        let label = app.doc.create(Kind::Label);
        let (button_id, label_id) = (button.id, label.id);
        app.doc.insert(root, 0, button).unwrap();
        app.doc.insert(root, 1, label).unwrap();

        assert!(app.palette_highlight().kinds.is_empty(), "nothing selected");
        app.select_only(Some(button_id));
        let h = app.palette_highlight();
        assert_eq!(h.kinds, vec![Kind::Button]);
        assert_eq!(h.primary_kind, Some(Kind::Button));

        // Several selected: each kind is lit, the primary is the one to scroll to.
        app.select_all_of(&[button_id, label_id]);
        let h = app.palette_highlight();
        assert!(h.kinds.contains(&Kind::Button) && h.kinds.contains(&Kind::Label));
        assert_eq!(h.primary_kind, Some(Kind::Label));

        // A use lights up its component, not the Component kind.
        let (c, use_id) = app.doc.make_component(&[button_id], "Save").unwrap();
        app.select_only(Some(use_id));
        let h = app.palette_highlight();
        assert!(h.kinds.is_empty());
        assert_eq!(h.components, vec![c]);
        assert_eq!(h.primary_component, Some(c));

        // The palette draws with it, and a frame later nothing asks to scroll again.
        let mut harness = Harness::new();
        harness.frame(&mut app, vec![]);
        harness.frame(&mut app, vec![]);
    }

    #[test]
    fn a_menu_is_added_to_a_menu_bar_and_refused_without_one() {
        let mut app = App::blank();
        app.add_widget(Kind::Menu);
        assert!(app.problem.is_some(), "no bar to put it in");
        assert!(app.doc.root.children.is_empty());

        let root = app.doc.root.id;
        let first = app.doc.create(Kind::MenuBar);
        let first_id = first.id;
        app.doc.insert(root, 0, first).unwrap();
        let second = app.doc.create(Kind::MenuBar);
        let second_id = second.id;
        app.doc.insert(root, 1, second).unwrap();

        // Nothing selected: the first bar. A bar selected: that one. A menu selected: a submenu.
        app.select_only(None);
        app.add_widget(Kind::Menu);
        assert_eq!(app.doc.get(first_id).unwrap().children.len(), 1);
        app.select_only(Some(second_id));
        app.add_widget(Kind::Menu);
        assert_eq!(app.doc.get(second_id).unwrap().children.len(), 1);
        let menu = app.doc.get(second_id).unwrap().children[0].id;
        app.select_only(Some(menu));
        app.add_widget(Kind::Menu);
        assert_eq!(app.doc.get(menu).unwrap().children.len(), 1, "a submenu");

        // The same rules decide where a drag may land.
        assert!(!app.can_drop(Payload::New(Kind::Menu), root));
        assert!(app.can_drop(Payload::New(Kind::Menu), first_id));
        assert!(!app.can_drop(Payload::Move(menu), root));
        assert!(app.can_drop(Payload::New(Kind::Button), menu));
    }

    #[test]
    fn a_made_component_is_drawn_on_the_canvas() {
        let mut app = App::blank();
        let root = app.doc.root.id;
        let mut ids = Vec::new();
        for i in 0..2 {
            let node = app.doc.create(Kind::Label);
            ids.push(node.id);
            app.doc.insert(root, i, node).unwrap();
        }
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        let before = app.design.rect_of(ids[0]).expect("drawn");
        app.select_all_of(&ids);
        app.start_make_component();
        h.frame(&mut app, vec![]);
        let (_, u) = app.doc.make_component(&ids, "Pair").unwrap();
        app.select_only(Some(u));
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);
        let rect = app.design.rect_of(u).expect("the use is drawn");
        assert!(
            rect.height() >= before.height() * 2.0,
            "{rect:?} vs {before:?}"
        );
        assert!(rect.width() > 10.0, "{rect:?}");
    }

    #[test]
    fn a_file_the_program_was_started_with_is_opened_and_a_bad_one_is_said() {
        let dir = std::env::temp_dir().join(format!("angland-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (source, _) = app_with_row();
        let file = dir.join("design.frx");
        std::fs::write(&file, source.doc.to_ron().unwrap()).unwrap();

        let mut app = App::blank();
        let mut h = Harness::new();
        app.open_file(&file);
        h.frames_until(&mut app, |a| a.source.name.is_some());
        assert_eq!(app.doc, source.doc);
        assert_eq!(app.source.name.as_deref(), Some("design.frx"));
        assert_eq!(app.source.path.as_deref(), Some(file.as_path()));
        assert!(!app.source.dirty);

        // A file that isn't there is said, and what is open stays.
        app.open_file(&dir.join("missing.frx"));
        h.frames_until(&mut app, |a| a.status.contains("could not open"));
        assert!(app.status.contains("could not open"), "{}", app.status);
        assert_eq!(app.doc, source.doc);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A click with `modifiers` held.
    fn click_with(h: &mut Harness, app: &mut App, pos: Pos2, modifiers: Modifiers) {
        h.move_to(app, pos);
        h.frame(app, vec![Event::ModifiersChanged(modifiers)]);
        for pressed in [true, false] {
            h.frame(
                app,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers,
                }],
            );
        }
        h.frame(app, vec![Event::ModifiersChanged(Modifiers::NONE)]);
    }

    /// An app with a row (first) and three labels after it, drawn, and their ids.
    fn app_with_labels() -> (
        App,
        angland_model::NodeId,
        Vec<angland_model::NodeId>,
        Harness,
    ) {
        let (mut app, row) = app_with_row();
        let root = app.doc.root.id;
        let mut labels = Vec::new();
        for i in 0..3 {
            let label = app.doc.create(Kind::Label);
            labels.push(label.id);
            app.doc.insert(root, 1 + i, label).unwrap();
        }
        app.edits.baseline = app.doc.clone();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);
        (app, row, labels, h)
    }

    #[test]
    fn ctrl_click_on_the_canvas_adds_to_the_selection_and_a_plain_click_replaces_it() {
        let (mut app, _, labels, mut h) = app_with_labels();
        let at = |app: &App, i: usize| app.design.rect_of(labels[i]).unwrap().center();
        let first = at(&app, 0);
        click_with(&mut h, &mut app, first, Modifiers::NONE);
        assert_eq!(app.selection(), vec![labels[0]]);
        let third = at(&app, 2);
        click_with(&mut h, &mut app, third, Modifiers::COMMAND);
        assert_eq!(app.selection(), vec![labels[0], labels[2]]);
        // Ctrl again takes it out, and a plain click goes back to one.
        click_with(&mut h, &mut app, third, Modifiers::COMMAND);
        assert_eq!(app.selection(), vec![labels[0]]);
        let (second, third) = (at(&app, 1), at(&app, 2));
        click_with(&mut h, &mut app, second, Modifiers::COMMAND);
        click_with(&mut h, &mut app, third, Modifiers::NONE);
        assert_eq!(app.selection(), vec![labels[2]]);
    }

    #[test]
    fn dragging_one_of_several_selected_widgets_moves_them_all() {
        let (mut app, row, labels, mut h) = app_with_labels();
        app.select_all_of(&[labels[0], labels[2]]);
        h.frame(&mut app, vec![]);
        let from = app.design.rect_of(labels[2]).unwrap().center();
        let row_rect = app.design.rect_of(row).unwrap();
        let to = Pos2::new(row_rect.max.x - 10.0, row_rect.center().y);
        drag_from(&mut h, &mut app, from, to);
        for moved in [labels[0], labels[2]] {
            assert_eq!(
                app.doc.parent_of(moved).map(|p| p.0),
                Some(row),
                "{}",
                app.status
            );
        }
        assert_eq!(
            app.doc.parent_of(labels[1]).map(|p| p.0),
            Some(app.doc.root.id),
            "the one that wasn't selected stays"
        );
        assert_eq!(app.selection().len(), 2, "and they stay selected");
    }

    #[test]
    fn dragging_a_widget_that_is_not_selected_moves_only_it() {
        let (mut app, row, labels, mut h) = app_with_labels();
        app.select_all_of(&[labels[0], labels[1]]);
        h.frame(&mut app, vec![]);
        let from = app.design.rect_of(labels[2]).unwrap().center();
        let row_rect = app.design.rect_of(row).unwrap();
        let to = Pos2::new(row_rect.max.x - 10.0, row_rect.center().y);
        drag_from(&mut h, &mut app, from, to);
        assert_eq!(app.doc.parent_of(labels[2]).map(|p| p.0), Some(row));
        assert_ne!(app.doc.parent_of(labels[0]).map(|p| p.0), Some(row));
        assert_eq!(app.selection(), vec![labels[2]]);
    }

    #[test]
    fn copy_and_paste_by_the_keys_work_on_all_the_selected_widgets() {
        let (mut app, row, labels, mut h) = app_with_labels();
        app.select_all_of(&[labels[0], labels[2]]);
        let copied = h
            .frame_copying(&mut app, vec![Event::Copy])
            .expect("copied");
        assert!(angland_model::is_clip(&copied));
        assert!(app.status.contains("Copied 2"), "{}", app.status);
        let before = app.doc.root.children.len();
        // Pasted after the selected widget (the last of them is the primary).
        h.frame(&mut app, vec![Event::Paste(copied.clone())]);
        assert_eq!(app.doc.root.children.len(), before + 2, "{}", app.status);
        assert_eq!(app.selection().len(), 2);
        assert!(app.selection().iter().all(|id| !labels.contains(id)));
        // Into a layout: select it, and they go inside.
        app.select_only(Some(row));
        h.frame(&mut app, vec![Event::Paste(copied)]);
        assert_eq!(app.doc.get(row).unwrap().children.len(), 4);
        // Something else on the clipboard is left alone and said so.
        let count = app.doc.root.children.len();
        h.frame(&mut app, vec![Event::Paste("just some words".into())]);
        assert_eq!(app.doc.root.children.len(), count);
        assert!(app.status.contains("nothing copied from Angland"));
    }

    #[test]
    fn cut_takes_them_out_and_undo_puts_them_back_in_one_step() {
        let (mut app, _, labels, mut h) = app_with_labels();
        let before = app.doc.clone();
        app.select_all_of(&[labels[0], labels[1]]);
        let cut = h.frame_copying(&mut app, vec![Event::Cut]).expect("copied");
        h.frame(&mut app, vec![]);
        assert!(app.doc.get(labels[0]).is_none() && app.doc.get(labels[1]).is_none());
        assert!(angland_model::is_clip(&cut));
        app.undo();
        assert_eq!(*app.doc, before);
    }

    /// An app whose document is a row holding two buttons.
    fn app_with_row() -> (App, angland_model::NodeId) {
        let mut app = App::blank();
        let root = app.doc.root.id;
        let row = app.doc.create(Kind::Horizontal);
        let row_id = row.id;
        app.doc.insert(root, 0, row).unwrap();
        for _ in 0..2 {
            let b = app.doc.create(Kind::Button);
            app.doc.insert(row_id, usize::MAX, b).unwrap();
        }
        app.edits.baseline = app.doc.clone();
        (app, row_id)
    }

    #[test]
    fn dragging_a_button_from_the_palette_into_a_row_adds_it() {
        let (mut app, row) = app_with_row();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);

        let from = palette_entry(Kind::Button);

        // The row's second button, to drop beside.
        let second = app.doc.get(row).unwrap().children[1].id;
        let target = app.design.rect_of(second).expect("drawn").center();

        h.move_to(&mut app, from);
        h.button(&mut app, from, true);
        h.move_to(&mut app, from + Vec2::new(30.0, 0.0));
        h.move_to(&mut app, from + Vec2::new(60.0, 0.0));
        assert!(egui::DragAndDrop::has_any_payload(&h.ctx), "the drag began");
        h.move_to(&mut app, target);
        h.move_to(&mut app, target + Vec2::new(1.0, 0.0));
        h.button(&mut app, target + Vec2::new(1.0, 0.0), false);
        h.frame(&mut app, vec![]);

        assert_eq!(
            app.doc.get(row).unwrap().children.len(),
            3,
            "status: {}",
            app.status
        );
    }

    /// Where on screen the palette's entry for `kind` is.
    fn palette_entry(kind: Kind) -> Pos2 {
        let mut app = App::blank();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);
        app.drag
            .palette_rects
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, r)| r.center())
            .unwrap_or_else(|| panic!("no palette entry for {kind:?}"))
    }

    /// Drags `kind` from the palette and lets go at `target`.
    fn drag(h: &mut Harness, app: &mut App, kind: Kind, target: Pos2) {
        let from = palette_entry(kind);
        h.move_to(app, from);
        h.button(app, from, true);
        h.move_to(app, from + Vec2::new(30.0, 0.0));
        h.move_to(app, from + Vec2::new(60.0, 0.0));
        h.move_to(app, target);
        h.move_to(app, target + Vec2::new(1.0, 0.0));
        h.button(app, target + Vec2::new(1.0, 0.0), false);
        h.frame(app, vec![]);
    }

    /// Like `drag`, but the last move and the release arrive in one frame, as in a quick drag.
    fn flick(h: &mut Harness, app: &mut App, kind: Kind, target: Pos2) {
        let from = palette_entry(kind);
        h.move_to(app, from);
        h.button(app, from, true);
        h.move_to(app, from + Vec2::new(30.0, 0.0));
        let end = target + Vec2::new(1.0, 0.0);
        h.frame(
            app,
            vec![
                Event::PointerMoved(end),
                Event::PointerButton {
                    pos: end,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        h.frame(app, vec![]);
    }

    #[test]
    fn dropping_a_third_button_into_the_sample_row() {
        let text = include_str!("../../../samples/sign-in.frx");
        for (label, dx) in [
            ("left of first", -20.0),
            ("between", 0.0),
            ("right of last", 40.0),
        ] {
            let mut app = App::blank();
            app.load(Document::from_ron(text).unwrap());
            let mut h = Harness::new();
            h.frame(&mut app, vec![]);
            h.frame(&mut app, vec![]);
            let row = app.doc.root.children[3].id;
            let kids = &app.doc.get(row).unwrap().children;
            let (a, b) = (kids[0].id, kids[1].id);
            let (ra, rb) = (
                app.design.rect_of(a).unwrap(),
                app.design.rect_of(b).unwrap(),
            );
            let target = if dx < 0.0 {
                Pos2::new(ra.min.x + 2.0, ra.center().y)
            } else if dx > 0.0 {
                Pos2::new(rb.max.x - 2.0, rb.center().y)
            } else {
                Pos2::new((ra.max.x + rb.min.x) / 2.0, ra.center().y)
            };
            drag(&mut h, &mut app, Kind::Button, target);
            assert_eq!(
                app.doc.get(row).unwrap().children.len(),
                3,
                "{label}: status \"{}\"",
                app.status
            );
        }
    }

    #[test]
    fn a_quick_drag_still_drops() {
        let mut app = App::blank();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);
        flick(&mut h, &mut app, Kind::Horizontal, Pos2::new(500.0, 200.0));
        assert_eq!(app.doc.root.children.len(), 1, "status: {}", app.status);
    }

    #[test]
    fn building_a_row_of_three_buttons_by_dragging() {
        let mut app = App::blank();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);

        drag(&mut h, &mut app, Kind::Horizontal, Pos2::new(500.0, 200.0));
        assert_eq!(app.doc.root.children.len(), 1, "row added: {}", app.status);
        let row = app.doc.root.children[0].id;

        for n in 1..=3 {
            h.frame(&mut app, vec![]);
            let rect = app.design.rect_of(row).expect("row drawn");
            // Aim at the empty end of the row, beside its buttons: the miss that was reported.
            let beside = Pos2::new(rect.max.x - 10.0, rect.center().y);
            drag(&mut h, &mut app, Kind::Button, beside);
            assert_eq!(
                app.doc.get(row).unwrap().children.len(),
                n,
                "button {n}: status \"{}\", row at {rect:?}",
                app.status
            );
        }
    }

    /// Drags a widget of the document, from the pixel `from` to `to`.
    fn drag_from(h: &mut Harness, app: &mut App, from: Pos2, to: Pos2) {
        h.move_to(app, from);
        h.button(app, from, true);
        h.move_to(app, from + Vec2::new(0.0, 12.0));
        h.move_to(app, from + Vec2::new(0.0, 24.0));
        h.move_to(app, to);
        h.move_to(app, to + Vec2::new(1.0, 0.0));
        h.button(app, to + Vec2::new(1.0, 0.0), false);
        h.frame(app, vec![]);
    }

    #[test]
    fn dragging_a_widget_on_the_canvas_moves_it_into_a_layout() {
        let (mut app, row) = app_with_row();
        let root = app.doc.root.id;
        let label = app.doc.create(Kind::Label);
        let label_id = label.id;
        app.doc.insert(root, 0, label).unwrap();
        app.edits.baseline = app.doc.clone();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);

        let from = app.design.rect_of(label_id).unwrap().center();
        let row_rect = app.design.rect_of(row).unwrap();
        let to = Pos2::new(row_rect.max.x - 10.0, row_rect.center().y);
        drag_from(&mut h, &mut app, from, to);

        assert_eq!(
            app.doc.parent_of(label_id).map(|p| p.0),
            Some(row),
            "status: {}",
            app.status
        );
    }

    #[test]
    fn a_layout_cannot_be_dropped_into_itself() {
        let (mut app, row) = app_with_row();
        let first = app.doc.get(row).unwrap().children[0].id;
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);

        let from = app.design.rect_of(row).unwrap().left_top() + Vec2::new(3.0, 3.0);
        let to = app.design.rect_of(first).unwrap().center();
        // The press lands on the row's padding, so the row is what is dragged.
        drag_from(&mut h, &mut app, from, to);
        assert_eq!(app.doc.parent_of(row).map(|p| p.0), Some(app.doc.root.id));
        assert_eq!(app.doc.get(row).unwrap().children.len(), 2);
    }

    #[test]
    fn dropping_on_the_tree_adds_inside_a_layout() {
        // The tree's rows are somewhere in the left panel: find a place a Button dropped there
        // lands inside the row.
        let mut landed = false;
        for y in (60..790).step_by(3) {
            let (mut app, row) = app_with_row();
            let mut h = Harness::new();
            h.frame(&mut app, vec![]);
            h.frame(&mut app, vec![]);
            drag(&mut h, &mut app, Kind::Button, Pos2::new(60.0, y as f32));
            if app.doc.get(row).unwrap().children.len() == 3 {
                landed = true;
                break;
            }
        }
        assert!(landed, "no row of the tree took a Button into the layout");
    }

    /// Starts dragging a Button from the palette and moves to `over`, without letting go.
    fn hold_over(h: &mut Harness, app: &mut App, over: Pos2) {
        let from = palette_entry(Kind::Button);
        h.move_to(app, from);
        h.button(app, from, true);
        h.move_to(app, from + Vec2::new(30.0, 0.0));
        h.move_to(app, from + Vec2::new(60.0, 0.0));
        h.move_to(app, over);
        h.move_to(app, over + Vec2::new(1.0, 0.0));
    }

    #[test]
    fn hovering_the_canvas_gives_the_list_the_same_target() {
        let (mut app, row) = app_with_row();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);
        let rect = app.design.rect_of(row).unwrap();
        hold_over(
            &mut h,
            &mut app,
            Pos2::new(rect.max.x - 10.0, rect.center().y),
        );
        // One more frame, as the list sees the canvas's answer a frame late.
        h.frame(&mut app, vec![]);
        let hint = app.drag.prev_hint.expect("the canvas found a target");
        assert_eq!((hint.parent, hint.index, hint.from), (row, 2, View::Canvas));
    }

    #[test]
    fn hovering_the_list_gives_the_canvas_the_same_target() {
        // Hold a Button over each place in the left panel until one means "into the row".
        let mut found = false;
        for y in (60..790).step_by(3) {
            let (mut app, row) = app_with_row();
            let mut h = Harness::new();
            h.frame(&mut app, vec![]);
            h.frame(&mut app, vec![]);
            hold_over(&mut h, &mut app, Pos2::new(60.0, y as f32));
            if let Some(hint) = app.drag.hint
                && hint.from == View::Tree
                && hint.parent == row
            {
                found = true;
                break;
            }
        }
        assert!(found, "no row of the list meant a place inside the layout");
    }

    #[test]
    fn the_target_goes_away_when_nothing_is_dragged() {
        let (mut app, _) = app_with_row();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        h.move_to(&mut app, Pos2::new(600.0, 300.0));
        h.frame(&mut app, vec![]);
        assert!(app.drag.hint.is_none() && app.drag.prev_hint.is_none());
    }

    #[test]
    fn buttons_dragged_into_a_grid_fill_it_in_order() {
        let mut app = App::blank();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);
        drag(&mut h, &mut app, Kind::Grid, Pos2::new(500.0, 200.0));
        let grid = app.doc.root.children[0].id;

        for n in 1..=3 {
            h.frame(&mut app, vec![]);
            let rect = app.design.rect_of(grid).expect("grid drawn");
            // The empty end of the grid's last row.
            drag(
                &mut h,
                &mut app,
                Kind::Button,
                Pos2::new(rect.max.x - 8.0, rect.max.y - 8.0),
            );
            assert_eq!(
                app.doc.get(grid).unwrap().children.len(),
                n,
                "button {n}: {}",
                app.status
            );
        }
        // Two columns: the third button starts the second row, below the first.
        let kids: Vec<_> = app
            .doc
            .get(grid)
            .unwrap()
            .children
            .iter()
            .map(|c| c.id)
            .collect();
        h.frame(&mut app, vec![]);
        let (first, third) = (
            app.design.rect_of(kids[0]).unwrap(),
            app.design.rect_of(kids[2]).unwrap(),
        );
        assert!(third.min.y > first.max.y - 1.0 && (third.min.x - first.min.x).abs() < 2.0);
    }

    #[test]
    fn a_collapsing_header_stays_open_on_the_canvas() {
        let mut app = App::blank();
        let root = app.doc.root.id;
        let section = app.doc.create(Kind::Collapsing);
        let section_id = section.id;
        // Even one that starts closed in the finished UI.
        let mut section = section;
        if let angland_model::Widget::Collapsing { open, .. } = &mut section.widget {
            *open = false;
        }
        app.doc.insert(root, 0, section).unwrap();
        let inner = app.doc.create(Kind::Label);
        let inner_id = inner.id;
        app.doc.insert(section_id, 0, inner).unwrap();
        app.edits.baseline = app.doc.clone();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);
        let inner_rect = app.design.rect_of(inner_id).expect("drawn");
        assert!(inner_rect.is_positive(), "the header's contents are shown");
    }

    #[test]
    fn importing_a_font_keeps_it_in_the_theme_and_it_can_be_undone() {
        let mut app = App::blank();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        let (_, bytes) = angland_runtime::bundled_fonts()[1];
        app.add_font("MyFont-Regular.ttf", bytes.to_vec());
        assert_eq!(app.doc.theme.fonts.len(), 1, "status: {}", app.status);
        // Named after what is inside the file.
        assert!(
            app.doc.theme.fonts[0].name.starts_with("JetBrains"),
            "{}",
            app.doc.theme.fonts[0].name
        );
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);
        assert!(app.source.dirty);
        app.undo();
        assert!(app.doc.theme.fonts.is_empty(), "undo takes it out again");
    }

    #[test]
    fn a_file_that_is_not_a_font_is_refused_with_a_reason() {
        let mut app = App::blank();
        app.add_font("notes.ttf", b"just some text".to_vec());
        assert!(app.doc.theme.fonts.is_empty());
        assert!(
            app.status.contains("notes.ttf") && app.status.contains("not a font"),
            "{}",
            app.status
        );
    }

    #[test]
    fn the_theme_reaches_the_canvas_and_not_the_designer() {
        let mut app = App::blank();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        let designer_before = h.ctx.global_style().visuals.dark_mode;
        app.doc.theme.base = angland_model::Base::Light;
        app.doc.theme.rounding = 18.0;
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);
        // The program around the canvas keeps its own look.
        assert_eq!(h.ctx.global_style().visuals.dark_mode, designer_before);
        assert!(
            app.source.dirty,
            "a theme change is a change to the document"
        );
        app.undo();
        assert_eq!(app.doc.theme, angland_model::Theme::default());
    }

    #[test]
    fn the_theme_pane_and_the_properties_pane_both_draw() {
        // Each of them in front, by making it the tab shown in its group.
        for pane in [crate::dock::Pane::Properties, crate::dock::Pane::Theme] {
            let (mut app, row) = app_with_row();
            app.selected = Some(row);
            let at = app.dock.find_tab(&pane).expect("in the layout");
            app.dock.set_active_tab(at).expect("a tab that is there");
            let mut h = Harness::new();
            for _ in 0..3 {
                h.frame(&mut app, vec![]);
            }
        }
    }

    #[test]
    fn new_and_open_ask_first_when_there_are_unsaved_changes_and_cancel_keeps_them() {
        let (mut app, _) = app_with_row();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        app.source.dirty = true;
        let kids = app.doc.root.children.len();
        app.request(&h.ctx, Leave::New);
        assert_eq!(app.source.ask, Some(Leave::New));
        assert_eq!(app.doc.root.children.len(), kids, "nothing is lost yet");
        // The question stays up, frame after frame, until it is answered.
        h.frame(&mut app, vec![]);
        h.frame(&mut app, vec![]);
        assert_eq!(app.source.ask, Some(Leave::New));
        // Escape is Cancel.
        h.frame(&mut app, vec![key(egui::Key::Escape)]);
        assert_eq!(app.source.ask, None);
        assert_eq!(app.doc.root.children.len(), kids);
        assert!(app.source.dirty);
    }

    fn key(k: egui::Key) -> Event {
        Event::Key {
            key: k,
            physical_key: Some(k),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn nothing_is_asked_when_nothing_is_unsaved() {
        let (mut app, _) = app_with_row();
        let h = Harness::new();
        assert!(!app.source.dirty);
        app.request(&h.ctx, Leave::New);
        assert_eq!(app.source.ask, None);
        assert!(
            app.doc.root.children.is_empty(),
            "went straight to a new document"
        );
    }

    #[test]
    fn dont_save_goes_on_and_forgets_the_changes() {
        let (mut app, _) = app_with_row();
        let h = Harness::new();
        app.source.dirty = true;
        app.request(&h.ctx, Leave::New);
        app.leave(&h.ctx, Leave::New);
        assert_eq!(app.source.ask, None);
        assert!(app.doc.root.children.is_empty());
        assert!(!app.source.dirty);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn save_then_go_on_waits_for_the_save_and_a_cancelled_save_stays_put() {
        let (mut app, _) = app_with_row();
        let mut h = Harness::new();
        let path = std::env::temp_dir().join(format!("angland-test-{}.frx", std::process::id()));
        app.source.path = Some(path.clone());
        app.source.name = Some("t.frx".into());
        app.source.dirty = true;
        app.request(&h.ctx, Leave::New);
        // What the Save button does, without a click to aim.
        app.source.ask = None;
        app.source.after_save = Some(Leave::New);
        app.save(&h.ctx);
        h.frames_until(&mut app, |a| a.doc.root.children.is_empty());
        assert!(path.exists(), "the file was written");
        let _ = std::fs::remove_file(&path);
        assert!(!app.source.dirty);
        assert!(
            app.doc.root.children.is_empty(),
            "then it went on to the new document"
        );

        // A save dialog that is closed without saving leaves things as they were.
        let (mut app, _) = app_with_row();
        app.source.dirty = true;
        app.source.after_save = Some(Leave::New);
        app.files
            .tx_for_tests()
            .send(crate::files::Event::SaveCancelled)
            .unwrap();
        h.frame(&mut app, vec![]);
        assert_eq!(app.source.after_save, None);
        assert!(app.source.dirty && !app.doc.root.children.is_empty());
    }

    #[test]
    fn the_document_is_compared_only_after_something_could_have_changed_it() {
        let mut app = App::blank();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        assert!(!app.source.dirty);
        let seen = app.edits.checked;
        h.frame(&mut app, vec![]);
        assert_eq!(
            app.edits.checked, seen,
            "nothing borrowed it, so nothing was looked at"
        );
        // A mutable borrow that changes nothing (the inspector's) is looked at, and is not a change.
        let root = app.doc.root.id;
        let _ = app.doc.get_mut(root);
        h.frame(&mut app, vec![]);
        assert!(app.edits.checked > seen);
        assert!(!app.source.dirty, "same document, so not changed");
        // A real change is found.
        app.add_widget(Kind::Button);
        h.frame(&mut app, vec![]);
        assert!(app.source.dirty);
    }

    #[test]
    fn a_problem_stays_in_view_after_the_status_moves_on_and_then_goes() {
        let mut app = App::blank();
        let mut h = Harness::new();
        app.problem("Could not save t.frx: disk full".into());
        h.frame(&mut app, vec![]);
        app.add_widget(Kind::Button);
        h.frame(&mut app, vec![]);
        assert!(app.status.starts_with("Added"), "{}", app.status);
        assert!(
            app.problem
                .as_ref()
                .is_some_and(|p| p.text.contains("disk full")),
            "the failure is not hidden by the next message"
        );
        h.time += PROBLEM_SECONDS + 1.0;
        h.frame(&mut app, vec![]);
        assert!(app.problem.is_none(), "it goes after a while");
    }

    #[test]
    fn a_save_that_finishes_after_more_edits_leaves_the_document_unsaved() {
        let (mut app, _) = app_with_row();
        let mut h = Harness::new();
        app.source.dirty = true;
        // A save is asked for, and the dialog is still open when another edit is made.
        app.source.saving = Some(app.doc.clone());
        app.source.after_save = Some(Leave::New);
        app.add_widget(Kind::Button);
        h.frame(&mut app, vec![]);
        app.files
            .tx_for_tests()
            .send(crate::files::Event::Saved {
                name: "t.frx".into(),
                path: None,
            })
            .unwrap();
        h.frame(&mut app, vec![]);
        assert!(app.source.dirty, "the new widget is not in the file");
        assert_eq!(
            app.source.after_save, None,
            "so it does not go on to lose it"
        );
        assert!(!app.doc.root.children.is_empty());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_window_s_close_button_is_held_back_while_changes_are_unsaved() {
        let (mut app, _) = app_with_row();
        let mut h = Harness::new();
        h.frame(&mut app, vec![]);
        app.source.dirty = true;
        let close = |h: &mut Harness, app: &mut App| {
            h.time += 0.05;
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
                time: Some(h.time),
                ..Default::default()
            };
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .events
                .push(egui::ViewportEvent::Close);
            let mut out = h.ctx.run_ui(input, |ui| app.show(ui));
            out.textures_delta.clear();
            out.viewport_output
                .get(&egui::ViewportId::ROOT)
                .is_some_and(|v| v.commands.contains(&egui::ViewportCommand::CancelClose))
        };
        assert!(close(&mut h, &mut app), "the close was cancelled");
        assert_eq!(app.source.ask, Some(Leave::Quit));

        // Once the changes are gone there is nothing to ask, and the window may close.
        app.source.ask = None;
        app.source.dirty = false;
        assert!(!close(&mut h, &mut app));
        assert_eq!(app.source.ask, None);
    }

    #[test]
    fn the_code_view_shows_the_design_as_rust_and_follows_edits() {
        let (mut app, _) = app_with_row();
        let at = app
            .dock
            .find_tab(&crate::dock::Pane::Code)
            .expect("in the layout");
        app.dock.set_active_tab(at).expect("a tab that is there");
        let mut h = Harness::new();
        for _ in 0..3 {
            h.frame(&mut app, vec![]);
        }
        let first = app.code.as_ref().expect("made").1.code.clone();
        assert!(first.starts_with(angland_codegen::MARK));
        assert!(
            first.contains("ui.button("),
            "the buttons of the row are in it"
        );
        // Unchanged, it is not made again; changed, it is.
        h.frame(&mut app, vec![]);
        app.add_widget(Kind::Checkbox);
        h.frame(&mut app, vec![]);
        let second = &app.code.as_ref().unwrap().1.code;
        assert_ne!(*second, first);
        assert!(second.contains("ui.checkbox("));
    }

    #[test]
    fn copy_as_rust_puts_the_code_on_the_clipboard() {
        let (mut app, _) = app_with_row();
        let ctx = egui::Context::default();
        app.copy_code(&ctx);
        // `copy_text` is a command that comes out with the next frame.
        let mut out = ctx.run_ui(RawInput::default(), |_| {});
        out.textures_delta.clear();
        let copied = out.platform_output.commands.iter().find_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        });
        let text = copied.expect("something was copied");
        assert!(text.starts_with(angland_codegen::MARK));
        assert!(app.status.contains("Copied"));
    }

    #[test]
    fn every_tab_of_the_about_window_draws_and_escape_closes_it() {
        let mut h = Harness::new();
        let mut app = App::blank();
        app.show_about = true;
        for tab in 0..4 {
            app.about.tab = tab;
            h.frame(&mut app, vec![]);
            h.frame(&mut app, vec![]);
            assert!(app.show_about, "tab {tab}");
        }
        let escape = Event::Key {
            key: Key::Escape,
            physical_key: Some(Key::Escape),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        h.frame(&mut app, vec![escape]);
        assert!(!app.show_about);
    }

    #[test]
    fn f1_opens_the_guide_from_anywhere_and_every_section_can_be_reached() {
        let mut h = Harness::new();
        let mut app = App::blank();
        assert!(!app.guide.open);
        let f1 = Event::Key {
            key: Key::F1,
            physical_key: Some(Key::F1),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        h.frame(&mut app, vec![f1]);
        assert!(app.guide.open);
        for section in 0..crate::guide::Guide::sections() {
            app.guide.go_to(section);
            h.frame(&mut app, vec![]);
            h.frame(&mut app, vec![]);
            assert!(app.guide.open, "section {section}");
        }
    }

    // ----- Updating (desktop only) -----

    /// A downloaded update in a folder of its own, as the check window hands it over.
    #[cfg(not(target_arch = "wasm32"))]
    fn ready_update(tag: &str) -> crate::updates::Ready {
        let folder =
            std::env::temp_dir().join(format!("angland-update-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir(&folder).unwrap();
        let installer = folder.join("Angland-9.0.0-x64.msi");
        std::fs::write(&installer, b"installer").unwrap();
        crate::updates::Ready {
            version: "9.0.0".into(),
            folder,
            installer,
            sha256: "0".repeat(64),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn an_update_waits_for_unsaved_work_and_is_given_up_if_the_user_cancels() {
        let mut h = Harness::new();
        let mut app = App::blank();
        app.updater = crate::updates::Setup {
            others: || Ok(false),
            launch: |_, _| panic!("the helper was started"),
            ..crate::updates::Setup::default()
        };
        app.source.dirty = true;
        let ready = ready_update("cancel");
        let folder = ready.folder.clone();
        app.update_ready = Some(ready);
        app.request(&h.ctx, Leave::Update);
        assert_eq!(app.source.ask, Some(Leave::Update));
        h.frame(&mut app, vec![]);
        assert!(app.update_ready.is_some(), "still wanted while asked");
        // "Cancel".
        app.source.ask = None;
        h.frame(&mut app, vec![]);
        assert!(app.update_ready.is_none());
        assert!(!folder.exists(), "the download is deleted");
        assert!(!app.source.may_close);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn an_update_with_nothing_unsaved_starts_the_helper_and_closes_the_program() {
        static LAUNCHED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let h = Harness::new();
        let mut app = App::blank();
        app.updater = crate::updates::Setup {
            others: || Ok(false),
            launch: |helper, job| {
                assert!(helper.is_file() && job.is_file());
                LAUNCHED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            },
            ..crate::updates::Setup::default()
        };
        app.source.path = Some(std::path::PathBuf::from("Form.frx"));
        let ready = ready_update("start");
        let folder = ready.folder.clone();
        app.update_ready = Some(ready.clone());
        app.request(&h.ctx, Leave::Update);
        assert_eq!(LAUNCHED.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(app.source.may_close && app.update_ready.is_none());
        // The job names the file to open again.
        let job: serde_json::Value =
            serde_json::from_slice(&std::fs::read(folder.join("job.json")).unwrap()).unwrap();
        assert_eq!(job["session"], "Form.frx");
        assert_eq!(job["version"], "9.0.0");
        crate::updates::discard(&ready);
        assert!(!folder.exists());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn an_update_waits_while_another_copy_of_the_program_is_running() {
        let mut h = Harness::new();
        let mut app = App::blank();
        app.updater = crate::updates::Setup {
            others: || Ok(true),
            launch: |_, _| panic!("the helper was started"),
            ..crate::updates::Setup::default()
        };
        let ready = ready_update("others");
        let folder = ready.folder.clone();
        app.update_ready = Some(ready);
        app.request(&h.ctx, Leave::Update);
        assert!(app.update_blocked && app.update_ready.is_some());
        h.frame(&mut app, vec![]);
        // Nothing else can be done meanwhile.
        assert!(app.updating());
        app.cancel_update();
        assert!(!app.update_blocked && !folder.exists());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn what_the_helper_reports_is_told_to_the_user() {
        let dir = std::env::temp_dir().join(format!("angland-report-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        let report = |outcome: serde_json::Value| {
            let file = dir.join("report.json");
            let text = serde_json::json!({
                "version": "9.0.0", "outcome": outcome,
                "log": dir.join("install.log"), "session": null,
            });
            std::fs::write(&file, text.to_string()).unwrap();
            file
        };
        let mut app = App::blank();
        app.after_update(&report(serde_json::json!("Installed")));
        assert!(app.problem.is_none() && app.status.contains("Updated to Angland 9.0.0"));
        app.after_update(&report(serde_json::json!("Cancelled")));
        assert!(
            app.problem
                .as_ref()
                .is_some_and(|p| p.text.contains("not installed"))
        );
        app.problem = None;
        app.after_update(&report(serde_json::json!({"Failed": "error 1603"})));
        let said = app
            .problem
            .as_ref()
            .map(|p| p.text.clone())
            .unwrap_or_default();
        assert!(
            said.contains("failed") && said.contains("error 1603"),
            "{said}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
