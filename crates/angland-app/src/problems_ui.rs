//! The Problems pane: what went wrong (newest first, kept after the status bar has moved on) and
//! the checks on the design now. Double-clicking a row goes to the widget it is about.

use angland_model::{ComponentId, Node, NodeId, Widget};
use egui::{RichText, Ui};

use crate::app::App;

/// How many errors are kept.
const MAX_LOGGED: usize = 50;

/// Which list the pane shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ProblemsTab {
    /// What failed.
    #[default]
    Errors,
    /// What the checks say about the design.
    Checks,
}

/// One error that was reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Logged {
    pub(crate) text: String,
    /// The widget it was about, if there was one.
    pub(crate) node: Option<NodeId>,
    /// How many times in a row it was reported.
    pub(crate) count: u32,
}

impl App {
    /// Keeps `text` in the list of errors, and brings the pane forward.
    pub(crate) fn log_problem(&mut self, text: &str, node: Option<NodeId>) {
        match self.log.first_mut() {
            Some(last) if last.text == text && last.node == node => last.count += 1,
            _ => {
                self.log.insert(
                    0,
                    Logged {
                        text: text.to_owned(),
                        node,
                        count: 1,
                    },
                );
                self.log.truncate(MAX_LOGGED);
            }
        }
        self.reveal_problems = Some(ProblemsTab::Errors);
    }

    /// Reports something that went wrong with the widget `node`.
    pub(crate) fn problem_with(&mut self, text: String, node: NodeId) {
        self.problem(text);
        if let Some(last) = self.log.first_mut() {
            last.node = Some(node);
        }
    }

    /// Shows the widget `id` wherever it is: selected, and on the canvas (going into its component
    /// if that is where it is).
    pub(crate) fn go_to(&mut self, id: NodeId) {
        if self.doc.get(id).is_none() {
            self.status = "That widget is not there any more.".into();
            return;
        }
        if !holds(self.top(), id) {
            let owner: Option<ComponentId> = self
                .doc
                .components()
                .iter()
                .find(|c| holds(&c.root, id))
                .map(|c| c.id);
            match owner {
                Some(c) => self.edit_component(c),
                None => self.leave_component(),
            }
        }
        self.select_only(Some(id));
    }

    /// The pane's contents.
    pub(crate) fn problems_ui(&mut self, ui: &mut Ui) {
        let checks = self.findings.count();
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.problems_tab,
                ProblemsTab::Errors,
                format!("Errors ({})", self.log.len()),
            );
            ui.selectable_value(
                &mut self.problems_tab,
                ProblemsTab::Checks,
                format!("Checks ({checks})"),
            );
            if self.problems_tab == ProblemsTab::Errors {
                ui.separator();
                if ui
                    .add_enabled(!self.log.is_empty(), egui::Button::new("Clear"))
                    .clicked()
                {
                    self.log.clear();
                    self.problem = None;
                }
                if ui
                    .add_enabled(!self.log.is_empty(), egui::Button::new("Copy"))
                    .clicked()
                {
                    let text: Vec<&str> = self.log.iter().map(|l| l.text.as_str()).collect();
                    ui.ctx().copy_text(text.join("\n"));
                }
            }
        });
        ui.separator();
        let mut go = None;
        let mut property = None;
        let mut edit = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match self.problems_tab {
                ProblemsTab::Errors => {
                    if self.log.is_empty() {
                        ui.weak("Nothing has gone wrong.");
                    }
                    let error = ui.visuals().error_fg_color;
                    for entry in &self.log {
                        let text = if entry.count > 1 {
                            format!("{} (x{})", entry.text, entry.count)
                        } else {
                            entry.text.clone()
                        };
                        let response = ui.selectable_label(false, RichText::new(text).color(error));
                        if let Some(node) = entry.node {
                            let response =
                                response.on_hover_text("Double-click to go to the widget");
                            if response.double_clicked() {
                                go = Some(node);
                            }
                        }
                    }
                }
                ProblemsTab::Checks => {
                    if checks == 0 {
                        ui.weak("The design has no checks to show.");
                    }
                    let warn = ui.visuals().warn_fg_color;
                    for text in &self.findings.general {
                        ui.label(RichText::new(text).color(warn));
                    }
                    for id in self.check_order() {
                        for (index, text) in self
                            .findings
                            .by_node
                            .get(&id)
                            .into_iter()
                            .flatten()
                            .enumerate()
                        {
                            let response = ui
                                .selectable_label(
                                    self.selected == Some(id),
                                    RichText::new(text).color(warn),
                                )
                                .on_hover_text("Double-click to go to the widget and its property");
                            if response.double_clicked() {
                                go = Some(id);
                                property = self
                                    .findings
                                    .props
                                    .get(&id)
                                    .and_then(|p| p.get(index))
                                    .copied()
                                    .flatten();
                            }
                            if let Some(Widget::Use { component, .. }) =
                                self.doc.get(id).map(|n| &n.widget)
                            {
                                let component = *component;
                                response.context_menu(|ui| {
                                    if ui.button("Edit component").clicked() {
                                        edit = Some(component);
                                        ui.close();
                                    }
                                });
                            }
                        }
                    }
                }
            });
        if let Some(c) = edit {
            self.edit_component(c);
        }
        if let Some(id) = go {
            self.go_to(id);
            self.focus_property = property;
        }
    }

    /// The widgets with checks, in the order they come in what the canvas shows.
    fn check_order(&self) -> Vec<NodeId> {
        let mut order = Vec::new();
        self.top().walk(&mut |n| {
            if self.findings.by_node.contains_key(&n.id) {
                order.push(n.id);
            }
        });
        order
    }
}

