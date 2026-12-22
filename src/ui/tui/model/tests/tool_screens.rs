use super::super::*;
use super::helpers::*;
use crate::config::Config;
use crate::safety::SafetyGuard;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

#[test]
fn x_key_opens_confirm_trash_enforces_guard_and_trash_screen_supports_restore_delete_empty() {
    use crate::pkgmanager::InstalledPackage;
    use crate::scanner::{Artifact, ArtifactCategory};
    use crate::trash::TrashItem;
    use crate::ui::tui::scanner_bg::AppFootprint;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());
    let root = paths.home.join("work");
    let mut st = TuiState::new(root.clone(), ViewTab::Files, true, paths.clone());
    st.fs_scanning = false;
    st.fs_tree = Some(sample_tree(&root));

    // Pressing 'x' on small.txt opens ConfirmTrash without auto_backup prompt, 'y' -> ExecuteTrash
    st.handle_key(key(KeyCode::Char('j')), &guard); // move to small.txt or sub
    st.handle_key(key(KeyCode::Char('x')), &guard);
    match st.popup {
        Popup::ConfirmTrash { ref targets, .. } => assert_eq!(targets.len(), 1),
        ref other => panic!("expected ConfirmTrash, got {other:?}"),
    }
    let trash_eff = st.handle_key(key(KeyCode::Char('y')), &guard);
    assert!(matches!(trash_eff, TuiEffect::ExecuteTrash { .. }));

    // Pressing 'x' inside Trash dir itself is blocked by SafetyGuard/trash guardrail
    let trash_path = crate::trash::trash_dir(&paths);
    st.marked.clear();
    st.marked.insert(trash_path.clone());
    st.handle_key(key(KeyCode::Char('x')), &guard);
    assert!(matches!(st.popup, Popup::Notice { is_error: true, .. }));
    st.popup = Popup::None;
    st.marked.clear();

    // Switch to Apps via Tab: on top-level Apps with native package + no standalone/residuals -> Notice pointing to 'p' Purge
    st.handle_key(key(KeyCode::Tab), &guard);
    st.apps_scanning = false;
    st.apps_loaded = true;
    st.apps = vec![AppFootprint {
        name: "pure-pkg".into(),
        manager: "pacman".into(),
        is_orphan: false,
        packages: vec![InstalledPackage {
            manager: "pacman",
            canonical_id: "pure-pkg".into(),
            display_name: "PurePkg".into(),
            extra_identifiers: vec![],
            uninstall_cmd: vec![],
            standalone_paths: vec![],
            installed_size_bytes: 500,
        }],
        artifacts: vec![],
        pkg_bytes: 500,
        residual_bytes: 0,
        total_bytes: 500,
    }];
    st.handle_key(key(KeyCode::Char('x')), &guard);
    assert!(matches!(st.popup, Popup::Notice { .. }));
    st.popup = Popup::None;

    // Open Trash screen (^t): filter, mark, restore, permanently delete, empty
    st.trash_items = vec![
        TrashItem {
            id: "old.txt".into(),
            data_path: trash_path.join("files/old.txt"),
            info_path: trash_path.join("info/old.txt.trashinfo"),
            original_path: paths.home.join("old.txt"),
            deletion_date: "2026-12-08T01:00:00".into(),
            deleted_unix_secs: 100,
            size_bytes: 64,
            is_dir: false,
            is_symlink: false,
        },
        TrashItem {
            id: "keep.dir".into(),
            data_path: trash_path.join("files/keep.dir"),
            info_path: trash_path.join("info/keep.dir.trashinfo"),
            original_path: paths.home.join("keep.dir"),
            deletion_date: "2026-12-08T02:00:00".into(),
            deleted_unix_secs: 200,
            size_bytes: 256,
            is_dir: true,
            is_symlink: false,
        },
    ];
    st.handle_key(
        KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL),
        &guard,
    );
    assert_eq!(st.active_screen, Some(ToolScreen::Trash));
    assert_eq!(st.visible_row_count(), 2);

    // Space marks first row and advances cursor
    st.handle_key(key(KeyCode::Char(' ')), &guard);
    assert_eq!(st.marked_trash.len(), 1);
    assert_eq!(st.cursor, 1);

    // Enter / R opens ConfirmRestoreTrash; 'y' -> ExecuteTrashRestore
    st.handle_key(key(KeyCode::Enter), &guard);
    assert!(matches!(st.popup, Popup::ConfirmRestoreTrash { .. }));
    let res_eff = st.handle_key(key(KeyCode::Char('y')), &guard);
    assert!(matches!(res_eff, TuiEffect::ExecuteTrashRestore { .. }));

    // 'd' opens ConfirmDeleteTrash; 'y' -> ExecuteTrashDelete
    st.handle_key(key(KeyCode::Char('d')), &guard);
    assert!(matches!(st.popup, Popup::ConfirmDeleteTrash { .. }));
    let del_eff = st.handle_key(key(KeyCode::Char('y')), &guard);
    assert!(matches!(del_eff, TuiEffect::ExecuteTrashDelete { .. }));

    // 'E' opens ConfirmEmptyTrash; 'y' -> ExecuteEmptyTrash
    st.handle_key(key(KeyCode::Char('E')), &guard);
    assert!(matches!(st.popup, Popup::ConfirmEmptyTrash { .. }));
    let emp_eff = st.handle_key(key(KeyCode::Char('y')), &guard);
    assert!(matches!(emp_eff, TuiEffect::ExecuteEmptyTrash));

    // AppArtifact also supports 'x' -> ConfirmTrash
    st.handle_key(key(KeyCode::Esc), &guard);
    let cfg_art = paths.config_dir.join("someapp");
    st.apps[0].artifacts.push(Artifact {
        category: ArtifactCategory::Config,
        path: cfg_art.clone(),
        size_bytes: 120,
        reason: "cfg".into(),
    });
    st.handle_key(key(KeyCode::Enter), &guard);
    st.handle_key(key(KeyCode::Down), &guard);
    st.handle_key(key(KeyCode::Char('x')), &guard);
    match st.popup {
        Popup::ConfirmTrash { ref targets, .. } => assert_eq!(targets, &vec![cfg_art]),
        ref other => panic!("expected ConfirmTrash on artifact, got {other:?}"),
    }
}

