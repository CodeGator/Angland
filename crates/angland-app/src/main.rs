//! Starts Angland: in a window natively, in a canvas on a web page in the browser.

#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let update = angland_app::update_start(&args);
    // The copy of Angland that installs an update does only that.
    if let Some(angland_app::UpdateStart::Helper(job)) = &update {
        angland_app::run_update_helper(job);
        return Ok(());
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Angland")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([800.0, 500.0]);
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/angland.png"))
    {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        persistence_path: angland_app::storage("app.ron"),
        ..Default::default()
    };
    // The splash screen is a program of its own, run to its end before the real window is made:
    // eframe shows a window as soon as it has painted once, so a window made first would flash.
    angland_app::run_splash()?;
    std::thread::spawn(angland_app::tidy_updates);
    // A file the program was started with (double-clicking a `.frx`) is opened, if it can be.
    let file = args
        .first()
        .filter(|_| update.is_none())
        .map(std::path::PathBuf::from);
    let after = match update {
        Some(angland_app::UpdateStart::After(report)) => Some(report),
        _ => None,
    };
    eframe::run_native(
        "Angland",
        options,
        Box::new(move |cc| {
            let mut app = angland_app::App::new(cc);
            if let Some(file) = &file {
                app.open_file(file);
            }
            if let Some(report) = &after {
                app.after_update(report);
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
    wasm_bindgen_futures::spawn_local(async {
        if let Err(why) = start().await {
            show_failure(&why);
        }
    });
}

#[cfg(target_arch = "wasm32")]
async fn start() -> Result<(), String> {
    use wasm_bindgen::JsCast as _;

    let canvas = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(CANVAS_ID))
        .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
        .ok_or("the page has no canvas for Angland")?;
    eframe::WebRunner::new()
        .start(
            canvas,
            eframe::WebOptions::default(),
            Box::new(|cc| Ok(Box::new(angland_app::App::new(cc)))),
        )
        .await
        .map_err(|e| format!("{e:?}"))
}

/// Says in the page why Angland did not start: a panic would only leave a blank canvas.
#[cfg(target_arch = "wasm32")]
fn show_failure(why: &str) {
    let text = format!("Angland could not start: {why}");
    web_sys::console::error_1(&text.clone().into());
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(note) = document.get_element_by_id("angland_failure").or_else(|| {
        let note = document.create_element("div").ok()?;
        note.set_id("angland_failure");
        note.set_attribute(
            "style",
            "position:absolute;inset:0;display:grid;place-items:center;color:#e88;font:16px sans-serif;",
        )
        .ok()?;
        document
            .get_element_by_id(CANVAS_ID)?
            .parent_element()?
            .append_child(&note)
            .ok()?;
        Some(note)
    }) else {
        return;
    };
    note.set_text_content(Some(&text));
}
