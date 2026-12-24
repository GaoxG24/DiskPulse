use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone)]
pub struct InstalledSoftware {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub size_bytes: u64,
    pub source: String,
    pub is_gui_app: bool,
    pub install_path: Option<PathBuf>,
    pub icon_path: Option<PathBuf>,
    pub uninstall_cmd: Option<String>,
    pub install_date: String,
}

#[cfg(target_os = "windows")]
mod win_imp {
    use super::*;
    use std::collections::HashSet;
    use std::sync::atomic::Ordering;
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};

    fn format_install_date(raw: &str) -> String {
        let s = raw.trim();
        if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
            return format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8]);
        }
        if s.is_empty() { "-".into() } else { s.to_string() }
    }

    fn clean_icon_path(raw: &str) -> Option<PathBuf> {
        let s = raw.trim().trim_matches('"');
        if s.is_empty() {
            return None;
        }
        let no_idx = if let Some((left, right)) = s.rsplit_once(',') {
            if right.trim().trim_start_matches('-').bytes().all(|b| b.is_ascii_digit()) {
                left.trim().trim_matches('"')
            } else {
                s
            }
        } else {
            s
        };
        let p = PathBuf::from(no_idx);
        if p.is_file() { Some(p) } else { None }
    }

    fn dir_size_bounded(dir: &Path, cancel: &AtomicBool) -> u64 {
        let mut total = 0u64;
        crate::utils::walk_files(
            dir,
            Some(5),
            false,
            cancel,
            &|_, _| true,
            |_, m| total = total.saturating_add(m.len()),
        );
        total
    }

    pub fn scan_installed_software(cancel: &AtomicBool) -> Vec<InstalledSoftware> {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let roots: [(&RegKey, &str, &str); 3] = [
            (&hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", "HKLM"),
            (&hklm, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall", "WOW6432"),
            (&hkcu, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", "Usuario"),
        ];

        let mut out = Vec::new();
        let mut seen = HashSet::new();

        for (hive, subkey_path, source_label) in roots {
            let Ok(uninst_root) = hive.open_subkey_with_flags(subkey_path, KEY_READ) else {
                continue;
            };
            for sub_name in uninst_root.enum_keys().flatten() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(app_key) = uninst_root.open_subkey_with_flags(&sub_name, KEY_READ) else {
                    continue;
                };
                let sys_comp: u32 = app_key.get_value("SystemComponent").unwrap_or(0);
                let name: String = app_key.get_value("DisplayName").unwrap_or_default();
                let name = name.trim().to_string();
                if name.is_empty() {
                    continue;
                }
                let is_gui = sys_comp == 0;
                let publisher: String = app_key.get_value("Publisher").unwrap_or_else(|_| "-".into());
                let version: String = app_key.get_value("DisplayVersion").unwrap_or_else(|_| "-".into());
                let install_loc: String = app_key.get_value("InstallLocation").unwrap_or_default();
                let install_path = PathBuf::from(install_loc.trim().trim_matches('"'));
                let install_path_opt = if !install_loc.trim().is_empty() && install_path.exists() {
                    Some(install_path)
                } else {
                    None
                };

                let est_kib: u32 = app_key.get_value("EstimatedSize").unwrap_or(0);
                let mut size_bytes = (est_kib as u64).saturating_mul(1024);
                if size_bytes == 0
                    && let Some(dir) = &install_path_opt
                    && dir.is_dir()
                {
                    size_bytes = dir_size_bounded(dir, cancel);
                }

                let icon_raw: String = app_key.get_value("DisplayIcon").unwrap_or_default();
                let icon_path = clean_icon_path(&icon_raw);
                let uninstall_cmd: String = app_key
                    .get_value("UninstallString")
                    .or_else(|_| app_key.get_value("QuietUninstallString"))
                    .unwrap_or_default();
                let install_date: String = app_key.get_value("InstallDate").unwrap_or_default();

                let dedup = format!("{}|{}", name.to_ascii_lowercase(), version);
                if !seen.insert(dedup) {
                    continue;
                }

                out.push(InstalledSoftware {
                    id: sub_name,
                    name,
                    publisher: if publisher.trim().is_empty() { "-".into() } else { publisher },
                    version: if version.trim().is_empty() { "-".into() } else { version },
                    size_bytes,
                    source: source_label.to_string(),
                    is_gui_app: is_gui,
                    install_path: install_path_opt,
                    icon_path,
                    uninstall_cmd: (!uninstall_cmd.trim().is_empty()).then(|| uninstall_cmd.trim().to_string()),
                    install_date: format_install_date(&install_date),
                });
            }
        }

        out.sort_by(|a, b| {
            b.size_bytes
                .cmp(&a.size_bytes)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        out
    }

    pub fn launch_uninstall(app: &InstalledSoftware) -> Result<String, String> {
        let Some(cmd) = &app.uninstall_cmd else {
            return Err("No se encontró comando de desinstalación en el Registro.".to_string());
        };
        std::process::Command::new("cmd")
            .args(["/C", cmd])
            .spawn()
            .map_err(|e| format!("Error al lanzar desinstalador: {e}"))?;
        Ok(format!("Desinstalador iniciado para {}", app.name))
    }
}

#[cfg(not(target_os = "windows"))]
mod win_imp {
    use super::*;

    pub fn scan_installed_software(_cancel: &AtomicBool) -> Vec<InstalledSoftware> {
        Vec::new()
    }

    pub fn launch_uninstall(_app: &InstalledSoftware) -> Result<String, String> {
        Err("Solo disponible en Windows.".to_string())
    }
}

pub use win_imp::{launch_uninstall, scan_installed_software};

pub fn open_install_location(app: &InstalledSoftware) -> Result<(), String> {
    if let Some(p) = &app.install_path {
        crate::platform::actions::open_location(p)
    } else {
        Err("La entrada no especifica carpeta de instalación.".to_string())
    }
}

/// Loads standalone image/ico icon OR safely extracts largest `RT_ICON` from Windows `.exe`/`.dll` PE resources.
pub fn load_software_icon_rgba(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if matches!(ext.as_str(), "exe" | "dll") {
        if let Some(rgba) = extract_pe_icon_rgba(path) {
            return Some(rgba);
        }
        return None;
    }
    let img = image::open(path).ok()?;
    let thumb = img.thumbnail(72, 72).to_rgba8();
    Some((thumb.width(), thumb.height(), thumb.into_raw()))
}

fn rd_u16(b: &[u8], off: usize) -> Option<u16> {
    b.get(off..off + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
}

fn rd_u32(b: &[u8], off: usize) -> Option<u32> {
    b.get(off..off + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn extract_pe_icon_rgba(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let data = std::fs::read(path).ok()?;
    if data.get(0..2) != Some(b"MZ") || data.len() > 80 * 1024 * 1024 {
        return None;
    }
    let pe_off = rd_u32(&data, 0x3C)? as usize;
    if data.get(pe_off..pe_off + 4) != Some(b"PE\0\0") {
        return None;
    }
    let num_sec = rd_u16(&data, pe_off + 6)? as usize;
    let opt_sz = rd_u16(&data, pe_off + 20)? as usize;
    let opt_off = pe_off + 24;
    let magic = rd_u16(&data, opt_off)?;
    let dd_off = match magic {
        0x10b => opt_off + 96 + 16,  // PE32 DataDirectory[2]
        0x20b => opt_off + 112 + 16, // PE32+ DataDirectory[2]
        _ => return None,
    };
    let rsrc_rva = rd_u32(&data, dd_off)?;
    if rsrc_rva == 0 {
        return None;
    }
    let sec_off = opt_off + opt_sz;
    let mut sections = Vec::with_capacity(num_sec.min(64));
    for i in 0..num_sec.min(64) {
        let s = sec_off + i * 40;
        let va = rd_u32(&data, s + 12)?;
        let raw_sz = rd_u32(&data, s + 16)?;
        let raw_ptr = rd_u32(&data, s + 20)?;
        let virt_sz = rd_u32(&data, s + 8)?;
        sections.push((va, virt_sz.max(raw_sz), raw_ptr));
    }
    let rva_to_off = |rva: u32| -> Option<usize> {
        for &(va, span, raw) in &sections {
            if rva >= va && rva < va.saturating_add(span) {
                return Some((raw + (rva - va)) as usize);
            }
        }
        None
    };

    let rsrc_base = rva_to_off(rsrc_rva)?;
    let n_named = rd_u16(&data, rsrc_base + 12)? as usize;
    let n_id = rd_u16(&data, rsrc_base + 14)? as usize;
    let mut rt_icon_off = None;
    for i in 0..(n_named + n_id).min(128) {
        let ent = rsrc_base + 16 + i * 8;
        let name_or_id = rd_u32(&data, ent)?;
        let val = rd_u32(&data, ent + 4)?;
        if name_or_id == 3 && (val & 0x8000_0000) != 0 {
            rt_icon_off = Some(rsrc_base + (val & 0x7FFF_FFFF) as usize);
            break;
        }
    }
    let lvl2 = rt_icon_off?;
    let c2 = (rd_u16(&data, lvl2 + 12)? as usize + rd_u16(&data, lvl2 + 14)? as usize).min(64);
    let mut candidates: Vec<&[u8]> = Vec::new();
    for i in 0..c2 {
        let val2 = rd_u32(&data, lvl2 + 16 + i * 8 + 4)?;
        if (val2 & 0x8000_0000) == 0 {
            continue;
        }
        let lvl3 = rsrc_base + (val2 & 0x7FFF_FFFF) as usize;
        let c3 = (rd_u16(&data, lvl3 + 12)? as usize + rd_u16(&data, lvl3 + 14)? as usize).min(8);
        for j in 0..c3 {
            let val3 = rd_u32(&data, lvl3 + 16 + j * 8 + 4)?;
            if (val3 & 0x8000_0000) != 0 {
                continue;
            }
            let data_ent = rsrc_base + val3 as usize;
            let blob_rva = rd_u32(&data, data_ent)?;
            let blob_sz = rd_u32(&data, data_ent + 4)? as usize;
            if let Some(blob_off) = rva_to_off(blob_rva)
                && let Some(slice) = data.get(blob_off..blob_off.saturating_add(blob_sz))
            {
                candidates.push(slice);
            }
        }
    }

    // Prefer largest valid PNG/ICO/DIB resource
    candidates.sort_by(|a, b| b.len().cmp(&a.len()));
    for slice in candidates {
        if slice.starts_with(b"\x89PNG\r\n\x1a\n")
            && let Ok(img) = image::load_from_memory(slice)
        {
            let thumb = img.thumbnail(72, 72).to_rgba8();
            return Some((thumb.width(), thumb.height(), thumb.into_raw()));
        }
        if slice.len() > 40 && rd_u32(slice, 0) == Some(40) {
            let w = rd_u32(slice, 4)? as i32;
            let h2 = rd_u32(slice, 8)? as i32;
            let h = h2 / 2;
            if (16..=256).contains(&w) && (16..=256).contains(&h) {
                let mut ico = Vec::with_capacity(22 + slice.len());
                ico.extend_from_slice(&[0, 0, 1, 0, 1, 0]);
                ico.push(if w >= 256 { 0 } else { w as u8 });
                ico.push(if h >= 256 { 0 } else { h as u8 });
                ico.extend_from_slice(&[0, 0, 1, 0, 32, 0]);
                ico.extend_from_slice(&(slice.len() as u32).to_le_bytes());
                ico.extend_from_slice(&22u32.to_le_bytes());
                ico.extend_from_slice(slice);
                if let Ok(img) = image::load_from_memory(&ico) {
                    let thumb = img.thumbnail(72, 72).to_rgba8();
                    return Some((thumb.width(), thumb.height(), thumb.into_raw()));
                }
            }
        }
    }
    None
}
