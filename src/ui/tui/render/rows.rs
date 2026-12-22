use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};

use crate::disktree::size::{format_bytes, format_unix_timestamp};
use crate::ui::tui::model::{
    DeepFindStatus, DisplayRow, GraphMode, HealthKind, ToolScreen, TuiState, ViewTab,
};

use super::TuiTheme;

pub(super) fn draw_rows_list(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    list_state: &mut ListState,
    theme: &TuiTheme,
    is_plain: bool,
) {
    let rows = state.visible_rows();
    let max_size = rows
        .iter()
        .map(|r| match r {
            DisplayRow::Parent => 0,
            DisplayRow::FsChild { size_bytes, .. }
            | DisplayRow::App {
                total_bytes: size_bytes,
                ..
            }
            | DisplayRow::AppArtifact { size_bytes, .. }
            | DisplayRow::TrashEntry { size_bytes, .. } => *size_bytes,
            DisplayRow::BackupEntry { summary, .. } => summary.archive_size_bytes,
            DisplayRow::HealthItem { entry, .. } => entry.size_bytes,
        })
        .max()
        .unwrap_or(0);
    let parent_total = state.current_total_bytes();
    let app_tag_width = rows
        .iter()
        .filter_map(|r| match r {
            DisplayRow::App {
                manager, is_orphan, ..
            } => Some(app_manager_tag(manager, *is_orphan).chars().count()),
            _ => None,
        })
        .max()
        .unwrap_or(14)
        .clamp(14, 36);

    let items: Vec<ListItem<'_>> = if rows.is_empty() {
        vec![ListItem::new(Line::styled(
            "  (empty)",
            Style::default().fg(theme.dim),
        ))]
    } else {
        rows.iter()
            .map(|row| format_row(row, max_size, parent_total, app_tag_width, state, theme))
            .collect()
    };

    let list_title = match state.active_screen {
        Some(ToolScreen::Health) => " Category / Size / Target / Issue ".to_string(),
        Some(ToolScreen::Restore) => " Date / Size / Entries / Target / Archive ".to_string(),
        Some(ToolScreen::Trash) => " Size / Usage / Deleted (UTC) / Original Path ".to_string(),
        None => match state.active_tab {
            ViewTab::Files => match state.deep_find_status() {
                Some(DeepFindStatus::Threshold) => {
                    " Size / Usage / Items / Name (deep: type 2+ chars or >size/type:) ".to_string()
                }
                Some(DeepFindStatus::Hits { shown, total }) => {
                    if total > shown {
                        format!(" Size / Usage / Relative Path (top {shown} of {total} hits) ")
                    } else {
                        format!(" Size / Usage / Relative Path ({total} hit(s)) ")
                    }
                }
                None => " Size / Usage / Items / Name ".to_string(),
            },
            ViewTab::Apps => {
                if state.selected_app_name.is_some() {
                    " Size / Usage / Type / Path ".to_string()
                } else {
                    " Size / Usage / Source / Application ".to_string()
                }
            }
        },
    };

    let list = List::new(items)
        .block(
            Block::default()
                .title(Span::styled(list_title, Style::default().fg(theme.dim)))
                .borders(Borders::TOP | Borders::BOTTOM),
        )
        .highlight_style(theme.selected_style(is_plain));

    if rows.is_empty() {
        list_state.select(None);
    } else {
        list_state.select(Some(state.cursor.min(rows.len() - 1)));
    }
    frame.render_stateful_widget(list, area, list_state);
}

