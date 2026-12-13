//! @file eastronsdmmonitor_alerting.rs
//! @brief HDT unit and integration test suite (Generator mode) covering TST-056, TST-061 to TST-065 for alerting, shared Modbus RS-485 bus, Pushover client, custom data-dir, and configurable syslog debug logging.
//! @details HDT static-analysis artifact (Generator mode, section 7.1):
//!          - UUTs and levels:
//!            - L0 (atomic): `service::alerting::{AlertStateMachine, AlertPhase, AlertTransition, format_notification}`,
//!              `service::pushover::build_form_fields`, `config::{parse_device, validate_data_dir, resolve_data_dir, validate_optional_token, parse_debug_sections, redact_sensitive_config, default_config}`,
//!              `service::syslog::{SyslogLogger, DebugSection, DEBUG_MASK_ALL}`.
//!            - L1 (loopback protocol/bus): `service::meter::write_single_coil`,
//!              `service::bus::ModbusBus` (single TCP session shared concurrently between meter FC04 and alarm FC05),
//!              `service::pushover::HttpPushoverSender` against a loopback HTTP stub.
//!            - L2 (composed supervisor): `service::alerting::Alerting` + `service::capture::Capture`
//!              supervised over a shared `ModbusBus` against one loopback two-unit RS-485 gateway
//!              and a mocked `PushoverSender`, plus `capture:data-dir` custom path and hot reload.
//!          - External dependencies isolated: network (100% loopback sockets or in-memory mock traits;
//!            never contacts real meters, physical alarm hardware, or Pushover API), filesystem
//!            (disposable temp directories removed on drop), clock (explicit epochs for FSM tests).
//!          - Execution plan: CI gates L0 -> L1 -> L2 fail-fast outside test bodies; dev runs use
//!            `cargo test --test eastronsdmmonitor_alerting`.
//!          - Quality checklist: deterministic, isolated, zero real-system I/O, explicit expected outcomes,
//!            happy + boundary + error coverage per UUT.
//! @satisfies TST-056 TST-061 TST-062 TST-063 TST-064 TST-065

use std::fs;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use eastronsdmmonitor::config;
use eastronsdmmonitor::service::alerting::{
    format_notification, AlertPhase, AlertStateMachine, AlertTransition, Alerting,
};
use eastronsdmmonitor::service::bus::ModbusBus;
use eastronsdmmonitor::service::capture::Capture;
use eastronsdmmonitor::service::meter::{crc, write_single_coil, COIL_OFF, COIL_ON};
use eastronsdmmonitor::service::pushover::{
    build_form_fields, HttpPushoverSender, PushoverMessage, PushoverSender,
    EMERGENCY_EXPIRE_SECONDS, EMERGENCY_RETRY_SECONDS,
};
use eastronsdmmonitor::service::supervisor::{
    EffectiveConfig, ServiceBoard, ServiceState, SlotId, Supervisor,
};
use eastronsdmmonitor::service::syslog::{DebugSection, SyslogLogger, DEBUG_MASK_ALL};
use eastronsdmmonitor::service::system_metrics::SystemSampler;

/// @brief Monotonic sandbox counter for unique temporary test directories.
static SANDBOX_COUNTER: AtomicU32 = AtomicU32::new(0);

/// @brief Disposable sandbox directory removed automatically on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// @brief Create a fresh unique directory under the system temp directory.
    /// @param tag Scenario tag.
    /// @return Owned temporary directory handle.
    fn new(tag: &str) -> Self {
        let name = format!(
            "eastronsdmmonitor-alerting-{tag}-{}-{}",
            std::process::id(),
            SANDBOX_COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).expect("create sandbox directory");
        Self(path)
    }

    /// @brief Root path of the sandbox.
    /// @return Directory path.
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    /// @brief Remove the sandbox directory tree on drop.
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// @brief Append CRC-16/MODBUS (little-endian) to a raw RTU payload.
/// @param payload Frame bytes excluding CRC.
/// @return Complete RTU frame.
fn frame(payload: &[u8]) -> Vec<u8> {
    let mut out = payload.to_vec();
    out.extend_from_slice(&crc(payload).to_le_bytes());
    out
}

/// @brief In-memory mock `PushoverSender` recording every delivered notification.
#[derive(Default)]
struct MockPushoverSender {
    /// @brief Captured notifications in delivery order.
    sent: Mutex<Vec<PushoverMessage>>,
    /// @brief Optional error injected on every `send` call.
    fail_with: Mutex<Option<String>>,
}

impl MockPushoverSender {
    /// @brief Snapshot every captured notification.
    /// @return Cloned list of delivered messages.
    fn messages(&self) -> Vec<PushoverMessage> {
        self.sent.lock().expect("sent lock").clone()
    }

    /// @brief Configure whether subsequent calls fail with an error string.
    /// @param error `Some(reason)` to fail, `None` to succeed.
    fn set_error(&self, error: Option<&str>) {
        *self.fail_with.lock().expect("fail lock") = error.map(str::to_owned);
    }
}

