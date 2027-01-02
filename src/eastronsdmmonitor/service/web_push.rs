//! @file web_push.rs
//! @brief Safe-Rust RFC 8292 VAPID + RFC 8291 `aes128gcm` Web Push manager (`WebPushManager`, `WebPushSender`, `HttpWebPushSender`, `PushSubscription`, `WebPushPayload`).
//! @details Generates or imports a P-256 VAPID keypair and atomically persists
//!          it and the client subscriptions with `0600` permissions at
//!          `$HOME/.config/eastronsdmmonitor/webpush.json` (DES-131, DES-132). Validates incoming browser
//!          subscriptions (strict HTTPS endpoint, non-private host, 65-byte
//!          uncompressed P-256 `p256dh`, 16-byte `auth`), signs RFC 8292 ES256
//!          VAPID JWT tokens using `ring`, encrypts JSON notification payloads
//!          using RFC 8291 / RFC 8188 `aes128gcm`, and dispatches blocking
//!          HTTPS POST requests via `ureq` with finite timeout (REQ-117,
//!          REQ-118). Automatically prunes expired `404` / `410` subscriptions
//!          and exposes strictly redacted telemetry for `/api/status`
//!          (REQ-119). Also dispatches post-restart auto-update notifications
//!          (PRJ-015, REQ-143) and broadcasts the test notification to every
//!          subscriber (REQ-152). Complexity: O(subscriptions x payload size) per dispatch.
//! @satisfies PRJ-015 DES-111 DES-131 DES-132 REQ-109 REQ-117 REQ-118 REQ-119 REQ-143 REQ-152

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::IpAddr;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use ring::aead::{self, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::agreement::{self, EphemeralPrivateKey, UnparsedPublicKey};
use ring::hkdf;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use serde_json::{json, Value};

use crate::eastronsdmmonitor::config;
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
use crate::eastronsdmmonitor::service::alerting::{AlertTransition, ProlongedTransition};
use crate::eastronsdmmonitor::service::syslog::{DebugSection, SyslogLogger};
use crate::eastronsdmmonitor::version_check;

/// @brief File name of the persisted Web Push VAPID key and subscription store (DES-132).
pub const WEBPUSH_FILE_NAME: &str = "webpush.json";

/// @brief Global HTTP timeout bounding every Web Push delivery request.
pub const WEBPUSH_TIMEOUT: Duration = Duration::from_secs(6);

/// @brief Default VAPID `sub` claim used when no reverse-proxy host has been observed.
pub const DEFAULT_VAPID_SUBJECT: &str = "mailto:alerts@eastronsdmmonitor.app";

/// @brief Default push message TTL in seconds (`24` hours).
pub const WEBPUSH_TTL_SECONDS: u32 = 86_400;

/// @brief VAPID JWT validity window in seconds (`12` hours, within RFC 8292 24h cap).
const VAPID_EXPIRY_SECONDS: i64 = 43_200;

/// @brief Maximum accepted subscription endpoint URL length in bytes.
const MAX_ENDPOINT_LEN: usize = 2048;

/// @brief Maximum accepted size of a P-256 PKCS#8 private key file.
const MAX_VAPID_KEY_FILE_BYTES: u64 = 4096;

/// @brief Maximum stored subscriptions retained simultaneously.
const MAX_SUBSCRIPTIONS: usize = 64;

/// @brief Expected length in bytes of an uncompressed NIST P-256 public key (`0x04 || X || Y`).
const P256_UNCOMPRESSED_LEN: usize = 65;

/// @brief Expected length in bytes of an RFC 8291 client authentication secret.
const AUTH_SECRET_LEN: usize = 16;

/// @brief Default `aes128gcm` record size parameter (`rs`) written into the RFC 8188 header.
const AES128GCM_MIN_RECORD_SIZE: u32 = 4096;

/// @brief HKDF output-length adapter implementing `ring::hkdf::KeyType`.
struct FixedHkdfLen(usize);

impl hkdf::KeyType for FixedHkdfLen {
    /// @brief Requested output length in bytes.
    fn len(&self) -> usize {
        self.0
    }
}

/// @brief Validated Web Push subscription submitted by a browser or iOS PWA client (REQ-117).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushSubscription {
    /// @brief Push service HTTPS endpoint URL.
    pub endpoint: String,
    /// @brief Base64url-encoded 65-byte uncompressed P-256 client public key.
    pub p256dh: String,
    /// @brief Base64url-encoded 16-byte client authentication secret.
    pub auth: String,
    /// @brief Optional client device label (for example `ios/mobile`).
    pub device: String,
    /// @brief UTC epoch seconds when the subscription was created or refreshed.
    pub created_at: i64,
}

/// @brief Structured notification JSON payload delivered to the Service Worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebPushPayload {
    /// @brief Notification title displayed by the OS.
    pub title: String,
    /// @brief Notification body text.
    pub body: String,
    /// @brief Stable notification tag (`eastronsdm-alert`, `eastronsdm-test`, or `eastronsdm-update`).
    pub tag: String,
    /// @brief Event token (`armed`, `disarmed`, `test`, or `updated`).
    pub event: String,
    /// @brief Optional OS app badge count (`1` when armed, `0` when disarmed).
    pub badge_count: Option<u32>,
    /// @brief UTC epoch seconds of the notification event.
    pub timestamp_epoch: i64,
}

impl WebPushPayload {
    /// @brief Serialize the payload into compact UTF-8 JSON bytes for RFC 8291 encryption.
    /// @return Compact JSON string.
    #[must_use]
    pub fn to_json_string(&self) -> String {
        json!({
            "title": self.title,
            "body": self.body,
            "tag": self.tag,
            "event": self.event,
            "badge_count": self.badge_count,
            "timestamp": self.timestamp_epoch,
            "url": "./",
        })
        .to_string()
    }
}

/// @brief Complete encrypted Web Push HTTP request passed to `WebPushSender`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebPushHttpRequest {
    /// @brief Destination push service endpoint URL.
    pub endpoint: String,
    /// @brief `Authorization` header value (`vapid t=<jwt>, k=<pub>`).
    pub authorization: String,
    /// @brief RFC 8291 / RFC 8188 `aes128gcm` encrypted request body.
    pub body: Vec<u8>,
    /// @brief Push message time-to-live in seconds.
    pub ttl_seconds: u32,
    /// @brief Push urgency hint (`high` for alerts to wake iOS APNs promptly).
    pub urgency: &'static str,
}

/// @brief Outcome of delivering one encrypted Web Push HTTP request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebPushSendOutcome {
    /// @brief Push service accepted the message (`HTTP 2xx`).
    Accepted,
    /// @brief Subscription expired or unknown (`HTTP 404` or `HTTP 410`) and MUST be pruned (REQ-118).
    Gone(u16),
    /// @brief Transient HTTP or transport error (non-fatal).
    Failed(String),
}

/// @brief Side-effect boundary delivering one encrypted Web Push request.
/// @details Production binds `HttpWebPushSender`; tests inject an in-memory
///          recorder or loopback fake so tests never hit external push services.
pub trait WebPushSender: Send + Sync {
    /// @brief Deliver one encrypted Web Push request.
    /// @param request Encrypted request and VAPID headers.
    /// @return Delivery outcome classifying acceptance, `404`/`410` expiry, or error.
    fn send(&self, request: &WebPushHttpRequest) -> WebPushSendOutcome;
}

/// @brief Blocking HTTPS Web Push sender backed by `ureq`.
#[derive(Debug, Clone)]
pub struct HttpWebPushSender {
    /// @brief Global request timeout.
    timeout: Duration,
    /// @brief `User-Agent` header value.
    user_agent: String,
}

impl HttpWebPushSender {
    /// @brief Build the production Web Push HTTPS sender with `WEBPUSH_TIMEOUT`.
    /// @return Configured sender.
    #[must_use]
    pub fn new() -> Self {
        Self {
            timeout: WEBPUSH_TIMEOUT,
            user_agent: format!("{PROGRAM_NAME}/{VERSION}"),
        }
    }
}

