use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use crate::disktree::size::format_bytes;
use crate::ui::tui::model::{SizeMode, ToolScreen, TuiState, ViewTab};

use super::TuiTheme;

pub(super) fn draw_header(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    theme: &TuiTheme,
    is_plain: bool,
) {
    let in_browser = state.active_screen.is_none();
    let tab_files = if in_browser && state.active_tab == ViewTab::Files {
        "[Files]"
    } else {
        " Files "
    };
    let tab_apps = if in_browser && state.active_tab == ViewTab::Apps {
        "[Apps]"
    } else {
        " Apps "
    };
    let tab_cue_style = if is_plain {
        Style::default()
    } else {
        Style::default().fg(Color::White)
    };
    let backup_flag = if state.auto_backup { "ON" } else { "OFF" };
    let bg_fs_note = if state.active_screen.is_none()
        && state.fs_scanning
        && state.active_tab == ViewTab::Apps
    {
        " | Indexing /..."
    } else {
        ""
    };

    let ver_part = format!(" smfl v{} ", env!("CARGO_PKG_VERSION"));
    let tabs_part = format!("{tab_apps} {tab_files} : ");
    let cue_part = "[Tab]";
    let full_meta = format!(
        " | Sort: {} {} | {} | Backup: {backup_flag}{bg_fs_note}",
        state.sort_field.label(),
        state.sort_order.arrow(),
        state.size_mode.label()
    );

    let (meta_part, update_badge) = if let Some(ref info) = state.pending_update {
        let full_badge = format!(" | Update v{} [U]", info.new_version);
        let short_badge = " | [U]".to_string();
        let compact_base = format!(
            " | {} {} | {} | Bk:{backup_flag}",
            state.sort_field.label(),
            state.sort_order.arrow(),
            state.size_mode.label()
        );
        let compact_meta = format!("{compact_base}{bg_fs_note}");
        let left_cols =
            ver_part.chars().count() + tabs_part.chars().count() + cue_part.chars().count();
        let avail = usize::from(area.width).saturating_sub(left_cols);
        let chosen = [
            (full_meta.as_str(), full_badge.as_str()),
            (full_meta.as_str(), short_badge.as_str()),
            (compact_meta.as_str(), short_badge.as_str()),
            (compact_base.as_str(), short_badge.as_str()),
        ]
        .into_iter()
        .find(|(m, b)| m.chars().count() + b.chars().count() <= avail)
        .unwrap_or(("", short_badge.as_str()));
        (chosen.0.to_string(), Some(chosen.1.to_string()))
    } else {
        (full_meta, None)
    };

    let mut spans = vec![
        Span::styled(
            ver_part,
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(tabs_part, Style::default().fg(theme.dim)),
        Span::styled(cue_part, tab_cue_style),
        Span::styled(meta_part, Style::default().fg(theme.dim)),
    ];
    if let Some(badge) = update_badge {
        spans.push(Span::styled(
            badge,
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ));
    }
    let line = Line::from(spans);
    frame.render_widget(Paragraph::new(line), area);
}

fn truncate_left(text: &str, max_chars: usize) -> String {
    let len = text.chars().count();
    if len <= max_chars {
        return text.to_string();
    }
    if max_chars <= 3 {
        return ".".repeat(max_chars);
    }
    let tail: String = text.chars().skip(len - (max_chars - 3)).collect();
    format!("...{tail}")
}

pub(super) fn draw_breadcrumb(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    theme: &TuiTheme,
    is_plain: bool,
) {
    let loc = match state.active_screen {
        Some(ToolScreen::Health) => "System Health (^h)".to_string(),
        Some(ToolScreen::Restore) => "Rollback Restore (^r)".to_string(),
        Some(ToolScreen::Trash) => "FreeDesktop Trash (^t)".to_string(),
        None => match state.active_tab {
            ViewTab::Files => state.current_dir_path().display().to_string(),
            ViewTab::Apps => match &state.selected_app_name {
                Some(name) => format!("Apps / {name}"),
                None => "Installed Apps".to_string(),
            },
        },
    };
    let show_deep = state.active_screen.is_none()
        && (state.active_tab == ViewTab::Files || state.selected_app_name.is_some())
        && state.filter_deep;
    let cursor_extra = usize::from(state.filter_active);
    let deep_extra = if show_deep { 7 } else { 0 };
    let status_reserve = if state.status_msg.is_empty() {
        0
    } else {
        (2 + state.status_msg.chars().count()).min((area.width as usize) / 2)
    };
    let max_query_chars =
        (area.width as usize).saturating_sub(18 + cursor_extra + deep_extra + status_reserve);
    let shown_query = truncate_left(&state.filter_query, max_query_chars);
    // "[Find: " (7) + shown_query + cursor + "] [f]" (5) + optional " [deep]" (7)
    let find_len = 12 + cursor_extra + deep_extra + shown_query.chars().count();
    let max_loc_chars = (area.width as usize).saturating_sub(find_len + status_reserve + 6);
    let prefix = if max_loc_chars >= 4 {
        format!(" --- {} ", truncate_left(&loc, max_loc_chars))
    } else {
        " --- ".to_string()
    };

    let prefix_len = prefix.chars().count();
    let mut spans = vec![Span::styled(
        prefix,
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    )];

    let find_style = if state.filter_active || !state.filter_query.is_empty() {
        Style::default().fg(theme.warn)
    } else {
        Style::default().fg(theme.dim)
    };
    let cue_style = if is_plain {
        Style::default()
    } else {
        Style::default().fg(Color::White)
    };
    if state.filter_active {
        let cursor = if state.search_cursor_on { "|" } else { " " };
        spans.push(Span::styled(format!("[Find: {shown_query}"), find_style));
        spans.push(Span::styled(
            cursor,
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled("] ", find_style));
    } else {
        spans.push(Span::styled(format!("[Find: {shown_query}] "), find_style));
    }
    spans.push(Span::styled("[f]", cue_style));
    if show_deep {
        spans.push(Span::styled(
            " [deep]",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ));
    }

    let used_width = prefix_len + find_len;
    if !state.status_msg.is_empty() && (area.width as usize) > used_width + 2 {
        let avail = (area.width as usize).saturating_sub(used_width + 2);
        let msg = if state.status_msg.chars().count() <= avail {
            state.status_msg.clone()
        } else if avail <= 3 {
            ".".repeat(avail)
        } else {
            let head: String = state.status_msg.chars().take(avail - 3).collect();
            format!("{head}...")
        };
        spans.push(Span::styled(
            format!("  {msg}"),
            Style::default().fg(theme.fg),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

pub(super) fn draw_footer(frame: &mut Frame<'_>, area: Rect, state: &TuiState, theme: &TuiTheme) {
    let total_label = match state.size_mode {
        SizeMode::DiskUsage => "Disk usage",
        SizeMode::Apparent => "Apparent",
    };
    let marked_count = match state.active_screen {
        Some(ToolScreen::Trash) => state.marked_trash.len(),
        Some(ToolScreen::Restore) => state.marked_backups.len(),
        Some(ToolScreen::Health) => state.marked_health.len(),
        _ if state.active_tab == ViewTab::Apps && state.selected_app_name.is_none() => {
            state.marked_apps.len()
        }
        _ => state.marked.len(),
    };
    let mut lines = Vec::new();
    let accent_bold = Style::default()
        .fg(theme.accent)
        .add_modifier(Modifier::BOLD);
    if area.width < 77 {
        lines.push(Line::styled(
            format!(
                " {total_label}: {}  Apparent: {}",
                format_bytes(state.current_total_bytes()),
                format_bytes(state.current_apparent_bytes()),
            ),
            accent_bold,
        ));
        lines.push(Line::styled(
            format!(
                " Items: {}  Marked: {}",
                state.current_item_count(),
                marked_count
            ),
            accent_bold,
        ));
    } else {
        lines.push(Line::from(vec![Span::styled(
            format!(
                " {total_label}: {}  Apparent: {}  Items: {}  Marked: {}",
                format_bytes(state.current_total_bytes()),
                format_bytes(state.current_apparent_bytes()),
                state.current_item_count(),
                marked_count
            ),
            accent_bold,
        )]));
    }
    let tab_hint = if state.active_screen.is_some() {
        match state.active_tab {
            ViewTab::Apps => "[Tab] Apps",
            ViewTab::Files => "[Tab] Files",
        }
    } else if state.active_tab == ViewTab::Apps {
        "[Tab] Files"
    } else {
        "[Tab] Apps"
    };
    let action_line_1 = match state.active_screen {
        Some(ToolScreen::Health) => {
            " [↑↓] Move [Space] Mark [i] Info [f] Search [d] Clean/Fix [r] Rescan"
        }
        Some(ToolScreen::Restore) => {
            " [↑↓] Move [Space] Mark [i] Manifest [Enter] Restore [d] Del [P] Prune"
        }
        Some(ToolScreen::Trash) => {
            " [↑↓] Move [Space] Mark [i] Info [Enter] Restore [d] Del [E] Empty"
        }
        None => {
            " [↑↓] Move [Enter] Open [Esc] Up [i] Info [f] Search [d] Delete [x] Trash [p] Purge"
        }
    };
    let tools_line =
        format!(" {tab_hint} [^h] Health [^r] Restore [^t] Trash [z] Settings [?] Help [q] Quit");
    if area.width < 88 {
        if let Some((part1, part2)) = action_line_1
            .split_once(" [d] ")
            .or_else(|| action_line_1.split_once(" [Enter] "))
        {
            let sep = if action_line_1.contains(" [d] ") {
                " [d] "
            } else {
                " [Enter] "
            };
            lines.push(Line::styled(part1, Style::default().fg(theme.dim)));
            lines.push(Line::styled(
                format!(" {sep}{part2}"),
                Style::default().fg(theme.dim),
            ));
        } else {
            lines.push(Line::styled(action_line_1, Style::default().fg(theme.dim)));
        }
        lines.push(Line::styled(
            format!(" {tab_hint} [^h] Health [^r] Restore [^t] Trash"),
            Style::default().fg(theme.dim),
        ));
        lines.push(Line::styled(
            " [z] Settings [?] Help [q] Quit",
            Style::default().fg(theme.dim),
        ));
    } else {
        lines.push(Line::styled(action_line_1, Style::default().fg(theme.dim)));
        lines.push(Line::styled(tools_line, Style::default().fg(theme.dim)));
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}
