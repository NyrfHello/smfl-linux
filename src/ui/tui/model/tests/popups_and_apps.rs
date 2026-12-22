use super::super::*;
use super::helpers::*;
use crate::config::Config;
use crate::process::RunningProcess;
use crate::safety::SafetyGuard;
use crate::scanner::ArtifactCategory;
use crossterm::event::KeyCode;
use tempfile::TempDir;

#[test]
fn esc_in_browser_goes_up_to_parent_while_popups_still_close() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());
    let root = paths.home.join("work");
    let mut st = TuiState::new(root.clone(), ViewTab::Files, true, paths);
    st.fs_scanning = false;
    st.fs_tree = Some(sample_tree(&root));

    // Enter 'sub'
    st.handle_key(key(KeyCode::Enter), &guard);
    assert_eq!(st.fs_trail, vec![root.join("sub")]);

    // Open Help popup, Esc closes popup without leaving 'sub'
    st.handle_key(key(KeyCode::Char('?')), &guard);
    assert!(matches!(st.popup, Popup::Help));
    st.handle_key(key(KeyCode::Esc), &guard);
    assert!(matches!(st.popup, Popup::None));
    assert_eq!(st.fs_trail, vec![root.join("sub")]);

    // Esc in normal browser acts like Left/h -> goes up to parent
    st.handle_key(key(KeyCode::Esc), &guard);
    assert!(st.fs_tree.as_ref().is_some() && st.fs_trail.is_empty());
}

#[test]
fn confirm_purge_app_defaults_to_full_purge_and_toggles_native_and_stop_running() {
    use crate::pkgmanager::InstalledPackage;
    use crate::ui::tui::scanner_bg::AppFootprint;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(paths.home.join(".bashrc"), "alias dc='discord'\n").unwrap();

    let mut st = TuiState::new(paths.home.clone(), ViewTab::Apps, true, paths.clone());
    st.apps_scanning = false;
    st.apps = vec![AppFootprint {
        name: "discord".into(),
        manager: "pacman".into(),
        is_orphan: false,
        packages: vec![InstalledPackage {
            manager: "pacman",
            canonical_id: "discord".into(),
            display_name: "discord".into(),
            extra_identifiers: vec![],
            uninstall_cmd: vec![
                "sudo".into(),
                "pacman".into(),
                "-Rns".into(),
                "discord".into(),
            ],
            standalone_paths: vec![],
            installed_size_bytes: 0,
        }],
        artifacts: vec![],
        pkg_bytes: 0,
        residual_bytes: 0,
        total_bytes: 0,
    }];

    // Pressing 'p' emits PreparePurgeApp so caller can query live processes cleanly
    let eff = st.handle_key(key(KeyCode::Char('p')), &guard);
    assert!(matches!(eff, TuiEffect::PreparePurgeApp { ref app_name } if app_name == "discord"));

    st.open_confirm_purge_app(
        "discord",
        vec![RunningProcess {
            pid: 4242,
            comm: "Discord".into(),
            cmdline: "/opt/discord/Discord".into(),
        }],
    );
    match st.popup {
        Popup::ConfirmPurgeApp {
            purge_native,
            stop_running,
            ref references,
            ..
        } => {
            assert!(purge_native);
            assert!(stop_running);
            assert_eq!(references.len(), 1);
        }
        ref other => panic!("expected ConfirmPurgeApp, got {other:?}"),
    }

    // Toggle 'm' (files-only) and 'k' (leave running), then toggle back on
    st.handle_key(key(KeyCode::Char('m')), &guard);
    st.handle_key(key(KeyCode::Char('k')), &guard);
    match st.popup {
        Popup::ConfirmPurgeApp {
            purge_native,
            stop_running,
            ..
        } => {
            assert!(!purge_native);
            assert!(!stop_running);
        }
        ref other => panic!("expected ConfirmPurgeApp, got {other:?}"),
    }
    st.handle_key(key(KeyCode::Char('m')), &guard);
    st.handle_key(key(KeyCode::Char('k')), &guard);
    let eff = st.handle_key(key(KeyCode::Char('y')), &guard);
    match eff {
        TuiEffect::ExecutePurgeApp {
            purge_native,
            stop_procs,
            ..
        } => {
            assert!(purge_native);
            assert_eq!(stop_procs.len(), 1);
            assert_eq!(stop_procs[0].pid, 4242);
        }
        other => panic!("expected ExecutePurgeApp, got {other:?}"),
    }
}

