use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::Config;
use crate::disktree::size::path_size;
use crate::paths::SystemPaths;
use crate::pkgmanager::flatpak::FlatpakAppEntry;
use crate::pkgmanager::standalone::StandaloneIndex;
use crate::pkgmanager::{
    BatchPkgInfo, CommandRunner, InstalledPackage, PackageManager, flatpak, maybe_sudo, snap,
};
use crate::safety::SafetyGuard;
use crate::scanner::references::ExternalWritersIndex;
use crate::scanner::{
    Artifact, ArtifactCategory, ResidualIndex, ScanCollector, ScanQuery, sandbox,
    scan_package_residuals_with_index, xdg,
};

use super::inventory::AppsInventory;
use super::{AppFootprint, AppsScanProgress};

fn batch_info_to_installed(
    info: &BatchPkgInfo,
    extra_aliases: Option<&Vec<String>>,
    runner: &dyn CommandRunner,
) -> InstalledPackage {
    let mut extra_identifiers = info.extra_identifiers.clone();
    if let Some(bridged) = extra_aliases {
        for alias in bridged {
            if !extra_identifiers.contains(alias) {
                extra_identifiers.push(alias.clone());
            }
        }
    }
    let uninstall_cmd = match info.manager {
        "pacman" => maybe_sudo(&["pacman", "-Rns", "--noconfirm", &info.name], runner),
        "apt" => maybe_sudo(&["apt-get", "purge", "-y", &info.name], runner),
        "dnf" => maybe_sudo(&["dnf", "remove", "-y", &info.name], runner),
        "zypper" => maybe_sudo(&["zypper", "remove", "-y", &info.name], runner),
        _ => Vec::new(),
    };
    InstalledPackage {
        manager: info.manager,
        canonical_id: info.name.clone(),
        display_name: info.name.clone(),
        extra_identifiers,
        uninstall_cmd,
        standalone_paths: Vec::new(),
        installed_size_bytes: info.installed_size_bytes,
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_packages_cached(
    query_names: &[String],
    managers: &[Box<dyn PackageManager>],
    batch_by_key: &HashMap<(&'static str, String), BatchPkgInfo>,
    batch_loaded_mgrs: &BTreeSet<&'static str>,
    bridged_terms: &HashMap<(&'static str, String), Vec<String>>,
    flatpak_apps: Option<&[FlatpakAppEntry]>,
    snap_list: Option<&[String]>,
    standalone_index: &StandaloneIndex,
    runner: &dyn CommandRunner,
    paths: &SystemPaths,
) -> Vec<InstalledPackage> {
    let mut pkgs: Vec<InstalledPackage> = Vec::new();
    for q in query_names {
        if q.starts_with('-') {
            continue;
        }
        let q_lower = q.to_ascii_lowercase();
        for mgr in managers {
            let mgr_name = mgr.name();
            let found = match mgr_name {
                "flatpak" => flatpak_apps.and_then(|apps| flatpak::match_in_list(q, apps)),
                "snap" => snap_list.and_then(|snaps| snap::match_in_list(q, snaps, runner, paths)),
                "standalone" => standalone_index.find_package(q),
                _ if batch_loaded_mgrs.contains(mgr_name) => {
                    batch_by_key.get(&(mgr_name, q_lower.clone())).map(|info| {
                        batch_info_to_installed(
                            info,
                            bridged_terms.get(&(mgr_name, info.name.to_ascii_lowercase())),
                            runner,
                        )
                    })
                }
                _ => mgr.find_package(q, runner, paths),
            };
            if let Some(pkg) = found
                && !pkgs
                    .iter()
                    .any(|p| p.manager == pkg.manager && p.canonical_id == pkg.canonical_id)
            {
                pkgs.push(pkg);
            }
        }
    }
    pkgs
}

fn merge_footprint_entry(
    existing: &mut AppFootprint,
    pkgs: Vec<InstalledPackage>,
    artifacts: Vec<Artifact>,
) {
    for art in artifacts {
        if !existing.artifacts.iter().any(|a| a.path == art.path) {
            existing.residual_bytes = existing.residual_bytes.saturating_add(art.size_bytes);
            existing.artifacts.push(art);
        }
    }
    for p in pkgs {
        if !existing
            .packages
            .iter()
            .any(|ep| ep.manager == p.manager && ep.canonical_id == p.canonical_id)
        {
            existing.pkg_bytes = existing.pkg_bytes.saturating_add(p.installed_size_bytes);
            existing.packages.push(p);
        }
    }
    existing.total_bytes = existing.pkg_bytes.saturating_add(existing.residual_bytes);
    if !existing.packages.is_empty() {
        let mut mgrs: Vec<&str> = existing.packages.iter().map(|p| p.manager).collect();
        mgrs.sort_unstable();
        mgrs.dedup();
        existing.manager = mgrs.join(",");
    }
}

pub(super) fn collect_orphan_footprints(
    inv: &AppsInventory,
    paths: &SystemPaths,
    guard: &SafetyGuard,
    footprints: &mut BTreeMap<String, AppFootprint>,
) {
    // Single-pass orphan detection reusing `known_installed` (avoids re-running package managers)
    let writers = ExternalWritersIndex::build(paths);
    let path_bins = xdg::collect_path_executables(paths);
    let mut orphan_collector = ScanCollector::new(guard);
    if inv.failed_managers.is_empty() {
        xdg::scan_orphans_with_writers(
            paths,
            &inv.known_installed,
            &path_bins,
            &writers,
            &mut orphan_collector,
        );
    }
    sandbox::scan_orphans_with_status(
        paths,
        &inv.known_installed,
        inv.flatpak_ok,
        inv.snap_ok,
        &mut orphan_collector,
    );
    for art in orphan_collector.finish().artifacts {
        let app_name = art
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| art.path.display().to_string());
        let writer_hosts = writers
            .orphan_writer_info(&app_name, &art.path, paths)
            .map(|w| w.host_tags)
            .unwrap_or_default();
        let manager_tag = if writer_hosts.is_empty() {
            "orphan".to_string()
        } else {
            format!("orphan:{}", writer_hosts.join(","))
        };
        let key = format!("orphan:{}", app_name.to_ascii_lowercase());
        let entry = footprints.entry(key).or_insert_with(|| AppFootprint {
            name: app_name,
            manager: manager_tag.clone(),
            is_orphan: true,
            packages: Vec::new(),
            artifacts: Vec::new(),
            pkg_bytes: 0,
            residual_bytes: 0,
            total_bytes: 0,
        });
        if entry.manager == "orphan" && manager_tag != "orphan" {
            entry.manager = manager_tag;
        }
        if !entry.artifacts.iter().any(|a| a.path == art.path) {
            entry.residual_bytes = entry.residual_bytes.saturating_add(art.size_bytes);
            entry.total_bytes = entry.residual_bytes;
            entry.artifacts.push(art);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_app_footprints(
    mut inv: AppsInventory,
    managers: &[Box<dyn PackageManager>],
    paths: &SystemPaths,
    config: &Config,
    guard: &SafetyGuard,
    runner: &dyn CommandRunner,
    deep: bool,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(AppsScanProgress),
) -> Option<Vec<AppFootprint>> {
    let mut footprints: BTreeMap<String, AppFootprint> = BTreeMap::new();
    collect_orphan_footprints(&inv, paths, guard, &mut footprints);

    let residual_index = ResidualIndex::build(paths, config, deep, cancel);
    if cancel.load(Ordering::Relaxed) {
        return None;
    }

    let query_groups = std::mem::take(&mut inv.query_groups);
    let groups: Vec<(String, Vec<String>)> = query_groups.into_iter().collect();
    let total = groups.len().max(1);
    for (idx, (group_key, query_names)) in groups.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let label = query_names
            .first()
            .cloned()
            .unwrap_or_else(|| group_key.clone());
        if idx % 5 == 0 || idx + 1 == total {
            on_progress(AppsScanProgress {
                current_label: label.clone(),
                scanned: idx + 1,
                total,
            });
        }
        if query_names.is_empty() {
            continue;
        }
        let pkgs = resolve_packages_cached(
            &query_names,
            managers,
            &inv.batch_by_key,
            &inv.batch_loaded_mgrs,
            &inv.bridged_terms,
            inv.flatpak_apps.as_deref(),
            inv.snap_list.as_deref(),
            &inv.standalone_index,
            runner,
            paths,
        );

        let primary_pkg = pkgs.first().cloned();
        let manager_label = if pkgs.is_empty() {
            "native".to_string()
        } else {
            let mut mgrs: Vec<&str> = pkgs.iter().map(|p| p.manager).collect();
            mgrs.sort_unstable();
            mgrs.dedup();
            mgrs.join(",")
        };
        let mut query = ScanQuery::from_packages(&label, &pkgs);
        if let Some(extra_terms) = inv.matched_dir_terms.get(&group_key) {
            for t in extra_terms {
                if !query.terms.contains(t) {
                    query.terms.push(t.clone());
                }
            }
        }
        let Ok(scan) =
            scan_package_residuals_with_index(&query, &residual_index, paths, config, guard, deep)
        else {
            continue;
        };

        let mut artifacts = scan.artifacts;
        for pkg in &pkgs {
            for sp in &pkg.standalone_paths {
                if !artifacts.iter().any(|a| &a.path == sp) && guard.check_deletable(sp).is_ok() {
                    artifacts.push(Artifact {
                        category: ArtifactCategory::Binary,
                        path: sp.clone(),
                        size_bytes: path_size(sp),
                        reason: "Standalone application binary / directory".into(),
                    });
                }
            }
        }

        let is_desktop_candidate = pkgs.iter().any(|p| {
            inv.desktop_app_candidates
                .contains(&(p.manager, p.canonical_id.clone()))
        });

        if artifacts.is_empty() && primary_pkg.is_none() {
            continue;
        }
        if artifacts.is_empty()
            && !is_desktop_candidate
            && primary_pkg
                .as_ref()
                .is_some_and(|p| p.manager != "flatpak" && p.manager != "snap")
        {
            continue;
        }

        let canonical_key = primary_pkg
            .as_ref()
            .map(|p| format!("app:{}", p.canonical_id.to_ascii_lowercase()))
            .unwrap_or_else(|| format!("app:{}", label.to_ascii_lowercase()));

        // Merge into an existing footprint if canonical_key matches OR any installed package overlaps
        let matching_existing_key = if footprints.contains_key(&canonical_key) {
            Some(canonical_key.clone())
        } else {
            footprints
                .iter()
                .find(|(_, fp)| {
                    !fp.is_orphan
                        && fp.packages.iter().any(|ep| {
                            pkgs.iter().any(|p| {
                                p.manager == ep.manager && p.canonical_id == ep.canonical_id
                            })
                        })
                })
                .map(|(k, _)| k.clone())
        };

        if let Some(existing_key) = matching_existing_key
            && let Some(existing) = footprints.get_mut(&existing_key)
        {
            merge_footprint_entry(existing, pkgs, artifacts);
        } else {
            let display = primary_pkg
                .as_ref()
                .map(|p| p.canonical_id.clone())
                .unwrap_or(label);
            let pkg_bytes = pkgs
                .iter()
                .fold(0u64, |acc, p| acc.saturating_add(p.installed_size_bytes));
            let residual_bytes = artifacts
                .iter()
                .fold(0u64, |acc, a| acc.saturating_add(a.size_bytes));
            let total_bytes = pkg_bytes.saturating_add(residual_bytes);
            footprints.insert(
                canonical_key,
                AppFootprint {
                    name: display,
                    manager: manager_label,
                    is_orphan: false,
                    packages: pkgs,
                    artifacts,
                    pkg_bytes,
                    residual_bytes,
                    total_bytes,
                },
            );
        }
    }

    let mut out: Vec<AppFootprint> = footprints.into_values().collect();
    out.sort_by(|a, b| {
        b.total_bytes
            .cmp(&a.total_bytes)
            .then_with(|| a.name.cmp(&b.name))
    });
    Some(out)
}
