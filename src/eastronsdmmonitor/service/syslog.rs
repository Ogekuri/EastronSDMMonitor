//! @file syslog.rs
//! @brief Syslog logging facility of the service mode: `LogLevel`, `DebugSection`, and `SyslogLogger`.
//! @details Wraps the C library `syslog(3)` interface through the `libc`
//!          crate: `openlog` with the application identity, option
//!          `LOG_PID`, and facility `LOG_DAEMON` (DES-117); keeps the owned
//!          `CString` identity alive until after `closelog` runs on drop
//!          (REQ-113); every message is submitted through the `%s` conversion
//!          so message text never acts as a format string. Messages
//!          additionally echo to stderr only when stderr is a terminal
//!          (A-28), so a user-manager execution does not duplicate journal
//!          records. Configurable per-section debug logging uses a lock-free
//!          `AtomicU32` bitmask so disabled debug calls incur zero allocation
//!          and zero message formatting (DES-128, REQ-111, REQ-112).
//!          Thread-safe: methods take `&self` only and the libc interface is
//!          process-wide and internally locked. Complexity: O(1) when a debug
//!          section is disabled, O(message length) when emitted.
//! @satisfies DES-117 DES-128 REQ-065 REQ-111 REQ-112 REQ-113

#[cfg(unix)]
use std::ffi::CString;
use std::io::{self, Write};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::Value;

use crate::eastronsdmmonitor::config;

/// @brief Severity levels of the service logger, ordered from most to least severe.
/// @details Map onto syslog levels: `Error` -> `LOG_ERR`, `Warning` ->
///          `LOG_WARNING`, `Notice` -> `LOG_NOTICE`, `Info` -> `LOG_INFO`,
///          `Debug` -> `LOG_DEBUG`; every level is combined with facility
///          `LOG_DAEMON`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    /// @brief Unrecoverable condition of one component (REQ-065, REQ-066).
    Error,
    /// @brief Recoverable anomaly that does not change the lifecycle.
    Warning,
    /// @brief Lifecycle transition (REQ-065).
    Notice,
    /// @brief Operational detail.
    Info,
    /// @brief Diagnostic detail gated by `DebugSection` (REQ-111, REQ-112).
    Debug,
}

impl LogLevel {
    /// @brief Render the uppercase label used by the stderr echo.
    /// @return Static label text.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            LogLevel::Error => "ERROR",
            LogLevel::Warning => "WARNING",
            LogLevel::Notice => "NOTICE",
            LogLevel::Info => "INFO",
            LogLevel::Debug => "DEBUG",
        }
    }

    /// @brief Resolve the syslog priority (facility OR level) of this level.
    /// @return `LOG_DAEMON` combined with the matching `LOG_*` level.
    #[cfg(unix)]
    const fn priority(self) -> libc::c_int {
        libc::LOG_DAEMON
            | match self {
                LogLevel::Error => libc::LOG_ERR,
                LogLevel::Warning => libc::LOG_WARNING,
                LogLevel::Notice => libc::LOG_NOTICE,
                LogLevel::Info => libc::LOG_INFO,
                LogLevel::Debug => libc::LOG_DEBUG,
            }
    }
}

/// @brief Diagnostic sections selectable through `logging:debug-sections` (REQ-111).
/// @details Declaration order matches `config::DEBUG_SECTION_TOKENS` so each
///          variant maps to a stable single bit in the lock-free mask (DES-128).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugSection {
    /// @brief Process startup, signal handling, reloads, and shutdown.
    Lifecycle = 0,
    /// @brief Embedded web application HTTP requests.
    Http = 1,
    /// @brief REST API `/api/status` requests.
    Rest = 2,
    /// @brief Meter acquisition sweeps and scheduling.
    Capture = 3,
    /// @brief Shared TCP/RS-485 bus sessions and Modbus RTU frames.
    Modbus = 4,
    /// @brief History shard loads, expiry, and disk checkpoints.
    History = 5,
    /// @brief Alerting state machine, hysteresis, and physical alarm actions.
    Alerting = 6,
    /// @brief Pushover HTTPS delivery outcomes.
    Pushover = 7,
    /// @brief Configuration file loading and hot-reload validation.
    Config = 8,
    /// @brief Automatic live self-update discovery, verification, and restart.
    Update = 9,
}