#[test]
fn tui_trim_cache_never_targets_smfl_backups() {
    use crate::ui::tui::scanner_bg::scan_fs_sync;
    use std::sync::atomic::AtomicBool;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());
    std::fs::create_dir_all(paths.cache_dir.join("mesa")).unwrap();
    std::fs::write(paths.cache_dir.join("mesa/shader.bin"), vec![1u8; 512]).unwrap();
    std::fs::create_dir_all(paths.backup_dir()).unwrap();
    std::fs::write(paths.backup_dir().join("keep.tar.gz"), vec![2u8; 2048]).unwrap();

    let cancel = AtomicBool::new(false);
    let tree = scan_fs_sync(&paths.cache_dir, &paths, &cancel, &mut |_| {}).unwrap();
    let mut st = TuiState::new(paths.cache_dir.clone(), ViewTab::Files, true, paths.clone());
    st.fs_scanning = false;
    st.fs_tree = Some(tree);

    st.handle_key(key(KeyCode::Char('T')), &guard);
    match st.popup {
        Popup::ConfirmDelete { ref targets, .. } => {
            assert_eq!(targets, &vec![paths.cache_dir.join("mesa")]);
        }
        ref other => panic!("expected ConfirmDelete for mesa cache only, got {other:?}"),
    }
}

#[test]
fn settings_menu_opens_on_z_toggles_persisted_and_view_options_and_emits_save() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let cfg = Config::default();
    let guard = SafetyGuard::new(&paths, &cfg);
    let mut st = TuiState::new(paths.home.clone(), ViewTab::Files, true, paths);
    st.fs_scanning = false;

    // 'z' opens Settings modal at item 0 (AutoBackup)
    let eff = st.handle_key(key(KeyCode::Char('z')), &guard);
    assert!(matches!(eff, TuiEffect::None));
    assert!(matches!(st.popup, Popup::Settings { cursor: 0 }));

    // Toggle AutoBackup (item 0) -> emits SaveConfigSettings
    let eff = st.handle_key(key(KeyCode::Enter), &guard);
    assert!(!st.auto_backup);
    assert!(matches!(
        eff,
        TuiEffect::SaveConfigSettings {
            auto_backup: false,
            ..
        }
    ));

    // Move down to Theme (item 1) and cycle theme: Plain -> Retro
    st.handle_key(key(KeyCode::Down), &guard);
    assert!(matches!(st.popup, Popup::Settings { cursor: 1 }));
    let eff = st.handle_key(key(KeyCode::Right), &guard);
    assert_eq!(st.theme, ThemeName::Retro);
    assert!(matches!(
        eff,
        TuiEffect::SaveConfigSettings {
            theme: ThemeName::Retro,
            ..
        }
    ));

    // Move down to SizeMode (item 3, non-persisted view option) -> no disk write
    st.handle_key(key(KeyCode::Char('j')), &guard);
    st.handle_key(key(KeyCode::Char('j')), &guard);
    assert!(matches!(st.popup, Popup::Settings { cursor: 3 }));
    let eff = st.handle_key(key(KeyCode::Char(' ')), &guard);
    assert_eq!(st.size_mode, SizeMode::Apparent);
    assert!(matches!(eff, TuiEffect::None));

    // Explicit 'w' triggers SaveConfigSettings even while on a view item
    let eff = st.handle_key(key(KeyCode::Char('w')), &guard);
    assert!(matches!(eff, TuiEffect::SaveConfigSettings { .. }));

    // Toggle Startup update check (last item) -> persists update_check: false
    let upd_idx = SETTING_ITEMS
        .iter()
        .position(|i| *i == SettingItem::UpdateCheck)
        .unwrap();
    st.popup = Popup::Settings { cursor: upd_idx };
    let eff = st.handle_key(key(KeyCode::Enter), &guard);
    assert!(!st.update_check);
    assert!(matches!(
        eff,
        TuiEffect::SaveConfigSettings {
            update_check: false,
            ..
        }
    ));

    // Esc closes Settings modal without changing fs_trail
    st.handle_key(key(KeyCode::Esc), &guard);
    assert!(matches!(st.popup, Popup::None));
}

