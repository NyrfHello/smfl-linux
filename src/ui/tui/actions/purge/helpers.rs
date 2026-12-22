use std::path::PathBuf;
use std::time::Duration;

use crate::paths::SystemPaths;
use crate::pkgmanager::{CommandRunner, RealCommandRunner, pacman};
use crate::process::{RunningProcess, find_running_processes, stop_processes};
use crate::safety::SafetyGuard;
use crate::scanner::ScanQuery;
use crate::scanner::references::{
    ConfigReference, ExternalWritersIndex, clean_mimeapps_references,
    scan_config_references_with_writers,
};
use crate::ui::tui::model::{Popup, TuiState};
use crate::ui::tui::scanner_bg::AppFootprint;

use crate::error::Result;

pub(in crate::ui::tui) fn collect_purge_preflight(
    apps: &[AppFootprint],
    app_names: &[String],
    paths: &SystemPaths,
) -> (Vec<RunningProcess>, Vec<String>, Vec<String>) {
    let runner = RealCommandRunner::from_paths(paths);
    let mut terms_set = std::collections::BTreeSet::new();
    let mut pacman_ids = Vec::new();
    for app in apps.iter().filter(|a| app_names.contains(&a.name)) {
        let q = ScanQuery::from_packages(&app.name, &app.packages);
        for t in q.terms {
            terms_set.insert(t);
        }
        for p in &app.packages {
            if p.manager == "pacman" && !pacman_ids.contains(&p.canonical_id) {
                pacman_ids.push(p.canonical_id.clone());
            }
        }
    }
    if terms_set.is_empty() {
        for n in app_names {
            terms_set.insert(n.clone());
        }
    }
    let terms: Vec<String> = terms_set.into_iter().collect();
    let procs = find_running_processes(&terms, &runner);
    let mut required_by = Vec::new();
    let mut removal_preview = Vec::new();
    for pac_id in &pacman_ids {
        for req in pacman::query_required_by(pac_id, &runner) {
            if !required_by.contains(&req) {
                required_by.push(req);
            }
        }
        for item in pacman::preview_remove(pac_id, &runner) {
            if !removal_preview.contains(&item) {
                removal_preview.push(item);
            }
        }
    }
    (procs, required_by, removal_preview)
}

pub(in crate::ui::tui) fn collect_purge_config_refs(
    apps: &[AppFootprint],
    app_names: &[String],
    paths: &SystemPaths,
) -> Vec<ConfigReference> {
    let writers = ExternalWritersIndex::build(paths);
    let mut references: Vec<ConfigReference> = Vec::new();
    for app in apps.iter().filter(|a| app_names.contains(&a.name)) {
        let q = ScanQuery::from_packages(&app.name, &app.packages);
        for r in scan_config_references_with_writers(&q, paths, &writers) {
            if !references.iter().any(|existing| {
                existing.path == r.path
                    && existing.line_number == r.line_number
                    && existing.line_preview == r.line_preview
            }) {
                references.push(r);
            }
        }
    }
    references
}

pub(in crate::ui::tui::actions) fn collect_purge_paths(
    app: &AppFootprint,
    purge_native: bool,
) -> Vec<PathBuf> {
    let has_non_standalone = app.packages.iter().any(|p| p.manager != "standalone");
    let include_standalone = purge_native || !has_non_standalone;

    let mut all_paths: Vec<PathBuf> = Vec::new();
    for art in &app.artifacts {
        if !include_standalone {
            let is_standalone_art = app
                .packages
                .iter()
                .filter(|p| p.manager == "standalone")
                .any(|p| p.standalone_paths.contains(&art.path));
            if is_standalone_art {
                continue;
            }
        }
        if !all_paths.contains(&art.path) {
            all_paths.push(art.path.clone());
        }
    }
    if include_standalone {
        for pkg in &app.packages {
            for sp in &pkg.standalone_paths {
                if !all_paths.contains(sp) {
                    all_paths.push(sp.clone());
                }
            }
        }
    }
    all_paths
}

