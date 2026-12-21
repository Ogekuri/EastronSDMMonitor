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

## `src/bin/sdm.rs` (Rust, 18L, 1 symbols)

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`main`|fn|priv|16-18|Execute the `sdm` CLI with the process arguments.|DES-003, REQ-048|

## `src/eastronsdmmonitor/colors.rs` (Rust, 87L, 6 symbols)
> Imports: `std::sync::OnceLock`, `serde_json::{Map, Value}`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`COLOR_CONFIG_JSON`|const|pub|25|Embedded internal JSON document with the hardcoded color configuration (REQ-040).||
|`NotificationColors`|struct|pub|32-37|ANSI SGR prefix wrapping the new-version availability notification (REQ-012).||
|`color_config`|fn|pub|46-51|Parse the embedded internal color JSON document once per process.||
|`CONFIG`|const|priv|47|||
|`palette`|fn|pub|60-64|Expose the ordered palette of color token to ANSI SGR prefix.||
|`notification_colors`|fn|pub|73-87|Resolve the hardcoded ANSI prefixes for notifications.|REQ-026, REQ-040, REQ-041|

## `src/eastronsdmmonitor/config.rs` (Rust, 1862L, 101 symbols)
> Imports: `std::fmt`, `std::fs::{self, File, OpenOptions}`, `std::io::{self, Write}`, `std::net::IpAddr`, `std::path::{Path, PathBuf}`, `std::sync::atomic::{AtomicU64, Ordering}`, `std::os::unix::fs::{OpenOptionsExt, PermissionsExt}`, `serde_json::{Map, Value}`, `super::management::PROGRAM_NAME`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`CONFIG_DIR_SEGMENTS`|const|pub|40|Global configuration directory segments relative to `$HOME`.||
|`CONFIG_FILE_NAME`|const|pub|43|Global configuration JSON file name.||
|`VERSION_CHECK_SECTION_TOKEN`|const|pub|46|Canonical token of the version-check schema section.||
|`DISABLE_VERSION_CHECK_PARAM_TOKEN`|const|pub|49|Canonical token of the automatic-check suppression parameter.||
|`DISABLE_VERSION_CHECK_ENUM`|const|pub|52|Ordered allowed values of the suppression parameter (Selection, REQ-042).||
|`DISABLE_VERSION_CHECK_ENABLED_VALUE`|const|pub|55|Enum token suppressing the automatic online check (REQ-043).||
|`DISABLE_VERSION_CHECK_DEFAULT_VALUE`|const|pub|58|Schema default keeping the automatic online check enabled (REQ-042).||
|`DEFAULT_HTTP_HOST`|const|pub|61|Default HTTP/PWA server listen host (`http:host`, CTN-015, REQ-130).||
|`DEFAULT_HTTP_PORT`|const|pub|64|Default HTTP/PWA server listen port (`http:port`, CTN-015, REQ-130).||
|`DEFAULT_DATA_DIR`|const|pub|67|Default history database directory path (`capture:data-dir`, REQ-098).||
|`PUSHOVER_PRIORITY_ENUM`|const|pub|70|Ordered allowed values of `alerting:pushover-priority` (REQ-103).||
|`DEBUG_ENABLED_ENUM`|const|pub|73|Ordered allowed values of `logging:debug` (REQ-111).||
|`DEBUG_SECTION_TOKENS`|const|pub|76|Canonical section tokens accepted by `logging:debug-sections` (REQ-111).||
|`AUTO_UPDATE_SECTION_TOKEN`|const|pub|90|Canonical token of the live auto-update schema section (REQ-134).||
|`AUTO_UPDATE_ENABLED_ENUM`|const|pub|93|Ordered allowed values of `auto_update:enabled` (REQ-134).||
|`DEFAULT_AUTO_UPDATE_ENABLED`|const|pub|96|Schema default keeping live auto-update enabled (REQ-134).||
|`DEFAULT_AUTO_UPDATE_CHECK_SECONDS`|const|pub|99|Schema default check interval in seconds for `auto_update:check-seconds` (REQ-134).||
|`MIN_AUTO_UPDATE_CHECK_SECONDS`|const|pub|102|Minimum allowed interval in seconds for `auto_update:check-seconds` (REQ-134).||
|`DEFAULT_AUTO_UPDATE_PUSHOVER_PRIORITY`|const|pub|105|Schema default Pushover priority for `auto_update:pushover-priority` (REQ-134).||
|`MAX_METER_LABEL_CHARS`|const|pub|108|Maximum character length of an optional meter label in `capture:devices` (REQ-087).||
|`ParamSpec`|struct|pub|115-126|Canonical CLI path token of the parameter.||
|`ParamSpec`|impl|priv|128-192|Render the constraints fragment placed after the type label.||
|`ParamSpec.constraints`|fn|pub|132-154|Render the constraints fragment placed after the type label.||
|`ParamSpec.allowed_values`|fn|pub|158-164|Render the comma-separated list of allowed values.||
|`ParamSpec.allows`|fn|pub|169-191|Report whether one raw value satisfies the parameter schema constraint.||
|`SectionSpec`|struct|pub|199-206|Canonical CLI path token of the section.||
|`SectionSpec`|impl|priv|208-218|Look up a parameter descriptor by canonical token.||
|`SectionSpec.param`|fn|pub|213-217|Look up a parameter descriptor by canonical token.||
|`DISABLE_VERSION_CHECK_PARAM`|const|pub|221|Schema descriptor of the automatic-check suppression parameter (REQ-042).||
|`VERSION_CHECK_SECTION`|const|pub|230|Schema descriptor of the version-check section.||
|`validate_host`|fn|pub|247-271|||
|`format_endpoint`|fn|pub|281-286|||
|`listen_endpoint`|fn|pub|296-304|||
|`HTTP`|const|pub|308|HTTP/PWA server listener settings (CTN-015, REQ-130).|CTN-015, REQ-130|
|`ConfiguredMeter`|struct|pub|334-341|TCP socket address of the RS-485 gateway.||
|`validate_meter_label`|fn|pub|350-360|||
|`parse_meters_with_labels`|fn|pub|371-397|||
|`parse_meters`|fn|pub|405-408|Decode unique meter identities; reject broadcast units, zero ports and duplicate aliases.|REQ-087|
|`parse_device`|fn|pub|417-429|Decode one optional Modbus RTU device identity (`IP:port/unit`).|REQ-106|
|`validate_data_dir`|fn|pub|438-443|Validate one history database directory path operand (`capture:data-dir`).|REQ-098|
|`resolve_data_dir`|fn|pub|452-460|Resolve a validated directory path against the user home directory.|REQ-098|
|`validate_optional_token`|fn|pub|468-471|Validate an optional credential/identifier token (`pushover-token`, `pushover-user`).|REQ-103|
|`parse_debug_sections`|fn|pub|481-502|Parse `logging:debug-sections` into a section bitmask.|REQ-111, REQ-112|
|`validate_vapid_subject`|fn|priv|508-529|Validate an optional configured VAPID contact URI.|DES-132|
|`redact_sensitive_config`|fn|pub|539-555|Redact sensitive credential values from an effective configuration projection.|REQ-109|
|`CAPTURE`|const|pub|559|Capture settings stored as schema-validated string operands.|REQ-087, REQ-088, REQ-092, REQ-093, REQ-098|
|`ALERTING`|const|pub|603|Alerting settings governing threshold monitoring, hysteresis, Pushover, and RS-485 physical alarm.|REQ-099, REQ-100, REQ-101, REQ-103, REQ-106|
|`LOGGING`|const|pub|668|Diagnostic logging settings controlling lightweight syslog debug output.|REQ-111, REQ-112|
|`AUTO_UPDATE`|const|pub|691|Automatic live self-update settings for service mode (REQ-134).|REQ-134, REQ-135, REQ-143|
|`WEB_PUSH`|const|pub|721|Optional VAPID identity settings for Web Push.|DES-132|
|`SCHEMA`|const|pub|748|Canonical configuration schema (DES-010).|CTN-015, DES-010, DES-132, REQ-130, REQ-134|
|`schema`|fn|pub|760-762|Access the canonical configuration schema.||
|`section`|fn|pub|773-775|Look up one schema section descriptor by canonical token.|DES-010, DES-058|
|`ConfigError`|struct|pub|782-785|Diagnostic message printed on stderr.||
|`ConfigError`|impl|priv|787-796|Build one configuration error from a diagnostic message.||
|`ConfigError.new`|fn|pub|791-795|Build one configuration error from a diagnostic message.||
|`fmt`|impl|priv|798-805|Render the diagnostic message.||
|`fmt.fmt`|fn|priv|802-804|Render the diagnostic message.||
|`std`|impl|priv|807|||
|`config_path`|fn|pub|816-821|Resolve the absolute global configuration file path.|CTN-008, DES-011|
|`default_config`|fn|pub|831-854|Build the schema-default configuration payload.||
|`prune_default_values`|fn|pub|868-895|Prune schema-default values from a configuration payload.|REQ-049, REQ-050, REQ-051, DES-101|
|`json_document`|fn|pub|906-910|Serialize one JSON value as one compact JSON document.|REQ-016, REQ-021|
|`write_json`|fn|priv|917-947|Recursive worker of `json_document`.||
|`json_type_name`|fn|pub|952-961|Name the JSON type of one value for diagnostics.||
|`quoted`|fn|priv|966-968|Wrap one token in single quotes for diagnostics.||
|`bracketed`|fn|priv|973-976|Render a sorted token list in bracketed form for diagnostics.||
|`sorted`|fn|priv|980-983|Sort and deduplicate a mutable token vector in place.||
|`unknown_keys_message`|fn|priv|992-994|Build an unknown-key diagnostic.||
|`validate_config`|fn|pub|1009-1069|Validate a configuration payload against the schema (sparse form).|CTN-015, DES-010, REQ-017, REQ-018, REQ-022, REQ-042, REQ-049, REQ-053, REQ-130|
|`open_temporary`|fn|priv|1078-1084|Open the same-directory temporary file used by the atomic write.||
|`read_prior_mode`|fn|priv|1092-1104|Read the permission bits of an existing target file.||
|`apply_prior_mode`|fn|priv|1112-1120|Apply prior permission bits to the temporary file.||
|`commit_temporary`|fn|priv|1133-1146|Write, fsync, and atomically move the temporary file onto the target.||
|`TEMPORARY_COUNTER`|const|priv|1149|Monotonic counter keeping temporary file names unique per process.||
|`atomic_write_json`|fn|pub|1169-1204|Persist a validated payload atomically (DES-014).|DES-014, REQ-017, REQ-018|
|`ensure_bootstrapped`|fn|pub|1218-1233|Create missing directories and bootstrap an absent file.|REQ-049, REQ-051, REQ-052|
|`read_payload`|fn|pub|1242-1253|Read and parse the persisted configuration JSON document.||
|`load_strict`|fn|pub|1267-1271|Load and strictly validate the global configuration.|REQ-049, REQ-053|
|`load_display`|fn|pub|1290-1312|Load the schema-shaped display view of the configuration.|DES-010, TST-008, REQ-019, REQ-023|
|`effective_config`|fn|pub|1325-1348|Materialize the effective configuration from a sparse payload.|REQ-016, REQ-049, REQ-053|
|`version_check_disabled`|fn|pub|1362-1369|Report whether the automatic version check is disabled.|REQ-042, REQ-043, REQ-044|
|`ConfigPath`|enum|pub|1375-1385|Whole-section path `Section`.||
|`ConfigPath`|impl|priv|1387-1407|Access the owning section descriptor.||
|`ConfigPath.fn`|const|pub|1390|Access the owning section descriptor.||
|`ConfigPath.canonical_path`|fn|pub|1399-1406|Render the canonical path text.||
|`valid_sections`|fn|priv|1411-1418|Render the comma-separated list of valid section tokens.||
|`resolve_path`|fn|pub|1432-1472|Resolve a canonical configuration path against the schema.|REQ-022, REQ-023|
|`get_value`|fn|pub|1482-1488|Extract the JSON value stored at a resolved path.||
|`parse_value`|fn|pub|1500-1510|Parse a raw CLI operand into the schema type of one parameter.|REQ-017, REQ-022|
|`root_mut`|fn|priv|1518-1525|Borrow the mutable root object of a payload.||
|`set_value`|fn|pub|1544-1574|Apply a validated `--set` mutation and return the sparse result.|REQ-017, REQ-023, REQ-049, REQ-050, REQ-051, DES-101|
|`unset_value`|fn|pub|1590-1609|Apply an `--unset` restore-to-default mutation.|REQ-018, REQ-023, REQ-049, REQ-051, DES-101|
|`operand_values`|fn|pub|1623-1646|Extract the operand tokens following one CLI flag.||
|`usage_examples`|fn|pub|1656-1701|Build schema-valid usage examples for one configuration flag.||
|`fail`|fn|pub|1711-1714|Report a configuration failure and yield the exit status.||
|`single`|fn|priv|1719-1721|Pop the single operand of a validated one-operand list.||
|`handle_get`|fn|pub|1739-1759|Execute `--get Path` (REQ-016).|REQ-016, REQ-022, REQ-023, REQ-049, REQ-053|
|`handle_set`|fn|pub|1774-1796|Execute `--set Path Value` (REQ-017, DES-014).|REQ-017, REQ-022, REQ-023, REQ-049, REQ-050, REQ-051, DES-014, DES-101|
|`handle_unset`|fn|pub|1810-1828|Execute `--unset Path` (REQ-018, DES-014).|REQ-018, REQ-022, REQ-023, REQ-049, REQ-051, DES-014, DES-101|
|`handle_print_raw`|fn|pub|1842-1862|Execute `--print-raw` (REQ-021).|REQ-021, REQ-023|

## `src/eastronsdmmonitor/config_render.rs` (Rust, 635L, 30 symbols)
> Imports: `std::io::{self, Write}`, `std::path::Path`, `serde_json::Value`, `unicode_width::UnicodeWidthStr`, `super::colors`, `super::config::{self, ConfigError, ConfigPath, ParamSpec,...`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`PREFIX_CONTINUE`|const|pub|27|Ancestor continuation segment: vertical bar plus three spaces.||
|`PREFIX_INDENT`|const|pub|30|Ancestor indent segment: exactly four ASCII spaces.||
|`EDGE_BRANCH`|const|pub|33|Tree edge marker for a node with a later real sibling.||
|`EDGE_LAST`|const|pub|36|Tree edge marker for the final real sibling at a depth.||
|`ROOT_HEADING_PRINT`|const|pub|39|Display heading of the virtual whole-tree root in `--print` mode (never a CLI path).||
|`ROOT_HEADING_INFO`|const|pub|42|Display heading of the virtual whole-tree root in `--info` mode (never a CLI path).||
|`ROOT_TOKEN`|const|priv|46|Token of the virtual display root (never a CLI path).||
|`TABLE_GLYPHS`|const|pub|57|Exhaustive glyph whitelist of every table the program prints (DES-053).|DES-053, DES-102|
|`NodeKind`|enum|pub|63-70|Virtual display root of the whole tree (never a CLI path).||
|`ConfigNode`|struct|pub|78-91|Canonical schema or CLI token, byte-exact (REQ-022); the virtual root token otherwise.||
|`ConfigNode`|impl|priv|93-119|Build one configuration tree node.||
|`ConfigNode.new`|fn|pub|102-118|Build one configuration tree node.||
|`display_width`|fn|pub|128-130|Measure the terminal display width of a string.||
|`format_table`|fn|pub|150-196|Render a rectangular box-drawing table (DES-013).|DES-013, DES-053, DES-054, DES-055, DES-056, DES-102|
|`render_tree`|fn|pub|212-222|Render a node hierarchy with the canonical prefix algorithm.|DES-012, REQ-019|
|`emit_node`|fn|priv|233-266|Emit one real node, its details, then its child nodes.||
|`json_string`|fn|priv|273-275|Encode one string as a compact JSON string literal.||
|`selection_rows`|fn|priv|281-290|Build `Sel` and `Value` rows with exactly one active marker.||
|`color_meaning`|fn|pub|301-310|Build the `Meaning` cell text for one enum token.|DES-010, REQ-040, REQ-042|
|`current_value`|fn|priv|319-323|Read the current value of one parameter from a schema-shaped payload.||
|`section_heading`|fn|priv|329-334|Build the shared section heading of `--print` and `--info`.||
|`build_print_section`|fn|pub|341-357|Build a `--print` node for one section with parameter children.|REQ-019|
|`build_print_parameter`|fn|pub|368-390|Build a `--print` node for one selection parameter.|REQ-019|
|`build_info_section`|fn|pub|399-421|Build an `--info` node for one fixed-schema section.|REQ-020|
|`build_info_parameter`|fn|pub|433-490|Build an `--info` node for one selection parameter.|REQ-020|
|`build_print_root`|fn|pub|503-525|Build the display root for `--print`.|REQ-019, REQ-022, DES-058|
|`build_info_root`|fn|pub|535-550|Build the display root for `--info`.|REQ-020, REQ-022, DES-058|
|`render_tree_command`|fn|priv|564-575|Load the display payload and render one configuration tree.||
|`handle_print`|fn|pub|593-606|Execute `--print [Path]` (REQ-019).|REQ-019, REQ-023|
|`handle_info`|fn|pub|622-635|Execute `--info [Path]` (REQ-020).|REQ-020, REQ-023|

## `src/eastronsdmmonitor/core.rs` (Rust, 342L, 27 symbols)
> Imports: `std::io::{self, Write}`, `std::path::PathBuf`, `std::process::Command`, `super::management::PROGRAM_NAME`, `super::service`, `super::version_check::{CheckEnv, FetchError, FetchTarget,...`, `super::{config, config_render, management, version_check}`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`VERSION`|const|pub|28|Semantic version of the application (single version source).||
|`CONFIG_FLAGS`|const|priv|31|Configuration CLI flags routed to the configuration subsystem (PRJ-006).||
|`Runtime`|trait|pub|46-70|Injected side-effect boundary of the CLI dispatch.||
|`now_epoch`|fn|priv|49-80|Read the current epoch seconds.||
|`home_dir`|fn|priv|53-80|Resolve the home directory deriving the cache and configuration paths (CTN-008).||
|`is_linux`|fn|priv|57-80|Report whether the current platform is Linux (CTN-009, A-09).||
|`run_command`|fn|priv|63-80|Spawn one management command with inherited standard streams.||
|`fetch`|fn|priv|69-80|GET the JSON body of one version source over HTTPS.||
|`SystemRuntime`|struct|pub|80-83|Blocking HTTPS transport of the version queries.||
|`SystemRuntime`|impl|priv|85-96|Build the production runtime with the application identity.||
|`SystemRuntime.new`|fn|pub|91-95|Build the production runtime with the application identity.|CTN-006|
|`SystemRuntime`|impl|priv|98-104|Build the default production runtime.||
|`SystemRuntime.default`|fn|priv|101-103|Build the default production runtime.||
|`SystemRuntime`|impl|priv|106-147|Read the current epoch seconds from the system clock.||
|`SystemRuntime.now_epoch`|fn|priv|109-111|Read the current epoch seconds from the system clock.||
|`SystemRuntime.home_dir`|fn|priv|115-120|Resolve the home directory from `$HOME`, then from the account database.||
|`SystemRuntime.is_linux`|fn|priv|124-126|Report whether the compile-time target platform is Linux.||
|`SystemRuntime.run_command`|fn|priv|135-138|Spawn one management command with inherited standard streams.||
|`SystemRuntime.fetch`|fn|priv|144-146|GET the JSON body of one version source over HTTPS.||
|`RuntimeTransport`|struct|priv|153-160|Adapter exposing one `Runtime` as the `Transport` of the version check.||
|`RuntimeTransport`|impl|priv|162-180|Bind one runtime and capture its clock and cache path.||
|`RuntimeTransport.new`|fn|priv|168-179|Bind one runtime and capture its clock and cache path.||
|`RuntimeTransport`|impl|priv|182-190|GET the JSON body of one version source over HTTPS.||
|`RuntimeTransport.fetch`|fn|priv|187-189|GET the JSON body of one version source over HTTPS.||
|`check_environment`|fn|priv|198-206|Assemble the side-effect environment of one version-check execution.||
|`dispatch`|fn|pub|242-311|Execute the gated version check, then dispatch commands.|REQ-001, REQ-002, REQ-007, REQ-016, REQ-017, REQ-018, REQ-019, REQ-020, REQ-021, REQ-027, REQ-028, REQ-029, REQ-030, REQ-031, REQ-032, REQ-033, REQ-034, REQ-035, REQ-036, REQ-037, REQ-038, REQ-042, REQ-043, REQ-044, REQ-045, REQ-054, PRJ-006, PRJ-010|
|`run`|fn|pub|324-342|Execute the CLI with the process arguments and the real I/O boundary.|REQ-001, REQ-002, REQ-007, REQ-056, REQ-067, PRJ-003, PRJ-006|

