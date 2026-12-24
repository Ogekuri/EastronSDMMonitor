//! @file rest_api.rs
//! @brief Shared REST request handler (`RestHandler`) and `/api/*` route constants delegated by `WebHandler`.
//! @details Serves `GET /api/status` (REQ-071), `GET /api/history` (REQ-115,
//!          REQ-116), `GET /api/push/vapid-public-key`,
//!          `POST /api/push/subscribe`, `POST /api/push/unsubscribe`, and
//!          `POST /api/push/test` (REQ-117) broadcasting the test notification
//!          to every subscriber and to the configured Pushover account
//!          (REQ-152, REQ-153) via same-origin reverse-proxy
//!          delegation inside `WebHandler` (DES-130). `GET /api/status`
//!          renders one JSON document via `serde_json` preserving member order
//!          `application`, `threads`, `time`, `system` (DES-124) with redacted
//!          Web Push telemetry (REQ-109, REQ-119). Unknown paths yield `404`
//!          and unsupported methods yield `405` with an accurate per-route
//!          `Allow` header (REQ-070). Complexity: O(slots) for status,
//!          O(samples in window) for history, O(subscriptions) for push test.
//! @satisfies DES-124 DES-130 DES-133 REQ-070 REQ-071 REQ-072 REQ-073 REQ-074 REQ-087 REQ-095 REQ-109 REQ-115 REQ-116 REQ-117 REQ-119 REQ-124 REQ-135 REQ-152 REQ-153 REQ-154 REQ-155

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use crate::eastronsdmmonitor::config::{self, ConfiguredMeter};
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
use crate::eastronsdmmonitor::service::history::BucketRequest;
use crate::eastronsdmmonitor::service::http::{
    self, Request, Response, ALLOWED_METHODS, ALLOWED_POST_METHODS,
};
use crate::eastronsdmmonitor::service::pushover::{format_test_notification, PushoverCredentials};
use crate::eastronsdmmonitor::service::supervisor::{ConfigHandle, ServiceBoard};
use crate::eastronsdmmonitor::service::syslog::{DebugSection, SyslogLogger};
use crate::eastronsdmmonitor::service::system_metrics::SystemSampler;
use crate::eastronsdmmonitor::version_check;

/// @brief Path of the status document (REQ-071).
pub const STATUS_PATH: &str = "/api/status";

/// @brief Path of the historical consumption query endpoint (REQ-115).
pub const HISTORY_PATH: &str = "/api/history";

/// @brief Path exposing the base64url VAPID public key (REQ-117).
pub const PUSH_VAPID_PATH: &str = "/api/push/vapid-public-key";

/// @brief Path registering a browser Web Push subscription (REQ-117).
pub const PUSH_SUBSCRIBE_PATH: &str = "/api/push/subscribe";

/// @brief Path removing a browser Web Push subscription (REQ-117).
pub const PUSH_UNSUBSCRIBE_PATH: &str = "/api/push/unsubscribe";

/// @brief Path triggering the test notification broadcast to every subscriber and to the Pushover account (REQ-117, REQ-152, REQ-153).
pub const PUSH_TEST_PATH: &str = "/api/push/test";

/// @brief Default history query span in seconds (`24` hours) when `from` is omitted.
const DEFAULT_HISTORY_SPAN_SECONDS: i64 = 86_400;

/// @brief Default sliding peak-hold window in seconds matching `capture:peak-hold-seconds` (REQ-155).
const DEFAULT_PEAK_HOLD_SECONDS: u16 = 600;

/// @brief Default acquisition poll period in seconds matching `capture:poll-seconds`.
const DEFAULT_POLL_SECONDS: u16 = 5;

/// @brief Shared REST request handler delegated by `WebHandler` for `/api/*` routes (DES-130).
#[derive(Debug)]
pub struct RestHandler {
    /// @brief Shared status board holding meters, alerting, history, and Web Push manager.
    board: Arc<ServiceBoard>,
    /// @brief Shared effective configuration.
    configuration: ConfigHandle,
    /// @brief Shared system metrics sampler.
    metrics: Arc<Mutex<SystemSampler>>,
    /// @brief Shared syslog logger for `DebugSection::Rest` tracing.
    logger: Arc<SyslogLogger>,
    /// @brief Process identifier published in the status document.
    pid: u32,
}

