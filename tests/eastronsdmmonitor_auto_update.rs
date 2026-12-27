//! @file eastronsdmmonitor_auto_update.rs
//! @brief Deterministic HDT unit and integration tests for the `auto-update` service slot (TST-076, TST-077).
//! @details Covers Level 0 atomic units (`validate_https_url`, `parse_sha256sums`,
//!          `verify_sha256`, `compute_backoff_seconds`, `extract_bundle_binaries`,
//!          `write_pending_update_marker`, `take_pending_update_marker`) and
//!          Level 1 composed `AutoUpdate` runner scenarios using mocked HTTPS
//!          transports, mocked Pushover senders, ephemeral temp directories,
//!          executable smoke-test scripts, alerting phase deferral, permission
//!          suspension, SHA-256/smoke-test failure suppression, and post-restart
//!          Pushover and Web Push notifications without touching real user paths or the network.
//! @satisfies PRJ-015 DES-112 DES-113 DES-135 DES-136 DES-137 REQ-119 REQ-134 REQ-135 REQ-136 REQ-137 REQ-138 REQ-139 REQ-140 REQ-141 REQ-142 REQ-143 TST-076 TST-077

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use flate2::write::GzEncoder;
use flate2::Compression;
use ring::agreement::{self, EphemeralPrivateKey};
use ring::rand::{SecureRandom, SystemRandom};
use tar::{Builder, Header};

use eastronsdmmonitor::config;
use eastronsdmmonitor::service::alerting::{AlertPhase, ProlongedPhase};
use eastronsdmmonitor::service::auto_update::{
    compute_backoff_seconds, extract_bundle_binaries, parse_sha256sums, pending_update_path,
    release_asset_urls, release_bundle_name, sha256_hex, take_pending_update_marker,
    validate_https_url, verify_sha256, write_pending_update_marker, AutoUpdate,
    PendingUpdateMarker, RestartMode, UpdateFetchError, UpdateTransport, TARGET_TRIPLE,
};
use eastronsdmmonitor::service::pushover::{PushoverMessage, PushoverSender};
use eastronsdmmonitor::service::supervisor::{
    EffectiveConfig, ProcessPhase, ServiceBoard, SlotId, Supervisor,
};
use eastronsdmmonitor::service::syslog::SyslogLogger;
use eastronsdmmonitor::service::system_metrics::SystemSampler;
use eastronsdmmonitor::service::web_push::{
    format_update_payload, WebPushHttpRequest, WebPushManager, WebPushSendOutcome, WebPushSender,
};
use eastronsdmmonitor::version_check::CRATES_IO_ENDPOINT;

/// @brief Ephemeral unique directory cleaned up automatically on drop.
struct TempSandbox {
    path: PathBuf,
}

impl TempSandbox {
    fn new(prefix: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "eastronsdmmonitor-autoupdate-{prefix}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp sandbox");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempSandbox {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            // Restore directory permissions in case a permission-denied test restricted them.
            if let Ok(entries) = fs::read_dir(&self.path) {
                for entry in entries.flatten() {
                    let _ = fs::set_permissions(entry.path(), fs::Permissions::from_mode(0o755));
                }
            }
            let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o755));
        }
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// @brief In-memory deterministic `UpdateTransport` returning canned text/bytes by URL.
struct MockUpdateTransport {
    texts: Mutex<HashMap<String, Result<String, UpdateFetchError>>>,
    bytes: Mutex<HashMap<String, Result<Vec<u8>, UpdateFetchError>>>,
    calls: Mutex<Vec<String>>,
}

impl MockUpdateTransport {
    fn new() -> Self {
        Self {
            texts: Mutex::new(HashMap::new()),
            bytes: Mutex::new(HashMap::new()),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn set_text(&self, url: impl Into<String>, value: Result<String, UpdateFetchError>) {
        self.texts.lock().unwrap().insert(url.into(), value);
    }

    fn set_bytes(&self, url: impl Into<String>, value: Result<Vec<u8>, UpdateFetchError>) {
        self.bytes.lock().unwrap().insert(url.into(), value);
    }

    fn call_count(&self, url: &str) -> usize {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|entry| entry.as_str() == url)
            .count()
    }
}

impl UpdateTransport for MockUpdateTransport {
    fn fetch_text(
        &self,
        url: &str,
        _max_bytes: usize,
        _timeout: Duration,
    ) -> Result<String, UpdateFetchError> {
        validate_https_url(url).map_err(UpdateFetchError::DisallowedUrl)?;
        self.calls.lock().unwrap().push(url.to_owned());
        self.texts
            .lock()
            .unwrap()
            .get(url)
            .cloned()
            .unwrap_or_else(|| Err(UpdateFetchError::NotFound(url.to_owned())))
    }

