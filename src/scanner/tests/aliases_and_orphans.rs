use super::*;
use std::os::unix::fs::symlink;
use tempfile::TempDir;

#[test]
fn review_fixes_dead_multi_sh_wrapper_symlinked_nix_dir_and_systemd_purge_continuation() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let cfg = Config::default();
    let guard = SafetyGuard::new(&paths, &cfg);

    // 1. Dead multi-command `sh -c "cd ... && ./deadbin"` MUST be flagged broken & NOT protect orphan
    std::fs::create_dir_all(paths.config_dir.join("deadwrap")).unwrap();
    std::fs::create_dir_all(paths.data_dir.join("applications")).unwrap();
    std::fs::write(
        paths.data_dir.join("applications/deadwrap.desktop"),
        format!(
            "[Desktop Entry]\nName=DeadWrap\nPath={}\nExec=sh -c \"cd {} && ./missing-wrap-bin\"\n",
            paths.system_opt.display(),
            paths.system_opt.display(),
        ),
    )
    .unwrap();

    // 2. Symlinked ~/.nix-profile/share/applications dir (common on NixOS/Home Manager)
    let real_nix_apps = dir.path().join("nix_store_apps");
    std::fs::create_dir_all(&real_nix_apps).unwrap();
    std::fs::write(
        real_nix_apps.join("hm-tool.desktop"),
        "[Desktop Entry]\nName=HmTool\nExec=sh\n",
    )
    .unwrap();
    std::fs::create_dir_all(paths.home.join(".nix-profile/share")).unwrap();
    symlink(
        &real_nix_apps,
        paths.home.join(".nix-profile/share/applications"),
    )
    .unwrap();
    let known = desktop::collect_known_desktop_ids(&paths);
    assert!(
        known.contains("hm-tool.desktop"),
        "symlinked nix profile applications dir should be indexed: {known:?}"
    );

    // 3. SystemdIndex::build parses multiline ExecStart=\ continuations during purge residual scans
    std::fs::create_dir_all(paths.config_dir.join("systemd/user")).unwrap();
    let ml_unit = paths.config_dir.join("systemd/user/ml-purge.service");
    std::fs::write(
        &ml_unit,
        "[Service]\nExecStart=/usr/bin/env \\\n  FOO=1 \\\n  /usr/bin/mywrappeddaemon --fg\n",
    )
    .unwrap();
    let q = ScanQuery::from_packages("mywrappeddaemon", &[]);
    let ml_res = scan_package_residuals(&q, &paths, &cfg, &guard, false).unwrap();
    assert!(
        ml_res.artifacts.iter().any(|a| a.path == ml_unit),
        "multiline systemd unit must match purge query: {:?}",
        ml_res.artifacts
    );

    let health = scan_system_health(&paths, &cfg, &guard, &EmptyRunner, false).unwrap();
    assert!(
        health
            .broken_desktops
            .iter()
            .any(|a| a.path.ends_with("deadwrap.desktop")),
        "dead multi-statement sh -c wrapper must be flagged broken: {:?}",
        health.broken_desktops
    );
    assert!(
        health
            .orphan_residuals
            .iter()
            .any(|a| a.path.ends_with("deadwrap")),
        "dead multi-statement sh -c wrapper must NOT shield XDG orphan: {:?}",
        health.orphan_residuals
    );
}

