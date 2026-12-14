//! @file mod.rs
//! @brief Root of the `eastronsdmmonitor` application module tree.
//! @details Declares the seven distributed modules held under
//!          `src/eastronsdmmonitor/` (DES-004, DES-009). `core` owns the
//!          CLI dispatch and the injected side-effect boundary; the other
//!          modules are independent leaves reached only from `core`
//!          (`colors` additionally serves `version_check` and
//!          `config_render`), so management commands, the version check,
//!          the configuration subsystem, and the service mode stay isolated
//!          from one another (DES-005, DES-006, DES-011, DES-111).
//!          Module map:
//!          - `core`: gated pre-dispatch, command routing, exit codes, `service` subcommand routing.
//!          - `management`: help screen, `--upgrade`, `--uninstall`.
//!          - `version_check`: HTTPS queries, idle-time cache, notifications, `--ver` report.
//!          - `colors`: embedded internal color JSON document.
//!          - `config`: canonical schema, validation, atomic persistence, configuration CLI handlers.
//!          - `config_render`: shared data-driven tree and table renderer of `--print` and `--info`.
//!          - `service`: long-running service mode: thread supervisor, lifecycle signals, PID file, syslog, unified HTTP/REST server (PRJ-010).
//! @satisfies DES-004 DES-005 DES-006 DES-011 DES-111

pub mod colors;
pub mod config;
pub mod config_render;
pub mod core;
pub mod management;
pub mod service;
pub mod version_check;
