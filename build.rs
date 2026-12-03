fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "DiskPulse");
        res.set("FileDescription", "DiskPulse - Disk Analyzer & Cleaner");
        res.set("LegalCopyright", "MIT License");
        if let Err(e) = res.compile() {
            eprintln!("Warning: winres failed: {e}");
        }
    }
}
