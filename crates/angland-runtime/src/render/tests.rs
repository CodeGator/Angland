use angland_model::{Document, Kind, NodeId, Rgb, Sides};
use egui::{Pos2, RawInput};

use super::*;

const WIDTH: f32 = 600.0;

/// A document of one widget of `kind` in the root, and its id.
fn one(kind: Kind, edit: impl FnOnce(&mut Layout)) -> (Document, NodeId) {
    let mut doc = Document::new();
    let node = doc.create(kind);
    let id = node.id;
    let mut parent = doc.root.id;
    if kind == Kind::Menu {
        // A menu only goes in a menu bar.
        let bar = doc.create(Kind::MenuBar);
        let bar_id = bar.id;
        doc.insert(parent, 0, bar).unwrap();
        parent = bar_id;
    }
    doc.insert(parent, 0, node).unwrap();
    edit(&mut doc.get_mut(id).unwrap().layout);
    (doc, id)
}

/// Draws a few frames (alignment needs two) at a known width.
fn draw(doc: &Document, options: Options) -> State {
    draw_in(doc, options, vec2(WIDTH, 400.0))
}

/// The same, in a window of the size given.
fn draw_in(doc: &Document, options: Options, screen: egui::Vec2) -> State {
    let ctx = egui::Context::default();
    let mut state = State::default();
    for _ in 0..4 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| show(ui, doc, &mut state, options));
        output.textures_delta.clear();
    }
    state
}

fn rect(state: &State, id: NodeId) -> Rect {
    state.rect_of(id).expect("drawn")
}

/// A Repeat of `rows` rows in the root, holding a check box bound to `done` and a label that is
/// shown while `done` is ticked. Returns the document and the ids of the three.
fn rows_of(rows: usize) -> (Document, NodeId, NodeId, NodeId) {
    use angland_model::{Condition, Gate, Test, Widget};
    let mut doc = Document::new();
    let root = doc.root.id;
    let mut repeat = doc.create(Kind::Repeat);
    let repeat_id = repeat.id;
    repeat.widget = Widget::Repeat {
        list: "todos".into(),
        rows,
        spacing: None,
    };
    doc.insert(root, 0, repeat).unwrap();
    let mut check = doc.create(Kind::Checkbox);
    let check_id = check.id;
    if let Widget::Checkbox { binding, .. } = &mut check.widget {
        *binding = "done".into();
    }
    doc.insert(repeat_id, 0, check).unwrap();
    let mut label = doc.create(Kind::Label);
    let label_id = label.id;
    label.visible = Gate::When(Condition {
        binding: "done".into(),
        test: Test::Ticked,
        value: String::new(),
    });
    doc.insert(repeat_id, 1, label).unwrap();
    (doc, repeat_id, check_id, label_id)
}

fn draw_with(doc: &Document, state: &mut State) {
    let ctx = egui::Context::default();
    for _ in 0..4 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, 600.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            show(ui, doc, state, Options::default());
        });
        output.textures_delta.clear();
    }
}

#[test]
fn repeated_rows_draw_the_children_once_for_each_row() {
    let height = |rows| {
        let (doc, repeat, ..) = rows_of(rows);
        rect(&draw(&doc, Options::default()), repeat).height()
    };
    let (one, three) = (height(1), height(3));
    assert!(one > 10.0, "{one}");
    assert!(
        three > one * 2.5,
        "three rows are about three times one: {three} vs {one}"
    );
}

#[test]
fn each_row_keeps_its_own_values_and_its_own_conditions() {
    let (doc, repeat, ..) = rows_of(3);
    let mut state = State::default();
    draw_with(&doc, &mut state);
    let none_ticked = rect(&state, repeat).height();
    // Tick the second row only: its label appears, and the others' do not.
    let mut state = State::default();
    state.values.flags.insert("todos[1].done".into(), true);
    draw_with(&doc, &mut state);
    let one_ticked = rect(&state, repeat).height();
    assert!(
        one_ticked > none_ticked + 10.0,
        "{one_ticked} vs {none_ticked}"
    );
    let mut all = State::default();
    for i in 0..3 {
        all.values.flags.insert(format!("todos[{i}].done"), true);
    }
    draw_with(&doc, &mut all);
    let all_ticked = rect(&all, repeat).height();
    assert!(
        ((all_ticked - none_ticked) - 3.0 * (one_ticked - none_ticked)).abs() < 2.0,
        "{all_ticked} {one_ticked} {none_ticked}"
    );
}

#[test]
fn only_the_first_row_can_be_pointed_at() {
    let (doc, repeat, check, _) = rows_of(3);
    let state = draw(&doc, Options::default());
    let (first, all) = (rect(&state, check), rect(&state, repeat));
    assert!(
        (first.top() - all.top()).abs() < 12.0,
        "the first row's check box"
    );
    assert_eq!(state.rects.iter().filter(|(id, _)| *id == check).count(), 1);
}

#[test]
fn a_fixed_size_is_the_size() {
    let (doc, id) = one(Kind::Button, |l| {
        l.width = Size::Fixed(200.0);
        l.height = Size::Fixed(48.0);
    });
    let r = rect(&draw(&doc, Options::default()), id);
    assert!((r.width() - 200.0).abs() < 1.0, "width {}", r.width());
    assert!((r.height() - 48.0).abs() < 1.0, "height {}", r.height());
}

#[test]
fn fixed_width_alone_leaves_the_height_natural() {
    let (plain, id) = one(Kind::Button, |_| {});
    let natural = rect(&draw(&plain, Options::default()), id).height();
    let (doc, id) = one(Kind::Button, |l| l.width = Size::Fixed(150.0));
    let r = rect(&draw(&doc, Options::default()), id);
    assert!((r.width() - 150.0).abs() < 1.0);
    assert!(
        (r.height() - natural).abs() < 1.0,
        "{} vs {natural}",
        r.height()
    );
}

#[test]
fn fill_takes_the_room_across_a_column() {
    let (doc, id) = one(Kind::TextEdit, |l| l.width = Size::Fill);
    let state = draw(&doc, Options::default());
    let (r, root) = (rect(&state, id), rect(&state, doc.root.id));
    assert!(
        (r.width() - root.width()).abs() < 1.0,
        "{} vs {}",
        r.width(),
        root.width()
    );
    assert!(r.width() > WIDTH * 0.8, "it really is wide: {}", r.width());
}

#[test]
fn fill_in_a_grid_is_only_natural() {
    let mut doc = Document::new();
    let grid = doc.create(Kind::Grid);
    let (grid_id, root) = (grid.id, doc.root.id);
    doc.insert(root, 0, grid).unwrap();
    let edit = doc.create(Kind::TextEdit);
    let edit_id = edit.id;
    doc.insert(grid_id, 0, edit).unwrap();
    doc.get_mut(edit_id).unwrap().layout.width = Size::Fill;
    let r = rect(&draw(&doc, Options::default()), edit_id);
    assert!(
        r.width() < WIDTH * 0.8,
        "a cell is not as wide as the window: {}",
        r.width()
    );
}

