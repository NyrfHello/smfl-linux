use std::ffi::OsStr;
use std::fs::{self, File};
#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};

use flate2::Compression;
use flate2::write::GzEncoder;
use tar::{Builder, Header};
use tempfile::TempDir;

use super::*;
use crate::paths::SystemPaths;

#[test]
fn semver_comparison_handles_v_prefix_prerelease_and_older_versions() {
    assert!(is_strictly_newer("v0.2.24", "0.2.23"));
    assert!(is_strictly_newer("0.3.0", "0.2.99"));
    assert!(is_strictly_newer("1.0.0", "0.9.9"));
    assert!(is_strictly_newer("0.2.24", "0.2.24-rc1"));

    assert!(!is_strictly_newer("v0.2.23", "0.2.23"));
    assert!(!is_strictly_newer("0.2.22", "0.2.23"));
    assert!(!is_strictly_newer("v0.2.24-beta.1", "0.2.23"));
    assert!(!is_strictly_newer("invalid-tag", "0.2.23"));
}

#[test]
fn parse_release_json_matches_arch_asset_and_formats_size() {
    let payload = r#"{
        "tag_name": "v0.9.0",
        "assets": [
            {
                "name": "smfl-linux-x86_64.tar.gz",
                "browser_download_url": "https://github.com/NyrfHello/smfl-linux/releases/download/v0.9.0/smfl-linux-x86_64.tar.gz",
                "size": 1468006
            },
            {
                "name": "smfl-linux-aarch64.tar.gz",
                "browser_download_url": "https://github.com/NyrfHello/smfl-linux/releases/download/v0.9.0/smfl-linux-aarch64.tar.gz",
                "size": null
            },
            {
                "name": "SHA256SUMS.txt",
                "browser_download_url": "https://github.com/NyrfHello/smfl-linux/releases/download/v0.9.0/SHA256SUMS.txt",
                "size": 256
            }
        ]
    }"#;

    let x64 = parse_release_json(payload, "0.2.23", "x86_64").expect("x86_64 match");
    assert_eq!(x64.new_version, "0.9.0");
    assert_eq!(x64.installed_version, "0.2.23");
    assert_eq!(x64.size_label(), "1.4 MiB");
    assert!(x64.sha256_url.is_some());

    let arm = parse_release_json(payload, "0.2.23", "aarch64").expect("aarch64 match");
    assert_eq!(arm.size_label(), "unknown");

    assert!(parse_release_json(payload, "0.9.0", "x86_64").is_none());
    assert!(parse_release_json(payload, "0.2.23", "x86").is_none());
    assert!(parse_release_json(payload, "0.2.23", "riscv64").is_none());
}

#[test]
fn cooldown_cache_and_disable_flag_suppress_checks_for_24h() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());

    assert!(is_disabled_env_val(Some(OsStr::new("1"))));
    assert!(!is_disabled_env_val(Some(OsStr::new("0"))));
    assert!(!is_disabled_env_val(None));

    let now = 1_700_000_000u64;
    assert!(!should_skip_update_check(&paths, now));

    record_update_cooldown_at(&paths, now).unwrap();
    assert!(update_cache_path(&paths).is_file());
    assert!(should_skip_update_check(&paths, now + 3_600));
    assert!(should_skip_update_check(&paths, now + 86_399));
    assert!(!should_skip_update_check(&paths, now + 86_400));

    // Symlinked cache file is ignored rather than trusted
    #[cfg(unix)]
    {
        fs::remove_file(update_cache_path(&paths)).unwrap();
        let target = dir.path().join("outside-ts");
        fs::write(&target, now.to_string()).unwrap();
        symlink(&target, update_cache_path(&paths)).unwrap();
        assert!(!should_skip_update_check(&paths, now + 60));
        assert!(record_update_cooldown_at(&paths, now).is_err());

        // Symlinked cache parent directory ($XDG_CACHE_HOME/smfl) is also rejected
        fs::remove_file(update_cache_path(&paths)).unwrap();
        let cache_parent = paths.cache_dir.join("smfl");
        fs::remove_dir_all(&cache_parent).unwrap();
        let outside_dir = dir.path().join("outside-dir");
        fs::create_dir_all(&outside_dir).unwrap();
        fs::write(outside_dir.join("update-check"), now.to_string()).unwrap();
        symlink(&outside_dir, &cache_parent).unwrap();
        assert!(!should_skip_update_check(&paths, now + 60));
        assert!(record_update_cooldown_at(&paths, now).is_err());
    }
}

