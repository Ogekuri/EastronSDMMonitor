> [!CAUTION]
> ### 🚨 STRICTLY EXPERIMENTAL — PROOF OF CONCEPT (PRE-ALPHA)
> 
> ![Status: Proof of Concept](https://img.shields.io/badge/Status-Proof_of_Concept-red?style=flat-square) ![Stage: Pre-Alpha](https://img.shields.io/badge/Stage-Pre--Alpha-critical?style=flat-square) ![Maintenance: Personal Use Only](https://img.shields.io/badge/Scope-Personal_Use_Only-important?style=flat-square) ![Issues: Closed](https://img.shields.io/badge/Issues_%26_PRs-Not_Accepted-inactive?style=flat-square)
>
> **PLEASE READ CAREFULLY BEFORE USING THIS SOFTWARE:**
> 
> * **Very Early Stage:** This project is currently a raw **Proof of Concept (PoC)** in a **pre-alpha** state. It is nowhere near production-ready and may contain severe bugs, breaking changes, or incomplete logic.
> * **Personal Use Only:** This repository is developed, maintained, and shared strictly for **personal use**. 
> * **No Support or Feature Requests:** Please **do not** open issues, bug reports, or feature requests. They will not be addressed or accepted at this stage of development.
> * **No Warranty:** This software is provided **"AS IS"**, without warranty of any kind, express or implied. You may use it strictly for **testing and evaluation purposes** at your own sole risk.

# eastronsdmmonitor / sdm (0.6.0)

TODO: Once you have renamed the template using scripts/rename-me.sh, update and complete this README.md following the TODO instructions.

TODO: Update the badges and descriptions in this section to reflect the final application's purpose and functionality, without changing the formatting or structure. Keep the menu sections as they are.

<p align="center">
  <img src="https://img.shields.io/badge/rust-stable-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust stable">
  <img src="https://img.shields.io/crates/v/eastronsdmmonitor?style=flat-square" alt="crates.io">
  <img src="https://img.shields.io/badge/license-GPL--3.0-491?style=flat-square" alt="License: GPL-3.0">
  <img src="https://img.shields.io/badge/platform-Linux-6A7EC2?style=flat-square&logo=terminal&logoColor=white" alt="Platforms">
</p>
<p align="center">
<strong>Eastron SDM Monitor published on crates.io.</strong><br>A Rust CLI and Linux systemd monitoring service for Eastron SDM electrical meters over transparent Modbus RTU-over-TCP gateways. It ships a reverse-proxy-ready multi-device PWA web dashboard with a 270-degree analog power gauge, an interactive stacked historical consumption chart, hysteresis overload alerting (Pushover, RS-485 physical alarm coil, and iOS/browser RFC 8291/8292 background Web Push), a JSON configuration CLI with schema validation and atomic persistence, and self-management commands (<code>--upgrade</code>, <code>--uninstall</code>, <code>--ver</code>).
</p>

<p align="center">
  <a href="#feature-highlights">Feature Highlights</a> |
  <a href="#quick-start">Quick Start</a> |
  <a href="#requirements">Requirements</a> |
  <a href="#users-guide">User's Guide</a> |
  <a href="#acknowledgments">Acknowledgments</a>
</p>

<p align="center">
  🚧 <strong>STAGE:</strong> PRE-ALPHA 📝 - Proof-of-Concept 🏗️ 🚧<br>
  ⚠️ <strong>IMPORTANT NOTICE</strong>: Created with <a href="https://github.com/Ogekuri/PI-useReq"><strong>PI-useReq/pi-usereq</strong></a> 🤖✨ ⚠️
</p>

# Feature Highlights

TODO: Complete this section with a brief, easy-to-read paragraph. It must contain a bulleted list summarizing the main features of the application that provide the greatest value to the user.

- **Published on crates.io**: install with `cargo install eastronsdmmonitor`; the package ships two binaries, `eastronsdmmonitor` (long name) and `sdm` (short name), exposing the identical CLI.
- **Meter acquisition and rolling history** (`sdm service`, `eastronsdmmonitor.service`): polls Eastron SDM meters over shared per-endpoint transparent Modbus RTU-over-TCP sessions, persists binary UTC-day history shards (default `~/.cache/eastronsdmmonitor`), and serves live cached telemetry plus bucketed consumption history.
- **Reverse-proxy-ready multi-device PWA web interface**: serves all embedded PWA assets and same-origin `./api/*` routes from one configurable upstream (default `http://127.0.0.1:18080`, customizable via `http:host` and `http:port`) at root or any subpath, delegating TLS and authentication to nginx and adapting to desktop, tablet/iPadOS, and iPhone/mobile screens with Home-Screen install support.
- **Automatic light/dark theme with header slider and conditional fallback**: a three-option **Auto** / **Light** / **Dark** slider leads the header (selection persisted in `localStorage`); **Auto** follows browser/OS `prefers-color-scheme` with live updates across UI surfaces, PWA `theme-color`/`color-scheme` metadata, the SVG power gauge, and the stacked history chart, **Light** / **Dark** force that theme, and only **Auto** without automatic detection reveals a header **Dark theme** fallback toggle (enabled by default, persisted in `localStorage`).
- **270-degree pressure-gauge analog power dial**: precision SVG dial showing combined active power with green normal, yellow 80% pre-alarm margin, and red alert zones, alert setpoint marker, over-range indicator, and resettable peak-hold needle.
- **Interactive stacked historical consumption bar chart**: per-meter stacked vertical bars defaulting to **Power (W)** with time-window presets (`15m` to `1y`), custom date-time range, pan/live controls, **Power (W)** / **Energy (Wh)** (with visible-series window energy sum and per-source breakdown) and **Linear** / **Log** switching, clickable labeled legend filtering, and drag-brush, mouse-wheel, button, and bucket drill-down zoom.
- **Overload alerting and background Web Push**: rapid-trip and prolonged-tolerance curves with symmetric four-state hysteresis (`normal`, `arming`, `armed`, `disarming`) driving Pushover notifications, an RS-485 physical alarm coil (`0x05`) sharing meter TCP sessions, and RFC 8291/8292 encrypted Web Push alerts (including iPhone/iPad PWA Home-Screen notifications) backed by `webpush.json`.
- **Dual-source version report** (`--ver` / `--version`): installed, latest crates.io, and latest GitHub versions in aligned columns.
- **Automatic new-version check** before every run, throttled by an idle-time cache so no redundant network calls are made; switchable off through the configuration parameter `version_check:disable-version-check`.
- **Self-upgrade** from crates.io (`--upgrade`), forced full re-download (`--force`), or the GitHub `develop` branch (`--develop`).
- **One-command removal** (`--uninstall`) — on non-Linux systems the exact manual command is printed instead.
- **Colored console notifications** (bright green for availability, bright red for errors), hardcoded in the embedded internal color JSON of `src/eastronsdmmonitor/colors.rs`.
- **Configuration CLI** (`--get`, `--set`, `--unset`, `--print`, `--info`, `--print-raw`) with schema validation, default-value pruning, and atomic persistence across `version_check`, `http`, `capture`, `alerting`, `logging`, `auto_update`, and `web_push`.
- **Release automation**: a GitHub release for every version tag and OIDC Trusted Publishing to crates.io for `master` tags.

# Quick Start

TODO: Complete this section with a paragraph with the information needed for the immediate bring-up of the application to simplify first-time use. The described process must follow the flow: Installation -> Configuration -> Execution. Instructions must be clear and simple: OMIT all optional configuration details (which will go in the User's Guide).

1. **Install** the tool from crates.io:

   ```bash
   cargo install eastronsdmmonitor
   ```

2. **Configure** — optional: the application works out of the box with sensible defaults (bright green availability notes, bright red error notes, automatic version check enabled). Customization is described in the [User's Guide](#users-guide).

3. **Execute**:

   ```bash
   eastronsdmmonitor --help
   eastronsdmmonitor --ver
   ```

# Requirements

TODO: Complete this section with a list of prerequisites necessary for installing, configuring, or running the application, including dependencies on third-party applications or external services.

- **Rust toolchain (`cargo`)** — required to install, upgrade, uninstall, or run the tool locally from the repository.
- **`git`** — required only to install the development source with `--develop`, and by the repository tooling scripts.
- **Network access** — outbound HTTPS to `crates.io` (version check, upgrades) and `api.github.com` (latest-release query for the `--ver` report and `--develop` channel). The first local run through `scripts/eastronsdmmonitor.sh` also downloads the locked dependencies once (`cargo fetch --locked`); later runs work offline through `cargo run --frozen`.
- **Linux** — required for `service` mode (`eastronsdmmonitor.service`, `/proc`, POSIX signals, syslog) and for the `--upgrade` and `--uninstall` side effects; on any other platform `--upgrade`/`--uninstall` print a warning and the exact manual command, and `service` exits `1`.
- **Transparent RTU-over-TCP RS-485 gateway(s)** — required to poll Eastron SDM meters (and optionally control an RS-485 physical alarm coil).
- **HTTPS reverse proxy (optional, required for remote access and Web Push)** — such as `nginx` terminating TLS and handling authentication in front of the HTTP/PWA listener (default `http://127.0.0.1:18080`), required by browsers and iOS/iPadOS 16.4+ Home-Screen PWAs for Service Workers and background Web Push notifications.
- **ANSI-capable terminal** — required for colored notifications.

# User's Guide

TODO: Complete this section with a description of detail in depth the installation, execution, and removal mechanisms of the application (Install/Uninstall). Include in this section all advanced configuration and customization aspects not described in the Quick Start.

## Install from crates.io (primary method)

```bash
cargo install eastronsdmmonitor
```

Upgrade and uninstall:

```bash
eastronsdmmonitor --upgrade
cargo uninstall eastronsdmmonitor
```

## Cargo alternative installation

Install through plain cargo from a git source or a local checkout:

```bash
# Install from the development branch of the GitHub repository
cargo install --git https://github.com/Ogekuri/EastronSDMMonitor --branch develop

# Install from a local clone
cargo install eastronsdmmonitor --force --path .
```

## Install and upgrade from GitHub (non-primary development channel)

A dedicated, non-primary distribution channel hosts intermediate and test releases on GitHub: `https://github.com/Ogekuri/EastronSDMMonitor`.

```bash
# Install from the GitHub repository
cargo install --git https://github.com/Ogekuri/EastronSDMMonitor --branch develop

# Upgrade to the head of the GitHub develop branch (`--dev` is an alias of `--develop`)
eastronsdmmonitor --upgrade --dev
eastronsdmmonitor --upgrade --develop

# Forced full re-download and reinstallation variants
eastronsdmmonitor --upgrade --force
eastronsdmmonitor --upgrade --develop --force
```

`--upgrade --dev` and `--upgrade --develop` always install the head of the GitHub `develop` branch. The `--ver` report shows the GitHub release channel in the `Latest @ GitHub` row, which comes from the latest release tag of any branch and can therefore differ from the `develop` head.

## Run locally from the repository

```bash
./scripts/eastronsdmmonitor.sh --help
```

The launcher resolves the repository root and delegates to `cargo run --frozen --manifest-path <root>/Cargo.toml --bin eastronsdmmonitor -- <arguments>`, so the tracked `Cargo.lock` is never rewritten. Because the frozen run is offline, the launcher first probes the local cargo cache (`cargo fetch --frozen`); when a `Cargo.lock` dependency is missing it downloads the locked dependency set once with `cargo fetch --locked` (network access is required only for that download and `Cargo.lock` stays unchanged), and when the download is impossible it prints the recovery command on stderr and exits non-zero. Launcher progress goes to stderr only, so stdout is always the exact CLI output.

## Command reference

The full help screen (printed by `--help` or by running the tool with no arguments):

```text
Usage: eastronsdmmonitor [command] [options] (0.6.0)

Management Commands:
  --upgrade   - Reinstall eastronsdmmonitor on Linux; print manual command elsewhere.
  --uninstall - Uninstall eastronsdmmonitor on Linux; print manual command elsewhere.
  --ver       - Print the eastronsdmmonitor version.
  --version   - Print the eastronsdmmonitor version.
  --help      - Print the full help screen.
  service     - Run the long-running service mode until SIGTERM (systemd: eastronsdmmonitor.service).

Configuration Commands:
  --get       - Print the value at Path as one JSON document.
  --set       - Parse Value into the schema type and persist it at Path.
  --unset     - Restore Path to its schema default and persist atomically.
  --print     - Print current values as a box-drawing tree, whole schema or at Path.
  --info      - Print parameter documentation with defaults, constraints, and examples.
  --print-raw - Print the exact bytes of the configuration JSON file.

Options:
  --dev       - With --upgrade: install from the GitHub development source (alias of --develop).
  --develop   - With --upgrade: install from the GitHub development source.
  --force     - With --upgrade: force full re-download and reinstallation.
```

### Version report (`--ver` / `--version`)

Prints the three-row report with aligned version columns and always refreshes the source queries, bypassing the idle-time gate:

```text
Current Installed  : X1.Y1.Z1
Latest @ crates.io : X2.Y2.Z2
Latest @ GitHub    : X3.Y3.Z3
```

A failed source prints `unknown (<reason>)` in place of the version, with a bright red note naming that source. The GitHub row strips the `v` prefix from the latest release tag.

### `--upgrade` variants (Linux)

| Command | Executed command |
| --- | --- |
| `--upgrade` | `cargo install eastronsdmmonitor` |
| `--upgrade --force` | `cargo install eastronsdmmonitor --force` |
| `--upgrade --develop` | `cargo install --git https://github.com/Ogekuri/EastronSDMMonitor --branch develop` |
| `--upgrade --develop --force` | `cargo install --force --git https://github.com/Ogekuri/EastronSDMMonitor --branch develop` |

Every forced variant executes its non-forced argv with one additional `--force` flag (A-16), and `--upgrade --dev` selects the same argv as `--upgrade --develop`. On non-Linux operating systems nothing is executed: the tool prints a warning and the matching manual command from the table. `--dev` and `--develop` are accepted exclusively as `--upgrade` modifiers; any other combination falls back to the normal dispatch behavior.

### `--uninstall` (Linux)

```bash
eastronsdmmonitor --uninstall
```

Executes `cargo uninstall eastronsdmmonitor` on Linux; on any other platform it prints a warning and the manual command `cargo uninstall eastronsdmmonitor`.

## Configuration

### Configuration file

The global configuration lives at `$HOME/.config/eastronsdmmonitor/config.json`. It is created with the schema defaults on the first configuration command and every update is validated against the schema and persisted atomically (the previous file is preserved if any step fails). No project-local configuration layer exists.

### Configuration schema

| Section | Parameter | Type | Allowed values | Default | Description |
| --- | --- | --- | --- | --- | --- |
| `version_check` | `disable-version-check` | Selection | `no`, `yes` | `no` | Disable the automatic online version check executed before argument parsing; `--ver` and `--version` stay active. |
| `http` | `host` | Host | IPv4, IPv6, or hostname | `127.0.0.1` | Listen address for the unified HTTP/PWA and `/api/*` server; rebinds live on `SIGHUP` when changed. |
| `http` | `port` | Positive integer | `1..65535` | `18080` | TCP listen port for the unified HTTP/PWA and `/api/*` server; rebinds live on `SIGHUP` when changed. |
| `capture` | `devices` | Meters | comma-separated `IP:port/unit[=Label]` entries (`1..247`; optional label 1–64 chars, no commas or control chars) or empty | `""` | Meter addresses, Modbus unit numbers, and optional human-readable labels to poll. |
| `capture` | `poll-seconds` | Positive integer | `1..65535` | `5` | Meter acquisition period in seconds. |
| `capture` | `save-seconds` | Positive integer | `1..65535` | `300` | History disk checkpoint period in seconds. |
| `capture` | `retention-months` | Positive integer | `1..65535` | `12` | Rolling UTC calendar months of raw history retained; data outside the window is automatically purged in memory and on disk (rewriting partial shards and removing emptied or expired `.v1` files). |
| `capture` | `data-dir` | Directory path | absolute path or `~/...` | `~/.cache/eastronsdmmonitor` | Directory storing per-meter UTC-day history shards. |
| `alerting` | `check-seconds` | Positive integer | `1..65535` | `15` | Combined active power evaluation interval in seconds. |
| `alerting` | `threshold-watts` | Positive integer | `1..65535` | `3600` | Combined active power rapid-trip alarm threshold in Watts (10% below the 4000 W utility-meter rapid-trip limit). |
| `alerting` | `hysteresis-seconds` | Non-negative integer | `0..65535` | `60` | Continuous duration in seconds required to arm or disarm the rapid-trip alarm. |
| `alerting` | `prolonged-threshold-watts` | Positive integer | `1..65535` | `3267` | Combined active power prolonged-tolerance threshold in Watts (1% below the 3300 W utility-meter limit). |
| `alerting` | `prolonged-minutes` | Positive integer | `1..65535` | `144` | Prolonged-tolerance countdown before alarm activation in minutes (20% below the 180 min utility-meter tolerance). |
| `alerting` | `prolonged-hysteresis-seconds` | Non-negative integer | `0..65535` | `60` | Continuous duration in seconds required to start or cancel prolonged-tolerance tracking. |
| `alerting` | `pushover-token` | Optional token | non-whitespace string or empty | `""` | Pushover application API token (empty disables Pushover; redacted as `***` in `/api/status`). |
| `alerting` | `pushover-user` | Optional token | non-whitespace string or empty | `""` | Pushover recipient user key (empty disables Pushover; redacted as `***` in `/api/status`). |
| `alerting` | `pushover-priority` | Selection | `-2`, `-1`, `0`, `1`, `2` | `1` | Pushover notification priority (`2` enables emergency retry/expire parameters). |
| `alerting` | `alarm-device` | Device | `IP:port/unit` (`1..247`) or empty | `""` | Physical RS-485 alarm gateway and Modbus unit driven with Write Single Coil (`0x05`). |
| `alerting` | `alarm-coil` | Non-negative integer | `0..65535` | `0` | Modbus coil address controlled on the physical alarm device. |
| `logging` | `debug` | Selection | `no`, `yes` | `no` | Enable `LOG_DEBUG` diagnostic logging to syslog. |
| `logging` | `debug-sections` | Debug sections | `all` or comma-separated `lifecycle,http,rest,capture,modbus,history,alerting,pushover,config,update` | `all` | Enabled syslog debug sections applied live on `SIGHUP`. |
| `auto_update` | `enabled` | Selection | `no`, `yes` | `yes` | Enable automatic live self-updating in service mode (checks crates.io, verifies SHA-256 GitHub Release tarball, defers during active alerts, and restarts cleanly). |
| `auto_update` | `check-seconds` | Positive integer | `60..65535` | `300` | Interval in seconds between automatic release checks in service mode. |
| `auto_update` | `pushover-priority` | Selection | `-2`, `-1`, `0`, `1`, `2` | `0` | Pushover priority for post-update confirmation notifications (`-2` lowest to `2` emergency). |
| `web_push` | `vapid-subject` | VAPID contact URI | `mailto:` address, HTTPS URL, or empty | `""` | Overrides the proxy-derived or default contact after restart. |
| `web_push` | `vapid-private-key-file` | VAPID key file | Absolute path, `~/…`, or empty | `""` | Imports an unencrypted P-256 PKCS#8 DER private key at startup. |

`http:host` accepts IPv4 addresses, bare IPv6 addresses (without brackets), or RFC 1123 hostnames, and `http:port` accepts TCP ports in `1..65535` (default `18080`).

### Alerting thresholds and the utility meter

The alerting defaults assume an Italian residential contract with 3 kW committed power (3.3 kW available power, i.e. the committed power plus the 10% meter tolerance). On the Italian electronic utility meter this contract behaves as follows: draws up to 3.3 kW are unlimited; draws between 3.3 kW and 4 kW (about 121% of the available power) are tolerated for roughly 3 hours before the meter disconnects (the meter display shows overload warnings well before tripping); draws above 4 kW disconnect within about 2 minutes.

The two alerting curves mirror that trip curve with safety margins:

- **Rapid-trip curve** (`threshold-watts`, default `3600` W = 4000 W minus 10%, hysteresis 60 s): warns before entering the zone where the utility meter disconnects within about 2 minutes.
- **Prolonged-tolerance curve** (`prolonged-threshold-watts`, default `3267` W = 3300 W minus 1%, countdown `prolonged-minutes`, default `144` min = 180 min minus 20%): tracks the utility meter's own overload counter (which only counts time above 3.3 kW), so the countdown expiry announces a genuine disconnection risk roughly 36 minutes ahead of the meter. The 1% threshold margin covers the SDM measurement tolerance (see below), and expiry energizes the RS-485 physical alarm relay.

For other contracts, rescale the thresholds to your available power: e.g. a 4.5 kW contract provides 4.95 kW available power with the rapid-trip limit near 6 kW (`threshold-watts` about 5400, `prolonged-threshold-watts` about 4900), and a 6 kW contract provides 6.6 kW available power with the rapid-trip limit near 8 kW (`threshold-watts` about 7200, `prolonged-threshold-watts` about 6530).

Deployment notes for accurate alerting:

- The combined power is the sum of the active-power readings of the configured SDM meters only; loads not behind a sub-meter are invisible to the alerting curves.
- Eastron measurement tolerance is about ±0.5% (SDM220/SDM630/SDM530Y active power) to ±1% (SDM120) of range maximum, and CT-operated variants add the external current-transformer class error.
- With many meters, worst-case reading errors add up linearly; the default margins still cover several SDM120-class meters.

### Meter capture and systemd service

Configure the IP addresses, gateway ports, Modbus unit numbers, and optional human-readable labels (`IP:port/unit=Label`) for your installation, then start the service directly or install the user-level systemd unit (`scripts/systemctl_install.sh`) and open the HTTP/PWA dashboard (default <http://127.0.0.1:18080/>; customizable via `http:host` and `http:port`).

```sh
# Plain IP:port/unit entries or optional =Label suffixes (1–64 trimmed chars, no commas/control chars)
eastronsdmmonitor --set capture:devices "192.168.11.108:1470/1=UPS,192.168.11.109:1470/3=Main"
sdm service

# Reload a running service live (SIGHUP) so device or label edits take effect immediately
systemctl --user reload eastronsdmmonitor.service
```

Each entry in `capture:devices` accepts an optional `=Label` suffix (1–64 trimmed characters, excluding commas and control characters); unlabeled entries continue displaying their raw `IP:port/unit` identifier. Sending `SIGHUP` (`systemctl --user reload eastronsdmmonitor.service`) applies label additions, renames, and removals live without restarting the service or altering history shard identities—updating **Meter Readings** (label as card title with the raw `IP:port/unit` as subtitle) as well as the **Historical Consumption** legend, window breakdown, and bar detail inspector.

The gateway must carry transparent RTU frames over TCP, not Modbus TCP with an MBAP header. Configure the gateway's downstream link to match its meter. The collector reuses one persistent TCP session per endpoint (shared with the RS-485 physical alarm coil when configured), reads supported metrics every five seconds, and reconnects on the next sweep after a transport failure. Use `capture:poll-seconds`, `capture:save-seconds` (default `300`), `capture:retention-months` (default `12`), and `capture:data-dir` (default `~/.cache/eastronsdmmonitor`) to customize collection and storage, and reload a running service live with `SIGHUP` (`systemctl --user reload eastronsdmmonitor.service`). Raw history is restored from `capture:data-dir` at startup, and readings outside the `capture:retention-months` window are automatically purged both in memory and on disk (atomically rewriting partially expired `.v1` shards and deleting emptied or expired `.v1` files on startup, live `SIGHUP` reload, and periodic checkpoints); the dashboard reads only cached telemetry and displays timestamps, transport errors, and additive cross-meter totals.

### Configuration commands

Configuration paths are case-sensitive, colon-separated canonical tokens (`Section`, `Section:Parameter`); the schema defines the `version_check`, `http`, `capture`, `alerting`, `logging`, `auto_update`, and `web_push` sections, and storage prunes default-valued entries so only non-default overrides are written to `config.json`.

| Command | Behavior |
| --- | --- |
| `--get <Path>` | Prints the resolved value as one valid JSON document on stdout. |
| `--set <Path> <Value>` | Parses `Value` into the schema type, validates, and persists atomically. |
| `--unset <Path>` | Restores the targeted parameter or section to its schema default. |
| `--print [Path]` | Renders current values as a box-drawing tree with `[Path: <canonical path>]` section headings. |
| `--info [Path]` | Renders per-parameter type, constraints, description, default, and shell-valid `--set` / `--unset` examples. |
| `--print-raw` | Writes the exact bytes of the configuration JSON file to stdout. |

Examples:

```bash
eastronsdmmonitor --print
eastronsdmmonitor --info
eastronsdmmonitor --print-raw

# Read, change, and restore the automatic version-check switch.
eastronsdmmonitor --get version_check:disable-version-check
eastronsdmmonitor --set version_check:disable-version-check yes
eastronsdmmonitor --unset version_check:disable-version-check

# Customize the unified HTTP/PWA and /api/* listen endpoint (applied live on SIGHUP) and restore defaults.
eastronsdmmonitor --set http:host 0.0.0.0
eastronsdmmonitor --set http:port 8080
eastronsdmmonitor --get http
eastronsdmmonitor --unset http
```

On any configuration failure the tool exits with code `1`, prints a diagnostic on stderr, and emits nothing on stdout.

### Notification colors (hardcoded)

Notification colors are not configurable. All colors live in one embedded internal JSON document (`COLOR_CONFIG_JSON`) inside `src/eastronsdmmonitor/colors.rs`:

- `notifications` assigns the new-version color `bright_green` (ANSI SGR 92) and the error color `bright_red` (ANSI SGR 91).
- `palette` maps every color token to its ANSI SGR prefix: `bright_green` (92), `bright_red` (91), `bright_yellow` (93), `bright_blue` (94), `bright_magenta` (95), `bright_cyan` (96), `bright_white` (97).

Both colors drive the version-check notifications; no CLI option, configuration parameter, or environment variable can alter them. Likewise the version-check endpoint, timeout, and idle-delays are hardcoded and are not part of the configuration schema.

## Web interface (PWA) and reverse-proxy deployment

In `service` mode, the supervisor runs four slots (`http-server`, `data-capture-monitoring`, `alerting`, `auto-update`), with `http-server` binding a single unified loopback listener (default `http://127.0.0.1:18080`). The listen address and port can be customized via `http:host` and `http:port` and are rebound live on `SIGHUP` when changed. This single-socket listener distributes all embedded web assets and delegates all same-origin `/api/*` requests directly to the internal REST handler without standalone wildcard CORS headers, so remote access through a reverse proxy requires only one upstream (default `http://127.0.0.1:18080`). All frontend assets, Service Worker registration (`./sw.js`), Web App Manifest (`./manifest.webmanifest`), and API calls (`./api/status`, `./api/history`, `./api/push/*`) use strictly relative paths with `credentials: "same-origin"`, working unchanged at either the domain root (`/`) or a subpath (such as `/sdm/`).

### Deploying behind nginx (TLS and authentication delegated to nginx)

TLS termination and user authentication (for example `auth_basic`, `auth_request`, or OIDC/SSO middleware) belong in `nginx`. Forward `Host`, `X-Forwarded-Host`, and `X-Forwarded-Proto` so the backend derives its public `https://<host>` VAPID contact claim when `web_push:vapid-subject` is empty. When nginx returns `HTTP 401` or `403`, the web app displays an authentication banner with a **Reload & Sign In** button rather than failing with script errors.

Root deployment (`https://monitor.example.com/`):

```nginx
server {
    listen 443 ssl http2;
    server_name monitor.example.com;

    ssl_certificate     /etc/letsencrypt/live/monitor.example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/monitor.example.com/privkey.pem;

    # Delegate authentication to nginx (HTTP Basic Auth, auth_request, or SSO).
    auth_basic "Eastron SDM Monitor";
    auth_basic_user_file /etc/nginx/htpasswd-sdm;

    # Allow iOS Safari LinkPresentation and SpringBoard to fetch non-sensitive PWA manifest and icons cleanly under HTTP Basic Auth.
    location ~ ^/(manifest\.webmanifest|apple-touch-icon(-precomposed)?\.png|favicon\.ico|icons/) {
        auth_basic off;
        proxy_pass http://127.0.0.1:18080;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-Host $http_host;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    }

    location / {
        proxy_pass http://127.0.0.1:18080;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-Host $http_host;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_buffering off;
    }
}
```

Subpath deployment (`https://monitor.example.com/sdm/`):

```nginx
location = /sdm {
    return 301 $scheme://$http_host/sdm/;
}

# Allow iOS Safari LinkPresentation and SpringBoard to fetch non-sensitive PWA manifest and icons cleanly under HTTP Basic Auth.
location ~ ^/sdm/(manifest\.webmanifest|apple-touch-icon(-precomposed)?\.png|favicon\.ico|icons/) {
    auth_basic off;
    rewrite ^/sdm/(.*)$ /$1 break;
    proxy_pass http://127.0.0.1:18080;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Host $http_host;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
}

location /sdm/ {
    # Delegate authentication to nginx (HTTP Basic Auth, auth_request, or SSO).
    auth_basic "Eastron SDM Monitor";
    auth_basic_user_file /etc/nginx/htpasswd-sdm;

    # Trailing slash strips /sdm/ so upstream receives /, /sw.js, /api/*, etc.
    proxy_pass http://127.0.0.1:18080/;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Host $http_host;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_buffering off;
}
```

When using HTTP Basic Auth (`auth_basic`) with iOS Home Screen PWAs, allow unauthenticated access (`auth_basic off;`) for the non-sensitive static PWA metadata and icon routes (`/manifest.webmanifest`, `/apple-touch-icon.png`, `/apple-touch-icon-precomposed.png`, `/favicon.ico`, `/icons/`) — or use cookie/SSO authentication — so iOS Safari LinkPresentation and SpringBoard can load the custom app icon and web manifest cleanly while all HTML, JS, Service Worker, and `/api/*` endpoints remain authenticated.

`/sw.js` is served with `Service-Worker-Allowed: /` and `Cache-Control: no-store`, while static icon assets carry `Cache-Control: public, max-age=86400, immutable` and API responses carry `Cache-Control: no-store`.

### Multi-device PWA layout and iPhone / iPad installation

The web app classifies the client runtime (`desktop`, `tablet` including iPadOS, `mobile` including iPhone), standalone PWA mode, and screen orientation, adapting its layout automatically: desktop and tablet screens show multi-column telemetry cards, while phones switch to a compact bottom navigation bar (**Dashboard**, **History**, **Meters**, **System**) with iOS safe-area padding (`viewport-fit=cover`), `black-translucent` status bar styling, and opaque `apple-touch-icon` icons (`180x180`, `167x167`, `152x152`).

Apple iOS and iPadOS (`16.4+`, including iOS 26) deliver background Web Push notifications only to PWAs installed on the Home Screen; inside normal Safari tabs, **Enable Push** remains disabled and the **Alerting & Background Push** card shows inline installation steps alongside a **How to Install** button (in addition to the top install guide banner):

1. Open your HTTPS nginx URL in **Safari** on iPhone or iPad.
2. Tap **•••** or the **Share** button in the Safari toolbar, then choose **Add to Home Screen**.
3. Verify **Open as Web App** is enabled and confirm **SDM Monitor**.
4. Launch **SDM Monitor** from the Home Screen icon so it opens in standalone PWA mode.
5. In the **Alerting & Background Push** card, tap **Enable Push**, allow OS notifications, and tap **Send Test Alert** to verify end-to-end delivery.

#### iOS PWA troubleshooting

- **Home Screen icon shows a fallback monogram letter (e.g., `S`)**: behind reverse-proxy `auth_basic` or SSO, iOS Safari LinkPresentation and SpringBoard fetch icons and the manifest without prompting for credentials. Verify unauthenticated `HTTP 200` responses with `Content-Type: image/png` on `/apple-touch-icon.png` and `/icons/apple-touch-icon-180.png` (and `HTTP 200` on `/manifest.webmanifest`), for example via `curl -I`. Once the reverse-proxy rules are fixed, remove the old Home Screen icon, clear Safari website data for the host (**Settings > Apps > Safari > Advanced > Website Data**), and re-add the app to the Home Screen.
- **iOS 26 standalone PWA Liquid Glass status-bar edge blur**: on iOS 26, standalone Home Screen web apps exhibit a native Liquid Glass blur along the top status-bar edge. This is built-in iOS 26 system chrome behavior rather than an application defect; SDM Monitor mitigates it with an opaque sticky header and extra top safe-area clearance in standalone iOS mode, and the blur can only be fully disabled system-wide via **Settings > Accessibility > Display & Text Size > Reduce Transparency**.

### Automatic light/dark theme and fallback toggle

The PWA automatically matches your browser or OS appearance and updates live without a page reload:

- **Header theme slider**: a three-option **Auto** / **Light** / **Dark** segmented control is the first control of the header and defaults to **Auto**. Selecting **Light** or **Dark** forces that theme until the slider returns to **Auto**, a persisted forced selection is applied to the root element and theme metadata before first paint (no theme flash), and the selection is saved in browser `localStorage` (`eastronsdm_theme_mode`) on a best-effort basis and restored at the next startup.
- **Automatic detection** (slider on **Auto**): follows `prefers-color-scheme` (`light` or `dark`) from first paint (via CSS `@media (prefers-color-scheme: light)` to avoid theme flash) and listens for live OS/browser theme changes, keeping CSS colors, the 270-degree SVG power gauge, the stacked historical chart, and PWA `<meta name="theme-color">` (`#0b1120` dark / `#f1f5f9` light) and `<meta name="color-scheme">` metadata in sync.
- **Conditional fallback toggle**: while the slider is on **Auto** and the browser does not support automatic `prefers-color-scheme` detection, a **Dark theme** checkbox appears in the header, enabled by default; it stays hidden while **Light** or **Dark** is forced. Switching it updates the full dashboard and SVG visualizations immediately and saves the preference in browser `localStorage` (`eastronsdm_fallback_dark_theme`) on a best-effort basis (defaulting safely to dark if storage is unavailable).

### Background Web Push alerts (RFC 8291 / RFC 8292) and `webpush.json`

Background Web Push works independently of Pushover (both can run simultaneously or individually). On every confirmed overload alert transition — and after a completed automatic service self-update — the service signs an RFC 8292 ES256 VAPID JWT and encrypts the notification payload with RFC 8291 `aes128gcm` before submitting it to each subscribed push endpoint:

- **Alert armed**: displays a high-urgency OS notification (`Power Alert ARMED`) with current load, threshold, and timestamp, and sets the Home-Screen app badge to `1` where supported.
- **Alert recovered**: displays a recovery notification (`Power Alert Recovered`) reporting current load and armed duration, and clears the app badge (`0`).
- **Auto-update completed**: once the service reaches the running state after an automatic live self-update, displays a normal-urgency confirmation notification (`eastronsdmmonitor Updated`) reporting the previous and active versions, release target, and restart mode (`systemd` or `exec`) without altering the alert app badge; sent independently of Pushover configuration.
- **Test notification**: the dashboard's **Send Test Alert** control posts `./api/push/test` with an empty JSON body, so the high-urgency test notification (`Eastron SDM Monitor — Test Alert`) reaches every registered subscriber rather than the current device only; when both Pushover credentials are configured the same request also delivers a Pushover `*** Test Notification ***` message (skipped when either credential is empty), and the control reports the outcome of both channels.
- **Automatic cleanup**: expired subscriptions returning `HTTP 404` or `410` are pruned automatically without failing the alerting or auto-update runners; tapping a notification focuses or opens the dashboard.
- **Key and subscription storage**: the service reuses its saved VAPID keypair or generates one on first use. It atomically persists the active keypair and up to 64 validated HTTPS subscriptions (rejecting private and loopback hosts) with `0600` permissions at `$HOME/.config/eastronsdmmonitor/webpush.json`.
- **Redacted telemetry**: `/api/status` (`application.alerting.web_push`) and syslog debug logs never expose VAPID private keys, subscription endpoints, `p256dh` keys, or `auth` secrets — only `enabled`, `subscription_count`, `last_outcome`, `last_sent_at`, and `last_error`.

The Web Push badge shows the service status and the number of registered push subscriptions, for example `Web Push: enabled (2 subscribed)`. It updates as devices register, unregister, or are removed after delivery failures for expired subscriptions.

Set either VAPID override through the configuration CLI and restart the service to apply it.

```bash
eastronsdmmonitor --set web_push:vapid-subject 'mailto:alerts@example.com'
eastronsdmmonitor --set web_push:vapid-private-key-file '~/.config/eastronsdmmonitor/vapid-key.der'
systemctl --user restart eastronsdmmonitor.service
```

To import an existing P-256 PEM key, convert it to unencrypted PKCS#8 DER and restrict access to the output file.

```bash
umask 077
openssl pkcs8 -topk8 -nocrypt -outform DER -in vapid-key.pem -out vapid-key.der
```

The key file must be readable by the service user. The service derives the public key from the imported key and reports a startup error if it cannot load the override. Changing the contact keeps existing subscriptions. Changing the public key clears subscriptions registered with the previous key. Refresh the dashboard and disable and re-enable Push on each affected device to register with the new key. Unsetting the key file setting keeps the active key saved in `webpush.json`.

### 270-degree analog power gauge

The **Active Power Gauge** renders live combined active power across all configured meters as an industrial 270-degree pressure-gauge SVG dial (`-135°` to `+135°`) whose full scale rounds cleanly to at least `1.35×` `alerting:threshold-watts` (default threshold `3600 W`), paired with a red setpoint triangle marker, an inset digital readout, and four KPI tiles (**Live Load**, **Alert Setpoint**, **Warning Margin**, **Peak Hold**):

- **Green zone (`NORMAL`)**: load below 80% of `alerting:threshold-watts`.
- **Yellow warning margin (`PRE-ALARM`)**: load between 80% and 100% of `alerting:threshold-watts` (or while the hysteresis state machine is `arming`).
- **Red alert zone (`ALERT` / `OVER RANGE`)**: load at or above 100% of `alerting:threshold-watts` (or while `armed`), clamping the needle at full scale with an `OVER RANGE` readout when load exceeds dial maximum.
- **Peak-hold**: a dashed orange secondary needle records the session's highest observed load and can be zeroed back to the current reading with **Reset Peak**.

### Interactive stacked historical consumption chart

The **Historical Consumption** card plots per-meter stacked vertical bars from `./api/history` (auto-refreshed every 30 seconds while **● Live** is active):

- **Time windows and navigation**: select quick presets (`15m`, `1h`, `6h`, `24h`, `7d`, `30d`, `90d`, `1y`), step backward or forward with **‹ Prev** / **Next ›**, return to real time with **● Live**, or enter an exact **From** / **To** range and click **Apply Range**.
- **Metric and scale switching**: defaults to **Power (W)** (`W`/`kW`, overlaying a dashed red alert threshold line and showing live per-meter power in the legend while **● Live** is active) and switches to **Energy (Wh)** (`Wh`/`kWh`, automatically falling back to trapezoidal active-power integration when coarse meter energy counters yield zero delta), which displays the active window's combined energy sum together with a per-source breakdown across visible series; toggle the Y-axis between **Linear** and **Log** (`log10(1 + value)`) scales.
- **Bucket granularity, meter labels, and legend filtering**: leave **Bucket** on `Auto` (clean durations clamped to at most 360 buckets) or choose `1 min`, `5 min`, `15 min`, `1 hour`, or `1 day`; configured meter labels from `capture:devices` appear in the legend pills, **Energy (Wh)** per-source breakdown, and bar detail inspector (updating live after `SIGHUP`), and clicking any legend pill toggles that meter's visibility and recalculates totals immediately.
- **Zoom and bar inspection**: click **＋** / **－** / **Reset**, click-and-drag (or single-finger touch-drag) across the plot to brush-select a detail window, or scroll with the mouse wheel anchored at the cursor (down to a 60-second span, refetching higher-resolution buckets from the server); hover or tap any bar for a per-meter breakdown and click **Zoom into bucket** to drill into that interval.

### HTTP and REST endpoints

All routes below are served by the unified `http-server` listener (default `http://127.0.0.1:18080`, configured via `http:host` and `http:port`), which rebinds live on `SIGHUP` when updated and serves same-origin `/api/*` endpoints without standalone wildcard CORS headers. Request heads and POST bodies are each bounded to 16 KiB (`HTTP 413` when exceeded).

| Method | Route | Purpose |
| --- | --- | --- |
| `GET`, `HEAD` | `/`, `/index.html`, `/styles.css`, `/app.js`, `/manifest.webmanifest` | Embedded PWA application shell and Web App Manifest (`Cache-Control: no-store`). |
| `GET`, `HEAD` | `/sw.js` | Progressive Web App Service Worker (`Service-Worker-Allowed: /`, `Cache-Control: no-store`). |
| `GET`, `HEAD` | `/favicon.ico`, `/apple-touch-icon.png`, `/apple-touch-icon-precomposed.png`, `/icons/*` | Pre-rendered SVG/PNG/ICO app, iOS touch, maskable PWA, and notification badge icons (`Cache-Control: public, max-age=86400, immutable`). |
| `GET`, `HEAD` | `/api/status` | Live status JSON (`application`, `threads`, `time`, `system`), including cached meter snapshots, redacted configuration, and alerting/Web Push state. |
| `GET`, `HEAD` | `/api/history` | Bucketed per-meter consumption (`?from=<epoch>&to=<epoch>&bucket=<auto\|sec>`), returning energy (`Wh`), average/peak power (`W`), and available history bounds. |
| `GET`, `HEAD` | `/api/push/vapid-public-key` | Returns the base64url P-256 VAPID public key and active subscription count. |
| `POST` | `/api/push/subscribe` | Validates and stores a browser/PWA `PushSubscription` JSON payload in `webpush.json`. |
| `POST` | `/api/push/unsubscribe` | Removes a stored push subscription matching `{"endpoint": "..."}`. |
| `POST` | `/api/push/test` | Broadcasts a high-urgency test notification to every registered Web Push subscriber (the request body is ignored; there is no per-endpoint targeting) and, when both `alerting:pushover-token` and `alerting:pushover-user` are set, a Pushover `*** Test Notification ***` message; the JSON response reports the Web Push counts (`sent`, `pruned`, `failed`, `subscription_count`, `error`) and the Pushover outcome (`pushover.configured`, `pushover.sent`, `pushover.error`). |

# Documentation

TODO: Complete this section with all information that cannot be placed in the other sections due to requirement incompatibilities (e.g., architectural notes, design, etc.). Information must be well-organized into logical sub-sections (H2, H3), in the most appropriate order and following documentation best practices.

## Automatic version check

On every invocation the tool runs an online new-version check **before** argument parsing. The check is throttled by an idle-time cache:

- Cache file: `$HOME/.cache/eastronsdmmonitor/check_version_idle-time.json`.
- The HTTPS request to `https://crates.io/api/v1/crates/eastronsdmmonitor` runs only when the cache file is absent or the cached idle-time has elapsed (2-second timeout).
- A successful check refreshes the cache with a 3600-second idle-delay; a failed check (HTTP 429, 503, timeout, network error) reports a bright red error note and backs off with an 86400-second idle-delay.
- Setting `version_check:disable-version-check` to `yes` skips the automatic check entirely (no request, no cache write); an absent or malformed configuration file keeps the check enabled.
- `--ver` and `--version` bypass the gate and always query both sources (the crates.io API and `https://api.github.com/repos/Ogekuri/EastronSDMMonitor/releases/latest`), regardless of the switch.

## Repository tooling scripts

| Script | Purpose |
| --- | --- |
| `scripts/eastronsdmmonitor.sh` | Local-run launcher delegating to `cargo run --frozen --manifest-path <root>/Cargo.toml --bin eastronsdmmonitor -- <arguments>`; prefetches the locked dependencies with `cargo fetch --locked` when the cargo cache is incomplete and reports the recovery command otherwise. |
| `scripts/build.sh` | Pre-built distribution packager: cleans the generated state, removes stale `target/package/*.crate`, runs `cargo build --release` and `cargo package --no-verify`, and assembles `dist/` with the bundle archive `eastronsdmmonitor-<version>-<triple>.tar.gz` (`bin/eastronsdmmonitor`, `bin/sdm`, `README.md`, `LICENSE`), the `.crate` archive, and `SHA256SUMS`. |
| `scripts/clean.sh` | Removes every repository-internal execution-generated temporary artifact, restores the canonical startup state, and preserves the tracked `dist/` build artifacts. |
| `scripts/pre-release-check.sh` | Fail-fast release verification (shell syntax, `cargo check --all-targets`, `cargo test`, out-of-tree build, artifact validation) with baseline-guarded cleanup. |
| `scripts/systemctl_install.sh` | Renders `scripts/eastronsdmmonitor.service` with the resolved binary path, installs it into `$HOME/.config/systemd/user/`, and enables/restarts the user unit. |
| `scripts/systemctl_uninstall.sh` | Stops, disables, removes `$HOME/.config/systemd/user/eastronsdmmonitor.service`, reloads systemd, and clears failed state (idempotent when absent). |
| `scripts/rename-me.sh` | One-shot template instantiation: renames a copy of the template across file contents, filenames, and paths. |

`scripts/clean.sh` removes every `target/` directory at any depth, the `*.profraw` coverage raw data files, and the `lcov.info`, `cobertura.xml`, and `tarpaulin-report.html` coverage reports, preserving the `dist/` distribution directory with its tracked build artifacts. It is idempotent (absent targets are a successful no-op), never touches tracked files, untracked user files, `$HOME` application data, and never runs destructive git commands.

```bash
# Remove all execution-generated temporary artifacts
./scripts/clean.sh

# Build from the canonical cleaned state (also via clean.sh)
./scripts/build.sh
```

## Release automation

For every canonical version tag `vX.Y.Z` the release workflow (`.github/workflows/release-cargo.yml`) builds the pre-built distribution artifacts from the repository tree at the tagged commit through `scripts/build.sh` (the only build step), publishes `dist/` as a workflow artifact, and attaches every `dist/` file (bundle archive, `.crate` archive, `SHA256SUMS`) to the GitHub release for the direct GitHub distribution; when the tag belongs to `master`, the same source tree is published to crates.io through OIDC Trusted Publishing (`cargo publish` with the `id-token: write` permission). No pre-release check script runs inside the workflow; runners are pinned to `ubuntu-24.04` and every JavaScript action is pinned to a Node24-or-later major version.

## Using this repository as a template

This repository doubles as the GitHub template [`Ogekuri/EastronSDMMonitor`](https://github.com/Ogekuri/EastronSDMMonitor) for new Rust applications. Template initialization extracts a skeleton bundle into the working directory and resolves seven keywords (`%AUTHOR%`, `%DESCRIPTION%`, `%PROGRAM%`, `%SHORTNAME%`, `%SRCDIR%`, `%OWNER%`, `%REPOSITORY%`) across the repository files, then renames the skeleton script and module directories to the substituted names. The copied template is then instantiated under its final identity with `scripts/rename-me.sh`, which replaces the template identity strings across file contents, filenames, and paths and removes itself after a successful rename. The full procedure is specified in `usereq/docs/REQUIREMENTS.md`.

## Development and testing

```bash
# Run the unit-test suite
cargo test

# Run the heavy repository-tooling sandbox tests
cargo test -- --ignored

# Lint the embedded JavaScript (self-contained flat config eslint.config.js; ESLint 9 or later)
eslint src tests

# Full release-readiness verification (fail-fast, leaves no artifacts; its static phase runs ESLint over src and tests)
./scripts/pre-release-check.sh
```

The test suite covers the help screen, version report, management-command argv variants, the gated version check and its cache, the configuration CLI and renderer, the release-workflow contract, the repository scripts, the packaging metadata, meter list and optional label parsing, Modbus RTU transaction validation, reading history and bucketed consumption queries, the capture runner against a scripted two-unit gateway, overload alerting hysteresis, Pushover and RS-485 physical alarm control, RFC 8291/8292 Web Push signing/encryption/storage, live service auto-update verification, reverse-proxy HTTP/REST endpoints, the multi-device PWA status application (29 Node subtests in `tests/status_application.test.js` covering reverse-proxy auth, analog gauge, stacked history chart with default Power (W) view and Energy (Wh) window sum breakdown, live meter label updates, zoom, iOS install guide, Web Push controls, and automatic light/dark theme with header slider and conditional fallback toggle, executed by Node when installed), and the ESLint flat configuration (skipped when ESLint is not installed).

# License

TODO: Review all information regarding the application's usage license.

This project is licensed under the **GNU General Public License v3.0 only** (SPDX identifier `GPL-3.0-only`), as declared in `Cargo.toml`. The full license text is available in the [`LICENSE`](LICENSE) file.

Copyright (c) Francesco Rolando.

# Acknowledgments

TODO: Complete with acknowledgments to the authors of the projects/programs from which the application was derived and/or drew inspiration.

- **[Rust](https://www.rust-lang.org/)** and **[Cargo](https://doc.rust-lang.org/cargo/)** — the language and the packaging and distribution backbone of this template.
- **[PI-useReq](https://github.com/Ogekuri/PI-useReq)** — the requirement-driven agentic workflow used to specify, implement, and document this repository.
- **[Shields.io](https://shields.io)** — for the README badges.
