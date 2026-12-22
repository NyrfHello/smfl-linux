use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use serde_json::Value;
use walkdir::WalkDir;

use crate::paths::SystemPaths;
use crate::safety::normalize_lexical;
use crate::scanner::ScanQuery;
use crate::scanner::reverse::{PathReference, ReferenceSource, sanitize_terminal_text};
use crate::scanner::xdg::is_desktop_infra_dir;

use super::{ConfigRefKind, ConfigReference, contains_term_boundary};

const MAX_CONFIG_BYTES: u64 = 512 * 1024;
const MAX_FILES_PER_ROOT: usize = 200;
const MAX_EXT_ENTRIES: usize = 500;
const MAX_STORAGE_NAMES: usize = 120;
const MAX_PREVIEW_CHARS: usize = 110;

#[derive(Debug, Clone)]
struct ActiveLine {
    lower: String,
    line_number: usize,
    preview: String,
}

#[derive(Debug, Clone)]
struct GeneratorEntry {
    host_label: &'static str,
    host_aliases: &'static [&'static str],
    path: PathBuf,
    lines: Vec<ActiveLine>,
}

#[derive(Debug, Clone)]
struct ExtensionEntry {
    host_label: &'static str,
    host_aliases: &'static [&'static str],
    ext_id: String,
    display_title: String,
    manifest_path: PathBuf,
    lines: Vec<ActiveLine>,
    storage_names: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ExternalWritersIndex {
    generators: Vec<GeneratorEntry>,
    extensions: Vec<ExtensionEntry>,
}

#[derive(Debug, Clone)]
pub(crate) struct OrphanWriterInfo {
    pub(crate) host_tags: Vec<&'static str>,
    pub(crate) reason: String,
}

struct WriterHit {
    is_extension: bool,
    host_label: &'static str,
    path: PathBuf,
    line_number: usize,
    preview: String,
    detail: String,
}

impl ExternalWritersIndex {
    pub(crate) fn build(paths: &SystemPaths) -> Self {
        let mut idx = Self::default();
        idx.collect_generators(paths);
        idx.collect_extensions(paths);
        idx
    }

    pub(crate) fn config_refs_for_query(
        &self,
        query: &ScanQuery,
        paths: &SystemPaths,
    ) -> Vec<ConfigReference> {
        let terms = writer_terms_for_query(query);
        if terms.is_empty() {
            return Vec::new();
        }
        let path_variants = query_xdg_path_variants(&terms, paths);
        let is_self_host = |aliases: &[&str]| {
            aliases
                .iter()
                .any(|a| query.matches_name(a) || terms.iter().any(|t| t == a))
        };
        let hits = self.find_hits(&terms, &path_variants, &is_self_host, &|_| false);
        hits.into_iter()
            .map(|h| ConfigReference {
                path: h.path,
                line_number: h.line_number,
                line_preview: h.preview,
                is_mimeapps: false,
                kind: if h.is_extension {
                    ConfigRefKind::HostExtension
                } else {
                    ConfigRefKind::Generator
                },
            })
            .collect()
    }

    pub(crate) fn path_refs_for_target(
        &self,
        target: &Path,
        paths: &SystemPaths,
        exe_name: Option<&str>,
    ) -> Vec<PathReference> {
        let norm_target = normalize_lexical(target).unwrap_or_else(|| target.to_path_buf());
        if norm_target.parent().is_none() {
            return Vec::new();
        }
        let canon_target = std::fs::canonicalize(target)
            .ok()
            .filter(|c| c != &norm_target && c.parent().is_some());

        let mut path_variants = Vec::new();
        push_path_variants(&norm_target, paths, &mut path_variants);
        if let Some(ref c) = canon_target {
            push_path_variants(c, paths, &mut path_variants);
        }

        let terms = writer_terms_for_target(&norm_target, paths, exe_name);
        let is_self_path = |candidate: &Path| {
            let norm_c = normalize_lexical(candidate).unwrap_or_else(|| candidate.to_path_buf());
            norm_c == norm_target
                || norm_c.starts_with(&norm_target)
                || canon_target
                    .as_ref()
                    .is_some_and(|ct| norm_c == *ct || norm_c.starts_with(ct))
        };
        let is_self_host = |aliases: &[&str]| {
            terms
                .iter()
                .any(|t| aliases.iter().any(|a| a.eq_ignore_ascii_case(t)))
        };

        let hits = self.find_hits(&terms, &path_variants, &is_self_host, &is_self_path);
        hits.into_iter()
            .map(|h| PathReference {
                source: if h.is_extension {
                    ReferenceSource::HostExtension
                } else {
                    ReferenceSource::Generator
                },
                origin: h.path,
                detail: h.detail,
            })
            .collect()
    }

