//! @file signal_hub.rs
//! @brief Lifecycle signal delivery of the service mode: `SignalEvent` and `SignalHub`.
//! @details Self-pipe design (DES-116): `SignalHub::install` creates a
//!          close-on-exec pipe, registers one async-signal-safe handler for
//!          `SIGTERM`, `SIGINT`, `SIGHUP`, `SIGUSR1`, and `SIGUSR2` that
//!          writes the signal number into the pipe, and ignores `SIGPIPE` so
//!          a write to a closed socket cannot terminate the process.
//!          `block_lifecycle_signals` blocks the set on the calling thread
//!          before any runner thread spawns (every spawned thread inherits
//!          the mask); `unblock_lifecycle_signals` restores delivery on the
//!          main thread after the supervisor started every slot; `wait`
//!          blocks on the read end and maps the byte into a `SignalEvent`
//!          (`SIGTERM`/`SIGINT` -> terminate, `SIGHUP` -> reload,
//!          `SIGUSR1` -> soft restart, `SIGUSR2` -> hard restart). The
//!          handlers run with `SA_RESTART`, so interrupted blocking calls of
//!          runner threads resume transparently. Complexity: O(1) per
//!          operation.
//! @satisfies DES-116 REQ-056 REQ-057 REQ-058 REQ-060 REQ-061

use std::io;
use std::sync::atomic::{AtomicI32, Ordering};

/// @brief Lifecycle event derived from one received signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalEvent {
    /// @brief `SIGTERM` or `SIGINT`: soft stop of every runner thread (REQ-056, REQ-057).
    Terminate,
    /// @brief `SIGHUP`: configuration reload (REQ-058).
    Reload,
    /// @brief `SIGUSR1`: soft restart of every runner thread (REQ-060).
    SoftRestart,
    /// @brief `SIGUSR2`: hard restart through exit status `3` (REQ-061).
    HardRestart,
}

/// @brief Write end of the self-pipe shared with the signal handlers.
/// @details Holds `-1` until `SignalHub::install` stores the descriptor; the
///          handlers read it with sequential consistency.
static WRITE_END: AtomicI32 = AtomicI32::new(-1);

/// @brief Lifecycle signals forwarded to the main thread.
const LIFECYCLE_SIGNALS: [libc::c_int; 5] = [
    libc::SIGTERM,
    libc::SIGINT,
    libc::SIGHUP,
    libc::SIGUSR1,
    libc::SIGUSR2,
];

/// @brief Forward one lifecycle signal into the self-pipe.
/// @details Async-signal-safe: one `write(2)` of the signal number; the
///          return value is irrelevant because the pipe cannot fill (five
///          distinct one-byte signals at most per burst).
/// @param signal Received signal number.
extern "C" fn forward_signal(signal: libc::c_int) {
    let write_end = WRITE_END.load(Ordering::SeqCst);
    if write_end >= 0 {
        let byte = [signal as u8];
        // SAFETY: `write` stores into the pipe from a one-byte buffer owned by
        // this frame; the descriptor is valid until `SignalHub` drops.
        unsafe {
            libc::write(write_end, byte.as_ptr().cast(), 1);
        }
    }
}

/// @brief Owner of the self-pipe and of the lifecycle signal handlers.
/// @details Dropping the hub restores the default disposition of every
///          lifecycle signal and closes both descriptors.
#[derive(Debug)]
pub struct SignalHub {
    /// @brief Read end of the self-pipe consumed by the main thread.
    read_end: libc::c_int,
    /// @brief Write end of the self-pipe written by the handlers.
    write_end: libc::c_int,
}

