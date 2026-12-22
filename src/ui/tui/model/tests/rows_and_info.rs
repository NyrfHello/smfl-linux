use super::super::*;
use super::helpers::*;
use crate::config::Config;
use crate::safety::SafetyGuard;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tempfile::TempDir;

#[test]
fn visible_row_count_matches_visible_rows_across_views_and_filters() {
    use crate::scanner::{Artifact, ArtifactCategory};
    use crate::ui::tui::scanner_bg::AppFootprint;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let root = paths.home.join("work");
    let mut st = TuiState::new(root.clone(), ViewTab::Files, true, paths.clone());
    st.fs_scanning = false;
    assert_eq!(st.visible_row_count(), st.visible_rows().len());

    st.fs_tree = Some(sample_tree(&root));
    for show_hidden in [false, true] {
        st.show_hidden = show_hidden;
        for filter in ["", "small", "nonexistent"] {
            st.filter_query = filter.into();
            assert_eq!(st.visible_row_count(), st.visible_rows().len());
        }
    }
    st.filter_query.clear();
    st.fs_trail.push(root.join("sub"));
    assert_eq!(st.visible_row_count(), st.visible_rows().len());

    st.active_tab = ViewTab::Apps;
    st.apps_scanning = false;
    st.apps = vec![
        AppFootprint {
            name: "discord".into(),
            manager: "pacman".into(),
            is_orphan: false,
            packages: vec![],
            artifacts: vec![
                Artifact {
                    category: ArtifactCategory::Config,
                    path: paths.config_dir.join("discord"),
                    size_bytes: 100,
                    reason: "cfg".into(),
                },
                Artifact {
                    category: ArtifactCategory::Cache,
                    path: paths.cache_dir.join("discord"),
                    size_bytes: 200,
                    reason: "cache".into(),
                },
            ],
            pkg_bytes: 0,
            residual_bytes: 300,
            total_bytes: 300,
        },
        AppFootprint {
            name: "steam".into(),
            manager: "native".into(),
            is_orphan: false,
            packages: vec![],
            artifacts: vec![],
            pkg_bytes: 0,
            residual_bytes: 0,
            total_bytes: 0,
        },
    ];
    assert_eq!(st.visible_row_count(), st.visible_rows().len());
    st.filter_query = "disc".into();
    assert_eq!(st.visible_row_count(), st.visible_rows().len());

    st.selected_app_name = Some("discord".into());
    assert_eq!(st.visible_row_count(), st.visible_rows().len());
    st.filter_query = "cache".into();
    assert_eq!(st.visible_row_count(), st.visible_rows().len());
}

