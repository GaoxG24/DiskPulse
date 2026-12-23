use std::fs;
use std::path::{Path, PathBuf};

use crate::core::rutas::{APP_TRASH_DIR, Rutas, delete_recursive, move_robust, unique_dest};
use crate::core::{dir_size, now_ms};
use crate::models::TrashItem;

const SIDE_EXT: &str = ".ficha.json";

#[derive(Debug, Clone)]
pub struct TrashStore {
    pub app_files_dir: PathBuf,
}

impl TrashStore {
    pub fn new(app_files_dir: PathBuf) -> Self {
        Self { app_files_dir }
    }

    fn private_dir(&self) -> PathBuf {
        self.app_files_dir.join("papelera")
    }

    fn shared_dirs(&self, rutas: &Rutas) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = rutas
            .roots
            .iter()
            .map(|r| r.join(APP_TRASH_DIR).join("papelera"))
            .collect();
        dirs.push(self.private_dir());
        dirs
    }

    pub fn list_items(&self, rutas: &Rutas) -> Vec<TrashItem> {
        let mut items = Vec::new();
        for dir in self.shared_dirs(rutas) {
            let Ok(rd) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in rd.flatten() {
                let p = entry.path();
                if let Some(name) = p.file_name().and_then(|n| n.to_str())
                    && name.ends_with(SIDE_EXT)
                    && let Ok(raw) = fs::read_to_string(&p)
                    && let Ok(item) = serde_json::from_str::<TrashItem>(&raw)
                    && dir.join(&item.id).exists()
                {
                    items.push(item);
                }
            }
        }
        items.sort_by(|a, b| b.deleted_ms.cmp(&a.deleted_ms));
        items
    }

    pub fn send_to_trash(&self, path: &Path, rutas: &Rutas) -> Result<TrashItem, String> {
        let clean = rutas
            .can_edit(path)
            .ok_or_else(|| "Ruta protegida o fuera de almacenamiento".to_string())?;
        if !clean.exists() {
            return Err("El archivo no existe".to_string());
        }
        let is_dir = clean.is_dir();
        let size = dir_size(&clean);
        let root = rutas
            .root_of(&clean)
            .ok_or_else(|| "Unidad desconocida".to_string())?;

        let shared = root.join(APP_TRASH_DIR).join("papelera");
        let target_dir = if fs::create_dir_all(&shared).is_ok() {
            shared
        } else if root == rutas.primary() {
            let priv_d = self.private_dir();
            fs::create_dir_all(&priv_d).map_err(|e| e.to_string())?;
            priv_d
        } else {
            return Err("No se pudo crear la papelera en la unidad".to_string());
        };

        let now = now_ms();
        let id = format!(
            "{:016x}-{:08x}",
            now,
            (clean.to_string_lossy().len() as u64).wrapping_mul(2654435761)
                ^ std::process::id() as u64
        );
        let unique_id = if target_dir.join(&id).exists() {
            format!("{id}-{:x}", now % 9973)
        } else {
            id
        };

        let item = TrashItem {
            id: unique_id.clone(),
            original_path: clean.to_string_lossy().to_string(),
            name: clean
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "archivo".to_string()),
            size,
            deleted_ms: now,
            is_dir,
        };

        let payload_dst = target_dir.join(&unique_id);
        move_robust(&clean, &payload_dst)?;
        let ficha_path = target_dir.join(format!("{unique_id}{SIDE_EXT}"));
        if let Ok(json) = serde_json::to_string(&item)
            && let Err(e) = fs::write(&ficha_path, json)
        {
            let _ = move_robust(&payload_dst, &clean);
            return Err(e.to_string());
        }
        Ok(item)
    }

    pub fn restore(&self, item: &TrashItem, rutas: &Rutas) -> Result<PathBuf, String> {
        let orig = PathBuf::from(&item.original_path);
        let parent = orig
            .parent()
            .ok_or_else(|| "Carpeta destino inválida".to_string())?;
        if rutas.root_of(parent).is_none() {
            return Err("La unidad de destino no está conectada".to_string());
        }
        let Some((dir, payload)) = self.find_payload(&item.id, rutas) else {
            return Err("Archivo no encontrado en la papelera".to_string());
        };
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let dest = unique_dest(parent, &item.name);
        move_robust(&payload, &dest)?;
        let _ = fs::remove_file(dir.join(format!("{}{SIDE_EXT}", item.id)));
        Ok(dest)
    }

    pub fn delete_forever(&self, item: &TrashItem, rutas: &Rutas) -> Result<(), String> {
        if let Some((dir, payload)) = self.find_payload(&item.id, rutas) {
            delete_recursive(&payload)?;
            let _ = fs::remove_file(dir.join(format!("{}{SIDE_EXT}", item.id)));
        }
        Ok(())
    }

    pub fn empty(&self, rutas: &Rutas) -> usize {
        let items = self.list_items(rutas);
        let mut ok = 0;
        for it in &items {
            if self.delete_forever(it, rutas).is_ok() {
                ok += 1;
            }
        }
        ok
    }

    fn find_payload(&self, id: &str, rutas: &Rutas) -> Option<(PathBuf, PathBuf)> {
        for dir in self.shared_dirs(rutas) {
            let payload = dir.join(id);
            if payload.exists() {
                return Some((dir, payload));
            }
        }
        None
    }
}
