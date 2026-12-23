#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result<()> {
    diskpulse::run_preview()
}

#[cfg(target_os = "android")]
fn main() {}