impl Default for HttpWebPushSender {
    /// @brief Build the default production Web Push sender.
    fn default() -> Self {
        Self::new()
    }
}

impl WebPushSender for HttpWebPushSender {
    /// @brief Submit one RFC 8291 `aes128gcm` message with RFC 8292 VAPID authorization.
    /// @details Never embeds secrets or endpoints into returned error strings.
    ///          Complexity: O(body length).
    /// @param request Encrypted request payload and headers.
    /// @return `Accepted`, `Gone(404|410)`, or `Failed(reason)`.
    /// @satisfies DES-131 REQ-118 REQ-119
    fn send(&self, request: &WebPushHttpRequest) -> WebPushSendOutcome {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(self.timeout))
            .http_status_as_error(false)
            .build();
        let agent = ureq::Agent::new_with_config(config);
        let response = agent
            .post(&request.endpoint)
            .header("User-Agent", &self.user_agent)
            .header("Content-Type", "application/octet-stream")
            .header("Content-Encoding", "aes128gcm")
            .header("TTL", request.ttl_seconds.to_string())
            .header("Urgency", request.urgency)
            .header("Authorization", &request.authorization)
            .send(&request.body[..]);
        match response {
            Ok(resp) => {
                let status = resp.status().as_u16();
                if (200..300).contains(&status) {
                    WebPushSendOutcome::Accepted
                } else if status == 404 || status == 410 {
                    WebPushSendOutcome::Gone(status)
                } else {
                    WebPushSendOutcome::Failed(format!("HTTP {status}"))
                }
            }
            Err(ureq::Error::Timeout(_)) => {
                WebPushSendOutcome::Failed("request timed out".to_owned())
            }
            Err(error) => WebPushSendOutcome::Failed(format!("transport error: {error}")),
        }
    }
}

/// @brief Summary of one batch Web Push dispatch across active subscriptions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebPushDispatchReport {
    /// @brief Number of subscriptions that accepted the push.
    pub sent: usize,
    /// @brief Number of expired (`404`/`410`) subscriptions pruned.
    pub pruned: usize,
    /// @brief Number of failed deliveries.
    pub failed: usize,
    /// @brief Remaining active subscription count after pruning.
    pub subscription_count: usize,
    /// @brief Last redacted error description, if any delivery failed.
    pub last_error: Option<String>,
}

/// @brief Persisted and runtime state guarded inside `WebPushManager`.
struct WebPushState {
    /// @brief Path of `webpush.json` (or `None` for ephemeral in-memory fallback).
    store_path: Option<PathBuf>,
    /// @brief Whether non-HTTPS / loopback endpoints are permitted (test-only hook).
    allow_insecure_test_endpoints: bool,
    /// @brief Base64url-encoded PKCS#8 DER of the P-256 VAPID private key.
    vapid_pkcs8_b64: String,
    /// @brief Base64url-encoded 65-byte uncompressed P-256 VAPID public key.
    vapid_public_b64: String,
    /// @brief Saved VAPID contact from proxy headers or the default fallback.
    vapid_subject: String,
    /// @brief Active push subscriptions deduplicated by endpoint.
    subscriptions: Vec<PushSubscription>,
    /// @brief Redacted telemetry: last delivery outcome label.
    last_outcome: Option<String>,
    /// @brief Redacted telemetry: UTC epoch seconds of the most recent delivery attempt.
    last_sent_epoch: Option<i64>,
    /// @brief Redacted telemetry: most recent error string (cleared on success).
    last_error: Option<String>,
}

/// @brief Thread-safe Web Push key, subscription, and delivery coordinator (DES-131, DES-132).
pub struct WebPushManager {
    /// @brief Synchronized VAPID keypair, subscription list, and redacted telemetry.
    state: Mutex<WebPushState>,
    /// @brief Explicit contact taking precedence over the stored fallback.
    configured_subject: Option<String>,
    /// @brief Injectable HTTP delivery backend.
    sender: Arc<dyn WebPushSender>,
}

impl fmt::Debug for WebPushManager {
    /// @brief Format a redacted debug representation without exposing VAPID private keys or subscriptions (REQ-119).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self
            .state
            .lock()
            .map(|state| state.subscriptions.len())
            .unwrap_or(0);
        f.debug_struct("WebPushManager")
            .field("subscription_count", &count)
            .finish()
    }
}

impl WebPushManager {
    /// @brief Resolve the canonical Web Push persistence path under a home directory (DES-132).
    /// @param home User home directory.
    /// @return `<home>/.config/eastronsdmmonitor/webpush.json`.
    #[must_use]
    pub fn default_store_path(home: &Path) -> PathBuf {
        home.join(".config")
            .join(PROGRAM_NAME)
            .join(WEBPUSH_FILE_NAME)
    }

