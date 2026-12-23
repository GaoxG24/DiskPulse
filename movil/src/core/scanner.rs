use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use image::GenericImageView;
use rayon::prelude::*;
use sha2::{Digest, Sha256};

use crate::core::{dir_size, walk_tree};
use crate::core::rutas::Rutas;
use crate::models::{
    Arch, CleanCat, CleanGroup, CleanSafety, DuplicateGroup, FileKind, SimilarGroup, WaGroup,
    WaType,
};

#[derive(Debug, Clone)]
pub struct CleanScanOutcome {
    pub groups: Vec<CleanGroup>,
    pub duplicates: Vec<DuplicateGroup>,
    pub all_files: Vec<Arch>,
}

pub fn mtime_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn scan_large_files(
    rutas: &Rutas,
    kind_filter: Option<FileKind>,
    min_bytes: u64,
) -> Vec<Arch> {
    let cancel = AtomicBool::new(false);
    let count = AtomicU64::new(0);
    scan_large_files_with_progress(rutas, kind_filter, min_bytes, &cancel, &count)
}

pub fn scan_large_files_with_progress(
    rutas: &Rutas,
    kind_filter: Option<FileKind>,
    min_bytes: u64,
    cancel: &AtomicBool,
    scanned_count: &AtomicU64,
) -> Vec<Arch> {
    let mut out = Vec::new();
    for root in &rutas.roots {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        walk_tree(
            root,
            cancel,
            |dir, depth| {
                if depth > 0 {
                    let hidden = dir
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with('.'));
                    if hidden {
                        return false;
                    }
                }
                !rutas.is_forbidden(dir)
            },
            |p, name, meta| {
                scanned_count.fetch_add(1, Ordering::Relaxed);
                if name.starts_with('.') {
                    return;
                }
                let size = meta.len();
                if size < min_bytes {
                    return;
                }
                let arch = Arch::new(p.to_path_buf(), name.to_string(), size, mtime_ms(meta), false);
                if kind_filter.is_none_or(|k| arch.kind == k) {
                    out.push(arch);
                }
            },
        );
    }
    out.sort_by(|a, b| b.size.cmp(&a.size));
    out
}

