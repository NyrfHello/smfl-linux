use super::super::*;
use crate::config::ThemeName;
use crate::paths::SystemPaths;
use crate::scanner::references::ConfigReference;
use crate::ui::tui::model::{Popup, ViewTab};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tempfile::TempDir;

#[test]
fn apps_list_aligns_long_install_tags_and_unbolds_path_count() {
    use crate::scanner::{Artifact, ArtifactCategory};
    use crate::ui::tui::scanner_bg::AppFootprint;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let mut st = TuiState::new(paths.home.clone(), ViewTab::Apps, true, paths.clone());
    st.apps_scanning = false;
    let steam_art = Artifact {
        category: ArtifactCategory::Data,
        path: paths.home.join(".steam"),
        size_bytes: 4096,
        reason: "data".into(),
    };
    let wd_data = Artifact {
        category: ArtifactCategory::Data,
        path: paths.home.join(".local/share/waydroid"),
        size_bytes: 1024,
        reason: "data".into(),
    };
    let wd_cfg = Artifact {
        category: ArtifactCategory::Config,
        path: paths.home.join(".config/waydroid"),
        size_bytes: 1024,
        reason: "cfg".into(),
    };
    st.apps = vec![
        AppFootprint {
            name: "Steam".into(),
            manager: "native".into(),
            is_orphan: false,
            packages: vec![],
            artifacts: vec![steam_art],
            pkg_bytes: 0,
            residual_bytes: 4096,
            total_bytes: 4096,
        },
        AppFootprint {
            name: "waydroid".into(),
            manager: "pacman,standalone".into(),
            is_orphan: false,
            packages: vec![],
            artifacts: vec![wd_data, wd_cfg],
            pkg_bytes: 0,
            residual_bytes: 2048,
            total_bytes: 2048,
        },
    ];

    let backend = TestBackend::new(100, 12);
    let mut term = Terminal::new(backend).unwrap();
    let pal = Palette::new(ThemeName::Retro);
    let mut ls = ListState::default();
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let buf = term.backend().buffer();

    // Main list starts at row 3 (rows: 0=header, 1=breadcrumb, 2=top border)
    let row0: String = (0..100).map(|x| buf[(x, 3)].symbol()).collect();
    let row1: String = (0..100).map(|x| buf[(x, 4)].symbol()).collect();

    assert!(row0.contains("  [native]"));
    assert!(row1.contains("  [pacman,standalone]  waydroid (2 path(s))"));
    let steam_x = row0.find("Steam").expect("Steam column") as u16;
    let waydroid_x = row1.find("waydroid").expect("waydroid column") as u16;
    assert_eq!(steam_x, waydroid_x);

    let count_x = row1.find("(2 path(s))").expect("path count on row1") as u16;
    assert!(buf[(waydroid_x, 4)].modifier.contains(Modifier::BOLD));
    assert!(!buf[(count_x, 4)].modifier.contains(Modifier::BOLD));
}

#[test]
fn renders_info_popup_with_owners_and_references() {
    use crate::pkgmanager::PathOwner;
    use crate::scanner::reverse::{PathReference, PathRelations, ReferenceSource};
    use crate::ui::tui::model::ItemInfo;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let mut st = TuiState::new(paths.home.clone(), ViewTab::Files, true, paths.clone());
    st.fs_scanning = false;
    st.popup = Popup::Info(ItemInfo {
        title: "mytool".into(),
        path: "~/.local/bin/mytool".into(),
        apparent_size: 4096,
        disk_usage: 4096,
        item_count: 1,
        mtime_secs: 0,
        kind: "Regular File".into(),
        safelist_status: "Deletable (with confirmation)".into(),
        relations: Some(PathRelations {
            owners: vec![PathOwner {
                manager: "pacman",
                package: "mytool-bin".into(),
                via_path: Some("/usr/bin/mytool".into()),
            }],
            references: vec![
                PathReference {
                    source: ReferenceSource::Desktop,
                    origin: paths.data_dir.join("applications/mytool.desktop"),
                    detail: "Exec=".into(),
                },
                PathReference {
                    source: ReferenceSource::SystemdUser,
                    origin: paths.config_dir.join("systemd/user/mytool.service"),
                    detail: "ExecStart=".into(),
                },
                PathReference {
                    source: ReferenceSource::Dotfile,
                    origin: paths.config_dir.join("fish/config.fish"),
                    detail: "line 12: fish_add_path ~/.local/bin".into(),
                },
            ],
        }),
    });

    let backend = TestBackend::new(100, 26);
    let mut term = Terminal::new(backend).unwrap();
    let pal = Palette::new(ThemeName::Retro);
    let mut ls = ListState::default();
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let out = format!("{:?}", term.backend().buffer());
    assert!(out.contains("Package owner:"));
    assert!(out.contains("pacman: mytool-bin"));
    assert!(out.contains("Referenced by:"));
    assert!(out.contains("[.desktop]"));
    assert!(out.contains("mytool.desktop"));
    assert!(out.contains("[systemd]"));
    assert!(out.contains("mytool.service"));
    assert!(out.contains("[dotfile]"));
    assert!(out.contains("Press Esc or i to close"));

    // Verify small terminal (height <= 14) never panics in clamp
    let tiny_backend = TestBackend::new(40, 12);
    let mut tiny_term = Terminal::new(tiny_backend).unwrap();
    tiny_term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
}