#[test]
fn a_margin_moves_the_widget_in() {
    let (plain, id) = one(Kind::Label, |_| {});
    let at = rect(&draw(&plain, Options::default()), id).min;
    let (doc, id) = one(Kind::Label, |l| {
        l.margin = Sides {
            left: 20.0,
            top: 10.0,
            right: 0.0,
            bottom: 0.0,
        };
    });
    let moved = rect(&draw(&doc, Options::default()), id).min;
    assert!((moved.x - at.x - 20.0).abs() < 1.0);
    assert!((moved.y - at.y - 10.0).abs() < 1.0);
}

#[test]
fn a_margin_pushes_the_next_widget_away() {
    let mut doc = Document::new();
    let root = doc.root.id;
    let (a, b) = (doc.create(Kind::Label), doc.create(Kind::Label));
    let (a_id, b_id) = (a.id, b.id);
    doc.insert(root, 0, a).unwrap();
    doc.insert(root, 1, b).unwrap();
    let gap = |doc: &Document| {
        let s = draw(doc, Options::default());
        rect(&s, b_id).min.y - rect(&s, a_id).max.y
    };
    let before = gap(&doc);
    doc.get_mut(a_id).unwrap().layout.margin.bottom = 30.0;
    assert!((gap(&doc) - before - 30.0).abs() < 1.0);
}

#[test]
fn padding_makes_a_layout_bigger_than_what_is_inside() {
    let mut doc = Document::new();
    let root = doc.root.id;
    let group = doc.create(Kind::Vertical);
    let (group_id, label) = (group.id, doc.create(Kind::Label));
    let label_id = label.id;
    doc.insert(root, 0, group).unwrap();
    doc.insert(group_id, 0, label).unwrap();
    let size = |doc: &Document| rect(&draw(doc, Options::default()), group_id).size();
    let bare = size(&doc);
    doc.get_mut(group_id).unwrap().layout.padding = Sides::all(10.0);
    let padded = size(&doc);
    assert!((padded.x - bare.x - 20.0).abs() < 1.0 && (padded.y - bare.y - 20.0).abs() < 1.0);
    let s = draw(&doc, Options::default());
    assert!((rect(&s, label_id).min.x - rect(&s, group_id).min.x - 10.0).abs() < 1.0);
}

#[test]
fn centred_and_right_aligned_widgets_sit_where_asked() {
    let place = |align| {
        let (doc, id) = one(Kind::Button, |l| l.align = align);
        let s = draw(&doc, Options::default());
        (rect(&s, id), rect(&s, doc.root.id))
    };
    let (left, root) = place(Align::Auto);
    let (middle, _) = place(Align::Center);
    let (right, _) = place(Align::End);
    assert!((left.min.x - root.min.x).abs() < 1.0);
    let root_middle = (root.min.x + root.max.x) / 2.0;
    assert!(
        (middle.center().x - root_middle).abs() < 1.5,
        "{middle:?} in {root:?}"
    );
    assert!(
        (right.max.x - root.max.x).abs() < 1.5,
        "{right:?} in {root:?}"
    );
}

#[test]
fn a_fixed_layout_is_that_wide_and_its_fill_children_fill_it() {
    let mut doc = Document::new();
    let root = doc.root.id;
    let group = doc.create(Kind::Group);
    let (group_id, edit) = (group.id, doc.create(Kind::TextEdit));
    let edit_id = edit.id;
    doc.insert(root, 0, group).unwrap();
    doc.insert(group_id, 0, edit).unwrap();
    doc.get_mut(group_id).unwrap().layout.width = Size::Fixed(300.0);
    doc.get_mut(edit_id).unwrap().layout.width = Size::Fill;
    let s = draw(&doc, Options::default());
    let inner = rect(&s, edit_id).width();
    assert!(
        (inner - 300.0).abs() < 1.5,
        "the content is 300 wide: {inner}"
    );
}

#[test]
fn the_canvas_shows_real_sizes() {
    // A layout holding one button is as small as the button, in design as in preview: the
    // wider place to drop on is the designer's business, not drawn.
    let mut doc = Document::new();
    let root = doc.root.id;
    let row = doc.create(Kind::Horizontal);
    let (row_id, button) = (row.id, doc.create(Kind::Button));
    let button_id = button.id;
    doc.insert(root, 0, row).unwrap();
    doc.insert(row_id, 0, button).unwrap();
    let design = draw(
        &doc,
        Options {
            design: true,
            ..Options::default()
        },
    );
    let preview = draw(&doc, Options::default());
    assert!((rect(&design, row_id).width() - rect(&design, button_id).width()).abs() < 2.0);
    assert!((rect(&design, row_id).width() - rect(&preview, row_id).width()).abs() < 2.0);
}

#[test]
fn text_size_set_on_a_layout_reaches_what_is_inside_and_not_what_is_outside() {
    let mut doc = Document::new();
    let root = doc.root.id;
    let row = doc.create(Kind::Horizontal);
    let (inside, outside) = (doc.create(Kind::Label), doc.create(Kind::Label));
    let (row_id, inside_id, outside_id) = (row.id, inside.id, outside.id);
    doc.insert(root, 0, row).unwrap();
    doc.insert(row_id, 0, inside).unwrap();
    doc.insert(root, 1, outside).unwrap();
    let before = draw(&doc, Options::default());
    doc.get_mut(row_id).unwrap().style.text_size = Some(28.0);
    let after = draw(&doc, Options::default());
    let h = |s: &State, id| s.rect_of(id).unwrap().height();
    assert!(h(&after, inside_id) > h(&before, inside_id) * 1.5);
    assert!((h(&after, outside_id) - h(&before, outside_id)).abs() < 0.5);
}

#[test]
fn a_filled_layout_keeps_its_size_and_still_draws() {
    let (mut doc, id) = one(Kind::Group, |_| {});
    let plain = draw(&doc, Options::default()).rect_of(id).unwrap();
    doc.get_mut(id).unwrap().style.fill = Some(angland_model::Rgb::new(10, 80, 10));
    let filled = draw(&doc, Options::default());
    assert!(filled.rect_of(id).is_some());
    let rect = filled.rect_of(id).unwrap();
    assert!((rect.width() - plain.width()).abs() < 1.0);
}

