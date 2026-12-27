//! @file eastronsdmmonitor_service.rs
//! @brief HDT integration suite (Generator mode) covering TST-046 to TST-054 for the `service` mode of the `eastronsdmmonitor` binary, its systemd unit template, and its unit scripts.
//! @details HDT static-analysis artifact (Generator mode, section 7.1):
//!          - UUTs and levels: L0 = `service::lifecycle::is_service_invocation`,
//!            `service::lifecycle::{EXIT_OK, EXIT_ALREADY_RUNNING, EXIT_HARD_RESTART, SHUTDOWN_GRACE, SERVICE_SUBCOMMAND}`,
//!            `service::supervisor::SlotId::ALL`, `service::web_app::HTTP_LISTEN_ENDPOINT`,
//!            `service::rest_api::STATUS_PATH`,
//!            `service::http::parse_request`; L3 = the deployed binary
//!            `eastronsdmmonitor` in `service` mode (`run_service`,
//!            `supervise`, `run_until_signal`, `event_loop`, `SignalHub`,
//!            `PidFile`, `Supervisor`, `http::serve`, `WebApp`,
//!            `SystemSampler`), the tracked unit template
//!            `scripts/eastronsdmmonitor.service`, and the scripts
//!            `scripts/systemctl_install.sh` and `scripts/systemctl_uninstall.sh`.
//!          - Call graph: `main` -> `core::run` -> `core::dispatch` ->
//!            `service::is_service_invocation` -> `service::run_service` ->
//!            `supervise` -> `PidFile::acquire` / `run_until_signal` ->
//!            `event_loop` -> `SignalHub::wait`; runner threads ->
//!            `http::serve` -> `RestHandler::handle` / `WebHandler::handle`.
//!          - External dependencies isolated: network (loopback only; the
//!            isolated `$HOME` holds `disable-version-check: yes`, so the
//!            gated HTTPS check issues no request), filesystem (isolated
//!            `$HOME` and `$XDG_RUNTIME_DIR` inside a disposable sandbox),
//!            processes (every scenario spawns its own binary and stops it;
//!            a panicking scenario gets its binary killed on drop), the
//!            systemd user manager (script scenarios run against a
//!            `systemctl` shim that logs its argv and emulates the unit
//!            state; the real-session variant is `#[ignore]`d opt-in), the
//!            loopback endpoint 18080 (probed before every
//!            start; the scenarios serialize on a process-wide guard and an
//!            occupied endpoint skips the scenario, like the ShellCheck
//!            phase of the existing suite).
//!          - Test matrix (per UUT: happy / boundary / error):
//!            TST-046: PID file equals the child PID in `$XDG_RUNTIME_DIR` /
//!            fallback to `$HOME/.cache` without `$XDG_RUNTIME_DIR` /
//!            predicate rejects every other argv; TST-047: `SIGTERM` exit
//!            status `0` plus PID file removal / `SIGINT` identical / exit
//!            within the grace period; TST-048: valid reload / invalid
//!            reload keeps the previous value / soft restart changes the
//!            thread `since` timestamps; TST-049: `SIGUSR2` exit status `3`;
//!            TST-050: assets, status document, metrics refresh / `HEAD`,
//!            `OPTIONS` / `404`, `405` / stalled request heads on both servers
//!            do not delay other requests nor the metrics refresh (DES-114,
//!            REQ-075); TST-047: `SIGTERM` with stalled connections and a busy
//!            capture runner exits `0` within the grace period (REQ-056);
//!            L1 `Supervisor::stop_all` joins every runner thread even when
//!            one exceeds the grace period (REQ-056); TST-051: second instance exit
//!            status `2` / lock released after the first instance exits;
//!            TST-052: directives of the unit template /
//!            `systemd-analyze --user verify`; TST-053: install twice /
//!            uninstall twice (second run as a no-op); TST-054:
//!            `systemctl`-less `PATH` names the missing tool.
//!          - Execution plan: CI gates L0 -> L3 fail-fast outside test
//!            bodies; dev runs use `cargo test` for signal-rich output; the
//!            L3 service scenarios serialize through `SERVICE_GUARD`.
//!          - Quality checklist: deterministic (deadline-bounded polling,
//!            inequality-based timestamp assertions), isolated, explicit
//!            expected outcomes, level-ordered, happy + boundary + error per
//!            UUT, behavioral assertions, descriptive names.
//! @satisfies TST-046 TST-047 TST-048 TST-049 TST-050 TST-051 TST-052 TST-053 TST-054 TST-074

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
#[cfg(target_os = "linux")]
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "linux")]
use std::fs::File;
#[cfg(target_os = "linux")]
use std::io::{self, Read, Write};
#[cfg(target_os = "linux")]
use std::net::{TcpListener, TcpStream};
#[cfg(target_os = "linux")]
use std::os::unix::fs::PermissionsExt;
#[cfg(target_os = "linux")]
use std::os::unix::io::FromRawFd;
#[cfg(target_os = "linux")]
use std::process::{Child, ExitStatus, Output, Stdio};

use serde_json::Value;

use eastronsdmmonitor::config;
use eastronsdmmonitor::core::VERSION;
use eastronsdmmonitor::service::http::parse_request;
use eastronsdmmonitor::service::lifecycle::{
    is_service_invocation, EXIT_ALREADY_RUNNING, EXIT_HARD_RESTART, EXIT_OK, SERVICE_SUBCOMMAND,
    SHUTDOWN_GRACE,
};
use eastronsdmmonitor::service::rest_api::STATUS_PATH;
use eastronsdmmonitor::service::supervisor::SlotId;
#[cfg(target_os = "linux")]
use eastronsdmmonitor::service::supervisor::{
    EffectiveConfig, Service, ServiceBoard, ServiceContext, ServiceError, ServiceState, Supervisor,
};
#[cfg(target_os = "linux")]
use eastronsdmmonitor::service::syslog::SyslogLogger;
#[cfg(target_os = "linux")]
use eastronsdmmonitor::service::system_metrics::SystemSampler;
use eastronsdmmonitor::service::web_app::HTTP_LISTEN_ENDPOINT;

#[cfg(target_os = "linux")]
use libc::{c_int, kill, SIGHUP, SIGINT, SIGTERM, SIGUSR1, SIGUSR2};

/// @brief Repository root holding the tracked fixtures (unit template and scripts).
const REPO_ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// @brief Deployed long-name binary under test (L3).
const SERVICE_BINARY: &str = env!("CARGO_BIN_EXE_eastronsdmmonitor");

/// @brief Loopback endpoint of the unified HTTP/REST server probed by the scenarios (CTN-015).
const HTTP_ENDPOINT: &str = "127.0.0.1:18080";

/// @brief Path of the embedded HTML document on the HTTP server (REQ-068).
const INDEX_PATH: &str = "/";

/// @brief Path of the embedded HTML document under its file name (REQ-068).
const INDEX_FILE_PATH: &str = "/index.html";

/// @brief Path of the embedded JavaScript module on the HTTP server (REQ-069).
const APP_JS_PATH: &str = "/app.js";

/// @brief File name of the PID file (REQ-064).
const PID_FILE_NAME: &str = "eastronsdmmonitor.pid";

/// @brief Isolated configuration suppressing the gated HTTPS version check (no network traffic).
const VERSION_CHECK_DISABLED: &str = r#"{"version_check": {"disable-version-check": "yes"}}"#;

/// @brief Valid reloaded configuration switching the check back on (REQ-058).
const VERSION_CHECK_ENABLED: &str = r#"{"version_check": {"disable-version-check": "no"}}"#;

/// @brief Invalid configuration rejected by the schema validation (REQ-059).
const INVALID_VALUE_CONFIG: &str = r#"{"version_check": {"disable-version-check": "bogus"}}"#;

/// @brief Invalid configuration holding an unknown section (REQ-059).
const UNKNOWN_SECTION_CONFIG: &str = r#"{"legacy_section": {}}"#;

/// @brief Maximum time waiting for the REST endpoint of a started service.
const READY_TIMEOUT: Duration = Duration::from_secs(15);

/// @brief Maximum time waiting for a signalled service to exit.
const EXIT_TIMEOUT: Duration = Duration::from_secs(15);

/// @brief Delay between two polling attempts.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// @brief Read and write timeout of the test HTTP client.
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);

/// @brief Delay guaranteeing that a one-second-resolution timestamp changes (REQ-060, REQ-075).
const TIMESTAMP_STEP: Duration = Duration::from_millis(1300);

/// @brief Tracked installer script (PRJ-011).
const INSTALL_SCRIPT: &str = "scripts/systemctl_install.sh";

/// @brief Tracked removal script (PRJ-012).
const UNINSTALL_SCRIPT: &str = "scripts/systemctl_uninstall.sh";

/// @brief Tracked unit template (DES-120).
const UNIT_TEMPLATE: &str = "scripts/eastronsdmmonitor.service";

/// @brief Delay between two bytes of a stalled request head (REQ-075, DES-114).
/// @details Shorter than the server connection timeout, so a stalled head never times out on
///          its own: only a server that serves connections off the accept loop keeps answering.
const DRIP_INTERVAL: Duration = Duration::from_millis(300);

/// @brief Maximum latency of a request issued while another connection stalls (REQ-075).
const STALLED_PEER_LATENCY: Duration = Duration::from_secs(2);

/// @brief Binary path placeholder of the unit template (DES-120).
const BINARY_PLACEHOLDER: &str = "__EASTRONSDMMONITOR_BIN__";

/// @brief User unit file installed relative to `$HOME` (DES-121).
const UNIT_RELATIVE_PATH: &str = ".config/systemd/user/eastronsdmmonitor.service";

/// @brief Unit name used by every script invocation.
const UNIT_NAME: &str = "eastronsdmmonitor.service";

/// @brief Environment variable receiving the argv log of the `systemctl` shim.
const SHIM_LOG_VARIABLE: &str = "SYSTEMCTL_LOG";

/// @brief External tools required by the unit scripts besides `systemctl`.
const SCRIPT_TOOLS: [&str; 10] = [
    "readlink",
    "dirname",
    "basename",
    "mktemp",
    "id",
    "install",
    "mkdir",
    "grep",
    "rm",
    "cat",
];

/// @brief Counter minting unique sandbox directory names.
static SANDBOX_COUNTER: AtomicU32 = AtomicU32::new(0);

/// @brief Process-wide guard serializing every scenario using the loopback endpoints.
/// @details `false` = free, `true` = held; a panicking scenario releases it
///          through the drop of `PortGuard`.
static SERVICE_GUARD: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------------------
// Sandboxing helpers
// ---------------------------------------------------------------------------

/// @brief Disposable directory under the system temporary area.
/// @details Removed recursively on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// @brief Allocate one unique sandbox directory.
    /// @param tag Scenario label embedded in the directory name.
    /// @return Sandbox rooted at a fresh directory.
    fn new(tag: &str) -> Self {
        let unique = format!(
            "eastronsdmmonitor-service-{tag}-{}-{}",
            std::process::id(),
            SANDBOX_COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(unique);
        fs::create_dir_all(&path).expect("create sandbox directory");
        Self(path)
    }

    /// @brief Access the sandbox root.
    /// @return Root path of the sandbox.
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    /// @brief Remove the sandbox tree on a best-effort basis.
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// @brief Read one tracked repository fixture.
/// @param relative_path Path relative to the repository root.
/// @return Fixture text.
fn fixture(relative_path: &str) -> String {
    fs::read_to_string(Path::new(REPO_ROOT).join(relative_path))
        .unwrap_or_else(|error| panic!("read fixture {relative_path}: {error}"))
}

/// @brief Resolve the absolute path of one tracked script.
/// @param relative_path Path relative to the repository root.
/// @return Absolute path of the script.
fn script_path(relative_path: &str) -> PathBuf {
    Path::new(REPO_ROOT).join(relative_path)
}

/// @brief Locate one executable on the current `PATH`.
/// @param tool Executable name.
/// @return Absolute path of the first match.
#[cfg(target_os = "linux")]
fn locate(tool: &str) -> PathBuf {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths)
                .map(|directory| directory.join(tool))
                .collect::<Vec<PathBuf>>()
        })
        .unwrap_or_default()
        .into_iter()
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| panic!("locate {tool} on PATH"))
}

/// @brief Locate one executable on `PATH` without failing when absent.
/// @param tool Executable file name to search for.
/// @return First matching path, or `None` when the tool is not installed.
fn optional_tool(tool: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths)
                .map(|directory| directory.join(tool))
                .collect::<Vec<PathBuf>>()
        })
        .unwrap_or_default()
        .into_iter()
        .find(|candidate| candidate.is_file())
}

/// @brief Isolated `$HOME` and `$XDG_RUNTIME_DIR` of one service scenario.
/// @details The isolated `$HOME` holds `disable-version-check: yes`, so the
///          deployed binary issues no HTTPS request before its dispatch.
struct ServiceSandbox {
    /// @brief Disposable sandbox root.
    _dir: TempDir,
    /// @brief Isolated `$HOME`.
    home: PathBuf,
    /// @brief Isolated `$XDG_RUNTIME_DIR`.
    runtime_dir: PathBuf,
}

impl ServiceSandbox {
    /// @brief Build the sandbox with the version check disabled.
    /// @param tag Scenario label of the sandbox directory.
    /// @return Sandbox with created directories and configuration.
    fn new(tag: &str) -> Self {
        let dir = TempDir::new(tag);
        let home = dir.path().join("home");
        let runtime_dir = dir.path().join("runtime");
        fs::create_dir_all(&home).expect("create isolated home");
        fs::create_dir_all(&runtime_dir).expect("create isolated runtime dir");
        write_config(&home, VERSION_CHECK_DISABLED);
        Self {
            _dir: dir,
            home,
            runtime_dir,
        }
    }

    /// @brief Isolated `$HOME`.
    /// @return Home directory path.
    fn home(&self) -> &Path {
        &self.home
    }