pub(in crate::ui::tui::actions) fn stop_app_processes_after_backup(
    stop_procs: &[RunningProcess],
    apps: &[AppFootprint],
    runner: &dyn CommandRunner,
) -> Result<()> {
    if stop_procs.is_empty() {
        return Ok(());
    }
    let mut terms_set = std::collections::BTreeSet::new();
    for app in apps {
        for t in ScanQuery::from_packages(&app.name, &app.packages).terms {
            terms_set.insert(t);
        }
    }
    let terms: Vec<String> = terms_set.into_iter().collect();
    let stopped = stop_processes(stop_procs, &terms, runner)?;
    if !stopped.is_empty() {
        std::thread::sleep(Duration::from_millis(150));
    }
    Ok(())
}

pub(in crate::ui::tui::actions) fn retain_non_failed_manager_paths(
    paths_vec: &mut Vec<PathBuf>,
    failed_managers: &std::collections::BTreeSet<(&'static str, String)>,
    sys_paths: &SystemPaths,
) {
    if failed_managers.is_empty() {
        return;
    }
    let flatpak_dir = sys_paths.home.join(".var/app");
    let snap_dir = sys_paths.home.join("snap");
    paths_vec.retain(|p| {
        !failed_managers.iter().any(|(mgr, cid)| match *mgr {
            "flatpak" => p.starts_with(flatpak_dir.join(cid)),
            "snap" => p.starts_with(snap_dir.join(cid)),
            _ => false,
        })
    });
}

pub(in crate::ui::tui::actions) fn retain_only_standalone_paths(
    paths_vec: &mut Vec<PathBuf>,
    app: &AppFootprint,
) {
    let standalone: Vec<&PathBuf> = app
        .packages
        .iter()
        .filter(|p| p.manager == "standalone")
        .flat_map(|p| p.standalone_paths.iter())
        .collect();
    paths_vec.retain(|p| standalone.iter().any(|sp| p.starts_with(sp)));
}

pub(in crate::ui::tui::actions) fn apply_mime_cleanup_for_apps(
    apps: &[&AppFootprint],
    mut remaining_refs: Vec<ConfigReference>,
    clean_mimeapps: bool,
    show_remaining_popup: bool,
    paths: &SystemPaths,
    guard: &SafetyGuard,
    state: &mut TuiState,
) -> Option<String> {
    if clean_mimeapps {
        let mut mime_paths: Vec<PathBuf> = Vec::new();
        for r in remaining_refs.iter().filter(|r| r.is_mimeapps) {
            if !mime_paths.contains(&r.path) {
                mime_paths.push(r.path.clone());
            }
        }
        if mime_paths.is_empty() {
            mime_paths.push(paths.config_dir.join("mimeapps.list"));
        }
        let mut total_cleaned = 0usize;
        for mimeapps_path in &mime_paths {
            for app in apps {
                let scan_query = ScanQuery::from_packages(&app.name, &app.packages);
                match clean_mimeapps_references(mimeapps_path, &scan_query, guard) {
                    Ok(cnt) => total_cleaned += cnt,
                    Err(err) => return Some(err.to_string()),
                }
            }
        }
        if total_cleaned > 0 {
            remaining_refs.retain(|r| !r.is_mimeapps);
            state
                .status_msg
                .push_str(&format!(" ({total_cleaned} mimeapps cleaned)"));
        }
    }
    if show_remaining_popup && !remaining_refs.is_empty() {
        let has_writers = remaining_refs.iter().any(|r| r.is_external_writer());
        let mut lines: Vec<String> = remaining_refs
            .iter()
            .take(6)
            .map(|r| r.format_display_line(paths))
            .collect();
        if remaining_refs.len() > 6 {
            lines.push(format!("... and {} more", remaining_refs.len() - 6));
        }
        let title = if has_writers {
            "Purge Complete: Active Writers & Config Refs"
        } else {
            "Purge Complete: Remaining Config Refs"
        };
        state.popup = Popup::Notice {
            title: title.into(),
            message: lines.join("\n"),
            is_error: false,
        };
    }
    None
}
