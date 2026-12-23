use std::fs;
use std::path::PathBuf;

use crate::models::AppPrefs;

pub fn prefs_path() -> PathBuf {
    crate::platform::android_bridge::files_dir().join("ajustes.json")
}

pub fn load_prefs() -> AppPrefs {
    let path = prefs_path();
    if let Ok(raw) = fs::read_to_string(&path)
        && let Ok(p) = serde_json::from_str::<AppPrefs>(&raw)
    {
        return p;
    }
    AppPrefs::default()
}

pub fn save_prefs(prefs: &AppPrefs) {
    let path = prefs_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(prefs) {
        let _ = fs::write(path, json);
    }
}
