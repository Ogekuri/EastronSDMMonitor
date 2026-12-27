//! @file auto_update.rs
//! @brief `auto-update` registry slot: periodic release discovery, HTTPS allowlist, SHA-256 verification, safe extraction, pre-rename smoke-test, alert deferral, atomic replacement, restart, and post-restart Pushover and Web Push notifications.
//! @details Runs as the fourth supervised service slot (`SlotId::AutoUpdate`,
//!          DES-112, DES-113) polling `context.stop` at `TICK` resolution
//!          (DES-114). When enabled (`auto_update:enabled == "yes"`, REQ-134),
//!          periodically checks crates.io for a newer stable release (REQ-135),
//!          verifies write permissions on the executable directory before
//!          downloading (REQ-137), fetches `SHA256SUMS` and the
//!          `EASTRON_TARGET_TRIPLE`-matching GitHub Release tarball exclusively
//!          over HTTPS from allowlisted hosts (REQ-136, DES-135), verifies the
//!          archive SHA-256 digest via `ring::digest::SHA256` (REQ-138),
//!          extracts binaries in pure safe Rust using `flate2` and `tar`
//!          (DES-136) into the target directory with `0755` permissions and
//!          `fsync`, smoke-tests the staged binary with `--help` and `--print`
//!          (REQ-139), defers replacement and restart while rapid-trip or prolonged-tolerance alerting is not
//!          `Normal` (DES-137, REQ-141), atomically replaces `current_exe()`
//!          and any writable sibling `sdm`, writes the persistent marker
//!          `$HOME/.cache/eastronsdmmonitor/pending_update.json` (REQ-142), and
//!          triggers either a systemd hard restart (`INVOCATION_ID` present) or
//!          a main-thread `exec` restart outside systemd (REQ-142). After a
//!          restart reaches `ProcessPhase::Running`, verifies and removes the
//!          marker and dispatches Pushover (when configured) and Web Push
//!          confirmations (REQ-143). Applies exponential backoff on transient failures and
//!          suppresses repeated installation of failed versions (REQ-140).
//! @satisfies PRJ-015 DES-111 DES-112 DES-113 DES-114 DES-135 DES-136 DES-137 REQ-111 REQ-112 REQ-119 REQ-134 REQ-135 REQ-136 REQ-137 REQ-138 REQ-139 REQ-140 REQ-141 REQ-142 REQ-143

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use flate2::read::GzDecoder;
use ring::digest::{digest, SHA256};
use serde_json::{json, Value};
use tar::Archive;

use super::pushover::{HttpPushoverSender, PushoverMessage, PushoverSender};
use super::supervisor::{
    request_hard_restart, ProcessPhase, Service, ServiceBoard, ServiceContext, ServiceError, SlotId,
};
use super::syslog::{DebugSection, SyslogLogger};
use crate::eastronsdmmonitor::config;
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
use crate::eastronsdmmonitor::version_check::{self, CRATES_IO_ENDPOINT};

/// @brief Sibling short-name executable updated alongside the primary binary when present (DES-003, REQ-139).
const SHORT_PROGRAM_NAME: &str = "sdm";

/// @brief Compiled Rust target triple embedded at build time by `build.rs` (DES-135).
pub const TARGET_TRIPLE: &str = env!("EASTRON_TARGET_TRIPLE");

/// @brief Relative path segments of the post-restart pending update marker under `$HOME` (REQ-142).
pub const PENDING_UPDATE_RELATIVE_PATH: [&str; 3] = [".cache", PROGRAM_NAME, "pending_update.json"];

/// @brief Strict HTTPS host allowlist for all auto-update network requests and redirects (REQ-136).
pub const ALLOWED_UPDATE_HOSTS: [&str; 4] = [
    "crates.io",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// @brief GitHub Release download URL base (REQ-136).
pub const GITHUB_RELEASE_DOWNLOAD_BASE: &str =
    "https://github.com/Ogekuri/EastronSDMMonitor/releases/download";

/// @brief Scheduler sleep tick observing the stop token at least five times per second (DES-114).
pub const TICK: Duration = Duration::from_millis(200);

/// @brief Timeout budget for crates.io metadata and `SHA256SUMS` requests.
pub const METADATA_TIMEOUT: Duration = Duration::from_secs(10);

/// @brief Timeout budget for release tarball downloads.
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);

/// @brief Timeout budget for each pre-rename smoke-test subprocess invocation (REQ-139).
pub const SMOKE_TEST_TIMEOUT: Duration = Duration::from_secs(10);

/// @brief Maximum accepted byte length for crates.io JSON or `SHA256SUMS` text responses.
pub const MAX_METADATA_BYTES: usize = 256 * 1024;

/// @brief Maximum accepted byte length for downloaded release `.tar.gz` archives (64 MiB).
pub const MAX_ARCHIVE_BYTES: usize = 64 * 1024 * 1024;

/// @brief Maximum accepted byte length for one extracted binary inside the release archive (64 MiB).
pub const MAX_EXTRACTED_BINARY_BYTES: u64 = 64 * 1024 * 1024;

/// @brief Maximum HTTPS redirects followed when downloading release assets (REQ-136).
pub const MAX_REDIRECTS: usize = 5;

/// @brief Initial exponential backoff delay in seconds after a transient error (REQ-140).
pub const INITIAL_BACKOFF_SECONDS: u64 = 60;

/// @brief Maximum exponential backoff delay in seconds after consecutive transient errors (REQ-140).
pub const MAX_BACKOFF_SECONDS: u64 = 3600;

/// @brief Restart mechanism selected based on process supervision environment (REQ-142).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartMode {
    /// @brief Running under `systemd` (`INVOCATION_ID` present): exit `3` via `SIGUSR2`.
    Systemd,
    /// @brief Running outside `systemd`: clean shutdown followed by safe `CommandExt::exec`.
    Exec,
}

impl RestartMode {
    /// @brief Canonical lowercase label exposed in `/api/status` and `pending_update.json`.
    /// @return `"systemd"` or `"exec"`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            RestartMode::Systemd => "systemd",
            RestartMode::Exec => "exec",
        }
    }

    /// @brief Detect the active restart mode from the `INVOCATION_ID` environment variable (REQ-142).
    /// @details Complexity: O(1).
    /// @return `RestartMode::Systemd` when `INVOCATION_ID` is non-empty; otherwise `RestartMode::Exec`.
    /// @satisfies REQ-142
    #[must_use]
    pub fn detect() -> Self {
        match std::env::var_os("INVOCATION_ID") {
            Some(value) if !value.is_empty() => RestartMode::Systemd,
            _ => RestartMode::Exec,
        }
    }
}

/// @brief Classification of HTTPS fetch failures during auto-update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateFetchError {
    /// @brief URL rejected by the strict HTTPS host allowlist (REQ-136).
    DisallowedUrl(String),
    /// @brief HTTP 404 Not Found (e.g., release asset not yet uploaded).
    NotFound(String),
    /// @brief Other non-2xx HTTP status code.
    HttpStatus(u16),
    /// @brief Request exceeded its timeout budget.
    Timeout(String),
    /// @brief Response exceeded maximum allowed byte size.
    TooLarge(usize),
    /// @brief Transport, DNS, TLS, redirect, or UTF-8 decode failure.
    Transport(String),
}

impl fmt::Display for UpdateFetchError {
    /// @brief Render a single-line English diagnostic.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UpdateFetchError::DisallowedUrl(detail) => write!(f, "disallowed URL: {detail}"),
            UpdateFetchError::NotFound(url) => write!(f, "HTTP 404 Not Found ({url})"),
            UpdateFetchError::HttpStatus(code) => write!(f, "HTTP {code}"),
            UpdateFetchError::Timeout(detail) => write!(f, "request timed out: {detail}"),
            UpdateFetchError::TooLarge(limit) => {
                write!(f, "response exceeded maximum size of {limit} bytes")
            }
            UpdateFetchError::Transport(detail) => write!(f, "transport error: {detail}"),
        }
    }
}

