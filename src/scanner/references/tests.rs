use super::*;
use crate::safety::SafetyGuard;
use tempfile::TempDir;

#[test]
fn scans_mimeapps_shell_fish_and_hypr_without_false_positives_or_comments() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    std::fs::create_dir_all(paths.config_dir.join("fish/conf.d")).unwrap();
    std::fs::create_dir_all(paths.config_dir.join("hypr")).unwrap();

    std::fs::write(
        paths.config_dir.join("mimeapps.list"),
        "[Default Applications]\n# x-scheme-handler/discord=discord.desktop\nx-scheme-handler/discord=com.discordapp.Discord.desktop\ntext/plain=kate.desktop;discord.desktop;\n",
    )
    .unwrap();
    std::fs::write(
        paths.home.join(".bashrc"),
        "# export DISCORD_SKIP=1\nalias chat='discord --start-minimized'\nexport PATH=\"$HOME/notdiscordish:$PATH\"\n",
    )
    .unwrap();
    std::fs::write(
        paths.config_dir.join("fish/conf.d/apps.fish"),
        "abbr -a dc discord\n",
    )
    .unwrap();
    std::fs::write(
        paths.config_dir.join("hypr/bindings.conf"),
        "bind = $mainMod, D, exec, discord\n",
    )
    .unwrap();

    let query = ScanQuery::from_packages("discord", &[]);
    let refs = scan_config_references(&query, &paths);
    assert_eq!(refs.len(), 5);
    assert_eq!(refs.iter().filter(|r| r.is_mimeapps).count(), 2);
    assert!(
        refs.iter()
            .any(|r| r.path.ends_with(".bashrc") && r.line_number == 2)
    );
    assert!(refs.iter().any(|r| r.path.ends_with("apps.fish")));
    assert!(refs.iter().any(|r| r.path.ends_with("bindings.conf")));
}

#[test]
fn clean_mimeapps_preserves_other_handlers_and_skips_symlinks() {
    use crate::config::Config;

    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let guard = SafetyGuard::new(&paths, &Config::default());
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    let mimeapps = paths.config_dir.join("mimeapps.list");
    std::fs::write(
        &mimeapps,
        "[Default Applications]\nx-scheme-handler/discord=com.discordapp.Discord.desktop\nx-scheme-handler/discord-custom=other-browser.desktop\ntext/plain=kate.desktop;discord.desktop;\n",
    )
    .unwrap();

    let query = ScanQuery::from_packages("discord", &[]);
    let scanned = scan_config_references(&query, &paths);
    assert_eq!(scanned.iter().filter(|r| r.is_mimeapps).count(), 2);
    assert_eq!(scanned.iter().filter(|r| !r.is_mimeapps).count(), 1);

    let removed = clean_mimeapps_references(&mimeapps, &query, &guard).unwrap();
    assert_eq!(removed, 2);

    let updated = std::fs::read_to_string(&mimeapps).unwrap();
    assert_eq!(
        updated,
        "[Default Applications]\nx-scheme-handler/discord-custom=other-browser.desktop\ntext/plain=kate.desktop;\n"
    );

    let after_clean = scan_config_references(&query, &paths);
    assert_eq!(after_clean.iter().filter(|r| r.is_mimeapps).count(), 0);

    #[cfg(unix)]
    {
        let link = paths.config_dir.join("sym-mimeapps.list");
        std::os::unix::fs::symlink(&mimeapps, &link).unwrap();
        assert!(clean_mimeapps_references(&link, &query, &guard).is_err());

        // Symlinked fish/hypr configs, ~/.local/share/applications/mimeapps.list, and ';' INI comments
        let dotfiles_repo = dir.path().join("dotfiles");
        std::fs::create_dir_all(&dotfiles_repo).unwrap();
        std::fs::write(dotfiles_repo.join("real.fish"), "alias dc discord\n").unwrap();
        std::fs::write(dotfiles_repo.join("real.conf"), "exec-once = discord\n").unwrap();
        std::fs::create_dir_all(paths.config_dir.join("fish/conf.d")).unwrap();
        std::fs::create_dir_all(paths.config_dir.join("hypr")).unwrap();
        std::os::unix::fs::symlink(
            dotfiles_repo.join("real.fish"),
            paths.config_dir.join("fish/conf.d/linked.fish"),
        )
        .unwrap();
        std::os::unix::fs::symlink(
            dotfiles_repo.join("real.conf"),
            paths.config_dir.join("hypr/linked.conf"),
        )
        .unwrap();
        std::fs::create_dir_all(paths.data_dir.join("applications")).unwrap();
        let data_mime = paths.data_dir.join("applications/mimeapps.list");
        std::fs::write(
            &data_mime,
            "[Default Applications]\n; text/plain=discord.desktop;\ntext/html=discord.desktop;\n",
        )
        .unwrap();
        let refs = scan_config_references(&query, &paths);
        assert!(refs.iter().any(|r| r.path.ends_with("linked.fish")));
        assert!(refs.iter().any(|r| r.path.ends_with("linked.conf")));
        let data_mime_hits: Vec<_> = refs.iter().filter(|r| r.path == data_mime).collect();
        assert_eq!(data_mime_hits.len(), 1);
        assert_eq!(data_mime_hits[0].line_number, 3);
    }
}

