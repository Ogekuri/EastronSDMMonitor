//! @file supervisor.rs
//! @brief Thread supervisor of the service mode: slot registry, `StopToken`, `ServiceBoard`, `EffectiveConfig`, `ServiceContext`, `Service`, `ServiceError`, `StopOutcome`, and `Supervisor`.
//! @details Structured thread execution (REQ-055): the registry holds
//!          exactly four slots in the order `http-server`,
//!          `data-capture-monitoring`, `alerting`, `auto-update` (DES-112); a slot with a
//!          runner is started as one named OS thread and stopped in software
//!          through its `StopToken`, a slot without a runner stays
//!          `Reserved` (DES-113). `Supervisor::start_all` spawns one thread
//!          per runner; `Supervisor::stop_all` sets every stop token, marks
//!          the slots `Stopping`, and joins every thread; a thread still
//!          alive at the grace deadline is reported in the outcome, logged,
//!          and joined afterwards (REQ-056). The wrapper `supervise_runner` publishes
//!          `Running` on entry, `Stopped` on a normal return, `Failed` with
//!          panic through the drop of an arming guard; a `ServiceError::Fatal`
//!          additionally requests the REQ-061 hard restart by sending
//!          `SIGUSR2` to the own process, which only the main thread
//!          receives because runner threads block the lifecycle set
//!          (DES-116). The `ServiceBoard` is the shared status record read by
//!          the REST service. Mutex poison is never entered: a poisoned
//!          board operation is a no-op and a poisoned snapshot is empty.
//!          Complexity: O(number of slots) per operation.
//! @satisfies DES-112 DES-113 DES-114 DES-137 REQ-055 REQ-056 REQ-060 REQ-061 REQ-066 REQ-067 REQ-131 REQ-135 REQ-141 REQ-142

use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::eastronsdmmonitor::service::alerting::{AlertPhase, ProlongedPhase};
use crate::eastronsdmmonitor::service::bus::ModbusBus;
use crate::eastronsdmmonitor::service::history::History;
use crate::eastronsdmmonitor::service::pushover::{HttpPushoverSender, PushoverSender};
use crate::eastronsdmmonitor::service::syslog::SyslogLogger;
use crate::eastronsdmmonitor::service::system_metrics::SystemSampler;
use crate::eastronsdmmonitor::service::web_push::WebPushManager;
use crate::eastronsdmmonitor::version_check;

/// @brief Identity of one registry slot (DES-112).
/// @details The declaration order equals the registry order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotId {
    /// @brief `http-server`: serves the status application and `/api/*` REST endpoints (REQ-068, REQ-069, REQ-071).
    HttpServer,
    /// @brief `data-capture-monitoring`: polls configured meter endpoints.
    DataCaptureMonitoring,
    /// @brief `alerting`: monitors combined power threshold, Pushover notifications, and physical alarm.
    Alerting,
    /// @brief `auto-update`: checks releases, verifies bundles, applies atomic updates, and triggers restart.
    AutoUpdate,
}

impl SlotId {
    /// @brief Every slot in registry order.
    pub const ALL: [SlotId; 4] = [
        SlotId::HttpServer,
        SlotId::DataCaptureMonitoring,
        SlotId::Alerting,
        SlotId::AutoUpdate,
    ];

    /// @brief Stable identifier string published in the status document.
    /// @return Identifier of the slot.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            SlotId::HttpServer => "http-server",
            SlotId::DataCaptureMonitoring => "data-capture-monitoring",
            SlotId::Alerting => "alerting",
            SlotId::AutoUpdate => "auto-update",
        }
    }

    /// @brief English display name published in the status document.
    /// @return Name of the slot.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            SlotId::HttpServer => "HTTP server",
            SlotId::DataCaptureMonitoring => "Data capture and monitoring",
            SlotId::Alerting => "Alerting",
            SlotId::AutoUpdate => "Auto-update",
        }
    }

    /// @brief Default detail published for a slot without runtime information.
    /// @return Detail text of the slot.
    #[must_use]
    pub const fn detail(self) -> &'static str {
        match self {
            SlotId::HttpServer => "serves the status application and /api/* endpoints",
            SlotId::DataCaptureMonitoring => "polls configured meters",
            SlotId::Alerting => "monitors power threshold and alarms",
            SlotId::AutoUpdate => "monitors and applies live releases",
        }
    }

    /// @brief Zero-based registry index of the slot.
    /// @return Index into the registry arrays.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            SlotId::HttpServer => 0,
            SlotId::DataCaptureMonitoring => 1,
            SlotId::Alerting => 2,
            SlotId::AutoUpdate => 3,
        }
    }
}