#[test]
fn restore_screen_lists_backups_inspects_restores_deletes_and_prunes() {
    use crate::backup::BackupSummary;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());
    let root = paths.home.join("work");
    let mut st = TuiState::new(root, ViewTab::Files, true, paths.clone());
    st.fs_scanning = false;

    st.backups = (0..6u64)
        .map(|i| BackupSummary {
            archive_path: paths.backup_dir().join(format!("app-{i}.tar.gz")),
            file_name: format!("app-{i}.tar.gz"),
            target: format!("app-{i}"),
            created_unix_secs: 600 - i * 50,
            entry_count: (i as usize) + 1,
            archive_size_bytes: 1024 * (i + 1),
            inspect_error: None,
        })
        .collect();

    st.handle_key(
        KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
        &guard,
    );
    assert_eq!(st.active_screen, Some(ToolScreen::Restore));
    assert_eq!(st.visible_row_count(), 6);

    // 'i' emits InspectBackupArchive
    let eff_i = st.handle_key(key(KeyCode::Char('i')), &guard);
    assert!(matches!(eff_i, TuiEffect::InspectBackupArchive(_)));

    // Enter emits PrepareRestoreBackup, open_confirm_restore opens ConfirmRestore, Space / 'r' toggle remove_after_restore, 'y' emits ExecuteRestoreBackup
    let eff_prep = st.handle_key(key(KeyCode::Enter), &guard);
    match eff_prep {
        TuiEffect::PrepareRestoreBackup(summary) => st.open_confirm_restore(summary, Vec::new()),
        other => panic!("expected PrepareRestoreBackup, got {other:?}"),
    }
    assert!(matches!(
        st.popup,
        Popup::ConfirmRestore {
            remove_after_restore: true,
            ..
        }
    ));
    st.handle_key(key(KeyCode::Char(' ')), &guard);
    assert!(matches!(
        st.popup,
        Popup::ConfirmRestore {
            remove_after_restore: false,
            ..
        }
    ));
    st.handle_key(key(KeyCode::Char('r')), &guard);
    assert!(matches!(
        st.popup,
        Popup::ConfirmRestore {
            remove_after_restore: true,
            ..
        }
    ));
    st.handle_key(key(KeyCode::Char(' ')), &guard);
    let eff_res = st.handle_key(key(KeyCode::Char('y')), &guard);
    assert!(matches!(
        eff_res,
        TuiEffect::ExecuteRestoreBackup {
            remove_after_restore: false,
            ..
        }
    ));

    // Space marks first archive, 'd' opens ConfirmDeleteBackups -> 'y' emits ExecuteDeleteBackups
    st.handle_key(key(KeyCode::Char(' ')), &guard);
    assert_eq!(st.marked_backups.len(), 1);
    st.handle_key(key(KeyCode::Char('d')), &guard);
    assert!(matches!(st.popup, Popup::ConfirmDeleteBackups { .. }));
    let eff_del = st.handle_key(key(KeyCode::Char('y')), &guard);
    match eff_del {
        TuiEffect::ExecuteDeleteBackups(paths_vec) => assert_eq!(paths_vec.len(), 1),
        other => panic!("expected ExecuteDeleteBackups, got {other:?}"),
    }

    // 'P' opens ConfirmPruneBackups targeting the 1 oldest archive (keep 5 newest)
    st.marked_backups.clear();
    st.handle_key(key(KeyCode::Char('P')), &guard);
    match st.popup {
        Popup::ConfirmPruneBackups {
            ref doomed,
            keep_count,
            ..
        } => {
            assert_eq!(keep_count, 5);
            assert_eq!(doomed.len(), 1);
            assert_eq!(doomed[0].file_name, "app-5.tar.gz");
        }
        ref other => panic!("expected ConfirmPruneBackups, got {other:?}"),
    }
    let eff_prune = st.handle_key(key(KeyCode::Char('y')), &guard);
    match eff_prune {
        TuiEffect::ExecuteDeleteBackups(paths_vec) => {
            assert_eq!(paths_vec, vec![paths.backup_dir().join("app-5.tar.gz")]);
        }
        other => panic!("expected ExecuteDeleteBackups from prune, got {other:?}"),
    }
}

