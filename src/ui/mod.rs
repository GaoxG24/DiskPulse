pub mod cleaner;
pub mod disk_analyzer;
pub mod duplicates;
pub mod empty_folders;
pub mod overview;

use std::path::PathBuf;

/// Requests triggered by sub-views and handled cleanly by `DiskPulseApp`.
#[derive(Debug, Clone)]
pub enum AppCommand {
    SwitchToAnalyzerAndScan(PathBuf),
    SwitchToCleanerAndScan,
    SwitchToDuplicatesAndScan(PathBuf),
    SwitchToEmptyAndScan(PathBuf),
    PromptDelete {
        paths: Vec<PathBuf>,
        total_bytes: u64,
        to_trash: bool,
        description: String,
    },
    SetStatus(String),
}
