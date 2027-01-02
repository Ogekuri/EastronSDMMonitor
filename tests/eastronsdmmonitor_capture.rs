//! @file eastronsdmmonitor_capture.rs
//! @brief HDT integration suite (Generator mode) covering TST-056 to TST-060 for the `data-capture-monitoring` slot of `eastronsdmmonitor`.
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

use eastronsdmmonitor::service::bus::{ModbusBus, FC04_MAX_ATTEMPTS, RETRY_SETTLE_DELAY};
use eastronsdmmonitor::service::capture::Capture;
use eastronsdmmonitor::service::history::{
    cutoff, write_dirty_snapshots, BucketRequest, Device, History, Sample, Values,
    MAX_HISTORY_BUCKETS,
};
use eastronsdmmonitor::service::http::{Handler, Request};
use eastronsdmmonitor::service::meter::{crc, read_metric, METRICS, TRANSACTION_TIMEOUT};
use eastronsdmmonitor::service::rest_api::{RestHandler, STATUS_PATH};
use eastronsdmmonitor::service::supervisor::{
    EffectiveConfig, ServiceBoard, StopToken, Supervisor,
};
use eastronsdmmonitor::service::syslog::{DebugSection, SyslogLogger};
use eastronsdmmonitor::service::system_metrics::SystemSampler;
use eastronsdmmonitor::{config, version_check};
use std::fs;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock};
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
/// @satisfies REQ-092 TST-058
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

/// @brief REQ-088, REQ-092, REQ-093, REQ-098, REQ-155 (TST-056, TST-070): the capture schema
///        defaults equal `5`, `300`, `12`, `~/.cache/eastronsdmmonitor`, and `600`, and the
///        section exposes all six canonical parameters.
/// @details expected_output = the `capture` section of `default_config`; expected_exception =
///          none.
/// @satisfies REQ-088 REQ-092 REQ-093 REQ-098 REQ-155 TST-056 TST-070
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
            "peak-hold-seconds": "600",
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
            "peak-hold-seconds",
        ]
    );
}

/// @brief REQ-092, REQ-093, REQ-094 (TST-058): shards round-trip through files, expire by the
///        calendar-month cutoff, report `ExpireStats`, and delete emptied and zero-byte expired
///        `.v1` shard files.
/// @details expected_output = three shard files after the first save, a reload equal to the
///          in-memory history, a one-record file after partial expiry, an empty directory after
///          full expiry, deletion of expired zero-byte `.v1` files, and `InvalidData` for
///          truncated or misfiled records; expected_exception = none.
/// @satisfies REQ-092 REQ-093 REQ-094 TST-058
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

    let partial_stats = reloaded.expire(SAMPLE_DAY + 15);
    assert_eq!(partial_stats.expired_samples, 1);
    assert_eq!(partial_stats.dirty_shards, 1);
    assert_eq!(partial_stats.emptied_shards, 0);
    assert!(partial_stats.any_changed());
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

    let full_stats = reloaded.expire(SAMPLE_DAY + 2 * 86400);
    assert_eq!(full_stats.expired_samples, 3);
    assert_eq!(full_stats.dirty_shards, 3);
    assert_eq!(full_stats.emptied_shards, 3);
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

    // Zero-byte `.v1` files on or before the cutoff day must be dirtied by `expire` and deleted.
    let expired_empty = dir.join(shard_name("192.0.2.10:1470", 1, day - 1));
    let retained_empty = dir.join(shard_name("192.0.2.10:1470", 1, day + 5));
    fs::write(&expired_empty, []).unwrap();
    fs::write(&retained_empty, []).unwrap();
    let mut empty_loaded = History::load(&dir, &running).unwrap();
    let empty_stats = empty_loaded.expire(SAMPLE_DAY);
    assert_eq!(empty_stats.expired_samples, 0);
    assert_eq!(empty_stats.dirty_shards, 1);
    assert_eq!(empty_stats.emptied_shards, 1);
    assert!(empty_stats.any_changed());
    let snaps = empty_loaded.snapshot_dirty_shards();
    assert_eq!(snaps.len(), 1);
    let (committed, err) = write_dirty_snapshots(&dir, &snaps, &running);
    assert!(err.is_none());
    empty_loaded.mark_snapshots_clean(&committed);
    assert!(!expired_empty.exists(), "expired 0-byte .v1 file must be deleted");
    assert!(retained_empty.exists(), "future 0-byte .v1 file must stay untouched");
    fs::remove_file(&retained_empty).unwrap();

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
/// @satisfies DES-114 REQ-092 REQ-093 REQ-094 TST-058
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

/// @brief REQ-077, REQ-096, REQ-097, REQ-120..REQ-129, REQ-132, REQ-133, REQ-144, REQ-145,
///        REQ-146..REQ-151, REQ-152, REQ-154 (TST-060, TST-069..TST-073, TST-075, TST-078,
///        TST-079, TST-080): the embedded
///        status application executed under Node renders units, placeholders, totals,
///        reverse-proxy relative URLs, multi-device profiles, pressure gauge with per-sensor
///        tiles, compact mobile stacked history chart with visible-window totals box, automatic
///        light/dark theming with conditional fallback, the persisted header theme slider
///        with its pre-paint inline script, and the Send Test Alert broadcast to every
///        subscriber and to the Pushover account with both channel outcomes rendered.
/// @details expected_output = `node --test --test-reporter=tap` exits `0` with thirty-three
///          passing subtests and no failing line; expected_exception = none. Installed-only
///          condition: Node absent prints `SKIP:` and returns.
/// @satisfies REQ-077 REQ-096 REQ-097 REQ-102 REQ-110 REQ-115 REQ-117 REQ-118 REQ-120 REQ-121 REQ-122 REQ-123 REQ-124 REQ-125 REQ-126 REQ-127 REQ-128 REQ-129 REQ-132 REQ-133 REQ-144 REQ-145 REQ-146 REQ-147 REQ-148 REQ-149 REQ-150 REQ-151 REQ-152 REQ-154 REQ-155 REQ-157 REQ-158 REQ-159 REQ-160 TST-060 TST-069 TST-070 TST-071 TST-072 TST-073 TST-075 TST-078 TST-079 TST-080 TST-081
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
    assert!(stdout.contains("# pass 33\n"), "{stdout}");
    assert!(stdout.contains("# fail 0\n"), "{stdout}");
    assert!(!stdout.contains("not ok"), "{stdout}");
}

