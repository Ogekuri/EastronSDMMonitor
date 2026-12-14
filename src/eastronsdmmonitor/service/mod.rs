//! @file mod.rs
//! @brief Root of the service-mode module tree of `eastronsdmmonitor`.
//! @details Declares the leaf modules held under
//!          `src/eastronsdmmonitor/service/` (DES-111) and re-exports the
//!          composition-root surface of `lifecycle`: the `service`
//!          subcommand predicate (REQ-054), the process entry `run_service`
//!          (PRJ-010), the exit statuses (A-24), the default HTTP listen
//!          endpoint (CTN-015, REQ-130, REQ-131), and the soft-shutdown grace
//!          period (REQ-056).
//!          Module map:
//!          - `lifecycle`: composition root; PID file, signal hub, configuration
//!            reload pipeline with live listener rebinding, event loop, exit statuses.
//!          - `supervisor`: slot registry, stop tokens, status board, `Service`
//!            trait, thread launch and software stop.
//!          - `signal_hub`: self-pipe delivery of the lifecycle signals.
//!          - `pid_file`: exclusive PID file guard.
//!          - `syslog`: `syslog(3)` logger.
//!          - `http`: blocking HTTP/1.1 server for the unified HTTP/REST listener.
//!          - `bus`: shared per-endpoint TCP-to-RS485 Modbus RTU session manager.
//!          - `capture`: `data-capture-monitoring` slot; shared-bus schedule and REST projection.
//!          - `meter`: RTU request/reply transactions (FC04 reads and FC05 coil writes) and quantity table.
//!          - `history`: retained readings, retention window, and shard checkpoints.
//!          - `alerting`: `alerting` slot; four-state hysteresis FSM, Pushover, and RS-485 physical alarm.
//!          - `auto_update`: `auto-update` slot; periodic release checks, SHA-256 verification, smoke-test, atomic install, and restart.
//!          - `pushover`: blocking Pushover HTTPS notification client.
//!          - `web_app`: `http-server` slot serving the status application, delegating `/api/*`, and refreshing system metrics.
//!          - `web_push`: RFC 8292 VAPID + RFC 8291 `aes128gcm` Web Push manager.
//!          - `rest_api`: shared `RestHandler` serving `/api/status`, `/api/history`, and `/api/push/*`.
//!          - `system_metrics`: `/proc` sampler of CPU, load, and memory.
//! @satisfies CTN-015 DES-111 DES-126 DES-127 DES-130 DES-131 PRJ-010 PRJ-013 PRJ-014 PRJ-015 REQ-130 REQ-131

pub mod alerting;
pub mod auto_update;
pub mod bus;
pub mod capture;
pub mod history;
pub mod http;
pub mod lifecycle;
pub mod meter;
pub mod pid_file;
pub mod pushover;
pub mod rest_api;
#[cfg(unix)]
pub mod signal_hub;
pub mod supervisor;
pub mod syslog;
pub mod system_metrics;
pub mod web_app;
pub mod web_push;

pub use lifecycle::{
    is_service_invocation, run_service, EXIT_ALREADY_RUNNING, EXIT_HARD_RESTART, EXIT_INIT_FAILURE,
    EXIT_OK, SERVICE_SUBCOMMAND, SHUTDOWN_GRACE,
};
