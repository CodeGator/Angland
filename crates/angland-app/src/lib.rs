//! The Angland designer: a window (or a web page) for building an egui user interface by hand.
//!
//! The document and its file format are in `angland-model`; drawing it is `angland-runtime`'s job.
//! This crate is the editor around them: palette, widget tree, canvas, inspector and files.

mod app;
mod canvas;
mod files;
mod inspector;
mod palette;
mod theme_ui;
mod tree;

pub use app::App;
