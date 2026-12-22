## smfl (storage manager for linux)

<div align="center">
  <img width="1500" alt="smfl: Storage Manager For Linux" src="https://github.com/user-attachments/assets/24804cbb-78ea-40af-a02c-41752750c0d0" />
  <br />
  <p>
    find heavy apps at a glance in a size-sorted list, explore disk usage interactively, scan for orphaned folders and broken launchers, and remove leftover files safely with <code>.tar.gz</code> rollback.
  </p>

<p align="center">
  <a href="https://github.com/NyrfHello/smfl-linux/releases"><img src="https://img.shields.io/github/v/release/NyrfHello/smfl-linux?style=flat-square&label=release&labelColor=1f2328&color=2f81f7&logo=github&logoColor=white" alt="Release" /></a>
  <a href="https://github.com/NyrfHello/smfl-linux/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/NyrfHello/smfl-linux/ci.yml?style=flat-square&label=CI&labelColor=1f2328&color=238636&logo=githubactions&logoColor=white" alt="CI" /></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/rust-1.88%2B-ea580c?style=flat-square&labelColor=1f2328&logo=rust&logoColor=white" alt="Rust: 1.88+" /></a>
  <a href="https://github.com/NyrfHello/smfl-linux"><img src="https://img.shields.io/badge/platform-Linux-3f3f46?style=flat-square&labelColor=1f2328&logo=linux&logoColor=white" alt="Platform: Linux" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-3f3f46?style=flat-square&labelColor=1f2328" alt="License: MIT" /></a>
  <a href="https://github.com/NyrfHello/smfl-linux"><img src="https://img.shields.io/github/repo-size/NyrfHello/smfl-linux?style=flat-square&labelColor=1f2328&color=0891b2&logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAxNiAxNiIgZmlsbD0ibm9uZSIgc3Ryb2tlPSIjZmZmIiBzdHJva2Utd2lkdGg9IjEuOCI%2BPHBhdGggZD0iTTIgM2g0bDIgMmg2djhIMnoiLz4gPC9zdmc%2B" alt="Repo Size" /></a>
  <br />
  <a href="https://github.com/NyrfHello/smfl-linux/stargazers"><img src="https://img.shields.io/github/stars/NyrfHello/smfl-linux?style=flat-square&labelColor=1f2328&color=ca8a04&logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAxNiAxNiIgZmlsbD0ibm9uZSIgc3Ryb2tlPSIjZmZmIiBzdHJva2Utd2lkdGg9IjEuOCI%2BPHBhdGggZD0iTTggMmwyIDRoNGwtMyAzIDEgNS00LTItNCAyIDEtNS0zLTNoNHoiLz4gPC9zdmc%2B" alt="Stars" /></a>
  <a href="https://github.com/NyrfHello/smfl-linux/releases"><img src="https://img.shields.io/github/downloads/NyrfHello/smfl-linux/total?style=flat-square&labelColor=1f2328&color=e11d48&logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAxNiAxNiIgZmlsbD0ibm9uZSIgc3Ryb2tlPSIjZmZmIiBzdHJva2Utd2lkdGg9IjEuOCI%2BPHBhdGggZD0iTTggMnY4IE00IDdsNCA0IDQtNCBNMiAxNGgxMiIgLz4gPC9zdmc%2B" alt="Downloads" /></a>
  <a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/PRs-welcome-2f81f7?style=flat-square&labelColor=1f2328&logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAxNiAxNiIgZmlsbD0iI2ZmZiI%2BPHBhdGggZD0iTTIgMWg0djRINXY2aDF2NEgydi00aDFWNUgyek03IDNsMy0ydjFoM3Y5aDF2NGgtNHYtNGgxVjRoLTF2MXogIi8%2BPC9zdmc%2B" alt="PRs Welcome" /></a>
  <a href="https://github.com/NyrfHello/smfl-linux/commits/main"><img src="https://img.shields.io/github/last-commit/NyrfHello/smfl-linux?style=flat-square&labelColor=1f2328&color=3f3f46" alt="Last Commit" /></a>
  <a href="https://github.com/NyrfHello/smfl-linux/issues"><img src="https://img.shields.io/github/issues/NyrfHello/smfl-linux?style=flat-square&labelColor=1f2328&color=8957e5" alt="Open Issues" /></a>
