use std::io::{BufRead, Write};

use crate::commands::{
    AppContext, perform_backup_if_enabled, remove_selected_paths, render_artifacts_and_tree,
    select_artifacts,
};
use crate::disktree::size::format_bytes;
use crate::error::Result;
use crate::pkgmanager::find_matching_packages;
use crate::pkgmanager::pacman;
use crate::pkgmanager::standalone::find_path_executables;
use crate::safety::SafetyGuard;
use crate::scanner::references::scan_config_references;
use crate::scanner::{ScanQuery, scan_package_residuals};

mod phases;
#[cfg(test)]
mod tests;

use phases::{
    detect_and_report_running_processes, handle_config_references, run_native_uninstall_phase,
    stop_running_processes_after_backup, verify_clean_purge,
};

pub fn execute<R: BufRead, W: Write>(
    pkg: &str,
    skip_native: bool,
    ctx: &mut AppContext<'_, R, W>,
) -> Result<()> {
    let query_str = SafetyGuard::validate_package_query(pkg)?;

    ctx.printer
        .banner(&format!("SMFL v{}", env!("CARGO_PKG_VERSION")))?;

    // Layer 1: Identify every installation source
    let installed = if skip_native {
        Vec::new()
    } else {
        find_matching_packages(query_str, ctx.runner, ctx.paths)
    };
    let scan_query = ScanQuery::from_packages(query_str, &installed);
    let which_hits = find_path_executables(query_str, ctx.paths);

    let target_desc = if installed.is_empty() {
        format!("{query_str} (Residual scan mode)")
    } else {
        let mgrs: Vec<&str> = installed.iter().map(|p| p.manager).collect();
        format!("{query_str} (Detected via {})", mgrs.join(", "))
    };
    ctx.printer.line(&format!("Target: {target_desc}"))?;
    if !which_hits.is_empty() {
        let joined = which_hits
            .iter()
            .map(|p| ctx.paths.display_path(p))
            .collect::<Vec<_>>()
            .join(", ");
        ctx.printer
            .substep(&format!("$PATH executables: {joined}"))?;
    }
    if !skip_native && installed.is_empty() {
        let fuzzy_pkgs = pacman::search_packages(query_str, ctx.runner);
        if !fuzzy_pkgs.is_empty() {
            ctx.printer.substep(&format!(
                "Related pacman -Qs matches: {}",
                fuzzy_pkgs.join(", ")
            ))?;
        }
    }
    ctx.printer.separator()?;

    // Pre-flight external generator / extension warnings before removing anything
    let initial_refs = scan_config_references(&scan_query, ctx.paths);
    let writer_refs: Vec<_> = initial_refs
        .iter()
        .filter(|r| r.is_external_writer())
        .collect();
    if !writer_refs.is_empty() {
        ctx.printer.warn(&format!(
            "Detected {} active generator/extension writer(s) — deleted files may return unless disabled:",
            writer_refs.len()
        ))?;
        for r in writer_refs {
            ctx.printer.substep(&r.format_display_line(ctx.paths))?;
        }
    }

    // Layer 2: Detect running processes up front (deferred SIGTERM until confirmed & backed up)
    let direct_procs = detect_and_report_running_processes(&scan_query.terms, ctx)?;
    let mut stop_attempted = false;

    // Layer 3: Native package removal (backup standalone paths cleanly BEFORE stopping/uninstalling;
    // residual archives are deferred until Phase 2 selection so aborted purges leave no unused archives).
    run_native_uninstall_phase(
        query_str,
        skip_native,
        &installed,
        &direct_procs,
        &scan_query.terms,
        &mut stop_attempted,
        ctx,
    )?;

    // Layer 4 & Layer 5 (Part A): XDG, AUR caches, fish completions, desktop & autostart scan
    ctx.printer
        .phase(2, "Deep Scanning Residual Artifacts...")?;
    let scan_result =
        scan_package_residuals(&scan_query, ctx.paths, ctx.config, ctx.guard, ctx.opts.deep)?;

    if ctx.opts.verbose {
        for (path, reason) in &scan_result.skipped_protected {
            ctx.printer.substep(&format!(
                "[safelist] Skipped {} ({reason})",
                ctx.paths.display_path(path)
            ))?;
        }
    }

    if scan_result.artifacts.is_empty() {
        ctx.printer.info(&format!(
            "No leftover residual files found for '{query_str}'."
        ))?;
    } else {
        ctx.printer.warn(&format!(
            "Found {} leftover path(s) related to '{query_str}':",
            scan_result.artifacts.len()
        ))?;
        let total_bytes = render_artifacts_and_tree(query_str, &scan_result.artifacts, ctx)?;
        if ctx.opts.dry_run {
            ctx.printer
                .info("[DRY RUN] Simulation complete. No files were deleted.")?;
        } else {
            let total_human = format_bytes(total_bytes);
            let selected = select_artifacts(&scan_result.artifacts, &total_human, ctx)?;
            if selected.is_empty() {
                ctx.printer.warn("Aborted. No files were modified.")?;
            } else {
                perform_backup_if_enabled(query_str, &selected, ctx.should_backup(), ctx)?;
                if !stop_attempted && !direct_procs.is_empty() {
                    stop_running_processes_after_backup(
                        &direct_procs,
                        &scan_query.terms,
                        &mut stop_attempted,
                        ctx,
                    )?;
                }
                let reclaimed = remove_selected_paths(&selected, ctx)?;
                ctx.printer.success(&format!(
                    "Complete! Reclaimed {} of disk space. System is clean.",
                    format_bytes(reclaimed)
                ))?;
            }
        }
    }

    // Layer 5 (Part B): Audit mimeapps.list handlers and shell/WM/generator/extension references
    let current_refs = if ctx.opts.dry_run {
        initial_refs
    } else {
        scan_config_references(&scan_query, ctx.paths)
    };
    handle_config_references(query_str, &scan_query, &current_refs, ctx)?;

    // Layer 6: Verify nothing remains
    if !ctx.opts.dry_run {
        verify_clean_purge(query_str, &scan_query, skip_native, &installed, ctx)?;
    }

    Ok(())
}
