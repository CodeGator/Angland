//! The Angland designer: a window (or a web page) for building an egui user interface by hand.
//!
//! The document and its file format are in `angland-model`; drawing it is `angland-runtime`'s job.
//! This crate is the editor around them: palette, widget tree, canvas, inspector and files.

mod about;
mod app;
mod canvas;
mod code_ui;
mod components_ui;
#[cfg(not(target_arch = "wasm32"))]
mod data_folder;
mod dock;
mod files;
mod findings;
mod guide;
mod highlight;
mod icons;
mod inspector;
mod palette;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod pictures;
mod preview;
mod problems_ui;
mod selection;
mod session;
mod settings;
mod splash;
mod theme_ui;
mod tour;
mod tree;
#[cfg(not(target_arch = "wasm32"))]
mod updates;
#[cfg(any(target_arch = "wasm32", test))]
mod zip;

pub use app::App;

/// What an update's helper has started the program to do, from its command line.
#[cfg(not(target_arch = "wasm32"))]
pub enum UpdateStart {
    /// This copy is the helper, which installs the update with the job in this file.
    Helper(std::path::PathBuf),
    /// The update is over, and this file is the helper's report on it.
    After(std::path::PathBuf),
}

/// Whether the program was started by an update (see [`UpdateStart`]).
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn update_start(args: &[std::ffi::OsString]) -> Option<UpdateStart> {
    match args {
        [flag, file] if flag == updates::install::INSTALL => Some(UpdateStart::Helper(file.into())),
        [flag, file] if flag == updates::install::AFTER => Some(UpdateStart::After(file.into())),
        _ => None,
    }
}

/// The update helper's whole work: wait for the program to close, install, start it again.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_update_helper(job: &std::path::Path) {
    updates::install::run_helper(job);
}

/// Delete what earlier updates left in the temporary files.
#[cfg(not(target_arch = "wasm32"))]
pub fn tidy_updates() {
    updates::install::tidy();
}
#[cfg(not(target_arch = "wasm32"))]
pub use data_folder::storage;
#[cfg(not(target_arch = "wasm32"))]
pub use splash::run as run_splash;
