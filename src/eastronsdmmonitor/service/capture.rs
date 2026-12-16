//! @file capture.rs
//! @brief `data-capture-monitoring` registry slot: shared-bus meter acquisition, configurable history persistence, and read-only publication.
//! @details One runner thread (`Capture`) owns the meter polling schedule and
//!          reading history while sharing persistent TCP-to-RS485 gateway
//!          sessions through `ServiceContext::bus` (REQ-089, DES-126): at start
//!          it resolves `capture:data-dir` (defaulting to
//!          `$HOME/.cache/eastronsdmmonitor`, REQ-098), restores the committed
//!          shards (REQ-094), applies the retention window (REQ-092), and
//!          publishes the latest known sample per configured meter plus the
//!          combined active power total for `alerting` before the first
//!          acquisition (REQ-095, REQ-099). Each scheduler iteration re-reads
//!          the effective configuration (hot-reloading `data-dir` by committing
//!          dirty shards before switching directories, REQ-098), sweeps every
//!          configured device in order on the shared bus (REQ-087, REQ-089),
//!          inserts the raw values, and publishes the JSON view on the shared
//!          board. Checkpoints reach disk on the configured `save-seconds`
//!          period, resetting the checkpoint timer after every save attempt
//!          (REQ-093), and once more at a cooperative stop. Complexity:
//!          O(devices x metrics) per sweep, O(records of dirty shards) per
//!          checkpoint.
//! @satisfies DES-113 DES-126 REQ-087 REQ-088 REQ-089 REQ-092 REQ-093 REQ-094 REQ-095 REQ-097 REQ-098 REQ-112

use super::bus::ModbusBus;
use super::history::{cutoff, write_dirty_snapshots, Device, History, Values};
use super::meter::METRICS;
use super::supervisor::{Service, ServiceContext, ServiceError, SlotId, StopToken};
use super::syslog::{DebugSection, SyslogLogger};
use crate::eastronsdmmonitor::config::{self, ConfiguredMeter};
use crate::eastronsdmmonitor::version_check;
use serde_json::json;
use std::collections::BTreeMap;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::{Duration, Instant};

/// @brief Connection budget of one endpoint session establishment (re-exported for compatibility).
pub const CONNECT_TIMEOUT: Duration = super::bus::CONNECT_TIMEOUT;
/// @brief Write budget of one request frame (re-exported for compatibility).
pub const WRITE_TIMEOUT: Duration = super::bus::WRITE_TIMEOUT;
/// @brief Scheduler tick: the stop token is observed at least this often (DES-114).
pub const TICK: Duration = Duration::from_millis(100);
/// @brief Default history directory path relative to the home directory (REQ-098).
pub const HISTORY_DIR: &str = ".cache/eastronsdmmonitor";

/// @brief Index of `Active power` inside `METRICS` (used to publish combined power for alerting).
const ACTIVE_POWER_METRIC_INDEX: usize = 2;

/// @brief Runner of the `data-capture-monitoring` slot; stateless, every run rebuilds its schedule.
pub struct Capture;

/// @brief Validated effective capture settings of one scheduler iteration.
/// @details Decoded from the full-schema configuration projection, so schema defaults apply
///          when the file omits a parameter (REQ-088, REQ-098). Equality drives the
///          reconfiguration check of the loop.
#[derive(PartialEq)]
struct Settings {
    /// @brief Ordered configured meters with optional labels (REQ-087).
    meters: Vec<ConfiguredMeter>,
    /// @brief Monotonic polling period (REQ-088).
    poll: Duration,
    /// @brief Monotonic checkpoint period (REQ-093).
    save: Duration,
    /// @brief Retention width in calendar months (REQ-092).
    months: u16,
    /// @brief Resolved history database directory path (REQ-098).
    data_dir: PathBuf,
    /// @brief Optional RS-485 physical alarm endpoint retained alongside meter endpoints.
    alarm_endpoint: Option<SocketAddr>,
}