pub fn scan_clean_and_duplicates<F>(
    rutas: &Rutas,
    downloads_dir: &Path,
    cancel: &AtomicBool,
    mut step_cb: F,
) -> CleanScanOutcome
where
    F: FnMut(f32, &str),
{
    step_cb(0.15, "Buscando archivos innecesarios");
    let mut thumbs_and_temp = Vec::new();
    let mut empty_dirs = Vec::new();
    let mut apks = Vec::new();
    let mut downloads = Vec::new();
    let mut all_files = Vec::new();

    let temp_exts: HashSet<&str> = ["tmp", "temp", "crdownload", "part", "partial"]
        .into_iter()
        .collect();

    for root in &rutas.roots {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        collect_clean_dir(
            root,
            root,
            rutas,
            downloads_dir,
            0,
            cancel,
            &temp_exts,
            &mut thumbs_and_temp,
            &mut empty_dirs,
            &mut apks,
            &mut downloads,
            &mut all_files,
        );
    }

    thumbs_and_temp.sort_by(|a, b| b.size.cmp(&a.size));
    apks.sort_by(|a, b| b.size.cmp(&a.size));
    downloads.sort_by(|a, b| b.size.cmp(&a.size));

    step_cb(0.60, "Buscando archivos duplicados");
    let duplicates = find_duplicates(&all_files, 1024, cancel);

    let dup_items: Vec<Arch> = duplicates
        .iter()
        .flat_map(|g| g.files.iter().skip(1).cloned())
        .collect();

    let mut groups = vec![
        CleanGroup {
            cat: CleanCat::Temp,
            safety: CleanSafety::Safe,
            items: thumbs_and_temp,
        },
        CleanGroup {
            cat: CleanCat::Empty,
            safety: CleanSafety::Safe,
            items: empty_dirs,
        },
        CleanGroup {
            cat: CleanCat::Apks,
            safety: CleanSafety::Review,
            items: apks,
        },
        CleanGroup {
            cat: CleanCat::Downloads,
            safety: CleanSafety::Review,
            items: downloads,
        },
    ];
    if !dup_items.is_empty() {
        groups.push(CleanGroup {
            cat: CleanCat::Duplicates,
            safety: CleanSafety::Review,
            items: dup_items,
        });
    }
    step_cb(1.0, "Listo");
    CleanScanOutcome {
        groups,
        duplicates,
        all_files,
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_clean_dir(
    dir: &Path,
    root: &Path,
    rutas: &Rutas,
    downloads_dir: &Path,
    depth: usize,
    cancel: &AtomicBool,
    temp_exts: &HashSet<&str>,
    thumbs_and_temp: &mut Vec<Arch>,
    empty_dirs: &mut Vec<Arch>,
    apks: &mut Vec<Arch>,
    downloads: &mut Vec<Arch>,
    all_files: &mut Vec<Arch>,
) -> usize {
    if cancel.load(Ordering::Relaxed) || rutas.is_forbidden(dir) {
        return 1;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return 1;
    };
    let mut visible_count = 0usize;
    for entry in rd.flatten() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        visible_count += 1;
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if name == ".thumbnails" {
                let sz = dir_size(&p);
                thumbs_and_temp.push(Arch::new(p, name, sz, mtime_ms(&meta), true));
                continue;
            }
            if depth == 0 && name == "Android" {
                continue;
            }
            if name.starts_with('.') {
                continue;
            }
            let child_count = collect_clean_dir(
                &p,
                root,
                rutas,
                downloads_dir,
                depth + 1,
                cancel,
                temp_exts,
                thumbs_and_temp,
                empty_dirs,
                apks,
                downloads,
                all_files,
            );
            if child_count == 0 && depth >= 1 {
                empty_dirs.push(Arch::new(p, name, 0, mtime_ms(&meta), true));
            }
        } else if meta.is_file() {
            let size = meta.len();
            let modified = mtime_ms(&meta);
            let arch = Arch::new(p.clone(), name.clone(), size, modified, false);
            if !name.starts_with('.') {
                all_files.push(arch.clone());
            }
            let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            if ext == "apk" {
                apks.push(arch);
            } else if temp_exts.contains(ext.as_str()) {
                thumbs_and_temp.push(arch);
            } else if p.starts_with(downloads_dir) {
                downloads.push(arch);
            }
        }
    }
    if dir == root { 1 } else { visible_count }
}

