# Changelog

## [0.5.0](https://github.com/Ogekuri/EastronSDMMonitor/compare/v0.4.0..v0.5.0) - 2026-12-27
### ⛰️  Features
- add persisted Auto/Light/Dark header theme slider [useReq] *(web-ui)*
  Add a three-option theme slider (Auto, Light, Dark) as the first control of the header, selected on Auto by default and persisted in localStorage under eastronsdm_theme_mode.
  Light and Dark force the theme and ignore prefers-color-scheme changes until the slider returns to Auto.
  Auto keeps the REQ-128 automatic detection and the REQ-129 conditional fallback flag unchanged.
  An inline head script applies a persisted forced selection to the root element and theme metadata before first paint.

### 🐛  Bug Fixes
- fix theme slider SW cache skew, recovery, and drag handling [useReq] *(web)*

### 🚜  Changes
- add prolonged tolerance curve and rapid-trip margin [useReq] *(alerting)*
- prompt mTLS client certificate on 401/403 auth banner [useReq] *(web)*
- make peak-hold window configurable (default 600s) [useReq] *(dashboard)*
- broadcast test notification to all subscribers and Pushover [useReq] *(web-push)*
  REQ-118 mandates Web Push alerts to every registered subscriber; REQ-152..REQ-154
  and TST-080 add the POST /api/push/test broadcast to all subscribers (no endpoint
  targeting) plus the Pushover test notification via the alerting credentials, with
  both outcomes reported in the JSON response and rendered by Send Test Alert.
  Source: send_test/dispatch_payload drop the endpoint filter; PushoverCredentials,
  format_test_notification, ServiceBoard::with_pushover, dispatch_test_pushover
  added; app.js sendTestNotification replaces sendTestWebPush; PushoverSender: Debug.
  Tests: REST broadcast, two-subscriber alert broadcast, Node feedback (# pass 29).
  SRS: lint-gate separator reformat of the non-normative A-xx bullets (no text change).
- configure VAPID and show subscriber counts [useReq] *(web-push)*
- retry failed FC04 reads once after settle pause [useReq] *(modbus)*
- add post-update Web Push and retention disk purge [useReq] *(service)*
- refine mobile chart, gauge tiles, and history totals [useReq] *(web-pwa)*
- enforce Energy presets and fixed per-scale buckets [useReq] *(history)*

### 📚  Documentation
- document post-update Web Push and retention disk purge [useReq] *(readme)*

## [0.4.0](https://github.com/Ogekuri/EastronSDMMonitor/compare/v0.3.0..v0.4.0) - 2026-12-14
### 🐛  Bug Fixes
- fix history labels, iOS manifest icons, and iOS 26 header [useReq] *(web)*

### 🚜  Changes
- BREAKING CHANGE: remove standalone rest listener and unify on http-server [useReq] *(service)*

### 📚  Documentation
- reflect unified http-server and removed rest listener [useReq] *(readme)*
- document meter labels, auto_update, and iOS PWA notes [useReq] *(readme)*

## [0.3.0](https://github.com/Ogekuri/EastronSDMMonitor/compare/v0.2.0..v0.3.0) - 2026-12-14
### 🐛  Bug Fixes
- fix iOS Safari PWA headers, install guide, and Web Push [useReq] *(web-pwa)*

### 🚜  Changes
- add live auto-update, meter labels & Power-first UI [useReq] *(service)*
- make HTTP and REST listen host and port configurable [useReq] *(service)*

### 📚  Documentation
- update iOS PWA, nginx auth, and SW header guidance [useReq] *(readme)*
- document http and rest listen configuration sections [useReq] *(readme)*

## [0.2.0](https://github.com/Ogekuri/EastronSDMMonitor/releases/tag/v0.2.0) - 2026-12-14
### ⛰️  Features
- add automatic light/dark theme detection with fallback [useReq] *(web-ui)*
- Add core sensors collector.
- Template renamed.

### 🐛  Bug Fixes
- avoid holding stdout/stderr locks across service dispatch [useReq] *(core)*
  Stop locking io::stdout() and io::stderr() for the full lifetime of core::dispatch() so worker threads echoing syslog records to a TTY stderr never deadlock against the main thread during service mode. Add a POSIX PTY regression test covering service mode with TTY stderr and debug logging enabled, and update WORKFLOW.md and REFERENCES.md.
- serve connections off the accept loop and join every runner [useReq] *(service)*
  Serve each accepted HTTP connection on a detached thread under a total head deadline, so a stalled peer never delays the accept loop, the one-second metrics tick, nor the stop poll (DES-114, REQ-075).
  Make Supervisor::stop_all join every runner thread: a thread exceeding the grace period is reported and awaited instead of being detached (REQ-056).
  Let the capture runner observe the stop token inside the history load and the periodic checkpoint, and add the final History::commit (DES-114).
  Cover the defects with stalled-head, SIGTERM-with-stalled-connections, supervisor-join, and history-stop tests; update WORKFLOW.md and REFERENCES.md.

### 🚜  Changes
- refactor PWA, gauge, history chart, and Web Push [useReq] *(webapp)*
- implement alerting, shared RS-485 bus, debug logging, data-dir [useReq] *(service)*
  Fix openlog(3) identity lifetime UAF, capture periodic checkpoint timer reset, and bounded HTTP request-head line reads.; Add shared per-endpoint ModbusBus serializing meter FC04 and physical alarm FC05 over one persistent TCP session.; Implement alerting thread with four-state symmetric hysteresis, Pushover notifications, RS-485 coil alarm, REST exposure with secret redaction, and web UI hysteresis display.; Add configurable logging:debug and logging:debug-sections lock-free syslog bitmask filtering with live SIGHUP reload.; Add configurable capture:data-dir defaulting to ~/.cache/eastronsdmmonitor with hot reload, plus full isolated HDT test suite and updated SRS/WORKFLOW/REFERENCES.
- realign CTN-001 to CTN-004 with the template provenance [useReq] *(requirements)*
  Declare the four initialization constraints as historical facts of this repository: generated from the GitHub template Ogekuri/GitHub-Template-Rust (commits 83ec88b and c8456a4), identity strings and paths renamed by commit 30ea5fd, launcher kept at scripts/eastronsdmmonitor.sh, skeleton copy kept under src/sdm/.
  Rename the keyword mapping heading to historical template instantiation; identifiers stay stable and no source or test file changes.
- configure ESLint flat config and complete capture tests [useReq] *(lint)*
  Add the self-contained eslint.config.js (DES-125): inlined recommended rule set, browser globals for the embedded status application, Node globals for its JavaScript test; un-ignore the file.
  Complete the test suite: TST-037 VERSION-derived mocked releases, TST-043 cli-usereq-less PATH and failing stub scenarios, TST-055 ESLint run, TST-056 to TST-060 capture coverage (CRC16 check values, calendar-month cutoff, meter list parsing, history shards, RTU reply validation, Node suite of the status application).
  Expose the meter and history leaf modules for unit testing and normalize socket read timeouts to TimedOut.
  Update REQUIREMENTS.md (DES-009, DES-111, DES-125, TST-055 to TST-060), WORKFLOW.md (data-capture-monitoring unit and edges), and REFERENCES.md.
- list the service subcommand in the --help screen [useReq] *(help)*
  Update REQ-001 so the help template lists the 'service' subcommand word under Management Commands after --help, extend REQ-039 to subcommand words, and rewrite assumption A-30 accordingly.
  Add the entry to management::build_help_text (aligned with help_entry, dispatch unchanged) and align the README help block, the golden expected_help() fixture, WORKFLOW.md, and REFERENCES.md.
- add user systemd service mode with supervised threads [useReq] *(service)*
  Add the 'service' subcommand running eastronsdmmonitor as a user-level systemd unit: thread supervisor with four registry slots (http-server and rest-api implemented, data-capture-monitoring and alerting reserved), self-pipe signal handling (SIGHUP configuration reload, SIGUSR1 soft restart, SIGUSR2 hard restart through exit 3, SIGTERM/SIGINT soft stop within a 10 s grace period), exclusive flock PID file under XDG_RUNTIME_DIR, syslog(3) lifecycle logging, and std-only HTTP/1.1 servers serving the embedded dummy JS status application and /api/status with /proc CPU, load, and memory metrics.
  Add scripts/systemctl_install.sh, scripts/systemctl_uninstall.sh, and the unit template scripts/eastronsdmmonitor.service (ExecReload SIGHUP, Restart=on-failure).
  Update REQUIREMENTS.md (PRJ-010..013, CTN-014..015, DES-111..124, REQ-054..086, TST-046..054, A-24..A-30), WORKFLOW.md, and REFERENCES.md.
- regenerate tracked dist artifacts, complete rename-me removal [useReq] *(dist)*
  Regenerate dist/ via scripts/build.sh: the stale githubtemplaterust-0.1.3
  bundle, crate, and sums are replaced by
  eastronsdmmonitor-0.1.3-x86_64-unknown-linux-gnu.tar.gz,
  eastronsdmmonitor-0.1.3.crate, and SHA256SUMS (DES-076..078, DES-110,
  A-20). Remove scripts/rename-me.sh and tests/rename_me.rs and trim the
  DES-029 tracked-script inventory (retires PRJ-010, CTN-014,
  DES-061..069, DES-105..109, TST-033/034/044). SRS adds DES-110 and
  TST-045 for tracked dist/ artifact currency.

### 🎯  Cover Requirements
- add HDT service-mode suite covering TST-046..TST-054 [useReq] *(tests)*
  Add tests/eastronsdmmonitor_service.rs (Generator mode): L0 predicate, constants, and request-parser checks; L3 scenarios driving the deployed binary in 'service' mode under isolated $HOME/$XDG_RUNTIME_DIR with the version check disabled (PID file content and home-cache fallback, SIGTERM/SIGINT exit 0 with PID file removal, SIGHUP reload keeping the previous configuration on invalid files, SIGUSR1 soft restart, SIGUSR2 exit 3, HTTP/REST routes, headers, status document, metrics refresh, second instance exit 2); unit template directives with systemd-analyze verify; install/uninstall scripts against a systemctl shim, systemctl-less PATH, and an opt-in real user-session test.
  Add the unix dev-dependency libc for signal delivery. Existing 58 tests unchanged.

### 📚  Documentation
- document automatic PWA theme and fallback toggle [useReq] *(readme)*
- document PWA UI, nginx proxy, Web Push, gauge, and chart [useReq] *(readme)*


# History

- \[0.2.0\]: https://github.com/Ogekuri/EastronSDMMonitor/releases/tag/v0.2.0
- \[0.3.0\]: https://github.com/Ogekuri/EastronSDMMonitor/releases/tag/v0.3.0
- \[0.4.0\]: https://github.com/Ogekuri/EastronSDMMonitor/releases/tag/v0.4.0
- \[0.5.0\]: https://github.com/Ogekuri/EastronSDMMonitor/releases/tag/v0.5.0

[0.2.0]: https://github.com/Ogekuri/EastronSDMMonitor/releases/tag/v0.2.0
[0.3.0]: https://github.com/Ogekuri/EastronSDMMonitor/compare/v0.2.0..v0.3.0
[0.4.0]: https://github.com/Ogekuri/EastronSDMMonitor/compare/v0.3.0..v0.4.0
[0.5.0]: https://github.com/Ogekuri/EastronSDMMonitor/compare/v0.4.0..v0.5.0
