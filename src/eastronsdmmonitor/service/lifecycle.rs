//! @file lifecycle.rs
//! @brief Composition root of the service mode: `run_service`, `is_service_invocation`, exit statuses, and the configuration reload pipeline.
//! @details Lifecycle of one service-mode process (PRJ-010, REQ-054):
//!          1. open the syslog logger (DES-117);
//!          2. install the signal hub and block the lifecycle signal set on
//!             the main thread before any thread spawns (DES-116);
//!          3. acquire the PID file lock (`AlreadyRunning` -> exit
//!             `EXIT_ALREADY_RUNNING`, REQ-062) and write the PID (REQ-063);
//!          4. load the effective configuration (schema defaults when the
//!             file is absent) and build the status board, the sampler, and
//!             the supervisor holding the five registry slots (DES-112,
//!             DES-113);
//!          5. start every implemented slot, publish the `Running` phase, and
//!             unblock the lifecycle signals;
//!          6. loop over `SignalHub::wait`: `Terminate` -> stop; `Reload` ->
//!             reload the configuration (REQ-058, REQ-059) and live-rebind any
//!             listener slot whose configured host or port changed (REQ-131);
//!             `SoftRestart` -> stop and start every slot (REQ-060);
//!             `HardRestart` -> stop and exit `EXIT_HARD_RESTART` (REQ-061),
//!             or re-exec transparently outside systemd when requested by
//!             `auto-update` (REQ-142);
//!          7. stop every slot softly within `SHUTDOWN_GRACE` (REQ-056), log
//!             the outcome, release the PID file (DES-118), and either re-exec
//!             (REQ-142) or return the exit status (A-24). Every transition is
//!             logged (REQ-065). On Linux only (CTN-014); other platforms exit
//!             `EXIT_INIT_FAILURE` before starting any thread.
//! @satisfies PRJ-010 PRJ-015 REQ-054 REQ-056 REQ-058 REQ-059 REQ-060 REQ-061 REQ-062 REQ-063 REQ-064 REQ-065 REQ-131 REQ-142 CTN-014 CTN-015

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use crate::eastronsdmmonitor::config;
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
use crate::eastronsdmmonitor::service::pid_file::{self, PidFileError};
use crate::eastronsdmmonitor::service::supervisor::{
    EffectiveConfig, ProcessPhase, Service, ServiceBoard, SlotId, StopOutcome, Supervisor,
};
use crate::eastronsdmmonitor::service::syslog::{DebugSection, SyslogLogger};
use crate::eastronsdmmonitor::service::system_metrics::SystemSampler;
use crate::eastronsdmmonitor::version_check;

#[cfg(target_os = "linux")]
use crate::eastronsdmmonitor::service::rest_api::{RestApi, REST_LISTEN_ENDPOINT};
#[cfg(target_os = "linux")]
use crate::eastronsdmmonitor::service::signal_hub::{SignalEvent, SignalHub};
#[cfg(target_os = "linux")]
use crate::eastronsdmmonitor::service::web_app::{WebApp, HTTP_LISTEN_ENDPOINT};

/// @brief Subcommand word selecting the service mode (REQ-054).
pub const SERVICE_SUBCOMMAND: &str = "service";

/// @brief Exit status of a clean stop (A-24).
pub const EXIT_OK: i32 = 0;

/// @brief Exit status of an initialization failure (A-24).
pub const EXIT_INIT_FAILURE: i32 = 1;

/// @brief Exit status when another process holds the PID file lock (REQ-062).
pub const EXIT_ALREADY_RUNNING: i32 = 2;

/// @brief Exit status requesting the systemd restart (REQ-061).
pub const EXIT_HARD_RESTART: i32 = 3;

/// @brief Grace period joining the runner threads at shutdown (REQ-056).
pub const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

/// @brief Report whether the argument vector selects the service mode.
/// @details Exactly one element equal to `service` (REQ-054); the word is a
///          subcommand, not a command flag (A-30). Complexity: O(1).
/// @param args CLI arguments excluding the program name.
/// @return `true` when the argument vector is `[`service`]`.
#[must_use]
pub fn is_service_invocation(args: &[String]) -> bool {
    args.len() == 1 && args[0] == SERVICE_SUBCOMMAND
}