#[test]
fn every_kind_draws_with_every_style_set() {
    for kind in Kind::ALL {
        let (mut doc, id) = one(kind, |_| {});
        doc.get_mut(id).unwrap().style = angland_model::Style {
            text_color: Some(angland_model::Rgb::new(200, 100, 50)),
            text_size: Some(20.0),
            rounding: Some(14.0),
            fill: Some(angland_model::Rgb::new(30, 60, 90)),
            border: Some(angland_model::Border {
                color: Rgb::new(255, 255, 0),
                width: 2.0,
            }),
        };
        for design in [true, false] {
            let state = draw(
                &doc,
                Options {
                    design,
                    ..Options::default()
                },
            );
            // A window or dialog has no place in the layout when it is shown.
            if design || !kind.is_container() || !doc.get(id).unwrap().widget.is_floating() {
                assert!(state.rect_of(id).is_some(), "{kind:?}");
            }
        }
    }
}

#[test]
fn a_centred_row_keeps_the_gap_between_its_children() {
    let mut doc = Document::new();
    let root = doc.root.id;
    let mut row = doc.create(Kind::Horizontal);
    row.layout.align = angland_model::Align::Center;
    let (a, b) = (doc.create(Kind::Button), doc.create(Kind::Button));
    let (row_id, a_id, b_id) = (row.id, a.id, b.id);
    doc.insert(root, 0, row).unwrap();
    doc.insert(row_id, 0, a).unwrap();
    doc.insert(row_id, 1, b).unwrap();
    doc.theme.item_spacing = 12.0;
    let s = draw(&doc, Options::default());
    let gap = s.rect_of(b_id).unwrap().min.x - s.rect_of(a_id).unwrap().max.x;
    assert!((gap - 12.0).abs() < 1.0, "gap was {gap}");
}

#[test]
fn a_group_stacks_its_children_even_when_centred_or_in_a_row() {
    for in_row in [false, true] {
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut group = doc.create(Kind::Group);
        group.layout.align = angland_model::Align::Center;
        let (a, b) = (doc.create(Kind::Label), doc.create(Kind::Label));
        let (group_id, a_id, b_id) = (group.id, a.id, b.id);
        let parent = if in_row {
            let row = doc.create(Kind::Horizontal);
            let row_id = row.id;
            doc.insert(root, 0, row).unwrap();
            row_id
        } else {
            root
        };
        doc.insert(parent, 0, group).unwrap();
        doc.insert(group_id, 0, a).unwrap();
        doc.insert(group_id, 1, b).unwrap();
        let s = draw(&doc, Options::default());
        let (ra, rb) = (s.rect_of(a_id).unwrap(), s.rect_of(b_id).unwrap());
        assert!(
            rb.min.y >= ra.max.y - 0.5,
            "in a row: {in_row}; {ra:?} {rb:?}"
        );
    }
}

#[test]
fn a_spacer_in_a_grid_is_a_cell_and_not_a_crash() {
    let mut doc = Document::new();
    let root = doc.root.id;
    let grid = doc.create(Kind::Grid);
    let (a, gap, b) = (
        doc.create(Kind::Label),
        doc.create(Kind::Spacer),
        doc.create(Kind::Label),
    );
    let (grid_id, gap_id) = (grid.id, gap.id);
    doc.insert(root, 0, grid).unwrap();
    for (i, n) in [a, gap, b].into_iter().enumerate() {
        doc.insert(grid_id, i, n).unwrap();
    }
    let state = draw(&doc, Options::default());
    let r = state.rect_of(gap_id).unwrap();
    assert!(r.width() >= 16.0 && r.height() >= 16.0, "{r:?}");
}

/// A layout of `kind` in the root, holding `count` buttons, which `edit` may change.
fn layout_of(
    kind: Kind,
    count: usize,
    edit: impl FnOnce(&mut Node),
) -> (Document, NodeId, Vec<NodeId>) {
    let mut doc = Document::new();
    let root = doc.root.id;
    let mut layout = doc.create(kind);
    edit(&mut layout);
    let id = layout.id;
    doc.insert(root, 0, layout).unwrap();
    let mut kids = Vec::new();
    for i in 0..count {
        let b = doc.create(Kind::Button);
        kids.push(b.id);
        doc.insert(id, i, b).unwrap();
    }
    (doc, id, kids)
}

/// The gaps between a layout's edge and its first and last child, along x.
fn gaps_x(s: &State, layout: NodeId, kids: &[NodeId]) -> (f32, f32) {
    let l = s.rect_of(layout).unwrap();
    let (first, last) = (
        s.rect_of(kids[0]).unwrap(),
        s.rect_of(*kids.last().unwrap()).unwrap(),
    );
    (first.min.x - l.min.x, l.max.x - last.max.x)
}

fn gaps_y(s: &State, layout: NodeId, kids: &[NodeId]) -> (f32, f32) {
    let l = s.rect_of(layout).unwrap();
    let (first, last) = (
        s.rect_of(kids[0]).unwrap(),
        s.rect_of(*kids.last().unwrap()).unwrap(),
    );
    (first.min.y - l.min.y, l.max.y - last.max.y)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.5
}

#[test]
fn a_row_places_its_children_as_a_group_along_itself() {
    for (along, left_is_zero, right_is_zero, even) in [
        (Align::Start, true, false, false),
        (Align::Center, false, false, true),
        (Align::End, false, true, false),
    ] {
        let (doc, row, kids) = layout_of(Kind::Horizontal, 3, |n| {
            n.layout.width = Size::Fixed(400.0);
            n.layout.content.along = along;
        });
        let (left, right) = gaps_x(&draw(&doc, Options::default()), row, &kids);
        assert_eq!(near(left, 0.0), left_is_zero, "{along:?}: {left} {right}");
        assert_eq!(near(right, 0.0), right_is_zero, "{along:?}: {left} {right}");
        assert_eq!(near(left, right), even, "{along:?}: {left} {right}");
    }
}

#[test]
fn a_column_places_its_children_as_a_group_down_itself() {
    for (along, top_is_zero, bottom_is_zero, even) in [
        (Align::Start, true, false, false),
        (Align::Center, false, false, true),
        (Align::End, false, true, false),
    ] {
        let (doc, col, kids) = layout_of(Kind::Vertical, 3, |n| {
            n.layout.height = Size::Fixed(300.0);
            n.layout.content.along = along;
        });
        let (top, bottom) = gaps_y(&draw(&doc, Options::default()), col, &kids);
        assert_eq!(near(top, 0.0), top_is_zero, "{along:?}: {top} {bottom}");
        assert_eq!(
            near(bottom, 0.0),
            bottom_is_zero,
            "{along:?}: {top} {bottom}"
        );
        assert_eq!(near(top, bottom), even, "{along:?}: {top} {bottom}");
    }
}

