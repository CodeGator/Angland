//! Starts Angland: in a window natively, in a canvas on a web page in the browser.

#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Angland")
            // Hidden until the splash screen, which has a window of its own, is over.
            .with_visible(false)
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Angland",
        options,
        Box::new(|cc| Ok(Box::new(angland_app::App::new(cc)))),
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
