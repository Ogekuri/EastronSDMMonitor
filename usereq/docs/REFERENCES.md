# Files Structure
```
.
└── src
    ├── bin
    │   └── sdm.rs
    ├── eastronsdmmonitor
    │   ├── colors.rs
    │   ├── config.rs
    │   ├── config_render.rs
    │   ├── core.rs
    │   ├── management.rs
    │   ├── mod.rs
    │   ├── service
    │   │   ├── alerting.rs
    │   │   ├── auto_update.rs
    │   │   ├── bus.rs
    │   │   ├── capture.rs
    │   │   ├── history.rs
    │   │   ├── http.rs
    │   │   ├── lifecycle.rs
    │   │   ├── meter.rs
    │   │   ├── mod.rs
    │   │   ├── pid_file.rs
    │   │   ├── pushover.rs
    │   │   ├── rest_api.rs
    │   │   ├── signal_hub.rs
    │   │   ├── supervisor.rs
    │   │   ├── syslog.rs
    │   │   ├── system_metrics.rs
    │   │   ├── web
    │   │   │   ├── app.js
    │   │   │   └── sw.js
    │   │   ├── web_app.rs
    │   │   └── web_push.rs
    │   └── version_check.rs
    ├── lib.rs
    ├── main.rs
    └── sdm
        ├── core.rs
        └── main.rs
```

# sdm.rs | Rust | 18L | 1 symbols | 0 imports | 14 comments
> Path: `src/bin/sdm.rs`

## Definitions

### fn `fn main()` `priv` (L16-18)
- @brief Execute the `sdm` CLI with the process arguments.
- @details Delegates to `eastronsdmmonitor::core::run`; the process never
returns from this function because it terminates through
`std::process::exit` with the dispatch exit code.
- @return Never returns normally; the process exit status is the CLI exit code.
- @satisfies DES-003 REQ-048

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`main`|fn|priv|16-18|fn main()|


---

# colors.rs | Rust | 87L | 6 symbols | 2 imports | 46 comments
> Path: `src/eastronsdmmonitor/colors.rs`

## Imports
```
use std::sync::OnceLock;
use serde_json::{Map, Value};
```

## Definitions

- const `pub const COLOR_CONFIG_JSON: &str = "{\n  \"notifications\": {\n    \"new_version_color\": \"bright_green\",\n    \"error_color\": \"bright_red\"\n  },\n  \"palette\": {\n    \"bright_green\": \"\\u001b[92m\",\n    \"bright_red\": \"\\u001b[91m\",\n    \"bright_yellow\": \"\\u001b[93m\",\n    \"bright_blue\": \"\\u001b[94m\",\n    \"bright_magenta\": \"\\u001b[95m\",\n    \"bright_cyan\": \"\\u001b[96m\",\n    \"bright_white\": \"\\u001b[97m\"\n  }\n}";` (L25)
### struct `pub struct NotificationColors` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L32-37)
- @brief ANSI SGR prefix wrapping the new-version availability notification (REQ-012).
- @brief ANSI SGR prefix wrapping the error notification (REQ-014).

### fn `pub fn color_config() -> &'static Value` (L46-50)

- const `static CONFIG: OnceLock<Value> = OnceLock::new();` `priv` (L47)
### fn `pub fn palette() -> &'static Map<String, Value>` (L60-73)

### fn `pub fn notification_colors() -> NotificationColors` (L73-82)
- @brief Resolve the hardcoded ANSI prefixes for notifications.
- @details Selects `palette` entries through the `notifications`
assignment of the embedded JSON document (REQ-041); hardcoded
values need no I/O and cannot fail (REQ-026). Complexity: O(1).
- @return `NotificationColors` holding the `new_version_color` and
`error_color` ANSI SGR prefix strings.
- @satisfies REQ-026 REQ-040 REQ-041

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`COLOR_CONFIG_JSON`|const|pub|25||
|`NotificationColors`|struct|pub|32-37|pub struct NotificationColors|
|`color_config`|fn|pub|46-50|pub fn color_config() -> &'static Value|
|`CONFIG`|const|priv|47||
|`palette`|fn|pub|60-73|pub fn palette() -> &'static Map<String, Value>|
|`notification_colors`|fn|pub|73-82|pub fn notification_colors() -> NotificationColors|


---

# config.rs | Rust | 1893L | 102 symbols | 9 imports | 568 comments
> Path: `src/eastronsdmmonitor/config.rs`

## Imports
```
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use serde_json::{Map, Value};
use super::management::PROGRAM_NAME;
```

## Definitions

- const `pub const CONFIG_DIR_SEGMENTS: [&str; 2] = [".config", PROGRAM_NAME];` (L40)
- @brief Global configuration directory segments relative to `$HOME`.
- @details Resolves to `$HOME/.config/eastronsdmmonitor` (CTN-008).
- const `pub const CONFIG_FILE_NAME: &str = "config.json";` (L43)
- @brief Global configuration JSON file name.
- const `pub const VERSION_CHECK_SECTION_TOKEN: &str = "version_check";` (L46)
- @brief Canonical token of the version-check schema section.
- const `pub const DISABLE_VERSION_CHECK_PARAM_TOKEN: &str = "disable-version-check";` (L49)
- @brief Canonical token of the automatic-check suppression parameter.
- const `pub const DISABLE_VERSION_CHECK_ENUM: &[&str] = &["no", "yes"];` (L52)
- @brief Ordered allowed values of the suppression parameter (Selection, REQ-042).
- const `pub const DISABLE_VERSION_CHECK_ENABLED_VALUE: &str = "yes";` (L55)
- @brief Enum token suppressing the automatic online check (REQ-043).
- const `pub const DISABLE_VERSION_CHECK_DEFAULT_VALUE: &str = "no";` (L58)
- @brief Schema default keeping the automatic online check enabled (REQ-042).
- const `pub const DEFAULT_HTTP_HOST: &str = "127.0.0.1";` (L61)
- @brief Default HTTP/PWA server listen host (`http:host`, CTN-015, REQ-130).
- const `pub const DEFAULT_HTTP_PORT: &str = "18080";` (L64)
- @brief Default HTTP/PWA server listen port (`http:port`, CTN-015, REQ-130).
- const `pub const DEFAULT_DATA_DIR: &str = "~/.cache/eastronsdmmonitor";` (L67)
- @brief Default history database directory path (`capture:data-dir`, REQ-098).
- const `pub const DEFAULT_PEAK_HOLD_SECONDS: &str = "600";` (L70)
- @brief Default sliding peak-hold lookback window in seconds (`capture:peak-hold-seconds`, REQ-155).
- const `pub const PUSHOVER_PRIORITY_ENUM: &[&str] = &["-2", "-1", "0", "1", "2"];` (L73)
- @brief Ordered allowed values of `alerting:pushover-priority` (REQ-103).
- const `pub const DEBUG_ENABLED_ENUM: &[&str] = &["no", "yes"];` (L76)
- @brief Ordered allowed values of `logging:debug` (REQ-111).
- const `pub const DEBUG_SECTION_TOKENS: [&str; 10] = [` (L79)
- @brief Canonical section tokens accepted by `logging:debug-sections` (REQ-111).
- const `pub const AUTO_UPDATE_SECTION_TOKEN: &str = "auto_update";` (L93)
- @brief Canonical token of the live auto-update schema section (REQ-134).
- const `pub const AUTO_UPDATE_ENABLED_ENUM: &[&str] = &["no", "yes"];` (L96)
- @brief Ordered allowed values of `auto_update:enabled` (REQ-134).
- const `pub const DEFAULT_AUTO_UPDATE_ENABLED: &str = "yes";` (L99)
- @brief Schema default keeping live auto-update enabled (REQ-134).
- const `pub const DEFAULT_AUTO_UPDATE_CHECK_SECONDS: &str = "300";` (L102)
- @brief Schema default check interval in seconds for `auto_update:check-seconds` (REQ-134).
- const `pub const MIN_AUTO_UPDATE_CHECK_SECONDS: u16 = 60;` (L105)
- @brief Minimum allowed interval in seconds for `auto_update:check-seconds` (REQ-134).
- const `pub const DEFAULT_AUTO_UPDATE_PUSHOVER_PRIORITY: &str = "0";` (L108)
- @brief Schema default Pushover priority for `auto_update:pushover-priority` (REQ-134).
- const `pub const MAX_METER_LABEL_CHARS: usize = 64;` (L111)
- @brief Maximum character length of an optional meter label in `capture:devices` (REQ-087).
### struct `pub struct ParamSpec` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L118-129)
- @brief Canonical CLI path token of the parameter.
- @brief Schema type label rendered in `--info` headings.

### impl `impl ParamSpec` `priv` (L131-195)
- @brief Render the constraints fragment placed after the type label.
- @details Maps each parameter type label to its canonical constraint summary.
- @return Constraint summary, for example `2 allowed values`.
- fn `pub fn constraints(&self) -> String` (L135-157)
  - @brief Render the constraints fragment placed after the type label.
  - @details Maps each parameter type label to its canonical constraint summary.
  - @return Constraint summary, for example `2 allowed values`.
- fn `pub fn allowed_values(&self) -> String` (L161-167)
  - @brief Render the comma-separated list of allowed values.
  - @return Allowed values joined by `, `.
- fn `pub fn allows(&self, value: &str) -> bool` (L172-194)
  - @brief Report whether one raw value satisfies the parameter schema constraint.
  - @param value Raw value to test (case-sensitive).
  - @return `true` when `value` conforms to the parameter type and constraints.

### struct `pub struct SectionSpec` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L202-209)
- @brief Canonical CLI path token of the section.
- @brief Concise English description rendered in `--print` and `--info`.

### impl `impl SectionSpec` `priv` (L211-220)
- @brief Look up a parameter descriptor by canonical token.
- @details Case-sensitive comparison (REQ-022). Complexity: O(number of parameters).
- @param token Exact parameter path token.

### fn `pub fn param(&self, token: &str) -> Option<&'static ParamSpec>` (L216-224)
- @brief Look up a parameter descriptor by canonical token.
- @details Case-sensitive comparison (REQ-022). Complexity: O(number of parameters).
- @param token Exact parameter path token.
- @return Matching descriptor, or `None` when absent.

- const `pub const DISABLE_VERSION_CHECK_PARAM: ParamSpec = ParamSpec {` (L224)
- @brief Schema descriptor of the automatic-check suppression parameter (REQ-042).
- const `pub const VERSION_CHECK_SECTION: SectionSpec = SectionSpec {` (L233)
- @brief Schema descriptor of the version-check section.
### fn `pub fn validate_host(text: &str) -> bool` `#[must_use]` (L250-274)

### fn `pub fn format_endpoint(host: &str, port: u16) -> String` `#[must_use]` (L284-289)

### fn `pub fn listen_endpoint(schema: &Value, section_token: &str) -> Option<(String, u16)>` `#[must_use]` (L299-307)

- const `pub const HTTP: SectionSpec = SectionSpec {` (L311)
- @brief HTTP/PWA server listener settings (CTN-015, REQ-130).
- @satisfies CTN-015 REQ-130
### struct `pub struct ConfiguredMeter` `#[derive(Debug, Clone, PartialEq, Eq)]` (L337-344)
- @brief TCP socket address of the RS-485 gateway.
- @brief Modbus RTU unit identifier (`1..=247`).

### fn `pub fn validate_meter_label(raw: &str) -> Option<String>` `#[must_use]` (L353-363)

### fn `pub fn parse_meters_with_labels(text: &str) -> Option<Vec<ConfiguredMeter>>` `#[must_use]` (L374-400)

### fn `pub fn parse_meters(text: &str) -> Option<Vec<(std::net::SocketAddr, u8)>>` (L408-411)
- @brief Decode unique meter identities; reject broadcast units, zero ports and duplicate aliases.
- @details Backward-compatible projection of `parse_meters_with_labels` discarding optional labels.
Complexity: O(length).
- @param text Comma-separated socket/unit[=Label] entries; empty denotes no meters.
- @return Canonical socket addresses and unit numbers in configuration order.
- @satisfies REQ-087

### fn `pub fn parse_device(text: &str) -> Option<Option<(std::net::SocketAddr, u8)>>` (L420-432)
- @brief Decode one optional Modbus RTU device identity (`IP:port/unit`).
- @details Empty text disables the device (`Some(None)`); non-empty text requires one
valid `SocketAddr` with non-zero port and a Modbus unit in `1..=247`.
Complexity: O(length).
- @param text Raw device descriptor or empty string.
- @return `Some(None)` when empty, `Some(Some((socket, unit)))` when valid, or `None` on syntax/range error.
- @satisfies REQ-106

### fn `pub fn validate_data_dir(text: &str) -> bool` (L441-446)
- @brief Validate one history database directory path operand (`capture:data-dir`).
- @details Accepts `"~"`, paths prefixed with `"~/"`, and absolute paths prefixed with `'/'`;
rejects empty strings, relative paths, and strings containing NUL or control characters.
Complexity: O(length).
- @param text Raw directory path operand.
- @return `true` when the path syntax is valid.
- @satisfies REQ-098

### fn `pub fn resolve_data_dir(home: &Path, configured: &str) -> PathBuf` (L455-463)
- @brief Resolve a validated directory path against the user home directory.
- @details Expands `"~"` to `home` and `"~/sub"` to `home.join("sub")`; absolute paths
are returned unchanged. Complexity: O(length).
- @param home Resolved user home directory.
- @param configured Validated directory path string.
- @return Concrete filesystem path.
- @satisfies REQ-098

### fn `pub fn validate_optional_token(text: &str) -> bool` (L471-474)
- @brief Validate an optional credential/identifier token (`pushover-token`, `pushover-user`).
- @details Empty disables the feature; non-empty values must contain no whitespace or control characters.
Complexity: O(length).
- @param text Raw token string.
- @return `true` when empty or composed exclusively of non-whitespace printable characters.
- @satisfies REQ-103

### fn `pub fn parse_debug_sections(text: &str) -> Option<u32>` (L484-505)
- @brief Parse `logging:debug-sections` into a section bitmask.
- @details Accepts `"all"` (every bit in `0..DEBUG_SECTION_TOKENS.len()`) or a non-empty
comma-separated list of unique canonical tokens from `DEBUG_SECTION_TOKENS`.
Rejects empty tokens, unknown sections, duplicates, and `"all"` mixed with other tokens.
Complexity: O(length).
- @param text Raw debug-sections operand.
- @return Bitmask of enabled debug sections, or `None` when invalid.
- @satisfies REQ-111 REQ-112

### fn `fn validate_vapid_subject(text: &str) -> bool` `priv` (L511-532)
- @brief Validate an optional configured VAPID contact URI.
- @param text Raw configuration value.
- @return Whether the value is empty, a mailto address, or an HTTPS URL.
- @satisfies DES-132

### fn `pub fn redact_sensitive_config(effective: &Value) -> Value` (L542-558)
- @brief Redact sensitive credential values from an effective configuration projection.
- @details Replaces non-empty `alerting:pushover-token` and `alerting:pushover-user` values
with `"***"` for safe exposure through the unauthenticated REST status document
(REQ-109); empty values remain `""` so unconfigured status stays visible.
Complexity: O(configuration size).
- @param effective Full-schema configuration projection.
- @return Cloned JSON projection with sensitive credentials masked.
- @satisfies REQ-109

- const `pub const CAPTURE: SectionSpec = SectionSpec {` (L562)
- @brief Capture settings stored as schema-validated string operands.
- @satisfies REQ-087 REQ-088 REQ-092 REQ-093 REQ-098 REQ-155
- const `pub const ALERTING: SectionSpec = SectionSpec {` (L613)
- @brief Alerting settings governing rapid-trip and prolonged-tolerance curves, hysteresis, Pushover, and RS-485 physical alarm.
- @satisfies REQ-099 REQ-100 REQ-101 REQ-103 REQ-106 REQ-156
- const `pub const LOGGING: SectionSpec = SectionSpec {` (L699)
- @brief Diagnostic logging settings controlling lightweight syslog debug output.
- @satisfies REQ-111 REQ-112
- const `pub const AUTO_UPDATE: SectionSpec = SectionSpec {` (L722)
- @brief Automatic live self-update settings for service mode (REQ-134).
- @satisfies REQ-134 REQ-135 REQ-143
- const `pub const WEB_PUSH: SectionSpec = SectionSpec {` (L752)
- @brief Optional VAPID identity settings for Web Push.
- @satisfies DES-132
- const `pub const SCHEMA: &[SectionSpec] = &[` (L779)
- @brief Canonical configuration schema (DES-010).
- @details Declaration order defines canonical display order: `version_check`,
`http`, `capture`, `alerting`, `logging`, `auto_update`, and `web_push`.
Transport constants of the version check stay hardcoded (CTN-008)
and notification colors stay hardcoded in `colors.rs` (REQ-040).
- @satisfies CTN-015 DES-010 DES-132 REQ-130 REQ-134
### fn `pub fn schema() -> &'static [SectionSpec]` (L791-813)
- @brief Access the canonical configuration schema.
- @return Ordered slice of section descriptors.

### fn `pub fn section(token: &str) -> Option<&'static SectionSpec>` (L804-813)
- @brief Look up one schema section descriptor by canonical token.
- @details Public schema access point (DES-058): cross-module consumers
(renderers, documentation builders) resolve sections through
this function instead of module-private indices; `token`
equals the CLI path token byte for byte (REQ-022). Complexity:
O(number of sections).
- @param token Exact section path token (case-sensitive).
- @return Matching descriptor, or `None` when absent.
- @satisfies DES-010 DES-058

### struct `pub struct ConfigError` `#[derive(Debug, Clone, PartialEq, Eq)]` (L813-816)
- @brief Diagnostic message printed on stderr.

### impl `impl ConfigError` `priv` (L818-827)
- @brief Build one configuration error from a diagnostic message.
- @param message Diagnostic message (English, single line).
- @return Error value carrying `message`.
- fn `pub fn new(message: impl Into<String>) -> Self` (L822-826)
  - @brief Build one configuration error from a diagnostic message.
  - @param message Diagnostic message (English, single line).
  - @return Error value carrying `message`.

### impl `impl fmt::Display for ConfigError` `priv` (L829-835)
- @brief Render the diagnostic message.
- @param f Output formatter.
- @return `fmt::Result` of the formatter.

### fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L833-838)
- @brief Render the diagnostic message.
- @param f Output formatter.
- @return `fmt::Result` of the formatter.

- impl `impl std::error::Error for ConfigError {}` `priv` (L838)
### fn `pub fn config_path(home: &Path) -> PathBuf` (L847-852)
- @brief Resolve the absolute global configuration file path.
- @details Joins the home directory (derived from `$HOME` by the caller,
CTN-008) with `CONFIG_DIR_SEGMENTS` and `CONFIG_FILE_NAME`.
No project-local configuration layer exists. Complexity: O(1).
- @param home Home directory base path.
- @return Absolute path of the global configuration JSON file.
- @satisfies CTN-008 DES-011

### fn `pub fn default_config() -> Value` (L862-885)

### fn `pub fn prune_default_values(payload: &Value) -> Value` (L899-926)
- @brief Prune schema-default values from a configuration payload.
- @details Schema-driven normalization (DES-101): every schema parameter
stored with a value equal to its schema default is removed,
and every section left without members is removed from the
root, so the payload holds only non-default overrides
(REQ-049, REQ-050, REQ-051). Absent members, non-object
branches, and non-schema keys are left untouched for
`validate_config` to accept or reject. Complexity:
O(number of schema parameters).
- @param payload Configuration payload to prune (never mutated).
- @return Pruned copy holding only values differing from the schema defaults.
- @satisfies REQ-049 REQ-050 REQ-051 DES-101

### fn `pub fn json_document(value: &Value) -> String` (L937-941)
- @brief Serialize one JSON value as one compact JSON document.
- @details Mirrors the default separators of the reference implementation
(`, ` between members and `: ` after keys), so `--get` output
and the version-check cache keep their established byte layout;
strings use the standard JSON escaping, non-ASCII characters are
emitted literally. Complexity: O(value size).
- @param value JSON value to serialize.
- @return Compact JSON document text.
- @satisfies REQ-016 REQ-021

### fn `fn write_json(value: &Value, text: &mut String)` `priv` (L948-978)
- @brief Recursive worker of `json_document`.
- @details Appends the serialized form of `value` to `text`. Complexity:
O(value size).
- @param value JSON value to serialize.
- @param text Output accumulator, mutated in place.

### fn `pub fn json_type_name(value: &Value) -> &'static str` (L983-991)
- @brief Name the JSON type of one value for diagnostics.
- @param value JSON value to name.
- @return One of `object`, `array`, `string`, `number`, `boolean`, `null`.

### fn `fn quoted(token: &str) -> String` `priv` (L997-999)
- @brief Wrap one token in single quotes for diagnostics.
- @param token Token to quote.
- @return `'<token>'`.

### fn `fn bracketed(tokens: &[&str]) -> String` `priv` (L1004-1007)
- @brief Render a sorted token list in bracketed form for diagnostics.
- @param tokens Tokens to quote and join.
- @return `['a', 'b']`-shaped list text.

### fn `fn sorted(tokens: &mut Vec<&str>)` `priv` (L1011-1014)
- @brief Sort and deduplicate a mutable token vector in place.
- @param tokens Token vector to order (byte order, as Python `sorted` for ASCII).

### fn `fn unknown_keys_message(prefix: &str, label: &str, unknown: &[&str]) -> String` `priv` (L1023-1025)
- @brief Build an unknown-key diagnostic.
- @details Absent schema members are valid sparse storage (REQ-053), so
only unknown keys produce mismatch diagnostics.
- @param prefix Message prefix naming the mismatched level.
- @param label Label of the unknown-key clause.
- @param unknown Unknown keys.
- @return Diagnostic naming the unknown keys.

### fn `pub fn validate_config(payload: &Value) -> Result<(), ConfigError>` (L1040-1100)
- @brief Validate a configuration payload against the schema (sparse form).
- @details JSON object root; unknown section and parameter keys are
rejected; schema sections and parameters absent from the
payload are valid and resolve to their schema defaults
(REQ-053); present Selection values are restricted to the
parameter enum. Fails without any mutation; callers reject the
operation on error (REQ-023). Complexity: O(payload size +
number of schema parameters).
- @param payload Parsed JSON configuration payload.
- @return `Ok(())` when the payload conforms to the sparse schema contract.
- @exception ConfigError On root-type, unknown-key, branch-type, or
enum-membership mismatch; the message names the offending path.
- @satisfies CTN-015 DES-010 REQ-017 REQ-018 REQ-022 REQ-042 REQ-049 REQ-053 REQ-130

### fn `fn open_temporary(path: &Path) -> io::Result<File>` `priv` (L1109-1115)
- @brief Open the same-directory temporary file used by the atomic write.
- @details `create_new` guarantees exclusivity (never truncates an
existing file); on Unix the file is created with mode `0600`
like `mkstemp`. Complexity: O(1).
- @param path Temporary file path.
- @return Opened write-only file handle.
- @exception io::Error When the file exists or cannot be created.

### fn `fn read_prior_mode(path: &Path) -> Option<u32>` `priv` (L1123-1135)
- @brief Read the permission bits of an existing target file.
- @details On Unix returns the `0o777` mask of the current file mode, or
`None` when the target does not exist; other platforms always
return `None` (no mode preservation).
- @param path Target file path.
- @return Permission bits, or `None`.

### fn `fn apply_prior_mode(temporary_path: &Path, mode: Option<u32>) -> io::Result<()>` `priv` (L1143-1151)
- @brief Apply prior permission bits to the temporary file.
- @details No-op without prior bits or on non-Unix platforms. Complexity: O(1).
- @param temporary_path Temporary file path.
- @param mode Permission bits read by `read_prior_mode`.
- @return `Ok(())` after applying the mode.
- @exception io::Error When the mode cannot be applied.

### fn `fn commit_temporary(mut temporary: File, temporary_path: &Path, target: &Path, text: &str, prior_mode: Option<u32>,) -> io::Result<()>` `priv` (L1164-1177)
- @brief Write, fsync, and atomically move the temporary file onto the target.
- @details Sequence of the atomic replace (DES-014): write all bytes,
flush, fsync, close, apply the prior permission bits, then
`fs::rename` onto the target path. Complexity: O(text length).
- @param temporary Open write-only temporary file handle.
- @param temporary_path Path of the temporary file (same directory as the target).
- @param target Target file path replaced by the rename.
- @param text Serialized document text.
- @param prior_mode Permission bits read by `read_prior_mode`.
- @return `Ok(())` after the rename.
- @exception io::Error When the write, fsync, mode application, or rename fails.

- const `static TEMPORARY_COUNTER: AtomicU64 = AtomicU64::new(0);` `priv` (L1180)
- @brief Monotonic counter keeping temporary file names unique per process.
### fn `pub fn atomic_write_json(path: &Path, payload: &Value) -> Result<(), ConfigError>` (L1200-1235)
- @brief Persist a validated payload atomically (DES-014).
- @details Serializes the payload with two-space indentation and a
trailing newline, creates missing parent directories, writes a
same-directory temporary file (`create_new`, mode `0600`),
flushes and fsyncs it, preserves the prior target file mode,
atomically replaces the target with `fs::rename`, and fsyncs
the parent directory on a best-effort basis. The prior valid
file survives any failure before the replace; on failure the
temporary file is removed. Complexity: O(payload size).
- @param path Target configuration file path.
- @param payload Schema-validated payload to store.
- @return `Ok(())` after the atomic replace.
- @exception ConfigError When serialization, directory creation, the
write or replace sequence, or the mode application fails; the
original file stays untouched.
- @satisfies DES-014 REQ-017 REQ-018
- @post On success the file holds exactly the serialized payload with
two-space indentation and a trailing newline.

### fn `pub fn ensure_bootstrapped(path: &Path) -> Result<(), ConfigError>` (L1249-1264)
- @brief Create missing directories and bootstrap an absent file.
- @details Applicable configuration commands call this before executing.
The absent file initializes as an empty JSON object (REQ-052):
storage holds only non-default values (REQ-049) and an
all-default configuration persists as `{}` (REQ-051). Never
overwrites an existing file, valid or not; strict loaders
surface invalid files as errors. Complexity: O(1).
- @param path Global configuration file path.
- @return `Ok(())` when the file exists or was written as `{}`.
- @exception ConfigError When directories cannot be created or the
bootstrap file cannot be written.
- @satisfies REQ-049 REQ-051 REQ-052

### fn `pub fn read_payload(path: &Path) -> Result<Value, ConfigError>` (L1273-1284)
- @brief Read and parse the persisted configuration JSON document.
- @details Requires an existing file, reads it as UTF-8 text, and parses
the JSON document; every failure raises without returning a
partial result (REQ-023). Complexity: O(file length).
- @param path Global configuration file path.
- @return Parsed JSON payload.
- @exception ConfigError When the file is absent, unreadable, or malformed JSON.

### fn `pub fn load_strict(path: &Path) -> Result<Value, ConfigError>` (L1298-1302)
- @brief Load and strictly validate the global configuration.
- @details Reads the file at `path`, parses JSON, and applies the sparse
`validate_config`: absent schema members are valid defaults
(REQ-053) and unknown members are rejected; every other
failure raises instead of partially succeeding (REQ-022,
REQ-023). Complexity: O(file length).
- @param path Global configuration file path.
- @return Validated sparse configuration payload (stored overrides only,
REQ-049).
- @exception ConfigError When the file is absent, unreadable, malformed
JSON, or schema-invalid.
- @satisfies REQ-049 REQ-053

### fn `pub fn load_display(path: &Path) -> Result<Value, ConfigError>` (L1321-1343)
- @brief Load the schema-shaped display view of the configuration.
- @details Read-only loader of the schema-driven `--print` and `--info`
renderers (DES-010, DES-012): requires a JSON-object root,
then projects the payload onto the schema. Content persisted by
an older schema version never blocks rendering (TST-008):
unknown sections and parameters are dropped, and schema
branches or parameters missing from the file fall back to
their schema defaults, so the result is always safe for the
renderers' direct indexing. Unreadable, malformed, and
non-object files remain hard failures (REQ-023). Complexity:
O(file length + number of schema parameters).
- @param path Global configuration file path.
- @return Schema-shaped payload: section token to parameter token to
current value (schema default when absent from the file).
- @exception ConfigError When the file is absent, unreadable, malformed
JSON, or its root is not a JSON object.
- @satisfies DES-010 TST-008 REQ-019 REQ-023

### fn `pub fn effective_config(payload: &Value) -> Value` (L1356-1379)
- @brief Materialize the effective configuration from a sparse payload.
- @details Starts from the schema defaults (`default_config`) and overlays
every schema member present in the sparse payload (REQ-049),
so direct schema indexing sees one value per member: the stored
override, or the schema default when the file omits it
(REQ-016, REQ-053). The caller validates the payload first, so
unknown keys cannot occur. Complexity: O(number of schema
parameters).
- @param payload Validated sparse configuration payload.
- @return Full-schema payload holding the effective values.
- @satisfies REQ-016 REQ-049 REQ-053

### fn `pub fn version_check_disabled(path: &Path) -> bool` (L1393-1400)
- @brief Report whether the automatic version check is disabled.
- @details Tolerant runtime reader (REQ-044): loads the schema-shaped
display view and compares the `disable-version-check` value
against the enabling enum token. An absent, unreadable,
malformed, or non-object configuration file yields `false`
(schema default: check enabled); unknown persisted keys are
dropped by the loader, so stale-schema content never enables
the suppression (REQ-042, TST-008). Complexity: O(file length).
- @param path Global configuration file path.
- @return `true` only when `version_check:disable-version-check` equals
the enabling enum token; `false` otherwise.
- @satisfies REQ-042 REQ-043 REQ-044

### enum `pub enum ConfigPath` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L1406-1416)
- @brief Whole-section path `Section`.
- @brief Parameter path `Section:Parameter`.

### impl `impl ConfigPath` `priv` (L1418-1426)
- @brief Access the owning section descriptor.
- @return Section descriptor of the resolved path.
- fn `pub const fn section(&self) -> &'static SectionSpec` (L1421-1425)
  - @brief Access the owning section descriptor.
  - @return Section descriptor of the resolved path.

### fn `pub fn canonical_path(&self) -> String` (L1430-1437)
- @brief Render the canonical path text.
- @return `Section` or `Section:Parameter`.

### fn `fn valid_sections() -> String` `priv` (L1442-1449)
- @brief Render the comma-separated list of valid section tokens.
- @return Valid sections, or the empty-schema explanation.

### fn `pub fn resolve_path(path: &str) -> Result<ConfigPath, ConfigError>` (L1463-1503)
- @brief Resolve a canonical configuration path against the schema.
- @details Case-sensitive colon-separated tokens (REQ-022). This schema
defines exactly two depths: `Section` and `Section:Parameter`;
no array or map parameters exist, so deeper segments and
reserved operation tokens (`append`, `+`, `insert`) are
rejected as unknown or misplaced. Complexity: O(path length).
- @param path Raw canonical path from the CLI.
- @return Resolved path holding the matching static descriptors.
- @exception ConfigError On empty paths, empty tokens, unknown section or
parameter tokens, and excessive depth; messages list valid
alternatives.
- @satisfies REQ-022 REQ-023

### fn `pub fn get_value<'a>(payload: &'a Value, path: &ConfigPath) -> &'a Value` (L1513-1518)
- @brief Extract the JSON value stored at a resolved path.
- @details Depth 1 yields the section object; depth 2 yields the
parameter value; the caller serializes it with `json_document`.
Complexity: O(1).
- @param payload Validated or schema-shaped configuration payload.
- @param path Resolved path from `resolve_path`.
- @return Reference to the stored value.
- @pre `payload` holds the section and parameter keys of `path`.

### fn `pub fn parse_value(spec: &ParamSpec, raw: &str) -> Result<String, ConfigError>` (L1531-1541)
- @brief Parse a raw CLI operand into the schema type of one parameter.
- @details Selection parameters accept exactly one enum token; JSON
quoting is not stripped, so quoted input is rejected (REQ-017
typed parsing before write). Complexity: O(operand length).
- @param spec Target parameter descriptor.
- @param raw Raw operand string from the CLI.
- @return Validated enum token.
- @exception ConfigError When `raw` is not an allowed value; the message
enumerates the valid values.
- @satisfies REQ-017 REQ-022

### fn `fn root_mut(payload: &mut Value) -> Result<&mut Map<String, Value>, ConfigError>` `priv` (L1549-1556)
- @brief Borrow the mutable root object of a payload.
- @details Panic-free replacement for `Value` index mutation: a non-object
root yields a `ConfigError` instead of a panic.
- @param payload Payload owning the root object.
- @return Mutable reference to the root object.
- @exception ConfigError When the root is not a JSON object.

### fn `pub fn set_value(payload: &Value, path: &str, raw: &str) -> Result<Value, ConfigError>` (L1575-1605)
- @brief Apply a validated `--set` mutation and return the sparse result.
- @details Depth 1 replaces the whole section with a parsed
schema-compatible JSON object; depth 2 parses the operand into
the parameter schema type (REQ-017) and creates the section
branch when the sparse file omits it. The mutation is then
normalized by `prune_default_values` (DES-101) so
default-valued members are not persisted (REQ-049, REQ-050,
REQ-051), and the pruned configuration is validated before
returning; the input payload is never mutated. Complexity:
O(payload size).
- @param payload Current validated sparse configuration.
- @param path Raw canonical target path.
- @param raw Raw value operand from the CLI.
- @return New validated configuration pruned of default-valued members.
- @exception ConfigError On path, JSON, type, enum, or whole-config
validation failure; no mutation occurs.
- @satisfies REQ-017 REQ-023 REQ-049 REQ-050 REQ-051 DES-101

### fn `pub fn unset_value(payload: &Value, path: &str) -> Result<Value, ConfigError>` (L1621-1640)
- @brief Apply an `--unset` restore-to-default mutation.
- @details Depth 1 removes the whole section from the payload; depth 2
removes the parameter member from its section (REQ-018):
absent members resolve to their schema defaults, so removal is
the sparse storage form of the default restore (REQ-049,
REQ-051). A missing section or parameter is a no-op. The
mutation is normalized by `prune_default_values` (DES-101) and
validated before returning; the input payload is never mutated.
Complexity: O(payload size).
- @param payload Current validated sparse configuration.
- @param path Raw canonical target path.
- @return New validated configuration pruned of default-valued members.
- @exception ConfigError On path resolution or validation failure.
- @satisfies REQ-018 REQ-023 REQ-049 REQ-051 DES-101

### fn `pub fn operand_values(args: &[String], flag: &str, minimum: usize, maximum: usize,) -> Result<Vec<String>, ConfigError>` (L1654-1677)

### fn `pub fn usage_examples(flag: &str) -> String` (L1687-1732)
- @brief Build schema-valid usage examples for one configuration flag.
- @details Examples derive from the first schema section so they always
carry complete canonical paths and real schema-valid values
(REQ-022); with an empty schema the generic `<Path>`
placeholder documents that every path is rejected.
Complexity: O(1).
- @param flag Exact flag token (for example `--set`).
- @return ` or `-joined example command operands.

### fn `pub fn fail(error: &ConfigError, err: &mut dyn Write) -> io::Result<i32>` (L1742-1745)
- @brief Report a configuration failure and yield the exit status.
- @details Diagnostics go to the error writer with an `Error:` prefix; the
success writer stays untouched so no partial output exists
(REQ-023). Complexity: O(message length).
- @param error Failure carrying the diagnostic message.
- @param err Writer receiving the diagnostic line.
- @return `Ok(1)` after the write (exit status 1, REQ-023).
- @exception io::Error When the writer fails.

### fn `fn single(operands: Vec<String>) -> String` `priv` (L1750-1752)
- @brief Pop the single operand of a validated one-operand list.
- @param operands Operand list validated to hold exactly one token.
- @return The operand.

### fn `pub fn handle_get(args: &[String], config_file: &Path, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L1770-1790)
- @brief Execute `--get Path` (REQ-016).
- @details Bootstraps storage, loads and strictly validates the sparse
file (REQ-053), materializes the effective configuration
(schema defaults overlaid with the stored overrides, REQ-049),
resolves the canonical path, and prints the resolved value —
the stored override, or the schema default when the file omits
it — as one valid JSON document on the success writer without
decoration (JSON-quoted strings, objects for sections).
Complexity: O(file length).
- @param args CLI argument tokens excluding the program name.
- @param config_file Global configuration file path.
- @param out Writer receiving the JSON document on success.
- @param err Writer receiving the diagnostic on failure.
- @return `Ok(0)` on success; `Ok(1)` with a diagnostic on failure.
- @exception io::Error When a writer fails.
- @satisfies REQ-016 REQ-022 REQ-023 REQ-049 REQ-053

### fn `pub fn handle_set(args: &[String], config_file: &Path, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L1805-1827)
- @brief Execute `--set Path Value` (REQ-017, DES-014).
- @details Parses `Value` into the schema type, normalizes the resulting
configuration by pruning default-valued members (DES-101,
REQ-049), validates it, and persists atomically; success is
silent and any rejection leaves the stored file untouched.
Complexity: O(file length).
- @param args CLI argument tokens excluding the program name.
- @param config_file Global configuration file path.
- @param out Writer reserved for success output (none is produced).
- @param err Writer receiving the diagnostic on failure.
- @return `Ok(0)` on success; `Ok(1)` with a diagnostic on failure.
- @exception io::Error When a writer fails.
- @satisfies REQ-017 REQ-022 REQ-023 REQ-049 REQ-050 REQ-051 DES-014 DES-101

### fn `pub fn handle_unset(args: &[String], config_file: &Path, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L1841-1859)
- @brief Execute `--unset Path` (REQ-018, DES-014).
- @details Restores the targeted parameter or section to its schema
default by removing the stored members (sparse storage,
REQ-049, REQ-051) and persists atomically; success is silent.
Complexity: O(file length).
- @param args CLI argument tokens excluding the program name.
- @param config_file Global configuration file path.
- @param out Writer reserved for success output (none is produced).
- @param err Writer receiving the diagnostic on failure.
- @return `Ok(0)` on success; `Ok(1)` with a diagnostic on failure.
- @exception io::Error When a writer fails.
- @satisfies REQ-018 REQ-022 REQ-023 REQ-049 REQ-051 DES-014 DES-101

### fn `pub fn handle_print_raw(args: &[String], config_file: &Path, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L1873-1893)
- @brief Execute `--print-raw` (REQ-021).
- @details Emits the exact bytes of the global configuration JSON file
without parsing, reformatting, headings, or trailing text; no
tree formatting is ever applied (on-disk debugging view).
Complexity: O(file length).
- @param args CLI argument tokens excluding the program name.
- @param config_file Global configuration file path.
- @param out Writer receiving the raw file bytes.
- @param err Writer receiving the diagnostic on failure.
- @return `Ok(0)` on success; `Ok(1)` with a diagnostic on failure.
- @exception io::Error When a writer fails.
- @satisfies REQ-021 REQ-023

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`CONFIG_DIR_SEGMENTS`|const|pub|40||
|`CONFIG_FILE_NAME`|const|pub|43||
|`VERSION_CHECK_SECTION_TOKEN`|const|pub|46||
|`DISABLE_VERSION_CHECK_PARAM_TOKEN`|const|pub|49||
|`DISABLE_VERSION_CHECK_ENUM`|const|pub|52||
|`DISABLE_VERSION_CHECK_ENABLED_VALUE`|const|pub|55||
|`DISABLE_VERSION_CHECK_DEFAULT_VALUE`|const|pub|58||
|`DEFAULT_HTTP_HOST`|const|pub|61||
|`DEFAULT_HTTP_PORT`|const|pub|64||
|`DEFAULT_DATA_DIR`|const|pub|67||
|`DEFAULT_PEAK_HOLD_SECONDS`|const|pub|70||
|`PUSHOVER_PRIORITY_ENUM`|const|pub|73||
|`DEBUG_ENABLED_ENUM`|const|pub|76||
|`DEBUG_SECTION_TOKENS`|const|pub|79||
|`AUTO_UPDATE_SECTION_TOKEN`|const|pub|93||
|`AUTO_UPDATE_ENABLED_ENUM`|const|pub|96||
|`DEFAULT_AUTO_UPDATE_ENABLED`|const|pub|99||
|`DEFAULT_AUTO_UPDATE_CHECK_SECONDS`|const|pub|102||
|`MIN_AUTO_UPDATE_CHECK_SECONDS`|const|pub|105||
|`DEFAULT_AUTO_UPDATE_PUSHOVER_PRIORITY`|const|pub|108||
|`MAX_METER_LABEL_CHARS`|const|pub|111||
|`ParamSpec`|struct|pub|118-129|pub struct ParamSpec|
|`ParamSpec`|impl|priv|131-195|impl ParamSpec|
|`ParamSpec.constraints`|fn|pub|135-157|pub fn constraints(&self) -> String|
|`ParamSpec.allowed_values`|fn|pub|161-167|pub fn allowed_values(&self) -> String|
|`ParamSpec.allows`|fn|pub|172-194|pub fn allows(&self, value: &str) -> bool|
|`SectionSpec`|struct|pub|202-209|pub struct SectionSpec|
|`SectionSpec`|impl|priv|211-220|impl SectionSpec|
|`param`|fn|pub|216-224|pub fn param(&self, token: &str) -> Option<&'static Param...|
|`DISABLE_VERSION_CHECK_PARAM`|const|pub|224||
|`VERSION_CHECK_SECTION`|const|pub|233||
|`validate_host`|fn|pub|250-274|pub fn validate_host(text: &str) -> bool|
|`format_endpoint`|fn|pub|284-289|pub fn format_endpoint(host: &str, port: u16) -> String|
|`listen_endpoint`|fn|pub|299-307|pub fn listen_endpoint(schema: &Value, section_token: &st...|
|`HTTP`|const|pub|311||
|`ConfiguredMeter`|struct|pub|337-344|pub struct ConfiguredMeter|
|`validate_meter_label`|fn|pub|353-363|pub fn validate_meter_label(raw: &str) -> Option<String>|
|`parse_meters_with_labels`|fn|pub|374-400|pub fn parse_meters_with_labels(text: &str) -> Option<Vec...|
|`parse_meters`|fn|pub|408-411|pub fn parse_meters(text: &str) -> Option<Vec<(std::net::...|
|`parse_device`|fn|pub|420-432|pub fn parse_device(text: &str) -> Option<Option<(std::ne...|
|`validate_data_dir`|fn|pub|441-446|pub fn validate_data_dir(text: &str) -> bool|
|`resolve_data_dir`|fn|pub|455-463|pub fn resolve_data_dir(home: &Path, configured: &str) ->...|
|`validate_optional_token`|fn|pub|471-474|pub fn validate_optional_token(text: &str) -> bool|
|`parse_debug_sections`|fn|pub|484-505|pub fn parse_debug_sections(text: &str) -> Option<u32>|
|`validate_vapid_subject`|fn|priv|511-532|fn validate_vapid_subject(text: &str) -> bool|
|`redact_sensitive_config`|fn|pub|542-558|pub fn redact_sensitive_config(effective: &Value) -> Value|
|`CAPTURE`|const|pub|562||
|`ALERTING`|const|pub|613||
|`LOGGING`|const|pub|699||
|`AUTO_UPDATE`|const|pub|722||
|`WEB_PUSH`|const|pub|752||
|`SCHEMA`|const|pub|779||
|`schema`|fn|pub|791-813|pub fn schema() -> &'static [SectionSpec]|
|`section`|fn|pub|804-813|pub fn section(token: &str) -> Option<&'static SectionSpec>|
|`ConfigError`|struct|pub|813-816|pub struct ConfigError|
|`ConfigError`|impl|priv|818-827|impl ConfigError|
|`ConfigError.new`|fn|pub|822-826|pub fn new(message: impl Into<String>) -> Self|
|`ConfigError`|impl|priv|829-835|impl fmt::Display for ConfigError|
|`fmt`|fn|priv|833-838|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
|`ConfigError`|impl|priv|838|impl std::error::Error for ConfigError {}|
|`config_path`|fn|pub|847-852|pub fn config_path(home: &Path) -> PathBuf|
|`default_config`|fn|pub|862-885|pub fn default_config() -> Value|
|`prune_default_values`|fn|pub|899-926|pub fn prune_default_values(payload: &Value) -> Value|
|`json_document`|fn|pub|937-941|pub fn json_document(value: &Value) -> String|
|`write_json`|fn|priv|948-978|fn write_json(value: &Value, text: &mut String)|
|`json_type_name`|fn|pub|983-991|pub fn json_type_name(value: &Value) -> &'static str|
|`quoted`|fn|priv|997-999|fn quoted(token: &str) -> String|
|`bracketed`|fn|priv|1004-1007|fn bracketed(tokens: &[&str]) -> String|
|`sorted`|fn|priv|1011-1014|fn sorted(tokens: &mut Vec<&str>)|
|`unknown_keys_message`|fn|priv|1023-1025|fn unknown_keys_message(prefix: &str, label: &str, unknow...|
|`validate_config`|fn|pub|1040-1100|pub fn validate_config(payload: &Value) -> Result<(), Con...|
|`open_temporary`|fn|priv|1109-1115|fn open_temporary(path: &Path) -> io::Result<File>|
|`read_prior_mode`|fn|priv|1123-1135|fn read_prior_mode(path: &Path) -> Option<u32>|
|`apply_prior_mode`|fn|priv|1143-1151|fn apply_prior_mode(temporary_path: &Path, mode: Option<u...|
|`commit_temporary`|fn|priv|1164-1177|fn commit_temporary(mut temporary: File, temporary_path: ...|
|`TEMPORARY_COUNTER`|const|priv|1180||
|`atomic_write_json`|fn|pub|1200-1235|pub fn atomic_write_json(path: &Path, payload: &Value) ->...|
|`ensure_bootstrapped`|fn|pub|1249-1264|pub fn ensure_bootstrapped(path: &Path) -> Result<(), Con...|
|`read_payload`|fn|pub|1273-1284|pub fn read_payload(path: &Path) -> Result<Value, ConfigE...|
|`load_strict`|fn|pub|1298-1302|pub fn load_strict(path: &Path) -> Result<Value, ConfigEr...|
|`load_display`|fn|pub|1321-1343|pub fn load_display(path: &Path) -> Result<Value, ConfigE...|
|`effective_config`|fn|pub|1356-1379|pub fn effective_config(payload: &Value) -> Value|
|`version_check_disabled`|fn|pub|1393-1400|pub fn version_check_disabled(path: &Path) -> bool|
|`ConfigPath`|enum|pub|1406-1416|pub enum ConfigPath|
|`ConfigPath`|impl|priv|1418-1426|impl ConfigPath|
|`ConfigPath.section`|fn|pub|1421-1425|pub const fn section(&self) -> &'static SectionSpec|
|`canonical_path`|fn|pub|1430-1437|pub fn canonical_path(&self) -> String|
|`valid_sections`|fn|priv|1442-1449|fn valid_sections() -> String|
|`resolve_path`|fn|pub|1463-1503|pub fn resolve_path(path: &str) -> Result<ConfigPath, Con...|
|`get_value`|fn|pub|1513-1518|pub fn get_value<'a>(payload: &'a Value, path: &ConfigPat...|
|`parse_value`|fn|pub|1531-1541|pub fn parse_value(spec: &ParamSpec, raw: &str) -> Result...|
|`root_mut`|fn|priv|1549-1556|fn root_mut(payload: &mut Value) -> Result<&mut Map<Strin...|
|`set_value`|fn|pub|1575-1605|pub fn set_value(payload: &Value, path: &str, raw: &str) ...|
|`unset_value`|fn|pub|1621-1640|pub fn unset_value(payload: &Value, path: &str) -> Result...|
|`operand_values`|fn|pub|1654-1677|pub fn operand_values(args: &[String], flag: &str, minimu...|
|`usage_examples`|fn|pub|1687-1732|pub fn usage_examples(flag: &str) -> String|
|`fail`|fn|pub|1742-1745|pub fn fail(error: &ConfigError, err: &mut dyn Write) -> ...|
|`single`|fn|priv|1750-1752|fn single(operands: Vec<String>) -> String|
|`handle_get`|fn|pub|1770-1790|pub fn handle_get(args: &[String], config_file: &Path, ou...|
|`handle_set`|fn|pub|1805-1827|pub fn handle_set(args: &[String], config_file: &Path, ou...|
|`handle_unset`|fn|pub|1841-1859|pub fn handle_unset(args: &[String], config_file: &Path, ...|
|`handle_print_raw`|fn|pub|1873-1893|pub fn handle_print_raw(args: &[String], config_file: &Pa...|


---

# config_render.rs | Rust | 635L | 30 symbols | 6 imports | 223 comments
> Path: `src/eastronsdmmonitor/config_render.rs`

## Imports
```
use std::io::{self, Write};
use std::path::Path;
use serde_json::Value;
use unicode_width::UnicodeWidthStr;
use super::colors;
use super::config::{self, ConfigError, ConfigPath, ParamSpec, SectionSpec};
```

## Definitions

- const `pub const PREFIX_CONTINUE: &str = "│   ";` (L27)
- @brief Ancestor continuation segment: vertical bar plus three spaces.
- const `pub const PREFIX_INDENT: &str = "    ";` (L30)
- @brief Ancestor indent segment: exactly four ASCII spaces.
- const `pub const EDGE_BRANCH: &str = "├── ";` (L33)
- @brief Tree edge marker for a node with a later real sibling.
- const `pub const EDGE_LAST: &str = "└── ";` (L36)
- @brief Tree edge marker for the final real sibling at a depth.
- const `pub const ROOT_HEADING_PRINT: &str = "Application_Configuration - Current configuration";` (L39)
- @brief Display heading of the virtual whole-tree root in `--print` mode (never a CLI path).
- const `pub const ROOT_HEADING_INFO: &str =` (L42)
- @brief Display heading of the virtual whole-tree root in `--info` mode (never a CLI path).
- const `const ROOT_TOKEN: &str = "Application_Configuration";` `priv` (L46)
- @brief Token of the virtual display root (never a CLI path).
- const `pub const TABLE_GLYPHS: [&str; 17] = [` (L57)
- @brief Exhaustive glyph whitelist of every table the program prints (DES-053).
- @details Base glyphs: `╭` `╮` `╰` `╯` rounded outer corners; `─` `│`
single-line borders and column separators; `┬` `┴` top and
bottom column junctions; `├` `┼` `┤` single-line
row-separator junctions. Separator glyphs: `═` `╤` `╧` `╞`
`╪` `╡` double-line borders; the header separator uses `╞`
`═` `╪` `╡`. Cell content stays plain text: no color or font
mandate applies (DES-102).
- @satisfies DES-053 DES-102
### enum `pub enum NodeKind` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L63-70)
- @brief Virtual display root of the whole tree (never a CLI path).
- @brief Section (dictionary branch) node.

### struct `pub struct ConfigNode` `#[derive(Debug, Clone, PartialEq, Eq)]` (L78-91)
- @brief Canonical schema or CLI token, byte-exact (REQ-022); the virtual root token otherwise.
- @brief Full canonical path; `None` for the virtual display root.

### impl `impl ConfigNode` `priv` (L93-119)
- @brief Build one configuration tree node.
- @param token Canonical token.
- @param canonical_path Full canonical path, or `None` for the virtual root.
- fn `pub fn new(token: &str, canonical_path: Option<String>, kind: NodeKind, heading: String, details: Vec<String>, children: Vec<ConfigNode>,) -> Self` (L102-118)
  - @brief Build one configuration tree node.
  - @param token Canonical token.
  - @param canonical_path Full canonical path, or `None` for the virtual root.
  - @param kind Node kind.
  - @param heading Fully formatted heading line.
  - @param details Attached detail logical lines.
  - @param children Ordered real child nodes.
  - @return Assembled node.

### fn `pub fn display_width(text: &str) -> usize` (L128-130)
- @brief Measure the terminal display width of a string.
- @details Combining characters count zero; East Asian wide and
fullwidth characters count two; all others count one
(`unicode-width`). Box-drawing glyphs count one. Complexity:
O(character count).
- @param text Text to measure.
- @return Display width in terminal cells.

### fn `pub fn format_table(headers: &[&str], rows: &[Vec<String>]) -> Vec<String>` (L150-196)
- @brief Render a rectangular box-drawing table (DES-013).
- @details Column widths derive from the maximum display width of the
header and all cells plus one space of padding on each side;
every border and row shares identical column boundaries, so
`┬`, `┼`, and `┴` align vertically with the `│` separators.
Glyph contract (DES-053 to DES-056, DES-102): every table the
program prints uses exclusively the DES-053 base glyphs with
rounded outer corners `╭` `╮` `╰` `╯`; single-line borders
built from `─` with `┬` `┴` top and bottom junctions and `├`
`┼` `┤` row-separator junctions; double-line header separator
`╞═..╪..═╡` between the header row and the content rows; cell
content is plain text with no mandated color or font
(DES-102). Complexity: O(rows times columns times cell width).
- @param headers Column header cells.
- @param rows Data rows, each holding exactly `headers.len()` cells.
- @return Physical table lines (borders and rows).
- @satisfies DES-013 DES-053 DES-054 DES-055 DES-056 DES-102
- @pre Every row holds exactly `headers.len()` cells.

### fn `pub fn render_tree(root: &ConfigNode) -> String` (L212-222)
- @brief Render a node hierarchy with the canonical prefix algorithm.
- @details Implements the normative traversal (REQ-019): the display root
prints without a marker and its attached details use a
four-space indent; every real child receives exactly one
`├── ` or `└── ` edge preceded by one four-character segment
per ancestor that has a later sibling; attached details prepend
the same ancestor segments plus exactly one own continuation
segment (`│ ` when the node has a later sibling, four spaces
otherwise). Detail lines never carry structural edge markers
and never add structural depth (DES-012). Complexity: O(total
output length).
- @param root Display root (virtual root or requested subtree root).
- @return Complete multi-line rendering without trailing newline.
- @satisfies DES-012 REQ-019

### fn `fn emit_node(node: &ConfigNode, ancestor_has_next: &[bool], is_last: bool, lines: &mut Vec<String>,)` `priv` (L233-266)
- @brief Emit one real node, its details, then its child nodes.
- @details Recursive worker of `render_tree`; `ancestor_has_next` holds
one entry per actual ancestor recording whether that ancestor
has a later sibling (REQ-019 connector grammar). Recursion depth
equals the tree depth. Complexity: O(subtree output length).
- @param node Real configuration node to emit.
- @param ancestor_has_next Later-sibling flags of the ancestors.
- @param is_last `true` when `node` is the final sibling at its depth.
- @param lines Output accumulator, mutated in place.

### fn `fn json_string(text: &str) -> String` `priv` (L273-275)
- @brief Encode one string as a compact JSON string literal.
- @details Mirrors the JSON rendering of values in headings and tables
(`"no"`). Complexity: O(text length).
- @param text Text to encode.
- @return JSON string literal including the surrounding double quotes.

### fn `fn selection_rows(param: &ParamSpec, current: &str) -> Vec<Vec<String>>` `priv` (L281-290)
- @brief Build `Sel` and `Value` rows with exactly one active marker.
- @param param Selection parameter descriptor.
- @param current Active value token.
- @return One `[*]` row and `[ ]` rows in enum order.

### fn `pub fn color_meaning(token: &str) -> String` (L301-310)
- @brief Build the `Meaning` cell text for one enum token.
- @details Tokens present in `colors::palette` (REQ-040) render the ANSI
SGR code and color name; non-palette tokens degrade to a
neutral `-` cell so the `Allowed Values` table stays
schema-generic for every Selection parameter (DES-010).
Complexity: O(1).
- @param token Selection enum token of the documented parameter.
- @return `ANSI SGR <code> (<color name>)` for palette tokens; `-` otherwise.
- @satisfies DES-010 REQ-040 REQ-042

### fn `fn current_value<'a>(payload: &'a Value, section_token: &str, param: &ParamSpec) -> &'a str` `priv` (L319-329)
- @brief Read the current value of one parameter from a schema-shaped payload.
- @details Falls back to the schema default when the member is absent or
not a string. Complexity: O(1).
- @param payload Schema-shaped configuration payload.
- @param section_token Owning section token.
- @param param Target parameter descriptor.
- @return Current value token.

### fn `fn section_heading(section: &SectionSpec) -> String` `priv` (L329-334)
- @brief Build the shared section heading of `--print` and `--info`.
- @details Shape `<token> - [Path: <canonical path>] <description>` (REQ-019).
- @param section Section schema descriptor.
- @return Heading line without tree prefix.

### fn `pub fn build_print_section(section: &SectionSpec, payload: &Value) -> ConfigNode` (L341-357)
- @brief Build a `--print` node for one section with parameter children.
- @param section Section schema descriptor.
- @param payload Schema-shaped current configuration values.
- @return Section node carrying parameter child nodes.
- @satisfies REQ-019

### fn `pub fn build_print_parameter(section: &SectionSpec, param: &ParamSpec, value: &str) -> ConfigNode` (L368-390)
- @brief Build a `--print` node for one selection parameter.
- @details Heading shows `Token = <JSON value>` plus `(default)` or
`(custom | default: <JSON default>)`; the attached `Sel` and
`Value` table lists exactly one `[*]` active row (REQ-019).
- @param section Owning section descriptor.
- @param param Parameter schema descriptor.
- @param value Current value token.
- @return Parameter node with table detail lines.
- @satisfies REQ-019

### fn `pub fn build_info_section(section: &SectionSpec) -> ConfigNode` (L399-421)
- @brief Build an `--info` node for one fixed-schema section.
- @details Metadata precedes real children: a complete `Full overwrite`
command with a schema-valid sample object and a complete
`Reset block` command (REQ-020).
- @param section Section schema descriptor.
- @return Section node with metadata details and children.
- @satisfies REQ-020

### fn `pub fn build_info_parameter(section: &SectionSpec, param: &ParamSpec) -> ConfigNode` (L433-490)
- @brief Build an `--info` node for one selection parameter.
- @details Heading reads `Token - [Type: constraints] description`;
attached details are the `Default` line with its restore
command, a complete shell-valid `Set cmd` using a real
schema-valid example value, and the `Allowed Values` table
(REQ-020).
- @param section Owning section descriptor.
- @param param Parameter schema descriptor.
- @return Parameter node with documentation details.
- @satisfies REQ-020

### fn `pub fn build_print_root(payload: &Value, path: Option<&str>) -> Result<ConfigNode, ConfigError>` (L503-525)
- @brief Build the display root for `--print`.
- @details Without a path the virtual `Application_Configuration` root
carries the schema sections as children; with a canonical path
the requested node becomes the unconnected display root
followed by its real descendants, without invented ancestors
(REQ-019).
- @param payload Schema-shaped current configuration.
- @param path Raw canonical path, or `None` for the whole tree.
- @return Display root node.
- @exception ConfigError When `config::resolve_path` rejects the path (REQ-022).
- @satisfies REQ-019 REQ-022 DES-058

### fn `pub fn build_info_root(path: Option<&str>) -> Result<ConfigNode, ConfigError>` (L535-550)
- @brief Build the display root for `--info`.
- @details Same node set as `--print` with documentation headings and
detail formatters; a requested path renders that node as the
unconnected display root with its descendants (REQ-020).
- @param path Raw canonical path, or `None` for the whole schema.
- @return Display root node.
- @exception ConfigError When `config::resolve_path` rejects the path (REQ-022).
- @satisfies REQ-020 REQ-022 DES-058

### fn `fn render_tree_command(args: &[String], flag: &str, config_file: &Path, build: impl Fn(&Value, Option<&str>) -> Result<ConfigNode, ConfigError>,) -> Result<String, ConfigError>` `priv` (L564-575)
- @brief Load the display payload and render one configuration tree.
- @details Shared prologue of `--print` and `--info`: validates the
operand count against `flag`, bootstraps storage, loads the
schema-shaped display view (stale-schema tolerant, TST-008),
builds the display tree, and renders it. Complexity: O(file
length + output length).
- @param args CLI argument tokens excluding the program name.
- @param flag Command flag selecting the builder (`--print` or `--info`).
- @param config_file Global configuration file path.
- @param build Builder turning the payload and the optional path into the display root.
- @return Rendered tree text without trailing newline.
- @exception ConfigError On operand, file, path, or rendering failures.

### fn `pub fn handle_print(args: &[String], config_file: &Path, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L593-606)
- @brief Execute `--print [Path]` (REQ-019).
- @details Bootstraps storage, loads the schema-shaped display view via
`config::load_display` so content persisted by an older schema
version never blocks rendering (DES-010, TST-008), builds the
display tree, and prints the rendering on the success writer;
genuine failures (absent, unreadable, malformed JSON, or
non-object file; invalid operands or paths) print nothing on
the success writer and report one diagnostic with exit 1
(REQ-023).
- @param args CLI argument tokens excluding the program name.
- @param config_file Global configuration file path.
- @param out Writer receiving the tree on success.
- @param err Writer receiving the diagnostic on failure.
- @return `Ok(0)` on success; `Ok(1)` on failure.
- @exception io::Error When a writer fails.
- @satisfies REQ-019 REQ-023

### fn `pub fn handle_info(args: &[String], config_file: &Path, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L622-635)
- @brief Execute `--info [Path]` (REQ-020).
- @details Shares the renderer with `--print` and loads the same
schema-shaped display view so content persisted by an older
schema version never blocks rendering (DES-010, TST-008);
renders schema documentation with defaults and complete command
examples; genuine failures print nothing on the success writer
and report one diagnostic with exit 1 (REQ-023).
- @param args CLI argument tokens excluding the program name.
- @param config_file Global configuration file path.
- @param out Writer receiving the tree on success.
- @param err Writer receiving the diagnostic on failure.
- @return `Ok(0)` on success; `Ok(1)` on failure.
- @exception io::Error When a writer fails.
- @satisfies REQ-020 REQ-023

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`PREFIX_CONTINUE`|const|pub|27||
|`PREFIX_INDENT`|const|pub|30||
|`EDGE_BRANCH`|const|pub|33||
|`EDGE_LAST`|const|pub|36||
|`ROOT_HEADING_PRINT`|const|pub|39||
|`ROOT_HEADING_INFO`|const|pub|42||
|`ROOT_TOKEN`|const|priv|46||
|`TABLE_GLYPHS`|const|pub|57||
|`NodeKind`|enum|pub|63-70|pub enum NodeKind|
|`ConfigNode`|struct|pub|78-91|pub struct ConfigNode|
|`ConfigNode`|impl|priv|93-119|impl ConfigNode|
|`ConfigNode.new`|fn|pub|102-118|pub fn new(token: &str, canonical_path: Option<String>, k...|
|`display_width`|fn|pub|128-130|pub fn display_width(text: &str) -> usize|
|`format_table`|fn|pub|150-196|pub fn format_table(headers: &[&str], rows: &[Vec<String>...|
|`render_tree`|fn|pub|212-222|pub fn render_tree(root: &ConfigNode) -> String|
|`emit_node`|fn|priv|233-266|fn emit_node(node: &ConfigNode, ancestor_has_next: &[bool...|
|`json_string`|fn|priv|273-275|fn json_string(text: &str) -> String|
|`selection_rows`|fn|priv|281-290|fn selection_rows(param: &ParamSpec, current: &str) -> Ve...|
|`color_meaning`|fn|pub|301-310|pub fn color_meaning(token: &str) -> String|
|`current_value`|fn|priv|319-329|fn current_value<'a>(payload: &'a Value, section_token: &...|
|`section_heading`|fn|priv|329-334|fn section_heading(section: &SectionSpec) -> String|
|`build_print_section`|fn|pub|341-357|pub fn build_print_section(section: &SectionSpec, payload...|
|`build_print_parameter`|fn|pub|368-390|pub fn build_print_parameter(section: &SectionSpec, param...|
|`build_info_section`|fn|pub|399-421|pub fn build_info_section(section: &SectionSpec) -> Confi...|
|`build_info_parameter`|fn|pub|433-490|pub fn build_info_parameter(section: &SectionSpec, param:...|
|`build_print_root`|fn|pub|503-525|pub fn build_print_root(payload: &Value, path: Option<&st...|
|`build_info_root`|fn|pub|535-550|pub fn build_info_root(path: Option<&str>) -> Result<Conf...|
|`render_tree_command`|fn|priv|564-575|fn render_tree_command(args: &[String], flag: &str, confi...|
|`handle_print`|fn|pub|593-606|pub fn handle_print(args: &[String], config_file: &Path, ...|
|`handle_info`|fn|pub|622-635|pub fn handle_info(args: &[String], config_file: &Path, o...|


---

# core.rs | Rust | 342L | 27 symbols | 7 imports | 137 comments
> Path: `src/eastronsdmmonitor/core.rs`

## Imports
```
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::Command;
use super::management::PROGRAM_NAME;
use super::service;
use super::version_check::{CheckEnv, FetchError, FetchTarget, HttpTransport, Transport};
use super::{config, config_render, management, version_check};
```

## Definitions

- const `pub const VERSION: &str = env!("CARGO_PKG_VERSION");` (L28)
- const `const CONFIG_FLAGS: [&str; 6] = [` `priv` (L31)
- @brief Configuration CLI flags routed to the configuration subsystem (PRJ-006).
### trait `pub trait Runtime` (L46-70)
- @brief Read the current epoch seconds.
- @return Epoch seconds of the check attempt.

### fn `fn now_epoch(&self) -> i64` `priv` (L49-80)
- @brief Read the current epoch seconds.
- @brief Resolve the home directory deriving the cache and configuration paths (CTN-008).
- @return Epoch seconds of the check attempt.
- @return Home directory, or `None` when no home directory is resolvable.

### fn `fn home_dir(&self) -> Option<PathBuf>` `priv` (L53-80)
- @brief Resolve the home directory deriving the cache and configuration paths (CTN-008).
- @brief Report whether the current platform is Linux (CTN-009, A-09).
- @return Home directory, or `None` when no home directory is resolvable.
- @return `true` on Linux, `false` otherwise.

### fn `fn is_linux(&self) -> bool` `priv` (L57-80)
- @brief Report whether the current platform is Linux (CTN-009, A-09).
- @brief Spawn one management command with inherited standard streams.
- @param argv Exact argv of the management command.
- @return `true` on Linux, `false` otherwise.

### fn `fn run_command(&mut self, argv: &[&str]) -> io::Result<i32>` `priv` (L63-80)
- @brief Spawn one management command with inherited standard streams.
- @brief GET the JSON body of one version source over HTTPS.
- @param argv Exact argv of the management command.
- @param target Version source to query.
- @return Exit code of the terminated child process.
- @exception io::Error When the child cannot spawn.

### fn `fn fetch(&mut self, target: FetchTarget) -> Result<String, FetchError>` `priv` (L69-80)
- @brief GET the JSON body of one version source over HTTPS.
- @brief Production runtime binding the process environment and the `ureq` transport.
- @param target Version source to query.
- @return Response body text.
- @exception FetchError On HTTP status, timeout, transport, or payload failure.

### struct `pub struct SystemRuntime` `#[derive(Debug)]` (L80-83)
- @brief Blocking HTTPS transport of the version queries.

### impl `impl SystemRuntime` `priv` (L85-96)
- @brief Build the production runtime with the application identity.
- @details The transport carries the hardcoded 2-second timeout and the
- fn `pub fn new() -> Self` (L91-95)
  - @brief Build the production runtime with the application identity.
  - @details The transport carries the hardcoded 2-second timeout and the
`User-Agent` value `eastronsdmmonitor/<version>` (A-18).
  - @return Runtime instance.
  - @satisfies A-08 A-18 CTN-006

### impl `impl Default for SystemRuntime` `priv` (L98-104)
- @brief Build the default production runtime.
- @return Result of `SystemRuntime::new`.
- fn `fn default() -> Self` `priv` (L101-103)
  - @brief Build the default production runtime.
  - @return Result of `SystemRuntime::new`.

### impl `impl Runtime for SystemRuntime` `priv` (L106-147)
- @brief Read the current epoch seconds from the system clock.
- @return Epoch seconds.
- fn `fn now_epoch(&self) -> i64` `priv` (L109-111)
  - @brief Read the current epoch seconds from the system clock.
  - @return Epoch seconds.
- fn `fn home_dir(&self) -> Option<PathBuf>` `priv` (L115-120)
  - @brief Resolve the home directory from `$HOME`, then from the account database.
  - @return Home directory, or `None` when neither source is available.
- fn `fn is_linux(&self) -> bool` `priv` (L124-126)
  - @brief Report whether the compile-time target platform is Linux.
  - @return Result of `management::is_linux`.
- fn `fn run_command(&mut self, argv: &[&str]) -> io::Result<i32>` `priv` (L135-138)
  - @brief Spawn one management command with inherited standard streams.
  - @details Runs `argv` through `std::process::Command::status` and
returns the child exit code; a child terminated by a
signal yields `1`. Complexity: O(child lifetime).
  - @param argv Exact argv of the management command.
  - @return Exit code of the child, or `1` after a signal termination.
  - @exception io::Error When the child cannot spawn.
- fn `fn fetch(&mut self, target: FetchTarget) -> Result<String, FetchError>` `priv` (L144-146)
  - @brief GET the JSON body of one version source over HTTPS.
  - @param target Version source to query.
  - @return Response body text.
  - @exception FetchError On HTTP status, timeout, transport, or payload failure.

### struct `struct RuntimeTransport<'a>` `priv` (L153-174)
- @brief Runtime providing the HTTPS transport.
- @brief Cache file path derived from the runtime home directory (DES-007).

### impl `impl RuntimeTransport<'_>` `priv` (L162-178)
- @brief Epoch seconds captured once before the check (REQ-010).
- @brief Bind one runtime and capture its clock and cache path.
- @details An unresolvable home directory yields an empty cache path
- fn `fn new(runtime: &mut dyn Runtime) -> RuntimeTransport<'_>` `priv` (L168-178)
  - @brief Bind one runtime and capture its clock and cache path.
  - @details An unresolvable home directory yields an empty cache path
whose best-effort writes are ignored (REQ-046). Complexity: O(1).
  - @param runtime Runtime providing the clock, the home directory, and the transport.
  - @return Adapter holding the runtime and the captured values.

### impl `impl Transport for RuntimeTransport<'_>` `priv` (L182-189)
- @brief GET the JSON body of one version source over HTTPS.
- @param target Version source to query.
- @return Response body text.
- fn `fn fetch(&mut self, target: FetchTarget) -> Result<String, FetchError>` `priv` (L187-189)
  - @brief GET the JSON body of one version source over HTTPS.
  - @param target Version source to query.
  - @return Response body text.
  - @exception FetchError On HTTP status, timeout, transport, or payload failure.

### fn `fn check_environment<'a>(transport: &'a mut RuntimeTransport<'a>) -> CheckEnv<'a>` `priv` (L198-206)
- @brief Assemble the side-effect environment of one version-check execution.
- @details Reads the captured cache path and epoch from the adapter and
reborrows the adapter as the `Transport` of the environment.
Complexity: O(1).
- @param transport Adapter owned by the caller frame.
- @return Environment bound to `transport`.

### fn `pub fn dispatch(args: &[String], runtime: &mut dyn Runtime, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L242-311)
- @brief Execute the gated version check, then dispatch commands.
- @details Dispatch order: `--help` or no arguments yield the help
screen; `--ver` or `--version` yield the aligned three-row
version report fetching crates.io and GitHub with the gate
bypassed (REQ-002, REQ-027 to REQ-031); then `--upgrade`,
optionally with the `--dev` or `--develop` source modifier
(equivalent selectors, REQ-034) selecting the GitHub
development source (REQ-032, REQ-033) and the `--force`
auxiliary modifier forcing the full re-download and
reinstallation (REQ-035 to REQ-038); then `--uninstall`; then
the additive configuration CLI commands `--get`, `--set`,
`--unset`, `--print-raw`, `--print`, `--info` (PRJ-006);
unknown input falls back to the help screen. Non-report
invocations execute the gated crates.io check before dispatch
(REQ-007), suppressed entirely when the configuration switch
`version_check:disable-version-check` is enabled (REQ-043) and
always restored when the configuration is unreadable or missing
(REQ-044); `--ver` and `--version` bypass both the gate and the
switch (REQ-045, A-06). After the check, the single subcommand
word `service` enters the long-running service mode (REQ-054)
before any other routing. Existing management dispatch and
observable behavior are unchanged by the configuration branches
(REQ-016 to REQ-021). Complexity: O(argument count) plus the
cost of the selected handler.
- @param args CLI arguments excluding the program name.
- @param runtime Side-effect boundary of the dispatch.
- @param out Writer receiving command output (stdout).
- @param err Writer receiving diagnostics (stderr).
- @return `Ok(code)` with the process exit code: `0` on handled dispatch,
the return code of the spawned `cargo` subprocess for
`--upgrade` or `--uninstall`, or `1` for configuration CLI
failures (REQ-023).
- @exception io::Error When a writer fails.
- @satisfies REQ-001 REQ-002 REQ-007 REQ-016 REQ-017 REQ-018 REQ-019 REQ-020 REQ-021 REQ-027 REQ-028 REQ-029 REQ-030 REQ-031 REQ-032 REQ-033 REQ-034 REQ-035 REQ-036 REQ-037 REQ-038 REQ-042 REQ-043 REQ-044 REQ-045 REQ-054 A-06 PRJ-006 PRJ-010

### fn `pub fn run() -> i32` (L324-342)
- @brief Execute the CLI with the process arguments and the real I/O boundary.
- @details Collects the process arguments (non-UTF-8 arguments are
converted lossily), binds `SystemRuntime`, passes unlocked
`io::stdout()` and `io::stderr()` handles (per-write locking, so
long-running `service` mode never holds the global stderr mutex
while worker threads echo syslog messages to a TTY stderr), and
runs `dispatch`; an I/O failure of the output writers prints
`Error: <cause>` on stderr and yields exit code `1`. Complexity:
O(argument count) plus dispatch cost.
- @return Process exit code.
- @satisfies REQ-001 REQ-002 REQ-007 REQ-056 REQ-067 PRJ-003 PRJ-006

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`VERSION`|const|pub|28||
|`CONFIG_FLAGS`|const|priv|31||
|`Runtime`|trait|pub|46-70|pub trait Runtime|
|`now_epoch`|fn|priv|49-80|fn now_epoch(&self) -> i64|
|`home_dir`|fn|priv|53-80|fn home_dir(&self) -> Option<PathBuf>|
|`is_linux`|fn|priv|57-80|fn is_linux(&self) -> bool|
|`run_command`|fn|priv|63-80|fn run_command(&mut self, argv: &[&str]) -> io::Result<i32>|
|`fetch`|fn|priv|69-80|fn fetch(&mut self, target: FetchTarget) -> Result<String...|
|`SystemRuntime`|struct|pub|80-83|pub struct SystemRuntime|
|`SystemRuntime`|impl|priv|85-96|impl SystemRuntime|
|`SystemRuntime.new`|fn|pub|91-95|pub fn new() -> Self|
|`SystemRuntime`|impl|priv|98-104|impl Default for SystemRuntime|
|`SystemRuntime.default`|fn|priv|101-103|fn default() -> Self|
|`SystemRuntime`|impl|priv|106-147|impl Runtime for SystemRuntime|
|`SystemRuntime.now_epoch`|fn|priv|109-111|fn now_epoch(&self) -> i64|
|`SystemRuntime.home_dir`|fn|priv|115-120|fn home_dir(&self) -> Option<PathBuf>|
|`SystemRuntime.is_linux`|fn|priv|124-126|fn is_linux(&self) -> bool|
|`SystemRuntime.run_command`|fn|priv|135-138|fn run_command(&mut self, argv: &[&str]) -> io::Result<i32>|
|`SystemRuntime.fetch`|fn|priv|144-146|fn fetch(&mut self, target: FetchTarget) -> Result<String...|
|`RuntimeTransport`|struct|priv|153-174|struct RuntimeTransport<'a>|
|`RuntimeTransport`|impl|priv|162-178|impl RuntimeTransport<'_>|
|`RuntimeTransport.new`|fn|priv|168-178|fn new(runtime: &mut dyn Runtime) -> RuntimeTransport<'_>|
|`RuntimeTransport`|impl|priv|182-189|impl Transport for RuntimeTransport<'_>|
|`RuntimeTransport.fetch`|fn|priv|187-189|fn fetch(&mut self, target: FetchTarget) -> Result<String...|
|`check_environment`|fn|priv|198-206|fn check_environment<'a>(transport: &'a mut RuntimeTransp...|
|`dispatch`|fn|pub|242-311|pub fn dispatch(args: &[String], runtime: &mut dyn Runtim...|
|`run`|fn|pub|324-342|pub fn run() -> i32|


---

# management.rs | Rust | 327L | 18 symbols | 2 imports | 152 comments
> Path: `src/eastronsdmmonitor/management.rs`

## Imports
```
use std::io::{self, Write};
use super::core::Runtime;
```

## Definitions

- const `pub const PROGRAM_NAME: &str = "eastronsdmmonitor";` (L18)
- @brief Canonical program name used across help text and cargo commands.
- const `pub const DEVELOP_REPOSITORY_URL: &str = "https://github.com/Ogekuri/EastronSDMMonitor";` (L21)
- @brief Development source repository of the `--dev`/`--develop` upgrade variants (REQ-032).
- const `pub const DEVELOP_BRANCH: &str = "develop";` (L24)
- @brief Development branch installed by the `--dev`/`--develop` upgrade variants (REQ-032).
- const `pub const UPGRADE_COMMAND: [&str; 3] = ["cargo", "install", PROGRAM_NAME];` (L33)
- const `pub const UPGRADE_FORCE_COMMAND: [&str; 4] = ["cargo", "install", PROGRAM_NAME, "--force"];` (L42)
- const `pub const UPGRADE_DEVELOP_COMMAND: [&str; 6] = [` (L52)
- const `pub const UPGRADE_DEVELOP_FORCE_COMMAND: [&str; 7] = [` (L68)
- const `pub const UNINSTALL_COMMAND: [&str; 3] = ["cargo", "uninstall", PROGRAM_NAME];` (L82)
- const `const FLAG_COLUMN_WIDTH: usize = 11;` `priv` (L87)
### fn `pub fn is_linux() -> bool` (L97-99)

### fn `pub fn help_entry(flag: &str, description: &str) -> String` (L109-111)
- @brief Render one aligned help-screen entry line.
- @details Pads the flag column to `FLAG_COLUMN_WIDTH` characters, then
appends the dash separator and the description, matching the
REQ-001 template alignment byte for byte. Complexity: O(n).
- @param flag Command flag, option flag, or subcommand word (for example `--upgrade` or `service`).
- @param description Description text placed after the dash.
- @return Line shaped ` <flag padded to 11> - <description>`.
- @satisfies REQ-001 REQ-039

### fn `pub fn build_help_text(version: &str) -> String` (L126-194)
- @brief Render the full help screen text (REQ-001 template).
- @details The literal `(x.y.z)` slot of the template receives the
installed version (A-01); the `Management Commands:` section
lists every management command followed by the `service`
subcommand word of the service mode (REQ-039, PRJ-010, A-30),
the `Configuration Commands:` section lists every
configuration command (A-02, REQ-039), and the `Options:`
section documents the `--dev` and `--develop` source modifiers
and the `--force` modifier of `--upgrade` (REQ-034). The entry
order equals the REQ-001 template line order. Complexity: O(1).
- @param version Installed version in `x.y.z` format.
- @return Help text without trailing newline; the caller prints it.
- @satisfies REQ-001 REQ-039 A-01 A-02 A-30

### fn `pub fn upgrade_command(develop: bool, force: bool) -> &'static [&'static str]` (L210-217)
- @brief Select the exact upgrade argv for the requested variant.
- @details Mapping mandated by the SRS: `(false, false)` yields
`UPGRADE_COMMAND` (REQ-003); `(false, true)` yields
`UPGRADE_FORCE_COMMAND` (REQ-035, A-16); `(true, false)` yields
`UPGRADE_DEVELOP_COMMAND` (REQ-032); `(true, true)` yields
`UPGRADE_DEVELOP_FORCE_COMMAND` (REQ-036, A-16). The forcing
behavior applies only to the `--force` variants; the
non-forced variants run their upgrading argv without any
additional forcing flag (REQ-037). Complexity: O(1).
- @param develop `true` selects the GitHub development source; `--dev`
and `--develop` reach this selector as equivalent flags (REQ-034).
- @param force `true` selects the forced reinstallation variant.
- @return Exact argv of the requested upgrade variant.
- @satisfies REQ-003 REQ-032 REQ-034 REQ-035 REQ-036 REQ-037 A-16

### fn `pub fn print_help(version: &str, out: &mut dyn Write) -> io::Result<i32>` (L225-228)
- @brief Print the full help screen to the output writer.
- @param version Installed version in `x.y.z` format.
- @param out Writer receiving the help screen plus one trailing newline.
- @return Process exit code: always `0`.
- @exception io::Error When the writer fails.
- @satisfies REQ-001 PRJ-005

### fn `fn manual_fallback(flag: &str, command: &[&str]) -> String` `priv` (L236-241)
- @brief Render the non-Linux manual fallback of one management command.
- @details Two lines: the warning naming the flag, then the exact manual
command of the requested variant (REQ-004, REQ-006, REQ-033).
- @param flag Management flag that was requested (`--upgrade` or `--uninstall`).
- @param command Exact argv whose space-joined form is printed as manual command.
- @return Warning line and manual-command line, each newline-terminated.

### fn `pub fn cmd_upgrade(runtime: &mut dyn Runtime, develop: bool, force: bool, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L261-270)
- @brief Upgrade the installed binary through `cargo install` on Linux.
- @details On Linux the exact argv selected by `develop` and `force`
executes as a child process with inherited standard streams
and its exit code propagates (REQ-003, REQ-032, REQ-035,
REQ-036). On any other platform no process spawns; a warning
plus the matching manual command print instead (REQ-004,
REQ-033). An unspawnable `cargo` binary yields a stderr
diagnostic and exit code `1`.
- @param runtime Side-effect boundary providing platform detection and process spawn.
- @param develop `true` selects the GitHub development source (`--upgrade --dev`
or `--upgrade --develop`, REQ-034).
- @param force `true` selects the forced full re-download and reinstallation variant.
- @param out Writer receiving the manual fallback on non-Linux platforms.
- @param err Writer receiving the spawn diagnostic.
- @return `0` on manual fallback or successful child process; otherwise
the child exit code, or `1` when the child cannot spawn.
- @exception io::Error When a writer fails.
- @satisfies REQ-003 REQ-004 REQ-032 REQ-033 REQ-034 REQ-035 REQ-036 REQ-037 CTN-009

### fn `pub fn cmd_uninstall(runtime: &mut dyn Runtime, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L286-292)
- @brief Uninstall the binary through `cargo uninstall` on Linux.
- @details On Linux the exact `UNINSTALL_COMMAND` argv executes as a
child process with inherited standard streams and its exit
code propagates (REQ-005). On any other platform no process
spawns; a warning plus the manual command print instead
(REQ-006). An unspawnable `cargo` binary yields a stderr
diagnostic and exit code `1`.
- @param runtime Side-effect boundary providing platform detection and process spawn.
- @param out Writer receiving the manual fallback on non-Linux platforms.
- @param err Writer receiving the spawn diagnostic.
- @return `0` on manual fallback or successful child process; otherwise
the child exit code, or `1` when the child cannot spawn.
- @exception io::Error When a writer fails.
- @satisfies REQ-005 REQ-006 CTN-009

### fn `fn run_management_command(runtime: &mut dyn Runtime, flag: &str, command: &[&str], out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` `priv` (L309-327)
- @brief Execute one management command through the platform gate.
- @details Shared worker of `cmd_upgrade` and `cmd_uninstall`: non-Linux
platforms print the manual fallback and return `0`; Linux
spawns the argv through `Runtime::run_command` and propagates
its exit code. A spawn failure prints `Error: <cause>` on the
error writer and yields `1`.
- @param runtime Side-effect boundary providing platform detection and process spawn.
- @param flag Management flag named in the fallback warning.
- @param command Exact argv spawned on Linux.
- @param out Writer receiving the manual fallback on non-Linux platforms.
- @param err Writer receiving the spawn diagnostic.
- @return `0` on manual fallback or successful child process; otherwise
the child exit code, or `1` when the child cannot spawn.
- @exception io::Error When a writer fails.
- @satisfies REQ-004 REQ-006 CTN-009

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`PROGRAM_NAME`|const|pub|18||
|`DEVELOP_REPOSITORY_URL`|const|pub|21||
|`DEVELOP_BRANCH`|const|pub|24||
|`UPGRADE_COMMAND`|const|pub|33||
|`UPGRADE_FORCE_COMMAND`|const|pub|42||
|`UPGRADE_DEVELOP_COMMAND`|const|pub|52||
|`UPGRADE_DEVELOP_FORCE_COMMAND`|const|pub|68||
|`UNINSTALL_COMMAND`|const|pub|82||
|`FLAG_COLUMN_WIDTH`|const|priv|87||
|`is_linux`|fn|pub|97-99|pub fn is_linux() -> bool|
|`help_entry`|fn|pub|109-111|pub fn help_entry(flag: &str, description: &str) -> String|
|`build_help_text`|fn|pub|126-194|pub fn build_help_text(version: &str) -> String|
|`upgrade_command`|fn|pub|210-217|pub fn upgrade_command(develop: bool, force: bool) -> &'s...|
|`print_help`|fn|pub|225-228|pub fn print_help(version: &str, out: &mut dyn Write) -> ...|
|`manual_fallback`|fn|priv|236-241|fn manual_fallback(flag: &str, command: &[&str]) -> String|
|`cmd_upgrade`|fn|pub|261-270|pub fn cmd_upgrade(runtime: &mut dyn Runtime, develop: bo...|
|`cmd_uninstall`|fn|pub|286-292|pub fn cmd_uninstall(runtime: &mut dyn Runtime, out: &mut...|
|`run_management_command`|fn|priv|309-327|fn run_management_command(runtime: &mut dyn Runtime, flag...|


---

# mod.rs | Rust | 27L | 7 symbols | 0 imports | 19 comments
> Path: `src/eastronsdmmonitor/mod.rs`

## Definitions

- mod `pub mod colors;` (L21)
- @brief Root of the `eastronsdmmonitor` application module tree.
- @details Declares the seven distributed modules held under
`src/eastronsdmmonitor/` (DES-004, DES-009). `core` owns the
CLI dispatch and the injected side-effect boundary; the other
modules are independent leaves reached only from `core`
(`colors` additionally serves `version_check` and
`config_render`), so management commands, the version check,
the configuration subsystem, and the service mode stay isolated
from one another (DES-005, DES-006, DES-011, DES-111).
Module map:
- `core`: gated pre-dispatch, command routing, exit codes, `service` subcommand routing.
- `management`: help screen, `--upgrade`, `--uninstall`.
- `version_check`: HTTPS queries, idle-time cache, notifications, `--ver` report.
- `colors`: embedded internal color JSON document.
- `config`: canonical schema, validation, atomic persistence, configuration CLI handlers.
- `config_render`: shared data-driven tree and table renderer of `--print` and `--info`.
- `service`: long-running service mode: thread supervisor, lifecycle signals, PID file, syslog, unified HTTP/REST server (PRJ-010).
- @satisfies DES-004 DES-005 DES-006 DES-011 DES-111
- mod `pub mod config;` (L22)
- mod `pub mod config_render;` (L23)
- mod `pub mod core;` (L24)
- mod `pub mod management;` (L25)
- mod `pub mod service;` (L26)
- mod `pub mod version_check;` (L27)
## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`colors`|mod|pub|21||
|`config`|mod|pub|22||
|`config_render`|mod|pub|23||
|`core`|mod|pub|24||
|`management`|mod|pub|25||
|`service`|mod|pub|26||
|`version_check`|mod|pub|27||


---

# alerting.rs | Rust | 1753L | 68 symbols | 11 imports | 306 comments
> Path: `src/eastronsdmmonitor/service/alerting.rs`

## Imports
```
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
```

## Definitions

- const `pub const TICK: Duration = Duration::from_millis(100);` (L39)
- @brief Scheduler sleep tick observing the stop token at least ten times per second (DES-114).
- const `const DISPLAY_REFRESH: Duration = Duration::from_secs(1);` `priv` (L42)
- @brief Board projection refresh cadence keeping live hysteresis countdowns fresh in the UI.
- const `const DEACTIVATE_RETRIES: u32 = 3;` `priv` (L45)
- @brief Maximum bounded attempts to de-energize the physical alarm relay (REQ-108).
- const `const DEACTIVATE_RETRY_DELAY: Duration = Duration::from_millis(250);` `priv` (L48)
- @brief Delay between bounded physical alarm deactivation retries.
### enum `pub enum AlertPhase` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L52-61)
- @brief Combined power is below threshold and alarm is inactive.
- @brief Combined power meets or exceeds threshold; waiting for hysteresis confirmation.

### impl `impl AlertPhase` `priv` (L63-74)
- @brief Canonical lowercase state label exposed in `/api/status` (REQ-102, REQ-109).
- @return One of `"normal"`, `"arming"`, `"armed"`, `"disarming"`.
- fn `pub const fn label(self) -> &'static str` (L67-73)

### fn `pub const fn is_alarm_active(self) -> bool` `#[must_use]` (L79-81)

### enum `pub enum AlertTransition` `#[derive(Debug, Clone, Copy, PartialEq)]` (L86-105)
- @brief No confirmed alarm activation or recovery occurred on this evaluation.
- @brief Alarm confirmed active after holding above threshold for the hysteresis window.

### struct `pub struct AlertStateMachine` `#[derive(Debug, Clone, PartialEq, Eq)]` (L111-120)
- @brief Current FSM state.
- @brief Start epoch of the active intermediate hysteresis countdown (`Arming` or `Disarming`).

### impl `impl Default for AlertStateMachine` `priv` (L122-128)
- @brief Initialize in `AlertPhase::Normal` with no active timers.
- @return Fresh state machine.
- fn `fn default() -> Self` `priv` (L125-127)
  - @brief Initialize in `AlertPhase::Normal` with no active timers.
  - @return Fresh state machine.

### impl `impl AlertStateMachine` `priv` (L130-327)
- @brief Initialize in `AlertPhase::Normal` with no active timers.
- @return Fresh state machine.
- fn `pub const fn new() -> Self` (L134-141)
- fn `pub const fn phase(&self) -> AlertPhase` (L146-148)
- fn `pub const fn armed_since(&self) -> Option<i64>` (L153-155)
- fn `pub const fn last_transition_epoch(&self) -> Option<i64>` (L160-162)
- fn `pub fn hysteresis_elapsed(&self, now_epoch: i64) -> u64` (L169-176)
- fn `pub fn hysteresis_remaining(&self, hysteresis_seconds: u64, now_epoch: i64) -> u64` (L185-192)
- fn `pub fn armed_duration(&self, now_epoch: i64) -> u64` (L199-202)
- fn `pub fn evaluate(&mut self, power_watts: Option<f64>, threshold_watts: f64, hysteresis_seconds: u64, now_epoch: i64,) -> AlertTransition` (L218-326)
  - @brief Advance the state machine by one power sample evaluation (REQ-100 to REQ-102).
  - @details When `power_watts` is `None` (or non-finite), cancels any pending
intermediate phase (`Arming -> Normal`, `Disarming -> Armed`) while
preserving the committed state (`Normal` or `Armed`). When `power >= threshold`,
starts or advances `Arming` toward `Armed` (immediate if `hysteresis_seconds == 0`),
or cancels `Disarming` back to `Armed`. When `power < threshold`, cancels `Arming`
back to `Normal`, or starts/advances `Disarming` toward `Normal` (immediate if
`hysteresis_seconds == 0`). Complexity: O(1).
  - @param power_watts Latest combined active power in Watts, or `None` when unavailable.
  - @param threshold_watts Alarm threshold in Watts.
  - @param hysteresis_seconds Symmetric hysteresis window in seconds (`0` disables hysteresis).
  - @param now_epoch Current UTC epoch seconds.
  - @return Confirmed `AlertTransition::Armed`, `AlertTransition::Disarmed`, or `AlertTransition::None`.
  - @satisfies REQ-100 REQ-101 REQ-102

### enum `pub enum ProlongedPhase` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L331-344)
- @brief Combined power is below the prolonged-tolerance threshold (unlimited-time zone).
- @brief Combined power meets or exceeds threshold; waiting for start hysteresis.

### impl `impl ProlongedPhase` `priv` (L346-359)
- @brief Canonical lowercase state label exposed in `/api/status` (REQ-109, REQ-157).
- @return One of `"normal"`, `"arming"`, `"counting"`, `"disarming_counting"`, `"armed"`, `"disarming"`.
- fn `pub const fn label(self) -> &'static str` (L350-358)

### fn `pub const fn is_alarm_active(self) -> bool` `#[must_use]` (L364-366)

### enum `pub enum ProlongedTransition` `#[derive(Debug, Clone, Copy, PartialEq)]` (L371-410)
- @brief No notification-worthy transition occurred on this evaluation.
- @brief Prolonged-tolerance tracking started (Pushover + Web Push; no Modbus alarm).

### struct `pub struct ProlongedStateMachine` `#[derive(Debug, Clone, PartialEq, Eq)]` (L417-428)
- @brief Current prolonged-tolerance FSM phase.
- @brief Start epoch of pending hysteresis transition (`Arming`, `DisarmingCounting`, `Disarming`).

### impl `impl Default for ProlongedStateMachine` `priv` (L430-436)
- @brief Initialize in `ProlongedPhase::Normal` with no active timers.
- @return Fresh state machine.
- fn `fn default() -> Self` `priv` (L433-435)
  - @brief Initialize in `ProlongedPhase::Normal` with no active timers.
  - @return Fresh state machine.

### impl `impl ProlongedStateMachine` `priv` (L438-745)
- @brief Initialize in `ProlongedPhase::Normal` with no active timers.
- @return Fresh state machine.
- fn `pub const fn new() -> Self` (L442-450)
- fn `pub const fn phase(&self) -> ProlongedPhase` (L455-457)
- fn `pub const fn counting_since(&self) -> Option<i64>` (L462-464)
- fn `pub const fn armed_since(&self) -> Option<i64>` (L469-471)
- fn `pub const fn last_transition_epoch(&self) -> Option<i64>` (L476-478)
- fn `pub fn hysteresis_elapsed(&self, now_epoch: i64) -> u64` (L484-494)
- fn `pub fn hysteresis_remaining(&self, hysteresis_seconds: u64, now_epoch: i64) -> u64` (L501-510)
- fn `pub fn counting_elapsed(&self, now_epoch: i64) -> u64` (L516-519)
- fn `pub fn counting_remaining(&self, prolonged_seconds: u64, now_epoch: i64) -> u64` (L526-533)
- fn `pub fn armed_duration(&self, now_epoch: i64) -> u64` (L539-542)
- fn `pub fn evaluate(&mut self, power_watts: Option<f64>, threshold_watts: f64, prolonged_seconds: u64, hysteresis_seconds: u64, now_epoch: i64,) -> ProlongedTransition` (L555-744)
  - @brief Advance the prolonged-tolerance state machine by one power sample evaluation (REQ-157 to REQ-159).
  - @details Missing or non-finite power cancels any pending intermediate hysteresis
(`Arming -> Normal`, `DisarmingCounting -> Counting`, `Disarming -> Armed`)
without dropping an active prolonged countdown. Complexity: O(1).
  - @param power_watts Latest combined active power in Watts, or `None` when unavailable.
  - @param threshold_watts Prolonged-tolerance threshold in Watts.
  - @param prolonged_seconds Configured prolonged countdown in seconds (`prolonged_minutes * 60`).
  - @param hysteresis_seconds Configured prolonged hysteresis window in seconds (`0` disables hysteresis).
  - @param now_epoch Current UTC epoch seconds.
  - @return Emitted `ProlongedTransition`.
  - @satisfies REQ-157 REQ-158 REQ-159

### struct `struct AlertSettings` `priv` `#[derive(Debug, Clone, PartialEq, Eq)]` (L749-774)
- @brief Evaluation period (REQ-099).
- @brief Rapid-trip threshold in Watts (REQ-100).

### impl `impl AlertSettings` `priv` (L776-849)
- @brief Decode alerting settings from the shared effective configuration.
- @details Complexity: O(1).
- @param context Execution context holding the configuration handle.
- fn `fn load(context: &ServiceContext) -> Result<Self, ServiceError>` `priv` (L782-835)
  - @brief Decode alerting settings from the shared effective configuration.
  - @details Complexity: O(1).
  - @param context Execution context holding the configuration handle.
  - @return Validated `AlertSettings`.
  - @exception ServiceError::Failure On a poisoned lock or malformed schema branch.
- fn `fn pushover_configured(&self) -> bool` `priv` (L839-841)
  - @brief Report whether both Pushover user and token are configured (REQ-104).
  - @return `true` when both fields are non-empty.
- fn `fn alarm_target(&self) -> Option<(SocketAddr, u8, u16)>` `priv` (L845-848)
  - @brief Physical alarm target tuple `(endpoint, unit, coil)` when configured.
  - @return `Some((endpoint, unit, coil))` or `None`.

### struct `struct AlertTelemetry` `priv` `#[derive(Debug, Default)]` (L853-870)
- @brief Last observed combined active power in Watts.
- @brief UTC epoch seconds of the most recent evaluation.

### struct `struct PushoverTickTracker` `priv` `#[derive(Debug, Default)]` (L876-885)
- @brief Number of Pushover delivery attempts performed during this tick.
- @brief Latest Pushover event label attempted during this tick.

### impl `impl PushoverTickTracker` `priv` (L887-899)
- @brief Record the result of one Pushover delivery attempt in the current tick.
- @param event Canonical event label (`"armed"`, `"disarmed"`, `"prolonged_*"`).
- @param epoch UTC epoch seconds of the attempt.
- fn `fn record(&mut self, event: &'static str, epoch: i64, outcome: Result<(), String>)` `priv` (L892-898)
  - @brief Record the result of one Pushover delivery attempt in the current tick.
  - @param event Canonical event label (`"armed"`, `"disarmed"`, `"prolonged_*"`).
  - @param epoch UTC epoch seconds of the attempt.
  - @param outcome Delivery result (`Ok(())` or `Err(error)`).

### fn `fn apply(&self, telemetry: &mut AlertTelemetry)` `priv` (L907-926)
- @brief Commit accumulated same-tick outcomes into persistent `AlertTelemetry` (REQ-109).
- @details Leaves `telemetry` unchanged when no Pushover send was attempted in this tick.
Clears `last_pushover_error` only when every attempt in the tick succeeded;
preserves or aggregates errors otherwise. Complexity: O(errors.len()).
- @param telemetry Mutable persistent alerting telemetry.
- @satisfies REQ-109

### fn `pub fn format_notification(transition: AlertTransition, threshold_watts: u16, token: &str, user: &str, priority: i8,) -> Option<PushoverMessage>` `#[must_use]` (L941-982)

### fn `pub fn format_prolonged_notification(transition: ProlongedTransition, threshold_watts: u16, prolonged_minutes: u16, token: &str, user: &str, priority: i8,) -> Option<PushoverMessage>` `#[must_use]` (L997-1073)

### fn `fn deactivate_relay_with_retry(bus: &ModbusBus, target: (SocketAddr, u8, u16), logger: &SyslogLogger,) -> Result<(), String>` `priv` (L1084-1111)
- @brief De-energize one physical RS-485 alarm coil with bounded retries (REQ-108).
- @details Retries up to `DEACTIVATE_RETRIES` times with `DEACTIVATE_RETRY_DELAY`
between failures so a transient RS-485 glitch does not leave the relay stuck ON.
Complexity: O(DEACTIVATE_RETRIES).
- @param bus Shared Modbus RTU bus.
- @param target `(endpoint, unit, coil)` to de-energize.
- @param logger Logger receiving warnings and `DebugSection::Alerting` traces.
- @return `Ok(())` once confirmed OFF; `Err(diagnostic)` if all attempts fail.
- @satisfies REQ-089 REQ-108

### fn `fn activate_relay(bus: &ModbusBus, target: (SocketAddr, u8, u16), logger: &SyslogLogger,) -> Result<(), String>` `priv` (L1119-1140)
- @brief Energize one physical RS-485 alarm coil over the shared bus (REQ-107).
- @param bus Shared Modbus RTU bus.
- @param target `(endpoint, unit, coil)` to energize.
- @param logger Logger receiving warnings and `DebugSection::Alerting` traces.
- @return `Ok(())` once confirmed ON; `Err(diagnostic)` on transport/framing error.
- @satisfies REQ-089 REQ-107

### fn `fn publish(context: &ServiceContext, settings: &AlertSettings, fsm: &AlertStateMachine, prolonged_fsm: &ProlongedStateMachine, telemetry: &AlertTelemetry, now_epoch: i64,)` `priv` (L1150-1209)
- @brief Publish the live alerting snapshot onto `ServiceBoard::alerting` (REQ-109).
- @details Complexity: O(1).
- @param context Execution context holding the shared board.
- @param settings Active alerting settings.
- @param fsm Current alerting state machine.
- @param telemetry Latest runtime telemetry.
- @param now_epoch Current UTC epoch seconds.
- @satisfies REQ-109

### struct `pub struct Alerting` (L1215-1218)
- @brief Pushover notification delivery backend.

### impl `impl Alerting` `priv` (L1220-1423)
- @brief Build the production alerting runner using `HttpPushoverSender`.
- @return Runner instance.
- fn `pub fn new() -> Self` (L1224-1228)
- fn `pub fn with_sender(sender: Arc<dyn PushoverSender>) -> Self` (L1234-1236)
- fn `fn dispatch_pushover(&self, settings: &AlertSettings, transition: AlertTransition, tick_tracker: &mut PushoverTickTracker, logger: &SyslogLogger,)` `priv` (L1243-1296)
  - @brief Deliver a Pushover notification if configured and record same-tick telemetry (REQ-104, REQ-105, REQ-109).
  - @param settings Active alerting settings.
  - @param transition Confirmed alarm transition.
  - @param tick_tracker Mutable per-tick Pushover telemetry accumulator.
  - @param logger Logger receiving notices, warnings, and `DebugSection::Pushover` traces.
- fn `fn dispatch_prolonged_pushover(&self, settings: &AlertSettings, transition: ProlongedTransition, tick_tracker: &mut PushoverTickTracker, logger: &SyslogLogger,)` `priv` (L1303-1353)
  - @brief Deliver a prolonged-tolerance Pushover notification if configured and record same-tick telemetry (REQ-104, REQ-109, REQ-158, REQ-159).
  - @param settings Active alerting settings.
  - @param transition Confirmed prolonged-tolerance transition.
  - @param tick_tracker Mutable per-tick Pushover telemetry accumulator.
  - @param logger Logger receiving notices, warnings, and `DebugSection::Pushover` traces.
- fn `fn sync_physical_alarm(bus: &ModbusBus, settings: &AlertSettings, desired_active: bool, telemetry: &mut AlertTelemetry, logger: &SyslogLogger,)` `priv` (L1364-1422)
  - @brief Reconcile the physical RS-485 alarm relay state against the desired alarm state.
  - @details De-energizes any superseded target when settings changed, energizes
the configured target while the alarm is active (retrying on failure),
and de-energizes with bounded retries when the alarm returns to `Normal`.
  - @param bus Shared Modbus RTU bus.
  - @param settings Active alerting settings.
  - @param desired_active Whether the FSM is in an active alarm phase (`Armed`/`Disarming`).
  - @param telemetry Mutable telemetry updated with relay confirmation and errors.
  - @param logger Logger receiving diagnostics.

### impl `impl Default for Alerting` `priv` (L1425-1431)
- @brief Build the default production alerting runner.
- @return Result of `Alerting::new`.
- fn `fn default() -> Self` `priv` (L1428-1430)
  - @brief Build the default production alerting runner.
  - @return Result of `Alerting::new`.

### fn `fn sleep_tick(stop: &StopToken)` `priv` (L1435-1439)
- @brief Observe a sleep interval while polling `stop` at `TICK` resolution (DES-114).
- @param stop Stop token.

### impl `impl Service for Alerting` `priv` (L1441-1753)
- @brief Monitor combined active power, apply hysteresis, notify, and drive the RS-485 alarm until stopped.
- @details Polls `context.stop` every `TICK` (100 ms, DES-114); reloads
- fn `fn run(&self, context: ServiceContext) -> Result<(), ServiceError>` `priv` (L1454-1752)
  - @brief Monitor combined active power, apply hysteresis, notify, and drive the RS-485 alarm until stopped.
  - @details Polls `context.stop` every `TICK` (100 ms, DES-114); reloads
effective alerting settings live on every tick; evaluates the
latest combined active power every `check-seconds`; refreshes
the REST board at least once per second so hysteresis progress
bars update smoothly; deactivates any energized physical relay
before returning on cooperative stop (REQ-108).
Complexity: O(process lifetime).
  - @param context Execution context of the current run.
  - @return `Ok(())` after cooperative stop.
  - @exception ServiceError::Failure On invalid alerting configuration or poisoned config lock.
  - @satisfies DES-113 DES-114 DES-127 REQ-099 REQ-100 REQ-101 REQ-102 REQ-103 REQ-104 REQ-105 REQ-106 REQ-107 REQ-108 REQ-109 REQ-112

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`TICK`|const|pub|39||
|`DISPLAY_REFRESH`|const|priv|42||
|`DEACTIVATE_RETRIES`|const|priv|45||
|`DEACTIVATE_RETRY_DELAY`|const|priv|48||
|`AlertPhase`|enum|pub|52-61|pub enum AlertPhase|
|`AlertPhase`|impl|priv|63-74|impl AlertPhase|
|`AlertPhase.label`|fn|pub|67-73|pub const fn label(self) -> &'static str|
|`is_alarm_active`|fn|pub|79-81|pub const fn is_alarm_active(self) -> bool|
|`AlertTransition`|enum|pub|86-105|pub enum AlertTransition|
|`AlertStateMachine`|struct|pub|111-120|pub struct AlertStateMachine|
|`AlertStateMachine`|impl|priv|122-128|impl Default for AlertStateMachine|
|`AlertStateMachine.default`|fn|priv|125-127|fn default() -> Self|
|`AlertStateMachine`|impl|priv|130-327|impl AlertStateMachine|
|`AlertStateMachine.new`|fn|pub|134-141|pub const fn new() -> Self|
|`AlertStateMachine.phase`|fn|pub|146-148|pub const fn phase(&self) -> AlertPhase|
|`AlertStateMachine.armed_since`|fn|pub|153-155|pub const fn armed_since(&self) -> Option<i64>|
|`AlertStateMachine.last_transition_epoch`|fn|pub|160-162|pub const fn last_transition_epoch(&self) -> Option<i64>|
|`AlertStateMachine.hysteresis_elapsed`|fn|pub|169-176|pub fn hysteresis_elapsed(&self, now_epoch: i64) -> u64|
|`AlertStateMachine.hysteresis_remaining`|fn|pub|185-192|pub fn hysteresis_remaining(&self, hysteresis_seconds: u6...|
|`AlertStateMachine.armed_duration`|fn|pub|199-202|pub fn armed_duration(&self, now_epoch: i64) -> u64|
|`AlertStateMachine.evaluate`|fn|pub|218-326|pub fn evaluate(&mut self, power_watts: Option<f64>, thre...|
|`ProlongedPhase`|enum|pub|331-344|pub enum ProlongedPhase|
|`ProlongedPhase`|impl|priv|346-359|impl ProlongedPhase|
|`ProlongedPhase.label`|fn|pub|350-358|pub const fn label(self) -> &'static str|
|`is_alarm_active`|fn|pub|364-366|pub const fn is_alarm_active(self) -> bool|
|`ProlongedTransition`|enum|pub|371-410|pub enum ProlongedTransition|
|`ProlongedStateMachine`|struct|pub|417-428|pub struct ProlongedStateMachine|
|`ProlongedStateMachine`|impl|priv|430-436|impl Default for ProlongedStateMachine|
|`ProlongedStateMachine.default`|fn|priv|433-435|fn default() -> Self|
|`ProlongedStateMachine`|impl|priv|438-745|impl ProlongedStateMachine|
|`ProlongedStateMachine.new`|fn|pub|442-450|pub const fn new() -> Self|
|`ProlongedStateMachine.phase`|fn|pub|455-457|pub const fn phase(&self) -> ProlongedPhase|
|`ProlongedStateMachine.counting_since`|fn|pub|462-464|pub const fn counting_since(&self) -> Option<i64>|
|`ProlongedStateMachine.armed_since`|fn|pub|469-471|pub const fn armed_since(&self) -> Option<i64>|
|`ProlongedStateMachine.last_transition_epoch`|fn|pub|476-478|pub const fn last_transition_epoch(&self) -> Option<i64>|
|`ProlongedStateMachine.hysteresis_elapsed`|fn|pub|484-494|pub fn hysteresis_elapsed(&self, now_epoch: i64) -> u64|
|`ProlongedStateMachine.hysteresis_remaining`|fn|pub|501-510|pub fn hysteresis_remaining(&self, hysteresis_seconds: u6...|
|`ProlongedStateMachine.counting_elapsed`|fn|pub|516-519|pub fn counting_elapsed(&self, now_epoch: i64) -> u64|
|`ProlongedStateMachine.counting_remaining`|fn|pub|526-533|pub fn counting_remaining(&self, prolonged_seconds: u64, ...|
|`ProlongedStateMachine.armed_duration`|fn|pub|539-542|pub fn armed_duration(&self, now_epoch: i64) -> u64|
|`ProlongedStateMachine.evaluate`|fn|pub|555-744|pub fn evaluate(&mut self, power_watts: Option<f64>, thre...|
|`AlertSettings`|struct|priv|749-774|struct AlertSettings|
|`AlertSettings`|impl|priv|776-849|impl AlertSettings|
|`AlertSettings.load`|fn|priv|782-835|fn load(context: &ServiceContext) -> Result<Self, Service...|
|`AlertSettings.pushover_configured`|fn|priv|839-841|fn pushover_configured(&self) -> bool|
|`AlertSettings.alarm_target`|fn|priv|845-848|fn alarm_target(&self) -> Option<(SocketAddr, u8, u16)>|
|`AlertTelemetry`|struct|priv|853-870|struct AlertTelemetry|
|`PushoverTickTracker`|struct|priv|876-885|struct PushoverTickTracker|
|`PushoverTickTracker`|impl|priv|887-899|impl PushoverTickTracker|
|`PushoverTickTracker.record`|fn|priv|892-898|fn record(&mut self, event: &'static str, epoch: i64, out...|
|`apply`|fn|priv|907-926|fn apply(&self, telemetry: &mut AlertTelemetry)|
|`format_notification`|fn|pub|941-982|pub fn format_notification(transition: AlertTransition, t...|
|`format_prolonged_notification`|fn|pub|997-1073|pub fn format_prolonged_notification(transition: Prolonge...|
|`deactivate_relay_with_retry`|fn|priv|1084-1111|fn deactivate_relay_with_retry(bus: &ModbusBus, target: (...|
|`activate_relay`|fn|priv|1119-1140|fn activate_relay(bus: &ModbusBus, target: (SocketAddr, u...|
|`publish`|fn|priv|1150-1209|fn publish(context: &ServiceContext, settings: &AlertSett...|
|`Alerting`|struct|pub|1215-1218|pub struct Alerting|
|`Alerting`|impl|priv|1220-1423|impl Alerting|
|`Alerting.new`|fn|pub|1224-1228|pub fn new() -> Self|
|`Alerting.with_sender`|fn|pub|1234-1236|pub fn with_sender(sender: Arc<dyn PushoverSender>) -> Self|
|`Alerting.dispatch_pushover`|fn|priv|1243-1296|fn dispatch_pushover(&self, settings: &AlertSettings, tra...|
|`Alerting.dispatch_prolonged_pushover`|fn|priv|1303-1353|fn dispatch_prolonged_pushover(&self, settings: &AlertSet...|
|`Alerting.sync_physical_alarm`|fn|priv|1364-1422|fn sync_physical_alarm(bus: &ModbusBus, settings: &AlertS...|
|`Alerting`|impl|priv|1425-1431|impl Default for Alerting|
|`Alerting.default`|fn|priv|1428-1430|fn default() -> Self|
|`sleep_tick`|fn|priv|1435-1439|fn sleep_tick(stop: &StopToken)|
|`Alerting`|impl|priv|1441-1753|impl Service for Alerting|
|`Alerting.run`|fn|priv|1454-1752|fn run(&self, context: ServiceContext) -> Result<(), Serv...|


---

# auto_update.rs | Rust | 1698L | 81 symbols | 20 imports | 290 comments
> Path: `src/eastronsdmmonitor/service/auto_update.rs`

## Imports
```
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use std::os::unix::fs::PermissionsExt;
use flate2::read::GzDecoder;
use ring::digest::{digest, SHA256};
use serde_json::{json, Value};
use tar::Archive;
use super::pushover::{HttpPushoverSender, PushoverMessage, PushoverSender};
use super::syslog::{DebugSection, SyslogLogger};
use crate::eastronsdmmonitor::config;
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
use crate::eastronsdmmonitor::version_check::{self, CRATES_IO_ENDPOINT};
use std::fmt::Write as _;
```

## Definitions

- const `const SHORT_PROGRAM_NAME: &str = "sdm";` `priv` (L55)
- @brief Sibling short-name executable updated alongside the primary binary when present (DES-003, REQ-139).
- const `pub const TARGET_TRIPLE: &str = env!("EASTRON_TARGET_TRIPLE");` (L58)
- @brief Compiled Rust target triple embedded at build time by `build.rs` (DES-135).
- const `pub const PENDING_UPDATE_RELATIVE_PATH: [&str; 3] = [".cache", PROGRAM_NAME, "pending_update.json"];` (L61)
- @brief Relative path segments of the post-restart pending update marker under `$HOME` (REQ-142).
- const `pub const ALLOWED_UPDATE_HOSTS: [&str; 4] = [` (L64)
- @brief Strict HTTPS host allowlist for all auto-update network requests and redirects (REQ-136).
- const `pub const GITHUB_RELEASE_DOWNLOAD_BASE: &str =` (L72)
- @brief GitHub Release download URL base (REQ-136).
- const `pub const TICK: Duration = Duration::from_millis(200);` (L76)
- @brief Scheduler sleep tick observing the stop token at least five times per second (DES-114).
- const `pub const METADATA_TIMEOUT: Duration = Duration::from_secs(10);` (L79)
- @brief Timeout budget for crates.io metadata and `SHA256SUMS` requests.
- const `pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);` (L82)
- @brief Timeout budget for release tarball downloads.
- const `pub const SMOKE_TEST_TIMEOUT: Duration = Duration::from_secs(10);` (L85)
- @brief Timeout budget for each pre-rename smoke-test subprocess invocation (REQ-139).
- const `pub const MAX_METADATA_BYTES: usize = 256 * 1024;` (L88)
- @brief Maximum accepted byte length for crates.io JSON or `SHA256SUMS` text responses.
- const `pub const MAX_ARCHIVE_BYTES: usize = 64 * 1024 * 1024;` (L91)
- @brief Maximum accepted byte length for downloaded release `.tar.gz` archives (64 MiB).
- const `pub const MAX_EXTRACTED_BINARY_BYTES: u64 = 64 * 1024 * 1024;` (L94)
- @brief Maximum accepted byte length for one extracted binary inside the release archive (64 MiB).
- const `pub const MAX_REDIRECTS: usize = 5;` (L97)
- @brief Maximum HTTPS redirects followed when downloading release assets (REQ-136).
- const `pub const INITIAL_BACKOFF_SECONDS: u64 = 60;` (L100)
- @brief Initial exponential backoff delay in seconds after a transient error (REQ-140).
- const `pub const MAX_BACKOFF_SECONDS: u64 = 3600;` (L103)
- @brief Maximum exponential backoff delay in seconds after consecutive transient errors (REQ-140).
### enum `pub enum RestartMode` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L107-112)
- @brief Running under `systemd` (`INVOCATION_ID` present): exit `3` via `SIGUSR2`.
- @brief Running outside `systemd`: clean shutdown followed by safe `CommandExt::exec`.

### impl `impl RestartMode` `priv` (L114-123)
- @brief Canonical lowercase label exposed in `/api/status` and `pending_update.json`.
- @return `"systemd"` or `"exec"`.
- fn `pub const fn label(self) -> &'static str` (L118-122)

### fn `pub fn detect() -> Self` `#[must_use]` (L130-135)

### enum `pub enum UpdateFetchError` `#[derive(Debug, Clone, PartialEq, Eq)]` (L140-153)
- @brief URL rejected by the strict HTTPS host allowlist (REQ-136).
- @brief HTTP 404 Not Found (e.g., release asset not yet uploaded).

### impl `impl fmt::Display for UpdateFetchError` `priv` (L155-168)
- @brief Render a single-line English diagnostic.
- fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L157-167)
  - @brief Render a single-line English diagnostic.

- impl `impl std::error::Error for UpdateFetchError {}` `priv` (L171)
### trait `pub trait UpdateTransport: Send + Sync` (L177-203)
- @brief Download a UTF-8 text resource over HTTPS up to `max_bytes`.
- @param url Target HTTPS URL (must satisfy `validate_https_url`).
- @param max_bytes Maximum accepted byte length.

### fn `fn fetch_text(&self, url: &str, max_bytes: usize, timeout: Duration,) -> Result<String, UpdateFetchError>` `priv` (L184-212)
- @brief Download a UTF-8 text resource over HTTPS up to `max_bytes`.
- @brief Download a binary resource over HTTPS up to `max_bytes`.
- @param url Target HTTPS URL (must satisfy `validate_https_url`).
- @param max_bytes Maximum accepted byte length.
- @param timeout Global request budget.
- @return UTF-8 body string.
- @exception UpdateFetchError On policy rejection, HTTP error, size limit, timeout, or transport failure.

### fn `fn fetch_bytes(&self, url: &str, max_bytes: usize, timeout: Duration,) -> Result<Vec<u8>, UpdateFetchError>` `priv` (L197-212)
- @brief Download a binary resource over HTTPS up to `max_bytes`.
- @brief Validate that a URL uses HTTPS and targets one of `ALLOWED_UPDATE_HOSTS` (REQ-136).
- @param url Target HTTPS URL (must satisfy `validate_https_url`).
- @param max_bytes Maximum accepted byte length.
- @param timeout Global request budget.
- @return Raw response bytes.
- @exception UpdateFetchError On policy rejection, HTTP error, size limit, timeout, or transport failure.

### fn `pub fn validate_https_url(url: &str) -> Result<String, String>` (L212-235)
- @brief Validate that a URL uses HTTPS and targets one of `ALLOWED_UPDATE_HOSTS` (REQ-136).
- @details Rejects non-HTTPS schemes, userinfo (`@`), whitespace, control characters,
non-443 explicit ports, and any host outside `ALLOWED_UPDATE_HOSTS`.
Complexity: O(url length).
- @param url Candidate URL string.
- @return `Ok(lowercase_host)` when allowed, or `Err(reason)` when rejected.
- @satisfies REQ-136

### struct `pub struct HttpUpdateTransport` `#[derive(Debug, Clone)]` (L239-242)
- @brief `User-Agent` header value sent on every request.

### impl `impl HttpUpdateTransport` `priv` (L244-319)
- @brief Construct the production transport carrying the application `User-Agent`.
- @return Configured `HttpUpdateTransport`.
- fn `pub fn new() -> Self` (L248-252)
- fn `fn get_bytes(&self, url: &str, max_bytes: usize, timeout: Duration,) -> Result<Vec<u8>, UpdateFetchError>` `priv` (L261-318)
  - @brief Execute a bounded HTTPS GET following up to `MAX_REDIRECTS` allowlisted redirects.
  - @param url Initial HTTPS URL.
  - @param max_bytes Maximum body length in bytes.
  - @param timeout Global request budget per hop.
  - @return Raw response bytes.
  - @exception UpdateFetchError On allowlist violation, redirect loop, HTTP error, size overflow, timeout, or transport failure.
  - @satisfies REQ-136

### impl `impl Default for HttpUpdateTransport` `priv` (L321-326)
- @brief Construct the default production `HttpUpdateTransport`.
- fn `fn default() -> Self` `priv` (L323-325)
  - @brief Construct the default production `HttpUpdateTransport`.

### impl `impl UpdateTransport for HttpUpdateTransport` `priv` (L328-350)
- @brief Fetch a UTF-8 text payload over allowlisted HTTPS (REQ-136).
- fn `fn fetch_text(&self, url: &str, max_bytes: usize, timeout: Duration,) -> Result<String, UpdateFetchError>` `priv` (L330-339)
  - @brief Fetch a UTF-8 text payload over allowlisted HTTPS (REQ-136).
- fn `fn fetch_bytes(&self, url: &str, max_bytes: usize, timeout: Duration,) -> Result<Vec<u8>, UpdateFetchError>` `priv` (L342-349)
  - @brief Fetch raw binary bytes over allowlisted HTTPS (REQ-136).

### fn `fn classify_ureq_error(error: ureq::Error) -> UpdateFetchError` `priv` (L353-368)
- @brief Map a `ureq` transport error onto `UpdateFetchError`.

### fn `pub fn release_bundle_name(version: &str, target_triple: &str) -> String` `#[must_use]` (L376-378)

### fn `pub fn release_asset_urls(version: &str, target_triple: &str) -> (String, String, String)` `#[must_use]` (L386-392)

### fn `pub fn parse_sha256sums(content: &str, filename: &str) -> Option<String>` `#[must_use]` (L402-424)

### fn `pub fn sha256_hex(bytes: &[u8]) -> String` `#[must_use]` (L432-440)

### fn `pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool` `#[must_use]` (L449-453)

### fn `pub fn check_dir_writable(dir: &Path) -> io::Result<()>` (L461-474)
- @brief Verify write permission in the executable parent directory before downloading (REQ-137).
- @details Creates and immediately removes a unique temporary probe file inside `dir`.
Complexity: O(1).
- @param dir Target directory holding the running executable.
- @return `Ok(())` when writable, or `Err(io::Error)` (`PermissionDenied` suspends updates).
- @satisfies REQ-137

### struct `pub struct StagedBinaries` `#[derive(Debug, Clone, PartialEq, Eq)]` (L478-483)
- @brief Staged path of the primary `eastronsdmmonitor` executable (`0755`, fsynced).
- @brief Optional staged path of the sibling `sdm` executable (`0755`, fsynced).

### impl `impl StagedBinaries` `priv` (L485-493)
- @brief Remove any leftover staged temporary files on error or cancellation.
- fn `pub fn cleanup(&self)` (L487-492)
  - @brief Remove any leftover staged temporary files on error or cancellation.

### fn `pub fn extract_bundle_binaries(archive_bytes: &[u8], bundle_name: &str, dest_dir: &Path,) -> Result<StagedBinaries, String>` (L506-594)
- @brief Extract release binaries from a verified `.tar.gz` archive into `dest_dir` in pure safe Rust (DES-136, REQ-138).
- @details Matches only `<bundle_name>/bin/eastronsdmmonitor` and `<bundle_name>/bin/sdm`
regular file entries, rejects symlinks or oversized entries, writes each binary to
a same-directory temporary file with `0755` permissions and `sync_all()`, and
cleans up every temporary file on failure. Complexity: O(archive size).
- @param archive_bytes SHA-256-verified `.tar.gz` bytes.
- @param bundle_name Expected root directory name (`eastronsdmmonitor-<version>-<triple>`).
- @param dest_dir Target directory holding `current_exe()`.
- @return `StagedBinaries` ready for smoke-testing and atomic rename.
- @exception String On decompression, archive parsing, missing main binary, or I/O failure.
- @satisfies DES-136 REQ-138

### fn `fn write_executable_entry<R: Read>(reader: &mut R, dest_file: &Path) -> Result<(), String>` `priv` (L597-621)
- @brief Stream one tar file entry into `dest_file`, apply mode `0755`, and `fsync` (REQ-138).

### fn `fn run_command_bounded(command: &mut Command, timeout: Duration,) -> Result<(i32, String, String), String>` `priv` (L624-664)
- @brief Execute a command with a bounded timeout, returning `(exit_code, stdout, stderr)`.

### fn `pub fn smoke_test_binary(staged_binary: &Path, expected_version: &str, real_home: &Path,) -> Result<(), String>` (L679-732)
- @brief Smoke-test a staged binary before atomic rename using `--help` and `--print` (REQ-139).
- @details 1. Runs `<staged> --help` with an ephemeral isolated `$HOME` containing
`version_check:disable-version-check = "yes"` (fully offline, zero network)
and verifies exit status `0` plus `(<expected_version>)` in stdout.
2. Runs `<staged> --print` with the real `real_home` and verifies exit status `0`,
confirming compatibility with the user's persisted `config.json`.
Complexity: O(2 short subprocess executions).
- @param staged_binary Path to the staged `0755` executable.
- @param expected_version Expected version string without leading `v`.
- @param real_home Active user `$HOME` directory whose `config.json` must remain valid.
- @return `Ok(())` when both smoke-test probes pass.
- @exception String Diagnostic detailing which probe failed.
- @satisfies REQ-139

### fn `pub fn install_staged_binaries(staged: &StagedBinaries, current_exe: &Path, logger: &SyslogLogger,) -> Result<(), String>` (L745-778)
- @brief Atomically rename staged executable(s) onto `current_exe` and any writable sibling `sdm` (REQ-139).
- @details Replaces `current_exe` via `fs::rename` (atomic `rename(2)` within the same directory);
if a sibling `sdm` binary exists in the same directory and `staged.sdm_binary` was
extracted, atomically replaces it as well (logging a warning on non-fatal sibling error).
Complexity: O(1).
- @param staged Staged binaries produced by `extract_bundle_binaries`.
- @param current_exe Target path of the running executable.
- @param logger Logger receiving notices/warnings.
- @return `Ok(())` once `current_exe` is atomically replaced.
- @exception String When renaming `current_exe` fails.
- @satisfies REQ-139

### struct `pub struct PendingUpdateMarker` `#[derive(Debug, Clone, PartialEq, Eq)]` (L782-795)
- @brief Version running before the update.
- @brief Version installed by the update.

### fn `pub fn pending_update_path(home: &Path) -> PathBuf` `#[must_use]` (L802-806)

### fn `pub fn write_pending_update_marker(path: &Path, marker: &PendingUpdateMarker,) -> io::Result<()>` (L815-840)
- @brief Atomically persist the pending-update marker via temp file, `fsync`, and `rename` (REQ-142).
- @details Complexity: O(marker JSON size).
- @param path Target marker file path.
- @param marker Marker payload to write.
- @return `Ok(())` after atomic rename.
- @exception io::Error On directory creation, write, sync, or rename failure.
- @satisfies REQ-142

### fn `pub fn take_pending_update_marker(path: &Path) -> Option<PendingUpdateMarker>` `#[must_use]` (L848-878)

### fn `pub fn compute_backoff_seconds(consecutive_failures: u32) -> u64` `#[must_use]` (L887-895)

### struct `struct AutoUpdateSettings` `priv` `#[derive(Debug, Clone, PartialEq, Eq)]` (L899-912)
- @brief Whether periodic live auto-updating is enabled.
- @brief Check interval (`>= 60` seconds).

### impl `impl AutoUpdateSettings` `priv` (L914-960)
- @brief Decode `auto_update` and Pushover credential settings from shared configuration.
- fn `fn load(context: &ServiceContext) -> Result<Self, ServiceError>` `priv` (L916-954)
  - @brief Decode `auto_update` and Pushover credential settings from shared configuration.
- fn `fn pushover_configured(&self) -> bool` `priv` (L957-959)
  - @brief Report whether both Pushover credentials are configured.

### struct `struct AutoUpdateTelemetry` `priv` `#[derive(Debug, Clone)]` (L964-985)
- @brief Current runner state label (`idle`, `disabled`, `checking`, `downloading`, `verifying`, `deferred`, `restarting`, `suspended`, `error`).
- @brief Latest version observed on crates.io, if checked.

### impl `impl Default for AutoUpdateTelemetry` `priv` (L987-1002)
- fn `fn default() -> Self` `priv` (L988-1001)

### fn `fn publish_telemetry(board: &ServiceBoard, settings: &AutoUpdateSettings, telemetry: &AutoUpdateTelemetry, current_version: &str, target_triple: &str, restart_mode: RestartMode,)` `priv` (L1005-1031)
- @brief Publish live auto-update telemetry onto `ServiceBoard::auto_update` (REQ-135).

- type `pub type RestartCallback = Arc<dyn Fn(&ServiceBoard, RestartMode) + Send + Sync>;` (L1034)
- @brief Callback type triggered when an update is installed and ready to restart the service.
### fn `fn production_restart(board: &ServiceBoard, mode: RestartMode)` `priv` (L1043-1048)
- @brief Default production restart trigger for `auto-update` (REQ-142).
- @details Under `systemd`, sends `SIGUSR2` so the process exits `3` and systemd restarts it.
Outside `systemd`, sets `ServiceBoard::request_exec_restart` and sends `SIGUSR2`
so the main thread stops all runners, drops the PID file, and re-execs safely.
- @param board Shared status board.
- @param mode Detected restart mode.
- @satisfies REQ-142

### struct `pub struct AutoUpdate` (L1054-1073)
- @brief HTTPS transport enforcing the host allowlist (REQ-136).
- @brief Pushover sender for post-restart notifications (REQ-143).

### impl `impl AutoUpdate` `priv` (L1075-1533)
- @brief Build the production `auto-update` runner.
- @return Runner configured with `HttpUpdateTransport`, `HttpPushoverSender`, and `TARGET_TRIPLE`.
- @satisfies DES-113 DES-135
- fn `pub fn new() -> Self` (L1080-1092)
- fn `pub fn for_testing(transport: Arc<dyn UpdateTransport>, pushover: Arc<dyn PushoverSender>, on_restart: RestartCallback, target_triple: impl Into<String>, current_version: impl Into<String>, exe_path: PathBuf, home: PathBuf, restart_mode: RestartMode,) -> Self` (L1106-1127)
- fn `fn resolve_home(&self) -> Option<PathBuf>` `priv` (L1130-1138)
  - @brief Resolve the active `$HOME` directory.
- fn `fn resolve_exe(&self) -> io::Result<PathBuf>` `priv` (L1141-1146)
  - @brief Resolve the active executable path.
- fn `fn resolve_restart_mode(&self) -> RestartMode` `priv` (L1149-1151)
  - @brief Resolve the active restart mode.
- fn `fn handle_post_restart_marker(&self, context: &ServiceContext, settings: &AutoUpdateSettings, home: &Path, telemetry: &mut AutoUpdateTelemetry,)` `priv` (L1161-1233)
  - @brief Process any pending post-restart update marker once `ProcessPhase::Running` is reached (PRJ-015, REQ-143).
  - @details Waits cooperatively until `ProcessPhase::Running`, reads and removes
`pending_update.json`, verifies the current version matches `to_version`
(or is strictly greater than `from_version`), dispatches Pushover when
configured, and always dispatches Web Push to active subscribers
independently of Pushover, treating errors on both channels as non-fatal
warnings while preserving REQ-119 redaction.
  - @satisfies PRJ-015 REQ-119 REQ-143
- fn `fn perform_update_cycle(&self, context: &ServiceContext, settings: &AutoUpdateSettings, home: &Path, restart_mode: RestartMode, telemetry: &mut AutoUpdateTelemetry,) -> bool` `priv` (L1238-1532)

### impl `impl Default for AutoUpdate` `priv` (L1535-1540)
- @brief Construct the default production `AutoUpdate` runner.
- fn `fn default() -> Self` `priv` (L1537-1539)
  - @brief Construct the default production `AutoUpdate` runner.

### fn `fn record_transient_error(telemetry: &mut AutoUpdateTelemetry, message: String, logger: &SyslogLogger,)` `priv` (L1543-1556)
- @brief Record a transient failure with exponential backoff (REQ-140).

### fn `fn record_failed_version(telemetry: &mut AutoUpdateTelemetry, version: String, message: String, logger: &SyslogLogger,)` `priv` (L1559-1573)
- @brief Record a permanent verification or smoke-test failure to suppress retry loops (REQ-140).

### impl `impl Service for AutoUpdate` `priv` (L1575-1698)
- @brief Execute the `auto-update` runner loop until the stop token is set.
- @details Polls `context.stop` every `TICK` (200 ms, DES-114), processes any
- fn `fn run(&self, context: ServiceContext) -> Result<(), ServiceError>` `priv` (L1587-1697)
  - @brief Execute the `auto-update` runner loop until the stop token is set.
  - @details Polls `context.stop` every `TICK` (200 ms, DES-114), processes any
post-restart `pending_update.json` marker once `ProcessPhase::Running`
is reached (REQ-143), hot-reloads `auto_update` configuration changes
on `SIGHUP` (REQ-134), respects alerting deferral (REQ-141), and
publishes live telemetry under `application.auto_update` (REQ-135).
Complexity: O(process lifetime).
  - @param context Execution context of the current run.
  - @return `Ok(())` on cooperative stop or after initiating update restart.
  - @exception ServiceError::Failure When `$HOME` is unavailable or `auto_update` configuration is malformed.
  - @satisfies DES-113 DES-114 REQ-134 REQ-135 REQ-136 REQ-137 REQ-138 REQ-139 REQ-140 REQ-141 REQ-142 REQ-143

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`SHORT_PROGRAM_NAME`|const|priv|55||
|`TARGET_TRIPLE`|const|pub|58||
|`PENDING_UPDATE_RELATIVE_PATH`|const|pub|61||
|`ALLOWED_UPDATE_HOSTS`|const|pub|64||
|`GITHUB_RELEASE_DOWNLOAD_BASE`|const|pub|72||
|`TICK`|const|pub|76||
|`METADATA_TIMEOUT`|const|pub|79||
|`DOWNLOAD_TIMEOUT`|const|pub|82||
|`SMOKE_TEST_TIMEOUT`|const|pub|85||
|`MAX_METADATA_BYTES`|const|pub|88||
|`MAX_ARCHIVE_BYTES`|const|pub|91||
|`MAX_EXTRACTED_BINARY_BYTES`|const|pub|94||
|`MAX_REDIRECTS`|const|pub|97||
|`INITIAL_BACKOFF_SECONDS`|const|pub|100||
|`MAX_BACKOFF_SECONDS`|const|pub|103||
|`RestartMode`|enum|pub|107-112|pub enum RestartMode|
|`RestartMode`|impl|priv|114-123|impl RestartMode|
|`RestartMode.label`|fn|pub|118-122|pub const fn label(self) -> &'static str|
|`detect`|fn|pub|130-135|pub fn detect() -> Self|
|`UpdateFetchError`|enum|pub|140-153|pub enum UpdateFetchError|
|`UpdateFetchError`|impl|priv|155-168|impl fmt::Display for UpdateFetchError|
|`UpdateFetchError.fmt`|fn|priv|157-167|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
|`UpdateFetchError`|impl|priv|171|impl std::error::Error for UpdateFetchError {}|
|`UpdateTransport`|trait|pub|177-203|pub trait UpdateTransport: Send + Sync|
|`fetch_text`|fn|priv|184-212|fn fetch_text(&self, url: &str, max_bytes: usize, timeout...|
|`fetch_bytes`|fn|priv|197-212|fn fetch_bytes(&self, url: &str, max_bytes: usize, timeou...|
|`validate_https_url`|fn|pub|212-235|pub fn validate_https_url(url: &str) -> Result<String, St...|
|`HttpUpdateTransport`|struct|pub|239-242|pub struct HttpUpdateTransport|
|`HttpUpdateTransport`|impl|priv|244-319|impl HttpUpdateTransport|
|`HttpUpdateTransport.new`|fn|pub|248-252|pub fn new() -> Self|
|`HttpUpdateTransport.get_bytes`|fn|priv|261-318|fn get_bytes(&self, url: &str, max_bytes: usize, timeout:...|
|`HttpUpdateTransport`|impl|priv|321-326|impl Default for HttpUpdateTransport|
|`HttpUpdateTransport.default`|fn|priv|323-325|fn default() -> Self|
|`HttpUpdateTransport`|impl|priv|328-350|impl UpdateTransport for HttpUpdateTransport|
|`HttpUpdateTransport.fetch_text`|fn|priv|330-339|fn fetch_text(&self, url: &str, max_bytes: usize, timeout...|
|`HttpUpdateTransport.fetch_bytes`|fn|priv|342-349|fn fetch_bytes(&self, url: &str, max_bytes: usize, timeou...|
|`classify_ureq_error`|fn|priv|353-368|fn classify_ureq_error(error: ureq::Error) -> UpdateFetch...|
|`release_bundle_name`|fn|pub|376-378|pub fn release_bundle_name(version: &str, target_triple: ...|
|`release_asset_urls`|fn|pub|386-392|pub fn release_asset_urls(version: &str, target_triple: &...|
|`parse_sha256sums`|fn|pub|402-424|pub fn parse_sha256sums(content: &str, filename: &str) ->...|
|`sha256_hex`|fn|pub|432-440|pub fn sha256_hex(bytes: &[u8]) -> String|
|`verify_sha256`|fn|pub|449-453|pub fn verify_sha256(bytes: &[u8], expected_hex: &str) ->...|
|`check_dir_writable`|fn|pub|461-474|pub fn check_dir_writable(dir: &Path) -> io::Result<()>|
|`StagedBinaries`|struct|pub|478-483|pub struct StagedBinaries|
|`StagedBinaries`|impl|priv|485-493|impl StagedBinaries|
|`StagedBinaries.cleanup`|fn|pub|487-492|pub fn cleanup(&self)|
|`extract_bundle_binaries`|fn|pub|506-594|pub fn extract_bundle_binaries(archive_bytes: &[u8], bund...|
|`write_executable_entry`|fn|priv|597-621|fn write_executable_entry<R: Read>(reader: &mut R, dest_f...|
|`run_command_bounded`|fn|priv|624-664|fn run_command_bounded(command: &mut Command, timeout: Du...|
|`smoke_test_binary`|fn|pub|679-732|pub fn smoke_test_binary(staged_binary: &Path, expected_v...|
|`install_staged_binaries`|fn|pub|745-778|pub fn install_staged_binaries(staged: &StagedBinaries, c...|
|`PendingUpdateMarker`|struct|pub|782-795|pub struct PendingUpdateMarker|
|`pending_update_path`|fn|pub|802-806|pub fn pending_update_path(home: &Path) -> PathBuf|
|`write_pending_update_marker`|fn|pub|815-840|pub fn write_pending_update_marker(path: &Path, marker: &...|
|`take_pending_update_marker`|fn|pub|848-878|pub fn take_pending_update_marker(path: &Path) -> Option<...|
|`compute_backoff_seconds`|fn|pub|887-895|pub fn compute_backoff_seconds(consecutive_failures: u32)...|
|`AutoUpdateSettings`|struct|priv|899-912|struct AutoUpdateSettings|
|`AutoUpdateSettings`|impl|priv|914-960|impl AutoUpdateSettings|
|`AutoUpdateSettings.load`|fn|priv|916-954|fn load(context: &ServiceContext) -> Result<Self, Service...|
|`AutoUpdateSettings.pushover_configured`|fn|priv|957-959|fn pushover_configured(&self) -> bool|
|`AutoUpdateTelemetry`|struct|priv|964-985|struct AutoUpdateTelemetry|
|`AutoUpdateTelemetry`|impl|priv|987-1002|impl Default for AutoUpdateTelemetry|
|`AutoUpdateTelemetry.default`|fn|priv|988-1001|fn default() -> Self|
|`publish_telemetry`|fn|priv|1005-1031|fn publish_telemetry(board: &ServiceBoard, settings: &Aut...|
|`RestartCallback`|type|pub|1034||
|`production_restart`|fn|priv|1043-1048|fn production_restart(board: &ServiceBoard, mode: Restart...|
|`AutoUpdate`|struct|pub|1054-1073|pub struct AutoUpdate|
|`AutoUpdate`|impl|priv|1075-1533|impl AutoUpdate|
|`AutoUpdate.new`|fn|pub|1080-1092|pub fn new() -> Self|
|`AutoUpdate.for_testing`|fn|pub|1106-1127|pub fn for_testing(transport: Arc<dyn UpdateTransport>, p...|
|`AutoUpdate.resolve_home`|fn|priv|1130-1138|fn resolve_home(&self) -> Option<PathBuf>|
|`AutoUpdate.resolve_exe`|fn|priv|1141-1146|fn resolve_exe(&self) -> io::Result<PathBuf>|
|`AutoUpdate.resolve_restart_mode`|fn|priv|1149-1151|fn resolve_restart_mode(&self) -> RestartMode|
|`AutoUpdate.handle_post_restart_marker`|fn|priv|1161-1233|fn handle_post_restart_marker(&self, context: &ServiceCon...|
|`AutoUpdate.perform_update_cycle`|fn|priv|1238-1532|fn perform_update_cycle(&self, context: &ServiceContext, ...|
|`AutoUpdate`|impl|priv|1535-1540|impl Default for AutoUpdate|
|`AutoUpdate.default`|fn|priv|1537-1539|fn default() -> Self|
|`record_transient_error`|fn|priv|1543-1556|fn record_transient_error(telemetry: &mut AutoUpdateTelem...|
|`record_failed_version`|fn|priv|1559-1573|fn record_failed_version(telemetry: &mut AutoUpdateTeleme...|
|`AutoUpdate`|impl|priv|1575-1698|impl Service for AutoUpdate|
|`AutoUpdate.run`|fn|priv|1587-1697|fn run(&self, context: ServiceContext) -> Result<(), Serv...|


---

# bus.rs | Rust | 379L | 22 symbols | 9 imports | 117 comments
> Path: `src/eastronsdmmonitor/service/bus.rs`

## Imports
```
use std::collections::BTreeMap;
use std::io;
use std::net::{SocketAddr, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use super::meter::{self, COIL_OFF, COIL_ON};
use super::supervisor::StopToken;
use super::syslog::{DebugSection, SyslogLogger};
```

## Definitions

- const `pub const CONNECT_TIMEOUT: Duration = Duration::from_millis(650);` (L30)
- @brief Connection timeout for establishing one TCP-to-RS485 gateway session.
- const `pub const WRITE_TIMEOUT: Duration = Duration::from_millis(150);` (L33)
- @brief Write timeout for transmitting one Modbus RTU request frame.
- const `pub const TURNAROUND_DELAY: Duration = Duration::from_millis(20);` (L36)
- @brief Minimum half-duplex RS-485 turn-around silence between consecutive frames on one bus.
- const `pub const FC04_MAX_ATTEMPTS: usize = 2;` (L39)
- @brief Total attempts (one initial plus one bounded retry) for a meter `0x04` read (REQ-089).
- const `pub const RETRY_SETTLE_DELAY: Duration = Duration::from_millis(50);` (L42)
- @brief RS-485 bus settle silence observed between dropping a failed session and retrying `0x04`.
- const `const RETRY_SETTLE_SLICE: Duration = Duration::from_millis(10);` `priv` (L45)
- @brief Polling slice used while waiting `RETRY_SETTLE_DELAY` so stops cancel promptly (DES-114).
### fn `fn wait_retry_settle(stop: &StopToken) -> bool` `priv` (L53-63)
- @brief Wait for `RETRY_SETTLE_DELAY` while observing `stop` so shutdown stays responsive.
- @details Sleeps in short `RETRY_SETTLE_SLICE` increments until the settle deadline elapses
or `stop` becomes active. Complexity: O(RETRY_SETTLE_DELAY / RETRY_SETTLE_SLICE).
- @param stop Cooperative stop token checked before and during the settle pause.
- @return `true` when the full settle pause elapsed; `false` when cancelled by `stop`.
- @satisfies DES-114 REQ-089

### struct `struct EndpointSession` `priv` `#[derive(Debug, Default)]` (L67-72)
- @brief Active persistent TCP stream, or `None` when disconnected.
- @brief Monotonic timestamp of the end of the previous transaction on this bus.

### impl `impl EndpointSession` `priv` (L74-121)
- @brief Ensure an open TCP stream to `endpoint` exists, connecting lazily when absent.
- @details Applies `CONNECT_TIMEOUT`, `WRITE_TIMEOUT`, and `TCP_NODELAY`.
- fn `fn ensure_connected(&mut self, endpoint: SocketAddr, logger: &SyslogLogger,) -> io::Result<&mut TcpStream>` `priv` (L82-100)
  - @brief Ensure an open TCP stream to `endpoint` exists, connecting lazily when absent.
  - @details Applies `CONNECT_TIMEOUT`, `WRITE_TIMEOUT`, and `TCP_NODELAY`.
Complexity: O(1) when already connected.
  - @param endpoint Gateway TCP socket address.
  - @param logger Logger receiving `DebugSection::Modbus` connection traces.
  - @return Mutable reference to the live TCP stream.
  - @exception io::Error When connection or socket configuration fails.
- fn `fn wait_turnaround(&self)` `priv` (L105-112)
- fn `fn disconnect(&mut self)` `priv` (L117-120)

### struct `pub struct ModbusBus` `#[derive(Debug, Default)]` (L127-130)
- @brief Map from gateway socket address to its serialized session lock.

### impl `impl ModbusBus` `priv` (L132-379)
- @brief Build an empty Modbus bus pool.
- @return Pool with no open sessions.
- fn `pub fn new() -> Self` (L136-138)
- fn `fn endpoint_session(&self, endpoint: SocketAddr) -> io::Result<Arc<Mutex<EndpointSession>>>` `priv` (L145-154)
  - @brief Look up or create the per-endpoint session lock without holding the outer lock across I/O.
  - @details Complexity: O(log endpoints).
  - @param endpoint Gateway socket address.
  - @return Shared session mutex for `endpoint`.
  - @exception io::Error When the outer pool mutex is poisoned.
- fn `fn read_metric_once(&self, endpoint: SocketAddr, unit: u8, register: u16, logger: &SyslogLogger,) -> io::Result<Option<f32>>` `priv` (L169-209)
  - @brief Execute a single Modbus RTU input-register read (`0x04`) attempt on the shared endpoint session.
  - @details Acquires the per-endpoint mutex, enforces `TURNAROUND_DELAY`, connects lazily,
runs `meter::read_metric`, and disconnects the session on any transport or
framing failure while keeping the session open on `Ok(Some(_))` and `Ok(None)`
(valid exception `0x84` or non-finite value, REQ-090). Complexity: O(log endpoints)
plus one RTU transaction.
  - @param endpoint Gateway TCP socket address.
  - @param unit Modbus slave unit address (1..=247).
  - @param register Input-register address of the quantity.
  - @param logger Logger receiving `DebugSection::Modbus` diagnostic traces.
  - @return `Ok(Some(value))` on finite reading, `Ok(None)` on exception/NaN, or `Err`.
  - @exception io::Error On connect, timeout, framing, CRC, or lock error.
  - @satisfies DES-126 REQ-089 REQ-090 REQ-112
- fn `pub fn read_metric_with_stop(&self, endpoint: SocketAddr, unit: u8, register: u16, stop: &StopToken, logger: &SyslogLogger,) -> io::Result<Option<f32>>` (L228-282)
  - @brief Execute one Modbus RTU input-register read (`0x04`) with bounded stop-aware retry.
  - @details Serializes with any concurrent meter or alarm transaction targeting `endpoint`
(DES-126). On a transport or framing failure, disconnects the broken session,
checks `stop`, waits `RETRY_SETTLE_DELAY` in stop-responsive slices (DES-114),
reconnects lazily, and retries once (`FC04_MAX_ATTEMPTS = 2`, REQ-089). Valid
Modbus exception replies (`0x84`) and non-finite payloads return `Ok(None)`
immediately without disconnecting or retrying (REQ-090). Retry events are logged
under `DebugSection::Modbus` (REQ-112). Complexity: O(log endpoints) plus at
most `FC04_MAX_ATTEMPTS` RTU transactions.
  - @param endpoint Gateway TCP socket address.
  - @param unit Modbus slave unit address (1..=247).
  - @param register Input-register address of the quantity.
  - @param stop Cooperative stop token cancelling pending retries promptly (DES-114).
  - @param logger Logger receiving `DebugSection::Modbus` diagnostic traces.
  - @return `Ok(Some(value))` on finite reading, `Ok(None)` on exception/NaN, or `Err`.
  - @exception io::Error `Interrupted` when cancelled by `stop`, or the final attempt's error.
  - @satisfies DES-114 DES-126 REQ-089 REQ-090 REQ-112
- fn `pub fn read_metric(&self, endpoint: SocketAddr, unit: u8, register: u16, logger: &SyslogLogger,) -> io::Result<Option<f32>>` (L296-304)
  - @brief Execute one Modbus RTU input-register read (`0x04`) on the shared endpoint session.
  - @details Delegates to `ModbusBus::read_metric_with_stop` with a non-stopped token so
direct callers inherit bounded single-retry recovery (REQ-089) while preserving
single-stream serialization (DES-126) and `Ok(None)` exception handling (REQ-090).
Complexity: O(log endpoints) plus at most `FC04_MAX_ATTEMPTS` RTU transactions.
  - @param endpoint Gateway TCP socket address.
  - @param unit Modbus slave unit address (1..=247).
  - @param register Input-register address of the quantity.
  - @param logger Logger receiving `DebugSection::Modbus` diagnostic traces.
  - @return `Ok(Some(value))` on finite reading, `Ok(None)` on exception/NaN, or `Err`.
  - @exception io::Error On connect, timeout, framing, CRC, or lock error across all attempts.
  - @satisfies DES-126 REQ-089 REQ-090 REQ-112
- fn `pub fn write_single_coil(&self, endpoint: SocketAddr, unit: u8, coil: u16, active: bool, logger: &SyslogLogger,) -> io::Result<()>` (L319-359)
  - @brief Execute one Modbus RTU single-coil write (`0x05`) on the shared endpoint session.
  - @details Shares the exact TCP stream used by meter polling when `endpoint` matches
a meter gateway (REQ-089, REQ-107, REQ-108). Disconnects the session on any
transport or framing failure so subsequent callers reconnect cleanly.
Complexity: O(log endpoints) plus one RTU transaction.
  - @param endpoint Gateway TCP socket address.
  - @param unit Modbus slave unit address (1..=247).
  - @param coil Zero-based Modbus coil address.
  - @param active `true` to energize (`0xFF00`), `false` to de-energize (`0x0000`).
  - @param logger Logger receiving `DebugSection::Modbus` diagnostic traces.
  - @return `Ok(())` when the alarm device confirmed the coil write.
  - @exception io::Error On connect, timeout, framing, echo, CRC, or lock error.
  - @satisfies DES-126 REQ-089 REQ-107 REQ-108 REQ-112
- fn `pub fn retain_endpoints(&self, active_endpoints: &[SocketAddr])` (L365-369)
  - @brief Retain only endpoints currently referenced by capture or alerting configuration.
  - @details Closes sessions of removed gateways without disturbing endpoints still
shared with another active subsystem. Complexity: O(endpoints).
  - @param active_endpoints Slice of endpoints that must stay open.
- fn `pub fn close_all(&self)` (L374-378)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`CONNECT_TIMEOUT`|const|pub|30||
|`WRITE_TIMEOUT`|const|pub|33||
|`TURNAROUND_DELAY`|const|pub|36||
|`FC04_MAX_ATTEMPTS`|const|pub|39||
|`RETRY_SETTLE_DELAY`|const|pub|42||
|`RETRY_SETTLE_SLICE`|const|priv|45||
|`wait_retry_settle`|fn|priv|53-63|fn wait_retry_settle(stop: &StopToken) -> bool|
|`EndpointSession`|struct|priv|67-72|struct EndpointSession|
|`EndpointSession`|impl|priv|74-121|impl EndpointSession|
|`EndpointSession.ensure_connected`|fn|priv|82-100|fn ensure_connected(&mut self, endpoint: SocketAddr, logg...|
|`EndpointSession.wait_turnaround`|fn|priv|105-112|fn wait_turnaround(&self)|
|`EndpointSession.disconnect`|fn|priv|117-120|fn disconnect(&mut self)|
|`ModbusBus`|struct|pub|127-130|pub struct ModbusBus|
|`ModbusBus`|impl|priv|132-379|impl ModbusBus|
|`ModbusBus.new`|fn|pub|136-138|pub fn new() -> Self|
|`ModbusBus.endpoint_session`|fn|priv|145-154|fn endpoint_session(&self, endpoint: SocketAddr) -> io::R...|
|`ModbusBus.read_metric_once`|fn|priv|169-209|fn read_metric_once(&self, endpoint: SocketAddr, unit: u8...|
|`ModbusBus.read_metric_with_stop`|fn|pub|228-282|pub fn read_metric_with_stop(&self, endpoint: SocketAddr,...|
|`ModbusBus.read_metric`|fn|pub|296-304|pub fn read_metric(&self, endpoint: SocketAddr, unit: u8,...|
|`ModbusBus.write_single_coil`|fn|pub|319-359|pub fn write_single_coil(&self, endpoint: SocketAddr, uni...|
|`ModbusBus.retain_endpoints`|fn|pub|365-369|pub fn retain_endpoints(&self, active_endpoints: &[Socket...|
|`ModbusBus.close_all`|fn|pub|374-378|pub fn close_all(&self)|


---

# capture.rs | Rust | 507L | 18 symbols | 14 imports | 118 comments
> Path: `src/eastronsdmmonitor/service/capture.rs`

## Imports
```
use super::bus::ModbusBus;
use super::history::{cutoff, write_dirty_snapshots, Device, History, Values};
use super::meter::METRICS;
use super::supervisor::{Service, ServiceContext, ServiceError, SlotId, StopToken};
use super::syslog::{DebugSection, SyslogLogger};
use crate::eastronsdmmonitor::config::{self, ConfiguredMeter};
use crate::eastronsdmmonitor::version_check;
use serde_json::json;
use std::collections::BTreeMap;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::{Duration, Instant};
```

## Definitions

- const `pub const CONNECT_TIMEOUT: Duration = super::bus::CONNECT_TIMEOUT;` (L39)
- @brief Connection budget of one endpoint session establishment (re-exported for compatibility).
- const `pub const WRITE_TIMEOUT: Duration = super::bus::WRITE_TIMEOUT;` (L41)
- @brief Write budget of one request frame (re-exported for compatibility).
- const `pub const TICK: Duration = Duration::from_millis(100);` (L43)
- @brief Scheduler tick: the stop token is observed at least this often (DES-114).
- const `pub const HISTORY_DIR: &str = ".cache/eastronsdmmonitor";` (L45)
- @brief Default history directory path relative to the home directory (REQ-098).
- const `const ACTIVE_POWER_METRIC_INDEX: usize = 2;` `priv` (L48)
- @brief Index of `Active power` inside `METRICS` (used to publish combined power for alerting).
### struct `pub struct Capture` (L51-71)
- @brief Runner of the `data-capture-monitoring` slot; stateless, every run rebuilds its schedule.
- @brief Validated effective capture settings of one scheduler iteration.
- @details Decoded from the full-schema configuration projection, so schema defaults apply

### struct `struct Settings` `priv` `#[derive(PartialEq)]` (L58-71)
- @brief Ordered configured meters with optional labels (REQ-087).
- @brief Monotonic polling period (REQ-088).

### impl `impl Settings` `priv` (L73-129)
- @brief Decode the capture settings from the effective configuration.
- @details Reads the `capture` section (and the alarm gateway endpoint from
- fn `fn load(context: &ServiceContext, home: &Path) -> Result<Self, ServiceError>` `priv` (L83-116)
  - @brief Decode the capture settings from the effective configuration.
  - @details Reads the `capture` section (and the alarm gateway endpoint from
`alerting`) under the configuration lock; a missing or invalid member
yields `ServiceError::Failure`. Complexity: O(number of devices).
  - @param context Execution context holding the configuration handle.
  - @param home Resolved user home directory for `~/` expansion (REQ-098).
  - @return Decoded settings.
  - @exception ServiceError::Failure On a poisoned configuration lock or an invalid member.
  - @satisfies REQ-087 REQ-088 REQ-092 REQ-093 REQ-098
- fn `fn active_endpoints(&self) -> Vec<SocketAddr>` `priv` (L120-128)
  - @brief Collect every active gateway socket address across meters and the physical alarm.
  - @return Endpoints whose shared TCP sessions must remain open.

### fn `fn resolve_home_dir() -> Option<PathBuf>` `priv` (L134-139)
- @brief Resolve the user home directory from `$HOME`, falling back to `std::env::home_dir`.
- @details Matches `lifecycle.rs`, `pid_file.rs`, and `core.rs`. Complexity: O(1).
- @return Resolved home directory path, or `None` when unavailable.

### fn `fn acquire(device: Device, bus: &ModbusBus, stop: &StopToken, logger: &SyslogLogger,) -> io::Result<Values>` `priv` (L155-172)
- @brief Acquire the full metric sweep of one device over the shared per-endpoint Modbus bus.
- @details Reads every metric in `METRICS` order through `ModbusBus::read_metric_with_stop`,
observing `stop` between transactions and across any bounded single retry so an
alerting coil write on the same gateway can interleave between individual frames
(REQ-089, DES-126) and a single transient FC04 failure recovers without discarding
metrics already acquired in the current sweep (REQ-089, DES-114). Complexity:
O(metrics) per device.
- @param device Endpoint and unit to read.
- @param bus Shared Modbus RTU bus owning the single TCP session per endpoint.
- @param stop Cooperative stop token of the runner.
- @param logger Logger receiving `DebugSection::Modbus` traces.
- @return Raw values in `METRICS` order; NaN marks an unavailable quantity.
- @exception io::Error `Interrupted` on a requested stop, or the first unrecovered failure.
- @satisfies DES-114 DES-126 REQ-089 REQ-091

### fn `fn publish(context: &ServiceContext, meters: &[ConfiguredMeter], history: &History, errors: &BTreeMap<Device, String>,)` `priv` (L189-233)
- @brief Publish the REST projection of the retained readings and combined active power on the shared board.
- @details One row per configured device in configuration order: `id` (`endpoint/unit`),
`label` (optional configured string or JSON `null`),
`epoch` of the latest sample (JSON `null` before the first sample), `error` text of
the last failed sweep, and `values` in display units (JSON `null` for an unavailable
quantity; a measured zero stays `0`). `totals` sums the additive quantities over the
latest samples and yields `null` when any contributor is missing or no device is
configured; `units` maps every quantity to its label (REQ-095, REQ-097). Also updates
`ServiceBoard::total_active_power` so the `alerting` slot reads the exact combined
active power without re-parsing JSON (REQ-099). Complexity: O(devices x metrics).
- @param context Execution context holding the board.
- @param meters Configured meters in order (with optional labels).
- @param history Retained readings.
- @param errors Last acquisition error per device.
- @satisfies REQ-087 REQ-095 REQ-097 REQ-099

### fn `fn checkpoint_shared(shared: &RwLock<History>, dir: &Path, stop: &StopToken,) -> io::Result<()>` `priv` (L245-267)
- @brief Checkpoint dirty shards from the shared `RwLock<History>` without holding any lock across disk I/O (DES-133).
- @details Takes a brief read lock to clone dirty shards, writes/fsyncs them lock-free,
then takes a brief write lock to mark committed snapshots clean.
Complexity: O(records of dirty shards).
- @param shared Shared history lock.
- @param dir Target history directory.
- @param stop Cooperative stop token observed between shard files.
- @return `Ok(())` when all dirty shards committed cleanly.
- @exception io::Error `Interrupted` on cooperative stop, or I/O error.
- @satisfies DES-114 DES-133 REQ-092 REQ-093

### fn `fn purge_expired_on_disk(context: &ServiceContext, data_dir: &Path, months: u16, phase: &str,) -> bool` `priv` (L279-319)
- @brief Run `History::expire` and immediately checkpoint on disk when retention removed or dirtied shards (REQ-092).
- @details Logs purged sample/shard counts under `DebugSection::History` and flushes
dirty/emptied shards via `checkpoint_shared` without waiting for `capture:save-seconds`.
Complexity: O(shards + records of dirtied shards).
- @param context Execution context holding the shared history, stop token, and logger.
- @param data_dir Active history directory path.
- @param months Effective `capture:retention-months` window.
- @param phase Descriptive phase label (`startup` or `reload`) for debug/error logs.
- @return `true` when interrupted by `context.stop`, `false` otherwise.
- @satisfies REQ-092 REQ-093

### fn `fn publish_shared(context: &ServiceContext, meters: &[ConfiguredMeter], errors: &BTreeMap<Device, String>,)` `priv` (L325-333)
- @brief Publish the REST projection from the shared `RwLock<History>` under a brief read lock (DES-133).
- @param context Execution context holding the board.
- @param meters Configured meters in order (with optional labels).
- @param errors Last acquisition error per device.

### impl `impl Service for Capture` `priv` (L335-507)
- @brief Restore, expire, poll, publish, and checkpoint until the stop token is set.
- @details Sequence: resolve `capture:data-dir` (default `$HOME/.cache/eastronsdmmonitor`,
- fn `fn run(&self, context: ServiceContext) -> Result<(), ServiceError>` `priv` (L350-506)
  - @brief Restore, expire, poll, publish, and checkpoint until the stop token is set.
  - @details Sequence: resolve `capture:data-dir` (default `$HOME/.cache/eastronsdmmonitor`,
REQ-098), load committed shards into the shared `ServiceBoard::history`
(DES-133), expire and publish once before the loop; then every tick re-read
settings (hot-reloading `data-dir` by committing dirty shards lock-free before
loading the new one), sweep all devices on the shared `ModbusBus` without
holding any history lock, insert samples under a brief write lock, publish,
and checkpoint lock-free when the save period elapsed (REQ-093). On stop the
remaining dirty shards are committed. Complexity: O(process lifetime).
  - @param context Execution context of the current run, consumed by the runner.
  - @return `Ok(())` after a requested stop with a clean final checkpoint.
  - @exception ServiceError::Failure On an unresolvable home directory, an unreadable or
malformed history directory, an invalid configuration, or a failed final commit.
  - @satisfies REQ-088 REQ-089 REQ-092 REQ-093 REQ-094 REQ-098 DES-114 DES-126 DES-133

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`CONNECT_TIMEOUT`|const|pub|39||
|`WRITE_TIMEOUT`|const|pub|41||
|`TICK`|const|pub|43||
|`HISTORY_DIR`|const|pub|45||
|`ACTIVE_POWER_METRIC_INDEX`|const|priv|48||
|`Capture`|struct|pub|51-71|pub struct Capture|
|`Settings`|struct|priv|58-71|struct Settings|
|`Settings`|impl|priv|73-129|impl Settings|
|`Settings.load`|fn|priv|83-116|fn load(context: &ServiceContext, home: &Path) -> Result<...|
|`Settings.active_endpoints`|fn|priv|120-128|fn active_endpoints(&self) -> Vec<SocketAddr>|
|`resolve_home_dir`|fn|priv|134-139|fn resolve_home_dir() -> Option<PathBuf>|
|`acquire`|fn|priv|155-172|fn acquire(device: Device, bus: &ModbusBus, stop: &StopTo...|
|`publish`|fn|priv|189-233|fn publish(context: &ServiceContext, meters: &[Configured...|
|`checkpoint_shared`|fn|priv|245-267|fn checkpoint_shared(shared: &RwLock<History>, dir: &Path...|
|`purge_expired_on_disk`|fn|priv|279-319|fn purge_expired_on_disk(context: &ServiceContext, data_d...|
|`publish_shared`|fn|priv|325-333|fn publish_shared(context: &ServiceContext, meters: &[Con...|
|`Capture`|impl|priv|335-507|impl Service for Capture|
|`Capture.run`|fn|priv|350-506|fn run(&self, context: ServiceContext) -> Result<(), Serv...|


---

# history.rs | Rust | 1092L | 49 symbols | 10 imports | 262 comments
> Path: `src/eastronsdmmonitor/service/history.rs`

## Imports
```
use super::meter::METRICS;
use super::supervisor::StopToken;
use crate::eastronsdmmonitor::config::ConfiguredMeter;
use crate::eastronsdmmonitor::version_check::civil_from_days;
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
```

## Definitions

- type `pub type Device = (SocketAddr, u8);` (L28)
- @brief Stable device key: TCP endpoint of the gateway and Modbus unit, independent of order.
- type `pub type Values = [f32; METRICS.len()];` (L30)
- @brief Native register-pair floats in `METRICS` order; NaN denotes an unavailable channel.
- type `pub type Sample = (i64, Values);` (L32)
- @brief UTC epoch seconds and the unscaled measurements taken at that instant.
- const `const DAY: i64 = 86400;` `priv` (L35)
- @brief Seconds of one UTC day; the shard partition granularity.
- const `const WIDTH: usize = 8 + METRICS.len() * 4;` `priv` (L37)
- @brief Binary record width: eight epoch bytes plus one binary32 per collected quantity.
- const `const SHARD_EXTENSION: &str = "v1";` `priv` (L39)
- @brief File extension of a committed shard checkpoint.
- const `const STAGING_EXTENSION: &str = "pending";` `priv` (L41)
- @brief File extension of the staging sibling renamed over a committed checkpoint.
- const `pub const MAX_HISTORY_BUCKETS: usize = 360;` (L44)
- @brief Maximum number of time buckets returned by `History::query_consumption` (REQ-116).
- const `const CLEAN_BUCKET_SECONDS: [i64; 12] = [` `priv` (L47)
- @brief Clean human-readable bucket durations in seconds (REQ-116).
- const `const NOMINAL_MONTH_SECONDS: i64 = 30 * DAY;` `priv` (L52)
- @brief Nominal seconds emitted in `bucket_seconds` when `bucket_unit` is `"month"` (REQ-115).
### enum `pub enum BucketRequest` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L60-67)
- @brief Automatic clean fixed-duration bucket selection.
- @brief Fixed bucket width in seconds (`>= 10`).

- const `const ACTIVE_POWER_IDX: usize = 2;` `priv` (L70)
- @brief Index of `Active power` (W) inside `METRICS`.
- const `const IMPORTED_ACTIVE_ENERGY_IDX: usize = 8;` `priv` (L73)
- @brief Index of `Imported active energy` (kWh raw -> x1000 Wh) inside `METRICS`.
- const `const TOTAL_ACTIVE_ENERGY_IDX: usize = 12;` `priv` (L76)
- @brief Index of `Total active energy` (kWh raw -> x1000 Wh) inside `METRICS`.
### struct `pub struct ExpireStats` `#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]` (L83-90)
- @brief Number of expired raw reading samples removed from memory.
- @brief Number of shards newly marked dirty for rewrite or disk deletion.

### impl `impl ExpireStats` `priv` (L92-100)
- @brief Report whether expiry removed samples or marked any shard dirty for disk purge.
- @return `true` when at least one sample expired or one shard became dirty.
- @satisfies REQ-092
- fn `pub fn any_changed(&self) -> bool` (L97-99)

### struct `pub struct DirtyShardSnapshot` `#[derive(Debug, Clone)]` (L104-111)
- @brief Device key of the shard.
- @brief UTC day number of the shard.

### fn `fn days_from_civil(year: i64, month: u32, day: u32) -> i64` `priv` (L120-130)
- @brief Convert a UTC civil date `(year, month, day)` into days since Unix epoch 1970-01-01.
- @details Howard Hinnant's `days_from_civil` inverse of `civil_from_days`. Complexity: O(1).
- @param year Proleptic Gregorian year.
- @param month Month in `1..=12`.
- @param day Day of month in `1..=31`.
- @return Signed day count since 1970-01-01.
- @satisfies REQ-116

### fn `fn month_start_epoch(month_idx: i64) -> i64` `priv` (L136-140)
- @brief Compute the UTC epoch start (`YYYY-MM-01T00:00:00Z`) for a zero-based month index.
- @details `month_idx == 0` corresponds to `0000-01-01T00:00:00Z`. Complexity: O(1).
- @param month_idx Linear month index `year * 12 + (month - 1)`.
- @return UTC epoch seconds of the first instant of that month.

### fn `fn build_month_buckets(from_epoch: i64, to_epoch: i64) -> Vec<(i64, i64)>` `priv` (L150-165)
- @brief Build UTC calendar-month `[start, end)` bucket intervals covering `[from_epoch, to_epoch)` (REQ-116).
- @details Uses exact UTC month lengths (28..=31 days including leap years) and clamps the
number of buckets to at most `MAX_HISTORY_BUCKETS`, retaining the latest months.
Complexity: O(buckets).
- @param from_epoch Inclusive UTC window start epoch seconds.
- @param to_epoch Exclusive UTC window end epoch seconds (`> from_epoch`).
- @return Non-empty ordered vector of `(start_epoch, end_epoch)` UTC calendar-month spans.
- @satisfies REQ-116

### fn `pub fn cutoff(now: i64, months: u16) -> i64` (L176-192)
- @brief Compute the retention cutoff `months` calendar months before `now`.
- @details Subtracts whole UTC calendar months from the civil date of `now`, clamping the day
to the last day of the target month (March 31 minus one month yields February 28
or 29), and preserves the time of day; `months == 0` returns `now`. The target day
is located by binary search over day numbers, so no month-length table exists
(REQ-092). Complexity: O(log days).
- @param now Current UTC epoch seconds.
- @param months Retention width in calendar months.
- @return Epoch seconds of the first instant still inside the window.

### struct `struct Shard` `priv` `#[derive(Default, Debug)]` (L198-203)
- @brief Chronologically ordered samples of the day.
- @brief In-memory content differs from the committed checkpoint.

### struct `pub struct History(BTreeMap<(Device, i64), Shard>)` `#[derive(Default, Debug)]` (L209-896)
- @brief Load every committed shard checkpoint of one directory.
- fn `pub fn load(dir: &Path, stop: &StopToken) -> io::Result<Self>` (L226-279)
- fn `pub fn insert(&mut self, device: Device, sample: Sample)` (L286-294)
  - @brief Insert one acquired sample into its device/day shard.
  - @details Keeps the shard chronologically ordered (binary search, insert after equal
epochs) and marks it dirty. Complexity: O(log records) plus the shift.
  - @param device Device that produced the sample.
  - @param sample Epoch and values to retain.
- fn `pub fn expire(&mut self, cutoff: i64) -> ExpireStats` (L305-327)
  - @brief Drop every sample older than the retention cutoff and mark expired shards dirty (REQ-092).
  - @details Only shards of days at or before the cutoff day can hold expired samples.
Every shard losing samples, as well as any already-empty clean shard whose
day is at or before `cutoff.div_euclid(DAY)`, is marked dirty so the next
checkpoint atomically rewrites partial shards and deletes emptied or
zero-byte expired `.v1` files. Complexity: O(shards + discarded samples).
  - @param cutoff First retained instant, as produced by `cutoff`.
  - @return `ExpireStats` counting removed samples, dirtied shards, and emptied shards.
  - @satisfies REQ-092
- fn `pub fn latest(&self, device: Device) -> Option<&Sample>` (L334-339)
  - @brief Latest retained sample of one device.
  - @details Reverse scan over the day shards of `device`; `None` before the first successful
acquisition or after full expiry. Complexity: O(days of the device).
  - @param device Device to look up.
  - @return The newest sample, or `None` when nothing is retained.
- fn `pub fn save(&mut self, dir: &Path, stop: &StopToken) -> io::Result<()>` (L355-377)
  - @brief Checkpoint every dirty shard, observing the stop token between two shards.
  - @details Periodic checkpoint of the capture loop: creates the directory on demand,
streams each dirty shard to a `.pending` sibling, fsyncs it, and renames it
over the `.v1` checkpoint (REQ-093); a dirty shard without rows removes its
checkpoint instead. A requested stop aborts with `Interrupted` before the next
shard (DES-114); any failure returns at once. Both cases leave the remaining
dirty flags set, so `commit` retries the same work at the end of the run.
Complexity: O(records of dirty shards).
  - @param dir History directory.
  - @param stop Cooperative stop token observed before every dirty shard.
  - @return `Ok(())` after every dirty shard is committed.
  - @exception io::Error `Interrupted` on a requested stop; on directory creation,
staging write, fsync, rename, or removal failure.
  - @satisfies DES-114 REQ-093
- fn `pub fn commit(&mut self, dir: &Path) -> io::Result<()>` (L387-389)
  - @brief Final checkpoint of a run: commit every dirty shard regardless of any stop.
  - @details Equal to `save` with a token that is never stopped, so the last
checkpoint of the capture runner always completes (REQ-093); its
duration is bounded by the dirty shards of one poll period.
Complexity: O(records of dirty shards).
  - @param dir History directory.
  - @return `Ok(())` after every dirty shard is committed.
  - @exception io::Error On directory creation, staging write, fsync, rename, or removal failure.
- fn `pub fn snapshot_dirty_shards(&self) -> Vec<DirtyShardSnapshot>` (L396-406)
- fn `pub fn mark_snapshots_clean(&mut self, committed: &[DirtyShardSnapshot])` (L414-426)
  - @brief Mark previously checkpointed shards clean if untouched by concurrent inserts (DES-133).
  - @details Compares row count and latest sample epoch against the committed snapshot so
any sample inserted while disk I/O was running remains dirty for the next save.
Complexity: O(committed shards).
  - @param committed Snapshots successfully written to disk.
  - @satisfies DES-133
- fn `pub fn available_range(&self) -> (Option<i64>, Option<i64>)` (L433-445)
- fn `pub fn peak_active_power(&self, from_epoch: i64, to_epoch: i64, configured_meters: &[ConfiguredMeter], poll_seconds: u16,) -> Option<(f64, i64)>` (L461-544)
- fn `pub fn select_bucket_seconds(from_epoch: i64, to_epoch: i64, requested: Option<i64>) -> i64` (L558-581)
- fn `pub fn query_consumption(&self, from_epoch: i64, to_epoch: i64, requested_bucket_seconds: Option<i64>, configured_devices: &[Device],) -> Value` (L593-609)
- fn `pub fn query_consumption_with_labels(&self, from_epoch: i64, to_epoch: i64, requested_bucket_seconds: Option<i64>, configured_meters: &[ConfiguredMeter],) -> Value` (L621-633)
- fn `pub fn query_consumption_with_bucket(&self, from_epoch: i64, to_epoch: i64, requested_bucket: BucketRequest, configured_meters: &[ConfiguredMeter],) -> Value` (L650-895)

### impl `impl History` `priv` (L211-896)
- @brief Load every committed shard checkpoint of one directory.
- @details A missing directory yields an empty history; any other read failure, a file

### fn `pub fn write_dirty_snapshots(dir: &Path, snapshots: &[DirtyShardSnapshot], stop: &StopToken,) -> (Vec<DirtyShardSnapshot>, Option<io::Error>)` (L907-936)
- @brief Write detached dirty shard snapshots to disk without holding any `History` lock (DES-133).
- @details Observes `stop` between shard files; returns the subset of snapshots that
succeeded before completion or interruption so the caller can mark only those clean.
Complexity: O(records of snapshots).
- @param dir History directory.
- @param snapshots Detached snapshots produced by `History::snapshot_dirty_shards`.
- @param stop Cooperative stop token.
- @return `(committed_snapshots, optional_io_error)`.
- @satisfies DES-114 DES-133 REQ-092 REQ-093

### struct `struct PrevSample` `priv` `#[derive(Debug, Clone, Copy)]` (L940-951)
- @brief Sample UTC epoch seconds.
- @brief Active power in Watts (zero when unavailable).

### struct `struct BucketAcc` `priv` `#[derive(Debug, Default, Clone)]` (L955-980)
- @brief Carried-over imported energy (kWh) from the sample immediately preceding this bucket.
- @brief First imported energy (kWh) inside this bucket.

### struct `struct BucketResult` `priv` `#[derive(Debug, Default, Clone, Copy)]` (L984-993)
- @brief Bucket energy consumption in Watt-hours (Wh).
- @brief Mean active power in Watts (W).

### impl `impl BucketAcc` `priv` (L995-1041)
- @brief Finalize energy (counter delta or power-integration fallback) and power statistics (REQ-116).
- @param bucket_seconds Width of the bucket in seconds.
- @return Finalized `BucketResult`.
- fn `fn finalize(&self, bucket_seconds: i64) -> BucketResult` `priv` (L999-1040)
  - @brief Finalize energy (counter delta or power-integration fallback) and power statistics (REQ-116).
  - @param bucket_seconds Width of the bucket in seconds.
  - @return Finalized `BucketResult`.

### fn `fn finite_f64(value: f32) -> Option<f64>` `priv` (L1044-1046)
- @brief Convert a finite `f32` measurement to `Some(f64)`, or `None` for NaN/Inf.

### fn `fn round2(value: f64) -> f64` `priv` (L1049-1051)
- @brief Round a float to two decimal places for compact JSON output.

### fn `fn checkpoint_rows(path: &Path, rows: &[Sample]) -> io::Result<()>` `priv` (L1058-1070)
- @brief Stream one slice of samples to a staging sibling, fsync it, and rename it over the checkpoint.
- @param path Committed checkpoint path.
- @param rows Ordered samples to write.
- @return `Ok(())` after the atomic rename.
- @exception io::Error On staging creation, write, flush, fsync, or rename failure.

### fn `fn checkpoint(path: &Path, shard: &Shard) -> io::Result<()>` `priv` (L1080-1092)
- @brief Stream one shard to a staging sibling, fsync it, and rename it over the checkpoint.
- @details `File::create` truncates any leftover staging file; the rename is atomic within the
directory, so a reader of `path` observes either the previous or the new content.
Complexity: O(records).
- @param path Committed checkpoint path.
- @param shard Shard whose rows are written.
- @return `Ok(())` after the rename.
- @exception io::Error On staging creation, write, flush, fsync, or rename failure.

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`Device`|type|pub|28||
|`Values`|type|pub|30||
|`Sample`|type|pub|32||
|`DAY`|const|priv|35||
|`WIDTH`|const|priv|37||
|`SHARD_EXTENSION`|const|priv|39||
|`STAGING_EXTENSION`|const|priv|41||
|`MAX_HISTORY_BUCKETS`|const|pub|44||
|`CLEAN_BUCKET_SECONDS`|const|priv|47||
|`NOMINAL_MONTH_SECONDS`|const|priv|52||
|`BucketRequest`|enum|pub|60-67|pub enum BucketRequest|
|`ACTIVE_POWER_IDX`|const|priv|70||
|`IMPORTED_ACTIVE_ENERGY_IDX`|const|priv|73||
|`TOTAL_ACTIVE_ENERGY_IDX`|const|priv|76||
|`ExpireStats`|struct|pub|83-90|pub struct ExpireStats|
|`ExpireStats`|impl|priv|92-100|impl ExpireStats|
|`ExpireStats.any_changed`|fn|pub|97-99|pub fn any_changed(&self) -> bool|
|`DirtyShardSnapshot`|struct|pub|104-111|pub struct DirtyShardSnapshot|
|`days_from_civil`|fn|priv|120-130|fn days_from_civil(year: i64, month: u32, day: u32) -> i64|
|`month_start_epoch`|fn|priv|136-140|fn month_start_epoch(month_idx: i64) -> i64|
|`build_month_buckets`|fn|priv|150-165|fn build_month_buckets(from_epoch: i64, to_epoch: i64) ->...|
|`cutoff`|fn|pub|176-192|pub fn cutoff(now: i64, months: u16) -> i64|
|`Shard`|struct|priv|198-203|struct Shard|
|`History`|struct|pub|209-896|pub struct History(BTreeMap<(Device, i64), Shard>)|
|`History`|impl|priv|211-896|impl History|
|`History.load`|fn|pub|226-279|pub fn load(dir: &Path, stop: &StopToken) -> io::Result<S...|
|`History.insert`|fn|pub|286-294|pub fn insert(&mut self, device: Device, sample: Sample)|
|`History.expire`|fn|pub|305-327|pub fn expire(&mut self, cutoff: i64) -> ExpireStats|
|`History.latest`|fn|pub|334-339|pub fn latest(&self, device: Device) -> Option<&Sample>|
|`History.save`|fn|pub|355-377|pub fn save(&mut self, dir: &Path, stop: &StopToken) -> i...|
|`History.commit`|fn|pub|387-389|pub fn commit(&mut self, dir: &Path) -> io::Result<()>|
|`History.snapshot_dirty_shards`|fn|pub|396-406|pub fn snapshot_dirty_shards(&self) -> Vec<DirtyShardSnap...|
|`History.mark_snapshots_clean`|fn|pub|414-426|pub fn mark_snapshots_clean(&mut self, committed: &[Dirty...|
|`History.available_range`|fn|pub|433-445|pub fn available_range(&self) -> (Option<i64>, Option<i64>)|
|`History.peak_active_power`|fn|pub|461-544|pub fn peak_active_power(&self, from_epoch: i64, to_epoch...|
|`History.select_bucket_seconds`|fn|pub|558-581|pub fn select_bucket_seconds(from_epoch: i64, to_epoch: i...|
|`History.query_consumption`|fn|pub|593-609|pub fn query_consumption(&self, from_epoch: i64, to_epoch...|
|`History.query_consumption_with_labels`|fn|pub|621-633|pub fn query_consumption_with_labels(&self, from_epoch: i...|
|`History.query_consumption_with_bucket`|fn|pub|650-895|pub fn query_consumption_with_bucket(&self, from_epoch: i...|
|`write_dirty_snapshots`|fn|pub|907-936|pub fn write_dirty_snapshots(dir: &Path, snapshots: &[Dir...|
|`PrevSample`|struct|priv|940-951|struct PrevSample|
|`BucketAcc`|struct|priv|955-980|struct BucketAcc|
|`BucketResult`|struct|priv|984-993|struct BucketResult|
|`BucketAcc`|impl|priv|995-1041|impl BucketAcc|
|`BucketAcc.finalize`|fn|priv|999-1040|fn finalize(&self, bucket_seconds: i64) -> BucketResult|
|`finite_f64`|fn|priv|1044-1046|fn finite_f64(value: f32) -> Option<f64>|
|`round2`|fn|priv|1049-1051|fn round2(value: f64) -> f64|
|`checkpoint_rows`|fn|priv|1058-1070|fn checkpoint_rows(path: &Path, rows: &[Sample]) -> io::R...|
|`checkpoint`|fn|priv|1080-1092|fn checkpoint(path: &Path, shard: &Shard) -> io::Result<()>|


---

# http.rs | Rust | 654L | 46 symbols | 8 imports | 205 comments
> Path: `src/eastronsdmmonitor/service/http.rs`

## Imports
```
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use serde_json::Value;
use crate::eastronsdmmonitor::config;
use crate::eastronsdmmonitor::service::supervisor::StopToken;
```

## Definitions

- const `pub const MAX_REQUEST_HEAD_BYTES: usize = 16 * 1024;` (L40)
- @brief Maximum accepted size of one request head in bytes (DES-129).
- const `pub const MAX_REQUEST_BODY_BYTES: usize = 16 * 1024;` (L43)
- @brief Maximum accepted size of one request body in bytes (REQ-114).
- const `pub const CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);` (L47)
- @brief Total budget of one connection: deadline of the request read and timeout of the response write.
- @details Bounds the lifetime of one connection thread to about twice this budget (DES-114).
- const `pub const CONNECTION_THREAD_NAME: &str = "eastronsdmmonitor/connection";` (L50)
- @brief Name of the thread serving one accepted connection.
- const `pub const POLL_INTERVAL: Duration = Duration::from_millis(100);` (L53)
- @brief Sleep between two non-blocking accept attempts while idle.
- const `pub const MAX_ACCEPT_FAILURES: u32 = 100;` (L56)
- @brief Consecutive accept failures tolerated before the server reports a failure.
- const `pub const ALLOWED_METHODS: &str = "GET, HEAD, OPTIONS";` (L59)
- @brief Default methods accepted on read-only endpoints, listed in the `Allow` header.
- const `pub const ALLOWED_POST_METHODS: &str = "POST, OPTIONS";` (L62)
- @brief Methods accepted on POST-only endpoints, listed in the `Allow` header.
- const `pub const CACHE_CONTROL_NO_STORE: &str = "no-store";` (L65)
- @brief Default `Cache-Control` value for dynamic API, HTML, and Service Worker responses (REQ-076).
- const `pub const CACHE_CONTROL_IMMUTABLE_ASSET: &str = "public, max-age=86400, immutable";` (L68)
- @brief Long-lived `Cache-Control` value for immutable static icon assets (REQ-076).
### struct `pub struct Request` `#[derive(Debug, Clone, PartialEq, Eq)]` (L72-81)
- @brief Request method, for example `GET` or `POST`.
- @brief Request target as received, including an optional query string.

### impl `impl Request` `priv` (L83-146)
- @brief Return the request target without its query string.
- @return Path portion of the target.
- fn `pub fn path(&self) -> &str` (L87-89)
- fn `pub fn query(&self) -> Option<&str>` (L94-96)
- fn `pub fn query_param(&self, key: &str) -> Option<&str>` (L102-107)
- fn `pub fn header(&self, name: &str) -> Option<&str>` (L113-118)
- fn `pub fn host(&self) -> Option<&str>` (L123-125)
- fn `pub fn forwarded_host(&self) -> Option<&str>` (L130-135)
- fn `pub fn forwarded_proto(&self) -> Option<&str>` (L140-145)

### struct `pub struct Response` `#[derive(Debug, Clone, PartialEq, Eq)]` (L150-165)
- @brief Status code.
- @brief Reason phrase matching the status code.

### impl `impl Response` `priv` (L167-183)
- @brief Build a `200 OK` response with `Cache-Control: no-store`.
- @details Complexity: O(body size).
- @param content_type `Content-Type` header value.
- fn `pub fn ok(content_type: &'static str, body: impl Into<Vec<u8>>) -> Self` (L173-182)
  - @brief Build a `200 OK` response with `Cache-Control: no-store`.
  - @details Complexity: O(body size).
  - @param content_type `Content-Type` header value.
  - @param body Response body bytes.
  - @return Response without an `Allow` header.

### fn `pub fn json(value: &Value) -> Self` (L190-195)
- @brief Build a `200 OK` JSON response from one JSON value.
- @details Serializes `value` with the compact serializer of the
configuration subsystem. Complexity: O(value size).
- @param value JSON value to serialize.
- @return Response with `application/json; charset=utf-8`.

### fn `pub fn json_with_status(status: u16, reason: &'static str, value: &Value) -> Self` (L202-209)
- @brief Build a JSON response with a custom HTTP status code and reason phrase.
- @param status HTTP status code.
- @param reason HTTP reason phrase.
- @param value JSON value to serialize.
- @return Response with `application/json; charset=utf-8`.

### fn `pub fn options() -> Self` (L209-219)
- @brief Build a `204 No Content` response for `OPTIONS` requests.
- @details The response emits neither `Content-Type` nor `Content-Length`.
- @return Empty response.

### fn `pub fn not_found() -> Self` (L223-225)
- @brief Build a `404 Not Found` response.
- @return Response with a plain-text diagnostic body.

### fn `pub fn method_not_allowed() -> Self` (L229-231)
- @brief Build a `405 Method Not Allowed` response carrying the default `Allow` header.
- @return Response with a plain-text diagnostic body and `Allow: GET, HEAD, OPTIONS`.

### fn `pub fn method_not_allowed_with(allow: &'static str) -> Self` (L236-245)
- @brief Build a `405 Method Not Allowed` response with an explicit `Allow` header (REQ-070).
- @param allow Value of the `Allow` header.
- @return Response with status `405` and the provided `Allow` header.

### fn `pub fn bad_request() -> Self` (L245-247)
- @brief Build a `400 Bad Request` response.
- @return Response with a plain-text diagnostic body.

### fn `pub fn bad_request_with(message: impl Into<String>) -> Self` (L252-258)
- @brief Build a `400 Bad Request` response with an explicit diagnostic message.
- @param message Human-readable diagnostic line.
- @return Plain-text `400 Bad Request` response.

### fn `pub fn payload_too_large() -> Self` (L262-265)
- @brief Build a `413 Payload Too Large` response (REQ-070, REQ-114).
- @return Response with status `413` and plain-text body.

### fn `pub fn with_status(mut self, status: u16, reason: &'static str) -> Self` `#[must_use]` (L273-302)

### fn `pub fn with_cache_control(mut self, cache_control: &'static str) -> Self` `#[must_use]` (L283-302)

### fn `pub fn with_header(mut self, name: &'static str, value: impl Into<String>) -> Self` `#[must_use]` (L293-302)

### trait `pub trait Handler: Send + Sync` (L302-307)
- @brief Answer one request.
- @param request Parsed request head and body.
- @return Response to render.

### fn `fn handle(&self, request: &Request) -> Response` `priv` (L306-324)
- @brief Answer one request.
- @brief Runtime parameters of one `serve` loop.
- @param request Parsed request head and body.
- @return Response to render.

### struct `pub struct ServeHooks<'a>` (L311-324)
- @brief Runtime parameters of one `serve` loop.
- @brief Stop token polled between two accept attempts.
- @brief Callback invoked once per accepted connection.
- @details Groups the borrowed callbacks so the loop signature stays fixed.

### enum `pub enum ServeError` `#[derive(Debug, Clone, PartialEq, Eq)]` (L324-329)
- @brief The listener is unusable; the slot must stop and the process restart (REQ-067).
- @brief The accept loop cannot continue; the slot stops without a process restart.

### enum `enum BodyReadError` `priv` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L333-338)
- @brief Missing/invalid `Content-Length`, unsupported `Transfer-Encoding`, or truncated body.
- @brief Declared `Content-Length` exceeds `MAX_REQUEST_BODY_BYTES`.

### fn `pub fn serve(listener: TcpListener, handler: Arc<dyn Handler>, hooks: ServeHooks<'_>,) -> Result<(), ServeError>` (L358-413)
- @brief Accept connections until the stop token is set.
- @details Switches the listener to non-blocking mode, then loops:
returns when the stop token is set; calls `on_tick` when the tick
interval elapsed; accepts one connection, counts it through
`on_request`, and hands it to a detached connection thread
(named `CONNECTION_THREAD_NAME`, inheriting the blocked
lifecycle signal mask of the calling runner thread) running
`handle_connection`, so the loop never waits for a peer; sleeps
`POLL_INTERVAL` when no connection is pending or when `accept`
fails; reports `ServeError::Failure` after `MAX_ACCEPT_FAILURES`
consecutive accept or spawn failures. Complexity: O(1) per poll
plus one thread spawn per connection.
- @param listener Bound listener owned by the loop; closed when the loop returns.
- @param handler Handler invoked for routed requests on the connection threads.
- @param hooks Stop token, counters, and tick callback.
- @return `Ok(())` when the stop token ended the loop.
- @exception ServeError::Fatal When the non-blocking mode cannot be set.
- @exception ServeError::Failure When the accept or spawn failure streak exceeds `MAX_ACCEPT_FAILURES`.

### fn `fn handle_connection(stream: TcpStream, handler: &dyn Handler) -> io::Result<()>` `priv` (L425-449)
- @brief Serve one accepted connection on its own thread.
- @details Sets the socket to blocking mode (DES-129), applies the response
write timeout, reads the request head and optional bounded body
under `CONNECTION_TIMEOUT` (REQ-114), parses and routes it,
writes the response, and closes the connection. Complexity:
O(request head + body size).
- @param stream Accepted connection.
- @param handler Handler invoked for routed requests.
- @return `Ok(())` when the response was written or the peer was dropped; `Err` on a local setup failure.
- @satisfies DES-129 REQ-070 REQ-114

### fn `fn read_request_head(stream: &TcpStream, reader: &mut impl BufRead, deadline: Instant,) -> io::Result<Option<Vec<u8>>>` `priv` (L460-495)
- @brief Read one request head up to the blank line under one total deadline (DES-129).
- @details Reads line by line bounded by the remaining `MAX_REQUEST_HEAD_BYTES`
budget and the time left before `deadline`. Complexity: O(head size).
- @param stream Connection whose read timeout follows the remaining budget.
- @param reader Buffered reader over the connection.
- @param deadline Instant after which the incomplete head is abandoned.
- @return `Ok(Some(bytes))` with the head including the blank line, or `Ok(None)`.
- @exception io::Error When a timeout cannot be applied to the connection.
- @satisfies DES-129

### fn `fn read_request_body(stream: &TcpStream, reader: &mut impl BufRead, request: &Request, deadline: Instant,) -> Result<Vec<u8>, BodyReadError>` `priv` (L509-550)
- @brief Read a bounded request body declared via `Content-Length` within `deadline` (REQ-114).
- @details Rejects unsupported `Transfer-Encoding` headers with `400 Bad Request`,
invalid `Content-Length` with `400 Bad Request`, bodies exceeding
`MAX_REQUEST_BODY_BYTES` with `413 Payload Too Large`, and truncated or
timed-out bodies with `400 Bad Request`. Complexity: O(body size).
- @param stream Client socket whose read timeout follows `deadline`.
- @param reader Buffered reader positioned immediately after the request head.
- @param request Parsed request head providing `Transfer-Encoding` and `Content-Length`.
- @param deadline Absolute deadline shared with the head read.
- @return Body bytes (empty when `Content-Length` is absent or zero).
- @exception BodyReadError On malformed length, unsupported transfer encoding, or oversize body.
- @satisfies REQ-070 REQ-114

### fn `pub fn parse_request(head: &[u8]) -> Result<Request, &'static str>` (L561-571)
- @brief Parse one request head into a `Request`.
- @details Strict grammar: `METHOD SP TARGET SP HTTP/1.0|1.1` request line
with exactly two spaces, header fields shaped `Name: value`
with a non-empty name free of spaces, LF or CRLF line endings.
Complexity: O(head size).
- @param head Request head bytes including the terminating blank line.
- @return Parsed request with an empty body vector.
- @exception `Err(reason)` When the head violates the grammar.
- @satisfies REQ-070 REQ-114

### fn `fn route(request: &Request, handler: &dyn Handler) -> Response` `priv` (L602-608)
- @brief Route one parsed request by method.
- @details `GET`, `HEAD`, `POST`, and `DELETE` reach the handler so each
route enforces its own allowed methods with an accurate `Allow`
header; `OPTIONS` yields `204`; every other method yields `405`
with `Allow` (REQ-070). Complexity: O(handler cost).
- @param request Parsed request.
- @param handler Handler of the server.
- @return Response of the selected branch.

### fn `fn write_response(mut stream: &TcpStream, response: &Response, include_body: bool,) -> io::Result<()>` `priv` (L621-654)
- @brief Write one response and close the connection.
- @details Renders the status line, `Content-Type`, `Content-Length`,
per-response `Cache-Control`, `Connection: close`, optional
`Allow`, and extra headers, the blank line, and the body unless
`include_body` is `false` (`HEAD`). A `204` response omits the
entity headers. Complexity: O(response size).
- @param stream Connection to write.
- @param response Response to render.
- @param include_body Whether the body bytes are written.
- @return `Ok(())` when every byte was written.
- @exception io::Error When the peer closed the connection or the write timed out.

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`MAX_REQUEST_HEAD_BYTES`|const|pub|40||
|`MAX_REQUEST_BODY_BYTES`|const|pub|43||
|`CONNECTION_TIMEOUT`|const|pub|47||
|`CONNECTION_THREAD_NAME`|const|pub|50||
|`POLL_INTERVAL`|const|pub|53||
|`MAX_ACCEPT_FAILURES`|const|pub|56||
|`ALLOWED_METHODS`|const|pub|59||
|`ALLOWED_POST_METHODS`|const|pub|62||
|`CACHE_CONTROL_NO_STORE`|const|pub|65||
|`CACHE_CONTROL_IMMUTABLE_ASSET`|const|pub|68||
|`Request`|struct|pub|72-81|pub struct Request|
|`Request`|impl|priv|83-146|impl Request|
|`Request.path`|fn|pub|87-89|pub fn path(&self) -> &str|
|`Request.query`|fn|pub|94-96|pub fn query(&self) -> Option<&str>|
|`Request.query_param`|fn|pub|102-107|pub fn query_param(&self, key: &str) -> Option<&str>|
|`Request.header`|fn|pub|113-118|pub fn header(&self, name: &str) -> Option<&str>|
|`Request.host`|fn|pub|123-125|pub fn host(&self) -> Option<&str>|
|`Request.forwarded_host`|fn|pub|130-135|pub fn forwarded_host(&self) -> Option<&str>|
|`Request.forwarded_proto`|fn|pub|140-145|pub fn forwarded_proto(&self) -> Option<&str>|
|`Response`|struct|pub|150-165|pub struct Response|
|`Response`|impl|priv|167-183|impl Response|
|`Response.ok`|fn|pub|173-182|pub fn ok(content_type: &'static str, body: impl Into<Vec...|
|`json`|fn|pub|190-195|pub fn json(value: &Value) -> Self|
|`json_with_status`|fn|pub|202-209|pub fn json_with_status(status: u16, reason: &'static str...|
|`options`|fn|pub|209-219|pub fn options() -> Self|
|`not_found`|fn|pub|223-225|pub fn not_found() -> Self|
|`method_not_allowed`|fn|pub|229-231|pub fn method_not_allowed() -> Self|
|`method_not_allowed_with`|fn|pub|236-245|pub fn method_not_allowed_with(allow: &'static str) -> Self|
|`bad_request`|fn|pub|245-247|pub fn bad_request() -> Self|
|`bad_request_with`|fn|pub|252-258|pub fn bad_request_with(message: impl Into<String>) -> Self|
|`payload_too_large`|fn|pub|262-265|pub fn payload_too_large() -> Self|
|`with_status`|fn|pub|273-302|pub fn with_status(mut self, status: u16, reason: &'stati...|
|`with_cache_control`|fn|pub|283-302|pub fn with_cache_control(mut self, cache_control: &'stat...|
|`with_header`|fn|pub|293-302|pub fn with_header(mut self, name: &'static str, value: i...|
|`Handler`|trait|pub|302-307|pub trait Handler: Send + Sync|
|`handle`|fn|priv|306-324|fn handle(&self, request: &Request) -> Response|
|`ServeHooks`|struct|pub|311-324|pub struct ServeHooks<'a>|
|`ServeError`|enum|pub|324-329|pub enum ServeError|
|`BodyReadError`|enum|priv|333-338|enum BodyReadError|
|`serve`|fn|pub|358-413|pub fn serve(listener: TcpListener, handler: Arc<dyn Hand...|
|`handle_connection`|fn|priv|425-449|fn handle_connection(stream: TcpStream, handler: &dyn Han...|
|`read_request_head`|fn|priv|460-495|fn read_request_head(stream: &TcpStream, reader: &mut imp...|
|`read_request_body`|fn|priv|509-550|fn read_request_body(stream: &TcpStream, reader: &mut imp...|
|`parse_request`|fn|pub|561-571|pub fn parse_request(head: &[u8]) -> Result<Request, &'st...|
|`route`|fn|priv|602-608|fn route(request: &Request, handler: &dyn Handler) -> Res...|
|`write_response`|fn|priv|621-654|fn write_response(mut stream: &TcpStream, response: &Resp...|


---

# lifecycle.rs | Rust | 492L | 18 symbols | 14 imports | 121 comments
> Path: `src/eastronsdmmonitor/service/lifecycle.rs`

## Imports
```
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use crate::eastronsdmmonitor::config;
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
use crate::eastronsdmmonitor::service::pid_file::{self, PidFileError};
use crate::eastronsdmmonitor::service::syslog::{DebugSection, SyslogLogger};
use crate::eastronsdmmonitor::service::system_metrics::SystemSampler;
use crate::eastronsdmmonitor::version_check;
use crate::eastronsdmmonitor::service::signal_hub::{SignalEvent, SignalHub};
use crate::eastronsdmmonitor::service::web_app::{WebApp, HTTP_LISTEN_ENDPOINT};
use crate::eastronsdmmonitor::service::web_push::WebPushManager;
use std::os::unix::process::CommandExt;
```

## Definitions

- const `pub const SERVICE_SUBCOMMAND: &str = "service";` (L52)
- @brief Subcommand word selecting the service mode (REQ-054).
- const `pub const EXIT_OK: i32 = 0;` (L55)
- @brief Exit status of a clean stop (A-24).
- const `pub const EXIT_INIT_FAILURE: i32 = 1;` (L58)
- @brief Exit status of an initialization failure (A-24).
- const `pub const EXIT_ALREADY_RUNNING: i32 = 2;` (L61)
- @brief Exit status when another process holds the PID file lock (REQ-062).
- const `pub const EXIT_HARD_RESTART: i32 = 3;` (L64)
- @brief Exit status requesting the systemd restart (REQ-061).
- const `pub const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);` (L67)
- @brief Grace period joining the runner threads at shutdown (REQ-056).
### fn `pub fn is_service_invocation(args: &[String]) -> bool` `#[must_use]` (L75-77)

### fn `pub fn run_service() -> i32` (L84-92)
- @brief Execute the service mode with the process environment.
- @details Opens the logger, runs `supervise`, logs the resulting exit
status, and returns it; the logger closes when it drops.
Complexity: O(process lifetime).
- @return Process exit status (A-24).

### fn `fn supervise(logger: &Arc<SyslogLogger>) -> i32` `priv` `#[cfg(target_os = "linux")]` (L102-147)

### fn `fn exec_self_after_update(logger: &Arc<SyslogLogger>, startup_exe: Option<&Path>)` `priv` `#[cfg(target_os = "linux")]` (L157-178)

### fn `fn supervise(logger: &Arc<SyslogLogger>) -> i32` `priv` `#[cfg(not(target_os = "linux"))]` (L186-189)

### fn `fn run_until_signal(hub: &SignalHub, logger: &Arc<SyslogLogger>, pid_path: &Path, recorded_pid: Option<u32>, started_epoch: i64,) -> (i32, bool)` `priv` `#[cfg(target_os = "linux")]` (L206-280)

### fn `fn event_loop(hub: &SignalHub, logger: &Arc<SyslogLogger>, board: &Arc<ServiceBoard>, configuration: &Arc<RwLock<EffectiveConfig>>, supervisor: &mut Supervisor,) -> i32` `priv` `#[cfg(target_os = "linux")]` (L295-346)

### fn `fn configured_http_endpoint(configuration: &Arc<RwLock<EffectiveConfig>>) -> String` `priv` `#[cfg(target_os = "linux")]` (L355-365)

### fn `fn reload_configuration(configuration: &Arc<RwLock<EffectiveConfig>>, logger: &Arc<SyslogLogger>,) -> Vec<SlotId>` `priv` `#[cfg(target_os = "linux")]` (L380-427)

### fn `fn load_effective_configuration(logger: &Arc<SyslogLogger>,) -> Result<(PathBuf, EffectiveConfig), String>` `priv` `#[cfg(target_os = "linux")]` (L437-463)

### fn `fn runners() -> [Option<Arc<dyn Service>>; 4]` `priv` `#[cfg(target_os = "linux")]` (L470-477)

### fn `fn exit_label(exit: i32) -> &'static str` `priv` `#[must_use]` (L484-491)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`SERVICE_SUBCOMMAND`|const|pub|52||
|`EXIT_OK`|const|pub|55||
|`EXIT_INIT_FAILURE`|const|pub|58||
|`EXIT_ALREADY_RUNNING`|const|pub|61||
|`EXIT_HARD_RESTART`|const|pub|64||
|`SHUTDOWN_GRACE`|const|pub|67||
|`is_service_invocation`|fn|pub|75-77|pub fn is_service_invocation(args: &[String]) -> bool|
|`run_service`|fn|pub|84-92|pub fn run_service() -> i32|
|`supervise`|fn|priv|102-147|fn supervise(logger: &Arc<SyslogLogger>) -> i32|
|`exec_self_after_update`|fn|priv|157-178|fn exec_self_after_update(logger: &Arc<SyslogLogger>, sta...|
|`supervise`|fn|priv|186-189|fn supervise(logger: &Arc<SyslogLogger>) -> i32|
|`run_until_signal`|fn|priv|206-280|fn run_until_signal(hub: &SignalHub, logger: &Arc<SyslogL...|
|`event_loop`|fn|priv|295-346|fn event_loop(hub: &SignalHub, logger: &Arc<SyslogLogger>...|
|`configured_http_endpoint`|fn|priv|355-365|fn configured_http_endpoint(configuration: &Arc<RwLock<Ef...|
|`reload_configuration`|fn|priv|380-427|fn reload_configuration(configuration: &Arc<RwLock<Effect...|
|`load_effective_configuration`|fn|priv|437-463|fn load_effective_configuration(logger: &Arc<SyslogLogger...|
|`runners`|fn|priv|470-477|fn runners() -> [Option<Arc<dyn Service>>; 4]|
|`exit_label`|fn|priv|484-491|fn exit_label(exit: i32) -> &'static str|


---

# meter.rs | Rust | 224L | 9 symbols | 3 imports | 75 comments
> Path: `src/eastronsdmmonitor/service/meter.rs`

## Imports
```
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};
```

## Definitions

- const `pub const METRICS: [(u16, &str, &str, f64, bool); 14] = [` (L25)
- const `pub const TRANSACTION_TIMEOUT: Duration = Duration::from_millis(650);` (L45)
### fn `pub fn crc(bytes: &[u8]) -> u16` (L52-65)
- @brief Compute the CRC-16/MODBUS checksum of a frame.
- @details Polynomial `0xA001` (reflected `0x8005`), initial value `0xFFFF`, no final XOR;
the caller appends the result low byte first (REQ-090). Complexity: O(length).
- @param bytes Frame bytes covered by the checksum (everything except the checksum itself).
- @return Checksum value; the check value of the ASCII string `123456789` is `0x4B37`.

### fn `fn receive(stream: &mut TcpStream, mut target: &mut [u8], deadline: Instant) -> io::Result<()>` `priv` (L77-97)
- @brief Accumulate a possibly fragmented reply within one absolute transaction deadline.
- @details Each read is bounded by the time left before `deadline`; the socket read timeout
expires as `WouldBlock` on Linux and is normalized to `TimedOut` so every platform
reports one deadline kind; a peer that closes the stream yields `UnexpectedEof`.
Complexity: O(target length).
- @param stream Session carrying the reply; its read timeout is updated per call.
- @param target Destination buffer, consumed from the front as bytes arrive.
- @param deadline Instant after which the incomplete reply is abandoned.
- @return `Ok(())` once `target` is filled.
- @exception io::Error `TimedOut` at the deadline, or the read failure of the stream.

### fn `pub fn read_metric(stream: &mut TcpStream, unit: u8, register: u16) -> io::Result<Option<f32>>` (L114-142)
- @brief Read one two-register quantity from one meter unit.
- @details Sends `unit, 0x04, address, 0x0002, CRC16`, then validates the reply in order:
echoed unit and function, byte count (`4`) or exception function (`0x84`), CRC16 over the
whole frame, and finiteness of the big-endian binary32 value (REQ-090). A valid exception
reply or a non-finite value yields `Ok(None)` (quantity unavailable); every other
mismatch yields `Err(InvalidData)`, signalling that the session is desynchronized and
must be discarded by the caller (REQ-089). Complexity: O(1) per transaction.
- @param stream Persistent session of the endpoint carrying the unit.
- @param unit Modbus slave address of the meter (1..=247).
- @param register Input-register address of the quantity.
- @return `Ok(Some(value))` in native register scale, `Ok(None)` when unavailable.
- @exception io::Error `TimedOut` when the reply is incomplete at the deadline,
`UnexpectedEof` when the peer closes, `InvalidData` on unit, function,
or CRC16 mismatch.
- @satisfies REQ-089 REQ-090

- const `pub const COIL_ON: u16 = 0xff00;` (L145)
- @brief Modbus RTU coil ON payload (`0xFF00`) for function `0x05` (REQ-107).
- const `pub const COIL_OFF: u16 = 0x0000;` (L148)
- @brief Modbus RTU coil OFF payload (`0x0000`) for function `0x05` (REQ-108).
### fn `pub fn format_hex(bytes: &[u8]) -> String` (L155-161)
- @brief Format raw RTU frame bytes as uppercase space-separated hexadecimal octets.
- @details Used for diagnostic tracing under `DebugSection::Modbus` (REQ-112).
Complexity: O(bytes length).
- @param bytes Frame bytes to format.
- @return Uppercase hex representation, for example `05 05 00 00 FF 00 8D B2`.

### fn `pub fn write_single_coil(stream: &mut TcpStream, unit: u8, coil: u16, active: bool,) -> io::Result<()>` (L179-224)
- @brief Write a single Modbus RTU coil (function `0x05`) on one RS-485 unit.
- @details Sends `[unit, 0x05, coil_hi, coil_lo, value_hi, value_lo, crc_lo, crc_hi]`
where `value` is `0xFF00` when `active` is `true` and `0x0000` otherwise
(REQ-107, REQ-108). Reads the reply within `TRANSACTION_TIMEOUT`, validates
unit, function (`0x05` echo or `0x85` exception), CRC-16/MODBUS checksum,
and exact echoed coil address and value. Any framing, checksum, echo, or
exception mismatch returns `Err(InvalidData)` so the shared bus drops and
re-establishes the TCP session (REQ-089). Complexity: O(1) per transaction.
- @param stream Persistent TCP session carrying the RS-485 bus.
- @param unit Modbus slave address of the physical alarm device (1..=247).
- @param coil Zero-based Modbus coil address.
- @param active `true` to energize (`0xFF00`), `false` to de-energize (`0x0000`).
- @return `Ok(())` when the device echoed the exact write frame with a valid CRC16.
- @exception io::Error `TimedOut` at deadline, `UnexpectedEof` on close, or `InvalidData`
on header, echo, exception, or CRC16 failure.
- @satisfies REQ-089 REQ-107 REQ-108

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`METRICS`|const|pub|25||
|`TRANSACTION_TIMEOUT`|const|pub|45||
|`crc`|fn|pub|52-65|pub fn crc(bytes: &[u8]) -> u16|
|`receive`|fn|priv|77-97|fn receive(stream: &mut TcpStream, mut target: &mut [u8],...|
|`read_metric`|fn|pub|114-142|pub fn read_metric(stream: &mut TcpStream, unit: u8, regi...|
|`COIL_ON`|const|pub|145||
|`COIL_OFF`|const|pub|148||
|`format_hex`|fn|pub|155-161|pub fn format_hex(bytes: &[u8]) -> String|
|`write_single_coil`|fn|pub|179-224|pub fn write_single_coil(stream: &mut TcpStream, unit: u8...|


---

# mod.rs | Rust | 54L | 0 symbols | 0 imports | 25 comments
> Path: `src/eastronsdmmonitor/service/mod.rs`


---

# pid_file.rs | Rust | 221L | 18 symbols | 6 imports | 85 comments
> Path: `src/eastronsdmmonitor/service/pid_file.rs`

## Imports
```
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::os::unix::io::AsRawFd;
use crate::eastronsdmmonitor::version_check;
```

## Definitions

- const `pub const PID_FILE_NAME: &str = "eastronsdmmonitor.pid";` (L29)
- @brief File name of the PID file.
- const `pub const RUNTIME_DIR_VARIABLE: &str = "XDG_RUNTIME_DIR";` (L32)
- @brief Environment variable holding the per-user runtime directory (REQ-064).
### enum `pub enum PidFileError` `#[derive(Debug)]` (L36-41)
- @brief Another process holds the lock; carries its recorded PID when readable.
- @brief Filesystem or locking failure with diagnostic text.

### impl `impl PidFileError` `priv` (L43-53)
- @brief Build a filesystem failure from an I/O error and a path.
- @details Renders `<operation text>: <path>: <error>`.
- @param action Description of the failing operation.
- fn `fn from_io(action: &str, path: &Path, error: &io::Error) -> Self` `priv` (L50-52)
  - @brief Build a filesystem failure from an I/O error and a path.
  - @details Renders `<operation text>: <path>: <error>`.
  - @param action Description of the failing operation.
  - @param path File involved in the failure.
  - @param error Underlying I/O error.
  - @return Error value carrying the diagnostic.

### impl `impl fmt::Display for PidFileError` `priv` (L55-69)
- @brief Render the user-facing diagnostic.
- @param f Output formatter.
- @return `fmt::Result` of the formatter.
- fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L59-68)
  - @brief Render the user-facing diagnostic.
  - @param f Output formatter.
  - @return `fmt::Result` of the formatter.

### struct `pub struct PidFile` `#[derive(Debug)]` (L77-82)
- @brief Path of the guarded PID file.
- @brief Open descriptor holding the lock.

### impl `impl PidFile` `priv` (L84-140)
- @brief Acquire the exclusive PID file lock and record the current PID.
- @details Creates missing parent directories, opens the file with
- fn `pub fn acquire(path: &Path) -> Result<Self, PidFileError>` (L95-122)
  - @brief Acquire the exclusive PID file lock and record the current PID.
  - @details Creates missing parent directories, opens the file with
read, write, and create permissions without truncation,
locks the descriptor, truncates, writes `<pid>\n`, and
fsyncs. The caller keeps the returned guard alive until
process exit. Complexity: O(1).
  - @param path Absolute path of the PID file.
  - @return Guard owning the locked descriptor.
  - @exception PidFileError::AlreadyRunning When another process holds the lock.
  - @exception PidFileError::Io On any directory, open, lock, write, or sync failure.
- fn `pub fn path(&self) -> &Path` (L127-129)
- fn `pub fn recorded_pid(&self) -> Option<u32>` (L137-139)

### impl `impl Drop for PidFile` `priv` (L142-149)
- @brief Remove the PID file; the lock is released when the descriptor closes.
- @details Removal is best effort: the descriptor closes right after
- fn `fn drop(&mut self)` `priv` (L146-148)

### fn `fn lock_exclusive(file: &File, path: &Path) -> Result<(), PidFileError>` `priv` `#[cfg(unix)]` (L161-177)

### fn `fn lock_exclusive(file: &File, path: &Path) -> Result<(), PidFileError>` `priv` `#[cfg(not(unix))]` (L186-189)

### fn `fn read_pid(mut file: &File) -> Option<u32>` `priv` (L196-201)
- @brief Read the PID recorded in a PID file.
- @details Rewinds the descriptor, reads its whole content, and parses the
leading decimal integer. Complexity: O(file size).
- @param file Descriptor positioned anywhere; consumed to end.
- @return Recorded PID, or `None` when unreadable or non-numeric.

### fn `pub fn default_pid_file_path() -> Option<PathBuf>` `#[must_use]` (L211-221)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`PID_FILE_NAME`|const|pub|29||
|`RUNTIME_DIR_VARIABLE`|const|pub|32||
|`PidFileError`|enum|pub|36-41|pub enum PidFileError|
|`PidFileError`|impl|priv|43-53|impl PidFileError|
|`PidFileError.from_io`|fn|priv|50-52|fn from_io(action: &str, path: &Path, error: &io::Error) ...|
|`PidFileError`|impl|priv|55-69|impl fmt::Display for PidFileError|
|`PidFileError.fmt`|fn|priv|59-68|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
|`PidFile`|struct|pub|77-82|pub struct PidFile|
|`PidFile`|impl|priv|84-140|impl PidFile|
|`PidFile.acquire`|fn|pub|95-122|pub fn acquire(path: &Path) -> Result<Self, PidFileError>|
|`PidFile.path`|fn|pub|127-129|pub fn path(&self) -> &Path|
|`PidFile.recorded_pid`|fn|pub|137-139|pub fn recorded_pid(&self) -> Option<u32>|
|`PidFile`|impl|priv|142-149|impl Drop for PidFile|
|`PidFile.drop`|fn|priv|146-148|fn drop(&mut self)|
|`lock_exclusive`|fn|priv|161-177|fn lock_exclusive(file: &File, path: &Path) -> Result<(),...|
|`lock_exclusive`|fn|priv|186-189|fn lock_exclusive(file: &File, path: &Path) -> Result<(),...|
|`read_pid`|fn|priv|196-201|fn read_pid(mut file: &File) -> Option<u32>|
|`default_pid_file_path`|fn|pub|211-221|pub fn default_pid_file_path() -> Option<PathBuf>|


---

# pushover.rs | Rust | 246L | 23 symbols | 6 imports | 84 comments
> Path: `src/eastronsdmmonitor/service/pushover.rs`

## Imports
```
use std::fmt::Debug;
use std::time::Duration;
use serde_json::Value;
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
use crate::eastronsdmmonitor::version_check;
```

## Definitions

- const `pub const PUSHOVER_ENDPOINT: &str = "https://api.pushover.net/1/messages.json";` (L26)
- @brief Production Pushover Messages HTTPS API endpoint (REQ-104).
- const `pub const PUSHOVER_TIMEOUT: Duration = Duration::from_secs(5);` (L29)
- @brief Global HTTP timeout bounding every Pushover request (REQ-105).
- const `pub const EMERGENCY_RETRY_SECONDS: u32 = 60;` (L32)
- @brief Retry interval in seconds included for emergency priority (`2`) notifications (REQ-105).
- const `pub const EMERGENCY_EXPIRE_SECONDS: u32 = 3600;` (L35)
- @brief Expiration window in seconds included for emergency priority (`2`) notifications (REQ-105).
### struct `pub struct PushoverMessage` `#[derive(Debug, Clone, PartialEq, Eq)]` (L39-50)
- @brief Pushover application API token.
- @brief Pushover recipient user key.

### fn `pub fn build_form_fields(payload: &PushoverMessage) -> Vec<(&'static str, String)>` `#[must_use]` (L61-72)

### trait `pub trait PushoverSender: Send + Sync + Debug` (L81-86)
- @brief Deliver one Pushover notification.
- @param payload Complete notification payload.
- @return `Ok(())` when accepted by Pushover; `Err(reason)` on failure.

### fn `fn send(&self, payload: &PushoverMessage) -> Result<(), String>` `priv` (L85-90)
- @brief Deliver one Pushover notification.
- @brief Blocking HTTPS Pushover sender backed by `ureq`.
- @param payload Complete notification payload.
- @return `Ok(())` when accepted by Pushover; `Err(reason)` on failure.

### struct `pub struct HttpPushoverSender` `#[derive(Debug, Clone, PartialEq, Eq)]` (L90-97)
- @brief Target API URL (production `PUSHOVER_ENDPOINT` or test loopback URL).
- @brief Global request timeout.

### impl `impl HttpPushoverSender` `priv` (L99-134)
- @brief Build the production Pushover sender targeting `PUSHOVER_ENDPOINT`.
- @return Configured HTTPS sender with `PUSHOVER_TIMEOUT`.
- fn `pub fn new() -> Self` (L103-105)
- fn `pub fn with_endpoint(endpoint: impl Into<String>, timeout: Duration) -> Self` (L113-119)
- fn `pub fn endpoint(&self) -> &str` (L124-126)
- fn `pub fn timeout(&self) -> Duration` (L131-133)

### impl `impl Default for HttpPushoverSender` `priv` (L136-142)
- @brief Build the default production Pushover sender.
- @return Result of `HttpPushoverSender::new`.
- fn `fn default() -> Self` `priv` (L139-141)
  - @brief Build the default production Pushover sender.
  - @return Result of `HttpPushoverSender::new`.

### impl `impl PushoverSender for HttpPushoverSender` `priv` (L144-177)
- @brief Submit one notification via HTTP POST form encoding.
- @details Never embeds secret token or user values into returned error
- fn `fn send(&self, payload: &PushoverMessage) -> Result<(), String>` `priv` (L151-176)
  - @brief Submit one notification via HTTP POST form encoding.
  - @details Never embeds secret token or user values into returned error
strings. Complexity: O(message length).
  - @param payload Notification payload.
  - @return `Ok(())` on HTTP 2xx; `Err(diagnostic)` on HTTP error or transport failure.
  - @satisfies REQ-104 REQ-105

### struct `pub struct PushoverCredentials` `#[derive(Debug, Clone, Default, PartialEq, Eq)]` (L185-192)
- @brief Pushover application API token (empty disables Pushover).
- @brief Pushover recipient user key (empty disables Pushover).

### impl `impl PushoverCredentials` `priv` (L194-224)
- @brief Decode the `alerting` Pushover credentials from the effective configuration.
- @param schema Full-schema effective configuration projection.
- @return Decoded credentials; empty strings denote an unconfigured account.
- fn `pub fn from_schema(schema: &Value) -> Self` (L199-216)
  - @brief Decode the `alerting` Pushover credentials from the effective configuration.
  - @param schema Full-schema effective configuration projection.
  - @return Decoded credentials; empty strings denote an unconfigured account.
  - @satisfies REQ-103 REQ-153
- fn `pub fn configured(&self) -> bool` (L221-223)

### fn `pub fn format_test_notification(credentials: &PushoverCredentials) -> PushoverMessage` (L233-246)
- @brief Build the Pushover test notification dispatched by `POST /api/push/test` (REQ-153).
- @details The title follows the `<UTC timestamp> *** <Event> ***` convention
of the alarm notifications so one Pushover account groups test and
alert messages consistently. Complexity: O(1).
- @param credentials Configured Pushover account credentials.
- @return Complete notification payload.
- @satisfies REQ-153

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`PUSHOVER_ENDPOINT`|const|pub|26||
|`PUSHOVER_TIMEOUT`|const|pub|29||
|`EMERGENCY_RETRY_SECONDS`|const|pub|32||
|`EMERGENCY_EXPIRE_SECONDS`|const|pub|35||
|`PushoverMessage`|struct|pub|39-50|pub struct PushoverMessage|
|`build_form_fields`|fn|pub|61-72|pub fn build_form_fields(payload: &PushoverMessage) -> Ve...|
|`PushoverSender`|trait|pub|81-86|pub trait PushoverSender: Send + Sync + Debug|
|`send`|fn|priv|85-90|fn send(&self, payload: &PushoverMessage) -> Result<(), S...|
|`HttpPushoverSender`|struct|pub|90-97|pub struct HttpPushoverSender|
|`HttpPushoverSender`|impl|priv|99-134|impl HttpPushoverSender|
|`HttpPushoverSender.new`|fn|pub|103-105|pub fn new() -> Self|
|`HttpPushoverSender.with_endpoint`|fn|pub|113-119|pub fn with_endpoint(endpoint: impl Into<String>, timeout...|
|`HttpPushoverSender.endpoint`|fn|pub|124-126|pub fn endpoint(&self) -> &str|
|`HttpPushoverSender.timeout`|fn|pub|131-133|pub fn timeout(&self) -> Duration|
|`HttpPushoverSender`|impl|priv|136-142|impl Default for HttpPushoverSender|
|`HttpPushoverSender.default`|fn|priv|139-141|fn default() -> Self|
|`HttpPushoverSender`|impl|priv|144-177|impl PushoverSender for HttpPushoverSender|
|`HttpPushoverSender.send`|fn|priv|151-176|fn send(&self, payload: &PushoverMessage) -> Result<(), S...|
|`PushoverCredentials`|struct|pub|185-192|pub struct PushoverCredentials|
|`PushoverCredentials`|impl|priv|194-224|impl PushoverCredentials|
|`PushoverCredentials.from_schema`|fn|pub|199-216|pub fn from_schema(schema: &Value) -> Self|
|`PushoverCredentials.configured`|fn|pub|221-223|pub fn configured(&self) -> bool|
|`format_test_notification`|fn|pub|233-246|pub fn format_test_notification(credentials: &PushoverCre...|


---

# rest_api.rs | Rust | 530L | 0 symbols | 0 imports | 1 comments
> Path: `src/eastronsdmmonitor/service/rest_api.rs`


---

# signal_hub.rs | Rust | 245L | 16 symbols | 2 imports | 95 comments
> Path: `src/eastronsdmmonitor/service/signal_hub.rs`

## Imports
```
use std::io;
use std::sync::atomic::{AtomicI32, Ordering};
```

## Definitions

### enum `pub enum SignalEvent` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L25-34)
- @brief `SIGTERM` or `SIGINT`: soft stop of every runner thread (REQ-056, REQ-057).
- @brief `SIGHUP`: configuration reload (REQ-058).

- const `static WRITE_END: AtomicI32 = AtomicI32::new(-1);` `priv` (L39)
- const `const LIFECYCLE_SIGNALS: [libc::c_int; 5] = [` `priv` (L42)
- @brief Lifecycle signals forwarded to the main thread.
### fn `extern "C" fn forward_signal(signal: libc::c_int)` `priv` (L55-65)
- @brief Forward one lifecycle signal into the self-pipe.
- @details Async-signal-safe: one `write(2)` of the signal number; the
return value is irrelevant because the pipe cannot fill (five
distinct one-byte signals at most per burst).
- @param signal Received signal number.

### struct `pub struct SignalHub` `#[derive(Debug)]` (L71-76)
- @brief Read end of the self-pipe consumed by the main thread.
- @brief Write end of the self-pipe written by the handlers.

### impl `impl SignalHub` `priv` (L78-209)
- @brief Create the self-pipe and install the lifecycle signal handlers.
- @details Creates the pipe with `FD_CLOEXEC` on both ends, publishes
- fn `pub fn install() -> io::Result<Self>` (L88-108)
  - @brief Create the self-pipe and install the lifecycle signal handlers.
  - @details Creates the pipe with `FD_CLOEXEC` on both ends, publishes
the write end, installs `forward_signal` for every lifecycle
signal with `SA_RESTART` and the whole lifecycle set masked
during the handler, then sets `SIGPIPE` to `SIG_IGN`. On a
failure the descriptors close and the default dispositions
are restored before the error returns. Complexity: O(1).
  - @return Hub owning the pipe.
  - @exception io::Error When `pipe`, `fcntl`, `sigaction`, or `signal` fails.
- fn `fn configure(&self) -> io::Result<()>` `priv` (L115-140)
  - @brief Apply `FD_CLOEXEC` and register every lifecycle handler.
  - @details Runs after the pipe creation; a failure triggers
`restore_defaults`. Complexity: O(number of lifecycle signals).
  - @return `Ok(())` when every step succeeded.
  - @exception io::Error On `fcntl` or `sigaction` failure.
- fn `fn restore_defaults(&self)` `priv` (L144-151)
  - @brief Restore the default disposition of every lifecycle signal.
  - @details Runs on drop and on a partial installation failure.
- fn `pub fn block_lifecycle_signals() -> io::Result<()>` (L159-161)
  - @brief Block the lifecycle signal set on the calling thread.
  - @details Call before spawning runner threads so every thread inherits
the blocked mask and the handlers only ever run on the main
thread. Complexity: O(1).
  - @return `Ok(())` when `pthread_sigmask` succeeded.
  - @exception io::Error When `pthread_sigmask` fails.
- fn `pub fn unblock_lifecycle_signals() -> io::Result<()>` (L169-171)
  - @brief Unblock the lifecycle signal set on the calling thread.
  - @details Call on the main thread after the supervisor started every
slot; signals raised meanwhile stay pending and are delivered
right after the unblock. Complexity: O(1).
  - @return `Ok(())` when `pthread_sigmask` succeeded.
  - @exception io::Error When `pthread_sigmask` fails.
- fn `pub fn wait(&self) -> SignalEvent` (L178-195)
  - @brief Block until the next lifecycle event arrives.
  - @details Reads one byte from the self-pipe with `EINTR` retry; an
end-of-file or unreadable pipe maps to `Terminate` so the
service fails towards a safe stop. Complexity: O(1).
  - @return The event encoded by the received signal.
- fn `fn map(signal: libc::c_int) -> SignalEvent` `priv` (L201-208)
  - @brief Map one forwarded signal number to its lifecycle event.
  - @details Unknown numbers map to `Terminate`.
  - @param signal Forwarded signal number.
  - @return Lifecycle event.

### impl `impl Drop for SignalHub` `priv` (L211-223)
- @brief Restore the default dispositions and close the self-pipe.
- fn `fn drop(&mut self)` `priv` (L213-222)
  - @brief Restore the default dispositions and close the self-pipe.

### fn `fn change_mask(how: libc::c_int) -> io::Result<()>` `priv` (L231-245)
- @brief Apply one `pthread_sigmask` operation with the lifecycle signal set.
- @details Builds the full lifecycle set and applies `how` on the calling
thread. Complexity: O(1).
- @param `SIG_BLOCK` or `SIG_UNBLOCK`.
- @return `Ok(())` when the kernel applied the mask.
- @exception io::Error When `pthread_sigmask` fails.

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`SignalEvent`|enum|pub|25-34|pub enum SignalEvent|
|`WRITE_END`|const|priv|39||
|`LIFECYCLE_SIGNALS`|const|priv|42||
|`forward_signal`|fn|priv|55-65|extern "C" fn forward_signal(signal: libc::c_int)|
|`SignalHub`|struct|pub|71-76|pub struct SignalHub|
|`SignalHub`|impl|priv|78-209|impl SignalHub|
|`SignalHub.install`|fn|pub|88-108|pub fn install() -> io::Result<Self>|
|`SignalHub.configure`|fn|priv|115-140|fn configure(&self) -> io::Result<()>|
|`SignalHub.restore_defaults`|fn|priv|144-151|fn restore_defaults(&self)|
|`SignalHub.block_lifecycle_signals`|fn|pub|159-161|pub fn block_lifecycle_signals() -> io::Result<()>|
|`SignalHub.unblock_lifecycle_signals`|fn|pub|169-171|pub fn unblock_lifecycle_signals() -> io::Result<()>|
|`SignalHub.wait`|fn|pub|178-195|pub fn wait(&self) -> SignalEvent|
|`SignalHub.map`|fn|priv|201-208|fn map(signal: libc::c_int) -> SignalEvent|
|`SignalHub`|impl|priv|211-223|impl Drop for SignalHub|
|`SignalHub.drop`|fn|priv|213-222|fn drop(&mut self)|
|`change_mask`|fn|priv|231-245|fn change_mask(how: libc::c_int) -> io::Result<()>|


---

# supervisor.rs | Rust | 926L | 1 symbols | 16 imports | 24 comments
> Path: `src/eastronsdmmonitor/service/supervisor.rs`

## Imports
```
use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use serde_json::Value;
use crate::eastronsdmmonitor::service::alerting::{AlertPhase, ProlongedPhase};
use crate::eastronsdmmonitor::service::bus::ModbusBus;
use crate::eastronsdmmonitor::service::history::History;
use crate::eastronsdmmonitor::service::pushover::{HttpPushoverSender, PushoverSender};
use crate::eastronsdmmonitor::service::syslog::SyslogLogger;
use crate::eastronsdmmonitor::service::system_metrics::SystemSampler;
use crate::eastronsdmmonitor::service::web_push::WebPushManager;
use crate::eastronsdmmonitor::version_check;
```

## Definitions

### enum `pub enum SlotId` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L46-55)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`SlotId`|enum|pub|46-55|pub enum SlotId|


---

# syslog.rs | Rust | 322L | 26 symbols | 5 imports | 121 comments
> Path: `src/eastronsdmmonitor/service/syslog.rs`

## Imports
```
use std::ffi::CString;
use std::io::{self, Write};
use std::sync::atomic::{AtomicU32, Ordering};
use serde_json::Value;
use crate::eastronsdmmonitor::config;
```

## Definitions

### enum `pub enum LogLevel` `#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]` (L34-45)
- @brief Unrecoverable condition of one component (REQ-065, REQ-066).
- @brief Recoverable anomaly that does not change the lifecycle.

### impl `impl LogLevel` `priv` (L47-59)
- @brief Render the uppercase label used by the stderr echo.
- @return Static label text.
- fn `pub const fn label(self) -> &'static str` (L51-58)

### fn `const fn priority(self) -> libc::c_int` `priv` `#[cfg(unix)]` (L64-73)

### enum `pub enum DebugSection` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L80-101)
- @brief Process startup, signal handling, reloads, and shutdown.
- @brief Embedded web application HTTP requests.

### impl `impl DebugSection` `priv` (L103-127)
- @brief Single-bit mask identifying this section.
- @return Power-of-two bit mask.
- fn `pub const fn bit(self) -> u32` (L107-109)
- fn `pub const fn label(self) -> &'static str` (L114-126)

- const `pub const DEBUG_MASK_ALL: u32 = (1_u32 << config::DEBUG_SECTION_TOKENS.len()) - 1;` (L131)
- @brief Bitmask enabling every `DebugSection` variant.
### struct `pub struct SyslogLogger` `#[derive(Debug)]` (L138-146)
- @brief Owned C string passed to `openlog(3)`; dropped strictly after `closelog(3)` (REQ-113).

### impl `impl SyslogLogger` `priv` (L148-291)
- @brief Open the process-wide syslog connection with an identity.
- @details Calls `openlog(identity, LOG_PID, LOG_DAEMON)` and retains the
- fn `pub fn open(identity: &str) -> Self` (L159-177)
  - @brief Open the process-wide syslog connection with an identity.
  - @details Calls `openlog(identity, LOG_PID, LOG_DAEMON)` and retains the
owned `CString` for the entire logger lifetime (REQ-113); an
identity containing an interior NUL byte skips `openlog` and
leaves the default identity. The logger records whether stderr
is a terminal to decide the echo (A-28) and starts with debug
logging disabled (`debug_mask == 0`). Complexity: O(identity length).
  - @param identity Syslog identity tag, for example `eastronsdmmonitor`.
  - @return Logger bound to the opened connection.
  - @satisfies DES-117 REQ-113
- fn `pub fn debug_mask_from_config(schema: &Value) -> u32` (L187-202)
- fn `pub fn set_debug_mask(&self, mask: u32)` (L208-210)
  - @brief Update the active debug section bitmask atomically.
  - @details Takes effect immediately across every service thread without
locking (REQ-112, DES-128). Complexity: O(1).
  - @param mask New section bitmask (`0` disables all debug logs).
- fn `pub fn debug_mask(&self) -> u32` (L215-217)
- fn `pub fn debug_enabled(&self, section: DebugSection) -> bool` (L224-226)
- fn `pub fn debug(&self, section: DebugSection, message: impl FnOnce() -> String)` (L235-242)
  - @brief Emit one `LOG_DEBUG` diagnostic record only when `section` is enabled.
  - @details Evaluates `message` lazily so disabled sections perform zero
string formatting or allocation (DES-128, REQ-112). Complexity:
O(1) when disabled; O(message length) when enabled.
  - @param section Diagnostic section owning the event.
  - @param message Closure producing the diagnostic message on demand.
  - @satisfies DES-128 REQ-112
- fn `pub fn log(&self, level: LogLevel, message: &str)` (L251-266)
  - @brief Submit one message to syslog and, when enabled, to stderr.
  - @details Submits the message through `syslog(priority, "%s", text)`;
interior NUL bytes are removed before the conversion. The
stderr echo renders `<LEVEL> <message>` on one line.
Complexity: O(message length).
  - @param level Severity of the message.
  - @param message Single-line message text.
- fn `pub fn error(&self, message: &str)` (L270-272)
  - @brief Log one message at `LogLevel::Error`.
  - @param message Single-line message text.
- fn `pub fn warning(&self, message: &str)` (L276-278)
  - @brief Log one message at `LogLevel::Warning`.
  - @param message Single-line message text.
- fn `pub fn notice(&self, message: &str)` (L282-284)
  - @brief Log one message at `LogLevel::Notice`.
  - @param message Single-line message text.
- fn `pub fn info(&self, message: &str)` (L288-290)
  - @brief Log one message at `LogLevel::Info`.
  - @param message Single-line message text.

### impl `impl Drop for SyslogLogger` `priv` (L293-304)
- @brief Close the process-wide syslog connection before freeing `_identity`.
- @details Rust runs `Drop::drop` prior to dropping struct fields, so
- fn `fn drop(&mut self)` `priv` (L297-303)

### fn `fn stderr_is_terminal() -> bool` `priv` `#[cfg(unix)]` (L310-314)

### fn `fn stderr_is_terminal() -> bool` `priv` `#[cfg(not(unix))]` (L320-322)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`LogLevel`|enum|pub|34-45|pub enum LogLevel|
|`LogLevel`|impl|priv|47-59|impl LogLevel|
|`LogLevel.label`|fn|pub|51-58|pub const fn label(self) -> &'static str|
|`priority`|fn|priv|64-73|const fn priority(self) -> libc::c_int|
|`DebugSection`|enum|pub|80-101|pub enum DebugSection|
|`DebugSection`|impl|priv|103-127|impl DebugSection|
|`DebugSection.bit`|fn|pub|107-109|pub const fn bit(self) -> u32|
|`DebugSection.label`|fn|pub|114-126|pub const fn label(self) -> &'static str|
|`DEBUG_MASK_ALL`|const|pub|131||
|`SyslogLogger`|struct|pub|138-146|pub struct SyslogLogger|
|`SyslogLogger`|impl|priv|148-291|impl SyslogLogger|
|`SyslogLogger.open`|fn|pub|159-177|pub fn open(identity: &str) -> Self|
|`SyslogLogger.debug_mask_from_config`|fn|pub|187-202|pub fn debug_mask_from_config(schema: &Value) -> u32|
|`SyslogLogger.set_debug_mask`|fn|pub|208-210|pub fn set_debug_mask(&self, mask: u32)|
|`SyslogLogger.debug_mask`|fn|pub|215-217|pub fn debug_mask(&self) -> u32|
|`SyslogLogger.debug_enabled`|fn|pub|224-226|pub fn debug_enabled(&self, section: DebugSection) -> bool|
|`SyslogLogger.debug`|fn|pub|235-242|pub fn debug(&self, section: DebugSection, message: impl ...|
|`SyslogLogger.log`|fn|pub|251-266|pub fn log(&self, level: LogLevel, message: &str)|
|`SyslogLogger.error`|fn|pub|270-272|pub fn error(&self, message: &str)|
|`SyslogLogger.warning`|fn|pub|276-278|pub fn warning(&self, message: &str)|
|`SyslogLogger.notice`|fn|pub|282-284|pub fn notice(&self, message: &str)|
|`SyslogLogger.info`|fn|pub|288-290|pub fn info(&self, message: &str)|
|`SyslogLogger`|impl|priv|293-304|impl Drop for SyslogLogger|
|`SyslogLogger.drop`|fn|priv|297-303|fn drop(&mut self)|
|`stderr_is_terminal`|fn|priv|310-314|fn stderr_is_terminal() -> bool|
|`stderr_is_terminal`|fn|priv|320-322|fn stderr_is_terminal() -> bool|


---

# system_metrics.rs | Rust | 268L | 22 symbols | 2 imports | 83 comments
> Path: `src/eastronsdmmonitor/service/system_metrics.rs`

## Imports
```
use std::fs;
use crate::eastronsdmmonitor::version_check;
```

## Definitions

- const `pub const PROC_STAT: &str = "/proc/stat";` (L19)
- @brief Kernel file holding the aggregate CPU time counters.
- const `pub const PROC_LOADAVG: &str = "/proc/loadavg";` (L22)
- @brief Kernel file holding the load averages.
- const `pub const PROC_MEMINFO: &str = "/proc/meminfo";` (L25)
- @brief Kernel file holding the memory counters in kibibytes.
- const `const KIBIBYTE: u64 = 1024;` `priv` (L28)
- @brief Kibibyte to byte conversion factor of `/proc/meminfo` values.
### struct `pub struct CpuMetrics` `#[derive(Debug, Clone, Copy, PartialEq)]` (L32-39)
- @brief CPU usage percentage between the two latest samples (`0.0` before the second sample).
- @brief Number of logical CPUs available to the process.

### struct `pub struct MemoryMetrics` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L43-50)
- @brief `MemTotal` in bytes.
- @brief `MemTotal` minus `MemAvailable` in bytes.

### struct `pub struct SystemMetrics` `#[derive(Debug, Clone, Copy, PartialEq)]` (L54-61)
- @brief CPU usage, count, and load averages.
- @brief Memory totals in bytes.

### struct `pub struct SystemSampler` `#[derive(Debug)]` (L68-75)
- @brief CPU time counters of the previous successful sample.
- @brief Metrics of the latest successful sample.

### impl `impl SystemSampler` `priv` (L77-152)
- @brief Build a sampler holding the first sample.
- @details Reads the three kernel files once; the first CPU usage value
- fn `pub fn new() -> Self` (L83-103)
  - @brief Build a sampler holding the first sample.
  - @details Reads the three kernel files once; the first CPU usage value
is `0.0` because no previous counters exist. Complexity:
O(file size).
  - @return Sampler with the initial sample.
- fn `pub fn refresh(&mut self) -> Result<(), String>` (L110-130)
  - @brief Read the kernel files and publish the new sample.
  - @details Every file is read before any field is mutated, so a failure
keeps the previous metrics and only records `last_error`.
Complexity: O(file size).
  - @return `Ok(())` when the three files were read; `Err(text)` otherwise.
- fn `pub fn metrics(&self) -> SystemMetrics` (L135-137)
- fn `pub fn last_error(&self) -> &str` (L142-144)
- fn `pub fn record_failure(&mut self, error: String)` (L149-151)
  - @brief Record a failed refresh without altering the published metrics.
  - @details Called by the REST loop when `refresh` returned `Err`.
  - @param error Diagnostic of the failed read.

### impl `impl Default for SystemSampler` `priv` (L154-160)
- @brief Build the default sampler.
- @return Result of `SystemSampler::new`.
- fn `fn default() -> Self` `priv` (L157-159)
  - @brief Build the default sampler.
  - @return Result of `SystemSampler::new`.

### fn `fn cpu_usage_percent(previous: &[u64], current: &[u64]) -> f64` `priv` `#[must_use]` (L170-185)

### fn `fn read_cpu_times() -> Result<Vec<u64>, String>` `priv` (L191-208)
- @brief Read the aggregate CPU time counters.
- @details Parses the first line of `/proc/stat` starting with `cpu ` into
its first eight counters. Complexity: O(file size).
- @return Counter vector, or `Err(text)` when the file is unreadable or malformed.

### fn `fn read_load_average() -> Result<[f64; 3], String>` `priv` (L214-226)
- @brief Read the one, five, and fifteen minute load averages.
- @details Parses the first three fields of `/proc/loadavg`. Complexity:
O(file size).
- @return Load averages, or `Err(text)` when the file is unreadable or malformed.

### fn `fn read_memory() -> Result<MemoryMetrics, String>` `priv` (L233-243)
- @brief Read the memory counters.
- @details Parses `MemTotal` and `MemAvailable` (kibibytes) from
`/proc/meminfo`; used memory is the saturated difference.
Complexity: O(file size).
- @return Memory metrics, or `Err(text)` when a counter is unreadable.

### fn `fn memory_field(text: &str, name: &str) -> Result<u64, String>` `priv` (L251-258)
- @brief Extract one kibibyte counter of `/proc/meminfo`.
- @details Matches `Name: <value> kB` line prefixes. Complexity: O(file
size).
- @param text Content of `/proc/meminfo`.
- @param name Counter name.
- @return Value in kibibytes, or `Err(text)` when absent or non-numeric.

### fn `fn cpu_count() -> u32` `priv` `#[must_use]` (L264-268)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`PROC_STAT`|const|pub|19||
|`PROC_LOADAVG`|const|pub|22||
|`PROC_MEMINFO`|const|pub|25||
|`KIBIBYTE`|const|priv|28||
|`CpuMetrics`|struct|pub|32-39|pub struct CpuMetrics|
|`MemoryMetrics`|struct|pub|43-50|pub struct MemoryMetrics|
|`SystemMetrics`|struct|pub|54-61|pub struct SystemMetrics|
|`SystemSampler`|struct|pub|68-75|pub struct SystemSampler|
|`SystemSampler`|impl|priv|77-152|impl SystemSampler|
|`SystemSampler.new`|fn|pub|83-103|pub fn new() -> Self|
|`SystemSampler.refresh`|fn|pub|110-130|pub fn refresh(&mut self) -> Result<(), String>|
|`SystemSampler.metrics`|fn|pub|135-137|pub fn metrics(&self) -> SystemMetrics|
|`SystemSampler.last_error`|fn|pub|142-144|pub fn last_error(&self) -> &str|
|`SystemSampler.record_failure`|fn|pub|149-151|pub fn record_failure(&mut self, error: String)|
|`SystemSampler`|impl|priv|154-160|impl Default for SystemSampler|
|`SystemSampler.default`|fn|priv|157-159|fn default() -> Self|
|`cpu_usage_percent`|fn|priv|170-185|fn cpu_usage_percent(previous: &[u64], current: &[u64]) -...|
|`read_cpu_times`|fn|priv|191-208|fn read_cpu_times() -> Result<Vec<u64>, String>|
|`read_load_average`|fn|priv|214-226|fn read_load_average() -> Result<[f64; 3], String>|
|`read_memory`|fn|priv|233-243|fn read_memory() -> Result<MemoryMetrics, String>|
|`memory_field`|fn|priv|251-258|fn memory_field(text: &str, name: &str) -> Result<u64, St...|
|`cpu_count`|fn|priv|264-268|fn cpu_count() -> u32|


---

# app.js | JavaScript | 3823L | 124 symbols | 0 imports | 111 comments
> Path: `src/eastronsdmmonitor/service/web/app.js`
- @brief Reverse-proxy-ready, multi-device PWA status application for Eastron SDM Monitor.
- @details Uses strictly relative same-origin endpoints (`./api/*`, `./sw.js`) with
`credentials: "same-origin"` so nginx can terminate TLS and authentication at root
or any subpath (REQ-069, REQ-077, REQ-120). Detects desktop, tablet (including
iPadOS), and mobile/iPhone runtimes (REQ-121), renders a 270-degree pressure-gauge
analog power dial with green/yellow/red arcs and sliding-window peak-hold (REQ-124, REQ-155), renders an
interactive stacked historical consumption bar chart with variable window, scale
switching, legend filtering, and brush/wheel/button zoom (REQ-125 to REQ-127), and
manages Service Worker registration and RFC 8291/8292 Web Push subscriptions
(REQ-110, REQ-122, REQ-123). Automatically detects browser light/dark
`prefers-color-scheme` with reactive live updates and renders a conditional
dark-theme fallback toggle (enabled by default) only when automatic detection is
unavailable (REQ-128, REQ-129). A header theme slider (`Auto`, `Light`, `Dark`)
persists its selection in `localStorage` and lets `Light`/`Dark` override detection
while `Auto` keeps the automatic behavior (REQ-146 to REQ-151). The
**Send Test Alert** control broadcasts the test notification to every
subscriber and to the Pushover account (REQ-152, REQ-154).
Complexity: O(buckets x devices) per chart render.
- @satisfies DES-119 REQ-069 REQ-077 REQ-096 REQ-097 REQ-110 REQ-120 REQ-121 REQ-122 REQ-123 REQ-124 REQ-125 REQ-126 REQ-127 REQ-128 REQ-129 REQ-132 REQ-133 REQ-144 REQ-145 REQ-146 REQ-147 REQ-148 REQ-149 REQ-150 REQ-151 REQ-152 REQ-154 REQ-155

## Definitions

- const `const STATUS_URL = "./api/status";` (L26)
- const `const HISTORY_URL = "./api/history";` (L27)
- const `const PUSH_VAPID_URL = "./api/push/vapid-public-key";` (L28)
- const `const PUSH_SUBSCRIBE_URL = "./api/push/subscribe";` (L29)
- const `const PUSH_UNSUBSCRIBE_URL = "./api/push/unsubscribe";` (L30)
- const `const PUSH_TEST_URL = "./api/push/test";` (L31)
- const `const SW_URL = "./sw.js";` (L32)
- const `const POLL_INTERVAL_MS = 2000;` (L34)
- const `const CLOCK_INTERVAL_MS = 1000;` (L35)
- const `const HISTORY_REFRESH_MS = 30000;` (L36)
- const `const MIN_ZOOM_SPAN_SECONDS = 60;` (L37)
- const `const MAX_ZOOM_SPAN_SECONDS = 366 * 86400;` (L38)
- const `const ENERGY_MIN_PRESET_SECONDS = 3600;` (L39)
- const `const ENERGY_MINUTE_MAX_SPAN_SECONDS = 6 * 3600;` (L40)
- const `const ENERGY_HOUR_MAX_SPAN_SECONDS = 7 * 86400;` (L41)
- const `const ENERGY_DAY_MAX_SPAN_SECONDS = 90 * 86400;` (L42)
- const `const DEFAULT_THRESHOLD_WATTS = 3600;` (L43)
- const `const DEFAULT_PEAK_HOLD_SECONDS = 600;` (L44)
- const `const WARNING_MARGIN_RATIO = 0.8;` (L45)
- const `const GAUGE_START_DEG = -135;` (L46)
- const `const GAUGE_END_DEG = 135;` (L47)
- const `const GAUGE_SPAN_DEG = GAUGE_END_DEG - GAUGE_START_DEG;` (L48)
- const `const SVG_NS = "http://www.w3.org/2000/svg";` (L49)
- const `const IOS_DISMISS_STORAGE_KEY = "eastronsdm_ios_install_dismissed";` (L50)
- const `const THEME_FALLBACK_STORAGE_KEY = "eastronsdm_fallback_dark_theme";` (L51)
- const `const THEME_SETTING_STORAGE_KEY = "eastronsdm_theme_mode";` (L59)
- @brief `localStorage` key holding the header theme slider selection (REQ-150).
- @details Stores `auto`, `light`, or `dark`; the inline pre-paint script of `index.html` reads the same
literal key (REQ-151). Complexity: O(1). Side effects: none.
- @satisfies REQ-150
- const `const THEME_SETTING_ORDER = Object.freeze(["auto", "light", "dark"]);` (L60)
- const `const THEME_SLIDER_DRAG_THRESHOLD_PX = 6;` (L61)
- const `const THEME_PALETTES = Object.freeze({` (L68)
- @brief Theme-aware color palettes for PWA metadata, analog gauge SVGs, and stacked history charts (REQ-128).
- @details Defines WCAG-AA dark and light palettes synchronized with CSS custom properties in `styles.css`.
- @satisfies REQ-128
### fn `function getThemePalette(theme)` (L284-287)
- @brief Return the SVG and metadata palette matching the requested theme (REQ-128).
- @details Maps `"light"` to `THEME_PALETTES.light` and all other values to `THEME_PALETTES.dark`.
Complexity: O(1). Side effects: none.
- @param {string} [theme] Target theme name (`"light"` or `"dark"`, defaults to `appState.theme`).
- @return {object} Immutable theme palette object.
- @satisfies REQ-128

### fn `function getSeriesColor(index, theme)` (L299-303)
- @brief Return the theme-synchronized series color for a zero-based meter index (REQ-128, REQ-133, REQ-145).
- @details Centralizes meter color lookup on `getThemePalette(theme).series` so Dashboard sensor tiles,
History stacked bars, History visible totals, and History legend share exact color parity across
dark and light themes. Complexity: O(1). Side effects: none.
- @param {number} index Zero-based meter index.
- @param {string} [theme] Optional theme name (`"light"` or `"dark"`, defaults to `appState.theme`).
- @return {string} CSS hex color string.
- @satisfies REQ-128 REQ-133 REQ-145

### fn `function detectThemePreference(env)` (L316-362)
- @brief Detect browser `prefers-color-scheme` or resolve the conditional dark-theme fallback (REQ-128, REQ-129).
- @details Treats automatic detection as available only when `matchMedia` executes without throwing
and at least one of `(prefers-color-scheme: dark)` or `(prefers-color-scheme: light)`
matches with `media !== "not all"`. When unavailable, enters manual fallback mode,
reading `THEME_FALLBACK_STORAGE_KEY` from `localStorage` on a best-effort basis and
defaulting to `"dark"` (dark flag enabled). Complexity: O(1). Side effects: none.
- @param {object} [env] Optional `{ matchMedia, storage }` override for deterministic unit testing.
- @return {{theme: string, mode: string, autoSupported: boolean}} Resolved theme state.
- @satisfies REQ-128 REQ-129

### fn `const queryMedia = (query) => (hasEnvMatchMedia ? source.matchMedia(query) : window.matchMedia(query))` (L325-336)

### fn `function normalizeThemeSetting(setting)` (L372-374)
- @brief Normalize a theme slider selection to `auto`, `light`, or `dark` (REQ-146, REQ-150).
- @details Maps `light` and `dark` to themselves and every other value (including `null`,
`undefined`, and unknown strings) to the default `auto`. Complexity: O(1). Side effects: none.
- @param {*} setting Raw slider selection.
- @return {string} Normalized slider selection.
- @satisfies REQ-146 REQ-150

### fn `function resolveThemeStorage(env)` (L386-395)
- @brief Resolve the Web Storage object backing the theme slider persistence (REQ-150).
- @details Prefers the `storage` member of `env` when present, then the global `localStorage`,
and returns `null` when neither exposes both `getItem` and `setItem`. Must be called
inside a `try` block because reading the `localStorage` global throws under opaque
origins. Complexity: O(1). Side effects: none.
- @param {object} env Environment object (`{}` or an override).
- @return {object|null} Storage object or `null`.
- @satisfies REQ-150

### fn `function readThemeSetting(env)` (L406-416)
- @brief Read the persisted theme slider selection from `localStorage` on a best-effort basis (REQ-150).
- @details Reads `THEME_SETTING_STORAGE_KEY` and normalizes the value; a missing key, an invalid
value, unavailable storage, or a throwing storage access all resolve to `auto`.
Complexity: O(1). Side effects: none.
- @param {object} [env] Optional `{ storage }` override for deterministic unit testing.
- @return {string} Persisted slider selection or `auto`.
- @satisfies REQ-150

### fn `function persistThemeSetting(setting, env)` (L428-439)
- @brief Persist a theme slider selection in `localStorage` on a best-effort basis (REQ-150).
- @details Writes the normalized value to `THEME_SETTING_STORAGE_KEY` and swallows storage quota,
privacy-mode, and access errors. Complexity: O(1). Side effects: one storage write when
storage is reachable.
- @param {string} setting Slider selection (`auto`, `light`, or `dark`).
- @param {object} [env] Optional `{ storage }` override for deterministic unit testing.
- @return {boolean} `true` when the write completed.
- @satisfies REQ-150

### fn `function resolveThemePreference(setting, env)` (L453-472)
- @brief Resolve the effective theme state from a theme slider selection (REQ-146, REQ-147, REQ-148, REQ-149).
- @details `light` and `dark` force that theme in `manual` mode; `auto` delegates to
`detectThemePreference(env)`, so automatic detection (REQ-128) and the conditional
fallback (REQ-129) stay unchanged. `fallbackActive` is `true` only when the `auto`
selection runs without detection and therefore shows the REQ-129 fallback flag.
Complexity: O(1). Side effects: none.
- @param {string} setting Raw slider selection.
- @param {object} [env] Optional `{ matchMedia, storage }` override forwarded to `detectThemePreference`.
- @return {{setting: string, theme: string, mode: string, autoSupported: boolean, fallbackActive: boolean}} Resolved theme state.
- @satisfies REQ-146 REQ-147 REQ-148 REQ-149

### fn `function themeSettingButtons()` (L482-488)
- @brief List the header theme slider buttons with their selection values (REQ-146).
- @details Pairs each `#theme-mode-*` button element with `auto`, `light`, or `dark` in display
order; missing elements stay in the list as `null` and are skipped by the callers.
Complexity: O(1). Side effects: none.
- @return {Array<[object|null, string]>} Button element and selection pairs.
- @satisfies REQ-146

### fn `function themeSettingForPointerX(clientX, rect)` (L500-518)
- @brief Map a horizontal pointer coordinate inside `#theme-mode-switch` to its segment value (REQ-146, REQ-148).
- @details Divides the slider width into three equal horizontal thirds (`auto`, `light`, `dark`),
clamping out-of-range coordinates to the nearest edge segment.
Complexity: O(1). Side effects: none.
- @param {number} clientX Pointer horizontal viewport coordinate in pixels.
- @param {{left: number, width: number}|null|undefined} rect Bounding client rectangle of `#theme-mode-switch`.
- @return {string|null} Matching setting (`"auto"`, `"light"`, or `"dark"`), or `null` when invalid.
- @satisfies REQ-146 REQ-148

### fn `function nextThemeSettingForKey(currentSetting, key)` (L530-545)
- @brief Resolve the next theme slider selection for a keyboard navigation key (REQ-146, REQ-148).
- @details Steps across `["auto", "light", "dark"]` for `ArrowLeft`, `ArrowRight`, `Home`, and
`End`, clamping at slider endpoints and returning `null` for unrelated keys.
Complexity: O(1). Side effects: none.
- @param {string} currentSetting Current normalized slider selection.
- @param {string} key KeyboardEvent `key` value.
- @return {string|null} Next theme setting or `null` when key is not handled.
- @satisfies REQ-146 REQ-148

### fn `function syncThemeSettingUI(setting)` (L555-564)
- @brief Highlight the theme slider button matching a selection (REQ-146).
- @details Toggles the `active` class and the `aria-pressed` attribute of the three header slider
buttons. Complexity: O(1). Side effects: mutates the slider button DOM state.
- @param {string} setting Normalized slider selection.
- @return {void} Nothing.
- @satisfies REQ-146

### fn `function applyTheme(theme, mode, options)` (L581-625)
- @brief Apply the active theme to root attributes, PWA metadata, theme slider, fallback toggle visibility, and SVG views (REQ-128, REQ-129, REQ-146, REQ-148, REQ-149).
- @details Sets `data-theme`, `data-theme-mode`, and `data-theme-setting` on `document.documentElement`,
synchronizes `meta[name="theme-color"]` and `meta[name="color-scheme"]`, highlights the
matching slider button, shows `#theme-toggle-wrap` only when `auto` runs without detection
(the REQ-129 fallback), reflects dark state on `#theme-dark-toggle`, and re-renders the
SVG power gauge and historical chart unless `options.rerender === false`. An absent
`options.setting` keeps the current selection, or `auto` when the mode is `auto`.
Complexity: O(1) plus SVG render cost. Side effects: mutates DOM and `appState`.
- @param {string} theme Target theme (`"light"` or `"dark"`).
- @param {string} [mode] Theme mode (`"auto"` or `"manual"`, defaults to `appState.themeMode`).
- @param {object} [options] Optional `{ rerender, setting }` control flags.
- @return {{theme: string, mode: string, setting: string, palette: object}} Applied theme snapshot.
- @satisfies REQ-128 REQ-129 REQ-146 REQ-147 REQ-148 REQ-149

### fn `function setThemeSetting(setting, env)` (L638-644)
- @brief Select a theme slider option: persist it, resolve the effective theme, and apply it (REQ-146, REQ-147, REQ-148, REQ-150).
- @details Normalizes the selection, writes `THEME_SETTING_STORAGE_KEY` best-effort, resolves the
theme through `resolveThemePreference()` so `auto` re-follows the current
`prefers-color-scheme`, and delegates to `applyTheme()` with SVG re-rendering.
Complexity: O(1) plus SVG render cost. Side effects: one storage write and a DOM theme update.
- @param {string} setting Slider selection (`auto`, `light`, or `dark`).
- @param {object} [env] Optional `{ matchMedia, storage }` override for deterministic unit testing.
- @return {{theme: string, mode: string, setting: string, palette: object, persisted: boolean}} Applied theme snapshot.
- @satisfies REQ-146 REQ-147 REQ-148 REQ-150

### fn `function initTheme()` (L657-690)
- @brief Initialize the theme slider from storage with automatic detection, reactive media listeners, or conditional dark-theme fallback (REQ-128, REQ-129, REQ-146, REQ-147, REQ-148, REQ-150).
- @details Restores the slider selection via `readThemeSetting()`, resolves the initial state through
`resolveThemePreference()`, applies root attributes and metadata prior to initial SVG
rendering, and registers `change` listeners (with legacy `addListener` fallback) on
`prefers-color-scheme` queries when automatic detection is available. The listeners only
update the theme while the slider stays on `auto`; forced selections ignore them.
Complexity: O(1). Side effects: updates DOM theme state and binds listeners.
- @return {{setting: string, theme: string, mode: string, autoSupported: boolean, fallbackActive: boolean}} Initial theme state.
- @satisfies REQ-128 REQ-129 REQ-146 REQ-147 REQ-148 REQ-150

### fn `const handleChange = () =>` (L662-670)

### fn `const bindMediaListener = (query) =>` (L671-685)

### fn `function detectDeviceProfile(env)` (L698-774)
- @brief Classify client device type, OS (including iPadOS), PWA standalone mode, orientation, and input mode (REQ-121).
- @param {object} [env] Optional environment override for deterministic unit testing.
- @return {object} Device profile `{ deviceType, os, standalone, orientation, inputMode, label }`.
- @satisfies REQ-121

### fn `const safeQueryMatches = (query) =>` (L709-719)

### fn `function syncIosInstallGuidance(profile)` (L784-792)
- @brief Synchronize inline iOS Home-Screen install guidance controls inside `#push-controls` (REQ-110, REQ-122).
- @details Shows the inline install steps and "How to Install" button exclusively when running
in non-standalone iOS Safari so users see why Push is disabled even if the top banner
was dismissed or scrolled out of view. Complexity: O(1).
- @param {object} profile Output of `detectDeviceProfile`.
- @satisfies REQ-110 REQ-122

### fn `function isCompactHistoryProfile(profile)` (L802-805)
- @brief Determine whether a client profile requires compact mobile portrait History chart geometry (REQ-121, REQ-125).
- @details Returns `true` when `deviceType === "mobile"` and `orientation === "portrait"`.
Complexity: O(1). Side effects: none.
- @param {object|null|undefined} [profile] Device profile object (defaults to `appState.deviceProfile`).
- @return {boolean} `true` for mobile portrait compact chart layout.
- @satisfies REQ-121 REQ-125

### fn `function applyDeviceProfile(profile)` (L812-838)
- @brief Apply the detected device profile to `document.documentElement`, header badge, iOS install guides, and compact chart layout (REQ-121, REQ-122, REQ-125).
- @param {object} profile Output of `detectDeviceProfile`.
- @satisfies REQ-121 REQ-122 REQ-125

### fn `function computeGaugeMaxScale(thresholdWatts)` (L845-859)
- @brief Round a power ceiling up to a clean pressure-gauge full-scale step (`>= 1.35 * threshold`) (REQ-124).
- @param {number} thresholdWatts Alert threshold in Watts.
- @return {number} Clean positive dial maximum in Watts.

### fn `function computeGaugeModel(watts, thresholdWatts, options)` (L869-944)
- @brief Compute the complete geometric and semantic model of the 270-degree analog pressure gauge (REQ-124).
- @param {number|null|undefined} watts Current combined active power in Watts.
- @param {number|null|undefined} thresholdWatts Alert threshold in Watts.
- @param {object} [options] Optional `{ peakWatts, warningRatio, alertState }`.
- @return {object} Pure gauge model used by SVG rendering and deterministic unit tests.
- @satisfies REQ-124

### fn `const valueToAngle = (value) =>` (L881-884)

### fn `function polarToCartesian(cx, cy, radius, angleDeg)` (L954-960)
- @brief Convert polar coordinates (0 deg = 12 o'clock, clockwise positive) to SVG Cartesian coordinates.
- @param {number} cx Center X.
- @param {number} cy Center Y.
- @param {number} radius Circle radius.
- @param {number} angleDeg Angle in degrees.
- @return {{x: number, y: number}} Point coordinates.

### fn `function describeArc(cx, cy, radius, startDeg, endDeg)` (L971-976)
- @brief Build an SVG arc path string between two angles in degrees.
- @param {number} cx Center X.
- @param {number} cy Center Y.
- @param {number} radius Arc radius.
- @param {number} startDeg Start angle in degrees.
- @param {number} endDeg End angle in degrees.
- @return {string} SVG path `d` attribute.

### fn `function createSvgEl(tag, attrs, text)` (L985-999)
- @brief Create an SVG element safely with attributes in both real browsers and DOM stubs.
- @param {string} tag SVG element tag name.
- @param {object} [attrs] Map of attributes to apply.
- @param {string} [text] Optional text content.
- @return {object} Created SVG element.

### fn `function formatPower(watts)` (L1006-1015)
- @brief Format power in Watts or Kilowatts cleanly.
- @param {number|null|undefined} watts Power in Watts.
- @return {string} Formatted text or em-dash.

### fn `function formatEnergy(wh)` (L1022-1031)
- @brief Format energy in Watt-hours or Kilowatt-hours cleanly.
- @param {number|null|undefined} wh Energy in Wh.
- @return {string} Formatted text or em-dash.

### fn `function parsePeakHoldSeconds(application)` (L1039-1054)
- @brief Parse configured sliding peak-hold window duration in seconds from `/api/status` application object (REQ-155).
- @param {object|null|undefined} application Application object from `/api/status`.
- @return {number} Positive integer window duration in seconds (default `600`).
- @satisfies REQ-124 REQ-155

### fn `function formatPeakWindowLabel(seconds)` (L1062-1077)
- @brief Format a peak-hold lookback duration concisely for dashboard labels (REQ-124, REQ-155).
- @param {number} seconds Positive window duration in seconds.
- @return {string} Compact label such as `"10m"`, `"45s"`, `"1m 30s"`, or `"1h"`.
- @satisfies REQ-124 REQ-155

### fn `function prunePeakSamples(samples, nowEpoch, windowSeconds, resetEpoch)` (L1088-1101)
- @brief Retain only peak-hold samples inside the active sliding window and at/after any reset watermark (REQ-124).
- @param {Array<{epoch: number, watts: number}>} samples Existing tracked samples.
- @param {number} nowEpoch Current server epoch seconds.
- @param {number} windowSeconds Sliding lookback window in seconds.
- @param {number|null|undefined} resetEpoch Optional client-side Reset Peak epoch watermark.
- @return {Array<{epoch: number, watts: number}>} Pruned sample list.
- @satisfies REQ-124

### fn `function updatePeakHold(watts, nowEpoch, windowSeconds, backendPeak)` (L1112-1154)
- @brief Update sliding-window peak-hold state using server epoch time and backend `peak_power` (REQ-124, REQ-155).
- @param {number|null|undefined} watts Live combined active power in Watts.
- @param {number} nowEpoch Current server epoch seconds.
- @param {number} windowSeconds Effective sliding lookback window in seconds.
- @param {object|null|undefined} backendPeak Optional `application.peak_power` object from `/api/status`.
- @return {number} Effective peak power in Watts within the window (`0` when empty/unavailable).
- @satisfies REQ-124 REQ-155

### fn `function syncPeakWindowLabels(windowSeconds)` (L1161-1172)
- @brief Synchronize gauge subtitle, Reset Peak tooltip, and Peak Hold KPI label with the configured window (REQ-124, REQ-155).
- @param {number} windowSeconds Effective sliding lookback window in seconds.
- @satisfies REQ-124 REQ-155

### fn `function renderPowerGauge(watts, thresholdWatts, alerting)` (L1181-1421)
- @brief Render the precision SVG 270-degree analog pressure-gauge power dial (REQ-124).
- @param {number|null} watts Combined active power in Watts.
- @param {number} thresholdWatts Alert threshold in Watts.
- @param {object|null} alerting Current alerting snapshot.
- @satisfies REQ-124

### fn `function computeZoomWindow(from, to, factor, anchorRatio, minSpan)` (L1433-1443)
- @brief Compute a zoomed `[from, to]` epoch window anchored at `anchorRatio` (REQ-127).
- @param {number} from Current start epoch seconds.
- @param {number} to Current end epoch seconds.
- @param {number} factor Zoom scale (`< 1` zooms in, `> 1` zooms out).
- @param {number} [anchorRatio] Anchor position in `[0, 1]` (default `0.5`).
- @param {number} [minSpan] Minimum allowed window width in seconds (default `60`).
- @return {{from: number, to: number}} Clamped zoomed bounds.
- @satisfies REQ-127

### fn `function resolveEnergyBucket(spanSeconds)` (L1454-1466)
- @brief Resolve the fixed Energy (Wh) bucket parameter for a history window span (REQ-126, REQ-144).
- @details Maps `<= 6h` (`21600s`) to `"60"` (1 min), `> 6h..7d` (`<= 604800s`) to `"3600"` (1 hour),
`> 7d..90d` (`<= 7776000s`) to `"86400"` (1 day), and `> 90d` to `"month"` (1 UTC calendar month).
Complexity: O(1). Side effects: none.
- @param {number} spanSeconds Active chart window span in seconds.
- @return {string} Fixed `/api/history` `bucket` query value (`"60"`, `"3600"`, `"86400"`, or `"month"`).
- @satisfies REQ-126 REQ-144

### fn `function formatAxisTime(epoch, spanSeconds, bucketUnit)` (L1475-1488)
- @brief Format an epoch timestamp for X-axis labels adapted to the window span and bucket unit.
- @param {number} epoch UTC epoch seconds.
- @param {number} spanSeconds Total chart span in seconds.
- @param {string} [bucketUnit] Optional bucket unit (`"month"` or `"seconds"`).
- @return {string} Compact label.

### fn `const pad = (v) => String(v).padStart(2, "0")` (L1477-1480)

### fn `function deviceDisplayName(dev)` (L1498-1504)
- @brief Resolve the display name for a meter device, preferring its configured label over raw ID (REQ-096, REQ-132).
- @details Returns the trimmed `dev.label` when present and non-empty; otherwise falls back to `dev.id`.
Complexity: O(1). Side effects: none.
- @param {object|null|undefined} dev Device object carrying `id` and optional `label`.
- @return {string} Human-readable device display name.
- @satisfies REQ-096 REQ-132

### fn `function computeChartModel(historyData, options)` (L1518-1767)
- @brief Compute the stacked bar chart geometry and Y-axis scaling for Energy or Power (REQ-115, REQ-125, REQ-126, REQ-132, REQ-133).
- @details Resolves each meter display name by preferring live `deviceLabels` from `/api/status`
when the meter ID is present (clearing stale `/api/history` labels if explicitly removed),
falling back to `/api/history` `dev.label` only for meters absent from `deviceLabels`,
and finally falling back to `dev.id`. Supports `compact` mobile portrait viewBox geometry
and anchors edge X-axis ticks cleanly so labels never clip. Complexity: O(devices * buckets).
- @param {object|null} historyData JSON payload returned by `GET /api/history`.
- @param {object} options `{ metric, scale, hiddenDevices, thresholdWatts, theme, live, liveDevicePower, deviceLabels, compact }`.
- @return {object} Pure chart layout model for SVG rendering and unit testing.
- @satisfies REQ-115 REQ-121 REQ-125 REQ-126 REQ-132 REQ-133

### fn `const mapValueToHeight = (val) =>` (L1641-1649)

### fn `function formatBucketDuration(seconds, bucketUnit)` (L1775-1789)
- @brief Format a bucket duration into a concise label.
- @param {number} seconds Duration in seconds.
- @param {string} [bucketUnit] Optional bucket unit (`"month"` or `"seconds"`).
- @return {string} Label such as `1m`, `15m`, `1h`, `1d`, or `1M`.

### fn `function epochToLocalInput(epoch)` (L1796-1800)
- @brief Format an epoch timestamp into an HTML `datetime-local` input string (`YYYY-MM-DDTHH:MM`).
- @param {number} epoch UTC epoch seconds.
- @return {string} Local datetime input string.

### fn `const pad = (v) => String(v).padStart(2, "0")` (L1798-1807)

### fn `function renderHistoryDetail(bar, model)` (L1807-1841)
- @brief Render the detail inspector line for a selected or hovered chart bucket (REQ-127).
- @param {object} bar Rendered bar object from `computeChartModel`.
- @param {object} model Chart model.

### fn `function renderHistoryTotals(model)` (L1851-1892)
- @brief Render the visible-window energy totals box with color-matched per-sensor breakdown and combined sum (REQ-128, REQ-133).
- @details Displayed between `#history-detail` and `#history-legend` in both Power (`W`) and Energy (`Wh`) modes.
Hides and clears `#history-totals` when no history model is available. Complexity: O(devices).
Side effects: mutates `#history-totals` DOM subtree and `hidden` state.
- @param {object|null} model Chart model produced by `computeChartModel`, or `null` when no history data is loaded.
- @satisfies REQ-128 REQ-133

### fn `function renderHistoryLegend(model)` (L1899-1938)
- @brief Render the interactive clickable per-meter legend below the chart with latest readings (REQ-126, REQ-132).
- @param {object} model Chart model produced by `computeChartModel`.
- @satisfies REQ-126 REQ-132

### fn `function renderHistoryChart()` (L1945-2210)
- @brief Render the stacked vertical bar chart SVG with brush drag zoom, wheel zoom, and bar inspection (REQ-125, REQ-126, REQ-127).
- @return {object|null} Computed chart model.
- @satisfies REQ-125 REQ-126 REQ-127

### fn `const clientToSvgX = (clientX) =>` (L2118-2127)

### fn `const clampPlotX = (svgX) => Math.max(model.padLeft, Math.min(model.padLeft + model.plotW, svgX))` (L2128-2135)

### fn `const beginDrag = (clientX) =>` (L2130-2135)

### fn `const moveDrag = (clientX) =>` (L2136-2145)

### fn `const endDrag = (clientX) =>` (L2146-2163)

### fn `function activeHistorySpanSeconds()` (L2216-2224)
- @brief Compute the active history window span in seconds from `appState.history`.
- @return {number} Active window span in seconds (`>= MIN_ZOOM_SPAN_SECONDS`).

### fn `function syncHistoryControls()` (L2230-2264)
- @brief Sync history control inputs, preset visibility, bucket lock, and active states with `appState.history` (REQ-125, REQ-126, REQ-144).
- @satisfies REQ-125 REQ-126 REQ-144

### fn `function setHistoryWindow(from, to, live)` (L2272-2282)
- @brief Update the active history window and fetch higher-resolution buckets from `./api/history` (REQ-125, REQ-127).
- @param {number} from Start epoch seconds.
- @param {number} to End epoch seconds.
- @param {boolean} live Whether window tracks live time.

### fn `async function fetchHistory()` (L2289-2332)
- @brief Fetch bucketed historical consumption from `./api/history` with same-origin credentials (REQ-115, REQ-125, REQ-144).
- @return {Promise<object|null>} Parsed history document or `null` on failure.
- @satisfies REQ-115 REQ-125 REQ-144

### fn `function showAuthBanner(statusCode)` (L2339-2347)
- @brief Display the reverse-proxy re-authentication and mTLS client-certificate prompt on HTTP 401/403 (REQ-120).
- @param {number} statusCode HTTP status code (`401` or `403`).
- @satisfies REQ-120

### fn `function hideAuthBanner()` (L2352-2356)
- @brief Hide the reverse-proxy re-authentication banner once authenticated polls succeed.

### fn `function urlBase64ToUint8Array(base64Url)` (L2363-2372)
- @brief Convert a base64url VAPID public key string into a `Uint8Array` for `pushManager.subscribe`.
- @param {string} base64Url Base64url-encoded public key.
- @return {Uint8Array} Raw 65-byte key buffer.

### fn `function updatePushUi(feedback, isError)` (L2380-2417)
- @brief Update the Web Push control buttons, inline iOS install guidance, and status summary text (REQ-110, REQ-122, REQ-123).
- @param {string} [feedback] Optional transient status message.
- @param {boolean} [isError] When `true`, styles feedback as an error.
- @satisfies REQ-110 REQ-122 REQ-123

### fn `async function prefetchVapidPublicKey()` (L2429-2455)
- @brief Prefetch and cache the server VAPID public key from `./api/push/vapid-public-key` (REQ-117, REQ-120, REQ-123).
- @details Preloads the base64url VAPID public key into `appState.vapidPublicKey` during startup
so `toggleWebPushSubscription()` can invoke `pushManager.subscribe()` immediately after
`Notification.requestPermission()` without losing iOS Safari transient user activation.
Handles reverse-proxy `401`/`403` cleanly via `showAuthBanner()` and ignores transient
network or HTTP failures without disrupting startup. Complexity: O(1).
- @return {Promise<string|null>} Cached base64url public key or `null` when unavailable.
- @satisfies REQ-117 REQ-120 REQ-123

### fn `async function initServiceWorkerAndPush()` (L2467-2522)
- @brief Register the relative-scope Service Worker with `updateViaCache: "none"`, check updates, guard controller reloads, inspect existing subscription, and prefetch the VAPID key (REQ-117, REQ-120, REQ-123).
- @details Registers `./sw.js` bypassing HTTP script cache, triggers a best-effort
`registration.update()`, binds a one-shot `controllerchange` listener that reloads once
when an already-controlled page transitions to a newly activated Service Worker, awaits
`navigator.serviceWorker.ready`, and prefetches the VAPID public key.
Complexity: O(1). Side effects: registers Service Worker and event listener, mutates `appState`.
- @return {Promise<void>} Resolves once SW state and VAPID prefetch complete.
- @satisfies REQ-117 REQ-120 REQ-123

### fn `async function toggleWebPushSubscription()` (L2533-2623)
- @brief Subscribe or unsubscribe this browser/iOS PWA from background Web Push alerts (REQ-117, REQ-120, REQ-123).
- @details Preserves iOS Safari transient user activation by calling `Notification.requestPermission()`
and immediately invoking `pushManager.subscribe()` with the prefetched `appState.vapidPublicKey`
(falling back to an on-demand `./api/push/vapid-public-key` fetch only when uncached)
before posting the resulting subscription to `./api/push/subscribe`. Complexity: O(1).
- @return {Promise<void>} Resolves when subscription state is synchronized with the server.
- @satisfies REQ-117 REQ-120 REQ-123

### fn `function testNotificationFeedback(report)` (L2635-2664)
- @brief Build the status feedback of one test notification dispatch report (REQ-154).
- @details Renders one Web Push clause (`sent`, `subscription_count`, `error`) and one Pushover
clause (`pushover.configured`, `pushover.sent`, `pushover.error`). The feedback is an error
when a registered subscriber or the configured Pushover account could not be reached, or when
nothing at all can be delivered. Complexity: O(1). Side effects: none.
- @param {object} report JSON response of `POST ./api/push/test`.
- @return {{text: string, isError: boolean}} Feedback for `updatePushUi`.
- @satisfies REQ-154

### fn `async function sendTestNotification()` (L2675-2695)
- @brief Trigger the server-side test notification broadcast to every subscriber and to the Pushover account via `POST ./api/push/test` (REQ-117, REQ-152).
- @details Posts an empty JSON object: the server targets every registered subscriber and the
configured Pushover account, never this device alone (REQ-152). Reverse-proxy `401`/`403`
responses surface the re-authentication banner (REQ-120). Complexity: O(1). Side effects: one
same-origin `fetch` and one `#push-status-text` update through `updatePushUi`.
- @return {Promise<void>} Resolves once the server dispatch report returns.
- @satisfies REQ-117 REQ-120 REQ-152 REQ-154

### fn `function maybeNotifyForeground(alerting)` (L2702-2760)
- @brief Emit a deduplicated foreground browser notification on alert edge transitions when no push subscription is active.
- @param {object|null} alerting Current alerting snapshot.
- @satisfies REQ-102 REQ-158 REQ-159 REQ-160

### fn `function setConnection(text, online)` (L2767-2773)
- @brief Update the top-level connection status badge.
- @param {string} text Status description.
- @param {boolean} online True when the latest poll succeeded.

### fn `function formatBytes(bytes)` (L2780-2789)
- @brief Format a byte count into binary units.
- @param {number} bytes Byte count to format.
- @return {string} Human-readable size text.

### fn `function formatUptime(seconds)` (L2796-2803)
- @brief Format an elapsed second count as H:MM:SS.
- @param {number} seconds Duration in seconds.
- @return {string} Formatted duration string.

### fn `const pad = (value) => String(value).padStart(2, "0")` (L2801-2809)

### fn `function renderApplication(application)` (L2809-2833)
- @brief Render the application metadata and redacted effective configuration.
- @param {object} application Application record from `./api/status`.

### fn `function renderMeters(view)` (L2845-2919)
- @brief Render only cached measurements; null is unavailable and zero is a reading (REQ-096, REQ-097).
- @details Displays configured meter label as card title with raw device ID as subtitle,
falling back to device ID when unlabeled, updates `appState.latestMeters`
for live chart legend values, and reports whether any meter label changed since
the previous poll. Complexity: O(devices). Side effects: updates `appState.latestMeters` and DOM.
- @param {object|null} view REST snapshot containing devices, totals and unit labels.
- @return {boolean} `true` when the device-to-label mapping changed compared to the previous poll.
- @satisfies REQ-096 REQ-097 REQ-132

### fn `function renderGaugeMeters(view)` (L2930-3012)
- @brief Render compact per-sensor live detail tiles beneath the Dashboard gauge KPI boxes with History color parity (REQ-128, REQ-145).
- @details Displays one `.gauge-meter` tile per configured meter with theme-synchronized left accent border and swatch,
configured meter label (falling back to raw ID), live Active power, positive load share percentage, and
available Voltage/Current or error diagnostic text. Hides `#gauge-meters` when no meters are present.
Complexity: O(devices). Side effects: mutates `#gauge-meters` DOM subtree and `hidden` state.
- @param {object|null|undefined} view REST `application.meters` snapshot containing `devices` and `totals`.
- @satisfies REQ-128 REQ-145

### fn `function alertStateLabel(state)` (L3019-3030)
- @brief Map one alerting FSM state token to a human-readable badge label.
- @param {string} state Canonical state (`normal`, `arming`, `armed`, `disarming`).
- @return {string} Display label.

### fn `function prolongedStateLabel(state)` (L3037-3052)
- @brief Map one prolonged-tolerance FSM state token to a human-readable label (REQ-110, REQ-157).
- @param {string} state Canonical prolonged state.
- @return {string} Display label.

### fn `function renderAlerting(alerting)` (L3059-3209)
- @brief Render configured alerting settings, live state, hysteresis progress, Pushover, RS-485 physical alarm, and redacted Web Push status (REQ-110).
- @param {object|null|undefined} alerting REST snapshot from `application.alerting`.
- @satisfies REQ-110

### fn `function renderThreads(threads)` (L3215-3243)
- @brief Render the service thread registry table.
- @param {Array<object>} threads Slot status records from `./api/status`.

### fn `function renderSystem(system)` (L3249-3268)
- @brief Render CPU, load average, and memory utilization gauges.
- @param {object|null} system System metrics snapshot from `./api/status`.

### fn `function renderClock(epoch)` (L3274-3287)
- @brief Render the local and UTC clock header.
- @param {number} epoch Epoch seconds from REST or 0 for local wall clock.

### fn `const pad = (value) => String(value).padStart(2, "0")` (L3279-3294)

### fn `async function fetchStatus()` (L3294-3309)
- @brief Fetch the cached status JSON document from `./api/status` with same-origin credentials (REQ-069, REQ-077, REQ-120).
- @return {Promise<object>} Parsed status document.
- @satisfies REQ-069 REQ-077 REQ-120

### fn `function resolveLivePowerWatts(application)` (L3316-3330)
- @brief Extract live combined active power in Watts from status payload.
- @param {object} application Application object from `/api/status`.
- @return {number|null} Active power in Watts or `null`.

### fn `async function poll()` (L3336-3390)
- @brief Execute one status poll cycle and refresh all dashboard panels (REQ-077).
- @satisfies REQ-077

### fn `function setActiveTab(tab)` (L3396-3407)
- @brief Switch active mobile bottom tab (`dashboard`, `history`, `meters`, `system`).
- @param {string} tab Target tab identifier.

### fn `function bindControls()` (L3412-3765)
- @brief Wire all interactive UI event listeners cleanly (idempotent on startup).

### fn `const on = (el, eventName, handler) =>` (L3413-3417)

### fn `const focusThemeButton = (setting) =>` (L3427-3434)

### fn `const handleThemeKeydown = (event) =>` (L3436-3452)

### fn `const readSwitchRect = () =>` (L3471-3487)

### fn `const resetThemeDrag = (pointerId) =>` (L3473-3487)

### fn `const refreshProfile = () =>` (L3759-3762)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`STATUS_URL`|const||26||
|`HISTORY_URL`|const||27||
|`PUSH_VAPID_URL`|const||28||
|`PUSH_SUBSCRIBE_URL`|const||29||
|`PUSH_UNSUBSCRIBE_URL`|const||30||
|`PUSH_TEST_URL`|const||31||
|`SW_URL`|const||32||
|`POLL_INTERVAL_MS`|const||34||
|`CLOCK_INTERVAL_MS`|const||35||
|`HISTORY_REFRESH_MS`|const||36||
|`MIN_ZOOM_SPAN_SECONDS`|const||37||
|`MAX_ZOOM_SPAN_SECONDS`|const||38||
|`ENERGY_MIN_PRESET_SECONDS`|const||39||
|`ENERGY_MINUTE_MAX_SPAN_SECONDS`|const||40||
|`ENERGY_HOUR_MAX_SPAN_SECONDS`|const||41||
|`ENERGY_DAY_MAX_SPAN_SECONDS`|const||42||
|`DEFAULT_THRESHOLD_WATTS`|const||43||
|`DEFAULT_PEAK_HOLD_SECONDS`|const||44||
|`WARNING_MARGIN_RATIO`|const||45||
|`GAUGE_START_DEG`|const||46||
|`GAUGE_END_DEG`|const||47||
|`GAUGE_SPAN_DEG`|const||48||
|`SVG_NS`|const||49||
|`IOS_DISMISS_STORAGE_KEY`|const||50||
|`THEME_FALLBACK_STORAGE_KEY`|const||51||
|`THEME_SETTING_STORAGE_KEY`|const||59||
|`THEME_SETTING_ORDER`|const||60||
|`THEME_SLIDER_DRAG_THRESHOLD_PX`|const||61||
|`THEME_PALETTES`|const||68||
|`getThemePalette`|fn||284-287|function getThemePalette(theme)|
|`getSeriesColor`|fn||299-303|function getSeriesColor(index, theme)|
|`detectThemePreference`|fn||316-362|function detectThemePreference(env)|
|`queryMedia`|fn||325-336|const queryMedia = (query) => (hasEnvMatchMedia ? source....|
|`normalizeThemeSetting`|fn||372-374|function normalizeThemeSetting(setting)|
|`resolveThemeStorage`|fn||386-395|function resolveThemeStorage(env)|
|`readThemeSetting`|fn||406-416|function readThemeSetting(env)|
|`persistThemeSetting`|fn||428-439|function persistThemeSetting(setting, env)|
|`resolveThemePreference`|fn||453-472|function resolveThemePreference(setting, env)|
|`themeSettingButtons`|fn||482-488|function themeSettingButtons()|
|`themeSettingForPointerX`|fn||500-518|function themeSettingForPointerX(clientX, rect)|
|`nextThemeSettingForKey`|fn||530-545|function nextThemeSettingForKey(currentSetting, key)|
|`syncThemeSettingUI`|fn||555-564|function syncThemeSettingUI(setting)|
|`applyTheme`|fn||581-625|function applyTheme(theme, mode, options)|
|`setThemeSetting`|fn||638-644|function setThemeSetting(setting, env)|
|`initTheme`|fn||657-690|function initTheme()|
|`handleChange`|fn||662-670|const handleChange = () =>|
|`bindMediaListener`|fn||671-685|const bindMediaListener = (query) =>|
|`detectDeviceProfile`|fn||698-774|function detectDeviceProfile(env)|
|`safeQueryMatches`|fn||709-719|const safeQueryMatches = (query) =>|
|`syncIosInstallGuidance`|fn||784-792|function syncIosInstallGuidance(profile)|
|`isCompactHistoryProfile`|fn||802-805|function isCompactHistoryProfile(profile)|
|`applyDeviceProfile`|fn||812-838|function applyDeviceProfile(profile)|
|`computeGaugeMaxScale`|fn||845-859|function computeGaugeMaxScale(thresholdWatts)|
|`computeGaugeModel`|fn||869-944|function computeGaugeModel(watts, thresholdWatts, options)|
|`valueToAngle`|fn||881-884|const valueToAngle = (value) =>|
|`polarToCartesian`|fn||954-960|function polarToCartesian(cx, cy, radius, angleDeg)|
|`describeArc`|fn||971-976|function describeArc(cx, cy, radius, startDeg, endDeg)|
|`createSvgEl`|fn||985-999|function createSvgEl(tag, attrs, text)|
|`formatPower`|fn||1006-1015|function formatPower(watts)|
|`formatEnergy`|fn||1022-1031|function formatEnergy(wh)|
|`parsePeakHoldSeconds`|fn||1039-1054|function parsePeakHoldSeconds(application)|
|`formatPeakWindowLabel`|fn||1062-1077|function formatPeakWindowLabel(seconds)|
|`prunePeakSamples`|fn||1088-1101|function prunePeakSamples(samples, nowEpoch, windowSecond...|
|`updatePeakHold`|fn||1112-1154|function updatePeakHold(watts, nowEpoch, windowSeconds, b...|
|`syncPeakWindowLabels`|fn||1161-1172|function syncPeakWindowLabels(windowSeconds)|
|`renderPowerGauge`|fn||1181-1421|function renderPowerGauge(watts, thresholdWatts, alerting)|
|`computeZoomWindow`|fn||1433-1443|function computeZoomWindow(from, to, factor, anchorRatio,...|
|`resolveEnergyBucket`|fn||1454-1466|function resolveEnergyBucket(spanSeconds)|
|`formatAxisTime`|fn||1475-1488|function formatAxisTime(epoch, spanSeconds, bucketUnit)|
|`pad`|fn||1477-1480|const pad = (v) => String(v).padStart(2, "0")|
|`deviceDisplayName`|fn||1498-1504|function deviceDisplayName(dev)|
|`computeChartModel`|fn||1518-1767|function computeChartModel(historyData, options)|
|`mapValueToHeight`|fn||1641-1649|const mapValueToHeight = (val) =>|
|`formatBucketDuration`|fn||1775-1789|function formatBucketDuration(seconds, bucketUnit)|
|`epochToLocalInput`|fn||1796-1800|function epochToLocalInput(epoch)|
|`pad`|fn||1798-1807|const pad = (v) => String(v).padStart(2, "0")|
|`renderHistoryDetail`|fn||1807-1841|function renderHistoryDetail(bar, model)|
|`renderHistoryTotals`|fn||1851-1892|function renderHistoryTotals(model)|
|`renderHistoryLegend`|fn||1899-1938|function renderHistoryLegend(model)|
|`renderHistoryChart`|fn||1945-2210|function renderHistoryChart()|
|`clientToSvgX`|fn||2118-2127|const clientToSvgX = (clientX) =>|
|`clampPlotX`|fn||2128-2135|const clampPlotX = (svgX) => Math.max(model.padLeft, Math...|
|`beginDrag`|fn||2130-2135|const beginDrag = (clientX) =>|
|`moveDrag`|fn||2136-2145|const moveDrag = (clientX) =>|
|`endDrag`|fn||2146-2163|const endDrag = (clientX) =>|
|`activeHistorySpanSeconds`|fn||2216-2224|function activeHistorySpanSeconds()|
|`syncHistoryControls`|fn||2230-2264|function syncHistoryControls()|
|`setHistoryWindow`|fn||2272-2282|function setHistoryWindow(from, to, live)|
|`fetchHistory`|fn||2289-2332|async function fetchHistory()|
|`showAuthBanner`|fn||2339-2347|function showAuthBanner(statusCode)|
|`hideAuthBanner`|fn||2352-2356|function hideAuthBanner()|
|`urlBase64ToUint8Array`|fn||2363-2372|function urlBase64ToUint8Array(base64Url)|
|`updatePushUi`|fn||2380-2417|function updatePushUi(feedback, isError)|
|`prefetchVapidPublicKey`|fn||2429-2455|async function prefetchVapidPublicKey()|
|`initServiceWorkerAndPush`|fn||2467-2522|async function initServiceWorkerAndPush()|
|`toggleWebPushSubscription`|fn||2533-2623|async function toggleWebPushSubscription()|
|`testNotificationFeedback`|fn||2635-2664|function testNotificationFeedback(report)|
|`sendTestNotification`|fn||2675-2695|async function sendTestNotification()|
|`maybeNotifyForeground`|fn||2702-2760|function maybeNotifyForeground(alerting)|
|`setConnection`|fn||2767-2773|function setConnection(text, online)|
|`formatBytes`|fn||2780-2789|function formatBytes(bytes)|
|`formatUptime`|fn||2796-2803|function formatUptime(seconds)|
|`pad`|fn||2801-2809|const pad = (value) => String(value).padStart(2, "0")|
|`renderApplication`|fn||2809-2833|function renderApplication(application)|
|`renderMeters`|fn||2845-2919|function renderMeters(view)|
|`renderGaugeMeters`|fn||2930-3012|function renderGaugeMeters(view)|
|`alertStateLabel`|fn||3019-3030|function alertStateLabel(state)|
|`prolongedStateLabel`|fn||3037-3052|function prolongedStateLabel(state)|
|`renderAlerting`|fn||3059-3209|function renderAlerting(alerting)|
|`renderThreads`|fn||3215-3243|function renderThreads(threads)|
|`renderSystem`|fn||3249-3268|function renderSystem(system)|
|`renderClock`|fn||3274-3287|function renderClock(epoch)|
|`pad`|fn||3279-3294|const pad = (value) => String(value).padStart(2, "0")|
|`fetchStatus`|fn||3294-3309|async function fetchStatus()|
|`resolveLivePowerWatts`|fn||3316-3330|function resolveLivePowerWatts(application)|
|`poll`|fn||3336-3390|async function poll()|
|`setActiveTab`|fn||3396-3407|function setActiveTab(tab)|
|`bindControls`|fn||3412-3765|function bindControls()|
|`on`|fn||3413-3417|const on = (el, eventName, handler) =>|
|`focusThemeButton`|fn||3427-3434|const focusThemeButton = (setting) =>|
|`handleThemeKeydown`|fn||3436-3452|const handleThemeKeydown = (event) =>|
|`readSwitchRect`|fn||3471-3487|const readSwitchRect = () =>|
|`resetThemeDrag`|fn||3473-3487|const resetThemeDrag = (pointerId) =>|
|`refreshProfile`|fn||3759-3762|const refreshProfile = () =>|


---

# sw.js | JavaScript | 311L | 6 symbols | 0 imports | 13 comments
> Path: `src/eastronsdmmonitor/service/web/sw.js`
- @brief Progressive Web App Service Worker for Eastron SDM Monitor (REQ-123).
- @details Precaches relative app-shell assets for reliable reverse-proxy subpath
deployment, always bypasses cache for `/api/*` endpoints, renders OS
Web Push notifications with app badges for iOS/desktop/Android,
focuses or opens the PWA window on click, and re-subscribes on
browser push subscription rotation. Complexity: O(assets) on install,
O(1) per fetch or push event.
- @satisfies DES-119 REQ-069 REQ-123

## Definitions

- const `const CACHE_NAME = "eastronsdmmonitor-shell-v9";` (L15)
- const `const SHELL_ASSETS = [` (L16)
### fn `function isImmutableIconAsset(pathname)` (L37-43)
- @brief Identify immutable icon assets eligible for cache-first routing (REQ-076, REQ-123).
- @details Matches `/favicon.ico`, `/apple-touch-icon*.png`, and `/icons/*` at root or any
reverse-proxy subpath so HTML, CSS, JavaScript, and manifest assets stay network-first.
Complexity: O(1). Side effects: none.
- @param {string} pathname URL pathname to inspect.
- @return {boolean} True when the pathname targets an immutable icon asset.
- @satisfies REQ-076 REQ-123

### fn `function cacheIfOk(cacheKey, response)` (L55-64)
- @brief Persist a successful response clone into the active shell cache best-effort (REQ-123).
- @details Clones `response` synchronously before returning the original response to the client,
writing the clone into `CACHE_NAME` and ignoring storage failures.
Complexity: O(1). Side effects: updates CacheStorage.
- @param {object|string} cacheKey Request or relative URL cache key.
- @param {object} response Fetch Response object cached when `response.ok`.
- @return {Promise<void>} Resolves once caching finishes or is skipped.
- @satisfies REQ-123

### fn `function precacheShellAssets(cache)` (L75-83)
- @brief Precache app-shell assets using fresh network fetches (`cache: "no-cache"`) (REQ-123).
- @details Fetches each entry in `SHELL_ASSETS` bypassing stale HTTP/proxy caches and writes OK
responses into `cache`, tolerating individual asset failures during installation.
Complexity: O(assets). Side effects: populates CacheStorage.
- @param {object} cache Opened CacheStorage bucket.
- @return {Promise<void>} Resolves once all precache attempts settle.
- @satisfies REQ-123

### fn `async function syncAppBadge(badgeCount)` (L181-194)
- @brief Update the OS home-screen app badge when supported (iOS 16.4+ PWA, Chromium).
- @param {number|null|undefined} badgeCount Badge count (`0` clears the badge).
- @return {Promise<void>} Resolves once badge update completes or is ignored.

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`CACHE_NAME`|const||15||
|`SHELL_ASSETS`|const||16||
|`isImmutableIconAsset`|fn||37-43|function isImmutableIconAsset(pathname)|
|`cacheIfOk`|fn||55-64|function cacheIfOk(cacheKey, response)|
|`precacheShellAssets`|fn||75-83|function precacheShellAssets(cache)|
|`syncAppBadge`|fn||181-194|async function syncAppBadge(badgeCount)|


---

# web_app.rs | Rust | 265L | 0 symbols | 0 imports | 3 comments
> Path: `src/eastronsdmmonitor/service/web_app.rs`


---

# web_push.rs | Rust | 1586L | 70 symbols | 22 imports | 328 comments
> Path: `src/eastronsdmmonitor/service/web_push.rs`

## Imports
```
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::IpAddr;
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
```

## Definitions

- const `pub const WEBPUSH_FILE_NAME: &str = "webpush.json";` (L45)
- @brief File name of the persisted Web Push VAPID key and subscription store (DES-132).
- const `pub const WEBPUSH_TIMEOUT: Duration = Duration::from_secs(6);` (L48)
- @brief Global HTTP timeout bounding every Web Push delivery request.
- const `pub const DEFAULT_VAPID_SUBJECT: &str = "mailto:alerts@eastronsdmmonitor.app";` (L51)
- @brief Default VAPID `sub` claim used when no reverse-proxy host has been observed.
- const `pub const WEBPUSH_TTL_SECONDS: u32 = 86_400;` (L54)
- @brief Default push message TTL in seconds (`24` hours).
- const `const VAPID_EXPIRY_SECONDS: i64 = 43_200;` `priv` (L57)
- @brief VAPID JWT validity window in seconds (`12` hours, within RFC 8292 24h cap).
- const `const MAX_ENDPOINT_LEN: usize = 2048;` `priv` (L60)
- @brief Maximum accepted subscription endpoint URL length in bytes.
- const `const MAX_VAPID_KEY_FILE_BYTES: u64 = 4096;` `priv` (L63)
- @brief Maximum accepted size of a P-256 PKCS#8 private key file.
- const `const MAX_SUBSCRIPTIONS: usize = 64;` `priv` (L66)
- @brief Maximum stored subscriptions retained simultaneously.
- const `const P256_UNCOMPRESSED_LEN: usize = 65;` `priv` (L69)
- @brief Expected length in bytes of an uncompressed NIST P-256 public key (`0x04 || X || Y`).
- const `const AUTH_SECRET_LEN: usize = 16;` `priv` (L72)
- @brief Expected length in bytes of an RFC 8291 client authentication secret.
- const `const AES128GCM_MIN_RECORD_SIZE: u32 = 4096;` `priv` (L75)
- @brief Default `aes128gcm` record size parameter (`rs`) written into the RFC 8188 header.
### struct `struct FixedHkdfLen(usize)` `priv` (L78-85)
- @brief HKDF output-length adapter implementing `ring::hkdf::KeyType`.
- @brief Requested output length in bytes.
- fn `fn len(&self) -> usize` `priv` (L82-84)
  - @brief Requested output length in bytes.

### impl `impl hkdf::KeyType for FixedHkdfLen` `priv` (L80-85)
- @brief Requested output length in bytes.

### struct `pub struct PushSubscription` `#[derive(Debug, Clone, PartialEq, Eq)]` (L89-100)
- @brief Push service HTTPS endpoint URL.
- @brief Base64url-encoded 65-byte uncompressed P-256 client public key.

### struct `pub struct WebPushPayload` `#[derive(Debug, Clone, PartialEq, Eq)]` (L104-117)
- @brief Notification title displayed by the OS.
- @brief Notification body text.

### impl `impl WebPushPayload` `priv` (L119-135)
- @brief Serialize the payload into compact UTF-8 JSON bytes for RFC 8291 encryption.
- @return Compact JSON string.
- fn `pub fn to_json_string(&self) -> String` (L123-134)

### struct `pub struct WebPushHttpRequest` `#[derive(Debug, Clone, PartialEq, Eq)]` (L139-150)
- @brief Destination push service endpoint URL.
- @brief `Authorization` header value (`vapid t=<jwt>, k=<pub>`).

### enum `pub enum WebPushSendOutcome` `#[derive(Debug, Clone, PartialEq, Eq)]` (L154-161)
- @brief Push service accepted the message (`HTTP 2xx`).
- @brief Subscription expired or unknown (`HTTP 404` or `HTTP 410`) and MUST be pruned (REQ-118).

### trait `pub trait WebPushSender: Send + Sync` (L166-171)
- @brief Deliver one encrypted Web Push request.
- @param request Encrypted request and VAPID headers.
- @return Delivery outcome classifying acceptance, `404`/`410` expiry, or error.

### fn `fn send(&self, request: &WebPushHttpRequest) -> WebPushSendOutcome` `priv` (L170-175)
- @brief Deliver one encrypted Web Push request.
- @brief Blocking HTTPS Web Push sender backed by `ureq`.
- @param request Encrypted request and VAPID headers.
- @return Delivery outcome classifying acceptance, `404`/`410` expiry, or error.

### struct `pub struct HttpWebPushSender` `#[derive(Debug, Clone)]` (L175-180)
- @brief Global request timeout.
- @brief `User-Agent` header value.

### impl `impl HttpWebPushSender` `priv` (L182-192)
- @brief Build the production Web Push HTTPS sender with `WEBPUSH_TIMEOUT`.
- @return Configured sender.
- fn `pub fn new() -> Self` (L186-191)

### impl `impl Default for HttpWebPushSender` `priv` (L194-199)
- @brief Build the default production Web Push sender.
- fn `fn default() -> Self` `priv` (L196-198)
  - @brief Build the default production Web Push sender.

### impl `impl WebPushSender for HttpWebPushSender` `priv` (L201-240)
- @brief Submit one RFC 8291 `aes128gcm` message with RFC 8292 VAPID authorization.
- @details Never embeds secrets or endpoints into returned error strings.
- fn `fn send(&self, request: &WebPushHttpRequest) -> WebPushSendOutcome` `priv` (L208-239)
  - @brief Submit one RFC 8291 `aes128gcm` message with RFC 8292 VAPID authorization.
  - @details Never embeds secrets or endpoints into returned error strings.
Complexity: O(body length).
  - @param request Encrypted request payload and headers.
  - @return `Accepted`, `Gone(404|410)`, or `Failed(reason)`.
  - @satisfies DES-131 REQ-118 REQ-119

### struct `pub struct WebPushDispatchReport` `#[derive(Debug, Clone, PartialEq, Eq)]` (L244-255)
- @brief Number of subscriptions that accepted the push.
- @brief Number of expired (`404`/`410`) subscriptions pruned.

### struct `struct WebPushState` `priv` (L258-277)
- @brief Persisted and runtime state guarded inside `WebPushManager`.
- @brief Path of `webpush.json` (or `None` for ephemeral in-memory fallback).
- @brief Whether non-HTTPS / loopback endpoints are permitted (test-only hook).

### struct `pub struct WebPushManager` (L280-287)
- @brief Thread-safe Web Push key, subscription, and delivery coordinator (DES-131, DES-132).
- @brief Synchronized VAPID keypair, subscription list, and redacted telemetry.
- @brief Explicit contact taking precedence over the stored fallback.

### impl `impl fmt::Debug for WebPushManager` `priv` (L289-300)
- @brief Format a redacted debug representation without exposing VAPID private keys or subscriptions (REQ-119).

### fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L291-303)
- @brief Format a redacted debug representation without exposing VAPID private keys or subscriptions (REQ-119).

### impl `impl WebPushManager` `priv` (L303-903)
- @brief Resolve the canonical Web Push persistence path under a home directory (DES-132).
- @param home User home directory.
- @return `<home>/.config/eastronsdmmonitor/webpush.json`.
- fn `pub fn default_store_path(home: &Path) -> PathBuf` (L308-312)
- fn `pub fn default_for_home() -> Self` (L321-328)
- fn `pub fn new(store_path: Option<PathBuf>, sender: Arc<dyn WebPushSender>, allow_insecure_test_endpoints: bool,) -> Self` (L340-347)
- fn `pub(crate) fn from_config(home: &Path, schema: &Value) -> Result<Self, String>` (L355-371)
  - @brief Build the production manager from the validated Web Push configuration.
  - @param home User home directory for the store and optional key path.
  - @param schema Effective configuration at startup.
  - @return Initialized Web Push manager.
  - @exception String If the configured key cannot be read, validated, or saved.
  - @satisfies DES-132 REQ-119
- fn `fn initialize(store_path: Option<PathBuf>, sender: Arc<dyn WebPushSender>, allow_insecure_test_endpoints: bool, key_file: Option<&Path>, subject: Option<&str>,) -> Result<Self, String>` `priv` (L375-431)
  - @brief Load the active identity and commit any configured key replacement before serving clients.
  - @satisfies DES-131 DES-132 REQ-119
- fn `pub fn public_key_b64(&self) -> String` (L436-441)
- fn `pub fn subscription_count(&self) -> usize` (L446-451)
- fn `pub fn subscribe(&self, raw_endpoint: &str, raw_p256dh: &str, raw_auth: &str, device: &str, forwarded_host: Option<&str>,) -> Result<usize, String>` (L465-499)
  - @brief Validate and persist one browser Web Push subscription (REQ-117, DES-132).
  - @details Deduplicates by `endpoint`, bounds total count to `MAX_SUBSCRIPTIONS`,
derives the VAPID `sub` claim from `forwarded_host` when valid, and
persists `webpush.json` atomically (`0600`). Complexity: O(subscriptions).
  - @param raw_endpoint Subscription endpoint URL.
  - @param raw_p256dh Client P-256 public key (base64url or base64).
  - @param raw_auth Client 16-byte authentication secret (base64url or base64).
  - @param device Optional device descriptor label.
  - @param forwarded_host Optional `X-Forwarded-Host` / `Host` header for VAPID `sub`.
  - @return Updated active subscription count on success.
  - @exception String On invalid endpoint, key length, or persistence failure.
  - @satisfies DES-132 REQ-117
- fn `pub fn unsubscribe(&self, endpoint: &str) -> Result<(bool, usize), String>` (L508-528)
  - @brief Remove an existing push subscription matching `endpoint` (REQ-117).
  - @details Persists the updated store atomically when a removal occurs.
Complexity: O(subscriptions).
  - @param endpoint Subscription endpoint URL to remove.
  - @return `(removed, remaining_count)`.
  - @exception String On empty endpoint or persistence failure.
  - @satisfies DES-132 REQ-117
- fn `pub fn send_alert(&self, transition: AlertTransition, threshold_watts: u16, alarm_active: bool, logger: &SyslogLogger,) -> Option<WebPushDispatchReport>` (L540-571)
  - @brief Dispatch a Web Push notification for a confirmed alert transition (REQ-118, REQ-123).
  - @details Fires independently of Pushover configuration; no-op for `AlertTransition::None`.
Uses `alarm_active` to compute an aggregate `badge_count` across both alerting curves.
Complexity: O(subscriptions).
  - @param transition Confirmed `Armed` or `Disarmed` transition.
  - @param threshold_watts Configured power threshold in Watts.
  - @param alarm_active Whether either alerting curve currently has an active alarm (`Armed`/`Disarming`).
  - @param logger Logger receiving notices/warnings (never logging endpoints or keys, REQ-119).
  - @return Dispatch report, or `None` when `transition` is `AlertTransition::None`.
  - @satisfies REQ-118 REQ-119 REQ-123
- fn `pub fn send_prolonged_alert(&self, transition: ProlongedTransition, threshold_watts: u16, prolonged_minutes: u16, alarm_active: bool, logger: &SyslogLogger,) -> Option<WebPushDispatchReport>` (L585-627)
  - @brief Dispatch a Web Push notification for a confirmed prolonged-tolerance transition (REQ-118, REQ-123, REQ-158, REQ-159).
  - @details Fires independently of Pushover configuration; no-op for `ProlongedTransition::None`.
Uses `high` urgency only on expiry alarm activation and `normal` urgency on start/recovery,
and computes `badge_count` from aggregate `alarm_active` across both alerting curves.
Complexity: O(subscriptions).
  - @param transition Confirmed prolonged-tolerance transition.
  - @param threshold_watts Configured prolonged-tolerance threshold in Watts.
  - @param prolonged_minutes Configured prolonged-tolerance countdown in minutes.
  - @param alarm_active Whether either alerting curve currently has an active alarm (`Armed`/`Disarming`).
  - @param logger Logger receiving notices/warnings (never logging endpoints or keys, REQ-119).
  - @return Dispatch report, or `None` when `transition` is `ProlongedTransition::None`.
  - @satisfies REQ-118 REQ-119 REQ-123 REQ-158 REQ-159
- fn `pub fn send_update_notification(&self, from_version: &str, to_version: &str, target: &str, restart_mode: &str, logger: &SyslogLogger,) -> WebPushDispatchReport` (L642-682)
  - @brief Dispatch a post-restart auto-update Web Push notification to all active subscribers (PRJ-015, REQ-143).
  - @details Fires independently of Pushover configuration with urgency `normal`,
pruning `404`/`410` expired subscriptions via `dispatch_payload` and
logging strictly redacted diagnostics on `DebugSection::Update`, notice,
and warning without exposing endpoints or cryptographic secrets (REQ-119).
Complexity: O(subscriptions x payload size).
  - @param from_version Previous running version string before the update.
  - @param to_version Verified running version string after restart.
  - @param target Installed release target triple.
  - @param restart_mode Restart mode (`systemd` or `exec`).
  - @param logger Logger receiving debug, notice, and warning records.
  - @return Dispatch summary report.
  - @satisfies PRJ-015 REQ-119 REQ-143
- fn `pub fn send_test(&self, forwarded_host: Option<&str>) -> WebPushDispatchReport` (L690-714)
  - @brief Broadcast the test Web Push notification to every active subscriber (REQ-117, REQ-152).
  - @details No per-endpoint targeting exists: every registered subscription receives the
notification with urgency `high`. Complexity: O(subscriptions x payload size).
  - @param forwarded_host Optional proxy host refreshing the VAPID `sub` claim.
  - @return Dispatch summary report.
  - @satisfies REQ-117 REQ-118 REQ-152
- fn `pub fn dispatch_payload(&self, payload: &WebPushPayload, urgency: &'static str,) -> WebPushDispatchReport` (L724-830)
  - @brief Encrypt and dispatch `payload` to every subscription, pruning `404`/`410` entries (REQ-118, REQ-152).
  - @details Releases the state mutex before performing any blocking HTTP I/O so
`/api/status` and concurrent subscriptions never stall behind network calls.
Complexity: O(subscriptions x payload size).
  - @param payload Notification payload to encrypt and transmit.
  - @param urgency Push urgency header value (`high` or `normal`).
  - @return Summary of sent, pruned, failed, and remaining subscriptions.
  - @satisfies DES-131 REQ-118 REQ-119 REQ-152
- fn `pub fn reconcile_batch_telemetry(&self, reports: &[(&str, &WebPushDispatchReport)])` (L839-876)
  - @brief Reconcile redacted Web Push telemetry across multiple same-tick dispatches (REQ-109, REQ-118, REQ-119).
  - @details Prevents a later same-tick success from silently clearing a failure recorded by an
earlier dispatch in the same alerting evaluation tick. Aggregates delivery counts
and preserves sanitized per-event error descriptions without exposing endpoints or keys.
Complexity: O(reports.len()).
  - @param reports Slice of `(event_label, dispatch_report)` pairs executed within one tick.
  - @satisfies REQ-109 REQ-118 REQ-119
- fn `pub fn status_json(&self) -> Value` (L885-902)

### fn `pub fn format_alert_payload(transition: AlertTransition, threshold_watts: u16,) -> Option<WebPushPayload>` `#[must_use]` (L911-920)

### fn `pub fn format_alert_payload_with_alarm_state(transition: AlertTransition, threshold_watts: u16, alarm_active: bool,) -> Option<WebPushPayload>` `#[must_use]` (L931-967)

### fn `pub fn format_prolonged_payload(transition: ProlongedTransition, threshold_watts: u16, prolonged_minutes: u16,) -> Option<WebPushPayload>` `#[must_use]` (L976-987)

### fn `pub fn format_prolonged_payload_with_alarm_state(transition: ProlongedTransition, threshold_watts: u16, prolonged_minutes: u16, alarm_active: bool,) -> Option<WebPushPayload>` `#[must_use]` (L999-1066)

### fn `pub fn format_update_payload(from_version: &str, to_version: &str, target: &str, restart_mode: &str, at_epoch: i64,) -> WebPushPayload` `#[must_use]` (L1079-1096)

### fn `pub fn generate_vapid_keypair() -> Result<(String, String), String>` (L1102-1107)
- @brief Generate a fresh NIST P-256 VAPID keypair in safe Rust (DES-131).
- @return `(pkcs8_der_b64url, uncompressed_public_key_65b_b64url)`.
- @exception String On CSPRNG or keypair failure.
- @satisfies DES-131

### fn `fn load_vapid_key_file(path: &Path) -> Result<(String, String), String>` `priv` (L1111-1123)
- @brief Read and validate a configured, unencrypted P-256 PKCS#8 DER file.
- @satisfies DES-132 REQ-119

### fn `fn vapid_keypair_from_der(pkcs8: &[u8]) -> Result<(String, String), String>` `priv` (L1127-1138)
- @brief Encode a P-256 PKCS#8 private key and its verified public key for persistence.
- @satisfies DES-131 DES-132

### fn `pub fn sign_vapid_jwt(audience: &str, subject: &str, now_epoch: i64, pkcs8_b64: &str,) -> Result<String, String>` (L1150-1174)
- @brief Sign an RFC 8292 VAPID ES256 JWT token for one push endpoint audience (DES-131).
- @details Uses `ECDSA_P256_SHA256_FIXED_SIGNING` producing the exact 64-byte
IEEE P1363 `(r || s)` signature mandated by JWS ES256. Complexity: O(1).
- @param audience Origin of the push endpoint (`scheme://host[:port]`).
- @param subject VAPID contact URI (`https://...` or `mailto:...`).
- @param now_epoch Current UTC epoch seconds.
- @param pkcs8_b64 Base64url-encoded PKCS#8 VAPID private key.
- @return Compact JWS `<header>.<claims>.<signature>`.
- @exception String On key decoding or signing failure.
- @satisfies DES-131

### fn `pub fn encrypt_aes128gcm(plaintext: &[u8], ua_public: &[u8], auth_secret: &[u8],) -> Result<Vec<u8>, String>` (L1190-1264)
- @brief Encrypt a UTF-8 Web Push payload according to RFC 8291 (`aes128gcm`) and RFC 8188 (DES-131).
- @details Performs ephemeral P-256 ECDH with the client's `p256dh` public key,
derives `IKM` via HKDF-SHA256 with `auth_secret` and
`"WebPush: info\0" || ua_public || as_public`, derives the 16-byte
AES-128-GCM CEK and 12-byte nonce with a 16-byte random salt, pads
the plaintext with the RFC 8188 final-record delimiter `0x02`, seals
with AES-128-GCM, and prepends the 86-byte `aes128gcm` header
(`salt || rs || 65 || as_public`). Complexity: O(plaintext length).
- @param plaintext Unencrypted payload bytes.
- @param ua_public 65-byte uncompressed client P-256 public key (`0x04 || X || Y`).
- @param auth_secret 16-byte client authentication secret.
- @return Complete `aes128gcm` HTTP entity body.
- @exception String On invalid key lengths, ECDH failure, or AEAD failure.
- @satisfies DES-131

### fn `fn build_http_request(subscription: &PushSubscription, plaintext: &[u8], pkcs8_b64: &str, public_b64: &str, subject: &str, now_epoch: i64, urgency: &'static str,) -> Result<WebPushHttpRequest, String>` `priv` (L1276-1299)
- @brief Build a ready-to-send encrypted `WebPushHttpRequest` for one subscription.
- @param subscription Validated client subscription.
- @param plaintext UTF-8 JSON payload bytes.
- @param pkcs8_b64 Base64url PKCS#8 VAPID private key.
- @param public_b64 Base64url 65-byte VAPID public key.
- @param subject VAPID `sub` contact URI.
- @param now_epoch Current UTC epoch seconds.
- @param urgency Push urgency header value.
- @return Complete encrypted HTTP request.
- @exception String On origin parsing, key decoding, signing, or encryption failure.

### fn `pub fn validate_subscription(raw_endpoint: &str, raw_p256dh: &str, raw_auth: &str, device: &str, allow_insecure_test_endpoints: bool,) -> Result<PushSubscription, String>` (L1310-1365)
- @brief Validate and normalize a client subscription submission (REQ-117).
- @param raw_endpoint Push service URL.
- @param raw_p256dh Client P-256 public key string.
- @param raw_auth Client auth secret string.
- @param device Optional device label.
- @param allow_insecure_test_endpoints Whether loopback/HTTP endpoints are allowed for tests.
- @return Normalized `PushSubscription`.
- @exception String On any validation failure.
- @satisfies REQ-117

### fn `pub fn extract_origin(endpoint: &str) -> Result<String, String>` (L1371-1380)
- @brief Extract the `scheme://authority` origin of a push endpoint for the VAPID `aud` claim.
- @param endpoint Validated push URL.
- @return Origin string without path or query.
- @exception String When the URL lacks a scheme or host.

### fn `pub fn derive_vapid_subject(raw_host: Option<&str>) -> Option<String>` `#[must_use]` (L1386-1396)

### fn `fn extract_host_from_authority(authority: &str) -> Result<&str, String>` `priv` (L1402-1417)
- @brief Extract the bare host (without optional `:port` or IPv6 brackets) from an authority string.
- @param authority Authority slice `host[:port]` or `[ipv6][:port]`.
- @return Lowercase host slice.
- @exception String On malformed brackets or empty host.

### fn `fn is_private_or_loopback_host(host: &str) -> bool` `priv` (L1422-1452)
- @brief Report whether `host` targets loopback, link-local, or private network space.
- @param host Bare hostname or IP literal.
- @return `true` when `host` must be rejected for production Web Push endpoints.

### fn `fn decode_base64_any(input: &str) -> Result<Vec<u8>, base64::DecodeError>` `priv` (L1458-1463)
- @brief Decode base64url (padded or unpadded) or standard base64 bytes.
- @param input Encoded string.
- @return Decoded raw bytes.
- @exception base64::DecodeError When none of the base64 alphabets match.

### fn `fn load_store(path: &Path, allow_insecure_test_endpoints: bool) -> Result<WebPushState, String>` `priv` (L1470-1533)
- @brief Load persisted VAPID keys and subscriptions from `path`.
- @param path Path to `webpush.json`.
- @param allow_insecure_test_endpoints Validation flag for test mode.
- @return Loaded `WebPushState`.
- @exception String On read, parse, or key validation failure.

### fn `fn save_store(path: &Path, state: &WebPushState) -> Result<(), String>` `priv` (L1544-1586)
- @brief Atomically persist VAPID keys and subscriptions with `0600` permissions (DES-132).
- @details Creates parent directories if needed, writes a sibling temporary file
with mode `0600`, fsyncs it, and renames it atomically over `path`.
Complexity: O(store size).
- @param path Target `webpush.json` path.
- @param state State to serialize.
- @return `Ok(())` once atomically committed.
- @exception String On filesystem failure.
- @satisfies DES-132

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`WEBPUSH_FILE_NAME`|const|pub|45||
|`WEBPUSH_TIMEOUT`|const|pub|48||
|`DEFAULT_VAPID_SUBJECT`|const|pub|51||
|`WEBPUSH_TTL_SECONDS`|const|pub|54||
|`VAPID_EXPIRY_SECONDS`|const|priv|57||
|`MAX_ENDPOINT_LEN`|const|priv|60||
|`MAX_VAPID_KEY_FILE_BYTES`|const|priv|63||
|`MAX_SUBSCRIPTIONS`|const|priv|66||
|`P256_UNCOMPRESSED_LEN`|const|priv|69||
|`AUTH_SECRET_LEN`|const|priv|72||
|`AES128GCM_MIN_RECORD_SIZE`|const|priv|75||
|`FixedHkdfLen`|struct|priv|78-85|struct FixedHkdfLen(usize)|
|`FixedHkdfLen`|impl|priv|80-85|impl hkdf::KeyType for FixedHkdfLen|
|`FixedHkdfLen.len`|fn|priv|82-84|fn len(&self) -> usize|
|`PushSubscription`|struct|pub|89-100|pub struct PushSubscription|
|`WebPushPayload`|struct|pub|104-117|pub struct WebPushPayload|
|`WebPushPayload`|impl|priv|119-135|impl WebPushPayload|
|`WebPushPayload.to_json_string`|fn|pub|123-134|pub fn to_json_string(&self) -> String|
|`WebPushHttpRequest`|struct|pub|139-150|pub struct WebPushHttpRequest|
|`WebPushSendOutcome`|enum|pub|154-161|pub enum WebPushSendOutcome|
|`WebPushSender`|trait|pub|166-171|pub trait WebPushSender: Send + Sync|
|`send`|fn|priv|170-175|fn send(&self, request: &WebPushHttpRequest) -> WebPushSe...|
|`HttpWebPushSender`|struct|pub|175-180|pub struct HttpWebPushSender|
|`HttpWebPushSender`|impl|priv|182-192|impl HttpWebPushSender|
|`HttpWebPushSender.new`|fn|pub|186-191|pub fn new() -> Self|
|`HttpWebPushSender`|impl|priv|194-199|impl Default for HttpWebPushSender|
|`HttpWebPushSender.default`|fn|priv|196-198|fn default() -> Self|
|`HttpWebPushSender`|impl|priv|201-240|impl WebPushSender for HttpWebPushSender|
|`HttpWebPushSender.send`|fn|priv|208-239|fn send(&self, request: &WebPushHttpRequest) -> WebPushSe...|
|`WebPushDispatchReport`|struct|pub|244-255|pub struct WebPushDispatchReport|
|`WebPushState`|struct|priv|258-277|struct WebPushState|
|`WebPushManager`|struct|pub|280-287|pub struct WebPushManager|
|`WebPushManager`|impl|priv|289-300|impl fmt::Debug for WebPushManager|
|`fmt`|fn|priv|291-303|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
|`WebPushManager`|impl|priv|303-903|impl WebPushManager|
|`WebPushManager.default_store_path`|fn|pub|308-312|pub fn default_store_path(home: &Path) -> PathBuf|
|`WebPushManager.default_for_home`|fn|pub|321-328|pub fn default_for_home() -> Self|
|`WebPushManager.new`|fn|pub|340-347|pub fn new(store_path: Option<PathBuf>, sender: Arc<dyn W...|
|`WebPushManager.from_config`|fn|pub|355-371|pub(crate) fn from_config(home: &Path, schema: &Value) ->...|
|`WebPushManager.initialize`|fn|priv|375-431|fn initialize(store_path: Option<PathBuf>, sender: Arc<dy...|
|`WebPushManager.public_key_b64`|fn|pub|436-441|pub fn public_key_b64(&self) -> String|
|`WebPushManager.subscription_count`|fn|pub|446-451|pub fn subscription_count(&self) -> usize|
|`WebPushManager.subscribe`|fn|pub|465-499|pub fn subscribe(&self, raw_endpoint: &str, raw_p256dh: &...|
|`WebPushManager.unsubscribe`|fn|pub|508-528|pub fn unsubscribe(&self, endpoint: &str) -> Result<(bool...|
|`WebPushManager.send_alert`|fn|pub|540-571|pub fn send_alert(&self, transition: AlertTransition, thr...|
|`WebPushManager.send_prolonged_alert`|fn|pub|585-627|pub fn send_prolonged_alert(&self, transition: ProlongedT...|
|`WebPushManager.send_update_notification`|fn|pub|642-682|pub fn send_update_notification(&self, from_version: &str...|
|`WebPushManager.send_test`|fn|pub|690-714|pub fn send_test(&self, forwarded_host: Option<&str>) -> ...|
|`WebPushManager.dispatch_payload`|fn|pub|724-830|pub fn dispatch_payload(&self, payload: &WebPushPayload, ...|
|`WebPushManager.reconcile_batch_telemetry`|fn|pub|839-876|pub fn reconcile_batch_telemetry(&self, reports: &[(&str,...|
|`WebPushManager.status_json`|fn|pub|885-902|pub fn status_json(&self) -> Value|
|`format_alert_payload`|fn|pub|911-920|pub fn format_alert_payload(transition: AlertTransition, ...|
|`format_alert_payload_with_alarm_state`|fn|pub|931-967|pub fn format_alert_payload_with_alarm_state(transition: ...|
|`format_prolonged_payload`|fn|pub|976-987|pub fn format_prolonged_payload(transition: ProlongedTran...|
|`format_prolonged_payload_with_alarm_state`|fn|pub|999-1066|pub fn format_prolonged_payload_with_alarm_state(transiti...|
|`format_update_payload`|fn|pub|1079-1096|pub fn format_update_payload(from_version: &str, to_versi...|
|`generate_vapid_keypair`|fn|pub|1102-1107|pub fn generate_vapid_keypair() -> Result<(String, String...|
|`load_vapid_key_file`|fn|priv|1111-1123|fn load_vapid_key_file(path: &Path) -> Result<(String, St...|
|`vapid_keypair_from_der`|fn|priv|1127-1138|fn vapid_keypair_from_der(pkcs8: &[u8]) -> Result<(String...|
|`sign_vapid_jwt`|fn|pub|1150-1174|pub fn sign_vapid_jwt(audience: &str, subject: &str, now_...|
|`encrypt_aes128gcm`|fn|pub|1190-1264|pub fn encrypt_aes128gcm(plaintext: &[u8], ua_public: &[u...|
|`build_http_request`|fn|priv|1276-1299|fn build_http_request(subscription: &PushSubscription, pl...|
|`validate_subscription`|fn|pub|1310-1365|pub fn validate_subscription(raw_endpoint: &str, raw_p256...|
|`extract_origin`|fn|pub|1371-1380|pub fn extract_origin(endpoint: &str) -> Result<String, S...|
|`derive_vapid_subject`|fn|pub|1386-1396|pub fn derive_vapid_subject(raw_host: Option<&str>) -> Op...|
|`extract_host_from_authority`|fn|priv|1402-1417|fn extract_host_from_authority(authority: &str) -> Result...|
|`is_private_or_loopback_host`|fn|priv|1422-1452|fn is_private_or_loopback_host(host: &str) -> bool|
|`decode_base64_any`|fn|priv|1458-1463|fn decode_base64_any(input: &str) -> Result<Vec<u8>, base...|
|`load_store`|fn|priv|1470-1533|fn load_store(path: &Path, allow_insecure_test_endpoints:...|
|`save_store`|fn|priv|1544-1586|fn save_store(path: &Path, state: &WebPushState) -> Resul...|


---

# version_check.rs | Rust | 787L | 57 symbols | 8 imports | 314 comments
> Path: `src/eastronsdmmonitor/version_check.rs`

## Imports
```
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use serde_json::{Map, Value};
use super::colors;
use super::management::PROGRAM_NAME;
```

## Definitions

- const `pub const CRATES_IO_ENDPOINT: &str = "https://crates.io/api/v1/crates/eastronsdmmonitor";` (L33)
- const `pub const GITHUB_RELEASES_ENDPOINT: &str =` (L37)
- const `pub const HTTP_TIMEOUT_SECONDS: u64 = 2;` (L41)
- @brief HTTP(S) request timeout in seconds, hardcoded (CTN-006).
- const `pub const IDLE_DELAY_SUCCESS_SECONDS: i64 = 3600;` (L44)
- @brief Idle-delay in seconds after every successful check (CTN-007, A-04).
- const `pub const IDLE_DELAY_FAILURE_SECONDS: i64 = 86400;` (L47)
- @brief Idle-delay in seconds after any failed check (CTN-007, A-05).
- const `pub const CACHE_RELATIVE_PATH: [&str; 3] = [".cache", PROGRAM_NAME, "check_version_idle-time.json"];` (L52)
- const `pub const CACHE_FIELD_LAST_CHECK_EPOCH: &str = "last_check_epoch";` (L55)
- @brief Cache JSON field holding the epoch seconds of the last check attempt (REQ-010, A-03).
- const `pub const CACHE_FIELD_LAST_CHECK_HUMAN: &str = "last_check_human";` (L58)
- @brief Cache JSON field holding the human-readable UTC time of the last check attempt (REQ-010, A-03).
- const `pub const CACHE_FIELD_IDLE_TIME_EPOCH: &str = "idle_time_epoch";` (L61)
- @brief Cache JSON field holding the epoch seconds at which the next check is permitted (REQ-010, A-03).
- const `pub const CACHE_FIELD_IDLE_TIME_HUMAN: &str = "idle_time_human";` (L64)
- @brief Cache JSON field holding the human-readable UTC time of the next permitted check (REQ-010, A-03).
- const `pub const ANSI_RESET: &str = "\u{1b}[0m";` (L70)
- const `pub const REPORT_LABEL_INSTALLED: &str = "Current Installed";` (L73)
- @brief Report row label for the installed version (REQ-027).
- const `pub const REPORT_LABEL_CRATES_IO: &str = "Latest @ crates.io";` (L76)
- @brief Report row label for the crates.io latest version (REQ-027).
- const `pub const REPORT_LABEL_GITHUB: &str = "Latest @ GitHub";` (L79)
- @brief Report row label for the GitHub latest release version (REQ-027).
- const `pub const REPORT_LABEL_WIDTH: usize = 18;` (L84)
- const `pub const REPORT_UNKNOWN: &str = "unknown";` (L88)
### enum `pub enum FetchTarget` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L94-99)
- @brief crates.io JSON API of the crate (REQ-009, REQ-028).
- @brief GitHub releases API of the development repository (REQ-029).

### impl `impl FetchTarget` `priv` (L101-111)
- @brief Hardcoded HTTPS endpoint of the version source.
- @param self Version source.
- @return Endpoint URL string.
- fn `pub const fn endpoint(self) -> &'static str` (L106-110)
  - @brief Hardcoded HTTPS endpoint of the version source.
  - @param self Version source.
  - @return Endpoint URL string.
  - @satisfies REQ-009 REQ-029

### fn `pub const fn accept(self) -> &'static str` (L116-120)
- @brief `Accept` header value sent to the version source.
- @param self Version source.
- @return Media type string (`application/json` or `application/vnd.github+json`).

### fn `pub const fn source_name(self) -> &'static str` (L126-130)
- @brief Human-readable source name used in failure notes (REQ-030).
- @param self Version source.
- @return Source name string (`crates.io` or `GitHub`).

### enum `pub enum FetchError` `#[derive(Debug, Clone, PartialEq, Eq)]` (L138-159)
- @brief Non-success HTTP status response (for example HTTP 429 or 503) (REQ-014).
- @brief HTTP status code of the response.

### impl `impl fmt::Display for FetchError` `priv` (L161-178)
- @brief Render the error as the `<reason>` text of REQ-030.
- @param f Output formatter.
- @return `fmt::Result` of the formatter.
- fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L165-177)
  - @brief Render the error as the `<reason>` text of REQ-030.
  - @param f Output formatter.
  - @return `fmt::Result` of the formatter.

- impl `impl std::error::Error for FetchError {}` `priv` (L181)
### trait `pub trait Transport` (L187-194)
- @brief GET the JSON body of one version source.
- @param target Version source to query.
- @return Response body text.

### fn `fn fetch(&mut self, target: FetchTarget) -> Result<String, FetchError>` `priv` (L193-203)
- @brief Production HTTPS transport built on the blocking `ureq` client (A-08).

### struct `pub struct HttpTransport` `#[derive(Debug, Clone, PartialEq, Eq)]` (L203-208)
- @brief Global request budget applied to every request.
- @brief `User-Agent` header value identifying the application.

### impl `impl HttpTransport` `priv` (L210-227)
- @brief Build the production transport for one application identity.
- @param user_agent `User-Agent` header value (for example `eastronsdmmonitor/0.1.0`).
- @return Transport with the hardcoded 2-second global timeout.
- fn `pub fn new(user_agent: impl Into<String>) -> Self` (L215-220)
  - @brief Build the production transport for one application identity.
  - @param user_agent `User-Agent` header value (for example `eastronsdmmonitor/0.1.0`).
  - @return Transport with the hardcoded 2-second global timeout.
  - @satisfies CTN-006 A-18
- fn `pub fn timeout(&self) -> Duration` (L224-226)
  - @brief Report the global request budget of the transport.
  - @return Timeout duration (2 seconds, CTN-006).

### impl `impl Transport for HttpTransport` `priv` (L229-259)
- @brief GET the JSON body of one version source over HTTPS.
- @details Sends one blocking GET with the global timeout, the
- fn `fn fetch(&mut self, target: FetchTarget) -> Result<String, FetchError>` `priv` (L242-258)
  - @brief GET the JSON body of one version source over HTTPS.
  - @details Sends one blocking GET with the global timeout, the
`User-Agent` header, and the `Accept` header of the
source, then reads the whole response body. Blocks for at
most the global timeout. Complexity: O(body length).
  - @param target Version source to query.
  - @return Response body text.
  - @exception FetchError::Status On a 4xx or 5xx response;
FetchError::Timeout On budget expiry;
FetchError::Transport On connection, DNS, TLS, or
protocol failure.
  - @satisfies REQ-009 REQ-014 CTN-006 A-18

### fn `fn classify_error(error: &ureq::Error) -> FetchError` `priv` (L267-287)
- @brief Map one `ureq` error onto the `FetchError` classification.
- @details Status errors keep their code; transport-level timeouts
(dedicated `Timeout` variant or an I/O timeout) map to
`Timeout`; every other error maps to `Transport`. Complexity: O(1).
- @param error Error returned by the `ureq` client.
- @return Classification carrying the error detail text.

### struct `pub struct CheckEnv<'a>` (L295-312)
- @brief HTTPS transport returning a response body or a `FetchError`.
- @brief Absolute cache file path under `$HOME` (DES-007).

### impl `impl CheckEnv<'_>` `priv` (L304-318)
- @brief Epoch seconds of the check attempt.
- @brief Query one version source and extract its version string.
- @details Fetches the body through the injected transport, then
- fn `fn fetch_latest(&mut self, target: FetchTarget) -> Result<String, FetchError>` `priv` (L312-318)
  - @brief Query one version source and extract its version string.
  - @details Fetches the body through the injected transport, then
applies the source-specific extraction (`extract_crates_version`
or `extract_github_version`). Complexity: O(body length).
  - @param target Version source to query.
  - @return Latest version string of the source.
  - @exception FetchError On transport, status, timeout, or payload failure.

### fn `pub fn now_epoch() -> i64` (L325-330)
- @brief Read the current epoch seconds from the system clock.
- @details Wall-clock read of `SystemTime::now` relative to the Unix
epoch; a clock set before the epoch yields `0`. Complexity: O(1).
- @return Epoch seconds.

### fn `pub fn cache_path(home: &Path) -> PathBuf` (L339-343)
- @brief Resolve the absolute cache file path from a home directory (DES-007).
- @details Appends `CACHE_RELATIVE_PATH` to `home`; the caller derives
`home` from the `$HOME` environment variable (CTN-008). Does
not create directories. Complexity: O(1).
- @param home Home directory base path.
- @return Cache file path `<home>/.cache/eastronsdmmonitor/check_version_idle-time.json`.
- @satisfies DES-007 CTN-008

### fn `pub fn read_cache(path: &Path) -> Option<Value>` (L352-359)
- @brief Load the idle-time cache JSON document.
- @details Returns `None` when the file is absent, unreadable, unparsable,
or not a JSON object; callers treat `None` as cache miss
(REQ-008). Complexity: O(file length).
- @param path Cache file path.
- @return Parsed cache object, or `None` on any miss condition.
- @satisfies REQ-008

### fn `pub fn gate_allows_request(cache: Option<&Value>, now_epoch: i64) -> bool` (L370-381)
- @brief Evaluate the idle-time request gate.
- @details Gate opens on cache miss (`None`), on a non-numeric
`idle_time_epoch`, or when `now_epoch` is greater than or
equal to `idle_time_epoch`; otherwise it stays closed
(REQ-008). Complexity: O(1).
- @param cache Parsed cache object, or `None` when absent.
- @param now_epoch Current epoch seconds.
- @return `true` when an HTTPS request is permitted.
- @satisfies REQ-008

### fn `pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32)` (L388-408)
- @brief Convert a day count since the Unix epoch into a civil date.
- @details Howard Hinnant's `civil_from_days` algorithm; year range is
limited only by `i64`. Complexity: O(1).
- @param days Days since 1970-01-01 (may be negative).
- @return Tuple `(year, month in 1..=12, day in 1..=31)`.

### fn `pub fn human_timestamp(epoch_seconds: i64) -> String` (L416-428)
- @brief Format an epoch value as UTC ISO-8601.
- @details Renders `YYYY-MM-DDTHH:MM:SSZ` with zero-padded fields;
dates before the Unix epoch render with negative years.
Complexity: O(1).
- @param epoch_seconds Epoch seconds to render.
- @return Timestamp shaped `YYYY-MM-DDTHH:MM:SSZ`.

### fn `pub fn cache_payload(check_epoch: i64, idle_delay_seconds: i64) -> Value` (L439-459)
- @brief Build the four-field idle-time cache document (REQ-010, A-03).
- @details Field order: `last_check_epoch`, `last_check_human`,
`idle_time_epoch`, `idle_time_human`; the idle-time epoch
equals the check epoch plus the idle-delay (REQ-011).
Complexity: O(1).
- @param check_epoch Epoch seconds of the check attempt.
- @param idle_delay_seconds Idle-delay applied after this check.
- @return Cache JSON object.
- @satisfies REQ-010 REQ-011

### fn `pub fn write_cache(path: &Path, check_epoch: i64, idle_delay_seconds: i64) -> io::Result<()>` (L475-481)
- @brief Persist the four-field idle-time cache document.
- @details Creates missing parent directories, then writes the compact
JSON document (field order fixed by `cache_payload`, separators
of `config::json_document`). The
prior cache file survives any failure because the write never
truncates before the new content is serialized. Complexity:
O(1).
- @param path Cache file path.
- @param check_epoch Epoch seconds of the check attempt.
- @param idle_delay_seconds Idle-delay applied after this check.
- @return `Ok(())` after the write, or the I/O error.
- @exception io::Error When directory creation or the file write fails.
- @satisfies REQ-010 REQ-011 DES-007
- @post On success the file holds exactly the four cache fields.

### fn `pub fn persist_cache(path: &Path, check_epoch: i64, idle_delay_seconds: i64)` (L492-494)
- @brief Persist the cache on a best-effort basis (REQ-046).
- @details Swallows every error of `write_cache` silently: a failing
cache write never aborts the CLI, never prints, and never
alters the dispatch path; the next gate evaluation simply
treats the cache as a miss. Complexity: O(1).
- @param path Cache file path.
- @param check_epoch Epoch seconds of the check attempt.
- @param idle_delay_seconds Idle-delay applied after this check.
- @satisfies REQ-046

### fn `pub fn parse_version(version: &str) -> Vec<u64>` (L508-521)
- @brief Parse a dotted version string into a comparable component vector.
- @details Strips one leading `v` or `V` prefix, then maps every
dot-separated component to the value of its leading ASCII
digits (REQ-047): `0.0.7rc1` yields `[0, 0, 7]`; a component
without leading digits evaluates as `0`; saturation guards
against overflow. Tolerant parsing never fails, so no
published version string is ever reported as a check failure.
Lexicographic `Vec` ordering equals tuple comparison.
Complexity: O(length of `version`).
- @param version Version or release tag (for example `v1.2.3rc1`).
- @return Comparable component vector.
- @satisfies REQ-047

### fn `pub fn extract_crates_version(body: &str) -> Result<String, FetchError>` (L533-550)
- @brief Extract the latest version from a crates.io JSON payload (REQ-028).
- @details Reads `crate.max_stable_version` (latest non-pre-release, the
version `cargo install` resolves) and falls back to
`crate.max_version` when the stable member is absent or empty.
Complexity: O(payload length).
- @param body Response body of `CRATES_IO_ENDPOINT`.
- @return Latest version string.
- @exception FetchError::Payload When the body is not valid JSON, lacks
the `crate` object, or carries no version member.
- @satisfies REQ-028

### fn `pub fn extract_github_version(body: &str) -> Result<String, FetchError>` (L562-577)
- @brief Extract the latest release version from a GitHub release payload (REQ-029).
- @details Strips one leading `v` or `V` prefix from `tag_name`; the
returned value is the latest release tag of any branch, which
MAY differ from the `develop` branch head installed by
`--upgrade --develop` (REQ-032). Complexity: O(payload length).
- @param body Response body of `GITHUB_RELEASES_ENDPOINT`.
- @return Latest release version in `x.y.z` form.
- @exception FetchError::Payload When the body is not valid JSON or
lacks a non-empty `tag_name` string.
- @satisfies REQ-029

### fn `pub fn format_report_row(label: &str, value: &str) -> String` (L584-587)
- @brief Render one report row with the label padded to 18 characters (REQ-027).
- @param label Row label (for example `Latest @ crates.io`).
- @param value Version string or `unknown (<reason>)` placeholder.
- @return Row shaped `<label padded to 18> : <value>`.
- @satisfies REQ-027 A-19

### fn `pub fn unknown_value(reason: &str) -> String` (L596-601)
- @brief Render the failed-source placeholder with its reason.
- @details REQ-030 mandates the `unknown (<reason>)` shape, where
`<reason>` names the actually encountered error; an empty
reason degrades to the bare `unknown` placeholder.
- @param reason String rendering of the encountered error.
- @return `unknown (<reason>)`, or `unknown` when the reason is empty.
- @satisfies REQ-030

### fn `pub fn print_colored(out: &mut dyn Write, color: &str, message: &str) -> io::Result<()>` (L610-612)
- @brief Print a message wrapped in an ANSI color prefix and reset.
- @param out Writer receiving the colored line plus newline.
- @param color ANSI SGR prefix (bright green or bright red, REQ-026).
- @param message Plain-text message content.
- @return `Ok(())` after the write.
- @exception io::Error When the writer fails.
- @satisfies DES-008 REQ-026

### fn `fn report_failure(environment: &CheckEnv<'_>, error: &FetchError, out: &mut dyn Write,) -> io::Result<()>` `priv` (L623-639)
- @brief Emit the failure note and write the 86400-second cache (REQ-014, REQ-015, A-05).
- @details The note renders with the hardcoded error color (REQ-026);
the cache write is best effort (REQ-046). Complexity: O(1).
- @param environment Side-effect environment of the running check.
- @param error Encountered error rendered in the note.
- @param out Writer receiving the colored failure note.
- @return `Ok(())` after the write.
- @exception io::Error When the writer fails.
- @satisfies REQ-014 REQ-015 REQ-026 REQ-046 A-05

### fn `pub fn run_version_check(environment: &mut CheckEnv<'_>, installed_version: &str, force: bool, out: &mut dyn Write,) -> io::Result<()>` (L660-690)
- @brief Execute the gated (or forced) online version check on crates.io (PRJ-004).
- @details Flow: cache read, gate evaluation (skipped when `force`),
crates.io fetch, version compare, notify, cache write.
Notification colors come from the hardcoded embedded color
JSON document (REQ-026, REQ-040). Success always refreshes the
cache with the 3600-second idle-delay (REQ-013, A-04); fetch
or parse failures print the hardcoded error note and back off
86400 seconds (REQ-014, REQ-015, A-05). The function always
returns normally; callers continue parsing (A-06). The caller
in `core::dispatch` suppresses this call when the
configuration switch `version_check:disable-version-check` is
enabled (REQ-043).
- @param environment Side-effect environment of the check (transport, cache path, clock).
- @param installed_version Installed version in `x.y.z` format.
- @param force `true` bypasses the idle-time gate (REQ-007).
- @param out Writer receiving the optional notification.
- @return `Ok(())` after completion; the check outcome never surfaces as an error.
- @exception io::Error When the writer fails.
- @satisfies REQ-007 REQ-008 REQ-009 REQ-010 REQ-011 REQ-012 REQ-013 REQ-014 REQ-015 REQ-026 REQ-046 REQ-047

### fn `pub fn run_version_report(environment: &mut CheckEnv<'_>, installed_version: &str, out: &mut dyn Write,) -> io::Result<()>` (L710-740)
- @brief Execute the forced dual-source version report (`--ver`, REQ-002).
- @details Flow: fetch crates.io, fetch GitHub, emit the three aligned
rows. Each failed fetch emits one bright red note naming the
failed source with the hardcoded error color (REQ-030) and its
row prints `unknown (<reason>)`, carrying the actually
encountered error, in place of the version (REQ-030). Rows
print in order: installed, crates.io, GitHub; version columns
aligned through the 18-character label pad (REQ-027). The idle
gate and the cache read are bypassed (REQ-002); the cache
write follows the crates.io outcome only: 3600 seconds on
success, 86400 seconds on failure (REQ-031). The function
always returns normally (A-06).
- @param environment Side-effect environment of the report (transport, cache path, clock).
- @param installed_version Installed version in `x.y.z` format.
- @param out Writer receiving the failure notes and the three report rows.
- @return `Ok(())` after completion; a failed source never surfaces as an error.
- @exception io::Error When the writer fails.
- @satisfies REQ-002 REQ-026 REQ-027 REQ-028 REQ-029 REQ-030 REQ-031 REQ-046

### struct `struct ReportSource` `priv` (L745-750)
- @brief `true` when the source returned a version; `false` on any fetch or payload failure.
- @brief Row value: the version string, or `unknown (<reason>)` after a failure.

### fn `fn fetch_report_source(environment: &mut CheckEnv<'_>, target: FetchTarget, error_color: &str, out: &mut dyn Write,) -> io::Result<ReportSource>` `priv` (L764-787)
- @brief Query one report source, emitting its failure note on error.
- @details On success the row value is the version; on failure the note
`Version check failed @ <source>: <error>` prints with the
hardcoded error color (REQ-026, REQ-030) and the row value
becomes `unknown (<reason>)` (REQ-030). Complexity: O(body length).
- @param environment Side-effect environment of the report.
- @param target Version source to query.
- @param error_color ANSI SGR prefix of the failure note.
- @param out Writer receiving the optional failure note.
- @return `ReportSource` holding the success flag and the row value.
- @exception io::Error When the writer fails.
- @satisfies REQ-026 REQ-030

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`CRATES_IO_ENDPOINT`|const|pub|33||
|`GITHUB_RELEASES_ENDPOINT`|const|pub|37||
|`HTTP_TIMEOUT_SECONDS`|const|pub|41||
|`IDLE_DELAY_SUCCESS_SECONDS`|const|pub|44||
|`IDLE_DELAY_FAILURE_SECONDS`|const|pub|47||
|`CACHE_RELATIVE_PATH`|const|pub|52||
|`CACHE_FIELD_LAST_CHECK_EPOCH`|const|pub|55||
|`CACHE_FIELD_LAST_CHECK_HUMAN`|const|pub|58||
|`CACHE_FIELD_IDLE_TIME_EPOCH`|const|pub|61||
|`CACHE_FIELD_IDLE_TIME_HUMAN`|const|pub|64||
|`ANSI_RESET`|const|pub|70||
|`REPORT_LABEL_INSTALLED`|const|pub|73||
|`REPORT_LABEL_CRATES_IO`|const|pub|76||
|`REPORT_LABEL_GITHUB`|const|pub|79||
|`REPORT_LABEL_WIDTH`|const|pub|84||
|`REPORT_UNKNOWN`|const|pub|88||
|`FetchTarget`|enum|pub|94-99|pub enum FetchTarget|
|`FetchTarget`|impl|priv|101-111|impl FetchTarget|
|`FetchTarget.endpoint`|fn|pub|106-110|pub const fn endpoint(self) -> &'static str|
|`accept`|fn|pub|116-120|pub const fn accept(self) -> &'static str|
|`source_name`|fn|pub|126-130|pub const fn source_name(self) -> &'static str|
|`FetchError`|enum|pub|138-159|pub enum FetchError|
|`FetchError`|impl|priv|161-178|impl fmt::Display for FetchError|
|`FetchError.fmt`|fn|priv|165-177|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
|`FetchError`|impl|priv|181|impl std::error::Error for FetchError {}|
|`Transport`|trait|pub|187-194|pub trait Transport|
|`fetch`|fn|priv|193-203|fn fetch(&mut self, target: FetchTarget) -> Result<String...|
|`HttpTransport`|struct|pub|203-208|pub struct HttpTransport|
|`HttpTransport`|impl|priv|210-227|impl HttpTransport|
|`HttpTransport.new`|fn|pub|215-220|pub fn new(user_agent: impl Into<String>) -> Self|
|`HttpTransport.timeout`|fn|pub|224-226|pub fn timeout(&self) -> Duration|
|`HttpTransport`|impl|priv|229-259|impl Transport for HttpTransport|
|`HttpTransport.fetch`|fn|priv|242-258|fn fetch(&mut self, target: FetchTarget) -> Result<String...|
|`classify_error`|fn|priv|267-287|fn classify_error(error: &ureq::Error) -> FetchError|
|`CheckEnv`|struct|pub|295-312|pub struct CheckEnv<'a>|
|`CheckEnv`|impl|priv|304-318|impl CheckEnv<'_>|
|`CheckEnv.fetch_latest`|fn|priv|312-318|fn fetch_latest(&mut self, target: FetchTarget) -> Result...|
|`now_epoch`|fn|pub|325-330|pub fn now_epoch() -> i64|
|`cache_path`|fn|pub|339-343|pub fn cache_path(home: &Path) -> PathBuf|
|`read_cache`|fn|pub|352-359|pub fn read_cache(path: &Path) -> Option<Value>|
|`gate_allows_request`|fn|pub|370-381|pub fn gate_allows_request(cache: Option<&Value>, now_epo...|
|`civil_from_days`|fn|pub|388-408|pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32)|
|`human_timestamp`|fn|pub|416-428|pub fn human_timestamp(epoch_seconds: i64) -> String|
|`cache_payload`|fn|pub|439-459|pub fn cache_payload(check_epoch: i64, idle_delay_seconds...|
|`write_cache`|fn|pub|475-481|pub fn write_cache(path: &Path, check_epoch: i64, idle_de...|
|`persist_cache`|fn|pub|492-494|pub fn persist_cache(path: &Path, check_epoch: i64, idle_...|
|`parse_version`|fn|pub|508-521|pub fn parse_version(version: &str) -> Vec<u64>|
|`extract_crates_version`|fn|pub|533-550|pub fn extract_crates_version(body: &str) -> Result<Strin...|
|`extract_github_version`|fn|pub|562-577|pub fn extract_github_version(body: &str) -> Result<Strin...|
|`format_report_row`|fn|pub|584-587|pub fn format_report_row(label: &str, value: &str) -> String|
|`unknown_value`|fn|pub|596-601|pub fn unknown_value(reason: &str) -> String|
|`print_colored`|fn|pub|610-612|pub fn print_colored(out: &mut dyn Write, color: &str, me...|
|`report_failure`|fn|priv|623-639|fn report_failure(environment: &CheckEnv<'_>, error: &Fet...|
|`run_version_check`|fn|pub|660-690|pub fn run_version_check(environment: &mut CheckEnv<'_>, ...|
|`run_version_report`|fn|pub|710-740|pub fn run_version_report(environment: &mut CheckEnv<'_>,...|
|`ReportSource`|struct|priv|745-750|struct ReportSource|
|`fetch_report_source`|fn|priv|764-787|fn fetch_report_source(environment: &mut CheckEnv<'_>, ta...|


---

# lib.rs | Rust | 22L | 2 symbols | 0 imports | 14 comments
> Path: `src/lib.rs`

## Definitions

### mod `pub mod eastronsdmmonitor` (L16-21)
- @brief Library crate root of `eastronsdmmonitor`: module tree and public re-exports.
- @details Declares the distributed application module tree under
`src/eastronsdmmonitor/` (DES-004) and the renamed skeleton
copy under `src/sdm/` (CTN-004, A-12). The skeleton
copy is compiled as a library module through an explicit
`#[path]` attribute because its root file is named `main.rs`;
it declares no Cargo target, so exactly the two binary targets
`eastronsdmmonitor` and `sdm` exist (DES-003). The
re-exports expose `VERSION` (single version source derived
from `CARGO_PKG_VERSION`) and the CLI entry `core::run` to both
binaries `src/main.rs` and `src/bin/sdm.rs`, which
invoke the identical dispatch (REQ-048).
- @satisfies DES-003 DES-004 REQ-048

### mod `pub mod sdm` `#[path = "sdm/main.rs"]` (L19-21)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`eastronsdmmonitor`|mod|pub|16-21||
|`sdm`|mod|pub|19-21||


---

# main.rs | Rust | 21L | 1 symbols | 0 imports | 17 comments
> Path: `src/main.rs`

## Definitions

### fn `fn main()` `priv` (L19-21)
- @brief Execute the `eastronsdmmonitor` CLI with the process arguments.
- @details Delegates to `eastronsdmmonitor::core::run`, which runs the
gated online version check before argument parsing and routes
every command to its handler; the process never returns from
this function because it terminates through
`std::process::exit` with the dispatch exit code.
- @return Never returns normally; the process exit status is the CLI exit code.
- @satisfies DES-003 REQ-048

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`main`|fn|priv|19-21|fn main()|


---

# core.rs | Rust | 15L | 1 symbols | 0 imports | 11 comments
> Path: `src/sdm/core.rs`

## Definitions

### fn `pub fn main() -> i32` (L13-15)
- @brief Scaffold dispatcher placeholder of the renamed skeleton copy.
- @details No side effects; returns a constant success status so the
skeleton module stays a valid, testable library unit.
- @return Exit status `0` (constant).
- @satisfies A-12

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`main`|fn|pub|13-15|pub fn main() -> i32|


---

# main.rs | Rust | 21L | 1 symbols | 0 imports | 17 comments
> Path: `src/sdm/main.rs`

## Definitions

- mod `pub mod core;` (L16)
- @brief Scaffold dispatcher module of the skeleton copy.
- @details Holds the placeholder `main` function of the skeleton schema.
## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`core`|mod|pub|16||


---

## Traceability Index (SRS -> Symbols)

| Requirement ID | Symbols |
|---|---|
| **CTN-002** | `src/sdm/core.rs (file)` |
| **CTN-004** | `src/sdm/core.rs (file)`, `src/sdm/main.rs (file)` |
| **CTN-006** | `src/eastronsdmmonitor/core.rs:new (L91)`, `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:new (L215)`, `src/eastronsdmmonitor/version_check.rs:fetch (L242)` |
| **CTN-007** | `src/eastronsdmmonitor/version_check.rs (file)` |
| **CTN-008** | `src/eastronsdmmonitor/config.rs:config_path (L847)`, `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:cache_path (L339)` |
| **CTN-009** | `src/eastronsdmmonitor/management.rs (file)`, `src/eastronsdmmonitor/management.rs:is_linux (L97)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)`, `src/eastronsdmmonitor/management.rs:cmd_uninstall (L286)`, `src/eastronsdmmonitor/management.rs:run_management_command (L309)` |
| **CTN-014** | `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/system_metrics.rs (file)` |
| **CTN-015** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:format_endpoint (L284)`, `src/eastronsdmmonitor/config.rs:listen_endpoint (L299)`, `src/eastronsdmmonitor/config.rs:HTTP (L311)`, `src/eastronsdmmonitor/config.rs:SCHEMA (L779)`, `src/eastronsdmmonitor/config.rs:validate_config (L1040)`, `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/lifecycle.rs:configured_http_endpoint (L355)`, `src/eastronsdmmonitor/service/mod.rs (file)`, `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **DES-003** | `src/bin/sdm.rs (file)`, `src/bin/sdm.rs:main (L16)`, `src/lib.rs (file)`, `src/main.rs (file)`, `src/main.rs:main (L19)` |
| **DES-004** | `src/eastronsdmmonitor/mod.rs (file)`, `src/lib.rs (file)`, `src/main.rs (file)` |
| **DES-005** | `src/eastronsdmmonitor/management.rs (file)`, `src/eastronsdmmonitor/mod.rs (file)` |
| **DES-006** | `src/eastronsdmmonitor/mod.rs (file)`, `src/eastronsdmmonitor/version_check.rs (file)` |
| **DES-007** | `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:cache_path (L339)`, `src/eastronsdmmonitor/version_check.rs:write_cache (L475)` |
| **DES-008** | `src/eastronsdmmonitor/colors.rs (file)`, `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:print_colored (L610)` |
| **DES-010** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:SCHEMA (L779)`, `src/eastronsdmmonitor/config.rs:section (L804)`, `src/eastronsdmmonitor/config.rs:validate_config (L1040)`, `src/eastronsdmmonitor/config.rs:load_display (L1321)`, `src/eastronsdmmonitor/config_render.rs:color_meaning (L301)` |
| **DES-011** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:config_path (L847)`, `src/eastronsdmmonitor/mod.rs (file)` |
| **DES-012** | `src/eastronsdmmonitor/config_render.rs (file)`, `src/eastronsdmmonitor/config_render.rs:render_tree (L212)` |
| **DES-013** | `src/eastronsdmmonitor/config_render.rs (file)`, `src/eastronsdmmonitor/config_render.rs:format_table (L150)` |
| **DES-014** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:atomic_write_json (L1200)`, `src/eastronsdmmonitor/config.rs:handle_set (L1805)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1841)` |
| **DES-053** | `src/eastronsdmmonitor/config_render.rs (file)`, `src/eastronsdmmonitor/config_render.rs:TABLE_GLYPHS (L57)`, `src/eastronsdmmonitor/config_render.rs:format_table (L150)` |
| **DES-054** | `src/eastronsdmmonitor/config_render.rs (file)`, `src/eastronsdmmonitor/config_render.rs:format_table (L150)` |
| **DES-055** | `src/eastronsdmmonitor/config_render.rs (file)`, `src/eastronsdmmonitor/config_render.rs:format_table (L150)` |
| **DES-056** | `src/eastronsdmmonitor/config_render.rs (file)`, `src/eastronsdmmonitor/config_render.rs:format_table (L150)` |
| **DES-058** | `src/eastronsdmmonitor/config.rs:section (L804)`, `src/eastronsdmmonitor/config_render.rs (file)`, `src/eastronsdmmonitor/config_render.rs:build_print_root (L503)`, `src/eastronsdmmonitor/config_render.rs:build_info_root (L535)` |
| **DES-101** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:prune_default_values (L899)`, `src/eastronsdmmonitor/config.rs:set_value (L1575)`, `src/eastronsdmmonitor/config.rs:unset_value (L1621)`, `src/eastronsdmmonitor/config.rs:handle_set (L1805)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1841)` |
| **DES-102** | `src/eastronsdmmonitor/config_render.rs:TABLE_GLYPHS (L57)`, `src/eastronsdmmonitor/config_render.rs:format_table (L150)` |
| **DES-111** | `src/eastronsdmmonitor/mod.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/mod.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs (file)` |
| **DES-112** | `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **DES-113** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)`, `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:new (L1080)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1587)`, `src/eastronsdmmonitor/service/capture.rs (file)`, `src/eastronsdmmonitor/service/supervisor.rs (file)`, `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **DES-114** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)`, `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1587)`, `src/eastronsdmmonitor/service/bus.rs (file)`, `src/eastronsdmmonitor/service/bus.rs:wait_retry_settle (L53)`, `src/eastronsdmmonitor/service/bus.rs:read_metric_with_stop (L228)`, `src/eastronsdmmonitor/service/capture.rs:acquire (L155)`, `src/eastronsdmmonitor/service/capture.rs:checkpoint_shared (L245)`, `src/eastronsdmmonitor/service/capture.rs:run (L350)`, `src/eastronsdmmonitor/service/history.rs (file)`, `src/eastronsdmmonitor/service/history.rs:save (L355)`, `src/eastronsdmmonitor/service/history.rs:write_dirty_snapshots (L907)`, `src/eastronsdmmonitor/service/http.rs (file)`, `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **DES-115** | `src/eastronsdmmonitor/service/http.rs (file)` |
| **DES-116** | `src/eastronsdmmonitor/service/http.rs (file)`, `src/eastronsdmmonitor/service/signal_hub.rs (file)` |
| **DES-117** | `src/eastronsdmmonitor/service/syslog.rs (file)`, `src/eastronsdmmonitor/service/syslog.rs:open (L159)` |
| **DES-118** | `src/eastronsdmmonitor/service/pid_file.rs (file)` |
| **DES-119** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/sw.js (file)`, `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **DES-124** | `src/eastronsdmmonitor/service/rest_api.rs (file)` |
| **DES-126** | `src/eastronsdmmonitor/service/bus.rs (file)`, `src/eastronsdmmonitor/service/bus.rs:read_metric_once (L169)`, `src/eastronsdmmonitor/service/bus.rs:read_metric_with_stop (L228)`, `src/eastronsdmmonitor/service/bus.rs:read_metric (L296)`, `src/eastronsdmmonitor/service/bus.rs:write_single_coil (L319)`, `src/eastronsdmmonitor/service/capture.rs (file)`, `src/eastronsdmmonitor/service/capture.rs:acquire (L155)`, `src/eastronsdmmonitor/service/capture.rs:run (L350)`, `src/eastronsdmmonitor/service/mod.rs (file)` |
| **DES-127** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)`, `src/eastronsdmmonitor/service/mod.rs (file)`, `src/eastronsdmmonitor/service/pushover.rs (file)` |
| **DES-128** | `src/eastronsdmmonitor/service/syslog.rs (file)`, `src/eastronsdmmonitor/service/syslog.rs:debug (L235)` |
| **DES-129** | `src/eastronsdmmonitor/service/http.rs (file)`, `src/eastronsdmmonitor/service/http.rs:handle_connection (L425)`, `src/eastronsdmmonitor/service/http.rs:read_request_head (L460)` |
| **DES-130** | `src/eastronsdmmonitor/service/mod.rs (file)`, `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **DES-131** | `src/eastronsdmmonitor/service/mod.rs (file)`, `src/eastronsdmmonitor/service/supervisor.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs:send (L208)`, `src/eastronsdmmonitor/service/web_push.rs:default_for_home (L321)`, `src/eastronsdmmonitor/service/web_push.rs:new (L340)`, `src/eastronsdmmonitor/service/web_push.rs:initialize (L375)`, `src/eastronsdmmonitor/service/web_push.rs:dispatch_payload (L724)`, `src/eastronsdmmonitor/service/web_push.rs:generate_vapid_keypair (L1102)`, `src/eastronsdmmonitor/service/web_push.rs:vapid_keypair_from_der (L1127)`, `src/eastronsdmmonitor/service/web_push.rs:sign_vapid_jwt (L1150)`, `src/eastronsdmmonitor/service/web_push.rs:encrypt_aes128gcm (L1190)` |
| **DES-132** | `src/eastronsdmmonitor/config.rs:validate_vapid_subject (L511)`, `src/eastronsdmmonitor/config.rs:WEB_PUSH (L752)`, `src/eastronsdmmonitor/config.rs:SCHEMA (L779)`, `src/eastronsdmmonitor/service/lifecycle.rs:run_until_signal (L206)`, `src/eastronsdmmonitor/service/lifecycle.rs:reload_configuration (L380)`, `src/eastronsdmmonitor/service/web_push.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs:default_for_home (L321)`, `src/eastronsdmmonitor/service/web_push.rs:new (L340)`, `src/eastronsdmmonitor/service/web_push.rs:from_config (L355)`, `src/eastronsdmmonitor/service/web_push.rs:initialize (L375)`, `src/eastronsdmmonitor/service/web_push.rs:subscribe (L465)`, `src/eastronsdmmonitor/service/web_push.rs:unsubscribe (L508)`, `src/eastronsdmmonitor/service/web_push.rs:load_vapid_key_file (L1111)`, `src/eastronsdmmonitor/service/web_push.rs:vapid_keypair_from_der (L1127)`, `src/eastronsdmmonitor/service/web_push.rs:save_store (L1544)` |
| **DES-133** | `src/eastronsdmmonitor/service/capture.rs:checkpoint_shared (L245)`, `src/eastronsdmmonitor/service/capture.rs:run (L350)`, `src/eastronsdmmonitor/service/history.rs (file)`, `src/eastronsdmmonitor/service/history.rs:snapshot_dirty_shards (L396)`, `src/eastronsdmmonitor/service/history.rs:mark_snapshots_clean (L414)`, `src/eastronsdmmonitor/service/history.rs:peak_active_power (L461)`, `src/eastronsdmmonitor/service/history.rs:write_dirty_snapshots (L907)`, `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **DES-134** | `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **DES-135** | `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:release_bundle_name (L376)`, `src/eastronsdmmonitor/service/auto_update.rs:release_asset_urls (L386)`, `src/eastronsdmmonitor/service/auto_update.rs:new (L1080)` |
| **DES-136** | `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:extract_bundle_binaries (L506)` |
| **DES-137** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **PRJ-003** | `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:run (L324)`, `src/eastronsdmmonitor/management.rs (file)` |
| **PRJ-004** | `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/version_check.rs (file)` |
| **PRJ-005** | `src/eastronsdmmonitor/management.rs (file)`, `src/eastronsdmmonitor/management.rs:print_help (L225)` |
| **PRJ-006** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/core.rs:run (L324)` |
| **PRJ-010** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/mod.rs (file)` |
| **PRJ-013** | `src/eastronsdmmonitor/service/mod.rs (file)` |
| **PRJ-014** | `src/eastronsdmmonitor/service/mod.rs (file)` |
| **PRJ-015** | `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:handle_post_restart_marker (L1161)`, `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/mod.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs:send_update_notification (L642)`, `src/eastronsdmmonitor/service/web_push.rs:format_update_payload (L1079)` |
| **REQ-001** | `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/core.rs:run (L324)`, `src/eastronsdmmonitor/management.rs:help_entry (L109)`, `src/eastronsdmmonitor/management.rs:build_help_text (L126)`, `src/eastronsdmmonitor/management.rs:print_help (L225)` |
| **REQ-002** | `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/core.rs:run (L324)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)` |
| **REQ-003** | `src/eastronsdmmonitor/management.rs:upgrade_command (L210)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-004** | `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)`, `src/eastronsdmmonitor/management.rs:run_management_command (L309)` |
| **REQ-005** | `src/eastronsdmmonitor/management.rs:cmd_uninstall (L286)` |
| **REQ-006** | `src/eastronsdmmonitor/management.rs:cmd_uninstall (L286)`, `src/eastronsdmmonitor/management.rs:run_management_command (L309)` |
| **REQ-007** | `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/core.rs:run (L324)`, `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-008** | `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:read_cache (L352)`, `src/eastronsdmmonitor/version_check.rs:gate_allows_request (L370)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-009** | `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:endpoint (L106)`, `src/eastronsdmmonitor/version_check.rs:fetch (L242)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-010** | `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:cache_payload (L439)`, `src/eastronsdmmonitor/version_check.rs:write_cache (L475)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-011** | `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:cache_payload (L439)`, `src/eastronsdmmonitor/version_check.rs:write_cache (L475)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-012** | `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-013** | `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-014** | `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:fetch (L242)`, `src/eastronsdmmonitor/version_check.rs:report_failure (L623)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-015** | `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:report_failure (L623)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-016** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:json_document (L937)`, `src/eastronsdmmonitor/config.rs:effective_config (L1356)`, `src/eastronsdmmonitor/config.rs:handle_get (L1770)`, `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-017** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:validate_config (L1040)`, `src/eastronsdmmonitor/config.rs:atomic_write_json (L1200)`, `src/eastronsdmmonitor/config.rs:parse_value (L1531)`, `src/eastronsdmmonitor/config.rs:set_value (L1575)`, `src/eastronsdmmonitor/config.rs:handle_set (L1805)`, `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-018** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:validate_config (L1040)`, `src/eastronsdmmonitor/config.rs:atomic_write_json (L1200)`, `src/eastronsdmmonitor/config.rs:unset_value (L1621)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1841)`, `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-019** | `src/eastronsdmmonitor/config.rs:load_display (L1321)`, `src/eastronsdmmonitor/config_render.rs (file)`, `src/eastronsdmmonitor/config_render.rs:render_tree (L212)`, `src/eastronsdmmonitor/config_render.rs:build_print_section (L341)`, `src/eastronsdmmonitor/config_render.rs:build_print_parameter (L368)`, `src/eastronsdmmonitor/config_render.rs:build_print_root (L503)`, `src/eastronsdmmonitor/config_render.rs:handle_print (L593)`, `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-020** | `src/eastronsdmmonitor/config_render.rs (file)`, `src/eastronsdmmonitor/config_render.rs:build_info_section (L399)`, `src/eastronsdmmonitor/config_render.rs:build_info_parameter (L433)`, `src/eastronsdmmonitor/config_render.rs:build_info_root (L535)`, `src/eastronsdmmonitor/config_render.rs:handle_info (L622)`, `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-021** | `src/eastronsdmmonitor/config.rs:json_document (L937)`, `src/eastronsdmmonitor/config.rs:handle_print_raw (L1873)`, `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-022** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:validate_config (L1040)`, `src/eastronsdmmonitor/config.rs:resolve_path (L1463)`, `src/eastronsdmmonitor/config.rs:parse_value (L1531)`, `src/eastronsdmmonitor/config.rs:handle_get (L1770)`, `src/eastronsdmmonitor/config.rs:handle_set (L1805)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1841)`, `src/eastronsdmmonitor/config_render.rs (file)`, `src/eastronsdmmonitor/config_render.rs:build_print_root (L503)`, `src/eastronsdmmonitor/config_render.rs:build_info_root (L535)` |
| **REQ-023** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:load_display (L1321)`, `src/eastronsdmmonitor/config.rs:resolve_path (L1463)`, `src/eastronsdmmonitor/config.rs:set_value (L1575)`, `src/eastronsdmmonitor/config.rs:unset_value (L1621)`, `src/eastronsdmmonitor/config.rs:handle_get (L1770)`, `src/eastronsdmmonitor/config.rs:handle_set (L1805)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1841)`, `src/eastronsdmmonitor/config.rs:handle_print_raw (L1873)`, `src/eastronsdmmonitor/config_render.rs (file)`, `src/eastronsdmmonitor/config_render.rs:handle_print (L593)`, `src/eastronsdmmonitor/config_render.rs:handle_info (L622)` |
| **REQ-026** | `src/eastronsdmmonitor/colors.rs (file)`, `src/eastronsdmmonitor/colors.rs:notification_colors (L73)`, `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:print_colored (L610)`, `src/eastronsdmmonitor/version_check.rs:report_failure (L623)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)`, `src/eastronsdmmonitor/version_check.rs:fetch_report_source (L764)` |
| **REQ-027** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:format_report_row (L584)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)` |
| **REQ-028** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:extract_crates_version (L533)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)` |
| **REQ-029** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:endpoint (L106)`, `src/eastronsdmmonitor/version_check.rs:extract_github_version (L562)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)` |
| **REQ-030** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:unknown_value (L596)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)`, `src/eastronsdmmonitor/version_check.rs:fetch_report_source (L764)` |
| **REQ-031** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)` |
| **REQ-032** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/management.rs:upgrade_command (L210)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-033** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-034** | `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/management.rs:upgrade_command (L210)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-035** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/management.rs:upgrade_command (L210)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-036** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/management.rs:upgrade_command (L210)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-037** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/management.rs:upgrade_command (L210)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-038** | `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-039** | `src/eastronsdmmonitor/management.rs:help_entry (L109)`, `src/eastronsdmmonitor/management.rs:build_help_text (L126)` |
| **REQ-040** | `src/eastronsdmmonitor/colors.rs (file)`, `src/eastronsdmmonitor/colors.rs:notification_colors (L73)`, `src/eastronsdmmonitor/config_render.rs:color_meaning (L301)` |
| **REQ-041** | `src/eastronsdmmonitor/colors.rs (file)`, `src/eastronsdmmonitor/colors.rs:notification_colors (L73)` |
| **REQ-042** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:validate_config (L1040)`, `src/eastronsdmmonitor/config.rs:version_check_disabled (L1393)`, `src/eastronsdmmonitor/config_render.rs:color_meaning (L301)`, `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-043** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:version_check_disabled (L1393)`, `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-044** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:version_check_disabled (L1393)`, `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-045** | `src/eastronsdmmonitor/core.rs (file)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-046** | `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:persist_cache (L492)`, `src/eastronsdmmonitor/version_check.rs:report_failure (L623)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)` |
| **REQ-047** | `src/eastronsdmmonitor/version_check.rs (file)`, `src/eastronsdmmonitor/version_check.rs:parse_version (L508)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-048** | `src/bin/sdm.rs (file)`, `src/bin/sdm.rs:main (L16)`, `src/lib.rs (file)`, `src/main.rs (file)`, `src/main.rs:main (L19)` |
| **REQ-049** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:prune_default_values (L899)`, `src/eastronsdmmonitor/config.rs:validate_config (L1040)`, `src/eastronsdmmonitor/config.rs:ensure_bootstrapped (L1249)`, `src/eastronsdmmonitor/config.rs:load_strict (L1298)`, `src/eastronsdmmonitor/config.rs:effective_config (L1356)`, `src/eastronsdmmonitor/config.rs:set_value (L1575)`, `src/eastronsdmmonitor/config.rs:unset_value (L1621)`, `src/eastronsdmmonitor/config.rs:handle_get (L1770)`, `src/eastronsdmmonitor/config.rs:handle_set (L1805)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1841)` |
| **REQ-050** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:prune_default_values (L899)`, `src/eastronsdmmonitor/config.rs:set_value (L1575)`, `src/eastronsdmmonitor/config.rs:handle_set (L1805)` |
| **REQ-051** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:prune_default_values (L899)`, `src/eastronsdmmonitor/config.rs:ensure_bootstrapped (L1249)`, `src/eastronsdmmonitor/config.rs:set_value (L1575)`, `src/eastronsdmmonitor/config.rs:unset_value (L1621)`, `src/eastronsdmmonitor/config.rs:handle_set (L1805)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1841)` |
| **REQ-052** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:ensure_bootstrapped (L1249)` |
| **REQ-053** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:validate_config (L1040)`, `src/eastronsdmmonitor/config.rs:load_strict (L1298)`, `src/eastronsdmmonitor/config.rs:effective_config (L1356)`, `src/eastronsdmmonitor/config.rs:handle_get (L1770)` |
| **REQ-054** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/service/lifecycle.rs (file)` |
| **REQ-055** | `src/eastronsdmmonitor/service/supervisor.rs (file)`, `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **REQ-056** | `src/eastronsdmmonitor/core.rs:run (L324)`, `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/signal_hub.rs (file)`, `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **REQ-057** | `src/eastronsdmmonitor/service/signal_hub.rs (file)` |
| **REQ-058** | `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/lifecycle.rs:reload_configuration (L380)`, `src/eastronsdmmonitor/service/signal_hub.rs (file)` |
| **REQ-059** | `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/lifecycle.rs:reload_configuration (L380)` |
| **REQ-060** | `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/signal_hub.rs (file)`, `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **REQ-061** | `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/signal_hub.rs (file)`, `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **REQ-062** | `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/pid_file.rs (file)` |
| **REQ-063** | `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/pid_file.rs (file)` |
| **REQ-064** | `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/pid_file.rs (file)` |
| **REQ-065** | `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/syslog.rs (file)` |
| **REQ-066** | `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **REQ-067** | `src/eastronsdmmonitor/core.rs:run (L324)`, `src/eastronsdmmonitor/service/supervisor.rs (file)`, `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **REQ-068** | `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **REQ-069** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:fetchStatus (L3294)`, `src/eastronsdmmonitor/service/web/sw.js (file)`, `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **REQ-070** | `src/eastronsdmmonitor/service/http.rs (file)`, `src/eastronsdmmonitor/service/http.rs:handle_connection (L425)`, `src/eastronsdmmonitor/service/http.rs:read_request_body (L509)`, `src/eastronsdmmonitor/service/http.rs:parse_request (L561)`, `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **REQ-071** | `src/eastronsdmmonitor/service/rest_api.rs (file)` |
| **REQ-072** | `src/eastronsdmmonitor/service/rest_api.rs (file)` |
| **REQ-073** | `src/eastronsdmmonitor/service/rest_api.rs (file)` |
| **REQ-074** | `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/system_metrics.rs (file)` |
| **REQ-075** | `src/eastronsdmmonitor/service/system_metrics.rs (file)`, `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **REQ-076** | `src/eastronsdmmonitor/service/http.rs (file)`, `src/eastronsdmmonitor/service/web/sw.js:isImmutableIconAsset (L37)`, `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **REQ-077** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:fetchStatus (L3294)`, `src/eastronsdmmonitor/service/web/app.js:poll (L3336)` |
| **REQ-087** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:ConfiguredMeter (L337)`, `src/eastronsdmmonitor/config.rs:validate_meter_label (L353)`, `src/eastronsdmmonitor/config.rs:parse_meters_with_labels (L374)`, `src/eastronsdmmonitor/config.rs:parse_meters (L408)`, `src/eastronsdmmonitor/config.rs:CAPTURE (L562)`, `src/eastronsdmmonitor/service/capture.rs (file)`, `src/eastronsdmmonitor/service/capture.rs:load (L83)`, `src/eastronsdmmonitor/service/capture.rs:publish (L189)`, `src/eastronsdmmonitor/service/history.rs:query_consumption_with_labels (L621)`, `src/eastronsdmmonitor/service/history.rs:query_consumption_with_bucket (L650)`, `src/eastronsdmmonitor/service/rest_api.rs (file)` |
| **REQ-088** | `src/eastronsdmmonitor/config.rs:CAPTURE (L562)`, `src/eastronsdmmonitor/service/capture.rs (file)`, `src/eastronsdmmonitor/service/capture.rs:load (L83)`, `src/eastronsdmmonitor/service/capture.rs:run (L350)` |
| **REQ-089** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:deactivate_relay_with_retry (L1084)`, `src/eastronsdmmonitor/service/alerting.rs:activate_relay (L1119)`, `src/eastronsdmmonitor/service/bus.rs (file)`, `src/eastronsdmmonitor/service/bus.rs:wait_retry_settle (L53)`, `src/eastronsdmmonitor/service/bus.rs:read_metric_once (L169)`, `src/eastronsdmmonitor/service/bus.rs:read_metric_with_stop (L228)`, `src/eastronsdmmonitor/service/bus.rs:read_metric (L296)`, `src/eastronsdmmonitor/service/bus.rs:write_single_coil (L319)`, `src/eastronsdmmonitor/service/capture.rs (file)`, `src/eastronsdmmonitor/service/capture.rs:acquire (L155)`, `src/eastronsdmmonitor/service/capture.rs:run (L350)`, `src/eastronsdmmonitor/service/meter.rs (file)`, `src/eastronsdmmonitor/service/meter.rs:read_metric (L114)`, `src/eastronsdmmonitor/service/meter.rs:write_single_coil (L179)` |
| **REQ-090** | `src/eastronsdmmonitor/service/bus.rs:read_metric_once (L169)`, `src/eastronsdmmonitor/service/bus.rs:read_metric_with_stop (L228)`, `src/eastronsdmmonitor/service/bus.rs:read_metric (L296)`, `src/eastronsdmmonitor/service/meter.rs (file)`, `src/eastronsdmmonitor/service/meter.rs:read_metric (L114)` |
| **REQ-091** | `src/eastronsdmmonitor/service/capture.rs:acquire (L155)`, `src/eastronsdmmonitor/service/meter.rs (file)` |
| **REQ-092** | `src/eastronsdmmonitor/config.rs:CAPTURE (L562)`, `src/eastronsdmmonitor/service/capture.rs (file)`, `src/eastronsdmmonitor/service/capture.rs:load (L83)`, `src/eastronsdmmonitor/service/capture.rs:checkpoint_shared (L245)`, `src/eastronsdmmonitor/service/capture.rs:purge_expired_on_disk (L279)`, `src/eastronsdmmonitor/service/capture.rs:run (L350)`, `src/eastronsdmmonitor/service/history.rs (file)`, `src/eastronsdmmonitor/service/history.rs:ExpireStats (L83)`, `src/eastronsdmmonitor/service/history.rs:any_changed (L97)`, `src/eastronsdmmonitor/service/history.rs:expire (L305)`, `src/eastronsdmmonitor/service/history.rs:write_dirty_snapshots (L907)` |
| **REQ-093** | `src/eastronsdmmonitor/config.rs:CAPTURE (L562)`, `src/eastronsdmmonitor/service/capture.rs (file)`, `src/eastronsdmmonitor/service/capture.rs:load (L83)`, `src/eastronsdmmonitor/service/capture.rs:checkpoint_shared (L245)`, `src/eastronsdmmonitor/service/capture.rs:purge_expired_on_disk (L279)`, `src/eastronsdmmonitor/service/capture.rs:run (L350)`, `src/eastronsdmmonitor/service/history.rs (file)`, `src/eastronsdmmonitor/service/history.rs:save (L355)`, `src/eastronsdmmonitor/service/history.rs:write_dirty_snapshots (L907)` |
| **REQ-094** | `src/eastronsdmmonitor/service/capture.rs (file)`, `src/eastronsdmmonitor/service/capture.rs:run (L350)`, `src/eastronsdmmonitor/service/history.rs (file)` |
| **REQ-095** | `src/eastronsdmmonitor/service/capture.rs (file)`, `src/eastronsdmmonitor/service/capture.rs:publish (L189)`, `src/eastronsdmmonitor/service/rest_api.rs (file)` |
| **REQ-096** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:deviceDisplayName (L1498)`, `src/eastronsdmmonitor/service/web/app.js:renderMeters (L2845)` |
| **REQ-097** | `src/eastronsdmmonitor/service/capture.rs (file)`, `src/eastronsdmmonitor/service/capture.rs:publish (L189)`, `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:renderMeters (L2845)` |
| **REQ-098** | `src/eastronsdmmonitor/config.rs:validate_data_dir (L441)`, `src/eastronsdmmonitor/config.rs:resolve_data_dir (L455)`, `src/eastronsdmmonitor/config.rs:CAPTURE (L562)`, `src/eastronsdmmonitor/service/capture.rs (file)`, `src/eastronsdmmonitor/service/capture.rs:load (L83)`, `src/eastronsdmmonitor/service/capture.rs:run (L350)` |
| **REQ-099** | `src/eastronsdmmonitor/config.rs:ALERTING (L613)`, `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)`, `src/eastronsdmmonitor/service/capture.rs:publish (L189)` |
| **REQ-100** | `src/eastronsdmmonitor/config.rs:ALERTING (L613)`, `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:evaluate (L218)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)` |
| **REQ-101** | `src/eastronsdmmonitor/config.rs:ALERTING (L613)`, `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:evaluate (L218)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)` |
| **REQ-102** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:evaluate (L218)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)`, `src/eastronsdmmonitor/service/web/app.js:maybeNotifyForeground (L2702)` |
| **REQ-103** | `src/eastronsdmmonitor/config.rs:validate_optional_token (L471)`, `src/eastronsdmmonitor/config.rs:ALERTING (L613)`, `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)`, `src/eastronsdmmonitor/service/pushover.rs (file)`, `src/eastronsdmmonitor/service/pushover.rs:from_schema (L199)` |
| **REQ-104** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:format_notification (L941)`, `src/eastronsdmmonitor/service/alerting.rs:format_prolonged_notification (L997)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)`, `src/eastronsdmmonitor/service/pushover.rs (file)`, `src/eastronsdmmonitor/service/pushover.rs:build_form_fields (L61)`, `src/eastronsdmmonitor/service/pushover.rs:send (L151)` |
| **REQ-105** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)`, `src/eastronsdmmonitor/service/pushover.rs (file)`, `src/eastronsdmmonitor/service/pushover.rs:build_form_fields (L61)`, `src/eastronsdmmonitor/service/pushover.rs:send (L151)` |
| **REQ-106** | `src/eastronsdmmonitor/config.rs:parse_device (L420)`, `src/eastronsdmmonitor/config.rs:ALERTING (L613)`, `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)` |
| **REQ-107** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:activate_relay (L1119)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)`, `src/eastronsdmmonitor/service/bus.rs (file)`, `src/eastronsdmmonitor/service/bus.rs:write_single_coil (L319)`, `src/eastronsdmmonitor/service/meter.rs (file)`, `src/eastronsdmmonitor/service/meter.rs:write_single_coil (L179)` |
| **REQ-108** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:deactivate_relay_with_retry (L1084)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)`, `src/eastronsdmmonitor/service/bus.rs (file)`, `src/eastronsdmmonitor/service/bus.rs:write_single_coil (L319)`, `src/eastronsdmmonitor/service/meter.rs (file)`, `src/eastronsdmmonitor/service/meter.rs:write_single_coil (L179)` |
| **REQ-109** | `src/eastronsdmmonitor/config.rs:redact_sensitive_config (L542)`, `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:apply (L907)`, `src/eastronsdmmonitor/service/alerting.rs:publish (L1150)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)`, `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs:reconcile_batch_telemetry (L839)`, `src/eastronsdmmonitor/service/web_push.rs:status_json (L885)` |
| **REQ-110** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:syncIosInstallGuidance (L784)`, `src/eastronsdmmonitor/service/web/app.js:updatePushUi (L2380)`, `src/eastronsdmmonitor/service/web/app.js:renderAlerting (L3059)` |
| **REQ-111** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:parse_debug_sections (L484)`, `src/eastronsdmmonitor/config.rs:LOGGING (L699)`, `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/syslog.rs (file)`, `src/eastronsdmmonitor/service/syslog.rs:debug_mask_from_config (L187)` |
| **REQ-112** | `src/eastronsdmmonitor/config.rs:parse_debug_sections (L484)`, `src/eastronsdmmonitor/config.rs:LOGGING (L699)`, `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:run (L1454)`, `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/bus.rs (file)`, `src/eastronsdmmonitor/service/bus.rs:read_metric_once (L169)`, `src/eastronsdmmonitor/service/bus.rs:read_metric_with_stop (L228)`, `src/eastronsdmmonitor/service/bus.rs:read_metric (L296)`, `src/eastronsdmmonitor/service/bus.rs:write_single_coil (L319)`, `src/eastronsdmmonitor/service/capture.rs (file)`, `src/eastronsdmmonitor/service/syslog.rs (file)`, `src/eastronsdmmonitor/service/syslog.rs:debug_mask_from_config (L187)`, `src/eastronsdmmonitor/service/syslog.rs:debug (L235)` |
| **REQ-113** | `src/eastronsdmmonitor/service/syslog.rs (file)`, `src/eastronsdmmonitor/service/syslog.rs:open (L159)` |
| **REQ-114** | `src/eastronsdmmonitor/service/http.rs (file)`, `src/eastronsdmmonitor/service/http.rs:handle_connection (L425)`, `src/eastronsdmmonitor/service/http.rs:read_request_body (L509)`, `src/eastronsdmmonitor/service/http.rs:parse_request (L561)` |
| **REQ-115** | `src/eastronsdmmonitor/service/history.rs (file)`, `src/eastronsdmmonitor/service/history.rs:BucketRequest (L60)`, `src/eastronsdmmonitor/service/history.rs:available_range (L433)`, `src/eastronsdmmonitor/service/history.rs:query_consumption (L593)`, `src/eastronsdmmonitor/service/history.rs:query_consumption_with_labels (L621)`, `src/eastronsdmmonitor/service/history.rs:query_consumption_with_bucket (L650)`, `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/web/app.js:computeChartModel (L1518)`, `src/eastronsdmmonitor/service/web/app.js:fetchHistory (L2289)` |
| **REQ-116** | `src/eastronsdmmonitor/service/history.rs (file)`, `src/eastronsdmmonitor/service/history.rs:BucketRequest (L60)`, `src/eastronsdmmonitor/service/history.rs:days_from_civil (L120)`, `src/eastronsdmmonitor/service/history.rs:build_month_buckets (L150)`, `src/eastronsdmmonitor/service/history.rs:select_bucket_seconds (L558)`, `src/eastronsdmmonitor/service/history.rs:query_consumption (L593)`, `src/eastronsdmmonitor/service/history.rs:query_consumption_with_labels (L621)`, `src/eastronsdmmonitor/service/history.rs:query_consumption_with_bucket (L650)`, `src/eastronsdmmonitor/service/rest_api.rs (file)` |
| **REQ-117** | `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/web/app.js:prefetchVapidPublicKey (L2429)`, `src/eastronsdmmonitor/service/web/app.js:initServiceWorkerAndPush (L2467)`, `src/eastronsdmmonitor/service/web/app.js:toggleWebPushSubscription (L2533)`, `src/eastronsdmmonitor/service/web/app.js:sendTestNotification (L2675)`, `src/eastronsdmmonitor/service/web_push.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs:subscribe (L465)`, `src/eastronsdmmonitor/service/web_push.rs:unsubscribe (L508)`, `src/eastronsdmmonitor/service/web_push.rs:send_test (L690)`, `src/eastronsdmmonitor/service/web_push.rs:validate_subscription (L1310)` |
| **REQ-118** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs:send (L208)`, `src/eastronsdmmonitor/service/web_push.rs:send_alert (L540)`, `src/eastronsdmmonitor/service/web_push.rs:send_prolonged_alert (L585)`, `src/eastronsdmmonitor/service/web_push.rs:send_test (L690)`, `src/eastronsdmmonitor/service/web_push.rs:dispatch_payload (L724)`, `src/eastronsdmmonitor/service/web_push.rs:reconcile_batch_telemetry (L839)`, `src/eastronsdmmonitor/service/web_push.rs:format_alert_payload (L911)`, `src/eastronsdmmonitor/service/web_push.rs:format_alert_payload_with_alarm_state (L931)`, `src/eastronsdmmonitor/service/web_push.rs:format_prolonged_payload (L976)`, `src/eastronsdmmonitor/service/web_push.rs:format_prolonged_payload_with_alarm_state (L999)` |
| **REQ-119** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:handle_post_restart_marker (L1161)`, `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs:send (L208)`, `src/eastronsdmmonitor/service/web_push.rs:from_config (L355)`, `src/eastronsdmmonitor/service/web_push.rs:initialize (L375)`, `src/eastronsdmmonitor/service/web_push.rs:send_alert (L540)`, `src/eastronsdmmonitor/service/web_push.rs:send_prolonged_alert (L585)`, `src/eastronsdmmonitor/service/web_push.rs:send_update_notification (L642)`, `src/eastronsdmmonitor/service/web_push.rs:dispatch_payload (L724)`, `src/eastronsdmmonitor/service/web_push.rs:reconcile_batch_telemetry (L839)`, `src/eastronsdmmonitor/service/web_push.rs:status_json (L885)`, `src/eastronsdmmonitor/service/web_push.rs:load_vapid_key_file (L1111)` |
| **REQ-120** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:showAuthBanner (L2339)`, `src/eastronsdmmonitor/service/web/app.js:prefetchVapidPublicKey (L2429)`, `src/eastronsdmmonitor/service/web/app.js:initServiceWorkerAndPush (L2467)`, `src/eastronsdmmonitor/service/web/app.js:toggleWebPushSubscription (L2533)`, `src/eastronsdmmonitor/service/web/app.js:sendTestNotification (L2675)`, `src/eastronsdmmonitor/service/web/app.js:fetchStatus (L3294)` |
| **REQ-121** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:detectDeviceProfile (L698)`, `src/eastronsdmmonitor/service/web/app.js:isCompactHistoryProfile (L802)`, `src/eastronsdmmonitor/service/web/app.js:applyDeviceProfile (L812)`, `src/eastronsdmmonitor/service/web/app.js:computeChartModel (L1518)` |
| **REQ-122** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:syncIosInstallGuidance (L784)`, `src/eastronsdmmonitor/service/web/app.js:applyDeviceProfile (L812)`, `src/eastronsdmmonitor/service/web/app.js:updatePushUi (L2380)` |
| **REQ-123** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:updatePushUi (L2380)`, `src/eastronsdmmonitor/service/web/app.js:prefetchVapidPublicKey (L2429)`, `src/eastronsdmmonitor/service/web/app.js:initServiceWorkerAndPush (L2467)`, `src/eastronsdmmonitor/service/web/app.js:toggleWebPushSubscription (L2533)`, `src/eastronsdmmonitor/service/web/sw.js (file)`, `src/eastronsdmmonitor/service/web/sw.js:isImmutableIconAsset (L37)`, `src/eastronsdmmonitor/service/web/sw.js:cacheIfOk (L55)`, `src/eastronsdmmonitor/service/web/sw.js:precacheShellAssets (L75)`, `src/eastronsdmmonitor/service/web_push.rs:send_alert (L540)`, `src/eastronsdmmonitor/service/web_push.rs:send_prolonged_alert (L585)`, `src/eastronsdmmonitor/service/web_push.rs:format_alert_payload_with_alarm_state (L931)`, `src/eastronsdmmonitor/service/web_push.rs:format_prolonged_payload_with_alarm_state (L999)` |
| **REQ-124** | `src/eastronsdmmonitor/service/history.rs (file)`, `src/eastronsdmmonitor/service/history.rs:peak_active_power (L461)`, `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:computeGaugeModel (L869)`, `src/eastronsdmmonitor/service/web/app.js:parsePeakHoldSeconds (L1039)`, `src/eastronsdmmonitor/service/web/app.js:formatPeakWindowLabel (L1062)`, `src/eastronsdmmonitor/service/web/app.js:prunePeakSamples (L1088)`, `src/eastronsdmmonitor/service/web/app.js:updatePeakHold (L1112)`, `src/eastronsdmmonitor/service/web/app.js:syncPeakWindowLabels (L1161)`, `src/eastronsdmmonitor/service/web/app.js:renderPowerGauge (L1181)` |
| **REQ-125** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:isCompactHistoryProfile (L802)`, `src/eastronsdmmonitor/service/web/app.js:applyDeviceProfile (L812)`, `src/eastronsdmmonitor/service/web/app.js:computeChartModel (L1518)`, `src/eastronsdmmonitor/service/web/app.js:renderHistoryChart (L1945)`, `src/eastronsdmmonitor/service/web/app.js:syncHistoryControls (L2230)`, `src/eastronsdmmonitor/service/web/app.js:fetchHistory (L2289)` |
| **REQ-126** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:resolveEnergyBucket (L1454)`, `src/eastronsdmmonitor/service/web/app.js:computeChartModel (L1518)`, `src/eastronsdmmonitor/service/web/app.js:renderHistoryLegend (L1899)`, `src/eastronsdmmonitor/service/web/app.js:renderHistoryChart (L1945)`, `src/eastronsdmmonitor/service/web/app.js:syncHistoryControls (L2230)` |
| **REQ-127** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:computeZoomWindow (L1433)`, `src/eastronsdmmonitor/service/web/app.js:renderHistoryChart (L1945)` |
| **REQ-128** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:THEME_PALETTES (L68)`, `src/eastronsdmmonitor/service/web/app.js:getThemePalette (L284)`, `src/eastronsdmmonitor/service/web/app.js:getSeriesColor (L299)`, `src/eastronsdmmonitor/service/web/app.js:detectThemePreference (L316)`, `src/eastronsdmmonitor/service/web/app.js:applyTheme (L581)`, `src/eastronsdmmonitor/service/web/app.js:initTheme (L657)`, `src/eastronsdmmonitor/service/web/app.js:renderHistoryTotals (L1851)`, `src/eastronsdmmonitor/service/web/app.js:renderGaugeMeters (L2930)` |
| **REQ-129** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:detectThemePreference (L316)`, `src/eastronsdmmonitor/service/web/app.js:applyTheme (L581)`, `src/eastronsdmmonitor/service/web/app.js:initTheme (L657)` |
| **REQ-130** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:validate_host (L250)`, `src/eastronsdmmonitor/config.rs:format_endpoint (L284)`, `src/eastronsdmmonitor/config.rs:listen_endpoint (L299)`, `src/eastronsdmmonitor/config.rs:HTTP (L311)`, `src/eastronsdmmonitor/config.rs:SCHEMA (L779)`, `src/eastronsdmmonitor/config.rs:validate_config (L1040)`, `src/eastronsdmmonitor/service/mod.rs (file)` |
| **REQ-131** | `src/eastronsdmmonitor/config.rs:format_endpoint (L284)`, `src/eastronsdmmonitor/config.rs:listen_endpoint (L299)`, `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/lifecycle.rs:configured_http_endpoint (L355)`, `src/eastronsdmmonitor/service/lifecycle.rs:reload_configuration (L380)`, `src/eastronsdmmonitor/service/mod.rs (file)`, `src/eastronsdmmonitor/service/supervisor.rs (file)`, `src/eastronsdmmonitor/service/web_app.rs (file)` |
| **REQ-132** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:deviceDisplayName (L1498)`, `src/eastronsdmmonitor/service/web/app.js:computeChartModel (L1518)`, `src/eastronsdmmonitor/service/web/app.js:renderHistoryLegend (L1899)`, `src/eastronsdmmonitor/service/web/app.js:renderMeters (L2845)` |
| **REQ-133** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:getSeriesColor (L299)`, `src/eastronsdmmonitor/service/web/app.js:computeChartModel (L1518)`, `src/eastronsdmmonitor/service/web/app.js:renderHistoryTotals (L1851)` |
| **REQ-134** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:AUTO_UPDATE (L722)`, `src/eastronsdmmonitor/config.rs:SCHEMA (L779)`, `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1587)` |
| **REQ-135** | `src/eastronsdmmonitor/config.rs:AUTO_UPDATE (L722)`, `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1587)`, `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **REQ-136** | `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:validate_https_url (L212)`, `src/eastronsdmmonitor/service/auto_update.rs:get_bytes (L261)`, `src/eastronsdmmonitor/service/auto_update.rs:release_bundle_name (L376)`, `src/eastronsdmmonitor/service/auto_update.rs:release_asset_urls (L386)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1587)` |
| **REQ-137** | `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:check_dir_writable (L461)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1587)` |
| **REQ-138** | `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:parse_sha256sums (L402)`, `src/eastronsdmmonitor/service/auto_update.rs:sha256_hex (L432)`, `src/eastronsdmmonitor/service/auto_update.rs:verify_sha256 (L449)`, `src/eastronsdmmonitor/service/auto_update.rs:extract_bundle_binaries (L506)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1587)` |
| **REQ-139** | `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:smoke_test_binary (L679)`, `src/eastronsdmmonitor/service/auto_update.rs:install_staged_binaries (L745)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1587)` |
| **REQ-140** | `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:compute_backoff_seconds (L887)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1587)` |
| **REQ-141** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1587)`, `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **REQ-142** | `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:detect (L130)`, `src/eastronsdmmonitor/service/auto_update.rs:pending_update_path (L802)`, `src/eastronsdmmonitor/service/auto_update.rs:write_pending_update_marker (L815)`, `src/eastronsdmmonitor/service/auto_update.rs:production_restart (L1043)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1587)`, `src/eastronsdmmonitor/service/lifecycle.rs (file)`, `src/eastronsdmmonitor/service/lifecycle.rs:exec_self_after_update (L157)`, `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **REQ-143** | `src/eastronsdmmonitor/config.rs:AUTO_UPDATE (L722)`, `src/eastronsdmmonitor/service/auto_update.rs (file)`, `src/eastronsdmmonitor/service/auto_update.rs:pending_update_path (L802)`, `src/eastronsdmmonitor/service/auto_update.rs:take_pending_update_marker (L848)`, `src/eastronsdmmonitor/service/auto_update.rs:handle_post_restart_marker (L1161)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1587)`, `src/eastronsdmmonitor/service/web_push.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs:send_update_notification (L642)`, `src/eastronsdmmonitor/service/web_push.rs:format_update_payload (L1079)` |
| **REQ-144** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:resolveEnergyBucket (L1454)`, `src/eastronsdmmonitor/service/web/app.js:syncHistoryControls (L2230)`, `src/eastronsdmmonitor/service/web/app.js:fetchHistory (L2289)` |
| **REQ-145** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:getSeriesColor (L299)`, `src/eastronsdmmonitor/service/web/app.js:renderGaugeMeters (L2930)` |
| **REQ-146** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:normalizeThemeSetting (L372)`, `src/eastronsdmmonitor/service/web/app.js:resolveThemePreference (L453)`, `src/eastronsdmmonitor/service/web/app.js:themeSettingButtons (L482)`, `src/eastronsdmmonitor/service/web/app.js:themeSettingForPointerX (L500)`, `src/eastronsdmmonitor/service/web/app.js:nextThemeSettingForKey (L530)`, `src/eastronsdmmonitor/service/web/app.js:syncThemeSettingUI (L555)`, `src/eastronsdmmonitor/service/web/app.js:applyTheme (L581)`, `src/eastronsdmmonitor/service/web/app.js:setThemeSetting (L638)`, `src/eastronsdmmonitor/service/web/app.js:initTheme (L657)` |
| **REQ-147** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:resolveThemePreference (L453)`, `src/eastronsdmmonitor/service/web/app.js:applyTheme (L581)`, `src/eastronsdmmonitor/service/web/app.js:setThemeSetting (L638)`, `src/eastronsdmmonitor/service/web/app.js:initTheme (L657)` |
| **REQ-148** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:resolveThemePreference (L453)`, `src/eastronsdmmonitor/service/web/app.js:themeSettingForPointerX (L500)`, `src/eastronsdmmonitor/service/web/app.js:nextThemeSettingForKey (L530)`, `src/eastronsdmmonitor/service/web/app.js:applyTheme (L581)`, `src/eastronsdmmonitor/service/web/app.js:setThemeSetting (L638)`, `src/eastronsdmmonitor/service/web/app.js:initTheme (L657)` |
| **REQ-149** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:resolveThemePreference (L453)`, `src/eastronsdmmonitor/service/web/app.js:applyTheme (L581)` |
| **REQ-150** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:THEME_SETTING_STORAGE_KEY (L59)`, `src/eastronsdmmonitor/service/web/app.js:normalizeThemeSetting (L372)`, `src/eastronsdmmonitor/service/web/app.js:resolveThemeStorage (L386)`, `src/eastronsdmmonitor/service/web/app.js:readThemeSetting (L406)`, `src/eastronsdmmonitor/service/web/app.js:persistThemeSetting (L428)`, `src/eastronsdmmonitor/service/web/app.js:setThemeSetting (L638)`, `src/eastronsdmmonitor/service/web/app.js:initTheme (L657)` |
| **REQ-151** | `src/eastronsdmmonitor/service/web/app.js (file)` |
| **REQ-152** | `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:sendTestNotification (L2675)`, `src/eastronsdmmonitor/service/web_push.rs (file)`, `src/eastronsdmmonitor/service/web_push.rs:send_test (L690)`, `src/eastronsdmmonitor/service/web_push.rs:dispatch_payload (L724)` |
| **REQ-153** | `src/eastronsdmmonitor/service/pushover.rs (file)`, `src/eastronsdmmonitor/service/pushover.rs:from_schema (L199)`, `src/eastronsdmmonitor/service/pushover.rs:format_test_notification (L233)`, `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **REQ-154** | `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:testNotificationFeedback (L2635)`, `src/eastronsdmmonitor/service/web/app.js:sendTestNotification (L2675)` |
| **REQ-155** | `src/eastronsdmmonitor/config.rs (file)`, `src/eastronsdmmonitor/config.rs:CAPTURE (L562)`, `src/eastronsdmmonitor/service/history.rs (file)`, `src/eastronsdmmonitor/service/history.rs:peak_active_power (L461)`, `src/eastronsdmmonitor/service/rest_api.rs (file)`, `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:parsePeakHoldSeconds (L1039)`, `src/eastronsdmmonitor/service/web/app.js:formatPeakWindowLabel (L1062)`, `src/eastronsdmmonitor/service/web/app.js:updatePeakHold (L1112)`, `src/eastronsdmmonitor/service/web/app.js:syncPeakWindowLabels (L1161)` |
| **REQ-156** | `src/eastronsdmmonitor/config.rs:ALERTING (L613)`, `src/eastronsdmmonitor/service/alerting.rs (file)` |
| **REQ-157** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:evaluate (L555)`, `src/eastronsdmmonitor/service/supervisor.rs (file)` |
| **REQ-158** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:evaluate (L555)`, `src/eastronsdmmonitor/service/alerting.rs:format_prolonged_notification (L997)`, `src/eastronsdmmonitor/service/web/app.js:maybeNotifyForeground (L2702)`, `src/eastronsdmmonitor/service/web_push.rs:send_prolonged_alert (L585)`, `src/eastronsdmmonitor/service/web_push.rs:format_prolonged_payload (L976)`, `src/eastronsdmmonitor/service/web_push.rs:format_prolonged_payload_with_alarm_state (L999)` |
| **REQ-159** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:evaluate (L555)`, `src/eastronsdmmonitor/service/alerting.rs:format_prolonged_notification (L997)`, `src/eastronsdmmonitor/service/web/app.js:maybeNotifyForeground (L2702)`, `src/eastronsdmmonitor/service/web_push.rs:send_prolonged_alert (L585)`, `src/eastronsdmmonitor/service/web_push.rs:format_prolonged_payload (L976)`, `src/eastronsdmmonitor/service/web_push.rs:format_prolonged_payload_with_alarm_state (L999)` |
| **REQ-160** | `src/eastronsdmmonitor/service/alerting.rs (file)`, `src/eastronsdmmonitor/service/alerting.rs:format_notification (L941)`, `src/eastronsdmmonitor/service/alerting.rs:format_prolonged_notification (L997)`, `src/eastronsdmmonitor/service/web/app.js:maybeNotifyForeground (L2702)`, `src/eastronsdmmonitor/service/web_push.rs:format_alert_payload (L911)`, `src/eastronsdmmonitor/service/web_push.rs:format_alert_payload_with_alarm_state (L931)`, `src/eastronsdmmonitor/service/web_push.rs:format_prolonged_payload (L976)`, `src/eastronsdmmonitor/service/web_push.rs:format_prolonged_payload_with_alarm_state (L999)` |
| **TST-008** | `src/eastronsdmmonitor/config.rs:load_display (L1321)` |
