//! @file eastronsdmmonitor.rs
//! @brief HDT integration suite (Generator mode) covering TST-001 to
//!        TST-032, TST-037, TST-042, TST-043, TST-055, and TST-056 for the `eastronsdmmonitor` CLI, its release
//!        workflow, its packaging metadata, and its repository tooling scripts.
//! @details HDT static-analysis artifact (Generator mode, section 7.1):
//!          - UUTs and levels: L0 = `version_check::parse_version`,
//!            `version_check::human_timestamp`, `version_check::gate_allows_request`,
//!            `version_check::extract_crates_version`, `version_check::extract_github_version`,
//!            `version_check::cache_payload`, `version_check::format_report_row`,
//!            `version_check::HttpTransport::new`, `colors::notification_colors`,
//!            `config::section`, `management::upgrade_command`, `management::build_help_text`,
//!            `config_render::format_table`, `config_render::display_width`;
//!            L1 = `version_check::run_version_check`, `version_check::run_version_report`,
//!            `management::cmd_upgrade`, `management::cmd_uninstall`,
//!            `config::handle_get`, `config::handle_set`, `config::handle_unset`,
//!            `config::handle_print_raw`, `config_render::handle_print`,
//!            `config_render::handle_info`, `config::atomic_write_json`,
//!            `config::prune_default_values`;
//!            L2 = `core::dispatch`; L3 = the deployed binaries
//!            `eastronsdmmonitor` and `sdm` and the repository
//!            tooling scripts.
//!          - Call graph: `dispatch` -> `config::version_check_disabled` ->
//!            `config::load_display`; `dispatch` -> `version_check::run_version_check`
//!            / `run_version_report` -> `colors::notification_colors`;
//!            `dispatch` -> `management::*`; `dispatch` -> `config::*` /
//!            `config_render::*` -> `config::load_display`, `config::section`.
//!          - External dependencies isolated: network (`Runtime::fetch` faked),
//!            clock (`Runtime::now_epoch` fixed), platform (`Runtime::is_linux`
//!            simulated), process spawn (`Runtime::run_command` recorded),
//!            filesystem (isolated `$HOME` and sandbox repositories under the
//!            system temporary directory, removed on drop). The real binaries
//!            run with an isolated `$HOME` holding an unexpired cache, so no
//!            HTTPS request is issued. Static contract tests read the tracked
//!            workflow, manifest, README, and scripts as read-only fixtures.
//!          - Launcher prefetch reproducers (PRJ-002, TST-029) run the
//!            sandboxed `scripts/eastronsdmmonitor.sh` with an isolated `$HOME`
//!            and a fresh empty `CARGO_HOME`; the recovery-path test blocks
//!            cargo network access through an unreachable proxy
//!            (`http://127.0.0.1:9`, `CARGO_NET_RETRY=0`), while the
//!            fresh-cache download test is `#[ignore]`d because it needs
//!            network access.
//!          - Heavy repository-tooling sandbox tests (TST-016, TST-017,
//!            TST-018, plus the launcher fresh-cache download) are
//!            `#[ignore]`d opt-in tests executed with `cargo test -- --ignored`
//!            because each one runs nested cargo builds inside a disposable
//!            copy of the working tree.
//!          - Execution plan: CI gates L0 -> L1 -> L2 -> L3 fail-fast outside
//!            test bodies; dev runs use `cargo test` for signal-rich output.
//!          - Quality checklist: deterministic, isolated, explicit expected
//!            outcomes, happy + boundary + error coverage per UUT.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use eastronsdmmonitor::core::{dispatch, Runtime, VERSION};
use eastronsdmmonitor::version_check::{
    CheckEnv, FetchError, FetchTarget, HttpTransport, CACHE_FIELD_IDLE_TIME_EPOCH,
    CACHE_FIELD_IDLE_TIME_HUMAN, CACHE_FIELD_LAST_CHECK_EPOCH, CACHE_FIELD_LAST_CHECK_HUMAN,
    CRATES_IO_ENDPOINT, GITHUB_RELEASES_ENDPOINT,
};
use eastronsdmmonitor::{config, config_render, management, version_check};

/// @brief Repository root of the tracked fixtures (manifest directory).
const REPO_ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// @brief crates.io endpoint oracle duplicated from the SRS (REQ-009, REQ-028).
const EXPECTED_CRATES_IO_ENDPOINT: &str = "https://crates.io/api/v1/crates/eastronsdmmonitor";

/// @brief GitHub endpoint oracle duplicated from the SRS (REQ-029).
const EXPECTED_GITHUB_ENDPOINT: &str =
    "https://api.github.com/repos/Ogekuri/EastronSDMMonitor/releases/latest";

/// @brief ANSI reset closing every colored notification.
const ANSI_RESET: &str = "\u{1b}[0m";

/// @brief Bright red ANSI prefix mandated by REQ-041.
const BRIGHT_RED: &str = "\u{1b}[91m";

/// @brief Bright green ANSI prefix mandated by REQ-041.
const BRIGHT_GREEN: &str = "\u{1b}[92m";

/// @brief Minimum major version per workflow action whose runtime is
///        Node24 or later (DES-015).
/// @details `dtolnay/rust-toolchain` is a composite action and declares no
///          JavaScript runtime; its entry keeps the manifest exhaustive over
///          every `uses:` pin of the release workflow.
const NODE24_ACTION_MIN_MAJOR: &[(&str, u32)] = &[
    ("actions/checkout", 5),
    ("actions/download-artifact", 6),
    ("dtolnay/rust-toolchain", 1),
    ("mikepenz/release-changelog-builder-action", 6),
    ("actions/upload-artifact", 5),
    ("rust-lang/crates-io-auth-action", 1),
    ("softprops/action-gh-release", 3),
];

/// @brief Node20 back-compat environment variables forbidden by CTN-010.
const NODE20_FALLBACK_VARIABLES: [&str; 2] = [
    "FORCE_JAVASCRIPT_ACTIONS_TO_NODE24",
    "ACTIONS_ALLOW_USE_UNSECURE_NODE_VERSION",
];

/// @brief Serial number keeping sandbox directory names unique per process.
static SANDBOX_COUNTER: AtomicU32 = AtomicU32::new(0);

/// @brief Disposable directory under the system temporary area.
/// @details Removed recursively on drop; read-only subdirectories created by
///          failure-injection tests are made writable again before removal.
struct TempDir(PathBuf);

impl TempDir {
    /// @brief Allocate one unique sandbox directory.
    /// @param tag Scenario label embedded in the directory name; a label with
    ///          a space also exercises the path-quoting contract of scripts.
    /// @return Sandbox rooted at a fresh directory.
    fn new(tag: &str) -> Self {
        let unique = format!(
            "eastronsdmmonitor-{tag}-{}-{}",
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

    /// @brief Create an isolated `$HOME` directory inside the sandbox.
    /// @return Path of the fresh home directory.
    fn home(&self) -> PathBuf {
        let home = self.0.join("home");
        fs::create_dir_all(&home).expect("create isolated home");
        home
    }
}

impl Drop for TempDir {
    /// @brief Remove the sandbox tree, restoring write permission first.
    fn drop(&mut self) {
        remove_tree(&self.0);
    }
}

/// @brief Remove one directory tree on a best-effort basis.
/// @details Recurses depth-first; on Unix every directory is made writable
///          before removal so read-only failure-injection directories do not
///          block the cleanup.
/// @param path Root of the tree to remove.
fn remove_tree(path: &Path) {
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let child = entry.path();
            if child.is_dir() {
                remove_tree(&child);
            } else {
                let _ = fs::remove_file(&child);
            }
        }
    }
    #[cfg(unix)]
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
    let _ = fs::remove_dir(path);
}

/// @brief Copy one directory tree, skipping the named top-level entries.
/// @details Regular files are copied with their permission bits; symbolic
///          links are followed.
/// @param source Tree to copy.
/// @param destination Destination root (created when absent).
/// @param skipped Entry names never copied at any depth.
/// @return `Ok(())` after the copy.
/// @exception io::Error On any copy failure.
fn copy_tree(source: &Path, destination: &Path, skipped: &[&str]) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        if skipped.contains(&name.to_string_lossy().as_ref()) {
            continue;
        }
        let from = entry.path();
        let to = destination.join(&name);
        if entry.file_type()?.is_dir() {
            copy_tree(&from, &to, skipped)?;
        } else {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// @brief Outcome of one dispatch execution.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Outcome {
    /// @brief Process exit code.
    code: i32,
    /// @brief Captured standard output.
    stdout: String,
    /// @brief Captured standard error.
    stderr: String,
}

/// @brief Fake side-effect boundary of the dispatch.
/// @details Returns a fixed clock, an isolated home directory, a simulated
///          platform, recorded command spawns, and canned HTTPS bodies.
#[derive(Default)]
struct FakeRuntime {
    /// @brief Epoch returned by `now_epoch`.
    now_epoch: i64,
    /// @brief Home directory returned by `home_dir`.
    home: Option<PathBuf>,
    /// @brief Platform flag returned by `is_linux`.
    linux: bool,
    /// @brief Canned crates.io response (body or error).
    crates: Option<Result<String, FetchError>>,
    /// @brief Canned GitHub response (body or error).
    github: Option<Result<String, FetchError>>,
    /// @brief Record of the queried targets, in call order.
    fetches: Vec<FetchTarget>,
    /// @brief Record of the spawned argv vectors, in call order.
    spawned: Vec<Vec<String>>,
    /// @brief Exit code returned by every spawn.
    spawn_status: i32,
    /// @brief When `true`, every spawn fails with an I/O error.
    spawn_error: bool,
}

impl Runtime for FakeRuntime {
    /// @brief Return the fixed epoch.
    /// @return Configured epoch seconds.
    fn now_epoch(&self) -> i64 {
        self.now_epoch
    }

    /// @brief Return the isolated home directory.
    /// @return Configured home directory, or `None`.
    fn home_dir(&self) -> Option<PathBuf> {
        self.home.clone()
    }

    /// @brief Return the simulated platform.
    /// @return Configured platform flag.
    fn is_linux(&self) -> bool {
        self.linux
    }

    /// @brief Record one spawn and return the configured exit code.
    /// @param argv Spawned argv.
    /// @return Configured exit code.
    /// @exception io::Error When `spawn_error` is set.
    fn run_command(&mut self, argv: &[&str]) -> io::Result<i32> {
        self.spawned
            .push(argv.iter().map(|token| (*token).to_owned()).collect());
        if self.spawn_error {
            Err(io::Error::other("spawn failure"))
        } else {
            Ok(self.spawn_status)
        }
    }

    /// @brief Record one query and return the canned response of the target.
    /// @param target Queried version source.
    /// @return Canned body.
    /// @exception FetchError When the canned response is an error.
    /// @panic When no canned response is configured for `target` (an
    ///        unintended HTTPS request).
    fn fetch(&mut self, target: FetchTarget) -> Result<String, FetchError> {
        self.fetches.push(target);
        match target {
            FetchTarget::CratesIo => self.crates.clone(),
            FetchTarget::GitHub => self.github.clone(),
        }
        .expect("no HTTPS request is expected without a canned response")
    }
}

/// @brief Build a runtime whose gate is closed by an unexpired cache.
/// @details Seeds the isolated home with a cache whose idle-time lies far in
///          the future relative to the fixed clock.
/// @param home Isolated home directory.
/// @return Runtime with the gate closed.
fn gated_runtime(home: &Path) -> FakeRuntime {
    let now = 1_700_000_000;
    seed_cache(home, now + 3_600);
    FakeRuntime {
        now_epoch: now,
        home: Some(home.to_path_buf()),
        ..FakeRuntime::default()
    }
}

/// @brief Resolve the cache file path inside an isolated home.
/// @param home Isolated home directory.
/// @return Cache file path `home/.cache/eastronsdmmonitor/check_version_idle-time.json`.
fn cache_file(home: &Path) -> PathBuf {
    home.join(".cache")
        .join("eastronsdmmonitor")
        .join("check_version_idle-time.json")
}

/// @brief Resolve the configuration file path inside an isolated home.
/// @param home Isolated home directory.
/// @return Configuration file path `home/.config/eastronsdmmonitor/config.json`.
fn config_file(home: &Path) -> PathBuf {
    home.join(".config")
        .join("eastronsdmmonitor")
        .join("config.json")
}

/// @brief Seed an idle-time cache holding a four-field payload.
/// @param home Isolated home directory.
/// @param idle_epoch `idle_time_epoch` value to persist.
fn seed_cache(home: &Path, idle_epoch: i64) {
    let path = cache_file(home);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        version_check::cache_payload(idle_epoch - 3_600, 3_600).to_string(),
    )
    .unwrap();
}

/// @brief Seed the global configuration file inside an isolated home.
/// @param home Isolated home directory.
/// @param payload_text Exact JSON text to persist.
fn write_config(home: &Path, payload_text: &str) {
    let path = config_file(home);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, payload_text).unwrap();
}

/// @brief Build a crates.io JSON payload for one version.
/// @param version Value of both `max_version` and `max_stable_version`.
/// @return JSON body text.
fn crates_body(version: &str) -> String {
    format!(
        "{{\"crate\":{{\"id\":\"eastronsdmmonitor\",\"max_version\":\"{version}\",\"max_stable_version\":\"{version}\"}},\"versions\":[]}}"
    )
}

/// @brief Derive a strictly older version string from the compiled `VERSION`.
/// @details Splits `VERSION` at the last dot and returns the leading stem;
///          `parse_version` maps the truncated string to a shorter component
///          vector, which compares lexicographically below
///          `parse_version(VERSION)`. Keeps gate tests independent of the
///          galias-managed release value (DES-070).
/// @return Version stem (for example `0.1` when `VERSION` is `0.1.0`).
/// @exception Panics when `VERSION` carries no dot; semver guarantees two.
/// @satisfies TST-037
fn older_installed_version() -> String {
    let (stem, _) = VERSION
        .rsplit_once('.')
        .expect("VERSION is a dotted semver release");
    stem.to_owned()
}

/// @brief Derive a strictly newer release version string from the compiled `VERSION`.
/// @details Splits `VERSION` at the last dot and increments the patch component;
///          `parse_version` maps the result to a component vector that compares
///          lexicographically above `parse_version(VERSION)` for every `x.y.z`
///          release, so the newer-release scenarios stay valid across galias
///          release bumps (DES-070).
/// @return Next patch release (for example `0.1.4` when `VERSION` is `0.1.3`).
/// @exception Panics when `VERSION` carries no dot or a non-numeric patch; semver
///            guarantees both.
/// @satisfies TST-037
fn newer_installed_version() -> String {
    let (stem, patch) = VERSION
        .rsplit_once('.')
        .expect("VERSION is a dotted semver release");
    let patch: u64 = patch.parse().expect("VERSION ends with a numeric patch");
    format!("{stem}.{}", patch + 1)
}

/// @brief Build a GitHub release JSON payload for one tag.
/// @param tag Value of `tag_name`.
/// @return JSON body text.
fn github_body(tag: &str) -> String {
    format!("{{\"tag_name\":\"{tag}\",\"name\":\"{tag}\"}}")
}

/// @brief Execute one dispatch against a runtime with captured streams.
/// @param args CLI arguments excluding the program name.
/// @param runtime Side-effect boundary of the dispatch.
/// @return Captured outcome.
fn run(args: &[&str], runtime: &mut dyn Runtime) -> Outcome {
    let arguments: Vec<String> = args.iter().map(|token| (*token).to_owned()).collect();
    let mut stdout: Vec<u8> = Vec::new();
    let mut stderr: Vec<u8> = Vec::new();
    let code = dispatch(&arguments, runtime, &mut stdout, &mut stderr).expect("dispatch I/O");
    Outcome {
        code,
        stdout: String::from_utf8(stdout).expect("stdout is UTF-8"),
        stderr: String::from_utf8(stderr).expect("stderr is UTF-8"),
    }
}

/// @brief Byte-exact REQ-001 template with the current version substituted.
/// @details Golden fixture of the help screen: the `service` subcommand
///          entry follows `--help` in `Management Commands:` (REQ-039, A-30).
/// @return Help screen text including the trailing newline.
fn expected_help() -> String {
    [
        format!("Usage: eastronsdmmonitor [command] [options] ({VERSION})"),
        String::new(),
        "Management Commands:".to_owned(),
        "  --upgrade   - Reinstall eastronsdmmonitor on Linux; print manual command elsewhere."
            .to_owned(),
        "  --uninstall - Uninstall eastronsdmmonitor on Linux; print manual command elsewhere."
            .to_owned(),
        "  --ver       - Print the eastronsdmmonitor version.".to_owned(),
        "  --version   - Print the eastronsdmmonitor version.".to_owned(),
        "  --help      - Print the full help screen.".to_owned(),
        "  service     - Run the long-running service mode until SIGTERM (systemd: eastronsdmmonitor.service)."
            .to_owned(),
        String::new(),
        "Configuration Commands:".to_owned(),
        "  --get       - Print the value at Path as one JSON document.".to_owned(),
        "  --set       - Parse Value into the schema type and persist it at Path.".to_owned(),
        "  --unset     - Restore Path to its schema default and persist atomically.".to_owned(),
        "  --print     - Print current values as a box-drawing tree, whole schema or at Path."
            .to_owned(),
        "  --info      - Print parameter documentation with defaults, constraints, and examples."
            .to_owned(),
        "  --print-raw - Print the exact bytes of the configuration JSON file.".to_owned(),
        String::new(),
        "Options:".to_owned(),
        "  --dev       - With --upgrade: install from the GitHub development source (alias of --develop)."
            .to_owned(),
        "  --develop   - With --upgrade: install from the GitHub development source.".to_owned(),
        "  --force     - With --upgrade: force full re-download and reinstallation.".to_owned(),
    ]
    .join("\n")
        + "\n"
}

