use std::path::PathBuf;

use crate::backup::BackupSummary;
use crate::scanner::ArtifactCategory;
use crate::scanner::reverse::PathRelations;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeepFindStatus {
    Threshold,
    Hits { shown: usize, total: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingItem {
    AutoBackup,
    Theme,
    ConfirmPrompt,
    SizeMode,
    ShowHidden,
    DirsFirst,
    ShowCounts,
    ShowMtime,
    GraphMode,
    DeepScan,
    UpdateCheck,
}

pub const SETTING_ITEMS: [SettingItem; 11] = [
    SettingItem::AutoBackup,
    SettingItem::Theme,
    SettingItem::ConfirmPrompt,
    SettingItem::SizeMode,
    SettingItem::ShowHidden,
    SettingItem::DirsFirst,
    SettingItem::ShowCounts,
    SettingItem::ShowMtime,
    SettingItem::GraphMode,
    SettingItem::DeepScan,
    SettingItem::UpdateCheck,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateChoice {
    Yes,
    Later,
    Skip,
}

impl UpdateChoice {
    pub fn next(self) -> Self {
        match self {
            Self::Yes => Self::Later,
            Self::Later => Self::Skip,
            Self::Skip => Self::Yes,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Yes => Self::Skip,
            Self::Later => Self::Yes,
            Self::Skip => Self::Later,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewTab {
    Files,
    Apps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolScreen {
    Health,
    Restore,
    Trash,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthKind {
    BrokenDesktop,
    BrokenSystemd,
    DeadSymlink,
    BrokenMimeapp { line_number: usize },
    ManagerOrphan { manager: String, package: String },
    OrphanResidual,
}

impl HealthKind {
    pub fn badge(&self) -> &'static str {
        match self {
            Self::BrokenDesktop => "DESKTOP",
            Self::BrokenSystemd => "SYSTEMD",
            Self::DeadSymlink => "SYMLINK",
            Self::BrokenMimeapp { .. } => "MIMEAPP",
            Self::ManagerOrphan { .. } => "PKG ORPH",
            Self::OrphanResidual => "ORPHAN",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthEntry {
    pub id: String,
    pub kind: HealthKind,
    pub label: String,
    pub path: Option<PathBuf>,
    pub size_bytes: u64,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortField {
    Size,
    Name,
    Items,
    Mtime,
}

impl SortField {
    pub fn label(self) -> &'static str {
        match self {
            Self::Size => "Size",
            Self::Name => "Name",
            Self::Items => "Items",
            Self::Mtime => "Mtime",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Desc,
    Asc,
}

impl SortOrder {
    pub fn arrow(self) -> &'static str {
        match self {
            Self::Desc => "↓",
            Self::Asc => "↑",
        }
    }

    pub fn flipped(self) -> Self {
        match self {
            Self::Desc => Self::Asc,
            Self::Asc => Self::Desc,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeMode {
    DiskUsage,
    Apparent,
}

impl SizeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::DiskUsage => "Disk",
            Self::Apparent => "Apparent",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphMode {
    Both,
    Bar,
    Percent,
    None,
}

#[derive(Debug, Clone)]
pub enum DisplayRow {
    Parent,
    FsChild {
        name: String,
        path: PathBuf,
        size_bytes: u64,
        item_count: u64,
        mtime_secs: u64,
        is_dir: bool,
        is_symlink: bool,
        is_hidden: bool,
        is_cache: bool,
        read_error: bool,
        marked: bool,
    },
    App {
        name: String,
        manager: String,
        is_orphan: bool,
        pkg_bytes: u64,
        total_bytes: u64,
        artifact_count: usize,
        marked: bool,
    },
    AppArtifact {
        category: ArtifactCategory,
        path: PathBuf,
        size_bytes: u64,
        marked: bool,
    },
    TrashEntry {
        id: String,
        original_path: PathBuf,
        deletion_date: String,
        size_bytes: u64,
        is_dir: bool,
        is_symlink: bool,
        marked: bool,
    },
    BackupEntry {
        summary: BackupSummary,
        marked: bool,
    },
    HealthItem {
        entry: HealthEntry,
        marked: bool,
    },
}

#[derive(Debug, Clone)]
pub struct ItemInfo {
    pub title: String,
    pub path: String,
    pub apparent_size: u64,
    pub disk_usage: u64,
    pub item_count: u64,
    pub mtime_secs: u64,
    pub kind: String,
    pub safelist_status: String,
    pub relations: Option<PathRelations>,
}