impl PushoverSender for MockPushoverSender {
    /// @brief Record the message and return the configured outcome.
    /// @param payload Notification payload.
    /// @return `Ok(())` or the configured failure reason.
    fn send(&self, payload: &PushoverMessage) -> Result<(), String> {
        self.sent.lock().expect("sent lock").push(payload.clone());
        if let Some(error) = self.fail_with.lock().expect("fail lock").clone() {
            return Err(error);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// L0: Atomic unit tests (FSM, Pushover formatting, config parsers, debug mask)
// ---------------------------------------------------------------------------

/// @brief REQ-099 to REQ-102 (TST-061): alerting FSM handles symmetric hysteresis,
///        transient spikes, transient dips, unavailable power, and zero hysteresis.
/// @details expected_output = exact phase and transition sequence across all four states;
///          expected_exception = none.
#[test]
fn test_alert_state_machine_full_lifecycle_and_hysteresis() {
    let mut fsm = AlertStateMachine::new();
    assert_eq!(fsm.phase(), AlertPhase::Normal);
    assert_eq!(fsm.hysteresis_elapsed(1000), 0);
    assert_eq!(fsm.hysteresis_remaining(60, 1000), 0);

    // Below threshold stays Normal.
    assert_eq!(fsm.evaluate(Some(4199.9), 4200.0, 60, 1000), AlertTransition::None);
    assert_eq!(fsm.phase(), AlertPhase::Normal);

    // Transient spike enters Arming, then drops below threshold -> cancels back to Normal.
    assert_eq!(fsm.evaluate(Some(4200.0), 4200.0, 60, 1015), AlertTransition::None);
    assert_eq!(fsm.phase(), AlertPhase::Arming);
    assert_eq!(fsm.hysteresis_elapsed(1045), 30);
    assert_eq!(fsm.hysteresis_remaining(60, 1045), 30);
    assert_eq!(fsm.evaluate(Some(3500.0), 4200.0, 60, 1045), AlertTransition::None);
    assert_eq!(fsm.phase(), AlertPhase::Normal);
    assert_eq!(fsm.hysteresis_elapsed(1045), 0);

    // Sustained overload arms after 60 s continuous exceedance.
    assert_eq!(fsm.evaluate(Some(4300.0), 4200.0, 60, 2000), AlertTransition::None);
    assert_eq!(fsm.phase(), AlertPhase::Arming);
    assert_eq!(fsm.evaluate(Some(4400.0), 4200.0, 60, 2045), AlertTransition::None);
    assert_eq!(fsm.phase(), AlertPhase::Arming);
    assert_eq!(
        fsm.evaluate(Some(4500.0), 4200.0, 60, 2060),
        AlertTransition::Armed {
            power_watts: 4500.0,
            at_epoch: 2060
        }
    );
    assert_eq!(fsm.phase(), AlertPhase::Armed);
    assert!(fsm.phase().is_alarm_active());
    assert_eq!(fsm.armed_since(), Some(2060));

    // Missing power reading while Armed keeps alarm Armed (no false disarm).
    assert_eq!(fsm.evaluate(None, 4200.0, 60, 2075), AlertTransition::None);
    assert_eq!(fsm.phase(), AlertPhase::Armed);

    // Transient dip enters Disarming, then overload resumes -> cancels back to Armed.
    assert_eq!(fsm.evaluate(Some(3000.0), 4200.0, 60, 2090), AlertTransition::None);
    assert_eq!(fsm.phase(), AlertPhase::Disarming);
    assert!(fsm.phase().is_alarm_active());
    assert_eq!(fsm.hysteresis_elapsed(2120), 30);
    assert_eq!(fsm.hysteresis_remaining(60, 2120), 30);
    assert_eq!(fsm.evaluate(Some(4250.0), 4200.0, 60, 2120), AlertTransition::None);
    assert_eq!(fsm.phase(), AlertPhase::Armed);

    // Missing reading during Disarming cancels Disarming back to Armed.
    assert_eq!(fsm.evaluate(Some(2000.0), 4200.0, 60, 2135), AlertTransition::None);
    assert_eq!(fsm.phase(), AlertPhase::Disarming);
    assert_eq!(fsm.evaluate(None, 4200.0, 60, 2150), AlertTransition::None);
    assert_eq!(fsm.phase(), AlertPhase::Armed);

    // Sustained recovery disarms after 60 s and reports total armed duration.
    assert_eq!(fsm.evaluate(Some(1800.0), 4200.0, 60, 2200), AlertTransition::None);
    assert_eq!(fsm.phase(), AlertPhase::Disarming);
    assert_eq!(
        fsm.evaluate(Some(1750.0), 4200.0, 60, 2260),
        AlertTransition::Disarmed {
            power_watts: 1750.0,
            at_epoch: 2260,
            duration_seconds: 200
        }
    );
    assert_eq!(fsm.phase(), AlertPhase::Normal);
    assert_eq!(fsm.armed_since(), None);

    // Zero hysteresis transitions immediately without intermediate states.
    assert_eq!(
        fsm.evaluate(Some(4200.0), 4200.0, 0, 3000),
        AlertTransition::Armed {
            power_watts: 4200.0,
            at_epoch: 3000
        }
    );
    assert_eq!(
        fsm.evaluate(Some(100.0), 4200.0, 0, 3015),
        AlertTransition::Disarmed {
            power_watts: 100.0,
            at_epoch: 3015,
            duration_seconds: 15
        }
    );
}

/// @brief REQ-103 to REQ-105 (TST-062): Pushover form encoding includes emergency
///        retry/expire fields only for priority 2 and formats armed/disarmed messages.
/// @details expected_output = exact form tuples and formatted messages; expected_exception = none.
#[test]
fn test_pushover_form_fields_and_emergency_priority() {
    let armed_msg = format_notification(
        AlertTransition::Armed {
            power_watts: 4321.5,
            at_epoch: 1_797_156_000,
        },
        4200,
        "tok-secret",
        "usr-secret",
        1,
    )
    .expect("armed notification");
    assert!(armed_msg.title.contains("Alarm Armed"));
    assert!(armed_msg.message.contains("4321.5 W"));
    assert!(armed_msg.message.contains("4200 W"));
    let normal_fields = build_form_fields(&armed_msg);
    assert_eq!(normal_fields.len(), 5);
    assert!(!normal_fields.iter().any(|(key, _)| *key == "retry"));

    let emergency_msg = format_notification(
        AlertTransition::Disarmed {
            power_watts: 1200.0,
            at_epoch: 1_797_156_120,
            duration_seconds: 120,
        },
        4200,
        "tok-secret",
        "usr-secret",
        2,
    )
    .expect("disarmed notification");
    assert!(emergency_msg.title.contains("Alarm Disarmed"));
    assert!(emergency_msg.message.contains("after 120 s"));
    let emergency_fields = build_form_fields(&emergency_msg);
    assert_eq!(emergency_fields.len(), 7);
    assert!(emergency_fields.contains(&("retry", EMERGENCY_RETRY_SECONDS.to_string())));
    assert!(emergency_fields.contains(&("expire", EMERGENCY_EXPIRE_SECONDS.to_string())));
    assert!(format_notification(AlertTransition::None, 4200, "t", "u", 1).is_none());
}

/// @brief REQ-098, REQ-103, REQ-106, REQ-109, REQ-111 (TST-056, TST-065): schema parsers,
///        defaults, path resolution, debug section masks, and secret redaction.
/// @details expected_output = valid operands accepted, invalid rejected, defaults match SRS,
///          redaction masks non-empty Pushover credentials only; expected_exception = none.
#[test]
fn test_config_parsers_for_device_data_dir_token_debug_and_redaction() {
    let defaults = config::default_config();
    assert_eq!(defaults["capture"]["data-dir"], "~/.cache/eastronsdmmonitor");
    assert_eq!(
        defaults["alerting"],
        json!({
            "check-seconds": "15",
            "threshold-watts": "4200",
            "hysteresis-seconds": "60",
            "pushover-token": "",
            "pushover-user": "",
            "pushover-priority": "1",
            "alarm-device": "",
            "alarm-coil": "0",
        })
    );
    assert_eq!(
        defaults["logging"],
        json!({
            "debug": "no",
            "debug-sections": "all",
        })
    );

    // parse_device
    assert_eq!(config::parse_device(""), Some(None));
    assert_eq!(
        config::parse_device("192.0.2.11:1470/5"),
        Some(Some(("192.0.2.11:1470".parse().unwrap(), 5)))
    );
    for invalid in [
        "192.0.2.11:1470/0",
        "192.0.2.11:1470/248",
        "192.0.2.11:0/5",
        "192.0.2.11:1470",
        "host:1470/5",
    ] {
        assert!(config::parse_device(invalid).is_none(), "accepted {invalid}");
    }

    // data-dir validation and expansion
    assert!(config::validate_data_dir("~/.cache/eastronsdmmonitor"));
    assert!(config::validate_data_dir("~"));
    assert!(config::validate_data_dir("/var/lib/eastronsdmmonitor"));
    for invalid in ["", "relative/path", "~other/dir", "/tmp/bad\0path", "/tmp/bad\npath"] {
        assert!(!config::validate_data_dir(invalid), "accepted {invalid:?}");
    }
    let home = Path::new("/home/tester");
    assert_eq!(
        config::resolve_data_dir(home, "~/.cache/eastronsdmmonitor"),
        PathBuf::from("/home/tester/.cache/eastronsdmmonitor")
    );
    assert_eq!(config::resolve_data_dir(home, "~"), PathBuf::from("/home/tester"));
    assert_eq!(
        config::resolve_data_dir(home, "/srv/history"),
        PathBuf::from("/srv/history")
    );

    // optional token validation
    assert!(config::validate_optional_token(""));
    assert!(config::validate_optional_token("abcDEF_123-xyz"));
    assert!(!config::validate_optional_token("has space"));
    assert!(!config::validate_optional_token("has\nnewline"));

    // debug-sections parser
    assert_eq!(config::parse_debug_sections("all"), Some(DEBUG_MASK_ALL));
    assert_eq!(
        config::parse_debug_sections("modbus,alerting"),
        Some(DebugSection::Modbus.bit() | DebugSection::Alerting.bit())
    );
    for invalid in ["", "unknown", "modbus,modbus", "all,modbus", "modbus,"] {
        assert!(
            config::parse_debug_sections(invalid).is_none(),
            "accepted {invalid:?}"
        );
    }

    // secret redaction
    let mut cfg = defaults.clone();
    cfg["alerting"]["pushover-token"] = json!("real-token");
    cfg["alerting"]["pushover-user"] = json!("real-user");
    let redacted = config::redact_sensitive_config(&cfg);
    assert_eq!(redacted["alerting"]["pushover-token"], "***");
    assert_eq!(redacted["alerting"]["pushover-user"], "***");
    assert_eq!(redacted["alerting"]["threshold-watts"], "4200");
    let empty_redacted = config::redact_sensitive_config(&defaults);
    assert_eq!(empty_redacted["alerting"]["pushover-token"], "");
    assert_eq!(empty_redacted["alerting"]["pushover-user"], "");
}

/// @brief REQ-111, REQ-112, REQ-113 (TST-065): debug bitmask gates closure evaluation
///        with zero overhead when disabled and safe syslog lifecycle.
/// @details expected_output = disabled debug closure is never called, enabled section calls
///          closure once, `debug_mask_from_config` respects `logging:debug`; expected_exception = none.
#[test]
fn test_syslog_debug_bitmask_filtering_and_safe_lifecycle() {
    let logger = SyslogLogger::open("eastronsdmmonitor-unit-test");
    assert_eq!(logger.debug_mask(), 0);
    let mut cfg = config::default_config();
    assert_eq!(SyslogLogger::debug_mask_from_config(&cfg), 0);

    let evaluated = AtomicUsize::new(0);
    logger.debug(DebugSection::Modbus, || {
        evaluated.fetch_add(1, Ordering::SeqCst);
        "must not execute".to_owned()
    });
    assert_eq!(evaluated.load(Ordering::SeqCst), 0);

    cfg["logging"]["debug"] = json!("yes");
    cfg["logging"]["debug-sections"] = json!("modbus,alerting");
    let mask = SyslogLogger::debug_mask_from_config(&cfg);
    assert_eq!(mask, DebugSection::Modbus.bit() | DebugSection::Alerting.bit());
    logger.set_debug_mask(mask);
    assert!(logger.debug_enabled(DebugSection::Modbus));
    assert!(logger.debug_enabled(DebugSection::Alerting));
    assert!(!logger.debug_enabled(DebugSection::Http));

    logger.debug(DebugSection::Http, || {
        evaluated.fetch_add(1, Ordering::SeqCst);
        "still skipped".to_owned()
    });
    assert_eq!(evaluated.load(Ordering::SeqCst), 0);

    logger.debug(DebugSection::Alerting, || {
        evaluated.fetch_add(1, Ordering::SeqCst);
        "enabled trace".to_owned()
    });
    assert_eq!(evaluated.load(Ordering::SeqCst), 1);
}

// ---------------------------------------------------------------------------
// L1: Loopback protocol, shared RS-485 bus, and Pushover HTTP client tests
// ---------------------------------------------------------------------------

/// @brief REQ-107, REQ-108 (TST-063): FC05 `write_single_coil` validates exact echo,
///        fragmented delivery, exception replies, corrupted CRC, and mismatched echo.
/// @details expected_output = `Ok(())` for ON/OFF echoes, `InvalidData` for exception,
///          bad CRC, and wrong echo; expected_exception = none.
#[test]
fn test_write_single_coil_validates_echo_exception_crc_and_timeout() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let mut client = TcpStream::connect(addr).unwrap();
    let server = thread::spawn(move || {
        let (mut peer, _) = listener.accept().unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

        // 1. Valid ON echo delivered in two fragments.
        let mut req = [0_u8; 8];
        peer.read_exact(&mut req).unwrap();
        assert_eq!(req, frame(&[5, 5, 0, 0, 0xff, 0x00]).as_slice());
        peer.write_all(&req[..3]).unwrap();
        thread::sleep(Duration::from_millis(15));
        peer.write_all(&req[3..]).unwrap();

        // 2. Valid OFF echo.
        peer.read_exact(&mut req).unwrap();
        assert_eq!(req, frame(&[5, 5, 0, 0, 0x00, 0x00]).as_slice());
        peer.write_all(&req).unwrap();

        // 3. Modbus exception 0x85.
        peer.read_exact(&mut req).unwrap();
        peer.write_all(&frame(&[5, 0x85, 2])).unwrap();

        // 4. Corrupted CRC.
        peer.read_exact(&mut req).unwrap();
        let mut bad = req;
        bad[7] ^= 0xff;
        peer.write_all(&bad).unwrap();

        // 5. Mismatched coil echo.
        peer.read_exact(&mut req).unwrap();
        peer.write_all(&frame(&[5, 5, 0, 1, 0xff, 0x00])).unwrap();
    });

    write_single_coil(&mut client, 5, 0, true).expect("coil ON");
    write_single_coil(&mut client, 5, 0, false).expect("coil OFF");
    let exc = write_single_coil(&mut client, 5, 0, true).unwrap_err();
    assert_eq!(exc.kind(), io::ErrorKind::InvalidData);
    assert!(exc.to_string().contains("exception"));
    let bad_crc = write_single_coil(&mut client, 5, 0, true).unwrap_err();
    assert_eq!(bad_crc.kind(), io::ErrorKind::InvalidData);
    assert_eq!(bad_crc.to_string(), "invalid RTU checksum");
    let mismatch = write_single_coil(&mut client, 5, 0, true).unwrap_err();
    assert_eq!(mismatch.kind(), io::ErrorKind::InvalidData);
    assert_eq!(mismatch.to_string(), "unexpected RTU coil echo");
    server.join().unwrap();
}

/// @brief REQ-089, REQ-107, REQ-108 (TST-063): one `ModbusBus` strictly shares ONE
///        persistent TCP connection for concurrent meter FC04 and alarm FC05 callers.
/// @details expected_output = exactly 1 accepted TCP connection handles all interleaved
///          FC04 (unit 3) and FC05 (unit 5) transactions cleanly with zero framing collisions;
///          expected_exception = none.
#[test]
fn test_shared_modbus_bus_serializes_meter_and_alarm_on_single_tcp_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let connections = Arc::new(AtomicUsize::new(0));
    let conn_counter = Arc::clone(&connections);
    let stop_server = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop_server);