/// Búsqueda de duplicados en 3 fases: tamaño exacto -> huella parcial -> huella completa SHA-256.
pub fn find_duplicates(
    files: &[Arch],
    min_bytes: u64,
    cancel: &AtomicBool,
) -> Vec<DuplicateGroup> {
    let mut by_size: HashMap<u64, Vec<Arch>> = HashMap::new();
    for f in files {
        if f.size >= min_bytes && !f.is_dir {
            by_size.entry(f.size).or_default().push(f.clone());
        }
    }

    let size_groups: Vec<(u64, Vec<Arch>)> = by_size
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .collect();

    let pool = rayon::ThreadPoolBuilder::new().num_threads(3).build().ok();
    let mut partial_buckets: HashMap<(u64, [u8; 32]), Vec<Arch>> = HashMap::new();
    for (sz, grp) in size_groups {
        if cancel.load(Ordering::Relaxed) {
            return Vec::new();
        }
        let hashed: Vec<Option<(Arch, [u8; 32])>> = if let Some(p) = &pool {
            p.install(|| {
                grp.into_par_iter()
                    .filter(|_| !cancel.load(Ordering::Relaxed))
                    .map(|f| partial_hash(&f.path, sz).map(|h| (f, h)))
                    .collect()
            })
        } else {
            grp.into_iter()
                .filter(|_| !cancel.load(Ordering::Relaxed))
                .map(|f| partial_hash(&f.path, sz).map(|h| (f, h)))
                .collect()
        };
        for item in hashed.into_iter().flatten() {
            partial_buckets.entry((sz, item.1)).or_default().push(item.0);
        }
    }

    let mut full_buckets: HashMap<(u64, String), Vec<Arch>> = HashMap::new();
    let mut large_groups: Vec<(u64, Vec<Arch>)> = Vec::new();
    for ((sz, p_hash), v) in partial_buckets {
        if v.len() > 1 {
            if sz <= 16_384 {
                // `partial_hash` already read all bytes of files <= 16 KB.
                let hex: String = p_hash.iter().map(|b| format!("{b:02x}")).collect();
                full_buckets.insert((sz, hex), v);
            } else {
                large_groups.push((sz, v));
            }
        }
    }

    for (sz, grp) in large_groups {
        if cancel.load(Ordering::Relaxed) {
            return Vec::new();
        }
        let hashed: Vec<Option<(Arch, String)>> = if let Some(p) = &pool {
            p.install(|| {
                grp.into_par_iter()
                    .filter(|_| !cancel.load(Ordering::Relaxed))
                    .map(|f| full_sha256(&f.path, cancel).map(|h| (f, h)))
                    .collect()
            })
        } else {
            grp.into_iter()
                .filter(|_| !cancel.load(Ordering::Relaxed))
                .map(|f| full_sha256(&f.path, cancel).map(|h| (f, h)))
                .collect()
        };
        for item in hashed.into_iter().flatten() {
            full_buckets.entry((sz, item.1)).or_default().push(item.0);
        }
    }

    let mut out: Vec<DuplicateGroup> = full_buckets
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|((file_size, hash), mut files)| {
            files.sort_by(|a, b| a.modified_ms.cmp(&b.modified_ms).then(a.path.cmp(&b.path)));
            DuplicateGroup {
                hash,
                file_size,
                files,
            }
        })
        .collect();
    out.sort_by(|a, b| b.reclaimable_bytes().cmp(&a.reclaimable_bytes()));
    out
}

fn partial_hash(path: &Path, size: u64) -> Option<[u8; 32]> {
    let mut f = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    let n = f.read(&mut buf).ok()?;
    hasher.update(&buf[..n]);
    if size > 16_384 {
        f.seek(SeekFrom::Start(size - 8192)).ok()?;
        let n2 = f.read(&mut buf).ok()?;
        hasher.update(&buf[..n2]);
    }
    Some(hasher.finalize().into())
}