#[test]
fn renders_indexing_hint_flat_badge_batch_purge_deps_mimeapps_and_wrapped_notice() {
    use crate::pkgmanager::InstalledPackage;
    use crate::scanner::{Artifact, ArtifactCategory};
    use crate::ui::tui::scanner_bg::AppFootprint;
    use std::path::PathBuf;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let mut st = TuiState::new(PathBuf::from("/"), ViewTab::Apps, true, paths.clone());
    st.fs_scanning = true;
    st.apps_scanning = false;
    st.apps_loaded = true;
    let alpha = AppFootprint {
        name: "alpha".into(),
        manager: "pacman".into(),
        is_orphan: false,
        packages: vec![InstalledPackage {
            manager: "pacman",
            canonical_id: "alpha".into(),
            display_name: "Alpha".into(),
            extra_identifiers: vec![],
            uninstall_cmd: vec![],
            standalone_paths: vec![],
            installed_size_bytes: 1024,
        }],
        artifacts: vec![Artifact {
            category: ArtifactCategory::Config,
            path: paths.config_dir.join("alpha"),
            size_bytes: 512,
            reason: "cfg".into(),
        }],
        pkg_bytes: 1024,
        residual_bytes: 512,
        total_bytes: 1536,
    };
    st.apps = vec![alpha.clone()];
    st.marked_apps.insert("alpha".into());

    let pal = Palette::new(ThemeName::Retro);
    let mut ls = ListState::default();
    let backend = TestBackend::new(100, 28);
    let mut term = Terminal::new(backend).unwrap();

    // Apps tab shows `| Indexing /...` while FS root scan runs in background and '*' mark at row start
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let out = format!("{:?}", term.backend().buffer());
    assert!(out.contains("| Indexing /..."));
    assert!(out.contains("*    1.5 KB"));
    assert!(out.contains("alpha"));

    // ConfirmPurgeApp renders Required By, removal_preview, active writer warning, and mimeapps toggle
    st.popup = Popup::ConfirmPurgeApp {
        app: alpha.clone(),
        confirm_yes: false,
        purge_native: true,
        running_procs: vec![],
        stop_running: false,
        references: vec![
            ConfigReference {
                path: paths.config_dir.join("mimeapps.list"),
                line_number: 2,
                line_preview: "text/plain=alpha.desktop".into(),
                is_mimeapps: true,
                kind: crate::scanner::references::ConfigRefKind::MimeApps,
            },
            ConfigReference {
                path: paths.config_dir.join("noctalia/settings.json"),
                line_number: 8,
                line_preview: "[Noctalia] \"alpha\": true".into(),
                is_mimeapps: false,
                kind: crate::scanner::references::ConfigRefKind::Generator,
            },
        ],
        required_by: vec!["desktop-meta".into()],
        removal_preview: vec!["alpha (1.0 KiB)".into()],
        clean_mimeapps: true,
        scroll: 0,
    };
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let out = format!("{:?}", term.backend().buffer());
    assert!(out.contains("Required By: desktop-meta"));
    assert!(out.contains("Pkg removal preview: alpha"));
    assert!(out.contains("Clean mimeapps.list handlers (1): ON"));
    assert!(out.contains("WARNING External writer(s) (1)"));
    assert!(out.contains("noctalia/settings.json:8"));

    // Standard 80x24 ConfirmPurgeApp keeps `[ No ]` & `[ Yes ... ]` pinned and visible even with many warnings
    st.popup = Popup::ConfirmPurgeApp {
        app: alpha.clone(),
        confirm_yes: false,
        purge_native: true,
        running_procs: vec![crate::process::RunningProcess {
            pid: 4242,
            comm: "alpha".into(),
            cmdline: "/usr/bin/alpha --tray".into(),
        }],
        stop_running: true,
        references: vec![
            ConfigReference {
                path: paths.config_dir.join("mimeapps.list"),
                line_number: 2,
                line_preview: "text/plain=alpha.desktop".into(),
                is_mimeapps: true,
                kind: crate::scanner::references::ConfigRefKind::MimeApps,
            },
            ConfigReference {
                path: paths.config_dir.join("noctalia/settings.json"),
                line_number: 8,
                line_preview: "[Noctalia] \"alpha\": true".into(),
                is_mimeapps: false,
                kind: crate::scanner::references::ConfigRefKind::Generator,
            },
            ConfigReference {
                path: paths.home.join(".vscode-oss/extensions/x/package.json"),
                line_number: 1,
                line_preview: "VSCodium extension".into(),
                is_mimeapps: false,
                kind: crate::scanner::references::ConfigRefKind::HostExtension,
            },
            ConfigReference {
                path: paths.config_dir.join("waybar/config.jsonc"),
                line_number: 3,
                line_preview: "alpha".into(),
                is_mimeapps: false,
                kind: crate::scanner::references::ConfigRefKind::Generator,
            },
        ],
        required_by: vec!["desktop-meta".into()],
        removal_preview: vec!["alpha (1.0 KiB)".into()],
        clean_mimeapps: true,
        scroll: 0,
    };
    let mut term_80 = Terminal::new(TestBackend::new(80, 24)).unwrap();
    term_80.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let out_80 = format!("{:?}", term_80.backend().buffer());
    assert!(out_80.contains("[ No ]") && out_80.contains("[ Yes, Uninstall & Purge ]"));

    // Orphan rows with long host attribution truncate within 36 cols without breaking name alignment
    st.popup = Popup::None;
    st.apps.push(AppFootprint {
        name: "spicetify".into(),
        manager: "orphan:DankMaterialShell,Home Manager".into(),
        is_orphan: true,
        packages: vec![],
        artifacts: vec![],
        pkg_bytes: 0,
        residual_bytes: 512,
        total_bytes: 512,
    });
    term_80.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let list_out = format!("{:?}", term_80.backend().buffer());
    assert!(list_out.contains("[ORPHAN:DankMaterialShell"));
    assert!(list_out.contains("spicetify"));

    // ConfirmPurgeBatch + 10-item Settings ('Deep scan') + wrapped long single-line Notice
    st.popup = Popup::ConfirmPurgeBatch {
        apps: vec![alpha],
        confirm_yes: false,
        purge_native: true,
        running_procs: vec![],
        stop_running: false,
        references: vec![],
        required_by: vec!["batch-meta".into()],
        removal_preview: vec![],
        clean_mimeapps: false,
        scroll: 0,
    };
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let out = format!("{:?}", term.backend().buffer());
    assert!(out.contains("Batch Purge 1 Applications"));
    assert!(out.contains("Required By: batch-meta"));

    st.popup = Popup::Settings { cursor: 10 };
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let out = format!("{:?}", term.backend().buffer());
    assert!(out.contains("Startup update check"));

    st.popup = Popup::Settings { cursor: 9 };
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let out = format!("{:?}", term.backend().buffer());
    assert!(out.contains("Deep home dotfile scan"));

    st.popup = Popup::Notice {
        title: "Notice".into(),
        message: "First sentence of long notice continues well past eighty columns so wrapped_popup_rect must expand height cleanly TAIL_MARKER".into(),
        is_error: false,
    };
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let out = format!("{:?}", term.backend().buffer());
    assert!(out.contains("TAIL_MARKER"));

    // Files tab with deep find badge [deep] when active, and clean [f] when flat
    st.popup = Popup::None;
    st.active_tab = ViewTab::Files;
    st.fs_scanning = false;
    st.filter_active = true;
    st.filter_deep = false;
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let flat_out = format!("{:?}", term.backend().buffer());
    assert!(!flat_out.contains("[flat]") && !flat_out.contains("[deep]"));
    st.filter_deep = true;
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let deep_out = format!("{:?}", term.backend().buffer());
    assert!(deep_out.contains("[deep]"));
}

