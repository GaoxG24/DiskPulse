use egui::{Color32, CornerRadius, Margin, Pos2, Rect, Stroke, Vec2, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub surface_alt: Color32,
    pub header_bg: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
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
                bg: Color32::from_rgb(25, 25, 28),
                surface: Color32::from_rgb(32, 33, 37),
                surface_alt: Color32::from_rgb(40, 42, 47),
                header_bg: Color32::from_rgb(28, 29, 33),
                border: Color32::from_rgb(58, 61, 69),
                text: Color32::from_rgb(241, 243, 246),
                text_muted: Color32::from_rgb(160, 166, 178),
                accent: Color32::from_rgb(0, 120, 212),
                accent_soft: Color32::from_rgba_premultiplied(0, 120, 212, 42),
                folder_amber: Color32::from_rgb(245, 189, 66),
                success: Color32::from_rgb(16, 185, 129),
                warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(220, 53, 69),
                row_hover: Color32::from_rgb(48, 52, 60),
                row_selected: Color32::from_rgb(24, 68, 108),
            },
            ThemeMode::Light => Self {
                bg: Color32::from_rgb(243, 243, 243),
                surface: Color32::from_rgb(255, 255, 255),
                surface_alt: Color32::from_rgb(248, 249, 251),
                header_bg: Color32::from_rgb(249, 249, 250),
                border: Color32::from_rgb(212, 216, 222),
                text: Color32::from_rgb(24, 26, 31),
                text_muted: Color32::from_rgb(96, 103, 115),
                accent: Color32::from_rgb(0, 103, 192),
                accent_soft: Color32::from_rgba_premultiplied(0, 103, 192, 30),
                folder_amber: Color32::from_rgb(232, 168, 36),
                success: Color32::from_rgb(16, 137, 62),
                warning: Color32::from_rgb(202, 109, 4),
                danger: Color32::from_rgb(196, 43, 28),
                row_hover: Color32::from_rgb(234, 242, 252),
                row_selected: Color32::from_rgb(204, 228, 247),
            },
        }
    }

    pub fn apply(&self, ctx: &egui::Context, mode: ThemeMode) {
        let mut visuals = match mode {
            ThemeMode::Dark => Visuals::dark(),
            ThemeMode::Light => Visuals::light(),
        };
        visuals.panel_fill = self.bg;
        visuals.window_fill = self.surface;
        visuals.extreme_bg_color = self.surface_alt;
        visuals.faint_bg_color = self.surface_alt;
        visuals.selection.bg_fill = self.accent;
        visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        visuals.widgets.noninteractive.bg_fill = self.surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.inactive.bg_fill = self.surface_alt;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text);
        visuals.widgets.hovered.bg_fill = self.row_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.active.bg_fill = self.row_selected;
        ctx.set_visuals(visuals);

        let mut style = (*ctx.global_style()).clone();
        style.spacing.item_spacing = egui::vec2(6.0, 5.0);
        style.spacing.button_padding = egui::vec2(9.0, 4.5);
        ctx.set_global_style(style);
    }
}

/// Draws a Windows-style capacity or usage progress bar.
pub fn draw_bar(
    ui: &mut egui::Ui,
    fraction: f32,
    width: f32,
    height: f32,
    fill_color: Color32,
    palette: Palette,
    label: Option<&str>,
) {
    let f = fraction.clamp(0.0, 1.0);
    let w = width.max(24.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, height), egui::Sense::hover());
    let painter = ui.painter();
    let radius = CornerRadius::same(3);
    painter.rect_filled(rect, radius, palette.surface_alt);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, palette.border),
        egui::StrokeKind::Inside,
    );

    if f > 0.0 {
        let fill_w = (rect.width() * f).max(if f > 0.002 { 3.0 } else { 0.0 });
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        painter.rect_filled(fill_rect, radius, fill_color);
    }

    if let Some(txt) = label {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            txt,
            egui::FontId::proportional(11.0),
            palette.text,
        );
    }
}

/// Draws a small rounded pill badge.
pub fn draw_pill(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(10.5).strong().color(fg));
        });
}

/// Returns a semantic color based on disk fullness ratio (Windows blue / amber / red).
pub fn usage_color(fraction: f32, palette: Palette) -> Color32 {
    if fraction >= 0.88 {
        palette.danger
    } else if fraction >= 0.75 {
        palette.warning
    } else {
        palette.accent
    }
}

/// Vector folder icon drawn cleanly via Painter (zero missing Unicode glyphs).
pub fn draw_folder_icon(ui: &mut egui::Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let tab = Rect::from_min_max(
        Pos2::new(rect.left() + size * 0.08, rect.top() + size * 0.18),
        Pos2::new(rect.left() + size * 0.48, rect.top() + size * 0.36),
    );
    let body = Rect::from_min_max(
        Pos2::new(rect.left() + size * 0.08, rect.top() + size * 0.28),
        Pos2::new(rect.right() - size * 0.08, rect.bottom() - size * 0.14),
    );
    p.rect_filled(tab, CornerRadius::same(2), color);
    p.rect_filled(body, CornerRadius::same(2), color);
}

/// Vector file icon drawn cleanly via Painter.
pub fn draw_file_icon(ui: &mut egui::Ui, size: f32, fill: Color32, border: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let doc = Rect::from_min_max(
        Pos2::new(rect.left() + size * 0.20, rect.top() + size * 0.12),
        Pos2::new(rect.right() - size * 0.20, rect.bottom() - size * 0.12),
    );
    p.rect_filled(doc, CornerRadius::same(2), fill);
    p.rect_stroke(
        doc,
        CornerRadius::same(2),
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let line_y1 = doc.top() + doc.height() * 0.38;
    let line_y2 = doc.top() + doc.height() * 0.62;
    p.line_segment(
        [
            Pos2::new(doc.left() + 3.0, line_y1),
            Pos2::new(doc.right() - 3.0, line_y1),
        ],
        Stroke::new(1.0, border),
    );
    p.line_segment(
        [
            Pos2::new(doc.left() + 3.0, line_y2),
            Pos2::new(doc.right() - 4.0, line_y2),
        ],
        Stroke::new(1.0, border),
    );
}

/// Vector drive icon drawn cleanly via Painter.
pub fn draw_drive_icon(ui: &mut egui::Ui, size: f32, palette: Palette, accent: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let box_rect = Rect::from_min_max(
        Pos2::new(rect.left() + size * 0.10, rect.top() + size * 0.24),
        Pos2::new(rect.right() - size * 0.10, rect.bottom() - size * 0.20),
    );
    p.rect_filled(box_rect, CornerRadius::same(3), palette.surface_alt);
    p.rect_stroke(
        box_rect,
        CornerRadius::same(3),
        Stroke::new(1.3, accent),
        egui::StrokeKind::Inside,
    );
    let led = Pos2::new(box_rect.right() - size * 0.18, box_rect.center().y);
    p.circle_filled(led, (size * 0.08).max(2.0), accent);
}