fn full_sha256(path: &Path, cancel: &AtomicBool) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 65_536];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Some(digest.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn scan_whatsapp(rutas: &Rutas) -> Vec<WaGroup> {
    let cancel = AtomicBool::new(false);
    scan_whatsapp_cancellable(rutas, &cancel)
}

pub fn scan_whatsapp_cancellable(rutas: &Rutas, cancel: &AtomicBool) -> Vec<WaGroup> {
    let bases = [
        "Android/media/com.whatsapp/WhatsApp/Media",
        "Android/media/com.whatsapp.w4b/WhatsApp Business/Media",
        "WhatsApp/Media",
        "WhatsApp Business/Media",
    ];
    let mut map: HashMap<WaType, Vec<Arch>> = HashMap::new();
    for root in &rutas.roots {
        for base in bases {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let dir = root.join(base);
            if !dir.is_dir() {
                continue;
            }
            walk_tree(
                &dir,
                cancel,
                |_, _| true,
                |p, name, meta| {
                    if name == ".nomedia" {
                        return;
                    }
                    let Ok(rel) = p.strip_prefix(&dir) else {
                        return;
                    };
                    let parts: Vec<String> = rel
                        .parent()
                        .map(|par| {
                            par.components()
                                .map(|c| c.as_os_str().to_string_lossy().to_string())
                                .collect()
                        })
                        .unwrap_or_default();
                    if let Some(wa_t) = classify_wa(&parts) {
                        map.entry(wa_t)
                            .or_default()
                            .push(Arch::new(p.to_path_buf(), name.to_string(), meta.len(), mtime_ms(meta), false));
                    }
                },
            );
        }
    }
    let mut groups: Vec<WaGroup> = map
        .into_iter()
        .map(|(kind, mut files)| {
            files.sort_by(|a, b| b.size.cmp(&a.size));
            WaGroup { kind, files }
        })
        .collect();
    groups.sort_by(|a, b| b.total_bytes().cmp(&a.total_bytes()));
    groups
}

pub fn classify_wa(dirs: &[String]) -> Option<WaType> {
    let first = dirs.first()?.as_str();
    if first == ".Statuses" {
        Some(WaType::Statuses)
    } else if dirs.iter().any(|d| d == "Sent") {
        Some(WaType::Sent)
    } else if first.ends_with("Animated Gifs") {
        Some(WaType::Gifs)
    } else if first.ends_with("Images") {
        Some(WaType::Photos)
    } else if first.ends_with("Video") || first.ends_with("Video Notes") {
        Some(WaType::Videos)
    } else if first.ends_with("Voice Notes") {
        Some(WaType::VoiceNotes)
    } else if first.ends_with("Audio") {
        Some(WaType::Audio)
    } else if first.ends_with("Documents") {
        Some(WaType::Documents)
    } else if first.contains("Sticker") {
        Some(WaType::Stickers)
    } else {
        None
    }
}

#[derive(Clone)]
struct PhotoFp {
    h: u64,
    v: u64,
    gray: [u8; 81],
}

pub fn scan_similar_photos(rutas: &Rutas, cancel: &AtomicBool) -> Vec<SimilarGroup> {
    let dummy_count = AtomicU64::new(0);
    let photos: Vec<Arch> = scan_large_files_with_progress(
        rutas,
        Some(FileKind::Image),
        20 * 1024,
        cancel,
        &dummy_count,
    )
    .into_iter()
    .filter(|a| {
        let low = a.name.to_ascii_lowercase();
        !low.ends_with(".svg")
            && !low.ends_with(".gif")
            && !a.path.to_string_lossy().contains("Sticker")
    })
    .collect();

    let pool = rayon::ThreadPoolBuilder::new().num_threads(3).build().ok();
    let fps: Vec<(Arch, PhotoFp)> = if let Some(p) = &pool {
        p.install(|| {
            photos
                .into_par_iter()
                .filter_map(|a| {
                    if cancel.load(Ordering::Relaxed) {
                        return None;
                    }
                    photo_fingerprint(&a.path).map(|fp| (a, fp))
                })
                .collect()
        })
    } else {
        photos
            .into_iter()
            .filter_map(|a| {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                photo_fingerprint(&a.path).map(|fp| (a, fp))
            })
            .collect()
    };

    if cancel.load(Ordering::Relaxed) {
        return Vec::new();
    }
    group_similar_fps(fps, 10)
}

fn photo_fingerprint(path: &Path) -> Option<PhotoFp> {
    let img = image::open(path).ok()?;
    let small = img.resize_exact(9, 9, image::imageops::FilterType::Triangle);
    let mut gray = [0u8; 81];
    let mut min_g = 255u8;
    let mut max_g = 0u8;
    for y in 0..9u32 {
        for x in 0..9u32 {
            let px = small.get_pixel(x, y);
            let lum = ((px[0] as u32 * 299 + px[1] as u32 * 587 + px[2] as u32 * 114) / 1000) as u8;
            gray[(y * 9 + x) as usize] = lum;
            min_g = min_g.min(lum);
            max_g = max_g.max(lum);
        }
    }
    if max_g.saturating_sub(min_g) < 16 {
        return None;
    }
    let mut h = 0u64;
    let mut v = 0u64;
    for y in 0..8usize {
        for x in 0..8usize {
            h <<= 1;
            v <<= 1;
            if gray[y * 9 + x] > gray[y * 9 + x + 1].saturating_add(2) {
                h |= 1;
            }
            if gray[y * 9 + x] > gray[(y + 1) * 9 + x].saturating_add(2) {
                v |= 1;
            }
        }
    }
    Some(PhotoFp { h, v, gray })
}

fn group_similar_fps(mut fps: Vec<(Arch, PhotoFp)>, threshold: u32) -> Vec<SimilarGroup> {
    fps.sort_by(|a, b| a.0.modified_ms.cmp(&b.0.modified_ms).then(a.0.path.cmp(&b.0.path)));
    let mut groups: Vec<(PhotoFp, Vec<Arch>)> = Vec::new();
    for (arch, fp) in fps {
        let mut best: Option<(usize, u32)> = None;
        for (idx, (rep, _)) in groups.iter().enumerate() {
            let dist = (rep.h ^ fp.h).count_ones() + (rep.v ^ fp.v).count_ones();
            if dist <= threshold && tone_diff(rep, &fp) <= 10
                && best.is_none_or(|(_, bd)| dist < bd)
            {
                best = Some((idx, dist));
            }
        }
        if let Some((idx, _)) = best {
            groups[idx].1.push(arch);
        } else {
            groups.push((fp, vec![arch]));
        }
    }

    let mut result: Vec<SimilarGroup> = groups
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(_, mut v)| {
            v.sort_by(|a, b| b.size.cmp(&a.size).then(a.modified_ms.cmp(&b.modified_ms)));
            SimilarGroup { photos: v }
        })
        .collect();

    result.sort_by(|a, b| {
        let sa: u64 = a.photos.iter().skip(1).map(|p| p.size).sum();
        let sb: u64 = b.photos.iter().skip(1).map(|p| p.size).sum();
        sb.cmp(&sa)
    });
    result
}

