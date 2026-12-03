use std::path::Path;

/// Moves a file or directory to the system Trash (desktop only).
pub fn move_to_trash(path: &Path) -> Result<(), String> {
    #[cfg(not(target_os = "android"))]
    {
        trash::delete(path).map_err(|e| format!("Trash error: {e}"))
    }
    #[cfg(target_os = "android")]
    {
        let _ = path;
        Err("Trash is unavailable on Android; use permanent delete.".to_string())
    }
}

/// Permanently deletes a file or directory tree.
pub fn delete_permanently(path: &Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| format!("{e}"))?;
    if meta.is_dir() {
        std::fs::remove_dir_all(path).map_err(|e| format!("{e}"))
    } else {
        std::fs::remove_file(path).map_err(|e| format!("{e}"))
    }
}

/// Opens the containing folder (or the folder itself) in the OS file explorer.
pub fn open_location(path: &Path) -> Result<(), String> {
    #[cfg(not(target_os = "android"))]
    {
        let target = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        opener::open(target).map_err(|e| format!("{e}"))
    }
    #[cfg(target_os = "android")]
    {
        let _ = path;
        Err("Opening external file manager is not supported here.".to_string())
    }
}

/// Opens a file with the system's default application.
pub fn open_item(path: &Path) -> Result<(), String> {
    #[cfg(not(target_os = "android"))]
    {
        opener::open(path).map_err(|e| format!("{e}"))
    }
    #[cfg(target_os = "android")]
    {
        let _ = path;
        Err("Opening files externally is not supported here.".to_string())
    }
}

/// Picks a directory using the native OS dialog (desktop).
pub fn pick_folder() -> Option<std::path::PathBuf> {
    #[cfg(not(target_os = "android"))]
    {
        rfd::FileDialog::new().pick_folder()
    }
    #[cfg(target_os = "android")]
    {
        None
    }
}
