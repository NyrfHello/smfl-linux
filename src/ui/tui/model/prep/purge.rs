use std::collections::BTreeSet;

use crate::process::{RunningProcess, is_direct_process_match};
use crate::scanner::ScanQuery;
use crate::scanner::references::{
    ConfigReference, ExternalWritersIndex, scan_config_references,
    scan_config_references_with_writers,
};
use crate::ui::tui::scanner_bg::AppFootprint;

use super::super::{DisplayRow, Popup, TuiEffect, TuiState, ViewTab};

impl TuiState {
    pub(in crate::ui::tui::model) fn prepare_purge_app(
        &mut self,
        rows: &[DisplayRow],
    ) -> TuiEffect {
        if self.active_tab != ViewTab::Apps {
            return TuiEffect::None;
        }
        if self.selected_app_name.is_none() && self.marked_apps.len() > 1 {
            let app_names: Vec<String> = self
                .apps
                .iter()
                .filter(|a| self.marked_apps.contains(&a.name))
                .map(|a| a.name.clone())
                .collect();
            if !app_names.is_empty() {
                return TuiEffect::PrepareBatchPurge { app_names };
            }
            return TuiEffect::None;
        }
        let app_name_opt = if let Some(ref selected) = self.selected_app_name {
            Some(selected.clone())
        } else if self.marked_apps.len() == 1 {
            self.marked_apps.iter().next().cloned()
        } else if let Some(DisplayRow::App { name, .. }) = rows.get(self.cursor) {
            Some(name.clone())
        } else {
            None
        };

        let Some(name) = app_name_opt else {
            return TuiEffect::None;
        };
        if self.apps.iter().any(|a| a.name == name) {
            return TuiEffect::PreparePurgeApp { app_name: name };
        }
        TuiEffect::None
    }

    pub fn open_confirm_purge_app(&mut self, app_name: &str, running_procs: Vec<RunningProcess>) {
        self.open_confirm_purge_app_with_deps(app_name, running_procs, Vec::new(), Vec::new());
    }

    pub fn open_confirm_purge_app_with_preflight(
        &mut self,
        app_name: &str,
        running_procs: Vec<RunningProcess>,
        required_by: Vec<String>,
        removal_preview: Vec<String>,
        references: Vec<ConfigReference>,
    ) {
        if let Some(app) = self.apps.iter().find(|a| a.name == app_name) {
            let query = ScanQuery::from_packages(&app.name, &app.packages);
            let direct_procs: Vec<RunningProcess> = running_procs
                .into_iter()
                .filter(|p| is_direct_process_match(p, &query.terms))
                .collect();
            let stop_running = !direct_procs.is_empty();
            let clean_mimeapps = references.iter().any(|r| r.is_mimeapps);
            self.popup = Popup::ConfirmPurgeApp {
                app: app.clone(),
                confirm_yes: false,
                purge_native: true,
                running_procs: direct_procs,
                stop_running,
                references,
                required_by,
                removal_preview,
                clean_mimeapps,
                scroll: 0,
            };
        }
    }

    pub fn open_confirm_purge_app_with_deps(
        &mut self,
        app_name: &str,
        running_procs: Vec<RunningProcess>,
        required_by: Vec<String>,
        removal_preview: Vec<String>,
    ) {
        let Some(app) = self.apps.iter().find(|a| a.name == app_name) else {
            return;
        };
        let query = ScanQuery::from_packages(&app.name, &app.packages);
        let references = scan_config_references(&query, &self.paths);
        self.open_confirm_purge_app_with_preflight(
            app_name,
            running_procs,
            required_by,
            removal_preview,
            references,
        );
    }

    pub fn open_confirm_purge_batch_with_preflight(
        &mut self,
        app_names: &[String],
        running_procs: Vec<RunningProcess>,
        required_by: Vec<String>,
        removal_preview: Vec<String>,
        references: Vec<ConfigReference>,
    ) {
        let apps: Vec<AppFootprint> = self
            .apps
            .iter()
            .filter(|a| app_names.iter().any(|n| n == &a.name))
            .cloned()
            .collect();
        if apps.is_empty() {
            return;
        }
        let mut combined_terms: BTreeSet<String> = BTreeSet::new();
        for app in &apps {
            let q = ScanQuery::from_packages(&app.name, &app.packages);
            for t in &q.terms {
                combined_terms.insert(t.clone());
            }
        }
        let terms_vec: Vec<String> = combined_terms.into_iter().collect();
        let direct_procs: Vec<RunningProcess> = running_procs
            .into_iter()
            .filter(|p| is_direct_process_match(p, &terms_vec))
            .collect();
        let stop_running = !direct_procs.is_empty();
        let clean_mimeapps = references.iter().any(|r| r.is_mimeapps);
        self.popup = Popup::ConfirmPurgeBatch {
            apps,
            confirm_yes: false,
            purge_native: true,
            running_procs: direct_procs,
            stop_running,
            references,
            required_by,
            removal_preview,
            clean_mimeapps,
            scroll: 0,
        };
    }

    pub fn open_confirm_purge_batch_with_deps(
        &mut self,
        app_names: &[String],
        running_procs: Vec<RunningProcess>,
        required_by: Vec<String>,
        removal_preview: Vec<String>,
    ) {
        let writers = ExternalWritersIndex::build(&self.paths);
        let mut references: Vec<ConfigReference> = Vec::new();
        for app in self
            .apps
            .iter()
            .filter(|a| app_names.iter().any(|n| n == &a.name))
        {
            let q = ScanQuery::from_packages(&app.name, &app.packages);
            for r in scan_config_references_with_writers(&q, &self.paths, &writers) {
                if !references.iter().any(|existing| {
                    existing.path == r.path
                        && existing.line_number == r.line_number
                        && existing.line_preview == r.line_preview
                }) {
                    references.push(r);
                }
            }
        }
        self.open_confirm_purge_batch_with_preflight(
            app_names,
            running_procs,
            required_by,
            removal_preview,
            references,
        );
    }
}
