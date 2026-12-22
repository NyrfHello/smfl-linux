use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use crate::backup::BackupSummary;
use crate::config::ThemeName;
use crate::paths::SystemPaths;
use crate::trash::TrashItem;
use crate::ui::tui::scanner_bg::{AppFootprint, AppsScanProgress, FsNode, ScanProgress};
use crate::update::UpdateInfo;

mod effects;
mod filter;
mod fs;
mod input;
mod prep;
mod rows;
mod settings;
#[cfg(test)]
mod tests;
mod types;

pub use effects::{Popup, TuiEffect};
use fs::{FsSearchSnapshot, prune_fs_node};
pub use types::{
    DeepFindStatus, DisplayRow, GraphMode, HealthEntry, HealthKind, ItemInfo, SETTING_ITEMS,
    SettingItem, SizeMode, SortField, SortOrder, ToolScreen, UpdateChoice, ViewTab,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui::tui::model) enum PathKind {
    Dir,
    File,
    Symlink,
    Other,
}

#[derive(Debug, Clone)]
pub struct SavedFsContext {
    pub scan_root: PathBuf,
    pub fs_tree: Option<FsNode>,
    pub fs_trail: Vec<PathBuf>,
    pub fs_cursor_history: Vec<usize>,
    pub files_cursor_saved: usize,
}

pub struct TuiState {
    pub active_tab: ViewTab,
    pub active_screen: Option<ToolScreen>,
    pub browser_cursor_saved: usize,
    pub scan_root: PathBuf,
    pub pending_fs_target: Option<PathBuf>,
    pub fs_tree: Option<FsNode>,
    pub fs_trail: Vec<PathBuf>,
    pub fs_cursor_history: Vec<usize>,
    pub fs_scanning: bool,
    pub fs_progress: ScanProgress,
    pub apps: Vec<AppFootprint>,
    pub selected_app_name: Option<String>,
    pub apps_cursor_saved: usize,
    pub apps_artifact_cursor_saved: usize,
    pub files_cursor_saved: usize,
    pub apps_return_root: Option<PathBuf>,
    pub saved_fs_context: Option<SavedFsContext>,
    pub apps_scanning: bool,
    pub apps_loaded: bool,
    pub apps_progress: AppsScanProgress,
    pub health_scanning: bool,
    pub health_loaded: bool,
    pub trash_items: Vec<TrashItem>,
    pub marked_trash: BTreeSet<String>,
    pub trash_loaded: bool,
    pub backups: Vec<BackupSummary>,
    pub marked_backups: BTreeSet<PathBuf>,
    pub backups_loaded: bool,
    pub health_items: Vec<HealthEntry>,
    pub marked_health: BTreeSet<String>,
    pub action_running: bool,
    pub action_quit_warned: bool,
    pub action_title: String,
    pub action_detail: String,
    pub action_progress: (usize, usize),
    pub cursor: usize,
    pub page_size: usize,
    pub sort_field: SortField,
    pub sort_order: SortOrder,
    pub size_mode: SizeMode,
    pub graph_mode: GraphMode,
    pub dirs_first: bool,
    pub show_counts: bool,
    pub show_mtime: bool,
    pub show_hidden: bool,
    pub deep_scan: bool,
    pub auto_backup: bool,
    pub theme: ThemeName,
    pub confirm_prompt: bool,
    pub update_check: bool,
    pub marked: BTreeSet<PathBuf>,
    pub marked_apps: BTreeSet<String>,
    pub path_mtimes: HashMap<PathBuf, u64>,
    pub filter_active: bool,
    pub filter_deep: bool,
    pub filter_query: String,
    pub search_cursor_on: bool,
    pub popup: Popup,
    pub pending_update: Option<UpdateInfo>,
    pub status_msg: String,
    pub paths: SystemPaths,
    pub spinner_tick: usize,
    fs_tree_rev: u64,
    fs_search_cache: RefCell<Option<FsSearchSnapshot>>,
    path_kind_cache: RefCell<HashMap<PathBuf, PathKind>>,
}

