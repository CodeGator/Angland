//! The splash screen: a soldier of the King's Own snaps to attention, then the name appears.
//!
//! It is drawn entirely with egui's painter (no image files), so it scales to any window and
//! works natively and in the browser. Call [`Splash::show`] once per frame, before the rest of
//! the interface; it returns `false` once the splash is over (it ends by itself, or on a click
//! or key press).

use egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, vec2};

/// When (in seconds) the soldier snaps to attention.
const T_SNAP: f64 = 1.8;
/// How long the fade-out at the end lasts.
const FADE: f64 = 0.5;
/// When the whole splash is over.
const TOTAL: f64 = T_SNAP + 3.9 + FADE;

/// The splash screen's state.
#[derive(Debug, Default)]
pub(crate) struct Splash {
    start: Option<f64>,
    done: bool,
}

impl Splash {
    /// A splash that has not started yet; it starts at the first call to [`Splash::show`].
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Shows the splash in a small window of its own, while the program's window is hidden, and
    /// shows the program when it is over. Returns `true` while it is still showing.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn show(&mut self, ctx: &egui::Context) -> bool {
        if self.done {
            return false;
        }
        let now = ctx.input(|i| i.time);
        let start = *self.start.get_or_insert(now);
        let t = now - start;
        // The program's window is kept hidden (eframe shows it after its first frame whatever it
        // was built with).
        ctx.send_viewport_cmd_to(
            egui::ViewportId::ROOT,
            egui::ViewportCommand::Visible(false),
        );
        let size = vec2(640.0, 380.0);
        let mut builder = egui::ViewportBuilder::default()
            .with_title("Angland")
            .with_inner_size(size)
            .with_decorations(false)
            .with_resizable(false)
            .with_taskbar(false)
            .with_always_on_top();
        if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
            builder = builder.with_position(((monitor - size) * 0.5).to_pos2());
        }
        let mut skip = false;
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("angland_splash"),
            builder,
            |ctx, _class| {
                skip = ctx.input(|i| {
                    i.pointer.any_click()
                        || i.events
                            .iter()
                            .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
                });
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let rect = ui.max_rect();
                        let mut painter = ui.painter_at(rect);
                        painter.set_opacity(1.0 - smooth((t - (TOTAL - FADE)) / FADE));
                        draw_scene(&painter, rect, t);
                    });
            },
        );
        if skip || t >= TOTAL {
            self.done = true;
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
            ctx.request_repaint();
            return false;
        }
        ctx.request_repaint();
        true
    }

    /// In the browser there is no second window, so the splash is a card in the page's canvas,
    /// over a plain ground; the program is not drawn until it is over.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn show(&mut self, ctx: &egui::Context) -> bool {
        if self.done {
            return false;
        }
        let now = ctx.input(|i| i.time);
        let start = *self.start.get_or_insert(now);
        let t = now - start;

        let skip = ctx.input(|i| {
            i.pointer.any_click()
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
        });
        if skip || t >= TOTAL {
            self.done = true;
            ctx.request_repaint();
            return false;
        }

        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::new("angland_splash"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                // Taking the clicks keeps them from reaching the interface underneath.
                let (rect, _) =
                    ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
                let mut painter = ui.painter_at(rect);
                painter.set_opacity(1.0 - smooth((t - (TOTAL - FADE)) / FADE));
                // A card in the middle of a plain ground: the program is not drawn until the
                // splash is over.
                painter.rect_filled(rect, 0.0, rgb(10, 14, 26));
                let card = Rect::from_center_size(rect.center(), card_size(rect.size()));
                let card_painter = painter.with_clip_rect(card);
                draw_scene(&card_painter, card, t);
                painter.rect_stroke(
                    card,
                    0.0,
                    Stroke::new(1.0, rgba(180, 195, 230, 0.5)),
                    egui::StrokeKind::Outside,
                );
            });
        ctx.request_repaint();
        true
    }
}

/// The size of the splash card: 640 by 380 points, or smaller to fit a small window.
#[cfg(target_arch = "wasm32")]
fn card_size(window: egui::Vec2) -> egui::Vec2 {
    let scale = (window.x * 0.9 / 640.0)
        .min(window.y * 0.9 / 380.0)
        .min(1.0);
    vec2(640.0, 380.0) * scale
}

