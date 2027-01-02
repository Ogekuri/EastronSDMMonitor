//! @file alerting.rs
//! @brief `alerting` registry slot: rapid-trip and prolonged-tolerance FSMs and `Alerting` service runner.
//! @details Monitors the combined total active power published by
//!          `data-capture-monitoring` on `ServiceBoard` at the configured
//!          `alerting:check-seconds` interval (default `15` s, REQ-099) against
//!          both the rapid-trip curve (`alerting:threshold-watts`, default `3600` W,
//!          10% below the `4000` W limit, REQ-100; `alerting:hysteresis-seconds`,
//!          default `60` s, REQ-101) and the prolonged-tolerance curve
//!          (`alerting:prolonged-threshold-watts`, default `3267` W, 1% below
//!          `3300` W; `alerting:prolonged-minutes`, default `144` min, 20% below
//!          `180` min; `alerting:prolonged-hysteresis-seconds`, default `60` s,
//!          REQ-156 to REQ-159). On rapid-trip activation/recovery and
//!          prolonged-tolerance start/expiry/recovery, sends curve-specific
//!          Pushover and Web Push notifications (REQ-103 to REQ-105, REQ-118,
//!          REQ-158 to REQ-160). Energizes the RS-485 physical alarm coil (`0x05`)
//!          while rapid-trip or expired prolonged-tolerance alarm is active,
//!          never solely during prolonged counting (REQ-089, REQ-106 to REQ-108).
//!          Publishes live rapid-trip and prolonged-tolerance telemetry onto
//!          `ServiceBoard::alerting` for `/api/status` and the web UI (REQ-109,
//!          REQ-110), and publishes both phases for auto-update deferral (REQ-141).
//!          Complexity: O(1) per evaluation tick.
//! @satisfies DES-113 DES-114 DES-127 DES-137 REQ-089 REQ-099 REQ-100 REQ-101 REQ-102 REQ-103 REQ-104 REQ-105 REQ-106 REQ-107 REQ-108 REQ-109 REQ-110 REQ-112 REQ-118 REQ-119 REQ-141 REQ-156 REQ-157 REQ-158 REQ-159 REQ-160

use std::net::SocketAddr;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use super::bus::ModbusBus;
use super::pushover::{HttpPushoverSender, PushoverMessage, PushoverSender};
use super::supervisor::{Service, ServiceContext, ServiceError, SlotId, StopToken};
use super::syslog::{DebugSection, SyslogLogger};
use super::web_push::WebPushDispatchReport;
use crate::eastronsdmmonitor::{config, version_check};

/// @brief Scheduler sleep tick observing the stop token at least ten times per second (DES-114).
pub const TICK: Duration = Duration::from_millis(100);

/// @brief Board projection refresh cadence keeping live hysteresis countdowns fresh in the UI.
const DISPLAY_REFRESH: Duration = Duration::from_secs(1);

/// @brief Maximum bounded attempts to de-energize the physical alarm relay (REQ-108).
const DEACTIVATE_RETRIES: u32 = 3;

/// @brief Delay between bounded physical alarm deactivation retries.
const DEACTIVATE_RETRY_DELAY: Duration = Duration::from_millis(250);

/// @brief Four states of the power-threshold alerting finite state machine (REQ-102).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertPhase {
    /// @brief Combined power is below threshold and alarm is inactive.
    Normal,
    /// @brief Combined power meets or exceeds threshold; waiting for hysteresis confirmation.
    Arming,
    /// @brief Alarm confirmed active; physical alarm energized.
    Armed,
    /// @brief Combined power dropped below threshold while armed; waiting for recovery hysteresis.
    Disarming,
}

impl AlertPhase {
    /// @brief Canonical lowercase state label exposed in `/api/status` (REQ-102, REQ-109).
    /// @return One of `"normal"`, `"arming"`, `"armed"`, `"disarming"`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            AlertPhase::Normal => "normal",
            AlertPhase::Arming => "arming",
            AlertPhase::Armed => "armed",
            AlertPhase::Disarming => "disarming",
        }
    }

    /// @brief Report whether the alarm is currently active (`Armed` or `Disarming`).
    /// @return `true` while the physical alarm must stay energized (REQ-107).
    #[must_use]
    pub const fn is_alarm_active(self) -> bool {
        matches!(self, AlertPhase::Armed | AlertPhase::Disarming)
    }
}

/// @brief Confirmed alarm edge emitted by `AlertStateMachine::evaluate`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AlertTransition {
    /// @brief No confirmed alarm activation or recovery occurred on this evaluation.
    None,
    /// @brief Alarm confirmed active after holding above threshold for the hysteresis window.
    Armed {
        /// @brief Combined active power in Watts at confirmation.
        power_watts: f64,
        /// @brief UTC epoch seconds of confirmation.
        at_epoch: i64,
    },
    /// @brief Alarm confirmed recovered after holding below threshold for the hysteresis window.
    Disarmed {
        /// @brief Combined active power in Watts at recovery.
        power_watts: f64,
        /// @brief UTC epoch seconds of recovery.
        at_epoch: i64,
        /// @brief Total elapsed seconds since the alarm was armed.
        duration_seconds: u64,
    },
}

/// @brief Deterministic four-state hysteresis state machine for power alerting (REQ-099 to REQ-102).
/// @details Pure logic driven by explicit epoch timestamps so unit tests exercise
///          all transitions deterministically without real clocks or threads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertStateMachine {
    /// @brief Current FSM state.
    phase: AlertPhase,
    /// @brief Start epoch of the active intermediate hysteresis countdown (`Arming` or `Disarming`).
    pending_since: Option<i64>,
    /// @brief Confirmation epoch of the active alarm (`Armed` or `Disarming`).
    armed_since: Option<i64>,
    /// @brief Epoch of the most recent state change.
    last_transition_epoch: Option<i64>,
}

impl Default for AlertStateMachine {
    /// @brief Initialize in `AlertPhase::Normal` with no active timers.
    /// @return Fresh state machine.
    fn default() -> Self {
        Self::new()
    }
}

