use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::safety::SafetyGuard;

mod nav;
mod popups;
mod purge_popup;

use super::{
    DisplayRow, GraphMode, Popup, SizeMode, SortField, SortOrder, ToolScreen, TuiEffect, TuiState,
    UpdateChoice, ViewTab,
};

impl TuiState {
    pub fn handle_key(&mut self, key: KeyEvent, guard: &SafetyGuard) -> TuiEffect {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return TuiEffect::Quit;
        }

        if self.action_running {
            return match key.code {
                KeyCode::Esc => TuiEffect::CancelScan,
                KeyCode::Char('q') => {
                    if self.action_quit_warned {
                        TuiEffect::Quit
                    } else {
                        self.action_quit_warned = true;
                        self.action_detail =
                            "Quit blocked mid-action: cancelling (press q again to force quit)"
                                .into();
                        self.status_msg = "Cancelling pending action...".into();
                        TuiEffect::CancelScan
                    }
                }
                _ => TuiEffect::None,
            };
        }

        if !matches!(self.popup, Popup::None) {
            return self.handle_popup_key(key);
        }

        let active_tab_scanning = match self.active_screen {
            Some(ToolScreen::Health) => self.health_scanning,
            Some(_) => false,
            None => match self.active_tab {
                ViewTab::Files => self.fs_scanning,
                ViewTab::Apps => self.apps_scanning,
            },
        };
        if active_tab_scanning {
            if key.modifiers.contains(KeyModifiers::CONTROL) {
                return match key.code {
                    KeyCode::Char('h') => self.open_tool_screen(ToolScreen::Health),
                    KeyCode::Char('r') => self.open_tool_screen(ToolScreen::Restore),
                    KeyCode::Char('t') => self.open_tool_screen(ToolScreen::Trash),
                    _ => TuiEffect::None,
                };
            }
            return match key.code {
                KeyCode::Esc => {
                    if self.active_screen == Some(ToolScreen::Health) {
                        self.health_scanning = false;
                        self.close_tool_screen();
                    }
                    TuiEffect::CancelScan
                }
                KeyCode::Char('q') => TuiEffect::Quit,
                KeyCode::Tab | KeyCode::Char('u') if self.active_screen.is_none() => {
                    self.toggle_tab()
                }
                KeyCode::Char('?') => {
                    self.popup = Popup::Help;
                    TuiEffect::None
                }
                KeyCode::Char('z') => {
                    self.popup = Popup::Settings { cursor: 0 };
                    TuiEffect::None
                }
                KeyCode::Char('U') => self.open_or_check_update(),
                _ => TuiEffect::None,
            };
        }

        if self.filter_active {
            return self.handle_filter_key(key);
        }

