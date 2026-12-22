use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

use crate::backup::backup_storage_summary;
use crate::disktree::size::{format_bytes, format_unix_timestamp};
use crate::scanner::reverse::format_owners_summary;
use crate::ui::tui::model::{ItemInfo, SETTING_ITEMS, TuiState};

use super::super::TuiTheme;
use super::{centered_rect, estimate_word_wrapped_rows, wrapped_popup_rect};

fn help_section<'a>(title: &'a str, theme: &TuiTheme) -> Line<'a> {
    Line::styled(
        format!(" {title}"),
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    )
}

fn help_pair<'a>(
    l_key: &'a str,
    l_desc: &'a str,
    r_key: &'a str,
    r_desc: &'a str,
    theme: &TuiTheme,
) -> Line<'a> {
    let key_style = Style::default()
        .fg(theme.accent)
        .add_modifier(Modifier::BOLD);
    let desc_style = Style::default().fg(theme.fg);
    Line::from(vec![
        Span::styled(format!(" {l_key:<11} "), key_style),
        Span::styled(format!("{l_desc:<19} "), desc_style),
        Span::styled(format!("{r_key:<12} "), key_style),
        Span::styled(r_desc, desc_style),
    ])
}

pub(super) fn draw_help_popup(frame: &mut Frame<'_>, area: Rect, theme: &TuiTheme) {
    let rect = centered_rect(78, 18, area);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(" smfl keybinds ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));
    let key_style = Style::default()
        .fg(theme.accent)
        .add_modifier(Modifier::BOLD);
    let desc_style = Style::default().fg(theme.fg);
    let lines = vec![
        help_section("Navigation", theme),
        help_pair(
            "↑/k, ↓/j",
            "Move cursor",
            "PgUp/Dn,^/G",
            "Page / Top / End",
            theme,
        ),
        help_pair(
            "Enter, →, l",
            "Open app or dir",
            "Esc,←,h,Bksp",
            "Back / parent dir",
            theme,
        ),
        help_pair(
            "Tab / u",
            "Switch Apps / Files",
            "~",
            "Jump to $HOME",
            theme,
        ),
        help_pair(
            "f / /",
            "Find / Search list",
            "Enter / Esc",
            "Lock / clear Find",
            theme,
        ),
        help_pair(
            "Ctrl+f",
            "Deep / flat Find",
            "Ctrl+w / u",
            "Del word / clear",
            theme,
        ),
        help_section("Sorting & Display", theme),
        help_pair(
            "s / n",
            "Sort Size / Name",
            "C / M",
            "Sort Items / Mtime",
            theme,
        ),
        help_pair(
            "a / t",
            "Disk/App, Dirs 1st",
            "c/m, g/e",
            "Count/Mtime/Graph/Dot",
            theme,
        ),
        help_section("Actions & Safety", theme),
        help_pair(
            "p / Space",
            "Purge app / Mark",
            "d / T",
            "Delete / Trim cache",
            theme,
        ),
        help_pair(
            "x / ^t",
            "Move to Trash / Bin",
            "i",
            "Info / owner & refs",
            theme,
        ),
        help_pair(
            "^h / ^r",
            "Health / Restore",
            "B / b",
            "Auto-backup / Shell",
            theme,
        ),
        help_pair(
            "r / z / ?",
            "Rescan / Set / Help",
            "U",
            "Check for update",
            theme,
        ),
        Line::from(vec![
            Span::styled(" In Confirm: ", key_style),
            Span::styled("b", key_style),
            Span::styled(" Backup, ", desc_style),
            Span::styled("m", key_style),
            Span::styled(" Package manager, ", desc_style),
            Span::styled("k", key_style),
            Span::styled(" Stop processes, ", desc_style),
            Span::styled("r", key_style),
            Span::styled(" Mime", desc_style),
        ]),
        Line::styled(
            " Press Esc, Enter, q, or ? to close",
            Style::default().fg(theme.dim),
        ),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(block)
            .style(Style::default().fg(theme.fg)),
        rect,
    );
}

pub(super) fn draw_info_popup(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    theme: &TuiTheme,
    info: &ItemInfo,
) {
    const MAX_REFS_SHOWN: usize = 5;
    let mut lines = vec![
        Line::from(format!("Path:          {}", info.path)),
        Line::from(format!("Type:          {}", info.kind)),
        Line::from(format!("Disk usage:    {}", format_bytes(info.disk_usage))),
        Line::from(format!(
            "Apparent size: {}",
            format_bytes(info.apparent_size)
        )),
        Line::from(format!("Items:         {}", info.item_count)),
        Line::from(format!(
            "Modified:      {}",
            format_unix_timestamp(info.mtime_secs)
        )),
        Line::from(format!("Safety:        {}", info.safelist_status)),
    ];
    if let Some(ref relations) = info.relations {
        if relations.owners.is_empty() {
            lines.push(Line::styled(
                "Package owner: none (outside system package manager)",
                Style::default().fg(theme.dim),
            ));
        } else {
            lines.push(Line::from(vec![
                Span::styled(
                    "Package owner: ",
                    Style::default().fg(theme.warn).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format_owners_summary(&relations.owners, &state.paths),
                    Style::default().fg(theme.warn).add_modifier(Modifier::BOLD),
                ),
            ]));
        }
        if relations.references.is_empty() {
            lines.push(Line::styled(
                "Referenced by: none (.desktop / systemd / configs / extensions)",
                Style::default().fg(theme.dim),
            ));
        } else {
            lines.push(Line::styled(
                "Referenced by:",
                Style::default().fg(theme.warn).add_modifier(Modifier::BOLD),
            ));
            for r in relations.references.iter().take(MAX_REFS_SHOWN) {
                lines.push(Line::styled(
                    format!("  {}", r.format_concise(&state.paths)),
                    Style::default().fg(theme.accent),
                ));
            }
            if relations.references.len() > MAX_REFS_SHOWN {
                lines.push(Line::styled(
                    format!(
                        "  ... and {} more",
                        relations.references.len() - MAX_REFS_SHOWN
                    ),
                    Style::default().fg(theme.dim),
                ));
            }
        }
    }
    lines.push(Line::from(""));
    lines.push(Line::styled(
        "Press Esc or i to close",
        Style::default().fg(theme.dim),
    ));

    let popup_w = 78u16;
    let inner_w = usize::from(
        popup_w
            .min(area.width.saturating_sub(2).max(1))
            .saturating_sub(2)
            .max(1),
    );
    let wrapped_rows: usize = lines
        .iter()
        .map(|l| estimate_word_wrapped_rows(l, inner_w))
        .sum();
    let max_h = area.height.saturating_sub(2).max(1);
    let popup_h = (wrapped_rows as u16 + 2).clamp(13.min(max_h), max_h);

    let rect = centered_rect(popup_w, popup_h, area);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(format!(" Info: {} ", info.title))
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

pub(super) fn draw_notice_popup(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: &TuiTheme,
    title: &str,
    message: &str,
    is_error: bool,
) {
    let border = if is_error { theme.danger } else { theme.accent };
    let block = Block::default()
        .title(format!(" {title} "))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border));
    let mut lines: Vec<Line<'_>> = message.lines().map(Line::from).collect();
    if lines.is_empty() {
        lines.push(Line::from(""));
    }
    lines.push(Line::from(""));
    lines.push(Line::styled(
        "Press Enter or Esc to continue",
        Style::default().fg(theme.dim),
    ));
    let rect = wrapped_popup_rect(76, &lines, 9, area);
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .block(block)
            .style(Style::default().fg(theme.fg)),
        rect,
    );
}

