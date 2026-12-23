use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const BLOCK_SIZE: usize = 1 << 20;
const RESERVE_MIN: u64 = 1_000_000_000;

/// Sobrescribe un archivo en 2 pasadas (pseudoaleatoria + ceros), sincroniza, trunca a 0 y borra.
pub fn shred_file(
    path: &Path,
    cancel: &AtomicBool,
    written_counter: &AtomicU64,
) -> Result<(), String> {
    if !path.is_file() {
        return Err("No es un archivo válido".to_string());
    }
    let len = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    {
        let mut f = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; BLOCK_SIZE];
        let mut seed: u64 = crate::core::now_ms() ^ 0x9E37_79B9_7F4A_7C15;

        for pass in 0..2u8 {
            f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
            let mut remaining = len;
            if pass == 1 {
                buf.fill(0);
            }
            while remaining > 0 {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Cancelado".to_string());
                }
                let n = (remaining as usize).min(buf.len());
                if pass == 0 {
                    fill_prng(&mut buf[..n], &mut seed);
                }
                f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                remaining -= n as u64;
                written_counter.fetch_add(n as u64, Ordering::Relaxed);
            }
            f.sync_all().map_err(|e| e.to_string())?;
        }
        f.set_len(0).map_err(|e| e.to_string())?;
    }
    fs::remove_file(path).map_err(|e| e.to_string())
}

pub fn overwritable_free_bytes(free_bytes: u64, total_bytes: u64) -> u64 {
    let reserve = RESERVE_MIN.max(total_bytes / 20);
    free_bytes.saturating_sub(reserve)
}

pub fn overwrite_free_space(
    work_dir: &Path,
    target_bytes: u64,
    cancel: Arc<AtomicBool>,
    done_counter: Arc<AtomicU64>,
) -> u64 {
    let _ = fs::create_dir_all(work_dir);
    let tmp_file = work_dir.join(".borrado_libre.tmp");
    let mut written = 0u64;

    if target_bytes > 0
        && let Ok(mut out) = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp_file)
    {
        let mut buf = vec![0u8; BLOCK_SIZE];
        let mut seed = crate::core::now_ms() ^ 0xA076_1D64_78BD_642F;
        let mut since_sync = 0u64;
        while written < target_bytes {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let n = ((target_bytes - written) as usize).min(buf.len());
            fill_prng(&mut buf[..n], &mut seed);
            if out.write_all(&buf[..n]).is_err() {
                break;
            }
            written += n as u64;
            since_sync += n as u64;
            done_counter.store(written, Ordering::Relaxed);
            if since_sync >= 64 * 1024 * 1024 {
                let _ = out.sync_data();
                since_sync = 0;
            }
        }
        let _ = out.sync_all();
    }

    let _ = fs::remove_file(&tmp_file);
    written
}

fn fill_prng(buf: &mut [u8], state: &mut u64) {
    for chunk in buf.chunks_exact_mut(8) {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        chunk.copy_from_slice(&state.to_le_bytes());
    }
    let rem = buf.len() % 8;
    if rem > 0 {
        *state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let bytes = state.to_le_bytes();
        let start = buf.len() - rem;
        buf[start..].copy_from_slice(&bytes[..rem]);
    }
}