    pub(crate) fn orphan_writer_info(
        &self,
        dir_name: &str,
        dir_path: &Path,
        paths: &SystemPaths,
    ) -> Option<OrphanWriterInfo> {
        let query = ScanQuery::from_packages(dir_name, &[]);
        let terms = writer_terms_for_query(&query);
        let norm = normalize_lexical(dir_path).unwrap_or_else(|| dir_path.to_path_buf());
        norm.parent()?;
        let mut path_variants = Vec::new();
        push_path_variants(&norm, paths, &mut path_variants);

        let is_self_host = |aliases: &[&str]| {
            aliases
                .iter()
                .any(|a| query.matches_name(a) || terms.iter().any(|t| t == a))
        };
        let is_self_path = |candidate: &Path| {
            normalize_lexical(candidate)
                .unwrap_or_else(|| candidate.to_path_buf())
                .starts_with(&norm)
        };
        let hits = self.find_hits(&terms, &path_variants, &is_self_host, &is_self_path);
        if hits.is_empty() {
            return None;
        }

        let mut host_tags = Vec::new();
        let mut gen_labels = Vec::new();
        let mut ext_labels = Vec::new();
        for hit in &hits {
            if !host_tags.contains(&hit.host_label) && host_tags.len() < 2 {
                host_tags.push(hit.host_label);
            }
            if hit.is_extension {
                if !ext_labels.contains(&hit.detail) && ext_labels.len() < 2 {
                    ext_labels.push(hit.detail.clone());
                }
            } else if !gen_labels.iter().any(|s| s == hit.host_label) && gen_labels.len() < 2 {
                gen_labels.push(hit.host_label.to_string());
            }
        }

        let reason = if !ext_labels.is_empty() {
            sanitize_terminal_text(&format!(
                "Managed by {} (files return while extension is active)",
                ext_labels.join(", ")
            ))
        } else {
            sanitize_terminal_text(&format!(
                "May be regenerated by {} (active template/config)",
                gen_labels.join(", ")
            ))
        };
        Some(OrphanWriterInfo { host_tags, reason })
    }

    fn find_hits(
        &self,
        terms: &[String],
        path_variants: &[String],
        is_self_host: &dyn Fn(&[&str]) -> bool,
        is_self_path: &dyn Fn(&Path) -> bool,
    ) -> Vec<WriterHit> {
        let mut out = Vec::new();
        let mut seen_paths = HashSet::new();

        for generator in &self.generators {
            if is_self_host(generator.host_aliases) || is_self_path(&generator.path) {
                continue;
            }
            let mut per_file = 0usize;
            for line in &generator.lines {
                if matches_writer_line(&line.lower, terms, path_variants) {
                    if seen_paths.insert((generator.path.clone(), line.line_number)) {
                        out.push(WriterHit {
                            is_extension: false,
                            host_label: generator.host_label,
                            path: generator.path.clone(),
                            line_number: line.line_number,
                            preview: format!("[{}] {}", generator.host_label, line.preview),
                            detail: format!("line {}: {}", line.line_number, line.preview),
                        });
                        per_file += 1;
                    }
                    if per_file >= 2 {
                        break;
                    }
                }
            }
        }

        for ext in &self.extensions {
            if is_self_host(ext.host_aliases) || is_self_path(&ext.manifest_path) {
                continue;
            }
            let matched = self.match_extension(ext, terms, path_variants);
            if let Some((line_no, preview, detail)) = matched
                && seen_paths.insert((ext.manifest_path.clone(), line_no))
            {
                out.push(WriterHit {
                    is_extension: true,
                    host_label: ext.host_label,
                    path: ext.manifest_path.clone(),
                    line_number: line_no,
                    preview,
                    detail,
                });
            }
        }

        out
    }

    fn match_extension(
        &self,
        ext: &ExtensionEntry,
        terms: &[String],
        path_variants: &[String],
    ) -> Option<(usize, String, String)> {
        // Guard high-confidence short sidecar mappings (e.g., GitKraken CLI `gk` under GitLens)
        if ext.ext_id.to_ascii_lowercase().contains("gitlens")
            && terms
                .iter()
                .any(|t| matches!(t.as_str(), "gk" | "gitkraken"))
        {
            let detail = format!(
                "{} extension: {} ({})",
                ext.host_label, ext.display_title, ext.ext_id
            );
            return Some((1, detail.clone(), detail));
        }

        for line in &ext.lines {
            if matches_writer_line_min(&line.lower, terms, path_variants, 4) {
                let detail = format!(
                    "{} extension: {} ({})",
                    ext.host_label, ext.display_title, ext.ext_id
                );
                return Some((line.line_number, detail.clone(), detail));
            }
        }

        if ext.storage_names.iter().any(|sn| {
            terms
                .iter()
                .any(|t| t.len() >= 4 && (sn == t || contains_term_boundary(sn, t)))
        }) {
            let detail = format!(
                "{} extension data: {} ({})",
                ext.host_label, ext.display_title, ext.ext_id
            );
            return Some((1, detail.clone(), detail));
        }

        None
    }

