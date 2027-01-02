"use strict";

/**
 * @file app.js
 * @brief Reverse-proxy-ready, multi-device PWA status application for Eastron SDM Monitor.
 * @details Uses strictly relative same-origin endpoints (`./api/*`, `./sw.js`) with
 *          `credentials: "same-origin"` so nginx can terminate TLS and authentication at root
 *          or any subpath (REQ-069, REQ-077, REQ-120). Detects desktop, tablet (including
 *          iPadOS), and mobile/iPhone runtimes (REQ-121), renders a 270-degree pressure-gauge
 *          analog power dial with green/yellow/red arcs and sliding-window peak-hold (REQ-124, REQ-155), renders an
 *          interactive stacked historical consumption bar chart with variable window, scale
 *          switching, legend filtering, and brush/wheel/button zoom (REQ-125 to REQ-127), and
 *          manages Service Worker registration and RFC 8291/8292 Web Push subscriptions
 *          (REQ-110, REQ-122, REQ-123). Automatically detects browser light/dark
 *          `prefers-color-scheme` with reactive live updates and renders a conditional
 *          dark-theme fallback toggle (enabled by default) only when automatic detection is
 *          unavailable (REQ-128, REQ-129). A header theme slider (`Auto`, `Light`, `Dark`)
 *          persists its selection in `localStorage` and lets `Light`/`Dark` override detection
 *          while `Auto` keeps the automatic behavior (REQ-146 to REQ-151). The
 *          **Send Test Alert** control broadcasts the test notification to every
 *          subscriber and to the Pushover account (REQ-152, REQ-154).
 *          Complexity: O(buckets x devices) per chart render.
 * @satisfies DES-119 REQ-069 REQ-077 REQ-096 REQ-097 REQ-110 REQ-120 REQ-121 REQ-122 REQ-123 REQ-124 REQ-125 REQ-126 REQ-127 REQ-128 REQ-129 REQ-132 REQ-133 REQ-144 REQ-145 REQ-146 REQ-147 REQ-148 REQ-149 REQ-150 REQ-151 REQ-152 REQ-154 REQ-155
 */

const STATUS_URL = "./api/status";
const HISTORY_URL = "./api/history";
const PUSH_VAPID_URL = "./api/push/vapid-public-key";
const PUSH_SUBSCRIBE_URL = "./api/push/subscribe";
const PUSH_UNSUBSCRIBE_URL = "./api/push/unsubscribe";
const PUSH_TEST_URL = "./api/push/test";
const SW_URL = "./sw.js";

const POLL_INTERVAL_MS = 2000;
const CLOCK_INTERVAL_MS = 1000;
const HISTORY_REFRESH_MS = 30000;
const MIN_ZOOM_SPAN_SECONDS = 60;
const MAX_ZOOM_SPAN_SECONDS = 366 * 86400;
const ENERGY_MIN_PRESET_SECONDS = 3600;
const ENERGY_MINUTE_MAX_SPAN_SECONDS = 6 * 3600;
const ENERGY_HOUR_MAX_SPAN_SECONDS = 7 * 86400;
const ENERGY_DAY_MAX_SPAN_SECONDS = 90 * 86400;
const DEFAULT_THRESHOLD_WATTS = 3600;
const DEFAULT_PEAK_HOLD_SECONDS = 600;
const WARNING_MARGIN_RATIO = 0.8;
const GAUGE_START_DEG = -135;
const GAUGE_END_DEG = 135;
const GAUGE_SPAN_DEG = GAUGE_END_DEG - GAUGE_START_DEG;
const SVG_NS = "http://www.w3.org/2000/svg";
const IOS_DISMISS_STORAGE_KEY = "eastronsdm_ios_install_dismissed";
const THEME_FALLBACK_STORAGE_KEY = "eastronsdm_fallback_dark_theme";

/**
 * @brief `localStorage` key holding the header theme slider selection (REQ-150).
 * @details Stores `auto`, `light`, or `dark`; the inline pre-paint script of `index.html` reads the same
 *          literal key (REQ-151). Complexity: O(1). Side effects: none.
 * @satisfies REQ-150
 */
const THEME_SETTING_STORAGE_KEY = "eastronsdm_theme_mode";
const THEME_SETTING_ORDER = Object.freeze(["auto", "light", "dark"]);
const THEME_SLIDER_DRAG_THRESHOLD_PX = 6;

/**
 * @brief Theme-aware color palettes for PWA metadata, analog gauge SVGs, and stacked history charts (REQ-128).
 * @details Defines WCAG-AA dark and light palettes synchronized with CSS custom properties in `styles.css`.
 * @satisfies REQ-128
 */
const THEME_PALETTES = Object.freeze({
  dark: Object.freeze({
    metaThemeColor: "#0b1120",
    colorScheme: "dark",
    series: [
      "#38bdf8",
      "#a855f7",
      "#22c55e",
      "#f59e0b",
      "#f43f5e",
      "#14b8a6",
      "#eab308",
      "#818cf8",
    ],
    gauge: Object.freeze({
      bezelStops: ["#475569", "#1e293b", "#334155"],
      bezelStroke: "#64748b",
      dialStops: ["#1a2842", "#0c1425", "#050914"],
      dialStroke: "#0f172a",
      trackStroke: "#1e293b",
      zoneNormal: "#22c55e",
      zoneWarning: "#f59e0b",
      zoneAlert: "#ef4444",
      zoneUnavailable: "#94a3b8",
      tickMajor: "#e2e8f0",
      tickMinor: "#64748b",
      tickLabel: "#94a3b8",
      setpointFill: "#ef4444",
      setpointStroke: "#fee2e2",
      peakStroke: "#fb923c",
      needlePrimary: "#f8fafc",
      needleAccent: "#38bdf8",
      hubFill: "#334155",
      hubStroke: "#94a3b8",
      hubCenter: "#38bdf8",
      lcdFill: "#070c17",
      lcdStroke: "#243451",
      lcdPrimaryText: "#f8fafc",
      lcdSecondaryText: "#94a3b8",
    }),
    chart: Object.freeze({
      gridStroke: "#1e293b",
      axisText: "#94a3b8",
      selectedFill: "rgba(56, 189, 248, 0.14)",
      thresholdStroke: "#ef4444",
      thresholdLabel: "#f87171",
      brushFill: "rgba(56, 189, 248, 0.24)",
      brushStroke: "#38bdf8",
    }),
  }),
  light: Object.freeze({
    metaThemeColor: "#f1f5f9",
    colorScheme: "light",
    series: [
      "#0284c7",
      "#7c3aed",
      "#16a34a",
      "#d97706",
      "#e11d48",
      "#0d9488",
      "#ca8a04",
      "#4f46e5",
    ],
    gauge: Object.freeze({
      bezelStops: ["#e2e8f0", "#cbd5e1", "#94a3b8"],
      bezelStroke: "#94a3b8",
      dialStops: ["#ffffff", "#f8fafc", "#e2e8f0"],
      dialStroke: "#cbd5e1",
      trackStroke: "#e2e8f0",
      zoneNormal: "#16a34a",
      zoneWarning: "#d97706",
      zoneAlert: "#dc2626",
      zoneUnavailable: "#64748b",
      tickMajor: "#1e293b",
      tickMinor: "#94a3b8",
      tickLabel: "#475569",
      setpointFill: "#dc2626",
      setpointStroke: "#ffffff",
      peakStroke: "#ea580c",
      needlePrimary: "#0f172a",
      needleAccent: "#0284c7",
      hubFill: "#cbd5e1",
      hubStroke: "#475569",
      hubCenter: "#0284c7",
      lcdFill: "#f1f5f9",
      lcdStroke: "#cbd5e1",
      lcdPrimaryText: "#0f172a",
      lcdSecondaryText: "#475569",
    }),
    chart: Object.freeze({
      gridStroke: "#cbd5e1",
      axisText: "#475569",
      selectedFill: "rgba(2, 132, 199, 0.14)",
      thresholdStroke: "#dc2626",
      thresholdLabel: "#b91c1c",
      brushFill: "rgba(2, 132, 199, 0.2)",
      brushStroke: "#0284c7",
    }),
  }),
});

const elements = {
  metaThemeColor: document.getElementById("meta-theme-color"),
  metaColorScheme: document.getElementById("meta-color-scheme"),
  themeToggleWrap: document.getElementById("theme-toggle-wrap"),
  themeDarkToggle: document.getElementById("theme-dark-toggle"),
  themeModeSwitch: document.getElementById("theme-mode-switch"),
  themeModeAutoBtn: document.getElementById("theme-mode-auto"),
  themeModeLightBtn: document.getElementById("theme-mode-light"),
  themeModeDarkBtn: document.getElementById("theme-mode-dark"),
  connection: document.getElementById("connection"),
  deviceBadge: document.getElementById("device-badge"),
  headerAlertBadge: document.getElementById("header-alert-badge"),
  authBanner: document.getElementById("auth-banner"),
  authBannerText: document.getElementById("auth-banner-text"),
  authReloadBtn: document.getElementById("auth-reload-btn"),
  iosInstallBanner: document.getElementById("ios-install-banner"),
  iosInstallDismiss: document.getElementById("ios-install-dismiss"),
  dashboard: document.getElementById("dashboard"),
  mobileNav: document.getElementById("mobile-nav"),
  powerGauge: document.getElementById("power-gauge"),
  gaugeSubtitle: document.getElementById("gauge-subtitle"),
  gaugeResetPeak: document.getElementById("gauge-reset-peak"),
  kpiPower: document.getElementById("kpi-power"),
  kpiThreshold: document.getElementById("kpi-threshold"),
  kpiMargin: document.getElementById("kpi-margin"),
  kpiPeakLabel: document.getElementById("kpi-peak-label"),
  kpiPeak: document.getElementById("kpi-peak"),
  gaugeMeters: document.getElementById("gauge-meters"),
  alerting: document.getElementById("alerting-panel"),
  pushSubscriberCount: document.getElementById("push-subscriber-count"),
  pushStatusText: document.getElementById("push-status-text"),
  pushToggleBtn: document.getElementById("push-toggle-btn"),
  pushTestBtn: document.getElementById("push-test-btn"),
  pushIosGuide: document.getElementById("push-ios-guide"),
  pushIosGuideBtn: document.getElementById("push-ios-guide-btn"),
  pushFeedback: document.getElementById("push-feedback"),
  historySummary: document.getElementById("history-summary"),
  historyPresets: document.getElementById("history-presets"),
  historyPanPrev: document.getElementById("history-pan-prev"),
  historyPanNext: document.getElementById("history-pan-next"),
  historyLiveBtn: document.getElementById("history-live-btn"),
  metricEnergyBtn: document.getElementById("metric-energy"),
  metricPowerBtn: document.getElementById("metric-power"),
  scaleLinearBtn: document.getElementById("scale-linear"),
  scaleLogBtn: document.getElementById("scale-log"),
  historyBucket: document.getElementById("history-bucket"),
  zoomInBtn: document.getElementById("zoom-in"),
  zoomOutBtn: document.getElementById("zoom-out"),
  zoomResetBtn: document.getElementById("zoom-reset"),
  historyFromInput: document.getElementById("history-from"),
  historyToInput: document.getElementById("history-to"),
  historyApplyRangeBtn: document.getElementById("history-apply-range"),
  historyChart: document.getElementById("history-chart"),
  historyDetail: document.getElementById("history-detail"),
  historyTotals: document.getElementById("history-totals"),
  historyLegend: document.getElementById("history-legend"),
  application: document.getElementById("application-fields"),
  threads: document.getElementById("thread-rows"),
  clock: document.getElementById("clock"),
  cpuBar: document.getElementById("cpu-bar"),
  cpuText: document.getElementById("cpu-text"),
  cpuCount: document.getElementById("cpu-count"),
  loadAverage: document.getElementById("load-average"),
  memoryBar: document.getElementById("memory-bar"),
  memoryText: document.getElementById("memory-text"),
  systemError: document.getElementById("system-error"),
};

const appState = {
  systemSampledAt: "",
  theme: "dark",
  themeMode: "auto",
  themeSetting: "auto",
  deviceProfile: null,
  peakPowerWatts: 0,
  peakWindowSeconds: DEFAULT_PEAK_HOLD_SECONDS,
  peakSamples: [],
  peakResetEpoch: null,
  lastServerEpoch: null,
  lastPowerWatts: null,
  lastThresholdWatts: DEFAULT_THRESHOLD_WATTS,
  lastAlertState: null,
  lastProlongedState: null,
  lastAlerting: null,
  latestMeters: {},
  lastMetersView: null,
  activeTab: "dashboard",
  swRegistration: null,
  swControllerListenerBound: false,
  pushSubscription: null,
  vapidPublicKey: null,
  history: {
    windowSeconds: 86400,
    live: true,
    from: Math.floor(Date.now() / 1000) - 86400,
    to: Math.floor(Date.now() / 1000),
    metric: "power",
    scale: "linear",
    bucket: "auto",
    hiddenDevices: new Set(),
    data: null,
    selectedBucketIndex: null,
    lastFetchedAt: 0,
    loading: false,
  },
};

/**
 * @brief Return the SVG and metadata palette matching the requested theme (REQ-128).
 * @details Maps `"light"` to `THEME_PALETTES.light` and all other values to `THEME_PALETTES.dark`.
 *          Complexity: O(1). Side effects: none.
 * @param {string} [theme] Target theme name (`"light"` or `"dark"`, defaults to `appState.theme`).
 * @return {object} Immutable theme palette object.
 * @satisfies REQ-128
 */
function getThemePalette(theme) {
  const active = theme != null ? theme : appState.theme;
  return active === "light" ? THEME_PALETTES.light : THEME_PALETTES.dark;
}

/**
 * @brief Return the theme-synchronized series color for a zero-based meter index (REQ-128, REQ-133, REQ-145).
 * @details Centralizes meter color lookup on `getThemePalette(theme).series` so Dashboard sensor tiles,
 *          History stacked bars, History visible totals, and History legend share exact color parity across
 *          dark and light themes. Complexity: O(1). Side effects: none.
 * @param {number} index Zero-based meter index.
 * @param {string} [theme] Optional theme name (`"light"` or `"dark"`, defaults to `appState.theme`).
 * @return {string} CSS hex color string.
 * @satisfies REQ-128 REQ-133 REQ-145
 */
function getSeriesColor(index, theme) {
  const seriesPalette = getThemePalette(theme).series;
  const safeIndex = Math.max(0, Number(index) || 0);
  return seriesPalette[safeIndex % seriesPalette.length];
}

/**
 * @brief Detect browser `prefers-color-scheme` or resolve the conditional dark-theme fallback (REQ-128, REQ-129).
 * @details Treats automatic detection as available only when `matchMedia` executes without throwing
 *          and at least one of `(prefers-color-scheme: dark)` or `(prefers-color-scheme: light)`
 *          matches with `media !== "not all"`. When unavailable, enters manual fallback mode,
 *          reading `THEME_FALLBACK_STORAGE_KEY` from `localStorage` on a best-effort basis and
 *          defaulting to `"dark"` (dark flag enabled). Complexity: O(1). Side effects: none.
 * @param {object} [env] Optional `{ matchMedia, storage }` override for deterministic unit testing.
 * @return {{theme: string, mode: string, autoSupported: boolean}} Resolved theme state.
 * @satisfies REQ-128 REQ-129
 */
function detectThemePreference(env) {
  const source = env || {};
  const hasEnvMatchMedia = Object.prototype.hasOwnProperty.call(source, "matchMedia");
  const hasMatchMedia = hasEnvMatchMedia
    ? typeof source.matchMedia === "function"
    : typeof window !== "undefined" && typeof window.matchMedia === "function";

  if (hasMatchMedia) {
    try {
      const queryMedia = (query) => (hasEnvMatchMedia ? source.matchMedia(query) : window.matchMedia(query));
      const darkMql = queryMedia("(prefers-color-scheme: dark)");
      const lightMql = queryMedia("(prefers-color-scheme: light)");
      const darkMatches = Boolean(darkMql && darkMql.media !== "not all" && darkMql.matches === true);
      const lightMatches = Boolean(lightMql && lightMql.media !== "not all" && lightMql.matches === true);
      if (darkMatches || lightMatches) {
        return {
          theme: darkMatches ? "dark" : "light",
          mode: "auto",
          autoSupported: true,
        };
      }
    } catch {
      // Fall back to manual dark-theme toggle when matchMedia throws.
    }
  }

  let stored = null;
  try {
    const storage = Object.prototype.hasOwnProperty.call(source, "storage")
      ? source.storage
      : typeof localStorage !== "undefined"
        ? localStorage
        : null;
    if (storage && typeof storage.getItem === "function") {
      stored = storage.getItem(THEME_FALLBACK_STORAGE_KEY);
    }
  } catch {
    // Keep dark default when storage is unavailable or restricted.
  }

  const isLight = stored === "0" || stored === "false" || stored === "light";
  return {
    theme: isLight ? "light" : "dark",
    mode: "manual",
    autoSupported: false,
  };
}

/**
 * @brief Normalize a theme slider selection to `auto`, `light`, or `dark` (REQ-146, REQ-150).
 * @details Maps `light` and `dark` to themselves and every other value (including `null`,
 *          `undefined`, and unknown strings) to the default `auto`. Complexity: O(1). Side effects: none.
 * @param {*} setting Raw slider selection.
 * @return {string} Normalized slider selection.
 * @satisfies REQ-146 REQ-150
 */
function normalizeThemeSetting(setting) {
  return setting === "light" || setting === "dark" ? setting : "auto";
}

/**
 * @brief Resolve the Web Storage object backing the theme slider persistence (REQ-150).
 * @details Prefers the `storage` member of `env` when present, then the global `localStorage`,
 *          and returns `null` when neither exposes both `getItem` and `setItem`. Must be called
 *          inside a `try` block because reading the `localStorage` global throws under opaque
 *          origins. Complexity: O(1). Side effects: none.
 * @param {object} env Environment object (`{}` or an override).
 * @return {object|null} Storage object or `null`.
 * @satisfies REQ-150
 */
function resolveThemeStorage(env) {
  const storage = Object.prototype.hasOwnProperty.call(env, "storage")
    ? env.storage
    : typeof localStorage !== "undefined"
      ? localStorage
      : null;
  return storage && typeof storage.getItem === "function" && typeof storage.setItem === "function"
    ? storage
    : null;
}

/**
 * @brief Read the persisted theme slider selection from `localStorage` on a best-effort basis (REQ-150).
 * @details Reads `THEME_SETTING_STORAGE_KEY` and normalizes the value; a missing key, an invalid
 *          value, unavailable storage, or a throwing storage access all resolve to `auto`.
 *          Complexity: O(1). Side effects: none.
 * @param {object} [env] Optional `{ storage }` override for deterministic unit testing.
 * @return {string} Persisted slider selection or `auto`.
 * @satisfies REQ-150
 */
function readThemeSetting(env) {
  try {
    const storage = resolveThemeStorage(env || {});
    if (storage) {
      return normalizeThemeSetting(storage.getItem(THEME_SETTING_STORAGE_KEY));
    }
  } catch {
    // Keep the automatic default when storage is unavailable or restricted.
  }
  return "auto";
}

