mod info;
mod layout;
mod purge;
mod purge_safety;
mod tools;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::Line;

use crate::disktree::size::format_bytes;
use crate::ui::tui::model::{Popup, TuiState};

use super::TuiTheme;
pub(super) use layout::{
    centered_rect, estimate_word_wrapped_rows, render_confirm_popup, wrapped_popup_rect,
};

pub(super) fn draw_popup(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TuiState,
    theme: &TuiTheme,
    is_plain: bool,
) {
    match &state.popup {
        Popup::None => {}
        Popup::Help => info::draw_help_popup(frame, area, theme),
        Popup::Info(item) => info::draw_info_popup(frame, area, state, theme, item),
        Popup::Notice {
            title,
            message,
            is_error,
        } => info::draw_notice_popup(frame, area, theme, title, message, *is_error),
        Popup::Settings { cursor } => {
            info::draw_settings_popup(frame, area, state, theme, is_plain, *cursor);
        }
        Popup::UpdateAvailable { info, choice, note } => {
            tools::draw_update_popup(frame, area, theme, is_plain, info, *choice, note.as_deref())
        }
        Popup::ConfirmDelete {
            title,
            targets,
            total_bytes,
            confirm_yes,
            scroll,
        } => tools::draw_confirm_delete(
            frame,
            area,
            state,
            theme,
            is_plain,
            title,
            targets,
            *total_bytes,
            *confirm_yes,
            *scroll,
        ),
        Popup::ConfirmTrash {
            title,
            targets,
            total_bytes,
            confirm_yes,
            scroll,
        } => {
            let mut lines = vec![Line::from(format!(
                "Move {title} ({}) to FreeDesktop Trash?",
                format_bytes(*total_bytes)
            ))];
            let labels: Vec<String> = targets
                .iter()
                .map(|p| state.paths.display_path(p))
                .collect();
            render_confirm_popup(
                frame,
                area,
                theme,
                is_plain,
                " Confirm Move to Trash ",
                theme.warn,
                &mut lines,
                &labels,
                *scroll,
                *confirm_yes,
                " [ Yes (trash) ] ",
            );
        }
        Popup::ConfirmRestoreTrash {
            items,
            confirm_yes,
            scroll,
        } => {
            let total_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();
            let mut lines = vec![Line::from(format!(
                "Restore {} item(s) ({}) to original location?",
                items.len(),
                format_bytes(total_bytes)
            ))];
            let labels: Vec<String> = items
                .iter()
                .map(|i| state.paths.display_path(&i.original_path))
                .collect();
            render_confirm_popup(
                frame,
                area,
                theme,
                is_plain,
                " Restore from Trash ",
                theme.accent,
                &mut lines,
                &labels,
                *scroll,
                *confirm_yes,
                " [ Yes (restore) ] ",
            );
        }
        Popup::ConfirmDeleteTrash {
            items,
            total_bytes,
            confirm_yes,
            scroll,
        } => {
            let mut lines = vec![Line::from(format!(
                "Permanently delete {} trashed item(s) ({})?",
                items.len(),
                format_bytes(*total_bytes)
            ))];
            let labels: Vec<String> = items
                .iter()
                .map(|i| state.paths.display_path(&i.original_path))
                .collect();
            render_confirm_popup(
                frame,
                area,
                theme,
                is_plain,
                " Delete from Trash ",
                theme.danger,
                &mut lines,
                &labels,
                *scroll,
                *confirm_yes,
                " [ Yes (delete permanently) ] ",
            );
        }
        Popup::ConfirmEmptyTrash {
            count,
            total_bytes,
            confirm_yes,
        } => {
            let mut lines = vec![Line::from(format!(
                "Empty entire Trash ({count} item(s), {})? This cannot be undone.",
                format_bytes(*total_bytes)
            ))];
            render_confirm_popup(
                frame,
                area,
                theme,
                is_plain,
                " Empty Trash ",
                theme.danger,
                &mut lines,
                &[],
                0,
                *confirm_yes,
                " [ Yes (empty trash) ] ",
            );
        }
        Popup::ConfirmRestore {
            summary,
            collisions,
            remove_after_restore,
            confirm_yes,
        } => tools::draw_confirm_restore(
            frame,
            area,
            state,
            theme,
            is_plain,
            summary,
            collisions,
            *remove_after_restore,
            *confirm_yes,
        ),
        Popup::ConfirmDeleteBackups {
            targets,
            total_bytes,
            confirm_yes,
            scroll,
        } => {
            let mut lines = vec![Line::from(format!(
                "Delete {} rollback archive(s) ({})?",
                targets.len(),
                format_bytes(*total_bytes)
            ))];
            let labels: Vec<String> = targets.iter().map(|b| b.file_name.clone()).collect();
            render_confirm_popup(
                frame,
                area,
                theme,
                is_plain,
                " Delete Rollback Backups ",
                theme.danger,
                &mut lines,
                &labels,
                *scroll,
                *confirm_yes,
                " [ Yes (delete archives) ] ",
            );
        }
        Popup::ConfirmPruneBackups {
            doomed,
            keep_count,
            confirm_yes,
            scroll,
        } => {
            let total_bytes: u64 = doomed.iter().map(|b| b.archive_size_bytes).sum();
            let mut lines = vec![Line::from(format!(
                "Prune {} older archive(s) ({}) while keeping {keep_count} newest?",
                doomed.len(),
                format_bytes(total_bytes)
            ))];
            let labels: Vec<String> = doomed
                .iter()
                .map(|b| format!("{} ({})", b.file_name, format_bytes(b.archive_size_bytes)))
                .collect();
            render_confirm_popup(
                frame,
                area,
                theme,
                is_plain,
                " Prune Old Backups ",
                theme.warn,
                &mut lines,
                &labels,
                *scroll,
                *confirm_yes,
                " [ Yes (prune old backups) ] ",
            );
        }
        Popup::BackupManifest {
            summary,
            entries,
            scroll,
        } => tools::draw_backup_manifest(frame, area, state, theme, summary, entries, *scroll),
        Popup::ConfirmPurgeApp {
            app,
            confirm_yes,
            purge_native,
            running_procs,
            stop_running,
            references,
            required_by,
            removal_preview,
            clean_mimeapps,
            scroll,
        } => purge::draw_confirm_purge_app(
            frame,
            area,
            state,
            theme,
            is_plain,
            app,
            *confirm_yes,
            *purge_native,
            running_procs,
            *stop_running,
            references,
            required_by,
            removal_preview,
            *clean_mimeapps,
            *scroll,
        ),
        Popup::ConfirmPurgeBatch {
            apps,
            confirm_yes,
            purge_native,
            running_procs,
            stop_running,
            references,
            required_by,
            removal_preview,
            clean_mimeapps,
            scroll,
        } => purge::draw_confirm_purge_batch(
            frame,
            area,
            state,
            theme,
            is_plain,
            apps,
            *confirm_yes,
            *purge_native,
            running_procs,
            *stop_running,
            references,
            required_by,
            removal_preview,
            *clean_mimeapps,
            *scroll,
        ),
        Popup::ConfirmSudoRemove {
            targets,
            confirm_yes,
            scroll,
        } => purge::draw_confirm_sudo_remove(
            frame,
            area,
            state,
            theme,
            is_plain,
            targets,
            *confirm_yes,
            *scroll,
        ),
        Popup::ConfirmHealthClean {
            entries,
            total_bytes,
            confirm_yes,
            scroll,
        } => tools::draw_confirm_health_clean(
            frame,
            area,
            state,
            theme,
            is_plain,
            entries,
            *total_bytes,
            *confirm_yes,
            *scroll,
        ),
    }
}