    /// @brief Initialize a production `WebPushManager` using `$HOME/.config/eastronsdmmonitor/webpush.json`.
    /// @details Falls back to an in-memory ephemeral keypair if `$HOME` cannot be
    ///          resolved or the file cannot be read, keeping service startup
    ///          non-fatal. Complexity: O(stored subscriptions).
    /// @return Initialized `WebPushManager`.
    /// @satisfies DES-131 DES-132
    #[must_use]
    pub fn default_for_home() -> Self {
        let store_path = std::env::var_os("HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(std::env::home_dir)
            .map(|home| Self::default_store_path(&home));
        Self::new(store_path, Arc::new(HttpWebPushSender::new()), false)
    }

    /// @brief Initialize a `WebPushManager` with an explicit store path and sender (for production or tests).
    /// @details Loads an existing `webpush.json` when present and valid; otherwise
    ///          generates a fresh P-256 VAPID keypair and atomically persists it
    ///          with `0600` permissions (DES-132). Complexity: O(stored subscriptions).
    /// @param store_path Optional persistence path (`None` keeps state in memory only).
    /// @param sender Delivery backend implementing `WebPushSender`.
    /// @param allow_insecure_test_endpoints When `true`, allows `http://127.0.0.1` endpoints in isolated tests.
    /// @return Initialized manager.
    /// @satisfies DES-131 DES-132
    #[must_use]
    pub fn new(
        store_path: Option<PathBuf>,
        sender: Arc<dyn WebPushSender>,
        allow_insecure_test_endpoints: bool,
    ) -> Self {
        Self::initialize(store_path, sender, allow_insecure_test_endpoints, None, None)
            .expect("CSPRNG P-256 VAPID keypair generation")
    }

    /// @brief Build the production manager from the validated Web Push configuration.
    /// @param home User home directory for the store and optional key path.
    /// @param schema Effective configuration at startup.
    /// @return Initialized Web Push manager.
    /// @exception String If the configured key cannot be read, validated, or saved.
    /// @satisfies DES-132 REQ-119
    pub(crate) fn from_config(home: &Path, schema: &Value) -> Result<Self, String> {
        let web_push = &schema[config::WEB_PUSH.token];
        let key_file = web_push["vapid-private-key-file"]
            .as_str()
            .filter(|value| !value.is_empty())
            .map(|value| config::resolve_data_dir(home, value));
        let subject = web_push["vapid-subject"]
            .as_str()
            .filter(|value| !value.is_empty());
        Self::initialize(
            Some(Self::default_store_path(home)),
            Arc::new(HttpWebPushSender::new()),
            false,
            key_file.as_deref(),
            subject,
        )
    }

    /// @brief Load the active identity and commit any configured key replacement before serving clients.
    /// @satisfies DES-131 DES-132 REQ-119
    fn initialize(
        store_path: Option<PathBuf>,
        sender: Arc<dyn WebPushSender>,
        allow_insecure_test_endpoints: bool,
        key_file: Option<&Path>,
        subject: Option<&str>,
    ) -> Result<Self, String> {
        let imported_key = key_file.map(load_vapid_key_file).transpose()?;
        let stored = store_path
            .as_deref()
            .and_then(|path| load_store(path, allow_insecure_test_endpoints).ok());
        let (state, save_import) = match stored {
            Some(mut state) => {
                let mut save_import = false;
                if let Some((private_key, public_key)) = imported_key {
                    if state.vapid_public_b64 != public_key {
                        state.vapid_pkcs8_b64 = private_key;
                        state.vapid_public_b64 = public_key;
                        state.subscriptions.clear();
                        save_import = true;
                    }
                }
                (state, save_import)
            }
            None => {
                let (private_key, public_key) = match imported_key {
                    Some(keypair) => keypair,
                    None => generate_vapid_keypair()?,
                };
                let state = WebPushState {
                    store_path,
                    allow_insecure_test_endpoints,
                    vapid_pkcs8_b64: private_key,
                    vapid_public_b64: public_key,
                    vapid_subject: DEFAULT_VAPID_SUBJECT.to_owned(),
                    subscriptions: Vec::new(),
                    last_outcome: None,
                    last_sent_epoch: None,
                    last_error: None,
                };
                (state, key_file.is_some())
            }
        };
        if let Some(path) = &state.store_path {
            if save_import {
                save_store(path, &state)
                    .map_err(|_| "cannot persist the configured VAPID key".to_owned())?;
            } else if !path.exists() {
                let _ = save_store(path, &state);
            }
        }
        Ok(Self {
            state: Mutex::new(state),
            configured_subject: subject.map(str::to_owned),
            sender,
        })
    }

    /// @brief Return the base64url-encoded 65-byte uncompressed VAPID public key (REQ-117).
    /// @return Public key string suitable for browser `applicationServerKey`.
    #[must_use]
    pub fn public_key_b64(&self) -> String {
        self.state
            .lock()
            .map(|state| state.vapid_public_b64.clone())
            .unwrap_or_default()
    }

    /// @brief Return the current active subscription count.
    /// @return Number of stored subscriptions.
    #[must_use]
    pub fn subscription_count(&self) -> usize {
        self.state
            .lock()
            .map(|state| state.subscriptions.len())
            .unwrap_or(0)
    }

    /// @brief Validate and persist one browser Web Push subscription (REQ-117, DES-132).
    /// @details Deduplicates by `endpoint`, bounds total count to `MAX_SUBSCRIPTIONS`,
    ///          derives the VAPID `sub` claim from `forwarded_host` when valid, and
    ///          persists `webpush.json` atomically (`0600`). Complexity: O(subscriptions).
    /// @param raw_endpoint Subscription endpoint URL.
    /// @param raw_p256dh Client P-256 public key (base64url or base64).
    /// @param raw_auth Client 16-byte authentication secret (base64url or base64).
    /// @param device Optional device descriptor label.
    /// @param forwarded_host Optional `X-Forwarded-Host` / `Host` header for VAPID `sub`.
    /// @return Updated active subscription count on success.
    /// @exception String On invalid endpoint, key length, or persistence failure.
    /// @satisfies DES-132 REQ-117
    pub fn subscribe(
        &self,
        raw_endpoint: &str,
        raw_p256dh: &str,
        raw_auth: &str,
        device: &str,
        forwarded_host: Option<&str>,
    ) -> Result<usize, String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "web push state lock poisoned".to_owned())?;
        let subscription = validate_subscription(
            raw_endpoint,
            raw_p256dh,
            raw_auth,
            device,
            state.allow_insecure_test_endpoints,
        )?;
        if let Some(subject) = derive_vapid_subject(forwarded_host) {
            state.vapid_subject = subject;
        }
        state
            .subscriptions
            .retain(|existing| existing.endpoint != subscription.endpoint);
        state.subscriptions.push(subscription);
        if state.subscriptions.len() > MAX_SUBSCRIPTIONS {
            let excess = state.subscriptions.len() - MAX_SUBSCRIPTIONS;
            state.subscriptions.drain(0..excess);
        }
        if let Some(ref path) = state.store_path {
            save_store(path, &state)?;
        }
        Ok(state.subscriptions.len())
    }

    /// @brief Remove an existing push subscription matching `endpoint` (REQ-117).
    /// @details Persists the updated store atomically when a removal occurs.
    ///          Complexity: O(subscriptions).
    /// @param endpoint Subscription endpoint URL to remove.
    /// @return `(removed, remaining_count)`.
    /// @exception String On empty endpoint or persistence failure.
    /// @satisfies DES-132 REQ-117
    pub fn unsubscribe(&self, endpoint: &str) -> Result<(bool, usize), String> {
        let trimmed = endpoint.trim();
        if trimmed.is_empty() {
            return Err("missing subscription endpoint".to_owned());
        }
        let mut state = self
            .state
            .lock()
            .map_err(|_| "web push state lock poisoned".to_owned())?;
        let before = state.subscriptions.len();
        state
            .subscriptions
            .retain(|existing| existing.endpoint != trimmed);
        let removed = state.subscriptions.len() != before;
        if removed {
            if let Some(ref path) = state.store_path {
                save_store(path, &state)?;
            }
        }
        Ok((removed, state.subscriptions.len()))
    }

    /// @brief Dispatch a Web Push notification for a confirmed alert transition (REQ-118, REQ-123).
    /// @details Fires independently of Pushover configuration; no-op for `AlertTransition::None`.
    ///          Uses `alarm_active` to compute an aggregate `badge_count` across both alerting curves.
    ///          Complexity: O(subscriptions).
    /// @param transition Confirmed `Armed` or `Disarmed` transition.
    /// @param threshold_watts Configured power threshold in Watts.
    /// @param alarm_active Whether either alerting curve currently has an active alarm (`Armed`/`Disarming`).
    /// @param logger Logger receiving notices/warnings (never logging endpoints or keys, REQ-119).
    /// @return Dispatch report, or `None` when `transition` is `AlertTransition::None`.
    /// @satisfies REQ-118 REQ-119 REQ-123
    pub fn send_alert(
        &self,
        transition: AlertTransition,
        threshold_watts: u16,
        alarm_active: bool,
        logger: &SyslogLogger,
    ) -> Option<WebPushDispatchReport> {
        let payload = format_alert_payload_with_alarm_state(transition, threshold_watts, alarm_active)?;
        let report = self.dispatch_payload(&payload, "high");
        logger.debug(DebugSection::Alerting, || {
            format!(
                "web push {} dispatch: sent={} pruned={} failed={} active={}",
                payload.event,
                report.sent,
                report.pruned,
                report.failed,
                report.subscription_count
            )
        });
        if report.sent > 0 {
            logger.notice(&format!(
                "Web Push {} notification delivered to {} subscriber(s)",
                payload.event, report.sent
            ));
        } else if let Some(ref error) = report.last_error {
            logger.warning(&format!(
                "Web Push {} notification failed: {error}",
                payload.event
            ));
        }
        Some(report)
    }

    /// @brief Dispatch a Web Push notification for a confirmed prolonged-tolerance transition (REQ-118, REQ-123, REQ-158, REQ-159).
    /// @details Fires independently of Pushover configuration; no-op for `ProlongedTransition::None`.
    ///          Uses `high` urgency only on expiry alarm activation and `normal` urgency on start/recovery,
    ///          and computes `badge_count` from aggregate `alarm_active` across both alerting curves.
    ///          Complexity: O(subscriptions).
    /// @param transition Confirmed prolonged-tolerance transition.
    /// @param threshold_watts Configured prolonged-tolerance threshold in Watts.
    /// @param prolonged_minutes Configured prolonged-tolerance countdown in minutes.
    /// @param alarm_active Whether either alerting curve currently has an active alarm (`Armed`/`Disarming`).
    /// @param logger Logger receiving notices/warnings (never logging endpoints or keys, REQ-119).
    /// @return Dispatch report, or `None` when `transition` is `ProlongedTransition::None`.
    /// @satisfies REQ-118 REQ-119 REQ-123 REQ-158 REQ-159
    pub fn send_prolonged_alert(
        &self,
        transition: ProlongedTransition,
        threshold_watts: u16,
        prolonged_minutes: u16,
        alarm_active: bool,
        logger: &SyslogLogger,
    ) -> Option<WebPushDispatchReport> {
        let payload = format_prolonged_payload_with_alarm_state(
            transition,
            threshold_watts,
            prolonged_minutes,
            alarm_active,
        )?;
        let urgency = if matches!(transition, ProlongedTransition::Expired { .. }) {
            "high"
        } else {
            "normal"
        };
        let report = self.dispatch_payload(&payload, urgency);
        logger.debug(DebugSection::Alerting, || {
            format!(
                "web push {} dispatch: sent={} pruned={} failed={} active={}",
                payload.event,
                report.sent,
                report.pruned,
                report.failed,
                report.subscription_count
            )
        });
        if report.sent > 0 {
            logger.notice(&format!(
                "Web Push {} notification delivered to {} subscriber(s)",
                payload.event, report.sent
            ));
        } else if let Some(ref error) = report.last_error {
            logger.warning(&format!(
                "Web Push {} notification failed: {error}",
                payload.event
            ));
        }
        Some(report)
    }

    /// @brief Dispatch a post-restart auto-update Web Push notification to all active subscribers (PRJ-015, REQ-143).
    /// @details Fires independently of Pushover configuration with urgency `normal`,
    ///          pruning `404`/`410` expired subscriptions via `dispatch_payload` and
    ///          logging strictly redacted diagnostics on `DebugSection::Update`, notice,
    ///          and warning without exposing endpoints or cryptographic secrets (REQ-119).
    ///          Complexity: O(subscriptions x payload size).
    /// @param from_version Previous running version string before the update.
    /// @param to_version Verified running version string after restart.
    /// @param target Installed release target triple.
    /// @param restart_mode Restart mode (`systemd` or `exec`).
    /// @param logger Logger receiving debug, notice, and warning records.
    /// @return Dispatch summary report.
    /// @satisfies PRJ-015 REQ-119 REQ-143
    pub fn send_update_notification(
        &self,
        from_version: &str,
        to_version: &str,
        target: &str,
        restart_mode: &str,
        logger: &SyslogLogger,
    ) -> WebPushDispatchReport {
        let now = version_check::now_epoch();
        let payload = format_update_payload(from_version, to_version, target, restart_mode, now);
        let report = self.dispatch_payload(&payload, "normal");
        logger.debug(DebugSection::Update, || {
            format!(
                "web push {} dispatch: sent={} pruned={} failed={} active={}",
                payload.event,
                report.sent,
                report.pruned,
                report.failed,
                report.subscription_count
            )
        });
        if report.sent > 0 {
            logger.notice(&format!(
                "post-update Web Push notification delivered to {} subscriber(s)",
                report.sent
            ));
            if report.failed > 0 {
                if let Some(ref error) = report.last_error {
                    logger.warning(&format!(
                        "post-update Web Push notification partially failed ({} failed): {error}",
                        report.failed
                    ));
                }
            }
        } else if let Some(ref error) = report.last_error {
            logger.warning(&format!(
                "post-update Web Push notification failed: {error}"
            ));
        }
        report
    }

    /// @brief Broadcast the test Web Push notification to every active subscriber (REQ-117, REQ-152).
    /// @details No per-endpoint targeting exists: every registered subscription receives the
    ///          notification with urgency `high`. Complexity: O(subscriptions x payload size).
    /// @param forwarded_host Optional proxy host refreshing the VAPID `sub` claim.
    /// @return Dispatch summary report.
    /// @satisfies REQ-117 REQ-118 REQ-152
    pub fn send_test(&self, forwarded_host: Option<&str>) -> WebPushDispatchReport {
        if let Ok(mut state) = self.state.lock() {
            if let Some(subject) = derive_vapid_subject(forwarded_host) {
                if state.vapid_subject != subject {
                    state.vapid_subject = subject;
                    if let Some(ref path) = state.store_path {
                        let _ = save_store(path, &state);
                    }
                }
            }
        }
        let now = version_check::now_epoch();
        let payload = WebPushPayload {
            title: "Eastron SDM Monitor — Test Alert".to_owned(),
            body: format!(
                "Background Web Push notifications are active ({}).",
                version_check::human_timestamp(now)
            ),
            tag: "eastronsdm-test".to_owned(),
            event: "test".to_owned(),
            badge_count: None,
            timestamp_epoch: now,
        };
        self.dispatch_payload(&payload, "high")
    }

    /// @brief Encrypt and dispatch `payload` to every subscription, pruning `404`/`410` entries (REQ-118, REQ-152).
    /// @details Releases the state mutex before performing any blocking HTTP I/O so
    ///          `/api/status` and concurrent subscriptions never stall behind network calls.
    ///          Complexity: O(subscriptions x payload size).
    /// @param payload Notification payload to encrypt and transmit.
    /// @param urgency Push urgency header value (`high` or `normal`).
    /// @return Summary of sent, pruned, failed, and remaining subscriptions.
    /// @satisfies DES-131 REQ-118 REQ-119 REQ-152
    pub fn dispatch_payload(
        &self,
        payload: &WebPushPayload,
        urgency: &'static str,
    ) -> WebPushDispatchReport {
        let snapshot = {
            let Ok(state) = self.state.lock() else {
                return WebPushDispatchReport {
                    sent: 0,
                    pruned: 0,
                    failed: 1,
                    subscription_count: 0,
                    last_error: Some("web push state lock poisoned".to_owned()),
                };
            };
            let targets: Vec<PushSubscription> = state.subscriptions.clone();
            (
                state.vapid_pkcs8_b64.clone(),
                state.vapid_public_b64.clone(),
                self.configured_subject
                    .clone()
                    .unwrap_or_else(|| state.vapid_subject.clone()),
                targets,
                state.subscriptions.len(),
            )
        };
        let (pkcs8_b64, pub_b64, subject, targets, initial_count) = snapshot;
        if targets.is_empty() {
            return WebPushDispatchReport {
                sent: 0,
                pruned: 0,
                failed: 0,
                subscription_count: initial_count,
                last_error: None,
            };
        }

        let payload_json = payload.to_json_string();
        let now = version_check::now_epoch();
        let mut sent = 0_usize;
        let mut failed = 0_usize;
        let mut expired_endpoints = Vec::new();
        let mut last_error: Option<String> = None;

        for subscription in &targets {
            match build_http_request(
                subscription,
                payload_json.as_bytes(),
                &pkcs8_b64,
                &pub_b64,
                &subject,
                now,
                urgency,
            ) {
                Ok(request) => match self.sender.send(&request) {
                    WebPushSendOutcome::Accepted => {
                        sent += 1;
                    }
                    WebPushSendOutcome::Gone(_) => {
                        expired_endpoints.push(subscription.endpoint.clone());
                    }
                    WebPushSendOutcome::Failed(error) => {
                        failed += 1;
                        last_error = Some(error);
                    }
                },
                Err(error) => {
                    failed += 1;
                    last_error = Some(error);
                }
            }
        }

        let pruned = expired_endpoints.len();
        let remaining_count = if let Ok(mut state) = self.state.lock() {
            if !expired_endpoints.is_empty() {
                state
                    .subscriptions
                    .retain(|sub| !expired_endpoints.contains(&sub.endpoint));
                if let Some(ref path) = state.store_path {
                    let _ = save_store(path, &state);
                }
            }
            state.last_sent_epoch = Some(now);
            state.last_outcome = Some(if sent > 0 && failed == 0 {
                format!("delivered ({sent})")
            } else if sent > 0 {
                format!("partial ({sent} ok, {failed} failed)")
            } else if pruned > 0 && failed == 0 {
                format!("pruned ({pruned} expired)")
            } else {
                format!("failed ({failed})")
            });
            state.last_error = if failed > 0 { last_error.clone() } else { None };
            state.subscriptions.len()
        } else {
            initial_count.saturating_sub(pruned)
        };

        WebPushDispatchReport {
            sent,
            pruned,
            failed,
            subscription_count: remaining_count,
            last_error,
        }
    }

    /// @brief Reconcile redacted Web Push telemetry across multiple same-tick dispatches (REQ-109, REQ-118, REQ-119).
    /// @details Prevents a later same-tick success from silently clearing a failure recorded by an
    ///          earlier dispatch in the same alerting evaluation tick. Aggregates delivery counts
    ///          and preserves sanitized per-event error descriptions without exposing endpoints or keys.
    ///          Complexity: O(reports.len()).
    /// @param reports Slice of `(event_label, dispatch_report)` pairs executed within one tick.
    /// @satisfies REQ-109 REQ-118 REQ-119
    pub fn reconcile_batch_telemetry(&self, reports: &[(&str, &WebPushDispatchReport)]) {
        if reports.len() < 2 {
            return;
        }
        let mut total_sent = 0_usize;
        let mut total_pruned = 0_usize;
        let mut total_failed = 0_usize;
        let mut errors = Vec::new();
        for &(event, report) in reports {
            total_sent += report.sent;
            total_pruned += report.pruned;
            total_failed += report.failed;
            if report.failed > 0 {
                if let Some(ref error) = report.last_error {
                    errors.push(format!("{event}: {error}"));
                }
            }
        }
        if total_sent == 0 && total_pruned == 0 && total_failed == 0 {
            return;
        }
        if let Ok(mut state) = self.state.lock() {
            state.last_outcome = Some(if total_sent > 0 && total_failed == 0 {
                format!("delivered ({total_sent})")
            } else if total_sent > 0 {
                format!("partial ({total_sent} ok, {total_failed} failed)")
            } else if total_pruned > 0 && total_failed == 0 {
                format!("pruned ({total_pruned} expired)")
            } else {
                format!("failed ({total_failed})")
            });
            state.last_error = if errors.is_empty() {
                None
            } else {
                Some(errors.join("; "))
            };
        }
    }

    /// @brief Build the strictly redacted `application.alerting.web_push` JSON status object (REQ-109, REQ-119).
    /// @details Exposes only `enabled`, `subscription_count`, `last_outcome`, `last_sent_at`,
    ///          and `last_error`; NEVER emits VAPID private keys, subscription endpoints,
    ///          `p256dh` keys, or `auth` secrets. Complexity: O(1).
    /// @return Redacted JSON value.
    /// @satisfies REQ-109 REQ-119
    #[must_use]
    pub fn status_json(&self) -> Value {
        let Ok(state) = self.state.lock() else {
            return json!({
                "enabled": false,
                "subscription_count": 0,
                "last_outcome": null,
                "last_sent_at": null,
                "last_error": "state lock poisoned",
            });
        };
        json!({
            "enabled": true,
            "subscription_count": state.subscriptions.len(),
            "last_outcome": state.last_outcome,
            "last_sent_at": state.last_sent_epoch.map(version_check::human_timestamp),
            "last_error": state.last_error,
        })
    }
}