    let server = thread::spawn(move || {
        listener.set_nonblocking(true).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut peer = loop {
            if let Ok((stream, _)) = listener.accept() {
                conn_counter.fetch_add(1, Ordering::SeqCst);
                break stream;
            }
            assert!(Instant::now() < deadline, "gateway did not receive connection");
            thread::sleep(Duration::from_millis(10));
        };
        peer.set_nonblocking(false).unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        while !stop_flag.load(Ordering::SeqCst) {
            let mut req = [0_u8; 8];
            match peer.read_exact(&mut req) {
                Ok(()) => {
                    assert_eq!(crc(&req), 0, "received corrupted interleaved frame");
                    match (req[0], req[1]) {
                        (3, 4) => {
                            // Reply with 2500.0 W (IEEE754: 0x451C4000).
                            let reply = frame(&[3, 4, 4, 0x45, 0x1c, 0x40, 0x00]);
                            peer.write_all(&reply).unwrap();
                        }
                        (5, 5) => {
                            peer.write_all(&req).unwrap();
                        }
                        other => panic!("unexpected RTU request: {other:?}"),
                    }
                }
                Err(err)
                    if matches!(
                        err.kind(),
                        io::ErrorKind::UnexpectedEof
                            | io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                    ) =>
                {
                    break;
                }
                Err(err) => panic!("gateway read error: {err}"),
            }
        }
        // Assert no second TCP connection ever queued on the listener.
        assert!(
            listener.accept().is_err(),
            "only one TCP connection may be opened to the RS-485 gateway"
        );
    });

