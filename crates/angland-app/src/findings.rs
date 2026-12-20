//! Checks on the design, shown where they belong: a badge on the widget on the canvas, a mark on
//! its row in the widget list, and the words in the inspector. They are the warnings code
//! generation makes (so the designer and the generated code can't disagree), worked out again
//! whenever the design changes.

use std::collections::HashMap;

use angland_model::{ComponentId, Document, NodeId};
use egui::{Align2, FontId, Id, Sense, Ui};

use crate::app::App;

/// What the checks found, for the widgets that are on the canvas now.
#[derive(Default)]
pub(crate) struct Findings {
    /// The document and component this is worked out for.
    key: Option<(Document, Option<ComponentId>)>,
    /// What is said about each widget. Something about a widget inside a use is said about the use.
    pub(crate) by_node: HashMap<NodeId, Vec<String>>,
    /// For each text in `by_node`, the inspector's label of the property it is about, if it is
    /// about one.
    pub(crate) props: HashMap<NodeId, Vec<Option<&'static str>>>,
    /// What is said about the design as a whole.
    pub(crate) general: Vec<String>,
}

impl Findings {
    /// The labels of the properties of `id` that something is said about.
    pub(crate) fn properties_of(&self, id: NodeId) -> impl Iterator<Item = &'static str> + '_ {
        self.props.get(&id).into_iter().flatten().flatten().copied()
    }

    /// How many things there are to say.
    pub(crate) fn count(&self) -> usize {
        self.general.len() + self.by_node.values().map(Vec::len).sum::<usize>()
    }
}

impl App {
    /// Works the checks out again if the design changed since they were.
    pub(crate) fn refresh_findings(&mut self) {
        if let Some((doc, editing)) = &self.findings.key
            && *editing == self.editing
            && *doc == *self.doc
        {
            return;
        }
        // While a component is edited, its own tree is the design that is checked.
        let view = match self.editing.and_then(|c| self.doc.component(c)) {
            Some(c) => {
                let mut view = (*self.doc).clone();
                view.root = c.root.clone();
                view
            }
            None => (*self.doc).clone(),
        };
        let generated = if self.editing.is_some() {
            std::sync::Arc::new(angland_codegen::generate(
                &view,
                angland_runtime::bundled_fonts(),
            ))
        } else {
            self.generated()
        };
        let owners = view.use_owners();
        let mut by_node: HashMap<NodeId, Vec<String>> = HashMap::new();
        let mut props: HashMap<NodeId, Vec<Option<&'static str>>> = HashMap::new();
        let mut general = Vec::new();
        for w in &generated.warnings {
            match w.node {
                Some(id) => match owners.get(&id) {
                    Some(owner) => {
                        by_node
                            .entry(*owner)
                            .or_default()
                            .push(format!("In this component: {}", w.text));
                        props.entry(*owner).or_default().push(None);
                    }
                    None if !id.is_inside_use() => {
                        by_node.entry(id).or_default().push(w.text.clone());
                        props.entry(id).or_default().push(w.property);
                    }
                    None => general.push(w.text.clone()),
                },
                None => general.push(w.text.clone()),
            }
        }
        self.findings = Findings {
            key: Some(((*self.doc).clone(), self.editing)),
            by_node,
            props,
            general,
        };
    }

    /// What is said about `id`, one thing to a line.
    pub(crate) fn finding_text(&self, id: NodeId) -> Option<String> {
        self.findings.by_node.get(&id).map(|v| v.join("\n"))
    }

    /// A badge on each widget there is something to say about; hovering it says what.
    pub(crate) fn finding_badges(&self, ui: &mut Ui) {
        let color = ui.visuals().warn_fg_color;
        for (id, texts) in &self.findings.by_node {
            let Some(rect) = self.design.rect_of(*id) else {
                continue;
            };
            let at = rect.right_top();
            let size = 16.0;
            ui.painter().text(
                at,
                Align2::RIGHT_BOTTOM,
                egui_phosphor::regular::WARNING,
                FontId::proportional(size),
                color,
            );
            let badge = egui::Rect::from_min_max(at - egui::vec2(size, size), at);
            ui.interact(badge, Id::new(("finding", id.0)), Sense::hover())
                .on_hover_text(texts.join("\n"));
        }
    }

    /// The inspector's words about the selected widget, or about the design if none is selected.
    pub(crate) fn findings_ui(&self, ui: &mut Ui, id: Option<NodeId>) {
        let color = ui.visuals().warn_fg_color;
        let texts: &[String] = match id {
            Some(id) => self.findings.by_node.get(&id).map_or(&[], Vec::as_slice),
            None => &self.findings.general,
        };
        if texts.is_empty() {
            return;
        }
        ui.label(
            egui::RichText::new(format!("{} Check", egui_phosphor::regular::WARNING))
                .color(color)
                .strong(),
        );
        for t in texts {
            ui.colored_label(color, t);
        }
        ui.separator();
    }
}

#[cfg(test)]
mod tests {
    use angland_model::{Kind, Widget};

    use super::*;

    #[test]
    fn a_widget_with_a_bad_shortcut_is_flagged_and_mended_when_fixed() {
        let mut app = App::blank();
        let root = app.doc.root.id;
        let button = app.doc.create(Kind::Button);
        let id = button.id;
        app.doc.insert(root, 0, button).unwrap();
        app.refresh_findings();
        assert!(
            app.findings.by_node.is_empty(),
            "{:?}",
            app.findings.by_node
        );

        if let Some(Widget::Button { shortcut, .. }) = app.doc.get_mut(id).map(|n| &mut n.widget) {
            *shortcut = "Hyper+Q".into();
        }
        app.refresh_findings();
        let said = app.finding_text(id).expect("flagged");
        assert!(said.contains("Hyper+Q"), "{said}");
        assert_eq!(app.findings.count(), 1);
        assert_eq!(
            app.findings.properties_of(id).collect::<Vec<_>>(),
            ["Shortcut"],
            "the check names the property it is about"
        );

        if let Some(Widget::Button { shortcut, .. }) = app.doc.get_mut(id).map(|n| &mut n.widget) {
            shortcut.clear();
        }
        app.refresh_findings();
        assert_eq!(app.findings.count(), 0);
    }

    #[test]
    fn a_warning_about_a_whole_design_has_no_widget() {
        let mut app = App::blank();
        app.doc.root_type = "not a type".into();
        app.refresh_findings();
        assert_eq!(app.findings.general.len(), 1);
        assert!(app.findings.by_node.is_empty());
    }

    #[test]
    fn a_problem_inside_a_component_is_said_about_the_use_and_about_the_widget_when_editing() {
        let mut app = App::blank();
        let root = app.doc.root.id;
        let mut button = app.doc.create(Kind::Button);
        if let Widget::Button { shortcut, .. } = &mut button.widget {
            *shortcut = "Hyper+Q".into();
        }
        let button_id = button.id;
        app.doc.insert(root, 0, button).unwrap();
        let (component, use_id) = app.doc.make_component(&[button_id], "Save").unwrap();
        app.refresh_findings();
        let said = app.finding_text(use_id).expect("said about the use");
        assert!(said.starts_with("In this component"), "{said}");

        app.edit_component(component);
        app.refresh_findings();
        assert!(app.findings.by_node.contains_key(&button_id));
        assert!(!app.findings.by_node.contains_key(&use_id));
    }
}