/// @brief Golden `--print` whole-tree output with the schema default value (TST-008).
const GOLDEN_PRINT: &str = r#"Application_Configuration - Current configuration
├── version_check - [Path: version_check] Online version check executed before argument parsing.
│   └── disable-version-check = "no" (default)
│       ╭─────┬───────╮
│       │ Sel │ Value │
│       ╞═════╪═══════╡
│       │ [*] │ "no"  │
│       ├─────┼───────┤
│       │ [ ] │ "yes" │
│       ╰─────┴───────╯
├── http - [Path: http] HTTP/PWA server listen address and port.
│   ├── host = "127.0.0.1" (default)
│   └── port = "18080" (default)
├── capture - [Path: capture] Meter acquisition and history.
│   ├── devices = "" (default)
│   ├── poll-seconds = "5" (default)
│   ├── save-seconds = "300" (default)
│   ├── retention-months = "12" (default)
│   ├── data-dir = "~/.cache/eastronsdmmonitor" (default)
│   └── peak-hold-seconds = "600" (default)
├── alerting - [Path: alerting] Rapid-trip and prolonged-tolerance alerting, Pushover notifications, and RS-485 physical alarm.
│   ├── check-seconds = "15" (default)
│   ├── threshold-watts = "3600" (default)
│   ├── hysteresis-seconds = "60" (default)
│   ├── prolonged-threshold-watts = "2970" (default)
│   ├── prolonged-minutes = "144" (default)
│   ├── prolonged-hysteresis-seconds = "60" (default)
│   ├── pushover-token = "" (default)
│   ├── pushover-user = "" (default)
│   ├── pushover-priority = "1" (default)
│   │   ╭─────┬───────╮
│   │   │ Sel │ Value │
│   │   ╞═════╪═══════╡
│   │   │ [ ] │ "-2"  │
│   │   ├─────┼───────┤
│   │   │ [ ] │ "-1"  │
│   │   ├─────┼───────┤
│   │   │ [ ] │ "0"   │
│   │   ├─────┼───────┤
│   │   │ [*] │ "1"   │
│   │   ├─────┼───────┤
│   │   │ [ ] │ "2"   │
│   │   ╰─────┴───────╯
│   ├── alarm-device = "" (default)
│   └── alarm-coil = "0" (default)
├── logging - [Path: logging] Configurable syslog diagnostic debugging.
│   ├── debug = "no" (default)
│   │   ╭─────┬───────╮
│   │   │ Sel │ Value │
│   │   ╞═════╪═══════╡
│   │   │ [*] │ "no"  │
│   │   ├─────┼───────┤
│   │   │ [ ] │ "yes" │
│   │   ╰─────┴───────╯
│   └── debug-sections = "all" (default)
├── auto_update - [Path: auto_update] Automatic live service self-update and post-restart notification.
│   ├── enabled = "yes" (default)
│   │   ╭─────┬───────╮
│   │   │ Sel │ Value │
│   │   ╞═════╪═══════╡
│   │   │ [ ] │ "no"  │
│   │   ├─────┼───────┤
│   │   │ [*] │ "yes" │
│   │   ╰─────┴───────╯
│   ├── check-seconds = "300" (default)
│   └── pushover-priority = "0" (default)
│       ╭─────┬───────╮
│       │ Sel │ Value │
│       ╞═════╪═══════╡
│       │ [ ] │ "-2"  │
│       ├─────┼───────┤
│       │ [ ] │ "-1"  │
│       ├─────┼───────┤
│       │ [*] │ "0"   │
│       ├─────┼───────┤
│       │ [ ] │ "1"   │
│       ├─────┼───────┤
│       │ [ ] │ "2"   │
│       ╰─────┴───────╯
└── web_push - [Path: web_push] Web Push VAPID identity applied at service startup.
    ├── vapid-subject = "" (default)
    └── vapid-private-key-file = "" (default)
"#;

/// @brief Golden `--info` whole-tree output (TST-008).
const GOLDEN_INFO: &str = r#"Application_Configuration - Configuration schema and command reference
├── version_check - [Path: version_check] Online version check executed before argument parsing.
│   Full overwrite : --set version_check '{"disable-version-check":"no"}'
│   Reset block : --unset version_check
│   └── disable-version-check - [Selection: 2 allowed values] Disable the automatic online version check executed before argument parsing; --ver and --version stay active.
│       Default : "no" (restored via: --unset version_check:disable-version-check)
│       Set cmd : --set version_check:disable-version-check no
│       Allowed Values:
│       ╭───────┬─────────┬─────────╮
│       │ Value │ Default │ Meaning │
│       ╞═══════╪═════════╪═════════╡
│       │ no    │ default │ -       │
│       ├───────┼─────────┼─────────┤
│       │ yes   │         │ -       │
│       ╰───────┴─────────┴─────────╯
├── http - [Path: http] HTTP/PWA server listen address and port.
│   Full overwrite : --set http '{"host":"127.0.0.1","port":"18080"}'
│   Reset block : --unset http
│   ├── host - [Host: IPv4, IPv6, or hostname] Listen IPv4, IPv6, or hostname for the HTTP/PWA server.
│   │   Default : "127.0.0.1" (restored via: --unset http:host)
│   │   Set cmd : --set http:host 127.0.0.1
│   └── port - [Positive integer: 1..65535] TCP listen port for the HTTP/PWA server.
│       Default : "18080" (restored via: --unset http:port)
│       Set cmd : --set http:port 18080
├── capture - [Path: capture] Meter acquisition and history.
│   Full overwrite : --set capture '{"devices":"","poll-seconds":"5","save-seconds":"300","retention-months":"12","data-dir":"~/.cache/eastronsdmmonitor","peak-hold-seconds":"600"}'
│   Reset block : --unset capture
│   ├── devices - [Meters: comma-separated IP:port/unit[=Label] entries] Meter addresses, unit numbers, and optional labels.
│   │   Default : "" (restored via: --unset capture:devices)
│   │   Set cmd : --set capture:devices 127.0.0.1:1470/1
│   ├── poll-seconds - [Positive integer: 1..65535] Acquisition period in seconds.
│   │   Default : "5" (restored via: --unset capture:poll-seconds)
│   │   Set cmd : --set capture:poll-seconds 5
│   ├── save-seconds - [Positive integer: 1..65535] History checkpoint period in seconds.
│   │   Default : "300" (restored via: --unset capture:save-seconds)
│   │   Set cmd : --set capture:save-seconds 300
│   ├── retention-months - [Positive integer: 1..65535] Rolling UTC calendar months.
│   │   Default : "12" (restored via: --unset capture:retention-months)
│   │   Set cmd : --set capture:retention-months 12
│   ├── data-dir - [Directory path: absolute path or ~/...] History database directory path.
│   │   Default : "~/.cache/eastronsdmmonitor" (restored via: --unset capture:data-dir)
│   │   Set cmd : --set capture:data-dir ~/.cache/eastronsdmmonitor
│   └── peak-hold-seconds - [Positive integer: 1..65535] Sliding peak-hold lookback window in seconds.
│       Default : "600" (restored via: --unset capture:peak-hold-seconds)
│       Set cmd : --set capture:peak-hold-seconds 600
├── alerting - [Path: alerting] Rapid-trip and prolonged-tolerance alerting, Pushover notifications, and RS-485 physical alarm.
│   Full overwrite : --set alerting '{"check-seconds":"15","threshold-watts":"3600","hysteresis-seconds":"60","prolonged-threshold-watts":"2970","prolonged-minutes":"144","prolonged-hysteresis-seconds":"60","pushover-token":"","pushover-user":"","pushover-priority":"1","alarm-device":"","alarm-coil":"0"}'
│   Reset block : --unset alerting
│   ├── check-seconds - [Positive integer: 1..65535] Power evaluation interval in seconds.
│   │   Default : "15" (restored via: --unset alerting:check-seconds)
│   │   Set cmd : --set alerting:check-seconds 15
│   ├── threshold-watts - [Positive integer: 1..65535] Combined active power rapid-trip alarm threshold in Watts (10% below 4000 W limit).
│   │   Default : "3600" (restored via: --unset alerting:threshold-watts)
│   │   Set cmd : --set alerting:threshold-watts 3600
│   ├── hysteresis-seconds - [Non-negative integer: 0..65535] Continuous duration required to arm or disarm the rapid-trip alarm in seconds.
│   │   Default : "60" (restored via: --unset alerting:hysteresis-seconds)
│   │   Set cmd : --set alerting:hysteresis-seconds 60
│   ├── prolonged-threshold-watts - [Positive integer: 1..65535] Combined active power prolonged-tolerance threshold in Watts (10% below 3300 W limit).
│   │   Default : "2970" (restored via: --unset alerting:prolonged-threshold-watts)
│   │   Set cmd : --set alerting:prolonged-threshold-watts 2970
│   ├── prolonged-minutes - [Positive integer: 1..65535] Prolonged-tolerance countdown before alarm activation in minutes (20% below 180 min limit).
│   │   Default : "144" (restored via: --unset alerting:prolonged-minutes)
│   │   Set cmd : --set alerting:prolonged-minutes 144
│   ├── prolonged-hysteresis-seconds - [Non-negative integer: 0..65535] Continuous duration required to start or cancel prolonged-tolerance tracking in seconds.
│   │   Default : "60" (restored via: --unset alerting:prolonged-hysteresis-seconds)
│   │   Set cmd : --set alerting:prolonged-hysteresis-seconds 60
│   ├── pushover-token - [Optional token: non-whitespace string or empty] Pushover application API token (empty disables Pushover).
│   │   Default : "" (restored via: --unset alerting:pushover-token)
│   │   Set cmd : --set alerting:pushover-token example-token
│   ├── pushover-user - [Optional token: non-whitespace string or empty] Pushover recipient user key (empty disables Pushover).
│   │   Default : "" (restored via: --unset alerting:pushover-user)
│   │   Set cmd : --set alerting:pushover-user example-token
│   ├── pushover-priority - [Selection: 5 allowed values] Pushover notification priority (-2 lowest to 2 emergency).
│   │   Default : "1" (restored via: --unset alerting:pushover-priority)
│   │   Set cmd : --set alerting:pushover-priority 1
│   │   Allowed Values:
│   │   ╭───────┬─────────┬─────────╮
│   │   │ Value │ Default │ Meaning │
│   │   ╞═══════╪═════════╪═════════╡
│   │   │ -2    │         │ -       │
│   │   ├───────┼─────────┼─────────┤
│   │   │ -1    │         │ -       │
│   │   ├───────┼─────────┼─────────┤
│   │   │ 0     │         │ -       │
│   │   ├───────┼─────────┼─────────┤
│   │   │ 1     │ default │ -       │
│   │   ├───────┼─────────┼─────────┤
│   │   │ 2     │         │ -       │
│   │   ╰───────┴─────────┴─────────╯
│   ├── alarm-device - [Device: IP:port/unit or empty] Physical RS-485 alarm gateway and Modbus unit (IP:port/unit, empty disables).
│   │   Default : "" (restored via: --unset alerting:alarm-device)
│   │   Set cmd : --set alerting:alarm-device 127.0.0.1:1470/5
│   └── alarm-coil - [Non-negative integer: 0..65535] Modbus coil address controlled on the physical alarm device.
│       Default : "0" (restored via: --unset alerting:alarm-coil)
│       Set cmd : --set alerting:alarm-coil 0
├── logging - [Path: logging] Configurable syslog diagnostic debugging.
│   Full overwrite : --set logging '{"debug":"no","debug-sections":"all"}'
│   Reset block : --unset logging
│   ├── debug - [Selection: 2 allowed values] Enable LOG_DEBUG diagnostic logging to syslog.
│   │   Default : "no" (restored via: --unset logging:debug)
│   │   Set cmd : --set logging:debug no
│   │   Allowed Values:
│   │   ╭───────┬─────────┬─────────╮
│   │   │ Value │ Default │ Meaning │
│   │   ╞═══════╪═════════╪═════════╡
│   │   │ no    │ default │ -       │
│   │   ├───────┼─────────┼─────────┤
│   │   │ yes   │         │ -       │
│   │   ╰───────┴─────────┴─────────╯
│   └── debug-sections - [Debug sections: all or comma-separated section names] Enabled debug sections (all or comma-separated lifecycle,http,rest,capture,modbus,history,alerting,pushover,config,update).
│       Default : "all" (restored via: --unset logging:debug-sections)
│       Set cmd : --set logging:debug-sections all
├── auto_update - [Path: auto_update] Automatic live service self-update and post-restart notification.
│   Full overwrite : --set auto_update '{"enabled":"yes","check-seconds":"300","pushover-priority":"0"}'
│   Reset block : --unset auto_update
│   ├── enabled - [Selection: 2 allowed values] Enable automatic live self-updating in service mode.
│   │   Default : "yes" (restored via: --unset auto_update:enabled)
│   │   Set cmd : --set auto_update:enabled yes
│   │   Allowed Values:
│   │   ╭───────┬─────────┬─────────╮
│   │   │ Value │ Default │ Meaning │
│   │   ╞═══════╪═════════╪═════════╡
│   │   │ no    │         │ -       │
│   │   ├───────┼─────────┼─────────┤
│   │   │ yes   │ default │ -       │
│   │   ╰───────┴─────────┴─────────╯
│   ├── check-seconds - [Positive integer: 60..65535] Interval in seconds between automatic release checks.
│   │   Default : "300" (restored via: --unset auto_update:check-seconds)
│   │   Set cmd : --set auto_update:check-seconds 300
│   └── pushover-priority - [Selection: 5 allowed values] Pushover priority for post-update notifications (-2 lowest to 2 emergency).
│       Default : "0" (restored via: --unset auto_update:pushover-priority)
│       Set cmd : --set auto_update:pushover-priority 0
│       Allowed Values:
│       ╭───────┬─────────┬─────────╮
│       │ Value │ Default │ Meaning │
│       ╞═══════╪═════════╪═════════╡
│       │ -2    │         │ -       │
│       ├───────┼─────────┼─────────┤
│       │ -1    │         │ -       │
│       ├───────┼─────────┼─────────┤
│       │ 0     │ default │ -       │
│       ├───────┼─────────┼─────────┤
│       │ 1     │         │ -       │
│       ├───────┼─────────┼─────────┤
│       │ 2     │         │ -       │
│       ╰───────┴─────────┴─────────╯
└── web_push - [Path: web_push] Web Push VAPID identity applied at service startup.
    Full overwrite : --set web_push '{"vapid-subject":"","vapid-private-key-file":""}'
    Reset block : --unset web_push
    ├── vapid-subject - [VAPID contact URI: mailto: address, HTTPS URL, or empty] VAPID contact URI (empty uses the proxy-derived or default contact).
    │   Default : "" (restored via: --unset web_push:vapid-subject)
    │   Set cmd : --set web_push:vapid-subject mailto:alerts@example.com
    └── vapid-private-key-file - [VAPID key file: absolute path, ~/..., or empty] P-256 PKCS#8 DER private key file (empty uses the stored or generated key).
        Default : "" (restored via: --unset web_push:vapid-private-key-file)
        Set cmd : --set web_push:vapid-private-key-file /path/to/vapid-key.der
"#;

/// @brief Golden `--print` output rooted at the `version_check` section (REQ-019).
const GOLDEN_PRINT_SECTION: &str = r#"version_check - [Path: version_check] Online version check executed before argument parsing.
└── disable-version-check = "no" (default)
    ╭─────┬───────╮
    │ Sel │ Value │
    ╞═════╪═══════╡
    │ [*] │ "no"  │
    ├─────┼───────┤
    │ [ ] │ "yes" │
    ╰─────┴───────╯
"#;

/// @brief Golden `--print` output rooted at the `disable-version-check` parameter (REQ-019).
const GOLDEN_PRINT_PARAMETER: &str = r#"disable-version-check = "no" (default)
    ╭─────┬───────╮
    │ Sel │ Value │
    ╞═════╪═══════╡
    │ [*] │ "no"  │
    ├─────┼───────┤
    │ [ ] │ "yes" │
    ╰─────┴───────╯
"#;

/// @brief Golden `--info` output rooted at the `version_check` section (REQ-020).
const GOLDEN_INFO_SECTION: &str = r#"version_check - [Path: version_check] Online version check executed before argument parsing.
    Full overwrite : --set version_check '{"disable-version-check":"no"}'
    Reset block : --unset version_check
└── disable-version-check - [Selection: 2 allowed values] Disable the automatic online version check executed before argument parsing; --ver and --version stay active.
    Default : "no" (restored via: --unset version_check:disable-version-check)
    Set cmd : --set version_check:disable-version-check no
    Allowed Values:
    ╭───────┬─────────┬─────────╮
    │ Value │ Default │ Meaning │
    ╞═══════╪═════════╪═════════╡
    │ no    │ default │ -       │
    ├───────┼─────────┼─────────┤
    │ yes   │         │ -       │
    ╰───────┴─────────┴─────────╯
"#;

/// @brief Golden `--info` output rooted at the `disable-version-check` parameter (REQ-020).
const GOLDEN_INFO_PARAMETER: &str = r#"disable-version-check - [Selection: 2 allowed values] Disable the automatic online version check executed before argument parsing; --ver and --version stay active.
    Default : "no" (restored via: --unset version_check:disable-version-check)
    Set cmd : --set version_check:disable-version-check no
    Allowed Values:
    ╭───────┬─────────┬─────────╮
    │ Value │ Default │ Meaning │
    ╞═══════╪═════════╪═════════╡
    │ no    │ default │ -       │
    ├───────┼─────────┼─────────┤
    │ yes   │         │ -       │
    ╰───────┴─────────┴─────────╯
"#;

/// @brief Golden `--print` output of the parameter holding the custom value `yes`.
const GOLDEN_PRINT_PARAMETER_YES: &str = r#"disable-version-check = "yes" (custom | default: "no")
    ╭─────┬───────╮
    │ Sel │ Value │
    ╞═════╪═══════╡
    │ [ ] │ "no"  │
    ├─────┼───────┤
    │ [*] │ "yes" │
    ╰─────┴───────╯
"#;
/// @brief Read one tracked fixture of the repository root.
/// @param relative_path Path relative to the repository root.
/// @return Fixture text.
fn fixture(relative_path: &str) -> String {
    fs::read_to_string(Path::new(REPO_ROOT).join(relative_path))
        .unwrap_or_else(|error| panic!("read fixture {relative_path}: {error}"))
}

/// @brief Parse one cached idle-time epoch from the cache file.
/// @param home Isolated home directory.
/// @return Value of `idle_time_epoch`.
fn cached_idle_epoch(home: &Path) -> i64 {
    let payload: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(cache_file(home)).expect("cache file exists"))
            .expect("cache file is JSON");
    payload[CACHE_FIELD_IDLE_TIME_EPOCH]
        .as_i64()
        .expect("idle_time_epoch is an integer")
}

// ---------------------------------------------------------------------------
// L0: atomic helpers
// ---------------------------------------------------------------------------

/// @brief REQ-047 (TST-028): tolerant tuple parsing uses leading integers.
/// @details expected_output = leading ASCII digits of every dot-separated
///          component, one optional `v` or `V` prefix stripped; missing or
///          non-numeric prefixes evaluate as zero.
#[test]
fn test_parse_version_leading_integers_and_prefix() {
    assert_eq!(version_check::parse_version("9.9.9rc1"), vec![9, 9, 9]);
    assert_eq!(version_check::parse_version("v1.2.3"), vec![1, 2, 3]);
    assert_eq!(version_check::parse_version("V0.0.7rc1"), vec![0, 0, 7]);
    assert_eq!(version_check::parse_version("1.x.3"), vec![1, 0, 3]);
    assert_eq!(version_check::parse_version(""), vec![0]);
    assert!(version_check::parse_version("0.1") < version_check::parse_version("0.1.0"));
    assert!(version_check::parse_version("0.1.0") < version_check::parse_version("0.1.1"));
}

/// @brief REQ-010: epoch rendering is UTC ISO-8601 with zero padding.
/// @details expected_output = `YYYY-MM-DDTHH:MM:SSZ` for the epoch origin, a
///          leap day, and a pre-epoch instant.
#[test]
fn test_human_timestamp_utc_iso8601() {
    assert_eq!(version_check::human_timestamp(0), "1970-01-01T00:00:00Z");
    assert_eq!(
        version_check::human_timestamp(1_700_000_000),
        "2023-11-14T22:13:20Z"
    );
    assert_eq!(
        version_check::human_timestamp(1_709_164_800),
        "2024-02-29T00:00:00Z"
    );
    assert_eq!(
        version_check::human_timestamp(951_782_400),
        "2000-02-29T00:00:00Z"
    );
}

/// @brief REQ-027 (A-19): report rows pad the label to 18 characters.
#[test]
fn test_format_report_row_pads_label_to_18() {
    assert_eq!(
        version_check::format_report_row("Current Installed", "1.0.0"),
        "Current Installed  : 1.0.0"
    );
    assert_eq!(
        version_check::format_report_row("Latest @ crates.io", "1.0.0"),
        "Latest @ crates.io : 1.0.0"
    );
    assert_eq!(
        version_check::format_report_row("Latest @ GitHub", "x"),
        "Latest @ GitHub    : x"
    );
    assert_eq!(version_check::REPORT_LABEL_WIDTH, 18);
    assert_eq!(version_check::REPORT_LABEL_CRATES_IO.chars().count(), 18);
}