/**
 * @brief Persist a theme slider selection in `localStorage` on a best-effort basis (REQ-150).
 * @details Writes the normalized value to `THEME_SETTING_STORAGE_KEY` and swallows storage quota,
 *          privacy-mode, and access errors. Complexity: O(1). Side effects: one storage write when
 *          storage is reachable.
 * @param {string} setting Slider selection (`auto`, `light`, or `dark`).
 * @param {object} [env] Optional `{ storage }` override for deterministic unit testing.
 * @return {boolean} `true` when the write completed.
 * @satisfies REQ-150
 */
function persistThemeSetting(setting, env) {
  try {
    const storage = resolveThemeStorage(env || {});
    if (storage) {
      storage.setItem(THEME_SETTING_STORAGE_KEY, normalizeThemeSetting(setting));
      return true;
    }
  } catch {
    // Ignore storage quota / privacy mode errors.
  }
  return false;
}

/**
 * @brief Resolve the effective theme state from a theme slider selection (REQ-146, REQ-147, REQ-148, REQ-149).
 * @details `light` and `dark` force that theme in `manual` mode; `auto` delegates to
 *          `detectThemePreference(env)`, so automatic detection (REQ-128) and the conditional
 *          fallback (REQ-129) stay unchanged. `fallbackActive` is `true` only when the `auto`
 *          selection runs without detection and therefore shows the REQ-129 fallback flag.
 *          Complexity: O(1). Side effects: none.
 * @param {string} setting Raw slider selection.
 * @param {object} [env] Optional `{ matchMedia, storage }` override forwarded to `detectThemePreference`.
 * @return {{setting: string, theme: string, mode: string, autoSupported: boolean, fallbackActive: boolean}} Resolved theme state.
 * @satisfies REQ-146 REQ-147 REQ-148 REQ-149
 */
function resolveThemePreference(setting, env) {
  const normalized = normalizeThemeSetting(setting);
  const detected = detectThemePreference(env);
  if (normalized !== "auto") {
    return {
      setting: normalized,
      theme: normalized,
      mode: "manual",
      autoSupported: detected.autoSupported,
      fallbackActive: false,
    };
  }
  return {
    setting: "auto",
    theme: detected.theme,
    mode: detected.mode,
    autoSupported: detected.autoSupported,
    fallbackActive: detected.mode === "manual",
  };
}

/**
 * @brief List the header theme slider buttons with their selection values (REQ-146).
 * @details Pairs each `#theme-mode-*` button element with `auto`, `light`, or `dark` in display
 *          order; missing elements stay in the list as `null` and are skipped by the callers.
 *          Complexity: O(1). Side effects: none.
 * @return {Array<[object|null, string]>} Button element and selection pairs.
 * @satisfies REQ-146
 */
function themeSettingButtons() {
  return [
    [elements.themeModeAutoBtn, "auto"],
    [elements.themeModeLightBtn, "light"],
    [elements.themeModeDarkBtn, "dark"],
  ];
}

/**
 * @brief Map a horizontal pointer coordinate inside `#theme-mode-switch` to its segment value (REQ-146, REQ-148).
 * @details Divides the slider width into three equal horizontal thirds (`auto`, `light`, `dark`),
 *          clamping out-of-range coordinates to the nearest edge segment.
 *          Complexity: O(1). Side effects: none.
 * @param {number} clientX Pointer horizontal viewport coordinate in pixels.
 * @param {{left: number, width: number}|null|undefined} rect Bounding client rectangle of `#theme-mode-switch`.
 * @return {string|null} Matching setting (`"auto"`, `"light"`, or `"dark"`), or `null` when invalid.
 * @satisfies REQ-146 REQ-148
 */
function themeSettingForPointerX(clientX, rect) {
  if (
    !rect ||
    !Number.isFinite(clientX) ||
    !Number.isFinite(rect.left) ||
    !Number.isFinite(rect.width) ||
    rect.width <= 0
  ) {
    return null;
  }
  const ratio = (clientX - rect.left) / rect.width;
  if (ratio < 1 / 3) {
    return "auto";
  }
  if (ratio < 2 / 3) {
    return "light";
  }
  return "dark";
}

/**
 * @brief Resolve the next theme slider selection for a keyboard navigation key (REQ-146, REQ-148).
 * @details Steps across `["auto", "light", "dark"]` for `ArrowLeft`, `ArrowRight`, `Home`, and
 *          `End`, clamping at slider endpoints and returning `null` for unrelated keys.
 *          Complexity: O(1). Side effects: none.
 * @param {string} currentSetting Current normalized slider selection.
 * @param {string} key KeyboardEvent `key` value.
 * @return {string|null} Next theme setting or `null` when key is not handled.
 * @satisfies REQ-146 REQ-148
 */
function nextThemeSettingForKey(currentSetting, key) {
  const currentIndex = THEME_SETTING_ORDER.indexOf(normalizeThemeSetting(currentSetting));
  if (key === "ArrowLeft") {
    return THEME_SETTING_ORDER[Math.max(0, currentIndex - 1)];
  }
  if (key === "ArrowRight") {
    return THEME_SETTING_ORDER[Math.min(THEME_SETTING_ORDER.length - 1, currentIndex + 1)];
  }
  if (key === "Home") {
    return THEME_SETTING_ORDER[0];
  }
  if (key === "End") {
    return THEME_SETTING_ORDER[THEME_SETTING_ORDER.length - 1];
  }
  return null;
}

/**
 * @brief Highlight the theme slider button matching a selection (REQ-146).
 * @details Toggles the `active` class and the `aria-pressed` attribute of the three header slider
 *          buttons. Complexity: O(1). Side effects: mutates the slider button DOM state.
 * @param {string} setting Normalized slider selection.
 * @return {void} Nothing.
 * @satisfies REQ-146
 */
function syncThemeSettingUI(setting) {
  for (const [btn, candidate] of themeSettingButtons()) {
    if (!btn) {
      continue;
    }
    const active = candidate === setting;
    btn.className = `seg-btn${active ? " active" : ""}`;
    btn.setAttribute("aria-pressed", active ? "true" : "false");
  }
}

/**
 * @brief Apply the active theme to root attributes, PWA metadata, theme slider, fallback toggle visibility, and SVG views (REQ-128, REQ-129, REQ-146, REQ-148, REQ-149).
 * @details Sets `data-theme`, `data-theme-mode`, and `data-theme-setting` on `document.documentElement`,
 *          synchronizes `meta[name="theme-color"]` and `meta[name="color-scheme"]`, highlights the
 *          matching slider button, shows `#theme-toggle-wrap` only when `auto` runs without detection
 *          (the REQ-129 fallback), reflects dark state on `#theme-dark-toggle`, and re-renders the
 *          SVG power gauge and historical chart unless `options.rerender === false`. An absent
 *          `options.setting` keeps the current selection, or `auto` when the mode is `auto`.
 *          Complexity: O(1) plus SVG render cost. Side effects: mutates DOM and `appState`.
 * @param {string} theme Target theme (`"light"` or `"dark"`).
 * @param {string} [mode] Theme mode (`"auto"` or `"manual"`, defaults to `appState.themeMode`).
 * @param {object} [options] Optional `{ rerender, setting }` control flags.
 * @return {{theme: string, mode: string, setting: string, palette: object}} Applied theme snapshot.
 * @satisfies REQ-128 REQ-129 REQ-146 REQ-147 REQ-148 REQ-149
 */
function applyTheme(theme, mode, options) {
  const resolvedTheme = theme === "light" ? "light" : "dark";
  const resolvedMode = mode === "manual" || mode === "auto" ? mode : appState.themeMode;
  const opts = options || {};
  const palette = getThemePalette(resolvedTheme);
  const resolvedSetting = normalizeThemeSetting(
    Object.prototype.hasOwnProperty.call(opts, "setting")
      ? opts.setting
      : resolvedMode === "auto"
        ? "auto"
        : appState.themeSetting,
  );

  appState.theme = resolvedTheme;
  appState.themeMode = resolvedMode;
  appState.themeSetting = resolvedSetting;

  if (document.documentElement && typeof document.documentElement.setAttribute === "function") {
    document.documentElement.setAttribute("data-theme", resolvedTheme);
    document.documentElement.setAttribute("data-theme-mode", resolvedMode);
    document.documentElement.setAttribute("data-theme-setting", resolvedSetting);
  }
  if (elements.metaThemeColor && typeof elements.metaThemeColor.setAttribute === "function") {
    elements.metaThemeColor.setAttribute("content", palette.metaThemeColor);
  }
  if (elements.metaColorScheme && typeof elements.metaColorScheme.setAttribute === "function") {
    elements.metaColorScheme.setAttribute("content", palette.colorScheme);
  }
  syncThemeSettingUI(resolvedSetting);
  if (elements.themeToggleWrap) {
    elements.themeToggleWrap.hidden = !(resolvedSetting === "auto" && resolvedMode === "manual");
  }
  if (elements.themeDarkToggle) {
    elements.themeDarkToggle.checked = resolvedTheme === "dark";
  }

  if (opts.rerender !== false) {
    renderPowerGauge(appState.lastPowerWatts, appState.lastThresholdWatts, appState.lastAlerting);
    renderGaugeMeters(appState.lastMetersView);
    if (appState.history.data) {
      renderHistoryChart();
    }
  }
  return { theme: resolvedTheme, mode: resolvedMode, setting: resolvedSetting, palette };
}

/**
 * @brief Select a theme slider option: persist it, resolve the effective theme, and apply it (REQ-146, REQ-147, REQ-148, REQ-150).
 * @details Normalizes the selection, writes `THEME_SETTING_STORAGE_KEY` best-effort, resolves the
 *          theme through `resolveThemePreference()` so `auto` re-follows the current
 *          `prefers-color-scheme`, and delegates to `applyTheme()` with SVG re-rendering.
 *          Complexity: O(1) plus SVG render cost. Side effects: one storage write and a DOM theme update.
 * @param {string} setting Slider selection (`auto`, `light`, or `dark`).
 * @param {object} [env] Optional `{ matchMedia, storage }` override for deterministic unit testing.
 * @return {{theme: string, mode: string, setting: string, palette: object, persisted: boolean}} Applied theme snapshot.
 * @satisfies REQ-146 REQ-147 REQ-148 REQ-150
 */
function setThemeSetting(setting, env) {
  const normalized = normalizeThemeSetting(setting);
  const persisted = persistThemeSetting(normalized, env);
  const resolved = resolveThemePreference(normalized, env);
  const snapshot = applyTheme(resolved.theme, resolved.mode, { setting: resolved.setting });
  return { ...snapshot, persisted };
}

/**
 * @brief Initialize the theme slider from storage with automatic detection, reactive media listeners, or conditional dark-theme fallback (REQ-128, REQ-129, REQ-146, REQ-147, REQ-148, REQ-150).
 * @details Restores the slider selection via `readThemeSetting()`, resolves the initial state through
 *          `resolveThemePreference()`, applies root attributes and metadata prior to initial SVG
 *          rendering, and registers `change` listeners (with legacy `addListener` fallback) on
 *          `prefers-color-scheme` queries when automatic detection is available. The listeners only
 *          update the theme while the slider stays on `auto`; forced selections ignore them.
 *          Complexity: O(1). Side effects: updates DOM theme state and binds listeners.
 * @return {{setting: string, theme: string, mode: string, autoSupported: boolean, fallbackActive: boolean}} Initial theme state.
 * @satisfies REQ-128 REQ-129 REQ-146 REQ-147 REQ-148 REQ-150
 */
function initTheme() {
  const initial = resolveThemePreference(readThemeSetting());
  applyTheme(initial.theme, initial.mode, { rerender: false, setting: initial.setting });

  if (initial.autoSupported && typeof window !== "undefined" && typeof window.matchMedia === "function") {
    const handleChange = () => {
      if (appState.themeSetting !== "auto") {
        return;
      }
      const updated = resolveThemePreference("auto");
      if (updated.theme !== appState.theme || updated.mode !== appState.themeMode) {
        applyTheme(updated.theme, updated.mode, { setting: "auto" });
      }
    };
    const bindMediaListener = (query) => {
      try {
        const mql = window.matchMedia(query);
        if (!mql) {
          return;
        }
        if (typeof mql.addEventListener === "function") {
          mql.addEventListener("change", handleChange);
        } else if (typeof mql.addListener === "function") {
          mql.addListener(handleChange);
        }
      } catch {
        // Ignore listener registration errors on restricted runtimes.
      }
    };
    bindMediaListener("(prefers-color-scheme: dark)");
    bindMediaListener("(prefers-color-scheme: light)");
  }
  return initial;
}

/**
 * @brief Classify client device type, OS (including iPadOS), PWA standalone mode, orientation, and input mode (REQ-121).
 * @param {object} [env] Optional environment override for deterministic unit testing.
 * @return {object} Device profile `{ deviceType, os, standalone, orientation, inputMode, label }`.
 * @satisfies REQ-121
 */
function detectDeviceProfile(env) {
  const nav = typeof navigator !== "undefined" ? navigator : {};
  const win = typeof window !== "undefined" ? window : {};
  const source = env || {};
  const ua = String(source.userAgent != null ? source.userAgent : nav.userAgent || "");
  const platform = String(source.platform != null ? source.platform : nav.platform || "");
  const maxTouchPoints = Number(
    source.maxTouchPoints != null ? source.maxTouchPoints : nav.maxTouchPoints || 0,
  );
  const width = Number(source.innerWidth != null ? source.innerWidth : win.innerWidth || 1280);
  const height = Number(source.innerHeight != null ? source.innerHeight : win.innerHeight || 800);
  const safeQueryMatches = (query) => {
    if (typeof win.matchMedia !== "function") {
      return false;
    }
    try {
      const mql = win.matchMedia(query);
      return Boolean(mql && mql.matches);
    } catch {
      return false;
    }
  };
  const coarsePointer =
    source.coarsePointer != null
      ? Boolean(source.coarsePointer)
      : safeQueryMatches("(pointer: coarse)");
  const standalone =
    source.standalone != null
      ? Boolean(source.standalone)
      : Boolean(nav.standalone === true) || safeQueryMatches("(display-mode: standalone)");

  const isIPhoneOrPod = /iPhone|iPod/i.test(ua);
  const isIPad = /iPad/i.test(ua) || (/MacIntel/i.test(platform) && maxTouchPoints > 1);
  const isAndroid = /Android/i.test(ua);

  let os = "other";
  if (isIPhoneOrPod || isIPad) {
    os = "ios";
  } else if (isAndroid) {
    os = "android";
  } else if (/Macintosh|Mac OS X/i.test(ua)) {
    os = "macos";
  } else if (/Windows/i.test(ua)) {
    os = "windows";
  } else if (/Linux/i.test(ua)) {
    os = "linux";
  }

  let deviceType = "desktop";
  if (isIPhoneOrPod) {
    deviceType = "mobile";
  } else if (isIPad) {
    deviceType = "tablet";
  } else if (isAndroid) {
    deviceType = /Mobile/i.test(ua) ? "mobile" : "tablet";
  } else if (width <= 640 || (Math.min(width, height) <= 560 && (coarsePointer || maxTouchPoints > 0))) {
    deviceType = "mobile";
  } else if (width <= 1080 && (coarsePointer || maxTouchPoints > 0)) {
    deviceType = "tablet";
  }

  const orientation = width >= height ? "landscape" : "portrait";
  const inputMode = coarsePointer || maxTouchPoints > 0 ? "touch" : "pointer";

  const osLabelMap = {
    ios: deviceType === "tablet" ? "iPadOS" : "iPhone",
    android: deviceType === "tablet" ? "Android Tablet" : "Android",
    macos: "macOS",
    windows: "Windows",
    linux: "Linux",
    other: "Web",
  };
  const modeTag = standalone ? "PWA" : deviceType.charAt(0).toUpperCase() + deviceType.slice(1);
  const label = `${osLabelMap[os]} · ${modeTag}`;

  return { deviceType, os, standalone, orientation, inputMode, label };
}

/**
 * @brief Synchronize inline iOS Home-Screen install guidance controls inside `#push-controls` (REQ-110, REQ-122).
 * @details Shows the inline install steps and "How to Install" button exclusively when running
 *          in non-standalone iOS Safari so users see why Push is disabled even if the top banner
 *          was dismissed or scrolled out of view. Complexity: O(1).
 * @param {object} profile Output of `detectDeviceProfile`.
 * @satisfies REQ-110 REQ-122
 */
function syncIosInstallGuidance(profile) {
  const needsIosInstall = Boolean(profile && profile.os === "ios" && !profile.standalone);
  if (elements.pushIosGuide) {
    elements.pushIosGuide.hidden = !needsIosInstall;
  }
  if (elements.pushIosGuideBtn) {
    elements.pushIosGuideBtn.hidden = !needsIosInstall;
  }
}

/**
 * @brief Determine whether a client profile requires compact mobile portrait History chart geometry (REQ-121, REQ-125).
 * @details Returns `true` when `deviceType === "mobile"` and `orientation === "portrait"`.
 *          Complexity: O(1). Side effects: none.
 * @param {object|null|undefined} [profile] Device profile object (defaults to `appState.deviceProfile`).
 * @return {boolean} `true` for mobile portrait compact chart layout.
 * @satisfies REQ-121 REQ-125
 */
function isCompactHistoryProfile(profile) {
  const active = profile !== undefined ? profile : appState.deviceProfile;
  return Boolean(active && active.deviceType === "mobile" && active.orientation === "portrait");
}

/**
 * @brief Apply the detected device profile to `document.documentElement`, header badge, iOS install guides, and compact chart layout (REQ-121, REQ-122, REQ-125).
 * @param {object} profile Output of `detectDeviceProfile`.
 * @satisfies REQ-121 REQ-122 REQ-125
 */
function applyDeviceProfile(profile) {
  const prevCompact = isCompactHistoryProfile(appState.deviceProfile);
  appState.deviceProfile = profile;
  const nextCompact = isCompactHistoryProfile(profile);
  if (document.documentElement && typeof document.documentElement.setAttribute === "function") {
    document.documentElement.setAttribute("data-device", profile.deviceType);
    document.documentElement.setAttribute("data-os", profile.os);
    document.documentElement.setAttribute("data-standalone", String(profile.standalone));
    document.documentElement.setAttribute("data-orientation", profile.orientation);
  }
  if (elements.deviceBadge) {
    elements.deviceBadge.textContent = profile.label;
  }
  let dismissed = false;
  try {
    dismissed = typeof localStorage !== "undefined" && localStorage.getItem(IOS_DISMISS_STORAGE_KEY) === "1";
  } catch {
    // Keep default false when storage is unavailable.
  }
  if (elements.iosInstallBanner) {
    elements.iosInstallBanner.hidden = !(profile.os === "ios" && !profile.standalone && !dismissed);
  }
  syncIosInstallGuidance(profile);
  if (prevCompact !== nextCompact && appState.history.data) {
    renderHistoryChart();
  }
}

