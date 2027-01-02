# eastronsdmmonitor Runtime Workflow

Runtime model derived from static analysis of `src/` and of the systemd
unit scripts under `scripts/`. Declaration file paths only; no line
numbers. Process IDs are stable.

## Execution Units Index

| ID | Type | Parent process | Role | Entrypoint symbol(s) | Defining file(s) |
| --- | --- | --- | --- | --- | --- |
| `PROC:main` | process | none (user shell, `scripts/eastronsdmmonitor.sh`, or the systemd user manager through `eastronsdmmonitor.service`) | CLI application process: gated version check followed by management-command and configuration-CLI dispatch; with the `service` subcommand word, the long-running service process supervising the runner threads | `main` (binary `eastronsdmmonitor`), `main` (binary `sdm`), both calling `run`; service mode: `run_service` | `src/main.rs`, `src/bin/sdm.rs`, `src/lib.rs`, `src/eastronsdmmonitor/core.rs`, `src/eastronsdmmonitor/management.rs`, `src/eastronsdmmonitor/version_check.rs`, `src/eastronsdmmonitor/colors.rs`, `src/eastronsdmmonitor/config.rs`, `src/eastronsdmmonitor/config_render.rs`, `src/eastronsdmmonitor/service/mod.rs`, `src/eastronsdmmonitor/service/lifecycle.rs`, `src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/signal_hub.rs`, `src/eastronsdmmonitor/service/pid_file.rs`, `src/eastronsdmmonitor/service/syslog.rs`, `src/eastronsdmmonitor/service/system_metrics.rs` |
| `THR:PROC:main#http-server` | thread | `PROC:main` | `http-server` registry slot: unified reverse-proxy-ready HTTP server distributing the embedded multi-device PWA assets, delegating same-origin `/api/*` routes via `RestHandler` on configured `http:host`/`http:port` (default `127.0.0.1:18080`), and refreshing `/proc` metrics every second until its stop token is set | thread body spawned by `Supervisor::start`, calling `supervise_runner` then `WebApp::run` | `src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/web_app.rs`, `src/eastronsdmmonitor/service/rest_api.rs`, `src/eastronsdmmonitor/service/http.rs`, `src/eastronsdmmonitor/service/history.rs`, `src/eastronsdmmonitor/service/web_push.rs`, `src/eastronsdmmonitor/service/system_metrics.rs`, `src/eastronsdmmonitor/config.rs` |
| `THR:PROC:main#data-capture-monitoring` | thread | `PROC:main` | `data-capture-monitoring` registry slot: polls configured meters over shared per-endpoint TCP sessions (`ModbusBus`, Modbus RTU FC04), updates shared `Arc<RwLock<History>>` with immediate startup/reload retention disk purge and lock-free periodic checkpoints in configurable `capture:data-dir` (default `$HOME/.cache/eastronsdmmonitor`), and publishes the latest sample view and combined active power on the shared board until its stop token is set | thread body spawned by `Supervisor::start`, calling `supervise_runner` then `Capture::run` | `src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/capture.rs`, `src/eastronsdmmonitor/service/bus.rs`, `src/eastronsdmmonitor/service/meter.rs`, `src/eastronsdmmonitor/service/history.rs`, `src/eastronsdmmonitor/config.rs`, `src/eastronsdmmonitor/version_check.rs` |
| `THR:PROC:main#alerting` | thread | `PROC:main` | `alerting` registry slot: evaluates combined active power against the rapid-trip curve (`threshold-watts`, default `3600` W) and the prolonged-tolerance curve (`prolonged-threshold-watts`, default `3267` W; `prolonged-minutes`, default `144`; `prolonged-hysteresis-seconds`, default `60` s), publishes `AlertPhase` and `ProlongedPhase` on `ServiceBoard`, dispatches curve-specific Pushover and RFC 8291/8292 Web Push notifications, drives the physical RS-485 alarm coil (`0x05`) via OR logic (rapid-trip or expired prolonged alarm, never solely during prolonged counting), and publishes live telemetry on the shared board until its stop token is set | thread body spawned by `Supervisor::start`, calling `supervise_runner` then `Alerting::run` | `src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/alerting.rs`, `src/eastronsdmmonitor/service/bus.rs`, `src/eastronsdmmonitor/service/meter.rs`, `src/eastronsdmmonitor/service/pushover.rs`, `src/eastronsdmmonitor/service/web_push.rs`, `src/eastronsdmmonitor/config.rs`, `src/eastronsdmmonitor/version_check.rs` |
| `THR:PROC:main#auto-update` | thread | `PROC:main` | `auto-update` registry slot: checks crates.io periodically when `auto_update:enabled` is `yes`, verifies executable directory write permissions, downloads allowlisted HTTPS GitHub Release `SHA256SUMS` and `EASTRON_TARGET_TRIPLE` tarball, verifies SHA-256, extracts in pure safe Rust (`flate2` + `tar`), runs `--help`/`--print` smoke-tests, defers while `ServiceBoard::is_update_deferred()` is true (rapid-trip or prolonged-tolerance non-normal, including counting), atomically installs `eastronsdmmonitor` and writable sibling `sdm`, persists `pending_update.json`, triggers systemd hard restart or non-systemd safe `exec` restart, and dispatches post-restart Pushover and Web Push confirmations | thread body spawned by `Supervisor::start`, calling `supervise_runner` then `AutoUpdate::run` | `src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/auto_update.rs`, `src/eastronsdmmonitor/service/pushover.rs`, `src/eastronsdmmonitor/service/web_push.rs`, `src/eastronsdmmonitor/service/alerting.rs`, `src/eastronsdmmonitor/config.rs`, `src/eastronsdmmonitor/version_check.rs` |
| `THR:PROC:main#connection` | thread | `PROC:main` (spawned by the `http-server` runner thread) | Detached thread serving one accepted HTTP connection: reads the bounded request head and optional bounded POST body up to 16 KiB under a total deadline, routes `GET`/`HEAD`/`POST`/`DELETE`/`OPTIONS`, writes the response with per-route cache headers, and shuts down cleanly | closure spawned by `http::serve`, running `handle_connection` | `src/eastronsdmmonitor/service/http.rs`, `src/eastronsdmmonitor/service/web_app.rs`, `src/eastronsdmmonitor/service/rest_api.rs`, `src/eastronsdmmonitor/service/history.rs`, `src/eastronsdmmonitor/service/web_push.rs` |
| `THR:PROC:main#join-waiter` | thread | `PROC:main` | Transient waiter spawned at every stop to join one runner thread and signal its completion to the supervisor (within, or after, the grace period) | closure spawned by `JoinWaiter::start` | `src/eastronsdmmonitor/service/supervisor.rs` |
| `PROC:cargo-manage` | process | `PROC:main` | Transient external `cargo` child process executing the crates.io upgrade, the develop upgrade, or the uninstall (Linux only) | cargo CLI argv from `UPGRADE_COMMAND`, `UPGRADE_FORCE_COMMAND`, `UPGRADE_DEVELOP_COMMAND`, `UPGRADE_DEVELOP_FORCE_COMMAND`, or `UNINSTALL_COMMAND` | `src/eastronsdmmonitor/management.rs`, `src/eastronsdmmonitor/core.rs` |
| `PROC:systemctl-install` | process | none (user shell) | User-level systemd unit installer: renders and installs `eastronsdmmonitor.service`, then daemon-reloads, enables, restarts, and verifies the unit | `scripts/systemctl_install.sh` (no `src/` code) | `scripts/systemctl_install.sh`, `scripts/eastronsdmmonitor.service` |
| `PROC:systemctl-uninstall` | process | none (user shell) | User-level systemd unit remover: stops, disables, and removes `eastronsdmmonitor.service`, then daemon-reloads and clears the failed state | `scripts/systemctl_uninstall.sh` (no `src/` code) | `scripts/systemctl_uninstall.sh` |

Threads: `PROC:main` — CLI mode spawns no thread; `service` mode spawns
`THR:PROC:main#http-server`, `THR:PROC:main#data-capture-monitoring`,
`THR:PROC:main#alerting`, and `THR:PROC:main#auto-update` through
`Supervisor::start_all` (and re-spawns `THR:PROC:main#http-server` on
`SIGHUP` through `Supervisor::start_slots` when `http:host` or `http:port`
changes), the transient `THR:PROC:main#join-waiter` threads through
`JoinWaiter::start` at every stop, and the detached `THR:PROC:main#connection`
threads through `http::serve` for every accepted HTTP connection.
`PROC:cargo-manage` — external toolchain process, no threads declared under
`src/`. `PROC:systemctl-install` and `PROC:systemctl-uninstall` — Bash
scripts with no `src/` code and no threads.

## Execution Units

### PROC:main

- Entrypoint(s): `main` of the `eastronsdmmonitor` binary
  (`src/main.rs`) and `main` of the `sdm` binary
  (`src/bin/sdm.rs`); both execute
  `std::process::exit(eastronsdmmonitor::core::run())`, so the two
  deployed binaries share one dispatch (`run`, `dispatch`).
- Lifecycle/trigger: starts on CLI invocation; reads the process
  arguments, binds unlocked stdout and stderr handles (per-write locking,
  avoiding holding the stderr mutex across `service` mode), binds the production
  `SystemRuntime`, and runs `dispatch`: the gated online version check
  executes before argument parsing unless the configuration switch
  `version_check:disable-version-check` equals `yes` (`--ver` and
  `--version` run the dual-source report instead, independent of the
  switch and of the gate); the single subcommand word `service` then
  enters the long-running service mode (`run_service`: PID file lock,
  signal hub, configuration load, runner-thread start, lifecycle event
  loop over `SIGHUP`, `SIGUSR1`, `SIGUSR2`, `SIGTERM`, and `SIGINT`, soft
  stop of every runner thread, exit status `0`, `2`, or `3`); otherwise
  the help screen, the version report, `--upgrade` with the `--dev`/`--develop` and `--force` modifiers,
  `--uninstall`, or one of the configuration commands is handled; the
  process terminates with the dispatch exit code. An I/O failure of a
  writer prints `Error: <cause>` on stderr and yields exit code `1`.
