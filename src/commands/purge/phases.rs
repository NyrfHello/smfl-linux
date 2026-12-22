use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::time::Duration;

use crate::backup::{self, BackupOutcome};
use crate::commands::AppContext;
use crate::error::Result;
use crate::pkgmanager::standalone::find_path_executables;
use crate::pkgmanager::{
    InstalledPackage, find_matching_packages, pacman, preview_removal_targets,
    uninstall_via_manager,
};
use crate::process::{
    RunningProcess, find_running_processes, is_direct_process_match, stop_processes,
};
use crate::scanner::references::{
    ConfigReference, clean_mimeapps_references, scan_config_references,
};
use crate::scanner::{ScanQuery, scan_package_residuals};

pub(super) fn detect_and_report_running_processes<R: BufRead, W: Write>(
    terms: &[String],
    ctx: &mut AppContext<'_, R, W>,
) -> Result<Vec<RunningProcess>> {
    let running = find_running_processes(terms, ctx.runner);
    if running.is_empty() {
        return Ok(Vec::new());
    }

    let direct: Vec<_> = running
        .iter()
        .filter(|p| is_direct_process_match(p, terms))
        .cloned()
        .collect();
    let related: Vec<_> = running
        .iter()
        .filter(|p| !is_direct_process_match(p, terms))
        .cloned()
        .collect();

    if !direct.is_empty() {
        ctx.printer.warn(&format!(
            "Detected {} running process(es) matching '{}':",
            direct.len(),
            terms.first().map(String::as_str).unwrap_or("")
        ))?;
        for p in &direct {
            ctx.printer
                .substep(&format!("PID {} ({}) -> {}", p.pid, p.comm, p.cmdline))?;
        }
    }
    for p in &related {
        ctx.printer.warn(&format!(
            "Related cmdline match PID {} ({}) -> {} (left running; stop manually if needed)",
            p.pid, p.comm, p.cmdline
        ))?;
    }

    if !direct.is_empty() && ctx.opts.dry_run {
        ctx.printer.info(&format!(
            "[DRY RUN] Would offer to terminate {} running process(es) before removing files.",
            direct.len()
        ))?;
    }

    Ok(direct)
}

pub(super) fn stop_running_processes_after_backup<R: BufRead, W: Write>(
    direct: &[RunningProcess],
    terms: &[String],
    stop_attempted: &mut bool,
    ctx: &mut AppContext<'_, R, W>,
) -> Result<()> {
    if direct.is_empty() || ctx.opts.dry_run || *stop_attempted {
        return Ok(());
    }
    *stop_attempted = true;

    let confirm_stop = if ctx.should_confirm() {
        let palette = *ctx.printer.palette();
        crate::ui::prompt::ask_yes_no(
            ctx.reader,
            ctx.printer.writer_mut(),
            &format!(
                "Stop {} running process(es) with SIGTERM before uninstalling?",
                direct.len()
            ),
            false,
            &palette,
        )?
    } else {
        true
    };

    if confirm_stop {
        let stopped = stop_processes(direct, terms, ctx.runner)?;
        if !stopped.is_empty() {
            std::thread::sleep(Duration::from_millis(150));
            ctx.printer.substep(&format!(
                "Sent SIGTERM to PID(s): {}",
                stopped
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ))?;
        }
    }

    Ok(())
}

