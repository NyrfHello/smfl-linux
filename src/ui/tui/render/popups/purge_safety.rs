use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::paths::SystemPaths;
use crate::pkgmanager::is_effective_root;
use crate::process::RunningProcess;
use crate::scanner::references::ConfigReference;
use crate::ui::tui::scanner_bg::AppFootprint;

use super::super::TuiTheme;

pub(super) const SUDO_NOTICE: &str =
    "Uses sudo: smfl never reads passwords; pauses TUI for native sudo.";

pub(super) fn apps_need_sudo(
    apps: &[&AppFootprint],
    purge_native: bool,
    paths: &SystemPaths,
) -> bool {
    if is_effective_root() {
        return false;
    }
    let needs_system_path_sudo = |p: &std::path::Path| {
        let usr_local = paths.system_local_bin.parent();
        p.starts_with(&paths.system_etc)
            || p.starts_with(&paths.system_opt)
            || p.starts_with(&paths.system_var)
            || p.starts_with(&paths.system_usr_share)
            || usr_local.is_some_and(|local| p.starts_with(local))
    };
    if purge_native
        && apps.iter().any(|a| {
            a.packages.iter().any(|p| {
                p.manager != "standalone"
                    && (p.uninstall_cmd.first().map(String::as_str) == Some("sudo")
                        || matches!(
                            p.manager,
                            "pacman" | "apt" | "dnf" | "zypper" | "snap" | "aur"
                        ))
            })
        })
    {
        return true;
    }
    apps.iter().any(|a| {
        let has_non_standalone = a.packages.iter().any(|p| p.manager != "standalone");
        a.artifacts
            .iter()
            .any(|art| needs_system_path_sudo(&art.path))
            || ((purge_native || !has_non_standalone)
                && a.packages
                    .iter()
                    .flat_map(|p| p.standalone_paths.iter())
                    .any(|sp| needs_system_path_sudo(sp)))
    })
}

pub(super) fn sudo_commands_preview(apps: &[&AppFootprint], purge_native: bool) -> Option<String> {
    if !purge_native || is_effective_root() {
        return None;
    }
    let cmds: Vec<String> = apps
        .iter()
        .flat_map(|a| a.packages.iter())
        .filter(|p| {
            p.manager != "standalone"
                && !p.uninstall_cmd.is_empty()
                && (p.uninstall_cmd.first().map(String::as_str) == Some("sudo")
                    || matches!(
                        p.manager,
                        "pacman" | "apt" | "dnf" | "zypper" | "snap" | "aur"
                    ))
        })
        .map(|p| p.uninstall_cmd.join(" "))
        .collect();
    if cmds.is_empty() {
        return None;
    }
    if cmds.len() == 1 {
        Some(cmds[0].clone())
    } else {
        Some(format!("{} (+{} more)", cmds[0], cmds.len() - 1))
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn push_purge_safety_lines(
    lines: &mut Vec<Line<'_>>,
    theme: &TuiTheme,
    paths: &SystemPaths,
    purge_native: bool,
    needs_sudo: bool,
    sudo_cmd_preview: Option<&str>,
    required_by: &[String],
    removal_preview: &[String],
    backup_str: &str,
    running_procs: &[RunningProcess],
    stop_running: bool,
    references: &[ConfigReference],
    clean_mimeapps: bool,
) {
    if purge_native && !required_by.is_empty() {
        lines.push(Line::styled(
            format!("WARNING Required By: {}", required_by.join(", ")),
            Style::default()
                .fg(theme.danger)
                .add_modifier(Modifier::BOLD),
        ));
    }
    if purge_native && !removal_preview.is_empty() {
        let preview = removal_preview.iter().take(4).cloned().collect::<Vec<_>>();
        let more = if removal_preview.len() > 4 {
            format!(" (+{} more)", removal_preview.len() - 4)
        } else {
            String::new()
        };
        lines.push(Line::styled(
            format!("Pkg removal preview: {}{}", preview.join(", "), more),
            Style::default().fg(theme.warn),
        ));
    }
    lines.push(Line::from(format!(
        "Rollback .tar.gz backup: {backup_str} (press 'b' to toggle)"
    )));
    if !running_procs.is_empty() {
        let stop_str = if stop_running {
            "ON (SIGTERM after backup)"
        } else {
            "OFF (leave running)"
        };
        lines.push(Line::from(Span::styled(
            format!(
                "Running processes ({}): stop = {stop_str} (press 'k' to toggle)",
                running_procs.len()
            ),
            Style::default().fg(theme.warn),
        )));
        for proc_info in running_procs.iter().take(2) {
            lines.push(Line::from(Span::styled(
                format!(
                    "  PID {} ({}) {}",
                    proc_info.pid, proc_info.comm, proc_info.cmdline
                ),
                Style::default().fg(theme.dim),
            )));
        }
        if running_procs.len() > 2 {
            lines.push(Line::from(Span::styled(
                format!("  ... +{} more process(es)", running_procs.len() - 2),
                Style::default().fg(theme.dim),
            )));
        }
    }
    let mime_count = references.iter().filter(|r| r.is_mimeapps).count();
    if mime_count > 0 {
        let mime_str = if clean_mimeapps { "ON" } else { "OFF" };
        lines.push(Line::from(format!(
            "Clean mimeapps.list handlers ({mime_count}): {mime_str} (press 'r' to toggle)"
        )));
    }
    let writer_refs: Vec<&ConfigReference> = references
        .iter()
        .filter(|r| r.is_external_writer())
        .collect();
    if !writer_refs.is_empty() {
        lines.push(Line::styled(
            format!(
                "WARNING External writer(s) ({}): files may return unless disabled!",
                writer_refs.len()
            ),
            Style::default().fg(theme.warn).add_modifier(Modifier::BOLD),
        ));
        for r in writer_refs.iter().take(2) {
            let formatted = format!("  {}", r.format_display_line(paths));
            let clipped = if formatted.chars().count() > 72 {
                let head: String = formatted.chars().take(69).collect();
                format!("{head}...")
            } else {
                formatted
            };
            lines.push(Line::styled(clipped, Style::default().fg(theme.accent)));
        }
        if writer_refs.len() > 2 {
            lines.push(Line::styled(
                format!("  ... (+{} more writer ref(s))", writer_refs.len() - 2),
                Style::default().fg(theme.dim),
            ));
        }
    }
    let shell_count = references
        .len()
        .saturating_sub(mime_count + writer_refs.len());
    if shell_count > 0 {
        lines.push(Line::from(format!(
            "Shell/WM config refs: {shell_count} found (listed after purge)"
        )));
    }
    if needs_sudo {
        lines.push(Line::styled(SUDO_NOTICE, Style::default().fg(theme.warn)));
        if let Some(cmd) = sudo_cmd_preview {
            lines.push(Line::styled(
                format!("Command: {cmd}"),
                Style::default().fg(theme.dim),
            ));
        }
    }
}