/// @brief Format a Web Push payload from a confirmed rapid-trip `AlertTransition` (REQ-118, REQ-160).
/// @param transition Confirmed `Armed` or `Disarmed` rapid-trip transition.
/// @param threshold_watts Configured rapid-trip threshold in Watts.
/// @return Payload ready for encryption, or `None` for `AlertTransition::None`.
/// @satisfies REQ-118 REQ-160
#[must_use]
pub fn format_alert_payload(
    transition: AlertTransition,
    threshold_watts: u16,
) -> Option<WebPushPayload> {
    format_alert_payload_with_alarm_state(
        transition,
        threshold_watts,
        matches!(transition, AlertTransition::Armed { .. }),
    )
}

/// @brief Format a rapid-trip Web Push payload with aggregate dual-curve `badge_count` (REQ-118, REQ-123, REQ-160).
/// @details Preserves `badge_count: Some(1)` on `Disarmed` whenever `alarm_active` is `true`
///          (i.e. the prolonged-tolerance curve still has an active alarm). Complexity: O(1).
/// @param transition Confirmed `Armed` or `Disarmed` rapid-trip transition.
/// @param threshold_watts Configured rapid-trip threshold in Watts.
/// @param alarm_active Whether either alerting curve currently has an active alarm (`Armed`/`Disarming`).
/// @return Payload ready for encryption, or `None` for `AlertTransition::None`.
/// @satisfies REQ-118 REQ-123 REQ-160
#[must_use]
pub fn format_alert_payload_with_alarm_state(
    transition: AlertTransition,
    threshold_watts: u16,
    alarm_active: bool,
) -> Option<WebPushPayload> {
    match transition {
        AlertTransition::None => None,
        AlertTransition::Armed {
            power_watts,
            at_epoch,
        } => Some(WebPushPayload {
            title: "Rapid-Trip Alarm ARMED".to_owned(),
            body: format!(
                "Rapid-trip curve: load {power_watts:.0} W exceeded threshold {threshold_watts} W at {}.",
                version_check::human_timestamp(at_epoch)
            ),
            tag: "eastronsdm-alert".to_owned(),
            event: "armed".to_owned(),
            badge_count: Some(1),
            timestamp_epoch: at_epoch,
        }),
        AlertTransition::Disarmed {
            power_watts,
            at_epoch,
            duration_seconds,
        } => Some(WebPushPayload {
            title: "Rapid-Trip Alarm Recovered".to_owned(),
            body: format!(
                "Rapid-trip curve: load {power_watts:.0} W back below {threshold_watts} W after {duration_seconds} s."
            ),
            tag: "eastronsdm-alert".to_owned(),
            event: "disarmed".to_owned(),
            badge_count: Some(u32::from(alarm_active)),
            timestamp_epoch: at_epoch,
        }),
    }
}

