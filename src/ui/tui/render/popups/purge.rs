use std::path::PathBuf;

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

use crate::disktree::size::format_bytes;
use crate::pkgmanager::format_sudo_rm_preview;
use crate::process::RunningProcess;
use crate::scanner::references::ConfigReference;
use crate::ui::tui::model::TuiState;
use crate::ui::tui::scanner_bg::AppFootprint;

use super::super::TuiTheme;
use super::purge_safety::{
    SUDO_NOTICE, apps_need_sudo, push_purge_safety_lines, sudo_commands_preview,
};
use super::{render_confirm_popup, wrapped_popup_rect};

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_confirm_purge_app(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    theme: &TuiTheme,
    is_plain: bool,
    app: &AppFootprint,
    confirm_yes: bool,
    purge_native: bool,
    running_procs: &[RunningProcess],
    stop_running: bool,
    references: &[ConfigReference],
    required_by: &[String],
    removal_preview: &[String],
    clean_mimeapps: bool,
    scroll: usize,
) {
    let has_non_standalone = app.packages.iter().any(|p| p.manager != "standalone");
    let title = if has_non_standalone && !purge_native {
        format!(" Clean App Files: {} ", app.name)
    } else {
        format!(" Purge Application: {} ", app.name)
    };
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.warn));
    let backup_str = if state.auto_backup { "ON" } else { "OFF" };
    let no_style = if !confirm_yes {
        theme.selected_style(is_plain)
    } else {
        Style::default().fg(theme.fg)
    };
    let yes_style = if confirm_yes {
        theme.selected_style(is_plain)
    } else {
        Style::default().fg(theme.danger)
    };
    let pkg_note = if !has_non_standalone {
        if app.packages.is_empty() {
            "Orphaned residual entries only".to_string()
        } else {
            "Standalone binary / AppImage + residuals".to_string()
        }
    } else {
        let desc = app
            .packages
            .iter()
            .filter(|p| p.manager != "standalone")
            .map(|p| format!("{}:{}", p.manager, p.canonical_id))
            .collect::<Vec<_>>()
            .join(", ");
        let mode = if purge_native {
            "WILL ALSO UNINSTALL via pkg manager (press 'm' for files-only)"
        } else {
            "files-only rm (press 'm' to also run pkg manager)"
        };
        format!("Packages ({desc}): {mode}")
    };
    let mut lines = vec![
        Line::from(pkg_note),
        Line::from(if app.pkg_bytes > 0 {
            format!(
                "Matched user/app paths: {} ({}) | System pkg: {}",
                app.artifacts.len(),
                format_bytes(app.residual_bytes),
                format_bytes(app.pkg_bytes)
            )
        } else {
            format!(
                "Matched user/app paths: {} ({})",
                app.artifacts.len(),
                format_bytes(app.total_bytes)
            )
        }),
    ];
    if !app.artifacts.is_empty() {
        const MAX_ARTS: usize = 4;
        let start = scroll.min(app.artifacts.len().saturating_sub(MAX_ARTS));
        let end = (start + MAX_ARTS).min(app.artifacts.len());
        for art in &app.artifacts[start..end] {
            lines.push(Line::styled(
                format!(
                    "  [{:<7}] {} ({})",
                    art.category.label(),
                    state.paths.display_path(&art.path),
                    format_bytes(art.size_bytes)
                ),
                Style::default().fg(theme.dim),
            ));
        }
        if app.artifacts.len() > MAX_ARTS {
            lines.push(Line::styled(
                format!(
                    "  ... showing {}..{} of {} (↑↓/j/PgUpDn scroll)",
                    start + 1,
                    end,
                    app.artifacts.len()
                ),
                Style::default().fg(theme.dim),
            ));
        }
    }
    let needs_sudo = apps_need_sudo(&[app], purge_native, &state.paths);
    let sudo_cmd = sudo_commands_preview(&[app], purge_native);
    push_purge_safety_lines(
        &mut lines,
        theme,
        &state.paths,
        purge_native,
        needs_sudo,
        sudo_cmd.as_deref(),
        required_by,
        removal_preview,
        backup_str,
        running_procs,
        stop_running,
        references,
        clean_mimeapps,
    );
    let confirm_label = if has_non_standalone && !purge_native {
        " [ Yes, Clean Files ] "
    } else if has_non_standalone {
        " [ Yes, Uninstall & Purge ] "
    } else {
        " [ Yes, Purge ] "
    };
    let buttons = Line::from(vec![
        Span::raw("   "),
        Span::styled(" [ No ] ", no_style),
        Span::raw("   "),
        Span::styled(confirm_label, yes_style),
    ]);
    render_purge_modal_with_pinned_buttons(frame, area, block, theme, lines, buttons, 13);
}