pub(super) fn run_native_uninstall_phase<R: BufRead, W: Write>(
    query_str: &str,
    skip_native: bool,
    installed: &[InstalledPackage],
    direct_procs: &[RunningProcess],
    proc_terms: &[String],
    stop_attempted: &mut bool,
    ctx: &mut AppContext<'_, R, W>,
) -> Result<()> {
    ctx.printer.phase(1, "Native Uninstallation")?;
    if skip_native {
        ctx.printer
            .substep("Skipped native package manager uninstall (--skip-native)")?;
        return Ok(());
    }
    if installed.is_empty() {
        ctx.printer
            .substep("No active native package found; scanning for leftover residuals.")?;
        return Ok(());
    }

    for pkg_entry in installed {
        if pkg_entry.manager == "pacman" {
            let req_by = pacman::query_required_by(&pkg_entry.canonical_id, ctx.runner);
            if !req_by.is_empty() {
                ctx.printer.warn(&format!(
                    "Package '{}' is Required By: {}",
                    pkg_entry.canonical_id,
                    req_by.join(", ")
                ))?;
            }
            let preview = preview_removal_targets(pkg_entry, ctx.runner);
            if !preview.is_empty() {
                ctx.printer.substep(&format!(
                    "Removal preview (pacman -Rs -p): {}",
                    preview.join(", ")
                ))?;
            }
        }

        let action_desc = if !pkg_entry.uninstall_cmd.is_empty() {
            pkg_entry.uninstall_cmd.join(" ")
        } else {
            pkg_entry
                .standalone_paths
                .iter()
                .map(|p| ctx.paths.display_path(p))
                .collect::<Vec<_>>()
                .join(", ")
        };

        let confirm_native = if ctx.opts.dry_run || !ctx.should_confirm() {
            true
        } else {
            let palette = *ctx.printer.palette();
            crate::ui::prompt::ask_yes_no(
                ctx.reader,
                ctx.printer.writer_mut(),
                &format!(
                    "Uninstall '{}' via {} ({action_desc})?",
                    pkg_entry.display_name, pkg_entry.manager
                ),
                true,
                &palette,
            )?
        };
        if confirm_native {
            if !ctx.opts.dry_run && ctx.should_backup() {
                if !pkg_entry.standalone_paths.is_empty()
                    && let BackupOutcome::Created(archive) = backup::create_backup_checked(
                        &format!("{query_str}-standalone"),
                        &pkg_entry.standalone_paths,
                        ctx.paths,
                    )?
                {
                    ctx.printer.plus(&format!(
                        "Creating safety rollback point in {}",
                        ctx.paths.display_path(&archive)
                    ))?;
                }
                if pkg_entry.manager == "snap" {
                    let snap_dir = ctx.paths.home.join("snap").join(&pkg_entry.canonical_id);
                    if std::fs::symlink_metadata(&snap_dir).is_ok()
                        && let BackupOutcome::Created(archive) = backup::create_backup_checked(
                            &format!("{query_str}-snap"),
                            std::slice::from_ref(&snap_dir),
                            ctx.paths,
                        )?
                    {
                        ctx.printer.plus(&format!(
                            "Creating safety rollback point in {}",
                            ctx.paths.display_path(&archive)
                        ))?;
                    }
                }
            }
            if !ctx.opts.dry_run && !direct_procs.is_empty() {
                stop_running_processes_after_backup(direct_procs, proc_terms, stop_attempted, ctx)?;
            }
            let status_msg =
                uninstall_via_manager(pkg_entry, ctx.runner, ctx.guard, ctx.opts.dry_run)?;
            ctx.printer.substep(&format!("{status_msg} ... [DONE]"))?;
        } else {
            ctx.printer.substep(&format!(
                "Skipped native uninstall for {} ({})",
                pkg_entry.canonical_id, pkg_entry.manager
            ))?;
        }
    }
    Ok(())
}

