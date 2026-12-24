pub mod cleaner;
pub mod duplicates;
pub mod empty_folders;
pub mod explorer;
pub mod preview;
pub mod software;
pub mod transfer;

use std::path::PathBuf;

/// Requests triggered by sub-views and handled cleanly by `DiskPulseApp`.
#[derive(Debug, Clone)]
pub enum AppCommand {
    OpenExplorerPath(PathBuf),
    OpenExplorerAndAnalyze(PathBuf),
    SwitchToCleanerAndScan,
    SwitchToDuplicatesAndScan(PathBuf),
    SwitchToEmptyAndScan(PathBuf),
    SwitchToSoftware,
    SwitchToTransferSend(Vec<PathBuf>),
    SwitchToTransferReceive,
    PromptDelete {
        paths: Vec<PathBuf>,
        total_bytes: u64,
        to_trash: bool,
        description: String,
    },
    SetStatus(String),
}