/**
 * @brief Round a power ceiling up to a clean pressure-gauge full-scale step (`>= 1.35 * threshold`) (REQ-124).
 * @param {number} thresholdWatts Alert threshold in Watts.
 * @return {number} Clean positive dial maximum in Watts.
 */
function computeGaugeMaxScale(thresholdWatts) {
  const safeThreshold = Number.isFinite(thresholdWatts) && thresholdWatts > 0
    ? thresholdWatts
    : DEFAULT_THRESHOLD_WATTS;
  const rawMax = safeThreshold * 1.35;
  let step = 500;
  if (rawMax > 15000) {
    step = 2500;
  } else if (rawMax > 6000) {
    step = 1000;
  } else if (rawMax <= 1200) {
    step = 200;
  }
  return Math.max(step * 2, Math.ceil(rawMax / step) * step);
}

/**
 * @brief Compute the complete geometric and semantic model of the 270-degree analog pressure gauge (REQ-124).
 * @param {number|null|undefined} watts Current combined active power in Watts.
 * @param {number|null|undefined} thresholdWatts Alert threshold in Watts.
 * @param {object} [options] Optional `{ peakWatts, warningRatio, alertState }`.
 * @return {object} Pure gauge model used by SVG rendering and deterministic unit tests.
 * @satisfies REQ-124
 */
function computeGaugeModel(watts, thresholdWatts, options) {
  const opts = options || {};
  const threshold = Number.isFinite(Number(thresholdWatts)) && Number(thresholdWatts) > 0
    ? Number(thresholdWatts)
    : DEFAULT_THRESHOLD_WATTS;
  const warningRatio =
    Number.isFinite(opts.warningRatio) && opts.warningRatio > 0 && opts.warningRatio < 1
      ? opts.warningRatio
      : WARNING_MARGIN_RATIO;
  const yellowStart = threshold * warningRatio;
  const maxScale = computeGaugeMaxScale(threshold);

  const valueToAngle = (value) => {
    const clamped = Math.max(0, Math.min(maxScale, value));
    return GAUGE_START_DEG + (clamped / maxScale) * GAUGE_SPAN_DEG;
  };

  const hasValue = watts != null && Number.isFinite(Number(watts));
  const numericWatts = hasValue ? Math.max(0, Number(watts)) : null;
  const overRange = hasValue && numericWatts > maxScale;
  const needleAngle = hasValue ? valueToAngle(numericWatts) : GAUGE_START_DEG;
  const percentOfThreshold = hasValue ? (numericWatts / threshold) * 100 : null;

  const peakWatts =
    opts.peakWatts != null && Number.isFinite(Number(opts.peakWatts)) && Number(opts.peakWatts) > 0
      ? Number(opts.peakWatts)
      : null;
  const peakAngle = peakWatts != null ? valueToAngle(peakWatts) : null;

  let zone = "unavailable";
  if (hasValue) {
    if (numericWatts >= threshold || opts.alertState === "armed") {
      zone = "alert";
    } else if (numericWatts >= yellowStart || opts.alertState === "arming") {
      zone = "warning";
    } else {
      zone = "normal";
    }
  }

  const majorCount = 6;
  const minorPerMajor = 4;
  const ticks = [];
  for (let i = 0; i <= majorCount * minorPerMajor; i += 1) {
    const ratio = i / (majorCount * minorPerMajor);
    const value = ratio * maxScale;
    const isMajor = i % minorPerMajor === 0;
    const label = maxScale >= 2000
      ? `${(value / 1000).toFixed(value % 1000 === 0 ? 0 : 1)}k`
      : String(Math.round(value));
    ticks.push({
      value,
      angle: GAUGE_START_DEG + ratio * GAUGE_SPAN_DEG,
      major: isMajor,
      label: isMajor ? label : "",
    });
  }

  return {
    watts: numericWatts,
    thresholdWatts: threshold,
    yellowStartWatts: yellowStart,
    maxScaleWatts: maxScale,
    startAngle: GAUGE_START_DEG,
    endAngle: GAUGE_END_DEG,
    yellowStartAngle: valueToAngle(yellowStart),
    thresholdAngle: valueToAngle(threshold),
    needleAngle,
    peakWatts,
    peakAngle,
    zone,
    overRange,
    percentOfThreshold,
    ticks,
  };
}

/**
 * @brief Convert polar coordinates (0 deg = 12 o'clock, clockwise positive) to SVG Cartesian coordinates.
 * @param {number} cx Center X.
 * @param {number} cy Center Y.
 * @param {number} radius Circle radius.
 * @param {number} angleDeg Angle in degrees.
 * @return {{x: number, y: number}} Point coordinates.
 */
function polarToCartesian(cx, cy, radius, angleDeg) {
  const radians = ((angleDeg - 90) * Math.PI) / 180;
  return {
    x: cx + radius * Math.cos(radians),
    y: cy + radius * Math.sin(radians),
  };
}

/**
 * @brief Build an SVG arc path string between two angles in degrees.
 * @param {number} cx Center X.
 * @param {number} cy Center Y.
 * @param {number} radius Arc radius.
 * @param {number} startDeg Start angle in degrees.
 * @param {number} endDeg End angle in degrees.
 * @return {string} SVG path `d` attribute.
 */
function describeArc(cx, cy, radius, startDeg, endDeg) {
  const start = polarToCartesian(cx, cy, radius, startDeg);
  const end = polarToCartesian(cx, cy, radius, endDeg);
  const largeArc = endDeg - startDeg > 180 ? 1 : 0;
  return `M ${start.x.toFixed(2)} ${start.y.toFixed(2)} A ${radius} ${radius} 0 ${largeArc} 1 ${end.x.toFixed(2)} ${end.y.toFixed(2)}`;
}

/**
 * @brief Create an SVG element safely with attributes in both real browsers and DOM stubs.
 * @param {string} tag SVG element tag name.
 * @param {object} [attrs] Map of attributes to apply.
 * @param {string} [text] Optional text content.
 * @return {object} Created SVG element.
 */
function createSvgEl(tag, attrs, text) {
  const el =
    typeof document.createElementNS === "function"
      ? document.createElementNS(SVG_NS, tag)
      : document.createElement(tag);
  if (attrs && typeof el.setAttribute === "function") {
    for (const [key, value] of Object.entries(attrs)) {
      el.setAttribute(key, String(value));
    }
  }
  if (text != null) {
    el.textContent = String(text);
  }
  return el;
}

/**
 * @brief Format power in Watts or Kilowatts cleanly.
 * @param {number|null|undefined} watts Power in Watts.
 * @return {string} Formatted text or em-dash.
 */
function formatPower(watts) {
  if (watts == null || !Number.isFinite(Number(watts))) {
    return "—";
  }
  const value = Number(watts);
  if (value >= 10000) {
    return `${(value / 1000).toFixed(2)} kW`;
  }
  return `${Math.round(value).toLocaleString()} W`;
}

/**
 * @brief Format energy in Watt-hours or Kilowatt-hours cleanly.
 * @param {number|null|undefined} wh Energy in Wh.
 * @return {string} Formatted text or em-dash.
 */
function formatEnergy(wh) {
  if (wh == null || !Number.isFinite(Number(wh))) {
    return "—";
  }
  const value = Number(wh);
  if (value >= 1000) {
    return `${(value / 1000).toFixed(2)} kWh`;
  }
  return `${value.toFixed(value < 10 ? 2 : 1)} Wh`;
}

/**
 * @brief Parse configured sliding peak-hold window duration in seconds from `/api/status` application object (REQ-155).
 * @param {object|null|undefined} application Application object from `/api/status`.
 * @return {number} Positive integer window duration in seconds (default `600`).
 * @satisfies REQ-124 REQ-155
 */
function parsePeakHoldSeconds(application) {
  const candidates = [
    application &&
      application.configuration &&
      application.configuration.capture &&
      application.configuration.capture["peak-hold-seconds"],
    application && application.peak_power && application.peak_power.window_seconds,
  ];
  for (const raw of candidates) {
    const parsed = Number(raw);
    if (Number.isInteger(parsed) && parsed > 0) {
      return parsed;
    }
  }
  return DEFAULT_PEAK_HOLD_SECONDS;
}

/**
 * @brief Format a peak-hold lookback duration concisely for dashboard labels (REQ-124, REQ-155).
 * @param {number} seconds Positive window duration in seconds.
 * @return {string} Compact label such as `"10m"`, `"45s"`, `"1m 30s"`, or `"1h"`.
 * @satisfies REQ-124 REQ-155
 */
function formatPeakWindowLabel(seconds) {
  const total = Number.isInteger(Number(seconds)) && Number(seconds) > 0
    ? Number(seconds)
    : DEFAULT_PEAK_HOLD_SECONDS;
  if (total < 60) {
    return `${total}s`;
  }
  if (total < 3600) {
    const mins = Math.floor(total / 60);
    const secs = total % 60;
    return secs === 0 ? `${mins}m` : `${mins}m ${secs}s`;
  }
  const hours = Math.floor(total / 3600);
  const mins = Math.floor((total % 3600) / 60);
  return mins === 0 ? `${hours}h` : `${hours}h ${mins}m`;
}

/**
 * @brief Retain only peak-hold samples inside the active sliding window and at/after any reset watermark (REQ-124).
 * @param {Array<{epoch: number, watts: number}>} samples Existing tracked samples.
 * @param {number} nowEpoch Current server epoch seconds.
 * @param {number} windowSeconds Sliding lookback window in seconds.
 * @param {number|null|undefined} resetEpoch Optional client-side Reset Peak epoch watermark.
 * @return {Array<{epoch: number, watts: number}>} Pruned sample list.
 * @satisfies REQ-124
 */
function prunePeakSamples(samples, nowEpoch, windowSeconds, resetEpoch) {
  const windowStart = nowEpoch - windowSeconds;
  const minEpoch = resetEpoch != null && Number.isFinite(Number(resetEpoch))
    ? Math.max(windowStart, Number(resetEpoch))
    : windowStart;
  return (Array.isArray(samples) ? samples : []).filter(
    (entry) =>
      entry &&
      Number.isFinite(Number(entry.epoch)) &&
      Number.isFinite(Number(entry.watts)) &&
      Number(entry.watts) >= 0 &&
      Number(entry.epoch) >= minEpoch,
  );
}

/**
 * @brief Update sliding-window peak-hold state using server epoch time and backend `peak_power` (REQ-124, REQ-155).
 * @param {number|null|undefined} watts Live combined active power in Watts.
 * @param {number} nowEpoch Current server epoch seconds.
 * @param {number} windowSeconds Effective sliding lookback window in seconds.
 * @param {object|null|undefined} backendPeak Optional `application.peak_power` object from `/api/status`.
 * @return {number} Effective peak power in Watts within the window (`0` when empty/unavailable).
 * @satisfies REQ-124 REQ-155
 */
function updatePeakHold(watts, nowEpoch, windowSeconds, backendPeak) {
  const effectiveWindow = Number.isInteger(Number(windowSeconds)) && Number(windowSeconds) > 0
    ? Number(windowSeconds)
    : DEFAULT_PEAK_HOLD_SECONDS;
  appState.peakWindowSeconds = effectiveWindow;
  appState.lastServerEpoch = nowEpoch;

  const windowStart = nowEpoch - effectiveWindow;
  if (appState.peakResetEpoch != null && appState.peakResetEpoch < windowStart) {
    appState.peakResetEpoch = null;
  }

  const samples = prunePeakSamples(appState.peakSamples, nowEpoch, effectiveWindow, appState.peakResetEpoch);
  if (watts != null && Number.isFinite(Number(watts))) {
    samples.push({ epoch: nowEpoch, watts: Math.max(0, Number(watts)) });
  }
  appState.peakSamples = samples;

  let peakWatts = 0;
  for (const entry of samples) {
    if (entry.watts > peakWatts) {
      peakWatts = entry.watts;
    }
  }

  if (
    backendPeak &&
    backendPeak.watts != null &&
    Number.isFinite(Number(backendPeak.watts)) &&
    backendPeak.epoch != null &&
    Number.isFinite(Number(backendPeak.epoch))
  ) {
    const backendEpoch = Number(backendPeak.epoch);
    const backendWatts = Math.max(0, Number(backendPeak.watts));
    const afterReset = appState.peakResetEpoch == null || backendEpoch > appState.peakResetEpoch;
    if (afterReset && backendEpoch >= windowStart && backendEpoch <= nowEpoch + 5 && backendWatts > peakWatts) {
      peakWatts = backendWatts;
    }
  }

  appState.peakPowerWatts = peakWatts;
  return peakWatts;
}

/**
 * @brief Synchronize gauge subtitle, Reset Peak tooltip, and Peak Hold KPI label with the configured window (REQ-124, REQ-155).
 * @param {number} windowSeconds Effective sliding lookback window in seconds.
 * @satisfies REQ-124 REQ-155
 */
function syncPeakWindowLabels(windowSeconds) {
  const label = formatPeakWindowLabel(windowSeconds);
  if (elements.kpiPeakLabel) {
    elements.kpiPeakLabel.textContent = `Peak Hold (${label})`;
  }
  if (elements.gaugeSubtitle) {
    elements.gaugeSubtitle.textContent = `Pressure-gauge dial with 80% warning margin, alert setpoint & ${label} peak hold`;
  }
  if (elements.gaugeResetPeak && typeof elements.gaugeResetPeak.setAttribute === "function") {
    elements.gaugeResetPeak.setAttribute("title", `Reset ${label} peak-hold needle`);
  }
}

/**
 * @brief Render the precision SVG 270-degree analog pressure-gauge power dial (REQ-124).
 * @param {number|null} watts Combined active power in Watts.
 * @param {number} thresholdWatts Alert threshold in Watts.
 * @param {object|null} alerting Current alerting snapshot.
 * @satisfies REQ-124
 */
function renderPowerGauge(watts, thresholdWatts, alerting) {
  syncPeakWindowLabels(appState.peakWindowSeconds);
  const model = computeGaugeModel(watts, thresholdWatts, {
    peakWatts: appState.peakPowerWatts > 0 ? appState.peakPowerWatts : null,
    alertState: alerting ? alerting.state : null,
  });

  if (elements.kpiPower) {
    elements.kpiPower.textContent = formatPower(model.watts);
  }
  if (elements.kpiThreshold) {
    elements.kpiThreshold.textContent = formatPower(model.thresholdWatts);
  }
  if (elements.kpiMargin) {
    elements.kpiMargin.textContent = `${formatPower(model.yellowStartWatts)} (80%)`;
  }
  if (elements.kpiPeak) {
    elements.kpiPeak.textContent = formatPower(model.peakWatts);
  }

  if (!elements.powerGauge) {
    return model;
  }

  const cx = 160;
  const cy = 156;
  const arcRadius = 114;
  const gPalette = getThemePalette().gauge;
  const svg = createSvgEl("svg", {
    class: "gauge-svg",
    viewBox: "0 0 320 294",
    role: "img",
    "aria-label": `Active power gauge: ${formatPower(model.watts)} of ${formatPower(model.thresholdWatts)} threshold`,
  });

  const defs = createSvgEl("defs");
  const bezelGrad = createSvgEl("linearGradient", { id: "gBezel", x1: "0", y1: "0", x2: "0", y2: "1" });
  bezelGrad.append(
    createSvgEl("stop", { offset: "0%", "stop-color": gPalette.bezelStops[0] }),
    createSvgEl("stop", { offset: "50%", "stop-color": gPalette.bezelStops[1] }),
    createSvgEl("stop", { offset: "100%", "stop-color": gPalette.bezelStops[2] }),
  );
  const dialGrad = createSvgEl("radialGradient", { id: "gDial", cx: "50%", cy: "45%", r: "56%" });
  dialGrad.append(
    createSvgEl("stop", { offset: "0%", "stop-color": gPalette.dialStops[0] }),
    createSvgEl("stop", { offset: "78%", "stop-color": gPalette.dialStops[1] }),
    createSvgEl("stop", { offset: "100%", "stop-color": gPalette.dialStops[2] }),
  );
  defs.append(bezelGrad, dialGrad);
  svg.appendChild(defs);

  // Metallic bezel & dial face
  svg.appendChild(createSvgEl("circle", { cx, cy, r: 146, fill: "url(#gBezel)", stroke: gPalette.bezelStroke, "stroke-width": 2 }));
  svg.appendChild(createSvgEl("circle", { cx, cy, r: 136, fill: "url(#gDial)", stroke: gPalette.dialStroke, "stroke-width": 2 }));

  // Background track
  svg.appendChild(createSvgEl("path", {
    d: describeArc(cx, cy, arcRadius, model.startAngle, model.endAngle),
    fill: "none",
    stroke: gPalette.trackStroke,
    "stroke-width": 16,
    "stroke-linecap": "round",
  }));

  // Green normal arc
  svg.appendChild(createSvgEl("path", {
    d: describeArc(cx, cy, arcRadius, model.startAngle, model.yellowStartAngle),
    fill: "none",
    stroke: gPalette.zoneNormal,
    "stroke-width": 13,
    "stroke-linecap": "butt",
    "data-zone": "normal",
  }));

  // Yellow warning margin arc (80%..100% of threshold)
  svg.appendChild(createSvgEl("path", {
    d: describeArc(cx, cy, arcRadius, model.yellowStartAngle, model.thresholdAngle),
    fill: "none",
    stroke: gPalette.zoneWarning,
    "stroke-width": 13,
    "stroke-linecap": "butt",
    "data-zone": "warning",
  }));

  // Red alert zone arc (100%..maxScale)
  svg.appendChild(createSvgEl("path", {
    d: describeArc(cx, cy, arcRadius, model.thresholdAngle, model.endAngle),
    fill: "none",
    stroke: gPalette.zoneAlert,
    "stroke-width": 13,
    "stroke-linecap": "butt",
    "data-zone": "alert",
  }));

  // Graduated ticks and labels
  const tickGroup = createSvgEl("g");
  for (const tick of model.ticks) {
    const outer = polarToCartesian(cx, cy, arcRadius - 10, tick.angle);
    const inner = polarToCartesian(cx, cy, tick.major ? arcRadius - 22 : arcRadius - 16, tick.angle);
    tickGroup.appendChild(createSvgEl("line", {
      x1: outer.x.toFixed(1),
      y1: outer.y.toFixed(1),
      x2: inner.x.toFixed(1),
      y2: inner.y.toFixed(1),
      stroke: tick.major ? gPalette.tickMajor : gPalette.tickMinor,
      "stroke-width": tick.major ? 2.2 : 1.2,
      "stroke-linecap": "round",
    }));
    if (tick.major) {
      const labelPos = polarToCartesian(cx, cy, arcRadius - 35, tick.angle);
      tickGroup.appendChild(createSvgEl("text", {
        x: labelPos.x.toFixed(1),
        y: (labelPos.y + 4).toFixed(1),
        fill: gPalette.tickLabel,
        "font-size": "10.5",
        "font-weight": "600",
        "text-anchor": "middle",
      }, tick.label));
    }
  }
  svg.appendChild(tickGroup);

  // Red alert threshold setpoint triangle marker
  const markerTip = polarToCartesian(cx, cy, arcRadius + 2, model.thresholdAngle);
  const markerLeft = polarToCartesian(cx, cy, arcRadius + 16, model.thresholdAngle - 4.5);
  const markerRight = polarToCartesian(cx, cy, arcRadius + 16, model.thresholdAngle + 4.5);
  svg.appendChild(createSvgEl("polygon", {
    points: `${markerTip.x.toFixed(1)},${markerTip.y.toFixed(1)} ${markerLeft.x.toFixed(1)},${markerLeft.y.toFixed(1)} ${markerRight.x.toFixed(1)},${markerRight.y.toFixed(1)}`,
    fill: gPalette.setpointFill,
    stroke: gPalette.setpointStroke,
    "stroke-width": "0.8",
    "data-setpoint": String(model.thresholdWatts),
  }));

  // Peak-hold secondary needle
  if (model.peakAngle != null) {
    const peakGroup = createSvgEl("g", {
      transform: `rotate(${model.peakAngle.toFixed(2)} ${cx} ${cy})`,
      "data-peak-needle": "true",
    });
    peakGroup.appendChild(createSvgEl("line", {
      x1: cx,
      y1: cy,
      x2: cx,
      y2: cy - (arcRadius - 8),
      stroke: gPalette.peakStroke,
      "stroke-width": 2,
      "stroke-dasharray": "4 3",
      opacity: "0.85",
    }));
    peakGroup.appendChild(createSvgEl("circle", {
      cx,
      cy: cy - (arcRadius - 8),
      r: 3.5,
      fill: gPalette.peakStroke,
    }));
    svg.appendChild(peakGroup);
  }

  // Primary animated pressure-gauge needle
  const needleGroup = createSvgEl("g", {
    class: "gauge-needle-group",
    transform: `rotate(${model.needleAngle.toFixed(2)} ${cx} ${cy})`,
    "data-needle-angle": model.needleAngle.toFixed(1),
  });
  needleGroup.appendChild(createSvgEl("polygon", {
    points: `${cx - 4.5},${cy + 22} ${cx},${cy - (arcRadius - 12)} ${cx + 4.5},${cy + 22} ${cx},${cy + 30}`,
    fill: gPalette.needlePrimary,
  }));
  needleGroup.appendChild(createSvgEl("polygon", {
    points: `${cx},${cy - (arcRadius - 12)} ${cx + 4.5},${cy + 22} ${cx},${cy + 30}`,
    fill: gPalette.needleAccent,
    opacity: "0.45",
  }));
  svg.appendChild(needleGroup);

  // Center metallic hub
  svg.appendChild(createSvgEl("circle", { cx, cy, r: 14, fill: gPalette.hubFill, stroke: gPalette.hubStroke, "stroke-width": 2.5 }));
  svg.appendChild(createSvgEl("circle", { cx, cy, r: 5.5, fill: gPalette.hubCenter }));

  // Digital LCD readout inset
  svg.appendChild(createSvgEl("rect", {
    x: 84,
    y: 204,
    width: 152,
    height: 76,
    rx: 10,
    fill: gPalette.lcdFill,
    stroke: gPalette.lcdStroke,
    "stroke-width": 1.5,
  }));

  const zoneColorMap = {
    normal: gPalette.zoneNormal,
    warning: gPalette.zoneWarning,
    alert: gPalette.zoneAlert,
    unavailable: gPalette.zoneUnavailable,
  };
  const zoneTextMap = {
    normal: "NORMAL",
    warning: "PRE-ALARM",
    alert: model.overRange ? "OVER RANGE" : "ALERT",
    unavailable: "WAITING",
  };
  const zoneColor = zoneColorMap[model.zone] || gPalette.zoneUnavailable;

  svg.appendChild(createSvgEl("text", {
    x: cx,
    y: 232,
    fill: gPalette.lcdPrimaryText,
    "font-size": "21",
    "font-weight": "700",
    "text-anchor": "middle",
  }, formatPower(model.watts)));

  const pctText = model.percentOfThreshold == null
    ? `Limit ${model.thresholdWatts} W`
    : `${model.percentOfThreshold.toFixed(0)}% of ${model.thresholdWatts} W`;
  svg.appendChild(createSvgEl("text", {
    x: cx,
    y: 250,
    fill: gPalette.lcdSecondaryText,
    "font-size": "11",
    "font-weight": "600",
    "text-anchor": "middle",
  }, pctText));

  svg.appendChild(createSvgEl("text", {
    x: cx,
    y: 270,
    fill: zoneColor,
    "font-size": "11.5",
    "font-weight": "700",
    "letter-spacing": "0.08em",
    "text-anchor": "middle",
    class: model.overRange ? "gauge-over-range" : "",
  }, zoneTextMap[model.zone]));

  elements.powerGauge.replaceChildren(svg);
  return model;
}