    /// @brief Isolated `$XDG_RUNTIME_DIR`.
    /// @return Runtime directory path.
    fn runtime_dir(&self) -> &Path {
        &self.runtime_dir
    }

    /// @brief Expected PID file path for one location.
    /// @param location Location selected by the scenario.
    /// @return PID file path derived from the sandbox paths.
    fn pid_file(&self, location: PidFileLocation) -> PathBuf {
        match location {
            PidFileLocation::RuntimeDir => self.runtime_dir.join(PID_FILE_NAME),
            PidFileLocation::HomeCache => self
                .home
                .join(".cache")
                .join("eastronsdmmonitor")
                .join(PID_FILE_NAME),
        }
    }
}

/// @brief PID file location selected by a scenario (REQ-064).
/// @details `RuntimeDir` exports the isolated `$XDG_RUNTIME_DIR`;
///          `HomeCache` leaves it unset so the service falls back to the
///          cache directory of the isolated `$HOME`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PidFileLocation {
    /// @brief `$XDG_RUNTIME_DIR/eastronsdmmonitor.pid`.
    RuntimeDir,
    /// @brief `$HOME/.cache/eastronsdmmonitor/eastronsdmmonitor.pid`.
    HomeCache,
}

/// @brief Write the global configuration file inside an isolated home.
/// @param home Isolated home directory.
/// @param payload_text Configuration JSON text.
fn write_config(home: &Path, payload_text: &str) {
    let path = config::config_path(home);
    fs::create_dir_all(path.parent().expect("configuration parent directory"))
        .expect("create configuration directory");
    fs::write(&path, payload_text).expect("write configuration file");
}

// ---------------------------------------------------------------------------
// Loopback guard and HTTP client
// ---------------------------------------------------------------------------

/// @brief RAII guard holding `SERVICE_GUARD` for one scenario.
/// @details Acquired before the loopback endpoints are probed; released on drop.
struct PortGuard;

impl PortGuard {
    /// @brief Acquire the process-wide guard, waiting for competing scenarios.
    /// @return Guard releasing the exclusion on drop.
    fn acquire() -> Self {
        while SERVICE_GUARD
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            thread::sleep(POLL_INTERVAL);
        }
        PortGuard
    }
}

impl Drop for PortGuard {
    /// @brief Release the process-wide guard.
    fn drop(&mut self) {
        SERVICE_GUARD.store(false, Ordering::SeqCst);
    }
}

#[cfg(target_os = "linux")]
/// @brief Report whether the default loopback HTTP endpoint is free to bind.
/// @details Binds and immediately releases the endpoint; a bind failure means
///          an external process occupies the endpoint.
/// @return `true` when the endpoint can be bound.
#[must_use]
fn loopback_endpoints_free() -> bool {
    TcpListener::bind(HTTP_ENDPOINT).is_ok()
}

#[cfg(target_os = "linux")]
/// @brief Skip the calling scenario when the loopback HTTP endpoint is occupied.
/// @details Mirrors the installed-only condition of the ShellCheck phase of
///          the existing suite: prints `SKIP:` on stderr and returns `false`.
/// @return `true` when the scenario may run.
fn require_loopback_endpoints() -> bool {
    if loopback_endpoints_free() {
        return true;
    }
    eprintln!(
        "SKIP: loopback endpoint {HTTP_ENDPOINT} is in use; the service scenario cannot run."
    );
    false
}

/// @brief Parsed HTTP/1.1 response of the test client.
#[derive(Debug, Clone, PartialEq, Eq)]
struct HttpResponse {
    /// @brief Status code.
    status: u16,
    /// @brief Reason phrase.
    reason: String,
    /// @brief Header fields in reception order.
    headers: Vec<(String, String)>,
    /// @brief Response body bytes.
    body: Vec<u8>,
}

impl HttpResponse {
    /// @brief Return the first header value whose name matches case-insensitively.
    /// @param name Header field name.
    /// @return Trimmed header value, or `None` when absent.
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// @brief Decode the body as UTF-8 text.
    /// @return Body text.
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// @brief Parse the body as one JSON document.
    /// @return Parsed JSON value.
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).expect("response body is one JSON document")
    }
}

/// @brief Issue one HTTP/1.1 request over a fresh loopback connection.
/// @details Writes `METHOD TARGET HTTP/1.1` with `Host` and `Connection: close`,
///          reads the response until the peer closes, and parses it.
///          Complexity: O(response size).
/// @param endpoint `host:port` of the server.
/// @param method Request method.
/// @param target Request target.
/// @return Parsed response.
/// @exception io::Error On connection, write, read, or parse failure.
fn http_request(endpoint: &str, method: &str, target: &str) -> io::Result<HttpResponse> {
    http_request_with_body(endpoint, method, target, &[], &[])
}

/// @brief Issue one HTTP/1.1 request with optional extra headers and body bytes.
/// @param endpoint `host:port` of the server.
/// @param method Request method.
/// @param target Request target.
/// @param extra_headers Additional `(name, value)` header pairs.
/// @param body Raw request body bytes.
/// @return Parsed response.
fn http_request_with_body(
    endpoint: &str,
    method: &str,
    target: &str,
    extra_headers: &[(&str, &str)],
    body: &[u8],
) -> io::Result<HttpResponse> {
    let mut stream = TcpStream::connect(endpoint)?;
    stream.set_read_timeout(Some(CONNECTION_TIMEOUT))?;
    stream.set_write_timeout(Some(CONNECTION_TIMEOUT))?;
    write!(
        stream,
        "{method} {target} HTTP/1.1\r\nHost: {endpoint}\r\nConnection: close\r\n"
    )?;
    for (name, value) in extra_headers {
        write!(stream, "{name}: {value}\r\n")?;
    }
    if !body.is_empty() {
        write!(stream, "Content-Length: {}\r\n", body.len())?;
    }
    write!(stream, "\r\n")?;
    if !body.is_empty() {
        let _ = stream.write_all(body);
    }
    let mut bytes = Vec::new();
    match stream.read_to_end(&mut bytes) {
        Ok(_) => {}
        Err(err) if err.kind() == io::ErrorKind::ConnectionReset && !bytes.is_empty() => {}
        Err(err) => return Err(err),
    }
    parse_http_response(&bytes)
}

/// @brief Parse one HTTP/1.1 response into status, headers, and body.
/// @details Splits the head at the blank line, requires an `HTTP/1.0` or
///          `HTTP/1.1` status line, and keeps every `Name: value` field.
///          Complexity: O(response size).
/// @param bytes Raw response bytes.
/// @return Parsed response.
/// @exception io::Error When the response is malformed.
fn parse_http_response(bytes: &[u8]) -> io::Result<HttpResponse> {
    let split = bytes
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "blank line absent"))?;
    let head = std::str::from_utf8(&bytes[..split])
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let body = bytes[split + 4..].to_vec();
    let mut lines = head.split("\r\n");
    let mut fields = lines
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "status line absent"))?
        .splitn(3, ' ');
    let version = fields
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "HTTP version absent"))?;
    if version != "HTTP/1.1" && version != "HTTP/1.0" {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unsupported HTTP version {version}"),
        ));
    }
    let status = fields
        .next()
        .and_then(|field| field.parse().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "status code absent"))?;
    let reason = fields.next().unwrap_or_default().to_owned();
    let headers = lines
        .map(|line| {
            line.split_once(':')
                .map(|(name, value)| (name.to_owned(), value.trim().to_owned()))
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "malformed header field"))
        })
        .collect::<io::Result<Vec<_>>>()?;
    Ok(HttpResponse {
        status,
        reason,
        headers,
        body,
    })
}

// ---------------------------------------------------------------------------
// Service process harness
// ---------------------------------------------------------------------------

/// @brief Deployed binary running in `service` mode under one sandbox.
/// @details Spawns the binary with an empty environment holding only `$HOME`
///          and, when selected, `$XDG_RUNTIME_DIR`; drains the piped output
///          after the exit; kills a still-running binary on drop so a
///          panicking scenario never leaves a service behind.
#[cfg(target_os = "linux")]
struct ServiceProcess {
    /// @brief Child process handle.
    child: Child,
    /// @brief PID file path expected for the selected location.
    pid_file: PathBuf,
    /// @brief Standard output drained after the exit.
    stdout: String,
    /// @brief Standard error drained after the exit.
    stderr: String,
}

#[cfg(target_os = "linux")]
impl ServiceProcess {
    /// @brief Spawn the service binary under the sandbox.
    /// @details `env_clear` removes every inherited variable, so the process
    ///          sees exactly the isolated `$HOME` and the selected runtime
    ///          directory. Complexity: O(1).
    /// @param sandbox Isolated directories and configuration.
    /// @param location PID file location selected for the scenario.
    /// @return Running service process.
    fn spawn(sandbox: &ServiceSandbox, location: PidFileLocation) -> Self {
        let mut command = Command::new(SERVICE_BINARY);
        command
            .arg(SERVICE_SUBCOMMAND)
            .env_clear()
            .env("HOME", sandbox.home())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if location == PidFileLocation::RuntimeDir {
            command.env("XDG_RUNTIME_DIR", sandbox.runtime_dir());
        }
        let child = command.spawn().expect("spawn the service binary");
        Self {
            child,
            pid_file: sandbox.pid_file(location),
            stdout: String::new(),
            stderr: String::new(),
        }
    }

    /// @brief Process identifier of the service.
    /// @return PID of the child process.
    fn pid(&self) -> u32 {
        self.child.id()
    }

    /// @brief Deliver one signal to the service process.
    /// @details `kill(2)` on the child PID; the call must succeed.
    /// @param signal Signal number.
    fn send_signal(&self, signal: c_int) {
        // SAFETY: `kill` sends a signal to the owned child process and has no
        // memory-safety preconditions.
        let result = unsafe { kill(self.child.id() as libc::pid_t, signal) };
        assert_eq!(result, 0, "kill({signal}) must reach the service process");
    }

    /// @brief Block until the default HTTP endpoint answers the status document.
    /// @details Delegates to `wait_ready_on(HTTP_ENDPOINT)`.
    /// @return First status document.
    fn wait_ready(&mut self) -> Value {
        self.wait_ready_on(HTTP_ENDPOINT)
    }

    /// @brief Block until an arbitrary REST endpoint answers the status document.
    /// @details Polls `GET /api/status` every `POLL_INTERVAL` until the status
    ///          is `200` or `READY_TIMEOUT` elapses; an early exit or a
    ///          timeout fails with the collected standard error.
    /// @param endpoint Target `host:port` to probe.
    /// @return First status document.
    fn wait_ready_on(&mut self, endpoint: &str) -> Value {
        let deadline = Instant::now() + READY_TIMEOUT;
        loop {
            if let Ok(response) = http_request(endpoint, "GET", STATUS_PATH) {
                if response.status == 200 {
                    return response.json();
                }
            }
            if let Ok(Some(status)) = self.child.try_wait() {
                self.collect_output();
                panic!(
                    "service exited early with {status}; stderr:\n{}",
                    self.stderr
                );
            }
            assert!(
                Instant::now() < deadline,
                "service not ready on {endpoint} within {READY_TIMEOUT:?}; stderr:\n{}",
                self.terminate_and_collect().1
            );
            thread::sleep(POLL_INTERVAL);
        }
    }

    /// @brief Fetch the current status document.
    /// @details One request; a non-`200` answer fails the scenario.
    /// @return Status document.
    fn status(&self) -> Value {
        let response = http_request(HTTP_ENDPOINT, "GET", STATUS_PATH).expect("status request");
        assert_eq!(response.status, 200, "status document must answer 200");
        response.json()
    }

    /// @brief Poll the default HTTP status document until a predicate holds.
    /// @details Delegates to `wait_status_on(HTTP_ENDPOINT, predicate)`.
    /// @param predicate Acceptance predicate over the document.
    /// @return First accepted status document.
    fn wait_status(&mut self, predicate: impl Fn(&Value) -> bool) -> Value {
        self.wait_status_on(HTTP_ENDPOINT, predicate)
    }

    /// @brief Poll an arbitrary REST status document until a predicate holds.
    /// @details Retries connection failures (the REST slot may be rebinding)
    ///          until the predicate holds or `READY_TIMEOUT` elapses.
    /// @param endpoint Target `host:port` to probe.
    /// @param predicate Acceptance predicate over the document.
    /// @return First accepted status document.
    fn wait_status_on(&mut self, endpoint: &str, predicate: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + READY_TIMEOUT;
        loop {
            if let Ok(response) = http_request(endpoint, "GET", STATUS_PATH) {
                if response.status == 200 {
                    let status = response.json();
                    if predicate(&status) {
                        return status;
                    }
                }
            }
            assert!(
                Instant::now() < deadline,
                "status document on {endpoint} did not reach the expected state within {READY_TIMEOUT:?}"
            );
            thread::sleep(POLL_INTERVAL);
        }
    }

    /// @brief Block until the service exits after a signal.
    /// @details Polls `try_wait` every `POLL_INTERVAL`; a process still alive
    ///          at the deadline is killed and the scenario fails with the
    ///          collected standard error. Complexity: O(timeout / poll).
    /// @param timeout Maximum wait.
    /// @return Exit status of the terminated process.
    fn wait_exit(&mut self, timeout: Duration) -> ExitStatus {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = self.child.try_wait().expect("poll the service process") {
                self.collect_output();
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "service process {} did not exit within {timeout:?}; stderr:\n{}",
                self.child.id(),
                self.terminate_and_collect().1
            );
            thread::sleep(POLL_INTERVAL);
        }
    }

    /// @brief Read the piped output after the process exited.
    /// @details Both pipes reach EOF once the child exited.
    fn collect_output(&mut self) {
        if let Some(mut stdout) = self.child.stdout.take() {
            let _ = stdout.read_to_string(&mut self.stdout);
        }
        if let Some(mut stderr) = self.child.stderr.take() {
            let _ = stderr.read_to_string(&mut self.stderr);
        }
    }

    /// @brief Kill a hung process and collect its output.
    /// @details Diagnostic path of the deadline assertions; returns the
    ///          collected standard error.
    /// @return `(exit status, standard error)` after the kill.
    fn terminate_and_collect(&mut self) -> (ExitStatus, String) {
        let _ = self.child.kill();
        let status = self.child.wait().expect("reap the killed service");
        self.collect_output();
        (status, self.stderr.clone())
    }
}