</p>

  <p>
    <a href="#preview">Preview</a> ·
    <a href="#features">Features</a> ·
    <a href="#supported-distributions">Distros</a> ·
    <a href="#installation">Install</a> ·
    <a href="#quick-start">Quick Start</a>
    <br />
    <a href="#tui-keybindings">Keybindings</a> ·
    <a href="#command-line-reference">CLI Reference</a> ·
    <a href="#configuration">Config</a> ·
    <a href="#safety-model">Safety</a> ·
    <a href="#roadmap">Roadmap</a> ·
    <a href="CHANGELOG.md">Changelog</a> ·
    <a href="CONTRIBUTING.md">Contributing</a>
  </p>
</div>

---

## Preview

<div align="center">
  <img width="1175" height="694" alt="tui" src="https://github.com/user-attachments/assets/b4742eba-286d-4400-a49b-00fac380e2c1" />
</div>

---

## Features

When your Linux disk fills up, heavy apps are often scattered across `~/.local/share`, `~/.config`, `~/.cache`, `~/.var/app`, `~/snap`, `~/Downloads`, and `/opt`. `smfl` brings them into one view so you can find what is taking space and remove it safely without digging through nested folders:

- **Instant Size-Sorted App List:** Opens directly on the **Apps** tab sorted largest-first across native packages, Flatpak, Snap, AppImages, and `$HOME` orphans.

- **Interactive Disk Explorer (`Tab`):** Non-blocking `ncdu`-style TUI folder scanner with usage bars, hardlink deduplication, live search, and single-key navigation.

- **Six-Layer Residual Purge (`purge`):** Uninstalls system packages, stops running processes, previews dependencies, removes leftover XDG config/data/cache/state dirs, `.desktop` launchers, and `systemd` user units, and cleans broken `mimeapps.list` entries.

- **Multi-Backend Detection:** Supports `pacman`, `apt`, `dnf`, `zypper`, `flatpak`, `snap`, `$PATH` executables, and standalone binaries or AppImages.

- **System Health Diagnostics (`scan` / `Ctrl+h`):** Finds and cleans orphaned app dirs, broken `.desktop` launchers, dead symlinks, broken `systemd` units, and orphaned dependencies.

- **Safety Guard, Trash & Rollbacks (`restore`):** Protects critical OS subtrees and custom `[safelist]` rules via [`SafetyGuard`](src/safety.rs), supports FreeDesktop Trash (`x`), hands off cleanly to `sudo` when needed, and creates `.tar.gz` rollback archives before purging.

Want to test it risk-free first? `--dry-run` never modifies disk:

```bash
smfl scan                         # find orphaned app dirs, broken launchers & dead links
smfl purge discord --dry-run -t   # preview exact residual tree before deleting anything
```

<details>
<summary><strong>CLI Output Preview (<code>smfl purge discord</code>)</strong></summary>