/// @brief Lifecycle state of one slot as published in the status document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    /// @brief Slot declared without runner (DES-113).
    Reserved,
    /// @brief Thread spawned; the runner has not reported `Running` yet.
    Starting,
    /// @brief Runner loop executing.
    Running,
    /// @brief Stop token set; the thread has not exited yet.
    Stopping,
    /// @brief Runner returned normally after a stop request.
    Stopped,
    /// @brief Runner returned an error, panicked, or missed the stop deadline.
    Failed,
}

impl ServiceState {
    /// @brief Lowercase label published in the status document.
    /// @return State label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            ServiceState::Reserved => "reserved",
            ServiceState::Starting => "starting",
            ServiceState::Running => "running",
            ServiceState::Stopping => "stopping",
            ServiceState::Stopped => "stopped",
            ServiceState::Failed => "failed",
        }
    }
}

/// @brief Status record of one slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceStatus {
    /// @brief Slot identifier.
    pub id: &'static str,
    /// @brief Slot display name.
    pub name: &'static str,
    /// @brief Current lifecycle state.
    pub state: ServiceState,
    /// @brief Epoch seconds of the latest state change.
    pub since_epoch: i64,
    /// @brief Requests served by the slot since the latest start.
    pub requests: u64,
    /// @brief Runtime detail or error text.
    pub detail: String,
}

/// @brief Lifecycle phase of the whole service process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessPhase {
    /// @brief Runner threads are being started.
    Starting,
    /// @brief Every implemented slot started; the event loop waits.
    Running,
    /// @brief A `SIGHUP` reload is in progress.
    Reloading,
    /// @brief A `SIGUSR1` soft restart is in progress.
    SoftRestart,
    /// @brief A `SIGUSR2` hard restart is in progress.
    HardRestart,
    /// @brief A `SIGTERM`/`SIGINT` stop is in progress.
    Stopping,
}

impl ProcessPhase {
    /// @brief Lowercase label published in the status document.
    /// @return Phase label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            ProcessPhase::Starting => "starting",
            ProcessPhase::Running => "running",
            ProcessPhase::Reloading => "reloading",
            ProcessPhase::SoftRestart => "soft-restart",
            ProcessPhase::HardRestart => "hard-restart",
            ProcessPhase::Stopping => "stopping",
        }
    }
}

/// @brief Shared status record of the service process.
/// @details Written by the supervisor and by the lifecycle event loop, read
///          by the REST service; the mutexes guard short panic-free critical
///          sections and poisoned operations degrade to no-ops.
#[derive(Debug)]
pub struct ServiceBoard {
    /// @brief Read-only REST projection of the latest capture cycle (REQ-095).
    pub(crate) meters: Mutex<Value>,
    /// @brief Read-only REST projection of the live alerting state and hysteresis progress (REQ-109).
    pub(crate) alerting: Mutex<Value>,
    /// @brief Read-only REST projection of the live auto-update runner status (REQ-135).
    pub(crate) auto_update: Mutex<Value>,
    /// @brief Shared in-memory reading history queried by `/api/history` without holding write locks across I/O (DES-133).
    pub history: Arc<RwLock<History>>,
    /// @brief Shared Web Push VAPID keypair, subscription store, and dispatcher (DES-131, DES-132).
    pub web_push: Arc<WebPushManager>,
    /// @brief Shared Pushover delivery channel of the `alerting` account used by the REST test notification (REQ-153).
    pub pushover: Arc<dyn PushoverSender>,
    /// @brief Latest combined active power in Watts published by capture for alerting (REQ-099).
    total_active_power: Mutex<Option<f64>>,
    /// @brief Current rapid-trip alerting FSM phase published by alerting for auto-update deferral (DES-137, REQ-141).
    alert_phase: Mutex<AlertPhase>,
    /// @brief Current prolonged-tolerance FSM phase published by alerting for auto-update deferral (REQ-141, REQ-157).
    prolonged_phase: Mutex<ProlongedPhase>,
    /// @brief Flag requesting transparent `exec` re-invocation after clean shutdown outside systemd (REQ-142).
    exec_restart_requested: AtomicBool,
    /// @brief Current process phase.
    phase: Mutex<ProcessPhase>,
    /// @brief Status record of every slot in registry order.
    states: Mutex<Vec<ServiceStatus>>,
    /// @brief Number of completed `SIGHUP` reloads.
    pub reloads: AtomicU64,
    /// @brief Number of completed `SIGUSR1` soft restarts.
    pub soft_restarts: AtomicU64,
    /// @brief Epoch seconds of the process start.
    pub started_epoch: i64,
}