#[test]
fn info_popup_collects_reverse_references_and_requests_owner_for_symlinks() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());

    let demo_dir = paths.data_dir.join("demo");
    let apps_dir = paths.data_dir.join("applications");
    std::fs::create_dir_all(&demo_dir).unwrap();
    std::fs::create_dir_all(&apps_dir).unwrap();
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(
        apps_dir.join("demo.desktop"),
        format!(
            "[Desktop Entry]\nName=Demo\nExec={}/run.sh\n",
            demo_dir.display()
        ),
    )
    .unwrap();

    let sys_bin = dir.path().join("usr/bin/demo");
    std::fs::create_dir_all(sys_bin.parent().unwrap()).unwrap();
    std::fs::write(&sys_bin, b"bin").unwrap();
    let link_bin = paths.data_dir.join("demo-link");
    std::os::unix::fs::symlink(&sys_bin, &link_bin).unwrap();

    let mut st = TuiState::new(paths.data_dir.clone(), ViewTab::Files, true, paths.clone());
    st.fs_scanning = false;
    st.fs_tree = Some(FsNode {
        name: "share".into(),
        path: paths.data_dir.clone(),
        apparent_size: 20,
        disk_usage: 20,
        item_count: 2,
        mtime_secs: 0,
        is_dir: true,
        is_symlink: false,
        is_hidden: false,
        is_cache: false,
        read_error: false,
        children: vec![
            FsNode {
                name: "demo".into(),
                path: demo_dir.clone(),
                apparent_size: 10,
                disk_usage: 10,
                item_count: 1,
                mtime_secs: 0,
                is_dir: true,
                is_symlink: false,
                is_hidden: false,
                is_cache: false,
                read_error: false,
                children: vec![],
            },
            FsNode {
                name: "demo-link".into(),
                path: link_bin.clone(),
                apparent_size: 10,
                disk_usage: 10,
                item_count: 1,
                mtime_secs: 0,
                is_dir: false,
                is_symlink: true,
                is_hidden: false,
                is_cache: false,
                read_error: false,
                children: vec![],
            },
        ],
    });

    // Row 0 is demo (sorted by size tie -> name asc 'demo' before 'demo-link'? Let's find exact row!)
    let rows = st.visible_rows();
    st.cursor = rows
        .iter()
        .position(|r| matches!(r, DisplayRow::FsChild { path, .. } if path == &demo_dir))
        .unwrap();
    let eff = st.handle_key(key(KeyCode::Char('i')), &guard);
    assert!(matches!(eff, TuiEffect::None));
    match &st.popup {
        Popup::Info(info) => {
            let relations = info.relations.as_ref().expect("path relations");
            assert_eq!(relations.references.len(), 1);
            assert!(relations.references[0].origin.ends_with("demo.desktop"));
        }
        other => panic!("expected Popup::Info, got {other:?}"),
    }

    st.handle_key(key(KeyCode::Esc), &guard);
    st.cursor = rows
        .iter()
        .position(|r| matches!(r, DisplayRow::FsChild { path, .. } if path == &link_bin))
        .unwrap();
    let link_eff = st.handle_key(key(KeyCode::Char('i')), &guard);
    assert!(matches!(link_eff, TuiEffect::InspectPathOwner(p) if p == link_bin));
}

