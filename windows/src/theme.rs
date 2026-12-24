use std::sync::Arc;

use egui::epaint::PathShape;
use egui::{
    Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Pos2,
    Rect, Shape, Stroke, TextWrapMode, Vec2, Visuals,
};

const FONT_SORA: &[u8] = include_bytes!("../assets/fonts/sora.ttf");
const FONT_JAKARTA: &[u8] = include_bytes!("../assets/fonts/plus_jakarta_sans.ttf");

/// Installs Alan Pino's `Plus Jakarta Sans` (body) and `Sora` (headings) fonts into egui.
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
    fonts.families.insert(
        FontFamily::Name("sora".into()),
        vec!["sora".to_owned(), "jakarta".to_owned()],
    );

    ctx.set_fonts(fonts);
}

/// Returns a display heading font (`Sora`) at the given logical size.
pub fn heading_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("sora".into()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        }
    }
}

/// Unified Alan Pino luminous palette for DiskPulse Desktop (`Dark` & `Light`).
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub surface_alt: Color32,
    pub surface_highest: Color32,
    pub header_bg: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_bright: Color32,
    pub accent_soft: Color32,
    pub folder_amber: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub row_hover: Color32,
    pub row_selected: Color32,
}

impl Palette {
    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                dark: true,
                bg: Color32::from_rgb(0x0A, 0x0F, 0x1C),
                surface: Color32::from_rgb(0x11, 0x1A, 0x2E),
                surface_alt: Color32::from_rgb(0x15, 0x20, 0x3A),
                surface_highest: Color32::from_rgb(0x25, 0x34, 0x59),
                header_bg: Color32::from_rgb(0x0D, 0x14, 0x26),
                border: Color32::from_rgb(0x2C, 0x3A, 0x5A),
                text: Color32::from_rgb(0xEE, 0xF3, 0xFF),
                text_muted: Color32::from_rgb(0xBE, 0xCB, 0xE6),
                accent: Color32::from_rgb(0x18, 0x77, 0xFF),
                accent_bright: Color32::from_rgb(0x4F, 0xA8, 0xFF),
                accent_soft: Color32::from_rgb(0x0B, 0x4A, 0xA8),
                folder_amber: Color32::from_rgb(0xFF, 0xB3, 0x00),
                success: Color32::from_rgb(0x0F, 0x9D, 0x58),
                warning: Color32::from_rgb(0xD9, 0x77, 0x06),
                danger: Color32::from_rgb(0xE0, 0x31, 0x4B),
                row_hover: Color32::from_rgb(0x1C, 0x29, 0x47),
                row_selected: Color32::from_rgb(0x0B, 0x4A, 0xA8),
            },
            ThemeMode::Light => Self {
                dark: false,
                bg: Color32::from_rgb(0xF7, 0xFB, 0xFF),
                surface: Color32::WHITE,
                surface_alt: Color32::from_rgb(0xED, 0xF5, 0xFF),
                surface_highest: Color32::from_rgb(0xD2, 0xE5, 0xFF),
                header_bg: Color32::WHITE,
                border: Color32::from_rgb(0xC4, 0xDB, 0xFA),
                text: Color32::from_rgb(0x0B, 0x1B, 0x33),
                text_muted: Color32::from_rgb(0x33, 0x47, 0x6B),
                accent: Color32::from_rgb(0x00, 0x66, 0xFF),
                accent_bright: Color32::from_rgb(0x00, 0x66, 0xFF),
                accent_soft: Color32::from_rgb(0xD2, 0xE5, 0xFF),
                folder_amber: Color32::from_rgb(0xD9, 0x82, 0x00),
                success: Color32::from_rgb(0x00, 0x99, 0x4D),
                warning: Color32::from_rgb(0xD9, 0x82, 0x00),
                danger: Color32::from_rgb(0xE5, 0x00, 0x2B),
                row_hover: Color32::from_rgb(0xE4, 0xF0, 0xFF),
                row_selected: Color32::from_rgb(0xD2, 0xE5, 0xFF),
            },
        }
    }

    pub fn apply(&self, ctx: &egui::Context, mode: ThemeMode) {
        let mut visuals = match mode {
            ThemeMode::Dark => Visuals::dark(),
            ThemeMode::Light => Visuals::light(),
        };
        visuals.override_text_color = Some(self.text);
        visuals.panel_fill = self.bg;
        visuals.window_fill = self.surface;
        visuals.extreme_bg_color = self.surface_alt;
        visuals.faint_bg_color = self.surface_alt;
        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0, self.accent_bright);
        visuals.window_stroke = Stroke::new(1.0, self.border);
        visuals.window_corner_radius = CornerRadius::same(18);
        visuals.menu_corner_radius = CornerRadius::same(14);

        visuals.widgets.noninteractive.bg_fill = self.surface;
        visuals.widgets.noninteractive.weak_bg_fill = self.surface_alt;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, alpha(self.border, 0.7));
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(12);

        visuals.widgets.inactive.bg_fill = self.surface_alt;
        visuals.widgets.inactive.weak_bg_fill = self.surface_alt;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(12);

        visuals.widgets.hovered.bg_fill = self.row_hover;
        visuals.widgets.hovered.weak_bg_fill = self.row_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.2, self.accent_bright);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(12);

        visuals.widgets.active.bg_fill = self.row_selected;
        visuals.widgets.active.weak_bg_fill = self.row_selected;
        visuals.widgets.active.bg_stroke = Stroke::new(1.2, self.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.active.corner_radius = CornerRadius::same(12);

        visuals.widgets.open.bg_fill = self.surface;
        visuals.widgets.open.weak_bg_fill = self.surface;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0, self.accent_bright);
        visuals.widgets.open.corner_radius = CornerRadius::same(12);

        let mut style = (*ctx.global_style()).clone();
        style.visuals = visuals;
        style.spacing.item_spacing = Vec2::new(8.0, 7.0);
        style.spacing.button_padding = Vec2::new(12.0, 7.0);
        ctx.set_global_style(style);
    }
}

pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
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

pub fn draw_card(
    ui: &mut egui::Ui,
    outer_width: f32,
    padding: i8,
    palette: Palette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let inner_w = (outer_width - (padding as f32) * 2.0 - 2.0).max(40.0);
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, alpha(palette.border, 0.85)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(padding))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(inner_w);
                add_contents(ui);
            });
        });
}

pub fn solid_button<'a>(
    label: impl Into<egui::WidgetText>,
    fill: Color32,
) -> egui::Button<'a> {
    egui::Button::new(label)
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(14))
        .wrap_mode(TextWrapMode::Extend)
}

pub fn outline_button<'a>(label: impl Into<egui::WidgetText>) -> egui::Button<'a> {
    egui::Button::new(label)
        .corner_radius(CornerRadius::same(14))
        .wrap_mode(TextWrapMode::Extend)
}

pub fn outline_pill_btn_fallback<'a>(label: impl Into<egui::WidgetText>) -> egui::Button<'a> {
    outline_button(label)
}

pub fn draw_bar(
    ui: &mut egui::Ui,
    fraction: f32,
    width: f32,
    height: f32,
    fill_color: Color32,
    palette: Palette,
    label: Option<&str>,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let p = ui.painter();
    let rad = CornerRadius::same((height / 2.0).ceil().clamp(2.0, 24.0) as u8);
    p.rect_filled(rect, rad, palette.surface_highest);
    let frac = fraction.clamp(0.0, 1.0);
    if frac > 0.002 {
        let fw = (rect.width() * frac).max(height.min(rect.width()));
        p.rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(fw.min(rect.width()), height)),
            rad,
            fill_color,
        );
    }
    if let Some(txt) = label
        && !txt.is_empty()
    {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            txt,
            FontId::proportional((height - 4.0).clamp(9.0, 12.0)),
            palette.text,
        );
    }
}

pub fn draw_pill(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.0).strong().color(fg));
        });
}

pub fn usage_color(fraction: f32, palette: Palette) -> Color32 {
    if fraction >= 0.85 {
        palette.danger
    } else if fraction >= 0.70 {
        palette.warning
    } else {
        palette.accent_bright
    }
}