impl ServiceBoard {
    /// @brief Build the board in the `Starting` phase with every slot `Reserved`.
    /// @details Complexity: O(number of slots).
    /// @param started_epoch Epoch seconds of the process start.
    /// @return Board with the initial records.
    pub fn new(started_epoch: i64) -> Self {
        Self::with_web_push(started_epoch, Arc::new(WebPushManager::default_for_home()))
    }

    /// @brief Build the board with an injected `WebPushManager` (for isolated tests).
    /// @details The Pushover channel defaults to the production `HttpPushoverSender`;
    ///          `with_pushover` binds a mock for isolated tests. Complexity: O(number of slots).
    /// @param started_epoch Epoch seconds of the process start.
    /// @param web_push Shared Web Push manager.
    /// @return Board with the initial records.
    /// @satisfies DES-131 DES-133 REQ-153
    pub fn with_web_push(started_epoch: i64, web_push: Arc<WebPushManager>) -> Self {
        Self {
            meters: Mutex::new(Value::Null),
            alerting: Mutex::new(Value::Null),
            auto_update: Mutex::new(Value::Null),
            history: Arc::new(RwLock::new(History::default())),
            web_push,
            pushover: Arc::new(HttpPushoverSender::new()),
            total_active_power: Mutex::new(None),
            alert_phase: Mutex::new(AlertPhase::Normal),
            prolonged_phase: Mutex::new(ProlongedPhase::Normal),
            exec_restart_requested: AtomicBool::new(false),
            phase: Mutex::new(ProcessPhase::Starting),
            states: Mutex::new(Self::initial_states()),
            reloads: AtomicU64::new(0),
            soft_restarts: AtomicU64::new(0),
            started_epoch,
        }
    }

    /// @brief Bind an injected `PushoverSender` to the board (for isolated tests of the REST test notification).
    /// @details Complexity: O(1).
    /// @param sender Custom or mock Pushover delivery backend.
    /// @return Board whose Pushover channel is `sender`.
    /// @satisfies REQ-153
    pub fn with_pushover(mut self, sender: Arc<dyn PushoverSender>) -> Self {
        self.pushover = sender;
        self
    }

    /// @brief Publish the live alerting phase for auto-update restart deferral (DES-137, REQ-141).
    /// @details No-op on a poisoned lock. Complexity: O(1).
    /// @param phase Current `AlertPhase` of the alerting state machine.
    /// @satisfies DES-137 REQ-141
    pub fn set_alert_phase(&self, phase: AlertPhase) {
        if let Ok(mut current) = self.alert_phase.lock() {
            *current = phase;
        }
    }

    /// @brief Read the live alerting phase published by the alerting runner (DES-137, REQ-141).
    /// @details Defaults to `AlertPhase::Normal` before the first evaluation or on a poisoned lock.
    ///          Complexity: O(1).
    /// @return Current `AlertPhase`.
    /// @satisfies DES-137 REQ-141
    #[must_use]
    pub fn alert_phase(&self) -> AlertPhase {
        self.alert_phase
            .lock()
            .map(|phase| *phase)
            .unwrap_or(AlertPhase::Normal)
    }

    /// @brief Publish the live prolonged-tolerance phase for auto-update restart deferral (REQ-141, REQ-157).
    /// @details No-op on a poisoned lock. Complexity: O(1).
    /// @param phase Current `ProlongedPhase` of the prolonged-tolerance state machine.
    /// @satisfies REQ-141 REQ-157
    pub fn set_prolonged_phase(&self, phase: ProlongedPhase) {
        if let Ok(mut current) = self.prolonged_phase.lock() {
            *current = phase;
        }
    }

    /// @brief Read the live prolonged-tolerance phase published by the alerting runner (REQ-141, REQ-157).
    /// @details Defaults to `ProlongedPhase::Normal` before the first evaluation or on a poisoned lock.
    ///          Complexity: O(1).
    /// @return Current `ProlongedPhase`.
    /// @satisfies REQ-141 REQ-157
    #[must_use]
    pub fn prolonged_phase(&self) -> ProlongedPhase {
        self.prolonged_phase
            .lock()
            .map(|phase| *phase)
            .unwrap_or(ProlongedPhase::Normal)
    }

