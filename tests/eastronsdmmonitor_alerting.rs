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
//! @satisfies TST-056 TST-061 TST-062 TST-063 TST-064 TST-065 TST-080

use std::fs;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::aead::{self, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::agreement::{self, EphemeralPrivateKey, UnparsedPublicKey};
use ring::hkdf;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{UnparsedPublicKey as SigPublicKey, ECDSA_P256_SHA256_FIXED};
use serde_json::{json, Value};

use eastronsdmmonitor::config;
use eastronsdmmonitor::service::alerting::{
    format_notification, format_prolonged_notification, AlertPhase, AlertStateMachine,
    AlertTransition, Alerting, ProlongedPhase, ProlongedStateMachine, ProlongedTransition,
};
use eastronsdmmonitor::service::bus::ModbusBus;
use eastronsdmmonitor::service::capture::Capture;
use eastronsdmmonitor::service::http::{Handler, Request};
use eastronsdmmonitor::service::meter::{crc, write_single_coil, COIL_OFF, COIL_ON};
use eastronsdmmonitor::service::pushover::{
    build_form_fields, format_test_notification, HttpPushoverSender, PushoverCredentials,
    PushoverMessage, PushoverSender, EMERGENCY_EXPIRE_SECONDS, EMERGENCY_RETRY_SECONDS,
};
use eastronsdmmonitor::service::rest_api::RestHandler;
use eastronsdmmonitor::service::web_push::{
    format_alert_payload, format_alert_payload_with_alarm_state, format_prolonged_payload,
    format_prolonged_payload_with_alarm_state, WebPushHttpRequest, WebPushManager, WebPushPayload,
    WebPushSendOutcome, WebPushSender,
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
#[derive(Debug, Default)]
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
    assert!(armed_msg.title.contains("Rapid-Trip Alarm Armed"));
    assert!(armed_msg.message.contains("Rapid-trip curve"));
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
    assert!(emergency_msg.title.contains("Rapid-Trip Alarm Disarmed"));
    assert!(emergency_msg.message.contains("Rapid-trip curve"));
    assert!(emergency_msg.message.contains("after 120 s"));
    let emergency_fields = build_form_fields(&emergency_msg);
    assert_eq!(emergency_fields.len(), 7);
    assert!(emergency_fields.contains(&("retry", EMERGENCY_RETRY_SECONDS.to_string())));
    assert!(emergency_fields.contains(&("expire", EMERGENCY_EXPIRE_SECONDS.to_string())));
    assert!(format_notification(AlertTransition::None, 4200, "t", "u", 1).is_none());
}

/// @brief REQ-104, REQ-160 (TST-062): notification bodies stay configuration-accurate
///        and contain no hardcoded safety-margin claims for non-default thresholds.
/// @details expected_output = messages reference only configured threshold/countdown
///          values without fabricated "10%"/"20%" margin claims; expected_exception = none.
#[test]
fn test_notification_bodies_contain_no_hardcoded_margin_claims() {
    let armed = format_notification(
        AlertTransition::Armed {
            power_watts: 4100.0,
            at_epoch: 1_797_156_000,
        },
        3000,
        "tok-secret",
        "usr-secret",
        1,
    )
    .expect("armed notification");
    assert!(armed.message.contains("3000 W"));
    assert!(!armed.message.contains("10%"));

    let started = format_prolonged_notification(
        ProlongedTransition::Started {
            power_watts: 3100.0,
            at_epoch: 1_797_156_000,
        },
        3200,
        100,
        "tok-secret",
        "usr-secret",
        1,
    )
    .expect("started notification");
    assert!(started.message.contains("100 min"));
    assert!(!started.message.contains("20%"));

    let expired = format_prolonged_notification(
        ProlongedTransition::Expired {
            power_watts: 3300.0,
            at_epoch: 1_797_156_000,
            elapsed_seconds: 6000,
        },
        3200,
        100,
        "tok-secret",
        "usr-secret",
        1,
    )
    .expect("expired notification");
    assert!(expired.message.contains("100 min"));
    assert!(!expired.message.contains("20%"));

    let expired_wp = format_prolonged_payload(
        ProlongedTransition::Expired {
            power_watts: 3300.0,
            at_epoch: 1_797_156_000,
            elapsed_seconds: 6000,
        },
        3200,
        100,
    )
    .expect("expired web push payload");
    assert!(expired_wp.body.contains("100 min"));
    assert!(!expired_wp.body.contains("20%"));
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
            "threshold-watts": "3600",
            "hysteresis-seconds": "60",
            "prolonged-threshold-watts": "3267",
            "prolonged-minutes": "144",
            "prolonged-hysteresis-seconds": "60",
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
    assert_eq!(redacted["alerting"]["threshold-watts"], "3600");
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
        [None, Some(Arc::new(Capture)), Some(alerting_runner), None],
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
    assert_eq!(
        board.snapshot()[SlotId::DataCaptureMonitoring.index()].state,
        ServiceState::Stopped
    );
    assert_eq!(
        board.snapshot()[SlotId::Alerting.index()].state,
        ServiceState::Stopped
    );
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
        [None, Some(Arc::new(Capture)), Some(alerting_runner), None],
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
        [None, Some(Arc::new(Capture)), None, None],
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

/// @brief Mock `WebPushSender` recording encrypted requests and simulating scripted outcomes.
struct MockWebPushSender {
    requests: Mutex<Vec<WebPushHttpRequest>>,
    gone_endpoint: Option<String>,
}

impl MockWebPushSender {
    fn new(gone_endpoint: Option<&str>) -> Self {
        Self {
            requests: Mutex::new(Vec::new()),
            gone_endpoint: gone_endpoint.map(str::to_owned),
        }
    }

    fn requests(&self) -> Vec<WebPushHttpRequest> {
        self.requests.lock().unwrap().clone()
    }
}

impl WebPushSender for MockWebPushSender {
    fn send(&self, request: &WebPushHttpRequest) -> WebPushSendOutcome {
        self.requests.lock().unwrap().push(request.clone());
        if self.gone_endpoint.as_deref() == Some(request.endpoint.as_str()) {
            WebPushSendOutcome::Gone(410)
        } else {
            WebPushSendOutcome::Accepted
        }
    }
}

/// @brief Helper `hkdf::KeyType` adapter for decrypting RFC 8291 payloads in tests.
struct TestHkdfLen(usize);

impl hkdf::KeyType for TestHkdfLen {
    fn len(&self) -> usize {
        self.0
    }
}

/// @brief DES-131, DES-132, REQ-117, REQ-118, REQ-119 (TST-068): verifies RFC 8292 ES256
///        VAPID JWT verification, RFC 8291 `aes128gcm` round-trip decryption, atomic `0600`
///        persistence, HTTPS validation, `410 Gone` subscription pruning, and status redaction.
/// @satisfies DES-131 DES-132 REQ-117 REQ-118 REQ-119 TST-068
#[test]
fn test_web_push_rfc8292_jwt_rfc8291_roundtrip_0600_store_pruning_and_redaction() {
    let sandbox = TempDir::new("webpush-crypto");
    let store_path = sandbox.path().join("webpush.json");

    // Generate simulated browser P-256 subscription keys + 16-byte auth secret.
    let rng = SystemRandom::new();
    let ua_private = EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng).unwrap();
    let ua_public = ua_private.compute_public_key().unwrap();
    let ua_public_b64 = URL_SAFE_NO_PAD.encode(ua_public.as_ref());
    let mut auth_secret = [0_u8; 16];
    rng.fill(&mut auth_secret).unwrap();
    let auth_b64 = URL_SAFE_NO_PAD.encode(auth_secret);

    let active_endpoint = "https://web.push.apple.com/QActiveSubscriptionToken";
    let expired_endpoint = "https://fcm.googleapis.com/fcm/send/QExpiredToken";
    let sender = Arc::new(MockWebPushSender::new(Some(expired_endpoint)));
    let manager = WebPushManager::new(Some(store_path.clone()), sender.clone(), false);

    // 1. Atomic 0600 file creation.
    assert!(store_path.exists(), "webpush.json persisted immediately");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&store_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "webpush.json must have 0600 permissions");
    }

    // 2. Endpoint validation rejects HTTP and loopback/private hosts.
    assert!(manager
        .subscribe("http://web.push.apple.com/test", &ua_public_b64, &auth_b64, "ios", None)
        .is_err());
    assert!(manager
        .subscribe("https://127.0.0.1/push", &ua_public_b64, &auth_b64, "ios", None)
        .is_err());
    assert!(manager
        .subscribe("https://192.168.1.5/push", &ua_public_b64, &auth_b64, "ios", None)
        .is_err());

    // 3. Subscribe active + expired endpoints with reverse-proxy X-Forwarded-Host.
    assert_eq!(
        manager
            .subscribe(
                active_endpoint,
                &ua_public_b64,
                &auth_b64,
                "ios/mobile",
                Some("energy.example.com"),
            )
            .unwrap(),
        1
    );
    assert_eq!(
        manager
            .subscribe(
                expired_endpoint,
                &ua_public_b64,
                &auth_b64,
                "android/mobile",
                Some("energy.example.com"),
            )
            .unwrap(),
        2
    );

    // 4. Dispatch payload -> active accepted, expired 410 pruned automatically.
    let payload = WebPushPayload {
        title: "Power Alert ARMED".to_owned(),
        body: "Load 4500 W exceeded threshold 4200 W.".to_owned(),
        tag: "eastronsdm-alert".to_owned(),
        event: "armed".to_owned(),
        badge_count: Some(1),
        timestamp_epoch: 1_797_156_000,
    };
    let report = manager.dispatch_payload(&payload, "high");
    assert_eq!(report.sent, 1);
    assert_eq!(report.pruned, 1);
    assert_eq!(report.failed, 0);
    assert_eq!(report.subscription_count, 1);

    let sent_reqs = sender.requests();
    assert_eq!(sent_reqs.len(), 2);
    let active_req = sent_reqs
        .iter()
        .find(|r| r.endpoint == active_endpoint)
        .expect("active request recorded");

    // 5. Verify RFC 8292 ES256 VAPID JWT cryptographically using VAPID public key.
    let auth_header = &active_req.authorization;
    assert!(auth_header.starts_with("vapid t="));
    let (jwt_part, key_part) = auth_header
        .strip_prefix("vapid t=")
        .unwrap()
        .split_once(", k=")
        .unwrap();
    assert_eq!(key_part, manager.public_key_b64());
    let parts: Vec<&str> = jwt_part.split('.').collect();
    assert_eq!(parts.len(), 3);
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    let sig_bytes = URL_SAFE_NO_PAD.decode(parts[2]).unwrap();
    assert_eq!(sig_bytes.len(), 64, "ES256 JWS signature must be 64 bytes");
    let vapid_pub_bytes = URL_SAFE_NO_PAD.decode(key_part).unwrap();
    SigPublicKey::new(&ECDSA_P256_SHA256_FIXED, &vapid_pub_bytes)
        .verify(signing_input.as_bytes(), &sig_bytes)
        .expect("VAPID ES256 JWT signature must verify");
    let claims: Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
    assert_eq!(claims["aud"], "https://web.push.apple.com");
    assert_eq!(claims["sub"], "https://energy.example.com");

    // 6. Decrypt RFC 8291 aes128gcm body using simulated client private key to verify bit-exact plaintext.
    let body = &active_req.body;
    assert!(body.len() > 86 + 16);
    let salt = &body[0..16];
    let idlen = body[20] as usize;
    assert_eq!(idlen, 65);
    let as_public = &body[21..86];
    let mut ciphertext = body[86..].to_vec();

    let ecdh_secret = agreement::agree_ephemeral(
        ua_private,
        &UnparsedPublicKey::new(&agreement::ECDH_P256, as_public),
        |shared| shared.to_vec(),
    )
    .unwrap();
    let prk_key = hkdf::Salt::new(hkdf::HKDF_SHA256, &auth_secret).extract(&ecdh_secret);
    let mut key_info = Vec::new();
    key_info.extend_from_slice(b"WebPush: info\0");
    key_info.extend_from_slice(ua_public.as_ref());
    key_info.extend_from_slice(as_public);
    let mut ikm = [0_u8; 32];
    prk_key
        .expand(&[&key_info], TestHkdfLen(32))
        .unwrap()
        .fill(&mut ikm)
        .unwrap();
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(&ikm);
    let mut cek = [0_u8; 16];
    prk.expand(&[b"Content-Encoding: aes128gcm\0"], TestHkdfLen(16))
        .unwrap()
        .fill(&mut cek)
        .unwrap();
    let mut nonce_bytes = [0_u8; 12];
    prk.expand(&[b"Content-Encoding: nonce\0"], TestHkdfLen(12))
        .unwrap()
        .fill(&mut nonce_bytes)
        .unwrap();
    let key = LessSafeKey::new(UnboundKey::new(&aead::AES_128_GCM, &cek).unwrap());
    let decrypted = key
        .open_in_place(Nonce::assume_unique_for_key(nonce_bytes), Aad::empty(), &mut ciphertext)
        .expect("RFC 8291 aes128gcm decryption must succeed");
    assert_eq!(*decrypted.last().unwrap(), 0x02, "RFC 8188 final delimiter");
    let plaintext = &decrypted[..decrypted.len() - 1];
    let decoded_payload: Value = serde_json::from_slice(plaintext).unwrap();
    assert_eq!(decoded_payload["title"], "Power Alert ARMED");
    assert_eq!(decoded_payload["event"], "armed");
    assert_eq!(decoded_payload["badge_count"], 1);

    // 7. Verify status_json strictly redacts secrets and endpoints (REQ-119).
    let status = manager.status_json();
    let status_text = status.to_string();
    assert_eq!(status["enabled"], true);
    assert_eq!(status["subscription_count"], 1);
    assert!(!status_text.contains(active_endpoint));
    assert!(!status_text.contains(&ua_public_b64));
    assert!(!status_text.contains(&auth_b64));

    // 8. Reload from disk preserves VAPID key and pruned subscription list.
    let reloaded = WebPushManager::new(Some(store_path), sender, false);
    assert_eq!(reloaded.public_key_b64(), manager.public_key_b64());
    assert_eq!(reloaded.subscription_count(), 1);
}