impl std::error::Error for UpdateFetchError {}

/// @brief Side-effect boundary for HTTPS auto-update requests.
/// @details Production code binds `HttpUpdateTransport`; unit tests inject a
///          deterministic mock returning canned metadata and archives without
///          accessing the network.
pub trait UpdateTransport: Send + Sync {
    /// @brief Download a UTF-8 text resource over HTTPS up to `max_bytes`.
    /// @param url Target HTTPS URL (must satisfy `validate_https_url`).
    /// @param max_bytes Maximum accepted byte length.
    /// @param timeout Global request budget.
    /// @return UTF-8 body string.
    /// @exception UpdateFetchError On policy rejection, HTTP error, size limit, timeout, or transport failure.
    fn fetch_text(
        &self,
        url: &str,
        max_bytes: usize,
        timeout: Duration,
    ) -> Result<String, UpdateFetchError>;

    /// @brief Download a binary resource over HTTPS up to `max_bytes`.
    /// @param url Target HTTPS URL (must satisfy `validate_https_url`).
    /// @param max_bytes Maximum accepted byte length.
    /// @param timeout Global request budget.
    /// @return Raw response bytes.
    /// @exception UpdateFetchError On policy rejection, HTTP error, size limit, timeout, or transport failure.
    fn fetch_bytes(
        &self,
        url: &str,
        max_bytes: usize,
        timeout: Duration,
    ) -> Result<Vec<u8>, UpdateFetchError>;
}

/// @brief Validate that a URL uses HTTPS and targets one of `ALLOWED_UPDATE_HOSTS` (REQ-136).
/// @details Rejects non-HTTPS schemes, userinfo (`@`), whitespace, control characters,
///          non-443 explicit ports, and any host outside `ALLOWED_UPDATE_HOSTS`.
///          Complexity: O(url length).
/// @param url Candidate URL string.
/// @return `Ok(lowercase_host)` when allowed, or `Err(reason)` when rejected.
/// @satisfies REQ-136
pub fn validate_https_url(url: &str) -> Result<String, String> {
    if url.is_empty() || url.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        return Err("empty URL or illegal characters".to_owned());
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return Err("URL must use https:// scheme".to_owned());
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return Err("invalid URL authority".to_owned());
    }
    let host = match authority.split_once(':') {
        Some((h, "443")) => h,
        Some(_) => return Err("non-default HTTPS port is not allowed".to_owned()),
        None => authority,
    };
    let normalized = host.to_ascii_lowercase();
    if ALLOWED_UPDATE_HOSTS.contains(&normalized.as_str()) {
        Ok(normalized)
    } else {
        Err(format!("host '{normalized}' is not in the update allowlist"))
    }
}

/// @brief Production blocking HTTPS transport enforcing `validate_https_url` on every hop (REQ-136).
#[derive(Debug, Clone)]
pub struct HttpUpdateTransport {
    /// @brief `User-Agent` header value sent on every request.
    user_agent: String,
}

impl HttpUpdateTransport {
    /// @brief Construct the production transport carrying the application `User-Agent`.
    /// @return Configured `HttpUpdateTransport`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            user_agent: format!("{PROGRAM_NAME}/{VERSION}"),
        }
    }

    /// @brief Execute a bounded HTTPS GET following up to `MAX_REDIRECTS` allowlisted redirects.
    /// @param url Initial HTTPS URL.
    /// @param max_bytes Maximum body length in bytes.
    /// @param timeout Global request budget per hop.
    /// @return Raw response bytes.
    /// @exception UpdateFetchError On allowlist violation, redirect loop, HTTP error, size overflow, timeout, or transport failure.
    /// @satisfies REQ-136
    fn get_bytes(
        &self,
        url: &str,
        max_bytes: usize,
        timeout: Duration,
    ) -> Result<Vec<u8>, UpdateFetchError> {
        let mut current = url.to_owned();
        for _hop in 0..=MAX_REDIRECTS {
            validate_https_url(&current).map_err(UpdateFetchError::DisallowedUrl)?;
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .timeout_global(Some(timeout))
                .max_redirects(0)
                .http_status_as_error(false)
                .build()
                .into();
            let response = agent
                .get(&current)
                .header("User-Agent", &self.user_agent)
                .call()
                .map_err(classify_ureq_error)?;
            let status = response.status().as_u16();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let location = response
                    .headers()
                    .get("location")
                    .and_then(|val| val.to_str().ok())
                    .ok_or_else(|| {
                        UpdateFetchError::Transport(format!(
                            "HTTP {status} redirect missing Location header"
                        ))
                    })?;
                validate_https_url(location).map_err(UpdateFetchError::DisallowedUrl)?;
                current = location.to_owned();
                continue;
            }
            if status == 404 {
                return Err(UpdateFetchError::NotFound(current));
            }
            if !(200..300).contains(&status) {
                return Err(UpdateFetchError::HttpStatus(status));
            }
            let mut reader = response.into_body().into_reader();
            let mut buffer = Vec::new();
            let limit = (max_bytes as u64).saturating_add(1);
            reader
                .by_ref()
                .take(limit)
                .read_to_end(&mut buffer)
                .map_err(|error| UpdateFetchError::Transport(error.to_string()))?;
            if buffer.len() > max_bytes {
                return Err(UpdateFetchError::TooLarge(max_bytes));
            }
            return Ok(buffer);
        }
        Err(UpdateFetchError::Transport(format!(
            "exceeded maximum redirects ({MAX_REDIRECTS})"
        )))
    }
}

