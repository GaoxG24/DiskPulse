use std::sync::Arc;

use egui::epaint::PathShape;
use egui::{
    Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Pos2,
    Rect, Shape, Stroke, TextWrapMode, Vec2, Visuals,
};

use crate::models::{Category, FileKind, ThemePref};

const FONT_SORA: &[u8] = include_bytes!("../app/src/main/res/font/sora.ttf");
const FONT_JAKARTA: &[u8] = include_bytes!("../app/src/main/res/font/plus_jakarta_sans.ttf");

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "sora".to_owned(),
        Arc::new(FontData::from_static(FONT_SORA)),
    );
    fonts.font_data.insert(
        "jakarta".to_owned(),
        Arc::new(FontData::from_static(FONT_JAKARTA)),
    );

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .splice(0..0, ["jakarta".to_owned(), "sora".to_owned()]);
    fonts
        .families
        .insert(FontFamily::Name("sora".into()), vec!["sora".to_owned(), "jakarta".to_owned()]);

    ctx.set_fonts(fonts);
}

pub fn heading_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("sora".into()))
}

pub fn is_dark_resolved(pref: ThemePref, ctx: &egui::Context) -> bool {
    match pref {
        ThemePref::Dark => true,
        ThemePref::Light => false,
        ThemePref::System => ctx.global_style().visuals.dark_mode,
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub surface_alt: Color32,
    pub surface_high: Color32,
    pub surface_highest: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub secondary: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub tertiary: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
}

impl Palette {
    pub fn from_dark(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg: Color32::from_rgb(0x0A, 0x0F, 0x1C),
                surface: Color32::from_rgb(0x11, 0x1A, 0x2E),
                surface_alt: Color32::from_rgb(0x15, 0x20, 0x3A),
                surface_high: Color32::from_rgb(0x1C, 0x29, 0x47),
                surface_highest: Color32::from_rgb(0x25, 0x34, 0x59),
                primary: Color32::from_rgb(0x4F, 0xA8, 0xFF),
                on_primary: Color32::from_rgb(0x00, 0x22, 0x4D),
                primary_container: Color32::from_rgb(0x0B, 0x4A, 0xA8),
                on_primary_container: Color32::from_rgb(0xDC, 0xEB, 0xFF),
                secondary: Color32::from_rgb(0x2E, 0xF0, 0x8A),
                secondary_container: Color32::from_rgb(0x00, 0x6B, 0x38),
                on_secondary_container: Color32::from_rgb(0xC2, 0xFF, 0xDC),
                tertiary: Color32::from_rgb(0xFF, 0x6F, 0xA5),
                tertiary_container: Color32::from_rgb(0x9C, 0x11, 0x50),
                on_tertiary_container: Color32::from_rgb(0xFF, 0xDC, 0xE8),
                danger: Color32::from_rgb(0xFF, 0x6B, 0x74),
                warning: Color32::from_rgb(0xFF, 0xC4, 0x00),
                border: Color32::from_rgb(0x2C, 0x3A, 0x5A),
                text: Color32::from_rgb(0xEE, 0xF3, 0xFF),
                text_muted: Color32::from_rgb(0xBE, 0xCB, 0xE6),
            }
        } else {
            Self {
                dark: false,
                bg: Color32::from_rgb(0xF7, 0xFB, 0xFF),
                surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                surface_alt: Color32::from_rgb(0xED, 0xF5, 0xFF),
                surface_high: Color32::from_rgb(0xE4, 0xF0, 0xFF),
                surface_highest: Color32::from_rgb(0xD8, 0xE9, 0xFF),
                primary: Color32::from_rgb(0x00, 0x66, 0xFF),
                on_primary: Color32::WHITE,
                primary_container: Color32::from_rgb(0xD2, 0xE5, 0xFF),
                on_primary_container: Color32::from_rgb(0x00, 0x29, 0x6B),
                secondary: Color32::from_rgb(0x00, 0x99, 0x4D),
                secondary_container: Color32::from_rgb(0xB8, 0xF8, 0xD4),
                on_secondary_container: Color32::from_rgb(0x00, 0x39, 0x1C),
                tertiary: Color32::from_rgb(0xF5, 0x24, 0x6E),
                tertiary_container: Color32::from_rgb(0xFF, 0xDC, 0xE8),
                on_tertiary_container: Color32::from_rgb(0x5A, 0x00, 0x26),
                danger: Color32::from_rgb(0xE5, 0x00, 0x2B),
                warning: Color32::from_rgb(0xD9, 0x82, 0x00),
                border: Color32::from_rgb(0xC4, 0xDB, 0xFA),
                text: Color32::from_rgb(0x0B, 0x1B, 0x33),
                text_muted: Color32::from_rgb(0x33, 0x47, 0x6B),
            }
        }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut vis = if self.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        vis.panel_fill = self.bg;
        vis.window_fill = self.surface;
        vis.extreme_bg_color = self.surface_alt;
        vis.faint_bg_color = self.surface_alt;
        vis.selection.bg_fill = self.primary;
        vis.selection.stroke = Stroke::new(1.0, self.on_primary);
        vis.widgets.noninteractive.bg_fill = self.surface;
        vis.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        vis.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        vis.widgets.inactive.bg_fill = self.surface_alt;
        vis.widgets.inactive.bg_stroke = Stroke::new(1.0, self.border);
        vis.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text);
        vis.widgets.hovered.bg_fill = self.surface_high;
        vis.widgets.hovered.bg_stroke = Stroke::new(1.2, self.primary);
        vis.widgets.active.bg_fill = self.primary_container;
        ctx.set_visuals(vis);

        let mut style = (*ctx.global_style()).clone();
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(14.0, 9.0);
        ctx.set_global_style(style);
    }

    pub fn cat_color(&self, cat: Category) -> Color32 {
        match (cat, self.dark) {
            (Category::Images, true) => Color32::from_rgb(0xFF, 0x4D, 0x8D),
            (Category::Images, false) => Color32::from_rgb(0xF5, 0x00, 0x57),
            (Category::Videos, true) => Color32::from_rgb(0xB3, 0x88, 0xFF),
            (Category::Videos, false) => Color32::from_rgb(0x7C, 0x4D, 0xFF),
            (Category::Audio, true) => Color32::from_rgb(0xFF, 0x9F, 0x2E),
            (Category::Audio, false) => Color32::from_rgb(0xF5, 0x62, 0x00),
            (Category::Docs, true) => Color32::from_rgb(0x40, 0xB4, 0xFF),
            (Category::Docs, false) => Color32::from_rgb(0x00, 0x77, 0xFF),
            (Category::Apps, true) => Color32::from_rgb(0x2E, 0xF0, 0x8A),
            (Category::Apps, false) => Color32::from_rgb(0x00, 0xA8, 0x44),
            (Category::Downloads, true) => Color32::from_rgb(0xFF, 0xD6, 0x0A),
            (Category::Downloads, false) => Color32::from_rgb(0xD9, 0x82, 0x00),
        }
    }

    pub fn kind_color(&self, kind: FileKind) -> Color32 {
        match kind {
            FileKind::Image => self.cat_color(Category::Images),
            FileKind::Video => self.cat_color(Category::Videos),
            FileKind::Audio => self.cat_color(Category::Audio),
            FileKind::Doc => self.cat_color(Category::Docs),
            FileKind::Apk => self.cat_color(Category::Apps),
            FileKind::Zip => self.cat_color(Category::Downloads),
            FileKind::Folder => {
                if self.dark {
                    Color32::from_rgb(0x5A, 0xAE, 0xFF)
                } else {
                    Color32::from_rgb(0x1E, 0x8C, 0xFF)
                }
            }
            FileKind::Other => self.text_muted,
        }
    }

    pub fn other_ring_color(&self) -> Color32 {
        if self.dark {
            Color32::from_rgb(0x22, 0xE0, 0xE8)
        } else {
            Color32::from_rgb(0x00, 0xBC, 0xD4)
        }
    }
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}

pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn pill_btn<'a>(label: impl Into<egui::WidgetText>, fill: Color32) -> egui::Button<'a> {
    egui::Button::new(label)
        .fill(fill)
        .corner_radius(CornerRadius::same(16))
        .wrap_mode(TextWrapMode::Extend)
}

pub fn outline_pill_btn<'a>(
    label: impl Into<egui::WidgetText>,
    pal: &Palette,
) -> egui::Button<'a> {
    egui::Button::new(label)
        .fill(pal.surface)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(16))
        .wrap_mode(TextWrapMode::Extend)
}

pub fn draw_badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(text).size(11.0).strong().color(fg))
                    .wrap_mode(egui::TextWrapMode::Extend),
            );
        });
}

pub fn draw_barra(ui: &mut egui::Ui, frac: f32, color: Color32, height: f32, pal: &Palette) {
    let w = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), egui::Sense::hover());
    let p = ui.painter();
    let rad = CornerRadius::same((height / 2.0).ceil() as u8);
    p.rect_filled(rect, rad, pal.surface_highest);
    let f = frac.clamp(0.0, 1.0);
    if f > 0.002 {
        let fw = (rect.width() * f).max(height);
        p.rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(fw.min(rect.width()), height)),
            rad,
            color,
        );
    }
}