impl Settings {
    /// @brief Decode the capture settings from the effective configuration.
    /// @details Reads the `capture` section (and the alarm gateway endpoint from
    ///          `alerting`) under the configuration lock; a missing or invalid member
    ///          yields `ServiceError::Failure`. Complexity: O(number of devices).
    /// @param context Execution context holding the configuration handle.
    /// @param home Resolved user home directory for `~/` expansion (REQ-098).
    /// @return Decoded settings.
    /// @exception ServiceError::Failure On a poisoned configuration lock or an invalid member.
    /// @satisfies REQ-087 REQ-088 REQ-092 REQ-093 REQ-098
    fn load(context: &ServiceContext, home: &Path) -> Result<Self, ServiceError> {
        let config = context
            .configuration
            .read()
            .map_err(|_| ServiceError::Failure("configuration lock poisoned".into()))?;
        let capture = &config.schema["capture"];
        let invalid = || ServiceError::Failure("invalid capture configuration".into());
        let number = |name: &str| {
            capture[name]
                .as_str()
                .and_then(|v| v.parse::<u16>().ok())
                .ok_or_else(invalid)
        };
        let raw_dir = capture["data-dir"]
            .as_str()
            .filter(|value| config::validate_data_dir(value))
            .ok_or_else(invalid)?;
        let alarm_endpoint = config.schema["alerting"]["alarm-device"]
            .as_str()
            .and_then(config::parse_device)
            .flatten()
            .map(|(endpoint, _)| endpoint);
        Ok(Self {
            meters: config::parse_meters_with_labels(
                capture["devices"].as_str().ok_or_else(invalid)?,
            )
            .ok_or_else(invalid)?,
            poll: Duration::from_secs(u64::from(number("poll-seconds")?)),
            save: Duration::from_secs(u64::from(number("save-seconds")?)),
            months: number("retention-months")?,
            data_dir: config::resolve_data_dir(home, raw_dir),
            alarm_endpoint,
        })
    }

    /// @brief Collect every active gateway socket address across meters and the physical alarm.
    /// @return Endpoints whose shared TCP sessions must remain open.
    fn active_endpoints(&self) -> Vec<SocketAddr> {
        let mut endpoints: Vec<SocketAddr> = self.meters.iter().map(|m| m.socket).collect();
        if let Some(alarm_endpoint) = self.alarm_endpoint {
            if !endpoints.contains(&alarm_endpoint) {
                endpoints.push(alarm_endpoint);
            }
        }
        endpoints
    }
}

/// @brief Resolve the user home directory from `$HOME`, falling back to `std::env::home_dir`.
/// @details Matches `lifecycle.rs`, `pid_file.rs`, and `core.rs`. Complexity: O(1).
/// @return Resolved home directory path, or `None` when unavailable.
fn resolve_home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(std::env::home_dir)
}

/// @brief Acquire the full metric sweep of one device over the shared per-endpoint Modbus bus.
/// @details Reads every metric in `METRICS` order through `ModbusBus::read_metric_with_stop`,
///          observing `stop` between transactions and across any bounded single retry so an
///          alerting coil write on the same gateway can interleave between individual frames
///          (REQ-089, DES-126) and a single transient FC04 failure recovers without discarding
///          metrics already acquired in the current sweep (REQ-089, DES-114). Complexity:
///          O(metrics) per device.
/// @param device Endpoint and unit to read.
/// @param bus Shared Modbus RTU bus owning the single TCP session per endpoint.
/// @param stop Cooperative stop token of the runner.
/// @param logger Logger receiving `DebugSection::Modbus` traces.
/// @return Raw values in `METRICS` order; NaN marks an unavailable quantity.
/// @exception io::Error `Interrupted` on a requested stop, or the first unrecovered failure.
/// @satisfies DES-114 DES-126 REQ-089 REQ-091
fn acquire(
    device: Device,
    bus: &ModbusBus,
    stop: &StopToken,
    logger: &SyslogLogger,
) -> io::Result<Values> {
    let (endpoint, unit) = device;
    let mut values = [f32::NAN; METRICS.len()];
    for (value, metric) in values.iter_mut().zip(METRICS) {
        if stop.is_stopped() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        if let Some(raw) = bus.read_metric_with_stop(endpoint, unit, metric.0, stop, logger)? {
            *value = raw;
        }
    }
    Ok(values)
}

