use std::path::{Path, PathBuf};

use crate::paths::SystemPaths;
use crate::pkgmanager::{CommandRunner, PathOwner, find_path_owners};
use crate::scanner::references::ExternalWritersIndex;

mod matcher;
mod scanners;
#[cfg(test)]
mod tests;

use matcher::TargetMatcher;
use scanners::{scan_desktop_dir, scan_dotfiles, scan_systemd_units};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReferenceSource {
    Desktop,
    Autostart,
    SystemdUser,
    Dotfile,
    MimeApps,
    Generator,
    HostExtension,
}

impl ReferenceSource {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Desktop => ".desktop",
            Self::Autostart => "autostart",
            Self::SystemdUser => "systemd",
            Self::Dotfile => "dotfile",
            Self::MimeApps => "mimeapps",
            Self::Generator => "generator",
            Self::HostExtension => "extension",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathReference {
    pub source: ReferenceSource,
    pub origin: PathBuf,
    pub detail: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathRelations {
    pub owners: Vec<PathOwner>,
    pub references: Vec<PathReference>,
}

impl PathReference {
    /// Formats a concise one-line reverse reference suitable for TUI popups and `tree` CLI.
    pub fn format_concise(&self, paths: &SystemPaths) -> String {
        let origin = sanitize_terminal_text(&paths.display_path(&self.origin));
        let detail = sanitize_terminal_text(&self.detail);
        match self.source {
            ReferenceSource::Dotfile | ReferenceSource::MimeApps | ReferenceSource::Generator => {
                if let Some((line_part, preview)) = detail.split_once(": ") {
                    let line_num = line_part.strip_prefix("line ").unwrap_or(line_part);
                    let clipped = truncate_chars(preview, 44);
                    format!(
                        "[{}] {}:{} -> {}",
                        self.source.tag(),
                        origin,
                        line_num,
                        clipped
                    )
                } else {
                    format!("[{}] {} ({})", self.source.tag(), origin, detail)
                }
            }
            _ => format!("[{}] {} ({})", self.source.tag(), origin, detail),
        }
    }
}

/// Formats package ownership into a single concise display string.
pub fn format_owners_summary(owners: &[PathOwner], paths: &SystemPaths) -> String {
    owners
        .iter()
        .map(|o| {
            let pkg = sanitize_terminal_text(&o.package);
            match &o.via_path {
                Some(via) => format!(
                    "{}: {} (via {})",
                    o.manager,
                    pkg,
                    sanitize_terminal_text(&paths.display_path(via))
                ),
                None => format!("{}: {}", o.manager, pkg),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn sanitize_terminal_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            continue;
        }
        if !ch.is_control() {
            out.push(ch);
        }
    }
    out
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let keep = max_chars.saturating_sub(3);
    let prefix: String = text.chars().take(keep).collect();
    format!("{prefix}...")
}

/// Inspects system/flatpak package owners and reverse user-space references for `target`.
pub fn inspect_path_relations(
    target: &Path,
    runner: &dyn CommandRunner,
    paths: &SystemPaths,
) -> PathRelations {
    PathRelations {
        owners: find_path_owners(target, runner, paths),
        references: scan_path_references(target, paths),
    }
}

/// Scans `.desktop` launchers, `autostart` entries, `systemd --user` units, dotfiles,
/// generator configs, and editor extension manifests for references to `target`.
pub fn scan_path_references(target: &Path, paths: &SystemPaths) -> Vec<PathReference> {
    let matcher = TargetMatcher::new(target, paths);
    let mut out = Vec::new();

    scan_desktop_dir(
        &paths.data_dir.join("applications"),
        ReferenceSource::Desktop,
        &matcher,
        paths,
        &mut out,
    );
    scan_desktop_dir(
        &paths.config_dir.join("autostart"),
        ReferenceSource::Autostart,
        &matcher,
        paths,
        &mut out,
    );
    scan_systemd_units(&matcher, paths, &mut out);
    scan_dotfiles(&matcher, paths, &mut out);
    out.extend(ExternalWritersIndex::build(paths).path_refs_for_target(
        target,
        paths,
        matcher.path_bin.as_deref(),
    ));

    out
}