#[cfg(target_os = "linux")]
impl Drop for ServiceProcess {
    /// @brief Kill a service still running when a scenario ends.
    /// @details Runs after a panic too, so no scenario leaves a process behind.
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// @brief Hold one connection open with a request head that never completes.
/// @details Writes the request line and the name of one header, then one further byte of the
///          header value every `DRIP_INTERVAL` until `release` is set (or the peer closes);
///          the receiving server keeps reading the head meanwhile. Complexity: O(duration).
/// @param endpoint `host:port` of the server.
/// @param head Partial request head without its blank line.
/// @param release Flag ending the stall.
/// @return Handle of the stall thread.
#[cfg(target_os = "linux")]
fn drip(endpoint: &str, head: &str, release: Arc<AtomicBool>) -> thread::JoinHandle<()> {
    let endpoint = endpoint.to_owned();
    let head = head.to_owned();
    thread::spawn(move || {
        let Ok(mut stream) = TcpStream::connect(&endpoint) else {
            return;
        };
        let _ = stream.write_all(head.as_bytes());
        while !release.load(Ordering::SeqCst) {
            thread::sleep(DRIP_INTERVAL);
            if stream.write_all(b"a").is_err() {
                break;
            }
        }
    })
}

/// @brief End a stall and wait for its thread.
/// @details Sets the release flag, then joins the stall thread.
/// @param release Flag of the stall.
/// @param stall Handle returned by `drip`.
#[cfg(target_os = "linux")]
fn end_stall(release: &AtomicBool, stall: thread::JoinHandle<()>) {
    release.store(true, Ordering::SeqCst);
    stall.join().expect("stall thread");
}

/// @brief Assert the exact exit code of a terminated service process.
/// @details A process terminated by a signal has no code and fails the
///          assertion, which proves a graceful exit.
/// @param status Exit status of the process.
/// @param expected Expected exit code.
fn assert_exit_code(status: ExitStatus, expected: i32) {
    assert_eq!(
        status.code(),
        Some(expected),
        "exit status {status} must carry code {expected}"
    );
}

/// @brief Assert the common response policy of both servers (REQ-076).
/// @param response Response to inspect.
/// @param status Expected status code.
/// @param content_type Expected `Content-Type` value, or `None` to skip the check.
fn assert_response_policy(
    response: &HttpResponse,
    status: u16,
    content_type: Option<&str>,
) {
    assert_eq!(response.status, status, "unexpected status: {response:?}");
    assert_eq!(
        response.header("Cache-Control"),
        Some("no-store"),
        "Cache-Control: no-store is mandatory: {response:?}"
    );
    if let Some(content_type) = content_type {
        assert_eq!(
            response.header("Content-Type"),
            Some(content_type),
            "unexpected content type: {response:?}"
        );
    }
}

/// @brief Assert the shape of a status document served by a ready service.
/// @details Member order `application`, `threads`, `time`, `system`
///          (REQ-071, DES-124); the nine `application` members (REQ-073);
///          four thread entries in registry order with the six thread members
///          (REQ-072); the CPU and memory members (REQ-074).
/// @param status Status document.
/// @param pid PID of the serving process.
/// @param http_state Expected state of every implemented slot.
fn assert_status_document_shape(status: &Value, pid: u32, http_state: &str) {
    let members: Vec<&str> = status
        .as_object()
        .expect("status document is a JSON object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(members, ["application", "threads", "time", "system"]);
    let application = &status["application"];
    for member in [
        "name",
        "version",
        "pid",
        "state",
        "started_at",
        "uptime_seconds",
        "reloads",
        "soft_restarts",
        "configuration",
    ] {
        assert!(application.get(member).is_some(), "application.{member} absent");
    }
    assert_eq!(application["name"], "eastronsdmmonitor");
    assert_eq!(application["version"], VERSION);
    assert_eq!(application["pid"], pid);
    let threads = status["threads"].as_array().expect("threads is an array");
    let ids: Vec<&str> = threads
        .iter()
        .map(|thread| thread["id"].as_str().expect("thread id"))
        .collect();
    let states: Vec<&str> = threads
        .iter()
        .map(|thread| thread["state"].as_str().expect("thread state"))
        .collect();
    assert_eq!(
        ids,
        [
            "http-server",
            "data-capture-monitoring",
            "alerting",
            "auto-update"
        ]
    );
    assert_eq!(states, [http_state, http_state, http_state, http_state]);
    for thread in threads {
        for member in ["id", "name", "state", "since", "requests", "detail"] {
            assert!(thread.get(member).is_some(), "thread.{member} absent");
        }
    }
    assert!(
        status["time"]["utc"].as_str().is_some_and(|utc| utc.ends_with('Z')),
        "time.utc must be an ISO-8601 UTC timestamp"
    );
    let epoch = status["time"]["epoch"].as_i64().expect("time.epoch integer");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after the epoch")
        .as_secs() as i64;
    assert!(epoch.abs_diff(now) < 120, "time.epoch {epoch} must track the clock");
    let system = &status["system"];
    let usage = system["cpu"]["usage_percent"].as_f64().expect("cpu usage");
    assert!((0.0..=100.0).contains(&usage), "cpu usage {usage} out of range");
    assert!(system["cpu"]["count"].as_u64().is_some_and(|count| count >= 1));
    let load = system["cpu"]["load_average"].as_array().expect("load average array");
    assert_eq!(load.len(), 3);
    let total = system["memory"]["total_bytes"].as_u64().expect("memory total");
    let used = system["memory"]["used_bytes"].as_u64().expect("memory used");
    let available = system["memory"]["available_bytes"].as_u64().expect("memory available");
    assert!(total > 0 && used <= total && available <= total);
}

/// @brief Return the `since` timestamps of the first two implemented slots.
/// @param status Status document.
/// @return `(http-server since, data-capture-monitoring since)`.
fn implemented_slot_since(status: &Value) -> (String, String) {
    let threads = status["threads"].as_array().expect("threads is an array");
    (
        threads[0]["since"].as_str().expect("http-server since").to_owned(),
        threads[1]["since"]
            .as_str()
            .expect("data-capture-monitoring since")
            .to_owned(),
    )
}

// ---------------------------------------------------------------------------
// L0: atomic helpers
// ---------------------------------------------------------------------------

/// @brief TST-046 (REQ-054): the `service` subcommand predicate accepts only
///        the single word.
/// @details expected_output = `true` for `["service"]`; `false` for an empty
///          vector, a flag-like word, extra operands, and the help flag;
///          expected_exception = none.
#[test]
fn test_service_subcommand_predicate_selects_only_the_single_word() {
    let word = || SERVICE_SUBCOMMAND.to_owned();
    assert!(is_service_invocation(&[word()]));
    assert!(!is_service_invocation(&[]));
    assert!(!is_service_invocation(&["--service".to_owned()]));
    assert!(!is_service_invocation(&[word(), "--help".to_owned()]));
    assert!(!is_service_invocation(&["--help".to_owned(), word()]));
    assert!(!is_service_invocation(&["Service".to_owned()]));
    assert_eq!(SERVICE_SUBCOMMAND, "service");
}

/// @brief TST-046, TST-047, TST-049, TST-051 (supporting contract): the
///        service constants equal the SRS literals.
/// @details expected_output = exit statuses `0`, `2`, `3`; grace period of
///          10 s; four slots in registry order; endpoints and REST port of
///          CTN-015; expected_exception = none.
#[test]
fn test_service_constants_match_srs_literals() {
    assert_eq!(EXIT_OK, 0);
    assert_eq!(EXIT_ALREADY_RUNNING, 2);
    assert_eq!(EXIT_HARD_RESTART, 3);
    assert_eq!(SHUTDOWN_GRACE, Duration::from_secs(10));
    let ids: Vec<&str> = SlotId::ALL.iter().map(|slot| slot.id()).collect();
    assert_eq!(
        ids,
        [
            "http-server",
            "data-capture-monitoring",
            "alerting",
            "auto-update"
        ]
    );
    assert_eq!(HTTP_LISTEN_ENDPOINT, HTTP_ENDPOINT);
    assert_eq!(STATUS_PATH, "/api/status");
}

/// @brief TST-050 (REQ-070, supporting contract): the in-tree request parser
///        accepts a strict head and rejects malformed ones.
/// @details expected_output = method, target, query-less path, and headers of
///          a well-formed head; `Err` for an empty head, a three-field
///          violation, an unsupported version, and a header without a colon;
///          expected_exception = `Err(reason)`.
#[test]
fn test_parse_request_accepts_strict_head_and_rejects_malformed() {
    let head = b"GET /index.html?v=1 HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: *\r\n\r\n";
    let request = parse_request(head).expect("well-formed head parses");
    assert_eq!(request.method, "GET");
    assert_eq!(request.target, "/index.html?v=1");
    assert_eq!(request.path(), "/index.html");
    assert_eq!(request.header("accept"), Some("*"));
    assert_eq!(request.header("host"), Some("127.0.0.1"));
    assert_eq!(request.header("missing"), None);
    assert!(parse_request(b"\r\n\r\n").is_err(), "empty request line");
    assert!(parse_request(b"GET /\r\n\r\n").is_err(), "missing HTTP version");
    assert!(parse_request(b"GET / HTTP/2.0\r\n\r\n").is_err(), "unsupported version");
    assert!(parse_request(b"POST /api/status HTTP/1.1\r\nbroken\r\n\r\n").is_err());
    assert!(parse_request(b"GET / HTTP/1.1\r\nHost: x\nAccept: *\n\n").is_ok(), "LF endings");
}

// ---------------------------------------------------------------------------
// L3: deployed binary in service mode (loopback endpoints serialized)
// ---------------------------------------------------------------------------

/// @brief TST-046 (REQ-054, REQ-063, REQ-064): the PID file of a service
///        started with the `service` subcommand holds the process identifier.
/// @details AAA arrange: sandbox with the version check disabled, guard
///          acquired, endpoints probed; act: spawn `service` with the isolated
///          `$XDG_RUNTIME_DIR`, wait for `/api/status`; assert: the PID file
///          equals `<child pid>\n`, the status document names the child PID,
///          and `SIGTERM` yields exit `0` with the PID file removed.
///          expected_output = PID file content and status document;
///          expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_service_pid_file_records_process_pid_in_runtime_dir() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("pid-runtime");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    let status = service.wait_ready();
    let recorded = fs::read_to_string(&service.pid_file).expect("PID file exists while running");
    assert_eq!(recorded, format!("{}\n", service.pid()));
    assert_status_document_shape(&status, service.pid(), "running");
    assert_eq!(status["application"]["reloads"], 0);
    assert_eq!(status["application"]["soft_restarts"], 0);
    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
    assert!(!service.pid_file.exists(), "PID file removed at exit");
}

/// @brief TST-046 (REQ-064 boundary): without `$XDG_RUNTIME_DIR` the PID file
///        moves to the cache directory of the home directory.
/// @details expected_output = `$HOME/.cache/eastronsdmmonitor/eastronsdmmonitor.pid`
///          holding the child PID and no file under the runtime directory;
///          exit `0` after `SIGTERM`; expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_service_pid_file_falls_back_to_home_cache_without_runtime_dir() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("pid-home");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::HomeCache);
    service.wait_ready();
    let recorded = fs::read_to_string(&service.pid_file).expect("fallback PID file exists");
    assert_eq!(recorded, format!("{}\n", service.pid()));
    assert!(
        !sandbox.pid_file(PidFileLocation::RuntimeDir).exists(),
        "no PID file under the runtime directory"
    );
    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
    assert!(!service.pid_file.exists(), "fallback PID file removed at exit");
}

/// @brief TST-059 (REQ-089, REQ-091, REQ-095, REQ-097): two addressed meters share one RTU
///        session, publish scaled sums, and the retained readings survive a restart.
/// @details expected_output = one scripted sweep supplies fourteen responses per meter over a
///          single accepted connection; a valid exception leaves one field unavailable; the
///          totals equal the sum of the two meters; the checkpoint exists before the stop; after
///          a restart without the gateway the restored totals equal the published ones and the
///          error text appears; expected_exception = none.
/// @satisfies REQ-089 REQ-090 REQ-091 REQ-094 REQ-095 REQ-097 TST-059
#[test]
#[cfg(target_os = "linux")]
fn test_capture_two_meters_and_restore() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() { return; }
    let sandbox = ServiceSandbox::new("capture");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    let mut config: Value = serde_json::from_str(VERSION_CHECK_DISABLED).unwrap();
    config["capture"] = serde_json::json!({"devices":format!("{socket}/1,{socket}/3"), "poll-seconds":"60", "save-seconds":"1"});
    write_config(sandbox.home(), &config.to_string());
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(CONNECTION_TIMEOUT)).unwrap();
        for unit in [1, 3] {
            for register in [0_u16, 6, 12, 18, 24, 30, 36, 70, 72, 74, 76, 78, 342, 344] {
                let mut request = [0; 8];
                stream.read_exact(&mut request).unwrap();
                let [hi, lo] = register.to_be_bytes();
                assert_eq!(request[..6], [unit, 4, hi, lo, 0, 2]);
                let response: &[u8] = match (unit, register) {
                    (1, _) => &[1, 4, 4, 63, 160, 0, 0, 247, 178],
                    (3, 36) => &[3, 132, 2, 99, 1],
                    _ => &[3, 4, 4, 64, 32, 0, 0, 204, 78],
                };
                stream.write_all(&response[..2]).unwrap();
                stream.write_all(&response[2..]).unwrap();
            }
        }
    });
    service.wait_ready();
    let status = service.wait_status(|s| s["application"]["meters"]["totals"]["Active power"] == 3.75);
    let view = &status["application"]["meters"];
    assert_eq!(view["devices"][0]["values"]["Current"], 1.25);
    assert_eq!(view["devices"][1]["values"]["Current"], 2.5);
    assert!(view["devices"][1]["values"]["Phase angle"].is_null());
    assert_eq!(view["totals"]["Current"], 3.75);
    assert_eq!(view["totals"]["Imported active energy"], 3750.0);
    assert!(view["totals"].get("Voltage").is_none());
    server.join().unwrap();
    let dir = sandbox.home().join(".cache/eastronsdmmonitor");
    let has_shard = |path: &Path| {
        fs::read_dir(path).is_ok_and(|entries| {
            entries.flatten().any(|entry| {
                entry.path().extension().and_then(|ext| ext.to_str()) == Some("v1")
            })
        })
    };
    let deadline = Instant::now() + READY_TIMEOUT;
    while !has_shard(&dir) && Instant::now() < deadline { thread::sleep(POLL_INTERVAL); }
    assert!(has_shard(&dir), "periodic save before shutdown under ~/.cache/eastronsdmmonitor");
    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    service.wait_ready();
    let restored = service.wait_status(|s| s["application"]["meters"]["devices"][0]["error"].is_string());
    assert_eq!(restored["application"]["meters"]["totals"], view["totals"]);
    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
}