- Internal Call-Trace Tree (internal functions only, call order):
  - `run(...)`: process entry, argument collection, stream binding, exit-code mapping [`src/eastronsdmmonitor/core.rs`]
    - `SystemRuntime::new(...)`: builds the production runtime with the `User-Agent` identity [`src/eastronsdmmonitor/core.rs`]
      - `HttpTransport::new(...)`: blocking HTTPS transport with the hardcoded 2 s global timeout [`src/eastronsdmmonitor/version_check.rs`]
    - `dispatch(args, runtime, out, err)`: gated check, then command routing [`src/eastronsdmmonitor/core.rs`]
      - external boundaries: process arguments, unlocked stdout and stderr handles
      - `SystemRuntime::home_dir(...)`: `$HOME` lookup with account-home fallback [`src/eastronsdmmonitor/core.rs`]
      - `config::config_path(home)`: `$HOME/.config/eastronsdmmonitor/config.json` [`src/eastronsdmmonitor/config.rs`]
      - `config::version_check_disabled(path)`: tolerant switch reader; absent, unreadable, malformed, or non-object files keep the check enabled [`src/eastronsdmmonitor/config.rs`]
        - `config::load_display(path)`: schema-shaped projection of the stored payload [`src/eastronsdmmonitor/config.rs`]
          - `config::read_payload(path)`: read and parse the configuration JSON document [`src/eastronsdmmonitor/config.rs`]
          - `config::json_type_name(value)`: diagnostic type name for a non-object root [`src/eastronsdmmonitor/config.rs`]
      - `RuntimeTransport::new(runtime)`: captures the cache path and the check epoch [`src/eastronsdmmonitor/core.rs`]
        - `SystemRuntime::home_dir(...)` [`src/eastronsdmmonitor/core.rs`]
        - `version_check::cache_path(home)`: `$HOME/.cache/eastronsdmmonitor/check_version_idle-time.json` [`src/eastronsdmmonitor/version_check.rs`]
        - `SystemRuntime::now_epoch(...)`: wall-clock read [`src/eastronsdmmonitor/core.rs`]
          - `version_check::now_epoch()`: epoch seconds [`src/eastronsdmmonitor/version_check.rs`]
      - `check_environment(transport)`: binds the `CheckEnv` of one check execution [`src/eastronsdmmonitor/core.rs`]
      - `version_check::run_version_check(env, VERSION, false, out)`: gated availability check (REQ-007 to REQ-015) [`src/eastronsdmmonitor/version_check.rs`]
        - `colors::notification_colors()`: hardcoded ANSI prefixes [`src/eastronsdmmonitor/colors.rs`]
          - `colors::color_config()`: parses the embedded JSON document once [`src/eastronsdmmonitor/colors.rs`]
          - `colors::palette()`: ordered palette of the embedded document [`src/eastronsdmmonitor/colors.rs`]
        - `version_check::read_cache(path)`: idle-time cache read, cache miss on any error [`src/eastronsdmmonitor/version_check.rs`]
        - `version_check::gate_allows_request(cache, now)`: idle-time gate [`src/eastronsdmmonitor/version_check.rs`]
        - `CheckEnv::fetch_latest(FetchTarget::CratesIo)`: HTTPS query plus crates.io extraction [`src/eastronsdmmonitor/version_check.rs`]
          - `RuntimeTransport::fetch(target)`: adapter over the runtime [`src/eastronsdmmonitor/core.rs`]
            - `SystemRuntime::fetch(target)` [`src/eastronsdmmonitor/core.rs`]
              - `HttpTransport::fetch(target)`: blocking GET with `User-Agent` and `Accept` headers [`src/eastronsdmmonitor/version_check.rs`]
                - `classify_error(error)`: status, timeout, or transport classification [`src/eastronsdmmonitor/version_check.rs`]
          - `version_check::extract_crates_version(body)`: `crate.max_stable_version`, fallback `crate.max_version` [`src/eastronsdmmonitor/version_check.rs`]
        - `report_failure(env, error, out)`: red failure note plus 86400 s backoff [`src/eastronsdmmonitor/version_check.rs`]
          - `version_check::print_colored(out, color, message)`: ANSI-colored stdout line [`src/eastronsdmmonitor/version_check.rs`]
          - `version_check::persist_cache(path, epoch, delay)`: best-effort cache write [`src/eastronsdmmonitor/version_check.rs`]
        - `version_check::parse_version(latest)`: tolerant tuple key [`src/eastronsdmmonitor/version_check.rs`]
        - `version_check::parse_version(installed)`: tolerant tuple key [`src/eastronsdmmonitor/version_check.rs`]
        - `version_check::print_colored(out, new_version_color, message)`: green availability note when the latest version is greater [`src/eastronsdmmonitor/version_check.rs`]
        - `version_check::persist_cache(path, epoch, 3600)`: success refresh [`src/eastronsdmmonitor/version_check.rs`]
          - `version_check::write_cache(path, epoch, delay)`: four-field cache document [`src/eastronsdmmonitor/version_check.rs`]
            - `version_check::cache_payload(epoch, delay)`: builds the ordered four-field object [`src/eastronsdmmonitor/version_check.rs`]
              - `version_check::human_timestamp(epoch)`: UTC ISO-8601 rendering of the check instant [`src/eastronsdmmonitor/version_check.rs`]
                - `version_check::civil_from_days(days)`: civil-date conversion [`src/eastronsdmmonitor/version_check.rs`]
              - `version_check::human_timestamp(idle_epoch)`: UTC ISO-8601 rendering of the idle instant [`src/eastronsdmmonitor/version_check.rs`]
                - `version_check::civil_from_days(days)` [`src/eastronsdmmonitor/version_check.rs`]
            - `config::json_document(value)`: compact JSON serialization [`src/eastronsdmmonitor/config.rs`]
              - `config::write_json(value, text)`: recursive serializer [`src/eastronsdmmonitor/config.rs`]
      - `management::print_help(VERSION, out)`: help screen for no arguments, `--help`, or unknown input [`src/eastronsdmmonitor/management.rs`]
        - `management::build_help_text(version)`: REQ-001 template rendering, including the `service` subcommand entry after `--help` [`src/eastronsdmmonitor/management.rs`]
          - `management::help_entry(flag, description)`: one aligned entry line, repeated for every listed flag and subcommand word [`src/eastronsdmmonitor/management.rs`]
      - `version_check::run_version_report(env, VERSION, out)`: dual-source report for `--ver` and `--version` (REQ-002, REQ-027 to REQ-031) [`src/eastronsdmmonitor/version_check.rs`]
        - `colors::notification_colors()` [`src/eastronsdmmonitor/colors.rs`]
          - `colors::color_config()` [`src/eastronsdmmonitor/colors.rs`]
        - `fetch_report_source(env, FetchTarget::CratesIo, error_color, out)`: crates.io row [`src/eastronsdmmonitor/version_check.rs`]
          - `CheckEnv::fetch_latest(target)` [`src/eastronsdmmonitor/version_check.rs`]
            - `RuntimeTransport::fetch(target)` [`src/eastronsdmmonitor/core.rs`]
              - `SystemRuntime::fetch(target)` [`src/eastronsdmmonitor/core.rs`]
                - `HttpTransport::fetch(target)` [`src/eastronsdmmonitor/version_check.rs`]
                  - `classify_error(error)` [`src/eastronsdmmonitor/version_check.rs`]
            - `version_check::extract_crates_version(body)` [`src/eastronsdmmonitor/version_check.rs`]
          - `version_check::print_colored(out, error_color, message)`: red note naming the failed source [`src/eastronsdmmonitor/version_check.rs`]
          - `version_check::unknown_value(reason)`: `unknown (<reason>)` placeholder [`src/eastronsdmmonitor/version_check.rs`]
        - `fetch_report_source(env, FetchTarget::GitHub, error_color, out)`: GitHub row [`src/eastronsdmmonitor/version_check.rs`]
          - `CheckEnv::fetch_latest(target)` [`src/eastronsdmmonitor/version_check.rs`]
            - `RuntimeTransport::fetch(target)` [`src/eastronsdmmonitor/core.rs`]
              - `SystemRuntime::fetch(target)` [`src/eastronsdmmonitor/core.rs`]
                - `HttpTransport::fetch(target)` [`src/eastronsdmmonitor/version_check.rs`]
                  - `classify_error(error)` [`src/eastronsdmmonitor/version_check.rs`]
            - `version_check::extract_github_version(body)`: `tag_name` stripped of its `v` prefix [`src/eastronsdmmonitor/version_check.rs`]
          - `version_check::print_colored(out, error_color, message)` [`src/eastronsdmmonitor/version_check.rs`]
          - `version_check::unknown_value(reason)` [`src/eastronsdmmonitor/version_check.rs`]
        - `version_check::format_report_row(label, value)`: installed row, label padded to 18 characters [`src/eastronsdmmonitor/version_check.rs`]
        - `version_check::format_report_row(label, value)`: crates.io row [`src/eastronsdmmonitor/version_check.rs`]
        - `version_check::format_report_row(label, value)`: GitHub row [`src/eastronsdmmonitor/version_check.rs`]
        - `version_check::persist_cache(path, epoch, delay)`: 3600 s or 86400 s following the crates.io outcome [`src/eastronsdmmonitor/version_check.rs`]
          - `version_check::write_cache(path, epoch, delay)` [`src/eastronsdmmonitor/version_check.rs`]
            - `version_check::cache_payload(epoch, delay)` [`src/eastronsdmmonitor/version_check.rs`]
              - `version_check::human_timestamp(epoch)` [`src/eastronsdmmonitor/version_check.rs`]
                - `version_check::civil_from_days(days)` [`src/eastronsdmmonitor/version_check.rs`]
              - `version_check::human_timestamp(idle_epoch)` [`src/eastronsdmmonitor/version_check.rs`]
                - `version_check::civil_from_days(days)` [`src/eastronsdmmonitor/version_check.rs`]
            - `config::json_document(value)` [`src/eastronsdmmonitor/config.rs`]
              - `config::write_json(value, text)` [`src/eastronsdmmonitor/config.rs`]
      - `service::is_service_invocation(args)`: `true` when the argument vector is exactly `[`service`]`; the branch runs only after the gated check [`src/eastronsdmmonitor/service/lifecycle.rs`]
      - `service::run_service()`: service-mode process entry; returns the process exit status [`src/eastronsdmmonitor/service/lifecycle.rs`]
        - `SyslogLogger::open(PROGRAM_NAME)`: `openlog` with `LOG_PID` and `LOG_DAEMON` (external boundary: `libc::openlog`) [`src/eastronsdmmonitor/service/syslog.rs`]
          - `stderr_is_terminal()`: `isatty(STDERR_FILENO)` decides the stderr echo [`src/eastronsdmmonitor/service/syslog.rs`]
        - `supervise(logger)`: Linux lifecycle; non-Linux platforms log and return exit status `1` [`src/eastronsdmmonitor/service/lifecycle.rs`]
          - `version_check::now_epoch()`: process start epoch [`src/eastronsdmmonitor/version_check.rs`]
          - `SignalHub::install()`: self-pipe plus handlers for `SIGTERM`, `SIGINT`, `SIGHUP`, `SIGUSR1`, `SIGUSR2`; `SIGPIPE` ignored [`src/eastronsdmmonitor/service/signal_hub.rs`]
            - `SignalHub::configure()`: `FD_CLOEXEC` on both ends and `sigaction` per lifecycle signal [`src/eastronsdmmonitor/service/signal_hub.rs`]
              - `forward_signal(signal)`: handler writing the signal number into the pipe (runs on the main thread only) [`src/eastronsdmmonitor/service/signal_hub.rs`]
            - `SignalHub::restore_defaults()`: only on a partial installation failure [`src/eastronsdmmonitor/service/signal_hub.rs`]
          - `SignalHub::block_lifecycle_signals()`: blocks the lifecycle set before any thread spawns [`src/eastronsdmmonitor/service/signal_hub.rs`]
            - `change_mask(how)`: `pthread_sigmask` with the lifecycle set [`src/eastronsdmmonitor/service/signal_hub.rs`]
          - `pid_file::default_pid_file_path()`: `$XDG_RUNTIME_DIR/eastronsdmmonitor.pid`, else `$HOME/.cache/eastronsdmmonitor/eastronsdmmonitor.pid` [`src/eastronsdmmonitor/service/pid_file.rs`]
            - `version_check::cache_path(home)`: cache directory of the fallback location [`src/eastronsdmmonitor/version_check.rs`]
          - `PidFile::acquire(path)`: exclusive `flock`, truncate, `pid` line, fsync; `AlreadyRunning` yields exit status `2` [`src/eastronsdmmonitor/service/pid_file.rs`]
            - `lock_exclusive(file, path)`: `flock(LOCK_EX | LOCK_NB)` [`src/eastronsdmmonitor/service/pid_file.rs`]
              - `read_pid(file)`: PID of the holder, only on lock contention [`src/eastronsdmmonitor/service/pid_file.rs`]
          - `PidFile::recorded_pid()`: read-back of the written PID for the start log [`src/eastronsdmmonitor/service/pid_file.rs`]
            - `read_pid(file)` [`src/eastronsdmmonitor/service/pid_file.rs`]
          - `run_until_signal(hub, logger, pid_path, recorded_pid, started_epoch)`: configuration, board, supervisor, start, event loop, stop [`src/eastronsdmmonitor/service/lifecycle.rs`]
            - `load_effective_configuration(logger)`: absent file -> `config::default_config`; present file -> read, validate, project [`src/eastronsdmmonitor/service/lifecycle.rs`]
              - `config::config_path(home)` [`src/eastronsdmmonitor/config.rs`]
              - `config::read_payload(path)` [`src/eastronsdmmonitor/config.rs`]
              - `config::validate_config(payload)` [`src/eastronsdmmonitor/config.rs`]
              - `config::effective_config(payload)` [`src/eastronsdmmonitor/config.rs`]
              - `version_check::now_epoch()` [`src/eastronsdmmonitor/version_check.rs`]
            - `WebPushManager::from_config(home, schema)`: resolves startup-only VAPID overrides and builds the shared Web Push manager [`src/eastronsdmmonitor/service/web_push.rs`]
              - `config::resolve_data_dir(home, path)`: expands the configured private key path [`src/eastronsdmmonitor/config.rs`]
              - `WebPushManager::initialize(store_path, sender, allow_insecure_test_endpoints, key_file, subject)`: imports or generates the signing key, loads existing subscriptions, and commits replacements before serving clients [`src/eastronsdmmonitor/service/web_push.rs`]
                - `load_vapid_key_file(path)`: reads bounded PKCS#8 DER and validates the P-256 key through `vapid_keypair_from_der` [`src/eastronsdmmonitor/service/web_push.rs`]
                - `load_store(path, allow_insecure_test_endpoints)`: loads the stored keypair, fallback contact, and matching subscriptions [`src/eastronsdmmonitor/service/web_push.rs`]
                - `generate_vapid_keypair()`: creates a keypair when neither a configured key nor a valid stored key exists [`src/eastronsdmmonitor/service/web_push.rs`]
                - `save_store(path, state)`: atomically commits the new keypair and clears subscriptions when the public key changes [`src/eastronsdmmonitor/service/web_push.rs`]
            - `SyslogLogger::debug_mask_from_config(schema)` and `SyslogLogger::set_debug_mask(mask)`: apply initial debug section bitmask [`src/eastronsdmmonitor/service/syslog.rs`]
              - `config::parse_debug_sections(sections)` [`src/eastronsdmmonitor/config.rs`]
            - `ServiceBoard::with_web_push(started_epoch, web_push)`: shared Web Push manager, production Pushover channel (`HttpPushoverSender::new`), and status records of the four registry slots [`src/eastronsdmmonitor/service/supervisor.rs`]
              - `ServiceBoard::initial_states()`: every slot `Reserved` in registry order [`src/eastronsdmmonitor/service/supervisor.rs`]
            - `SystemSampler::new()`: first `/proc` sample [`src/eastronsdmmonitor/service/system_metrics.rs`]
              - `SystemSampler::refresh()` [`src/eastronsdmmonitor/service/system_metrics.rs`]
            - `runners()`: `WebApp::new()` for `http-server`, `Capture` for `data-capture-monitoring`, `Alerting::new()` for `alerting`, `AutoUpdate::new()` for `auto-update` [`src/eastronsdmmonitor/service/lifecycle.rs`]
              - `WebApp::new()` [`src/eastronsdmmonitor/service/web_app.rs`]
              - `Alerting::new()` [`src/eastronsdmmonitor/service/alerting.rs`]
                - `HttpPushoverSender::new()` [`src/eastronsdmmonitor/service/pushover.rs`]
            - `Supervisor::new(board, logger, configuration, metrics, runners)`: initializes shared `ModbusBus` through `Supervisor::with_bus` [`src/eastronsdmmonitor/service/supervisor.rs`]
              - `ModbusBus::new()` [`src/eastronsdmmonitor/service/bus.rs`]
            - `Supervisor::start_all()`: delegates to `Supervisor::start_slots(&SlotId::ALL)` to launch one thread per implemented slot in registry order [`src/eastronsdmmonitor/service/supervisor.rs`]
              - `Supervisor::start_slots(slots)`: starts each listed slot [`src/eastronsdmmonitor/service/supervisor.rs`]
                - `Supervisor::start(slot)`: reserved slots -> `Reserved`; implemented slots -> `Starting` then thread spawn (external boundary: `std::thread::Builder::spawn` running `supervise_runner`) [`src/eastronsdmmonitor/service/supervisor.rs`]
                  - `ServiceBoard::set_state(slot, Starting or Reserved, detail)` [`src/eastronsdmmonitor/service/supervisor.rs`]
            - `ServiceBoard::set_phase(Running)`: process phase published before the signals are unblocked [`src/eastronsdmmonitor/service/supervisor.rs`]
            - `SignalHub::unblock_lifecycle_signals()`: main-thread delivery of the lifecycle signals [`src/eastronsdmmonitor/service/signal_hub.rs`]
              - `change_mask(how)` [`src/eastronsdmmonitor/service/signal_hub.rs`]
            - `configured_http_endpoint(configuration)`: resolves formatted HTTP endpoint for logging [`src/eastronsdmmonitor/service/lifecycle.rs`]
              - `config::listen_endpoint(schema, section_token)` and `config::format_endpoint(host, port)` [`src/eastronsdmmonitor/config.rs`]
            - `SyslogLogger::notice(message)`: start record naming the effective HTTP listen endpoint [`src/eastronsdmmonitor/service/syslog.rs`]
              - `SyslogLogger::log(level, message)`: `syslog(priority, "%s", message)` (external boundary: `libc::syslog`) [`src/eastronsdmmonitor/service/syslog.rs`]
            - `event_loop(hub, logger, board, configuration, supervisor)`: blocks on `SignalHub::wait` and dispatches one event per iteration [`src/eastronsdmmonitor/service/lifecycle.rs`]
              - `SignalHub::wait()`: blocking one-byte read of the self-pipe [`src/eastronsdmmonitor/service/signal_hub.rs`]
                - `SignalHub::map(signal)`: `SIGHUP` -> `Reload`, `SIGUSR1` -> `SoftRestart`, `SIGUSR2` -> `HardRestart`, else `Terminate` [`src/eastronsdmmonitor/service/signal_hub.rs`]
              - on `Terminate`: `ServiceBoard::set_phase(Stopping)`, then `SyslogLogger::notice(message)` [`src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/syslog.rs`]
              - on `Reload`: `ServiceBoard::set_phase(Reloading)`, `reload_configuration(configuration, logger)`, optional live listener rebind (`Supervisor::stop_slots` then `Supervisor::start_slots` for `SlotId::HttpServer` without interrupting `data-capture-monitoring`, `alerting`, or `auto-update`), `ServiceBoard::record_reload()`, `ServiceBoard::set_phase(Running)` [`src/eastronsdmmonitor/service/lifecycle.rs`, `src/eastronsdmmonitor/service/supervisor.rs`]
                - `load_effective_configuration(logger)`: re-read and validate the configuration file; reload preserves active VAPID settings and defers VAPID changes until restart; an invalid file keeps the previous configuration and logs an error [`src/eastronsdmmonitor/service/lifecycle.rs`]
                - `config::listen_endpoint(schema, "http")`: compares previous and reloaded `(host, port)` for `http` [`src/eastronsdmmonitor/config.rs`]
                - `SyslogLogger::debug_mask_from_config(schema)` and `SyslogLogger::set_debug_mask(mask)`: apply updated debug mask live [`src/eastronsdmmonitor/service/syslog.rs`]
                - `Supervisor::stop_slots(changed_slots, SHUTDOWN_GRACE)` and `Supervisor::start_slots(changed_slots)`: stops and rebinds `http-server`, leaving `ModbusBus` and worker slots untouched [`src/eastronsdmmonitor/service/supervisor.rs`]
                - `configured_http_endpoint(configuration)` [`src/eastronsdmmonitor/service/lifecycle.rs`]
                - `SyslogLogger::notice(message)` or `SyslogLogger::error(message)` [`src/eastronsdmmonitor/service/syslog.rs`]
              - on `SoftRestart`: `ServiceBoard::set_phase(SoftRestart)`, `Supervisor::stop_all(SHUTDOWN_GRACE)`, `Supervisor::start_all()`, `ServiceBoard::record_soft_restart()`, `ServiceBoard::set_phase(Running)` [`src/eastronsdmmonitor/service/lifecycle.rs`, `src/eastronsdmmonitor/service/supervisor.rs`]
              - on `HardRestart`: `ServiceBoard::set_phase(HardRestart)`; the loop returns exit status `3` [`src/eastronsdmmonitor/service/lifecycle.rs`, `src/eastronsdmmonitor/service/supervisor.rs`]
            - `Supervisor::stop_all(SHUTDOWN_GRACE)`: delegates to `Supervisor::stop_slots(&SlotId::ALL, SHUTDOWN_GRACE)`, then closes shared Modbus sessions via `ModbusBus::close_all` [`src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/bus.rs`]
              - `Supervisor::stop_slots(slots, grace)`: stop tokens, `Stopping` state, join of each listed runner thread (grace deadline, then an unbounded wait, REQ-056) [`src/eastronsdmmonitor/service/supervisor.rs`]
                - `ServiceBoard::set_state(slot, Stopping or Failed, detail)` [`src/eastronsdmmonitor/service/supervisor.rs`]
                - `JoinWaiter::start(thread)`: one waiter thread per runner joining it exactly once (external boundary: `std::thread::spawn`) [`src/eastronsdmmonitor/service/supervisor.rs`]
                - `JoinWaiter::wait_until(deadline)`: `recv_timeout` bounded by the shared grace deadline (external boundary: `mpsc::Receiver::recv_timeout`) [`src/eastronsdmmonitor/service/supervisor.rs`]
                  - `JoinWaiter::join()`: only for a thread still running at the deadline; unbounded `recv` until that thread exited (REQ-056) [`src/eastronsdmmonitor/service/supervisor.rs`]
                - `SyslogLogger::error(message)`: only for a thread that missed the deadline and is awaited afterwards [`src/eastronsdmmonitor/service/syslog.rs`]
            - `SyslogLogger::notice(message)` or `SyslogLogger::error(message)`: stop record [`src/eastronsdmmonitor/service/syslog.rs`]
          - `PidFile::drop()`: removes the PID file; the descriptor closes next, releasing the `flock` [`src/eastronsdmmonitor/service/pid_file.rs`]
        - `SyslogLogger::notice(message)`: exit-status record [`src/eastronsdmmonitor/service/syslog.rs`]
          - `exit_label(exit)`: text of the exit status [`src/eastronsdmmonitor/service/lifecycle.rs`]
        - `SyslogLogger::drop()`: `closelog` (external boundary: `libc::closelog`) [`src/eastronsdmmonitor/service/syslog.rs`]
      - `management::cmd_upgrade(runtime, develop, force, out, err)`: `--upgrade` variants (REQ-003, REQ-004, REQ-032 to REQ-038) [`src/eastronsdmmonitor/management.rs`]
        - `management::upgrade_command(develop, force)`: exact argv selection [`src/eastronsdmmonitor/management.rs`]
        - `management::run_management_command(runtime, "--upgrade", command, out, err)`: platform gate [`src/eastronsdmmonitor/management.rs`]
          - `SystemRuntime::is_linux()`: compile-time platform token [`src/eastronsdmmonitor/core.rs`]
            - `management::is_linux()`: `std::env::consts::OS == "linux"` [`src/eastronsdmmonitor/management.rs`]
          - `management::manual_fallback(flag, command)`: warning plus manual command on non-Linux platforms [`src/eastronsdmmonitor/management.rs`]
          - `SystemRuntime::run_command(argv)`: child spawn on Linux, exit-code propagation [`src/eastronsdmmonitor/core.rs`]
      - `management::cmd_uninstall(runtime, out, err)`: `--uninstall` (REQ-005, REQ-006) [`src/eastronsdmmonitor/management.rs`]
        - `management::run_management_command(runtime, "--uninstall", UNINSTALL_COMMAND, out, err)` [`src/eastronsdmmonitor/management.rs`]
          - `SystemRuntime::is_linux()` [`src/eastronsdmmonitor/core.rs`]
            - `management::is_linux()` [`src/eastronsdmmonitor/management.rs`]
          - `management::manual_fallback(flag, command)` [`src/eastronsdmmonitor/management.rs`]
          - `SystemRuntime::run_command(argv)` [`src/eastronsdmmonitor/core.rs`]
      - `config::handle_get(args, config_file, out, err)`: `--get Path` (REQ-016) [`src/eastronsdmmonitor/config.rs`]
        - `config::operand_values(args, "--get", 1, 1)`: operand extraction with arity check [`src/eastronsdmmonitor/config.rs`]
          - `config::usage_examples(flag)`: schema-valid examples on arity failure [`src/eastronsdmmonitor/config.rs`]
            - `config::default_config()`: schema defaults in canonical order [`src/eastronsdmmonitor/config.rs`]
        - `config::single(operands)`: unwraps the validated operand [`src/eastronsdmmonitor/config.rs`]
        - `config::ensure_bootstrapped(path)`: creates directories and the empty-object bootstrap file when absent (REQ-052) [`src/eastronsdmmonitor/config.rs`]
          - `config::atomic_write_json(path, payload)`: bootstrap file initialization [`src/eastronsdmmonitor/config.rs`]
        - `config::load_strict(path)`: read plus sparse strict validation (REQ-053) [`src/eastronsdmmonitor/config.rs`]
          - `config::read_payload(path)` [`src/eastronsdmmonitor/config.rs`]
          - `config::validate_config(payload)`: unknown-key rejection (including any unknown `rest` section), sparse key acceptance, and typed value checks (including `validate_host`) (REQ-053, REQ-130) [`src/eastronsdmmonitor/config.rs`]
            - `config::section(token)`: schema section lookup [`src/eastronsdmmonitor/config.rs`]
            - `SectionSpec::param(token)`: schema parameter lookup [`src/eastronsdmmonitor/config.rs`]
            - `ParamSpec::allows(value)`: typed value validation (`validate_host`, `parse_meters_with_labels`, `parse_device`, integer bounds, `validate_data_dir`, `validate_optional_token`, `parse_debug_sections`, enum membership) [`src/eastronsdmmonitor/config.rs`]
              - `config::validate_host(text)`: offline IPv4, bare IPv6, and RFC 1123 hostname validation [`src/eastronsdmmonitor/config.rs`]
            - `ParamSpec::allowed_values()`: diagnostic value list [`src/eastronsdmmonitor/config.rs`]
            - `config::json_type_name(value)`: diagnostic type name [`src/eastronsdmmonitor/config.rs`]
            - `sorted(tokens)`: diagnostic ordering [`src/eastronsdmmonitor/config.rs`]
            - `bracketed(tokens)`: diagnostic list rendering [`src/eastronsdmmonitor/config.rs`]
            - `unknown_keys_message(prefix, label, unknown)`: unknown-key diagnostic text (REQ-053) [`src/eastronsdmmonitor/config.rs`]
        - `config::effective_config(payload)`: schema defaults overlaid with the stored overrides (REQ-016, REQ-049) [`src/eastronsdmmonitor/config.rs`]
          - `config::default_config()`: schema defaults in canonical order [`src/eastronsdmmonitor/config.rs`]
        - `config::resolve_path(path)`: canonical path resolution (REQ-022) [`src/eastronsdmmonitor/config.rs`]
          - `config::section(token)` [`src/eastronsdmmonitor/config.rs`]
          - `SectionSpec::param(token)` [`src/eastronsdmmonitor/config.rs`]
          - `valid_sections()`: diagnostic section list [`src/eastronsdmmonitor/config.rs`]
          - `quoted(token)`: diagnostic quoting [`src/eastronsdmmonitor/config.rs`]
        - `config::get_value(payload, path)`: value at the resolved path [`src/eastronsdmmonitor/config.rs`]
        - `config::json_document(value)`: one compact JSON document [`src/eastronsdmmonitor/config.rs`]
          - `config::write_json(value, text)` [`src/eastronsdmmonitor/config.rs`]
        - `config::fail(error, err)`: stderr diagnostic with exit status 1 on any failure [`src/eastronsdmmonitor/config.rs`]
      - `config::handle_set(args, config_file, out, err)`: `--set Path Value` (REQ-017) [`src/eastronsdmmonitor/config.rs`]
        - `config::operand_values(args, "--set", 2, 2)` [`src/eastronsdmmonitor/config.rs`]
          - `config::usage_examples(flag)` [`src/eastronsdmmonitor/config.rs`]
            - `config::default_config()` [`src/eastronsdmmonitor/config.rs`]
        - `config::ensure_bootstrapped(path)` [`src/eastronsdmmonitor/config.rs`]
          - `config::atomic_write_json(path, payload)` [`src/eastronsdmmonitor/config.rs`]
        - `config::load_strict(path)` [`src/eastronsdmmonitor/config.rs`]
          - `config::read_payload(path)` [`src/eastronsdmmonitor/config.rs`]
          - `config::validate_config(payload)` [`src/eastronsdmmonitor/config.rs`]
        - `config::set_value(payload, path, raw)`: typed mutation on a copy, pruned of default values (REQ-017, REQ-049, DES-101) [`src/eastronsdmmonitor/config.rs`]
          - `config::resolve_path(path)` [`src/eastronsdmmonitor/config.rs`]
          - `config::parse_value(param, raw)`: Selection token validation [`src/eastronsdmmonitor/config.rs`]
            - `ParamSpec::allows(value)` [`src/eastronsdmmonitor/config.rs`]
          - `root_mut(payload)`: mutable root object [`src/eastronsdmmonitor/config.rs`]
          - `config::prune_default_values(payload)`: removes default-valued members and emptied sections (REQ-049 to REQ-051, DES-101) [`src/eastronsdmmonitor/config.rs`]
            - `config::default_config()`: default values driving the pruning [`src/eastronsdmmonitor/config.rs`]
          - `config::validate_config(payload)`: sparse key acceptance and enum membership (REQ-053) [`src/eastronsdmmonitor/config.rs`]
        - `config::atomic_write_json(path, updated)`: atomic persistence (DES-014) [`src/eastronsdmmonitor/config.rs`]
          - `read_prior_mode(path)`: permission bits of the prior file [`src/eastronsdmmonitor/config.rs`]
          - `open_temporary(path)`: exclusive same-directory temporary file [`src/eastronsdmmonitor/config.rs`]
          - `commit_temporary(temporary, temporary_path, target, text, prior_mode)`: write, fsync, rename [`src/eastronsdmmonitor/config.rs`]
            - `apply_prior_mode(temporary_path, mode)`: mode preservation [`src/eastronsdmmonitor/config.rs`]
        - `config::fail(error, err)` [`src/eastronsdmmonitor/config.rs`]
      - `config::handle_unset(args, config_file, out, err)`: `--unset Path` (REQ-018) [`src/eastronsdmmonitor/config.rs`]
        - `config::operand_values(args, "--unset", 1, 1)` [`src/eastronsdmmonitor/config.rs`]
          - `config::usage_examples(flag)` [`src/eastronsdmmonitor/config.rs`]
            - `config::default_config()` [`src/eastronsdmmonitor/config.rs`]
        - `config::single(operands)` [`src/eastronsdmmonitor/config.rs`]
        - `config::ensure_bootstrapped(path)` [`src/eastronsdmmonitor/config.rs`]
          - `config::atomic_write_json(path, payload)` [`src/eastronsdmmonitor/config.rs`]
        - `config::load_strict(path)` [`src/eastronsdmmonitor/config.rs`]
          - `config::read_payload(path)` [`src/eastronsdmmonitor/config.rs`]
          - `config::validate_config(payload)` [`src/eastronsdmmonitor/config.rs`]
        - `config::unset_value(payload, path)`: restore-to-default removal mutation on a copy (REQ-018, REQ-049, DES-101) [`src/eastronsdmmonitor/config.rs`]
          - `config::resolve_path(path)` [`src/eastronsdmmonitor/config.rs`]
          - `root_mut(payload)` [`src/eastronsdmmonitor/config.rs`]
          - `config::prune_default_values(payload)`: removes default-valued members and emptied sections (REQ-049 to REQ-051, DES-101) [`src/eastronsdmmonitor/config.rs`]
            - `config::default_config()`: default values driving the pruning [`src/eastronsdmmonitor/config.rs`]
          - `config::validate_config(payload)`: sparse key acceptance and enum membership (REQ-053) [`src/eastronsdmmonitor/config.rs`]
        - `config::atomic_write_json(path, updated)` [`src/eastronsdmmonitor/config.rs`]
          - `read_prior_mode(path)` [`src/eastronsdmmonitor/config.rs`]
          - `open_temporary(path)` [`src/eastronsdmmonitor/config.rs`]
          - `commit_temporary(...)` [`src/eastronsdmmonitor/config.rs`]
            - `apply_prior_mode(temporary_path, mode)` [`src/eastronsdmmonitor/config.rs`]
        - `config::fail(error, err)` [`src/eastronsdmmonitor/config.rs`]
      - `config::handle_print_raw(args, config_file, out, err)`: `--print-raw` (REQ-021) [`src/eastronsdmmonitor/config.rs`]
        - `config::operand_values(args, "--print-raw", 0, 0)` [`src/eastronsdmmonitor/config.rs`]
          - `config::usage_examples(flag)` [`src/eastronsdmmonitor/config.rs`]
            - `config::default_config()` [`src/eastronsdmmonitor/config.rs`]
        - `config::ensure_bootstrapped(path)` [`src/eastronsdmmonitor/config.rs`]
          - `config::atomic_write_json(path, payload)` [`src/eastronsdmmonitor/config.rs`]
        - `config::fail(error, err)` [`src/eastronsdmmonitor/config.rs`]
      - `config_render::handle_print(args, config_file, out, err)`: `--print [Path]` (REQ-019) [`src/eastronsdmmonitor/config_render.rs`]
        - `render_tree_command(args, "--print", config_file, build_print_root)`: load, build, and render [`src/eastronsdmmonitor/config_render.rs`]
          - `config::operand_values(args, "--print", 0, 1)` [`src/eastronsdmmonitor/config.rs`]
            - `config::usage_examples(flag)` [`src/eastronsdmmonitor/config.rs`]
              - `config::default_config()` [`src/eastronsdmmonitor/config.rs`]
          - `config::ensure_bootstrapped(path)` [`src/eastronsdmmonitor/config.rs`]
            - `config::atomic_write_json(path, payload)` [`src/eastronsdmmonitor/config.rs`]
          - `config::load_display(path)`: stale-schema tolerant projection [`src/eastronsdmmonitor/config.rs`]
            - `config::read_payload(path)` [`src/eastronsdmmonitor/config.rs`]
            - `config::json_type_name(value)` [`src/eastronsdmmonitor/config.rs`]
          - `build_print_root(payload, path)`: display root of the current values [`src/eastronsdmmonitor/config_render.rs`]
            - `config::resolve_path(path)`: only when a path operand is present [`src/eastronsdmmonitor/config.rs`]
            - `build_print_section(section, payload)`: section node with parameter children [`src/eastronsdmmonitor/config_render.rs`]
              - `current_value(payload, section_token, param)`: stored value or schema default [`src/eastronsdmmonitor/config_render.rs`]
              - `build_print_parameter(section, param, value)`: parameter node with the `Sel` and `Value` table [`src/eastronsdmmonitor/config_render.rs`]
                - `json_string(text)`: JSON string literal rendering [`src/eastronsdmmonitor/config_render.rs`]
                - `format_table(headers, rows)`: measured-width box-drawing table [`src/eastronsdmmonitor/config_render.rs`]
                  - `display_width(text)`: terminal-cell width [`src/eastronsdmmonitor/config_render.rs`]
                - `selection_rows(param, current)`: exactly one `[*]` row [`src/eastronsdmmonitor/config_render.rs`]
                  - `json_string(token)` [`src/eastronsdmmonitor/config_render.rs`]
              - `section_heading(section)`: `[Path: <canonical path>]` heading [`src/eastronsdmmonitor/config_render.rs`]
          - `render_tree(root)`: canonical prefix traversal [`src/eastronsdmmonitor/config_render.rs`]
            - `emit_node(node, ancestor_has_next, is_last, lines)`: recursive node, details, and children emission [`src/eastronsdmmonitor/config_render.rs`]
        - `config::fail(error, err)` [`src/eastronsdmmonitor/config.rs`]
      - `config_render::handle_info(args, config_file, out, err)`: `--info [Path]` (REQ-020) [`src/eastronsdmmonitor/config_render.rs`]
        - `render_tree_command(args, "--info", config_file, build_info_root)`: load, build, and render [`src/eastronsdmmonitor/config_render.rs`]
          - `config::operand_values(args, "--info", 0, 1)` [`src/eastronsdmmonitor/config.rs`]
            - `config::usage_examples(flag)` [`src/eastronsdmmonitor/config.rs`]
              - `config::default_config()` [`src/eastronsdmmonitor/config.rs`]
          - `config::ensure_bootstrapped(path)` [`src/eastronsdmmonitor/config.rs`]
            - `config::atomic_write_json(path, payload)` [`src/eastronsdmmonitor/config.rs`]
          - `config::load_display(path)` [`src/eastronsdmmonitor/config.rs`]
            - `config::read_payload(path)` [`src/eastronsdmmonitor/config.rs`]
            - `config::json_type_name(value)` [`src/eastronsdmmonitor/config.rs`]
          - `build_info_root(path)`: display root of the schema documentation [`src/eastronsdmmonitor/config_render.rs`]
            - `config::resolve_path(path)`: only when a path operand is present [`src/eastronsdmmonitor/config.rs`]
            - `build_info_section(section)`: section node with overwrite and reset commands [`src/eastronsdmmonitor/config_render.rs`]
              - `config::default_config()`: schema-valid sample object [`src/eastronsdmmonitor/config.rs`]
              - `build_info_parameter(section, param)`: parameter node with type, constraints, default, and `Allowed Values` table [`src/eastronsdmmonitor/config_render.rs`]
                - `ParamSpec::constraints()`: allowed-value count [`src/eastronsdmmonitor/config.rs`]
                - `color_meaning(token)`: ANSI SGR meaning for palette tokens [`src/eastronsdmmonitor/config_render.rs`]
                  - `colors::palette()` [`src/eastronsdmmonitor/colors.rs`]
                    - `colors::color_config()` [`src/eastronsdmmonitor/colors.rs`]
                - `json_string(text)` [`src/eastronsdmmonitor/config_render.rs`]
                - `format_table(headers, rows)` [`src/eastronsdmmonitor/config_render.rs`]
                  - `display_width(text)` [`src/eastronsdmmonitor/config_render.rs`]
              - `section_heading(section)` [`src/eastronsdmmonitor/config_render.rs`]
            - `build_info_parameter(section, param)`: only when the path names a parameter [`src/eastronsdmmonitor/config_render.rs`]
          - `render_tree(root)` [`src/eastronsdmmonitor/config_render.rs`]
            - `emit_node(node, ancestor_has_next, is_last, lines)` [`src/eastronsdmmonitor/config_render.rs`]
        - `config::fail(error, err)` [`src/eastronsdmmonitor/config.rs`]
  - Not reachable from the process entrypoints: the skeleton copy module
    `sdm::main` (scaffold dispatcher placeholder returning `0`)
    is compiled into the library crate and is callable only by library
    consumers [`src/lib.rs`, `src/sdm/main.rs`, `src/sdm/core.rs`].
