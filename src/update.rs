use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver};
use std::time::{SystemTime, UNIX_EPOCH};

use flate2::read::GzDecoder;
use serde::Deserialize;
use tar::{Archive, EntryType};

use crate::error::{Result, SmflError};
use crate::paths::SystemPaths;
use crate::pkgmanager::{CommandRunner, RealCommandRunner};

pub const RELEASE_API_URL: &str =
    "https://api.github.com/repos/NyrfHello/smfl-linux/releases/latest";
pub const CHANGELOG_URL: &str = "https://github.com/NyrfHello/smfl-linux/blob/main/CHANGELOG.md";
const RELEASES_PAGE_URL: &str = "https://github.com/NyrfHello/smfl-linux/releases";
const UPDATE_COOLDOWN_SECS: u64 = 24 * 60 * 60;
static UPDATE_CACHE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub new_version: String,
    pub installed_version: String,
    pub download_url: String,
    pub asset_size_bytes: Option<u64>,
    pub sha256_url: Option<String>,
}

impl UpdateInfo {
    pub fn size_label(&self) -> String {
        match self.asset_size_bytes {
            Some(bytes) => format_iec_size(bytes),
            None => "unknown".to_string(),
        }
    }
}

pub fn format_iec_size(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;

    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MIB {
        format!("{:.1} KiB", b / KIB)
    } else if b < GIB {
        format!("{:.1} MiB", b / MIB)
    } else {
        format!("{:.2} GiB", b / GIB)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    is_prerelease: bool,
}

fn parse_semver(raw: &str) -> Option<SemVer> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let no_build = stripped.split('+').next()?.trim();
    let (core, pre) = match no_build.split_once('-') {
        Some((c, p)) if !p.is_empty() => (c, Some(p)),
        Some(_) => return None,
        None => (no_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
        is_prerelease: pre.is_some(),
    })
}

pub fn is_strictly_newer(candidate: &str, installed: &str) -> bool {
    let Some(cand) = parse_semver(candidate) else {
        return false;
    };
    let Some(inst) = parse_semver(installed) else {
        return false;
    };
    if cand.is_prerelease {
        return false;
    }
    let cand_tuple = (cand.major, cand.minor, cand.patch);
    let inst_tuple = (inst.major, inst.minor, inst.patch);
    if inst.is_prerelease {
        cand_tuple >= inst_tuple
    } else {
        cand_tuple > inst_tuple
    }
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckOutcome {
    Available(UpdateInfo),
    UpToDate,
    SkippedVersion,
    Failed(String),
}

fn normalize_version_str(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
        .to_string()
}

pub fn parse_release_json(json: &str, installed_version: &str, arch: &str) -> Option<UpdateInfo> {
    let release: GhRelease = serde_json::from_str(json).ok()?;
    let new_ver = normalize_version_str(&release.tag_name);
    if !is_strictly_newer(&new_ver, installed_version) {
        return None;
    }
    build_update_info(&release, &new_ver, installed_version, arch)
}

fn build_update_info(
    release: &GhRelease,
    new_ver: &str,
    installed_version: &str,
    arch: &str,
) -> Option<UpdateInfo> {
    let exact_name = format!("smfl-linux-{arch}.tar.gz");
    let delimited_suffix = format!("-{arch}.tar.gz");
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == exact_name)
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.contains("linux") && a.name.ends_with(&delimited_suffix))
        })?;
    if !asset.browser_download_url.starts_with("https://") {
        return None;
    }
    let sha256_url = release
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS.txt" && a.browser_download_url.starts_with("https://"))
        .map(|a| a.browser_download_url.clone());

    Some(UpdateInfo {
        new_version: new_ver.to_string(),
        installed_version: installed_version.to_string(),
        download_url: asset.browser_download_url.clone(),
        asset_size_bytes: asset.size,
        sha256_url,
    })
}

pub fn update_cache_path(paths: &SystemPaths) -> PathBuf {
    paths.cache_dir.join("smfl").join("update-check")
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub(crate) fn is_disabled_env_val(val: Option<&OsStr>) -> bool {
    val == Some(OsStr::new("1"))
}

pub fn is_update_check_disabled() -> bool {
    is_disabled_env_val(std::env::var_os("SMFL_NO_UPDATE_CHECK").as_deref())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UpdateCache {
    checked_at: u64,
    skipped_version: Option<String>,
}

fn sanitize_skipped_version(raw: &str) -> Option<String> {
    let skipped = normalize_version_str(raw);
    (!skipped.is_empty()
        && !skipped
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '|'))
    .then_some(skipped)
}

fn parse_update_cache(raw: &str) -> Option<UpdateCache> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.split_once('|') {
        Some((ts_raw, ver_raw)) => {
            let checked_at = ts_raw.trim().parse::<u64>().ok()?;
            Some(UpdateCache {
                checked_at,
                skipped_version: sanitize_skipped_version(ver_raw),
            })
        }
        None => Some(UpdateCache {
            checked_at: trimmed.parse::<u64>().ok()?,
            skipped_version: None,
        }),
    }
}

