use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::utils::format_unix_date;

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

#[derive(Clone)]
struct DesktopEntry {
    name: String,
    exec_bin: String,
    icon_name: String,
    desktop_id: String,
    no_display: bool,
    comment: String,
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn parse_desktop_file(path: &Path) -> Option<DesktopEntry> {
    let raw = std::fs::read_to_string(path).ok()?;
    let mut in_entry = false;
    let mut name = String::new();
    let mut exec = String::new();
    let mut icon = String::new();
    let mut comment = String::new();
    let mut no_display = false;
    let mut typ = String::new();

    for line in raw.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_entry = t == "[Desktop Entry]";
            continue;
        }
        if !in_entry || t.starts_with('#') {
            continue;
        }
        let Some((k, v)) = t.split_once('=') else {
            continue;
        };
        match k.trim() {
            "Type" => typ = v.trim().to_string(),
            "Name" if name.is_empty() => name = v.trim().to_string(),
            "Exec" if exec.is_empty() => exec = v.trim().to_string(),
            "Icon" if icon.is_empty() => icon = v.trim().to_string(),
            "Comment" if comment.is_empty() => comment = v.trim().to_string(),
            "NoDisplay" | "Hidden" => {
                if v.trim().eq_ignore_ascii_case("true") {
                    no_display = true;
                }
            }
            _ => {}
        }
    }
    if typ != "Application" || name.is_empty() {
        return None;
    }
    let exec_token = exec
        .split_whitespace()
        .find(|tok| !tok.contains('=') && *tok != "env")
        .unwrap_or("")
        .trim_matches('"');
    let exec_bin = Path::new(exec_token)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let desktop_id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    Some(DesktopEntry {
        name,
        exec_bin,
        icon_name: icon,
        desktop_id,
        no_display,
        comment,
    })
}

fn collect_desktop_entries() -> Vec<DesktopEntry> {
    let home = home_dir();
    let dirs = [
        home.join(".local/share/applications"),
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        home.join(".local/share/flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/snapd/desktop/applications"),
    ];
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().and_then(|s| s.to_str()) != Some("desktop") {
                continue;
            }
            if let Some(d) = parse_desktop_file(&p)
                && seen.insert((d.desktop_id.clone(), d.name.to_ascii_lowercase()))
            {
                out.push(d);
            }
        }
    }
    out
}

