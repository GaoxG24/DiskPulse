use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use rayon::prelude::*;

use crate::utils::{is_virtual_system_dir, system_time_to_unix};

#[derive(Debug, Clone)]
pub struct DuplicateFile {
    pub path: PathBuf,
    pub modified_unix: i64,
    pub selected: bool,
}

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub file_size: u64,
    pub hash_hex: String,
    pub files: Vec<DuplicateFile>,
}

impl DuplicateGroup {
    pub fn wasted_bytes(&self) -> u64 {
        self.file_size
            .saturating_mul(self.files.len().saturating_sub(1) as u64)
    }
}

#[derive(Debug, Clone)]
pub struct DuplicateScanResult {
    pub root: PathBuf,
    pub groups: Vec<DuplicateGroup>,
    pub total_files_checked: u64,
    pub total_wasted_bytes: u64,
    pub elapsed: Duration,
    pub cancelled: bool,
}

#[derive(Default, Clone)]
pub struct DuplicateProgress {
    pub stage: Arc<AtomicU64>, // 1=walk, 2=partial hash, 3=full hash
    pub processed: Arc<AtomicU64>,
    pub candidates: Arc<AtomicU64>,
}

fn partial_hash(path: &Path, size: u64) -> Option<[u8; 32]> {
    let mut file = File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 4096];

    let n = file.read(&mut buf).ok()?;
    hasher.update(&buf[..n]);

    if size > 8192 {
        let mid = size / 2;
        if file.seek(SeekFrom::Start(mid)).is_ok()
            && let Ok(m) = file.read(&mut buf)
        {
            hasher.update(&buf[..m]);
        }
        if file.seek(SeekFrom::End(-4096)).is_ok()
            && let Ok(e) = file.read(&mut buf)
        {
            hasher.update(&buf[..e]);
        }
    }
    Some(*hasher.finalize().as_bytes())
}

fn full_hash(path: &Path, cancel: &AtomicBool) -> Option<[u8; 32]> {
    let mut file = File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 65_536];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(*hasher.finalize().as_bytes())
}

#[cfg(unix)]
fn dev_id(meta: &std::fs::Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(meta.dev())
}

#[cfg(not(unix))]
fn dev_id(_meta: &std::fs::Metadata) -> Option<u64> {
    None
}

