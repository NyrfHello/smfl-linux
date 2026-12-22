use super::*;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use tempfile::TempDir;

struct DummyRunner;
impl CommandRunner for DummyRunner {
    fn is_available(&self, _program: &str) -> bool {
        false
    }
    fn run(
        &self,
        _program: &str,
        _args: &[&str],
    ) -> crate::error::Result<crate::pkgmanager::CommandOutput> {
        Ok(crate::pkgmanager::CommandOutput {
            status_code: 1,
            stdout: String::new(),
            stderr: String::new(),
        })
    }
}

#[test]
fn scans_desktop_systemd_and_dotfiles_for_paths_and_user_binaries() {
    let dir = TempDir::new().unwrap();
    let mut paths = SystemPaths::from_root(dir.path());
    let share_dir = paths.data_dir.join("mytool");
    let sibling_dir = paths.data_dir.join("mytool2");
    let bin_dir = paths.home.join(".local/bin");
    let bin_file = bin_dir.join("mytool-cli");
    let apps_dir = paths.data_dir.join("applications");
    let autostart_dir = paths.config_dir.join("autostart");
    let systemd_dir = paths.config_dir.join("systemd/user");
    let wants_dir = systemd_dir.join("default.target.wants");
    let fish_conf = paths.config_dir.join("fish/conf.d");
    let hypr_dir = paths.config_dir.join("hypr");

    for d in [
        &share_dir,
        &sibling_dir,
        &bin_dir,
        &apps_dir,
        &autostart_dir,
        &systemd_dir,
        &wants_dir,
        &fish_conf,
        &hypr_dir,
    ] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(&bin_file, b"#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(&bin_file, std::fs::Permissions::from_mode(0o755)).unwrap();
    paths.path_dirs = vec![bin_dir.clone()];

    let desktop_file = apps_dir.join("mytool.desktop");
    std::fs::write(
        &desktop_file,
        format!(
            "[Desktop Entry]\nName=MyTool\nExec={} --tray\nIcon={}/icon.png\n",
            bin_file.display(),
            share_dir.display()
        ),
    )
    .unwrap();

    std::fs::write(
        autostart_dir.join("mytool-tray.desktop"),
        "[Desktop Entry]\nName=Tray\nExec=mytool-cli\n",
    )
    .unwrap();

    std::fs::write(
        autostart_dir.join("unrelated.desktop"),
        format!(
            "[Desktop Entry]\nName=Other\nExec={}/run.sh\n",
            sibling_dir.display()
        ),
    )
    .unwrap();

    std::fs::write(
        systemd_dir.join("mytool.service"),
        format!(
            "[Service]\nWorkingDirectory={}\nExecStart=%h/.local/bin/mytool-cli --daemon\n",
            share_dir.display()
        ),
    )
    .unwrap();
    std::os::unix::fs::symlink(
        share_dir.join("helper.service"),
        wants_dir.join("helper.service"),
    )
    .unwrap();

    std::fs::write(
        paths.config_dir.join("fish/config.fish"),
        format!(
            "# {}\nfish_add_path {}\nfish_add_path {}/bin\n",
            share_dir.display(),
            share_dir.display(),
            sibling_dir.display()
        ),
    )
    .unwrap();
    std::fs::write(
        hypr_dir.join("exec.conf"),
        "exec-once = mytool-cli --background\n",
    )
    .unwrap();
    std::fs::write(
        paths.config_dir.join("mimeapps.list"),
        "[Default Applications]\ntext/plain=mytool.desktop;\n",
    )
    .unwrap();

    let bin_refs = scan_path_references(&bin_file, &paths);
    assert!(
        bin_refs
            .iter()
            .any(|r| r.source == ReferenceSource::Desktop && r.origin == desktop_file)
    );
    assert!(bin_refs.iter().any(
        |r| r.source == ReferenceSource::Autostart && r.origin.ends_with("mytool-tray.desktop")
    ));
    assert!(
        bin_refs
            .iter()
            .any(|r| r.source == ReferenceSource::SystemdUser
                && r.origin.ends_with("mytool.service"))
    );
    assert!(
        bin_refs
            .iter()
            .any(|r| r.source == ReferenceSource::Dotfile && r.origin.ends_with("exec.conf"))
    );

    let share_rels = inspect_path_relations(&share_dir, &DummyRunner, &paths);
    assert!(share_rels.owners.is_empty());
    assert!(
        share_rels
            .references
            .iter()
            .any(|r| r.source == ReferenceSource::Desktop && r.detail.contains("Icon="))
    );
    assert!(
        share_rels
            .references
            .iter()
            .any(|r| r.source == ReferenceSource::SystemdUser
                && r.origin.ends_with("mytool.service"))
    );
    assert!(
        share_rels
            .references
            .iter()
            .any(|r| r.source == ReferenceSource::SystemdUser
                && r.origin.ends_with("helper.service"))
    );
    // Sibling mytool2 and commented line in config.fish must not produce false matches
    assert!(
        !share_rels
            .references
            .iter()
            .any(|r| r.origin.ends_with("unrelated.desktop"))
    );
    let fish_hits: Vec<_> = share_rels
        .references
        .iter()
        .filter(|r| r.origin.ends_with("config.fish"))
        .collect();
    assert_eq!(fish_hits.len(), 1);
    assert!(fish_hits[0].detail.starts_with("line 2:"));

    let desktop_refs = scan_path_references(&desktop_file, &paths);
    assert!(
        desktop_refs
            .iter()
            .any(|r| r.source == ReferenceSource::MimeApps && r.origin.ends_with("mimeapps.list"))
    );

    // Edge cases: root '/', symlink targeting '/', systemd ExecStart arg with bare bin name, inline '#' comment, ANSI injection
    assert!(scan_path_references(Path::new("/"), &paths).is_empty());
    let root_link = paths.data_dir.join("root-link");
    std::os::unix::fs::symlink("/", &root_link).unwrap();
    assert!(scan_path_references(&root_link, &paths).is_empty());

    let status_bin = bin_dir.join("status");
    std::fs::write(&status_bin, b"#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(&status_bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        systemd_dir.join("git-check.service"),
        "[Service]\nExecStart=/usr/bin/git status\n",
    )
    .unwrap();
    assert!(
        !scan_path_references(&status_bin, &paths)
            .iter()
            .any(|r| r.origin.ends_with("git-check.service"))
    );

    std::fs::write(
        paths.home.join(".bashrc"),
        format!("echo ok # fish_add_path {}\n", share_dir.display()),
    )
    .unwrap();
    assert!(
        !scan_path_references(&share_dir, &paths)
            .iter()
            .any(|r| r.origin.ends_with(".bashrc"))
    );

    let evil_ref = PathReference {
        source: ReferenceSource::Dotfile,
        origin: paths.home.join(".bashrc"),
        detail: "line 1: echo \x1b[31mred\x1b[0m\r\n".into(),
    };
    let rendered = evil_ref.format_concise(&paths);
    assert!(!rendered.contains('\x1b'));
    assert!(!rendered.contains('\r'));
    assert!(rendered.contains("echo red"));

    // Multiline backslash-continued ExecStart= in systemd unit matches reverse reference scan
    std::fs::write(
        systemd_dir.join("cont-ref.service"),
        format!(
            "[Service]\nExecStart=/usr/bin/env \\\n  FOO=1 \\\n  {}\n",
            bin_file.display()
        ),
    )
    .unwrap();
    let cont_hits = scan_path_references(&bin_file, &paths);
    assert!(
        cont_hits
            .iter()
            .any(|r| r.origin.ends_with("cont-ref.service"))
    );

    // Reverse path refs include active generator configs and host extensions, while skipping self
    let noctalia_dir = paths.config_dir.join("noctalia");
    std::fs::create_dir_all(&noctalia_dir).unwrap();
    let spicetify_dir = paths.config_dir.join("spicetify");
    std::fs::create_dir_all(&spicetify_dir).unwrap();
    std::fs::write(
        noctalia_dir.join("settings.json"),
        "{\n  \"templates\": { \"spicetify\": true }\n}\n",
    )
    .unwrap();
    let spicetify_refs = scan_path_references(&spicetify_dir, &paths);
    assert!(spicetify_refs.iter().any(|r| {
        r.source == ReferenceSource::Generator
            && r.origin.ends_with("settings.json")
            && r.format_concise(&paths).contains("[generator]")
    }));
    // Self-exclusion on ~/.config/noctalia and generic subfolder ~/.config/spicetify/cache
    assert!(
        !scan_path_references(&noctalia_dir, &paths)
            .iter()
            .any(|r| r.source == ReferenceSource::Generator && r.origin.starts_with(&noctalia_dir))
    );

    let gitlens_dir = paths
        .home
        .join(".vscode-oss/extensions/eamodio.gitlens-16.0.0");
    std::fs::create_dir_all(&gitlens_dir).unwrap();
    std::fs::write(
        gitlens_dir.join("package.json"),
        r#"{"name":"gitlens","displayName":"GitLens","publisher":"eamodio","description":"GitKraken support"}"#,
    )
    .unwrap();
    let dot_gitkraken = paths.home.join(".gitkraken");
    std::fs::create_dir_all(&dot_gitkraken).unwrap();
    let gk_refs = scan_path_references(&dot_gitkraken, &paths);
    assert!(gk_refs.iter().any(|r| {
        r.source == ReferenceSource::HostExtension
            && r.format_concise(&paths).contains("[extension]")
            && r.format_concise(&paths).contains("GitLens")
    }));
}
