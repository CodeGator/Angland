//! Makes `src/ui.rs`, and a test of the screen in `src/ui_tests.rs`, from the design in `ui/form.frx` whenever the design changes.

fn main() {
    angland_build::generate_with_test("ui/form.frx", "src/ui.rs", "src/ui_tests.rs")
        .expect("the form could not be generated");
}