#[test]
fn header_excludes_tool_screens_footer_shows_ctrl_shortcuts_and_help_fits_80x24() {
    use crate::ui::tui::model::ToolScreen;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let mut st = TuiState::new(paths.home.clone(), ViewTab::Files, true, paths);
    st.fs_scanning = false;
    let pal = Palette::new(ThemeName::Retro);
    let mut ls = ListState::default();

    // Check header vs footer isolation at 100x28
    let backend = TestBackend::new(100, 28);
    let mut term = Terminal::new(backend).unwrap();
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let buf = term.backend().buffer();
    let row0: String = (0..100).map(|x| buf[(x, 0)].symbol()).collect();
    let footer: String = (24..28)
        .flat_map(|y| (0..100).map(move |x| (x, y)))
        .map(|(x, y)| buf[(x, y)].symbol())
        .collect();
    assert!(row0.contains("Apps") && row0.contains("[Files]"));
    assert!(
        !row0.contains("Health") && !row0.contains("Restore") && !row0.contains("Trash"),
        "header must stay limited to Apps/Files: {row0}"
    );
    assert!(
        footer.contains("[^h] Health")
            && footer.contains("[^r] Restore")
            && footer.contains("[^t] Trash")
            && footer.contains("[x] Trash"),
        "footer missing shortcuts: {footer}"
    );

    // When inside a ToolScreen on 80x24, header dims both tabs (no brackets) and omits tool names
    st.active_screen = Some(ToolScreen::Health);
    let small = TestBackend::new(80, 24);
    let mut small_term = Terminal::new(small).unwrap();
    small_term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let sbuf = small_term.backend().buffer();
    let srow0: String = (0..80).map(|x| sbuf[(x, 0)].symbol()).collect();
    assert!(!srow0.contains("[Apps]") && !srow0.contains("[Files]"));
    assert!(!srow0.contains("Health") && !srow0.contains("Restore"));

    // Help modal renders new keybinds AND fits cleanly at 80x24
    st.active_screen = None;
    st.popup = Popup::Help;
    small_term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let help_out = format!("{:?}", small_term.backend().buffer());
    assert!(help_out.contains("Find / Search list"));
    assert!(help_out.contains("Move to Trash"));
    assert!(help_out.contains("^h"));
    assert!(help_out.contains("^r"));
    assert!(help_out.contains("^t"));
    assert!(help_out.contains("Press Esc, Enter, q, or ? to close"));
    assert!(help_out.contains("Check for update"));
}

