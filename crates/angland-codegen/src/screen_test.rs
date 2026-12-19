//! The test that goes with the generated code: draws the screen with `egui_kittest` and compares
//! it with a saved picture.

use angland_model::Document;

use crate::MARK;

/// The name a module gets from a file's stem: letters, digits and `_`, not starting with a digit.
#[must_use]
pub fn module_name(stem: &str) -> String {
    let mut name: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert(0, '_');
    }
    name
}

/// The Rust for a test of the screen in the module `module` (the generated code, which sits beside
/// it): one `#[test]` that draws it with a default state and compares the picture with
/// `tests/snapshots/<module>.png`.
///
/// The program needs `egui_kittest` 0.36 with its `snapshot` and `wgpu` features as a
/// dev-dependency; the first run, with `UPDATE_SNAPSHOTS=1`, saves the picture.
#[must_use]
pub fn generate_test(doc: &Document, module: &str) -> String {
    let module = module_name(module);
    let images = !doc.images.is_empty();
    let mut s = String::new();
    let mut line = |text: &str| {
        s.push_str(text);
        s.push('\n');
    };
    line(MARK);
    line("// Change the design in Angland and generate again; edits here are lost.");
    line("//");
    line("// A test of the screen: it is drawn with its default state and compared with a saved");
    line(&format!(
        "// picture, tests/snapshots/{module}.png. Needs, in Cargo.toml:"
    ));
    line("//");
    line("//     [dev-dependencies]");
    line(&format!(
        "//     egui_kittest = {{ version = \"{}\", features = [\"snapshot\", \"wgpu\"] }}",
        crate::EGUI_VERSION
    ));
    line("//");
    line("// and, beside `mod ui;`:");
    line("//");
    line(&format!(
        "//     #[cfg(test)] mod {module}_tests; // this file"
    ));
    line("//");
    line(
        "// The first run, and a run after the design changed on purpose, needs UPDATE_SNAPSHOTS=1",
    );
    line(
        "// to save the new picture. The state is `Default::default()`: a type of your own named as",
    );
    line("// the root type must implement `Default`.");
    line("");
    line("#![allow(missing_docs, unreachable_pub, unused, clippy::all, clippy::pedantic)]");
    line("");
    line(&format!("use super::{module};"));
    line("");
    line("#[test]");
    line(&format!("fn {module}_matches_its_snapshot() {{"));
    line("    let mut harness = egui_kittest::Harness::builder()");
    line("        .with_size([640.0, 480.0])");
    line("        .build_ui_state(");
    line(&format!("            |ui, state: &mut {module}::State| {{"));
    if images {
        line("                egui_extras::install_image_loaders(ui.ctx());");
    }
    line(&format!("                {module}::apply_theme(ui.ctx());"));
    line("                egui::CentralPanel::default().show(ui, |ui| {");
    line(&format!(
        "                    let _actions = {module}::show(ui, state);"
    ));
    line("                });");
    line("            },");
    line(&format!("            {module}::State::default(),"));
    line("        );");
    line(
        "    // A fixed number of frames: fonts arrive on the second, and a spinner never settles.",
    );
    line("    harness.run_steps(6);");
    line(&format!("    harness.snapshot(\"{module}\");"));
    line("}");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_names_are_valid_identifiers() {
        assert_eq!(module_name("ui"), "ui");
        assert_eq!(module_name("main-screen"), "main_screen");
        assert_eq!(module_name("2nd"), "_2nd");
        assert_eq!(module_name(""), "_");
    }

    #[test]
    fn the_test_draws_the_module_and_names_its_snapshot() {
        let text = generate_test(&Document::new(), "main-screen");
        assert!(text.starts_with(MARK));
        assert!(text.contains("use super::main_screen;"));
        assert!(text.contains("main_screen::show(ui, state)"));
        assert!(text.contains("snapshot(\"main_screen\")"));
        assert!(!text.contains("install_image_loaders(ui"), "no pictures");
    }
}
