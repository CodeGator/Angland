//! Generated Rust for the samples, compiled here, and what is needed to run it in tests.
//!
//! Nothing here is for use outside this repository's tests.

#![allow(clippy::missing_panics_doc, missing_docs)]

include!(concat!(env!("OUT_DIR"), "/all.rs"));

/// What `samples/custom.frx` calls to draw its custom widgets: the program's own code, which here
/// reads the generated state.
pub fn my_chart(ui: &mut egui::Ui, state: &mut custom::State) {
    ui.label(format!("{} points", state.points));
    ui.allocate_space(egui::vec2(60.0, 20.0));
}

/// What the `everything` document calls for its custom widgets, with a size and look of the
/// designer's placeholder so that the two can be compared.
pub fn draw_custom<S>(ui: &mut egui::Ui, _state: &mut S) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(160.0, 80.0), egui::Sense::hover());
    let color = ui.visuals().weak_text_color();
    ui.painter().rect_stroke(
        rect.shrink(0.5),
        4.0,
        egui::Stroke::new(1.0, color),
        egui::StrokeKind::Inside,
    );
    ui.painter().with_clip_rect(rect).text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "crate::draw_custom",
        egui::TextStyle::Small.resolve(ui.style()),
        color,
    );
}

std::thread_local! {
    /// The texts `translate` was asked for, on this thread.
    static ASKED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The program's translate function for `samples/translated.frx`: it answers each text as it is
/// (so the generated code draws what the designer does) and remembers what it was asked.
#[must_use]
pub fn translate(text: &str) -> String {
    ASKED.with(|a| a.borrow_mut().push(text.to_owned()));
    text.to_owned()
}

/// What `translate` has been asked for on this thread, and forgets it.
#[must_use]
pub fn take_asked() -> Vec<String> {
    ASKED.with(|a| std::mem::take(&mut *a.borrow_mut()))
}

/// An enum of the program's own, kept by a combo box in `samples/own-types.frx`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Light,
    Dark,
    Auto,
}

/// An enum kept by a radio group in the same sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Low,
    High,
}

/// The account part of [`Settings`].
#[derive(Default)]
pub struct Account {
    pub name: String,
    pub subscribed: bool,
}

/// A program's own type, which `samples/own-types.frx` binds its widgets to. Its starting values
/// are the ones that sample's widgets start with, so the designer and the generated code draw the
/// same thing.
pub struct Settings {
    pub account: Account,
    pub volume: u8,
    pub retries: i32,
    pub theme: Theme,
    pub quality: Quality,
    pub progress: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            account: Account::default(),
            volume: 50,
            retries: 3,
            theme: Theme::Light,
            quality: Quality::High,
            progress: 0.25,
        }
    }
}

/// What a run drew, to compare: how much room, and where each thing was painted on the last frame.
pub struct Drawn {
    /// The room the drawing used.
    pub used: egui::Vec2,
    /// The bounds of each shape painted, in paint order.
    pub paints: Vec<egui::Rect>,
    /// What each of those is: the words of a text, or the kind of shape.
    pub labels: Vec<String>,
    /// What a screen reader is told, as "Role: label" for each node of the accessibility tree
    /// that has a label, on the last frame. Empty unless the context had accessibility turned on.
    pub announced: Vec<String>,
}

/// The labelled nodes of an accessibility update, as [`Drawn::announced`] has them.
pub fn announced_by(output: &egui::FullOutput) -> Vec<String> {
    let Some(update) = &output.platform_output.accesskit_update else {
        return Vec::new();
    };
    update
        .nodes
        .iter()
        .filter_map(|(_, node)| Some(format!("{:?}: {}", node.role(), node.label()?)))
        .collect()
}

/// What a shape is, for telling which one differs.
pub fn label_of(shape: &egui::Shape) -> String {
    match shape {
        egui::Shape::Text(t) => format!("text {:?}", t.galley.text()),
        egui::Shape::Rect(_) => "rect".into(),
        egui::Shape::LineSegment { .. } => "line".into(),
        egui::Shape::Circle(_) => "circle".into(),
        egui::Shape::Path(_) => "path".into(),
        _ => "shape".into(),
    }
}

fn flatten(shape: &egui::Shape, out: &mut Vec<(egui::Rect, String)>) {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| flatten(s, out)),
        egui::Shape::Noop => {}
        other => {
            // A shape with nothing to show has no bounds to compare.
            let bounds = other.visual_bounding_rect();
            if bounds.is_finite() {
                out.push((bounds, label_of(other)));
            }
        }
    }
}

/// Runs `frames` frames, drawing with `draw`, and says what it drew.
fn frame_loop<S>(
    ctx: &egui::Context,
    screen: egui::Vec2,
    frames: usize,
    mut state: S,
    mut draw: impl FnMut(&egui::Context, &mut egui::Ui, &mut S),
) -> Drawn {
    let mut used = egui::Vec2::ZERO;
    let mut found = Vec::new();
    let mut announced = Vec::new();
    for _ in 0..frames {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            draw(ctx, ui, &mut state);
            used = ui.min_rect().size();
        });
        output.textures_delta.clear();
        announced = announced_by(&output);
        found.clear();
        for clipped in &output.shapes {
            flatten(&clipped.shape, &mut found);
        }
    }
    let (paints, labels) = found.into_iter().unzip();
    Drawn {
        used,
        paints,
        labels,
        announced,
    }
}

/// One row of [`Todos`], which `samples/rows.frx` binds the widgets of its repeated rows to.
#[derive(Default)]
pub struct Todo {
    pub done: bool,
    pub title: String,
}

/// A program's own type with a list, for `samples/rows.frx`. It starts with as many rows as the
/// sample's designer draws, each with the values its widgets start with.
pub struct Todos {
    pub todos: Vec<Todo>,
}

impl Default for Todos {
    fn default() -> Self {
        Self {
            todos: (0..3).map(|_| Todo::default()).collect(),
        }
    }
}
