//! The dockable layout: which panels there are, where they start, how they are remembered, and
//! what each one shows.

use egui_dock::{DockArea, DockState, NodeIndex, Style, TabViewer};
use serde::{Deserialize, Serialize};

use crate::app::App;

/// Where the arrangement is kept between runs. Change the suffix when the panes change in a way
/// an old arrangement cannot express.
pub(crate) const LAYOUT_KEY: &str = "angland.layout.v2";

/// Everything that sits in a dock tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) enum Pane {
    /// The kinds of widget that can be added.
    Palette,
    /// The widgets of the document, as a list.
    Widgets,
    /// The selected widget's properties.
    Properties,
    /// The document's theme.
    Theme,
    /// The canvas: select, drop and arrange widgets.
    Design,
    /// The UI as a program would show it: buttons click, boxes take text.
    Preview,
    /// The design as Rust code.
    Code,
    /// What went wrong, and what the checks say about the design.
    Problems,
}

impl Pane {
    pub(crate) const ALL: [Pane; 8] = [
        Pane::Palette,
        Pane::Widgets,
        Pane::Properties,
        Pane::Theme,
        Pane::Design,
        Pane::Preview,
        Pane::Code,
        Pane::Problems,
    ];

    /// What the welcome tour points at to show this pane.
    fn spot(self) -> Option<crate::tour::Spot> {
        use crate::tour::Spot;
        match self {
            Pane::Palette => Some(Spot::Palette),
            Pane::Widgets => Some(Spot::Widgets),
            Pane::Properties => Some(Spot::Properties),
            Pane::Design => Some(Spot::Design),
            Pane::Problems => Some(Spot::Problems),
            Pane::Preview => Some(Spot::Preview),
            Pane::Theme | Pane::Code => None,
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Pane::Palette => "Palette",
            Pane::Widgets => "Widgets",
            Pane::Properties => "Properties",
            Pane::Theme => "Theme",
            Pane::Design => "Design",
            Pane::Preview => "Preview",
            Pane::Code => "Code",
            Pane::Problems => "Problems",
        }
    }
}

/// The share of the width the palette and widget column take, and the right column.
const LEFT_SHARE: f32 = 0.22;
const VIEW_SHARE: f32 = 0.76;
/// The share of the left column the palette takes.
const PALETTE_SHARE: f32 = 0.55;

/// The arrangement a new user starts with, and what View > Reset layout goes back to: the palette
/// over the widget list on the left, Design, Preview and Code as tabs in the middle, properties and
/// theme as tabs on the right.
///
/// In a split, the share is the part the *first* child (left or top) takes: the new panel for
/// `split_left`, the one that was there for `split_right` and `split_below`.
pub(crate) fn default_layout() -> DockState<Pane> {
    let mut state = DockState::new(vec![Pane::Design, Pane::Preview, Pane::Code]);
    let tree = state.main_surface_mut();
    let [view, _right] = tree.split_right(
        NodeIndex::root(),
        VIEW_SHARE,
        vec![Pane::Properties, Pane::Theme],
    );
    let [_view, left] = tree.split_left(view, LEFT_SHARE, vec![Pane::Palette]);
    let [_palette, _widgets] = tree.split_below(left, PALETTE_SHARE, vec![Pane::Widgets]);
    // Design in front, as the program always started.
    if let Some(at) = state.find_tab(&Pane::Design) {
        let _ = state.set_active_tab(at);
    }
    state
}

/// Whether no pane is in `dock` twice. (A pane may be missing: it was closed.) A saved arrangement
/// that fails this is not used.
pub(crate) fn is_valid(dock: &DockState<Pane>) -> bool {
    Pane::ALL
        .iter()
        .all(|p| dock.iter_all_tabs().filter(|(_, t)| *t == p).count() <= 1)
}

/// Reads the saved arrangement, if there is a good one.
pub(crate) fn restore(storage: Option<&dyn eframe::Storage>) -> Option<DockState<Pane>> {
    let dock: DockState<Pane> = eframe::get_value(storage?, LAYOUT_KEY)?;
    is_valid(&dock).then_some(dock)
}

/// What a tab shows: the app, with the pane it is drawing.
struct Viewer<'a> {
    app: &'a mut App,
    /// The Preview tab is the one in front, so the editing panes have nothing to act on.
    previewing: bool,
}

impl TabViewer for Viewer<'_> {
    type Tab = Pane;

    fn title(&mut self, tab: &mut Pane) -> egui::WidgetText {
        tab.title().into()
    }

    fn id(&mut self, tab: &mut Pane) -> egui::Id {
        egui::Id::new(("angland-pane", *tab))
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Pane) {
        let app = &mut *self.app;
        if let Some(spot) = tab.spot() {
            crate::tour::mark(ui.ctx(), spot, ui.max_rect());
        }
        match *tab {
            Pane::Design => return app.canvas_ui(ui),
            Pane::Preview => return app.preview_ui(ui),
            Pane::Code => return app.code_ui(ui),
            Pane::Problems => return app.problems_ui(ui),
            _ => {}
        }
        egui::Frame::new()
            .inner_margin(6)
            .show(ui, |ui| match *tab {
                Pane::Palette => {
                    ui.add_enabled_ui(!self.previewing, |ui| app.palette_ui(ui));
                }
                Pane::Widgets => app.tree_ui(ui),
                Pane::Properties => {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_enabled_ui(!self.previewing, |ui| app.inspector_ui(ui));
                        });
                }
                Pane::Theme => {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_enabled_ui(!self.previewing, |ui| app.theme_ui(ui));
                        });
                }
                Pane::Design | Pane::Preview | Pane::Code | Pane::Problems => {}
            });
    }
}