impl TuiState {
    pub fn new(
        scan_root: PathBuf,
        initial_tab: ViewTab,
        auto_backup: bool,
        paths: SystemPaths,
    ) -> Self {
        Self {
            active_tab: initial_tab,
            active_screen: None,
            browser_cursor_saved: 0,
            scan_root,
            pending_fs_target: None,
            fs_tree: None,
            fs_trail: Vec::new(),
            fs_cursor_history: Vec::new(),
            fs_scanning: initial_tab == ViewTab::Files,
            fs_progress: ScanProgress::default(),
            apps: Vec::new(),
            selected_app_name: None,
            apps_cursor_saved: 0,
            apps_artifact_cursor_saved: 0,
            files_cursor_saved: 0,
            apps_return_root: None,
            saved_fs_context: None,
            apps_scanning: initial_tab == ViewTab::Apps,
            apps_loaded: false,
            apps_progress: AppsScanProgress::default(),
            health_scanning: false,
            health_loaded: false,
            trash_items: Vec::new(),
            marked_trash: BTreeSet::new(),
            trash_loaded: false,
            backups: Vec::new(),
            marked_backups: BTreeSet::new(),
            backups_loaded: false,
            health_items: Vec::new(),
            marked_health: BTreeSet::new(),
            action_running: false,
            action_quit_warned: false,
            action_title: String::new(),
            action_detail: String::new(),
            action_progress: (0, 0),
            cursor: 0,
            page_size: 10,
            sort_field: SortField::Size,
            sort_order: SortOrder::Desc,
            size_mode: SizeMode::DiskUsage,
            graph_mode: GraphMode::Both,
            dirs_first: false,
            show_counts: true,
            show_mtime: false,
            show_hidden: true,
            deep_scan: true,
            auto_backup,
            theme: ThemeName::Plain,
            confirm_prompt: true,
            update_check: true,
            marked: BTreeSet::new(),
            marked_apps: BTreeSet::new(),
            path_mtimes: HashMap::new(),
            filter_active: false,
            filter_deep: false,
            filter_query: String::new(),
            search_cursor_on: true,
            popup: Popup::None,
            pending_update: None,
            status_msg: String::new(),
            paths,
            spinner_tick: 0,
            fs_tree_rev: 0,
            fs_search_cache: RefCell::new(None),
            path_kind_cache: RefCell::new(HashMap::new()),
        }
    }

    pub(in crate::ui::tui::model) fn cached_path_kind(&self, path: &Path) -> PathKind {
        if let Some(ref tree) = self.fs_tree
            && let Some(node) = Self::lookup_fs_node(tree, path)
        {
            return if node.is_symlink {
                PathKind::Symlink
            } else if node.is_dir {
                PathKind::Dir
            } else {
                PathKind::File
            };
        }
        if let Some(&cached) = self.path_kind_cache.borrow().get(path) {
            return cached;
        }
        let kind = match std::fs::symlink_metadata(path) {
            Ok(m) if m.file_type().is_symlink() => PathKind::Symlink,
            Ok(m) if m.is_dir() => PathKind::Dir,
            Ok(m) if m.is_file() => PathKind::File,
            _ => PathKind::Other,
        };
        self.path_kind_cache
            .borrow_mut()
            .insert(path.to_path_buf(), kind);
        kind
    }

    pub(in crate::ui::tui) fn clear_path_kind_cache(&self) {
        self.path_kind_cache.borrow_mut().clear();
    }

    pub(in crate::ui::tui::model) fn restore_saved_fs_context(&mut self) -> TuiEffect {
        let Some(saved) = self.saved_fs_context.take() else {
            return TuiEffect::None;
        };
        self.scan_root = saved.scan_root;
        self.fs_tree = saved.fs_tree;
        self.fs_trail = saved.fs_trail;
        self.fs_cursor_history = saved.fs_cursor_history;
        self.files_cursor_saved = saved.files_cursor_saved;
        self.pending_fs_target = None;
        self.clear_path_kind_cache();
        if self.fs_scanning {
            self.fs_scanning = false;
            return TuiEffect::CancelFsScan;
        }
        if self.fs_tree.is_none() && self.active_tab == ViewTab::Files {
            self.fs_scanning = true;
            return TuiEffect::StartFsScan(self.scan_root.clone());
        }
        TuiEffect::None
    }

