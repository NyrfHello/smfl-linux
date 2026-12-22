use crossterm::event::{KeyCode, KeyEvent};

use super::super::{Popup, SETTING_ITEMS, TuiEffect, TuiState, UpdateChoice};

enum ConfirmAction {
    Close,
    Confirm,
    Continue,
}

fn handle_simple_confirm_key(
    code: KeyCode,
    confirm_yes: &mut bool,
    scroll: &mut usize,
    total_items: usize,
    visible_items: usize,
) -> ConfirmAction {
    match code {
        KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('q') => ConfirmAction::Close,
        KeyCode::Up | KeyCode::Char('k') => {
            *scroll = scroll.saturating_sub(1);
            ConfirmAction::Continue
        }
        KeyCode::Down | KeyCode::Char('j') => {
            let max_scroll = total_items.saturating_sub(visible_items);
            if *scroll < max_scroll {
                *scroll += 1;
            }
            ConfirmAction::Continue
        }
        KeyCode::Left | KeyCode::Right | KeyCode::Tab | KeyCode::Char('h') | KeyCode::Char('l') => {
            *confirm_yes = !*confirm_yes;
            ConfirmAction::Continue
        }
        KeyCode::Char('y') | KeyCode::Enter => {
            if code == KeyCode::Enter && !*confirm_yes {
                ConfirmAction::Close
            } else {
                ConfirmAction::Confirm
            }
        }
        _ => ConfirmAction::Continue,
    }
}

