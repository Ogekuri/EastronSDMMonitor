//! @file capture.rs
//! @brief `data-capture-monitoring` registry slot: persistent endpoint sessions, scheduled acquisition, and read-only publication.
//! @details One runner thread (`Capture`) owns every sensor connection and the reading history:
//!          at start it restores the committed shards (REQ-094), applies the retention window
//!          (REQ-092), and publishes the latest known sample per configured meter so the REST
//!          service answers before the first acquisition (REQ-095). Each scheduler iteration
//!          re-reads the effective configuration, sweeps every configured device in order on one
//!          persistent TCP session per endpoint (REQ-087, REQ-089), inserts the raw values, and
//!          publishes a materialized JSON view on the shared board; a transport or framing failure
//!          discards the session of that endpoint, records the error text, and leaves the last
//!          sample in place. Checkpoints reach disk on the configured period and once more at a
//!          cooperative stop (REQ-093). The view carries per-meter values in display units, the
//!          additive totals across meters, and the unit labels consumed by the status
//!          application (REQ-096, REQ-097). Complexity: O(devices x metrics) per sweep,
//!          O(records of dirty shards) per checkpoint.
//! @satisfies DES-113 REQ-087 REQ-088 REQ-089 REQ-092 REQ-093 REQ-094 REQ-095 REQ-097

use super::history::{cutoff, Device, History, Values};
use super::meter::{read_metric, METRICS};
use super::supervisor::{Service, ServiceContext, ServiceError, StopToken};
use crate::eastronsdmmonitor::{config, version_check};
use serde_json::json;
use std::collections::BTreeMap;
use std::io;
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// @brief Connection budget of one endpoint session establishment.
/// @details Bounded so an unreachable gateway delays one sweep by less than one poll period.
pub const CONNECT_TIMEOUT: Duration = Duration::from_millis(650);
/// @brief Write budget of one request frame.
pub const WRITE_TIMEOUT: Duration = Duration::from_millis(150);
/// @brief Scheduler tick: the stop token is observed at least this often (DES-114).
pub const TICK: Duration = Duration::from_millis(100);
/// @brief Path of the history directory relative to the home directory.
pub const HISTORY_DIR: &str = ".local/share/eastronsdmmonitor/history";

/// @brief Runner of the `data-capture-monitoring` slot; stateless, every run rebuilds its sessions.
pub struct Capture;

/// @brief Validated effective capture settings of one scheduler iteration.
/// @details Decoded from the full-schema configuration projection, so schema defaults apply
///          when the file omits a parameter (REQ-088). Equality drives the reconfiguration
///          check of the loop.
#[derive(PartialEq)]
struct Settings {
    /// @brief Ordered endpoint and unit pairs (REQ-087).
    devices: Vec<Device>,
    /// @brief Monotonic polling period (REQ-088).
    poll: Duration,
    /// @brief Monotonic checkpoint period (REQ-093).
    save: Duration,
    /// @brief Retention width in calendar months (REQ-092).
    months: u16,
}

impl Settings {
    /// @brief Decode the capture settings from the effective configuration.
    /// @details Reads the `capture` section of the full-schema projection under the
    ///          configuration lock; a missing or invalid member yields `ServiceError::Failure`
    ///          (the schema validation upstream makes this unreachable for persisted files).
    ///          Complexity: O(number of devices).
    /// @param context Execution context holding the configuration handle.
    /// @return Decoded settings.
    /// @exception ServiceError::Failure On a poisoned configuration lock or an invalid member.
    /// @satisfies REQ-087 REQ-088 REQ-092 REQ-093
    fn load(context: &ServiceContext) -> Result<Self, ServiceError> {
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
        Ok(Self {
            devices: config::parse_meters(capture["devices"].as_str().ok_or_else(invalid)?)
                .ok_or_else(invalid)?,
            poll: Duration::from_secs(u64::from(number("poll-seconds")?)),
            save: Duration::from_secs(u64::from(number("save-seconds")?)),
            months: number("retention-months")?,
        })
    }
}

/// @brief Acquire the full metric sweep of one device on the shared session of its endpoint.
/// @details Connects on first use and keeps the session in `streams`; every metric is read in
///          `METRICS` order, an unavailable quantity stays NaN, and the stop token is observed
///          between transactions. A framing or transport failure removes the session so the next
///          sweep reconnects (REQ-089). Complexity: O(metrics) per device.
/// @param device Endpoint and unit to read.
/// @param streams Session per endpoint, mutated on connect and on failure.
/// @param stop Cooperative stop token of the runner.
/// @return Raw values in `METRICS` order; NaN marks an unavailable quantity.
/// @exception io::Error `Interrupted` on a requested stop, or the first transaction failure.
/// @satisfies REQ-089 REQ-091
fn acquire(
    device: Device,
    streams: &mut BTreeMap<SocketAddr, TcpStream>,
    stop: &StopToken,
) -> io::Result<Values> {
    let (endpoint, unit) = device;
    if let std::collections::btree_map::Entry::Vacant(entry) = streams.entry(endpoint) {
        let stream = TcpStream::connect_timeout(&endpoint, CONNECT_TIMEOUT)?;
        stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
        stream.set_nodelay(true)?;
        entry.insert(stream);
    }
    let mut values = [f32::NAN; METRICS.len()];
    let stream = streams.get_mut(&endpoint).expect("session inserted");
    for (value, metric) in values.iter_mut().zip(METRICS) {
        if stop.is_stopped() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        match read_metric(stream, unit, metric.0) {
            Ok(Some(raw)) => *value = raw,
            Ok(None) => (),
            Err(e) => {
                streams.remove(&endpoint);
                return Err(e);
            }
        }
    }
    Ok(values)
}

