//! Starts Angland: in a window natively, in a canvas on a web page in the browser.

#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Angland")
        // Hidden until the splash screen, which has a window of its own, is over.
        .with_visible(false)
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([800.0, 500.0]);
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/angland.png"))
    {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    // A file the program was started with (double-clicking a `.frx`) is opened, if it can be.
    let file = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    eframe::run_native(
        "Angland",
        options,
        Box::new(move |cc| {
            let mut app = angland_app::App::new(cc);
            if let Some(file) = &file {
                app.open_file(file);
            }
            Ok(Box::new(app))
        }),
    )
}

/// The page (`web/index.html`) holds a canvas with this id.
#[cfg(target_arch = "wasm32")]
const CANVAS_ID: &str = "angland_canvas";

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast as _;

    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(CANVAS_ID))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("the page has no canvas for Angland");
        eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| Ok(Box::new(angland_app::App::new(cc)))),
            )
            .await
            .expect("Angland could not start");
    });
}