fn render_purge_modal_with_pinned_buttons<'a>(
    frame: &mut Frame<'_>,
    area: Rect,
    block: Block<'a>,
    theme: &TuiTheme,
    body_lines: Vec<Line<'a>>,
    buttons_line: Line<'a>,
    min_h: u16,
) {
    let mut sizing_lines = body_lines.clone();
    sizing_lines.push(Line::from(""));
    sizing_lines.push(buttons_line.clone());
    let rect = wrapped_popup_rect(78, &sizing_lines, min_h, area);
    let inner = block.inner(rect);
    frame.render_widget(Clear, rect);
    frame.render_widget(block.style(Style::default().fg(theme.fg)), rect);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(2)])
        .split(inner);
    frame.render_widget(
        Paragraph::new(body_lines)
            .wrap(Wrap { trim: true })
            .style(Style::default().fg(theme.fg)),
        chunks[0],
    );
    frame.render_widget(
        Paragraph::new(vec![Line::from(""), buttons_line]).style(Style::default().fg(theme.fg)),
        chunks[1],
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_confirm_purge_batch(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    theme: &TuiTheme,
    is_plain: bool,
    apps: &[AppFootprint],
    confirm_yes: bool,
    purge_native: bool,
    running_procs: &[RunningProcess],
    stop_running: bool,
    references: &[ConfigReference],
    required_by: &[String],
    removal_preview: &[String],
    clean_mimeapps: bool,
    scroll: usize,
) {
    let has_non_standalone = apps
        .iter()
        .any(|a| a.packages.iter().any(|p| p.manager != "standalone"));
    let block = Block::default()
        .title(format!(" Batch Purge {} Applications ", apps.len()))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.warn));
    let total_res: u64 = apps.iter().map(|a| a.residual_bytes).sum();
    let total_pkg: u64 = apps.iter().map(|a| a.pkg_bytes).sum();
    let backup_str = if state.auto_backup { "ON" } else { "OFF" };
    let no_style = if !confirm_yes {
        theme.selected_style(is_plain)
    } else {
        Style::default().fg(theme.fg)
    };
    let yes_style = if confirm_yes {
        theme.selected_style(is_plain)
    } else {
        Style::default().fg(theme.danger)
    };
    let mut lines = vec![Line::from(format!(
        "Selected {} app(s): residuals {} | system pkgs {}",
        apps.len(),
        format_bytes(total_res),
        format_bytes(total_pkg)
    ))];
    const MAX_APPS: usize = 5;
    let start = scroll.min(apps.len().saturating_sub(MAX_APPS));
    let end = (start + MAX_APPS).min(apps.len());
    for a in &apps[start..end] {
        lines.push(Line::styled(
            format!(
                "  - {} [{}] ({})",
                a.name,
                a.manager,
                format_bytes(a.total_bytes)
            ),
            Style::default().fg(theme.dim),
        ));
    }
    if apps.len() > MAX_APPS {
        lines.push(Line::styled(
            format!(
                "  ... showing {}..{} of {} (↑↓/j/PgUpDn scroll)",
                start + 1,
                end,
                apps.len()
            ),
            Style::default().fg(theme.dim),
        ));
    }
    if has_non_standalone {
        let mode = if purge_native {
            "ON (uninstall via pkg manager)"
        } else {
            "OFF (files-only rm)"
        };
        lines.push(Line::from(format!(
            "Uninstall native/sandbox packages: {mode} (press 'm' to toggle)"
        )));
    }
    let app_refs: Vec<&AppFootprint> = apps.iter().collect();
    let needs_sudo = apps_need_sudo(&app_refs, purge_native, &state.paths);
    let sudo_cmd = sudo_commands_preview(&app_refs, purge_native);
    push_purge_safety_lines(
        &mut lines,
        theme,
        &state.paths,
        purge_native,
        needs_sudo,
        sudo_cmd.as_deref(),
        required_by,
        removal_preview,
        backup_str,
        running_procs,
        stop_running,
        references,
        clean_mimeapps,
    );
    let buttons = Line::from(vec![
        Span::raw("   "),
        Span::styled(" [ No ] ", no_style),
        Span::raw("   "),
        Span::styled(" [ Yes, Purge Selected ] ", yes_style),
    ]);
    render_purge_modal_with_pinned_buttons(frame, area, block, theme, lines, buttons, 12);
}

pub(super) fn draw_confirm_sudo_remove(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    theme: &TuiTheme,
    is_plain: bool,
    targets: &[PathBuf],
    confirm_yes: bool,
    scroll: usize,
) {
    let cmd_preview = format_sudo_rm_preview(targets);
    let mut lines = vec![
        Line::from(format!(
            "Remove {} root-owned path(s) with sudo?",
            targets.len()
        )),
        Line::styled(SUDO_NOTICE, Style::default().fg(theme.warn)),
        Line::styled(
            format!("Command: {cmd_preview}"),
            Style::default().fg(theme.dim),
        ),
        Line::styled(
            "Pressing No skips these paths safely (other cleanup is saved).",
            Style::default().fg(theme.dim),
        ),
    ];
    let labels: Vec<String> = targets
        .iter()
        .map(|p| state.paths.display_path(p))
        .collect();
    render_confirm_popup(
        frame,
        area,
        theme,
        is_plain,
        " Admin Permission Needed ",
        theme.danger,
        &mut lines,
        &labels,
        scroll,
        confirm_yes,
        " [ Yes, Remove with sudo ] ",
    );
}