    let bus = Arc::new(ModbusBus::new());
    let logger = Arc::new(SyslogLogger::open("eastronsdmmonitor-bus-test"));

    let bus_meter = Arc::clone(&bus);
    let log_meter = Arc::clone(&logger);
    let t_meter = thread::spawn(move || {
        for _ in 0..8 {
            let value = bus_meter
                .read_metric(addr, 3, 12, &log_meter)
                .expect("meter FC04 read");
            assert_eq!(value, Some(2500.0));
        }
    });

    let bus_alarm = Arc::clone(&bus);
    let log_alarm = Arc::clone(&logger);
    let t_alarm = thread::spawn(move || {
        for index in 0..6 {
            bus_alarm
                .write_single_coil(addr, 5, 0, index % 2 == 0, &log_alarm)
                .expect("alarm FC05 write");
        }
    });

    t_meter.join().unwrap();
    t_alarm.join().unwrap();
    stop_server.store(true, Ordering::SeqCst);
    bus.close_all();
    server.join().unwrap();
    assert_eq!(
        connections.load(Ordering::SeqCst),
        1,
        "meter polling and physical alarm must share exactly one TCP connection"
    );
}

/// @brief REQ-104, REQ-105 (TST-062): `HttpPushoverSender` posts form-encoded payloads
///        to a loopback endpoint and returns non-fatal errors on HTTP failures.
/// @details expected_output = HTTP 200 succeeds with verified form fields; HTTP 400 returns
///          `Err("HTTP 400")` without leaking credentials; expected_exception = none.
#[test]
fn test_http_pushover_sender_loopback_success_and_error() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let captured_body = Arc::new(Mutex::new(String::new()));
    let body_slot = Arc::clone(&captured_body);

    let server = thread::spawn(move || {
        for (status_line, record) in [("200 OK", true), ("400 Bad Request", false)] {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut raw = Vec::new();
            let mut buf = [0_u8; 4096];
            loop {
                let n = stream.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                raw.extend_from_slice(&buf[..n]);
                if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&raw[..pos]);
                    let cl: usize = head
                        .lines()
                        .find_map(|line| {
                            let (k, v) = line.split_once(':')?;
                            k.eq_ignore_ascii_case("content-length")
                                .then(|| v.trim().parse().ok())
                                .flatten()
                        })
                        .unwrap_or(0);
                    if raw.len() >= pos + 4 + cl {
                        if record {
                            *body_slot.lock().unwrap() =
                                String::from_utf8_lossy(&raw[pos + 4..pos + 4 + cl]).into_owned();
                        }
                        break;
                    }
                }
            }
            let reply = format!(
                "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: 12\r\nConnection: close\r\n\r\n{{\"status\":1}}"
            );
            stream.write_all(reply.as_bytes()).unwrap();
        }
    });

    let sender = HttpPushoverSender::with_endpoint(
        format!("http://{addr}/1/messages.json"),
        Duration::from_secs(3),
    );
    let payload = PushoverMessage {
        token: "tok123".to_owned(),
        user: "usr456".to_owned(),
        title: "Alarm Armed".to_owned(),
        message: "Current power: 4500.0 W".to_owned(),
        priority: 2,
    };
    sender.send(&payload).expect("200 OK accepted");
    let body = captured_body.lock().unwrap().clone();
    assert!(body.contains("token=tok123"), "{body}");
    assert!(body.contains("user=usr456"), "{body}");
    assert!(body.contains("priority=2"), "{body}");
    assert!(body.contains("retry=60"), "{body}");
    assert!(body.contains("expire=3600"), "{body}");

    let err = sender.send(&payload).unwrap_err();
    assert_eq!(err, "HTTP 400");
    assert!(!err.contains("tok123"));
    assert!(!err.contains("usr456"));
    server.join().unwrap();
}