impl SignalHub {
    /// @brief Create the self-pipe and install the lifecycle signal handlers.
    /// @details Creates the pipe with `FD_CLOEXEC` on both ends, publishes
    ///          the write end, installs `forward_signal` for every lifecycle
    ///          signal with `SA_RESTART` and the whole lifecycle set masked
    ///          during the handler, then sets `SIGPIPE` to `SIG_IGN`. On a
    ///          failure the descriptors close and the default dispositions
    ///          are restored before the error returns. Complexity: O(1).
    /// @return Hub owning the pipe.
    /// @exception io::Error When `pipe`, `fcntl`, `sigaction`, or `signal` fails.
    pub fn install() -> io::Result<Self> {
        let mut descriptors = [0 as libc::c_int; 2];
        // SAFETY: `descriptors` holds two writable `c_int` slots.
        if unsafe { libc::pipe(descriptors.as_mut_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let hub = Self {
            read_end: descriptors[0],
            write_end: descriptors[1],
        };
        if let Err(error) = hub.configure() {
            hub.restore_defaults();
            return Err(error);
        }
        WRITE_END.store(hub.write_end, Ordering::SeqCst);
        // SAFETY: `signal` with `SIG_IGN` has no preconditions.
        unsafe {
            libc::signal(libc::SIGPIPE, libc::SIG_IGN);
        }
        Ok(hub)
    }

    /// @brief Apply `FD_CLOEXEC` and register every lifecycle handler.
    /// @details Runs after the pipe creation; a failure triggers
    ///          `restore_defaults`. Complexity: O(number of lifecycle signals).
    /// @return `Ok(())` when every step succeeded.
    /// @exception io::Error On `fcntl` or `sigaction` failure.
    fn configure(&self) -> io::Result<()> {
        for descriptor in [self.read_end, self.write_end] {
            // SAFETY: `fcntl` reads or sets descriptor flags on a valid descriptor.
            if unsafe { libc::fcntl(descriptor, libc::F_SETFD, libc::FD_CLOEXEC) } == -1 {
                return Err(io::Error::last_os_error());
            }
        }
        for signal in LIFECYCLE_SIGNALS {
            // SAFETY: a zeroed `sigaction` is the documented initial state; every
            // field used by the kernel is assigned below.
            let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
            action.sa_sigaction = forward_signal as extern "C" fn(libc::c_int) as usize;
            action.sa_flags = libc::SA_RESTART;
            // SAFETY: `sigemptyset` and `sigaddset` operate on the local mask.
            unsafe {
                libc::sigemptyset(&mut action.sa_mask);
                for masked in LIFECYCLE_SIGNALS {
                    libc::sigaddset(&mut action.sa_mask, masked);
                }
                if libc::sigaction(signal, &action, std::ptr::null_mut()) == -1 {
                    return Err(io::Error::last_os_error());
                }
            }
        }
        Ok(())
    }

    /// @brief Restore the default disposition of every lifecycle signal.
    /// @details Runs on drop and on a partial installation failure.
    fn restore_defaults(&self) {
        for signal in LIFECYCLE_SIGNALS {
            // SAFETY: `signal` with `SIG_DFL` has no preconditions.
            unsafe {
                libc::signal(signal, libc::SIG_DFL);
            }
        }
    }

    /// @brief Block the lifecycle signal set on the calling thread.
    /// @details Call before spawning runner threads so every thread inherits
    ///          the blocked mask and the handlers only ever run on the main
    ///          thread. Complexity: O(1).
    /// @return `Ok(())` when `pthread_sigmask` succeeded.
    /// @exception io::Error When `pthread_sigmask` fails.
    pub fn block_lifecycle_signals() -> io::Result<()> {
        change_mask(libc::SIG_BLOCK)
    }

    /// @brief Unblock the lifecycle signal set on the calling thread.
    /// @details Call on the main thread after the supervisor started every
    ///          slot; signals raised meanwhile stay pending and are delivered
    ///          right after the unblock. Complexity: O(1).
    /// @return `Ok(())` when `pthread_sigmask` succeeded.
    /// @exception io::Error When `pthread_sigmask` fails.
    pub fn unblock_lifecycle_signals() -> io::Result<()> {
        change_mask(libc::SIG_UNBLOCK)
    }

    /// @brief Block until the next lifecycle event arrives.
    /// @details Reads one byte from the self-pipe with `EINTR` retry; an
    ///          end-of-file or unreadable pipe maps to `Terminate` so the
    ///          service fails towards a safe stop. Complexity: O(1).
    /// @return The event encoded by the received signal.
    pub fn wait(&self) -> SignalEvent {
        loop {
            let mut byte = [0_u8; 1];
            // SAFETY: `read` fills a one-byte buffer owned by this frame from the
            // owned read descriptor.
            let count = unsafe { libc::read(self.read_end, byte.as_mut_ptr().cast(), 1) };
            if count == 1 {
                return Self::map(byte[0] as libc::c_int);
            }
            if count < 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
            }
            return SignalEvent::Terminate;
        }
    }

    /// @brief Map one forwarded signal number to its lifecycle event.
    /// @details Unknown numbers map to `Terminate`.
    /// @param signal Forwarded signal number.
    /// @return Lifecycle event.
    fn map(signal: libc::c_int) -> SignalEvent {
        match signal {
            libc::SIGHUP => SignalEvent::Reload,
            libc::SIGUSR1 => SignalEvent::SoftRestart,
            libc::SIGUSR2 => SignalEvent::HardRestart,
            _ => SignalEvent::Terminate,
        }
    }
}

impl Drop for SignalHub {
    /// @brief Restore the default dispositions and close the self-pipe.
    fn drop(&mut self) {
        WRITE_END.store(-1, Ordering::SeqCst);
        self.restore_defaults();
        for descriptor in [self.read_end, self.write_end] {
            // SAFETY: `close` releases the owned descriptors.
            unsafe {
                libc::close(descriptor);
            }
        }
    }
}

/// @brief Apply one `pthread_sigmask` operation with the lifecycle signal set.
/// @details Builds the full lifecycle set and applies `how` on the calling
///          thread. Complexity: O(1).
/// @param `SIG_BLOCK` or `SIG_UNBLOCK`.
/// @return `Ok(())` when the kernel applied the mask.
/// @exception io::Error When `pthread_sigmask` fails.
fn change_mask(how: libc::c_int) -> io::Result<()> {
    // SAFETY: `sigset_t` is a plain C struct; `sigemptyset` and `sigaddset`
    // initialize it before `pthread_sigmask` reads it.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for signal in LIFECYCLE_SIGNALS {
            libc::sigaddset(&mut set, signal);
        }
        if libc::pthread_sigmask(how, &set, std::ptr::null_mut()) != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
