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

# config.rs | Rust | 1889L | 103 symbols | 9 imports | 576 comments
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
- const `pub const DEFAULT_REST_HOST: &str = "127.0.0.1";` (L67)
- @brief Default standalone REST API listen host (`rest:host`, CTN-015, REQ-130).
- const `pub const DEFAULT_REST_PORT: &str = "18081";` (L70)
- @brief Default standalone REST API listen port (`rest:port`, CTN-015, REQ-130).
- const `pub const DEFAULT_DATA_DIR: &str = "~/.cache/eastronsdmmonitor";` (L73)
- @brief Default history database directory path (`capture:data-dir`, REQ-098).
- const `pub const PUSHOVER_PRIORITY_ENUM: &[&str] = &["-2", "-1", "0", "1", "2"];` (L76)
- @brief Ordered allowed values of `alerting:pushover-priority` (REQ-103).
- const `pub const DEBUG_ENABLED_ENUM: &[&str] = &["no", "yes"];` (L79)
- @brief Ordered allowed values of `logging:debug` (REQ-111).
- const `pub const DEBUG_SECTION_TOKENS: [&str; 10] = [` (L82)
- @brief Canonical section tokens accepted by `logging:debug-sections` (REQ-111).
- const `pub const AUTO_UPDATE_SECTION_TOKEN: &str = "auto_update";` (L96)
- @brief Canonical token of the live auto-update schema section (REQ-134).
- const `pub const AUTO_UPDATE_ENABLED_ENUM: &[&str] = &["no", "yes"];` (L99)
- @brief Ordered allowed values of `auto_update:enabled` (REQ-134).
- const `pub const DEFAULT_AUTO_UPDATE_ENABLED: &str = "yes";` (L102)
- @brief Schema default keeping live auto-update enabled (REQ-134).
- const `pub const DEFAULT_AUTO_UPDATE_CHECK_SECONDS: &str = "300";` (L105)
- @brief Schema default check interval in seconds for `auto_update:check-seconds` (REQ-134).
- const `pub const MIN_AUTO_UPDATE_CHECK_SECONDS: u16 = 60;` (L108)
- @brief Minimum allowed interval in seconds for `auto_update:check-seconds` (REQ-134).
- const `pub const DEFAULT_AUTO_UPDATE_PUSHOVER_PRIORITY: &str = "0";` (L111)
- @brief Schema default Pushover priority for `auto_update:pushover-priority` (REQ-134).
- const `pub const MAX_METER_LABEL_CHARS: usize = 64;` (L114)
- @brief Maximum character length of an optional meter label in `capture:devices` (REQ-087).
### struct `pub struct ParamSpec` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L121-132)
- @brief Canonical CLI path token of the parameter.
- @brief Schema type label rendered in `--info` headings.

### impl `impl ParamSpec` `priv` (L134-194)
- @brief Render the constraints fragment placed after the type label.
- @details Maps each parameter type label to its canonical constraint summary.
- @return Constraint summary, for example `2 allowed values`.
- fn `pub fn constraints(&self) -> String` (L138-158)
  - @brief Render the constraints fragment placed after the type label.
  - @details Maps each parameter type label to its canonical constraint summary.
  - @return Constraint summary, for example `2 allowed values`.
- fn `pub fn allowed_values(&self) -> String` (L162-168)
  - @brief Render the comma-separated list of allowed values.
  - @return Allowed values joined by `, `.
- fn `pub fn allows(&self, value: &str) -> bool` (L173-193)
  - @brief Report whether one raw value satisfies the parameter schema constraint.
  - @param value Raw value to test (case-sensitive).
  - @return `true` when `value` conforms to the parameter type and constraints.

### struct `pub struct SectionSpec` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L201-208)
- @brief Canonical CLI path token of the section.
- @brief Concise English description rendered in `--print` and `--info`.

### impl `impl SectionSpec` `priv` (L210-219)
- @brief Look up a parameter descriptor by canonical token.
- @details Case-sensitive comparison (REQ-022). Complexity: O(number of parameters).
- @param token Exact parameter path token.

### fn `pub fn param(&self, token: &str) -> Option<&'static ParamSpec>` (L215-223)
- @brief Look up a parameter descriptor by canonical token.
- @details Case-sensitive comparison (REQ-022). Complexity: O(number of parameters).
- @param token Exact parameter path token.
- @return Matching descriptor, or `None` when absent.

- const `pub const DISABLE_VERSION_CHECK_PARAM: ParamSpec = ParamSpec {` (L223)
- @brief Schema descriptor of the automatic-check suppression parameter (REQ-042).
- const `pub const VERSION_CHECK_SECTION: SectionSpec = SectionSpec {` (L232)
- @brief Schema descriptor of the version-check section.
### fn `pub fn validate_host(text: &str) -> bool` `#[must_use]` (L249-273)

### fn `pub fn format_endpoint(host: &str, port: u16) -> String` `#[must_use]` (L283-288)

### fn `pub fn listen_endpoint(schema: &Value, section_token: &str) -> Option<(String, u16)>` `#[must_use]` (L298-306)

### fn `pub fn endpoints_conflict(http_host: &str, http_port: u16, rest_host: &str, rest_port: u16,) -> bool` `#[must_use]` (L320-345)

- const `pub const HTTP: SectionSpec = SectionSpec {` (L349)
- @brief HTTP/PWA server listener settings (CTN-015, REQ-130).
- @satisfies CTN-015 REQ-130
- const `pub const REST: SectionSpec = SectionSpec {` (L372)
- @brief Standalone REST API server listener settings (CTN-015, REQ-130).
- @satisfies CTN-015 REQ-130
### struct `pub struct ConfiguredMeter` `#[derive(Debug, Clone, PartialEq, Eq)]` (L398-405)
- @brief TCP socket address of the RS-485 gateway.
- @brief Modbus RTU unit identifier (`1..=247`).

### fn `pub fn validate_meter_label(raw: &str) -> Option<String>` `#[must_use]` (L414-424)

### fn `pub fn parse_meters_with_labels(text: &str) -> Option<Vec<ConfiguredMeter>>` `#[must_use]` (L435-461)

### fn `pub fn parse_meters(text: &str) -> Option<Vec<(std::net::SocketAddr, u8)>>` (L469-472)
- @brief Decode unique meter identities; reject broadcast units, zero ports and duplicate aliases.
- @details Backward-compatible projection of `parse_meters_with_labels` discarding optional labels.
Complexity: O(length).
- @param text Comma-separated socket/unit[=Label] entries; empty denotes no meters.
- @return Canonical socket addresses and unit numbers in configuration order.
- @satisfies REQ-087

### fn `pub fn parse_device(text: &str) -> Option<Option<(std::net::SocketAddr, u8)>>` (L481-493)
- @brief Decode one optional Modbus RTU device identity (`IP:port/unit`).
- @details Empty text disables the device (`Some(None)`); non-empty text requires one
valid `SocketAddr` with non-zero port and a Modbus unit in `1..=247`.
Complexity: O(length).
- @param text Raw device descriptor or empty string.
- @return `Some(None)` when empty, `Some(Some((socket, unit)))` when valid, or `None` on syntax/range error.
- @satisfies REQ-106

### fn `pub fn validate_data_dir(text: &str) -> bool` (L502-507)
- @brief Validate one history database directory path operand (`capture:data-dir`).
- @details Accepts `"~"`, paths prefixed with `"~/"`, and absolute paths prefixed with `'/'`;
rejects empty strings, relative paths, and strings containing NUL or control characters.
Complexity: O(length).
- @param text Raw directory path operand.
- @return `true` when the path syntax is valid.
- @satisfies REQ-098

### fn `pub fn resolve_data_dir(home: &Path, configured: &str) -> PathBuf` (L516-524)
- @brief Resolve a validated directory path against the user home directory.
- @details Expands `"~"` to `home` and `"~/sub"` to `home.join("sub")`; absolute paths
are returned unchanged. Complexity: O(length).
- @param home Resolved user home directory.
- @param configured Validated directory path string.
- @return Concrete filesystem path.
- @satisfies REQ-098

### fn `pub fn validate_optional_token(text: &str) -> bool` (L532-535)
- @brief Validate an optional credential/identifier token (`pushover-token`, `pushover-user`).
- @details Empty disables the feature; non-empty values must contain no whitespace or control characters.
Complexity: O(length).
- @param text Raw token string.
- @return `true` when empty or composed exclusively of non-whitespace printable characters.
- @satisfies REQ-103

### fn `pub fn parse_debug_sections(text: &str) -> Option<u32>` (L545-566)
- @brief Parse `logging:debug-sections` into a section bitmask.
- @details Accepts `"all"` (every bit in `0..DEBUG_SECTION_TOKENS.len()`) or a non-empty
comma-separated list of unique canonical tokens from `DEBUG_SECTION_TOKENS`.
Rejects empty tokens, unknown sections, duplicates, and `"all"` mixed with other tokens.
Complexity: O(length).
- @param text Raw debug-sections operand.
- @return Bitmask of enabled debug sections, or `None` when invalid.
- @satisfies REQ-111 REQ-112

### fn `pub fn redact_sensitive_config(effective: &Value) -> Value` (L576-592)
- @brief Redact sensitive credential values from an effective configuration projection.
- @details Replaces non-empty `alerting:pushover-token` and `alerting:pushover-user` values
with `"***"` for safe exposure through the unauthenticated REST status document
(REQ-109); empty values remain `""` so unconfigured status stays visible.
Complexity: O(configuration size).
- @param effective Full-schema configuration projection.
- @return Cloned JSON projection with sensitive credentials masked.
- @satisfies REQ-109

- const `pub const CAPTURE: SectionSpec = SectionSpec {` (L596)
- @brief Capture settings stored as schema-validated string operands.
- @satisfies REQ-087 REQ-088 REQ-092 REQ-093 REQ-098
- const `pub const ALERTING: SectionSpec = SectionSpec {` (L640)
- @brief Alerting settings governing threshold monitoring, hysteresis, Pushover, and RS-485 physical alarm.
- @satisfies REQ-099 REQ-100 REQ-101 REQ-103 REQ-106
- const `pub const LOGGING: SectionSpec = SectionSpec {` (L705)
- @brief Diagnostic logging settings controlling lightweight syslog debug output.
- @satisfies REQ-111 REQ-112
- const `pub const AUTO_UPDATE: SectionSpec = SectionSpec {` (L728)
- @brief Automatic live self-update settings for service mode (REQ-134).
- @satisfies REQ-134 REQ-135 REQ-143
- const `pub const SCHEMA: &[SectionSpec] = &[` (L762)
- @brief Canonical configuration schema (DES-010).
- @details Declaration order defines canonical display order: `version_check`,
`http`, `rest`, `capture`, `alerting`, `logging`, and `auto_update`.
Transport constants of the version check stay hardcoded (CTN-008)
and notification colors stay hardcoded in `colors.rs` (REQ-040).
- @satisfies CTN-015 DES-010 REQ-130 REQ-134
### fn `pub fn schema() -> &'static [SectionSpec]` (L774-796)
- @brief Access the canonical configuration schema.
- @return Ordered slice of section descriptors.

### fn `pub fn section(token: &str) -> Option<&'static SectionSpec>` (L787-796)
- @brief Look up one schema section descriptor by canonical token.
- @details Public schema access point (DES-058): cross-module consumers
(renderers, documentation builders) resolve sections through
this function instead of module-private indices; `token`
equals the CLI path token byte for byte (REQ-022). Complexity:
O(number of sections).
- @param token Exact section path token (case-sensitive).
- @return Matching descriptor, or `None` when absent.
- @satisfies DES-010 DES-058

### struct `pub struct ConfigError` `#[derive(Debug, Clone, PartialEq, Eq)]` (L796-799)
- @brief Diagnostic message printed on stderr.

### impl `impl ConfigError` `priv` (L801-810)
- @brief Build one configuration error from a diagnostic message.
- @param message Diagnostic message (English, single line).
- @return Error value carrying `message`.
- fn `pub fn new(message: impl Into<String>) -> Self` (L805-809)
  - @brief Build one configuration error from a diagnostic message.
  - @param message Diagnostic message (English, single line).
  - @return Error value carrying `message`.

### impl `impl fmt::Display for ConfigError` `priv` (L812-818)
- @brief Render the diagnostic message.
- @param f Output formatter.
- @return `fmt::Result` of the formatter.

### fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L816-821)
- @brief Render the diagnostic message.
- @param f Output formatter.
- @return `fmt::Result` of the formatter.

- impl `impl std::error::Error for ConfigError {}` `priv` (L821)
### fn `pub fn config_path(home: &Path) -> PathBuf` (L830-835)
- @brief Resolve the absolute global configuration file path.
- @details Joins the home directory (derived from `$HOME` by the caller,
CTN-008) with `CONFIG_DIR_SEGMENTS` and `CONFIG_FILE_NAME`.
No project-local configuration layer exists. Complexity: O(1).
- @param home Home directory base path.
- @return Absolute path of the global configuration JSON file.
- @satisfies CTN-008 DES-011

### fn `pub fn default_config() -> Value` (L845-868)

### fn `pub fn prune_default_values(payload: &Value) -> Value` (L882-909)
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

### fn `pub fn json_document(value: &Value) -> String` (L920-924)
- @brief Serialize one JSON value as one compact JSON document.
- @details Mirrors the default separators of the reference implementation
(`, ` between members and `: ` after keys), so `--get` output
and the version-check cache keep their established byte layout;
strings use the standard JSON escaping, non-ASCII characters are
emitted literally. Complexity: O(value size).
- @param value JSON value to serialize.
- @return Compact JSON document text.
- @satisfies REQ-016 REQ-021

### fn `fn write_json(value: &Value, text: &mut String)` `priv` (L931-961)
- @brief Recursive worker of `json_document`.
- @details Appends the serialized form of `value` to `text`. Complexity:
O(value size).
- @param value JSON value to serialize.
- @param text Output accumulator, mutated in place.

### fn `pub fn json_type_name(value: &Value) -> &'static str` (L966-974)
- @brief Name the JSON type of one value for diagnostics.
- @param value JSON value to name.
- @return One of `object`, `array`, `string`, `number`, `boolean`, `null`.

### fn `fn quoted(token: &str) -> String` `priv` (L980-982)
- @brief Wrap one token in single quotes for diagnostics.
- @param token Token to quote.
- @return `'<token>'`.

### fn `fn bracketed(tokens: &[&str]) -> String` `priv` (L987-990)
- @brief Render a sorted token list in bracketed form for diagnostics.
- @param tokens Tokens to quote and join.
- @return `['a', 'b']`-shaped list text.

### fn `fn sorted(tokens: &mut Vec<&str>)` `priv` (L994-997)
- @brief Sort and deduplicate a mutable token vector in place.
- @param tokens Token vector to order (byte order, as Python `sorted` for ASCII).

### fn `fn unknown_keys_message(prefix: &str, label: &str, unknown: &[&str]) -> String` `priv` (L1006-1008)
- @brief Build an unknown-key diagnostic.
- @details Absent schema members are valid sparse storage (REQ-053), so
only unknown keys produce mismatch diagnostics.
- @param prefix Message prefix naming the mismatched level.
- @param label Label of the unknown-key clause.
- @param unknown Unknown keys.
- @return Diagnostic naming the unknown keys.

### fn `pub fn validate_config(payload: &Value) -> Result<(), ConfigError>` (L1023-1096)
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

### fn `fn open_temporary(path: &Path) -> io::Result<File>` `priv` (L1105-1111)
- @brief Open the same-directory temporary file used by the atomic write.
- @details `create_new` guarantees exclusivity (never truncates an
existing file); on Unix the file is created with mode `0600`
like `mkstemp`. Complexity: O(1).
- @param path Temporary file path.
- @return Opened write-only file handle.
- @exception io::Error When the file exists or cannot be created.

### fn `fn read_prior_mode(path: &Path) -> Option<u32>` `priv` (L1119-1131)
- @brief Read the permission bits of an existing target file.
- @details On Unix returns the `0o777` mask of the current file mode, or
`None` when the target does not exist; other platforms always
return `None` (no mode preservation).
- @param path Target file path.
- @return Permission bits, or `None`.

### fn `fn apply_prior_mode(temporary_path: &Path, mode: Option<u32>) -> io::Result<()>` `priv` (L1139-1147)
- @brief Apply prior permission bits to the temporary file.
- @details No-op without prior bits or on non-Unix platforms. Complexity: O(1).
- @param temporary_path Temporary file path.
- @param mode Permission bits read by `read_prior_mode`.
- @return `Ok(())` after applying the mode.
- @exception io::Error When the mode cannot be applied.

### fn `fn commit_temporary(mut temporary: File, temporary_path: &Path, target: &Path, text: &str, prior_mode: Option<u32>,) -> io::Result<()>` `priv` (L1160-1173)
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

- const `static TEMPORARY_COUNTER: AtomicU64 = AtomicU64::new(0);` `priv` (L1176)
- @brief Monotonic counter keeping temporary file names unique per process.
### fn `pub fn atomic_write_json(path: &Path, payload: &Value) -> Result<(), ConfigError>` (L1196-1231)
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

### fn `pub fn ensure_bootstrapped(path: &Path) -> Result<(), ConfigError>` (L1245-1260)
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

### fn `pub fn read_payload(path: &Path) -> Result<Value, ConfigError>` (L1269-1280)
- @brief Read and parse the persisted configuration JSON document.
- @details Requires an existing file, reads it as UTF-8 text, and parses
the JSON document; every failure raises without returning a
partial result (REQ-023). Complexity: O(file length).
- @param path Global configuration file path.
- @return Parsed JSON payload.
- @exception ConfigError When the file is absent, unreadable, or malformed JSON.

### fn `pub fn load_strict(path: &Path) -> Result<Value, ConfigError>` (L1294-1298)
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

### fn `pub fn load_display(path: &Path) -> Result<Value, ConfigError>` (L1317-1339)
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

### fn `pub fn effective_config(payload: &Value) -> Value` (L1352-1375)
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

### fn `pub fn version_check_disabled(path: &Path) -> bool` (L1389-1396)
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

### enum `pub enum ConfigPath` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L1402-1412)
- @brief Whole-section path `Section`.
- @brief Parameter path `Section:Parameter`.

### impl `impl ConfigPath` `priv` (L1414-1422)
- @brief Access the owning section descriptor.
- @return Section descriptor of the resolved path.
- fn `pub const fn section(&self) -> &'static SectionSpec` (L1417-1421)
  - @brief Access the owning section descriptor.
  - @return Section descriptor of the resolved path.

### fn `pub fn canonical_path(&self) -> String` (L1426-1433)
- @brief Render the canonical path text.
- @return `Section` or `Section:Parameter`.

### fn `fn valid_sections() -> String` `priv` (L1438-1445)
- @brief Render the comma-separated list of valid section tokens.
- @return Valid sections, or the empty-schema explanation.

### fn `pub fn resolve_path(path: &str) -> Result<ConfigPath, ConfigError>` (L1459-1499)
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

### fn `pub fn get_value<'a>(payload: &'a Value, path: &ConfigPath) -> &'a Value` (L1509-1514)
- @brief Extract the JSON value stored at a resolved path.
- @details Depth 1 yields the section object; depth 2 yields the
parameter value; the caller serializes it with `json_document`.
Complexity: O(1).
- @param payload Validated or schema-shaped configuration payload.
- @param path Resolved path from `resolve_path`.
- @return Reference to the stored value.
- @pre `payload` holds the section and parameter keys of `path`.

### fn `pub fn parse_value(spec: &ParamSpec, raw: &str) -> Result<String, ConfigError>` (L1527-1537)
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

### fn `fn root_mut(payload: &mut Value) -> Result<&mut Map<String, Value>, ConfigError>` `priv` (L1545-1552)
- @brief Borrow the mutable root object of a payload.
- @details Panic-free replacement for `Value` index mutation: a non-object
root yields a `ConfigError` instead of a panic.
- @param payload Payload owning the root object.
- @return Mutable reference to the root object.
- @exception ConfigError When the root is not a JSON object.

### fn `pub fn set_value(payload: &Value, path: &str, raw: &str) -> Result<Value, ConfigError>` (L1571-1601)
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

### fn `pub fn unset_value(payload: &Value, path: &str) -> Result<Value, ConfigError>` (L1617-1636)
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

### fn `pub fn operand_values(args: &[String], flag: &str, minimum: usize, maximum: usize,) -> Result<Vec<String>, ConfigError>` (L1650-1673)

### fn `pub fn usage_examples(flag: &str) -> String` (L1683-1728)
- @brief Build schema-valid usage examples for one configuration flag.
- @details Examples derive from the first schema section so they always
carry complete canonical paths and real schema-valid values
(REQ-022); with an empty schema the generic `<Path>`
placeholder documents that every path is rejected.
Complexity: O(1).
- @param flag Exact flag token (for example `--set`).
- @return ` or `-joined example command operands.

### fn `pub fn fail(error: &ConfigError, err: &mut dyn Write) -> io::Result<i32>` (L1738-1741)
- @brief Report a configuration failure and yield the exit status.
- @details Diagnostics go to the error writer with an `Error:` prefix; the
success writer stays untouched so no partial output exists
(REQ-023). Complexity: O(message length).
- @param error Failure carrying the diagnostic message.
- @param err Writer receiving the diagnostic line.
- @return `Ok(1)` after the write (exit status 1, REQ-023).
- @exception io::Error When the writer fails.

### fn `fn single(operands: Vec<String>) -> String` `priv` (L1746-1748)
- @brief Pop the single operand of a validated one-operand list.
- @param operands Operand list validated to hold exactly one token.
- @return The operand.

### fn `pub fn handle_get(args: &[String], config_file: &Path, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L1766-1786)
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

### fn `pub fn handle_set(args: &[String], config_file: &Path, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L1801-1823)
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

### fn `pub fn handle_unset(args: &[String], config_file: &Path, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L1837-1855)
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