/// @brief DES-133, REQ-115, REQ-116 (TST-067): bucketed consumption aggregates per-meter
///        energy counter deltas, falls back to active-power integration on coarse counters,
///        clamps large windows to 360 buckets, and checkpoints snapshots lock-free.
/// @details expected_output = meter A uses imported kWh counter delta (500 Wh), meter B falls
///          back to active power integration (600 W for 300 s -> 50 Wh), 1-year query yields
///          at most 360 buckets, and lock-free snapshot checkpoint persists and clears dirty flag;
///          expected_exception = none.
/// @satisfies DES-133 REQ-115 REQ-116 TST-067
#[test]
fn test_history_query_consumption_deltas_power_fallback_and_360_clamp() {
    let sandbox = TempDir::new("history-query");
    let endpoint: std::net::SocketAddr = "192.0.2.10:1470".parse().unwrap();
    let meter_a: Device = (endpoint, 1);
    let meter_b: Device = (endpoint, 2);

    let mut history = History::default();
    let make_values = |power_w: f32, imported_kwh: f32| -> Values {
        let mut vals = [f32::NAN; METRICS.len()];
        vals[2] = power_w;
        vals[8] = imported_kwh;
        vals[12] = imported_kwh;
        vals
    };

    // Meter A: counter rises from 10.000 kWh to 10.500 kWh across a 300s bucket -> 500 Wh.
    history.insert(meter_a, (SAMPLE_DAY + 60, make_values(2000.0, 10.0)));
    history.insert(meter_a, (SAMPLE_DAY + 240, make_values(2500.0, 10.5)));

    // Meter B: coarse counter stays at 5.000 kWh (0 delta) while active power is 600 W for 180s -> 30 Wh integrated.
    history.insert(meter_b, (SAMPLE_DAY + 60, make_values(600.0, 5.0)));
    history.insert(meter_b, (SAMPLE_DAY + 240, make_values(600.0, 5.0)));

    let doc = history.query_consumption(SAMPLE_DAY, SAMPLE_DAY + 600, Some(300), &[meter_a, meter_b]);
    assert_eq!(doc["bucket_seconds"], 300);
    assert_eq!(doc["available_from"], SAMPLE_DAY + 60);
    assert_eq!(doc["available_to"], SAMPLE_DAY + 240);
    let buckets = doc["buckets"].as_array().expect("buckets array");
    assert_eq!(buckets.len(), 2);
    let b0 = &buckets[0]["by_device"];
    assert_eq!(b0["192.0.2.10:1470/1"]["energy_wh"], 500.0);
    assert_eq!(b0["192.0.2.10:1470/1"]["avg_power_w"], 2250.0);
    assert_eq!(b0["192.0.2.10:1470/1"]["peak_power_w"], 2500.0);
    assert_eq!(b0["192.0.2.10:1470/2"]["energy_wh"], 30.0);
    assert_eq!(buckets[0]["total_energy_wh"], 530.0);

    // 1-year window with tiny requested bucket MUST clamp to <= MAX_HISTORY_BUCKETS (360).
    let year_doc = history.query_consumption(
        SAMPLE_DAY - 365 * DAY,
        SAMPLE_DAY + DAY,
        Some(60),
        &[meter_a, meter_b],
    );
    let year_buckets = year_doc["buckets"].as_array().expect("year buckets");
    assert!(
        year_buckets.len() <= MAX_HISTORY_BUCKETS,
        "clamped to {} buckets, got {}",
        MAX_HISTORY_BUCKETS,
        year_buckets.len()
    );

    // Lock-free dirty shard snapshot checkpoint (DES-133).
    let snaps = history.snapshot_dirty_shards();
    assert_eq!(snaps.len(), 2);
    let (committed, err) = write_dirty_snapshots(sandbox.path(), &snaps, &StopToken::new());
    assert!(err.is_none());
    assert_eq!(committed.len(), 2);
    history.mark_snapshots_clean(&committed);
    assert!(history.snapshot_dirty_shards().is_empty());
    let reloaded = History::load(sandbox.path(), &StopToken::new()).unwrap();
    assert_eq!(reloaded.latest(meter_a).map(|s| s.0), Some(SAMPLE_DAY + 240));
}