/// Whether `id` is `node` or inside it.
fn holds(node: &Node, id: NodeId) -> bool {
    let mut found = false;
    node.walk(&mut |n| found |= n.id == id);
    found
}

#[cfg(test)]
mod tests {
    use angland_model::Kind;

    use super::*;

    #[test]
    fn errors_are_kept_newest_first_and_repeats_are_counted() {
        let mut app = App::blank();
        app.problem("first".into());
        app.problem("second".into());
        app.problem("second".into());
        assert_eq!(app.log.len(), 2);
        assert_eq!(app.log[0].text, "second");
        assert_eq!(app.log[0].count, 2);
        assert_eq!(app.log[1].text, "first");
        assert_eq!(app.reveal_problems, Some(ProblemsTab::Errors));
    }

    #[test]
    fn only_the_latest_fifty_errors_are_kept() {
        let mut app = App::blank();
        for i in 0..80 {
            app.problem(format!("problem {i}"));
        }
        assert_eq!(app.log.len(), MAX_LOGGED);
        assert_eq!(app.log[0].text, "problem 79");
    }

    #[test]
    fn going_to_a_widget_selects_it_and_goes_into_its_component() {
        let mut app = App::blank();
        let root = app.doc.root.id;
        let label = app.doc.create(Kind::Label);
        let label_id = label.id;
        app.doc.insert(root, 0, label).unwrap();
        let other = app.doc.create(Kind::Label);
        let other_id = other.id;
        app.doc.insert(root, 1, other).unwrap();
        let (c, _) = app.doc.make_component(&[label_id], "Name").unwrap();

        app.go_to(label_id);
        assert_eq!(app.editing, Some(c));
        assert_eq!(app.selected, Some(label_id));

        app.go_to(other_id);
        assert_eq!(app.editing, None);
        assert_eq!(app.selected, Some(other_id));

        app.go_to(NodeId(9_999_999));
        assert_eq!(
            app.selected,
            Some(other_id),
            "a missing widget changes nothing"
        );
    }

    #[test]
    fn a_problem_about_a_widget_remembers_which() {
        let mut app = App::blank();
        let id = app.doc.root.id;
        app.problem_with("it broke".into(), id);
        assert_eq!(app.log[0].node, Some(id));
    }
}
