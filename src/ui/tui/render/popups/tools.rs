use std::path::PathBuf;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap};

use crate::backup::BackupSummary;
use crate::disktree::size::{format_bytes, format_unix_timestamp};
use crate::ui::tui::model::{HealthEntry, HealthKind, TuiState, UpdateChoice};
use crate::update::UpdateInfo;

use super::super::TuiTheme;
use super::{render_confirm_popup, wrapped_popup_rect};

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_confirm_delete(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    theme: &TuiTheme,
    is_plain: bool,
    title: &str,
    targets: &[PathBuf],
    total_bytes: u64,
    confirm_yes: bool,
    scroll: usize,
) {
    let block = Block::default()
        .title(" Confirm Safe Deletion ")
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
    let mut lines = vec![Line::from(format!(
        "Delete {title} ({})?",
        format_bytes(total_bytes)
    ))];
    const MAX_SHOWN: usize = 5;
    let start = scroll.min(targets.len().saturating_sub(MAX_SHOWN));
    let end = (start + MAX_SHOWN).min(targets.len());
    if targets.len() > 1 {
        lines.push(Line::styled(
            format!("Targets ({}..{} of {}):", start + 1, end, targets.len()),
            Style::default().fg(theme.dim),
        ));
    }
    for p in &targets[start..end] {
        lines.push(Line::styled(
            format!("  - {}", state.paths.display_path(p)),
            Style::default().fg(theme.dim),
        ));
    }
    if targets.len() > MAX_SHOWN {
        lines.push(Line::styled(
            "  ↑↓/jk: scroll targets",
            Style::default().fg(theme.dim),
        ));
    }
    lines.push(Line::from(format!(
        "Rollback .tar.gz backup: {backup_str} (press 'b' to toggle)"
    )));
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::raw("   "),
        Span::styled(" [ No (cancel) ] ", no_style),
        Span::raw("   "),
        Span::styled(" [ Yes (delete) ] ", yes_style),
    ]));
    let rect = wrapped_popup_rect(76, &lines, 11, area);
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .block(block)
            .style(Style::default().fg(theme.fg)),
        rect,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_confirm_restore(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    theme: &TuiTheme,
    is_plain: bool,
    summary: &BackupSummary,
    collisions: &[PathBuf],
    remove_after_restore: bool,
    confirm_yes: bool,
) {
    let check = if remove_after_restore { "x" } else { " " };
    let mut lines = vec![
        Line::from(format!(
            "Restore '{}' ({} path(s), {})?",
            summary.target,
            summary.entry_count,
            format_bytes(summary.archive_size_bytes)
        )),
        Line::styled(
            format!("Archive: {}", summary.file_name),
            Style::default().fg(theme.dim),
        ),
        Line::from(format!(
            "[{check}] remove after restoration (press 'r' or Space to toggle)"
        )),
    ];
    if !collisions.is_empty() {
        lines.push(Line::styled(
            format!(
                "WARNING Overwriting {} existing destination(s):",
                collisions.len()
            ),
            Style::default().fg(theme.warn).add_modifier(Modifier::BOLD),
        ));
        for c in collisions.iter().take(4) {
            lines.push(Line::styled(
                format!("  EXISTS: {}", state.paths.display_path(c)),
                Style::default().fg(theme.dim),
            ));
        }
        if collisions.len() > 4 {
            lines.push(Line::styled(
                format!("  ... +{} more collision(s)", collisions.len() - 4),
                Style::default().fg(theme.dim),
            ));
        }
    }
    let title = if collisions.is_empty() {
        " [ Yes (restore) ] "
    } else {
        " [ Yes, Overwrite & Restore ] "
    };
    render_confirm_popup(
        frame,
        area,
        theme,
        is_plain,
        " Restore Rollback Archive ",
        if collisions.is_empty() {
            theme.accent
        } else {
            theme.warn
        },
        &mut lines,
        &[],
        0,
        confirm_yes,
        title,
    );
}