impl AlertStateMachine {
    /// @brief Initialize in `AlertPhase::Normal` with no active timers.
    /// @return Fresh state machine.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            phase: AlertPhase::Normal,
            pending_since: None,
            armed_since: None,
            last_transition_epoch: None,
        }
    }

    /// @brief Current alerting state.
    /// @return Current `AlertPhase`.
    #[must_use]
    pub const fn phase(&self) -> AlertPhase {
        self.phase
    }

    /// @brief Epoch seconds when the current alarm was confirmed armed, if active.
    /// @return `Some(epoch)` in `Armed`/`Disarming`; `None` in `Normal`/`Arming`.
    #[must_use]
    pub const fn armed_since(&self) -> Option<i64> {
        self.armed_since
    }

    /// @brief Epoch seconds of the latest state transition, if any occurred.
    /// @return `Some(epoch)` after at least one transition; `None` initially.
    #[must_use]
    pub const fn last_transition_epoch(&self) -> Option<i64> {
        self.last_transition_epoch
    }

    /// @brief Elapsed seconds spent in the current intermediate hysteresis phase (`Arming`/`Disarming`).
    /// @details Returns `0` when not in an intermediate phase. Complexity: O(1).
    /// @param now_epoch Current UTC epoch seconds.
    /// @return Non-negative elapsed seconds.
    #[must_use]
    pub fn hysteresis_elapsed(&self, now_epoch: i64) -> u64 {
        match (self.phase, self.pending_since) {
            (AlertPhase::Arming | AlertPhase::Disarming, Some(since)) => {
                now_epoch.saturating_sub(since).max(0) as u64
            }
            _ => 0,
        }
    }

    /// @brief Remaining seconds before the current intermediate hysteresis phase completes.
    /// @details Returns `0` when not in an intermediate phase or once elapsed meets `hysteresis_seconds`.
    ///          Complexity: O(1).
    /// @param hysteresis_seconds Configured hysteresis window in seconds.
    /// @param now_epoch Current UTC epoch seconds.
    /// @return Remaining seconds in `0..=hysteresis_seconds`.
    #[must_use]
    pub fn hysteresis_remaining(&self, hysteresis_seconds: u64, now_epoch: i64) -> u64 {
        match self.phase {
            AlertPhase::Arming | AlertPhase::Disarming => {
                hysteresis_seconds.saturating_sub(self.hysteresis_elapsed(now_epoch))
            }
            AlertPhase::Normal | AlertPhase::Armed => 0,
        }
    }

    /// @brief Elapsed seconds since the alarm was confirmed armed.
    /// @details Returns `0` when not armed. Complexity: O(1).
    /// @param now_epoch Current UTC epoch seconds.
    /// @return Active alarm duration in seconds.
    #[must_use]
    pub fn armed_duration(&self, now_epoch: i64) -> u64 {
        self.armed_since
            .map_or(0, |since| now_epoch.saturating_sub(since).max(0) as u64)
    }

    /// @brief Advance the state machine by one power sample evaluation (REQ-100 to REQ-102).
    /// @details When `power_watts` is `None` (or non-finite), cancels any pending
    ///          intermediate phase (`Arming -> Normal`, `Disarming -> Armed`) while
    ///          preserving the committed state (`Normal` or `Armed`). When `power >= threshold`,
    ///          starts or advances `Arming` toward `Armed` (immediate if `hysteresis_seconds == 0`),
    ///          or cancels `Disarming` back to `Armed`. When `power < threshold`, cancels `Arming`
    ///          back to `Normal`, or starts/advances `Disarming` toward `Normal` (immediate if
    ///          `hysteresis_seconds == 0`). Complexity: O(1).
    /// @param power_watts Latest combined active power in Watts, or `None` when unavailable.
    /// @param threshold_watts Alarm threshold in Watts.
    /// @param hysteresis_seconds Symmetric hysteresis window in seconds (`0` disables hysteresis).
    /// @param now_epoch Current UTC epoch seconds.
    /// @return Confirmed `AlertTransition::Armed`, `AlertTransition::Disarmed`, or `AlertTransition::None`.
    /// @satisfies REQ-100 REQ-101 REQ-102
    pub fn evaluate(
        &mut self,
        power_watts: Option<f64>,
        threshold_watts: f64,
        hysteresis_seconds: u64,
        now_epoch: i64,
    ) -> AlertTransition {
        let Some(power) = power_watts.filter(|value| value.is_finite()) else {
            match self.phase {
                AlertPhase::Arming => {
                    self.phase = AlertPhase::Normal;
                    self.pending_since = None;
                    self.last_transition_epoch = Some(now_epoch);
                }
                AlertPhase::Disarming => {
                    self.phase = AlertPhase::Armed;
                    self.pending_since = None;
                    self.last_transition_epoch = Some(now_epoch);
                }
                AlertPhase::Normal | AlertPhase::Armed => {}
            }
            return AlertTransition::None;
        };

        let overloaded = power >= threshold_watts;
        match (self.phase, overloaded) {
            (AlertPhase::Normal, false) | (AlertPhase::Armed, true) => AlertTransition::None,
            (AlertPhase::Normal, true) => {
                if hysteresis_seconds == 0 {
                    self.phase = AlertPhase::Armed;
                    self.pending_since = None;
                    self.armed_since = Some(now_epoch);
                    self.last_transition_epoch = Some(now_epoch);
                    AlertTransition::Armed {
                        power_watts: power,
                        at_epoch: now_epoch,
                    }
                } else {
                    self.phase = AlertPhase::Arming;
                    self.pending_since = Some(now_epoch);
                    self.last_transition_epoch = Some(now_epoch);
                    AlertTransition::None
                }
            }
            (AlertPhase::Arming, false) => {
                self.phase = AlertPhase::Normal;
                self.pending_since = None;
                self.last_transition_epoch = Some(now_epoch);
                AlertTransition::None
            }
            (AlertPhase::Arming, true) => {
                let elapsed = self.hysteresis_elapsed(now_epoch);
                if elapsed >= hysteresis_seconds {
                    self.phase = AlertPhase::Armed;
                    self.pending_since = None;
                    self.armed_since = Some(now_epoch);
                    self.last_transition_epoch = Some(now_epoch);
                    AlertTransition::Armed {
                        power_watts: power,
                        at_epoch: now_epoch,
                    }
                } else {
                    AlertTransition::None
                }
            }
            (AlertPhase::Armed, false) => {
                if hysteresis_seconds == 0 {
                    let duration_seconds = self.armed_duration(now_epoch);
                    self.phase = AlertPhase::Normal;
                    self.pending_since = None;
                    self.armed_since = None;
                    self.last_transition_epoch = Some(now_epoch);
                    AlertTransition::Disarmed {
                        power_watts: power,
                        at_epoch: now_epoch,
                        duration_seconds,
                    }
                } else {
                    self.phase = AlertPhase::Disarming;
                    self.pending_since = Some(now_epoch);
                    self.last_transition_epoch = Some(now_epoch);
                    AlertTransition::None
                }
            }
            (AlertPhase::Disarming, true) => {
                self.phase = AlertPhase::Armed;
                self.pending_since = None;
                self.last_transition_epoch = Some(now_epoch);
                AlertTransition::None
            }
            (AlertPhase::Disarming, false) => {
                let elapsed = self.hysteresis_elapsed(now_epoch);
                if elapsed >= hysteresis_seconds {
                    let duration_seconds = self.armed_duration(now_epoch);
                    self.phase = AlertPhase::Normal;
                    self.pending_since = None;
                    self.armed_since = None;
                    self.last_transition_epoch = Some(now_epoch);
                    AlertTransition::Disarmed {
                        power_watts: power,
                        at_epoch: now_epoch,
                        duration_seconds,
                    }
                } else {
                    AlertTransition::None
                }
            }
        }
    }
}

/// @brief Six states of the prolonged-tolerance finite state machine (REQ-157).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProlongedPhase {
    /// @brief Combined power is below the prolonged-tolerance threshold (unlimited-time zone).
    Normal,
    /// @brief Combined power meets or exceeds threshold; waiting for start hysteresis.
    Arming,
    /// @brief Prolonged-tolerance window active; notifications sent, physical alarm still OFF.
    Counting,
    /// @brief Combined power dropped below threshold while counting; waiting for cancel hysteresis.
    DisarmingCounting,
    /// @brief Prolonged-tolerance countdown expired; physical alarm energized.
    Armed,
    /// @brief Combined power dropped below threshold while armed; waiting for recovery hysteresis.
    Disarming,
}

impl ProlongedPhase {
    /// @brief Canonical lowercase state label exposed in `/api/status` (REQ-109, REQ-157).
    /// @return One of `"normal"`, `"arming"`, `"counting"`, `"disarming_counting"`, `"armed"`, `"disarming"`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            ProlongedPhase::Normal => "normal",
            ProlongedPhase::Arming => "arming",
            ProlongedPhase::Counting => "counting",
            ProlongedPhase::DisarmingCounting => "disarming_counting",
            ProlongedPhase::Armed => "armed",
            ProlongedPhase::Disarming => "disarming",
        }
    }

    /// @brief Report whether the prolonged-tolerance alarm must energize the physical relay (REQ-107, REQ-159).
    /// @return `true` only in `Armed` or `Disarming`; `false` while merely `Counting`.
    #[must_use]
    pub const fn is_alarm_active(self) -> bool {
        matches!(self, ProlongedPhase::Armed | ProlongedPhase::Disarming)
    }
}

/// @brief Confirmed edge emitted by `ProlongedStateMachine::evaluate` (REQ-157 to REQ-159).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProlongedTransition {
    /// @brief No notification-worthy transition occurred on this evaluation.
    None,
    /// @brief Prolonged-tolerance tracking started (Pushover + Web Push; no Modbus alarm).
    Started {
        /// @brief Combined active power in Watts when prolonged counting started.
        power_watts: f64,
        /// @brief UTC epoch seconds of start confirmation.
        at_epoch: i64,
    },
    /// @brief Prolonged-tolerance countdown expired (Pushover + Web Push + Modbus alarm ON).
    Expired {
        /// @brief Combined active power in Watts at expiry.
        power_watts: f64,
        /// @brief UTC epoch seconds of expiry.
        at_epoch: i64,
        /// @brief Elapsed seconds since prolonged counting started.
        elapsed_seconds: u64,
    },
    /// @brief Load returned to unlimited-time zone before prolonged expiry (Pushover + Web Push).
    RecoveredFromCounting {
        /// @brief Combined active power in Watts at recovery.
        power_watts: f64,
        /// @brief UTC epoch seconds of recovery.
        at_epoch: i64,
        /// @brief Elapsed seconds spent in prolonged tolerance before recovery.
        duration_seconds: u64,
    },
    /// @brief Load returned to unlimited-time zone after prolonged expiry (Pushover + Web Push + Modbus alarm OFF if no rapid-trip).
    Disarmed {
        /// @brief Combined active power in Watts at recovery.
        power_watts: f64,
        /// @brief UTC epoch seconds of recovery.
        at_epoch: i64,
        /// @brief Elapsed seconds while the prolonged alarm was energized.
        armed_duration_seconds: u64,
        /// @brief Total elapsed seconds since prolonged counting started.
        total_duration_seconds: u64,
    },
}

