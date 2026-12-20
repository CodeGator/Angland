//! Components in the designer: making one from widgets, using it from the palette, filling in a
//! use's inputs, and editing a component's own tree on the canvas.

use angland_model::{
    Component, ComponentId, Document, Node, NodeId, Param, ParamKind, Widget, is_param_name,
};
use egui::{Button, ComboBox, RichText, Ui};

use crate::app::{App, Payload};

/// A component's name and inputs as they are being typed: only put in the document by Apply, since
/// a half-typed name is not a valid one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ComponentDraft {
    id: ComponentId,
    name: String,
    params: Vec<Param>,
}

impl ComponentDraft {
    fn of(c: &Component) -> Self {
        Self {
            id: c.id,
            name: c.name.clone(),
            params: c.params.clone(),
        }
    }

    /// Whether the draft is not what the component is.
    fn differs_from(&self, c: &Component) -> bool {
        self.name != c.name || self.params != c.params
    }
}

impl App {
    /// The top layout of what the canvas shows: the design's, or the component's being edited.
    pub(crate) fn top(&self) -> &Node {
        self.editing
            .and_then(|c| self.doc.component(c))
            .map_or(&self.doc.root, |c| &c.root)
    }

    /// The id of [`App::top`].
    pub(crate) fn top_id(&self) -> NodeId {
        self.top().id
    }

    /// Shows the component's own tree on the canvas, to change it.
    pub(crate) fn edit_component(&mut self, id: ComponentId) {
        let Some((name, from)) = self
            .doc
            .component(id)
            .map(|c| (c.name.clone(), c.from.clone()))
        else {
            return;
        };
        if let Some(file) = from {
            self.problem(format!(
                "{name} comes from {file}: open that file to change it."
            ));
            return;
        }
        self.editing = Some(id);
        self.draft = None;
        self.select_only(None);
        self.design = angland_runtime::State::default();
        self.status = format!("Editing the component {name}. Every use of it changes with it.");
    }

    /// Goes back to the design.
    pub(crate) fn leave_component(&mut self) {
        if self.editing.take().is_some() {
            self.draft = None;
            self.select_only(None);
            self.design = angland_runtime::State::default();
            self.status = "Back to the design.".into();
        }
    }

    /// Leaves a component that is gone (undone away, or deleted).
    pub(crate) fn check_editing(&mut self) {
        if let Some(id) = self.editing
            && self.doc.component(id).is_none()
        {
            self.editing = None;
            self.draft = None;
            self.select_only(None);
            self.design = angland_runtime::State::default();
        }
    }

    /// The component the selected widget is a use of.
    pub(crate) fn selected_use(&self) -> Option<ComponentId> {
        let node = self.selected.and_then(|id| self.doc.get(id))?;
        match node.widget {
            Widget::Use { component, .. } => Some(component),
            _ => None,
        }
    }

    /// Puts a use of `component` where a click on the palette means.
    pub(crate) fn add_use(&mut self, component: ComponentId) {
        let (parent, index) = self.insertion_point();
        self.add_use_at(component, parent, index);
    }

    /// Puts a use of `component` inside `parent` at `index`, and selects it.
    pub(crate) fn add_use_at(&mut self, component: ComponentId, parent: NodeId, index: usize) {
        let Some(node) = self.doc.create_use(component) else {
            self.problem("That component is not there.".into());
            return;
        };
        let id = node.id;
        let name = self
            .doc
            .component(component)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        match self.doc.insert(parent, index, node) {
            Ok(()) => {
                self.select_only(Some(id));
                self.status = format!("Added a use of {name}.");
            }
            Err(e) => self.problem(format!("Could not add {name}: {e}")),
        }
    }

