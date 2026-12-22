# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.25] - 2026-12-22

### Changed
- **Non-intrusive header update badge & on-demand `[U]` modal:** Startup update checks no longer auto-open a blocking popup mid-navigation. Available updates now surface passively in the header bar (`| Update vX.Y.Z [U]`, or `| [U]` on narrow terminals); pressing `U` opens the Update Available prompt when cached or runs an on-demand check (bypassing cooldown and skipped-version filters) with live status feedback.
- **Skip background checks on package-manager installs:** Startup checks automatically skip spawning when the executable's parent directory is not writable (e.g., `/usr/bin/smfl`). Pressing `U` manually still displays the package-manager update guidance.

### Added
- **Version-level skip (`[ Skip ]` / `s`):** Added a `[ Skip ]` button and `s` shortcut to `Popup::UpdateAvailable`, storing `<timestamp>|<skipped_version>` in `$XDG_CACHE_HOME/smfl/update-check` (preserving existing numeric-only cache files and preserving the skipped version across 24h cooldown refreshes) so a dismissed release stays hidden until a strictly newer SemVer version arrives.
- **In-TUI `Startup update check` toggle in Settings (`z`):** Added `general.update_check` (default `true`) to `Config` / `config.toml` and exposed it in Settings (`z`); toggling it off disables background checks cleanly and clears any pending header badge (`SMFL_NO_UPDATE_CHECK=1` still overrides).
- **Read-only external generator & host extension writer detection:** Extended `scan_config_references`, `scan_path_references` (`[i]` Info / `smfl tree`), `scan_orphans` (`smfl scan` / Health), `Apps` tab tagging (`[ORPHAN:<Host>]`), and pre-deletion warnings in TUI/CLI `purge` to detect active theme/template generators (`Noctalia`, `Quickshell`, `Matugen`, `Wallust`, `pywal`, `DankMaterialShell`, `Stylix`, `Waybar`, `Home Manager`, etc. — ignoring disabled `false` / `enabled: false` blocks), editor extension hosts (`VSCodium`, `VS Code`, `Cursor`, `Neovim` Mason), and `fish_variables` universal `PATH` entries (`\x2e`-decoded) before files are deleted.

## [0.2.24] - 2026-12-15

### Added
- **Non-blocking background TUI update check:** Spawns a background check (`https://api.github.com/repos/NyrfHello/smfl-linux/releases/latest`, 2s `curl` timeout) on interactive TUI startup, comparing SemVer against `CARGO_PKG_VERSION`, matching the Linux release tarball for `std::env::consts::ARCH` (`x86_64` / `aarch64`), formatting human-readable asset size (e.g. `1.4 MiB`, fallback `unknown`), honoring `SMFL_NO_UPDATE_CHECK=1`, and caching a 24h cooldown timestamp at `$XDG_CACHE_HOME/smfl/update-check` (`~/.cache/smfl/update-check`). Non-interactive CLI subcommands never run update checks.
- **Update Available TUI modal (`Popup::UpdateAvailable`) & safe self-update:** Rounded dynamic-width centered overlay showing new vs installed version, update size, `[ Yes ]` / `[ Later ]` toggle (`←`/`→`/`h`/`l`/`Tab`), `[c]` changelog launcher via detached `xdg-open` (`Stdio::null()`, falling back to displaying the changelog URL if unavailable), 24h cooldown persistence on `Esc`/`[ Later ]`, package-manager notice when the parent directory of `current_exe()` is not writable, and atomic sibling temp-file extraction (`tar` + `flate2`, optional `SHA256SUMS.txt` verification via `sha256sum`, `chmod 0o755`, `std::fs::rename`) after cleanly leaving TUI raw mode / alternate screen.

## [0.2.23] - 2026-12-15

