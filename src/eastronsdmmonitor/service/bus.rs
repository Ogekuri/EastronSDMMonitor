//! @file bus.rs
//! @brief Shared per-endpoint TCP-to-RS485 Modbus RTU session manager (`ModbusBus`).
//! @details Maintains at most one persistent TCP session per gateway `SocketAddr`
//!          and serializes all Modbus RTU transactions (both meter `0x04` reads
//!          from `data-capture-monitoring` and physical alarm `0x05` writes from
//!          `alerting`) on that single channel (REQ-089, DES-126). Each endpoint
//!          carries its own mutex so independent gateways never block one another,
//!          while devices sharing one TCP-to-RS485 converter strictly interleave
//!          complete frames with a half-duplex turn-around gap (`TURNAROUND_DELAY`).
//!          Any transport or framing error discards the broken session so the next
//!          transaction reconnects cleanly; meter `0x04` reads perform one bounded,
//!          stop-aware retry after a brief RS-485 settle pause (`RETRY_SETTLE_DELAY`)
//!          so a single transient glitch does not abort an entire sweep (REQ-089,
//!          DES-114). Complexity: O(log endpoints) lock lookup plus O(1) per Modbus
//!          transaction.
//! @satisfies DES-114 DES-126 REQ-089 REQ-107 REQ-108 REQ-112

use std::collections::BTreeMap;
use std::io;
use std::net::{SocketAddr, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::meter::{self, COIL_OFF, COIL_ON};
use super::supervisor::StopToken;
use super::syslog::{DebugSection, SyslogLogger};

/// @brief Connection timeout for establishing one TCP-to-RS485 gateway session.
pub const CONNECT_TIMEOUT: Duration = Duration::from_millis(650);

/// @brief Write timeout for transmitting one Modbus RTU request frame.
pub const WRITE_TIMEOUT: Duration = Duration::from_millis(150);

/// @brief Minimum half-duplex RS-485 turn-around silence between consecutive frames on one bus.
pub const TURNAROUND_DELAY: Duration = Duration::from_millis(20);

/// @brief Total attempts (one initial plus one bounded retry) for a meter `0x04` read (REQ-089).
pub const FC04_MAX_ATTEMPTS: usize = 2;

/// @brief RS-485 bus settle silence observed between dropping a failed session and retrying `0x04`.
pub const RETRY_SETTLE_DELAY: Duration = Duration::from_millis(50);

/// @brief Polling slice used while waiting `RETRY_SETTLE_DELAY` so stops cancel promptly (DES-114).
const RETRY_SETTLE_SLICE: Duration = Duration::from_millis(10);

/// @brief Wait for `RETRY_SETTLE_DELAY` while observing `stop` so shutdown stays responsive.
/// @details Sleeps in short `RETRY_SETTLE_SLICE` increments until the settle deadline elapses
///          or `stop` becomes active. Complexity: O(RETRY_SETTLE_DELAY / RETRY_SETTLE_SLICE).
/// @param stop Cooperative stop token checked before and during the settle pause.
/// @return `true` when the full settle pause elapsed; `false` when cancelled by `stop`.
/// @satisfies DES-114 REQ-089
fn wait_retry_settle(stop: &StopToken) -> bool {
    let deadline = Instant::now() + RETRY_SETTLE_DELAY;
    while !stop.is_stopped() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return true;
        }
        thread::sleep(remaining.min(RETRY_SETTLE_SLICE));
    }
    false
}

/// @brief Mutable persistent TCP session of one RS-485 gateway endpoint.
#[derive(Debug, Default)]
struct EndpointSession {
    /// @brief Active persistent TCP stream, or `None` when disconnected.
    stream: Option<TcpStream>,
    /// @brief Monotonic timestamp of the end of the previous transaction on this bus.
    last_activity: Option<Instant>,
}