#[test]
fn esc_and_h_from_apps_and_inspected_artifact_stay_or_return_to_apps() {
    use crate::scanner::Artifact;
    use crate::ui::tui::scanner_bg::AppFootprint;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());
    let art_dir = paths.config_dir.join("discord");
    let sub_cache = art_dir.join("Cache");
    std::fs::create_dir_all(&sub_cache).unwrap();

    let mut st = TuiState::new(paths.home.clone(), ViewTab::Apps, true, paths);
    st.apps_scanning = false;
    st.apps_loaded = true;
    st.apps = vec![AppFootprint {
        name: "discord".into(),
        manager: "orphan".into(),
        is_orphan: true,
        packages: vec![],
        artifacts: vec![Artifact {
            category: ArtifactCategory::Config,
            path: art_dir.clone(),
            size_bytes: 2048,
            reason: "XDG config".into(),
        }],
        pkg_bytes: 0,
        residual_bytes: 2048,
        total_bytes: 2048,
    }];

    // Open app -> inside Apps / discord
    st.handle_key(key(KeyCode::Enter), &guard);
    assert_eq!(st.active_tab, ViewTab::Apps);
    assert_eq!(st.selected_app_name.as_deref(), Some("discord"));

    // Press 'h' at Apps / discord -> returns to Apps list
    st.handle_key(key(KeyCode::Char('h')), &guard);
    assert_eq!(st.active_tab, ViewTab::Apps);
    assert!(st.selected_app_name.is_none());

    // Enter app -> move to artifact dir -> press Enter to inspect in DiskTree
    st.handle_key(key(KeyCode::Enter), &guard);
    st.handle_key(key(KeyCode::Down), &guard);
    let eff = st.handle_key(key(KeyCode::Enter), &guard);
    assert_eq!(st.active_tab, ViewTab::Files);
    assert_eq!(st.scan_root, art_dir);
    assert!(matches!(eff, TuiEffect::StartFsScan(p) if p == art_dir));

    // Simulate scan finished with subdir 'Cache' and enter it
    st.fs_scanning = false;
    st.fs_tree = Some(FsNode {
        name: "discord".into(),
        path: art_dir.clone(),
        apparent_size: 2048,
        disk_usage: 4096,
        item_count: 2,
        mtime_secs: 0,
        is_dir: true,
        is_symlink: false,
        is_hidden: false,
        is_cache: false,
        read_error: false,
        children: vec![FsNode {
            name: "Cache".into(),
            path: sub_cache.clone(),
            apparent_size: 2048,
            disk_usage: 4096,
            item_count: 1,
            mtime_secs: 0,
            is_dir: true,
            is_symlink: false,
            is_hidden: false,
            is_cache: true,
            read_error: false,
            children: vec![],
        }],
    });
    st.handle_key(key(KeyCode::Enter), &guard);
    assert_eq!(st.fs_trail, vec![sub_cache]);

    // Press 'h' inside Cache subdir -> returns to art_dir inside Files
    st.handle_key(key(KeyCode::Char('h')), &guard);
    assert_eq!(st.active_tab, ViewTab::Files);
    assert!(st.fs_trail.is_empty());

    // Press Esc at art_dir root -> returns back to Apps / discord (NOT ~/.config in Files!)
    let eff = st.handle_key(key(KeyCode::Esc), &guard);
    assert!(matches!(eff, TuiEffect::None));
    assert_eq!(st.active_tab, ViewTab::Apps);
    assert_eq!(st.selected_app_name.as_deref(), Some("discord"));

    // Press Esc again -> returns to Apps list and never walks Files scan_root
    st.handle_key(key(KeyCode::Esc), &guard);
    assert_eq!(st.active_tab, ViewTab::Apps);
    assert!(st.selected_app_name.is_none());

    // Entering an out-of-tree AppArtifact preserves prior scan_root & fs_tree and restores them on Esc
    let out_dir = dir.path().join("opt/outapp");
    std::fs::create_dir_all(&out_dir).unwrap();
    let orig_root = st.paths.home.clone();
    let mut st2 = TuiState::new(orig_root.clone(), ViewTab::Files, true, st.paths.clone());
    st2.fs_scanning = false;
    st2.fs_tree = Some(FsNode {
        name: "home".into(),
        path: orig_root.clone(),
        apparent_size: 123,
        disk_usage: 123,
        item_count: 1,
        mtime_secs: 0,
        is_dir: true,
        is_symlink: false,
        is_hidden: false,
        is_cache: false,
        read_error: false,
        children: vec![],
    });
    st2.apps_loaded = true;
    st2.apps = vec![AppFootprint {
        name: "outapp".into(),
        manager: "standalone".into(),
        is_orphan: false,
        packages: vec![],
        artifacts: vec![Artifact {
            category: ArtifactCategory::System,
            path: out_dir.clone(),
            size_bytes: 512,
            reason: "opt".into(),
        }],
        pkg_bytes: 0,
        residual_bytes: 512,
        total_bytes: 512,
    }];
    st2.handle_key(key(KeyCode::Tab), &guard); // -> Apps
    st2.handle_key(key(KeyCode::Enter), &guard); // -> outapp (cursor 0 is Parent '..')
    st2.handle_key(key(KeyCode::Down), &guard); // -> out_dir artifact
    let dive_eff = st2.handle_key(key(KeyCode::Enter), &guard); // -> out_dir in Files
    assert_eq!(st2.scan_root, out_dir);
    assert!(matches!(dive_eff, TuiEffect::StartFsScan(p) if p == out_dir));

    // Deleting a path inside saved orig_root while holding saved_fs_context prunes saved tree too
    st2.saved_fs_context
        .as_mut()
        .unwrap()
        .fs_tree
        .as_mut()
        .unwrap()
        .children
        .push(FsNode {
            name: "stale".into(),
            path: orig_root.join("stale"),
            apparent_size: 10,
            disk_usage: 10,
            item_count: 1,
            mtime_secs: 0,
            is_dir: false,
            is_symlink: false,
            is_hidden: false,
            is_cache: false,
            read_error: false,
            children: vec![],
        });
    st2.remove_deleted_paths(&[orig_root.join("stale")]);
    assert!(
        st2.saved_fs_context
            .as_ref()
            .unwrap()
            .fs_tree
            .as_ref()
            .unwrap()
            .children
            .is_empty()
    );

    // Esc back while still scanning out_dir cancels temp scan and restores prior scan_root & fs_tree
    let esc_eff = st2.handle_key(key(KeyCode::Esc), &guard);
    assert!(matches!(esc_eff, TuiEffect::CancelScan));
    st2.fs_scanning = false; // simulated CancelScan handled before pressing Esc again
    let ret_eff = st2.handle_key(key(KeyCode::Esc), &guard);
    assert!(matches!(ret_eff, TuiEffect::None));
    assert_eq!(st2.active_tab, ViewTab::Apps);
    assert_eq!(st2.scan_root, orig_root);
    assert!(st2.fs_tree.as_ref().is_some_and(|t| t.path == orig_root));
}

