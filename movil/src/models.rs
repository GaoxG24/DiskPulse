use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemePref {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LangPref {
    System,
    Es,
    En,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPrefs {
    pub theme: ThemePref,
    pub lang: LangPref,
    pub intro_done: bool,
    pub low_space_alert: bool,
    pub low_space_threshold: u8,
    pub last_alert_ms: u64,
}

impl Default for AppPrefs {
    fn default() -> Self {
        Self {
            theme: ThemePref::System,
            lang: LangPref::System,
            intro_done: false,
            low_space_alert: false,
            low_space_threshold: 10,
            last_alert_ms: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Images,
    Videos,
    Audio,
    Docs,
    Apps,
    Downloads,
}

impl Category {
    pub const ALL: [Category; 6] = [
        Category::Images,
        Category::Videos,
        Category::Audio,
        Category::Docs,
        Category::Apps,
        Category::Downloads,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FileKind {
    Image,
    Video,
    Audio,
    Doc,
    Apk,
    Zip,
    Folder,
    Other,
}

impl FileKind {
    pub fn from_name(name: &str, is_dir: bool) -> Self {
        if is_dir {
            return Self::Folder;
        }
        let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        match ext.as_str() {
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "heif" | "svg" | "ico" => {
                Self::Image
            }
            "mp4" | "mkv" | "webm" | "avi" | "mov" | "m4v" | "3gp" => Self::Video,
            "mp3" | "wav" | "flac" | "ogg" | "opus" | "aac" | "m4a" | "wma" => Self::Audio,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "csv"
            | "rtf" | "epub" | "odt" | "ods" | "odp" => Self::Doc,
            "apk" | "apks" | "xapk" => Self::Apk,
            "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" => Self::Zip,
            _ => Self::Other,
        }
    }

    pub fn from_filter_name(s: &str) -> Option<Self> {
        match s {
            "Imagen" | "Image" => Some(Self::Image),
            "Video" => Some(Self::Video),
            "Audio" => Some(Self::Audio),
            "Doc" | "Docs" => Some(Self::Doc),
            "APK" | "Apk" => Some(Self::Apk),
            "Comprimido" | "Zip" => Some(Self::Zip),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Arch {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub modified_ms: u64,
    pub is_dir: bool,
    pub kind: FileKind,
}

impl Arch {
    pub fn new(path: PathBuf, name: String, size: u64, modified_ms: u64, is_dir: bool) -> Self {
        let kind = FileKind::from_name(&name, is_dir);
        Self {
            path,
            name,
            size,
            modified_ms,
            is_dir,
            kind,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PermissionsState {
    pub all_files: bool,
    pub media: bool,
    pub usage: bool,
    pub notifications: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct StorageStats {
    pub total: u64,
    pub free: u64,
}

impl StorageStats {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.free)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RamStats {
    pub total: u64,
    pub available: u64,
    pub app_rss: u64,
}

impl RamStats {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.available)
    }
}

#[derive(Debug, Clone)]
pub struct VolumeInfo {
    pub root: PathBuf,
    pub name: String,
    pub total: u64,
    pub free: u64,
}

#[derive(Debug, Clone)]
pub struct InstalledAppInfo {
    pub pkg: String,
    pub name: String,
    pub app_bytes: u64,
    pub data_bytes: u64,
    pub cache_bytes: u64,
    pub ext_cache_bytes: Option<u64>,
    pub last_used_ms: u64,
    pub first_install_ms: u64,
    pub is_system: bool,
    pub launchable: bool,
}

impl InstalledAppInfo {
    pub fn total_bytes(&self) -> u64 {
        self.app_bytes.saturating_add(self.data_bytes)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrashItem {
    pub id: String,
    pub original_path: String,
    pub name: String,
    pub size: u64,
    pub deleted_ms: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanCat {
    Temp,
    Empty,
    Apks,
    Downloads,
    Duplicates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanSafety {
    Safe,
    Review,
}

#[derive(Debug, Clone)]
pub struct CleanGroup {
    pub cat: CleanCat,
    pub safety: CleanSafety,
    pub items: Vec<Arch>,
}

impl CleanGroup {
    pub fn total_bytes(&self) -> u64 {
        self.items.iter().map(|i| i.size).sum()
    }
}

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub hash: String,
    pub file_size: u64,
    pub files: Vec<Arch>,
}

impl DuplicateGroup {
    pub fn reclaimable_bytes(&self) -> u64 {
        self.file_size.saturating_mul(self.files.len().saturating_sub(1) as u64)
    }
}

#[derive(Debug, Clone)]
pub struct SimilarGroup {
    pub photos: Vec<Arch>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaType {
    Photos,
    Videos,
    VoiceNotes,
    Audio,
    Documents,
    Gifs,
    Stickers,
    Statuses,
    Sent,
}

#[derive(Debug, Clone)]
pub struct WaGroup {
    pub kind: WaType,
    pub files: Vec<Arch>,
}

impl WaGroup {
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}
