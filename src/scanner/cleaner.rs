use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use crate::utils::{is_protected_dir, system_time_to_unix};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetyLevel {
    Safe,
    Recache,
    Review,
}

#[derive(Debug, Clone)]
pub struct JunkItem {
    pub path: PathBuf,
    pub size: u64,
    pub modified_unix: i64,
    pub selected: bool,
    pub is_dir: bool,
}

#[derive(Debug, Clone)]
pub struct JunkCategory {
    pub id: &'static str,
    pub title_es: &'static str,
    pub title_en: &'static str,
    pub desc_es: &'static str,
    pub desc_en: &'static str,
    pub safety: SafetyLevel,
    pub checked: bool,
    pub items: Vec<JunkItem>,
    pub total_size: u64,
}

#[derive(Debug, Clone)]
pub struct JunkScanResult {
    pub categories: Vec<JunkCategory>,
    pub total_bytes: u64,
    pub total_items: usize,
    pub elapsed: Duration,
}

#[derive(Default, Clone)]
pub struct JunkProgress {
    pub scanned_items: Arc<AtomicU64>,
    pub scanned_bytes: Arc<AtomicU64>,
}

struct CategoryRule {
    id: &'static str,
    title_es: &'static str,
    title_en: &'static str,
    desc_es: &'static str,
    desc_en: &'static str,
    safety: SafetyLevel,
    default_checked: bool,
    roots: Vec<PathBuf>,
    mode: RuleMode,
}

#[derive(Clone, Copy)]
enum RuleMode {
    /// Collect every file under roots (skipping lock/socket files).
    AllFiles { min_age_secs: u64 },
    /// Collect top-level entries or subdirectories inside roots.
    TopEntries,
    /// Collect only files matching junk extensions (`log`, `tmp`, `dmp`, `bak`, `old`).
    LogAndTempExtensions,
}

fn dir_size(path: &Path, cancel: &AtomicBool) -> (u64, i64) {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return (0, 0);
    };
    let mut latest = meta.modified().map(system_time_to_unix).unwrap_or(0);
    if meta.is_file() {
        return (meta.len(), latest);
    }
    if !meta.is_dir() {
        return (0, latest);
    }
    let mut total = 0u64;
    for entry in jwalk::WalkDir::new(path).skip_hidden(false) {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(e) = entry else { continue };
        if e.file_type().is_file()
            && let Ok(m) = e.metadata()
        {
            total = total.saturating_add(m.len());
            let mod_s = m.modified().map(system_time_to_unix).unwrap_or(0);
            if mod_s > latest {
                latest = mod_s;
            }
        }
    }
    (total, latest)
}

fn should_skip_temp_entry(name: &str) -> bool {
    name.starts_with(".X")
        || name.starts_with(".ICE")
        || name.starts_with("systemd-")
        || name.starts_with("dbus-")
        || name.starts_with("ssh-")
        || name.starts_with("pulse-")
        || name.starts_with("wayland-")
        || name == ".Test-unix"
        || name == ".XIM-unix"
        || name == ".font-unix"
}

