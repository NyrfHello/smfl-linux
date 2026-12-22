use std::collections::HashMap;
use std::path::PathBuf;

use crate::config::Config;
use crate::paths::SystemPaths;
use crate::scanner::{ArtifactCategory, DirCache, ScanCollector, ScanQuery, scan_dir_matches};

mod allowlists;
mod orphans;

pub(crate) use allowlists::{
    is_desktop_infra_dir, is_protected_home_dotfile, strip_companion_dir_suffix,
};
pub(crate) use orphans::{
    collect_path_executables, scan_caches, scan_orphans, scan_orphans_with_writers,
};

pub(crate) fn scan_residuals(
    query: &ScanQuery,
    paths: &SystemPaths,
    config: &Config,
    deep: bool,
    dir_cache: Option<&DirCache>,
    collector: &mut ScanCollector<'_>,
) {
    scan_dir_matches(
        &paths.config_dir,
        ArtifactCategory::Config,
        query,
        collector,
        "XDG config directory",
        dir_cache,
    );
    scan_config_rc_matches(query, paths, dir_cache, collector);
    scan_dir_matches(
        &paths.data_dir,
        ArtifactCategory::Data,
        query,
        collector,
        "XDG data directory",
        dir_cache,
    );
    scan_dir_matches(
        &paths.cache_dir,
        ArtifactCategory::Cache,
        query,
        collector,
        "XDG cache directory",
        dir_cache,
    );
    scan_dir_matches(
        &paths.cache_dir.join("yay"),
        ArtifactCategory::Cache,
        query,
        collector,
        "AUR yay build cache",
        dir_cache,
    );
    scan_dir_matches(
        &paths.cache_dir.join("paru/clone"),
        ArtifactCategory::Cache,
        query,
        collector,
        "AUR paru clone cache",
        dir_cache,
    );
    scan_fish_completions(query, paths, dir_cache, collector);
    scan_dir_matches(
        &paths.state_dir,
        ArtifactCategory::Data,
        query,
        collector,
        "XDG state directory",
        dir_cache,
    );

    if deep {
        let mut handle_home_entry = |name: &str, entry_path: PathBuf| {
            let lower = name.to_ascii_lowercase();
            if is_protected_home_dotfile(&lower) {
                return;
            }
            if let Some(stripped) = name.strip_prefix('.') {
                let stripped_rc = stripped.strip_suffix("rc").unwrap_or(stripped);
                if query.matches_name(stripped) || query.matches_name(stripped_rc) {
                    collector.push(
                        ArtifactCategory::Dotfile,
                        entry_path,
                        "Deep scan home dotfile",
                    );
                }
            }
        };
        if let Some(cached) = dir_cache.and_then(|c| c.get(&paths.home)) {
            for (name, p) in cached {
                handle_home_entry(name, p.clone());
            }
        } else if let Ok(entries) = std::fs::read_dir(&paths.home) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                handle_home_entry(&name, entry.path());
            }
        }
    }

    for raw_dir in &config.paths.custom_scan_dirs {
        let expanded = paths.expand_tilde(raw_dir);
        scan_dir_matches(
            &expanded,
            ArtifactCategory::Data,
            query,
            collector,
            "Custom scan directory match",
            dir_cache,
        );
    }
}

fn scan_config_rc_matches(
    query: &ScanQuery,
    paths: &SystemPaths,
    dir_cache: Option<&HashMap<PathBuf, Vec<(String, PathBuf)>>>,
    collector: &mut ScanCollector<'_>,
) {
    let mut handle = |name: &str, path: PathBuf| {
        if name.starts_with('.') {
            return;
        }
        let lower = name.to_ascii_lowercase();
        if let Some(stem) = lower.strip_suffix("rc")
            && stem.len() >= 2
            && query.terms.iter().any(|t| t == stem)
        {
            collector.push(ArtifactCategory::Config, path, "XDG config rc file");
        }
    };
    if let Some(cached) = dir_cache.and_then(|c| c.get(&paths.config_dir)) {
        for (name, path) in cached {
            handle(name, path.clone());
        }
        return;
    }
    let Ok(entries) = std::fs::read_dir(&paths.config_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        handle(&name, entry.path());
    }
}

fn scan_fish_completions(
    query: &ScanQuery,
    paths: &SystemPaths,
    dir_cache: Option<&HashMap<PathBuf, Vec<(String, PathBuf)>>>,
    collector: &mut ScanCollector<'_>,
) {
    let dir = paths.cache_dir.join("fish/generated_completions");
    let mut handle = |name: &str, path: PathBuf| {
        if let Some(stem) = name.to_ascii_lowercase().strip_suffix(".fish")
            && query.matches_name(stem)
        {
            collector.push(ArtifactCategory::Cache, path, "Fish shell completion cache");
        }
    };
    if let Some(cached) = dir_cache.and_then(|c| c.get(&dir)) {
        for (name, path) in cached {
            handle(name, path.clone());
        }
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        handle(&name, entry.path());
    }
}
