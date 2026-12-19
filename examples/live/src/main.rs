//! A sample program that draws a design from its `.frx` file and draws it again whenever the file
//! is saved, so the designer and the program can sit side by side.
//!
//! Run it with `cargo run -p live -- samples/form.frx`, open the same file in the designer, change
//! something and save.
//!
//! This draws through `angland-runtime`, so Custom widgets (the program's own functions) show only
//! as their labelled boxes, and nothing is bound to the program's own types: for those, generate
//! code instead (see `examples/custom-form`).

use std::time::Duration;

use angland_runtime::{Options, Reloader, State};

struct App {
    reloader: Reloader,
    state: State,
    fired: Vec<String>,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.reloader.poll();
        // Look at the file again soon, though nothing else is going on.
        ui.ctx().request_repaint_after(Duration::from_millis(250));
        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(error) = self.reloader.error() {
                ui.colored_label(
                    egui::Color32::LIGHT_RED,
                    format!("Not reloaded, still showing the last good design: {error}"),
                );
                ui.separator();
            }
            angland_runtime::show(
                ui,
                self.reloader.document(),
                &mut self.state,
                Options::default(),
            );
            self.fired.append(&mut self.state.fired);
            if let Some(last) = self.fired.last() {
                ui.separator();
                ui.label(format!("Last action: {last}"));
            }
        });
    }
}

fn main() -> eframe::Result {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "samples/form.frx".into());
    let reloader = match Reloader::open(&path) {
        Ok(r) => r,
        Err(message) => {
            eprintln!("error: {message}");
            std::process::exit(2);
        }
    };
    eframe::run_native(
        "Live design",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([480.0, 520.0]),
            ..Default::default()
        },
        Box::new(|_cc| {
            Ok(Box::new(App {
                reloader,
                state: State::default(),
                fired: Vec::new(),
            }))
        }),
    )
}
