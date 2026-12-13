//! @file eastronsdmmonitor_capture.rs
//! @brief HDT integration suite (Generator mode) covering TST-056 to TST-058 and TST-060 for the `data-capture-monitoring` slot of `eastronsdmmonitor`.
//! @details HDT static-analysis artifact (Generator mode, section 7.1):
//!          - UUTs and levels: L0 = `service::meter::crc`, `service::history::cutoff`,
//!            `config::parse_meters`, `config::default_config`, `service::history::History`
//!            (`insert`, `expire`, `latest`, `save`, `commit`, `load`, including the
//!            stop-token interruption of `load` and `save`, DES-114); L1 =
//!            `service::meter::read_metric` over a loopback stream; L3 = the embedded status
//!            application (`app.js`) executed by `node --test` with a stub DOM.
//!          - Call graph: `Capture::run` -> `Settings::load` -> `config::parse_meters`;
//!            `Capture::run` -> `history::cutoff` / `History::expire` / `acquire` ->
//!            `meter::read_metric` -> `meter::crc`; `Capture::run` -> `History::insert` /
//!            `History::save` / `History::load`; `Capture::run` -> `publish` ->
//!            `ServiceBoard::meters`; browser -> `renderMeters`.
//!          - External dependencies isolated: network (one loopback `TcpListener` pair driven by a
//!            scripted peer thread), filesystem (disposable sandboxes under the system temporary
//!            directory, removed on drop; the history directory name contains a space), clock
//!            (`cutoff` receives fixed epochs; `read_metric` only measures its own deadline),
//!            processes (Node is optional; the scenario prints `SKIP:` when absent, like the
//!            ShellCheck and ESLint phases of the CLI suite).
//!          - Test matrix (per UUT: happy / boundary / error): TST-056: ordered list accepted /
//!            empty list / broadcast, zero port, duplicate, host name, missing unit rejected;
//!            defaults 5, 300, 12; TST-057: CRC check value / frame property; valid fragmented
//!            reply / exception reply / corrupted CRC / foreign unit / NaN / silence; TST-058:
//!            round trip through files / calendar-month clamping / partial expiry / emptied shard
//!            deletion / truncated and misfiled records rejected; TST-060: units and placeholders /
//!            totals / placeholder states / offline keep.
//!          - Execution plan: CI gates L0 -> L1 -> L3 fail-fast outside test bodies; dev runs
//!            use `cargo test` for signal-rich output.
//!          - Quality checklist: deterministic, isolated, explicit expected outcomes, happy +
//!            boundary + error coverage per UUT.

use eastronsdmmonitor::service::history::{cutoff, Device, History, Sample, Values};
use eastronsdmmonitor::service::meter::{crc, read_metric, METRICS, TRANSACTION_TIMEOUT};
use eastronsdmmonitor::service::supervisor::StopToken;
use eastronsdmmonitor::{config, version_check};
use std::fs;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// @brief Repository root holding the tracked status application (L3).
const REPO_ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// @brief Seconds of one UTC day; the history shard granularity.
const DAY: i64 = 86_400;

/// @brief Epoch of 2026-12-13T00:00:00Z, the day of the synthetic samples.
const SAMPLE_DAY: i64 = 1_797_120_000;

/// @brief Binary record width of one history shard: eight epoch bytes plus one binary32 per metric.
const RECORD_WIDTH: u64 = 8 + METRICS.len() as u64 * 4;

/// @brief Counter keeping sandbox directory names unique per process.
static SANDBOX_COUNTER: AtomicU32 = AtomicU32::new(0);

// ---------------------------------------------------------------------------
// Sandboxes
// ---------------------------------------------------------------------------

/// @brief Disposable directory under the system temporary area.
/// @details Removed recursively on drop.
struct TempDir(PathBuf);