impl TuiState {
    pub(super) fn handle_popup_key(&mut self, key: KeyEvent) -> TuiEffect {
        let settings_action = match &mut self.popup {
            Popup::Settings { cursor } => match key.code {
                KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('z') => {
                    self.popup = Popup::None;
                    return TuiEffect::None;
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    *cursor = if *cursor == 0 {
                        SETTING_ITEMS.len() - 1
                    } else {
                        *cursor - 1
                    };
                    return TuiEffect::None;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    *cursor = (*cursor + 1) % SETTING_ITEMS.len();
                    return TuiEffect::None;
                }
                KeyCode::Char('w') => return self.save_config_effect(),
                KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Right | KeyCode::Char('l') => {
                    Some((SETTING_ITEMS[*cursor], true))
                }
                KeyCode::Left | KeyCode::Char('h') => Some((SETTING_ITEMS[*cursor], false)),
                _ => return TuiEffect::None,
            },
            _ => None,
        };
        if let Some((item, forward)) = settings_action {
            return self.apply_setting_step(item, forward);
        }

        if let Some(eff) = self.handle_purge_popup_key(key) {
            return eff;
        }

        match &mut self.popup {
            Popup::None
            | Popup::Settings { .. }
            | Popup::ConfirmPurgeApp { .. }
            | Popup::ConfirmPurgeBatch { .. } => TuiEffect::None,
            Popup::Help => {
                if matches!(
                    key.code,
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('?')
                ) {
                    self.popup = Popup::None;
                }
                TuiEffect::None
            }
            Popup::Info(_) => {
                if matches!(
                    key.code,
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('i')
                ) {
                    self.popup = Popup::None;
                }
                TuiEffect::None
            }
            Popup::Notice { .. } => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q')) {
                    self.popup = Popup::None;
                }
                TuiEffect::None
            }
            Popup::ConfirmDelete {
                title,
                targets,
                confirm_yes,
                scroll,
                ..
            } => match key.code {
                KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('q') => {
                    self.popup = Popup::None;
                    TuiEffect::None
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    *scroll = scroll.saturating_sub(1);
                    TuiEffect::None
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    let max_scroll = targets.len().saturating_sub(5);
                    if *scroll < max_scroll {
                        *scroll += 1;
                    }
                    TuiEffect::None
                }
                KeyCode::Char('b') | KeyCode::Char('B') => {
                    self.auto_backup = !self.auto_backup;
                    TuiEffect::None
                }
                KeyCode::Left
                | KeyCode::Right
                | KeyCode::Tab
                | KeyCode::Char('h')
                | KeyCode::Char('l') => {
                    *confirm_yes = !*confirm_yes;
                    TuiEffect::None
                }
                KeyCode::Char('y') | KeyCode::Enter => {
                    if key.code == KeyCode::Enter && !*confirm_yes {
                        self.popup = Popup::None;
                        return TuiEffect::None;
                    }
                    let eff = TuiEffect::ExecuteDelete {
                        targets: targets.clone(),
                        label: title.clone(),
                        backup: self.auto_backup,
                    };
                    self.popup = Popup::None;
                    eff
                }
                _ => TuiEffect::None,
            },
            Popup::ConfirmTrash {
                title,
                targets,
                confirm_yes,
                scroll,
                ..
            } => match handle_simple_confirm_key(key.code, confirm_yes, scroll, targets.len(), 5) {
                ConfirmAction::Close => {
                    self.popup = Popup::None;
                    TuiEffect::None
                }
                ConfirmAction::Confirm => {
                    let eff = TuiEffect::ExecuteTrash {
                        targets: targets.clone(),
                        label: title.clone(),
                    };
                    self.popup = Popup::None;
                    eff
                }
                ConfirmAction::Continue => TuiEffect::None,
            },
            Popup::ConfirmRestoreTrash {
                items,
                confirm_yes,
                scroll,
            } => match handle_simple_confirm_key(key.code, confirm_yes, scroll, items.len(), 5) {
                ConfirmAction::Close => {
                    self.popup = Popup::None;
                    TuiEffect::None
                }
                ConfirmAction::Confirm => {
                    let eff = TuiEffect::ExecuteTrashRestore {
                        items: items.clone(),
                    };
                    self.popup = Popup::None;
                    eff
                }
                ConfirmAction::Continue => TuiEffect::None,
            },
            Popup::ConfirmDeleteTrash {
                items,
                confirm_yes,
                scroll,
                ..
            } => match handle_simple_confirm_key(key.code, confirm_yes, scroll, items.len(), 5) {
                ConfirmAction::Close => {
                    self.popup = Popup::None;
                    TuiEffect::None
                }
                ConfirmAction::Confirm => {
                    let eff = TuiEffect::ExecuteTrashDelete {
                        items: items.clone(),
                    };
                    self.popup = Popup::None;
                    eff
                }
                ConfirmAction::Continue => TuiEffect::None,
            },
            Popup::ConfirmEmptyTrash { confirm_yes, .. } => {
                let mut dummy_scroll = 0;
                match handle_simple_confirm_key(key.code, confirm_yes, &mut dummy_scroll, 0, 1) {
                    ConfirmAction::Close => {
                        self.popup = Popup::None;
                        TuiEffect::None
                    }
                    ConfirmAction::Confirm => {
                        self.popup = Popup::None;
                        TuiEffect::ExecuteEmptyTrash
                    }
                    ConfirmAction::Continue => TuiEffect::None,
                }
            }
            Popup::ConfirmRestore {
                summary,
                remove_after_restore,
                confirm_yes,
                ..
            } => {
                if matches!(
                    key.code,
                    KeyCode::Char(' ') | KeyCode::Char('r') | KeyCode::Char('R')
                ) {
                    *remove_after_restore = !*remove_after_restore;
                    return TuiEffect::None;
                }
                let mut dummy_scroll = 0;
                match handle_simple_confirm_key(key.code, confirm_yes, &mut dummy_scroll, 0, 1) {
                    ConfirmAction::Close => {
                        self.popup = Popup::None;
                        TuiEffect::None
                    }
                    ConfirmAction::Confirm => {
                        let eff = TuiEffect::ExecuteRestoreBackup {
                            summary: summary.clone(),
                            remove_after_restore: *remove_after_restore,
                        };
                        self.popup = Popup::None;
                        eff
                    }
                    ConfirmAction::Continue => TuiEffect::None,
                }
            }
            Popup::ConfirmDeleteBackups {
                targets,
                confirm_yes,
                scroll,
                ..
            } => match handle_simple_confirm_key(key.code, confirm_yes, scroll, targets.len(), 5) {
                ConfirmAction::Close => {
                    self.popup = Popup::None;
                    TuiEffect::None
                }
                ConfirmAction::Confirm => {
                    let paths = targets.iter().map(|b| b.archive_path.clone()).collect();
                    self.popup = Popup::None;
                    TuiEffect::ExecuteDeleteBackups(paths)
                }
                ConfirmAction::Continue => TuiEffect::None,
            },
            Popup::ConfirmPruneBackups {
                doomed,
                confirm_yes,
                scroll,
                ..
            } => match handle_simple_confirm_key(key.code, confirm_yes, scroll, doomed.len(), 5) {
                ConfirmAction::Close => {
                    self.popup = Popup::None;
                    TuiEffect::None
                }
                ConfirmAction::Confirm => {
                    let paths = doomed.iter().map(|b| b.archive_path.clone()).collect();
                    self.popup = Popup::None;
                    TuiEffect::ExecuteDeleteBackups(paths)
                }
                ConfirmAction::Continue => TuiEffect::None,
            },
            Popup::BackupManifest {
                entries, scroll, ..
            } => match key.code {
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('i') => {
                    self.popup = Popup::None;
                    TuiEffect::None
                }
                KeyCode::Up | KeyCode::Char('k') | KeyCode::PageUp => {
                    *scroll = scroll.saturating_sub(1);
                    TuiEffect::None
                }
                KeyCode::Down | KeyCode::Char('j') | KeyCode::PageDown => {
                    let max_scroll = entries.len().saturating_sub(8);
                    if *scroll < max_scroll {
                        *scroll += 1;
                    }
                    TuiEffect::None
                }
                _ => TuiEffect::None,
            },
            Popup::ConfirmHealthClean {
                entries,
                confirm_yes,
                scroll,
                ..
            } => {
                if matches!(key.code, KeyCode::Char('b') | KeyCode::Char('B')) {
                    self.auto_backup = !self.auto_backup;
                    return TuiEffect::None;
                }
                match handle_simple_confirm_key(key.code, confirm_yes, scroll, entries.len(), 5) {
                    ConfirmAction::Close => {
                        self.popup = Popup::None;
                        TuiEffect::None
                    }
                    ConfirmAction::Confirm => {
                        let eff = TuiEffect::ExecuteHealthClean {
                            entries: entries.clone(),
                            backup: self.auto_backup,
                        };
                        self.popup = Popup::None;
                        eff
                    }
                    ConfirmAction::Continue => TuiEffect::None,
                }
            }
            Popup::ConfirmSudoRemove {
                targets,
                confirm_yes,
                scroll,
            } => match handle_simple_confirm_key(key.code, confirm_yes, scroll, targets.len(), 5) {
                ConfirmAction::Close => {
                    self.popup = Popup::None;
                    TuiEffect::None
                }
                ConfirmAction::Confirm => {
                    let eff = TuiEffect::ExecuteSudoRemove {
                        targets: targets.clone(),
                    };
                    self.popup = Popup::None;
                    eff
                }
                ConfirmAction::Continue => TuiEffect::None,
            },
            Popup::UpdateAvailable { info, choice, .. } => match key.code {
                KeyCode::Esc => {
                    self.popup = Popup::None;
                    self.pending_update = None;
                    TuiEffect::DismissUpdate
                }
                KeyCode::Left | KeyCode::Char('h') => {
                    *choice = choice.prev();
                    TuiEffect::None
                }
                KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => {
                    *choice = choice.next();
                    TuiEffect::None
                }
                KeyCode::Char('c') | KeyCode::Char('C') => TuiEffect::OpenChangelog,
                KeyCode::Char('s') | KeyCode::Char('S') => {
                    let ver = info.new_version.clone();
                    self.popup = Popup::None;
                    self.pending_update = None;
                    TuiEffect::SkipUpdateVersion(ver)
                }
                KeyCode::Enter => match *choice {
                    UpdateChoice::Yes => {
                        let chosen = info.clone();
                        self.popup = Popup::None;
                        TuiEffect::ExecuteSelfUpdate(chosen)
                    }
                    UpdateChoice::Later => {
                        self.popup = Popup::None;
                        self.pending_update = None;
                        TuiEffect::DismissUpdate
                    }
                    UpdateChoice::Skip => {
                        let ver = info.new_version.clone();
                        self.popup = Popup::None;
                        self.pending_update = None;
                        TuiEffect::SkipUpdateVersion(ver)
                    }
                },
                _ => TuiEffect::None,
            },
        }
    }
}