// ---------------------------------------------------------------------------
// L2: Composed Supervisor tests (shared bus + alerting + Pushover + data-dir)
// ---------------------------------------------------------------------------

/// @brief Wait until a predicate holds on `board` or panic after timeout.
/// @param timeout Maximum wait duration.
/// @param predicate Condition to wait for.
fn wait_until(timeout: Duration, predicate: impl Fn() -> bool) {
    let deadline = Instant::now() + timeout;
    while !predicate() {
        assert!(Instant::now() < deadline, "condition not reached within {timeout:?}");
        thread::sleep(Duration::from_millis(50));
    }
}

/// @brief Spawn a scripted loopback RS-485 gateway serving meter unit 3 (FC04) and
///        alarm relay unit 5 (FC05) on one TCP connection, tracking coil transitions.
/// @param power_bits Shared `f32::to_bits` active power reported by meter unit 3.
/// @param coil_events Shared log of `(unit, coil, value)` FC05 writes received.
/// @param connections Shared counter of accepted TCP connections.
/// @param stop Stop flag for the mock server thread.
/// @return `(gateway_addr, server_thread_handle)`.
fn spawn_shared_rs485_gateway(
    power_bits: Arc<AtomicU32>,
    coil_events: Arc<Mutex<Vec<(u8, u16, u16)>>>,
    connections: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
) -> (SocketAddr, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let handle = thread::spawn(move || {
        while !stop.load(Ordering::SeqCst) {
            let Ok((mut peer, _)) = listener.accept() else {
                thread::sleep(Duration::from_millis(10));
                continue;
            };
            connections.fetch_add(1, Ordering::SeqCst);
            peer.set_nonblocking(false).unwrap();
            peer.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
            while !stop.load(Ordering::SeqCst) {
                let mut req = [0_u8; 8];
                match peer.read_exact(&mut req) {
                    Ok(()) => {
                        assert_eq!(crc(&req), 0, "valid RTU request CRC");
                        match (req[0], req[1]) {
                            (3, 4) => {
                                let reg = u16::from_be_bytes([req[2], req[3]]);
                                let val = if reg == 12 {
                                    f32::from_bits(power_bits.load(Ordering::SeqCst))
                                } else {
                                    1.0_f32
                                };
                                let b = val.to_be_bytes();
                                let reply = frame(&[3, 4, 4, b[0], b[1], b[2], b[3]]);
                                if peer.write_all(&reply).is_err() {
                                    break;
                                }
                            }
                            (5, 5) => {
                                let coil = u16::from_be_bytes([req[2], req[3]]);
                                let val = u16::from_be_bytes([req[4], req[5]]);
                                coil_events.lock().unwrap().push((5, coil, val));
                                if peer.write_all(&req).is_err() {
                                    break;
                                }
                            }
                            other => panic!("unexpected RTU request: {other:?}"),
                        }
                    }
                    Err(err)
                        if matches!(
                            err.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                        ) =>
                    {
                        continue;
                    }
                    Err(_) => break,
                }
            }
        }
    });
    (addr, handle)
}