    /// @brief Report whether auto-update replacement and restart must be deferred (REQ-141).
    /// @details Returns `true` whenever rapid-trip alerting is not `Normal` or prolonged-tolerance
    ///          tracking is not `Normal` (including counting and armed phases). Complexity: O(1).
    /// @return `true` while auto-update must wait.
    /// @satisfies DES-137 REQ-141
    #[must_use]
    pub fn is_update_deferred(&self) -> bool {
        self.alert_phase() != AlertPhase::Normal
            || self.prolonged_phase() != ProlongedPhase::Normal
    }

    /// @brief Request transparent `exec` re-invocation after clean shutdown outside systemd (REQ-142).
    /// @details Complexity: O(1).
    /// @satisfies REQ-142
    pub fn request_exec_restart(&self) {
        self.exec_restart_requested.store(true, Ordering::SeqCst);
    }

    /// @brief Report whether transparent `exec` re-invocation was requested (REQ-142).
    /// @details Complexity: O(1).
    /// @return `true` when the main thread should re-exec the updated binary after clean shutdown.
    /// @satisfies REQ-142
    #[must_use]
    pub fn is_exec_restart_requested(&self) -> bool {
        self.exec_restart_requested.load(Ordering::SeqCst)
    }

    /// @brief Publish the latest combined active power across all configured meters (REQ-099).
    /// @details No-op on a poisoned lock. Complexity: O(1).
    /// @param watts Combined active power in Watts, or `None` when any contributor is unavailable.
    pub fn set_total_active_power(&self, watts: Option<f64>) {
        if let Ok(mut current) = self.total_active_power.lock() {
            *current = watts;
        }
    }

    /// @brief Read the latest combined active power across all configured meters (REQ-099).
    /// @details Returns `None` before the first complete sweep or on a poisoned lock. Complexity: O(1).
    /// @return Combined active power in Watts, or `None`.
    #[must_use]
    pub fn total_active_power(&self) -> Option<f64> {
        self.total_active_power.lock().ok().and_then(|value| *value)
    }

    /// @brief Build the initial slot records.
    /// @details Every slot starts `Reserved` at the process start epoch with
    ///          its default detail. Complexity: O(number of slots).
    /// @return Records in registry order.
    fn initial_states() -> Vec<ServiceStatus> {
        SlotId::ALL
            .iter()
            .map(|slot| ServiceStatus {
                id: slot.id(),
                name: slot.name(),
                state: ServiceState::Reserved,
                since_epoch: 0,
                requests: 0,
                detail: slot.detail().to_owned(),
            })
            .collect()
    }

    /// @brief Publish the process phase.
    /// @details No-op on a poisoned lock. Complexity: O(1).
    /// @param phase New phase.
    pub fn set_phase(&self, phase: ProcessPhase) {
        if let Ok(mut current) = self.phase.lock() {
            *current = phase;
        }
    }

    /// @brief Read the process phase.
    /// @details Returns `Stopping` on a poisoned lock. Complexity: O(1).
    /// @return Current phase.
    #[must_use]
    pub fn phase(&self) -> ProcessPhase {
        self.phase
            .lock()
            .map(|phase| *phase)
            .unwrap_or(ProcessPhase::Stopping)
    }

    /// @brief Publish the state of one slot.
    /// @details Stamps the current epoch; the request counter is preserved.
    ///          No-op on a poisoned lock. Complexity: O(1).
    /// @param slot Target slot.
    /// @param state New state.
    /// @param detail New detail text.
    pub fn set_state(&self, slot: SlotId, state: ServiceState, detail: &str) {
        if let Ok(mut states) = self.states.lock() {
            let record = &mut states[slot.index()];
            record.state = state;
            record.since_epoch = version_check::now_epoch();
            record.detail = detail.to_owned();
        }
    }

    /// @brief Count one served request of one slot.
    /// @details No-op on a poisoned lock. Complexity: O(1).
    /// @param slot Slot that served the request.
    pub fn record_request(&self, slot: SlotId) {
        if let Ok(mut states) = self.states.lock() {
            states[slot.index()].requests += 1;
        }
    }

    /// @brief Count one completed configuration reload.
    /// @details Complexity: O(1).
    pub fn record_reload(&self) {
        self.reloads.fetch_add(1, Ordering::Relaxed);
    }

