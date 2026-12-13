//! @brief Persistent endpoint sessions, scheduled capture and read-only publication.
//! @satisfies DES-113 REQ-087 REQ-088 REQ-089 REQ-095 REQ-097
use super::history::{cutoff, Device, History, Values};
use super::meter::{read_metric, METRICS};
use super::supervisor::{Service, ServiceContext, ServiceError, StopToken};
use crate::eastronsdmmonitor::{config, version_check};
use serde_json::json;
use std::collections::BTreeMap;
use std::io;
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// @brief Registry runner owning all sensor I/O; REST receives only a materialized view.
pub struct Capture;

/// @brief Validated effective settings for one scheduler iteration.
#[derive(PartialEq)]
struct Settings {
    /// @brief Ordered endpoint and unit pairs.
    devices: Vec<Device>,
    /// @brief Monotonic polling period.
    poll: Duration,
    /// @brief Monotonic checkpoint period.
    save: Duration,
    /// @brief Retention width in calendar months.
    months: u16,
}

impl Settings {
    /// @brief Decode the validated full-schema projection including schema defaults.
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

/// @brief Acquire one sweep on a shared endpoint stream; discard desynchronized sessions on error.
fn acquire(
    device: Device,
    streams: &mut BTreeMap<SocketAddr, TcpStream>,
    stop: &StopToken,
) -> io::Result<Values> {
    let (endpoint, unit) = device;
    if let std::collections::btree_map::Entry::Vacant(entry) = streams.entry(endpoint) {
        let stream = TcpStream::connect_timeout(&endpoint, Duration::from_millis(650))?;
        stream.set_write_timeout(Some(Duration::from_millis(150)))?;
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

/// @brief Build the bounded REST projection; missing contributors propagate null, never zero.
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
    /// @brief Restore, expire, poll, publish and checkpoint; flush once more before a cooperative stop.
    fn run(&self, context: ServiceContext) -> Result<(), ServiceError> {
        let home =
            std::env::home_dir().ok_or_else(|| ServiceError::Failure("home unavailable".into()))?;
        let dir = home.join(".local/share/eastronsdmmonitor/history");
        let failure = |e: io::Error| ServiceError::Failure(format!("meter history: {e}"));
        let mut settings = Settings::load(&context)?;
        let mut history = History::load(&dir).map_err(failure)?;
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
                if let Err(e) = history.save(&dir) {
                    context.logger.error(&format!("meter checkpoint: {e}"));
                }
                saved = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        history.save(&dir).map_err(failure)
    }
}