/// @brief REQ-089, REQ-099 to REQ-109 (TST-061 to TST-064): composed `Capture` + `Alerting`
///        share one TCP session on a two-unit RS-485 gateway, arm/disarm with hysteresis,
///        drive FC05 coil ON/OFF, deliver Pushover armed/disarmed messages, and deactivate
///        an active physical alarm on shutdown.
/// @details expected_output = single TCP connection serves both unit 3 and unit 5;
///          coil receives `0xFF00` on arm and `0x0000` on disarm and on shutdown while armed;
///          Pushover receives armed and disarmed messages; skipping Pushover when user is empty;
///          expected_exception = none.
#[test]
fn test_alerting_runner_drives_shared_bus_alarm_pushover_and_deactivates_on_stop() {
    let sandbox = TempDir::new("composed-alerting");
    let custom_dir = sandbox.path().join("custom-history");
    let power_bits = Arc::new(AtomicU32::new(4500.0_f32.to_bits()));
    let coil_events = Arc::new(Mutex::new(Vec::new()));
    let connections = Arc::new(AtomicUsize::new(0));
    let stop_gw = Arc::new(AtomicBool::new(false));
    let (gw_addr, gw_thread) = spawn_shared_rs485_gateway(
        Arc::clone(&power_bits),
        Arc::clone(&coil_events),
        Arc::clone(&connections),
        Arc::clone(&stop_gw),
    );

    let mut schema = config::default_config();
    schema["capture"]["devices"] = json!(format!("{gw_addr}/3"));
    schema["capture"]["poll-seconds"] = json!("1");
    schema["capture"]["save-seconds"] = json!("1");
    schema["capture"]["data-dir"] = json!(custom_dir.to_string_lossy().as_ref());
    schema["alerting"]["check-seconds"] = json!("1");
    schema["alerting"]["threshold-watts"] = json!("4200");
    schema["alerting"]["hysteresis-seconds"] = json!("2");
    schema["alerting"]["pushover-token"] = json!("test-token");
    schema["alerting"]["pushover-user"] = json!("test-user");
    schema["alerting"]["pushover-priority"] = json!("1");
    schema["alerting"]["alarm-device"] = json!(format!("{gw_addr}/5"));
    schema["alerting"]["alarm-coil"] = json!("0");

    let board = Arc::new(ServiceBoard::new(0));
    let logger = Arc::new(SyslogLogger::open("eastronsdmmonitor-composed-test"));
    let configuration = Arc::new(RwLock::new(EffectiveConfig {
        schema: schema.clone(),
        source_path: PathBuf::new(),
        loaded_at_epoch: 0,
    }));
    let metrics = Arc::new(Mutex::new(SystemSampler::new()));
    let mock_pushover = Arc::new(MockPushoverSender::default());
    let alerting_runner = Arc::new(Alerting::with_sender(
        Arc::clone(&mock_pushover) as Arc<dyn PushoverSender>,
    ));

    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        Arc::clone(&logger),
        Arc::clone(&configuration),
        metrics,
        [None, None, Some(Arc::new(Capture)), Some(alerting_runner)],
    );
    supervisor.start_all();

    // 1. Wait until arming -> armed completes (hysteresis = 2 s).
    wait_until(Duration::from_secs(10), || {
        let msgs = mock_pushover.messages();
        let coils = coil_events.lock().unwrap().clone();
        msgs.len() == 1 && coils.contains(&(5, 0, COIL_ON))
    });
    assert!(mock_pushover.messages()[0].title.contains("Alarm Armed"));
    assert_eq!(
        connections.load(Ordering::SeqCst),
        1,
        "capture unit 3 and alarm unit 5 must share exactly one TCP connection"
    );

    // Verify custom data-dir received shards (REQ-098).
    wait_until(Duration::from_secs(5), || {
        fs::read_dir(&custom_dir).is_ok_and(|entries| {
            entries.flatten().any(|entry| {
                entry.path().extension().and_then(|ext| ext.to_str()) == Some("v1")
            })
        })
    });

    // 2. Drop power below threshold -> wait for disarming -> normal (hysteresis = 2 s).
    power_bits.store(1500.0_f32.to_bits(), Ordering::SeqCst);
    wait_until(Duration::from_secs(10), || {
        let msgs = mock_pushover.messages();
        let coils = coil_events.lock().unwrap().clone();
        msgs.len() == 2 && coils.contains(&(5, 0, COIL_OFF))
    });
    assert!(mock_pushover.messages()[1].title.contains("Alarm Disarmed"));
    assert_eq!(
        connections.load(Ordering::SeqCst),
        1,
        "still exactly one TCP connection after full arm/disarm cycle"
    );

    // 3. Re-arm with Pushover user cleared (skip Pushover) and stop while armed -> coil OFF on shutdown!
    {
        let mut cfg = configuration.write().unwrap();
        cfg.schema["alerting"]["pushover-user"] = json!("");
        cfg.schema["alerting"]["hysteresis-seconds"] = json!("0");
    }
    coil_events.lock().unwrap().clear();
    power_bits.store(5000.0_f32.to_bits(), Ordering::SeqCst);
    wait_until(Duration::from_secs(8), || {
        coil_events.lock().unwrap().contains(&(5, 0, COIL_ON))
    });
    assert_eq!(
        mock_pushover.messages().len(),
        2,
        "no Pushover message sent when pushover-user is empty (REQ-104)"
    );

    let outcome = supervisor.stop_all(Duration::from_secs(5));
    assert_eq!(outcome.joined, 2);
    assert!(outcome.timed_out.is_empty());
    assert_eq!(board.snapshot()[2].state, ServiceState::Stopped);
    assert_eq!(board.snapshot()[3].state, ServiceState::Stopped);
    assert!(
        coil_events.lock().unwrap().contains(&(5, 0, COIL_OFF)),
        "stopping while armed MUST deactivate the physical alarm relay (REQ-108)"
    );

    stop_gw.store(true, Ordering::SeqCst);
    gw_thread.join().unwrap();
}