fn tone_diff(a: &PhotoFp, b: &PhotoFp) -> i32 {
    let avg_a: i32 = a.gray.iter().map(|&v| v as i32).sum::<i32>() / 81;
    let avg_b: i32 = b.gray.iter().map(|&v| v as i32).sum::<i32>() / 81;
    let shift = avg_a - avg_b;
    let sum: i32 = a
        .gray
        .iter()
        .zip(b.gray.iter())
        .map(|(&ga, &gb)| (ga as i32 - gb as i32 - shift).abs())
        .sum();
    sum / 81
}

/// Busca archivos recuperables en `.trash*`, `.trashed-*`, `.thumbnails` y fragmentos Huawei `.hndgp`.
pub fn scan_recoverable(rutas: &Rutas, kind_filter: Option<FileKind>) -> Vec<Arch> {
    let cancel = AtomicBool::new(false);
    scan_recoverable_cancellable(rutas, kind_filter, &cancel)
}

pub fn scan_recoverable_cancellable(
    rutas: &Rutas,
    kind_filter: Option<FileKind>,
    cancel: &AtomicBool,
) -> Vec<Arch> {
    let trash_names: HashSet<&str> = [
        ".trash",
        ".trashbin",
        ".trash_bin",
        ".trash-bin",
        ".trashes",
        ".trashed",
        ".trash_files",
        ".recycle",
        ".recycled",
        ".recyclebin",
        ".recycle_bin",
        ".recycler",
        ".recycle-bin",
        ".recently-deleted",
        ".recentlydeleted",
        ".deleted",
        ".deleted_files",
        ".del",
        "lost.dir",
        "found.000",
        "$recycle.bin",
        "trash",
        "recycle bin",
        "recycle",
        "recycled",
        "papelera",
    ]
    .into_iter()
    .collect();

    let mut out = Vec::new();
    for root in &rutas.roots {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        walk_tree(
            root,
            cancel,
            |d, _| !rutas.is_forbidden(d),
            |p, name, meta| {
                let rel = p.strip_prefix(root).unwrap_or(p);
                let dirs: Vec<String> = rel
                    .parent()
                    .map(|par| {
                        par.components()
                            .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
                            .collect()
                    })
                    .unwrap_or_default();

                let is_trashed_prefix = is_android_trashed_name(name).is_some();
                let in_trash_dir = dirs
                    .iter()
                    .any(|d| trash_names.contains(d.as_str()) || d.starts_with(".trash-"));
                let in_thumbs = meta.len() >= 1024 && dirs.iter().any(|d| d == ".thumbnails");

                if is_trashed_prefix || in_trash_dir || in_thumbs {
                    let rec_name = recover_display_name(p, name);
                    let arch = Arch::new(p.to_path_buf(), rec_name, meta.len(), mtime_ms(meta), false);
                    if in_thumbs && arch.kind != FileKind::Image {
                        return;
                    }
                    if kind_filter.is_none_or(|k| arch.kind == k) {
                        out.push(arch);
                    }
                }
            },
        );
    }
    out.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms));
    out
}

