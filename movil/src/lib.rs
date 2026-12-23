pub mod app;
pub mod core;
pub mod i18n;
pub mod models;
pub mod platform;
pub mod theme;
pub mod ui;

use app::DiskPulseMobileApp;

#[cfg(not(target_os = "android"))]
pub fn run_preview() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DiskPulse Mobile (Rust egui)")
            .with_inner_size([412.0, 880.0])
            .with_min_inner_size([360.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "DiskPulse",
        options,
        Box::new(|cc| Ok(Box::new(DiskPulseMobileApp::new(cc)))),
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
        Box::new(move |cc| Ok(Box::new(DiskPulseMobileApp::new_android(cc, app_handle)))),
    );
}