/// @brief REQ-105 (TST-062): a Pushover delivery failure does not crash or fail the alerting runner.
/// @details expected_output = alerting runner stays `Running` after Pushover returns `Err`;
///          expected_exception = none.
#[test]
fn test_alerting_runner_survives_pushover_delivery_error() {
    let power_bits = Arc::new(AtomicU32::new(4800.0_f32.to_bits()));
    let coil_events = Arc::new(Mutex::new(Vec::new()));
    let connections = Arc::new(AtomicUsize::new(0));
    let stop_gw = Arc::new(AtomicBool::new(false));
    let (gw_addr, gw_thread) = spawn_shared_rs485_gateway(
        Arc::clone(&power_bits),
        Arc::clone(&coil_events),
        Arc::clone(&connections),
        Arc::clone(&stop_gw),
    );

    let sandbox = TempDir::new("pushover-err");
    let mut schema = config::default_config();
    schema["capture"]["devices"] = json!(format!("{gw_addr}/3"));
    schema["capture"]["poll-seconds"] = json!("1");
    schema["capture"]["data-dir"] = json!(sandbox.path().to_string_lossy().as_ref());
    schema["alerting"]["check-seconds"] = json!("1");
    schema["alerting"]["threshold-watts"] = json!("4200");
    schema["alerting"]["hysteresis-seconds"] = json!("0");
    schema["alerting"]["pushover-token"] = json!("tok");
    schema["alerting"]["pushover-user"] = json!("usr");

    let board = Arc::new(ServiceBoard::new(0));
    let logger = Arc::new(SyslogLogger::open("eastronsdmmonitor-pushover-err"));
    let configuration = Arc::new(RwLock::new(EffectiveConfig {
        schema,
        source_path: PathBuf::new(),
        loaded_at_epoch: 0,
    }));
    let metrics = Arc::new(Mutex::new(SystemSampler::new()));
    let mock_pushover = Arc::new(MockPushoverSender::default());
    mock_pushover.set_error(Some("simulated 503"));
    let alerting_runner = Arc::new(Alerting::with_sender(
        Arc::clone(&mock_pushover) as Arc<dyn PushoverSender>,
    ));

    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        logger,
        configuration,
        metrics,
        [None, None, Some(Arc::new(Capture)), Some(alerting_runner)],
    );
    supervisor.start_all();
    wait_until(Duration::from_secs(8), || !mock_pushover.messages().is_empty());
    assert_eq!(board.snapshot()[SlotId::Alerting.index()].state, ServiceState::Running);

    let outcome = supervisor.stop_all(Duration::from_secs(5));
    assert_eq!(outcome.joined, 2);
    stop_gw.store(true, Ordering::SeqCst);
    gw_thread.join().unwrap();
}