fn is_android_trashed_name(name: &str) -> Option<&str> {
    let rest = name.strip_prefix(".trashed-")?;
    let dash = rest.find('-')?;
    let digits = &rest[..dash];
    if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
        Some(&rest[dash + 1..])
    } else {
        None
    }
}

pub fn decode_hndgp_name(name: &str) -> Option<String> {
    let stem = name.strip_suffix(".hndgp").or_else(|| name.strip_suffix(".HNDGP"))?;
    let bytes = decode_base32(stem)?;
    let decoded = String::from_utf8(bytes).ok()?;
    let fields: Vec<&str> = decoded.split('|').collect();
    if fields.len() < 7 || fields[4].trim().is_empty() || !fields[5].starts_with('.') {
        return None;
    }
    let full = format!("{}{}", fields[4], fields[5]);
    if full.contains('/') || full.contains('\\') || full == "." || full == ".." {
        None
    } else {
        Some(full)
    }
}

fn decode_base32(s: &str) -> Option<Vec<u8>> {
    const ALPHA: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0u32;
    for b in s.to_ascii_uppercase().bytes() {
        let v = ALPHA.iter().position(|&c| c == b)? as u32;
        acc = ((acc << 5) | v) & 0xFFF;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

fn recover_display_name(path: &Path, raw: &str) -> String {
    let clean = is_android_trashed_name(raw).unwrap_or(raw);
    if let Some(hon) = decode_hndgp_name(clean) {
        return hon;
    }
    if FileKind::from_name(clean, false) != FileKind::Other {
        return clean.to_string();
    }
    if let Some(ext) = sniff_header_ext(path) {
        format!("{clean}.{ext}")
    } else {
        clean.to_string()
    }
}

fn sniff_header_ext(path: &Path) -> Option<&'static str> {
    let mut f = File::open(path).ok()?;
    let mut b = [0u8; 12];
    let n = f.read(&mut b).ok()?;
    if n < 4 {
        return None;
    }
    if b[..3] == [0xFF, 0xD8, 0xFF] {
        Some("jpg")
    } else if b[..4] == [0x89, 0x50, 0x4E, 0x47] {
        Some("png")
    } else if b[..4] == [0x47, 0x49, 0x46, 0x38] {
        Some("gif")
    } else if n >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("webp")
    } else if n >= 12 && &b[4..8] == b"ftyp" {
        Some("mp4")
    } else if b[..4] == [0x25, 0x50, 0x44, 0x46] {
        Some("pdf")
    } else {
        None
    }
}
