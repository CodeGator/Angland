//! Draws an Angland [`Document`](angland_model::Document) with egui.
//!
//! This is the one place that knows how each widget becomes egui calls. The designer's canvas and
//! a program that loads a saved file both use [`show`]. The designer also asks the [`State`] where
//! each widget ended up, to select it and to find where a dropped widget would go ([`design`]).

pub mod design;
mod look;
#[cfg(not(target_arch = "wasm32"))]
mod reload;
mod render;
mod state;
mod theme;

#[cfg(not(target_arch = "wasm32"))]
pub use reload::Reloader;
pub use render::{Options, show};
pub use state::{State, Values};
pub use theme::{
    FontHook, add_font_hook, bundled_fonts, check_font, family_name, style_of, style_with_base,
};