impl DebugSection {
    /// @brief Single-bit mask identifying this section.
    /// @return Power-of-two bit mask.
    #[must_use]
    pub const fn bit(self) -> u32 {
        1_u32 << (self as u32)
    }

    /// @brief Canonical lowercase section token used in log prefixes.
    /// @return Static section label matching `config::DEBUG_SECTION_TOKENS`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            DebugSection::Lifecycle => "lifecycle",
            DebugSection::Http => "http",
            DebugSection::Rest => "rest",
            DebugSection::Capture => "capture",
            DebugSection::Modbus => "modbus",
            DebugSection::History => "history",
            DebugSection::Alerting => "alerting",
            DebugSection::Pushover => "pushover",
            DebugSection::Config => "config",
            DebugSection::Update => "update",
        }
    }
}

/// @brief Bitmask enabling every `DebugSection` variant.
pub const DEBUG_MASK_ALL: u32 = (1_u32 << config::DEBUG_SECTION_TOKENS.len()) - 1;

/// @brief Syslog logger of the service mode.
/// @details Holds the owned `openlog(3)` identity string so glibc never reads
///          freed memory (REQ-113), the stderr-echo decision captured at `open`,
///          and the lock-free debug section mask (DES-128).
#[derive(Debug)]
pub struct SyslogLogger {
    /// @brief Owned C string passed to `openlog(3)`; dropped strictly after `closelog(3)` (REQ-113).
    #[cfg(unix)]
    _identity: Option<CString>,
    /// @brief Whether messages additionally echo to the terminal stderr.
    echo_stderr: bool,
    /// @brief Lock-free bitmask of enabled `DebugSection` bits (0 disables all debug logging).
    debug_mask: AtomicU32,
}

impl SyslogLogger {
    /// @brief Open the process-wide syslog connection with an identity.
    /// @details Calls `openlog(identity, LOG_PID, LOG_DAEMON)` and retains the
    ///          owned `CString` for the entire logger lifetime (REQ-113); an
    ///          identity containing an interior NUL byte skips `openlog` and
    ///          leaves the default identity. The logger records whether stderr
    ///          is a terminal to decide the echo (A-28) and starts with debug
    ///          logging disabled (`debug_mask == 0`). Complexity: O(identity length).
    /// @param identity Syslog identity tag, for example `eastronsdmmonitor`.
    /// @return Logger bound to the opened connection.
    /// @satisfies DES-117 REQ-113
    pub fn open(identity: &str) -> Self {
        #[cfg(unix)]
        let owned_identity = CString::new(identity).ok();
        #[cfg(unix)]
        if let Some(ref c_identity) = owned_identity {
            // SAFETY: `owned_identity` is stored inside `Self` and remains at
            // a fixed heap allocation until after `closelog` executes in `Drop`
            // (REQ-113); `openlog` retains this pointer for subsequent `syslog` calls.
            unsafe {
                libc::openlog(c_identity.as_ptr(), libc::LOG_PID, libc::LOG_DAEMON);
            }
        }
        Self {
            #[cfg(unix)]
            _identity: owned_identity,
            echo_stderr: stderr_is_terminal(),
            debug_mask: AtomicU32::new(0),
        }
    }

    /// @brief Derive the debug section bitmask from an effective configuration projection.
    /// @details Returns `0` unless `logging:debug` equals `"yes"`; when enabled,
    ///          parses `logging:debug-sections` through `config::parse_debug_sections`
    ///          (falling back to `DEBUG_MASK_ALL` if absent). Complexity: O(sections length).
    /// @param schema Full-schema configuration JSON projection.
    /// @return Bitmask suitable for `set_debug_mask`.
    /// @satisfies REQ-111 REQ-112
    #[must_use]
    pub fn debug_mask_from_config(schema: &Value) -> u32 {
        let enabled = schema
            .get("logging")
            .and_then(|branch| branch.get("debug"))
            .and_then(Value::as_str)
            == Some("yes");
        if !enabled {
            return 0;
        }
        let sections = schema
            .get("logging")
            .and_then(|branch| branch.get("debug-sections"))
            .and_then(Value::as_str)
            .unwrap_or("all");
        config::parse_debug_sections(sections).unwrap_or(DEBUG_MASK_ALL)
    }

    /// @brief Update the active debug section bitmask atomically.
    /// @details Takes effect immediately across every service thread without
    ///          locking (REQ-112, DES-128). Complexity: O(1).
    /// @param mask New section bitmask (`0` disables all debug logs).
    pub fn set_debug_mask(&self, mask: u32) {
        self.debug_mask.store(mask, Ordering::Relaxed);
    }