/// @brief Publish the REST projection of the retained readings on the shared board.
/// @details One row per configured device in configuration order: `id` (`endpoint/unit`),
///          `epoch` of the latest sample (JSON `null` before the first sample), `error` text of
///          the last failed sweep, and `values` in display units (JSON `null` for an unavailable
///          quantity; a measured zero stays `0`). `totals` sums the additive quantities over the
///          latest samples and yields `null` when any contributor is missing or no device is
///          configured; `units` maps every quantity to its label (REQ-095, REQ-097). A poisoned
///          board lock skips the publication. Complexity: O(devices x metrics).
/// @param context Execution context holding the board.
/// @param devices Configured devices in order.
/// @param history Retained readings.
/// @param errors Last acquisition error per device.
/// @satisfies REQ-095 REQ-097
fn publish(
    context: &ServiceContext,
    devices: &[Device],
    history: &History,
    errors: &BTreeMap<Device, String>,
) {
    let mut sums = [Some(0.0); METRICS.len()];
    let mut rows = Vec::new();
    for &device in devices {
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
        rows.push(json!({"id":format!("{}/{}", device.0, device.1), "epoch":sample.map(|s| s.0), "error":errors.get(&device), "values":metrics}));
    }
    let mut totals = serde_json::Map::new();
    let mut units = serde_json::Map::new();
    for (i, (_, name, unit, _, additive)) in METRICS.iter().enumerate() {
        units.insert((*name).into(), json!(unit));
        if *additive {
            totals.insert(
                (*name).into(),
                json!(sums[i].filter(|_| !devices.is_empty())),
            );
        }
    }
    if let Ok(mut view) = context.board.meters.lock() {
        *view = json!({"devices":rows, "totals":totals, "units":units});
    }
}

impl Service for Capture {
    /// @brief Restore, expire, poll, publish, and checkpoint until the stop token is set.
    /// @details Sequence: load the history under `$HOME/<HISTORY_DIR>`; expire and publish once
    ///          before the loop; then every tick re-read the settings (a change drops the sessions
    ///          and errors of removed endpoints and restarts the schedule), sweep all devices when
    ///          the poll period elapsed, publish, and checkpoint when the save period elapsed
    ///          (a checkpoint failure is logged and retried at the next period; a stop requested
    ///          during a checkpoint aborts it before the next shard). The loop sleeps `TICK`
    ///          between iterations, so the stop token is observed at least ten times per second;
    ///          the history load and the periodic checkpoint also observe it between two shard
    ///          files, and one meter transaction is bounded by `TRANSACTION_TIMEOUT` (DES-114).
    ///          On stop the remaining dirty shards are committed; a failure of the final commit
    ///          or of the initial load is `ServiceError::Failure`, a stop requested during the
    ///          load yields `Ok(())`.
    ///          Complexity: O(process lifetime).
    /// @param context Execution context of the current run, consumed by the runner.
    /// @return `Ok(())` after a requested stop with a clean final checkpoint.
    /// @exception ServiceError::Failure On an unresolvable home directory, an unreadable or
    ///            malformed history directory, an invalid configuration, or a failed final commit.
    /// @satisfies REQ-088 REQ-089 REQ-092 REQ-093 REQ-094 DES-114
    fn run(&self, context: ServiceContext) -> Result<(), ServiceError> {
        let home =
            std::env::home_dir().ok_or_else(|| ServiceError::Failure("home unavailable".into()))?;
        let dir = home.join(HISTORY_DIR);
        let failure = |e: io::Error| ServiceError::Failure(format!("meter history: {e}"));
        let mut settings = Settings::load(&context)?;
        let mut history = match History::load(&dir, &context.stop) {
            Ok(history) => history,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => return Ok(()),
            Err(e) => return Err(failure(e)),
        };
        let mut streams = BTreeMap::new();
        let mut errors = BTreeMap::new();
        let mut next = Instant::now();
        let mut saved = next;
        history.expire(cutoff(version_check::now_epoch(), settings.months));
        publish(&context, &settings.devices, &history, &errors);
        while !context.stop.is_stopped() {
            let effective = Settings::load(&context)?;
            if effective != settings {
                settings = effective;
                streams.retain(|socket, _| settings.devices.iter().any(|d| d.0 == *socket));
                errors.retain(|d, _| settings.devices.contains(d));
                next = Instant::now();
            }
            if Instant::now() >= next {
                next = Instant::now() + settings.poll;
                history.expire(cutoff(version_check::now_epoch(), settings.months));
                for &device in &settings.devices {
                    if context.stop.is_stopped() {
                        break;
                    }
                    match acquire(device, &mut streams, &context.stop) {
                        Ok(values) => {
                            history.insert(device, (version_check::now_epoch(), values));
                            errors.remove(&device);
                        }
                        Err(e) => {
                            errors.insert(device, e.to_string());
                        }
                    }
                }
                publish(&context, &settings.devices, &history, &errors);
            }
            if saved.elapsed() >= settings.save {
                if let Err(e) = history.save(&dir, &context.stop) {
                    if e.kind() != io::ErrorKind::Interrupted {
                        context.logger.error(&format!("meter checkpoint: {e}"));
                    }
                    saved = Instant::now();
                }
            }
            std::thread::sleep(TICK);
        }
        history.commit(&dir).map_err(failure)
    }
}