/// Dibuja `TarjetaHero`: degradado luminoso + siluetas de cajones al fondo + contenido.
pub fn draw_tarjeta_hero(
    ui: &mut egui::Ui,
    pal: &Palette,
    padding: i8,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let (c_left, c_right) = if pal.dark {
        (
            Color32::from_rgb(0x12, 0x29, 0x6B),
            Color32::from_rgb(0x06, 0x4D, 0x55),
        )
    } else {
        (
            Color32::from_rgb(0xD6, 0xE9, 0xFF),
            Color32::from_rgb(0xD9, 0xFC, 0xEA),
        )
    };
    let border_c = alpha(pal.primary, if pal.dark { 0.35 } else { 0.22 });
    let frame = egui::Frame::new()
        .corner_radius(CornerRadius::same(24))
        .stroke(Stroke::new(1.0, border_c))
        .inner_margin(Margin::same(padding));

    let bg_idx = ui.painter().add(Shape::Noop);
    let inner_w = (ui.available_width() - (padding as f32) * 2.0 - 2.0).max(80.0);
    let resp = frame.show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_width(inner_w);
            add_contents(ui);
        });
    });
    let rect = resp.response.rect;

    // Fondo diagonal azul-menta + siluetas de cajones SIEMPRE detrás del contenido en Shape::Vec
    let mut bg_shapes = Vec::with_capacity(12);
    bg_shapes.push(Shape::rect_filled(
        rect,
        CornerRadius::same(24),
        lerp_color(c_left, c_right, 0.35),
    ));

    let sil_w = 112.0;
    let sil_h = 40.0;
    let base_x = rect.right() - sil_w * 0.72;
    let angle = -12.0_f32.to_radians();
    let pivot = Pos2::new(base_x + sil_w * 0.5, rect.top());
    for i in 0..3 {
        let dy = -6.0 + (i as f32) * (sil_h + 7.0);
        let box_rect = Rect::from_min_size(Pos2::new(base_x, rect.top() + dy), Vec2::new(sil_w, sil_h));
        let col = alpha(pal.primary, 0.12 - (i as f32) * 0.025);
        if let Some(sh) = rotated_rect_clipped(box_rect, pivot, angle, col, rect) {
            bg_shapes.push(sh);
        }
        let handle = Rect::from_min_size(
            Pos2::new(base_x + sil_w * 0.18, rect.top() + dy + sil_h * 0.28),
            Vec2::new(sil_w * 0.28, 5.0),
        );
        if let Some(sh) = rotated_rect_clipped(handle, pivot, angle, alpha(pal.primary, 0.20), rect) {
            bg_shapes.push(sh);
        }
    }
    bg_shapes.push(Shape::rect_stroke(
        rect,
        CornerRadius::same(24),
        Stroke::new(1.0, border_c),
        egui::StrokeKind::Inside,
    ));

    ui.painter().set(bg_idx, Shape::Vec(bg_shapes));
}

fn rotated_rect_clipped(
    r: Rect,
    pivot: Pos2,
    rad: f32,
    color: Color32,
    clip: Rect,
) -> Option<Shape> {
    let (s, c) = rad.sin_cos();
    let rot = |pt: Pos2| {
        let dx = pt.x - pivot.x;
        let dy = pt.y - pivot.y;
        Pos2::new(
            (pivot.x + dx * c - dy * s).clamp(clip.left() + 2.0, clip.right() - 2.0),
            (pivot.y + dx * s + dy * c).clamp(clip.top() + 2.0, clip.bottom() - 2.0),
        )
    };
    let pts = vec![
        rot(r.left_top()),
        rot(r.right_top()),
        rot(r.right_bottom()),
        rot(r.left_bottom()),
    ];
    if pts[0].x >= pts[1].x - 1.0 && pts[0].y >= pts[3].y - 1.0 {
        return None;
    }
    Some(Shape::convex_polygon(pts, color, Stroke::NONE))
}