/// @brief Execute the service mode with the process environment.
/// @details Opens the logger, runs `supervise`, logs the resulting exit
///          status, and returns it; the logger closes when it drops.
///          Complexity: O(process lifetime).
/// @return Process exit status (A-24).
pub fn run_service() -> i32 {
    let logger = Arc::new(SyslogLogger::open(PROGRAM_NAME));
    let exit = supervise(&logger);
    logger.notice(&format!(
        "service process exiting with status {exit} ({})",
        exit_label(exit)
    ));
    exit
}

/// @brief Run one service-mode process to completion.
/// @details Steps 2 to 7 of the module lifecycle; every failure maps onto
///          one exit status of A-24. The PID file guard outlives the runner
///          threads and is released after the final stop. Complexity:
///          O(process lifetime).
/// @param logger Logger receiving the lifecycle records.
/// @return Exit status.
#[cfg(target_os = "linux")]
fn supervise(logger: &Arc<SyslogLogger>) -> i32 {
    let started_epoch = version_check::now_epoch();
    let startup_exe = std::env::current_exe().ok();
    let hub = match SignalHub::install() {
        Ok(hub) => hub,
        Err(error) => {
            logger.error(&format!("cannot install the signal handlers: {error}"));
            return EXIT_INIT_FAILURE;
        }
    };
    if let Err(error) = SignalHub::block_lifecycle_signals() {
        logger.error(&format!("cannot block the lifecycle signals: {error}"));
        return EXIT_INIT_FAILURE;
    }
    let Some(pid_path) = pid_file::default_pid_file_path() else {
        logger.error("cannot resolve the PID file directory: $XDG_RUNTIME_DIR and $HOME are unset");
        return EXIT_INIT_FAILURE;
    };
    let pid_file = match pid_file::PidFile::acquire(&pid_path) {
        Ok(pid_file) => pid_file,
        Err(PidFileError::AlreadyRunning(_)) => {
            logger.error(&format!(
                "another instance holds the PID file lock: {}; exiting",
                pid_path.display()
            ));
            return EXIT_ALREADY_RUNNING;
        }
        Err(error) => {
            logger.error(&format!("{error}"));
            return EXIT_INIT_FAILURE;
        }
    };
    let (exit, exec_restart) = run_until_signal(
        &hub,
        logger,
        pid_file.path(),
        pid_file.recorded_pid(),
        started_epoch,
    );
    drop(pid_file);
    drop(hub);
    if exec_restart {
        exec_self_after_update(logger, startup_exe.as_deref());
    }
    exit
}

/// @brief Replace the running service process image via safe `CommandExt::exec` outside systemd (REQ-142).
/// @details Runs strictly on the main thread after all runner threads joined, the PID file
///          dropped, and the signal hub closed. On failure, logs the error so the caller falls
///          back to returning `EXIT_HARD_RESTART`. Complexity: O(argv length).
/// @param logger Logger receiving notices/errors.
/// @param startup_exe Canonical executable path captured prior to binary replacement.
/// @satisfies REQ-142
#[cfg(target_os = "linux")]
fn exec_self_after_update(logger: &Arc<SyslogLogger>, startup_exe: Option<&Path>) {
    use std::os::unix::process::CommandExt;
    let resolved = startup_exe
        .map(Path::to_path_buf)
        .or_else(|| std::env::current_exe().ok());
    let Some(exe) = resolved else {
        logger.error(&format!(
            "cannot resolve executable path for exec restart; falling back to exit {EXIT_HARD_RESTART}"
        ));
        return;
    };
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    logger.notice(&format!(
        "re-executing updated service binary via exec: {}",
        exe.display()
    ));
    let error = std::process::Command::new(&exe).args(args).exec();
    logger.error(&format!(
        "exec restart failed for {}: {error}; falling back to exit {EXIT_HARD_RESTART}",
        exe.display()
    ));
}

/// @brief Run one service-mode process to completion.
/// @details Non-Linux fallback (CTN-014): logs the diagnostic and returns
///          `EXIT_INIT_FAILURE` without starting any thread.
/// @param logger Logger receiving the diagnostic.
/// @return Always `EXIT_INIT_FAILURE`.
#[cfg(not(target_os = "linux"))]
fn supervise(logger: &Arc<SyslogLogger>) -> i32 {
    logger.error("the service mode is supported on Linux only; no thread was started");
    EXIT_INIT_FAILURE
}