impl Default for HttpUpdateTransport {
    /// @brief Construct the default production `HttpUpdateTransport`.
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateTransport for HttpUpdateTransport {
    /// @brief Fetch a UTF-8 text payload over allowlisted HTTPS (REQ-136).
    fn fetch_text(
        &self,
        url: &str,
        max_bytes: usize,
        timeout: Duration,
    ) -> Result<String, UpdateFetchError> {
        let bytes = self.get_bytes(url, max_bytes, timeout)?;
        String::from_utf8(bytes)
            .map_err(|error| UpdateFetchError::Transport(format!("invalid UTF-8: {error}")))
    }

    /// @brief Fetch raw binary bytes over allowlisted HTTPS (REQ-136).
    fn fetch_bytes(
        &self,
        url: &str,
        max_bytes: usize,
        timeout: Duration,
    ) -> Result<Vec<u8>, UpdateFetchError> {
        self.get_bytes(url, max_bytes, timeout)
    }
}

/// @brief Map a `ureq` transport error onto `UpdateFetchError`.
fn classify_ureq_error(error: ureq::Error) -> UpdateFetchError {
    match error {
        ureq::Error::StatusCode(404) => UpdateFetchError::NotFound(String::new()),
        ureq::Error::StatusCode(code) => UpdateFetchError::HttpStatus(code),
        ureq::Error::Timeout(detail) => UpdateFetchError::Timeout(detail.to_string()),
        ureq::Error::Io(ref inner)
            if matches!(
                inner.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            ) =>
        {
            UpdateFetchError::Timeout(inner.to_string())
        }
        other => UpdateFetchError::Transport(other.to_string()),
    }
}

/// @brief Construct the canonical GitHub Release bundle name `<program>-<version>-<triple>`.
/// @param version Release version string without leading `v`.
/// @param target_triple Target triple string (e.g. `x86_64-unknown-linux-gnu`).
/// @return Bundle base directory name.
/// @satisfies REQ-136 DES-135
#[must_use]
pub fn release_bundle_name(version: &str, target_triple: &str) -> String {
    format!("{PROGRAM_NAME}-{version}-{target_triple}")
}

/// @brief Construct the GitHub Release asset URLs for `SHA256SUMS` and the target `.tar.gz` bundle (REQ-136).
/// @param version Release version string without leading `v`.
/// @param target_triple Compiled target triple.
/// @return Tuple `(sha256sums_url, archive_filename, archive_url)`.
/// @satisfies REQ-136 DES-135
#[must_use]
pub fn release_asset_urls(version: &str, target_triple: &str) -> (String, String, String) {
    let tag = format!("v{version}");
    let archive_name = format!("{}.tar.gz", release_bundle_name(version, target_triple));
    let sums_url = format!("{GITHUB_RELEASE_DOWNLOAD_BASE}/{tag}/SHA256SUMS");
    let archive_url = format!("{GITHUB_RELEASE_DOWNLOAD_BASE}/{tag}/{archive_name}");
    (sums_url, archive_name, archive_url)
}

/// @brief Parse a `SHA256SUMS` document and locate the lowercase hex digest of `filename` (REQ-138).
/// @details Accepts standard `sha256sum` lines (`<64-hex>  <filename>` or `<64-hex> *<filename>`),
///          stripping an optional `./` prefix on the filename. Complexity: O(lines).
/// @param content Full text of `SHA256SUMS`.
/// @param filename Exact target archive filename.
/// @return Lowercase 64-character hex digest, or `None` when absent or malformed.
/// @satisfies REQ-138
#[must_use]
pub fn parse_sha256sums(content: &str, filename: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(2, |ch: char| ch.is_ascii_whitespace());
        let hash = parts.next()?.trim();
        let rest = parts.next()?.trim();
        let entry_name = rest
            .strip_prefix('*')
            .unwrap_or(rest)
            .strip_prefix("./")
            .unwrap_or_else(|| rest.strip_prefix('*').unwrap_or(rest));
        if entry_name == filename
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// @brief Compute the lowercase hex SHA-256 digest of a byte slice using `ring` (REQ-138).
/// @details Complexity: O(bytes.len()).
/// @param bytes Input byte slice.
/// @return 64-character lowercase hex SHA-256 digest.
/// @satisfies REQ-138
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let sum = digest(&SHA256, bytes);
    let mut hex = String::with_capacity(64);
    for byte in sum.as_ref() {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

/// @brief Verify that `bytes` match `expected_hex` using SHA-256 (REQ-138).
/// @details Complexity: O(bytes.len()).
/// @param bytes Downloaded archive bytes.
/// @param expected_hex Expected 64-character hex digest (case-insensitive).
/// @return `true` when the SHA-256 digest matches.
/// @satisfies REQ-138
#[must_use]
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool {
    expected_hex.len() == 64
        && expected_hex.bytes().all(|b| b.is_ascii_hexdigit())
        && sha256_hex(bytes) == expected_hex.to_ascii_lowercase()
}

/// @brief Verify write permission in the executable parent directory before downloading (REQ-137).
/// @details Creates and immediately removes a unique temporary probe file inside `dir`.
///          Complexity: O(1).
/// @param dir Target directory holding the running executable.
/// @return `Ok(())` when writable, or `Err(io::Error)` (`PermissionDenied` suspends updates).
/// @satisfies REQ-137
pub fn check_dir_writable(dir: &Path) -> io::Result<()> {
    let probe = dir.join(format!(
        ".{PROGRAM_NAME}.writecheck.{}.{}.tmp",
        std::process::id(),
        version_check::now_epoch()
    ));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)?;
    drop(file);
    let _ = fs::remove_file(&probe);
    Ok(())
}

/// @brief Staged executable files extracted into the target directory prior to atomic rename.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedBinaries {
    /// @brief Staged path of the primary `eastronsdmmonitor` executable (`0755`, fsynced).
    pub main_binary: PathBuf,
    /// @brief Optional staged path of the sibling `sdm` executable (`0755`, fsynced).
    pub sdm_binary: Option<PathBuf>,
}

impl StagedBinaries {
    /// @brief Remove any leftover staged temporary files on error or cancellation.
    pub fn cleanup(&self) {
        let _ = fs::remove_file(&self.main_binary);
        if let Some(ref sdm) = self.sdm_binary {
            let _ = fs::remove_file(sdm);
        }
    }
}

/// @brief Extract release binaries from a verified `.tar.gz` archive into `dest_dir` in pure safe Rust (DES-136, REQ-138).
/// @details Matches only `<bundle_name>/bin/eastronsdmmonitor` and `<bundle_name>/bin/sdm`
///          regular file entries, rejects symlinks or oversized entries, writes each binary to
///          a same-directory temporary file with `0755` permissions and `sync_all()`, and
///          cleans up every temporary file on failure. Complexity: O(archive size).
/// @param archive_bytes SHA-256-verified `.tar.gz` bytes.
/// @param bundle_name Expected root directory name (`eastronsdmmonitor-<version>-<triple>`).
/// @param dest_dir Target directory holding `current_exe()`.
/// @return `StagedBinaries` ready for smoke-testing and atomic rename.
/// @exception String On decompression, archive parsing, missing main binary, or I/O failure.
/// @satisfies DES-136 REQ-138
pub fn extract_bundle_binaries(
    archive_bytes: &[u8],
    bundle_name: &str,
    dest_dir: &Path,
) -> Result<StagedBinaries, String> {
    let expected_main = format!("{bundle_name}/bin/{PROGRAM_NAME}");
    let expected_sdm = format!("{bundle_name}/bin/{SHORT_PROGRAM_NAME}");
    let decoder = GzDecoder::new(Cursor::new(archive_bytes));
    let mut archive = Archive::new(decoder);

    let pid = std::process::id();
    let stamp = version_check::now_epoch();
    let main_path = dest_dir.join(format!(".{PROGRAM_NAME}.update.{pid}.{stamp}.tmp"));
    let sdm_path = dest_dir.join(format!(".{SHORT_PROGRAM_NAME}.update.{pid}.{stamp}.tmp"));
    let mut extracted_main = false;
    let mut extracted_sdm = false;

    let cleanup_partial = |has_main: bool, has_sdm: bool| {
        if has_main {
            let _ = fs::remove_file(&main_path);
        }
        if has_sdm {
            let _ = fs::remove_file(&sdm_path);
        }
    };

    let entries = archive
        .entries()
        .map_err(|error| format!("cannot read tar archive: {error}"))?;
    for entry_result in entries {
        let mut entry = match entry_result {
            Ok(e) => e,
            Err(error) => {
                cleanup_partial(extracted_main, extracted_sdm);
                return Err(format!("corrupt tar entry: {error}"));
            }
        };
        let entry_type = entry.header().entry_type();
        if !entry_type.is_file() {
            continue;
        }
        let path_str = match entry.path() {
            Ok(p) => p.to_string_lossy().into_owned(),
            Err(error) => {
                cleanup_partial(extracted_main, extracted_sdm);
                return Err(format!("invalid tar entry path: {error}"));
            }
        };
        let normalized = path_str.strip_prefix("./").unwrap_or(&path_str);
        let target_dest = if normalized == expected_main {
            Some((&main_path, true))
        } else if normalized == expected_sdm {
            Some((&sdm_path, false))
        } else {
            None
        };
        let Some((dest_file, is_main)) = target_dest else {
            continue;
        };
        let size = entry.size();
        if size == 0 || size > MAX_EXTRACTED_BINARY_BYTES {
            cleanup_partial(extracted_main, extracted_sdm);
            return Err(format!(
                "invalid binary size ({size} bytes) for archive entry {normalized}"
            ));
        }
        if let Err(error) = write_executable_entry(&mut entry, dest_file) {
            cleanup_partial(extracted_main || is_main, extracted_sdm || !is_main);
            return Err(error);
        }
        if is_main {
            extracted_main = true;
        } else {
            extracted_sdm = true;
        }
    }

    if !extracted_main {
        cleanup_partial(false, extracted_sdm);
        return Err(format!(
            "release archive missing required binary {expected_main}"
        ));
    }

    Ok(StagedBinaries {
        main_binary: main_path,
        sdm_binary: extracted_sdm.then_some(sdm_path),
    })
}

/// @brief Stream one tar file entry into `dest_file`, apply mode `0755`, and `fsync` (REQ-138).
fn write_executable_entry<R: Read>(reader: &mut R, dest_file: &Path) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(dest_file)
        .map_err(|error| format!("cannot create staged binary {}: {error}", dest_file.display()))?;
    io::copy(reader, &mut file)
        .map_err(|error| format!("cannot write staged binary {}: {error}", dest_file.display()))?;
    file.flush()
        .map_err(|error| format!("cannot flush staged binary {}: {error}", dest_file.display()))?;
    #[cfg(unix)]
    {
        file.set_permissions(fs::Permissions::from_mode(0o755))
            .map_err(|error| {
                format!(
                    "cannot chmod 0755 staged binary {}: {error}",
                    dest_file.display()
                )
            })?;
    }
    file.sync_all()
        .map_err(|error| format!("cannot fsync staged binary {}: {error}", dest_file.display()))?;
    Ok(())
}