/// Dibuja `TarjetaHero` de Alan Pino: fondo suave azul-menta y siluetas inclinadas de cajones detrás del contenido.
pub fn draw_tarjeta_hero(
    ui: &mut egui::Ui,
    palette: Palette,
    padding: i8,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let (c_left, c_right) = if palette.dark {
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
    let border_c = alpha(palette.accent_bright, if palette.dark { 0.35 } else { 0.25 });
    let frame = egui::Frame::new()
        .corner_radius(CornerRadius::same(22))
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

    let mut bg_shapes = Vec::with_capacity(12);
    bg_shapes.push(Shape::rect_filled(
        rect,
        CornerRadius::same(22),
        lerp_color(c_left, c_right, 0.35),
    ));

    let sil_w = 116.0;
    let sil_h = 42.0;
    let base_x = rect.right() - sil_w * 0.72;
    let angle = -12.0_f32.to_radians();
    let pivot = Pos2::new(base_x + sil_w * 0.5, rect.top());
    for i in 0..3 {
        let dy = -6.0 + (i as f32) * (sil_h + 7.0);
        let box_rect =
            Rect::from_min_size(Pos2::new(base_x, rect.top() + dy), Vec2::new(sil_w, sil_h));
        let box_poly = rotated_rect_shape(
            box_rect,
            pivot,
            angle,
            alpha(palette.accent_bright, 0.12 - (i as f32) * 0.025),
            rect,
        );
        if let Some(sh) = box_poly {
            bg_shapes.push(sh);
        }
        let handle_rect = Rect::from_min_size(
            Pos2::new(base_x + sil_w * 0.18, rect.top() + dy + sil_h * 0.28),
            Vec2::new(sil_w * 0.28, 5.0),
        );
        if let Some(sh) =
            rotated_rect_shape(handle_rect, pivot, angle, alpha(palette.accent_bright, 0.20), rect)
        {
            bg_shapes.push(sh);
        }
    }

    bg_shapes.push(Shape::rect_stroke(
        rect,
        CornerRadius::same(22),
        Stroke::new(1.0, border_c),
        egui::StrokeKind::Inside,
    ));

    ui.painter().set(bg_idx, Shape::Vec(bg_shapes));
}

fn rotated_rect_shape(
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

/// Dibuja el anillo multicolor animado con remates redondeados (`Anillo`).
pub fn draw_anillo(
    ui: &mut egui::Ui,
    segments: &[(f32, Color32)],
    size: f32,
    stroke_w: f32,
    anim_prog: f32,
    palette: Palette,
    pct_text: &str,
    sub_text: &str,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let center = rect.center();
    let radius = (size - stroke_w) * 0.5;

    p.circle_stroke(center, radius, Stroke::new(stroke_w, palette.surface_highest));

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
        heading_font(22.0),
        palette.text,
    );
    p.text(
        Pos2::new(center.x, center.y + 14.0),
        Align2::CENTER_CENTER,
        sub_text,
        FontId::proportional(11.0),
        palette.text_muted,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CasillaIcon {
    Folder,
    Clean,
    Duplicates,
    Trash,
    Drive,
    Apps,
    Swap,
}

/// Dibuja un icono dentro de una casilla redondeada con tirador inferior (`Casilla.kt`).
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
    p.rect_stroke(
        rect,
        rad,
        Stroke::new(1.0, alpha(color, 0.30)),
        egui::StrokeKind::Inside,
    );

    let center = Pos2::new(rect.center().x, rect.center().y - size * 0.06);
    let r = size * 0.24;
    let stroke = Stroke::new((size * 0.05).clamp(1.3, 2.2), color);
    match icon {
        CasillaIcon::Folder => {
            let tab = Rect::from_min_max(
                Pos2::new(center.x - r * 0.85, center.y - r * 0.65),
                Pos2::new(center.x - r * 0.10, center.y - r * 0.25),
            );
            let body = Rect::from_min_max(
                Pos2::new(center.x - r * 0.85, center.y - r * 0.35),
                Pos2::new(center.x + r * 0.85, center.y + r * 0.65),
            );
            p.rect_filled(tab, CornerRadius::same(2), color);
            p.rect_filled(body, CornerRadius::same(3), color);
        }
        CasillaIcon::Clean => {
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.3, center.y - r * 0.75),
                    Pos2::new(center.x + r * 0.1, center.y),
                ],
                stroke,
            );
            p.add(PathShape::convex_polygon(
                vec![
                    Pos2::new(center.x - r * 0.25, center.y - r * 0.05),
                    Pos2::new(center.x + r * 0.45, center.y - r * 0.05),
                    Pos2::new(center.x + r * 0.75, center.y + r * 0.70),
                    Pos2::new(center.x - r * 0.60, center.y + r * 0.70),
                ],
                color,
                Stroke::NONE,
            ));
        }
        CasillaIcon::Duplicates => {
            let b1 = Rect::from_min_max(
                Pos2::new(center.x - r * 0.7, center.y - r * 0.7),
                Pos2::new(center.x + r * 0.25, center.y + r * 0.3),
            );
            let b2 = Rect::from_min_max(
                Pos2::new(center.x - r * 0.25, center.y - r * 0.25),
                Pos2::new(center.x + r * 0.7, center.y + r * 0.7),
            );
            p.rect_stroke(b1, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            p.rect_stroke(b2, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
        }
        CasillaIcon::Trash => {
            let bin = Rect::from_min_max(
                Pos2::new(center.x - r * 0.48, center.y - r * 0.28),
                Pos2::new(center.x + r * 0.48, center.y + r * 0.68),
            );
            p.rect_stroke(bin, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            p.line_segment(
                [
                    Pos2::new(center.x - r * 0.65, center.y - r * 0.36),
                    Pos2::new(center.x + r * 0.65, center.y - r * 0.36),
                ],
                stroke,
            );
        }
        CasillaIcon::Drive => {
            let box_r = Rect::from_center_size(center, Vec2::new(size * 0.48, size * 0.30));
            p.rect_filled(box_r, CornerRadius::same(4), color);
            p.circle_filled(
                Pos2::new(box_r.right() - size * 0.08, box_r.center().y),
                (size * 0.05).max(1.5),
                Color32::WHITE,
            );
        }
        CasillaIcon::Apps => {
            let g = r * 0.40;
            let sq = Vec2::splat(r * 0.62);
            for dx in [-g, g] {
                for dy in [-g, g] {
                    p.rect_filled(
                        Rect::from_center_size(Pos2::new(center.x + dx, center.y + dy), sq),
                        CornerRadius::same(2),
                        color,
                    );
                }
            }
        }
        CasillaIcon::Swap => {
            let y1 = center.y - r * 0.28;
            let y2 = center.y + r * 0.28;
            p.line_segment([Pos2::new(center.x - r * 0.6, y1), Pos2::new(center.x + r * 0.5, y1)], stroke);
            p.line_segment([Pos2::new(center.x + r * 0.25, y1 - r * 0.25), Pos2::new(center.x + r * 0.55, y1)], stroke);
            p.line_segment([Pos2::new(center.x + r * 0.25, y1 + r * 0.25), Pos2::new(center.x + r * 0.55, y1)], stroke);
            p.line_segment([Pos2::new(center.x + r * 0.6, y2), Pos2::new(center.x - r * 0.5, y2)], stroke);
            p.line_segment([Pos2::new(center.x - r * 0.25, y2 - r * 0.25), Pos2::new(center.x - r * 0.55, y2)], stroke);
            p.line_segment([Pos2::new(center.x - r * 0.25, y2 + r * 0.25), Pos2::new(center.x - r * 0.55, y2)], stroke);
        }
    }

    let handle_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.bottom() - size * 0.13),
        Vec2::new(size * 0.30, 2.8),
    );
    p.rect_filled(handle_rect, CornerRadius::same(2), alpha(color, 0.55));
    resp
}