/// @brief REQ-010, REQ-011: the cache document holds four fields with the
///        idle-time equal to the check time plus the delay, in compact JSON.
#[test]
fn test_cache_payload_four_fields() {
    let payload = version_check::cache_payload(1_700_000_000, 3_600);
    let text = config::json_document(&payload);
    assert_eq!(
        text,
        "{\"last_check_epoch\": 1700000000, \"last_check_human\": \"2023-11-14T22:13:20Z\", \"idle_time_epoch\": 1700003600, \"idle_time_human\": \"2023-11-14T23:13:20Z\"}"
    );
    let keys: Vec<&str> = payload
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            CACHE_FIELD_LAST_CHECK_EPOCH,
            CACHE_FIELD_LAST_CHECK_HUMAN,
            CACHE_FIELD_IDLE_TIME_EPOCH,
            CACHE_FIELD_IDLE_TIME_HUMAN
        ]
    );
    assert_eq!(version_check::IDLE_DELAY_SUCCESS_SECONDS, 3_600);
    assert_eq!(version_check::IDLE_DELAY_FAILURE_SECONDS, 86_400);
}

/// @brief REQ-008 (TST-005): the gate opens on cache miss, elapsed idle-time,
///        and non-numeric idle-time; it stays closed only before the idle-time.
#[test]
fn test_gate_allows_request() {
    let now = 1_700_000_000;
    assert!(version_check::gate_allows_request(None, now));
    assert!(!version_check::gate_allows_request(
        Some(&version_check::cache_payload(now, 3_600)),
        now
    ));
    assert!(version_check::gate_allows_request(
        Some(&version_check::cache_payload(now - 3_600, 3_600)),
        now
    ));
    assert!(version_check::gate_allows_request(
        Some(&serde_json::json!({"idle_time_epoch": "soon"})),
        now
    ));
}

