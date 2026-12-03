use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use crate::utils::is_virtual_system_dir;

#[derive(Debug, Clone)]
pub struct EmptyFolderItem {
    pub path: PathBuf,
    pub selected: bool,
}

#[derive(Debug, Clone)]
pub struct EmptyScanResult {
    pub root: PathBuf,
    pub folders: Vec<EmptyFolderItem>,
    pub scanned_dirs: u64,
    pub elapsed: Duration,
    pub cancelled: bool,
}

fn scan_empty_rec(
    dir: &Path,
    skip_hidden: bool,
    cancel: &AtomicBool,
    scanned_dirs: &AtomicU64,
    out: &mut Vec<EmptyFolderItem>,
) -> bool {
    if cancel.load(Ordering::Relaxed) || is_virtual_system_dir(dir) {
        return false;
    }
    scanned_dirs.fetch_add(1, Ordering::Relaxed);

    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };

    let mut has_non_empty_child = false;
    let mut subdir_count = 0usize;

    for entry in entries.flatten() {
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if skip_hidden && name_str.starts_with('.') {
            has_non_empty_child = true;
            continue;
        }
        // Protect VCS / system metadata folders even if hidden scanning is enabled
        if matches!(name_str.as_ref(), ".git" | ".svn" | ".hg" | "node_modules") {
            has_non_empty_child = true;
            continue;
        }
        let p = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&p) else {
            has_non_empty_child = true;
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            has_non_empty_child = true;
            continue;
        }
        subdir_count += 1;
        let child_is_empty = scan_empty_rec(&p, skip_hidden, cancel, scanned_dirs, out);
        if !child_is_empty {
            has_non_empty_child = true;
        }
    }

    let is_empty = !has_non_empty_child;
    if is_empty && subdir_count == 0 {
        out.push(EmptyFolderItem {
            path: dir.to_path_buf(),
            selected: true,
        });
    } else if is_empty && subdir_count > 0 {
        // Parent whose only subdirectories are empty is also effectively empty once cleaned
        out.push(EmptyFolderItem {
            path: dir.to_path_buf(),
            selected: true,
        });
    }
    is_empty
}

pub fn run_empty_scan(
    root: PathBuf,
    skip_hidden: bool,
    cancel: Arc<AtomicBool>,
    scanned_dirs: Arc<AtomicU64>,
) -> EmptyScanResult {
    let start = std::time::Instant::now();
    let mut folders = Vec::new();
    let _ = scan_empty_rec(&root, skip_hidden, &cancel, &scanned_dirs, &mut folders);
    // Don't suggest deleting the root folder itself
    folders.retain(|item| item.path != root);
    // Sort deepest paths first so bottom-up deletion succeeds cleanly
    folders.sort_by(|a, b| {
        b.path
            .components()
            .count()
            .cmp(&a.path.components().count())
            .then_with(|| a.path.cmp(&b.path))
    });

    EmptyScanResult {
        root,
        folders,
        scanned_dirs: scanned_dirs.load(Ordering::Relaxed),
        elapsed: start.elapsed(),
        cancelled: cancel.load(Ordering::Relaxed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_empty_nested_folders_deepest_first() {
        let base = std::env::temp_dir().join(format!("diskpulse_empty_test_{}", std::process::id()));
        let nested_empty = base.join("a/b");
        let non_empty = base.join("c");
        std::fs::create_dir_all(&nested_empty).unwrap();
        std::fs::create_dir_all(&non_empty).unwrap();
        std::fs::write(non_empty.join("keep.txt"), b"ok").unwrap();

        let res = run_empty_scan(
            base.clone(),
            true,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU64::new(0)),
        );
        assert_eq!(res.folders.len(), 2);
        assert_eq!(res.folders[0].path, nested_empty);
        assert_eq!(res.folders[1].path, base.join("a"));

        let _ = std::fs::remove_dir_all(&base);
    }
}
