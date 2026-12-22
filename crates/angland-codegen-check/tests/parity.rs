//! The generated code draws what the designer draws.

#[path = "../src/everything.rs"]
mod everything;

use angland_codegen_check::{Drawn, NAMES, announced_by, label_of, run};
use angland_model::Document;
use angland_runtime::{Options, State, show};
use egui::{Context, Pos2, RawInput, Rect, Vec2};

const SCREEN: Vec2 = Vec2::new(900.0, 700.0);
const FRAMES: usize = 8;

fn document(name: &str) -> Document {
    match name {
        "everything" => return everything::everything(),
        "plain" => return everything::plain(),
        "images" => return everything::images(),
        "hostile" => return everything::hostile(),
        _ => {}
    }
    let file = name.replace('_', "-");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples");
    for candidate in [name, file.as_str()] {
        let path = dir.join(format!("{candidate}.frx"));
        if path.exists() {
            return Document::load_file_strict(&path).expect("a sample");
        }
    }
    unreachable!("{name} is not a sample")
}

/// What the designer's own drawing paints for `doc`, and how much room it uses.
fn designer(doc: &Document) -> Drawn {
    let ctx = Context::default();
    let mut state = State::default();
    let mut used = Vec2::ZERO;
    let mut found = Vec::new();
    for _ in 0..FRAMES {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            show(ui, doc, &mut state, Options::default());
            used = ui.min_rect().size();
        });
        output.textures_delta.clear();
        found.clear();
        for clipped in &output.shapes {
            flatten(&clipped.shape, &mut found);
        }
    }
    // The designer paints the ground first, across the whole screen; generated code leaves that
    // to the panel it is drawn in.
    if found
        .first()
        .is_some_and(|(r, _)| r.width() >= SCREEN.x - 1.0 && r.height() >= SCREEN.y - 1.0)
    {
        found.remove(0);
    }
    let (paints, labels) = found.into_iter().unzip();
    Drawn {
        used,
        paints,
        labels,
        announced: Vec::new(),
    }
}

fn flatten(shape: &egui::Shape, out: &mut Vec<(Rect, String)>) {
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

#[test]
fn nasty_text_survives_a_save_and_is_compiled_into_the_generated_code() {
    let doc = everything::hostile();
    let back = Document::from_ron(&doc.to_ron().unwrap()).expect("a saved document opens");
    assert_eq!(back, doc);
    assert!(
        NAMES.contains(&"hostile"),
        "its generated code is compiled in"
    );
}

#[test]
fn every_sample_was_generated_and_compiled() {
    for want in [
        "controls",
        "form",
        "sign_in",
        "bindings",
        "own_types",
        "rows",
        "translated",
        "custom",
        "everything",
        "plain",
        "images",
    ] {
        assert!(NAMES.contains(&want), "{want} in {NAMES:?}");
    }
}

#[test]
fn the_generated_code_draws_what_the_designer_does() {
    for name in NAMES {
        let doc = document(name);
        let want = designer(&doc);
        let got = run(name, &Context::default(), SCREEN, FRAMES);
        if *name == "images" {
            assert!(!got.paints.is_empty(), "{name}: nothing was drawn");
            continue;
        }
        if *name == "custom" {
            // What a custom widget looks like is up to the program: the designer draws a box where
            // it goes and the generated code calls the program's function. It only has to run.
            assert!(!got.paints.is_empty(), "{name}: nothing was drawn");
            continue;
        }
        assert!(
            (want.used - got.used).abs().max_elem() < 1.5,
            "{name}: the designer used {:?}, the generated code {:?}",
            want.used,
            got.used
        );
        assert_eq!(
            want.paints.len(),
            got.paints.len(),
            "{name}: the number of things painted"
        );
        for (i, (a, b)) in want.paints.iter().zip(&got.paints).enumerate() {
            let off = (a.min - b.min)
                .abs()
                .max_elem()
                .max((a.max - b.max).abs().max_elem());
            assert!(
                off < 1.5,
                "{name}: painted thing {i} ({} / {}) is at {a:?} in the designer and {b:?} generated",
                want.labels[i],
                got.labels[i]
            );
        }
    }
}

/// The scenario in `samples/bindings.frx`, written the way a program would use it. If the names
/// or types the generator gives change, this stops compiling.
#[test]
fn a_program_can_use_the_bindings_of_the_bindings_sample() {
    use angland_codegen_check::bindings::{Action, State};

    let mut state = State::default();
    assert_eq!(state.user_name, "");
    assert!(!state.remember);
    assert_eq!(state.volume, 60.0);
    assert_eq!(state.language, 0);

    // A program sets a value, and the widgets draw it; a click comes back as an action.
    state.user_name = "ada".into();
    state.language = 2;
    let ctx = Context::default();
    let _ = run("bindings", &ctx, SCREEN, 3);
    let action = Action::SignIn;
    assert_eq!(action, Action::SignIn);
}

#[test]
#[ignore = "a debugging aid"]
fn show_the_differences() {
    let name = std::env::var("PARITY_NAME").unwrap_or_else(|_| "alignment".into());
    let want = designer(&document(&name));
    let got = run(&name, &Context::default(), SCREEN, FRAMES);
    println!("{} vs {} paints", want.paints.len(), got.paints.len());
    for (i, (a, b)) in want.paints.iter().zip(&got.paints).enumerate() {
        let off = (a.min - b.min)
            .abs()
            .max_elem()
            .max((a.max - b.max).abs().max_elem());
        if off >= 1.5 {
            println!(
                "{i}: {} / {}: designer {a:?} generated {b:?}",
                want.labels[i], got.labels[i]
            );
        }
    }
}

#[test]
fn generated_text_goes_through_the_programs_translate_function() {
    use angland_codegen_check::{take_asked, translate};
    let _ = translate("clear");
    let _ = take_asked();
    let _ = run("translated", &Context::default(), SCREEN, 3);
    let asked = take_asked();
    // Labels, a combo box's items, a radio group's, a section title and buttons, as written.
    for text in [
        "Settings", "Volume", "Apply", "Close", "System", "More", "Low",
    ] {
        assert!(asked.iter().any(|a| a == text), "{text} in {asked:?}");
    }
    // A document that names no function never calls it.
    let _ = run("controls", &Context::default(), SCREEN, 3);
    assert!(take_asked().is_empty());
}

/// What `samples/rows.frx` generated draws for a list the program has: how much room, and how
/// many "Finished" marks.
fn rows_drawn(todos: Vec<angland_codegen_check::Todo>) -> (f32, usize) {
    use angland_codegen_check::{Todos, rows};
    let ctx = Context::default();
    let mut state = Todos { todos };
    let (mut used, mut finished) = (0.0, 0);
    for _ in 0..FRAMES {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
            ..Default::default()
        };
        let mut found = Vec::new();
        let mut output = ctx.run_ui(input, |ui| {
            rows::apply_theme(ui.ctx());
            let _ = rows::show(ui, &mut state);
            used = ui.min_rect().height();
        });
        output.textures_delta.clear();
        for clipped in &output.shapes {
            flatten(&clipped.shape, &mut found);
        }
        finished = found
            .iter()
            .filter(|(_, label)| label.contains("Finished"))
            .count();
    }
    (used, finished)
}