/// @brief Deterministic six-state prolonged-tolerance state machine (REQ-156 to REQ-159).
/// @details Tracks entry hysteresis, countdown (`prolonged_minutes * 60` seconds),
///          cancellation hysteresis while counting, expiry alarm, and recovery hysteresis.
///          Driven by explicit epoch timestamps for deterministic unit testing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProlongedStateMachine {
    /// @brief Current prolonged-tolerance FSM phase.
    phase: ProlongedPhase,
    /// @brief Start epoch of pending hysteresis transition (`Arming`, `DisarmingCounting`, `Disarming`).
    pending_since: Option<i64>,
    /// @brief Epoch when prolonged-tolerance counting was confirmed.
    counting_since: Option<i64>,
    /// @brief Epoch when prolonged-tolerance expiry energized the alarm.
    armed_since: Option<i64>,
    /// @brief Epoch of the most recent phase change.
    last_transition_epoch: Option<i64>,
}

impl Default for ProlongedStateMachine {
    /// @brief Initialize in `ProlongedPhase::Normal` with no active timers.
    /// @return Fresh state machine.
    fn default() -> Self {
        Self::new()
    }
}

impl ProlongedStateMachine {
    /// @brief Initialize in `ProlongedPhase::Normal` with no active timers.
    /// @return Fresh state machine.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            phase: ProlongedPhase::Normal,
            pending_since: None,
            counting_since: None,
            armed_since: None,
            last_transition_epoch: None,
        }
    }

    /// @brief Current prolonged-tolerance phase.
    /// @return Current `ProlongedPhase`.
    #[must_use]
    pub const fn phase(&self) -> ProlongedPhase {
        self.phase
    }

    /// @brief Epoch seconds when prolonged counting started, if active.
    /// @return `Some(epoch)` in `Counting`/`DisarmingCounting`/`Armed`/`Disarming`; `None` otherwise.
    #[must_use]
    pub const fn counting_since(&self) -> Option<i64> {
        self.counting_since
    }

    /// @brief Epoch seconds when prolonged expiry armed the alarm, if active.
    /// @return `Some(epoch)` in `Armed`/`Disarming`; `None` otherwise.
    #[must_use]
    pub const fn armed_since(&self) -> Option<i64> {
        self.armed_since
    }

    /// @brief Epoch seconds of the most recent state transition.
    /// @return `Some(epoch)` after at least one transition; `None` initially.
    #[must_use]
    pub const fn last_transition_epoch(&self) -> Option<i64> {
        self.last_transition_epoch
    }

    /// @brief Elapsed seconds spent in the current intermediate hysteresis phase.
    /// @param now_epoch Current UTC epoch seconds.
    /// @return Non-negative elapsed seconds.
    #[must_use]
    pub fn hysteresis_elapsed(&self, now_epoch: i64) -> u64 {
        match (self.phase, self.pending_since) {
            (
                ProlongedPhase::Arming
                | ProlongedPhase::DisarmingCounting
                | ProlongedPhase::Disarming,
                Some(since),
            ) => now_epoch.saturating_sub(since).max(0) as u64,
            _ => 0,
        }
    }

    /// @brief Remaining seconds in the current intermediate hysteresis phase.
    /// @param hysteresis_seconds Configured prolonged hysteresis window in seconds.
    /// @param now_epoch Current UTC epoch seconds.
    /// @return Remaining seconds in `0..=hysteresis_seconds`.
    #[must_use]
    pub fn hysteresis_remaining(&self, hysteresis_seconds: u64, now_epoch: i64) -> u64 {
        match self.phase {
            ProlongedPhase::Arming
            | ProlongedPhase::DisarmingCounting
            | ProlongedPhase::Disarming => {
                hysteresis_seconds.saturating_sub(self.hysteresis_elapsed(now_epoch))
            }
            ProlongedPhase::Normal | ProlongedPhase::Counting | ProlongedPhase::Armed => 0,
        }
    }

    /// @brief Elapsed seconds since prolonged-tolerance counting started.
    /// @param now_epoch Current UTC epoch seconds.
    /// @return Non-negative elapsed seconds.
    #[must_use]
    pub fn counting_elapsed(&self, now_epoch: i64) -> u64 {
        self.counting_since
            .map_or(0, |since| now_epoch.saturating_sub(since).max(0) as u64)
    }

    /// @brief Remaining seconds before prolonged-tolerance expiry.
    /// @param prolonged_seconds Configured prolonged countdown in seconds (`prolonged_minutes * 60`).
    /// @param now_epoch Current UTC epoch seconds.
    /// @return Remaining seconds while counting; `0` otherwise or once expired.
    #[must_use]
    pub fn counting_remaining(&self, prolonged_seconds: u64, now_epoch: i64) -> u64 {
        match self.phase {
            ProlongedPhase::Counting | ProlongedPhase::DisarmingCounting => {
                prolonged_seconds.saturating_sub(self.counting_elapsed(now_epoch))
            }
            _ => 0,
        }
    }

    /// @brief Elapsed seconds since prolonged-tolerance expiry armed the alarm.
    /// @param now_epoch Current UTC epoch seconds.
    /// @return Non-negative active alarm duration in seconds.
    #[must_use]
    pub fn armed_duration(&self, now_epoch: i64) -> u64 {
        self.armed_since
            .map_or(0, |since| now_epoch.saturating_sub(since).max(0) as u64)
    }

    /// @brief Advance the prolonged-tolerance state machine by one power sample evaluation (REQ-157 to REQ-159).
    /// @details Missing or non-finite power cancels any pending intermediate hysteresis
    ///          (`Arming -> Normal`, `DisarmingCounting -> Counting`, `Disarming -> Armed`)
    ///          without dropping an active prolonged countdown. Complexity: O(1).
    /// @param power_watts Latest combined active power in Watts, or `None` when unavailable.
    /// @param threshold_watts Prolonged-tolerance threshold in Watts.
    /// @param prolonged_seconds Configured prolonged countdown in seconds (`prolonged_minutes * 60`).
    /// @param hysteresis_seconds Configured prolonged hysteresis window in seconds (`0` disables hysteresis).
    /// @param now_epoch Current UTC epoch seconds.
    /// @return Emitted `ProlongedTransition`.
    /// @satisfies REQ-157 REQ-158 REQ-159
    pub fn evaluate(
        &mut self,
        power_watts: Option<f64>,
        threshold_watts: f64,
        prolonged_seconds: u64,
        hysteresis_seconds: u64,
        now_epoch: i64,
    ) -> ProlongedTransition {
        let Some(power) = power_watts.filter(|value| value.is_finite()) else {
            match self.phase {
                ProlongedPhase::Arming => {
                    self.phase = ProlongedPhase::Normal;
                    self.pending_since = None;
                    self.last_transition_epoch = Some(now_epoch);
                }
                ProlongedPhase::DisarmingCounting => {
                    self.phase = ProlongedPhase::Counting;
                    self.pending_since = None;
                    self.last_transition_epoch = Some(now_epoch);
                }
                ProlongedPhase::Disarming => {
                    self.phase = ProlongedPhase::Armed;
                    self.pending_since = None;
                    self.last_transition_epoch = Some(now_epoch);
                }
                ProlongedPhase::Normal | ProlongedPhase::Counting | ProlongedPhase::Armed => {}
            }
            return ProlongedTransition::None;
        };

        let above_limit = power >= threshold_watts;
        match (self.phase, above_limit) {
            (ProlongedPhase::Normal, false) | (ProlongedPhase::Armed, true) => {
                ProlongedTransition::None
            }
            (ProlongedPhase::Normal, true) => {
                if hysteresis_seconds == 0 {
                    self.phase = ProlongedPhase::Counting;
                    self.pending_since = None;
                    self.counting_since = Some(now_epoch);
                    self.last_transition_epoch = Some(now_epoch);
                    ProlongedTransition::Started {
                        power_watts: power,
                        at_epoch: now_epoch,
                    }
                } else {
                    self.phase = ProlongedPhase::Arming;
                    self.pending_since = Some(now_epoch);
                    self.last_transition_epoch = Some(now_epoch);
                    ProlongedTransition::None
                }
            }
            (ProlongedPhase::Arming, false) => {
                self.phase = ProlongedPhase::Normal;
                self.pending_since = None;
                self.last_transition_epoch = Some(now_epoch);
                ProlongedTransition::None
            }
            (ProlongedPhase::Arming, true) => {
                if self.hysteresis_elapsed(now_epoch) >= hysteresis_seconds {
                    self.phase = ProlongedPhase::Counting;
                    self.pending_since = None;
                    self.counting_since = Some(now_epoch);
                    self.last_transition_epoch = Some(now_epoch);
                    ProlongedTransition::Started {
                        power_watts: power,
                        at_epoch: now_epoch,
                    }
                } else {
                    ProlongedTransition::None
                }
            }
            (ProlongedPhase::Counting, true) => {
                let elapsed = self.counting_elapsed(now_epoch);
                if elapsed >= prolonged_seconds {
                    self.phase = ProlongedPhase::Armed;
                    self.pending_since = None;
                    self.armed_since = Some(now_epoch);
                    self.last_transition_epoch = Some(now_epoch);
                    ProlongedTransition::Expired {
                        power_watts: power,
                        at_epoch: now_epoch,
                        elapsed_seconds: elapsed,
                    }
                } else {
                    ProlongedTransition::None
                }
            }
            (ProlongedPhase::Counting, false) => {
                if hysteresis_seconds == 0 {
                    let duration_seconds = self.counting_elapsed(now_epoch);
                    self.phase = ProlongedPhase::Normal;
                    self.pending_since = None;
                    self.counting_since = None;
                    self.last_transition_epoch = Some(now_epoch);
                    ProlongedTransition::RecoveredFromCounting {
                        power_watts: power,
                        at_epoch: now_epoch,
                        duration_seconds,
                    }
                } else {
                    self.phase = ProlongedPhase::DisarmingCounting;
                    self.pending_since = Some(now_epoch);
                    self.last_transition_epoch = Some(now_epoch);
                    ProlongedTransition::None
                }
            }
            (ProlongedPhase::DisarmingCounting, true) => {
                self.pending_since = None;
                let elapsed = self.counting_elapsed(now_epoch);
                if elapsed >= prolonged_seconds {
                    self.phase = ProlongedPhase::Armed;
                    self.armed_since = Some(now_epoch);
                    self.last_transition_epoch = Some(now_epoch);
                    ProlongedTransition::Expired {
                        power_watts: power,
                        at_epoch: now_epoch,
                        elapsed_seconds: elapsed,
                    }
                } else {
                    self.phase = ProlongedPhase::Counting;
                    self.last_transition_epoch = Some(now_epoch);
                    ProlongedTransition::None
                }
            }
            (ProlongedPhase::DisarmingCounting, false) => {
                if self.hysteresis_elapsed(now_epoch) >= hysteresis_seconds {
                    let duration_seconds = self.counting_elapsed(now_epoch);
                    self.phase = ProlongedPhase::Normal;
                    self.pending_since = None;
                    self.counting_since = None;
                    self.last_transition_epoch = Some(now_epoch);
                    ProlongedTransition::RecoveredFromCounting {
                        power_watts: power,
                        at_epoch: now_epoch,
                        duration_seconds,
                    }
                } else {
                    ProlongedTransition::None
                }
            }
            (ProlongedPhase::Armed, false) => {
                if hysteresis_seconds == 0 {
                    let armed_duration_seconds = self.armed_duration(now_epoch);
                    let total_duration_seconds = self.counting_elapsed(now_epoch);
                    self.phase = ProlongedPhase::Normal;
                    self.pending_since = None;
                    self.counting_since = None;
                    self.armed_since = None;
                    self.last_transition_epoch = Some(now_epoch);
                    ProlongedTransition::Disarmed {
                        power_watts: power,
                        at_epoch: now_epoch,
                        armed_duration_seconds,
                        total_duration_seconds,
                    }
                } else {
                    self.phase = ProlongedPhase::Disarming;
                    self.pending_since = Some(now_epoch);
                    self.last_transition_epoch = Some(now_epoch);
                    ProlongedTransition::None
                }
            }
            (ProlongedPhase::Disarming, true) => {
                self.phase = ProlongedPhase::Armed;
                self.pending_since = None;
                self.last_transition_epoch = Some(now_epoch);
                ProlongedTransition::None
            }
            (ProlongedPhase::Disarming, false) => {
                if self.hysteresis_elapsed(now_epoch) >= hysteresis_seconds {
                    let armed_duration_seconds = self.armed_duration(now_epoch);
                    let total_duration_seconds = self.counting_elapsed(now_epoch);
                    self.phase = ProlongedPhase::Normal;
                    self.pending_since = None;
                    self.counting_since = None;
                    self.armed_since = None;
                    self.last_transition_epoch = Some(now_epoch);
                    ProlongedTransition::Disarmed {
                        power_watts: power,
                        at_epoch: now_epoch,
                        armed_duration_seconds,
                        total_duration_seconds,
                    }
                } else {
                    ProlongedTransition::None
                }
            }
        }
    }
}