/**
 * @brief Compute a zoomed `[from, to]` epoch window anchored at `anchorRatio` (REQ-127).
 * @param {number} from Current start epoch seconds.
 * @param {number} to Current end epoch seconds.
 * @param {number} factor Zoom scale (`< 1` zooms in, `> 1` zooms out).
 * @param {number} [anchorRatio] Anchor position in `[0, 1]` (default `0.5`).
 * @param {number} [minSpan] Minimum allowed window width in seconds (default `60`).
 * @return {{from: number, to: number}} Clamped zoomed bounds.
 * @satisfies REQ-127
 */
function computeZoomWindow(from, to, factor, anchorRatio, minSpan) {
  const safeMin = minSpan || MIN_ZOOM_SPAN_SECONDS;
  const span = Math.max(safeMin, to - from);
  const ratio = anchorRatio == null ? 0.5 : Math.max(0, Math.min(1, anchorRatio));
  const nextSpan = Math.round(
    Math.max(safeMin, Math.min(MAX_ZOOM_SPAN_SECONDS, span * factor)),
  );
  const anchor = from + span * ratio;
  const nextFrom = Math.round(anchor - nextSpan * ratio);
  return { from: nextFrom, to: nextFrom + nextSpan };
}

/**
 * @brief Resolve the fixed Energy (Wh) bucket parameter for a history window span (REQ-126, REQ-144).
 * @details Maps `<= 6h` (`21600s`) to `"60"` (1 min), `> 6h..7d` (`<= 604800s`) to `"3600"` (1 hour),
 *          `> 7d..90d` (`<= 7776000s`) to `"86400"` (1 day), and `> 90d` to `"month"` (1 UTC calendar month).
 *          Complexity: O(1). Side effects: none.
 * @param {number} spanSeconds Active chart window span in seconds.
 * @return {string} Fixed `/api/history` `bucket` query value (`"60"`, `"3600"`, `"86400"`, or `"month"`).
 * @satisfies REQ-126 REQ-144
 */
function resolveEnergyBucket(spanSeconds) {
  const span = Math.max(0, Number(spanSeconds) || 0);
  if (span <= ENERGY_MINUTE_MAX_SPAN_SECONDS) {
    return "60";
  }
  if (span <= ENERGY_HOUR_MAX_SPAN_SECONDS) {
    return "3600";
  }
  if (span <= ENERGY_DAY_MAX_SPAN_SECONDS) {
    return "86400";
  }
  return "month";
}

/**
 * @brief Format an epoch timestamp for X-axis labels adapted to the window span and bucket unit.
 * @param {number} epoch UTC epoch seconds.
 * @param {number} spanSeconds Total chart span in seconds.
 * @param {string} [bucketUnit] Optional bucket unit (`"month"` or `"seconds"`).
 * @return {string} Compact label.
 */