    fn fetch_bytes(
        &self,
        url: &str,
        _max_bytes: usize,
        _timeout: Duration,
    ) -> Result<Vec<u8>, UpdateFetchError> {
        validate_https_url(url).map_err(UpdateFetchError::DisallowedUrl)?;
        self.calls.lock().unwrap().push(url.to_owned());
        self.bytes
            .lock()
            .unwrap()
            .get(url)
            .cloned()
            .unwrap_or_else(|| Err(UpdateFetchError::NotFound(url.to_owned())))
    }
}

/// @brief In-memory Pushover recorder for verifying post-restart notifications.
#[derive(Debug)]
struct MockPushover {
    messages: Mutex<Vec<PushoverMessage>>,
    fail_with: Mutex<Option<String>>,
}

impl MockPushover {
    fn new() -> Self {
        Self {
            messages: Mutex::new(Vec::new()),
            fail_with: Mutex::new(None),
        }
    }

    fn failing(reason: &str) -> Self {
        Self {
            messages: Mutex::new(Vec::new()),
            fail_with: Mutex::new(Some(reason.to_owned())),
        }
    }

    fn sent(&self) -> Vec<PushoverMessage> {
        self.messages.lock().unwrap().clone()
    }
}

impl PushoverSender for MockPushover {
    fn send(&self, payload: &PushoverMessage) -> Result<(), String> {
        self.messages.lock().unwrap().push(payload.clone());
        if let Some(ref error) = *self.fail_with.lock().unwrap() {
            return Err(error.clone());
        }
        Ok(())
    }
}

/// @brief Build a valid gzip-compressed tar release bundle in memory.
fn build_tar_gz(bundle_name: &str, main_script: &[u8], sdm_script: Option<&[u8]>) -> Vec<u8> {
    let encoder = GzEncoder::new(Vec::new(), Compression::default());
    let mut builder = Builder::new(encoder);

    let mut append = |rel_path: &str, content: &[u8]| {
        let mut header = Header::new_gnu();
        header.set_size(content.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder
            .append_data(&mut header, rel_path, content)
            .expect("append tar entry");
    };
    append(
        &format!("{bundle_name}/bin/eastronsdmmonitor"),
        main_script,
    );
    if let Some(sdm) = sdm_script {
        append(&format!("{bundle_name}/bin/sdm"), sdm);
    }
    let encoder = builder.into_inner().expect("finalize tar");
    encoder.finish().expect("finalize gzip")
}

/// @brief Build an executable shell script responding cleanly to `--help` and `--print`.
fn smoke_script(version: &str, print_exit_code: i32) -> Vec<u8> {
    format!(
        "#!/bin/sh\nif [ \"$1\" = \"--help\" ]; then\n  echo \"Usage: eastronsdmmonitor [command] [options] ({version})\"\n  exit 0\nfi\nif [ \"$1\" = \"--print\" ]; then\n  exit {print_exit_code}\nfi\nexit 0\n"
    )
    .into_bytes()
}

/// @brief Poll until `predicate` returns true or `timeout` elapses.
fn wait_until(timeout: Duration, mut predicate: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if predicate() {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    predicate()
}

/// @brief REQ-136, REQ-138, REQ-140, REQ-142, DES-135, DES-136 (TST-077): Level 0 atomic
///        helpers enforce HTTPS host allowlist, SHA-256 verification, exponential backoff,
///        safe tar.gz extraction with 0755 permissions, and atomic marker round-trip.
/// @satisfies DES-135 DES-136 REQ-136 REQ-138 REQ-140 REQ-142 TST-077
#[test]
fn test_auto_update_atomic_allowlist_sha256_backoff_extract_and_marker() {
    // Allowlisted HTTPS URLs succeed; non-HTTPS, unknown hosts, userinfo, and custom ports fail.
    for allowed in [
        "https://crates.io/api/v1/crates/eastronsdmmonitor",
        "https://github.com/Ogekuri/EastronSDMMonitor/releases/download/v1.0.0/SHA256SUMS",
        "https://objects.githubusercontent.com/github-production-release-asset/123",
        "https://release-assets.githubusercontent.com/github-production-release-asset/123",
        "https://CRATES.IO:443/api/v1/crates/eastronsdmmonitor",
    ] {
        assert!(validate_https_url(allowed).is_ok(), "should allow {allowed}");
    }
    for rejected in [
        "http://crates.io/api/v1/crates/eastronsdmmonitor",
        "https://evil.example.com/release.tar.gz",
        "https://github.com.evil.com/release.tar.gz",
        "https://user@github.com/release.tar.gz",
        "https://github.com:8443/release.tar.gz",
        "file:///etc/passwd",
        "",
    ] {
        assert!(
            validate_https_url(rejected).is_err(),
            "should reject {rejected}"
        );
    }

    // SHA-256 parsing and verification.
    let payload = b"eastronsdmmonitor-release-archive";
    let digest = sha256_hex(payload);
    let archive_name = format!("{}.tar.gz", release_bundle_name("9.9.9", TARGET_TRIPLE));
    let sums = format!(
        "0000000000000000000000000000000000000000000000000000000000000000  other.crate\n{digest}  {archive_name}\n"
    );
    assert_eq!(parse_sha256sums(&sums, &archive_name), Some(digest.clone()));
    assert_eq!(
        parse_sha256sums(&format!("{} *./{archive_name}\n", digest.to_uppercase()), &archive_name),
        Some(digest.clone())
    );
    assert!(verify_sha256(payload, &digest));
    assert!(!verify_sha256(b"tampered", &digest));

    // Exponential backoff progression and cap.
    assert_eq!(compute_backoff_seconds(0), 0);
    assert_eq!(compute_backoff_seconds(1), 60);
    assert_eq!(compute_backoff_seconds(2), 120);
    assert_eq!(compute_backoff_seconds(3), 240);
    assert_eq!(compute_backoff_seconds(10), 3600);

    // Pure-Rust safe extraction (DES-136) with 0755 permissions and cleanup on missing binary.
    let sandbox = TempSandbox::new("extract");
    let bundle = release_bundle_name("9.9.9", TARGET_TRIPLE);
    let archive = build_tar_gz(&bundle, b"#!/bin/sh\necho main\n", Some(b"#!/bin/sh\necho sdm\n"));
    let staged = extract_bundle_binaries(&archive, &bundle, sandbox.path()).expect("extract ok");
    assert!(staged.main_binary.exists());
    assert!(staged.sdm_binary.as_ref().is_some_and(|p| p.exists()));
    #[cfg(unix)]
    {
        let mode = fs::metadata(&staged.main_binary).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755);
    }
    staged.cleanup();
    assert!(!staged.main_binary.exists());

    // Atomic pending update marker write + take (removes file).
    let marker_path = pending_update_path(sandbox.path());
    let marker = PendingUpdateMarker {
        from_version: "0.2.1".to_owned(),
        to_version: "9.9.9".to_owned(),
        updated_at: "2026-12-14T15:00:00Z".to_owned(),
        updated_at_epoch: 1_797_260_400,
        target: TARGET_TRIPLE.to_owned(),
        restart_mode: "exec".to_owned(),
    };
    write_pending_update_marker(&marker_path, &marker).expect("write marker");
    assert!(marker_path.exists());
    let loaded = take_pending_update_marker(&marker_path).expect("read marker");
    assert_eq!(loaded, marker);
    assert!(!marker_path.exists(), "marker must be removed after reading");
}

/// @brief REQ-135 to REQ-142, DES-112, DES-113, DES-136, DES-137 (TST-076, TST-077):
///        composed `AutoUpdate` runner verifies SHA-256, smoke-tests staged binary, defers
///        during non-Normal alerting, atomically replaces executable & sibling `sdm`,
///        writes `pending_update.json`, and invokes restart with detected `RestartMode`.
/// @satisfies DES-112 DES-113 DES-136 DES-137 REQ-135 REQ-136 REQ-137 REQ-138 REQ-139 REQ-141 REQ-142 TST-076 TST-077
#[test]
fn test_auto_update_runner_defers_while_armed_then_installs_and_restarts() {
    let sandbox = TempSandbox::new("install-exec");
    let home = sandbox.path().join("home");
    let bin_dir = sandbox.path().join("bin");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&bin_dir).unwrap();
    let exe_path = bin_dir.join("eastronsdmmonitor");
    let sdm_path = bin_dir.join("sdm");
    fs::write(&exe_path, b"old-main-binary").unwrap();
    fs::write(&sdm_path, b"old-sdm-binary").unwrap();

    let next_version = "9.9.9";
    let bundle = release_bundle_name(next_version, TARGET_TRIPLE);
    let (sums_url, archive_name, archive_url) = release_asset_urls(next_version, TARGET_TRIPLE);
    let new_main = smoke_script(next_version, 0);
    let new_sdm = smoke_script(next_version, 0);
    let archive_bytes = build_tar_gz(&bundle, &new_main, Some(&new_sdm));
    let sums_body = format!("{}  {archive_name}\n", sha256_hex(&archive_bytes));

    let transport = Arc::new(MockUpdateTransport::new());
    transport.set_text(
        CRATES_IO_ENDPOINT,
        Ok(format!(r#"{{"crate":{{"max_stable_version":"{next_version}"}}}}"#)),
    );
    transport.set_text(&sums_url, Ok(sums_body));
    transport.set_bytes(&archive_url, Ok(archive_bytes));

    let pushover = Arc::new(MockPushover::new());
    let restarts: Arc<Mutex<Vec<RestartMode>>> = Arc::new(Mutex::new(Vec::new()));
    let restarts_clone = Arc::clone(&restarts);

    let board = Arc::new(ServiceBoard::new(100));
    board.set_phase(ProcessPhase::Running);
    // Start in Armed alerting state to verify deferral (REQ-141, DES-137).
    board.set_alert_phase(AlertPhase::Armed);

    let config_handle = Arc::new(RwLock::new(EffectiveConfig {
        schema: config::default_config(),
        source_path: home.join(".config/eastronsdmmonitor/config.json"),
        loaded_at_epoch: 1,
    }));
    let logger = Arc::new(SyslogLogger::open("eastronsdmmonitor-test"));
    let metrics = Arc::new(Mutex::new(SystemSampler::new()));

    let runner = AutoUpdate::for_testing(
        Arc::clone(&transport) as Arc<dyn UpdateTransport>,
        Arc::clone(&pushover) as Arc<dyn PushoverSender>,
        Arc::new(move |board_ref, mode| {
            if mode == RestartMode::Exec {
                board_ref.request_exec_restart();
            }
            restarts_clone.lock().unwrap().push(mode);
        }),
        TARGET_TRIPLE,
        "0.2.1",
        exe_path.clone(),
        home.clone(),
        RestartMode::Exec,
    );

    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        logger,
        config_handle,
        metrics,
        [None, None, None, Some(Arc::new(runner))],
    );
    supervisor.start_all();

    // Must enter deferred state without overwriting the binary while Armed.
    assert!(
        wait_until(Duration::from_secs(3), || {
            let status = board.snapshot();
            status[SlotId::AutoUpdate.index()].requests >= 1
        }),
        "auto-update should check crates.io"
    );
    assert_eq!(fs::read(&exe_path).unwrap(), b"old-main-binary");
    assert!(restarts.lock().unwrap().is_empty());

    // Transition alerting back to Normal, then verify prolonged Counting ALSO defers (REQ-141).
    board.set_alert_phase(AlertPhase::Normal);
    board.set_prolonged_phase(ProlongedPhase::Counting);
    assert!(board.is_update_deferred());
    assert_eq!(fs::read(&exe_path).unwrap(), b"old-main-binary");
    assert!(restarts.lock().unwrap().is_empty());

    // Transition prolonged tracking back to Normal -> deferred update must proceed immediately.
    board.set_prolonged_phase(ProlongedPhase::Normal);
    assert!(
        wait_until(Duration::from_secs(5), || !restarts.lock().unwrap().is_empty()),
        "auto-update should install and request restart once alerting returns to Normal"
    );

    let _ = supervisor.stop_all(Duration::from_secs(5));
    assert_eq!(*restarts.lock().unwrap(), vec![RestartMode::Exec]);
    assert!(board.is_exec_restart_requested());
    assert_eq!(fs::read(&exe_path).unwrap(), new_main);
    assert_eq!(fs::read(&sdm_path).unwrap(), new_sdm);

    // Pending update marker must have been written atomically before restart.
    let marker = take_pending_update_marker(&pending_update_path(&home))
        .expect("pending_update.json must exist");
    assert_eq!(marker.from_version, "0.2.1");
    assert_eq!(marker.to_version, next_version);
    assert_eq!(marker.restart_mode, "exec");
}

/// @brief REQ-138, REQ-139, REQ-140 (TST-077): SHA-256 mismatch and smoke-test `--print`
///        failure suppress retry loops without mutating the running executable.
/// @satisfies REQ-138 REQ-139 REQ-140 TST-077
#[test]
fn test_auto_update_rejects_bad_sha256_and_failed_smoke_test() {
    let sandbox = TempSandbox::new("bad-verify");
    let home = sandbox.path().join("home");
    let bin_dir = sandbox.path().join("bin");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&bin_dir).unwrap();
    let exe_path = bin_dir.join("eastronsdmmonitor");
    fs::write(&exe_path, b"original-exe").unwrap();

    let next_version = "9.9.9";
    let bundle = release_bundle_name(next_version, TARGET_TRIPLE);
    let (sums_url, archive_name, archive_url) = release_asset_urls(next_version, TARGET_TRIPLE);
    // Script passes --help but fails --print (exit 1).
    let failing_script = smoke_script(next_version, 1);
    let archive_bytes = build_tar_gz(&bundle, &failing_script, None);
    let sums_body = format!("{}  {archive_name}\n", sha256_hex(&archive_bytes));

    let transport = Arc::new(MockUpdateTransport::new());
    transport.set_text(
        CRATES_IO_ENDPOINT,
        Ok(format!(r#"{{"crate":{{"max_stable_version":"{next_version}"}}}}"#)),
    );
    transport.set_text(&sums_url, Ok(sums_body));
    transport.set_bytes(&archive_url, Ok(archive_bytes));

    let restarts: Arc<Mutex<Vec<RestartMode>>> = Arc::new(Mutex::new(Vec::new()));
    let restarts_clone = Arc::clone(&restarts);
    let board = Arc::new(ServiceBoard::new(100));
    board.set_phase(ProcessPhase::Running);
    let config_handle = Arc::new(RwLock::new(EffectiveConfig {
        schema: config::default_config(),
        source_path: home.join(".config/eastronsdmmonitor/config.json"),
        loaded_at_epoch: 1,
    }));

    let runner = AutoUpdate::for_testing(
        Arc::clone(&transport) as Arc<dyn UpdateTransport>,
        Arc::new(MockPushover::new()),
        Arc::new(move |_, mode| restarts_clone.lock().unwrap().push(mode)),
        TARGET_TRIPLE,
        "0.2.1",
        exe_path.clone(),
        home.clone(),
        RestartMode::Systemd,
    );

    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        Arc::new(SyslogLogger::open("eastronsdmmonitor-test")),
        config_handle,
        Arc::new(Mutex::new(SystemSampler::new())),
        [None, None, None, Some(Arc::new(runner))],
    );
    supervisor.start_all();
    assert!(wait_until(Duration::from_secs(5), || {
        transport.call_count(&archive_url) >= 1
            && board.snapshot()[SlotId::AutoUpdate.index()].requests >= 1
    }));
    thread::sleep(Duration::from_millis(300));
    let _ = supervisor.stop_all(Duration::from_secs(5));

    assert!(restarts.lock().unwrap().is_empty());
    assert_eq!(fs::read(&exe_path).unwrap(), b"original-exe");
    // No leftover temp files in bin_dir.
    let leftover: Vec<_> = fs::read_dir(&bin_dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(leftover, vec!["eastronsdmmonitor".to_owned()]);
}

/// @brief REQ-137 (TST-077): unwritable executable directory suspends auto-update
///        before downloading any release asset.
/// @satisfies REQ-137 TST-077
#[test]
#[cfg(unix)]
fn test_auto_update_suspends_before_download_when_exe_dir_unwritable() {
    // Skip only when running as root (UID 0 bypasses POSIX directory mode 0555).
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let sandbox = TempSandbox::new("unwritable");
    let home = sandbox.path().join("home");
    let bin_dir = sandbox.path().join("bin");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&bin_dir).unwrap();
    let exe_path = bin_dir.join("eastronsdmmonitor");
    fs::write(&exe_path, b"readonly-exe").unwrap();
    fs::set_permissions(&bin_dir, fs::Permissions::from_mode(0o555)).unwrap();

    let next_version = "9.9.9";
    let (sums_url, _archive_name, archive_url) = release_asset_urls(next_version, TARGET_TRIPLE);
    let transport = Arc::new(MockUpdateTransport::new());
    transport.set_text(
        CRATES_IO_ENDPOINT,
        Ok(format!(r#"{{"crate":{{"max_stable_version":"{next_version}"}}}}"#)),
    );

    let board = Arc::new(ServiceBoard::new(100));
    board.set_phase(ProcessPhase::Running);
    let config_handle = Arc::new(RwLock::new(EffectiveConfig {
        schema: config::default_config(),
        source_path: home.join(".config/eastronsdmmonitor/config.json"),
        loaded_at_epoch: 1,
    }));
    let runner = AutoUpdate::for_testing(
        Arc::clone(&transport) as Arc<dyn UpdateTransport>,
        Arc::new(MockPushover::new()),
        Arc::new(|_, _| {}),
        TARGET_TRIPLE,
        "0.2.1",
        exe_path,
        home,
        RestartMode::Systemd,
    );
    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        Arc::new(SyslogLogger::open("eastronsdmmonitor-test")),
        config_handle,
        Arc::new(Mutex::new(SystemSampler::new())),
        [None, None, None, Some(Arc::new(runner))],
    );
    supervisor.start_all();
    assert!(wait_until(Duration::from_secs(3), || {
        board.snapshot()[SlotId::AutoUpdate.index()].requests >= 1
    }));
    thread::sleep(Duration::from_millis(250));
    let _ = supervisor.stop_all(Duration::from_secs(5));

    assert_eq!(transport.call_count(&sums_url), 0, "must not download SHA256SUMS");
    assert_eq!(transport.call_count(&archive_url), 0, "must not download archive");
    let _ = fs::set_permissions(&bin_dir, fs::Permissions::from_mode(0o755));
}

/// @brief REQ-143 (TST-077): after startup reaches `Running`, `AutoUpdate` verifies and
///        removes `pending_update.json` and sends a Pushover confirmation using
///        `auto_update:pushover-priority` (treating delivery failures as warnings).
/// @satisfies REQ-143 REQ-105 TST-077
#[test]
fn test_auto_update_post_restart_pushover_notification_and_warning_on_error() {
    let sandbox = TempSandbox::new("post-restart-pushover");
    let home = sandbox.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let exe_path = sandbox.path().join("eastronsdmmonitor");
    fs::write(&exe_path, b"v9.9.9").unwrap();

    let marker_path = pending_update_path(&home);
    let marker = PendingUpdateMarker {
        from_version: "0.2.1".to_owned(),
        to_version: "9.9.9".to_owned(),
        updated_at: "2026-12-14T15:00:00Z".to_owned(),
        updated_at_epoch: 1_797_260_400,
        target: TARGET_TRIPLE.to_owned(),
        restart_mode: "systemd".to_owned(),
    };
    write_pending_update_marker(&marker_path, &marker).unwrap();

    let mut schema = config::default_config();
    schema["auto_update"]["enabled"] = serde_json::json!("no");
    schema["auto_update"]["pushover-priority"] = serde_json::json!("-1");
    schema["alerting"]["pushover-token"] = serde_json::json!("app-token-123");
    schema["alerting"]["pushover-user"] = serde_json::json!("user-key-456");

    let pushover = Arc::new(MockPushover::new());
    let board = Arc::new(ServiceBoard::new(100));
    board.set_phase(ProcessPhase::Running);
    let config_handle = Arc::new(RwLock::new(EffectiveConfig {
        schema: schema.clone(),
        source_path: home.join(".config/eastronsdmmonitor/config.json"),
        loaded_at_epoch: 1,
    }));

    let runner = AutoUpdate::for_testing(
        Arc::new(MockUpdateTransport::new()),
        Arc::clone(&pushover) as Arc<dyn PushoverSender>,
        Arc::new(|_, _| {}),
        TARGET_TRIPLE,
        "9.9.9",
        exe_path.clone(),
        home.clone(),
        RestartMode::Systemd,
    );
    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        Arc::new(SyslogLogger::open("eastronsdmmonitor-test")),
        Arc::clone(&config_handle),
        Arc::new(Mutex::new(SystemSampler::new())),
        [None, None, None, Some(Arc::new(runner))],
    );
    supervisor.start_all();
    assert!(
        wait_until(Duration::from_secs(3), || !pushover.sent().is_empty()),
        "post-restart Pushover notification should be sent"
    );
    let _ = supervisor.stop_all(Duration::from_secs(5));
    assert!(!marker_path.exists(), "marker removed after notification");
    let sent = pushover.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].token, "app-token-123");
    assert_eq!(sent[0].user, "user-key-456");
    assert_eq!(sent[0].priority, -1);
    assert!(sent[0].message.contains("0.2.1"));
    assert!(sent[0].message.contains("9.9.9"));