- External Boundaries: process arguments and `$HOME`, `$XDG_RUNTIME_DIR`
  environment variables (`std::env`), wall clock (`std::time::SystemTime`),
  compile-time platform token (`std::env::consts::OS`), stdout and stderr
  writers, cache and configuration files under `$HOME`, HTTPS client
  (`ureq`, rustls transport, Mozilla root store), child-process spawn
  (`std::process::Command`), process exit (`std::process::exit`);
  service mode adds POSIX signals and `pthread_sigmask` through the
  self-pipe (`libc::pipe`, `sigaction`, `read`), the PID file with
  `libc::flock`, syslog (`libc::openlog`, `syslog`, `closelog` writing to
  `/dev/log`), thread spawn (`std::thread::Builder::spawn`), and the
  process-directed `libc::kill(getpid(), SIGUSR2)`.

### THR:PROC:main#http-server

- Entrypoint(s): thread body spawned by `Supervisor::start` for the
  `http-server` slot (`src/eastronsdmmonitor/service/supervisor.rs`), named
  `eastronsdmmonitor/http-server`, running `supervise_runner` with the
  `WebApp` runner.
- Lifecycle/trigger: starts at every `Supervisor::start_all` (service start
  and `SIGUSR1` soft restart) and on `SIGHUP` live listener rebind via
  `Supervisor::start_slots`; binds the configured `http:host`/`http:port`
  (default `127.0.0.1:18080`, CTN-015, REQ-130, REQ-131), refreshes the
  system metrics once per second (REQ-075), hands every accepted connection
  to a detached `THR:PROC:main#connection` thread serving both the embedded
  PWA assets and delegated `/api/*` REST routes until the stop token is set,
  and exits so the main thread joins it; connection threads still serving at
  the stop end with the process. The lifecycle signal set stays blocked on
  this thread and is inherited by every connection thread (DES-116); a
  stalled peer never delays the tick nor the stop poll (REQ-075, DES-114). A
  bind failure is fatal: the slot is marked `failed` and the process-directed
  `SIGUSR2` requests the hard restart.
