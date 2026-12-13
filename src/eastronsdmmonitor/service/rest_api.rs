//! @file rest_api.rs
//! @brief `rest-api` slot of the service mode: `RestApi`, `RestHandler`, `REST_LISTEN_ENDPOINT`, and `rest_port`.
//! @details Serves `GET /api/status` (REQ-071) on the hardcoded loopback
//!          endpoint (CTN-015) with one JSON document built through
//!          `serde_json` in the member order `application`, `threads`,
//!          `time`, `system` (DES-124): `application` holds the name,
//!          version, process identifier, phase, start timestamp, uptime,
//!          reload and soft-restart counters, and the effective
//!          configuration (REQ-073); `threads` holds one entry per registry
//!          slot (REQ-072); `system` holds the CPU, load, and memory metrics
//!          (REQ-074). Every response carries
//!          `Access-Control-Allow-Origin: *` because the status application
//!          originates from the HTTP server port (REQ-076); every other path
//!          returns `404` and every other method `405` (REQ-070). The loop
//!          refreshes the system sampler once per second (REQ-075). The
//!          runner binds the listener (a bind failure is fatal, REQ-067).
//!          Complexity: O(number of slots) per request plus O(file size)
//!          per tick.
//! @satisfies DES-113 DES-124 REQ-055 REQ-067 REQ-070 REQ-071 REQ-072 REQ-073 REQ-074 REQ-075 REQ-076 CTN-015

use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use crate::eastronsdmmonitor::config;
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
use crate::eastronsdmmonitor::service::http::{self, Request, Response, ServeHooks};
use crate::eastronsdmmonitor::service::supervisor::{
    ConfigHandle, Service, ServiceBoard, ServiceContext, ServiceError, SlotId,
};
use crate::eastronsdmmonitor::service::syslog::{DebugSection, SyslogLogger};
use crate::eastronsdmmonitor::service::system_metrics::SystemSampler;
use crate::eastronsdmmonitor::version_check;

/// @brief Loopback listen endpoint of the REST service (CTN-015).
pub const REST_LISTEN_ENDPOINT: &str = "127.0.0.1:18081";

/// @brief Path of the status document (REQ-071).
pub const STATUS_PATH: &str = "/api/status";

/// @brief Delay between two system metrics refreshes (REQ-075).
const TICK_INTERVAL: Duration = Duration::from_secs(1);

/// @brief Resolve the TCP port of the REST listen endpoint.
/// @details Returns the text after the last colon. Complexity: O(1).
/// @return Port digits.
#[must_use]
pub fn rest_port() -> &'static str {
    REST_LISTEN_ENDPOINT
        .rsplit(':')
        .next()
        .unwrap_or(REST_LISTEN_ENDPOINT)
}

/// @brief Runner of the `rest-api` slot.
/// @details Stateless; every run binds a fresh listener.
#[derive(Debug, Clone, Copy, Default)]
pub struct RestApi;

impl RestApi {
    /// @brief Build the runner.
    /// @details Complexity: O(1).
    /// @return Runner instance.
    pub fn new() -> Self {
        Self
    }
}

impl Service for RestApi {
    /// @brief Bind the REST endpoint and serve until the stop token is set.
    /// @details A bind failure is `ServiceError::Fatal` (REQ-067); the idle
    ///          tick refreshes the system sampler through `SystemSampler::refresh`
    ///          and records a failure without logging it every second.
    ///          Complexity: O(requests) plus O(file size) per tick.
    /// @param context Execution context of the current run.
    /// @return `Ok(())` after a requested stop.
    /// @exception ServiceError::Fatal When `REST_LISTEN_ENDPOINT` cannot be bound.
    /// @exception ServiceError::Failure When the accept loop cannot continue.
    fn run(&self, context: ServiceContext) -> Result<(), ServiceError> {
        let listener = TcpListener::bind(REST_LISTEN_ENDPOINT).map_err(|error| {
            ServiceError::Fatal(format!("cannot bind {REST_LISTEN_ENDPOINT}: {error}"))
        })?;
        let handler = Arc::new(RestHandler {
            board: Arc::clone(&context.board),
            configuration: Arc::clone(&context.configuration),
            metrics: Arc::clone(&context.metrics),
            logger: Arc::clone(&context.logger),
            pid: std::process::id(),
        });
        let on_request = || context.board.record_request(SlotId::RestApi);
        let on_tick = || {
            if let Ok(mut sampler) = context.metrics.lock() {
                if let Err(error) = sampler.refresh() {
                    sampler.record_failure(error);
                }
            }
        };
        let hooks = ServeHooks {
            stop: &context.stop,
            on_request: &on_request,
            on_tick: &on_tick,
            tick_interval: TICK_INTERVAL,
            cross_origin: true,
        };
        http::serve(listener, handler, hooks).map_err(|error| match error {
            http::ServeError::Fatal(text) => ServiceError::Fatal(text),
            http::ServeError::Failure(text) => ServiceError::Failure(text),
        })
    }
}