/// @brief REQ-118, REQ-119 (TST-068): `Alerting` runner dispatches Web Push on arming and
///        disarming transitions to every registered subscriber, even when Pushover is completely
///        unconfigured.
/// @satisfies REQ-118 REQ-119 TST-068
#[test]
fn test_alerting_dispatches_web_push_without_pushover() {
    let sandbox = TempDir::new("alerting-webpush");
    let rng = SystemRandom::new();
    let ua_private = EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng).unwrap();
    let ua_public_b64 = URL_SAFE_NO_PAD.encode(ua_private.compute_public_key().unwrap().as_ref());
    let mut auth = [0_u8; 16];
    rng.fill(&mut auth).unwrap();
    let auth_b64 = URL_SAFE_NO_PAD.encode(auth);

    let wp_sender = Arc::new(MockWebPushSender::new(None));
    let wp_manager = Arc::new(WebPushManager::new(
        Some(sandbox.path().join("webpush.json")),
        wp_sender.clone(),
        false,
    ));
    wp_manager
        .subscribe(
            "https://web.push.apple.com/QTestAlertSub",
            &ua_public_b64,
            &auth_b64,
            "ios/mobile",
            None,
        )
        .unwrap();
    wp_manager
        .subscribe(
            "https://fcm.googleapis.com/fcm/send/QTestAlertSubTwo",
            &ua_public_b64,
            &auth_b64,
            "android/mobile",
            None,
        )
        .unwrap();

    let mut schema = config::default_config();
    schema["alerting"]["check-seconds"] = json!("1");
    schema["alerting"]["threshold-watts"] = json!("3000");
    schema["alerting"]["hysteresis-seconds"] = json!("0");

    let board = Arc::new(ServiceBoard::with_web_push(0, Arc::clone(&wp_manager)));
    board.set_total_active_power(Some(3500.0));
    let logger = Arc::new(SyslogLogger::open("eastronsdmmonitor-wp-alert-test"));
    let configuration = Arc::new(RwLock::new(EffectiveConfig {
        schema,
        source_path: PathBuf::new(),
        loaded_at_epoch: 0,
    }));
    let metrics = Arc::new(Mutex::new(SystemSampler::new()));
    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        logger,
        configuration,
        metrics,
        [None, None, Some(Arc::new(Alerting::new())), None],
    );
    supervisor.start_all();
    wait_until(Duration::from_secs(6), || !wp_sender.requests().is_empty());

    // Drop power below threshold to trigger Disarmed Web Push too; each transition must
    // reach every registered subscriber (REQ-118).
    board.set_total_active_power(Some(1000.0));
    wait_until(Duration::from_secs(6), || wp_sender.requests().len() >= 4);
    let requests = wp_sender.requests();
    assert_eq!(requests.len(), 4);
    for endpoint in [
        "https://web.push.apple.com/QTestAlertSub",
        "https://fcm.googleapis.com/fcm/send/QTestAlertSubTwo",
    ] {
        assert_eq!(
            requests.iter().filter(|req| req.endpoint == endpoint).count(),
            2,
            "armed and disarmed notifications reach {endpoint}"
        );
    }

    let outcome = supervisor.stop_all(Duration::from_secs(5));
    assert_eq!(outcome.joined, 1);
}

