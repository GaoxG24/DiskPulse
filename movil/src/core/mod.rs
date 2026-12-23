pub mod archives;
pub mod prefs;
pub mod rutas;
pub mod scanner;
pub mod shredder;
pub mod transfer;
pub mod trash;

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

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
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_date_ms(ms: u64) -> String {
    if ms == 0 {
        return "-".to_string();
    }
    let secs = (ms / 1000) as i64;
    let days_since_epoch = secs.div_euclid(86_400);
    let sec_of_day = secs.rem_euclid(86_400);
    let hour = sec_of_day / 3600;
    let min = (sec_of_day % 3600) / 60;
    let (year, month, day) = civil_from_days(days_since_epoch);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{min:02}")
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

pub fn dir_size(path: &std::path::Path) -> u64 {
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if meta.is_file() {
            return meta.len();
        }
        if !meta.is_dir() {
            return 0;
        }
    }
    let mut total = 0u64;
    let cancel = std::sync::atomic::AtomicBool::new(false);
    walk_tree(
        path,
        &cancel,
        |_, _| true,
        |_, _, meta| {
            total = total.saturating_add(meta.len());
        },
    );
    total
}

/// Iteratively walks `root` with `std::fs::read_dir` (never using `jwalk` or the global Rayon pool),
/// skipping symlinks and stopping promptly when `cancel` is set.
pub fn walk_tree(
    root: &std::path::Path,
    cancel: &std::sync::atomic::AtomicBool,
    mut enter_dir: impl FnMut(&std::path::Path, usize) -> bool,
    mut on_file: impl FnMut(&std::path::Path, &str, &std::fs::Metadata),
) {
    use std::sync::atomic::Ordering;

    if cancel.load(Ordering::Relaxed) || !enter_dir(root, 0) {
        return;
    }
    let mut stack: Vec<(std::path::PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let p = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if meta.is_dir() {
                let next_depth = depth + 1;
                if enter_dir(&p, next_depth) {
                    stack.push((p, next_depth));
                }
            } else if meta.is_file() {
                on_file(&p, &name, &meta);
            }
        }
    }
}