- Internal Call-Trace Tree (internal functions only, call order):
  - `supervise_runner(runner, context)`: thread body; publishes the slot state around the runner call [`src/eastronsdmmonitor/service/supervisor.rs`]
    - `ServiceBoard::set_state(slot, Running, "")`: slot reported running [`src/eastronsdmmonitor/service/supervisor.rs`]
    - `WebApp::run(context)`: unified HTTP/REST server loop of the status application [`src/eastronsdmmonitor/service/web_app.rs`]
      - `config::listen_endpoint(schema, "http")`: reads effective `(host, port)` from `context.configuration` [`src/eastronsdmmonitor/config.rs`]
      - `config::format_endpoint(host, port)`: formats endpoint for bind failure diagnostics [`src/eastronsdmmonitor/config.rs`]
      - external boundary: `std::net::TcpListener::bind` on configured `(host, port)` (default `127.0.0.1:18080`)
      - `RestHandler::new(board, configuration, metrics, logger, pid)`: constructs shared REST handler delegated for `/api/*` [`src/eastronsdmmonitor/service/rest_api.rs`]
      - `http::serve(listener, handler, hooks)`: accept loop with one-second tick polling the stop token every 100 ms [`src/eastronsdmmonitor/service/http.rs`]
        - `StopToken::is_stopped()`: cooperative stop check at every poll [`src/eastronsdmmonitor/service/supervisor.rs`]
        - `ServiceBoard::record_request(slot)`: one served connection counted (`on_request` hook) [`src/eastronsdmmonitor/service/supervisor.rs`]
        - `SystemSampler::refresh()` (`on_tick` hook): `/proc/stat`, `/proc/loadavg`, `/proc/meminfo` sample [`src/eastronsdmmonitor/service/system_metrics.rs`]
          - `read_cpu_times()` [`src/eastronsdmmonitor/service/system_metrics.rs`]
          - `read_load_average()` [`src/eastronsdmmonitor/service/system_metrics.rs`]
          - `read_memory()` [`src/eastronsdmmonitor/service/system_metrics.rs`]
            - `memory_field(text, name)` [`src/eastronsdmmonitor/service/system_metrics.rs`]
          - `cpu_usage_percent(previous, current)` [`src/eastronsdmmonitor/service/system_metrics.rs`]
          - `cpu_count()` [`src/eastronsdmmonitor/service/system_metrics.rs`]
          - `version_check::now_epoch()` [`src/eastronsdmmonitor/version_check.rs`]
        - `SystemSampler::record_failure(error)`: failed sample recorded without altering the published metrics [`src/eastronsdmmonitor/service/system_metrics.rs`]
        - external boundary: `std::thread::Builder::spawn` starting one detached `THR:PROC:main#connection` thread per accepted connection with the stream and handler reference (the served-request call trace is that unit)
    - on `Ok`: `ServiceBoard::set_state(slot, Stopped, "")` [`src/eastronsdmmonitor/service/supervisor.rs`]
    - on `ServiceError::Failure`: `ServiceBoard::set_state(slot, Failed, text)` and `SyslogLogger::error(message)` [`src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/syslog.rs`]
      - `SyslogLogger::log(level, message)` [`src/eastronsdmmonitor/service/syslog.rs`]
    - on `ServiceError::Fatal`: `ServiceBoard::set_state(slot, Failed, text)`, `SyslogLogger::error(message)`, then `request_hard_restart()` (`libc::kill`, process-directed `SIGUSR2`) [`src/eastronsdmmonitor/service/supervisor.rs`]
    - on a runner panic: `UnreportedExit::drop()` marks the slot `failed` and logs [`src/eastronsdmmonitor/service/supervisor.rs`]
      - `ServiceBoard::set_state(slot, Failed, "runner panicked")` [`src/eastronsdmmonitor/service/supervisor.rs`]
      - `SyslogLogger::error(message)` [`src/eastronsdmmonitor/service/syslog.rs`]
- External Boundaries: TCP listener on configured `http:host`/`http:port`
  (default `127.0.0.1:18080`), `read`/`write` timeouts of each connection,
  embedded assets compiled with `include_str!` / `include_bytes!`, kernel
  files `/proc/stat`, `/proc/loadavg`, `/proc/meminfo`,
  `std::thread::available_parallelism`.

### THR:PROC:main#connection

- Entrypoint(s): closure spawned by `http::serve`
  (`src/eastronsdmmonitor/service/http.rs`) for every connection accepted by
  the `http-server` runner thread, named `eastronsdmmonitor/connection`,
  running `handle_connection` with the accepted stream and shared `WebHandler`.
- Lifecycle/trigger: starts at every accepted connection; reads the request
  head under the total deadline `CONNECTION_TIMEOUT` (a peer dripping bytes
  cannot hold the thread longer), routes it, writes the response, and ends
  when the connection is closed; the thread is detached, inherits the
  blocked lifecycle signal mask of its runner thread (DES-116), and is
  terminated by the process exit when still serving at a stop.
