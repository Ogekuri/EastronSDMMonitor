//! @file syslog.rs
//! @brief Syslog logging facility of the service mode: `LogLevel` and `SyslogLogger`.
//! @details Wraps the C library `syslog(3)` interface through the `libc`
//!          crate: `openlog` with the application identity, option
//!          `LOG_PID`, and facility `LOG_DAEMON` (DES-117); every message
//!          is submitted through the `%s` conversion so message text never
//!          acts as a format string; `closelog` runs when the logger is
//!          dropped. Messages additionally echo to stderr only when stderr
//!          is a terminal (A-28), so a user-manager execution does not
//!          duplicate journal records. Thread-safe: methods take `&self`
//!          only and the libc interface is process-wide and internally
//!          locked. Complexity: O(message length) per call.
//! @satisfies DES-117 REQ-065

#[cfg(unix)]
use std::ffi::CString;
use std::io::{self, Write};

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
    /// @brief Diagnostic detail.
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

/// @brief Syslog logger of the service mode.
/// @details Holds the stderr-echo decision captured at `open`; the syslog
///          connection itself is process-wide state of the C library.
#[derive(Debug)]
pub struct SyslogLogger {
    /// @brief Whether messages additionally echo to the terminal stderr.
    echo_stderr: bool,
}

impl SyslogLogger {
    /// @brief Open the process-wide syslog connection with an identity.
    /// @details Calls `openlog(identity, LOG_PID, LOG_DAEMON)`; the C
    ///          interface reports no failure, so an identity containing an
    ///          interior NUL byte skips `openlog` and leaves the default
    ///          identity. The logger records whether stderr is a terminal
    ///          to decide the echo (A-28). Complexity: O(identity length).
    /// @param identity Syslog identity tag, for example `eastronsdmmonitor`.
    /// @return Logger bound to the opened connection.
    pub fn open(identity: &str) -> Self {
        #[cfg(unix)]
        if let Ok(identity) = CString::new(identity) {
            // SAFETY: `openlog` copies the NUL-terminated identity while the
            // call runs; the pointer stays valid for the whole call.
            unsafe {
                libc::openlog(identity.as_ptr(), libc::LOG_PID, libc::LOG_DAEMON);
            }
        }
        Self {
            echo_stderr: stderr_is_terminal(),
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
    /// @brief Close the process-wide syslog connection.
    fn drop(&mut self) {
        #[cfg(unix)]
        // SAFETY: `closelog` releases library state and has no preconditions.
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