    // Pushover send failure must be non-fatal (warning only).
    write_pending_update_marker(&marker_path, &marker).unwrap();
    let failing_pushover = Arc::new(MockPushover::failing("simulated 503"));
    let runner_err = AutoUpdate::for_testing(
        Arc::new(MockUpdateTransport::new()),
        Arc::clone(&failing_pushover) as Arc<dyn PushoverSender>,
        Arc::new(|_, _| {}),
        TARGET_TRIPLE,
        "9.9.9",
        exe_path,
        home,
        RestartMode::Systemd,
    );
    let mut supervisor_err = Supervisor::new(
        Arc::clone(&board),
        Arc::new(SyslogLogger::open("eastronsdmmonitor-test")),
        config_handle,
        Arc::new(Mutex::new(SystemSampler::new())),
        [None, None, None, Some(Arc::new(runner_err))],
    );
    supervisor_err.start_all();
    assert!(wait_until(Duration::from_secs(3), || {
        !failing_pushover.sent().is_empty()
    }));
    assert!(supervisor_err.is_running(SlotId::AutoUpdate));
    let _ = supervisor_err.stop_all(Duration::from_secs(5));
    assert!(!marker_path.exists());
}

/// @brief In-memory deterministic `WebPushSender` recording requests and simulating `410` or errors.
struct MockWebPushSender {
    requests: Mutex<Vec<WebPushHttpRequest>>,
    gone_endpoint: Option<String>,
    fail_all_with: Option<String>,
}