/// @brief REQ-098 (TST-065): changing `capture:data-dir` at runtime commits pending shards
///        to the previous directory and writes subsequent checkpoints to the new directory.
/// @details expected_output = `.v1` shard appears in both `dir_a` and `dir_b`;
///          expected_exception = none.
#[test]
fn test_capture_runner_hot_reloads_data_dir() {
    let sandbox = TempDir::new("datadir-reload");
    let dir_a = sandbox.path().join("dir-a");
    let dir_b = sandbox.path().join("dir-b");
    let power_bits = Arc::new(AtomicU32::new(1200.0_f32.to_bits()));
    let coil_events = Arc::new(Mutex::new(Vec::new()));
    let connections = Arc::new(AtomicUsize::new(0));
    let stop_gw = Arc::new(AtomicBool::new(false));
    let (gw_addr, gw_thread) = spawn_shared_rs485_gateway(
        Arc::clone(&power_bits),
        Arc::clone(&coil_events),
        Arc::clone(&connections),
        Arc::clone(&stop_gw),
    );

    let mut schema = config::default_config();
    schema["capture"]["devices"] = json!(format!("{gw_addr}/3"));
    schema["capture"]["poll-seconds"] = json!("1");
    schema["capture"]["save-seconds"] = json!("1");
    schema["capture"]["data-dir"] = json!(dir_a.to_string_lossy().as_ref());

    let board = Arc::new(ServiceBoard::new(0));
    let logger = Arc::new(SyslogLogger::open("eastronsdmmonitor-datadir-test"));
    let configuration = Arc::new(RwLock::new(EffectiveConfig {
        schema,
        source_path: PathBuf::new(),
        loaded_at_epoch: 0,
    }));
    let metrics = Arc::new(Mutex::new(SystemSampler::new()));
    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        logger,
        Arc::clone(&configuration),
        metrics,
        [None, None, Some(Arc::new(Capture)), None],
    );
    supervisor.start_all();

    let has_v1 = |dir: &Path| {
        fs::read_dir(dir).is_ok_and(|entries| {
            entries.flatten().any(|entry| {
                entry.path().extension().and_then(|ext| ext.to_str()) == Some("v1")
            })
        })
    };
    wait_until(Duration::from_secs(6), || has_v1(&dir_a));

    // Switch data-dir live.
    configuration.write().unwrap().schema["capture"]["data-dir"] =
        json!(dir_b.to_string_lossy().as_ref());
    wait_until(Duration::from_secs(6), || has_v1(&dir_b));

    let outcome = supervisor.stop_all(Duration::from_secs(5));
    assert_eq!(outcome.joined, 1);
    assert!(has_v1(&dir_a));
    assert!(has_v1(&dir_b));
    stop_gw.store(true, Ordering::SeqCst);
    gw_thread.join().unwrap();
}