/// @brief TST-064, TST-065 (REQ-109, REQ-111, REQ-112): REST `/api/status` exposes
///        `application.alerting` with all configured fields, redacts Pushover credentials in
///        `application.configuration`, and reloads alerting and debug settings on `SIGHUP`.
/// @details expected_output = `pushover-token` and `pushover-user` equal `"***"` in
///          `application.configuration`; `application.alerting.pushover.configured == true`,
///          `state == "normal"`, `threads[3].state == "running"`; after `SIGHUP`, updated
///          `threshold-watts` and `logging:debug` appear in `/api/status`; expected_exception = none.
/// @satisfies REQ-109 REQ-111 REQ-112 TST-064 TST-065
#[test]
#[cfg(target_os = "linux")]
fn test_service_rest_exposes_alerting_and_redacts_pushover_secrets() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("alerting-rest");
    let mut cfg: Value = serde_json::from_str(VERSION_CHECK_DISABLED).unwrap();
    cfg["alerting"] = serde_json::json!({
        "check-seconds": "15",
        "threshold-watts": "3600",
        "hysteresis-seconds": "60",
        "prolonged-threshold-watts": "2970",
        "prolonged-minutes": "144",
        "prolonged-hysteresis-seconds": "60",
        "pushover-token": "secret-app-token",
        "pushover-user": "secret-user-key",
        "pushover-priority": "1",
        "alarm-device": "127.0.0.1:19999/5",
        "alarm-coil": "0"
    });
    cfg["logging"] = serde_json::json!({
        "debug": "yes",
        "debug-sections": "alerting,modbus"
    });
    write_config(sandbox.home(), &cfg.to_string());

    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    service.wait_ready();
    let status = service.wait_status(|s| s["application"]["alerting"].is_object());
    assert_status_document_shape(&status, service.pid(), "running");
    assert_eq!(
        status["application"]["configuration"]["alerting"]["pushover-token"],
        "***"
    );
    assert_eq!(
        status["application"]["configuration"]["alerting"]["pushover-user"],
        "***"
    );
    assert_eq!(status["application"]["configuration"]["logging"]["debug"], "yes");
    assert_eq!(status["application"]["alerting"]["state"], "normal");
    assert_eq!(status["application"]["alerting"]["threshold_watts"], 3600);
    assert_eq!(status["application"]["alerting"]["prolonged"]["state"], "normal");
    assert_eq!(status["application"]["alerting"]["prolonged"]["threshold_watts"], 2970);
    assert_eq!(status["application"]["alerting"]["prolonged"]["minutes"], 144);
    assert_eq!(status["application"]["alerting"]["prolonged"]["hysteresis_seconds"], 60);
    assert_eq!(status["application"]["alerting"]["pushover"]["configured"], true);
    assert_eq!(status["application"]["alerting"]["physical_alarm"]["configured"], true);
    assert_eq!(
        status["application"]["alerting"]["physical_alarm"]["device"],
        "127.0.0.1:19999/5"
    );
    assert_eq!(
        status["application"]["configuration"]["capture"]["peak-hold-seconds"],
        "600"
    );
    assert_eq!(status["application"]["peak_power"]["window_seconds"], 600);
    assert!(status["application"]["peak_power"].get("watts").is_some());
    assert!(status["application"]["peak_power"].get("epoch").is_some());

    cfg["alerting"]["threshold-watts"] = serde_json::json!("3800");
    cfg["logging"]["debug"] = serde_json::json!("no");
    cfg["capture"] = serde_json::json!({ "peak-hold-seconds": "120" });
    write_config(sandbox.home(), &cfg.to_string());
    service.send_signal(SIGHUP);
    let updated = service.wait_status(|s| {
        s["application"]["reloads"] == 1
            && s["application"]["alerting"]["threshold_watts"] == 3800
            && s["application"]["configuration"]["logging"]["debug"] == "no"
            && s["application"]["configuration"]["capture"]["peak-hold-seconds"] == "120"
            && s["application"]["peak_power"]["window_seconds"] == 120
    });
    assert_eq!(
        updated["application"]["configuration"]["alerting"]["pushover-token"],
        "***"
    );
    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
}

/// @brief TST-047 (REQ-056): `SIGTERM` stops every runner thread softly.
/// @details expected_output = exit status `0` (a code, not a signal
///          termination) within `EXIT_TIMEOUT`, PID file removed, empty
///          standard error; expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_service_sigterm_stops_softly_with_exit_zero_and_removes_pid_file() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("sigterm");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    service.wait_ready();
    assert!(service.pid_file.exists());
    service.send_signal(SIGTERM);
    let started = Instant::now();
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
    assert!(
        started.elapsed() < SHUTDOWN_GRACE,
        "the soft stop must complete within the grace period"
    );
    assert!(!service.pid_file.exists());
    assert!(service.stderr.is_empty(), "stderr:\n{}", service.stderr);
}

/// @brief TST-047 (REQ-057): `SIGINT` behaves like `SIGTERM`.
/// @details expected_output = exit status `0`, PID file removed; expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_service_sigint_behaves_like_sigterm() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("sigint");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    service.wait_ready();
    service.send_signal(SIGINT);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
    assert!(!service.pid_file.exists());
    assert!(service.stderr.is_empty(), "stderr:\n{}", service.stderr);
}

/// @brief TST-047 (REQ-056, DES-114): `SIGTERM` joins every runner thread and exits
///        `0` well within the grace period while both servers hold stalled request heads and
///        the capture runner is inside meter transactions.
/// @details expected_output = exit status `0` in less than half of `SHUTDOWN_GRACE`, PID file
///          removed, empty standard error, the three implemented slots started before the
///          signal; expected_exception = none. Before the fix the `http-server` and
///          `rest-api` runners stayed blocked on the stalled heads until the grace period
///          expired, so the exit took the whole grace period and the threads were detached.
#[test]
#[cfg(target_os = "linux")]
fn test_service_sigterm_with_stalled_connections_exits_zero_within_grace() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let gateway = TcpListener::bind("127.0.0.1:0").expect("silent meter gateway");
    let sandbox = ServiceSandbox::new("sigterm-stalled");
    let mut configuration: Value = serde_json::from_str(VERSION_CHECK_DISABLED).expect("config");
    configuration["capture"] = serde_json::json!({
        "devices": format!("{}/1", gateway.local_addr().expect("gateway address")),
        "poll-seconds": "1",
    });
    write_config(sandbox.home(), &configuration.to_string());
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    let status = service.wait_ready();
    assert_eq!(
        status["threads"].as_array().expect("threads").len(),
        4
    );
    let release = Arc::new(AtomicBool::new(false));
    let api_stall = drip(
        HTTP_ENDPOINT,
        "GET /api/status HTTP/1.1\r\nHost: x\r\nX-Slow: ",
        Arc::clone(&release),
    );
    let http_stall = drip(HTTP_ENDPOINT, "GET / HTTP/1.1\r\nHost: x\r\nX-Slow: ", Arc::clone(&release));
    thread::sleep(Duration::from_millis(700));

    let started = Instant::now();
    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
    let elapsed = started.elapsed();
    end_stall(&release, api_stall);
    end_stall(&release, http_stall);
    assert!(
        elapsed < SHUTDOWN_GRACE / 2,
        "soft stop took {elapsed:?} while stalled heads were held; the grace period is {SHUTDOWN_GRACE:?}"
    );
    assert!(!service.pid_file.exists());
    assert!(service.stderr.is_empty(), "stderr:\n{}", service.stderr);
}

/// @brief TST-048 (REQ-058, REQ-059): `SIGHUP` reloads the configuration and
///        keeps the previous value when the file is invalid.
/// @details expected_output = reloads `0` with the check disabled; after a
///          valid rewrite and `SIGHUP`, reloads `1` with the check enabled;
///          after an invalid value and after an unknown section, reloads `3`
///          with the check still enabled; expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_service_sighup_reloads_configuration_and_keeps_previous_on_invalid_file() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("sighup");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    let status = service.wait_ready();
    let value = |status: &Value| {
        status["application"]["configuration"]["version_check"]["disable-version-check"]
            .as_str()
            .expect("disable-version-check value")
            .to_owned()
    };
    assert_eq!(value(&status), "yes");
    assert_eq!(status["application"]["reloads"], 0);

    write_config(sandbox.home(), VERSION_CHECK_ENABLED);
    service.send_signal(SIGHUP);
    let status = service.wait_status(|status| status["application"]["reloads"] == 1);
    assert_eq!(value(&status), "no");

    write_config(sandbox.home(), INVALID_VALUE_CONFIG);
    service.send_signal(SIGHUP);
    let status = service.wait_status(|status| status["application"]["reloads"] == 2);
    assert_eq!(value(&status), "no", "an invalid value keeps the previous configuration");

    write_config(sandbox.home(), UNKNOWN_SECTION_CONFIG);
    service.send_signal(SIGHUP);
    let status = service.wait_status(|status| status["application"]["reloads"] == 3);
    assert_eq!(value(&status), "no", "an unknown section keeps the previous configuration");
    assert_eq!(service.status()["application"]["state"], "running");

    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
}

/// @brief TST-048 (REQ-060): `SIGUSR1` restarts every runner thread inside
///        the same process.
/// @details expected_output = `soft_restarts` `1`, `http-server` and
///          `rest-api` `running` with new `since` timestamps, same PID, PID
///          file unchanged, reserved slots untouched; expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_service_sigusr1_restarts_threads_in_process() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("sigusr1");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    let status = service.wait_ready();
    let pid = service.pid();
    let (http_since, capture_since) = implemented_slot_since(&status);
    thread::sleep(TIMESTAMP_STEP);

    service.send_signal(SIGUSR1);
    let status = service.wait_status(|status| {
        status["application"]["soft_restarts"] == 1
            && status["threads"][0]["state"] == "running"
            && status["threads"][1]["state"] == "running"
    });
    assert_status_document_shape(&status, pid, "running");
    let (http_after, capture_after) = implemented_slot_since(&status);
    assert_ne!(http_after, http_since, "http-server restarted with a new start time");
    assert_ne!(
        capture_after, capture_since,
        "data-capture-monitoring restarted with a new start time"
    );
    assert_eq!(
        fs::read_to_string(&service.pid_file).expect("PID file still present"),
        format!("{pid}\n")
    );
    let after_restart = http_request(HTTP_ENDPOINT, "GET", STATUS_PATH)
        .expect("HTTP server answers /api/status after the soft restart");
    assert_eq!(after_restart.status, 200);

    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
}

/// @brief TST-049 (REQ-061): `SIGUSR2` performs the hard restart through exit
///        status `3`.
/// @details expected_output = exit status `3` within `EXIT_TIMEOUT` and PID
///          file removed; expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_service_sigusr2_exits_with_hard_restart_status() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("sigusr2");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    service.wait_ready();
    service.send_signal(SIGUSR2);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 3);
    assert!(!service.pid_file.exists(), "PID file removed before the hard restart exit");
}

