//! Geometry the designer needs: where would a dropped widget go?

use angland_model::{Document, Flow, NodeId};
use egui::{Pos2, Rect, vec2};

use crate::state::State;

/// Where a widget dropped at some point would be inserted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropSpot {
    /// The layout that would receive it.
    pub parent: NodeId,
    /// Its position among that layout's children.
    pub index: usize,
    /// A thin rectangle marking the place on screen.
    pub marker: Rect,
}

/// The thickness of the marker, in points.
const MARKER: f32 = 3.0;

/// Works out where a widget dropped at `pos` would go: into the innermost layout under `pos`
/// (the top layout if none), among its children by their place along the layout's direction, or
/// next to the nearest cell if it is a grid.
#[must_use]
pub fn drop_spot(doc: &Document, state: &State, pos: Pos2) -> Option<DropSpot> {
    drop_spot_in(doc, state, pos, doc.root.id)
}

/// Like [`drop_spot`], for a design whose top layout is `top`: the layout of a component that is
/// being edited, where it is not the document's own.
#[must_use]
pub fn drop_spot_in(doc: &Document, state: &State, pos: Pos2, top: NodeId) -> Option<DropSpot> {
    // The innermost layout whose drop area has the pointer in it.
    let mut best: Option<(NodeId, f32)> = None;
    for (id, rect) in &state.rects {
        let is_layout = doc.get(*id).is_some_and(|n| n.widget.is_container());
        let area = drop_area(doc, state, *id, *rect);
        if is_layout && area.contains(pos) && best.is_none_or(|(_, a)| area.area() < a) {
            best = Some((*id, area.area()));
        }
    }
    let parent = best.map_or(top, |(id, _)| id);
    let node = doc.get(parent)?;
    let rects: Vec<Rect> = node
        .children
        .iter()
        .filter_map(|c| state.rect_of(c.id))
        .collect();
    let index = match node.widget.flow()? {
        Flow::Row => rects.iter().take_while(|r| r.center().x < pos.x).count(),
        Flow::Column => rects.iter().take_while(|r| r.center().y < pos.y).count(),
        Flow::Grid => nearest_cell(&rects, pos),
    };
    spot_for(doc, state, parent, index)
}

/// Where a layout accepts a drop: the room it takes, and across its parent's width (or height, in
/// a row) as well. A layout is drawn as big as it is, so one with a single small widget would
/// otherwise be hard to hit; this makes the strip beside it count as the layout too.
fn drop_area(doc: &Document, state: &State, id: NodeId, rect: Rect) -> Rect {
    let Some((parent, _)) = doc.parent_of(id) else {
        return rect;
    };
    let (Some(room), Some(flow)) = (
        state.rect_of(parent),
        doc.get(parent).and_then(|p| p.widget.flow()),
    ) else {
        return rect;
    };
    match flow {
        Flow::Column => Rect::from_x_y_ranges(room.x_range(), rect.y_range()),
        Flow::Row => Rect::from_x_y_ranges(rect.x_range(), room.y_range()),
        Flow::Grid => rect,
    }
}

/// In a grid: before the nearest cell if the pointer is left of its middle, otherwise after it.
fn nearest_cell(rects: &[Rect], pos: Pos2) -> usize {
    let mut best: Option<(usize, f32)> = None;
    for (i, r) in rects.iter().enumerate() {
        let distance = r.distance_to_pos(pos);
        if best.is_none_or(|(_, d)| distance < d) {
            best = Some((i, distance));
        }
    }
    best.map_or(0, |(i, _)| {
        if pos.x < rects[i].center().x {
            i
        } else {
            i + 1
        }
    })
}

