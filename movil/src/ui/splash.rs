use egui::{Align, Color32, Layout, Pos2, Rect, RichText, Sense, Vec2};

use crate::i18n::Tr;
use crate::theme::{Palette, alpha, draw_archivador, heading_font, lerp_color};

pub struct SplashState {
    started_at: Option<f64>,
    pub finished: bool,
}

impl Default for SplashState {
    fn default() -> Self {
        Self {
            started_at: None,
            finished: false,
        }
    }
}

impl SplashState {
    pub fn show(&mut self, ui: &mut egui::Ui, pal: &Palette, tr: &Tr) {
        let now = ui.input(|i| i.time);
        let start = *self.started_at.get_or_insert(now);
        let elapsed = (now - start).max(0.0) as f32;
        if elapsed >= 2.25 {
            self.finished = true;
            return;
        }
        ui.ctx().request_repaint();

        let rect = ui.available_rect_before_wrap();
        let interact = ui.allocate_rect(rect, Sense::click());
        if interact.clicked() {
            self.finished = true;
            return;
        }

        let bg_bot = lerp_color(pal.bg, pal.primary_container, 0.45);
        let p = ui.painter();
        p.rect_filled(rect, 0, pal.bg);
        p.rect_filled(
            Rect::from_min_max(Pos2::new(rect.left(), rect.center().y), rect.right_bottom()),
            0,
            alpha(bg_bot, 0.45),
        );

        // Animación escalonada idéntica a Splash.kt
        let cab_scale = ease_out_back((elapsed / 0.45).clamp(0.0, 1.0));
        let d2 = ease_out_back(((elapsed - 0.26) / 0.45).clamp(0.0, 1.0));
        let d1 = ease_out_back(((elapsed - 0.47) / 0.45).clamp(0.0, 1.0));
        let d0 = ease_out_back(((elapsed - 0.68) / 0.45).clamp(0.0, 1.0));
        let box_alpha = ((elapsed - 0.72) / 0.38).clamp(0.0, 1.0);
        let lid_prog = ease_in_out(((elapsed - 1.08) / 0.52).clamp(0.0, 1.0));
        let title_alpha = ((elapsed - 0.85) / 0.45).clamp(0.0, 1.0);
        let tag_alpha = ((elapsed - 1.35) / 0.45).clamp(0.0, 1.0);

        let side = rect.width().min(280.0) * (0.72 + 0.28 * cab_scale);
        let cab_rect = Rect::from_center_size(
            Pos2::new(rect.center().x, rect.center().y - 54.0),
            Vec2::splat(side),
        );
        draw_archivador(p, cab_rect, [d0, d1, d2], box_alpha, lid_prog);

        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    Pos2::new(rect.left() + 24.0, cab_rect.bottom() + 8.0),
                    Pos2::new(rect.right() - 24.0, rect.bottom() - 24.0),
                ))
                .layout(Layout::top_down(Align::Center)),
            |ui| {
                let ink = alpha(pal.text, title_alpha);
                let accent = alpha(pal.primary, title_alpha);
                ui.horizontal(|ui| {
                    let gap = 0.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.label(
                        RichText::new("Disk")
                            .font(heading_font(36.0))
                            .strong()
                            .color(ink),
                    );
                    ui.label(
                        RichText::new("Pulse")
                            .font(heading_font(36.0))
                            .strong()
                            .color(accent),
                    );
                });
                ui.add_space(4.0);
                let mut sub_c: Color32 = pal.text_muted;
                sub_c = alpha(sub_c, tag_alpha);
                ui.label(
                    RichText::new(tr.splash_tagline())
                        .size(14.5)
                        .color(sub_c),
                );
            },
        );
    }
}

fn ease_out_back(t: f32) -> f32 {
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    let tm1 = t - 1.0;
    (1.0 + c3 * tm1 * tm1 * tm1 + c1 * tm1 * tm1).max(0.0)
}

fn ease_in_out(t: f32) -> f32 {
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}