#[test]
fn along_does_nothing_in_a_layout_with_no_size_of_its_own() {
    let (doc, row, kids) = layout_of(Kind::Horizontal, 2, |n| {
        n.layout.content.along = Align::Center;
    });
    let (left, _) = gaps_x(&draw(&doc, Options::default()), row, &kids);
    assert!(
        near(left, 0.0),
        "a natural row is as wide as its children: {left}"
    );
}

#[test]
fn a_groups_content_is_placed_inside_its_frame() {
    let (doc, group, kids) = layout_of(Kind::Group, 2, |n| {
        n.layout.width = Size::Fixed(300.0);
        n.layout.content.along = Align::Center;
        n.layout.content.across = Align::Center;
    });
    let s = draw(&doc, Options::default());
    let g = s.rect_of(group).unwrap();
    // A group is a column: across centres each child between its edges.
    for k in &kids {
        let r = s.rect_of(*k).unwrap();
        assert!(near(r.min.x - g.min.x, g.max.x - r.max.x), "{g:?} {r:?}");
    }
}

#[test]
fn margins_count_as_part_of_what_is_centred() {
    let (mut doc, row, kids) = layout_of(Kind::Horizontal, 2, |n| {
        n.layout.width = Size::Fixed(400.0);
        n.layout.content.along = Align::Center;
    });
    doc.get_mut(kids[0]).unwrap().layout.margin.left = 30.0;
    let (left, right) = gaps_x(&draw(&doc, Options::default()), row, &kids);
    assert!(
        near(left - right, 30.0),
        "the margin is inside the group: {left} {right}"
    );
}

/// A row of a label and a tall button, which `edit` sets up.
fn mixed_row(edit: impl FnOnce(&mut Node)) -> (Document, NodeId, NodeId, NodeId) {
    let mut doc = Document::new();
    let root = doc.root.id;
    let mut row = doc.create(Kind::Horizontal);
    edit(&mut row);
    let row_id = row.id;
    doc.insert(root, 0, row).unwrap();
    let label = doc.create(Kind::Label);
    let mut tall = doc.create(Kind::Button);
    tall.layout.height = Size::Fixed(80.0);
    let (l, t) = (label.id, tall.id);
    doc.insert(row_id, 0, label).unwrap();
    doc.insert(row_id, 1, tall).unwrap();
    (doc, row_id, l, t)
}

#[test]
fn a_row_lines_its_items_up_at_the_top_middle_or_bottom() {
    for (across, check) in [
        (Align::Auto, "top"),
        (Align::Center, "middle"),
        (Align::Start, "top"),
        (Align::End, "bottom"),
    ] {
        let (doc, _, label, tall) = mixed_row(|n| n.layout.content.across = across);
        let s = draw(&doc, Options::default());
        let (l, t) = (s.rect_of(label).unwrap(), s.rect_of(tall).unwrap());
        match check {
            "top" => assert!(near(l.min.y, t.min.y), "{across:?}: {l:?} {t:?}"),
            "bottom" => assert!(near(l.max.y, t.max.y), "{across:?}: {l:?} {t:?}"),
            _ => assert!(near(l.center().y, t.center().y), "{across:?}: {l:?} {t:?}"),
        }
    }
}

#[test]
fn a_widgets_own_align_beats_what_its_layout_asks() {
    // The layout says bottom; the label says top.
    let (mut doc, _, label, tall) = mixed_row(|n| n.layout.content.across = Align::End);
    doc.get_mut(label).unwrap().layout.align = Align::Start;
    let s = draw(&doc, Options::default());
    let (l, t) = (s.rect_of(label).unwrap(), s.rect_of(tall).unwrap());
    assert!(near(l.min.y, t.min.y), "{l:?} {t:?}");

    // With the layout on Auto, one widget that asks for the bottom moves alone.
    let (mut doc, _, label, tall) = mixed_row(|_| {});
    doc.get_mut(label).unwrap().layout.align = Align::End;
    let s = draw(&doc, Options::default());
    let (l, t) = (s.rect_of(label).unwrap(), s.rect_of(tall).unwrap());
    assert!(near(l.max.y, t.max.y), "{l:?} {t:?}");
}

#[test]
fn a_column_puts_its_children_left_centre_or_right_unless_they_say_otherwise() {
    for (across, want) in [
        (Align::Auto, "left"),
        (Align::Start, "left"),
        (Align::Center, "middle"),
        (Align::End, "right"),
    ] {
        let (doc, col, kids) = layout_of(Kind::Vertical, 1, |n| {
            n.layout.width = Size::Fixed(400.0);
            n.layout.content.across = across;
        });
        let (left, right) = gaps_x(&draw(&doc, Options::default()), col, &kids);
        match want {
            "left" => assert!(near(left, 0.0), "{across:?}: {left} {right}"),
            "right" => assert!(near(right, 0.0), "{across:?}: {left} {right}"),
            _ => assert!(near(left, right), "{across:?}: {left} {right}"),
        }
    }
    let (mut doc, col, kids) = layout_of(Kind::Vertical, 1, |n| {
        n.layout.width = Size::Fixed(400.0);
        n.layout.content.across = Align::End;
    });
    doc.get_mut(kids[0]).unwrap().layout.align = Align::Start;
    let (left, _) = gaps_x(&draw(&doc, Options::default()), col, &kids);
    assert!(near(left, 0.0), "its own Align wins: {left}");
}

#[test]
fn an_old_file_with_no_content_settings_draws_as_it_did() {
    // Nothing set: as egui lays a row out, which is from the top.
    let (doc, _, label, tall) = mixed_row(|_| {});
    let s = draw(&doc, Options::default());
    let (l, t) = (s.rect_of(label).unwrap(), s.rect_of(tall).unwrap());
    assert!(near(l.min.y, t.min.y), "{l:?} {t:?}");
}

/// The ids of the nodes with `name`, in the order they are in the document.
fn named(doc: &Document, name: &str) -> Vec<NodeId> {
    let mut ids = Vec::new();
    doc.walk(|n| {
        if n.name == name {
            ids.push(n.id);
        }
    });
    ids
}