#[test]
fn update_available_modal_handles_navigation_changelog_cooldown_and_confirm() {
    use crate::ui::tui::model::UpdateChoice;
    use crate::update::UpdateInfo;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());
    let mut st = TuiState::new(paths.home.clone(), ViewTab::Apps, true, paths);
    st.apps_scanning = false;

    let info = UpdateInfo {
        new_version: "0.9.0".into(),
        installed_version: "0.2.24".into(),
        download_url: "https://example.invalid/smfl-linux-x86_64.tar.gz".into(),
        asset_size_bytes: Some(1_468_006),
        sha256_url: None,
    };

    // 'U' emits CheckForUpdates when no update is cached, or opens modal when pending
    assert!(matches!(
        st.handle_key(key(KeyCode::Char('U')), &guard),
        TuiEffect::CheckForUpdates
    ));
    st.pending_update = Some(info.clone());
    assert!(matches!(
        st.handle_key(key(KeyCode::Char('U')), &guard),
        TuiEffect::None
    ));
    assert!(matches!(
        st.popup,
        Popup::UpdateAvailable {
            choice: UpdateChoice::Later,
            ..
        }
    ));

    // c emits OpenChangelog while keeping modal open
    assert!(matches!(
        st.handle_key(key(KeyCode::Char('c')), &guard),
        TuiEffect::OpenChangelog
    ));
    assert!(matches!(st.popup, Popup::UpdateAvailable { .. }));

    // Cycle Later -> Yes -> Later -> Skip
    assert!(matches!(
        st.handle_key(key(KeyCode::Left), &guard),
        TuiEffect::None
    ));
    assert!(matches!(
        st.popup,
        Popup::UpdateAvailable {
            choice: UpdateChoice::Yes,
            ..
        }
    ));
    assert!(matches!(
        st.handle_key(key(KeyCode::Tab), &guard),
        TuiEffect::None
    ));
    assert!(matches!(
        st.popup,
        Popup::UpdateAvailable {
            choice: UpdateChoice::Later,
            ..
        }
    ));
    assert!(matches!(
        st.handle_key(key(KeyCode::Right), &guard),
        TuiEffect::None
    ));
    assert!(matches!(
        st.popup,
        Popup::UpdateAvailable {
            choice: UpdateChoice::Skip,
            ..
        }
    ));

    // Confirming [ Skip ] closes modal, clears badge, and emits SkipUpdateVersion
    match st.handle_key(key(KeyCode::Enter), &guard) {
        TuiEffect::SkipUpdateVersion(ver) => assert_eq!(ver, "0.9.0"),
        other => panic!("expected SkipUpdateVersion, got {other:?}"),
    }
    assert!(matches!(st.popup, Popup::None));
    assert!(st.pending_update.is_none());

    // Quick 's' skips directly
    st.pending_update = Some(info.clone());
    st.popup = Popup::UpdateAvailable {
        info: info.clone(),
        choice: UpdateChoice::Later,
        note: None,
    };
    match st.handle_key(key(KeyCode::Char('s')), &guard) {
        TuiEffect::SkipUpdateVersion(ver) => assert_eq!(ver, "0.9.0"),
        other => panic!("expected SkipUpdateVersion, got {other:?}"),
    }
    assert!(st.pending_update.is_none());

    // Confirming [ Later ] closes modal, clears badge, and emits DismissUpdate
    st.pending_update = Some(info.clone());
    st.popup = Popup::UpdateAvailable {
        info: info.clone(),
        choice: UpdateChoice::Later,
        note: None,
    };
    assert!(matches!(
        st.handle_key(key(KeyCode::Enter), &guard),
        TuiEffect::DismissUpdate
    ));
    assert!(matches!(st.popup, Popup::None));
    assert!(st.pending_update.is_none());

    // Esc closes modal and emits DismissUpdate
    st.popup = Popup::UpdateAvailable {
        info: info.clone(),
        choice: UpdateChoice::Yes,
        note: None,
    };
    assert!(matches!(
        st.handle_key(key(KeyCode::Esc), &guard),
        TuiEffect::DismissUpdate
    ));
    assert!(matches!(st.popup, Popup::None));

    // Selecting [ Yes ] and pressing Enter emits ExecuteSelfUpdate
    st.popup = Popup::UpdateAvailable {
        info: info.clone(),
        choice: UpdateChoice::Later,
        note: None,
    };
    st.handle_key(key(KeyCode::Char('h')), &guard);
    match st.handle_key(key(KeyCode::Enter), &guard) {
        TuiEffect::ExecuteSelfUpdate(picked) => assert_eq!(picked, info),
        other => panic!("expected ExecuteSelfUpdate, got {other:?}"),
    }
    assert!(matches!(st.popup, Popup::None));
}
