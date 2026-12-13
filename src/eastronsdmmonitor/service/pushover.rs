//! @file pushover.rs
//! @brief Blocking Pushover HTTPS notification client (`PushoverMessage`, `PushoverSender`, `HttpPushoverSender`).
//! @details Sends alarm armed and disarmed notifications to the Pushover
//!          Messages API (`https://api.pushover.net/1/messages.json`) using
//!          the existing blocking `ureq` rustls client with a bounded timeout
//!          (DES-127, REQ-103, REQ-104, REQ-105). Priority `2` (emergency)
//!          automatically includes `retry` and `expire` parameters mandated by
//!          the Pushover API (REQ-105). Trait injection (`PushoverSender`)
//!          isolates unit and integration tests from the live network.
//!          Complexity: O(message length) per request.
//! @satisfies DES-127 REQ-103 REQ-104 REQ-105

use std::time::Duration;

use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;

/// @brief Production Pushover Messages HTTPS API endpoint (REQ-104).
pub const PUSHOVER_ENDPOINT: &str = "https://api.pushover.net/1/messages.json";

/// @brief Global HTTP timeout bounding every Pushover request (REQ-105).
pub const PUSHOVER_TIMEOUT: Duration = Duration::from_secs(5);

/// @brief Retry interval in seconds included for emergency priority (`2`) notifications (REQ-105).
pub const EMERGENCY_RETRY_SECONDS: u32 = 60;

/// @brief Expiration window in seconds included for emergency priority (`2`) notifications (REQ-105).
pub const EMERGENCY_EXPIRE_SECONDS: u32 = 3600;

/// @brief Structured Pushover notification payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushoverMessage {
    /// @brief Pushover application API token.
    pub token: String,
    /// @brief Pushover recipient user key.
    pub user: String,
    /// @brief Notification title.
    pub title: String,
    /// @brief Notification body text.
    pub message: String,
    /// @brief Priority in `-2..=2` (default `1`, REQ-103).
    pub priority: i8,
}

/// @brief Build the ordered form fields submitted to the Pushover Messages API.
/// @details Includes `token`, `user`, `title`, `message`, and `priority`;
///          appends `retry` and `expire` when `priority == 2` so emergency
///          notifications satisfy the Pushover API contract (REQ-105).
///          Complexity: O(message length).
/// @param payload Notification payload to encode.
/// @return Ordered `(key, value)` form pairs.
/// @satisfies REQ-104 REQ-105
#[must_use]
pub fn build_form_fields(payload: &PushoverMessage) -> Vec<(&'static str, String)> {
    let mut fields = vec![
        ("token", payload.token.clone()),
        ("user", payload.user.clone()),
        ("title", payload.title.clone()),
        ("message", payload.message.clone()),
        ("priority", payload.priority.to_string()),
    ];
    if payload.priority == 2 {
        fields.push(("retry", EMERGENCY_RETRY_SECONDS.to_string()));
        fields.push(("expire", EMERGENCY_EXPIRE_SECONDS.to_string()));
    }
    fields
}

/// @brief Side-effect boundary delivering one Pushover notification.
/// @details Production code binds `HttpPushoverSender`; tests bind an
///          in-memory recorder or loopback fake so tests never contact
///          `api.pushover.net`.
pub trait PushoverSender: Send + Sync {
    /// @brief Deliver one Pushover notification.
    /// @param payload Complete notification payload.
    /// @return `Ok(())` when accepted by Pushover; `Err(reason)` on failure.
    fn send(&self, payload: &PushoverMessage) -> Result<(), String>;
}

/// @brief Blocking HTTPS Pushover sender backed by `ureq`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpPushoverSender {
    /// @brief Target API URL (production `PUSHOVER_ENDPOINT` or test loopback URL).
    endpoint: String,
    /// @brief Global request timeout.
    timeout: Duration,
    /// @brief `User-Agent` header value.
    user_agent: String,
}

impl HttpPushoverSender {
    /// @brief Build the production Pushover sender targeting `PUSHOVER_ENDPOINT`.
    /// @return Configured HTTPS sender with `PUSHOVER_TIMEOUT`.
    #[must_use]
    pub fn new() -> Self {
        Self::with_endpoint(PUSHOVER_ENDPOINT, PUSHOVER_TIMEOUT)
    }

    /// @brief Build a Pushover sender targeting a custom endpoint and timeout.
    /// @details Used by loopback integration tests without contacting the internet.
    /// @param endpoint Target HTTP/HTTPS URL.
    /// @param timeout Global request budget.
    /// @return Configured sender.
    #[must_use]
    pub fn with_endpoint(endpoint: impl Into<String>, timeout: Duration) -> Self {
        Self {
            endpoint: endpoint.into(),
            timeout,
            user_agent: format!("{PROGRAM_NAME}/{VERSION}"),
        }
    }

    /// @brief Configured target endpoint URL.
    /// @return Endpoint string.
    #[must_use]
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// @brief Configured global timeout budget.
    /// @return Timeout duration.
    #[must_use]
    pub fn timeout(&self) -> Duration {
        self.timeout
    }
}

impl Default for HttpPushoverSender {
    /// @brief Build the default production Pushover sender.
    /// @return Result of `HttpPushoverSender::new`.
    fn default() -> Self {
        Self::new()
    }
}

impl PushoverSender for HttpPushoverSender {
    /// @brief Submit one notification via HTTP POST form encoding.
    /// @details Never embeds secret token or user values into returned error
    ///          strings. Complexity: O(message length).
    /// @param payload Notification payload.
    /// @return `Ok(())` on HTTP 2xx; `Err(diagnostic)` on HTTP error or transport failure.
    /// @satisfies REQ-104 REQ-105
    fn send(&self, payload: &PushoverMessage) -> Result<(), String> {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(self.timeout))
            .build();
        let agent = ureq::Agent::new_with_config(config);
        let fields = build_form_fields(payload);
        let form: Vec<(&str, &str)> = fields
            .iter()
            .map(|(key, value)| (*key, value.as_str()))
            .collect();
        let response = agent
            .post(&self.endpoint)
            .header("User-Agent", &self.user_agent)
            .send_form(form)
            .map_err(|error| match error {
                ureq::Error::StatusCode(code) => format!("HTTP {code}"),
                ureq::Error::Timeout(_) => "request timed out".to_owned(),
                other => format!("transport error: {other}"),
            })?;
        let status = response.status().as_u16();
        if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(format!("HTTP {status}"))
        }
    }
}