- Internal Call-Trace Tree (internal functions only, call order):
  - `http::handle_connection(stream, handler)`: thread body of one served connection [`src/eastronsdmmonitor/service/http.rs`]
    - external boundaries: response write timeout `CONNECTION_TIMEOUT`, stream reads bounded by the remaining head/body deadline, graceful `Shutdown::Write`
    - `http::read_request_head(stream, reader, deadline)`: bounded read of the request head until the blank line, the deadline, or `MAX_REQUEST_HEAD_BYTES` [`src/eastronsdmmonitor/service/http.rs`]
    - `http::parse_request(head)`: strict request line and header parsing [`src/eastronsdmmonitor/service/http.rs`]
    - `http::read_request_body(stream, reader, request, deadline)`: bounded read of `Content-Length` body up to `MAX_REQUEST_BODY_BYTES`, yielding `413` on oversize and `400` on invalid length or unsupported `Transfer-Encoding` [`src/eastronsdmmonitor/service/http.rs`]
    - `http::route(request, handler)`: `GET`/`HEAD`/`POST`/`DELETE` to the handler, `OPTIONS` -> `204`, other methods -> `405` [`src/eastronsdmmonitor/service/http.rs`]
      - `WebHandler::handle(request)`: delegates `/api/*` directly to `RestHandler::handle`; serves `/`, `/index.html`, `/styles.css`, `/app.js`, `/sw.js` (with `Service-Worker-Allowed: /`), `/manifest.webmanifest`, `/favicon.ico`, `/apple-touch-icon.png`, `/apple-touch-icon-precomposed.png`, and `/icons/*` with accurate MIME types and cache policies; returns `404` or `405` otherwise [`src/eastronsdmmonitor/service/web_app.rs`]
        - `Response::ok(content_type, body)` and `Response::with_cache_control(cache_control)` [`src/eastronsdmmonitor/service/http.rs`]
        - `Response::method_not_allowed_with(allow)` and `Response::not_found()` [`src/eastronsdmmonitor/service/http.rs`]
        - `RestHandler::handle(request)`: routes `/api/status`, `/api/history`, `/api/push/vapid-public-key`, `/api/push/subscribe`, `/api/push/unsubscribe`, and `/api/push/test` with per-route `405` `Allow` headers [`src/eastronsdmmonitor/service/rest_api.rs`]
        - `RestHandler::status_document()`: `application`, `threads`, `time`, `system` [`src/eastronsdmmonitor/service/rest_api.rs`]
          - `RestHandler::application_document()`: name, version, pid, phase, start, uptime, counters, secret-redacted effective configuration, cached meter view with optional labels (`ServiceBoard::meters`), sliding-window peak power (`RestHandler::peak_power_document`), live alerting snapshot including redacted `web_push` telemetry (`WebPushManager::status_json`), and live `auto_update` status (`ServiceBoard::auto_update`) [`src/eastronsdmmonitor/service/rest_api.rs`, `src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/web_push.rs`]
            - `RestHandler::peak_power_document(now)`: computes sliding-window combined active power peak under a read lock on `ServiceBoard::history` over `[now - window_seconds, now]` [`src/eastronsdmmonitor/service/rest_api.rs`]
              - `RestHandler::configured_peak_settings()`: reads `capture:peak-hold-seconds` and `capture:poll-seconds` with schema defaults [`src/eastronsdmmonitor/service/rest_api.rs`]
              - `History::peak_active_power(from, to, meters, poll_seconds)`: aligns multi-meter sweeps before summing and returns `(peak_watts, peak_epoch)` rounded to two decimals [`src/eastronsdmmonitor/service/history.rs`]
            - `config::redact_sensitive_config(schema)`: masks non-empty Pushover credentials before REST exposure [`src/eastronsdmmonitor/config.rs`]
            - `ServiceBoard::phase()` [`src/eastronsdmmonitor/service/supervisor.rs`]
            - `version_check::now_epoch()` [`src/eastronsdmmonitor/version_check.rs`]
            - `version_check::human_timestamp(epoch)` [`src/eastronsdmmonitor/version_check.rs`]
              - `version_check::civil_from_days(days)` [`src/eastronsdmmonitor/version_check.rs`]
            - `ServiceBoard::reloads()` [`src/eastronsdmmonitor/service/supervisor.rs`]
            - `ServiceBoard::soft_restarts()` [`src/eastronsdmmonitor/service/supervisor.rs`]
          - `RestHandler::threads_document()`: one entry per registry slot [`src/eastronsdmmonitor/service/rest_api.rs`]
            - `ServiceBoard::snapshot()` [`src/eastronsdmmonitor/service/supervisor.rs`]
            - `version_check::human_timestamp(epoch)` [`src/eastronsdmmonitor/version_check.rs`]
              - `version_check::civil_from_days(days)` [`src/eastronsdmmonitor/version_check.rs`]
          - `RestHandler::time_document()` [`src/eastronsdmmonitor/service/rest_api.rs`]
            - `version_check::now_epoch()` [`src/eastronsdmmonitor/version_check.rs`]
            - `version_check::human_timestamp(epoch)` [`src/eastronsdmmonitor/version_check.rs`]
              - `version_check::civil_from_days(days)` [`src/eastronsdmmonitor/version_check.rs`]
          - `RestHandler::system_document()`: latest CPU, load, and memory sample or `null` [`src/eastronsdmmonitor/service/rest_api.rs`]
            - `SystemSampler::metrics()` [`src/eastronsdmmonitor/service/system_metrics.rs`]
            - `SystemSampler::last_error()` [`src/eastronsdmmonitor/service/system_metrics.rs`]
            - `version_check::human_timestamp(epoch)` [`src/eastronsdmmonitor/version_check.rs`]
              - `version_check::civil_from_days(days)` [`src/eastronsdmmonitor/version_check.rs`]
        - `RestHandler::handle_history(request)`: validates `from`/`to`/`bucket` (`auto`, integer seconds `>= 10`, or `month`) query params into `BucketRequest` and queries shared `ServiceBoard::history` under a read lock with configured meter labels [`src/eastronsdmmonitor/service/rest_api.rs`]
          - `RestHandler::configured_meters()`: decodes `capture:devices` with optional labels via `config::parse_meters_with_labels` [`src/eastronsdmmonitor/service/rest_api.rs`, `src/eastronsdmmonitor/config.rs`]
          - `History::query_consumption_with_bucket(from, to, bucket_request, meters)`: selects fixed-second buckets (fitting unaligned 6h/60s windows within `MAX_HISTORY_BUCKETS`) or UTC calendar-month buckets (`bucket_unit: "seconds" | "month"`), propagates per-meter labels, and aggregates energy counter deltas with cross-boundary active-power integration fallback [`src/eastronsdmmonitor/service/history.rs`]
            - `History::available_range()`, `History::select_bucket_seconds(from, to, requested)`, `build_month_buckets(from, to)`, `month_start_epoch(month_idx)`, `days_from_civil(year, month, day)`, and `BucketAcc::finalize(bucket_seconds)` [`src/eastronsdmmonitor/service/history.rs`]
        - `RestHandler::handle_push_subscribe(request)` / `handle_push_unsubscribe(request)` / `handle_push_test(request)`: the test route ignores the request body and fans the test notification out to Web Push and Pushover (REQ-152, REQ-153) [`src/eastronsdmmonitor/service/rest_api.rs`]
          - `PushoverCredentials::from_schema(schema)`: decodes `alerting:pushover-token`, `pushover-user`, and `pushover-priority` from the effective configuration [`src/eastronsdmmonitor/service/pushover.rs`]
          - `format_test_notification(credentials)`: builds the `<UTC timestamp> *** Test Notification ***` Pushover payload [`src/eastronsdmmonitor/service/pushover.rs`]
          - `RestHandler::dispatch_test_pushover(credentials)`: delivers the Pushover test notification through `ServiceBoard::pushover`, or reports `configured: false` when a credential is empty [`src/eastronsdmmonitor/service/rest_api.rs`]
            - `HttpPushoverSender::send(message)` [`src/eastronsdmmonitor/service/pushover.rs`] -> see `HttpPushoverSender::send(message)`
          - `WebPushManager::subscribe(...)` / `unsubscribe(...)` / `send_test(proxy_host)`: validates HTTPS subscriptions, atomically persists `webpush.json` (`0600`), signs RFC 8292 ES256 VAPID JWT, encrypts RFC 8291 `aes128gcm` body, broadcasts the test notification to every subscriber, prunes `404`/`410` [`src/eastronsdmmonitor/service/web_push.rs`]
        - `Response::json(value)` / `Response::json_with_status(status, reason, value)` [`src/eastronsdmmonitor/service/http.rs`]
          - `config::json_document(value)`: compact JSON serialization [`src/eastronsdmmonitor/config.rs`]
            - `config::write_json(value, text)` [`src/eastronsdmmonitor/config.rs`]
        - `Response::not_found()` / `Response::method_not_allowed_with(allow)` [`src/eastronsdmmonitor/service/http.rs`]
      - `Response::options()` [`src/eastronsdmmonitor/service/http.rs`]
      - `Response::method_not_allowed()` [`src/eastronsdmmonitor/service/http.rs`]
    - `Response::bad_request()` / `Response::payload_too_large()`: malformed head/body or oversize body [`src/eastronsdmmonitor/service/http.rs`]
    - `http::write_response(stream, response, include_body)`: status line, per-response headers, body, close [`src/eastronsdmmonitor/service/http.rs`]
- External Boundaries: the accepted `TcpStream` with read timeouts following
  the head deadline and a write timeout of `CONNECTION_TIMEOUT`.

### THR:PROC:main#data-capture-monitoring

- Entrypoint(s): thread body spawned by `Supervisor::start` for the
  `data-capture-monitoring` slot (`src/eastronsdmmonitor/service/supervisor.rs`),
  named `eastronsdmmonitor/data-capture-monitoring`, running
  `supervise_runner` with the `Capture` runner.
- Lifecycle/trigger: starts at every `Supervisor::start_all` (service start
  and `SIGUSR1` soft restart); resolves `capture:data-dir` (defaulting to
  `$HOME/.cache/eastronsdmmonitor`), restores committed history shards,
  applies the `capture:retention-months` window (default 12 UTC calendar months)
  and immediately checkpoints any purged or zero-byte expired shards on disk,
  publishes the latest known sample per configured meter and combined active
  power before the first acquisition, then loops: re-read effective capture
  settings (committing and switching history directories on `data-dir` hot
  reload, and immediately checkpointing disk purges whenever retention expiry
  modifies or empties shards on reload), sweep every configured device in order
  through the shared per-endpoint `ModbusBus` (sharing the persistent TCP
  session with `THR:PROC:main#alerting` when behind one RS-485 gateway),
  publish the JSON view and combined active power on the shared board, and
  checkpoint dirty shards when `capture:save-seconds` elapses (resetting the
  save timer after every completed or failed save attempt). The loop sleeps
  100 ms between iterations; the stop is cooperative and commits remaining
  shards once more.
- Internal Call-Trace Tree (internal functions only, call order):
  - `supervise_runner(runner, context)`: thread body; publishes the slot state around the runner call [`src/eastronsdmmonitor/service/supervisor.rs`]
    - `ServiceBoard::set_state(slot, Running, "")`: slot reported running [`src/eastronsdmmonitor/service/supervisor.rs`]
    - `Capture::run(context)`: restore, expire, poll, publish, and checkpoint until the stop token is set [`src/eastronsdmmonitor/service/capture.rs`]
      - external boundaries: `$HOME` lookup, history directory I/O, thread sleep between ticks
      - `resolve_home_dir()`: `$HOME` lookup with account-home fallback [`src/eastronsdmmonitor/service/capture.rs`]
      - `Settings::load(context, home)`: decode capture settings and alarm endpoint under the `RwLock` handle [`src/eastronsdmmonitor/service/capture.rs`]
        - `config::parse_meters_with_labels(text)`: ordered endpoint, unit, and optional label entries [`src/eastronsdmmonitor/config.rs`]
        - `config::validate_data_dir(text)` and `config::resolve_data_dir(home, raw)` [`src/eastronsdmmonitor/config.rs`]
        - `config::parse_device(text)`: alarm gateway endpoint retained on the shared bus [`src/eastronsdmmonitor/config.rs`]
      - `History::load(dir, stop)`: restore committed day shards [`src/eastronsdmmonitor/service/history.rs`]
      - `purge_expired_on_disk(context, data_dir, months, "startup")`: expires readings via `cutoff(now, months)` and `History::expire(cutoff)` (`ExpireStats`, marking expired and zero-byte expired shards dirty) and immediately flushes via `checkpoint_shared` when any shard changed [`src/eastronsdmmonitor/service/capture.rs`, `src/eastronsdmmonitor/service/history.rs`]
        - `version_check::now_epoch()` [`src/eastronsdmmonitor/version_check.rs`]
        - `cutoff(now, months)` and `History::expire(cutoff)` [`src/eastronsdmmonitor/service/history.rs`]
        - `checkpoint_shared(shared_history, dir, stop)` [`src/eastronsdmmonitor/service/capture.rs`]
      - `publish(context, devices, history, errors)`: latest sample per device, additive totals, unit labels, and `ServiceBoard::set_total_active_power` [`src/eastronsdmmonitor/service/capture.rs`, `src/eastronsdmmonitor/service/supervisor.rs`]
        - `History::latest(device)` [`src/eastronsdmmonitor/service/history.rs`]
      - loop, every iteration:
        - `Settings::load(context, home)`: on change, commits/reloads history if `data-dir` changed, calls `ModbusBus::retain_endpoints(active_endpoints)`, drops removed errors, resets schedule, and calls `purge_expired_on_disk(context, data_dir, months, "reload")` to purge newly expired shards immediately on disk [`src/eastronsdmmonitor/service/capture.rs`, `src/eastronsdmmonitor/service/bus.rs`, `src/eastronsdmmonitor/service/history.rs`]
        - `StopToken::is_stopped()` [`src/eastronsdmmonitor/service/supervisor.rs`]
        - `ServiceBoard::record_request(DataCaptureMonitoring)` [`src/eastronsdmmonitor/service/supervisor.rs`]
        - `acquire(device, bus, stop, logger)`: one sweep per configured device over `ModbusBus::read_metric_with_stop`, preserving already-acquired metrics across bounded FC04 retries [`src/eastronsdmmonitor/service/capture.rs`]
          - `StopToken::is_stopped()` [`src/eastronsdmmonitor/service/supervisor.rs`]
          - `ModbusBus::read_metric_with_stop(endpoint, unit, register, stop, logger)`: bounded single stop-aware retry (`FC04_MAX_ATTEMPTS = 2`) after disconnect and `RETRY_SETTLE_DELAY` pause on transient FC04 transport/framing failures [`src/eastronsdmmonitor/service/bus.rs`]
            - `ModbusBus::read_metric_once(endpoint, unit, register, logger)`: per-endpoint mutex, turn-around delay, lazy persistent TCP connect, FC04 transaction, disconnect on error (keeping session open on `0x84` exception or `NaN`) [`src/eastronsdmmonitor/service/bus.rs`]
              - `EndpointSession::wait_turnaround()`, `EndpointSession::ensure_connected(endpoint, logger)`, and `EndpointSession::disconnect()` [`src/eastronsdmmonitor/service/bus.rs`]
              - `meter::read_metric(stream, unit, register)`: RTU FC04 request, reply validation, binary32 decode [`src/eastronsdmmonitor/service/meter.rs`]
                - `meter::crc(bytes)` and `meter::receive(stream, target, deadline)` [`src/eastronsdmmonitor/service/meter.rs`]
            - `wait_retry_settle(stop)`: stop-responsive RS-485 settle pause (`RETRY_SETTLE_DELAY`) before reconnecting for retry [`src/eastronsdmmonitor/service/bus.rs`]
        - `History::insert(device, sample)` under a brief write lock on `ServiceBoard::history` [`src/eastronsdmmonitor/service/history.rs`]
        - `publish_shared(context, devices, errors)` [`src/eastronsdmmonitor/service/capture.rs`]
        - `checkpoint_shared(shared_history, dir, stop)`: snapshots dirty shards under a brief read lock, writes/fsyncs lock-free via `write_dirty_snapshots`, then marks committed snapshots clean via `History::mark_snapshots_clean` [`src/eastronsdmmonitor/service/capture.rs`, `src/eastronsdmmonitor/service/history.rs`]
      - `checkpoint_shared(shared_history, dir, &StopToken::new())`: final lock-free checkpoint after the loop [`src/eastronsdmmonitor/service/capture.rs`]
    - `ServiceBoard::set_state(slot, Stopped or Failed, detail)` and `UnreportedExit::drop()` [`src/eastronsdmmonitor/service/supervisor.rs`]