fn build_rules() -> Vec<CategoryRule> {
    let home = directories::UserDirs::new()
        .map(|u| u.home_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("/"));

    let base = directories::BaseDirs::new();
    let cache_dir = base
        .as_ref()
        .map(|b| b.cache_dir().to_path_buf())
        .unwrap_or_else(|| home.join(".cache"));
    let data_dir = base
        .as_ref()
        .map(|b| b.data_local_dir().to_path_buf())
        .unwrap_or_else(|| home.join(".local/share"));
    let config_dir = base
        .as_ref()
        .map(|b| b.config_dir().to_path_buf())
        .unwrap_or_else(|| home.join(".config"));

    // 1. OS & User Temporary Files
    let mut temp_roots = Vec::new();
    #[cfg(target_os = "linux")]
    {
        temp_roots.push(std::env::temp_dir());
        temp_roots.push(cache_dir.join("thumbnails"));
    }
    #[cfg(target_os = "windows")]
    {
        temp_roots.push(std::env::temp_dir());
        temp_roots.push(data_dir.join("Temp"));
        temp_roots.push(PathBuf::from(r"C:\Windows\Temp"));
    }
    #[cfg(target_os = "macos")]
    {
        temp_roots.push(std::env::temp_dir());
        temp_roots.push(cache_dir.join("TemporaryItems"));
    }
    #[cfg(target_os = "android")]
    {
        temp_roots.push(PathBuf::from("/storage/emulated/0/DCIM/.thumbnails"));
        temp_roots.push(PathBuf::from("/storage/emulated/0/Pictures/.thumbnails"));
        temp_roots.push(PathBuf::from("/storage/emulated/0/Movies/.thumbnails"));
    }

    // 2. Browser Caches (Cache directories ONLY, never profiles/passwords/history)
    #[allow(unused_mut)]
    let mut browser_roots = Vec::new();
    #[cfg(target_os = "linux")]
    {
        for b in [
            "google-chrome",
            "chromium",
            "BraveSoftware",
            "mozilla",
            "microsoft-edge",
            "vivaldi",
            "opera",
        ] {
            browser_roots.push(cache_dir.join(b));
        }
    }
    #[cfg(target_os = "windows")]
    {
        for rel in [
            r"Google\Chrome\User Data\Default\Cache",
            r"Google\Chrome\User Data\Default\Code Cache",
            r"BraveSoftware\Brave-Browser\User Data\Default\Cache",
            r"BraveSoftware\Brave-Browser\User Data\Default\Code Cache",
            r"Microsoft\Edge\User Data\Default\Cache",
            r"Mozilla\Firefox\Profiles",
        ] {
            browser_roots.push(data_dir.join(rel));
        }
    }
    #[cfg(target_os = "macos")]
    {
        for b in [
            "Google/Chrome",
            "BraveSoftware/Brave-Browser",
            "Firefox/Profiles",
            "com.apple.Safari",
        ] {
            browser_roots.push(cache_dir.join(b));
        }
    }

    // 3. Package Managers, Build & Dev Caches (desktop only)
    #[allow(unused_mut)]
    let mut dev_roots = Vec::new();
    #[cfg(not(target_os = "android"))]
    for p in [
        cache_dir.join("yay"),
        cache_dir.join("paru"),
        cache_dir.join("pip"),
        cache_dir.join("pnpm"),
        cache_dir.join("go-build"),
        cache_dir.join("yarn"),
        cache_dir.join("uv"),
        home.join(".cargo/registry/cache"),
        home.join(".cargo/registry/src"),
        home.join(".cargo/git/db"),
        home.join(".npm/_cacache"),
        home.join(".gradle/caches"),
    ] {
        dev_roots.push(p);
    }

    // 4. GPU Shaders & App Caches
    #[allow(unused_mut)]
    let mut app_cache_roots = Vec::new();
    #[cfg(target_os = "linux")]
    {
        app_cache_roots.push(cache_dir.join("nvidia"));
        app_cache_roots.push(cache_dir.join("mesa_shader_cache"));
        app_cache_roots.push(cache_dir.join("mesa_shader_cache_db"));
        app_cache_roots.push(cache_dir.join("tracker3"));
    }
    #[cfg(target_os = "windows")]
    {
        app_cache_roots.push(data_dir.join(r"NVIDIA\DXCache"));
        app_cache_roots.push(data_dir.join(r"NVIDIA\GLCache"));
        app_cache_roots.push(data_dir.join(r"D3DSCache"));
        app_cache_roots.push(data_dir.join(r"AMD\DxCache"));
    }

    // 5. Logs & Crash Dumps
    #[allow(unused_mut)]
    let mut log_roots = Vec::new();
    #[cfg(target_os = "linux")]
    {
        log_roots.push(home.join(".local/state"));
        log_roots.push(config_dir.join("discord/Crashpad"));
        log_roots.push(config_dir.join("Code/logs"));
    }
    #[cfg(target_os = "windows")]
    {
        log_roots.push(data_dir.join("CrashDumps"));
        log_roots.push(PathBuf::from(r"C:\Windows\Logs"));
    }
    #[cfg(target_os = "macos")]
    {
        log_roots.push(home.join("Library/Logs"));
    }
    #[cfg(target_os = "android")]
    {
        log_roots.push(PathBuf::from("/storage/emulated/0/Download"));
        log_roots.push(PathBuf::from("/storage/emulated/0/Documents"));
    }
    let _ = (&config_dir, &data_dir);

    // 6. Trash / Recycle Bin
    #[allow(unused_mut)]
    let mut trash_roots = Vec::new();
    #[cfg(target_os = "linux")]
    {
        trash_roots.push(data_dir.join("Trash/files"));
    }
    #[cfg(target_os = "macos")]
    {
        trash_roots.push(home.join(".Trash"));
    }

    vec![
        CategoryRule {
            id: "temp_files",
            title_es: "Archivos Temporales y Miniaturas",
            title_en: "Temporary Files & Thumbnails",
            desc_es: "Temporales del sistema/usuario y caché de miniaturas",
            desc_en: "System/user temporary files and thumbnail caches",
            safety: SafetyLevel::Safe,
            default_checked: true,
            roots: temp_roots,
            mode: RuleMode::AllFiles { min_age_secs: 3600 },
        },
        CategoryRule {
            id: "browser_caches",
            title_es: "Caché de Navegadores",
            title_en: "Browser Caches",
            desc_es: "Solo caché web (no borra contraseñas, sesiones ni historial)",
            desc_en: "Web cache only (never touches passwords, sessions, or history)",
            safety: SafetyLevel::Recache,
            default_checked: true,
            roots: browser_roots,
            mode: RuleMode::TopEntries,
        },
        CategoryRule {
            id: "dev_caches",
            title_es: "Caché de Paquetes y Desarrollo",
            title_en: "Package & Developer Caches",
            desc_es: "yay, paru, pip, npm/pnpm, Cargo, Gradle, Go build",
            desc_en: "yay, paru, pip, npm/pnpm, Cargo, Gradle, Go build",
            safety: SafetyLevel::Recache,
            default_checked: false,
            roots: dev_roots,
            mode: RuleMode::TopEntries,
        },
        CategoryRule {
            id: "gpu_caches",
            title_es: "Caché de Shaders GPU y Apps",
            title_en: "GPU Shader & App Caches",
            desc_es: "Shaders Nvidia/Mesa/DirectX (se regeneran al abrir juegos)",
            desc_en: "Nvidia/Mesa/DirectX shaders (rebuilt automatically when needed)",
            safety: SafetyLevel::Recache,
            default_checked: false,
            roots: app_cache_roots,
            mode: RuleMode::TopEntries,
        },
        CategoryRule {
            id: "logs_dumps",
            title_es: "Registros (.log) y Volcados (.dmp)",
            title_en: "Log Files & Crash Dumps",
            desc_es: "Archivos de registro, .tmp, .bak y reportes de fallos",
            desc_en: "Application logs, .tmp, .bak, and crash dump files",
            safety: SafetyLevel::Safe,
            default_checked: true,
            roots: log_roots,
            mode: RuleMode::LogAndTempExtensions,
        },
        CategoryRule {
            id: "trash_bin",
            title_es: "Papelera de Reciclaje",
            title_en: "Trash / Recycle Bin",
            desc_es: "Archivos ya enviados a la papelera del sistema",
            desc_en: "Files currently sitting in the system Trash",
            safety: SafetyLevel::Review,
            default_checked: false,
            roots: trash_roots,
            mode: RuleMode::TopEntries,
        },
    ]
}