/// @brief TST-050 (REQ-068 to REQ-070, REQ-076): both servers route the
///        mandated paths, content types, methods, and headers.
/// @details expected_output = `/` and `/index.html` `200 text/html`,
///          `/app.js` `200 application/javascript` with the REST port
///          substituted and no placeholder, `/api/status` `200
///          application/json` with CORS, `404` elsewhere, `405` with `Allow`
///          for `POST` and `DELETE`, `HEAD` without body, `OPTIONS` `204`,
///          `Cache-Control: no-store` everywhere; expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_service_http_and_rest_routes_content_types_and_headers() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("routes");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    service.wait_ready();

    let index = http_request(HTTP_ENDPOINT, "GET", INDEX_PATH).expect("GET /");
    assert_response_policy(&index, 200, Some("text/html; charset=utf-8"));
    assert!(index.text().contains("<script src=\"./app.js\"></script>"));
    assert!(index.text().contains("href=\"./manifest.webmanifest\""));
    let index_file = http_request(HTTP_ENDPOINT, "GET", INDEX_FILE_PATH).expect("GET /index.html");
    assert_response_policy(&index_file, 200, Some("text/html; charset=utf-8"));
    assert_eq!(index_file.body, index.body, "both paths serve the same document");
    let app_js = http_request(HTTP_ENDPOINT, "GET", APP_JS_PATH).expect("GET /app.js");
    assert_response_policy(&app_js, 200, Some("application/javascript; charset=utf-8"));
    let script = app_js.text();
    assert!(script.contains("const STATUS_URL = \"./api/status\";"), "relative proxy path");
    assert!(!script.contains("__REST_PORT__"), "no legacy port placeholder");
    assert!(!script.contains("18081"), "no hardcoded REST port");
    assert!(script.contains("POLL_INTERVAL_MS = 2000"), "application polls every two seconds");

    let sw_js = http_request(HTTP_ENDPOINT, "GET", "/sw.js").expect("GET /sw.js");
    assert_response_policy(&sw_js, 200, Some("application/javascript; charset=utf-8"));
    assert_eq!(sw_js.header("Service-Worker-Allowed"), Some("/"));

    let styles = http_request(HTTP_ENDPOINT, "GET", "/styles.css").expect("GET /styles.css");
    assert_response_policy(&styles, 200, Some("text/css; charset=utf-8"));

    let manifest = http_request(HTTP_ENDPOINT, "GET", "/manifest.webmanifest")
        .expect("GET /manifest.webmanifest");
    assert_response_policy(&manifest, 200, Some("application/manifest+json; charset=utf-8"));
    assert_eq!(manifest.json()["display"], "standalone");

    // Same-origin /api/* delegation on HTTP_ENDPOINT without wildcard CORS headers (DES-130, REQ-076)
    let status = http_request(HTTP_ENDPOINT, "GET", STATUS_PATH).expect("GET /api/status");
    assert_response_policy(&status, 200, Some("application/json; charset=utf-8"));
    assert_eq!(status.header("Access-Control-Allow-Origin"), None);

    let http_not_found = http_request(HTTP_ENDPOINT, "GET", "/nope").expect("GET /nope");
    assert_response_policy(&http_not_found, 404, None);
    let rest_not_found = http_request(HTTP_ENDPOINT, "GET", "/api/other").expect("GET /api/other");
    assert_response_policy(&rest_not_found, 404, None);
    assert_eq!(rest_not_found.header("Access-Control-Allow-Origin"), None);

    let post = http_request(HTTP_ENDPOINT, "POST", INDEX_PATH).expect("POST /");
    assert_response_policy(&post, 405, None);
    assert_eq!(post.header("Allow"), Some("GET, HEAD, OPTIONS"));
    let delete = http_request(HTTP_ENDPOINT, "DELETE", STATUS_PATH).expect("DELETE /api/status");
    assert_response_policy(&delete, 405, None);
    assert_eq!(delete.header("Allow"), Some("GET, HEAD, OPTIONS"));
    assert_eq!(delete.header("Access-Control-Allow-Origin"), None);

    let head = http_request(HTTP_ENDPOINT, "HEAD", INDEX_PATH).expect("HEAD /");
    assert_response_policy(&head, 200, Some("text/html; charset=utf-8"));
    assert!(head.body.is_empty(), "HEAD carries no body");
    assert_eq!(
        head.header("Content-Length"),
        Some(index.body.len().to_string()).as_deref()
    );
    let options = http_request(HTTP_ENDPOINT, "OPTIONS", STATUS_PATH).expect("OPTIONS /api/status");
    assert_response_policy(&options, 204, None);
    assert_eq!(options.header("Access-Control-Allow-Origin"), None);
    assert_eq!(options.header("Access-Control-Allow-Methods"), None);
    assert_eq!(options.header("Access-Control-Allow-Headers"), None);
    assert!(options.body.is_empty());

    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
}

/// @brief TST-066, TST-072 (DES-130, DES-134, REQ-068, REQ-070, REQ-076, REQ-114, REQ-115, REQ-117):
///        verifies embedded icon MIME/cache headers, bounded POST body parsing, oversize `413`
///        rejection, chunked `400` rejection, `/api/history`, and `/api/push/*` endpoints through
///        the same-origin HTTP server.
/// @satisfies DES-130 DES-134 REQ-068 REQ-070 REQ-076 REQ-114 REQ-115 REQ-117 TST-066 TST-072
#[test]
#[cfg(target_os = "linux")]
fn test_service_bounded_post_413_proxy_delegation_history_and_push_routes() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("pwa-api");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    service.wait_ready();

    // 1. All multi-format embedded icons serve with accurate MIME & immutable Cache-Control.
    for (asset_path, expected_mime) in [
        ("/favicon.ico", "image/x-icon"),
        ("/apple-touch-icon.png", "image/png"),
        ("/apple-touch-icon-precomposed.png", "image/png"),
        ("/icons/apple-touch-icon-180.png", "image/png"),
        ("/icons/apple-touch-icon-167.png", "image/png"),
        ("/icons/apple-touch-icon-152.png", "image/png"),
        ("/icons/favicon-16.png", "image/png"),
        ("/icons/favicon-32.png", "image/png"),
        ("/icons/icon-192.png", "image/png"),
        ("/icons/icon-512.png", "image/png"),
        ("/icons/icon-maskable-192.png", "image/png"),
        ("/icons/icon-maskable-512.png", "image/png"),
        ("/icons/badge-96.png", "image/png"),
        ("/icons/icon.svg", "image/svg+xml"),
        ("/icons/icon-maskable.svg", "image/svg+xml"),
    ] {
        let resp = http_request(HTTP_ENDPOINT, "GET", asset_path)
            .unwrap_or_else(|e| panic!("GET {asset_path}: {e}"));
        assert_eq!(resp.status, 200, "asset {asset_path}");
        assert_eq!(resp.header("Content-Type"), Some(expected_mime), "{asset_path}");
        assert_eq!(
            resp.header("Cache-Control"),
            Some("public, max-age=86400, immutable"),
            "{asset_path}"
        );
        assert!(!resp.body.is_empty(), "{asset_path} body non-empty");
    }

    // 2. GET /api/history on HTTP_ENDPOINT returns valid bucketed JSON (seconds and UTC month).
    let history = http_request(HTTP_ENDPOINT, "GET", "/api/history?from=1797152400&to=1797156000&bucket=300")
        .expect("GET /api/history");
    assert_response_policy(&history, 200, Some("application/json; charset=utf-8"));
    let hdoc = history.json();
    assert_eq!(hdoc["bucket_seconds"], 300);
    assert_eq!(hdoc["bucket_unit"], "seconds");
    assert!(hdoc["buckets"].is_array());

    let monthly_history = http_request(
        HTTP_ENDPOINT,
        "GET",
        "/api/history?from=1735689600&to=1767225600&bucket=month",
    )
    .expect("GET /api/history?bucket=month");
    assert_response_policy(&monthly_history, 200, Some("application/json; charset=utf-8"));
    let mdoc = monthly_history.json();
    assert_eq!(mdoc["bucket_unit"], "month");
    assert_eq!(mdoc["buckets"].as_array().map(Vec::len), Some(12));
    assert_eq!(
        mdoc["buckets"][1]["end"].as_i64().unwrap() - mdoc["buckets"][1]["start"].as_i64().unwrap(),
        28 * 86400
    );

    // Invalid history params -> 400
    let bad_history =
        http_request(HTTP_ENDPOINT, "GET", "/api/history?from=2000&to=1000").expect("bad history");
    assert_eq!(bad_history.status, 400);
    let bad_bucket = http_request(
        HTTP_ENDPOINT,
        "GET",
        "/api/history?from=1797152400&to=1797156000&bucket=week",
    )
    .expect("bad bucket");
    assert_eq!(bad_bucket.status, 400);

    // 3. Web Push endpoints + per-route 405 Allow header.
    let vapid = http_request(HTTP_ENDPOINT, "GET", "/api/push/vapid-public-key")
        .expect("GET /api/push/vapid-public-key");
    assert_response_policy(&vapid, 200, Some("application/json; charset=utf-8"));
    let vapid_json = vapid.json();
    assert_eq!(vapid_json["enabled"], true);
    assert!(vapid_json["public_key"].as_str().unwrap().len() >= 80);

    let wrong_method =
        http_request(HTTP_ENDPOINT, "GET", "/api/push/subscribe").expect("GET subscribe");
    assert_eq!(wrong_method.status, 405);
    assert_eq!(wrong_method.header("Allow"), Some("POST, OPTIONS"));

    // Invalid subscription body -> 400
    let bad_sub = http_request_with_body(
        HTTP_ENDPOINT,
        "POST",
        "/api/push/subscribe",
        &[("Content-Type", "application/json")],
        br#"{"endpoint":"http://localhost/bad","keys":{"p256dh":"x","auth":"y"}}"#,
    )
    .expect("POST bad subscribe");
    assert_eq!(bad_sub.status, 400);

    // Test push with 0 subscribers -> 200 sent=0
    let test_push = http_request_with_body(
        HTTP_ENDPOINT,
        "POST",
        "/api/push/test",
        &[("Content-Type", "application/json")],
        b"{}",
    )
    .expect("POST test push");
    assert_eq!(test_push.status, 200);
    assert_eq!(test_push.json()["sent"], 0);

    // 4. Oversize POST body (> 16 KiB) -> 413 Payload Too Large (REQ-070, REQ-114).
    let oversize = vec![b'a'; 20_000];
    let resp_413 = http_request_with_body(
        HTTP_ENDPOINT,
        "POST",
        "/api/push/subscribe",
        &[("Content-Type", "application/json")],
        &oversize,
    )
    .expect("oversize POST");
    assert_eq!(resp_413.status, 413);

    // 5. Unsupported Transfer-Encoding: chunked -> 400 Bad Request (REQ-114).
    let resp_chunked = http_request_with_body(
        HTTP_ENDPOINT,
        "POST",
        "/api/push/subscribe",
        &[("Transfer-Encoding", "chunked")],
        &[],
    )
    .expect("chunked POST");
    assert_eq!(resp_chunked.status, 400);

    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
}

/// @brief Exercise VAPID key loading and rotation through the running service.
/// @satisfies DES-132 REQ-058 REQ-109 REQ-119 TST-068
#[test]
#[cfg(target_os = "linux")]
fn test_service_vapid_rotation_and_registered_counts() {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    use eastronsdmmonitor::service::web_push::{generate_vapid_keypair, WebPushManager};
    use serde_json::json;

    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("vapid-rotation");
    let key_file = sandbox.home().join("vapid-key.der");
    let store_path = WebPushManager::default_store_path(sandbox.home());
    let (private_key, public_key) = generate_vapid_keypair().expect("generate test VAPID identity");
    fs::write(&key_file, URL_SAFE_NO_PAD.decode(&private_key).unwrap()).expect("write test key");
    let mut cfg = json!({
        "version_check": {"disable-version-check": "yes"},
        "web_push": {"vapid-private-key-file": "~/vapid-key.der"},
        "auto_update": {"enabled": "no"},
    });
    write_config(sandbox.home(), &cfg.to_string());

    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    service.wait_ready();
    let first = http_request(HTTP_ENDPOINT, "GET", "/api/push/vapid-public-key").unwrap().json();
    assert_eq!(first["public_key"], public_key);
    assert_eq!(first["subscription_count"], 0);

    let body = json!({
        "endpoint": "https://push.example.com/test-client",
        "keys": {"p256dh": public_key, "auth": URL_SAFE_NO_PAD.encode([0x42; 16])},
    });
    let subscribe = http_request_with_body(
        HTTP_ENDPOINT,
        "POST",
        "/api/push/subscribe",
        &[("Content-Type", "application/json"), ("X-Forwarded-Host", "monitor.example.com")],
        body.to_string().as_bytes(),
    )
    .expect("register test client");
    assert_eq!(subscribe.status, 200);
    let alerting_count = |status: &Value| {
        status["application"]["alerting"]["web_push"]["subscription_count"].as_u64()
    };
    let status = service.wait_status(|status| alerting_count(status) == Some(1));
    assert!(!status.to_string().contains(&private_key));
    assert!(!status.to_string().contains("https://push.example.com/test-client"));
    cfg["web_push"]["vapid-subject"] = json!("mailto:monitor@example.com");
    write_config(sandbox.home(), &cfg.to_string());
    service.send_signal(SIGHUP);
    let reloaded = service.wait_status(|status| status["application"]["reloads"] == 1);
    assert_eq!(reloaded["application"]["configuration"]["web_push"]["vapid-subject"], "");
    assert_eq!(alerting_count(&reloaded), Some(1));
    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);

    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    let status = service.wait_status(|status| alerting_count(status) == Some(1));
    assert_eq!(status["application"]["configuration"]["web_push"]["vapid-subject"],
        "mailto:monitor@example.com");
    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
    let saved = fs::read(&store_path).expect("read saved Web Push store before rotation");
    let store: Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(store["vapid"]["subject"], "https://monitor.example.com");

    fs::write(&key_file, b"invalid PKCS#8").expect("write invalid key");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 1);
    assert_eq!(fs::read(&store_path).unwrap(), saved);

    let (new_private_key, new_public_key) = generate_vapid_keypair().expect("generate replacement");
    fs::write(&key_file, URL_SAFE_NO_PAD.decode(new_private_key).unwrap()).unwrap();
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    service.wait_status(|status| alerting_count(status) == Some(0));
    let rotated = http_request(HTTP_ENDPOINT, "GET", "/api/push/vapid-public-key").unwrap().json();
    assert_eq!(rotated["public_key"], new_public_key);
    assert_eq!(rotated["subscription_count"], 0);
    let persisted: Value = serde_json::from_slice(&fs::read(&store_path).unwrap()).unwrap();
    assert_eq!(persisted["vapid"]["public_key"], new_public_key);
    assert_eq!(persisted["subscriptions"], json!([]));
    assert_eq!(fs::metadata(&store_path).unwrap().permissions().mode() & 0o777, 0o600);
    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
}

