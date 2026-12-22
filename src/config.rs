use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::error::{Result, SmflError};
use crate::paths::SystemPaths;
use crate::safety::{SafetyGuard, write_atomic_non_symlink};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeName {
    #[serde(alias = "green")]
    Retro,
    Amber,
    #[serde(alias = "cyan")]
    Cyber,
    #[default]
    Plain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    pub theme: ThemeName,
    pub confirm_prompt: bool,
    pub auto_backup: bool,
    pub update_check: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            theme: ThemeName::Plain,
            confirm_prompt: true,
            auto_backup: true,
            update_check: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PathsConfig {
    pub custom_scan_dirs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SafelistConfig {
    pub protected: Vec<String>,
}

impl Default for SafelistConfig {
    fn default() -> Self {
        Self {
            protected: vec!["/etc/fstab".into(), "/etc/passwd".into()],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub general: GeneralConfig,
    pub paths: PathsConfig,
    pub safelist: SafelistConfig,
}

impl Config {
    pub fn load(paths: &SystemPaths) -> Result<Self> {
        let config_path = paths.app_config_file();
        match std::fs::symlink_metadata(&config_path) {
            Ok(_) => Self::load_from(&config_path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if paths.custom_config_file.is_some() {
                    return Err(SmflError::NotFound(format!(
                        "config file not found: {}",
                        config_path.display()
                    )));
                }
                Ok(Self::default())
            }
            Err(e) => Err(SmflError::Io(e)),
        }
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        let meta = match std::fs::symlink_metadata(path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(SmflError::NotFound(format!(
                    "config file not found: {}",
                    path.display()
                )));
            }
            Err(e) => return Err(SmflError::Io(e)),
        };
        if meta.file_type().is_symlink() {
            return Err(SmflError::SafetyViolation {
                path: path.to_path_buf(),
                reason: format!("refusing to load symlink config {}", path.display()),
            });
        }
        if !meta.is_file() {
            return Err(SmflError::InvalidTarget(format!(
                "config path '{}' is not a regular file",
                path.display()
            )));
        }
        let raw = std::fs::read_to_string(path)?;
        toml::from_str(&raw).map_err(|source| SmflError::ConfigParse {
            path: path.to_path_buf(),
            source,
        })
    }

    pub fn save(&self, paths: &SystemPaths) -> Result<()> {
        let config_path = paths.app_config_file();
        let system_guard = SafetyGuard::new(paths, &Self::default());
        system_guard.check_restorable(&config_path)?;

        if let Some(parent) = config_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }

        let serialized = toml::to_string_pretty(self)
            .map_err(|e| SmflError::Backup(format!("failed to serialize config: {e}")))?;

        #[cfg(unix)]
        let existing_mode = {
            use std::os::unix::fs::PermissionsExt;
            std::fs::symlink_metadata(&config_path)
                .ok()
                .map(|m| m.permissions().mode())
        };
        #[cfg(not(unix))]
        let existing_mode = None;

        write_atomic_non_symlink(&config_path, serialized.as_bytes(), existing_mode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn missing_config_returns_defaults() {
        let dir = TempDir::new().unwrap();
        let paths = SystemPaths::from_root(dir.path());
        let cfg = Config::load(&paths).unwrap();
        assert_eq!(cfg.general.theme, ThemeName::Plain);
        assert!(cfg.general.confirm_prompt);
        assert!(cfg.general.auto_backup);
        assert!(cfg.general.update_check);
        assert_eq!(cfg.safelist.protected, vec!["/etc/fstab", "/etc/passwd"]);
    }

    #[test]
    fn parses_readme_style_toml_including_cyan_alias() {
        let dir = TempDir::new().unwrap();
        let cfg_path = dir.path().join("config.toml");
        std::fs::write(
            &cfg_path,
            r#"
[general]
theme = "cyan"
confirm_prompt = false
auto_backup = false

[paths]
custom_scan_dirs = ["~/.wine/drive_c/Program Files", "~/Applications"]

[safelist]
protected = ["~/Vault"]
"#,
        )
        .unwrap();

        let cfg = Config::load_from(&cfg_path).unwrap();
        assert_eq!(cfg.general.theme, ThemeName::Cyber);
        assert!(!cfg.general.confirm_prompt);
        assert!(!cfg.general.auto_backup);
        assert!(cfg.general.update_check);
        assert_eq!(cfg.paths.custom_scan_dirs.len(), 2);
        assert_eq!(cfg.safelist.protected, vec!["~/Vault"]);
    }

    #[test]
    fn invalid_toml_returns_config_parse_error() {
        let dir = TempDir::new().unwrap();
        let cfg_path = dir.path().join("bad.toml");
        std::fs::write(&cfg_path, "[general\ntheme = ").unwrap();

        let err = Config::load_from(&cfg_path).unwrap_err();
        assert!(matches!(err, SmflError::ConfigParse { .. }));
    }

    #[test]
    fn explicit_missing_custom_config_returns_not_found() {
        let dir = TempDir::new().unwrap();
        let mut paths = SystemPaths::from_root(dir.path());
        paths.custom_config_file = Some(dir.path().join("does-not-exist.toml"));
        let err = Config::load(&paths).unwrap_err();
        assert!(matches!(err, SmflError::NotFound(_)));
    }

    #[test]
    fn save_persists_general_paths_and_safelist_roundtrip_and_refuses_symlinks() {
        let dir = TempDir::new().unwrap();
        let paths = SystemPaths::from_root(dir.path());
        let mut cfg = Config::default();
        cfg.general.theme = ThemeName::Cyber;
        cfg.general.auto_backup = false;
        cfg.general.confirm_prompt = false;
        cfg.general.update_check = false;
        cfg.paths.custom_scan_dirs = vec!["~/Apps".into()];
        cfg.safelist.protected.push("~/Vault".into());

        cfg.save(&paths).unwrap();
        let reloaded = Config::load(&paths).unwrap();
        assert_eq!(reloaded, cfg);

        #[cfg(unix)]
        {
            let sym_cfg = dir.path().join("sym-config.toml");
            std::os::unix::fs::symlink(paths.app_config_file(), &sym_cfg).unwrap();
            let mut sym_paths = paths.clone();
            sym_paths.custom_config_file = Some(sym_cfg);
            assert!(cfg.save(&sym_paths).is_err());
            assert!(Config::load(&sym_paths).is_err());

            // Dangling symlink must also be refused rather than silently ignored
            let dangling_cfg = dir.path().join("dangling.toml");
            std::os::unix::fs::symlink(dir.path().join("missing-target.toml"), &dangling_cfg)
                .unwrap();
            let mut dangling_paths = paths;
            dangling_paths.custom_config_file = Some(dangling_cfg);
            assert!(matches!(
                Config::load(&dangling_paths).unwrap_err(),
                SmflError::SafetyViolation { .. }
            ));
        }
    }
}
