use std::fs;
use std::path::{Component, Path, PathBuf};

pub const APP_TRASH_DIR: &str = ".DiskPulse";

/// Protege las rutas del usuario: impide tocar `Android/data`, `Android/obb`, `.DiskPulse` y escapes por symlink.
#[derive(Debug, Clone)]
pub struct Rutas {
    pub roots: Vec<PathBuf>,
}

impl Rutas {
    pub fn new(primary: PathBuf, extras: Vec<PathBuf>) -> Self {
        let primary_c = fs::canonicalize(&primary).unwrap_or(primary);
        let mut roots = vec![primary_c.clone()];
        for ex in extras {
            let ex_c = fs::canonicalize(&ex).unwrap_or(ex);
            if !roots.contains(&ex_c) {
                roots.push(ex_c);
            }
        }
        Self { roots }
    }

    pub fn primary(&self) -> &Path {
        &self.roots[0]
    }

    pub fn root_of(&self, p: &Path) -> Option<&PathBuf> {
        let norm = normalize_lexical(p);
        self.roots.iter().find(|r| norm.starts_with(r))
    }

    pub fn is_forbidden(&self, p: &Path) -> bool {
        let Some(root) = self.root_of(p) else {
            return true;
        };
        let norm = normalize_lexical(p);
        for sub in ["Android/data", "Android/obb", APP_TRASH_DIR] {
            if norm.starts_with(root.join(sub)) {
                return true;
            }
        }
        false
    }

    pub fn can_read(&self, p: &Path, allow_root: bool) -> Option<PathBuf> {
        let norm = normalize_lexical(p);
        let root = self.root_of(&norm)?;
        if self.is_forbidden(&norm) {
            return None;
        }
        if norm == *root {
            return if allow_root { Some(root.clone()) } else { None };
        }
        if let Ok(rel) = norm.strip_prefix(root) {
            let mut cur = root.clone();
            for comp in rel.components() {
                cur.push(comp);
                if let Ok(meta) = fs::symlink_metadata(&cur)
                    && meta.file_type().is_symlink()
                {
                    return None;
                }
            }
        }
        Some(norm)
    }

    pub fn can_edit(&self, p: &Path) -> Option<PathBuf> {
        self.can_read(p, false)
    }
}

pub fn valid_filename(name: &str) -> bool {
    !name.trim().is_empty()
        && name.len() <= 255
        && name != "."
        && name != ".."
        && !name.chars().any(|c| c == '/' || c == '\\' || c == '\0')
}

pub fn unique_dest(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(name)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| name.to_string());
    let ext = Path::new(name)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for i in 1..10_000 {
        let p = dir.join(format!("{stem} ({i}){ext}"));
        if !p.exists() {
            return p;
        }
    }
    dir.join(format!("{stem}_{}{ext}", crate::core::now_ms()))
}

pub fn copy_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(src).map_err(|e| e.to_string())?;
    if meta.is_dir() {
        fs::create_dir_all(dst).map_err(|e| e.to_string())?;
        for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let next_dst = dst.join(entry.file_name());
            copy_recursive(&entry.path(), &next_dst)?;
        }
        Ok(())
    } else {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(src, dst).map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub fn move_robust(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    copy_recursive(src, dst)?;
    delete_recursive(src)
}

pub fn delete_recursive(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if meta.is_dir() {
        fs::remove_dir_all(path).map_err(|e| e.to_string())
    } else {
        fs::remove_file(path).map_err(|e| e.to_string())
    }
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c.as_os_str()),
        }
    }
    out
}