function formatAxisTime(epoch, spanSeconds, bucketUnit) {
  const date = new Date(epoch * 1000);
  const pad = (v) => String(v).padStart(2, "0");
  if (bucketUnit === "month") {
    return `${date.getUTCFullYear()}-${pad(date.getUTCMonth() + 1)}`;
  }
  if (spanSeconds <= 86400) {
    return `${pad(date.getHours())}:${pad(date.getMinutes())}`;
  }
  if (spanSeconds <= 14 * 86400) {
    return `${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:00`;
  }
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/**
 * @brief Resolve the display name for a meter device, preferring its configured label over raw ID (REQ-096, REQ-132).
 * @details Returns the trimmed `dev.label` when present and non-empty; otherwise falls back to `dev.id`.
 *          Complexity: O(1). Side effects: none.
 * @param {object|null|undefined} dev Device object carrying `id` and optional `label`.
 * @return {string} Human-readable device display name.
 * @satisfies REQ-096 REQ-132
 */
function deviceDisplayName(dev) {
  if (!dev) {
    return "";
  }
  const label = typeof dev.label === "string" ? dev.label.trim() : "";
  return label.length > 0 ? label : String(dev.id || "");
}

/**
 * @brief Compute the stacked bar chart geometry and Y-axis scaling for Energy or Power (REQ-115, REQ-125, REQ-126, REQ-132, REQ-133).
 * @details Resolves each meter display name by preferring live `deviceLabels` from `/api/status`
 *          when the meter ID is present (clearing stale `/api/history` labels if explicitly removed),
 *          falling back to `/api/history` `dev.label` only for meters absent from `deviceLabels`,
 *          and finally falling back to `dev.id`. Supports `compact` mobile portrait viewBox geometry
 *          and anchors edge X-axis ticks cleanly so labels never clip. Complexity: O(devices * buckets).
 * @param {object|null} historyData JSON payload returned by `GET /api/history`.
 * @param {object} options `{ metric, scale, hiddenDevices, thresholdWatts, theme, live, liveDevicePower, deviceLabels, compact }`.
 * @return {object} Pure chart layout model for SVG rendering and unit testing.
 * @satisfies REQ-115 REQ-121 REQ-125 REQ-126 REQ-132 REQ-133
 */
function computeChartModel(historyData, options) {
  const opts = options || {};
  const metric = opts.metric === "power" ? "power" : "energy";
  const scale = opts.scale === "log" ? "log" : "linear";
  const compact = Boolean(opts.compact);
  const hidden =
    opts.hiddenDevices && typeof opts.hiddenDevices.has === "function"
      ? opts.hiddenDevices
      : new Set();
  const thresholdWatts = Number(opts.thresholdWatts) || DEFAULT_THRESHOLD_WATTS;
  const isLive = Boolean(opts.live);
  const liveDevicePower = opts.liveDevicePower && typeof opts.liveDevicePower === "object"
    ? opts.liveDevicePower
    : {};
  const deviceLabels = opts.deviceLabels && typeof opts.deviceLabels === "object"
    ? opts.deviceLabels
    : {};

  const width = compact ? 460 : 920;
  const height = compact ? 260 : 286;
  const padLeft = compact ? 54 : 64;
  const padRight = compact ? 14 : 18;
  const padTop = compact ? 14 : 18;
  const padBottom = compact ? 34 : 38;
  const maxXTicks = compact ? 4 : 6;
  const plotW = width - padLeft - padRight;
  const plotH = height - padTop - padBottom;

  const rawDevices = historyData && Array.isArray(historyData.devices) ? historyData.devices : [];
  const rawBuckets = historyData && Array.isArray(historyData.buckets) ? historyData.buckets : [];

  const devices = rawDevices.map((dev, index) => {
    const hasLiveLabel = Object.prototype.hasOwnProperty.call(deviceLabels, dev.id);
    const rawLabel = hasLiveLabel
      ? (typeof deviceLabels[dev.id] === "string" && deviceLabels[dev.id].trim()
        ? deviceLabels[dev.id].trim()
        : null)
      : (typeof dev.label === "string" && dev.label.trim()
        ? dev.label.trim()
        : null);
    let latestBucketEnergyWh = null;
    let latestBucketPowerW = null;
    let windowEnergyWh = 0;
    for (const bucket of rawBuckets) {
      const stats = bucket && bucket.by_device ? bucket.by_device[dev.id] : null;
      if (!stats) {
        continue;
      }
      const bucketEnergy = Math.max(0, Number(stats.energy_wh) || 0);
      const bucketPower = Math.max(0, Number(stats.avg_power_w) || 0);
      const samples = Number(stats.samples) || 0;
      windowEnergyWh += bucketEnergy;
      if (samples > 0 || bucketEnergy > 0 || bucketPower > 0) {
        latestBucketEnergyWh = bucketEnergy;
        latestBucketPowerW = bucketPower;
      }
    }
    const livePowerRaw = liveDevicePower[dev.id];
    const hasLivePower = isLive && livePowerRaw != null && Number.isFinite(Number(livePowerRaw));
    const latestPowerW = hasLivePower ? Number(livePowerRaw) : latestBucketPowerW;

    return {
      id: dev.id,
      label: rawLabel,
      displayName: rawLabel || dev.id,
      color: getSeriesColor(index, opts.theme),
      hidden: hidden.has(dev.id),
      totalEnergyWh: Number(dev.total_energy_wh) || 0,
      windowEnergyWh,
      latestPowerW,
      latestEnergyWh: latestBucketEnergyWh,
    };
  });
  const visibleDevices = devices.filter((dev) => !dev.hidden);
  const visibleDeviceTotals = visibleDevices.map((dev) => ({
    id: dev.id,
    displayName: dev.displayName,
    color: dev.color,
    energyWh: dev.windowEnergyWh,
  }));

  let maxTotal = 0;
  let visibleEnergyTotal = 0;
  const bars = rawBuckets.map((bucket, idx) => {
    const byDevice = bucket.by_device || {};
    let total = 0;
    const segments = [];
    for (const dev of visibleDevices) {
      const stats = byDevice[dev.id] || {};
      const val = metric === "power"
        ? Math.max(0, Number(stats.avg_power_w) || 0)
        : Math.max(0, Number(stats.energy_wh) || 0);
      if (val > 0) {
        segments.push({
          deviceId: dev.id,
          displayName: dev.displayName,
          color: dev.color,
          value: val,
          energyWh: Number(stats.energy_wh) || 0,
          avgPowerW: Number(stats.avg_power_w) || 0,
          peakPowerW: Number(stats.peak_power_w) || 0,
          samples: Number(stats.samples) || 0,
        });
        total += val;
      }
      visibleEnergyTotal += Number(stats.energy_wh) || 0;
    }
    if (total > maxTotal) {
      maxTotal = total;
    }
    return {
      index: idx,
      start: Number(bucket.start) || 0,
      end: Number(bucket.end) || 0,
      total,
      segments,
    };
  });

  let yMax = maxTotal > 0 ? maxTotal * 1.12 : (metric === "power" ? thresholdWatts : 100);
  if (metric === "power" && thresholdWatts > yMax * 0.5 && thresholdWatts <= yMax * 1.6) {
    yMax = Math.max(yMax, thresholdWatts * 1.1);
  }
  const mapValueToHeight = (val) => {
    if (val <= 0 || yMax <= 0) {
      return 0;
    }
    if (scale === "log") {
      return (Math.log10(1 + val) / Math.log10(1 + yMax)) * plotH;
    }
    return Math.min(1, val / yMax) * plotH;
  };

  const count = Math.max(1, bars.length);
  const slotW = plotW / count;
  const barW = Math.max(2, Math.min(34, slotW * 0.76));
  const barOffset = (slotW - barW) * 0.5;

  const renderedBars = bars.map((bar, idx) => {
    const totalH = mapValueToHeight(bar.total);
    let cursorY = padTop + plotH;
    const rects = bar.segments.map((seg) => {
      const segH = bar.total > 0 ? (seg.value / bar.total) * totalH : 0;
      cursorY -= segH;
      return {
        ...seg,
        x: padLeft + idx * slotW + barOffset,
        y: cursorY,
        width: barW,
        height: Math.max(0.5, segH),
      };
    });
    return {
      ...bar,
      x: padLeft + idx * slotW,
      slotW,
      barX: padLeft + idx * slotW + barOffset,
      barW,
      totalH,
      rects,
    };
  });

  const yTicks = [];
  const tickSteps = 4;
  for (let i = 0; i <= tickSteps; i += 1) {
    const ratio = i / tickSteps;
    const value = scale === "log"
      ? Math.pow(10, ratio * Math.log10(1 + yMax)) - 1
      : ratio * yMax;
    const y = padTop + plotH - ratio * plotH;
    yTicks.push({
      value,
      y,
      label: metric === "power"
        ? (value >= 1000 ? `${(value / 1000).toFixed(1)}kW` : `${Math.round(value)}W`)
        : (value >= 1000 ? `${(value / 1000).toFixed(1)}kWh` : `${Math.round(value)}Wh`),
    });
  }

  const bucketUnit = historyData && historyData.bucket_unit === "month" ? "month" : "seconds";
  const from = historyData ? Number(historyData.from) || 0 : 0;
  const to = historyData ? Number(historyData.to) || 0 : 0;
  const span = Math.max(60, to - from);
  const xTicks = [];
  if (bucketUnit === "month" && bars.length > 0) {
    const step = Math.max(1, Math.ceil(bars.length / maxXTicks));
    for (let i = 0; i < bars.length; i += step) {
      const x = padLeft + (i + 0.5) * slotW;
      xTicks.push({
        x,
        anchor: x + 24 > width ? "end" : "middle",
        label: formatAxisTime(bars[i].start, span, "month"),
      });
    }
    const lastIdx = bars.length - 1;
    if (lastIdx > 0 && lastIdx % step !== 0) {
      const x = padLeft + (lastIdx + 0.5) * slotW;
      xTicks.push({
        x,
        anchor: x + 24 > width ? "end" : "middle",
        label: formatAxisTime(bars[lastIdx].start, span, "month"),
      });
    }
  } else {
    const xTickCount = Math.min(maxXTicks, Math.max(2, bars.length));
    for (let i = 0; i < xTickCount; i += 1) {
      const ratio = xTickCount > 1 ? i / (xTickCount - 1) : 0;
      const epoch = Math.round(from + ratio * span);
      const anchor = i === 0 ? "start" : (i === xTickCount - 1 ? "end" : "middle");
      xTicks.push({
        x: padLeft + ratio * plotW,
        anchor,
        label: formatAxisTime(epoch, span, bucketUnit),
      });
    }
  }

  const thresholdLineY =
    metric === "power" && thresholdWatts > 0 && thresholdWatts <= yMax
      ? padTop + plotH - mapValueToHeight(thresholdWatts)
      : null;

  return {
    width,
    height,
    compact,
    padLeft,
    padRight,
    padTop,
    padBottom,
    plotW,
    plotH,
    metric,
    scale,
    yMax,
    from,
    to,
    bucketSeconds: historyData ? Number(historyData.bucket_seconds) || 60 : 60,
    bucketUnit,
    visibleEnergyTotal,
    visibleDeviceTotals,
    devices,
    bars: renderedBars,
    yTicks,
    xTicks,
    thresholdLineY,
    thresholdWatts,
  };
}

/**
 * @brief Format a bucket duration into a concise label.
 * @param {number} seconds Duration in seconds.
 * @param {string} [bucketUnit] Optional bucket unit (`"month"` or `"seconds"`).
 * @return {string} Label such as `1m`, `15m`, `1h`, `1d`, or `1M`.
 */
function formatBucketDuration(seconds, bucketUnit) {
  if (bucketUnit === "month") {
    return "1M";
  }
  if (seconds >= 86400) {
    return `${Math.round(seconds / 86400)}d`;
  }
  if (seconds >= 3600) {
    return `${Math.round(seconds / 3600)}h`;
  }
  if (seconds >= 60) {
    return `${Math.round(seconds / 60)}m`;
  }
  return `${seconds}s`;
}

/**
 * @brief Format an epoch timestamp into an HTML `datetime-local` input string (`YYYY-MM-DDTHH:MM`).
 * @param {number} epoch UTC epoch seconds.
 * @return {string} Local datetime input string.
 */
function epochToLocalInput(epoch) {
  const d = new Date(epoch * 1000);
  const pad = (v) => String(v).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/**
 * @brief Render the detail inspector line for a selected or hovered chart bucket (REQ-127).
 * @param {object} bar Rendered bar object from `computeChartModel`.
 * @param {object} model Chart model.
 */
function renderHistoryDetail(bar, model) {
  if (!elements.historyDetail) {
    return;
  }
  if (!bar) {
    elements.historyDetail.textContent =
      "Select or hover a bar for per-meter breakdown, or drag across the plot to zoom into a detail window.";
    return;
  }
  const rangeLabel = model.bucketUnit === "month"
    ? `${formatAxisTime(bar.start, 0, "month")} (UTC)`
    : `${new Date(bar.start * 1000).toLocaleString()} – ${new Date(bar.end * 1000).toLocaleTimeString()}`;
  const totalText = model.metric === "power" ? formatPower(bar.total) : formatEnergy(bar.total);
  const parts = bar.segments.map((seg) => {
    const valText = model.metric === "power" ? formatPower(seg.avgPowerW) : formatEnergy(seg.energyWh);
    return `${seg.displayName || seg.deviceId}: ${valText}`;
  });
  const textSpan = document.createElement("span");
  textSpan.textContent = `${rangeLabel} · Total ${totalText}${parts.length ? ` (${parts.join(" | ")})` : " (no samples)"}`;

  const nodes = [textSpan];
  if (model.bucketSeconds > MIN_ZOOM_SPAN_SECONDS && bar.end > bar.start) {
    const drillBtn = document.createElement("button");
    drillBtn.type = "button";
    drillBtn.className = "btn btn-ghost btn-sm";
    drillBtn.textContent = "Zoom into bucket";
    if (typeof drillBtn.addEventListener === "function") {
      drillBtn.addEventListener("click", () => {
        setHistoryWindow(bar.start, bar.end, false);
      });
    }
    nodes.push(drillBtn);
  }
  elements.historyDetail.replaceChildren(...nodes);
}

/**
 * @brief Render the visible-window energy totals box with color-matched per-sensor breakdown and combined sum (REQ-128, REQ-133).
 * @details Displayed between `#history-detail` and `#history-legend` in both Power (`W`) and Energy (`Wh`) modes.
 *          Hides and clears `#history-totals` when no history model is available. Complexity: O(devices).
 *          Side effects: mutates `#history-totals` DOM subtree and `hidden` state.
 * @param {object|null} model Chart model produced by `computeChartModel`, or `null` when no history data is loaded.
 * @satisfies REQ-128 REQ-133
 */
function renderHistoryTotals(model) {
  if (!elements.historyTotals) {
    return;
  }
  if (!model) {
    elements.historyTotals.hidden = true;
    elements.historyTotals.replaceChildren();
    return;
  }
  elements.historyTotals.hidden = false;

  const list = document.createElement("div");
  list.className = "chart-totals-list";
  for (const entry of model.visibleDeviceTotals || []) {
    const item = document.createElement("span");
    item.className = "chart-totals-item";
    if (typeof item.setAttribute === "function") {
      item.setAttribute("data-device-id", entry.id);
    }
    const swatch = document.createElement("span");
    swatch.className = "legend-swatch";
    if (swatch.style) {
      swatch.style.backgroundColor = entry.color;
    }
    const label = document.createElement("span");
    label.textContent = `${entry.displayName}:`;
    const value = document.createElement("strong");
    value.textContent = formatEnergy(entry.energyWh);
    item.append(swatch, label, value);
    list.appendChild(item);
  }

  const sum = document.createElement("span");
  sum.className = "chart-totals-sum";
  sum.textContent = `Total: ${formatEnergy(model.visibleEnergyTotal)}`;

  if (list.children.length > 0) {
    elements.historyTotals.replaceChildren(list, sum);
  } else {
    elements.historyTotals.replaceChildren(sum);
  }
}

/**
 * @brief Render the interactive clickable per-meter legend below the chart with latest readings (REQ-126, REQ-132).
 * @param {object} model Chart model produced by `computeChartModel`.
 * @satisfies REQ-126 REQ-132
 */
function renderHistoryLegend(model) {
  if (!elements.historyLegend) {
    return;
  }
  if (!model.devices.length) {
    elements.historyLegend.replaceChildren();
    return;
  }
  const items = model.devices.map((dev) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `legend-item${dev.hidden ? " hidden-series" : ""}`;
    if (typeof btn.setAttribute === "function") {
      btn.setAttribute("aria-pressed", String(!dev.hidden));
    }
    const swatch = document.createElement("span");
    swatch.className = "legend-swatch";
    if (swatch.style) {
      swatch.style.backgroundColor = dev.color;
    }
    const readingText = model.metric === "power"
      ? formatPower(dev.latestPowerW)
      : formatEnergy(dev.latestEnergyWh);
    const label = document.createElement("span");
    label.textContent = `${dev.displayName} (${readingText})`;
    btn.append(swatch, label);
    if (typeof btn.addEventListener === "function") {
      btn.addEventListener("click", () => {
        if (appState.history.hiddenDevices.has(dev.id)) {
          appState.history.hiddenDevices.delete(dev.id);
        } else {
          appState.history.hiddenDevices.add(dev.id);
        }
        renderHistoryChart();
      });
    }
    return btn;
  });
  elements.historyLegend.replaceChildren(...items);
}

/**
 * @brief Render the stacked vertical bar chart SVG with brush drag zoom, wheel zoom, and bar inspection (REQ-125, REQ-126, REQ-127).
 * @return {object|null} Computed chart model.
 * @satisfies REQ-125 REQ-126 REQ-127
 */
function renderHistoryChart() {
  if (!elements.historyChart) {
    return null;
  }
  const data = appState.history.data;
  if (!data) {
    const empty = document.createElement("div");
    empty.className = "chart-empty";
    empty.textContent = appState.history.loading
      ? "Loading consumption history…"
      : "No historical data loaded yet.";
    elements.historyChart.replaceChildren(empty);
    renderHistoryTotals(null);
    return null;
  }

  const liveDevicePower = {};
  const deviceLabels = {};
  for (const [id, info] of Object.entries(appState.latestMeters || {})) {
    if (info) {
      liveDevicePower[id] = info.activePowerW;
      deviceLabels[id] = info.label;
    }
  }
  const model = computeChartModel(data, {
    metric: appState.history.metric,
    scale: appState.history.scale,
    hiddenDevices: appState.history.hiddenDevices,
    thresholdWatts: appState.lastThresholdWatts,
    theme: appState.theme,
    live: appState.history.live,
    liveDevicePower,
    deviceLabels,
    compact: isCompactHistoryProfile(),
  });
  const cPalette = getThemePalette().chart;

  if (elements.historySummary) {
    const bucketLabel = formatBucketDuration(model.bucketSeconds, model.bucketUnit);
    const scaleLabel = model.scale === "log" ? "Log" : "Linear";
    const metricLabel = model.metric === "power" ? "Power" : "Energy";
    if (model.metric === "energy") {
      const breakdown = model.visibleDeviceTotals
        .map((entry) => `${entry.displayName}: ${formatEnergy(entry.energyWh)}`)
        .join(" · ");
      const totalSegment = breakdown
        ? `Total ${formatEnergy(model.visibleEnergyTotal)} (${breakdown})`
        : `Total ${formatEnergy(model.visibleEnergyTotal)}`;
      elements.historySummary.textContent =
        `${totalSegment} · ${model.bars.length} buckets (${bucketLabel}) · ${metricLabel} / ${scaleLabel}`;
    } else {
      elements.historySummary.textContent =
        `Total ${formatEnergy(model.visibleEnergyTotal)} · ${model.bars.length} buckets (${bucketLabel}) · ${metricLabel} / ${scaleLabel}`;
    }
  }

  const svg = createSvgEl("svg", {
    class: "chart-svg",
    viewBox: `0 0 ${model.width} ${model.height}`,
    role: "img",
    "aria-label": `Historical stacked consumption bar chart (${model.metric}, ${model.scale} scale)`,
  });

  // Horizontal grid lines and Y-axis ticks
  const axisFontSize = model.compact ? "10" : "10.5";
  for (const tick of model.yTicks) {
    svg.appendChild(createSvgEl("line", {
      x1: model.padLeft,
      y1: tick.y.toFixed(1),
      x2: model.padLeft + model.plotW,
      y2: tick.y.toFixed(1),
      stroke: cPalette.gridStroke,
      "stroke-width": 1,
    }));
    svg.appendChild(createSvgEl("text", {
      x: model.padLeft - 8,
      y: (tick.y + 4).toFixed(1),
      fill: cPalette.axisText,
      "font-size": axisFontSize,
      "text-anchor": "end",
    }, tick.label));
  }

  // X-axis ticks
  for (const tick of model.xTicks) {
    svg.appendChild(createSvgEl("text", {
      x: tick.x.toFixed(1),
      y: model.height - 10,
      fill: cPalette.axisText,
      "font-size": axisFontSize,
      "text-anchor": tick.anchor || "middle",
    }, tick.label));
  }

  // Stacked bars
  const barsGroup = createSvgEl("g", { "data-bars": String(model.bars.length) });
  for (const bar of model.bars) {
    const hit = createSvgEl("rect", {
      x: bar.x.toFixed(1),
      y: model.padTop,
      width: Math.max(1, bar.slotW).toFixed(1),
      height: model.plotH,
      fill: appState.history.selectedBucketIndex === bar.index ? cPalette.selectedFill : "transparent",
    });
    if (typeof hit.addEventListener === "function") {
      hit.addEventListener("mouseenter", () => renderHistoryDetail(bar, model));
      hit.addEventListener("click", () => {
        appState.history.selectedBucketIndex = bar.index;
        renderHistoryDetail(bar, model);
      });
    }
    barsGroup.appendChild(hit);

    for (const seg of bar.rects) {
      const rect = createSvgEl("rect", {
        x: seg.x.toFixed(1),
        y: seg.y.toFixed(1),
        width: seg.width.toFixed(1),
        height: seg.height.toFixed(1),
        rx: 1.5,
        fill: seg.color,
        "data-device-id": seg.deviceId,
      });
      if (typeof rect.addEventListener === "function") {
        rect.addEventListener("mouseenter", () => renderHistoryDetail(bar, model));
        rect.addEventListener("click", () => {
          appState.history.selectedBucketIndex = bar.index;
          renderHistoryDetail(bar, model);
        });
      }
      barsGroup.appendChild(rect);
    }
  }
  svg.appendChild(barsGroup);

  // Alert threshold dashed line in Power mode
  if (model.thresholdLineY != null) {
    svg.appendChild(createSvgEl("line", {
      x1: model.padLeft,
      y1: model.thresholdLineY.toFixed(1),
      x2: model.padLeft + model.plotW,
      y2: model.thresholdLineY.toFixed(1),
      stroke: cPalette.thresholdStroke,
      "stroke-width": 1.6,
      "stroke-dasharray": "6 4",
      "data-threshold-line": String(model.thresholdWatts),
    }));
    svg.appendChild(createSvgEl("text", {
      x: model.padLeft + model.plotW - 4,
      y: Math.max(model.padTop + 12, model.thresholdLineY - 4).toFixed(1),
      fill: cPalette.thresholdLabel,
      "font-size": "10",
      "font-weight": "700",
      "text-anchor": "end",
    }, `Alert ${model.thresholdWatts} W`));
  }

  // Brush selection overlay rectangle
  const brushRect = createSvgEl("rect", {
    x: model.padLeft,
    y: model.padTop,
    width: 0,
    height: model.plotH,
    fill: cPalette.brushFill,
    stroke: cPalette.brushStroke,
    "stroke-width": 1.2,
    visibility: "hidden",
  });
  svg.appendChild(brushRect);

  // Attach interactive pointer/touch brush zoom & mouse wheel zoom (REQ-127)
  if (typeof svg.addEventListener === "function") {
    let dragStartX = null;
    const clientToSvgX = (clientX) => {
      if (typeof svg.getBoundingClientRect !== "function") {
        return model.padLeft;
      }
      const box = svg.getBoundingClientRect();
      if (!box || box.width <= 0) {
        return model.padLeft;
      }
      return ((clientX - box.left) / box.width) * model.width;
    };
    const clampPlotX = (svgX) => Math.max(model.padLeft, Math.min(model.padLeft + model.plotW, svgX));

    const beginDrag = (clientX) => {
      dragStartX = clampPlotX(clientToSvgX(clientX));
      brushRect.setAttribute("x", dragStartX.toFixed(1));
      brushRect.setAttribute("width", "0");
      brushRect.setAttribute("visibility", "visible");
    };
    const moveDrag = (clientX) => {
      if (dragStartX == null) {
        return;
      }
      const currentX = clampPlotX(clientToSvgX(clientX));
      const left = Math.min(dragStartX, currentX);
      const w = Math.abs(currentX - dragStartX);
      brushRect.setAttribute("x", left.toFixed(1));
      brushRect.setAttribute("width", w.toFixed(1));
    };
    const endDrag = (clientX) => {
      if (dragStartX == null) {
        return;
      }
      const endX = clampPlotX(clientToSvgX(clientX));
      const startX = dragStartX;
      dragStartX = null;
      brushRect.setAttribute("visibility", "hidden");
      if (Math.abs(endX - startX) < 10) {
        return;
      }
      const r0 = (Math.min(startX, endX) - model.padLeft) / model.plotW;
      const r1 = (Math.max(startX, endX) - model.padLeft) / model.plotW;
      const span = Math.max(MIN_ZOOM_SPAN_SECONDS, model.to - model.from);
      const nextFrom = Math.round(model.from + r0 * span);
      const nextTo = Math.max(nextFrom + MIN_ZOOM_SPAN_SECONDS, Math.round(model.from + r1 * span));
      setHistoryWindow(nextFrom, nextTo, false);
    };

    svg.addEventListener("mousedown", (event) => {
      if (event.button === 0) {
        beginDrag(event.clientX);
      }
    });
    svg.addEventListener("mousemove", (event) => moveDrag(event.clientX));
    svg.addEventListener("mouseup", (event) => endDrag(event.clientX));
    svg.addEventListener("mouseleave", () => {
      if (dragStartX != null) {
        dragStartX = null;
        brushRect.setAttribute("visibility", "hidden");
      }
    });
    svg.addEventListener("touchstart", (event) => {
      if (event.touches && event.touches.length === 1) {
        beginDrag(event.touches[0].clientX);
      }
    }, { passive: true });
    svg.addEventListener("touchmove", (event) => {
      if (dragStartX != null && event.touches && event.touches.length === 1) {
        moveDrag(event.touches[0].clientX);
      }
    }, { passive: true });
    svg.addEventListener("touchend", (event) => {
      if (dragStartX != null && event.changedTouches && event.changedTouches.length > 0) {
        endDrag(event.changedTouches[0].clientX);
      }
    }, { passive: true });
    svg.addEventListener("wheel", (event) => {
      event.preventDefault();
      const svgX = clampPlotX(clientToSvgX(event.clientX));
      const ratio = (svgX - model.padLeft) / model.plotW;
      const factor = event.deltaY < 0 ? 0.65 : 1.5;
      const zoomed = computeZoomWindow(appState.history.from, appState.history.to, factor, ratio);
      setHistoryWindow(zoomed.from, zoomed.to, false);
    }, { passive: false });
  }

  elements.historyChart.replaceChildren(svg);
  renderHistoryTotals(model);
  renderHistoryLegend(model);
  if (appState.history.selectedBucketIndex != null && model.bars[appState.history.selectedBucketIndex]) {
    renderHistoryDetail(model.bars[appState.history.selectedBucketIndex], model);
  }
  return model;
}

/**
 * @brief Compute the active history window span in seconds from `appState.history`.
 * @return {number} Active window span in seconds (`>= MIN_ZOOM_SPAN_SECONDS`).
 */
function activeHistorySpanSeconds() {
  if (appState.history.live) {
    return Math.max(MIN_ZOOM_SPAN_SECONDS, Number(appState.history.windowSeconds) || 86400);
  }
  return Math.max(
    MIN_ZOOM_SPAN_SECONDS,
    (Number(appState.history.to) || 0) - (Number(appState.history.from) || 0),
  );
}

/**
 * @brief Sync history control inputs, preset visibility, bucket lock, and active states with `appState.history` (REQ-125, REQ-126, REQ-144).
 * @satisfies REQ-125 REQ-126 REQ-144
 */
function syncHistoryControls() {
  const isEnergy = appState.history.metric === "energy";
  if (elements.historyLiveBtn) {
    elements.historyLiveBtn.className = `btn btn-live btn-sm${appState.history.live ? " active" : ""}`;
  }
  if (elements.metricEnergyBtn && elements.metricPowerBtn) {
    elements.metricEnergyBtn.className = `seg-btn${isEnergy ? " active" : ""}`;
    elements.metricPowerBtn.className = `seg-btn${!isEnergy ? " active" : ""}`;
  }
  if (elements.scaleLinearBtn && elements.scaleLogBtn) {
    elements.scaleLinearBtn.className = `seg-btn${appState.history.scale === "linear" ? " active" : ""}`;
    elements.scaleLogBtn.className = `seg-btn${appState.history.scale === "log" ? " active" : ""}`;
  }
  if (elements.historyFromInput) {
    elements.historyFromInput.value = epochToLocalInput(appState.history.from);
  }
  if (elements.historyToInput) {
    elements.historyToInput.value = epochToLocalInput(appState.history.to);
  }
  if (elements.historyBucket) {
    elements.historyBucket.disabled = isEnergy;
    elements.historyBucket.value = isEnergy
      ? resolveEnergyBucket(activeHistorySpanSeconds())
      : (appState.history.bucket || "auto");
  }
  if (elements.historyPresets && elements.historyPresets.children) {
    for (const btn of Array.from(elements.historyPresets.children)) {
      const win = Number(btn.getAttribute && btn.getAttribute("data-window"));
      const hideInEnergy = isEnergy && win > 0 && win < ENERGY_MIN_PRESET_SECONDS;
      btn.hidden = hideInEnergy;
      const active = !hideInEnergy && appState.history.live && win === appState.history.windowSeconds;
      btn.className = `chip${active ? " active" : ""}`;
    }
  }
}

/**
 * @brief Update the active history window and fetch higher-resolution buckets from `./api/history` (REQ-125, REQ-127).
 * @param {number} from Start epoch seconds.
 * @param {number} to End epoch seconds.
 * @param {boolean} live Whether window tracks live time.
 */
function setHistoryWindow(from, to, live) {
  const safeFrom = Math.floor(from);
  const safeTo = Math.max(safeFrom + MIN_ZOOM_SPAN_SECONDS, Math.floor(to));
  appState.history.from = safeFrom;
  appState.history.to = safeTo;
  appState.history.windowSeconds = safeTo - safeFrom;
  appState.history.live = Boolean(live);
  appState.history.selectedBucketIndex = null;
  syncHistoryControls();
  fetchHistory();
}

/**
 * @brief Fetch bucketed historical consumption from `./api/history` with same-origin credentials (REQ-115, REQ-125, REQ-144).
 * @return {Promise<object|null>} Parsed history document or `null` on failure.
 * @satisfies REQ-115 REQ-125 REQ-144
 */
async function fetchHistory() {
  if (appState.history.live) {
    const now = Math.floor(Date.now() / 1000);
    appState.history.to = now;
    appState.history.from = now - appState.history.windowSeconds;
    syncHistoryControls();
  }
  appState.history.loading = true;
  const params = new URLSearchParams({
    from: String(appState.history.from),
    to: String(appState.history.to),
  });
  if (appState.history.metric === "energy") {
    params.set("bucket", resolveEnergyBucket(activeHistorySpanSeconds()));
  } else if (appState.history.bucket && appState.history.bucket !== "auto") {
    params.set("bucket", appState.history.bucket);
  }
  try {
    const response = await fetch(`${HISTORY_URL}?${params.toString()}`, {
      cache: "no-store",
      credentials: "same-origin",
      headers: { Accept: "application/json" },
    });
    if (response.status === 401 || response.status === 403) {
      showAuthBanner(response.status);
      return null;
    }
    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }
    const data = await response.json();
    appState.history.data = data;
    appState.history.lastFetchedAt = Date.now();
    appState.history.loading = false;
    renderHistoryChart();
    return data;
  } catch (error) {
    appState.history.loading = false;
    if (elements.historySummary) {
      elements.historySummary.textContent = `History unavailable: ${error.message}`;
    }
    return null;
  }
}