    fn collect_generators(&mut self, paths: &SystemPaths) {
        let specs: &[(&Path, &str, &str, &[&str])] = &[
            (&paths.config_dir, "noctalia", "Noctalia", &["noctalia"]),
            (&paths.data_dir, "noctalia", "Noctalia", &["noctalia"]),
            (&paths.state_dir, "noctalia", "Noctalia", &["noctalia"]),
            (
                &paths.config_dir,
                "quickshell",
                "Quickshell",
                &["quickshell", "noctalia"],
            ),
            (
                &paths.state_dir,
                "quickshell",
                "Quickshell",
                &["quickshell", "noctalia"],
            ),
            (&paths.config_dir, "matugen", "Matugen", &["matugen"]),
            (&paths.state_dir, "matugen", "Matugen", &["matugen"]),
            (&paths.config_dir, "wallust", "Wallust", &["wallust"]),
            (&paths.config_dir, "wal", "pywal", &["wal", "pywal"]),
            (
                &paths.config_dir,
                "DankMaterialShell",
                "DankMaterialShell",
                &["dankmaterialshell", "dms"],
            ),
            (
                &paths.config_dir,
                "dankmaterialshell",
                "DankMaterialShell",
                &["dankmaterialshell", "dms"],
            ),
            (
                &paths.state_dir,
                "DankMaterialShell",
                "DankMaterialShell",
                &["dankmaterialshell", "dms"],
            ),
            (&paths.config_dir, "stylix", "Stylix", &["stylix"]),
            (&paths.config_dir, "waybar", "Waybar", &["waybar"]),
            (&paths.config_dir, "flavours", "Flavours", &["flavours"]),
            (&paths.config_dir, "nwg-look", "nwg-look", &["nwg-look"]),
            (
                &paths.config_dir,
                "home-manager",
                "Home Manager",
                &["home-manager"],
            ),
            (&paths.config_dir, "nix", "Nix", &["nix", "home-manager"]),
        ];

        let mut seen_dirs = HashSet::new();
        for (base, sub, label, aliases) in specs {
            let root = base.join(sub);
            let Ok(rm) = std::fs::symlink_metadata(&root) else {
                continue;
            };
            if rm.file_type().is_symlink() || !rm.is_dir() || !seen_dirs.insert(root.clone()) {
                continue;
            }
            let mut files_read = 0usize;
            for entry in WalkDir::new(&root)
                .max_depth(4)
                .follow_links(false)
                .into_iter()
                .filter_entry(|e| !should_skip_generator_subdir(e.file_name().to_str()))
                .flatten()
            {
                if files_read >= MAX_FILES_PER_ROOT {
                    break;
                }
                let p = entry.path();
                let ft = entry.file_type();
                if !is_readable_small_config(ft.is_file(), ft.is_symlink(), p) {
                    continue;
                }
                files_read += 1;
                let Ok(bytes) = std::fs::read(p) else {
                    continue;
                };
                let text = String::from_utf8_lossy(&bytes);
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_ascii_lowercase);
                let active_lines = match ext.as_deref() {
                    Some("json") => parse_json_active_lines(&text, false),
                    Some("jsonc") => parse_json_active_lines(&text, true),
                    _ => parse_text_active_lines(&text),
                };
                if active_lines.is_empty() {
                    continue;
                }
                let effective_label = if *label == "Quickshell"
                    && p.components().any(|c| {
                        c.as_os_str()
                            .to_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case("noctalia"))
                    }) {
                    "Noctalia"
                } else {
                    *label
                };
                self.generators.push(GeneratorEntry {
                    host_label: effective_label,
                    host_aliases: aliases,
                    path: p.to_path_buf(),
                    lines: active_lines,
                });
            }
        }
    }

    fn collect_extensions(&mut self, paths: &SystemPaths) {
        let editor_roots: &[(PathBuf, PathBuf, &str, &[&str])] = &[
            (
                paths.home.join(".vscode-oss/extensions"),
                paths.config_dir.join("VSCodium/User/globalStorage"),
                "VSCodium",
                &["vscodium", "codium", "vscode-oss"],
            ),
            (
                paths.home.join(".vscode/extensions"),
                paths.config_dir.join("Code/User/globalStorage"),
                "VS Code",
                &["vscode", "code", "visual-studio-code"],
            ),
            (
                paths.home.join(".cursor/extensions"),
                paths.config_dir.join("Cursor/User/globalStorage"),
                "Cursor",
                &["cursor"],
            ),
        ];

        for (ext_root, storage_root, host_label, host_aliases) in editor_roots {
            let Ok(root_meta) = std::fs::symlink_metadata(ext_root) else {
                continue;
            };
            if root_meta.file_type().is_symlink() || !root_meta.is_dir() {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(ext_root) else {
                continue;
            };
            let mut count = 0usize;
            for entry in entries.flatten() {
                if count >= MAX_EXT_ENTRIES {
                    break;
                }
                let ext_dir = entry.path();
                let Ok(emeta) = std::fs::symlink_metadata(&ext_dir) else {
                    continue;
                };
                if emeta.file_type().is_symlink() || !emeta.is_dir() {
                    continue;
                }
                let manifest = ext_dir.join("package.json");
                let Ok(meta) = std::fs::symlink_metadata(&manifest) else {
                    continue;
                };
                if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > MAX_CONFIG_BYTES
                {
                    continue;
                }
                let Ok(bytes) = std::fs::read(&manifest) else {
                    continue;
                };
                count += 1;
                let text = String::from_utf8_lossy(&bytes);
                let Ok(val) = serde_json::from_str::<Value>(&text) else {
                    continue;
                };
                let (ext_id, display_title, lines) = extract_vscode_manifest(&val, &text, &ext_dir);
                let storage_names = if is_safe_single_component(&ext_id)
                    && std::fs::symlink_metadata(storage_root)
                        .is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir())
                {
                    collect_global_storage_names(&storage_root.join(&ext_id))
                } else {
                    Vec::new()
                };
                self.extensions.push(ExtensionEntry {
                    host_label,
                    host_aliases,
                    ext_id: sanitize_terminal_text(&ext_id),
                    display_title: sanitize_terminal_text(&display_title),
                    manifest_path: manifest,
                    lines,
                    storage_names,
                });
            }
        }

        // Neovim Mason packages
        let mason_dir = paths.data_dir.join("nvim/mason/packages");
        if std::fs::symlink_metadata(&mason_dir)
            .is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir())
            && let Ok(entries) = std::fs::read_dir(&mason_dir)
        {
            for entry in entries.take(MAX_EXT_ENTRIES).flatten() {
                let p = entry.path();
                if std::fs::symlink_metadata(&p)
                    .is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir())
                {
                    let pkg_name = sanitize_terminal_text(&entry.file_name().to_string_lossy());
                    self.extensions.push(ExtensionEntry {
                        host_label: "Neovim",
                        host_aliases: &["neovim", "nvim"],
                        ext_id: pkg_name.clone(),
                        display_title: format!("mason/{pkg_name}"),
                        manifest_path: p,
                        lines: vec![ActiveLine {
                            lower: pkg_name.to_ascii_lowercase(),
                            line_number: 1,
                            preview: pkg_name,
                        }],
                        storage_names: Vec::new(),
                    });
                }
            }
        }
    }
}