/// @brief Start the registry slots and loop over the lifecycle events.
/// @details Loads the configuration, builds the board and the supervisor,
///          starts every slot, unblocks the lifecycle signals, and dispatches
///          each event until a termination or a hard restart; stops every
///          slot within `SHUTDOWN_GRACE` before returning. The PID file guard
///          stays owned by the caller so it outlives this function.
///          Complexity: O(process lifetime).
/// @param hub Installed signal hub with the lifecycle set blocked.
/// @param logger Logger receiving the lifecycle records.
/// @param pid_path Path of the acquired PID file, logged at start.
/// @param recorded_pid PID recorded in the PID file, logged at start.
/// @param started_epoch Epoch seconds of the process start.
/// @return `EXIT_OK`, `EXIT_HARD_RESTART`, or `EXIT_INIT_FAILURE`.
#[cfg(target_os = "linux")]
fn run_until_signal(
    hub: &SignalHub,
    logger: &Arc<SyslogLogger>,
    pid_path: &Path,
    recorded_pid: Option<u32>,
    started_epoch: i64,
) -> (i32, bool) {
    let configuration = match load_effective_configuration(logger) {
        Ok(effective) => {
            let debug_mask = SyslogLogger::debug_mask_from_config(&effective.schema);
            logger.set_debug_mask(debug_mask);
            logger.debug(DebugSection::Lifecycle, || {
                format!(
                    "configuration loaded from {} (debug_mask={debug_mask:#05x})",
                    effective.source_path.display()
                )
            });
            Arc::new(RwLock::new(effective))
        }
        Err(error) => {
            logger.error(&format!("cannot load the configuration: {error}"));
            return (EXIT_INIT_FAILURE, false);
        }
    };
    let board = Arc::new(ServiceBoard::new(started_epoch));
    let metrics = Arc::new(Mutex::new(SystemSampler::new()));
    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        Arc::clone(logger),
        Arc::clone(&configuration),
        metrics,
        runners(),
    );
    supervisor.start_all();
    board.set_phase(ProcessPhase::Running);
    if let Err(error) = SignalHub::unblock_lifecycle_signals() {
        logger.error(&format!("cannot unblock the lifecycle signals: {error}"));
        let _ = supervisor.stop_all(SHUTDOWN_GRACE);
        return (EXIT_INIT_FAILURE, false);
    }
    let (http_endpoint, rest_endpoint) = configured_endpoints(&configuration);
    logger.notice(&format!(
        "service started: pid {}, version {}, pid file {} (recorded pid {}), http {}, rest {}; started slots: http-server, rest-api, data-capture-monitoring, alerting, auto-update",
        std::process::id(),
        VERSION,
        pid_path.display(),
        recorded_pid.map_or_else(|| "unreadable".to_owned(), |pid| pid.to_string()),
        http_endpoint,
        rest_endpoint
    ));
    let exit = event_loop(hub, logger, &board, &configuration, &mut supervisor);
    let StopOutcome { joined, timed_out } = supervisor.stop_all(SHUTDOWN_GRACE);
    if timed_out.is_empty() {
        logger.notice(&format!(
            "service stopped softly: {joined} runner thread(s) joined within the grace period"
        ));
    } else {
        let names: Vec<&str> = timed_out.iter().map(|slot| slot.id()).collect();
        logger.error(&format!(
            "service stopped: {joined} runner thread(s) joined within the grace period and {} joined after exceeding it: {}",
            names.len(),
            names.join(", ")
        ));
    }
    let exec_restart = exit == EXIT_HARD_RESTART && board.is_exec_restart_requested();
    (exit, exec_restart)
}