        let page = self.page_size.max(1);
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return match key.code {
                KeyCode::Char('u') => {
                    self.cursor = self.cursor.saturating_sub(page);
                    TuiEffect::None
                }
                KeyCode::Char('d') => {
                    let row_count = self.visible_row_count();
                    if row_count > 0 {
                        self.cursor = (self.cursor + page).min(row_count - 1);
                    }
                    TuiEffect::None
                }
                KeyCode::Char('f') => {
                    if self.deep_find_supported() {
                        if !self.filter_active && self.filter_query.is_empty() && !self.filter_deep
                        {
                            self.filter_active = true;
                            self.filter_deep = true;
                            self.search_cursor_on = true;
                        } else {
                            self.filter_deep = !self.filter_deep;
                        }
                        self.clamp_cursor();
                    } else {
                        self.filter_active = true;
                        self.filter_deep = false;
                        self.search_cursor_on = true;
                        if self.active_screen.is_none() {
                            self.clamp_cursor();
                        }
                    }
                    TuiEffect::None
                }
                KeyCode::Char('h') => self.open_tool_screen(ToolScreen::Health),
                KeyCode::Char('r') => self.open_tool_screen(ToolScreen::Restore),
                KeyCode::Char('t') => self.open_tool_screen(ToolScreen::Trash),
                _ => TuiEffect::None,
            };
        }

        match key.code {
            KeyCode::Char('q') => TuiEffect::Quit,
            KeyCode::Char('?') => {
                self.popup = Popup::Help;
                TuiEffect::None
            }
            KeyCode::Tab | KeyCode::Char('u') => {
                if self.active_screen.is_some() {
                    self.close_tool_screen()
                } else {
                    self.toggle_tab()
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.cursor = self.cursor.saturating_sub(1);
                TuiEffect::None
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let row_count = self.visible_row_count();
                if row_count > 0 && self.cursor + 1 < row_count {
                    self.cursor += 1;
                }
                TuiEffect::None
            }
            KeyCode::PageUp => {
                self.cursor = self.cursor.saturating_sub(page);
                TuiEffect::None
            }
            KeyCode::PageDown => {
                let row_count = self.visible_row_count();
                if row_count > 0 {
                    self.cursor = (self.cursor + page).min(row_count - 1);
                }
                TuiEffect::None
            }
            KeyCode::Home | KeyCode::Char('^') => {
                self.cursor = 0;
                TuiEffect::None
            }
            KeyCode::End | KeyCode::Char('G') => {
                let row_count = self.visible_row_count();
                if row_count > 0 {
                    self.cursor = row_count - 1;
                }
                TuiEffect::None
            }
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => {
                let rows = self.visible_rows();
                self.enter_selected(&rows)
            }
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Backspace | KeyCode::Char('<') => {
                if self.active_screen.is_none() {
                    self.go_up()
                } else {
                    TuiEffect::None
                }
            }
            KeyCode::Esc => {
                if !self.filter_query.is_empty() || self.filter_deep {
                    self.clear_filter();
                    self.clamp_cursor();
                    TuiEffect::None
                } else if self.active_screen.is_some() {
                    self.close_tool_screen()
                } else {
                    self.go_up()
                }
            }
            KeyCode::Char('~') => {
                if self.active_screen.is_some() {
                    return TuiEffect::None;
                }
                self.apps_return_root = None;
                self.active_tab = ViewTab::Files;
                self.marked.clear();
                self.clear_filter();
                self.cursor = 0;
                let home = self.paths.home.clone();
                if self.saved_fs_context.is_some() {
                    let restore_eff = self.restore_saved_fs_context();
                    if self.navigate_to_fs_path(&home) {
                        return restore_eff;
                    }
                    if self.fs_scanning && home.starts_with(&self.scan_root) {
                        self.pending_fs_target = Some(home);
                        return restore_eff;
                    }
                }
                if self.navigate_to_fs_path(&home) {
                    return TuiEffect::None;
                }
                if self.fs_scanning && home.starts_with(&self.scan_root) {
                    self.pending_fs_target = Some(home);
                    return TuiEffect::None;
                }
                self.saved_fs_context = None;
                self.fs_trail.clear();
                self.fs_cursor_history.clear();
                self.scan_root = home.clone();
                self.pending_fs_target = Some(home);
                self.fs_scanning = true;
                TuiEffect::StartFsScan(self.scan_root.clone())
            }
            KeyCode::Char('f') | KeyCode::Char('/') => {
                self.filter_active = true;
                self.search_cursor_on = true;
                TuiEffect::None
            }
            KeyCode::Char('s') => {
                self.toggle_sort(SortField::Size, SortOrder::Desc);
                TuiEffect::None
            }
            KeyCode::Char('n') => {
                self.toggle_sort(SortField::Name, SortOrder::Asc);
                TuiEffect::None
            }
            KeyCode::Char('C') => {
                self.toggle_sort(SortField::Items, SortOrder::Desc);
                TuiEffect::None
            }
            KeyCode::Char('M') => {
                self.toggle_sort(SortField::Mtime, SortOrder::Desc);
                TuiEffect::None
            }
            KeyCode::Char('t') => {
                self.dirs_first = !self.dirs_first;
                self.clamp_cursor();
                TuiEffect::None
            }
            KeyCode::Char('a') => {
                self.size_mode = match self.size_mode {
                    SizeMode::DiskUsage => SizeMode::Apparent,
                    SizeMode::Apparent => SizeMode::DiskUsage,
                };
                self.clamp_cursor();
                TuiEffect::None
            }
            KeyCode::Char('c') => {
                self.show_counts = !self.show_counts;
                TuiEffect::None
            }
            KeyCode::Char('m') => {
                self.show_mtime = !self.show_mtime;
                TuiEffect::None
            }
            KeyCode::Char('g') => {
                self.graph_mode = match self.graph_mode {
                    GraphMode::Both => GraphMode::Bar,
                    GraphMode::Bar => GraphMode::Percent,
                    GraphMode::Percent => GraphMode::None,
                    GraphMode::None => GraphMode::Both,
                };
                TuiEffect::None
            }
            KeyCode::Char('e') => {
                self.show_hidden = !self.show_hidden;
                self.clamp_cursor();
                TuiEffect::None
            }
            KeyCode::Char('B') => {
                self.auto_backup = !self.auto_backup;
                self.status_msg = format!(
                    "Auto-backup {}",
                    if self.auto_backup { "ON" } else { "OFF" }
                );
                TuiEffect::None
            }
            KeyCode::Char(' ') => {
                let rows = self.visible_rows();
                let row_count = rows.len();
                if let Some(row) = rows.get(self.cursor) {
                    let mut toggled = false;
                    match row {
                        DisplayRow::FsChild { path, .. } | DisplayRow::AppArtifact { path, .. } => {
                            if !self.marked.remove(path) {
                                self.marked.insert(path.clone());
                            }
                            toggled = true;
                        }
                        DisplayRow::App { name, .. } => {
                            if !self.marked_apps.remove(name) {
                                self.marked_apps.insert(name.clone());
                            }
                            toggled = true;
                        }
                        DisplayRow::TrashEntry { id, .. } => {
                            if !self.marked_trash.remove(id) {
                                self.marked_trash.insert(id.clone());
                            }
                            toggled = true;
                        }
                        DisplayRow::BackupEntry { summary, .. } => {
                            if !self.marked_backups.remove(&summary.archive_path) {
                                self.marked_backups.insert(summary.archive_path.clone());
                            }
                            toggled = true;
                        }
                        DisplayRow::HealthItem { entry, .. } => {
                            if !self.marked_health.remove(&entry.id) {
                                self.marked_health.insert(entry.id.clone());
                            }
                            toggled = true;
                        }
                        DisplayRow::Parent => {}
                    }
                    if toggled && self.cursor + 1 < row_count {
                        self.cursor += 1;
                    }
                }
                TuiEffect::None
            }
            KeyCode::Char('i') => {
                let rows = self.visible_rows();
                self.open_info(&rows, guard)
            }
            KeyCode::Char('d') => {
                let rows = self.visible_rows();
                self.prepare_delete(&rows, guard)
            }
            KeyCode::Char('x') => {
                if self.active_screen.is_none() {
                    let rows = self.visible_rows();
                    self.prepare_trash(&rows, guard)
                } else {
                    TuiEffect::None
                }
            }
            KeyCode::Char('E') => {
                if self.active_screen == Some(ToolScreen::Trash) && !self.trash_items.is_empty() {
                    let total_bytes = self.trash_items.iter().map(|i| i.size_bytes).sum();
                    self.popup = Popup::ConfirmEmptyTrash {
                        count: self.trash_items.len(),
                        total_bytes,
                        confirm_yes: false,
                    };
                }
                TuiEffect::None
            }
            KeyCode::Char('R') => match self.active_screen {
                Some(ToolScreen::Trash) => {
                    self.prepare_restore_trash();
                    TuiEffect::None
                }
                Some(ToolScreen::Restore) => self.prepare_restore_backup(),
                _ => TuiEffect::None,
            },
            KeyCode::Char('P') => {
                if self.active_screen == Some(ToolScreen::Restore) {
                    self.prepare_prune_backups();
                }
                TuiEffect::None
            }
            KeyCode::Char('T') => {
                if self.active_screen.is_none() {
                    self.prepare_trim_cache(guard);
                }
                TuiEffect::None
            }
            KeyCode::Char('p') => {
                if self.active_screen.is_none() {
                    let rows = self.visible_rows();
                    self.prepare_purge_app(&rows)
                } else {
                    TuiEffect::None
                }
            }
            KeyCode::Char('r') => self.refresh_current(),
            KeyCode::Char('b') => {
                if self.active_screen.is_none() {
                    TuiEffect::SpawnShell(self.current_dir_path())
                } else {
                    TuiEffect::None
                }
            }
            KeyCode::Char('z') => {
                self.popup = Popup::Settings { cursor: 0 };
                TuiEffect::None
            }
            KeyCode::Char('U') => self.open_or_check_update(),
            _ => TuiEffect::None,
        }
    }

    fn open_or_check_update(&mut self) -> TuiEffect {
        if let Some(info) = self.pending_update.clone() {
            self.popup = Popup::UpdateAvailable {
                info,
                choice: UpdateChoice::Later,
                note: None,
            };
            TuiEffect::None
        } else {
            TuiEffect::CheckForUpdates
        }
    }
}
