//! The Code view and exporting: the design as Rust.

use std::sync::Arc;

use angland_codegen::Generated;
use egui::Ui;

use crate::app::App;

impl App {
    /// The generated code for the document as it is now, made again only when it has changed.
    ///
    /// Shared, not copied: it holds the fonts' bytes, and the Code view asks every frame.
    pub(crate) fn generated(&mut self) -> Arc<Generated> {
        // The revision says when nothing could have changed the document; the comparison says
        // whether something did (the inspector borrows it mutably whether or not it edits).
        let revision = self.doc.revision();
        if let Some((doc, generated)) = &self.code
            && (self.code_revision == revision || *doc == *self.doc)
        {
            self.code_revision = revision;
            return Arc::clone(generated);
        }
        let generated = Arc::new(angland_codegen::generate(
            &self.doc,
            angland_runtime::bundled_fonts(),
        ));
        self.code = Some((self.doc.clone(), Arc::clone(&generated)));
        self.code_revision = revision;
        self.code_galley = None;
        generated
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
        let generated = self.generated();
        #[cfg(not(target_arch = "wasm32"))]
        self.files.export_folder(ctx, Generated::clone(&generated));
        #[cfg(target_arch = "wasm32")]
        {
            let mut files = vec![("ui.rs".to_owned(), generated.code.clone().into_bytes())];
            files.extend(
                generated
                    .fonts
                    .iter()
                    .map(|f| (f.path.clone(), f.data.clone())),
            );
            match crate::zip::stored(&files) {
                Some(zip) => self.files.download(ctx, "angland-ui.zip", zip),
                None => self.problem("The code and fonts are too big to put in a zip.".into()),
            }
        }
    }

    /// Offers the texts of the design, as JSON for a translator, to save.
    pub(crate) fn export_texts(&mut self, ctx: &egui::Context) {
        let json = angland_codegen::texts_json(&self.doc);
        if json
            == "{}
"
        {
            self.status = "Nothing in this design is translated: no widget has a text.".into();
            return;
        }
        self.files.download(ctx, "texts.json", json.into_bytes());
    }

    /// Offers the texts of the design, as a gettext template, to save.
    pub(crate) fn export_texts_pot(&mut self, ctx: &egui::Context) {
        if angland_codegen::texts(&self.doc).is_empty() {
            self.status = "Nothing in this design is translated: no widget has a text.".into();
            return;
        }
        let pot = angland_codegen::texts_pot(&self.doc);
        self.files.download(ctx, "texts.pot", pot.into_bytes());
    }

    /// Reads a `.po` file, so that Preview shows the design in that language.
    pub(crate) fn load_translations(&mut self, file_name: &str, text: &str) {
        match angland_codegen::parse_po(text) {
            Ok(map) if map.is_empty() => {
                self.problem(format!("{file_name} has no translations in it."));
            }
            Ok(map) => {
                self.status = format!(
                    "Preview shows {} translated text(s) from {file_name}.",
                    map.len()
                );
                self.translations = Some((file_name.to_owned(), map));
            }
            Err(why) => self.problem(format!("Could not read {file_name}: {why}.")),
        }
    }

    /// The Code view: what the design comes to as Rust, to read before it is exported.
    pub(crate) fn code_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let generated = self.generated();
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
            ui.colored_label(ui.visuals().warn_fg_color, &w.text);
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
                // Highlighting is the slow part, so its result is kept until the code, the look or
                // the width changes.
                let key = (dark, font.size.to_bits(), ui.pixels_per_point().to_bits());
                let mut cached = self.code_galley.take();
                let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, wrap: f32| {
                    let key = (key, wrap.to_bits());
                    if let Some((k, galley)) = &cached
                        && *k == key
                    {
                        return Arc::clone(galley);
                    }
                    let job = crate::highlight::layout(text.as_str(), font.clone(), dark, wrap);
                    let galley = ui.fonts_mut(|f| f.layout_job(job));
                    cached = Some((key, Arc::clone(&galley)));
                    galley
                };
                ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .font(egui::TextStyle::Monospace)
                        .code_editor()
                        .layouter(&mut layouter)
                        .desired_width(f32::INFINITY),
                );
                self.code_galley = cached;
            });
    }
}