    /// @brief Count one completed soft restart.
    /// @details Complexity: O(1).
    pub fn record_soft_restart(&self) {
        self.soft_restarts.fetch_add(1, Ordering::Relaxed);
    }

    /// @brief Completed configuration reloads.
    /// @return Reload count.
    #[must_use]
    pub fn reloads(&self) -> u64 {
        self.reloads.load(Ordering::Relaxed)
    }

    /// @brief Completed soft restarts.
    /// @return Soft-restart count.
    #[must_use]
    pub fn soft_restarts(&self) -> u64 {
        self.soft_restarts.load(Ordering::Relaxed)
    }

    /// @brief Copy the status record of every slot.
    /// @details Returns an empty vector on a poisoned lock. Complexity:
    ///          O(number of slots).
    /// @return Records in registry order.
    #[must_use]
    pub fn snapshot(&self) -> Vec<ServiceStatus> {
        self.states
            .lock()
            .map(|states| states.clone())
            .unwrap_or_default()
    }
}

/// @brief Cooperative stop flag shared between the supervisor and one runner thread.
/// @details Clonable; the runner polls `is_stopped` at least once per
///          second (DES-114). Complexity: O(1) per operation.
#[derive(Debug, Clone, Default)]
pub struct StopToken {
    /// @brief Shared flag.
    flag: Arc<AtomicBool>,
}

impl StopToken {
    /// @brief Build a token that is not stopped.
    /// @return New token.
    pub fn new() -> Self {
        Self::default()
    }

    /// @brief Request the stop.
    /// @details Idempotent; visible to every clone.
    pub fn stop(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    /// @brief Report whether the stop was requested.
    /// @return `true` after `stop`.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

/// @brief Effective configuration published to every service.
/// @details Produced by the lifecycle reload pipeline (REQ-058) and read by
///          the REST service through a `RwLock` handle.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveConfig {
    /// @brief Full-schema configuration projection.
    pub schema: Value,
    /// @brief Source file of the projection.
    pub source_path: PathBuf,
    /// @brief Epoch seconds of the load.
    pub loaded_at_epoch: i64,
}

/// @brief Shared handle of the effective configuration.
pub type ConfigHandle = Arc<RwLock<EffectiveConfig>>;

/// @brief Error reported by one runner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    /// @brief The slot is unusable; request the REQ-061 hard restart.
    Fatal(String),
    /// @brief The slot failed; keep the remaining slots running (REQ-066).
    Failure(String),
}

impl fmt::Display for ServiceError {
    /// @brief Render the error text.
    /// @param f Output formatter.
    /// @return `fmt::Result` of the formatter.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServiceError::Fatal(text) => write!(f, "fatal: {text}"),
            ServiceError::Failure(text) => write!(f, "{text}"),
        }
    }
}

/// @brief Per-thread execution context handed to one runner.
/// @details Carries the slot identity, the stop token polled by the runner,
///          and the shared records (status board, logger, configuration
///          handle, system sampler).
#[derive(Debug, Clone)]
pub struct ServiceContext {
    /// @brief Slot executed by the runner.
    pub slot: SlotId,
    /// @brief Stop token of the current run.
    pub stop: StopToken,
    /// @brief Shared status board.
    pub board: Arc<ServiceBoard>,
    /// @brief Shared syslog logger.
    pub logger: Arc<SyslogLogger>,
    /// @brief Shared effective configuration.
    pub configuration: ConfigHandle,
    /// @brief Shared system metrics sampler.
    pub metrics: Arc<Mutex<SystemSampler>>,
    /// @brief Shared per-endpoint TCP-to-RS485 Modbus RTU bus (DES-126, REQ-089).
    pub bus: Arc<ModbusBus>,
}

/// @brief Runner of one registry slot.
/// @details `run` executes until the stop token is set and returns `Ok(())`;
///          the same instance is reused by every start, so a soft restart
///          re-enters `run` with a fresh `ServiceContext`.
pub trait Service: Send + Sync {
    /// @brief Execute the runner loop.
    /// @details MUST poll `context.stop` at least once per second (DES-114)
    ///          and MUST return promptly once it is set.
    /// @param context Execution context of the current run, consumed by the runner.
    /// @return `Ok(())` after a requested stop.
    /// @exception ServiceError::Fatal When the slot cannot serve (REQ-067).
    /// @exception ServiceError::Failure On any other failure (REQ-066).
    fn run(&self, context: ServiceContext) -> Result<(), ServiceError>;
}

