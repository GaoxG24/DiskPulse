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

/// Reads current process resident RAM in bytes cheaply without keeping a `sysinfo::System` around.
pub fn current_process_ram_bytes() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(statm) = std::fs::read_to_string("/proc/self/statm") {
            let mut parts = statm.split_whitespace();
            let _total_pages = parts.next()?;
            let rss_pages: u64 = parts.next()?.parse().ok()?;
            return Some(rss_pages * 4096);
        }
        None
    }
    #[cfg(not(target_os = "linux"))]
    {
        use sysinfo::{Pid, ProcessRefreshKind, RefreshKind, System};
        let pid = Pid::from_u32(std::process::id());
        let mut sys = System::new_with_specifics(
            RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing().with_memory()),
        )
        .ok()?;
        sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), false);
        sys.process(pid).map(|p| p.memory())
    }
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
    #[cfg(target_os = "linux")]
    {
        let s = path.to_string_lossy();
        matches!(
            s.as_ref(),
            "/proc" | "/sys" | "/dev" | "/run" | "/snap"
        ) || s.starts_with("/proc/")
            || s.starts_with("/sys/")
            || s.starts_with("/dev/")
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
        false
    }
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

    #[cfg(target_os = "android")]
    {
        if lower == "/storage/emulated/0/android"
            || lower.starts_with("/storage/emulated/0/android/")
            || lower.contains("/android/data")
            || lower.contains("/android/obb")
            || lower.contains("/android/media")
        {
            return true;
        }
    }

    #[cfg(target_os = "linux")]
    {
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
    }

    #[cfg(target_os = "windows")]
    {
        if lower.contains(r":\windows")
            || lower.contains(r":\program files")
            || lower.contains(r":\programdata")
            || lower.contains(r"\appdata")
        {
            return true;
        }
    }

    let _ = lower;
    false
}