/// @brief Format a Web Push payload from a confirmed `ProlongedTransition` (REQ-118, REQ-158 to REQ-160).
/// @param transition Confirmed prolonged-tolerance transition.
/// @param threshold_watts Configured prolonged-tolerance threshold in Watts.
/// @param prolonged_minutes Configured prolonged-tolerance countdown in minutes.
/// @return Payload ready for encryption, or `None` for `ProlongedTransition::None`.
/// @satisfies REQ-118 REQ-158 REQ-159 REQ-160
#[must_use]
pub fn format_prolonged_payload(
    transition: ProlongedTransition,
    threshold_watts: u16,
    prolonged_minutes: u16,
) -> Option<WebPushPayload> {
    format_prolonged_payload_with_alarm_state(
        transition,
        threshold_watts,
        prolonged_minutes,
        matches!(transition, ProlongedTransition::Expired { .. }),
    )
}

/// @brief Format a prolonged-tolerance Web Push payload with aggregate dual-curve `badge_count` (REQ-118, REQ-123, REQ-158 to REQ-160).
/// @details Preserves `badge_count: Some(1)` whenever `alarm_active` is `true` so recovery or start
///          events on the prolonged curve never clear an active rapid-trip alarm badge. Complexity: O(1).
/// @param transition Confirmed prolonged-tolerance transition.
/// @param threshold_watts Configured prolonged-tolerance threshold in Watts.
/// @param prolonged_minutes Configured prolonged-tolerance countdown in minutes.
/// @param alarm_active Whether either alerting curve currently has an active alarm (`Armed`/`Disarming`).
/// @return Payload ready for encryption, or `None` for `ProlongedTransition::None`.
/// @satisfies REQ-118 REQ-123 REQ-158 REQ-159 REQ-160
#[must_use]
pub fn format_prolonged_payload_with_alarm_state(
    transition: ProlongedTransition,
    threshold_watts: u16,
    prolonged_minutes: u16,
    alarm_active: bool,
) -> Option<WebPushPayload> {
    match transition {
        ProlongedTransition::None => None,
        ProlongedTransition::Started {
            power_watts,
            at_epoch,
        } => Some(WebPushPayload {
            title: "Prolonged Tolerance Started".to_owned(),
            body: format!(
                "Prolonged-tolerance curve: load {power_watts:.0} W >= {threshold_watts} W at {}. Countdown: {prolonged_minutes} min (no physical alarm).",
                version_check::human_timestamp(at_epoch)
            ),
            tag: "eastronsdm-prolonged".to_owned(),
            event: "prolonged_started".to_owned(),
            badge_count: if alarm_active { Some(1) } else { None },
            timestamp_epoch: at_epoch,
        }),
        ProlongedTransition::Expired {
            power_watts,
            at_epoch,
            elapsed_seconds,
        } => Some(WebPushPayload {
            title: "Prolonged Tolerance Alarm ARMED".to_owned(),
            body: format!(
                "Prolonged-tolerance curve expired after {} min (countdown {prolonged_minutes} min): load {power_watts:.0} W >= {threshold_watts} W. Physical alarm activated.",
                elapsed_seconds / 60
            ),
            tag: "eastronsdm-prolonged".to_owned(),
            event: "prolonged_expired".to_owned(),
            badge_count: Some(1),
            timestamp_epoch: at_epoch,
        }),
        ProlongedTransition::RecoveredFromCounting {
            power_watts,
            at_epoch,
            duration_seconds,
        } => Some(WebPushPayload {
            title: "Prolonged Tolerance Recovered".to_owned(),
            body: format!(
                "Prolonged-tolerance curve recovered (unlimited-time zone): load {power_watts:.0} W < {threshold_watts} W after {duration_seconds} s."
            ),
            tag: "eastronsdm-prolonged".to_owned(),
            event: "prolonged_recovered".to_owned(),
            badge_count: Some(u32::from(alarm_active)),
            timestamp_epoch: at_epoch,
        }),
        ProlongedTransition::Disarmed {
            power_watts,
            at_epoch,
            armed_duration_seconds,
            total_duration_seconds,
        } => Some(WebPushPayload {
            title: "Prolonged Tolerance Alarm Recovered".to_owned(),
            body: format!(
                "Prolonged-tolerance curve recovered (unlimited-time zone): load {power_watts:.0} W < {threshold_watts} W (alarm {armed_duration_seconds} s, total {total_duration_seconds} s)."
            ),
            tag: "eastronsdm-prolonged".to_owned(),
            event: "prolonged_disarmed".to_owned(),
            badge_count: Some(u32::from(alarm_active)),
            timestamp_epoch: at_epoch,
        }),
    }
}