    /// Reads the files a design that was just opened imports components from. Only a design
    /// opened from a file on disk can: the browser has no files.
    pub(crate) fn read_imports(&mut self, doc: &mut Document, path: Option<&std::path::Path>) {
        if doc.imports().is_empty() {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = path {
            for problem in doc.resolve_imports_beside(path) {
                self.problem(problem);
            }
            return;
        }
        let _ = path;
        self.problem(
            "This design uses components from other files, which can't be read here, so they are \
             drawn as notes. Open it in the desktop program."
                .into(),
        );
    }

    /// Brings the components of a design file into this one.
    pub(crate) fn import_file(
        &mut self,
        file_name: &str,
        path: Option<&std::path::Path>,
        text: &str,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        let Some(here) = self.source.path.clone() else {
            self.problem("Save this design first: an import is named by where the file is.".into());
            return;
        };
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (file_name, path, text);
            self.problem("Importing needs the desktop program: the browser has no files.".into());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = path else {
                self.problem(format!("{file_name} has no place on disk to import from."));
                return;
            };
            let other = match Document::from_ron(text) {
                Ok(d) => d,
                Err(e) => {
                    self.problem(format!("Could not read {file_name}: {e}"));
                    return;
                }
            };
            let named = relative_path(here.parent().unwrap_or(std::path::Path::new("")), path);
            match self.doc.add_import(&named, &other, &[]) {
                Ok(n) => self.status = format!("Imported {n} component(s) from {named}."),
                Err(e) => self.problem(format!("Could not import {file_name}: {e}")),
            }
        }
    }