### Changed
- **Deferred CLI residual backup & accurate TUI purge accounting:** `smfl purge` now creates residual backup archives only after Phase 2 interactive selection/confirmation (while preserving standalone/Snap backups before Phase 1 removal), and TUI delete/purge/health workers compute reclaimed bytes strictly from actually removed targets (`measure_reclaimed_bytes`), keeping native-package residuals intact when mixed `native,standalone` uninstalls fail (`retain_only_standalone_paths`) and retaining still-installed packages in `remove_deleted_paths`.
- **Non-blocking TUI preflight & scanning responsiveness:** Offloaded restore collision checks (`detect_restore_collisions`), package ownership lookups (`find_path_owners`), and purge/batch-purge preflight (`collect_purge_preflight`, `scan_config_references`) to background `BgLoadMessage` workers guarded by `latest_prep_req_id`; unlocked `Tab`/`u`, `Ctrl+h`/`Ctrl+r`/`Ctrl+t`, `?`, and `z` during background `fs_scanning`; required cancel-first / double-`q` during active mutations (`action_running`); rolled back UI state when `Config::save` fails (with status feedback inside `Settings (z)`); and refreshed Apps after `SpawnShell`.
- **Health warnings, TUI filters, navigation & rendering polish:** Surfaced `failed_managers` warnings in `scan` and TUI Health (`!inventory.flatpak_ok` skips Flatpak launcher checks); added `aur`, `pip`, `pipx`, `cargo`, `npm`, `appimage`, and cached `type:symlink` filters (`path_kind_cache`); restarted or cancelled in-flight App scans on `deep_scan` toggle; saved and restored prior `SavedFsContext` across out-of-tree `AppArtifact` navigation with deletion pruning; enabled `show_hidden` when navigating to hidden paths; split `Help`/`Info`/`Notice` close keys; added `j` scrolling to `ConfirmPurgeApp`; extended `sudo` detection to `aur`, `/usr/share`, and `/usr/local`; reserved breadcrumb space for `status_msg`; widened `app_tag_width` alignment up to 36 columns; and allowed explicit `/proc`/`/sys`/`/dev` `fs_scan` roots while aborting sibling workers on scan errors without flipping user cancellation.

### Fixed & Security
- **Backup & Trash TOCTOU/symlink hardening:** Replaced `create_backup` path probing with atomic `OpenOptions::create_new(true)` reservation (`reserve_archive_file`), added single-handle `prepare_restore` / `restore_prepared` verification applying modes on the opened `File` handle (`set_file_permissions_if_unix`), enforced `ensure_parent_chain_within_root` and `has_no_symlink_within_root` during extraction, refused symlink/non-regular archives and surfaced `BackupSummary.inspect_error`, normalized `.trashinfo` absolute paths (rejecting relative `Path=`), reserved `Trash/files/<id>` atomically alongside `.trashinfo`, swapped cross-device symlinks via temp sibling + rename, and replaced full `list_trash` walks with incremental TUI updates.
- **Cache, process, config & scanner correctness:** Extended `is_preserved_toolchain_cache` (XDG + `$HOME` `.cargo`, `.rustup`, `.npm`, `.pyenv`, `.nvm`, `.conda`, `.m2`, `.gradle`, `pipx`, `virtualenvs`, `mise`, `go`, `bun`, `deno`) across `is_cache_dir` and `Apps` Trim Cache; refused symlink/non-regular/missing custom configs via `symlink_metadata`, validated `SMFL_CONFIG`/`--config` and `tui` query args, and re-prompted `ask_yes_no` on invalid input; hardened `< 3`-char process detection (`pgrep -a -i -x --`), quoted/spaced `cmdline` executable extraction (with ASCII-whitespace consistency to prevent non-ASCII whitespace panics), and self-PID/`comm` filtering; recursed XDG `applications` (`max_depth(4)`) and symlinked `.desktop`/unit/dotfile configs, parsed `env` flags (`-u`/`-a`/`-C`/`-S`) and regular-file execute bits, evaluated `systemd` `ConditionPathExists=`/`ExecCondition=`/`TryExec=` and masked `/dev/null` units, scanned both `mimeapps.list` files while ignoring `;` comments, narrowed `scan_dead_symlinks` (`NotFound` / `ELOOP`) and lockfile skips, deduplicated nested marked sizes, and updated `ScanCollector::push` to deduplicate regardless of insertion order.

## [0.2.22] - 2026-12-14

### Added
- Snap path ownership detection (`~/snap/<name>`, `/snap/<name>`, `/var/lib/snapd/snap/<name>`) in `find_path_owners` and `should_query_system_owner`, verified against installed snaps.
- Zypper orphan package detection (`list_orphans` via `zypper -q packages --unneeded`).
- Case-insensitive fallback lookup in `pacman`, `apt`, `dnf`, and `zypper` `find_package`, plus separator-collapsed matching in `StandaloneIndex` (`matches_standalone_name`).

### Fixed
- Sum all architecture entries in `rpm_find_package` instead of only the first line (`installed_size_bytes`).
- Exclude `/var/lib/snapd/snap/` in `StandaloneIndex::is_system_non_standalone_exec` so Arch/Manjaro/CachyOS/Fedora Snap executables are not misclassified as standalone apps.
- Record binaries under `/usr/sbin`, `/usr/games`, `/usr/local/bin`, `/bin`, and `/sbin` (in addition to `/usr/bin`) in `record_filelist_path`.
- Sum all stored `.snap` revisions in `snap_installed_size` instead of counting only `.max()`.
- Skip redundant `dpkg-query -S` subprocesses in `apt::list_batch_packages` when `/var/lib/dpkg/info/*.list` manifests are already loaded from disk.