impl App {
    /// Draws the panels, wherever the user has put them.
    pub(crate) fn dock_ui(&mut self, ui: &mut egui::Ui) {
        // The dock is taken out while it is drawn, because what it draws is the app.
        let mut dock = std::mem::replace(&mut self.dock, DockState::new(Vec::new()));
        let previewing = is_in_front(&dock, Pane::Preview);
        let style = Style::from_egui(ui.style());
        let backdrop = egui::Frame::central_panel(ui.style()).inner_margin(0);
        egui::CentralPanel::default()
            .frame(backdrop)
            .show(ui, |ui| {
                DockArea::new(&mut dock)
                    .style(style)
                    .show_leaf_close_all_buttons(false)
                    .show_leaf_collapse_buttons(false)
                    .show_inside(
                        ui,
                        &mut Viewer {
                            app: self,
                            previewing,
                        },
                    );
            });
        self.dock = dock;
    }
}

/// Whether `pane` is the tab showing in its group.
fn is_in_front(dock: &DockState<Pane>, pane: Pane) -> bool {
    let Some(at) = dock.find_tab(&pane) else {
        return false;
    };
    let node = &dock[at.surface][at.node];
    node.tabs()
        .zip(node.get_leaf())
        .is_some_and(|(tabs, leaf)| tabs.get(leaf.active.0) == Some(&pane))
}

/// The share of the height the rest takes when the Problems pane is opened under it.
const REST_SHARE: f32 = 0.76;

/// Opens the Problems pane along the bottom if it is closed, and brings it to the front of its
/// group if it is behind another tab.
pub(crate) fn show_problems(dock: &mut DockState<Pane>) {
    match dock.find_tab(&Pane::Problems) {
        Some(at) => {
            let _ = dock.set_active_tab(at);
        }
        None => {
            dock.main_surface_mut().split_below(
                NodeIndex::root(),
                REST_SHARE,
                vec![Pane::Problems],
            );
        }
    }
}

/// Shows or hides a pane: closes it if it is open, otherwise puts it in the group that has focus
/// (the Problems pane goes along the bottom).
pub(crate) fn toggle(dock: &mut DockState<Pane>, pane: Pane) {
    match dock.find_tab(&pane) {
        Some(at) => {
            dock.remove_tab(at);
        }
        None if pane == Pane::Problems => show_problems(dock),
        None => dock.push_to_focused_leaf(pane),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(dock: &DockState<Pane>, pane: Pane) -> usize {
        dock.iter_all_tabs().filter(|(_, t)| **t == pane).count()
    }

    #[test]
    fn the_starting_layout_has_every_pane_once() {
        let dock = default_layout();
        assert!(is_valid(&dock));
        // Problems starts closed: it opens when something goes wrong.
        assert!(
            Pane::ALL
                .iter()
                .filter(|p| **p != Pane::Problems)
                .all(|p| count(&dock, *p) == 1)
        );
        assert_eq!(count(&dock, Pane::Problems), 0);
    }

    #[test]
    fn design_is_the_tab_in_front_to_begin_with() {
        let dock = default_layout();
        let at = dock.find_tab(&Pane::Design).expect("there");
        let (surface, node, _) = (at.surface, at.node, at.tab);
        let front = dock[surface][node].tabs().and_then(|t| {
            let leaf = dock[surface][node].get_leaf()?;
            t.get(leaf.active.0)
        });
        assert_eq!(front, Some(&Pane::Design));
    }

    #[test]
    fn a_pane_twice_is_not_a_layout_but_a_closed_one_is() {
        let mut dock = default_layout();
        toggle(&mut dock, Pane::Preview);
        assert!(is_valid(&dock), "closed");
        dock.main_surface_mut()
            .split_below(NodeIndex::root(), 0.5, vec![Pane::Palette]);
        assert!(!is_valid(&dock), "a pane twice");
    }

    #[test]
    fn a_pane_can_be_closed_and_brought_back() {
        let mut dock = default_layout();
        for pane in Pane::ALL {
            let before = count(&dock, pane);
            toggle(&mut dock, pane);
            assert_eq!(count(&dock, pane), 1 - before, "{pane:?} toggled");
            toggle(&mut dock, pane);
            assert_eq!(count(&dock, pane), before, "{pane:?} back");
        }
    }

    #[test]
    fn the_problems_pane_opens_along_the_bottom_once_and_is_then_only_brought_forward() {
        let mut dock = default_layout();
        show_problems(&mut dock);
        assert!(is_valid(&dock));
        assert_eq!(count(&dock, Pane::Problems), 1);
        let first = dock.find_tab(&Pane::Problems).expect("there").node;
        show_problems(&mut dock);
        assert_eq!(count(&dock, Pane::Problems), 1, "not opened twice");
        assert_eq!(dock.find_tab(&Pane::Problems).expect("there").node, first);
        // An arrangement saved with it open reads back.
        let text = ron::to_string(&dock).expect("written");
        let back: DockState<Pane> = ron::from_str(&text).expect("read");
        assert!(is_valid(&back) && count(&back, Pane::Problems) == 1);
    }

    #[test]
    fn the_layout_survives_being_saved_and_read() {
        let mut dock = default_layout();
        toggle(&mut dock, Pane::Code);
        let text = ron::to_string(&dock).expect("the layout can be written");
        let back: DockState<Pane> = ron::from_str(&text).expect("the layout can be read");
        assert!(is_valid(&back));
        assert_eq!(back.iter_all_tabs().count(), 6);
    }
}