impl TempDir {
    /// @brief Allocate one unique sandbox directory.
    /// @param tag Scenario label embedded in the directory name.
    /// @return Sandbox rooted at a fresh directory.
    fn new(tag: &str) -> Self {
        let unique = format!(
            "eastronsdmmonitor-capture-{tag}-{}-{}",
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
}

impl Drop for TempDir {
    /// @brief Remove the sandbox tree, ignoring failures on shared temporary volumes.
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// @brief Locate one executable on `PATH` without failing when absent.
/// @param tool Executable file name to search for.
/// @return First matching path on `PATH`, or `None` when the tool is not installed.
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

/// @brief Build one sample whose every metric holds the same finite value.
/// @param value Value of every channel.
/// @return Values in `METRICS` order.
fn uniform(value: f32) -> Values {
    [value; METRICS.len()]
}

/// @brief File name of the committed shard of one device and UTC day.
/// @param endpoint Device endpoint.
/// @param unit Device unit.
/// @param day UTC day number.
/// @return Shard checkpoint file name.
fn shard_name(endpoint: &str, unit: u8, day: i64) -> String {
    format!("{endpoint}_{unit}_{day}.v1")
}

// ---------------------------------------------------------------------------
// L0: atomic helpers
// ---------------------------------------------------------------------------

/// @brief REQ-090 (TST-057): the checksum implements CRC-16/MODBUS.
/// @details expected_output = check value `0x4B37` for `123456789`, `0xCB71` for the request
///          header `01 04 00 00 00 02`, and zero over a frame carrying its own checksum;
///          expected_exception = none.
#[test]
fn test_crc16_matches_modbus_check_values() {
    assert_eq!(crc(b"123456789"), 0x4b37);
    let header = [0x01, 0x04, 0x00, 0x00, 0x00, 0x02];
    assert_eq!(crc(&header), 0xcb71);
    let mut frame = header.to_vec();
    frame.extend_from_slice(&crc(&header).to_le_bytes());
    assert_eq!(
        crc(&frame),
        0,
        "a frame with its checksum appended validates to zero"
    );
}

/// @brief REQ-092 (TST-058): the retention cutoff subtracts UTC calendar months, clamps the
///        day to the target month, and preserves the time of day.
/// @details expected_output = fixed civil dates rendered through `human_timestamp`;
///          expected_exception = none.
#[test]
fn test_cutoff_subtracts_calendar_months() {
    let cases = [
        (1_797_156_000, 12, "2025-12-13T10:00:00Z"),
        (1_797_156_000, 0, "2026-12-13T10:00:00Z"),
        (1_743_379_200, 12, "2024-03-31T00:00:00Z"),
        (1_743_379_200, 1, "2025-02-28T00:00:00Z"),
        (1_711_888_200, 12, "2023-03-31T12:30:00Z"),
        (1_774_915_200, 1, "2026-02-28T00:00:00Z"),
        (1_743_379_200, 24, "2023-03-31T00:00:00Z"),
    ];
    for (now, months, expected) in cases {
        assert_eq!(
            version_check::human_timestamp(cutoff(now, months)),
            expected,
            "now {now}, months {months}"
        );
    }
}

/// @brief REQ-087 (TST-056): meter list parsing accepts ordered `IP:port/unit` entries and
///        rejects malformed entries, broadcast units, zero ports, and duplicates.
/// @details expected_output = parsed device tuples in configuration order for valid lists and
///          an empty list for the default; `None` for every invalid list; expected_exception =
///          none.
#[test]
fn test_parse_meters_accepts_ordered_entries_and_rejects_invalid_lists() {
    let first: std::net::SocketAddr = "192.0.2.10:1470".parse().unwrap();
    let second: std::net::SocketAddr = "192.0.2.11:1470".parse().unwrap();
    assert_eq!(config::parse_meters(""), Some(Vec::new()));
    assert_eq!(
        config::parse_meters("192.0.2.10:1470/1,192.0.2.11:1470/3"),
        Some(vec![(first, 1), (second, 3)])
    );
    assert_eq!(
        config::parse_meters(" 192.0.2.11:1470/3 , 192.0.2.10:1470/247 "),
        Some(vec![(second, 3), (first, 247)]),
        "blanks around entries are tolerated and the order is preserved"
    );
    assert_eq!(
        config::parse_meters("192.0.2.10:1470/1,192.0.2.10:1470/3"),
        Some(vec![(first, 1), (first, 3)]),
        "two units behind one endpoint are distinct devices"
    );
    for invalid in [
        "192.0.2.10:1470/0",
        "192.0.2.10:1470/248",
        "192.0.2.10:0/1",
        "192.0.2.10:1470/1,192.0.2.10:1470/1",
        "192.0.2.10:1470/1, 192.0.2.10:1470/1",
        "meter.local:1470/1",
        "192.0.2.10:1470",
        "192.0.2.10:1470/",
        "192.0.2.10:1470/x",
        "/1",
        ",",
    ] {
        assert!(
            config::parse_meters(invalid).is_none(),
            "accepted {invalid:?}"
        );
    }
}

/// @brief REQ-088, REQ-092, REQ-093 (TST-056): the capture schema defaults equal `5`, `300`,
///        and `12` and the section exposes exactly four parameters.
/// @details expected_output = the `capture` section of `default_config`; expected_exception =
///          none.
#[test]
fn test_capture_schema_defaults_match_srs() {
    let defaults = config::default_config();
    assert_eq!(
        defaults["capture"],
        serde_json::json!({
            "devices": "",
            "poll-seconds": "5",
            "save-seconds": "300",
            "retention-months": "12",
            "data-dir": "~/.cache/eastronsdmmonitor",
        })
    );
    let section = config::section("capture").expect("capture section");
    let tokens: Vec<&str> = section.params.iter().map(|param| param.token).collect();
    assert_eq!(
        tokens,
        [
            "devices",
            "poll-seconds",
            "save-seconds",
            "retention-months",
            "data-dir",
        ]
    );
}

/// @brief REQ-092, REQ-093, REQ-094 (TST-058): shards round-trip through files, expire by the
///        calendar-month cutoff, and delete their checkpoint once emptied.
/// @details expected_output = three shard files after the first save, a reload equal to the
///          in-memory history, a one-record file after partial expiry, an empty directory after
///          full expiry, and `InvalidData` for truncated or misfiled records;
///          expected_exception = none.
#[test]
fn test_history_round_trips_expires_and_deletes_shards() {
    let sandbox = TempDir::new("history");
    let dir = sandbox.path().join("history dir");
    let endpoint: std::net::SocketAddr = "192.0.2.10:1470".parse().unwrap();
    let device_a: Device = (endpoint, 1);
    let device_b: Device = (endpoint, 3);
    let day = SAMPLE_DAY / DAY;
    let running = StopToken::new();
    assert!(
        History::load(&dir, &running)
            .unwrap()
            .latest(device_a)
            .is_none(),
        "missing directory"
    );

    let mut history = History::default();
    history.insert(device_a, (SAMPLE_DAY + 10, uniform(1.0)));
    history.insert(device_a, (SAMPLE_DAY + 86400 + 5, uniform(3.0)));
    history.insert(device_a, (SAMPLE_DAY + 20, uniform(2.0)));
    history.insert(device_b, (SAMPLE_DAY + 30, uniform(4.0)));
    let expected_a: Sample = (SAMPLE_DAY + 86400 + 5, uniform(3.0));
    assert_eq!(history.latest(device_a), Some(&expected_a));
    assert_eq!(
        history.latest(device_b).map(|sample| sample.0),
        Some(SAMPLE_DAY + 30)
    );
    history.save(&dir, &running).unwrap();
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let a_today = dir.join(shard_name("192.0.2.10:1470", 1, day));
    assert_eq!(
        names,
        [
            shard_name("192.0.2.10:1470", 1, day),
            shard_name("192.0.2.10:1470", 1, day + 1),
            shard_name("192.0.2.10:1470", 3, day),
        ]
    );
    assert_eq!(fs::metadata(&a_today).unwrap().len(), RECORD_WIDTH * 2);
    assert_eq!(
        fs::metadata(dir.join(shard_name("192.0.2.10:1470", 1, day + 1)))
            .unwrap()
            .len(),
        RECORD_WIDTH
    );

    let mut reloaded = History::load(&dir, &running).unwrap();
    assert_eq!(reloaded.latest(device_a), Some(&expected_a));
    assert_eq!(
        reloaded.latest(device_b).map(|sample| sample.1[12]),
        Some(4.0)
    );
    reloaded.save(&dir, &running).unwrap();
    assert_eq!(
        fs::metadata(&a_today).unwrap().len(),
        RECORD_WIDTH * 2,
        "a clean reload rewrites nothing"
    );

    reloaded.expire(SAMPLE_DAY + 15);
    assert_eq!(reloaded.latest(device_a), Some(&expected_a));
    reloaded.save(&dir, &running).unwrap();
    let mut bytes = Vec::new();
    fs::File::open(&a_today)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    assert_eq!(
        bytes.len() as u64,
        RECORD_WIDTH,
        "only the 20 s sample remains"
    );
    assert_eq!(
        i64::from_be_bytes(bytes[..8].try_into().unwrap()),
        SAMPLE_DAY + 20
    );

    reloaded.expire(SAMPLE_DAY + 2 * 86400);
    assert!(reloaded.latest(device_a).is_none());
    assert!(reloaded.latest(device_b).is_none());
    reloaded.save(&dir, &running).unwrap();
    assert_eq!(
        fs::read_dir(&dir).unwrap().count(),
        0,
        "emptied shards delete their files"
    );
    assert!(History::load(&dir, &running)
        .unwrap()
        .latest(device_b)
        .is_none());

    fs::write(&a_today, [0u8; 10]).unwrap();
    assert_eq!(
        History::load(&dir, &running)
            .expect_err("truncated record")
            .kind(),
        io::ErrorKind::InvalidData,
        "a truncated record is rejected"
    );
    let mut misfiled = Vec::new();
    misfiled.extend_from_slice(&(SAMPLE_DAY + 5 * DAY).to_be_bytes());
    for value in uniform(9.0) {
        misfiled.extend_from_slice(&value.to_be_bytes());
    }
    fs::write(&a_today, &misfiled).unwrap();
    assert_eq!(
        History::load(&dir, &running)
            .expect_err("misfiled record")
            .kind(),
        io::ErrorKind::InvalidData,
        "a record outside its shard day is rejected"
    );
    fs::remove_file(&a_today).unwrap();
    let mut staging = dir.join(shard_name("192.0.2.10:1470", 1, day));
    staging.set_extension("pending");
    fs::write(&staging, [0u8; 7]).unwrap();
    assert!(
        History::load(&dir, &running)
            .unwrap()
            .latest(device_a)
            .is_none(),
        "staging siblings are ignored"
    );
}

/// @brief DES-114 (REQ-092, REQ-093): the history load and the periodic checkpoint
///        observe the stop token and abort with `Interrupted`, while the final commit
///        ignores it.
/// @details expected_output = `load` returns `Interrupted` with a stopped token even when a
///          committed shard exists; `save` with a stopped token returns `Interrupted`,
///          writes nothing, and keeps the shard dirty; `commit` then writes the shard;
///          expected_exception = none.
#[test]
fn test_history_load_and_save_abort_on_stop_while_commit_completes() {
    let sandbox = TempDir::new("history-stop");
    let dir = sandbox.path().join("history dir");
    let endpoint: std::net::SocketAddr = "192.0.2.10:1470".parse().unwrap();
    let device: Device = (endpoint, 1);
    let mut history = History::default();
    history.insert(device, (SAMPLE_DAY + 10, uniform(1.0)));
    history.commit(&dir).unwrap();
    let stopped = StopToken::new();
    stopped.stop();
    assert_eq!(
        History::load(&dir, &stopped)
            .expect_err("stopped load")
            .kind(),
        io::ErrorKind::Interrupted
    );

    let mut pending = History::default();
    pending.insert(device, (SAMPLE_DAY + 20, uniform(2.0)));
    let error = pending.save(&dir, &stopped).expect_err("stopped save");
    assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    assert_eq!(
        fs::metadata(dir.join(shard_name("192.0.2.10:1470", 1, SAMPLE_DAY / DAY)))
            .map(|metadata| metadata.len())
            .expect("committed shard"),
        RECORD_WIDTH,
        "the aborted save left the committed shard untouched"
    );
    assert_eq!(
        History::load(&dir, &StopToken::new())
            .unwrap()
            .latest(device)
            .map(|sample| sample.0),
        Some(SAMPLE_DAY + 10),
        "the aborted save left the committed shard untouched"
    );
    pending.commit(&dir).unwrap();
    assert_eq!(
        History::load(&dir, &StopToken::new())
            .unwrap()
            .latest(device)
            .map(|sample| sample.0),
        Some(SAMPLE_DAY + 20)
    );
}

// ---------------------------------------------------------------------------
// L1: transactions over a loopback stream
// ---------------------------------------------------------------------------

/// @brief Append the CRC16 of `payload` to it, low byte first.
/// @param payload Frame without its checksum.
/// @return Complete frame.
fn frame(payload: &[u8]) -> Vec<u8> {
    let mut frame = payload.to_vec();
    frame.extend_from_slice(&crc(payload).to_le_bytes());
    frame
}

/// @brief Read one request from the peer and assert its exact wire bytes.
/// @param stream Peer carrying the client request.
/// @param header Expected request header; the checksum is derived from it.
fn expect_request(stream: &mut TcpStream, header: &[u8]) {
    let mut request = [0u8; 8];
    stream.read_exact(&mut request).unwrap();
    assert_eq!(request.as_slice(), frame(header).as_slice());
}

/// @brief REQ-089, REQ-090 (TST-057): the metric reader assembles fragmented replies, maps a
///        valid exception to an unavailable quantity, rejects corrupted or foreign frames, and
///        times out on silence.
/// @details expected_output = `Some(1.25)` for a reply delivered in three pieces, `None` for
///          the exception and for a NaN payload, `InvalidData` naming the checksum for the
///          corrupted frame, `InvalidData` naming the header for the foreign unit followed by
///          the same error on the desynchronized session (the caller discards it, REQ-089),
///          `TimedOut` after `TRANSACTION_TIMEOUT` for silence on a fresh session; every
///          request carries the exact RTU header and checksum; expected_exception = none.
#[test]
fn test_read_metric_validates_replies_over_loopback() {
    let listener = Arc::new(TcpListener::bind("127.0.0.1:0").unwrap());
    let address = listener.local_addr().unwrap();
    let mut client = TcpStream::connect(address).unwrap();
    let first = Arc::clone(&listener);
    let server = thread::spawn(move || {
        let (mut peer, _) = first.accept().unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        expect_request(&mut peer, &[1, 4, 0, 6, 0, 2]);
        let reply = frame(&[1, 4, 4, 0x3f, 0xa0, 0, 0]);
        for piece in [&reply[..2], &reply[2..5], &reply[5..]] {
            peer.write_all(piece).unwrap();
            thread::sleep(Duration::from_millis(20));
        }
        expect_request(&mut peer, &[3, 4, 0, 36, 0, 2]);
        peer.write_all(&frame(&[3, 0x84, 2])).unwrap();
        expect_request(&mut peer, &[1, 4, 0, 0, 0, 2]);
        let mut corrupted = frame(&[1, 4, 4, 0x3f, 0x80, 0, 0]);
        corrupted[8] ^= 0xff;
        peer.write_all(&corrupted).unwrap();
        expect_request(&mut peer, &[1, 4, 0, 0, 0, 2]);
        peer.write_all(&frame(&[1, 4, 4, 0x7f, 0xc0, 0, 0]))
            .unwrap();
        expect_request(&mut peer, &[1, 4, 0, 0, 0, 2]);
        peer.write_all(&frame(&[9, 4, 4, 0x3f, 0x80, 0, 0]))
            .unwrap();
        expect_request(&mut peer, &[1, 4, 0, 0, 0, 2]);
    });

    assert_eq!(read_metric(&mut client, 1, 6).unwrap(), Some(1.25));
    assert_eq!(read_metric(&mut client, 3, 36).unwrap(), None);
    let checksum_error = read_metric(&mut client, 1, 0).unwrap_err();
    assert_eq!(checksum_error.kind(), io::ErrorKind::InvalidData);
    assert_eq!(checksum_error.to_string(), "invalid RTU checksum");
    assert_eq!(
        read_metric(&mut client, 1, 0).unwrap(),
        None,
        "non-finite payload"
    );
    for _ in 0..2 {
        let header_error = read_metric(&mut client, 1, 0).unwrap_err();
        assert_eq!(header_error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(
            header_error.to_string(),
            "unexpected RTU header",
            "a foreign unit desynchronizes the session until it is discarded"
        );
    }
    drop(client);
    let mut fresh = TcpStream::connect(address).unwrap();
    let silent = thread::spawn(move || {
        let (mut peer, _) = listener.accept().unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        expect_request(&mut peer, &[1, 4, 0, 0, 0, 2]);
        thread::sleep(Duration::from_millis(1_000));
    });
    let started = Instant::now();
    let silence = read_metric(&mut fresh, 1, 0).unwrap_err();
    assert_eq!(silence.kind(), io::ErrorKind::TimedOut);
    assert!(started.elapsed() >= TRANSACTION_TIMEOUT && started.elapsed() < Duration::from_secs(5));
    server.join().unwrap();
    silent.join().unwrap();
}

// ---------------------------------------------------------------------------
// L3: embedded status application
// ---------------------------------------------------------------------------

/// @brief REQ-077, REQ-096, REQ-097 (TST-060): the embedded status application executed under
///        Node renders units, placeholders, and totals from cached REST documents and performs
///        no acquisition.
/// @details expected_output = `node --test --test-reporter=tap` exits `0` with four passing
///          subtests and no failing line; expected_exception = none. Installed-only condition:
///          Node absent prints `SKIP:` and returns.
#[test]
fn test_status_application_node_suite_renders_cached_meters() {
    let node = match optional_tool("node") {
        Some(path) => path,
        None => {
            eprintln!("SKIP: node not installed; the status application scenario cannot run.");
            return;
        }
    };
    let output = Command::new(&node)
        .args([
            "--test",
            "--test-reporter=tap",
            "tests/status_application.test.js",
        ])
        .current_dir(REPO_ROOT)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "node --test failed:\n{stdout}\n{stderr}"
    );
    assert!(stdout.contains("# pass 6\n"), "{stdout}");
    assert!(stdout.contains("# fail 0\n"), "{stdout}");
    assert!(!stdout.contains("not ok"), "{stdout}");
}