/// @brief Dispatch the lifecycle events until termination or hard restart.
/// @details `Terminate` -> `Stopping` phase and return; `Reload` -> reload
///          the configuration (REQ-058, REQ-059); `SoftRestart` -> stop
///          and start every slot (REQ-060); `HardRestart` -> phase change
///          and return `EXIT_HARD_RESTART` (REQ-061). Complexity: O(number
///          of events).
/// @param hub Signal hub delivering the events.
/// @param logger Logger receiving the lifecycle records.
/// @param board Board publishing the process phase.
/// @param configuration Handle refreshed by a reload.
/// @param supervisor Supervisor restarted by a soft restart.
/// @return `EXIT_OK` after a termination, `EXIT_HARD_RESTART` after a hard restart.
#[cfg(target_os = "linux")]
fn event_loop(
    hub: &SignalHub,
    logger: &Arc<SyslogLogger>,
    board: &Arc<ServiceBoard>,
    configuration: &Arc<RwLock<EffectiveConfig>>,
    supervisor: &mut Supervisor,
) -> i32 {
    loop {
        match hub.wait() {
            SignalEvent::Terminate => {
                board.set_phase(ProcessPhase::Stopping);
                logger.notice("SIGTERM/SIGINT received: stopping every runner thread softly");
                return EXIT_OK;
            }
            SignalEvent::Reload => {
                board.set_phase(ProcessPhase::Reloading);
                let changed_slots = reload_configuration(configuration, logger);
                if !changed_slots.is_empty() {
                    let StopOutcome { joined, timed_out } =
                        supervisor.stop_slots(&changed_slots, SHUTDOWN_GRACE);
                    supervisor.start_slots(&changed_slots);
                    let names: Vec<&str> = changed_slots.iter().map(|slot| slot.id()).collect();
                    let (http_endpoint, rest_endpoint) = configured_endpoints(configuration);
                    logger.notice(&format!(
                        "SIGHUP listener rebind completed for [{}]: stopped {joined} runner thread(s) within grace ({} timed out); http {http_endpoint}, rest {rest_endpoint}",
                        names.join(", "),
                        timed_out.len()
                    ));
                }
                board.record_reload();
                board.set_phase(ProcessPhase::Running);
            }
            SignalEvent::SoftRestart => {
                board.set_phase(ProcessPhase::SoftRestart);
                let StopOutcome { joined, timed_out } = supervisor.stop_all(SHUTDOWN_GRACE);
                logger.notice(&format!(
                    "SIGUSR1 received: soft restart; stopped {joined} runner thread(s) within the grace period, {} after exceeding it",
                    timed_out.len()
                ));
                supervisor.start_all();
                board.record_soft_restart();
                board.set_phase(ProcessPhase::Running);
                logger.notice("soft restart completed: every implemented slot started again");
            }
            SignalEvent::HardRestart => {
                board.set_phase(ProcessPhase::HardRestart);
                logger.notice("SIGUSR2 received: hard restart requested; stopping before exit 3");
                return EXIT_HARD_RESTART;
            }
        }
    }
}

/// @brief Format the currently effective HTTP and REST listen endpoints for logging.
/// @details Reads `http` and `rest` from `configuration`, falling back to `HTTP_LISTEN_ENDPOINT`
///          and `REST_LISTEN_ENDPOINT` on missing entries or poisoned lock. Complexity: O(1).
/// @param configuration Shared effective configuration handle.
/// @return Pair of formatted `(http_endpoint, rest_endpoint)` strings.
/// @satisfies CTN-015 REQ-131
#[cfg(target_os = "linux")]
fn configured_endpoints(configuration: &Arc<RwLock<EffectiveConfig>>) -> (String, String) {
    configuration
        .read()
        .map(|effective| {
            let http = config::listen_endpoint(&effective.schema, config::HTTP.token).map_or_else(
                || HTTP_LISTEN_ENDPOINT.to_owned(),
                |(host, port)| config::format_endpoint(&host, port),
            );
            let rest = config::listen_endpoint(&effective.schema, config::REST.token).map_or_else(
                || REST_LISTEN_ENDPOINT.to_owned(),
                |(host, port)| config::format_endpoint(&host, port),
            );
            (http, rest)
        })
        .unwrap_or_else(|_| {
            (
                HTTP_LISTEN_ENDPOINT.to_owned(),
                REST_LISTEN_ENDPOINT.to_owned(),
            )
        })
}

