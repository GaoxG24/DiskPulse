use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use egui::Color32;

/// Formats a byte count into a human-readable string (e.g., `12.4 GB`).
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;

    let b = bytes as f64;
    if b >= TB {
        format!("{:.2} TB", b / TB)
    } else if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Formats an integer with comma thousands separators.
pub fn format_count(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &ch) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch as char);
    }
    out
}

/// Formats a duration concisely (`320 ms`, `2.4 s`, `1m 12s`).
pub fn format_duration(d: Duration) -> String {
    let ms = d.as_millis();
    if ms < 1000 {
        format!("{ms} ms")
    } else if ms < 60_000 {
        format!("{:.1} s", d.as_secs_f64())
    } else {
        let secs = d.as_secs();
        format!("{}m {}s", secs / 60, secs % 60)
    }
}

/// Converts a `SystemTime` to Unix epoch seconds.
pub fn system_time_to_unix(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(_) => 0,
    }
}

/// Formats a Unix timestamp (UTC) as `YYYY-MM-DD HH:MM` without heavy date crates.
pub fn format_unix_date(secs: i64) -> String {
    if secs <= 0 {
        return "-".to_string();
    }
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;

    // Howard Hinnant's civil_from_days algorithm
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02}")
}

/// System + current process resident RAM snapshot in bytes.
#[derive(Debug, Clone, Copy, Default)]
pub struct RamSnapshot {
    pub total: u64,
    pub used: u64,
    pub available: u64,
    pub app_rss: u64,
}

/// Reads current process resident RAM in bytes cheaply (`VmRSS` handles any kernel page size).
pub fn current_process_ram_bytes() -> Option<u64> {
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:")
                && let Some(kb) = rest.split_whitespace().next().and_then(|v| v.parse::<u64>().ok())
            {
                return Some(kb.saturating_mul(1024));
            }
        }
    }
    None
}

/// Reads system RAM + process RAM cleanly without holding a permanent `sysinfo::System`.
pub fn system_and_process_ram() -> RamSnapshot {
    let mut total = 0u64;
    let mut available = 0u64;
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                if let Some(kb) = rest.split_whitespace().next().and_then(|v| v.parse::<u64>().ok()) {
                    total = kb.saturating_mul(1024);
                }
            } else if let Some(rest) = line.strip_prefix("MemAvailable:")
                && let Some(kb) = rest.split_whitespace().next().and_then(|v| v.parse::<u64>().ok())
            {
                available = kb.saturating_mul(1024);
            }
        }
    }
    let used = total.saturating_sub(available);
    RamSnapshot {
        total,
        used,
        available,
        app_rss: current_process_ram_bytes().unwrap_or(0),
    }
}

/// Bounded iterative directory walker (safe depth, skips symlinks, cancellable, replaces `jwalk`).
pub fn walk_files(
    root: &Path,
    max_depth: Option<usize>,
    skip_hidden: bool,
    cancel: &std::sync::atomic::AtomicBool,
    dir_filter: &impl Fn(&Path, &std::fs::Metadata) -> bool,
    mut on_file: impl FnMut(&Path, &std::fs::Metadata),
) {
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            let name = entry.file_name();
            if skip_hidden && depth > 0 && name.to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                if max_depth.is_some_and(|m| depth + 1 > m) {
                    continue;
                }
                if dir_filter(&path, &meta) {
                    stack.push((path, depth + 1));
                }
            } else if meta.is_file() {
                on_file(&path, &meta);
            }
        }
    }
}

/// Extracts high-res PNG/WebP app icon from `.apk` / `.xapk` / `.apks` ZIP entries.
pub fn extract_apk_icon_rgba(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
    let mut scored: Vec<(i32, usize)> = Vec::new();
    let max_entries = archive.len().min(800);
    for idx in 0..max_entries {
        let Ok(entry) = archive.by_index(idx) else {
            continue;
        };
        let name = entry.name().to_ascii_lowercase();
        if entry.is_dir() || entry.size() == 0 || entry.size() > 2 * 1024 * 1024 {
            continue;
        }
        if !(name.ends_with(".png") || name.ends_with(".webp")) {
            continue;
        }
        let fname = name.rsplit('/').next().unwrap_or("");
        let in_res = name.starts_with("res/") || !name.contains('/');
        if !in_res {
            continue;
        }
        let mut score = 0i32;
        if fname.contains("ic_launcher") {
            score += 100;
        } else if fname.contains("launcher") {
            score += 80;
        } else if fname.contains("app_icon") || fname == "icon.png" || fname == "icon.webp" {
            score += 65;
        } else if fname.contains("icon") {
            score += 35;
        } else {
            continue;
        }
        if name.contains("xxxhdpi") {
            score += 40;
        } else if name.contains("xxhdpi") {
            score += 32;
        } else if name.contains("xhdpi") {
            score += 24;
        } else if name.contains("hdpi") {
            score += 16;
        } else if name.contains("mdpi") {
            score += 8;
        }
        if fname.contains("foreground") || fname.contains("background") || fname.contains("monochrome") {
            score -= 50;
        }
        if fname.contains("round") {
            score -= 5;
        }
        scored.push((score, idx));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, idx) in scored.into_iter().take(4) {
        let Ok(entry) = archive.by_index(idx) else {
            continue;
        };
        let mut buf = Vec::with_capacity(entry.size().min(2 * 1024 * 1024) as usize);
        if entry.take(2 * 1024 * 1024).read_to_end(&mut buf).is_ok()
            && let Ok(img) = image::load_from_memory(&buf)
        {
            let rgba = img.thumbnail(96, 96).to_rgba8();
            return Some((rgba.width(), rgba.height(), rgba.into_raw()));
        }
    }
    None
}