## `src/eastronsdmmonitor/management.rs` (Rust, 327L, 18 symbols)
> Imports: `std::io::{self, Write}`, `super::core::Runtime`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`PROGRAM_NAME`|const|pub|18|Canonical program name used across help text and cargo commands.||
|`DEVELOP_REPOSITORY_URL`|const|pub|21|Development source repository of the `--dev`/`--develop` upgrade variants (REQ-032).||
|`DEVELOP_BRANCH`|const|pub|24|Development branch installed by the `--dev`/`--develop` upgrade variants (REQ-032).||
|`UPGRADE_COMMAND`|const|pub|33|Exact `cargo install` argv executed on Linux by `--upgrade` without `--force` (REQ-003).||
|`UPGRADE_FORCE_COMMAND`|const|pub|42|Exact `cargo install` argv executed on Linux by `--upgrade --force` (REQ-035).||
|`UPGRADE_DEVELOP_COMMAND`|const|pub|52|Exact `cargo install` argv executed on Linux by `--upgrade --dev` or `--upgrade --develop` without `--force` (REQ-032).||
|`UPGRADE_DEVELOP_FORCE_COMMAND`|const|pub|68|Exact `cargo install` argv executed on Linux by `--upgrade --dev --force` or `--upgrade --develop --force` (REQ-036).||
|`UNINSTALL_COMMAND`|const|pub|82|Exact `cargo uninstall` argv executed on Linux by `--uninstall` (REQ-005).||
|`FLAG_COLUMN_WIDTH`|const|priv|87|Flag column width keeping help-screen lines aligned (REQ-001 template).||
|`is_linux`|fn|pub|97-99|Report whether the current operating system is Linux.|CTN-009|
|`help_entry`|fn|pub|109-111|Render one aligned help-screen entry line.|REQ-001, REQ-039|
|`build_help_text`|fn|pub|126-194|Render the full help screen text (REQ-001 template).|REQ-001, REQ-039|
|`upgrade_command`|fn|pub|210-217|Select the exact upgrade argv for the requested variant.|REQ-003, REQ-032, REQ-034, REQ-035, REQ-036, REQ-037|
|`print_help`|fn|pub|225-228|Print the full help screen to the output writer.|REQ-001, PRJ-005|
|`manual_fallback`|fn|priv|236-241|Render the non-Linux manual fallback of one management command.||
|`cmd_upgrade`|fn|pub|261-270|Upgrade the installed binary through `cargo install` on Linux.|REQ-003, REQ-004, REQ-032, REQ-033, REQ-034, REQ-035, REQ-036, REQ-037, CTN-009|
|`cmd_uninstall`|fn|pub|286-292|Uninstall the binary through `cargo uninstall` on Linux.|REQ-005, REQ-006, CTN-009|
|`run_management_command`|fn|priv|309-327|Execute one management command through the platform gate.|REQ-004, REQ-006, CTN-009|

## `src/eastronsdmmonitor/mod.rs` (Rust, 27L, 7 symbols)

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`colors`|mod|pub|21|Root of the `eastronsdmmonitor` application module tree. !|DES-004, DES-005, DES-006, DES-011, DES-111|
|`config`|mod|pub|22|||
|`config_render`|mod|pub|23|||
|`core`|mod|pub|24|||
|`management`|mod|pub|25|||
|`service`|mod|pub|26|||
|`version_check`|mod|pub|27|||

## `src/eastronsdmmonitor/service/alerting.rs` (Rust, 964L, 42 symbols)
> Imports: `std::net::SocketAddr`, `std::sync::Arc`, `std::thread`, `std::time::{Duration, Instant}`, `serde_json::json`, `super::bus::ModbusBus`, `super::pushover::{HttpPushoverSender, PushoverMessage, Pu...`, `super::supervisor::{Service, ServiceContext, ServiceError...`, `super::syslog::{DebugSection, SyslogLogger}`, `crate::eastronsdmmonitor::{config, version_check}`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`TICK`|const|pub|37|Scheduler sleep tick observing the stop token at least ten times per second (DES-114).||
|`DISPLAY_REFRESH`|const|priv|40|Board projection refresh cadence keeping live hysteresis countdowns fresh in the UI.||
|`DEACTIVATE_RETRIES`|const|priv|43|Maximum bounded attempts to de-energize the physical alarm relay (REQ-108).||
|`DEACTIVATE_RETRY_DELAY`|const|priv|46|Delay between bounded physical alarm deactivation retries.||
|`AlertPhase`|enum|pub|50-59|Combined power is below threshold and alarm is inactive.||
|`AlertPhase`|impl|priv|61-80|Canonical lowercase state label exposed in `/api/status` (REQ-102, REQ-109).||
|`AlertPhase.fn`|const|pub|65|||
|`AlertPhase.fn`|const|pub|77|||
|`AlertTransition`|enum|pub|84-103|No confirmed alarm activation or recovery occurred on this evaluation.||
|`AlertStateMachine`|struct|pub|109-118|Current FSM state.||
|`AlertStateMachine`|impl|priv|120-126|Initialize in `AlertPhase::Normal` with no active timers.||
|`AlertStateMachine.default`|fn|priv|123-125|Initialize in `AlertPhase::Normal` with no active timers.||
|`AlertStateMachine`|impl|priv|128-325|Initialize in `AlertPhase::Normal` with no active timers.||
|`AlertStateMachine.fn`|const|pub|132|||
|`AlertStateMachine.fn`|const|pub|144|||
|`AlertStateMachine.fn`|const|pub|151|||
|`AlertStateMachine.fn`|const|pub|158|||
|`AlertStateMachine.hysteresis_elapsed`|fn|pub|167-174|||
|`AlertStateMachine.hysteresis_remaining`|fn|pub|183-190|||
|`AlertStateMachine.armed_duration`|fn|pub|197-200|||
|`AlertStateMachine.evaluate`|fn|pub|216-324|Advance the state machine by one power sample evaluation (REQ-100 to REQ-102).|REQ-100, REQ-101, REQ-102|
|`AlertSettings`|struct|priv|329-348|Evaluation period (REQ-099).||
|`AlertSettings`|impl|priv|350-417|Decode alerting settings from the shared effective configuration.||
|`AlertSettings.load`|fn|priv|356-403|Decode alerting settings from the shared effective configuration.||
|`AlertSettings.pushover_configured`|fn|priv|407-409|Report whether both Pushover user and token are configured (REQ-104).||
|`AlertSettings.alarm_target`|fn|priv|413-416|Physical alarm target tuple `(endpoint, unit, coil)` when configured.||
|`AlertTelemetry`|struct|priv|421-438|Last observed combined active power in Watts.||
|`format_notification`|fn|pub|452-493|||
|`deactivate_relay_with_retry`|fn|priv|504-531|De-energize one physical RS-485 alarm coil with bounded retries (REQ-108).|REQ-089, REQ-108|
|`activate_relay`|fn|priv|539-560|Energize one physical RS-485 alarm coil over the shared bus (REQ-107).|REQ-089, REQ-107|
|`publish`|fn|priv|570-610|Publish the live alerting snapshot onto `ServiceBoard::alerting` (REQ-109).|REQ-109|
|`Alerting`|struct|pub|616-619|Runner of the `alerting` registry slot (DES-113, DES-127).||
|`Alerting`|impl|priv|621-768|Build the production alerting runner using `HttpPushoverSender`.||
|`Alerting.new`|fn|pub|625-629|||
|`Alerting.with_sender`|fn|pub|635-637|||
|`Alerting.dispatch_pushover`|fn|priv|644-698|Deliver a Pushover notification if configured and record telemetry (REQ-104, REQ-105).||
|`Alerting.sync_physical_alarm`|fn|priv|709-767|Reconcile the physical RS-485 alarm relay state against the desired alarm state.||
|`Alerting`|impl|priv|770-776|Build the default production alerting runner.||
|`Alerting.default`|fn|priv|773-775|Build the default production alerting runner.||
|`sleep_tick`|fn|priv|780-784|Observe a sleep interval while polling `stop` at `TICK` resolution (DES-114).||
|`Alerting`|impl|priv|786-964|Monitor combined active power, apply hysteresis, notify, and drive the RS-485 alarm until stopped.||
|`Alerting.run`|fn|priv|799-963|Monitor combined active power, apply hysteresis, notify, and drive the RS-485 alarm until stopped.|DES-113, DES-114, DES-127, REQ-099, REQ-100, REQ-101, REQ-102, REQ-103, REQ-104, REQ-105, REQ-106, REQ-107, REQ-108, REQ-109, REQ-112|

## `src/eastronsdmmonitor/service/auto_update.rs` (Rust, 1697L, 81 symbols)
> Imports: `std::fmt`, `std::fs::{self, File, OpenOptions}`, `std::io::{self, Cursor, Read, Write}`, `std::path::{Path, PathBuf}`, `std::process::{Command, Stdio}`, `std::sync::Arc`, `std::thread`, `std::time::{Duration, Instant}`, `std::os::unix::fs::PermissionsExt`, `flate2::read::GzDecoder`, `ring::digest::{digest, SHA256}`, `serde_json::{json, Value}`, `tar::Archive`, `super::alerting::AlertPhase`, `super::pushover::{HttpPushoverSender, PushoverMessage, Pu...`, `super::syslog::{DebugSection, SyslogLogger}`, `crate::eastronsdmmonitor::config`, `crate::eastronsdmmonitor::core::VERSION`, `crate::eastronsdmmonitor::management::PROGRAM_NAME`, `crate::eastronsdmmonitor::version_check::{self, CRATES_IO...`, `std::fmt::Write as _`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`SHORT_PROGRAM_NAME`|const|priv|56|Sibling short-name executable updated alongside the primary binary when present (DES-003, REQ-139).||
|`TARGET_TRIPLE`|const|pub|59|Compiled Rust target triple embedded at build time by `build.rs` (DES-135).||
|`PENDING_UPDATE_RELATIVE_PATH`|const|pub|62|Relative path segments of the post-restart pending update marker under `$HOME` (REQ-142).||
|`ALLOWED_UPDATE_HOSTS`|const|pub|65|Strict HTTPS host allowlist for all auto-update network requests and redirects (REQ-136).||
|`GITHUB_RELEASE_DOWNLOAD_BASE`|const|pub|73|GitHub Release download URL base (REQ-136).||
|`TICK`|const|pub|77|Scheduler sleep tick observing the stop token at least five times per second (DES-114).||
|`METADATA_TIMEOUT`|const|pub|80|Timeout budget for crates.io metadata and `SHA256SUMS` requests.||
|`DOWNLOAD_TIMEOUT`|const|pub|83|Timeout budget for release tarball downloads.||
|`SMOKE_TEST_TIMEOUT`|const|pub|86|Timeout budget for each pre-rename smoke-test subprocess invocation (REQ-139).||
|`MAX_METADATA_BYTES`|const|pub|89|Maximum accepted byte length for crates.io JSON or `SHA256SUMS` text responses.||
|`MAX_ARCHIVE_BYTES`|const|pub|92|Maximum accepted byte length for downloaded release `.tar.gz` archives (64 MiB).||
|`MAX_EXTRACTED_BINARY_BYTES`|const|pub|95|Maximum accepted byte length for one extracted binary inside the release archive (64 MiB).||
|`MAX_REDIRECTS`|const|pub|98|Maximum HTTPS redirects followed when downloading release assets (REQ-136).||
|`INITIAL_BACKOFF_SECONDS`|const|pub|101|Initial exponential backoff delay in seconds after a transient error (REQ-140).||
|`MAX_BACKOFF_SECONDS`|const|pub|104|Maximum exponential backoff delay in seconds after consecutive transient errors (REQ-140).||
|`RestartMode`|enum|pub|108-113|Running under `systemd` (`INVOCATION_ID` present): exit `3` via `SIGUSR2`.||
|`RestartMode`|impl|priv|115-137|Canonical lowercase label exposed in `/api/status` and `pending_update.json`.||
|`RestartMode.fn`|const|pub|119|||
|`RestartMode.detect`|fn|pub|131-136|||
|`UpdateFetchError`|enum|pub|141-154|URL rejected by the strict HTTPS host allowlist (REQ-136).||
|`fmt`|impl|priv|156-170|Render a single-line English diagnostic.||
|`fmt.fmt`|fn|priv|158-169|Render a single-line English diagnostic.||
|`std`|impl|priv|172|||
|`UpdateTransport`|trait|pub|178-204|Side-effect boundary for HTTPS auto-update requests.||
|`fetch_text`|fn|priv|185-213|Download a UTF-8 text resource over HTTPS up to `max_bytes`.||
|`fetch_bytes`|fn|priv|198-213|Download a binary resource over HTTPS up to `max_bytes`.||
|`validate_https_url`|fn|pub|213-236|Validate that a URL uses HTTPS and targets one of `ALLOWED_UPDATE_HOSTS` (REQ-136).|REQ-136|
|`HttpUpdateTransport`|struct|pub|240-243|`User-Agent` header value sent on every request.||
|`HttpUpdateTransport`|impl|priv|245-320|Construct the production transport carrying the application `User-Agent`.||
|`HttpUpdateTransport.new`|fn|pub|249-253|||
|`HttpUpdateTransport.get_bytes`|fn|priv|262-319|Execute a bounded HTTPS GET following up to `MAX_REDIRECTS` allowlisted redirects.|REQ-136|
|`HttpUpdateTransport`|impl|priv|322-327|Construct the default production `HttpUpdateTransport`.||
|`HttpUpdateTransport.default`|fn|priv|324-326|Construct the default production `HttpUpdateTransport`.||
|`HttpUpdateTransport`|impl|priv|329-351|Fetch a UTF-8 text payload over allowlisted HTTPS (REQ-136).||
|`HttpUpdateTransport.fetch_text`|fn|priv|331-340|Fetch a UTF-8 text payload over allowlisted HTTPS (REQ-136).||
|`HttpUpdateTransport.fetch_bytes`|fn|priv|343-350|Fetch raw binary bytes over allowlisted HTTPS (REQ-136).||
|`classify_ureq_error`|fn|priv|354-369|Map a `ureq` transport error onto `UpdateFetchError`.||
|`release_bundle_name`|fn|pub|377-379|||
|`release_asset_urls`|fn|pub|387-393|||
|`parse_sha256sums`|fn|pub|403-425|||
|`sha256_hex`|fn|pub|433-441|||
|`verify_sha256`|fn|pub|450-454|||
|`check_dir_writable`|fn|pub|462-475|Verify write permission in the executable parent directory before downloading (REQ-137).|REQ-137|
|`StagedBinaries`|struct|pub|479-484|Staged path of the primary `eastronsdmmonitor` executable (`0755`, fsynced).||
|`StagedBinaries`|impl|priv|486-494|Remove any leftover staged temporary files on error or cancellation.||
|`StagedBinaries.cleanup`|fn|pub|488-493|Remove any leftover staged temporary files on error or cancellation.||
|`extract_bundle_binaries`|fn|pub|507-595|Extract release binaries from a verified `.tar.gz` archive into `dest_dir` in pure safe Rust (DES-136, REQ-138).|DES-136, REQ-138|
|`write_executable_entry`|fn|priv|598-622|Stream one tar file entry into `dest_file`, apply mode `0755`, and `fsync` (REQ-138).||
|`run_command_bounded`|fn|priv|625-665|Execute a command with a bounded timeout, returning `(exit_code, stdout, stderr)`.||
|`smoke_test_binary`|fn|pub|680-733|Smoke-test a staged binary before atomic rename using `--help` and `--print` (REQ-139).|REQ-139|
|`install_staged_binaries`|fn|pub|746-779|Atomically rename staged executable(s) onto `current_exe` and any writable sibling `sdm` (REQ-139).|REQ-139|
|`PendingUpdateMarker`|struct|pub|783-796|Version running before the update.||
|`pending_update_path`|fn|pub|803-807|||
|`write_pending_update_marker`|fn|pub|816-841|Atomically persist the pending-update marker via temp file, `fsync`, and `rename` (REQ-142).|REQ-142|
|`take_pending_update_marker`|fn|pub|849-879|||
|`compute_backoff_seconds`|fn|pub|888-896|||
|`AutoUpdateSettings`|struct|priv|900-913|Whether periodic live auto-updating is enabled.||
|`AutoUpdateSettings`|impl|priv|915-961|Decode `auto_update` and Pushover credential settings from shared configuration.||
|`AutoUpdateSettings.load`|fn|priv|917-955|Decode `auto_update` and Pushover credential settings from shared configuration.||
|`AutoUpdateSettings.pushover_configured`|fn|priv|958-960|Report whether both Pushover credentials are configured.||
|`AutoUpdateTelemetry`|struct|priv|965-986|Current runner state label (`idle`, `disabled`, `checking`, `downloading`, `verifying`, `deferred`, `restarting`, `suspended`, `error`).||
|`AutoUpdateTelemetry`|impl|priv|988-1003|||
|`AutoUpdateTelemetry.default`|fn|priv|989-1002|||
|`publish_telemetry`|fn|priv|1006-1032|Publish live auto-update telemetry onto `ServiceBoard::auto_update` (REQ-135).||
|`RestartCallback`|type|pub|1035|Callback type triggered when an update is installed and ready to restart the service.||
|`production_restart`|fn|priv|1044-1049|Default production restart trigger for `auto-update` (REQ-142).|REQ-142|
|`AutoUpdate`|struct|pub|1055-1074|Runner of the `auto-update` registry slot (DES-112, DES-113, PRJ-015).||
|`AutoUpdate`|impl|priv|1076-1532|Build the production `auto-update` runner.|DES-113, DES-135|
|`AutoUpdate.new`|fn|pub|1081-1093|||
|`AutoUpdate.for_testing`|fn|pub|1107-1128|||
|`AutoUpdate.resolve_home`|fn|priv|1131-1139|Resolve the active `$HOME` directory.||
|`AutoUpdate.resolve_exe`|fn|priv|1142-1147|Resolve the active executable path.||
|`AutoUpdate.resolve_restart_mode`|fn|priv|1150-1152|Resolve the active restart mode.||
|`AutoUpdate.handle_post_restart_marker`|fn|priv|1162-1234|Process any pending post-restart update marker once `ProcessPhase::Running` is reached (PRJ-015, REQ-143).|PRJ-015, REQ-119, REQ-143|
|`AutoUpdate.perform_update_cycle`|fn|priv|1239-1531|||
|`AutoUpdate`|impl|priv|1534-1539|Construct the default production `AutoUpdate` runner.||
|`AutoUpdate.default`|fn|priv|1536-1538|Construct the default production `AutoUpdate` runner.||
|`record_transient_error`|fn|priv|1542-1555|Record a transient failure with exponential backoff (REQ-140).||
|`record_failed_version`|fn|priv|1558-1572|Record a permanent verification or smoke-test failure to suppress retry loops (REQ-140).||
|`AutoUpdate`|impl|priv|1574-1697|Execute the `auto-update` runner loop until the stop token is set.||
|`AutoUpdate.run`|fn|priv|1586-1696|Execute the `auto-update` runner loop until the stop token is set.|DES-113, DES-114, REQ-134, REQ-135, REQ-136, REQ-137, REQ-138, REQ-139, REQ-140, REQ-141, REQ-142, REQ-143|