## [0.2.21] - 2026-12-14

### Added
- Structural separator-collapsed alphanumeric alias matching (`collapse_alnum`) across `expand_installed_aliases`, XDG orphan detection, App List directory discovery, and `ScanQuery::matches_name` so spaced, hyphenated, and CamelCase names (such as `sublime-text` / `Sublime Text` or `prismlauncher` / `Prism Launcher`) match automatically.
- Cross-distro language/runtime package prefix stripping (`python-`, `python3-`, `ruby-`, `perl-`, `lua-`, `lua51-`, `lua53-`, `lua54-`, `luajit-`, `nodejs-`) and derivative distro prefixes (`nobara-`, `bazzite-`) with generic/short-token guards.

### Changed
- Expanded `PKG_VARIANT_SUFFIXES` (`-fresh`, `-still`, `-electron`, `-wayland`, `-x11`, `-gtk`, `-gtk3`, `-gtk4`, `-qt`, `-qt5`, `-qt6`, `-lts`, `-oss`, `-nogui`, `-headless`, rejecting generic stripped stems) and broadened `EXACT_APP_ALIASES` for cross-distro apps (`vscodium`, `codium`, `zed-editor`, `spotify-launcher`, `anki`, `davinci-resolve`, `virtualbox`, `vmware-*`, `docker-desktop`, `podman-desktop`, `teamspeak3`, `proton-vpn-gtk-app`, `betterbird`).

## [0.2.2] - 2026-12-14

### Added
- Toggleable `remove after restoration` option in the TUI Restore confirmation modal (`ConfirmRestore`), bound to `r` and `Space` (enabled by default), with status feedback distinguishing removed vs. kept archives.

### Changed
- Updated repository URLs, badges, and installer slug across `Cargo.toml`, `install.sh`, `README.md`, `CONTRIBUTING.md`, and `SECURITY.md` to `NyrfHello/smfl-linux`.
- Updated dependencies (`serde` `1.0.230`, `serde_json` `1.0.157`, `walkdir` `3.1.0`).

### Fixed
- Updated `walkdir::Metadata` inode and block-count handling in `disktree::size` and the TUI action worker for `walkdir` `3.1` compatibility (`walkdir::os::unix::MetadataExt`).

## [0.2.1] - 2026-12-14

### Added
- Interactive `sudo` elevation prompt (`remove_paths_with_sudo`) in both CLI purge and TUI actions when deleting root-owned leftover paths encounters `PermissionDenied`.
- Legacy `~/.cache/smfl/backups` lookup compatibility in `smfl restore` and backup listing alongside the new XDG data storage location.

### Changed
- Moved `.tar.gz` rollback backups from `$XDG_CACHE_HOME/smfl/backups` to `$XDG_DATA_HOME/smfl/backups` (`~/.local/share/smfl/backups`) so cache cleanup tools cannot delete rollback archives.
- Automatically remove the restored `.tar.gz` rollback archive after a successful TUI Restore (`Ctrl+r`) and note this behavior in the restore confirmation modal.
- Defaulted TUI app purge and batch purge confirmation modals (`ConfirmPurgeApp` and `ConfirmPurgeBatch`) to full uninstall (`purge_native = true`) and stopping matching running processes (`stop_running = true` when detected), while keeping `m` and `k` toggles available.
- Changed the default theme from `retro` to `plain` after initially renaming `retro-green` to `retro` (keeping `retro`, `retro-green`/`green`, `amber`, and `cyber`/`cyan` available via `-c` and `config.toml`).
- Modularized the codebase across `commands/`, `pkgmanager/`, `scanner/`, `backup/`, `disktree/`, `trash/`, `safety/`, and nested `ui/tui/` (`actions/{ops,purge,outcome}/`, `model/{fs,filter,input,prep}/`, `render/popups/`, `scanner_bg/{apps_scan,fs_scan}/`), keeping every source and test module under 400 lines.

### Documentation
- Redesigned the `README.md` header with centered hero logo, badges, quick-nav links, dedicated TUI screenshot section, and collapsible `<details>` dropdowns for CLI preview, supported distributions, source build, keybindings, CLI flags, and `config.toml`.
- Updated [CONTRIBUTING.md](CONTRIBUTING.md) project layout paths to match the modularized `src/` structure.