// ---------------------------------------------------------------- helpers

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp2(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (lerp(a.0, b.0, t), lerp(a.1, b.1, t))
}

fn smooth(x: f64) -> f32 {
    let x = x.clamp(0.0, 1.0) as f32;
    x * x * (3.0 - 2.0 * x)
}

fn fract(x: f32) -> f32 {
    x - x.floor()
}

/// A repeatable pseudo-random number in `0..=1`, so the snow and dust are the same every time.
fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
    (((x >> 22) ^ x) as f32) / (u32::MAX as f32)
}

fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// A thick line with round ends.
fn limb(p: &egui::Painter, a: Pos2, b: Pos2, w: f32, col: Color32) {
    p.line_segment([a, b], Stroke::new(w, col));
    p.circle_filled(a, w * 0.5, col);
    p.circle_filled(b, w * 0.5, col);
}

// ------------------------------------------------------------------ scene

fn draw_scene(p: &egui::Painter, rect: Rect, t: f64) {
    let w = rect.width();
    let h = rect.height();

    // Sky.
    let mut mesh = egui::Mesh::default();
    let top = rgb(10, 14, 26);
    let bot = rgb(44, 54, 78);
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bot);
    mesh.colored_vertex(rect.left_bottom(), bot);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));

    // A cold glow behind the soldier.
    let glow_c = rect.min + vec2(w * 0.29, h * 0.52);
    for i in 0..14 {
        let r = (40.0 + i as f32 * 17.0) * h / 460.0;
        p.circle_filled(glow_c, r, rgba(120, 150, 210, 0.020));
    }

    // Distant mountains, two ranges.
    let ground_y = rect.min.y + h * 0.80;
    for (layer, col, base, amp) in [
        (0u32, rgb(26, 33, 52), 0.62_f32, 0.20_f32),
        (1u32, rgb(20, 26, 42), 0.70, 0.14),
    ] {
        let n = 14u32;
        let ridge = |k: u32| {
            Pos2::new(
                rect.min.x + w * k as f32 / n as f32,
                rect.min.y + h * (base - amp * hash(k + layer * 100)),
            )
        };
        for k in 0..n {
            let (a, b) = (ridge(k), ridge(k + 1));
            p.add(Shape::convex_polygon(
                vec![a, b, Pos2::new(b.x, ground_y), Pos2::new(a.x, ground_y)],
                col,
                Stroke::NONE,
            ));
        }
    }

    // Snowy ground.
    p.rect_filled(
        Rect::from_min_max(Pos2::new(rect.min.x, ground_y), rect.max),
        0.0,
        rgb(58, 68, 90),
    );
    p.line_segment(
        [
            Pos2::new(rect.min.x, ground_y),
            Pos2::new(rect.max.x, ground_y),
        ],
        Stroke::new(2.0, rgb(120, 134, 164)),
    );

    // The soldier, shaking for a moment after the snap.
    let dt = t - T_SNAP;
    let (mut sx, mut sy) = (0.0_f32, 0.0_f32);
    if (0.0..0.6).contains(&dt) {
        let amp = 5.0 * (-9.0 * dt).exp() as f32 * h / 460.0;
        sx = (dt * 95.0).sin() as f32 * amp;
        sy = (dt * 80.0).cos() as f32 * amp * 0.6;
    }
    let origin = Pos2::new(rect.min.x + w * 0.29 + sx, ground_y + 6.0 + sy);
    draw_soldier(p, origin, h * 0.0042, t);

    // Snow.
    for i in 0..150u32 {
        let spd = 0.03 + 0.07 * hash(i * 4 + 2);
        let drift = (t as f32 * 0.6 + i as f32).sin() * 0.004;
        let x = fract(hash(i * 4) + t as f32 * 0.012 + drift);
        let y = fract(hash(i * 4 + 1) + t as f32 * spd);
        let size = (0.8 + 1.9 * hash(i * 4 + 3)) * h / 460.0;
        let a = 0.25 + 0.55 * hash(i * 4 + 3);
        p.circle_filled(
            Pos2::new(rect.min.x + x * w, rect.min.y + y * h),
            size,
            rgba(235, 240, 255, a),
        );
    }

    draw_title(p, rect, t);
}

// --------------------------------------------------------------- soldier