```text
[SMFL v0.2.25]
-------------------------------------------------------------------------
Target: discord (Detected via flatpak, pacman)
-------------------------------------------------------------------------

[*] Phase 1: Native Uninstallation
    -> Executed flatpak uninstall -y com.discordapp.Discord ... [DONE]

[*] Phase 2: Deep Scanning Residual Artifacts...
[!] Found 5 leftover path(s) related to 'discord':
    TYPE     SIZE       PATH
    ---------------------------------------------------------------------
    CONFIG   4.2 MB     ~/.config/discord
    DATA     148.6 MB   ~/.local/share/discord
    CACHE    842.1 MB   ~/.cache/discord
    SANDBOX  1.10 GB    ~/.var/app/com.discordapp.Discord
    DESKTOP  1.2 KB     ~/.local/share/applications/discord.desktop
    ---------------------------------------------------------------------
    Total Reclaimable Space: 2.09 GB

[?] Reclaim 2.09 GB by safely purging these paths? [y/N/select]: y
[+] Creating safety rollback point in ~/.local/share/smfl/backups/discord-1796244612.tar.gz
[+] Purging artifacts...
    ✓ Removed ~/.config/discord
    ✓ Removed ~/.local/share/discord
    ✓ Removed ~/.cache/discord
    ✓ Removed ~/.var/app/com.discordapp.Discord
    ✓ Removed ~/.local/share/applications/discord.desktop

[★] Complete! Reclaimed 2.09 GB of disk space. System is clean.
```

</details>

---
## Supported Distributions

<details>
<summary><strong>View All Supported Distributions List</strong></summary>

| Family / Layer | Package Backend | Example Distributions | Scope |
| :--- | :--- | :--- | :--- |
| **Arch Linux** | `pacman` | Arch Linux, CachyOS, EndeavourOS, Manjaro, Garuda, Artix | Full uninstall (`pacman -Rns`), `-Rsp` preview & `Required By`, `-Qs` hints, `-Qdtq` orphans, `yay`/`paru` caches |
| **Debian / Ubuntu** | `apt-get`, `dpkg-query` | Debian, Ubuntu, Linux Mint, Pop!_OS, Kali, Zorin OS, MX Linux | Native uninstall (`apt-get remove -y`) and `--dry-run autoremove` orphan listing |
| **Fedora / Enterprise Linux** | `dnf`, `rpm` | Fedora, Nobara, RHEL, CentOS Stream, Rocky Linux, AlmaLinux | Native uninstall (`dnf remove -y`) and `dnf repoquery --unneeded` orphan listing |
| **SUSE** | `zypper`, `rpm` | openSUSE Tumbleweed, openSUSE Leap, SLES | Native uninstall (`zypper remove -y`) |
| **Universal Sandboxes** | `flatpak`, `snap` | Any Linux distro with Flatpak or Snap | `flatpak uninstall -y --delete-data` and `snap remove` |
| **Standalone & XDG** | Direct / `$PATH` | Any standard Linux distribution | `ncdu` TUI, `~/Downloads` & `~/Applications` AppImages, `$PATH` scripts, XDG/dotfile/autostart audit, `.tar.gz` backup/restore |

> **Other distributions (`apk`, `xbps`, `emerge`, `nix`, immutable spins):** Interactive TUI disk exploration, XDG residual cleanup, Flatpak/Snap removal, standalone binary/AppImage removal, and `.tar.gz` backups work out of the box; native OS-package uninstallation requires one of the backends above.

</details>

---

## Installation

### Prerequisites

- Linux (`x86_64` or `aarch64`)
- Rust `1.88+` and `cargo` (only needed when building from source or when no prebuilt release tarball matches)

### Prebuilt Binary / Automated Install Script

Downloads the SHA-256 verified static Linux binary (`x86_64` / `aarch64`) from the latest GitHub Release (or builds from source if no release tarball matches). Installs to `/usr/local/bin` when run as root (or when writable), otherwise `~/.local/bin`:

```bash
curl -fsSL https://raw.githubusercontent.com/NyrfHello/smfl-linux/main/install.sh -o install.sh
less install.sh   # inspect before running
bash install.sh
```

* **Update:** Re-run `install.sh` outside a local git checkout.
* **Pin a version / force source build:** Set `SMFL_VERSION=v0.2.25` or `SMFL_INSTALL_MODE=source`.
* **Uninstall:** Delete the installed binary (and optionally `~/.config/smfl` and `~/.local/share/smfl`):
  ```bash
  rm -f ~/.local/bin/smfl   # or: sudo rm -f /usr/local/bin/smfl
  ```

<details>
<summary><strong>Build from source (Cargo &amp; Make)</strong></summary>