#[test]
fn active_configs_from_aliases_tool_bins_companion_suffixes_and_infra_are_never_orphans() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let cfg = Config::default();
    let guard = SafetyGuard::new(&paths, &cfg);

    // Simulated active host apps/bins outside /usr/bin:
    // ~/.local/bin/agy, ~/.local/bin/horizon-launcher, /opt/lampp/bin/mysql, ~/.local/share/nvim/mason/bin/intelephense
    let local_bin = paths.home.join(".local/bin");
    let lampp_bin = paths.system_opt.join("lampp/bin");
    let mason_bin = paths.data_dir.join("nvim/mason/bin");
    std::fs::create_dir_all(&local_bin).unwrap();
    std::fs::create_dir_all(&lampp_bin).unwrap();
    std::fs::create_dir_all(&mason_bin).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        let exec_mode = std::fs::Permissions::from_mode(0o755);
        for bin_path in [
            local_bin.join("agy"),
            local_bin.join("horizon-launcher"),
            lampp_bin.join("mysql"),
            mason_bin.join("intelephense"),
        ] {
            std::fs::write(&bin_path, b"#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&bin_path, exec_mode.clone()).unwrap();
        }
    }

    // Active XDG configs/data/caches that previously had false orphan reports
    for rel_cfg in [
        "BraveSoftware",
        "unity3d",
        "unity-hub",
        "mozc",
        "qalculate",
        "cachyos",
        "antigravity",
        "qtvirtualkeyboard",
        "horizon-launcher-location",
        "intelephense",
    ] {
        std::fs::create_dir_all(paths.config_dir.join(rel_cfg)).unwrap();
    }
    for rel_data in [
        "mysqldb",
        "shelly-icons",
        "sounds",
        "color-schemes",
        "remoteview",
    ] {
        std::fs::create_dir_all(paths.data_dir.join(rel_data)).unwrap();
    }
    for rel_cache in [
        "BraveSoftware",
        "cachyos-km",
        "QtProject",
        "debuginfod_client",
        "typescript",
    ] {
        std::fs::create_dir_all(paths.cache_dir.join(rel_cache)).unwrap();
    }

    // Genuine orphans (uninstalled apps + companion dirs whose parent app is uninstalled)
    for gen_orphan in ["spicetify", "spicetify-themes", "ghostapp"] {
        std::fs::create_dir_all(paths.config_dir.join(gen_orphan)).unwrap();
    }

    struct HostPkgRunner;
    impl CommandRunner for HostPkgRunner {
        fn is_available(&self, program: &str) -> bool {
            program == "pacman"
        }
        fn run(&self, program: &str, args: &[&str]) -> Result<CommandOutput> {
            match (program, args) {
                ("pacman", ["-Qq"]) => Ok(CommandOutput {
                    status_code: 0,
                    stdout: [
                        "brave-origin-bin",
                        "unityhub",
                        "fcitx5-mozc",
                        "libqalculate",
                        "cachyos-hello",
                        "cachyos-kernel-manager",
                        "qt6-virtualkeyboard",
                        "qt6-base",
                        "shelly",
                        "neovim",
                    ]
                    .join("\n"),
                    stderr: String::new(),
                }),
                _ => Ok(CommandOutput {
                    status_code: 1,
                    stdout: String::new(),
                    stderr: String::new(),
                }),
            }
        }
    }

    let health = scan_system_health(&paths, &cfg, &guard, &HostPkgRunner, false).unwrap();
    let orphan_names: Vec<String> = health
        .orphan_residuals
        .iter()
        .filter_map(|a| a.path.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();

    for expected_protected in [
        "BraveSoftware",
        "unity3d",
        "unity-hub",
        "mozc",
        "qalculate",
        "cachyos",
        "antigravity",
        "qtvirtualkeyboard",
        "horizon-launcher-location",
        "intelephense",
        "mysqldb",
        "shelly-icons",
        "sounds",
        "color-schemes",
        "remoteview",
        "cachyos-km",
        "QtProject",
        "debuginfod_client",
        "typescript",
    ] {
        assert!(
            !orphan_names.iter().any(|n| n == expected_protected),
            "active dir '{expected_protected}' must NOT be flagged as orphan; orphans={orphan_names:?}"
        );
    }

    for expected_orphan in ["spicetify", "spicetify-themes", "ghostapp"] {
        assert!(
            orphan_names.iter().any(|n| n == expected_orphan),
            "genuine leftover '{expected_orphan}' SHOULD be flagged as orphan; orphans={orphan_names:?}"
        );
    }
}