    /// The window that lists the files this design imports components from.
    pub(crate) fn imports_window(&mut self, ctx: &egui::Context) {
        if !self.show_imports {
            return;
        }
        let mut open = true;
        let (mut add, mut reload, mut remove) = (false, false, None);
        egui::Window::new("Imported files")
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(
                    "Components made in other design files. They can be used here but only \
                     changed in their own file, which is read again when this one is opened.",
                );
                for import in self.doc.imports() {
                    ui.horizontal(|ui| {
                        ui.label(&import.path);
                        ui.weak(format!("{} component(s)", import.components.len()));
                        if ui.button("Remove").clicked() {
                            remove = Some(import.path.clone());
                        }
                    });
                }
                if self.doc.imports().is_empty() {
                    ui.weak("None yet.");
                }
                ui.horizontal(|ui| {
                    add = ui.button("Add a file…").clicked();
                    reload = ui
                        .add_enabled(!self.doc.imports().is_empty(), Button::new("Read again"))
                        .clicked();
                });
            });
        if !open {
            self.show_imports = false;
        }
        if add {
            self.files.open_import(ctx);
        }
        if reload {
            let mut doc = (*self.doc).clone();
            let path = self.source_path();
            self.read_imports(&mut doc, path.as_deref());
            if doc != *self.doc {
                *self.doc = doc;
            }
            self.status = "Read the imported files again.".into();
        }
        if let Some(path) = remove {
            match self.doc.remove_import(&path) {
                Ok(()) => self.status = format!("Stopped importing {path}."),
                Err(e) => self.problem(format!("Could not stop importing {path}: {e}")),
            }
        }
    }

    /// Where the design came from, where there is such a thing.
    fn source_path(&self) -> Option<std::path::PathBuf> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.source.path.clone()
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    }

    /// Asks for a name, then makes a component of the selected widgets.
    pub(crate) fn start_make_component(&mut self) {
        let n = self.doc.components().len() + 1;
        self.naming = Some(format!("Component{n}"));
    }

    /// The window that asks for the new component's name.
    pub(crate) fn make_component_window(&mut self, ctx: &egui::Context) {
        let Some(mut name) = self.naming.take() else {
            return;
        };
        let mut open = true;
        let mut make = false;
        let mut cancel = false;
        egui::Window::new("Make component")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(
                    "The selected widgets become a component, and are replaced by a use of it.",
                );
                let response = ui.text_edit_singleline(&mut name);
                if !response.has_focus() && !response.lost_focus() {
                    response.request_focus();
                }
                let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!name.trim().is_empty(), Button::new("Make"))
                        .clicked()
                        || (enter && !name.trim().is_empty())
                    {
                        make = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if cancel || !open {
            return;
        }
        if make {
            let ids = self.selection();
            match self.doc.make_component(&ids, &name) {
                Ok((_, use_id)) => {
                    self.select_only(Some(use_id));
                    self.status = format!("Made the component {}.", name.trim());
                    return;
                }
                Err(e) => {
                    let text = format!("Could not make a component: {e}");
                    match ids.first() {
                        Some(first) => self.problem_with(text, *first),
                        None => self.problem(text),
                    }
                }
            }
        }
        self.naming = Some(name);
    }

    /// The palette's list of the document's components.
    pub(crate) fn palette_components(
        &mut self,
        ui: &mut Ui,
        highlight: &crate::palette::Highlight,
    ) {
        ui.label(RichText::new("Components").weak().small());
        let list: Vec<(ComponentId, String)> = self
            .doc
            .components()
            .iter()
            .map(|c| {
                let name = match &c.from {
                    Some(file) => format!("{} ({file})", c.name),
                    None => c.name.clone(),
                };
                (c.id, name)
            })
            .collect();
        if list.is_empty() {
            ui.weak("None yet: select widgets, then Edit > Make component.");
        }
        ui.horizontal_wrapped(|ui| {
            for (id, name) in list {
                let response = ui
                    .add(
                        Button::selectable(
                            highlight.components.contains(&id),
                            format!("{} {name}", crate::icons::of(angland_model::Kind::Use)),
                        )
                        .sense(egui::Sense::click_and_drag()),
                    )
                    .on_hover_text(
                        "Click to add a use, or drag onto the canvas or the widget list.\nRight-click to edit the component.",
                    );
                if highlight.scroll
                    && highlight.primary_component == Some(id)
                    && !ui.clip_rect().contains_rect(response.rect)
                {
                    response.scroll_to_me(Some(egui::Align::Center));
                }
                if response.drag_started() {
                    egui::DragAndDrop::set_payload(ui.ctx(), Payload::Use(id));
                }
                if response.clicked() {
                    self.add_use(id);
                }
                response.context_menu(|ui| {
                    if ui.button("Edit component").clicked() {
                        self.edit_component(id);
                        ui.close();
                    }
                });
            }
        });
    }

    /// What a selected use of a component asks: a value for each input.
    pub(crate) fn use_inspector_ui(&mut self, ui: &mut Ui, id: NodeId) {
        let Some(node) = self.doc.get(id) else {
            return;
        };
        let Widget::Use { component, args } = &node.widget else {
            return;
        };
        let component = *component;
        let args = args.clone();
        let Some(c) = self.doc.component(component) else {
            ui.colored_label(ui.visuals().error_fg_color, "The component is not there.");
            return;
        };
        let name = c.name.clone();
        let params = c.params.clone();
        let mut edited: Option<(String, String)> = None;
        ui.horizontal(|ui| {
            ui.strong(format!("Use of {name}"));
            if ui.button("Edit component").clicked() {
                edited = Some((String::new(), String::new()));
            }
        });
        if params.is_empty() {
            ui.weak("This component has no inputs. Add them while editing it.");
        }
        egui::Grid::new("use-args")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                for p in &params {
                    let given = args.iter().find(|a| a.param == p.name);
                    let mut value = match (given, p.kind) {
                        (Some(a), _) => a.value.clone(),
                        (None, ParamKind::Text) => p.default.clone(),
                        (None, ParamKind::Slot) => String::new(),
                    };
                    ui.label(&p.name).on_hover_text(match p.kind {
                        ParamKind::Text => "A text, put where the component says it in braces",
                        ParamKind::Slot => "The field of your program's data this use stands for",
                    });
                    let response = ui.text_edit_singleline(&mut value);
                    if response.changed() {
                        edited = Some((p.name.clone(), value));
                    }
                    ui.end_row();
                }
            });
        match edited {
            Some((param, _)) if param.is_empty() => self.edit_component(component),
            Some((param, value)) => {
                if let Some(Widget::Use { args, .. }) = self.doc.get_mut(id).map(|n| &mut n.widget)
                {
                    match args.iter_mut().find(|a| a.param == param) {
                        Some(a) => a.value = value,
                        None => args.push(angland_model::Arg { param, value }),
                    }
                }
            }
            None => {}
        }
    }

    /// Above the canvas while a component is edited: its name, inputs, and the way back.
    pub(crate) fn component_banner(&mut self, ui: &mut Ui) {
        let Some(id) = self.editing else {
            return;
        };
        let Some(component) = self.doc.component(id) else {
            return;
        };
        if self.draft.as_ref().is_none_or(|d| d.id != id) {
            self.draft = Some(ComponentDraft::of(component));
        }
        let uses = self.doc.uses_of(id).len();
        let changed = self
            .draft
            .as_ref()
            .is_some_and(|d| d.differs_from(component));
        let mut done = false;
        let mut apply = false;
        let mut delete = false;
        if let Some(draft) = self.draft.as_mut() {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.strong("Editing component");
                    ui.text_edit_singleline(&mut draft.name);
                    ui.label(match uses {
                        0 => "not used yet".to_owned(),
                        1 => "used once".to_owned(),
                        n => format!("used {n} times"),
                    });
                    if ui.button("Done").on_hover_text("Back to the design").clicked() {
                        done = true;
                    }
                });
                egui::CollapsingHeader::new(format!("Inputs ({})", draft.params.len()))
                    .id_salt("component-inputs")
                    .show(ui, |ui| {
                        ui.weak(
                            "A text is put where a widget's text says its name in braces, like {title}. A data slot is a name widgets bind to; each use says which field it stands for.",
                        );
                        let mut remove = None;
                        for (i, p) in draft.params.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(110.0));
                                ComboBox::from_id_salt(("param-kind", i))
                                    .selected_text(match p.kind {
                                        ParamKind::Text => "Text",
                                        ParamKind::Slot => "Data slot",
                                    })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut p.kind, ParamKind::Text, "Text");
                                        ui.selectable_value(&mut p.kind, ParamKind::Slot, "Data slot");
                                    });
                                if p.kind == ParamKind::Text {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut p.default)
                                            .hint_text("starts as")
                                            .desired_width(110.0),
                                    );
                                }
                                if !is_param_name(&p.name) {
                                    ui.colored_label(ui.visuals().warn_fg_color, "not a Rust name");
                                }
                                if ui.small_button("×").on_hover_text("Remove the input").clicked() {
                                    remove = Some(i);
                                }
                            });
                        }
                        if let Some(i) = remove {
                            draft.params.remove(i);
                        }
                        if ui.button("Add input").clicked() {
                            let n = draft.params.len() + 1;
                            draft.params.push(Param {
                                name: format!("input{n}"),
                                kind: ParamKind::Text,
                                default: String::new(),
                            });
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.add_enabled(changed, Button::new("Apply name and inputs")).clicked() {
                        apply = true;
                    }
                    if ui
                        .add_enabled(uses == 0, Button::new("Delete component"))
                        .on_disabled_hover_text("Still used: remove its uses first")
                        .clicked()
                    {
                        delete = true;
                    }
                });
            });
        }
        if apply {
            self.apply_draft(id);
        }
        if delete {
            match self.doc.remove_component(id) {
                Ok(c) => {
                    self.editing = None;
                    self.draft = None;
                    self.select_only(None);
                    self.design = angland_runtime::State::default();
                    self.status = format!("Deleted the component {}.", c.name);
                }
                Err(e) => self.problem(format!("Could not delete it: {e}")),
            }
        }
        if done {
            self.leave_component();
        }
    }

    /// Puts the draft's name and inputs in the component.
    pub(crate) fn apply_draft(&mut self, id: ComponentId) {
        let Some(draft) = self.draft.clone().filter(|d| d.id == id) else {
            return;
        };
        let result = self
            .doc
            .rename_component(id, &draft.name)
            .and_then(|()| self.doc.set_params(id, draft.params));
        match result {
            Ok(()) => {
                self.draft = None;
                self.status = "Changed the component.".into();
            }
            Err(e) => self.problem(format!("Could not change the component: {e}")),
        }
    }
}