/// @brief Validated effective alerting settings decoded from the configuration projection.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AlertSettings {
    /// @brief Evaluation period (REQ-099).
    check: Duration,
    /// @brief Rapid-trip threshold in Watts (REQ-100).
    threshold_watts: u16,
    /// @brief Rapid-trip symmetric hysteresis window in seconds (REQ-101).
    hysteresis_seconds: u16,
    /// @brief Prolonged-tolerance threshold in Watts (REQ-156).
    prolonged_threshold_watts: u16,
    /// @brief Prolonged-tolerance countdown in minutes (REQ-156).
    prolonged_minutes: u16,
    /// @brief Prolonged-tolerance symmetric hysteresis window in seconds (REQ-156).
    prolonged_hysteresis_seconds: u16,
    /// @brief Pushover application token (empty disables Pushover, REQ-103).
    pushover_token: String,
    /// @brief Pushover recipient user key (empty disables Pushover, REQ-103).
    pushover_user: String,
    /// @brief Pushover notification priority in `-2..=2` (REQ-103).
    pushover_priority: i8,
    /// @brief Optional RS-485 physical alarm endpoint and unit (REQ-106).
    alarm_device: Option<(SocketAddr, u8)>,
    /// @brief Raw formatted alarm device string for REST status display.
    alarm_device_raw: String,
    /// @brief Modbus coil address controlled on the physical alarm device (REQ-106).
    alarm_coil: u16,
}

impl AlertSettings {
    /// @brief Decode alerting settings from the shared effective configuration.
    /// @details Complexity: O(1).
    /// @param context Execution context holding the configuration handle.
    /// @return Validated `AlertSettings`.
    /// @exception ServiceError::Failure On a poisoned lock or malformed schema branch.
    fn load(context: &ServiceContext) -> Result<Self, ServiceError> {
        let config = context
            .configuration
            .read()
            .map_err(|_| ServiceError::Failure("configuration lock poisoned".into()))?;
        let branch = &config.schema["alerting"];
        let invalid = || ServiceError::Failure("invalid alerting configuration".into());
        let parse_u16 = |name: &str| {
            branch[name]
                .as_str()
                .and_then(|value| value.parse::<u16>().ok())
                .ok_or_else(invalid)
        };
        let check_seconds = parse_u16("check-seconds")?;
        let threshold_watts = parse_u16("threshold-watts")?;
        let hysteresis_seconds = parse_u16("hysteresis-seconds")?;
        let prolonged_threshold_watts = parse_u16("prolonged-threshold-watts")?;
        let prolonged_minutes = parse_u16("prolonged-minutes")?;
        let prolonged_hysteresis_seconds = parse_u16("prolonged-hysteresis-seconds")?;
        let pushover_token = branch["pushover-token"]
            .as_str()
            .ok_or_else(invalid)?
            .to_owned();
        let pushover_user = branch["pushover-user"]
            .as_str()
            .ok_or_else(invalid)?
            .to_owned();
        let pushover_priority = branch["pushover-priority"]
            .as_str()
            .and_then(|value| value.parse::<i8>().ok())
            .filter(|value| (-2..=2).contains(value))
            .ok_or_else(invalid)?;
        let alarm_device_raw = branch["alarm-device"]
            .as_str()
            .ok_or_else(invalid)?
            .trim()
            .to_owned();
        let alarm_device = config::parse_device(&alarm_device_raw).ok_or_else(invalid)?;
        let alarm_coil = parse_u16("alarm-coil")?;
        Ok(Self {
            check: Duration::from_secs(u64::from(check_seconds)),
            threshold_watts,
            hysteresis_seconds,
            prolonged_threshold_watts,
            prolonged_minutes,
            prolonged_hysteresis_seconds,
            pushover_token,
            pushover_user,
            pushover_priority,
            alarm_device,
            alarm_device_raw,
            alarm_coil,
        })
    }

    /// @brief Report whether both Pushover user and token are configured (REQ-104).
    /// @return `true` when both fields are non-empty.
    fn pushover_configured(&self) -> bool {
        !self.pushover_user.is_empty() && !self.pushover_token.is_empty()
    }

    /// @brief Physical alarm target tuple `(endpoint, unit, coil)` when configured.
    /// @return `Some((endpoint, unit, coil))` or `None`.
    fn alarm_target(&self) -> Option<(SocketAddr, u8, u16)> {
        self.alarm_device
            .map(|(endpoint, unit)| (endpoint, unit, self.alarm_coil))
    }
}

