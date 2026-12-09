//! @file pid_file.rs
//! @brief PID file of the service mode: `PidFile`, `PidFileError`, and `default_pid_file_path`.
//! @details Implements the single-instance guard and the PID record of the
//!          service (DES-118): `PidFile::acquire` opens the file without
//!          truncation, takes an exclusive non-blocking `flock` on the
//!          descriptor (a competing instance fails with
//!          `PidFileError::AlreadyRunning`, REQ-062), then rewrites the
//!          content as the decimal process identifier followed by a newline
//!          (REQ-063) and fsyncs it. The guard keeps the descriptor open for
//!          its whole lifetime so the lock persists; dropping the guard
//!          removes the file before the descriptor closes. The default
//!          location is `$XDG_RUNTIME_DIR/eastronsdmmonitor.pid`, falling
//!          back to `$HOME/.cache/eastronsdmmonitor/eastronsdmmonitor.pid`
//!          when `$XDG_RUNTIME_DIR` is unset (REQ-064). Complexity: O(1)
//!          per operation.
//! @satisfies DES-118 REQ-062 REQ-063 REQ-064

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

#[cfg(unix)]
use std::os::unix::io::AsRawFd;

use crate::eastronsdmmonitor::version_check;

/// @brief File name of the PID file.
pub const PID_FILE_NAME: &str = "eastronsdmmonitor.pid";

/// @brief Environment variable holding the per-user runtime directory (REQ-064).
pub const RUNTIME_DIR_VARIABLE: &str = "XDG_RUNTIME_DIR";

/// @brief Failure of the PID file acquisition.
#[derive(Debug)]
pub enum PidFileError {
    /// @brief Another process holds the lock; carries its recorded PID when readable.
    AlreadyRunning(Option<u32>),
    /// @brief Filesystem or locking failure with diagnostic text.
    Io(String),
}

impl PidFileError {
    /// @brief Build a filesystem failure from an I/O error and a path.
    /// @details Renders `<operation text>: <path>: <error>`.
    /// @param action Description of the failing operation.
    /// @param path File involved in the failure.
    /// @param error Underlying I/O error.
    /// @return Error value carrying the diagnostic.
    fn from_io(action: &str, path: &Path, error: &io::Error) -> Self {
        PidFileError::Io(format!("{action}: {}: {error}", path.display()))
    }
}

impl fmt::Display for PidFileError {
    /// @brief Render the user-facing diagnostic.
    /// @param f Output formatter.
    /// @return `fmt::Result` of the formatter.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PidFileError::AlreadyRunning(Some(pid)) => {
                write!(f, "another instance holds the PID file lock (pid {pid})")
            }
            PidFileError::AlreadyRunning(None) => {
                write!(f, "another instance holds the PID file lock")
            }
            PidFileError::Io(text) => write!(f, "PID file failure: {text}"),
        }
    }
}

/// @brief Guard holding the exclusive PID file lock for the process lifetime.
/// @details The open descriptor owns the `flock`; the file is removed when
///          the guard drops (DES-118). Not `Clone`: exactly one guard per
///          process holds the lock.
#[derive(Debug)]
pub struct PidFile {
    /// @brief Path of the guarded PID file.
    path: PathBuf,
    /// @brief Open descriptor holding the lock.
    file: File,
}