#[test]
fn the_alignment_sample_shows_what_it_says() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/alignment.frx");
    let doc = Document::from_ron(&std::fs::read_to_string(path).unwrap()).unwrap();
    let s = draw_in(&doc, Options::default(), vec2(WIDTH, 1200.0));
    let rect = |name: &str| s.rect_of(named(&doc, name)[0]).unwrap();

    // The button bar is centred and the toolbar is against the right.
    let (bar, cancel, apply) = (rect("Button bar"), rect("Cancel"), rect("Apply"));
    assert!(
        near(cancel.min.x - bar.min.x, bar.max.x - apply.max.x),
        "{bar:?} {cancel:?} {apply:?}"
    );
    let (toolbar, close) = (rect("Toolbar"), rect("Close"));
    assert!(near(toolbar.max.x, close.max.x), "{toolbar:?} {close:?}");

    // Top, middle and bottom.
    let (top, tall1) = (rect("Top label"), rect("Tall 1"));
    assert!(near(top.min.y, tall1.min.y));
    let (mid, tall2) = (rect("Middle label"), rect("Tall 2"));
    assert!(near(mid.center().y, tall2.center().y));
    let (bottom, tall3) = (rect("Bottom label"), rect("Tall 3"));
    assert!(near(bottom.max.y, tall3.max.y));

    // The card's contents are centred both ways.
    let (card, welcome, start) = (rect("Card"), rect("Welcome"), rect("Get started"));
    assert!(near(welcome.center().x, card.center().x) && near(start.center().x, card.center().x));
    let (above, below) = (welcome.min.y - card.min.y, card.max.y - start.max.y);
    assert!(near(above, below), "{card:?} {welcome:?} {start:?}");

    // A column centres its children, except the one with an Align of its own.
    let (column, centred, right) = (rect("Column"), rect("Centred"), rect("Right"));
    assert!(
        near(centred.center().x, column.center().x),
        "{column:?} {centred:?}"
    );
    assert!(near(right.max.x, column.max.x), "{column:?} {right:?}");
}

#[test]
fn text_pushed_to_the_right_edge_does_not_wrap() {
    // The room left is exactly the text's width, so rounding the gap up would wrap the text.
    let mut doc = Document::new();
    let root = doc.root.id;
    let mut col = doc.create(Kind::Vertical);
    col.layout.width = Size::Fixed(400.0);
    col.layout.content.across = Align::End;
    let col_id = col.id;
    doc.insert(root, 0, col).unwrap();
    let mut labels = Vec::new();
    for (i, text) in [
        "Right, by its own Align",
        "Another line that is a bit longer",
    ]
    .into_iter()
    .enumerate()
    {
        let mut label = doc.create(Kind::Label);
        label.widget = Widget::Label {
            text: text.into(),
            role: angland_model::TextRole::Body,
            look: angland_model::TextLook::default(),
        };
        labels.push(label.id);
        doc.insert(col_id, i, label).unwrap();
    }
    let one_line = {
        let (single, id) = one(Kind::Label, |_| {});
        draw(&single, Options::default())
            .rect_of(id)
            .unwrap()
            .height()
    };
    let s = draw(&doc, Options::default());
    for id in labels {
        let r = s.rect_of(id).unwrap();
        assert!(
            near(r.height(), one_line),
            "wrapped: {r:?}, one line is {one_line}"
        );
    }
}

/// Draws a button with `shortcut` raising `go`, and presses `key` with `modifiers`; says what
/// was raised.
fn pressing(
    shortcut: &str,
    modifiers: egui::Modifiers,
    key: egui::Key,
    options: Options,
    enabled: bool,
) -> Vec<String> {
    let (mut doc, id) = one(Kind::Button, |_| {});
    if let Widget::Button {
        action,
        shortcut: s,
        ..
    } = &mut doc.get_mut(id).unwrap().widget
    {
        *action = "go".into();
        *s = shortcut.into();
    }
    let ctx = egui::Context::default();
    let mut state = State::default();
    for frame in 0..3 {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, 400.0))),
            ..Default::default()
        };
        if frame == 2 {
            input.events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers,
            });
        }
        let mut output = ctx.run_ui(input, |ui| {
            ui.add_enabled_ui(enabled, |ui| show(ui, &doc, &mut state, options));
        });
        output.textures_delta.clear();
    }
    state.fired
}

#[test]
fn a_shortcut_raises_the_action_like_a_click_but_only_in_a_running_program() {
    use egui::{Key, Modifiers};
    let run = Options::default();
    let go = vec!["go".to_owned()];
    assert_eq!(
        pressing("Ctrl+S", Modifiers::COMMAND, Key::S, run, true),
        go
    );
    assert_eq!(pressing("f5", Modifiers::NONE, Key::F5, run, true), go);
    assert_eq!(
        pressing(
            "Ctrl+Shift+4",
            Modifiers::COMMAND | Modifiers::SHIFT,
            Key::Num4,
            run,
            true
        ),
        go
    );
    // Another key, or no shortcut, or one that can't be read: nothing.
    assert!(pressing("Ctrl+S", Modifiers::COMMAND, Key::D, run, true).is_empty());
    assert!(pressing("", Modifiers::COMMAND, Key::S, run, true).is_empty());
    assert!(pressing("S", Modifiers::NONE, Key::S, run, true).is_empty());
    // Turned off, or in the designer's canvas: nothing.
    assert!(pressing("Ctrl+S", Modifiers::COMMAND, Key::S, run, false).is_empty());
    let design = Options {
        design: true,
        ..run
    };
    assert!(pressing("Ctrl+S", Modifiers::COMMAND, Key::S, design, true).is_empty());
}

#[test]
fn a_tooltip_does_not_take_the_clicks_from_its_widget() {
    let (mut doc, id) = one(Kind::Button, |_| {});
    let node = doc.get_mut(id).unwrap();
    node.tooltip = "Does it".into();
    if let Widget::Button { action, .. } = &mut node.widget {
        *action = "go".into();
    }
    let ctx = egui::Context::default();
    let mut state = State::default();
    let run = |ctx: &egui::Context, state: &mut State, events: Vec<egui::Event>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| show(ui, &doc, state, Options::default()));
        out.textures_delta.clear();
    };
    for _ in 0..2 {
        run(&ctx, &mut state, vec![]);
    }
    let at = state.rect_of(id).unwrap().center();
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    run(&ctx, &mut state, vec![egui::Event::PointerMoved(at)]);
    run(&ctx, &mut state, vec![button(true)]);
    run(&ctx, &mut state, vec![button(false)]);
    assert_eq!(state.fired, ["go"]);
}

#[test]
fn tabs_show_one_page_and_the_designer_shows_the_page_you_are_on() {
    let mut doc = Document::new();
    let root = doc.root.id;
    let tabs = doc.create(Kind::Tabs);
    let tabs_id = tabs.id;
    doc.insert(root, 0, tabs).unwrap();
    let mut pages = Vec::new();
    for (i, name) in ["One", "Two"].into_iter().enumerate() {
        let mut page = doc.create(Kind::Vertical);
        page.name = name.into();
        let id = page.id;
        doc.insert(tabs_id, i, page).unwrap();
        let label = doc.create(Kind::Label);
        pages.push((id, label.id));
        doc.insert(id, 0, label).unwrap();
    }
    let shown = draw(&doc, Options::default());
    assert!(
        shown.rect_of(pages[0].1).is_some(),
        "the first page is shown"
    );
    assert!(shown.rect_of(pages[1].1).is_none(), "and only that");

    let design = draw(
        &doc,
        Options {
            design: true,
            reveal: Some(pages[1].1),
            ..Options::default()
        },
    );
    assert!(
        design.rect_of(pages[1].1).is_some(),
        "the page of the selection"
    );
    assert!(design.rect_of(pages[0].1).is_none());
}