/// @brief Execute a command with a bounded timeout, returning `(exit_code, stdout, stderr)`.
fn run_command_bounded(
    command: &mut Command,
    timeout: Duration,
) -> Result<(i32, String, String), String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot execute staged binary: {error}"))?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_status)) => {
                let output = child
                    .wait_with_output()
                    .map_err(|error| format!("cannot read staged binary output: {error}"))?;
                let code = output.status.code().unwrap_or(-1);
                let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
                let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
                return Ok((code, stdout, stderr));
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "staged binary smoke-test exceeded {} s timeout",
                        timeout.as_secs()
                    ));
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("smoke-test wait failed: {error}"));
            }
        }
    }
}

/// @brief Smoke-test a staged binary before atomic rename using `--help` and `--print` (REQ-139).
/// @details 1. Runs `<staged> --help` with an ephemeral isolated `$HOME` containing
///             `version_check:disable-version-check = "yes"` (fully offline, zero network)
///             and verifies exit status `0` plus `(<expected_version>)` in stdout.
///          2. Runs `<staged> --print` with the real `real_home` and verifies exit status `0`,
///             confirming compatibility with the user's persisted `config.json`.
///          Complexity: O(2 short subprocess executions).
/// @param staged_binary Path to the staged `0755` executable.
/// @param expected_version Expected version string without leading `v`.
/// @param real_home Active user `$HOME` directory whose `config.json` must remain valid.
/// @return `Ok(())` when both smoke-test probes pass.
/// @exception String Diagnostic detailing which probe failed.
/// @satisfies REQ-139
pub fn smoke_test_binary(
    staged_binary: &Path,
    expected_version: &str,
    real_home: &Path,
) -> Result<(), String> {
    let temp_home = std::env::temp_dir().join(format!(
        "{PROGRAM_NAME}-smoketest-{}-{}",
        std::process::id(),
        version_check::now_epoch()
    ));
    let temp_cfg_dir = temp_home.join(".config").join(PROGRAM_NAME);
    if fs::create_dir_all(&temp_cfg_dir).is_ok() {
        let _ = fs::write(
            temp_cfg_dir.join(config::CONFIG_FILE_NAME),
            r#"{"version_check":{"disable-version-check":"yes"}}"#,
        );
    }

    let help_result = run_command_bounded(
        Command::new(staged_binary)
            .arg("--help")
            .env("HOME", &temp_home),
        SMOKE_TEST_TIMEOUT,
    );
    let _ = fs::remove_dir_all(&temp_home);

    let (help_code, help_stdout, help_stderr) = help_result?;
    if help_code != 0 {
        return Err(format!(
            "smoke-test --help exited with status {help_code}: {}",
            help_stderr.trim()
        ));
    }
    let expected_marker = format!("({expected_version})");
    if !help_stdout.contains(&expected_marker) {
        return Err(format!(
            "smoke-test --help output does not contain expected version marker {expected_marker}"
        ));
    }

    let (print_code, _print_stdout, print_stderr) = run_command_bounded(
        Command::new(staged_binary)
            .arg("--print")
            .env("HOME", real_home),
        SMOKE_TEST_TIMEOUT,
    )?;
    if print_code != 0 {
        return Err(format!(
            "smoke-test --print exited with status {print_code}: {}",
            print_stderr.trim()
        ));
    }
    Ok(())
}

/// @brief Atomically rename staged executable(s) onto `current_exe` and any writable sibling `sdm` (REQ-139).
/// @details Replaces `current_exe` via `fs::rename` (atomic `rename(2)` within the same directory);
///          if a sibling `sdm` binary exists in the same directory and `staged.sdm_binary` was
///          extracted, atomically replaces it as well (logging a warning on non-fatal sibling error).
///          Complexity: O(1).
/// @param staged Staged binaries produced by `extract_bundle_binaries`.
/// @param current_exe Target path of the running executable.
/// @param logger Logger receiving notices/warnings.
/// @return `Ok(())` once `current_exe` is atomically replaced.
/// @exception String When renaming `current_exe` fails.
/// @satisfies REQ-139
pub fn install_staged_binaries(
    staged: &StagedBinaries,
    current_exe: &Path,
    logger: &SyslogLogger,
) -> Result<(), String> {
    fs::rename(&staged.main_binary, current_exe).map_err(|error| {
        format!(
            "atomic rename {} -> {} failed: {error}",
            staged.main_binary.display(),
            current_exe.display()
        )
    })?;
    if let Some(ref staged_sdm) = staged.sdm_binary {
        let sibling_sdm = current_exe
            .parent()
            .map(|dir| dir.join(SHORT_PROGRAM_NAME));
        match sibling_sdm {
            Some(ref dest_sdm) if dest_sdm.exists() && dest_sdm != current_exe => {
                if let Err(error) = fs::rename(staged_sdm, dest_sdm) {
                    let _ = fs::remove_file(staged_sdm);
                    logger.warning(&format!(
                        "auto-update replaced {} but could not update sibling {}: {error}",
                        current_exe.display(),
                        dest_sdm.display()
                    ));
                }
            }
            _ => {
                let _ = fs::remove_file(staged_sdm);
            }
        }
    }
    Ok(())
}

/// @brief Persistent post-restart marker recording an applied update (REQ-142, REQ-143).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingUpdateMarker {
    /// @brief Version running before the update.
    pub from_version: String,
    /// @brief Version installed by the update.
    pub to_version: String,
    /// @brief UTC ISO-8601 timestamp when the update was applied.
    pub updated_at: String,
    /// @brief UTC epoch seconds when the update was applied.
    pub updated_at_epoch: i64,
    /// @brief Target triple of the installed bundle.
    pub target: String,
    /// @brief Restart mode requested (`"systemd"` or `"exec"`).
    pub restart_mode: String,
}

/// @brief Resolve `$HOME/.cache/eastronsdmmonitor/pending_update.json` (REQ-142).
/// @param home Resolved user home directory.
/// @return Absolute path of the pending-update marker file.
/// @satisfies REQ-142 REQ-143
#[must_use]
pub fn pending_update_path(home: &Path) -> PathBuf {
    PENDING_UPDATE_RELATIVE_PATH
        .iter()
        .fold(home.to_path_buf(), |path, segment| path.join(segment))
}