/// @brief REQ-115, REQ-116 (TST-067): UTC calendar-month bucketing spans exact 28..=31 day months
///        (leap and non-leap years) clamped to 360 buckets, and unaligned 6h/60s queries fit in
///        360 one-minute buckets without degrading to 5m.
/// @details expected_output = `BucketRequest::Month` across 2024-01..2025-03 emits exact leap
///          (29d) and non-leap (28d) February spans with `bucket_unit == "month"` and accurate
///          per-month energy summation; 40-year month query clamps to `MAX_HISTORY_BUCKETS`;
///          unaligned 6h window with `Some(60)` yields `bucket_seconds == 60`, `bucket_unit == "seconds"`,
///          and 360 one-minute buckets covering the live minute; cross-bucket power integration
///          preserves boundary energy; expected_exception = none.
/// @satisfies REQ-115 REQ-116 TST-067
#[test]
fn test_history_query_month_buckets_and_unaligned_6h_60s_fit() {
    let endpoint: std::net::SocketAddr = "192.0.2.10:1470".parse().unwrap();
    let meter_a: Device = (endpoint, 1);
    let meter_b: Device = (endpoint, 2);
    let meters = [
        config::ConfiguredMeter {
            socket: endpoint,
            unit: 1,
            label: Some("Main".to_owned()),
        },
        config::ConfiguredMeter {
            socket: endpoint,
            unit: 2,
            label: Some("Aux".to_owned()),
        },
    ];
    let make_values = |power_w: f32, imported_kwh: f32| -> Values {
        let mut vals = [f32::NAN; METRICS.len()];
        vals[2] = power_w;
        vals[8] = imported_kwh;
        vals[12] = imported_kwh;
        vals
    };

    // UTC epoch anchors:
    // 2024-01-01T00:00:00Z = 1704067200 (leap year 2024: Jan=31d, Feb=29d, Mar=31d, Apr=30d)
    // 2025-01-01T00:00:00Z = 1735689600 (non-leap 2025: Jan=31d, Feb=28d, Mar=31d)
    const JAN_2024: i64 = 1_704_067_200;
    const FEB_2024: i64 = JAN_2024 + 31 * DAY;
    const MAR_2024: i64 = FEB_2024 + 29 * DAY;
    const APR_2024: i64 = MAR_2024 + 31 * DAY;
    const MAY_2024: i64 = APR_2024 + 30 * DAY;
    const JAN_2025: i64 = 1_735_689_600;
    const FEB_2025: i64 = JAN_2025 + 31 * DAY;
    const MAR_2025: i64 = FEB_2025 + 28 * DAY;

    let mut history = History::default();
    // Jan 2024: counter rises 100.000 -> 102.500 kWh (+2500 Wh), with boundary carry at Jan 31 23:59:55.
    history.insert(meter_a, (JAN_2024 + 3600, make_values(500.0, 100.0)));
    history.insert(meter_a, (FEB_2024 - 5, make_values(500.0, 102.5)));
    // Feb 2024 (29d leap): counter rises from carried 102.5 -> 104.0 kWh (+1500 Wh) across boundary.
    history.insert(meter_a, (FEB_2024 + 5, make_values(600.0, 102.6)));
    history.insert(meter_a, (FEB_2024 + 10 * DAY, make_values(600.0, 104.0)));
    // Mar 2024: isolated samples (gap > 1 day from Feb 11, so no stale carry) -> 110.0 -> 113.2 kWh (+3200 Wh).
    history.insert(meter_a, (MAR_2024 + 100, make_values(400.0, 110.0)));
    history.insert(meter_a, (MAR_2024 + 20 * DAY, make_values(400.0, 113.2)));

    // Query Jan..Apr 2024 (4 exact UTC months).
    let doc_2024 =
        history.query_consumption_with_bucket(JAN_2024 + 60, MAY_2024, BucketRequest::Month, &meters);
    assert_eq!(doc_2024["bucket_unit"], "month");
    assert_eq!(doc_2024["bucket_seconds"], 30 * DAY);
    assert_eq!(doc_2024["from"], JAN_2024);
    assert_eq!(doc_2024["to"], MAY_2024);
    let buckets_2024 = doc_2024["buckets"].as_array().expect("2024 month buckets");
    assert_eq!(buckets_2024.len(), 4);
    assert_eq!(buckets_2024[0]["start"], JAN_2024);
    assert_eq!(buckets_2024[0]["end"], FEB_2024);
    assert_eq!(buckets_2024[1]["start"], FEB_2024);
    assert_eq!(buckets_2024[1]["end"], MAR_2024); // 29-day leap February
    assert_eq!(buckets_2024[2]["start"], MAR_2024);
    assert_eq!(buckets_2024[2]["end"], APR_2024);
    assert_eq!(buckets_2024[3]["start"], APR_2024);
    assert_eq!(buckets_2024[3]["end"], MAY_2024); // 30-day April
    assert_eq!(
        buckets_2024[0]["by_device"]["192.0.2.10:1470/1"]["energy_wh"],
        2500.0
    );
    assert_eq!(
        buckets_2024[1]["by_device"]["192.0.2.10:1470/1"]["energy_wh"],
        1500.0
    );
    assert_eq!(
        buckets_2024[2]["by_device"]["192.0.2.10:1470/1"]["energy_wh"],
        3200.0
    );
    assert_eq!(doc_2024["total_energy_wh"], 7200.0);

    // Non-leap February 2025 has 28 days.
    let doc_2025 =
        history.query_consumption_with_bucket(JAN_2025, MAR_2025, BucketRequest::Month, &meters);
    let buckets_2025 = doc_2025["buckets"].as_array().expect("2025 month buckets");
    assert_eq!(buckets_2025.len(), 2);
    assert_eq!(
        buckets_2025[1]["end"].as_i64().unwrap() - buckets_2025[1]["start"].as_i64().unwrap(),
        28 * DAY
    );

    // 40-year monthly request clamps cleanly to MAX_HISTORY_BUCKETS (360 months).
    let clamped_months = history.query_consumption_with_bucket(
        JAN_2025 - 40 * 365 * DAY,
        MAR_2025,
        BucketRequest::Month,
        &meters,
    );
    assert_eq!(
        clamped_months["buckets"].as_array().unwrap().len(),
        MAX_HISTORY_BUCKETS
    );

    // Unaligned 6h window (21600s) requesting 60s buckets MUST stay at 60s with 360 buckets
    // aligned upward at the live end instead of degrading to 300s.
    let unaligned_from = SAMPLE_DAY + 25;
    let unaligned_to = unaligned_from + 6 * 3600;
    let last_bucket_start = ((unaligned_to + 59).div_euclid(60) - 1) * 60;
    // Straddle the boundary before the last minute with coarse counter (power-integration fallback)
    // to verify cross-bucket continuity without losing the tail interval.
    history.insert(meter_b, (last_bucket_start - 30, make_values(3600.0, 1.0)));
    history.insert(meter_b, (last_bucket_start - 10, make_values(3600.0, 1.0)));
    history.insert(meter_b, (last_bucket_start + 10, make_values(3600.0, 1.0)));

    let six_h_doc = history.query_consumption_with_bucket(
        unaligned_from,
        unaligned_to,
        BucketRequest::Seconds(60),
        &meters,
    );
    assert_eq!(six_h_doc["bucket_unit"], "seconds");
    assert_eq!(six_h_doc["bucket_seconds"], 60);
    let six_h_buckets = six_h_doc["buckets"].as_array().expect("6h buckets");
    assert_eq!(six_h_buckets.len(), MAX_HISTORY_BUCKETS);
    let last_bucket = six_h_buckets.last().unwrap();
    let prev_bucket = &six_h_buckets[MAX_HISTORY_BUCKETS - 2];
    assert_eq!(last_bucket["start"], last_bucket_start);
    assert_eq!(last_bucket["end"], last_bucket_start + 60);
    // Prev bucket integrated [t-30, t-10] (20s) + tail [t-10, t] (10s) = 30s at 3600 W -> 30.0 Wh.
    assert_eq!(
        prev_bucket["by_device"]["192.0.2.10:1470/2"]["energy_wh"],
        30.0
    );
    // Last bucket integrated [t, t+10] (10s) at 3600 W -> 10.0 Wh.
    assert_eq!(
        last_bucket["by_device"]["192.0.2.10:1470/2"]["energy_wh"],
        10.0
    );
}

/// @brief REQ-087, REQ-115 (TST-075): optional meter labels parse, validate, trim,
///        and propagate into `/api/history` `devices[].label`.
/// @details expected_output = valid labeled/unlabeled meters parse cleanly; invalid
///          labels (empty after `=`, >64 chars, control chars, duplicate `(socket, unit)`)
///          are rejected; `query_consumption_with_labels` emits string label or `null`;
///          expected_exception = none.
/// @satisfies REQ-087 REQ-115 TST-075
#[test]
fn test_meter_labels_parsing_validation_and_history_propagation() {
    let parsed = config::parse_meters_with_labels(
        "192.0.2.10:1470/1=UPS, 192.0.2.11:1470/3 = Main , 192.0.2.12:1470/5",
    )
    .expect("valid mixed labeled and unlabeled meters");
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[0].label.as_deref(), Some("UPS"));
    assert_eq!(parsed[1].label.as_deref(), Some("Main"));
    assert_eq!(parsed[2].label, None);

    let max_label = "A".repeat(config::MAX_METER_LABEL_CHARS);
    assert!(config::parse_meters_with_labels(&format!("192.0.2.10:1470/1={max_label}")).is_some());
    let over_label = "A".repeat(config::MAX_METER_LABEL_CHARS + 1);
    for invalid in [
        "192.0.2.10:1470/1=",
        "192.0.2.10:1470/1=   ",
        "192.0.2.10:1470/1=Bad\nLabel",
        "192.0.2.10:1470/1=UPS,192.0.2.10:1470/1=Main",
        &format!("192.0.2.10:1470/1={over_label}"),
    ] {
        assert!(
            config::parse_meters_with_labels(invalid).is_none(),
            "expected invalid meter label list: {invalid}"
        );
    }

    let history = History::default();
    let doc = history.query_consumption_with_labels(SAMPLE_DAY, SAMPLE_DAY + 600, Some(300), &parsed);
    let devices = doc["devices"].as_array().expect("devices array");
    assert_eq!(devices.len(), 3);
    assert_eq!(devices[0]["id"], "192.0.2.10:1470/1");
    assert_eq!(devices[0]["label"], "UPS");
    assert_eq!(devices[1]["id"], "192.0.2.11:1470/3");
    assert_eq!(devices[1]["label"], "Main");
    assert_eq!(devices[2]["id"], "192.0.2.12:1470/5");
    assert!(devices[2]["label"].is_null());
}