/// @brief REQ-028: crates.io extraction prefers the latest stable version,
///        falls back to the maximum version, and rejects unusable payloads.
#[test]
fn test_extract_crates_version() {
    assert_eq!(
        version_check::extract_crates_version(&crates_body("1.2.3")).unwrap(),
        "1.2.3"
    );
    assert_eq!(
        version_check::extract_crates_version(
            r#"{"crate":{"max_version":"9.9.9rc1","max_stable_version":null}}"#
        )
        .unwrap(),
        "9.9.9rc1"
    );
    assert_eq!(
        version_check::extract_crates_version(r#"{"crate":{}}"#),
        Err(FetchError::Payload {
            detail: "crates.io response misses crate.max_stable_version".to_owned()
        })
    );
    assert!(matches!(
        version_check::extract_crates_version("not json"),
        Err(FetchError::Payload { .. })
    ));
}

/// @brief REQ-029: GitHub extraction strips one `v` prefix and rejects
///        payloads without a tag name.
#[test]
fn test_extract_github_version() {
    assert_eq!(
        version_check::extract_github_version(&github_body("v1.2.3")).unwrap(),
        "1.2.3"
    );
    assert_eq!(
        version_check::extract_github_version(&github_body("1.2.3")).unwrap(),
        "1.2.3"
    );
    assert_eq!(
        version_check::extract_github_version(r#"{"name":"x"}"#),
        Err(FetchError::Payload {
            detail: "GitHub release response misses tag_name".to_owned()
        })
    );
}

/// @brief REQ-009, REQ-029, CTN-006 (TST-005): hardcoded endpoints and
///        the 2-second timeout.
#[test]
fn test_http_transport_endpoints_and_two_second_timeout() {
    assert_eq!(CRATES_IO_ENDPOINT, EXPECTED_CRATES_IO_ENDPOINT);
    assert_eq!(
        FetchTarget::CratesIo.endpoint(),
        EXPECTED_CRATES_IO_ENDPOINT
    );
    assert_eq!(GITHUB_RELEASES_ENDPOINT, EXPECTED_GITHUB_ENDPOINT);
    assert_eq!(FetchTarget::GitHub.endpoint(), EXPECTED_GITHUB_ENDPOINT);
    assert_eq!(version_check::HTTP_TIMEOUT_SECONDS, 2);
    assert_eq!(
        HttpTransport::new("eastronsdmmonitor/0.1.0").timeout(),
        Duration::from_secs(2)
    );
    assert_eq!(
        version_check::cache_path(Path::new("/h")).to_str(),
        Some("/h/.cache/eastronsdmmonitor/check_version_idle-time.json")
    );
}

/// @brief REQ-030: the failed-source placeholder carries the reason.
#[test]
fn test_unknown_value_and_fetch_error_display() {
    assert_eq!(version_check::unknown_value(""), "unknown");
    assert_eq!(
        version_check::unknown_value("HTTP 503 Service Unavailable"),
        "unknown (HTTP 503 Service Unavailable)"
    );
    assert_eq!(
        FetchError::Status { status: 503 }.to_string(),
        "HTTP 503 Service Unavailable"
    );
    assert_eq!(
        FetchError::Timeout {
            detail: "global".to_owned()
        }
        .to_string(),
        "timeout (global)"
    );
    assert_eq!(
        FetchError::Transport {
            detail: "host not found".to_owned()
        }
        .to_string(),
        "network error: host not found"
    );
}

/// @brief REQ-026, REQ-040, REQ-041 (TST-011): the embedded color JSON
///        document is the single source of the notification colors.
#[test]
fn test_notification_colors_embedded_json_contract() {
    assert!(!eastronsdmmonitor::colors::COLOR_CONFIG_JSON.contains('\u{1b}'));
    assert!(eastronsdmmonitor::colors::COLOR_CONFIG_JSON.contains("\\u001b[92m"));
    let colors = eastronsdmmonitor::colors::notification_colors();
    assert_eq!(colors.new_version_color, BRIGHT_GREEN);
    assert_eq!(colors.error_color, BRIGHT_RED);
    let palette: Vec<(&str, &str)> = eastronsdmmonitor::colors::palette()
        .iter()
        .map(|(token, prefix)| (token.as_str(), prefix.as_str().unwrap()))
        .collect();
    assert_eq!(
        palette,
        [
            ("bright_green", BRIGHT_GREEN),
            ("bright_red", BRIGHT_RED),
            ("bright_yellow", "\u{1b}[93m"),
            ("bright_blue", "\u{1b}[94m"),
            ("bright_magenta", "\u{1b}[95m"),
            ("bright_cyan", "\u{1b}[96m"),
            ("bright_white", "\u{1b}[97m"),
        ]
    );
    assert_eq!(
        config_render::color_meaning("bright_red"),
        "ANSI SGR 91 (bright red)"
    );
    assert_eq!(config_render::color_meaning("no"), "-");
}

/// @brief DES-058, REQ-022: schema section lookup is public and case-sensitive.
#[test]
fn test_section_lookup_public_api() {
    let section = config::section("version_check").expect("version_check section");
    assert_eq!(section.token, "version_check");
    let param = section
        .param("disable-version-check")
        .expect("switch parameter");
    assert_eq!(param.type_label, "Selection");
    assert_eq!(param.enum_values, &["no", "yes"]);
    assert_eq!(param.default, "no");
    assert_eq!(param.constraints(), "2 allowed values");
    assert!(config::section("Version_Check").is_none());
    assert!(section.param("Disable-Version-Check").is_none());
}

/// @brief REQ-003, REQ-032, REQ-035, REQ-036, REQ-037 (TST-003, TST-014):
///        argv selection of every upgrade variant.
#[test]
fn test_upgrade_command_variants_match_srs_literals() {
    let crates_io = "cargo install eastronsdmmonitor";
    let crates_io_forced = "cargo install eastronsdmmonitor --force";
    let develop =
        "cargo install --git https://github.com/Ogekuri/EastronSDMMonitor --branch develop";
    let develop_forced =
        "cargo install --force --git https://github.com/Ogekuri/EastronSDMMonitor --branch develop";
    assert_eq!(management::UPGRADE_COMMAND.join(" "), crates_io);
    assert_eq!(management::UPGRADE_FORCE_COMMAND.join(" "), crates_io_forced);
    assert_eq!(management::UPGRADE_DEVELOP_COMMAND.join(" "), develop);
    assert_eq!(
        management::UPGRADE_DEVELOP_FORCE_COMMAND.join(" "),
        develop_forced
    );
    assert_eq!(
        management::UNINSTALL_COMMAND.join(" "),
        "cargo uninstall eastronsdmmonitor"
    );
    assert_eq!(
        management::upgrade_command(false, false).join(" "),
        crates_io
    );
    assert_eq!(
        management::upgrade_command(false, true).join(" "),
        crates_io_forced
    );
    assert_eq!(management::upgrade_command(true, false).join(" "), develop);
    assert_eq!(
        management::upgrade_command(true, true).join(" "),
        develop_forced
    );
    assert_eq!(management::is_linux(), cfg!(target_os = "linux"));
}

/// @brief DES-013: display width follows terminal cells.
#[test]
fn test_display_width() {
    assert_eq!(config_render::display_width("abc"), 3);
    assert_eq!(config_render::display_width(""), 0);
    assert_eq!(config_render::display_width("─│╭"), 3);
    assert_eq!(config_render::display_width("日本"), 4);
}

/// @brief DES-001: the version constant is the manifest version.
#[test]
fn test_version_constant_matches_manifest() {
    assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
    assert_eq!(eastronsdmmonitor::VERSION, VERSION);
}

/// @brief A-12: the skeleton copy compiles as a library module and dispatches to a no-op.
#[test]
fn test_skeleton_copy_dispatcher_returns_zero() {
    assert_eq!(eastronsdmmonitor::sdm::main(), 0);
    assert_eq!(eastronsdmmonitor::sdm::core::main(), 0);
}

// ---------------------------------------------------------------------------
// L1: version check, version report, management commands
// ---------------------------------------------------------------------------

/// @brief REQ-001, REQ-039 (TST-001): the help screen is byte-exact with no
///        arguments and with `--help`.
#[test]
fn test_help_screen_matches_req_001_template() {
    let sandbox = TempDir::new("help");
    let expected = expected_help();
    for args in [&[][..], &["--help"][..]] {
        let mut runtime = gated_runtime(&sandbox.home());
        let outcome = run(args, &mut runtime);
        assert_eq!(outcome.code, 0);
        assert_eq!(outcome.stdout, expected);
        assert_eq!(outcome.stderr, "");
        assert!(runtime.fetches.is_empty());
    }
}

/// @brief REQ-002, REQ-027 to REQ-029, REQ-031 (TST-002, TST-013): the report
///        bypasses the gate, prints aligned rows, and refreshes the cache.
#[test]
fn test_ver_report_bypasses_gate_and_prints_aligned_rows() {
    let sandbox = TempDir::new("ver");
    let home = sandbox.home();
    for flag in ["--ver", "--version"] {
        let mut runtime = gated_runtime(&home);
        runtime.crates = Some(Ok(crates_body("0.2.0")));
        runtime.github = Some(Ok(github_body("v0.3.0")));
        let outcome = run(&[flag], &mut runtime);
        assert_eq!(outcome.code, 0);
        assert_eq!(
            outcome.stdout,
            format!(
                "Current Installed  : {VERSION}\nLatest @ crates.io : 0.2.0\nLatest @ GitHub    : 0.3.0\n"
            )
        );
        assert_eq!(
            runtime.fetches,
            [FetchTarget::CratesIo, FetchTarget::GitHub]
        );
        assert_eq!(cached_idle_epoch(&home), runtime.now_epoch + 3_600);
    }
}

/// @brief One case of the dual-source failure matrix.
#[derive(Clone)]
struct ReportCase {
    /// @brief Canned crates.io response.
    crates: Result<String, FetchError>,
    /// @brief Canned GitHub response.
    github: Result<String, FetchError>,
    /// @brief Idle-delay seconds expected in the cache after the report.
    idle_delay: i64,
}

/// @brief REQ-030, REQ-031 (TST-013): failed sources print `unknown (<reason>)`
///        with a red note; the cache follows the crates.io outcome only.
#[test]
fn test_ver_report_marks_failed_sources_unknown_with_red_notes() {
    let sandbox = TempDir::new("ver-failures");
    let home = sandbox.home();
    let crates_failed = || Err(FetchError::Status { status: 503 });
    let github_failed = || {
        Err(FetchError::Timeout {
            detail: "global".to_owned(),
        })
    };
    let cases = [
        ReportCase {
            crates: crates_failed(),
            github: Ok(github_body("v0.3.0")),
            idle_delay: 86_400,
        },
        ReportCase {
            crates: Ok(crates_body("0.2.0")),
            github: github_failed(),
            idle_delay: 3_600,
        },
        ReportCase {
            crates: Err(FetchError::Transport {
                detail: "host not found".to_owned(),
            }),
            github: Err(FetchError::Payload {
                detail: "GitHub release response misses tag_name".to_owned(),
            }),
            idle_delay: 86_400,
        },
    ];
    for case in &cases {
        let mut runtime = gated_runtime(&home);
        runtime.crates = Some(case.crates.clone());
        runtime.github = Some(case.github.clone());
        let outcome = run(&["--ver"], &mut runtime);
        assert_eq!(outcome.code, 0);
        let mut expected = String::new();
        if let Err(error) = &case.crates {
            expected.push_str(&format!(
                "{BRIGHT_RED}Version check failed @ crates.io: {error}{ANSI_RESET}\n"
            ));
        }
        if let Err(error) = &case.github {
            expected.push_str(&format!(
                "{BRIGHT_RED}Version check failed @ GitHub: {error}{ANSI_RESET}\n"
            ));
        }
        expected.push_str(&format!("Current Installed  : {VERSION}\n"));
        match &case.crates {
            Ok(_) => expected.push_str("Latest @ crates.io : 0.2.0\n"),
            Err(error) => expected.push_str(&format!("Latest @ crates.io : unknown ({error})\n")),
        }
        match &case.github {
            Ok(_) => expected.push_str("Latest @ GitHub    : 0.3.0\n"),
            Err(error) => expected.push_str(&format!("Latest @ GitHub    : unknown ({error})\n")),
        }
        assert_eq!(outcome.stdout, expected);
        assert_eq!(
            cached_idle_epoch(&home),
            runtime.now_epoch + case.idle_delay
        );
    }
}

/// @brief REQ-003, REQ-005, REQ-032, REQ-034, REQ-035, REQ-036, REQ-037
///        (TST-003): the exact cargo argv executes on Linux, its exit code
///        propagates, and `--dev` selects the same argv as `--develop`.
#[test]
fn test_upgrade_and_uninstall_on_linux_execute_exact_cargo_commands() {
    let sandbox = TempDir::new("linux");
    let cases: [(&[&str], Vec<String>); 7] = [
        (
            &["--upgrade"],
            management::UPGRADE_COMMAND
                .iter()
                .map(|t| (*t).to_owned())
                .collect(),
        ),
        (
            &["--upgrade", "--force"],
            management::UPGRADE_FORCE_COMMAND
                .iter()
                .map(|t| (*t).to_owned())
                .collect(),
        ),
        (
            &["--upgrade", "--develop"],
            management::UPGRADE_DEVELOP_COMMAND
                .iter()
                .map(|t| (*t).to_owned())
                .collect(),
        ),
        (
            &["--upgrade", "--dev"],
            management::UPGRADE_DEVELOP_COMMAND
                .iter()
                .map(|t| (*t).to_owned())
                .collect(),
        ),
        (
            &["--upgrade", "--develop", "--force"],
            management::UPGRADE_DEVELOP_FORCE_COMMAND
                .iter()
                .map(|t| (*t).to_owned())
                .collect(),
        ),
        (
            &["--upgrade", "--dev", "--force"],
            management::UPGRADE_DEVELOP_FORCE_COMMAND
                .iter()
                .map(|t| (*t).to_owned())
                .collect(),
        ),
        (
            &["--uninstall"],
            management::UNINSTALL_COMMAND
                .iter()
                .map(|t| (*t).to_owned())
                .collect(),
        ),
    ];
    for (args, expected_argv) in cases {
        let mut runtime = gated_runtime(&sandbox.home());
        runtime.linux = true;
        runtime.spawn_status = 101;
        let outcome = run(args, &mut runtime);
        assert_eq!(outcome.code, 101);
        assert_eq!(runtime.spawned, [expected_argv]);
        assert_eq!(outcome.stdout, "");
        assert_eq!(outcome.stderr, "");
    }
}

/// @brief REQ-004, REQ-006, REQ-033 (TST-004): non-Linux platforms spawn
///        nothing and print the warning with the matching manual command.
#[test]
fn test_upgrade_and_uninstall_on_non_linux_print_manual_without_execution() {
    let sandbox = TempDir::new("non-linux");
    let cases: [(&[&str], &str, &str); 7] = [
        (&["--upgrade"][..], "--upgrade", "cargo install eastronsdmmonitor"),
        (
            &["--upgrade", "--force"],
            "--upgrade",
            "cargo install eastronsdmmonitor --force",
        ),
        (
            &["--upgrade", "--develop"],
            "--upgrade",
            "cargo install --git https://github.com/Ogekuri/EastronSDMMonitor --branch develop",
        ),
        (
            &["--upgrade", "--dev"],
            "--upgrade",
            "cargo install --git https://github.com/Ogekuri/EastronSDMMonitor --branch develop",
        ),
        (
            &["--upgrade", "--develop", "--force"],
            "--upgrade",
            "cargo install --force --git https://github.com/Ogekuri/EastronSDMMonitor --branch develop",
        ),
        (
            &["--upgrade", "--dev", "--force"],
            "--upgrade",
            "cargo install --force --git https://github.com/Ogekuri/EastronSDMMonitor --branch develop",
        ),
        (
            &["--uninstall"],
            "--uninstall",
            "cargo uninstall eastronsdmmonitor",
        ),
    ];
    for (args, flag, manual) in cases {
        let mut runtime = gated_runtime(&sandbox.home());
        runtime.linux = false;
        let outcome = run(args, &mut runtime);
        assert_eq!(outcome.code, 0);
        assert!(runtime.spawned.is_empty());
        assert_eq!(
            outcome.stdout,
            format!(
                "WARNING: {flag} executes automatically on Linux only.\nRun manually: {manual}\n"
            )
        );
    }
}

/// @brief An unspawnable cargo binary yields a diagnostic and exit code 1.
#[test]
fn test_upgrade_spawn_failure_reports_diagnostic() {
    let sandbox = TempDir::new("spawn-failure");
    let mut runtime = gated_runtime(&sandbox.home());
    runtime.linux = true;
    runtime.spawn_error = true;
    let outcome = run(&["--upgrade"], &mut runtime);
    assert_eq!(outcome.code, 1);
    assert_eq!(outcome.stdout, "");
    assert!(outcome.stderr.starts_with("Error: cannot execute cargo: "));
}

/// @brief REQ-034, REQ-038 (TST-014): `--dev`, `--develop`, and `--force`
///        alone fall back to the help screen without any upgrade dispatch.
#[test]
fn test_develop_or_force_alone_falls_back_to_help_without_upgrade() {
    let sandbox = TempDir::new("modifiers");
    for args in [
        &["--dev"][..],
        &["--develop"][..],
        &["--force"][..],
        &["--force", "--develop"][..],
        &["--force", "--dev"][..],
    ] {
        let mut runtime = gated_runtime(&sandbox.home());
        runtime.linux = true;
        let outcome = run(args, &mut runtime);
        assert_eq!(outcome.code, 0);
        assert_eq!(outcome.stdout, expected_help());
        assert!(runtime.spawned.is_empty());
    }
}

/// @brief REQ-007, REQ-009, REQ-010, REQ-011, REQ-012, REQ-013 (TST-006):
///        an absent cache triggers one request; a newer release prints the
///        bright green note and the cache holds four fields with +3600.
#[test]
fn test_absent_cache_triggers_request_and_writes_cache_3600() {
    let sandbox = TempDir::new("check-newer");
    let home = sandbox.home();
    let newer = newer_installed_version();
    let mut runtime = FakeRuntime {
        now_epoch: 1_700_000_000,
        home: Some(home.clone()),
        crates: Some(Ok(crates_body(&newer))),
        ..FakeRuntime::default()
    };
    let outcome = run(&["--help"], &mut runtime);
    assert_eq!(
        outcome.stdout,
        format!(
            "{BRIGHT_GREEN}New version available: {newer} (installed version: {VERSION}){ANSI_RESET}\n{}",
            expected_help()
        )
    );
    assert_eq!(runtime.fetches, [FetchTarget::CratesIo]);
    assert_eq!(
        fs::read_to_string(cache_file(&home)).unwrap(),
        "{\"last_check_epoch\": 1700000000, \"last_check_human\": \"2023-11-14T22:13:20Z\", \"idle_time_epoch\": 1700003600, \"idle_time_human\": \"2023-11-14T23:13:20Z\"}"
    );
}

/// @brief REQ-013 (A-04): an equal or older release prints no notification
///        and still refreshes the cache with the 3600-second idle-delay.
#[test]
fn test_equal_or_older_release_no_notification_but_cache_refreshed() {
    let sandbox = TempDir::new("check-same");
    let home = sandbox.home();
    for latest in [older_installed_version(), VERSION.to_owned()] {
        let mut runtime = FakeRuntime {
            now_epoch: 1_700_000_000,
            home: Some(home.clone()),
            crates: Some(Ok(crates_body(&latest))),
            ..FakeRuntime::default()
        };
        let outcome = run(&["--help"], &mut runtime);
        assert_eq!(outcome.stdout, expected_help());
        assert_eq!(cached_idle_epoch(&home), 1_700_003_600);
    }
}

/// @brief REQ-008 (TST-005): an unexpired cache skips the request and leaves
///        the cache file untouched; an expired cache triggers the request.
#[test]
fn test_unexpired_cache_skips_request_and_expired_cache_triggers() {
    let sandbox = TempDir::new("gate");
    let home = sandbox.home();
    let mut runtime = gated_runtime(&home);
    let before = fs::read_to_string(cache_file(&home)).unwrap();
    let outcome = run(&["--help"], &mut runtime);
    assert_eq!(outcome.stdout, expected_help());
    assert!(runtime.fetches.is_empty());
    assert_eq!(fs::read_to_string(cache_file(&home)).unwrap(), before);

    seed_cache(&home, runtime.now_epoch);
    runtime.crates = Some(Ok(crates_body(VERSION)));
    let outcome = run(&["--help"], &mut runtime);
    assert_eq!(outcome.stdout, expected_help());
    assert_eq!(runtime.fetches, [FetchTarget::CratesIo]);
}

/// @brief REQ-014, REQ-015 (TST-007): HTTP 503, timeout, and network errors
///        print the bright red note and back off 86400 seconds.
#[test]
fn test_failed_check_prints_red_and_backs_off_86400() {
    let sandbox = TempDir::new("check-failures");
    let cases = [
        (
            FetchError::Status { status: 503 },
            "Version check failed: HTTP 503 Service Unavailable",
        ),
        (
            FetchError::Status { status: 429 },
            "Version check failed: HTTP 429 Too Many Requests",
        ),
        (
            FetchError::Timeout {
                detail: "global".to_owned(),
            },
            "Version check failed: timeout (global)",
        ),
        (
            FetchError::Transport {
                detail: "host not found".to_owned(),
            },
            "Version check failed: network error: host not found",
        ),
        (
            FetchError::Payload {
                detail: "crates.io response misses crate.max_stable_version".to_owned(),
            },
            "Version check failed: payload error: crates.io response misses crate.max_stable_version",
        ),
    ];
    for (case_index, (error, note)) in cases.iter().enumerate() {
        let case_home = sandbox.path().join(format!("home-{case_index}"));
        let mut runtime = FakeRuntime {
            now_epoch: 1_700_000_000,
            home: Some(case_home.clone()),
            crates: Some(Err(error.clone())),
            ..FakeRuntime::default()
        };
        let outcome = run(&["--help"], &mut runtime);
        assert_eq!(
            outcome.stdout,
            format!("{BRIGHT_RED}{note}{ANSI_RESET}\n{}", expected_help())
        );
        assert_eq!(cached_idle_epoch(&case_home), 1_700_086_400);
    }
}

/// @brief REQ-047 (TST-028): a mocked version with a non-integer suffix
///        compares through its leading integers and prints no error note.
#[test]
fn test_mocked_version_with_non_integer_suffix_uses_leading_integers() {
    let sandbox = TempDir::new("check-rc");
    let home = sandbox.home();
    let newer = format!("{}rc1", newer_installed_version());
    let body = format!(r#"{{"crate":{{"max_version":"{newer}"}}}}"#);
    let mut runtime = FakeRuntime {
        now_epoch: 1_700_000_000,
        home: Some(home.clone()),
        crates: Some(Ok(body.to_owned())),
        ..FakeRuntime::default()
    };
    let outcome = run(&["--help"], &mut runtime);
    assert_eq!(
        outcome.stdout,
        format!(
            "{BRIGHT_GREEN}New version available: {newer} (installed version: {VERSION}){ANSI_RESET}\n{}",
            expected_help()
        )
    );
    assert_eq!(cached_idle_epoch(&home), 1_700_003_600);
}

/// @brief REQ-042, REQ-043 (TST-025): `disable-version-check: yes` skips the
///        automatic check entirely (no request, no cache write).
#[test]
fn test_disable_version_check_yes_skips_gated_check() {
    let sandbox = TempDir::new("disabled");
    let home = sandbox.home();
    write_config(
        &home,
        "{\n  \"version_check\": {\n    \"disable-version-check\": \"yes\"\n  }\n}\n",
    );
    let mut runtime = FakeRuntime {
        now_epoch: 1_700_000_000,
        home: Some(home.clone()),
        ..FakeRuntime::default()
    };
    let outcome = run(&["--help"], &mut runtime);
    assert_eq!(outcome.code, 0);
    assert_eq!(outcome.stdout, expected_help());
    assert!(runtime.fetches.is_empty());
    assert!(!cache_file(&home).exists());
}

/// @brief REQ-044 (TST-025): absent, unreadable-classified (malformed,
///        non-object), and stale-schema configuration files keep the check enabled.
#[test]
fn test_disable_version_check_absent_or_malformed_keeps_check_enabled() {
    let sandbox = TempDir::new("tolerant");
    let payloads: [Option<&str>; 6] = [
        None,
        Some("not json"),
        Some("[1, 2]"),
        Some("\"yes\""),
        Some(r#"{"legacy_section":{"x":"1"},"version_check":{"old_switch":"yes"}}"#),
        Some(r#"{"version_check":{"disable-version-check":"maybe"}}"#),
    ];
    for payload in payloads {
        let home = sandbox.path().join(format!(
            "home-{}",
            SANDBOX_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        if let Some(text) = payload {
            write_config(&home, text);
        }
        let mut runtime = FakeRuntime {
            now_epoch: 1_700_000_000,
            home: Some(home.clone()),
            crates: Some(Ok(crates_body(VERSION))),
            ..FakeRuntime::default()
        };
        let outcome = run(&["--help"], &mut runtime);
        assert_eq!(outcome.stdout, expected_help(), "payload: {payload:?}");
        assert_eq!(runtime.fetches, [FetchTarget::CratesIo]);
        assert!(cache_file(&home).is_file());
    }
}

/// @brief REQ-045 (TST-026): `--ver` fetches both sources and refreshes the
///        cache even when the automatic check is disabled.
#[test]
fn test_ver_report_active_when_version_check_disabled() {
    let sandbox = TempDir::new("disabled-ver");
    let home = sandbox.home();
    write_config(
        &home,
        r#"{"version_check":{"disable-version-check":"yes"}}"#,
    );
    let mut runtime = FakeRuntime {
        now_epoch: 1_700_000_000,
        home: Some(home.clone()),
        crates: Some(Ok(crates_body("0.2.0"))),
        github: Some(Ok(github_body("v0.2.0"))),
        ..FakeRuntime::default()
    };
    let outcome = run(&["--version"], &mut runtime);
    assert_eq!(
        outcome.stdout,
        format!(
            "Current Installed  : {VERSION}\nLatest @ crates.io : 0.2.0\nLatest @ GitHub    : 0.2.0\n"
        )
    );
    assert_eq!(
        runtime.fetches,
        [FetchTarget::CratesIo, FetchTarget::GitHub]
    );
    assert_eq!(cached_idle_epoch(&home), 1_700_003_600);
}

/// @brief REQ-046 (TST-027): an unwritable cache directory never aborts the
///        dispatch, never prints, and never changes the exit status.
#[test]
fn test_cache_write_failure_does_not_abort_dispatch() {
    let sandbox = TempDir::new("unwritable");
    let home = sandbox.home();
    #[cfg(unix)]
    {
        let probe = home.join("probe");
        fs::write(&probe, b"probe").unwrap();
        fs::set_permissions(&home, fs::Permissions::from_mode(0o555)).unwrap();
        if fs::write(&probe, b"again").is_ok() {
            fs::set_permissions(&home, fs::Permissions::from_mode(0o755)).unwrap();
            eprintln!("SKIP: the test user overrides directory permissions");
            return;
        }
    }
    let newer = newer_installed_version();
    let mut runtime = FakeRuntime {
        now_epoch: 1_700_000_000,
        home: Some(home.clone()),
        crates: Some(Ok(crates_body(&newer))),
        ..FakeRuntime::default()
    };
    let outcome = run(&["--help"], &mut runtime);
    assert_eq!(outcome.code, 0);
    assert_eq!(
        outcome.stdout,
        format!(
            "{BRIGHT_GREEN}New version available: {newer} (installed version: {VERSION}){ANSI_RESET}\n{}",
            expected_help()
        )
    );
    assert_eq!(outcome.stderr, "");
    assert!(!cache_file(&home).exists());
}

/// @brief `version_check::write_cache` reports errors structurally while
///        `persist_cache` swallows them (REQ-046); a closed gate performs no
///        request (REQ-008).
#[test]
fn test_write_cache_reports_errors_and_persist_cache_swallows_them() {
    let sandbox = TempDir::new("cache-api");
    let blocked = sandbox.path().join("file");
    fs::write(&blocked, b"regular file").unwrap();
    let target = blocked.join("nested/cache.json");
    assert!(version_check::write_cache(&target, 0, 3_600).is_err());
    version_check::persist_cache(&target, 0, 3_600);

    let valid = sandbox.path().join("ok/cache.json");
    version_check::write_cache(&valid, 1_700_000_000, 86_400).unwrap();
    let reloaded = version_check::read_cache(&valid).unwrap();
    assert_eq!(
        reloaded[CACHE_FIELD_IDLE_TIME_EPOCH].as_i64(),
        Some(1_700_086_400)
    );
    let mut environment = CheckEnv {
        transport: &mut PanicTransport,
        cache_path: valid.clone(),
        now_epoch: 5,
    };
    let mut out: Vec<u8> = Vec::new();
    version_check::run_version_check(&mut environment, "0.1.0", false, &mut out).unwrap();
    assert!(out.is_empty());

    assert!(version_check::read_cache(&sandbox.path().join("missing")).is_none());
    fs::write(&valid, "[]").unwrap();
    assert!(version_check::read_cache(&valid).is_none());
    assert!(version_check::read_cache(&blocked).is_none());
}

/// @brief Transport that panics on use (gate must stay closed).
struct PanicTransport;

impl version_check::Transport for PanicTransport {
    /// @brief Panic because no request is expected.
    /// @param _target Unused target.
    /// @return Never returns.
    fn fetch(&mut self, _target: FetchTarget) -> Result<String, FetchError> {
        panic!("no HTTPS request is expected")
    }
}

// ---------------------------------------------------------------------------
// L1: configuration CLI and renderer
// ---------------------------------------------------------------------------

/// @brief REQ-019, REQ-020 (TST-008): golden whole-tree and subtree outputs.
#[test]
fn test_print_and_info_render_schema_tree_golden() {
    let sandbox = TempDir::new("golden");
    let home = sandbox.home();
    let cases = [
        (&["--print"][..], GOLDEN_PRINT),
        (&["--info"][..], GOLDEN_INFO),
        (&["--print", "version_check"][..], GOLDEN_PRINT_SECTION),
        (
            &["--print", "version_check:disable-version-check"][..],
            GOLDEN_PRINT_PARAMETER,
        ),
        (&["--info", "version_check"][..], GOLDEN_INFO_SECTION),
        (
            &["--info", "version_check:disable-version-check"][..],
            GOLDEN_INFO_PARAMETER,
        ),
    ];
    for (args, golden) in cases {
        let mut runtime = gated_runtime(&home);
        let outcome = run(args, &mut runtime);
        assert_eq!(outcome.code, 0, "args: {args:?}");
        assert_eq!(outcome.stderr, "", "args: {args:?}");
        assert_eq!(outcome.stdout, golden, "args: {args:?}");
    }
    assert_eq!(
        fs::read_to_string(config_file(&home)).unwrap(),
        "{}\n",
        "REQ-052: bootstrap stores the empty object of the sparse storage (REQ-049)"
    );
}

/// @brief TST-008 (stale-schema tolerance): content persisted by an older
///        schema renders through the schema projection while strict reads fail.
#[test]
fn test_print_and_info_render_schema_tree_from_stale_schema_file() {
    let sandbox = TempDir::new("stale");
    let home = sandbox.home();
    write_config(
        &home,
        r#"{"legacy_section": {"x": "1"}, "version_check": {"disable-version-check": "yes", "old_param": 5}}"#,
    );
    let mut runtime = gated_runtime(&home);
    let printed = run(&["--print"], &mut runtime);
    assert_eq!(printed.code, 0);
    assert!(printed
        .stdout
        .contains("└── disable-version-check = \"yes\" (custom | default: \"no\")"));
    assert!(printed.stdout.contains("│ [*] │ \"yes\" │"));
    assert!(!printed.stdout.contains("legacy_section"));
    let info = run(&["--info"], &mut runtime);
    assert_eq!(info.code, 0);
    assert!(info.stdout.starts_with(config_render::ROOT_HEADING_INFO));
    let strict = run(
        &["--get", "version_check:disable-version-check"],
        &mut runtime,
    );
    assert_eq!(strict.code, 1);
    assert_eq!(strict.stdout, "");
    assert_eq!(
        strict.stderr,
        "Error: configuration sections mismatch; unknown sections: ['legacy_section']\n"
    );
}

/// @brief TST-009: tree edges match the schema topology and every detail line
///        carries the continuation prefix of its owning node.
#[test]
fn test_print_tree_edges_match_schema_and_details_carry_owner_prefix() {
    let sandbox = TempDir::new("tree-shape");
    let home = sandbox.home();
    let mut runtime = gated_runtime(&home);
    for args in [("--print", GOLDEN_PRINT), ("--info", GOLDEN_INFO)] {
        let outcome = run(&[args.0], &mut runtime);
        assert_eq!(outcome.stdout, args.1);
    }
    for text in [GOLDEN_PRINT, GOLDEN_INFO] {
        let mut owner_prefix: Option<String> = None;
        let mut node_count = 0;
        for line in text.lines().skip(1) {
            let stem = line.trim_start_matches(['│', ' ']);
            let prefix = &line[..line.len() - stem.len()];
            if stem.starts_with(config_render::EDGE_BRANCH)
                || stem.starts_with(config_render::EDGE_LAST)
            {
                node_count += 1;
                let is_last = stem.starts_with(config_render::EDGE_LAST);
                let own = if is_last {
                    config_render::PREFIX_INDENT
                } else {
                    config_render::PREFIX_CONTINUE
                };
                owner_prefix = Some(format!("{prefix}{own}"));
            } else {
                let owner = owner_prefix.clone().expect("detail line follows a node");
                assert!(
                    line.starts_with(&owner),
                    "detail line without owner prefix: {line}"
                );
            }
        }
        let node_total: usize = config::SCHEMA
            .iter()
            .map(|section| 1 + section.params.len())
            .sum();
        assert_eq!(node_count, node_total);
    }
    let table = config_render::format_table(&["A", "B"], &[vec!["x".to_owned(), "yy".to_owned()]]);
    assert_eq!(
        table,
        [
            "╭───┬────╮",
            "│ A │ B  │",
            "╞═══╪════╡",
            "│ x │ yy │",
            "╰───┴────╯"
        ]
    );
}

/// @brief Classifies one output line of the `--print` and `--info` tree.
/// @details Border lines consist only of table glyphs; data rows start with
///          `│ ` and end with ` │`; tree lines carry edge markers or text.
/// @param line Output line.
/// @return `Some(true)` for a border, `Some(false)` for a data row, `None` otherwise.
fn table_line_kind(line: &str) -> Option<bool> {
    let trimmed = line.trim_start_matches(' ');
    let glyphs: Vec<char> = config_render::TABLE_GLYPHS
        .iter()
        .flat_map(|glyph| glyph.chars())
        .collect();
    if trimmed.chars().all(|character| glyphs.contains(&character)) {
        return Some(true);
    }
    if trimmed.starts_with("│ ") && trimmed.ends_with(" │") {
        return Some(false);
    }
    None
}

/// @brief DES-053 to DES-056 (TST-024): every table uses only the mandated
///        glyphs with rounded corners, the double-line header separator, and
///        single-line row separators; every table line shares one width.
#[test]
fn test_print_and_info_tables_follow_glyph_contract() {
    let sandbox = TempDir::new("glyphs");
    let home = sandbox.home();
    let mut runtime = gated_runtime(&home);
    for args in ["--print", "--info"] {
        let outcome = run(&[args], &mut runtime);
        assert_eq!(outcome.code, 0);
        // @brief Strip tree continuation segments (`│   ` / `    `) to isolate every table block.
        let stripped: Vec<String> = outcome
            .stdout
            .lines()
            .map(|line| {
                let mut rest = line;
                loop {
                    if let Some(next) = rest.strip_prefix("│   ") {
                        rest = next;
                    } else if let Some(next) = rest.strip_prefix("    ") {
                        rest = next;
                    } else {
                        break;
                    }
                }
                rest.to_owned()
            })
            .collect();
        let mut tables: Vec<Vec<&str>> = Vec::new();
        let mut current: Vec<&str> = Vec::new();
        for line in &stripped {
            if table_line_kind(line).is_some() {
                current.push(line.as_str());
            } else if !current.is_empty() {
                tables.push(std::mem::take(&mut current));
            }
        }
        if !current.is_empty() {
            tables.push(current);
        }
        assert_eq!(tables.len(), 5, "{args}: expected five Selection tables");
        for table in tables {
            assert!(table.len() >= 5 && table.len() % 2 == 1, "{args}: {table:?}");
            let width = config_render::display_width(table[0]);
            for (index, line) in table.iter().enumerate() {
                assert_eq!(
                    config_render::display_width(line),
                    width,
                    "misaligned: {line}"
                );
                for forbidden in [
                    "┌", "┐", "└", "┘", "━", "╔", "╗", "╚", "╝", "╠", "╣", "╦", "╩", "╬", "\u{1b}",
                ] {
                    assert!(
                        !line.contains(forbidden),
                        "forbidden glyph {forbidden} in {line}"
                    );
                }
                let expected_border = index % 2 == 0;
                assert_eq!(table_line_kind(line), Some(expected_border), "{line}");
            }
            assert!(table[0].starts_with('╭') && table[0].ends_with('╮'), "{}", table[0]);
            assert!(table[1].starts_with("│ ") && table[1].ends_with(" │"));
            assert!(
                table[2].starts_with('╞')
                    && table[2].contains('═')
                    && table[2].contains('╪')
                    && table[2].ends_with('╡')
            );
            for separator in table.iter().skip(4).step_by(2).take((table.len() - 5) / 2) {
                assert!(
                    separator.starts_with('├') && separator.contains('┼') && separator.ends_with('┤'),
                    "{separator}"
                );
            }
            let bottom = table.last().unwrap();
            assert!(bottom.starts_with('╰') && bottom.contains('┴') && bottom.ends_with('╯'), "{bottom}");
        }
    }
    let single = config_render::format_table(&["H"], &[vec!["a".to_owned()]]);
    assert_eq!(single, ["╭───╮", "│ H │", "╞═══╡", "│ a │", "╰───╯"]);
}

/// @brief REQ-016 to REQ-021 (TST-010): round trip through the configuration
///        CLI with an isolated `$HOME`.
#[test]
fn test_version_check_parameter_config_cli_round_trip() {
    let sandbox = TempDir::new("config-cli");
    let home = sandbox.home();
    let step = |args: &[&str]| run(args, &mut gated_runtime(&home));
    let path = "version_check:disable-version-check";

    let outcome = step(&["--get", path]);
    assert_eq!((outcome.code, outcome.stdout.as_str()), (0, "\"no\"\n"));
    assert_eq!(outcome.stderr, "");

    let outcome = step(&["--set", path, "yes"]);
    assert_eq!(
        (
            outcome.code,
            outcome.stdout.as_str(),
            outcome.stderr.as_str()
        ),
        (0, "", "")
    );
    assert_eq!(
        fs::read_to_string(config_file(&home)).unwrap(),
        "{\n  \"version_check\": {\n    \"disable-version-check\": \"yes\"\n  }\n}\n"
    );

    let outcome = step(&["--get", path]);
    assert_eq!(outcome.stdout, "\"yes\"\n");
    let outcome = step(&["--get", "version_check"]);
    assert_eq!(outcome.stdout, "{\"disable-version-check\": \"yes\"}\n");

    let outcome = step(&["--unset", path]);
    assert_eq!((outcome.code, outcome.stdout.as_str()), (0, ""));
    let outcome = step(&["--get", path]);
    assert_eq!(outcome.stdout, "\"no\"\n");

    let outcome = step(&[
        "--set",
        "version_check",
        "{\"disable-version-check\":\"yes\"}",
    ]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    assert_eq!(step(&["--get", path]).stdout, "\"yes\"\n");
    let outcome = step(&["--unset", "version_check"]);
    assert_eq!(outcome.code, 0);
    assert_eq!(
        step(&["--get", "version_check"]).stdout,
        "{\"disable-version-check\": \"no\"}\n"
    );

    let raw = "{ \"version_check\" : { \"disable-version-check\" : \"no\" } }   ";
    write_config(&home, raw);
    let outcome = step(&["--print-raw"]);
    assert_eq!((outcome.code, outcome.stdout.as_str()), (0, raw));

    write_config(
        &home,
        r#"{"version_check":{"disable-version-check":"yes"}}"#,
    );
    let outcome = step(&["--print", path]);
    assert_eq!(outcome.stdout, GOLDEN_PRINT_PARAMETER_YES);
}

/// @brief REQ-022, REQ-023 (TST-010): unknown or misplaced tokens are rejected
///        with exit 1, a stderr diagnostic, no stdout, and no state change.
#[test]
fn test_config_cli_rejects_unknown_or_misplaced_paths() {
    let sandbox = TempDir::new("config-errors");
    let home = sandbox.home();
    write_config(&home, r#"{"version_check":{"disable-version-check":"no"}}"#);
    let before = fs::read_to_string(config_file(&home)).unwrap();
    let cases: [(&[&str], &str); 15] = [
        (&["--get", "bogus"], "Error: unknown configuration section 'bogus' in path 'bogus'; valid sections: version_check, http, capture, alerting, logging, auto_update, web_push\n"),
        (&["--get", "Version_Check"], "Error: unknown configuration section 'Version_Check' in path 'Version_Check'; valid sections: version_check, http, capture, alerting, logging, auto_update, web_push\n"),
        (&["--get", "version_check:nope"], "Error: unknown parameter 'nope' in section version_check; valid parameters: disable-version-check\n"),
        (&["--get", "version_check:disable-version-check:extra"], "Error: invalid configuration path 'version_check:disable-version-check:extra': the schema defines at most Section:Parameter; array, map, and index tokens are not part of this schema\n"),
        (&["--get", ""], "Error: configuration path must not be empty\n"),
        (&["--get", "version_check:"], "Error: invalid configuration path 'version_check:': empty path token\n"),
        (&["--get"], "Error: --get expects exactly 1 operand(s); usage examples: '--get version_check' or '--get version_check:disable-version-check'\n"),
        (&["--get", "version_check", "extra"], "Error: --get expects exactly 1 operand(s); usage examples: '--get version_check' or '--get version_check:disable-version-check'\n"),
        (&["--set", "version_check:disable-version-check", "maybe"], "Error: invalid value for disable-version-check: 'maybe'; allowed values: no, yes\n"),
        (&["--set", "version_check:disable-version-check"], "Error: --set expects exactly 2 operand(s); usage examples: '--set version_check:disable-version-check no' or '--set version_check {\"disable-version-check\":\"no\"}'\n"),
        (&["--set", "version_check", "nope"], "Error: value for section version_check is not valid JSON: "),
        (&["--set", "version_check", "{\"disable-version-check\":\"maybe\"}"], "Error: invalid value for version_check:disable-version-check: \"maybe\"; allowed values: no, yes\n"),
        (&["--unset", "a:b:c"], "Error: unknown configuration section 'a' in path 'a:b:c'; valid sections: version_check, http, capture, alerting, logging, auto_update, web_push\n"),
        (&["--print-raw", "extra"], "Error: --print-raw expects exactly 0 operand(s); usage examples: '--print-raw' or '--print-raw version_check'\n"),
        (&["--info", "x", "y"], "Error: --info expects 0 or 1 operand(s); usage examples: '--info' or '--info version_check'\n"),
    ];
    for (args, diagnostic) in cases {
        let mut runtime = gated_runtime(&home);
        let outcome = run(args, &mut runtime);
        assert_eq!(outcome.code, 1, "args: {args:?}");
        assert_eq!(outcome.stdout, "", "args: {args:?}");
        if diagnostic.ends_with(": ") {
            assert!(
                outcome.stderr.starts_with(diagnostic),
                "args: {args:?}: {}",
                outcome.stderr
            );
        } else {
            assert_eq!(outcome.stderr, diagnostic, "args: {args:?}");
        }
        assert_eq!(fs::read_to_string(config_file(&home)).unwrap(), before);
    }
    for (args, diagnostic) in [
        (&["--print", "a:b"][..], "Error: unknown configuration section 'a' in path 'a:b'; valid sections: version_check, http, capture, alerting, logging, auto_update, web_push"),
        (&["--print", "a:b:c"][..], "Error: unknown configuration section 'a' in path 'a:b:c'; valid sections: version_check, http, capture, alerting, logging, auto_update, web_push"),
        (&["--info", "version_check:nope"][..], "Error: unknown parameter 'nope' in section version_check"),
        (&["--print", ""][..], "Error: configuration path must not be empty"),
    ] {
        let outcome = run(args, &mut gated_runtime(&home));
        assert_eq!((outcome.code, outcome.stdout.as_str()), (1, ""));
        assert!(outcome.stderr.starts_with(diagnostic), "args: {args:?}: {}", outcome.stderr);
    }
}

/// @brief REQ-087, REQ-088 (TST-056): the capture parameters round-trip through the
///        configuration CLI and reject invalid values.
/// @details expected_output = `--get` prints the schema defaults `""`, `"5"`, `"300"`, and
///          `"12"` without persisting them; `--set capture:devices` persists an ordered
///          two-meter list that `--get` returns verbatim; broadcast units, zero ports,
///          duplicates, host names, missing units, zero or negative periods, and non-numeric
///          values exit 1 with a diagnostic and leave the file untouched; `--unset capture`
///          restores the defaults; expected_exception = none.
#[test]
fn test_capture_parameters_config_cli_round_trip() {
    let sandbox = TempDir::new("capture-config");
    let home = sandbox.home();
    for (path, value) in [
        ("capture:devices", "\"\"\n"),
        ("capture:poll-seconds", "\"5\"\n"),
        ("capture:save-seconds", "\"300\"\n"),
        ("capture:retention-months", "\"12\"\n"),
        ("capture:data-dir", "\"~/.cache/eastronsdmmonitor\"\n"),
        ("capture:peak-hold-seconds", "\"600\"\n"),
    ] {
        let outcome = run(&["--get", path], &mut gated_runtime(&home));
        assert_eq!(
            (outcome.code, outcome.stdout.as_str(), outcome.stderr.as_str()),
            (0, value, ""),
            "{path}"
        );
    }
    assert_eq!(
        fs::read_to_string(config_file(&home)).unwrap(),
        "{}\n",
        "REQ-051: schema defaults are not persisted"
    );
    let meters = "192.0.2.10:1470/1,192.0.2.11:1470/3";
    let outcome = run(&["--set", "capture:devices", meters], &mut gated_runtime(&home));
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    let outcome = run(&["--get", "capture:devices"], &mut gated_runtime(&home));
    assert_eq!(outcome.stdout, format!("\"{meters}\"\n"));
    for (path, raw) in [
        ("capture:devices", "192.0.2.10:1470/0"),
        ("capture:devices", "192.0.2.10:1470/248"),
        ("capture:devices", "192.0.2.10:0/1"),
        ("capture:devices", "192.0.2.10:1470/1,192.0.2.10:1470/1"),
        ("capture:devices", "meter.local:1470/1"),
        ("capture:devices", "192.0.2.10:1470"),
        ("capture:poll-seconds", "0"),
        ("capture:poll-seconds", "abc"),
        ("capture:retention-months", "-1"),
        ("capture:peak-hold-seconds", "0"),
        ("capture:peak-hold-seconds", "-1"),
        ("capture:peak-hold-seconds", "65536"),
        ("capture:peak-hold-seconds", "abc"),
    ] {
        let before = fs::read_to_string(config_file(&home)).unwrap();
        let outcome = run(&["--set", path, raw], &mut gated_runtime(&home));
        assert_eq!((outcome.code, outcome.stdout.as_str()), (1, ""), "{path} {raw}");
        assert!(
            outcome.stderr.starts_with("Error: invalid value for"),
            "{path} {raw}: {}",
            outcome.stderr
        );
        assert_eq!(
            fs::read_to_string(config_file(&home)).unwrap(),
            before,
            "{path} {raw}: a rejected write leaves the file untouched"
        );
    }
    let outcome = run(
        &["--set", "capture:peak-hold-seconds", "120"],
        &mut gated_runtime(&home),
    );
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    let outcome = run(&["--get", "capture:peak-hold-seconds"], &mut gated_runtime(&home));
    assert_eq!(outcome.stdout, "\"120\"\n");
    let outcome = run(
        &["--unset", "capture:peak-hold-seconds"],
        &mut gated_runtime(&home),
    );
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    let outcome = run(&["--get", "capture:peak-hold-seconds"], &mut gated_runtime(&home));
    assert_eq!(outcome.stdout, "\"600\"\n");
    let outcome = run(&["--unset", "capture"], &mut gated_runtime(&home));
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    assert_eq!(fs::read_to_string(config_file(&home)).unwrap(), "{}\n");
}

/// @brief REQ-023: malformed, non-object, and unreadable configuration files
///        fail with one stderr diagnostic and exit 1; an absent file bootstraps.
#[test]
fn test_config_cli_fails_cleanly_on_invalid_file_and_bootstraps_when_absent() {
    let sandbox = TempDir::new("config-invalid");
    let home = sandbox.home();
    let outcome = run(&["--get", "version_check"], &mut gated_runtime(&home));
    assert_eq!(outcome.code, 0, "absent file bootstraps with defaults");
    assert_eq!(outcome.stdout, "{\"disable-version-check\": \"no\"}\n");

    for (text, diagnostic) in [
        ("{broken", "Error: invalid JSON in "),
        ("[1]", "Error: configuration root must be a JSON object; got array\n"),
        (r#"{"version_check":5}"#, "Error: section version_check must be a JSON object; got number\n"),
        (r#"{"version_check":{"disable-version-check":true}}"#, "Error: invalid value for version_check:disable-version-check: true; allowed values: no, yes\n"),
        (r#"{"version_check":{"disable-version-check":"no","extra":1}}"#, "Error: section version_check parameters mismatch; unknown: ['extra']\n"),
    ] {
        write_config(&home, text);
        let outcome = run(&["--get", "version_check:disable-version-check"], &mut gated_runtime(&home));
        assert_eq!((outcome.code, outcome.stdout.as_str()), (1, ""), "file: {text}");
        assert!(outcome.stderr.starts_with(diagnostic), "file: {text}: {}", outcome.stderr);
    }
    assert_eq!(
        config::config_path(Path::new("/home/user")).to_str(),
        Some("/home/user/.config/eastronsdmmonitor/config.json")
    );
}

/// @brief REQ-049 to REQ-053, DES-101 (TST-042): the configuration file
///        stores only non-default values.
/// @details expected_output = empty-object bootstrap, removal of
///          default-valued members through `--set` of the schema default
///          and through every `--unset`, exactly one override member after
///          a non-default `--set`, default resolution through `--get`, and
///          successful validation of sparse files written directly;
///          expected_exception = none.
#[test]
fn test_config_file_stores_only_non_default_values() {
    let sandbox = TempDir::new("sparse-storage");
    let home = sandbox.home();
    let step = |args: &[&str]| run(args, &mut gated_runtime(&home));
    let path = "version_check:disable-version-check";

    // REQ-052: the absent file bootstraps as an empty JSON object.
    assert_eq!(step(&["--get", path]).stdout, "\"no\"\n");
    assert_eq!(fs::read_to_string(config_file(&home)).unwrap(), "{}\n");

    // REQ-050: `--set` of the schema default removes the member (REQ-051).
    let outcome = step(&["--set", path, "no"]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    assert_eq!(fs::read_to_string(config_file(&home)).unwrap(), "{}\n");

    // REQ-049: the non-default value persists as the only override member.
    let outcome = step(&["--set", path, "yes"]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    assert_eq!(
        fs::read_to_string(config_file(&home)).unwrap(),
        "{\n  \"version_check\": {\n    \"disable-version-check\": \"yes\"\n  }\n}\n"
    );

    // REQ-051: `--unset` removes the member and the emptied section.
    let outcome = step(&["--unset", path]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    assert_eq!(fs::read_to_string(config_file(&home)).unwrap(), "{}\n");
    assert_eq!(step(&["--get", path]).stdout, "\"no\"\n");
    assert_eq!(
        step(&["--get", "version_check"]).stdout,
        "{\"disable-version-check\": \"no\"}\n"
    );

    // REQ-018, REQ-051: a whole-section `--unset` is removal-only.
    let outcome = step(&["--unset", "version_check"]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    assert_eq!(fs::read_to_string(config_file(&home)).unwrap(), "{}\n");

    // DES-101: a whole-section `--set` holding only defaults stores `{}`.
    let outcome = step(&[
        "--set",
        "version_check",
        "{\"disable-version-check\":\"no\"}",
    ]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    assert_eq!(fs::read_to_string(config_file(&home)).unwrap(), "{}\n");

    // REQ-053: sparse files written directly validate and resolve defaults.
    write_config(
        &home,
        r#"{"version_check":{"disable-version-check":"yes"}}"#,
    );
    assert_eq!(step(&["--get", path]).stdout, "\"yes\"\n");
    let outcome = step(&["--unset", "version_check"]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    assert_eq!(fs::read_to_string(config_file(&home)).unwrap(), "{}\n");
}

/// @brief DES-014: atomic persistence keeps the prior file and leaves no
///        temporary file when the write cannot be prepared.
#[test]
fn test_atomic_write_preserves_prior_file_on_failure() {
    let sandbox = TempDir::new("atomic");
    let home = sandbox.home();
    write_config(&home, r#"{"version_check":{"disable-version-check":"no"}}"#);
    let file = config_file(&home);
    let directory = file.parent().unwrap();
    #[cfg(unix)]
    {
        fs::set_permissions(directory, fs::Permissions::from_mode(0o555)).unwrap();
        let probe = directory.join("probe");
        if fs::write(&probe, b"probe").is_ok() {
            let _ = fs::remove_file(&probe);
            fs::set_permissions(directory, fs::Permissions::from_mode(0o755)).unwrap();
            eprintln!("SKIP: the test user overrides directory permissions");
        } else {
            let outcome = run(
                &["--set", "version_check:disable-version-check", "yes"],
                &mut gated_runtime(&home),
            );
            assert_eq!((outcome.code, outcome.stdout.as_str()), (1, ""));
            assert!(
                outcome
                    .stderr
                    .starts_with("Error: cannot prepare configuration write: "),
                "{}",
                outcome.stderr
            );
            assert_eq!(
                fs::read_to_string(&file).unwrap(),
                r#"{"version_check":{"disable-version-check":"no"}}"#
            );
            let leftovers: Vec<_> = fs::read_dir(directory).unwrap().flatten().collect();
            assert_eq!(leftovers.len(), 1);
            fs::set_permissions(directory, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let outcome = run(
        &["--set", "version_check:disable-version-check", "yes"],
        &mut gated_runtime(&home),
    );
    assert_eq!(outcome.code, 0);
    let leftovers: Vec<_> = fs::read_dir(directory).unwrap().flatten().collect();
    assert_eq!(leftovers.len(), 1);
    #[cfg(unix)]
    assert_ne!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0);
}

// ---------------------------------------------------------------------------
// L3: deployed binaries, tracked fixtures, and repository scripts
// ---------------------------------------------------------------------------

/// @brief REQ-048 (TST-031): the short-name binary dispatches identically to
///        the long-name binary.
#[test]
fn test_short_name_binary_dispatches_identically_to_long_name() {
    let sandbox = TempDir::new("binaries");
    let home = sandbox.home();
    seed_cache(&home, i64::MAX / 2);
    let outputs: Vec<Output> = [
        env!("CARGO_BIN_EXE_eastronsdmmonitor"),
        env!("CARGO_BIN_EXE_sdm"),
    ]
    .iter()
    .map(|binary| {
        Command::new(binary)
            .arg("--help")
            .env("HOME", &home)
            .output()
            .expect("run deployed binary")
    })
    .collect();
    assert!(outputs.iter().all(|output| output.status.success()));
    let first = String::from_utf8(outputs[0].stdout.clone()).unwrap();
    assert_eq!(first, expected_help());
    assert_eq!(outputs[0].stdout, outputs[1].stdout);
    assert!(outputs.iter().all(|output| output.stderr.is_empty()));
    assert!(!config_file(&home).exists());
}

/// @brief DES-015, CTN-010 (TST-012): every workflow pin runs on Node24 or later.
#[test]
fn test_release_workflow_pins_follow_node24_contract() {
    let workflow = fixture(".github/workflows/release-cargo.yml");
    let pins: Vec<String> = workflow
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("uses:")
                .map(|token| token.trim().to_owned())
        })
        .collect();
    assert_eq!(
        pins,
        [
            "actions/checkout@v5",
            "actions/checkout@v5",
            "dtolnay/rust-toolchain@stable",
            "actions/upload-artifact@v5",
            "actions/checkout@v5",
            "actions/download-artifact@v6",
            "mikepenz/release-changelog-builder-action@v6",
            "softprops/action-gh-release@v3",
            "actions/checkout@v5",
            "dtolnay/rust-toolchain@stable",
            "rust-lang/crates-io-auth-action@v1",
        ]
    );
    for pin in &pins {
        let (action, version) = pin.rsplit_once('@').unwrap();
        let minimum = NODE24_ACTION_MIN_MAJOR
            .iter()
            .find(|(name, _)| *name == action)
            .unwrap_or_else(|| panic!("unlisted action: {pin}"))
            .1;
        if action == "dtolnay/rust-toolchain" {
            assert_eq!(version, "stable");
            continue;
        }
        let major: u32 = version[1..].parse().unwrap();
        assert!(major >= minimum, "{pin}");
    }
    for variable in NODE20_FALLBACK_VARIABLES {
        assert!(!workflow.contains(variable), "{variable}");
    }
}

/// @brief Returns the block of one top-level workflow job (header included).
/// @details Scans the two-space-indented job headers until the next one.
/// @param workflow Workflow text.
/// @param name Job key.
/// @return Job block text.
fn job_block(workflow: &str, name: &str) -> String {
    let lines: Vec<&str> = workflow.lines().collect();
    let header = format!("  {name}:");
    let start = lines.iter().position(|line| *line == header).unwrap();
    let end = lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, line)| {
            line.starts_with("  ") && !line.starts_with("   ") && line.trim_end().ends_with(':')
        })
        .map(|(index, _)| index)
        .unwrap_or(lines.len());
    lines[start..end].join("\n")
}

/// @brief DES-016, DES-017, DES-018 (TST-015): OIDC publish job gated on
///        master tags; the build and release jobs run for every canonical tag.
#[test]
fn test_release_workflow_jobs_follow_trusted_publisher_contract() {
    let workflow = fixture(".github/workflows/release-cargo.yml");
    assert_eq!(
        Path::new(".github/workflows/release-cargo.yml")
            .file_name()
            .unwrap(),
        "release-cargo.yml"
    );
    let workflows = Path::new(REPO_ROOT).join(".github/workflows");
    let names: Vec<String> = fs::read_dir(&workflows)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["release-cargo.yml"]);
    assert!(workflow.contains("- 'v[0-9]+.[0-9]+.[0-9]+'"));
    assert!(workflow.contains("  id-token: write"));

    let publish = job_block(&workflow, "publish-crates-io");
    assert!(
        publish.contains("needs: [check-branch, release]"),
        "{publish}"
    );
    assert!(publish.contains("if: needs.check-branch.outputs.is_master == 'true'"));
    assert!(publish.contains("id-token: write"));
    assert!(publish.contains("uses: actions/checkout@v5"));
    assert!(publish.contains("run: cargo publish"));

    let release = job_block(&workflow, "release");
    assert!(!release.contains("is_master"));
    assert!(!release
        .lines()
        .any(|line| line.trim_start().starts_with("if:")));
    assert!(release.contains("uses: actions/checkout@v5"));
    assert!(release.contains("softprops/action-gh-release@v3"));

    let build = job_block(&workflow, "build");
    assert!(!build.contains("is_master"));
    assert!(!build
        .lines()
        .any(|line| line.trim_start().starts_with("if:")));
    assert!(!build.contains("needs:"), "{build}");
    assert!(build.contains("uses: actions/checkout@v5"));

    let check = job_block(&workflow, "check-branch");
    assert!(check.contains("is_master=true") && check.contains("is_master=false"));
}

/// @brief DES-015, DES-016, DES-017 (TST-015): the crates.io publish job
///        exchanges the GitHub OIDC token for a short-lived crates.io token.
/// @details Parses the `publish-crates-io` job block of
///          `.github/workflows/release-cargo.yml` and asserts that the official
///          `rust-lang/crates-io-auth-action@v1` step (Node24 runtime, DES-015)
///          runs before `cargo publish --locked` and that the publish step
///          receives the exchanged token through the `CARGO_REGISTRY_TOKEN`
///          environment variable (DES-017), the credential channel consumed by
///          `cargo publish`; without this exchange the job fails with
///          `error: no token found` because no long-lived secret is configured.
/// @satisfies DES-015, DES-016, DES-017
/// @see job_block
#[test]
fn test_release_workflow_publish_exchanges_oidc_token() {
    let workflow = fixture(".github/workflows/release-cargo.yml");
    let publish = job_block(&workflow, "publish-crates-io");
    assert!(
        publish.contains("uses: rust-lang/crates-io-auth-action@v1"),
        "{publish}"
    );
    assert!(publish.contains("id: auth"), "{publish}");
    assert!(
        publish.contains("CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}"),
        "{publish}"
    );
    let auth = publish
        .find("uses: rust-lang/crates-io-auth-action@v1")
        .unwrap();
    let publish_run = publish.find("run: cargo publish --locked").unwrap();
    assert!(auth < publish_run, "the token exchange precedes the publish");
}

/// @brief DES-041 (TST-020): every job runs on the explicit `ubuntu-24.04` label.
#[test]
fn test_release_workflow_runs_on_pinned_ubuntu_2404() {
    let workflow = fixture(".github/workflows/release-cargo.yml");
    let runners: Vec<&str> = workflow
        .lines()
        .filter(|line| line.contains("runs-on:"))
        .map(|line| line.split("runs-on:").nth(1).unwrap().trim())
        .collect();
    assert_eq!(runners.len(), 4);
    assert!(runners.iter().all(|runner| *runner == "ubuntu-24.04"));
    assert!(!workflow.contains("ubuntu-latest"));
}

/// @brief DES-042, DES-043, DES-083 (TST-021): `scripts/build.sh` is the
///        only build step of the workflow; no other build or check step runs.
#[test]
fn test_release_workflow_runs_only_build_script() {
    let workflow = fixture(".github/workflows/release-cargo.yml");
    for forbidden in [
        "pre-release-check.sh",
        "scripts/clean.sh",
        "cargo build",
        "cargo package",
        "cargo test",
        "cargo check",
        "subject-path",
    ] {
        assert!(!workflow.contains(forbidden), "{forbidden}");
    }
    assert_eq!(workflow.matches("run: bash scripts/build.sh\n").count(), 1);
    assert_eq!(workflow.matches("uses: actions/checkout@v5").count(), 4);
}

/// @brief DES-084 to DES-088 (TST-038): the `build` matrix builds and uploads
///        each target's `dist/`; the `release` job needs `build`, restores all
///        artifacts into `dist/`, regenerates unified `SHA256SUMS`, and attaches
///        every `dist/` file to the GitHub release.
/// @satisfies DES-084 DES-085 DES-086 DES-087 DES-088 TST-038
#[test]
fn test_release_workflow_publishes_dist_artifacts() {
    let workflow = fixture(".github/workflows/release-cargo.yml");
    let build = job_block(&workflow, "build");
    assert!(build.contains("x86_64-unknown-linux-gnu"));
    assert!(build.contains("x86_64-unknown-linux-musl"));
    assert!(build.contains("aarch64-unknown-linux-musl"));
    assert!(build.contains("run: bash scripts/build.sh"));
    assert!(build.contains("uses: dtolnay/rust-toolchain@stable"));
    assert!(build.contains("uses: actions/upload-artifact@v5"));
    assert!(build.contains("name: dist-${{ matrix.target }}\n"));
    assert!(build.contains("path: dist/\n"));
    assert!(build.contains("if-no-files-found: error"));
    assert!(build.contains("find dist -maxdepth 1 -type f"));
    assert!(
        build.find("run: bash scripts/build.sh").unwrap()
            < build.find("uses: actions/upload-artifact@v5").unwrap(),
        "the upload follows the build"
    );

    let release = job_block(&workflow, "release");
    assert!(release.contains("needs: build\n"));
    assert!(release.contains("uses: actions/download-artifact@v6"));
    assert!(release.contains("pattern: dist-*\n"));
    assert!(release.contains("path: dist\n"));
    assert!(release.contains("merge-multiple: true\n"));
    assert!(release.contains("sha256sum"));
    assert!(release.contains("dist/SHA256SUMS"));
    assert!(release.contains("files: dist/*\n"));
    assert!(
        release.find("uses: actions/download-artifact@v6").unwrap()
            < release.find("softprops/action-gh-release@v3").unwrap(),
        "the restore precedes the release creation"
    );
}

/// @brief DES-040 (TST-019): `target/` stays git-ignored.
#[test]
fn test_gitignore_keeps_target_ignored() {
    let output = Command::new("git")
        .args([
            "check-ignore",
            "-v",
            "--no-index",
            "target/eastronsdmmonitor-0.1.0.crate",
        ])
        .current_dir(REPO_ROOT)
        .output()
        .expect("git check-ignore");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains(".gitignore"), "{text}");
}

/// @brief DES-089 (TST-039): `dist/` stays git-included through the negation
///        rules, so the distribution artifacts remain tracked.
/// @note The tracked-artifact assertions run only when `dist/` exists in the
///       repository under test, so sandbox copies that exclude it stay valid.
#[test]
fn test_gitignore_keeps_dist_tracked() {
    let gitignore = fixture(".gitignore");
    assert!(gitignore.contains("!dist/\n"), "{gitignore}");
    assert!(gitignore.contains("!dist/**/*\n"), "{gitignore}");
    let output = Command::new("git")
        .args([
            "check-ignore",
            "-v",
            "--no-index",
            "dist/eastronsdmmonitor-0.1.0-x86_64-unknown-linux-gnu.tar.gz",
            "dist/SHA256SUMS",
        ])
        .current_dir(REPO_ROOT)
        .output()
        .expect("git check-ignore");
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.lines().count(), 2, "{text}");
    assert!(
        text.lines().all(|line| line.contains(":!dist/**/*\t")),
        "every dist artifact must resolve to the negation rule: {text}"
    );
    if Path::new(REPO_ROOT).join("dist").is_dir() {
        let tracked = Command::new("git")
            .args(["ls-files", "dist/"])
            .current_dir(REPO_ROOT)
            .output()
            .expect("git ls-files");
        assert!(tracked.status.success());
        let tracked_text = String::from_utf8(tracked.stdout).unwrap();
        assert!(tracked_text.contains("dist/SHA256SUMS"), "{tracked_text}");
        assert!(
            tracked_text.contains("dist/eastronsdmmonitor-"),
            "the bundle and crate artifacts must stay tracked: {tracked_text}"
        );
    }
}

/// @brief DES-001, DES-002, DES-003, DES-057 (TST-030, TST-031): manifest
///        metadata, exactly two binary targets, and the shared dispatch.
#[test]
fn test_cargo_manifest_declares_targets_and_metadata() {
    let manifest = fixture("Cargo.toml");
    let package = manifest.split("[lib]").next().unwrap();
    assert!(package.contains("name = \"eastronsdmmonitor\""));
    assert!(package.contains(&format!("version = \"{VERSION}\"")));
    assert!(package.contains("description = \"Eastron SDM Monitor\""));
    assert!(package.contains("readme = \"README.md\""));
    assert!(package.contains("license = \"GPL-3.0-only\""));
    assert!(package.contains("default-run = \"eastronsdmmonitor\""));
    let edition: u32 = package
        .lines()
        .find(|line| line.starts_with("edition = "))
        .unwrap()
        .split('"')
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    assert!(edition >= 2021);
    assert_eq!(manifest.matches("[[bin]]").count(), 2);
    assert!(manifest.contains("name = \"eastronsdmmonitor\"\npath = \"src/main.rs\""));
    assert!(manifest.contains("name = \"sdm\"\npath = \"src/bin/sdm.rs\""));
    assert!(manifest.contains("path = \"src/lib.rs\""));

    let bin_dir = Path::new(REPO_ROOT).join("src/bin");
    let entries: Vec<String> = fs::read_dir(&bin_dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, ["sdm.rs"]);
    let main = fixture("src/main.rs");
    let short = fixture("src/bin/sdm.rs");
    for source in [&main, &short] {
        assert_eq!(source.matches("fn main()").count(), 1);
        assert!(source.contains("std::process::exit(eastronsdmmonitor::core::run());"));
    }
    assert_eq!(
        fixture("src/lib.rs")
            .match_indices("pub mod eastronsdmmonitor;")
            .count(),
        1
    );
}

/// @brief DES-059, DES-060 (TST-032): README command rows are byte-identical
///        to the mandated argv and the configuration documentation matches the schema.
#[test]
fn test_readme_command_and_configuration_documentation_contract() {
    let readme = fixture("README.md");
    for row in [
        "| `--upgrade` | `cargo install eastronsdmmonitor` |",
        "| `--upgrade --force` | `cargo install eastronsdmmonitor --force` |",
        "| `--upgrade --develop` | `cargo install --git https://github.com/Ogekuri/EastronSDMMonitor --branch develop` |",
        "| `--upgrade --develop --force` | `cargo install --force --git https://github.com/Ogekuri/EastronSDMMonitor --branch develop` |",
    ] {
        assert!(readme.contains(row), "missing row: {row}");
    }
    assert!(readme.contains("cargo uninstall eastronsdmmonitor"));
    assert!(readme.contains(
        "  --dev       - With --upgrade: install from the GitHub development source (alias of --develop)."
    ));
    assert!(readme.contains(&format!("({VERSION})")));
    assert!(readme.contains("cargo install eastronsdmmonitor\n"));
    assert!(readme.contains("## Install from crates.io (primary method)"));
    assert!(readme.contains("## Cargo alternative installation"));
    assert!(readme.contains("## Install and upgrade from GitHub (non-primary development channel)"));
    assert!(readme.contains("`version_check:disable-version-check`"));
    assert!(readme.contains(
        "| `version_check` | `disable-version-check` | Selection | `no`, `yes` | `no` |"
    ));
    assert!(readme.contains("src/eastronsdmmonitor/colors.rs"));
    assert!(readme.contains("`bright_green` (ANSI SGR 92)"));
    assert!(readme.contains("`bright_red` (ANSI SGR 91)"));
    assert!(readme.contains("Notification colors are not configurable."));
}

/// @brief CTN-013 (TST-029): the launcher delegates through `cargo run --frozen`.
#[test]
fn test_launcher_static_contract_uses_frozen_delegation() {
    let launcher = fixture("scripts/eastronsdmmonitor.sh");
    assert!(launcher.contains("CARGO_TOOL=\"cargo\""));
    assert!(launcher.contains("command -v \"${CARGO_TOOL}\""));
    assert!(launcher.contains("run --frozen --manifest-path"));
    assert!(launcher.contains("--bin eastronsdmmonitor -- \"$@\""));
}

/// @brief Proxy URL used to block every cargo network access deterministically.
/// @details Port 9 of the loopback interface accepts no connection; cargo
///          fails the fetch with a connection error instead of downloading.
const BLOCKED_PROXY: &str = "http://127.0.0.1:9";

/// @brief Run the sandboxed launcher against an isolated home and a fresh cargo home.
/// @details AAA arrange step of the launcher prefetch reproducers: seeds the
///          isolated `$HOME` with an unexpired version-check cache (no HTTPS
///          request from the CLI), points `CARGO_HOME` at an empty directory
///          (no cached crate and no crates.io index entry), redirects the
///          build directory outside the sandbox repository, and optionally
///          routes every cargo HTTP request through `BLOCKED_PROXY`.
/// @param repo Sandbox repository holding the committed launcher copy.
/// @param sandbox Root of the disposable sandbox.
/// @param block_network `true` forces cargo HTTP traffic through the unreachable proxy.
/// @return Completed launcher process with captured streams.
fn run_launcher_with_fresh_cache(repo: &Path, sandbox: &TempDir, block_network: bool) -> Output {
    let home = sandbox.path().join("launcher home");
    fs::create_dir_all(&home).expect("create isolated home");
    seed_cache(&home, i64::MAX / 2);
    let cargo_home = sandbox.path().join("fresh cargo home");
    fs::create_dir_all(&cargo_home).expect("create fresh cargo home");
    let mut command = Command::new(locate("bash"));
    command
        .arg(repo.join("scripts").join("eastronsdmmonitor.sh"))
        .arg("--help")
        .current_dir(sandbox.path())
        .env("HOME", &home)
        .env("CARGO_HOME", &cargo_home)
        .env("CARGO_TARGET_DIR", sandbox.path().join("launcher target"));
    if block_network {
        for key in [
            "http_proxy",
            "https_proxy",
            "all_proxy",
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "CARGO_HTTP_PROXY",
        ] {
            command.env(key, BLOCKED_PROXY);
        }
        command
            .env("CARGO_NET_RETRY", "0")
            .env("CARGO_HTTP_TIMEOUT", "5")
            .env_remove("no_proxy")
            .env_remove("NO_PROXY");
    }
    command.output().expect("spawn the sandboxed launcher")
}

/// @brief Decode the captured streams of one launcher run.
/// @details AAA assertion helper returning owned lossy strings.
/// @param output Completed launcher process.
/// @return Tuple `(stdout, stderr)`.
fn launcher_streams(output: &Output) -> (String, String) {
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// @brief Reproducer (PRJ-002, CTN-013, TST-029): the launcher intercepts an
///        impossible dependency prefetch and prints the recovery command.
/// @details Defect: with an empty cargo home the frozen delegation aborted
///          with the raw cargo resolution error (exit 101) and no recovery
///          guidance. expected_output = exit status `1`, empty stdout, stderr
///          carrying `ERROR: Cannot prefetch the Cargo.lock dependencies`, the
///          recovery command `cargo fetch --locked`, and the frozen delegation
///          note; `Cargo.lock` unchanged; expected_exception = none.
#[test]
fn test_launcher_reports_recovery_when_locked_dependencies_cannot_be_prefetched() {
    let (sandbox, repo) = sandbox_repository("launcher prefetch blocked");
    let output = run_launcher_with_fresh_cache(&repo, &sandbox, true);
    let (stdout, stderr) = launcher_streams(&output);
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(stdout.is_empty(), "stdout must stay untouched:\n{stdout}");
    assert!(
        stderr.contains("ERROR: Cannot prefetch the Cargo.lock dependencies"),
        "{stderr}"
    );
    assert!(stderr.contains("cargo fetch --locked"), "{stderr}");
    assert!(stderr.contains("--frozen"), "{stderr}");
    assert_eq!(
        git_status(&repo, false),
        "",
        "Cargo.lock must stay unchanged"
    );
    let launcher = fs::read_to_string(repo.join("scripts").join("eastronsdmmonitor.sh"))
        .expect("read sandbox launcher");
    let offline_probe = launcher
        .find("fetch --frozen --manifest-path")
        .expect("offline cache probe precedes the delegation");
    let online_fetch = launcher
        .find("fetch --locked --manifest-path")
        .expect("locked online fetch precedes the delegation");
    let delegation = launcher
        .rfind("run --frozen --manifest-path")
        .expect("frozen delegation");
    assert!(offline_probe < delegation && online_fetch < delegation);
}

/// @brief Reproducer (PRJ-002, CTN-013, TST-029): the launcher recovers from an
///        empty cargo home by prefetching the locked dependency set.
/// @details Defect: the user scenario `scripts/eastronsdmmonitor.sh` on a fresh
///          machine failed with `error: no matching package named ... found`
///          (exit 101). expected_output = exit status `0`, stdout equal to the
///          REQ-001 help screen (launcher progress goes to stderr only), stderr
///          mentioning `cargo fetch --locked`, `Cargo.lock` unchanged;
///          expected_exception = none. Network access downloads the locked set
///          once; the run is therefore an opt-in heavy test.
#[test]
#[ignore = "heavy sandbox test downloading the locked dependency set into a fresh cargo home; opt in with cargo test -- --ignored"]
fn test_launcher_prefetches_locked_dependencies_on_fresh_cache() {
    let (sandbox, repo) = sandbox_repository("launcher fresh cache");
    let output = run_launcher_with_fresh_cache(&repo, &sandbox, false);
    let (stdout, stderr) = launcher_streams(&output);
    assert!(
        output.status.success(),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert_eq!(
        stdout,
        expected_help(),
        "launcher output must be the CLI output only"
    );
    assert!(stderr.contains("cargo fetch --locked"), "{stderr}");
    assert_eq!(
        git_status(&repo, false),
        "",
        "Cargo.lock must stay unchanged"
    );
}

/// @brief Locates one executable on the current `PATH`.
/// @param tool Executable name.
/// @return Absolute path of the first match.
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

/// @brief CTN-012 (TST-029): a cargo-less `PATH` exits non-zero with a
///        diagnostic naming cargo, before any delegation.
#[test]
#[cfg(unix)]
fn test_launcher_missing_cargo_exits_nonzero() {
    let sandbox = TempDir::new("launcher sandbox");
    let bin = sandbox.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    for tool in ["git", "readlink", "dirname", "basename"] {
        let source = locate(tool);
        let target = bin.join(tool);
        if target.exists() {
            fs::remove_file(&target).unwrap();
        }
        std::os::unix::fs::symlink(&source, &target).unwrap();
    }
    let repo = sandbox.path().join("project");
    fs::create_dir_all(repo.join("scripts")).unwrap();
    fs::copy(
        Path::new(REPO_ROOT).join("scripts/eastronsdmmonitor.sh"),
        repo.join("scripts/eastronsdmmonitor.sh"),
    )
    .unwrap();
    let init = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(init.status.success());
    let path = OsString::from(bin.as_os_str());
    let output = Command::new(locate("bash"))
        .arg(repo.join("scripts/eastronsdmmonitor.sh"))
        .arg("--help")
        .env_clear()
        .env("PATH", &path)
        .current_dir(sandbox.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("ERROR: Required tool not found: cargo"),
        "{stderr}"
    );
    assert!(output.stdout.is_empty());
    let probe = Command::new("cargo")
        .arg("--version")
        .env("PATH", &path)
        .output();
    assert!(
        probe.is_err() || !probe.unwrap().status.success(),
        "cargo must be unreachable"
    );
}

/// @brief Initializes one sandbox git repository with every file committed.
/// @param repo Repository root.
fn init_git_repo(repo: &Path) {
    for args in [
        &["init", "-q"][..],
        &["add", "-A"][..],
        &[
            "-c",
            "user.name=sandbox",
            "-c",
            "user.email=sandbox@example.com",
            "commit",
            "-q",
            "-m",
            "sandbox",
        ][..],
    ] {
        let output = Command::new("git")
            .args(args)
            .current_dir(repo)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// @brief Returns the `git status --porcelain` output of one repository.
/// @param repo Repository root.
/// @param ignored Whether ignored entries are included.
/// @return Status text.
fn git_status(repo: &Path, ignored: bool) -> String {
    let mut command = Command::new("git");
    command.args(["-c", "core.quotepath=false", "status", "--porcelain"]);
    if ignored {
        command.arg("--ignored");
    }
    let output = command.current_dir(repo).output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

/// @brief DES-044 to DES-050, DES-089, DES-090 (TST-022): `scripts/clean.sh`
///        removes every generated cleanup target, preserves `dist/` with its
///        artifacts and every preserved content, and is a removal-free no-op
///        on the second run; the sandbox path contains a space.
#[test]
fn test_clean_script_removes_generated_paths_and_preserves_content() {
    let sandbox = TempDir::new("clean sandbox");
    let repo = sandbox.path().join("project");
    fs::create_dir_all(repo.join("scripts")).unwrap();
    fs::copy(
        Path::new(REPO_ROOT).join("scripts/clean.sh"),
        repo.join("scripts/clean.sh"),
    )
    .unwrap();
    fs::copy(
        Path::new(REPO_ROOT).join(".gitignore"),
        repo.join(".gitignore"),
    )
    .unwrap();
    init_git_repo(&repo);
    for relative in [
        "target/release/app",
        "dist/eastronsdmmonitor-0.0.0.crate",
        "vendor/a/target/debug/x",
        "vendor/a/target/keep",
        "coverage/run.profraw",
        "d/lcov.info",
        "d/cobertura.xml",
        "tarpaulin-report.html",
    ] {
        let path = repo.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"generated").unwrap();
    }
    for relative in ["tracked.txt", "vendor/target/keep.txt", "notes.txt"] {
        let path = repo.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"keep").unwrap();
    }
    let add = Command::new("git")
        .args(["add", "-f", "tracked.txt", "vendor/target/keep.txt"])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(add.status.success());
    let mut first_status = String::new();
    for run_index in 1..=2 {
        let output = Command::new(locate("bash"))
            .arg(repo.join("scripts/clean.sh"))
            .current_dir(sandbox.path())
            .output()
            .unwrap();
        let (stdout, stderr) = (
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
        assert!(output.status.success(), "run {run_index}: {stdout}{stderr}");
        for gone in [
            "target",
            "vendor/a/target",
            "coverage/run.profraw",
            "d/lcov.info",
            "d/cobertura.xml",
            "tarpaulin-report.html",
        ] {
            assert!(
                !repo.join(gone).exists(),
                "run {run_index}: {gone} must be removed"
            );
        }
        for kept in [
            "tracked.txt",
            "notes.txt",
            "vendor/target/keep.txt",
            "dist/eastronsdmmonitor-0.0.0.crate",
            ".gitignore",
            "scripts/clean.sh",
        ] {
            assert!(
                repo.join(kept).is_file(),
                "run {run_index}: {kept} must survive"
            );
        }
        if run_index == 1 {
            assert!(stdout.contains("removed Cargo target directory: target"));
            assert!(stdout.contains(
                "preserved: distribution directory dist/ holds the tracked distribution artifacts"
            ));
            assert!(stdout.contains("removed Cargo target directory: vendor/a/target"));
            assert!(stdout.contains("preserved, holds tracked content: vendor/target"));
            assert!(stdout.contains("summary: removed 6 generated path(s); preserved 1 path(s)"));
        } else {
            assert!(
                stdout.contains("summary: removed 0 generated path(s); preserved 1 path(s)"),
                "the second run must be a removal-free no-op: {stdout}"
            );
        }
        let after = git_status(&repo, true);
        for generated in [
            "!! target/",
            "vendor/a",
            "coverage",
            "profraw",
            "lcov.info",
            "cobertura.xml",
            "tarpaulin-report.html",
        ] {
            assert!(
                !after.contains(generated),
                "run {run_index}: {generated} still listed:\n{after}"
            );
        }
        assert!(
            after.contains("notes.txt"),
            "run {run_index}: untracked user file must stay listed:\n{after}"
        );
        if run_index == 1 {
            first_status = after;
        } else {
            assert_eq!(after, first_status, "the second run changes nothing");
        }
    }
}

/// @brief DES-021, DES-022, DES-023, DES-051, DES-074, DES-090, CTN-011 (TST-023): static
///        contract of the repository scripts.
#[test]
fn test_repository_scripts_static_contract() {
    let build = fixture("scripts/build.sh");
    let clean = fixture("scripts/clean.sh");
    let check = fixture("scripts/pre-release-check.sh");
    assert!(build.contains("for build_tool in git cargo tar sha256sum; do"));
    let validation = build
        .find("for build_tool in git cargo tar sha256sum; do")
        .unwrap();
    let cleanup = build.find("bash \"${SCRIPT_DIR}/clean.sh\"").unwrap();
    let stale = build.find("-name '*.crate' -print -delete").unwrap();
    assert!(
        validation < cleanup && cleanup < stale,
        "cleanup precedes the stale-artifact removal"
    );
    assert!(build.contains("cargo build --release\n"));
    assert!(build.contains("cargo package --no-verify\n"));
    assert!(build.contains("readlink -f -- \"$0\""));
    assert!(build.contains("target/package/"));
    assert!(build.contains("artifacts in dist/:"));
    assert!(build.contains("sha256sum -- \"${dist_name}\""));
    assert!(build.contains("cargo -vV | sed -n 's/^host: //p'"));
    assert!(clean.contains("preserved: distribution directory dist/"));
    assert!(check.contains("cargo check --all-targets --locked"));
    assert!(check.contains("cargo test --locked"));
    assert!(check.contains("cargo build --release --locked"));
    assert!(check.contains("cargo package --locked --allow-dirty"));
    assert!(check.contains("trap on_exit EXIT"));
    assert!(check.contains("status --porcelain --ignored"));
    assert!(check.contains("cmp -s \"${BASELINE_FILE}\" \"${FINAL_FILE}\""));
    assert!(check.contains("mktemp -d"));
    assert!(check.contains("shellcheck"));
    assert!(clean.contains("-type d -name target"));
    assert!(clean.contains("-name '*.profraw'"));
    for report in ["lcov.info", "cobertura.xml", "tarpaulin-report.html"] {
        assert!(clean.contains(&format!("-name {report}")), "{report}");
    }
    assert!(!clean.contains("Cargo.lock"));
    for script in [build.as_str(), clean.as_str(), check.as_str()] {
        assert!(
            !script.contains("git clean"),
            "destructive git command: {script}"
        );
        assert!(!script.contains("git reset"), "destructive git command");
        assert!(script.starts_with("#!/bin/bash\n"));
    }
}

// ---------------------------------------------------------------------------
// Heavy repository-tooling sandbox tests (opt-in: cargo test -- --ignored)
// ---------------------------------------------------------------------------

/// @brief Copies the working tree into a fresh sandbox repository.
/// @details Skips `.git`, `target`, `dist`, and `temp`; commits every copied file.
/// @param tag Sandbox label.
/// @return Repository root of the committed copy.
fn sandbox_repository(tag: &str) -> (TempDir, PathBuf) {
    let sandbox = TempDir::new(tag);
    let repo = sandbox.path().join("project");
    copy_tree(Path::new(REPO_ROOT), &repo, &[".git", "target", "dist", "temp"]).unwrap();
    assert!(repo.join("scripts/build.sh").is_file());
    init_git_repo(&repo);
    assert_eq!(git_status(&repo, false), "");
    (sandbox, repo)
}

/// @brief TST-016 (DES-021 to DES-025, DES-052, DES-074 to DES-082): two
///        consecutive builds exit `0`, start from the identical cleaned state,
///        leave exactly one crate, and assemble the three flat `dist/` artifacts.
#[test]
#[ignore = "heavy sandbox test running two nested cargo builds; opt in with cargo test -- --ignored"]
fn test_build_script_double_run_is_clean_and_idempotent() {
    let (sandbox, repo) = sandbox_repository("build sandbox");
    for run_index in 1..=2 {
        let output = Command::new(locate("bash"))
            .arg(repo.join("scripts/build.sh"))
            .current_dir(sandbox.path())
            .output()
            .unwrap();
        let (stdout, stderr) = (
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
        assert!(output.status.success(), "run {run_index}: {stdout}{stderr}");
        let package_dir = repo.join("target/package");
        let crates: Vec<String> = fs::read_dir(&package_dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".crate"))
            .collect();
        assert_eq!(crates.len(), 1, "run {run_index}: {crates:?}");
        assert!(crates[0].starts_with("eastronsdmmonitor-"));
        assert!(repo.join("target/release/eastronsdmmonitor").is_file());
        assert!(repo.join("target/release/sdm").is_file());
        assert!(stdout.contains("artifacts in dist/:"));
        assert!(!repo.join("target/dist-stage").exists(), "staging removed");
        if run_index == 2 {
            assert!(
                stdout.contains("removed Cargo target directory: target")
                    && stdout.contains(
                        "preserved: distribution directory dist/ holds the tracked distribution artifacts"
                    ),
                "{stdout}"
            );
        }
        let status = git_status(&repo, false);
        assert!(
            status.lines().all(|line| line.ends_with(" dist/")),
            "the only working-tree residue must be the regenerated tracked dist/ directory: {status}"
        );

        // DES-076 to DES-081: three flat artifacts sharing one version.
        let version = crates[0]
            .strip_prefix("eastronsdmmonitor-")
            .unwrap()
            .strip_suffix(".crate")
            .unwrap();
        let host = Command::new(locate("cargo"))
            .arg("-vV")
            .output()
            .unwrap();
        let triple = String::from_utf8(host.stdout)
            .unwrap()
            .lines()
            .find_map(|line| line.strip_prefix("host: "))
            .unwrap()
            .to_owned();
        let bundle = format!("eastronsdmmonitor-{version}-{triple}.tar.gz");
        let dist_dir = repo.join("dist");
        let mut dist_files: Vec<String> = fs::read_dir(&dist_dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        dist_files.sort();
        assert_eq!(
            dist_files.join("\n"),
            format!("SHA256SUMS\n{bundle}\n{}", crates[0]),
            "run {run_index}: {dist_files:?}"
        );
        assert_eq!(
            fs::read(dist_dir.join(&crates[0])).unwrap(),
            fs::read(package_dir.join(&crates[0])).unwrap(),
            "the crate copy is byte-identical (DES-079)"
        );
        let checksums = fs::read_to_string(dist_dir.join("SHA256SUMS")).unwrap();
        assert_eq!(checksums.lines().count(), 2, "{checksums}");
        let verify = Command::new(locate("sha256sum"))
            .arg("--check")
            .arg("SHA256SUMS")
            .current_dir(&dist_dir)
            .output()
            .unwrap();
        assert!(
            verify.status.success(),
            "{}",
            String::from_utf8_lossy(&verify.stderr)
        );
        let listing = Command::new(locate("tar"))
            .args(["-tzf", &bundle])
            .current_dir(&dist_dir)
            .output()
            .unwrap();
        let listing = String::from_utf8(listing.stdout).unwrap();
        let bundle_root = format!("eastronsdmmonitor-{version}-{triple}");
        for entry in [
            format!("{bundle_root}/bin/eastronsdmmonitor"),
            format!("{bundle_root}/bin/sdm"),
            format!("{bundle_root}/README.md"),
            format!("{bundle_root}/LICENSE"),
        ] {
            assert!(listing.lines().any(|line| *line == entry), "{listing}");
        }
    }
}

/// @brief TST-017 (DES-026 to DES-038): the pre-release check passes and
///        leaves `git status --porcelain --ignored` equal to the baseline.
#[test]
#[ignore = "heavy sandbox test running a nested pre-release verification; opt in with cargo test -- --ignored"]
fn test_pre_release_check_passes_and_leaves_clean_tree() {
    let (sandbox, repo) = sandbox_repository("pre-release sandbox");
    fs::remove_dir_all(repo.join("tests")).unwrap();
    fs::create_dir_all(repo.join("tests")).unwrap();
    fs::write(
        repo.join("tests/sandbox_dummy.rs"),
        "#[test]\nfn sandbox_dummy() {\n    assert_eq!(2 + 2, 4);\n}\n",
    )
    .unwrap();
    init_git_repo(&repo);
    let baseline = git_status(&repo, true);
    let output = Command::new(locate("bash"))
        .arg(repo.join("scripts/pre-release-check.sh"))
        .current_dir(sandbox.path())
        .output()
        .unwrap();
    let (stdout, stderr) = (
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(output.status.success(), "{stdout}{stderr}");
    for phase in [
        "shell-script-syntax",
        "rust-type-check",
        "unit-test-suite",
        "full-out-of-tree-build",
        "release-artifact-validation",
    ] {
        assert!(
            stdout.contains(&format!("==> [CHECK] {phase}")),
            "{phase}: {stdout}"
        );
    }
    assert!(stdout.contains("==> [SUMMARY] all pre-release checks passed; repository left clean."));
    assert_eq!(git_status(&repo, true), baseline);
    assert!(!repo.join("target").exists());
}

/// @brief TST-018 (DES-027, DES-034, DES-035): an injected failing tool makes
///        the run exit non-zero, name the failed phase, and leave no artifact.
#[test]
#[ignore = "heavy sandbox test running a nested pre-release verification; opt in with cargo test -- --ignored"]
fn test_pre_release_check_failing_tool_reports_phase_and_cleans() {
    let (sandbox, repo) = sandbox_repository("pre-release failure sandbox");
    let fake_bin = sandbox.path().join("fake bin");
    fs::create_dir_all(&fake_bin).unwrap();
    let fake_cargo = fake_bin.join("cargo");
    fs::write(
        &fake_cargo,
        "#!/bin/sh\necho 'injected tool failure' >&2\nexit 1\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let baseline = git_status(&repo, true);
    let inherited: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).collect())
        .unwrap_or_default();
    let mut search_paths = vec![fake_bin.clone()];
    search_paths.extend(inherited);
    let path = std::env::join_paths(search_paths).unwrap();
    let output = Command::new(locate("bash"))
        .arg(repo.join("scripts/pre-release-check.sh"))
        .env_clear()
        .env("PATH", path)
        .current_dir(sandbox.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("ERROR: pre-release check failed: rust-type-check"),
        "{stderr}"
    );
    assert!(
        stderr.contains("==> [SUMMARY] pre-release verification FAILED"),
        "{stderr}"
    );
    assert_eq!(git_status(&repo, true), baseline);
    assert!(!repo.join("target").exists());
}

/// @brief Build a search path from the inherited `PATH` without any `cli-usereq` program.
/// @details Drops every directory holding a `cli-usereq` entry so the pre-release check
///          observes the missing-tool condition while `git`, `cargo`, and the POSIX tools
///          stay reachable.
/// @return Directory list to join into a `PATH` value.
fn path_without_cli_usereq() -> Vec<PathBuf> {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths)
                .filter(|directory| !directory.join("cli-usereq").exists())
                .collect()
        })
        .unwrap_or_default()
}

/// @brief TST-043 (DES-039, DES-104): a `cli-usereq`-less `PATH` aborts the pre-release
///        check non-zero, naming the static-source-check phase, before any later phase.
/// @details expected_output = exit status `1`, the `static-source-check` banner as the only
///          phase banner, stderr naming the missing tool, the failed phase, and the failed
///          summary, no `target/` directory, status equal to the pre-execution baseline;
///          expected_exception = none.
#[test]
fn test_pre_release_check_without_cli_usereq_names_static_source_phase() {
    let (sandbox, repo) = sandbox_repository("pre-release without static checker");
    let baseline = git_status(&repo, true);
    let path = std::env::join_paths(path_without_cli_usereq()).unwrap();
    let output = Command::new(locate("bash"))
        .arg(repo.join("scripts/pre-release-check.sh"))
        .env_clear()
        .env("PATH", path)
        .current_dir(sandbox.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stdout.contains("==> [CHECK] static-source-check"), "{stdout}");
    assert!(!stdout.contains("==> [CHECK] shell-script-syntax"), "{stdout}");
    assert!(
        stderr.contains("ERROR: Required tool not found: cli-usereq"),
        "{stderr}"
    );
    assert!(
        stderr.contains("ERROR: pre-release check failed: static-source-check"),
        "{stderr}"
    );
    assert!(
        stderr.contains("==> [SUMMARY] pre-release verification FAILED"),
        "{stderr}"
    );
    assert!(!repo.join("target").exists());
    assert_eq!(git_status(&repo, true), baseline);
}

/// @brief TST-043 (DES-103, DES-104): a `cli-usereq` stub exiting non-zero aborts the
///        pre-release check non-zero, naming the static-source-check phase, after receiving
///        the mandated argv.
/// @details expected_output = the stub records `static-check --prj-base <repository root>`
///          exactly (DES-103), exit status `1`, stderr naming the failed phase and the failed
///          summary, no `target/` directory, status equal to the pre-execution baseline;
///          expected_exception = none.
#[test]
fn test_pre_release_check_failing_cli_usereq_stub_names_static_source_phase() {
    let (sandbox, repo) = sandbox_repository("pre-release failing static checker");
    let fake_bin = sandbox.path().join("fake bin");
    fs::create_dir_all(&fake_bin).unwrap();
    let argv_log = sandbox.path().join("cli-usereq argv");
    let stub = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\nexit 1\n",
        argv_log.display()
    );
    let stub_path = fake_bin.join("cli-usereq");
    fs::write(&stub_path, stub).unwrap();
    #[cfg(unix)]
    {
        fs::set_permissions(&stub_path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let baseline = git_status(&repo, true);
    let inherited: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).collect())
        .unwrap_or_default();
    let mut search_paths = vec![fake_bin.clone()];
    search_paths.extend(inherited);
    let output = Command::new(locate("bash"))
        .arg(repo.join("scripts/pre-release-check.sh"))
        .env_clear()
        .env("PATH", std::env::join_paths(search_paths).unwrap())
        .current_dir(sandbox.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("ERROR: pre-release check failed: static-source-check"),
        "{stderr}"
    );
    assert!(
        stderr.contains("==> [SUMMARY] pre-release verification FAILED"),
        "{stderr}"
    );
    let expected_repo = fs::canonicalize(&repo).unwrap();
    assert_eq!(
        fs::read_to_string(&argv_log).unwrap(),
        format!("static-check\n--prj-base\n{}\n", expected_repo.display()),
        "DES-103: exact argv with the resolved repository base"
    );
    assert!(!repo.join("target").exists());
    assert_eq!(git_status(&repo, true), baseline);
}

/// @brief Locate one executable on `PATH` without failing when absent.
/// @param tool Executable file name to search for.
/// @return First matching path on `PATH`, or `None` when the tool is not
///         installed; mirrors `locate` with a non-panicking contract.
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

/// @brief DES-029 (shell-script-syntax phase of the release gate):
///        ShellCheck, when installed, reports zero findings on every
///        tracked shell script.
/// @details Reproducer of the release-gate defect in
///          `scripts/pre-release-check.sh`: ShellCheck 0.11.0 emitted
///          SC2329 for every indirectly invoked function (the `on_exit`
///          trap handler, the `cleanup_and_verify` callee of `on_exit`,
///          and the five phase functions passed as `run_check` arguments)
///          because the terminating `exit` of the script discards
///          argument-reference tracking, plus SC2115 on the unguarded
///          `rm -rf -- "${PROJECT_ROOT}/${entry_path}"` operand; the
///          script aborted with `ERROR: ShellCheck validation failed.`
///          Expected output: ShellCheck exits 0 on the four tracked
///          scripts of the DES-009 layout. The test mirrors the DES-029
///          installed-only condition and skips when `shellcheck` is
///          absent, exactly like the verified script phase.
/// @satisfies DES-029
#[test]
fn test_tracked_shell_scripts_pass_shellcheck_when_installed() {
    let shellcheck = match optional_tool("shellcheck") {
        Some(path) => path,
        None => {
            eprintln!("SKIP: shellcheck not installed; the DES-029 phase would skip it.");
            return;
        }
    };
    let tracked_scripts = [
        "scripts/build.sh",
        "scripts/clean.sh",
        "scripts/eastronsdmmonitor.sh",
        "scripts/pre-release-check.sh",
    ];
    let mut command = Command::new(&shellcheck);
    for script in tracked_scripts {
        command.arg(Path::new(REPO_ROOT).join(script));
    }
    let output = command.output().unwrap();
    let report = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.status.success(),
        "ShellCheck reported findings on the tracked scripts:\n{report}"
    );
}

/// @brief DES-125 (TST-055): the self-contained ESLint flat configuration lints `src` and
///        `tests` with no message when ESLint 9 or later is installed.
/// @details expected_output = exit status `0`, one JSON result per JavaScript file with empty
///          `messages`, zero error and warning counts, and the tracked configuration carrying
///          the recommended rules and the declared globals; expected_exception = none. Mirrors
///          the installed-only condition of the ShellCheck phase: ESLint absent prints `SKIP:`.
#[test]
fn test_eslint_flat_config_lints_sources_without_findings_when_installed() {
    let eslint = match optional_tool("eslint") {
        Some(path) => path,
        None => {
            eprintln!("SKIP: eslint not installed; the static-check phase would report it.");
            return;
        }
    };
    let config_path = Path::new(REPO_ROOT).join("eslint.config.js");
    assert!(config_path.is_file(), "DES-125: eslint.config.js at the repository root");
    let output = Command::new(&eslint)
        .args(["--format", "json", "--no-color", "src", "tests"])
        .current_dir(REPO_ROOT)
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        output.status.success(),
        "eslint failed:\n{report}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let results: Vec<serde_json::Value> = serde_json::from_str(&report).expect("eslint JSON report");
    let linted: Vec<&str> = results
        .iter()
        .map(|result| result["filePath"].as_str().expect("filePath"))
        .collect();
    assert_eq!(linted.len(), 3, "app.js, sw.js, and Node test: {linted:?}");
    for result in &results {
        assert_eq!(result["errorCount"], 0, "{}", result["filePath"]);
        assert_eq!(result["warningCount"], 0, "{}", result["filePath"]);
        assert!(result["messages"].as_array().expect("messages").is_empty());
    }
    let config = fs::read_to_string(&config_path).unwrap();
    for token in [
        "files: [\"src/**/*.js\"]",
        "files: [\"src/**/sw.js\"]",
        "files: [\"tests/**/*.js\"]",
        "sourceType: \"script\"",
        "window: \"readonly\"",
        "document: \"readonly\"",
        "\"no-undef\": \"error\"",
        "\"no-unused-vars\": \"error\"",
    ] {
        assert!(config.contains(token), "eslint.config.js lacks {token}");
    }
}

/// @brief CTN-015, REQ-130 (TST-074): atomic validation of listen host syntax,
///        endpoint formatting, effective endpoint extraction, and collision detection.
/// @details Covers IPv4, bare IPv6, RFC 1123 hostnames (including 63-byte label and
///          253-byte hostname bounds), invalid host edge cases (empty, whitespace,
///          control chars, brackets, URLs, ports, malformed IPv4, numeric-only labels,
///          leading/trailing hyphens, overlong labels), IPv6 bracket formatting, and
///          endpoint collision semantics (exact IP, IPv4/IPv6 wildcards, normalized IPv6,
///          case-insensitive hostnames).
/// @satisfies CTN-015 REQ-130 TST-074
#[test]
fn test_listen_host_and_endpoint_validation_atomic() {
    let max_label = "a".repeat(63);
    let over_label = "a".repeat(64);
    let max_hostname = format!(
        "{}.{}.{}.{}",
        "a".repeat(63),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(61)
    );
    assert_eq!(max_hostname.len(), 253);
    let over_hostname = format!("{max_hostname}e");
    assert_eq!(over_hostname.len(), 254);

    for valid in [
        "127.0.0.1",
        "0.0.0.0",
        "192.168.1.50",
        "::1",
        "::",
        "fe80::1",
        "2001:db8::1",
        "localhost",
        "my-host.local",
        "3com.com",
        "host1",
        "127.0.0.1.nip.io",
        max_label.as_str(),
        max_hostname.as_str(),
    ] {
        assert!(
            config::validate_host(valid),
            "expected valid host: {valid:?}"
        );
    }

    for invalid in [
        "",
        " ",
        " 127.0.0.1",
        "127.0.0.1 ",
        "bad host",
        "host\n",
        "host\tname",
        "[::1]",
        "http://localhost",
        "localhost:8080",
        "localhost/path",
        "999.999.999.999",
        "127.0.0.256",
        "123",
        "foo.123",
        "-bad",
        "bad-",
        "a.-b",
        "a.b-",
        ".local",
        "local.",
        "a..b",
        "bad_host",
        "höst.local",
        over_label.as_str(),
        over_hostname.as_str(),
    ] {
        assert!(
            !config::validate_host(invalid),
            "expected invalid host: {invalid:?}"
        );
    }

    assert_eq!(config::format_endpoint("127.0.0.1", 18080), "127.0.0.1:18080");
    assert_eq!(config::format_endpoint("localhost", 8080), "localhost:8080");
    assert_eq!(config::format_endpoint("::1", 18080), "[::1]:18080");
    assert_eq!(config::format_endpoint("::", 18080), "[::]:18080");

    let defaults = config::default_config();
    assert_eq!(
        config::listen_endpoint(&defaults, "http"),
        Some(("127.0.0.1".to_owned(), 18080))
    );
    assert_eq!(config::listen_endpoint(&defaults, "rest"), None);
    assert_eq!(config::listen_endpoint(&defaults, "unknown"), None);
}

/// @brief CTN-015, REQ-130, REQ-053 (TST-074): `http` parameters round-trip
///        through `--get`, `--set`, `--unset`, `--print`, `--info`, and `--print-raw`,
///        prune default values, reject invalid hosts/ports, and reject the removed
///        `rest` section with zero backward-compatibility shim.
/// @satisfies CTN-015 REQ-053 REQ-130 TST-074
#[test]
fn test_http_parameters_config_cli_round_trip_and_rest_rejection() {
    let sandbox = TempDir::new("http-config");
    let home = sandbox.home();

    // Defaults reported without persisting them (sparse storage).
    for (path, expected) in [
        ("http:host", "\"127.0.0.1\"\n"),
        ("http:port", "\"18080\"\n"),
    ] {
        let out = run(&["--get", path], &mut gated_runtime(&home));
        assert_eq!((out.code, out.stderr.as_str()), (0, ""), "get {path}");
        assert_eq!(out.stdout, expected, "get {path}");
    }
    assert_eq!(fs::read_to_string(config_file(&home)).unwrap(), "{}\n");

    // Set custom IPv4/IPv6/hostname and ports, verify --get/--print/--info/--print-raw.
    for (path, value) in [
        ("http:host", "0.0.0.0"),
        ("http:port", "19080"),
    ] {
        let out = run(&["--set", path, value], &mut gated_runtime(&home));
        assert_eq!((out.code, out.stdout.as_str(), out.stderr.as_str()), (0, "", ""), "set {path} {value}");
    }
    let http_section = run(&["--get", "http"], &mut gated_runtime(&home));
    assert_eq!(http_section.code, 0);
    assert_eq!(http_section.stdout, "{\"host\": \"0.0.0.0\", \"port\": \"19080\"}\n");

    let print_http = run(&["--print", "http"], &mut gated_runtime(&home));
    assert_eq!(print_http.code, 0);
    assert!(print_http.stdout.contains("host = \"0.0.0.0\" (custom | default: \"127.0.0.1\")"));
    assert!(print_http.stdout.contains("port = \"19080\" (custom | default: \"18080\")"));

    let info_http = run(&["--info", "http"], &mut gated_runtime(&home));
    assert_eq!(info_http.code, 0);
    assert!(info_http.stdout.contains("host - [Host: IPv4, IPv6, or hostname]"));
    assert!(info_http.stdout.contains("port - [Positive integer: 1..65535]"));

    let raw = run(&["--print-raw"], &mut gated_runtime(&home));
    assert_eq!(raw.code, 0);
    assert!(raw.stdout.contains("\"19080\""));
    assert!(raw.stdout.contains("\"0.0.0.0\""));

    // Invalid hosts, out-of-range ports, and any removed `rest` path are rejected without mutating file.
    let before = fs::read_to_string(config_file(&home)).unwrap();
    for args in [
        &["--set", "http:host", ""][..],
        &["--set", "http:host", "[::1]"][..],
        &["--set", "http:host", "999.999.999.999"][..],
        &["--set", "http:host", "bad host"][..],
        &["--set", "http:port", "0"][..],
        &["--set", "http:port", "65536"][..],
        &["--set", "http:port", "-1"][..],
        &["--set", "http:port", "not-a-port"][..],
        &["--get", "rest"][..],
        &["--get", "rest:host"][..],
        &["--get", "rest:port"][..],
        &["--set", "rest:host", "127.0.0.1"][..],
        &["--set", "rest:port", "18083"][..],
        &["--set", "rest", r#"{"host":"127.0.0.1","port":"18081"}"#][..],
        &["--unset", "rest"][..],
        &["--print", "rest"][..],
        &["--info", "rest"][..],
    ] {
        let out = run(args, &mut gated_runtime(&home));
        assert_eq!((out.code, out.stdout.as_str()), (1, ""), "expected error for {args:?}");
        assert!(out.stderr.starts_with("Error: "), "args: {args:?}: {}", out.stderr);
        assert_eq!(fs::read_to_string(config_file(&home)).unwrap(), before, "file unchanged for {args:?}");
    }

    // Port 18081 is now a regular valid HTTP port with no standalone REST conflict.
    let port_18081 = run(&["--set", "http:port", "18081"], &mut gated_runtime(&home));
    assert_eq!((port_18081.code, port_18081.stdout.as_str(), port_18081.stderr.as_str()), (0, "", ""));

    // Setting back to default prunes sparse storage cleanly.
    let unset_http = run(&["--unset", "http"], &mut gated_runtime(&home));
    assert_eq!((unset_http.code, unset_http.stdout.as_str(), unset_http.stderr.as_str()), (0, "", ""));
    assert_eq!(fs::read_to_string(config_file(&home)).unwrap(), "{}\n");

    // Legacy config.json containing a `"rest"` section is strictly rejected as an unknown section.
    write_config(&home, r#"{"rest":{"host":"127.0.0.1","port":"18081"}}"#);
    let parsed: serde_json::Value = serde_json::from_str(&fs::read_to_string(config_file(&home)).unwrap()).unwrap();
    let err = config::validate_config(&parsed).expect_err("legacy rest section must fail validation");
    assert!(err.message.contains("unknown sections: ['rest']"), "unexpected error: {}", err.message);
    let cli_reject = run(&["--get", "http"], &mut gated_runtime(&home));
    assert_eq!((cli_reject.code, cli_reject.stdout.as_str()), (1, ""));
    assert!(cli_reject.stderr.contains("unknown sections: ['rest']"), "stderr: {}", cli_reject.stderr);
}

/// @brief REQ-134, REQ-111, DES-075, DES-135 (TST-076): `auto_update` configuration
///        round-trip, validation bounds, `update` debug section, `EASTRON_TARGET_TRIPLE`,
///        and `scripts/build.sh` target override contract.
/// @details expected_output = defaults `"yes"`, `"300"`, `"0"`; `< 60` check-seconds rejected;
///          `--unset auto_update` prunes to `{}`; `logging:debug-sections` accepts `update`;
///          `auto_update::TARGET_TRIPLE` is non-empty; `scripts/build.sh` reads `BUILD_TARGET`;
///          expected_exception = none.
/// @satisfies DES-075 DES-135 REQ-111 REQ-134 TST-076
#[test]
fn test_auto_update_config_cli_round_trip_and_build_target_contract() {
    let sandbox = TempDir::new("auto-update-cli");
    let home = sandbox.home();

    assert_eq!(
        run(&["--get", "auto_update:enabled"], &mut gated_runtime(&home)).stdout,
        "\"yes\"\n"
    );
    assert_eq!(
        run(
            &["--get", "auto_update:check-seconds"],
            &mut gated_runtime(&home)
        )
        .stdout,
        "\"300\"\n"
    );
    assert_eq!(
        run(
            &["--get", "auto_update:pushover-priority"],
            &mut gated_runtime(&home)
        )
        .stdout,
        "\"0\"\n"
    );

    assert_eq!(
        run(
            &["--set", "auto_update:enabled", "no"],
            &mut gated_runtime(&home)
        )
        .code,
        0
    );
    assert_eq!(
        run(
            &["--set", "auto_update:check-seconds", "60"],
            &mut gated_runtime(&home)
        )
        .code,
        0
    );
    assert_eq!(
        run(
            &["--set", "auto_update:pushover-priority", "-1"],
            &mut gated_runtime(&home)
        )
        .code,
        0
    );
    assert_eq!(
        run(
            &["--set", "logging:debug-sections", "lifecycle,update"],
            &mut gated_runtime(&home)
        )
        .code,
        0
    );

    for invalid in [
        &["--set", "auto_update:enabled", "maybe"][..],
        &["--set", "auto_update:check-seconds", "59"][..],
        &["--set", "auto_update:check-seconds", "0"][..],
        &["--set", "auto_update:check-seconds", "65536"][..],
        &["--set", "auto_update:pushover-priority", "3"][..],
    ] {
        let out = run(invalid, &mut gated_runtime(&home));
        assert_eq!(out.code, 1, "expected rejection for {invalid:?}");
        assert!(out.stderr.starts_with("Error: "));
    }

    assert_eq!(
        run(&["--unset", "auto_update"], &mut gated_runtime(&home)).code,
        0
    );
    assert_eq!(
        run(&["--unset", "logging"], &mut gated_runtime(&home)).code,
        0
    );
    assert_eq!(fs::read_to_string(config_file(&home)).unwrap(), "{}\n");

    // Compiled target triple emitted by build.rs (DES-135).
    let triple = eastronsdmmonitor::service::auto_update::TARGET_TRIPLE;
    assert!(!triple.is_empty() && triple != "unknown", "triple={triple}");

    // scripts/build.sh accepts optional target arg / BUILD_TARGET (DES-075).
    let build_sh = fixture("scripts/build.sh");
    assert!(build_sh.contains("BUILD_TARGET"));
    assert!(build_sh.contains("--target \"${TARGET_TRIPLE}\""));
}

/// @brief Validate VAPID overrides through the normal configuration CLI.
/// @satisfies DES-132
#[test]
fn test_web_push_vapid_config_round_trip() {
    let sandbox = TempDir::new("web-push-cli");
    let mut runtime = gated_runtime(&sandbox.home());

    for (path, value) in [
        ("web_push:vapid-subject", "mailto:alerts+energy@example.com"),
        ("web_push:vapid-subject", "https://example.com:8443/contact"),
        ("web_push:vapid-private-key-file", "~/keys/vapid.der"),
    ] {
        assert_eq!(run(&["--set", path, value], &mut runtime).code, 0);
        assert_eq!(
            run(&["--get", path], &mut runtime).stdout.trim_end(),
            serde_json::json!(value).to_string()
        );
    }

    for (path, invalid) in [
        ("web_push:vapid-subject", "mailto:example.com"),
        ("web_push:vapid-subject", "http://example.com/contact"),
        ("web_push:vapid-subject", "https://user@example.com/contact"),
        ("web_push:vapid-private-key-file", "relative/key.der"),
    ] {
        assert_eq!(run(&["--set", path, invalid], &mut runtime).code, 1);
    }
    assert_eq!(run(&["--unset", "web_push"], &mut runtime).code, 0);
    assert_eq!(
        run(&["--get", "web_push:vapid-private-key-file"], &mut runtime).stdout,
        "\"\"\n"
    );
}