/**
 * @brief Display the reverse-proxy re-authentication and mTLS client-certificate prompt on HTTP 401/403 (REQ-120).
 * @param {number} statusCode HTTP status code (`401` or `403`).
 * @satisfies REQ-120
 */
function showAuthBanner(statusCode) {
  if (elements.authBanner) {
    elements.authBanner.hidden = false;
  }
  if (elements.authBannerText) {
    elements.authBannerText.textContent =
      `Proxy returned HTTP ${statusCode}. Reload to re-authenticate or re-present your mTLS client certificate.`;
  }
}

/**
 * @brief Hide the reverse-proxy re-authentication banner once authenticated polls succeed.
 */
function hideAuthBanner() {
  if (elements.authBanner) {
    elements.authBanner.hidden = true;
  }
}

/**
 * @brief Convert a base64url VAPID public key string into a `Uint8Array` for `pushManager.subscribe`.
 * @param {string} base64Url Base64url-encoded public key.
 * @return {Uint8Array} Raw 65-byte key buffer.
 */
function urlBase64ToUint8Array(base64Url) {
  const padded = base64Url.replace(/-/g, "+").replace(/_/g, "/") +
    "=".repeat((4 - (base64Url.length % 4)) % 4);
  const raw = atob(padded);
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i += 1) {
    bytes[i] = raw.charCodeAt(i);
  }
  return bytes;
}

/**
 * @brief Update the Web Push control buttons, inline iOS install guidance, and status summary text (REQ-110, REQ-122, REQ-123).
 * @param {string} [feedback] Optional transient status message.
 * @param {boolean} [isError] When `true`, styles feedback as an error.
 * @satisfies REQ-110 REQ-122 REQ-123
 */
function updatePushUi(feedback, isError) {
  const profile = appState.deviceProfile || detectDeviceProfile();
  const hasSw = typeof navigator !== "undefined" && "serviceWorker" in navigator;
  const hasPush = typeof window !== "undefined" && "PushManager" in window;
  const hasNotif = typeof Notification !== "undefined";
  const subscribed = Boolean(appState.pushSubscription);

  syncIosInstallGuidance(profile);

  if (elements.pushStatusText) {
    if (profile.os === "ios" && !profile.standalone) {
      elements.pushStatusText.textContent =
        "iPhone/iPad requires Add to Home Screen (PWA mode) for background Web Push.";
    } else if (!hasSw || !hasPush || !hasNotif) {
      elements.pushStatusText.textContent =
        "Background Web Push requires HTTPS (via nginx) and a Push-capable browser.";
    } else if (Notification.permission === "denied") {
      elements.pushStatusText.textContent =
        "Notifications are blocked in browser/OS settings.";
    } else if (subscribed) {
      elements.pushStatusText.textContent =
        "Subscribed: this device will receive background alert notifications.";
    } else {
      elements.pushStatusText.textContent =
        "Ready to enable background Web Push alerts on this device.";
    }
  }

  if (elements.pushToggleBtn) {
    elements.pushToggleBtn.textContent = subscribed ? "Disable Push" : "Enable Push";
    elements.pushToggleBtn.disabled =
      !hasSw || !hasPush || !hasNotif || (profile.os === "ios" && !profile.standalone);
  }
  if (elements.pushFeedback && feedback != null) {
    elements.pushFeedback.textContent = feedback;
    elements.pushFeedback.className = `push-feedback${isError ? " error" : ""}`;
  }
}

/**
 * @brief Prefetch and cache the server VAPID public key from `./api/push/vapid-public-key` (REQ-117, REQ-120, REQ-123).
 * @details Preloads the base64url VAPID public key into `appState.vapidPublicKey` during startup
 *          so `toggleWebPushSubscription()` can invoke `pushManager.subscribe()` immediately after
 *          `Notification.requestPermission()` without losing iOS Safari transient user activation.
 *          Handles reverse-proxy `401`/`403` cleanly via `showAuthBanner()` and ignores transient
 *          network or HTTP failures without disrupting startup. Complexity: O(1).
 * @return {Promise<string|null>} Cached base64url public key or `null` when unavailable.
 * @satisfies REQ-117 REQ-120 REQ-123
 */
async function prefetchVapidPublicKey() {
  if (typeof fetch !== "function") {
    return null;
  }
  try {
    const keyResp = await fetch(PUSH_VAPID_URL, {
      cache: "no-store",
      credentials: "same-origin",
      headers: { Accept: "application/json" },
    });
    if (keyResp.status === 401 || keyResp.status === 403) {
      showAuthBanner(keyResp.status);
      return null;
    }
    if (!keyResp.ok) {
      return null;
    }
    const keyDoc = await keyResp.json();
    if (keyDoc && typeof keyDoc.public_key === "string" && keyDoc.public_key.length > 0) {
      appState.vapidPublicKey = keyDoc.public_key;
      return appState.vapidPublicKey;
    }
    return null;
  } catch {
    return null;
  }
}

/**
 * @brief Register the relative-scope Service Worker with `updateViaCache: "none"`, check updates, guard controller reloads, inspect existing subscription, and prefetch the VAPID key (REQ-117, REQ-120, REQ-123).
 * @details Registers `./sw.js` bypassing HTTP script cache, triggers a best-effort
 *          `registration.update()`, binds a one-shot `controllerchange` listener that reloads once
 *          when an already-controlled page transitions to a newly activated Service Worker, awaits
 *          `navigator.serviceWorker.ready`, and prefetches the VAPID public key.
 *          Complexity: O(1). Side effects: registers Service Worker and event listener, mutates `appState`.
 * @return {Promise<void>} Resolves once SW state and VAPID prefetch complete.
 * @satisfies REQ-117 REQ-120 REQ-123
 */
async function initServiceWorkerAndPush() {
  updatePushUi();
  if (typeof navigator === "undefined" || !("serviceWorker" in navigator)) {
    return;
  }
  const hadController = Boolean(navigator.serviceWorker.controller);
  if (
    hadController &&
    !appState.swControllerListenerBound &&
    typeof navigator.serviceWorker.addEventListener === "function"
  ) {
    appState.swControllerListenerBound = true;
    let reloaded = false;
    navigator.serviceWorker.addEventListener("controllerchange", () => {
      if (reloaded) {
        return;
      }
      reloaded = true;
      if (window.location && typeof window.location.reload === "function") {
        window.location.reload();
      }
    });
  }
  try {
    const registered = await navigator.serviceWorker.register(SW_URL, {
      scope: "./",
      updateViaCache: "none",
    });
    appState.swRegistration = registered;
    if (registered && typeof registered.update === "function") {
      try {
        Promise.resolve(registered.update()).catch(() => undefined);
      } catch {
        // Best-effort Service Worker update check.
      }
    }
    if (navigator.serviceWorker.ready && typeof navigator.serviceWorker.ready.then === "function") {
      try {
        const readyRegistration = await navigator.serviceWorker.ready;
        if (readyRegistration) {
          appState.swRegistration = readyRegistration;
        }
      } catch {
        // Keep the registered handle when ready rejects in stub/restricted runtimes.
      }
    }
    const registration = appState.swRegistration;
    if (registration && registration.pushManager && typeof registration.pushManager.getSubscription === "function") {
      appState.pushSubscription = await registration.pushManager.getSubscription();
    }
    await prefetchVapidPublicKey();
    updatePushUi();
  } catch (error) {
    updatePushUi(`Service Worker registration skipped: ${error.message}`, false);
  }
}

/**
 * @brief Subscribe or unsubscribe this browser/iOS PWA from background Web Push alerts (REQ-117, REQ-120, REQ-123).
 * @details Preserves iOS Safari transient user activation by calling `Notification.requestPermission()`
 *          and immediately invoking `pushManager.subscribe()` with the prefetched `appState.vapidPublicKey`
 *          (falling back to an on-demand `./api/push/vapid-public-key` fetch only when uncached)
 *          before posting the resulting subscription to `./api/push/subscribe`. Complexity: O(1).
 * @return {Promise<void>} Resolves when subscription state is synchronized with the server.
 * @satisfies REQ-117 REQ-120 REQ-123
 */
async function toggleWebPushSubscription() {
  let registration = appState.swRegistration;
  if (
    (!registration || (Object.prototype.hasOwnProperty.call(registration, "active") && !registration.active)) &&
    typeof navigator !== "undefined" &&
    navigator.serviceWorker &&
    navigator.serviceWorker.ready &&
    typeof navigator.serviceWorker.ready.then === "function"
  ) {
    try {
      const readyRegistration = await navigator.serviceWorker.ready;
      if (readyRegistration) {
        registration = readyRegistration;
        appState.swRegistration = readyRegistration;
      }
    } catch {
      // Keep existing registration handle if ready rejects.
    }
  }
  if (!registration || !registration.pushManager) {
    updatePushUi("Service Worker push manager unavailable.", true);
    return;
  }
  try {
    if (appState.pushSubscription) {
      const endpoint = appState.pushSubscription.endpoint;
      await appState.pushSubscription.unsubscribe();
      await fetch(PUSH_UNSUBSCRIBE_URL, {
        method: "POST",
        credentials: "same-origin",
        headers: { "Content-Type": "application/json", Accept: "application/json" },
        body: JSON.stringify({ endpoint }),
      });
      appState.pushSubscription = null;
      updatePushUi("Background push notifications disabled for this device.", false);
      return;
    }

    const permission = await Notification.requestPermission();
    if (permission !== "granted") {
      updatePushUi("Notification permission was not granted.", true);
      return;
    }
    let vapidKey = appState.vapidPublicKey;
    if (!vapidKey) {
      const keyResp = await fetch(PUSH_VAPID_URL, {
        cache: "no-store",
        credentials: "same-origin",
        headers: { Accept: "application/json" },
      });
      if (keyResp.status === 401 || keyResp.status === 403) {
        showAuthBanner(keyResp.status);
        return;
      }
      if (!keyResp.ok) {
        throw new Error(`VAPID key HTTP ${keyResp.status}`);
      }
      const keyDoc = await keyResp.json();
      vapidKey = keyDoc.public_key;
      appState.vapidPublicKey = vapidKey;
    }
    const applicationServerKey = urlBase64ToUint8Array(vapidKey);
    const subscription = await registration.pushManager.subscribe({
      userVisibleOnly: true,
      applicationServerKey,
    });
    const profile = appState.deviceProfile || detectDeviceProfile();
    const payload = {
      ...subscription.toJSON(),
      device: `${profile.os}/${profile.deviceType}`,
    };
    const subResp = await fetch(PUSH_SUBSCRIBE_URL, {
      method: "POST",
      credentials: "same-origin",
      headers: { "Content-Type": "application/json", Accept: "application/json" },
      body: JSON.stringify(payload),
    });
    if (subResp.status === 401 || subResp.status === 403) {
      showAuthBanner(subResp.status);
      return;
    }
    if (!subResp.ok) {
      const errBody = await subResp.json().catch(() => ({}));
      throw new Error(errBody.error || `HTTP ${subResp.status}`);
    }
    appState.pushSubscription = subscription;
    updatePushUi("Background push alerts enabled for this device.", false);
  } catch (error) {
    updatePushUi(`Push setup failed: ${error.message}`, true);
  }
}

/**
 * @brief Build the status feedback of one test notification dispatch report (REQ-154).
 * @details Renders one Web Push clause (`sent`, `subscription_count`, `error`) and one Pushover
 * clause (`pushover.configured`, `pushover.sent`, `pushover.error`). The feedback is an error
 * when a registered subscriber or the configured Pushover account could not be reached, or when
 * nothing at all can be delivered. Complexity: O(1). Side effects: none.
 * @param {object} report JSON response of `POST ./api/push/test`.
 * @return {{text: string, isError: boolean}} Feedback for `updatePushUi`.
 * @satisfies REQ-154
 */
function testNotificationFeedback(report) {
  const pushover = (report && report.pushover) || {};
  const sent = (report && Number(report.sent)) || 0;
  const subscriptionCount = (report && Number(report.subscription_count)) || 0;
  const configured = Boolean(pushover.configured);
  const pushoverSent = Boolean(pushover.sent);
  if (sent === 0 && !pushoverSent && subscriptionCount === 0 && !configured) {
    return {
      text: "No push devices subscribed and Pushover is not configured. Enable Push first.",
      isError: true,
    };
  }
  const parts = [];
  if (sent > 0) {
    parts.push(`Test alert sent to ${sent} subscribed device(s).`);
  } else if (subscriptionCount === 0) {
    parts.push("No push devices subscribed yet.");
  } else {
    parts.push(`Web Push test failed: ${(report && report.error) || "unknown error"}.`);
  }
  if (!configured) {
    parts.push("Pushover not configured.");
  } else if (pushoverSent) {
    parts.push("Pushover test notification sent.");
  } else {
    parts.push(`Pushover test failed: ${pushover.error || "unknown error"}.`);
  }
  const webPushFailed = subscriptionCount > 0 && sent === 0;
  return { text: parts.join(" "), isError: webPushFailed || (configured && !pushoverSent) };
}

/**
 * @brief Trigger the server-side test notification broadcast to every subscriber and to the Pushover account via `POST ./api/push/test` (REQ-117, REQ-152).
 * @details Posts an empty JSON object: the server targets every registered subscriber and the
 * configured Pushover account, never this device alone (REQ-152). Reverse-proxy `401`/`403`
 * responses surface the re-authentication banner (REQ-120). Complexity: O(1). Side effects: one
 * same-origin `fetch` and one `#push-status-text` update through `updatePushUi`.
 * @return {Promise<void>} Resolves once the server dispatch report returns.
 * @satisfies REQ-117 REQ-120 REQ-152 REQ-154
 */
async function sendTestNotification() {
  try {
    const response = await fetch(PUSH_TEST_URL, {
      method: "POST",
      credentials: "same-origin",
      headers: { "Content-Type": "application/json", Accept: "application/json" },
      body: "{}",
    });
    if (response.status === 401 || response.status === 403) {
      showAuthBanner(response.status);
      return;
    }
    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }
    const feedback = testNotificationFeedback(await response.json());
    updatePushUi(feedback.text, feedback.isError);
  } catch (error) {
    updatePushUi(`Test alert error: ${error.message}`, true);
  }
}

/**
 * @brief Emit a deduplicated foreground browser notification on alert edge transitions when no push subscription is active.
 * @param {object|null} alerting Current alerting snapshot.
 * @satisfies REQ-102 REQ-158 REQ-159 REQ-160
 */
function maybeNotifyForeground(alerting) {
  if (!alerting || !alerting.state) {
    return;
  }
  const previous = appState.lastAlertState;
  appState.lastAlertState = alerting.state;
  const prolonged = alerting.prolonged || null;
  const previousProlonged = appState.lastProlongedState;
  appState.lastProlongedState = prolonged ? prolonged.state : null;

  if (appState.pushSubscription) {
    return;
  }
  if (typeof Notification === "undefined" || Notification.permission !== "granted") {
    return;
  }

  if (previous && previous !== alerting.state) {
    const rapidArmed = alerting.state === "armed" && previous !== "disarming";
    const rapidRecovered =
      (previous === "armed" || previous === "disarming") && alerting.state === "normal";
    if (rapidArmed || rapidRecovered) {
      const title = rapidArmed
        ? "Rapid-Trip Alarm ARMED"
        : "Rapid-Trip Alarm Recovered";
      const body = `Rapid-trip curve: current load ${formatPower(alerting.power_watts)} (threshold ${alerting.threshold_watts} W)`;
      try {
        new Notification(title, { body, tag: "eastronsdm-alert" });
      } catch {
        // Some mobile browsers only allow notifications via ServiceWorkerRegistration.showNotification.
      }
    }
  }

  if (prolonged && prolonged.state && previousProlonged && previousProlonged !== prolonged.state) {
    let title = null;
    let body = null;
    if (previousProlonged !== "counting" && previousProlonged !== "disarming_counting" && prolonged.state === "counting") {
      title = "Prolonged Tolerance Started";
      body = `Prolonged-tolerance curve: current load ${formatPower(alerting.power_watts)} >= ${prolonged.threshold_watts} W (${prolonged.minutes} min countdown, no physical alarm)`;
    } else if (prolonged.state === "armed" && previousProlonged !== "disarming") {
      title = "Prolonged Tolerance Alarm ARMED";
      body = `Prolonged-tolerance curve expired: current load ${formatPower(alerting.power_watts)} >= ${prolonged.threshold_watts} W. Physical alarm activated.`;
    } else if (
      (previousProlonged === "disarming_counting" || previousProlonged === "counting" || previousProlonged === "armed" || previousProlonged === "disarming") &&
      prolonged.state === "normal"
    ) {
      title = "Prolonged Tolerance Recovered";
      body = `Prolonged-tolerance curve recovered (unlimited-time zone): current load ${formatPower(alerting.power_watts)} < ${prolonged.threshold_watts} W`;
    }
    if (title && body) {
      try {
        new Notification(title, { body, tag: "eastronsdm-prolonged" });
      } catch {
        // Some mobile browsers only allow notifications via ServiceWorkerRegistration.showNotification.
      }
    }
  }
}