fn draw_soldier(p: &egui::Painter, o: Pos2, s: f32, t: f64) {
    let dt = t - T_SNAP;

    // 0 is slouched "at ease", 1 is rigid attention: a small wind-up before the snap, and an
    // overshoot after it.
    let a: f32 = if dt < -0.28 {
        0.0
    } else if dt < 0.0 {
        -0.14 * ((dt + 0.28) / 0.28 * std::f64::consts::PI).sin() as f32
    } else {
        (1.0 - (-14.0 * dt).exp() * (30.0 * dt).cos()) as f32
    };
    let slump = 1.0 - a.clamp(0.0, 1.0);
    let sway = (t as f32 * 1.6).sin() * slump;

    let at = |x: f32, y: f32| o + vec2(x * s, y * s);

    let coat = rgb(150, 28, 38);
    let coat_dark = rgb(112, 20, 30);
    let trousers = rgb(190, 196, 210);
    let gold = rgb(222, 184, 86);
    let white = rgb(236, 236, 240);
    let black = rgb(20, 20, 26);
    let skin = rgb(224, 184, 156);

    // Shadow.
    p.add(Shape::ellipse_filled(
        at(0.0, 0.5),
        vec2((14.0 + 6.0 * slump) * s, 3.6 * s),
        rgba(0, 0, 0, 0.35),
    ));

    // Legs and boots.
    let spread = lerp(15.0, 3.4, a).max(2.4);
    for side in [-1.0_f32, 1.0] {
        limb(
            p,
            at(side * 4.5, -46.0),
            at(side * spread, -7.0),
            8.0 * s,
            trousers,
        );
    }
    for side in [-1.0_f32, 1.0] {
        let cx = side * (spread + 1.5 * slump);
        p.rect_filled(
            Rect::from_center_size(at(cx, -3.4), vec2(10.0 * s, 7.0 * s)),
            2.0,
            black,
        );
        p.line_segment(
            [at(cx - 3.5, -5.8), at(cx + 1.0, -5.8)],
            Stroke::new(1.0, rgba(255, 255, 255, 0.25)),
        );
    }

    // Torso: coat, skirt, belt, cross belts, buttons, epaulettes.
    let lean = sway * 1.2;
    let sy_ = lerp(-76.0, -82.0, a);
    let sh_w = lerp(12.0, 14.5, a);
    p.add(Shape::convex_polygon(
        vec![
            at(-sh_w + lean, sy_),
            at(sh_w + lean, sy_),
            at(10.5, -47.0),
            at(-10.5, -47.0),
        ],
        coat,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![
            at(-10.5, -47.0),
            at(10.5, -47.0),
            at(12.0, -33.0),
            at(-12.0, -33.0),
        ],
        coat_dark,
        Stroke::NONE,
    ));
    p.line_segment(
        [at(-10.5, -47.5), at(10.5, -47.5)],
        Stroke::new(3.0 * s, gold),
    );
    p.line_segment(
        [at(-sh_w + 2.0 + lean, sy_ + 1.0), at(9.0, -48.0)],
        Stroke::new(3.0 * s, white),
    );
    p.line_segment(
        [at(sh_w - 2.0 + lean, sy_ + 1.0), at(-9.0, -48.0)],
        Stroke::new(3.0 * s, white),
    );
    for k in 0..5u8 {
        let f = f32::from(k) / 4.0;
        p.circle_filled(
            at(lean * (1.0 - f), lerp(sy_ + 3.0, -49.0, f)),
            1.1 * s,
            gold,
        );
    }
    for side in [-1.0_f32, 1.0] {
        p.rect_filled(
            Rect::from_center_size(
                at(side * (sh_w - 1.0) + lean, sy_ + 0.5),
                vec2(7.0 * s, 3.2 * s),
            ),
            1.0,
            gold,
        );
    }

    // Left arm (on the viewer's left) hangs at his side.
    let sh_l = at(-sh_w + 1.5 + lean, sy_ + 2.5);
    let hl = lerp2((-20.0, -49.0), (-12.8, -50.0), a);
    let hand_l = at(hl.0, hl.1);
    let mid_l = Pos2::new(
        (sh_l.x + hand_l.x) * 0.5 - (2.5 + 4.0 * slump) * s,
        (sh_l.y + hand_l.y) * 0.5,
    );
    limb(p, sh_l, mid_l, 5.6 * s, coat);
    limb(p, mid_l, hand_l, 5.2 * s, coat);
    p.circle_filled(hand_l, 3.0 * s, white);

    // Head.
    let hx = -2.6 * slump + lean * 0.9;
    let hy = lerp(-88.5, -92.5, a);
    let hc = at(hx, hy);
    limb(p, at(lean * 0.5, sy_ + 1.0), hc, 4.6 * s, skin);
    p.circle_filled(hc, 5.6 * s, skin);
    let brow_y = hy - 0.8;
    for side in [-1.0_f32, 1.0] {
        p.circle_filled(at(hx + side * 2.2, brow_y + 0.4), 0.7 * s, black);
        p.line_segment(
            [
                at(hx + side * 1.0, brow_y - 1.4 - 0.3 * slump * side),
                at(hx + side * 3.6, brow_y - 1.2 + 0.3 * slump * side),
            ],
            Stroke::new(0.8 * s, rgb(60, 40, 30)),
        );
    }
    p.line_segment(
        [at(hx - 1.6, hy + 3.6 * slump + 3.0), at(hx + 1.6, hy + 3.0)],
        Stroke::new(0.8 * s, rgb(120, 60, 56)),
    );

    // Shako and plume.
    let plume_sway = if dt > 0.0 {
        (dt * 38.0).sin() as f32 * (-5.0 * dt).exp() as f32 * 7.0
    } else {
        0.0
    } + sway * 2.0;
    let (base_l, base_r, top_y) = (hx - 7.2, hx + 7.2, hy - 24.0);
    p.add(Shape::convex_polygon(
        vec![
            at(base_l + 0.8, top_y),
            at(base_r - 0.8, top_y),
            at(base_r, hy - 5.2),
            at(base_l, hy - 5.2),
        ],
        black,
        Stroke::NONE,
    ));
    p.rect_filled(
        Rect::from_center_size(at(hx, hy - 4.8), vec2(16.5 * s, 2.0 * s)),
        1.0,
        black,
    );
    p.rect_filled(
        Rect::from_center_size(at(hx, hy - 14.0), vec2(6.0 * s, 6.5 * s)),
        1.5,
        gold,
    );
    p.circle_filled(at(hx, hy - 14.0), 1.2 * s, coat);
    p.line_segment(
        [at(base_l, hy - 7.0), at(base_r, hy - 7.0)],
        Stroke::new(1.2 * s, gold),
    );
    p.line_segment(
        [at(hx - 5.4, hy - 4.0), at(hx - 4.4, hy + 3.4)],
        Stroke::new(0.9 * s, gold),
    );
    p.line_segment(
        [at(hx + 5.4, hy - 4.0), at(hx + 4.4, hy + 3.4)],
        Stroke::new(0.9 * s, gold),
    );
    p.add(Shape::convex_polygon(
        vec![
            at(hx - 2.0, top_y + 0.5),
            at(hx + 2.0, top_y + 0.5),
            at(hx + 1.0 + plume_sway * 0.9, top_y - 12.0),
            at(hx - 0.6 + plume_sway, top_y - 14.0),
        ],
        white,
        Stroke::NONE,
    ));

    // Right arm and sword: point down at ease, straight up at attention.
    let sh_r = at(sh_w - 1.5 + lean, sy_ + 2.5);
    let hr = lerp2((19.0, -52.0), (9.5, -69.0), a);
    let hand_r = at(hr.0, hr.1);
    let elbow_off = lerp(2.0, 6.0, a.clamp(0.0, 1.0));
    let mid_r = Pos2::new(
        (sh_r.x + hand_r.x) * 0.5 + elbow_off * s,
        (sh_r.y + hand_r.y) * 0.5 + 1.5 * s,
    );
    let theta = lerp(3.0, 0.0, a);
    let dir = vec2(theta.sin(), -theta.cos());
    let perp = vec2(dir.y, -dir.x);
    let tip = hand_r + dir * 40.0 * s;
    let hilt = hand_r + dir * 3.0 * s;
    p.line_segment([hilt, tip], Stroke::new(2.8 * s, rgb(170, 180, 200)));
    p.line_segment([hilt, tip], Stroke::new(1.0 * s, rgb(245, 248, 255)));
    p.line_segment(
        [hilt - perp * 4.0 * s, hilt + perp * 4.0 * s],
        Stroke::new(1.8 * s, gold),
    );
    p.circle_filled(hand_r - dir * 3.5 * s, 1.6 * s, gold);
    limb(p, sh_r, mid_r, 5.6 * s, coat);
    limb(p, mid_r, hand_r, 5.2 * s, coat);
    p.circle_filled(hand_r, 3.0 * s, white);

    // A glint along the blade just after the snap.
    if (0.06..0.7).contains(&dt) {
        let k = ((dt - 0.06) / 0.64) as f32;
        let f = (1.0 - k) * (1.0 - k);
        let r = 14.0 * s * (0.3 + 0.7 * (k * 3.0).min(1.0));
        let c = tip - dir * 6.0 * s;
        let col = rgba(255, 255, 255, f);
        p.line_segment([c - vec2(r, 0.0), c + vec2(r, 0.0)], Stroke::new(1.6, col));
        p.line_segment([c - vec2(0.0, r), c + vec2(0.0, r)], Stroke::new(1.6, col));
        p.circle_filled(c, 2.5 * s * f, col);
    }

    // Dust from the heels.
    if dt > 0.0 && dt < 1.4 {
        for i in 0..22u32 {
            let side = if i % 2 == 0 { -1.0_f32 } else { 1.0 };
            let sp = 14.0 + 26.0 * hash(i * 3);
            let rise = 4.0 + 12.0 * hash(i * 3 + 1);
            let e = 1.0 - (-3.5 * dt as f32).exp();
            let life = (1.0 - dt as f32 / 1.4).max(0.0);
            let pos = at(side * (6.0 + sp * e), -2.0 - rise * e);
            let r = (2.0 + 6.0 * hash(i * 3 + 2)) * s * (0.5 + e);
            p.circle_filled(pos, r, rgba(210, 216, 230, 0.35 * life * life));
        }
    }
}