impl EndpointSession {
    /// @brief Ensure an open TCP stream to `endpoint` exists, connecting lazily when absent.
    /// @details Applies `CONNECT_TIMEOUT`, `WRITE_TIMEOUT`, and `TCP_NODELAY`.
    ///          Complexity: O(1) when already connected.
    /// @param endpoint Gateway TCP socket address.
    /// @param logger Logger receiving `DebugSection::Modbus` connection traces.
    /// @return Mutable reference to the live TCP stream.
    /// @exception io::Error When connection or socket configuration fails.
    fn ensure_connected(
        &mut self,
        endpoint: SocketAddr,
        logger: &SyslogLogger,
    ) -> io::Result<&mut TcpStream> {
        if self.stream.is_none() {
            logger.debug(DebugSection::Modbus, || {
                format!("connecting persistent TCP session to {endpoint}")
            });
            let stream = TcpStream::connect_timeout(&endpoint, CONNECT_TIMEOUT)?;
            stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
            stream.set_nodelay(true)?;
            self.stream = Some(stream);
            logger.debug(DebugSection::Modbus, || {
                format!("connected persistent TCP session to {endpoint}")
            });
        }
        Ok(self.stream.as_mut().expect("session inserted"))
    }

    /// @brief Wait for the remaining RS-485 turn-around silence before transmitting.
    /// @details Prevents overlapping frames on half-duplex RS-485 transceivers when
    ///          switching between slave addresses on the same gateway. Complexity: O(1).
    fn wait_turnaround(&self) {
        if let Some(previous) = self.last_activity {
            let elapsed = previous.elapsed();
            if elapsed < TURNAROUND_DELAY {
                thread::sleep(TURNAROUND_DELAY - elapsed);
            }
        }
    }

    /// @brief Drop the active TCP stream after a framing or transport error.
    /// @details Records `last_activity` so any immediate concurrent transaction on the same
    ///          gateway still observes `TURNAROUND_DELAY` before transmitting.
    fn disconnect(&mut self) {
        self.stream = None;
        self.last_activity = Some(Instant::now());
    }
}

/// @brief Thread-safe pool of single-connection TCP-to-RS485 gateway sessions.
/// @details Shared across the `data-capture-monitoring` and `alerting` runner
///          threads through `ServiceContext::bus` (DES-126, REQ-089).
#[derive(Debug, Default)]
pub struct ModbusBus {
    /// @brief Map from gateway socket address to its serialized session lock.
    endpoints: Mutex<BTreeMap<SocketAddr, Arc<Mutex<EndpointSession>>>>,
}

impl ModbusBus {
    /// @brief Build an empty Modbus bus pool.
    /// @return Pool with no open sessions.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// @brief Look up or create the per-endpoint session lock without holding the outer lock across I/O.
    /// @details Complexity: O(log endpoints).
    /// @param endpoint Gateway socket address.
    /// @return Shared session mutex for `endpoint`.
    /// @exception io::Error When the outer pool mutex is poisoned.
    fn endpoint_session(&self, endpoint: SocketAddr) -> io::Result<Arc<Mutex<EndpointSession>>> {
        let mut map = self
            .endpoints
            .lock()
            .map_err(|_| io::Error::other("modbus bus lock poisoned"))?;
        Ok(Arc::clone(
            map.entry(endpoint)
                .or_insert_with(|| Arc::new(Mutex::new(EndpointSession::default()))),
        ))
    }

    /// @brief Execute a single Modbus RTU input-register read (`0x04`) attempt on the shared endpoint session.
    /// @details Acquires the per-endpoint mutex, enforces `TURNAROUND_DELAY`, connects lazily,
    ///          runs `meter::read_metric`, and disconnects the session on any transport or
    ///          framing failure while keeping the session open on `Ok(Some(_))` and `Ok(None)`
    ///          (valid exception `0x84` or non-finite value, REQ-090). Complexity: O(log endpoints)
    ///          plus one RTU transaction.
    /// @param endpoint Gateway TCP socket address.
    /// @param unit Modbus slave unit address (1..=247).
    /// @param register Input-register address of the quantity.
    /// @param logger Logger receiving `DebugSection::Modbus` diagnostic traces.
    /// @return `Ok(Some(value))` on finite reading, `Ok(None)` on exception/NaN, or `Err`.
    /// @exception io::Error On connect, timeout, framing, CRC, or lock error.
    /// @satisfies DES-126 REQ-089 REQ-090 REQ-112
    fn read_metric_once(
        &self,
        endpoint: SocketAddr,
        unit: u8,
        register: u16,
        logger: &SyslogLogger,
    ) -> io::Result<Option<f32>> {
        let slot = self.endpoint_session(endpoint)?;
        let mut session = slot
            .lock()
            .map_err(|_| io::Error::other("modbus endpoint lock poisoned"))?;
        session.wait_turnaround();
        let stream = match session.ensure_connected(endpoint, logger) {
            Ok(stream) => stream,
            Err(error) => {
                logger.debug(DebugSection::Modbus, || {
                    format!("connect failed for {endpoint} (unit {unit}): {error}")
                });
                return Err(error);
            }
        };
        let result = meter::read_metric(stream, unit, register);
        session.last_activity = Some(Instant::now());
        match result {
            Ok(value) => {
                logger.debug(DebugSection::Modbus, || {
                    format!("FC04 {endpoint}/{unit} reg {register:#06x} -> {value:?}")
                });
                Ok(value)
            }
            Err(error) => {
                logger.debug(DebugSection::Modbus, || {
                    format!(
                        "FC04 {endpoint}/{unit} reg {register:#06x} failed ({error}); dropping session"
                    )
                });
                session.disconnect();
                Err(error)
            }
        }
    }