#[test]
fn renders_aur_and_usr_local_sudo_notice_long_manager_tags_and_narrow_status_breadcrumb() {
    use crate::pkgmanager::InstalledPackage;
    use crate::scanner::{Artifact, ArtifactCategory};
    use crate::ui::tui::scanner_bg::AppFootprint;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let mut st = TuiState::new(paths.home.clone(), ViewTab::Apps, true, paths.clone());
    st.apps_scanning = false;
    st.status_msg = "Operation finished cleanly with lots of context".into();
    let aur_app = AppFootprint {
        name: "aur-helper".into(),
        manager: "pacman,flatpak,standalone".into(),
        is_orphan: false,
        packages: vec![InstalledPackage {
            manager: "aur",
            canonical_id: "aur-helper".into(),
            display_name: "aur-helper".into(),
            extra_identifiers: vec![],
            uninstall_cmd: vec![],
            standalone_paths: vec![paths.system_local_bin.join("aur-helper")],
            installed_size_bytes: 512,
        }],
        artifacts: vec![Artifact {
            category: ArtifactCategory::System,
            path: paths.system_usr_share.join("aur-helper"),
            size_bytes: 256,
            reason: "share".into(),
        }],
        pkg_bytes: 512,
        residual_bytes: 256,
        total_bytes: 768,
    };
    let native = AppFootprint {
        name: "plain-app".into(),
        manager: "pacman".into(),
        is_orphan: false,
        packages: vec![],
        artifacts: vec![],
        pkg_bytes: 0,
        residual_bytes: 0,
        total_bytes: 0,
    };
    st.apps = vec![native, aur_app.clone()];

    // 1. Long multi-manager tags stay aligned and narrow 60-col breadcrumb stays non-panicking
    let pal = Palette::new(ThemeName::Plain);
    let mut ls = ListState::default();
    let mut term = Terminal::new(TestBackend::new(60, 12)).unwrap();
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let buf = term.backend().buffer();
    let row0: String = (0..60).map(|x| buf[(x, 3)].symbol()).collect();
    let row1: String = (0..60).map(|x| buf[(x, 4)].symbol()).collect();
    assert_eq!(row0.find("plain-app"), row1.find("aur-helper"));

    // 2. ConfirmPurgeApp shows sudo notice for aur package / /usr/share / /usr/local artifacts
    st.popup = Popup::ConfirmPurgeApp {
        app: aur_app,
        confirm_yes: false,
        purge_native: true,
        running_procs: vec![],
        stop_running: false,
        references: vec![],
        required_by: vec![],
        removal_preview: vec![],
        clean_mimeapps: false,
        scroll: 0,
    };
    let mut wide_term = Terminal::new(TestBackend::new(90, 24)).unwrap();
    wide_term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let modal = format!("{:?}", wide_term.backend().buffer());
    assert!(modal.contains("Uses sudo"));
}