pub fn draw_card_box(
    ui: &mut egui::Ui,
    pal: &Palette,
    tint: Option<Color32>,
    padding: i8,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let fill = match tint {
        Some(c) => lerp_color(pal.surface, c, 0.13),
        None => pal.surface,
    };
    let stroke_c = match tint {
        Some(c) => alpha(c, 0.35),
        None => alpha(pal.border, 0.7),
    };
    let inner_w = (ui.available_width() - (padding as f32) * 2.0 - 2.0).max(60.0);
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke_c))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(padding))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(inner_w);
                add_contents(ui);
            });
        })
        .response
}

/// Dibuja la ilustración circular centrada de Alan Pino (`Ilustracion` en `Diseno.kt` / `Permisos.kt`).
pub fn draw_ilustracion(ui: &mut egui::Ui, color: Color32, icon: CasillaIcon) {
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(88.0), egui::Sense::hover());
        let p = ui.painter();
        p.circle_filled(rect.center(), 44.0, alpha(color, 0.14));
        p.circle_stroke(rect.center(), 44.0, Stroke::new(1.0, alpha(color, 0.28)));
        draw_vector_icon(p, rect.center(), 42.0, color, icon);
    });
}

/// Barra esqueleto animada (`Esqueleto.kt`).
pub fn draw_esqueleto(ui: &mut egui::Ui, pal: &Palette, w: f32, h: f32) {
    let t = ui.input(|i| i.time as f32);
    let pulse = ((t * 2.8).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
    let col = lerp_color(pal.surface_high, pal.surface_highest, pulse);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same((h * 0.5) as u8), col);
    ui.ctx().request_repaint();
}

/// Icono dentro de un cajón con su tirador abajo (`Casilla.kt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CasillaIcon {
    Home,
    Folder,
    Clean,
    Swap,
    Settings,
    Image,
    Video,
    Audio,
    Doc,
    Apps,
    Download,
    SdCard,
    Duplicates,
    Trash,
    Recover,
    Shred,
    Whatsapp,
    Phone,
    Check,
    Lock,
    Bell,
    Archive,
}

pub fn draw_casilla(
    ui: &mut egui::Ui,
    size: f32,
    color: Color32,
    icon: CasillaIcon,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let rad = CornerRadius::same((size * 0.28).round() as u8);
    p.rect_filled(rect, rad, alpha(color, 0.16));
    p.rect_stroke(rect, rad, Stroke::new(1.0, alpha(color, 0.28)), egui::StrokeKind::Inside);

    let icon_center = Pos2::new(rect.center().x, rect.center().y - size * 0.06);
    draw_vector_icon(p, icon_center, size * 0.48, color, icon);

    let handle_w = size * 0.30;
    let handle_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.bottom() - size * 0.13),
        Vec2::new(handle_w, 3.0),
    );
    p.rect_filled(handle_rect, CornerRadius::same(2), alpha(color, 0.55));
    resp
}

