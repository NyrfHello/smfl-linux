use std::path::{Path, PathBuf};

use crate::paths::SystemPaths;
use crate::safety::normalize_lexical;

pub(super) struct TargetMatcher {
    norm_target: PathBuf,
    canon_target: Option<PathBuf>,
    pub(super) path_bin: Option<String>,
    dotfile_patterns: Vec<String>,
    pub(super) desktop_filename: Option<String>,
}

impl TargetMatcher {
    pub(super) fn new(target: &Path, paths: &SystemPaths) -> Self {
        let norm_target = normalize_lexical(target).unwrap_or_else(|| target.to_path_buf());
        let canon_target = std::fs::canonicalize(target)
            .ok()
            .filter(|c| c != &norm_target && c.parent().is_some());

        let path_bin = executable_path_name(&norm_target, paths);
        let mut dotfile_patterns = Vec::new();
        Self::push_path_variants(&norm_target, paths, &mut dotfile_patterns);
        if let Some(ref c) = canon_target {
            Self::push_path_variants(c, paths, &mut dotfile_patterns);
        }

        let desktop_filename = (norm_target.extension().and_then(|e| e.to_str())
            == Some("desktop"))
        .then(|| {
            norm_target
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
        })
        .flatten();

        Self {
            norm_target,
            canon_target,
            path_bin,
            dotfile_patterns,
            desktop_filename,
        }
    }

    fn push_path_variants(p: &Path, paths: &SystemPaths, out: &mut Vec<String>) {
        let s = p.to_string_lossy();
        if !s.is_empty() && s != "/" && !out.iter().any(|x| x == s.as_ref()) {
            out.push(s.into_owned());
        }
        if let Ok(rel) = p.strip_prefix(&paths.home) {
            let rel_str = rel.to_string_lossy();
            if !rel_str.is_empty() {
                for prefix in ["~/", "$HOME/", "${HOME}/"] {
                    let v = format!("{prefix}{rel_str}");
                    if !out.contains(&v) {
                        out.push(v);
                    }
                }
            }
        }
    }

    pub(super) fn matches_expanded_path(&self, cand: &Path) -> bool {
        // Never match filesystem root '/' against all absolute paths
        if self.norm_target.parent().is_none() {
            return false;
        }
        let norm_cand = normalize_lexical(cand).unwrap_or_else(|| cand.to_path_buf());
        if norm_cand == self.norm_target || norm_cand.starts_with(&self.norm_target) {
            return true;
        }
        if let Some(ref c) = self.canon_target
            && (norm_cand == *c || norm_cand.starts_with(c))
        {
            return true;
        }
        if let Ok(canon_cand) = std::fs::canonicalize(&norm_cand)
            && (canon_cand == self.norm_target
                || canon_cand.starts_with(&self.norm_target)
                || self
                    .canon_target
                    .as_ref()
                    .is_some_and(|c| canon_cand == *c || canon_cand.starts_with(c)))
        {
            return true;
        }
        false
    }

    pub(super) fn matches_path_value(
        &self,
        raw: &str,
        paths: &SystemPaths,
        expand_systemd_home: bool,
    ) -> bool {
        let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
        if trimmed.is_empty() {
            return false;
        }
        let expanded = expand_token_path(trimmed, paths, expand_systemd_home);
        expanded.contains('/') && self.matches_expanded_path(Path::new(&expanded))
    }

    pub(super) fn matches_exec_cmd(
        &self,
        raw: &str,
        paths: &SystemPaths,
        expand_systemd_home: bool,
    ) -> bool {
        let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
        if trimmed.is_empty() {
            return false;
        }
        let expanded = expand_token_path(trimmed, paths, expand_systemd_home);
        if expanded.contains('/') {
            return self.matches_expanded_path(Path::new(&expanded));
        }
        self.path_bin.as_ref().is_some_and(|b| b == trimmed)
    }

    pub(super) fn matches_dotfile_line(&self, trimmed: &str) -> bool {
        for pat in &self.dotfile_patterns {
            if contains_path_pattern(trimmed, pat) {
                return true;
            }
        }
        if let Some(ref bin) = self.path_bin
            && bin.len() >= 3
            && contains_bare_command_token(trimmed, bin)
        {
            return true;
        }
        false
    }
}

fn executable_path_name(norm_target: &Path, paths: &SystemPaths) -> Option<String> {
    let meta = std::fs::metadata(norm_target).ok()?;
    if !meta.is_file() {
        return None;
    }
    let parent = norm_target.parent()?;
    let in_user_bin = parent == paths.home.join(".local/bin")
        || parent == paths.home.join("bin")
        || paths.path_dirs.iter().any(|d| d == parent);
    if !in_user_bin {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if (meta.permissions().mode() & 0o111) == 0 {
            return None;
        }
    }
    norm_target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| n.len() >= 2)
}

fn expand_token_path(raw: &str, paths: &SystemPaths, expand_systemd_home: bool) -> String {
    let home_str = paths.home.to_string_lossy();
    let mut s = if expand_systemd_home && let Some(rest) = raw.strip_prefix("%h/") {
        format!("{home_str}/{rest}")
    } else if expand_systemd_home && raw == "%h" {
        home_str.to_string()
    } else {
        raw.to_string()
    };

    if s == "~" {
        return home_str.to_string();
    }
    if let Some(rest) = s.strip_prefix("~/") {
        return format!("{home_str}/{rest}");
    }
    if let Some(rest) = s.strip_prefix("${HOME}/") {
        return format!("{home_str}/{rest}");
    }
    if let Some(rest) = s.strip_prefix("$HOME/") {
        return format!("{home_str}/{rest}");
    }
    if s == "$HOME" || s == "${HOME}" {
        s = home_str.to_string();
    }
    s
}

fn contains_path_pattern(line: &str, pat: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = line[start..].find(pat) {
        let abs = start + pos;
        let end = abs + pat.len();
        let left_ok = line[..abs]
            .chars()
            .next_back()
            .is_none_or(|c| c.is_whitespace() || matches!(c, '=' | '"' | '\'' | ':' | ';' | '('));
        let right_ok = line[end..].chars().next().is_none_or(|c| {
            c.is_whitespace() || matches!(c, '/' | ':' | ';' | '"' | '\'' | ')' | ',')
        });
        if left_ok && right_ok {
            return true;
        }
        start = abs + pat.chars().next().map_or(1, char::len_utf8);
    }
    false
}

fn contains_bare_command_token(line: &str, cmd: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = line[start..].find(cmd) {
        let abs = start + pos;
        let end = abs + cmd.len();
        let left_ok = line[..abs]
            .chars()
            .next_back()
            .is_none_or(|c| c.is_whitespace() || matches!(c, '=' | '"' | '\'' | ';' | '&' | '|'));
        let right_ok = line[end..]
            .chars()
            .next()
            .is_none_or(|c| c.is_whitespace() || matches!(c, ';' | '&' | '|' | '"' | '\'' | ')'));
        if left_ok && right_ok {
            return true;
        }
        start = abs + cmd.chars().next().map_or(1, char::len_utf8);
    }
    false
}