fn should_skip_generator_subdir(name: Option<&str>) -> bool {
    let Some(n) = name else {
        return false;
    };
    matches!(
        n.to_ascii_lowercase().as_str(),
        "cache" | "cacheddata" | "logs" | "tmp" | ".git" | "node_modules" | "__pycache__"
    )
}

fn is_readable_small_config(is_file: bool, is_symlink: bool, path: &Path) -> bool {
    let is_reg = is_file || (is_symlink && std::fs::metadata(path).is_ok_and(|m| m.is_file()));
    if !is_reg {
        return false;
    }
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if meta.len() == 0 || meta.len() > MAX_CONFIG_BYTES {
        return false;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    matches!(
        ext.as_deref(),
        Some(
            "json"
                | "jsonc"
                | "toml"
                | "yaml"
                | "yml"
                | "conf"
                | "ini"
                | "kdl"
                | "css"
                | "scss"
                | "ron"
                | "nix"
        )
    ) || path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n == "config")
}

fn is_safe_single_component(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && !s.contains('/')
        && !s.contains('\\')
        && !s.contains('\0')
}

fn strip_inline_comment(trimmed: &str) -> &str {
    let bytes = trimmed.as_bytes();
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if b == b'\\' && quote != Some(b'\'') {
            escaped = true;
            i += 1;
            continue;
        }
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'/'
                && i + 1 < bytes.len()
                && bytes[i + 1] == b'/'
                && (i == 0 || bytes[i - 1] != b':') =>
            {
                return trimmed[..i].trim_end();
            }
            None if (b == b'#' || b == b';') && (i == 0 || bytes[i - 1].is_ascii_whitespace()) => {
                return trimmed[..i].trim_end();
            }
            None => {}
        }
        i += 1;
    }
    trimmed
}