pub fn draw_vector_icon(
    p: &egui::Painter,
    center: Pos2,
    size: f32,
    color: Color32,
    icon: CasillaIcon,
) {
    let r = size * 0.5;
    let stroke = Stroke::new((size * 0.10).clamp(1.3, 2.5), color);
    match icon {
        CasillaIcon::Home => {
            let pts = vec![
                Pos2::new(center.x - r * 0.8, center.y + r * 0.05),
                Pos2::new(center.x, center.y - r * 0.78),
                Pos2::new(center.x + r * 0.8, center.y + r * 0.05),
            ];
            p.add(PathShape::line(pts, stroke));
            let body = Rect::from_min_max(
                Pos2::new(center.x - r * 0.52, center.y - r * 0.05),
                Pos2::new(center.x + r * 0.52, center.y + r * 0.72),
            );
            p.rect_stroke(body, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
        }
        CasillaIcon::Folder | CasillaIcon::SdCard => {
            let tab = Rect::from_min_max(
                Pos2::new(center.x - r * 0.82, center.y - r * 0.65),
                Pos2::new(center.x - r * 0.08, center.y - r * 0.25),
            );
            let body = Rect::from_min_max(
                Pos2::new(center.x - r * 0.82, center.y - r * 0.36),
                Pos2::new(center.x + r * 0.82, center.y + r * 0.62),
            );
            p.rect_filled(tab, CornerRadius::same(2), color);
            p.rect_filled(body, CornerRadius::same(3), color);
        }
        CasillaIcon::Clean | CasillaIcon::Shred => {
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.3, center.y - r * 0.75),
                    Pos2::new(center.x + r * 0.1, center.y),
                ],
                stroke,
            );
            let head = vec![
                Pos2::new(center.x - r * 0.25, center.y - r * 0.05),
                Pos2::new(center.x + r * 0.45, center.y - r * 0.05),
                Pos2::new(center.x + r * 0.75, center.y + r * 0.70),
                Pos2::new(center.x - r * 0.60, center.y + r * 0.70),
            ];
            p.add(PathShape::convex_polygon(head, color, Stroke::NONE));
        }
        CasillaIcon::Swap => {
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.7, center.y - r * 0.28),
                    Pos2::new(center.x + r * 0.7, center.y - r * 0.28),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x + r * 0.35, center.y - r * 0.62),
                    Pos2::new(center.x + r * 0.7, center.y - r * 0.28),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.7, center.y + r * 0.28),
                    Pos2::new(center.x + r * 0.7, center.y + r * 0.28),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.7, center.y + r * 0.28),
                    Pos2::new(center.x - r * 0.35, center.y + r * 0.62),
                ],
                stroke,
            );
        }
        CasillaIcon::Settings => {
            p.circle_stroke(center, r * 0.56, stroke);
            p.circle_filled(center, r * 0.22, color);
        }
        CasillaIcon::Image => {
            let frame = Rect::from_center_size(center, Vec2::splat(size * 0.8));
            p.rect_stroke(frame, CornerRadius::same(3), stroke, egui::StrokeKind::Inside);
            p.circle_filled(
                Pos2::new(center.x - r * 0.3, center.y - r * 0.26),
                r * 0.16,
                color,
            );
            p.add(PathShape::convex_polygon(
                vec![
                    Pos2::new(frame.left() + 3.0, frame.bottom() - 3.0),
                    Pos2::new(center.x + r * 0.08, center.y),
                    Pos2::new(frame.right() - 3.0, frame.bottom() - 3.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        CasillaIcon::Video => {
            let frame = Rect::from_center_size(center, Vec2::splat(size * 0.8));
            p.rect_stroke(frame, CornerRadius::same(3), stroke, egui::StrokeKind::Inside);
            p.add(PathShape::convex_polygon(
                vec![
                    Pos2::new(center.x - r * 0.22, center.y - r * 0.34),
                    Pos2::new(center.x + r * 0.38, center.y),
                    Pos2::new(center.x - r * 0.22, center.y + r * 0.34),
                ],
                color,
                Stroke::NONE,
            ));
        }
        CasillaIcon::Audio => {
            p.circle_filled(Pos2::new(center.x - r * 0.28, center.y + r * 0.36), r * 0.24, color);
            p.circle_filled(Pos2::new(center.x + r * 0.34, center.y + r * 0.22), r * 0.24, color);
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.06, center.y + r * 0.36),
                    Pos2::new(center.x - r * 0.06, center.y - r * 0.56),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x + r * 0.56, center.y + r * 0.22),
                    Pos2::new(center.x + r * 0.56, center.y - r * 0.68),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.06, center.y - r * 0.56),
                    Pos2::new(center.x + r * 0.56, center.y - r * 0.68),
                ],
                stroke,
            );
        }
        CasillaIcon::Doc | CasillaIcon::Archive => {
            let doc = Rect::from_center_size(center, Vec2::new(size * 0.66, size * 0.82));
            p.rect_stroke(doc, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            p.line_segment(
                [
                    Pos2::new(doc.left() + 4.0, center.y - r * 0.16),
                    Pos2::new(doc.right() - 4.0, center.y - r * 0.16),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(doc.left() + 4.0, center.y + r * 0.24),
                    Pos2::new(doc.right() - 5.0, center.y + r * 0.24),
                ],
                stroke,
            );
        }
        CasillaIcon::Apps => {
            let s = size * 0.28;
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let b = Rect::from_center_size(
                    Pos2::new(center.x + dx * r * 0.36, center.y + dy * r * 0.36),
                    Vec2::splat(s),
                );
                p.rect_filled(b, CornerRadius::same(2), color);
            }
        }
        CasillaIcon::Download => {
            p.line_segment(
                [
                    Pos2::new(center.x, center.y - r * 0.65),
                    Pos2::new(center.x, center.y + r * 0.30),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.42, center.y - r * 0.05),
                    Pos2::new(center.x, center.y + r * 0.36),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x + r * 0.42, center.y - r * 0.05),
                    Pos2::new(center.x, center.y + r * 0.36),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.60, center.y + r * 0.66),
                    Pos2::new(center.x + r * 0.60, center.y + r * 0.66),
                ],
                stroke,
            );
        }
        CasillaIcon::Duplicates => {
            let b1 = Rect::from_center_size(
                Pos2::new(center.x - r * 0.16, center.y - r * 0.16),
                Vec2::splat(size * 0.48),
            );
            let b2 = Rect::from_center_size(
                Pos2::new(center.x + r * 0.20, center.y + r * 0.20),
                Vec2::splat(size * 0.48),
            );
            p.rect_stroke(b1, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            p.rect_filled(b2, CornerRadius::same(2), alpha(color, 0.35));
            p.rect_stroke(b2, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
        }
        CasillaIcon::Trash | CasillaIcon::Recover => {
            let bin = Rect::from_min_max(
                Pos2::new(center.x - r * 0.48, center.y - r * 0.28),
                Pos2::new(center.x + r * 0.48, center.y + r * 0.68),
            );
            p.rect_stroke(bin, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.64, center.y - r * 0.36),
                    Pos2::new(center.x + r * 0.64, center.y - r * 0.36),
                ],
                stroke,
            );
        }
        CasillaIcon::Whatsapp | CasillaIcon::Check => {
            p.circle_stroke(center, r * 0.68, stroke);
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.32, center.y + r * 0.02),
                    Pos2::new(center.x - r * 0.05, center.y + r * 0.30),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.05, center.y + r * 0.30),
                    Pos2::new(center.x + r * 0.38, center.y - r * 0.24),
                ],
                stroke,
            );
        }
        CasillaIcon::Phone => {
            let body = Rect::from_center_size(center, Vec2::new(size * 0.56, size * 0.84));
            p.rect_stroke(body, CornerRadius::same(4), stroke, egui::StrokeKind::Inside);
            p.circle_filled(Pos2::new(center.x, body.bottom() - r * 0.22), r * 0.09, color);
        }
        CasillaIcon::Lock => {
            let body = Rect::from_min_max(
                Pos2::new(center.x - r * 0.54, center.y - r * 0.05),
                Pos2::new(center.x + r * 0.54, center.y + r * 0.66),
            );
            p.rect_filled(body, CornerRadius::same(3), color);
            p.circle_stroke(Pos2::new(center.x, center.y - r * 0.22), r * 0.32, stroke);
        }
        CasillaIcon::Bell => {
            p.circle_stroke(Pos2::new(center.x, center.y - r * 0.08), r * 0.48, stroke);
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.62, center.y + r * 0.38),
                    Pos2::new(center.x + r * 0.62, center.y + r * 0.38),
                ],
                stroke,
            );
            p.circle_filled(Pos2::new(center.x, center.y + r * 0.64), r * 0.14, color);
        }
    }
}

