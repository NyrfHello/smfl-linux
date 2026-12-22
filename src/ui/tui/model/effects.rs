use std::path::PathBuf;

use crate::backup::BackupSummary;
use crate::config::ThemeName;
use crate::process::RunningProcess;
use crate::scanner::references::ConfigReference;
use crate::trash::TrashItem;
use crate::ui::tui::scanner_bg::AppFootprint;
use crate::update::UpdateInfo;

use super::types::{HealthEntry, ItemInfo, UpdateChoice};

#[derive(Debug, Clone)]
pub enum Popup {
    None,
    Help,
    Info(ItemInfo),
    ConfirmDelete {
        title: String,
        targets: Vec<PathBuf>,
        total_bytes: u64,
        confirm_yes: bool,
        scroll: usize,
    },
    ConfirmTrash {
        title: String,
        targets: Vec<PathBuf>,
        total_bytes: u64,
        confirm_yes: bool,
        scroll: usize,
    },
    ConfirmRestoreTrash {
        items: Vec<TrashItem>,
        confirm_yes: bool,
        scroll: usize,
    },
    ConfirmDeleteTrash {
        items: Vec<TrashItem>,
        total_bytes: u64,
        confirm_yes: bool,
        scroll: usize,
    },
    ConfirmEmptyTrash {
        count: usize,
        total_bytes: u64,
        confirm_yes: bool,
    },
    ConfirmRestore {
        summary: BackupSummary,
        collisions: Vec<PathBuf>,
        remove_after_restore: bool,
        confirm_yes: bool,
    },
    ConfirmDeleteBackups {
        targets: Vec<BackupSummary>,
        total_bytes: u64,
        confirm_yes: bool,
        scroll: usize,
    },
    ConfirmPruneBackups {
        doomed: Vec<BackupSummary>,
        keep_count: usize,
        confirm_yes: bool,
        scroll: usize,
    },
    BackupManifest {
        summary: BackupSummary,
        entries: Vec<PathBuf>,
        scroll: usize,
    },
    ConfirmHealthClean {
        entries: Vec<HealthEntry>,
        total_bytes: u64,
        confirm_yes: bool,
        scroll: usize,
    },
    ConfirmPurgeApp {
        app: AppFootprint,
        confirm_yes: bool,
        purge_native: bool,
        running_procs: Vec<RunningProcess>,
        stop_running: bool,
        references: Vec<ConfigReference>,
        required_by: Vec<String>,
        removal_preview: Vec<String>,
        clean_mimeapps: bool,
        scroll: usize,
    },
    ConfirmPurgeBatch {
        apps: Vec<AppFootprint>,
        confirm_yes: bool,
        purge_native: bool,
        running_procs: Vec<RunningProcess>,
        stop_running: bool,
        references: Vec<ConfigReference>,
        required_by: Vec<String>,
        removal_preview: Vec<String>,
        clean_mimeapps: bool,
        scroll: usize,
    },
    ConfirmSudoRemove {
        targets: Vec<PathBuf>,
        confirm_yes: bool,
        scroll: usize,
    },
    Notice {
        title: String,
        message: String,
        is_error: bool,
    },
    Settings {
        cursor: usize,
    },
    UpdateAvailable {
        info: UpdateInfo,
        choice: UpdateChoice,
        note: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub enum TuiEffect {
    None,
    Quit,
    CancelScan,
    CancelFsScan,
    CancelAppsScan,
    StartFsScan(PathBuf),
    StartAppsScan,
    StartHealthScan,
    ExecuteHealthClean {
        entries: Vec<HealthEntry>,
        backup: bool,
    },
    LoadBackups,
    InspectBackupArchive(BackupSummary),
    PrepareRestoreBackup(BackupSummary),
    ExecuteRestoreBackup {
        summary: BackupSummary,
        remove_after_restore: bool,
    },
    ExecuteDeleteBackups(Vec<PathBuf>),
    LoadTrash,
    InspectPathOwner(PathBuf),
    PreparePurgeApp {
        app_name: String,
    },
    PrepareBatchPurge {
        app_names: Vec<String>,
    },
    ExecuteDelete {
        targets: Vec<PathBuf>,
        label: String,
        backup: bool,
    },
    ExecuteTrash {
        targets: Vec<PathBuf>,
        label: String,
    },
    ExecuteTrashRestore {
        items: Vec<TrashItem>,
    },
    ExecuteTrashDelete {
        items: Vec<TrashItem>,
    },
    ExecuteEmptyTrash,
    ExecutePurgeApp {
        app: AppFootprint,
        backup: bool,
        purge_native: bool,
        stop_procs: Vec<RunningProcess>,
        references: Vec<ConfigReference>,
        clean_mimeapps: bool,
    },
    ExecutePurgeBatch {
        apps: Vec<AppFootprint>,
        backup: bool,
        purge_native: bool,
        stop_procs: Vec<RunningProcess>,
        references: Vec<ConfigReference>,
        clean_mimeapps: bool,
    },
    ExecuteSudoRemove {
        targets: Vec<PathBuf>,
    },
    SaveConfigSettings {
        auto_backup: bool,
        theme: ThemeName,
        confirm_prompt: bool,
        update_check: bool,
    },
    SpawnShell(PathBuf),
    CheckForUpdates,
    DismissUpdate,
    SkipUpdateVersion(String),
    OpenChangelog,
    ExecuteSelfUpdate(UpdateInfo),
}
