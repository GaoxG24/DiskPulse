pub mod app;
pub mod i18n;
pub mod platform;
pub mod scanner;
pub mod theme;
pub mod ui;
pub mod utils;

use app::DiskPulseApp;

#[cfg(not(target_os = "android"))]
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

#[cfg(not(target_os = "android"))]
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

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    let app_handle = app.clone();
    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "DiskPulse",
        options,
        Box::new(move |cc| Ok(Box::new(DiskPulseApp::new_android(cc, app_handle)))),
    );
}