/// High-level file category for Glary-style breakdown bars and icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileCategory {
    Videos,
    Audio,
    Images,
    Archives,
    Documents,
    ExecutablesGames,
    CodeData,
    TempLogs,
    Other,
}

impl FileCategory {
    pub const ALL: [FileCategory; 9] = [
        FileCategory::Videos,
        FileCategory::Images,
        FileCategory::Audio,
        FileCategory::Archives,
        FileCategory::ExecutablesGames,
        FileCategory::Documents,
        FileCategory::CodeData,
        FileCategory::TempLogs,
        FileCategory::Other,
    ];

    pub fn color(self) -> Color32 {
        match self {
            Self::Videos => Color32::from_rgb(244, 63, 94),
            Self::Images => Color32::from_rgb(168, 85, 247),
            Self::Audio => Color32::from_rgb(236, 72, 153),
            Self::Archives => Color32::from_rgb(245, 158, 11),
            Self::ExecutablesGames => Color32::from_rgb(6, 182, 212),
            Self::Documents => Color32::from_rgb(59, 130, 246),
            Self::CodeData => Color32::from_rgb(16, 185, 129),
            Self::TempLogs => Color32::from_rgb(249, 115, 22),
            Self::Other => Color32::from_rgb(100, 116, 139),
        }
    }

    pub fn from_extension(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "flv" | "m4v" => Self::Videos,
            "mp3" | "flac" | "wav" | "ogg" | "aac" | "m4a" | "opus" | "wma" => Self::Audio,
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "ico" | "raw" | "heic"
            | "tiff" => Self::Images,
            "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "bz2" | "iso" | "img"
            | "nsp" | "xci" | "wux" | "rvz" | "wbfs" | "apk" | "deb" | "rpm" => Self::Archives,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md"
            | "odt" | "csv" | "epub" | "rtf" => Self::Documents,
            "exe" | "msi" | "dll" | "so" | "appimage" | "bin" | "pak" | "vpk" | "ucas"
            | "utoc" | "rpf" | "vdi" | "vmdk" | "qcow2" => Self::ExecutablesGames,
            "rs" | "py" | "js" | "ts" | "tsx" | "c" | "cpp" | "h" | "hpp" | "java" | "go"
            | "json" | "toml" | "yaml" | "yml" | "xml" | "html" | "css" | "sql" | "db"
            | "sqlite" | "rlib" | "rmeta" | "o" => Self::CodeData,
            "tmp" | "temp" | "log" | "bak" | "old" | "dmp" | "cache" | "crdownload"
            | "part" => Self::TempLogs,
            _ => Self::Other,
        }
    }

    pub fn from_path(path: &Path) -> Self {
        path.extension()
            .and_then(|e| e.to_str())
            .map(Self::from_extension)
            .unwrap_or(Self::Other)
    }
}

/// Checks whether a filename or path looks like a common Linux virtual filesystem mount.
pub fn is_virtual_system_dir(path: &Path) -> bool {
    let s = path.to_string_lossy();
    matches!(
        s.as_ref(),
        "/proc" | "/sys" | "/dev" | "/run" | "/snap"
    ) || s.starts_with("/proc/")
        || s.starts_with("/sys/")
        || s.starts_with("/dev/")
}

/// Checks whether a directory is a protected OS, app-data, or credential location
/// that automated cleaners/duplicate/empty scanners must never touch.
pub fn is_protected_dir(path: &Path) -> bool {
    if is_virtual_system_dir(path) {
        return true;
    }
    let s = path.to_string_lossy();
    let lower = s.to_ascii_lowercase();

    if let Some(name) = path.file_name().and_then(|n| n.to_str())
        && matches!(
            name,
            ".git"
                | ".svn"
                | ".hg"
                | "node_modules"
                | ".venv"
                | "__pycache__"
                | ".ssh"
                | ".gnupg"
                | "Trash"
                | "$Recycle.Bin"
                | "System Volume Information"
        )
    {
        return true;
    }

    if matches!(
        s.as_ref(),
        "/boot" | "/usr" | "/etc" | "/var" | "/opt" | "/bin" | "/sbin" | "/lib" | "/lib64"
    ) || s.starts_with("/usr/")
        || s.starts_with("/etc/")
        || s.starts_with("/var/")
        || s.starts_with("/boot/")
        || s.starts_with("/opt/")
        || lower.contains("/.config")
        || lower.contains("/.local/share")
        || lower.contains("/.mozilla")
        || lower.contains("/.thunderbird")
    {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn extracts_apk_icon_from_zip_and_reads_ram() {
        let ram = system_and_process_ram();
        assert!(ram.total > 0);
        assert!(ram.app_rss > 0);

        let apk_path = std::env::temp_dir().join(format!("dp_icon_test_{}.apk", std::process::id()));
        {
            let file = std::fs::File::create(&apk_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("res/mipmap-xxhdpi-v4/ic_launcher.png", opts).unwrap();
            let img = image::DynamicImage::new_rgba8(128, 128);
            let mut png_bytes = std::io::Cursor::new(Vec::new());
            img.write_to(&mut png_bytes, image::ImageFormat::Png).unwrap();
            zw.write_all(&png_bytes.into_inner()).unwrap();
            zw.finish().unwrap();
        }
        let decoded = extract_apk_icon_rgba(&apk_path);
        let _ = std::fs::remove_file(&apk_path);
        let (w, h, rgba) = decoded.expect("APK launcher icon should decode");
        assert_eq!((w, h), (96, 96));
        assert_eq!(rgba.len(), 96 * 96 * 4);
    }
}