### fn `pub fn handle_print_raw(args: &[String], config_file: &Path, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L1869-1889)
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
|`DEFAULT_REST_HOST`|const|pub|67||
|`DEFAULT_REST_PORT`|const|pub|70||
|`DEFAULT_DATA_DIR`|const|pub|73||
|`PUSHOVER_PRIORITY_ENUM`|const|pub|76||
|`DEBUG_ENABLED_ENUM`|const|pub|79||
|`DEBUG_SECTION_TOKENS`|const|pub|82||
|`AUTO_UPDATE_SECTION_TOKEN`|const|pub|96||
|`AUTO_UPDATE_ENABLED_ENUM`|const|pub|99||
|`DEFAULT_AUTO_UPDATE_ENABLED`|const|pub|102||
|`DEFAULT_AUTO_UPDATE_CHECK_SECONDS`|const|pub|105||
|`MIN_AUTO_UPDATE_CHECK_SECONDS`|const|pub|108||
|`DEFAULT_AUTO_UPDATE_PUSHOVER_PRIORITY`|const|pub|111||
|`MAX_METER_LABEL_CHARS`|const|pub|114||
|`ParamSpec`|struct|pub|121-132|pub struct ParamSpec|
|`ParamSpec`|impl|priv|134-194|impl ParamSpec|
|`ParamSpec.constraints`|fn|pub|138-158|pub fn constraints(&self) -> String|
|`ParamSpec.allowed_values`|fn|pub|162-168|pub fn allowed_values(&self) -> String|
|`ParamSpec.allows`|fn|pub|173-193|pub fn allows(&self, value: &str) -> bool|
|`SectionSpec`|struct|pub|201-208|pub struct SectionSpec|
|`SectionSpec`|impl|priv|210-219|impl SectionSpec|
|`param`|fn|pub|215-223|pub fn param(&self, token: &str) -> Option<&'static Param...|
|`DISABLE_VERSION_CHECK_PARAM`|const|pub|223||
|`VERSION_CHECK_SECTION`|const|pub|232||
|`validate_host`|fn|pub|249-273|pub fn validate_host(text: &str) -> bool|
|`format_endpoint`|fn|pub|283-288|pub fn format_endpoint(host: &str, port: u16) -> String|
|`listen_endpoint`|fn|pub|298-306|pub fn listen_endpoint(schema: &Value, section_token: &st...|
|`endpoints_conflict`|fn|pub|320-345|pub fn endpoints_conflict(http_host: &str, http_port: u16...|
|`HTTP`|const|pub|349||
|`REST`|const|pub|372||
|`ConfiguredMeter`|struct|pub|398-405|pub struct ConfiguredMeter|
|`validate_meter_label`|fn|pub|414-424|pub fn validate_meter_label(raw: &str) -> Option<String>|
|`parse_meters_with_labels`|fn|pub|435-461|pub fn parse_meters_with_labels(text: &str) -> Option<Vec...|
|`parse_meters`|fn|pub|469-472|pub fn parse_meters(text: &str) -> Option<Vec<(std::net::...|
|`parse_device`|fn|pub|481-493|pub fn parse_device(text: &str) -> Option<Option<(std::ne...|
|`validate_data_dir`|fn|pub|502-507|pub fn validate_data_dir(text: &str) -> bool|
|`resolve_data_dir`|fn|pub|516-524|pub fn resolve_data_dir(home: &Path, configured: &str) ->...|
|`validate_optional_token`|fn|pub|532-535|pub fn validate_optional_token(text: &str) -> bool|
|`parse_debug_sections`|fn|pub|545-566|pub fn parse_debug_sections(text: &str) -> Option<u32>|
|`redact_sensitive_config`|fn|pub|576-592|pub fn redact_sensitive_config(effective: &Value) -> Value|
|`CAPTURE`|const|pub|596||
|`ALERTING`|const|pub|640||
|`LOGGING`|const|pub|705||
|`AUTO_UPDATE`|const|pub|728||
|`SCHEMA`|const|pub|762||
|`schema`|fn|pub|774-796|pub fn schema() -> &'static [SectionSpec]|
|`section`|fn|pub|787-796|pub fn section(token: &str) -> Option<&'static SectionSpec>|
|`ConfigError`|struct|pub|796-799|pub struct ConfigError|
|`ConfigError`|impl|priv|801-810|impl ConfigError|
|`ConfigError.new`|fn|pub|805-809|pub fn new(message: impl Into<String>) -> Self|
|`ConfigError`|impl|priv|812-818|impl fmt::Display for ConfigError|
|`fmt`|fn|priv|816-821|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
|`ConfigError`|impl|priv|821|impl std::error::Error for ConfigError {}|
|`config_path`|fn|pub|830-835|pub fn config_path(home: &Path) -> PathBuf|
|`default_config`|fn|pub|845-868|pub fn default_config() -> Value|
|`prune_default_values`|fn|pub|882-909|pub fn prune_default_values(payload: &Value) -> Value|
|`json_document`|fn|pub|920-924|pub fn json_document(value: &Value) -> String|
|`write_json`|fn|priv|931-961|fn write_json(value: &Value, text: &mut String)|
|`json_type_name`|fn|pub|966-974|pub fn json_type_name(value: &Value) -> &'static str|
|`quoted`|fn|priv|980-982|fn quoted(token: &str) -> String|
|`bracketed`|fn|priv|987-990|fn bracketed(tokens: &[&str]) -> String|
|`sorted`|fn|priv|994-997|fn sorted(tokens: &mut Vec<&str>)|
|`unknown_keys_message`|fn|priv|1006-1008|fn unknown_keys_message(prefix: &str, label: &str, unknow...|
|`validate_config`|fn|pub|1023-1096|pub fn validate_config(payload: &Value) -> Result<(), Con...|
|`open_temporary`|fn|priv|1105-1111|fn open_temporary(path: &Path) -> io::Result<File>|
|`read_prior_mode`|fn|priv|1119-1131|fn read_prior_mode(path: &Path) -> Option<u32>|
|`apply_prior_mode`|fn|priv|1139-1147|fn apply_prior_mode(temporary_path: &Path, mode: Option<u...|
|`commit_temporary`|fn|priv|1160-1173|fn commit_temporary(mut temporary: File, temporary_path: ...|
|`TEMPORARY_COUNTER`|const|priv|1176||
|`atomic_write_json`|fn|pub|1196-1231|pub fn atomic_write_json(path: &Path, payload: &Value) ->...|
|`ensure_bootstrapped`|fn|pub|1245-1260|pub fn ensure_bootstrapped(path: &Path) -> Result<(), Con...|
|`read_payload`|fn|pub|1269-1280|pub fn read_payload(path: &Path) -> Result<Value, ConfigE...|
|`load_strict`|fn|pub|1294-1298|pub fn load_strict(path: &Path) -> Result<Value, ConfigEr...|
|`load_display`|fn|pub|1317-1339|pub fn load_display(path: &Path) -> Result<Value, ConfigE...|
|`effective_config`|fn|pub|1352-1375|pub fn effective_config(payload: &Value) -> Value|
|`version_check_disabled`|fn|pub|1389-1396|pub fn version_check_disabled(path: &Path) -> bool|
|`ConfigPath`|enum|pub|1402-1412|pub enum ConfigPath|
|`ConfigPath`|impl|priv|1414-1422|impl ConfigPath|
|`ConfigPath.section`|fn|pub|1417-1421|pub const fn section(&self) -> &'static SectionSpec|
|`canonical_path`|fn|pub|1426-1433|pub fn canonical_path(&self) -> String|
|`valid_sections`|fn|priv|1438-1445|fn valid_sections() -> String|
|`resolve_path`|fn|pub|1459-1499|pub fn resolve_path(path: &str) -> Result<ConfigPath, Con...|
|`get_value`|fn|pub|1509-1514|pub fn get_value<'a>(payload: &'a Value, path: &ConfigPat...|
|`parse_value`|fn|pub|1527-1537|pub fn parse_value(spec: &ParamSpec, raw: &str) -> Result...|
|`root_mut`|fn|priv|1545-1552|fn root_mut(payload: &mut Value) -> Result<&mut Map<Strin...|
|`set_value`|fn|pub|1571-1601|pub fn set_value(payload: &Value, path: &str, raw: &str) ...|
|`unset_value`|fn|pub|1617-1636|pub fn unset_value(payload: &Value, path: &str) -> Result...|
|`operand_values`|fn|pub|1650-1673|pub fn operand_values(args: &[String], flag: &str, minimu...|
|`usage_examples`|fn|pub|1683-1728|pub fn usage_examples(flag: &str) -> String|
|`fail`|fn|pub|1738-1741|pub fn fail(error: &ConfigError, err: &mut dyn Write) -> ...|
|`single`|fn|priv|1746-1748|fn single(operands: Vec<String>) -> String|
|`handle_get`|fn|pub|1766-1786|pub fn handle_get(args: &[String], config_file: &Path, ou...|
|`handle_set`|fn|pub|1801-1823|pub fn handle_set(args: &[String], config_file: &Path, ou...|
|`handle_unset`|fn|pub|1837-1855|pub fn handle_unset(args: &[String], config_file: &Path, ...|
|`handle_print_raw`|fn|pub|1869-1889|pub fn handle_print_raw(args: &[String], config_file: &Pa...|


---

# config_render.rs | Rust | 633L | 30 symbols | 6 imports | 223 comments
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

### fn `pub fn build_info_parameter(section: &SectionSpec, param: &ParamSpec) -> ConfigNode` (L433-488)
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

### fn `pub fn build_print_root(payload: &Value, path: Option<&str>) -> Result<ConfigNode, ConfigError>` (L501-523)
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

### fn `pub fn build_info_root(path: Option<&str>) -> Result<ConfigNode, ConfigError>` (L533-548)
- @brief Build the display root for `--info`.
- @details Same node set as `--print` with documentation headings and
detail formatters; a requested path renders that node as the
unconnected display root with its descendants (REQ-020).
- @param path Raw canonical path, or `None` for the whole schema.
- @return Display root node.
- @exception ConfigError When `config::resolve_path` rejects the path (REQ-022).
- @satisfies REQ-020 REQ-022 DES-058

### fn `fn render_tree_command(args: &[String], flag: &str, config_file: &Path, build: impl Fn(&Value, Option<&str>) -> Result<ConfigNode, ConfigError>,) -> Result<String, ConfigError>` `priv` (L562-573)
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

### fn `pub fn handle_print(args: &[String], config_file: &Path, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L591-604)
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

### fn `pub fn handle_info(args: &[String], config_file: &Path, out: &mut dyn Write, err: &mut dyn Write,) -> io::Result<i32>` (L620-633)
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
|`build_info_parameter`|fn|pub|433-488|pub fn build_info_parameter(section: &SectionSpec, param:...|
|`build_print_root`|fn|pub|501-523|pub fn build_print_root(payload: &Value, path: Option<&st...|
|`build_info_root`|fn|pub|533-548|pub fn build_info_root(path: Option<&str>) -> Result<Conf...|
|`render_tree_command`|fn|priv|562-573|fn render_tree_command(args: &[String], flag: &str, confi...|
|`handle_print`|fn|pub|591-604|pub fn handle_print(args: &[String], config_file: &Path, ...|
|`handle_info`|fn|pub|620-633|pub fn handle_info(args: &[String], config_file: &Path, o...|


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
- `service`: long-running service mode: thread supervisor, lifecycle signals, PID file, syslog, HTTP and REST servers (PRJ-010).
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

# alerting.rs | Rust | 964L | 42 symbols | 10 imports | 190 comments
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
use crate::eastronsdmmonitor::{config, version_check};
```

## Definitions

- const `pub const TICK: Duration = Duration::from_millis(100);` (L37)
- @brief Scheduler sleep tick observing the stop token at least ten times per second (DES-114).
- const `const DISPLAY_REFRESH: Duration = Duration::from_secs(1);` `priv` (L40)
- @brief Board projection refresh cadence keeping live hysteresis countdowns fresh in the UI.
- const `const DEACTIVATE_RETRIES: u32 = 3;` `priv` (L43)
- @brief Maximum bounded attempts to de-energize the physical alarm relay (REQ-108).
- const `const DEACTIVATE_RETRY_DELAY: Duration = Duration::from_millis(250);` `priv` (L46)
- @brief Delay between bounded physical alarm deactivation retries.
### enum `pub enum AlertPhase` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L50-59)
- @brief Combined power is below threshold and alarm is inactive.
- @brief Combined power meets or exceeds threshold; waiting for hysteresis confirmation.

### impl `impl AlertPhase` `priv` (L61-72)
- @brief Canonical lowercase state label exposed in `/api/status` (REQ-102, REQ-109).
- @return One of `"normal"`, `"arming"`, `"armed"`, `"disarming"`.
- fn `pub const fn label(self) -> &'static str` (L65-71)

### fn `pub const fn is_alarm_active(self) -> bool` `#[must_use]` (L77-79)

### enum `pub enum AlertTransition` `#[derive(Debug, Clone, Copy, PartialEq)]` (L84-103)
- @brief No confirmed alarm activation or recovery occurred on this evaluation.
- @brief Alarm confirmed active after holding above threshold for the hysteresis window.

### struct `pub struct AlertStateMachine` `#[derive(Debug, Clone, PartialEq, Eq)]` (L109-118)
- @brief Current FSM state.
- @brief Start epoch of the active intermediate hysteresis countdown (`Arming` or `Disarming`).

### impl `impl Default for AlertStateMachine` `priv` (L120-126)
- @brief Initialize in `AlertPhase::Normal` with no active timers.
- @return Fresh state machine.
- fn `fn default() -> Self` `priv` (L123-125)
  - @brief Initialize in `AlertPhase::Normal` with no active timers.
  - @return Fresh state machine.

### impl `impl AlertStateMachine` `priv` (L128-325)
- @brief Initialize in `AlertPhase::Normal` with no active timers.
- @return Fresh state machine.
- fn `pub const fn new() -> Self` (L132-139)
- fn `pub const fn phase(&self) -> AlertPhase` (L144-146)
- fn `pub const fn armed_since(&self) -> Option<i64>` (L151-153)
- fn `pub const fn last_transition_epoch(&self) -> Option<i64>` (L158-160)
- fn `pub fn hysteresis_elapsed(&self, now_epoch: i64) -> u64` (L167-174)
- fn `pub fn hysteresis_remaining(&self, hysteresis_seconds: u64, now_epoch: i64) -> u64` (L183-190)
- fn `pub fn armed_duration(&self, now_epoch: i64) -> u64` (L197-200)
- fn `pub fn evaluate(&mut self, power_watts: Option<f64>, threshold_watts: f64, hysteresis_seconds: u64, now_epoch: i64,) -> AlertTransition` (L216-324)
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

### struct `struct AlertSettings` `priv` `#[derive(Debug, Clone, PartialEq, Eq)]` (L329-348)
- @brief Evaluation period (REQ-099).
- @brief Threshold in Watts (REQ-100).

### impl `impl AlertSettings` `priv` (L350-417)
- @brief Decode alerting settings from the shared effective configuration.
- @details Complexity: O(1).
- @param context Execution context holding the configuration handle.
- fn `fn load(context: &ServiceContext) -> Result<Self, ServiceError>` `priv` (L356-403)
  - @brief Decode alerting settings from the shared effective configuration.
  - @details Complexity: O(1).
  - @param context Execution context holding the configuration handle.
  - @return Validated `AlertSettings`.
  - @exception ServiceError::Failure On a poisoned lock or malformed schema branch.
- fn `fn pushover_configured(&self) -> bool` `priv` (L407-409)
  - @brief Report whether both Pushover user and token are configured (REQ-104).
  - @return `true` when both fields are non-empty.
- fn `fn alarm_target(&self) -> Option<(SocketAddr, u8, u16)>` `priv` (L413-416)
  - @brief Physical alarm target tuple `(endpoint, unit, coil)` when configured.
  - @return `Some((endpoint, unit, coil))` or `None`.

### struct `struct AlertTelemetry` `priv` `#[derive(Debug, Default)]` (L421-438)
- @brief Last observed combined active power in Watts.
- @brief UTC epoch seconds of the most recent evaluation.

### fn `pub fn format_notification(transition: AlertTransition, threshold_watts: u16, token: &str, user: &str, priority: i8,) -> Option<PushoverMessage>` `#[must_use]` (L452-493)

### fn `fn deactivate_relay_with_retry(bus: &ModbusBus, target: (SocketAddr, u8, u16), logger: &SyslogLogger,) -> Result<(), String>` `priv` (L504-531)
- @brief De-energize one physical RS-485 alarm coil with bounded retries (REQ-108).
- @details Retries up to `DEACTIVATE_RETRIES` times with `DEACTIVATE_RETRY_DELAY`
between failures so a transient RS-485 glitch does not leave the relay stuck ON.
Complexity: O(DEACTIVATE_RETRIES).
- @param bus Shared Modbus RTU bus.
- @param target `(endpoint, unit, coil)` to de-energize.
- @param logger Logger receiving warnings and `DebugSection::Alerting` traces.
- @return `Ok(())` once confirmed OFF; `Err(diagnostic)` if all attempts fail.
- @satisfies REQ-089 REQ-108

### fn `fn activate_relay(bus: &ModbusBus, target: (SocketAddr, u8, u16), logger: &SyslogLogger,) -> Result<(), String>` `priv` (L539-560)
- @brief Energize one physical RS-485 alarm coil over the shared bus (REQ-107).
- @param bus Shared Modbus RTU bus.
- @param target `(endpoint, unit, coil)` to energize.
- @param logger Logger receiving warnings and `DebugSection::Alerting` traces.
- @return `Ok(())` once confirmed ON; `Err(diagnostic)` on transport/framing error.
- @satisfies REQ-089 REQ-107

### fn `fn publish(context: &ServiceContext, settings: &AlertSettings, fsm: &AlertStateMachine, telemetry: &AlertTelemetry, now_epoch: i64,)` `priv` (L570-610)
- @brief Publish the live alerting snapshot onto `ServiceBoard::alerting` (REQ-109).
- @details Complexity: O(1).
- @param context Execution context holding the shared board.
- @param settings Active alerting settings.
- @param fsm Current alerting state machine.
- @param telemetry Latest runtime telemetry.
- @param now_epoch Current UTC epoch seconds.
- @satisfies REQ-109

### struct `pub struct Alerting` (L616-619)
- @brief Pushover notification delivery backend.

### impl `impl Alerting` `priv` (L621-768)
- @brief Build the production alerting runner using `HttpPushoverSender`.
- @return Runner instance.
- fn `pub fn new() -> Self` (L625-629)
- fn `pub fn with_sender(sender: Arc<dyn PushoverSender>) -> Self` (L635-637)
- fn `fn dispatch_pushover(&self, settings: &AlertSettings, transition: AlertTransition, telemetry: &mut AlertTelemetry, logger: &SyslogLogger,)` `priv` (L644-698)
  - @brief Deliver a Pushover notification if configured and record telemetry (REQ-104, REQ-105).
  - @param settings Active alerting settings.
  - @param transition Confirmed alarm transition.
  - @param telemetry Mutable telemetry updated with outcome.
  - @param logger Logger receiving notices, warnings, and `DebugSection::Pushover` traces.
- fn `fn sync_physical_alarm(bus: &ModbusBus, settings: &AlertSettings, desired_active: bool, telemetry: &mut AlertTelemetry, logger: &SyslogLogger,)` `priv` (L709-767)
  - @brief Reconcile the physical RS-485 alarm relay state against the desired alarm state.
  - @details De-energizes any superseded target when settings changed, energizes
the configured target while the alarm is active (retrying on failure),
and de-energizes with bounded retries when the alarm returns to `Normal`.
  - @param bus Shared Modbus RTU bus.
  - @param settings Active alerting settings.
  - @param desired_active Whether the FSM is in an active alarm phase (`Armed`/`Disarming`).
  - @param telemetry Mutable telemetry updated with relay confirmation and errors.
  - @param logger Logger receiving diagnostics.

### impl `impl Default for Alerting` `priv` (L770-776)
- @brief Build the default production alerting runner.
- @return Result of `Alerting::new`.
- fn `fn default() -> Self` `priv` (L773-775)
  - @brief Build the default production alerting runner.
  - @return Result of `Alerting::new`.

### fn `fn sleep_tick(stop: &StopToken)` `priv` (L780-784)
- @brief Observe a sleep interval while polling `stop` at `TICK` resolution (DES-114).
- @param stop Stop token.

### impl `impl Service for Alerting` `priv` (L786-964)
- @brief Monitor combined active power, apply hysteresis, notify, and drive the RS-485 alarm until stopped.
- @details Polls `context.stop` every `TICK` (100 ms, DES-114); reloads
- fn `fn run(&self, context: ServiceContext) -> Result<(), ServiceError>` `priv` (L799-963)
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
|`TICK`|const|pub|37||
|`DISPLAY_REFRESH`|const|priv|40||
|`DEACTIVATE_RETRIES`|const|priv|43||
|`DEACTIVATE_RETRY_DELAY`|const|priv|46||
|`AlertPhase`|enum|pub|50-59|pub enum AlertPhase|
|`AlertPhase`|impl|priv|61-72|impl AlertPhase|
|`AlertPhase.label`|fn|pub|65-71|pub const fn label(self) -> &'static str|
|`is_alarm_active`|fn|pub|77-79|pub const fn is_alarm_active(self) -> bool|
|`AlertTransition`|enum|pub|84-103|pub enum AlertTransition|
|`AlertStateMachine`|struct|pub|109-118|pub struct AlertStateMachine|
|`AlertStateMachine`|impl|priv|120-126|impl Default for AlertStateMachine|
|`AlertStateMachine.default`|fn|priv|123-125|fn default() -> Self|
|`AlertStateMachine`|impl|priv|128-325|impl AlertStateMachine|
|`AlertStateMachine.new`|fn|pub|132-139|pub const fn new() -> Self|
|`AlertStateMachine.phase`|fn|pub|144-146|pub const fn phase(&self) -> AlertPhase|
|`AlertStateMachine.armed_since`|fn|pub|151-153|pub const fn armed_since(&self) -> Option<i64>|
|`AlertStateMachine.last_transition_epoch`|fn|pub|158-160|pub const fn last_transition_epoch(&self) -> Option<i64>|
|`AlertStateMachine.hysteresis_elapsed`|fn|pub|167-174|pub fn hysteresis_elapsed(&self, now_epoch: i64) -> u64|
|`AlertStateMachine.hysteresis_remaining`|fn|pub|183-190|pub fn hysteresis_remaining(&self, hysteresis_seconds: u6...|
|`AlertStateMachine.armed_duration`|fn|pub|197-200|pub fn armed_duration(&self, now_epoch: i64) -> u64|
|`AlertStateMachine.evaluate`|fn|pub|216-324|pub fn evaluate(&mut self, power_watts: Option<f64>, thre...|
|`AlertSettings`|struct|priv|329-348|struct AlertSettings|
|`AlertSettings`|impl|priv|350-417|impl AlertSettings|
|`AlertSettings.load`|fn|priv|356-403|fn load(context: &ServiceContext) -> Result<Self, Service...|
|`AlertSettings.pushover_configured`|fn|priv|407-409|fn pushover_configured(&self) -> bool|
|`AlertSettings.alarm_target`|fn|priv|413-416|fn alarm_target(&self) -> Option<(SocketAddr, u8, u16)>|
|`AlertTelemetry`|struct|priv|421-438|struct AlertTelemetry|
|`format_notification`|fn|pub|452-493|pub fn format_notification(transition: AlertTransition, t...|
|`deactivate_relay_with_retry`|fn|priv|504-531|fn deactivate_relay_with_retry(bus: &ModbusBus, target: (...|
|`activate_relay`|fn|priv|539-560|fn activate_relay(bus: &ModbusBus, target: (SocketAddr, u...|
|`publish`|fn|priv|570-610|fn publish(context: &ServiceContext, settings: &AlertSett...|
|`Alerting`|struct|pub|616-619|pub struct Alerting|
|`Alerting`|impl|priv|621-768|impl Alerting|
|`Alerting.new`|fn|pub|625-629|pub fn new() -> Self|
|`Alerting.with_sender`|fn|pub|635-637|pub fn with_sender(sender: Arc<dyn PushoverSender>) -> Self|
|`Alerting.dispatch_pushover`|fn|priv|644-698|fn dispatch_pushover(&self, settings: &AlertSettings, tra...|
|`Alerting.sync_physical_alarm`|fn|priv|709-767|fn sync_physical_alarm(bus: &ModbusBus, settings: &AlertS...|
|`Alerting`|impl|priv|770-776|impl Default for Alerting|
|`Alerting.default`|fn|priv|773-775|fn default() -> Self|
|`sleep_tick`|fn|priv|780-784|fn sleep_tick(stop: &StopToken)|
|`Alerting`|impl|priv|786-964|impl Service for Alerting|
|`Alerting.run`|fn|priv|799-963|fn run(&self, context: ServiceContext) -> Result<(), Serv...|


---

# auto_update.rs | Rust | 1687L | 81 symbols | 21 imports | 287 comments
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
use super::alerting::AlertPhase;
use super::pushover::{HttpPushoverSender, PushoverMessage, PushoverSender};
use super::syslog::{DebugSection, SyslogLogger};
use crate::eastronsdmmonitor::config;
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
use crate::eastronsdmmonitor::version_check::{self, CRATES_IO_ENDPOINT};
use std::fmt::Write as _;
```

## Definitions

- const `const SHORT_PROGRAM_NAME: &str = "sdm";` `priv` (L56)
- @brief Sibling short-name executable updated alongside the primary binary when present (DES-003, REQ-139).
- const `pub const TARGET_TRIPLE: &str = env!("EASTRON_TARGET_TRIPLE");` (L59)
- @brief Compiled Rust target triple embedded at build time by `build.rs` (DES-135).
- const `pub const PENDING_UPDATE_RELATIVE_PATH: [&str; 3] = [".cache", PROGRAM_NAME, "pending_update.json"];` (L62)
- @brief Relative path segments of the post-restart pending update marker under `$HOME` (REQ-142).
- const `pub const ALLOWED_UPDATE_HOSTS: [&str; 4] = [` (L65)
- @brief Strict HTTPS host allowlist for all auto-update network requests and redirects (REQ-136).
- const `pub const GITHUB_RELEASE_DOWNLOAD_BASE: &str =` (L73)
- @brief GitHub Release download URL base (REQ-136).
- const `pub const TICK: Duration = Duration::from_millis(200);` (L77)
- @brief Scheduler sleep tick observing the stop token at least five times per second (DES-114).
- const `pub const METADATA_TIMEOUT: Duration = Duration::from_secs(10);` (L80)
- @brief Timeout budget for crates.io metadata and `SHA256SUMS` requests.
- const `pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);` (L83)
- @brief Timeout budget for release tarball downloads.
- const `pub const SMOKE_TEST_TIMEOUT: Duration = Duration::from_secs(10);` (L86)
- @brief Timeout budget for each pre-rename smoke-test subprocess invocation (REQ-139).
- const `pub const MAX_METADATA_BYTES: usize = 256 * 1024;` (L89)
- @brief Maximum accepted byte length for crates.io JSON or `SHA256SUMS` text responses.
- const `pub const MAX_ARCHIVE_BYTES: usize = 64 * 1024 * 1024;` (L92)
- @brief Maximum accepted byte length for downloaded release `.tar.gz` archives (64 MiB).
- const `pub const MAX_EXTRACTED_BINARY_BYTES: u64 = 64 * 1024 * 1024;` (L95)
- @brief Maximum accepted byte length for one extracted binary inside the release archive (64 MiB).
- const `pub const MAX_REDIRECTS: usize = 5;` (L98)
- @brief Maximum HTTPS redirects followed when downloading release assets (REQ-136).
- const `pub const INITIAL_BACKOFF_SECONDS: u64 = 60;` (L101)
- @brief Initial exponential backoff delay in seconds after a transient error (REQ-140).
- const `pub const MAX_BACKOFF_SECONDS: u64 = 3600;` (L104)
- @brief Maximum exponential backoff delay in seconds after consecutive transient errors (REQ-140).
### enum `pub enum RestartMode` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L108-113)
- @brief Running under `systemd` (`INVOCATION_ID` present): exit `3` via `SIGUSR2`.
- @brief Running outside `systemd`: clean shutdown followed by safe `CommandExt::exec`.

### impl `impl RestartMode` `priv` (L115-124)
- @brief Canonical lowercase label exposed in `/api/status` and `pending_update.json`.
- @return `"systemd"` or `"exec"`.
- fn `pub const fn label(self) -> &'static str` (L119-123)

### fn `pub fn detect() -> Self` `#[must_use]` (L131-136)

### enum `pub enum UpdateFetchError` `#[derive(Debug, Clone, PartialEq, Eq)]` (L141-154)
- @brief URL rejected by the strict HTTPS host allowlist (REQ-136).
- @brief HTTP 404 Not Found (e.g., release asset not yet uploaded).

### impl `impl fmt::Display for UpdateFetchError` `priv` (L156-169)
- @brief Render a single-line English diagnostic.
- fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L158-168)
  - @brief Render a single-line English diagnostic.

- impl `impl std::error::Error for UpdateFetchError {}` `priv` (L172)
### trait `pub trait UpdateTransport: Send + Sync` (L178-204)
- @brief Download a UTF-8 text resource over HTTPS up to `max_bytes`.
- @param url Target HTTPS URL (must satisfy `validate_https_url`).
- @param max_bytes Maximum accepted byte length.

### fn `fn fetch_text(&self, url: &str, max_bytes: usize, timeout: Duration,) -> Result<String, UpdateFetchError>` `priv` (L185-213)
- @brief Download a UTF-8 text resource over HTTPS up to `max_bytes`.
- @brief Download a binary resource over HTTPS up to `max_bytes`.
- @param url Target HTTPS URL (must satisfy `validate_https_url`).
- @param max_bytes Maximum accepted byte length.
- @param timeout Global request budget.
- @return UTF-8 body string.
- @exception UpdateFetchError On policy rejection, HTTP error, size limit, timeout, or transport failure.

### fn `fn fetch_bytes(&self, url: &str, max_bytes: usize, timeout: Duration,) -> Result<Vec<u8>, UpdateFetchError>` `priv` (L198-213)
- @brief Download a binary resource over HTTPS up to `max_bytes`.
- @brief Validate that a URL uses HTTPS and targets one of `ALLOWED_UPDATE_HOSTS` (REQ-136).
- @param url Target HTTPS URL (must satisfy `validate_https_url`).
- @param max_bytes Maximum accepted byte length.
- @param timeout Global request budget.
- @return Raw response bytes.
- @exception UpdateFetchError On policy rejection, HTTP error, size limit, timeout, or transport failure.

### fn `pub fn validate_https_url(url: &str) -> Result<String, String>` (L213-236)
- @brief Validate that a URL uses HTTPS and targets one of `ALLOWED_UPDATE_HOSTS` (REQ-136).
- @details Rejects non-HTTPS schemes, userinfo (`@`), whitespace, control characters,
non-443 explicit ports, and any host outside `ALLOWED_UPDATE_HOSTS`.
Complexity: O(url length).
- @param url Candidate URL string.
- @return `Ok(lowercase_host)` when allowed, or `Err(reason)` when rejected.
- @satisfies REQ-136

### struct `pub struct HttpUpdateTransport` `#[derive(Debug, Clone)]` (L240-243)
- @brief `User-Agent` header value sent on every request.

### impl `impl HttpUpdateTransport` `priv` (L245-320)
- @brief Construct the production transport carrying the application `User-Agent`.
- @return Configured `HttpUpdateTransport`.
- fn `pub fn new() -> Self` (L249-253)
- fn `fn get_bytes(&self, url: &str, max_bytes: usize, timeout: Duration,) -> Result<Vec<u8>, UpdateFetchError>` `priv` (L262-319)
  - @brief Execute a bounded HTTPS GET following up to `MAX_REDIRECTS` allowlisted redirects.
  - @param url Initial HTTPS URL.
  - @param max_bytes Maximum body length in bytes.
  - @param timeout Global request budget per hop.
  - @return Raw response bytes.
  - @exception UpdateFetchError On allowlist violation, redirect loop, HTTP error, size overflow, timeout, or transport failure.
  - @satisfies REQ-136

### impl `impl Default for HttpUpdateTransport` `priv` (L322-327)
- @brief Construct the default production `HttpUpdateTransport`.
- fn `fn default() -> Self` `priv` (L324-326)
  - @brief Construct the default production `HttpUpdateTransport`.

### impl `impl UpdateTransport for HttpUpdateTransport` `priv` (L329-351)
- @brief Fetch a UTF-8 text payload over allowlisted HTTPS (REQ-136).
- fn `fn fetch_text(&self, url: &str, max_bytes: usize, timeout: Duration,) -> Result<String, UpdateFetchError>` `priv` (L331-340)
  - @brief Fetch a UTF-8 text payload over allowlisted HTTPS (REQ-136).
- fn `fn fetch_bytes(&self, url: &str, max_bytes: usize, timeout: Duration,) -> Result<Vec<u8>, UpdateFetchError>` `priv` (L343-350)
  - @brief Fetch raw binary bytes over allowlisted HTTPS (REQ-136).

### fn `fn classify_ureq_error(error: ureq::Error) -> UpdateFetchError` `priv` (L354-369)
- @brief Map a `ureq` transport error onto `UpdateFetchError`.

### fn `pub fn release_bundle_name(version: &str, target_triple: &str) -> String` `#[must_use]` (L377-379)

### fn `pub fn release_asset_urls(version: &str, target_triple: &str) -> (String, String, String)` `#[must_use]` (L387-393)

### fn `pub fn parse_sha256sums(content: &str, filename: &str) -> Option<String>` `#[must_use]` (L403-425)

### fn `pub fn sha256_hex(bytes: &[u8]) -> String` `#[must_use]` (L433-441)

### fn `pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool` `#[must_use]` (L450-454)

### fn `pub fn check_dir_writable(dir: &Path) -> io::Result<()>` (L462-475)
- @brief Verify write permission in the executable parent directory before downloading (REQ-137).
- @details Creates and immediately removes a unique temporary probe file inside `dir`.
Complexity: O(1).
- @param dir Target directory holding the running executable.
- @return `Ok(())` when writable, or `Err(io::Error)` (`PermissionDenied` suspends updates).
- @satisfies REQ-137

### struct `pub struct StagedBinaries` `#[derive(Debug, Clone, PartialEq, Eq)]` (L479-484)
- @brief Staged path of the primary `eastronsdmmonitor` executable (`0755`, fsynced).
- @brief Optional staged path of the sibling `sdm` executable (`0755`, fsynced).

### impl `impl StagedBinaries` `priv` (L486-494)
- @brief Remove any leftover staged temporary files on error or cancellation.
- fn `pub fn cleanup(&self)` (L488-493)
  - @brief Remove any leftover staged temporary files on error or cancellation.

### fn `pub fn extract_bundle_binaries(archive_bytes: &[u8], bundle_name: &str, dest_dir: &Path,) -> Result<StagedBinaries, String>` (L507-595)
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

### fn `fn write_executable_entry<R: Read>(reader: &mut R, dest_file: &Path) -> Result<(), String>` `priv` (L598-622)
- @brief Stream one tar file entry into `dest_file`, apply mode `0755`, and `fsync` (REQ-138).

### fn `fn run_command_bounded(command: &mut Command, timeout: Duration,) -> Result<(i32, String, String), String>` `priv` (L625-665)
- @brief Execute a command with a bounded timeout, returning `(exit_code, stdout, stderr)`.

### fn `pub fn smoke_test_binary(staged_binary: &Path, expected_version: &str, real_home: &Path,) -> Result<(), String>` (L680-733)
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

### fn `pub fn install_staged_binaries(staged: &StagedBinaries, current_exe: &Path, logger: &SyslogLogger,) -> Result<(), String>` (L746-779)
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

### struct `pub struct PendingUpdateMarker` `#[derive(Debug, Clone, PartialEq, Eq)]` (L783-796)
- @brief Version running before the update.
- @brief Version installed by the update.

### fn `pub fn pending_update_path(home: &Path) -> PathBuf` `#[must_use]` (L803-807)

### fn `pub fn write_pending_update_marker(path: &Path, marker: &PendingUpdateMarker,) -> io::Result<()>` (L816-841)
- @brief Atomically persist the pending-update marker via temp file, `fsync`, and `rename` (REQ-142).
- @details Complexity: O(marker JSON size).
- @param path Target marker file path.
- @param marker Marker payload to write.
- @return `Ok(())` after atomic rename.
- @exception io::Error On directory creation, write, sync, or rename failure.
- @satisfies REQ-142

### fn `pub fn take_pending_update_marker(path: &Path) -> Option<PendingUpdateMarker>` `#[must_use]` (L849-879)

### fn `pub fn compute_backoff_seconds(consecutive_failures: u32) -> u64` `#[must_use]` (L888-896)

### struct `struct AutoUpdateSettings` `priv` `#[derive(Debug, Clone, PartialEq, Eq)]` (L900-913)
- @brief Whether periodic live auto-updating is enabled.
- @brief Check interval (`>= 60` seconds).

### impl `impl AutoUpdateSettings` `priv` (L915-961)
- @brief Decode `auto_update` and Pushover credential settings from shared configuration.
- fn `fn load(context: &ServiceContext) -> Result<Self, ServiceError>` `priv` (L917-955)
  - @brief Decode `auto_update` and Pushover credential settings from shared configuration.
- fn `fn pushover_configured(&self) -> bool` `priv` (L958-960)
  - @brief Report whether both Pushover credentials are configured.

### struct `struct AutoUpdateTelemetry` `priv` `#[derive(Debug, Clone)]` (L965-986)
- @brief Current runner state label (`idle`, `disabled`, `checking`, `downloading`, `verifying`, `deferred`, `restarting`, `suspended`, `error`).
- @brief Latest version observed on crates.io, if checked.

### impl `impl Default for AutoUpdateTelemetry` `priv` (L988-1003)
- fn `fn default() -> Self` `priv` (L989-1002)

### fn `fn publish_telemetry(board: &ServiceBoard, settings: &AutoUpdateSettings, telemetry: &AutoUpdateTelemetry, current_version: &str, target_triple: &str, restart_mode: RestartMode,)` `priv` (L1006-1032)
- @brief Publish live auto-update telemetry onto `ServiceBoard::auto_update` (REQ-135).

- type `pub type RestartCallback = Arc<dyn Fn(&ServiceBoard, RestartMode) + Send + Sync>;` (L1035)
- @brief Callback type triggered when an update is installed and ready to restart the service.
### fn `fn production_restart(board: &ServiceBoard, mode: RestartMode)` `priv` (L1044-1049)
- @brief Default production restart trigger for `auto-update` (REQ-142).
- @details Under `systemd`, sends `SIGUSR2` so the process exits `3` and systemd restarts it.
Outside `systemd`, sets `ServiceBoard::request_exec_restart` and sends `SIGUSR2`
so the main thread stops all runners, drops the PID file, and re-execs safely.
- @param board Shared status board.
- @param mode Detected restart mode.
- @satisfies REQ-142

### struct `pub struct AutoUpdate` (L1055-1074)
- @brief HTTPS transport enforcing the host allowlist (REQ-136).
- @brief Pushover sender for post-restart notifications (REQ-143).

### impl `impl AutoUpdate` `priv` (L1076-1522)
- @brief Build the production `auto-update` runner.
- @return Runner configured with `HttpUpdateTransport`, `HttpPushoverSender`, and `TARGET_TRIPLE`.
- @satisfies DES-113 DES-135
- fn `pub fn new() -> Self` (L1081-1093)
- fn `pub fn for_testing(transport: Arc<dyn UpdateTransport>, pushover: Arc<dyn PushoverSender>, on_restart: RestartCallback, target_triple: impl Into<String>, current_version: impl Into<String>, exe_path: PathBuf, home: PathBuf, restart_mode: RestartMode,) -> Self` (L1107-1128)
- fn `fn resolve_home(&self) -> Option<PathBuf>` `priv` (L1131-1139)
  - @brief Resolve the active `$HOME` directory.
- fn `fn resolve_exe(&self) -> io::Result<PathBuf>` `priv` (L1142-1147)
  - @brief Resolve the active executable path.
- fn `fn resolve_restart_mode(&self) -> RestartMode` `priv` (L1150-1152)
  - @brief Resolve the active restart mode.
- fn `fn handle_post_restart_marker(&self, context: &ServiceContext, settings: &AutoUpdateSettings, home: &Path, telemetry: &mut AutoUpdateTelemetry,)` `priv` (L1159-1224)
- fn `fn perform_update_cycle(&self, context: &ServiceContext, settings: &AutoUpdateSettings, home: &Path, restart_mode: RestartMode, telemetry: &mut AutoUpdateTelemetry,) -> bool` `priv` (L1229-1521)

### impl `impl Default for AutoUpdate` `priv` (L1524-1529)
- @brief Construct the default production `AutoUpdate` runner.
- fn `fn default() -> Self` `priv` (L1526-1528)
  - @brief Construct the default production `AutoUpdate` runner.

### fn `fn record_transient_error(telemetry: &mut AutoUpdateTelemetry, message: String, logger: &SyslogLogger,)` `priv` (L1532-1545)
- @brief Record a transient failure with exponential backoff (REQ-140).

### fn `fn record_failed_version(telemetry: &mut AutoUpdateTelemetry, version: String, message: String, logger: &SyslogLogger,)` `priv` (L1548-1562)
- @brief Record a permanent verification or smoke-test failure to suppress retry loops (REQ-140).

### impl `impl Service for AutoUpdate` `priv` (L1564-1687)
- @brief Execute the `auto-update` runner loop until the stop token is set.
- @details Polls `context.stop` every `TICK` (200 ms, DES-114), processes any
- fn `fn run(&self, context: ServiceContext) -> Result<(), ServiceError>` `priv` (L1576-1686)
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
|`SHORT_PROGRAM_NAME`|const|priv|56||
|`TARGET_TRIPLE`|const|pub|59||
|`PENDING_UPDATE_RELATIVE_PATH`|const|pub|62||
|`ALLOWED_UPDATE_HOSTS`|const|pub|65||
|`GITHUB_RELEASE_DOWNLOAD_BASE`|const|pub|73||
|`TICK`|const|pub|77||
|`METADATA_TIMEOUT`|const|pub|80||
|`DOWNLOAD_TIMEOUT`|const|pub|83||
|`SMOKE_TEST_TIMEOUT`|const|pub|86||
|`MAX_METADATA_BYTES`|const|pub|89||
|`MAX_ARCHIVE_BYTES`|const|pub|92||
|`MAX_EXTRACTED_BINARY_BYTES`|const|pub|95||
|`MAX_REDIRECTS`|const|pub|98||
|`INITIAL_BACKOFF_SECONDS`|const|pub|101||
|`MAX_BACKOFF_SECONDS`|const|pub|104||
|`RestartMode`|enum|pub|108-113|pub enum RestartMode|
|`RestartMode`|impl|priv|115-124|impl RestartMode|
|`RestartMode.label`|fn|pub|119-123|pub const fn label(self) -> &'static str|
|`detect`|fn|pub|131-136|pub fn detect() -> Self|
|`UpdateFetchError`|enum|pub|141-154|pub enum UpdateFetchError|
|`UpdateFetchError`|impl|priv|156-169|impl fmt::Display for UpdateFetchError|
|`UpdateFetchError.fmt`|fn|priv|158-168|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
|`UpdateFetchError`|impl|priv|172|impl std::error::Error for UpdateFetchError {}|
|`UpdateTransport`|trait|pub|178-204|pub trait UpdateTransport: Send + Sync|
|`fetch_text`|fn|priv|185-213|fn fetch_text(&self, url: &str, max_bytes: usize, timeout...|
|`fetch_bytes`|fn|priv|198-213|fn fetch_bytes(&self, url: &str, max_bytes: usize, timeou...|
|`validate_https_url`|fn|pub|213-236|pub fn validate_https_url(url: &str) -> Result<String, St...|
|`HttpUpdateTransport`|struct|pub|240-243|pub struct HttpUpdateTransport|
|`HttpUpdateTransport`|impl|priv|245-320|impl HttpUpdateTransport|
|`HttpUpdateTransport.new`|fn|pub|249-253|pub fn new() -> Self|
|`HttpUpdateTransport.get_bytes`|fn|priv|262-319|fn get_bytes(&self, url: &str, max_bytes: usize, timeout:...|
|`HttpUpdateTransport`|impl|priv|322-327|impl Default for HttpUpdateTransport|
|`HttpUpdateTransport.default`|fn|priv|324-326|fn default() -> Self|
|`HttpUpdateTransport`|impl|priv|329-351|impl UpdateTransport for HttpUpdateTransport|
|`HttpUpdateTransport.fetch_text`|fn|priv|331-340|fn fetch_text(&self, url: &str, max_bytes: usize, timeout...|
|`HttpUpdateTransport.fetch_bytes`|fn|priv|343-350|fn fetch_bytes(&self, url: &str, max_bytes: usize, timeou...|
|`classify_ureq_error`|fn|priv|354-369|fn classify_ureq_error(error: ureq::Error) -> UpdateFetch...|
|`release_bundle_name`|fn|pub|377-379|pub fn release_bundle_name(version: &str, target_triple: ...|
|`release_asset_urls`|fn|pub|387-393|pub fn release_asset_urls(version: &str, target_triple: &...|
|`parse_sha256sums`|fn|pub|403-425|pub fn parse_sha256sums(content: &str, filename: &str) ->...|
|`sha256_hex`|fn|pub|433-441|pub fn sha256_hex(bytes: &[u8]) -> String|
|`verify_sha256`|fn|pub|450-454|pub fn verify_sha256(bytes: &[u8], expected_hex: &str) ->...|
|`check_dir_writable`|fn|pub|462-475|pub fn check_dir_writable(dir: &Path) -> io::Result<()>|
|`StagedBinaries`|struct|pub|479-484|pub struct StagedBinaries|
|`StagedBinaries`|impl|priv|486-494|impl StagedBinaries|
|`StagedBinaries.cleanup`|fn|pub|488-493|pub fn cleanup(&self)|
|`extract_bundle_binaries`|fn|pub|507-595|pub fn extract_bundle_binaries(archive_bytes: &[u8], bund...|
|`write_executable_entry`|fn|priv|598-622|fn write_executable_entry<R: Read>(reader: &mut R, dest_f...|
|`run_command_bounded`|fn|priv|625-665|fn run_command_bounded(command: &mut Command, timeout: Du...|
|`smoke_test_binary`|fn|pub|680-733|pub fn smoke_test_binary(staged_binary: &Path, expected_v...|
|`install_staged_binaries`|fn|pub|746-779|pub fn install_staged_binaries(staged: &StagedBinaries, c...|
|`PendingUpdateMarker`|struct|pub|783-796|pub struct PendingUpdateMarker|
|`pending_update_path`|fn|pub|803-807|pub fn pending_update_path(home: &Path) -> PathBuf|
|`write_pending_update_marker`|fn|pub|816-841|pub fn write_pending_update_marker(path: &Path, marker: &...|
|`take_pending_update_marker`|fn|pub|849-879|pub fn take_pending_update_marker(path: &Path) -> Option<...|
|`compute_backoff_seconds`|fn|pub|888-896|pub fn compute_backoff_seconds(consecutive_failures: u32)...|
|`AutoUpdateSettings`|struct|priv|900-913|struct AutoUpdateSettings|
|`AutoUpdateSettings`|impl|priv|915-961|impl AutoUpdateSettings|
|`AutoUpdateSettings.load`|fn|priv|917-955|fn load(context: &ServiceContext) -> Result<Self, Service...|
|`AutoUpdateSettings.pushover_configured`|fn|priv|958-960|fn pushover_configured(&self) -> bool|
|`AutoUpdateTelemetry`|struct|priv|965-986|struct AutoUpdateTelemetry|
|`AutoUpdateTelemetry`|impl|priv|988-1003|impl Default for AutoUpdateTelemetry|
|`AutoUpdateTelemetry.default`|fn|priv|989-1002|fn default() -> Self|
|`publish_telemetry`|fn|priv|1006-1032|fn publish_telemetry(board: &ServiceBoard, settings: &Aut...|
|`RestartCallback`|type|pub|1035||
|`production_restart`|fn|priv|1044-1049|fn production_restart(board: &ServiceBoard, mode: Restart...|
|`AutoUpdate`|struct|pub|1055-1074|pub struct AutoUpdate|
|`AutoUpdate`|impl|priv|1076-1522|impl AutoUpdate|
|`AutoUpdate.new`|fn|pub|1081-1093|pub fn new() -> Self|
|`AutoUpdate.for_testing`|fn|pub|1107-1128|pub fn for_testing(transport: Arc<dyn UpdateTransport>, p...|
|`AutoUpdate.resolve_home`|fn|priv|1131-1139|fn resolve_home(&self) -> Option<PathBuf>|
|`AutoUpdate.resolve_exe`|fn|priv|1142-1147|fn resolve_exe(&self) -> io::Result<PathBuf>|
|`AutoUpdate.resolve_restart_mode`|fn|priv|1150-1152|fn resolve_restart_mode(&self) -> RestartMode|
|`AutoUpdate.handle_post_restart_marker`|fn|priv|1159-1224|fn handle_post_restart_marker(&self, context: &ServiceCon...|
|`AutoUpdate.perform_update_cycle`|fn|priv|1229-1521|fn perform_update_cycle(&self, context: &ServiceContext, ...|
|`AutoUpdate`|impl|priv|1524-1529|impl Default for AutoUpdate|
|`AutoUpdate.default`|fn|priv|1526-1528|fn default() -> Self|
|`record_transient_error`|fn|priv|1532-1545|fn record_transient_error(telemetry: &mut AutoUpdateTelem...|
|`record_failed_version`|fn|priv|1548-1562|fn record_failed_version(telemetry: &mut AutoUpdateTeleme...|
|`AutoUpdate`|impl|priv|1564-1687|impl Service for AutoUpdate|
|`AutoUpdate.run`|fn|priv|1576-1686|fn run(&self, context: ServiceContext) -> Result<(), Serv...|


---

# bus.rs | Rust | 248L | 16 symbols | 8 imports | 73 comments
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
use super::syslog::{DebugSection, SyslogLogger};
```

## Definitions

- const `pub const CONNECT_TIMEOUT: Duration = Duration::from_millis(650);` (L26)
- @brief Connection timeout for establishing one TCP-to-RS485 gateway session.
- const `pub const WRITE_TIMEOUT: Duration = Duration::from_millis(150);` (L29)
- @brief Write timeout for transmitting one Modbus RTU request frame.
- const `pub const TURNAROUND_DELAY: Duration = Duration::from_millis(20);` (L32)
- @brief Minimum half-duplex RS-485 turn-around silence between consecutive frames on one bus.
### struct `struct EndpointSession` `priv` `#[derive(Debug, Default)]` (L36-41)
- @brief Active persistent TCP stream, or `None` when disconnected.
- @brief Monotonic timestamp of the end of the previous transaction on this bus.

### impl `impl EndpointSession` `priv` (L43-88)
- @brief Ensure an open TCP stream to `endpoint` exists, connecting lazily when absent.
- @details Applies `CONNECT_TIMEOUT`, `WRITE_TIMEOUT`, and `TCP_NODELAY`.
- fn `fn ensure_connected(&mut self, endpoint: SocketAddr, logger: &SyslogLogger,) -> io::Result<&mut TcpStream>` `priv` (L51-69)
  - @brief Ensure an open TCP stream to `endpoint` exists, connecting lazily when absent.
  - @details Applies `CONNECT_TIMEOUT`, `WRITE_TIMEOUT`, and `TCP_NODELAY`.
Complexity: O(1) when already connected.
  - @param endpoint Gateway TCP socket address.
  - @param logger Logger receiving `DebugSection::Modbus` connection traces.
  - @return Mutable reference to the live TCP stream.
  - @exception io::Error When connection or socket configuration fails.
- fn `fn wait_turnaround(&self)` `priv` (L74-81)
- fn `fn disconnect(&mut self)` `priv` (L84-87)
  - @brief Drop the active TCP stream after a framing or transport error.

### struct `pub struct ModbusBus` `#[derive(Debug, Default)]` (L94-97)
- @brief Map from gateway socket address to its serialized session lock.

### impl `impl ModbusBus` `priv` (L99-248)
- @brief Build an empty Modbus bus pool.
- @return Pool with no open sessions.
- fn `pub fn new() -> Self` (L103-105)
- fn `fn endpoint_session(&self, endpoint: SocketAddr) -> io::Result<Arc<Mutex<EndpointSession>>>` `priv` (L112-121)
  - @brief Look up or create the per-endpoint session lock without holding the outer lock across I/O.
  - @details Complexity: O(log endpoints).
  - @param endpoint Gateway socket address.
  - @return Shared session mutex for `endpoint`.
  - @exception io::Error When the outer pool mutex is poisoned.
- fn `pub fn read_metric(&self, endpoint: SocketAddr, unit: u8, register: u16, logger: &SyslogLogger,) -> io::Result<Option<f32>>` (L135-173)
  - @brief Execute one Modbus RTU input-register read (`0x04`) on the shared endpoint session.
  - @details Serializes with any concurrent meter or alarm transaction targeting the
same `endpoint`, connects lazily, enforces `TURNAROUND_DELAY`, and
disconnects the session on any transport or framing error (REQ-089).
Complexity: O(log endpoints) plus one RTU transaction.
  - @param endpoint Gateway TCP socket address.
  - @param unit Modbus slave unit address (1..=247).
  - @param register Input-register address of the quantity.
  - @param logger Logger receiving `DebugSection::Modbus` diagnostic traces.
  - @return `Ok(Some(value))` on finite reading, `Ok(None)` on exception/NaN, or `Err`.
  - @exception io::Error On connect, timeout, framing, CRC, or lock error.
  - @satisfies DES-126 REQ-089 REQ-090 REQ-112
- fn `pub fn write_single_coil(&self, endpoint: SocketAddr, unit: u8, coil: u16, active: bool, logger: &SyslogLogger,) -> io::Result<()>` (L188-228)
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
- fn `pub fn retain_endpoints(&self, active_endpoints: &[SocketAddr])` (L234-238)
  - @brief Retain only endpoints currently referenced by capture or alerting configuration.
  - @details Closes sessions of removed gateways without disturbing endpoints still
shared with another active subsystem. Complexity: O(endpoints).
  - @param active_endpoints Slice of endpoints that must stay open.
- fn `pub fn close_all(&self)` (L243-247)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`CONNECT_TIMEOUT`|const|pub|26||
|`WRITE_TIMEOUT`|const|pub|29||
|`TURNAROUND_DELAY`|const|pub|32||
|`EndpointSession`|struct|priv|36-41|struct EndpointSession|
|`EndpointSession`|impl|priv|43-88|impl EndpointSession|
|`EndpointSession.ensure_connected`|fn|priv|51-69|fn ensure_connected(&mut self, endpoint: SocketAddr, logg...|
|`EndpointSession.wait_turnaround`|fn|priv|74-81|fn wait_turnaround(&self)|
|`EndpointSession.disconnect`|fn|priv|84-87|fn disconnect(&mut self)|
|`ModbusBus`|struct|pub|94-97|pub struct ModbusBus|
|`ModbusBus`|impl|priv|99-248|impl ModbusBus|
|`ModbusBus.new`|fn|pub|103-105|pub fn new() -> Self|
|`ModbusBus.endpoint_session`|fn|priv|112-121|fn endpoint_session(&self, endpoint: SocketAddr) -> io::R...|
|`ModbusBus.read_metric`|fn|pub|135-173|pub fn read_metric(&self, endpoint: SocketAddr, unit: u8,...|
|`ModbusBus.write_single_coil`|fn|pub|188-228|pub fn write_single_coil(&self, endpoint: SocketAddr, uni...|
|`ModbusBus.retain_endpoints`|fn|pub|234-238|pub fn retain_endpoints(&self, active_endpoints: &[Socket...|
|`ModbusBus.close_all`|fn|pub|243-247|pub fn close_all(&self)|


---

# capture.rs | Rust | 436L | 17 symbols | 14 imports | 106 comments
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

### fn `fn acquire(device: Device, bus: &ModbusBus, stop: &StopToken, logger: &SyslogLogger,) -> io::Result<Values>` `priv` (L153-170)
- @brief Acquire the full metric sweep of one device over the shared per-endpoint Modbus bus.
- @details Reads every metric in `METRICS` order through `ModbusBus::read_metric`,
observing `stop` between transactions so an alerting coil write on the
same gateway can interleave between individual frames without waiting
for a whole sweep (REQ-089, DES-126). Complexity: O(metrics) per device.
- @param device Endpoint and unit to read.
- @param bus Shared Modbus RTU bus owning the single TCP session per endpoint.
- @param stop Cooperative stop token of the runner.
- @param logger Logger receiving `DebugSection::Modbus` traces.
- @return Raw values in `METRICS` order; NaN marks an unavailable quantity.
- @exception io::Error `Interrupted` on a requested stop, or the first transaction failure.
- @satisfies DES-126 REQ-089 REQ-091

### fn `fn publish(context: &ServiceContext, meters: &[ConfiguredMeter], history: &History, errors: &BTreeMap<Device, String>,)` `priv` (L187-231)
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

### fn `fn checkpoint_shared(shared: &RwLock<History>, dir: &Path, stop: &StopToken,) -> io::Result<()>` `priv` (L243-265)
- @brief Checkpoint dirty shards from the shared `RwLock<History>` without holding any lock across disk I/O (DES-133).
- @details Takes a brief read lock to clone dirty shards, writes/fsyncs them lock-free,
then takes a brief write lock to mark committed snapshots clean.
Complexity: O(records of dirty shards).
- @param shared Shared history lock.
- @param dir Target history directory.
- @param stop Cooperative stop token observed between shard files.
- @return `Ok(())` when all dirty shards committed cleanly.
- @exception io::Error `Interrupted` on cooperative stop, or I/O error.
- @satisfies DES-114 DES-133 REQ-093

### fn `fn publish_shared(context: &ServiceContext, meters: &[ConfiguredMeter], errors: &BTreeMap<Device, String>,)` `priv` (L271-279)
- @brief Publish the REST projection from the shared `RwLock<History>` under a brief read lock (DES-133).
- @param context Execution context holding the board.
- @param meters Configured meters in order (with optional labels).
- @param errors Last acquisition error per device.

### impl `impl Service for Capture` `priv` (L281-436)
- @brief Restore, expire, poll, publish, and checkpoint until the stop token is set.
- @details Sequence: resolve `capture:data-dir` (default `$HOME/.cache/eastronsdmmonitor`,
- fn `fn run(&self, context: ServiceContext) -> Result<(), ServiceError>` `priv` (L296-435)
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
|`acquire`|fn|priv|153-170|fn acquire(device: Device, bus: &ModbusBus, stop: &StopTo...|
|`publish`|fn|priv|187-231|fn publish(context: &ServiceContext, meters: &[Configured...|
|`checkpoint_shared`|fn|priv|243-265|fn checkpoint_shared(shared: &RwLock<History>, dir: &Path...|
|`publish_shared`|fn|priv|271-279|fn publish_shared(context: &ServiceContext, meters: &[Con...|
|`Capture`|impl|priv|281-436|impl Service for Capture|
|`Capture.run`|fn|priv|296-435|fn run(&self, context: ServiceContext) -> Result<(), Serv...|


---

# history.rs | Rust | 770L | 38 symbols | 10 imports | 190 comments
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
- const `const ACTIVE_POWER_IDX: usize = 2;` `priv` (L52)
- @brief Index of `Active power` (W) inside `METRICS`.
- const `const IMPORTED_ACTIVE_ENERGY_IDX: usize = 8;` `priv` (L55)
- @brief Index of `Imported active energy` (kWh raw -> x1000 Wh) inside `METRICS`.
- const `const TOTAL_ACTIVE_ENERGY_IDX: usize = 12;` `priv` (L58)
- @brief Index of `Total active energy` (kWh raw -> x1000 Wh) inside `METRICS`.
### struct `pub struct DirtyShardSnapshot` `#[derive(Debug, Clone)]` (L62-69)
- @brief Device key of the shard.
- @brief UTC day number of the shard.

### fn `pub fn cutoff(now: i64, months: u16) -> i64` (L80-96)
- @brief Compute the retention cutoff `months` calendar months before `now`.
- @details Subtracts whole UTC calendar months from the civil date of `now`, clamping the day
to the last day of the target month (March 31 minus one month yields February 28
or 29), and preserves the time of day; `months == 0` returns `now`. The target day
is located by binary search over day numbers, so no month-length table exists
(REQ-092). Complexity: O(log days).
- @param now Current UTC epoch seconds.
- @param months Retention width in calendar months.
- @return Epoch seconds of the first instant still inside the window.

### struct `struct Shard` `priv` `#[derive(Default, Debug)]` (L102-107)
- @brief Chronologically ordered samples of the day.
- @brief In-memory content differs from the committed checkpoint.

### struct `pub struct History(BTreeMap<(Device, i64), Shard>)` `#[derive(Default, Debug)]` (L113-589)
- @brief Load every committed shard checkpoint of one directory.
- fn `pub fn load(dir: &Path, stop: &StopToken) -> io::Result<Self>` (L130-183)
- fn `pub fn insert(&mut self, device: Device, sample: Sample)` (L190-198)
  - @brief Insert one acquired sample into its device/day shard.
  - @details Keeps the shard chronologically ordered (binary search, insert after equal
epochs) and marks it dirty. Complexity: O(log records) plus the shift.
  - @param device Device that produced the sample.
  - @param sample Epoch and values to retain.
- fn `pub fn expire(&mut self, cutoff: i64)` (L205-214)
  - @brief Drop every sample older than the retention cutoff.
  - @details Only shards of days at or before the cutoff day can hold expired samples; each
touched shard is marked dirty so the next `save` rewrites or deletes its file
(REQ-092). Complexity: O(discarded samples).
  - @param cutoff First retained instant, as produced by `cutoff`.
- fn `pub fn latest(&self, device: Device) -> Option<&Sample>` (L221-226)
  - @brief Latest retained sample of one device.
  - @details Reverse scan over the day shards of `device`; `None` before the first successful
acquisition or after full expiry. Complexity: O(days of the device).
  - @param device Device to look up.
  - @return The newest sample, or `None` when nothing is retained.
- fn `pub fn save(&mut self, dir: &Path, stop: &StopToken) -> io::Result<()>` (L242-264)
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
- fn `pub fn commit(&mut self, dir: &Path) -> io::Result<()>` (L274-276)
  - @brief Final checkpoint of a run: commit every dirty shard regardless of any stop.
  - @details Equal to `save` with a token that is never stopped, so the last
checkpoint of the capture runner always completes (REQ-093); its
duration is bounded by the dirty shards of one poll period.
Complexity: O(records of dirty shards).
  - @param dir History directory.
  - @return `Ok(())` after every dirty shard is committed.
  - @exception io::Error On directory creation, staging write, fsync, rename, or removal failure.
- fn `pub fn snapshot_dirty_shards(&self) -> Vec<DirtyShardSnapshot>` (L283-293)
- fn `pub fn mark_snapshots_clean(&mut self, committed: &[DirtyShardSnapshot])` (L301-313)
  - @brief Mark previously checkpointed shards clean if untouched by concurrent inserts (DES-133).
  - @details Compares row count and latest sample epoch against the committed snapshot so
any sample inserted while disk I/O was running remains dirty for the next save.
Complexity: O(committed shards).
  - @param committed Snapshots successfully written to disk.
  - @satisfies DES-133
- fn `pub fn available_range(&self) -> (Option<i64>, Option<i64>)` (L320-332)
- fn `pub fn select_bucket_seconds(from_epoch: i64, to_epoch: i64, requested: Option<i64>) -> i64` (L345-368)
- fn `pub fn query_consumption(&self, from_epoch: i64, to_epoch: i64, requested_bucket_seconds: Option<i64>, configured_devices: &[Device],) -> Value` (L380-396)
- fn `pub fn query_consumption_with_labels(&self, from_epoch: i64, to_epoch: i64, requested_bucket_seconds: Option<i64>, configured_meters: &[ConfiguredMeter],) -> Value` (L411-588)

### impl `impl History` `priv` (L115-589)
- @brief Load every committed shard checkpoint of one directory.
- @details A missing directory yields an empty history; any other read failure, a file

### fn `pub fn write_dirty_snapshots(dir: &Path, snapshots: &[DirtyShardSnapshot], stop: &StopToken,) -> (Vec<DirtyShardSnapshot>, Option<io::Error>)` (L600-629)
- @brief Write detached dirty shard snapshots to disk without holding any `History` lock (DES-133).
- @details Observes `stop` between shard files; returns the subset of snapshots that
succeeded before completion or interruption so the caller can mark only those clean.
Complexity: O(records of snapshots).
- @param dir History directory.
- @param snapshots Detached snapshots produced by `History::snapshot_dirty_shards`.
- @param stop Cooperative stop token.
- @return `(committed_snapshots, optional_io_error)`.
- @satisfies DES-114 DES-133 REQ-093

### struct `struct BucketAcc` `priv` `#[derive(Debug, Default, Clone)]` (L633-658)
- @brief Carried-over imported energy (kWh) from the sample immediately preceding this bucket.
- @brief First imported energy (kWh) inside this bucket.

### struct `struct BucketResult` `priv` `#[derive(Debug, Default, Clone, Copy)]` (L662-671)
- @brief Bucket energy consumption in Watt-hours (Wh).
- @brief Mean active power in Watts (W).

### impl `impl BucketAcc` `priv` (L673-719)
- @brief Finalize energy (counter delta or power-integration fallback) and power statistics (REQ-116).
- @param bucket_seconds Width of the bucket in seconds.
- @return Finalized `BucketResult`.
- fn `fn finalize(&self, bucket_seconds: i64) -> BucketResult` `priv` (L677-718)
  - @brief Finalize energy (counter delta or power-integration fallback) and power statistics (REQ-116).
  - @param bucket_seconds Width of the bucket in seconds.
  - @return Finalized `BucketResult`.

### fn `fn finite_f64(value: f32) -> Option<f64>` `priv` (L722-724)
- @brief Convert a finite `f32` measurement to `Some(f64)`, or `None` for NaN/Inf.

### fn `fn round2(value: f64) -> f64` `priv` (L727-729)
- @brief Round a float to two decimal places for compact JSON output.

### fn `fn checkpoint_rows(path: &Path, rows: &[Sample]) -> io::Result<()>` `priv` (L736-748)
- @brief Stream one slice of samples to a staging sibling, fsync it, and rename it over the checkpoint.
- @param path Committed checkpoint path.
- @param rows Ordered samples to write.
- @return `Ok(())` after the atomic rename.
- @exception io::Error On staging creation, write, flush, fsync, or rename failure.

### fn `fn checkpoint(path: &Path, shard: &Shard) -> io::Result<()>` `priv` (L758-770)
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
|`ACTIVE_POWER_IDX`|const|priv|52||
|`IMPORTED_ACTIVE_ENERGY_IDX`|const|priv|55||
|`TOTAL_ACTIVE_ENERGY_IDX`|const|priv|58||
|`DirtyShardSnapshot`|struct|pub|62-69|pub struct DirtyShardSnapshot|
|`cutoff`|fn|pub|80-96|pub fn cutoff(now: i64, months: u16) -> i64|
|`Shard`|struct|priv|102-107|struct Shard|
|`History`|struct|pub|113-589|pub struct History(BTreeMap<(Device, i64), Shard>)|
|`History`|impl|priv|115-589|impl History|
|`History.load`|fn|pub|130-183|pub fn load(dir: &Path, stop: &StopToken) -> io::Result<S...|
|`History.insert`|fn|pub|190-198|pub fn insert(&mut self, device: Device, sample: Sample)|
|`History.expire`|fn|pub|205-214|pub fn expire(&mut self, cutoff: i64)|
|`History.latest`|fn|pub|221-226|pub fn latest(&self, device: Device) -> Option<&Sample>|
|`History.save`|fn|pub|242-264|pub fn save(&mut self, dir: &Path, stop: &StopToken) -> i...|
|`History.commit`|fn|pub|274-276|pub fn commit(&mut self, dir: &Path) -> io::Result<()>|
|`History.snapshot_dirty_shards`|fn|pub|283-293|pub fn snapshot_dirty_shards(&self) -> Vec<DirtyShardSnap...|
|`History.mark_snapshots_clean`|fn|pub|301-313|pub fn mark_snapshots_clean(&mut self, committed: &[Dirty...|
|`History.available_range`|fn|pub|320-332|pub fn available_range(&self) -> (Option<i64>, Option<i64>)|
|`History.select_bucket_seconds`|fn|pub|345-368|pub fn select_bucket_seconds(from_epoch: i64, to_epoch: i...|
|`History.query_consumption`|fn|pub|380-396|pub fn query_consumption(&self, from_epoch: i64, to_epoch...|
|`History.query_consumption_with_labels`|fn|pub|411-588|pub fn query_consumption_with_labels(&self, from_epoch: i...|
|`write_dirty_snapshots`|fn|pub|600-629|pub fn write_dirty_snapshots(dir: &Path, snapshots: &[Dir...|
|`BucketAcc`|struct|priv|633-658|struct BucketAcc|
|`BucketResult`|struct|priv|662-671|struct BucketResult|
|`BucketAcc`|impl|priv|673-719|impl BucketAcc|
|`BucketAcc.finalize`|fn|priv|677-718|fn finalize(&self, bucket_seconds: i64) -> BucketResult|
|`finite_f64`|fn|priv|722-724|fn finite_f64(value: f32) -> Option<f64>|
|`round2`|fn|priv|727-729|fn round2(value: f64) -> f64|
|`checkpoint_rows`|fn|priv|736-748|fn checkpoint_rows(path: &Path, rows: &[Sample]) -> io::R...|
|`checkpoint`|fn|priv|758-770|fn checkpoint(path: &Path, shard: &Shard) -> io::Result<()>|


---

# http.rs | Rust | 694L | 46 symbols | 8 imports | 211 comments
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

### struct `pub struct Response` `#[derive(Debug, Clone, PartialEq, Eq)]` (L150-167)
- @brief Status code.
- @brief Reason phrase matching the status code.

### impl `impl Response` `priv` (L169-186)
- @brief Build a `200 OK` response with `Cache-Control: no-store`.
- @details Complexity: O(body size).
- @param content_type `Content-Type` header value.
- fn `pub fn ok(content_type: &'static str, body: impl Into<Vec<u8>>) -> Self` (L175-185)
  - @brief Build a `200 OK` response with `Cache-Control: no-store`.
  - @details Complexity: O(body size).
  - @param content_type `Content-Type` header value.
  - @param body Response body bytes.
  - @return Response without cross-origin and `Allow` headers.

### fn `pub fn json(value: &Value) -> Self` (L193-198)
- @brief Build a `200 OK` JSON response from one JSON value.
- @details Serializes `value` with the compact serializer of the
configuration subsystem. Complexity: O(value size).
- @param value JSON value to serialize.
- @return Response with `application/json; charset=utf-8`.

### fn `pub fn json_with_status(status: u16, reason: &'static str, value: &Value) -> Self` (L205-212)
- @brief Build a JSON response with a custom HTTP status code and reason phrase.
- @param status HTTP status code.
- @param reason HTTP reason phrase.
- @param value JSON value to serialize.
- @return Response with `application/json; charset=utf-8`.

### fn `pub fn options() -> Self` (L212-223)
- @brief Build a `204 No Content` response for `OPTIONS` preflights.
- @details The response emits neither `Content-Type` nor `Content-Length`.
- @return Empty response.

### fn `pub fn not_found() -> Self` (L227-229)
- @brief Build a `404 Not Found` response.
- @return Response with a plain-text diagnostic body.

### fn `pub fn method_not_allowed() -> Self` (L233-235)
- @brief Build a `405 Method Not Allowed` response carrying the default `Allow` header.
- @return Response with a plain-text diagnostic body and `Allow: GET, HEAD, OPTIONS`.

### fn `pub fn method_not_allowed_with(allow: &'static str) -> Self` (L240-249)
- @brief Build a `405 Method Not Allowed` response with an explicit `Allow` header (REQ-070).
- @param allow Value of the `Allow` header.
- @return Response with status `405` and the provided `Allow` header.

### fn `pub fn bad_request() -> Self` (L249-251)
- @brief Build a `400 Bad Request` response.
- @return Response with a plain-text diagnostic body.

### fn `pub fn bad_request_with(message: impl Into<String>) -> Self` (L256-262)
- @brief Build a `400 Bad Request` response with an explicit diagnostic message.
- @param message Human-readable diagnostic line.
- @return Plain-text `400 Bad Request` response.

### fn `pub fn payload_too_large() -> Self` (L266-269)
- @brief Build a `413 Payload Too Large` response (REQ-070, REQ-114).
- @return Response with status `413` and plain-text body.

### fn `pub fn with_status(mut self, status: u16, reason: &'static str) -> Self` `#[must_use]` (L277-306)

### fn `pub fn with_cache_control(mut self, cache_control: &'static str) -> Self` `#[must_use]` (L287-306)

### fn `pub fn with_header(mut self, name: &'static str, value: impl Into<String>) -> Self` `#[must_use]` (L297-306)

### trait `pub trait Handler: Send + Sync` (L306-311)
- @brief Answer one request.
- @param request Parsed request head and body.
- @return Response to render.

### fn `fn handle(&self, request: &Request) -> Response` `priv` (L310-330)
- @brief Answer one request.
- @brief Runtime parameters of one `serve` loop.
- @param request Parsed request head and body.
- @return Response to render.

### struct `pub struct ServeHooks<'a>` (L315-330)
- @brief Runtime parameters of one `serve` loop.
- @brief Stop token polled between two accept attempts.
- @brief Callback invoked once per accepted connection.
- @details Groups the borrowed callbacks so the loop signature stays fixed.

### enum `pub enum ServeError` `#[derive(Debug, Clone, PartialEq, Eq)]` (L330-335)
- @brief The listener is unusable; the slot must stop and the process restart (REQ-067).
- @brief The accept loop cannot continue; the slot stops without a process restart.

### enum `enum BodyReadError` `priv` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L339-344)
- @brief Missing/invalid `Content-Length`, unsupported `Transfer-Encoding`, or truncated body.
- @brief Declared `Content-Length` exceeds `MAX_REQUEST_BODY_BYTES`.

### fn `pub fn serve(listener: TcpListener, handler: Arc<dyn Handler>, hooks: ServeHooks<'_>,) -> Result<(), ServeError>` (L364-420)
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
- @param hooks Stop token, counters, tick callback, and cross-origin policy.
- @return `Ok(())` when the stop token ended the loop.
- @exception ServeError::Fatal When the non-blocking mode cannot be set.
- @exception ServeError::Failure When the accept or spawn failure streak exceeds `MAX_ACCEPT_FAILURES`.

### fn `fn handle_connection(stream: TcpStream, handler: &dyn Handler, cross_origin: bool,) -> io::Result<()>` `priv` (L433-473)
- @brief Serve one accepted connection on its own thread.
- @details Sets the socket to blocking mode (DES-129), applies the response
write timeout, reads the request head and optional bounded body
under `CONNECTION_TIMEOUT` (REQ-114), parses and routes it,
writes the response, and closes the connection. Complexity:
O(request head + body size).
- @param stream Accepted connection.
- @param handler Handler invoked for routed requests.
- @param cross_origin Whether responses carry the cross-origin header.
- @return `Ok(())` when the response was written or the peer was dropped; `Err` on a local setup failure.
- @satisfies DES-129 REQ-070 REQ-114

### fn `fn read_request_head(stream: &TcpStream, reader: &mut impl BufRead, deadline: Instant,) -> io::Result<Option<Vec<u8>>>` `priv` (L484-519)
- @brief Read one request head up to the blank line under one total deadline (DES-129).
- @details Reads line by line bounded by the remaining `MAX_REQUEST_HEAD_BYTES`
budget and the time left before `deadline`. Complexity: O(head size).
- @param stream Connection whose read timeout follows the remaining budget.
- @param reader Buffered reader over the connection.
- @param deadline Instant after which the incomplete head is abandoned.
- @return `Ok(Some(bytes))` with the head including the blank line, or `Ok(None)`.
- @exception io::Error When a timeout cannot be applied to the connection.
- @satisfies DES-129

### fn `fn read_request_body(stream: &TcpStream, reader: &mut impl BufRead, request: &Request, deadline: Instant,) -> Result<Vec<u8>, BodyReadError>` `priv` (L533-574)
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

### fn `pub fn parse_request(head: &[u8]) -> Result<Request, &'static str>` (L585-595)
- @brief Parse one request head into a `Request`.
- @details Strict grammar: `METHOD SP TARGET SP HTTP/1.0|1.1` request line
with exactly two spaces, header fields shaped `Name: value`
with a non-empty name free of spaces, LF or CRLF line endings.
Complexity: O(head size).
- @param head Request head bytes including the terminating blank line.
- @return Parsed request with an empty body vector.
- @exception `Err(reason)` When the head violates the grammar.
- @satisfies REQ-070 REQ-114

### fn `fn route(request: &Request, handler: &dyn Handler, cross_origin: bool) -> Response` `priv` (L628-644)
- @brief Route one parsed request by method.
- @details `GET`, `HEAD`, `POST`, and `DELETE` reach the handler so each
route enforces its own allowed methods with an accurate `Allow`
header; `OPTIONS` yields `204`; every other method yields `405`
with `Allow`. The cross-origin flag is applied to every produced
response (REQ-076). Complexity: O(handler cost).
- @param request Parsed request.
- @param handler Handler of the server.
- @param cross_origin Whether the response carries the cross-origin header.
- @return Response of the selected branch.

### fn `fn write_response(mut stream: &TcpStream, response: &Response, include_body: bool,) -> io::Result<()>` `priv` (L658-694)
- @brief Write one response and close the connection.
- @details Renders the status line, `Content-Type`, `Content-Length`,
per-response `Cache-Control`, `Connection: close`, optional
`Access-Control-Allow-Origin`, `Allow`, and extra headers, the
blank line, and the body unless `include_body` is `false` (`HEAD`).
A `204` response omits the entity headers. Complexity: O(response
size).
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
|`Response`|struct|pub|150-167|pub struct Response|
|`Response`|impl|priv|169-186|impl Response|
|`Response.ok`|fn|pub|175-185|pub fn ok(content_type: &'static str, body: impl Into<Vec...|
|`json`|fn|pub|193-198|pub fn json(value: &Value) -> Self|
|`json_with_status`|fn|pub|205-212|pub fn json_with_status(status: u16, reason: &'static str...|
|`options`|fn|pub|212-223|pub fn options() -> Self|
|`not_found`|fn|pub|227-229|pub fn not_found() -> Self|
|`method_not_allowed`|fn|pub|233-235|pub fn method_not_allowed() -> Self|
|`method_not_allowed_with`|fn|pub|240-249|pub fn method_not_allowed_with(allow: &'static str) -> Self|
|`bad_request`|fn|pub|249-251|pub fn bad_request() -> Self|
|`bad_request_with`|fn|pub|256-262|pub fn bad_request_with(message: impl Into<String>) -> Self|
|`payload_too_large`|fn|pub|266-269|pub fn payload_too_large() -> Self|
|`with_status`|fn|pub|277-306|pub fn with_status(mut self, status: u16, reason: &'stati...|
|`with_cache_control`|fn|pub|287-306|pub fn with_cache_control(mut self, cache_control: &'stat...|
|`with_header`|fn|pub|297-306|pub fn with_header(mut self, name: &'static str, value: i...|
|`Handler`|trait|pub|306-311|pub trait Handler: Send + Sync|
|`handle`|fn|priv|310-330|fn handle(&self, request: &Request) -> Response|
|`ServeHooks`|struct|pub|315-330|pub struct ServeHooks<'a>|
|`ServeError`|enum|pub|330-335|pub enum ServeError|
|`BodyReadError`|enum|priv|339-344|enum BodyReadError|
|`serve`|fn|pub|364-420|pub fn serve(listener: TcpListener, handler: Arc<dyn Hand...|
|`handle_connection`|fn|priv|433-473|fn handle_connection(stream: TcpStream, handler: &dyn Han...|
|`read_request_head`|fn|priv|484-519|fn read_request_head(stream: &TcpStream, reader: &mut imp...|
|`read_request_body`|fn|priv|533-574|fn read_request_body(stream: &TcpStream, reader: &mut imp...|
|`parse_request`|fn|pub|585-595|pub fn parse_request(head: &[u8]) -> Result<Request, &'st...|
|`route`|fn|priv|628-644|fn route(request: &Request, handler: &dyn Handler, cross_...|
|`write_response`|fn|priv|658-694|fn write_response(mut stream: &TcpStream, response: &Resp...|


---

# lifecycle.rs | Rust | 489L | 18 symbols | 14 imports | 120 comments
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
use crate::eastronsdmmonitor::service::rest_api::{RestApi, REST_LISTEN_ENDPOINT};
use crate::eastronsdmmonitor::service::signal_hub::{SignalEvent, SignalHub};
use crate::eastronsdmmonitor::service::web_app::{WebApp, HTTP_LISTEN_ENDPOINT};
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

### fn `fn run_until_signal(hub: &SignalHub, logger: &Arc<SyslogLogger>, pid_path: &Path, recorded_pid: Option<u32>, started_epoch: i64,) -> (i32, bool)` `priv` `#[cfg(target_os = "linux")]` (L205-271)

### fn `fn event_loop(hub: &SignalHub, logger: &Arc<SyslogLogger>, board: &Arc<ServiceBoard>, configuration: &Arc<RwLock<EffectiveConfig>>, supervisor: &mut Supervisor,) -> i32` `priv` `#[cfg(target_os = "linux")]` (L286-337)

### fn `fn configured_endpoints(configuration: &Arc<RwLock<EffectiveConfig>>) -> (String, String)` `priv` `#[cfg(target_os = "linux")]` (L346-366)

### fn `fn reload_configuration(configuration: &Arc<RwLock<EffectiveConfig>>, logger: &Arc<SyslogLogger>,) -> Vec<SlotId>` `priv` `#[cfg(target_os = "linux")]` (L381-428)

### fn `fn load_effective_configuration(logger: &Arc<SyslogLogger>) -> Result<EffectiveConfig, String>` `priv` `#[cfg(target_os = "linux")]` (L438-459)

### fn `fn runners() -> [Option<Arc<dyn Service>>; 5]` `priv` `#[cfg(target_os = "linux")]` (L466-474)

### fn `fn exit_label(exit: i32) -> &'static str` `priv` `#[must_use]` (L481-488)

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
|`run_until_signal`|fn|priv|205-271|fn run_until_signal(hub: &SignalHub, logger: &Arc<SyslogL...|
|`event_loop`|fn|priv|286-337|fn event_loop(hub: &SignalHub, logger: &Arc<SyslogLogger>...|
|`configured_endpoints`|fn|priv|346-366|fn configured_endpoints(configuration: &Arc<RwLock<Effect...|
|`reload_configuration`|fn|priv|381-428|fn reload_configuration(configuration: &Arc<RwLock<Effect...|
|`load_effective_configuration`|fn|priv|438-459|fn load_effective_configuration(logger: &Arc<SyslogLogger...|
|`runners`|fn|priv|466-474|fn runners() -> [Option<Arc<dyn Service>>; 5]|
|`exit_label`|fn|priv|481-488|fn exit_label(exit: i32) -> &'static str|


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

# mod.rs | Rust | 53L | 0 symbols | 0 imports | 24 comments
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

# pushover.rs | Rust | 169L | 18 symbols | 3 imports | 59 comments
> Path: `src/eastronsdmmonitor/service/pushover.rs`

## Imports
```
use std::time::Duration;
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
```

## Definitions

- const `pub const PUSHOVER_ENDPOINT: &str = "https://api.pushover.net/1/messages.json";` (L19)
- @brief Production Pushover Messages HTTPS API endpoint (REQ-104).
- const `pub const PUSHOVER_TIMEOUT: Duration = Duration::from_secs(5);` (L22)
- @brief Global HTTP timeout bounding every Pushover request (REQ-105).
- const `pub const EMERGENCY_RETRY_SECONDS: u32 = 60;` (L25)
- @brief Retry interval in seconds included for emergency priority (`2`) notifications (REQ-105).
- const `pub const EMERGENCY_EXPIRE_SECONDS: u32 = 3600;` (L28)
- @brief Expiration window in seconds included for emergency priority (`2`) notifications (REQ-105).
### struct `pub struct PushoverMessage` `#[derive(Debug, Clone, PartialEq, Eq)]` (L32-43)
- @brief Pushover application API token.
- @brief Pushover recipient user key.

### fn `pub fn build_form_fields(payload: &PushoverMessage) -> Vec<(&'static str, String)>` `#[must_use]` (L54-65)

### trait `pub trait PushoverSender: Send + Sync` (L73-78)
- @brief Deliver one Pushover notification.
- @param payload Complete notification payload.
- @return `Ok(())` when accepted by Pushover; `Err(reason)` on failure.

### fn `fn send(&self, payload: &PushoverMessage) -> Result<(), String>` `priv` (L77-82)
- @brief Deliver one Pushover notification.
- @brief Blocking HTTPS Pushover sender backed by `ureq`.
- @param payload Complete notification payload.
- @return `Ok(())` when accepted by Pushover; `Err(reason)` on failure.

### struct `pub struct HttpPushoverSender` `#[derive(Debug, Clone, PartialEq, Eq)]` (L82-89)
- @brief Target API URL (production `PUSHOVER_ENDPOINT` or test loopback URL).
- @brief Global request timeout.

### impl `impl HttpPushoverSender` `priv` (L91-126)
- @brief Build the production Pushover sender targeting `PUSHOVER_ENDPOINT`.
- @return Configured HTTPS sender with `PUSHOVER_TIMEOUT`.
- fn `pub fn new() -> Self` (L95-97)
- fn `pub fn with_endpoint(endpoint: impl Into<String>, timeout: Duration) -> Self` (L105-111)
- fn `pub fn endpoint(&self) -> &str` (L116-118)
- fn `pub fn timeout(&self) -> Duration` (L123-125)

### impl `impl Default for HttpPushoverSender` `priv` (L128-134)
- @brief Build the default production Pushover sender.
- @return Result of `HttpPushoverSender::new`.
- fn `fn default() -> Self` `priv` (L131-133)
  - @brief Build the default production Pushover sender.
  - @return Result of `HttpPushoverSender::new`.

### impl `impl PushoverSender for HttpPushoverSender` `priv` (L136-169)
- @brief Submit one notification via HTTP POST form encoding.
- @details Never embeds secret token or user values into returned error
- fn `fn send(&self, payload: &PushoverMessage) -> Result<(), String>` `priv` (L143-168)
  - @brief Submit one notification via HTTP POST form encoding.
  - @details Never embeds secret token or user values into returned error
strings. Complexity: O(message length).
  - @param payload Notification payload.
  - @return `Ok(())` on HTTP 2xx; `Err(diagnostic)` on HTTP error or transport failure.
  - @satisfies REQ-104 REQ-105

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`PUSHOVER_ENDPOINT`|const|pub|19||
|`PUSHOVER_TIMEOUT`|const|pub|22||
|`EMERGENCY_RETRY_SECONDS`|const|pub|25||
|`EMERGENCY_EXPIRE_SECONDS`|const|pub|28||
|`PushoverMessage`|struct|pub|32-43|pub struct PushoverMessage|
|`build_form_fields`|fn|pub|54-65|pub fn build_form_fields(payload: &PushoverMessage) -> Ve...|
|`PushoverSender`|trait|pub|73-78|pub trait PushoverSender: Send + Sync|
|`send`|fn|priv|77-82|fn send(&self, payload: &PushoverMessage) -> Result<(), S...|
|`HttpPushoverSender`|struct|pub|82-89|pub struct HttpPushoverSender|
|`HttpPushoverSender`|impl|priv|91-126|impl HttpPushoverSender|
|`HttpPushoverSender.new`|fn|pub|95-97|pub fn new() -> Self|
|`HttpPushoverSender.with_endpoint`|fn|pub|105-111|pub fn with_endpoint(endpoint: impl Into<String>, timeout...|
|`HttpPushoverSender.endpoint`|fn|pub|116-118|pub fn endpoint(&self) -> &str|
|`HttpPushoverSender.timeout`|fn|pub|123-125|pub fn timeout(&self) -> Duration|
|`HttpPushoverSender`|impl|priv|128-134|impl Default for HttpPushoverSender|
|`HttpPushoverSender.default`|fn|priv|131-133|fn default() -> Self|
|`HttpPushoverSender`|impl|priv|136-169|impl PushoverSender for HttpPushoverSender|
|`HttpPushoverSender.send`|fn|priv|143-168|fn send(&self, payload: &PushoverMessage) -> Result<(), S...|


---

# rest_api.rs | Rust | 533L | 29 symbols | 10 imports | 98 comments
> Path: `src/eastronsdmmonitor/service/rest_api.rs`

## Imports
```
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use serde_json::{json, Value};
use crate::eastronsdmmonitor::config::{self, ConfiguredMeter};
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
use crate::eastronsdmmonitor::service::syslog::{DebugSection, SyslogLogger};
use crate::eastronsdmmonitor::service::system_metrics::SystemSampler;
use crate::eastronsdmmonitor::version_check;
```

## Definitions

- const `pub const REST_LISTEN_ENDPOINT: &str = "127.0.0.1:18081";` (L41)
- @brief Default loopback listen endpoint of the REST service when unconfigured (CTN-015).
- const `pub const STATUS_PATH: &str = "/api/status";` (L44)
- @brief Path of the status document (REQ-071).
- const `pub const HISTORY_PATH: &str = "/api/history";` (L47)
- @brief Path of the historical consumption query endpoint (REQ-115).
- const `pub const PUSH_VAPID_PATH: &str = "/api/push/vapid-public-key";` (L50)
- @brief Path exposing the base64url VAPID public key (REQ-117).
- const `pub const PUSH_SUBSCRIBE_PATH: &str = "/api/push/subscribe";` (L53)
- @brief Path registering a browser Web Push subscription (REQ-117).
- const `pub const PUSH_UNSUBSCRIBE_PATH: &str = "/api/push/unsubscribe";` (L56)
- @brief Path removing a browser Web Push subscription (REQ-117).
- const `pub const PUSH_TEST_PATH: &str = "/api/push/test";` (L59)
- @brief Path triggering a test Web Push alert notification (REQ-117).
- const `const TICK_INTERVAL: Duration = Duration::from_secs(1);` `priv` (L62)
- @brief Delay between two system metrics refreshes (REQ-075).
- const `const DEFAULT_HISTORY_SPAN_SECONDS: i64 = 86_400;` `priv` (L65)
- @brief Default history query span in seconds (`24` hours) when `from` is omitted.
### fn `pub fn rest_port() -> &'static str` `#[must_use]` (L72-84)

### struct `pub struct RestApi` `#[derive(Debug, Clone, Copy, Default)]` (L82-91)
- @brief Build the runner.
- fn `pub fn new() -> Self` (L88-90)
  - @brief Build the runner.
  - @details Complexity: O(1).
  - @return Runner instance.

### impl `impl RestApi` `priv` (L84-91)
- @brief Build the runner.
- @details Complexity: O(1).
- @return Runner instance.

### impl `impl Service for RestApi` `priv` (L93-148)
- @brief Bind the configured REST endpoint and serve until the stop token is set.
- @details Reads the effective `(host, port)` from `context.configuration` via
- fn `fn run(&self, context: ServiceContext) -> Result<(), ServiceError>` `priv` (L106-147)
  - @brief Bind the configured REST endpoint and serve until the stop token is set.
  - @details Reads the effective `(host, port)` from `context.configuration` via
`config::listen_endpoint` (falling back to the CTN-015 default when
unavailable). A bind failure is `ServiceError::Fatal` (REQ-067); the idle
tick refreshes the system sampler through `SystemSampler::refresh`
and records a failure without logging it every second.
Complexity: O(requests) plus O(file size) per tick.
  - @param context Execution context of the current run.
  - @return `Ok(())` after a requested stop.
  - @exception ServiceError::Fatal When the configured REST listen endpoint cannot be bound.
  - @exception ServiceError::Failure When the accept loop cannot continue.
  - @satisfies CTN-015 REQ-067 REQ-071 REQ-075 REQ-076 REQ-131

### struct `pub struct RestHandler` `#[derive(Debug)]` (L152-163)
- @brief Shared status board holding meters, alerting, history, and Web Push manager.
- @brief Shared effective configuration.

### impl `impl RestHandler` `priv` (L165-468)
- @brief Construct a REST handler bound to the shared service state.
- @param board Shared status board.
- @param configuration Shared effective configuration.
- fn `pub fn new(board: Arc<ServiceBoard>, configuration: ConfigHandle, metrics: Arc<Mutex<SystemSampler>>, logger: Arc<SyslogLogger>, pid: u32,) -> Self` (L174-188)
- fn `fn status_document(&self) -> Value` `priv` (L195-202)
- fn `fn application_document(&self) -> Value` `priv` (L207-236)
  - @brief Build the `application` member (REQ-073, REQ-109, REQ-119).
  - @details Complexity: O(configuration size).
  - @return JSON value of the application record.
- fn `fn threads_document(&self) -> Value` `priv` (L242-259)
  - @brief Build the `threads` member (REQ-072).
  - @details One entry per registry slot in registry order. Complexity:
O(number of slots).
  - @return JSON array of the slot records.
- fn `fn time_document(&self) -> Value` `priv` (L264-270)
  - @brief Build the `time` member.
  - @details Complexity: O(1).
  - @return JSON value holding the UTC timestamp and the epoch seconds.
- fn `fn system_document(&self) -> Value` `priv` (L276-299)
  - @brief Build the `system` member (REQ-074).
  - @details Reads the latest published sample; a poisoned sampler
publishes `Null` metrics. Complexity: O(1).
  - @return JSON value of the system metrics.
- fn `fn configured_meters(&self) -> Vec<ConfiguredMeter>` `priv` (L303-313)
  - @brief Resolve configured meter devices and optional labels from the effective configuration.
  - @return Configured `ConfiguredMeter` list (empty if unconfigured or unreadable).
- fn `fn handle_history(&self, request: &Request) -> Response` `priv` (L319-359)
  - @brief Answer `GET /api/history` with bucketed per-meter consumption (REQ-115, REQ-116).
  - @param request Incoming request holding optional `from`, `to`, and `bucket` query parameters.
  - @return JSON history document or `400 Bad Request` on invalid parameters.
  - @satisfies DES-133 REQ-087 REQ-115 REQ-116
- fn `fn handle_push_subscribe(&self, request: &Request) -> Response` `priv` (L365-402)
  - @brief Answer `POST /api/push/subscribe` by validating and storing one Web Push subscription (REQ-117).
  - @param request Incoming POST request containing the browser `PushSubscription` JSON.
  - @return `200 OK` JSON confirmation or `400 Bad Request` on validation failure.
  - @satisfies REQ-117
- fn `fn handle_push_unsubscribe(&self, request: &Request) -> Response` `priv` (L408-431)
  - @brief Answer `POST /api/push/unsubscribe` by removing a subscription endpoint (REQ-117).
  - @param request Incoming POST request containing `{"endpoint": "..."}`.
  - @return `200 OK` JSON result or `400 Bad Request` on invalid JSON.
  - @satisfies REQ-117
- fn `fn handle_push_test(&self, request: &Request) -> Response` `priv` (L437-467)
  - @brief Answer `POST /api/push/test` by sending a live test Web Push notification (REQ-117).
  - @param request Incoming POST request with optional `{"endpoint": "..."}` filter.
  - @return `200 OK` JSON dispatch report.
  - @satisfies REQ-117 REQ-118

### impl `impl http::Handler for RestHandler` `priv` (L470-533)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`REST_LISTEN_ENDPOINT`|const|pub|41||
|`STATUS_PATH`|const|pub|44||
|`HISTORY_PATH`|const|pub|47||
|`PUSH_VAPID_PATH`|const|pub|50||
|`PUSH_SUBSCRIBE_PATH`|const|pub|53||
|`PUSH_UNSUBSCRIBE_PATH`|const|pub|56||
|`PUSH_TEST_PATH`|const|pub|59||
|`TICK_INTERVAL`|const|priv|62||
|`DEFAULT_HISTORY_SPAN_SECONDS`|const|priv|65||
|`rest_port`|fn|pub|72-84|pub fn rest_port() -> &'static str|
|`RestApi`|struct|pub|82-91|pub struct RestApi|
|`RestApi`|impl|priv|84-91|impl RestApi|
|`RestApi.new`|fn|pub|88-90|pub fn new() -> Self|
|`RestApi`|impl|priv|93-148|impl Service for RestApi|
|`RestApi.run`|fn|priv|106-147|fn run(&self, context: ServiceContext) -> Result<(), Serv...|
|`RestHandler`|struct|pub|152-163|pub struct RestHandler|
|`RestHandler`|impl|priv|165-468|impl RestHandler|
|`RestHandler.new`|fn|pub|174-188|pub fn new(board: Arc<ServiceBoard>, configuration: Confi...|
|`RestHandler.status_document`|fn|priv|195-202|fn status_document(&self) -> Value|
|`RestHandler.application_document`|fn|priv|207-236|fn application_document(&self) -> Value|
|`RestHandler.threads_document`|fn|priv|242-259|fn threads_document(&self) -> Value|
|`RestHandler.time_document`|fn|priv|264-270|fn time_document(&self) -> Value|
|`RestHandler.system_document`|fn|priv|276-299|fn system_document(&self) -> Value|
|`RestHandler.configured_meters`|fn|priv|303-313|fn configured_meters(&self) -> Vec<ConfiguredMeter>|
|`RestHandler.handle_history`|fn|priv|319-359|fn handle_history(&self, request: &Request) -> Response|
|`RestHandler.handle_push_subscribe`|fn|priv|365-402|fn handle_push_subscribe(&self, request: &Request) -> Res...|
|`RestHandler.handle_push_unsubscribe`|fn|priv|408-431|fn handle_push_unsubscribe(&self, request: &Request) -> R...|
|`RestHandler.handle_push_test`|fn|priv|437-467|fn handle_push_test(&self, request: &Request) -> Response|
|`RestHandler`|impl|priv|470-533|impl http::Handler for RestHandler|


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

# supervisor.rs | Rust | 881L | 70 symbols | 15 imports | 304 comments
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
use crate::eastronsdmmonitor::service::alerting::AlertPhase;
use crate::eastronsdmmonitor::service::bus::ModbusBus;
use crate::eastronsdmmonitor::service::history::History;
use crate::eastronsdmmonitor::service::syslog::SyslogLogger;
use crate::eastronsdmmonitor::service::system_metrics::SystemSampler;
use crate::eastronsdmmonitor::service::web_push::WebPushManager;
use crate::eastronsdmmonitor::version_check;
```

## Definitions

### enum `pub enum SlotId` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L45-56)
- @brief `http-server`: serves the status application (REQ-068, REQ-069).
- @brief `rest-api`: serves `/api/status` (REQ-071).

### impl `impl SlotId` `priv` (L58-79)
- @brief Every slot in registry order.
- const `pub const ALL: [SlotId; 5] = [` (L60)
  - @brief Every slot in registry order.
- fn `pub const fn id(self) -> &'static str` (L71-78)

### fn `pub const fn name(self) -> &'static str` `#[must_use]` (L84-91)

### fn `pub const fn detail(self) -> &'static str` `#[must_use]` (L97-104)

### fn `pub const fn index(self) -> usize` `#[must_use]` (L110-118)

### enum `pub enum ServiceState` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L123-136)
- @brief Slot declared without runner (DES-113).
- @brief Thread spawned; the runner has not reported `Running` yet.

### impl `impl ServiceState` `priv` (L138-151)
- @brief Lowercase label published in the status document.
- @return State label.
- fn `pub const fn label(self) -> &'static str` (L142-150)

### struct `pub struct ServiceStatus` `#[derive(Debug, Clone, PartialEq, Eq)]` (L156-169)
- @brief Slot identifier.
- @brief Slot display name.

### enum `pub enum ProcessPhase` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L173-186)
- @brief Runner threads are being started.
- @brief Every implemented slot started; the event loop waits.

### impl `impl ProcessPhase` `priv` (L188-201)
- @brief Lowercase label published in the status document.
- @return Phase label.
- fn `pub const fn label(self) -> &'static str` (L192-200)

### struct `pub struct ServiceBoard` `#[derive(Debug)]` (L209-236)
- @brief Read-only REST projection of the latest capture cycle (REQ-095).
- @brief Read-only REST projection of the live alerting state and hysteresis progress (REQ-109).

### impl `impl ServiceBoard` `priv` (L238-426)
- @brief Build the board in the `Starting` phase with every slot `Reserved`.
- @details Complexity: O(number of slots).
- @param started_epoch Epoch seconds of the process start.
- fn `pub fn new(started_epoch: i64) -> Self` (L243-245)
  - @brief Build the board in the `Starting` phase with every slot `Reserved`.
  - @details Complexity: O(number of slots).
  - @param started_epoch Epoch seconds of the process start.
  - @return Board with the initial records.
- fn `pub fn with_web_push(started_epoch: i64, web_push: Arc<WebPushManager>) -> Self` (L253-269)
  - @brief Build the board with an injected `WebPushManager` (for isolated tests).
  - @details Complexity: O(number of slots).
  - @param started_epoch Epoch seconds of the process start.
  - @param web_push Shared Web Push manager.
  - @return Board with the initial records.
  - @satisfies DES-131 DES-133
- fn `pub fn set_alert_phase(&self, phase: AlertPhase)` (L275-279)
  - @brief Publish the live alerting phase for auto-update restart deferral (DES-137, REQ-141).
  - @details No-op on a poisoned lock. Complexity: O(1).
  - @param phase Current `AlertPhase` of the alerting state machine.
  - @satisfies DES-137 REQ-141
- fn `pub fn alert_phase(&self) -> AlertPhase` (L287-292)
- fn `pub fn request_exec_restart(&self)` (L297-299)
  - @brief Request transparent `exec` re-invocation after clean shutdown outside systemd (REQ-142).
  - @details Complexity: O(1).
  - @satisfies REQ-142
- fn `pub fn is_exec_restart_requested(&self) -> bool` (L306-308)
- fn `pub fn set_total_active_power(&self, watts: Option<f64>)` (L313-317)
  - @brief Publish the latest combined active power across all configured meters (REQ-099).
  - @details No-op on a poisoned lock. Complexity: O(1).
  - @param watts Combined active power in Watts, or `None` when any contributor is unavailable.
- fn `pub fn total_active_power(&self) -> Option<f64>` (L323-325)
- fn `fn initial_states() -> Vec<ServiceStatus>` `priv` (L331-343)
  - @brief Build the initial slot records.
  - @details Every slot starts `Reserved` at the process start epoch with
its default detail. Complexity: O(number of slots).
  - @return Records in registry order.
- fn `pub fn set_phase(&self, phase: ProcessPhase)` (L348-352)
  - @brief Publish the process phase.
  - @details No-op on a poisoned lock. Complexity: O(1).
  - @param phase New phase.
- fn `pub fn phase(&self) -> ProcessPhase` (L358-363)
- fn `pub fn set_state(&self, slot: SlotId, state: ServiceState, detail: &str)` (L371-378)
  - @brief Publish the state of one slot.
  - @details Stamps the current epoch; the request counter is preserved.
No-op on a poisoned lock. Complexity: O(1).
  - @param slot Target slot.
  - @param state New state.
  - @param detail New detail text.
- fn `pub fn record_request(&self, slot: SlotId)` (L383-387)
  - @brief Count one served request of one slot.
  - @details No-op on a poisoned lock. Complexity: O(1).
  - @param slot Slot that served the request.
- fn `pub fn record_reload(&self)` (L391-393)
  - @brief Count one completed configuration reload.
  - @details Complexity: O(1).
- fn `pub fn record_soft_restart(&self)` (L397-399)
  - @brief Count one completed soft restart.
  - @details Complexity: O(1).
- fn `pub fn reloads(&self) -> u64` (L404-406)
- fn `pub fn soft_restarts(&self) -> u64` (L411-413)
- fn `pub fn snapshot(&self) -> Vec<ServiceStatus>` (L420-425)

### struct `pub struct StopToken` `#[derive(Debug, Clone, Default)]` (L432-435)
- @brief Shared flag.

### impl `impl StopToken` `priv` (L437-456)
- @brief Build a token that is not stopped.
- @return New token.
- fn `pub fn new() -> Self` (L440-442)
  - @brief Build a token that is not stopped.
  - @return New token.
- fn `pub fn stop(&self)` (L446-448)
  - @brief Request the stop.
  - @details Idempotent; visible to every clone.
- fn `pub fn is_stopped(&self) -> bool` (L453-455)

### struct `pub struct EffectiveConfig` `#[derive(Debug, Clone, PartialEq)]` (L462-469)
- @brief Full-schema configuration projection.
- @brief Source file of the projection.

- type `pub type ConfigHandle = Arc<RwLock<EffectiveConfig>>;` (L472)
- @brief Shared handle of the effective configuration.
### enum `pub enum ServiceError` `#[derive(Debug, Clone, PartialEq, Eq)]` (L476-481)
- @brief The slot is unusable; request the REQ-061 hard restart.
- @brief The slot failed; keep the remaining slots running (REQ-066).

### impl `impl fmt::Display for ServiceError` `priv` (L483-492)
- @brief Render the error text.
- @param f Output formatter.
- @return `fmt::Result` of the formatter.
- fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L487-491)
  - @brief Render the error text.
  - @param f Output formatter.
  - @return `fmt::Result` of the formatter.

### struct `pub struct ServiceContext` `#[derive(Debug, Clone)]` (L500-515)
- @brief Slot executed by the runner.
- @brief Stop token of the current run.

### trait `pub trait Service: Send + Sync` (L521-530)
- @brief Execute the runner loop.
- @details MUST poll `context.stop` at least once per second (DES-114)

### fn `fn run(&self, context: ServiceContext) -> Result<(), ServiceError>` `priv` (L529-536)
- @brief Execute the runner loop.
- @brief Outcome of one `Supervisor::stop_all` execution.
- @details MUST poll `context.stop` at least once per second (DES-114)
and MUST return promptly once it is set.
- @param context Execution context of the current run, consumed by the runner.
- @return `Ok(())` after a requested stop.
- @exception ServiceError::Fatal When the slot cannot serve (REQ-067).
- @exception ServiceError::Failure On any other failure (REQ-066).

### struct `pub struct StopOutcome` `#[derive(Debug, Clone, PartialEq, Eq)]` (L536-541)
- @brief Threads that exited within the grace period.
- @brief Slots whose thread was still alive at the deadline and was joined after it.

### struct `struct RunningService` `priv` `#[derive(Debug)]` (L545-550)
- @brief Stop token handed to the thread.
- @brief Join handle of the thread.

### struct `pub struct Supervisor` (L556-571)
- @brief Shared status board.
- @brief Shared syslog logger.

### impl `impl Supervisor` `priv` (L573-751)
- @brief Build a supervisor over the five registry slots.
- @details Complexity: O(number of slots).
- @param board Shared status board.
- fn `pub fn new(board: Arc<ServiceBoard>, logger: Arc<SyslogLogger>, configuration: ConfigHandle, metrics: Arc<Mutex<SystemSampler>>, runners: [Option<Arc<dyn Service>>; 5],) -> Self` (L582-597)
  - @brief Build a supervisor over the five registry slots.
  - @details Complexity: O(number of slots).
  - @param board Shared status board.
  - @param logger Shared syslog logger.
  - @param configuration Shared effective configuration.
  - @param metrics Shared system metrics sampler.
  - @param runners Runner of every slot in registry order; `None` marks a reserved slot.
  - @return Supervisor with no running thread.
- fn `pub fn with_bus(board: Arc<ServiceBoard>, logger: Arc<SyslogLogger>, configuration: ConfigHandle, metrics: Arc<Mutex<SystemSampler>>, bus: Arc<ModbusBus>, runners: [Option<Arc<dyn Service>>; 5],) -> Self` (L608-625)
  - @brief Build a supervisor over the five registry slots with an explicit shared `ModbusBus`.
  - @details Complexity: O(number of slots).
  - @param board Shared status board.
  - @param logger Shared syslog logger.
  - @param configuration Shared effective configuration.
  - @param metrics Shared system metrics sampler.
  - @param bus Shared TCP-to-RS485 Modbus RTU bus.
  - @param runners Runner of every slot in registry order; `None` marks a reserved slot.
  - @return Supervisor with no running thread.
- fn `pub fn start_all(&mut self)` (L633-635)
- fn `pub fn start_slots(&mut self, slots: &[SlotId])` (L643-647)
  - @brief Start the specified registry slots.
  - @details Starts each listed slot that is not already running; reserved
slots receive the `Reserved` state and already-running slots
stay untouched. Complexity: O(slots.len()) plus thread spawns.
  - @param slots Ordered slice of slots to start.
  - @satisfies REQ-055 REQ-131
- fn `fn start(&mut self, slot: SlotId)` `priv` (L652-685)
  - @brief Start one slot.
  - @details Complexity: O(1) plus the thread spawn.
  - @param slot Slot to start.
- fn `pub fn stop_all(&mut self, grace: Duration) -> StopOutcome` (L693-697)
  - @brief Stop every running slot, joining every runner thread and closing the shared `ModbusBus`.
  - @details Delegates thread shutdown to `stop_slots` over `SlotId::ALL` and
closes all shared Modbus TCP sessions afterwards (REQ-056).
Complexity: O(number of slots) plus the longest runner exit.
  - @param grace Shared deadline of the expected runner exits.
  - @return Threads joined within the grace period and the slots joined after it.
- fn `pub fn stop_slots(&mut self, slots: &[SlotId], grace: Duration) -> StopOutcome` (L710-741)
  - @brief Stop the specified running slots softly, joining every listed runner thread.
  - @details Sets the stop token of every listed running slot and marks each
`Stopping`, then joins each thread under one shared grace deadline
(REQ-056). Leaves unlisted slots and the shared `ModbusBus` untouched
so live listener rebinds do not disrupt `data-capture-monitoring` or
`alerting` (REQ-131). Complexity: O(slots.len()) plus the longest
stopped runner exit.
  - @param slots Slots to stop.
  - @param grace Shared deadline of the expected runner exits.
  - @return Threads joined within the grace period and the slots joined after it.
  - @satisfies REQ-056 REQ-131
- fn `pub fn is_running(&self, slot: SlotId) -> bool` (L748-750)

### fn `fn supervise_runner(runner: Arc<dyn Service>, context: ServiceContext)` `priv` (L763-791)
- @brief Thread body of one runner.
- @details Publishes `Running`, executes `Service::run`, and maps the
outcome onto the board: `Ok` -> `Stopped`; `Failure` -> `Failed`
plus an error log; `Fatal` -> `Failed`, an error log, and a
process-directed `SIGUSR2` (REQ-067). The arming guard
`UnreportedExit` marks `Failed` when the runner panics, because
its drop runs during the unwinding. Complexity: O(runner
lifetime).
- @param runner Shared runner of the slot.
- @param context Execution context of the current run.

### struct `struct UnreportedExit` `priv` `#[derive(Debug)]` (L796-805)
- @brief Board receiving the `Failed` state.
- @brief Logger receiving the error record.

### impl `impl Drop for UnreportedExit` `priv` (L807-819)
- @brief Publish the panic outcome when the guard is still armed.
- fn `fn drop(&mut self)` `priv` (L809-818)
  - @brief Publish the panic outcome when the guard is still armed.

### struct `struct JoinWaiter` `priv` `#[derive(Debug)]` (L827-830)
- @brief Receiver of the completion signal.

### impl `impl JoinWaiter` `priv` (L832-862)
- @brief Start the waiter of one runner thread.
- @details Spawns a detached thread joining `thread`; the runner is joined
- fn `fn start(thread: JoinHandle<()>) -> Self` `priv` (L839-846)
  - @brief Start the waiter of one runner thread.
  - @details Spawns a detached thread joining `thread`; the runner is joined
exactly once, whatever the supervisor decides afterwards.
Complexity: O(1).
  - @param thread Handle of the runner thread, consumed.
  - @return Waiter of the completion.
- fn `fn wait_until(&self, deadline: Instant) -> bool` `priv` (L852-855)
  - @brief Wait for the completion until one deadline.
  - @details Complexity: O(remaining time).
  - @param deadline Instant after which the wait ends without a completion.
  - @return `true` when the thread exited before the deadline.
- fn `fn join(&self)` `priv` (L859-861)
  - @brief Wait for the completion without any bound.
  - @details Complexity: O(exit delay of the runner).

### fn `pub(crate) fn request_hard_restart()` `#[cfg(unix)]` (L869-875)

- fn `pub(crate) fn request_hard_restart() {}` (L881)
## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`SlotId`|enum|pub|45-56|pub enum SlotId|
|`SlotId`|impl|priv|58-79|impl SlotId|
|`SlotId.ALL`|const|pub|60||
|`SlotId.id`|fn|pub|71-78|pub const fn id(self) -> &'static str|
|`name`|fn|pub|84-91|pub const fn name(self) -> &'static str|
|`detail`|fn|pub|97-104|pub const fn detail(self) -> &'static str|
|`index`|fn|pub|110-118|pub const fn index(self) -> usize|
|`ServiceState`|enum|pub|123-136|pub enum ServiceState|
|`ServiceState`|impl|priv|138-151|impl ServiceState|
|`ServiceState.label`|fn|pub|142-150|pub const fn label(self) -> &'static str|
|`ServiceStatus`|struct|pub|156-169|pub struct ServiceStatus|
|`ProcessPhase`|enum|pub|173-186|pub enum ProcessPhase|
|`ProcessPhase`|impl|priv|188-201|impl ProcessPhase|
|`ProcessPhase.label`|fn|pub|192-200|pub const fn label(self) -> &'static str|
|`ServiceBoard`|struct|pub|209-236|pub struct ServiceBoard|
|`ServiceBoard`|impl|priv|238-426|impl ServiceBoard|
|`ServiceBoard.new`|fn|pub|243-245|pub fn new(started_epoch: i64) -> Self|
|`ServiceBoard.with_web_push`|fn|pub|253-269|pub fn with_web_push(started_epoch: i64, web_push: Arc<We...|
|`ServiceBoard.set_alert_phase`|fn|pub|275-279|pub fn set_alert_phase(&self, phase: AlertPhase)|
|`ServiceBoard.alert_phase`|fn|pub|287-292|pub fn alert_phase(&self) -> AlertPhase|
|`ServiceBoard.request_exec_restart`|fn|pub|297-299|pub fn request_exec_restart(&self)|
|`ServiceBoard.is_exec_restart_requested`|fn|pub|306-308|pub fn is_exec_restart_requested(&self) -> bool|
|`ServiceBoard.set_total_active_power`|fn|pub|313-317|pub fn set_total_active_power(&self, watts: Option<f64>)|
|`ServiceBoard.total_active_power`|fn|pub|323-325|pub fn total_active_power(&self) -> Option<f64>|
|`ServiceBoard.initial_states`|fn|priv|331-343|fn initial_states() -> Vec<ServiceStatus>|
|`ServiceBoard.set_phase`|fn|pub|348-352|pub fn set_phase(&self, phase: ProcessPhase)|
|`ServiceBoard.phase`|fn|pub|358-363|pub fn phase(&self) -> ProcessPhase|
|`ServiceBoard.set_state`|fn|pub|371-378|pub fn set_state(&self, slot: SlotId, state: ServiceState...|
|`ServiceBoard.record_request`|fn|pub|383-387|pub fn record_request(&self, slot: SlotId)|
|`ServiceBoard.record_reload`|fn|pub|391-393|pub fn record_reload(&self)|
|`ServiceBoard.record_soft_restart`|fn|pub|397-399|pub fn record_soft_restart(&self)|
|`ServiceBoard.reloads`|fn|pub|404-406|pub fn reloads(&self) -> u64|
|`ServiceBoard.soft_restarts`|fn|pub|411-413|pub fn soft_restarts(&self) -> u64|
|`ServiceBoard.snapshot`|fn|pub|420-425|pub fn snapshot(&self) -> Vec<ServiceStatus>|
|`StopToken`|struct|pub|432-435|pub struct StopToken|
|`StopToken`|impl|priv|437-456|impl StopToken|
|`StopToken.new`|fn|pub|440-442|pub fn new() -> Self|
|`StopToken.stop`|fn|pub|446-448|pub fn stop(&self)|
|`StopToken.is_stopped`|fn|pub|453-455|pub fn is_stopped(&self) -> bool|
|`EffectiveConfig`|struct|pub|462-469|pub struct EffectiveConfig|
|`ConfigHandle`|type|pub|472||
|`ServiceError`|enum|pub|476-481|pub enum ServiceError|
|`ServiceError`|impl|priv|483-492|impl fmt::Display for ServiceError|
|`ServiceError.fmt`|fn|priv|487-491|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
|`ServiceContext`|struct|pub|500-515|pub struct ServiceContext|
|`Service`|trait|pub|521-530|pub trait Service: Send + Sync|
|`run`|fn|priv|529-536|fn run(&self, context: ServiceContext) -> Result<(), Serv...|
|`StopOutcome`|struct|pub|536-541|pub struct StopOutcome|
|`RunningService`|struct|priv|545-550|struct RunningService|
|`Supervisor`|struct|pub|556-571|pub struct Supervisor|
|`Supervisor`|impl|priv|573-751|impl Supervisor|
|`Supervisor.new`|fn|pub|582-597|pub fn new(board: Arc<ServiceBoard>, logger: Arc<SyslogLo...|
|`Supervisor.with_bus`|fn|pub|608-625|pub fn with_bus(board: Arc<ServiceBoard>, logger: Arc<Sys...|
|`Supervisor.start_all`|fn|pub|633-635|pub fn start_all(&mut self)|
|`Supervisor.start_slots`|fn|pub|643-647|pub fn start_slots(&mut self, slots: &[SlotId])|
|`Supervisor.start`|fn|priv|652-685|fn start(&mut self, slot: SlotId)|
|`Supervisor.stop_all`|fn|pub|693-697|pub fn stop_all(&mut self, grace: Duration) -> StopOutcome|
|`Supervisor.stop_slots`|fn|pub|710-741|pub fn stop_slots(&mut self, slots: &[SlotId], grace: Dur...|
|`Supervisor.is_running`|fn|pub|748-750|pub fn is_running(&self, slot: SlotId) -> bool|
|`supervise_runner`|fn|priv|763-791|fn supervise_runner(runner: Arc<dyn Service>, context: Se...|
|`UnreportedExit`|struct|priv|796-805|struct UnreportedExit|
|`UnreportedExit`|impl|priv|807-819|impl Drop for UnreportedExit|
|`UnreportedExit.drop`|fn|priv|809-818|fn drop(&mut self)|
|`JoinWaiter`|struct|priv|827-830|struct JoinWaiter|
|`JoinWaiter`|impl|priv|832-862|impl JoinWaiter|
|`JoinWaiter.start`|fn|priv|839-846|fn start(thread: JoinHandle<()>) -> Self|
|`JoinWaiter.wait_until`|fn|priv|852-855|fn wait_until(&self, deadline: Instant) -> bool|
|`JoinWaiter.join`|fn|priv|859-861|fn join(&self)|
|`request_hard_restart`|fn|pub|869-875|pub(crate) fn request_hard_restart()|
|`request_hard_restart`|fn|pub|881|pub(crate) fn request_hard_restart() {}|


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

# app.js | JavaScript | 2759L | 89 symbols | 0 imports | 81 comments
> Path: `src/eastronsdmmonitor/service/web/app.js`
- @brief Reverse-proxy-ready, multi-device PWA status application for Eastron SDM Monitor.
- @details Uses strictly relative same-origin endpoints (`./api/*`, `./sw.js`) with
`credentials: "same-origin"` so nginx can terminate TLS and authentication at root
or any subpath (REQ-069, REQ-077, REQ-120). Detects desktop, tablet (including
iPadOS), and mobile/iPhone runtimes (REQ-121), renders a 270-degree pressure-gauge
analog power dial with green/yellow/red arcs and peak-hold (REQ-124), renders an
interactive stacked historical consumption bar chart with variable window, scale
switching, legend filtering, and brush/wheel/button zoom (REQ-125 to REQ-127), and
manages Service Worker registration and RFC 8291/8292 Web Push subscriptions
(REQ-110, REQ-122, REQ-123). Automatically detects browser light/dark
`prefers-color-scheme` with reactive live updates and renders a conditional
dark-theme fallback toggle (enabled by default) only when automatic detection is
unavailable (REQ-128, REQ-129). Complexity: O(buckets x devices) per chart render.
- @satisfies DES-119 REQ-069 REQ-077 REQ-096 REQ-097 REQ-110 REQ-120 REQ-121 REQ-122 REQ-123 REQ-124 REQ-125 REQ-126 REQ-127 REQ-128 REQ-129 REQ-132 REQ-133

## Definitions

- const `const STATUS_URL = "./api/status";` (L21)
- const `const HISTORY_URL = "./api/history";` (L22)
- const `const PUSH_VAPID_URL = "./api/push/vapid-public-key";` (L23)
- const `const PUSH_SUBSCRIBE_URL = "./api/push/subscribe";` (L24)
- const `const PUSH_UNSUBSCRIBE_URL = "./api/push/unsubscribe";` (L25)
- const `const PUSH_TEST_URL = "./api/push/test";` (L26)
- const `const SW_URL = "./sw.js";` (L27)
- const `const POLL_INTERVAL_MS = 2000;` (L29)
- const `const CLOCK_INTERVAL_MS = 1000;` (L30)
- const `const HISTORY_REFRESH_MS = 30000;` (L31)
- const `const MIN_ZOOM_SPAN_SECONDS = 60;` (L32)
- const `const MAX_ZOOM_SPAN_SECONDS = 366 * 86400;` (L33)
- const `const DEFAULT_THRESHOLD_WATTS = 4200;` (L34)
- const `const WARNING_MARGIN_RATIO = 0.8;` (L35)
- const `const GAUGE_START_DEG = -135;` (L36)
- const `const GAUGE_END_DEG = 135;` (L37)
- const `const GAUGE_SPAN_DEG = GAUGE_END_DEG - GAUGE_START_DEG;` (L38)
- const `const SVG_NS = "http://www.w3.org/2000/svg";` (L39)
- const `const IOS_DISMISS_STORAGE_KEY = "eastronsdm_ios_install_dismissed";` (L40)
- const `const THEME_FALLBACK_STORAGE_KEY = "eastronsdm_fallback_dark_theme";` (L41)
- const `const THEME_PALETTES = Object.freeze({` (L48)
- @brief Theme-aware color palettes for PWA metadata, analog gauge SVGs, and stacked history charts (REQ-128).
- @details Defines WCAG-AA dark and light palettes synchronized with CSS custom properties in `styles.css`.
- @satisfies REQ-128
### fn `function getThemePalette(theme)` (L248-251)
- @brief Return the SVG and metadata palette matching the requested theme (REQ-128).
- @details Maps `"light"` to `THEME_PALETTES.light` and all other values to `THEME_PALETTES.dark`.
Complexity: O(1). Side effects: none.
- @param {string} [theme] Target theme name (`"light"` or `"dark"`, defaults to `appState.theme`).
- @return {object} Immutable theme palette object.
- @satisfies REQ-128

### fn `function detectThemePreference(env)` (L264-310)
- @brief Detect browser `prefers-color-scheme` or resolve the conditional dark-theme fallback (REQ-128, REQ-129).
- @details Treats automatic detection as available only when `matchMedia` executes without throwing
and at least one of `(prefers-color-scheme: dark)` or `(prefers-color-scheme: light)`
matches with `media !== "not all"`. When unavailable, enters manual fallback mode,
reading `THEME_FALLBACK_STORAGE_KEY` from `localStorage` on a best-effort basis and
defaulting to `"dark"` (dark flag enabled). Complexity: O(1). Side effects: none.
- @param {object} [env] Optional `{ matchMedia, storage }` override for deterministic unit testing.
- @return {{theme: string, mode: string, autoSupported: boolean}} Resolved theme state.
- @satisfies REQ-128 REQ-129

### fn `const queryMedia = (query) => (hasEnvMatchMedia ? source.matchMedia(query) : window.matchMedia(query))` (L273-284)

### fn `function applyTheme(theme, mode, options)` (L325-358)
- @brief Apply the active theme to root attributes, PWA metadata, fallback toggle visibility, and SVG views (REQ-128, REQ-129).
- @details Sets `data-theme` and `data-theme-mode` on `document.documentElement`, synchronizes
`meta[name="theme-color"]` and `meta[name="color-scheme"]`, shows `#theme-toggle-wrap`
only when `mode === "manual"`, reflects dark state on `#theme-dark-toggle`, and
re-renders the SVG power gauge and historical chart unless `options.rerender === false`.
Complexity: O(1) plus SVG render cost. Side effects: mutates DOM and `appState`.
- @param {string} theme Target theme (`"light"` or `"dark"`).
- @param {string} [mode] Theme mode (`"auto"` or `"manual"`, defaults to `appState.themeMode`).
- @param {object} [options] Optional `{ rerender }` control flag.
- @return {{theme: string, mode: string, palette: object}} Applied theme snapshot.
- @satisfies REQ-128 REQ-129

### fn `function initTheme()` (L369-399)
- @brief Initialize automatic theme detection with reactive media listeners or conditional dark-theme fallback (REQ-128, REQ-129).
- @details Runs initial detection via `detectThemePreference()`, applies root attributes and
metadata prior to initial SVG rendering, and registers `change` listeners (with legacy
`addListener` fallback) on `prefers-color-scheme` queries when automatic detection is
available. Complexity: O(1). Side effects: updates DOM theme state and binds listeners.
- @return {{theme: string, mode: string, autoSupported: boolean}} Initial detected theme state.
- @satisfies REQ-128 REQ-129

### fn `const handleChange = () =>` (L374-379)

### fn `const bindMediaListener = (query) =>` (L380-394)

### fn `function detectDeviceProfile(env)` (L407-483)
- @brief Classify client device type, OS (including iPadOS), PWA standalone mode, orientation, and input mode (REQ-121).
- @param {object} [env] Optional environment override for deterministic unit testing.
- @return {object} Device profile `{ deviceType, os, standalone, orientation, inputMode, label }`.
- @satisfies REQ-121

### fn `const safeQueryMatches = (query) =>` (L418-428)

### fn `function syncIosInstallGuidance(profile)` (L493-501)
- @brief Synchronize inline iOS Home-Screen install guidance controls inside `#push-controls` (REQ-110, REQ-122).
- @details Shows the inline install steps and "How to Install" button exclusively when running
in non-standalone iOS Safari so users see why Push is disabled even if the top banner
was dismissed or scrolled out of view. Complexity: O(1).
- @param {object} profile Output of `detectDeviceProfile`.
- @satisfies REQ-110 REQ-122

### fn `function applyDeviceProfile(profile)` (L508-529)
- @brief Apply the detected device profile to `document.documentElement`, header badge, and iOS install guides (REQ-121, REQ-122).
- @param {object} profile Output of `detectDeviceProfile`.
- @satisfies REQ-121 REQ-122

### fn `function computeGaugeMaxScale(thresholdWatts)` (L536-550)
- @brief Round a power ceiling up to a clean pressure-gauge full-scale step (`>= 1.35 * threshold`) (REQ-124).
- @param {number} thresholdWatts Alert threshold in Watts.
- @return {number} Clean positive dial maximum in Watts.

### fn `function computeGaugeModel(watts, thresholdWatts, options)` (L560-635)
- @brief Compute the complete geometric and semantic model of the 270-degree analog pressure gauge (REQ-124).
- @param {number|null|undefined} watts Current combined active power in Watts.
- @param {number|null|undefined} thresholdWatts Alert threshold in Watts.
- @param {object} [options] Optional `{ peakWatts, warningRatio, alertState }`.
- @return {object} Pure gauge model used by SVG rendering and deterministic unit tests.
- @satisfies REQ-124

### fn `const valueToAngle = (value) =>` (L572-575)

### fn `function polarToCartesian(cx, cy, radius, angleDeg)` (L645-651)
- @brief Convert polar coordinates (0 deg = 12 o'clock, clockwise positive) to SVG Cartesian coordinates.
- @param {number} cx Center X.
- @param {number} cy Center Y.
- @param {number} radius Circle radius.
- @param {number} angleDeg Angle in degrees.
- @return {{x: number, y: number}} Point coordinates.

### fn `function describeArc(cx, cy, radius, startDeg, endDeg)` (L662-667)
- @brief Build an SVG arc path string between two angles in degrees.
- @param {number} cx Center X.
- @param {number} cy Center Y.
- @param {number} radius Arc radius.
- @param {number} startDeg Start angle in degrees.
- @param {number} endDeg End angle in degrees.
- @return {string} SVG path `d` attribute.

### fn `function createSvgEl(tag, attrs, text)` (L676-690)
- @brief Create an SVG element safely with attributes in both real browsers and DOM stubs.
- @param {string} tag SVG element tag name.
- @param {object} [attrs] Map of attributes to apply.
- @param {string} [text] Optional text content.
- @return {object} Created SVG element.

### fn `function formatPower(watts)` (L697-706)
- @brief Format power in Watts or Kilowatts cleanly.
- @param {number|null|undefined} watts Power in Watts.
- @return {string} Formatted text or em-dash.

### fn `function formatEnergy(wh)` (L713-722)
- @brief Format energy in Watt-hours or Kilowatt-hours cleanly.
- @param {number|null|undefined} wh Energy in Wh.
- @return {string} Formatted text or em-dash.

### fn `function renderPowerGauge(watts, thresholdWatts, alerting)` (L731-973)
- @brief Render the precision SVG 270-degree analog pressure-gauge power dial (REQ-124).
- @param {number|null} watts Combined active power in Watts.
- @param {number} thresholdWatts Alert threshold in Watts.
- @param {object|null} alerting Current alerting snapshot.
- @satisfies REQ-124

### fn `function computeZoomWindow(from, to, factor, anchorRatio, minSpan)` (L985-995)
- @brief Compute a zoomed `[from, to]` epoch window anchored at `anchorRatio` (REQ-127).
- @param {number} from Current start epoch seconds.
- @param {number} to Current end epoch seconds.
- @param {number} factor Zoom scale (`< 1` zooms in, `> 1` zooms out).
- @param {number} [anchorRatio] Anchor position in `[0, 1]` (default `0.5`).
- @param {number} [minSpan] Minimum allowed window width in seconds (default `60`).
- @return {{from: number, to: number}} Clamped zoomed bounds.
- @satisfies REQ-127

### fn `function formatAxisTime(epoch, spanSeconds)` (L1003-1013)
- @brief Format an epoch timestamp for X-axis labels adapted to the window span.
- @param {number} epoch UTC epoch seconds.
- @param {number} spanSeconds Total chart span in seconds.
- @return {string} Compact label.

### fn `const pad = (v) => String(v).padStart(2, "0")` (L1005-1008)

### fn `function deviceDisplayName(dev)` (L1023-1029)
- @brief Resolve the display name for a meter device, preferring its configured label over raw ID (REQ-096, REQ-132).
- @details Returns the trimmed `dev.label` when present and non-empty; otherwise falls back to `dev.id`.
Complexity: O(1). Side effects: none.
- @param {object|null|undefined} dev Device object carrying `id` and optional `label`.
- @return {string} Human-readable device display name.
- @satisfies REQ-096 REQ-132

### fn `function computeChartModel(historyData, options)` (L1042-1263)
- @brief Compute the stacked bar chart geometry and Y-axis scaling for Energy or Power (REQ-115, REQ-125, REQ-126, REQ-132, REQ-133).
- @details Resolves each meter display name by preferring live `deviceLabels` from `/api/status`
when the meter ID is present (clearing stale `/api/history` labels if explicitly removed),
falling back to `/api/history` `dev.label` only for meters absent from `deviceLabels`,
and finally falling back to `dev.id`. Complexity: O(devices * buckets).
- @param {object|null} historyData JSON payload returned by `GET /api/history`.
- @param {object} options `{ metric, scale, hiddenDevices, thresholdWatts, live, liveDevicePower, deviceLabels }`.
- @return {object} Pure chart layout model for SVG rendering and unit testing.
- @satisfies REQ-115 REQ-125 REQ-126 REQ-132 REQ-133

### fn `const mapValueToHeight = (val) =>` (L1163-1171)

### fn `function formatBucketDuration(seconds)` (L1270-1281)
- @brief Format a bucket duration in seconds into a concise label.
- @param {number} seconds Duration in seconds.
- @return {string} Label such as `1m`, `15m`, `1h`, or `1d`.

### fn `function epochToLocalInput(epoch)` (L1288-1292)
- @brief Format an epoch timestamp into an HTML `datetime-local` input string (`YYYY-MM-DDTHH:MM`).
- @param {number} epoch UTC epoch seconds.
- @return {string} Local datetime input string.

### fn `const pad = (v) => String(v).padStart(2, "0")` (L1290-1299)

### fn `function renderHistoryDetail(bar, model)` (L1299-1332)
- @brief Render the detail inspector line for a selected or hovered chart bucket (REQ-127).
- @param {object} bar Rendered bar object from `computeChartModel`.
- @param {object} model Chart model.

### fn `function renderHistoryLegend(model)` (L1339-1378)
- @brief Render the interactive clickable per-meter legend below the chart with latest readings (REQ-126, REQ-132).
- @param {object} model Chart model produced by `computeChartModel`.
- @satisfies REQ-126 REQ-132

### fn `function renderHistoryChart()` (L1385-1646)
- @brief Render the stacked vertical bar chart SVG with brush drag zoom, wheel zoom, and bar inspection (REQ-125, REQ-126, REQ-127).
- @return {object|null} Computed chart model.
- @satisfies REQ-125 REQ-126 REQ-127

### fn `const clientToSvgX = (clientX) =>` (L1555-1564)

### fn `const clampPlotX = (svgX) => Math.max(model.padLeft, Math.min(model.padLeft + model.plotW, svgX))` (L1565-1572)

### fn `const beginDrag = (clientX) =>` (L1567-1572)

### fn `const moveDrag = (clientX) =>` (L1573-1582)

### fn `const endDrag = (clientX) =>` (L1583-1600)

### fn `function syncHistoryControls()` (L1651-1676)
- @brief Sync history control inputs and active button states with `appState.history`.

### fn `function setHistoryWindow(from, to, live)` (L1684-1694)
- @brief Update the active history window and fetch higher-resolution buckets from `./api/history` (REQ-125, REQ-127).
- @param {number} from Start epoch seconds.
- @param {number} to End epoch seconds.
- @param {boolean} live Whether window tracks live time.

### fn `async function fetchHistory()` (L1700-1741)
- @brief Fetch bucketed historical consumption from `./api/history` with same-origin credentials (REQ-115, REQ-125).
- @return {Promise<object|null>} Parsed history document or `null` on failure.

### fn `function showAuthBanner(statusCode)` (L1748-1756)
- @brief Display the reverse-proxy re-authentication prompt on HTTP 401/403 (REQ-120).
- @param {number} statusCode HTTP status code (`401` or `403`).
- @satisfies REQ-120

### fn `function hideAuthBanner()` (L1761-1765)
- @brief Hide the reverse-proxy re-authentication banner once authenticated polls succeed.

### fn `function urlBase64ToUint8Array(base64Url)` (L1772-1781)
- @brief Convert a base64url VAPID public key string into a `Uint8Array` for `pushManager.subscribe`.
- @param {string} base64Url Base64url-encoded public key.
- @return {Uint8Array} Raw 65-byte key buffer.

### fn `function updatePushUi(feedback, isError)` (L1789-1826)
- @brief Update the Web Push control buttons, inline iOS install guidance, and status summary text (REQ-110, REQ-122, REQ-123).
- @param {string} [feedback] Optional transient status message.
- @param {boolean} [isError] When `true`, styles feedback as an error.
- @satisfies REQ-110 REQ-122 REQ-123

### fn `async function prefetchVapidPublicKey()` (L1838-1864)
- @brief Prefetch and cache the server VAPID public key from `./api/push/vapid-public-key` (REQ-117, REQ-120, REQ-123).
- @details Preloads the base64url VAPID public key into `appState.vapidPublicKey` during startup
so `toggleWebPushSubscription()` can invoke `pushManager.subscribe()` immediately after
`Notification.requestPermission()` without losing iOS Safari transient user activation.
Handles reverse-proxy `401`/`403` cleanly via `showAuthBanner()` and ignores transient
network or HTTP failures without disrupting startup. Complexity: O(1).
- @return {Promise<string|null>} Cached base64url public key or `null` when unavailable.
- @satisfies REQ-117 REQ-120 REQ-123

### fn `async function initServiceWorkerAndPush()` (L1875-1902)
- @brief Register the relative-scope Service Worker, await active readiness, inspect existing subscription, and prefetch the VAPID key (REQ-117, REQ-120, REQ-123).
- @details Awaits `navigator.serviceWorker.ready` (with safe fallback when unavailable in stub or
restricted environments) so `appState.swRegistration` holds an active registration, then
prefetches the VAPID public key to preserve iOS Safari user activation on subscription.
Complexity: O(1).
- @return {Promise<void>} Resolves once SW state and VAPID prefetch complete.
- @satisfies REQ-117 REQ-120 REQ-123

### fn `async function toggleWebPushSubscription()` (L1913-2003)
- @brief Subscribe or unsubscribe this browser/iOS PWA from background Web Push alerts (REQ-117, REQ-120, REQ-123).
- @details Preserves iOS Safari transient user activation by calling `Notification.requestPermission()`
and immediately invoking `pushManager.subscribe()` with the prefetched `appState.vapidPublicKey`
(falling back to an on-demand `./api/push/vapid-public-key` fetch only when uncached)
before posting the resulting subscription to `./api/push/subscribe`. Complexity: O(1).
- @return {Promise<void>} Resolves when subscription state is synchronized with the server.
- @satisfies REQ-117 REQ-120 REQ-123

### fn `async function sendTestWebPush()` (L2009-2038)
- @brief Trigger a live server-side Web Push test notification via `POST ./api/push/test` (REQ-117).
- @return {Promise<void>} Resolves once server dispatch report returns.

### fn `function maybeNotifyForeground(alerting)` (L2044-2065)
- @brief Emit a deduplicated foreground browser notification on alert edge transitions when no push subscription is active.
- @param {object|null} alerting Current alerting snapshot.

### fn `function setConnection(text, online)` (L2072-2078)
- @brief Update the top-level connection status badge.
- @param {string} text Status description.
- @param {boolean} online True when the latest poll succeeded.

### fn `function formatBytes(bytes)` (L2085-2094)
- @brief Format a byte count into binary units.
- @param {number} bytes Byte count to format.
- @return {string} Human-readable size text.

### fn `function formatUptime(seconds)` (L2101-2108)
- @brief Format an elapsed second count as H:MM:SS.
- @param {number} seconds Duration in seconds.
- @return {string} Formatted duration string.

### fn `const pad = (value) => String(value).padStart(2, "0")` (L2106-2114)

### fn `function renderApplication(application)` (L2114-2138)
- @brief Render the application metadata and redacted effective configuration.
- @param {object} application Application record from `./api/status`.

### fn `function renderMeters(view)` (L2150-2223)
- @brief Render only cached measurements; null is unavailable and zero is a reading (REQ-096, REQ-097).
- @details Displays configured meter label as card title with raw device ID as subtitle,
falling back to device ID when unlabeled, updates `appState.latestMeters`
for live chart legend values, and reports whether any meter label changed since
the previous poll. Complexity: O(devices). Side effects: updates `appState.latestMeters` and DOM.
- @param {object|null} view REST snapshot containing devices, totals and unit labels.
- @return {boolean} `true` when the device-to-label mapping changed compared to the previous poll.
- @satisfies REQ-096 REQ-097 REQ-132

### fn `function alertStateLabel(state)` (L2230-2241)
- @brief Map one alerting FSM state token to a human-readable badge label.
- @param {string} state Canonical state (`normal`, `arming`, `armed`, `disarming`).
- @return {string} Display label.

### fn `function renderAlerting(alerting)` (L2248-2350)
- @brief Render configured alerting settings, live state, hysteresis progress, Pushover, RS-485 physical alarm, and redacted Web Push status (REQ-110).
- @param {object|null|undefined} alerting REST snapshot from `application.alerting`.
- @satisfies REQ-110

### fn `function renderThreads(threads)` (L2356-2384)
- @brief Render the service thread registry table.
- @param {Array<object>} threads Slot status records from `./api/status`.

### fn `function renderSystem(system)` (L2390-2409)
- @brief Render CPU, load average, and memory utilization gauges.
- @param {object|null} system System metrics snapshot from `./api/status`.

### fn `function renderClock(epoch)` (L2415-2428)
- @brief Render the local and UTC clock header.
- @param {number} epoch Epoch seconds from REST or 0 for local wall clock.

### fn `const pad = (value) => String(value).padStart(2, "0")` (L2420-2435)

### fn `async function fetchStatus()` (L2435-2450)
- @brief Fetch the cached status JSON document from `./api/status` with same-origin credentials (REQ-069, REQ-077, REQ-120).
- @return {Promise<object>} Parsed status document.
- @satisfies REQ-069 REQ-077 REQ-120

### fn `function resolveLivePowerWatts(application)` (L2457-2471)
- @brief Extract live combined active power in Watts from status payload.
- @param {object} application Application object from `/api/status`.
- @return {number|null} Active power in Watts or `null`.

### fn `async function poll()` (L2477-2520)
- @brief Execute one status poll cycle and refresh all dashboard panels (REQ-077).
- @satisfies REQ-077

### fn `function setActiveTab(tab)` (L2526-2537)
- @brief Switch active mobile bottom tab (`dashboard`, `history`, `meters`, `system`).
- @param {string} tab Target tab identifier.

### fn `function bindControls()` (L2542-2722)
- @brief Wire all interactive UI event listeners cleanly (idempotent on startup).

### fn `const on = (el, eventName, handler) =>` (L2543-2547)

### fn `const refreshProfile = () =>` (L2716-2719)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`STATUS_URL`|const||21||
|`HISTORY_URL`|const||22||
|`PUSH_VAPID_URL`|const||23||
|`PUSH_SUBSCRIBE_URL`|const||24||
|`PUSH_UNSUBSCRIBE_URL`|const||25||
|`PUSH_TEST_URL`|const||26||
|`SW_URL`|const||27||
|`POLL_INTERVAL_MS`|const||29||
|`CLOCK_INTERVAL_MS`|const||30||
|`HISTORY_REFRESH_MS`|const||31||
|`MIN_ZOOM_SPAN_SECONDS`|const||32||
|`MAX_ZOOM_SPAN_SECONDS`|const||33||
|`DEFAULT_THRESHOLD_WATTS`|const||34||
|`WARNING_MARGIN_RATIO`|const||35||
|`GAUGE_START_DEG`|const||36||
|`GAUGE_END_DEG`|const||37||
|`GAUGE_SPAN_DEG`|const||38||
|`SVG_NS`|const||39||
|`IOS_DISMISS_STORAGE_KEY`|const||40||
|`THEME_FALLBACK_STORAGE_KEY`|const||41||
|`THEME_PALETTES`|const||48||
|`getThemePalette`|fn||248-251|function getThemePalette(theme)|
|`detectThemePreference`|fn||264-310|function detectThemePreference(env)|
|`queryMedia`|fn||273-284|const queryMedia = (query) => (hasEnvMatchMedia ? source....|
|`applyTheme`|fn||325-358|function applyTheme(theme, mode, options)|
|`initTheme`|fn||369-399|function initTheme()|
|`handleChange`|fn||374-379|const handleChange = () =>|
|`bindMediaListener`|fn||380-394|const bindMediaListener = (query) =>|
|`detectDeviceProfile`|fn||407-483|function detectDeviceProfile(env)|
|`safeQueryMatches`|fn||418-428|const safeQueryMatches = (query) =>|
|`syncIosInstallGuidance`|fn||493-501|function syncIosInstallGuidance(profile)|
|`applyDeviceProfile`|fn||508-529|function applyDeviceProfile(profile)|
|`computeGaugeMaxScale`|fn||536-550|function computeGaugeMaxScale(thresholdWatts)|
|`computeGaugeModel`|fn||560-635|function computeGaugeModel(watts, thresholdWatts, options)|
|`valueToAngle`|fn||572-575|const valueToAngle = (value) =>|
|`polarToCartesian`|fn||645-651|function polarToCartesian(cx, cy, radius, angleDeg)|
|`describeArc`|fn||662-667|function describeArc(cx, cy, radius, startDeg, endDeg)|
|`createSvgEl`|fn||676-690|function createSvgEl(tag, attrs, text)|
|`formatPower`|fn||697-706|function formatPower(watts)|
|`formatEnergy`|fn||713-722|function formatEnergy(wh)|
|`renderPowerGauge`|fn||731-973|function renderPowerGauge(watts, thresholdWatts, alerting)|
|`computeZoomWindow`|fn||985-995|function computeZoomWindow(from, to, factor, anchorRatio,...|
|`formatAxisTime`|fn||1003-1013|function formatAxisTime(epoch, spanSeconds)|
|`pad`|fn||1005-1008|const pad = (v) => String(v).padStart(2, "0")|
|`deviceDisplayName`|fn||1023-1029|function deviceDisplayName(dev)|
|`computeChartModel`|fn||1042-1263|function computeChartModel(historyData, options)|
|`mapValueToHeight`|fn||1163-1171|const mapValueToHeight = (val) =>|
|`formatBucketDuration`|fn||1270-1281|function formatBucketDuration(seconds)|
|`epochToLocalInput`|fn||1288-1292|function epochToLocalInput(epoch)|
|`pad`|fn||1290-1299|const pad = (v) => String(v).padStart(2, "0")|
|`renderHistoryDetail`|fn||1299-1332|function renderHistoryDetail(bar, model)|
|`renderHistoryLegend`|fn||1339-1378|function renderHistoryLegend(model)|
|`renderHistoryChart`|fn||1385-1646|function renderHistoryChart()|
|`clientToSvgX`|fn||1555-1564|const clientToSvgX = (clientX) =>|
|`clampPlotX`|fn||1565-1572|const clampPlotX = (svgX) => Math.max(model.padLeft, Math...|
|`beginDrag`|fn||1567-1572|const beginDrag = (clientX) =>|
|`moveDrag`|fn||1573-1582|const moveDrag = (clientX) =>|
|`endDrag`|fn||1583-1600|const endDrag = (clientX) =>|
|`syncHistoryControls`|fn||1651-1676|function syncHistoryControls()|
|`setHistoryWindow`|fn||1684-1694|function setHistoryWindow(from, to, live)|
|`fetchHistory`|fn||1700-1741|async function fetchHistory()|
|`showAuthBanner`|fn||1748-1756|function showAuthBanner(statusCode)|
|`hideAuthBanner`|fn||1761-1765|function hideAuthBanner()|
|`urlBase64ToUint8Array`|fn||1772-1781|function urlBase64ToUint8Array(base64Url)|
|`updatePushUi`|fn||1789-1826|function updatePushUi(feedback, isError)|
|`prefetchVapidPublicKey`|fn||1838-1864|async function prefetchVapidPublicKey()|
|`initServiceWorkerAndPush`|fn||1875-1902|async function initServiceWorkerAndPush()|
|`toggleWebPushSubscription`|fn||1913-2003|async function toggleWebPushSubscription()|
|`sendTestWebPush`|fn||2009-2038|async function sendTestWebPush()|
|`maybeNotifyForeground`|fn||2044-2065|function maybeNotifyForeground(alerting)|
|`setConnection`|fn||2072-2078|function setConnection(text, online)|
|`formatBytes`|fn||2085-2094|function formatBytes(bytes)|
|`formatUptime`|fn||2101-2108|function formatUptime(seconds)|
|`pad`|fn||2106-2114|const pad = (value) => String(value).padStart(2, "0")|
|`renderApplication`|fn||2114-2138|function renderApplication(application)|
|`renderMeters`|fn||2150-2223|function renderMeters(view)|
|`alertStateLabel`|fn||2230-2241|function alertStateLabel(state)|
|`renderAlerting`|fn||2248-2350|function renderAlerting(alerting)|
|`renderThreads`|fn||2356-2384|function renderThreads(threads)|
|`renderSystem`|fn||2390-2409|function renderSystem(system)|
|`renderClock`|fn||2415-2428|function renderClock(epoch)|
|`pad`|fn||2420-2435|const pad = (value) => String(value).padStart(2, "0")|
|`fetchStatus`|fn||2435-2450|async function fetchStatus()|
|`resolveLivePowerWatts`|fn||2457-2471|function resolveLivePowerWatts(application)|
|`poll`|fn||2477-2520|async function poll()|
|`setActiveTab`|fn||2526-2537|function setActiveTab(tab)|
|`bindControls`|fn||2542-2722|function bindControls()|
|`on`|fn||2543-2547|const on = (el, eventName, handler) =>|
|`refreshProfile`|fn||2716-2719|const refreshProfile = () =>|


---

# sw.js | JavaScript | 239L | 3 symbols | 0 imports | 10 comments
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

- const `const CACHE_NAME = "eastronsdmmonitor-shell-v4";` (L15)
- const `const SHELL_ASSETS = [` (L16)
### fn `async function syncAppBadge(badgeCount)` (L109-122)
- @brief Update the OS home-screen app badge when supported (iOS 16.4+ PWA, Chromium).
- @param {number|null|undefined} badgeCount Badge count (`0` clears the badge).
- @return {Promise<void>} Resolves once badge update completes or is ignored.

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`CACHE_NAME`|const||15||
|`SHELL_ASSETS`|const||16||
|`syncAppBadge`|fn||109-122|async function syncAppBadge(badgeCount)|


---

# web_app.rs | Rust | 255L | 0 symbols | 0 imports | 3 comments
> Path: `src/eastronsdmmonitor/service/web_app.rs`


---

# web_push.rs | Rust | 1198L | 58 symbols | 21 imports | 246 comments
> Path: `src/eastronsdmmonitor/service/web_push.rs`

## Imports
```
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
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
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
use crate::eastronsdmmonitor::service::alerting::AlertTransition;
use crate::eastronsdmmonitor::service::syslog::{DebugSection, SyslogLogger};
use crate::eastronsdmmonitor::version_check;
```

## Definitions

- const `pub const WEBPUSH_FILE_NAME: &str = "webpush.json";` (L43)
- @brief File name of the persisted Web Push VAPID key and subscription store (DES-132).
- const `pub const WEBPUSH_TIMEOUT: Duration = Duration::from_secs(6);` (L46)
- @brief Global HTTP timeout bounding every Web Push delivery request.
- const `pub const DEFAULT_VAPID_SUBJECT: &str = "mailto:alerts@eastronsdmmonitor.app";` (L49)
- @brief Default VAPID `sub` claim used when no reverse-proxy host has been observed.
- const `pub const WEBPUSH_TTL_SECONDS: u32 = 86_400;` (L52)
- @brief Default push message TTL in seconds (`24` hours).
- const `const VAPID_EXPIRY_SECONDS: i64 = 43_200;` `priv` (L55)
- @brief VAPID JWT validity window in seconds (`12` hours, within RFC 8292 24h cap).
- const `const MAX_ENDPOINT_LEN: usize = 2048;` `priv` (L58)
- @brief Maximum accepted subscription endpoint URL length in bytes.
- const `const MAX_SUBSCRIPTIONS: usize = 64;` `priv` (L61)
- @brief Maximum stored subscriptions retained simultaneously.
- const `const P256_UNCOMPRESSED_LEN: usize = 65;` `priv` (L64)
- @brief Expected length in bytes of an uncompressed NIST P-256 public key (`0x04 || X || Y`).
- const `const AUTH_SECRET_LEN: usize = 16;` `priv` (L67)
- @brief Expected length in bytes of an RFC 8291 client authentication secret.
- const `const AES128GCM_MIN_RECORD_SIZE: u32 = 4096;` `priv` (L70)
- @brief Default `aes128gcm` record size parameter (`rs`) written into the RFC 8188 header.
### struct `struct FixedHkdfLen(usize)` `priv` (L73-80)
- @brief HKDF output-length adapter implementing `ring::hkdf::KeyType`.
- @brief Requested output length in bytes.
- fn `fn len(&self) -> usize` `priv` (L77-79)
  - @brief Requested output length in bytes.

### impl `impl hkdf::KeyType for FixedHkdfLen` `priv` (L75-80)
- @brief Requested output length in bytes.

### struct `pub struct PushSubscription` `#[derive(Debug, Clone, PartialEq, Eq)]` (L84-95)
- @brief Push service HTTPS endpoint URL.
- @brief Base64url-encoded 65-byte uncompressed P-256 client public key.

### struct `pub struct WebPushPayload` `#[derive(Debug, Clone, PartialEq, Eq)]` (L99-112)
- @brief Notification title displayed by the OS.
- @brief Notification body text.

### impl `impl WebPushPayload` `priv` (L114-130)
- @brief Serialize the payload into compact UTF-8 JSON bytes for RFC 8291 encryption.
- @return Compact JSON string.
- fn `pub fn to_json_string(&self) -> String` (L118-129)

### struct `pub struct WebPushHttpRequest` `#[derive(Debug, Clone, PartialEq, Eq)]` (L134-145)
- @brief Destination push service endpoint URL.
- @brief `Authorization` header value (`vapid t=<jwt>, k=<pub>`).

### enum `pub enum WebPushSendOutcome` `#[derive(Debug, Clone, PartialEq, Eq)]` (L149-156)
- @brief Push service accepted the message (`HTTP 2xx`).
- @brief Subscription expired or unknown (`HTTP 404` or `HTTP 410`) and MUST be pruned (REQ-118).

### trait `pub trait WebPushSender: Send + Sync` (L161-166)
- @brief Deliver one encrypted Web Push request.
- @param request Encrypted request and VAPID headers.
- @return Delivery outcome classifying acceptance, `404`/`410` expiry, or error.

### fn `fn send(&self, request: &WebPushHttpRequest) -> WebPushSendOutcome` `priv` (L165-170)
- @brief Deliver one encrypted Web Push request.
- @brief Blocking HTTPS Web Push sender backed by `ureq`.
- @param request Encrypted request and VAPID headers.
- @return Delivery outcome classifying acceptance, `404`/`410` expiry, or error.

### struct `pub struct HttpWebPushSender` `#[derive(Debug, Clone)]` (L170-175)
- @brief Global request timeout.
- @brief `User-Agent` header value.

### impl `impl HttpWebPushSender` `priv` (L177-187)
- @brief Build the production Web Push HTTPS sender with `WEBPUSH_TIMEOUT`.
- @return Configured sender.
- fn `pub fn new() -> Self` (L181-186)

### impl `impl Default for HttpWebPushSender` `priv` (L189-194)
- @brief Build the default production Web Push sender.
- fn `fn default() -> Self` `priv` (L191-193)
  - @brief Build the default production Web Push sender.

### impl `impl WebPushSender for HttpWebPushSender` `priv` (L196-235)
- @brief Submit one RFC 8291 `aes128gcm` message with RFC 8292 VAPID authorization.
- @details Never embeds secrets or endpoints into returned error strings.
- fn `fn send(&self, request: &WebPushHttpRequest) -> WebPushSendOutcome` `priv` (L203-234)
  - @brief Submit one RFC 8291 `aes128gcm` message with RFC 8292 VAPID authorization.
  - @details Never embeds secrets or endpoints into returned error strings.
Complexity: O(body length).
  - @param request Encrypted request payload and headers.
  - @return `Accepted`, `Gone(404|410)`, or `Failed(reason)`.
  - @satisfies DES-131 REQ-118 REQ-119

### struct `pub struct WebPushDispatchReport` `#[derive(Debug, Clone, PartialEq, Eq)]` (L239-250)
- @brief Number of subscriptions that accepted the push.
- @brief Number of expired (`404`/`410`) subscriptions pruned.

### struct `struct WebPushState` `priv` (L253-272)
- @brief Persisted and runtime state guarded inside `WebPushManager`.
- @brief Path of `webpush.json` (or `None` for ephemeral in-memory fallback).
- @brief Whether non-HTTPS / loopback endpoints are permitted (test-only hook).

### struct `pub struct WebPushManager` (L275-280)
- @brief Thread-safe Web Push key, subscription, and delivery coordinator (DES-131, DES-132).
- @brief Synchronized VAPID keypair, subscription list, and redacted telemetry.
- @brief Injectable HTTP delivery backend.

### impl `impl fmt::Debug for WebPushManager` `priv` (L282-293)
- @brief Format a redacted debug representation without exposing VAPID private keys or subscriptions (REQ-119).

### fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L284-296)
- @brief Format a redacted debug representation without exposing VAPID private keys or subscriptions (REQ-119).

### impl `impl WebPushManager` `priv` (L296-690)
- @brief Resolve the canonical Web Push persistence path under a home directory (DES-132).
- @param home User home directory.
- @return `<home>/.config/eastronsdmmonitor/webpush.json`.
- fn `pub fn default_store_path(home: &Path) -> PathBuf` (L301-305)
- fn `pub fn default_for_home() -> Self` (L314-321)
- fn `pub fn new(store_path: Option<PathBuf>, sender: Arc<dyn WebPushSender>, allow_insecure_test_endpoints: bool,) -> Self` (L333-367)
- fn `pub fn public_key_b64(&self) -> String` (L372-377)
- fn `pub fn subscription_count(&self) -> usize` (L382-387)
- fn `pub fn subscribe(&self, raw_endpoint: &str, raw_p256dh: &str, raw_auth: &str, device: &str, forwarded_host: Option<&str>,) -> Result<usize, String>` (L401-435)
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
- fn `pub fn unsubscribe(&self, endpoint: &str) -> Result<(bool, usize), String>` (L444-464)
  - @brief Remove an existing push subscription matching `endpoint` (REQ-117).
  - @details Persists the updated store atomically when a removal occurs.
Complexity: O(subscriptions).
  - @param endpoint Subscription endpoint URL to remove.
  - @return `(removed, remaining_count)`.
  - @exception String On empty endpoint or persistence failure.
  - @satisfies DES-132 REQ-117
- fn `pub fn send_alert(&self, transition: AlertTransition, threshold_watts: u16, logger: &SyslogLogger,) -> Option<WebPushDispatchReport>` (L474-504)
  - @brief Dispatch a Web Push notification for a confirmed alert transition (REQ-118).
  - @details Fires independently of Pushover configuration; no-op for `AlertTransition::None`.
Complexity: O(subscriptions).
  - @param transition Confirmed `Armed` or `Disarmed` transition.
  - @param threshold_watts Configured power threshold in Watts.
  - @param logger Logger receiving notices/warnings (never logging endpoints or keys, REQ-119).
  - @return Dispatch report, or `None` when `transition` is `AlertTransition::None`.
  - @satisfies REQ-118 REQ-119
- fn `pub fn send_test(&self, target_endpoint: Option<&str>, forwarded_host: Option<&str>,) -> WebPushDispatchReport` (L511-539)
  - @brief Dispatch a test Web Push notification to one or all active subscribers (REQ-117).
  - @param target_endpoint Optional specific endpoint; `None` broadcasts to every subscriber.
  - @param forwarded_host Optional proxy host refreshing the VAPID `sub` claim.
  - @return Dispatch summary report.
  - @satisfies REQ-117 REQ-118
- fn `pub fn dispatch_payload(&self, payload: &WebPushPayload, target_endpoint: Option<&str>, urgency: &'static str,) -> WebPushDispatchReport` (L550-663)
  - @brief Encrypt and dispatch `payload` to matching subscriptions, pruning `404`/`410` entries (REQ-118).
  - @details Releases the state mutex before performing any blocking HTTP I/O so
`/api/status` and concurrent subscriptions never stall behind network calls.
Complexity: O(subscriptions x payload size).
  - @param payload Notification payload to encrypt and transmit.
  - @param target_endpoint Optional endpoint filter.
  - @param urgency Push urgency header value (`high` or `normal`).
  - @return Summary of sent, pruned, failed, and remaining subscriptions.
  - @satisfies DES-131 REQ-118 REQ-119
- fn `pub fn status_json(&self) -> Value` (L672-689)

### fn `pub fn format_alert_payload(transition: AlertTransition, threshold_watts: u16,) -> Option<WebPushPayload>` `#[must_use]` (L697-732)

### fn `pub fn generate_vapid_keypair() -> Result<(String, String), String>` (L738-752)
- @brief Generate a fresh NIST P-256 VAPID keypair in safe Rust (DES-131).
- @return `(pkcs8_der_b64url, uncompressed_public_key_65b_b64url)`.
- @exception String On CSPRNG or keypair failure.
- @satisfies DES-131

### fn `pub fn sign_vapid_jwt(audience: &str, subject: &str, now_epoch: i64, pkcs8_b64: &str,) -> Result<String, String>` (L764-788)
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

### fn `pub fn encrypt_aes128gcm(plaintext: &[u8], ua_public: &[u8], auth_secret: &[u8],) -> Result<Vec<u8>, String>` (L804-878)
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

### fn `fn build_http_request(subscription: &PushSubscription, plaintext: &[u8], pkcs8_b64: &str, public_b64: &str, subject: &str, now_epoch: i64, urgency: &'static str,) -> Result<WebPushHttpRequest, String>` `priv` (L890-913)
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

### fn `pub fn validate_subscription(raw_endpoint: &str, raw_p256dh: &str, raw_auth: &str, device: &str, allow_insecure_test_endpoints: bool,) -> Result<PushSubscription, String>` (L924-979)
- @brief Validate and normalize a client subscription submission (REQ-117).
- @param raw_endpoint Push service URL.
- @param raw_p256dh Client P-256 public key string.
- @param raw_auth Client auth secret string.
- @param device Optional device label.
- @param allow_insecure_test_endpoints Whether loopback/HTTP endpoints are allowed for tests.
- @return Normalized `PushSubscription`.
- @exception String On any validation failure.
- @satisfies REQ-117

### fn `pub fn extract_origin(endpoint: &str) -> Result<String, String>` (L985-994)
- @brief Extract the `scheme://authority` origin of a push endpoint for the VAPID `aud` claim.
- @param endpoint Validated push URL.
- @return Origin string without path or query.
- @exception String When the URL lacks a scheme or host.

### fn `pub fn derive_vapid_subject(raw_host: Option<&str>) -> Option<String>` `#[must_use]` (L1000-1010)

### fn `fn extract_host_from_authority(authority: &str) -> Result<&str, String>` `priv` (L1016-1031)
- @brief Extract the bare host (without optional `:port` or IPv6 brackets) from an authority string.
- @param authority Authority slice `host[:port]` or `[ipv6][:port]`.
- @return Lowercase host slice.
- @exception String On malformed brackets or empty host.

### fn `fn is_private_or_loopback_host(host: &str) -> bool` `priv` (L1036-1066)
- @brief Report whether `host` targets loopback, link-local, or private network space.
- @param host Bare hostname or IP literal.
- @return `true` when `host` must be rejected for production Web Push endpoints.

### fn `fn decode_base64_any(input: &str) -> Result<Vec<u8>, base64::DecodeError>` `priv` (L1072-1077)
- @brief Decode base64url (padded or unpadded) or standard base64 bytes.
- @param input Encoded string.
- @return Decoded raw bytes.
- @exception base64::DecodeError When none of the base64 alphabets match.

### fn `fn load_store(path: &Path, allow_insecure_test_endpoints: bool) -> Result<WebPushState, String>` `priv` (L1084-1145)
- @brief Load persisted VAPID keys and subscriptions from `path`.
- @param path Path to `webpush.json`.
- @param allow_insecure_test_endpoints Validation flag for test mode.
- @return Loaded `WebPushState`.
- @exception String On read, parse, or key validation failure.

### fn `fn save_store(path: &Path, state: &WebPushState) -> Result<(), String>` `priv` (L1156-1198)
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
|`WEBPUSH_FILE_NAME`|const|pub|43||
|`WEBPUSH_TIMEOUT`|const|pub|46||
|`DEFAULT_VAPID_SUBJECT`|const|pub|49||
|`WEBPUSH_TTL_SECONDS`|const|pub|52||
|`VAPID_EXPIRY_SECONDS`|const|priv|55||
|`MAX_ENDPOINT_LEN`|const|priv|58||
|`MAX_SUBSCRIPTIONS`|const|priv|61||
|`P256_UNCOMPRESSED_LEN`|const|priv|64||
|`AUTH_SECRET_LEN`|const|priv|67||
|`AES128GCM_MIN_RECORD_SIZE`|const|priv|70||
|`FixedHkdfLen`|struct|priv|73-80|struct FixedHkdfLen(usize)|
|`FixedHkdfLen`|impl|priv|75-80|impl hkdf::KeyType for FixedHkdfLen|
|`FixedHkdfLen.len`|fn|priv|77-79|fn len(&self) -> usize|
|`PushSubscription`|struct|pub|84-95|pub struct PushSubscription|
|`WebPushPayload`|struct|pub|99-112|pub struct WebPushPayload|
|`WebPushPayload`|impl|priv|114-130|impl WebPushPayload|
|`WebPushPayload.to_json_string`|fn|pub|118-129|pub fn to_json_string(&self) -> String|
|`WebPushHttpRequest`|struct|pub|134-145|pub struct WebPushHttpRequest|
|`WebPushSendOutcome`|enum|pub|149-156|pub enum WebPushSendOutcome|
|`WebPushSender`|trait|pub|161-166|pub trait WebPushSender: Send + Sync|
|`send`|fn|priv|165-170|fn send(&self, request: &WebPushHttpRequest) -> WebPushSe...|
|`HttpWebPushSender`|struct|pub|170-175|pub struct HttpWebPushSender|
|`HttpWebPushSender`|impl|priv|177-187|impl HttpWebPushSender|
|`HttpWebPushSender.new`|fn|pub|181-186|pub fn new() -> Self|
|`HttpWebPushSender`|impl|priv|189-194|impl Default for HttpWebPushSender|
|`HttpWebPushSender.default`|fn|priv|191-193|fn default() -> Self|
|`HttpWebPushSender`|impl|priv|196-235|impl WebPushSender for HttpWebPushSender|
|`HttpWebPushSender.send`|fn|priv|203-234|fn send(&self, request: &WebPushHttpRequest) -> WebPushSe...|
|`WebPushDispatchReport`|struct|pub|239-250|pub struct WebPushDispatchReport|
|`WebPushState`|struct|priv|253-272|struct WebPushState|
|`WebPushManager`|struct|pub|275-280|pub struct WebPushManager|
|`WebPushManager`|impl|priv|282-293|impl fmt::Debug for WebPushManager|
|`fmt`|fn|priv|284-296|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
|`WebPushManager`|impl|priv|296-690|impl WebPushManager|
|`WebPushManager.default_store_path`|fn|pub|301-305|pub fn default_store_path(home: &Path) -> PathBuf|
|`WebPushManager.default_for_home`|fn|pub|314-321|pub fn default_for_home() -> Self|
|`WebPushManager.new`|fn|pub|333-367|pub fn new(store_path: Option<PathBuf>, sender: Arc<dyn W...|
|`WebPushManager.public_key_b64`|fn|pub|372-377|pub fn public_key_b64(&self) -> String|
|`WebPushManager.subscription_count`|fn|pub|382-387|pub fn subscription_count(&self) -> usize|
|`WebPushManager.subscribe`|fn|pub|401-435|pub fn subscribe(&self, raw_endpoint: &str, raw_p256dh: &...|
|`WebPushManager.unsubscribe`|fn|pub|444-464|pub fn unsubscribe(&self, endpoint: &str) -> Result<(bool...|
|`WebPushManager.send_alert`|fn|pub|474-504|pub fn send_alert(&self, transition: AlertTransition, thr...|
|`WebPushManager.send_test`|fn|pub|511-539|pub fn send_test(&self, target_endpoint: Option<&str>, fo...|
|`WebPushManager.dispatch_payload`|fn|pub|550-663|pub fn dispatch_payload(&self, payload: &WebPushPayload, ...|
|`WebPushManager.status_json`|fn|pub|672-689|pub fn status_json(&self) -> Value|
|`format_alert_payload`|fn|pub|697-732|pub fn format_alert_payload(transition: AlertTransition, ...|
|`generate_vapid_keypair`|fn|pub|738-752|pub fn generate_vapid_keypair() -> Result<(String, String...|
|`sign_vapid_jwt`|fn|pub|764-788|pub fn sign_vapid_jwt(audience: &str, subject: &str, now_...|
|`encrypt_aes128gcm`|fn|pub|804-878|pub fn encrypt_aes128gcm(plaintext: &[u8], ua_public: &[u...|
|`build_http_request`|fn|priv|890-913|fn build_http_request(subscription: &PushSubscription, pl...|
|`validate_subscription`|fn|pub|924-979|pub fn validate_subscription(raw_endpoint: &str, raw_p256...|
|`extract_origin`|fn|pub|985-994|pub fn extract_origin(endpoint: &str) -> Result<String, S...|
|`derive_vapid_subject`|fn|pub|1000-1010|pub fn derive_vapid_subject(raw_host: Option<&str>) -> Op...|
|`extract_host_from_authority`|fn|priv|1016-1031|fn extract_host_from_authority(authority: &str) -> Result...|
|`is_private_or_loopback_host`|fn|priv|1036-1066|fn is_private_or_loopback_host(host: &str) -> bool|
|`decode_base64_any`|fn|priv|1072-1077|fn decode_base64_any(input: &str) -> Result<Vec<u8>, base...|
|`load_store`|fn|priv|1084-1145|fn load_store(path: &Path, allow_insecure_test_endpoints:...|
|`save_store`|fn|priv|1156-1198|fn save_store(path: &Path, state: &WebPushState) -> Resul...|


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
| **CTN-006** | `src/eastronsdmmonitor/core.rs:new (L91)`, `src/eastronsdmmonitor/version_check.rs:new (L215)`, `src/eastronsdmmonitor/version_check.rs:fetch (L242)` |
| **CTN-008** | `src/eastronsdmmonitor/config.rs:config_path (L830)`, `src/eastronsdmmonitor/version_check.rs:cache_path (L339)` |
| **CTN-009** | `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)`, `src/eastronsdmmonitor/management.rs:cmd_uninstall (L286)`, `src/eastronsdmmonitor/management.rs:run_management_command (L309)` |
| **CTN-015** | `src/eastronsdmmonitor/config.rs:HTTP (L349)`, `src/eastronsdmmonitor/config.rs:REST (L372)`, `src/eastronsdmmonitor/config.rs:SCHEMA (L762)`, `src/eastronsdmmonitor/config.rs:validate_config (L1023)`, `src/eastronsdmmonitor/service/rest_api.rs:run (L106)` |
| **DES-003** | `src/bin/sdm.rs:main (L16)`, `src/lib.rs:eastronsdmmonitor (L16)`, `src/main.rs:main (L19)` |
| **DES-004** | `src/eastronsdmmonitor/mod.rs:colors (L21)`, `src/lib.rs:eastronsdmmonitor (L16)` |
| **DES-005** | `src/eastronsdmmonitor/mod.rs:colors (L21)` |
| **DES-006** | `src/eastronsdmmonitor/mod.rs:colors (L21)` |
| **DES-007** | `src/eastronsdmmonitor/version_check.rs:cache_path (L339)`, `src/eastronsdmmonitor/version_check.rs:write_cache (L475)` |
| **DES-008** | `src/eastronsdmmonitor/version_check.rs:print_colored (L610)` |
| **DES-010** | `src/eastronsdmmonitor/config.rs:SCHEMA (L762)`, `src/eastronsdmmonitor/config.rs:section (L787)`, `src/eastronsdmmonitor/config.rs:validate_config (L1023)`, `src/eastronsdmmonitor/config.rs:load_display (L1317)`, `src/eastronsdmmonitor/config_render.rs:color_meaning (L301)` |
| **DES-011** | `src/eastronsdmmonitor/config.rs:config_path (L830)`, `src/eastronsdmmonitor/mod.rs:colors (L21)` |
| **DES-012** | `src/eastronsdmmonitor/config_render.rs:render_tree (L212)` |
| **DES-013** | `src/eastronsdmmonitor/config_render.rs:format_table (L150)` |
| **DES-014** | `src/eastronsdmmonitor/config.rs:atomic_write_json (L1196)`, `src/eastronsdmmonitor/config.rs:handle_set (L1801)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1837)` |
| **DES-053** | `src/eastronsdmmonitor/config_render.rs:TABLE_GLYPHS (L57)`, `src/eastronsdmmonitor/config_render.rs:format_table (L150)` |
| **DES-054** | `src/eastronsdmmonitor/config_render.rs:format_table (L150)` |
| **DES-055** | `src/eastronsdmmonitor/config_render.rs:format_table (L150)` |
| **DES-056** | `src/eastronsdmmonitor/config_render.rs:format_table (L150)` |
| **DES-058** | `src/eastronsdmmonitor/config.rs:section (L787)`, `src/eastronsdmmonitor/config_render.rs:build_print_root (L501)`, `src/eastronsdmmonitor/config_render.rs:build_info_root (L533)` |
| **DES-101** | `src/eastronsdmmonitor/config.rs:prune_default_values (L882)`, `src/eastronsdmmonitor/config.rs:set_value (L1571)`, `src/eastronsdmmonitor/config.rs:unset_value (L1617)`, `src/eastronsdmmonitor/config.rs:handle_set (L1801)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1837)` |
| **DES-102** | `src/eastronsdmmonitor/config_render.rs:TABLE_GLYPHS (L57)`, `src/eastronsdmmonitor/config_render.rs:format_table (L150)` |
| **DES-111** | `src/eastronsdmmonitor/mod.rs:colors (L21)` |
| **DES-113** | `src/eastronsdmmonitor/service/alerting.rs:run (L799)`, `src/eastronsdmmonitor/service/auto_update.rs:AutoUpdate (L1076)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1576)` |
| **DES-114** | `src/eastronsdmmonitor/service/alerting.rs:run (L799)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1576)`, `src/eastronsdmmonitor/service/capture.rs:checkpoint_shared (L243)`, `src/eastronsdmmonitor/service/capture.rs:run (L296)`, `src/eastronsdmmonitor/service/history.rs:save (L242)`, `src/eastronsdmmonitor/service/history.rs:write_dirty_snapshots (L600)` |
| **DES-117** | `src/eastronsdmmonitor/service/syslog.rs:open (L159)` |
| **DES-119** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/sw.js (file)` |
| **DES-126** | `src/eastronsdmmonitor/service/bus.rs:read_metric (L135)`, `src/eastronsdmmonitor/service/bus.rs:write_single_coil (L188)`, `src/eastronsdmmonitor/service/capture.rs:acquire (L153)`, `src/eastronsdmmonitor/service/capture.rs:run (L296)` |
| **DES-127** | `src/eastronsdmmonitor/service/alerting.rs:run (L799)` |
| **DES-128** | `src/eastronsdmmonitor/service/syslog.rs:debug (L235)` |
| **DES-129** | `src/eastronsdmmonitor/service/http.rs:handle_connection (L433)`, `src/eastronsdmmonitor/service/http.rs:read_request_head (L484)` |
| **DES-131** | `src/eastronsdmmonitor/service/supervisor.rs:with_web_push (L253)`, `src/eastronsdmmonitor/service/web_push.rs:send (L203)`, `src/eastronsdmmonitor/service/web_push.rs:dispatch_payload (L550)`, `src/eastronsdmmonitor/service/web_push.rs:generate_vapid_keypair (L738)`, `src/eastronsdmmonitor/service/web_push.rs:sign_vapid_jwt (L764)`, `src/eastronsdmmonitor/service/web_push.rs:encrypt_aes128gcm (L804)` |
| **DES-132** | `src/eastronsdmmonitor/service/web_push.rs:subscribe (L401)`, `src/eastronsdmmonitor/service/web_push.rs:unsubscribe (L444)`, `src/eastronsdmmonitor/service/web_push.rs:save_store (L1156)` |
| **DES-133** | `src/eastronsdmmonitor/service/capture.rs:checkpoint_shared (L243)`, `src/eastronsdmmonitor/service/capture.rs:run (L296)`, `src/eastronsdmmonitor/service/history.rs:mark_snapshots_clean (L301)`, `src/eastronsdmmonitor/service/history.rs:write_dirty_snapshots (L600)`, `src/eastronsdmmonitor/service/rest_api.rs:handle_history (L319)`, `src/eastronsdmmonitor/service/supervisor.rs:with_web_push (L253)` |
| **DES-135** | `src/eastronsdmmonitor/service/auto_update.rs:AutoUpdate (L1076)` |
| **DES-136** | `src/eastronsdmmonitor/service/auto_update.rs:extract_bundle_binaries (L507)` |
| **DES-137** | `src/eastronsdmmonitor/service/supervisor.rs:set_alert_phase (L275)` |
| **PRJ-003** | `src/eastronsdmmonitor/core.rs:run (L324)` |
| **PRJ-005** | `src/eastronsdmmonitor/management.rs:print_help (L225)` |
| **PRJ-006** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/core.rs:run (L324)` |
| **PRJ-010** | `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-001** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/core.rs:run (L324)`, `src/eastronsdmmonitor/management.rs:help_entry (L109)`, `src/eastronsdmmonitor/management.rs:build_help_text (L126)`, `src/eastronsdmmonitor/management.rs:print_help (L225)` |
| **REQ-002** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/core.rs:run (L324)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)` |
| **REQ-003** | `src/eastronsdmmonitor/management.rs:upgrade_command (L210)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-004** | `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)`, `src/eastronsdmmonitor/management.rs:run_management_command (L309)` |
| **REQ-005** | `src/eastronsdmmonitor/management.rs:cmd_uninstall (L286)` |
| **REQ-006** | `src/eastronsdmmonitor/management.rs:cmd_uninstall (L286)`, `src/eastronsdmmonitor/management.rs:run_management_command (L309)` |
| **REQ-007** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/core.rs:run (L324)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-008** | `src/eastronsdmmonitor/version_check.rs:read_cache (L352)`, `src/eastronsdmmonitor/version_check.rs:gate_allows_request (L370)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-009** | `src/eastronsdmmonitor/version_check.rs:endpoint (L106)`, `src/eastronsdmmonitor/version_check.rs:fetch (L242)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-010** | `src/eastronsdmmonitor/version_check.rs:cache_payload (L439)`, `src/eastronsdmmonitor/version_check.rs:write_cache (L475)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-011** | `src/eastronsdmmonitor/version_check.rs:cache_payload (L439)`, `src/eastronsdmmonitor/version_check.rs:write_cache (L475)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-012** | `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-013** | `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-014** | `src/eastronsdmmonitor/version_check.rs:fetch (L242)`, `src/eastronsdmmonitor/version_check.rs:report_failure (L623)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-015** | `src/eastronsdmmonitor/version_check.rs:report_failure (L623)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-016** | `src/eastronsdmmonitor/config.rs:json_document (L920)`, `src/eastronsdmmonitor/config.rs:effective_config (L1352)`, `src/eastronsdmmonitor/config.rs:handle_get (L1766)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-017** | `src/eastronsdmmonitor/config.rs:validate_config (L1023)`, `src/eastronsdmmonitor/config.rs:atomic_write_json (L1196)`, `src/eastronsdmmonitor/config.rs:parse_value (L1527)`, `src/eastronsdmmonitor/config.rs:set_value (L1571)`, `src/eastronsdmmonitor/config.rs:handle_set (L1801)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-018** | `src/eastronsdmmonitor/config.rs:validate_config (L1023)`, `src/eastronsdmmonitor/config.rs:atomic_write_json (L1196)`, `src/eastronsdmmonitor/config.rs:unset_value (L1617)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1837)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-019** | `src/eastronsdmmonitor/config.rs:load_display (L1317)`, `src/eastronsdmmonitor/config_render.rs:render_tree (L212)`, `src/eastronsdmmonitor/config_render.rs:build_print_section (L341)`, `src/eastronsdmmonitor/config_render.rs:build_print_parameter (L368)`, `src/eastronsdmmonitor/config_render.rs:build_print_root (L501)`, `src/eastronsdmmonitor/config_render.rs:handle_print (L591)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-020** | `src/eastronsdmmonitor/config_render.rs:build_info_section (L399)`, `src/eastronsdmmonitor/config_render.rs:build_info_parameter (L433)`, `src/eastronsdmmonitor/config_render.rs:build_info_root (L533)`, `src/eastronsdmmonitor/config_render.rs:handle_info (L620)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-021** | `src/eastronsdmmonitor/config.rs:json_document (L920)`, `src/eastronsdmmonitor/config.rs:handle_print_raw (L1869)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-022** | `src/eastronsdmmonitor/config.rs:validate_config (L1023)`, `src/eastronsdmmonitor/config.rs:resolve_path (L1459)`, `src/eastronsdmmonitor/config.rs:parse_value (L1527)`, `src/eastronsdmmonitor/config.rs:handle_get (L1766)`, `src/eastronsdmmonitor/config.rs:handle_set (L1801)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1837)`, `src/eastronsdmmonitor/config_render.rs:build_print_root (L501)`, `src/eastronsdmmonitor/config_render.rs:build_info_root (L533)` |
| **REQ-023** | `src/eastronsdmmonitor/config.rs:load_display (L1317)`, `src/eastronsdmmonitor/config.rs:resolve_path (L1459)`, `src/eastronsdmmonitor/config.rs:set_value (L1571)`, `src/eastronsdmmonitor/config.rs:unset_value (L1617)`, `src/eastronsdmmonitor/config.rs:handle_get (L1766)`, `src/eastronsdmmonitor/config.rs:handle_set (L1801)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1837)`, `src/eastronsdmmonitor/config.rs:handle_print_raw (L1869)`, `src/eastronsdmmonitor/config_render.rs:handle_print (L591)`, `src/eastronsdmmonitor/config_render.rs:handle_info (L620)` |
| **REQ-026** | `src/eastronsdmmonitor/colors.rs:notification_colors (L73)`, `src/eastronsdmmonitor/version_check.rs:print_colored (L610)`, `src/eastronsdmmonitor/version_check.rs:report_failure (L623)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)`, `src/eastronsdmmonitor/version_check.rs:fetch_report_source (L764)` |
| **REQ-027** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/version_check.rs:format_report_row (L584)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)` |
| **REQ-028** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/version_check.rs:extract_crates_version (L533)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)` |
| **REQ-029** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/version_check.rs:endpoint (L106)`, `src/eastronsdmmonitor/version_check.rs:extract_github_version (L562)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)` |
| **REQ-030** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/version_check.rs:unknown_value (L596)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)`, `src/eastronsdmmonitor/version_check.rs:fetch_report_source (L764)` |
| **REQ-031** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)` |
| **REQ-032** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/management.rs:upgrade_command (L210)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-033** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-034** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/management.rs:upgrade_command (L210)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-035** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/management.rs:upgrade_command (L210)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-036** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/management.rs:upgrade_command (L210)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-037** | `src/eastronsdmmonitor/core.rs:dispatch (L242)`, `src/eastronsdmmonitor/management.rs:upgrade_command (L210)`, `src/eastronsdmmonitor/management.rs:cmd_upgrade (L261)` |
| **REQ-038** | `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-039** | `src/eastronsdmmonitor/management.rs:help_entry (L109)`, `src/eastronsdmmonitor/management.rs:build_help_text (L126)` |
| **REQ-040** | `src/eastronsdmmonitor/colors.rs:notification_colors (L73)`, `src/eastronsdmmonitor/config_render.rs:color_meaning (L301)` |
| **REQ-041** | `src/eastronsdmmonitor/colors.rs:notification_colors (L73)` |
| **REQ-042** | `src/eastronsdmmonitor/config.rs:validate_config (L1023)`, `src/eastronsdmmonitor/config.rs:version_check_disabled (L1389)`, `src/eastronsdmmonitor/config_render.rs:color_meaning (L301)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-043** | `src/eastronsdmmonitor/config.rs:version_check_disabled (L1389)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-044** | `src/eastronsdmmonitor/config.rs:version_check_disabled (L1389)`, `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-045** | `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-046** | `src/eastronsdmmonitor/version_check.rs:persist_cache (L492)`, `src/eastronsdmmonitor/version_check.rs:report_failure (L623)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)`, `src/eastronsdmmonitor/version_check.rs:run_version_report (L710)` |
| **REQ-047** | `src/eastronsdmmonitor/version_check.rs:parse_version (L508)`, `src/eastronsdmmonitor/version_check.rs:run_version_check (L660)` |
| **REQ-048** | `src/bin/sdm.rs:main (L16)`, `src/lib.rs:eastronsdmmonitor (L16)`, `src/main.rs:main (L19)` |
| **REQ-049** | `src/eastronsdmmonitor/config.rs:prune_default_values (L882)`, `src/eastronsdmmonitor/config.rs:validate_config (L1023)`, `src/eastronsdmmonitor/config.rs:ensure_bootstrapped (L1245)`, `src/eastronsdmmonitor/config.rs:load_strict (L1294)`, `src/eastronsdmmonitor/config.rs:effective_config (L1352)`, `src/eastronsdmmonitor/config.rs:set_value (L1571)`, `src/eastronsdmmonitor/config.rs:unset_value (L1617)`, `src/eastronsdmmonitor/config.rs:handle_get (L1766)`, `src/eastronsdmmonitor/config.rs:handle_set (L1801)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1837)` |
| **REQ-050** | `src/eastronsdmmonitor/config.rs:prune_default_values (L882)`, `src/eastronsdmmonitor/config.rs:set_value (L1571)`, `src/eastronsdmmonitor/config.rs:handle_set (L1801)` |
| **REQ-051** | `src/eastronsdmmonitor/config.rs:prune_default_values (L882)`, `src/eastronsdmmonitor/config.rs:ensure_bootstrapped (L1245)`, `src/eastronsdmmonitor/config.rs:set_value (L1571)`, `src/eastronsdmmonitor/config.rs:unset_value (L1617)`, `src/eastronsdmmonitor/config.rs:handle_set (L1801)`, `src/eastronsdmmonitor/config.rs:handle_unset (L1837)` |
| **REQ-052** | `src/eastronsdmmonitor/config.rs:ensure_bootstrapped (L1245)` |
| **REQ-053** | `src/eastronsdmmonitor/config.rs:validate_config (L1023)`, `src/eastronsdmmonitor/config.rs:load_strict (L1294)`, `src/eastronsdmmonitor/config.rs:effective_config (L1352)`, `src/eastronsdmmonitor/config.rs:handle_get (L1766)` |
| **REQ-054** | `src/eastronsdmmonitor/core.rs:dispatch (L242)` |
| **REQ-055** | `src/eastronsdmmonitor/service/supervisor.rs:start_slots (L643)` |
| **REQ-056** | `src/eastronsdmmonitor/core.rs:run (L324)`, `src/eastronsdmmonitor/service/supervisor.rs:stop_slots (L710)` |
| **REQ-067** | `src/eastronsdmmonitor/core.rs:run (L324)`, `src/eastronsdmmonitor/service/rest_api.rs:run (L106)` |
| **REQ-069** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:fetchStatus (L2435)`, `src/eastronsdmmonitor/service/web/sw.js (file)` |
| **REQ-070** | `src/eastronsdmmonitor/service/http.rs:handle_connection (L433)`, `src/eastronsdmmonitor/service/http.rs:read_request_body (L533)`, `src/eastronsdmmonitor/service/http.rs:parse_request (L585)` |
| **REQ-071** | `src/eastronsdmmonitor/service/rest_api.rs:run (L106)` |
| **REQ-075** | `src/eastronsdmmonitor/service/rest_api.rs:run (L106)` |
| **REQ-076** | `src/eastronsdmmonitor/service/rest_api.rs:run (L106)` |
| **REQ-077** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:fetchStatus (L2435)`, `src/eastronsdmmonitor/service/web/app.js:poll (L2477)` |
| **REQ-087** | `src/eastronsdmmonitor/config.rs:parse_meters (L469)`, `src/eastronsdmmonitor/config.rs:CAPTURE (L596)`, `src/eastronsdmmonitor/service/capture.rs:load (L83)`, `src/eastronsdmmonitor/service/capture.rs:publish (L187)`, `src/eastronsdmmonitor/service/rest_api.rs:handle_history (L319)` |
| **REQ-088** | `src/eastronsdmmonitor/config.rs:CAPTURE (L596)`, `src/eastronsdmmonitor/service/capture.rs:load (L83)`, `src/eastronsdmmonitor/service/capture.rs:run (L296)` |
| **REQ-089** | `src/eastronsdmmonitor/service/alerting.rs:deactivate_relay_with_retry (L504)`, `src/eastronsdmmonitor/service/alerting.rs:activate_relay (L539)`, `src/eastronsdmmonitor/service/bus.rs:read_metric (L135)`, `src/eastronsdmmonitor/service/bus.rs:write_single_coil (L188)`, `src/eastronsdmmonitor/service/capture.rs:acquire (L153)`, `src/eastronsdmmonitor/service/capture.rs:run (L296)`, `src/eastronsdmmonitor/service/meter.rs:read_metric (L114)`, `src/eastronsdmmonitor/service/meter.rs:write_single_coil (L179)` |
| **REQ-090** | `src/eastronsdmmonitor/service/bus.rs:read_metric (L135)`, `src/eastronsdmmonitor/service/meter.rs:read_metric (L114)` |
| **REQ-091** | `src/eastronsdmmonitor/service/capture.rs:acquire (L153)` |
| **REQ-092** | `src/eastronsdmmonitor/config.rs:CAPTURE (L596)`, `src/eastronsdmmonitor/service/capture.rs:load (L83)`, `src/eastronsdmmonitor/service/capture.rs:run (L296)` |
| **REQ-093** | `src/eastronsdmmonitor/config.rs:CAPTURE (L596)`, `src/eastronsdmmonitor/service/capture.rs:load (L83)`, `src/eastronsdmmonitor/service/capture.rs:checkpoint_shared (L243)`, `src/eastronsdmmonitor/service/capture.rs:run (L296)`, `src/eastronsdmmonitor/service/history.rs:save (L242)`, `src/eastronsdmmonitor/service/history.rs:write_dirty_snapshots (L600)` |
| **REQ-094** | `src/eastronsdmmonitor/service/capture.rs:run (L296)` |
| **REQ-095** | `src/eastronsdmmonitor/service/capture.rs:publish (L187)` |
| **REQ-096** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:deviceDisplayName (L1023)`, `src/eastronsdmmonitor/service/web/app.js:renderMeters (L2150)` |
| **REQ-097** | `src/eastronsdmmonitor/service/capture.rs:publish (L187)`, `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:renderMeters (L2150)` |
| **REQ-098** | `src/eastronsdmmonitor/config.rs:validate_data_dir (L502)`, `src/eastronsdmmonitor/config.rs:resolve_data_dir (L516)`, `src/eastronsdmmonitor/config.rs:CAPTURE (L596)`, `src/eastronsdmmonitor/service/capture.rs:load (L83)`, `src/eastronsdmmonitor/service/capture.rs:run (L296)` |
| **REQ-099** | `src/eastronsdmmonitor/config.rs:ALERTING (L640)`, `src/eastronsdmmonitor/service/alerting.rs:run (L799)`, `src/eastronsdmmonitor/service/capture.rs:publish (L187)` |
| **REQ-100** | `src/eastronsdmmonitor/config.rs:ALERTING (L640)`, `src/eastronsdmmonitor/service/alerting.rs:evaluate (L216)`, `src/eastronsdmmonitor/service/alerting.rs:run (L799)` |
| **REQ-101** | `src/eastronsdmmonitor/config.rs:ALERTING (L640)`, `src/eastronsdmmonitor/service/alerting.rs:evaluate (L216)`, `src/eastronsdmmonitor/service/alerting.rs:run (L799)` |
| **REQ-102** | `src/eastronsdmmonitor/service/alerting.rs:evaluate (L216)`, `src/eastronsdmmonitor/service/alerting.rs:run (L799)` |
| **REQ-103** | `src/eastronsdmmonitor/config.rs:validate_optional_token (L532)`, `src/eastronsdmmonitor/config.rs:ALERTING (L640)`, `src/eastronsdmmonitor/service/alerting.rs:run (L799)` |
| **REQ-104** | `src/eastronsdmmonitor/service/alerting.rs:run (L799)`, `src/eastronsdmmonitor/service/pushover.rs:send (L143)` |
| **REQ-105** | `src/eastronsdmmonitor/service/alerting.rs:run (L799)`, `src/eastronsdmmonitor/service/pushover.rs:send (L143)` |
| **REQ-106** | `src/eastronsdmmonitor/config.rs:parse_device (L481)`, `src/eastronsdmmonitor/config.rs:ALERTING (L640)`, `src/eastronsdmmonitor/service/alerting.rs:run (L799)` |
| **REQ-107** | `src/eastronsdmmonitor/service/alerting.rs:activate_relay (L539)`, `src/eastronsdmmonitor/service/alerting.rs:run (L799)`, `src/eastronsdmmonitor/service/bus.rs:write_single_coil (L188)`, `src/eastronsdmmonitor/service/meter.rs:write_single_coil (L179)` |
| **REQ-108** | `src/eastronsdmmonitor/service/alerting.rs:deactivate_relay_with_retry (L504)`, `src/eastronsdmmonitor/service/alerting.rs:run (L799)`, `src/eastronsdmmonitor/service/bus.rs:write_single_coil (L188)`, `src/eastronsdmmonitor/service/meter.rs:write_single_coil (L179)` |
| **REQ-109** | `src/eastronsdmmonitor/config.rs:redact_sensitive_config (L576)`, `src/eastronsdmmonitor/service/alerting.rs:publish (L570)`, `src/eastronsdmmonitor/service/alerting.rs:run (L799)` |
| **REQ-110** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:syncIosInstallGuidance (L493)`, `src/eastronsdmmonitor/service/web/app.js:updatePushUi (L1789)`, `src/eastronsdmmonitor/service/web/app.js:renderAlerting (L2248)` |
| **REQ-111** | `src/eastronsdmmonitor/config.rs:parse_debug_sections (L545)`, `src/eastronsdmmonitor/config.rs:LOGGING (L705)` |
| **REQ-112** | `src/eastronsdmmonitor/config.rs:parse_debug_sections (L545)`, `src/eastronsdmmonitor/config.rs:LOGGING (L705)`, `src/eastronsdmmonitor/service/alerting.rs:run (L799)`, `src/eastronsdmmonitor/service/bus.rs:read_metric (L135)`, `src/eastronsdmmonitor/service/bus.rs:write_single_coil (L188)`, `src/eastronsdmmonitor/service/syslog.rs:debug (L235)` |
| **REQ-113** | `src/eastronsdmmonitor/service/syslog.rs:open (L159)` |
| **REQ-114** | `src/eastronsdmmonitor/service/http.rs:handle_connection (L433)`, `src/eastronsdmmonitor/service/http.rs:read_request_body (L533)`, `src/eastronsdmmonitor/service/http.rs:parse_request (L585)` |
| **REQ-115** | `src/eastronsdmmonitor/service/rest_api.rs:handle_history (L319)`, `src/eastronsdmmonitor/service/web/app.js:computeChartModel (L1042)` |
| **REQ-116** | `src/eastronsdmmonitor/service/rest_api.rs:handle_history (L319)` |
| **REQ-117** | `src/eastronsdmmonitor/service/rest_api.rs:handle_push_subscribe (L365)`, `src/eastronsdmmonitor/service/rest_api.rs:handle_push_unsubscribe (L408)`, `src/eastronsdmmonitor/service/rest_api.rs:handle_push_test (L437)`, `src/eastronsdmmonitor/service/web/app.js:prefetchVapidPublicKey (L1838)`, `src/eastronsdmmonitor/service/web/app.js:initServiceWorkerAndPush (L1875)`, `src/eastronsdmmonitor/service/web/app.js:toggleWebPushSubscription (L1913)`, `src/eastronsdmmonitor/service/web_push.rs:subscribe (L401)`, `src/eastronsdmmonitor/service/web_push.rs:unsubscribe (L444)`, `src/eastronsdmmonitor/service/web_push.rs:send_test (L511)`, `src/eastronsdmmonitor/service/web_push.rs:validate_subscription (L924)` |
| **REQ-118** | `src/eastronsdmmonitor/service/rest_api.rs:handle_push_test (L437)`, `src/eastronsdmmonitor/service/web_push.rs:send (L203)`, `src/eastronsdmmonitor/service/web_push.rs:send_alert (L474)`, `src/eastronsdmmonitor/service/web_push.rs:send_test (L511)`, `src/eastronsdmmonitor/service/web_push.rs:dispatch_payload (L550)` |
| **REQ-119** | `src/eastronsdmmonitor/service/web_push.rs:send (L203)`, `src/eastronsdmmonitor/service/web_push.rs:send_alert (L474)`, `src/eastronsdmmonitor/service/web_push.rs:dispatch_payload (L550)` |
| **REQ-120** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:showAuthBanner (L1748)`, `src/eastronsdmmonitor/service/web/app.js:prefetchVapidPublicKey (L1838)`, `src/eastronsdmmonitor/service/web/app.js:initServiceWorkerAndPush (L1875)`, `src/eastronsdmmonitor/service/web/app.js:toggleWebPushSubscription (L1913)`, `src/eastronsdmmonitor/service/web/app.js:fetchStatus (L2435)` |
| **REQ-121** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:detectDeviceProfile (L407)`, `src/eastronsdmmonitor/service/web/app.js:applyDeviceProfile (L508)` |
| **REQ-122** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:syncIosInstallGuidance (L493)`, `src/eastronsdmmonitor/service/web/app.js:applyDeviceProfile (L508)`, `src/eastronsdmmonitor/service/web/app.js:updatePushUi (L1789)` |
| **REQ-123** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:updatePushUi (L1789)`, `src/eastronsdmmonitor/service/web/app.js:prefetchVapidPublicKey (L1838)`, `src/eastronsdmmonitor/service/web/app.js:initServiceWorkerAndPush (L1875)`, `src/eastronsdmmonitor/service/web/app.js:toggleWebPushSubscription (L1913)`, `src/eastronsdmmonitor/service/web/sw.js (file)` |
| **REQ-124** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:computeGaugeModel (L560)`, `src/eastronsdmmonitor/service/web/app.js:renderPowerGauge (L731)` |
| **REQ-125** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:computeChartModel (L1042)`, `src/eastronsdmmonitor/service/web/app.js:renderHistoryChart (L1385)` |
| **REQ-126** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:computeChartModel (L1042)`, `src/eastronsdmmonitor/service/web/app.js:renderHistoryLegend (L1339)`, `src/eastronsdmmonitor/service/web/app.js:renderHistoryChart (L1385)` |
| **REQ-127** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:computeZoomWindow (L985)`, `src/eastronsdmmonitor/service/web/app.js:renderHistoryChart (L1385)` |
| **REQ-128** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:THEME_PALETTES (L48)`, `src/eastronsdmmonitor/service/web/app.js:getThemePalette (L248)`, `src/eastronsdmmonitor/service/web/app.js:detectThemePreference (L264)`, `src/eastronsdmmonitor/service/web/app.js:applyTheme (L325)`, `src/eastronsdmmonitor/service/web/app.js:initTheme (L369)` |
| **REQ-129** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:detectThemePreference (L264)`, `src/eastronsdmmonitor/service/web/app.js:applyTheme (L325)`, `src/eastronsdmmonitor/service/web/app.js:initTheme (L369)` |
| **REQ-130** | `src/eastronsdmmonitor/config.rs:HTTP (L349)`, `src/eastronsdmmonitor/config.rs:REST (L372)`, `src/eastronsdmmonitor/config.rs:SCHEMA (L762)`, `src/eastronsdmmonitor/config.rs:validate_config (L1023)` |
| **REQ-131** | `src/eastronsdmmonitor/service/rest_api.rs:run (L106)`, `src/eastronsdmmonitor/service/supervisor.rs:start_slots (L643)`, `src/eastronsdmmonitor/service/supervisor.rs:stop_slots (L710)` |
| **REQ-132** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:deviceDisplayName (L1023)`, `src/eastronsdmmonitor/service/web/app.js:computeChartModel (L1042)`, `src/eastronsdmmonitor/service/web/app.js:renderHistoryLegend (L1339)`, `src/eastronsdmmonitor/service/web/app.js:renderMeters (L2150)` |
| **REQ-133** | `src/eastronsdmmonitor/service/web/app.js (file)`, `src/eastronsdmmonitor/service/web/app.js:computeChartModel (L1042)` |
| **REQ-134** | `src/eastronsdmmonitor/config.rs:AUTO_UPDATE (L728)`, `src/eastronsdmmonitor/config.rs:SCHEMA (L762)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1576)` |
| **REQ-135** | `src/eastronsdmmonitor/config.rs:AUTO_UPDATE (L728)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1576)` |
| **REQ-136** | `src/eastronsdmmonitor/service/auto_update.rs:validate_https_url (L213)`, `src/eastronsdmmonitor/service/auto_update.rs:get_bytes (L262)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1576)` |
| **REQ-137** | `src/eastronsdmmonitor/service/auto_update.rs:check_dir_writable (L462)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1576)` |
| **REQ-138** | `src/eastronsdmmonitor/service/auto_update.rs:extract_bundle_binaries (L507)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1576)` |
| **REQ-139** | `src/eastronsdmmonitor/service/auto_update.rs:smoke_test_binary (L680)`, `src/eastronsdmmonitor/service/auto_update.rs:install_staged_binaries (L746)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1576)` |
| **REQ-140** | `src/eastronsdmmonitor/service/auto_update.rs:run (L1576)` |
| **REQ-141** | `src/eastronsdmmonitor/service/auto_update.rs:run (L1576)`, `src/eastronsdmmonitor/service/supervisor.rs:set_alert_phase (L275)` |
| **REQ-142** | `src/eastronsdmmonitor/service/auto_update.rs:write_pending_update_marker (L816)`, `src/eastronsdmmonitor/service/auto_update.rs:production_restart (L1044)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1576)`, `src/eastronsdmmonitor/service/supervisor.rs:request_exec_restart (L297)` |
| **REQ-143** | `src/eastronsdmmonitor/config.rs:AUTO_UPDATE (L728)`, `src/eastronsdmmonitor/service/auto_update.rs:run (L1576)` |
| **TST-008** | `src/eastronsdmmonitor/config.rs:load_display (L1317)` |
