use std::path::Path;

use crate::error::{Result, SmflError};
use crate::paths::SystemPaths;
use crate::safety::{SafetyGuard, write_atomic_non_symlink};
use crate::scanner::ScanQuery;

use super::{ConfigRefKind, ConfigReference, user_mimeapps_paths};

/// Splits a `mimeapps.list` RHS value list into (kept_tokens, removed_count) using a predicate.
fn partition_by<F>(rhs: &str, mut should_remove: F) -> (Vec<&str>, usize)
where
    F: FnMut(&str) -> bool,
{
    let mut kept = Vec::new();
    let mut removed = 0usize;
    for tok in rhs.split(';').map(str::trim).filter(|t| !t.is_empty()) {
        if should_remove(tok) {
            removed += 1;
        } else {
            kept.push(tok);
        }
    }
    (kept, removed)
}

pub(super) fn partition_mimeapps_tokens<'a>(
    rhs: &'a str,
    query: &ScanQuery,
) -> (Vec<&'a str>, usize) {
    partition_by(rhs, |tok| query.matches_name(tok))
}

fn rewrite_mimeapps_filtered<F>(
    mimeapps_path: &Path,
    guard: &SafetyGuard,
    mut should_remove: F,
) -> Result<usize>
where
    F: FnMut(usize, &str, bool, &str) -> bool,
{
    guard.check_restorable(mimeapps_path)?;
    let Ok(meta) = std::fs::symlink_metadata(mimeapps_path) else {
        return Ok(0);
    };
    if meta.file_type().is_symlink() {
        return Err(SmflError::SafetyViolation {
            path: mimeapps_path.to_path_buf(),
            reason: "refusing to edit symlinked mimeapps.list; remove handler entries manually"
                .into(),
        });
    }

    let raw = std::fs::read_to_string(mimeapps_path)?;
    let had_trailing_newline = raw.ends_with('\n');
    let mut new_lines = Vec::new();
    let mut removed_entries = 0usize;
    let mut active_section = true;

    for (idx, line) in raw.lines().enumerate() {
        let line_number = idx + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            new_lines.push(line.to_string());
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            active_section = !trimmed.eq_ignore_ascii_case("[Removed Associations]");
            new_lines.push(line.to_string());
            continue;
        }
        let Some((lhs, rhs)) = line.split_once('=') else {
            new_lines.push(line.to_string());
            continue;
        };

        let key_lower = lhs.trim().to_ascii_lowercase();
        let rhs_trimmed = rhs.trim();
        let had_trailing_semi = rhs_trimmed.ends_with(';');
        let (kept, line_removed) = partition_by(rhs_trimmed, |tok| {
            should_remove(line_number, &key_lower, active_section, tok)
        });

        if line_removed == 0 {
            new_lines.push(line.to_string());
            continue;
        }

        removed_entries += line_removed;
        if kept.is_empty() {
            continue;
        }

        let mut rebuilt = format!("{}={}", lhs.trim_end(), kept.join(";"));
        if had_trailing_semi {
            rebuilt.push(';');
        }
        new_lines.push(rebuilt);
    }

    if removed_entries > 0 {
        let mut out = new_lines.join("\n");
        if had_trailing_newline {
            out.push('\n');
        }
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            Some(meta.permissions().mode())
        };
        #[cfg(not(unix))]
        let mode = None;
        write_atomic_non_symlink(mimeapps_path, out.as_bytes(), mode)?;
    }

    Ok(removed_entries)
}

/// Safely removes matching app `.desktop` handler entries from `mimeapps.list`,
/// validating the destination with `SafetyGuard`, preserving unrelated handlers on shared lines,
/// refusing symlinked dotfile-managed files, and writing atomically.
pub fn clean_mimeapps_references(
    mimeapps_path: &Path,
    query: &ScanQuery,
    guard: &SafetyGuard,
) -> Result<usize> {
    rewrite_mimeapps_filtered(mimeapps_path, guard, |_, _, _, tok| query.matches_name(tok))
}

/// Scans user `mimeapps.list` files for default/added MIME handlers whose `.desktop` file is missing.
pub fn scan_broken_mimeapps(
    paths: &SystemPaths,
    known_desktop_ids: &std::collections::BTreeSet<String>,
) -> Vec<ConfigReference> {
    let mut out = Vec::new();
    for mimeapps in user_mimeapps_paths(paths) {
        let Ok(bytes) = std::fs::read(&mimeapps) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let mut active_section = true;

        for (idx, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                active_section = !trimmed.eq_ignore_ascii_case("[Removed Associations]");
                continue;
            }
            if !active_section {
                continue;
            }
            let Some((_, rhs)) = trimmed.split_once('=') else {
                continue;
            };
            let has_missing = rhs
                .split(';')
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .any(|tok| {
                    let lower = tok.to_ascii_lowercase();
                    lower.ends_with(".desktop") && !known_desktop_ids.contains(&lower)
                });
            if has_missing {
                out.push(ConfigReference {
                    path: mimeapps.clone(),
                    line_number: idx + 1,
                    line_preview: trimmed.to_string(),
                    is_mimeapps: true,
                    kind: ConfigRefKind::MimeApps,
                });
            }
        }
    }
    out
}

/// Strips missing `.desktop` handler tokens from targeted lines in `mimeapps.list`.
pub fn clean_broken_mimeapps_lines(
    mimeapps_path: &Path,
    broken_lines: &[usize],
    known_desktop_ids: &std::collections::BTreeSet<String>,
    guard: &SafetyGuard,
) -> Result<usize> {
    let line_set: std::collections::BTreeSet<usize> = broken_lines.iter().copied().collect();
    rewrite_mimeapps_filtered(mimeapps_path, guard, |line_num, _, active_section, tok| {
        if !active_section || !line_set.contains(&line_num) {
            return false;
        }
        let lower = tok.to_ascii_lowercase();
        lower.ends_with(".desktop") && !known_desktop_ids.contains(&lower)
    })
}

/// Strips missing `.desktop` handler tokens matching `(mime_key, candidate_tokens)` cleanly
/// without relying on volatile scan-time 1-based line numbers.
pub fn clean_broken_mimeapps_entries(
    mimeapps_path: &Path,
    targets: &[(String, Vec<String>)],
    known_desktop_ids: &std::collections::BTreeSet<String>,
    guard: &SafetyGuard,
) -> Result<usize> {
    rewrite_mimeapps_filtered(mimeapps_path, guard, |_, key_lower, active_section, tok| {
        if !active_section {
            return false;
        }
        let tok_lower = tok.to_ascii_lowercase();
        if !tok_lower.ends_with(".desktop") || known_desktop_ids.contains(&tok_lower) {
            return false;
        }
        targets.iter().any(|(mime_key, missing_toks)| {
            mime_key == key_lower
                && (missing_toks.is_empty() || missing_toks.iter().any(|m| m == &tok_lower))
        })
    })
}

pub(crate) fn parse_mime_entry_from_preview(preview: &str) -> Option<(String, Vec<String>)> {
    let (lhs, rhs) = preview.split_once('=')?;
    let mime_key = lhs.trim().to_ascii_lowercase();
    if mime_key.is_empty() {
        return None;
    }
    let tokens: Vec<String> = rhs
        .split(';')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s.ends_with(".desktop"))
        .collect();
    Some((mime_key, tokens))
}