/// @brief TST-050 (REQ-071 to REQ-075): the status document exposes the
///        application, thread, time, and system members and refreshes the
///        metrics at most one second apart.
/// @details expected_output = document shape per `assert_status_document_shape`,
///          a `sampled_at` that changes after `TIMESTAMP_STEP`, and a
///          `requests` counter that grows with every served connection;
///          expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_service_status_document_members_and_metrics_refresh() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("status-document");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    let first = service.wait_ready();
    let pid = service.pid();
    assert_status_document_shape(&first, pid, "running");
    let sampled_at = first["system"]["sampled_at"].as_str().expect("sampled_at").to_owned();
    let requests = first["threads"][0]["requests"]
        .as_u64()
        .expect("http-server requests");

    thread::sleep(TIMESTAMP_STEP);
    let second = service.status();
    assert_status_document_shape(&second, pid, "running");
    assert_ne!(
        second["system"]["sampled_at"].as_str().expect("sampled_at"),
        sampled_at.as_str(),
        "metrics refresh at least once per second"
    );
    assert!(
        second["threads"][0]["requests"].as_u64().expect("requests") > requests,
        "every served connection is counted"
    );
    assert_eq!(second["application"]["pid"], pid);

    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
}

/// @brief TST-050 (REQ-075, DES-114): a request head stalled on each server delays neither
///        the other requests nor the system metrics refresh.
/// @details expected_output = `GET /api/status` and `GET /` answer `200` in less than
///          `STALLED_PEER_LATENCY` while a stalled head is held on each server, and
///          `system.sampled_at` advances between two status documents taken more than one
///          second apart; expected_exception = none. Before the fix each server served its
///          connections one at a time, so the stalled head blocked every later connection.
#[test]
#[cfg(target_os = "linux")]
fn test_service_stalled_head_does_not_block_requests_nor_metrics_refresh() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("stalled-head");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    service.wait_ready();
    let release = Arc::new(AtomicBool::new(false));
    let api_stall = drip(
        HTTP_ENDPOINT,
        "GET /api/status HTTP/1.1\r\nHost: x\r\nX-Slow: ",
        Arc::clone(&release),
    );
    let http_stall = drip(HTTP_ENDPOINT, "GET / HTTP/1.1\r\nHost: x\r\nX-Slow: ", Arc::clone(&release));
    thread::sleep(Duration::from_millis(700));

    let started = Instant::now();
    let first = service.status();
    let status_latency = started.elapsed();
    let started = Instant::now();
    let index = http_request(HTTP_ENDPOINT, "GET", INDEX_PATH).expect("GET / behind a stalled head");
    let index_latency = started.elapsed();
    end_stall(&release, api_stall);
    end_stall(&release, http_stall);
    assert_eq!(index.status, 200);
    assert!(
        status_latency < STALLED_PEER_LATENCY && index_latency < STALLED_PEER_LATENCY,
        "status {status_latency:?}, index {index_latency:?} behind stalled heads"
    );
    thread::sleep(TIMESTAMP_STEP);
    thread::sleep(TIMESTAMP_STEP);
    let second = service.status();
    assert_ne!(
        second["system"]["sampled_at"], first["system"]["sampled_at"],
        "system metrics must refresh while a request head is stalled"
    );
    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
}

/// @brief Runner that polls its stop token every 10 ms and leaves `delay` after the stop.
#[cfg(target_os = "linux")]
struct SlowRunner(Duration);

#[cfg(target_os = "linux")]
impl Service for SlowRunner {
    /// @brief Poll the stop token, then delay the exit by the configured duration.
    /// @param context Execution context of the current run, consumed by the runner.
    /// @return `Ok(())` after the delayed exit.
    fn run(&self, context: ServiceContext) -> Result<(), ServiceError> {
        while !context.stop.is_stopped() {
            thread::sleep(Duration::from_millis(10));
        }
        thread::sleep(self.0);
        Ok(())
    }
}

/// @brief REQ-056 (DES-114 violation report): `Supervisor::stop_all` joins every runner
///        thread; a thread that exceeds the grace period is reported in `timed_out` and is
///        still joined before the call returns.
/// @details expected_output = `joined == 0`, `timed_out == [http-server]`, a call lasting at
///          least the exit delay of the runner, no running handle afterwards, and the slot
///          `stopped` (the board receives the exit of the joined thread); expected_exception =
///          none. Before the fix the thread was detached at the deadline and the slot was marked
///          `failed`.
#[test]
#[cfg(target_os = "linux")]
fn test_supervisor_joins_runner_thread_even_past_the_grace() {
    let board = Arc::new(ServiceBoard::new(0));
    let logger = Arc::new(SyslogLogger::open("eastronsdmmonitor-test"));
    let configuration = Arc::new(RwLock::new(EffectiveConfig {
        schema: config::default_config(),
        source_path: PathBuf::new(),
        loaded_at_epoch: 0,
    }));
    let metrics = Arc::new(Mutex::new(SystemSampler::new()));
    let delay = Duration::from_millis(600);
    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        logger,
        configuration,
        metrics,
        [Some(Arc::new(SlowRunner(delay))), None, None, None],
    );
    supervisor.start_all();
    let deadline = Instant::now() + READY_TIMEOUT;
    while board.snapshot()[0].state != ServiceState::Running {
        assert!(Instant::now() < deadline, "runner did not start");
        thread::sleep(Duration::from_millis(10));
    }

    let started = Instant::now();
    let outcome = supervisor.stop_all(Duration::from_millis(100));
    assert!(started.elapsed() >= delay, "stop_all returned before the thread exited");
    assert_eq!(outcome.joined, 0);
    assert_eq!(outcome.timed_out, [SlotId::HttpServer]);
    assert!(!supervisor.is_running(SlotId::HttpServer));
    assert_eq!(board.snapshot()[0].state, ServiceState::Stopped);
}

/// @brief TST-051 (REQ-062): a second instance on one `$XDG_RUNTIME_DIR`
///        exits with status `2` and the lock is released after the first exits.
/// @details expected_output = second instance exit `2` without touching the
///          PID file, first instance still serving, then a third instance
///          acquires the released lock after the first stopped with exit `0`;
///          expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_service_second_instance_on_same_runtime_dir_exits_two() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }
    let sandbox = ServiceSandbox::new("double-instance");
    let mut first = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    first.wait_ready();
    let first_pid = first.pid();

    let mut second = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    assert_exit_code(second.wait_exit(EXIT_TIMEOUT), EXIT_ALREADY_RUNNING);
    assert_eq!(
        fs::read_to_string(&first.pid_file).expect("PID file preserved"),
        format!("{first_pid}\n"),
        "the competing instance leaves the PID file untouched"
    );
    let still_serving = http_request(HTTP_ENDPOINT, "GET", STATUS_PATH).expect("first instance serves");
    assert_eq!(still_serving.status, 200);

    first.send_signal(SIGTERM);
    assert_exit_code(first.wait_exit(EXIT_TIMEOUT), EXIT_OK);
    assert!(!first.pid_file.exists());

    let mut third = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    third.wait_ready();
    assert_eq!(
        fs::read_to_string(&third.pid_file).expect("PID file re-acquired"),
        format!("{}\n", third.pid())
    );
    third.send_signal(SIGTERM);
    assert_exit_code(third.wait_exit(EXIT_TIMEOUT), EXIT_OK);
}

// ---------------------------------------------------------------------------
// L3: unit template and unit scripts
// ---------------------------------------------------------------------------

/// @brief Parse a systemd unit text into `Section Key` to value pairs.
/// @details Ignores blank lines and `#` comments; keys keep their section
///          prefix. Complexity: O(lines).
/// @param text Unit file text.
/// @return Sorted map of `"[Section] Key"` to value.
fn parse_unit_sections(text: &str) -> BTreeMap<String, String> {
    let mut units = BTreeMap::new();
    let mut section = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line.to_owned();
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            units.insert(format!("{section} {}", key.trim()), value.trim().to_owned());
        }
    }
    units
}

/// @brief TST-052 (REQ-078 to REQ-080): the unit template declares the
///        mandated directives and the rendered unit passes `systemd-analyze --user verify`.
/// @details expected_output = `ExecStart` placeholder followed by `service`,
///          `ExecReload=/bin/kill -s HUP $MAINPID`, `Restart=on-failure`,
///          `RestartSec=2`, `KillSignal=SIGTERM`, `TimeoutStopSec=20`,
///          `PIDFile=%t/eastronsdmmonitor.pid`, `WantedBy=default.target`;
///          the rendered unit with the deployed binary passes the verifier
///          when installed (`SKIP:` otherwise); expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_unit_template_directives_match_srs_and_pass_systemd_verify() {
    let template = fixture(UNIT_TEMPLATE);
    let units = parse_unit_sections(&template);
    let directive = |key: &str| {
        units
            .get(key)
            .map(String::as_str)
            .unwrap_or_else(|| panic!("directive {key} absent"))
    };
    assert_eq!(
        directive("[Service] ExecStart"),
        format!("{BINARY_PLACEHOLDER} service")
    );
    assert_eq!(directive("[Service] ExecReload"), "/bin/kill -s HUP $MAINPID");
    assert_eq!(directive("[Service] Restart"), "on-failure");
    assert_eq!(directive("[Service] RestartSec"), "2");
    assert_eq!(directive("[Service] KillSignal"), "SIGTERM");
    assert_eq!(directive("[Service] TimeoutStopSec"), "20");
    assert_eq!(directive("[Service] PIDFile"), "%t/eastronsdmmonitor.pid");
    assert_eq!(directive("[Install] WantedBy"), "default.target");

    let sandbox = TempDir::new("unit-verify");
    let rendered_dir = sandbox.path().join("rendered");
    fs::create_dir_all(&rendered_dir).expect("create rendered unit directory");
    let rendered = rendered_dir.join(UNIT_NAME);
    fs::write(&rendered, template.replace(BINARY_PLACEHOLDER, SERVICE_BINARY))
        .expect("write rendered unit");
    let Some(analyze) = optional_tool("systemd-analyze") else {
        eprintln!("SKIP: systemd-analyze not installed; the verify phase is skipped.");
        return;
    };
    let output = Command::new(analyze)
        .args(["--user", "verify"])
        .arg(&rendered)
        .output()
        .expect("run systemd-analyze");
    assert!(
        output.status.success(),
        "systemd-analyze rejected the rendered unit:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// @brief Text of the `systemctl` shim logging its argv and emulating the unit state.
/// @details `SHIM_MANAGER_REACHABLE` drives `show-environment`; `SHIM_ACTIVE`,
///          `SHIM_ENABLED`, and `SHIM_FAILED` drive the state queries through
///          their exit status; `status` prints a marker; every other call
///          succeeds. `SYSTEMCTL_LOG` receives one line per invocation.
const SYSTEMCTL_SHIM: &str = r#"#!/bin/sh
echo "systemctl $*" >> "${SYSTEMCTL_LOG}"
sub="$2"
case "${sub}" in
  show-environment) exit "${SHIM_MANAGER_REACHABLE:-0}" ;;
  is-active) exit "${SHIM_ACTIVE:-1}" ;;
  is-enabled) exit "${SHIM_ENABLED:-1}" ;;
  is-failed) exit "${SHIM_FAILED:-1}" ;;
  status) echo "FAKE-STATUS ${sub}"; exit 0 ;;
esac
exit 0
"#;

/// @brief Build a restricted `PATH` directory for the unit scripts.
/// @details Symlinks every tool of `SCRIPT_TOOLS` from the current `PATH` and,
///          when requested, writes the `systemctl` shim with mode `0755`.
/// @param sandbox Disposable directory receiving the `bin` directory.
/// @param with_shim Whether the `systemctl` shim is installed.
/// @return Directory to use as the `PATH` of the script runs.
#[cfg(target_os = "linux")]
fn script_bin_dir(sandbox: &TempDir, with_shim: bool) -> PathBuf {
    let bin = sandbox.path().join("bin");
    fs::create_dir_all(&bin).expect("create bin directory");
    for tool in SCRIPT_TOOLS {
        let target = locate(tool);
        let link = bin.join(tool);
        if link.exists() {
            fs::remove_file(&link).expect("remove stale link");
        }
        std::os::unix::fs::symlink(target, &link).expect("symlink tool");
    }
    if with_shim {
        let shim = bin.join("systemctl");
        fs::write(&shim, SYSTEMCTL_SHIM).expect("write systemctl shim");
        fs::set_permissions(&shim, fs::Permissions::from_mode(0o755)).expect("chmod shim");
    }
    bin
}

/// @brief Outcome of one unit script execution.
#[cfg(target_os = "linux")]
struct ScriptRun {
    /// @brief Completed process with captured streams.
    output: Output,
    /// @brief Ordered argv of every `systemctl` invocation, empty without the shim.
    systemctl_calls: Vec<String>,
}

#[cfg(target_os = "linux")]
impl ScriptRun {
    /// @brief Decode the standard output.
    /// @return Output text.
    fn stdout(&self) -> String {
        String::from_utf8_lossy(&self.output.stdout).into_owned()
    }

    /// @brief Decode the standard error.
    /// @return Error text.
    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }

    /// @brief Assert the script exited with the expected code.
    /// @param code Expected exit code.
    fn assert_exit(&self, code: i32) {
        assert_eq!(
            self.output.status.code(),
            Some(code),
            "stdout:\n{}\nstderr:\n{}",
            self.stdout(),
            self.stderr()
        );
    }
}

/// @brief Run one unit script with an empty environment, a restricted `PATH`,
///        and the shim variables.
/// @details `SYSTEMCTL_LOG` points to a file of the sandbox; every extra pair
///          becomes an environment variable of the script.
/// @param script Repository-relative script path.
/// @param args Script operands.
/// @param bin_dir Restricted `PATH` directory.
/// @param home Isolated `$HOME` of the run.
/// @param log Path receiving the shim log.
/// @param variables Extra environment variables.
/// @return Completed run with the decoded shim calls.
#[cfg(target_os = "linux")]
fn run_unit_script(
    script: &str,
    args: &[&str],
    bin_dir: &Path,
    home: &Path,
    log: &Path,
    variables: &[(&str, &str)],
) -> ScriptRun {
    let output = Command::new(locate("bash"))
        .arg(script_path(script))
        .args(args)
        .env_clear()
        .env("PATH", bin_dir)
        .env("HOME", home)
        .env(SHIM_LOG_VARIABLE, log)
        .envs(variables.iter().copied())
        .output()
        .expect("run the unit script");
    let systemctl_calls = fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    ScriptRun {
        output,
        systemctl_calls,
    }
}