## `src/eastronsdmmonitor/service/bus.rs` (Rust, 379L, 22 symbols)
> Imports: `std::collections::BTreeMap`, `std::io`, `std::net::{SocketAddr, TcpStream}`, `std::sync::{Arc, Mutex}`, `std::thread`, `std::time::{Duration, Instant}`, `super::meter::{self, COIL_OFF, COIL_ON}`, `super::supervisor::StopToken`, `super::syslog::{DebugSection, SyslogLogger}`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`CONNECT_TIMEOUT`|const|pub|30|Connection timeout for establishing one TCP-to-RS485 gateway session.||
|`WRITE_TIMEOUT`|const|pub|33|Write timeout for transmitting one Modbus RTU request frame.||
|`TURNAROUND_DELAY`|const|pub|36|Minimum half-duplex RS-485 turn-around silence between consecutive frames on one bus.||
|`FC04_MAX_ATTEMPTS`|const|pub|39|Total attempts (one initial plus one bounded retry) for a meter `0x04` read (REQ-089).||
|`RETRY_SETTLE_DELAY`|const|pub|42|RS-485 bus settle silence observed between dropping a failed session and retrying `0x04`.||
|`RETRY_SETTLE_SLICE`|const|priv|45|Polling slice used while waiting `RETRY_SETTLE_DELAY` so stops cancel promptly (DES-114).||
|`wait_retry_settle`|fn|priv|53-63|Wait for `RETRY_SETTLE_DELAY` while observing `stop` so shutdown stays responsive.|DES-114, REQ-089|
|`EndpointSession`|struct|priv|67-72|Active persistent TCP stream, or `None` when disconnected.||
|`EndpointSession`|impl|priv|74-121|Ensure an open TCP stream to `endpoint` exists, connecting lazily when absent.||
|`EndpointSession.ensure_connected`|fn|priv|82-100|Ensure an open TCP stream to `endpoint` exists, connecting lazily when absent.||
|`EndpointSession.wait_turnaround`|fn|priv|105-112|Wait for the remaining RS-485 turn-around silence before transmitting.||
|`EndpointSession.disconnect`|fn|priv|117-120|Drop the active TCP stream after a framing or transport error.||
|`ModbusBus`|struct|pub|127-130|Map from gateway socket address to its serialized session lock.||
|`ModbusBus`|impl|priv|132-379|Build an empty Modbus bus pool.||
|`ModbusBus.new`|fn|pub|136-138|||
|`ModbusBus.endpoint_session`|fn|priv|145-154|Look up or create the per-endpoint session lock without holding the outer lock across I/O.||
|`ModbusBus.read_metric_once`|fn|priv|169-209|Execute a single Modbus RTU input-register read (`0x04`) attempt on the shared endpoint session.|DES-126, REQ-089, REQ-090, REQ-112|
|`ModbusBus.read_metric_with_stop`|fn|pub|228-282|Execute one Modbus RTU input-register read (`0x04`) with bounded stop-aware retry.|DES-114, DES-126, REQ-089, REQ-090, REQ-112|
|`ModbusBus.read_metric`|fn|pub|296-304|Execute one Modbus RTU input-register read (`0x04`) on the shared endpoint session.|DES-126, REQ-089, REQ-090, REQ-112|
|`ModbusBus.write_single_coil`|fn|pub|319-359|Execute one Modbus RTU single-coil write (`0x05`) on the shared endpoint session.|DES-126, REQ-089, REQ-107, REQ-108, REQ-112|
|`ModbusBus.retain_endpoints`|fn|pub|365-369|Retain only endpoints currently referenced by capture or alerting configuration.||
|`ModbusBus.close_all`|fn|pub|374-378|Close every open gateway session immediately.||

## `src/eastronsdmmonitor/service/capture.rs` (Rust, 507L, 18 symbols)
> Imports: `super::bus::ModbusBus`, `super::history::{cutoff, write_dirty_snapshots, Device, H...`, `super::meter::METRICS`, `super::supervisor::{Service, ServiceContext, ServiceError...`, `super::syslog::{DebugSection, SyslogLogger}`, `crate::eastronsdmmonitor::config::{self, ConfiguredMeter}`, `crate::eastronsdmmonitor::version_check`, `serde_json::json`, `std::collections::BTreeMap`, `std::io`, `std::net::SocketAddr`, `std::path::{Path, PathBuf}`, `std::sync::RwLock`, `std::time::{Duration, Instant}`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`CONNECT_TIMEOUT`|const|pub|39|Connection budget of one endpoint session establishment (re-exported for compatibility).||
|`WRITE_TIMEOUT`|const|pub|41|Write budget of one request frame (re-exported for compatibility).||
|`TICK`|const|pub|43|Scheduler tick: the stop token is observed at least this often (DES-114).||
|`HISTORY_DIR`|const|pub|45|Default history directory path relative to the home directory (REQ-098).||
|`ACTIVE_POWER_METRIC_INDEX`|const|priv|48|Index of `Active power` inside `METRICS` (used to publish combined power for alerting).||
|`Capture`|struct|pub|51-71|Runner of the `data-capture-monitoring` slot; stateless, every run rebuilds its schedule.||
|`Settings`|struct|priv|58-71|Ordered configured meters with optional labels (REQ-087).||
|`Settings`|impl|priv|73-129|Decode the capture settings from the effective configuration.||
|`Settings.load`|fn|priv|83-116|Decode the capture settings from the effective configuration.|REQ-087, REQ-088, REQ-092, REQ-093, REQ-098|
|`Settings.active_endpoints`|fn|priv|120-128|Collect every active gateway socket address across meters and the physical alarm.||
|`resolve_home_dir`|fn|priv|134-139|Resolve the user home directory from `$HOME`, falling back to `std::env::home_dir`.||
|`acquire`|fn|priv|155-172|Acquire the full metric sweep of one device over the shared per-endpoint Modbus bus.|DES-114, DES-126, REQ-089, REQ-091|
|`publish`|fn|priv|189-233|Publish the REST projection of the retained readings and combined active power on the shared board.|REQ-087, REQ-095, REQ-097, REQ-099|
|`checkpoint_shared`|fn|priv|245-267|Checkpoint dirty shards from the shared `RwLock<History>` without holding any lock across disk I/O (DES-133).|DES-114, DES-133, REQ-092, REQ-093|
|`purge_expired_on_disk`|fn|priv|279-319|Run `History::expire` and immediately checkpoint on disk when retention removed or dirtied shards (REQ-092).|REQ-092, REQ-093|
|`publish_shared`|fn|priv|325-333|Publish the REST projection from the shared `RwLock<History>` under a brief read lock (DES-133).||
|`Capture`|impl|priv|335-507|Restore, expire, poll, publish, and checkpoint until the stop token is set.||
|`Capture.run`|fn|priv|350-506|Restore, expire, poll, publish, and checkpoint until the stop token is set.|REQ-088, REQ-089, REQ-092, REQ-093, REQ-094, REQ-098, DES-114, DES-126, DES-133|

## `src/eastronsdmmonitor/service/history.rs` (Rust, 993L, 48 symbols)
> Imports: `super::meter::METRICS`, `super::supervisor::StopToken`, `crate::eastronsdmmonitor::config::ConfiguredMeter`, `crate::eastronsdmmonitor::version_check::civil_from_days`, `serde_json::{json, Value}`, `std::collections::{BTreeMap, VecDeque}`, `std::fs::{self, File}`, `std::io::{self, BufReader, BufWriter, Read, Write}`, `std::net::SocketAddr`, `std::path::{Path, PathBuf}`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`Device`|type|pub|28|Stable device key: TCP endpoint of the gateway and Modbus unit, independent of order.||
|`Values`|type|pub|30|Native register-pair floats in `METRICS` order; NaN denotes an unavailable channel.||
|`Sample`|type|pub|32|UTC epoch seconds and the unscaled measurements taken at that instant.||
|`DAY`|const|priv|35|Seconds of one UTC day; the shard partition granularity.||
|`WIDTH`|const|priv|37|Binary record width: eight epoch bytes plus one binary32 per collected quantity.||
|`SHARD_EXTENSION`|const|priv|39|File extension of a committed shard checkpoint.||
|`STAGING_EXTENSION`|const|priv|41|File extension of the staging sibling renamed over a committed checkpoint.||
|`MAX_HISTORY_BUCKETS`|const|pub|44|Maximum number of time buckets returned by `History::query_consumption` (REQ-116).||
|`CLEAN_BUCKET_SECONDS`|const|priv|47|Clean human-readable bucket durations in seconds (REQ-116).||
|`NOMINAL_MONTH_SECONDS`|const|priv|52|Nominal seconds emitted in `bucket_seconds` when `bucket_unit` is `"month"` (REQ-115).||
|`BucketRequest`|enum|pub|60-67|Automatic clean fixed-duration bucket selection.||
|`ACTIVE_POWER_IDX`|const|priv|70|Index of `Active power` (W) inside `METRICS`.||
|`IMPORTED_ACTIVE_ENERGY_IDX`|const|priv|73|Index of `Imported active energy` (kWh raw -> x1000 Wh) inside `METRICS`.||
|`TOTAL_ACTIVE_ENERGY_IDX`|const|priv|76|Index of `Total active energy` (kWh raw -> x1000 Wh) inside `METRICS`.||
|`ExpireStats`|struct|pub|83-90|Number of expired raw reading samples removed from memory.||
|`ExpireStats`|impl|priv|92-100|Report whether expiry removed samples or marked any shard dirty for disk purge.|REQ-092|
|`ExpireStats.any_changed`|fn|pub|97-99|||
|`DirtyShardSnapshot`|struct|pub|104-111|Device key of the shard.||
|`days_from_civil`|fn|priv|120-130|Convert a UTC civil date `(year, month, day)` into days since Unix epoch 1970-01-01.|REQ-116|
|`month_start_epoch`|fn|priv|136-140|Compute the UTC epoch start (`YYYY-MM-01T00:00:00Z`) for a zero-based month index.||
|`build_month_buckets`|fn|priv|150-165|Build UTC calendar-month `[start, end)` bucket intervals covering `[from_epoch, to_epoch)` (REQ-116).|REQ-116|
|`cutoff`|fn|pub|176-192|Compute the retention cutoff `months` calendar months before `now`.||
|`Shard`|struct|priv|198-203|Chronologically ordered samples of the day.||
|`History`|struct|pub|209-797|Load every committed shard checkpoint of one directory.||
|`History`|impl|priv|211-797|Load every committed shard checkpoint of one directory.||
|`History.load`|fn|pub|226-279|Load every committed shard checkpoint of one directory.||
|`History.insert`|fn|pub|286-294|Insert one acquired sample into its device/day shard.||
|`History.expire`|fn|pub|305-327|Drop every sample older than the retention cutoff and mark expired shards dirty (REQ-092).|REQ-092|
|`History.latest`|fn|pub|334-339|Latest retained sample of one device.||
|`History.save`|fn|pub|355-377|Checkpoint every dirty shard, observing the stop token between two shards.|DES-114, REQ-093|
|`History.commit`|fn|pub|387-389|Final checkpoint of a run: commit every dirty shard regardless of any stop.||
|`History.snapshot_dirty_shards`|fn|pub|396-406|||
|`History.mark_snapshots_clean`|fn|pub|414-426|Mark previously checkpointed shards clean if untouched by concurrent inserts (DES-133).|DES-133|
|`History.available_range`|fn|pub|433-445|||
|`History.select_bucket_seconds`|fn|pub|459-482|||
|`History.query_consumption`|fn|pub|494-510|||
|`History.query_consumption_with_labels`|fn|pub|522-534|||
|`History.query_consumption_with_bucket`|fn|pub|551-796|||
|`write_dirty_snapshots`|fn|pub|808-837|Write detached dirty shard snapshots to disk without holding any `History` lock (DES-133).|DES-114, DES-133, REQ-092, REQ-093|
|`PrevSample`|struct|priv|841-852|Sample UTC epoch seconds.||
|`BucketAcc`|struct|priv|856-881|Carried-over imported energy (kWh) from the sample immediately preceding this bucket.||
|`BucketResult`|struct|priv|885-894|Bucket energy consumption in Watt-hours (Wh).||
|`BucketAcc`|impl|priv|896-942|Finalize energy (counter delta or power-integration fallback) and power statistics (REQ-116).||
|`BucketAcc.finalize`|fn|priv|900-941|Finalize energy (counter delta or power-integration fallback) and power statistics (REQ-116).||
|`finite_f64`|fn|priv|945-947|Convert a finite `f32` measurement to `Some(f64)`, or `None` for NaN/Inf.||
|`round2`|fn|priv|950-952|Round a float to two decimal places for compact JSON output.||
|`checkpoint_rows`|fn|priv|959-971|Stream one slice of samples to a staging sibling, fsync it, and rename it over the checkpoint.||
|`checkpoint`|fn|priv|981-993|Stream one shard to a staging sibling, fsync it, and rename it over the checkpoint.||

## `src/eastronsdmmonitor/service/http.rs` (Rust, 654L, 46 symbols)
> Imports: `std::io::{self, BufRead, BufReader, Read, Write}`, `std::net::{Shutdown, TcpListener, TcpStream}`, `std::sync::Arc`, `std::thread`, `std::time::{Duration, Instant}`, `serde_json::Value`, `crate::eastronsdmmonitor::config`, `crate::eastronsdmmonitor::service::supervisor::StopToken`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`MAX_REQUEST_HEAD_BYTES`|const|pub|40|Maximum accepted size of one request head in bytes (DES-129).||
|`MAX_REQUEST_BODY_BYTES`|const|pub|43|Maximum accepted size of one request body in bytes (REQ-114).||
|`CONNECTION_TIMEOUT`|const|pub|47|Total budget of one connection: deadline of the request read and timeout of the response write.||
|`CONNECTION_THREAD_NAME`|const|pub|50|Name of the thread serving one accepted connection.||
|`POLL_INTERVAL`|const|pub|53|Sleep between two non-blocking accept attempts while idle.||
|`MAX_ACCEPT_FAILURES`|const|pub|56|Consecutive accept failures tolerated before the server reports a failure.||
|`ALLOWED_METHODS`|const|pub|59|Default methods accepted on read-only endpoints, listed in the `Allow` header.||
|`ALLOWED_POST_METHODS`|const|pub|62|Methods accepted on POST-only endpoints, listed in the `Allow` header.||
|`CACHE_CONTROL_NO_STORE`|const|pub|65|Default `Cache-Control` value for dynamic API, HTML, and Service Worker responses (REQ-076).||
|`CACHE_CONTROL_IMMUTABLE_ASSET`|const|pub|68|Long-lived `Cache-Control` value for immutable static icon assets (REQ-076).||
|`Request`|struct|pub|72-81|Request method, for example `GET` or `POST`.||
|`Request`|impl|priv|83-146|Return the request target without its query string.||
|`Request.path`|fn|pub|87-89|||
|`Request.query`|fn|pub|94-96|||
|`Request.query_param`|fn|pub|102-107|||
|`Request.header`|fn|pub|113-118|||
|`Request.host`|fn|pub|123-125|||
|`Request.forwarded_host`|fn|pub|130-135|||
|`Request.forwarded_proto`|fn|pub|140-145|||
|`Response`|struct|pub|150-165|Status code.||
|`Response`|impl|priv|167-297|Build a `200 OK` response with `Cache-Control: no-store`.||
|`Response.ok`|fn|pub|173-183|Build a `200 OK` response with `Cache-Control: no-store`.||
|`Response.json`|fn|pub|190-195|Build a `200 OK` JSON response from one JSON value.||
|`Response.json_with_status`|fn|pub|202-204|Build a JSON response with a custom HTTP status code and reason phrase.||
|`Response.options`|fn|pub|209-219|Build a `204 No Content` response for `OPTIONS` requests.||
|`Response.not_found`|fn|pub|223-225|Build a `404 Not Found` response.||
|`Response.method_not_allowed`|fn|pub|229-231|Build a `405 Method Not Allowed` response carrying the default `Allow` header.||
|`Response.method_not_allowed_with`|fn|pub|236-241|Build a `405 Method Not Allowed` response with an explicit `Allow` header (REQ-070).||
|`Response.bad_request`|fn|pub|245-247|Build a `400 Bad Request` response.||
|`Response.bad_request_with`|fn|pub|252-258|Build a `400 Bad Request` response with an explicit diagnostic message.||
|`Response.payload_too_large`|fn|pub|262-265|Build a `413 Payload Too Large` response (REQ-070, REQ-114).||
|`Response.with_status`|fn|pub|273-277|||
|`Response.with_cache_control`|fn|pub|283-286|||
|`Response.with_header`|fn|pub|293-296|||
|`Handler`|trait|pub|302-307|Request handler of the HTTP server.||
|`handle`|fn|priv|306-311|Answer one request.||
|`ServeHooks`|struct|pub|311-320|Runtime parameters of one `serve` loop.||
|`ServeError`|enum|pub|324-329|The listener is unusable; the slot must stop and the process restart (REQ-067).||
|`BodyReadError`|enum|priv|333-338|Missing/invalid `Content-Length`, unsupported `Transfer-Encoding`, or truncated body.||
|`serve`|fn|pub|358-413|Accept connections until the stop token is set.||
|`handle_connection`|fn|priv|425-449|Serve one accepted connection on its own thread.|DES-129, REQ-070, REQ-114|
|`read_request_head`|fn|priv|460-495|Read one request head up to the blank line under one total deadline (DES-129).|DES-129|
|`read_request_body`|fn|priv|509-550|Read a bounded request body declared via `Content-Length` within `deadline` (REQ-114).|REQ-070, REQ-114|
|`parse_request`|fn|pub|561-592|Parse one request head into a `Request`.|REQ-070, REQ-114|
|`route`|fn|priv|602-608|Route one parsed request by method.||
|`write_response`|fn|priv|621-654|Write one response and close the connection.||