fn parse_text_active_lines(text: &str) -> Vec<ActiveLine> {
    let mut out = Vec::new();
    let mut disabled_table_prefixes: Vec<String> = Vec::new();
    let mut section_buf: Vec<ActiveLine> = Vec::new();
    let mut current_section_hdr: Option<String> = None;
    let mut section_disabled = false;
    let mut block_stack: Vec<(usize, bool, Vec<ActiveLine>)> = Vec::new();

    let flush_indented_until = |target_indent: usize,
                                stack: &mut Vec<(usize, bool, Vec<ActiveLine>)>,
                                out_buf: &mut Vec<ActiveLine>| {
        while let Some((ind, _, _)) = stack.last() {
            if *ind < target_indent {
                break;
            }
            let (_, disabled, mut lines) = stack.pop().unwrap();
            if !disabled {
                if let Some((_, parent_disabled, parent_lines)) = stack.last_mut() {
                    if !*parent_disabled {
                        parent_lines.append(&mut lines);
                    }
                } else {
                    out_buf.append(&mut lines);
                }
            }
        }
    };

    for (idx, raw_line) in text.lines().enumerate() {
        let indent = raw_line.chars().take_while(|c| c.is_whitespace()).count();
        let trimmed = raw_line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with(';')
            || trimmed.starts_with("//")
        {
            continue;
        }
        let no_comment = strip_inline_comment(trimmed);
        if no_comment.is_empty() {
            continue;
        }

        if let Some(kind) = parse_section_header(indent, no_comment) {
            flush_indented_until(0, &mut block_stack, &mut out);
            if !section_disabled {
                out.append(&mut section_buf);
            } else {
                section_buf.clear();
            }
            match kind {
                SectionKind::Table(hdr) => {
                    section_disabled = disabled_table_prefixes
                        .iter()
                        .any(|p| hdr == *p || hdr.starts_with(&format!("{p}.")));
                    current_section_hdr = Some(hdr);
                }
                SectionKind::ArrayTable => {
                    section_disabled = false;
                    // Empty sentinel disables prefix propagation across `[[array]]` items while keeping section mode
                    current_section_hdr = Some(String::new());
                }
            }
            section_buf.push(ActiveLine {
                lower: no_comment.to_ascii_lowercase(),
                line_number: idx + 1,
                preview: clip_preview(trimmed),
            });
            continue;
        }

        if let Some(ref hdr) = current_section_hdr {
            if is_disabled_toggle_line(no_comment) {
                section_disabled = true;
                if !hdr.is_empty() && !disabled_table_prefixes.contains(hdr) {
                    disabled_table_prefixes.push(hdr.clone());
                }
                continue;
            }
            if is_explicit_false_assignment(no_comment) {
                continue;
            }
            section_buf.push(ActiveLine {
                lower: no_comment.to_ascii_lowercase(),
                line_number: idx + 1,
                preview: clip_preview(trimmed),
            });
            continue;
        }

        if no_comment == "}" || no_comment == "};" {
            flush_indented_until(indent, &mut block_stack, &mut out);
            continue;
        }

        flush_indented_until(indent, &mut block_stack, &mut out);

        if is_disabled_toggle_line(no_comment) {
            if let Some((_, disabled, _)) = block_stack.last_mut() {
                *disabled = true;
            }
            continue;
        }

        if is_explicit_false_assignment(no_comment) {
            continue;
        }

        let entry = ActiveLine {
            lower: no_comment.to_ascii_lowercase(),
            line_number: idx + 1,
            preview: clip_preview(trimmed),
        };
        let opens_block = no_comment.ends_with(':') || no_comment.ends_with('{');
        if opens_block {
            block_stack.push((indent, false, vec![entry]));
        } else if let Some((_, parent_disabled, parent_lines)) = block_stack.last_mut() {
            if !*parent_disabled {
                parent_lines.push(entry);
            }
        } else {
            out.push(entry);
        }
    }

    flush_indented_until(0, &mut block_stack, &mut out);
    if current_section_hdr.is_some() && !section_disabled {
        out.append(&mut section_buf);
    }
    out
}

enum SectionKind {
    Table(String),
    ArrayTable,
}