    /// @brief Read the active debug section bitmask.
    /// @return Current bitmask (`0` when debug logging is disabled).
    #[must_use]
    pub fn debug_mask(&self) -> u32 {
        self.debug_mask.load(Ordering::Relaxed)
    }

    /// @brief Report whether diagnostic logging is active for one section.
    /// @details Single relaxed atomic load and bitwise check (DES-128). Complexity: O(1).
    /// @param section Section to test.
    /// @return `true` when `section` is enabled in the active mask.
    #[must_use]
    pub fn debug_enabled(&self, section: DebugSection) -> bool {
        (self.debug_mask.load(Ordering::Relaxed) & section.bit()) != 0
    }

    /// @brief Emit one `LOG_DEBUG` diagnostic record only when `section` is enabled.
    /// @details Evaluates `message` lazily so disabled sections perform zero
    ///          string formatting or allocation (DES-128, REQ-112). Complexity:
    ///          O(1) when disabled; O(message length) when enabled.
    /// @param section Diagnostic section owning the event.
    /// @param message Closure producing the diagnostic message on demand.
    /// @satisfies DES-128 REQ-112
    pub fn debug(&self, section: DebugSection, message: impl FnOnce() -> String) {
        if self.debug_enabled(section) {
            self.log(
                LogLevel::Debug,
                &format!("[debug:{}] {}", section.label(), message()),
            );
        }
    }

    /// @brief Submit one message to syslog and, when enabled, to stderr.
    /// @details Submits the message through `syslog(priority, "%s", text)`;
    ///          interior NUL bytes are removed before the conversion. The
    ///          stderr echo renders `<LEVEL> <message>` on one line.
    ///          Complexity: O(message length).
    /// @param level Severity of the message.
    /// @param message Single-line message text.
    pub fn log(&self, level: LogLevel, message: &str) {
        #[cfg(unix)]
        {
            let text = message.replace('\0', "");
            if let (Ok(format), Ok(text)) = (CString::new("%s"), CString::new(text)) {
                // SAFETY: `syslog` reads the format and its `%s` argument only
                // while the call runs; both pointers reference live C strings.
                unsafe {
                    libc::syslog(level.priority(), format.as_ptr(), text.as_ptr());
                }
            }
        }
        if self.echo_stderr {
            let _ = writeln!(io::stderr(), "{} {message}", level.label());
        }
    }

    /// @brief Log one message at `LogLevel::Error`.
    /// @param message Single-line message text.
    pub fn error(&self, message: &str) {
        self.log(LogLevel::Error, message);
    }

    /// @brief Log one message at `LogLevel::Warning`.
    /// @param message Single-line message text.
    pub fn warning(&self, message: &str) {
        self.log(LogLevel::Warning, message);
    }

    /// @brief Log one message at `LogLevel::Notice`.
    /// @param message Single-line message text.
    pub fn notice(&self, message: &str) {
        self.log(LogLevel::Notice, message);
    }

    /// @brief Log one message at `LogLevel::Info`.
    /// @param message Single-line message text.
    pub fn info(&self, message: &str) {
        self.log(LogLevel::Info, message);
    }
}

impl Drop for SyslogLogger {
    /// @brief Close the process-wide syslog connection before freeing `_identity`.
    /// @details Rust runs `Drop::drop` prior to dropping struct fields, so
    ///          `closelog(3)` always executes while `_identity` is still live (REQ-113).
    fn drop(&mut self) {
        #[cfg(unix)]
        // SAFETY: `closelog` releases library state while `_identity` is still valid.
        unsafe {
            libc::closelog();
        }
    }
}

/// @brief Report whether the process stderr is a terminal.
/// @details Decides the stderr echo of `SyslogLogger::log` (A-28).
/// @return `true` when stderr refers to a terminal.
#[cfg(unix)]
fn stderr_is_terminal() -> bool {
    // SAFETY: `isatty` only inspects the standard error descriptor.
    let result = unsafe { libc::isatty(libc::STDERR_FILENO) };
    result == 1
}

/// @brief Report whether the process stderr is a terminal.
/// @details Non-UNIX fallback; the echo stays disabled.
/// @return Always `false`.
#[cfg(not(unix))]
fn stderr_is_terminal() -> bool {
    false
}