pub(super) fn handle_config_references<R: BufRead, W: Write>(
    query_str: &str,
    scan_query: &ScanQuery,
    refs: &[ConfigReference],
    ctx: &mut AppContext<'_, R, W>,
) -> Result<()> {
    if refs.is_empty() {
        return Ok(());
    }

    let mime_refs: Vec<_> = refs.iter().filter(|r| r.is_mimeapps).collect();
    let manual_refs: Vec<_> = refs.iter().filter(|r| !r.is_mimeapps).collect();

    if !mime_refs.is_empty() {
        let mut mime_paths: Vec<PathBuf> = Vec::new();
        for r in &mime_refs {
            if !mime_paths.contains(&r.path) {
                mime_paths.push(r.path.clone());
            }
        }
        let mime_display: Vec<String> = mime_paths
            .iter()
            .map(|p| ctx.paths.display_path(p))
            .collect();
        ctx.printer.warn(&format!(
            "Found {} handler entry/entries in {}:",
            mime_refs.len(),
            mime_display.join(", ")
        ))?;
        for r in &mime_refs {
            ctx.printer.substep(&format!(
                "{}:{} -> {}",
                ctx.paths.display_path(&r.path),
                r.line_number,
                r.line_preview
            ))?;
        }
        if ctx.opts.dry_run {
            ctx.printer.info(&format!(
                "[DRY RUN] Would clean {} handler entry/entries from {}",
                mime_refs.len(),
                mime_display.join(", ")
            ))?;
        } else {
            let clean = if ctx.should_confirm() {
                let palette = *ctx.printer.palette();
                crate::ui::prompt::ask_yes_no(
                    ctx.reader,
                    ctx.printer.writer_mut(),
                    &format!(
                        "Remove matching '{}' handler entries from {}?",
                        query_str,
                        mime_display.join(", ")
                    ),
                    false,
                    &palette,
                )?
            } else {
                true
            };
            if clean {
                if ctx.should_backup()
                    && let BackupOutcome::Created(arc) = backup::create_backup_checked(
                        &format!("{query_str}-mimeapps"),
                        &mime_paths,
                        ctx.paths,
                    )?
                {
                    ctx.printer.plus(&format!(
                        "Backed up mimeapps.list to {}",
                        ctx.paths.display_path(&arc)
                    ))?;
                }
                for mimeapps_path in &mime_paths {
                    match clean_mimeapps_references(mimeapps_path, scan_query, ctx.guard) {
                        Ok(removed) if removed > 0 => {
                            ctx.printer.plus(&format!(
                                "Removed {removed} handler entry/entries from {}",
                                ctx.paths.display_path(mimeapps_path)
                            ))?;
                        }
                        Ok(_) => {}
                        Err(err) => ctx.printer.warn(&err.to_string())?,
                    }
                }
            }
        }
    }

    let (writer_refs, shell_refs): (Vec<_>, Vec<_>) = manual_refs
        .into_iter()
        .partition(|r| r.is_external_writer());

    if !writer_refs.is_empty() {
        ctx.printer.warn(
            "Found generator/extension references that may recreate deleted files (disable manually):",
        )?;
        for r in writer_refs {
            ctx.printer.substep(&r.format_display_line(ctx.paths))?;
        }
    }

    if !shell_refs.is_empty() {
        ctx.printer
            .warn("Found references in shell/WM configs (review manually; never auto-deleted):")?;
        for r in shell_refs {
            ctx.printer.substep(&r.format_display_line(ctx.paths))?;
        }
    }

    Ok(())
}

pub(super) fn verify_clean_purge<R: BufRead, W: Write>(
    query_str: &str,
    scan_query: &ScanQuery,
    skip_native: bool,
    _initially_installed: &[InstalledPackage],
    ctx: &mut AppContext<'_, R, W>,
) -> Result<()> {
    ctx.printer.phase(3, "Verification")?;

    let rem_pkgs = if skip_native {
        Vec::new()
    } else {
        find_matching_packages(query_str, ctx.runner, ctx.paths)
    };
    let rem_which = find_path_executables(query_str, ctx.paths);
    let rem_scan =
        scan_package_residuals(scan_query, ctx.paths, ctx.config, ctx.guard, ctx.opts.deep)?;
    let rem_refs = scan_config_references(scan_query, ctx.paths);

    if rem_pkgs.is_empty()
        && rem_which.is_empty()
        && rem_scan.artifacts.is_empty()
        && rem_refs.is_empty()
    {
        ctx.printer.success(&format!(
            "Verification clean: no packages, $PATH executables, residuals, or config references remain for '{query_str}'."
        ))?;
        return Ok(());
    }

    for p in &rem_pkgs {
        ctx.printer.warn(&format!(
            "Remaining package: {}:{}",
            p.manager, p.canonical_id
        ))?;
    }
    for bin in &rem_which {
        ctx.printer.warn(&format!(
            "Remaining $PATH binary: {}",
            ctx.paths.display_path(bin)
        ))?;
    }
    for art in &rem_scan.artifacts {
        ctx.printer.warn(&format!(
            "Remaining {} path: {}",
            art.category.label(),
            ctx.paths.display_path(&art.path)
        ))?;
    }
    for r in &rem_refs {
        ctx.printer.substep(&format!(
            "Remaining config ref: {}",
            r.format_display_line(ctx.paths)
        ))?;
    }

    Ok(())
}