/// Emblema isométrico del archivador de DiskPulse para la barra superior (`Archivador.kt`).
pub fn draw_archivador_logo(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let lado = Color32::from_rgb(0x0F, 0x62, 0xDB);
    let frente = Color32::from_rgb(0x2E, 0x86, 0xFF);
    let techo = Color32::from_rgb(0x66, 0xAB, 0xFF);
    let cajon = Color32::from_rgb(0x14, 0x70, 0xEB);
    let canto = Color32::from_rgb(0x57, 0xA0, 0xFF);
    let hueco = Color32::from_rgb(0x0A, 0x3A, 0x8C);
    let papel = Color32::WHITE;
    let verde = Color32::from_rgb(0x2E, 0xE6, 0x6B);
    let coral = Color32::from_rgb(0xFF, 0x6B, 0x35);

    let k = rect.width().min(rect.height()) / 560.0;
    let ox = rect.center().x - 120.0 * k;
    let oy = rect.center().y + 135.0 * k;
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

    const DEPTH: f32 = 220.0;
    const WIDTH: f32 = 196.0;
    const HEIGHT: f32 = 348.0;
    side(lado, 0.0, 0.0, DEPTH, 0.0, HEIGHT);
    front(frente, DEPTH, 0.0, WIDTH, 0.0, HEIGHT);
    flat(techo, HEIGHT, 0.0, DEPTH, 0.0, WIDTH);

    let pulls = [52.0, 108.0, 20.0];
    let folder_cols = [verde, coral, Color32::from_rgb(0x35, 0xC2, 0xFF)];
    for i in (0..3).rev() {
        let z0 = 10.0 + ((2 - i) as f32) * 108.0;
        let z1 = z0 + 98.0;
        let y0 = 16.0;
        let y1 = WIDTH - 16.0;
        let x = DEPTH + pulls[i];
        front(hueco, DEPTH, y0, y1, z0, z1);
        front(
            folder_cols[i],
            DEPTH + pulls[i] * 0.55,
            y0 + 18.0,
            y1 - 18.0,
            z0 + 14.0,
            z1 + 12.0,
        );
        side(lado, y0, x - 8.0, x, z0, z1);
        front(cajon, x, y0, y1, z0, z1);
        flat(canto, z1, x - 8.0, x, y0, y1);
        front(papel, x, y0 + 20.0, y0 + 68.0, z0 + 28.0, z0 + 52.0);
    }
}

