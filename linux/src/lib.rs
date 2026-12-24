pub mod app;
pub mod i18n;
pub mod platform;
pub mod scanner;
pub mod theme;
pub mod transfer;
pub mod ui;
pub mod utils;

use app::DiskPulseApp;

const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

pub fn run_desktop() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("DiskPulse — Disk Analyzer & Cleaner")
        .with_inner_size([1120.0, 720.0])
        .with_min_inner_size([360.0, 480.0]);

    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON_PNG) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "DiskPulse",
        options,
        Box::new(|cc| Ok(Box::new(DiskPulseApp::new(cc)))),
    )
}
