//! The Angland designer: a window (or a web page) for building an egui user interface by hand.
//!
//! The document and its file format are in `angland-model`; drawing it is `angland-runtime`'s job.
//! This crate is the editor around them: palette, widget tree, canvas, inspector and files.

mod about;
mod app;
mod canvas;
mod code_ui;
mod dock;
mod files;
mod guide;
mod highlight;
mod icons;
mod inspector;
mod palette;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod pictures;
mod preview;
mod selection;
mod session;
mod splash;
mod theme_ui;
mod tree;
#[cfg(any(target_arch = "wasm32", test))]
mod zip;

pub use app::App;
#[cfg(not(target_arch = "wasm32"))]
pub use splash::run as run_splash;
