use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use rayon::prelude::*;

use crate::utils::{FileCategory, is_virtual_system_dir, system_time_to_unix};

const MAX_TOP_FILES: usize = 500;

#[derive(Debug, Clone)]
pub struct FolderNode {
    pub name: Box<str>,
    pub parent: Option<u32>,
    pub children: Vec<u32>,
    pub direct_size: u64,
    pub total_size: u64,
    pub file_count: u64,
    pub folder_count: u64,
    pub modified_unix: i64,
}

#[derive(Debug, Clone)]
pub struct DirectFileEntry {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub modified_unix: i64,
    pub category: FileCategory,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LargeFileEntry {
    pub size: u64,
    pub path: PathBuf,
    pub modified_unix: i64,
    pub category: FileCategory,
}

impl Ord for LargeFileEntry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.size
            .cmp(&other.size)
            .then_with(|| self.path.cmp(&other.path))
    }
}

impl PartialOrd for LargeFileEntry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TypeStat {
    pub size: u64,
    pub count: u64,
}

#[derive(Debug, Clone)]
pub struct DiskScanResult {
    pub root_path: PathBuf,
    pub nodes: Vec<FolderNode>,
    pub type_stats: [TypeStat; 9],
    pub top_files: Vec<LargeFileEntry>,
    pub elapsed: Duration,
    pub skipped_errors: u64,
    pub cancelled: bool,
}

impl DiskScanResult {
    pub fn total_size(&self) -> u64 {
        self.nodes.first().map(|n| n.total_size).unwrap_or(0)
    }

    pub fn total_files(&self) -> u64 {
        self.nodes.first().map(|n| n.file_count).unwrap_or(0)
    }

    pub fn total_folders(&self) -> u64 {
        self.nodes.first().map(|n| n.folder_count).unwrap_or(0)
    }

    /// Reconstructs the filesystem path of a folder node without storing full paths per node.
    pub fn node_path(&self, mut id: u32) -> PathBuf {
        if id == 0 {
            return self.root_path.clone();
        }
        let mut parts: Vec<&str> = Vec::new();
        while let Some(node) = self.nodes.get(id as usize) {
            if let Some(parent) = node.parent {
                parts.push(&node.name);
                id = parent;
            } else {
                break;
            }
        }
        let mut path = self.root_path.clone();
        for seg in parts.into_iter().rev() {
            path.push(seg);
        }
        path
    }

    /// Reads direct files inside `node_id` on demand so we don't hold millions of filenames in RAM.
    pub fn read_direct_files(&self, node_id: u32) -> Vec<DirectFileEntry> {
        let dir_path = self.node_path(node_id);
        let Ok(entries) = std::fs::read_dir(&dir_path) else {
            return Vec::new();
        };
        let mut files = Vec::new();
        for entry in entries.flatten() {
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if meta.is_file() {
                let name = entry.file_name().to_string_lossy().to_string();
                let path = entry.path();
                let modified_unix = meta.modified().map(system_time_to_unix).unwrap_or(0);
                let category = FileCategory::from_path(&path);
                files.push(DirectFileEntry {
                    name,
                    path,
                    size: meta.len(),
                    modified_unix,
                    category,
                });
            }
        }
        files.sort_by(|a, b| b.size.cmp(&a.size));
        files
    }

    /// Updates tree totals after a file or subfolder under `parent_id` is removed.
    pub fn subtract_removed_dir(&mut self, removed_id: u32) {
        let Some(node) = self.nodes.get(removed_id as usize).cloned() else {
            return;
        };
        let mut cur = node.parent;
        while let Some(pid) = cur {
            if let Some(p) = self.nodes.get_mut(pid as usize) {
                p.total_size = p.total_size.saturating_sub(node.total_size);
                p.file_count = p.file_count.saturating_sub(node.file_count);
                p.folder_count = p.folder_count.saturating_sub(node.folder_count + 1);
                if pid == node.parent.unwrap_or(u32::MAX) {
                    p.children.retain(|&c| c != removed_id);
                }
                cur = p.parent;
            } else {
                break;
            }
        }
        if let Some(target) = self.nodes.get_mut(removed_id as usize) {
            target.total_size = 0;
            target.direct_size = 0;
            target.file_count = 0;
            target.folder_count = 0;
            target.children.clear();
        }
    }

    /// Updates tree totals after a direct file in `parent_id` is deleted.
    pub fn subtract_removed_file(&mut self, parent_id: u32, file_path: &Path, size: u64) {
        if let Some(p) = self.nodes.get_mut(parent_id as usize) {
            p.direct_size = p.direct_size.saturating_sub(size);
        }
        let mut cur = Some(parent_id);
        while let Some(nid) = cur {
            if let Some(n) = self.nodes.get_mut(nid as usize) {
                n.total_size = n.total_size.saturating_sub(size);
                n.file_count = n.file_count.saturating_sub(1);
                cur = n.parent;
            } else {
                break;
            }
        }
        self.top_files.retain(|f| f.path != file_path);
    }
}