/// @brief Publish the REST projection of the retained readings and combined active power on the shared board.
/// @details One row per configured device in configuration order: `id` (`endpoint/unit`),
///          `label` (optional configured string or JSON `null`),
///          `epoch` of the latest sample (JSON `null` before the first sample), `error` text of
///          the last failed sweep, and `values` in display units (JSON `null` for an unavailable
///          quantity; a measured zero stays `0`). `totals` sums the additive quantities over the
///          latest samples and yields `null` when any contributor is missing or no device is
///          configured; `units` maps every quantity to its label (REQ-095, REQ-097). Also updates
///          `ServiceBoard::total_active_power` so the `alerting` slot reads the exact combined
///          active power without re-parsing JSON (REQ-099). Complexity: O(devices x metrics).
/// @param context Execution context holding the board.
/// @param meters Configured meters in order (with optional labels).
/// @param history Retained readings.
/// @param errors Last acquisition error per device.
/// @satisfies REQ-087 REQ-095 REQ-097 REQ-099
fn publish(
    context: &ServiceContext,
    meters: &[ConfiguredMeter],
    history: &History,
    errors: &BTreeMap<Device, String>,
) {
    let mut sums = [Some(0.0); METRICS.len()];
    let mut rows = Vec::new();
    for meter in meters {
        let device = (meter.socket, meter.unit);
        let sample = history.latest(device);
        let mut metrics = serde_json::Map::new();
        for (i, (_, name, _, scale, _)) in METRICS.iter().enumerate() {
            let value = sample
                .map(|row| row.1[i])
                .filter(|v| v.is_finite())
                .map(|v| f64::from(v) * scale);
            metrics.insert((*name).into(), json!(value));
            sums[i] = sums[i].zip(value).map(|(a, b)| a + b);
        }
        rows.push(json!({
            "id": format!("{}/{}", device.0, device.1),
            "label": meter.label,
            "epoch": sample.map(|s| s.0),
            "error": errors.get(&device),
            "values": metrics
        }));
    }
    let mut totals = serde_json::Map::new();
    let mut units = serde_json::Map::new();
    for (i, (_, name, unit, _, additive)) in METRICS.iter().enumerate() {
        units.insert((*name).into(), json!(unit));
        if *additive {
            totals.insert(
                (*name).into(),
                json!(sums[i].filter(|_| !meters.is_empty())),
            );
        }
    }
    let combined_active_power = sums[ACTIVE_POWER_METRIC_INDEX].filter(|_| !meters.is_empty());
    context.board.set_total_active_power(combined_active_power);
    if let Ok(mut view) = context.board.meters.lock() {
        *view = json!({"devices":rows, "totals":totals, "units":units});
    }
}

