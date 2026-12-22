use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::Config;
use crate::error::Result;
use crate::paths::SystemPaths;
use crate::safety::SafetyGuard;
use crate::ui::theme::Palette;
use crate::ui::tui::actions::{
    run_sudo_remove_action, spawn_bg_backup_inspect, spawn_bg_backups_load,
    spawn_bg_batch_purge_prepare, spawn_bg_path_owner, spawn_bg_purge_prepare,
    spawn_bg_restore_prepare, spawn_bg_trash_load, start_batch_purge_action, start_delete_action,
    start_delete_backups_action, start_empty_trash_action, start_health_clean_action,
    start_purge_app_action, start_restore_backup_action, start_trash_action,
    start_trash_delete_action, start_trash_restore_action, trigger_fs_rescan,
};
use crate::ui::tui::channels::TuiChannels;
use crate::ui::tui::model::{Popup, TuiEffect, TuiState, ViewTab};
use crate::ui::tui::scanner_bg::{spawn_apps_scan, spawn_fs_scan, spawn_health_scan};
use crate::ui::tui::terminal::TerminalGuard;

#[allow(clippy::too_many_arguments)]
pub(super) fn dispatch_effect(
    eff: TuiEffect,
    term: &mut TerminalGuard,
    state: &mut TuiState,
    ch: &mut TuiChannels,
    active_config: &mut Config,
    active_palette: &mut Palette,
    paths: &SystemPaths,
    guard: &SafetyGuard,
    running: &mut bool,
) -> Result<()> {
    match eff {
        TuiEffect::None => {}
        TuiEffect::Quit => {
            ch.cancel_all();
            *running = false;
        }
        TuiEffect::CancelScan => {
            if state.action_running {
                ch.action_cancel.store(true, Ordering::Relaxed);
                state.status_msg = "Cancelling operation...".into();
            } else if ch.health_rx.is_some() && !state.health_scanning {
                ch.health_cancel.store(true, Ordering::Relaxed);
                ch.health_rx = None;
                state.status_msg = "Health scan aborted.".into();
            } else {
                match state.active_tab {
                    ViewTab::Files => {
                        ch.fs_cancel.store(true, Ordering::Relaxed);
                        state.fs_scanning = false;
                        state.pending_fs_target = None;
                        ch.fs_rx = None;
                    }
                    ViewTab::Apps => {
                        ch.apps_cancel.store(true, Ordering::Relaxed);
                        state.apps_scanning = false;
                        ch.apps_rx = None;
                    }
                }
                state.status_msg = "Scan aborted.".into();
            }
        }
        TuiEffect::CancelFsScan => {
            ch.fs_cancel.store(true, Ordering::Relaxed);
            ch.fs_rx = None;
            state.fs_scanning = false;
            state.pending_fs_target = None;
        }
        TuiEffect::CancelAppsScan => {
            ch.apps_cancel.store(true, Ordering::Relaxed);
            ch.apps_rx = None;
            state.apps_scanning = false;
        }
        TuiEffect::StartFsScan(new_root) => {
            ch.fs_cancel.store(true, Ordering::Relaxed);
            ch.fs_cancel = Arc::new(AtomicBool::new(false));
            state.fs_scanning = true;
            state.fs_progress = Default::default();
            ch.fs_rx = Some(spawn_fs_scan(
                new_root,
                paths.clone(),
                Arc::clone(&ch.fs_cancel),
            ));
        }
        TuiEffect::StartAppsScan => {
            trigger_apps_rescan(state, paths, active_config, guard, ch);
        }
        TuiEffect::StartHealthScan => {
            ch.health_cancel.store(true, Ordering::Relaxed);
            ch.health_cancel = Arc::new(AtomicBool::new(false));
            state.health_scanning = true;
            ch.health_rx = Some(spawn_health_scan(
                paths.clone(),
                active_config.clone(),
                guard.clone(),
                Arc::clone(&ch.health_cancel),
            ));
        }
        TuiEffect::ExecuteHealthClean {
            entries,
            backup: do_backup,
        } => {
            start_health_clean_action(
                term,
                state,
                entries,
                do_backup,
                paths,
                guard,
                &mut ch.action_cancel,
                &mut ch.action_rx,
            )?;
        }
        TuiEffect::LoadBackups => {
            ch.next_prep_req_id();
            state.status_msg = "Loading rollback backups...".into();
            ch.bg_rxs.push(spawn_bg_backups_load(paths.clone()));
        }
        TuiEffect::InspectBackupArchive(summary) => {
            ch.next_prep_req_id();
            state.status_msg = "Inspecting backup archive...".into();
            ch.bg_rxs.push(spawn_bg_backup_inspect(summary));
        }
        TuiEffect::PrepareRestoreBackup(summary) => {
            let req_id = ch.next_prep_req_id();
            state.status_msg = format!("Inspecting restore paths in {}...", summary.file_name);
            ch.bg_rxs
                .push(spawn_bg_restore_prepare(req_id, summary, guard.clone()));
        }
        TuiEffect::ExecuteRestoreBackup {
            summary,
            remove_after_restore,
        } => {
            start_restore_backup_action(
                state,
                summary,
                remove_after_restore,
                paths,
                guard,
                &mut ch.action_cancel,
                &mut ch.action_rx,
            );
        }
        TuiEffect::ExecuteDeleteBackups(archive_paths) => {
            start_delete_backups_action(
                state,
                archive_paths,
                paths,
                guard,
                &mut ch.action_cancel,
                &mut ch.action_rx,
            );
        }
        TuiEffect::LoadTrash => {
            ch.next_prep_req_id();
            state.status_msg = "Loading Trash...".into();
            ch.bg_rxs.push(spawn_bg_trash_load(paths.clone()));
        }
        TuiEffect::ExecuteTrash { targets, label } => {
            start_trash_action(
                state,
                targets,
                label,
                paths,
                guard,
                &mut ch.action_cancel,
                &mut ch.action_rx,
            );
        }
        TuiEffect::ExecuteTrashRestore { items } => {
            start_trash_restore_action(
                state,
                items,
                paths,
                guard,
                &mut ch.action_cancel,
                &mut ch.action_rx,
            );
        }
        TuiEffect::ExecuteTrashDelete { items } => {
            start_trash_delete_action(
                state,
                items,
                paths,
                guard,
                &mut ch.action_cancel,
                &mut ch.action_rx,
            );
        }
        TuiEffect::ExecuteEmptyTrash => {
            start_empty_trash_action(
                state,
                paths,
                guard,
                &mut ch.action_cancel,
                &mut ch.action_rx,
            );
        }
        TuiEffect::InspectPathOwner(target_path) => {
            state.status_msg = "Inspecting package owner...".into();
            ch.bg_rxs
                .push(spawn_bg_path_owner(target_path, paths.clone()));
        }
        TuiEffect::PreparePurgeApp { app_name } => {
            let req_id = ch.next_prep_req_id();
            state.status_msg = format!("Preparing purge for {app_name}...");
            let apps = state
                .apps
                .iter()
                .filter(|a| a.name == app_name)
                .cloned()
                .collect();
            ch.bg_rxs.push(spawn_bg_purge_prepare(
                req_id,
                apps,
                app_name,
                paths.clone(),
            ));
        }
        TuiEffect::PrepareBatchPurge { app_names } => {
            let req_id = ch.next_prep_req_id();
            state.status_msg = format!("Preparing purge for {} app(s)...", app_names.len());
            let apps = state
                .apps
                .iter()
                .filter(|a| app_names.contains(&a.name))
                .cloned()
                .collect();
            ch.bg_rxs.push(spawn_bg_batch_purge_prepare(
                req_id,
                apps,
                app_names,
                paths.clone(),
            ));
        }
        TuiEffect::ExecuteDelete {
            targets,
            label,
            backup: do_backup,
        } => {
            start_delete_action(
                state,
                targets,
                label,
                do_backup,
                paths,
                guard,
                &mut ch.action_cancel,
                &mut ch.action_rx,
            );
        }
        TuiEffect::ExecutePurgeApp {
            app,
            backup: do_backup,
            purge_native,
            stop_procs,
            references,
            clean_mimeapps,
        } => {
            start_purge_app_action(
                term,
                state,
                app,
                do_backup,
                purge_native,
                stop_procs,
                references,
                clean_mimeapps,
                paths,
                guard,
                &mut ch.action_cancel,
                &mut ch.action_rx,
            )?;
        }
        TuiEffect::ExecutePurgeBatch {
            apps,
            backup: do_backup,
            purge_native,
            stop_procs,
            references,
            clean_mimeapps,
        } => {
            start_batch_purge_action(
                term,
                state,
                apps,
                do_backup,
                purge_native,
                stop_procs,
                references,
                clean_mimeapps,
                paths,
                guard,
                &mut ch.action_cancel,
                &mut ch.action_rx,
            )?;
        }
        TuiEffect::ExecuteSudoRemove { targets } => {
            if run_sudo_remove_action(term, state, targets, paths, guard)? {
                trigger_fs_rescan(state, paths, &mut ch.fs_cancel, &mut ch.fs_rx);
            }
        }
        TuiEffect::SaveConfigSettings {
            auto_backup,
            theme,
            confirm_prompt,
            update_check,
        } => save_config_settings(
            state,
            ch,
            active_config,
            active_palette,
            paths,
            auto_backup,
            theme,
            confirm_prompt,
            update_check,
        ),
        TuiEffect::SpawnShell(dir) => {
            let shell = std::env::var("SHELL")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "/bin/sh".into());
            term.suspend()?;
            let shell_res = Command::new(&shell).current_dir(&dir).status();
            term.resume()?;
            if let Err(err) = shell_res {
                state.popup = Popup::Notice {
                    title: "Shell Spawn Failed".into(),
                    message: format!("Failed to start '{shell}': {err}"),
                    is_error: true,
                };
            } else {
                match state.active_tab {
                    ViewTab::Files => {
                        trigger_fs_rescan(state, paths, &mut ch.fs_cancel, &mut ch.fs_rx);
                        if !state.apps_scanning {
                            state.apps_loaded = false;
                        }
                    }
                    ViewTab::Apps => {
                        state.apps_loaded = false;
                        trigger_apps_rescan(state, paths, active_config, guard, ch);
                    }
                }
            }
        }
        eff @ (TuiEffect::CheckForUpdates
        | TuiEffect::DismissUpdate
        | TuiEffect::SkipUpdateVersion(_)
        | TuiEffect::OpenChangelog) => apply_update_effect(eff, state, ch, paths),
        TuiEffect::ExecuteSelfUpdate(info) => match crate::update::exe_target_and_dir() {
            Ok((target_exe, exe_dir)) if crate::update::is_dir_writable(&exe_dir) => {
                ch.cancel_all();
                term.suspend()?;
                *running = false;
                crate::update::perform_self_update(&info, &target_exe, &exe_dir)?;
            }
            Ok((_, exe_dir)) => {
                let _ = crate::update::record_update_cooldown(paths);
                state.popup = Popup::Notice {
                    title: "Update via Package Manager".into(),
                    message: crate::update::package_manager_update_notice(&exe_dir),
                    is_error: false,
                };
            }
            Err(err) => {
                state.popup = Popup::Notice {
                    title: "Update Failed".into(),
                    message: err.to_string(),
                    is_error: true,
                };
            }
        },
    }
    Ok(())
}