### Build and Install from Source (Cargo)

```bash
cargo install --git https://github.com/NyrfHello/smfl-linux
```

Or from a local clone:

```bash
git clone https://github.com/NyrfHello/smfl-linux.git
cd smfl-linux
cargo install --path .
```

This installs the binary to `~/.cargo/bin/smfl`. To uninstall later:

```bash
cargo uninstall smfl
```

### Using Make

```bash
make build          # builds target/release/smfl
sudo make install   # installs to /usr/local/bin/smfl
make test           # runs unit + integration tests
make lint           # runs rustfmt --check and clippy -D warnings
```

</details>

---

## Quick Start

```bash
# Launch the interactive TUI (opens on the Installed Apps & Residuals list; press Tab for Files explorer)
smfl

# Inspect a package or directory in TUI (or static ASCII with --ascii)
smfl tree lutris
smfl tree ~/.cache --ascii

# Preview what purging a package would remove without deleting anything
smfl purge discord --dry-run --tree

# Uninstall a package and purge residuals with a rollback backup
smfl purge discord --backup

# Scan for orphaned app folders, broken .desktop files, and dead symlinks
smfl scan
smfl scan --orphans

# Clean user application caches (smfl backups are always preserved)
smfl clean

# List, restore, or prune rollback archives
smfl restore --list
smfl restore ~/.local/share/smfl/backups/discord-1796244612.tar.gz
smfl backups prune --keep 5 --dry-run

```

---

## TUI Keybindings

<details>
<summary><strong>View all TUI keybindings (Navigation, Sorting &amp; Display, Actions &amp; Safety)</strong></summary>

### Navigation

| Key | Action |
| :--- | :--- |
| `Up` / `k`, `Down` / `j` | Move cursor up or down |
| `PgUp` / `Ctrl+u`, `PgDn` / `Ctrl+d` | Page up or down (10 rows) |
| `Home` / `^`, `End` / `G` | Jump to top or bottom |
| `Enter` / `Right` / `l` | Open directory or inspect app residuals |
| `Left` / `h` / `Backspace` / `Esc` / `<` | Go up to parent directory / app list |
| `~` | Jump to `$HOME` and scan |
| `f` / `/` | Open flat live search in current view (supports `>50mb`/`type:` filters and globs, `Enter` locks, `Esc` clears) |
| `Ctrl+f` | Toggle scoped `[deep]` search (top 500 ranked hits in current subtree; `Ctrl+w`/`Ctrl+u` edits) |
| `Tab` / `u` | Switch between **Apps** and **Files** (`ncdu` DiskTree) views |

### Sorting & Display

| Key | Action |
| :--- | :--- |
| `s` | Sort by size (default: descending; press again to flip) |
| `n` | Sort by name |
| `C` | Sort by descendant item count |
| `M` | Sort by modification time |
| `t` | Toggle grouping directories before files |
| `a` | Toggle disk usage (`blocks * 512`) vs. apparent size |
| `c` | Toggle item count column |
| `m` | Toggle modification time column |
| `g` | Cycle usage bar / percentage display |
| `e` | Toggle hidden dotfiles visibility |

### Actions & Safety