fn format_bar_and_pct(size: u64, max_sibling: u64, total: u64, mode: GraphMode) -> String {
    let ratio_bar = if max_sibling > 0 {
        (size as f64 / max_sibling as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let filled = (ratio_bar * 10.0).round() as usize;
    let empty = 10usize.saturating_sub(filled);
    let bar = format!("[{}{}]", "#".repeat(filled), " ".repeat(empty));
    let pct = if total > 0 {
        format!("{:5.1}%", (size as f64 / total as f64) * 100.0)
    } else {
        "  0.0%".to_string()
    };
    match mode {
        GraphMode::Both => format!("{bar} {pct} "),
        GraphMode::Bar => format!("{bar} "),
        GraphMode::Percent => format!("{pct} "),
        GraphMode::None => String::new(),
    }
}

fn truncate_tag(tag: &str, max_cols: usize) -> String {
    let char_count = tag.chars().count();
    if char_count <= max_cols {
        return tag.to_string();
    }
    if max_cols <= 3 {
        return tag.chars().take(max_cols).collect();
    }
    if tag.starts_with('[') && tag.ends_with(']') {
        let inner: String = tag.chars().take(max_cols - 3).collect();
        format!("{inner}..]")
    } else {
        let head: String = tag.chars().take(max_cols - 3).collect();
        format!("{head}...")
    }
}

fn app_manager_tag(manager: &str, is_orphan: bool) -> String {
    if is_orphan {
        if let Some(host) = manager.strip_prefix("orphan:")
            && !host.is_empty()
        {
            format!("[ORPHAN:{host}]")
        } else {
            "[ORPHAN]".to_string()
        }
    } else {
        format!("[{manager}]")
    }
}

fn format_row<'a>(
    row: &DisplayRow,
    max_size: u64,
    parent_total: u64,
    app_tag_width: usize,
    state: &TuiState,
    theme: &TuiTheme,
) -> ListItem<'a> {
    match row {
        DisplayRow::Parent => ListItem::new(Line::from(vec![Span::styled(
            "   .. (parent directory)",
            Style::default().fg(theme.accent),
        )])),
        DisplayRow::FsChild {
            name,
            size_bytes,
            item_count,
            mtime_secs,
            is_dir,
            is_symlink,
            is_cache,
            read_error,
            marked,
            ..
        } => {
            let mark = if *marked { "*" } else { " " };
            let flag = if *read_error {
                "!"
            } else if *is_symlink {
                "@"
            } else if *is_dir {
                "/"
            } else {
                " "
            };
            let size_col = format!("{:>9}", format_bytes(*size_bytes));
            let graph_col =
                format_bar_and_pct(*size_bytes, max_size, parent_total, state.graph_mode);
            let count_col = if state.show_counts {
                format!("{:>7} ", item_count)
            } else {
                String::new()
            };
            let mtime_col = if state.show_mtime {
                format!("{} ", format_unix_timestamp(*mtime_secs))
            } else {
                String::new()
            };
            let cache_badge = if *is_cache { " [cache]" } else { "" };
            let name_style = if *read_error {
                Style::default().fg(theme.danger)
            } else if *is_dir {
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg)
            };

            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{mark}{flag} "),
                    Style::default().fg(if *marked { theme.warn } else { theme.dim }),
                ),
                Span::styled(format!("{size_col} "), Style::default().fg(theme.fg)),
                Span::styled(graph_col, Style::default().fg(theme.fg)),
                Span::styled(count_col, Style::default().fg(theme.dim)),
                Span::styled(mtime_col, Style::default().fg(theme.dim)),
                Span::styled(format!("{name}{cache_badge}"), name_style),
            ]))
        }
        DisplayRow::App {
            name,
            manager,
            is_orphan,
            pkg_bytes,
            total_bytes,
            artifact_count,
            marked,
        } => {
            let mark = if *marked { "*" } else { " " };
            let size_col = format!("{:>9}", format_bytes(*total_bytes));
            let graph_col =
                format_bar_and_pct(*total_bytes, max_size, parent_total, state.graph_mode);
            let raw_tag = app_manager_tag(manager, *is_orphan);
            let tag = truncate_tag(&raw_tag, app_tag_width);
            let tag_pad = " ".repeat(app_tag_width.saturating_sub(tag.chars().count()));
            let tag_color = if *is_orphan { theme.warn } else { theme.fg };
            let detail_label = if *pkg_bytes > 0 && *artifact_count > 0 {
                format!(
                    " ({artifact_count} path(s), pkg {})",
                    format_bytes(*pkg_bytes)
                )
            } else if *pkg_bytes > 0 {
                format!(" (pkg {})", format_bytes(*pkg_bytes))
            } else {
                format!(" ({artifact_count} path(s))")
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{mark} "),
                    Style::default().fg(if *marked { theme.warn } else { theme.dim }),
                ),
                Span::styled(format!("{size_col} "), Style::default().fg(theme.fg)),
                Span::styled(graph_col, Style::default().fg(theme.fg)),
                Span::styled(format!(" {tag}{tag_pad}  "), Style::default().fg(tag_color)),
                Span::styled(
                    name.clone(),
                    Style::default()
                        .fg(theme.accent)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(detail_label, Style::default().fg(theme.dim)),
            ]))
        }
        DisplayRow::AppArtifact {
            category,
            path,
            size_bytes,
            marked,
        } => {
            let mark = if *marked { "*" } else { " " };
            let size_col = format!("{:>9}", format_bytes(*size_bytes));
            let graph_col =
                format_bar_and_pct(*size_bytes, max_size, parent_total, state.graph_mode);
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{mark} "),
                    Style::default().fg(if *marked { theme.warn } else { theme.dim }),
                ),
                Span::styled(format!("{size_col} "), Style::default().fg(theme.fg)),
                Span::styled(graph_col, Style::default().fg(theme.fg)),
                Span::styled(
                    format!("{:<8} ", category.label()),
                    Style::default().fg(theme.warn),
                ),
                Span::styled(
                    state.paths.display_path(path),
                    Style::default().fg(theme.fg),
                ),
            ]))
        }
        DisplayRow::TrashEntry {
            original_path,
            deletion_date,
            size_bytes,
            is_dir,
            is_symlink,
            marked,
            ..
        } => {
            let mark = if *marked { "*" } else { " " };
            let size_col = format!("{:>9}", format_bytes(*size_bytes));
            let graph_col =
                format_bar_and_pct(*size_bytes, max_size, parent_total, state.graph_mode);
            let date_short = deletion_date
                .chars()
                .take(16)
                .collect::<String>()
                .replace('T', " ");
            let suffix = if *is_symlink {
                "@"
            } else if *is_dir {
                "/"
            } else {
                ""
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{mark} "),
                    Style::default().fg(if *marked { theme.warn } else { theme.dim }),
                ),
                Span::styled(format!("{size_col} "), Style::default().fg(theme.fg)),
                Span::styled(graph_col, Style::default().fg(theme.fg)),
                Span::styled(
                    format!(" {date_short:<16}  "),
                    Style::default().fg(theme.dim),
                ),
                Span::styled(
                    format!("{}{suffix}", state.paths.display_path(original_path)),
                    Style::default().fg(theme.fg),
                ),
            ]))
        }
        DisplayRow::BackupEntry { summary, marked } => {
            let mark = if *marked { "*" } else { " " };
            let date_col = format_unix_timestamp(summary.created_unix_secs);
            let size_col = format!("{:>9}", format_bytes(summary.archive_size_bytes));
            let is_corrupt = summary.inspect_error.is_some();
            let entries_col = if is_corrupt {
                " [CORRUPT] ".to_string()
            } else {
                format!("{:>4} path(s)", summary.entry_count)
            };
            let entries_color = if is_corrupt { theme.danger } else { theme.warn };
            let target_color = if is_corrupt {
                theme.danger
            } else {
                theme.accent
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{mark} "),
                    Style::default().fg(if *marked { theme.warn } else { theme.dim }),
                ),
                Span::styled(format!("{date_col}  "), Style::default().fg(theme.dim)),
                Span::styled(format!("{size_col}  "), Style::default().fg(theme.fg)),
                Span::styled(
                    format!("{entries_col}  "),
                    Style::default().fg(entries_color),
                ),
                Span::styled(
                    summary.target.clone(),
                    Style::default()
                        .fg(target_color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!(" ({})", summary.file_name),
                    Style::default().fg(theme.dim),
                ),
            ]))
        }
        DisplayRow::HealthItem { entry, marked } => {
            let mark = if *marked { "*" } else { " " };
            let badge = format!("{:<8}", entry.kind.badge());
            let size_col = if entry.size_bytes > 0 {
                format!("{:>9}", format_bytes(entry.size_bytes))
            } else {
                format!("{:>9}", "-")
            };
            let badge_color = match entry.kind {
                HealthKind::BrokenDesktop
                | HealthKind::BrokenSystemd
                | HealthKind::DeadSymlink
                | HealthKind::BrokenMimeapp { .. } => theme.warn,
                HealthKind::ManagerOrphan { .. } | HealthKind::OrphanResidual => theme.accent,
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{mark} "),
                    Style::default().fg(if *marked { theme.warn } else { theme.dim }),
                ),
                Span::styled(format!("{badge}  "), Style::default().fg(badge_color)),
                Span::styled(format!("{size_col}  "), Style::default().fg(theme.fg)),
                Span::styled(entry.label.clone(), Style::default().fg(theme.fg)),
                Span::styled(
                    format!("  ({})", entry.reason),
                    Style::default().fg(theme.dim),
                ),
            ]))
        }
    }
}