pub(super) fn draw_settings_popup(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    theme: &TuiTheme,
    is_plain: bool,
    cursor: usize,
) {
    let rect = centered_rect(76, (SETTING_ITEMS.len() as u16 + 9).min(area.height), area);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(" Settings (z) ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));
    let mut lines = Vec::with_capacity(SETTING_ITEMS.len() + 5);
    for (idx, item) in SETTING_ITEMS.iter().enumerate() {
        let (label, value, is_saved) = state.setting_display(*item);
        let scope = if is_saved { "[saved]" } else { "[view] " };
        let marker = if idx == cursor { "> " } else { "  " };
        let row_text = format!("{marker}{label:<28} [{value:<11}]  {scope}");
        let style = if idx == cursor {
            theme.selected_style(is_plain)
        } else {
            Style::default().fg(theme.fg)
        };
        lines.push(Line::styled(row_text, style));
    }
    let (b_cnt, b_bytes) = backup_storage_summary(&state.paths);
    lines.push(Line::from(""));
    lines.push(Line::styled(
        format!(
            "  Rollback backups: {} archive(s) ({}); manage via 'backups prune'",
            b_cnt,
            format_bytes(b_bytes)
        ),
        Style::default().fg(theme.dim),
    ));
    if state.status_msg.starts_with("Saved settings ")
        || state.status_msg.starts_with("Config save failed:")
    {
        let status_color = if state.status_msg.starts_with("Config save failed:") {
            theme.danger
        } else {
            theme.accent
        };
        lines.push(Line::styled(
            format!("  {}", state.status_msg),
            Style::default().fg(status_color),
        ));
    } else {
        lines.push(Line::styled(
            "  [saved] options persist automatically to config.toml",
            Style::default().fg(theme.dim),
        ));
    }
    lines.push(Line::styled(
        "  ↑↓/jk: Move  Enter/←→: Toggle  w: Save config  Esc/z: Close",
        Style::default().fg(theme.dim),
    ));
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(block)
            .style(Style::default().fg(theme.fg)),
        rect,
    );
}