pub fn resolve_linux_icon(icon_name: &str) -> Option<PathBuf> {
    if icon_name.is_empty() {
        return None;
    }
    let p = Path::new(icon_name);
    if p.is_absolute() && p.is_file() {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if matches!(ext.as_str(), "png" | "webp" | "ico" | "jpg" | "jpeg" | "bmp") {
            return Some(p.to_path_buf());
        }
    }
    let home = home_dir();
    let bases = [
        home.join(".local/share/icons/hicolor"),
        PathBuf::from("/usr/share/icons/hicolor"),
        PathBuf::from("/var/lib/flatpak/exports/share/icons/hicolor"),
        home.join(".local/share/flatpak/exports/share/icons/hicolor"),
    ];
    let sizes = ["128x128", "64x64", "256x256", "48x48", "96x96", "32x32"];
    for base in &bases {
        for sz in &sizes {
            for ext in ["png", "webp"] {
                let candidate = base.join(sz).join("apps").join(format!("{icon_name}.{ext}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    for flat_dir in [
        PathBuf::from("/usr/share/pixmaps"),
        home.join(".local/share/icons"),
    ] {
        for ext in ["png", "ico", "webp", "jpg"] {
            let c = flat_dir.join(format!("{icon_name}.{ext}"));
            if c.is_file() {
                return Some(c);
            }
        }
    }
    None
}

fn dir_size_fast(dir: &Path, cancel: &AtomicBool) -> u64 {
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

fn find_bin_in_path(bin: &str) -> Option<PathBuf> {
    if bin.is_empty() {
        return None;
    }
    for prefix in ["/usr/bin", "/usr/local/bin", "/opt"] {
        let cand = Path::new(prefix).join(bin);
        if cand.exists() {
            return Some(cand);
        }
    }
    let local_bin = home_dir().join(".local/bin").join(bin);
    if local_bin.exists() {
        return Some(local_bin);
    }
    None
}

fn parse_pacman_db(
    desktops: &[DesktopEntry],
    cancel: &AtomicBool,
) -> Vec<InstalledSoftware> {
    let db = Path::new("/var/lib/pacman/local");
    let Ok(rd) = std::fs::read_dir(db) else {
        return Vec::new();
    };

    let mut by_key: HashMap<String, &DesktopEntry> = HashMap::new();
    for d in desktops {
        if !d.exec_bin.is_empty() {
            by_key.insert(d.exec_bin.clone(), d);
        }
        if !d.desktop_id.is_empty() {
            by_key.insert(d.desktop_id.clone(), d);
        }
        by_key.insert(d.name.to_ascii_lowercase().replace(' ', "-"), d);
    }

    let mut out = Vec::new();
    for ent in rd.flatten() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let desc = ent.path().join("desc");
        let Ok(raw) = std::fs::read_to_string(desc) else { continue };
        let (mut name, mut version, mut desc_txt, mut packager) =
            (String::new(), String::new(), String::new(), String::new());
        let (mut size_bytes, mut install_ts) = (0u64, 0i64);
        let mut section = "";
        for line in raw.lines() {
            let t = line.trim();
            if t.starts_with('%') && t.ends_with('%') {
                section = t;
                continue;
            }
            if t.is_empty() {
                section = "";
                continue;
            }
            match section {
                "%NAME%" => name = t.to_string(),
                "%VERSION%" => version = t.to_string(),
                "%DESC%" => desc_txt = t.to_string(),
                "%PACKAGER%" => packager = t.split('<').next().unwrap_or(t).trim().to_string(),
                "%SIZE%" => size_bytes = t.parse::<u64>().unwrap_or(0),
                "%INSTALLDATE%" => install_ts = t.parse::<i64>().unwrap_or(0),
                _ => {}
            }
        }
        if name.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        let norm_bin = lower.strip_suffix("-bin").or_else(|| lower.strip_suffix("-git")).unwrap_or(&lower);
        let matched = by_key
            .get(&lower)
            .or_else(|| by_key.get(norm_bin))
            .copied();

        let (display_name, is_gui, icon_path, exec_hint) = if let Some(d) = matched {
            (
                d.name.clone(),
                !d.no_display,
                resolve_linux_icon(&d.icon_name),
                d.exec_bin.clone(),
            )
        } else {
            let _ = desc_txt;
            (name.clone(), false, None, norm_bin.to_string())
        };

        out.push(InstalledSoftware {
            id: name.clone(),
            name: display_name,
            publisher: if packager.is_empty() { "Arch / Pacman".into() } else { packager },
            version,
            size_bytes,
            source: "Pacman".to_string(),
            is_gui_app: is_gui,
            install_path: find_bin_in_path(&exec_hint).or_else(|| find_bin_in_path(norm_bin)),
            icon_path,
            uninstall_cmd: Some(format!("pacman -Rns {name}")),
            install_date: format_unix_date(install_ts),
        });
    }
    out
}

fn parse_dpkg_db(desktops: &[DesktopEntry], cancel: &AtomicBool) -> Vec<InstalledSoftware> {
    let Ok(raw) = std::fs::read_to_string("/var/lib/dpkg/status") else {
        return Vec::new();
    };
    let mut by_key: HashMap<String, &DesktopEntry> = HashMap::new();
    for d in desktops {
        if !d.exec_bin.is_empty() {
            by_key.insert(d.exec_bin.clone(), d);
        }
        if !d.desktop_id.is_empty() {
            by_key.insert(d.desktop_id.clone(), d);
        }
    }

    let mut out = Vec::new();
    for stanza in raw.split("\n\n") {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let (mut pkg, mut ver, mut maint, mut status) =
            (String::new(), String::new(), String::new(), String::new());
        let mut size_kib = 0u64;
        for line in stanza.lines() {
            if let Some((k, v)) = line.split_once(':') {
                match k {
                    "Package" => pkg = v.trim().to_string(),
                    "Version" => ver = v.trim().to_string(),
                    "Maintainer" => maint = v.split('<').next().unwrap_or(v).trim().to_string(),
                    "Status" => status = v.trim().to_string(),
                    "Installed-Size" => size_kib = v.trim().parse::<u64>().unwrap_or(0),
                    _ => {}
                }
            }
        }
        if pkg.is_empty() || !status.contains("installed") {
            continue;
        }
        let lower = pkg.to_ascii_lowercase();
        let matched = by_key.get(&lower).copied();
        let (display_name, is_gui, icon_path) = if let Some(d) = matched {
            (d.name.clone(), !d.no_display, resolve_linux_icon(&d.icon_name))
        } else {
            (pkg.clone(), false, None)
        };
        out.push(InstalledSoftware {
            id: pkg.clone(),
            name: display_name,
            publisher: if maint.is_empty() { "Debian / APT".into() } else { maint },
            version: ver,
            size_bytes: size_kib.saturating_mul(1024),
            source: "APT / DPKG".to_string(),
            is_gui_app: is_gui,
            install_path: find_bin_in_path(&lower),
            icon_path,
            uninstall_cmd: Some(format!("apt-get remove -y {pkg}")),
            install_date: "-".to_string(),
        });
    }
    out
}

fn scan_flatpak_apps(desktops: &[DesktopEntry], cancel: &AtomicBool) -> Vec<InstalledSoftware> {
    let mut by_id: HashMap<String, &DesktopEntry> = HashMap::new();
    for d in desktops {
        if !d.desktop_id.is_empty() {
            by_id.insert(d.desktop_id.clone(), d);
        }
    }
    let home = home_dir();
    let bases = [
        (PathBuf::from("/var/lib/flatpak/app"), "Flatpak"),
        (home.join(".local/share/flatpak/app"), "Flatpak (User)"),
    ];
    let mut out = Vec::new();
    for (base, src) in bases {
        let Ok(rd) = std::fs::read_dir(&base) else { continue };
        for ent in rd.flatten() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let app_dir = ent.path();
            if !app_dir.is_dir() {
                continue;
            }
            let id = ent.file_name().to_string_lossy().to_string();
            let sz = dir_size_fast(&app_dir, cancel);
            let lower = id.to_ascii_lowercase();
            let d = by_id.get(&lower).copied();
            let name = d
                .map(|x| x.name.clone())
                .unwrap_or_else(|| id.rsplit('.').next().unwrap_or(&id).to_string());
            let icon_path = d
                .and_then(|x| resolve_linux_icon(&x.icon_name))
                .or_else(|| resolve_linux_icon(&id));
            out.push(InstalledSoftware {
                id: id.clone(),
                name,
                publisher: d.map(|x| x.comment.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Flatpak".into()),
                version: "current".to_string(),
                size_bytes: sz,
                source: src.to_string(),
                is_gui_app: true,
                install_path: Some(app_dir),
                icon_path,
                uninstall_cmd: Some(format!("flatpak uninstall -y {id}")),
                install_date: "-".to_string(),
            });
        }
    }
    out
}

fn scan_appimages(cancel: &AtomicBool) -> Vec<InstalledSoftware> {
    let home = home_dir();
    let mut out = Vec::new();
    for dir in [home.join("Applications"), home.join(".local/bin"), home.join("Downloads")] {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for ent in rd.flatten() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let p = ent.path();
            let name = ent.file_name().to_string_lossy().to_string();
            if p.is_file() && name.to_ascii_lowercase().ends_with(".appimage") {
                let sz = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                let title = name.trim_end_matches(".AppImage").trim_end_matches(".appimage").to_string();
                out.push(InstalledSoftware {
                    id: p.display().to_string(),
                    name: title,
                    publisher: "AppImage".into(),
                    version: "Portable".into(),
                    size_bytes: sz,
                    source: "AppImage".into(),
                    is_gui_app: true,
                    install_path: Some(p),
                    icon_path: None,
                    uninstall_cmd: Some("appimage-trash".into()),
                    install_date: "-".to_string(),
                });
            }
        }
    }
    out
}

/// Discovers installed Linux applications, packages, Flatpaks and AppImages cleanly without heavy IPC.
pub fn scan_installed_software(cancel: &AtomicBool) -> Vec<InstalledSoftware> {
    let desktops = collect_desktop_entries();
    let mut items = parse_pacman_db(&desktops, cancel);
    if items.is_empty() {
        items = parse_dpkg_db(&desktops, cancel);
    }
    items.extend(scan_flatpak_apps(&desktops, cancel));
    items.extend(scan_appimages(cancel));

    // Also include unmatched .desktop apps (e.g., Snap, custom .local installs like DiskPulse!)
    let existing_names: HashSet<String> = items.iter().map(|i| i.name.to_ascii_lowercase()).collect();
    for d in &desktops {
        if d.no_display || existing_names.contains(&d.name.to_ascii_lowercase()) {
            continue;
        }
        let bin = find_bin_in_path(&d.exec_bin);
        let sz = bin.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len()).unwrap_or(0);
        items.push(InstalledSoftware {
            id: d.desktop_id.clone(),
            name: d.name.clone(),
            publisher: if d.comment.is_empty() { "Desktop".into() } else { d.comment.clone() },
            version: "-".into(),
            size_bytes: sz,
            source: "Desktop".into(),
            is_gui_app: true,
            install_path: bin,
            icon_path: resolve_linux_icon(&d.icon_name),
            uninstall_cmd: None,
            install_date: "-".into(),
        });
    }

    items.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    items
}

pub fn load_software_icon_rgba(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let img = image::open(path).ok()?;
    let thumb = img.thumbnail(72, 72).to_rgba8();
    Some((thumb.width(), thumb.height(), thumb.into_raw()))
}

pub fn open_install_location(app: &InstalledSoftware) -> Result<(), String> {
    if let Some(p) = &app.install_path {
        crate::platform::actions::open_location(p)
    } else {
        Err("Ruta de instalación no disponible para este paquete.".to_string())
    }
}

pub fn launch_uninstall(app: &InstalledSoftware) -> Result<String, String> {
    if app.source == "AppImage"
        && let Some(p) = &app.install_path
    {
        crate::platform::actions::move_to_trash(p)?;
        return Ok(format!("Movido a la papelera: {}", p.display()));
    }
    let Some(cmd) = &app.uninstall_cmd else {
        return Err("Esta entrada no define un comando de desinstalación automático.".to_string());
    };
    if app.source == "Flatpak (User)" {
        let out = std::process::Command::new("flatpak")
            .args(["uninstall", "-y", &app.id])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            return Ok(format!("Desinstalado: {}", app.name));
        }
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    if app.source == "Flatpak" {
        let st = std::process::Command::new("pkexec")
            .args(["flatpak", "uninstall", "-y", &app.id])
            .spawn()
            .map_err(|e| e.to_string())?;
        let _ = st;
        return Ok(format!("Solicitada desinstalación Flatpak para {}", app.name));
    }
    if let Some(rest) = cmd.strip_prefix("pacman -Rns ") {
        std::process::Command::new("pkexec")
            .args(["pacman", "-Rns", "--noconfirm", rest])
            .spawn()
            .map_err(|e| format!("Se requiere pkexec (o ejecuta: sudo {cmd}): {e}"))?;
        return Ok(format!("Se abrió la autorización del sistema para desinstalar {}", app.name));
    }
    if let Some(rest) = cmd.strip_prefix("apt-get remove -y ") {
        std::process::Command::new("pkexec")
            .args(["apt-get", "remove", "-y", rest])
            .spawn()
            .map_err(|e| format!("Se requiere pkexec (o ejecuta: sudo {cmd}): {e}"))?;
        return Ok(format!("Se abrió la autorización del sistema para desinstalar {}", app.name));
    }
    Err(format!("Ejecuta en terminal: sudo {cmd}"))
}