fn parse_section_header(indent: usize, line: &str) -> Option<SectionKind> {
    if indent != 0 || !line.starts_with('[') || !line.ends_with(']') {
        return None;
    }
    let is_valid_hdr = |inner: &str| {
        !inner.is_empty()
            && inner
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '/'))
    };
    if line.starts_with("[[") && line.ends_with("]]") {
        let inner = line[2..line.len() - 2].trim();
        return is_valid_hdr(inner).then_some(SectionKind::ArrayTable);
    }
    let inner = line[1..line.len() - 1].trim();
    is_valid_hdr(inner).then(|| SectionKind::Table(inner.to_ascii_lowercase()))
}

fn is_disabled_toggle_line(line: &str) -> bool {
    let clean = line.trim_end_matches([',', ';']).trim();
    if let Some((lhs, rhs)) = clean.split_once('=').or_else(|| clean.split_once(':')) {
        let key = lhs
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_ascii_lowercase();
        let val = rhs.trim();
        return (matches!(key.as_str(), "enabled" | "enable" | "active")
            && val.eq_ignore_ascii_case("false"))
            || (key == "disabled" && val.eq_ignore_ascii_case("true"));
    }
    false
}

fn is_explicit_false_assignment(line: &str) -> bool {
    let clean = line.trim_end_matches([',', ';']).trim();
    if let Some((_, rhs)) = clean.split_once('=').or_else(|| clean.split_once(':')) {
        return rhs.trim().eq_ignore_ascii_case("false");
    }
    false
}

fn strip_jsonc_for_parse(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    while i < chars.len() {
        let ch = chars[i];
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if ch == '"' {
            in_string = true;
            out.push(ch);
            i += 1;
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                if chars[i] == '\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i = (i + 2).min(chars.len());
            continue;
        }
        if ch == ',' {
            let mut j = i + 1;
            while j < chars.len() {
                let c = chars[j];
                if c.is_whitespace() {
                    j += 1;
                } else if c == '/' && j + 1 < chars.len() && chars[j + 1] == '/' {
                    j += 2;
                    while j < chars.len() && chars[j] != '\n' {
                        j += 1;
                    }
                } else if c == '/' && j + 1 < chars.len() && chars[j + 1] == '*' {
                    j += 2;
                    while j + 1 < chars.len() && !(chars[j] == '*' && chars[j + 1] == '/') {
                        j += 1;
                    }
                    j = (j + 2).min(chars.len());
                } else {
                    break;
                }
            }
            if j < chars.len() && matches!(chars[j], '}' | ']') {
                i += 1;
                continue;
            }
        }
        out.push(ch);
        i += 1;
    }
    out
}

fn parse_json_active_lines(text: &str, jsonc: bool) -> Vec<ActiveLine> {
    let parsed = if jsonc {
        let cleaned = strip_jsonc_for_parse(text);
        serde_json::from_str::<Value>(&cleaned)
    } else {
        serde_json::from_str::<Value>(text)
    };
    let Ok(val) = parsed else {
        return parse_text_active_lines(text);
    };
    let mut needles = Vec::new();
    collect_json_needles(&val, &mut needles);
    if needles.is_empty() {
        return Vec::new();
    }

    let raw_lines: Vec<&str> = text.lines().collect();
    let lower_lines: Vec<String> = raw_lines
        .iter()
        .map(|l| l.trim().to_ascii_lowercase())
        .collect();
    let disabled_lines: Vec<bool> = lower_lines
        .iter()
        .map(|l| {
            is_disabled_toggle_line(l)
                || is_explicit_false_assignment(l)
                || l.contains("\"disabledtemplates\"")
                || l.contains("\"excluded")
                || l.contains("\"ignored")
        })
        .collect();
    let mut out = Vec::new();
    let mut seen_pair = HashSet::new();
    for needle in needles {
        let needle_lower = needle.to_ascii_lowercase();
        let (line_no, preview) =
            find_matching_line_in_raw(&raw_lines, &lower_lines, &disabled_lines, &needle_lower)
                .unwrap_or_else(|| (1, clip_preview(&needle)));
        if seen_pair.insert((line_no, needle_lower.clone())) {
            out.push(ActiveLine {
                lower: needle_lower,
                line_number: line_no,
                preview,
            });
        }
    }
    out
}

fn is_disabled_json_value(val: &Value) -> bool {
    match val {
        Value::Bool(false) => true,
        Value::Object(map) => {
            map.get("enabled") == Some(&Value::Bool(false))
                || map.get("enable") == Some(&Value::Bool(false))
                || map.get("active") == Some(&Value::Bool(false))
                || map.get("disabled") == Some(&Value::Bool(true))
        }
        _ => false,
    }
}