/// Dibuja el anillo multicolor animado con remates redondeados (`Anillo.kt`).
pub fn draw_anillo(
    ui: &mut egui::Ui,
    segments: &[(f32, Color32)],
    size: f32,
    stroke_w: f32,
    anim_prog: f32,
    pal: &Palette,
    pct_text: &str,
    sub_text: &str,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let center = rect.center();
    let radius = (size - stroke_w) * 0.5;

    // Track de fondo
    p.circle_stroke(center, radius, Stroke::new(stroke_w, pal.surface_highest));

    let mut start_deg = -90.0_f32;
    let gap_deg = 3.5_f32;
    let prog = anim_prog.clamp(0.0, 1.0);
    for &(frac, col) in segments {
        let sweep = 360.0 * frac.max(0.0) * prog;
        if frac > 0.0 && sweep > gap_deg + 1.0 {
            draw_arc_round(
                p,
                center,
                radius,
                start_deg + gap_deg * 0.5,
                sweep - gap_deg,
                stroke_w,
                col,
            );
        }
        start_deg += sweep;
    }

    p.text(
        Pos2::new(center.x, center.y - 8.0),
        Align2::CENTER_CENTER,
        pct_text,
        heading_font(26.0),
        pal.text,
    );
    p.text(
        Pos2::new(center.x, center.y + 16.0),
        Align2::CENTER_CENTER,
        sub_text,
        FontId::proportional(12.0),
        pal.text_muted,
    );
}