/// Where a widget put inside `parent` at `index` would show on screen: the marker is drawn in the
/// gap before child `index`, or after the last child. `None` if `parent` is not a drawn layout.
#[must_use]
pub fn spot_for(doc: &Document, state: &State, parent: NodeId, index: usize) -> Option<DropSpot> {
    let node = doc.get(parent)?;
    let flow = node.widget.flow()?;
    let area = state.rect_of(parent)?;
    let rects: Vec<Rect> = node
        .children
        .iter()
        .filter_map(|c| state.rect_of(c.id))
        .collect();
    let index = index.min(rects.len());
    // A bar across a column, or up and down in a row or beside a grid cell.
    let bar_across = |at: f32, cross: egui::Rangef| {
        Rect::from_x_y_ranges(cross, egui::Rangef::new(at - MARKER, at))
    };
    let bar_up = |at: f32, cross: egui::Rangef| {
        Rect::from_x_y_ranges(egui::Rangef::new(at - MARKER, at), cross)
    };

    let marker = if rects.is_empty() {
        let c = area.center();
        if flow == Flow::Column {
            Rect::from_center_size(c, vec2(area.width(), MARKER))
        } else {
            Rect::from_center_size(c, vec2(MARKER, area.height()))
        }
    } else {
        // The edge of the child that comes next, or the far edge of the last one.
        let (r, after) = if index < rects.len() {
            (rects[index], false)
        } else {
            (rects[rects.len() - 1], true)
        };
        match flow {
            Flow::Column => {
                let at = if after { r.max.y + MARKER } else { r.min.y };
                bar_across(at, area.x_range())
            }
            Flow::Row => {
                let at = if after { r.max.x + MARKER } else { r.min.x };
                bar_up(at, area.y_range())
            }
            Flow::Grid => {
                let at = if after { r.max.x + MARKER } else { r.min.x };
                bar_up(at, r.y_range())
            }
        }
    };
    Some(DropSpot {
        parent,
        index,
        marker,
    })
}

#[cfg(test)]
mod tests {
    use angland_model::Kind;

    use super::*;