/**
 * @brief Update the top-level connection status badge.
 * @param {string} text Status description.
 * @param {boolean} online True when the latest poll succeeded.
 */
function setConnection(text, online) {
  if (!elements.connection) {
    return;
  }
  elements.connection.textContent = text;
  elements.connection.className = `badge ${online ? "online" : "offline"}`;
}

/**
 * @brief Format a byte count into binary units.
 * @param {number} bytes Byte count to format.
 * @return {string} Human-readable size text.
 */
function formatBytes(bytes) {
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let value = Number(bytes);
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(unit === 0 ? 0 : 1)} ${units[unit]}`;
}

/**
 * @brief Format an elapsed second count as H:MM:SS.
 * @param {number} seconds Duration in seconds.
 * @return {string} Formatted duration string.
 */
function formatUptime(seconds) {
  const total = Number(seconds) || 0;
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const secs = total % 60;
  const pad = (value) => String(value).padStart(2, "0");
  return `${hours}:${pad(minutes)}:${pad(secs)}`;
}

/**
 * @brief Render the application metadata and redacted effective configuration.
 * @param {object} application Application record from `./api/status`.
 */
function renderApplication(application) {
  if (!elements.application || !application) {
    return;
  }
  const rows = [
    ["Name", application.name],
    ["Version", application.version],
    ["PID", application.pid],
    ["State", application.state],
    ["Started (UTC)", application.started_at],
    ["Uptime", formatUptime(application.uptime_seconds)],
    ["Configuration reloads", application.reloads],
    ["Soft restarts", application.soft_restarts],
    ["Configuration", JSON.stringify(application.configuration)],
  ];
  elements.application.replaceChildren(
    ...rows.flatMap(([term, value]) => {
      const dt = document.createElement("dt");
      dt.textContent = term;
      const dd = document.createElement("dd");
      dd.textContent = value;
      return [dt, dd];
    }),
  );
}

/**
 * @brief Render only cached measurements; null is unavailable and zero is a reading (REQ-096, REQ-097).
 * @details Displays configured meter label as card title with raw device ID as subtitle,
 *          falling back to device ID when unlabeled, updates `appState.latestMeters`
 *          for live chart legend values, and reports whether any meter label changed since
 *          the previous poll. Complexity: O(devices). Side effects: updates `appState.latestMeters` and DOM.
 * @param {object|null} view REST snapshot containing devices, totals and unit labels.
 * @return {boolean} `true` when the device-to-label mapping changed compared to the previous poll.
 * @satisfies REQ-096 REQ-097 REQ-132
 */
function renderMeters(view) {
  const prevLatest = appState.latestMeters || {};
  const nextLatest = {};
  if (view && Array.isArray(view.devices)) {
    for (const dev of view.devices) {
      const rawPower = dev && dev.values ? dev.values["Active power"] : null;
      const activePowerW = rawPower != null && Number.isFinite(Number(rawPower))
        ? Number(rawPower)
        : null;
      const label = typeof dev.label === "string" && dev.label.trim()
        ? dev.label.trim()
        : null;
      nextLatest[dev.id] = { label, activePowerW };
    }
  }
  const prevIds = Object.keys(prevLatest);
  const nextIds = Object.keys(nextLatest);
  let labelsChanged = prevIds.length !== nextIds.length;
  if (!labelsChanged) {
    for (const id of nextIds) {
      if (
        !Object.prototype.hasOwnProperty.call(prevLatest, id) ||
        (prevLatest[id] ? prevLatest[id].label : null) !== nextLatest[id].label
      ) {
        labelsChanged = true;
        break;
      }
    }
  }
  appState.latestMeters = nextLatest;
  appState.lastMetersView = view || null;

  const panel = document.getElementById("meters");
  if (!panel) {
    return labelsChanged;
  }
  if (!view || !view.devices.length) {
    panel.textContent = view ? "No meters configured." : "Waiting for meter data…";
    return labelsChanged;
  }
  const groups = [...view.devices, { id: "Combined", values: view.totals }];
  panel.replaceChildren(...groups.map((group) => {
    const section = document.createElement("article");
    const title = document.createElement("h3");
    const label = typeof group.label === "string" ? group.label.trim() : "";
    if (label.length > 0) {
      title.textContent = label;
      section.appendChild(title);
      const subtitle = document.createElement("div");
      subtitle.className = "meter-subtitle";
      subtitle.textContent = group.id;
      section.appendChild(subtitle);
    } else {
      title.textContent = group.id;
      section.appendChild(title);
    }
    if ("epoch" in group) {
      const status = document.createElement("p");
      status.textContent = [group.epoch == null ? "Waiting for first sample" :
        new Date(group.epoch * 1000).toISOString(), group.error].filter(Boolean).join(" — ");
      section.appendChild(status);
    }
    const list = document.createElement("dl");
    for (const [name, value] of Object.entries(group.values)) {
      const term = document.createElement("dt");
      const reading = document.createElement("dd");
      term.textContent = name;
      reading.textContent = value == null ? "—" : `${value.toLocaleString()} ${view.units[name]}`;
      list.append(term, reading);
    }
    section.appendChild(list);
    return section;
  }));
  return labelsChanged;
}

/**
 * @brief Render compact per-sensor live detail tiles beneath the Dashboard gauge KPI boxes with History color parity (REQ-128, REQ-145).
 * @details Displays one `.gauge-meter` tile per configured meter with theme-synchronized left accent border and swatch,
 *          configured meter label (falling back to raw ID), live Active power, positive load share percentage, and
 *          available Voltage/Current or error diagnostic text. Hides `#gauge-meters` when no meters are present.
 *          Complexity: O(devices). Side effects: mutates `#gauge-meters` DOM subtree and `hidden` state.
 * @param {object|null|undefined} view REST `application.meters` snapshot containing `devices` and `totals`.
 * @satisfies REQ-128 REQ-145
 */
function renderGaugeMeters(view) {
  if (!elements.gaugeMeters) {
    return;
  }
  if (!view || !Array.isArray(view.devices) || !view.devices.length) {
    elements.gaugeMeters.hidden = true;
    elements.gaugeMeters.replaceChildren();
    return;
  }

  let totalPositivePower = 0;
  const rawTotal = view.totals ? view.totals["Active power"] : null;
  if (rawTotal != null && Number.isFinite(Number(rawTotal)) && Number(rawTotal) > 0) {
    totalPositivePower = Number(rawTotal);
  } else {
    for (const dev of view.devices) {
      const p = dev && dev.values ? dev.values["Active power"] : null;
      if (p != null && Number.isFinite(Number(p)) && Number(p) > 0) {
        totalPositivePower += Number(p);
      }
    }
  }

  const tiles = view.devices.map((dev, index) => {
    const color = getSeriesColor(index);
    const tile = document.createElement("div");
    tile.className = "gauge-meter";
    if (typeof tile.setAttribute === "function") {
      tile.setAttribute("data-device-id", dev.id);
    }
    if (tile.style) {
      tile.style.borderLeftColor = color;
    }

    const head = document.createElement("div");
    head.className = "gauge-meter-head";
    const swatch = document.createElement("span");
    swatch.className = "legend-swatch";
    if (swatch.style) {
      swatch.style.backgroundColor = color;
    }
    const name = document.createElement("span");
    name.className = "gauge-meter-name";
    name.textContent = deviceDisplayName(dev);
    head.append(swatch, name);

    const rawPower = dev && dev.values ? dev.values["Active power"] : null;
    const powerW = rawPower != null && Number.isFinite(Number(rawPower)) ? Number(rawPower) : null;
    const powerEl = document.createElement("strong");
    powerEl.className = "gauge-meter-power";
    powerEl.textContent = formatPower(powerW);

    const metaEl = document.createElement("span");
    if (dev.error) {
      metaEl.className = "gauge-meter-meta error";
      metaEl.textContent = String(dev.error);
    } else {
      metaEl.className = "gauge-meter-meta";
      const parts = [];
      if (powerW != null && powerW > 0 && totalPositivePower > 0) {
        parts.push(`${Math.round((powerW / totalPositivePower) * 100)}%`);
      }
      const rawVoltage = dev && dev.values ? dev.values.Voltage : null;
      if (rawVoltage != null && Number.isFinite(Number(rawVoltage))) {
        parts.push(`${Number(rawVoltage).toFixed(1)} V`);
      }
      const rawCurrent = dev && dev.values ? dev.values.Current : null;
      if (rawCurrent != null && Number.isFinite(Number(rawCurrent))) {
        parts.push(`${Number(rawCurrent).toFixed(2)} A`);
      }
      if (!parts.length) {
        parts.push(dev.epoch == null ? "Waiting for sample" : "—");
      }
      metaEl.textContent = parts.join(" · ");
    }

    tile.append(head, powerEl, metaEl);
    return tile;
  });

  elements.gaugeMeters.hidden = false;
  elements.gaugeMeters.replaceChildren(...tiles);
}

/**
 * @brief Map one alerting FSM state token to a human-readable badge label.
 * @param {string} state Canonical state (`normal`, `arming`, `armed`, `disarming`).
 * @return {string} Display label.
 */
function alertStateLabel(state) {
  switch (state) {
    case "arming":
      return "Arming (hysteresis)";
    case "armed":
      return "Alarm Armed";
    case "disarming":
      return "Disarming (hysteresis)";
    default:
      return "Normal";
  }
}

/**
 * @brief Map one prolonged-tolerance FSM state token to a human-readable label (REQ-110, REQ-157).
 * @param {string} state Canonical prolonged state.
 * @return {string} Display label.
 */
function prolongedStateLabel(state) {
  switch (state) {
    case "arming":
      return "Starting (hysteresis)";
    case "counting":
      return "Counting (no alarm)";
    case "disarming_counting":
      return "Cancelling (hysteresis)";
    case "armed":
      return "Alarm Armed (expired)";
    case "disarming":
      return "Disarming (hysteresis)";
    default:
      return "Normal";
  }
}

/**
 * @brief Render configured alerting settings, live state, hysteresis progress, Pushover, RS-485 physical alarm, and redacted Web Push status (REQ-110).
 * @param {object|null|undefined} alerting REST snapshot from `application.alerting`.
 * @satisfies REQ-110
 */
function renderAlerting(alerting) {
  const panel = elements.alerting;
  if (!panel) {
    return;
  }
  if (!alerting) {
    panel.textContent = "Waiting for alerting status…";
    return;
  }
  if (elements.headerAlertBadge) {
    elements.headerAlertBadge.className = `badge alert-${alerting.state}`;
    elements.headerAlertBadge.textContent = alertStateLabel(alerting.state);
  }
  const webPush = alerting.web_push || {};
  if (elements.pushSubscriberCount) {
    const count = Number(webPush.subscription_count) || 0;
    if (typeof webPush.enabled === "boolean") {
      const status = webPush.enabled ? "enabled" : "disabled";
      elements.pushSubscriberCount.textContent = `Web Push: ${status} (${count} subscribed)`;
    } else {
      elements.pushSubscriberCount.textContent = "Web Push: checking…";
    }
  }

  const nodes = [];
  const header = document.createElement("div");
  header.className = "alert-header";
  const badge = document.createElement("span");
  badge.className = `badge alert-${alerting.state}`;
  badge.textContent = alertStateLabel(alerting.state);
  header.appendChild(badge);
  if (alerting.state === "armed" || alerting.state === "disarming") {
    const activeInfo = document.createElement("span");
    activeInfo.textContent = `active ${formatUptime(alerting.armed_duration_seconds)}`;
    header.appendChild(activeInfo);
  }
  nodes.push(header);

  if (alerting.state === "arming" || alerting.state === "disarming") {
    const hysteresisBox = document.createElement("div");
    hysteresisBox.className = "hysteresis";
    const total = Number(alerting.hysteresis_seconds) || 0;
    const elapsed = Number(alerting.hysteresis_elapsed_seconds) || 0;
    const remaining = Number(alerting.hysteresis_remaining_seconds) || 0;
    const label = document.createElement("div");
    label.className = "hysteresis-label";
    label.textContent = alerting.state === "arming"
      ? `Hysteresis arming: ${elapsed} s / ${total} s (${remaining} s remaining)`
      : `Hysteresis disarming: ${elapsed} s / ${total} s (${remaining} s remaining)`;
    const progress = document.createElement("progress");
    progress.max = total > 0 ? total : 1;
    progress.value = total > 0 ? Math.min(elapsed, total) : 1;
    hysteresisBox.append(label, progress);
    nodes.push(hysteresisBox);
  }

  const prolonged = alerting.prolonged || null;
  if (prolonged && (prolonged.state === "counting" || prolonged.state === "disarming_counting")) {
    const countBox = document.createElement("div");
    countBox.className = "hysteresis";
    const total = Number(prolonged.duration_seconds) || 0;
    const elapsed = Number(prolonged.elapsed_seconds) || 0;
    const remaining = Number(prolonged.remaining_seconds) || 0;
    const label = document.createElement("div");
    label.className = "hysteresis-label";
    label.textContent = `Prolonged tolerance countdown: ${formatUptime(elapsed)} / ${formatUptime(total)} (${formatUptime(remaining)} remaining)`;
    const progress = document.createElement("progress");
    progress.max = total > 0 ? total : 1;
    progress.value = total > 0 ? Math.min(elapsed, total) : 1;
    countBox.append(label, progress);
    nodes.push(countBox);
  }
  if (
    prolonged &&
    (prolonged.state === "arming" || prolonged.state === "disarming_counting" || prolonged.state === "disarming")
  ) {
    const pHystBox = document.createElement("div");
    pHystBox.className = "hysteresis";
    const total = Number(prolonged.hysteresis_seconds) || 0;
    const elapsed = Number(prolonged.hysteresis_elapsed_seconds) || 0;
    const remaining = Number(prolonged.hysteresis_remaining_seconds) || 0;
    const label = document.createElement("div");
    label.className = "hysteresis-label";
    label.textContent = `Prolonged hysteresis (${prolonged.state}): ${elapsed} s / ${total} s (${remaining} s remaining)`;
    const progress = document.createElement("progress");
    progress.max = total > 0 ? total : 1;
    progress.value = total > 0 ? Math.min(elapsed, total) : 1;
    pHystBox.append(label, progress);
    nodes.push(pHystBox);
  }

  const powerText = alerting.power_watts == null
    ? `— / ${alerting.threshold_watts} W`
    : `${alerting.power_watts.toLocaleString()} W / ${alerting.threshold_watts} W`;

  const pushover = alerting.pushover || {};
  let pushoverText = pushover.configured
    ? `Configured (priority ${pushover.priority})`
    : "Not configured";
  if (pushover.last_event && pushover.last_sent_at) {
    pushoverText += ` — last ${pushover.last_event} at ${pushover.last_sent_at}`;
  }
  if (pushover.last_error) {
    pushoverText += ` — error: ${pushover.last_error}`;
  }

  const physical = alerting.physical_alarm || {};
  let physicalText = physical.configured
    ? `${physical.device} (coil ${physical.coil}) — ${physical.active ? "ACTIVE" : "INACTIVE"}`
    : "Not configured";
  if (physical.last_error) {
    physicalText += ` — error: ${physical.last_error}`;
  }

  let webPushText = `${Number(webPush.subscription_count) || 0} subscriber(s)`;
  if (webPush.last_outcome && webPush.last_sent_at) {
    webPushText += ` — ${webPush.last_outcome} at ${webPush.last_sent_at}`;
  }
  if (webPush.last_error) {
    webPushText += ` — error: ${webPush.last_error}`;
  }

  const rows = [
    ["Power / Threshold", powerText],
    ["Check interval", `${alerting.check_seconds} s`],
    ["Hysteresis window", `${alerting.hysteresis_seconds} s`],
  ];
  if (prolonged) {
    rows.push(
      ["Prolonged tolerance", `${prolongedStateLabel(prolonged.state)} (${prolonged.threshold_watts} W / ${prolonged.minutes} min)`],
      ["Prolonged hysteresis", `${prolonged.hysteresis_seconds} s`],
    );
  }
  rows.push(
    ["Armed since (UTC)", alerting.armed_since || "—"],
    ["Last evaluation (UTC)", alerting.last_check_at || "—"],
    ["Pushover", pushoverText],
    ["Physical RS-485 alarm", physicalText],
    ["Web Push (PWA)", webPushText],
  );
  const list = document.createElement("dl");
  for (const [term, value] of rows) {
    const dt = document.createElement("dt");
    dt.textContent = term;
    const dd = document.createElement("dd");
    dd.textContent = value;
    list.append(dt, dd);
  }
  nodes.push(list);
  panel.replaceChildren(...nodes);
}

/**
 * @brief Render the service thread registry table.
 * @param {Array<object>} threads Slot status records from `./api/status`.
 */
function renderThreads(threads) {
  if (!elements.threads) {
    return;
  }
  const rows = (threads || []).map((thread) => {
    const tr = document.createElement("tr");
    const cells = [
      thread.name,
      thread.state,
      thread.since,
      thread.requests,
      thread.detail,
    ];
    cells.forEach((value, index) => {
      const td = document.createElement("td");
      if (index === 1) {
        const span = document.createElement("span");
        span.className = `state ${value}`;
        span.textContent = value;
        td.appendChild(span);
      } else {
        td.textContent = value;
      }
      tr.appendChild(td);
    });
    return tr;
  });
  elements.threads.replaceChildren(...rows);
}

/**
 * @brief Render CPU, load average, and memory utilization gauges.
 * @param {object|null} system System metrics snapshot from `./api/status`.
 */
function renderSystem(system) {
  if (!elements.systemError) {
    return;
  }
  if (!system || !system.cpu) {
    elements.systemError.textContent = "system metrics unavailable";
    return;
  }
  const cpuPercent = Number(system.cpu.usage_percent).toFixed(1);
  const memoryPercent = system.memory.total_bytes > 0
    ? (system.memory.used_bytes / system.memory.total_bytes) * 100
    : 0;
  elements.cpuCount.textContent = system.cpu.count;
  elements.cpuBar.value = cpuPercent;
  elements.cpuText.textContent = `${cpuPercent} %`;
  elements.loadAverage.textContent = system.cpu.load_average.join(" / ");
  elements.memoryBar.value = memoryPercent;
  elements.memoryText.textContent = `${formatBytes(system.memory.used_bytes)} / ${formatBytes(system.memory.total_bytes)} (${memoryPercent.toFixed(1)} %)`;
  elements.systemError.textContent = system.error || "";
}

/**
 * @brief Render the local and UTC clock header.
 * @param {number} epoch Epoch seconds from REST or 0 for local wall clock.
 */