/// @brief Runtime telemetry published by the alerting runner to `/api/status` (REQ-109).
#[derive(Debug, Default)]
struct AlertTelemetry {
    /// @brief Last observed combined active power in Watts.
    last_power_watts: Option<f64>,
    /// @brief UTC epoch seconds of the most recent evaluation.
    last_check_epoch: Option<i64>,
    /// @brief UTC epoch seconds of the most recent Pushover delivery attempt.
    last_pushover_epoch: Option<i64>,
    /// @brief Last Pushover event label (`"armed"` or `"disarmed"`).
    last_pushover_event: Option<&'static str>,
    /// @brief Most recent Pushover error text, cleared on success.
    last_pushover_error: Option<String>,
    /// @brief Whether the physical RS-485 relay is currently confirmed energized.
    relay_active: bool,
    /// @brief Target currently energized on the physical RS-485 relay, if any.
    energized_target: Option<(SocketAddr, u8, u16)>,
    /// @brief Most recent RS-485 physical alarm error text, cleared on success.
    last_alarm_error: Option<String>,
}

/// @brief Per-tick Pushover delivery telemetry accumulator (REQ-109).
/// @details Tracks all Pushover dispatches within a single alerting evaluation tick so a
///          later same-tick success never clears an error recorded by an earlier dispatch.
#[derive(Debug, Default)]
struct PushoverTickTracker {
    /// @brief Number of Pushover delivery attempts performed during this tick.
    attempts: usize,
    /// @brief Latest Pushover event label attempted during this tick.
    last_event: Option<&'static str>,
    /// @brief Latest UTC epoch seconds recorded during this tick.
    last_epoch: Option<i64>,
    /// @brief `(event_label, error)` pairs for failed deliveries during this tick.
    errors: Vec<(&'static str, String)>,
}

impl PushoverTickTracker {
    /// @brief Record the result of one Pushover delivery attempt in the current tick.
    /// @param event Canonical event label (`"armed"`, `"disarmed"`, `"prolonged_*"`).
    /// @param epoch UTC epoch seconds of the attempt.
    /// @param outcome Delivery result (`Ok(())` or `Err(error)`).
    fn record(&mut self, event: &'static str, epoch: i64, outcome: Result<(), String>) {
        self.attempts += 1;
        self.last_event = Some(event);
        self.last_epoch = Some(epoch);
        if let Err(error) = outcome {
            self.errors.push((event, error));
        }
    }