#[test]
fn spaced_xdg_dirs_and_runtime_prefixed_packages_match_queries_and_suppress_false_orphans() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let cfg = Config::default();
    let guard = SafetyGuard::new(&paths, &cfg);

    for rel in [
        "Sublime Text",
        "Prism Launcher",
        "yt-dlp",
        "TelegramDesktop",
        "Ghost App",
    ] {
        std::fs::create_dir_all(paths.config_dir.join(rel)).unwrap();
    }

    let local_bin = paths.home.join(".local/bin");
    std::fs::create_dir_all(&local_bin).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        let bin_path = local_bin.join("prismlauncher");
        std::fs::write(&bin_path, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&bin_path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    struct StructuralPkgRunner;
    impl CommandRunner for StructuralPkgRunner {
        fn is_available(&self, program: &str) -> bool {
            program == "pacman"
        }
        fn run(&self, program: &str, args: &[&str]) -> crate::error::Result<CommandOutput> {
            if matches!((program, args), ("pacman", ["-Qq"])) {
                return Ok(CommandOutput {
                    status_code: 0,
                    stdout: "sublime-text\npython-yt-dlp\ntelegram-desktop\n".into(),
                    stderr: String::new(),
                });
            }
            Ok(CommandOutput {
                status_code: 1,
                stdout: String::new(),
                stderr: String::new(),
            })
        }
    }

    let health = scan_system_health(&paths, &cfg, &guard, &StructuralPkgRunner, false).unwrap();
    let orphan_names: Vec<String> = health
        .orphan_residuals
        .iter()
        .filter_map(|a| a.path.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();

    for expected_active in [
        "Sublime Text",
        "Prism Launcher",
        "yt-dlp",
        "TelegramDesktop",
    ] {
        assert!(
            !orphan_names.iter().any(|n| n == expected_active),
            "active dir '{expected_active}' must not be flagged orphan: {orphan_names:?}"
        );
    }
    assert!(orphan_names.iter().any(|n| n == "Ghost App"));

    assert!(ScanQuery::from_packages("prismlauncher", &[]).matches_name("Prism Launcher"));
    assert!(ScanQuery::from_packages("sublime-text", &[]).matches_name("Sublime Text"));
}

#[test]
fn orphan_scan_annotates_regenerated_and_extension_managed_residuals() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let cfg = Config::default();
    let guard = SafetyGuard::new(&paths, &cfg);

    std::fs::create_dir_all(paths.config_dir.join("noctalia")).unwrap();
    std::fs::write(
        paths.config_dir.join("noctalia/settings.json"),
        r#"{"templates":{"spicetify":true,"konsole":{"enabled":false}}}"#,
    )
    .unwrap();
    let gitlens_dir = paths
        .home
        .join(".vscode-oss/extensions/eamodio.gitlens-16.0.0");
    std::fs::create_dir_all(&gitlens_dir).unwrap();
    std::fs::write(
        gitlens_dir.join("package.json"),
        r#"{"name":"gitlens","displayName":"GitLens","publisher":"eamodio","description":"GitKraken CLI"}"#,
    )
    .unwrap();

    std::fs::create_dir_all(paths.config_dir.join("spicetify")).unwrap();
    std::fs::create_dir_all(paths.config_dir.join("konsole")).unwrap();
    std::fs::create_dir_all(paths.config_dir.join("GitKraken CLI")).unwrap();

    struct NoctaliaCodiumRunner;
    impl CommandRunner for NoctaliaCodiumRunner {
        fn is_available(&self, program: &str) -> bool {
            program == "pacman"
        }
        fn run(&self, program: &str, args: &[&str]) -> crate::error::Result<CommandOutput> {
            if matches!((program, args), ("pacman", ["-Qq"])) {
                return Ok(CommandOutput {
                    status_code: 0,
                    stdout: "noctalia-shell\nvscodium\n".into(),
                    stderr: String::new(),
                });
            }
            Ok(CommandOutput {
                status_code: 1,
                stdout: String::new(),
                stderr: String::new(),
            })
        }
    }

    let report = scan_system_health(&paths, &cfg, &guard, &NoctaliaCodiumRunner, true).unwrap();
    let spicetify = report
        .orphan_residuals
        .iter()
        .find(|a| a.path.ends_with("spicetify"))
        .expect("spicetify orphan");
    assert!(spicetify.reason.contains("Noctalia"));

    let konsole = report
        .orphan_residuals
        .iter()
        .find(|a| a.path.ends_with("konsole"))
        .expect("konsole orphan");
    assert_eq!(konsole.reason, "No matching installed package");

    let gitkraken = report
        .orphan_residuals
        .iter()
        .find(|a| a.path.ends_with("GitKraken CLI"))
        .expect("gitkraken orphan");
    assert!(gitkraken.reason.contains("VSCodium"));
    assert!(gitkraken.reason.contains("GitLens"));
}