#[test]
fn skipped_version_persists_across_cooldown_and_allows_newer_release() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let now = 1_700_000_000u64;

    assert!(should_run_startup_update_check(
        &paths, true, true, None, now
    ));
    assert!(!should_run_startup_update_check(
        &paths, false, true, None, now
    ));
    assert!(!should_run_startup_update_check(
        &paths, true, false, None, now
    ));
    assert!(!should_run_startup_update_check(
        &paths,
        true,
        true,
        Some(OsStr::new("1")),
        now
    ));

    record_skipped_version_at(&paths, now, "v0.9.0").unwrap();
    let saved = fs::read_to_string(update_cache_path(&paths)).unwrap();
    assert_eq!(saved.trim(), format!("{now}|0.9.0"));
    assert!(should_skip_update_check(&paths, now + 3_600));
    assert!(!should_run_startup_update_check(
        &paths,
        true,
        true,
        None,
        now + 3_600
    ));

    // Cooldown refresh preserves skipped version
    record_update_cooldown_at(&paths, now + 90_000).unwrap();
    let refreshed = read_update_cache(&paths).expect("cache should parse");
    assert_eq!(refreshed.checked_at, now + 90_000);
    assert_eq!(refreshed.skipped_version.as_deref(), Some("0.9.0"));

    assert!(is_version_skipped("0.9.0", "0.9.0"));
    assert!(is_version_skipped("0.8.9", "0.9.0"));
    assert!(!is_version_skipped("0.9.1", "0.9.0"));

    let payload_same = r#"{
        "tag_name": "v0.9.0",
        "assets": [{
            "name": "smfl-linux-x86_64.tar.gz",
            "browser_download_url": "https://example.invalid/smfl-linux-x86_64.tar.gz",
            "size": 1024
        }]
    }"#;
    assert_eq!(
        evaluate_release_payload(payload_same, "0.2.24", "x86_64", &paths, true),
        UpdateCheckOutcome::SkippedVersion
    );
    // Manual checks bypass skipped_version so the user can still inspect or install later
    assert!(matches!(
        evaluate_release_payload(payload_same, "0.2.24", "x86_64", &paths, false),
        UpdateCheckOutcome::Available(_)
    ));

    let payload_newer = r#"{
        "tag_name": "v0.9.1",
        "assets": [{
            "name": "smfl-linux-x86_64.tar.gz",
            "browser_download_url": "https://example.invalid/smfl-linux-x86_64.tar.gz",
            "size": 2048
        }]
    }"#;
    assert!(matches!(
        evaluate_release_payload(payload_newer, "0.2.24", "x86_64", &paths, true),
        UpdateCheckOutcome::Available(ref info) if info.new_version == "0.9.1"
    ));

    let payload_uptodate = r#"{"tag_name":"v0.2.24","assets":[]}"#;
    assert_eq!(
        evaluate_release_payload(payload_uptodate, "0.2.24", "x86_64", &paths, true),
        UpdateCheckOutcome::UpToDate
    );

    // Newer release missing matching arch asset returns Failed rather than UpToDate or caching cooldown
    let no_cache_dir = TempDir::new().unwrap();
    let no_cache_paths = SystemPaths::from_root(no_cache_dir.path());
    let payload_missing_asset = r#"{
        "tag_name": "v0.9.5",
        "assets": [{
            "name": "smfl-linux-x86_64.tar.gz",
            "browser_download_url": "https://example.invalid/smfl-linux-x86_64.tar.gz",
            "size": 1024
        }]
    }"#;
    assert!(matches!(
        evaluate_release_payload(
            payload_missing_asset,
            "0.2.24",
            "aarch64",
            &no_cache_paths,
            true
        ),
        UpdateCheckOutcome::Failed(_)
    ));
    assert!(!update_cache_path(&no_cache_paths).exists());

    // Malformed pipe cache entries preserve valid timestamp and clear bogus skipped versions
    assert_eq!(
        parse_update_cache("1700000000|"),
        Some(UpdateCache {
            checked_at: 1_700_000_000,
            skipped_version: None
        })
    );
    assert_eq!(
        parse_update_cache("1700000000|   "),
        Some(UpdateCache {
            checked_at: 1_700_000_000,
            skipped_version: None
        })
    );
    assert!(
        parse_update_cache("1700000000|a|b")
            .unwrap()
            .skipped_version
            .is_none()
    );

    assert!(matches!(
        evaluate_release_payload("{not-json", "0.2.24", "x86_64", &paths, true),
        UpdateCheckOutcome::Failed(_)
    ));
}

