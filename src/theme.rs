use egui::{Color32, CornerRadius, Margin, Stroke, Visuals};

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
                bg: Color32::from_rgb(13, 18, 26),
                surface: Color32::from_rgb(20, 27, 38),
                surface_alt: Color32::from_rgb(26, 35, 49),
                header_bg: Color32::from_rgb(16, 23, 34),
                border: Color32::from_rgb(42, 55, 74),
                text: Color32::from_rgb(235, 241, 248),
                text_muted: Color32::from_rgb(144, 161, 184),
                accent: Color32::from_rgb(6, 182, 212),
                accent_soft: Color32::from_rgba_premultiplied(6, 182, 212, 38),
                success: Color32::from_rgb(16, 185, 129),
                warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(239, 68, 68),
                row_hover: Color32::from_rgb(31, 43, 60),
                row_selected: Color32::from_rgb(21, 62, 82),
            },
            ThemeMode::Light => Self {
                bg: Color32::from_rgb(241, 245, 249),
                surface: Color32::from_rgb(255, 255, 255),
                surface_alt: Color32::from_rgb(248, 250, 252),
                header_bg: Color32::from_rgb(255, 255, 255),
                border: Color32::from_rgb(203, 213, 225),
                text: Color32::from_rgb(15, 23, 42),
                text_muted: Color32::from_rgb(100, 116, 139),
                accent: Color32::from_rgb(2, 132, 199),
                accent_soft: Color32::from_rgba_premultiplied(2, 132, 199, 28),
                success: Color32::from_rgb(5, 150, 105),
                warning: Color32::from_rgb(217, 119, 6),
                danger: Color32::from_rgb(220, 38, 38),
                row_hover: Color32::from_rgb(238, 244, 251),
                row_selected: Color32::from_rgb(219, 238, 250),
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
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        ctx.set_global_style(style);
    }
}

/// Draws a sleek Glary-style proportional usage bar.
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
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter();
    let radius = CornerRadius::same(4);
    painter.rect_filled(rect, radius, palette.surface_alt);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, palette.border),
        egui::StrokeKind::Inside,
    );

    if f > 0.0 {
        let fill_w = (rect.width() * f).max(if f > 0.002 { 3.0 } else { 0.0 });
        let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(fill_w, rect.height()));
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
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(10.5).strong().color(fg));
        });
}

/// Returns a semantic color based on disk fullness ratio.
pub fn usage_color(fraction: f32, palette: Palette) -> Color32 {
    if fraction >= 0.88 {
        palette.danger
    } else if fraction >= 0.72 {
        palette.warning
    } else {
        palette.accent
    }
}