impl RestHandler {
    /// @brief Construct a REST handler bound to the shared service state.
    /// @param board Shared status board.
    /// @param configuration Shared effective configuration.
    /// @param metrics Shared system metrics sampler.
    /// @param logger Shared syslog logger.
    /// @param pid Process identifier published in `/api/status`.
    /// @return Initialized `RestHandler`.
    #[must_use]
    pub fn new(
        board: Arc<ServiceBoard>,
        configuration: ConfigHandle,
        metrics: Arc<Mutex<SystemSampler>>,
        logger: Arc<SyslogLogger>,
        pid: u32,
    ) -> Self {
        Self {
            board,
            configuration,
            metrics,
            logger,
            pid,
        }
    }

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

    /// @brief Build the `application` member (REQ-073, REQ-109, REQ-119).
    /// @details Complexity: O(configuration size).
    /// @return JSON value of the application record.
    fn application_document(&self) -> Value {
        let now = version_check::now_epoch();
        let configuration = self
            .configuration
            .read()
            .map(|effective| config::redact_sensitive_config(&effective.schema))
            .unwrap_or(Value::Null);
        let alerting = match self.board.alerting.lock().ok().map(|view| view.clone()) {
            Some(Value::Object(mut map)) => {
                map.insert("web_push".to_owned(), self.board.web_push.status_json());
                Value::Object(map)
            }
            Some(other) => other,
            None => Value::Null,
        };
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
            "peak_power": self.peak_power_document(now),
            "alerting": alerting,
            "auto_update": self.board.auto_update.lock().ok().map(|view| view.clone()),
        })
    }

    /// @brief Read `capture:peak-hold-seconds` and `capture:poll-seconds` from effective config (REQ-155).
    /// @return `(window_seconds, poll_seconds)` with schema defaults on fallback.
    fn configured_peak_settings(&self) -> (u16, u16) {
        self.configuration
            .read()
            .ok()
            .map(|effective| {
                let capture = &effective.schema["capture"];
                let parse_positive = |key: &str, default: u16| -> u16 {
                    capture[key]
                        .as_str()
                        .and_then(|raw| raw.parse::<u16>().ok())
                        .filter(|&value| value > 0)
                        .unwrap_or(default)
                };
                (
                    parse_positive("peak-hold-seconds", DEFAULT_PEAK_HOLD_SECONDS),
                    parse_positive("poll-seconds", DEFAULT_POLL_SECONDS),
                )
            })
            .unwrap_or((DEFAULT_PEAK_HOLD_SECONDS, DEFAULT_POLL_SECONDS))
    }

    /// @brief Build the `application.peak_power` sliding-window summary (REQ-124, REQ-155).
    /// @details Queries `History::peak_active_power` under a brief read lock (DES-133) over
    ///          `[now - window_seconds, now]`. Complexity: O(samples in window x log(samples)).
    /// @param now Current UTC epoch seconds.
    /// @return JSON object `{ window_seconds, watts, epoch }`.
    /// @satisfies DES-133 REQ-124 REQ-155
    fn peak_power_document(&self, now: i64) -> Value {
        let (window_seconds, poll_seconds) = self.configured_peak_settings();
        let meters = self.configured_meters();
        let from_epoch = now.saturating_sub(i64::from(window_seconds));
        let peak = self
            .board
            .history
            .read()
            .ok()
            .and_then(|guard| guard.peak_active_power(from_epoch, now, &meters, poll_seconds));
        match peak {
            Some((watts, epoch)) => json!({
                "window_seconds": window_seconds,
                "watts": watts,
                "epoch": epoch,
            }),
            None => json!({
                "window_seconds": window_seconds,
                "watts": Value::Null,
                "epoch": Value::Null,
            }),
        }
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

    /// @brief Resolve configured meter devices and optional labels from the effective configuration.
    /// @return Configured `ConfiguredMeter` list (empty if unconfigured or unreadable).
    fn configured_meters(&self) -> Vec<ConfiguredMeter> {
        self.configuration
            .read()
            .ok()
            .and_then(|effective| {
                effective.schema["capture"]["devices"]
                    .as_str()
                    .and_then(config::parse_meters_with_labels)
            })
            .unwrap_or_default()
    }

    /// @brief Answer `GET /api/history` with bucketed per-meter consumption (REQ-115, REQ-116).
    /// @details Accepts `bucket` as `"auto"` (default), an integer `>= 10` seconds, or `"month"`
    ///          for UTC calendar-month bucketing. Complexity: O(samples in window + devices x buckets).
    /// @param request Incoming request holding optional `from`, `to`, and `bucket` query parameters.
    /// @return JSON history document or `400 Bad Request` on invalid parameters.
    /// @satisfies DES-133 REQ-087 REQ-115 REQ-116
    fn handle_history(&self, request: &Request) -> Response {
        let now = version_check::now_epoch();
        let to_epoch = match request.query_param("to") {
            Some(raw) => match raw.parse::<i64>() {
                Ok(v) => v,
                Err(_) => return Response::bad_request_with("invalid 'to' epoch parameter"),
            },
            None => now,
        };
        let from_epoch = match request.query_param("from") {
            Some(raw) => match raw.parse::<i64>() {
                Ok(v) => v,
                Err(_) => return Response::bad_request_with("invalid 'from' epoch parameter"),
            },
            None => to_epoch.saturating_sub(DEFAULT_HISTORY_SPAN_SECONDS),
        };
        if from_epoch >= to_epoch {
            return Response::bad_request_with("'from' must be strictly less than 'to'");
        }
        let requested_bucket = match request.query_param("bucket") {
            Some(raw) if !raw.is_empty() && raw != "auto" => {
                if raw == "month" {
                    BucketRequest::Month
                } else {
                    match raw.parse::<i64>() {
                        Ok(v) if v >= 10 => BucketRequest::Seconds(v),
                        _ => return Response::bad_request_with("invalid 'bucket' parameter"),
                    }
                }
            }
            _ => BucketRequest::Auto,
        };
        let meters = self.configured_meters();
        let payload = match self.board.history.read() {
            Ok(guard) => {
                guard.query_consumption_with_bucket(from_epoch, to_epoch, requested_bucket, &meters)
            }
            Err(_) => {
                return Response::json_with_status(
                    500,
                    "Internal Server Error",
                    &json!({ "error": "history lock poisoned" }),
                );
            }
        };
        Response::json(&payload)
    }

    /// @brief Answer `POST /api/push/subscribe` by validating and storing one Web Push subscription (REQ-117).
    /// @param request Incoming POST request containing the browser `PushSubscription` JSON.
    /// @return `200 OK` JSON confirmation or `400 Bad Request` on validation failure.
    /// @satisfies REQ-117
    fn handle_push_subscribe(&self, request: &Request) -> Response {
        let body: Value = match serde_json::from_slice(&request.body) {
            Ok(value) => value,
            Err(_) => {
                return Response::json_with_status(
                    400,
                    "Bad Request",
                    &json!({ "error": "invalid JSON subscription body" }),
                );
            }
        };
        let endpoint = body["endpoint"].as_str().unwrap_or("");
        let p256dh = body["keys"]["p256dh"]
            .as_str()
            .or_else(|| body["p256dh"].as_str())
            .unwrap_or("");
        let auth = body["keys"]["auth"]
            .as_str()
            .or_else(|| body["auth"].as_str())
            .unwrap_or("");
        let device = body["device"].as_str().unwrap_or("");
        let proxy_host = request.forwarded_host().or_else(|| request.host());
        match self
            .board
            .web_push
            .subscribe(endpoint, p256dh, auth, device, proxy_host)
        {
            Ok(count) => Response::json(&json!({
                "subscribed": true,
                "subscription_count": count,
            })),
            Err(error) => Response::json_with_status(
                400,
                "Bad Request",
                &json!({ "error": error }),
            ),
        }
    }

    /// @brief Answer `POST /api/push/unsubscribe` by removing a subscription endpoint (REQ-117).
    /// @param request Incoming POST request containing `{"endpoint": "..."}`.
    /// @return `200 OK` JSON result or `400 Bad Request` on invalid JSON.
    /// @satisfies REQ-117
    fn handle_push_unsubscribe(&self, request: &Request) -> Response {
        let body: Value = match serde_json::from_slice(&request.body) {
            Ok(value) => value,
            Err(_) => {
                return Response::json_with_status(
                    400,
                    "Bad Request",
                    &json!({ "error": "invalid JSON unsubscribe body" }),
                );
            }
        };
        let endpoint = body["endpoint"].as_str().unwrap_or("");
        match self.board.web_push.unsubscribe(endpoint) {
            Ok((removed, count)) => Response::json(&json!({
                "unsubscribed": removed,
                "subscription_count": count,
            })),
            Err(error) => Response::json_with_status(
                400,
                "Bad Request",
                &json!({ "error": error }),
            ),
        }
    }

    /// @brief Answer `POST /api/push/test` by broadcasting the test notification to every subscriber and to the Pushover account (REQ-152, REQ-153).
    /// @details The request body is ignored: the Web Push notification always reaches every
    ///          registered subscriber without per-endpoint targeting (REQ-152). The Pushover
    ///          leg uses the effective `alerting` credentials and is skipped when either
    ///          credential is empty (REQ-153); delivery errors of either channel never fail
    ///          the request. The JSON response reports the Web Push dispatch counts and the
    ///          Pushover outcome (REQ-154). Complexity: O(subscriptions).
    /// @param request Incoming POST request (body ignored).
    /// @return `200 OK` JSON dispatch report.
    /// @satisfies REQ-117 REQ-118 REQ-152 REQ-153 REQ-154
    fn handle_push_test(&self, request: &Request) -> Response {
        let proxy_host = request.forwarded_host().or_else(|| request.host());
        let credentials = self
            .configuration
            .read()
            .map(|effective| PushoverCredentials::from_schema(&effective.schema))
            .unwrap_or_default();
        let report = self.board.web_push.send_test(proxy_host);
        let pushover = self.dispatch_test_pushover(&credentials);
        Response::json(&json!({
            "sent": report.sent,
            "pruned": report.pruned,
            "failed": report.failed,
            "subscription_count": report.subscription_count,
            "error": report.last_error,
            "pushover": pushover,
        }))
    }

    /// @brief Deliver the Pushover test notification when the account is configured (REQ-153).
    /// @details Complexity: O(message length) plus one bounded HTTPS request.
    /// @param credentials Effective `alerting` Pushover credentials.
    /// @return JSON outcome holding `configured`, `sent`, and `error` (REQ-154).
    /// @satisfies REQ-153 REQ-154
    fn dispatch_test_pushover(&self, credentials: &PushoverCredentials) -> Value {
        if !credentials.configured() {
            self.logger.debug(DebugSection::Pushover, || {
                "skipping test Pushover notification: pushover-user or pushover-token is not configured"
                    .to_owned()
            });
            return json!({ "configured": false, "sent": false, "error": null });
        }
        match self
            .board
            .pushover
            .send(&format_test_notification(credentials))
        {
            Ok(()) => {
                self.logger.notice("test Pushover notification delivered");
                json!({ "configured": true, "sent": true, "error": null })
            }
            Err(error) => {
                self.logger
                    .warning(&format!("test Pushover notification failed: {error}"));
                json!({ "configured": true, "sent": false, "error": error })
            }
        }
    }
}

