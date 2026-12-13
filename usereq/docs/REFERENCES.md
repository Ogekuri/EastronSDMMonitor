# Files Structure
```
.
└── src
    ├── bin
    │   └── sdm.rs
    ├── eastronsdmmonitor
    │   ├── colors.rs
    │   ├── config_render.rs
    │   ├── config.rs
    │   ├── core.rs
    │   ├── management.rs
    │   ├── mod.rs
    │   ├── service
    │   │   ├── capture.rs
    │   │   ├── history.rs
    │   │   ├── http.rs
    │   │   ├── lifecycle.rs
    │   │   ├── meter.rs
    │   │   ├── mod.rs
    │   │   ├── pid_file.rs
    │   │   ├── rest_api.rs
    │   │   ├── signal_hub.rs
    │   │   ├── supervisor.rs
    │   │   ├── syslog.rs
    │   │   ├── system_metrics.rs
    │   │   ├── web
    │   │   │   └── app.js
    │   │   └── web_app.rs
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

### fn `pub fn color_config() -> &'static Value` (L46-51)

- const `static CONFIG: OnceLock<Value> = OnceLock::new();` `priv` (L47)
### fn `pub fn palette() -> &'static Map<String, Value>` (L60-64)

### fn `pub fn notification_colors() -> NotificationColors` (L73-87)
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
|`color_config`|fn|pub|46-51|pub fn color_config() -> &'static Value|
|`CONFIG`|const|priv|47||
|`palette`|fn|pub|60-64|pub fn palette() -> &'static Map<String, Value>|
|`notification_colors`|fn|pub|73-87|pub fn notification_colors() -> NotificationColors|


---

# config.rs | Rust | 1323L | 70 symbols | 8 imports | 450 comments
> Path: `src/eastronsdmmonitor/config.rs`

## Imports
```
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use serde_json::{Map, Value};
use super::management::PROGRAM_NAME;
```

## Definitions

- const `pub const CONFIG_DIR_SEGMENTS: [&str; 2] = [".config", PROGRAM_NAME];` (L39)
- @brief Global configuration directory segments relative to `$HOME`.
- @details Resolves to `$HOME/.config/eastronsdmmonitor` (CTN-008).
- const `pub const CONFIG_FILE_NAME: &str = "config.json";` (L42)
- @brief Global configuration JSON file name.
- const `pub const VERSION_CHECK_SECTION_TOKEN: &str = "version_check";` (L45)
- @brief Canonical token of the version-check schema section.
- const `pub const DISABLE_VERSION_CHECK_PARAM_TOKEN: &str = "disable-version-check";` (L48)
- @brief Canonical token of the automatic-check suppression parameter.
- const `pub const DISABLE_VERSION_CHECK_ENUM: &[&str] = &["no", "yes"];` (L51)
- @brief Ordered allowed values of the suppression parameter (Selection, REQ-042).
- const `pub const DISABLE_VERSION_CHECK_ENABLED_VALUE: &str = "yes";` (L54)
- @brief Enum token suppressing the automatic online check (REQ-043).
- const `pub const DISABLE_VERSION_CHECK_DEFAULT_VALUE: &str = "no";` (L57)
- @brief Schema default keeping the automatic online check enabled (REQ-042).
### struct `pub struct ParamSpec` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L64-75)
- @brief Canonical CLI path token of the parameter.
- @brief Schema type label rendered in `--info` headings.

### impl `impl ParamSpec` `priv` (L77-109)
- @brief Render the constraints fragment placed after the type label.
- @details Counts the allowed values of the Selection parameter.
- @return Constraint summary, for example `2 allowed values`.
- fn `pub fn constraints(&self) -> String` (L81-87)
  - @brief Render the constraints fragment placed after the type label.
  - @details Counts the allowed values of the Selection parameter.
  - @return Constraint summary, for example `2 allowed values`.
- fn `pub fn allowed_values(&self) -> String` (L91-97)
  - @brief Render the comma-separated list of allowed values.
  - @return Allowed values joined by `, `.
- fn `pub fn allows(&self, value: &str) -> bool` (L102-108)
  - @brief Report whether one raw value is an allowed enum token.
  - @param value Raw value to test (case-sensitive).
  - @return `true` when `value` equals one allowed token.

### struct `pub struct SectionSpec` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L116-123)
- @brief Canonical CLI path token of the section.
- @brief Concise English description rendered in `--print` and `--info`.

### impl `impl SectionSpec` `priv` (L125-135)
- @brief Look up a parameter descriptor by canonical token.
- @details Case-sensitive comparison (REQ-022). Complexity: O(number of parameters).
- @param token Exact parameter path token.
- fn `pub fn param(&self, token: &str) -> Option<&'static ParamSpec>` (L130-134)
  - @brief Look up a parameter descriptor by canonical token.
  - @details Case-sensitive comparison (REQ-022). Complexity: O(number of parameters).
  - @param token Exact parameter path token.
  - @return Matching descriptor, or `None` when absent.

- const `pub const DISABLE_VERSION_CHECK_PARAM: ParamSpec = ParamSpec {` (L138)
- @brief Schema descriptor of the automatic-check suppression parameter (REQ-042).
- const `pub const VERSION_CHECK_SECTION: SectionSpec = SectionSpec {` (L147)
- @brief Schema descriptor of the version-check section.
### fn `pub fn parse_meters(text: &str) -> Option<Vec<(std::net::SocketAddr, u8)>>` (L156-171)
- @brief Decode unique meter identities; reject broadcast units, zero ports and duplicate aliases.
- @param text Comma-separated socket/unit pairs; empty denotes no meters.
- @return Canonical socket addresses and unit numbers in configuration order.

- const `pub const CAPTURE: SectionSpec = SectionSpec {` (L175)
- @brief Capture settings stored as schema-validated string operands.
- @satisfies REQ-087 REQ-088 REQ-092 REQ-093
- const `pub const SCHEMA: &[SectionSpec] = &[VERSION_CHECK_SECTION, CAPTURE];` (L217)
### fn `pub fn schema() -> &'static [SectionSpec]` (L221-223)
- @brief Access the canonical configuration schema.
- @return Ordered slice of section descriptors.

### fn `pub fn section(token: &str) -> Option<&'static SectionSpec>` (L234-236)
- @brief Look up one schema section descriptor by canonical token.
- @details Public schema access point (DES-058): cross-module consumers
(renderers, documentation builders) resolve sections through
this function instead of module-private indices; `token`
equals the CLI path token byte for byte (REQ-022). Complexity:
O(number of sections).
- @param token Exact section path token (case-sensitive).
- @return Matching descriptor, or `None` when absent.
- @satisfies DES-010 DES-058

### struct `pub struct ConfigError` `#[derive(Debug, Clone, PartialEq, Eq)]` (L243-246)
- @brief Diagnostic message printed on stderr.

### impl `impl ConfigError` `priv` (L248-257)
- @brief Build one configuration error from a diagnostic message.
- @param message Diagnostic message (English, single line).
- @return Error value carrying `message`.
- fn `pub fn new(message: impl Into<String>) -> Self` (L252-256)
  - @brief Build one configuration error from a diagnostic message.
  - @param message Diagnostic message (English, single line).
  - @return Error value carrying `message`.

### impl `impl fmt::Display for ConfigError` `priv` (L259-266)
- @brief Render the diagnostic message.
- @param f Output formatter.
- @return `fmt::Result` of the formatter.
- fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L263-265)
  - @brief Render the diagnostic message.
  - @param f Output formatter.
  - @return `fmt::Result` of the formatter.

- impl `impl std::error::Error for ConfigError {}` `priv` (L268)
### fn `pub fn config_path(home: &Path) -> PathBuf` (L277-282)
- @brief Resolve the absolute global configuration file path.
- @details Joins the home directory (derived from `$HOME` by the caller,
CTN-008) with `CONFIG_DIR_SEGMENTS` and `CONFIG_FILE_NAME`.
No project-local configuration layer exists. Complexity: O(1).
- @param home Home directory base path.
- @return Absolute path of the global configuration JSON file.
- @satisfies CTN-008 DES-011

### fn `pub fn default_config() -> Value` (L292-315)

### fn `pub fn prune_default_values(payload: &Value) -> Value` (L329-356)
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

### fn `pub fn json_document(value: &Value) -> String` (L367-371)
- @brief Serialize one JSON value as one compact JSON document.
- @details Mirrors the default separators of the reference implementation
(`, ` between members and `: ` after keys), so `--get` output
and the version-check cache keep their established byte layout;
strings use the standard JSON escaping, non-ASCII characters are
emitted literally. Complexity: O(value size).
- @param value JSON value to serialize.
- @return Compact JSON document text.
- @satisfies REQ-016 REQ-021

### fn `fn write_json(value: &Value, text: &mut String)` `priv` (L378-408)
- @brief Recursive worker of `json_document`.
- @details Appends the serialized form of `value` to `text`. Complexity:
O(value size).
- @param value JSON value to serialize.
- @param text Output accumulator, mutated in place.

### fn `pub fn json_type_name(value: &Value) -> &'static str` (L413-422)
- @brief Name the JSON type of one value for diagnostics.
- @param value JSON value to name.
- @return One of `object`, `array`, `string`, `number`, `boolean`, `null`.

### fn `fn quoted(token: &str) -> String` `priv` (L427-429)
- @brief Wrap one token in single quotes for diagnostics.
- @param token Token to quote.
- @return `'<token>'`.

### fn `fn bracketed(tokens: &[&str]) -> String` `priv` (L434-437)
- @brief Render a sorted token list in bracketed form for diagnostics.
- @param tokens Tokens to quote and join.
- @return `['a', 'b']`-shaped list text.

### fn `fn sorted(tokens: &mut Vec<&str>)` `priv` (L441-444)
- @brief Sort and deduplicate a mutable token vector in place.
- @param tokens Token vector to order (byte order, as Python `sorted` for ASCII).

### fn `fn unknown_keys_message(prefix: &str, label: &str, unknown: &[&str]) -> String` `priv` (L453-455)
- @brief Build an unknown-key diagnostic.
- @details Absent schema members are valid sparse storage (REQ-053), so
only unknown keys produce mismatch diagnostics.
- @param prefix Message prefix naming the mismatched level.
- @param label Label of the unknown-key clause.
- @param unknown Unknown keys.
- @return Diagnostic naming the unknown keys.

### fn `pub fn validate_config(payload: &Value) -> Result<(), ConfigError>` (L470-530)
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
- @satisfies DES-010 REQ-017 REQ-018 REQ-022 REQ-042 REQ-049 REQ-053

### fn `fn open_temporary(path: &Path) -> io::Result<File>` `priv` (L539-545)
- @brief Open the same-directory temporary file used by the atomic write.
- @details `create_new` guarantees exclusivity (never truncates an
existing file); on Unix the file is created with mode `0600`
like `mkstemp`. Complexity: O(1).
- @param path Temporary file path.
- @return Opened write-only file handle.
- @exception io::Error When the file exists or cannot be created.

### fn `fn read_prior_mode(path: &Path) -> Option<u32>` `priv` (L553-565)
- @brief Read the permission bits of an existing target file.
- @details On Unix returns the `0o777` mask of the current file mode, or
`None` when the target does not exist; other platforms always
return `None` (no mode preservation).
- @param path Target file path.
- @return Permission bits, or `None`.

### fn `fn apply_prior_mode(temporary_path: &Path, mode: Option<u32>) -> io::Result<()>` `priv` (L573-581)
- @brief Apply prior permission bits to the temporary file.
- @details No-op without prior bits or on non-Unix platforms. Complexity: O(1).
- @param temporary_path Temporary file path.
- @param mode Permission bits read by `read_prior_mode`.
- @return `Ok(())` after applying the mode.
- @exception io::Error When the mode cannot be applied.

### fn `fn commit_temporary(` `priv` (L594-607)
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

- const `static TEMPORARY_COUNTER: AtomicU64 = AtomicU64::new(0);` `priv` (L610)
- @brief Monotonic counter keeping temporary file names unique per process.
### fn `pub fn atomic_write_json(path: &Path, payload: &Value) -> Result<(), ConfigError>` (L630-665)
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

### fn `pub fn ensure_bootstrapped(path: &Path) -> Result<(), ConfigError>` (L679-694)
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

### fn `pub fn read_payload(path: &Path) -> Result<Value, ConfigError>` (L703-714)
- @brief Read and parse the persisted configuration JSON document.
- @details Requires an existing file, reads it as UTF-8 text, and parses
the JSON document; every failure raises without returning a
partial result (REQ-023). Complexity: O(file length).
- @param path Global configuration file path.
- @return Parsed JSON payload.
- @exception ConfigError When the file is absent, unreadable, or malformed JSON.