#[test]
fn health_screen_displays_all_categories_filters_marks_and_confirms_with_backup_toggle() {
    use crate::scanner::references::ConfigReference;
    use crate::scanner::{Artifact, ArtifactCategory, SystemHealthScan};

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());
    let mut st = TuiState::new(paths.home.clone(), ViewTab::Files, true, paths.clone());
    st.fs_scanning = false;

    let report = SystemHealthScan {
        broken_desktops: vec![Artifact {
            category: ArtifactCategory::Desktop,
            path: paths.data_dir.join("applications/dead.desktop"),
            size_bytes: 120,
            reason: "Broken .desktop launcher".into(),
        }],
        broken_systemd: vec![Artifact {
            category: ArtifactCategory::Systemd,
            path: paths.config_dir.join("systemd/user/dead.service"),
            size_bytes: 140,
            reason: "Broken systemd unit".into(),
        }],
        dead_symlinks: vec![Artifact {
            category: ArtifactCategory::Symlink,
            path: paths.home.join(".local/bin/dead-link"),
            size_bytes: 0,
            reason: "Dead symbolic link".into(),
        }],
        broken_mimeapps: vec![ConfigReference {
            path: paths.config_dir.join("mimeapps.list"),
            line_number: 4,
            line_preview: "text/plain=dead.desktop;".into(),
            is_mimeapps: true,
            kind: crate::scanner::references::ConfigRefKind::MimeApps,
        }],
        manager_orphans: vec![("pacman".into(), "unused-lib".into())],
        orphan_residuals: vec![Artifact {
            category: ArtifactCategory::Config,
            path: paths.config_dir.join("ghost"),
            size_bytes: 512,
            reason: "Orphan residual".into(),
        }],
        failed_managers: Vec::new(),
    };

    st.apply_health_result(report);
    st.handle_key(
        KeyEvent::new(KeyCode::Char('h'), KeyModifiers::CONTROL),
        &guard,
    );
    assert_eq!(st.active_screen, Some(ToolScreen::Health));
    assert_eq!(st.visible_row_count(), 6);

    // Filter by type:systemd
    st.handle_key(key(KeyCode::Char('f')), &guard);
    for ch in "type:systemd".chars() {
        st.handle_key(key(KeyCode::Char(ch)), &guard);
    }
    assert_eq!(st.visible_row_count(), 1);
    st.handle_key(key(KeyCode::Esc), &guard); // clear search bar
    assert_eq!(st.visible_row_count(), 6);

    // Mark first 2 entries with Space and open ConfirmHealthClean via 'd'
    st.handle_key(key(KeyCode::Char(' ')), &guard);
    st.handle_key(key(KeyCode::Char(' ')), &guard);
    assert_eq!(st.marked_health.len(), 2);
    st.handle_key(key(KeyCode::Char('d')), &guard);
    match st.popup {
        Popup::ConfirmHealthClean { ref entries, .. } => assert_eq!(entries.len(), 2),
        ref other => panic!("expected ConfirmHealthClean, got {other:?}"),
    }

    // 'b' toggles auto_backup before confirming 'y' -> ExecuteHealthClean
    assert!(st.auto_backup);
    st.handle_key(key(KeyCode::Char('b')), &guard);
    assert!(!st.auto_backup);
    let eff = st.handle_key(key(KeyCode::Char('y')), &guard);
    match eff {
        TuiEffect::ExecuteHealthClean { entries, backup } => {
            assert_eq!(entries.len(), 2);
            assert!(!backup);
        }
        other => panic!("expected ExecuteHealthClean, got {other:?}"),
    }
}