/// @brief Format a Web Push payload confirming a completed service self-update (PRJ-015, REQ-143).
/// @details Builds a structured notification with tag `eastronsdm-update`, event `updated`,
///          and `badge_count: None` so OS alert badges remain unaffected. Complexity: O(1).
/// @param from_version Previous running version string before the update.
/// @param to_version Verified new running version string after restart.
/// @param target Installed release target triple.
/// @param restart_mode Restart mode recorded in `pending_update.json` (`systemd` or `exec`).
/// @param at_epoch UTC epoch seconds of the notification event.
/// @return Payload ready for RFC 8291 encryption and delivery.
/// @satisfies PRJ-015 REQ-143
#[must_use]
pub fn format_update_payload(
    from_version: &str,
    to_version: &str,
    target: &str,
    restart_mode: &str,
    at_epoch: i64,
) -> WebPushPayload {
    WebPushPayload {
        title: format!("{PROGRAM_NAME} Updated"),
        body: format!(
            "Updated from v{from_version} to v{to_version} ({target}, restart: {restart_mode})."
        ),
        tag: "eastronsdm-update".to_owned(),
        event: "updated".to_owned(),
        badge_count: None,
        timestamp_epoch: at_epoch,
    }
}

/// @brief Generate a fresh NIST P-256 VAPID keypair in safe Rust (DES-131).
/// @return `(pkcs8_der_b64url, uncompressed_public_key_65b_b64url)`.
/// @exception String On CSPRNG or keypair failure.
/// @satisfies DES-131
pub fn generate_vapid_keypair() -> Result<(String, String), String> {
    let rng = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng)
        .map_err(|_| "failed to generate P-256 VAPID keypair".to_owned())?;
    vapid_keypair_from_der(pkcs8.as_ref())
}

/// @brief Read and validate a configured, unencrypted P-256 PKCS#8 DER file.
/// @satisfies DES-132 REQ-119
fn load_vapid_key_file(path: &Path) -> Result<(String, String), String> {
    if !fs::metadata(path).is_ok_and(|metadata| metadata.is_file()) {
        return Err("the configured VAPID private key path must refer to a regular file".to_owned());
    }
    let mut der = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(MAX_VAPID_KEY_FILE_BYTES + 1).read_to_end(&mut der))
        .map_err(|_| "cannot read the configured VAPID private key file".to_owned())?;
    if der.len() as u64 > MAX_VAPID_KEY_FILE_BYTES {
        return Err("the configured VAPID private key file is too large".to_owned());
    }
    vapid_keypair_from_der(&der)
}

/// @brief Encode a P-256 PKCS#8 private key and its verified public key for persistence.
/// @satisfies DES-131 DES-132
fn vapid_keypair_from_der(pkcs8: &[u8]) -> Result<(String, String), String> {
    let keypair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8, &SystemRandom::new())
        .map_err(|_| "invalid P-256 VAPID private key (expected unencrypted PKCS#8 DER)".to_owned())?;
    let public_bytes = keypair.public_key().as_ref();
    if public_bytes.len() != P256_UNCOMPRESSED_LEN || public_bytes[0] != 0x04 {
        return Err("unexpected P-256 public key encoding".to_owned());
    }
    Ok((
        URL_SAFE_NO_PAD.encode(pkcs8),
        URL_SAFE_NO_PAD.encode(public_bytes),
    ))
}

/// @brief Sign an RFC 8292 VAPID ES256 JWT token for one push endpoint audience (DES-131).
/// @details Uses `ECDSA_P256_SHA256_FIXED_SIGNING` producing the exact 64-byte
///          IEEE P1363 `(r || s)` signature mandated by JWS ES256. Complexity: O(1).
/// @param audience Origin of the push endpoint (`scheme://host[:port]`).
/// @param subject VAPID contact URI (`https://...` or `mailto:...`).
/// @param now_epoch Current UTC epoch seconds.
/// @param pkcs8_b64 Base64url-encoded PKCS#8 VAPID private key.
/// @return Compact JWS `<header>.<claims>.<signature>`.
/// @exception String On key decoding or signing failure.
/// @satisfies DES-131
pub fn sign_vapid_jwt(
    audience: &str,
    subject: &str,
    now_epoch: i64,
    pkcs8_b64: &str,
) -> Result<String, String> {
    let rng = SystemRandom::new();
    let pkcs8 = decode_base64_any(pkcs8_b64).map_err(|_| "invalid VAPID private key".to_owned())?;
    let keypair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &pkcs8, &rng)
        .map_err(|_| "invalid VAPID PKCS#8 keypair".to_owned())?;
    let header_b64 = URL_SAFE_NO_PAD.encode(br#"{"typ":"JWT","alg":"ES256"}"#);
    let claims = json!({
        "aud": audience,
        "exp": now_epoch + VAPID_EXPIRY_SECONDS,
        "sub": subject,
    })
    .to_string();
    let claims_b64 = URL_SAFE_NO_PAD.encode(claims.as_bytes());
    let signing_input = format!("{header_b64}.{claims_b64}");
    let signature = keypair
        .sign(&rng, signing_input.as_bytes())
        .map_err(|_| "VAPID ES256 signing failed".to_owned())?;
    let sig_b64 = URL_SAFE_NO_PAD.encode(signature.as_ref());
    Ok(format!("{signing_input}.{sig_b64}"))
}