    /// @brief Execute one Modbus RTU input-register read (`0x04`) with bounded stop-aware retry.
    /// @details Serializes with any concurrent meter or alarm transaction targeting `endpoint`
    ///          (DES-126). On a transport or framing failure, disconnects the broken session,
    ///          checks `stop`, waits `RETRY_SETTLE_DELAY` in stop-responsive slices (DES-114),
    ///          reconnects lazily, and retries once (`FC04_MAX_ATTEMPTS = 2`, REQ-089). Valid
    ///          Modbus exception replies (`0x84`) and non-finite payloads return `Ok(None)`
    ///          immediately without disconnecting or retrying (REQ-090). Retry events are logged
    ///          under `DebugSection::Modbus` (REQ-112). Complexity: O(log endpoints) plus at
    ///          most `FC04_MAX_ATTEMPTS` RTU transactions.
    /// @param endpoint Gateway TCP socket address.
    /// @param unit Modbus slave unit address (1..=247).
    /// @param register Input-register address of the quantity.
    /// @param stop Cooperative stop token cancelling pending retries promptly (DES-114).
    /// @param logger Logger receiving `DebugSection::Modbus` diagnostic traces.
    /// @return `Ok(Some(value))` on finite reading, `Ok(None)` on exception/NaN, or `Err`.
    /// @exception io::Error `Interrupted` when cancelled by `stop`, or the final attempt's error.
    /// @satisfies DES-114 DES-126 REQ-089 REQ-090 REQ-112
    pub fn read_metric_with_stop(
        &self,
        endpoint: SocketAddr,
        unit: u8,
        register: u16,
        stop: &StopToken,
        logger: &SyslogLogger,
    ) -> io::Result<Option<f32>> {
        for attempt in 1..=FC04_MAX_ATTEMPTS {
            if stop.is_stopped() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            match self.read_metric_once(endpoint, unit, register, logger) {
                Ok(value) => {
                    if attempt > 1 {
                        logger.debug(DebugSection::Modbus, || {
                            format!(
                                "FC04 {endpoint}/{unit} reg {register:#06x} recovered on attempt {attempt}/{FC04_MAX_ATTEMPTS}"
                            )
                        });
                    }
                    return Ok(value);
                }
                Err(error) => {
                    if attempt == FC04_MAX_ATTEMPTS {
                        return Err(error);
                    }
                    if stop.is_stopped() {
                        logger.debug(DebugSection::Modbus, || {
                            format!(
                                "FC04 {endpoint}/{unit} reg {register:#06x} retry cancelled by stop request"
                            )
                        });
                        return Err(io::ErrorKind::Interrupted.into());
                    }
                    logger.debug(DebugSection::Modbus, || {
                        format!(
                            "FC04 {endpoint}/{unit} reg {register:#06x} retrying once ({}/{FC04_MAX_ATTEMPTS}) after {} ms settle pause (cause: {error})",
                            attempt + 1,
                            RETRY_SETTLE_DELAY.as_millis()
                        )
                    });
                    if !wait_retry_settle(stop) {
                        logger.debug(DebugSection::Modbus, || {
                            format!(
                                "FC04 {endpoint}/{unit} reg {register:#06x} retry cancelled during settle pause"
                            )
                        });
                        return Err(io::ErrorKind::Interrupted.into());
                    }
                }
            }
        }
        Err(io::Error::other("modbus FC04 retry loop exhausted"))
    }