/// How to get to `file` from the folder `dir`, with `/` between the parts, going up with `..` if
/// it is not inside it. A file on another drive is named in full.
#[cfg(not(target_arch = "wasm32"))]
fn relative_path(dir: &std::path::Path, file: &std::path::Path) -> String {
    use std::path::Component as Part;
    let (dir, file): (Vec<_>, Vec<_>) = (dir.components().collect(), file.components().collect());
    let same = dir.iter().zip(&file).take_while(|(a, b)| a == b).count();
    let named = if same == 0 {
        file.iter().collect::<std::path::PathBuf>()
    } else {
        let mut out = std::path::PathBuf::new();
        for _ in &dir[same..] {
            out.push(Part::ParentDir);
        }
        for part in &file[same..] {
            out.push(part);
        }
        out
    };
    named.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use angland_model::Kind;

    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn an_import_is_named_by_the_way_from_the_design_to_the_file() {
        use std::path::Path;
        let name = |d: &str, f: &str| super::relative_path(Path::new(d), Path::new(f));
        assert_eq!(name("/a/b", "/a/b/parts.frx"), "parts.frx");
        assert_eq!(name("/a/b", "/a/b/c/parts.frx"), "c/parts.frx");
        assert_eq!(name("/a/b", "/a/shared/parts.frx"), "../shared/parts.frx");
    }

    /// An app with a vertical layout of two labels, the second bound to `account.name`.
    fn app_with_labels() -> (App, Vec<NodeId>) {
        let mut app = App::blank();
        let root = app.doc.root.id;
        let mut ids = Vec::new();
        for i in 0..2 {
            let mut node = app.doc.create(Kind::Label);
            if i == 1
                && let Some(b) = node.widget.binding_mut()
            {
                *b = "account.name".into();
            }
            ids.push(node.id);
            app.doc.insert(root, i, node).unwrap();
        }
        (app, ids)
    }

    #[test]
    fn a_selection_becomes_a_component_that_can_be_edited_and_left() {
        let (mut app, ids) = app_with_labels();
        app.select_all_of(&ids);
        app.start_make_component();
        assert!(app.naming.is_some());
        let sel = app.selection();
        let (c, u) = app.doc.make_component(&sel, "Pair").unwrap();
        app.select_only(Some(u));
        assert_eq!(app.selected_use(), Some(c));
        assert_eq!(app.doc.root.children.len(), 1);

        app.edit_component(c);
        assert_eq!(app.top_id(), app.doc.component(c).unwrap().root.id);
        assert_ne!(app.top_id(), app.doc.root.id);
        app.leave_component();
        assert_eq!(app.top_id(), app.doc.root.id);
    }

    #[test]
    fn a_component_that_goes_away_is_left() {
        let (mut app, ids) = app_with_labels();
        let (c, _) = app.doc.make_component(&ids, "Pair").unwrap();
        app.edit_component(c);
        let before = app.doc.clone();
        // Undo-like: a document without the component.
        *app.doc = before;
        let uses = app.doc.uses_of(c);
        assert_eq!(uses.len(), 1);
        for u in uses {
            app.doc.remove(u);
        }
        app.doc.remove_component(c).unwrap();
        app.check_editing();
        assert!(app.editing.is_none());
        assert_eq!(app.top_id(), app.doc.root.id);
    }

    #[test]
    fn a_use_is_added_and_its_inputs_are_applied_from_the_draft() {
        let (mut app, ids) = app_with_labels();
        let (c, _) = app.doc.make_component(&ids, "Pair").unwrap();
        app.add_use(c);
        let added = app.selected.expect("the use is selected");
        assert!(matches!(
            app.doc.get(added).unwrap().widget,
            Widget::Use { component, .. } if component == c
        ));
        app.edit_component(c);
        app.draft = Some(ComponentDraft {
            id: c,
            name: "Duo".into(),
            params: vec![Param {
                name: "title".into(),
                kind: ParamKind::Text,
                default: "x".into(),
            }],
        });
        app.apply_draft(c);
        let c = app.doc.component(c).unwrap();
        assert_eq!((c.name.as_str(), c.params.len()), ("Duo", 1));
    }

    #[test]
    fn a_bad_input_name_is_refused_and_the_draft_kept() {
        let (mut app, ids) = app_with_labels();
        let (c, _) = app.doc.make_component(&ids, "Pair").unwrap();
        app.edit_component(c);
        app.draft = Some(ComponentDraft {
            id: c,
            name: "Pair".into(),
            params: vec![Param {
                name: "not a name".into(),
                kind: ParamKind::Text,
                default: String::new(),
            }],
        });
        app.apply_draft(c);
        assert!(app.problem.is_some());
        assert!(app.draft.is_some());
        assert!(app.doc.component(c).unwrap().params.is_empty());
    }
}