fn read_update_cache_unlocked(paths: &SystemPaths) -> Option<UpdateCache> {
    let cache_file = update_cache_path(paths);
    if let Some(dir) = cache_file.parent() {
        let dir_meta = fs::symlink_metadata(dir).ok()?;
        if dir_meta.file_type().is_symlink() || !dir_meta.is_dir() {
            return None;
        }
    }
    let meta = fs::symlink_metadata(&cache_file).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    let raw = fs::read_to_string(&cache_file).ok()?;
    parse_update_cache(&raw)
}

fn read_update_cache(paths: &SystemPaths) -> Option<UpdateCache> {
    let _guard = UPDATE_CACHE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    read_update_cache_unlocked(paths)
}

pub fn should_skip_update_check(paths: &SystemPaths, now_secs: u64) -> bool {
    let Some(cache) = read_update_cache(paths) else {
        return false;
    };
    cache.checked_at <= now_secs && now_secs - cache.checked_at < UPDATE_COOLDOWN_SECS
}

pub(crate) fn is_version_skipped(candidate: &str, skipped: &str) -> bool {
    let cand = normalize_version_str(candidate);
    let skip = normalize_version_str(skipped);
    if cand.is_empty() || skip.is_empty() {
        return false;
    }
    if parse_semver(&cand).is_some() && parse_semver(&skip).is_some() {
        !is_strictly_newer(&cand, &skip)
    } else {
        cand == skip
    }
}

pub fn record_update_cooldown(paths: &SystemPaths) -> io::Result<()> {
    record_update_cooldown_at(paths, current_unix_secs())
}

pub(crate) fn record_update_cooldown_at(paths: &SystemPaths, ts_secs: u64) -> io::Result<()> {
    let _guard = UPDATE_CACHE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let preserved_skip = read_update_cache_unlocked(paths).and_then(|c| c.skipped_version);
    write_update_cache_unlocked(
        paths,
        &UpdateCache {
            checked_at: ts_secs,
            skipped_version: preserved_skip,
        },
    )
}

pub fn record_skipped_version(paths: &SystemPaths, version: &str) -> io::Result<()> {
    record_skipped_version_at(paths, current_unix_secs(), version)
}

pub(crate) fn record_skipped_version_at(
    paths: &SystemPaths,
    ts_secs: u64,
    version: &str,
) -> io::Result<()> {
    let _guard = UPDATE_CACHE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    write_update_cache_unlocked(
        paths,
        &UpdateCache {
            checked_at: ts_secs,
            skipped_version: sanitize_skipped_version(version),
        },
    )
}

fn write_update_cache_unlocked(paths: &SystemPaths, cache: &UpdateCache) -> io::Result<()> {
    let cache_file = update_cache_path(paths);
    let Some(dir) = cache_file.parent() else {
        return Ok(());
    };
    if let Ok(meta) = fs::symlink_metadata(dir)
        && meta.file_type().is_symlink()
    {
        return Err(io::Error::other("refusing symlink update cache directory"));
    }
    fs::create_dir_all(dir)?;
    if let Ok(meta) = fs::symlink_metadata(&cache_file)
        && meta.file_type().is_symlink()
    {
        return Err(io::Error::other("refusing symlink update cache file"));
    }
    let (tmp, mut f) = reserve_temp_file(dir, ".update-check.tmp")?;
    let payload = match cache.skipped_version {
        Some(ref ver) => format!("{}|{ver}", cache.checked_at),
        None => cache.checked_at.to_string(),
    };
    let write_res = writeln!(f, "{payload}").and_then(|()| f.flush());
    drop(f);
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    if let Err(err) = fs::rename(&tmp, &cache_file) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

pub fn can_self_update() -> bool {
    exe_target_and_dir().is_ok_and(|(_, exe_dir)| is_dir_writable(&exe_dir))
}

pub(crate) fn should_run_startup_update_check(
    paths: &SystemPaths,
    config_enabled: bool,
    exe_writable: bool,
    disable_env_val: Option<&OsStr>,
    now_secs: u64,
) -> bool {
    config_enabled
        && exe_writable
        && !is_disabled_env_val(disable_env_val)
        && !should_skip_update_check(paths, now_secs)
}

pub fn spawn_update_check(
    paths: SystemPaths,
    config_enabled: bool,
) -> Option<Receiver<UpdateCheckOutcome>> {
    let disable_env = std::env::var_os("SMFL_NO_UPDATE_CHECK");
    if !should_run_startup_update_check(
        &paths,
        config_enabled,
        can_self_update(),
        disable_env.as_deref(),
        current_unix_secs(),
    ) {
        return None;
    }
    Some(spawn_update_thread(paths, true))
}

pub fn spawn_manual_update_check(paths: SystemPaths) -> Receiver<UpdateCheckOutcome> {
    spawn_update_thread(paths, false)
}

fn spawn_update_thread(paths: SystemPaths, respect_skip: bool) -> Receiver<UpdateCheckOutcome> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let res = fetch_latest_update_status(&paths, respect_skip);
        let _ = tx.send(res);
    });
    rx
}