/// @brief Atomically persist the pending-update marker via temp file, `fsync`, and `rename` (REQ-142).
/// @details Complexity: O(marker JSON size).
/// @param path Target marker file path.
/// @param marker Marker payload to write.
/// @return `Ok(())` after atomic rename.
/// @exception io::Error On directory creation, write, sync, or rename failure.
/// @satisfies REQ-142
pub fn write_pending_update_marker(
    path: &Path,
    marker: &PendingUpdateMarker,
) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let payload = json!({
        "from_version": marker.from_version,
        "to_version": marker.to_version,
        "updated_at": marker.updated_at,
        "updated_at_epoch": marker.updated_at_epoch,
        "target": marker.target,
        "restart_mode": marker.restart_mode,
    });
    let bytes = serde_json::to_vec_pretty(&payload)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let tmp_path = path.with_extension(format!("tmp.{}", std::process::id()));
    let mut file = File::create(&tmp_path)?;
    file.write_all(&bytes)?;
    file.write_all(b"\n")?;
    file.flush()?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp_path, path)
}

/// @brief Read and unconditionally remove `pending_update.json` if present (REQ-143).
/// @details Complexity: O(marker JSON size).
/// @param path Marker file path.
/// @return Parsed `PendingUpdateMarker`, or `None` when absent or malformed.
/// @satisfies REQ-143
#[must_use]
pub fn take_pending_update_marker(path: &Path) -> Option<PendingUpdateMarker> {
    if !path.exists() {
        return None;
    }
    let text = fs::read_to_string(path).ok();
    let _ = fs::remove_file(path);
    let parsed: Value = serde_json::from_str(&text?).ok()?;
    Some(PendingUpdateMarker {
        from_version: parsed.get("from_version")?.as_str()?.to_owned(),
        to_version: parsed.get("to_version")?.as_str()?.to_owned(),
        updated_at: parsed
            .get("updated_at")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        updated_at_epoch: parsed
            .get("updated_at_epoch")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        target: parsed
            .get("target")
            .and_then(Value::as_str)
            .unwrap_or(TARGET_TRIPLE)
            .to_owned(),
        restart_mode: parsed
            .get("restart_mode")
            .and_then(Value::as_str)
            .unwrap_or("systemd")
            .to_owned(),
    })
}

/// @brief Compute exponential backoff duration in seconds capped at `MAX_BACKOFF_SECONDS` (REQ-140).
/// @details `failures == 0` yields `0`; `failures == 1` yields `60`; doubles each step up to `3600`.
///          Complexity: O(1).
/// @param consecutive_failures Number of consecutive transient failures.
/// @return Backoff duration in seconds.
/// @satisfies REQ-140
#[must_use]
pub fn compute_backoff_seconds(consecutive_failures: u32) -> u64 {
    if consecutive_failures == 0 {
        return 0;
    }
    let shift = consecutive_failures.saturating_sub(1).min(16);
    INITIAL_BACKOFF_SECONDS
        .saturating_mul(1_u64 << shift)
        .min(MAX_BACKOFF_SECONDS)
}

/// @brief Validated effective settings decoded for the `auto-update` runner (REQ-134, REQ-143).
#[derive(Debug, Clone, PartialEq, Eq)]
struct AutoUpdateSettings {
    /// @brief Whether periodic live auto-updating is enabled.
    enabled: bool,
    /// @brief Check interval (`>= 60` seconds).
    check: Duration,
    /// @brief Pushover priority for post-update notifications (`-2..=2`).
    pushover_priority: i8,
    /// @brief Pushover API token from `alerting:pushover-token`.
    pushover_token: String,
    /// @brief Pushover user key from `alerting:pushover-user`.
    pushover_user: String,
    /// @brief Reload stamp from `EffectiveConfig::loaded_at_epoch` to detect `SIGHUP`.
    config_loaded_epoch: i64,
}