## `src/eastronsdmmonitor/service/lifecycle.rs` (Rust, 492L, 18 symbols)
> Imports: `std::path::{Path, PathBuf}`, `std::sync::{Arc, Mutex, RwLock}`, `std::time::Duration`, `crate::eastronsdmmonitor::config`, `crate::eastronsdmmonitor::core::VERSION`, `crate::eastronsdmmonitor::management::PROGRAM_NAME`, `crate::eastronsdmmonitor::service::pid_file::{self, PidFi...`, `crate::eastronsdmmonitor::service::syslog::{DebugSection,...`, `crate::eastronsdmmonitor::service::system_metrics::System...`, `crate::eastronsdmmonitor::version_check`, `crate::eastronsdmmonitor::service::signal_hub::{SignalEve...`, `crate::eastronsdmmonitor::service::web_app::{WebApp, HTTP...`, `crate::eastronsdmmonitor::service::web_push::WebPushManager`, `std::os::unix::process::CommandExt`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`SERVICE_SUBCOMMAND`|const|pub|52|Subcommand word selecting the service mode (REQ-054).||
|`EXIT_OK`|const|pub|55|Exit status of a clean stop (A-24).||
|`EXIT_INIT_FAILURE`|const|pub|58|Exit status of an initialization failure (A-24).||
|`EXIT_ALREADY_RUNNING`|const|pub|61|Exit status when another process holds the PID file lock (REQ-062).||
|`EXIT_HARD_RESTART`|const|pub|64|Exit status requesting the systemd restart (REQ-061).||
|`SHUTDOWN_GRACE`|const|pub|67|Grace period joining the runner threads at shutdown (REQ-056).||
|`is_service_invocation`|fn|pub|75-77|||
|`run_service`|fn|pub|84-92|Execute the service mode with the process environment.||
|`supervise`|fn|priv|102-147|||
|`exec_self_after_update`|fn|priv|157-178|||
|`supervise`|fn|priv|186-189|||
|`run_until_signal`|fn|priv|206-280|||
|`event_loop`|fn|priv|295-346|||
|`configured_http_endpoint`|fn|priv|355-365|||
|`reload_configuration`|fn|priv|380-427|||
|`load_effective_configuration`|fn|priv|437-463|||
|`runners`|fn|priv|470-477|||
|`exit_label`|fn|priv|484-492|||

## `src/eastronsdmmonitor/service/meter.rs` (Rust, 224L, 9 symbols)
> Imports: `std::io::{self, Read, Write}`, `std::net::TcpStream`, `std::time::{Duration, Instant}`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`METRICS`|const|pub|25|Ordered transaction table of the collected quantities (REQ-091).||
|`TRANSACTION_TIMEOUT`|const|pub|45|Absolute budget of one request/response transaction.||
|`crc`|fn|pub|52-65|Compute the CRC-16/MODBUS checksum of a frame.||
|`receive`|fn|priv|77-97|Accumulate a possibly fragmented reply within one absolute transaction deadline.||
|`read_metric`|fn|pub|114-142|Read one two-register quantity from one meter unit.|REQ-089, REQ-090|
|`COIL_ON`|const|pub|145|Modbus RTU coil ON payload (`0xFF00`) for function `0x05` (REQ-107).||
|`COIL_OFF`|const|pub|148|Modbus RTU coil OFF payload (`0x0000`) for function `0x05` (REQ-108).||
|`format_hex`|fn|pub|155-161|Format raw RTU frame bytes as uppercase space-separated hexadecimal octets.||
|`write_single_coil`|fn|pub|179-224|Write a single Modbus RTU coil (function `0x05`) on one RS-485 unit.|REQ-089, REQ-107, REQ-108|

## `src/eastronsdmmonitor/service/mod.rs` (Rust, 54L, 0 symbols)

## `src/eastronsdmmonitor/service/pid_file.rs` (Rust, 221L, 18 symbols)
> Imports: `std::fmt`, `std::fs::{self, File, OpenOptions}`, `std::io::{self, Read, Seek, SeekFrom, Write}`, `std::path::{Path, PathBuf}`, `std::os::unix::io::AsRawFd`, `crate::eastronsdmmonitor::version_check`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`PID_FILE_NAME`|const|pub|29|File name of the PID file.||
|`RUNTIME_DIR_VARIABLE`|const|pub|32|Environment variable holding the per-user runtime directory (REQ-064).||
|`PidFileError`|enum|pub|36-41|Another process holds the lock; carries its recorded PID when readable.||
|`PidFileError`|impl|priv|43-53|Build a filesystem failure from an I/O error and a path.||
|`PidFileError.from_io`|fn|priv|50-52|Build a filesystem failure from an I/O error and a path.||
|`fmt`|impl|priv|55-70|Render the user-facing diagnostic.||
|`fmt.fmt`|fn|priv|59-69|Render the user-facing diagnostic.||
|`PidFile`|struct|pub|77-82|Path of the guarded PID file.||
|`PidFile`|impl|priv|84-140|Acquire the exclusive PID file lock and record the current PID.||
|`PidFile.acquire`|fn|pub|95-122|Acquire the exclusive PID file lock and record the current PID.||
|`PidFile.path`|fn|pub|127-129|||
|`PidFile.recorded_pid`|fn|pub|137-139|||
|`PidFile`|impl|priv|142-149|Remove the PID file; the lock is released when the descriptor closes.||
|`PidFile.drop`|fn|priv|146-148|Remove the PID file; the lock is released when the descriptor closes.||
|`lock_exclusive`|fn|priv|161-177|||
|`lock_exclusive`|fn|priv|186-189|||
|`read_pid`|fn|priv|196-201|Read the PID recorded in a PID file.||
|`default_pid_file_path`|fn|pub|211-221|||

## `src/eastronsdmmonitor/service/pushover.rs` (Rust, 246L, 23 symbols)
> Imports: `std::fmt::Debug`, `std::time::Duration`, `serde_json::Value`, `crate::eastronsdmmonitor::core::VERSION`, `crate::eastronsdmmonitor::management::PROGRAM_NAME`, `crate::eastronsdmmonitor::version_check`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`PUSHOVER_ENDPOINT`|const|pub|26|Production Pushover Messages HTTPS API endpoint (REQ-104).||
|`PUSHOVER_TIMEOUT`|const|pub|29|Global HTTP timeout bounding every Pushover request (REQ-105).||
|`EMERGENCY_RETRY_SECONDS`|const|pub|32|Retry interval in seconds included for emergency priority (`2`) notifications (REQ-105).||
|`EMERGENCY_EXPIRE_SECONDS`|const|pub|35|Expiration window in seconds included for emergency priority (`2`) notifications (REQ-105).||
|`PushoverMessage`|struct|pub|39-50|Pushover application API token.||
|`build_form_fields`|fn|pub|61-74|||
|`PushoverSender`|trait|pub|81-86|Side-effect boundary delivering one Pushover notification.||
|`send`|fn|priv|85-90|Deliver one Pushover notification.||
|`HttpPushoverSender`|struct|pub|90-97|Target API URL (production `PUSHOVER_ENDPOINT` or test loopback URL).||
|`HttpPushoverSender`|impl|priv|99-134|Build the production Pushover sender targeting `PUSHOVER_ENDPOINT`.||
|`HttpPushoverSender.new`|fn|pub|103-105|||
|`HttpPushoverSender.with_endpoint`|fn|pub|113-119|||
|`HttpPushoverSender.endpoint`|fn|pub|124-126|||
|`HttpPushoverSender.timeout`|fn|pub|131-133|||
|`HttpPushoverSender`|impl|priv|136-142|Build the default production Pushover sender.||
|`HttpPushoverSender.default`|fn|priv|139-141|Build the default production Pushover sender.||
|`HttpPushoverSender`|impl|priv|144-177|Submit one notification via HTTP POST form encoding.||
|`HttpPushoverSender.send`|fn|priv|151-176|Submit one notification via HTTP POST form encoding.|REQ-104, REQ-105|
|`PushoverCredentials`|struct|pub|185-192|Pushover application API token (empty disables Pushover).||
|`PushoverCredentials`|impl|priv|194-224|Decode the `alerting` Pushover credentials from the effective configuration.||
|`PushoverCredentials.from_schema`|fn|pub|199-216|Decode the `alerting` Pushover credentials from the effective configuration.|REQ-103, REQ-153|
|`PushoverCredentials.configured`|fn|pub|221-223|||
|`format_test_notification`|fn|pub|233-246|Build the Pushover test notification dispatched by `POST /api/push/test` (REQ-153).|REQ-153|

## `src/eastronsdmmonitor/service/rest_api.rs` (Rust, 470L, 0 symbols)

## `src/eastronsdmmonitor/service/signal_hub.rs` (Rust, 245L, 16 symbols)
> Imports: `std::io`, `std::sync::atomic::{AtomicI32, Ordering}`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`SignalEvent`|enum|pub|25-34|`SIGTERM` or `SIGINT`: soft stop of every runner thread (REQ-056, REQ-057).||
|`WRITE_END`|const|priv|39|Write end of the self-pipe shared with the signal handlers.||
|`LIFECYCLE_SIGNALS`|const|priv|42|Lifecycle signals forwarded to the main thread.||
|`forward_signal`|fn|priv|55-65|Forward one lifecycle signal into the self-pipe.||
|`SignalHub`|struct|pub|71-76|Read end of the self-pipe consumed by the main thread.||
|`SignalHub`|impl|priv|78-209|Create the self-pipe and install the lifecycle signal handlers.||
|`SignalHub.install`|fn|pub|88-108|Create the self-pipe and install the lifecycle signal handlers.||
|`SignalHub.configure`|fn|priv|115-140|Apply `FD_CLOEXEC` and register every lifecycle handler.||
|`SignalHub.restore_defaults`|fn|priv|144-151|Restore the default disposition of every lifecycle signal.||
|`SignalHub.block_lifecycle_signals`|fn|pub|159-161|Block the lifecycle signal set on the calling thread.||
|`SignalHub.unblock_lifecycle_signals`|fn|pub|169-171|Unblock the lifecycle signal set on the calling thread.||
|`SignalHub.wait`|fn|pub|178-195|Block until the next lifecycle event arrives.||
|`SignalHub.map`|fn|priv|201-208|Map one forwarded signal number to its lifecycle event.||
|`SignalHub`|impl|priv|211-223|Restore the default dispositions and close the self-pipe.||
|`SignalHub.drop`|fn|priv|213-222|Restore the default dispositions and close the self-pipe.||
|`change_mask`|fn|priv|231-245|Apply one `pthread_sigmask` operation with the lifecycle signal set.||

## `src/eastronsdmmonitor/service/supervisor.rs` (Rust, 889L, 1 symbols)
> Imports: `std::fmt`, `std::path::PathBuf`, `std::sync::atomic::{AtomicBool, AtomicU64, Ordering}`, `std::sync::mpsc::{self, Receiver}`, `std::sync::{Arc, Mutex, RwLock}`, `std::thread::{self, JoinHandle}`, `std::time::{Duration, Instant}`, `serde_json::Value`, `crate::eastronsdmmonitor::service::alerting::AlertPhase`, `crate::eastronsdmmonitor::service::bus::ModbusBus`, `crate::eastronsdmmonitor::service::history::History`, `crate::eastronsdmmonitor::service::pushover::{HttpPushove...`, `crate::eastronsdmmonitor::service::syslog::SyslogLogger`, `crate::eastronsdmmonitor::service::system_metrics::System...`, `crate::eastronsdmmonitor::service::web_push::WebPushManager`, `crate::eastronsdmmonitor::version_check`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`SlotId`|enum|pub|46-55|||

## `src/eastronsdmmonitor/service/syslog.rs` (Rust, 322L, 26 symbols)
> Imports: `std::ffi::CString`, `std::io::{self, Write}`, `std::sync::atomic::{AtomicU32, Ordering}`, `serde_json::Value`, `crate::eastronsdmmonitor::config`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`LogLevel`|enum|pub|34-45|Unrecoverable condition of one component (REQ-065, REQ-066).||
|`LogLevel`|impl|priv|47-74|Render the uppercase label used by the stderr echo.||
|`LogLevel.fn`|const|pub|51|||
|`LogLevel.fn`|const|priv|64|||
|`DebugSection`|enum|pub|80-101|Process startup, signal handling, reloads, and shutdown.||
|`DebugSection`|impl|priv|103-128|Single-bit mask identifying this section.||
|`DebugSection.fn`|const|pub|107|||
|`DebugSection.fn`|const|pub|114|||
|`DEBUG_MASK_ALL`|const|pub|131|Bitmask enabling every `DebugSection` variant.||
|`SyslogLogger`|struct|pub|138-146|Owned C string passed to `openlog(3)`; dropped strictly after `closelog(3)` (REQ-113).||
|`SyslogLogger`|impl|priv|148-291|Open the process-wide syslog connection with an identity.||
|`SyslogLogger.open`|fn|pub|159-177|Open the process-wide syslog connection with an identity.|DES-117, REQ-113|
|`SyslogLogger.debug_mask_from_config`|fn|pub|187-202|||
|`SyslogLogger.set_debug_mask`|fn|pub|208-210|Update the active debug section bitmask atomically.||
|`SyslogLogger.debug_mask`|fn|pub|215-217|||
|`SyslogLogger.debug_enabled`|fn|pub|224-226|||
|`SyslogLogger.debug`|fn|pub|235-242|Emit one `LOG_DEBUG` diagnostic record only when `section` is enabled.|DES-128, REQ-112|
|`SyslogLogger.log`|fn|pub|251-266|Submit one message to syslog and, when enabled, to stderr.||
|`SyslogLogger.error`|fn|pub|270-272|Log one message at `LogLevel::Error`.||
|`SyslogLogger.warning`|fn|pub|276-278|Log one message at `LogLevel::Warning`.||
|`SyslogLogger.notice`|fn|pub|282-284|Log one message at `LogLevel::Notice`.||
|`SyslogLogger.info`|fn|pub|288-290|Log one message at `LogLevel::Info`.||
|`SyslogLogger`|impl|priv|293-304|Close the process-wide syslog connection before freeing `_identity`.||
|`SyslogLogger.drop`|fn|priv|297-303|Close the process-wide syslog connection before freeing `_identity`.||
|`stderr_is_terminal`|fn|priv|310-314|||
|`stderr_is_terminal`|fn|priv|320-322|||

## `src/eastronsdmmonitor/service/system_metrics.rs` (Rust, 268L, 22 symbols)
> Imports: `std::fs`, `crate::eastronsdmmonitor::version_check`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`PROC_STAT`|const|pub|19|Kernel file holding the aggregate CPU time counters.||
|`PROC_LOADAVG`|const|pub|22|Kernel file holding the load averages.||
|`PROC_MEMINFO`|const|pub|25|Kernel file holding the memory counters in kibibytes.||
|`KIBIBYTE`|const|priv|28|Kibibyte to byte conversion factor of `/proc/meminfo` values.||
|`CpuMetrics`|struct|pub|32-39|CPU usage percentage between the two latest samples (`0.0` before the second sample).||
|`MemoryMetrics`|struct|pub|43-50|`MemTotal` in bytes.||
|`SystemMetrics`|struct|pub|54-61|CPU usage, count, and load averages.||
|`SystemSampler`|struct|pub|68-75|CPU time counters of the previous successful sample.||
|`SystemSampler`|impl|priv|77-152|Build a sampler holding the first sample.||
|`SystemSampler.new`|fn|pub|83-103|Build a sampler holding the first sample.||
|`SystemSampler.refresh`|fn|pub|110-130|Read the kernel files and publish the new sample.||
|`SystemSampler.metrics`|fn|pub|135-137|||
|`SystemSampler.last_error`|fn|pub|142-144|||
|`SystemSampler.record_failure`|fn|pub|149-151|Record a failed refresh without altering the published metrics.||
|`SystemSampler`|impl|priv|154-160|Build the default sampler.||
|`SystemSampler.default`|fn|priv|157-159|Build the default sampler.||
|`cpu_usage_percent`|fn|priv|170-185|||
|`read_cpu_times`|fn|priv|191-208|Read the aggregate CPU time counters.||
|`read_load_average`|fn|priv|214-226|Read the one, five, and fifteen minute load averages.||
|`read_memory`|fn|priv|233-243|Read the memory counters.||
|`memory_field`|fn|priv|251-258|Extract one kibibyte counter of `/proc/meminfo`.||
|`cpu_count`|fn|priv|264-268|||