pub fn run_duplicate_scan(
    root: PathBuf,
    min_size_bytes: u64,
    stay_on_fs: bool,
    skip_hidden: bool,
    cancel: Arc<AtomicBool>,
    progress: DuplicateProgress,
) -> DuplicateScanResult {
    let start = std::time::Instant::now();
    progress.stage.store(1, Ordering::Relaxed);

    let root_dev = std::fs::symlink_metadata(&root).ok().and_then(|m| dev_id(&m));
    let mut by_size: HashMap<u64, Vec<(PathBuf, i64)>> = HashMap::new();
    let mut total_files_checked = 0u64;

    let walker = jwalk::WalkDir::new(&root)
        .skip_hidden(skip_hidden)
        .follow_links(false)
        .process_read_dir(move |_depth, _path, _read_dir_state, children| {
            children.retain(|res| match res {
                Ok(entry) => {
                    let p = entry.path();
                    if is_virtual_system_dir(&p) {
                        return false;
                    }
                    if stay_on_fs
                        && entry.file_type().is_dir()
                        && let (Some(rdev), Ok(m)) = (root_dev, entry.metadata())
                        && let Some(cdev) = dev_id(&m)
                    {
                        return rdev == cdev;
                    }
                    true
                }
                Err(_) => false,
            });
        });

    for entry in walker {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(e) = entry else { continue };
        if !e.file_type().is_file() {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        let size = meta.len();
        total_files_checked += 1;
        progress.processed.fetch_add(1, Ordering::Relaxed);
        if size < min_size_bytes.max(1) {
            continue;
        }
        let mod_unix = meta.modified().map(system_time_to_unix).unwrap_or(0);
        by_size.entry(size).or_default().push((e.path(), mod_unix));
    }

    // Filter out unique sizes immediately
    let size_groups: Vec<(u64, Vec<(PathBuf, i64)>)> = by_size
        .into_iter()
        .filter(|(_, list)| list.len() >= 2)
        .collect();

    let cand_count: u64 = size_groups.iter().map(|(_, v)| v.len() as u64).sum();
    progress.candidates.store(cand_count, Ordering::Relaxed);
    progress.processed.store(0, Ordering::Relaxed);
    progress.stage.store(2, Ordering::Relaxed);

    // Stage 2: Partial BLAKE3 hash
    let partial_input: Vec<(u64, PathBuf, i64)> = size_groups
        .into_iter()
        .flat_map(|(sz, v)| v.into_iter().map(move |(p, m)| (sz, p, m)))
        .collect();

    let partial_hashed: Vec<(u64, [u8; 32], PathBuf, i64)> = partial_input
        .into_par_iter()
        .filter_map(|(sz, p, m)| {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            progress.processed.fetch_add(1, Ordering::Relaxed);
            let ph = partial_hash(&p, sz)?;
            Some((sz, ph, p, m))
        })
        .collect();

    let mut by_partial: HashMap<(u64, [u8; 32]), Vec<(PathBuf, i64)>> = HashMap::new();
    for (sz, ph, p, m) in partial_hashed {
        by_partial.entry((sz, ph)).or_default().push((p, m));
    }

    let partial_groups: Vec<(u64, Vec<(PathBuf, i64)>)> = by_partial
        .into_iter()
        .filter(|(_, list)| list.len() >= 2)
        .map(|((sz, _), list)| (sz, list))
        .collect();

    let full_cand_count: u64 = partial_groups.iter().map(|(_, v)| v.len() as u64).sum();
    progress.candidates.store(full_cand_count, Ordering::Relaxed);
    progress.processed.store(0, Ordering::Relaxed);
    progress.stage.store(3, Ordering::Relaxed);

    // Stage 3: Full BLAKE3 hash
    let full_input: Vec<(u64, PathBuf, i64)> = partial_groups
        .into_iter()
        .flat_map(|(sz, v)| v.into_iter().map(move |(p, m)| (sz, p, m)))
        .collect();

    let full_hashed: Vec<(u64, [u8; 32], PathBuf, i64)> = full_input
        .into_par_iter()
        .filter_map(|(sz, p, m)| {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            progress.processed.fetch_add(1, Ordering::Relaxed);
            let fh = full_hash(&p, &cancel)?;
            Some((sz, fh, p, m))
        })
        .collect();

    let mut by_full: HashMap<(u64, [u8; 32]), Vec<(PathBuf, i64)>> = HashMap::new();
    for (sz, fh, p, m) in full_hashed {
        by_full.entry((sz, fh)).or_default().push((p, m));
    }

    let mut groups: Vec<DuplicateGroup> = by_full
        .into_iter()
        .filter(|(_, list)| list.len() >= 2)
        .map(|((sz, hash), mut list)| {
            list.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
            let hex = hash[..8]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>();
            // By default, leave the oldest/first file unchecked and select extra copies
            let files = list
                .into_iter()
                .enumerate()
                .map(|(i, (path, modified_unix))| DuplicateFile {
                    path,
                    modified_unix,
                    selected: i > 0,
                })
                .collect();
            DuplicateGroup {
                file_size: sz,
                hash_hex: hex,
                files,
            }
        })
        .collect();

    groups.sort_by(|a, b| b.wasted_bytes().cmp(&a.wasted_bytes()));
    let total_wasted_bytes = groups.iter().map(DuplicateGroup::wasted_bytes).sum();

    DuplicateScanResult {
        root,
        groups,
        total_files_checked,
        total_wasted_bytes,
        elapsed: start.elapsed(),
        cancelled: cancel.load(Ordering::Relaxed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_exact_duplicates_only() {
        let base = std::env::temp_dir().join(format!("diskpulse_dup_test_{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let data = vec![42u8; 16_384];
        let mut diff = data.clone();
        diff[8000] = 99; // Same size and edges, differs only in middle!

        std::fs::write(base.join("copy1.dat"), &data).unwrap();
        std::fs::write(base.join("copy2.dat"), &data).unwrap();
        std::fs::write(base.join("unique_middle.dat"), &diff).unwrap();

        let res = run_duplicate_scan(
            base.clone(),
            1024,
            true,
            false,
            Arc::new(AtomicBool::new(false)),
            DuplicateProgress::default(),
        );
        assert_eq!(res.groups.len(), 1);
        assert_eq!(res.groups[0].files.len(), 2);
        assert_eq!(res.total_wasted_bytes, 16_384);

        let _ = std::fs::remove_dir_all(&base);
    }
}