#[test]
fn generated_rows_follow_the_programs_list_and_each_row_has_its_own_values() {
    use angland_codegen_check::Todo;
    let todo = |done| Todo {
        done,
        title: String::new(),
    };
    let (none, _) = rows_drawn(vec![]);
    let (one, _) = rows_drawn(vec![todo(false)]);
    let (three, finished) = rows_drawn(vec![todo(false), todo(false), todo(false)]);
    assert!(none < one && one < three, "{none} {one} {three}");
    assert_eq!(finished, 0);
    // A row that is done shows its own "Finished", and only that row does.
    assert_eq!(rows_drawn(vec![todo(false), todo(true), todo(false)]).1, 1);
    assert_eq!(rows_drawn(vec![todo(true), todo(true), todo(false)]).1, 2);
}

/// What a screen reader is told by the designer's drawing of `doc`.
fn designer_announces(doc: &Document) -> Vec<String> {
    let ctx = Context::default();
    ctx.enable_accesskit();
    let mut state = State::default();
    let mut told = Vec::new();
    for _ in 0..FRAMES {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| show(ui, doc, &mut state, Options::default()));
        output.textures_delta.clear();
        told = announced_by(&output);
    }
    told
}

#[test]
fn the_generated_code_tells_a_screen_reader_what_the_designer_does() {
    for name in ["everything", "hostile", "bindings"] {
        let mut want = designer_announces(&document(name));
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut got = run(name, &ctx, SCREEN, FRAMES).announced;
        // A custom widget is the program's own drawing: the designer's box for it is named, and
        // the program's function is named only if it makes a widget of its own.
        want.retain(|t| !t.ends_with("Name of the Custom"));
        want.sort();
        got.sort();
        assert_eq!(want, got, "{name}");
    }
    // The names are really in there: a slider, a set of radio buttons and a picture.
    let ctx = Context::default();
    ctx.enable_accesskit();
    let told = run("everything", &ctx, SCREEN, FRAMES).announced;
    for want in [
        "Slider: Name of the Slider",
        "RadioGroup: Name of the Radio group",
        "Label: Name of the Image",
    ] {
        assert!(told.iter().any(|t| t == want), "{want} in {told:?}");
    }
}