#[cfg(target_os = "linux")]
/// @brief Create the isolated `$HOME` of a script scenario.
/// @param sandbox Disposable sandbox.
/// @return Home directory path.
fn script_home(sandbox: &TempDir) -> PathBuf {
    let home = sandbox.path().join("home");
    fs::create_dir_all(&home).expect("create isolated home");
    home
}

#[cfg(target_os = "linux")]
/// @brief Assert the `ExecStart` line of an installed unit names an executable
///        binary followed by the `service` subcommand.
/// @details The path must exist, be a regular file, and carry an executable bit.
/// @param unit_text Installed unit text.
fn assert_exec_start_names_executable(unit_text: &str) {
    let line = unit_text
        .lines()
        .find(|line| line.starts_with("ExecStart="))
        .unwrap_or_else(|| panic!("ExecStart absent:\n{unit_text}"));
    let binary = line
        .strip_prefix("ExecStart=")
        .and_then(|rest| rest.strip_suffix(" service"))
        .unwrap_or_else(|| panic!("ExecStart must end with the service subcommand: {line}"));
    let metadata = fs::metadata(binary).unwrap_or_else(|error| panic!("metadata of {binary}: {error}"));
    assert!(metadata.is_file(), "{binary} must be a regular file");
    assert!(metadata.permissions().mode() & 0o111 != 0, "{binary} must be executable");
}

/// @brief TST-053 (REQ-081, REQ-082): the installer activates the unit through
///        the mandated `systemctl --user` sequence and is idempotent.
/// @details expected_output = two exit-`0` runs with the ordered calls
///          `show-environment`, `daemon-reload`, `enable`, `restart`,
///          `is-active --quiet`, `status`; the unit file installed at
///          `$HOME/.config/systemd/user/eastronsdmmonitor.service` with
///          `ExecStart=<deployed binary> service`; `installed unit file`,
///          `unit active`, and `lifecycle commands` printed; expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_systemctl_install_script_activates_unit_idempotently_with_shim() {
    let sandbox = TempDir::new("install-shim");
    let bin_dir = script_bin_dir(&sandbox, true);
    let home = script_home(&sandbox);
    let unit_file = home.join(UNIT_RELATIVE_PATH);
    let active = [("SHIM_ACTIVE", "0"), ("SHIM_MANAGER_REACHABLE", "0")];
    let expected_calls: Vec<String> = [
        "systemctl --user show-environment",
        "systemctl --user daemon-reload",
        "systemctl --user enable eastronsdmmonitor.service",
        "systemctl --user restart eastronsdmmonitor.service",
        "systemctl --user is-active --quiet eastronsdmmonitor.service",
        "systemctl --user status --no-pager --lines=0 eastronsdmmonitor.service",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    for run_index in 1..=2 {
        let log_path = sandbox.path().join(format!("install-{run_index}.log"));
        let run = run_unit_script(
            INSTALL_SCRIPT,
            &[SERVICE_BINARY],
            &bin_dir,
            &home,
            &log_path,
            &active,
        );
        run.assert_exit(0);
        assert_eq!(run.systemctl_calls, expected_calls, "run {run_index}");
        assert!(run.stdout().contains("installed unit file:"), "run {run_index}");
        assert!(run.stdout().contains("unit active: eastronsdmmonitor.service"), "run {run_index}");
        assert!(run.stdout().contains("lifecycle commands:"), "run {run_index}");
        assert!(run.stdout().contains("installation completed successfully."));
        let unit_text = fs::read_to_string(&unit_file).expect("installed unit file");
        assert_exec_start_names_executable(&unit_text);
    }
}

/// @brief TST-053 (REQ-083, REQ-084): the removal script stops, disables, and
///        removes an installed unit, and treats an absent unit as a no-op.
/// @details expected_output = first run exit `0` with the ordered calls
///          `show-environment`, `is-active --quiet`, `stop`, `is-enabled --quiet`,
///          `disable`, `daemon-reload`, `is-failed --quiet`, `reset-failed`
///          and the unit file removed; second run exit `0` with only
///          `show-environment`, `is-active --quiet`, `is-enabled --quiet`,
///          `daemon-reload`, `is-failed --quiet` and the three `nothing to`
///          messages; expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_systemctl_uninstall_script_removes_unit_and_is_noop_when_absent() {
    let sandbox = TempDir::new("uninstall-shim");
    let bin_dir = script_bin_dir(&sandbox, true);
    let home = script_home(&sandbox);
    let unit_file = home.join(UNIT_RELATIVE_PATH);
    fs::create_dir_all(unit_file.parent().expect("unit directory")).expect("create unit directory");
    fs::write(&unit_file, "[Service]\nExecStart=/bin/true service\n").expect("seed unit file");

    let installed = [
        ("SHIM_ACTIVE", "0"),
        ("SHIM_ENABLED", "0"),
        ("SHIM_FAILED", "0"),
        ("SHIM_MANAGER_REACHABLE", "0"),
    ];
    let first = run_unit_script(
        UNINSTALL_SCRIPT,
        &[],
        &bin_dir,
        &home,
        &sandbox.path().join("uninstall-1.log"),
        &installed,
    );
    first.assert_exit(0);
    assert_eq!(
        first.systemctl_calls,
        [
            "systemctl --user show-environment",
            "systemctl --user is-active --quiet eastronsdmmonitor.service",
            "systemctl --user stop eastronsdmmonitor.service",
            "systemctl --user is-enabled --quiet eastronsdmmonitor.service",
            "systemctl --user disable eastronsdmmonitor.service",
            "systemctl --user daemon-reload",
            "systemctl --user is-failed --quiet eastronsdmmonitor.service",
            "systemctl --user reset-failed eastronsdmmonitor.service",
        ]
    );
    assert!(first.stdout().contains("removed unit file:"), "{}", first.stdout());
    assert!(!unit_file.exists(), "unit file removed");

    let absent = [
        ("SHIM_ACTIVE", "1"),
        ("SHIM_ENABLED", "1"),
        ("SHIM_MANAGER_REACHABLE", "0"),
    ];
    let second = run_unit_script(
        UNINSTALL_SCRIPT,
        &[],
        &bin_dir,
        &home,
        &sandbox.path().join("uninstall-2.log"),
        &absent,
    );
    second.assert_exit(0);
    assert_eq!(
        second.systemctl_calls,
        [
            "systemctl --user show-environment",
            "systemctl --user is-active --quiet eastronsdmmonitor.service",
            "systemctl --user is-enabled --quiet eastronsdmmonitor.service",
            "systemctl --user daemon-reload",
            "systemctl --user is-failed --quiet eastronsdmmonitor.service",
        ]
    );
    for message in [
        "nothing to stop: eastronsdmmonitor.service",
        "nothing to disable: eastronsdmmonitor.service",
        "nothing to remove:",
    ] {
        assert!(second.stdout().contains(message), "{}", second.stdout());
    }
    assert!(!unit_file.exists());
}

/// @brief TST-054 (DES-123): without `systemctl` on `PATH` both scripts exit
///        non-zero naming the tool before any unit action.
/// @details expected_output = exit `1`, stderr containing
///          `ERROR: Required tool not found: systemctl`, no unit file and no
///          shim log; expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_systemctl_scripts_without_systemctl_exit_nonzero_naming_it() {
    let sandbox = TempDir::new("no-systemctl");
    let bin_dir = script_bin_dir(&sandbox, false);
    let home = script_home(&sandbox);
    let log = sandbox.path().join("systemctl.log");
    let diagnostic = "ERROR: Required tool not found: systemctl";

    let install = run_unit_script(INSTALL_SCRIPT, &[SERVICE_BINARY], &bin_dir, &home, &log, &[]);
    install.assert_exit(1);
    assert!(install.stderr().contains(diagnostic), "{}", install.stderr());
    assert!(!home.join(UNIT_RELATIVE_PATH).exists(), "no unit action before the tool check");

    let uninstall = run_unit_script(UNINSTALL_SCRIPT, &[], &bin_dir, &home, &log, &[]);
    uninstall.assert_exit(1);
    assert!(uninstall.stderr().contains(diagnostic), "{}", uninstall.stderr());
    assert!(!log.exists(), "the shim log stays absent without any systemctl call");
}

/// @brief Open one POSIX pseudo-terminal pair `(master, slave)` for TTY stderr testing.
/// @details Uses `posix_openpt`, `grantpt`, `unlockpt`, `ptsname`, and `open`
///          so a child process inherits a real TTY descriptor on `stderr`
///          (`isatty(STDERR_FILENO) == 1`). Complexity: O(1).
/// @return `(master, slave)` file handles; closing both releases the PTY.
#[cfg(target_os = "linux")]
fn open_pty_pair() -> (File, File) {
    // SAFETY: `posix_openpt`, `grantpt`, `unlockpt`, `ptsname`, and `open` are
    // called sequentially on a freshly opened master descriptor whose validity
    // is checked before every subsequent call and before wrapping into `File`.
    unsafe {
        let master_fd = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
        assert!(master_fd >= 0, "posix_openpt failed: {}", io::Error::last_os_error());
        let master = File::from_raw_fd(master_fd);
        assert_eq!(
            libc::grantpt(master_fd),
            0,
            "grantpt failed: {}",
            io::Error::last_os_error()
        );
        assert_eq!(
            libc::unlockpt(master_fd),
            0,
            "unlockpt failed: {}",
            io::Error::last_os_error()
        );
        let slave_name = libc::ptsname(master_fd);
        assert!(
            !slave_name.is_null(),
            "ptsname failed: {}",
            io::Error::last_os_error()
        );
        let slave_fd = libc::open(slave_name, libc::O_RDWR | libc::O_NOCTTY);
        assert!(
            slave_fd >= 0,
            "open PTY slave failed: {}",
            io::Error::last_os_error()
        );
        let slave = File::from_raw_fd(slave_fd);
        (master, slave)
    }
}

/// @brief Regression (REQ-056, REQ-067, REQ-111, REQ-113): running `service`
///        with a TTY `stderr` and debug logging enabled must not deadlock
///        worker threads on the process-global stderr lock.
/// @details Attaches a real POSIX PTY slave to the child `stderr` so
///          `SyslogLogger::open` enables stderr echoing (`isatty == 1`),
///          enables `logging:debug = "yes"`, verifies `GET /api/status`
///          answers `200 OK` within 5 s, confirms echoed debug/lifecycle lines
///          appear on the PTY master, and verifies clean `SIGTERM` exit `0`.
///          expected_output = HTTP `200` status document, non-empty PTY stderr
///          echo, and `SIGTERM` exit code `0`; expected_exception = none.
#[test]
#[cfg(target_os = "linux")]
fn test_service_with_tty_stderr_and_debug_logging_does_not_deadlock() {
    let _guard = PortGuard::acquire();
    if !require_loopback_endpoints() {
        return;
    }

    let sandbox = ServiceSandbox::new("tty-stderr-deadlock");
    write_config(
        sandbox.home(),
        r#"{"version_check": {"disable-version-check": "yes"}, "logging": {"debug": "yes", "debug-sections": "all"}}"#,
    );

    let (mut pty_master, pty_slave) = open_pty_pair();
    let drain_handle = thread::spawn(move || {
        let mut buf = [0u8; 4096];
        let mut captured = Vec::new();
        while let Ok(read) = pty_master.read(&mut buf) {
            if read == 0 {
                break;
            }
            captured.extend_from_slice(&buf[..read]);
        }
        String::from_utf8_lossy(&captured).into_owned()
    });

    let child = {
        let mut command = Command::new(SERVICE_BINARY);
        command
            .arg(SERVICE_SUBCOMMAND)
            .env_clear()
            .env("HOME", sandbox.home())
            .env("XDG_RUNTIME_DIR", sandbox.runtime_dir())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(pty_slave));
        command.spawn().expect("spawn service with TTY stderr")
    };
    let mut process = ServiceProcess {
        child,
        pid_file: sandbox.pid_file(PidFileLocation::RuntimeDir),
        stdout: String::new(),
        stderr: String::new(),
    };

    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        if let Ok(response) = http_request(HTTP_ENDPOINT, "GET", STATUS_PATH) {
            if response.status == 200 {
                break response.json();
            }
        }
        if let Ok(Some(exited)) = process.child.try_wait() {
            panic!("service exited early with {exited}");
        }
        assert!(
            Instant::now() < deadline,
            "service deadlocked on TTY stderr within 5 s"
        );
        thread::sleep(POLL_INTERVAL);
    };

    assert_eq!(
        status["application"]["configuration"]["logging"]["debug"],
        "yes"
    );

    process.send_signal(SIGTERM);
    let exit_status = process.wait_exit(EXIT_TIMEOUT);
    assert_eq!(exit_status.code(), Some(EXIT_OK));
    drop(process);

    let echoed = drain_handle.join().expect("join PTY drain thread");
    assert!(
        echoed.contains("NOTICE service started:") && echoed.contains("DEBUG [debug:alerting]"),
        "expected echoed syslog notice and debug lines on TTY stderr, got: {echoed}"
    );
}