## `src/eastronsdmmonitor/service/web/app.js` (JavaScript, 3548L, 117 symbols)
> Reverse-proxy-ready, multi-device PWA status application for Eastron SDM Monitor.
> Satisfies: DES-119, REQ-069, REQ-077, REQ-096, REQ-097, REQ-110, REQ-120, REQ-121, REQ-122, REQ-123, REQ-124, REQ-125, REQ-126, REQ-127, REQ-128, REQ-129, REQ-132, REQ-133, REQ-144, REQ-145, REQ-146, REQ-147, REQ-148, REQ-149, REQ-150, REQ-151, REQ-152, REQ-154

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`STATUS_URL`|const|priv|26|||
|`HISTORY_URL`|const|priv|27|||
|`PUSH_VAPID_URL`|const|pub|28|||
|`PUSH_SUBSCRIBE_URL`|const|priv|29|||
|`PUSH_UNSUBSCRIBE_URL`|const|priv|30|||
|`PUSH_TEST_URL`|const|priv|31|||
|`SW_URL`|const|priv|32|||
|`POLL_INTERVAL_MS`|const|priv|34|||
|`CLOCK_INTERVAL_MS`|const|priv|35|||
|`HISTORY_REFRESH_MS`|const|priv|36|||
|`MIN_ZOOM_SPAN_SECONDS`|const|priv|37|||
|`MAX_ZOOM_SPAN_SECONDS`|const|priv|38|||
|`ENERGY_MIN_PRESET_SECONDS`|const|priv|39|||
|`ENERGY_MINUTE_MAX_SPAN_SECONDS`|const|priv|40|||
|`ENERGY_HOUR_MAX_SPAN_SECONDS`|const|priv|41|||
|`ENERGY_DAY_MAX_SPAN_SECONDS`|const|priv|42|||
|`DEFAULT_THRESHOLD_WATTS`|const|priv|43|||
|`WARNING_MARGIN_RATIO`|const|priv|44|||
|`GAUGE_START_DEG`|const|priv|45|||
|`GAUGE_END_DEG`|const|priv|46|||
|`GAUGE_SPAN_DEG`|const|priv|47|||
|`SVG_NS`|const|priv|48|||
|`IOS_DISMISS_STORAGE_KEY`|const|priv|49|||
|`THEME_FALLBACK_STORAGE_KEY`|const|priv|50|||
|`THEME_SETTING_STORAGE_KEY`|const|priv|58|`localStorage` key holding the header theme slider selection (REQ-150).|REQ-150|
|`THEME_SETTING_ORDER`|const|priv|59|||
|`THEME_SLIDER_DRAG_THRESHOLD_PX`|const|priv|60|||
|`THEME_PALETTES`|const|priv|67|Theme-aware color palettes for PWA metadata, analog gauge SVGs, and stacked history charts (REQ-128).|REQ-128|
|`getThemePalette`|fn|priv|276-279|Return the SVG and metadata palette matching the requested theme (REQ-128).|REQ-128|
|`getSeriesColor`|fn|priv|291-295|Return the theme-synchronized series color for a zero-based meter index (REQ-128, REQ-133, REQ-145).|REQ-128, REQ-133, REQ-145|
|`detectThemePreference`|fn|priv|308-354|Detect browser `prefers-color-scheme` or resolve the conditional dark-theme fallback (REQ-128, REQ-129).|REQ-128, REQ-129|
|`queryMedia`|fn|priv|317-328|||
|`normalizeThemeSetting`|fn|priv|364-366|Normalize a theme slider selection to `auto`, `light`, or `dark` (REQ-146, REQ-150).|REQ-146, REQ-150|
|`resolveThemeStorage`|fn|priv|378-387|Resolve the Web Storage object backing the theme slider persistence (REQ-150).|REQ-150|
|`readThemeSetting`|fn|priv|398-408|Read the persisted theme slider selection from `localStorage` on a best-effort basis (REQ-150).|REQ-150|
|`persistThemeSetting`|fn|priv|420-431|Persist a theme slider selection in `localStorage` on a best-effort basis (REQ-150).|REQ-150|
|`resolveThemePreference`|fn|priv|445-464|Resolve the effective theme state from a theme slider selection (REQ-146, REQ-147, REQ-148, REQ-149).|REQ-146, REQ-147, REQ-148, REQ-149|
|`themeSettingButtons`|fn|priv|474-480|List the header theme slider buttons with their selection values (REQ-146).|REQ-146|
|`themeSettingForPointerX`|fn|priv|492-510|Map a horizontal pointer coordinate inside `#theme-mode-switch` to its segment value (REQ-146, REQ-148).|REQ-146, REQ-148|
|`nextThemeSettingForKey`|fn|priv|522-537|Resolve the next theme slider selection for a keyboard navigation key (REQ-146, REQ-148).|REQ-146, REQ-148|
|`syncThemeSettingUI`|fn|priv|547-556|Highlight the theme slider button matching a selection (REQ-146).|REQ-146|
|`applyTheme`|fn|priv|573-617|Apply the active theme to root attributes, PWA metadata, theme slider, fallback toggle visibility, and SVG views (REQ-128, REQ-129, REQ-1...|REQ-128, REQ-129, REQ-146, REQ-147, REQ-148, REQ-149|
|`setThemeSetting`|fn|priv|630-636|Select a theme slider option: persist it, resolve the effective theme, and apply it (REQ-146, REQ-147, REQ-148, REQ-150).|REQ-146, REQ-147, REQ-148, REQ-150|
|`initTheme`|fn|priv|649-682|Initialize the theme slider from storage with automatic detection, reactive media listeners, or conditional dark-theme fallback (REQ-128,...|REQ-128, REQ-129, REQ-146, REQ-147, REQ-148, REQ-150|
|`handleChange`|fn|priv|654-662|||
|`bindMediaListener`|fn|priv|663-677|||
|`detectDeviceProfile`|fn|priv|690-766|Classify client device type, OS (including iPadOS), PWA standalone mode, orientation, and input mode (REQ-121).|REQ-121|
|`safeQueryMatches`|fn|priv|701-711|||
|`syncIosInstallGuidance`|fn|priv|776-784|Synchronize inline iOS Home-Screen install guidance controls inside `#push-controls` (REQ-110, REQ-122).|REQ-110, REQ-122|
|`isCompactHistoryProfile`|fn|priv|794-797|Determine whether a client profile requires compact mobile portrait History chart geometry (REQ-121, REQ-125).|REQ-121, REQ-125|
|`applyDeviceProfile`|fn|priv|804-830|Apply the detected device profile to `document.documentElement`, header badge, iOS install guides, and compact chart layout (REQ-121, REQ...|REQ-121, REQ-122, REQ-125|
|`computeGaugeMaxScale`|fn|priv|837-851|Round a power ceiling up to a clean pressure-gauge full-scale step (`>= 1.35 * threshold`) (REQ-124).||
|`computeGaugeModel`|fn|priv|861-936|Compute the complete geometric and semantic model of the 270-degree analog pressure gauge (REQ-124).|REQ-124|
|`valueToAngle`|fn|priv|873-876|||
|`polarToCartesian`|fn|priv|946-952|Convert polar coordinates (0 deg = 12 o'clock, clockwise positive) to SVG Cartesian coordinates.||
|`describeArc`|fn|priv|963-968|Build an SVG arc path string between two angles in degrees.||
|`createSvgEl`|fn|priv|977-991|Create an SVG element safely with attributes in both real browsers and DOM stubs.||
|`formatPower`|fn|priv|998-1007|Format power in Watts or Kilowatts cleanly.||
|`formatEnergy`|fn|priv|1014-1023|Format energy in Watt-hours or Kilowatt-hours cleanly.||
|`renderPowerGauge`|fn|priv|1032-1274|Render the precision SVG 270-degree analog pressure-gauge power dial (REQ-124).|REQ-124|
|`computeZoomWindow`|fn|priv|1286-1296|Compute a zoomed `[from, to]` epoch window anchored at `anchorRatio` (REQ-127).|REQ-127|
|`resolveEnergyBucket`|fn|priv|1307-1319|Resolve the fixed Energy (Wh) bucket parameter for a history window span (REQ-126, REQ-144).|REQ-126, REQ-144|
|`formatAxisTime`|fn|priv|1328-1341|Format an epoch timestamp for X-axis labels adapted to the window span and bucket unit.||
|`pad`|fn|priv|1330-1333|||
|`deviceDisplayName`|fn|priv|1351-1357|Resolve the display name for a meter device, preferring its configured label over raw ID (REQ-096, REQ-132).|REQ-096, REQ-132|
|`computeChartModel`|fn|priv|1371-1620|Compute the stacked bar chart geometry and Y-axis scaling for Energy or Power (REQ-115, REQ-125, REQ-126, REQ-132, REQ-133).|REQ-115, REQ-121, REQ-125, REQ-126, REQ-132, REQ-133|
|`mapValueToHeight`|fn|priv|1494-1502|||
|`formatBucketDuration`|fn|priv|1628-1642|Format a bucket duration into a concise label.||
|`epochToLocalInput`|fn|priv|1649-1653|Format an epoch timestamp into an HTML `datetime-local` input string (`YYYY-MM-DDTHH:MM`).||
|`pad`|fn|priv|1651-1660|||
|`renderHistoryDetail`|fn|priv|1660-1694|Render the detail inspector line for a selected or hovered chart bucket (REQ-127).||
|`renderHistoryTotals`|fn|priv|1704-1745|Render the visible-window energy totals box with color-matched per-sensor breakdown and combined sum (REQ-128, REQ-133).|REQ-128, REQ-133|
|`renderHistoryLegend`|fn|priv|1752-1791|Render the interactive clickable per-meter legend below the chart with latest readings (REQ-126, REQ-132).|REQ-126, REQ-132|
|`renderHistoryChart`|fn|priv|1798-2063|Render the stacked vertical bar chart SVG with brush drag zoom, wheel zoom, and bar inspection (REQ-125, REQ-126, REQ-127).|REQ-125, REQ-126, REQ-127|
|`clientToSvgX`|fn|priv|1971-1980|||
|`clampPlotX`|fn|priv|1981-1988|||
|`beginDrag`|fn|priv|1983-1988|||
|`moveDrag`|fn|priv|1989-1998|||
|`endDrag`|fn|priv|1999-2016|||
|`activeHistorySpanSeconds`|fn|priv|2069-2077|Compute the active history window span in seconds from `appState.history`.||
|`syncHistoryControls`|fn|priv|2083-2117|Sync history control inputs, preset visibility, bucket lock, and active states with `appState.history` (REQ-125, REQ-126, REQ-144).|REQ-125, REQ-126, REQ-144|
|`setHistoryWindow`|fn|priv|2125-2135|Update the active history window and fetch higher-resolution buckets from `./api/history` (REQ-125, REQ-127).||
|`fetchHistory`|fn|priv|2142-2185|Fetch bucketed historical consumption from `./api/history` with same-origin credentials (REQ-115, REQ-125, REQ-144).|REQ-115, REQ-125, REQ-144|
|`showAuthBanner`|fn|priv|2192-2200|Display the reverse-proxy re-authentication prompt on HTTP 401/403 (REQ-120).|REQ-120|
|`hideAuthBanner`|fn|priv|2205-2209|Hide the reverse-proxy re-authentication banner once authenticated polls succeed.||
|`urlBase64ToUint8Array`|fn|priv|2216-2225|Convert a base64url VAPID public key string into a `Uint8Array` for `pushManager.subscribe`.||
|`updatePushUi`|fn|priv|2233-2270|Update the Web Push control buttons, inline iOS install guidance, and status summary text (REQ-110, REQ-122, REQ-123).|REQ-110, REQ-122, REQ-123|
|`prefetchVapidPublicKey`|fn|priv|2282-2308|Prefetch and cache the server VAPID public key from `./api/push/vapid-public-key` (REQ-117, REQ-120, REQ-123).|REQ-117, REQ-120, REQ-123|
|`initServiceWorkerAndPush`|fn|priv|2320-2375|Register the relative-scope Service Worker with `updateViaCache: "none"`, check updates, guard controller reloads, inspect existing subsc...|REQ-117, REQ-120, REQ-123|
|`toggleWebPushSubscription`|fn|priv|2386-2476|Subscribe or unsubscribe this browser/iOS PWA from background Web Push alerts (REQ-117, REQ-120, REQ-123).|REQ-117, REQ-120, REQ-123|
|`testNotificationFeedback`|fn|priv|2488-2517|Build the status feedback of one test notification dispatch report (REQ-154).|REQ-154|
|`sendTestNotification`|fn|priv|2528-2548|Trigger the server-side test notification broadcast to every subscriber and to the Pushover account via `POST ./api/push/test` (REQ-117, ...|REQ-117, REQ-120, REQ-152, REQ-154|
|`maybeNotifyForeground`|fn|priv|2554-2575|Emit a deduplicated foreground browser notification on alert edge transitions when no push subscription is active.||
|`setConnection`|fn|priv|2582-2588|Update the top-level connection status badge.||
|`formatBytes`|fn|priv|2595-2604|Format a byte count into binary units.||
|`formatUptime`|fn|priv|2611-2618|Format an elapsed second count as H:MM:SS.||
|`pad`|fn|priv|2616-2624|||
|`renderApplication`|fn|priv|2624-2648|Render the application metadata and redacted effective configuration.||
|`renderMeters`|fn|priv|2660-2734|Render only cached measurements; null is unavailable and zero is a reading (REQ-096, REQ-097).|REQ-096, REQ-097, REQ-132|
|`renderGaugeMeters`|fn|priv|2745-2827|Render compact per-sensor live detail tiles beneath the Dashboard gauge KPI boxes with History color parity (REQ-128, REQ-145).|REQ-128, REQ-145|
|`alertStateLabel`|fn|priv|2834-2845|Map one alerting FSM state token to a human-readable badge label.||
|`renderAlerting`|fn|priv|2852-2959|Render configured alerting settings, live state, hysteresis progress, Pushover, RS-485 physical alarm, and redacted Web Push status (REQ-...|REQ-110|
|`renderThreads`|fn|priv|2965-2993|Render the service thread registry table.||
|`renderSystem`|fn|priv|2999-3018|Render CPU, load average, and memory utilization gauges.||
|`renderClock`|fn|priv|3024-3037|Render the local and UTC clock header.||
|`pad`|fn|priv|3029-3044|||
|`fetchStatus`|fn|priv|3044-3059|Fetch the cached status JSON document from `./api/status` with same-origin credentials (REQ-069, REQ-077, REQ-120).|REQ-069, REQ-077, REQ-120|
|`resolveLivePowerWatts`|fn|priv|3066-3080|Extract live combined active power in Watts from status payload.||
|`poll`|fn|priv|3086-3130|Execute one status poll cycle and refresh all dashboard panels (REQ-077).|REQ-077|
|`setActiveTab`|fn|priv|3136-3147|Switch active mobile bottom tab (`dashboard`, `history`, `meters`, `system`).||
|`bindControls`|fn|priv|3152-3494|Wire all interactive UI event listeners cleanly (idempotent on startup).||
|`on`|fn|priv|3153-3157|||
|`focusThemeButton`|fn|priv|3167-3174|||
|`handleThemeKeydown`|fn|priv|3176-3192|||
|`readSwitchRect`|fn|priv|3211-3227|||
|`resetThemeDrag`|fn|priv|3213-3227|||
|`refreshProfile`|fn|priv|3488-3491|||

## `src/eastronsdmmonitor/service/web/sw.js` (JavaScript, 311L, 6 symbols)
> Progressive Web App Service Worker for Eastron SDM Monitor (REQ-123).
> Satisfies: DES-119, REQ-069, REQ-123

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`CACHE_NAME`|const|priv|15|||
|`SHELL_ASSETS`|const|priv|16|||
|`isImmutableIconAsset`|fn|priv|37-43|Identify immutable icon assets eligible for cache-first routing (REQ-076, REQ-123).|REQ-076, REQ-123|
|`cacheIfOk`|fn|priv|55-64|Persist a successful response clone into the active shell cache best-effort (REQ-123).|REQ-123|
|`precacheShellAssets`|fn|priv|75-83|Precache app-shell assets using fresh network fetches (`cache: "no-cache"`) (REQ-123).|REQ-123|
|`syncAppBadge`|fn|priv|181-194|Update the OS home-screen app badge when supported (iOS 16.4+ PWA, Chromium).||

## `src/eastronsdmmonitor/service/web_app.rs` (Rust, 265L, 0 symbols)

## `src/eastronsdmmonitor/service/web_push.rs` (Rust, 1360L, 65 symbols)
> Imports: `std::fmt`, `std::fs::{self, OpenOptions}`, `std::io::{Read, Write}`, `std::net::IpAddr`, `std::os::unix::fs::OpenOptionsExt`, `std::path::{Path, PathBuf}`, `std::sync::{Arc, Mutex}`, `std::time::Duration`, `base64::engine::general_purpose::{STANDARD, URL_SAFE, URL...`, `base64::Engine`, `ring::aead::{self, Aad, LessSafeKey, Nonce, UnboundKey}`, `ring::agreement::{self, EphemeralPrivateKey, UnparsedPubl...`, `ring::hkdf`, `ring::rand::{SecureRandom, SystemRandom}`, `ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA25...`, `serde_json::{json, Value}`, `crate::eastronsdmmonitor::config`, `crate::eastronsdmmonitor::core::VERSION`, `crate::eastronsdmmonitor::management::PROGRAM_NAME`, `crate::eastronsdmmonitor::service::alerting::AlertTransition`, `crate::eastronsdmmonitor::service::syslog::{DebugSection,...`, `crate::eastronsdmmonitor::version_check`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`WEBPUSH_FILE_NAME`|const|pub|45|File name of the persisted Web Push VAPID key and subscription store (DES-132).||
|`WEBPUSH_TIMEOUT`|const|pub|48|Global HTTP timeout bounding every Web Push delivery request.||
|`DEFAULT_VAPID_SUBJECT`|const|pub|51|Default VAPID `sub` claim used when no reverse-proxy host has been observed.||
|`WEBPUSH_TTL_SECONDS`|const|pub|54|Default push message TTL in seconds (`24` hours).||
|`VAPID_EXPIRY_SECONDS`|const|priv|57|VAPID JWT validity window in seconds (`12` hours, within RFC 8292 24h cap).||
|`MAX_ENDPOINT_LEN`|const|priv|60|Maximum accepted subscription endpoint URL length in bytes.||
|`MAX_VAPID_KEY_FILE_BYTES`|const|priv|63|Maximum accepted size of a P-256 PKCS#8 private key file.||
|`MAX_SUBSCRIPTIONS`|const|priv|66|Maximum stored subscriptions retained simultaneously.||
|`P256_UNCOMPRESSED_LEN`|const|priv|69|Expected length in bytes of an uncompressed NIST P-256 public key (`0x04 \|\| X \|\| Y`).||
|`AUTH_SECRET_LEN`|const|priv|72|Expected length in bytes of an RFC 8291 client authentication secret.||
|`AES128GCM_MIN_RECORD_SIZE`|const|priv|75|Default `aes128gcm` record size parameter (`rs`) written into the RFC 8188 header.||
|`FixedHkdfLen`|struct|priv|78-85|HKDF output-length adapter implementing `ring::hkdf::KeyType`.||
|`hkdf`|impl|priv|80-85|Requested output length in bytes.||
|`hkdf.len`|fn|priv|82-84|Requested output length in bytes.||
|`PushSubscription`|struct|pub|89-100|Push service HTTPS endpoint URL.||
|`WebPushPayload`|struct|pub|104-117|Notification title displayed by the OS.||
|`WebPushPayload`|impl|priv|119-135|Serialize the payload into compact UTF-8 JSON bytes for RFC 8291 encryption.||
|`WebPushPayload.to_json_string`|fn|pub|123-134|||
|`WebPushHttpRequest`|struct|pub|139-150|Destination push service endpoint URL.||
|`WebPushSendOutcome`|enum|pub|154-161|Push service accepted the message (`HTTP 2xx`).||
|`WebPushSender`|trait|pub|166-171|Side-effect boundary delivering one encrypted Web Push request.||
|`send`|fn|priv|170-175|Deliver one encrypted Web Push request.||
|`HttpWebPushSender`|struct|pub|175-180|Global request timeout.||
|`HttpWebPushSender`|impl|priv|182-192|Build the production Web Push HTTPS sender with `WEBPUSH_TIMEOUT`.||
|`HttpWebPushSender.new`|fn|pub|186-191|||
|`HttpWebPushSender`|impl|priv|194-199|Build the default production Web Push sender.||
|`HttpWebPushSender.default`|fn|priv|196-198|Build the default production Web Push sender.||
|`HttpWebPushSender`|impl|priv|201-240|Submit one RFC 8291 `aes128gcm` message with RFC 8292 VAPID authorization.||
|`HttpWebPushSender.send`|fn|priv|208-239|Submit one RFC 8291 `aes128gcm` message with RFC 8292 VAPID authorization.|DES-131, REQ-118, REQ-119|
|`WebPushDispatchReport`|struct|pub|244-255|Number of subscriptions that accepted the push.||
|`WebPushState`|struct|priv|258-277|Persisted and runtime state guarded inside `WebPushManager`.||
|`WebPushManager`|struct|pub|280-287|Thread-safe Web Push key, subscription, and delivery coordinator (DES-131, DES-132).||
|`fmt`|impl|priv|289-301|Format a redacted debug representation without exposing VAPID private keys or subscriptions (REQ-119).||
|`fmt.fmt`|fn|priv|291-300|Format a redacted debug representation without exposing VAPID private keys or subscriptions (REQ-119).||
|`WebPushManager`|impl|priv|303-798|Resolve the canonical Web Push persistence path under a home directory (DES-132).||
|`WebPushManager.default_store_path`|fn|pub|308-312|||
|`WebPushManager.default_for_home`|fn|pub|321-328|||
|`WebPushManager.new`|fn|pub|340-347|||
|`WebPushManager.from_config`|fn|pub|355-371|Build the production manager from the validated Web Push configuration.|DES-132, REQ-119|
|`WebPushManager.initialize`|fn|priv|375-431|Load the active identity and commit any configured key replacement before serving clients.|DES-131, DES-132, REQ-119|
|`WebPushManager.public_key_b64`|fn|pub|436-441|||
|`WebPushManager.subscription_count`|fn|pub|446-451|||
|`WebPushManager.subscribe`|fn|pub|465-499|Validate and persist one browser Web Push subscription (REQ-117, DES-132).|DES-132, REQ-117|
|`WebPushManager.unsubscribe`|fn|pub|508-528|Remove an existing push subscription matching `endpoint` (REQ-117).|DES-132, REQ-117|
|`WebPushManager.send_alert`|fn|pub|538-568|Dispatch a Web Push notification for a confirmed alert transition (REQ-118).|REQ-118, REQ-119|
|`WebPushManager.send_update_notification`|fn|pub|583-623|Dispatch a post-restart auto-update Web Push notification to all active subscribers (PRJ-015, REQ-143).|PRJ-015, REQ-119, REQ-143|
|`WebPushManager.send_test`|fn|pub|631-655|Broadcast the test Web Push notification to every active subscriber (REQ-117, REQ-152).|REQ-117, REQ-118, REQ-152|
|`WebPushManager.dispatch_payload`|fn|pub|665-771|Encrypt and dispatch `payload` to every subscription, pruning `404`/`410` entries (REQ-118, REQ-152).|DES-131, REQ-118, REQ-119, REQ-152|
|`WebPushManager.status_json`|fn|pub|780-797|||
|`format_alert_payload`|fn|pub|805-840|||
|`format_update_payload`|fn|pub|853-870|||
|`generate_vapid_keypair`|fn|pub|876-881|Generate a fresh NIST P-256 VAPID keypair in safe Rust (DES-131).|DES-131|
|`load_vapid_key_file`|fn|priv|885-897|Read and validate a configured, unencrypted P-256 PKCS#8 DER file.|DES-132, REQ-119|
|`vapid_keypair_from_der`|fn|priv|901-912|Encode a P-256 PKCS#8 private key and its verified public key for persistence.|DES-131, DES-132|
|`sign_vapid_jwt`|fn|pub|924-948|Sign an RFC 8292 VAPID ES256 JWT token for one push endpoint audience (DES-131).|DES-131|
|`encrypt_aes128gcm`|fn|pub|964-1038|Encrypt a UTF-8 Web Push payload according to RFC 8291 (`aes128gcm`) and RFC 8188 (DES-131).|DES-131|
|`build_http_request`|fn|priv|1050-1073|Build a ready-to-send encrypted `WebPushHttpRequest` for one subscription.||
|`validate_subscription`|fn|pub|1084-1139|Validate and normalize a client subscription submission (REQ-117).|REQ-117|
|`extract_origin`|fn|pub|1145-1154|Extract the `scheme://authority` origin of a push endpoint for the VAPID `aud` claim.||
|`derive_vapid_subject`|fn|pub|1160-1170|||
|`extract_host_from_authority`|fn|priv|1176-1191|Extract the bare host (without optional `:port` or IPv6 brackets) from an authority string.||
|`is_private_or_loopback_host`|fn|priv|1196-1226|Report whether `host` targets loopback, link-local, or private network space.||
|`decode_base64_any`|fn|priv|1232-1237|Decode base64url (padded or unpadded) or standard base64 bytes.||
|`load_store`|fn|priv|1244-1307|Load persisted VAPID keys and subscriptions from `path`.||
|`save_store`|fn|priv|1318-1360|Atomically persist VAPID keys and subscriptions with `0600` permissions (DES-132).|DES-132|

## `src/eastronsdmmonitor/version_check.rs` (Rust, 787L, 57 symbols)
> Imports: `std::fmt`, `std::fs`, `std::io::{self, Write}`, `std::path::{Path, PathBuf}`, `std::time::{Duration, SystemTime, UNIX_EPOCH}`, `serde_json::{Map, Value}`, `super::colors`, `super::management::PROGRAM_NAME`

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`CRATES_IO_ENDPOINT`|const|pub|33|crates.io JSON API endpoint returning the latest published version metadata of the crate (REQ-009, REQ-028).||
|`GITHUB_RELEASES_ENDPOINT`|const|pub|37|GitHub API endpoint returning the latest release metadata; source of the report `Latest @ GitHub` row (REQ-029).||
|`HTTP_TIMEOUT_SECONDS`|const|pub|41|HTTP(S) request timeout in seconds, hardcoded (CTN-006).||
|`IDLE_DELAY_SUCCESS_SECONDS`|const|pub|44|Idle-delay in seconds after every successful check (CTN-007, A-04).||
|`IDLE_DELAY_FAILURE_SECONDS`|const|pub|47|Idle-delay in seconds after any failed check (CTN-007, A-05).||
|`CACHE_RELATIVE_PATH`|const|pub|52|Cache file location relative to `$HOME` (DES-007).||
|`CACHE_FIELD_LAST_CHECK_EPOCH`|const|pub|55|Cache JSON field holding the epoch seconds of the last check attempt (REQ-010, A-03).||
|`CACHE_FIELD_LAST_CHECK_HUMAN`|const|pub|58|Cache JSON field holding the human-readable UTC time of the last check attempt (REQ-010, A-03).||
|`CACHE_FIELD_IDLE_TIME_EPOCH`|const|pub|61|Cache JSON field holding the epoch seconds at which the next check is permitted (REQ-010, A-03).||
|`CACHE_FIELD_IDLE_TIME_HUMAN`|const|pub|64|Cache JSON field holding the human-readable UTC time of the next permitted check (REQ-010, A-03).||
|`ANSI_RESET`|const|pub|70|ANSI SGR reset suffix closing colored notifications.||
|`REPORT_LABEL_INSTALLED`|const|pub|73|Report row label for the installed version (REQ-027).||
|`REPORT_LABEL_CRATES_IO`|const|pub|76|Report row label for the crates.io latest version (REQ-027).||
|`REPORT_LABEL_GITHUB`|const|pub|79|Report row label for the GitHub latest release version (REQ-027).||
|`REPORT_LABEL_WIDTH`|const|pub|84|Label pad width keeping report version columns aligned (REQ-027).||
|`REPORT_UNKNOWN`|const|pub|88|Placeholder replacing the version of a failed report source before the reason suffix is appended (REQ-030).||
|`FetchTarget`|enum|pub|94-99|crates.io JSON API of the crate (REQ-009, REQ-028).||
|`FetchTarget`|impl|priv|101-132|Hardcoded HTTPS endpoint of the version source.||
|`FetchTarget.fn`|const|pub|106|Hardcoded HTTPS endpoint of the version source.|REQ-009, REQ-029|
|`FetchTarget.fn`|const|pub|116|`Accept` header value sent to the version source.||
|`FetchTarget.fn`|const|pub|126|Human-readable source name used in failure notes (REQ-030).||
|`FetchError`|enum|pub|138-159|Non-success HTTP status response (for example HTTP 429 or 503) (REQ-014).||
|`fmt`|impl|priv|161-179|Render the error as the `<reason>` text of REQ-030.||
|`fmt.fmt`|fn|priv|165-178|Render the error as the `<reason>` text of REQ-030.||
|`std`|impl|priv|181|||
|`Transport`|trait|pub|187-194|Injected HTTPS transport boundary of the version check.||
|`fetch`|fn|priv|193-203|GET the JSON body of one version source.||
|`HttpTransport`|struct|pub|203-208|Global request budget applied to every request.||
|`HttpTransport`|impl|priv|210-227|Build the production transport for one application identity.||
|`HttpTransport.new`|fn|pub|215-220|Build the production transport for one application identity.|CTN-006|
|`HttpTransport.timeout`|fn|pub|224-226|Report the global request budget of the transport.||
|`HttpTransport`|impl|priv|229-259|GET the JSON body of one version source over HTTPS.||
|`HttpTransport.fetch`|fn|priv|242-258|GET the JSON body of one version source over HTTPS.|REQ-009, REQ-014, CTN-006|
|`classify_error`|fn|priv|267-287|Map one `ureq` error onto the `FetchError` classification.||
|`CheckEnv`|struct|pub|295-302|Injected side-effect environment of one version-check execution.||
|`CheckEnv`|impl|priv|304-319|Query one version source and extract its version string.||
|`CheckEnv.fetch_latest`|fn|priv|312-318|Query one version source and extract its version string.||
|`now_epoch`|fn|pub|325-330|Read the current epoch seconds from the system clock.||
|`cache_path`|fn|pub|339-343|Resolve the absolute cache file path from a home directory (DES-007).|DES-007, CTN-008|
|`read_cache`|fn|pub|352-359|Load the idle-time cache JSON document.|REQ-008|
|`gate_allows_request`|fn|pub|370-381|Evaluate the idle-time request gate.|REQ-008|
|`civil_from_days`|fn|pub|388-408|Convert a day count since the Unix epoch into a civil date.||
|`human_timestamp`|fn|pub|416-428|Format an epoch value as UTC ISO-8601.||
|`cache_payload`|fn|pub|439-459|Build the four-field idle-time cache document (REQ-010, A-03).|REQ-010, REQ-011|
|`write_cache`|fn|pub|475-481|Persist the four-field idle-time cache document.|REQ-010, REQ-011, DES-007|
|`persist_cache`|fn|pub|492-494|Persist the cache on a best-effort basis (REQ-046).|REQ-046|
|`parse_version`|fn|pub|508-521|Parse a dotted version string into a comparable component vector.|REQ-047|
|`extract_crates_version`|fn|pub|533-550|Extract the latest version from a crates.io JSON payload (REQ-028).|REQ-028|
|`extract_github_version`|fn|pub|562-577|Extract the latest release version from a GitHub release payload (REQ-029).|REQ-029|
|`format_report_row`|fn|pub|584-587|Render one report row with the label padded to 18 characters (REQ-027).|REQ-027|
|`unknown_value`|fn|pub|596-601|Render the failed-source placeholder with its reason.|REQ-030|
|`print_colored`|fn|pub|610-612|Print a message wrapped in an ANSI color prefix and reset.|DES-008, REQ-026|
|`report_failure`|fn|priv|623-639|Emit the failure note and write the 86400-second cache (REQ-014, REQ-015, A-05).|REQ-014, REQ-015, REQ-026, REQ-046|
|`run_version_check`|fn|pub|660-690|Execute the gated (or forced) online version check on crates.io (PRJ-004).|REQ-007, REQ-008, REQ-009, REQ-010, REQ-011, REQ-012, REQ-013, REQ-014, REQ-015, REQ-026, REQ-046, REQ-047|
|`run_version_report`|fn|pub|710-740|Execute the forced dual-source version report (`--ver`, REQ-002).|REQ-002, REQ-026, REQ-027, REQ-028, REQ-029, REQ-030, REQ-031, REQ-046|
|`ReportSource`|struct|priv|745-750|Query outcome of one report source row.||
|`fetch_report_source`|fn|priv|764-787|Query one report source, emitting its failure note on error.|REQ-026, REQ-030|

## `src/lib.rs` (Rust, 22L, 2 symbols)

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`eastronsdmmonitor`|mod|pub|16-21|Library crate root of `eastronsdmmonitor`: module tree and public re-exports. !|DES-003, DES-004, REQ-048|
|`sdm`|mod|pub|19-21|||

## `src/main.rs` (Rust, 21L, 1 symbols)

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`main`|fn|priv|19-21|Execute the `eastronsdmmonitor` CLI with the process arguments.|DES-003, REQ-048|

## `src/sdm/core.rs` (Rust, 15L, 1 symbols)

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`main`|fn|pub|13-15|Scaffold dispatcher placeholder of the renamed skeleton copy.||

## `src/sdm/main.rs` (Rust, 21L, 1 symbols)

| Symbol | Kind | Vis | Lines | Brief | Satisfies |
|---|---|---|---|---|---|
|`core`|mod|pub|16|Scaffold dispatcher module of the skeleton copy.||

---

## Requirement Traceability Index

| Requirement | Implementing Symbols |
|---|---|
| `CTN-006` | `src/eastronsdmmonitor/core.rs#SystemRuntime.new (L91-95)`, `src/eastronsdmmonitor/version_check.rs#HttpTransport.new (L215-220)`, `src/eastronsdmmonitor/version_check.rs#HttpTransport.fetch (L242-258)` |
| `CTN-008` | `src/eastronsdmmonitor/config.rs#config_path (L816-821)`, `src/eastronsdmmonitor/version_check.rs#cache_path (L339-343)` |
| `CTN-009` | `src/eastronsdmmonitor/management.rs#is_linux (L97-99)`, `src/eastronsdmmonitor/management.rs#cmd_upgrade (L261-270)`, `src/eastronsdmmonitor/management.rs#cmd_uninstall (L286-292)`, `src/eastronsdmmonitor/management.rs#run_management_command (L309-327)` |
| `CTN-015` | `src/eastronsdmmonitor/config.rs#HTTP (L308)`, `src/eastronsdmmonitor/config.rs#SCHEMA (L748)`, `src/eastronsdmmonitor/config.rs#validate_config (L1009-1069)` |
| `DES-003` | `src/bin/sdm.rs#main (L16-18)`, `src/lib.rs#eastronsdmmonitor (L16-21)`, `src/main.rs#main (L19-21)` |
| `DES-004` | `src/eastronsdmmonitor/mod.rs#colors (L21)`, `src/lib.rs#eastronsdmmonitor (L16-21)` |
| `DES-005` | `src/eastronsdmmonitor/mod.rs#colors (L21)` |
| `DES-006` | `src/eastronsdmmonitor/mod.rs#colors (L21)` |
| `DES-007` | `src/eastronsdmmonitor/version_check.rs#cache_path (L339-343)`, `src/eastronsdmmonitor/version_check.rs#write_cache (L475-481)` |
| `DES-008` | `src/eastronsdmmonitor/version_check.rs#print_colored (L610-612)` |
| `DES-010` | `src/eastronsdmmonitor/config.rs#SCHEMA (L748)`, `src/eastronsdmmonitor/config.rs#section (L773-775)`, `src/eastronsdmmonitor/config.rs#validate_config (L1009-1069)`, `src/eastronsdmmonitor/config.rs#load_display (L1290-1312)`, `src/eastronsdmmonitor/config_render.rs#color_meaning (L301-310)` |
| `DES-011` | `src/eastronsdmmonitor/config.rs#config_path (L816-821)`, `src/eastronsdmmonitor/mod.rs#colors (L21)` |
| `DES-012` | `src/eastronsdmmonitor/config_render.rs#render_tree (L212-222)` |
| `DES-013` | `src/eastronsdmmonitor/config_render.rs#format_table (L150-196)` |
| `DES-014` | `src/eastronsdmmonitor/config.rs#atomic_write_json (L1169-1204)`, `src/eastronsdmmonitor/config.rs#handle_set (L1774-1796)`, `src/eastronsdmmonitor/config.rs#handle_unset (L1810-1828)` |
| `DES-053` | `src/eastronsdmmonitor/config_render.rs#TABLE_GLYPHS (L57)`, `src/eastronsdmmonitor/config_render.rs#format_table (L150-196)` |
| `DES-054` | `src/eastronsdmmonitor/config_render.rs#format_table (L150-196)` |
| `DES-055` | `src/eastronsdmmonitor/config_render.rs#format_table (L150-196)` |
| `DES-056` | `src/eastronsdmmonitor/config_render.rs#format_table (L150-196)` |
| `DES-058` | `src/eastronsdmmonitor/config.rs#section (L773-775)`, `src/eastronsdmmonitor/config_render.rs#build_print_root (L503-525)`, `src/eastronsdmmonitor/config_render.rs#build_info_root (L535-550)` |
| `DES-101` | `src/eastronsdmmonitor/config.rs#prune_default_values (L868-895)`, `src/eastronsdmmonitor/config.rs#set_value (L1544-1574)`, `src/eastronsdmmonitor/config.rs#unset_value (L1590-1609)`, `src/eastronsdmmonitor/config.rs#handle_set (L1774-1796)`, `src/eastronsdmmonitor/config.rs#handle_unset (L1810-1828)` |
| `DES-102` | `src/eastronsdmmonitor/config_render.rs#TABLE_GLYPHS (L57)`, `src/eastronsdmmonitor/config_render.rs#format_table (L150-196)` |
| `DES-111` | `src/eastronsdmmonitor/mod.rs#colors (L21)` |
| `DES-113` | `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)`, `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate (L1076-1532)`, `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.run (L1586-1696)` |
| `DES-114` | `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)`, `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.run (L1586-1696)`, `src/eastronsdmmonitor/service/bus.rs#wait_retry_settle (L53-63)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric_with_stop (L228-282)`, `src/eastronsdmmonitor/service/capture.rs#acquire (L155-172)`, `src/eastronsdmmonitor/service/capture.rs#checkpoint_shared (L245-267)`, `src/eastronsdmmonitor/service/capture.rs#Capture.run (L350-506)`, `src/eastronsdmmonitor/service/history.rs#History.save (L355-377)`, `src/eastronsdmmonitor/service/history.rs#write_dirty_snapshots (L808-837)` |
| `DES-117` | `src/eastronsdmmonitor/service/syslog.rs#SyslogLogger.open (L159-177)` |
| `DES-119` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/sw.js#<file> (1)` |
| `DES-126` | `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric_once (L169-209)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric_with_stop (L228-282)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric (L296-304)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.write_single_coil (L319-359)`, `src/eastronsdmmonitor/service/capture.rs#acquire (L155-172)`, `src/eastronsdmmonitor/service/capture.rs#Capture.run (L350-506)` |
| `DES-127` | `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)` |
| `DES-128` | `src/eastronsdmmonitor/service/syslog.rs#SyslogLogger.debug (L235-242)` |
| `DES-129` | `src/eastronsdmmonitor/service/http.rs#handle_connection (L425-449)`, `src/eastronsdmmonitor/service/http.rs#read_request_head (L460-495)` |
| `DES-131` | `src/eastronsdmmonitor/service/web_push.rs#HttpWebPushSender.send (L208-239)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.initialize (L375-431)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.dispatch_payload (L665-771)`, `src/eastronsdmmonitor/service/web_push.rs#generate_vapid_keypair (L876-881)`, `src/eastronsdmmonitor/service/web_push.rs#vapid_keypair_from_der (L901-912)`, `src/eastronsdmmonitor/service/web_push.rs#sign_vapid_jwt (L924-948)`, `src/eastronsdmmonitor/service/web_push.rs#encrypt_aes128gcm (L964-1038)` |
| `DES-132` | `src/eastronsdmmonitor/config.rs#validate_vapid_subject (L508-529)`, `src/eastronsdmmonitor/config.rs#WEB_PUSH (L721)`, `src/eastronsdmmonitor/config.rs#SCHEMA (L748)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.from_config (L355-371)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.initialize (L375-431)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.subscribe (L465-499)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.unsubscribe (L508-528)`, `src/eastronsdmmonitor/service/web_push.rs#load_vapid_key_file (L885-897)`, `src/eastronsdmmonitor/service/web_push.rs#vapid_keypair_from_der (L901-912)`, `src/eastronsdmmonitor/service/web_push.rs#save_store (L1318-1360)` |
| `DES-133` | `src/eastronsdmmonitor/service/capture.rs#checkpoint_shared (L245-267)`, `src/eastronsdmmonitor/service/capture.rs#Capture.run (L350-506)`, `src/eastronsdmmonitor/service/history.rs#History.mark_snapshots_clean (L414-426)`, `src/eastronsdmmonitor/service/history.rs#write_dirty_snapshots (L808-837)` |
| `DES-135` | `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate (L1076-1532)` |
| `DES-136` | `src/eastronsdmmonitor/service/auto_update.rs#extract_bundle_binaries (L507-595)` |
| `PRJ-003` | `src/eastronsdmmonitor/core.rs#run (L324-342)` |
| `PRJ-005` | `src/eastronsdmmonitor/management.rs#print_help (L225-228)` |
| `PRJ-006` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/core.rs#run (L324-342)` |
| `PRJ-010` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `PRJ-015` | `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.handle_post_restart_marker (L1162-1234)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.send_update_notification (L583-623)` |
| `REQ-001` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/core.rs#run (L324-342)`, `src/eastronsdmmonitor/management.rs#help_entry (L109-111)`, `src/eastronsdmmonitor/management.rs#build_help_text (L126-194)`, `src/eastronsdmmonitor/management.rs#print_help (L225-228)` |
| `REQ-002` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/core.rs#run (L324-342)`, `src/eastronsdmmonitor/version_check.rs#run_version_report (L710-740)` |
| `REQ-003` | `src/eastronsdmmonitor/management.rs#upgrade_command (L210-217)`, `src/eastronsdmmonitor/management.rs#cmd_upgrade (L261-270)` |
| `REQ-004` | `src/eastronsdmmonitor/management.rs#cmd_upgrade (L261-270)`, `src/eastronsdmmonitor/management.rs#run_management_command (L309-327)` |
| `REQ-005` | `src/eastronsdmmonitor/management.rs#cmd_uninstall (L286-292)` |
| `REQ-006` | `src/eastronsdmmonitor/management.rs#cmd_uninstall (L286-292)`, `src/eastronsdmmonitor/management.rs#run_management_command (L309-327)` |
| `REQ-007` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/core.rs#run (L324-342)`, `src/eastronsdmmonitor/version_check.rs#run_version_check (L660-690)` |
| `REQ-008` | `src/eastronsdmmonitor/version_check.rs#read_cache (L352-359)`, `src/eastronsdmmonitor/version_check.rs#gate_allows_request (L370-381)`, `src/eastronsdmmonitor/version_check.rs#run_version_check (L660-690)` |
| `REQ-009` | `src/eastronsdmmonitor/version_check.rs#FetchTarget.fn (L106)`, `src/eastronsdmmonitor/version_check.rs#HttpTransport.fetch (L242-258)`, `src/eastronsdmmonitor/version_check.rs#run_version_check (L660-690)` |
| `REQ-010` | `src/eastronsdmmonitor/version_check.rs#cache_payload (L439-459)`, `src/eastronsdmmonitor/version_check.rs#write_cache (L475-481)`, `src/eastronsdmmonitor/version_check.rs#run_version_check (L660-690)` |
| `REQ-011` | `src/eastronsdmmonitor/version_check.rs#cache_payload (L439-459)`, `src/eastronsdmmonitor/version_check.rs#write_cache (L475-481)`, `src/eastronsdmmonitor/version_check.rs#run_version_check (L660-690)` |
| `REQ-012` | `src/eastronsdmmonitor/version_check.rs#run_version_check (L660-690)` |
| `REQ-013` | `src/eastronsdmmonitor/version_check.rs#run_version_check (L660-690)` |
| `REQ-014` | `src/eastronsdmmonitor/version_check.rs#HttpTransport.fetch (L242-258)`, `src/eastronsdmmonitor/version_check.rs#report_failure (L623-639)`, `src/eastronsdmmonitor/version_check.rs#run_version_check (L660-690)` |
| `REQ-015` | `src/eastronsdmmonitor/version_check.rs#report_failure (L623-639)`, `src/eastronsdmmonitor/version_check.rs#run_version_check (L660-690)` |
| `REQ-016` | `src/eastronsdmmonitor/config.rs#json_document (L906-910)`, `src/eastronsdmmonitor/config.rs#effective_config (L1325-1348)`, `src/eastronsdmmonitor/config.rs#handle_get (L1739-1759)`, `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `REQ-017` | `src/eastronsdmmonitor/config.rs#validate_config (L1009-1069)`, `src/eastronsdmmonitor/config.rs#atomic_write_json (L1169-1204)`, `src/eastronsdmmonitor/config.rs#parse_value (L1500-1510)`, `src/eastronsdmmonitor/config.rs#set_value (L1544-1574)`, `src/eastronsdmmonitor/config.rs#handle_set (L1774-1796)`, `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `REQ-018` | `src/eastronsdmmonitor/config.rs#validate_config (L1009-1069)`, `src/eastronsdmmonitor/config.rs#atomic_write_json (L1169-1204)`, `src/eastronsdmmonitor/config.rs#unset_value (L1590-1609)`, `src/eastronsdmmonitor/config.rs#handle_unset (L1810-1828)`, `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `REQ-019` | `src/eastronsdmmonitor/config.rs#load_display (L1290-1312)`, `src/eastronsdmmonitor/config_render.rs#render_tree (L212-222)`, `src/eastronsdmmonitor/config_render.rs#build_print_section (L341-357)`, `src/eastronsdmmonitor/config_render.rs#build_print_parameter (L368-390)`, `src/eastronsdmmonitor/config_render.rs#build_print_root (L503-525)`, `src/eastronsdmmonitor/config_render.rs#handle_print (L593-606)`, `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `REQ-020` | `src/eastronsdmmonitor/config_render.rs#build_info_section (L399-421)`, `src/eastronsdmmonitor/config_render.rs#build_info_parameter (L433-490)`, `src/eastronsdmmonitor/config_render.rs#build_info_root (L535-550)`, `src/eastronsdmmonitor/config_render.rs#handle_info (L622-635)`, `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `REQ-021` | `src/eastronsdmmonitor/config.rs#json_document (L906-910)`, `src/eastronsdmmonitor/config.rs#handle_print_raw (L1842-1862)`, `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `REQ-022` | `src/eastronsdmmonitor/config.rs#validate_config (L1009-1069)`, `src/eastronsdmmonitor/config.rs#resolve_path (L1432-1472)`, `src/eastronsdmmonitor/config.rs#parse_value (L1500-1510)`, `src/eastronsdmmonitor/config.rs#handle_get (L1739-1759)`, `src/eastronsdmmonitor/config.rs#handle_set (L1774-1796)`, `src/eastronsdmmonitor/config.rs#handle_unset (L1810-1828)`, `src/eastronsdmmonitor/config_render.rs#build_print_root (L503-525)`, `src/eastronsdmmonitor/config_render.rs#build_info_root (L535-550)` |
| `REQ-023` | `src/eastronsdmmonitor/config.rs#load_display (L1290-1312)`, `src/eastronsdmmonitor/config.rs#resolve_path (L1432-1472)`, `src/eastronsdmmonitor/config.rs#set_value (L1544-1574)`, `src/eastronsdmmonitor/config.rs#unset_value (L1590-1609)`, `src/eastronsdmmonitor/config.rs#handle_get (L1739-1759)`, `src/eastronsdmmonitor/config.rs#handle_set (L1774-1796)`, `src/eastronsdmmonitor/config.rs#handle_unset (L1810-1828)`, `src/eastronsdmmonitor/config.rs#handle_print_raw (L1842-1862)`, `src/eastronsdmmonitor/config_render.rs#handle_print (L593-606)`, `src/eastronsdmmonitor/config_render.rs#handle_info (L622-635)` |
| `REQ-026` | `src/eastronsdmmonitor/colors.rs#notification_colors (L73-87)`, `src/eastronsdmmonitor/version_check.rs#print_colored (L610-612)`, `src/eastronsdmmonitor/version_check.rs#report_failure (L623-639)`, `src/eastronsdmmonitor/version_check.rs#run_version_check (L660-690)`, `src/eastronsdmmonitor/version_check.rs#run_version_report (L710-740)`, `src/eastronsdmmonitor/version_check.rs#fetch_report_source (L764-787)` |
| `REQ-027` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/version_check.rs#format_report_row (L584-587)`, `src/eastronsdmmonitor/version_check.rs#run_version_report (L710-740)` |
| `REQ-028` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/version_check.rs#extract_crates_version (L533-550)`, `src/eastronsdmmonitor/version_check.rs#run_version_report (L710-740)` |
| `REQ-029` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/version_check.rs#FetchTarget.fn (L106)`, `src/eastronsdmmonitor/version_check.rs#extract_github_version (L562-577)`, `src/eastronsdmmonitor/version_check.rs#run_version_report (L710-740)` |
| `REQ-030` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/version_check.rs#unknown_value (L596-601)`, `src/eastronsdmmonitor/version_check.rs#run_version_report (L710-740)`, `src/eastronsdmmonitor/version_check.rs#fetch_report_source (L764-787)` |
| `REQ-031` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/version_check.rs#run_version_report (L710-740)` |
| `REQ-032` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/management.rs#upgrade_command (L210-217)`, `src/eastronsdmmonitor/management.rs#cmd_upgrade (L261-270)` |
| `REQ-033` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/management.rs#cmd_upgrade (L261-270)` |
| `REQ-034` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/management.rs#upgrade_command (L210-217)`, `src/eastronsdmmonitor/management.rs#cmd_upgrade (L261-270)` |
| `REQ-035` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/management.rs#upgrade_command (L210-217)`, `src/eastronsdmmonitor/management.rs#cmd_upgrade (L261-270)` |
| `REQ-036` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/management.rs#upgrade_command (L210-217)`, `src/eastronsdmmonitor/management.rs#cmd_upgrade (L261-270)` |
| `REQ-037` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)`, `src/eastronsdmmonitor/management.rs#upgrade_command (L210-217)`, `src/eastronsdmmonitor/management.rs#cmd_upgrade (L261-270)` |
| `REQ-038` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `REQ-039` | `src/eastronsdmmonitor/management.rs#help_entry (L109-111)`, `src/eastronsdmmonitor/management.rs#build_help_text (L126-194)` |
| `REQ-040` | `src/eastronsdmmonitor/colors.rs#notification_colors (L73-87)`, `src/eastronsdmmonitor/config_render.rs#color_meaning (L301-310)` |
| `REQ-041` | `src/eastronsdmmonitor/colors.rs#notification_colors (L73-87)` |
| `REQ-042` | `src/eastronsdmmonitor/config.rs#validate_config (L1009-1069)`, `src/eastronsdmmonitor/config.rs#version_check_disabled (L1362-1369)`, `src/eastronsdmmonitor/config_render.rs#color_meaning (L301-310)`, `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `REQ-043` | `src/eastronsdmmonitor/config.rs#version_check_disabled (L1362-1369)`, `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `REQ-044` | `src/eastronsdmmonitor/config.rs#version_check_disabled (L1362-1369)`, `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `REQ-045` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `REQ-046` | `src/eastronsdmmonitor/version_check.rs#persist_cache (L492-494)`, `src/eastronsdmmonitor/version_check.rs#report_failure (L623-639)`, `src/eastronsdmmonitor/version_check.rs#run_version_check (L660-690)`, `src/eastronsdmmonitor/version_check.rs#run_version_report (L710-740)` |
| `REQ-047` | `src/eastronsdmmonitor/version_check.rs#parse_version (L508-521)`, `src/eastronsdmmonitor/version_check.rs#run_version_check (L660-690)` |
| `REQ-048` | `src/bin/sdm.rs#main (L16-18)`, `src/lib.rs#eastronsdmmonitor (L16-21)`, `src/main.rs#main (L19-21)` |
| `REQ-049` | `src/eastronsdmmonitor/config.rs#prune_default_values (L868-895)`, `src/eastronsdmmonitor/config.rs#validate_config (L1009-1069)`, `src/eastronsdmmonitor/config.rs#ensure_bootstrapped (L1218-1233)`, `src/eastronsdmmonitor/config.rs#load_strict (L1267-1271)`, `src/eastronsdmmonitor/config.rs#effective_config (L1325-1348)`, `src/eastronsdmmonitor/config.rs#set_value (L1544-1574)`, `src/eastronsdmmonitor/config.rs#unset_value (L1590-1609)`, `src/eastronsdmmonitor/config.rs#handle_get (L1739-1759)`, `src/eastronsdmmonitor/config.rs#handle_set (L1774-1796)`, `src/eastronsdmmonitor/config.rs#handle_unset (L1810-1828)` |
| `REQ-050` | `src/eastronsdmmonitor/config.rs#prune_default_values (L868-895)`, `src/eastronsdmmonitor/config.rs#set_value (L1544-1574)`, `src/eastronsdmmonitor/config.rs#handle_set (L1774-1796)` |
| `REQ-051` | `src/eastronsdmmonitor/config.rs#prune_default_values (L868-895)`, `src/eastronsdmmonitor/config.rs#ensure_bootstrapped (L1218-1233)`, `src/eastronsdmmonitor/config.rs#set_value (L1544-1574)`, `src/eastronsdmmonitor/config.rs#unset_value (L1590-1609)`, `src/eastronsdmmonitor/config.rs#handle_set (L1774-1796)`, `src/eastronsdmmonitor/config.rs#handle_unset (L1810-1828)` |
| `REQ-052` | `src/eastronsdmmonitor/config.rs#ensure_bootstrapped (L1218-1233)` |
| `REQ-053` | `src/eastronsdmmonitor/config.rs#validate_config (L1009-1069)`, `src/eastronsdmmonitor/config.rs#load_strict (L1267-1271)`, `src/eastronsdmmonitor/config.rs#effective_config (L1325-1348)`, `src/eastronsdmmonitor/config.rs#handle_get (L1739-1759)` |
| `REQ-054` | `src/eastronsdmmonitor/core.rs#dispatch (L242-311)` |
| `REQ-056` | `src/eastronsdmmonitor/core.rs#run (L324-342)` |
| `REQ-067` | `src/eastronsdmmonitor/core.rs#run (L324-342)` |
| `REQ-069` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#fetchStatus (L3044-3059)`, `src/eastronsdmmonitor/service/web/sw.js#<file> (1)` |
| `REQ-070` | `src/eastronsdmmonitor/service/http.rs#handle_connection (L425-449)`, `src/eastronsdmmonitor/service/http.rs#read_request_body (L509-550)`, `src/eastronsdmmonitor/service/http.rs#parse_request (L561-592)` |
| `REQ-076` | `src/eastronsdmmonitor/service/web/sw.js#isImmutableIconAsset (L37-43)` |
| `REQ-077` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#fetchStatus (L3044-3059)`, `src/eastronsdmmonitor/service/web/app.js#poll (L3086-3130)` |
| `REQ-087` | `src/eastronsdmmonitor/config.rs#parse_meters (L405-408)`, `src/eastronsdmmonitor/config.rs#CAPTURE (L559)`, `src/eastronsdmmonitor/service/capture.rs#Settings.load (L83-116)`, `src/eastronsdmmonitor/service/capture.rs#publish (L189-233)` |
| `REQ-088` | `src/eastronsdmmonitor/config.rs#CAPTURE (L559)`, `src/eastronsdmmonitor/service/capture.rs#Settings.load (L83-116)`, `src/eastronsdmmonitor/service/capture.rs#Capture.run (L350-506)` |
| `REQ-089` | `src/eastronsdmmonitor/service/alerting.rs#deactivate_relay_with_retry (L504-531)`, `src/eastronsdmmonitor/service/alerting.rs#activate_relay (L539-560)`, `src/eastronsdmmonitor/service/bus.rs#wait_retry_settle (L53-63)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric_once (L169-209)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric_with_stop (L228-282)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric (L296-304)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.write_single_coil (L319-359)`, `src/eastronsdmmonitor/service/capture.rs#acquire (L155-172)`, `src/eastronsdmmonitor/service/capture.rs#Capture.run (L350-506)`, `src/eastronsdmmonitor/service/meter.rs#read_metric (L114-142)`, `src/eastronsdmmonitor/service/meter.rs#write_single_coil (L179-224)` |
| `REQ-090` | `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric_once (L169-209)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric_with_stop (L228-282)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric (L296-304)`, `src/eastronsdmmonitor/service/meter.rs#read_metric (L114-142)` |
| `REQ-091` | `src/eastronsdmmonitor/service/capture.rs#acquire (L155-172)` |
| `REQ-092` | `src/eastronsdmmonitor/config.rs#CAPTURE (L559)`, `src/eastronsdmmonitor/service/capture.rs#Settings.load (L83-116)`, `src/eastronsdmmonitor/service/capture.rs#checkpoint_shared (L245-267)`, `src/eastronsdmmonitor/service/capture.rs#purge_expired_on_disk (L279-319)`, `src/eastronsdmmonitor/service/capture.rs#Capture.run (L350-506)`, `src/eastronsdmmonitor/service/history.rs#ExpireStats (L92-100)`, `src/eastronsdmmonitor/service/history.rs#History.expire (L305-327)`, `src/eastronsdmmonitor/service/history.rs#write_dirty_snapshots (L808-837)` |
| `REQ-093` | `src/eastronsdmmonitor/config.rs#CAPTURE (L559)`, `src/eastronsdmmonitor/service/capture.rs#Settings.load (L83-116)`, `src/eastronsdmmonitor/service/capture.rs#checkpoint_shared (L245-267)`, `src/eastronsdmmonitor/service/capture.rs#purge_expired_on_disk (L279-319)`, `src/eastronsdmmonitor/service/capture.rs#Capture.run (L350-506)`, `src/eastronsdmmonitor/service/history.rs#History.save (L355-377)`, `src/eastronsdmmonitor/service/history.rs#write_dirty_snapshots (L808-837)` |
| `REQ-094` | `src/eastronsdmmonitor/service/capture.rs#Capture.run (L350-506)` |
| `REQ-095` | `src/eastronsdmmonitor/service/capture.rs#publish (L189-233)` |
| `REQ-096` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#deviceDisplayName (L1351-1357)`, `src/eastronsdmmonitor/service/web/app.js#renderMeters (L2660-2734)` |
| `REQ-097` | `src/eastronsdmmonitor/service/capture.rs#publish (L189-233)`, `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#renderMeters (L2660-2734)` |
| `REQ-098` | `src/eastronsdmmonitor/config.rs#validate_data_dir (L438-443)`, `src/eastronsdmmonitor/config.rs#resolve_data_dir (L452-460)`, `src/eastronsdmmonitor/config.rs#CAPTURE (L559)`, `src/eastronsdmmonitor/service/capture.rs#Settings.load (L83-116)`, `src/eastronsdmmonitor/service/capture.rs#Capture.run (L350-506)` |
| `REQ-099` | `src/eastronsdmmonitor/config.rs#ALERTING (L603)`, `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)`, `src/eastronsdmmonitor/service/capture.rs#publish (L189-233)` |
| `REQ-100` | `src/eastronsdmmonitor/config.rs#ALERTING (L603)`, `src/eastronsdmmonitor/service/alerting.rs#AlertStateMachine.evaluate (L216-324)`, `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)` |
| `REQ-101` | `src/eastronsdmmonitor/config.rs#ALERTING (L603)`, `src/eastronsdmmonitor/service/alerting.rs#AlertStateMachine.evaluate (L216-324)`, `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)` |
| `REQ-102` | `src/eastronsdmmonitor/service/alerting.rs#AlertStateMachine.evaluate (L216-324)`, `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)` |
| `REQ-103` | `src/eastronsdmmonitor/config.rs#validate_optional_token (L468-471)`, `src/eastronsdmmonitor/config.rs#ALERTING (L603)`, `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)`, `src/eastronsdmmonitor/service/pushover.rs#PushoverCredentials.from_schema (L199-216)` |
| `REQ-104` | `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)`, `src/eastronsdmmonitor/service/pushover.rs#HttpPushoverSender.send (L151-176)` |
| `REQ-105` | `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)`, `src/eastronsdmmonitor/service/pushover.rs#HttpPushoverSender.send (L151-176)` |
| `REQ-106` | `src/eastronsdmmonitor/config.rs#parse_device (L417-429)`, `src/eastronsdmmonitor/config.rs#ALERTING (L603)`, `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)` |
| `REQ-107` | `src/eastronsdmmonitor/service/alerting.rs#activate_relay (L539-560)`, `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.write_single_coil (L319-359)`, `src/eastronsdmmonitor/service/meter.rs#write_single_coil (L179-224)` |
| `REQ-108` | `src/eastronsdmmonitor/service/alerting.rs#deactivate_relay_with_retry (L504-531)`, `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.write_single_coil (L319-359)`, `src/eastronsdmmonitor/service/meter.rs#write_single_coil (L179-224)` |
| `REQ-109` | `src/eastronsdmmonitor/config.rs#redact_sensitive_config (L539-555)`, `src/eastronsdmmonitor/service/alerting.rs#publish (L570-610)`, `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)` |
| `REQ-110` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#syncIosInstallGuidance (L776-784)`, `src/eastronsdmmonitor/service/web/app.js#updatePushUi (L2233-2270)`, `src/eastronsdmmonitor/service/web/app.js#renderAlerting (L2852-2959)` |
| `REQ-111` | `src/eastronsdmmonitor/config.rs#parse_debug_sections (L481-502)`, `src/eastronsdmmonitor/config.rs#LOGGING (L668)` |
| `REQ-112` | `src/eastronsdmmonitor/config.rs#parse_debug_sections (L481-502)`, `src/eastronsdmmonitor/config.rs#LOGGING (L668)`, `src/eastronsdmmonitor/service/alerting.rs#Alerting.run (L799-963)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric_once (L169-209)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric_with_stop (L228-282)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.read_metric (L296-304)`, `src/eastronsdmmonitor/service/bus.rs#ModbusBus.write_single_coil (L319-359)`, `src/eastronsdmmonitor/service/syslog.rs#SyslogLogger.debug (L235-242)` |
| `REQ-113` | `src/eastronsdmmonitor/service/syslog.rs#SyslogLogger.open (L159-177)` |
| `REQ-114` | `src/eastronsdmmonitor/service/http.rs#handle_connection (L425-449)`, `src/eastronsdmmonitor/service/http.rs#read_request_body (L509-550)`, `src/eastronsdmmonitor/service/http.rs#parse_request (L561-592)` |
| `REQ-115` | `src/eastronsdmmonitor/service/web/app.js#computeChartModel (L1371-1620)`, `src/eastronsdmmonitor/service/web/app.js#fetchHistory (L2142-2185)` |
| `REQ-116` | `src/eastronsdmmonitor/service/history.rs#days_from_civil (L120-130)`, `src/eastronsdmmonitor/service/history.rs#build_month_buckets (L150-165)` |
| `REQ-117` | `src/eastronsdmmonitor/service/web/app.js#prefetchVapidPublicKey (L2282-2308)`, `src/eastronsdmmonitor/service/web/app.js#initServiceWorkerAndPush (L2320-2375)`, `src/eastronsdmmonitor/service/web/app.js#toggleWebPushSubscription (L2386-2476)`, `src/eastronsdmmonitor/service/web/app.js#sendTestNotification (L2528-2548)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.subscribe (L465-499)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.unsubscribe (L508-528)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.send_test (L631-655)`, `src/eastronsdmmonitor/service/web_push.rs#validate_subscription (L1084-1139)` |
| `REQ-118` | `src/eastronsdmmonitor/service/web_push.rs#HttpWebPushSender.send (L208-239)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.send_alert (L538-568)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.send_test (L631-655)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.dispatch_payload (L665-771)` |
| `REQ-119` | `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.handle_post_restart_marker (L1162-1234)`, `src/eastronsdmmonitor/service/web_push.rs#HttpWebPushSender.send (L208-239)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.from_config (L355-371)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.initialize (L375-431)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.send_alert (L538-568)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.send_update_notification (L583-623)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.dispatch_payload (L665-771)`, `src/eastronsdmmonitor/service/web_push.rs#load_vapid_key_file (L885-897)` |
| `REQ-120` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#showAuthBanner (L2192-2200)`, `src/eastronsdmmonitor/service/web/app.js#prefetchVapidPublicKey (L2282-2308)`, `src/eastronsdmmonitor/service/web/app.js#initServiceWorkerAndPush (L2320-2375)`, `src/eastronsdmmonitor/service/web/app.js#toggleWebPushSubscription (L2386-2476)`, `src/eastronsdmmonitor/service/web/app.js#sendTestNotification (L2528-2548)`, `src/eastronsdmmonitor/service/web/app.js#fetchStatus (L3044-3059)` |
| `REQ-121` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#detectDeviceProfile (L690-766)`, `src/eastronsdmmonitor/service/web/app.js#isCompactHistoryProfile (L794-797)`, `src/eastronsdmmonitor/service/web/app.js#applyDeviceProfile (L804-830)`, `src/eastronsdmmonitor/service/web/app.js#computeChartModel (L1371-1620)` |
| `REQ-122` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#syncIosInstallGuidance (L776-784)`, `src/eastronsdmmonitor/service/web/app.js#applyDeviceProfile (L804-830)`, `src/eastronsdmmonitor/service/web/app.js#updatePushUi (L2233-2270)` |
| `REQ-123` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#updatePushUi (L2233-2270)`, `src/eastronsdmmonitor/service/web/app.js#prefetchVapidPublicKey (L2282-2308)`, `src/eastronsdmmonitor/service/web/app.js#initServiceWorkerAndPush (L2320-2375)`, `src/eastronsdmmonitor/service/web/app.js#toggleWebPushSubscription (L2386-2476)`, `src/eastronsdmmonitor/service/web/sw.js#<file> (1)`, `src/eastronsdmmonitor/service/web/sw.js#isImmutableIconAsset (L37-43)`, `src/eastronsdmmonitor/service/web/sw.js#cacheIfOk (L55-64)`, `src/eastronsdmmonitor/service/web/sw.js#precacheShellAssets (L75-83)` |
| `REQ-124` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#computeGaugeModel (L861-936)`, `src/eastronsdmmonitor/service/web/app.js#renderPowerGauge (L1032-1274)` |
| `REQ-125` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#isCompactHistoryProfile (L794-797)`, `src/eastronsdmmonitor/service/web/app.js#applyDeviceProfile (L804-830)`, `src/eastronsdmmonitor/service/web/app.js#computeChartModel (L1371-1620)`, `src/eastronsdmmonitor/service/web/app.js#renderHistoryChart (L1798-2063)`, `src/eastronsdmmonitor/service/web/app.js#syncHistoryControls (L2083-2117)`, `src/eastronsdmmonitor/service/web/app.js#fetchHistory (L2142-2185)` |
| `REQ-126` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#resolveEnergyBucket (L1307-1319)`, `src/eastronsdmmonitor/service/web/app.js#computeChartModel (L1371-1620)`, `src/eastronsdmmonitor/service/web/app.js#renderHistoryLegend (L1752-1791)`, `src/eastronsdmmonitor/service/web/app.js#renderHistoryChart (L1798-2063)`, `src/eastronsdmmonitor/service/web/app.js#syncHistoryControls (L2083-2117)` |
| `REQ-127` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#computeZoomWindow (L1286-1296)`, `src/eastronsdmmonitor/service/web/app.js#renderHistoryChart (L1798-2063)` |
| `REQ-128` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#THEME_PALETTES (L67)`, `src/eastronsdmmonitor/service/web/app.js#getThemePalette (L276-279)`, `src/eastronsdmmonitor/service/web/app.js#getSeriesColor (L291-295)`, `src/eastronsdmmonitor/service/web/app.js#detectThemePreference (L308-354)`, `src/eastronsdmmonitor/service/web/app.js#applyTheme (L573-617)`, `src/eastronsdmmonitor/service/web/app.js#initTheme (L649-682)`, `src/eastronsdmmonitor/service/web/app.js#renderHistoryTotals (L1704-1745)`, `src/eastronsdmmonitor/service/web/app.js#renderGaugeMeters (L2745-2827)` |
| `REQ-129` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#detectThemePreference (L308-354)`, `src/eastronsdmmonitor/service/web/app.js#applyTheme (L573-617)`, `src/eastronsdmmonitor/service/web/app.js#initTheme (L649-682)` |
| `REQ-130` | `src/eastronsdmmonitor/config.rs#HTTP (L308)`, `src/eastronsdmmonitor/config.rs#SCHEMA (L748)`, `src/eastronsdmmonitor/config.rs#validate_config (L1009-1069)` |
| `REQ-132` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#deviceDisplayName (L1351-1357)`, `src/eastronsdmmonitor/service/web/app.js#computeChartModel (L1371-1620)`, `src/eastronsdmmonitor/service/web/app.js#renderHistoryLegend (L1752-1791)`, `src/eastronsdmmonitor/service/web/app.js#renderMeters (L2660-2734)` |
| `REQ-133` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#getSeriesColor (L291-295)`, `src/eastronsdmmonitor/service/web/app.js#computeChartModel (L1371-1620)`, `src/eastronsdmmonitor/service/web/app.js#renderHistoryTotals (L1704-1745)` |
| `REQ-134` | `src/eastronsdmmonitor/config.rs#AUTO_UPDATE (L691)`, `src/eastronsdmmonitor/config.rs#SCHEMA (L748)`, `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.run (L1586-1696)` |
| `REQ-135` | `src/eastronsdmmonitor/config.rs#AUTO_UPDATE (L691)`, `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.run (L1586-1696)` |
| `REQ-136` | `src/eastronsdmmonitor/service/auto_update.rs#validate_https_url (L213-236)`, `src/eastronsdmmonitor/service/auto_update.rs#HttpUpdateTransport.get_bytes (L262-319)`, `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.run (L1586-1696)` |
| `REQ-137` | `src/eastronsdmmonitor/service/auto_update.rs#check_dir_writable (L462-475)`, `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.run (L1586-1696)` |
| `REQ-138` | `src/eastronsdmmonitor/service/auto_update.rs#extract_bundle_binaries (L507-595)`, `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.run (L1586-1696)` |
| `REQ-139` | `src/eastronsdmmonitor/service/auto_update.rs#smoke_test_binary (L680-733)`, `src/eastronsdmmonitor/service/auto_update.rs#install_staged_binaries (L746-779)`, `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.run (L1586-1696)` |
| `REQ-140` | `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.run (L1586-1696)` |
| `REQ-141` | `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.run (L1586-1696)` |
| `REQ-142` | `src/eastronsdmmonitor/service/auto_update.rs#write_pending_update_marker (L816-841)`, `src/eastronsdmmonitor/service/auto_update.rs#production_restart (L1044-1049)`, `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.run (L1586-1696)` |
| `REQ-143` | `src/eastronsdmmonitor/config.rs#AUTO_UPDATE (L691)`, `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.handle_post_restart_marker (L1162-1234)`, `src/eastronsdmmonitor/service/auto_update.rs#AutoUpdate.run (L1586-1696)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.send_update_notification (L583-623)` |
| `REQ-144` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#resolveEnergyBucket (L1307-1319)`, `src/eastronsdmmonitor/service/web/app.js#syncHistoryControls (L2083-2117)`, `src/eastronsdmmonitor/service/web/app.js#fetchHistory (L2142-2185)` |
| `REQ-145` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#getSeriesColor (L291-295)`, `src/eastronsdmmonitor/service/web/app.js#renderGaugeMeters (L2745-2827)` |
| `REQ-146` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#normalizeThemeSetting (L364-366)`, `src/eastronsdmmonitor/service/web/app.js#resolveThemePreference (L445-464)`, `src/eastronsdmmonitor/service/web/app.js#themeSettingButtons (L474-480)`, `src/eastronsdmmonitor/service/web/app.js#themeSettingForPointerX (L492-510)`, `src/eastronsdmmonitor/service/web/app.js#nextThemeSettingForKey (L522-537)`, `src/eastronsdmmonitor/service/web/app.js#syncThemeSettingUI (L547-556)`, `src/eastronsdmmonitor/service/web/app.js#applyTheme (L573-617)`, `src/eastronsdmmonitor/service/web/app.js#setThemeSetting (L630-636)`, `src/eastronsdmmonitor/service/web/app.js#initTheme (L649-682)` |
| `REQ-147` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#resolveThemePreference (L445-464)`, `src/eastronsdmmonitor/service/web/app.js#applyTheme (L573-617)`, `src/eastronsdmmonitor/service/web/app.js#setThemeSetting (L630-636)`, `src/eastronsdmmonitor/service/web/app.js#initTheme (L649-682)` |
| `REQ-148` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#resolveThemePreference (L445-464)`, `src/eastronsdmmonitor/service/web/app.js#themeSettingForPointerX (L492-510)`, `src/eastronsdmmonitor/service/web/app.js#nextThemeSettingForKey (L522-537)`, `src/eastronsdmmonitor/service/web/app.js#applyTheme (L573-617)`, `src/eastronsdmmonitor/service/web/app.js#setThemeSetting (L630-636)`, `src/eastronsdmmonitor/service/web/app.js#initTheme (L649-682)` |
| `REQ-149` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#resolveThemePreference (L445-464)`, `src/eastronsdmmonitor/service/web/app.js#applyTheme (L573-617)` |
| `REQ-150` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#THEME_SETTING_STORAGE_KEY (L58)`, `src/eastronsdmmonitor/service/web/app.js#normalizeThemeSetting (L364-366)`, `src/eastronsdmmonitor/service/web/app.js#resolveThemeStorage (L378-387)`, `src/eastronsdmmonitor/service/web/app.js#readThemeSetting (L398-408)`, `src/eastronsdmmonitor/service/web/app.js#persistThemeSetting (L420-431)`, `src/eastronsdmmonitor/service/web/app.js#setThemeSetting (L630-636)`, `src/eastronsdmmonitor/service/web/app.js#initTheme (L649-682)` |
| `REQ-151` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)` |
| `REQ-152` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#sendTestNotification (L2528-2548)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.send_test (L631-655)`, `src/eastronsdmmonitor/service/web_push.rs#WebPushManager.dispatch_payload (L665-771)` |
| `REQ-153` | `src/eastronsdmmonitor/service/pushover.rs#PushoverCredentials.from_schema (L199-216)`, `src/eastronsdmmonitor/service/pushover.rs#format_test_notification (L233-246)` |
| `REQ-154` | `src/eastronsdmmonitor/service/web/app.js#<file> (1)`, `src/eastronsdmmonitor/service/web/app.js#testNotificationFeedback (L2488-2517)`, `src/eastronsdmmonitor/service/web/app.js#sendTestNotification (L2528-2548)` |
| `TST-008` | `src/eastronsdmmonitor/config.rs#load_display (L1290-1312)` |

### Uncovered SRS Requirements (215)
`CTN-001`, `CTN-002`, `CTN-003`, `CTN-004`, `CTN-005`, `CTN-007`, `CTN-010`, `CTN-011`, `CTN-012`, `CTN-013`, `CTN-014`, `DES-001`, `DES-002`, `DES-009`, `DES-015`, `DES-016`, `DES-017`, `DES-018`, `DES-019`, `DES-020`, `DES-021`, `DES-022`, `DES-023`, `DES-024`, `DES-025`, `DES-026`, `DES-027`, `DES-028`, `DES-029`, `DES-030`, `DES-031`, `DES-032`, `DES-033`, `DES-034`, `DES-035`, `DES-036`, `DES-037`, `DES-038`, `DES-039`, `DES-040`, `DES-041`, `DES-042`, `DES-043`, `DES-044`, `DES-045`, `DES-046`, `DES-047`, `DES-048`, `DES-049`, `DES-050`, `DES-051`, `DES-052`, `DES-057`, `DES-059`, `DES-060`, `DES-070`, `DES-071`, `DES-072`, `DES-073`, `DES-074`, `DES-075`, `DES-076`, `DES-077`, `DES-078`, `DES-079`, `DES-080`, `DES-081`, `DES-082`, `DES-083`, `DES-084`, `DES-085`, `DES-086`, `DES-087`, `DES-088`, `DES-089`, `DES-090`, `DES-091`, `DES-092`, `DES-093`, `DES-094`, `DES-095`, `DES-096`, `DES-097`, `DES-098`, `DES-099`, `DES-100`, `DES-103`, `DES-104`, `DES-110`, `DES-112`, `DES-115`, `DES-116`, `DES-118`, `DES-120`, `DES-121`, `DES-122`, `DES-123`, `DES-124`, `DES-125`, `DES-130`, `DES-134`, `DES-137`, `PRJ-001`, `PRJ-002`, `PRJ-004`, `PRJ-007`, `PRJ-008`, `PRJ-009`, `PRJ-011`, `PRJ-012`, `PRJ-013`, `PRJ-014`, `REQ-055`, `REQ-057`, `REQ-058`, `REQ-059`, `REQ-060`, `REQ-061`, `REQ-062`, `REQ-063`, `REQ-064`, `REQ-065`, `REQ-066`, `REQ-068`, `REQ-071`, `REQ-072`, `REQ-073`, `REQ-074`, `REQ-075`, `REQ-078`, `REQ-079`, `REQ-080`, `REQ-081`, `REQ-082`, `REQ-083`, `REQ-084`, `REQ-085`, `REQ-086`, `REQ-131`, `TST-001`, `TST-002`, `TST-003`, `TST-004`, `TST-005`, `TST-006`, `TST-007`, `TST-009`, `TST-010`, `TST-011`, `TST-012`, `TST-013`, `TST-014`, `TST-015`, `TST-016`, `TST-017`, `TST-018`, `TST-019`, `TST-020`, `TST-021`, `TST-022`, `TST-023`, `TST-024`, `TST-025`, `TST-026`, `TST-027`, `TST-028`, `TST-029`, `TST-030`, `TST-031`, `TST-032`, `TST-035`, `TST-036`, `TST-037`, `TST-038`, `TST-039`, `TST-040`, `TST-041`, `TST-042`, `TST-043`, `TST-045`, `TST-046`, `TST-047`, `TST-048`, `TST-049`, `TST-050`, `TST-051`, `TST-052`, `TST-053`, `TST-054`, `TST-055`, `TST-056`, `TST-057`, `TST-058`, `TST-059`, `TST-060`, `TST-061`, `TST-062`, `TST-063`, `TST-064`, `TST-065`, `TST-066`, `TST-067`, `TST-068`, `TST-069`, `TST-070`, `TST-071`, `TST-072`, `TST-073`, `TST-074`, `TST-075`, `TST-076`, `TST-077`, `TST-078`, `TST-079`, `TST-080`

### Orphan `@satisfies` IDs (0)
None.
