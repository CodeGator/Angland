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
    /// A design file was picked to import components from.
    ImportOpened {
        file_name: String,
        path: Option<std::path::PathBuf>,
        text: String,
    },
    /// A `.po` file of translations was picked and read, to show in Preview.
    TranslationsOpened { file_name: String, text: String },
    /// A picture was chosen to keep in the document.
    ImageOpened { file_name: String, bytes: Vec<u8> },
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

    /// Reads the file at `path` and reports it as if it had been picked in the open dialog (for a
    /// file given on the command line, or double-clicked). Native only: a browser has no paths.
    ///
    /// Read on a thread of its own, as a slow disk or share must not hold up the first frame; the
    /// start-up screen keeps frames coming until the answer is there.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn open_path(&self, path: &std::path::Path) {
        let (tx, path) = (self.tx.clone(), path.to_owned());
        std::thread::spawn(move || {
            let event = match std::fs::read_to_string(&path) {
                Ok(text) => Event::Opened {
                    name: path
                        .file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                    path: Some(path),
                    text,
                },
                Err(e) => Event::Failed(format!("could not open {}: {e}", path.display())),
            };
            let _ = tx.send(event);
        });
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
                .add_filter("Angland UI (*.frx)", &["frx"])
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

    /// Asks the user for a design file to import the components of.
    pub(crate) fn open_import(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        spawn(async move {
            let Some(file) = rfd::AsyncFileDialog::new()
                .add_filter("Angland UI (*.frx)", &["frx"])
                .pick_file()
                .await
            else {
                return;
            };
            let bytes = file.read().await;
            let event = match String::from_utf8(bytes) {
                Ok(text) => Event::ImportOpened {
                    file_name: file.file_name(),
                    path: path_of(&file),
                    text,
                },
                Err(_) => Event::Failed(format!("{} is not a text file", file.file_name())),
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }

    /// Asks the user for a `.po` file of translations, to show the design in that language.
    pub(crate) fn open_translations(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        spawn(async move {
            let Some(file) = rfd::AsyncFileDialog::new()
                .add_filter("Translations (*.po)", &["po"])
                .pick_file()
                .await
            else {
                return;
            };
            let bytes = file.read().await;
            let event = match String::from_utf8(bytes) {
                Ok(text) => Event::TranslationsOpened {
                    file_name: file.file_name(),
                    text,
                },
                Err(_) => Event::Failed(format!("{} is not a text file", file.file_name())),
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }

    /// Asks the user for a picture to keep in the document.
    pub(crate) fn open_image(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        spawn(async move {
            let Some(file) = rfd::AsyncFileDialog::new()
                .add_filter("Pictures (*.png, *.jpg)", &["png", "jpg", "jpeg"])
                .pick_file()
                .await
            else {
                return;
            };
            let bytes = file.read().await;
            let _ = tx.send(Event::ImageOpened {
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
                .add_filter("Angland UI (*.frx)", &["frx"])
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
            let event = match angland_codegen::files::write(&dir.join("ui.rs"), &generated) {
                Ok(files) => Event::Exported {
                    folder: dir.display().to_string(),
                    files,
                },
                Err(message) => Event::Failed(format!("{message} Choose another folder.")),
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }

    /// Hands the user a file to keep: a save dialog, which in the browser is a download.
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

    /// Writes to a path already known, without asking, on a thread of its own. Native only: a
    /// browser has no paths.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn save_to(&self, ctx: &egui::Context, path: &std::path::Path, text: String) {
        let (tx, ctx, path) = (self.tx.clone(), ctx.clone(), path.to_owned());
        std::thread::spawn(move || {
            let event = match std::fs::write(&path, text) {
                Ok(()) => Event::Saved {
                    name: path
                        .file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                    path: Some(path),
                },
                Err(e) => Event::Failed(format!("could not save {}: {e}", path.display())),
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }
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