/// @brief Outcome of one `Supervisor::stop_all` execution.
/// @details Every runner thread is joined before `stop_all` returns (REQ-056);
///          the members split the threads around the grace deadline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopOutcome {
    /// @brief Threads that exited within the grace period.
    pub joined: usize,
    /// @brief Slots whose thread was still alive at the deadline and was joined after it.
    pub timed_out: Vec<SlotId>,
}

/// @brief Thread of one running slot.
#[derive(Debug)]
struct RunningService {
    /// @brief Stop token handed to the thread.
    stop: StopToken,
    /// @brief Join handle of the thread.
    thread: JoinHandle<()>,
}

/// @brief Supervisor launching and stopping the registry slots.
/// @details Owns the runners and the join handles of the current run; the
///          lifecycle event loop drives `start_all`, `stop_all`, and the
///          soft restart sequence.
pub struct Supervisor {
    /// @brief Shared status board.
    board: Arc<ServiceBoard>,
    /// @brief Shared syslog logger.
    logger: Arc<SyslogLogger>,
    /// @brief Shared effective configuration.
    configuration: ConfigHandle,
    /// @brief Shared system metrics sampler.
    metrics: Arc<Mutex<SystemSampler>>,
    /// @brief Shared per-endpoint TCP-to-RS485 Modbus RTU bus (DES-126, REQ-089).
    bus: Arc<ModbusBus>,
    /// @brief Runner of every slot in registry order; `None` marks a reserved slot.
    runners: [Option<Arc<dyn Service>>; 4],
    /// @brief Running thread of every slot in registry order; `None` when not running.
    handles: [Option<RunningService>; 4],
}

impl Supervisor {
    /// @brief Build a supervisor over the four registry slots.
    /// @details Complexity: O(number of slots).
    /// @param board Shared status board.
    /// @param logger Shared syslog logger.
    /// @param configuration Shared effective configuration.
    /// @param metrics Shared system metrics sampler.
    /// @param runners Runner of every slot in registry order; `None` marks a reserved slot.
    /// @return Supervisor with no running thread.
    pub fn new(
        board: Arc<ServiceBoard>,
        logger: Arc<SyslogLogger>,
        configuration: ConfigHandle,
        metrics: Arc<Mutex<SystemSampler>>,
        runners: [Option<Arc<dyn Service>>; 4],
    ) -> Self {
        Self::with_bus(
            board,
            logger,
            configuration,
            metrics,
            Arc::new(ModbusBus::new()),
            runners,
        )
    }

    /// @brief Build a supervisor over the four registry slots with an explicit shared `ModbusBus`.
    /// @details Complexity: O(number of slots).
    /// @param board Shared status board.
    /// @param logger Shared syslog logger.
    /// @param configuration Shared effective configuration.
    /// @param metrics Shared system metrics sampler.
    /// @param bus Shared TCP-to-RS485 Modbus RTU bus.
    /// @param runners Runner of every slot in registry order; `None` marks a reserved slot.
    /// @return Supervisor with no running thread.
    pub fn with_bus(
        board: Arc<ServiceBoard>,
        logger: Arc<SyslogLogger>,
        configuration: ConfigHandle,
        metrics: Arc<Mutex<SystemSampler>>,
        bus: Arc<ModbusBus>,
        runners: [Option<Arc<dyn Service>>; 4],
    ) -> Self {
        Self {
            board,
            logger,
            configuration,
            metrics,
            bus,
            runners,
            handles: [None, None, None, None],
        }
    }

    /// @brief Start every implemented slot.
    /// @details Reserved slots receive the `Reserved` state; a slot with a
    ///          runner that is not running spawns one named thread
    ///          (`eastronsdmmonitor/<id>`) executing `supervise_runner`; a
    ///          slot already running stays untouched; a spawn failure marks
    ///          the slot `Failed`. Complexity: O(number of slots).
    pub fn start_all(&mut self) {
        self.start_slots(&SlotId::ALL);
    }

    /// @brief Start the specified registry slots.
    /// @details Starts each listed slot that is not already running; reserved
    ///          slots receive the `Reserved` state and already-running slots
    ///          stay untouched. Complexity: O(slots.len()) plus thread spawns.
    /// @param slots Ordered slice of slots to start.
    /// @satisfies REQ-055 REQ-131
    pub fn start_slots(&mut self, slots: &[SlotId]) {
        for &slot in slots {
            self.start(slot);
        }
    }