/// @brief REQ-152, REQ-153, REQ-154 (TST-080): `POST /api/push/test` broadcasts the Web Push
///        test notification to every registered subscriber (ignoring any request body), delivers
///        exactly one Pushover test notification to the configured account, skips Pushover when
///        either credential is empty, and reports both channel outcomes without failing on
///        delivery errors.
/// @satisfies REQ-117 REQ-118 REQ-152 REQ-153 REQ-154 TST-080
#[test]
fn test_rest_push_test_broadcasts_to_all_subscribers_and_pushover() {
    let sandbox = TempDir::new("push-test-broadcast");
    let rng = SystemRandom::new();
    let ua_private = EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng).unwrap();
    let ua_public_b64 = URL_SAFE_NO_PAD.encode(ua_private.compute_public_key().unwrap().as_ref());
    let mut auth = [0_u8; 16];
    rng.fill(&mut auth).unwrap();
    let auth_b64 = URL_SAFE_NO_PAD.encode(auth);

    // Level 0: `PushoverCredentials::from_schema` decodes the alerting account; schema defaults
    // leave the account unconfigured, explicit credentials configure it (REQ-153).
    let mut schema = config::default_config();
    assert!(!PushoverCredentials::from_schema(&schema).configured());
    schema["alerting"]["pushover-token"] = json!("test-app-token");
    schema["alerting"]["pushover-user"] = json!("test-user-key");
    schema["alerting"]["pushover-priority"] = json!("1");
    let configured = PushoverCredentials::from_schema(&schema);
    assert!(configured.configured());
    assert_eq!(configured.priority, 1);
    let message = format_test_notification(&configured);
    assert_eq!(message.token, "test-app-token");
    assert_eq!(message.user, "test-user-key");
    assert_eq!(message.priority, 1);
    assert!(message.title.ends_with("*** Test Notification ***"));

    // Level 1: two registered subscribers, one Pushover recorder, and the shared REST handler.
    let wp_sender = Arc::new(MockWebPushSender::new(None));
    let wp_manager = Arc::new(WebPushManager::new(
        Some(sandbox.path().join("webpush.json")),
        wp_sender.clone(),
        false,
    ));
    let first = "https://web.push.apple.com/QPushTestSubOne";
    let second = "https://fcm.googleapis.com/fcm/send/QPushTestSubTwo";
    wp_manager
        .subscribe(first, &ua_public_b64, &auth_b64, "ios/mobile", None)
        .unwrap();
    wp_manager
        .subscribe(second, &ua_public_b64, &auth_b64, "android/mobile", None)
        .unwrap();
    let pushover = Arc::new(MockPushoverSender::default());
    let board = Arc::new(
        ServiceBoard::with_web_push(0, Arc::clone(&wp_manager))
            .with_pushover(Arc::clone(&pushover) as Arc<dyn PushoverSender>),
    );
    let configuration = Arc::new(RwLock::new(EffectiveConfig {
        schema,
        source_path: PathBuf::new(),
        loaded_at_epoch: 0,
    }));
    let logger = Arc::new(SyslogLogger::open("eastronsdmmonitor-push-test"));
    let rest = RestHandler::new(
        Arc::clone(&board),
        Arc::clone(&configuration),
        Arc::new(Mutex::new(SystemSampler::new())),
        logger,
        4242,
    );
    let post_test = |body: &[u8]| {
        rest.handle(&Request {
            method: "POST".to_owned(),
            target: "/api/push/test".to_owned(),
            headers: vec![
                ("Host".to_owned(), "monitor.example.com".to_owned()),
                ("Content-Type".to_owned(), "application/json".to_owned()),
            ],
            body: body.to_vec(),
        })
    };

    // Level 2: a stale per-endpoint filter in the body is ignored; every subscriber is served
    // (REQ-152) and exactly one Pushover test notification reaches the account (REQ-153).
    let response = post_test(br#"{"endpoint":"https://web.push.apple.com/QPushTestSubOne"}"#);
    assert_eq!(response.status, 200);
    let doc: Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(doc["sent"], 2);
    assert_eq!(doc["pruned"], 0);
    assert_eq!(doc["failed"], 0);
    assert_eq!(doc["subscription_count"], 2);
    assert_eq!(doc["pushover"]["configured"], true);
    assert_eq!(doc["pushover"]["sent"], true);
    assert!(doc["pushover"]["error"].is_null());
    let requests = wp_sender.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests.iter().filter(|req| req.endpoint == first).count(), 1);
    assert_eq!(requests.iter().filter(|req| req.endpoint == second).count(), 1);
    let delivered = pushover.messages();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].token, "test-app-token");
    assert_eq!(delivered[0].user, "test-user-key");
    assert_eq!(delivered[0].priority, 1);
    assert_eq!(delivered[0].message, message.message);
    assert!(delivered[0].title.ends_with("*** Test Notification ***"));

    // A Pushover delivery error is reported (REQ-154), never fatal, and never blocks the
    // Web Push broadcast.
    pushover.set_error(Some("simulated 503"));
    let response = post_test(b"{}");
    assert_eq!(response.status, 200);
    let doc: Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(doc["sent"], 2);
    assert_eq!(doc["pushover"]["configured"], true);
    assert_eq!(doc["pushover"]["sent"], false);
    assert_eq!(doc["pushover"]["error"], "simulated 503");
    assert_eq!(wp_sender.requests().len(), 4);
    assert_eq!(pushover.messages().len(), 2);

    // An empty credential skips the Pushover leg while the broadcast continues (REQ-153).
    pushover.set_error(None);
    configuration.write().unwrap().schema["alerting"]["pushover-token"] = json!("");
    let response = post_test(b"{}");
    assert_eq!(response.status, 200);
    let doc: Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(doc["sent"], 2);
    assert_eq!(doc["pushover"]["configured"], false);
    assert_eq!(doc["pushover"]["sent"], false);
    assert!(doc["pushover"]["error"].is_null());
    assert_eq!(pushover.messages().len(), 2);
    assert_eq!(wp_manager.subscription_count(), 2);
}