#[derive(Default, Clone)]
pub struct DiskScanProgress {
    pub scanned_files: Arc<AtomicU64>,
    pub scanned_dirs: Arc<AtomicU64>,
    pub scanned_bytes: Arc<AtomicU64>,
    pub errors: Arc<AtomicU64>,
}

struct TempNode {
    name: Box<str>,
    direct_size: u64,
    total_size: u64,
    file_count: u64,
    folder_count: u64,
    modified_unix: i64,
    children: Vec<TempNode>,
}

struct SubtreeStats {
    node: TempNode,
    type_stats: [TypeStat; 9],
    top_files: BinaryHeap<Reverse<LargeFileEntry>>,
}

fn category_index(cat: FileCategory) -> usize {
    match cat {
        FileCategory::Videos => 0,
        FileCategory::Images => 1,
        FileCategory::Audio => 2,
        FileCategory::Archives => 3,
        FileCategory::ExecutablesGames => 4,
        FileCategory::Documents => 5,
        FileCategory::CodeData => 6,
        FileCategory::TempLogs => 7,
        FileCategory::Other => 8,
    }
}

fn push_top_file(heap: &mut BinaryHeap<Reverse<LargeFileEntry>>, entry: LargeFileEntry) {
    if heap.len() < MAX_TOP_FILES {
        heap.push(Reverse(entry));
    } else if let Some(mut min_top) = heap.peek_mut()
        && entry.size > min_top.0.size
    {
        *min_top = Reverse(entry);
    }
}

fn merge_top_files(
    dst: &mut BinaryHeap<Reverse<LargeFileEntry>>,
    src: BinaryHeap<Reverse<LargeFileEntry>>,
) {
    for Reverse(entry) in src {
        push_top_file(dst, entry);
    }
}

#[cfg(unix)]
fn device_id(meta: &std::fs::Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(meta.dev())
}

#[cfg(not(unix))]
fn device_id(_meta: &std::fs::Metadata) -> Option<u64> {
    None
}