    /// @brief Commit accumulated same-tick outcomes into persistent `AlertTelemetry` (REQ-109).
    /// @details Leaves `telemetry` unchanged when no Pushover send was attempted in this tick.
    ///          Clears `last_pushover_error` only when every attempt in the tick succeeded;
    ///          preserves or aggregates errors otherwise. Complexity: O(errors.len()).
    /// @param telemetry Mutable persistent alerting telemetry.
    /// @satisfies REQ-109
    fn apply(&self, telemetry: &mut AlertTelemetry) {
        if self.attempts == 0 {
            return;
        }
        telemetry.last_pushover_epoch = self.last_epoch;
        telemetry.last_pushover_event = self.last_event;
        telemetry.last_pushover_error = if self.errors.is_empty() {
            None
        } else if self.attempts == 1 && self.errors.len() == 1 {
            Some(self.errors[0].1.clone())
        } else {
            let joined = self
                .errors
                .iter()
                .map(|(event, error)| format!("{event}: {error}"))
                .collect::<Vec<_>>()
                .join("; ");
            Some(joined)
        };
    }
}

/// @brief Format a Pushover notification for a rapid-trip alarm transition (REQ-104, REQ-160).
/// @details Produces clear English titles and bodies explicitly referencing the
///          rapid-trip curve, UTC timestamp, active power, threshold, and armed duration.
///          Complexity: O(1).
/// @param transition Confirmed `Armed` or `Disarmed` rapid-trip transition.
/// @param threshold_watts Configured rapid-trip threshold in Watts.
/// @param token Pushover API token.
/// @param user Pushover user key.
/// @param priority Pushover priority in `-2..=2`.
/// @return Ready-to-send `PushoverMessage`, or `None` for `AlertTransition::None`.
/// @satisfies REQ-104 REQ-160
#[must_use]
pub fn format_notification(
    transition: AlertTransition,
    threshold_watts: u16,
    token: &str,
    user: &str,
    priority: i8,
) -> Option<PushoverMessage> {
    match transition {
        AlertTransition::None => None,
        AlertTransition::Armed {
            power_watts,
            at_epoch,
        } => {
            let timestamp = version_check::human_timestamp(at_epoch);
            Some(PushoverMessage {
                token: token.to_owned(),
                user: user.to_owned(),
                title: format!("{timestamp} *** Rapid-Trip Alarm Armed ***"),
                message: format!(
                    "Rapid-trip curve exceeded: current power {power_watts:.1} W (threshold: {threshold_watts} W)"
                ),
                priority,
            })
        }
        AlertTransition::Disarmed {
            power_watts,
            at_epoch,
            duration_seconds,
        } => {
            let timestamp = version_check::human_timestamp(at_epoch);
            Some(PushoverMessage {
                token: token.to_owned(),
                user: user.to_owned(),
                title: format!("{timestamp} *** Rapid-Trip Alarm Disarmed ***"),
                message: format!(
                    "Rapid-trip curve recovered: current power {power_watts:.1} W (below {threshold_watts} W after {duration_seconds} s)"
                ),
                priority,
            })
        }
    }
}

/// @brief Format a Pushover notification for a prolonged-tolerance transition (REQ-104, REQ-158 to REQ-160).
/// @details Explicitly distinguishes prolonged-tolerance start (no physical alarm),
///          expiry (physical alarm activated), and recovery back into the unlimited-time zone.
///          Complexity: O(1).
/// @param transition Confirmed `ProlongedTransition`.
/// @param threshold_watts Configured prolonged-tolerance threshold in Watts.
/// @param prolonged_minutes Configured prolonged-tolerance countdown in minutes.
/// @param token Pushover API token.
/// @param user Pushover user key.
/// @param priority Pushover priority in `-2..=2`.
/// @return Ready-to-send `PushoverMessage`, or `None` for `ProlongedTransition::None`.
/// @satisfies REQ-104 REQ-158 REQ-159 REQ-160
#[must_use]
pub fn format_prolonged_notification(
    transition: ProlongedTransition,
    threshold_watts: u16,
    prolonged_minutes: u16,
    token: &str,
    user: &str,
    priority: i8,
) -> Option<PushoverMessage> {
    match transition {
        ProlongedTransition::None => None,
        ProlongedTransition::Started {
            power_watts,
            at_epoch,
        } => {
            let timestamp = version_check::human_timestamp(at_epoch);
            Some(PushoverMessage {
                token: token.to_owned(),
                user: user.to_owned(),
                title: format!("{timestamp} *** Prolonged Tolerance Started ***"),
                message: format!(
                    "Prolonged-tolerance curve entered (no physical alarm): current power {power_watts:.1} W >= {threshold_watts} W. Countdown: {prolonged_minutes} min."
                ),
                priority,
            })
        }
        ProlongedTransition::Expired {
            power_watts,
            at_epoch,
            elapsed_seconds,
        } => {
            let timestamp = version_check::human_timestamp(at_epoch);
            let elapsed_minutes = elapsed_seconds / 60;
            Some(PushoverMessage {
                token: token.to_owned(),
                user: user.to_owned(),
                title: format!("{timestamp} *** Prolonged Tolerance Alarm Armed ***"),
                message: format!(
                    "Prolonged-tolerance curve expired after {elapsed_minutes} min (countdown: {prolonged_minutes} min): current power {power_watts:.1} W >= {threshold_watts} W. Physical alarm activated."
                ),
                priority,
            })
        }
        ProlongedTransition::RecoveredFromCounting {
            power_watts,
            at_epoch,
            duration_seconds,
        } => {
            let timestamp = version_check::human_timestamp(at_epoch);
            Some(PushoverMessage {
                token: token.to_owned(),
                user: user.to_owned(),
                title: format!("{timestamp} *** Prolonged Tolerance Recovered ***"),
                message: format!(
                    "Prolonged-tolerance curve recovered (unlimited-time zone): current power {power_watts:.1} W < {threshold_watts} W after {duration_seconds} s."
                ),
                priority,
            })
        }
        ProlongedTransition::Disarmed {
            power_watts,
            at_epoch,
            armed_duration_seconds,
            total_duration_seconds,
        } => {
            let timestamp = version_check::human_timestamp(at_epoch);
            Some(PushoverMessage {
                token: token.to_owned(),
                user: user.to_owned(),
                title: format!("{timestamp} *** Prolonged Tolerance Alarm Disarmed ***"),
                message: format!(
                    "Prolonged-tolerance curve recovered (unlimited-time zone): current power {power_watts:.1} W < {threshold_watts} W (alarm active {armed_duration_seconds} s, total prolonged {total_duration_seconds} s)."
                ),
                priority,
            })
        }
    }
}

/// @brief De-energize one physical RS-485 alarm coil with bounded retries (REQ-108).
/// @details Retries up to `DEACTIVATE_RETRIES` times with `DEACTIVATE_RETRY_DELAY`
///          between failures so a transient RS-485 glitch does not leave the relay stuck ON.
///          Complexity: O(DEACTIVATE_RETRIES).
/// @param bus Shared Modbus RTU bus.
/// @param target `(endpoint, unit, coil)` to de-energize.
/// @param logger Logger receiving warnings and `DebugSection::Alerting` traces.
/// @return `Ok(())` once confirmed OFF; `Err(diagnostic)` if all attempts fail.
/// @satisfies REQ-089 REQ-108
fn deactivate_relay_with_retry(
    bus: &ModbusBus,
    target: (SocketAddr, u8, u16),
    logger: &SyslogLogger,
) -> Result<(), String> {
    let (endpoint, unit, coil) = target;
    let mut last_error = String::new();
    for attempt in 1..=DEACTIVATE_RETRIES {
        match bus.write_single_coil(endpoint, unit, coil, false, logger) {
            Ok(()) => {
                logger.debug(DebugSection::Alerting, || {
                    format!("physical alarm {endpoint}/{unit} coil {coil} deactivated on attempt {attempt}")
                });
                return Ok(());
            }
            Err(error) => {
                last_error = error.to_string();
                logger.warning(&format!(
                    "physical alarm deactivation attempt {attempt}/{DEACTIVATE_RETRIES} failed for {endpoint}/{unit} coil {coil}: {last_error}"
                ));
                if attempt < DEACTIVATE_RETRIES {
                    thread::sleep(DEACTIVATE_RETRY_DELAY);
                }
            }
        }
    }
    Err(last_error)
}

/// @brief Energize one physical RS-485 alarm coil over the shared bus (REQ-107).
/// @param bus Shared Modbus RTU bus.
/// @param target `(endpoint, unit, coil)` to energize.
/// @param logger Logger receiving warnings and `DebugSection::Alerting` traces.
/// @return `Ok(())` once confirmed ON; `Err(diagnostic)` on transport/framing error.
/// @satisfies REQ-089 REQ-107
fn activate_relay(
    bus: &ModbusBus,
    target: (SocketAddr, u8, u16),
    logger: &SyslogLogger,
) -> Result<(), String> {
    let (endpoint, unit, coil) = target;
    match bus.write_single_coil(endpoint, unit, coil, true, logger) {
        Ok(()) => {
            logger.debug(DebugSection::Alerting, || {
                format!("physical alarm {endpoint}/{unit} coil {coil} activated")
            });
            Ok(())
        }
        Err(error) => {
            let text = error.to_string();
            logger.warning(&format!(
                "physical alarm activation failed for {endpoint}/{unit} coil {coil}: {text}"
            ));
            Err(text)
        }
    }
}

/// @brief Publish the live alerting snapshot onto `ServiceBoard::alerting` (REQ-109).
/// @details Complexity: O(1).
/// @param context Execution context holding the shared board.
/// @param settings Active alerting settings.
/// @param fsm Current alerting state machine.
/// @param telemetry Latest runtime telemetry.
/// @param now_epoch Current UTC epoch seconds.
/// @satisfies REQ-109
fn publish(
    context: &ServiceContext,
    settings: &AlertSettings,
    fsm: &AlertStateMachine,
    prolonged_fsm: &ProlongedStateMachine,
    telemetry: &AlertTelemetry,
    now_epoch: i64,
) {
    let hysteresis_total = u64::from(settings.hysteresis_seconds);
    let prolonged_seconds = u64::from(settings.prolonged_minutes) * 60;
    let prolonged_hysteresis_total = u64::from(settings.prolonged_hysteresis_seconds);
    let payload = json!({
        "state": fsm.phase().label(),
        "power_watts": telemetry.last_power_watts,
        "threshold_watts": settings.threshold_watts,
        "check_seconds": settings.check.as_secs(),
        "hysteresis_seconds": hysteresis_total,
        "hysteresis_elapsed_seconds": fsm.hysteresis_elapsed(now_epoch),
        "hysteresis_remaining_seconds": fsm.hysteresis_remaining(hysteresis_total, now_epoch),
        "armed_since": fsm.armed_since().map(version_check::human_timestamp),
        "armed_duration_seconds": fsm.armed_duration(now_epoch),
        "prolonged": {
            "state": prolonged_fsm.phase().label(),
            "threshold_watts": settings.prolonged_threshold_watts,
            "minutes": settings.prolonged_minutes,
            "duration_seconds": prolonged_seconds,
            "hysteresis_seconds": prolonged_hysteresis_total,
            "hysteresis_elapsed_seconds": prolonged_fsm.hysteresis_elapsed(now_epoch),
            "hysteresis_remaining_seconds": prolonged_fsm.hysteresis_remaining(prolonged_hysteresis_total, now_epoch),
            "counting_since": prolonged_fsm.counting_since().map(version_check::human_timestamp),
            "elapsed_seconds": prolonged_fsm.counting_elapsed(now_epoch),
            "remaining_seconds": prolonged_fsm.counting_remaining(prolonged_seconds, now_epoch),
            "armed_since": prolonged_fsm.armed_since().map(version_check::human_timestamp),
            "armed_duration_seconds": prolonged_fsm.armed_duration(now_epoch),
            "last_transition_at": prolonged_fsm.last_transition_epoch().map(version_check::human_timestamp),
        },
        "last_check_at": telemetry.last_check_epoch.map(version_check::human_timestamp),
        "last_transition_at": fsm.last_transition_epoch().map(version_check::human_timestamp),
        "pushover": {
            "configured": settings.pushover_configured(),
            "priority": settings.pushover_priority,
            "last_sent_at": telemetry.last_pushover_epoch.map(version_check::human_timestamp),
            "last_event": telemetry.last_pushover_event,
            "last_error": telemetry.last_pushover_error,
        },
        "physical_alarm": {
            "configured": settings.alarm_device.is_some(),
            "device": settings.alarm_device_raw,
            "coil": settings.alarm_coil,
            "active": telemetry.relay_active,
            "last_error": telemetry.last_alarm_error,
        },
        "web_push": context.board.web_push.status_json(),
    });
    context.board.set_alert_phase(fsm.phase());
    context.board.set_prolonged_phase(prolonged_fsm.phase());
    if let Ok(mut slot) = context.board.alerting.lock() {
        *slot = payload;
    }
}

/// @brief Runner of the `alerting` registry slot (DES-113, DES-127).
/// @details Holds the injectable `PushoverSender` so production runs use
///          `HttpPushoverSender` while tests inject a mock sender without
///          contacting external services.
pub struct Alerting {
    /// @brief Pushover notification delivery backend.
    sender: Arc<dyn PushoverSender>,
}

impl Alerting {
    /// @brief Build the production alerting runner using `HttpPushoverSender`.
    /// @return Runner instance.
    #[must_use]
    pub fn new() -> Self {
        Self {
            sender: Arc::new(HttpPushoverSender::new()),
        }
    }

    /// @brief Build an alerting runner with an injected `PushoverSender` (for isolated tests).
    /// @param sender Custom or mock Pushover delivery backend.
    /// @return Runner instance bound to `sender`.
    #[must_use]
    pub fn with_sender(sender: Arc<dyn PushoverSender>) -> Self {
        Self { sender }
    }