#[test]
fn dir_writability_and_tarball_extract_replace_target_atomically() {
    let dir = TempDir::new().unwrap();
    let bin_dir = dir.path().join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    assert!(is_dir_writable(&bin_dir));
    assert!(!is_dir_writable(&dir.path().join("missing-dir")));

    // Readonly dir cannot be probed as writable (under non-root)
    #[cfg(unix)]
    {
        let ro_dir = dir.path().join("ro");
        fs::create_dir_all(&ro_dir).unwrap();
        fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o555)).unwrap();
        if !crate::pkgmanager::is_effective_root() {
            assert!(!is_dir_writable(&ro_dir));
        }
        fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o755)).unwrap();
    }

    // Valid tarball extracts 'smfl' with 0755 permissions and replaces sibling executable
    let tar_path = dir.path().join("smfl-linux-x86_64.tar.gz");
    {
        let tar_file = File::create(&tar_path).unwrap();
        let enc = GzEncoder::new(tar_file, Compression::default());
        let mut builder = Builder::new(enc);
        let payload = b"#!/bin/sh\necho new-version\n";
        let mut hdr = Header::new_gnu();
        hdr.set_size(payload.len() as u64);
        hdr.set_mode(0o755);
        hdr.set_cksum();
        builder.append_data(&mut hdr, "smfl", &payload[..]).unwrap();
        builder.into_inner().unwrap().finish().unwrap();
    }

    let tmp_bin = bin_dir.join(".smfl.new.test");
    extract_binary_from_tarball(&tar_path, &tmp_bin).unwrap();
    let target_exe = bin_dir.join("smfl");
    fs::write(&target_exe, b"old-binary").unwrap();
    fs::rename(&tmp_bin, &target_exe).unwrap();

    let installed = fs::read(&target_exe).unwrap();
    assert!(installed.starts_with(b"#!/bin/sh"));
    #[cfg(unix)]
    assert_eq!(
        fs::metadata(&target_exe).unwrap().permissions().mode() & 0o777,
        0o755
    );

    // Symlink entry named 'smfl' inside tarball is rejected
    let sym_tar = dir.path().join("bad-symlink.tar.gz");
    {
        let tar_file = File::create(&sym_tar).unwrap();
        let enc = GzEncoder::new(tar_file, Compression::default());
        let mut builder = Builder::new(enc);
        let mut hdr = Header::new_gnu();
        hdr.set_entry_type(tar::EntryType::Symlink);
        hdr.set_size(0);
        hdr.set_mode(0o777);
        hdr.set_link_name("/etc/passwd").unwrap();
        hdr.set_cksum();
        builder
            .append_data(&mut hdr, "smfl", std::io::empty())
            .unwrap();
        builder.into_inner().unwrap().finish().unwrap();
    }
    let sym_tmp = bin_dir.join(".smfl.bad.test");
    assert!(extract_binary_from_tarball(&sym_tar, &sym_tmp).is_err());
}