/// @brief TST-081 (REQ-100, REQ-104, REQ-107, REQ-108, REQ-118, REQ-141, REQ-156 to REQ-160):
///        verifies prolonged-tolerance FSM transitions, curve-specific Pushover/Web Push messages,
///        non-alarming counting phase, expiry alarm activation, recovery, and ServiceBoard deferral.
/// @details expected_output = deterministic FSM transitions, messages referencing rapid-trip vs
///          prolonged-tolerance curves, and `is_update_deferred()` true during counting and armed;
///          expected_exception = none.
/// @satisfies TST-081 REQ-100 REQ-104 REQ-107 REQ-108 REQ-118 REQ-141 REQ-156 REQ-157 REQ-158 REQ-159 REQ-160
#[test]
fn test_prolonged_tolerance_fsm_messages_and_update_deferral() {
    let mut fsm = ProlongedStateMachine::new();
    let threshold = 2970.0;
    let prolonged_seconds = 144 * 60;
    let hysteresis = 60;

    assert_eq!(fsm.phase(), ProlongedPhase::Normal);
    assert!(!fsm.phase().is_alarm_active());

    // Below threshold stays normal.
    assert_eq!(
        fsm.evaluate(Some(2969.9), threshold, prolonged_seconds, hysteresis, 1000),
        ProlongedTransition::None
    );
    assert_eq!(fsm.phase(), ProlongedPhase::Normal);

    // Above threshold starts arming hysteresis; transient drop cancels back to normal.
    assert_eq!(
        fsm.evaluate(Some(3000.0), threshold, prolonged_seconds, hysteresis, 1015),
        ProlongedTransition::None
    );
    assert_eq!(fsm.phase(), ProlongedPhase::Arming);
    assert_eq!(
        fsm.evaluate(Some(2500.0), threshold, prolonged_seconds, hysteresis, 1045),
        ProlongedTransition::None
    );
    assert_eq!(fsm.phase(), ProlongedPhase::Normal);

    // Sustained overload for hysteresis enters Counting (no physical alarm!).
    assert_eq!(
        fsm.evaluate(Some(3050.0), threshold, prolonged_seconds, hysteresis, 2000),
        ProlongedTransition::None
    );
    assert_eq!(
        fsm.evaluate(Some(3050.0), threshold, prolonged_seconds, hysteresis, 2060),
        ProlongedTransition::Started {
            power_watts: 3050.0,
            at_epoch: 2060,
        }
    );
    assert_eq!(fsm.phase(), ProlongedPhase::Counting);
    assert!(!fsm.phase().is_alarm_active());
    assert_eq!(fsm.counting_remaining(prolonged_seconds, 2060), 8640);

    // Brief dip below threshold during counting starts disarming hysteresis without losing timer.
    assert_eq!(
        fsm.evaluate(Some(2800.0), threshold, prolonged_seconds, hysteresis, 2500),
        ProlongedTransition::None
    );
    assert_eq!(fsm.phase(), ProlongedPhase::DisarmingCounting);
    assert_eq!(
        fsm.evaluate(Some(3100.0), threshold, prolonged_seconds, hysteresis, 2530),
        ProlongedTransition::None
    );
    assert_eq!(fsm.phase(), ProlongedPhase::Counting);

    // Missing power cancels pending disarming hysteresis while keeping counting active.
    assert_eq!(
        fsm.evaluate(Some(2800.0), threshold, prolonged_seconds, hysteresis, 2600),
        ProlongedTransition::None
    );
    assert_eq!(fsm.phase(), ProlongedPhase::DisarmingCounting);
    assert_eq!(
        fsm.evaluate(None, threshold, prolonged_seconds, hysteresis, 2620),
        ProlongedTransition::None
    );
    assert_eq!(fsm.phase(), ProlongedPhase::Counting);

    // Full recovery during counting returns to Normal with RecoveredFromCounting notification.
    assert_eq!(
        fsm.evaluate(Some(2000.0), threshold, prolonged_seconds, hysteresis, 3000),
        ProlongedTransition::None
    );
    assert_eq!(
        fsm.evaluate(Some(2000.0), threshold, prolonged_seconds, hysteresis, 3060),
        ProlongedTransition::RecoveredFromCounting {
            power_watts: 2000.0,
            at_epoch: 3060,
            duration_seconds: 1000,
        }
    );
    assert_eq!(fsm.phase(), ProlongedPhase::Normal);

    // Re-enter Counting and expire after 144 minutes (8640 s) -> Armed (physical alarm ON).
    let mut fsm2 = ProlongedStateMachine::new();
    assert_eq!(
        fsm2.evaluate(Some(3200.0), threshold, prolonged_seconds, 0, 5000),
        ProlongedTransition::Started {
            power_watts: 3200.0,
            at_epoch: 5000,
        }
    );
    assert_eq!(
        fsm2.evaluate(Some(3200.0), threshold, prolonged_seconds, 0, 5000 + 8639),
        ProlongedTransition::None
    );
    assert_eq!(fsm2.phase(), ProlongedPhase::Counting);
    assert_eq!(
        fsm2.evaluate(Some(3200.0), threshold, prolonged_seconds, 0, 5000 + 8640),
        ProlongedTransition::Expired {
            power_watts: 3200.0,
            at_epoch: 5000 + 8640,
            elapsed_seconds: 8640,
        }
    );
    assert_eq!(fsm2.phase(), ProlongedPhase::Armed);
    assert!(fsm2.phase().is_alarm_active());

    // Recover after expiry -> Disarmed.
    assert_eq!(
        fsm2.evaluate(Some(1500.0), threshold, prolonged_seconds, 0, 5000 + 8700),
        ProlongedTransition::Disarmed {
            power_watts: 1500.0,
            at_epoch: 5000 + 8700,
            armed_duration_seconds: 60,
            total_duration_seconds: 8700,
        }
    );
    assert_eq!(fsm2.phase(), ProlongedPhase::Normal);
    assert!(!fsm2.phase().is_alarm_active());

    // Curve-specific message formatting (Pushover + Web Push).
    let rapid_wp = format_alert_payload(
        AlertTransition::Armed {
            power_watts: 3700.0,
            at_epoch: 5000,
        },
        3600,
    )
    .unwrap();
    assert!(rapid_wp.title.contains("Rapid-Trip"));
    assert!(rapid_wp.body.contains("Rapid-trip curve"));

    let started_po = format_prolonged_notification(
        ProlongedTransition::Started {
            power_watts: 3100.0,
            at_epoch: 5000,
        },
        2970,
        144,
        "tok",
        "usr",
        1,
    )
    .unwrap();
    assert!(started_po.title.contains("Prolonged Tolerance Started"));
    assert!(started_po.message.contains("no physical alarm"));
    assert!(started_po.message.contains("144 min"));

    let expired_po = format_prolonged_notification(
        ProlongedTransition::Expired {
            power_watts: 3100.0,
            at_epoch: 5000 + 8640,
            elapsed_seconds: 8640,
        },
        2970,
        144,
        "tok",
        "usr",
        1,
    )
    .unwrap();
    assert!(expired_po.title.contains("Prolonged Tolerance Alarm Armed"));
    assert!(expired_po.message.contains("Physical alarm activated"));

    let started_wp = format_prolonged_payload(
        ProlongedTransition::Started {
            power_watts: 3100.0,
            at_epoch: 5000,
        },
        2970,
        144,
    )
    .unwrap();
    assert_eq!(started_wp.tag, "eastronsdm-prolonged");
    assert!(started_wp.body.contains("no physical alarm"));
    assert!(started_wp.badge_count.is_none());

    let expired_wp = format_prolonged_payload(
        ProlongedTransition::Expired {
            power_watts: 3100.0,
            at_epoch: 5000 + 8640,
            elapsed_seconds: 8640,
        },
        2970,
        144,
    )
    .unwrap();
    assert_eq!(expired_wp.badge_count, Some(1));
    assert!(expired_wp.body.contains("Physical alarm activated"));

    // Level 0 aggregate dual-curve badge_count coherence (REQ-118, REQ-123, REQ-159).
    let rapid_disarm_while_prolonged_active = format_alert_payload_with_alarm_state(
        AlertTransition::Disarmed {
            power_watts: 3400.0,
            at_epoch: 6000,
            duration_seconds: 120,
        },
        3600,
        true,
    )
    .unwrap();
    assert_eq!(rapid_disarm_while_prolonged_active.badge_count, Some(1));

    let rapid_disarm_all_clear = format_alert_payload_with_alarm_state(
        AlertTransition::Disarmed {
            power_watts: 1500.0,
            at_epoch: 6100,
            duration_seconds: 220,
        },
        3600,
        false,
    )
    .unwrap();
    assert_eq!(rapid_disarm_all_clear.badge_count, Some(0));

    let prolonged_disarm_while_rapid_active = format_prolonged_payload_with_alarm_state(
        ProlongedTransition::Disarmed {
            power_watts: 3100.0,
            at_epoch: 6200,
            armed_duration_seconds: 300,
            total_duration_seconds: 9000,
        },
        3267,
        144,
        true,
    )
    .unwrap();
    assert_eq!(prolonged_disarm_while_rapid_active.badge_count, Some(1));

    let prolonged_disarm_all_clear = format_prolonged_payload_with_alarm_state(
        ProlongedTransition::Disarmed {
            power_watts: 1500.0,
            at_epoch: 6300,
            armed_duration_seconds: 400,
            total_duration_seconds: 9100,
        },
        3267,
        144,
        false,
    )
    .unwrap();
    assert_eq!(prolonged_disarm_all_clear.badge_count, Some(0));

    let prolonged_recovered_while_rapid_active = format_prolonged_payload_with_alarm_state(
        ProlongedTransition::RecoveredFromCounting {
            power_watts: 2000.0,
            at_epoch: 6400,
            duration_seconds: 300,
        },
        3267,
        144,
        true,
    )
    .unwrap();
    assert_eq!(prolonged_recovered_while_rapid_active.badge_count, Some(1));

    let prolonged_started_while_rapid_active = format_prolonged_payload_with_alarm_state(
        ProlongedTransition::Started {
            power_watts: 3700.0,
            at_epoch: 6500,
        },
        3267,
        144,
        true,
    )
    .unwrap();
    assert_eq!(prolonged_started_while_rapid_active.badge_count, Some(1));

    // ServiceBoard auto-update deferral covers prolonged counting too (REQ-141).
    let board = ServiceBoard::new(100);
    assert!(!board.is_update_deferred());
    board.set_prolonged_phase(ProlongedPhase::Counting);
    assert!(board.is_update_deferred());
    board.set_prolonged_phase(ProlongedPhase::Normal);
    assert!(!board.is_update_deferred());
    board.set_alert_phase(AlertPhase::Arming);
    assert!(board.is_update_deferred());
}