    /// @brief Deliver a Pushover notification if configured and record same-tick telemetry (REQ-104, REQ-105, REQ-109).
    /// @param settings Active alerting settings.
    /// @param transition Confirmed alarm transition.
    /// @param tick_tracker Mutable per-tick Pushover telemetry accumulator.
    /// @param logger Logger receiving notices, warnings, and `DebugSection::Pushover` traces.
    fn dispatch_pushover(
        &self,
        settings: &AlertSettings,
        transition: AlertTransition,
        tick_tracker: &mut PushoverTickTracker,
        logger: &SyslogLogger,
    ) {
        if !settings.pushover_configured() {
            logger.debug(DebugSection::Pushover, || {
                "skipping Pushover notification: pushover-user or pushover-token is not configured"
                    .to_owned()
            });
            return;
        }
        let Some(message) = format_notification(
            transition,
            settings.threshold_watts,
            &settings.pushover_token,
            &settings.pushover_user,
            settings.pushover_priority,
        ) else {
            return;
        };
        let event = match transition {
            AlertTransition::Armed { .. } => "armed",
            AlertTransition::Disarmed { .. } => "disarmed",
            AlertTransition::None => return,
        };
        logger.debug(DebugSection::Pushover, || {
            format!(
                "sending Pushover {event} notification (priority {})",
                message.priority
            )
        });
        let attempt_epoch = version_check::now_epoch();
        match self.sender.send(&message) {
            Ok(()) => {
                tick_tracker.record(event, attempt_epoch, Ok(()));
                logger.notice(&format!("Pushover {event} notification delivered"));
                logger.debug(DebugSection::Pushover, || {
                    format!("Pushover {event} notification accepted")
                });
            }
            Err(error) => {
                tick_tracker.record(event, attempt_epoch, Err(error.clone()));
                logger.warning(&format!(
                    "Pushover {event} notification failed: {error}"
                ));
                logger.debug(DebugSection::Pushover, || {
                    format!("Pushover {event} notification error: {error}")
                });
            }
        }
    }

    /// @brief Deliver a prolonged-tolerance Pushover notification if configured and record same-tick telemetry (REQ-104, REQ-109, REQ-158, REQ-159).
    /// @param settings Active alerting settings.
    /// @param transition Confirmed prolonged-tolerance transition.
    /// @param tick_tracker Mutable per-tick Pushover telemetry accumulator.
    /// @param logger Logger receiving notices, warnings, and `DebugSection::Pushover` traces.
    fn dispatch_prolonged_pushover(
        &self,
        settings: &AlertSettings,
        transition: ProlongedTransition,
        tick_tracker: &mut PushoverTickTracker,
        logger: &SyslogLogger,
    ) {
        if !settings.pushover_configured() {
            logger.debug(DebugSection::Pushover, || {
                "skipping Pushover prolonged notification: pushover-user or pushover-token is not configured"
                    .to_owned()
            });
            return;
        }
        let Some(message) = format_prolonged_notification(
            transition,
            settings.prolonged_threshold_watts,
            settings.prolonged_minutes,
            &settings.pushover_token,
            &settings.pushover_user,
            settings.pushover_priority,
        ) else {
            return;
        };
        let event = match transition {
            ProlongedTransition::Started { .. } => "prolonged_started",
            ProlongedTransition::Expired { .. } => "prolonged_expired",
            ProlongedTransition::RecoveredFromCounting { .. } => "prolonged_recovered",
            ProlongedTransition::Disarmed { .. } => "prolonged_disarmed",
            ProlongedTransition::None => return,
        };
        logger.debug(DebugSection::Pushover, || {
            format!(
                "sending Pushover {event} notification (priority {})",
                message.priority
            )
        });
        let attempt_epoch = version_check::now_epoch();
        match self.sender.send(&message) {
            Ok(()) => {
                tick_tracker.record(event, attempt_epoch, Ok(()));
                logger.notice(&format!("Pushover {event} notification delivered"));
            }
            Err(error) => {
                tick_tracker.record(event, attempt_epoch, Err(error.clone()));
                logger.warning(&format!(
                    "Pushover {event} notification failed: {error}"
                ));
            }
        }
    }