pub fn run_junk_scan(cancel: Arc<AtomicBool>, progress: JunkProgress) -> JunkScanResult {
    let start = std::time::Instant::now();
    let now_secs = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let rules = build_rules();
    let mut categories = Vec::with_capacity(rules.len());
    let mut total_bytes = 0u64;
    let mut total_items = 0usize;

    for rule in rules {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if rule.roots.is_empty() {
            continue;
        }
        let mut items = Vec::new();
        let mut cat_total = 0u64;

        for root in rule.roots {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            if !root.exists() {
                continue;
            }
            match rule.mode {
                RuleMode::AllFiles { min_age_secs } => {
                    let Ok(entries) = std::fs::read_dir(&root) else {
                        continue;
                    };
                    for entry in entries.flatten() {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        let name = entry.file_name().to_string_lossy().to_string();
                        if should_skip_temp_entry(&name) {
                            continue;
                        }
                        let path = entry.path();
                        if is_protected_dir(&path) {
                            continue;
                        }
                        let Ok(meta) = std::fs::symlink_metadata(&path) else {
                            continue;
                        };
                        if meta.file_type().is_symlink() {
                            continue;
                        }
                        // On Linux `/tmp`, only consider entries owned by current UID
                        #[cfg(unix)]
                        if root == std::env::temp_dir() {
                            use std::os::unix::fs::MetadataExt;
                            let my_uid = unsafe { libc_geteuid_fallback() };
                            if let Some(uid) = my_uid
                                && meta.uid() != uid
                            {
                                continue;
                            }
                        }
                        let (sz, mod_unix) = if meta.is_dir() {
                            dir_size(&path, &cancel)
                        } else if meta.is_file() {
                            (
                                meta.len(),
                                meta.modified().map(system_time_to_unix).unwrap_or(0),
                            )
                        } else {
                            continue;
                        };
                        if sz == 0 {
                            continue;
                        }
                        // Skip brand-new temp files created within min_age_secs in system /tmp
                        if root == std::env::temp_dir()
                            && now_secs.saturating_sub(mod_unix as u64) < min_age_secs
                        {
                            continue;
                        }
                        cat_total = cat_total.saturating_add(sz);
                        progress.scanned_items.fetch_add(1, Ordering::Relaxed);
                        progress.scanned_bytes.fetch_add(sz, Ordering::Relaxed);
                        items.push(JunkItem {
                            path,
                            size: sz,
                            modified_unix: mod_unix,
                            selected: rule.default_checked,
                            is_dir: meta.is_dir(),
                        });
                    }
                }
                RuleMode::TopEntries => {
                    let Ok(entries) = std::fs::read_dir(&root) else {
                        continue;
                    };
                    for entry in entries.flatten() {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        let path = entry.path();
                        if is_protected_dir(&path) {
                            continue;
                        }
                        let Ok(meta) = std::fs::symlink_metadata(&path) else {
                            continue;
                        };
                        if meta.file_type().is_symlink() {
                            continue;
                        }
                        let (sz, mod_unix) = if meta.is_dir() {
                            dir_size(&path, &cancel)
                        } else if meta.is_file() {
                            (
                                meta.len(),
                                meta.modified().map(system_time_to_unix).unwrap_or(0),
                            )
                        } else {
                            continue;
                        };
                        if sz == 0 {
                            continue;
                        }
                        cat_total = cat_total.saturating_add(sz);
                        progress.scanned_items.fetch_add(1, Ordering::Relaxed);
                        progress.scanned_bytes.fetch_add(sz, Ordering::Relaxed);
                        items.push(JunkItem {
                            path,
                            size: sz,
                            modified_unix: mod_unix,
                            selected: rule.default_checked,
                            is_dir: meta.is_dir(),
                        });
                    }
                }
                RuleMode::LogAndTempExtensions => {
                    let walker = jwalk::WalkDir::new(&root)
                        .max_depth(4)
                        .follow_links(false)
                        .process_read_dir(|_depth, _path, _state, children| {
                            children.retain(|res| {
                                res.as_ref()
                                    .map(|e| !is_protected_dir(&e.path()))
                                    .unwrap_or(false)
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
                        let p = e.path();
                        if is_protected_dir(&p) {
                            continue;
                        }
                        let ext = p
                            .extension()
                            .and_then(|s| s.to_str())
                            .map(|s| s.to_ascii_lowercase())
                            .unwrap_or_default();
                        if !matches!(
                            ext.as_str(),
                            "log" | "tmp" | "temp" | "dmp" | "bak" | "old" | "part" | "crdownload"
                        ) {
                            continue;
                        }
                        if let Ok(meta) = e.metadata() {
                            let sz = meta.len();
                            if sz == 0 {
                                continue;
                            }
                            let mod_unix = meta.modified().map(system_time_to_unix).unwrap_or(0);
                            cat_total = cat_total.saturating_add(sz);
                            progress.scanned_items.fetch_add(1, Ordering::Relaxed);
                            progress.scanned_bytes.fetch_add(sz, Ordering::Relaxed);
                            items.push(JunkItem {
                                path: p,
                                size: sz,
                                modified_unix: mod_unix,
                                selected: rule.default_checked,
                                is_dir: false,
                            });
                        }
                    }
                }
            }
        }

        items.sort_by(|a, b| b.size.cmp(&a.size));
        total_bytes = total_bytes.saturating_add(cat_total);
        total_items += items.len();

        categories.push(JunkCategory {
            id: rule.id,
            title_es: rule.title_es,
            title_en: rule.title_en,
            desc_es: rule.desc_es,
            desc_en: rule.desc_en,
            safety: rule.safety,
            checked: rule.default_checked,
            items,
            total_size: cat_total,
        });
    }

    JunkScanResult {
        categories,
        total_bytes,
        total_items,
        elapsed: start.elapsed(),
    }
}

#[cfg(unix)]
unsafe fn libc_geteuid_fallback() -> Option<u32> {
    // Read current user UID from `/proc/self/status` on Linux to avoid extra `libc` dependency.
    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                let mut cols = rest.split_whitespace();
                let _real = cols.next()?;
                let eff = cols.next()?.parse::<u32>().ok()?;
                return Some(eff);
            }
        }
        None
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}