/// @brief Encrypt a UTF-8 Web Push payload according to RFC 8291 (`aes128gcm`) and RFC 8188 (DES-131).
/// @details Performs ephemeral P-256 ECDH with the client's `p256dh` public key,
///          derives `IKM` via HKDF-SHA256 with `auth_secret` and
///          `"WebPush: info\0" || ua_public || as_public`, derives the 16-byte
///          AES-128-GCM CEK and 12-byte nonce with a 16-byte random salt, pads
///          the plaintext with the RFC 8188 final-record delimiter `0x02`, seals
///          with AES-128-GCM, and prepends the 86-byte `aes128gcm` header
///          (`salt || rs || 65 || as_public`). Complexity: O(plaintext length).
/// @param plaintext Unencrypted payload bytes.
/// @param ua_public 65-byte uncompressed client P-256 public key (`0x04 || X || Y`).
/// @param auth_secret 16-byte client authentication secret.
/// @return Complete `aes128gcm` HTTP entity body.
/// @exception String On invalid key lengths, ECDH failure, or AEAD failure.
/// @satisfies DES-131
pub fn encrypt_aes128gcm(
    plaintext: &[u8],
    ua_public: &[u8],
    auth_secret: &[u8],
) -> Result<Vec<u8>, String> {
    if ua_public.len() != P256_UNCOMPRESSED_LEN || ua_public[0] != 0x04 {
        return Err("invalid client p256dh public key".to_owned());
    }
    if auth_secret.len() != AUTH_SECRET_LEN {
        return Err("invalid client auth secret length".to_owned());
    }
    let rng = SystemRandom::new();
    let mut salt = [0_u8; 16];
    rng.fill(&mut salt)
        .map_err(|_| "CSPRNG salt generation failed".to_owned())?;
    let as_private = EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng)
        .map_err(|_| "ephemeral P-256 key generation failed".to_owned())?;
    let as_public_key = as_private
        .compute_public_key()
        .map_err(|_| "ephemeral P-256 public key computation failed".to_owned())?;
    let as_public = as_public_key.as_ref();
    if as_public.len() != P256_UNCOMPRESSED_LEN {
        return Err("unexpected ephemeral public key length".to_owned());
    }

    let peer_key = UnparsedPublicKey::new(&agreement::ECDH_P256, ua_public);
    let ecdh_secret = agreement::agree_ephemeral(as_private, &peer_key, |shared| shared.to_vec())
        .map_err(|_| "ECDH P-256 key agreement failed".to_owned())?;

    // RFC 8291 §3.3: IKM = HKDF-Expand(HKDF-Extract(auth_secret, ecdh_secret), key_info, 32)
    let prk_key = hkdf::Salt::new(hkdf::HKDF_SHA256, auth_secret).extract(&ecdh_secret);
    let mut key_info = Vec::with_capacity(14 + P256_UNCOMPRESSED_LEN * 2);
    key_info.extend_from_slice(b"WebPush: info\0");
    key_info.extend_from_slice(ua_public);
    key_info.extend_from_slice(as_public);
    let mut ikm = [0_u8; 32];
    prk_key
        .expand(&[&key_info], FixedHkdfLen(ikm.len()))
        .map_err(|_| "HKDF IKM expand failed".to_owned())?
        .fill(&mut ikm)
        .map_err(|_| "HKDF IKM fill failed".to_owned())?;

    // RFC 8291 §3.4 / RFC 8188 §2.2-2.3: CEK (16 bytes) and Nonce (12 bytes)
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, &salt).extract(&ikm);
    let mut cek = [0_u8; 16];
    prk.expand(&[b"Content-Encoding: aes128gcm\0"], FixedHkdfLen(cek.len()))
        .map_err(|_| "HKDF CEK expand failed".to_owned())?
        .fill(&mut cek)
        .map_err(|_| "HKDF CEK fill failed".to_owned())?;
    let mut nonce_bytes = [0_u8; 12];
    prk.expand(&[b"Content-Encoding: nonce\0"], FixedHkdfLen(nonce_bytes.len()))
        .map_err(|_| "HKDF nonce expand failed".to_owned())?
        .fill(&mut nonce_bytes)
        .map_err(|_| "HKDF nonce fill failed".to_owned())?;

    // RFC 8188 §2: plaintext || 0x02 delimiter + 16-byte GCM authentication tag
    let mut record = Vec::with_capacity(plaintext.len() + 1 + aead::AES_128_GCM.tag_len());
    record.extend_from_slice(plaintext);
    record.push(0x02);
    let unbound =
        UnboundKey::new(&aead::AES_128_GCM, &cek).map_err(|_| "AES-128-GCM key error".to_owned())?;
    let key = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    key.seal_in_place_append_tag(nonce, Aad::empty(), &mut record)
        .map_err(|_| "AES-128-GCM encryption failed".to_owned())?;

    let record_size = (record.len() as u32).max(AES128GCM_MIN_RECORD_SIZE);
    let mut body = Vec::with_capacity(16 + 4 + 1 + P256_UNCOMPRESSED_LEN + record.len());
    body.extend_from_slice(&salt);
    body.extend_from_slice(&record_size.to_be_bytes());
    body.push(P256_UNCOMPRESSED_LEN as u8);
    body.extend_from_slice(as_public);
    body.extend_from_slice(&record);
    Ok(body)
}

/// @brief Build a ready-to-send encrypted `WebPushHttpRequest` for one subscription.
/// @param subscription Validated client subscription.
/// @param plaintext UTF-8 JSON payload bytes.
/// @param pkcs8_b64 Base64url PKCS#8 VAPID private key.
/// @param public_b64 Base64url 65-byte VAPID public key.
/// @param subject VAPID `sub` contact URI.
/// @param now_epoch Current UTC epoch seconds.
/// @param urgency Push urgency header value.
/// @return Complete encrypted HTTP request.
/// @exception String On origin parsing, key decoding, signing, or encryption failure.
fn build_http_request(
    subscription: &PushSubscription,
    plaintext: &[u8],
    pkcs8_b64: &str,
    public_b64: &str,
    subject: &str,
    now_epoch: i64,
    urgency: &'static str,
) -> Result<WebPushHttpRequest, String> {
    let audience = extract_origin(&subscription.endpoint)?;
    let jwt = sign_vapid_jwt(&audience, subject, now_epoch, pkcs8_b64)?;
    let ua_public = decode_base64_any(&subscription.p256dh)
        .map_err(|_| "invalid stored p256dh key".to_owned())?;
    let auth_secret = decode_base64_any(&subscription.auth)
        .map_err(|_| "invalid stored auth secret".to_owned())?;
    let body = encrypt_aes128gcm(plaintext, &ua_public, &auth_secret)?;
    Ok(WebPushHttpRequest {
        endpoint: subscription.endpoint.clone(),
        authorization: format!("vapid t={jwt}, k={public_b64}"),
        body,
        ttl_seconds: WEBPUSH_TTL_SECONDS,
        urgency,
    })
}

/// @brief Validate and normalize a client subscription submission (REQ-117).
/// @param raw_endpoint Push service URL.
/// @param raw_p256dh Client P-256 public key string.
/// @param raw_auth Client auth secret string.
/// @param device Optional device label.
/// @param allow_insecure_test_endpoints Whether loopback/HTTP endpoints are allowed for tests.
/// @return Normalized `PushSubscription`.
/// @exception String On any validation failure.
/// @satisfies REQ-117
pub fn validate_subscription(
    raw_endpoint: &str,
    raw_p256dh: &str,
    raw_auth: &str,
    device: &str,
    allow_insecure_test_endpoints: bool,
) -> Result<PushSubscription, String> {
    let endpoint = raw_endpoint.trim();
    if endpoint.is_empty() || endpoint.len() > MAX_ENDPOINT_LEN {
        return Err("invalid subscription endpoint length".to_owned());
    }
    if endpoint.chars().any(char::is_control) || endpoint.contains(' ') {
        return Err("subscription endpoint contains invalid characters".to_owned());
    }
    let (scheme, rest) = endpoint
        .split_once("://")
        .ok_or_else(|| "subscription endpoint must include scheme".to_owned())?;
    let is_https = scheme.eq_ignore_ascii_case("https");
    let is_http = scheme.eq_ignore_ascii_case("http");
    if !is_https && !(allow_insecure_test_endpoints && is_http) {
        return Err("subscription endpoint must use HTTPS".to_owned());
    }
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err("subscription endpoint has invalid authority".to_owned());
    }
    let host = extract_host_from_authority(authority)?;
    if !allow_insecure_test_endpoints && is_private_or_loopback_host(host) {
        return Err("subscription endpoint host is not permitted".to_owned());
    }

    let p256dh_bytes =
        decode_base64_any(raw_p256dh.trim()).map_err(|_| "invalid p256dh encoding".to_owned())?;
    if p256dh_bytes.len() != P256_UNCOMPRESSED_LEN || p256dh_bytes[0] != 0x04 {
        return Err("p256dh must be a 65-byte uncompressed P-256 public key".to_owned());
    }
    let auth_bytes =
        decode_base64_any(raw_auth.trim()).map_err(|_| "invalid auth encoding".to_owned())?;
    if auth_bytes.len() != AUTH_SECRET_LEN {
        return Err("auth secret must be 16 bytes".to_owned());
    }

    let clean_device: String = device
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    Ok(PushSubscription {
        endpoint: endpoint.to_owned(),
        p256dh: URL_SAFE_NO_PAD.encode(&p256dh_bytes),
        auth: URL_SAFE_NO_PAD.encode(&auth_bytes),
        device: clean_device,
        created_at: version_check::now_epoch(),
    })
}