function renderClock(epoch) {
  if (!elements.clock) {
    return;
  }
  const now = epoch ? new Date(epoch * 1000) : new Date();
  const pad = (value) => String(value).padStart(2, "0");
  const date = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
  const time = `${pad(now.getHours())}:${pad(now.getMinutes())}:${pad(now.getSeconds())}`;
  elements.clock.innerHTML = "";
  elements.clock.append(document.createTextNode(`${date} ${time}`));
  const small = document.createElement("small");
  small.textContent = `UTC ${now.toISOString().slice(11, 19)} (sampled ${appState.systemSampledAt || "-"})`;
  elements.clock.appendChild(small);
}

/**
 * @brief Fetch the cached status JSON document from `./api/status` with same-origin credentials (REQ-069, REQ-077, REQ-120).
 * @return {Promise<object>} Parsed status document.
 * @satisfies REQ-069 REQ-077 REQ-120
 */
async function fetchStatus() {
  const response = await fetch(STATUS_URL, {
    cache: "no-store",
    credentials: "same-origin",
    headers: { Accept: "application/json" },
  });
  if (response.status === 401 || response.status === 403) {
    showAuthBanner(response.status);
    throw new Error(`auth required (HTTP ${response.status})`);
  }
  if (!response.ok) {
    throw new Error(`HTTP ${response.status}`);
  }
  hideAuthBanner();
  return response.json();
}

/**
 * @brief Extract live combined active power in Watts from status payload.
 * @param {object} application Application object from `/api/status`.
 * @return {number|null} Active power in Watts or `null`.
 */
function resolveLivePowerWatts(application) {
  if (application && application.meters && application.meters.totals) {
    const val = application.meters.totals["Active power"];
    if (val != null && Number.isFinite(Number(val))) {
      return Number(val);
    }
  }
  if (application && application.alerting && application.alerting.power_watts != null) {
    const val = Number(application.alerting.power_watts);
    if (Number.isFinite(val)) {
      return val;
    }
  }
  return null;
}

/**
 * @brief Execute one status poll cycle and refresh all dashboard panels (REQ-077).
 * @satisfies REQ-077
 */
async function poll() {
  try {
    const status = await fetchStatus();
    setConnection(`online (poll every ${POLL_INTERVAL_MS / 1000} s)`, true);
    renderApplication(status.application);
    const labelsChanged = renderMeters(status.application.meters);
    renderGaugeMeters(status.application.meters);
    renderAlerting(status.application.alerting);
    maybeNotifyForeground(status.application.alerting);

    const liveWatts = resolveLivePowerWatts(status.application);
    const serverEpoch =
      status.time && status.time.epoch != null && Number.isFinite(Number(status.time.epoch))
        ? Number(status.time.epoch)
        : Math.floor(Date.now() / 1000);
    const peakWindowSeconds = parsePeakHoldSeconds(status.application);
    const backendPeak =
      status.application && status.application.peak_power
        ? status.application.peak_power
        : null;
    updatePeakHold(liveWatts, serverEpoch, peakWindowSeconds, backendPeak);
    const threshold =
      status.application &&
      status.application.alerting &&
      status.application.alerting.threshold_watts
        ? Number(status.application.alerting.threshold_watts)
        : DEFAULT_THRESHOLD_WATTS;
    appState.lastPowerWatts = liveWatts;
    appState.lastThresholdWatts = threshold;
    appState.lastAlerting = status.application.alerting;
    renderPowerGauge(liveWatts, threshold, status.application.alerting);

    renderThreads(status.threads);
    appState.systemSampledAt = status.system && status.system.sampled_at ? status.system.sampled_at : "";
    renderSystem(status.system);
    renderClock(status.time.epoch);

    if (
      appState.history.live &&
      (!appState.history.lastFetchedAt || Date.now() - appState.history.lastFetchedAt >= HISTORY_REFRESH_MS)
    ) {
      if (labelsChanged && appState.history.data) {
        renderHistoryChart();
      }
      fetchHistory();
    } else if (
      appState.history.data &&
      (labelsChanged || (appState.history.live && appState.history.metric === "power"))
    ) {
      renderHistoryChart();
    }
  } catch (error) {
    setConnection(`offline: ${error.message}`, false);
  }
}

/**
 * @brief Switch active mobile bottom tab (`dashboard`, `history`, `meters`, `system`).
 * @param {string} tab Target tab identifier.
 */
function setActiveTab(tab) {
  appState.activeTab = tab;
  if (elements.dashboard && typeof elements.dashboard.setAttribute === "function") {
    elements.dashboard.setAttribute("data-active-tab", tab);
  }
  if (elements.mobileNav && elements.mobileNav.children) {
    for (const btn of Array.from(elements.mobileNav.children)) {
      const target = btn.getAttribute && btn.getAttribute("data-tab");
      btn.className = `nav-tab${target === tab ? " active" : ""}`;
    }
  }
}

/**
 * @brief Wire all interactive UI event listeners cleanly (idempotent on startup).
 */
function bindControls() {
  const on = (el, eventName, handler) => {
    if (el && typeof el.addEventListener === "function") {
      el.addEventListener(eventName, handler);
    }
  };

  let activeThemePointerId = null;
  let themeDragStartX = NaN;
  let themeDragStartSetting = null;
  let themeDragging = false;
  let themeDragApplied = false;
  let themePointerCaptured = false;
  let suppressThemeClickUntil = 0;

  const focusThemeButton = (setting) => {
    for (const [btn, candidate] of themeSettingButtons()) {
      if (candidate === setting && btn && typeof btn.focus === "function") {
        btn.focus();
        break;
      }
    }
  };

  const handleThemeKeydown = (event) => {
    if (!event || typeof event.key !== "string") {
      return;
    }
    const nextSetting = nextThemeSettingForKey(appState.themeSetting, event.key);
    if (!nextSetting) {
      return;
    }
    if (typeof event.preventDefault === "function") {
      event.preventDefault();
    }
    if (typeof event.stopPropagation === "function") {
      event.stopPropagation();
    }
    setThemeSetting(nextSetting);
    focusThemeButton(nextSetting);
  };

  for (const [sliderBtn, setting] of themeSettingButtons()) {
    on(sliderBtn, "click", (event) => {
      const isKeyboardClick = Boolean(event && event.detail === 0);
      if (!isKeyboardClick && suppressThemeClickUntil > 0) {
        const suppressed = Date.now() <= suppressThemeClickUntil;
        suppressThemeClickUntil = 0;
        if (suppressed) {
          return;
        }
      }
      setThemeSetting(setting);
    });
    on(sliderBtn, "keydown", handleThemeKeydown);
  }

  const switchEl = elements.themeModeSwitch;
  if (switchEl) {
    const readSwitchRect = () =>
      typeof switchEl.getBoundingClientRect === "function" ? switchEl.getBoundingClientRect() : null;
    const resetThemeDrag = (pointerId) => {
      if (themePointerCaptured && pointerId != null && typeof switchEl.releasePointerCapture === "function") {
        try {
          switchEl.releasePointerCapture(pointerId);
        } catch {
          // Ignore pointer capture release errors when capture was already lost.
        }
      }
      activeThemePointerId = null;
      themeDragStartX = NaN;
      themeDragStartSetting = null;
      themeDragging = false;
      themeDragApplied = false;
      themePointerCaptured = false;
    };

    on(switchEl, "keydown", handleThemeKeydown);
    on(switchEl, "pointerdown", (event) => {
      if (!event || (typeof event.button === "number" && event.button !== 0)) {
        return;
      }
      suppressThemeClickUntil = 0;
      activeThemePointerId = event.pointerId != null ? event.pointerId : "default";
      themeDragStartX = Number(event.clientX);
      themeDragStartSetting = themeSettingForPointerX(themeDragStartX, readSwitchRect());
      themeDragging = false;
      themeDragApplied = false;
      themePointerCaptured = false;
    });

    on(switchEl, "pointermove", (event) => {
      if (!event || activeThemePointerId === null) {
        return;
      }
      const eventPointerId = event.pointerId != null ? event.pointerId : "default";
      if (eventPointerId !== activeThemePointerId) {
        return;
      }
      const currentX = Number(event.clientX);
      const targetSetting = themeSettingForPointerX(currentX, readSwitchRect());
      const movedEnough =
        Number.isFinite(currentX) &&
        Number.isFinite(themeDragStartX) &&
        Math.abs(currentX - themeDragStartX) >= THEME_SLIDER_DRAG_THRESHOLD_PX;
      if (!themeDragging && !movedEnough && (!targetSetting || targetSetting === themeDragStartSetting)) {
        return;
      }
      themeDragging = true;
      if (!themePointerCaptured && event.pointerId != null && typeof switchEl.setPointerCapture === "function") {
        try {
          switchEl.setPointerCapture(event.pointerId);
          themePointerCaptured = true;
        } catch {
          // Ignore capture errors on synthetic or unsupported pointer events.
        }
      }
      if (targetSetting && targetSetting !== appState.themeSetting) {
        setThemeSetting(targetSetting);
        themeDragApplied = true;
      }
    });

    on(switchEl, "pointerup", (event) => {
      if (!event || activeThemePointerId === null) {
        return;
      }
      const eventPointerId = event.pointerId != null ? event.pointerId : "default";
      if (eventPointerId !== activeThemePointerId) {
        return;
      }
      const endX = Number(event.clientX);
      const targetSetting = themeSettingForPointerX(endX, readSwitchRect());
      const movedEnough =
        Number.isFinite(endX) &&
        Number.isFinite(themeDragStartX) &&
        Math.abs(endX - themeDragStartX) >= THEME_SLIDER_DRAG_THRESHOLD_PX;
      const crossedSegment = Boolean(targetSetting && themeDragStartSetting && targetSetting !== themeDragStartSetting);
      if (themeDragging || movedEnough || crossedSegment) {
        if (targetSetting && (targetSetting !== appState.themeSetting || !themeDragApplied)) {
          setThemeSetting(targetSetting);
        }
        suppressThemeClickUntil = Date.now() + 350;
      }
      resetThemeDrag(event.pointerId);
    });

    on(switchEl, "pointercancel", (event) => {
      if (activeThemePointerId === null) {
        return;
      }
      resetThemeDrag(event ? event.pointerId : null);
    });
  }

  on(elements.themeDarkToggle, "change", () => {
    const darkEnabled = Boolean(elements.themeDarkToggle && elements.themeDarkToggle.checked);
    const nextTheme = darkEnabled ? "dark" : "light";
    try {
      if (typeof localStorage !== "undefined") {
        localStorage.setItem(THEME_FALLBACK_STORAGE_KEY, darkEnabled ? "1" : "0");
      }
    } catch {
      // Ignore storage quota / privacy mode errors.
    }
    applyTheme(nextTheme, "manual");
  });

  on(elements.authReloadBtn, "click", () => {
    if (window.location && typeof window.location.reload === "function") {
      window.location.reload();
    }
  });

  on(elements.iosInstallDismiss, "click", () => {
    if (elements.iosInstallBanner) {
      elements.iosInstallBanner.hidden = true;
    }
    try {
      if (typeof localStorage !== "undefined") {
        localStorage.setItem(IOS_DISMISS_STORAGE_KEY, "1");
      }
    } catch {
      // Ignore storage quota / privacy mode errors.
    }
  });

  on(elements.gaugeResetPeak, "click", () => {
    const resetEpoch = appState.lastServerEpoch != null
      ? appState.lastServerEpoch
      : Math.floor(Date.now() / 1000);
    appState.peakResetEpoch = resetEpoch;
    if (appState.lastPowerWatts != null && Number.isFinite(Number(appState.lastPowerWatts))) {
      const currentWatts = Math.max(0, Number(appState.lastPowerWatts));
      appState.peakSamples = [{ epoch: resetEpoch, watts: currentWatts }];
      appState.peakPowerWatts = currentWatts;
    } else {
      appState.peakSamples = [];
      appState.peakPowerWatts = 0;
    }
    renderPowerGauge(appState.lastPowerWatts, appState.lastThresholdWatts, appState.lastAlerting);
  });

  on(elements.pushToggleBtn, "click", () => {
    toggleWebPushSubscription();
  });

  on(elements.pushTestBtn, "click", () => {
    sendTestNotification();
  });

  on(elements.pushIosGuideBtn, "click", () => {
    const profile = appState.deviceProfile || detectDeviceProfile();
    if (profile.os !== "ios" || profile.standalone) {
      return;
    }
    try {
      if (typeof localStorage !== "undefined") {
        if (typeof localStorage.removeItem === "function") {
          localStorage.removeItem(IOS_DISMISS_STORAGE_KEY);
        } else if (typeof localStorage.setItem === "function") {
          localStorage.setItem(IOS_DISMISS_STORAGE_KEY, "0");
        }
      }
    } catch {
      // Ignore storage quota / privacy mode errors.
    }
    if (elements.iosInstallBanner) {
      elements.iosInstallBanner.hidden = false;
      if (typeof elements.iosInstallBanner.scrollIntoView === "function") {
        elements.iosInstallBanner.scrollIntoView({ behavior: "smooth", block: "nearest" });
      }
    }
    if (elements.pushIosGuide) {
      elements.pushIosGuide.hidden = false;
    }
  });

  if (elements.historyPresets && elements.historyPresets.children) {
    for (const btn of Array.from(elements.historyPresets.children)) {
      on(btn, "click", () => {
        const rawSpan = Number(btn.getAttribute("data-window")) || 86400;
        const span = appState.history.metric === "energy"
          ? Math.max(ENERGY_MIN_PRESET_SECONDS, rawSpan)
          : rawSpan;
        const now = Math.floor(Date.now() / 1000);
        setHistoryWindow(now - span, now, true);
      });
    }
  }

  on(elements.historyPanPrev, "click", () => {
    const shift = Math.max(MIN_ZOOM_SPAN_SECONDS, Math.round((appState.history.to - appState.history.from) * 0.5));
    setHistoryWindow(appState.history.from - shift, appState.history.to - shift, false);
  });

  on(elements.historyPanNext, "click", () => {
    const shift = Math.max(MIN_ZOOM_SPAN_SECONDS, Math.round((appState.history.to - appState.history.from) * 0.5));
    const now = Math.floor(Date.now() / 1000);
    const nextTo = Math.min(now, appState.history.to + shift);
    const span = appState.history.to - appState.history.from;
    setHistoryWindow(nextTo - span, nextTo, nextTo >= now - 5);
  });

  on(elements.historyLiveBtn, "click", () => {
    const now = Math.floor(Date.now() / 1000);
    setHistoryWindow(now - appState.history.windowSeconds, now, true);
  });

  on(elements.metricEnergyBtn, "click", () => {
    appState.history.metric = "energy";
    if (appState.history.live && appState.history.windowSeconds < ENERGY_MIN_PRESET_SECONDS) {
      const now = Math.floor(Date.now() / 1000);
      setHistoryWindow(now - ENERGY_MIN_PRESET_SECONDS, now, true);
      return;
    }
    syncHistoryControls();
    renderHistoryChart();
    fetchHistory();
  });

  on(elements.metricPowerBtn, "click", () => {
    appState.history.metric = "power";
    syncHistoryControls();
    renderHistoryChart();
    fetchHistory();
  });

  on(elements.scaleLinearBtn, "click", () => {
    appState.history.scale = "linear";
    syncHistoryControls();
    renderHistoryChart();
  });

  on(elements.scaleLogBtn, "click", () => {
    appState.history.scale = "log";
    syncHistoryControls();
    renderHistoryChart();
  });

  on(elements.historyBucket, "change", () => {
    if (appState.history.metric === "energy") {
      syncHistoryControls();
      return;
    }
    appState.history.bucket = elements.historyBucket.value || "auto";
    fetchHistory();
  });

  on(elements.zoomInBtn, "click", () => {
    const zoomed = computeZoomWindow(appState.history.from, appState.history.to, 0.5, 0.5);
    setHistoryWindow(zoomed.from, zoomed.to, false);
  });

  on(elements.zoomOutBtn, "click", () => {
    const zoomed = computeZoomWindow(appState.history.from, appState.history.to, 2.0, 0.5);
    setHistoryWindow(zoomed.from, zoomed.to, false);
  });

  on(elements.zoomResetBtn, "click", () => {
    appState.history.bucket = "auto";
    if (elements.historyBucket) {
      elements.historyBucket.value = "auto";
    }
    const now = Math.floor(Date.now() / 1000);
    setHistoryWindow(now - 86400, now, true);
  });

  on(elements.historyApplyRangeBtn, "click", () => {
    const rawFrom = elements.historyFromInput ? elements.historyFromInput.value : "";
    const rawTo = elements.historyToInput ? elements.historyToInput.value : "";
    const parsedFrom = rawFrom ? Math.floor(new Date(rawFrom).getTime() / 1000) : NaN;
    const parsedTo = rawTo ? Math.floor(new Date(rawTo).getTime() / 1000) : NaN;
    if (Number.isFinite(parsedFrom) && Number.isFinite(parsedTo) && parsedTo > parsedFrom) {
      setHistoryWindow(parsedFrom, parsedTo, false);
    }
  });

  if (elements.mobileNav && elements.mobileNav.children) {
    for (const btn of Array.from(elements.mobileNav.children)) {
      on(btn, "click", () => {
        const tab = btn.getAttribute("data-tab") || "dashboard";
        setActiveTab(tab);
      });
    }
  }

  const refreshProfile = () => {
    applyDeviceProfile(detectDeviceProfile());
    updatePushUi();
  };
  on(window, "resize", refreshProfile);
  on(window, "orientationchange", refreshProfile);
}

// Expose pure helpers on window for deterministic unit tests and inspection.
window.EastronSDMMonitor = {
  THEME_PALETTES,
  getThemePalette,
  getSeriesColor,
  detectThemePreference,
  normalizeThemeSetting,
  readThemeSetting,
  persistThemeSetting,
  resolveThemePreference,
  themeSettingForPointerX,
  nextThemeSettingForKey,
  syncThemeSettingUI,
  applyTheme,
  setThemeSetting,
  detectDeviceProfile,
  isCompactHistoryProfile,
  applyDeviceProfile,
  computeGaugeModel,
  parsePeakHoldSeconds,
  formatPeakWindowLabel,
  prunePeakSamples,
  updatePeakHold,
  computeChartModel,
  computeZoomWindow,
  resolveEnergyBucket,
  formatAxisTime,
  formatBucketDuration,
  deviceDisplayName,
  urlBase64ToUint8Array,
  renderPowerGauge,
  renderGaugeMeters,
  renderHistoryTotals,
  renderHistoryChart,
  syncHistoryControls,
  setHistoryWindow,
  setActiveTab,
  fetchHistory,
  initServiceWorkerAndPush,
  prefetchVapidPublicKey,
  toggleWebPushSubscription,
  sendTestNotification,
  testNotificationFeedback,
  updatePushUi,
  appState,
};

initTheme();
applyDeviceProfile(detectDeviceProfile());
syncHistoryControls();
bindControls();
renderPowerGauge(null, DEFAULT_THRESHOLD_WATTS, null);
initServiceWorkerAndPush();

poll();
setInterval(poll, POLL_INTERVAL_MS);
setInterval(() => renderClock(0), CLOCK_INTERVAL_MS);