fn trigger_apps_rescan(
    state: &mut TuiState,
    paths: &SystemPaths,
    active_config: &Config,
    guard: &SafetyGuard,
    ch: &mut TuiChannels,
) {
    ch.apps_cancel.store(true, Ordering::Relaxed);
    ch.apps_cancel = Arc::new(AtomicBool::new(false));
    state.apps_scanning = true;
    state.apps_progress = Default::default();
    ch.apps_rx = Some(spawn_apps_scan(
        paths.clone(),
        active_config.clone(),
        guard.clone(),
        state.deep_scan,
        Arc::clone(&ch.apps_cancel),
    ));
}

#[allow(clippy::too_many_arguments)]
fn save_config_settings(
    state: &mut TuiState,
    ch: &mut TuiChannels,
    active_config: &mut Config,
    active_palette: &mut Palette,
    paths: &SystemPaths,
    auto_backup: bool,
    theme: crate::config::ThemeName,
    confirm_prompt: bool,
    update_check: bool,
) {
    let mut next_config = active_config.clone();
    next_config.general.auto_backup = auto_backup;
    next_config.general.theme = theme;
    next_config.general.confirm_prompt = confirm_prompt;
    next_config.general.update_check = update_check;
    match next_config.save(paths) {
        Ok(()) => {
            *active_config = next_config;
            *active_palette = Palette::new(theme);
            if !update_check {
                if !ch.manual_update_check {
                    ch.update_rx = None;
                }
                state.pending_update = None;
            }
            state.status_msg = format!(
                "Saved settings to {}",
                paths.display_path(&paths.app_config_file())
            );
        }
        Err(err) => {
            state.auto_backup = active_config.general.auto_backup;
            state.theme = active_config.general.theme;
            state.confirm_prompt = active_config.general.confirm_prompt;
            state.update_check = active_config.general.update_check;
            state.status_msg = format!("Config save failed: {err}");
            state.popup = Popup::Notice {
                title: "Config Save Failed".into(),
                message: err.to_string(),
                is_error: true,
            };
        }
    }
}