impl http::Handler for RestHandler {
    /// @brief Dispatch `/api/*` requests with strict per-route method enforcement (REQ-070, REQ-071, REQ-115, REQ-117).
    /// @details Complexity: O(slots) for status, O(window samples) for history, O(subscriptions) for push.
    /// @param request Parsed HTTP request.
    /// @return JSON response, `404`, `405` with accurate `Allow`, or `400`.
    /// @satisfies REQ-070 REQ-071 REQ-115 REQ-117
    fn handle(&self, request: &Request) -> Response {
        let is_read = matches!(request.method.as_str(), "GET" | "HEAD");
        let is_post = request.method == "POST";
        let response = match request.path() {
            STATUS_PATH => {
                if is_read {
                    Response::json(&self.status_document())
                } else {
                    Response::method_not_allowed_with(ALLOWED_METHODS)
                }
            }
            HISTORY_PATH => {
                if is_read {
                    self.handle_history(request)
                } else {
                    Response::method_not_allowed_with(ALLOWED_METHODS)
                }
            }
            PUSH_VAPID_PATH => {
                if is_read {
                    Response::json(&json!({
                        "public_key": self.board.web_push.public_key_b64(),
                        "enabled": true,
                        "subscription_count": self.board.web_push.subscription_count(),
                    }))
                } else {
                    Response::method_not_allowed_with(ALLOWED_METHODS)
                }
            }
            PUSH_SUBSCRIBE_PATH => {
                if is_post {
                    self.handle_push_subscribe(request)
                } else {
                    Response::method_not_allowed_with(ALLOWED_POST_METHODS)
                }
            }
            PUSH_UNSUBSCRIBE_PATH => {
                if is_post {
                    self.handle_push_unsubscribe(request)
                } else {
                    Response::method_not_allowed_with(ALLOWED_POST_METHODS)
                }
            }
            PUSH_TEST_PATH => {
                if is_post {
                    self.handle_push_test(request)
                } else {
                    Response::method_not_allowed_with(ALLOWED_POST_METHODS)
                }
            }
            _ => Response::not_found(),
        };
        self.logger.debug(DebugSection::Rest, || {
            format!("{} {} -> {}", request.method, request.target, response.status)
        });
        response
    }
}
