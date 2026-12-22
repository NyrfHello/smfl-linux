use crate::config::{Config, ThemeName};
use crate::ui::theme::Palette;

use super::{GraphMode, SettingItem, SizeMode, TuiEffect, TuiState, ViewTab};

impl TuiState {
    pub fn apply_config(&mut self, config: &Config, palette: Palette) {
        self.theme = palette.theme;
        self.confirm_prompt = config.general.confirm_prompt;
        self.update_check = config.general.update_check;
    }

    pub fn setting_display(&self, item: SettingItem) -> (&'static str, String, bool) {
        let bool_label = |b: bool| {
            if b {
                "ON".to_string()
            } else {
                "OFF".to_string()
            }
        };
        match item {
            SettingItem::AutoBackup => (
                "Rollback backup on delete",
                bool_label(self.auto_backup),
                true,
            ),
            SettingItem::Theme => (
                "Color theme (live)",
                theme_label(self.theme).to_string(),
                true,
            ),
            SettingItem::ConfirmPrompt => (
                "CLI delete confirmations",
                bool_label(self.confirm_prompt),
                true,
            ),
            SettingItem::SizeMode => (
                "Size display unit",
                self.size_mode.label().to_string(),
                false,
            ),
            SettingItem::ShowHidden => {
                ("Show hidden dotfiles", bool_label(self.show_hidden), false)
            }
            SettingItem::DirsFirst => (
                "Directories before files",
                bool_label(self.dirs_first),
                false,
            ),
            SettingItem::ShowCounts => ("Show item counts", bool_label(self.show_counts), false),
            SettingItem::ShowMtime => ("Show modified times", bool_label(self.show_mtime), false),
            SettingItem::GraphMode => (
                "Usage graph display",
                graph_mode_label(self.graph_mode).to_string(),
                false,
            ),
            SettingItem::DeepScan => ("Deep home dotfile scan", bool_label(self.deep_scan), false),
            SettingItem::UpdateCheck => {
                ("Startup update check", bool_label(self.update_check), true)
            }
        }
    }

    pub(super) fn apply_setting_step(&mut self, item: SettingItem, forward: bool) -> TuiEffect {
        match item {
            SettingItem::AutoBackup => {
                self.auto_backup = !self.auto_backup;
                self.save_config_effect()
            }
            SettingItem::Theme => {
                self.theme = cycle_theme(self.theme, forward);
                self.save_config_effect()
            }
            SettingItem::ConfirmPrompt => {
                self.confirm_prompt = !self.confirm_prompt;
                self.save_config_effect()
            }
            SettingItem::SizeMode => {
                self.size_mode = match self.size_mode {
                    SizeMode::DiskUsage => SizeMode::Apparent,
                    SizeMode::Apparent => SizeMode::DiskUsage,
                };
                self.clamp_cursor();
                TuiEffect::None
            }
            SettingItem::ShowHidden => {
                self.show_hidden = !self.show_hidden;
                self.clamp_cursor();
                TuiEffect::None
            }
            SettingItem::DirsFirst => {
                self.dirs_first = !self.dirs_first;
                self.clamp_cursor();
                TuiEffect::None
            }
            SettingItem::ShowCounts => {
                self.show_counts = !self.show_counts;
                TuiEffect::None
            }
            SettingItem::ShowMtime => {
                self.show_mtime = !self.show_mtime;
                TuiEffect::None
            }
            SettingItem::GraphMode => {
                self.graph_mode = cycle_graph_mode(self.graph_mode, forward);
                TuiEffect::None
            }
            SettingItem::DeepScan => {
                self.deep_scan = !self.deep_scan;
                self.apps_loaded = false;
                if self.active_tab == ViewTab::Apps {
                    self.apps_scanning = true;
                    TuiEffect::StartAppsScan
                } else if self.apps_scanning {
                    self.apps_scanning = false;
                    TuiEffect::CancelAppsScan
                } else {
                    TuiEffect::None
                }
            }
            SettingItem::UpdateCheck => {
                self.update_check = !self.update_check;
                self.save_config_effect()
            }
        }
    }

    pub(super) fn save_config_effect(&self) -> TuiEffect {
        TuiEffect::SaveConfigSettings {
            auto_backup: self.auto_backup,
            theme: self.theme,
            confirm_prompt: self.confirm_prompt,
            update_check: self.update_check,
        }
    }
}

fn theme_label(theme: ThemeName) -> &'static str {
    match theme {
        ThemeName::Retro => "retro",
        ThemeName::Amber => "amber",
        ThemeName::Cyber => "cyber",
        ThemeName::Plain => "plain",
    }
}

fn cycle_option<T: Copy + PartialEq>(order: &[T], current: T, forward: bool) -> T {
    let idx = order.iter().position(|item| *item == current).unwrap_or(0);
    let next = if forward {
        (idx + 1) % order.len()
    } else {
        (idx + order.len() - 1) % order.len()
    };
    order[next]
}

fn cycle_theme(theme: ThemeName, forward: bool) -> ThemeName {
    cycle_option(
        &[
            ThemeName::Retro,
            ThemeName::Amber,
            ThemeName::Cyber,
            ThemeName::Plain,
        ],
        theme,
        forward,
    )
}

fn graph_mode_label(mode: GraphMode) -> &'static str {
    match mode {
        GraphMode::Both => "Bar+Pct",
        GraphMode::Bar => "Bar",
        GraphMode::Percent => "Percent",
        GraphMode::None => "Off",
    }
}

fn cycle_graph_mode(mode: GraphMode, forward: bool) -> GraphMode {
    cycle_option(
        &[
            GraphMode::Both,
            GraphMode::Bar,
            GraphMode::Percent,
            GraphMode::None,
        ],
        mode,
        forward,
    )
}
