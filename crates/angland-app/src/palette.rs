//! The palette: the kinds of widget that can be added, by category.

use angland_model::{Category, Kind};
use egui::{Button, DragAndDrop, RichText, Sense, Ui, vec2};

use crate::app::{App, Payload};

/// How tall the palette grows before it scrolls, in points. The widget list gets the rest.
const HEIGHT: f32 = 260.0;

impl App {
    /// Lists the kinds. Click one to add it, or drag it onto the canvas or the widget list.
    pub(crate) fn palette_ui(&mut self, ui: &mut Ui) {
        ui.heading("Palette");
        ui.add_space(4.0);
        self.palette_rects.clear();
        egui::ScrollArea::vertical()
            .id_salt("palette")
            .max_height(HEIGHT)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for category in Category::ALL {
                    ui.label(RichText::new(category.name()).weak().small());
                    ui.horizontal_wrapped(|ui| {
                        for kind in Kind::ALL.into_iter().filter(|k| k.category() == category) {
                            self.palette_button(ui, kind);
                        }
                    });
                    ui.add_space(2.0);
                }
            });
    }

    fn palette_button(&mut self, ui: &mut Ui, kind: Kind) {
        // The picture says what it is for anyone; the name is in the hover tip.
        let icon = RichText::new(crate::icons::of(kind)).size(20.0);
        let response = ui
            .add(
                Button::new(icon)
                    .min_size(vec2(34.0, 34.0))
                    .sense(Sense::click_and_drag()),
            )
            .on_hover_text(format!(
                "{}
Click to add, or drag onto the canvas or the widget list",
                kind.name()
            ));
        self.palette_rects.push((kind, response.rect));
        if response.drag_started() {
            DragAndDrop::set_payload(ui.ctx(), Payload::New(kind));
        }
        if response.clicked() {
            self.add_widget(kind);
        }
    }
}
