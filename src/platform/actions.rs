use std::path::{Path, PathBuf};

/// Moves a file or directory to the system Trash (desktop only).
pub fn move_to_trash(path: &Path) -> Result<(), String> {
    #[cfg(not(target_os = "android"))]
    {
        trash::delete(path).map_err(|e| format!("No se pudo mover a papelera: {e}"))
    }
    #[cfg(target_os = "android")]
    {
        let _ = path;
        Err("La papelera del sistema no está disponible en Android; usa Eliminar.".to_string())
    }
}

/// Permanently deletes a file or directory tree.
pub fn delete_permanently(path: &Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| format!("{e}"))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        std::fs::remove_file(path).map_err(|e| format!("{e}"))
    } else {
        std::fs::remove_dir_all(path).map_err(|e| format!("{e}"))
    }
}

/// Computes total size of a file or directory (used for Properties and delete feedback).
pub fn compute_entry_size(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    let mut total = 0u64;
    for entry in jwalk::WalkDir::new(path).skip_hidden(false).follow_links(false) {
        if let Ok(e) = entry
            && e.file_type().is_file()
            && let Ok(m) = e.metadata()
        {
            total = total.saturating_add(m.len());
        }
    }
    total
}

/// Creates a new folder inside `parent`.
pub fn create_folder(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') {
        return Err("Nombre de carpeta inválido.".to_string());
    }
    let target = parent.join(trimmed);
    if target.exists() {
        return Err("Ya existe un elemento con ese nombre.".to_string());
    }
    std::fs::create_dir(&target).map_err(|e| format!("{e}"))?;
    Ok(target)
}

/// Renames a file or folder within the same parent directory.
pub fn rename_item(old_path: &Path, new_name: &str) -> Result<PathBuf, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') {
        return Err("Nombre inválido.".to_string());
    }
    let parent = old_path
        .parent()
        .ok_or_else(|| "No se pudo determinar la carpeta contenedora.".to_string())?;
    let target = parent.join(trimmed);
    if target == old_path {
        return Ok(target);
    }
    if target.exists() {
        return Err("Ya existe un archivo o carpeta con ese nombre.".to_string());
    }
    std::fs::rename(old_path, &target).map_err(|e| format!("{e}"))?;
    Ok(target)
}

fn unique_dest_path(dest_dir: &Path, file_name: &std::ffi::OsStr) -> PathBuf {
    let candidate = dest_dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(file_name);
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("copia");
    let ext = p.extension().and_then(|s| s.to_str());
    for i in 1..1000 {
        let next_name = match ext {
            Some(e) => format!("{stem} ({i}).{e}"),
            None => format!("{stem} ({i})"),
        };
        let next = dest_dir.join(next_name);
        if !next.exists() {
            return next;
        }
    }
    dest_dir.join(format!("{stem}_copy"))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("{e}"))?;
    let entries = std::fs::read_dir(src).map_err(|e| format!("{e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{e}"))?;
        let sp = entry.path();
        let dp = dst.join(entry.file_name());
        let meta = std::fs::symlink_metadata(&sp).map_err(|e| format!("{e}"))?;
        if meta.is_dir() {
            copy_dir_recursive(&sp, &dp)?;
        } else if meta.is_file() {
            std::fs::copy(&sp, &dp).map_err(|e| format!("{e}"))?;
        }
    }
    Ok(())
}

/// Copies a file or folder into `dest_dir`, generating a non-conflicting name if needed.
pub fn copy_item(src: &Path, dest_dir: &Path) -> Result<PathBuf, String> {
    let fname = src
        .file_name()
        .ok_or_else(|| "Ruta de origen inválida.".to_string())?;
    let dst = unique_dest_path(dest_dir, fname);
    if dst.starts_with(src) && src.is_dir() {
        return Err("No se puede copiar una carpeta dentro de sí misma.".to_string());
    }
    let meta = std::fs::symlink_metadata(src).map_err(|e| format!("{e}"))?;
    if meta.is_dir() {
        copy_dir_recursive(src, &dst)?;
    } else {
        std::fs::copy(src, &dst).map_err(|e| format!("{e}"))?;
    }
    Ok(dst)
}

/// Moves a file or folder into `dest_dir`, supporting cross-filesystem moves.
pub fn move_item(src: &Path, dest_dir: &Path) -> Result<PathBuf, String> {
    let fname = src
        .file_name()
        .ok_or_else(|| "Ruta de origen inválida.".to_string())?;
    if src.parent() == Some(dest_dir) {
        return Ok(src.to_path_buf());
    }
    if dest_dir.starts_with(src) && src.is_dir() {
        return Err("No se puede mover una carpeta dentro de sí misma.".to_string());
    }
    let dst = unique_dest_path(dest_dir, fname);
    match std::fs::rename(src, &dst) {
        Ok(()) => Ok(dst),
        Err(_) => {
            // Cross-device move: copy then remove original
            let copied = copy_item(src, dest_dir)?;
            delete_permanently(src)?;
            Ok(copied)
        }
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
        Err("Abrir en gestor externo no está soportado en Android.".to_string())
    }
}

/// Opens a file or folder with the system's default application.
pub fn open_item(path: &Path) -> Result<(), String> {
    #[cfg(not(target_os = "android"))]
    {
        opener::open(path).map_err(|e| format!("{e}"))
    }
    #[cfg(target_os = "android")]
    {
        let _ = path;
        Err("Abrir archivos externos no está soportado en Android.".to_string())
    }
}

/// Picks a directory using the native OS dialog (desktop).
pub fn pick_folder() -> Option<PathBuf> {
    #[cfg(not(target_os = "android"))]
    {
        rfd::FileDialog::new().pick_folder()
    }
    #[cfg(target_os = "android")]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_renames_copies_moves_and_deletes_items() {
        let base = std::env::temp_dir().join(format!("diskpulse_act_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let dir_a = create_folder(&base, "CarpetaA").unwrap();
        let file_1 = dir_a.join("hola.txt");
        std::fs::write(&file_1, b"contenido").unwrap();
        assert_eq!(compute_entry_size(&dir_a), 9);

        let renamed = rename_item(&file_1, "saludo.txt").unwrap();
        assert!(renamed.exists());

        let dir_b = create_folder(&base, "CarpetaB").unwrap();
        let copied = copy_item(&renamed, &dir_b).unwrap();
        assert!(copied.exists());
        assert!(renamed.exists());

        let moved = move_item(&renamed, &base).unwrap();
        assert!(moved.exists());
        assert!(!dir_a.join("saludo.txt").exists());

        delete_permanently(&dir_b).unwrap();
        assert!(!dir_b.exists());

        let _ = std::fs::remove_dir_all(&base);
    }
}