| Key | Action |
| :--- | :--- |
| `Space` | Mark or unmark item or app for batch deletion or batch purge |
| `d` | Delete selected or marked items (safety-checked confirmation) |
| `x` | Move selected or marked item(s) to FreeDesktop Trash (`$XDG_DATA_HOME/Trash`) |
| `T` | Trim cache directories under current view |
| `p` | Open app (or batch) purge modal (`m` toggles pkg manager, `k` stops processes, `r` toggles mimeapps cleanup, `b` toggles backup) |
| `Ctrl+h` | Open **System Health** screen (`Space` marks, `d` cleans/fixes, `r` rescans) |
| `Ctrl+r` | Open **Rollback Restore** screen (`i` manifest, `Enter`/`R` restores, `d` deletes, `P` prunes keeping 5 newest) |
| `Ctrl+t` | Open **FreeDesktop Trash** bin (`i` info, `Enter` restores, `d` deletes permanently, `E` empties Trash) |
| `z` | Open Settings menu (backups + storage summary, deep scan, theme, CLI prompt defaults, startup update check, display toggles, auto-saves to `config.toml`) |
| `U` | Open available update prompt or check for updates on demand |
| `B` | Toggle automatic `.tar.gz` rollback backup before deletion |
| `r` | Rescan current directory or app list |
| `i` | Show metadata and safelist status modal |
| `b` | Spawn `$SHELL` in the current directory |
| `?` | Open keybinding help overlay |
| `Esc` / `q` / `Ctrl+c` | Abort scan (`Esc`), close modal, go up (`Esc`), or quit (`q`) |

</details>

---

## Command-Line Reference

<details>
<summary><strong>View full CLI reference (<code>smfl --help</code>)</strong></summary>

```text
Usage: smfl [OPTIONS] [COMMAND]

Commands:
  tui [target]      Launch interactive ncdu-style TUI (default if no command given)
  purge <pkg>       Uninstall software and purge lingering data, config, and cache
  tree <pkg|path>   Render an interactive DiskTree (TUI in TTY, ASCII with --ascii/--dry-run)
  scan              Scan system for orphaned residuals, broken launchers, and dead links
  clean [target]    Clean user application cache directories
  restore [file]    Restore purged files from a .tar.gz rollback archive (or --list)
  backups [cmd]     List or prune stored .tar.gz rollback archives
  version           Print version, platform, and detected package backends

Options:
  -d, --deep              Enable deep heuristic scanning (home dotfiles & custom_scan_dirs)
  -n, --dry-run           Simulate operations without modifying disk (CLI commands)
  -b, --backup            Create a .tar.gz rollback archive before deletion
      --no-backup         Skip automatic rollback backup creation
  -y, --yes               Skip confirmation prompts (CLI scripting mode)
  -t, --tree              Display DiskTree hierarchy before confirmation
  -v, --verbose           Show detailed scan logs and matched reasons
  -c, --color <COLOR>     Theme: 'plain', 'retro' ('green'), 'amber', or 'cyber' ('cyan')
      --config <CONFIG>   Path to custom config.toml
  -h, --help              Print help
  -V, --version           Print version

Command-Specific Flags:
  purge   --skip-native     Skip system package manager removal and scan residuals only
  tree    --ascii           Force static ASCII output with text prompt instead of TUI
  scan    --orphans         Limit output to orphaned residuals and unused package dependencies
  restore --list            List stored rollback archives in the backup directory
  backups prune             Remove old rollback archives (--keep <N>, --older-than <DAYS>)
```

</details>

---

## Configuration

`smfl` works out of the box without configuration. To customize defaults, edit `$XDG_CONFIG_HOME/smfl/config.toml` (typically `~/.config/smfl/config.toml`).

<details>
<summary><strong>Example <code>config.toml</code></strong></summary>

```toml
[general]
theme = "plain"               # plain, retro (or green), amber, cyber (or cyan)
confirm_prompt = true         # prompt before CLI deletions
auto_backup = true            # create rollback archives before purge/TUI deletions
update_check = true           # passive startup update check (writable installs; set SMFL_NO_UPDATE_CHECK=1 to force off)

[paths]
custom_scan_dirs = [
    "~/.wine/drive_c/Program Files",
    "~/Applications",
]

[safelist]
protected = [
    "/etc/fstab",
    "/etc/passwd",
    # Paths under /home are unprotected by default; add personal or credential paths here to lock them:
    # "~/.ssh",
    # "~/.gnupg",
    # "~/Documents",
]
```

</details>

---

## Safety Model

Deletion and restoration paths are validated by `SafetyGuard` before any filesystem write or unlink.

<details>
<summary><strong>Read full safety &amp; protection details</strong></summary>

