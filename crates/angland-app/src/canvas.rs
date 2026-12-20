//! The canvas: the UI as it will look, with selection and drop targets drawn over it.

use angland_model::Widget;
use angland_runtime::{Options, design};
use egui::{Color32, DragAndDrop, Id, Sense, Stroke, StrokeKind, Ui};

use crate::app::{App, DropHint, Payload, View};

/// Space around the form, in points.
const MARGIN: i8 = 16;

impl App {
    /// Draws the document in design mode and handles selecting, dragging and dropping.
    pub(crate) fn canvas_ui(&mut self, ui: &mut Ui) {
        self.component_banner(ui);
        let area = ui.available_rect_before_wrap();
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin::same(MARGIN))
                .show(ui, |ui| {
                    angland_runtime::show(
                        ui,
                        &self.doc,
                        &mut self.design,
                        Options {
                            design: true,
                            reveal: self.selected,
                            base: None,
                            component: self.editing,
                        },
                    );
                });
        });

        // A layer over everything: the widgets below only draw. The pointer is theirs to
        // select and drag with, not to click or type into, which is what a design surface is for.
        let response = ui.interact(area, Id::new("angland-canvas"), Sense::click_and_drag());
        let accent = ui.visuals().selection.stroke.color;

        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let found = self.design.node_at(pos);
            let add = ui.input(|i| i.modifiers.command || i.modifiers.shift);
            match found {
                // Ctrl or Shift: add it to the selection, or take it out.
                Some(id) if add => self.toggle_selected(id),
                // On empty canvas it means nothing, and the selection stays.
                None if add => {}
                _ => self.select_only(found),
            }
        }

        // Double-clicking a use of a component edits the component.
        if response.double_clicked()
            && let Some(pos) = response.interact_pointer_pos()
            && let Some(id) = self.design.node_at(pos)
            && let Some(Widget::Use { component, .. }) = self.doc.get(id).map(|n| &n.widget)
        {
            let component = *component;
            self.edit_component(component);
            return;
        }

        // Dragging a widget of the document moves it.
        // The widget is the one under the press, not under the pointer now: by the time a drag
        // is recognised the pointer has already moved a few points.
        if response.drag_started()
            && let Some(pos) = ui.input(|i| i.pointer.press_origin())
            && let Some(id) = self.design.node_at(pos)
            && id != self.top_id()
        {
            // Dragging one of several selected widgets takes them all.
            if !self.is_selected(id) {
                self.select_only(Some(id));
            }
            DragAndDrop::set_payload(ui.ctx(), Payload::Move(id));
        }

        // Something dragged here, from the palette or from the document: show where it would
        // go, and put it there when it is let go.
        let mut spot = None;
        if let Some(payload) = response.dnd_hover_payload::<Payload>()
            && let Some(pos) = ui.ctx().pointer_latest_pos()
            && let Some(found) = design::drop_spot_in(&self.doc, &self.design, pos, self.top_id())
            && self.can_drop(*payload, found.parent)
        {
            self.drag.hint = Some(DropHint {
                parent: found.parent,
                index: found.index,
                from: View::Canvas,
            });
            spot = Some(found);
            if response.dnd_release_payload::<Payload>().is_some() {
                self.drop_payload(*payload, found.parent, found.index);
            }
        } else if let Some(hint) = self.drag.hint.filter(|h| h.from == View::Tree) {
            // The pointer is over the widget list: show the same place here.
            spot = design::spot_for(&self.doc, &self.design, hint.parent, hint.index);
        }
        if let Some(spot) = spot {
            if let Some(layout) = self.design.rect_of(spot.parent) {
                ui.painter().rect_stroke(
                    layout,
                    2.0,
                    Stroke::new(2.0, accent.gamma_multiply(0.7)),
                    StrokeKind::Inside,
                );
            }
            ui.painter().rect_filled(spot.marker, 1.0, accent);
        }

        self.finding_badges(ui);

        // Which widget the pointer is over, and which is selected.
        if !DragAndDrop::has_any_payload(ui.ctx())
            && let Some(pos) = response.hover_pos()
            && let Some(rect) = self
                .design
                .node_at(pos)
                .and_then(|id| self.design.rect_of(id))
        {
            ui.painter().rect_stroke(
                rect,
                2.0,
                Stroke::new(1.0, accent.gamma_multiply(0.6)),
                StrokeKind::Outside,
            );
        }
        for id in self.selection() {
            let Some(rect) = self.design.rect_of(id) else {
                continue;
            };
            ui.painter()
                .rect_stroke(rect, 2.0, Stroke::new(2.0, accent), StrokeKind::Outside);
            if self.selected == Some(id)
                && let Some(node) = self.doc.get(id)
            {
                // The widget's name on a tab above its corner.
                let painter = ui.painter();
                let galley = painter.layout_no_wrap(
                    node.name.clone(),
                    egui::FontId::proportional(11.0),
                    Color32::WHITE,
                );
                let pos = rect.left_top() - egui::vec2(0.0, galley.size().y + 3.0);
                let tab = egui::Rect::from_min_size(pos, galley.size()).expand(2.0);
                painter.rect_filled(tab, 2.0, accent);
                painter.galley(pos, galley, Color32::WHITE);
            }
        }
    }
}
