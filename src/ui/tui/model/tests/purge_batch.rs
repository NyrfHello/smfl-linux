use super::super::*;
use super::helpers::*;
use crate::config::Config;
use crate::process::RunningProcess;
use crate::safety::SafetyGuard;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

#[test]
fn apps_multi_mark_batch_purge_mimeapps_toggle_deep_scan_and_toolchain_cache_trim() {
    use crate::pkgmanager::InstalledPackage;
    use crate::scanner::references::ConfigReference;
    use crate::scanner::{Artifact, ArtifactCategory};
    use crate::ui::tui::scanner_bg::{AppFootprint, scan_fs_sync};
    use std::sync::atomic::AtomicBool;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());

    // Background fs_scanning=true while on ViewTab::Apps must NOT block Apps navigation/keys
    let mut st = TuiState::new(PathBuf::from("/"), ViewTab::Apps, true, paths.clone());
    st.fs_scanning = true;
    st.apps_scanning = false;
    st.apps_loaded = true;
    st.apps = vec![
        AppFootprint {
            name: "alpha".into(),
            manager: "pacman".into(),
            is_orphan: false,
            packages: vec![InstalledPackage {
                manager: "pacman",
                canonical_id: "alpha-bin".into(),
                display_name: "Alpha Player".into(),
                extra_identifiers: vec!["alpha-media".into()],
                uninstall_cmd: vec![],
                standalone_paths: vec![],
                installed_size_bytes: 100,
            }],
            artifacts: vec![Artifact {
                category: ArtifactCategory::Config,
                path: paths.config_dir.join("alpha"),
                size_bytes: 50,
                reason: "cfg".into(),
            }],
            pkg_bytes: 100,
            residual_bytes: 50,
            total_bytes: 150,
        },
        AppFootprint {
            name: "beta".into(),
            manager: "flatpak".into(),
            is_orphan: false,
            packages: vec![],
            artifacts: vec![],
            pkg_bytes: 200,
            residual_bytes: 0,
            total_bytes: 200,
        },
    ];

    // Richer Apps search matches extra_identifiers + display_name + type:filter
    st.handle_key(key(KeyCode::Char('f')), &guard);
    for ch in "alpha-media".chars() {
        st.handle_key(key(KeyCode::Char(ch)), &guard);
    }
    assert_eq!(st.visible_row_count(), 1);
    st.handle_key(key(KeyCode::Esc), &guard);

    // Space marks multiple apps and 'd' emits PrepareBatchPurge with full preflight deps/procs/refs
    st.handle_key(key(KeyCode::Char(' ')), &guard);
    assert_eq!(st.cursor, 1);
    st.handle_key(key(KeyCode::Char(' ')), &guard);
    assert_eq!(st.marked_apps.len(), 2);
    let batch_eff = st.handle_key(key(KeyCode::Char('d')), &guard);
    let batch_names = match batch_eff {
        TuiEffect::PrepareBatchPurge { app_names } => app_names,
        other => panic!("expected PrepareBatchPurge, got {other:?}"),
    };
    assert_eq!(batch_names.len(), 2);
    st.open_confirm_purge_batch_with_deps(
        &batch_names,
        vec![RunningProcess {
            pid: 4242,
            comm: "alpha".into(),
            cmdline: "/usr/bin/alpha".into(),
        }],
        vec!["desktop-meta".into()],
        vec!["alpha-bin (100 B)".into()],
    );
    match st.popup {
        Popup::ConfirmPurgeBatch {
            ref apps,
            ref running_procs,
            ref required_by,
            purge_native,
            stop_running,
            ..
        } => {
            assert_eq!(apps.len(), 2);
            assert_eq!(running_procs.len(), 1);
            assert_eq!(required_by, &vec!["desktop-meta".to_string()]);
            assert!(purge_native);
            assert!(stop_running);
        }
        ref other => panic!("expected ConfirmPurgeBatch, got {other:?}"),
    }
    st.handle_key(key(KeyCode::Char('k')), &guard);
    match st.popup {
        Popup::ConfirmPurgeBatch { stop_running, .. } => assert!(!stop_running),
        _ => unreachable!(),
    }
    st.handle_key(key(KeyCode::Esc), &guard);

    // ConfirmPurgeApp 'r' toggles clean_mimeapps when mimeapps reference is present (defaults ON via open_confirm_purge_app_with_deps)
    st.popup = Popup::ConfirmPurgeApp {
        app: st.apps[0].clone(),
        confirm_yes: false,
        purge_native: true,
        running_procs: vec![],
        stop_running: false,
        references: vec![ConfigReference {
            path: paths.config_dir.join("mimeapps.list"),
            line_number: 3,
            line_preview: "text/plain=alpha.desktop".into(),
            is_mimeapps: true,
            kind: crate::scanner::references::ConfigRefKind::MimeApps,
        }],
        required_by: vec!["meta-pkg".into()],
        removal_preview: vec!["alpha-bin (100 B)".into()],
        clean_mimeapps: false,
        scroll: 0,
    };
    st.handle_key(key(KeyCode::Char('r')), &guard);
    match st.popup {
        Popup::ConfirmPurgeApp { clean_mimeapps, .. } => assert!(clean_mimeapps),
        _ => unreachable!(),
    }
    st.handle_key(key(KeyCode::Esc), &guard);

    // open_confirm_purge_app_with_deps enables clean_mimeapps automatically when mimeapps refs exist
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(
        paths.config_dir.join("mimeapps.list"),
        "[Default Applications]\ntext/plain=alpha.desktop\n",
    )
    .unwrap();
    st.open_confirm_purge_app_with_deps("alpha", vec![], vec![], vec![]);
    match st.popup {
        Popup::ConfirmPurgeApp { clean_mimeapps, .. } => assert!(clean_mimeapps),
        ref other => panic!("expected ConfirmPurgeApp, got {other:?}"),
    }
    st.handle_key(key(KeyCode::Esc), &guard);

    // ConfirmSudoRemove emits ExecuteSudoRemove on 'y' / Enter after selecting Yes
    st.popup = Popup::ConfirmSudoRemove {
        targets: vec![paths.system_opt.join("manual-app")],
        confirm_yes: false,
        scroll: 0,
    };
    st.handle_key(key(KeyCode::Tab), &guard);
    let sudo_eff = st.handle_key(key(KeyCode::Enter), &guard);
    assert!(matches!(
        sudo_eff,
        TuiEffect::ExecuteSudoRemove { ref targets } if targets == &[paths.system_opt.join("manual-app")]
    ));

    // SettingItem::DeepScan toggles deep_scan (defaults ON) and emits StartAppsScan when on Apps
    assert!(st.deep_scan);
    st.handle_key(key(KeyCode::Char('z')), &guard);
    let deep_idx = SETTING_ITEMS
        .iter()
        .position(|item| *item == SettingItem::DeepScan)
        .unwrap();
    st.popup = Popup::Settings { cursor: deep_idx };
    let eff = st.handle_key(key(KeyCode::Char(' ')), &guard);
    assert!(!st.deep_scan);
    assert!(matches!(eff, TuiEffect::StartAppsScan));
    st.apps_scanning = false;
    let eff2 = st.handle_key(key(KeyCode::Char(' ')), &guard);
    assert!(st.deep_scan);
    assert!(matches!(eff2, TuiEffect::StartAppsScan));
    st.popup = Popup::None;

    // T (Trim Cache) preserves huggingface/yay/torch caches while still targeting mesa cache
    std::fs::create_dir_all(paths.cache_dir.join("mesa")).unwrap();
    std::fs::write(paths.cache_dir.join("mesa/shader.bin"), b"123").unwrap();
    std::fs::create_dir_all(paths.cache_dir.join("huggingface/hub")).unwrap();
    std::fs::write(paths.cache_dir.join("huggingface/hub/weights.bin"), b"456").unwrap();
    std::fs::create_dir_all(paths.cache_dir.join("yay/pkg")).unwrap();
    std::fs::write(paths.cache_dir.join("yay/pkg/a.zst"), b"789").unwrap();

    let cancel = AtomicBool::new(false);
    let cache_tree = scan_fs_sync(&paths.home, &paths, &cancel, &mut |_| {}).unwrap();
    st.active_tab = ViewTab::Files;
    st.fs_scanning = false;
    st.fs_tree = Some(cache_tree);
    st.handle_key(key(KeyCode::Char('T')), &guard);
    match st.popup {
        Popup::ConfirmDelete { ref targets, .. } => {
            assert_eq!(targets, &vec![paths.cache_dir.join("mesa")]);
        }
        ref other => panic!("expected ConfirmDelete for mesa only, got {other:?}"),
    }
}