- External Boundaries: outbound persistent TCP sessions owned by `ModbusBus`
  (byte-transparent RTU framing), history files under configured `capture:data-dir`
  (default `$HOME/.cache/eastronsdmmonitor`), wall clock, shared board and configuration locks.

### THR:PROC:main#alerting

- Entrypoint(s): thread body spawned by `Supervisor::start` for the
  `alerting` slot (`src/eastronsdmmonitor/service/supervisor.rs`), named
  `eastronsdmmonitor/alerting`, running `supervise_runner` with the
  `Alerting` runner.
- Lifecycle/trigger: starts at every `Supervisor::start_all` (service start
  and `SIGUSR1` soft restart); loads effective `alerting` settings,
  publishes initial state on `ServiceBoard::alerting`, then loops every
  100 ms: detects configuration changes live, evaluates combined active
  power from `ServiceBoard::total_active_power` every `check-seconds`
  against both the rapid-trip curve (`threshold-watts`, default `3600` W;
  `normal`, `arming`, `armed`, `disarming`) and the prolonged-tolerance
  curve (`prolonged-threshold-watts`, default `3267` W; `prolonged-minutes`,
  default `144`; `prolonged-hysteresis-seconds`, default `60` s; `normal`,
  `arming`, `counting`, `disarming_counting`, `armed`, `disarming`),
  energizes/de-energizes the configured RS-485 physical alarm coil (`0x05`)
  through the shared `ModbusBus` using OR logic across active rapid-trip and
  expired prolonged alarms (never solely during prolonged counting),
  delivers curve-specific Pushover and Web Push notifications on rapid-trip
  activation/recovery and prolonged-tolerance start/expiry/recovery, and
  refreshes `ServiceBoard::alerting` at least once per second for live UI
  hysteresis and prolonged-countdown progress.
- Internal Call-Trace Tree (internal functions only, call order):
  - `supervise_runner(runner, context)`: thread body [`src/eastronsdmmonitor/service/supervisor.rs`]
    - `ServiceBoard::set_state(slot, Running, "")` [`src/eastronsdmmonitor/service/supervisor.rs`]
    - `Alerting::run(context)`: monitor power, drive rapid-trip and prolonged-tolerance FSMs, Pushover, Web Push, and RS-485 physical alarm until stopped [`src/eastronsdmmonitor/service/alerting.rs`]
      - `AlertSettings::load(context)`: decode `alerting` configuration under `RwLock` [`src/eastronsdmmonitor/service/alerting.rs`]
        - `config::parse_device(raw)` [`src/eastronsdmmonitor/config.rs`]
      - `AlertStateMachine::new()` and `ProlongedStateMachine::new()`: initialize both FSMs in `Normal` [`src/eastronsdmmonitor/service/alerting.rs`]
      - `publish(context, settings, fsm, prolonged_fsm, telemetry, now_epoch)`: write `ServiceBoard::alerting` JSON snapshot and update `ServiceBoard::set_alert_phase(fsm.phase())` and `ServiceBoard::set_prolonged_phase(prolonged_fsm.phase())` [`src/eastronsdmmonitor/service/alerting.rs`, `src/eastronsdmmonitor/service/supervisor.rs`]
        - `AlertStateMachine::hysteresis_elapsed(now_epoch)`, `AlertStateMachine::hysteresis_remaining(total, now_epoch)`, `AlertStateMachine::armed_duration(now_epoch)` [`src/eastronsdmmonitor/service/alerting.rs`]
        - `ProlongedStateMachine::hysteresis_elapsed(now_epoch)`, `ProlongedStateMachine::hysteresis_remaining(total, now_epoch)`, `ProlongedStateMachine::counting_elapsed(now_epoch)`, `ProlongedStateMachine::counting_remaining(total, now_epoch)`, `ProlongedStateMachine::armed_duration(now_epoch)` [`src/eastronsdmmonitor/service/alerting.rs`]
        - `version_check::human_timestamp(epoch)` [`src/eastronsdmmonitor/version_check.rs`]
      - loop, every tick:
        - `AlertSettings::load(context)`: live reconfiguration check [`src/eastronsdmmonitor/service/alerting.rs`]
        - `ServiceBoard::total_active_power()`: read latest combined active power (W) [`src/eastronsdmmonitor/service/supervisor.rs`]
        - `AlertStateMachine::evaluate(power, threshold, hysteresis, now_epoch)`: advance rapid-trip four-state hysteresis FSM [`src/eastronsdmmonitor/service/alerting.rs`]
        - `ProlongedStateMachine::evaluate(power, prolonged_threshold, prolonged_seconds, prolonged_hysteresis, now_epoch)`: advance prolonged-tolerance six-state FSM [`src/eastronsdmmonitor/service/alerting.rs`]
        - `ServiceBoard::record_request(Alerting)` [`src/eastronsdmmonitor/service/supervisor.rs`]
        - `Alerting::sync_physical_alarm(bus, settings, desired_active, telemetry, logger)` [`src/eastronsdmmonitor/service/alerting.rs`]
          - `activate_relay(bus, target, logger)` / `deactivate_relay_with_retry(bus, target, logger)` [`src/eastronsdmmonitor/service/alerting.rs`]
            - `ModbusBus::write_single_coil(endpoint, unit, coil, active, logger)`: shared single-TCP-connection FC05 transaction [`src/eastronsdmmonitor/service/bus.rs`]
              - `EndpointSession::wait_turnaround()`, `EndpointSession::ensure_connected(endpoint, logger)` [`src/eastronsdmmonitor/service/bus.rs`]
              - `meter::write_single_coil(stream, unit, coil, active)`: RTU FC05 frame, echo & CRC16 validation [`src/eastronsdmmonitor/service/meter.rs`]
                - `meter::crc(bytes)` and `meter::receive(stream, target, deadline)` [`src/eastronsdmmonitor/service/meter.rs`]
        - `Alerting::dispatch_pushover(settings, transition, tick_tracker, logger)` and `Alerting::dispatch_prolonged_pushover(settings, prolonged_transition, tick_tracker, logger)` [`src/eastronsdmmonitor/service/alerting.rs`]
          - `format_notification(transition, threshold, token, user, priority)` and `format_prolonged_notification(transition, threshold, minutes, token, user, priority)` [`src/eastronsdmmonitor/service/alerting.rs`]
          - `HttpPushoverSender::send(payload)` [`src/eastronsdmmonitor/service/pushover.rs`]
            - `build_form_fields(payload)` [`src/eastronsdmmonitor/service/pushover.rs`]
          - `PushoverTickTracker::record(event, epoch, outcome)` and `PushoverTickTracker::apply(telemetry)`: accumulate same-tick Pushover outcomes so a later same-tick success never masks an earlier error [`src/eastronsdmmonitor/service/alerting.rs`]
        - `WebPushManager::send_alert(transition, threshold_watts, alarm_active, logger)` and `WebPushManager::send_prolonged_alert(transition, threshold_watts, prolonged_minutes, alarm_active, logger)`: dispatches RFC 8291/8292 Web Push to every registered subscriber independently of Pushover with aggregate dual-curve `badge_count` and prunes `404`/`410` subscriptions [`src/eastronsdmmonitor/service/web_push.rs`]
          - `format_alert_payload_with_alarm_state(transition, threshold_watts, alarm_active)` and `format_prolonged_payload_with_alarm_state(transition, threshold_watts, prolonged_minutes, alarm_active)` [`src/eastronsdmmonitor/service/web_push.rs`]
          - `WebPushManager::dispatch_payload(payload, urgency)` -> `sign_vapid_jwt`, `encrypt_aes128gcm`, `HttpWebPushSender::send` [`src/eastronsdmmonitor/service/web_push.rs`]
        - `WebPushManager::reconcile_batch_telemetry(reports)`: reconciles redacted Web Push `last_outcome` and `last_error` across multiple same-tick dispatches [`src/eastronsdmmonitor/service/web_push.rs`]
        - `publish(context, settings, fsm, prolonged_fsm, telemetry, now_epoch)` [`src/eastronsdmmonitor/service/alerting.rs`]
        - `sleep_tick(stop)` [`src/eastronsdmmonitor/service/alerting.rs`]
      - on stop while energized: `deactivate_relay_with_retry(bus, target, logger)` and final `publish` [`src/eastronsdmmonitor/service/alerting.rs`]
    - `ServiceBoard::set_state(slot, Stopped or Failed, detail)` and `UnreportedExit::drop()` [`src/eastronsdmmonitor/service/supervisor.rs`]
- External Boundaries: shared `ModbusBus` TCP session to the RS-485 alarm gateway,
  blocking HTTPS POST to `https://api.pushover.net/1/messages.json` (`ureq`),
  wall clock, syslog, shared board and configuration locks.

### THR:PROC:main#auto-update

- Entrypoint(s): thread body spawned by `Supervisor::start` for the
  `auto-update` slot (`src/eastronsdmmonitor/service/supervisor.rs`), named
  `eastronsdmmonitor/auto-update`, running `supervise_runner` with the
  `AutoUpdate` runner.
- Lifecycle/trigger: starts at every `Supervisor::start_all` (service start
  and `SIGUSR1` soft restart); waits for `ProcessPhase::Running`, reads and
  removes any `$HOME/.cache/eastronsdmmonitor/pending_update.json` marker and
  dispatches post-restart Pushover (when configured) and Web Push confirmations
  (pruning `404`/`410` subscriptions and preserving REQ-119 redaction) (REQ-143); then
  loops every 200 ms observing `context.stop` (DES-114) and hot-reloading
  `auto_update` settings on `SIGHUP` (REQ-134). When enabled, checks crates.io
  every `check-seconds` (default 300 s), defers while `ServiceBoard::is_update_deferred()`
  is true (rapid-trip or prolonged-tolerance phase not `Normal`, including counting)
  (DES-137, REQ-141), verifies executable directory write
  permissions before downloading (REQ-137), downloads `SHA256SUMS` and the
  `EASTRON_TARGET_TRIPLE` release tarball over allowlisted HTTPS (REQ-136),
  verifies SHA-256 via `ring` and extracts executables in pure safe Rust using
  `flate2` and `tar` (DES-136, REQ-138), runs `--help` and `--print`
  smoke-tests (REQ-139), atomically replaces `current_exe()` and any writable
  sibling `sdm`, writes `pending_update.json` atomically, and triggers either
  systemd hard restart (`INVOCATION_ID` present) or safe `CommandExt::exec`
  re-invocation on the main thread after clean shutdown (REQ-142).
- Internal Call-Trace Tree (internal functions only, call order):
  - `supervise_runner(runner, context)`: thread body [`src/eastronsdmmonitor/service/supervisor.rs`]
    - `ServiceBoard::set_state(slot, Running, "")` [`src/eastronsdmmonitor/service/supervisor.rs`]
    - `AutoUpdate::run(context)`: post-restart marker verification and periodic live self-update loop [`src/eastronsdmmonitor/service/auto_update.rs`]
      - `AutoUpdateSettings::load(context)`: decode `auto_update` and Pushover credentials under `RwLock` [`src/eastronsdmmonitor/service/auto_update.rs`]
      - `AutoUpdate::handle_post_restart_marker(context, settings, home, telemetry)`: verify/remove `pending_update.json` and dispatch post-restart Pushover (if configured) and Web Push confirmations [`src/eastronsdmmonitor/service/auto_update.rs`]
        - `pending_update_path(home)` and `take_pending_update_marker(path)` [`src/eastronsdmmonitor/service/auto_update.rs`]
        - `HttpPushoverSender::send(message)` [`src/eastronsdmmonitor/service/pushover.rs`]
        - `WebPushManager::send_update_notification(from_version, to_version, target, restart_mode, logger)`: dispatches RFC 8291/8292 Web Push update notification (`eastronsdm-update` / `updated`, urgency `normal`) independently of Pushover and prunes `404`/`410` subscriptions [`src/eastronsdmmonitor/service/web_push.rs`]
          - `format_update_payload(from_version, to_version, target, restart_mode, at_epoch)` [`src/eastronsdmmonitor/service/web_push.rs`]
          - `WebPushManager::dispatch_payload(payload, urgency)` -> `sign_vapid_jwt`, `encrypt_aes128gcm`, `HttpWebPushSender::send` [`src/eastronsdmmonitor/service/web_push.rs`]
      - `AutoUpdate::perform_update_cycle(context, settings, home, restart_mode, telemetry)`: discovery, permission check, download, SHA-256 check, safe extraction, smoke-test, atomic install, marker write, and restart trigger [`src/eastronsdmmonitor/service/auto_update.rs`]
        - `HttpUpdateTransport::fetch_text(url, max_bytes, timeout)` / `fetch_bytes(...)`: allowlisted HTTPS GET with manual redirect validation [`src/eastronsdmmonitor/service/auto_update.rs`]
          - `validate_https_url(url)` [`src/eastronsdmmonitor/service/auto_update.rs`]
        - `version_check::extract_crates_version(body)` and `version_check::parse_version(text)` [`src/eastronsdmmonitor/version_check.rs`]
        - `ServiceBoard::alert_phase()`: defer restart when not `AlertPhase::Normal` [`src/eastronsdmmonitor/service/supervisor.rs`]
        - `check_dir_writable(exe_dir)`: pre-download write probe [`src/eastronsdmmonitor/service/auto_update.rs`]
        - `release_asset_urls(version, triple)`, `parse_sha256sums(text, name)`, `verify_sha256(bytes, hex)` [`src/eastronsdmmonitor/service/auto_update.rs`]
        - `extract_bundle_binaries(bytes, bundle, dest_dir)`: pure-Rust `flate2` + `tar` extraction (`0755` + `fsync`) [`src/eastronsdmmonitor/service/auto_update.rs`]
        - `smoke_test_binary(staged, expected_version, real_home)`: offline `--help` + real-config `--print` probes [`src/eastronsdmmonitor/service/auto_update.rs`]
        - `install_staged_binaries(staged, current_exe, logger)`: atomic `rename(2)` of main binary and writable sibling `sdm` [`src/eastronsdmmonitor/service/auto_update.rs`]
        - `write_pending_update_marker(path, marker)`: atomic marker persistence [`src/eastronsdmmonitor/service/auto_update.rs`]
        - `production_restart(board, mode)`: sets `ServiceBoard::request_exec_restart()` when outside systemd and calls `request_hard_restart()` (`SIGUSR2`) [`src/eastronsdmmonitor/service/auto_update.rs`, `src/eastronsdmmonitor/service/supervisor.rs`]
      - `publish_telemetry(board, settings, telemetry, version, triple, mode)`: update `ServiceBoard::auto_update` [`src/eastronsdmmonitor/service/auto_update.rs`]
    - `ServiceBoard::set_state(slot, Stopped or Failed, detail)` and `UnreportedExit::drop()` [`src/eastronsdmmonitor/service/supervisor.rs`]