impl AutoUpdateSettings {
    /// @brief Decode `auto_update` and Pushover credential settings from shared configuration.
    fn load(context: &ServiceContext) -> Result<Self, ServiceError> {
        let cfg = context
            .configuration
            .read()
            .map_err(|_| ServiceError::Failure("configuration lock poisoned".into()))?;
        let branch = &cfg.schema[config::AUTO_UPDATE_SECTION_TOKEN];
        let invalid = || ServiceError::Failure("invalid auto_update configuration".into());
        let enabled = match branch["enabled"].as_str() {
            Some("yes") => true,
            Some("no") => false,
            _ => return Err(invalid()),
        };
        let check_seconds = branch["check-seconds"]
            .as_str()
            .and_then(|v| v.parse::<u16>().ok())
            .filter(|&v| v >= config::MIN_AUTO_UPDATE_CHECK_SECONDS)
            .ok_or_else(invalid)?;
        let pushover_priority = branch["pushover-priority"]
            .as_str()
            .and_then(|v| v.parse::<i8>().ok())
            .filter(|v| (-2..=2).contains(v))
            .ok_or_else(invalid)?;
        let pushover_token = cfg.schema["alerting"]["pushover-token"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let pushover_user = cfg.schema["alerting"]["pushover-user"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        Ok(Self {
            enabled,
            check: Duration::from_secs(u64::from(check_seconds)),
            pushover_priority,
            pushover_token,
            pushover_user,
            config_loaded_epoch: cfg.loaded_at_epoch,
        })
    }

    /// @brief Report whether both Pushover credentials are configured.
    fn pushover_configured(&self) -> bool {
        !self.pushover_token.is_empty() && !self.pushover_user.is_empty()
    }
}

/// @brief Runtime telemetry published by the `auto-update` runner to `/api/status` (REQ-135).
#[derive(Debug, Clone)]
struct AutoUpdateTelemetry {
    /// @brief Current runner state label (`idle`, `disabled`, `checking`, `downloading`, `verifying`, `deferred`, `restarting`, `suspended`, `error`).
    state: &'static str,
    /// @brief Latest version observed on crates.io, if checked.
    latest_version: Option<String>,
    /// @brief Epoch seconds of the most recent crates.io check.
    last_check_epoch: Option<i64>,
    /// @brief Epoch seconds of the most recent applied update (or post-restart confirmed update).
    last_update_epoch: Option<i64>,
    /// @brief Most recent error message, cleared on success.
    last_error: Option<String>,
    /// @brief Version suppressed from repeated installation attempts after verification/smoke-test failure (REQ-140).
    failed_version: Option<String>,
    /// @brief Consecutive transient failure count driving exponential backoff (REQ-140).
    consecutive_failures: u32,
    /// @brief Active backoff delay in seconds (`0` when healthy).
    backoff_seconds: u64,
    /// @brief Whether updates are suspended due to write permission failure until reload/restart (REQ-137).
    suspended_permission: bool,
    /// @brief Version awaiting alerting return to `Normal` before applying/restarting (REQ-141).
    deferred_version: Option<String>,
}

impl Default for AutoUpdateTelemetry {
    fn default() -> Self {
        Self {
            state: "idle",
            latest_version: None,
            last_check_epoch: None,
            last_update_epoch: None,
            last_error: None,
            failed_version: None,
            consecutive_failures: 0,
            backoff_seconds: 0,
            suspended_permission: false,
            deferred_version: None,
        }
    }
}

/// @brief Publish live auto-update telemetry onto `ServiceBoard::auto_update` (REQ-135).
fn publish_telemetry(
    board: &ServiceBoard,
    settings: &AutoUpdateSettings,
    telemetry: &AutoUpdateTelemetry,
    current_version: &str,
    target_triple: &str,
    restart_mode: RestartMode,
) {
    let payload = json!({
        "enabled": settings.enabled,
        "state": telemetry.state,
        "current_version": current_version,
        "latest_version": telemetry.latest_version,
        "target": target_triple,
        "check_seconds": settings.check.as_secs(),
        "pushover_priority": settings.pushover_priority,
        "last_check_at": telemetry.last_check_epoch.map(version_check::human_timestamp),
        "last_update_at": telemetry.last_update_epoch.map(version_check::human_timestamp),
        "last_error": telemetry.last_error,
        "failed_version": telemetry.failed_version,
        "backoff_seconds": telemetry.backoff_seconds,
        "restart_mode": restart_mode.label(),
    });
    if let Ok(mut slot) = board.auto_update.lock() {
        *slot = payload;
    }
}

/// @brief Callback type triggered when an update is installed and ready to restart the service.
pub type RestartCallback = Arc<dyn Fn(&ServiceBoard, RestartMode) + Send + Sync>;

/// @brief Default production restart trigger for `auto-update` (REQ-142).
/// @details Under `systemd`, sends `SIGUSR2` so the process exits `3` and systemd restarts it.
///          Outside `systemd`, sets `ServiceBoard::request_exec_restart` and sends `SIGUSR2`
///          so the main thread stops all runners, drops the PID file, and re-execs safely.
/// @param board Shared status board.
/// @param mode Detected restart mode.
/// @satisfies REQ-142
fn production_restart(board: &ServiceBoard, mode: RestartMode) {
    if mode == RestartMode::Exec {
        board.request_exec_restart();
    }
    request_hard_restart();
}

/// @brief Runner of the `auto-update` registry slot (DES-112, DES-113, PRJ-015).
/// @details Holds injectable transport, Pushover sender, restart callback, and
///          path/version overrides so production runs live while unit tests
///          exercise every branch deterministically without network or process signals.
pub struct AutoUpdate {
    /// @brief HTTPS transport enforcing the host allowlist (REQ-136).
    transport: Arc<dyn UpdateTransport>,
    /// @brief Pushover sender for post-restart notifications (REQ-143).
    pushover: Arc<dyn PushoverSender>,
    /// @brief Callback invoked once the new binary is installed and marker persisted.
    on_restart: RestartCallback,
    /// @brief Target triple matched against GitHub Release bundles (DES-135).
    target_triple: String,
    /// @brief Running binary version compared against crates.io.
    current_version: String,
    /// @brief Optional executable path override (default `std::env::current_exe()`).
    exe_path_override: Option<PathBuf>,
    /// @brief Optional home directory override (default `$HOME`).
    home_override: Option<PathBuf>,
    /// @brief Optional restart mode override (default `RestartMode::detect()`).
    restart_mode_override: Option<RestartMode>,
    /// @brief Optional initial delay before first crates.io check (default `settings.check`).
    initial_delay_override: Option<Duration>,
}

impl AutoUpdate {
    /// @brief Build the production `auto-update` runner.
    /// @return Runner configured with `HttpUpdateTransport`, `HttpPushoverSender`, and `TARGET_TRIPLE`.
    /// @satisfies DES-113 DES-135
    #[must_use]
    pub fn new() -> Self {
        Self {
            transport: Arc::new(HttpUpdateTransport::new()),
            pushover: Arc::new(HttpPushoverSender::new()),
            on_restart: Arc::new(production_restart),
            target_triple: TARGET_TRIPLE.to_owned(),
            current_version: VERSION.to_owned(),
            exe_path_override: None,
            home_override: None,
            restart_mode_override: None,
            initial_delay_override: None,
        }
    }

    /// @brief Build an isolated `auto-update` runner for deterministic unit/integration testing.
    /// @param transport Mock HTTPS transport.
    /// @param pushover Mock Pushover sender.
    /// @param on_restart Callback recording restart triggers without signalling the test process.
    /// @param target_triple Simulated target triple.
    /// @param current_version Simulated running version.
    /// @param exe_path Simulated executable path inside a temp directory.
    /// @param home Simulated `$HOME` directory inside a temp directory.
    /// @param restart_mode Simulated restart mode (`Systemd` or `Exec`).
    /// @return Isolated `AutoUpdate` runner with zero initial check delay.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn for_testing(
        transport: Arc<dyn UpdateTransport>,
        pushover: Arc<dyn PushoverSender>,
        on_restart: RestartCallback,
        target_triple: impl Into<String>,
        current_version: impl Into<String>,
        exe_path: PathBuf,
        home: PathBuf,
        restart_mode: RestartMode,
    ) -> Self {
        Self {
            transport,
            pushover,
            on_restart,
            target_triple: target_triple.into(),
            current_version: current_version.into(),
            exe_path_override: Some(exe_path),
            home_override: Some(home),
            restart_mode_override: Some(restart_mode),
            initial_delay_override: Some(Duration::ZERO),
        }
    }

    /// @brief Resolve the active `$HOME` directory.
    fn resolve_home(&self) -> Option<PathBuf> {
        if let Some(ref home) = self.home_override {
            return Some(home.clone());
        }
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(std::env::home_dir)
    }

    /// @brief Resolve the active executable path.
    fn resolve_exe(&self) -> io::Result<PathBuf> {
        if let Some(ref exe) = self.exe_path_override {
            return Ok(exe.clone());
        }
        std::env::current_exe()
    }

    /// @brief Resolve the active restart mode.
    fn resolve_restart_mode(&self) -> RestartMode {
        self.restart_mode_override.unwrap_or_else(RestartMode::detect)
    }

    /// @brief Process any pending post-restart update marker once `ProcessPhase::Running` is reached (PRJ-015, REQ-143).
    /// @details Waits cooperatively until `ProcessPhase::Running`, reads and removes
    ///          `pending_update.json`, verifies the current version matches `to_version`
    ///          (or is strictly greater than `from_version`), dispatches Pushover when
    ///          configured, and always dispatches Web Push to active subscribers
    ///          independently of Pushover, treating errors on both channels as non-fatal
    ///          warnings while preserving REQ-119 redaction.
    /// @satisfies PRJ-015 REQ-119 REQ-143
    fn handle_post_restart_marker(
        &self,
        context: &ServiceContext,
        settings: &AutoUpdateSettings,
        home: &Path,
        telemetry: &mut AutoUpdateTelemetry,
    ) {
        while !context.stop.is_stopped() && context.board.phase() != ProcessPhase::Running {
            thread::sleep(Duration::from_millis(25));
        }
        if context.stop.is_stopped() {
            return;
        }
        let marker_path = pending_update_path(home);
        let Some(marker) = take_pending_update_marker(&marker_path) else {
            return;
        };
        let current_parsed = version_check::parse_version(&self.current_version);
        let from_parsed = version_check::parse_version(&marker.from_version);
        let verified = self.current_version == marker.to_version || current_parsed > from_parsed;
        if !verified {
            context.logger.warning(&format!(
                "pending update marker found (v{} -> v{}), but running version is still v{}",
                marker.from_version, marker.to_version, self.current_version
            ));
            return;
        }
        telemetry.last_update_epoch = Some(if marker.updated_at_epoch > 0 {
            marker.updated_at_epoch
        } else {
            version_check::now_epoch()
        });
        context.logger.notice(&format!(
            "auto-update verified after restart: v{} -> v{} ({})",
            marker.from_version, self.current_version, marker.target
        ));
        if !settings.pushover_configured() {
            context.logger.debug(DebugSection::Update, || {
                "skipping post-update Pushover notification: credentials not configured".to_owned()
            });
        } else {
            let now_str = version_check::human_timestamp(version_check::now_epoch());
            let message = PushoverMessage {
                token: settings.pushover_token.clone(),
                user: settings.pushover_user.clone(),
                title: format!("{now_str} *** {PROGRAM_NAME} Updated ***"),
                message: format!(
                    "Updated from v{} to v{} ({}, restart: {})",
                    marker.from_version, self.current_version, marker.target, marker.restart_mode
                ),
                priority: settings.pushover_priority,
            };
            match self.pushover.send(&message) {
                Ok(()) => {
                    context
                        .logger
                        .notice("post-update Pushover notification delivered");
                }
                Err(error) => {
                    context.logger.warning(&format!(
                        "post-update Pushover notification failed: {error}"
                    ));
                }
            }
        }
        let _ = context.board.web_push.send_update_notification(
            &marker.from_version,
            &self.current_version,
            &marker.target,
            &marker.restart_mode,
            &context.logger,
        );
    }

    /// @brief Execute one discovery, verification, smoke-test, replacement, and restart cycle.
    /// @return `true` when an update was installed and restart requested (runner should exit cleanly).
    #[allow(clippy::too_many_lines)]
    fn perform_update_cycle(
        &self,
        context: &ServiceContext,
        settings: &AutoUpdateSettings,
        home: &Path,
        restart_mode: RestartMode,
        telemetry: &mut AutoUpdateTelemetry,
    ) -> bool {
        telemetry.state = "checking";
        telemetry.last_check_epoch = Some(version_check::now_epoch());
        context.board.record_request(SlotId::AutoUpdate);
        publish_telemetry(
            &context.board,
            settings,
            telemetry,
            &self.current_version,
            &self.target_triple,
            restart_mode,
        );

        let latest_version = match self
            .transport
            .fetch_text(CRATES_IO_ENDPOINT, MAX_METADATA_BYTES, METADATA_TIMEOUT)
            .and_then(|body| {
                version_check::extract_crates_version(&body)
                    .map_err(|error| UpdateFetchError::Transport(error.to_string()))
            }) {
            Ok(version) => version,
            Err(error) => {
                record_transient_error(
                    telemetry,
                    format!("crates.io version check failed: {error}"),
                    &context.logger,
                );
                return false;
            }
        };

        telemetry.latest_version = Some(latest_version.clone());
        let installed_key = version_check::parse_version(&self.current_version);
        let latest_key = version_check::parse_version(&latest_version);
        if latest_key <= installed_key {
            telemetry.state = "idle";
            telemetry.last_error = None;
            telemetry.consecutive_failures = 0;
            telemetry.backoff_seconds = 0;
            telemetry.deferred_version = None;
            context.logger.debug(DebugSection::Update, || {
                format!(
                    "already up to date: installed v{}, crates.io v{}",
                    self.current_version, latest_version
                )
            });
            return false;
        }

        if telemetry.failed_version.as_deref() == Some(latest_version.as_str()) {
            telemetry.state = "idle";
            context.logger.debug(DebugSection::Update, || {
                format!("skipping previously failed version v{latest_version}")
            });
            return false;
        }

        // Defer update application while rapid-trip or prolonged-tolerance tracking is not Normal (REQ-141, DES-137).
        if context.board.is_update_deferred() {
            telemetry.state = "deferred";
            telemetry.deferred_version = Some(latest_version.clone());
            telemetry.last_error = None;
            context.logger.info(&format!(
                "auto-update to v{latest_version} deferred while alerting phase is {} (prolonged: {})",
                context.board.alert_phase().label(),
                context.board.prolonged_phase().label()
            ));
            return false;
        }

        // Pre-download write-permission check on executable directory (REQ-137).
        let exe_path = match self.resolve_exe() {
            Ok(path) => path,
            Err(error) => {
                record_transient_error(
                    telemetry,
                    format!("cannot resolve current executable path: {error}"),
                    &context.logger,
                );
                return false;
            }
        };
        let Some(exe_dir) = exe_path.parent() else {
            record_transient_error(
                telemetry,
                format!("executable path {} has no parent directory", exe_path.display()),
                &context.logger,
            );
            return false;
        };
        if let Err(error) = check_dir_writable(exe_dir) {
            if error.kind() == io::ErrorKind::PermissionDenied
                || error.kind() == io::ErrorKind::ReadOnlyFilesystem
            {
                let msg = format!(
                    "auto-update suspended: executable directory {} is not writable ({error})",
                    exe_dir.display()
                );
                context.logger.error(&msg);
                telemetry.state = "suspended";
                telemetry.suspended_permission = true;
                telemetry.last_error = Some(msg);
                telemetry.deferred_version = None;
                return false;
            }
            record_transient_error(
                telemetry,
                format!("executable directory write check failed: {error}"),
                &context.logger,
            );
            return false;
        }

        // Download SHA256SUMS and target tarball over allowlisted HTTPS (REQ-136).
        telemetry.state = "downloading";
        publish_telemetry(
            &context.board,
            settings,
            telemetry,
            &self.current_version,
            &self.target_triple,
            restart_mode,
        );
        let (sums_url, archive_name, archive_url) =
            release_asset_urls(&latest_version, &self.target_triple);
        context.logger.debug(DebugSection::Update, || {
            format!("downloading release v{latest_version}: {sums_url} and {archive_url}")
        });

        let sums_text = match self
            .transport
            .fetch_text(&sums_url, MAX_METADATA_BYTES, METADATA_TIMEOUT)
        {
            Ok(text) => text,
            Err(error) => {
                record_transient_error(
                    telemetry,
                    format!("failed to download SHA256SUMS for v{latest_version}: {error}"),
                    &context.logger,
                );
                return false;
            }
        };
        let Some(expected_sha256) = parse_sha256sums(&sums_text, &archive_name) else {
            record_transient_error(
                telemetry,
                format!(
                    "SHA256SUMS for v{latest_version} does not contain an entry for {archive_name}"
                ),
                &context.logger,
            );
            return false;
        };

        if context.stop.is_stopped() {
            return false;
        }
        let archive_bytes = match self
            .transport
            .fetch_bytes(&archive_url, MAX_ARCHIVE_BYTES, DOWNLOAD_TIMEOUT)
        {
            Ok(bytes) => bytes,
            Err(error) => {
                record_transient_error(
                    telemetry,
                    format!("failed to download {archive_name}: {error}"),
                    &context.logger,
                );
                return false;
            }
        };

        // Mandatory SHA-256 verification (REQ-138).
        telemetry.state = "verifying";
        publish_telemetry(
            &context.board,
            settings,
            telemetry,
            &self.current_version,
            &self.target_triple,
            restart_mode,
        );
        if !verify_sha256(&archive_bytes, &expected_sha256) {
            record_failed_version(
                telemetry,
                latest_version,
                format!("SHA-256 checksum mismatch for {archive_name}"),
                &context.logger,
            );
            return false;
        }

        // Pure-Rust safe extraction into executable directory (DES-136, REQ-138).
        let bundle_name = release_bundle_name(&latest_version, &self.target_triple);
        let staged = match extract_bundle_binaries(&archive_bytes, &bundle_name, exe_dir) {
            Ok(staged) => staged,
            Err(error) => {
                record_failed_version(
                    telemetry,
                    latest_version,
                    format!("archive extraction failed: {error}"),
                    &context.logger,
                );
                return false;
            }
        };

        // Pre-rename smoke-test (--help offline + --print against real $HOME, REQ-139).
        if let Err(error) = smoke_test_binary(&staged.main_binary, &latest_version, home) {
            staged.cleanup();
            record_failed_version(
                telemetry,
                latest_version,
                format!("pre-rename smoke-test failed: {error}"),
                &context.logger,
            );
            return false;
        }

        // Re-check alerting and prolonged-tolerance phases right before the irreversible rename + restart (REQ-141).
        if context.board.is_update_deferred() {
            staged.cleanup();
            telemetry.state = "deferred";
            telemetry.deferred_version = Some(latest_version.clone());
            telemetry.last_error = None;
            context.logger.info(&format!(
                "auto-update to v{latest_version} deferred before install while alerting phase is {} (prolonged: {})",
                context.board.alert_phase().label(),
                context.board.prolonged_phase().label()
            ));
            return false;
        }

        if context.stop.is_stopped() {
            staged.cleanup();
            return false;
        }

        // Atomic replacement of running executable and writable sibling sdm (REQ-139).
        if let Err(error) = install_staged_binaries(&staged, &exe_path, &context.logger) {
            staged.cleanup();
            record_transient_error(telemetry, error, &context.logger);
            return false;
        }

        // Persist atomic post-restart marker before triggering restart (REQ-142).
        let now_epoch = version_check::now_epoch();
        let marker = PendingUpdateMarker {
            from_version: self.current_version.clone(),
            to_version: latest_version.clone(),
            updated_at: version_check::human_timestamp(now_epoch),
            updated_at_epoch: now_epoch,
            target: self.target_triple.clone(),
            restart_mode: restart_mode.label().to_owned(),
        };
        let marker_path = pending_update_path(home);
        if let Err(error) = write_pending_update_marker(&marker_path, &marker) {
            context.logger.warning(&format!(
                "auto-update installed v{latest_version} but failed to write pending marker {}: {error}",
                marker_path.display()
            ));
        }

        telemetry.state = "restarting";
        telemetry.last_update_epoch = Some(now_epoch);
        telemetry.last_error = None;
        telemetry.consecutive_failures = 0;
        telemetry.backoff_seconds = 0;
        telemetry.deferred_version = None;
        publish_telemetry(
            &context.board,
            settings,
            telemetry,
            &self.current_version,
            &self.target_triple,
            restart_mode,
        );

        context.logger.notice(&format!(
            "auto-update installed v{} -> v{} ({}); triggering {} restart",
            self.current_version,
            latest_version,
            self.target_triple,
            restart_mode.label()
        ));
        (self.on_restart)(&context.board, restart_mode);
        true
    }
}

impl Default for AutoUpdate {
    /// @brief Construct the default production `AutoUpdate` runner.
    fn default() -> Self {
        Self::new()
    }
}

/// @brief Record a transient failure with exponential backoff (REQ-140).
fn record_transient_error(
    telemetry: &mut AutoUpdateTelemetry,
    message: String,
    logger: &SyslogLogger,
) {
    telemetry.consecutive_failures = telemetry.consecutive_failures.saturating_add(1);
    telemetry.backoff_seconds = compute_backoff_seconds(telemetry.consecutive_failures);
    telemetry.state = "error";
    telemetry.last_error = Some(message.clone());
    logger.warning(&format!(
        "auto-update transient failure (backoff {} s): {message}",
        telemetry.backoff_seconds
    ));
}

/// @brief Record a permanent verification or smoke-test failure to suppress retry loops (REQ-140).
fn record_failed_version(
    telemetry: &mut AutoUpdateTelemetry,
    version: String,
    message: String,
    logger: &SyslogLogger,
) {
    telemetry.state = "error";
    telemetry.failed_version = Some(version.clone());
    telemetry.last_error = Some(message.clone());
    telemetry.backoff_seconds = 0;
    telemetry.deferred_version = None;
    logger.error(&format!(
        "auto-update aborted for v{version} (will not retry until a newer release or reload): {message}"
    ));
}

impl Service for AutoUpdate {
    /// @brief Execute the `auto-update` runner loop until the stop token is set.
    /// @details Polls `context.stop` every `TICK` (200 ms, DES-114), processes any
    ///          post-restart `pending_update.json` marker once `ProcessPhase::Running`
    ///          is reached (REQ-143), hot-reloads `auto_update` configuration changes
    ///          on `SIGHUP` (REQ-134), respects alerting deferral (REQ-141), and
    ///          publishes live telemetry under `application.auto_update` (REQ-135).
    ///          Complexity: O(process lifetime).
    /// @param context Execution context of the current run.
    /// @return `Ok(())` on cooperative stop or after initiating update restart.
    /// @exception ServiceError::Failure When `$HOME` is unavailable or `auto_update` configuration is malformed.
    /// @satisfies DES-113 DES-114 REQ-134 REQ-135 REQ-136 REQ-137 REQ-138 REQ-139 REQ-140 REQ-141 REQ-142 REQ-143
    fn run(&self, context: ServiceContext) -> Result<(), ServiceError> {
        let home = self
            .resolve_home()
            .ok_or_else(|| ServiceError::Failure("home directory unavailable".into()))?;
        let restart_mode = self.resolve_restart_mode();
        let mut settings = AutoUpdateSettings::load(&context)?;
        let mut telemetry = AutoUpdateTelemetry::default();
        if !settings.enabled {
            telemetry.state = "disabled";
        }
        publish_telemetry(
            &context.board,
            &settings,
            &telemetry,
            &self.current_version,
            &self.target_triple,
            restart_mode,
        );

        self.handle_post_restart_marker(&context, &settings, &home, &mut telemetry);
        publish_telemetry(
            &context.board,
            &settings,
            &telemetry,
            &self.current_version,
            &self.target_triple,
            restart_mode,
        );

        let initial_delay = self.initial_delay_override.unwrap_or(settings.check);
        let mut next_check = Instant::now() + initial_delay;

        while !context.stop.is_stopped() {
            let effective = AutoUpdateSettings::load(&context)?;
            if effective != settings {
                let reloaded = effective.config_loaded_epoch != settings.config_loaded_epoch;
                let was_enabled = settings.enabled;
                settings = effective;
                if reloaded {
                    telemetry.suspended_permission = false;
                    telemetry.failed_version = None;
                    telemetry.consecutive_failures = 0;
                    telemetry.backoff_seconds = 0;
                    telemetry.last_error = None;
                }
                if !settings.enabled {
                    telemetry.state = "disabled";
                    telemetry.deferred_version = None;
                } else {
                    if !was_enabled || reloaded {
                        telemetry.state = "idle";
                    }
                    next_check = Instant::now() + self.initial_delay_override.unwrap_or(settings.check);
                }
                context.logger.debug(DebugSection::Update, || {
                    format!(
                        "auto_update configuration updated: enabled={} check={}s pushover_priority={}",
                        settings.enabled,
                        settings.check.as_secs(),
                        settings.pushover_priority
                    )
                });
                publish_telemetry(
                    &context.board,
                    &settings,
                    &telemetry,
                    &self.current_version,
                    &self.target_triple,
                    restart_mode,
                );
            }

            if settings.enabled && !telemetry.suspended_permission {
                let deferred_ready = telemetry.deferred_version.is_some()
                    && !context.board.is_update_deferred();
                if deferred_ready || Instant::now() >= next_check {
                    let restarting = self.perform_update_cycle(
                        &context,
                        &settings,
                        &home,
                        restart_mode,
                        &mut telemetry,
                    );
                    publish_telemetry(
                        &context.board,
                        &settings,
                        &telemetry,
                        &self.current_version,
                        &self.target_triple,
                        restart_mode,
                    );
                    if restarting {
                        return Ok(());
                    }
                    let delay = if telemetry.backoff_seconds > 0 {
                        Duration::from_secs(telemetry.backoff_seconds)
                    } else if telemetry.deferred_version.is_some() {
                        Duration::from_secs(5)
                    } else {
                        settings.check
                    };
                    next_check = Instant::now() + delay;
                }
            }

            if !context.stop.is_stopped() {
                thread::sleep(TICK);
            }
        }
        Ok(())
    }
}