/// @brief Poll until `predicate` holds or `timeout` expires.
fn wait_until(timeout: Duration, mut predicate: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if predicate() {
            return true;
        }
        thread::sleep(Duration::from_millis(25));
    }
    predicate()
}

/// @brief REQ-092, REQ-093, REQ-094, DES-133 (TST-058): `Capture::run` immediately purges
///        expired shards (including zero-byte `.v1` files) on disk at startup and when
///        `capture:retention-months` shrinks on live configuration reload, without waiting
///        for `capture:save-seconds`.
/// @details expected_output = 18-month data shard and 18-month empty `.v1` shard are deleted
///          on disk immediately at startup under default 12-month retention; shrinking
///          `capture:retention-months` to `3` live immediately deletes the 6-month shard on
///          disk while retaining the 10-day shard both on disk and in memory;
///          expected_exception = none.
/// @satisfies DES-133 REQ-092 REQ-093 REQ-094 TST-058
#[test]
fn test_capture_runner_purges_expired_shards_on_startup_and_live_retention_reload() {
    let sandbox = TempDir::new("capture-retention-purge");
    let data_dir = sandbox.path().join("history");
    fs::create_dir_all(&data_dir).unwrap();

    let endpoint: std::net::SocketAddr = "192.0.2.10:1470".parse().unwrap();
    let device: Device = (endpoint, 1);
    let now = version_check::now_epoch();
    let old_epoch = now - 540 * DAY;
    let empty_old_day = (now - 560 * DAY).div_euclid(DAY);
    let mid_epoch = now - 180 * DAY;
    let recent_epoch = now - 10 * DAY;

    let mut seed = History::default();
    seed.insert(device, (old_epoch, uniform(1.0)));
    seed.insert(device, (mid_epoch, uniform(2.0)));
    seed.insert(device, (recent_epoch, uniform(3.0)));
    seed.commit(&data_dir).unwrap();

    let old_path = data_dir.join(shard_name("192.0.2.10:1470", 1, old_epoch.div_euclid(DAY)));
    let empty_old_path = data_dir.join(shard_name("192.0.2.10:1470", 1, empty_old_day));
    let mid_path = data_dir.join(shard_name("192.0.2.10:1470", 1, mid_epoch.div_euclid(DAY)));
    let recent_path = data_dir.join(shard_name(
        "192.0.2.10:1470",
        1,
        recent_epoch.div_euclid(DAY),
    ));
    fs::write(&empty_old_path, []).unwrap();
    assert!(old_path.exists());
    assert!(empty_old_path.exists());
    assert!(mid_path.exists());
    assert!(recent_path.exists());

    let mut schema = config::default_config();
    schema["capture"]["devices"] = serde_json::json!("");
    schema["capture"]["poll-seconds"] = serde_json::json!("60");
    schema["capture"]["save-seconds"] = serde_json::json!("3600");
    schema["capture"]["retention-months"] = serde_json::json!("12");
    schema["capture"]["data-dir"] = serde_json::json!(data_dir.to_string_lossy().as_ref());

    let board = Arc::new(ServiceBoard::new(now));
    let config_handle = Arc::new(RwLock::new(EffectiveConfig {
        schema: schema.clone(),
        source_path: sandbox.path().join("config.json"),
        loaded_at_epoch: now,
    }));
    let mut supervisor = Supervisor::new(
        Arc::clone(&board),
        Arc::new(SyslogLogger::open("eastronsdmmonitor-capture-test")),
        Arc::clone(&config_handle),
        Arc::new(Mutex::new(SystemSampler::new())),
        [None, Some(Arc::new(Capture)), None, None],
    );
    supervisor.start_all();

    // Startup purge must delete expired shards (including 0-byte `.v1`) immediately without waiting for save-seconds.
    assert!(
        wait_until(Duration::from_secs(3), || {
            !old_path.exists() && !empty_old_path.exists()
        }),
        "startup purge must delete expired data and zero-byte shards immediately"
    );
    assert!(mid_path.exists(), "6-month shard must remain under 12-month retention");
    assert!(recent_path.exists(), "10-day shard must remain under 12-month retention");
    {
        let hist = board.history.read().unwrap();
        assert_eq!(hist.available_range().0, Some(mid_epoch));
        assert_eq!(hist.available_range().1, Some(recent_epoch));
        assert!(
            hist.snapshot_dirty_shards().is_empty(),
            "startup purge must mark snapshots clean"
        );
    }

    // Live configuration reload shrinking retention-months from 12 -> 3 must purge the 6-month shard immediately.
    {
        let mut cfg = config_handle.write().unwrap();
        cfg.schema["capture"]["retention-months"] = serde_json::json!("3");
    }
    assert!(
        wait_until(Duration::from_secs(3), || !mid_path.exists()),
        "live retention shrink must immediately delete newly expired shard on disk"
    );
    assert!(recent_path.exists(), "10-day shard must remain under 3-month retention");
    {
        let hist = board.history.read().unwrap();
        assert_eq!(hist.available_range().0, Some(recent_epoch));
        assert_eq!(hist.available_range().1, Some(recent_epoch));
        assert!(
            hist.snapshot_dirty_shards().is_empty(),
            "reload purge must mark snapshots clean"
        );
    }

    let _ = supervisor.stop_all(Duration::from_secs(5));
}

