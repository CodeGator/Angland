//! Makes the pictures of the designer for the README, drawn without a window.
//!
//! `cargo test -p angland-app readme_pictures -- --ignored` writes them to `docs/images/`.

use egui_kittest::Harness;

use crate::app::App;
use crate::dock::Pane;

const SIZE: egui::Vec2 = egui::vec2(1280.0, 800.0);

fn picture(app: App, name: &str, frames: usize) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/images")
        .join(name);
    picture_to(app, &path, frames);
}

fn picture_to(app: App, path: &std::path::Path, frames: usize) {
    let mut app = app;
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .wgpu()
        .build_ui(move |ui| app.show(ui));
    harness.ctx.set_pixels_per_point(1.0);
    // The icons of the palette and the widget list are letters of a font.
    angland_runtime::add_font_hook(&harness.ctx, |fonts| {
        egui_phosphor::add_to_fonts(fonts, egui_phosphor::Variant::Regular);
    });
    for _ in 0..frames {
        harness.step();
    }
    let image = harness.render().expect("drawn");
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
    image.save(path).expect("written");
}

fn sample(name: &str) -> angland_model::Document {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples")
        .join(name);
    angland_model::Document::from_ron(&std::fs::read_to_string(path).expect("a sample"))
        .expect("a document")
}

fn show(app: &mut App, pane: Pane) {
    if let Some(at) = app.dock.find_tab(&pane) {
        let _ = app.dock.set_active_tab(at);
    }
}

#[test]
#[ignore = "makes the pictures for the README"]
fn readme_pictures() {
    let mut app = App::blank();
    app.load_for_picture(sample("form.frx"));
    let mut create = None;
    app.doc.walk(|n| {
        if n.name == "Button 2" {
            create = Some(n.id);
        }
    });
    app.select_only(create);
    show(&mut app, Pane::Design);
    picture(app, "designer.png", 10);

    let mut app = App::blank();
    app.load_for_picture(sample("controls.frx"));
    show(&mut app, Pane::Preview);
    picture(app, "preview.png", 8);

    let mut app = App::blank();
    app.load_for_picture(sample("sign-in.frx"));
    show(&mut app, Pane::Code);
    picture(app, "code.png", 8);
}

/// Draws the user guide at some of its sections into `shots/` (which git ignores), to look at.
#[test]
#[ignore = "makes pictures of the guide to look at"]
fn guide_pictures() {
    let last = crate::guide::Guide::sections() - 1;
    for section in [0, 1, 4, 6, 9, last] {
        let mut app = App::blank();
        app.load_for_picture(sample("form.frx"));
        app.guide.open = true;
        app.guide.go_to(section);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../shots")
            .join(format!("guide-{section}.png"));
        picture_to(app, &path, 10);
    }
}
