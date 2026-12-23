use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct DriveInfo {
    pub name: String,
    pub mount_point: PathBuf,
    pub fs_type: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub is_removable: bool,
    pub is_cloud_or_virtual: bool,
}

impl DriveInfo {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }

    pub fn used_fraction(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            self.used_bytes() as f32 / self.total_bytes as f32
        }
    }
}

#[derive(Debug, Clone)]
pub struct QuickPlace {
    pub label_es: &'static str,
    pub label_en: &'static str,
    pub path: PathBuf,
}

#[cfg(target_os = "android")]
fn android_statvfs(path: &std::path::Path) -> (u64, u64) {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let Ok(cpath) = CString::new(path.as_os_str().as_bytes()) else {
        return (0, 0);
    };
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(cpath.as_ptr(), &mut stat) };
    if rc == 0 {
        let frsize = if stat.f_frsize > 0 {
            stat.f_frsize as u64
        } else {
            stat.f_bsize as u64
        };
        let total = (stat.f_blocks as u64).saturating_mul(frsize);
        let avail = (stat.f_bavail as u64).saturating_mul(frsize);
        (total, avail)
    } else {
        (0, 0)
    }
}

/// Discovers local drives and primary user directories across Windows, Linux, macOS, and Android.
pub fn list_drives() -> Vec<DriveInfo> {
    let mut result = Vec::new();

    #[cfg(target_os = "android")]
    {
        let primary = PathBuf::from("/storage/emulated/0");
        if primary.exists() {
            let (total_bytes, available_bytes) = android_statvfs(&primary);
            result.push(DriveInfo {
                name: "Almacenamiento interno".to_string(),
                mount_point: primary,
                fs_type: "Internal".to_string(),
                total_bytes,
                available_bytes,
                is_removable: false,
                is_cloud_or_virtual: false,
            });
        }
        if let Ok(entries) = std::fs::read_dir("/storage") {
            for entry in entries.flatten() {
                let p = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name != "emulated" && name != "self" && p.is_dir() {
                    let (total_bytes, available_bytes) = android_statvfs(&p);
                    result.push(DriveInfo {
                        name: format!("SD / USB ({name})"),
                        mount_point: p,
                        fs_type: "External".to_string(),
                        total_bytes,
                        available_bytes,
                        is_removable: true,
                        is_cloud_or_virtual: false,
                    });
                }
            }
        }
        return result;
    }

    #[cfg(not(target_os = "android"))]
    {
        use sysinfo::Disks;

        if let Ok(disks) = Disks::new_with_refreshed_list() {
            let mut seen_mounts = std::collections::HashSet::new();
            for disk in &disks {
                let mount = disk.mount_point().to_path_buf();
                let fs = disk.file_system().to_string_lossy().to_string();
                let mount_str = mount.to_string_lossy();

                #[cfg(target_os = "linux")]
                if mount_str.starts_with("/run/")
                    || mount_str.starts_with("/sys/")
                    || mount_str == "/boot/efi"
                    || fs == "efivarfs"
                    || fs == "fuse.fuse-overlayfs"
                    || fs == "squashfs"
                {
                    continue;
                }

                #[cfg(target_os = "linux")]
                if matches!(
                    mount_str.as_ref(),
                    "/srv" | "/root" | "/var/cache" | "/var/log" | "/var/tmp"
                ) {
                    continue;
                }

                if !seen_mounts.insert(mount.clone()) {
                    continue;
                }

                let is_cloud_or_virtual = fs.contains("rclone")
                    || fs.contains("fuse.")
                    || fs.contains("nfs")
                    || fs.contains("cifs");

                let raw_name = disk.name().to_string_lossy().to_string();
                let display_name = if raw_name.trim().is_empty() {
                    mount_str.to_string()
                } else if mount_str == "/" {
                    format!("Disco Principal ({mount_str})")
                } else {
                    mount
                        .file_name()
                        .map(|n| format!("{} ({mount_str})", n.to_string_lossy()))
                        .unwrap_or_else(|| format!("{raw_name} ({mount_str})"))
                };

                result.push(DriveInfo {
                    name: display_name,
                    mount_point: mount,
                    fs_type: fs,
                    total_bytes: disk.total_space(),
                    available_bytes: disk.available_space(),
                    is_removable: disk.is_removable(),
                    is_cloud_or_virtual,
                });
            }
        }

        result.sort_by(|a, b| {
            a.is_cloud_or_virtual
                .cmp(&b.is_cloud_or_virtual)
                .then_with(|| b.total_bytes.cmp(&a.total_bytes))
        });

        result
    }
}

/// Returns standard Windows-style Quick Access user folders.
pub fn list_quick_places() -> Vec<QuickPlace> {
    let mut places = Vec::new();

    #[cfg(target_os = "android")]
    {
        let root = PathBuf::from("/storage/emulated/0");
        if root.exists() {
            places.push(QuickPlace {
                label_es: "Almacenamiento",
                label_en: "Storage",
                path: root.clone(),
            });
        }
        for (es, en, sub) in [
            ("Descargas", "Downloads", "Download"),
            ("Documentos", "Documents", "Documents"),
            ("Imágenes", "Pictures", "Pictures"),
            ("Música", "Music", "Music"),
            ("DCIM / Cámara", "DCIM / Camera", "DCIM"),
        ] {
            let p = root.join(sub);
            if p.exists() {
                places.push(QuickPlace {
                    label_es: es,
                    label_en: en,
                    path: p,
                });
            }
        }
        return places;
    }

    #[cfg(not(target_os = "android"))]
    {
        if let Some(u) = directories::UserDirs::new() {
            places.push(QuickPlace {
                label_es: "Inicio",
                label_en: "Home",
                path: u.home_dir().to_path_buf(),
            });
            if let Some(d) = u.desktop_dir()
                && d.exists()
            {
                places.push(QuickPlace {
                    label_es: "Escritorio",
                    label_en: "Desktop",
                    path: d.to_path_buf(),
                });
            }
            if let Some(d) = u.document_dir()
                && d.exists()
            {
                places.push(QuickPlace {
                    label_es: "Documentos",
                    label_en: "Documents",
                    path: d.to_path_buf(),
                });
            }
            if let Some(d) = u.download_dir()
                && d.exists()
            {
                places.push(QuickPlace {
                    label_es: "Descargas",
                    label_en: "Downloads",
                    path: d.to_path_buf(),
                });
            }
            if let Some(d) = u.picture_dir()
                && d.exists()
            {
                places.push(QuickPlace {
                    label_es: "Imágenes",
                    label_en: "Pictures",
                    path: d.to_path_buf(),
                });
            }
            if let Some(d) = u.audio_dir()
                && d.exists()
            {
                places.push(QuickPlace {
                    label_es: "Música",
                    label_en: "Music",
                    path: d.to_path_buf(),
                });
            }
            if let Some(d) = u.video_dir()
                && d.exists()
            {
                places.push(QuickPlace {
                    label_es: "Videos",
                    label_en: "Videos",
                    path: d.to_path_buf(),
                });
            }
        }
        places
    }
}

/// Returns the default home/user directory for quick access.
pub fn default_home_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        let p = PathBuf::from("/storage/emulated/0");
        if p.exists() {
            return p;
        }
    }
    directories::UserDirs::new()
        .map(|u| u.home_dir().to_path_buf())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("/"))
}