pub(super) fn draw_backup_manifest(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    theme: &TuiTheme,
    summary: &BackupSummary,
    entries: &[PathBuf],
    scroll: usize,
) {
    let mut lines = vec![
        Line::from(format!(
            "Target: {}  |  Date: {}  |  Size: {}",
            summary.target,
            format_unix_timestamp(summary.created_unix_secs),
            format_bytes(summary.archive_size_bytes)
        )),
        Line::styled(
            format!("Archive: {}", summary.file_name),
            Style::default().fg(theme.dim),
        ),
        Line::from(""),
    ];
    const MAX_MANIFEST: usize = 8;
    let start = scroll.min(entries.len().saturating_sub(MAX_MANIFEST));
    let end = (start + MAX_MANIFEST).min(entries.len());
    if entries.is_empty() {
        lines.push(Line::styled(
            "  (empty manifest)",
            Style::default().fg(theme.dim),
        ));
    } else {
        lines.push(Line::styled(
            format!(
                "Manifest paths ({}..{} of {}):",
                start + 1,
                end,
                entries.len()
            ),
            Style::default().fg(theme.accent),
        ));
        for p in &entries[start..end] {
            lines.push(Line::from(format!("  - {}", state.paths.display_path(p))));
        }
    }
    lines.push(Line::from(""));
    lines.push(Line::styled(
        " ↑↓/jk: scroll   Esc / Enter / i: close",
        Style::default().fg(theme.dim),
    ));
    let rect = wrapped_popup_rect(78, &lines, 11, area);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(" Rollback Archive Manifest ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .block(block)
            .style(Style::default().fg(theme.fg)),
        rect,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_confirm_health_clean(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    theme: &TuiTheme,
    is_plain: bool,
    entries: &[HealthEntry],
    total_bytes: u64,
    confirm_yes: bool,
    scroll: usize,
) {
    let pkg_count = entries
        .iter()
        .filter(|e| matches!(e.kind, HealthKind::ManagerOrphan { .. }))
        .count();
    let mime_count = entries
        .iter()
        .filter(|e| matches!(e.kind, HealthKind::BrokenMimeapp { .. }))
        .count();
    let file_count = entries.len().saturating_sub(pkg_count + mime_count);
    let backup_str = if state.auto_backup { "ON" } else { "OFF" };
    let mut lines = vec![
        Line::from(format!(
            "Clean {} health item(s) ({file_count} file(s), {mime_count} mime line(s), {pkg_count} pkg(s), {})?",
            entries.len(),
            format_bytes(total_bytes)
        )),
        Line::from(format!(
            "Rollback .tar.gz backup for files: {backup_str} (press 'b' to toggle)"
        )),
    ];
    let labels: Vec<String> = entries
        .iter()
        .map(|e| format!("[{}] {}", e.kind.badge(), e.label))
        .collect();
    render_confirm_popup(
        frame,
        area,
        theme,
        is_plain,
        " Confirm Health Cleanup ",
        theme.warn,
        &mut lines,
        &labels,
        scroll,
        confirm_yes,
        " [ Yes (clean) ] ",
    );
}

pub(super) fn draw_update_popup(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: &TuiTheme,
    is_plain: bool,
    info: &UpdateInfo,
    choice: UpdateChoice,
    note: Option<&str>,
) {
    let ver_line = format!(
        "  smfl v{} is out (installed: v{})  ",
        info.new_version, info.installed_version
    );
    let size_line = format!("  Update size: {}", info.size_label());
    let changelog_line = "  Press [c] to view changelog · [s] skip version";
    let footer_hint = " ←/→ select · Enter confirm · Esc later ";

    let btn_style = |selected: bool, idle_fg| {
        if selected {
            theme.selected_style(is_plain)
        } else {
            Style::default().fg(idle_fg)
        }
    };
    let yes_style = btn_style(choice == UpdateChoice::Yes, theme.accent);
    let later_style = btn_style(choice == UpdateChoice::Later, theme.fg);
    let skip_style = btn_style(choice == UpdateChoice::Skip, theme.dim);

    let (pad_left, pad_mid) = if area.width < 46 {
        ("", " ")
    } else {
        ("    ", "   ")
    };

    let mut lines = vec![
        Line::from(""),
        Line::from(ver_line.clone()),
        Line::from(size_line.clone()),
        Line::from(""),
        Line::from(vec![
            Span::raw(pad_left),
            Span::styled(" [ Yes ] ", yes_style),
            Span::raw(pad_mid),
            Span::styled(" [ Later ] ", later_style),
            Span::raw(pad_mid),
            Span::styled(" [ Skip ] ", skip_style),
        ]),
        Line::from(""),
        Line::styled(changelog_line, Style::default().fg(theme.dim)),
    ];
    if let Some(msg) = note {
        lines.push(Line::styled(
            format!("  {msg}"),
            Style::default().fg(theme.warn),
        ));
    }

    let content_w = [
        ver_line.chars().count(),
        size_line.chars().count() + 2,
        changelog_line.chars().count() + 2,
        footer_hint.chars().count() + 2,
        note.map_or(0, |m| m.chars().count() + 4),
        48,
    ]
    .into_iter()
    .max()
    .unwrap_or(48);
    let popup_w = (content_w + 2).min(usize::from(area.width)) as u16;
    let rect = wrapped_popup_rect(popup_w, &lines, 9, area);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(" Update Available ")
        .title_bottom(footer_hint)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.accent));
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(block)
            .style(Style::default().fg(theme.fg)),
        rect,
    );
}