    /// @brief Reconcile the physical RS-485 alarm relay state against the desired alarm state.
    /// @details De-energizes any superseded target when settings changed, energizes
    ///          the configured target while the alarm is active (retrying on failure),
    ///          and de-energizes with bounded retries when the alarm returns to `Normal`.
    /// @param bus Shared Modbus RTU bus.
    /// @param settings Active alerting settings.
    /// @param desired_active Whether the FSM is in an active alarm phase (`Armed`/`Disarming`).
    /// @param telemetry Mutable telemetry updated with relay confirmation and errors.
    /// @param logger Logger receiving diagnostics.
    fn sync_physical_alarm(
        bus: &ModbusBus,
        settings: &AlertSettings,
        desired_active: bool,
        telemetry: &mut AlertTelemetry,
        logger: &SyslogLogger,
    ) {
        let configured_target = settings.alarm_target();
        if let Some(previous) = telemetry.energized_target {
            if configured_target != Some(previous) {
                match deactivate_relay_with_retry(bus, previous, logger) {
                    Ok(()) => {
                        telemetry.relay_active = false;
                        telemetry.energized_target = None;
                        telemetry.last_alarm_error = None;
                    }
                    Err(error) => {
                        telemetry.last_alarm_error = Some(error);
                    }
                }
            }
        }

        match (desired_active, configured_target) {
            (true, Some(target)) if !telemetry.relay_active => {
                match activate_relay(bus, target, logger) {
                    Ok(()) => {
                        telemetry.relay_active = true;
                        telemetry.energized_target = Some(target);
                        telemetry.last_alarm_error = None;
                    }
                    Err(error) => {
                        telemetry.last_alarm_error = Some(error);
                    }
                }
            }
            (false, _) if telemetry.relay_active => {
                if let Some(target) = telemetry.energized_target.or(configured_target) {
                    match deactivate_relay_with_retry(bus, target, logger) {
                        Ok(()) => {
                            telemetry.relay_active = false;
                            telemetry.energized_target = None;
                            telemetry.last_alarm_error = None;
                        }
                        Err(error) => {
                            telemetry.last_alarm_error = Some(error);
                        }
                    }
                } else {
                    telemetry.relay_active = false;
                }
            }
            (false, None) => {
                telemetry.relay_active = false;
                telemetry.energized_target = None;
            }
            _ => {}
        }
    }
}

impl Default for Alerting {
    /// @brief Build the default production alerting runner.
    /// @return Result of `Alerting::new`.
    fn default() -> Self {
        Self::new()
    }
}

/// @brief Observe a sleep interval while polling `stop` at `TICK` resolution (DES-114).
/// @param stop Stop token.
fn sleep_tick(stop: &StopToken) {
    if !stop.is_stopped() {
        thread::sleep(TICK);
    }
}

impl Service for Alerting {
    /// @brief Monitor combined active power, apply hysteresis, notify, and drive the RS-485 alarm until stopped.
    /// @details Polls `context.stop` every `TICK` (100 ms, DES-114); reloads
    ///          effective alerting settings live on every tick; evaluates the
    ///          latest combined active power every `check-seconds`; refreshes
    ///          the REST board at least once per second so hysteresis progress
    ///          bars update smoothly; deactivates any energized physical relay
    ///          before returning on cooperative stop (REQ-108).
    ///          Complexity: O(process lifetime).
    /// @param context Execution context of the current run.
    /// @return `Ok(())` after cooperative stop.
    /// @exception ServiceError::Failure On invalid alerting configuration or poisoned config lock.
    /// @satisfies DES-113 DES-114 DES-127 REQ-099 REQ-100 REQ-101 REQ-102 REQ-103 REQ-104 REQ-105 REQ-106 REQ-107 REQ-108 REQ-109 REQ-112
    fn run(&self, context: ServiceContext) -> Result<(), ServiceError> {
        let mut settings = AlertSettings::load(&context)?;
        let mut fsm = AlertStateMachine::new();
        let mut prolonged_fsm = ProlongedStateMachine::new();
        let mut telemetry = AlertTelemetry::default();
        let mut next_check = Instant::now();
        let mut last_publish = Instant::now();

        let initial_now = version_check::now_epoch();
        publish(&context, &settings, &fsm, &prolonged_fsm, &telemetry, initial_now);
        context.logger.debug(DebugSection::Alerting, || {
            format!(
                "alerting started: check={}s threshold={}W hysteresis={}s prolonged_threshold={}W prolonged_minutes={} prolonged_hysteresis={}s pushover={} alarm_device={}",
                settings.check.as_secs(),
                settings.threshold_watts,
                settings.hysteresis_seconds,
                settings.prolonged_threshold_watts,
                settings.prolonged_minutes,
                settings.prolonged_hysteresis_seconds,
                settings.pushover_configured(),
                if settings.alarm_device_raw.is_empty() {
                    "none"
                } else {
                    &settings.alarm_device_raw
                }
            )
        });

        while !context.stop.is_stopped() {
            let effective = AlertSettings::load(&context)?;
            if effective != settings {
                context.logger.debug(DebugSection::Alerting, || {
                    format!(
                        "alerting configuration updated: check={}s threshold={}W hysteresis={}s prolonged_threshold={}W prolonged_minutes={} prolonged_hysteresis={}s",
                        effective.check.as_secs(),
                        effective.threshold_watts,
                        effective.hysteresis_seconds,
                        effective.prolonged_threshold_watts,
                        effective.prolonged_minutes,
                        effective.prolonged_hysteresis_seconds
                    )
                });
                settings = effective;
                Self::sync_physical_alarm(
                    &context.bus,
                    &settings,
                    fsm.phase().is_alarm_active() || prolonged_fsm.phase().is_alarm_active(),
                    &mut telemetry,
                    &context.logger,
                );
                next_check = Instant::now();
                publish(
                    &context,
                    &settings,
                    &fsm,
                    &prolonged_fsm,
                    &telemetry,
                    version_check::now_epoch(),
                );
                last_publish = Instant::now();
            }

            if Instant::now() >= next_check {
                next_check = Instant::now() + settings.check;
                let now_epoch = version_check::now_epoch();
                let power = context.board.total_active_power();
                telemetry.last_power_watts = power;
                telemetry.last_check_epoch = Some(now_epoch);
                let previous_phase = fsm.phase();
                let previous_prolonged_phase = prolonged_fsm.phase();
                let transition = fsm.evaluate(
                    power,
                    f64::from(settings.threshold_watts),
                    u64::from(settings.hysteresis_seconds),
                    now_epoch,
                );
                let prolonged_seconds = u64::from(settings.prolonged_minutes) * 60;
                let prolonged_transition = prolonged_fsm.evaluate(
                    power,
                    f64::from(settings.prolonged_threshold_watts),
                    prolonged_seconds,
                    u64::from(settings.prolonged_hysteresis_seconds),
                    now_epoch,
                );
                context.board.record_request(SlotId::Alerting);
                context.logger.debug(DebugSection::Alerting, || {
                    format!(
                        "eval: power={power:?}W threshold={}W phase={}->{} elapsed={}s remaining={}s prolonged_threshold={}W prolonged_phase={}->{} prolonged_elapsed={}s prolonged_remaining={}s",
                        settings.threshold_watts,
                        previous_phase.label(),
                        fsm.phase().label(),
                        fsm.hysteresis_elapsed(now_epoch),
                        fsm.hysteresis_remaining(u64::from(settings.hysteresis_seconds), now_epoch),
                        settings.prolonged_threshold_watts,
                        previous_prolonged_phase.label(),
                        prolonged_fsm.phase().label(),
                        prolonged_fsm.counting_elapsed(now_epoch),
                        prolonged_fsm.counting_remaining(prolonged_seconds, now_epoch)
                    )
                });

                let desired_relay_active =
                    fsm.phase().is_alarm_active() || prolonged_fsm.phase().is_alarm_active();
                Self::sync_physical_alarm(
                    &context.bus,
                    &settings,
                    desired_relay_active,
                    &mut telemetry,
                    &context.logger,
                );

                let mut pushover_tick = PushoverTickTracker::default();
                let mut web_push_tick: Vec<(&'static str, WebPushDispatchReport)> = Vec::new();

                match transition {
                    AlertTransition::Armed { power_watts, .. } => {
                        context.logger.notice(&format!(
                            "rapid-trip power alarm ARMED: combined active power {power_watts:.1} W >= {} W",
                            settings.threshold_watts
                        ));
                        self.dispatch_pushover(&settings, transition, &mut pushover_tick, &context.logger);
                        if let Some(report) = context.board.web_push.send_alert(
                            transition,
                            settings.threshold_watts,
                            desired_relay_active,
                            &context.logger,
                        ) {
                            web_push_tick.push(("armed", report));
                        }
                    }
                    AlertTransition::Disarmed {
                        power_watts,
                        duration_seconds,
                        ..
                    } => {
                        context.logger.notice(&format!(
                            "rapid-trip power alarm DISARMED: combined active power {power_watts:.1} W < {} W (after {duration_seconds} s)",
                            settings.threshold_watts
                        ));
                        self.dispatch_pushover(&settings, transition, &mut pushover_tick, &context.logger);
                        if let Some(report) = context.board.web_push.send_alert(
                            transition,
                            settings.threshold_watts,
                            desired_relay_active,
                            &context.logger,
                        ) {
                            web_push_tick.push(("disarmed", report));
                        }
                    }
                    AlertTransition::None => {}
                }

                match prolonged_transition {
                    ProlongedTransition::Started { power_watts, .. } => {
                        context.logger.notice(&format!(
                            "prolonged-tolerance STARTED (no physical alarm): combined active power {power_watts:.1} W >= {} W ({} min countdown)",
                            settings.prolonged_threshold_watts,
                            settings.prolonged_minutes
                        ));
                        self.dispatch_prolonged_pushover(
                            &settings,
                            prolonged_transition,
                            &mut pushover_tick,
                            &context.logger,
                        );
                        if let Some(report) = context.board.web_push.send_prolonged_alert(
                            prolonged_transition,
                            settings.prolonged_threshold_watts,
                            settings.prolonged_minutes,
                            desired_relay_active,
                            &context.logger,
                        ) {
                            web_push_tick.push(("prolonged_started", report));
                        }
                    }
                    ProlongedTransition::Expired {
                        power_watts,
                        elapsed_seconds,
                        ..
                    } => {
                        context.logger.notice(&format!(
                            "prolonged-tolerance EXPIRED (alarm ARMED): combined active power {power_watts:.1} W >= {} W after {} min",
                            settings.prolonged_threshold_watts,
                            elapsed_seconds / 60
                        ));
                        self.dispatch_prolonged_pushover(
                            &settings,
                            prolonged_transition,
                            &mut pushover_tick,
                            &context.logger,
                        );
                        if let Some(report) = context.board.web_push.send_prolonged_alert(
                            prolonged_transition,
                            settings.prolonged_threshold_watts,
                            settings.prolonged_minutes,
                            desired_relay_active,
                            &context.logger,
                        ) {
                            web_push_tick.push(("prolonged_expired", report));
                        }
                    }
                    ProlongedTransition::RecoveredFromCounting {
                        power_watts,
                        duration_seconds,
                        ..
                    } => {
                        context.logger.notice(&format!(
                            "prolonged-tolerance RECOVERED: combined active power {power_watts:.1} W < {} W (after {duration_seconds} s)",
                            settings.prolonged_threshold_watts
                        ));
                        self.dispatch_prolonged_pushover(
                            &settings,
                            prolonged_transition,
                            &mut pushover_tick,
                            &context.logger,
                        );
                        if let Some(report) = context.board.web_push.send_prolonged_alert(
                            prolonged_transition,
                            settings.prolonged_threshold_watts,
                            settings.prolonged_minutes,
                            desired_relay_active,
                            &context.logger,
                        ) {
                            web_push_tick.push(("prolonged_recovered", report));
                        }
                    }
                    ProlongedTransition::Disarmed {
                        power_watts,
                        armed_duration_seconds,
                        total_duration_seconds,
                        ..
                    } => {
                        context.logger.notice(&format!(
                            "prolonged-tolerance alarm DISARMED: combined active power {power_watts:.1} W < {} W (armed {armed_duration_seconds} s, total {total_duration_seconds} s)",
                            settings.prolonged_threshold_watts
                        ));
                        self.dispatch_prolonged_pushover(
                            &settings,
                            prolonged_transition,
                            &mut pushover_tick,
                            &context.logger,
                        );
                        if let Some(report) = context.board.web_push.send_prolonged_alert(
                            prolonged_transition,
                            settings.prolonged_threshold_watts,
                            settings.prolonged_minutes,
                            desired_relay_active,
                            &context.logger,
                        ) {
                            web_push_tick.push(("prolonged_disarmed", report));
                        }
                    }
                    ProlongedTransition::None => {}
                }

                pushover_tick.apply(&mut telemetry);
                if web_push_tick.len() > 1 {
                    let batch_refs: Vec<(&str, &WebPushDispatchReport)> = web_push_tick
                        .iter()
                        .map(|(event, report)| (*event, report))
                        .collect();
                    context.board.web_push.reconcile_batch_telemetry(&batch_refs);
                }

                publish(&context, &settings, &fsm, &prolonged_fsm, &telemetry, now_epoch);
                last_publish = Instant::now();
            } else if last_publish.elapsed() >= DISPLAY_REFRESH {
                publish(
                    &context,
                    &settings,
                    &fsm,
                    &prolonged_fsm,
                    &telemetry,
                    version_check::now_epoch(),
                );
                last_publish = Instant::now();
            }

            sleep_tick(&context.stop);
        }

        if let Some(target) = telemetry.energized_target {
            context.logger.notice(
                "alerting stopping while physical alarm is active; deactivating physical alarm relay",
            );
            let _ = deactivate_relay_with_retry(&context.bus, target, &context.logger);
            telemetry.relay_active = false;
            telemetry.energized_target = None;
            publish(
                &context,
                &settings,
                &fsm,
                &prolonged_fsm,
                &telemetry,
                version_check::now_epoch(),
            );
        }
        Ok(())
    }
}
