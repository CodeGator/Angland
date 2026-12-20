//! The widget tree: every widget by name, nested as in the document. It is also a place to drop
//! onto: a new widget from the palette, or another widget of the tree to move.

use angland_model::{Kind, Node, NodeId};
use egui::{Button, DragAndDrop, Rect, Sense, Stroke, Ui};

use crate::app::{App, DropHint, Payload, View};

/// How far each level of nesting is indented, in points.
const INDENT: f32 = 14.0;

/// One line of the list.
struct Row {
    id: NodeId,
    depth: u16,
    name: String,
    kind: Kind,
    is_layout: bool,
}

/// Where a drop on a row puts the widget.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Before,
    Inside,
    After,
}

impl App {
    /// Lists the document's widgets; click one to select it, drag one to move it.
    pub(crate) fn tree_ui(&mut self, ui: &mut Ui) {
        let mut rows = Vec::new();
        collect(self.top(), 0, &mut rows);
        // The widgets in the order the list shows them, for a range.
        let order: Vec<NodeId> = rows.iter().map(|r| r.id).collect();
        let accent = ui.visuals().selection.stroke.color;
        let mut dropped = None;
        let mut places: Vec<(NodeId, Rect)> = Vec::new();

        egui::ScrollArea::vertical().show(ui, |ui| {
            for row in rows {
                ui.horizontal(|ui| {
                    ui.add_space(INDENT * f32::from(row.depth));
                    let selected = self.is_selected(row.id);
                    let warning = self.finding_text(row.id);
                    let mark = if warning.is_some() {
                        format!("  {}", egui_phosphor::regular::WARNING)
                    } else {
                        String::new()
                    };
                    let mut response = ui.add_sized(
                        [ui.available_width(), 20.0],
                        Button::selectable(
                            selected,
                            format!("{}  {}{mark}", crate::icons::of(row.kind), row.name),
                        )
                        .sense(Sense::click_and_drag()),
                    );
                    if let Some(text) = warning {
                        response = response.on_hover_text(text);
                    }
                    places.push((row.id, response.rect));
                    if response.clicked() {
                        let (command, shift) =
                            ui.input(|i| (i.modifiers.command, i.modifiers.shift));
                        if shift {
                            self.select_range(row.id, &order);
                        } else if command {
                            self.toggle_selected(row.id);
                        } else {
                            self.select_only(Some(row.id));
                        }
                    }
                    let is_root = row.id == self.top_id();
                    if response.drag_started() && !is_root {
                        DragAndDrop::set_payload(ui.ctx(), Payload::Move(row.id));
                    }

                    let Some(payload) = response.dnd_hover_payload::<Payload>() else {
                        return;
                    };
                    let Some(pos) = ui.ctx().pointer_latest_pos() else {
                        return;
                    };
                    let place = place_for(
                        (pos.y - response.rect.top()) / response.rect.height(),
                        row.is_layout,
                        is_root,
                    );
                    let Some((parent, index)) = self.resolve(row.id, place) else {
                        return;
                    };
                    if !self.can_drop(*payload, parent) {
                        return;
                    }
                    self.drag.hint = Some(DropHint {
                        parent,
                        index,
                        from: View::Tree,
                    });
                    if response.dnd_release_payload::<Payload>().is_some() {
                        dropped = Some((*payload, parent, index));
                    }
                });
            }

            // The drop the pointer means, wherever the pointer is: found here in the list, or
            // on the canvas a frame ago.
            let shown = self
                .drag
                .hint
                .or_else(|| self.drag.prev_hint.filter(|h| h.from == View::Canvas));
            if let Some(hint) = shown {
                self.draw_hint(ui, &places, hint, Stroke::new(2.0, accent));
            }
        });
        if let Some((payload, parent, index)) = dropped {
            self.drop_payload(payload, parent, index);
        }
    }

    /// Outlines the layout that would receive a drop, and draws a line where the widget would go.
    fn draw_hint(&self, ui: &Ui, places: &[(NodeId, Rect)], hint: DropHint, stroke: Stroke) {
        let rect_of = |id: NodeId| places.iter().find(|(i, _)| *i == id).map(|(_, r)| *r);
        let Some(parent) = self.doc.get(hint.parent) else {
            return;
        };
        let Some(parent_rect) = rect_of(hint.parent) else {
            return;
        };
        let painter = ui.painter();
        painter.rect_stroke(
            parent_rect,
            2.0,
            Stroke::new(1.0, stroke.color.gamma_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
        if let Some(before) = parent.children.get(hint.index) {
            // In front of the child that would follow.
            if let Some(r) = rect_of(before.id) {
                painter.hline(r.x_range(), r.top(), stroke);
            }
        } else if let Some(last) = parent.children.last() {
            // After the last child, and everything inside it.
            if let Some(r) = rect_of(last_in(last).id) {
                painter.hline(r.x_range(), r.bottom(), stroke);
            }
        } else {
            // An empty layout: the line sits under its row, one level in.
            let x = egui::Rangef::new(parent_rect.left() + INDENT, parent_rect.right());
            painter.hline(x, parent_rect.bottom(), stroke);
        }
    }

    /// The layout and position a drop on row `id` at `place` means.
    fn resolve(&self, id: NodeId, place: Place) -> Option<(NodeId, usize)> {
        match place {
            Place::Inside => Some((id, usize::MAX)),
            Place::Before => self.doc.parent_of(id),
            Place::After => self.doc.parent_of(id).map(|(p, i)| (p, i + 1)),
        }
    }
}

/// How far down a row the pointer is (0 to 1) decides the place: the edges of a layout's row mean
/// before and after it, its middle means inside; a plain widget's row is split in two.
fn place_for(fraction: f32, is_layout: bool, is_root: bool) -> Place {
    if is_root {
        Place::Inside
    } else if is_layout {
        if fraction < 0.25 {
            Place::Before
        } else if fraction > 0.75 {
            Place::After
        } else {
            Place::Inside
        }
    } else if fraction < 0.5 {
        Place::Before
    } else {
        Place::After
    }
}

/// The last row of a subtree: the node itself, or its last descendant.
fn last_in(node: &Node) -> &Node {
    node.children.last().map_or(node, last_in)
}

fn collect(node: &Node, depth: u16, rows: &mut Vec<Row>) {
    rows.push(Row {
        id: node.id,
        depth,
        name: node.name.clone(),
        kind: node.widget.kind(),
        is_layout: node.widget.is_container(),
    });
    for child in &node.children {
        collect(child, depth + 1, rows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_root_always_takes_drops_inside() {
        assert!(place_for(0.0, true, true) == Place::Inside);
        assert!(place_for(1.0, true, true) == Place::Inside);
    }

    #[test]
    fn a_layout_row_has_edges_and_a_middle() {
        assert!(place_for(0.1, true, false) == Place::Before);
        assert!(place_for(0.5, true, false) == Place::Inside);
        assert!(place_for(0.9, true, false) == Place::After);
    }

    #[test]
    fn a_widget_row_is_before_or_after() {
        assert!(place_for(0.4, false, false) == Place::Before);
        assert!(place_for(0.6, false, false) == Place::After);
    }
}