#[test]
fn renders_update_available_modal_with_dynamic_width_buttons_and_changelog_note() {
    use crate::ui::tui::model::UpdateChoice;
    use crate::update::UpdateInfo;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let mut st = TuiState::new(paths.home.clone(), ViewTab::Apps, true, paths);
    st.apps_scanning = false;

    let info = UpdateInfo {
        new_version: "0.9.0".into(),
        installed_version: "0.2.24".into(),
        download_url: "https://example.invalid/smfl-linux-x86_64.tar.gz".into(),
        asset_size_bytes: Some(1_468_006),
        sha256_url: None,
    };

    // Passive header badge displays full text on wide screens and compact `[U]` without clipping at 80 cols
    st.pending_update = Some(info.clone());
    let pal = Palette::new(ThemeName::Retro);
    let mut ls = ListState::default();
    let mut term = Terminal::new(TestBackend::new(100, 24)).unwrap();
    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let header_row: String = (0..100)
        .map(|x| term.backend().buffer()[(x, 0)].symbol())
        .collect();
    assert!(header_row.contains("Update v0.9.0 [U]"));

    // Standard 80x24 header fits compact `| [U]` badge even with longer sort label and active scan
    st.sort_field = crate::ui::tui::model::SortField::Items;
    st.size_mode = crate::ui::tui::model::SizeMode::Apparent;
    st.auto_backup = false;
    st.fs_scanning = true;
    let mut header_80 = Terminal::new(TestBackend::new(80, 24)).unwrap();
    header_80.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let row_80: String = (0..80)
        .map(|x| header_80.backend().buffer()[(x, 0)].symbol())
        .collect();
    assert!(row_80.contains("| [U]"), "80-col header clipped: {row_80}");

    // Wide 115x24 header fits both `| Indexing /...` and `| Update v0.9.0 [U]`
    let mut header_115 = Terminal::new(TestBackend::new(115, 24)).unwrap();
    header_115.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let row_115: String = (0..115)
        .map(|x| header_115.backend().buffer()[(x, 0)].symbol())
        .collect();
    assert!(
        row_115.contains("| Indexing /...") && row_115.contains("Update v0.9.0 [U]"),
        "115-col header missing badge/index note: {row_115}"
    );
    st.fs_scanning = false;

    st.popup = Popup::UpdateAvailable {
        info,
        choice: UpdateChoice::Yes,
        note: Some(
            "Changelog: https://github.com/NyrfHello/smfl-linux/blob/main/CHANGELOG.md".into(),
        ),
    };

    term.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let out = format!("{:?}", term.backend().buffer());
    assert!(out.contains("Update Available"));
    assert!(out.contains("smfl v0.9.0 is out (installed: v0.2.24)"));
    assert!(out.contains("Update size: 1.4 MiB"));
    assert!(out.contains("[ Yes ]"));
    assert!(out.contains("[ Later ]"));
    assert!(out.contains("[ Skip ]"));
    assert!(out.contains("Press [c] to view changelog"));
    assert!(out.contains("[s] skip version"));
    assert!(out.contains("Esc later"));
    assert!(out.contains("CHANGELOG.md"));

    // Narrow 52x20 and extreme 36x14 terminals render without panic or clipping buttons
    let mut narrow = Terminal::new(TestBackend::new(52, 20)).unwrap();
    narrow.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let mut tiny = Terminal::new(TestBackend::new(36, 14)).unwrap();
    tiny.draw(|f| draw(f, &st, &mut ls, &pal)).unwrap();
    let tiny_out = format!("{:?}", tiny.backend().buffer());
    assert!(
        tiny_out.contains("[ Yes ]")
            && tiny_out.contains("[ Later ]")
            && tiny_out.contains("[ Skip ]")
    );
}
