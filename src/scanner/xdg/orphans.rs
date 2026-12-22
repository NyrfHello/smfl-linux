use std::collections::BTreeSet;
use std::path::Path;

use crate::paths::SystemPaths;
use crate::pkgmanager::standalone::{StandaloneIndex, normalized_standalone_stems};
use crate::pkgmanager::{collapse_alnum, reverse_dns_app_token};
use crate::scanner::references::ExternalWritersIndex;
use crate::scanner::{ArtifactCategory, ScanCollector, ScanQuery};

use super::{is_desktop_infra_dir, strip_companion_dir_suffix};

pub(crate) fn scan_caches(
    target: Option<&str>,
    paths: &SystemPaths,
    collector: &mut ScanCollector<'_>,
) {
    let query = target.map(|t| ScanQuery::from_packages(t, &[]));
    let Ok(entries) = std::fs::read_dir(&paths.cache_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "smfl" {
            continue;
        }
        if let Some(ref q) = query
            && !q.matches_name(&name)
        {
            continue;
        }
        collector.push(ArtifactCategory::Cache, entry.path(), "Application cache");
    }
}

fn insert_exec_stems(raw_name: &str, bins: &mut BTreeSet<String>) {
    for stem in normalized_standalone_stems(raw_name) {
        if !stem.is_empty() {
            crate::pkgmanager::expand_installed_aliases(&stem, bins);
        }
    }
}

fn scan_exec_dir(dir: &Path, bins: &mut BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !std::fs::metadata(&path).is_ok_and(|m| m.is_file()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        insert_exec_stems(&name, bins);
    }
}

pub(crate) fn collect_path_executables(paths: &SystemPaths) -> BTreeSet<String> {
    let mut bins = BTreeSet::new();
    for stem in StandaloneIndex::build(paths).installed_stems() {
        insert_exec_stems(&stem, &mut bins);
    }
    for dir in &paths.path_dirs {
        scan_exec_dir(dir, &mut bins);
    }
    // Neovim Mason LSP/tool binaries and /opt/<bundle>/bin executables
    scan_exec_dir(&paths.data_dir.join("nvim/mason/bin"), &mut bins);
    for opt_root in [paths.system_opt.clone(), paths.home.join("opt")] {
        if let Ok(entries) = std::fs::read_dir(&opt_root) {
            for entry in entries.flatten() {
                let bin_dir = entry.path().join("bin");
                if bin_dir.is_dir() {
                    scan_exec_dir(&bin_dir, &mut bins);
                }
            }
        }
    }
    bins
}

pub(crate) fn scan_orphans(
    paths: &SystemPaths,
    installed_ids: &BTreeSet<String>,
    path_bins: &BTreeSet<String>,
    collector: &mut ScanCollector<'_>,
) {
    let writers = ExternalWritersIndex::build(paths);
    scan_orphans_with_writers(paths, installed_ids, path_bins, &writers, collector);
}

pub(crate) fn scan_orphans_with_writers(
    paths: &SystemPaths,
    installed_ids: &BTreeSet<String>,
    path_bins: &BTreeSet<String>,
    writers: &ExternalWritersIndex,
    collector: &mut ScanCollector<'_>,
) {
    let roots = [
        (ArtifactCategory::Config, &paths.config_dir),
        (ArtifactCategory::Data, &paths.data_dir),
        (ArtifactCategory::Cache, &paths.cache_dir),
        (ArtifactCategory::Data, &paths.state_dir),
    ];

    for (cat, dir) in roots {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            if is_desktop_infra_dir(&lower) {
                continue;
            }
            if is_known_installed(&lower, installed_ids, path_bins) {
                continue;
            }
            let path = entry.path();
            let reason = writers
                .orphan_writer_info(&name, &path, paths)
                .map_or_else(|| "No matching installed package".to_string(), |w| w.reason);
            collector.push(cat, path, reason);
        }
    }
}

fn is_known_installed(
    name_lower: &str,
    installed_ids: &BTreeSet<String>,
    path_bins: &BTreeSet<String>,
) -> bool {
    let has_id = |key: &str| installed_ids.contains(key) || path_bins.contains(key);
    if has_id(name_lower) {
        return true;
    }
    if let Some(tok) = reverse_dns_app_token(name_lower)
        && has_id(tok)
    {
        return true;
    }
    if let Some(stem) = strip_companion_dir_suffix(name_lower)
        && (has_id(stem) || collapse_alnum(stem).is_some_and(|c| has_id(&c)))
    {
        return true;
    }
    collapse_alnum(name_lower).is_some_and(|c| has_id(&c))
}