#[test]
fn detects_active_generators_vscodium_extensions_and_fish_vars_with_disabled_and_self_filters() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());

    // Noctalia config: spicetify enabled, konsole disabled via enabled=false, waybar disabled via false
    let noctalia_dir = paths.config_dir.join("noctalia");
    std::fs::create_dir_all(&noctalia_dir).unwrap();
    std::fs::write(
        noctalia_dir.join("settings.json"),
        r#"{
  "templates": {
    "spicetify": true,
    "konsole": { "enabled": false },
    "waybar": false
  },
  "disabledTemplates": ["kitty"]
}"#,
    )
    .unwrap();
    std::fs::write(
        noctalia_dir.join("user-templates.toml"),
        "[templates.konsole]\nenabled = true\n# spicetify2 = true\n[templates.ghostty]\nenabled = false\n",
    )
    .unwrap();

    // Fish universal PATH variable (\x2e escaped dot)
    std::fs::create_dir_all(paths.config_dir.join("fish")).unwrap();
    std::fs::write(
        paths.config_dir.join("fish/fish_variables"),
        "# Fish vars\nSETUVAR fish_user_paths:/home/test/\\x2espicetify\n",
    )
    .unwrap();

    // VSCodium GitLens extension + globalStorage sidecar
    let gitlens_dir = paths
        .home
        .join(".vscode-oss/extensions/eamodio.gitlens-16.0.0");
    std::fs::create_dir_all(&gitlens_dir).unwrap();
    std::fs::write(
        gitlens_dir.join("package.json"),
        r#"{
  "name": "gitlens",
  "displayName": "%displayName%",
  "publisher": "eamodio",
  "description": "Supercharge Git via GitKraken integration",
  "contributes": { "configuration": { "properties": { "gitlens.gk.enabled": { "description": "Use GitKraken CLI" } } } }
}"#,
    )
    .unwrap();
    let gs_dir = paths
        .config_dir
        .join("VSCodium/User/globalStorage/eamodio.gitlens");
    std::fs::create_dir_all(&gs_dir).unwrap();
    std::fs::write(gs_dir.join("gk"), b"bin").unwrap();

    // 1. Spicetify detects Noctalia JSON + fish_variables (\x2e), not waybar/ghostty
    let spicetify_refs =
        scan_config_references(&ScanQuery::from_packages("spicetify", &[]), &paths);
    assert!(
        spicetify_refs
            .iter()
            .any(|r| r.kind == ConfigRefKind::Generator && r.path.ends_with("settings.json"))
    );
    assert!(
        spicetify_refs
            .iter()
            .any(|r| r.kind == ConfigRefKind::ShellOrWm && r.path.ends_with("fish_variables"))
    );

    // 2. Konsole matches active TOML block, ignores disabled JSON block
    let konsole_refs = scan_config_references(&ScanQuery::from_packages("konsole", &[]), &paths);
    assert!(
        konsole_refs
            .iter()
            .any(|r| r.kind == ConfigRefKind::Generator && r.path.ends_with("user-templates.toml"))
    );
    assert!(
        !konsole_refs
            .iter()
            .any(|r| r.path.ends_with("settings.json"))
    );

    // 3. Disabled JSON keys/blocks must not trigger warnings
    assert!(scan_config_references(&ScanQuery::from_packages("waybar", &[]), &paths).is_empty());
    assert!(scan_config_references(&ScanQuery::from_packages("kitty", &[]), &paths).is_empty());
    assert!(scan_config_references(&ScanQuery::from_packages("ghostty", &[]), &paths).is_empty());

    // 4. GitKraken CLI & `gk` short sidecar detect VSCodium GitLens without %displayName% placeholder
    let gk_cli_refs =
        scan_config_references(&ScanQuery::from_packages("GitKraken CLI", &[]), &paths);
    let ext_hit = gk_cli_refs
        .iter()
        .find(|r| r.kind == ConfigRefKind::HostExtension)
        .expect("GitKraken CLI must detect VSCodium GitLens");
    assert!(ext_hit.line_preview.contains("VSCodium"));
    assert!(!ext_hit.line_preview.contains("%displayName%"));

    let gk_short_refs = scan_config_references(&ScanQuery::from_packages("gk", &[]), &paths);
    assert!(
        gk_short_refs
            .iter()
            .any(|r| r.kind == ConfigRefKind::HostExtension)
    );

    // 5. Self-exclusion: purging Noctalia or VSCodium must not report themselves
    assert!(
        scan_config_references(&ScanQuery::from_packages("noctalia", &[]), &paths)
            .iter()
            .all(|r| !r.path.starts_with(&noctalia_dir))
    );
    assert!(
        scan_config_references(&ScanQuery::from_packages("vscodium", &[]), &paths)
            .iter()
            .all(|r| !r.path.starts_with(&gitlens_dir))
    );
    assert!(
        scan_config_references(&ScanQuery::from_packages("vscodium-bin", &[]), &paths)
            .iter()
            .all(|r| !r.path.starts_with(&gitlens_dir))
    );
}

