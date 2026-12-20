//! Angland's document model.
//!
//! A [`Document`] is a tree of [`Node`]s, each holding one [`Widget`]. The model knows nothing of
//! egui: the designer edits it, the runtime draws it and (later) the code generator reads it.
//! It is saved as RON ([`Document::to_ron`], [`Document::from_ron`]).

mod clip;
mod component;
mod document;
mod gate;
mod history;
mod imports;
mod layout;
mod paths;
mod shortcut;
mod style;
mod theme;
mod widget;

pub use clip::is_clip;
pub use component::{
    Arg, Component, ComponentId, MAX_COMPONENTS, MAX_EXPANDED_NODES, MAX_PARAMS, Param, ParamKind,
    is_param_name,
};
pub use document::{Document, Error, FORMAT_VERSION, Node, NodeId};
pub use document::{
    EmbeddedImage, MAX_DEPTH, MAX_FILE_BYTES, MAX_FONTS, MAX_IMAGE_BYTES, MAX_IMAGE_SIDE,
    image_extension, image_size,
};
pub use gate::{Condition, Gate, Test, ValueKind};
pub use history::History;
pub use imports::{Import, ImportedName, MAX_IMPORTS};
pub use layout::{Align, Content, Layout, Sides, Size};
pub use paths::{is_binding_path, is_function_path, is_type_path, is_variant_name};
pub use shortcut::{Shortcut, parse_shortcut};
pub use style::{Border, Style};
pub use theme::{
    BUNDLED_FONTS, Base, DEFAULT_FONT, EmbeddedFont, MAX_FONT_BYTES, Rgb, TextSizes, Theme,
    bundled_font_files,
};
pub use widget::{
    Category, Flow, Kind, NumberType, PanelSide, Prop, Run, TextLook, TextRole, Widget,
};