/// @brief Decrypt an RFC 8291 `aes128gcm` Web Push request body using the subscriber's private key.
/// @param body Raw encrypted HTTP body bytes.
/// @param ua_private Subscriber ephemeral ECDH P-256 private key (consumed).
/// @param ua_public_bytes Uncompressed 65-byte subscriber P-256 public key.
/// @param auth_secret 16-byte subscriber auth secret.
/// @return Decoded JSON payload.
fn decrypt_web_push_json(
    body: &[u8],
    ua_private: EphemeralPrivateKey,
    ua_public_bytes: &[u8],
    auth_secret: &[u8; 16],
) -> Value {
    let salt = &body[0..16];
    let as_public = &body[21..86];
    let mut ciphertext = body[86..].to_vec();
    let ecdh_secret = agreement::agree_ephemeral(
        ua_private,
        &UnparsedPublicKey::new(&agreement::ECDH_P256, as_public),
        |shared| shared.to_vec(),
    )
    .expect("ECDH agreement");
    let prk_key = hkdf::Salt::new(hkdf::HKDF_SHA256, auth_secret).extract(&ecdh_secret);
    let mut key_info = Vec::new();
    key_info.extend_from_slice(b"WebPush: info\0");
    key_info.extend_from_slice(ua_public_bytes);
    key_info.extend_from_slice(as_public);
    let mut ikm = [0_u8; 32];
    prk_key
        .expand(&[&key_info], TestHkdfLen(32))
        .expect("expand ikm")
        .fill(&mut ikm)
        .expect("fill ikm");
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(&ikm);
    let mut cek = [0_u8; 16];
    prk.expand(&[b"Content-Encoding: aes128gcm\0"], TestHkdfLen(16))
        .expect("expand cek")
        .fill(&mut cek)
        .expect("fill cek");
    let mut nonce_bytes = [0_u8; 12];
    prk.expand(&[b"Content-Encoding: nonce\0"], TestHkdfLen(12))
        .expect("expand nonce")
        .fill(&mut nonce_bytes)
        .expect("fill nonce");
    let key = LessSafeKey::new(UnboundKey::new(&aead::AES_128_GCM, &cek).expect("unbound key"));
    let decrypted = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce_bytes),
            Aad::empty(),
            &mut ciphertext,
        )
        .expect("RFC 8291 decryption");
    assert_eq!(*decrypted.last().expect("delimiter"), 0x02);
    serde_json::from_slice(&decrypted[..decrypted.len() - 1]).expect("valid payload JSON")
}

