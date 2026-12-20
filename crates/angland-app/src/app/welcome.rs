//! The welcome tour and Preferences: starting the tour on an example form, putting the user's own
//! work back when it ends, and the Preferences window. (The cards are drawn by `crate::tour`.)

use angland_model::{Document, Kind, Node, NodeId, Widget};
use angland_runtime::State;

use super::App;
use crate::session::{Edits, FileState};
use crate::tour::{Move, STEPS, Tour};

/// The user's own work, kept aside while the tour shows its example.
pub(super) struct Stash {
    doc: Document,
    edits: Edits,
    selected: Option<NodeId>,
    more: Vec<NodeId>,
    editing: Option<angland_model::ComponentId>,
    source: FileState,
    status: String,
    /// The panels as they were: the tour brings panes to the front.
    dock: egui_dock::DockState<crate::dock::Pane>,
}

/// A node of `kind` named `name`, with `widget` if one is given.
fn node(doc: &mut Document, kind: Kind, name: &str, widget: Option<Widget>) -> Node {
    let mut n = doc.create(kind);
    n.name = name.into();
    if let Some(w) = widget {
        n.widget = w;
    }
    n
}

/// The example form the tour shows: small, with nothing the checks would complain about.
pub(super) fn example_document() -> Document {
    let mut doc = Document::new();
    let heading = node(
        &mut doc,
        Kind::Label,
        "Heading",
        Some(Widget::Label {
            text: "Create an account".into(),
            role: angland_model::TextRole::Heading,
            look: angland_model::TextLook::default(),
        }),
    );
    let label = |doc: &mut Document, name: &str, text: &str| {
        node(
            doc,
            Kind::Label,
            name,
            Some(Widget::Label {
                text: text.into(),
                role: angland_model::TextRole::default(),
                look: angland_model::TextLook::default(),
            }),
        )
    };
    let edit = |doc: &mut Document, name: &str, binding: &str, hint: &str| {
        node(
            doc,
            Kind::TextEdit,
            name,
            Some(Widget::TextEdit {
                binding: binding.into(),
                hint: hint.into(),
                multiline: false,
            }),
        )
    };
    let mut grid = node(
        &mut doc,
        Kind::Grid,
        "Details",
        Some(Widget::Grid {
            columns: 2,
            striped: false,
            header: false,
            spacing: None,
        }),
    );
    grid.children = vec![
        label(&mut doc, "Name label", "Name"),
        edit(&mut doc, "Name box", "name", "Your name"),
        label(&mut doc, "Email label", "Email"),
        edit(&mut doc, "Email box", "email", "you@example.com"),
    ];
    let mut group = node(&mut doc, Kind::Group, "Account", None);
    group.children = vec![grid];
    let news = node(
        &mut doc,
        Kind::Checkbox,
        "News",
        Some(Widget::Checkbox {
            text: "Send me news".into(),
            binding: "news".into(),
        }),
    );
    let button = |doc: &mut Document, name: &str, text: &str, action: &str| {
        node(
            doc,
            Kind::Button,
            name,
            Some(Widget::Button {
                text: text.into(),
                action: action.into(),
                shortcut: String::new(),
            }),
        )
    };
    let mut buttons = node(&mut doc, Kind::Horizontal, "Buttons", None);
    buttons.children = vec![
        button(&mut doc, "Create", "Create", "create"),
        button(&mut doc, "Cancel", "Cancel", "cancel"),
    ];
    doc.root.children = vec![heading, group, news, buttons];
    doc
}

impl App {
    /// At start: shows the tour to someone who has not seen it.
    pub(crate) fn start_tour_if_new(&mut self) {
        if !self.settings.tour_seen {
            self.settings.tour_seen = true;
            self.begin_tour();
        }
    }

    /// Starts the tour: the user's own work is put aside and the example takes its place.
    pub(crate) fn begin_tour(&mut self) {
        if self.tour.is_some() {
            return;
        }
        let example = example_document();
        self.leave_component();
        let stash = Stash {
            doc: std::mem::replace(&mut *self.doc, example.clone()),
            edits: std::mem::replace(&mut self.edits, Edits::new(&example)),
            selected: self.selected.take(),
            more: std::mem::take(&mut self.more),
            editing: self.editing.take(),
            source: std::mem::take(&mut self.source),
            status: std::mem::take(&mut self.status),
            dock: self.dock.clone(),
        };
        self.stash = Some(stash);
        self.draft = None;
        self.code = None;
        self.design = State::default();
        self.preview = State::default();
        self.tour = Some(Tour::default());
    }

    /// Ends the tour and puts the user's own work back as it was.
    pub(crate) fn end_tour(&mut self) {
        if self.tour.take().is_none() {
            return;
        }
        if let Some(stash) = self.stash.take() {
            *self.doc = stash.doc;
            self.edits = stash.edits;
            self.selected = stash.selected;
            self.more = stash.more;
            self.editing = stash.editing;
            self.source = stash.source;
            self.status = stash.status;
            self.dock = stash.dock;
        }
        self.draft = None;
        self.code = None;
        self.design = State::default();
        self.preview = State::default();
    }