/// @brief Build a valid Modbus RTU FC04 9-byte reply carrying big-endian binary32 `value`.
/// @param unit Modbus slave address.
/// @param value Metric value encoded as IEEE-754 big-endian binary32.
/// @return Complete 9-byte RTU frame including CRC16.
fn fc04_value_frame(unit: u8, value: f32) -> Vec<u8> {
    let bytes = value.to_be_bytes();
    frame(&[unit, 4, 4, bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// @brief Wait for the client side of a loopback socket to close (EOF) within a bounded timeout.
/// @param peer Accepted server-side stream expected to be dropped by `ModbusBus::disconnect`.
fn wait_peer_eof(peer: &mut TcpStream) {
    let mut drain = [0u8; 16];
    let n = peer.read(&mut drain).expect("wait for client disconnect");
    assert_eq!(n, 0, "expected client to disconnect after framing/timeout failure");
}

/// @brief Query the in-process `RestHandler` for `/api/status` and parse the JSON document.
/// @param handler Shared REST handler bound to the test `ServiceBoard`.
/// @return Parsed `/api/status` JSON document.
fn query_status_json(handler: &RestHandler) -> serde_json::Value {
    let response = handler.handle(&Request {
        method: "GET".into(),
        target: STATUS_PATH.into(),
        headers: Vec::new(),
        body: Vec::new(),
    });
    assert_eq!(response.status, 200);
    serde_json::from_slice(&response.body).expect("valid /api/status JSON")
}

/// @brief REQ-089, REQ-090, REQ-112, DES-114, DES-126 (TST-059): `ModbusBus::read_metric_with_stop`
///        recovers from a transient corrupted frame and a transient silent timeout by disconnecting,
///        observing `RETRY_SETTLE_DELAY`, reconnecting, and retrying once, while valid exception
///        `0x84` and non-finite `NaN` replies return `Ok(None)` without disconnecting or retrying.
/// @details expected_output = corrupted CRC on reg 6 triggers disconnect + settle + reconnect +
///          retry returning `Ok(Some(1.25))`; silent timeout on reg 12 triggers disconnect + settle
///          + reconnect + retry returning `Ok(Some(500.0))`; exception `0x84` on reg 36 and `NaN`
///          on reg 72 return `Ok(None)` and subsequent reads reuse the exact same TCP session
///          (total accepted connections == 3); expected_exception = none.
/// @satisfies DES-114 DES-126 REQ-089 REQ-090 REQ-112 TST-059
#[test]
fn test_modbus_bus_retries_once_on_transient_failure_and_keeps_session_on_exception() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let connections = Arc::new(AtomicU32::new(0));
    let server_connections = Arc::clone(&connections);

    let server = thread::spawn(move || {
        // Connection 1: reg 0 succeeds, reg 6 returns corrupted CRC -> client disconnects.
        let (mut peer1, _) = listener.accept().unwrap();
        server_connections.fetch_add(1, Ordering::SeqCst);
        peer1.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        expect_request(&mut peer1, &[1, 4, 0, 0, 0, 2]);
        peer1.write_all(&fc04_value_frame(1, 230.0)).unwrap();
        expect_request(&mut peer1, &[1, 4, 0, 6, 0, 2]);
        let mut bad = fc04_value_frame(1, 1.25);
        bad[8] ^= 0xff;
        peer1.write_all(&bad).unwrap();
        wait_peer_eof(&mut peer1);
        drop(peer1);

        // Connection 2: retried reg 6 succeeds, reg 12 stays silent -> client times out and disconnects.
        let (mut peer2, _) = listener.accept().unwrap();
        server_connections.fetch_add(1, Ordering::SeqCst);
        peer2.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        expect_request(&mut peer2, &[1, 4, 0, 6, 0, 2]);
        peer2.write_all(&fc04_value_frame(1, 1.25)).unwrap();
        expect_request(&mut peer2, &[1, 4, 0, 12, 0, 2]);
        wait_peer_eof(&mut peer2);
        drop(peer2);

        // Connection 3: retried reg 12 succeeds; reg 36 exception 0x84, reg 70 valid, reg 72 NaN,
        // and reg 74 valid all stay on the SAME persistent TCP connection without reconnecting.
        let (mut peer3, _) = listener.accept().unwrap();
        server_connections.fetch_add(1, Ordering::SeqCst);
        peer3.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        expect_request(&mut peer3, &[1, 4, 0, 12, 0, 2]);
        peer3.write_all(&fc04_value_frame(1, 500.0)).unwrap();
        expect_request(&mut peer3, &[1, 4, 0, 36, 0, 2]);
        peer3.write_all(&frame(&[1, 0x84, 2])).unwrap();
        expect_request(&mut peer3, &[1, 4, 0, 70, 0, 2]);
        peer3.write_all(&fc04_value_frame(1, 50.0)).unwrap();
        expect_request(&mut peer3, &[1, 4, 0, 72, 0, 2]);
        peer3
            .write_all(&frame(&[1, 4, 4, 0x7f, 0xc0, 0, 0]))
            .unwrap();
        expect_request(&mut peer3, &[1, 4, 0, 74, 0, 2]);
        peer3.write_all(&fc04_value_frame(1, 10.0)).unwrap();
    });

    let bus = ModbusBus::new();
    let stop = StopToken::new();
    let logger = SyslogLogger::open("eastronsdmmonitor-bus-retry-test");
    logger.set_debug_mask(DebugSection::Modbus.bit());

    assert_eq!(
        bus.read_metric_with_stop(addr, 1, 0, &stop, &logger).unwrap(),
        Some(230.0)
    );

    let crc_started = Instant::now();
    assert_eq!(
        bus.read_metric_with_stop(addr, 1, 6, &stop, &logger).unwrap(),
        Some(1.25)
    );
    assert!(
        crc_started.elapsed() >= RETRY_SETTLE_DELAY,
        "retry must observe RS-485 settle pause"
    );

    let timeout_started = Instant::now();
    assert_eq!(
        bus.read_metric_with_stop(addr, 1, 12, &stop, &logger).unwrap(),
        Some(500.0)
    );
    assert!(
        timeout_started.elapsed() >= TRANSACTION_TIMEOUT + RETRY_SETTLE_DELAY,
        "timeout retry must wait transaction deadline plus settle pause"
    );

    assert_eq!(
        bus.read_metric_with_stop(addr, 1, 36, &stop, &logger).unwrap(),
        None,
        "valid Modbus exception 0x84 yields Ok(None)"
    );
    assert_eq!(
        bus.read_metric_with_stop(addr, 1, 70, &stop, &logger).unwrap(),
        Some(50.0),
        "follow-up read after exception 0x84 reuses the same persistent TCP session"
    );
    assert_eq!(
        bus.read_metric_with_stop(addr, 1, 72, &stop, &logger).unwrap(),
        None,
        "non-finite NaN yields Ok(None)"
    );
    assert_eq!(
        bus.read_metric_with_stop(addr, 1, 74, &stop, &logger).unwrap(),
        Some(10.0),
        "follow-up read after NaN reuses the same persistent TCP session"
    );

    bus.close_all();
    server.join().unwrap();
    assert_eq!(
        connections.load(Ordering::SeqCst),
        3,
        "expected exactly 3 TCP connections (initial + 2 transient recoveries; 0 on exception/NaN)"
    );
}

/// @brief REQ-089, DES-126 (TST-059): persistent framing (`InvalidData`) or transport
///        (`UnexpectedEof`) failures across both attempts terminate cleanly after
///        `FC04_MAX_ATTEMPTS` without looping indefinitely.
/// @details expected_output = corrupted CRC on both attempts yields `Err(InvalidData)` after
///          exactly 2 accepted connections; immediate peer EOF on both attempts yields
///          `Err(UnexpectedEof)` after exactly 2 accepted connections; no 3rd connection is
///          attempted in either case; expected_exception = none.
/// @satisfies DES-126 REQ-089 TST-059
#[test]
fn test_modbus_bus_persistent_failure_stops_after_max_attempts() {
    let logger = SyslogLogger::open("eastronsdmmonitor-bus-persistent-test");
    let stop = StopToken::new();

    // Case 1: persistent corrupted CRC across all attempts.
    let listener_crc = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr_crc = listener_crc.local_addr().unwrap();
    let crc_conns = Arc::new(AtomicU32::new(0));
    let server_crc_conns = Arc::clone(&crc_conns);
    let server_crc = thread::spawn(move || {
        for _ in 0..FC04_MAX_ATTEMPTS {
            let (mut peer, _) = listener_crc.accept().unwrap();
            server_crc_conns.fetch_add(1, Ordering::SeqCst);
            peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            expect_request(&mut peer, &[1, 4, 0, 0, 0, 2]);
            let mut bad = fc04_value_frame(1, 230.0);
            bad[8] ^= 0xff;
            peer.write_all(&bad).unwrap();
            wait_peer_eof(&mut peer);
        }
        listener_crc.set_nonblocking(true).unwrap();
        assert!(
            listener_crc.accept().is_err(),
            "no third connection may be attempted after bounded retry exhaustion"
        );
    });
    let bus_crc = ModbusBus::new();
    let err_crc = bus_crc
        .read_metric_with_stop(addr_crc, 1, 0, &stop, &logger)
        .expect_err("persistent corrupted CRC must fail");
    assert_eq!(err_crc.kind(), io::ErrorKind::InvalidData);
    bus_crc.close_all();
    server_crc.join().unwrap();
    assert_eq!(crc_conns.load(Ordering::SeqCst), FC04_MAX_ATTEMPTS as u32);

    // Case 2: persistent UnexpectedEof across all attempts.
    let listener_eof = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr_eof = listener_eof.local_addr().unwrap();
    let eof_conns = Arc::new(AtomicU32::new(0));
    let server_eof_conns = Arc::clone(&eof_conns);
    let server_eof = thread::spawn(move || {
        for _ in 0..FC04_MAX_ATTEMPTS {
            let (mut peer, _) = listener_eof.accept().unwrap();
            server_eof_conns.fetch_add(1, Ordering::SeqCst);
            peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            expect_request(&mut peer, &[1, 4, 0, 6, 0, 2]);
            drop(peer);
        }
        listener_eof.set_nonblocking(true).unwrap();
        assert!(
            listener_eof.accept().is_err(),
            "no third connection may be attempted after EOF retry exhaustion"
        );
    });
    let bus_eof = ModbusBus::new();
    let err_eof = bus_eof
        .read_metric_with_stop(addr_eof, 1, 6, &stop, &logger)
        .expect_err("persistent EOF must fail");
    assert_eq!(err_eof.kind(), io::ErrorKind::UnexpectedEof);
    bus_eof.close_all();
    server_eof.join().unwrap();
    assert_eq!(eof_conns.load(Ordering::SeqCst), FC04_MAX_ATTEMPTS as u32);
}

/// @brief DES-114, REQ-089 (TST-059): an active `StopToken` cancels pending FC04 retries
///        promptly without opening a reconnect session or blocking shutdown.
/// @details expected_output = pre-stopped token returns `Interrupted` with 0 connections;
///          token stopped while attempt 1 fails with corrupted CRC returns `Interrupted`
///          immediately with 1 connection (no settle pause or retry); token stopped during a
///          silent timeout cancels retry after attempt 1 deadline with 1 connection;
///          expected_exception = none.
/// @satisfies DES-114 REQ-089 TST-059
#[test]
fn test_modbus_bus_stop_token_cancels_pending_retry_promptly() {
    let logger = SyslogLogger::open("eastronsdmmonitor-bus-stop-test");

    // Case 1: pre-stopped token never connects.
    let listener0 = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr0 = listener0.local_addr().unwrap();
    listener0.set_nonblocking(true).unwrap();
    let pre_stopped = StopToken::new();
    pre_stopped.stop();
    let bus0 = ModbusBus::new();
    let err0 = bus0
        .read_metric_with_stop(addr0, 1, 0, &pre_stopped, &logger)
        .expect_err("pre-stopped read");
    assert_eq!(err0.kind(), io::ErrorKind::Interrupted);
    assert!(listener0.accept().is_err(), "pre-stopped token must not open a socket");

    // Case 2: stop requested while attempt 1 fails with framing error cancels retry immediately.
    let listener1 = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr1 = listener1.local_addr().unwrap();
    let stop1 = StopToken::new();
    let stop1_server = stop1.clone();
    let conns1 = Arc::new(AtomicU32::new(0));
    let server_conns1 = Arc::clone(&conns1);
    let server1 = thread::spawn(move || {
        let (mut peer, _) = listener1.accept().unwrap();
        server_conns1.fetch_add(1, Ordering::SeqCst);
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        expect_request(&mut peer, &[1, 4, 0, 0, 0, 2]);
        stop1_server.stop();
        let mut bad = fc04_value_frame(1, 1.0);
        bad[8] ^= 0xff;
        peer.write_all(&bad).unwrap();
        wait_peer_eof(&mut peer);
        listener1.set_nonblocking(true).unwrap();
        assert!(listener1.accept().is_err(), "stopped token must not open a retry connection");
    });
    let bus1 = ModbusBus::new();
    let started1 = Instant::now();
    let err1 = bus1
        .read_metric_with_stop(addr1, 1, 0, &stop1, &logger)
        .expect_err("cancelled retry");
    assert_eq!(err1.kind(), io::ErrorKind::Interrupted);
    assert!(
        started1.elapsed() < Duration::from_millis(500),
        "stop cancellation must return promptly without waiting"
    );
    bus1.close_all();
    server1.join().unwrap();
    assert_eq!(conns1.load(Ordering::SeqCst), 1);

    // Case 3: stop requested during silent timeout aborts before reconnect/retry.
    let listener2 = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr2 = listener2.local_addr().unwrap();
    let stop2 = StopToken::new();
    let stop2_server = stop2.clone();
    let conns2 = Arc::new(AtomicU32::new(0));
    let server_conns2 = Arc::clone(&conns2);
    let server2 = thread::spawn(move || {
        let (mut peer, _) = listener2.accept().unwrap();
        server_conns2.fetch_add(1, Ordering::SeqCst);
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        expect_request(&mut peer, &[1, 4, 0, 6, 0, 2]);
        thread::sleep(Duration::from_millis(100));
        stop2_server.stop();
        wait_peer_eof(&mut peer);
        listener2.set_nonblocking(true).unwrap();
        assert!(listener2.accept().is_err(), "stopped timeout must not reconnect");
    });
    let bus2 = ModbusBus::new();
    let started2 = Instant::now();
    let err2 = bus2
        .read_metric_with_stop(addr2, 1, 6, &stop2, &logger)
        .expect_err("cancelled timeout retry");
    assert_eq!(err2.kind(), io::ErrorKind::Interrupted);
    assert!(
        started2.elapsed() < TRANSACTION_TIMEOUT + Duration::from_millis(300),
        "stop cancellation after timeout must not execute a second transaction"
    );
    bus2.close_all();
    server2.join().unwrap();
    assert_eq!(conns2.load(Ordering::SeqCst), 1);
}

/// @brief REQ-089, REQ-090, REQ-091, REQ-095, DES-114, DES-126 (TST-059): `Capture::run`
///        completes a full 14-metric sweep across a mid-sweep FC04 timeout without losing
///        already-acquired metrics, and records a device error cleanly on persistent failure.
/// @details expected_output = Part A: silent timeout on metric #8 (Frequency, reg 70) triggers
///          disconnect, reconnect, and single retry on Connection 2, preserving metrics #1..#6,
///          keeping valid exception `0x84` on metric #7 (Phase angle) as `null` without
///          disconnecting, recovering metric #8 and metrics #9..#14, storing 1 sample in
///          `History`, and publishing `error == null` over exactly 2 TCP connections; Part B:
///          persistent corrupted CRC across both attempts on metric #4 records the error string
///          in `/api/status`, stores no sample, and stops after exactly 2 TCP connections;
///          expected_exception = none.
/// @satisfies DES-114 DES-126 REQ-089 REQ-090 REQ-091 REQ-095 TST-059
#[test]
fn test_capture_runner_mid_sweep_timeout_recovers_and_persistent_failure_records_error() {
    // Part A: mid-sweep timeout on register #8 (index 7, Frequency) recovers without sample loss.
    let sandbox_ok = TempDir::new("capture-mid-sweep-recovery");
    let data_dir_ok = sandbox_ok.path().join("history");
    let listener_ok = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr_ok = listener_ok.local_addr().unwrap();
    let device_ok: Device = (addr_ok, 1);
    let conns_ok = Arc::new(AtomicU32::new(0));
    let server_conns_ok = Arc::clone(&conns_ok);

    let server_ok = thread::spawn(move || {
        // Connection 1: answer metrics 0..6, return valid exception 0x84 on index 6 (Phase angle),
        // then stay silent on index 7 (Frequency, reg 70) until client drops the connection.
        let (mut peer1, _) = listener_ok.accept().unwrap();
        server_conns_ok.fetch_add(1, Ordering::SeqCst);
        peer1.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        for (idx, metric) in METRICS.iter().enumerate().take(8) {
            let [hi, lo] = metric.0.to_be_bytes();
            expect_request(&mut peer1, &[1, 4, hi, lo, 0, 2]);
            if idx == 6 {
                peer1.write_all(&frame(&[1, 0x84, 2])).unwrap();
            } else if idx == 7 {
                wait_peer_eof(&mut peer1);
            } else {
                peer1
                    .write_all(&fc04_value_frame(1, (idx as f32 + 1.0) * 10.0))
                    .unwrap();
            }
        }
        drop(peer1);

        // Connection 2: accept reconnect, receive retried metric #8 (index 7) and complete #9..#14.
        let (mut peer2, _) = listener_ok.accept().unwrap();
        server_conns_ok.fetch_add(1, Ordering::SeqCst);
        peer2.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        for (idx, metric) in METRICS.iter().enumerate().skip(7) {
            let [hi, lo] = metric.0.to_be_bytes();
            expect_request(&mut peer2, &[1, 4, hi, lo, 0, 2]);
            peer2
                .write_all(&fc04_value_frame(1, (idx as f32 + 1.0) * 10.0))
                .unwrap();
        }
    });

    let now = version_check::now_epoch();
    let mut schema_ok = config::default_config();
    schema_ok["capture"]["devices"] = serde_json::json!(format!("{addr_ok}/1"));
    schema_ok["capture"]["poll-seconds"] = serde_json::json!("60");
    schema_ok["capture"]["save-seconds"] = serde_json::json!("3600");
    schema_ok["capture"]["data-dir"] = serde_json::json!(data_dir_ok.to_string_lossy().as_ref());

    let board_ok = Arc::new(ServiceBoard::new(now));
    let logger_ok = Arc::new(SyslogLogger::open("eastronsdmmonitor-capture-recovery-test"));
    let cfg_ok = Arc::new(RwLock::new(EffectiveConfig {
        schema: schema_ok,
        source_path: sandbox_ok.path().join("config.json"),
        loaded_at_epoch: now,
    }));
    let metrics_ok = Arc::new(Mutex::new(SystemSampler::new()));
    let rest_ok = RestHandler::new(
        Arc::clone(&board_ok),
        Arc::clone(&cfg_ok),
        Arc::clone(&metrics_ok),
        Arc::clone(&logger_ok),
        std::process::id(),
    );
    let mut supervisor_ok = Supervisor::new(
        Arc::clone(&board_ok),
        Arc::clone(&logger_ok),
        Arc::clone(&cfg_ok),
        Arc::clone(&metrics_ok),
        [None, Some(Arc::new(Capture)), None, None],
    );
    supervisor_ok.start_all();

    assert!(
        wait_until(Duration::from_secs(5), || {
            board_ok
                .history
                .read()
                .ok()
                .and_then(|h| h.latest(device_ok).map(|s| s.0))
                .is_some()
        }),
        "mid-sweep timeout recovery must commit a full sample without dropping the sweep"
    );
    let status_ok = query_status_json(&rest_ok);
    let dev_ok = &status_ok["application"]["meters"]["devices"][0];
    assert!(dev_ok["error"].is_null(), "recovered sweep must clear error: {dev_ok}");
    assert_eq!(dev_ok["values"]["Voltage"], 10.0);
    assert_eq!(dev_ok["values"]["Current"], 20.0);
    assert_eq!(dev_ok["values"]["Active power"], 30.0);
    assert_eq!(dev_ok["values"]["Apparent power"], 40.0);
    assert_eq!(dev_ok["values"]["Reactive power"], 50.0);
    assert_eq!(dev_ok["values"]["Power factor"], 60.0);
    assert!(
        dev_ok["values"]["Phase angle"].is_null(),
        "exception 0x84 must stay null without disconnecting"
    );
    assert_eq!(dev_ok["values"]["Frequency"], 80.0);
    assert_eq!(dev_ok["values"]["Imported active energy"], 90_000.0);
    assert_eq!(dev_ok["values"]["Total reactive energy"], 140_000.0);
    assert_eq!(board_ok.total_active_power(), Some(30.0));

    let _ = supervisor_ok.stop_all(Duration::from_secs(5));
    server_ok.join().unwrap();
    assert_eq!(conns_ok.load(Ordering::SeqCst), 2);

    // Part B: persistent corrupted CRC across both attempts fails cleanly and records error.
    let sandbox_err = TempDir::new("capture-persistent-error");
    let data_dir_err = sandbox_err.path().join("history");
    let listener_err = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr_err = listener_err.local_addr().unwrap();
    let device_err: Device = (addr_err, 1);
    let conns_err = Arc::new(AtomicU32::new(0));
    let server_conns_err = Arc::clone(&conns_err);

    let server_err = thread::spawn(move || {
        // Connection 1: answer metrics 0..3 validly, corrupt metric 3 (reg 18).
        let (mut peer1, _) = listener_err.accept().unwrap();
        server_conns_err.fetch_add(1, Ordering::SeqCst);
        peer1.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        for (idx, metric) in METRICS.iter().enumerate().take(4) {
            let [hi, lo] = metric.0.to_be_bytes();
            expect_request(&mut peer1, &[1, 4, hi, lo, 0, 2]);
            if idx == 3 {
                let mut bad = fc04_value_frame(1, 40.0);
                bad[8] ^= 0xff;
                peer1.write_all(&bad).unwrap();
                wait_peer_eof(&mut peer1);
            } else {
                peer1
                    .write_all(&fc04_value_frame(1, (idx as f32 + 1.0) * 10.0))
                    .unwrap();
            }
        }
        drop(peer1);

        // Connection 2: corrupt the retried metric 3 (reg 18) again -> sweep fails cleanly.
        let (mut peer2, _) = listener_err.accept().unwrap();
        server_conns_err.fetch_add(1, Ordering::SeqCst);
        peer2.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let [hi, lo] = METRICS[3].0.to_be_bytes();
        expect_request(&mut peer2, &[1, 4, hi, lo, 0, 2]);
        let mut bad = fc04_value_frame(1, 40.0);
        bad[8] ^= 0xff;
        peer2.write_all(&bad).unwrap();
        wait_peer_eof(&mut peer2);
        drop(peer2);

        listener_err.set_nonblocking(true).unwrap();
        assert!(
            listener_err.accept().is_err(),
            "persistent failure must not trigger unbounded reconnect loops"
        );
    });

    let mut schema_err = config::default_config();
    schema_err["capture"]["devices"] = serde_json::json!(format!("{addr_err}/1"));
    schema_err["capture"]["poll-seconds"] = serde_json::json!("60");
    schema_err["capture"]["save-seconds"] = serde_json::json!("3600");
    schema_err["capture"]["data-dir"] = serde_json::json!(data_dir_err.to_string_lossy().as_ref());

    let board_err = Arc::new(ServiceBoard::new(now));
    let logger_err = Arc::new(SyslogLogger::open("eastronsdmmonitor-capture-error-test"));
    let cfg_err = Arc::new(RwLock::new(EffectiveConfig {
        schema: schema_err,
        source_path: sandbox_err.path().join("config.json"),
        loaded_at_epoch: now,
    }));
    let metrics_err = Arc::new(Mutex::new(SystemSampler::new()));
    let rest_err = RestHandler::new(
        Arc::clone(&board_err),
        Arc::clone(&cfg_err),
        Arc::clone(&metrics_err),
        Arc::clone(&logger_err),
        std::process::id(),
    );
    let mut supervisor_err = Supervisor::new(
        Arc::clone(&board_err),
        Arc::clone(&logger_err),
        Arc::clone(&cfg_err),
        Arc::clone(&metrics_err),
        [None, Some(Arc::new(Capture)), None, None],
    );
    supervisor_err.start_all();

    assert!(
        wait_until(Duration::from_secs(5), || {
            query_status_json(&rest_err)["application"]["meters"]["devices"][0]["error"].is_string()
        }),
        "persistent FC04 failure must publish a device error"
    );
    let status_err = query_status_json(&rest_err);
    let err_text = status_err["application"]["meters"]["devices"][0]["error"]
        .as_str()
        .unwrap();
    assert!(
        err_text.contains("invalid RTU checksum"),
        "expected checksum error detail, got: {err_text}"
    );
    assert!(
        board_err.history.read().unwrap().latest(device_err).is_none(),
        "failed sweep must not commit partial samples"
    );

    let _ = supervisor_err.stop_all(Duration::from_secs(5));
    server_err.join().unwrap();
    assert_eq!(conns_err.load(Ordering::SeqCst), 2);
}

/// @brief REQ-124, REQ-155 (TST-070): `History::peak_active_power` tracks combined active power
///        over a sliding lookback window, aligns sequential multi-meter sweeps without phantom
///        spikes, prefers the latest timestamp on ties, handles empty/incomplete meters, and
///        evicts spikes as soon as they exit the window.
/// @satisfies DES-133 REQ-124 REQ-155 TST-070
#[test]
fn test_history_peak_active_power_sliding_window() {
    let power_sample = |power_w: f32| -> Values {
        let mut values = [f32::NAN; METRICS.len()];
        values[2] = power_w;
        values
    };
    let sock: std::net::SocketAddr = "127.0.0.1:1470".parse().unwrap();
    let meters = vec![
        config::ConfiguredMeter {
            socket: sock,
            unit: 1,
            label: Some("Main".into()),
        },
        config::ConfiguredMeter {
            socket: sock,
            unit: 2,
            label: Some("Aux".into()),
        },
    ];
    let mut history = History::default();

    // Empty history and empty meter list yield None.
    assert_eq!(history.peak_active_power(1000, 1600, &meters, 5), None);
    assert_eq!(history.peak_active_power(1000, 1600, &[], 5), None);

    // Single meter incomplete (unit 2 has no reading yet) yields None.
    history.insert((sock, 1), (1000, power_sample(3000.0)));
    assert_eq!(history.peak_active_power(1000, 1600, &meters, 5), None);

    // Complete sweep at t=1000..1001 => combined 3000 + 2000 = 5000 W at epoch 1001.
    history.insert((sock, 2), (1001, power_sample(2000.0)));
    assert_eq!(
        history.peak_active_power(1000, 1600, &meters, 5),
        Some((5000.0, 1001))
    );

    // Simultaneous load transfer inside next sweep (M1 drops 3000->500, M2 rises 2000->3500):
    // must align as 500 + 3500 = 4000 W, NOT phantom 3000 + 3500 = 6500 W.
    history.insert((sock, 1), (1005, power_sample(500.0)));
    history.insert((sock, 2), (1006, power_sample(3500.0)));
    assert_eq!(
        history.peak_active_power(1005, 1605, &meters, 5),
        Some((4000.0, 1006))
    );

    // Lower steady sweep at t=1010..1011 => combined 1200 W.
    history.insert((sock, 1), (1010, power_sample(700.0)));
    history.insert((sock, 2), (1011, power_sample(500.0)));
    assert_eq!(
        history.peak_active_power(1005, 1605, &meters, 5),
        Some((4000.0, 1006))
    );
    // Once t=1006 exits the 600s window (from_epoch = 1007), peak drops to 1200 W.
    assert_eq!(
        history.peak_active_power(1007, 1607, &meters, 5),
        Some((1200.0, 1011))
    );

    // Tie prefers latest occurrence so eviction tracks the most recent peak.
    history.insert((sock, 1), (1100, power_sample(700.0)));
    history.insert((sock, 2), (1101, power_sample(500.0)));
    assert_eq!(
        history.peak_active_power(1007, 1607, &meters, 5),
        Some((1200.0, 1101))
    );

    // Poll interval of 1s must not merge consecutive 1-second samples into one sweep.
    let mut fast_history = History::default();
    fast_history.insert((sock, 1), (2000, power_sample(500.0)));
    fast_history.insert((sock, 2), (2001, power_sample(2000.0)));
    fast_history.insert((sock, 1), (2002, power_sample(3000.0)));
    fast_history.insert((sock, 2), (2003, power_sample(500.0)));
    assert_eq!(
        fast_history.peak_active_power(2000, 2600, &meters, 1),
        Some((5000.0, 2002))
    );

    // Window with no events yields None.
    assert_eq!(history.peak_active_power(1800, 2400, &meters, 5), None);
}