/// @brief Sequenced mock `PushoverSender` returning scripted per-call outcomes in order.
#[derive(Debug)]
struct SequencedPushoverSender {
    /// @brief Captured notifications in delivery order.
    sent: Mutex<Vec<PushoverMessage>>,
    /// @brief Remaining scripted outcomes popped from the front.
    outcomes: Mutex<std::collections::VecDeque<Result<(), String>>>,
}

impl SequencedPushoverSender {
    /// @brief Build a sender from scripted outcomes.
    /// @param outcomes Ordered outcomes returned by consecutive `send` calls.
    /// @return New sequenced mock sender.
    fn new(outcomes: Vec<Result<(), String>>) -> Self {
        Self {
            sent: Mutex::new(Vec::new()),
            outcomes: Mutex::new(outcomes.into()),
        }
    }

    /// @brief Snapshot captured Pushover messages.
    /// @return Cloned message list.
    fn messages(&self) -> Vec<PushoverMessage> {
        self.sent.lock().expect("sent lock").clone()
    }
}

impl PushoverSender for SequencedPushoverSender {
    /// @brief Record the message and return the next scripted outcome.
    /// @param payload Notification payload.
    /// @return Next scripted outcome (defaulting to `Ok(())`).
    fn send(&self, payload: &PushoverMessage) -> Result<(), String> {
        self.sent.lock().expect("sent lock").push(payload.clone());
        self.outcomes
            .lock()
            .expect("outcomes lock")
            .pop_front()
            .unwrap_or(Ok(()))
    }
}