#[test]
fn a_window_and_a_modal_draw_their_contents_while_their_flag_is_true() {
    for kind in [Kind::Window, Kind::Modal] {
        let mut doc = Document::new();
        let root = doc.root.id;
        let mut shell = doc.create(kind);
        match &mut shell.widget {
            Widget::Window { open, .. } | Widget::Modal { open, .. } => *open = true,
            _ => {}
        }
        let shell_id = shell.id;
        doc.insert(root, 0, shell).unwrap();
        let mut label = doc.create(Kind::Label);
        if let Widget::Label { text, .. } = &mut label.widget {
            *text = "Hello there".into();
        }
        let label_id = label.id;
        doc.insert(shell_id, 0, label).unwrap();

        let state = draw(&doc, Options::default());
        let rect = state
            .rect_of(label_id)
            .unwrap_or_else(|| panic!("{kind:?}: the label is drawn"));
        assert!(
            rect.height() < 30.0 && rect.width() > 60.0,
            "{kind:?}: the label is on one line, but is {rect:?}"
        );
        // In the designer it is a box in the layout instead, and shows without a flag.
        let design = draw(
            &doc,
            Options {
                design: true,
                ..Options::default()
            },
        );
        assert!(design.rect_of(label_id).is_some());
    }
}

#[test]
fn a_panel_takes_its_edge_first_and_the_rest_is_what_is_left() {
    let mut doc = Document::new();
    let root = doc.root.id;
    // The label is listed first, the panel after it: the panel is still drawn first.
    let label = doc.create(Kind::Label);
    let label_id = label.id;
    doc.insert(root, 0, label).unwrap();
    let mut panel = doc.create(Kind::Panel);
    if let Widget::Panel { side, size, .. } = &mut panel.widget {
        *side = angland_model::PanelSide::Left;
        *size = 150.0;
    }
    let panel_id = panel.id;
    doc.insert(root, 1, panel).unwrap();
    let inside = doc.create(Kind::Button);
    let inside_id = inside.id;
    doc.insert(panel_id, 0, inside).unwrap();

    let shown = draw(&doc, Options::default());
    assert!(shown.rect_of(panel_id).is_some(), "the panel is drawn");
    let label_at = shown.rect_of(label_id).expect("the label is drawn");
    let button_at = shown
        .rect_of(inside_id)
        .expect("the panel's button is drawn");
    assert!(
        button_at.min.x < 40.0,
        "{button_at:?}: the panel is at the left edge"
    );
    assert!(
        label_at.min.x >= 140.0,
        "{label_at:?}: the label is in what the panel left"
    );

    // In the designer it is a box in the list, in order.
    let design = draw(
        &doc,
        Options {
            design: true,
            ..Options::default()
        },
    );
    assert!(design.rect_of(label_id).unwrap().min.x < 40.0);
}

#[test]
fn a_widget_is_shown_and_enabled_while_its_condition_holds() {
    use angland_model::{Condition, Gate, Test};
    let mut doc = Document::new();
    let root = doc.root.id;
    let mut name = doc.create(Kind::TextEdit);
    if let Widget::TextEdit { binding, .. } = &mut name.widget {
        *binding = "name".into();
    }
    let mut tick = doc.create(Kind::Checkbox);
    if let Widget::Checkbox { binding, .. } = &mut tick.widget {
        *binding = "more".into();
    }
    let save = doc.create(Kind::Button);
    let (save_id, name_id, tick_id) = (save.id, name.id, tick.id);
    let extra = doc.create(Kind::Label);
    let extra_id = extra.id;
    doc.insert(root, 0, name).unwrap();
    doc.insert(root, 1, tick).unwrap();
    doc.insert(root, 2, save).unwrap();
    doc.insert(root, 3, extra).unwrap();
    let condition = |binding: &str, test| {
        Gate::When(Condition {
            binding: binding.into(),
            test,
            value: String::new(),
        })
    };
    doc.get_mut(save_id).unwrap().enabled = condition("name", Test::NotEmpty);
    doc.get_mut(extra_id).unwrap().visible = condition("more", Test::Ticked);

    let ctx = egui::Context::default();
    let mut state = State::default();
    let frame = |ctx: &egui::Context, state: &mut State, options: Options| {
        for _ in 0..2 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| show(ui, &doc, state, options));
            out.textures_delta.clear();
        }
    };
    frame(&ctx, &mut state, Options::default());
    assert!(
        state.rect_of(extra_id).is_none(),
        "hidden while the box is not ticked"
    );
    assert!(state.rect_of(save_id).is_some(), "disabled is still drawn");
    let _ = (name_id, tick_id);

    state.values.flags.insert("more".into(), true);
    frame(&ctx, &mut state, Options::default());
    assert!(state.rect_of(extra_id).is_some(), "shown once it is ticked");

    // In the designer both are drawn whatever the values are.
    state.values.flags.insert("more".into(), false);
    frame(
        &ctx,
        &mut state,
        Options {
            design: true,
            ..Options::default()
        },
    );
    assert!(state.rect_of(extra_id).is_some());
}

#[test]
fn a_changed_picture_is_a_new_one_to_egui_even_at_the_same_size() {
    let ctx = egui::Context::default();
    let mut doc = Document::new();
    doc.add_image("logo", vec![1, 2, 3].into());
    let first = derived(&ctx, &doc).pictures[0].uri.clone();
    doc.images[0].data = vec![3, 2, 1].into();
    let second = derived(&ctx, &doc).pictures[0].uri.clone();
    assert_ne!(first, second);
    assert!(std::sync::Arc::ptr_eq(
        &derived(&ctx, &doc),
        &derived(&ctx, &doc)
    ));
}

/// A document nested to `MAX_DEPTH` (the label counts as a level), of `kinds` in turn, and a label in the
/// innermost.
fn nested_to_the_limit(kinds: &[Kind]) -> Document {
    let mut doc = Document::new();
    let mut parent = doc.root.id;
    for i in 0..angland_model::MAX_DEPTH - 1 {
        let layout = doc.create(kinds[i % kinds.len()]);
        let id = layout.id;
        doc.insert(parent, 0, layout).expect("room for it");
        parent = id;
    }
    let label = doc.create(Kind::Label);
    doc.insert(parent, 0, label).expect("a label goes anywhere");
    doc
}