#[test]
fn ctrl_h_r_t_open_separate_tool_screens_and_tab_or_esc_returns() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());
    let root = paths.home.join("work");
    let mut st = TuiState::new(root.clone(), ViewTab::Files, true, paths);
    st.fs_scanning = false;
    st.fs_tree = Some(sample_tree(&root));

    assert_eq!(st.active_screen, None);

    // Ctrl+h opens Health separately and emits StartHealthScan without changing ViewTab
    let eff_h = st.handle_key(
        KeyEvent::new(KeyCode::Char('h'), KeyModifiers::CONTROL),
        &guard,
    );
    assert_eq!(st.active_screen, Some(ToolScreen::Health));
    assert_eq!(st.active_tab, ViewTab::Files);
    assert!(matches!(eff_h, TuiEffect::StartHealthScan));

    // Esc while Health scan is active cancels scan and returns to Browser; when loaded, returns TuiEffect::None
    let esc_eff = st.handle_key(key(KeyCode::Esc), &guard);
    assert_eq!(st.active_screen, None);
    assert!(matches!(esc_eff, TuiEffect::CancelScan));
    st.health_loaded = true;
    st.handle_key(
        KeyEvent::new(KeyCode::Char('h'), KeyModifiers::CONTROL),
        &guard,
    );
    let esc_done = st.handle_key(key(KeyCode::Esc), &guard);
    assert_eq!(st.active_screen, None);
    assert!(matches!(esc_done, TuiEffect::None));

    // Ctrl+r opens Restore and emits LoadBackups
    let eff_r = st.handle_key(
        KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
        &guard,
    );
    assert_eq!(st.active_screen, Some(ToolScreen::Restore));
    assert!(matches!(eff_r, TuiEffect::LoadBackups));

    // Ctrl+t jumps straight to Trash cleanly and Tab returns to Files/Apps browser
    let eff_t = st.handle_key(
        KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL),
        &guard,
    );
    assert_eq!(st.active_screen, Some(ToolScreen::Trash));
    assert!(matches!(eff_t, TuiEffect::LoadTrash));

    let tab_eff = st.handle_key(key(KeyCode::Tab), &guard);
    assert_eq!(st.active_screen, None);
    assert_eq!(st.active_tab, ViewTab::Files);
    assert!(matches!(tab_eff, TuiEffect::None));

    // Lowercase h/t/b keep their original ncdu bindings in Browser
    st.handle_key(key(KeyCode::Enter), &guard); // enter sub
    assert_eq!(st.fs_trail, vec![root.join("sub")]);
    st.handle_key(key(KeyCode::Char('h')), &guard);
    assert!(st.fs_trail.is_empty());
    assert!(!st.dirs_first);
    st.handle_key(key(KeyCode::Char('t')), &guard);
    assert!(st.dirs_first);
    let shell_eff = st.handle_key(key(KeyCode::Char('b')), &guard);
    assert!(matches!(shell_eff, TuiEffect::SpawnShell(_)));
}