impl PidFile {
    /// @brief Acquire the exclusive PID file lock and record the current PID.
    /// @details Creates missing parent directories, opens the file with
    ///          read, write, and create permissions without truncation,
    ///          locks the descriptor, truncates, writes `<pid>\n`, and
    ///          fsyncs. The caller keeps the returned guard alive until
    ///          process exit. Complexity: O(1).
    /// @param path Absolute path of the PID file.
    /// @return Guard owning the locked descriptor.
    /// @exception PidFileError::AlreadyRunning When another process holds the lock.
    /// @exception PidFileError::Io On any directory, open, lock, write, or sync failure.
    pub fn acquire(path: &Path) -> Result<Self, PidFileError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                PidFileError::from_io("cannot create the PID file directory", parent, &error)
            })?;
        }
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(|error| PidFileError::from_io("cannot open the PID file", path, &error))?;
        lock_exclusive(&file, path)?;
        let pid = std::process::id();
        file.set_len(0)
            .map_err(|error| PidFileError::from_io("cannot truncate the PID file", path, &error))?;
        file.seek(SeekFrom::Start(0))
            .map_err(|error| PidFileError::from_io("cannot rewind the PID file", path, &error))?;
        writeln!(file, "{pid}")
            .map_err(|error| PidFileError::from_io("cannot write the PID file", path, &error))?;
        file.sync_all()
            .map_err(|error| PidFileError::from_io("cannot fsync the PID file", path, &error))?;
        Ok(Self {
            path: path.to_path_buf(),
            file,
        })
    }

    /// @brief Path of the guarded PID file.
    /// @return Reference to the recorded path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// @brief Read back the PID recorded in the guarded file.
    /// @details Seeks the owned descriptor to the start and parses the
    ///          decimal identifier; the descriptor position is irrelevant
    ///          afterwards because nothing else reads it. Complexity: O(1).
    /// @return Recorded PID, or `None` when the content is unreadable.
    #[must_use]
    pub fn recorded_pid(&self) -> Option<u32> {
        read_pid(&self.file)
    }
}

impl Drop for PidFile {
    /// @brief Remove the PID file; the lock is released when the descriptor closes.
    /// @details Removal is best effort: the descriptor closes right after
    ///          this method, releasing the `flock` in every case.
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// @brief Take the exclusive non-blocking lock on an open PID file descriptor.
/// @details `flock(LOCK_EX | LOCK_NB)`; `EWOULDBLOCK` maps to
///          `AlreadyRunning` carrying the PID recorded by the holder.
///          Complexity: O(1).
/// @param file Open descriptor of the PID file.
/// @param path Path used in diagnostics.
/// @return `Ok(())` when the lock is held.
/// @exception PidFileError::AlreadyRunning When the lock is held elsewhere.
/// @exception PidFileError::Io On any other locking failure.
#[cfg(unix)]
fn lock_exclusive(file: &File, path: &Path) -> Result<(), PidFileError> {
    // SAFETY: `flock` acts on the owned descriptor and has no memory-safety
    // preconditions.
    let result = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if result == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    match error.kind() {
        io::ErrorKind::WouldBlock => Err(PidFileError::AlreadyRunning(read_pid(file))),
        _ => Err(PidFileError::from_io(
            "cannot lock the PID file",
            path,
            &error,
        )),
    }
}

/// @brief Take the exclusive lock on an open PID file descriptor.
/// @details Non-UNIX fallback without advisory locking; the first writer
///          wins and competing instances are not detected.
/// @param file Open descriptor of the PID file (unused).
/// @param path Path of the PID file (unused).
/// @return Always `Ok(())`.
#[cfg(not(unix))]
fn lock_exclusive(file: &File, path: &Path) -> Result<(), PidFileError> {
    let _ = (file, path);
    Ok(())
}

/// @brief Read the PID recorded in a PID file.
/// @details Rewinds the descriptor, reads its whole content, and parses the
///          leading decimal integer. Complexity: O(file size).
/// @param file Descriptor positioned anywhere; consumed to end.
/// @return Recorded PID, or `None` when unreadable or non-numeric.
fn read_pid(mut file: &File) -> Option<u32> {
    file.seek(SeekFrom::Start(0)).ok()?;
    let mut text = String::new();
    file.read_to_string(&mut text).ok()?;
    text.trim().parse().ok()
}

/// @brief Resolve the default PID file path (REQ-064).
/// @details `$XDG_RUNTIME_DIR/eastronsdmmonitor.pid` when
///          `XDG_RUNTIME_DIR` holds a non-empty value; otherwise the cache
///          directory of the application under the home directory, derived
///          from `$HOME` with the operating-system account home as fallback.
///          Complexity: O(1).
/// @return PID file path, or `None` when neither runtime directory nor home directory resolves.
#[must_use]
pub fn default_pid_file_path() -> Option<PathBuf> {
    if let Some(runtime_dir) = std::env::var_os(RUNTIME_DIR_VARIABLE) {
        if !runtime_dir.is_empty() {
            return Some(PathBuf::from(runtime_dir).join(PID_FILE_NAME));
        }
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(std::env::home_dir)?;
    Some(version_check::cache_path(&home).with_file_name(PID_FILE_NAME))
}
