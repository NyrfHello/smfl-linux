use super::*;
use crate::cli::GlobalOpts;
use crate::config::{Config, ThemeName};
use crate::paths::SystemPaths;
use crate::pkgmanager::{CommandOutput, CommandRunner};
use crate::ui::output::Printer;
use crate::ui::theme::Palette;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Mutex;
use tempfile::TempDir;

struct FakePurgeRunner {
    bins: Vec<&'static str>,
    responses: HashMap<String, CommandOutput>,
    kill_calls: Mutex<Vec<Vec<String>>>,
    interactive_calls: Mutex<Vec<String>>,
}

impl FakePurgeRunner {
    fn new(bins: Vec<&'static str>) -> Self {
        Self {
            bins,
            responses: HashMap::new(),
            kill_calls: Mutex::new(Vec::new()),
            interactive_calls: Mutex::new(Vec::new()),
        }
    }

    fn with_cmd(mut self, program: &str, args: &[&str], code: i32, stdout: &str) -> Self {
        self.responses.insert(
            format!("{program} {}", args.join(" ")),
            CommandOutput {
                status_code: code,
                stdout: stdout.into(),
                stderr: String::new(),
            },
        );
        self
    }
}

impl CommandRunner for FakePurgeRunner {
    fn is_available(&self, program: &str) -> bool {
        self.bins.contains(&program)
    }

    fn run(&self, program: &str, args: &[&str]) -> Result<CommandOutput> {
        if program == "kill" {
            self.kill_calls
                .lock()
                .unwrap()
                .push(args.iter().map(|s| (*s).to_string()).collect());
            return Ok(CommandOutput {
                status_code: 0,
                stdout: String::new(),
                stderr: String::new(),
            });
        }
        let key = format!("{program} {}", args.join(" "));
        Ok(self.responses.get(&key).cloned().unwrap_or(CommandOutput {
            status_code: 1,
            stdout: String::new(),
            stderr: String::new(),
        }))
    }

    fn run_interactive(&self, program: &str, args: &[&str]) -> Result<i32> {
        self.interactive_calls
            .lock()
            .unwrap()
            .push(format!("{program} {}", args.join(" ")));
        Ok(0)
    }
}

#[test]
fn purge_reports_processes_required_by_rsp_preview_and_dry_run_mimeapps() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let cfg = Config::default();
    let guard = SafetyGuard::new(&paths, &cfg);
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(
        paths.config_dir.join("mimeapps.list"),
        "[Default Applications]\nx-scheme-handler/lutris=lutris.desktop\n",
    )
    .unwrap();

    let runner = FakePurgeRunner::new(vec!["pacman", "pgrep"])
        .with_cmd(
            "pacman",
            &["-Qi", "lutris"],
            0,
            "Name            : lutris\nRequired By     : gaming-meta\n                  retro-collection\nOptional For    : None\n",
        )
        .with_cmd("pacman", &["-Qlq", "lutris"], 0, "/usr/bin/lutris\n")
        .with_cmd(
            "pacman",
            &["-Rsp", "lutris"],
            0,
            "lutris-0.5.17-1\npython-evdev-1.7-1\n",
        )
        .with_cmd(
            "pgrep",
            &["-fa", "-i", "--", "lutris"],
            0,
            "8123 /usr/bin/lutris\n8124 vim lutris-notes.md\n",
        );

    let opts = GlobalOpts {
        dry_run: true,
        ..GlobalOpts::default()
    };
    let mut input = Cursor::new(Vec::<u8>::new());
    let mut output = Vec::new();
    let mut ctx = AppContext {
        paths: &paths,
        config: &cfg,
        opts: &opts,
        guard: &guard,
        runner: &runner,
        printer: Printer::new(&mut output, Palette::new(ThemeName::Plain)),
        reader: &mut input,
    };

    execute("lutris", false, &mut ctx).unwrap();
    let text = String::from_utf8(output).unwrap();
    assert!(text.contains("PID 8123 (lutris)"));
    assert!(text.contains("Related cmdline match PID 8124 (vim)"));
    assert!(text.contains("Required By: gaming-meta, retro-collection"));
    assert!(text.contains("Removal preview (pacman -Rs -p): lutris-0.5.17-1, python-evdev-1.7-1"));
    assert!(text.contains("Would clean 1 handler entry/entries"));
    assert!(runner.kill_calls.lock().unwrap().is_empty());
    assert!(runner.interactive_calls.lock().unwrap().is_empty());
}