    /// @brief Execute one Modbus RTU input-register read (`0x04`) on the shared endpoint session.
    /// @details Delegates to `ModbusBus::read_metric_with_stop` with a non-stopped token so
    ///          direct callers inherit bounded single-retry recovery (REQ-089) while preserving
    ///          single-stream serialization (DES-126) and `Ok(None)` exception handling (REQ-090).
    ///          Complexity: O(log endpoints) plus at most `FC04_MAX_ATTEMPTS` RTU transactions.
    /// @param endpoint Gateway TCP socket address.
    /// @param unit Modbus slave unit address (1..=247).
    /// @param register Input-register address of the quantity.
    /// @param logger Logger receiving `DebugSection::Modbus` diagnostic traces.
    /// @return `Ok(Some(value))` on finite reading, `Ok(None)` on exception/NaN, or `Err`.
    /// @exception io::Error On connect, timeout, framing, CRC, or lock error across all attempts.
    /// @satisfies DES-126 REQ-089 REQ-090 REQ-112
    pub fn read_metric(
        &self,
        endpoint: SocketAddr,
        unit: u8,
        register: u16,
        logger: &SyslogLogger,
    ) -> io::Result<Option<f32>> {
        self.read_metric_with_stop(endpoint, unit, register, &StopToken::new(), logger)
    }

    /// @brief Execute one Modbus RTU single-coil write (`0x05`) on the shared endpoint session.
    /// @details Shares the exact TCP stream used by meter polling when `endpoint` matches
    ///          a meter gateway (REQ-089, REQ-107, REQ-108). Disconnects the session on any
    ///          transport or framing failure so subsequent callers reconnect cleanly.
    ///          Complexity: O(log endpoints) plus one RTU transaction.
    /// @param endpoint Gateway TCP socket address.
    /// @param unit Modbus slave unit address (1..=247).
    /// @param coil Zero-based Modbus coil address.
    /// @param active `true` to energize (`0xFF00`), `false` to de-energize (`0x0000`).
    /// @param logger Logger receiving `DebugSection::Modbus` diagnostic traces.
    /// @return `Ok(())` when the alarm device confirmed the coil write.
    /// @exception io::Error On connect, timeout, framing, echo, CRC, or lock error.
    /// @satisfies DES-126 REQ-089 REQ-107 REQ-108 REQ-112
    pub fn write_single_coil(
        &self,
        endpoint: SocketAddr,
        unit: u8,
        coil: u16,
        active: bool,
        logger: &SyslogLogger,
    ) -> io::Result<()> {
        let slot = self.endpoint_session(endpoint)?;
        let mut session = slot
            .lock()
            .map_err(|_| io::Error::other("modbus endpoint lock poisoned"))?;
        session.wait_turnaround();
        let stream = match session.ensure_connected(endpoint, logger) {
            Ok(stream) => stream,
            Err(error) => {
                logger.debug(DebugSection::Modbus, || {
                    format!("connect failed for alarm {endpoint}/{unit}: {error}")
                });
                return Err(error);
            }
        };
        let coil_value = if active { COIL_ON } else { COIL_OFF };
        let result = meter::write_single_coil(stream, unit, coil, active);
        session.last_activity = Some(Instant::now());
        match result {
            Ok(()) => {
                logger.debug(DebugSection::Modbus, || {
                    format!("FC05 {endpoint}/{unit} coil {coil} val {coil_value:#06x} -> OK")
                });
                Ok(())
            }
            Err(error) => {
                logger.debug(DebugSection::Modbus, || {
                    format!("FC05 {endpoint}/{unit} coil {coil} val {coil_value:#06x} failed ({error}); dropping session")
                });
                session.disconnect();
                Err(error)
            }
        }
    }

    /// @brief Retain only endpoints currently referenced by capture or alerting configuration.
    /// @details Closes sessions of removed gateways without disturbing endpoints still
    ///          shared with another active subsystem. Complexity: O(endpoints).
    /// @param active_endpoints Slice of endpoints that must stay open.
    pub fn retain_endpoints(&self, active_endpoints: &[SocketAddr]) {
        if let Ok(mut map) = self.endpoints.lock() {
            map.retain(|endpoint, _| active_endpoints.contains(endpoint));
        }
    }

    /// @brief Close every open gateway session immediately.
    /// @details Invoked after runner threads stop on shutdown or soft restart.
    ///          Complexity: O(endpoints).
    pub fn close_all(&self) {
        if let Ok(mut map) = self.endpoints.lock() {
            map.clear();
        }
    }
}