### fn `pub fn load_strict(path: &Path) -> Result<Value, ConfigError>` (L728-732)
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

### fn `pub fn load_display(path: &Path) -> Result<Value, ConfigError>` (L751-773)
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

### fn `pub fn effective_config(payload: &Value) -> Value` (L786-809)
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

### fn `pub fn version_check_disabled(path: &Path) -> bool` (L823-830)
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

### enum `pub enum ConfigPath` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L836-846)
- @brief Whole-section path `Section`.
- @brief Parameter path `Section:Parameter`.

### impl `impl ConfigPath` `priv` (L848-868)
- @brief Access the owning section descriptor.
- @return Section descriptor of the resolved path.
- const `pub const fn section(&self) -> &'static SectionSpec` (L851)
  - @brief Access the owning section descriptor.
  - @return Section descriptor of the resolved path.
- fn `pub fn canonical_path(&self) -> String` (L860-867)
  - @brief Render the canonical path text.
  - @return `Section` or `Section:Parameter`.

### fn `fn valid_sections() -> String` `priv` (L872-879)
- @brief Render the comma-separated list of valid section tokens.
- @return Valid sections, or the empty-schema explanation.

### fn `pub fn resolve_path(path: &str) -> Result<ConfigPath, ConfigError>` (L893-933)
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

### fn `pub fn get_value<'a>(payload: &'a Value, path: &ConfigPath) -> &'a Value` (L943-949)
- @brief Extract the JSON value stored at a resolved path.
- @details Depth 1 yields the section object; depth 2 yields the
parameter value; the caller serializes it with `json_document`.
Complexity: O(1).
- @param payload Validated or schema-shaped configuration payload.
- @param path Resolved path from `resolve_path`.
- @return Reference to the stored value.
- @pre `payload` holds the section and parameter keys of `path`.

### fn `pub fn parse_value(spec: &ParamSpec, raw: &str) -> Result<String, ConfigError>` (L961-971)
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

### fn `fn root_mut(payload: &mut Value) -> Result<&mut Map<String, Value>, ConfigError>` `priv` (L979-986)
- @brief Borrow the mutable root object of a payload.
- @details Panic-free replacement for `Value` index mutation: a non-object
root yields a `ConfigError` instead of a panic.
- @param payload Payload owning the root object.
- @return Mutable reference to the root object.
- @exception ConfigError When the root is not a JSON object.

### fn `pub fn set_value(payload: &Value, path: &str, raw: &str) -> Result<Value, ConfigError>` (L1005-1035)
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

### fn `pub fn unset_value(payload: &Value, path: &str) -> Result<Value, ConfigError>` (L1051-1070)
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

### fn `pub fn operand_values(` (L1084-1107)

### fn `pub fn usage_examples(flag: &str) -> String` (L1117-1162)
- @brief Build schema-valid usage examples for one configuration flag.
- @details Examples derive from the first schema section so they always
carry complete canonical paths and real schema-valid values
(REQ-022); with an empty schema the generic `<Path>`
placeholder documents that every path is rejected.
Complexity: O(1).
- @param flag Exact flag token (for example `--set`).
- @return ` or `-joined example command operands.

### fn `pub fn fail(error: &ConfigError, err: &mut dyn Write) -> io::Result<i32>` (L1172-1175)
- @brief Report a configuration failure and yield the exit status.
- @details Diagnostics go to the error writer with an `Error:` prefix; the
success writer stays untouched so no partial output exists
(REQ-023). Complexity: O(message length).
- @param error Failure carrying the diagnostic message.
- @param err Writer receiving the diagnostic line.
- @return `Ok(1)` after the write (exit status 1, REQ-023).
- @exception io::Error When the writer fails.

### fn `fn single(operands: Vec<String>) -> String` `priv` (L1180-1182)
- @brief Pop the single operand of a validated one-operand list.
- @param operands Operand list validated to hold exactly one token.
- @return The operand.

### fn `pub fn handle_get(` (L1200-1220)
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

### fn `pub fn handle_set(` (L1235-1257)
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

### fn `pub fn handle_unset(` (L1271-1289)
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