## [0.2.0] - 2026-12-13

### Changed (Breaking)
- Renamed the project, crate, and binary from `retro-uninstaller` to **`smfl`** (*Storage Manager for Linux*), updating repository links to `NyrfHello/smfl`, config/cache paths (`~/.config/smfl`, `~/.cache/smfl`), env vars (`SMFL_VERSION`, `SMFL_INSTALL_MODE`), and release archive names (`smfl-linux-x86_64.tar.gz`, `smfl-linux-aarch64.tar.gz`).

## [0.1.3] - 2026-12-08

### Added
- Non-clobbering rollback restore (`RestoreConflictPolicy::ErrorOnCollision` by default, `detect_restore_collisions`, explicit overwrite confirmation in CLI `restore` and TUI `Ctrl+r`).
- Full preflight safety, process, dependency preview, and reference checks for multi-app batch purge (`open_confirm_purge_batch_with_deps`), plus standalone binary sizing and `marked_apps` support for top-level `Apps` Trash (`x`).
- Checked inventory tracking (`InstalledInventory`, `list_installed_names_checked`) so transient package manager failures (`flatpak`, `snap`, `rpm`, `apt`, `pacman`) never trigger false orphan detections.

### Changed
- Deferred process termination (`SIGTERM`) until after user confirmation and rollback backup creation in both CLI `purge` and TUI purge/batch purge.
- Scoped `Files` `"Trim Cache"` (`T`) strictly to safe user cache directories (`is_user_cache_dir`, `is_preserved_toolchain_cache`), protecting system folders and project/toolchain caches.
- Expanded ecosystem/browser/IDE/Qt/IME package aliases (`expand_ecosystem_prefix_aliases`), recursive `/opt` & standalone bundle discovery (`StandaloneIndex::scan_bundle_dir`), shell-wrapper `Exec=` resolution (`sh -c` / inline commands), Nix profile desktop paths, multiline `systemd` `ExecStart` continuations, and volatile-line-free `mimeapps.list` cleanup (`clean_broken_mimeapps_entries`, skipping `[Removed Associations]`).
- Hardened partial health/purge error handling (`retain_non_failed_manager_paths`, `execute_health_clean_outcome_with_errors`) and responsive 60-col TUI footer / Unicode Find cursor behavior.

### Fixed
- Prevented generic reverse-DNS tail over-matching, short-prefix collateral in `ScanQuery::matches_name`, and standalone version/arch stem splitting into false orphans.

## [0.1.2] - 2026-12-08

### Added
- Standalone full-pane TUI **System Health (`Ctrl+h`)**, **Rollback Restore (`Ctrl+r`)**, and **FreeDesktop Trash (`Ctrl+t` + `x` Move-to-Trash)** screens with responsive footer shortcuts and compact Help (`?`) layout.
- FreeDesktop Trash 1.0 backend (`src/trash.rs`) supporting percent-encoded `.trashinfo` metadata, atomic unique slot reservation, cross-device (`EXDEV`) symlink-safe fallback, non-clobbering restore, and Trash/backup self-protection.
- Detection and cleanup for broken `systemd` user units (`broken_systemd`) and dangling `~/.config/mimeapps.list` handlers (`broken_mimeapps`) in both `retro-uninstaller scan` and TUI `Ctrl+h`.
- Deep and flat TUI Find modes (`Ctrl+f` toggle, `Ctrl+w`/`Ctrl+u` edit) with size (`>50mb`), `type:` (`dir`, `file`, `symlink`, `cache`, `orphan`), and glob filtering plus tree navigation to matched paths.
- Background `/` root indexing with parallel subdirectory traversal, cross-subdir hardlink deduplication, virtual mount skipping, and instant tree reuse between `/` and `~`.
- Non-blocking async TUI action worker (`spawn_action_worker`) with progress spinner for delete, app purge, multi-app batch purge (`Space` + `p`), health cleanup, restore, and Trash operations, plus `mimeapps.list` cleanup toggle (`r`) and `deep_scan` toggle in `Settings (z)`.
- Directory entry cache (`DirCache` inside `ResidualIndex`), expanded reverse-DNS prefixes, app aliases (`hypr`, `nvim`, `heroic`, `obs`, `zen`), `/opt/<vendor>/<app>` extraction, expanded `DESKTOP_INFRA_ALLOWLIST`, and fast tar-header backup manifest reads (`inspect_backup_for_listing`).