fn apply_update_effect(
    eff: TuiEffect,
    state: &mut TuiState,
    ch: &mut TuiChannels,
    paths: &SystemPaths,
) {
    match eff {
        TuiEffect::CheckForUpdates => match crate::update::exe_target_and_dir() {
            Ok((_, exe_dir)) if !crate::update::is_dir_writable(&exe_dir) => {
                state.popup = Popup::Notice {
                    title: "Update via Package Manager".into(),
                    message: crate::update::package_manager_update_notice(&exe_dir),
                    is_error: false,
                };
            }
            Ok(_) => {
                // Reuse an already in-flight startup/manual check rather than spawning a second curl thread
                ch.manual_update_check = true;
                if ch.update_rx.is_none() {
                    ch.update_rx = Some(crate::update::spawn_manual_update_check(paths.clone()));
                }
                state.status_msg = "Checking for updates...".into();
            }
            Err(err) => {
                state.popup = Popup::Notice {
                    title: "Update Check Failed".into(),
                    message: err.to_string(),
                    is_error: true,
                };
            }
        },
        TuiEffect::DismissUpdate => {
            if let Err(err) = crate::update::record_update_cooldown(paths) {
                state.status_msg = format!("Failed to save update cooldown: {err}");
            }
        }
        TuiEffect::SkipUpdateVersion(version) => {
            match crate::update::record_skipped_version(paths, &version) {
                Ok(()) => {
                    state.status_msg = format!("Skipped smfl v{version} update notifications.");
                }
                Err(err) => {
                    state.status_msg = format!("Failed to save skipped version: {err}");
                    state.popup = Popup::Notice {
                        title: "Update Cache Write Failed".into(),
                        message: err.to_string(),
                        is_error: true,
                    };
                }
            }
        }
        TuiEffect::OpenChangelog => match crate::update::open_changelog() {
            Ok(()) => {
                state.status_msg = format!("Opened changelog: {}", crate::update::CHANGELOG_URL);
            }
            Err(_) => {
                let fallback = format!("Changelog: {}", crate::update::CHANGELOG_URL);
                state.status_msg = fallback.clone();
                if let Popup::UpdateAvailable { ref mut note, .. } = state.popup {
                    *note = Some(fallback);
                }
            }
        },
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ThemeName;
    use crate::update::{UpdateCheckOutcome, UpdateInfo, update_cache_path};
    use std::sync::mpsc;
    use tempfile::TempDir;

    fn test_channels(rx: Option<mpsc::Receiver<UpdateCheckOutcome>>) -> TuiChannels {
        TuiChannels {
            fs_cancel: Arc::new(AtomicBool::new(false)),
            fs_rx: None,
            apps_cancel: Arc::new(AtomicBool::new(false)),
            apps_rx: None,
            health_cancel: Arc::new(AtomicBool::new(false)),
            health_rx: None,
            action_cancel: Arc::new(AtomicBool::new(false)),
            action_rx: None,
            bg_rxs: Vec::new(),
            update_rx: rx,
            manual_update_check: false,
            latest_prep_req_id: 0,
            pending_app: None,
        }
    }

    #[test]
    fn save_config_disabling_update_check_clears_badge_and_startup_rx() {
        let dir = TempDir::new().unwrap();
        let paths = SystemPaths::from_root(dir.path());
        let mut cfg = Config::default();
        let mut pal = Palette::new(ThemeName::Plain);
        let mut st = TuiState::new(paths.home.clone(), ViewTab::Apps, true, paths.clone());
        let (_tx, rx) = mpsc::channel();
        let mut ch = test_channels(Some(rx));
        st.pending_update = Some(UpdateInfo {
            new_version: "0.9.0".into(),
            installed_version: "0.2.25".into(),
            download_url: "https://example.invalid/smfl-linux-x86_64.tar.gz".into(),
            asset_size_bytes: None,
            sha256_url: None,
        });

        save_config_settings(
            &mut st,
            &mut ch,
            &mut cfg,
            &mut pal,
            &paths,
            true,
            ThemeName::Plain,
            true,
            false,
        );
        assert!(!cfg.general.update_check);
        assert!(st.pending_update.is_none());
        assert!(ch.update_rx.is_none());
    }

    #[test]
    fn check_for_updates_promotes_inflight_startup_and_skip_surfaces_errors() {
        let dir = TempDir::new().unwrap();
        let paths = SystemPaths::from_root(dir.path());
        let mut st = TuiState::new(paths.home.clone(), ViewTab::Apps, true, paths.clone());
        let (_tx, rx) = mpsc::channel();
        let mut ch = test_channels(Some(rx));

        apply_update_effect(TuiEffect::CheckForUpdates, &mut st, &mut ch, &paths);
        assert!(ch.manual_update_check);
        assert!(ch.update_rx.is_some());
        assert_eq!(st.status_msg, "Checking for updates...");

        apply_update_effect(
            TuiEffect::SkipUpdateVersion("0.9.0".into()),
            &mut st,
            &mut ch,
            &paths,
        );
        assert!(update_cache_path(&paths).is_file());
        assert!(st.status_msg.contains("Skipped smfl v0.9.0"));

        #[cfg(unix)]
        {
            let cache_dir = update_cache_path(&paths).parent().unwrap().to_path_buf();
            std::fs::remove_dir_all(&cache_dir).unwrap();
            let outside = dir.path().join("outside");
            std::fs::create_dir_all(&outside).unwrap();
            std::os::unix::fs::symlink(&outside, &cache_dir).unwrap();
            apply_update_effect(
                TuiEffect::SkipUpdateVersion("0.9.1".into()),
                &mut st,
                &mut ch,
                &paths,
            );
            assert!(matches!(st.popup, Popup::Notice { is_error: true, .. }));
        }
    }
}
