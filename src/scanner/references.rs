use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::paths::SystemPaths;
use crate::scanner::ScanQuery;

mod mimeapps;
mod writers;

pub(crate) use mimeapps::parse_mime_entry_from_preview;
use mimeapps::partition_mimeapps_tokens;
pub use mimeapps::{
    clean_broken_mimeapps_entries, clean_broken_mimeapps_lines, clean_mimeapps_references,
    scan_broken_mimeapps,
};
pub(crate) use writers::ExternalWritersIndex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConfigRefKind {
    MimeApps,
    #[default]
    ShellOrWm,
    Generator,
    HostExtension,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigReference {
    pub path: PathBuf,
    pub line_number: usize,
    pub line_preview: String,
    pub is_mimeapps: bool,
    pub kind: ConfigRefKind,
}

impl ConfigReference {
    pub fn is_external_writer(&self) -> bool {
        matches!(
            self.kind,
            ConfigRefKind::Generator | ConfigRefKind::HostExtension
        )
    }

    pub fn format_display_line(&self, paths: &SystemPaths) -> String {
        let p = crate::scanner::reverse::sanitize_terminal_text(&paths.display_path(&self.path));
        let preview = crate::scanner::reverse::sanitize_terminal_text(&self.line_preview);
        format!("{}:{} -> {}", p, self.line_number, preview)
    }
}

/// Returns all user `mimeapps.list` paths per the XDG MIME Apps specification.
pub(crate) fn user_mimeapps_paths(paths: &SystemPaths) -> Vec<PathBuf> {
    let primary = paths.config_dir.join("mimeapps.list");
    let legacy = paths.data_dir.join("applications/mimeapps.list");
    if legacy != primary {
        vec![primary, legacy]
    } else {
        vec![primary]
    }
}

/// Collects user shell and WM config file paths checked for references (excluding `mimeapps.list`).
pub(crate) fn user_dotfile_paths(paths: &SystemPaths) -> Vec<PathBuf> {
    let mut files = vec![
        paths.home.join(".bashrc"),
        paths.home.join(".bash_profile"),
        paths.home.join(".profile"),
        paths.home.join(".zshrc"),
        paths.home.join(".zprofile"),
        paths.config_dir.join("fish/config.fish"),
        paths.config_dir.join("fish/fish_variables"),
    ];
    for (dir, ext) in [
        (paths.config_dir.join("fish/conf.d"), "fish"),
        (paths.config_dir.join("hypr"), "conf"),
    ] {
        if dir.is_dir() {
            for entry in WalkDir::new(&dir)
                .max_depth(2)
                .follow_links(false)
                .into_iter()
                .flatten()
            {
                let ft = entry.file_type();
                let is_reg = ft.is_file()
                    || (ft.is_symlink()
                        && std::fs::metadata(entry.path()).is_ok_and(|m| m.is_file()));
                if is_reg && entry.path().extension().and_then(|e| e.to_str()) == Some(ext) {
                    files.push(entry.path().to_path_buf());
                }
            }
        }
    }
    files
}

/// Scans `mimeapps.list`, shell startup dotfiles, fish config, Hyprland configs,
/// theme/template generators, and editor extension manifests for non-comment references
/// matching `query`. Never mutates user files.
pub fn scan_config_references(query: &ScanQuery, paths: &SystemPaths) -> Vec<ConfigReference> {
    let writers = ExternalWritersIndex::build(paths);
    scan_config_references_with_writers(query, paths, &writers)
}

pub(crate) fn scan_config_references_with_writers(
    query: &ScanQuery,
    paths: &SystemPaths,
    writers: &ExternalWritersIndex,
) -> Vec<ConfigReference> {
    let mut out = Vec::new();
    for mimeapps in user_mimeapps_paths(paths) {
        scan_file_lines(&mimeapps, query, true, &mut out);
    }

    for dotfile in user_dotfile_paths(paths) {
        scan_file_lines(&dotfile, query, false, &mut out);
    }
    out.extend(writers.config_refs_for_query(query, paths));
    out
}

pub(crate) fn decode_dotfile_line_for_match(path: &Path, line: &str) -> String {
    if path
        .file_name()
        .is_some_and(|n| n == std::ffi::OsStr::new("fish_variables"))
    {
        // Fish encodes `.` as `\x2e`, array item separators as `\x1e`, and space as `\x20`
        line.replace("\\x2e", ".")
            .replace("\\x1e", ":")
            .replace("\\x20", " ")
    } else {
        line.to_string()
    }
}

fn scan_file_lines(
    path: &Path,
    query: &ScanQuery,
    is_mimeapps: bool,
    out: &mut Vec<ConfigReference>,
) {
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let text = String::from_utf8_lossy(&bytes);
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || (is_mimeapps && trimmed.starts_with(';'))
        {
            continue;
        }
        if is_mimeapps && trimmed.starts_with('[') {
            continue;
        }
        let match_src = if is_mimeapps {
            trimmed.to_string()
        } else {
            decode_dotfile_line_for_match(path, trimmed)
        };
        let lower = match_src.to_ascii_lowercase();
        if is_mimeapps {
            if let Some((_, rhs)) = trimmed.split_once('=')
                && partition_mimeapps_tokens(rhs, query).1 > 0
            {
                out.push(ConfigReference {
                    path: path.to_path_buf(),
                    line_number: idx + 1,
                    line_preview: trimmed.to_string(),
                    is_mimeapps: true,
                    kind: ConfigRefKind::MimeApps,
                });
            } else if query
                .terms
                .iter()
                .any(|t| contains_term_boundary(&lower, t))
            {
                // Scheme handlers pointing to a different desktop file are manual warnings only
                out.push(ConfigReference {
                    path: path.to_path_buf(),
                    line_number: idx + 1,
                    line_preview: trimmed.to_string(),
                    is_mimeapps: false,
                    kind: ConfigRefKind::MimeApps,
                });
            }
        } else if query
            .terms
            .iter()
            .any(|t| contains_term_boundary(&lower, t))
        {
            out.push(ConfigReference {
                path: path.to_path_buf(),
                line_number: idx + 1,
                line_preview: trimmed.to_string(),
                is_mimeapps: false,
                kind: ConfigRefKind::ShellOrWm,
            });
        }
    }
}

fn contains_term_boundary(haystack_lower: &str, term: &str) -> bool {
    if term.len() < 2 {
        return false;
    }
    let mut start = 0;
    while let Some(pos) = haystack_lower[start..].find(term) {
        let abs = start + pos;
        let end = abs + term.len();
        let left_ok = haystack_lower[..abs]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let right_ok = haystack_lower[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if left_ok && right_ok {
            return true;
        }
        start = end;
    }
    false
}

#[cfg(test)]
mod tests;