    fn r(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1))
    }

    /// Root (vertical) holds a Label above a Horizontal row holding two Buttons.
    fn scene() -> (Document, State, [NodeId; 5]) {
        let mut doc = Document::new();
        let label = doc.create(Kind::Label);
        let row = doc.create(Kind::Horizontal);
        let a = doc.create(Kind::Button);
        let b = doc.create(Kind::Button);
        let ids = [doc.root.id, label.id, row.id, a.id, b.id];
        doc.insert(ids[0], 0, label).unwrap();
        doc.insert(ids[0], 1, row).unwrap();
        doc.insert(ids[2], 0, a).unwrap();
        doc.insert(ids[2], 1, b).unwrap();
        let state = State::with_rects(vec![
            (ids[1], r(0.0, 0.0, 100.0, 20.0)),
            (ids[3], r(0.0, 30.0, 50.0, 50.0)),
            (ids[4], r(60.0, 30.0, 110.0, 50.0)),
            (ids[2], r(0.0, 30.0, 110.0, 50.0)),
            (ids[0], r(0.0, 0.0, 110.0, 50.0)),
        ]);
        (doc, state, ids)
    }

    #[test]
    fn node_at_finds_the_innermost() {
        let (_, state, ids) = scene();
        assert_eq!(state.node_at(Pos2::new(10.0, 40.0)), Some(ids[3]));
        assert_eq!(state.node_at(Pos2::new(55.0, 40.0)), Some(ids[2]));
        assert_eq!(state.node_at(Pos2::new(10.0, 10.0)), Some(ids[1]));
        assert_eq!(state.node_at(Pos2::new(500.0, 500.0)), None);
    }

    #[test]
    fn dropping_in_a_row_goes_by_x() {
        let (doc, state, ids) = scene();
        let early = drop_spot(&doc, &state, Pos2::new(5.0, 40.0)).unwrap();
        assert_eq!((early.parent, early.index), (ids[2], 0));
        let middle = drop_spot(&doc, &state, Pos2::new(55.0, 40.0)).unwrap();
        assert_eq!((middle.parent, middle.index), (ids[2], 1));
        let late = drop_spot(&doc, &state, Pos2::new(105.0, 40.0)).unwrap();
        assert_eq!((late.parent, late.index), (ids[2], 2));
    }

    #[test]
    fn dropping_in_the_root_goes_by_y() {
        let (doc, state, ids) = scene();
        // On the label's own row, in the root's column: above the label's centre is before it.
        let top = drop_spot(&doc, &state, Pos2::new(105.0, 2.0)).unwrap();
        assert_eq!((top.parent, top.index), (ids[0], 0));
        let gap = drop_spot(&doc, &state, Pos2::new(105.0, 25.0)).unwrap();
        assert_eq!((gap.parent, gap.index), (ids[0], 1));
    }

    #[test]
    fn dropping_outside_everything_uses_the_root() {
        let (doc, state, ids) = scene();
        let spot = drop_spot(&doc, &state, Pos2::new(300.0, 300.0)).unwrap();
        assert_eq!((spot.parent, spot.index), (ids[0], 2));
    }

    #[test]
    fn spot_for_marks_the_gap_chosen_by_position() {
        let (doc, state, ids) = scene();
        let (a, b) = (
            state.rect_of(ids[3]).unwrap(),
            state.rect_of(ids[4]).unwrap(),
        );
        let between = spot_for(&doc, &state, ids[2], 1).unwrap();
        assert!(between.marker.max.x <= b.min.x && between.marker.min.x >= a.max.x);
        let end = spot_for(&doc, &state, ids[2], 99).unwrap();
        assert_eq!(end.index, 2);
        assert!(end.marker.min.x >= b.max.x);
        // A widget is not a place to put things.
        assert!(spot_for(&doc, &state, ids[1], 0).is_none());
    }

    /// The same checks against egui's real layout instead of made-up rectangles.
    #[test]
    fn a_real_frame_gives_every_widget_a_place() {
        use crate::{Options, show};

        let (doc, _, ids) = scene();
        let ctx = egui::Context::default();
        let mut state = State::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            show(
                ui,
                &doc,
                &mut state,
                Options {
                    design: true,
                    ..Options::default()
                },
            );
        });
        // Nothing paints this frame, so there is nothing to hand on.
        output.textures_delta.clear();
        for id in ids {
            let rect = state.rect_of(id).expect("every widget was drawn");
            assert!(rect.is_positive(), "{id:?} has no size");
        }
        // The row sits below the label, and its two buttons side by side.
        let label = state.rect_of(ids[1]).unwrap();
        let row = state.rect_of(ids[2]).unwrap();
        let (a, b) = (
            state.rect_of(ids[3]).unwrap(),
            state.rect_of(ids[4]).unwrap(),
        );
        assert!(row.min.y >= label.max.y);
        assert!(b.min.x >= a.max.x);
        // And a drop between the buttons lands in the row, as the second child.
        let between = Pos2::new((a.max.x + b.min.x) / 2.0, a.center().y);
        let spot = drop_spot(&doc, &state, between).unwrap();
        assert_eq!((spot.parent, spot.index), (ids[2], 1));
    }

    /// A grid of two columns holding four buttons, and a group holding a label, in the root.
    fn grid_scene() -> (Document, State, NodeId, [NodeId; 4]) {
        let mut doc = Document::new();
        let grid = doc.create(Kind::Grid);
        let grid_id = grid.id;
        doc.insert(doc.root.id, 0, grid).unwrap();
        let mut cells = [grid_id; 4];
        for cell in &mut cells {
            let b = doc.create(Kind::Button);
            *cell = b.id;
            doc.insert(grid_id, usize::MAX, b).unwrap();
        }
        let state = State::with_rects(vec![
            (cells[0], r(0.0, 0.0, 40.0, 20.0)),
            (cells[1], r(50.0, 0.0, 90.0, 20.0)),
            (cells[2], r(0.0, 30.0, 40.0, 50.0)),
            (cells[3], r(50.0, 30.0, 90.0, 50.0)),
            (grid_id, r(0.0, 0.0, 90.0, 50.0)),
            (doc.root.id, r(0.0, 0.0, 100.0, 60.0)),
        ]);
        (doc, state, grid_id, cells)
    }

    #[test]
    fn dropping_in_a_grid_goes_beside_the_nearest_cell() {
        let (doc, state, grid, _) = grid_scene();
        let at = |x, y| drop_spot(&doc, &state, Pos2::new(x, y)).unwrap();
        // Left half of the first cell: before it. Right half: after it.
        assert_eq!((at(5.0, 10.0).parent, at(5.0, 10.0).index), (grid, 0));
        assert_eq!(at(35.0, 10.0).index, 1);
        // The second row's cells are 2 and 3.
        assert_eq!(at(5.0, 40.0).index, 2);
        assert_eq!(at(85.0, 40.0).index, 4);
        // The gap between the rows goes to whichever cell is nearer.
        assert_eq!(at(5.0, 22.0).index, 0);
        assert_eq!(at(5.0, 28.0).index, 2);
    }

    #[test]
    fn a_grid_marker_stands_beside_its_cell() {
        let (doc, state, grid, cells) = grid_scene();
        let before = spot_for(&doc, &state, grid, 3).unwrap().marker;
        let cell = state.rect_of(cells[3]).unwrap();
        assert!(before.max.x <= cell.min.x + 0.01 && before.height() <= cell.height() + 0.01);
        let end = spot_for(&doc, &state, grid, 4).unwrap().marker;
        assert!(end.min.x >= cell.max.x);
    }

    #[test]
    fn every_layout_runs_some_way() {
        // A column-like container (a group) is dropped into by height, like the root.
        let mut doc = Document::new();
        let group = doc.create(Kind::Group);
        let (group_id, root) = (group.id, doc.root.id);
        doc.insert(root, 0, group).unwrap();
        let state = State::with_rects(vec![
            (group_id, r(0.0, 0.0, 100.0, 40.0)),
            (root, r(0.0, 0.0, 100.0, 60.0)),
        ]);
        let spot = drop_spot(&doc, &state, Pos2::new(50.0, 20.0)).unwrap();
        assert_eq!((spot.parent, spot.index), (group_id, 0));
    }

    /// Every kind of widget, in a document, drawn by egui in both modes.
    #[test]
    fn every_kind_draws_in_design_and_preview() {
        use crate::{Options, show};

        let mut doc = Document::new();
        let root = doc.root.id;
        let mut leaves = Vec::new();
        for kind in Kind::ALL {
            let mut node = doc.create(kind);
            // A window or dialog is only drawn while it is open.
            if let angland_model::Widget::Window { open, .. }
            | angland_model::Widget::Modal { open, .. } = &mut node.widget
            {
                *open = true;
            }
            let id = node.id;
            let mut parent = root;
            if kind == Kind::Menu {
                // A menu only goes in a menu bar.
                let bar = doc.create(Kind::MenuBar);
                parent = bar.id;
                doc.insert(root, usize::MAX, bar).unwrap();
            }
            doc.insert(parent, usize::MAX, node).unwrap();
            if kind.is_container() {
                let inner = doc.create(Kind::Button);
                leaves.push(inner.id);
                doc.insert(id, 0, inner).unwrap();
            }
            leaves.push(id);
        }
        for design in [true, false] {
            let ctx = egui::Context::default();
            let mut state = State::default();
            // Two frames: the first sizes things, the second shows them settled.
            for _ in 0..2 {
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    show(
                        ui,
                        &doc,
                        &mut state,
                        Options {
                            design,
                            ..Options::default()
                        },
                    );
                });
                output.textures_delta.clear();
            }
            for id in &leaves {
                // A window or dialog has no place in the layout, so it is nowhere to be pointed at.
                let floating = doc.get(*id).is_some_and(|n| n.widget.is_floating());
                if floating && !design {
                    continue;
                }
                // What is in a menu is only drawn while the menu is open.
                let in_menu = doc
                    .parent_of(*id)
                    .and_then(|(p, _)| doc.get(p))
                    .is_some_and(|p| matches!(p.widget, angland_model::Widget::Menu { .. }));
                if in_menu && !design {
                    continue;
                }
                let rect = state.rect_of(*id);
                assert!(rect.is_some(), "design={design}: {id:?} was not drawn");
            }
            if design {
                for id in &leaves {
                    let rect = state.rect_of(*id).unwrap();
                    assert!(
                        rect.width() > 0.0 && rect.height() > 0.0,
                        "design: {:?} has no size ({rect:?})",
                        doc.get(*id).unwrap().name
                    );
                }
            }
        }
    }
}
