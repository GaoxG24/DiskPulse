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

/// Discovers local drives and primary user directories across Windows, Linux, macOS, and Android.
pub fn list_drives() -> Vec<DriveInfo> {
    let mut result = Vec::new();

    #[cfg(target_os = "android")]
    {
        let primary = PathBuf::from("/storage/emulated/0");
        if primary.exists() {
            result.push(DriveInfo {
                name: "Internal Storage".to_string(),
                mount_point: primary,
                fs_type: "sdcardfs".to_string(),
                total_bytes: 0,
                available_bytes: 0,
                is_removable: false,
                is_cloud_or_virtual: false,
            });
        }
        if let Ok(entries) = std::fs::read_dir("/storage") {
            for entry in entries.flatten() {
                let p = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name != "emulated" && name != "self" && p.is_dir() {
                    result.push(DriveInfo {
                        name: format!("SD / USB ({name})"),
                        mount_point: p,
                        fs_type: "external".to_string(),
                        total_bytes: 0,
                        available_bytes: 0,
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

                // Skip noisy internal pseudo-mounts on Linux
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

                // Skip duplicate Btrfs subvolume mounts that report the same device & root space,
                // keeping `/` and `/home` if distinct or `/` primarily.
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
                } else {
                    format!("{raw_name} ({mount_str})")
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

        // Prioritize primary root / local fixed drives first
        result.sort_by(|a, b| {
            a.is_cloud_or_virtual
                .cmp(&b.is_cloud_or_virtual)
                .then_with(|| b.total_bytes.cmp(&a.total_bytes))
        });

        result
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
