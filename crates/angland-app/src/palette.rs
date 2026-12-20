//! The palette: the kinds of widget that can be added, by category.

use angland_model::{Category, ComponentId, Kind, NodeId, Widget};
use egui::{Button, DragAndDrop, RichText, Sense, Ui, vec2};

use crate::app::{App, Payload};

/// What the palette shows as the kind of the selection: the buttons to light up, and which one the
/// view should be moved to when the selection has just changed.
#[derive(Default)]
pub(crate) struct Highlight {
    /// The kinds of the selected widgets.
    pub(crate) kinds: Vec<Kind>,
    /// The components the selected uses are uses of.
    pub(crate) components: Vec<ComponentId>,
    /// The primary selection's kind, if it is not a use.
    pub(crate) primary_kind: Option<Kind>,
    /// The primary selection's component, if it is a use.
    pub(crate) primary_component: Option<ComponentId>,
    /// The primary selection has changed since the palette last drew.
    pub(crate) scroll: bool,
}

impl App {
    /// Which palette buttons match what is selected.
    pub(crate) fn palette_highlight(&self) -> Highlight {
        let mut h = Highlight::default();
        for id in self.selection() {
            match self.doc.get(id).map(|n| &n.widget) {
                Some(Widget::Use { component, .. }) => {
                    if !h.components.contains(component) {
                        h.components.push(*component);
                    }
                }
                Some(w) => {
                    let kind = w.kind();
                    if !h.kinds.contains(&kind) {
                        h.kinds.push(kind);
                    }
                }
                None => {}
            }
        }
        match self
            .selected
            .and_then(|id| self.doc.get(id))
            .map(|n| &n.widget)
        {
            Some(Widget::Use { component, .. }) => h.primary_component = Some(*component),
            Some(w) => h.primary_kind = Some(w.kind()),
            None => {}
        }
        h
    }

    /// Lists the kinds. Click one to add it, or drag it onto the canvas or the widget list.
    pub(crate) fn palette_ui(&mut self, ui: &mut Ui) {
        self.drag.palette_rects.clear();
        // A click on the canvas or the list lights up the button of what was selected, and moves
        // the palette to it if it is scrolled out of sight.
        let mut highlight = self.palette_highlight();
        let seen = egui::Id::new("palette-seen");
        let before: Option<Option<NodeId>> = ui.data(|d| d.get_temp(seen));
        highlight.scroll = before != Some(self.selected);
        ui.data_mut(|d| d.insert_temp(seen, self.selected));
        egui::ScrollArea::vertical()
            .id_salt("palette")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.palette_components(ui, &highlight);
                for category in Category::ALL {
                    ui.label(RichText::new(category.name()).weak().small());
                    ui.horizontal_wrapped(|ui| {
                        for kind in Kind::ALL.into_iter().filter(|k| k.category() == category) {
                            self.palette_button(ui, kind, &highlight);
                        }
                    });
                    ui.add_space(2.0);
                }
            });
    }

    fn palette_button(&mut self, ui: &mut Ui, kind: Kind, highlight: &Highlight) {
        // The picture says what it is for anyone; the name is in the hover tip.
        let icon = RichText::new(crate::icons::of(kind)).size(20.0);
        let lit = highlight.kinds.contains(&kind);
        let response = ui
            .add(
                Button::selectable(lit, icon)
                    .min_size(vec2(34.0, 34.0))
                    .stroke(if lit {
                        ui.visuals().selection.stroke
                    } else {
                        egui::Stroke::NONE
                    })
                    .sense(Sense::click_and_drag()),
            )
            .on_hover_text(format!(
                "{}
Click to add, or drag onto the canvas or the widget list",
                kind.name()
            ));
        // Only moved to if it is out of sight, so that adding widgets from the palette never
        // makes it jump.
        if highlight.scroll
            && highlight.primary_kind == Some(kind)
            && !ui.clip_rect().contains_rect(response.rect)
        {
            response.scroll_to_me(Some(egui::Align::Center));
        }
        self.drag.palette_rects.push((kind, response.rect));
        if response.drag_started() {
            DragAndDrop::set_payload(ui.ctx(), Payload::New(kind));
        }
        if response.clicked() {
            self.add_widget(kind);
        }
    }
}