### fn `pub fn handle_print_raw(` (L1303-1323)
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
|`CONFIG_DIR_SEGMENTS`|const|pub|39||
|`CONFIG_FILE_NAME`|const|pub|42||
|`VERSION_CHECK_SECTION_TOKEN`|const|pub|45||
|`DISABLE_VERSION_CHECK_PARAM_TOKEN`|const|pub|48||
|`DISABLE_VERSION_CHECK_ENUM`|const|pub|51||
|`DISABLE_VERSION_CHECK_ENABLED_VALUE`|const|pub|54||
|`DISABLE_VERSION_CHECK_DEFAULT_VALUE`|const|pub|57||
|`ParamSpec`|struct|pub|64-75|pub struct ParamSpec|
|`ParamSpec`|impl|priv|77-109|impl ParamSpec|
|`ParamSpec.constraints`|fn|pub|81-87|pub fn constraints(&self) -> String|
|`ParamSpec.allowed_values`|fn|pub|91-97|pub fn allowed_values(&self) -> String|
|`ParamSpec.allows`|fn|pub|102-108|pub fn allows(&self, value: &str) -> bool|
|`SectionSpec`|struct|pub|116-123|pub struct SectionSpec|
|`SectionSpec`|impl|priv|125-135|impl SectionSpec|
|`SectionSpec.param`|fn|pub|130-134|pub fn param(&self, token: &str) -> Option<&'static Param...|
|`DISABLE_VERSION_CHECK_PARAM`|const|pub|138||
|`VERSION_CHECK_SECTION`|const|pub|147||
|`parse_meters`|fn|pub|156-171|pub fn parse_meters(text: &str) -> Option<Vec<(std::net::...|
|`CAPTURE`|const|pub|175||
|`SCHEMA`|const|pub|217||
|`schema`|fn|pub|221-223|pub fn schema() -> &'static [SectionSpec]|
|`section`|fn|pub|234-236|pub fn section(token: &str) -> Option<&'static SectionSpec>|
|`ConfigError`|struct|pub|243-246|pub struct ConfigError|
|`ConfigError`|impl|priv|248-257|impl ConfigError|
|`ConfigError.new`|fn|pub|252-256|pub fn new(message: impl Into<String>) -> Self|
|`fmt`|impl|priv|259-266|impl fmt::Display for ConfigError|
|`fmt.fmt`|fn|priv|263-265|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
|`std`|impl|priv|268|impl std::error::Error for ConfigError {}|
|`config_path`|fn|pub|277-282|pub fn config_path(home: &Path) -> PathBuf|
|`default_config`|fn|pub|292-315|pub fn default_config() -> Value|
|`prune_default_values`|fn|pub|329-356|pub fn prune_default_values(payload: &Value) -> Value|
|`json_document`|fn|pub|367-371|pub fn json_document(value: &Value) -> String|
|`write_json`|fn|priv|378-408|fn write_json(value: &Value, text: &mut String)|
|`json_type_name`|fn|pub|413-422|pub fn json_type_name(value: &Value) -> &'static str|
|`quoted`|fn|priv|427-429|fn quoted(token: &str) -> String|
|`bracketed`|fn|priv|434-437|fn bracketed(tokens: &[&str]) -> String|
|`sorted`|fn|priv|441-444|fn sorted(tokens: &mut Vec<&str>)|
|`unknown_keys_message`|fn|priv|453-455|fn unknown_keys_message(prefix: &str, label: &str, unknow...|
|`validate_config`|fn|pub|470-530|pub fn validate_config(payload: &Value) -> Result<(), Con...|
|`open_temporary`|fn|priv|539-545|fn open_temporary(path: &Path) -> io::Result<File>|
|`read_prior_mode`|fn|priv|553-565|fn read_prior_mode(path: &Path) -> Option<u32>|
|`apply_prior_mode`|fn|priv|573-581|fn apply_prior_mode(temporary_path: &Path, mode: Option<u...|
|`commit_temporary`|fn|priv|594-607|fn commit_temporary(|
|`TEMPORARY_COUNTER`|const|priv|610||
|`atomic_write_json`|fn|pub|630-665|pub fn atomic_write_json(path: &Path, payload: &Value) ->...|
|`ensure_bootstrapped`|fn|pub|679-694|pub fn ensure_bootstrapped(path: &Path) -> Result<(), Con...|
|`read_payload`|fn|pub|703-714|pub fn read_payload(path: &Path) -> Result<Value, ConfigE...|
|`load_strict`|fn|pub|728-732|pub fn load_strict(path: &Path) -> Result<Value, ConfigEr...|
|`load_display`|fn|pub|751-773|pub fn load_display(path: &Path) -> Result<Value, ConfigE...|
|`effective_config`|fn|pub|786-809|pub fn effective_config(payload: &Value) -> Value|
|`version_check_disabled`|fn|pub|823-830|pub fn version_check_disabled(path: &Path) -> bool|
|`ConfigPath`|enum|pub|836-846|pub enum ConfigPath|
|`ConfigPath`|impl|priv|848-868|impl ConfigPath|
|`ConfigPath.fn`|const|pub|851||
|`ConfigPath.canonical_path`|fn|pub|860-867|pub fn canonical_path(&self) -> String|
|`valid_sections`|fn|priv|872-879|fn valid_sections() -> String|
|`resolve_path`|fn|pub|893-933|pub fn resolve_path(path: &str) -> Result<ConfigPath, Con...|
|`get_value`|fn|pub|943-949|pub fn get_value<'a>(payload: &'a Value, path: &ConfigPat...|
|`parse_value`|fn|pub|961-971|pub fn parse_value(spec: &ParamSpec, raw: &str) -> Result...|
|`root_mut`|fn|priv|979-986|fn root_mut(payload: &mut Value) -> Result<&mut Map<Strin...|
|`set_value`|fn|pub|1005-1035|pub fn set_value(payload: &Value, path: &str, raw: &str) ...|
|`unset_value`|fn|pub|1051-1070|pub fn unset_value(payload: &Value, path: &str) -> Result...|
|`operand_values`|fn|pub|1084-1107|pub fn operand_values(|
|`usage_examples`|fn|pub|1117-1162|pub fn usage_examples(flag: &str) -> String|
|`fail`|fn|pub|1172-1175|pub fn fail(error: &ConfigError, err: &mut dyn Write) -> ...|
|`single`|fn|priv|1180-1182|fn single(operands: Vec<String>) -> String|
|`handle_get`|fn|pub|1200-1220|pub fn handle_get(|
|`handle_set`|fn|pub|1235-1257|pub fn handle_set(|
|`handle_unset`|fn|pub|1271-1289|pub fn handle_unset(|
|`handle_print_raw`|fn|pub|1303-1323|pub fn handle_print_raw(|


---

# config_render.rs | Rust | 632L | 30 symbols | 6 imports | 223 comments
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
- fn `pub fn new(` (L102-118)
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

### fn `fn emit_node(` `priv` (L233-266)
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

### fn `fn current_value<'a>(payload: &'a Value, section_token: &str, param: &ParamSpec) -> &'a str` `priv` (L319-323)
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

### fn `pub fn build_info_parameter(section: &SectionSpec, param: &ParamSpec) -> ConfigNode` (L433-487)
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

### fn `pub fn build_print_root(payload: &Value, path: Option<&str>) -> Result<ConfigNode, ConfigError>` (L500-522)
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

### fn `pub fn build_info_root(path: Option<&str>) -> Result<ConfigNode, ConfigError>` (L532-547)
- @brief Build the display root for `--info`.
- @details Same node set as `--print` with documentation headings and
detail formatters; a requested path renders that node as the
unconnected display root with its descendants (REQ-020).
- @param path Raw canonical path, or `None` for the whole schema.
- @return Display root node.
- @exception ConfigError When `config::resolve_path` rejects the path (REQ-022).
- @satisfies REQ-020 REQ-022 DES-058

### fn `fn render_tree_command(` `priv` (L561-572)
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

### fn `pub fn handle_print(` (L590-603)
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

### fn `pub fn handle_info(` (L619-632)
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
|`ConfigNode.new`|fn|pub|102-118|pub fn new(|
|`display_width`|fn|pub|128-130|pub fn display_width(text: &str) -> usize|
|`format_table`|fn|pub|150-196|pub fn format_table(headers: &[&str], rows: &[Vec<String>...|
|`render_tree`|fn|pub|212-222|pub fn render_tree(root: &ConfigNode) -> String|
|`emit_node`|fn|priv|233-266|fn emit_node(|
|`json_string`|fn|priv|273-275|fn json_string(text: &str) -> String|
|`selection_rows`|fn|priv|281-290|fn selection_rows(param: &ParamSpec, current: &str) -> Ve...|
|`color_meaning`|fn|pub|301-310|pub fn color_meaning(token: &str) -> String|
|`current_value`|fn|priv|319-323|fn current_value<'a>(payload: &'a Value, section_token: &...|
|`section_heading`|fn|priv|329-334|fn section_heading(section: &SectionSpec) -> String|
|`build_print_section`|fn|pub|341-357|pub fn build_print_section(section: &SectionSpec, payload...|
|`build_print_parameter`|fn|pub|368-390|pub fn build_print_parameter(section: &SectionSpec, param...|
|`build_info_section`|fn|pub|399-421|pub fn build_info_section(section: &SectionSpec) -> Confi...|
|`build_info_parameter`|fn|pub|433-487|pub fn build_info_parameter(section: &SectionSpec, param:...|
|`build_print_root`|fn|pub|500-522|pub fn build_print_root(payload: &Value, path: Option<&st...|
|`build_info_root`|fn|pub|532-547|pub fn build_info_root(path: Option<&str>) -> Result<Conf...|
|`render_tree_command`|fn|priv|561-572|fn render_tree_command(|
|`handle_print`|fn|pub|590-603|pub fn handle_print(|
|`handle_info`|fn|pub|619-632|pub fn handle_info(|


---

# core.rs | Rust | 339L | 27 symbols | 7 imports | 134 comments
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

### struct `struct RuntimeTransport<'a>` `priv` (L153-160)
- @brief Runtime providing the HTTPS transport.
- @brief Cache file path derived from the runtime home directory (DES-007).

### impl `impl RuntimeTransport<'_>` `priv` (L162-180)
- @brief Bind one runtime and capture its clock and cache path.
- @details An unresolvable home directory yields an empty cache path
- fn `fn new(runtime: &mut dyn Runtime) -> RuntimeTransport<'_>` `priv` (L168-179)
  - @brief Bind one runtime and capture its clock and cache path.
  - @details An unresolvable home directory yields an empty cache path
whose best-effort writes are ignored (REQ-046). Complexity: O(1).
  - @param runtime Runtime providing the clock, the home directory, and the transport.
  - @return Adapter holding the runtime and the captured values.

### impl `impl Transport for RuntimeTransport<'_>` `priv` (L182-190)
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

### fn `pub fn dispatch(` (L242-311)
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

### fn `pub fn run() -> i32` (L321-339)
- @brief Execute the CLI with the process arguments and the real I/O boundary.
- @details Collects the process arguments (non-UTF-8 arguments are
converted lossily), binds `SystemRuntime`, locks the process
stdout and stderr, and runs `dispatch`; an I/O failure of the
output writers prints `Error: <cause>` on stderr and yields
exit code `1`. Complexity: O(argument count) plus dispatch cost.
- @return Process exit code.
- @satisfies REQ-001 REQ-002 REQ-007 PRJ-003 PRJ-006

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
|`RuntimeTransport`|struct|priv|153-160|struct RuntimeTransport<'a>|
|`RuntimeTransport`|impl|priv|162-180|impl RuntimeTransport<'_>|
|`RuntimeTransport.new`|fn|priv|168-179|fn new(runtime: &mut dyn Runtime) -> RuntimeTransport<'_>|
|`RuntimeTransport`|impl|priv|182-190|impl Transport for RuntimeTransport<'_>|
|`RuntimeTransport.fetch`|fn|priv|187-189|fn fetch(&mut self, target: FetchTarget) -> Result<String...|
|`check_environment`|fn|priv|198-206|fn check_environment<'a>(transport: &'a mut RuntimeTransp...|
|`dispatch`|fn|pub|242-311|pub fn dispatch(|
|`run`|fn|pub|321-339|pub fn run() -> i32|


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

### fn `pub fn cmd_upgrade(` (L261-270)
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

### fn `pub fn cmd_uninstall(` (L286-292)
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

### fn `fn run_management_command(` `priv` (L309-327)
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
|`cmd_upgrade`|fn|pub|261-270|pub fn cmd_upgrade(|
|`cmd_uninstall`|fn|pub|286-292|pub fn cmd_uninstall(|
|`run_management_command`|fn|priv|309-327|fn run_management_command(|


---

# mod.rs | Rust | 27L | 7 symbols | 0 imports | 19 comments
> Path: `src/eastronsdmmonitor/mod.rs`

## Definitions

- mod `pub mod colors;` (L21)
- @brief Root of the `eastronsdmmonitor` application module tree.
!
- @details Declares the seven distributed modules held under
! `src/eastronsdmmonitor/` (DES-004, DES-009). `core` owns the
! CLI dispatch and the injected side-effect boundary; the other
! modules are independent leaves reached only from `core`
! (`colors` additionally serves `version_check` and
! `config_render`), so management commands, the version check,
! the configuration subsystem, and the service mode stay isolated
! from one another (DES-005, DES-006, DES-011, DES-111).
! Module map:
! - `core`: gated pre-dispatch, command routing, exit codes, `service` subcommand routing.
! - `management`: help screen, `--upgrade`, `--uninstall`.
! - `version_check`: HTTPS queries, idle-time cache, notifications, `--ver` report.
! - `colors`: embedded internal color JSON document.
! - `config`: canonical schema, validation, atomic persistence, configuration CLI handlers.
! - `config_render`: shared data-driven tree and table renderer of `--print` and `--info`.
! - `service`: long-running service mode: thread supervisor, lifecycle signals, PID file, syslog, HTTP and REST servers (PRJ-010).
!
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

# capture.rs | Rust | 257L | 12 symbols | 9 imports | 82 comments
> Path: `src/eastronsdmmonitor/service/capture.rs`

## Imports
```
use super::history::{cutoff, Device, History, Values};
use super::meter::{read_metric, METRICS};
use super::supervisor::{Service, ServiceContext, ServiceError, StopToken};
use crate::eastronsdmmonitor::{config, version_check};
use serde_json::json;
use std::collections::BTreeMap;
use std::io;
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};
```

## Definitions

- const `pub const CONNECT_TIMEOUT: Duration = Duration::from_millis(650);` (L30)
- @brief Connection budget of one endpoint session establishment.
- @details Bounded so an unreachable gateway delays one sweep by less than one poll period.
- const `pub const WRITE_TIMEOUT: Duration = Duration::from_millis(150);` (L32)
- @brief Write budget of one request frame.
- const `pub const TICK: Duration = Duration::from_millis(100);` (L34)
- @brief Scheduler tick: the stop token is observed at least this often (DES-114).
- const `pub const HISTORY_DIR: &str = ".local/share/eastronsdmmonitor/history";` (L36)
- @brief Path of the history directory relative to the home directory.
### struct `pub struct Capture` (L39-55)
- @brief Runner of the `data-capture-monitoring` slot; stateless, every run rebuilds its sessions.
- @brief Validated effective capture settings of one scheduler iteration.
- @details Decoded from the full-schema configuration projection, so schema defaults apply

### struct `struct Settings` `priv` `#[derive(PartialEq)]` (L46-55)
- @brief Ordered endpoint and unit pairs (REQ-087).
- @brief Monotonic polling period (REQ-088).

### impl `impl Settings` `priv` (L57-88)
- @brief Decode the capture settings from the effective configuration.
- @details Reads the `capture` section of the full-schema projection under the
- fn `fn load(context: &ServiceContext) -> Result<Self, ServiceError>` `priv` (L67-87)
  - @brief Decode the capture settings from the effective configuration.
  - @details Reads the `capture` section of the full-schema projection under the
configuration lock; a missing or invalid member yields `ServiceError::Failure`
(the schema validation upstream makes this unreachable for persisted files).
Complexity: O(number of devices).
  - @param context Execution context holding the configuration handle.
  - @return Decoded settings.
  - @exception ServiceError::Failure On a poisoned configuration lock or an invalid member.
  - @satisfies REQ-087 REQ-088 REQ-092 REQ-093

### fn `fn acquire(` `priv` (L101-129)
- @brief Acquire the full metric sweep of one device on the shared session of its endpoint.
- @details Connects on first use and keeps the session in `streams`; every metric is read in
`METRICS` order, an unavailable quantity stays NaN, and the stop token is observed
between transactions. A framing or transport failure removes the session so the next
sweep reconnects (REQ-089). Complexity: O(metrics) per device.
- @param device Endpoint and unit to read.
- @param streams Session per endpoint, mutated on connect and on failure.
- @param stop Cooperative stop token of the runner.
- @return Raw values in `METRICS` order; NaN marks an unavailable quantity.
- @exception io::Error `Interrupted` on a requested stop, or the first transaction failure.
- @satisfies REQ-089 REQ-091

### fn `fn publish(` `priv` (L144-179)
- @brief Publish the REST projection of the retained readings on the shared board.
- @details One row per configured device in configuration order: `id` (`endpoint/unit`),
`epoch` of the latest sample (JSON `null` before the first sample), `error` text of
the last failed sweep, and `values` in display units (JSON `null` for an unavailable
quantity; a measured zero stays `0`). `totals` sums the additive quantities over the
latest samples and yields `null` when any contributor is missing or no device is
configured; `units` maps every quantity to its label (REQ-095, REQ-097). A poisoned
board lock skips the publication. Complexity: O(devices x metrics).
- @param context Execution context holding the board.
- @param devices Configured devices in order.
- @param history Retained readings.
- @param errors Last acquisition error per device.
- @satisfies REQ-095 REQ-097

### impl `impl Service for Capture` `priv` (L181-257)
- @brief Restore, expire, poll, publish, and checkpoint until the stop token is set.
- @details Sequence: load the history under `$HOME/<HISTORY_DIR>`; expire and publish once
- fn `fn run(&self, context: ServiceContext) -> Result<(), ServiceError>` `priv` (L201-256)
  - @brief Restore, expire, poll, publish, and checkpoint until the stop token is set.
  - @details Sequence: load the history under `$HOME/<HISTORY_DIR>`; expire and publish once
before the loop; then every tick re-read the settings (a change drops the sessions
and errors of removed endpoints and restarts the schedule), sweep all devices when
the poll period elapsed, publish, and checkpoint when the save period elapsed
(a checkpoint failure is logged and retried at the next period; a stop requested
during a checkpoint aborts it before the next shard). The loop sleeps `TICK`
between iterations, so the stop token is observed at least ten times per second;
the history load and the periodic checkpoint also observe it between two shard
files, and one meter transaction is bounded by `TRANSACTION_TIMEOUT` (DES-114).
On stop the remaining dirty shards are committed; a failure of the final commit
or of the initial load is `ServiceError::Failure`, a stop requested during the
load yields `Ok(())`.
Complexity: O(process lifetime).
  - @param context Execution context of the current run, consumed by the runner.
  - @return `Ok(())` after a requested stop with a clean final checkpoint.
  - @exception ServiceError::Failure On an unresolvable home directory, an unreadable or
malformed history directory, an invalid configuration, or a failed final commit.
  - @satisfies REQ-088 REQ-089 REQ-092 REQ-093 REQ-094 DES-114

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`CONNECT_TIMEOUT`|const|pub|30||
|`WRITE_TIMEOUT`|const|pub|32||
|`TICK`|const|pub|34||
|`HISTORY_DIR`|const|pub|36||
|`Capture`|struct|pub|39-55|pub struct Capture|
|`Settings`|struct|priv|46-55|struct Settings|
|`Settings`|impl|priv|57-88|impl Settings|
|`Settings.load`|fn|priv|67-87|fn load(context: &ServiceContext) -> Result<Self, Service...|
|`acquire`|fn|priv|101-129|fn acquire(|
|`publish`|fn|priv|144-179|fn publish(|
|`Capture`|impl|priv|181-257|impl Service for Capture|
|`Capture.run`|fn|priv|201-256|fn run(&self, context: ServiceContext) -> Result<(), Serv...|


---

# history.rs | Rust | 269L | 18 symbols | 8 imports | 97 comments
> Path: `src/eastronsdmmonitor/service/history.rs`

## Imports
```
use super::meter::METRICS;
use super::supervisor::StopToken;
use crate::eastronsdmmonitor::version_check::civil_from_days;
use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
```

## Definitions

- type `pub type Device = (SocketAddr, u8);` (L26)
- @brief Stable device key: TCP endpoint of the gateway and Modbus unit, independent of order.
- type `pub type Values = [f32; METRICS.len()];` (L28)
- @brief Native register-pair floats in `METRICS` order; NaN denotes an unavailable channel.
- type `pub type Sample = (i64, Values);` (L30)
- @brief UTC epoch seconds and the unscaled measurements taken at that instant.
- const `const DAY: i64 = 86400;` `priv` (L33)
- @brief Seconds of one UTC day; the shard partition granularity.
- const `const WIDTH: usize = 8 + METRICS.len() * 4;` `priv` (L35)
- @brief Binary record width: eight epoch bytes plus one binary32 per collected quantity.
- const `const SHARD_EXTENSION: &str = "v1";` `priv` (L37)
- @brief File extension of a committed shard checkpoint.
- const `const STAGING_EXTENSION: &str = "pending";` `priv` (L39)
- @brief File extension of the staging sibling renamed over a committed checkpoint.
### fn `pub fn cutoff(now: i64, months: u16) -> i64` (L50-66)
- @brief Compute the retention cutoff `months` calendar months before `now`.
- @details Subtracts whole UTC calendar months from the civil date of `now`, clamping the day
to the last day of the target month (March 31 minus one month yields February 28
or 29), and preserves the time of day; `months == 0` returns `now`. The target day
is located by binary search over day numbers, so no month-length table exists
(REQ-092). Complexity: O(log days).
- @param now Current UTC epoch seconds.
- @param months Retention width in calendar months.
- @return Epoch seconds of the first instant still inside the window.

### struct `struct Shard` `priv` `#[derive(Default, Debug)]` (L72-77)
- @brief Chronologically ordered samples of the day.
- @brief In-memory content differs from the committed checkpoint.

### struct `pub struct History(BTreeMap<(Device, i64), Shard>)` `#[derive(Default, Debug)]` (L83-247)
- @brief Load every committed shard checkpoint of one directory.
- fn `pub fn load(dir: &Path, stop: &StopToken) -> io::Result<Self>` (L100-153)
- fn `pub fn insert(&mut self, device: Device, sample: Sample)` (L160-168)
  - @brief Insert one acquired sample into its device/day shard.
  - @details Keeps the shard chronologically ordered (binary search, insert after equal
epochs) and marks it dirty. Complexity: O(log records) plus the shift.
  - @param device Device that produced the sample.
  - @param sample Epoch and values to retain.
- fn `pub fn expire(&mut self, cutoff: i64)` (L175-184)
  - @brief Drop every sample older than the retention cutoff.
  - @details Only shards of days at or before the cutoff day can hold expired samples; each
touched shard is marked dirty so the next `save` rewrites or deletes its file
(REQ-092). Complexity: O(discarded samples).
  - @param cutoff First retained instant, as produced by `cutoff`.
- fn `pub fn latest(&self, device: Device) -> Option<&Sample>` (L191-196)
  - @brief Latest retained sample of one device.
  - @details Reverse scan over the day shards of `device`; `None` before the first successful
acquisition or after full expiry. Complexity: O(days of the device).
  - @param device Device to look up.
  - @return The newest sample, or `None` when nothing is retained.
- fn `pub fn save(&mut self, dir: &Path, stop: &StopToken) -> io::Result<()>` (L212-234)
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
- fn `pub fn commit(&mut self, dir: &Path) -> io::Result<()>` (L244-246)
  - @brief Final checkpoint of a run: commit every dirty shard regardless of any stop.
  - @details Equal to `save` with a token that is never stopped, so the last
checkpoint of the capture runner always completes (REQ-093); its
duration is bounded by the dirty shards of one poll period.
Complexity: O(records of dirty shards).
  - @param dir History directory.
  - @return `Ok(())` after every dirty shard is committed.
  - @exception io::Error On directory creation, staging write, fsync, rename, or removal failure.

### impl `impl History` `priv` (L85-247)
- @brief Load every committed shard checkpoint of one directory.
- @details A missing directory yields an empty history; any other read failure, a file

### fn `fn checkpoint(path: &Path, shard: &Shard) -> io::Result<()>` `priv` (L257-269)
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
|`Device`|type|pub|26||
|`Values`|type|pub|28||
|`Sample`|type|pub|30||
|`DAY`|const|priv|33||
|`WIDTH`|const|priv|35||
|`SHARD_EXTENSION`|const|priv|37||
|`STAGING_EXTENSION`|const|priv|39||
|`cutoff`|fn|pub|50-66|pub fn cutoff(now: i64, months: u16) -> i64|
|`Shard`|struct|priv|72-77|struct Shard|
|`History`|struct|pub|83-247|pub struct History(BTreeMap<(Device, i64), Shard>)|
|`History`|impl|priv|85-247|impl History|
|`History.load`|fn|pub|100-153|pub fn load(dir: &Path, stop: &StopToken) -> io::Result<S...|
|`History.insert`|fn|pub|160-168|pub fn insert(&mut self, device: Device, sample: Sample)|
|`History.expire`|fn|pub|175-184|pub fn expire(&mut self, cutoff: i64)|
|`History.latest`|fn|pub|191-196|pub fn latest(&self, device: Device) -> Option<&Sample>|
|`History.save`|fn|pub|212-234|pub fn save(&mut self, dir: &Path, stop: &StopToken) -> i...|
|`History.commit`|fn|pub|244-246|pub fn commit(&mut self, dir: &Path) -> io::Result<()>|
|`checkpoint`|fn|priv|257-269|fn checkpoint(path: &Path, shard: &Shard) -> io::Result<()>|


---

# http.rs | Rust | 484L | 29 symbols | 8 imports | 165 comments
> Path: `src/eastronsdmmonitor/service/http.rs`

## Imports
```
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use serde_json::Value;
use crate::eastronsdmmonitor::config;
use crate::eastronsdmmonitor::service::supervisor::StopToken;
```

## Definitions

- const `pub const MAX_REQUEST_HEAD_BYTES: usize = 16 * 1024;` (L41)
- @brief Maximum accepted size of one request head in bytes.
- const `pub const CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);` (L45)
- @brief Total budget of one connection: deadline of the request head read and timeout of the response write.
- @details Bounds the lifetime of one connection thread to about twice this budget (DES-114).
- const `pub const CONNECTION_THREAD_NAME: &str = "eastronsdmmonitor/connection";` (L48)
- @brief Name of the thread serving one accepted connection.
- const `pub const POLL_INTERVAL: Duration = Duration::from_millis(100);` (L51)
- @brief Sleep between two non-blocking accept attempts while idle.
- const `pub const MAX_ACCEPT_FAILURES: u32 = 100;` (L54)
- @brief Consecutive accept failures tolerated before the server reports a failure.
- const `pub const ALLOWED_METHODS: &str = "GET, HEAD, OPTIONS";` (L57)
- @brief Methods accepted by both servers, listed in the `Allow` header.
### struct `pub struct Request` `#[derive(Debug, Clone, PartialEq, Eq)]` (L63-70)
- @brief Request method, for example `GET`.
- @brief Request target as received, including an optional query string.

### impl `impl Request` `priv` (L72-90)
- @brief Return the request target without its query string.
- @return Path portion of the target.
- fn `pub fn path(&self) -> &str` (L76-78)
- fn `pub fn header(&self, name: &str) -> Option<&str>` (L84-89)

### struct `pub struct Response` `#[derive(Debug, Clone, PartialEq, Eq)]` (L94-107)
- @brief Status code.
- @brief Reason phrase matching the status code.

### impl `impl Response` `priv` (L109-185)
- @brief Build a `200 OK` response.
- @details Complexity: O(body size).
- @param content_type `Content-Type` header value.
- fn `pub fn ok(content_type: &'static str, body: impl Into<Vec<u8>>) -> Self` (L115-124)
  - @brief Build a `200 OK` response.
  - @details Complexity: O(body size).
  - @param content_type `Content-Type` header value.
  - @param body Response body bytes.
  - @return Response without cross-origin and `Allow` headers.
- fn `pub fn json(value: &Value) -> Self` (L131-136)
  - @brief Build a `200 OK` JSON response from one JSON value.
  - @details Serializes `value` with the compact serializer of the
configuration subsystem. Complexity: O(value size).
  - @param value JSON value to serialize.
  - @return Response with `application/json; charset=utf-8`.
- fn `pub fn options() -> Self` (L142-151)
  - @brief Build a `204 No Content` response for `OPTIONS` preflights.
  - @details The response emits neither `Content-Type` nor
`Content-Length`.
  - @return Empty response.
- fn `pub fn not_found() -> Self` (L155-157)
  - @brief Build a `404 Not Found` response.
  - @return Empty response with a plain-text diagnostic body.
- fn `pub fn method_not_allowed() -> Self` (L161-166)
  - @brief Build a `405 Method Not Allowed` response carrying `Allow`.
  - @return Empty response with a plain-text diagnostic body and `Allow`.
- fn `pub fn bad_request() -> Self` (L170-172)
  - @brief Build a `400 Bad Request` response.
  - @return Empty response with a plain-text diagnostic body.
- fn `pub fn with_status(mut self, status: u16, reason: &'static str) -> Self` (L180-184)

### trait `pub trait Handler: Send + Sync` (L190-195)
- @brief Answer one request.
- @param request Parsed request head.
- @return Response to render.

### fn `fn handle(&self, request: &Request) -> Response` `priv` (L194-199)
- @brief Answer one request.
- @brief Runtime parameters of one `serve` loop.
- @param request Parsed request head.
- @return Response to render.

### struct `pub struct ServeHooks<'a>` (L199-210)
- @brief Runtime parameters of one `serve` loop.
- @brief Stop token polled between two accept attempts.
- @brief Callback invoked once per accepted connection.
- @details Groups the borrowed callbacks so the loop signature stays fixed.

### enum `pub enum ServeError` `#[derive(Debug, Clone, PartialEq, Eq)]` (L214-219)
- @brief The listener is unusable; the slot must stop and the process restart (REQ-067).
- @brief The accept loop cannot continue; the slot stops without a process restart.

### fn `pub fn serve(` (L240-296)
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
consecutive accept or spawn failures. Connection threads still
running when the loop returns are terminated by the process exit.
Complexity: O(1) per poll plus one thread spawn per connection.
- @param listener Bound listener owned by the loop; closed when the loop returns.
- @param handler Handler invoked for `GET` and `HEAD` requests on the connection threads.
- @param hooks Stop token, counters, tick callback, and cross-origin policy.
- @return `Ok(())` when the stop token ended the loop.
- @exception ServeError::Fatal When the non-blocking mode cannot be set.
- @exception ServeError::Failure When the accept or spawn failure streak exceeds `MAX_ACCEPT_FAILURES`.

### fn `fn handle_connection(` `priv` (L309-332)
- @brief Serve one accepted connection on its own thread.
- @details Applies the response write timeout, reads the request head under
the total deadline `CONNECTION_TIMEOUT` (a peer dripping bytes
cannot hold the thread longer), parses and routes it, writes the
response, and closes the connection; every I/O failure and every
expired deadline is client-side and discarded. Complexity:
O(request head size).
- @param stream Accepted connection.
- @param handler Handler invoked for `GET` and `HEAD`.
- @param cross_origin Whether responses carry the cross-origin header.
- @return `Ok(())` when the response was written or the peer was dropped; `Err` on a local setup failure.

### fn `fn read_request_head(` `priv` (L347-381)
- @brief Read one request head up to the blank line under one total deadline.
- @details Reads line by line until a blank line ends the head; every read is
bounded by the time left before `deadline`, so a peer that keeps
sending bytes without completing the head cannot hold the
connection thread longer than the budget. `None` results when the
peer closes first, when the deadline expires, when the head
exceeds `MAX_REQUEST_HEAD_BYTES`, or when a read fails.
Complexity: O(head size).
- @param stream Connection whose read timeout follows the remaining budget.
- @param reader Buffered reader over the connection.
- @param deadline Instant after which the incomplete head is abandoned.
- @return `Ok(Some(bytes))` with the head including the blank line, or `Ok(None)`.
- @exception io::Error When a timeout cannot be applied to the connection.

### fn `pub fn parse_request(head: &[u8]) -> Result<Request, &'static str>` (L391-421)
- @brief Parse one request head into a `Request`.
- @details Strict grammar: `METHOD SP TARGET SP HTTP/1.0|1.1` request line
with exactly two spaces, header fields shaped `Name: value`
with a non-empty name free of spaces, LF or CRLF line endings.
Complexity: O(head size).
- @param head Request head bytes including the terminating blank line.
- @return Parsed request.
- @exception `Err(reason)` When the head violates the grammar.

### fn `fn route(request: &Request, handler: &dyn Handler, cross_origin: bool) -> Response` `priv` (L432-440)
- @brief Route one parsed request by method.
- @details `GET` and `HEAD` reach the handler; `OPTIONS` yields `204`;
every other method yields `405` with `Allow`. The cross-origin
flag is applied to every produced response (REQ-076).
Complexity: O(handler cost).
- @param request Parsed request.
- @param handler Handler of the server.
- @param cross_origin Whether the response carries the cross-origin header.
- @return Response of the selected branch.

### fn `fn write_response(` `priv` (L454-484)
- @brief Write one response and close the connection.
- @details Renders the status line, `Content-Type`, `Content-Length`,
`Cache-Control`, `Connection: close`, the optional
`Access-Control-Allow-Origin` and `Allow` headers, the blank
line, and the body unless `include_body` is `false` (`HEAD`).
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
|`MAX_REQUEST_HEAD_BYTES`|const|pub|41||
|`CONNECTION_TIMEOUT`|const|pub|45||
|`CONNECTION_THREAD_NAME`|const|pub|48||
|`POLL_INTERVAL`|const|pub|51||
|`MAX_ACCEPT_FAILURES`|const|pub|54||
|`ALLOWED_METHODS`|const|pub|57||
|`Request`|struct|pub|63-70|pub struct Request|
|`Request`|impl|priv|72-90|impl Request|
|`Request.path`|fn|pub|76-78|pub fn path(&self) -> &str|
|`Request.header`|fn|pub|84-89|pub fn header(&self, name: &str) -> Option<&str>|
|`Response`|struct|pub|94-107|pub struct Response|
|`Response`|impl|priv|109-185|impl Response|
|`Response.ok`|fn|pub|115-124|pub fn ok(content_type: &'static str, body: impl Into<Vec...|
|`Response.json`|fn|pub|131-136|pub fn json(value: &Value) -> Self|
|`Response.options`|fn|pub|142-151|pub fn options() -> Self|
|`Response.not_found`|fn|pub|155-157|pub fn not_found() -> Self|
|`Response.method_not_allowed`|fn|pub|161-166|pub fn method_not_allowed() -> Self|
|`Response.bad_request`|fn|pub|170-172|pub fn bad_request() -> Self|
|`Response.with_status`|fn|pub|180-184|pub fn with_status(mut self, status: u16, reason: &'stati...|
|`Handler`|trait|pub|190-195|pub trait Handler: Send + Sync|
|`handle`|fn|priv|194-199|fn handle(&self, request: &Request) -> Response|
|`ServeHooks`|struct|pub|199-210|pub struct ServeHooks<'a>|
|`ServeError`|enum|pub|214-219|pub enum ServeError|
|`serve`|fn|pub|240-296|pub fn serve(|
|`handle_connection`|fn|priv|309-332|fn handle_connection(|
|`read_request_head`|fn|priv|347-381|fn read_request_head(|
|`parse_request`|fn|pub|391-421|pub fn parse_request(head: &[u8]) -> Result<Request, &'st...|
|`route`|fn|priv|432-440|fn route(request: &Request, handler: &dyn Handler, cross_...|
|`write_response`|fn|priv|454-484|fn write_response(|


---

# lifecycle.rs | Rust | 361L | 16 symbols | 13 imports | 98 comments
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
use crate::eastronsdmmonitor::service::syslog::SyslogLogger;
use crate::eastronsdmmonitor::service::system_metrics::SystemSampler;
use crate::eastronsdmmonitor::version_check;
use crate::eastronsdmmonitor::service::rest_api::{RestApi, REST_LISTEN_ENDPOINT};
use crate::eastronsdmmonitor::service::signal_hub::{SignalEvent, SignalHub};
use crate::eastronsdmmonitor::service::web_app::{WebApp, HTTP_LISTEN_ENDPOINT};
```

## Definitions

- const `pub const SERVICE_SUBCOMMAND: &str = "service";` (L49)
- @brief Subcommand word selecting the service mode (REQ-054).
- const `pub const EXIT_OK: i32 = 0;` (L52)
- @brief Exit status of a clean stop (A-24).
- const `pub const EXIT_INIT_FAILURE: i32 = 1;` (L55)
- @brief Exit status of an initialization failure (A-24).
- const `pub const EXIT_ALREADY_RUNNING: i32 = 2;` (L58)
- @brief Exit status when another process holds the PID file lock (REQ-062).
- const `pub const EXIT_HARD_RESTART: i32 = 3;` (L61)
- @brief Exit status requesting the systemd restart (REQ-061).
- const `pub const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);` (L64)
- @brief Grace period joining the runner threads at shutdown (REQ-056).
### fn `pub fn is_service_invocation(args: &[String]) -> bool` `#[must_use]` (L72-74)

### fn `pub fn run_service() -> i32` (L81-89)
- @brief Execute the service mode with the process environment.
- @details Opens the logger, runs `supervise`, logs the resulting exit
status, and returns it; the logger closes when it drops.
Complexity: O(process lifetime).
- @return Process exit status (A-24).

### fn `fn supervise(logger: &Arc<SyslogLogger>) -> i32` `priv` `#[cfg(target_os = "linux")]` (L99-139)

### fn `fn supervise(logger: &Arc<SyslogLogger>) -> i32` `priv` `#[cfg(not(target_os = "linux"))]` (L147-150)

### fn `fn run_until_signal(` `priv` `#[cfg(target_os = "linux")]` (L166-220)

### fn `fn event_loop(` `priv` `#[cfg(target_os = "linux")]` (L235-274)

### fn `fn reload_configuration(configuration: &Arc<RwLock<EffectiveConfig>>, logger: &Arc<SyslogLogger>)` `priv` `#[cfg(target_os = "linux")]` (L284-302)

### fn `fn load_effective_configuration(logger: &Arc<SyslogLogger>) -> Result<EffectiveConfig, String>` `priv` `#[cfg(target_os = "linux")]` (L312-333)

### fn `fn runners() -> [Option<Arc<dyn Service>>; 4]` `priv` `#[cfg(target_os = "linux")]` (L339-346)

### fn `fn exit_label(exit: i32) -> &'static str` `priv` `#[must_use]` (L353-361)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`SERVICE_SUBCOMMAND`|const|pub|49||
|`EXIT_OK`|const|pub|52||
|`EXIT_INIT_FAILURE`|const|pub|55||
|`EXIT_ALREADY_RUNNING`|const|pub|58||
|`EXIT_HARD_RESTART`|const|pub|61||
|`SHUTDOWN_GRACE`|const|pub|64||
|`is_service_invocation`|fn|pub|72-74|pub fn is_service_invocation(args: &[String]) -> bool|
|`run_service`|fn|pub|81-89|pub fn run_service() -> i32|
|`supervise`|fn|priv|99-139|fn supervise(logger: &Arc<SyslogLogger>) -> i32|
|`supervise`|fn|priv|147-150|fn supervise(logger: &Arc<SyslogLogger>) -> i32|
|`run_until_signal`|fn|priv|166-220|fn run_until_signal(|
|`event_loop`|fn|priv|235-274|fn event_loop(|
|`reload_configuration`|fn|priv|284-302|fn reload_configuration(configuration: &Arc<RwLock<Effect...|
|`load_effective_configuration`|fn|priv|312-333|fn load_effective_configuration(logger: &Arc<SyslogLogger...|
|`runners`|fn|priv|339-346|fn runners() -> [Option<Arc<dyn Service>>; 4]|
|`exit_label`|fn|priv|353-361|fn exit_label(exit: i32) -> &'static str|


---

# meter.rs | Rust | 140L | 5 symbols | 3 imports | 50 comments
> Path: `src/eastronsdmmonitor/service/meter.rs`

## Imports
```
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};
```

## Definitions

- const `pub const METRICS: [(u16, &str, &str, f64, bool); 14] = [` (L23)
- const `pub const TRANSACTION_TIMEOUT: Duration = Duration::from_millis(650);` (L43)
### fn `pub fn crc(bytes: &[u8]) -> u16` (L50-63)
- @brief Compute the CRC-16/MODBUS checksum of a frame.
- @details Polynomial `0xA001` (reflected `0x8005`), initial value `0xFFFF`, no final XOR;
the caller appends the result low byte first (REQ-090). Complexity: O(length).
- @param bytes Frame bytes covered by the checksum (everything except the checksum itself).
- @return Checksum value; the check value of the ASCII string `123456789` is `0x4B37`.

### fn `fn receive(stream: &mut TcpStream, mut target: &mut [u8], deadline: Instant) -> io::Result<()>` `priv` (L75-95)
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

### fn `pub fn read_metric(stream: &mut TcpStream, unit: u8, register: u16) -> io::Result<Option<f32>>` (L112-140)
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

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`METRICS`|const|pub|23||
|`TRANSACTION_TIMEOUT`|const|pub|43||
|`crc`|fn|pub|50-63|pub fn crc(bytes: &[u8]) -> u16|
|`receive`|fn|priv|75-95|fn receive(stream: &mut TcpStream, mut target: &mut [u8],...|
|`read_metric`|fn|pub|112-140|pub fn read_metric(stream: &mut TcpStream, unit: u8, regi...|


---

# mod.rs | Rust | 43L | 12 symbols | 0 imports | 24 comments
> Path: `src/eastronsdmmonitor/service/mod.rs`

## Definitions

### mod `pub mod capture` (L26-43)
- @brief Root of the service-mode module tree of `eastronsdmmonitor`.
!
- @details Declares the leaf modules held under
! `src/eastronsdmmonitor/service/` (DES-111) and re-exports the
! composition-root surface of `lifecycle`: the `service`
! subcommand predicate (REQ-054), the process entry `run_service`
! (PRJ-010), the exit statuses (A-24), the listen endpoints
! (CTN-015), and the soft-shutdown grace period (REQ-056).
! Module map:
! - `lifecycle`: composition root; PID file, signal hub, configuration
! reload pipeline, event loop, exit statuses, listen endpoints.
! - `supervisor`: slot registry, stop tokens, status board, `Service`
! trait, thread launch and software stop.
! - `signal_hub`: self-pipe delivery of the lifecycle signals.
! - `pid_file`: exclusive PID file guard.
! - `syslog`: `syslog(3)` logger.
! - `http`: blocking HTTP/1.1 server used by both servers.
! - `capture`: `data-capture-monitoring` slot; sessions, schedule, and REST projection.
! - `meter`: RTU request/reply transactions and the collected quantity table.
! - `history`: retained readings, retention window, and shard checkpoints.
! - `web_app`: `http-server` slot serving the status application.
! - `rest_api`: `rest-api` slot serving `/api/status`.
! - `system_metrics`: `/proc` sampler of CPU, load, and memory.
!
- @satisfies DES-111 PRJ-010

### mod `pub mod history` (L27-43)

### mod `pub mod http` (L28-43)

### mod `pub mod lifecycle` (L29-43)

### mod `pub mod meter` (L30-43)

### mod `pub mod pid_file` (L31-43)

### mod `pub mod rest_api` (L32-43)

### mod `pub mod signal_hub` `#[cfg(unix)]` (L34-43)

### mod `pub mod supervisor` (L35-43)

### mod `pub mod syslog` (L36-43)

### mod `pub mod system_metrics` (L37-43)

### mod `pub mod web_app` (L38-43)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`capture`|mod|pub|26-43||
|`history`|mod|pub|27-43||
|`http`|mod|pub|28-43||
|`lifecycle`|mod|pub|29-43||
|`meter`|mod|pub|30-43||
|`pid_file`|mod|pub|31-43||
|`rest_api`|mod|pub|32-43||
|`signal_hub`|mod|pub|34-43||
|`supervisor`|mod|pub|35-43||
|`syslog`|mod|pub|36-43||
|`system_metrics`|mod|pub|37-43||
|`web_app`|mod|pub|38-43||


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

### impl `impl fmt::Display for PidFileError` `priv` (L55-70)
- @brief Render the user-facing diagnostic.
- @param f Output formatter.
- @return `fmt::Result` of the formatter.
- fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L59-69)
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
|`fmt`|impl|priv|55-70|impl fmt::Display for PidFileError|
|`fmt.fmt`|fn|priv|59-69|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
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

# rest_api.rs | Rust | 244L | 18 symbols | 9 imports | 68 comments
> Path: `src/eastronsdmmonitor/service/rest_api.rs`

## Imports
```
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use serde_json::{json, Value};
use crate::eastronsdmmonitor::core::VERSION;
use crate::eastronsdmmonitor::management::PROGRAM_NAME;
use crate::eastronsdmmonitor::service::http::{self, Request, Response, ServeHooks};
use crate::eastronsdmmonitor::service::system_metrics::SystemSampler;
use crate::eastronsdmmonitor::version_check;
```

## Definitions

- const `pub const REST_LISTEN_ENDPOINT: &str = "127.0.0.1:18081";` (L37)
- @brief Loopback listen endpoint of the REST service (CTN-015).
- const `pub const STATUS_PATH: &str = "/api/status";` (L40)
- @brief Path of the status document (REQ-071).
- const `const TICK_INTERVAL: Duration = Duration::from_secs(1);` `priv` (L43)
- @brief Delay between two system metrics refreshes (REQ-075).
### fn `pub fn rest_port() -> &'static str` `#[must_use]` (L49-54)

### struct `pub struct RestApi` `#[derive(Debug, Clone, Copy, Default)]` (L59-68)
- @brief Build the runner.
- fn `pub fn new() -> Self` (L65-67)
  - @brief Build the runner.
  - @details Complexity: O(1).
  - @return Runner instance.

### impl `impl RestApi` `priv` (L61-68)
- @brief Build the runner.
- @details Complexity: O(1).
- @return Runner instance.

### impl `impl Service for RestApi` `priv` (L70-110)
- @brief Bind the REST endpoint and serve until the stop token is set.
- @details A bind failure is `ServiceError::Fatal` (REQ-067); the idle
- fn `fn run(&self, context: ServiceContext) -> Result<(), ServiceError>` `priv` (L80-109)
  - @brief Bind the REST endpoint and serve until the stop token is set.
  - @details A bind failure is `ServiceError::Fatal` (REQ-067); the idle
tick refreshes the system sampler through `SystemSampler::refresh`
and records a failure without logging it every second.
Complexity: O(requests) plus O(file size) per tick.
  - @param context Execution context of the current run.
  - @return `Ok(())` after a requested stop.
  - @exception ServiceError::Fatal When `REST_LISTEN_ENDPOINT` cannot be bound.
  - @exception ServiceError::Failure When the accept loop cannot continue.

### struct `struct RestHandler` `priv` `#[derive(Debug)]` (L114-123)
- @brief Shared status board.
- @brief Shared effective configuration.

### impl `impl RestHandler` `priv` (L125-226)
- @brief Build the status document (DES-124).
- @details Member order: `application`, `threads`, `time`, `system`.
- fn `fn status_document(&self) -> Value` `priv` (L131-138)
- fn `fn application_document(&self) -> Value` `priv` (L143-162)
  - @brief Build the `application` member (REQ-073).
  - @details Complexity: O(configuration size).
  - @return JSON value of the application record.
- fn `fn threads_document(&self) -> Value` `priv` (L168-185)
  - @brief Build the `threads` member (REQ-072).
  - @details One entry per registry slot in registry order. Complexity:
O(number of slots).
  - @return JSON array of the slot records.
- fn `fn time_document(&self) -> Value` `priv` (L190-196)
  - @brief Build the `time` member.
  - @details Complexity: O(1).
  - @return JSON value holding the UTC timestamp and the epoch seconds.
- fn `fn system_document(&self) -> Value` `priv` (L202-225)
  - @brief Build the `system` member (REQ-074).
  - @details Reads the latest published sample; a poisoned sampler
publishes `Null` metrics. Complexity: O(1).
  - @return JSON value of the system metrics.

### impl `impl http::Handler for RestHandler` `priv` (L228-244)
- @brief Answer `GET /api/status` with the status document.
- @details Every other path returns `404` (REQ-070); the cross-origin
- fn `fn handle(&self, request: &Request) -> Response` `priv` (L235-243)
  - @brief Answer `GET /api/status` with the status document.
  - @details Every other path returns `404` (REQ-070); the cross-origin
flag marks every produced response (REQ-076). Complexity:
O(number of slots).
  - @param request Parsed request.
  - @return JSON response or `404`.

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`REST_LISTEN_ENDPOINT`|const|pub|37||
|`STATUS_PATH`|const|pub|40||
|`TICK_INTERVAL`|const|priv|43||
|`rest_port`|fn|pub|49-54|pub fn rest_port() -> &'static str|
|`RestApi`|struct|pub|59-68|pub struct RestApi|
|`RestApi`|impl|priv|61-68|impl RestApi|
|`RestApi.new`|fn|pub|65-67|pub fn new() -> Self|
|`RestApi`|impl|priv|70-110|impl Service for RestApi|
|`RestApi.run`|fn|priv|80-109|fn run(&self, context: ServiceContext) -> Result<(), Serv...|
|`RestHandler`|struct|priv|114-123|struct RestHandler|
|`RestHandler`|impl|priv|125-226|impl RestHandler|
|`RestHandler.status_document`|fn|priv|131-138|fn status_document(&self) -> Value|
|`RestHandler.application_document`|fn|priv|143-162|fn application_document(&self) -> Value|
|`RestHandler.threads_document`|fn|priv|168-185|fn threads_document(&self) -> Value|
|`RestHandler.time_document`|fn|priv|190-196|fn time_document(&self) -> Value|
|`RestHandler.system_document`|fn|priv|202-225|fn system_document(&self) -> Value|
|`http`|impl|priv|228-244|impl http::Handler for RestHandler|
|`http.handle`|fn|priv|235-243|fn handle(&self, request: &Request) -> Response|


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

# supervisor.rs | Rust | 729L | 60 symbols | 11 imports | 246 comments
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
use crate::eastronsdmmonitor::service::syslog::SyslogLogger;
use crate::eastronsdmmonitor::service::system_metrics::SystemSampler;
use crate::eastronsdmmonitor::version_check;
```

## Definitions

### enum `pub enum SlotId` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L41-50)
- @brief `http-server`: serves the status application (REQ-068, REQ-069).
- @brief `rest-api`: serves `/api/status` (REQ-071).

### impl `impl SlotId` `priv` (L52-108)
- @brief Every slot in registry order.
- const `pub const ALL: [SlotId; 4] = [` (L54)
  - @brief Every slot in registry order.
- const `pub const fn id(self) -> &'static str` (L64)
- const `pub const fn name(self) -> &'static str` (L76)
- const `pub const fn detail(self) -> &'static str` (L88)
- const `pub const fn index(self) -> usize` (L100)

### enum `pub enum ServiceState` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L112-125)
- @brief Slot declared without runner (DES-113).
- @brief Thread spawned; the runner has not reported `Running` yet.

### impl `impl ServiceState` `priv` (L127-141)
- @brief Lowercase label published in the status document.
- @return State label.
- const `pub const fn label(self) -> &'static str` (L131)

### struct `pub struct ServiceStatus` `#[derive(Debug, Clone, PartialEq, Eq)]` (L145-158)
- @brief Slot identifier.
- @brief Slot display name.

### enum `pub enum ProcessPhase` `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (L162-175)
- @brief Runner threads are being started.
- @brief Every implemented slot started; the event loop waits.

### impl `impl ProcessPhase` `priv` (L177-191)
- @brief Lowercase label published in the status document.
- @return Phase label.
- const `pub const fn label(self) -> &'static str` (L181)

### struct `pub struct ServiceBoard` `#[derive(Debug)]` (L198-211)
- @brief Read-only REST projection of the latest capture cycle (REQ-095).
- @brief Current process phase.

### impl `impl ServiceBoard` `priv` (L213-328)
- @brief Build the board in the `Starting` phase with every slot `Reserved`.
- @details Complexity: O(number of slots).
- @param started_epoch Epoch seconds of the process start.
- fn `pub fn new(started_epoch: i64) -> Self` (L218-227)
  - @brief Build the board in the `Starting` phase with every slot `Reserved`.
  - @details Complexity: O(number of slots).
  - @param started_epoch Epoch seconds of the process start.
  - @return Board with the initial records.
- fn `fn initial_states() -> Vec<ServiceStatus>` `priv` (L233-245)
  - @brief Build the initial slot records.
  - @details Every slot starts `Reserved` at the process start epoch with
its default detail. Complexity: O(number of slots).
  - @return Records in registry order.
- fn `pub fn set_phase(&self, phase: ProcessPhase)` (L250-254)
  - @brief Publish the process phase.
  - @details No-op on a poisoned lock. Complexity: O(1).
  - @param phase New phase.
- fn `pub fn phase(&self) -> ProcessPhase` (L260-265)
- fn `pub fn set_state(&self, slot: SlotId, state: ServiceState, detail: &str)` (L273-280)
  - @brief Publish the state of one slot.
  - @details Stamps the current epoch; the request counter is preserved.
No-op on a poisoned lock. Complexity: O(1).
  - @param slot Target slot.
  - @param state New state.
  - @param detail New detail text.
- fn `pub fn record_request(&self, slot: SlotId)` (L285-289)
  - @brief Count one served request of one slot.
  - @details No-op on a poisoned lock. Complexity: O(1).
  - @param slot Slot that served the request.
- fn `pub fn record_reload(&self)` (L293-295)
  - @brief Count one completed configuration reload.
  - @details Complexity: O(1).
- fn `pub fn record_soft_restart(&self)` (L299-301)
  - @brief Count one completed soft restart.
  - @details Complexity: O(1).
- fn `pub fn reloads(&self) -> u64` (L306-308)
- fn `pub fn soft_restarts(&self) -> u64` (L313-315)
- fn `pub fn snapshot(&self) -> Vec<ServiceStatus>` (L322-327)

### struct `pub struct StopToken` `#[derive(Debug, Clone, Default)]` (L334-337)
- @brief Shared flag.

### impl `impl StopToken` `priv` (L339-358)
- @brief Build a token that is not stopped.
- @return New token.
- fn `pub fn new() -> Self` (L342-344)
  - @brief Build a token that is not stopped.
  - @return New token.
- fn `pub fn stop(&self)` (L348-350)
  - @brief Request the stop.
  - @details Idempotent; visible to every clone.
- fn `pub fn is_stopped(&self) -> bool` (L355-357)

### struct `pub struct EffectiveConfig` `#[derive(Debug, Clone, PartialEq)]` (L364-371)
- @brief Full-schema configuration projection.
- @brief Source file of the projection.

- type `pub type ConfigHandle = Arc<RwLock<EffectiveConfig>>;` (L374)
- @brief Shared handle of the effective configuration.
### enum `pub enum ServiceError` `#[derive(Debug, Clone, PartialEq, Eq)]` (L378-383)
- @brief The slot is unusable; request the REQ-061 hard restart.
- @brief The slot failed; keep the remaining slots running (REQ-066).

### impl `impl fmt::Display for ServiceError` `priv` (L385-395)
- @brief Render the error text.
- @param f Output formatter.
- @return `fmt::Result` of the formatter.
- fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L389-394)
  - @brief Render the error text.
  - @param f Output formatter.
  - @return `fmt::Result` of the formatter.

### struct `pub struct ServiceContext` `#[derive(Debug, Clone)]` (L402-415)
- @brief Slot executed by the runner.
- @brief Stop token of the current run.

### trait `pub trait Service: Send + Sync` (L421-430)
- @brief Execute the runner loop.
- @details MUST poll `context.stop` at least once per second (DES-114)

### fn `fn run(&self, context: ServiceContext) -> Result<(), ServiceError>` `priv` (L429-436)
- @brief Execute the runner loop.
- @brief Outcome of one `Supervisor::stop_all` execution.
- @details MUST poll `context.stop` at least once per second (DES-114)
and MUST return promptly once it is set.
- @param context Execution context of the current run, consumed by the runner.
- @return `Ok(())` after a requested stop.
- @exception ServiceError::Fatal When the slot cannot serve (REQ-067).
- @exception ServiceError::Failure On any other failure (REQ-066).

### struct `pub struct StopOutcome` `#[derive(Debug, Clone, PartialEq, Eq)]` (L436-441)
- @brief Threads that exited within the grace period.
- @brief Slots whose thread was still alive at the deadline and was joined after it.

### struct `struct RunningService` `priv` `#[derive(Debug)]` (L445-450)
- @brief Stop token handed to the thread.
- @brief Join handle of the thread.

### struct `pub struct Supervisor` (L456-469)
- @brief Shared status board.
- @brief Shared syslog logger.

### impl `impl Supervisor` `priv` (L471-599)
- @brief Build a supervisor over the four registry slots.
- @details Complexity: O(number of slots).
- @param board Shared status board.
- fn `pub fn new(` (L480-495)
  - @brief Build a supervisor over the four registry slots.
  - @details Complexity: O(number of slots).
  - @param board Shared status board.
  - @param logger Shared syslog logger.
  - @param configuration Shared effective configuration.
  - @param metrics Shared system metrics sampler.
  - @param runners Runner of every slot in registry order; `None` marks a reserved slot.
  - @return Supervisor with no running thread.
- fn `pub fn start_all(&mut self)` (L503-507)
- fn `fn start(&mut self, slot: SlotId)` `priv` (L512-544)
  - @brief Start one slot.
  - @details Complexity: O(1) plus the thread spawn.
  - @param slot Slot to start.
- fn `pub fn stop_all(&mut self, grace: Duration) -> StopOutcome` (L558-589)
  - @brief Stop every running slot, joining every runner thread.
  - @details Sets every stop token and marks the slots `Stopping`. Each thread
is joined by its own waiter (`JoinWaiter`) and the supervisor
waits for the completions until the shared deadline. A thread
still alive at the deadline violates DES-114: its slot is
listed in `timed_out`, the violation is logged, and the
supervisor still waits for its exit, so `stop_all` never
returns while a runner thread runs (REQ-056). The final slot
state is published by the exiting runner (`supervise_runner`).
Complexity: O(number of slots) plus the longest runner exit.
  - @param grace Shared deadline of the expected runner exits.
  - @return Threads joined within the grace period and the slots joined after it.
- fn `pub fn is_running(&self, slot: SlotId) -> bool` (L596-598)

### fn `fn supervise_runner(runner: Arc<dyn Service>, context: ServiceContext)` `priv` (L611-639)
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

### struct `struct UnreportedExit` `priv` `#[derive(Debug)]` (L644-653)
- @brief Board receiving the `Failed` state.
- @brief Logger receiving the error record.

### impl `impl Drop for UnreportedExit` `priv` (L655-667)
- @brief Publish the panic outcome when the guard is still armed.
- fn `fn drop(&mut self)` `priv` (L657-666)
  - @brief Publish the panic outcome when the guard is still armed.

### struct `struct JoinWaiter` `priv` `#[derive(Debug)]` (L675-678)
- @brief Receiver of the completion signal.

### impl `impl JoinWaiter` `priv` (L680-710)
- @brief Start the waiter of one runner thread.
- @details Spawns a detached thread joining `thread`; the runner is joined
- fn `fn start(thread: JoinHandle<()>) -> Self` `priv` (L687-694)
  - @brief Start the waiter of one runner thread.
  - @details Spawns a detached thread joining `thread`; the runner is joined
exactly once, whatever the supervisor decides afterwards.
Complexity: O(1).
  - @param thread Handle of the runner thread, consumed.
  - @return Waiter of the completion.
- fn `fn wait_until(&self, deadline: Instant) -> bool` `priv` (L700-703)
  - @brief Wait for the completion until one deadline.
  - @details Complexity: O(remaining time).
  - @param deadline Instant after which the wait ends without a completion.
  - @return `true` when the thread exited before the deadline.
- fn `fn join(&self)` `priv` (L707-709)
  - @brief Wait for the completion without any bound.
  - @details Complexity: O(exit delay of the runner).

### fn `fn request_hard_restart()` `priv` `#[cfg(unix)]` (L717-723)

- fn `fn request_hard_restart() {}` `priv` (L729)
## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`SlotId`|enum|pub|41-50|pub enum SlotId|
|`SlotId`|impl|priv|52-108|impl SlotId|
|`SlotId.ALL`|const|pub|54||
|`SlotId.fn`|const|pub|64||
|`SlotId.fn`|const|pub|76||
|`SlotId.fn`|const|pub|88||
|`SlotId.fn`|const|pub|100||
|`ServiceState`|enum|pub|112-125|pub enum ServiceState|
|`ServiceState`|impl|priv|127-141|impl ServiceState|
|`ServiceState.fn`|const|pub|131||
|`ServiceStatus`|struct|pub|145-158|pub struct ServiceStatus|
|`ProcessPhase`|enum|pub|162-175|pub enum ProcessPhase|
|`ProcessPhase`|impl|priv|177-191|impl ProcessPhase|
|`ProcessPhase.fn`|const|pub|181||
|`ServiceBoard`|struct|pub|198-211|pub struct ServiceBoard|
|`ServiceBoard`|impl|priv|213-328|impl ServiceBoard|
|`ServiceBoard.new`|fn|pub|218-227|pub fn new(started_epoch: i64) -> Self|
|`ServiceBoard.initial_states`|fn|priv|233-245|fn initial_states() -> Vec<ServiceStatus>|
|`ServiceBoard.set_phase`|fn|pub|250-254|pub fn set_phase(&self, phase: ProcessPhase)|
|`ServiceBoard.phase`|fn|pub|260-265|pub fn phase(&self) -> ProcessPhase|
|`ServiceBoard.set_state`|fn|pub|273-280|pub fn set_state(&self, slot: SlotId, state: ServiceState...|
|`ServiceBoard.record_request`|fn|pub|285-289|pub fn record_request(&self, slot: SlotId)|
|`ServiceBoard.record_reload`|fn|pub|293-295|pub fn record_reload(&self)|
|`ServiceBoard.record_soft_restart`|fn|pub|299-301|pub fn record_soft_restart(&self)|
|`ServiceBoard.reloads`|fn|pub|306-308|pub fn reloads(&self) -> u64|
|`ServiceBoard.soft_restarts`|fn|pub|313-315|pub fn soft_restarts(&self) -> u64|
|`ServiceBoard.snapshot`|fn|pub|322-327|pub fn snapshot(&self) -> Vec<ServiceStatus>|
|`StopToken`|struct|pub|334-337|pub struct StopToken|
|`StopToken`|impl|priv|339-358|impl StopToken|
|`StopToken.new`|fn|pub|342-344|pub fn new() -> Self|
|`StopToken.stop`|fn|pub|348-350|pub fn stop(&self)|
|`StopToken.is_stopped`|fn|pub|355-357|pub fn is_stopped(&self) -> bool|
|`EffectiveConfig`|struct|pub|364-371|pub struct EffectiveConfig|
|`ConfigHandle`|type|pub|374||
|`ServiceError`|enum|pub|378-383|pub enum ServiceError|
|`fmt`|impl|priv|385-395|impl fmt::Display for ServiceError|
|`fmt.fmt`|fn|priv|389-394|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
|`ServiceContext`|struct|pub|402-415|pub struct ServiceContext|
|`Service`|trait|pub|421-430|pub trait Service: Send + Sync|
|`run`|fn|priv|429-436|fn run(&self, context: ServiceContext) -> Result<(), Serv...|
|`StopOutcome`|struct|pub|436-441|pub struct StopOutcome|
|`RunningService`|struct|priv|445-450|struct RunningService|
|`Supervisor`|struct|pub|456-469|pub struct Supervisor|
|`Supervisor`|impl|priv|471-599|impl Supervisor|
|`Supervisor.new`|fn|pub|480-495|pub fn new(|
|`Supervisor.start_all`|fn|pub|503-507|pub fn start_all(&mut self)|
|`Supervisor.start`|fn|priv|512-544|fn start(&mut self, slot: SlotId)|
|`Supervisor.stop_all`|fn|pub|558-589|pub fn stop_all(&mut self, grace: Duration) -> StopOutcome|
|`Supervisor.is_running`|fn|pub|596-598|pub fn is_running(&self, slot: SlotId) -> bool|
|`supervise_runner`|fn|priv|611-639|fn supervise_runner(runner: Arc<dyn Service>, context: Se...|
|`UnreportedExit`|struct|priv|644-653|struct UnreportedExit|
|`UnreportedExit`|impl|priv|655-667|impl Drop for UnreportedExit|
|`UnreportedExit.drop`|fn|priv|657-666|fn drop(&mut self)|
|`JoinWaiter`|struct|priv|675-678|struct JoinWaiter|
|`JoinWaiter`|impl|priv|680-710|impl JoinWaiter|
|`JoinWaiter.start`|fn|priv|687-694|fn start(thread: JoinHandle<()>) -> Self|
|`JoinWaiter.wait_until`|fn|priv|700-703|fn wait_until(&self, deadline: Instant) -> bool|
|`JoinWaiter.join`|fn|priv|707-709|fn join(&self)|
|`request_hard_restart`|fn|priv|717-723|fn request_hard_restart()|
|`request_hard_restart`|fn|priv|729|fn request_hard_restart() {}|


---

# syslog.rs | Rust | 175L | 16 symbols | 2 imports | 67 comments
> Path: `src/eastronsdmmonitor/service/syslog.rs`

## Imports
```
use std::ffi::CString;
use std::io::{self, Write};
```

## Definitions

### enum `pub enum LogLevel` `#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]` (L25-36)
- @brief Unrecoverable condition of one component (REQ-065, REQ-066).
- @brief Recoverable anomaly that does not change the lifecycle.

### impl `impl LogLevel` `priv` (L38-65)
- @brief Render the uppercase label used by the stderr echo.
- @return Static label text.
- const `pub const fn label(self) -> &'static str` (L42)
- const `const fn priority(self) -> libc::c_int` `priv` (L55)

### struct `pub struct SyslogLogger` `#[derive(Debug)]` (L71-74)
- @brief Whether messages additionally echo to the terminal stderr.

### impl `impl SyslogLogger` `priv` (L76-146)
- @brief Open the process-wide syslog connection with an identity.
- @details Calls `openlog(identity, LOG_PID, LOG_DAEMON)`; the C
- fn `pub fn open(identity: &str) -> Self` (L85-97)
  - @brief Open the process-wide syslog connection with an identity.
  - @details Calls `openlog(identity, LOG_PID, LOG_DAEMON)`; the C
interface reports no failure, so an identity containing an
interior NUL byte skips `openlog` and leaves the default
identity. The logger records whether stderr is a terminal
to decide the echo (A-28). Complexity: O(identity length).
  - @param identity Syslog identity tag, for example `eastronsdmmonitor`.
  - @return Logger bound to the opened connection.
- fn `pub fn log(&self, level: LogLevel, message: &str)` (L106-121)
  - @brief Submit one message to syslog and, when enabled, to stderr.
  - @details Submits the message through `syslog(priority, "%s", text)`;
interior NUL bytes are removed before the conversion. The
stderr echo renders `<LEVEL> <message>` on one line.
Complexity: O(message length).
  - @param level Severity of the message.
  - @param message Single-line message text.
- fn `pub fn error(&self, message: &str)` (L125-127)
  - @brief Log one message at `LogLevel::Error`.
  - @param message Single-line message text.
- fn `pub fn warning(&self, message: &str)` (L131-133)
  - @brief Log one message at `LogLevel::Warning`.
  - @param message Single-line message text.
- fn `pub fn notice(&self, message: &str)` (L137-139)
  - @brief Log one message at `LogLevel::Notice`.
  - @param message Single-line message text.
- fn `pub fn info(&self, message: &str)` (L143-145)
  - @brief Log one message at `LogLevel::Info`.
  - @param message Single-line message text.

### impl `impl Drop for SyslogLogger` `priv` (L148-157)
- @brief Close the process-wide syslog connection.
- fn `fn drop(&mut self)` `priv` (L150-156)
  - @brief Close the process-wide syslog connection.

### fn `fn stderr_is_terminal() -> bool` `priv` `#[cfg(unix)]` (L163-167)

### fn `fn stderr_is_terminal() -> bool` `priv` `#[cfg(not(unix))]` (L173-175)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`LogLevel`|enum|pub|25-36|pub enum LogLevel|
|`LogLevel`|impl|priv|38-65|impl LogLevel|
|`LogLevel.fn`|const|pub|42||
|`LogLevel.fn`|const|priv|55||
|`SyslogLogger`|struct|pub|71-74|pub struct SyslogLogger|
|`SyslogLogger`|impl|priv|76-146|impl SyslogLogger|
|`SyslogLogger.open`|fn|pub|85-97|pub fn open(identity: &str) -> Self|
|`SyslogLogger.log`|fn|pub|106-121|pub fn log(&self, level: LogLevel, message: &str)|
|`SyslogLogger.error`|fn|pub|125-127|pub fn error(&self, message: &str)|
|`SyslogLogger.warning`|fn|pub|131-133|pub fn warning(&self, message: &str)|
|`SyslogLogger.notice`|fn|pub|137-139|pub fn notice(&self, message: &str)|
|`SyslogLogger.info`|fn|pub|143-145|pub fn info(&self, message: &str)|
|`SyslogLogger`|impl|priv|148-157|impl Drop for SyslogLogger|
|`SyslogLogger.drop`|fn|priv|150-156|fn drop(&mut self)|
|`stderr_is_terminal`|fn|priv|163-167|fn stderr_is_terminal() -> bool|
|`stderr_is_terminal`|fn|priv|173-175|fn stderr_is_terminal() -> bool|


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

# app.js | JavaScript | 197L | 16 symbols | 0 imports | 6 comments
> Path: `src/eastronsdmmonitor/service/web/app.js`

## Definitions

- const `const REST_PORT = "__REST_PORT__";` (L9)
- const `const STATUS_URL = `http://${window.location.hostname}:${REST_PORT}/api/status`;` (L10)
- const `const POLL_INTERVAL_MS = 2000;` (L11)
- const `const CLOCK_INTERVAL_MS = 1000;` (L12)
### fn `function setConnection(text, online)` (L28-31)

### fn `function formatBytes(bytes)` (L33-42)

### fn `function formatUptime(seconds)` (L44-51)

### fn `const pad = (value) => String(value).padStart(2, "0")` (L49-53)

### fn `function renderApplication(application)` (L53-74)

### fn `function renderMeters(view)` (L79-108)
- @brief Render only cached measurements; null is unavailable and zero is a reading.
- @param {object|null} view REST snapshot containing devices, totals and unit labels.

### fn `function renderThreads(threads)` (L110-135)

### fn `function renderSystem(system)` (L137-153)

### fn `function renderClock(epoch)` (L155-165)

### fn `const pad = (value) => String(value).padStart(2, "0")` (L157-169)

### fn `async function fetchStatus()` (L169-178)

### fn `async function poll()` (L180-193)

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`REST_PORT`|const||9||
|`STATUS_URL`|const||10||
|`POLL_INTERVAL_MS`|const||11||
|`CLOCK_INTERVAL_MS`|const||12||
|`setConnection`|fn||28-31|function setConnection(text, online)|
|`formatBytes`|fn||33-42|function formatBytes(bytes)|
|`formatUptime`|fn||44-51|function formatUptime(seconds)|
|`pad`|fn||49-53|const pad = (value) => String(value).padStart(2, "0")|
|`renderApplication`|fn||53-74|function renderApplication(application)|
|`renderMeters`|fn||79-108|function renderMeters(view)|
|`renderThreads`|fn||110-135|function renderThreads(threads)|
|`renderSystem`|fn||137-153|function renderSystem(system)|
|`renderClock`|fn||155-165|function renderClock(epoch)|
|`pad`|fn||157-169|const pad = (value) => String(value).padStart(2, "0")|
|`fetchStatus`|fn||169-178|async function fetchStatus()|
|`poll`|fn||180-193|async function poll()|


---

# web_app.rs | Rust | 113L | 15 symbols | 4 imports | 43 comments
> Path: `src/eastronsdmmonitor/service/web_app.rs`

## Imports
```
use std::net::TcpListener;
use std::sync::Arc;
use crate::eastronsdmmonitor::service::http::{self, Request, Response, ServeError, ServeHooks};
use crate::eastronsdmmonitor::service::rest_api;
```

## Definitions

- const `pub const HTTP_LISTEN_ENDPOINT: &str = "127.0.0.1:18080";` (L27)
- @brief Loopback listen endpoint of the HTTP server (CTN-015).
- const `pub const WEB_PORT_PLACEHOLDER: &str = "__REST_PORT__";` (L30)
- @brief Placeholder replaced by the REST listen port inside `app.js` (REQ-069).
- const `pub const TEXT_HTML: &str = "text/html; charset=utf-8";` (L33)
- @brief Content type of the served HTML document.
- const `pub const TEXT_JAVASCRIPT: &str = "application/javascript; charset=utf-8";` (L36)
- @brief Content type of the served JavaScript module.
- const `const INDEX_HTML: &str = include_str!("web/index.html");` `priv` (L39)
- @brief Embedded HTML document of the status application (DES-119).
- const `const APP_JS: &str = include_str!("web/app.js");` `priv` (L42)
- @brief Embedded JavaScript module of the status application (DES-119).
- const `const TICK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);` `priv` (L45)
- @brief Minimum delay between two idle ticks of the HTTP server loop.
### struct `pub struct WebApp` `#[derive(Debug, Clone, Copy, Default)]` (L50-59)
- @brief Build the runner.
- fn `pub fn new() -> Self` (L56-58)
  - @brief Build the runner.
  - @details Complexity: O(1).
  - @return Runner instance.

### impl `impl WebApp` `priv` (L52-59)
- @brief Build the runner.
- @details Complexity: O(1).
- @return Runner instance.

### impl `impl Service for WebApp` `priv` (L61-90)
- @brief Bind the HTTP endpoint and serve until the stop token is set.
- @details A bind failure is `ServiceError::Fatal` (REQ-067); the
- fn `fn run(&self, context: ServiceContext) -> Result<(), ServiceError>` `priv` (L70-89)
  - @brief Bind the HTTP endpoint and serve until the stop token is set.
  - @details A bind failure is `ServiceError::Fatal` (REQ-067); the
shared `http::serve` loop handles connections and observes
the stop token within one poll. Complexity: O(connections).
  - @param context Execution context of the current run.
  - @return `Ok(())` after a requested stop.
  - @exception ServiceError::Fatal When `HTTP_LISTEN_ENDPOINT` cannot be bound.
  - @exception ServiceError::Failure When the accept loop cannot continue.

### struct `struct WebHandler` `priv` `#[derive(Debug)]` (L94-97)
- @brief JavaScript module with the REST port already substituted.

### impl `impl http::Handler for WebHandler` `priv` (L99-113)
- @brief Map the request path to an embedded asset.
- @details `/` and `/index.html` -> HTML document; `/app.js` ->
- fn `fn handle(&self, request: &Request) -> Response` `priv` (L106-112)
  - @brief Map the request path to an embedded asset.
  - @details `/` and `/index.html` -> HTML document; `/app.js` ->
JavaScript module; every other path -> `404 Not Found`
(REQ-068 to REQ-070). Complexity: O(asset size).
  - @param request Parsed request.
  - @return Response of the matched asset.

## Symbol Index
|Symbol|Kind|Vis|Lines|Sig|
|---|---|---|---|---|
|`HTTP_LISTEN_ENDPOINT`|const|pub|27||
|`WEB_PORT_PLACEHOLDER`|const|pub|30||
|`TEXT_HTML`|const|pub|33||
|`TEXT_JAVASCRIPT`|const|pub|36||
|`INDEX_HTML`|const|priv|39||
|`APP_JS`|const|priv|42||
|`TICK_INTERVAL`|const|priv|45||
|`WebApp`|struct|pub|50-59|pub struct WebApp|
|`WebApp`|impl|priv|52-59|impl WebApp|
|`WebApp.new`|fn|pub|56-58|pub fn new() -> Self|
|`WebApp`|impl|priv|61-90|impl Service for WebApp|
|`WebApp.run`|fn|priv|70-89|fn run(&self, context: ServiceContext) -> Result<(), Serv...|
|`WebHandler`|struct|priv|94-97|struct WebHandler|
|`http`|impl|priv|99-113|impl http::Handler for WebHandler|
|`http.handle`|fn|priv|106-112|fn handle(&self, request: &Request) -> Response|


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

### impl `impl FetchTarget` `priv` (L101-132)
- @brief Hardcoded HTTPS endpoint of the version source.
- @param self Version source.
- @return Endpoint URL string.
- const `pub const fn endpoint(self) -> &'static str` (L106)
  - @brief Hardcoded HTTPS endpoint of the version source.
  - @param self Version source.
  - @return Endpoint URL string.
  - @satisfies REQ-009 REQ-029
- const `pub const fn accept(self) -> &'static str` (L116)
  - @brief `Accept` header value sent to the version source.
  - @param self Version source.
  - @return Media type string (`application/json` or `application/vnd.github+json`).
- const `pub const fn source_name(self) -> &'static str` (L126)
  - @brief Human-readable source name used in failure notes (REQ-030).
  - @param self Version source.
  - @return Source name string (`crates.io` or `GitHub`).

### enum `pub enum FetchError` `#[derive(Debug, Clone, PartialEq, Eq)]` (L138-159)
- @brief Non-success HTTP status response (for example HTTP 429 or 503) (REQ-014).
- @brief HTTP status code of the response.

### impl `impl fmt::Display for FetchError` `priv` (L161-179)
- @brief Render the error as the `<reason>` text of REQ-030.
- @param f Output formatter.
- @return `fmt::Result` of the formatter.
- fn `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` `priv` (L165-178)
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

### struct `pub struct CheckEnv<'a>` (L295-302)
- @brief HTTPS transport returning a response body or a `FetchError`.
- @brief Absolute cache file path under `$HOME` (DES-007).

### impl `impl CheckEnv<'_>` `priv` (L304-319)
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

### fn `fn report_failure(` `priv` (L623-639)
- @brief Emit the failure note and write the 86400-second cache (REQ-014, REQ-015, A-05).
- @details The note renders with the hardcoded error color (REQ-026);
the cache write is best effort (REQ-046). Complexity: O(1).
- @param environment Side-effect environment of the running check.
- @param error Encountered error rendered in the note.
- @param out Writer receiving the colored failure note.
- @return `Ok(())` after the write.
- @exception io::Error When the writer fails.
- @satisfies REQ-014 REQ-015 REQ-026 REQ-046 A-05

### fn `pub fn run_version_check(` (L660-690)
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

### fn `pub fn run_version_report(` (L710-740)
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

### fn `fn fetch_report_source(` `priv` (L764-787)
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
|`FetchTarget`|impl|priv|101-132|impl FetchTarget|
|`FetchTarget.fn`|const|pub|106||
|`FetchTarget.fn`|const|pub|116||
|`FetchTarget.fn`|const|pub|126||
|`FetchError`|enum|pub|138-159|pub enum FetchError|
|`fmt`|impl|priv|161-179|impl fmt::Display for FetchError|
|`fmt.fmt`|fn|priv|165-178|fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result|
|`std`|impl|priv|181|impl std::error::Error for FetchError {}|
|`Transport`|trait|pub|187-194|pub trait Transport|
|`fetch`|fn|priv|193-203|fn fetch(&mut self, target: FetchTarget) -> Result<String...|
|`HttpTransport`|struct|pub|203-208|pub struct HttpTransport|
|`HttpTransport`|impl|priv|210-227|impl HttpTransport|
|`HttpTransport.new`|fn|pub|215-220|pub fn new(user_agent: impl Into<String>) -> Self|
|`HttpTransport.timeout`|fn|pub|224-226|pub fn timeout(&self) -> Duration|
|`HttpTransport`|impl|priv|229-259|impl Transport for HttpTransport|
|`HttpTransport.fetch`|fn|priv|242-258|fn fetch(&mut self, target: FetchTarget) -> Result<String...|
|`classify_error`|fn|priv|267-287|fn classify_error(error: &ureq::Error) -> FetchError|
|`CheckEnv`|struct|pub|295-302|pub struct CheckEnv<'a>|
|`CheckEnv`|impl|priv|304-319|impl CheckEnv<'_>|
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
|`report_failure`|fn|priv|623-639|fn report_failure(|
|`run_version_check`|fn|pub|660-690|pub fn run_version_check(|
|`run_version_report`|fn|pub|710-740|pub fn run_version_report(|
|`ReportSource`|struct|priv|745-750|struct ReportSource|
|`fetch_report_source`|fn|priv|764-787|fn fetch_report_source(|


---

# lib.rs | Rust | 22L | 2 symbols | 0 imports | 14 comments
> Path: `src/lib.rs`

## Definitions

### mod `pub mod eastronsdmmonitor` (L16-21)
- @brief Library crate root of `eastronsdmmonitor`: module tree and public re-exports.
!
- @details Declares the distributed application module tree under
! `src/eastronsdmmonitor/` (DES-004) and the renamed skeleton
! copy under `src/sdm/` (CTN-004, A-12). The skeleton
! copy is compiled as a library module through an explicit
! `#[path]` attribute because its root file is named `main.rs`;
! it declares no Cargo target, so exactly the two binary targets
! `eastronsdmmonitor` and `sdm` exist (DES-003). The
! re-exports expose `VERSION` (single version source derived
! from `CARGO_PKG_VERSION`) and the CLI entry `core::run` to both
! binaries `src/main.rs` and `src/bin/sdm.rs`, which
! invoke the identical dispatch (REQ-048).
!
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

