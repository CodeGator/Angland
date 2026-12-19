//! Opening and saving, the same way natively and in the browser.
//!
//! A file dialog is asynchronous: natively it runs on a thread of its own, in the browser it is a
//! task on the page. Either way its answer comes back through a channel, which the app polls once
//! a frame, so the interface never waits on a dialog.

use std::future::Future;
use std::sync::mpsc::{Receiver, Sender, channel};

/// What a file dialog came to.
#[derive(Debug)]
pub(crate) enum Event {
    /// A file was picked and read.
    Opened {
        name: String,
        path: Option<std::path::PathBuf>,
        text: String,
    },
    /// A file was written. In the browser that means the download started.
    Saved {
        name: String,
        path: Option<std::path::PathBuf>,
    },
    /// A font file was picked and read.
    FontOpened { file_name: String, bytes: Vec<u8> },
    /// The Rust code and its fonts were written to a folder.
    Exported { folder: String, files: usize },
    /// The user closed the save dialog without saving.
    SaveCancelled,
    /// Something went wrong; the text says what, for the user.
    Failed(String),
}

/// Starts dialogs and collects their answers.
pub(crate) struct Files {
    tx: Sender<Event>,
    rx: Receiver<Event>,
}

impl Files {
    pub(crate) fn new() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx }
    }

    /// A way to put an answer in by hand, for tests.
    #[cfg(test)]
    pub(crate) fn tx_for_tests(&self) -> &Sender<Event> {
        &self.tx
    }

    /// The answers that have come in since the last call.
    pub(crate) fn poll(&self) -> Vec<Event> {
        self.rx.try_iter().collect()
    }

    /// Asks the user for a file to open.
    pub(crate) fn open(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        spawn(async move {
            let Some(file) = rfd::AsyncFileDialog::new()
                .add_filter("Angland UI (*.ron)", &["ron"])
                .pick_file()
                .await
            else {
                return;
            };
            let bytes = file.read().await;
            let event = match String::from_utf8(bytes) {
                Ok(text) => Event::Opened {
                    name: file.file_name(),
                    path: path_of(&file),
                    text,
                },
                Err(_) => Event::Failed(format!("{} is not a text file", file.file_name())),
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }

    /// Asks the user for a font file to import.
    pub(crate) fn open_font(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        spawn(async move {
            let Some(file) = rfd::AsyncFileDialog::new()
                .add_filter("Fonts (*.ttf, *.otf)", &["ttf", "otf"])
                .pick_file()
                .await
            else {
                return;
            };
            let bytes = file.read().await;
            let _ = tx.send(Event::FontOpened {
                file_name: file.file_name(),
                bytes,
            });
            ctx.request_repaint();
        });
    }

    /// Asks the user where to save `text`. In the browser this downloads a file instead.
    pub(crate) fn save_as(&self, ctx: &egui::Context, text: String, suggested_name: &str) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        let suggested_name = suggested_name.to_owned();
        spawn(async move {
            let Some(file) = rfd::AsyncFileDialog::new()
                .add_filter("Angland UI (*.ron)", &["ron"])
                .set_file_name(suggested_name)
                .save_file()
                .await
            else {
                let _ = tx.send(Event::SaveCancelled);
                ctx.request_repaint();
                return;
            };
            let event = match file.write(text.as_bytes()).await {
                Ok(()) => Event::Saved {
                    name: file.file_name(),
                    path: path_of(&file),
                },
                Err(e) => Event::Failed(format!("could not save {}: {e}", file.file_name())),
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }

    /// Asks for a folder and writes the generated code and its fonts into it. Native only.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn export_folder(&self, ctx: &egui::Context, generated: angland_codegen::Generated) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        spawn(async move {
            let Some(folder) = rfd::AsyncFileDialog::new()
                .set_title("Choose the folder for ui.rs and its fonts")
                .pick_folder()
                .await
            else {
                return;
            };
            let dir = folder.path().to_owned();
            let event = match write_export(&dir, &generated) {
                Ok(files) => Event::Exported {
                    folder: dir.display().to_string(),
                    files,
                },
                Err(message) => Event::Failed(message),
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }

    /// Hands the user a file to keep. In the browser that is a download.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn download(&self, ctx: &egui::Context, name: &str, bytes: Vec<u8>) {
        let (tx, ctx, name) = (self.tx.clone(), ctx.clone(), name.to_owned());
        spawn(async move {
            let Some(file) = rfd::AsyncFileDialog::new()
                .set_file_name(name)
                .save_file()
                .await
            else {
                return;
            };
            let event = match file.write(&bytes).await {
                Ok(()) => Event::Exported {
                    folder: file.file_name(),
                    files: 1,
                },
                Err(e) => Event::Failed(format!("could not save {}: {e}", file.file_name())),
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }

    /// Writes to a path already known, without asking. Native only: a browser has no paths.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn save_to(&self, path: &std::path::Path, text: &str) {
        let event = match std::fs::write(path, text) {
            Ok(()) => Event::Saved {
                name: path
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                path: Some(path.to_owned()),
            },
            Err(e) => Event::Failed(format!("could not save {}: {e}", path.display())),
        };
        let _ = self.tx.send(event);
    }
}

/// Writes the code as `ui.rs` and the fonts under `fonts/`, and says how many files that was.
///
/// A `ui.rs` that Angland did not make is left alone: it may be someone's own.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn write_export(
    dir: &std::path::Path,
    generated: &angland_codegen::Generated,
) -> Result<usize, String> {
    let code_path = dir.join("ui.rs");
    if let Ok(existing) = std::fs::read_to_string(&code_path)
        && !existing.starts_with(angland_codegen::MARK)
    {
        return Err(format!(
            "{} already exists and was not made by Angland, so it was not replaced. Choose another folder.",
            code_path.display()
        ));
    }
    let fail = |path: &std::path::Path, e: std::io::Error| {
        format!("could not write {}: {e}", path.display())
    };
    std::fs::write(&code_path, &generated.code).map_err(|e| fail(&code_path, e))?;
    for font in &generated.fonts {
        let path = dir.join(&font.path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| fail(parent, e))?;
        }
        std::fs::write(&path, &font.data).map_err(|e| fail(&path, e))?;
    }
    Ok(1 + generated.fonts.len())
}

#[cfg(not(target_arch = "wasm32"))]
fn path_of(file: &rfd::FileHandle) -> Option<std::path::PathBuf> {
    Some(file.path().to_owned())
}

#[cfg(target_arch = "wasm32")]
fn path_of(_: &rfd::FileHandle) -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn(future: impl Future<Output = ()> + Send + 'static) {
    std::thread::spawn(move || pollster::block_on(future));
}

#[cfg(target_arch = "wasm32")]
fn spawn(future: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(future);
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("angland-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn generated() -> angland_codegen::Generated {
        angland_codegen::Generated {
            code: format!("{}\n// code\n", angland_codegen::MARK),
            fonts: vec![angland_codegen::FontFile {
                path: "fonts/a.ttf".into(),
                data: vec![0, 1, 0, 0],
            }],
            warnings: Vec::new(),
        }
    }

    #[test]
    fn an_export_writes_the_code_and_its_fonts_and_can_be_repeated() {
        let dir = temp("export");
        assert_eq!(write_export(&dir, &generated()), Ok(2));
        assert!(
            std::fs::read_to_string(dir.join("ui.rs"))
                .unwrap()
                .contains("// code")
        );
        assert_eq!(
            std::fs::read(dir.join("fonts/a.ttf")).unwrap(),
            [0, 1, 0, 0]
        );
        // Again over its own file.
        assert_eq!(write_export(&dir, &generated()), Ok(2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_ui_rs_that_is_not_ours_is_left_alone() {
        let dir = temp("theirs");
        std::fs::write(dir.join("ui.rs"), "// my own code\n").unwrap();
        let err = write_export(&dir, &generated()).unwrap_err();
        assert!(err.contains("not made by Angland"), "{err}");
        assert_eq!(
            std::fs::read_to_string(dir.join("ui.rs")).unwrap(),
            "// my own code\n"
        );
        assert!(
            !dir.join("fonts").exists(),
            "nothing else was written either"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
