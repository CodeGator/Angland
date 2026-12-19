//! The program's own controls, which `ui/form.ron` places as Custom widgets.
//!
//! Each is called as `function(ui, profile)`: `ui` is where the control goes, and `profile` is the
//! program's own `Profile`, the same value the form's other widgets read and write.

use egui::{Color32, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::Profile;

/// A row of five stars; clicking one sets `profile.rating` to its number (clicking the star that is
/// already the rating clears it).
pub(crate) fn star_rating(ui: &mut Ui, profile: &mut Profile) {
    ui.horizontal(|ui| {
        for star in 1..=5u8 {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
            if response.clicked() {
                profile.rating = if profile.rating == star { 0 } else { star };
            }
            let filled = star <= profile.rating;
            let color = if filled {
                Color32::from_rgb(240, 180, 20)
            } else if response.hovered() {
                ui.visuals().widgets.hovered.fg_stroke.color
            } else {
                ui.visuals().weak_text_color()
            };
            // A five-pointed star as one outline, filled when it is the rating.
            let (center, outer, inner) = (rect.center(), 10.0, 4.5);
            let points: Vec<_> = (0..10)
                .map(|i| {
                    let radius = if i % 2 == 0 { outer } else { inner };
                    let angle =
                        std::f32::consts::PI * (i as f32) / 5.0 - std::f32::consts::FRAC_PI_2;
                    pos2(
                        center.x + radius * angle.cos(),
                        center.y + radius * angle.sin(),
                    )
                })
                .collect();
            ui.painter().add(egui::Shape::convex_polygon(
                points,
                if filled { color } else { Color32::TRANSPARENT },
                Stroke::new(1.5, color),
            ));
        }
        ui.label(format!("{} of 5", profile.rating));
    });
}

/// A sliding on/off switch for `profile.notifications`.
pub(crate) fn switch(ui: &mut Ui, profile: &mut Profile) {
    ui.horizontal(|ui| {
        let size = vec2(42.0, 22.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        if response.clicked() {
            profile.notifications = !profile.notifications;
        }
        let how_on = ui.ctx().animate_bool(response.id, profile.notifications);
        let track = if profile.notifications {
            ui.visuals().selection.bg_fill
        } else {
            ui.visuals().widgets.inactive.bg_fill
        };
        ui.painter().rect_filled(rect, rect.height() / 2.0, track);
        let knob_x = egui::lerp(
            rect.left() + rect.height() / 2.0..=rect.right() - rect.height() / 2.0,
            how_on,
        );
        ui.painter().circle_filled(
            pos2(knob_x, rect.center().y),
            rect.height() / 2.0 - 3.0,
            Color32::WHITE,
        );
        ui.label(if profile.notifications { "On" } else { "Off" });
    });
}