// ----------------------------------------------------------------- title

fn draw_title(p: &egui::Painter, rect: Rect, t: f64) {
    let k = rect.height() / 460.0;
    let cx = rect.min.x + rect.width() * 0.68;
    let cy = rect.min.y + rect.height() * 0.40;
    let (gr, gg, gb) = (222, 184, 86);

    let word = "ANGLAND";
    let font = FontId::proportional(66.0 * k);
    let spacing = 9.0 * k;
    let widths: Vec<f32> = word
        .chars()
        .map(|c| {
            p.layout_no_wrap(c.to_string(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + spacing * (widths.len() as f32 - 1.0);
    let mut x = cx - total * 0.5;

    for (i, ch) in word.chars().enumerate() {
        let start = T_SNAP + 0.55 + i as f64 * 0.07;
        let f = smooth((t - start) / 0.45);
        if f > 0.0 {
            let pos = Pos2::new(x, cy - 40.0 * k + (1.0 - f) * 16.0 * k);
            p.text(
                pos + vec2(2.0, 3.0) * k,
                Align2::LEFT_TOP,
                ch,
                font.clone(),
                rgba(0, 0, 0, 0.45 * f),
            );
            p.text(pos, Align2::LEFT_TOP, ch, font.clone(), rgba(gr, gg, gb, f));
        }
        x += widths[i] + spacing;
    }

    // A rule that grows out from the middle.
    let rk = smooth((t - (T_SNAP + 1.25)) / 0.7);
    if rk > 0.0 {
        let half = total * 0.5 * rk;
        p.line_segment(
            [
                Pos2::new(cx - half, cy + 40.0 * k),
                Pos2::new(cx + half, cy + 40.0 * k),
            ],
            Stroke::new(1.5 * k, rgba(gr, gg, gb, 0.8)),
        );
    }

    let sk = smooth((t - (T_SNAP + 1.5)) / 0.6);
    if sk > 0.0 {
        p.text(
            Pos2::new(cx, cy + 56.0 * k),
            Align2::CENTER_TOP,
            "F O R M S   D E S I G N E R",
            FontId::proportional(16.0 * k),
            rgba(190, 204, 232, sk),
        );
    }
    let ik = smooth((t - (T_SNAP + 2.1)) / 0.8);
    if ik > 0.0 {
        p.text(
            Pos2::new(cx, cy + 84.0 * k),
            Align2::CENTER_TOP,
            "By order of the Closed Council",
            FontId::proportional(12.5 * k),
            rgba(150, 164, 196, ik * 0.9),
        );
    }
}