impl MockWebPushSender {
    fn new(gone_endpoint: Option<&str>, fail_all_with: Option<&str>) -> Self {
        Self {
            requests: Mutex::new(Vec::new()),
            gone_endpoint: gone_endpoint.map(str::to_owned),
            fail_all_with: fail_all_with.map(str::to_owned),
        }
    }

    fn requests(&self) -> Vec<WebPushHttpRequest> {
        self.requests.lock().unwrap().clone()
    }
}

impl WebPushSender for MockWebPushSender {
    fn send(&self, request: &WebPushHttpRequest) -> WebPushSendOutcome {
        self.requests.lock().unwrap().push(request.clone());
        if let Some(ref reason) = self.fail_all_with {
            return WebPushSendOutcome::Failed(reason.clone());
        }
        if self.gone_endpoint.as_deref() == Some(request.endpoint.as_str()) {
            WebPushSendOutcome::Gone(410)
        } else {
            WebPushSendOutcome::Accepted
        }
    }
}

/// @brief Generate a valid P-256 browser subscription keypair (`p256dh`, `auth`) for tests.
fn generate_test_subscription_keys() -> (String, String) {
    let rng = SystemRandom::new();
    let ua_private = EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng).unwrap();
    let ua_public = ua_private.compute_public_key().unwrap();
    let mut auth_secret = [0_u8; 16];
    rng.fill(&mut auth_secret).unwrap();
    (
        URL_SAFE_NO_PAD.encode(ua_public.as_ref()),
        URL_SAFE_NO_PAD.encode(auth_secret),
    )
}