fn collect_json_needles(val: &Value, out: &mut Vec<String>) {
    match val {
        Value::Object(map) => {
            if is_disabled_json_value(val) {
                return;
            }
            for (k, v) in map {
                let k_lower = k.to_ascii_lowercase();
                if k_lower.contains("disable")
                    || k_lower.contains("exclude")
                    || k_lower.contains("ignore")
                    || is_disabled_json_value(v)
                {
                    continue;
                }
                if k.len() >= 3 {
                    out.push(k.clone());
                }
                collect_json_needles(v, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_json_needles(item, out);
            }
        }
        Value::String(s) if s.len() >= 3 && s.len() <= 260 => {
            out.push(s.clone());
        }
        _ => {}
    }
}

fn find_matching_line_in_raw(
    raw_lines: &[&str],
    lower_lines: &[String],
    disabled_lines: &[bool],
    needle_lower: &str,
) -> Option<(usize, String)> {
    for (idx, lower) in lower_lines.iter().enumerate() {
        if !disabled_lines[idx] && lower.contains(needle_lower) {
            return Some((idx + 1, clip_preview(raw_lines[idx].trim())));
        }
    }
    None
}

fn collect_vscode_config_props(cfg_val: &Value, snippets: &mut Vec<String>) {
    if let Some(props) = cfg_val.get("properties").and_then(Value::as_object) {
        for (prop_key, prop_val) in props {
            snippets.push(prop_key.clone());
            if let Some(desc) = prop_val.get("description").and_then(Value::as_str) {
                snippets.push(desc.to_string());
            }
        }
    }
}

fn extract_vscode_manifest(
    val: &Value,
    raw_text: &str,
    ext_dir: &Path,
) -> (String, String, Vec<ActiveLine>) {
    let dir_name = ext_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let publisher = val
        .get("publisher")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let name = val.get("name").and_then(Value::as_str).unwrap_or("").trim();
    let ext_id = if !publisher.is_empty() && !name.is_empty() {
        format!("{publisher}.{name}")
    } else if !name.is_empty() {
        name.to_string()
    } else {
        dir_name
    };
    let display_title = val
        .get("displayName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && !(s.starts_with('%') && s.ends_with('%')))
        .unwrap_or(if !name.is_empty() { name } else { &ext_id })
        .to_string();

    let mut snippets = Vec::new();
    for field in [
        "name",
        "displayName",
        "publisher",
        "description",
        "homepage",
    ] {
        if let Some(s) = val.get(field).and_then(Value::as_str) {
            snippets.push(s.to_string());
        }
    }
    if let Some(author) = val.get("author") {
        match author {
            Value::String(s) => snippets.push(s.clone()),
            Value::Object(m) => {
                if let Some(s) = m.get("name").and_then(Value::as_str) {
                    snippets.push(s.to_string());
                }
            }
            _ => {}
        }
    }
    if let Some(repo) = val.get("repository") {
        match repo {
            Value::String(s) => snippets.push(s.clone()),
            Value::Object(m) => {
                if let Some(s) = m.get("url").and_then(Value::as_str) {
                    snippets.push(s.to_string());
                }
            }
            _ => {}
        }
    }
    if let Some(Value::Array(kws)) = val.get("keywords") {
        for kw in kws.iter().filter_map(Value::as_str) {
            snippets.push(kw.to_string());
        }
    }
    if let Some(cfg) = val.pointer("/contributes/configuration") {
        match cfg {
            Value::Object(_) => collect_vscode_config_props(cfg, &mut snippets),
            Value::Array(arr) => {
                for item in arr {
                    collect_vscode_config_props(item, &mut snippets);
                }
            }
            _ => {}
        }
    }

    let raw_lines: Vec<&str> = raw_text.lines().collect();
    let lower_lines: Vec<String> = raw_lines
        .iter()
        .map(|l| l.trim().to_ascii_lowercase())
        .collect();
    let disabled_lines = vec![false; lower_lines.len()];
    let lines = snippets
        .into_iter()
        .filter(|s| s.len() >= 3)
        .map(|s| {
            let lower = s.to_ascii_lowercase();
            let (line_number, preview) =
                find_matching_line_in_raw(&raw_lines, &lower_lines, &disabled_lines, &lower)
                    .unwrap_or((1, clip_preview(&s)));
            ActiveLine {
                lower,
                line_number,
                preview,
            }
        })
        .collect();

    (ext_id, display_title, lines)
}

fn collect_global_storage_names(dir: &Path) -> Vec<String> {
    let Ok(meta) = std::fs::symlink_metadata(dir) else {
        return Vec::new();
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Vec::new();
    }
    let mut names = Vec::new();
    for entry in WalkDir::new(dir)
        .max_depth(2)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        if entry.path() == dir {
            continue;
        }
        if names.len() >= MAX_STORAGE_NAMES {
            break;
        }
        let stem = entry
            .path()
            .file_stem()
            .or_else(|| entry.path().file_name())
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if stem.len() >= 2 && !names.contains(&stem) {
            names.push(stem);
        }
    }
    names
}

fn writer_terms_for_query(query: &ScanQuery) -> Vec<String> {
    let mut set = BTreeSet::new();
    for raw in &query.terms {
        push_normalized_writer_terms(raw, &mut set);
    }
    set.into_iter().collect()
}

fn writer_terms_for_target(
    norm_target: &Path,
    paths: &SystemPaths,
    exe_name: Option<&str>,
) -> Vec<String> {
    let mut set = BTreeSet::new();
    let is_top_app_dir = norm_target.parent().is_some_and(|p| {
        p == paths.config_dir
            || p == paths.data_dir
            || p == paths.cache_dir
            || p == paths.state_dir
            || p == paths.home
    });
    if is_top_app_dir && let Some(name) = norm_target.file_name().and_then(|n| n.to_str()) {
        push_normalized_writer_terms(&name.to_ascii_lowercase(), &mut set);
    }
    if let Some(bin) = exe_name {
        push_normalized_writer_terms(&bin.to_ascii_lowercase(), &mut set);
    }
    set.into_iter().collect()
}

fn push_normalized_writer_terms(raw: &str, set: &mut BTreeSet<String>) {
    let trimmed = raw.trim().trim_start_matches('.').to_ascii_lowercase();
    if trimmed.len() >= 2 && !is_desktop_infra_dir(&trimmed) {
        set.insert(trimmed.clone());
    }
    for suffix in [
        "-cli",
        " cli",
        "-bin",
        "-app",
        "-gui",
        "-themes",
        "-theme",
        "-plugins",
        "-plugin",
        "-extensions",
        "-extension",
    ] {
        if let Some(stem) = trimmed.strip_suffix(suffix) {
            let clean = stem.trim();
            if clean.len() >= 4 && !is_desktop_infra_dir(clean) {
                set.insert(clean.to_string());
            }
        }
    }
}

fn query_xdg_path_variants(terms: &[String], paths: &SystemPaths) -> Vec<String> {
    let mut out = Vec::new();
    for term in terms {
        if term.len() < 3 {
            continue;
        }
        for base in [
            &paths.config_dir,
            &paths.data_dir,
            &paths.cache_dir,
            &paths.state_dir,
        ] {
            push_path_variants(&base.join(term), paths, &mut out);
        }
    }
    out
}

fn push_path_variants(p: &Path, paths: &SystemPaths, out: &mut Vec<String>) {
    let s = p.to_string_lossy();
    if !s.is_empty() && s != "/" {
        let lower = s.to_ascii_lowercase();
        if !out.contains(&lower) {
            out.push(lower);
        }
    }
    if let Ok(rel) = p.strip_prefix(&paths.home) {
        let rel_str = rel.to_string_lossy();
        if !rel_str.is_empty() {
            for prefix in ["~/", "$home/", "${home}/"] {
                let v = format!("{prefix}{}", rel_str.to_ascii_lowercase());
                if !out.contains(&v) {
                    out.push(v);
                }
            }
        }
    }
}

fn matches_writer_line(lower_line: &str, terms: &[String], path_variants: &[String]) -> bool {
    matches_writer_line_min(lower_line, terms, path_variants, 3)
}

fn matches_writer_line_min(
    lower_line: &str,
    terms: &[String],
    path_variants: &[String],
    min_term_len: usize,
) -> bool {
    if path_variants
        .iter()
        .any(|pv| contains_path_prefix(lower_line, pv))
    {
        return true;
    }
    terms
        .iter()
        .any(|t| t.len() >= min_term_len && contains_term_boundary(lower_line, t))
}

fn contains_path_prefix(haystack_lower: &str, pat: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = haystack_lower[start..].find(pat) {
        let abs = start + pos;
        let end = abs + pat.len();
        let left_ok = haystack_lower[..abs]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric() && c != '_');
        let right_ok = haystack_lower[end..].chars().next().is_none_or(|c| {
            c.is_whitespace() || matches!(c, '/' | ':' | ';' | '"' | '\'' | ')' | ',' | ']')
        });
        if left_ok && right_ok {
            return true;
        }
        start = end;
    }
    false
}

fn clip_preview(text: &str) -> String {
    let clean = sanitize_terminal_text(text);
    if clean.chars().count() <= MAX_PREVIEW_CHARS {
        return clean;
    }
    let keep = MAX_PREVIEW_CHARS.saturating_sub(3);
    let head: String = clean.chars().take(keep).collect();
    format!("{head}...")
}