pub fn draw_folder_icon(ui: &mut egui::Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let tab = Rect::from_min_size(
        Pos2::new(rect.left() + size * 0.08, rect.top() + size * 0.16),
        Vec2::new(size * 0.40, size * 0.22),
    );
    let body = Rect::from_min_size(
        Pos2::new(rect.left() + size * 0.08, rect.top() + size * 0.28),
        Vec2::new(size * 0.84, size * 0.58),
    );
    p.rect_filled(tab, CornerRadius::same(2), color);
    p.rect_filled(body, CornerRadius::same(3), color);
}

pub fn draw_file_icon(ui: &mut egui::Ui, size: f32, fill: Color32, border: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let page = Rect::from_min_size(
        Pos2::new(rect.left() + size * 0.18, rect.top() + size * 0.10),
        Vec2::new(size * 0.64, size * 0.80),
    );
    p.rect_filled(page, CornerRadius::same(3), fill);
    p.rect_stroke(
        page,
        CornerRadius::same(3),
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
}

pub fn draw_drive_icon(ui: &mut egui::Ui, size: f32, palette: Palette, accent: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let drive = Rect::from_min_size(
        Pos2::new(rect.left() + size * 0.08, rect.top() + size * 0.24),
        Vec2::new(size * 0.84, size * 0.52),
    );
    p.rect_filled(drive, CornerRadius::same(4), alpha(accent, 0.18));
    p.rect_stroke(
        drive,
        CornerRadius::same(4),
        Stroke::new(1.4, accent),
        egui::StrokeKind::Inside,
    );
    let led = Pos2::new(drive.right() - size * 0.16, drive.center().y);
    p.circle_filled(led, (size * 0.08).max(1.5), accent);
    p.line_segment(
        [
            Pos2::new(drive.left() + size * 0.14, drive.center().y),
            Pos2::new(drive.center().x + size * 0.05, drive.center().y),
        ],
        Stroke::new(1.4, palette.text_muted),
    );
}