    /// Draws the tour, if there is one, and does what it was asked.
    pub(crate) fn show_tour(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.start_tour) {
            self.begin_tour();
        }
        let Some(tour) = &self.tour else {
            return;
        };
        let (step, last) = (tour.step, tour.last());
        match tour.show(ctx) {
            Move::Stay => {}
            Move::Back => self.go_to_tour_step(step.saturating_sub(1)),
            Move::Next if last => self.end_tour(),
            Move::Next => self.go_to_tour_step(step + 1),
            Move::Finish => self.end_tour(),
        }
        ctx.request_repaint();
    }

    fn go_to_tour_step(&mut self, k: usize) {
        let Some(tour) = &mut self.tour else {
            return;
        };
        tour.step = k.min(STEPS.len() - 1);
        let step = &STEPS[tour.step];
        // The part the card is about is shown: brought to the front if it is a tab behind
        // another, opened if it was closed (the layout is put back when the tour ends).
        if let Some(pane) = step.spot.and_then(crate::tour::Spot::pane) {
            match self.dock.find_tab(&pane) {
                Some(at) => {
                    let _ = self.dock.set_active_tab(at);
                }
                None => crate::dock::toggle(&mut self.dock, pane),
            }
        }
        let wanted = step.select;
        let mut found = None;
        self.doc.walk(|n| {
            if Some(n.name.as_str()) == wanted {
                found = Some(n.id);
            }
        });
        self.select_only(found);
    }

    /// File > Preferences.
    pub(crate) fn preferences_window(&mut self, ctx: &egui::Context) {
        if !self.show_preferences {
            return;
        }
        let mut open = true;
        let mut start = false;
        egui::Window::new("Preferences")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.heading("Welcome tour");
                let mut at_start = !self.settings.tour_seen;
                if ui
                    .checkbox(&mut at_start, "Show the tour when Angland starts")
                    .changed()
                {
                    self.settings.tour_seen = !at_start;
                }
                if ui.button("Start the tour now").clicked() {
                    start = true;
                }
            });
        if start {
            open = false;
            self.start_tour = true;
        }
        self.show_preferences = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_form_has_what_the_tour_points_at_and_nothing_to_warn_about() {
        let doc = example_document();
        let mut names = Vec::new();
        doc.walk(|n| names.push(n.name.clone()));
        for step in &STEPS {
            if let Some(name) = step.select {
                assert!(names.iter().any(|n| n == name), "{name}");
            }
        }
        let generated = angland_codegen::generate(&doc, angland_runtime::bundled_fonts());
        assert!(generated.warnings.is_empty(), "{:?}", generated.warnings);
        // It is a design that could be saved and read back.
        let text = doc.to_ron().unwrap();
        Document::from_ron(&text).unwrap();
    }

    #[test]
    fn the_tour_shows_the_example_and_puts_the_users_work_back() {
        let mut app = App::blank();
        let root = app.doc.root.id;
        let button = app.doc.create(Kind::Button);
        let id = button.id;
        app.doc.insert(root, 0, button).unwrap();
        app.select_only(Some(id));
        app.source.name = Some("mine.frx".into());
        app.source.dirty = true;
        let mine = (*app.doc).clone();

        app.begin_tour();
        assert!(app.tour.is_some());
        assert_ne!(*app.doc, mine, "the example is showing");
        assert!(app.selected.is_none());
        assert!(!app.source.dirty && app.source.name.is_none());

        app.go_to_tour_step(4);
        let selected = app
            .selected
            .and_then(|i| app.doc.get(i))
            .map(|n| n.name.clone());
        assert_eq!(selected.as_deref(), Some("Create"));

        app.end_tour();
        assert!(app.tour.is_none() && app.stash.is_none());
        assert_eq!(*app.doc, mine);
        assert_eq!(app.selected, Some(id));
        assert!(app.source.dirty);
        assert_eq!(app.source.name.as_deref(), Some("mine.frx"));
        // Ending twice, or beginning twice, does no harm.
        app.end_tour();
        app.begin_tour();
        app.begin_tour();
        app.end_tour();
        assert_eq!(*app.doc, mine);
    }

    #[test]
    fn the_tour_starts_by_itself_once() {
        let mut app = App::blank();
        assert!(!app.settings.tour_seen);
        app.start_tour_if_new();
        assert!(app.tour.is_some() && app.settings.tour_seen);
        app.end_tour();
        app.start_tour_if_new();
        assert!(app.tour.is_none(), "not again");
    }

    /// The tab in front in the group that holds `pane`.
    fn front(app: &App, pane: crate::dock::Pane) -> Option<crate::dock::Pane> {
        let at = app.dock.find_tab(&pane)?;
        let leaf = app.dock[at.surface][at.node].get_leaf()?;
        leaf.tabs.get(leaf.active.0).copied()
    }

    #[test]
    fn each_card_brings_its_pane_to_the_front_and_the_layout_comes_back() {
        use crate::dock::Pane;
        let mut app = App::blank();
        // Theme in front of Properties, as when the user last looked at it.
        let theme = app.dock.find_tab(&Pane::Theme).unwrap();
        let _ = app.dock.set_active_tab(theme);
        assert_eq!(front(&app, Pane::Properties), Some(Pane::Theme));
        let before = app.dock.clone();

        app.begin_tour();
        app.go_to_tour_step(4);
        assert_eq!(front(&app, Pane::Properties), Some(Pane::Properties));
        app.go_to_tour_step(6);
        assert_eq!(front(&app, Pane::Design), Some(Pane::Preview));

        // The Problems pane is closed to begin with, and is opened for its card.
        assert!(app.dock.find_tab(&Pane::Problems).is_none());
        app.go_to_tour_step(7);
        assert!(app.dock.find_tab(&Pane::Problems).is_some());

        app.end_tour();
        assert!(app.dock.find_tab(&Pane::Problems).is_none(), "closed again");
        assert_eq!(front(&app, Pane::Properties), Some(Pane::Theme));
        assert_eq!(
            ron::to_string(&app.dock).unwrap(),
            ron::to_string(&before).unwrap()
        );
    }
}