- External Boundaries: allowlisted HTTPS endpoints (`crates.io`, `github.com`,
  `objects.githubusercontent.com`, `release-assets.githubusercontent.com`),
  blocking HTTPS POST to `https://api.pushover.net/1/messages.json` and browser
  Push Services (APNs / FCM / Mozilla), `$HOME/.config/eastronsdmmonitor/webpush.json`
  (on `404`/`410` pruning), executable directory filesystem (`rename`, `chmod`,
  `fsync`), staged binary smoke-test subprocesses,
  `$HOME/.cache/eastronsdmmonitor/pending_update.json`, `INVOCATION_ID`
  environment variable, `CommandExt::exec` on `PROC:main` after clean shutdown
  outside systemd.

### THR:PROC:main#join-waiter

- Entrypoint(s): closure spawned by `JoinWaiter::start`
  (`src/eastronsdmmonitor/service/supervisor.rs`) once per stopped running
  slot at every `Supervisor::stop_slots` / `Supervisor::stop_all`.
- Lifecycle/trigger: joins the runner thread and signals the main thread
  through a channel; the main thread waits with the shared grace deadline
  and, for a runner still alive at the deadline, without any bound, so
  every runner thread is joined before `stop_all` returns (REQ-056) and the
  waiter always completes.
- Internal Call-Trace Tree: none (closure body: `JoinHandle::join`,
  `Sender::send`; both external boundaries).
- External Boundaries: `std::thread::JoinHandle::join`, `std::sync::mpsc`.

### PROC:systemctl-install

- Entrypoint(s): `scripts/systemctl_install.sh [binary path]`, executed by
  the user (no `src/` code).
- Lifecycle/trigger: validates `systemctl` and the user manager, resolves
  the binary (argument, `PATH`, `$HOME/.cargo/bin`), renders
  `scripts/eastronsdmmonitor.service` into `$HOME/.config/systemd/user/`,
  then runs `systemctl --user daemon-reload`, `enable`, `restart`,
  `is-active`, and `status`; prints the linger hint and the lifecycle
  commands.
- Internal Call-Trace Tree: none under `src/`.
- External Boundaries: `systemctl --user`, `loginctl`, `readlink`, `install`,
  `mktemp`, the user unit directory.

### PROC:systemctl-uninstall

- Entrypoint(s): `scripts/systemctl_uninstall.sh`, executed by the user
  (no `src/` code).
- Lifecycle/trigger: validates `systemctl` and the user manager, then
  `systemctl --user stop` when active, `disable` when enabled, unit file
  removal, `daemon-reload`, `reset-failed` when failed; an absent unit is
  a no-op.
- Internal Call-Trace Tree: none under `src/`.
- External Boundaries: `systemctl --user`, the user unit directory.

### PROC:cargo-manage

- Entrypoint(s): external `cargo` executable addressed through
  `SystemRuntime::run_command`; argv `cargo install eastronsdmmonitor`
  (REQ-003), argv `cargo install eastronsdmmonitor --force` (REQ-035),
  argv `cargo install --git https://github.com/Ogekuri/EastronSDMMonitor
  --branch develop` (REQ-032, selected by `--dev` or `--develop`, REQ-034),
  argv `cargo install --force --git
  https://github.com/Ogekuri/EastronSDMMonitor --branch develop`
  (REQ-036), or argv `cargo uninstall eastronsdmmonitor` (REQ-005).
- Lifecycle/trigger: spawned by `PROC:main` only when `is_linux()` is true
  and the user passed `--upgrade` or `--uninstall`; standard streams are
  inherited; the process runs to completion and its exit code propagates
  to `PROC:main` as the CLI exit code (a signal-terminated child yields
  `1`; an unspawnable executable yields a stderr diagnostic and `1`).
- Internal Call-Trace Tree: none under `src/` (external toolchain process;
  the argv constants are declared in `src/eastronsdmmonitor/management.rs`
  and the spawn is performed by `SystemRuntime::run_command` in
  `src/eastronsdmmonitor/core.rs`).
- External Boundaries: `cargo` executable lookup on `PATH`, crates.io and
  git registries accessed by cargo, inherited stdio.

## Communication Edges