fn scan_subtree(
    dir_path: &Path,
    dir_name: Box<str>,
    root_dev: Option<u64>,
    stay_on_fs: bool,
    cancel: &AtomicBool,
    progress: &DiskScanProgress,
    depth: u32,
) -> SubtreeStats {
    let mut type_stats = [TypeStat::default(); 9];
    let mut top_files = BinaryHeap::with_capacity(MAX_TOP_FILES.min(64));

    if cancel.load(Ordering::Relaxed) {
        return SubtreeStats {
            node: TempNode {
                name: dir_name,
                direct_size: 0,
                total_size: 0,
                file_count: 0,
                folder_count: 0,
                modified_unix: 0,
                children: Vec::new(),
            },
            type_stats,
            top_files,
        };
    }

    progress.scanned_dirs.fetch_add(1, Ordering::Relaxed);

    let dir_meta = std::fs::symlink_metadata(dir_path).ok();
    let mut modified_unix = dir_meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .map(system_time_to_unix)
        .unwrap_or(0);

    let entries = match std::fs::read_dir(dir_path) {
        Ok(rd) => rd,
        Err(_) => {
            progress.errors.fetch_add(1, Ordering::Relaxed);
            return SubtreeStats {
                node: TempNode {
                    name: dir_name,
                    direct_size: 0,
                    total_size: 0,
                    file_count: 0,
                    folder_count: 0,
                    modified_unix,
                    children: Vec::new(),
                },
                type_stats,
                top_files,
            };
        }
    };

    let mut direct_size = 0u64;
    let mut direct_files = 0u64;
    let mut subdirs: Vec<(PathBuf, Box<str>)> = Vec::new();

    for entry_res in entries {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(entry) = entry_res else {
            progress.errors.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            progress.errors.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        let ftype = meta.file_type();
        if ftype.is_symlink() {
            continue;
        }

        if ftype.is_dir() {
            if is_virtual_system_dir(&path) {
                continue;
            }
            if stay_on_fs
                && let (Some(rdev), Some(cdev)) = (root_dev, device_id(&meta))
                && rdev != cdev
            {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned().into_boxed_str();
            subdirs.push((path, name));
        } else if ftype.is_file() {
            let size = meta.len();
            let f_mod = meta.modified().map(system_time_to_unix).unwrap_or(0);
            if f_mod > modified_unix {
                modified_unix = f_mod;
            }
            direct_size = direct_size.saturating_add(size);
            direct_files += 1;

            let cat = FileCategory::from_path(&path);
            let idx = category_index(cat);
            type_stats[idx].size = type_stats[idx].size.saturating_add(size);
            type_stats[idx].count += 1;

            if size >= 1_048_576 {
                push_top_file(
                    &mut top_files,
                    LargeFileEntry {
                        size,
                        path,
                        modified_unix: f_mod,
                        category: cat,
                    },
                );
            }
        }
    }

    progress
        .scanned_files
        .fetch_add(direct_files, Ordering::Relaxed);
    progress
        .scanned_bytes
        .fetch_add(direct_size, Ordering::Relaxed);

    let child_results: Vec<SubtreeStats> = if subdirs.len() > 1 && depth < 6 {
        subdirs
            .into_par_iter()
            .map(|(sub_path, sub_name)| {
                scan_subtree(
                    &sub_path,
                    sub_name,
                    root_dev,
                    stay_on_fs,
                    cancel,
                    progress,
                    depth + 1,
                )
            })
            .collect()
    } else {
        subdirs
            .into_iter()
            .map(|(sub_path, sub_name)| {
                scan_subtree(
                    &sub_path,
                    sub_name,
                    root_dev,
                    stay_on_fs,
                    cancel,
                    progress,
                    depth + 1,
                )
            })
            .collect()
    };

    let mut total_size = direct_size;
    let mut file_count = direct_files;
    let mut folder_count = 0u64;
    let mut children = Vec::with_capacity(child_results.len());

    for sub in child_results {
        total_size = total_size.saturating_add(sub.node.total_size);
        file_count = file_count.saturating_add(sub.node.file_count);
        folder_count = folder_count.saturating_add(1 + sub.node.folder_count);
        if sub.node.modified_unix > modified_unix {
            modified_unix = sub.node.modified_unix;
        }
        for i in 0..9 {
            type_stats[i].size = type_stats[i].size.saturating_add(sub.type_stats[i].size);
            type_stats[i].count = type_stats[i].count.saturating_add(sub.type_stats[i].count);
        }
        merge_top_files(&mut top_files, sub.top_files);
        children.push(sub.node);
    }

    children.sort_by(|a, b| b.total_size.cmp(&a.total_size));

    SubtreeStats {
        node: TempNode {
            name: dir_name,
            direct_size,
            total_size,
            file_count,
            folder_count,
            modified_unix,
            children,
        },
        type_stats,
        top_files,
    }
}

fn flatten_tree(temp: TempNode, parent: Option<u32>, out: &mut Vec<FolderNode>) -> u32 {
    let my_id = out.len() as u32;
    out.push(FolderNode {
        name: temp.name,
        parent,
        children: Vec::with_capacity(temp.children.len()),
        direct_size: temp.direct_size,
        total_size: temp.total_size,
        file_count: temp.file_count,
        folder_count: temp.folder_count,
        modified_unix: temp.modified_unix,
    });
    let mut child_ids = Vec::with_capacity(temp.children.len());
    for ch in temp.children {
        child_ids.push(flatten_tree(ch, Some(my_id), out));
    }
    out[my_id as usize].children = child_ids;
    my_id
}

pub fn run_disk_scan(
    root: PathBuf,
    stay_on_fs: bool,
    cancel: Arc<AtomicBool>,
    progress: DiskScanProgress,
) -> DiskScanResult {
    let start = std::time::Instant::now();
    let root_dev = std::fs::symlink_metadata(&root)
        .ok()
        .and_then(|m| device_id(&m));
    let root_name = root
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| root.to_string_lossy().into_owned())
        .into_boxed_str();

    let stats = scan_subtree(
        &root,
        root_name,
        root_dev,
        stay_on_fs,
        &cancel,
        &progress,
        0,
    );

    let estimated_dirs = progress.scanned_dirs.load(Ordering::Relaxed) as usize;
    let mut nodes = Vec::with_capacity(estimated_dirs.max(1));
    flatten_tree(stats.node, None, &mut nodes);

    let mut top_files: Vec<LargeFileEntry> = stats.top_files.into_iter().map(|r| r.0).collect();
    top_files.sort_by(|a, b| b.size.cmp(&a.size));

    DiskScanResult {
        root_path: root,
        nodes,
        type_stats: stats.type_stats,
        top_files,
        elapsed: start.elapsed(),
        skipped_errors: progress.errors.load(Ordering::Relaxed),
        cancelled: cancel.load(Ordering::Relaxed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_tree_and_updates_on_removal() {
        let base = std::env::temp_dir().join(format!("diskpulse_disk_test_{}", std::process::id()));
        let sub = base.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(base.join("a.txt"), vec![1u8; 100]).unwrap();
        std::fs::write(sub.join("b.bin"), vec![2u8; 250]).unwrap();

        let res = run_disk_scan(
            base.clone(),
            true,
            Arc::new(AtomicBool::new(false)),
            DiskScanProgress::default(),
        );
        assert_eq!(res.total_size(), 350);
        assert_eq!(res.total_files(), 2);
        assert_eq!(res.total_folders(), 1);
        assert_eq!(res.nodes[0].children.len(), 1);
        let sub_id = res.nodes[0].children[0];
        assert_eq!(res.node_path(sub_id), sub);
        assert_eq!(res.read_direct_files(sub_id).len(), 1);

        let _ = std::fs::remove_dir_all(&base);
    }
}
