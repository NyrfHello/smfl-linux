use crate::pkgmanager::{PathOwner, should_query_system_owner};
use crate::safety::SafetyGuard;
use crate::scanner::ScanQuery;
use crate::scanner::references::{ConfigRefKind, scan_config_references};
use crate::scanner::reverse::{
    PathReference, PathRelations, ReferenceSource, scan_path_references,
};

use super::super::{DisplayRow, HealthEntry, HealthKind, ItemInfo, Popup, TuiEffect, TuiState};

impl TuiState {
    pub(in crate::ui::tui::model) fn open_path_info(
        &mut self,
        mut info: ItemInfo,
        target_path: &std::path::Path,
        guard: &SafetyGuard,
    ) -> TuiEffect {
        info.path = self.paths.display_path(target_path);
        info.safelist_status = match guard.check_deletable(target_path) {
            Ok(()) => "Deletable (with confirmation)".into(),
            Err(err) => format!("Protected: {err}"),
        };
        info.relations = Some(PathRelations {
            owners: Vec::new(),
            references: scan_path_references(target_path, &self.paths),
        });
        let query_owner = should_query_system_owner(target_path, &self.paths);
        self.popup = Popup::Info(info);
        if query_owner {
            TuiEffect::InspectPathOwner(target_path.to_path_buf())
        } else {
            TuiEffect::None
        }
    }

    pub(in crate::ui::tui::model) fn open_info(
        &mut self,
        rows: &[DisplayRow],
        guard: &SafetyGuard,
    ) -> TuiEffect {
        let Some(row) = rows.get(self.cursor) else {
            return TuiEffect::None;
        };
        match row {
            DisplayRow::FsChild { path, .. } => {
                if let Some(node) = self
                    .current_fs_node()
                    .and_then(|cur| Self::lookup_fs_node(cur, path))
                {
                    let target_path = node.path.clone();
                    let info = ItemInfo {
                        title: node.name.clone(),
                        path: String::new(),
                        apparent_size: node.apparent_size,
                        disk_usage: node.disk_usage,
                        item_count: node.item_count,
                        mtime_secs: node.mtime_secs,
                        kind: if node.is_symlink {
                            "Symbolic Link"
                        } else if node.is_dir {
                            "Directory"
                        } else {
                            "Regular File"
                        }
                        .into(),
                        safelist_status: String::new(),
                        relations: None,
                    };
                    return self.open_path_info(info, &target_path, guard);
                }
            }
            DisplayRow::App {
                name,
                manager,
                is_orphan,
                total_bytes,
                artifact_count,
                ..
            } => {
                let app_opt = self.apps.iter().find(|a| &a.name == name);
                let mtime_secs = app_opt.map(|a| self.app_mtime_secs(a)).unwrap_or(0);
                let (owners, references) = if let Some(app) = app_opt {
                    let owners = app
                        .packages
                        .iter()
                        .map(|p| PathOwner {
                            manager: p.manager,
                            package: p.canonical_id.clone(),
                            via_path: p.standalone_paths.first().cloned(),
                        })
                        .collect();
                    let q = ScanQuery::from_packages(&app.name, &app.packages);
                    let references = scan_config_references(&q, &self.paths)
                        .into_iter()
                        .map(|r| PathReference {
                            source: match r.kind {
                                ConfigRefKind::MimeApps => ReferenceSource::MimeApps,
                                ConfigRefKind::ShellOrWm => ReferenceSource::Dotfile,
                                ConfigRefKind::Generator => ReferenceSource::Generator,
                                ConfigRefKind::HostExtension => ReferenceSource::HostExtension,
                            },
                            origin: r.path,
                            detail: format!("line {}: {}", r.line_number, r.line_preview),
                        })
                        .collect();
                    (owners, references)
                } else {
                    (Vec::new(), Vec::new())
                };
                self.popup = Popup::Info(ItemInfo {
                    title: name.clone(),
                    path: format!("Manager: {manager}"),
                    apparent_size: *total_bytes,
                    disk_usage: *total_bytes,
                    item_count: *artifact_count as u64,
                    mtime_secs,
                    kind: if *is_orphan {
                        "Orphaned Residual".into()
                    } else {
                        "Installed Application".into()
                    },
                    safelist_status: "Press Enter to inspect paths, or 'p' to purge".into(),
                    relations: Some(PathRelations { owners, references }),
                });
            }
            DisplayRow::AppArtifact {
                category,
                path,
                size_bytes,
                ..
            } => {
                let target_path = path.clone();
                let mtime_secs = self.mtime_for_path(&target_path);
                let info = ItemInfo {
                    title: target_path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    path: String::new(),
                    apparent_size: *size_bytes,
                    disk_usage: *size_bytes,
                    item_count: 1,
                    mtime_secs,
                    kind: category.label().to_string(),
                    safelist_status: String::new(),
                    relations: None,
                };
                return self.open_path_info(info, &target_path, guard);
            }
            DisplayRow::TrashEntry {
                id,
                original_path,
                deletion_date,
                size_bytes,
                is_dir,
                is_symlink,
                ..
            } => {
                let kind = if *is_symlink {
                    "Symlink (in Trash)"
                } else if *is_dir {
                    "Directory (in Trash)"
                } else {
                    "File (in Trash)"
                };
                let restorable = match guard.check_restorable(original_path) {
                    Ok(()) => "Restorable to original path",
                    Err(_) => "Original path now blocked by SafetyGuard",
                };
                let mtime_secs = self
                    .trash_items
                    .iter()
                    .find(|i| &i.id == id)
                    .map(|i| i.deleted_unix_secs)
                    .unwrap_or(0);
                self.popup = Popup::Info(ItemInfo {
                    title: id.clone(),
                    path: format!(
                        "{} (deleted {})",
                        self.paths.display_path(original_path),
                        deletion_date
                    ),
                    apparent_size: *size_bytes,
                    disk_usage: *size_bytes,
                    item_count: 1,
                    mtime_secs,
                    kind: kind.into(),
                    safelist_status: restorable.into(),
                    relations: None,
                });
            }
            DisplayRow::BackupEntry { summary, .. } => {
                return TuiEffect::InspectBackupArchive(summary.clone());
            }
            DisplayRow::HealthItem { entry, .. } => {
                self.open_health_entry_info(entry);
            }
            DisplayRow::Parent => {}
        }
        TuiEffect::None
    }

    pub(in crate::ui::tui::model) fn open_health_entry_info(&mut self, entry: &HealthEntry) {
        let path_str = entry
            .path
            .as_ref()
            .map(|p| self.paths.display_path(p))
            .unwrap_or_else(|| entry.label.clone());
        let kind = match &entry.kind {
            HealthKind::ManagerOrphan { manager, .. } => {
                format!("Unused Package Dependency ({manager})")
            }
            _ => format!("System Health ({})", entry.kind.badge()),
        };
        self.popup = Popup::Info(ItemInfo {
            title: entry.label.clone(),
            path: path_str,
            apparent_size: entry.size_bytes,
            disk_usage: entry.size_bytes,
            item_count: 1,
            mtime_secs: entry
                .path
                .as_deref()
                .map(|p| self.mtime_for_path(p))
                .unwrap_or(0),
            kind,
            safelist_status: entry.reason.clone(),
            relations: None,
        });
    }
}