/// @brief Reload the effective configuration from the persisted file (REQ-058, REQ-131).
/// @details A readable and valid file replaces the published configuration and
///          returns every listener slot (`HttpServer`, `RestApi`) whose effective
///          `(host, port)` changed so the caller can stop all changed slots before
///          starting them again (enabling port swaps without `EADDRINUSE`); an
///          unreadable or invalid file keeps the previous value, logs the error
///          (REQ-059), and returns an empty list; a poisoned handle also keeps
///          the previous value. Complexity: O(file size).
/// @param configuration Handle refreshed on success.
/// @param logger Logger receiving the outcome.
/// @return Listener slots whose configured `(host, port)` changed.
/// @satisfies REQ-058 REQ-059 REQ-131
#[cfg(target_os = "linux")]
fn reload_configuration(
    configuration: &Arc<RwLock<EffectiveConfig>>,
    logger: &Arc<SyslogLogger>,
) -> Vec<SlotId> {
    match load_effective_configuration(logger) {
        Ok(next) => match configuration.write() {
            Ok(mut current) => {
                let prev_http = config::listen_endpoint(&current.schema, config::HTTP.token);
                let prev_rest = config::listen_endpoint(&current.schema, config::REST.token);
                let next_http = config::listen_endpoint(&next.schema, config::HTTP.token);
                let next_rest = config::listen_endpoint(&next.schema, config::REST.token);
                let mut changed_slots = Vec::new();
                if prev_http != next_http {
                    changed_slots.push(SlotId::HttpServer);
                }
                if prev_rest != next_rest {
                    changed_slots.push(SlotId::RestApi);
                }
                let debug_mask = SyslogLogger::debug_mask_from_config(&next.schema);
                logger.set_debug_mask(debug_mask);
                logger.notice(&format!(
                    "SIGHUP received: configuration reloaded from {}",
                    next.source_path.display()
                ));
                logger.debug(DebugSection::Config, || {
                    format!(
                        "configuration reload committed (debug_mask={debug_mask:#05x}, changed_listeners={})",
                        changed_slots.len()
                    )
                });
                *current = next;
                changed_slots
            }
            Err(_) => {
                logger.error(
                    "SIGHUP received: the configuration handle is poisoned; keeping the previous configuration",
                );
                Vec::new()
            }
        },
        Err(error) => {
            logger.error(&format!(
                "SIGHUP received: configuration reload failed; keeping the previous effective configuration: {error}"
            ));
            Vec::new()
        }
    }
}

/// @brief Build the effective configuration from the persisted file.
/// @details An absent file yields the schema defaults; a present file is
///          read, validated through the configuration schema, and projected
///          onto the full schema. Complexity: O(file size).
/// @param logger Logger receiving the default-fallback record.
/// @return Effective configuration.
/// @exception `Err(text)` When the file is unreadable or fails validation.
#[cfg(target_os = "linux")]
fn load_effective_configuration(logger: &Arc<SyslogLogger>) -> Result<EffectiveConfig, String> {
    let Some(home) = std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(std::env::home_dir)
    else {
        return Err("cannot resolve the home directory: $HOME is unset".to_owned());
    };
    let path = config::config_path(&home);
    let schema = if path.exists() {
        let payload = config::read_payload(&path).map_err(|error| error.to_string())?;
        config::validate_config(&payload).map_err(|error| error.to_string())?;
        config::effective_config(&payload)
    } else {
        logger.info("configuration file absent; using the schema defaults");
        config::default_config()
    };
    Ok(EffectiveConfig {
        schema,
        source_path: path,
        loaded_at_epoch: version_check::now_epoch(),
    })
}

/// @brief Build the runner of every registry slot (DES-112, DES-113).
/// @details All five registry slots have active runners: `http-server`,
///          `rest-api`, `data-capture-monitoring`, `alerting`, and `auto-update`. Complexity: O(1).
/// @return Runner array in registry order.
#[cfg(target_os = "linux")]
fn runners() -> [Option<Arc<dyn Service>>; 5] {
    [
        Some(Arc::new(WebApp::new())),
        Some(Arc::new(RestApi::new())),
        Some(Arc::new(super::capture::Capture)),
        Some(Arc::new(super::alerting::Alerting::new())),
        Some(Arc::new(super::auto_update::AutoUpdate::new())),
    ]
}

/// @brief Render the exit status label of the final log record.
/// @details Complexity: O(1).
/// @param exit Exit status.
/// @return Label text.
#[must_use]
fn exit_label(exit: i32) -> &'static str {
    match exit {
        EXIT_OK => "clean stop",
        EXIT_INIT_FAILURE => "initialization failure",
        EXIT_ALREADY_RUNNING => "another instance holds the PID file lock",
        EXIT_HARD_RESTART => "hard restart requested",
        _ => "unexpected status",
    }
}
