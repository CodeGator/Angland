//! A sample program: a form designed in Angland (`ui/form.frx`), with two controls of its own.
//!
//! Run it with `cargo run -p custom-form`.

mod controls;
// Made by build.rs, and not formatted: `cargo fmt --check` would fail on it after every build.
#[rustfmt::skip]
mod ui;
#[cfg(test)]
#[rustfmt::skip]
mod ui_tests;

use ui::Action;

/// What the form edits. The form's widgets are bound to these fields by name.
#[derive(Debug, Default)]
pub struct Profile {
    /// The "name" text box.
    pub name: String,
    /// The star control and the slider, a whole number from 0 to 5.
    pub rating: u8,
    /// The switch and the check box.
    pub notifications: bool,
}

struct App {
    profile: Profile,
    saved: Option<String>,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui::apply_theme(ui.ctx());
        egui::CentralPanel::default().show(ui, |ui| {
            for action in ui::show(ui, &mut self.profile) {
                match action {
                    Action::Save => self.saved = Some(format!("{:?}", self.profile)),
                }
            }
            if let Some(saved) = &self.saved {
                ui.separator();
                ui.label(format!("Saved: {saved}"));
            }
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Custom form")
            .with_inner_size([420.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Custom form",
        options,
        Box::new(|_cc| {
            Ok(Box::new(App {
                profile: Profile::default(),
                saved: None,
            }))
        }),
    )
}