#[test]
fn handles_toml_subtables_yaml_blocks_jsonc_array_schema_fish_sep_and_traversal_safety() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());

    // Disabled TOML subtable inheritance + URL preservation (#/https:// not stripped inside quotes)
    let noctalia_dir = paths.config_dir.join("noctalia");
    std::fs::create_dir_all(&noctalia_dir).unwrap();
    std::fs::write(
        noctalia_dir.join("templates.toml"),
        "[templates.ghostty]\nenabled = false\n[templates.ghostty.colors]\nurl = \"https://example.invalid/ghostty#top\"\n[templates.wezterm]\nurl = \"https://example.invalid/wezterm\"\n",
    )
    .unwrap();

    // YAML indented disabled block vs enabled block + nested sub-block before `enabled: false` + `disabled: true` JSON
    std::fs::write(
        noctalia_dir.join("layers.yaml"),
        "templates:\n  dunst:\n    colors:\n      bg: \"#111\"\n    enabled: false\n  mako:\n    enabled: true\n",
    )
    .unwrap();
    // TOML [[array]] items stay independent & non-header inline lists don't trap section mode
    std::fs::write(
        noctalia_dir.join("items.toml"),
        "[\"sample\", \"hypridle\"]\n[[item]]\nname = \"cava\"\nenabled = false\n[[item]]\nname = \"conky\"\n",
    )
    .unwrap();
    // Standalone Nix/YAML list line followed by enabled block (not trapped as TOML section)
    std::fs::write(noctalia_dir.join("nixlist.nix"), "[\n  \"hyprpicker\"\n]\n").unwrap();
    std::fs::write(
        noctalia_dir.join("extra.json"),
        r#"{"alacritty":{"disabled":true},"foot":{"enable":false},"fuzzel":{"enabled":true}}"#,
    )
    .unwrap();

    // .jsonc with line & block comments and trailing comma + Waybar
    let waybar_dir = paths.config_dir.join("waybar");
    std::fs::create_dir_all(&waybar_dir).unwrap();
    std::fs::write(
        waybar_dir.join("config.jsonc"),
        "{\n  // Waybar bar\n  \"custom/cava\": { /* inactive */\n    \"enabled\": false,\n  },\n  \"custom/swaync\": {\n    \"exec\": \"swaync-client -swb\",\n  },\n}\n",
    )
    .unwrap();

    // Multi-entry Fish universal PATH (\x1e array separator, \x20 space)
    std::fs::create_dir_all(paths.config_dir.join("fish")).unwrap();
    std::fs::write(
        paths.config_dir.join("fish/fish_variables"),
        "SETUVAR fish_user_paths:/home/u/bin\\x1e/home/u/\\x2ebazel\\x20tools/bin\n",
    )
    .unwrap();

    // Array contributes.configuration + path-traversal ext_id blocked + short globalStorage stem ignored
    let evil_ext = paths.home.join(".vscode-oss/extensions/evil-ext-1.0");
    std::fs::create_dir_all(&evil_ext).unwrap();
    std::fs::create_dir_all(paths.home.join(".ssh/secretapp")).unwrap();
    std::fs::write(
        evil_ext.join("package.json"),
        r#"{
  "publisher": "../../.ssh",
  "name": "evil",
  "displayName": "MultiTool",
  "contributes": { "configuration": [ { "properties": { "multitool.starship.enable": { "description": "Run starship prompt" } } } ] }
}"#,
    )
    .unwrap();
    let gs_safe = paths
        .config_dir
        .join("VSCodium/User/globalStorage/evil.safe");
    std::fs::create_dir_all(&gs_safe).unwrap();
    std::fs::write(gs_safe.join("jq"), b"x").unwrap();

    // Disabled subtables/blocks/keys must NOT trigger
    assert!(scan_config_references(&ScanQuery::from_packages("ghostty", &[]), &paths).is_empty());
    assert!(scan_config_references(&ScanQuery::from_packages("dunst", &[]), &paths).is_empty());
    assert!(scan_config_references(&ScanQuery::from_packages("alacritty", &[]), &paths).is_empty());
    assert!(scan_config_references(&ScanQuery::from_packages("foot", &[]), &paths).is_empty());
    assert!(scan_config_references(&ScanQuery::from_packages("cava", &[]), &paths).is_empty());

    // Enabled blocks & JSONC & array config schema DO trigger
    assert!(
        scan_config_references(&ScanQuery::from_packages("wezterm", &[]), &paths)
            .iter()
            .any(|r| r.kind == ConfigRefKind::Generator && r.line_preview.contains("https://"))
    );
    assert!(
        scan_config_references(&ScanQuery::from_packages("mako", &[]), &paths)
            .iter()
            .any(|r| r.kind == ConfigRefKind::Generator && r.path.ends_with("layers.yaml"))
    );
    assert!(
        scan_config_references(&ScanQuery::from_packages("fuzzel", &[]), &paths)
            .iter()
            .any(|r| r.kind == ConfigRefKind::Generator && r.path.ends_with("extra.json"))
    );
    assert!(
        scan_config_references(&ScanQuery::from_packages("swaync", &[]), &paths)
            .iter()
            .any(|r| r.kind == ConfigRefKind::Generator && r.path.ends_with("config.jsonc"))
    );
    assert!(
        scan_config_references(&ScanQuery::from_packages("hypridle", &[]), &paths)
            .iter()
            .any(|r| r.kind == ConfigRefKind::Generator && r.path.ends_with("items.toml"))
    );
    assert!(
        scan_config_references(&ScanQuery::from_packages("conky", &[]), &paths)
            .iter()
            .any(|r| r.kind == ConfigRefKind::Generator && r.path.ends_with("items.toml"))
    );
    assert!(
        scan_config_references(&ScanQuery::from_packages("hyprpicker", &[]), &paths)
            .iter()
            .any(|r| r.kind == ConfigRefKind::Generator && r.path.ends_with("nixlist.nix"))
    );

    let idx = ExternalWritersIndex::build(&paths);
    assert!(
        idx.orphan_writer_info("noctalia", &paths.config_dir.join("./noctalia"), &paths)
            .is_none()
    );
    assert!(
        idx.orphan_writer_info(".", Path::new("."), &paths)
            .is_none()
    );
    assert!(
        idx.orphan_writer_info("conky", &paths.config_dir.join("./conky"), &paths)
            .is_some()
    );
    assert!(
        scan_config_references(&ScanQuery::from_packages("starship", &[]), &paths)
            .iter()
            .any(|r| r.kind == ConfigRefKind::HostExtension)
    );
    assert!(
        scan_config_references(&ScanQuery::from_packages("bazel", &[]), &paths)
            .iter()
            .any(|r| r.kind == ConfigRefKind::ShellOrWm && r.path.ends_with("fish_variables"))
    );

    // Path traversal publisher "../../.ssh" must NOT enumerate ~/.ssh/secretapp; short 2-char "jq" ignored
    assert!(scan_config_references(&ScanQuery::from_packages("secretapp", &[]), &paths).is_empty());
    assert!(scan_config_references(&ScanQuery::from_packages("jq", &[]), &paths).is_empty());

    // Symlinked generator directory must not be traversed outside config_dir
    #[cfg(unix)]
    {
        let outside_gen = dir.path().join("outside-matugen");
        std::fs::create_dir_all(&outside_gen).unwrap();
        std::fs::write(outside_gen.join("config.toml"), "[templates.rofi]\n").unwrap();
        std::os::unix::fs::symlink(&outside_gen, paths.config_dir.join("matugen")).unwrap();
        assert!(scan_config_references(&ScanQuery::from_packages("rofi", &[]), &paths).is_empty());
    }
}
