//! Generates Rust for every file in `samples/` and for a document of every widget, into
//! `OUT_DIR`, so that compiling this crate compiles the generated code.

#[path = "src/everything.rs"]
mod everything;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let samples = manifest.join("../../samples");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets it"));
    println!("cargo:rerun-if-changed={}", samples.display());
    println!("cargo:rerun-if-changed=build.rs");

    let mut names = Vec::new();
    for entry in std::fs::read_dir(&samples).expect("the samples folder") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|e| e == "frx") {
            println!("cargo:rerun-if-changed={}", path.display());
            let name = path
                .file_stem()
                .expect("a name")
                .to_string_lossy()
                .replace('-', "_");
            let text = std::fs::read_to_string(&path).expect("readable");
            let doc = angland_model::Document::from_ron(&text)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            write(&out_dir, &name, &doc);
            names.push(name);
        }
    }
    names.sort();

    // A document with one of everything, styled and themed, which the samples don't all cover.
    let doc = everything::everything();
    write(&out_dir, "everything", &doc);
    names.push("everything".to_owned());
    write(&out_dir, "plain", &everything::plain());
    names.push("plain".to_owned());
    write(&out_dir, "images", &everything::images());
    names.push("images".to_owned());
    write(&out_dir, "hostile", &everything::hostile());
    names.push("hostile".to_owned());

    let mut all = String::new();
    for name in &names {
        let file = out_dir.join(name).join("ui.rs");
        writeln!(
            all,
            "#[path = {:?}]\npub mod {name};",
            file.to_string_lossy().replace('\\', "/")
        )
        .expect("a string");
    }
    writeln!(
        all,
        "/// The names of the generated modules.\npub const NAMES: &[&str] = &{names:?};"
    )
    .expect("a string");
    writeln!(
        all,
        "/// Runs a generated module for a few frames at `screen` and says how much room it used.\n\
         pub fn run(name: &str, ctx: &egui::Context, screen: egui::Vec2, frames: usize) -> Drawn {{\n\
         match name {{"
    )
    .expect("a string");
    for name in &names {
        writeln!(
            all,
            "{name:?} => frame_loop(ctx, screen, frames, {name}::State::default(), |ctx, ui, state| {{\n\
             {name}::apply_theme(ctx);\n\
             {name}::show(ui, state);\n\
             }}),"
        )
        .expect("a string");
    }
    writeln!(
        all,
        "other => panic!(\"no generated module {{other}}\"),\n}}\n}}"
    )
    .expect("a string");
    std::fs::write(out_dir.join("all.rs"), all).expect("writable");
}

fn write(out_dir: &Path, name: &str, doc: &angland_model::Document) {
    let folder = out_dir.join(name);
    let generated = angland_codegen::generate(doc, angland_runtime::bundled_fonts());
    for w in &generated.warnings {
        println!("cargo:warning={name}: {w}");
    }
    std::fs::create_dir_all(folder.join("fonts")).expect("creatable");
    std::fs::write(folder.join("ui.rs"), &generated.code).expect("writable");
    for font in generated.fonts.iter().chain(&generated.images) {
        let path = folder.join(&font.path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("creatable");
        std::fs::write(path, &font.data).expect("writable");
    }
}
