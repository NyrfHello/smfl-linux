use std::collections::BTreeSet;
use std::path::Path;
use walkdir::WalkDir;

use crate::paths::SystemPaths;
use crate::scanner::desktop::{extract_exec_cmd_and_args, parse_desktop_file};
use crate::scanner::references::{
    decode_dotfile_line_for_match, user_dotfile_paths, user_mimeapps_paths,
};

use super::matcher::TargetMatcher;
use super::{PathReference, ReferenceSource};

pub(super) fn scan_desktop_dir(
    dir: &Path,
    source: ReferenceSource,
    matcher: &TargetMatcher,
    paths: &SystemPaths,
    out: &mut Vec<PathReference>,
) {
    if !dir.is_dir() {
        return;
    }
    for entry in WalkDir::new(dir)
        .max_depth(2)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
            continue;
        }
        let Some(meta) = parse_desktop_file(path) else {
            continue;
        };
        let mut keys = Vec::new();
        if let Some(ref exec) = meta.exec
            && let Some((cmd, args)) = extract_exec_cmd_and_args(exec)
            && (matcher.matches_exec_cmd(&cmd, paths, false)
                || args
                    .iter()
                    .any(|arg| matcher.matches_path_value(arg, paths, false)))
        {
            keys.push("Exec=");
        }
        if let Some(ref try_exec) = meta.try_exec
            && matcher.matches_exec_cmd(try_exec, paths, false)
        {
            keys.push("TryExec=");
        }
        if let Some(ref work_dir) = meta.work_dir
            && matcher.matches_path_value(work_dir, paths, false)
        {
            keys.push("Path=");
        }
        if let Some(ref icon) = meta.icon
            && matcher.matches_path_value(icon, paths, false)
        {
            keys.push("Icon=");
        }
        if !keys.is_empty() {
            out.push(PathReference {
                source,
                origin: path.to_path_buf(),
                detail: keys.join(", "),
            });
        }
    }
}

pub(super) fn scan_systemd_units(
    matcher: &TargetMatcher,
    paths: &SystemPaths,
    out: &mut Vec<PathReference>,
) {
    let roots = [
        paths.config_dir.join("systemd/user"),
        paths.data_dir.join("systemd/user"),
    ];
    let mut seen_origins = BTreeSet::new();

    for root in roots {
        if !root.is_dir() {
            continue;
        }
        for entry in WalkDir::new(&root)
            .max_depth(3)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            let path = entry.path();
            if path == root {
                continue;
            }
            let ft = entry.file_type();
            if ft.is_dir() {
                continue;
            }
            if ft.is_symlink() {
                if let Ok(raw_target) = std::fs::read_link(path) {
                    let resolved = if raw_target.is_absolute() {
                        raw_target
                    } else if let Some(parent) = path.parent() {
                        parent.join(raw_target)
                    } else {
                        raw_target
                    };
                    if matcher.matches_expanded_path(&resolved)
                        && seen_origins.insert(path.to_path_buf())
                    {
                        out.push(PathReference {
                            source: ReferenceSource::SystemdUser,
                            origin: path.to_path_buf(),
                            detail: format!("symlink -> {}", paths.display_path(&resolved)),
                        });
                    }
                }
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(path) else {
                continue;
            };
            let logical_lines = crate::scanner::systemd::logical_unit_lines(&raw);
            let mut keys = Vec::new();
            for line in &logical_lines {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                    continue;
                }
                let Some((k, v)) = trimmed.split_once('=') else {
                    continue;
                };
                let key = k.trim();
                let val = v.trim();
                let matched = match key {
                    "ExecStart" | "ExecStartPre" | "ExecStartPost" | "ExecReload" | "ExecStop"
                    | "ExecStopPost" => {
                        let cleaned = val.trim_start_matches(['-', '@', '+', '!', ':']);
                        extract_exec_cmd_and_args(cleaned).is_some_and(|(cmd, args)| {
                            let clean_cmd = cmd.trim_start_matches(['-', '@', '+', '!', ':']);
                            matcher.matches_exec_cmd(clean_cmd, paths, true)
                                || args
                                    .iter()
                                    .any(|arg| matcher.matches_path_value(arg, paths, true))
                        })
                    }
                    "WorkingDirectory" | "EnvironmentFile" => {
                        let cleaned = val.trim_start_matches('-');
                        matcher.matches_path_value(cleaned, paths, true)
                    }
                    _ => false,
                };
                if matched && !keys.contains(&key) {
                    keys.push(key);
                }
            }
            if !keys.is_empty() && seen_origins.insert(path.to_path_buf()) {
                out.push(PathReference {
                    source: ReferenceSource::SystemdUser,
                    origin: path.to_path_buf(),
                    detail: keys.join(", "),
                });
            }
        }
    }
}

fn strip_unquoted_hash_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '#'
                && (idx == 0
                    || line[..idx]
                        .chars()
                        .next_back()
                        .is_some_and(char::is_whitespace)) =>
            {
                return line[..idx].trim_end();
            }
            None => {}
        }
    }
    line
}

pub(super) fn scan_dotfiles(
    matcher: &TargetMatcher,
    paths: &SystemPaths,
    out: &mut Vec<PathReference>,
) {
    for file in user_dotfile_paths(paths) {
        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        for (idx, line) in text.lines().enumerate() {
            let trimmed = strip_unquoted_hash_comment(line.trim());
            if trimmed.is_empty() {
                continue;
            }
            let decoded = decode_dotfile_line_for_match(&file, trimmed);
            if matcher.matches_dotfile_line(&decoded) {
                out.push(PathReference {
                    source: ReferenceSource::Dotfile,
                    origin: file.clone(),
                    detail: format!("line {}: {trimmed}", idx + 1),
                });
            }
        }
    }

    for mimeapps in user_mimeapps_paths(paths) {
        if let Ok(bytes) = std::fs::read(&mimeapps) {
            let text = String::from_utf8_lossy(&bytes);
            for (idx, line) in text.lines().enumerate() {
                let trimmed = line.trim();
                if trimmed.is_empty()
                    || trimmed.starts_with('#')
                    || trimmed.starts_with(';')
                    || trimmed.starts_with('[')
                {
                    continue;
                }
                let desktop_hit = matcher.desktop_filename.as_ref().is_some_and(|fname| {
                    trimmed
                        .split_once('=')
                        .map(|(_, rhs)| {
                            rhs.split(';')
                                .map(str::trim)
                                .any(|t| t.eq_ignore_ascii_case(fname))
                        })
                        .unwrap_or(false)
                });
                if desktop_hit || matcher.matches_dotfile_line(trimmed) {
                    out.push(PathReference {
                        source: ReferenceSource::MimeApps,
                        origin: mimeapps.clone(),
                        detail: format!("line {}: {trimmed}", idx + 1),
                    });
                }
            }
        }
    }
}
