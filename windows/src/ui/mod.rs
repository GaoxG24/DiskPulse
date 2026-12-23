pub mod cleaner;
pub mod duplicates;
pub mod empty_folders;
pub mod explorer;

use std::path::PathBuf;

/// Requests triggered by sub-views and handled cleanly by `DiskPulseApp`.
#[derive(Debug, Clone)]
pub enum AppCommand {
    OpenExplorerPath(PathBuf),
    OpenExplorerAndAnalyze(PathBuf),
    SwitchToCleanerAndScan,
    SwitchToDuplicatesAndScan(PathBuf),
    SwitchToEmptyAndScan(PathBuf),
    PromptDelete {
        paths: Vec<PathBuf>,
        total_bytes: u64,
        to_trash: bool,
        description: String,
    },
    RequestAndroidStoragePerm,
    SetStatus(String),
}