    /// @brief Start one slot.
    /// @details Complexity: O(1) plus the thread spawn.
    /// @param slot Slot to start.
    fn start(&mut self, slot: SlotId) {
        let index = slot.index();
        let Some(runner) = self.runners[index].clone() else {
            self.board
                .set_state(slot, ServiceState::Reserved, slot.detail());
            return;
        };
        if self.handles[index].is_some() {
            return;
        }
        let stop = StopToken::new();
        let context = ServiceContext {
            slot,
            stop: stop.clone(),
            board: Arc::clone(&self.board),
            logger: Arc::clone(&self.logger),
            configuration: Arc::clone(&self.configuration),
            metrics: Arc::clone(&self.metrics),
            bus: Arc::clone(&self.bus),
        };
        self.board.set_state(slot, ServiceState::Starting, "");
        let thread = thread::Builder::new()
            .name(format!("eastronsdmmonitor/{}", slot.id()))
            .spawn(move || supervise_runner(runner, context));
        match thread {
            Ok(thread) => self.handles[index] = Some(RunningService { stop, thread }),
            Err(error) => {
                let detail = format!("cannot spawn the runner thread: {error}");
                self.board.set_state(slot, ServiceState::Failed, &detail);
                self.logger
                    .error(&format!("service {} {detail}", slot.id()));
            }
        }
    }

    /// @brief Stop every running slot, joining every runner thread and closing the shared `ModbusBus`.
    /// @details Delegates thread shutdown to `stop_slots` over `SlotId::ALL` and
    ///          closes all shared Modbus TCP sessions afterwards (REQ-056).
    ///          Complexity: O(number of slots) plus the longest runner exit.
    /// @param grace Shared deadline of the expected runner exits.
    /// @return Threads joined within the grace period and the slots joined after it.
    pub fn stop_all(&mut self, grace: Duration) -> StopOutcome {
        let outcome = self.stop_slots(&SlotId::ALL, grace);
        self.bus.close_all();
        outcome
    }

    /// @brief Stop the specified running slots softly, joining every listed runner thread.
    /// @details Sets the stop token of every listed running slot and marks each
    ///          `Stopping`, then joins each thread under one shared grace deadline
    ///          (REQ-056). Leaves unlisted slots and the shared `ModbusBus` untouched
    ///          so live listener rebinds do not disrupt `data-capture-monitoring` or
    ///          `alerting` (REQ-131). Complexity: O(slots.len()) plus the longest
    ///          stopped runner exit.
    /// @param slots Slots to stop.
    /// @param grace Shared deadline of the expected runner exits.
    /// @return Threads joined within the grace period and the slots joined after it.
    /// @satisfies REQ-056 REQ-131
    pub fn stop_slots(&mut self, slots: &[SlotId], grace: Duration) -> StopOutcome {
        let deadline = Instant::now() + grace;
        for &slot in slots {
            if let Some(running) = &self.handles[slot.index()] {
                running.stop.stop();
                self.board
                    .set_state(slot, ServiceState::Stopping, "stop requested");
            }
        }
        let mut outcome = StopOutcome {
            joined: 0,
            timed_out: Vec::new(),
        };
        for &slot in slots {
            let Some(running) = self.handles[slot.index()].take() else {
                continue;
            };
            let waiter = JoinWaiter::start(running.thread);
            if waiter.wait_until(deadline) {
                outcome.joined += 1;
            } else {
                outcome.timed_out.push(slot);
                self.logger.error(&format!(
                    "service {} runner thread exceeded the {} second grace period; waiting for its exit",
                    slot.id(),
                    grace.as_secs()
                ));
                waiter.join();
            }
        }
        outcome
    }

    /// @brief Report whether one slot holds a running thread.
    /// @details Complexity: O(1).
    /// @param slot Slot to inspect.
    /// @return `true` when the slot holds a join handle.
    #[must_use]
    pub fn is_running(&self, slot: SlotId) -> bool {
        self.handles[slot.index()].is_some()
    }
}