#[test]
fn f_activates_search_filters_files_and_apps_and_esc_clears_before_going_up() {
    use crate::scanner::{Artifact, ArtifactCategory};
    use crate::ui::tui::scanner_bg::AppFootprint;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());
    let root = paths.home.join("work");
    let mut st = TuiState::new(root.clone(), ViewTab::Files, true, paths.clone());
    st.fs_scanning = false;
    st.fs_tree = Some(sample_tree(&root));

    // Enter subdir 'sub' then trigger search via 'f'
    st.handle_key(key(KeyCode::Enter), &guard);
    assert_eq!(st.fs_trail, vec![root.join("sub")]);

    st.search_cursor_on = false;
    st.handle_key(key(KeyCode::Char('f')), &guard);
    assert!(st.filter_active);
    assert!(st.search_cursor_on);

    st.handle_key(
        KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL),
        &guard,
    );
    assert!(st.filter_query.is_empty());

    st.search_cursor_on = false;
    for ch in "inny".chars() {
        st.handle_key(key(KeyCode::Char(ch)), &guard);
    }
    assert!(st.search_cursor_on);
    assert_eq!(st.filter_query, "inny");
    assert_eq!(st.visible_row_count(), 1); // only Parent row

    st.handle_key(key(KeyCode::Backspace), &guard);
    st.handle_key(key(KeyCode::Char('e')), &guard);
    st.handle_key(key(KeyCode::Char('r')), &guard);
    assert_eq!(st.filter_query, "inner");
    assert_eq!(st.visible_row_count(), 2); // Parent + inner.bin

    // Enter commits search while staying filtered; first Esc clears search without leaving subdir
    st.handle_key(key(KeyCode::Enter), &guard);
    assert!(!st.filter_active);
    assert_eq!(st.filter_query, "inner");
    st.handle_key(key(KeyCode::Esc), &guard);
    assert!(st.filter_query.is_empty());
    assert_eq!(st.fs_trail, vec![root.join("sub")]);

    // Second Esc goes up to parent now that search query is clear
    st.handle_key(key(KeyCode::Esc), &guard);
    assert!(st.fs_trail.is_empty());

    // Switching to Apps: 'f' / '/' searches by app name, manager, or is_orphan flag and filters artifacts inside app
    st.active_tab = ViewTab::Apps;
    st.apps_scanning = false;
    st.apps_loaded = true;
    st.apps = vec![
        AppFootprint {
            name: "discord".into(),
            manager: "flatpak".into(),
            is_orphan: false,
            packages: vec![],
            artifacts: vec![
                Artifact {
                    category: ArtifactCategory::Config,
                    path: paths.config_dir.join("discord"),
                    size_bytes: 50,
                    reason: "cfg".into(),
                },
                Artifact {
                    category: ArtifactCategory::Cache,
                    path: paths.cache_dir.join("discord"),
                    size_bytes: 50,
                    reason: "cache".into(),
                },
            ],
            pkg_bytes: 0,
            residual_bytes: 100,
            total_bytes: 100,
        },
        AppFootprint {
            name: "ghost-app".into(),
            manager: "apt".into(),
            is_orphan: true,
            packages: vec![],
            artifacts: vec![],
            pkg_bytes: 0,
            residual_bytes: 50,
            total_bytes: 50,
        },
    ];

    st.handle_key(key(KeyCode::Char('f')), &guard);
    for ch in "flat".chars() {
        st.handle_key(key(KeyCode::Char(ch)), &guard);
    }
    assert_eq!(st.visible_row_count(), 1);
    assert!(matches!(
        &st.visible_rows()[0],
        DisplayRow::App { name, .. } if name == "discord"
    ));

    // '/' alias activates search and 'orphan' matches is_orphan=true regardless of manager label,
    // while single-letter queries like 'n' do not accidentally match unrelated orphans
    st.handle_key(key(KeyCode::Esc), &guard);
    st.handle_key(key(KeyCode::Char('/')), &guard);
    assert!(st.filter_active);
    st.handle_key(key(KeyCode::Char('n')), &guard);
    assert_eq!(st.visible_row_count(), 0);
    st.handle_key(key(KeyCode::Backspace), &guard);
    for ch in "orphan".chars() {
        st.handle_key(key(KeyCode::Char(ch)), &guard);
    }
    assert_eq!(st.visible_row_count(), 1);
    assert!(matches!(
        &st.visible_rows()[0],
        DisplayRow::App { name, .. } if name == "ghost-app"
    ));

    // Inside Apps / discord, 'f' filters AppArtifact paths
    st.handle_key(key(KeyCode::Esc), &guard);
    st.handle_key(key(KeyCode::Enter), &guard);
    assert_eq!(st.selected_app_name.as_deref(), Some("discord"));
    st.handle_key(key(KeyCode::Char('f')), &guard);
    for ch in "cache".chars() {
        st.handle_key(key(KeyCode::Char(ch)), &guard);
    }
    assert_eq!(st.visible_row_count(), 2); // Parent + cache artifact
    assert!(matches!(
        &st.visible_rows()[1],
        DisplayRow::AppArtifact {
            category: ArtifactCategory::Cache,
            ..
        }
    ));

    // Opening Info ('i') on an orphan App row populates external generator/extension relations
    let noctalia_dir = st.paths.config_dir.join("noctalia");
    std::fs::create_dir_all(&noctalia_dir).unwrap();
    std::fs::write(
        noctalia_dir.join("settings.json"),
        r#"{"templates":{"spicetify":true}}"#,
    )
    .unwrap();
    st.selected_app_name = None;
    st.filter_active = false;
    st.filter_query.clear();
    st.apps = vec![AppFootprint {
        name: "spicetify".into(),
        manager: "orphan:Noctalia".into(),
        is_orphan: true,
        packages: vec![],
        artifacts: vec![],
        pkg_bytes: 0,
        residual_bytes: 64,
        total_bytes: 64,
    }];
    st.cursor = 0;
    st.handle_key(key(KeyCode::Char('i')), &guard);
    match &st.popup {
        Popup::Info(info) => {
            let rels = info.relations.as_ref().expect("app info relations");
            assert!(rels.references.iter().any(|r| {
                r.source == crate::scanner::reverse::ReferenceSource::Generator
                    && r.origin.ends_with("settings.json")
            }));
        }
        other => panic!("expected Popup::Info on App row, got {other:?}"),
    }
}