fn draw_arc_round(
    p: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_deg: f32,
    sweep_deg: f32,
    width: f32,
    color: Color32,
) {
    let steps = ((sweep_deg.abs() / 4.0).ceil() as usize).clamp(4, 90);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let deg = start_deg + sweep_deg * (i as f32 / steps as f32);
        let rad = deg.to_radians();
        pts.push(Pos2::new(
            center.x + radius * rad.cos(),
            center.y + radius * rad.sin(),
        ));
    }
    if let Some(&first) = pts.first() {
        p.circle_filled(first, width * 0.5, color);
    }
    if let Some(&last) = pts.last() {
        p.circle_filled(last, width * 0.5, color);
    }
    p.add(PathShape::line(pts, Stroke::new(width, color)));
}

/// Dibuja el archivador isométrico animable (`Archivador.kt`) con 3 cajones y caja superior.
pub fn draw_archivador(
    p: &egui::Painter,
    rect: Rect,
    drawers: [f32; 3],
    box_alpha: f32,
    lid_prog: f32,
) {
    let lado = Color32::from_rgb(0x0F, 0x62, 0xDB);
    let frente = Color32::from_rgb(0x2E, 0x86, 0xFF);
    let techo = Color32::from_rgb(0x66, 0xAB, 0xFF);
    let cajon = Color32::from_rgb(0x14, 0x70, 0xEB);
    let canto = Color32::from_rgb(0x57, 0xA0, 0xFF);
    let hueco = Color32::from_rgb(0x0A, 0x3A, 0x8C);
    let interior = Color32::from_rgb(0xD6, 0xEE, 0xFF);
    let fondo = Color32::from_rgb(0x9C, 0xCB, 0xF5);
    let papel = Color32::WHITE;
    let verde = Color32::from_rgb(0x2E, 0xE6, 0x6B);
    let coral = Color32::from_rgb(0xFF, 0x6B, 0x35);
    let azul = Color32::from_rgb(0x35, 0xC2, 0xFF);
    let negro = Color32::from_rgb(0x23, 0x36, 0x5C);
    let ambar = Color32::from_rgb(0xFF, 0xC4, 0x00);

    let k = rect.width().min(rect.height()) / 780.0;
    let ox = rect.center().x - 137.0 * k;
    let oy = rect.center().y + 115.0 * k;

    let pt = |x: f32, y: f32, z: f32| -> Pos2 {
        Pos2::new(ox + (x + y) * 0.866 * k, oy + ((x - y) * 0.5 - z) * k)
    };
    let quad = |col: Color32, a: Pos2, b: Pos2, c: Pos2, e: Pos2| {
        p.add(PathShape::convex_polygon(vec![a, b, c, e], col, Stroke::NONE));
    };
    let front = |col: Color32, x: f32, y0: f32, y1: f32, z0: f32, z1: f32| {
        quad(col, pt(x, y0, z0), pt(x, y1, z0), pt(x, y1, z1), pt(x, y0, z1));
    };
    let side = |col: Color32, y: f32, x0: f32, x1: f32, z0: f32, z1: f32| {
        quad(col, pt(x0, y, z0), pt(x1, y, z0), pt(x1, y, z1), pt(x0, y, z1));
    };
    let flat = |col: Color32, z: f32, x0: f32, x1: f32, y0: f32, y1: f32| {
        quad(col, pt(x0, y0, z), pt(x1, y0, z), pt(x1, y1, z), pt(x0, y1, z));
    };

    const DEPTH: f32 = 227.0;
    const WIDTH: f32 = 202.0;
    const HEIGHT: f32 = 360.0;
    const PULL: [f32; 3] = [62.0, 116.0, 172.0];
    let folders = [verde, negro, coral, azul];

    flat(alpha(Color32::BLACK, 0.12), -4.0, -10.0, DEPTH + 90.0, -30.0, WIDTH + 10.0);
    side(lado, 0.0, 0.0, DEPTH, 0.0, HEIGHT);
    front(frente, DEPTH, 0.0, WIDTH, 0.0, HEIGHT);
    flat(techo, HEIGHT, 0.0, DEPTH, 0.0, WIDTH);

    flat(papel, HEIGHT + 6.0, 50.0, 205.0, 45.0, 170.0);
    flat(ambar, HEIGHT + 13.0, 38.0, 190.0, 38.0, 160.0);
    flat(verde, HEIGHT + 21.0, 30.0, 180.0, 32.0, 152.0);
    flat(papel, HEIGHT + 22.0, 52.0, 70.0, 55.0, 115.0);

    for i in (0..3).rev() {
        let a = drawers[i].clamp(0.0, 1.15);
        let z0 = 8.0 + ((2 - i) as f32) * 112.0;
        let z1 = z0 + 104.0;
        let y0 = 14.0;
        let y1 = WIDTH - 14.0;
        let o = a * PULL[i];
        let x = DEPTH + o;
        front(hueco, DEPTH, y0, y1, z0, z1);
        if o > 1.0 {
            flat(fondo, z0 + 6.0, DEPTH, x, y0, y1);
            side(fondo, y1, DEPTH, x, z0, z1 - 30.0);
            let mut xc = DEPTH + 14.0;
            let mut j = 0usize;
            while xc < x - 10.0 {
                let fcol = folders[(j + i) % folders.len()];
                let top_h = z1 - 22.0 + a * (18.0 + ((j % 3) as f32) * 9.0);
                front(fcol, xc, y0 + 10.0, y1 - 10.0, z0 + 10.0, top_h);
                let tab_y = y0 + 30.0 + ((j % 3) as f32) * 40.0;
                front(fcol, xc, tab_y, tab_y + 48.0, top_h, top_h + 15.0);
                front(papel, xc, tab_y + 9.0, tab_y + 39.0, top_h + 3.0, top_h + 9.0);
                xc += 25.0;
                j += 1;
            }
            side(interior, y0, DEPTH, x, z0, z1 - 30.0);
        }
        side(lado, y0, x - 9.0, x, z0, z1);
        front(cajon, x, y0, y1, z0, z1);
        flat(canto, z1, x - 9.0, x, y0, y1);
        front(canto, x, y0, y1, z1 - 20.0, z1 - 11.0);
        front(papel, x, y0 + 16.0, y0 + 58.0, z0 + 30.0, z0 + 54.0);
    }

    let ca = box_alpha.clamp(0.0, 1.0);
    if ca > 0.01 {
        let lp = lid_prog.clamp(0.0, 1.0);
        let x0 = 40.0;
        let x1 = 200.0;
        let dy = -70.0 * (1.0 - ca);
        let y0 = -160.0 + dy;
        let y1 = -20.0 + dy;
        let h = 108.0;
        flat(alpha(Color32::BLACK, 0.10 * ca), -3.0, x0 - 8.0, x1 + 30.0, y0 - 14.0, y1);
        flat(alpha(hueco, ca), h, x0, x1, y0, y1);
        let box_cols = [azul, verde, azul, coral];
        for (j, &bcol) in box_cols.iter().enumerate() {
            let ax = x0 + 12.0 + (j as f32) * 37.0;
            front(alpha(bcol, ca), ax + 26.0, y0 + 12.0, y1 - 12.0, h - 30.0, h + 16.0);
            flat(alpha(papel, ca), h + 16.0, ax, ax + 26.0, y0 + 12.0, y1 - 12.0);
            flat(alpha(bcol, ca), h + 16.0, ax, ax + 7.0, y0 + 12.0, y1 - 12.0);
        }
        side(alpha(lado, ca), y0, x0, x1, 0.0, h);
        front(alpha(frente, ca), x1, y0, y1, 0.0, h);
        side(alpha(hueco, ca), y0, x0 + 58.0, x0 + 104.0, h - 46.0, h - 26.0);
        front(alpha(papel, ca), x1, y0 + 46.0, y0 + 100.0, 36.0, 66.0);

        let ty = y0 - 152.0 * lp;
        let tz = h * (1.0 - lp) + 90.0 * (std::f32::consts::PI * lp).sin();
        front(alpha(cajon, ca), x1, ty, ty + 146.0, tz, tz + 16.0);
        side(alpha(lado, ca), ty, x0, x1, tz, tz + 16.0);
        flat(alpha(canto, ca), tz + 16.0, x0, x1, ty, ty + 146.0);
    }
}