/// @brief Sequenced mock `WebPushSender` returning scripted per-call outcomes in order.
#[derive(Debug)]
struct SequencedWebPushSender {
    /// @brief Captured HTTP requests in delivery order.
    requests: Mutex<Vec<WebPushHttpRequest>>,
    /// @brief Remaining scripted outcomes popped from the front.
    outcomes: Mutex<std::collections::VecDeque<WebPushSendOutcome>>,
}

impl SequencedWebPushSender {
    /// @brief Build a sender from scripted outcomes.
    /// @param outcomes Ordered outcomes returned by consecutive `send` calls.
    /// @return New sequenced mock sender.
    fn new(outcomes: Vec<WebPushSendOutcome>) -> Self {
        Self {
            requests: Mutex::new(Vec::new()),
            outcomes: Mutex::new(outcomes.into()),
        }
    }

    /// @brief Snapshot captured Web Push requests.
    /// @return Cloned request list.
    fn requests(&self) -> Vec<WebPushHttpRequest> {
        self.requests.lock().expect("requests lock").clone()
    }
}

impl WebPushSender for SequencedWebPushSender {
    /// @brief Record the request and return the next scripted outcome.
    /// @param request Encrypted HTTP push request.
    /// @return Next scripted outcome (defaulting to `Accepted`).
    fn send(&self, request: &WebPushHttpRequest) -> WebPushSendOutcome {
        self.requests.lock().expect("requests lock").push(request.clone());
        self.outcomes
            .lock()
            .expect("outcomes lock")
            .pop_front()
            .unwrap_or(WebPushSendOutcome::Accepted)
    }
}

/// @brief REQ-118, REQ-123, REQ-159 (TST-068, TST-081): Web Push `badge_count` must reflect
///        aggregate active alarm state across rapid-trip and prolonged-tolerance curves,
///        never emitting `badge_count: 0` while the other curve remains in `armed` or `disarming`.
/// @satisfies REQ-118 REQ-123 REQ-159 TST-068 TST-081
#[test]
fn test_web_push_badge_count_preserves_active_alarm_across_curves() {
    let sandbox = TempDir::new("badge-aggregate");
    let rng = SystemRandom::new();
    // Register 4 distinct subscribers so each transition message can be decrypted once with ring.
    let mut subs = Vec::new();
    let wp_sender = Arc::new(MockWebPushSender::new(None));
    let wp_manager = Arc::new(WebPushManager::new(
        Some(sandbox.path().join("webpush.json")),
        wp_sender.clone(),
        false,
    ));
    for idx in 0..4 {
        let ua_private = EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng).unwrap();
        let ua_public = ua_private.compute_public_key().unwrap();
        let ua_public_bytes = ua_public.as_ref().to_vec();
        let ua_public_b64 = URL_SAFE_NO_PAD.encode(&ua_public_bytes);
        let mut auth = [0_u8; 16];
        rng.fill(&mut auth).unwrap();
        let auth_b64 = URL_SAFE_NO_PAD.encode(auth);
        let endpoint = format!("https://web.push.apple.com/QBadgeAggregateSub{idx}");
        wp_manager
            .subscribe(&endpoint, &ua_public_b64, &auth_b64, "ios/mobile", None)
            .unwrap();
        subs.push((endpoint, ua_private, ua_public_bytes, auth));
    }

    let mut schema = config::default_config();
    schema["alerting"]["check-seconds"] = json!("1");
    schema["alerting"]["threshold-watts"] = json!("3600");
    schema["alerting"]["hysteresis-seconds"] = json!("2");
    schema["alerting"]["prolonged-threshold-watts"] = json!("3000");
    schema["alerting"]["prolonged-minutes"] = json!("144");
    schema["alerting"]["prolonged-hysteresis-seconds"] = json!("0");

    let board = Arc::new(ServiceBoard::with_web_push(0, Arc::clone(&wp_manager)));
    board.set_total_active_power(Some(3700.0));
    let logger = Arc::new(SyslogLogger::open("eastronsdmmonitor-badge-agg-test"));
    let configuration = Arc::new(RwLock::new(EffectiveConfig {
        schema,
        source_path: PathBuf::new(),
        loaded_at_epoch: 0,
    }));
    let metrics = Arc::new(Mutex::new(SystemSampler::new()));
    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        logger,
        configuration,
        metrics,
        [None, None, Some(Arc::new(Alerting::new())), None],
    );
    supervisor.start_all();

    // Wait for prolonged Started (4 reqs) + rapid Armed (4 reqs) = 8 requests total.
    wait_until(Duration::from_secs(8), || {
        board.alert_phase() == AlertPhase::Armed && wp_sender.requests().len() >= 8
    });

    // Drop power to 2000 W: prolonged recovers immediately (hysteresis 0) while rapid stays in
    // Disarming (alarm active!) for 2 s, then rapid disarms cleanly (both curves normal).
    board.set_total_active_power(Some(2000.0));
    wait_until(Duration::from_secs(8), || {
        board.alert_phase() == AlertPhase::Normal
            && board.prolonged_phase() == ProlongedPhase::Normal
            && wp_sender.requests().len() >= 16
    });

    let outcome = supervisor.stop_all(Duration::from_secs(5));
    assert_eq!(outcome.joined, 1);

    let requests = wp_sender.requests();
    assert_eq!(requests.len(), 16, "4 transitions x 4 subscribers");

    // Decrypt one copy of each of the 4 transitions using distinct subscriber keys.
    let mut payloads = Vec::new();
    for (transition_idx, (endpoint, ua_private, ua_public_bytes, auth)) in
        subs.into_iter().enumerate()
    {
        let chunk = &requests[transition_idx * 4..(transition_idx + 1) * 4];
        let req = chunk
            .iter()
            .find(|r| r.endpoint == endpoint)
            .expect("matching subscriber request");
        payloads.push(decrypt_web_push_json(&req.body, ua_private, &ua_public_bytes, &auth));
    }

    assert_eq!(payloads[0]["event"], "prolonged_started");
    assert!(payloads[0]["badge_count"].is_null());

    assert_eq!(payloads[1]["event"], "armed");
    assert_eq!(payloads[1]["badge_count"], 1);

    assert_eq!(payloads[2]["event"], "prolonged_recovered");
    assert_eq!(
        payloads[2]["badge_count"], 1,
        "prolonged recovery while rapid-trip is still disarming must keep badge_count=1"
    );

    assert_eq!(payloads[3]["event"], "disarmed");
    assert_eq!(
        payloads[3]["badge_count"], 0,
        "final rapid-trip disarm when both curves are normal clears badge_count to 0"
    );
}