/// @brief Thread body of one runner.
/// @details Publishes `Running`, executes `Service::run`, and maps the
///          outcome onto the board: `Ok` -> `Stopped`; `Failure` -> `Failed`
///          plus an error log; `Fatal` -> `Failed`, an error log, and a
///          process-directed `SIGUSR2` (REQ-067). The arming guard
///          `UnreportedExit` marks `Failed` when the runner panics, because
///          its drop runs during the unwinding. Complexity: O(runner
///          lifetime).
/// @param runner Shared runner of the slot.
/// @param context Execution context of the current run.
fn supervise_runner(runner: Arc<dyn Service>, context: ServiceContext) {
    let slot = context.slot;
    let board = Arc::clone(&context.board);
    let logger = Arc::clone(&context.logger);
    let mut guard = UnreportedExit {
        board: Arc::clone(&board),
        logger: Arc::clone(&logger),
        slot,
        armed: true,
    };
    board.set_state(slot, ServiceState::Running, "");
    let outcome = runner.run(context);
    guard.armed = false;
    match outcome {
        Ok(()) => board.set_state(slot, ServiceState::Stopped, ""),
        Err(ServiceError::Failure(text)) => {
            board.set_state(slot, ServiceState::Failed, &text);
            logger.error(&format!("service {} failed: {text}", slot.id()));
        }
        Err(ServiceError::Fatal(text)) => {
            board.set_state(slot, ServiceState::Failed, &text);
            logger.error(&format!(
                "service {} failed fatally: {text}; requesting a hard restart",
                slot.id()
            ));
            request_hard_restart();
        }
    }
}

/// @brief Arming guard marking a slot `Failed` when its runner never reports.
/// @details Dropped while `armed` during a panic unwinding.
#[derive(Debug)]
struct UnreportedExit {
    /// @brief Board receiving the `Failed` state.
    board: Arc<ServiceBoard>,
    /// @brief Logger receiving the error record.
    logger: Arc<SyslogLogger>,
    /// @brief Slot of the runner.
    slot: SlotId,
    /// @brief `true` until the runner reported its outcome.
    armed: bool,
}

impl Drop for UnreportedExit {
    /// @brief Publish the panic outcome when the guard is still armed.
    fn drop(&mut self) {
        if self.armed {
            self.board
                .set_state(self.slot, ServiceState::Failed, "runner panicked");
            self.logger.error(&format!(
                "service {} failed: runner panicked",
                self.slot.id()
            ));
        }
    }
}

/// @brief Waiter joining one runner thread and signalling its completion.
/// @details `JoinHandle` offers no timed join, so a detached waiter thread owns
///          the handle, joins it, and signals through a channel; the supervisor
///          waits on the channel with the shared deadline and, after the
///          deadline, without any bound.
#[derive(Debug)]
struct JoinWaiter {
    /// @brief Receiver of the completion signal.
    completed: Receiver<()>,
}

impl JoinWaiter {
    /// @brief Start the waiter of one runner thread.
    /// @details Spawns a detached thread joining `thread`; the runner is joined
    ///          exactly once, whatever the supervisor decides afterwards.
    ///          Complexity: O(1).
    /// @param thread Handle of the runner thread, consumed.
    /// @return Waiter of the completion.
    fn start(thread: JoinHandle<()>) -> Self {
        let (sender, completed) = mpsc::channel();
        thread::spawn(move || {
            let _ = thread.join();
            let _ = sender.send(());
        });
        Self { completed }
    }

    /// @brief Wait for the completion until one deadline.
    /// @details Complexity: O(remaining time).
    /// @param deadline Instant after which the wait ends without a completion.
    /// @return `true` when the thread exited before the deadline.
    fn wait_until(&self, deadline: Instant) -> bool {
        let remaining = deadline.saturating_duration_since(Instant::now());
        matches!(self.completed.recv_timeout(remaining), Ok(()))
    }

    /// @brief Wait for the completion without any bound.
    /// @details Complexity: O(exit delay of the runner).
    fn join(&self) {
        let _ = self.completed.recv();
    }
}

/// @brief Request the hard restart by sending `SIGUSR2` to the own process.
/// @details The signal is process-directed; only the main thread receives it
///          because every runner thread blocks the lifecycle set (DES-116),
///          and it stays pending while the main thread still blocks it.
#[cfg(unix)]
pub(crate) fn request_hard_restart() {
    // SAFETY: `kill` with a positive process identifier sends a signal and has
    // no memory-safety preconditions.
    unsafe {
        libc::kill(libc::getpid(), libc::SIGUSR2);
    }
}

/// @brief Request the hard restart.
/// @details Non-UNIX fallback without signal delivery; the failure log
///          remains the only record.
#[cfg(not(unix))]
pub(crate) fn request_hard_restart() {}