    pub fn remove_deleted_paths(&mut self, deleted: &[PathBuf]) {
        self.fs_tree_rev = self.fs_tree_rev.wrapping_add(1);
        *self.fs_search_cache.borrow_mut() = None;
        self.path_kind_cache.borrow_mut().clear();
        self.marked
            .retain(|m| !deleted.iter().any(|d| m.starts_with(d)));
        if let Some(ref mut saved) = self.saved_fs_context {
            if saved
                .fs_tree
                .as_ref()
                .is_some_and(|t| deleted.iter().any(|d| t.path.starts_with(d)))
            {
                saved.fs_tree = None;
                saved.fs_trail.clear();
                saved.fs_cursor_history.clear();
            } else if let Some(ref mut t) = saved.fs_tree {
                prune_fs_node(t, deleted);
            }
        }
        if let Some(ref tree) = self.fs_tree
            && deleted.iter().any(|d| tree.path.starts_with(d))
        {
            self.fs_tree = None;
            self.fs_trail.clear();
            self.fs_cursor_history.clear();
            if self.apps_return_root.take().is_some() {
                self.active_tab = ViewTab::Apps;
                if let Some(saved) = self.saved_fs_context.take() {
                    self.scan_root = saved.scan_root;
                    self.fs_tree = saved.fs_tree;
                    self.fs_trail = saved.fs_trail;
                    self.fs_cursor_history = saved.fs_cursor_history;
                    self.files_cursor_saved = saved.files_cursor_saved;
                    if self.fs_tree.is_some() {
                        self.fs_scanning = false;
                    }
                }
            }
        } else if let Some(ref mut tree) = self.fs_tree {
            prune_fs_node(tree, deleted);
        }
        self.prune_missing_fs_trail();
        for app in &mut self.apps {
            app.artifacts
                .retain(|a| !deleted.iter().any(|d| a.path.starts_with(d)));
            app.residual_bytes = app
                .artifacts
                .iter()
                .fold(0u64, |acc, a| acc.saturating_add(a.size_bytes));
            app.total_bytes = app.pkg_bytes.saturating_add(app.residual_bytes);
        }
        self.apps
            .retain(|a| !a.artifacts.is_empty() || a.pkg_bytes > 0 || !a.packages.is_empty());
        let remaining_names: BTreeSet<&str> = self.apps.iter().map(|a| a.name.as_str()).collect();
        self.marked_apps
            .retain(|name| remaining_names.contains(name.as_str()));
        if let Some(ref sel) = self.selected_app_name
            && !self.apps.iter().any(|a| &a.name == sel)
        {
            self.selected_app_name = None;
        }
        self.clamp_cursor();
    }

    pub fn mark_app_packages_uninstalled(&mut self, app_name: &str) {
        if let Some(app) = self.apps.iter_mut().find(|a| a.name == app_name) {
            app.packages.clear();
            app.manager = "orphan".into();
            app.is_orphan = true;
            app.pkg_bytes = 0;
            app.total_bytes = app.residual_bytes;
        }
    }

    /// Removes one uninstalled package from an app entry, recalculating `manager`,
    /// `pkg_bytes`, `is_orphan`, and `total_bytes` so partial multi-manager failures stay accurate.
    pub fn mark_package_uninstalled(&mut self, app_name: &str, manager: &str, canonical_id: &str) {
        if let Some(app) = self.apps.iter_mut().find(|a| a.name == app_name) {
            let mut removed_bytes = 0u64;
            app.packages.retain(|p| {
                let matched = p.manager == manager && p.canonical_id == canonical_id;
                if matched {
                    removed_bytes = removed_bytes.saturating_add(p.installed_size_bytes);
                }
                !matched
            });
            if app.packages.is_empty() {
                app.manager = "orphan".into();
                app.is_orphan = true;
                app.pkg_bytes = 0;
            } else {
                let mut mgrs = Vec::new();
                for p in &app.packages {
                    if !mgrs.contains(&p.manager) {
                        mgrs.push(p.manager);
                    }
                }
                app.manager = mgrs.join(",");
                app.pkg_bytes = app.pkg_bytes.saturating_sub(removed_bytes);
            }
            app.total_bytes = app.pkg_bytes.saturating_add(app.residual_bytes);
        }
    }

    pub fn remove_purged_app(&mut self, app_name: &str, deleted_paths: &[PathBuf]) {
        self.remove_deleted_paths(deleted_paths);
        self.marked_apps.remove(app_name);
        self.apps.retain(|a| a.name != app_name);
        if self.selected_app_name.as_deref() == Some(app_name) {
            self.selected_app_name = None;
        }
        self.clamp_cursor();
    }
}