### Changed
- `Find` (`f` / `/`) now defaults to instant flat filtering of the current folder/list (`filter_deep = false`), while `Ctrl+f` toggles scoped `[deep]` subtree search with basename-first matching, a 2-character minimum trigger, deterministic top-500 ranking (`(top 500 of N hits)`), and snapshot query caching.

## [0.1.1] - 2026-12-07

### Added
- Batched package size and metadata collection (`InstalledPackage::installed_size_bytes`, `BatchPkgInfo`) across `pacman`, `apt` (with multiarch coalescing), `dnf`/`zypper` (`rpm`), `flatpak`, `snap`, and `StandaloneIndex`.
- Combined `pkg_bytes` + `residual_bytes` tracking in `AppFootprint` and Apps view row labels (`(N path(s), pkg X)`).
- Untouched `.desktop` app discovery (`list_system_desktop_apps`), `custom_scan_dirs` seeding, package variant/XDG alias expansion (`expand_installed_aliases`), `StartupWMClass` bridging, and cached `ResidualIndex` for desktop/systemd scans.
- `retro-uninstaller restore --list` (`-l`), single-filename archive resolution inside `backup_dir`, and `retro-uninstaller backups [list | prune --keep <N> --older-than <DAYS>]` with rollback storage summary in TUI `Settings (z)`.

### Changed
- TUI purge modal now clearly distinguishes `Clean App Files` vs `Purge Application`, preserves standalone binaries when keeping native packages (`collect_purge_paths`), and tracks partial multi-manager uninstall state (`mark_package_uninstalled`).
- TUI `orphan` filter now requires at least 3 characters (`"orp..."`) to avoid broad single-letter matches, and deleting a parent directory clears marked descendants.
- Desktop `.desktop` parser now respects `NoDisplay`/`Hidden`, `env -u`/`--unset`, and `flatpak run` flag arguments, while ignoring generic reverse-DNS tails (such as `.desktop`).

### Fixed & Security
- Upgraded `ratatui` to `0.30` (updating transitive `lru` to `0.18.5` to address the `lru` Stacked Borrows advisory; raises MSRV to Rust `1.88`) and scoped `.github/workflows/ci.yml` permissions to `contents: read`.
- Hardened `SafetyGuard::validate_package_query` to reject leading-dash flags (`-V`, `-rf`), fixed rooted path normalization in `normalize_lexical` so `/../etc/ssh` cannot escape validation, and enforced `protected_roots_only` and un-normalizable target rejection in `check_symlink_target`.
- Added regression tests covering batch sizing, alias/WMClass bridging, multi-manager purge state, `restore --list` / `backups prune`, and over-escaped symlink blocking.

## [0.1.0] - 2026-12-07

### Added
- Interactive live search/filter (`f` / `/`) across Apps and Files views in the TUI.
- Metadata and reverse-reference modal (`i`) showing package owners and dotfile/systemd/desktop references.
- GitHub Actions CI workflow (`.github/workflows/ci.yml`) running `rustfmt`, `clippy`, and `cargo test`.
- Contributor documentation (`CONTRIBUTING.md`), security policy (`SECURITY.md`), code of conduct (`CODE_OF_CONDUCT.md`), issue templates, PR template, and Dependabot configuration.
- `crates.io` package metadata (`homepage`, `readme`, `keywords`, `categories`) in `Cargo.toml`.

### Changed
- Polished TUI help overlay, selection highlighting, and `Esc` navigation handling.
- Updated `README.md` with automated prebuilt install first, `--dry-run` quick start, alternative comparison table, and `x86_64`/`aarch64` install guidance.

## [0.1.0-alpha] - 2026-12-05

### Added
- Interactive `ratatui` TUI with **Installed Apps & Orphan Residuals** view (default) and `ncdu`-style **Files** `DiskTree` explorer (`Tab`).
- Multi-backend package discovery and removal: `pacman`, `apt`, `dnf`, `zypper`, `flatpak`, `snap`, and standalone binaries/AppImages.
- Six-layer deep residual and reference scanning across XDG dirs, `<app>rc`, AUR caches, Flatpak/Snap sandboxes, `.desktop`/autostart entries, `systemd` user units, `mimeapps.list`, and shell/Hyprland dotfiles.
- CLI subcommands: `tui`, `purge`, `tree`, `scan`, `clean`, `restore`, and `version`.
- `SafetyGuard` path lockouts, symlink-safe deletion, and traversal-safe `.tar.gz` rollback backup/restore.
- Static musl release workflow (`x86_64` and `aarch64`) and SHA-256 verifying `install.sh`.