#[test]
fn the_deepest_nesting_the_designer_allows_is_drawn_on_a_small_stack() {
    // The smallest stack a program's main thread gets (Windows': 1 MB). Layouts of every sort,
    // as each is drawn by different code.
    let doc = nested_to_the_limit(&[
        Kind::Vertical,
        Kind::Horizontal,
        Kind::Group,
        Kind::Collapsing,
        Kind::ScrollArea,
        Kind::Grid,
    ]);
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(move || {
            let state = draw(&doc, Options::default());
            assert!(!state.rects.is_empty());
            draw(
                &doc,
                Options {
                    design: true,
                    ..Options::default()
                },
            );
        })
        .expect("a thread")
        .join()
        .expect("drawing did not overflow the stack or panic");
}

/// A component "Field" (a label saying `{caption}` and a text box bound to the slot `value`, and
/// one with no binding of its own), used twice in the root: for `user.name` and `user.email`.
/// Returns the document and the two uses.
fn two_fields() -> (Document, NodeId, NodeId) {
    use angland_model::{Arg, Param, ParamKind, Widget};
    let mut doc = Document::new();
    let mut body = doc.create(Kind::Vertical);
    let mut label = doc.create(Kind::Label);
    if let Widget::Label { text, .. } = &mut label.widget {
        *text = "{caption}".into();
    }
    let mut bound = doc.create(Kind::TextEdit);
    if let Widget::TextEdit { binding, .. } = &mut bound.widget {
        *binding = "value".into();
    }
    let own = doc.create(Kind::TextEdit);
    body.children = vec![label, bound, own];
    let id = doc.add_component("Field", body).unwrap();
    doc.set_params(
        id,
        vec![
            Param {
                name: "caption".into(),
                kind: ParamKind::Text,
                default: String::new(),
            },
            Param {
                name: "value".into(),
                kind: ParamKind::Slot,
                default: String::new(),
            },
        ],
    )
    .unwrap();
    let mut ids = Vec::new();
    for (n, (caption, field)) in [("Name", "user.name"), ("Email", "user.email")]
        .into_iter()
        .enumerate()
    {
        let mut used = doc.create_use(id).unwrap();
        used.widget = Widget::Use {
            component: id,
            args: vec![
                Arg {
                    param: "caption".into(),
                    value: caption.into(),
                },
                Arg {
                    param: "value".into(),
                    value: field.into(),
                },
            ],
        };
        ids.push(used.id);
        doc.insert(doc.root.id, n, used).unwrap();
    }
    (doc, ids[0], ids[1])
}

#[test]
fn a_use_is_drawn_as_what_its_component_stands_for_and_can_only_be_pointed_at_as_the_use() {
    let (doc, first, second) = two_fields();
    let state = draw(&doc, Options::default());
    let (a, b) = (rect(&state, first), rect(&state, second));
    assert!(a.height() > 20.0 && b.height() > 20.0, "{a:?} {b:?}");
    assert!(b.min.y >= a.max.y - 0.5, "the second is under the first");
    // Nothing inside a use is a place of its own.
    let places: Vec<NodeId> = state.rects.iter().map(|(id, _)| *id).collect();
    assert_eq!(places.len(), 3, "{places:?}");
    // Pointing at the middle of a use finds the use.
    assert_eq!(state.node_at(a.center()), Some(first));
}

#[test]
fn each_use_keeps_its_own_values_under_the_fields_it_was_given() {
    let (doc, ..) = two_fields();
    let state = draw(&doc, Options::default());
    let keys: Vec<&String> = state.values.text.keys().collect();
    assert!(state.values.text.contains_key("user.name"), "{keys:?}");
    assert!(state.values.text.contains_key("user.email"), "{keys:?}");
    // The box with no binding keeps a value of its own in each use.
    let own: Vec<&&String> = keys.iter().filter(|k| k.starts_with('#')).collect();
    assert_eq!(own.len(), 2, "{keys:?}");
}

#[test]
fn a_use_of_a_component_that_is_not_there_is_drawn_without_trouble() {
    let (doc, id) = one(Kind::Use, |_| {});
    let state = draw(&doc, Options::default());
    assert!(rect(&state, id).width() > 0.0);
}

#[test]
fn a_use_has_its_own_size_and_a_hidden_use_takes_no_room() {
    use angland_model::{Gate, Size};
    let (mut doc, first, second) = two_fields();
    let before = rect(&draw(&doc, Options::default()), second).min.y;
    doc.get_mut(first).unwrap().visible = Gate::Never;
    let state = draw(&doc, Options::default());
    assert!(state.rect_of(first).is_none());
    assert!(rect(&state, second).min.y < before - 10.0);
    doc.get_mut(second).unwrap().layout.width = Size::Fixed(123.0);
    let state = draw(&doc, Options::default());
    assert!((rect(&state, second).width() - 123.0).abs() < 1.0);
}

#[test]
fn a_component_used_inside_another_is_given_what_the_outer_one_was() {
    use angland_model::{Arg, Param, ParamKind, Widget};
    let (mut doc, ..) = two_fields();
    let field = doc.components()[0].id;
    let body = doc.create(Kind::Horizontal);
    let outer = doc.add_component("Person", body).unwrap();
    doc.set_params(
        outer,
        vec![
            Param {
                name: "who".into(),
                kind: ParamKind::Slot,
                default: String::new(),
            },
            Param {
                name: "title".into(),
                kind: ParamKind::Text,
                default: "Anyone".into(),
            },
        ],
    )
    .unwrap();
    let mut inner = doc.create_use(field).unwrap();
    inner.widget = Widget::Use {
        component: field,
        args: vec![
            Arg {
                param: "caption".into(),
                value: "{title}".into(),
            },
            Arg {
                param: "value".into(),
                value: "who".into(),
            },
        ],
    };
    let outer_root = doc.component(outer).unwrap().root.id;
    doc.insert(outer_root, 0, inner).unwrap();
    let mut used = doc.create_use(outer).unwrap();
    used.widget = Widget::Use {
        component: outer,
        args: vec![Arg {
            param: "who".into(),
            value: "boss.name".into(),
        }],
    };
    let id = used.id;
    doc.insert(doc.root.id, 2, used).unwrap();
    let state = draw(&doc, Options::default());
    assert!(rect(&state, id).height() > 20.0);
    assert!(
        state.values.text.contains_key("boss.name"),
        "{:?}",
        state.values.text.keys()
    );
}

