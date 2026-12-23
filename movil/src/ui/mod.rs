pub mod cleaner;
pub mod files;
pub mod home;
pub mod settings;
pub mod splash;
pub mod tools;
pub mod transfer;

use std::path::PathBuf;

use crate::models::FileKind;
use crate::theme::CasillaIcon;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopTab {
    Home,
    Files,
    Clean,
    Transfer,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Top(TopTab),
    LargeFiles(Option<FileKind>),
    Duplicates,
    SimilarPhotos,
    Whatsapp,
    Apps,
    Trash,
    Recover,
    Shredder,
    Permissions,
    TransferSend,
    TransferReceive,
}

impl Route {
    pub fn top_tab(&self) -> Option<TopTab> {
        match self {
            Route::Top(t) => Some(*t),
            _ => None,
        }
    }
}

pub enum UiNav {
    Go(Route),
    Back,
    OpenFilesAt(PathBuf),
    Toast(String),
    RefreshStorage,
}

pub fn kind_casilla_icon(kind: FileKind) -> CasillaIcon {
    match kind {
        FileKind::Image => CasillaIcon::Image,
        FileKind::Video => CasillaIcon::Video,
        FileKind::Audio => CasillaIcon::Audio,
        FileKind::Doc => CasillaIcon::Doc,
        FileKind::Apk => CasillaIcon::Apps,
        FileKind::Zip => CasillaIcon::Archive,
        FileKind::Folder => CasillaIcon::Folder,
        FileKind::Other => CasillaIcon::Doc,
    }
}