/// @brief Allocate `count` distinct free loopback TCP ports simultaneously.
/// @details Binds `count` ephemeral listeners on `127.0.0.1:0` before dropping them
///          so every returned port is guaranteed unique.
/// @param count Number of distinct ports to allocate.
/// @return Vector of distinct port numbers.
#[cfg(target_os = "linux")]
fn reserve_free_ports(count: usize) -> Vec<u16> {
    let listeners: Vec<TcpListener> = (0..count)
        .map(|_| TcpListener::bind("127.0.0.1:0").expect("bind ephemeral loopback port"))
        .collect();
    listeners
        .iter()
        .map(|listener| listener.local_addr().expect("ephemeral local_addr").port())
        .collect()
}

/// @brief Extract `(http-server, data-capture-monitoring, alerting, auto-update)` `since` timestamps.
/// @param status Parsed `/api/status` JSON document.
/// @return Tuple of four `since` strings in slot order.
#[cfg(target_os = "linux")]
fn all_slot_since(status: &Value) -> (String, String, String, String) {
    let slot = |index: usize| {
        status["threads"][index]["since"]
            .as_str()
            .expect("slot since string")
            .to_owned()
    };
    (slot(0), slot(1), slot(2), slot(3))
}

/// @brief CTN-015, REQ-130, REQ-131 (TST-074): service mode binds custom hostname/IP
///        and non-default HTTP port and publishes it in `/api/status` without any `rest` section.
/// @satisfies CTN-015 REQ-130 REQ-131 TST-074
#[test]
#[cfg(target_os = "linux")]
fn test_service_binds_custom_host_and_ports_and_publishes_config() {
    let _guard = PortGuard::acquire();
    let http_port = reserve_free_ports(1)[0];
    let sandbox = ServiceSandbox::new("custom-endpoints");
    write_config(
        sandbox.home(),
        &serde_json::json!({
            "version_check": { "disable-version-check": "yes" },
            "http": { "host": "localhost", "port": http_port.to_string() },
        })
        .to_string(),
    );

    let http_ep = format!("localhost:{http_port}");
    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    let status = service.wait_ready_on(&http_ep);

    assert_eq!(
        status["application"]["configuration"]["http"]["host"],
        "localhost"
    );
    assert_eq!(
        status["application"]["configuration"]["http"]["port"],
        http_port.to_string()
    );
    assert!(
        status["application"]["configuration"].get("rest").is_none(),
        "removed rest section must not appear in configuration"
    );

    let index = http_request(&http_ep, "GET", INDEX_PATH).expect("GET / on custom HTTP endpoint");
    assert_eq!(index.status, 200);
    let proxied = http_request(&http_ep, "GET", STATUS_PATH)
        .expect("GET /api/status on custom HTTP endpoint");
    assert_eq!(proxied.status, 200);

    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
}

/// @brief CTN-015, REQ-130, REQ-131 (TST-074): `SIGHUP` live-rebinds `http-server` to a new
///        port without restarting capture, alerting, or auto-update workers, and preserves the
///        active listener when config contains the removed legacy `rest` section.
/// @satisfies CTN-015 REQ-130 REQ-131 TST-074
#[test]
#[cfg(target_os = "linux")]
fn test_service_sighup_rebinds_listeners_and_swaps_ports_without_restarting_workers() {
    let _guard = PortGuard::acquire();
    let ports = reserve_free_ports(2);
    let (http1, http2) = (ports[0], ports[1]);
    let sandbox = ServiceSandbox::new("sighup-rebind");
    write_config(
        sandbox.home(),
        &serde_json::json!({
            "version_check": { "disable-version-check": "yes" },
            "http": { "host": "127.0.0.1", "port": http1.to_string() },
        })
        .to_string(),
    );

    let http1_ep = format!("127.0.0.1:{http1}");
    let http2_ep = format!("127.0.0.1:{http2}");

    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    let initial = service.wait_ready_on(&http1_ep);
    assert_eq!(
        http_request(&http1_ep, "GET", INDEX_PATH)
            .expect("initial HTTP GET /")
            .status,
        200
    );
    let (http_since0, capture_since0, alerting_since0, auto_update_since0) =
        all_slot_since(&initial);

    // Step 1: live-rebind http-server to a new port without restarting worker slots.
    thread::sleep(TIMESTAMP_STEP);
    write_config(
        sandbox.home(),
        &serde_json::json!({
            "version_check": { "disable-version-check": "yes" },
            "http": { "host": "127.0.0.1", "port": http2.to_string() },
        })
        .to_string(),
    );
    service.send_signal(SIGHUP);
    let after_rebind = service.wait_status_on(&http2_ep, |status| {
        status["application"]["reloads"] == 1 && status["threads"][0]["state"] == "running"
    });
    assert_eq!(
        http_request(&http2_ep, "GET", INDEX_PATH)
            .expect("rebound HTTP GET /")
            .status,
        200
    );
    assert!(
        http_request(&http1_ep, "GET", INDEX_PATH).is_err(),
        "old HTTP port {http1} must stop accepting connections"
    );
    let (http_since1, capture_since1, alerting_since1, auto_update_since1) =
        all_slot_since(&after_rebind);
    assert_ne!(http_since1, http_since0, "http-server thread must restart on rebind");
    assert_eq!(capture_since1, capture_since0, "data-capture-monitoring must stay uninterrupted");
    assert_eq!(alerting_since1, alerting_since0, "alerting must stay uninterrupted");
    assert_eq!(auto_update_since1, auto_update_since0, "auto-update must stay uninterrupted");

    // Step 2: SIGHUP with removed legacy `rest` section keeps existing active HTTP listener untouched.
    write_config(
        sandbox.home(),
        &serde_json::json!({
            "version_check": { "disable-version-check": "yes" },
            "http": { "host": "127.0.0.1", "port": http1.to_string() },
            "rest": { "host": "127.0.0.1", "port": http2.to_string() },
        })
        .to_string(),
    );
    service.send_signal(SIGHUP);
    let after_invalid = service.wait_status_on(&http2_ep, |status| {
        status["application"]["reloads"] == 2
    });
    assert_eq!(
        after_invalid["application"]["configuration"]["http"]["port"],
        http2.to_string()
    );
    assert!(
        after_invalid["application"]["configuration"].get("rest").is_none(),
        "invalid legacy rest section must be rejected"
    );
    assert_eq!(
        http_request(&http2_ep, "GET", INDEX_PATH)
            .expect("HTTP listener preserved after invalid SIGHUP")
            .status,
        200
    );

    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
}

/// @brief TST-075 (REQ-087, REQ-115): verifies end-to-end over loopback HTTP that configured
///        `capture:devices` labels (`IP:port/unit=Label`) appear in `GET /api/history` `devices[].label`
///        (and `null` for unlabeled meters) and update live after `SIGHUP`.
/// @satisfies REQ-087 REQ-115 TST-075
#[test]
#[cfg(target_os = "linux")]
fn test_service_history_endpoint_returns_configured_meter_labels() {
    let _guard = PortGuard::acquire();
    let ports = reserve_free_ports(2);
    let (http_port, meter_port) = (ports[0], ports[1]);
    let http_ep = format!("127.0.0.1:{http_port}");
    let id1 = format!("127.0.0.1:{meter_port}/1");
    let id2 = format!("127.0.0.1:{meter_port}/3");
    let id3 = format!("127.0.0.1:{meter_port}/5");

    let sandbox = ServiceSandbox::new("history-labels");
    write_config(
        sandbox.home(),
        &serde_json::json!({
            "version_check": { "disable-version-check": "yes" },
            "http": { "host": "127.0.0.1", "port": http_port.to_string() },
            "capture": {
                "devices": format!("{id1}=UPS,{id2}=Main,{id3}"),
                "poll-seconds": "60"
            }
        })
        .to_string(),
    );

    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    service.wait_status_on(&http_ep, |status| {
        status["threads"][0]["state"] == "running" && status["threads"][1]["state"] == "running"
    });

    let resp = http_request(
        &http_ep,
        "GET",
        "/api/history?from=1797152400&to=1797156000&bucket=300",
    )
    .unwrap_or_else(|e| panic!("GET /api/history on {http_ep}: {e}"));
    assert_response_policy(&resp, 200, Some("application/json; charset=utf-8"));
    let doc = resp.json();
    let devices = doc["devices"].as_array().expect("devices array");
    assert_eq!(devices.len(), 3);
    assert_eq!(devices[0]["id"], id1);
    assert_eq!(devices[0]["label"], "UPS");
    assert_eq!(devices[1]["id"], id2);
    assert_eq!(devices[1]["label"], "Main");
    assert_eq!(devices[2]["id"], id3);
    assert!(devices[2]["label"].is_null());

    // Live SIGHUP rename/add/remove updates GET /api/history devices[].label immediately.
    write_config(
        sandbox.home(),
        &serde_json::json!({
            "version_check": { "disable-version-check": "yes" },
            "http": { "host": "127.0.0.1", "port": http_port.to_string() },
            "capture": {
                "devices": format!("{id1}=RackUPS,{id2},{id3}=Aux"),
                "poll-seconds": "60"
            }
        })
        .to_string(),
    );
    service.send_signal(SIGHUP);
    service.wait_status_on(&http_ep, |status| status["application"]["reloads"] == 1);

    let after_sighup = http_request(
        &http_ep,
        "GET",
        "/api/history?from=1797152400&to=1797156000&bucket=300",
    )
    .expect("GET /api/history after SIGHUP");
    assert_response_policy(&after_sighup, 200, Some("application/json; charset=utf-8"));
    let doc2 = after_sighup.json();
    let devices2 = doc2["devices"].as_array().expect("devices array after SIGHUP");
    assert_eq!(devices2.len(), 3);
    assert_eq!(devices2[0]["id"], id1);
    assert_eq!(devices2[0]["label"], "RackUPS");
    assert_eq!(devices2[1]["id"], id2);
    assert!(devices2[1]["label"].is_null());
    assert_eq!(devices2[2]["id"], id3);
    assert_eq!(devices2[2]["label"], "Aux");

    service.send_signal(SIGTERM);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), 0);
}

/// @brief REQ-067, REQ-131 (TST-074): a bind failure on a configured custom listen port
///        triggers `ServiceError::Fatal` and exits with status `3` (`EXIT_HARD_RESTART`).
/// @satisfies REQ-067 REQ-131 TST-074
#[test]
#[cfg(target_os = "linux")]
fn test_service_bind_failure_on_occupied_custom_port_exits_hard_restart() {
    let _guard = PortGuard::acquire();
    let blocker = TcpListener::bind("127.0.0.1:0").expect("occupy HTTP port");
    let occupied_port = blocker.local_addr().expect("blocker addr").port();

    let sandbox = ServiceSandbox::new("bind-failure");
    write_config(
        sandbox.home(),
        &serde_json::json!({
            "version_check": { "disable-version-check": "yes" },
            "http": { "host": "127.0.0.1", "port": occupied_port.to_string() },
        })
        .to_string(),
    );

    let mut service = ServiceProcess::spawn(&sandbox, PidFileLocation::RuntimeDir);
    assert_exit_code(service.wait_exit(EXIT_TIMEOUT), EXIT_HARD_RESTART);
    drop(blocker);
}

/// @brief TST-053 (REQ-081 to REQ-084, real user session): the scripts manage
///        the real `eastronsdmmonitor.service` of the invoking user.
/// @details Opt-in heavy test: installs the unit with the deployed binary,
///          asserts `is-active` equals `active` and `/api/status` answers,
///          uninstalls the unit, and asserts the unit is inactive and its file
///          absent. expected_output = both scripts exit `0`; expected_exception = none.
#[test]
#[ignore = "heavy user-session test installing the real user unit eastronsdmmonitor.service; opt in with cargo test -- --ignored"]
#[cfg(target_os = "linux")]
fn test_systemctl_scripts_manage_real_user_unit() {
    let probe = Command::new("systemctl")
        .args(["--user", "show-environment"])
        .output()
        .expect("run systemctl");
    assert!(
        probe.status.success(),
        "the systemd user manager must be reachable: {}",
        String::from_utf8_lossy(&probe.stderr)
    );
    let home = std::env::var_os("HOME").expect("HOME in the environment");
    let unit_file = PathBuf::from(&home).join(UNIT_RELATIVE_PATH);
    let _guard = PortGuard::acquire();
    assert!(
        loopback_endpoints_free(),
        "the loopback endpoint {HTTP_ENDPOINT} must be free"
    );

    let install = Command::new(locate("bash"))
        .arg(script_path(INSTALL_SCRIPT))
        .arg(SERVICE_BINARY)
        .output()
        .expect("run the installer");
    assert!(
        install.status.success(),
        "installer failed:\n{}{}",
        String::from_utf8_lossy(&install.stdout),
        String::from_utf8_lossy(&install.stderr)
    );
    assert!(unit_file.is_file(), "unit file installed");
    let active = Command::new("systemctl")
        .args(["--user", "is-active", UNIT_NAME])
        .output()
        .expect("query is-active");
    assert_eq!(String::from_utf8_lossy(&active.stdout).trim(), "active");

    let deadline = Instant::now() + READY_TIMEOUT;
    loop {
        if let Ok(response) = http_request(HTTP_ENDPOINT, "GET", STATUS_PATH) {
            if response.status == 200 {
                break;
            }
        }
        assert!(Instant::now() < deadline, "the real unit did not start the HTTP server");
        thread::sleep(POLL_INTERVAL);
    }

    let uninstall = Command::new(locate("bash"))
        .arg(script_path(UNINSTALL_SCRIPT))
        .output()
        .expect("run the removal");
    assert!(
        uninstall.status.success(),
        "removal failed:\n{}{}",
        String::from_utf8_lossy(&uninstall.stdout),
        String::from_utf8_lossy(&uninstall.stderr)
    );
    assert!(!unit_file.exists(), "unit file removed");
    let inactive = Command::new("systemctl")
        .args(["--user", "is-active", UNIT_NAME])
        .output()
        .expect("query is-active after the removal");
    assert!(
        !inactive.status.success(),
        "unit inactive after the removal: {}",
        String::from_utf8_lossy(&inactive.stdout)
    );
}