#[test]
fn final_review_tool_screen_guards_left_h_bksp_b_and_stays_isolated() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());
    let root = paths.home.join("work");
    let mut st = TuiState::new(root.clone(), ViewTab::Files, true, paths);
    st.fs_scanning = false;
    st.fs_tree = Some(sample_tree(&root));

    // Dive into 'sub'
    st.handle_key(key(KeyCode::Enter), &guard);
    assert_eq!(st.fs_trail, vec![root.join("sub")]);

    // Open Trash tool screen and press h / Left / Backspace / < / b
    st.handle_key(
        KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL),
        &guard,
    );
    assert_eq!(st.active_screen, Some(ToolScreen::Trash));
    for k in [
        key(KeyCode::Char('h')),
        key(KeyCode::Left),
        key(KeyCode::Backspace),
        key(KeyCode::Char('<')),
    ] {
        let eff = st.handle_key(k, &guard);
        assert!(matches!(eff, TuiEffect::None));
    }
    let b_eff = st.handle_key(key(KeyCode::Char('b')), &guard);
    assert!(matches!(b_eff, TuiEffect::None));

    // Return to Files browser -> trail inside 'sub' must be completely untouched
    st.handle_key(key(KeyCode::Esc), &guard);
    assert_eq!(st.active_screen, None);
    assert_eq!(st.fs_trail, vec![root.join("sub")]);

    let warn_report = crate::scanner::SystemHealthScan {
        failed_managers: vec!["flatpak".into()],
        ..Default::default()
    };
    st.apply_health_result(warn_report);
    assert!(st.status_msg.contains("flatpak"));
    assert!(st.status_msg.contains("skipped"));
}