/// @brief Extract the `scheme://authority` origin of a push endpoint for the VAPID `aud` claim.
/// @param endpoint Validated push URL.
/// @return Origin string without path or query.
/// @exception String When the URL lacks a scheme or host.
pub fn extract_origin(endpoint: &str) -> Result<String, String> {
    let (scheme, rest) = endpoint
        .split_once("://")
        .ok_or_else(|| "invalid endpoint URL".to_owned())?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return Err("missing endpoint host".to_owned());
    }
    Ok(format!("{}://{}", scheme.to_ascii_lowercase(), authority))
}

/// @brief Derive a valid `https://<host>` VAPID `sub` claim from proxy headers when public.
/// @param raw_host Candidate `X-Forwarded-Host` or `Host` header.
/// @return `Some("https://<host>")` for a valid non-local hostname, else `None`.
#[must_use]
pub fn derive_vapid_subject(raw_host: Option<&str>) -> Option<String> {
    let authority = raw_host?.trim();
    if authority.is_empty() || authority.len() > 255 || authority.contains(['/', ' ', '@']) {
        return None;
    }
    let host = extract_host_from_authority(authority).ok()?;
    if is_private_or_loopback_host(host) || !host.contains('.') {
        return None;
    }
    Some(format!("https://{host}"))
}

/// @brief Extract the bare host (without optional `:port` or IPv6 brackets) from an authority string.
/// @param authority Authority slice `host[:port]` or `[ipv6][:port]`.
/// @return Lowercase host slice.
/// @exception String On malformed brackets or empty host.
fn extract_host_from_authority(authority: &str) -> Result<&str, String> {
    if let Some(rest) = authority.strip_prefix('[') {
        let (host, _) = rest
            .split_once(']')
            .ok_or_else(|| "malformed IPv6 host".to_owned())?;
        if host.is_empty() {
            return Err("empty IPv6 host".to_owned());
        }
        return Ok(host);
    }
    let host = authority.split(':').next().unwrap_or("");
    if host.is_empty() {
        return Err("empty host".to_owned());
    }
    Ok(host)
}

/// @brief Report whether `host` targets loopback, link-local, or private network space.
/// @param host Bare hostname or IP literal.
/// @return `true` when `host` must be rejected for production Web Push endpoints.
fn is_private_or_loopback_host(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    if lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
    {
        return true;
    }
    if let Ok(ip) = lower.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => {
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_broadcast()
                    || v4.is_multicast()
            }
            IpAddr::V6(v6) => {
                let seg0 = v6.segments()[0];
                v6.is_loopback()
                    || v6.is_unspecified()
                    || v6.is_multicast()
                    || (seg0 & 0xfe00) == 0xfc00
                    || (seg0 & 0xffc0) == 0xfe80
            }
        };
    }
    false
}

/// @brief Decode base64url (padded or unpadded) or standard base64 bytes.
/// @param input Encoded string.
/// @return Decoded raw bytes.
/// @exception base64::DecodeError When none of the base64 alphabets match.
fn decode_base64_any(input: &str) -> Result<Vec<u8>, base64::DecodeError> {
    URL_SAFE_NO_PAD
        .decode(input)
        .or_else(|_| URL_SAFE.decode(input))
        .or_else(|_| STANDARD.decode(input))
}

/// @brief Load persisted VAPID keys and subscriptions from `path`.
/// @param path Path to `webpush.json`.
/// @param allow_insecure_test_endpoints Validation flag for test mode.
/// @return Loaded `WebPushState`.
/// @exception String On read, parse, or key validation failure.
fn load_store(path: &Path, allow_insecure_test_endpoints: bool) -> Result<WebPushState, String> {
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let value: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let pkcs8_b64 = value["vapid"]["private_key_pkcs8"]
        .as_str()
        .ok_or_else(|| "missing vapid private key".to_owned())?
        .to_owned();
    let public_b64 = value["vapid"]["public_key"]
        .as_str()
        .ok_or_else(|| "missing vapid public key".to_owned())?
        .to_owned();
    let subject = value["vapid"]["subject"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_VAPID_SUBJECT)
        .to_owned();
    let pkcs8_bytes =
        decode_base64_any(&pkcs8_b64).map_err(|_| "corrupt vapid private key".to_owned())?;
    let (pkcs8_b64, verified_public_b64) = vapid_keypair_from_der(&pkcs8_bytes)?;
    if decode_base64_any(&public_b64).ok().map(|bytes| URL_SAFE_NO_PAD.encode(bytes))
        != Some(verified_public_b64.clone())
    {
        return Err("stored VAPID keys do not match".to_owned());
    }

    let mut subscriptions = Vec::new();
    if let Some(array) = value["subscriptions"].as_array() {
        for item in array {
            let Some(endpoint) = item["endpoint"].as_str() else {
                continue;
            };
            let Some(p256dh) = item["p256dh"].as_str() else {
                continue;
            };
            let Some(auth) = item["auth"].as_str() else {
                continue;
            };
            let device = item["device"].as_str().unwrap_or("");
            if let Ok(mut sub) = validate_subscription(
                endpoint,
                p256dh,
                auth,
                device,
                allow_insecure_test_endpoints,
            ) {
                if let Some(created_at) = item["created_at"].as_i64() {
                    sub.created_at = created_at;
                }
                subscriptions.push(sub);
            }
        }
    }
    Ok(WebPushState {
        store_path: Some(path.to_path_buf()),
        allow_insecure_test_endpoints,
        vapid_pkcs8_b64: pkcs8_b64,
        vapid_public_b64: verified_public_b64,
        vapid_subject: subject,
        subscriptions,
        last_outcome: None,
        last_sent_epoch: None,
        last_error: None,
    })
}

/// @brief Atomically persist VAPID keys and subscriptions with `0600` permissions (DES-132).
/// @details Creates parent directories if needed, writes a sibling temporary file
///          with mode `0600`, fsyncs it, and renames it atomically over `path`.
///          Complexity: O(store size).
/// @param path Target `webpush.json` path.
/// @param state State to serialize.
/// @return `Ok(())` once atomically committed.
/// @exception String On filesystem failure.
/// @satisfies DES-132
fn save_store(path: &Path, state: &WebPushState) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("create config dir: {error}"))?;
    }
    let subscriptions_json: Vec<Value> = state
        .subscriptions
        .iter()
        .map(|sub| {
            json!({
                "endpoint": sub.endpoint,
                "p256dh": sub.p256dh,
                "auth": sub.auth,
                "device": sub.device,
                "created_at": sub.created_at,
            })
        })
        .collect();
    let doc = json!({
        "version": 1,
        "vapid": {
            "private_key_pkcs8": state.vapid_pkcs8_b64,
            "public_key": state.vapid_public_b64,
            "subject": state.vapid_subject,
        },
        "subscriptions": subscriptions_json,
    });
    let payload = serde_json::to_string_pretty(&doc).map_err(|error| error.to_string())?;
    let tmp_path = path.with_extension("json.tmp");
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options
        .open(&tmp_path)
        .map_err(|error| format!("open temporary webpush store: {error}"))?;
    file.write_all(payload.as_bytes())
        .and_then(|()| file.write_all(b"\n"))
        .and_then(|()| file.sync_all())
        .map_err(|error| format!("write temporary webpush store: {error}"))?;
    drop(file);
    fs::rename(&tmp_path, path).map_err(|error| format!("rename webpush store: {error}"))?;
    Ok(())
}