fn fetch_latest_update_status(paths: &SystemPaths, respect_skip: bool) -> UpdateCheckOutcome {
    let out = match Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "2",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: smfl",
            RELEASE_API_URL,
        ])
        .stdin(Stdio::null())
        .output()
    {
        Ok(o) => o,
        Err(err) => return UpdateCheckOutcome::Failed(err.to_string()),
    };
    if !out.status.success() {
        return UpdateCheckOutcome::Failed(format!("curl exited with {}", out.status));
    }
    let Ok(body) = String::from_utf8(out.stdout) else {
        return UpdateCheckOutcome::Failed("non-UTF-8 release metadata".into());
    };
    evaluate_release_payload(
        &body,
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH,
        paths,
        respect_skip,
    )
}

pub(crate) fn evaluate_release_payload(
    body: &str,
    installed_version: &str,
    arch: &str,
    paths: &SystemPaths,
    respect_skip: bool,
) -> UpdateCheckOutcome {
    let Ok(release) = serde_json::from_str::<GhRelease>(body) else {
        return UpdateCheckOutcome::Failed("invalid release metadata".into());
    };
    let new_ver = normalize_version_str(&release.tag_name);
    if !is_strictly_newer(&new_ver, installed_version) {
        let _ = record_update_cooldown(paths);
        return UpdateCheckOutcome::UpToDate;
    }
    let Some(info) = build_update_info(&release, &new_ver, installed_version, arch) else {
        return UpdateCheckOutcome::Failed(format!(
            "v{new_ver} has no {arch} HTTPS release asset yet"
        ));
    };
    if respect_skip
        && let Some(skipped) = read_update_cache(paths).and_then(|c| c.skipped_version)
        && is_version_skipped(&info.new_version, &skipped)
    {
        let _ = record_update_cooldown(paths);
        return UpdateCheckOutcome::SkippedVersion;
    }
    UpdateCheckOutcome::Available(info)
}