/// @brief Checkpoint dirty shards from the shared `RwLock<History>` without holding any lock across disk I/O (DES-133).
/// @details Takes a brief read lock to clone dirty shards, writes/fsyncs them lock-free,
///          then takes a brief write lock to mark committed snapshots clean.
///          Complexity: O(records of dirty shards).
/// @param shared Shared history lock.
/// @param dir Target history directory.
/// @param stop Cooperative stop token observed between shard files.
/// @return `Ok(())` when all dirty shards committed cleanly.
/// @exception io::Error `Interrupted` on cooperative stop, or I/O error.
/// @satisfies DES-114 DES-133 REQ-092 REQ-093
fn checkpoint_shared(
    shared: &RwLock<History>,
    dir: &Path,
    stop: &StopToken,
) -> io::Result<()> {
    let snapshots = shared
        .read()
        .map_err(|_| io::Error::other("history lock poisoned"))?
        .snapshot_dirty_shards();
    if snapshots.is_empty() {
        return Ok(());
    }
    let (committed, error) = write_dirty_snapshots(dir, &snapshots, stop);
    if !committed.is_empty() {
        if let Ok(mut guard) = shared.write() {
            guard.mark_snapshots_clean(&committed);
        }
    }
    match error {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

/// @brief Run `History::expire` and immediately checkpoint on disk when retention removed or dirtied shards (REQ-092).
/// @details Logs purged sample/shard counts under `DebugSection::History` and flushes
///          dirty/emptied shards via `checkpoint_shared` without waiting for `capture:save-seconds`.
///          Complexity: O(shards + records of dirtied shards).
/// @param context Execution context holding the shared history, stop token, and logger.
/// @param data_dir Active history directory path.
/// @param months Effective `capture:retention-months` window.
/// @param phase Descriptive phase label (`startup` or `reload`) for debug/error logs.
/// @return `true` when interrupted by `context.stop`, `false` otherwise.
/// @satisfies REQ-092 REQ-093
fn purge_expired_on_disk(
    context: &ServiceContext,
    data_dir: &Path,
    months: u16,
    phase: &str,
) -> bool {
    let expired = context
        .board
        .history
        .write()
        .ok()
        .map(|mut guard| guard.expire(cutoff(version_check::now_epoch(), months)))
        .unwrap_or_default();
    if !expired.any_changed() {
        return false;
    }
    context.logger.debug(DebugSection::History, || {
        format!(
            "{phase} retention purge (months={months}): expired_samples={} dirty_shards={} emptied_shards={}",
            expired.expired_samples, expired.dirty_shards, expired.emptied_shards
        )
    });
    match checkpoint_shared(&context.board.history, data_dir, &context.stop) {
        Ok(()) => {
            context.logger.debug(DebugSection::History, || {
                format!(
                    "{phase} retention purge committed to {}",
                    data_dir.display()
                )
            });
            false
        }
        Err(e) if e.kind() == io::ErrorKind::Interrupted => true,
        Err(e) => {
            context
                .logger
                .error(&format!("meter {phase} retention checkpoint: {e}"));
            false
        }
    }
}

/// @brief Publish the REST projection from the shared `RwLock<History>` under a brief read lock (DES-133).
/// @param context Execution context holding the board.
/// @param meters Configured meters in order (with optional labels).
/// @param errors Last acquisition error per device.
fn publish_shared(
    context: &ServiceContext,
    meters: &[ConfiguredMeter],
    errors: &BTreeMap<Device, String>,
) {
    if let Ok(guard) = context.board.history.read() {
        publish(context, meters, &guard, errors);
    }
}

impl Service for Capture {
    /// @brief Restore, expire, poll, publish, and checkpoint until the stop token is set.
    /// @details Sequence: resolve `capture:data-dir` (default `$HOME/.cache/eastronsdmmonitor`,
    ///          REQ-098), load committed shards into the shared `ServiceBoard::history`
    ///          (DES-133), expire and publish once before the loop; then every tick re-read
    ///          settings (hot-reloading `data-dir` by committing dirty shards lock-free before
    ///          loading the new one), sweep all devices on the shared `ModbusBus` without
    ///          holding any history lock, insert samples under a brief write lock, publish,
    ///          and checkpoint lock-free when the save period elapsed (REQ-093). On stop the
    ///          remaining dirty shards are committed. Complexity: O(process lifetime).
    /// @param context Execution context of the current run, consumed by the runner.
    /// @return `Ok(())` after a requested stop with a clean final checkpoint.
    /// @exception ServiceError::Failure On an unresolvable home directory, an unreadable or
    ///            malformed history directory, an invalid configuration, or a failed final commit.
    /// @satisfies REQ-088 REQ-089 REQ-092 REQ-093 REQ-094 REQ-098 DES-114 DES-126 DES-133
    fn run(&self, context: ServiceContext) -> Result<(), ServiceError> {
        let home =
            resolve_home_dir().ok_or_else(|| ServiceError::Failure("home unavailable".into()))?;
        let failure = |e: io::Error| ServiceError::Failure(format!("meter history: {e}"));
        let mut settings = Settings::load(&context, &home)?;
        context.logger.debug(DebugSection::History, || {
            format!("loading history shards from {}", settings.data_dir.display())
        });
        let loaded = match History::load(&settings.data_dir, &context.stop) {
            Ok(history) => history,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => return Ok(()),
            Err(e) => return Err(failure(e)),
        };
        {
            let mut guard = context
                .board
                .history
                .write()
                .map_err(|_| ServiceError::Failure("history lock poisoned".into()))?;
            *guard = loaded;
        }
        if purge_expired_on_disk(&context, &settings.data_dir, settings.months, "startup") {
            return Ok(());
        }
        let mut errors = BTreeMap::new();
        let mut next = Instant::now();
        let mut saved = next;
        publish_shared(&context, &settings.meters, &errors);
        while !context.stop.is_stopped() {
            let effective = Settings::load(&context, &home)?;
            if effective != settings {
                if effective.data_dir != settings.data_dir {
                    context.logger.debug(DebugSection::History, || {
                        format!(
                            "data-dir changed: committing {} and loading {}",
                            settings.data_dir.display(),
                            effective.data_dir.display()
                        )
                    });
                    if let Err(e) = checkpoint_shared(
                        &context.board.history,
                        &settings.data_dir,
                        &StopToken::new(),
                    ) {
                        context
                            .logger
                            .error(&format!("meter checkpoint before data-dir switch: {e}"));
                    }
                    let reloaded = match History::load(&effective.data_dir, &context.stop) {
                        Ok(loaded) => loaded,
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => return Ok(()),
                        Err(e) => return Err(failure(e)),
                    };
                    if let Ok(mut guard) = context.board.history.write() {
                        *guard = reloaded;
                    }
                }
                settings = effective;
                context.bus.retain_endpoints(&settings.active_endpoints());
                errors.retain(|d, _| settings.meters.iter().any(|m| (m.socket, m.unit) == *d));
                next = Instant::now();
                saved = Instant::now();
                let _ = purge_expired_on_disk(
                    &context,
                    &settings.data_dir,
                    settings.months,
                    "reload",
                );
                publish_shared(&context, &settings.meters, &errors);
            }
            if Instant::now() >= next {
                next = Instant::now() + settings.poll;
                if let Ok(mut guard) = context.board.history.write() {
                    let poll_expired =
                        guard.expire(cutoff(version_check::now_epoch(), settings.months));
                    if poll_expired.any_changed() {
                        context.logger.debug(DebugSection::History, || {
                            format!(
                                "retention expiry (months={}): expired_samples={} dirty_shards={} emptied_shards={}",
                                settings.months,
                                poll_expired.expired_samples,
                                poll_expired.dirty_shards,
                                poll_expired.emptied_shards
                            )
                        });
                    }
                }
                if !settings.meters.is_empty() {
                    context.board.record_request(SlotId::DataCaptureMonitoring);
                }
                for meter in &settings.meters {
                    let device = (meter.socket, meter.unit);
                    if context.stop.is_stopped() {
                        break;
                    }
                    match acquire(device, &context.bus, &context.stop, &context.logger) {
                        Ok(values) => {
                            let epoch = version_check::now_epoch();
                            context.logger.debug(DebugSection::Capture, || {
                                format!(
                                    "sweep {}/{} OK: V={:.1} I={:.2} P={:.1}W",
                                    device.0, device.1, values[0], values[1], values[2]
                                )
                            });
                            if let Ok(mut guard) = context.board.history.write() {
                                guard.insert(device, (epoch, values));
                            }
                            errors.remove(&device);
                        }
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => break,
                        Err(e) => {
                            context.logger.debug(DebugSection::Capture, || {
                                format!("sweep {}/{} error: {e}", device.0, device.1)
                            });
                            errors.insert(device, e.to_string());
                        }
                    }
                }
                publish_shared(&context, &settings.meters, &errors);
            }
            if saved.elapsed() >= settings.save {
                match checkpoint_shared(
                    &context.board.history,
                    &settings.data_dir,
                    &context.stop,
                ) {
                    Ok(()) => {
                        context.logger.debug(DebugSection::History, || {
                            format!(
                                "periodic checkpoint committed to {}",
                                settings.data_dir.display()
                            )
                        });
                        saved = Instant::now();
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(e) => {
                        context.logger.error(&format!("meter checkpoint: {e}"));
                        saved = Instant::now();
                    }
                }
            }
            std::thread::sleep(TICK);
        }
        context.logger.debug(DebugSection::History, || {
            format!(
                "final checkpoint committing to {}",
                settings.data_dir.display()
            )
        });
        checkpoint_shared(
            &context.board.history,
            &settings.data_dir,
            &StopToken::new(),
        )
        .map_err(failure)
    }
}