/// A menu bar of one menu holding a button, in the root. Returns the document and the ids of the
/// bar, the menu and the button.
fn menu_doc() -> (Document, NodeId, NodeId, NodeId) {
    let mut doc = Document::new();
    let root = doc.root.id;
    let bar = doc.create(Kind::MenuBar);
    let menu = doc.create(Kind::Menu);
    let item = doc.create(Kind::Button);
    let (bar_id, menu_id, item_id) = (bar.id, menu.id, item.id);
    doc.insert(root, 0, bar).unwrap();
    doc.insert(bar_id, 0, menu).unwrap();
    doc.insert(menu_id, 0, item).unwrap();
    (doc, bar_id, menu_id, item_id)
}

#[test]
fn the_designer_draws_a_menu_open_and_a_running_program_draws_it_closed() {
    let (doc, bar, menu, item) = menu_doc();
    let design = draw(
        &doc,
        Options {
            design: true,
            ..Options::default()
        },
    );
    for id in [bar, menu, item] {
        assert!(design.rect_of(id).is_some(), "{id:?} in the designer");
    }
    let running = draw(&doc, Options::default());
    assert!(running.rect_of(bar).is_some());
    assert!(running.rect_of(menu).is_some(), "the title is a button");
    assert!(
        running.rect_of(item).is_none(),
        "what is in a closed menu is not drawn"
    );
    // Open, the designer's menu is taller than the bare title.
    assert!(rect(&design, menu).height() > rect(&running, menu).height());
}

#[test]
fn a_rich_label_is_wider_with_more_text_and_taller_with_a_bigger_run() {
    use angland_model::{Run, Widget};
    let size_with = |runs: Vec<Run>| {
        let (mut doc, id) = one(Kind::RichLabel, |_| {});
        doc.get_mut(id).unwrap().widget = Widget::RichLabel { runs };
        rect(&draw(&doc, Options::default()), id).size()
    };
    let short = size_with(vec![Run::plain("Hi")]);
    let long = size_with(vec![Run::plain("Hi"), Run::plain(" and a good deal more")]);
    assert!(long.x > short.x + 40.0, "{short:?} {long:?}");
    let big = size_with(vec![Run {
        size: Some(40.0),
        ..Run::plain("Hi")
    }]);
    assert!(big.y > short.y + 10.0, "{short:?} {big:?}");
}

#[test]
fn the_first_row_of_a_table_with_a_header_is_in_the_strong_colour() {
    use angland_model::Widget;
    let mut doc = Document::new();
    let root = doc.root.id;
    let mut grid = doc.create(Kind::Grid);
    let grid_id = grid.id;
    grid.widget = Widget::Grid {
        columns: 2,
        striped: true,
        header: true,
        spacing: None,
    };
    doc.insert(root, 0, grid).unwrap();
    for (i, text) in ["Head one", "Head two", "Cell one", "Cell two"]
        .into_iter()
        .enumerate()
    {
        let mut label = doc.create(Kind::Label);
        if let Widget::Label { text: t, .. } = &mut label.widget {
            *t = text.into();
        }
        doc.insert(grid_id, i, label).unwrap();
    }
    let ctx = egui::Context::default();
    let mut state = State::default();
    let mut coloured = Vec::new();
    for _ in 0..3 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, 400.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            show(ui, &doc, &mut state, Options::default());
        });
        output.textures_delta.clear();
        coloured.clear();
        for clipped in &output.shapes {
            if let egui::Shape::Text(t) = &clipped.shape {
                coloured.push((
                    t.galley.job.text.clone(),
                    t.galley.job.sections.first().map(|s| s.format.color),
                    t.override_text_color,
                ));
            }
        }
    }
    let colour_of = |text: &str| {
        let (_, section, over) = coloured
            .iter()
            .find(|(t, _, _)| t == text)
            .unwrap_or_else(|| panic!("{text} was not drawn: {coloured:?}"));
        over.or(*section)
    };
    let strong = ctx.global_style().visuals.strong_text_color();
    assert_eq!(colour_of("Head one"), Some(strong), "{coloured:?}");
    assert_eq!(colour_of("Head two"), Some(strong), "{coloured:?}");
    assert_ne!(colour_of("Cell one"), Some(strong), "{coloured:?}");
    assert_ne!(colour_of("Cell two"), Some(strong), "{coloured:?}");
}

/// What a screen reader is told: each node of the accessibility tree that has a label, as
/// (role, label), after drawing `doc` with accessibility on.
fn announced(doc: &Document) -> Vec<(String, String)> {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut state = State::default();
    let mut found = Vec::new();
    for _ in 0..3 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, 400.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            show(ui, doc, &mut state, Options::default());
        });
        output.textures_delta.clear();
        let update = output
            .platform_output
            .accesskit_update
            .expect("accessibility is on");
        found = update
            .nodes
            .iter()
            .map(|(_, node)| {
                (
                    format!("{:?}", node.role()),
                    node.label().unwrap_or("-").to_owned(),
                )
            })
            .collect();
    }
    found
}

#[test]
fn an_accessible_name_is_what_a_screen_reader_says_for_each_widget() {
    for kind in [
        Kind::Button,
        Kind::TextEdit,
        Kind::Checkbox,
        Kind::Hyperlink,
        Kind::Slider,
        Kind::DragValue,
        Kind::ColorPicker,
        Kind::ComboBox,
        Kind::RadioGroup,
        Kind::ProgressBar,
        Kind::Image,
        Kind::Spinner,
    ] {
        let (mut doc, id) = one(kind, |_| {});
        let before = announced(&doc);
        assert!(
            !before.iter().any(|(_, l)| l == "Zebra"),
            "{kind:?} before: {before:?}"
        );
        doc.get_mut(id).unwrap().accessible_name = "Zebra".into();
        let after = announced(&doc);
        assert!(
            after.iter().any(|(_, l)| l == "Zebra"),
            "{kind:?} is not announced as Zebra: {after:?}"
        );
    }
}

#[test]
fn a_widget_labelled_by_a_label_is_announced_with_the_labels_words() {
    let mut doc = Document::new();
    let mut label = doc.create(Kind::Label);
    label.widget = angland_model::Widget::Label {
        text: "Zebra".into(),
        role: angland_model::TextRole::Body,
        look: angland_model::TextLook::default(),
    };
    let mut slider = doc.create(Kind::Slider);
    slider.labelled_by = Some(label.id);
    let (root, slider_id) = (doc.root.id, slider.id);
    doc.insert(root, 0, label).unwrap();
    doc.insert(root, 1, slider).unwrap();
    let told = announced(&doc);
    assert!(
        told.contains(&("Slider".to_owned(), "Zebra".to_owned())),
        "{told:?}"
    );
    // What is typed is said instead.
    doc.get_mut(slider_id).unwrap().accessible_name = "Quiet".into();
    let told = announced(&doc);
    assert!(
        told.contains(&("Slider".to_owned(), "Quiet".to_owned())),
        "{told:?}"
    );
}