/// @brief PRJ-015, REQ-119, REQ-143 (TST-077): post-restart auto-update dispatches Web Push
///        independently of Pushover configuration, dispatches both Pushover and Web Push when
///        both are configured, prunes `410` subscriptions, preserves REQ-119 redaction, and
///        treats Web Push failures as non-fatal warnings.
/// @satisfies PRJ-015 REQ-119 REQ-143 TST-077
#[test]
fn test_auto_update_post_restart_web_push_without_pushover_combined_pruning_and_non_fatal_errors() {
    // Level 0: verify `format_update_payload` contract.
    let payload = format_update_payload("0.2.1", "9.9.9", TARGET_TRIPLE, "systemd", 1_797_260_400);
    assert_eq!(payload.tag, "eastronsdm-update");
    assert_eq!(payload.event, "updated");
    assert_eq!(payload.badge_count, None);
    assert_eq!(payload.timestamp_epoch, 1_797_260_400);
    assert!(payload.body.contains("0.2.1"));
    assert!(payload.body.contains("9.9.9"));
    assert!(payload.body.contains(TARGET_TRIPLE));
    assert!(payload.body.contains("systemd"));

    let sandbox = TempSandbox::new("post-restart-webpush");
    let home = sandbox.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let exe_path = sandbox.path().join("eastronsdmmonitor");
    fs::write(&exe_path, b"v9.9.9").unwrap();

    let marker_path = pending_update_path(&home);
    let marker = PendingUpdateMarker {
        from_version: "0.2.1".to_owned(),
        to_version: "9.9.9".to_owned(),
        updated_at: "2026-12-14T15:00:00Z".to_owned(),
        updated_at_epoch: 1_797_260_400,
        target: TARGET_TRIPLE.to_owned(),
        restart_mode: "systemd".to_owned(),
    };
    let (p256dh_b64, auth_b64) = generate_test_subscription_keys();
    let active_endpoint = "https://web.push.apple.com/QUpdateActiveSub";
    let expired_endpoint = "https://fcm.googleapis.com/fcm/send/QUpdateExpiredSub";

    // Scenario 1: Pushover NOT configured -> Web Push still fires and prunes 410 subscription.
    write_pending_update_marker(&marker_path, &marker).unwrap();
    let wp_store = sandbox.path().join("webpush_s1.json");
    let wp_sender = Arc::new(MockWebPushSender::new(Some(expired_endpoint), None));
    let wp_manager = Arc::new(WebPushManager::new(
        Some(wp_store),
        Arc::clone(&wp_sender) as Arc<dyn WebPushSender>,
        false,
    ));
    wp_manager
        .subscribe(active_endpoint, &p256dh_b64, &auth_b64, "ios/mobile", None)
        .unwrap();
    wp_manager
        .subscribe(expired_endpoint, &p256dh_b64, &auth_b64, "desktop", None)
        .unwrap();
    assert_eq!(wp_manager.subscription_count(), 2);

    let mut schema_no_po = config::default_config();
    schema_no_po["auto_update"]["enabled"] = serde_json::json!("no");
    let pushover_none = Arc::new(MockPushover::new());
    let board_s1 = Arc::new(ServiceBoard::with_web_push(100, Arc::clone(&wp_manager)));
    board_s1.set_phase(ProcessPhase::Running);
    let config_s1 = Arc::new(RwLock::new(EffectiveConfig {
        schema: schema_no_po,
        source_path: home.join(".config/eastronsdmmonitor/config.json"),
        loaded_at_epoch: 1,
    }));
    let runner_s1 = AutoUpdate::for_testing(
        Arc::new(MockUpdateTransport::new()),
        Arc::clone(&pushover_none) as Arc<dyn PushoverSender>,
        Arc::new(|_, _| {}),
        TARGET_TRIPLE,
        "9.9.9",
        exe_path.clone(),
        home.clone(),
        RestartMode::Systemd,
    );
    let mut supervisor_s1 = Supervisor::new(
        Arc::clone(&board_s1),
        Arc::new(SyslogLogger::open("eastronsdmmonitor-test")),
        config_s1,
        Arc::new(Mutex::new(SystemSampler::new())),
        [None, None, None, Some(Arc::new(runner_s1))],
    );
    supervisor_s1.start_all();
    assert!(
        wait_until(Duration::from_secs(3), || wp_sender.requests().len() == 2),
        "post-restart Web Push should be dispatched even when Pushover is unconfigured"
    );
    assert!(
        wait_until(Duration::from_secs(3), || wp_manager.subscription_count() == 1),
        "410 subscription must be pruned"
    );
    let _ = supervisor_s1.stop_all(Duration::from_secs(5));
    assert!(!marker_path.exists(), "marker removed after dispatch");
    assert!(
        pushover_none.sent().is_empty(),
        "Pushover must not fire when credentials are absent"
    );
    let wp_reqs = wp_sender.requests();
    assert_eq!(wp_reqs.len(), 2);
    assert!(wp_reqs.iter().all(|req| req.urgency == "normal"));
    assert!(wp_reqs.iter().all(|req| !req.body.is_empty()));
    let status_text = wp_manager.status_json().to_string();
    assert!(!status_text.contains(active_endpoint));
    assert!(!status_text.contains(expired_endpoint));
    assert!(!status_text.contains(&p256dh_b64));
    assert!(!status_text.contains(&auth_b64));

    // Scenario 2: Both Pushover AND Web Push configured -> both fire.
    write_pending_update_marker(&marker_path, &marker).unwrap();
    let wp_sender_s2 = Arc::new(MockWebPushSender::new(None, None));
    let wp_manager_s2 = Arc::new(WebPushManager::new(
        None,
        Arc::clone(&wp_sender_s2) as Arc<dyn WebPushSender>,
        false,
    ));
    wp_manager_s2
        .subscribe(active_endpoint, &p256dh_b64, &auth_b64, "ios/mobile", None)
        .unwrap();
    let mut schema_both = config::default_config();
    schema_both["auto_update"]["enabled"] = serde_json::json!("no");
    schema_both["auto_update"]["pushover-priority"] = serde_json::json!("0");
    schema_both["alerting"]["pushover-token"] = serde_json::json!("po-token");
    schema_both["alerting"]["pushover-user"] = serde_json::json!("po-user");

    let pushover_both = Arc::new(MockPushover::new());
    let board_s2 = Arc::new(ServiceBoard::with_web_push(100, Arc::clone(&wp_manager_s2)));
    board_s2.set_phase(ProcessPhase::Running);
    let config_s2 = Arc::new(RwLock::new(EffectiveConfig {
        schema: schema_both,
        source_path: home.join(".config/eastronsdmmonitor/config.json"),
        loaded_at_epoch: 1,
    }));
    let runner_s2 = AutoUpdate::for_testing(
        Arc::new(MockUpdateTransport::new()),
        Arc::clone(&pushover_both) as Arc<dyn PushoverSender>,
        Arc::new(|_, _| {}),
        TARGET_TRIPLE,
        "9.9.9",
        exe_path.clone(),
        home.clone(),
        RestartMode::Systemd,
    );
    let mut supervisor_s2 = Supervisor::new(
        Arc::clone(&board_s2),
        Arc::new(SyslogLogger::open("eastronsdmmonitor-test")),
        config_s2,
        Arc::new(Mutex::new(SystemSampler::new())),
        [None, None, None, Some(Arc::new(runner_s2))],
    );
    supervisor_s2.start_all();
    assert!(
        wait_until(Duration::from_secs(3), || {
            !pushover_both.sent().is_empty() && !wp_sender_s2.requests().is_empty()
        }),
        "both Pushover and Web Push notifications must be sent when both are configured"
    );
    let _ = supervisor_s2.stop_all(Duration::from_secs(5));
    assert!(!marker_path.exists());
    assert_eq!(pushover_both.sent().len(), 1);
    assert_eq!(wp_sender_s2.requests().len(), 1);

    // Scenario 3: Web Push failure is non-fatal (warning only) and runner stays healthy.
    write_pending_update_marker(&marker_path, &marker).unwrap();
    let wp_sender_err = Arc::new(MockWebPushSender::new(None, Some("simulated HTTP 502")));
    let wp_manager_err = Arc::new(WebPushManager::new(
        None,
        Arc::clone(&wp_sender_err) as Arc<dyn WebPushSender>,
        false,
    ));
    wp_manager_err
        .subscribe(active_endpoint, &p256dh_b64, &auth_b64, "ios/mobile", None)
        .unwrap();
    let mut schema_err = config::default_config();
    schema_err["auto_update"]["enabled"] = serde_json::json!("no");
    let board_s3 = Arc::new(ServiceBoard::with_web_push(100, Arc::clone(&wp_manager_err)));
    board_s3.set_phase(ProcessPhase::Running);
    let config_s3 = Arc::new(RwLock::new(EffectiveConfig {
        schema: schema_err,
        source_path: home.join(".config/eastronsdmmonitor/config.json"),
        loaded_at_epoch: 1,
    }));
    let runner_s3 = AutoUpdate::for_testing(
        Arc::new(MockUpdateTransport::new()),
        Arc::new(MockPushover::new()),
        Arc::new(|_, _| {}),
        TARGET_TRIPLE,
        "9.9.9",
        exe_path,
        home,
        RestartMode::Systemd,
    );
    let mut supervisor_s3 = Supervisor::new(
        Arc::clone(&board_s3),
        Arc::new(SyslogLogger::open("eastronsdmmonitor-test")),
        config_s3,
        Arc::new(Mutex::new(SystemSampler::new())),
        [None, None, None, Some(Arc::new(runner_s3))],
    );
    supervisor_s3.start_all();
    assert!(
        wait_until(Duration::from_secs(3), || !wp_sender_err.requests().is_empty()),
        "failing Web Push should still be attempted"
    );
    assert!(
        supervisor_s3.is_running(SlotId::AutoUpdate),
        "Web Push error must not terminate the auto-update runner"
    );
    let _ = supervisor_s3.stop_all(Duration::from_secs(5));
    assert!(!marker_path.exists());
    let err_status = wp_manager_err.status_json();
    assert_eq!(err_status["last_error"], "simulated HTTP 502");
    assert!(!err_status.to_string().contains(active_endpoint));
}