/// @brief Request handler of the status document.
#[derive(Debug)]
struct RestHandler {
    /// @brief Shared status board.
    board: Arc<ServiceBoard>,
    /// @brief Shared effective configuration.
    configuration: ConfigHandle,
    /// @brief Shared system metrics sampler.
    metrics: Arc<Mutex<SystemSampler>>,
    /// @brief Shared syslog logger for `DebugSection::Rest` tracing.
    logger: Arc<SyslogLogger>,
    /// @brief Process identifier published in the document.
    pid: u32,
}

impl RestHandler {
    /// @brief Build the status document (DES-124).
    /// @details Member order: `application`, `threads`, `time`, `system`.
    ///          Complexity: O(number of slots).
    /// @return JSON value of the document.
    #[must_use]
    fn status_document(&self) -> Value {
        json!({
            "application": self.application_document(),
            "threads": self.threads_document(),
            "time": self.time_document(),
            "system": self.system_document(),
        })
    }

    /// @brief Build the `application` member (REQ-073).
    /// @details Complexity: O(configuration size).
    /// @return JSON value of the application record.
    fn application_document(&self) -> Value {
        let now = version_check::now_epoch();
        let configuration = self
            .configuration
            .read()
            .map(|effective| config::redact_sensitive_config(&effective.schema))
            .unwrap_or(Value::Null);
        json!({
            "name": PROGRAM_NAME,
            "version": VERSION,
            "pid": self.pid,
            "state": self.board.phase().label(),
            "started_at": version_check::human_timestamp(self.board.started_epoch),
            "uptime_seconds": now.saturating_sub(self.board.started_epoch),
            "reloads": self.board.reloads(),
            "soft_restarts": self.board.soft_restarts(),
            "configuration": configuration,
            "meters": self.board.meters.lock().ok().map(|view| view.clone()),
            "alerting": self.board.alerting.lock().ok().map(|view| view.clone()),
        })
    }

    /// @brief Build the `threads` member (REQ-072).
    /// @details One entry per registry slot in registry order. Complexity:
    ///          O(number of slots).
    /// @return JSON array of the slot records.
    fn threads_document(&self) -> Value {
        Value::Array(
            self.board
                .snapshot()
                .iter()
                .map(|status| {
                    json!({
                        "id": status.id,
                        "name": status.name,
                        "state": status.state.label(),
                        "since": version_check::human_timestamp(status.since_epoch),
                        "requests": status.requests,
                        "detail": status.detail,
                    })
                })
                .collect(),
        )
    }

    /// @brief Build the `time` member.
    /// @details Complexity: O(1).
    /// @return JSON value holding the UTC timestamp and the epoch seconds.
    fn time_document(&self) -> Value {
        let now = version_check::now_epoch();
        json!({
            "utc": version_check::human_timestamp(now),
            "epoch": now,
        })
    }

    /// @brief Build the `system` member (REQ-074).
    /// @details Reads the latest published sample; a poisoned sampler
    ///          publishes `Null` metrics. Complexity: O(1).
    /// @return JSON value of the system metrics.
    fn system_document(&self) -> Value {
        let sampled = self
            .metrics
            .lock()
            .map(|sampler| (sampler.metrics(), sampler.last_error().to_owned()))
            .ok();
        match sampled {
            Some((metrics, error)) => json!({
                "cpu": {
                    "usage_percent": metrics.cpu.usage_percent,
                    "count": metrics.cpu.count,
                    "load_average": metrics.cpu.load_average,
                },
                "memory": {
                    "total_bytes": metrics.memory.total_bytes,
                    "used_bytes": metrics.memory.used_bytes,
                    "available_bytes": metrics.memory.available_bytes,
                },
                "sampled_at": version_check::human_timestamp(metrics.sampled_at_epoch),
                "error": error,
            }),
            None => Value::Null,
        }
    }
}

impl http::Handler for RestHandler {
    /// @brief Answer `GET /api/status` with the status document.
    /// @details Every other path returns `404` (REQ-070); the cross-origin
    ///          flag marks every produced response (REQ-076). Complexity:
    ///          O(number of slots).
    /// @param request Parsed request.
    /// @return JSON response or `404`.
    fn handle(&self, request: &Request) -> Response {
        let mut response = if request.path() == STATUS_PATH {
            Response::json(&self.status_document())
        } else {
            Response::not_found()
        };
        self.logger.debug(DebugSection::Rest, || {
            format!("{} {} -> {}", request.method, request.target, response.status)
        });
        response.cross_origin = true;
        response
    }
}