/// @brief REQ-109, REQ-118 (TST-064, TST-081): same-tick simultaneous rapid-trip and prolonged
///        dispatches must preserve a first-dispatch failure in `application.alerting.pushover`
///        and `application.alerting.web_push` telemetry instead of masking it on second success,
///        and clear cleanly on a subsequent all-success tick.
/// @satisfies REQ-109 REQ-118 TST-064 TST-081
#[test]
fn test_same_tick_simultaneous_notifications_preserve_first_failure_in_telemetry() {
    let sandbox = TempDir::new("same-tick-telemetry");
    let rng = SystemRandom::new();
    let ua_private = EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng).unwrap();
    let ua_public_b64 = URL_SAFE_NO_PAD.encode(ua_private.compute_public_key().unwrap().as_ref());
    let mut auth = [0_u8; 16];
    rng.fill(&mut auth).unwrap();
    let auth_b64 = URL_SAFE_NO_PAD.encode(auth);

    let pushover = Arc::new(SequencedPushoverSender::new(vec![
        Err("simulated rapid HTTP 503".to_owned()),
        Ok(()),
        Ok(()),
        Ok(()),
    ]));
    let wp_sender = Arc::new(SequencedWebPushSender::new(vec![
        WebPushSendOutcome::Failed("simulated wp HTTP 503".to_owned()),
        WebPushSendOutcome::Accepted,
        WebPushSendOutcome::Accepted,
        WebPushSendOutcome::Accepted,
    ]));
    let wp_manager = Arc::new(WebPushManager::new(
        Some(sandbox.path().join("webpush.json")),
        wp_sender.clone(),
        false,
    ));
    wp_manager
        .subscribe(
            "https://web.push.apple.com/QSameTickSub",
            &ua_public_b64,
            &auth_b64,
            "ios/mobile",
            None,
        )
        .unwrap();

    let mut schema = config::default_config();
    schema["alerting"]["check-seconds"] = json!("1");
    schema["alerting"]["threshold-watts"] = json!("3600");
    schema["alerting"]["hysteresis-seconds"] = json!("0");
    schema["alerting"]["prolonged-threshold-watts"] = json!("3000");
    schema["alerting"]["prolonged-minutes"] = json!("144");
    schema["alerting"]["prolonged-hysteresis-seconds"] = json!("0");
    schema["alerting"]["pushover-token"] = json!("tok");
    schema["alerting"]["pushover-user"] = json!("usr");

    let board = Arc::new(ServiceBoard::with_web_push(0, Arc::clone(&wp_manager)));
    board.set_total_active_power(Some(3700.0));
    let logger = Arc::new(SyslogLogger::open("eastronsdmmonitor-same-tick-test"));
    let configuration = Arc::new(RwLock::new(EffectiveConfig {
        schema,
        source_path: PathBuf::new(),
        loaded_at_epoch: 0,
    }));
    let metrics = Arc::new(Mutex::new(SystemSampler::new()));
    let rest = RestHandler::new(
        Arc::clone(&board),
        Arc::clone(&configuration),
        Arc::clone(&metrics),
        Arc::clone(&logger),
        4242,
    );
    let get_alerting_status = || -> Value {
        let resp = rest.handle(&Request {
            method: "GET".to_owned(),
            target: "/api/status".to_owned(),
            headers: vec![("Host".to_owned(), "monitor.example.com".to_owned())],
            body: Vec::new(),
        });
        assert_eq!(resp.status, 200);
        let doc: Value = serde_json::from_slice(&resp.body).expect("status JSON");
        doc["application"]["alerting"].clone()
    };
    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        logger,
        configuration,
        metrics,
        [
            None,
            None,
            Some(Arc::new(Alerting::with_sender(
                Arc::clone(&pushover) as Arc<dyn PushoverSender>
            ))),
            None,
        ],
    );
    supervisor.start_all();

    // Tick 1: rapid Armed (fails) + prolonged Started (succeeds) in the same tick.
    wait_until(Duration::from_secs(6), || {
        let snap = get_alerting_status();
        pushover.messages().len() >= 2
            && wp_sender.requests().len() >= 2
            && snap["state"] == "armed"
            && snap["prolonged"]["state"] == "counting"
    });
    let snap1 = get_alerting_status();
    let po_err = snap1["pushover"]["last_error"]
        .as_str()
        .expect("first Pushover error must not be masked by second same-tick success");
    assert!(
        po_err.contains("simulated rapid HTTP 503"),
        "expected rapid Pushover error preserved, got: {po_err}"
    );
    let wp_err = snap1["web_push"]["last_error"]
        .as_str()
        .expect("first Web Push error must not be masked by second same-tick success");
    assert!(
        wp_err.contains("simulated wp HTTP 503"),
        "expected rapid Web Push error preserved, got: {wp_err}"
    );
    assert_eq!(
        snap1["web_push"]["last_outcome"],
        "partial (1 ok, 1 failed)",
        "same-tick Web Push outcome reflects partial delivery"
    );

    // Tick 2: drop power below both thresholds -> both dispatches succeed and clear last_error.
    board.set_total_active_power(Some(1000.0));
    wait_until(Duration::from_secs(6), || {
        let snap = get_alerting_status();
        pushover.messages().len() >= 4
            && wp_sender.requests().len() >= 4
            && snap["state"] == "normal"
            && snap["prolonged"]["state"] == "normal"
    });
    let snap2 = get_alerting_status();
    assert!(
        snap2["pushover"]["last_error"].is_null(),
        "subsequent all-success tick clears Pushover last_error"
    );
    assert!(
        snap2["web_push"]["last_error"].is_null(),
        "subsequent all-success tick clears Web Push last_error"
    );

    let outcome = supervisor.stop_all(Duration::from_secs(5));
    assert_eq!(outcome.joined, 1);
}