| # | Direction | Mechanism | Endpoint / Channel | Payload / Data shape | Declaration file path(s) |
| --- | --- | --- | --- | --- | --- |
| 1 | `PROC:main` (binary entries) -> `PROC:main` (dispatch) | direct function call through `std::process::exit` | `eastronsdmmonitor::core::run` | no arguments; the dispatch exit code becomes the process exit status | `src/main.rs`, `src/bin/sdm.rs`, `src/lib.rs`, `src/eastronsdmmonitor/core.rs` |
| 2 | `PROC:main` -> process environment | `std::env::args_os`, `std::env::var_os("HOME")`, `std::env::home_dir` | process arguments and environment | CLI argument vector; `$HOME` path deriving the cache and configuration paths (CTN-008) | `src/eastronsdmmonitor/core.rs` |
| 3 | `PROC:main` -> OS clock | `std::time::SystemTime::now` | system clock | epoch seconds captured once per check (REQ-010) | `src/eastronsdmmonitor/core.rs`, `src/eastronsdmmonitor/version_check.rs` |
| 4 | `PROC:main` -> filesystem (cache) | JSON file read; best-effort write with parent-directory creation | `$HOME/.cache/eastronsdmmonitor/check_version_idle-time.json` | four-field JSON document: `last_check_epoch`, `last_check_human`, `idle_time_epoch`, `idle_time_human` (REQ-010, REQ-011, REQ-046) | `src/eastronsdmmonitor/version_check.rs`, `src/eastronsdmmonitor/config.rs` |
| 5 | `PROC:main` -> crates.io (network) | HTTPS GET through the blocking `ureq` client, 2 s global timeout, `User-Agent` and `Accept: application/json` headers | `https://crates.io/api/v1/crates/eastronsdmmonitor` | JSON object; version read from `crate.max_stable_version` with fallback to `crate.max_version` (REQ-009, REQ-028) | `src/eastronsdmmonitor/version_check.rs`, `src/eastronsdmmonitor/core.rs` |
| 6 | `PROC:main` -> GitHub API (network) | HTTPS GET through the blocking `ureq` client, 2 s global timeout, `User-Agent` and `Accept: application/vnd.github+json` headers | `https://api.github.com/repos/Ogekuri/EastronSDMMonitor/releases/latest` | JSON object with `tag_name`, stripped of its `v` prefix (REQ-029) | `src/eastronsdmmonitor/version_check.rs`, `src/eastronsdmmonitor/core.rs` |
| 7 | `PROC:main` -> filesystem (configuration) | JSON file read (strict and tolerant loaders); atomic write through an exclusive same-directory temporary file, fsync, mode preservation, and rename; raw byte read | `$HOME/.config/eastronsdmmonitor/config.json` | sparse schema JSON object holding only non-default overrides of `version_check` (`disable-version-check`), `http` (`host`, `port`), `capture` (`devices`, `poll-seconds`, `save-seconds`, `retention-months`, `data-dir`), `alerting` (`check-seconds`, `threshold-watts`, `hysteresis-seconds`, `pushover-token`, `pushover-user`, `pushover-priority`, `alarm-device`, `alarm-coil`), `logging` (`debug`, `debug-sections`), and `auto_update` (`enabled`, `check-seconds`, `pushover-priority`); an all-default configuration persists as `{}` (CTN-015, REQ-049 to REQ-052, REQ-098, REQ-103, REQ-106, REQ-111, REQ-130, REQ-134) | `src/eastronsdmmonitor/config.rs`, `src/eastronsdmmonitor/config_render.rs`, `src/eastronsdmmonitor/core.rs` |
| 8 | `PROC:main` -> stdout | locked `std::io::Stdout` writer, optionally with ANSI SGR prefixes (bright green 92, bright red 91) and reset | console stdout | help screen (REQ-001); three-row aligned version report (REQ-027); availability and failure notifications (REQ-012, REQ-014); non-Linux warning plus manual command (REQ-004, REQ-006); one compact JSON document for `--get` (REQ-016); box-drawing trees for `--print` and `--info` (REQ-019, REQ-020); raw file bytes for `--print-raw` (REQ-021) | `src/eastronsdmmonitor/core.rs`, `src/eastronsdmmonitor/management.rs`, `src/eastronsdmmonitor/version_check.rs`, `src/eastronsdmmonitor/colors.rs`, `src/eastronsdmmonitor/config.rs`, `src/eastronsdmmonitor/config_render.rs` |
| 9 | `PROC:main` -> stderr | locked `std::io::Stderr` writer | console stderr | `Error: <diagnostic>` configuration diagnostics with exit status 1 (REQ-023); spawn failure diagnostic; writer failure diagnostic | `src/eastronsdmmonitor/core.rs`, `src/eastronsdmmonitor/management.rs`, `src/eastronsdmmonitor/config.rs`, `src/eastronsdmmonitor/config_render.rs` |
| 10 | `PROC:main` -> `PROC:cargo-manage` | child-process spawn through `std::process::Command::status`, standard streams inherited | `cargo` executable resolved on `PATH` | argv `UPGRADE_COMMAND`, `UPGRADE_FORCE_COMMAND`, `UPGRADE_DEVELOP_COMMAND`, `UPGRADE_DEVELOP_FORCE_COMMAND`, or `UNINSTALL_COMMAND`; child exit code returned to `PROC:main` (REQ-003, REQ-005, REQ-032, REQ-034, REQ-035, REQ-036) | `src/eastronsdmmonitor/management.rs`, `src/eastronsdmmonitor/core.rs` |
| 11 | `PROC:main` -> process termination | `std::process::exit` | operating system process exit | dispatch exit code (`0`, child exit code, or `1`); service-mode exit status `0` (clean stop), `1` (initialization failure), `2` (PID file lock held), `3` (hard restart requested) | `src/main.rs`, `src/bin/sdm.rs`, `src/eastronsdmmonitor/core.rs`, `src/eastronsdmmonitor/service/lifecycle.rs` |
| 12 | systemd user manager -> `PROC:main` | unit `ExecStart=<binary> service`; `ExecReload=/bin/kill -s HUP $MAINPID`; `KillSignal=SIGTERM`; `systemctl --user kill --signal=SIGUSR1|SIGUSR2` | `eastronsdmmonitor.service` installed at `$HOME/.config/systemd/user/` | process start with the `service` subcommand word; `SIGHUP` (reload), `SIGTERM` (stop), `SIGUSR1` (soft restart), `SIGUSR2` (hard restart) | `scripts/eastronsdmmonitor.service`, `src/eastronsdmmonitor/service/signal_hub.rs`, `src/eastronsdmmonitor/service/lifecycle.rs` |
| 13 | signal handlers -> `PROC:main` (main thread) | self-pipe written by `forward_signal`, read by `SignalHub::wait` | pipe owned by `SignalHub` | one byte holding the signal number, mapped to `SignalEvent` (`Terminate`, `Reload`, `SoftRestart`, `HardRestart`) | `src/eastronsdmmonitor/service/signal_hub.rs` |
| 14 | `PROC:main` -> `PROC:main` (self) | process-directed `libc::kill(getpid(), SIGUSR2)` after a fatal runner error | lifecycle signal set | `SIGUSR2`, delivered to the main thread because runner threads block the set | `src/eastronsdmmonitor/service/supervisor.rs` |
| 15 | `PROC:main` -> `THR:PROC:main#http-server`, `THR:PROC:main#data-capture-monitoring`, `THR:PROC:main#alerting`, `THR:PROC:main#auto-update` | `ServiceContext` moved into the thread body at spawn; `StopToken::stop` at every soft stop | thread spawn through `std::thread::Builder::spawn` | slot identity, stop token, shared board, logger, configuration handle, metrics sampler, shared `ModbusBus`; stop flag `AtomicBool` | `src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/bus.rs` |
| 16 | `THR:PROC:main#http-server`, `THR:PROC:main#data-capture-monitoring`, `THR:PROC:main#alerting`, `THR:PROC:main#auto-update` -> `PROC:main` | `ServiceBoard` mutex records and atomic counters; `JoinHandle` join through `THR:PROC:main#join-waiter` | shared `ServiceBoard`; `mpsc` channel of `join_within` | slot state (`reserved`, `starting`, `running`, `stopping`, `stopped`, `failed`), epoch of the change, served-request/evaluation count, detail or error text; reload, soft-restart, and exec-restart flags | `src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/lifecycle.rs` |
| 17 | `PROC:main`, runner threads -> syslog | `libc::openlog` (owned identity retained until after `closelog`), `libc::syslog(priority, "%s", message)`, `libc::closelog` | `/dev/log` (systemd journal) | lifecycle and alerting records at `LOG_DAEMON` severity `LOG_INFO` or higher, plus section-filtered `LOG_DEBUG` records gated by lock-free `AtomicU32` bitmask (REQ-065, REQ-111 to REQ-113) | `src/eastronsdmmonitor/service/syslog.rs`, `src/eastronsdmmonitor/service/lifecycle.rs`, `src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/alerting.rs` |
| 18 | `PROC:main` -> filesystem (PID file) | create, exclusive `flock(LOCK_EX | LOCK_NB)`, truncate, write, fsync, remove on drop | `$XDG_RUNTIME_DIR/eastronsdmmonitor.pid`, else `$HOME/.cache/eastronsdmmonitor/eastronsdmmonitor.pid` | decimal process identifier followed by a newline; lock contention yields exit status `2` | `src/eastronsdmmonitor/service/pid_file.rs`, `src/eastronsdmmonitor/service/lifecycle.rs` |
| 19 | `PROC:main` -> filesystem (configuration reload) | JSON read through the strict loader on every `SIGHUP` | `$HOME/.config/eastronsdmmonitor/config.json` | validated full-schema projection with startup VAPID settings retained, published to the services through the `RwLock` handle, followed by live stop/start rebind of `http-server` when `http:host` or `http:port` changed; an invalid file (including any unknown `rest` section) keeps the previous value and active listener (REQ-058, REQ-059, REQ-130, REQ-131) | `src/eastronsdmmonitor/service/lifecycle.rs`, `src/eastronsdmmonitor/config.rs`, `src/eastronsdmmonitor/service/supervisor.rs` |
| 20 | `THR:PROC:main#http-server` -> kernel accounting files | `std::fs::read_to_string` once per idle second | `/proc/stat`, `/proc/loadavg`, `/proc/meminfo` | CPU counters (first eight fields), load averages, `MemTotal` and `MemAvailable` in kibibytes | `src/eastronsdmmonitor/service/system_metrics.rs`, `src/eastronsdmmonitor/service/web_app.rs` |
| 21 | reverse proxy (nginx) / browser -> `THR:PROC:main#connection` (spawned by `THR:PROC:main#http-server`) | HTTP/1.1 `GET`/`HEAD`/`POST`/`OPTIONS` over TCP, one request per connection (`Connection: close`), bounded 16 KiB body read | configured `http:host`/`http:port` (default `http://127.0.0.1:18080/`; assets: `/`, `/index.html`, `/styles.css`, `/app.js`, `/sw.js`, `/manifest.webmanifest`, `/favicon.ico`, `/apple-touch-icon.png`, `/apple-touch-icon-precomposed.png`, `/icons/*`; delegated API: `/api/*`) | embedded multi-device PWA assets (`no-store` for app shell/SW/API, `public, max-age=86400, immutable` for icons) and same-origin `/api/*` delegation for single-upstream nginx proxying at root or subpath without wildcard CORS headers (CTN-015, DES-130, REQ-068 to REQ-070, REQ-076, REQ-114, REQ-130, REQ-131) | `src/eastronsdmmonitor/service/web_app.rs`, `src/eastronsdmmonitor/service/rest_api.rs`, `src/eastronsdmmonitor/service/http.rs`, `src/eastronsdmmonitor/config.rs`, `src/eastronsdmmonitor/service/web/index.html`, `src/eastronsdmmonitor/service/web/styles.css`, `src/eastronsdmmonitor/service/web/app.js`, `src/eastronsdmmonitor/service/web/sw.js`, `src/eastronsdmmonitor/service/web/manifest.webmanifest` |
| 22 | PWA status application (browser) -> `THR:PROC:main#connection` (spawned by `THR:PROC:main#http-server`) | relative same-origin `fetch` (`credentials: "same-origin"`) to `./api/status` (2 s), `./api/history`, and `./api/push/*` | `./api/status`, `./api/history`, `./api/push/vapid-public-key`, `./api/push/subscribe`, `./api/push/unsubscribe`, `./api/push/test` on configured `http:host`/`http:port` (default `http://127.0.0.1:18080/api/*`) | status JSON (`application`, `threads`, `time`, `system` with redacted Pushover and Web Push telemetry supplying the dashboard badge with service state and the live subscription count), bucketed per-meter stacked consumption history JSON (`bucket=auto|<seconds>|month`, `bucket_unit`, clamped `<= 360` buckets, fixed Energy summation intervals per time scale), and Web Push subscription JSON plus the test dispatch report (`sent`, `pruned`, `failed`, `subscription_count`, `error`, `pushover{configured, sent, error}`) of the notification broadcast to every subscriber and to the Pushover account (CTN-015, DES-124, REQ-077, REQ-109, REQ-115 to REQ-119, REQ-130, REQ-131, REQ-144, REQ-152 to REQ-154) | `src/eastronsdmmonitor/service/rest_api.rs`, `src/eastronsdmmonitor/config.rs`, `src/eastronsdmmonitor/service/web/app.js`, `src/eastronsdmmonitor/service/http.rs`, `src/eastronsdmmonitor/service/history.rs`, `src/eastronsdmmonitor/service/web_push.rs`, `src/eastronsdmmonitor/service/capture.rs`, `src/eastronsdmmonitor/service/alerting.rs` |
| 23 | `PROC:systemctl-install` -> systemd user manager | `systemctl --user show-environment`, `daemon-reload`, `enable`, `restart`, `is-active`, `status`; unit file installed with mode 0644 | `$HOME/.config/systemd/user/eastronsdmmonitor.service` rendered from `scripts/eastronsdmmonitor.service` | unit text with `ExecStart=<absolute binary path> service`; activation result printed to the user | `scripts/systemctl_install.sh`, `scripts/eastronsdmmonitor.service` |
| 24 | `PROC:systemctl-uninstall` -> systemd user manager | `systemctl --user is-active`, `stop`, `is-enabled`, `disable`, `daemon-reload`, `is-failed`, `reset-failed`; unit file removal | `$HOME/.config/systemd/user/eastronsdmmonitor.service` | removal of the installed unit; absent or inactive unit reported as a no-op | `scripts/systemctl_uninstall.sh` |
| 25 | `THR:PROC:main#data-capture-monitoring`, `THR:PROC:main#alerting` -> RS-485 gateways (network) | outbound TCP through shared `ModbusBus`, strictly one persistent session per endpoint serialized by per-endpoint mutex with RS-485 turn-around delay, byte-transparent Modbus RTU frames without MBAP header; dropped on transport/framing error and reconnected lazily, with bounded single stop-aware retry after `RETRY_SETTLE_DELAY` on failed FC04 meter reads (DES-114, DES-126, REQ-089) | `<gateway ip>:<port>` of `capture:devices` and `alerting:alarm-device` (units 1..=247) | meter FC04 reads `[unit, 0x04, address, 0x0002, CRC16]` -> `[unit, 0x04, 0x04, binary32, CRC16]` (valid `0x84` exception or `NaN` yields `Ok(None)` without disconnect or retry); alarm FC05 writes `[unit, 0x05, coil, 0xFF00|0x0000, CRC16]` -> echoed 8-byte frame (REQ-089, REQ-090, REQ-107, REQ-108) | `src/eastronsdmmonitor/service/bus.rs`, `src/eastronsdmmonitor/service/capture.rs`, `src/eastronsdmmonitor/service/alerting.rs`, `src/eastronsdmmonitor/service/meter.rs` |
| 26 | `THR:PROC:main#data-capture-monitoring` -> filesystem (history) | shard load at runner start and on `data-dir` hot reload; immediate lock-free retention purge checkpoint at startup and on live configuration reload when expiry modifies or empties shards; atomic checkpoint (`.pending` staging file, fsync, rename over `.v1`) at every `capture:save-seconds` period and at stop; removal of emptied or zero-byte expired `.v1` shards | configured `capture:data-dir` (default `$HOME/.cache/eastronsdmmonitor`) `/<endpoint>_<unit>_<day>.v1` | records of a big-endian `i64` epoch followed by fourteen big-endian binary32 values in `METRICS` order, one file per meter and UTC day (REQ-092, REQ-093, REQ-094, REQ-098) | `src/eastronsdmmonitor/service/history.rs`, `src/eastronsdmmonitor/service/capture.rs`, `src/eastronsdmmonitor/config.rs` |
| 27 | `THR:PROC:main#data-capture-monitoring` -> `THR:PROC:main#http-server`, `THR:PROC:main#alerting` | `ServiceBoard::meters` mutex and `ServiceBoard::total_active_power` mutex updated after every sweep | shared `ServiceBoard` | JSON meter view (`devices[]`, `totals`, `units`) for `/api/status` and `Option<f64>` combined active power (W) for alerting (REQ-095, REQ-097, REQ-099) | `src/eastronsdmmonitor/service/capture.rs`, `src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/rest_api.rs`, `src/eastronsdmmonitor/service/alerting.rs` |
| 28 | `PROC:main` (configuration reload) -> `THR:PROC:main#http-server`, `THR:PROC:main#data-capture-monitoring`, `THR:PROC:main#alerting`, `THR:PROC:main#auto-update` | `ConfigHandle` (`Arc<RwLock<EffectiveConfig>>`) re-read by `Settings::load` and `AlertSettings::load` at every scheduler tick, plus `Supervisor::stop_slots`/`Supervisor::start_slots` live rebind for `http-server` | shared configuration handle of `ServiceContext` and supervisor stop/start control | effective `http`, `capture`, `alerting`, `logging`, and `auto_update` sections applied live on `SIGHUP` (REQ-058, REQ-088, REQ-098, REQ-099, REQ-112, REQ-131, REQ-134) | `src/eastronsdmmonitor/service/lifecycle.rs`, `src/eastronsdmmonitor/service/web_app.rs`, `src/eastronsdmmonitor/service/capture.rs`, `src/eastronsdmmonitor/service/alerting.rs`, `src/eastronsdmmonitor/service/auto_update.rs`, `src/eastronsdmmonitor/service/supervisor.rs` |
| 29 | `THR:PROC:main#http-server` -> `THR:PROC:main#connection` | detached thread spawn through `std::thread::Builder::spawn` at every accepted connection; the connection thread inherits the blocked lifecycle signal mask of the runner thread (DES-116) | one thread per accepted `TcpStream` | the accepted stream (forced blocking mode) and a clone of the shared `WebHandler`; head reads bounded to `MAX_REQUEST_HEAD_BYTES` (DES-129) | `src/eastronsdmmonitor/service/http.rs`, `src/eastronsdmmonitor/service/web_app.rs` |
| 30 | `THR:PROC:main#alerting`, `THR:PROC:main#connection` (test notification) -> Pushover API (network) | blocking HTTPS POST through `ureq` (`HttpPushoverSender`, 5 s global timeout), form-encoded body | `https://api.pushover.net/1/messages.json` | `token`, `user`, `title`, `message`, `priority` (plus `retry=60` and `expire=3600` when `priority == 2`) on confirmed arm/disarm when user and token are non-empty (REQ-103 to REQ-105), and the `*** Test Notification ***` message on every `POST /api/push/test` when the account is configured (REQ-153) | `src/eastronsdmmonitor/service/pushover.rs`, `src/eastronsdmmonitor/service/alerting.rs`, `src/eastronsdmmonitor/service/rest_api.rs`, `src/eastronsdmmonitor/service/supervisor.rs` |
| 31 | `THR:PROC:main#alerting` -> `THR:PROC:main#http-server` | `ServiceBoard::alerting` mutex replaced on every evaluation, transition, reload, and one-second display refresh | shared `ServiceBoard` | JSON view holding rapid-trip fields (`state`, `power_watts`, `threshold_watts`, `check_seconds`, `hysteresis_seconds`, `hysteresis_elapsed_seconds`, `hysteresis_remaining_seconds`, `armed_since`, `armed_duration_seconds`), `prolonged` object (`state`, `threshold_watts`, `minutes`, `duration_seconds`, `hysteresis_seconds`, `elapsed_seconds`, `remaining_seconds`, `counting_since`, `armed_since`, `armed_duration_seconds`), `pushover`, `physical_alarm`, and redacted `web_push` telemetry (REQ-109, REQ-110, REQ-119, REQ-156 to REQ-159) | `src/eastronsdmmonitor/service/alerting.rs`, `src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/rest_api.rs`, `src/eastronsdmmonitor/service/web_push.rs` |
| 32 | `PROC:main`, `THR:PROC:main#alerting`, `THR:PROC:main#connection`, `THR:PROC:main#auto-update` -> filesystem (Web Push store) | atomic temp-file write (`0600` mode), fsync, and rename | `$HOME/.config/eastronsdmmonitor/webpush.json` | JSON holding the active P-256 VAPID PKCS#8 keypair, fallback subject URI, and active browser push subscriptions (DES-132, REQ-118, REQ-143) | `src/eastronsdmmonitor/service/web_push.rs` |
| 33 | `THR:PROC:main#alerting`, `THR:PROC:main#connection`, `THR:PROC:main#auto-update` -> browser Push Services (APNs / FCM / Mozilla, network) | blocking HTTPS POST via `ureq` (`HttpWebPushSender`, 6 s timeout) with RFC 8292 `Authorization: vapid t=..., k=...` and `Content-Encoding: aes128gcm` | HTTPS push subscription endpoints | RFC 8291 encrypted JSON alert/test/update notification payload (`title`, `body`, `tag`, `event`, `badge_count`, `url`); alert and test notifications reach every registered subscriber (REQ-118, REQ-152); `404`/`410` responses prune expired subscriptions (PRJ-015, DES-131, REQ-117, REQ-118, REQ-119, REQ-143, REQ-152) | `src/eastronsdmmonitor/service/web_push.rs`, `src/eastronsdmmonitor/service/alerting.rs`, `src/eastronsdmmonitor/service/auto_update.rs`, `src/eastronsdmmonitor/service/rest_api.rs` |
| 34 | `THR:PROC:main#auto-update` -> crates.io & GitHub Releases (network) | blocking HTTPS GET via `ureq` (`HttpUpdateTransport`) with strict host allowlist enforced across all hops (`crates.io`, `github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`) | `https://crates.io/api/v1/crates/eastronsdmmonitor` and `https://github.com/Ogekuri/EastronSDMMonitor/releases/download/v<ver>/{SHA256SUMS,eastronsdmmonitor-<ver>-<triple>.tar.gz}` | crates.io JSON version metadata, `SHA256SUMS` digest table, and gzipped tar release archive verified via `ring::digest::SHA256` (REQ-135, REQ-136, REQ-138, DES-135, DES-136) | `src/eastronsdmmonitor/service/auto_update.rs`, `src/eastronsdmmonitor/version_check.rs` |
| 35 | `THR:PROC:main#auto-update` -> executable directory & `$HOME/.cache/eastronsdmmonitor/pending_update.json` (filesystem) | pre-download write probe, pure-Rust `flate2`+`tar` extraction (`0755`, `fsync`), `--help`/`--print` smoke-tests, atomic `rename(2)`, and atomic marker persistence | `current_exe()`, optional sibling `sdm`, and `$HOME/.cache/eastronsdmmonitor/pending_update.json` | staged release binaries and JSON pending-update marker (`from_version`, `to_version`, `updated_at`, `updated_at_epoch`, `target`, `restart_mode`) consumed after restart (REQ-137 to REQ-143) | `src/eastronsdmmonitor/service/auto_update.rs`, `src/eastronsdmmonitor/service/lifecycle.rs` |
| 36 | `THR:PROC:main#auto-update` -> Pushover API (network) & `ServiceBoard` | blocking HTTPS POST via `HttpPushoverSender` after verified restart (`ProcessPhase::Running`); `ServiceBoard::web_push` update dispatch; `ServiceBoard::auto_update` mutex, `ServiceBoard::alert_phase` reader, and `ServiceBoard::request_exec_restart` + `SIGUSR2` | `https://api.pushover.net/1/messages.json` and shared `ServiceBoard` | post-update Pushover message using `auto_update:pushover-priority`, Web Push update dispatch, and live `application.auto_update` telemetry JSON (PRJ-015, REQ-135, REQ-141, REQ-142, REQ-143, DES-137) | `src/eastronsdmmonitor/service/auto_update.rs`, `src/eastronsdmmonitor/service/pushover.rs`, `src/eastronsdmmonitor/service/web_push.rs`, `src/eastronsdmmonitor/service/supervisor.rs`, `src/eastronsdmmonitor/service/rest_api.rs` |
| 37 | `PROC:main` -> filesystem (configured VAPID key) | read once at service startup | `web_push:vapid-private-key-file` when configured | unencrypted P-256 PKCS#8 DER used to determine the active VAPID identity (DES-132) | `src/eastronsdmmonitor/service/web_push.rs`, `src/eastronsdmmonitor/service/lifecycle.rs`, `src/eastronsdmmonitor/config.rs` |