pub fn open_changelog() -> std::result::Result<(), String> {
    let mut child = Command::new("xdg-open")
        .arg(CHANGELOG_URL)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn exe_target_and_dir() -> Result<(PathBuf, PathBuf)> {
    let exe = std::env::current_exe()?;
    let dir = exe
        .parent()
        .ok_or_else(|| SmflError::Environment("current executable has no parent directory".into()))?
        .to_path_buf();
    Ok((exe, dir))
}

pub fn is_dir_writable(dir: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(dir) else {
        return false;
    };
    if !meta.is_dir() {
        return false;
    }
    match reserve_temp_file(dir, ".smfl-write-probe") {
        Ok((probe, file)) => {
            drop(file);
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

pub fn package_manager_update_notice(exe_dir: &Path) -> String {
    format!(
        "Cannot write to {} (likely installed via a system package manager).\n\
         Update smfl using your package manager, or download a release manually from:\n\
         {RELEASES_PAGE_URL}",
        exe_dir.display()
    )
}

pub fn perform_self_update(info: &UpdateInfo, target_exe: &Path, exe_dir: &Path) -> Result<()> {
    println!("[smfl] Downloading v{}...", info.new_version);
    let _ = io::stdout().flush();

    let mut cleanup = TempCleanup::default();
    let (archive_path, archive_file) = reserve_temp_file(exe_dir, ".smfl-update.tar.gz")?;
    cleanup.push(archive_path.clone());
    download_to_reserved_file(&info.download_url, archive_file, 120)?;

    if let Some(ref sha_url) = info.sha256_url
        && is_command_available("sha256sum")
    {
        let (sums_path, sums_file) = reserve_temp_file(exe_dir, ".smfl-SHA256SUMS.txt")?;
        cleanup.push(sums_path.clone());
        download_to_reserved_file(sha_url, sums_file, 15)?;
        let asset_name = info
            .download_url
            .rsplit('/')
            .next()
            .unwrap_or("smfl-linux.tar.gz");
        verify_sha256sum_file(&sums_path, asset_name, &archive_path)?;
    }

    let (tmp_bin, tmp_bin_file) = reserve_temp_file(exe_dir, ".smfl.new")?;
    cleanup.push(tmp_bin.clone());
    extract_binary_into_file(&archive_path, tmp_bin_file)?;

    fs::rename(&tmp_bin, target_exe)?;
    println!(
        "[smfl] Updated v{} -> v{} at {}. Restart smfl to run the new version.",
        info.installed_version,
        info.new_version,
        target_exe.display()
    );
    Ok(())
}

#[derive(Default)]
struct TempCleanup(Vec<PathBuf>);

impl TempCleanup {
    fn push(&mut self, path: PathBuf) {
        self.0.push(path);
    }
}

impl Drop for TempCleanup {
    fn drop(&mut self) {
        for p in &self.0 {
            let _ = fs::remove_file(p);
        }
    }
}

fn reserve_temp_file(dir: &Path, prefix: &str) -> io::Result<(PathBuf, File)> {
    let pid = std::process::id();
    for attempt in 0..64u32 {
        let cand = dir.join(format!("{prefix}.{pid}.{attempt}"));
        match OpenOptions::new().write(true).create_new(true).open(&cand) {
            Ok(file) => return Ok((cand, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate unique temp filename",
    ))
}

fn download_to_reserved_file(url: &str, dest_file: File, timeout_secs: u64) -> Result<()> {
    let max_time = timeout_secs.to_string();
    let status = Command::new("curl")
        .args(["-fsSL", "--max-time", &max_time, url])
        .stdin(Stdio::null())
        .stdout(Stdio::from(dest_file))
        .status()
        .map_err(|e| SmflError::Environment(format!("failed running curl: {e}")))?;
    if !status.success() {
        return Err(SmflError::Environment(format!(
            "curl download failed for {url} (exit {status})"
        )));
    }
    Ok(())
}

fn is_command_available(name: &str) -> bool {
    let path_dirs = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    RealCommandRunner { path_dirs }.is_available(name)
}

fn verify_sha256sum_file(sums_path: &Path, asset_name: &str, archive_path: &Path) -> Result<()> {
    let sums_raw = fs::read_to_string(sums_path)?;
    let expected = sums_raw
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?;
            let name = parts.next()?.trim_start_matches('*');
            (name == asset_name).then(|| hash.to_ascii_lowercase())
        })
        .ok_or_else(|| {
            SmflError::Environment(format!("'{asset_name}' checksum missing in SHA256SUMS.txt"))
        })?;
    let out = Command::new("sha256sum")
        .arg(archive_path)
        .output()
        .map_err(|e| SmflError::Environment(format!("failed running sha256sum: {e}")))?;
    if !out.status.success() {
        return Err(SmflError::Environment("sha256sum check failed".into()));
    }
    let actual = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if actual != expected {
        return Err(SmflError::Environment(format!(
            "SHA-256 mismatch for {asset_name}: expected {expected}, got {actual}"
        )));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn extract_binary_from_tarball(archive_path: &Path, dest_path: &Path) -> Result<()> {
    let out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest_path)?;
    extract_binary_into_file(archive_path, out)
}

pub(crate) fn extract_binary_into_file(archive_path: &Path, mut out: File) -> Result<()> {
    let file = File::open(archive_path)?;
    let dec = GzDecoder::new(file);
    let mut archive = Archive::new(dec);
    for entry_res in archive.entries()? {
        let mut entry = entry_res?;
        let path = entry.path()?;
        let normalized = path.strip_prefix("./").unwrap_or(&path);
        if normalized != Path::new("smfl") {
            continue;
        }
        let etype = entry.header().entry_type();
        if !matches!(etype, EntryType::Regular | EntryType::Continuous) {
            return Err(SmflError::Restore(
                "release archive 'smfl' entry is not a regular file".into(),
            ));
        }
        let copied = io::copy(&mut entry, &mut out)?;
        if copied == 0 {
            return Err(SmflError::Restore(
                "extracted 'smfl' binary from release archive is empty".into(),
            ));
        }
        out.sync_all()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            out.set_permissions(fs::Permissions::from_mode(0o755))?;
        }
        return Ok(());
    }
    Err(SmflError::NotFound(
        "release archive did not contain 'smfl' binary".into(),
    ))
}

#[cfg(test)]
mod tests;
