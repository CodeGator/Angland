//! The Code view and exporting: the design as Rust.

use angland_codegen::Generated;
use egui::Ui;

use crate::app::App;

impl App {
    /// The generated code for the document as it is now, made again only when it has changed.
    fn generated(&mut self) -> &Generated {
        let stale = self.code.as_ref().is_none_or(|(doc, _)| *doc != self.doc);
        if stale {
            let generated = angland_codegen::generate(&self.doc, angland_runtime::bundled_fonts());
            self.code = Some((self.doc.clone(), generated));
        }
        &self.code.as_ref().expect("made just above").1
    }

    /// Puts the generated code on the clipboard.
    pub(crate) fn copy_code(&mut self, ctx: &egui::Context) {
        let code = self.generated().code.clone();
        ctx.copy_text(code);
        self.status = "Copied the Rust code. Fonts it uses are not copied: use Export.".into();
    }

    /// Writes the generated code and its fonts to a folder the user picks (in the browser, a zip
    /// to download).
    pub(crate) fn export_rust(&mut self, ctx: &egui::Context) {
        let generated = self.generated().clone();
        #[cfg(not(target_arch = "wasm32"))]
        self.files.export_folder(ctx, generated);
        #[cfg(target_arch = "wasm32")]
        {
            let mut files = vec![("ui.rs".to_owned(), generated.code.into_bytes())];
            files.extend(generated.fonts.into_iter().map(|f| (f.path, f.data)));
            match crate::zip::stored(&files) {
                Some(zip) => self.files.download(ctx, "angland-ui.zip", zip),
                None => self.status = "The code and fonts are too big to put in a zip.".into(),
            }
        }
    }

    /// The Code view: what the design comes to as Rust, to read before it is exported.
    pub(crate) fn code_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let generated = self.generated().clone();
        ui.horizontal(|ui| {
            if ui.button("Copy").clicked() {
                self.copy_code(&ctx);
            }
            let label = if cfg!(target_arch = "wasm32") {
                "Download zip…"
            } else {
                "Export…"
            };
            if ui
                .button(label)
                .on_hover_text("ui.rs, with the fonts it uses in a fonts folder beside it")
                .clicked()
            {
                self.export_rust(&ctx);
            }
            ui.weak(format!(
                "{} lines, {} font file{}",
                generated.code.lines().count(),
                generated.fonts.len(),
                if generated.fonts.len() == 1 { "" } else { "s" }
            ));
        });
        ui.horizontal(|ui| {
            ui.label("Bindings are fields of").on_hover_text(
                "The type in your program that holds the values, such as crate::Settings. A binding like account.name is then its field. Empty: the code makes a State of its own.",
            );
            let valid = self.doc.root_type.trim().is_empty()
                || angland_model::is_type_path(self.doc.root_type.trim());
            let mut edit = egui::TextEdit::singleline(&mut self.doc.root_type)
                .hint_text("empty: a State of its own")
                .desired_width(220.0);
            if !valid {
                edit = edit.text_color(ui.visuals().error_fg_color);
            }
            ui.add(edit);
        });
        ui.horizontal(|ui| {
            ui.label("Translate text with").on_hover_text(
                "A function in your program, such as crate::translate, of type fn(&str) -> String. The code calls it with each text a user reads (labels, buttons, hints, titles, items), so the text written here is the key. Empty: the text is used as written.",
            );
            let valid = self.doc.translate_with.trim().is_empty()
                || angland_model::is_type_path(self.doc.translate_with.trim());
            let mut edit = egui::TextEdit::singleline(&mut self.doc.translate_with)
                .hint_text("empty: text as written")
                .desired_width(220.0);
            if !valid {
                edit = edit.text_color(ui.visuals().error_fg_color);
            }
            ui.add(edit);
        });
        for w in &generated.warnings {
            ui.colored_label(ui.visuals().warn_fg_color, w);
        }
        if !generated.fonts.is_empty() {
            ui.weak(format!(
                "Fonts beside the code: {}",
                generated
                    .fonts
                    .iter()
                    .map(|f| f.path.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        ui.separator();
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Read only: a `&str` is a text buffer that can't be changed, but can be selected.
                let mut text = generated.code.as_str();
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                let dark = ui.visuals().dark_mode;
                let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, wrap: f32| {
                    let job = crate::highlight::layout(text.as_str(), font.clone(), dark, wrap);
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .font(egui::TextStyle::Monospace)
                        .code_editor()
                        .layouter(&mut layouter)
                        .desired_width(f32::INFINITY),
                );
            });
    }
}