#[test]
fn purge_does_not_kill_processes_when_user_declines_purge() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let cfg = Config::default();
    let guard = SafetyGuard::new(&paths, &cfg);
    std::fs::create_dir_all(paths.config_dir.join("lutris")).unwrap();
    std::fs::write(paths.config_dir.join("lutris/cfg.ini"), b"keep").unwrap();

    let runner = FakePurgeRunner::new(vec!["pacman", "pgrep", "kill"])
        .with_cmd(
            "pacman",
            &["-Qi", "lutris"],
            0,
            "Name : lutris\nInstalled Size : 10 MiB\n",
        )
        .with_cmd("pacman", &["-Qlq", "lutris"], 0, "/usr/bin/lutris\n")
        .with_cmd(
            "pgrep",
            &["-fa", "-i", "--", "lutris"],
            0,
            "8123 /usr/bin/lutris\n",
        );

    let opts = GlobalOpts {
        yes: false,
        backup: true,
        ..GlobalOpts::default()
    };
    // Block backup creation by placing a regular file where backup_dir lives!
    let mut opts_yes = opts.clone();
    opts_yes.yes = true;
    // Block backup creation by placing a regular file where backup_dir lives!
    std::fs::create_dir_all(paths.data_dir.join("smfl")).unwrap();
    std::fs::write(paths.data_dir.join("smfl/backups"), b"not-a-dir").unwrap();
    let mut input = Cursor::new(Vec::<u8>::new());
    let mut output = Vec::new();
    let mut ctx = AppContext {
        paths: &paths,
        config: &cfg,
        opts: &opts_yes,
        guard: &guard,
        runner: &runner,
        printer: Printer::new(&mut output, Palette::new(ThemeName::Plain)),
        reader: &mut input,
    };

    let _ = execute("lutris", true, &mut ctx);
    assert!(
        runner.kill_calls.lock().unwrap().is_empty(),
        "SIGTERM must not fire when backup fails: {:?}",
        runner.kill_calls.lock().unwrap()
    );
}

#[test]
fn purge_defers_residual_backup_when_phase2_aborts() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let cfg = Config::default();
    let guard = SafetyGuard::new(&paths, &cfg);
    std::fs::create_dir_all(paths.config_dir.join("lutris")).unwrap();
    std::fs::write(paths.config_dir.join("lutris/cfg.ini"), b"keep").unwrap();

    let runner = FakePurgeRunner::new(vec!["pacman", "pgrep"])
        .with_cmd(
            "pacman",
            &["-Qi", "lutris"],
            0,
            "Name : lutris\nInstalled Size : 10 MiB\n",
        )
        .with_cmd("pacman", &["-Qlq", "lutris"], 0, "/usr/bin/lutris\n")
        .with_cmd(
            "pgrep",
            &["-fa", "-i", "--", "lutris"],
            0,
            "8123 /usr/bin/lutris\n",
        );

    let opts = GlobalOpts {
        backup: true,
        ..GlobalOpts::default()
    };
    // Confirm native uninstall (y), decline SIGTERM (n), decline Phase 2 residuals (n)
    let mut input = Cursor::new(b"y\nn\nn\n".to_vec());
    let mut output = Vec::new();
    let mut ctx = AppContext {
        paths: &paths,
        config: &cfg,
        opts: &opts,
        guard: &guard,
        runner: &runner,
        printer: Printer::new(&mut output, Palette::new(ThemeName::Plain)),
        reader: &mut input,
    };

    execute("lutris", false, &mut ctx).unwrap();
    assert!(paths.config_dir.join("lutris/cfg.ini").exists());
    assert!(
        crate::backup::list_backups(&paths).unwrap().is_empty(),
        "aborted Phase 2 must not leave residual backup archive"
    );
}

#[test]
fn purge_warns_preflight_on_active_generator_references() {
    let dir = TempDir::new().unwrap();
    let paths = SystemPaths::from_root(dir.path());
    let cfg = Config::default();
    let guard = SafetyGuard::new(&paths, &cfg);

    std::fs::create_dir_all(paths.config_dir.join("noctalia")).unwrap();
    std::fs::write(
        paths.config_dir.join("noctalia/settings.json"),
        r#"{"templates":{"konsole":true}}"#,
    )
    .unwrap();
    std::fs::create_dir_all(paths.config_dir.join("konsole")).unwrap();
    std::fs::write(paths.config_dir.join("konsole/k.cfg"), b"x").unwrap();

    let runner = FakePurgeRunner::new(vec![]);
    let opts = GlobalOpts {
        dry_run: true,
        ..GlobalOpts::default()
    };
    let mut input = Cursor::new(Vec::<u8>::new());
    let mut output = Vec::new();
    let mut ctx = AppContext {
        paths: &paths,
        config: &cfg,
        opts: &opts,
        guard: &guard,
        runner: &runner,
        printer: Printer::new(&mut output, Palette::new(ThemeName::Plain)),
        reader: &mut input,
    };

    execute("konsole", true, &mut ctx).unwrap();
    let rendered = String::from_utf8_lossy(&output);
    assert!(rendered.contains("active generator/extension writer(s)"));
    assert!(rendered.contains("noctalia/settings.json"));
}