- **Critical Root Lockout:** System roots (`/`, `/etc`, `/var`, `/opt`, `/usr`, `/usr/local`, `/home`, `/root`, `/tmp`) cannot be deleted directly.
- **Protected Subtrees:** Core OS directories (`/bin`, `/sbin`, `/boot`, `/dev`, `/lib*`, `/proc`, `/sys`, `/run`, `/usr/bin`, `/usr/sbin`, `/usr/lib*`), critical `/etc` entries (`fstab`, `passwd`, `shadow`, `group`, `gshadow`, `sudoers*`, `pam.d`, `ssh`, `systemd`, `pacman.*`, `apt`, `dnf`, `zypp`, `ssl`, `ca-certificates`, `ld.so.preload`, `cron.d`, `default`, `NetworkManager`), `/var/lib/{pacman,dpkg,apt,rpm,systemd,flatpak,snapd}`, and any user-configured `[safelist].protected` entries are blocked from deletion and restore overwrites. Everything inside `/home` (`$HOME`, `~/.config`, `~/.local`, `~/.cache`, `~/.var`, `~/snap`, dotfiles, user folders) is unprotected by default unless listed in `[safelist].protected`; rollback archives are stored under `~/.local/share/smfl/backups` (outside `~/.cache` so cleaning or deleting `~/.cache` keeps your backups safe; deleting `~/.local/share` itself still removes them).
- **Symlink & Traversal Protection:** Deletion uses `symlink_metadata` so unlinking a symlink never deletes its target directory, rooted and relative ancestor symlink escapes (`/../...`) are normalized and checked against protected roots and subtrees, `..` traversal, leading-dash flags, and glob queries (`*`, `?`, `/`) are rejected, and `restore` verifies `.smfl-manifest.json` and archive entries against Zip-Slip, intra-archive symlink traversal, and existing-file overwrite collisions before writing (including in `--dry-run`).
- **Transparent `sudo` Handoff:** `smfl` never reads, prompts for, or stores your password; when admin privileges are needed, it previews the exact `sudo` command in the confirmation modal and pauses the TUI directly to the system's native `sudo` prompt.

</details>

See [SECURITY.md](SECURITY.md) for vulnerability reporting and supported versions.

---

## Roadmap

- [x] Multi-package-manager detection (`pacman`, `apt`, `dnf`, `zypper`, `flatpak`, `snap`, standalone)
- [x] Deep residual, orphan, `.desktop`, and `systemd` user-unit scanner
- [x] Interactive `ncdu`-style TUI (`ratatui`) with live scanning and keybindings
- [x] ASCII `DiskTree` visualizer and interactive CLI prompts
- [x] `.tar.gz` rollback backup and traversal-safe restore
- [ ] Docker and Podman dangling container/volume cleanup module
- [ ] Wine / Proton prefix residual auto-detection
- [ ] Community-maintained package cleanup definitions database
- [ ] Native packaging (AUR `PKGBUILD`, `.deb`, `.rpm`)

---

## Contributing

Contributions are welcome, especially new [`PackageManager`](src/pkgmanager.rs) backends (`xbps`, `apk`, `nix`), residual scanners, distro packaging (`PKGBUILD`, `.deb`, `.rpm`), and tests!

See [CONTRIBUTING.md](CONTRIBUTING.md) for the codebase guide and how to add & unit-test a backend without needing that distro installed. Before opening a pull request:

```bash
make lint
make test
```

Browse open [`good first issue`](https://github.com/NyrfHello/smfl-linux/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) tickets or open an issue at [NyrfHello/smfl-linux](https://github.com/NyrfHello/smfl-linux/issues).

---

## License

Distributed under the MIT License. See [LICENSE](LICENSE) for details, and [CHANGELOG.md](CHANGELOG.md) for release history.

Inspired by [ncdu](https://dev.yorhel.nl/ncdu) and [Revo Uninstaller](https://www.revouninstaller.com/).
