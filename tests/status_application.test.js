"use strict";

/**
 * @file status_application.test.js
 * @brief Node test suite of the embedded status application `app.js`, Service Worker `sw.js`, manifest, and icons (TST-060, TST-069..TST-073, TST-075, TST-078, TST-079).
 * @details Executes `app.js` inside a `node:vm` context built from a lightweight DOM stub, a
 *          scripted `fetch` router, and recorded `setInterval` callbacks so no timer, network, or
 *          browser is involved. Verifies reverse-proxy relative URLs (`./api/*`), `same-origin`
 *          credentials, `401`/`403` proxy re-authentication banner, multi-device detection
 *          (desktop, tablet, iPadOS, mobile/iPhone, standalone PWA), iOS Home-Screen install coach,
 *          270-degree analog pressure-gauge geometry and zones, stacked historical bar chart window,
 *          Energy/Power metric switching, Linear/Log scaling, legend filtering, zoom math,
 *          automatic light/dark theme detection with reactive listeners and conditional dark-theme
 *          fallback toggle, the persisted header theme slider (`Auto`/`Light`/`Dark`) with its
 *          pre-paint inline script, and PWA manifest/icon integrity.
 *          Complexity: O(number of test scenarios).
 * @satisfies DES-134 REQ-069 REQ-077 REQ-095 REQ-096 REQ-097 REQ-110 REQ-120 REQ-121 REQ-122 REQ-123 REQ-124 REQ-125 REQ-126 REQ-127 REQ-128 REQ-129 REQ-132 REQ-133 REQ-144 REQ-145 REQ-146 REQ-147 REQ-148 REQ-149 REQ-150 REQ-151 TST-060 TST-069 TST-070 TST-071 TST-072 TST-073 TST-075 TST-078 TST-079
 */

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { URL } = require("node:url");
const vm = require("node:vm");

const WEB_DIR = path.join(
  __dirname,
  "..",
  "src",
  "eastronsdmmonitor",
  "service",
  "web",
);
const SOURCE = fs.readFileSync(path.join(WEB_DIR, "app.js"), "utf8");
const SW_SOURCE = fs.readFileSync(path.join(WEB_DIR, "sw.js"), "utf8");
const HTML_SOURCE = fs.readFileSync(path.join(WEB_DIR, "index.html"), "utf8");
const CSS_SOURCE = fs.readFileSync(path.join(WEB_DIR, "styles.css"), "utf8");
const MANIFEST_SOURCE = fs.readFileSync(path.join(WEB_DIR, "manifest.webmanifest"), "utf8");

const SAMPLE_EPOCH = 1797156000;
const SAMPLE_ISO = "2026-12-13T10:00:00.000Z";

/**
 * @brief Minimal DOM element supporting children, attributes, style, hidden flag, and event listeners.
 */
class Element {
  /**
   * @param tag Tag name reported by `document.createElement` or `createElementNS`.
   */
  constructor(tag) {
    this.tag = tag;
    this.children = [];
    this.attributes = new Map();
    this.listeners = new Map();
    this.style = {};
    this.className = "";
    this.value = "";
    this.max = 0;
    this.hidden = false;
    this.disabled = false;
    this.checked = false;
    this.ownText = "";
  }

  /** @brief Concatenation of the own text and of every descendant text. */
  get textContent() {
    return this.ownText + this.children.map((child) => child.textContent).join("");
  }

  /** @param value Text replacing the content. */
  set textContent(value) {
    this.ownText = String(value);
    this.children = [];
  }

  /** @brief The application only clears the clock container; any other markup is rejected. */
  set innerHTML(value) {
    assert.equal(value, "", "the application must only clear innerHTML");
    this.ownText = "";
    this.children = [];
  }

  /** @brief Set an attribute value. @param name Attribute name. @param value Attribute value. */
  setAttribute(name, value) {
    this.attributes.set(name, String(value));
  }

  /** @brief Read an attribute value. @param name Attribute name. @return Stored value or null. */
  getAttribute(name) {
    return this.attributes.has(name) ? this.attributes.get(name) : null;
  }

  /** @brief Register an event listener. @param name Event name. @param fn Callback. */
  addEventListener(name, fn) {
    if (!this.listeners.has(name)) {
      this.listeners.set(name, []);
    }
    this.listeners.get(name).push(fn);
  }

  /** @brief Invoke registered listeners for an event. @param name Event name. @param event Payload. */
  dispatch(name, event = {}) {
    for (const fn of this.listeners.get(name) || []) {
      fn(event);
    }
  }

  /** @brief Append one child and return it. @param child Child node. @return The appended node. */
  appendChild(child) {
    this.children.push(child);
    return child;
  }

  /** @brief Append several children. @param children Child nodes. */
  append(...children) {
    this.children.push(...children);
  }

  /** @brief Replace the whole content. @param children Child nodes. */
  replaceChildren(...children) {
    this.ownText = "";
    this.children = children;
  }

  /** @brief `[term, reading]` pairs of a definition list. @return Array of two-element arrays. */
  get pairs() {
    assert.equal(this.tag, "dl", "pairs are read from a dl element");
    const result = [];
    for (let index = 0; index < this.children.length; index += 2) {
      result.push([this.children[index].textContent, this.children[index + 1].textContent]);
    }
    return result;
  }
}

/**
 * @brief Build the element registry standing in for `document`.
 * @return Object exposing `documentElement`, `getElementById`, `createElement`, `createElementNS`, and `createTextNode`.
 */
function createDocument() {
  const byId = new Map();
  const documentElement = new Element("html");
  return {
    documentElement,
    getElementById(id) {
      if (!byId.has(id)) {
        const el = new Element("div");
        if (
          id === "auth-banner" ||
          id === "ios-install-banner" ||
          id === "theme-toggle-wrap" ||
          id === "push-ios-guide" ||
          id === "push-ios-guide-btn" ||
          id === "gauge-meters" ||
          id === "history-totals"
        ) {
          el.hidden = true;
        }
        if (id === "theme-dark-toggle") {
          el.checked = true;
        }
        if (id === "meta-theme-color") {
          el.setAttribute("content", "#0b1120");
        }
        if (id === "meta-color-scheme") {
          el.setAttribute("content", "dark light");
        }
        if (id === "history-bucket") {
          el.value = "auto";
        }
        if (id === "history-presets") {
          const presets = [
            ["900", "15m"],
            ["3600", "1h"],
            ["21600", "6h"],
            ["86400", "24h"],
            ["604800", "7d"],
            ["2592000", "30d"],
            ["7776000", "90d"],
            ["31536000", "1y"],
          ];
          for (const [windowSeconds, label] of presets) {
            const btn = new Element("button");
            btn.className = windowSeconds === "86400" ? "chip active" : "chip";
            btn.setAttribute("data-window", windowSeconds);
            btn.textContent = label;
            el.appendChild(btn);
          }
        }
        byId.set(id, el);
      }
      return byId.get(id);
    },
    createElement: (tag) => new Element(tag),
    createElementNS: (_ns, tag) => new Element(tag),
    createTextNode: (text) => {
      const node = new Element("#text");
      node.textContent = text;
      return node;
    },
  };
}

/**
 * @brief Load the application with scripted status/history responses and optional environment overrides.
 * @param documents Queue consumed by `./api/status` polls; an `Error` or `{ __status }` simulates errors.
 * @param [options] Optional `{ historyResponse, env, storage }` configuration.
 * @return Context handles: `document`, `window`, `intervals`, `requests`, `panel`, and `api`.
 */
function loadApplication(documents, options = {}) {
  const intervals = [];
  const requests = [];
  const document = createDocument();
  const store = new Map(Object.entries(options.storage || {}));
  const env = options.env || {};
  let currentColorScheme = env.colorScheme !== undefined ? env.colorScheme : "dark";
  const mediaListeners = new Map();

  const buildMatchMedia = () => {
    if (env.matchMedia === null) {
      return undefined;
    }
    if (typeof env.matchMedia === "function") {
      return env.matchMedia;
    }
    if (env.matchMediaThrows) {
      return () => {
        throw new Error("matchMedia unsupported");
      };
    }
    return (query) => {
      let matches = false;
      let media = query;
      if (query.includes("standalone")) {
        matches = Boolean(env.standalone);
      } else if (query.includes("coarse")) {
        matches = Boolean(env.coarsePointer);
      } else if (query.includes("prefers-color-scheme")) {
        if (currentColorScheme === "unsupported") {
          media = "not all";
          matches = false;
        } else if (currentColorScheme === "none") {
          matches = false;
        } else if (query.includes("dark")) {
          matches = currentColorScheme === "dark";
        } else if (query.includes("light")) {
          matches = currentColorScheme === "light";
        }
      }
      const mql = {
        media,
        matches,
      };
      const register = (fn) => {
        if (!mediaListeners.has(query)) {
          mediaListeners.set(query, []);
        }
        mediaListeners.get(query).push(fn);
      };
      if (env.legacyMediaListener) {
        mql.addListener = (fn) => register(fn);
      } else {
        mql.addEventListener = (name, fn) => {
          if (name === "change") {
            register(fn);
          }
        };
      }
      return mql;
    };
  };

  const setColorScheme = (nextScheme) => {
    currentColorScheme = nextScheme;
    for (const [query, callbacks] of mediaListeners.entries()) {
      const nextMatches =
        (query.includes("dark") && nextScheme === "dark") ||
        (query.includes("light") && nextScheme === "light");
      for (const fn of callbacks) {
        fn({ media: query, matches: nextMatches });
      }
    }
  };

  const windowObj = {
    location: {
      hostname: "monitor.example.com",
      reload: typeof options.onReload === "function" ? options.onReload : () => {},
    },
    innerWidth: env.innerWidth != null ? env.innerWidth : 1440,
    innerHeight: env.innerHeight != null ? env.innerHeight : 900,
    matchMedia: buildMatchMedia(),
    addEventListener: () => {},
  };
  if (options.pushManager !== false) {
    windowObj.PushManager = function PushManager() {};
  }

  const navigatorObj = {
    userAgent: env.userAgent || "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/130.0",
    platform: env.platform || "Linux x86_64",
    maxTouchPoints: env.maxTouchPoints != null ? env.maxTouchPoints : 0,
    standalone: Boolean(env.navigatorStandalone),
  };
  if (options.serviceWorker) {
    navigatorObj.serviceWorker = options.serviceWorker;
  }

  const storageObj = options.storageThrows
    ? {
        getItem: () => {
          throw new Error("storage blocked");
        },
        setItem: () => {
          throw new Error("storage blocked");
        },
        removeItem: () => {
          throw new Error("storage blocked");
        },
      }
    : {
        getItem: (k) => (store.has(k) ? store.get(k) : null),
        setItem: (k, v) => store.set(k, String(v)),
        removeItem: (k) => store.delete(k),
      };

  const vmGlobals = {
    document,
    window: windowObj,
    navigator: navigatorObj,
    URLSearchParams,
    atob,
    localStorage: storageObj,
    fetch: async (url, opts) => {
      requests.push({ url, options: opts });
      if (typeof options.onFetch === "function") {
        options.onFetch(String(url), opts);
      }
      if (String(url).startsWith("./api/push/")) {
        const handler = options.pushFetch;
        if (typeof handler === "function") {
          return handler(String(url), opts);
        }
        return { ok: true, status: 200, json: async () => ({}) };
      }
      if (String(url).startsWith("./api/history")) {
        const body = options.historyResponse || {
          from: SAMPLE_EPOCH - 3600,
          to: SAMPLE_EPOCH,
          bucket_seconds: 300,
          available_from: SAMPLE_EPOCH - 3600,
          available_to: SAMPLE_EPOCH,
          total_energy_wh: 0,
          devices: [],
          buckets: [],
        };
        return { ok: true, status: 200, json: async () => body };
      }
      const next = documents.shift();
      if (next instanceof Error) {
        throw next;
      }
      if (next && typeof next.__status === "number") {
        return {
          ok: next.__status >= 200 && next.__status < 300,
          status: next.__status,
          json: async () => next.body || {},
        };
      }
      return { ok: true, status: 200, json: async () => next };
    },
    setInterval: (callback, delay) => {
      intervals.push({ callback, delay });
      return intervals.length;
    },
  };
  if (options.notification) {
    vmGlobals.Notification = options.notification;
  }
  const context = vm.createContext(vmGlobals);
  vm.runInContext(
    "Number.prototype.toLocaleString = function toLocaleStringPinned() { return String(this); };",
    context,
  );
  vm.runInContext(SOURCE, context, { filename: "app.js" });
  return {
    document,
    window: windowObj,
    intervals,
    requests,
    storage: store,
    setColorScheme,
    panel: document.getElementById("meters"),
    api: windowObj.EastronSDMMonitor,
  };
}

/**
 * @brief Let the pending microtasks of one started poll complete.
 * @return Promise resolved on the next macrotask.
 */
function settled() {
  return new Promise((resolve) => setImmediate(resolve));
}

/**
 * @brief Build one status document around a meter view and optional alerting snapshot.
 * @param meters Value of `application.meters`.
 * @param alerting Value of `application.alerting`.
 * @return Complete `/api/status` document.
 */
function statusWith(meters, alerting = null) {
  return {
    application: {
      name: "eastronsdmmonitor",
      version: "0.0.0",
      pid: 1,
      state: "running",
      started_at: SAMPLE_ISO,
      uptime_seconds: 1,
      reloads: 0,
      soft_restarts: 0,
      configuration: {},
      meters,
      alerting,
    },
    threads: [],
    time: { utc: SAMPLE_ISO, epoch: SAMPLE_EPOCH },
    system: null,
  };
}

const TWO_METERS = {
  devices: [
    {
      id: "192.0.2.10:1470/1",
      epoch: SAMPLE_EPOCH,
      error: null,
      values: { "Active power": 1200.5, Current: 5.25, "Phase angle": null },
    },
    {
      id: "192.0.2.11:1470/3",
      epoch: SAMPLE_EPOCH,
      error: "timed out",
      values: { "Active power": 300, Current: 2, "Phase angle": 0 },
    },
  ],
  totals: { "Active power": 1500.5, Current: 7.25 },
  units: { "Active power": "W", Current: "A", "Phase angle": "°" },
};

const SAMPLE_HISTORY = {
  from: SAMPLE_EPOCH - 3600,
  to: SAMPLE_EPOCH,
  bucket_seconds: 900,
  available_from: SAMPLE_EPOCH - 7200,
  available_to: SAMPLE_EPOCH,
  total_energy_wh: 1500,
  devices: [
    { id: "192.0.2.10:1470/1", index: 0, total_energy_wh: 1000 },
    { id: "192.0.2.11:1470/3", index: 1, total_energy_wh: 500 },
  ],
  buckets: [
    {
      start: SAMPLE_EPOCH - 3600,
      end: SAMPLE_EPOCH - 2700,
      total_energy_wh: 300,
      total_avg_power_w: 1200,
      total_peak_power_w: 1400,
      by_device: {
        "192.0.2.10:1470/1": { energy_wh: 200, avg_power_w: 800, peak_power_w: 900, samples: 10 },
        "192.0.2.11:1470/3": { energy_wh: 100, avg_power_w: 400, peak_power_w: 500, samples: 10 },
      },
    },
    {
      start: SAMPLE_EPOCH - 2700,
      end: SAMPLE_EPOCH - 1800,
      total_energy_wh: 1200,
      total_avg_power_w: 4800,
      total_peak_power_w: 5100,
      by_device: {
        "192.0.2.10:1470/1": { energy_wh: 800, avg_power_w: 3200, peak_power_w: 3400, samples: 10 },
        "192.0.2.11:1470/3": { energy_wh: 400, avg_power_w: 1600, peak_power_w: 1700, samples: 10 },
      },
    },
  ],
};

// @satisfies REQ-069 REQ-077 REQ-120 TST-060 TST-069
test("the application uses strictly relative reverse-proxy URLs with same-origin credentials", async () => {
  const app = loadApplication([statusWith(null), statusWith(null)]);
  await settled();
  const statusRequests = app.requests.filter((req) => req.url === "./api/status");
  assert.equal(statusRequests.length, 1);
  assert.equal(statusRequests[0].options.cache, "no-store");
  assert.equal(statusRequests[0].options.credentials, "same-origin");
  assert.equal(statusRequests[0].options.headers.Accept, "application/json");
  assert.deepEqual(
    app.intervals.map((interval) => interval.delay),
    [2000, 1000],
    "poll every two seconds (REQ-077) and refresh the clock every second",
  );
  await app.intervals[0].callback();
  const updatedStatusReqs = app.requests.filter((req) => req.url === "./api/status");
  assert.equal(updatedStatusReqs.length, 2);
  assert.ok(
    !/__REST_PORT__|18080|18081|http:\/\/(?!www\.w3\.org\/2000\/svg)/i.test(SOURCE),
    "no hardcoded ports or http:// fetch origins",
  );
  assert.ok(!/TcpStream|1470|\/unit|modbus/i.test(SOURCE), "no acquisition code in the application");
  assert.equal(app.document.getElementById("connection").textContent, "online (poll every 2 s)");
});

// @satisfies REQ-120 TST-069
test("HTTP 401 and 403 proxy responses surface the re-authentication banner cleanly", async () => {
  assert.match(
    HTML_SOURCE,
    /id="auth-banner-text"[^>]*>[^<]*mTLS client certificate/i,
    "static auth banner mentions mTLS client certificate",
  );
  const app = loadApplication([
    { __status: 401 },
    statusWith(TWO_METERS),
    { __status: 403 },
  ]);
  await settled();
  const authBanner = app.document.getElementById("auth-banner");
  assert.equal(authBanner.hidden, false, "401 shows auth banner");
  const text401 = app.document.getElementById("auth-banner-text").textContent;
  assert.match(text401, /401/);
  assert.match(text401, /re-authenticate or re-present your mTLS client certificate/i);

  await app.intervals[0].callback();
  assert.equal(authBanner.hidden, true, "successful poll hides auth banner");

  await app.intervals[0].callback();
  assert.equal(authBanner.hidden, false, "403 shows auth banner");
  const text403 = app.document.getElementById("auth-banner-text").textContent;
  assert.match(text403, /403/);
  assert.match(text403, /re-authenticate or re-present your mTLS client certificate/i);
});

// @satisfies REQ-096 REQ-097 TST-060
test("individual metrics render with units, placeholders, timestamps, and the combined totals", async () => {
  const app = loadApplication([statusWith(TWO_METERS)]);
  await settled();
  const articles = app.panel.children;
  assert.deepEqual(
    articles.map((article) => article.children[0].textContent),
    ["192.0.2.10:1470/1", "192.0.2.11:1470/3", "Combined"],
  );
  const [first, second, combined] = articles;
  assert.equal(first.children[1].textContent, SAMPLE_ISO, "sample timestamp without error");
  assert.deepEqual(first.children[2].pairs, [
    ["Active power", "1200.5 W"],
    ["Current", "5.25 A"],
    ["Phase angle", "—"],
  ]);
  assert.equal(second.children[1].textContent, `${SAMPLE_ISO} — timed out`, "error appended to the timestamp");
  assert.deepEqual(second.children[2].pairs, [
    ["Active power", "300 W"],
    ["Current", "2 A"],
    ["Phase angle", "0 °"],
  ]);
  assert.equal(combined.children.length, 2, "the combined group carries no timestamp paragraph");
  assert.deepEqual(combined.children[1].pairs, [
    ["Active power", "1500.5 W"],
    ["Current", "7.25 A"],
  ]);
});

// @satisfies REQ-096 REQ-097 TST-060
test("placeholders precede the first sample and cover devices without data", async () => {
  const app = loadApplication([
    statusWith(null),
    statusWith({ devices: [], totals: {}, units: {} }),
    statusWith({
      devices: [{ id: "192.0.2.10:1470/1", epoch: null, error: null, values: { "Active power": null } }],
      totals: { "Active power": null },
      units: { "Active power": "W" },
    }),
  ]);
  await settled();
  assert.equal(app.panel.textContent, "Waiting for meter data…", "no view published yet");
  await app.intervals[0].callback();
  assert.equal(app.panel.textContent, "No meters configured.");
  await app.intervals[0].callback();
  const [device, combined] = app.panel.children;
  assert.equal(device.children[1].textContent, "Waiting for first sample");
  assert.deepEqual(device.children[2].pairs, [["Active power", "—"]]);
  assert.deepEqual(combined.children[1].pairs, [["Active power", "—"]], "a missing contributor voids the total");
});

// @satisfies REQ-077 TST-060
test("a failed poll marks the connection offline and keeps the last cached rendering", async () => {
  const app = loadApplication([statusWith(TWO_METERS), new Error("boom")]);
  await settled();
  await app.intervals[0].callback();
  const badge = app.document.getElementById("connection");
  assert.equal(badge.textContent, "offline: boom");
  assert.equal(badge.className, "badge offline");
  assert.equal(app.panel.children.length, 3, "the cached meter panel is not cleared");
  assert.deepEqual(app.panel.children[2].children[1].pairs, [
    ["Active power", "1500.5 W"],
    ["Current", "7.25 A"],
  ]);
});

// @satisfies REQ-110 TST-060
test("alerting panel renders configured settings, hysteresis progress, and Web Push summary", async () => {
  const arming = {
    state: "arming",
    power_watts: 4500,
    threshold_watts: 4200,
    check_seconds: 15,
    hysteresis_seconds: 60,
    hysteresis_elapsed_seconds: 30,
    hysteresis_remaining_seconds: 30,
    armed_since: null,
    armed_duration_seconds: 0,
    last_check_at: SAMPLE_ISO,
    last_transition_at: SAMPLE_ISO,
    pushover: {
      configured: true,
      priority: 1,
      last_sent_at: null,
      last_event: null,
      last_error: null,
    },
    physical_alarm: {
      configured: true,
      device: "192.0.2.11:1470/5",
      coil: 0,
      active: false,
      last_error: null,
    },
    web_push: {
      enabled: true,
      subscription_count: 2,
      last_outcome: "delivered (2)",
      last_sent_at: SAMPLE_ISO,
      last_error: null,
    },
  };
  const armed = {
    ...arming,
    state: "armed",
    hysteresis_elapsed_seconds: 0,
    hysteresis_remaining_seconds: 0,
    armed_since: SAMPLE_ISO,
    armed_duration_seconds: 95,
    pushover: {
      configured: true,
      priority: 1,
      last_sent_at: SAMPLE_ISO,
      last_event: "armed",
      last_error: null,
    },
    physical_alarm: {
      ...arming.physical_alarm,
      active: true,
    },
  };
  const disarming = {
    ...armed,
    state: "disarming",
    power_watts: 2100,
    hysteresis_elapsed_seconds: 15,
    hysteresis_remaining_seconds: 45,
    web_push: {...armed.web_push, subscription_count: 0},
  };
  const app = loadApplication([
    statusWith(TWO_METERS, arming),
    statusWith(TWO_METERS, armed),
    statusWith(TWO_METERS, disarming),
  ]);
  await settled();
  const alertingPanel = app.document.getElementById("alerting-panel");
  assert.equal(alertingPanel.children[0].children[0].className, "badge alert-arming");
  assert.equal(alertingPanel.children[0].children[0].textContent, "Arming (hysteresis)");
  assert.equal(alertingPanel.children[1].className, "hysteresis");
  assert.equal(
    alertingPanel.children[1].children[0].textContent,
    "Hysteresis arming: 30 s / 60 s (30 s remaining)",
  );
  assert.equal(alertingPanel.children[1].children[1].value, 30);
  assert.equal(alertingPanel.children[1].children[1].max, 60);
  assert.deepEqual(alertingPanel.children[2].pairs, [
    ["Power / Threshold", "4500 W / 4200 W"],
    ["Check interval", "15 s"],
    ["Hysteresis window", "60 s"],
    ["Armed since (UTC)", "—"],
    ["Last evaluation (UTC)", SAMPLE_ISO],
    ["Pushover", "Configured (priority 1)"],
    ["Physical RS-485 alarm", "192.0.2.11:1470/5 (coil 0) — INACTIVE"],
    ["Web Push (PWA)", `2 subscriber(s) — delivered (2) at ${SAMPLE_ISO}`],
  ]);
  assert.equal(app.document.getElementById("push-subscriber-count").textContent, "Web Push: enabled (2 subscribed)");

  await app.intervals[0].callback();
  assert.equal(alertingPanel.children[0].children[0].className, "badge alert-armed");
  assert.equal(alertingPanel.children[0].children[0].textContent, "Alarm Armed");
  assert.equal(alertingPanel.children[0].children[1].textContent, "active 0:01:35");
  assert.equal(alertingPanel.children.length, 2, "no hysteresis bar while solidly armed");

  await app.intervals[0].callback();
  assert.equal(alertingPanel.children[0].children[0].className, "badge alert-disarming");
  assert.equal(
    app.document.getElementById("push-subscriber-count").textContent,
    "Web Push: enabled (0 subscribed)",
  );
  assert.equal(
    alertingPanel.children[1].children[0].textContent,
    "Hysteresis disarming: 15 s / 60 s (45 s remaining)",
  );
});

// @satisfies REQ-121 REQ-122 TST-069
test("device detection accurately classifies desktop, tablet, iPadOS, iPhone Safari, and iOS PWA", async () => {
  const app = loadApplication([statusWith(null)], {
    env: {
      userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148 Safari/604.1",
      platform: "iPhone",
      maxTouchPoints: 5,
      innerWidth: 390,
      innerHeight: 844,
      coarsePointer: true,
      standalone: false,
    },
  });
  await settled();
  assert.equal(app.document.documentElement.getAttribute("data-device"), "mobile");
  assert.equal(app.document.documentElement.getAttribute("data-os"), "ios");
  assert.equal(app.document.documentElement.getAttribute("data-standalone"), "false");
  assert.equal(app.document.documentElement.getAttribute("data-orientation"), "portrait");
  assert.equal(app.document.getElementById("ios-install-banner").hidden, false, "iOS Safari shows install guide");

  const ipadProfile = app.api.detectDeviceProfile({
    userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Safari/605.1.15",
    platform: "MacIntel",
    maxTouchPoints: 5,
    innerWidth: 820,
    innerHeight: 1180,
    coarsePointer: true,
    standalone: false,
  });
  assert.equal(ipadProfile.deviceType, "tablet");
  assert.equal(ipadProfile.os, "ios");

  const iphonePwa = app.api.detectDeviceProfile({
    userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)",
    platform: "iPhone",
    maxTouchPoints: 5,
    innerWidth: 390,
    innerHeight: 844,
    coarsePointer: true,
    standalone: true,
  });
  assert.equal(iphonePwa.deviceType, "mobile");
  assert.equal(iphonePwa.os, "ios");
  assert.equal(iphonePwa.standalone, true);
  app.api.applyDeviceProfile(iphonePwa);
  assert.equal(app.document.getElementById("ios-install-banner").hidden, true, "standalone PWA hides install guide");

  const androidPhone = app.api.detectDeviceProfile({
    userAgent: "Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 Mobile Safari/537.36",
    platform: "Linux armv8l",
    maxTouchPoints: 5,
    innerWidth: 412,
    innerHeight: 915,
    coarsePointer: true,
    standalone: false,
  });
  assert.equal(androidPhone.deviceType, "mobile");
  assert.equal(androidPhone.os, "android");

  const desktopLinux = app.api.detectDeviceProfile({
    userAgent: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/130.0",
    platform: "Linux x86_64",
    maxTouchPoints: 0,
    innerWidth: 1440,
    innerHeight: 900,
    coarsePointer: false,
    standalone: false,
  });
  assert.equal(desktopLinux.deviceType, "desktop");
  assert.equal(desktopLinux.os, "linux");
  assert.equal(desktopLinux.inputMode, "pointer");
});

// @satisfies REQ-124 TST-070
test("analog pressure-gauge model computes 270-degree geometry, green/yellow/red zones, clamping, and peak hold", async () => {
  const app = loadApplication([statusWith(TWO_METERS)]);
  await settled();
  const { computeGaugeModel } = app.api;

  // Normal zone (< 80% of 4200 W = 3360 W)
  const normal = computeGaugeModel(2000, 4200, { peakWatts: 3500 });
  assert.equal(normal.startAngle, -135);
  assert.equal(normal.endAngle, 135);
  assert.equal(normal.yellowStartWatts, 3360);
  assert.equal(normal.maxScaleWatts, 6000);
  assert.equal(normal.zone, "normal");
  assert.equal(normal.overRange, false);
  assert.ok(normal.yellowStartAngle < normal.thresholdAngle);
  assert.ok(normal.thresholdAngle < normal.endAngle);
  assert.ok(normal.needleAngle > -135 && normal.needleAngle < normal.yellowStartAngle);
  assert.ok(normal.peakAngle > normal.yellowStartAngle && normal.peakAngle < normal.thresholdAngle);

  // Yellow warning margin zone (80%..100% of T)
  const warning = computeGaugeModel(3800, 4200);
  assert.equal(warning.zone, "warning");
  assert.equal(warning.overRange, false);
  assert.ok(warning.needleAngle >= warning.yellowStartAngle && warning.needleAngle < warning.thresholdAngle);

  // Red alert zone (>= T)
  const alert = computeGaugeModel(4600, 4200);
  assert.equal(alert.zone, "alert");
  assert.equal(alert.overRange, false);
  assert.ok(alert.needleAngle >= alert.thresholdAngle && alert.needleAngle < alert.endAngle);

  // Over-range clamping (> maxScale)
  const over = computeGaugeModel(9500, 4200);
  assert.equal(over.zone, "alert");
  assert.equal(over.overRange, true);
  assert.equal(over.needleAngle, 135, "needle clamps at +135 deg");

  // SVG gauge rendered into DOM
  const gaugeSvg = app.document.getElementById("power-gauge").children[0];
  assert.equal(gaugeSvg.tag, "svg");
  const zonePaths = gaugeSvg.children.filter((c) => c.tag === "path" && c.getAttribute("data-zone"));
  assert.deepEqual(
    zonePaths.map((p) => p.getAttribute("data-zone")),
    ["normal", "warning", "alert"],
  );
});

// @satisfies REQ-125 REQ-126 REQ-127 TST-071
test("stacked historical bar chart computes Energy/Power metrics, Linear/Log scales, legend filtering, and zoom bounds", async () => {
  const app = loadApplication([statusWith(TWO_METERS)], { historyResponse: SAMPLE_HISTORY });
  await settled();
  const { computeChartModel, computeZoomWindow } = app.api;

  // Linear Energy stacked model
  const energyLinear = computeChartModel(SAMPLE_HISTORY, {
    metric: "energy",
    scale: "linear",
    hiddenDevices: new Set(),
    thresholdWatts: 4200,
  });
  assert.equal(energyLinear.bars.length, 2);
  assert.equal(energyLinear.bars[0].total, 300);
  assert.equal(energyLinear.bars[1].total, 1200);
  assert.equal(energyLinear.bars[1].rects.length, 2, "two stacked meter segments");
  assert.equal(energyLinear.thresholdLineY, null, "no power threshold line in Energy mode");

  // Logarithmic Energy model handles values monotonically without NaN
  const energyLog = computeChartModel(SAMPLE_HISTORY, {
    metric: "energy",
    scale: "log",
    hiddenDevices: new Set(),
    thresholdWatts: 4200,
  });
  assert.ok(energyLog.bars[1].totalH > energyLog.bars[0].totalH);
  assert.ok(
    energyLog.bars[0].totalH / energyLog.bars[1].totalH > energyLinear.bars[0].totalH / energyLinear.bars[1].totalH,
    "log scale compresses ratio between smaller and larger bars",
  );

  // Power mode adds red alert threshold line
  const powerLinear = computeChartModel(SAMPLE_HISTORY, {
    metric: "power",
    scale: "linear",
    hiddenDevices: new Set(),
    thresholdWatts: 4200,
  });
  assert.equal(powerLinear.bars[1].total, 4800);
  assert.ok(powerLinear.thresholdLineY != null, "alert threshold line rendered in Power mode");

  // Clickable legend filtering excludes hidden device from stacked totals
  const filtered = computeChartModel(SAMPLE_HISTORY, {
    metric: "energy",
    scale: "linear",
    hiddenDevices: new Set(["192.0.2.11:1470/3"]),
    thresholdWatts: 4200,
  });
  assert.equal(filtered.bars[0].total, 200);
  assert.equal(filtered.bars[1].total, 800);
  assert.equal(filtered.bars[1].rects.length, 1);

  // Zoom window calculation (in, out, and minimum 60s clamping)
  const zoomedIn = computeZoomWindow(1000, 4600, 0.5, 0.5);
  assert.equal(zoomedIn.to - zoomedIn.from, 1800);
  assert.equal(zoomedIn.from, 1900);
  assert.equal(zoomedIn.to, 3700);
  const clamped = computeZoomWindow(1000, 1080, 0.25, 0.5, 60);
  assert.equal(clamped.to - clamped.from, 60, "zoom span clamps at minimum 60s");
});

// @satisfies DES-134 REQ-122 REQ-123 TST-069 TST-072
test("PWA manifest, HTML iOS metadata, Service Worker, and multi-format icon assets are valid", () => {
  const manifest = JSON.parse(MANIFEST_SOURCE);
  assert.equal(manifest.display, "standalone");
  assert.equal(manifest.start_url, "./");
  assert.equal(manifest.scope, "./");
  assert.ok(manifest.icons.length >= 4, "manifest includes all raster PWA icons");
  assert.ok(
    manifest.icons.every((icon) => icon.type === "image/png"),
    "manifest icons are PNG-only so iOS Safari never picks an unrasterizable SVG",
  );
  assert.ok(
    !manifest.icons.some((icon) => icon.type === "image/svg+xml"),
    "manifest excludes image/svg+xml icon entry",
  );
  assert.ok(manifest.icons.some((icon) => icon.sizes === "192x192" && icon.purpose === "any"));
  assert.ok(manifest.icons.some((icon) => icon.sizes === "512x512" && icon.purpose === "maskable"));

  assert.match(HTML_SOURCE, /viewport-fit=cover/);
  assert.match(HTML_SOURCE, /apple-mobile-web-app-capable/);
  assert.match(HTML_SOURCE, /black-translucent/);
  assert.match(HTML_SOURCE, /<link\s+rel="manifest"\s+href="\.\/manifest\.webmanifest"\s+crossorigin="use-credentials">/);
  assert.match(HTML_SOURCE, /<link\s+rel="apple-touch-icon"\s+href="\.\/icons\/apple-touch-icon-180\.png">/);
  assert.match(
    HTML_SOURCE,
    /<link\s+rel="apple-touch-icon-precomposed"\s+sizes="180x180"\s+href="\.\/icons\/apple-touch-icon-180\.png">/,
  );
  const icon180Idx = HTML_SOURCE.indexOf('sizes="180x180"');
  const icon167Idx = HTML_SOURCE.indexOf('sizes="167x167"');
  const icon152Idx = HTML_SOURCE.indexOf('sizes="152x152"');
  assert.ok(icon180Idx > 0 && icon167Idx > icon180Idx && icon152Idx > icon167Idx, "apple-touch-icon links prioritize 180x180");
  assert.match(HTML_SOURCE, /Open as Web App/);
  assert.match(HTML_SOURCE, /id="push-ios-guide"/);
  assert.match(HTML_SOURCE, /id="push-ios-guide-btn"/);
  assert.match(HTML_SOURCE, /src="\.\/app\.js"/);

  assert.match(SW_SOURCE, /CACHE_NAME\s*=\s*"eastronsdmmonitor-shell-v9"/);
  assert.match(SW_SOURCE, /"\.\/apple-touch-icon\.png"/, "Service Worker precaches root apple-touch-icon.png");
  assert.match(SW_SOURCE, /"\.\/icons\/apple-touch-icon-180\.png"/, "Service Worker precaches 180x180 apple-touch-icon");
  assert.match(SW_SOURCE, /\/api\//, "Service Worker bypasses /api/* cache");
  assert.match(SW_SOURCE, /addEventListener\("push"/);
  assert.match(SW_SOURCE, /addEventListener\("notificationclick"/);
  assert.match(SW_SOURCE, /addEventListener\("pushsubscriptionchange"/);
  assert.match(SW_SOURCE, /setAppBadge/);

  assert.match(
    CSS_SOURCE,
    /html,\s*body\s*\{[^}]*background-color:\s*var\(--bg\);[^}]*radial-gradient\(/s,
    "html/body sets solid background-color before radial-gradient",
  );
  assert.match(
    CSS_SOURCE,
    /html,\s*body\s*\{[^}]*overflow-x:\s*clip;/s,
    "html/body uses overflow-x: clip so position: sticky works on iOS WebKit",
  );
  assert.doesNotMatch(
    CSS_SOURCE,
    /html,\s*body\s*\{[^}]*overflow-x:\s*hidden;/s,
    "html/body must not use overflow-x: hidden",
  );
  assert.match(
    CSS_SOURCE,
    /html\[data-os="ios"\]\[data-standalone="true"\]\s+\.app-header\s*\{[^}]*background:\s*var\(--bg\);[^}]*backdrop-filter:\s*none;[^}]*-webkit-backdrop-filter:\s*none;[^}]*padding-top:\s*calc\(1\.15rem \+ var\(--safe-top\)\);/s,
    "iOS standalone PWA header uses opaque background, disables backdrop-filter double-blur, and clears status bar",
  );

  const requiredIcons = [
    "icon.svg",
    "icon-maskable.svg",
    "favicon.ico",
    "favicon-16.png",
    "favicon-32.png",
    "apple-touch-icon-152.png",
    "apple-touch-icon-167.png",
    "apple-touch-icon-180.png",
    "icon-192.png",
    "icon-512.png",
    "icon-maskable-192.png",
    "icon-maskable-512.png",
    "badge-96.png",
  ];
  for (const name of requiredIcons) {
    const filePath = path.join(WEB_DIR, "icons", name);
    assert.ok(fs.existsSync(filePath), `icon ${name} exists`);
    const bytes = fs.readFileSync(filePath);
    assert.ok(bytes.length > 64, `icon ${name} is non-empty`);
    if (name.endsWith(".png")) {
      assert.deepEqual(bytes.subarray(0, 4), Buffer.from([0x89, 0x50, 0x4e, 0x47]), `${name} has PNG magic`);
    }
  }
});

// @satisfies REQ-128 REQ-129 TST-073
test("automatic prefers-color-scheme detection hides fallback flag and reacts live to theme changes", async () => {
  // Light preference detected automatically
  const lightApp = loadApplication([statusWith(TWO_METERS)], {
    env: { colorScheme: "light" },
    historyResponse: SAMPLE_HISTORY,
  });
  await settled();
  assert.equal(lightApp.document.documentElement.getAttribute("data-theme"), "light");
  assert.equal(lightApp.document.documentElement.getAttribute("data-theme-mode"), "auto");
  assert.equal(lightApp.document.getElementById("theme-toggle-wrap").hidden, true, "fallback toggle hidden in auto mode");
  assert.equal(lightApp.document.getElementById("theme-dark-toggle").checked, false);
  assert.equal(lightApp.document.getElementById("meta-theme-color").getAttribute("content"), "#f1f5f9");
  assert.equal(lightApp.document.getElementById("meta-color-scheme").getAttribute("content"), "light");

  // Reactive OS switch from light -> dark updates DOM, metadata, and stays in auto mode
  lightApp.setColorScheme("dark");
  assert.equal(lightApp.document.documentElement.getAttribute("data-theme"), "dark");
  assert.equal(lightApp.document.documentElement.getAttribute("data-theme-mode"), "auto");
  assert.equal(lightApp.document.getElementById("theme-toggle-wrap").hidden, true);
  assert.equal(lightApp.document.getElementById("theme-dark-toggle").checked, true);
  assert.equal(lightApp.document.getElementById("meta-theme-color").getAttribute("content"), "#0b1120");
  assert.equal(lightApp.document.getElementById("meta-color-scheme").getAttribute("content"), "dark");

  // Legacy MediaQueryList.addListener fallback also reacts live
  const legacyApp = loadApplication([statusWith(TWO_METERS)], {
    env: { colorScheme: "dark", legacyMediaListener: true },
  });
  await settled();
  assert.equal(legacyApp.document.documentElement.getAttribute("data-theme"), "dark");
  assert.equal(legacyApp.document.getElementById("theme-toggle-wrap").hidden, true);
  legacyApp.setColorScheme("light");
  assert.equal(legacyApp.document.documentElement.getAttribute("data-theme"), "light");
  assert.equal(legacyApp.document.documentElement.getAttribute("data-theme-mode"), "auto");
  assert.equal(legacyApp.document.getElementById("theme-toggle-wrap").hidden, true);
});

// @satisfies REQ-128 REQ-129 TST-073
test("unavailable automatic detection shows dark-theme fallback flag enabled by default with localStorage persistence", async () => {
  // Missing matchMedia activates manual mode with dark theme checked by default
  const noMatchMediaApp = loadApplication([statusWith(TWO_METERS)], {
    env: { matchMedia: null },
    historyResponse: SAMPLE_HISTORY,
  });
  await settled();
  assert.equal(noMatchMediaApp.document.documentElement.getAttribute("data-theme"), "dark");
  assert.equal(noMatchMediaApp.document.documentElement.getAttribute("data-theme-mode"), "manual");
  assert.equal(noMatchMediaApp.document.getElementById("theme-toggle-wrap").hidden, false, "fallback toggle visible when auto detection unavailable");
  assert.equal(noMatchMediaApp.document.getElementById("theme-dark-toggle").checked, true, "dark theme enabled by default");

  // Unchecking the fallback toggle switches to light theme and persists best-effort
  const toggle = noMatchMediaApp.document.getElementById("theme-dark-toggle");
  toggle.checked = false;
  toggle.dispatch("change");
  assert.equal(noMatchMediaApp.document.documentElement.getAttribute("data-theme"), "light");
  assert.equal(noMatchMediaApp.document.documentElement.getAttribute("data-theme-mode"), "manual");
  assert.equal(noMatchMediaApp.document.getElementById("theme-toggle-wrap").hidden, false);
  assert.equal(noMatchMediaApp.document.getElementById("meta-theme-color").getAttribute("content"), "#f1f5f9");
  assert.equal(noMatchMediaApp.storage.get("eastronsdm_fallback_dark_theme"), "0");

  // Reloading in unsupported environment restores persisted light preference
  const restoredLightApp = loadApplication([statusWith(null)], {
    env: { colorScheme: "unsupported" },
    storage: { eastronsdm_fallback_dark_theme: "0" },
  });
  await settled();
  assert.equal(restoredLightApp.document.documentElement.getAttribute("data-theme"), "light");
  assert.equal(restoredLightApp.document.documentElement.getAttribute("data-theme-mode"), "manual");
  assert.equal(restoredLightApp.document.getElementById("theme-toggle-wrap").hidden, false);
  assert.equal(restoredLightApp.document.getElementById("theme-dark-toggle").checked, false);

  // Throwing matchMedia and throwing localStorage degrade safely to manual dark default without errors
  const resilientApp = loadApplication([statusWith(null)], {
    env: { matchMediaThrows: true },
    storageThrows: true,
  });
  await settled();
  assert.equal(resilientApp.document.documentElement.getAttribute("data-theme"), "dark");
  assert.equal(resilientApp.document.documentElement.getAttribute("data-theme-mode"), "manual");
  assert.equal(resilientApp.document.getElementById("theme-toggle-wrap").hidden, false);
  assert.equal(resilientApp.document.getElementById("theme-dark-toggle").checked, true);
  const resilientToggle = resilientApp.document.getElementById("theme-dark-toggle");
  resilientToggle.checked = false;
  resilientToggle.dispatch("change");
  assert.equal(resilientApp.document.documentElement.getAttribute("data-theme"), "light");
});

// @satisfies REQ-128 REQ-129 TST-073
test("SVG gauge and stacked history chart synchronize dark and light palettes with HTML/CSS anti-FOUC theme tokens", async () => {
  const app = loadApplication([statusWith(TWO_METERS)], {
    env: { colorScheme: "dark" },
    historyResponse: SAMPLE_HISTORY,
  });
  await settled();
  const { THEME_PALETTES, getThemePalette } = app.api;

  // Verify dark SVG gauge & chart colors
  const darkGaugeSvg = app.document.getElementById("power-gauge").children[0];
  const darkLcdRect = darkGaugeSvg.children.find((c) => c.tag === "rect");
  assert.equal(darkLcdRect.getAttribute("fill"), THEME_PALETTES.dark.gauge.lcdFill);

  const darkChartSvg = app.document.getElementById("history-chart").children[0];
  const darkGridLine = darkChartSvg.children.find((c) => c.tag === "line");
  assert.equal(darkGridLine.getAttribute("stroke"), THEME_PALETTES.dark.chart.gridStroke);

  // Switch OS preference to light and confirm immediate SVG re-render with light palette
  app.setColorScheme("light");
  assert.deepEqual(getThemePalette(), THEME_PALETTES.light);

  const lightGaugeSvg = app.document.getElementById("power-gauge").children[0];
  const lightLcdRect = lightGaugeSvg.children.find((c) => c.tag === "rect");
  assert.equal(lightLcdRect.getAttribute("fill"), THEME_PALETTES.light.gauge.lcdFill);
  assert.notEqual(lightLcdRect.getAttribute("fill"), darkLcdRect.getAttribute("fill"));

  const lightChartSvg = app.document.getElementById("history-chart").children[0];
  const lightGridLine = lightChartSvg.children.find((c) => c.tag === "line");
  assert.equal(lightGridLine.getAttribute("stroke"), THEME_PALETTES.light.chart.gridStroke);
  assert.notEqual(lightGridLine.getAttribute("stroke"), darkGridLine.getAttribute("stroke"));

  // Verify static HTML and CSS theming contracts
  assert.match(HTML_SOURCE, /id="theme-toggle-wrap"[^>]*hidden/);
  assert.match(HTML_SOURCE, /id="theme-dark-toggle"[^>]*checked/);
  assert.match(HTML_SOURCE, /id="meta-color-scheme"[^>]*content="dark light"/);
  assert.match(CSS_SOURCE, /@media \(prefers-color-scheme: light\)/);
  assert.match(CSS_SOURCE, /html\[data-theme="light"\]/);
  assert.match(CSS_SOURCE, /\.theme-toggle\[hidden\]/);
});

/**
 * @brief Source of the inline pre-paint theme script of `index.html` (REQ-151).
 * @return JavaScript source held by the first attribute-less `<script>` block.
 */
const INLINE_THEME_SCRIPT = HTML_SOURCE.match(/<script>\s*([\s\S]*?)<\/script>/)[1];

/**
 * @brief Execute the inline pre-paint theme script against a stub document and storage (REQ-151).
 * @param storedValues Object literal standing in for `localStorage`.
 * @param [options] Optional `{ storageThrows }` flag simulating blocked storage.
 * @return Stub document mutated by the script.
 */
function runInlineThemeScript(storedValues, options = {}) {
  const stubDocument = createDocument();
  stubDocument.querySelector = (selector) =>
    stubDocument.getElementById(selector.includes("color-scheme") ? "meta-color-scheme" : "meta-theme-color");
  const stubStorage = options.storageThrows
    ? {
        getItem: () => {
          throw new Error("storage blocked");
        },
      }
    : {
        getItem: (key) => (Object.prototype.hasOwnProperty.call(storedValues, key) ? storedValues[key] : null),
      };
  vm.runInContext(INLINE_THEME_SCRIPT, vm.createContext({ document: stubDocument, localStorage: stubStorage }), {
    filename: "index.html#inline-theme-script",
  });
  return stubDocument;
}

// @satisfies REQ-146 REQ-147 REQ-148 REQ-150 TST-079
test("header theme slider defaults to Auto, forces Light/Dark over live detection, and persists the selection in localStorage", async () => {
  // Arrange: fresh storage with automatic detection available on a dark OS theme
  const app = loadApplication([statusWith(TWO_METERS)], {
    env: { colorScheme: "dark" },
    historyResponse: SAMPLE_HISTORY,
  });
  await settled();
  const { api } = app;
  const root = app.document.documentElement;
  const autoBtn = app.document.getElementById("theme-mode-auto");
  const lightBtn = app.document.getElementById("theme-mode-light");
  const darkBtn = app.document.getElementById("theme-mode-dark");

  // Default: Auto is selected, the automatic theme applies, and nothing is persisted until the user acts
  assert.equal(root.getAttribute("data-theme-setting"), "auto");
  assert.equal(autoBtn.className, "seg-btn active");
  assert.equal(autoBtn.getAttribute("aria-pressed"), "true");
  assert.equal(lightBtn.className, "seg-btn");
  assert.equal(lightBtn.getAttribute("aria-pressed"), "false");
  assert.equal(darkBtn.className, "seg-btn");
  assert.equal(darkBtn.getAttribute("aria-pressed"), "false");
  assert.equal(root.getAttribute("data-theme"), "dark");
  assert.equal(root.getAttribute("data-theme-mode"), "auto");
  assert.equal(api.appState.themeSetting, "auto");
  assert.equal(app.storage.has("eastronsdm_theme_mode"), false, "the default selection is not persisted");

  // Level 0 helpers: normalization, best-effort storage, and pure theme resolution
  assert.equal(api.normalizeThemeSetting("light"), "light");
  assert.equal(api.normalizeThemeSetting("dark"), "dark");
  assert.equal(api.normalizeThemeSetting("auto"), "auto");
  assert.equal(api.normalizeThemeSetting("blue"), "auto");
  assert.equal(api.normalizeThemeSetting(null), "auto");
  assert.equal(api.normalizeThemeSetting(undefined), "auto");

  const memoryStore = new Map();
  const memoryEnv = {
    storage: {
      getItem: (key) => (memoryStore.has(key) ? memoryStore.get(key) : null),
      setItem: (key, value) => memoryStore.set(key, String(value)),
    },
  };
  assert.equal(api.readThemeSetting(memoryEnv), "auto", "a missing key resolves to auto");
  assert.equal(api.persistThemeSetting("light", memoryEnv), true);
  assert.equal(memoryStore.get("eastronsdm_theme_mode"), "light");
  assert.equal(api.readThemeSetting(memoryEnv), "light");
  memoryStore.set("eastronsdm_theme_mode", "AUTO");
  assert.equal(api.readThemeSetting(memoryEnv), "auto", "an invalid stored value resolves to auto");
  assert.equal(api.persistThemeSetting("blue", memoryEnv), true);
  assert.equal(memoryStore.get("eastronsdm_theme_mode"), "auto", "an invalid selection persists as auto");
  const blockedEnv = {
    storage: {
      getItem: () => {
        throw new Error("storage blocked");
      },
      setItem: () => {
        throw new Error("storage blocked");
      },
    },
  };
  assert.equal(api.readThemeSetting(blockedEnv), "auto", "a throwing read resolves to auto");
  assert.equal(api.persistThemeSetting("dark", blockedEnv), false, "a throwing write reports the failed best-effort save");

  const mediaFor = (scheme) => (query) => ({ media: query, matches: query.includes(scheme) });
  const resolveCopy = (setting, env) => ({ ...api.resolveThemePreference(setting, env) });
  assert.deepEqual(resolveCopy("light", { matchMedia: mediaFor("dark") }), {
    setting: "light",
    theme: "light",
    mode: "manual",
    autoSupported: true,
    fallbackActive: false,
  });
  assert.deepEqual(resolveCopy("dark", { matchMedia: mediaFor("light") }), {
    setting: "dark",
    theme: "dark",
    mode: "manual",
    autoSupported: true,
    fallbackActive: false,
  });
  assert.deepEqual(resolveCopy("auto", { matchMedia: mediaFor("light") }), {
    setting: "auto",
    theme: "light",
    mode: "auto",
    autoSupported: true,
    fallbackActive: false,
  });
  assert.deepEqual(resolveCopy("auto", { matchMedia: null, storage: {} }), {
    setting: "auto",
    theme: "dark",
    mode: "manual",
    autoSupported: false,
    fallbackActive: true,
  });
  assert.deepEqual(resolveCopy("blue", { matchMedia: mediaFor("dark") }), {
    setting: "auto",
    theme: "dark",
    mode: "auto",
    autoSupported: true,
    fallbackActive: false,
  });

  // Act: pick Light -> forced light theme overriding the dark OS preference, with light SVG palettes
  lightBtn.dispatch("click");
  assert.equal(root.getAttribute("data-theme-setting"), "light");
  assert.equal(root.getAttribute("data-theme"), "light");
  assert.equal(root.getAttribute("data-theme-mode"), "manual");
  assert.equal(lightBtn.className, "seg-btn active");
  assert.equal(lightBtn.getAttribute("aria-pressed"), "true");
  assert.equal(autoBtn.className, "seg-btn");
  assert.equal(app.storage.get("eastronsdm_theme_mode"), "light");
  assert.equal(app.document.getElementById("meta-theme-color").getAttribute("content"), "#f1f5f9");
  assert.equal(app.document.getElementById("meta-color-scheme").getAttribute("content"), "light");
  assert.equal(
    app.document.getElementById("theme-toggle-wrap").hidden,
    true,
    "the REQ-129 fallback flag stays hidden while automatic detection is available",
  );
  const lightGaugeSvg = app.document.getElementById("power-gauge").children[0];
  assert.equal(
    lightGaugeSvg.children.find((child) => child.tag === "rect").getAttribute("fill"),
    api.THEME_PALETTES.light.gauge.lcdFill,
  );
  const lightChartSvg = app.document.getElementById("history-chart").children[0];
  assert.equal(
    lightChartSvg.children.find((child) => child.tag === "line").getAttribute("stroke"),
    api.THEME_PALETTES.light.chart.gridStroke,
  );

  // Forced Light survives live OS theme changes until the slider returns to Auto
  app.setColorScheme("light");
  assert.equal(root.getAttribute("data-theme"), "light");
  app.setColorScheme("dark");
  assert.equal(root.getAttribute("data-theme"), "light", "a forced selection ignores prefers-color-scheme changes");
  assert.equal(root.getAttribute("data-theme-mode"), "manual");
  assert.equal(root.getAttribute("data-theme-setting"), "light");

  // Pick Dark -> forced dark theme
  darkBtn.dispatch("click");
  assert.equal(root.getAttribute("data-theme"), "dark");
  assert.equal(root.getAttribute("data-theme-setting"), "dark");
  assert.equal(darkBtn.className, "seg-btn active");
  assert.equal(lightBtn.className, "seg-btn");
  assert.equal(app.storage.get("eastronsdm_theme_mode"), "dark");

  // Return to Auto -> adopt the current OS theme immediately and react live again
  app.setColorScheme("light");
  assert.equal(root.getAttribute("data-theme"), "dark", "forced Dark still ignores the OS change");
  autoBtn.dispatch("click");
  assert.equal(root.getAttribute("data-theme"), "light", "Auto adopts the current OS theme");
  assert.equal(root.getAttribute("data-theme-mode"), "auto");
  assert.equal(root.getAttribute("data-theme-setting"), "auto");
  assert.equal(autoBtn.className, "seg-btn active");
  assert.equal(darkBtn.className, "seg-btn");
  assert.equal(app.storage.get("eastronsdm_theme_mode"), "auto");
  app.setColorScheme("dark");
  assert.equal(root.getAttribute("data-theme"), "dark", "Auto reacts live to later OS changes");
  assert.equal(root.getAttribute("data-theme-mode"), "auto");
});

// @satisfies REQ-146 REQ-149 REQ-150 TST-079
test("persisted theme slider selection is restored at startup and forced selections hide the fallback flag only while selected", async () => {
  // Arrange: a persisted Light selection overrides a dark OS theme at startup
  const restoredLightApp = loadApplication([statusWith(TWO_METERS)], {
    env: { colorScheme: "dark" },
    storage: { eastronsdm_theme_mode: "light" },
    historyResponse: SAMPLE_HISTORY,
  });
  await settled();
  assert.equal(restoredLightApp.document.documentElement.getAttribute("data-theme"), "light");
  assert.equal(restoredLightApp.document.documentElement.getAttribute("data-theme-mode"), "manual");
  assert.equal(restoredLightApp.document.documentElement.getAttribute("data-theme-setting"), "light");
  assert.equal(restoredLightApp.document.getElementById("theme-mode-light").className, "seg-btn active");
  assert.equal(restoredLightApp.document.getElementById("theme-mode-auto").className, "seg-btn");
  assert.equal(restoredLightApp.document.getElementById("theme-toggle-wrap").hidden, true);

  // A persisted Dark selection overrides a light OS theme and ignores later live OS switches
  const restoredDarkApp = loadApplication([statusWith(null)], {
    env: { colorScheme: "light" },
    storage: { eastronsdm_theme_mode: "dark" },
  });
  await settled();
  assert.equal(restoredDarkApp.document.documentElement.getAttribute("data-theme"), "dark");
  assert.equal(restoredDarkApp.document.documentElement.getAttribute("data-theme-setting"), "dark");
  assert.equal(restoredDarkApp.document.getElementById("theme-mode-dark").className, "seg-btn active");
  restoredDarkApp.setColorScheme("dark");
  assert.equal(restoredDarkApp.document.documentElement.getAttribute("data-theme"), "dark");
  restoredDarkApp.setColorScheme("light");
  assert.equal(restoredDarkApp.document.documentElement.getAttribute("data-theme"), "dark");
  restoredDarkApp.setColorScheme("dark");
  restoredDarkApp.document.getElementById("theme-mode-auto").dispatch("click");
  assert.equal(restoredDarkApp.document.documentElement.getAttribute("data-theme"), "dark", "Auto keeps following the live OS theme after a restored forced selection");

  // Invalid stored values fall back to Auto with automatic detection
  const invalidApp = loadApplication([statusWith(null)], {
    env: { colorScheme: "light" },
    storage: { eastronsdm_theme_mode: "AUTO" },
  });
  await settled();
  assert.equal(invalidApp.document.documentElement.getAttribute("data-theme"), "light");
  assert.equal(invalidApp.document.documentElement.getAttribute("data-theme-mode"), "auto");
  assert.equal(invalidApp.document.documentElement.getAttribute("data-theme-setting"), "auto");
  assert.equal(invalidApp.document.getElementById("theme-mode-auto").className, "seg-btn active");

  // Without automatic detection, Auto keeps the REQ-129 fallback flag while a forced selection hides it
  const fallbackApp = loadApplication([statusWith(null)], {
    env: { matchMedia: null },
  });
  await settled();
  assert.equal(fallbackApp.document.getElementById("theme-toggle-wrap").hidden, false, "Auto without detection shows the REQ-129 fallback flag");
  assert.equal(fallbackApp.document.documentElement.getAttribute("data-theme"), "dark");
  assert.equal(fallbackApp.document.documentElement.getAttribute("data-theme-mode"), "manual");
  fallbackApp.document.getElementById("theme-mode-light").dispatch("click");
  assert.equal(fallbackApp.document.documentElement.getAttribute("data-theme"), "light");
  assert.equal(fallbackApp.document.getElementById("theme-toggle-wrap").hidden, true, "a forced selection hides the fallback flag");
  assert.equal(fallbackApp.document.getElementById("theme-dark-toggle").checked, false);
  fallbackApp.document.getElementById("theme-mode-auto").dispatch("click");
  assert.equal(fallbackApp.document.getElementById("theme-toggle-wrap").hidden, false, "Auto restores the REQ-129 fallback flag");
  assert.equal(fallbackApp.document.documentElement.getAttribute("data-theme"), "dark");
  assert.equal(fallbackApp.document.documentElement.getAttribute("data-theme-mode"), "manual");
  assert.equal(fallbackApp.storage.get("eastronsdm_theme_mode"), "auto");

  // Throwing storage degrades to Auto and keeps slider selections working on a best-effort basis
  const resilientApp = loadApplication([statusWith(null)], {
    storageThrows: true,
  });
  await settled();
  assert.equal(resilientApp.document.documentElement.getAttribute("data-theme-setting"), "auto");
  assert.doesNotThrow(() => resilientApp.document.getElementById("theme-mode-dark").dispatch("click"));
  assert.equal(resilientApp.document.documentElement.getAttribute("data-theme"), "dark");
  assert.equal(resilientApp.document.documentElement.getAttribute("data-theme-setting"), "dark");
  assert.doesNotThrow(() => resilientApp.document.getElementById("theme-mode-light").dispatch("click"));
  assert.equal(resilientApp.document.documentElement.getAttribute("data-theme"), "light");
});

// @satisfies REQ-146 REQ-151 TST-079
test("theme slider markup leads the header and the inline pre-paint script applies persisted forced selections before first paint", async () => {
  const app = loadApplication([statusWith(null)]);
  await settled();
  const { THEME_PALETTES } = app.api;

  // The slider is the first control of the application header with Auto selected by default
  const headerStart = HTML_SOURCE.indexOf('<header class="app-header">');
  const badgesStart = HTML_SOURCE.indexOf('<div class="header-badges">', headerStart);
  const switchStart = HTML_SOURCE.indexOf('id="theme-mode-switch"', badgesStart);
  const toggleStart = HTML_SOURCE.indexOf('id="theme-toggle-wrap"', switchStart);
  const headerEnd = HTML_SOURCE.indexOf("</header>", badgesStart);
  assert.ok(
    headerStart > 0 && badgesStart > headerStart && switchStart > badgesStart && toggleStart > switchStart && headerEnd > toggleStart,
    "the theme slider precedes every other header control",
  );
  assert.match(HTML_SOURCE, /<html lang="en" data-theme-setting="auto"/);
  assert.match(HTML_SOURCE, /id="theme-mode-switch" class="segmented theme-mode-switch" role="group" aria-label="Theme mode"/);
  assert.match(HTML_SOURCE, /id="theme-mode-auto" type="button" class="seg-btn active" aria-pressed="true" data-setting="auto"[^>]*>Auto<\/button>/);
  assert.match(HTML_SOURCE, /id="theme-mode-light" type="button" class="seg-btn" aria-pressed="false" data-setting="light"[^>]*>Light<\/button>/);
  assert.match(HTML_SOURCE, /id="theme-mode-dark" type="button" class="seg-btn" aria-pressed="false" data-setting="dark"[^>]*>Dark<\/button>/);

  // The sliding highlight follows the root selection and respects reduced motion
  assert.match(CSS_SOURCE, /\.theme-mode-switch::before\s*\{[^}]*width:\s*calc\(\(100% - 4px\) \/ 3\);[^}]*transition:\s*transform 140ms ease;/s);
  assert.match(CSS_SOURCE, /html\[data-theme-setting="light"\] \.theme-mode-switch::before\s*\{\s*transform:\s*translateX\(100%\);\s*\}/);
  assert.match(CSS_SOURCE, /html\[data-theme-setting="dark"\] \.theme-mode-switch::before\s*\{\s*transform:\s*translateX\(200%\);\s*\}/);
  assert.match(CSS_SOURCE, /@media \(prefers-reduced-motion: reduce\)\s*\{\s*\.theme-mode-switch::before\s*\{\s*transition:\s*none;\s*\}\s*\}/);

  // The inline script runs inside <head> before the stylesheet and shares the application storage key
  const inlineScriptStart = HTML_SOURCE.indexOf("<script>");
  assert.ok(
    inlineScriptStart > HTML_SOURCE.indexOf('id="meta-color-scheme"') && inlineScriptStart < HTML_SOURCE.indexOf('<link rel="stylesheet"'),
    "the inline theme script executes before the stylesheet and the body are parsed",
  );
  assert.ok(INLINE_THEME_SCRIPT.includes('getItem("eastronsdm_theme_mode")'), "the inline script reads the application storage key");
  assert.ok(SOURCE.includes('const THEME_SETTING_STORAGE_KEY = "eastronsdm_theme_mode"'));

  // Pre-paint application: a persisted forced selection lands on the root element and theme metadata
  const prePaintLight = runInlineThemeScript({ eastronsdm_theme_mode: "light" });
  assert.equal(prePaintLight.documentElement.getAttribute("data-theme"), "light");
  assert.equal(prePaintLight.documentElement.getAttribute("data-theme-setting"), "light");
  assert.equal(prePaintLight.getElementById("meta-theme-color").getAttribute("content"), THEME_PALETTES.light.metaThemeColor);
  assert.equal(prePaintLight.getElementById("meta-color-scheme").getAttribute("content"), "light");
  const prePaintDark = runInlineThemeScript({ eastronsdm_theme_mode: "dark" });
  assert.equal(prePaintDark.documentElement.getAttribute("data-theme"), "dark");
  assert.equal(prePaintDark.documentElement.getAttribute("data-theme-setting"), "dark");
  assert.equal(prePaintDark.getElementById("meta-theme-color").getAttribute("content"), THEME_PALETTES.dark.metaThemeColor);
  assert.equal(prePaintDark.getElementById("meta-color-scheme").getAttribute("content"), "dark");

  // Automatic, missing, invalid, and unreadable selections leave the document untouched
  for (const storedValues of [{}, { eastronsdm_theme_mode: "auto" }, { eastronsdm_theme_mode: "blue" }]) {
    const untouched = runInlineThemeScript(storedValues);
    assert.equal(untouched.documentElement.getAttribute("data-theme"), null);
    assert.equal(untouched.documentElement.getAttribute("data-theme-setting"), null);
    assert.equal(untouched.getElementById("meta-theme-color").getAttribute("content"), "#0b1120");
    assert.equal(untouched.getElementById("meta-color-scheme").getAttribute("content"), "dark light");
  }
  const blockedStorage = runInlineThemeScript({}, { storageThrows: true });
  assert.equal(blockedStorage.documentElement.getAttribute("data-theme"), null);
  assert.equal(blockedStorage.documentElement.getAttribute("data-theme-setting"), null);
});

// @satisfies REQ-110 REQ-122 TST-069
test("iOS Safari non-standalone shows inline install guide even after dismissing top banner and hides it in standalone PWA", async () => {
  const app = loadApplication([statusWith(null)], {
    env: {
      userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 26_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148 Safari/604.1",
      platform: "iPhone",
      maxTouchPoints: 5,
      innerWidth: 390,
      innerHeight: 844,
      coarsePointer: true,
      standalone: false,
    },
  });
  await settled();

  const banner = app.document.getElementById("ios-install-banner");
  const inlineGuide = app.document.getElementById("push-ios-guide");
  const guideBtn = app.document.getElementById("push-ios-guide-btn");
  const pushToggle = app.document.getElementById("push-toggle-btn");

  assert.equal(banner.hidden, false, "top iOS install banner starts visible");
  assert.equal(inlineGuide.hidden, false, "inline iOS install guide is visible in push-controls");
  assert.equal(guideBtn.hidden, false, "How to Install button is visible in push-controls");
  assert.equal(pushToggle.disabled, true, "Enable Push is disabled in iOS Safari tab mode");

  // Dismissing the top banner keeps the inline push install guide visible
  app.document.getElementById("ios-install-dismiss").dispatch("click");
  assert.equal(banner.hidden, true, "top banner hides when dismissed");
  assert.equal(app.storage.get("eastronsdm_ios_install_dismissed"), "1");
  assert.equal(inlineGuide.hidden, false, "inline guide stays visible after dismissing top banner");
  assert.equal(guideBtn.hidden, false, "How to Install button stays visible after dismissing top banner");

  // Clicking How to Install re-opens the top install banner and clears dismissal
  guideBtn.dispatch("click");
  assert.equal(banner.hidden, false, "How to Install re-shows top install banner");
  assert.notEqual(app.storage.get("eastronsdm_ios_install_dismissed"), "1");

  // Switching to iOS standalone PWA hides both top banner and inline install controls
  const iphonePwa = app.api.detectDeviceProfile({
    userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 26_0 like Mac OS X)",
    platform: "iPhone",
    maxTouchPoints: 5,
    innerWidth: 390,
    innerHeight: 844,
    coarsePointer: true,
    standalone: true,
  });
  app.api.applyDeviceProfile(iphonePwa);
  assert.equal(banner.hidden, true, "standalone PWA hides top install banner");
  assert.equal(inlineGuide.hidden, true, "standalone PWA hides inline install guide");
  assert.equal(guideBtn.hidden, true, "standalone PWA hides How to Install button");
});

// @satisfies REQ-117 REQ-120 REQ-123 TST-069
test("Service Worker init awaits ready, prefetches VAPID key, and preserves user gesture on Web Push subscribe", async () => {
  const sampleVapidKey = Buffer.alloc(65, 0x04).toString("base64url");
  const events = [];
  const fakeSubscription = {
    endpoint: "https://web.push.apple.com/QTestEndpoint",
    toJSON() {
      return {
        endpoint: this.endpoint,
        keys: { p256dh: "p256dh-key", auth: "auth-key" },
      };
    },
    unsubscribe: async () => true,
  };
  const activeRegistration = {
    active: { state: "activated" },
    pushManager: {
      getSubscription: async () => null,
      subscribe: async (opts) => {
        events.push("pushManager.subscribe");
        assert.equal(opts.userVisibleOnly, true);
        assert.equal(opts.applicationServerKey.length, 65);
        return fakeSubscription;
      },
    },
  };
  const installingRegistration = {
    active: null,
    pushManager: {
      getSubscription: async () => null,
      subscribe: async () => {
        throw new Error("should use ready active registration");
      },
    },
  };

  const app = loadApplication([statusWith(null)], {
    env: {
      userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 26_0 like Mac OS X)",
      platform: "iPhone",
      maxTouchPoints: 5,
      innerWidth: 390,
      innerHeight: 844,
      coarsePointer: true,
      standalone: true,
    },
    serviceWorker: {
      register: async (url, opts) => {
        assert.equal(url, "./sw.js");
        assert.equal(opts.scope, "./");
        return installingRegistration;
      },
      ready: Promise.resolve(activeRegistration),
    },
    notification: {
      permission: "default",
      requestPermission: async () => {
        events.push("requestPermission");
        return "granted";
      },
    },
    onFetch: (url) => {
      if (url.startsWith("./api/push/")) {
        events.push(`fetch:${url}`);
      }
    },
    pushFetch: async (url) => {
      if (url === "./api/push/vapid-public-key") {
        return { ok: true, status: 200, json: async () => ({ enabled: true, public_key: sampleVapidKey }) };
      }
      if (url === "./api/push/subscribe") {
        return { ok: true, status: 200, json: async () => ({ ok: true }) };
      }
      return { ok: true, status: 200, json: async () => ({}) };
    },
  });
  await settled();

  assert.equal(app.api.appState.swRegistration, activeRegistration, "awaits navigator.serviceWorker.ready");
  assert.equal(app.api.appState.vapidPublicKey, sampleVapidKey, "prefetches VAPID public key on startup");
  assert.deepEqual(events, ["fetch:./api/push/vapid-public-key"]);

  // Reset event trace and subscribe: zero fetch calls between requestPermission and pushManager.subscribe
  events.length = 0;
  await app.api.toggleWebPushSubscription();
  assert.deepEqual(
    events,
    ["requestPermission", "pushManager.subscribe", "fetch:./api/push/subscribe"],
    "preserves iOS Safari transient user activation by avoiding network fetch before subscribe()",
  );
  assert.equal(app.api.appState.pushSubscription, fakeSubscription);
  assert.equal(app.document.getElementById("push-toggle-btn").textContent, "Disable Push");

  // 401 during VAPID prefetch triggers auth banner cleanly without breaking startup
  const authApp = loadApplication([statusWith(null)], {
    serviceWorker: {
      register: async () => activeRegistration,
      ready: Promise.resolve(activeRegistration),
    },
    notification: { permission: "default", requestPermission: async () => "granted" },
    pushFetch: async (url) => {
      if (url === "./api/push/vapid-public-key") {
        return { ok: false, status: 401, json: async () => ({}) };
      }
      return { ok: true, status: 200, json: async () => ({}) };
    },
  });
  await settled();
  assert.equal(authApp.document.getElementById("auth-banner").hidden, false, "401 on VAPID prefetch shows auth banner");
  assert.equal(authApp.api.appState.vapidPublicKey, null);

  // Transient error during VAPID prefetch falls back to on-demand fetch during subscribe
  let vapidCalls = 0;
  const fallbackApp = loadApplication([statusWith(null)], {
    serviceWorker: {
      register: async () => activeRegistration,
      ready: Promise.resolve(activeRegistration),
    },
    notification: { permission: "default", requestPermission: async () => "granted" },
    pushFetch: async (url) => {
      if (url === "./api/push/vapid-public-key") {
        vapidCalls += 1;
        if (vapidCalls === 1) {
          return { ok: false, status: 503, json: async () => ({}) };
        }
        return { ok: true, status: 200, json: async () => ({ enabled: true, public_key: sampleVapidKey }) };
      }
      if (url === "./api/push/subscribe") {
        return { ok: true, status: 200, json: async () => ({ ok: true }) };
      }
      return { ok: true, status: 200, json: async () => ({}) };
    },
  });
  await settled();
  assert.equal(fallbackApp.api.appState.vapidPublicKey, null, "transient 503 leaves key uncached");
  await fallbackApp.api.toggleWebPushSubscription();
  assert.equal(vapidCalls, 2, "fetches VAPID key on-demand when not yet cached");
  assert.equal(fallbackApp.api.appState.pushSubscription, fakeSubscription);
});

// @satisfies REQ-096 REQ-123 REQ-126 REQ-132 REQ-133 TST-075
test("Power (W) is default active tab, meter labels render in cards/legend/detail, and Wh mode shows visible-series window sum", async () => {
  // HTML tab order: Power (W) first and active, Energy (Wh) second; SW cache bumped to v6.
  const powerIdx = HTML_SOURCE.indexOf('id="metric-power"');
  const energyIdx = HTML_SOURCE.indexOf('id="metric-energy"');
  assert.ok(powerIdx > 0 && energyIdx > powerIdx, "Power (W) button precedes Energy (Wh)");
  assert.match(HTML_SOURCE, /id="metric-power"[^>]*class="seg-btn active"/);
  assert.doesNotMatch(HTML_SOURCE, /id="metric-energy"[^>]*class="seg-btn active"/);
  assert.match(SW_SOURCE, /CACHE_NAME\s*=\s*"eastronsdmmonitor-shell-v9"/);

  const LABELED_METERS = {
    devices: [
      {
        id: "192.0.2.10:1470/1",
        label: "UPS",
        epoch: 1735689600,
        error: null,
        values: { "Active power": 310, Current: 1.4 },
      },
      {
        id: "192.0.2.11:1470/3",
        label: "Main",
        epoch: 1735689600,
        error: null,
        values: { "Active power": 1240, Current: 5.5 },
      },
      {
        id: "192.0.2.12:1470/5",
        label: null,
        epoch: 1735689600,
        error: null,
        values: { "Active power": 50, Current: 0.2 },
      },
    ],
    totals: { "Active power": 1600, Current: 7.1 },
    units: { "Active power": "W", Current: "A" },
  };
  const LABELED_HISTORY = {
    from: 1735682400,
    to: 1735689600,
    bucket_seconds: 3600,
    available_from: 1735682400,
    available_to: 1735689600,
    total_energy_wh: 1500,
    devices: [
      { id: "192.0.2.10:1470/1", label: "UPS", index: 0, total_energy_wh: 500 },
      { id: "192.0.2.11:1470/3", label: "Main", index: 1, total_energy_wh: 1000 },
      { id: "192.0.2.12:1470/5", label: null, index: 2, total_energy_wh: 0 },
    ],
    buckets: [
      {
        start: 1735682400,
        end: 1735686000,
        total_energy_wh: 400,
        total_avg_power_w: 900,
        total_peak_power_w: 1100,
        by_device: {
          "192.0.2.10:1470/1": { energy_wh: 150, avg_power_w: 200, peak_power_w: 250, samples: 10 },
          "192.0.2.11:1470/3": { energy_wh: 250, avg_power_w: 700, peak_power_w: 850, samples: 10 },
          "192.0.2.12:1470/5": { energy_wh: 0, avg_power_w: 0, peak_power_w: 0, samples: 0 },
        },
      },
      {
        start: 1735686000,
        end: 1735689600,
        total_energy_wh: 1100,
        total_avg_power_w: 1400,
        total_peak_power_w: 1600,
        by_device: {
          "192.0.2.10:1470/1": { energy_wh: 350, avg_power_w: 280, peak_power_w: 320, samples: 10 },
          "192.0.2.11:1470/3": { energy_wh: 750, avg_power_w: 1120, peak_power_w: 1280, samples: 10 },
          "192.0.2.12:1470/5": { energy_wh: 0, avg_power_w: 0, peak_power_w: 0, samples: 0 },
        },
      },
    ],
  };

  const app = loadApplication([statusWith(LABELED_METERS)], { historyResponse: LABELED_HISTORY });
  await settled();

  // Default active metric on startup is Power (W).
  assert.equal(app.api.appState.history.metric, "power");

  // Meter Readings cards: label as <h3> title + raw ID as .meter-subtitle; fallback to raw ID when unlabeled.
  const cards = app.panel.children;
  assert.equal(cards.length, 4);
  assert.equal(cards[0].children[0].textContent, "UPS");
  assert.equal(cards[0].children[1].className, "meter-subtitle");
  assert.equal(cards[0].children[1].textContent, "192.0.2.10:1470/1");
  assert.equal(cards[1].children[0].textContent, "Main");
  assert.equal(cards[1].children[1].className, "meter-subtitle");
  assert.equal(cards[1].children[1].textContent, "192.0.2.11:1470/3");
  assert.equal(cards[2].children[0].textContent, "192.0.2.12:1470/5");
  assert.notEqual(cards[2].children[1].className, "meter-subtitle");

  // Legend in Live Power (W) mode displays labels + instantaneous live Active power from /api/status.
  const legendTextsPowerLive = app.document
    .getElementById("history-legend")
    .children.map((btn) => btn.children[1].textContent);
  assert.equal(legendTextsPowerLive[0], "UPS (310 W)");
  assert.match(legendTextsPowerLive[1], /^Main \(1[,.]?240 W\)$/);
  assert.equal(legendTextsPowerLive[2], "192.0.2.12:1470/5 (50 W)");

  // Non-live Power (W) mode falls back to latest non-empty bucket avg_power_w.
  app.api.appState.history.live = false;
  app.api.renderHistoryChart();
  const legendTextsPowerHistorical = app.document
    .getElementById("history-legend")
    .children.map((btn) => btn.children[1].textContent);
  assert.equal(legendTextsPowerHistorical[0], "UPS (280 W)");
  assert.match(legendTextsPowerHistorical[1], /^Main \(1[,.]?120 W\)$/);
  assert.equal(legendTextsPowerHistorical[2], "192.0.2.12:1470/5 (—)");

  // Switch to Energy (Wh) mode: legend displays latest non-empty bucket energy_wh,
  // and summary displays total window Wh sum with per-source breakdown.
  app.api.appState.history.metric = "energy";
  app.api.renderHistoryChart();
  const legendTextsEnergy = app.document
    .getElementById("history-legend")
    .children.map((btn) => btn.children[1].textContent);
  assert.equal(legendTextsEnergy[0], "UPS (350.0 Wh)");
  assert.equal(legendTextsEnergy[1], "Main (750.0 Wh)");
  assert.equal(legendTextsEnergy[2], "192.0.2.12:1470/5 (—)");
  const summaryAll = app.document.getElementById("history-summary").textContent;
  assert.match(summaryAll, /Total 1\.50 kWh \(UPS: 500\.0 Wh · Main: 1\.00 kWh · 192\.0\.2\.12:1470\/5: 0\.00 Wh\)/);

  // Hiding UPS via legend filter updates both total sum and per-source breakdown.
  app.api.appState.history.hiddenDevices.add("192.0.2.10:1470/1");
  app.api.renderHistoryChart();
  const summaryFiltered = app.document.getElementById("history-summary").textContent;
  assert.match(summaryFiltered, /Total 1\.00 kWh \(Main: 1\.00 kWh · 192\.0\.2\.12:1470\/5: 0\.00 Wh\)/);
  assert.doesNotMatch(summaryFiltered, /UPS:/);
});

// @satisfies REQ-115 REQ-132 REQ-133 TST-075
test("live /api/status meter label additions, renames, and removals override stale /api/history labels across Power, Energy, and non-live windows", async () => {
  const STALE_HISTORY = {
    from: 1735682400,
    to: 1735689600,
    bucket_seconds: 3600,
    available_from: 1735682400,
    available_to: 1735689600,
    total_energy_wh: 1500,
    devices: [
      { id: "192.0.2.10:1470/1", label: "OldUPS", index: 0, total_energy_wh: 500 },
      { id: "192.0.2.11:1470/3", label: null, index: 1, total_energy_wh: 1000 },
      { id: "192.0.2.12:1470/5", label: "StaleRemoved", index: 2, total_energy_wh: 0 },
      { id: "192.0.2.99:1470/9", label: "HistoricalOnly", index: 3, total_energy_wh: 0 },
    ],
    buckets: [
      {
        start: 1735686000,
        end: 1735689600,
        total_energy_wh: 1500,
        total_avg_power_w: 1400,
        total_peak_power_w: 1600,
        by_device: {
          "192.0.2.10:1470/1": { energy_wh: 500, avg_power_w: 300, peak_power_w: 320, samples: 10 },
          "192.0.2.11:1470/3": { energy_wh: 1000, avg_power_w: 1100, peak_power_w: 1280, samples: 10 },
          "192.0.2.12:1470/5": { energy_wh: 0, avg_power_w: 0, peak_power_w: 0, samples: 0 },
          "192.0.2.99:1470/9": { energy_wh: 0, avg_power_w: 0, peak_power_w: 0, samples: 0 },
        },
      },
    ],
  };

  const metersPoll1 = {
    devices: [
      { id: "192.0.2.10:1470/1", label: "OldUPS", epoch: 1735689600, error: null, values: { "Active power": 310 } },
      { id: "192.0.2.11:1470/3", label: null, epoch: 1735689600, error: null, values: { "Active power": 1240 } },
      { id: "192.0.2.12:1470/5", label: "StaleRemoved", epoch: 1735689600, error: null, values: { "Active power": 50 } },
    ],
    totals: { "Active power": 1600 },
    units: { "Active power": "W" },
  };
  // Poll 2: rename UPS -> RackUPS, add MainGrid label, remove StaleRemoved label (null).
  const metersPoll2 = {
    devices: [
      { id: "192.0.2.10:1470/1", label: "RackUPS", epoch: 1735689602, error: null, values: { "Active power": 315 } },
      { id: "192.0.2.11:1470/3", label: "MainGrid", epoch: 1735689602, error: null, values: { "Active power": 1250 } },
      { id: "192.0.2.12:1470/5", label: null, epoch: 1735689602, error: null, values: { "Active power": 55 } },
    ],
    totals: { "Active power": 1620 },
    units: { "Active power": "W" },
  };
  // Poll 3: rename MainGrid -> HouseFeed while in non-live Energy (Wh) mode.
  const metersPoll3 = {
    devices: [
      { id: "192.0.2.10:1470/1", label: "RackUPS", epoch: 1735689604, error: null, values: { "Active power": 320 } },
      { id: "192.0.2.11:1470/3", label: "HouseFeed", epoch: 1735689604, error: null, values: { "Active power": 1260 } },
      { id: "192.0.2.12:1470/5", label: "AuxMeter", epoch: 1735689604, error: null, values: { "Active power": 60 } },
    ],
    totals: { "Active power": 1640 },
    units: { "Active power": "W" },
  };

  const app = loadApplication(
    [statusWith(metersPoll1), statusWith(metersPoll2), statusWith(metersPoll3)],
    { historyResponse: STALE_HISTORY },
  );
  await settled();

  // Pure computeChartModel precedence: live deviceLabels wins (rename, add, explicit null removal),
  // while historical-only devices absent from deviceLabels fall back to dev.label.
  const pureModel = app.api.computeChartModel(STALE_HISTORY, {
    metric: "power",
    deviceLabels: {
      "192.0.2.10:1470/1": "RackUPS",
      "192.0.2.11:1470/3": "MainGrid",
      "192.0.2.12:1470/5": null,
    },
  });
  assert.deepEqual(
    pureModel.devices.map((d) => d.displayName),
    ["RackUPS", "MainGrid", "192.0.2.12:1470/5", "HistoricalOnly"],
  );

  // Switch to Energy (Wh) mode BEFORE poll 2 (within HISTORY_REFRESH_MS so /api/history is NOT refetched).
  app.api.appState.history.metric = "energy";
  app.api.renderHistoryChart();
  const historyCallsBeforePoll2 = app.requests.filter((req) => req.url.startsWith("./api/history")).length;

  await app.intervals[0].callback();
  await settled();
  assert.equal(
    app.requests.filter((req) => req.url.startsWith("./api/history")).length,
    historyCallsBeforePoll2,
    "label refresh does not wait for another /api/history fetch",
  );
  const legendAfterPoll2 = app.document
    .getElementById("history-legend")
    .children.map((btn) => btn.children[1].textContent);
  assert.equal(legendAfterPoll2[0], "RackUPS (500.0 Wh)");
  assert.equal(legendAfterPoll2[1], "MainGrid (1.00 kWh)");
  assert.equal(legendAfterPoll2[2], "192.0.2.12:1470/5 (—)");
  assert.equal(legendAfterPoll2[3], "HistoricalOnly (—)");
  const summaryAfterPoll2 = app.document.getElementById("history-summary").textContent;
  assert.match(summaryAfterPoll2, /RackUPS: 500\.0 Wh/);
  assert.match(summaryAfterPoll2, /MainGrid: 1\.00 kWh/);
  assert.doesNotMatch(summaryAfterPoll2, /OldUPS|StaleRemoved/);

  // Switch to non-live window (live = false) in Power (W) mode and verify poll 3 refreshes labels immediately.
  app.api.appState.history.live = false;
  app.api.appState.history.metric = "power";
  app.api.renderHistoryChart();

  await app.intervals[0].callback();
  await settled();
  const legendAfterPoll3 = app.document
    .getElementById("history-legend")
    .children.map((btn) => btn.children[1].textContent);
  assert.equal(legendAfterPoll3[0], "RackUPS (300 W)");
  assert.match(legendAfterPoll3[1], /^HouseFeed \(1[,.]?100 W\)$/);
  assert.equal(legendAfterPoll3[2], "AuxMeter (—)");
  assert.equal(legendAfterPoll3[3], "HistoricalOnly (—)");
});

// @satisfies REQ-115 REQ-125 REQ-126 REQ-144 TST-071
test("Energy (Wh) mode hides 15m preset, promotes active 15m to 1h, locks fixed per-scale buckets, and formats monthly bars", async () => {
  assert.match(CSS_SOURCE, /\.chip\[hidden\]\s*\{[^}]*display:\s*none;/s, "CSS hides hidden preset chips");
  assert.match(HTML_SOURCE, /<option\s+value="month">1 month<\/option>/, "HTML includes 1 month bucket option");

  const MONTHLY_HISTORY = {
    from: 1735689600,
    to: 1743465600,
    bucket_seconds: 2592000,
    bucket_unit: "month",
    available_from: 1735689600,
    available_to: 1743465600,
    total_energy_wh: 4200,
    devices: [
      { id: "192.0.2.10:1470/1", label: "UPS", index: 0, total_energy_wh: 4200 },
    ],
    buckets: [
      {
        start: 1735689600, // 2025-01-01T00:00:00Z
        end: 1738368000,   // 2025-02-01T00:00:00Z
        total_energy_wh: 1500,
        total_avg_power_w: 200,
        total_peak_power_w: 300,
        by_device: {
          "192.0.2.10:1470/1": { energy_wh: 1500, avg_power_w: 200, peak_power_w: 300, samples: 10 },
        },
      },
      {
        start: 1738368000, // 2025-02-01T00:00:00Z
        end: 1740787200,   // 2025-03-01T00:00:00Z
        total_energy_wh: 1200,
        total_avg_power_w: 180,
        total_peak_power_w: 280,
        by_device: {
          "192.0.2.10:1470/1": { energy_wh: 1200, avg_power_w: 180, peak_power_w: 280, samples: 10 },
        },
      },
      {
        start: 1740787200, // 2025-03-01T00:00:00Z
        end: 1743465600,   // 2025-04-01T00:00:00Z
        total_energy_wh: 1500,
        total_avg_power_w: 210,
        total_peak_power_w: 310,
        by_device: {
          "192.0.2.10:1470/1": { energy_wh: 1500, avg_power_w: 210, peak_power_w: 310, samples: 10 },
        },
      },
    ],
  };

  const app = loadApplication([statusWith(TWO_METERS)], { historyResponse: MONTHLY_HISTORY });
  await settled();

  // Pure helper mapping across all preset spans and boundaries (REQ-144).
  const { resolveEnergyBucket, computeChartModel, formatBucketDuration } = app.api;
  assert.equal(resolveEnergyBucket(900), "60");
  assert.equal(resolveEnergyBucket(3600), "60");
  assert.equal(resolveEnergyBucket(21600), "60");
  assert.equal(resolveEnergyBucket(21601), "3600");
  assert.equal(resolveEnergyBucket(86400), "3600");
  assert.equal(resolveEnergyBucket(604800), "3600");
  assert.equal(resolveEnergyBucket(604801), "86400");
  assert.equal(resolveEnergyBucket(2592000), "86400");
  assert.equal(resolveEnergyBucket(7776000), "86400");
  assert.equal(resolveEnergyBucket(7776001), "month");
  assert.equal(resolveEnergyBucket(31536000), "month");
  assert.equal(formatBucketDuration(2592000, "month"), "1M");

  const presets = app.document.getElementById("history-presets").children;
  const presetByWindow = new Map(presets.map((btn) => [btn.getAttribute("data-window"), btn]));
  const bucketSelect = app.document.getElementById("history-bucket");
  const metricEnergyBtn = app.document.getElementById("metric-energy");
  const metricPowerBtn = app.document.getElementById("metric-power");

  const lastHistoryBucketParam = () => {
    const historyReqs = app.requests.filter((req) => req.url.startsWith("./api/history"));
    assert.ok(historyReqs.length > 0, "expected at least one /api/history request");
    const lastUrl = new URL(historyReqs[historyReqs.length - 1].url, "https://example.test/");
    return lastUrl.searchParams.get("bucket");
  };

  // In Power (W) mode: 15m preset is visible and #history-bucket is enabled.
  assert.equal(app.api.appState.history.metric, "power");
  assert.equal(presetByWindow.get("900").hidden, false);
  assert.equal(bucketSelect.disabled, false);

  // Select manual bucket 300s and 15m preset in Power mode.
  bucketSelect.value = "300";
  bucketSelect.dispatch("change");
  await settled();
  assert.equal(lastHistoryBucketParam(), "300");

  presetByWindow.get("900").dispatch("click");
  await settled();
  assert.equal(app.api.appState.history.windowSeconds, 900);
  assert.equal(lastHistoryBucketParam(), "300");

  // Switch to Energy (Wh) while on 15m -> hides 15m, promotes live window to 1h (3600s),
  // locks #history-bucket to "60", and refetches with bucket=60.
  metricEnergyBtn.dispatch("click");
  await settled();
  assert.equal(app.api.appState.history.metric, "energy");
  assert.equal(presetByWindow.get("900").hidden, true);
  assert.equal(app.api.appState.history.windowSeconds, 3600);
  assert.equal(bucketSelect.disabled, true);
  assert.equal(bucketSelect.value, "60");
  assert.equal(lastHistoryBucketParam(), "60");

  // Every Energy preset sends its exact fixed summation interval.
  const expectedByPreset = [
    ["3600", "60"],
    ["21600", "60"],
    ["86400", "3600"],
    ["604800", "3600"],
    ["2592000", "86400"],
    ["7776000", "86400"],
    ["31536000", "month"],
  ];
  for (const [windowSeconds, expectedBucket] of expectedByPreset) {
    presetByWindow.get(windowSeconds).dispatch("click");
    await settled();
    assert.equal(bucketSelect.disabled, true, `bucket select locked on ${windowSeconds}`);
    assert.equal(bucketSelect.value, expectedBucket, `bucket select value on ${windowSeconds}`);
    assert.equal(lastHistoryBucketParam(), expectedBucket, `history bucket query on ${windowSeconds}`);
  }

  // Monthly chart model formats UTC YYYY-MM X-axis ticks, summary "1M", and detail UTC month label.
  const monthModel = computeChartModel(MONTHLY_HISTORY, {
    metric: "energy",
    scale: "linear",
    hiddenDevices: new Set(),
    thresholdWatts: 4200,
  });
  assert.equal(monthModel.bucketUnit, "month");
  assert.deepEqual(
    Array.from(monthModel.xTicks, (t) => t.label),
    ["2025-01", "2025-02", "2025-03"],
  );
  assert.match(app.document.getElementById("history-summary").textContent, /3 buckets \(1M\)/);
  app.api.appState.history.selectedBucketIndex = 1;
  app.api.renderHistoryChart();
  assert.match(app.document.getElementById("history-detail").textContent, /^2025-02 \(UTC\) · Total 1\.20 kWh/);

  // Switch back to Power (W): unhides 15m, re-enables #history-bucket with saved "300", and refetches.
  metricPowerBtn.dispatch("click");
  await settled();
  assert.equal(app.api.appState.history.metric, "power");
  assert.equal(presetByWindow.get("900").hidden, false);
  assert.equal(bucketSelect.disabled, false);
  assert.equal(bucketSelect.value, "300");
  assert.equal(lastHistoryBucketParam(), "300");
});

// @satisfies REQ-121 REQ-125 TST-078
test("mobile portrait History chart uses compact viewBox, removes dead container min-height, anchors edge X ticks, and re-renders on orientation change", async () => {
  // CSS must not impose fixed min-height on .chart-stage; empty height lives strictly on .chart-empty.
  assert.doesNotMatch(
    CSS_SOURCE,
    /\.chart-stage\s*\{[^}]*min-height:/s,
    ".chart-stage must not define a fixed min-height that creates dead vertical space",
  );
  assert.match(
    CSS_SOURCE,
    /\.chart-empty\s*\{[^}]*min-height:\s*220px;/s,
    ".chart-empty defines desktop empty-state min-height",
  );
  assert.match(
    CSS_SOURCE,
    /html\[data-device="mobile"\]\s+\.chart-empty\s*\{[^}]*min-height:\s*180px;/s,
    "mobile .chart-empty defines compact empty-state min-height",
  );

  const MULTI_BUCKET_HISTORY = {
    from: SAMPLE_EPOCH - 6 * 3600,
    to: SAMPLE_EPOCH,
    bucket_seconds: 3600,
    available_from: SAMPLE_EPOCH - 6 * 3600,
    available_to: SAMPLE_EPOCH,
    total_energy_wh: 600,
    devices: [
      { id: "192.0.2.10:1470/1", label: "UPS", index: 0, total_energy_wh: 600 },
    ],
    buckets: Array.from({ length: 6 }, (_, i) => ({
      start: SAMPLE_EPOCH - (6 - i) * 3600,
      end: SAMPLE_EPOCH - (5 - i) * 3600,
      total_energy_wh: 100,
      total_avg_power_w: 100,
      total_peak_power_w: 120,
      by_device: {
        "192.0.2.10:1470/1": { energy_wh: 100, avg_power_w: 100, peak_power_w: 120, samples: 10 },
      },
    })),
  };

  // Start on iPhone portrait viewport with loaded history data.
  const app = loadApplication([statusWith(TWO_METERS)], {
    env: {
      userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148 Safari/604.1",
      platform: "iPhone",
      maxTouchPoints: 5,
      innerWidth: 390,
      innerHeight: 844,
      coarsePointer: true,
    },
    historyResponse: MULTI_BUCKET_HISTORY,
  });
  await settled();

  const { computeChartModel, isCompactHistoryProfile, detectDeviceProfile, applyDeviceProfile } = app.api;
  assert.equal(isCompactHistoryProfile(), true, "iPhone portrait enables compact history profile");

  const compactSvg = app.document.getElementById("history-chart").children[0];
  assert.equal(compactSvg.getAttribute("viewBox"), "0 0 460 260", "mobile portrait uses 460x260 compact viewBox");

  // Pure compact model uses 4 X ticks with start/middle/end anchors so edge labels never clip.
  const compactModel = computeChartModel(MULTI_BUCKET_HISTORY, { metric: "power", compact: true });
  assert.equal(compactModel.width, 460);
  assert.equal(compactModel.height, 260);
  assert.equal(compactModel.compact, true);
  assert.equal(compactModel.xTicks.length, 4);
  assert.equal(compactModel.xTicks[0].anchor, "start");
  assert.equal(compactModel.xTicks[compactModel.xTicks.length - 1].anchor, "end");
  for (let i = 1; i < compactModel.xTicks.length - 1; i += 1) {
    assert.equal(compactModel.xTicks[i].anchor, "middle");
  }

  // Rendered SVG X-axis text elements carry the matching text-anchor attributes.
  const xTickTexts = compactSvg.children.filter(
    (node) => node.tag === "text" && node.getAttribute("y") === String(compactModel.height - 10),
  );
  assert.equal(xTickTexts.length, 4);
  assert.equal(xTickTexts[0].getAttribute("text-anchor"), "start");
  assert.equal(xTickTexts[xTickTexts.length - 1].getAttribute("text-anchor"), "end");

  // Rotating iPhone to landscape switches out of compact mode and immediately re-renders to 920x286.
  const landscapeProfile = detectDeviceProfile({
    userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148 Safari/604.1",
    platform: "iPhone",
    maxTouchPoints: 5,
    innerWidth: 844,
    innerHeight: 390,
    coarsePointer: true,
  });
  assert.equal(isCompactHistoryProfile(landscapeProfile), false);
  applyDeviceProfile(landscapeProfile);
  const wideSvg = app.document.getElementById("history-chart").children[0];
  assert.equal(wideSvg.getAttribute("viewBox"), "0 0 920 286", "landscape switches back to 920x286 viewBox");

  const wideModel = computeChartModel(MULTI_BUCKET_HISTORY, { metric: "power", compact: false });
  assert.equal(wideModel.xTicks.length, 6);
  assert.equal(wideModel.xTicks[0].anchor, "start");
  assert.equal(wideModel.xTicks[wideModel.xTicks.length - 1].anchor, "end");
});

// @satisfies REQ-128 REQ-145 TST-078
test("Dashboard renders per-sensor live tiles below KPIs with History color parity across dark and light themes", async () => {
  // Static HTML & CSS contracts for #gauge-meters right after #gauge-kpis.
  const kpisIdx = HTML_SOURCE.indexOf('id="gauge-kpis"');
  const gaugeMetersIdx = HTML_SOURCE.indexOf('id="gauge-meters"');
  const gaugeCloseIdx = HTML_SOURCE.indexOf("</section>", kpisIdx);
  assert.ok(
    kpisIdx > 0 && gaugeMetersIdx > kpisIdx && gaugeMetersIdx < gaugeCloseIdx,
    "#gauge-meters appears immediately after #gauge-kpis inside #gauge-section",
  );
  assert.match(HTML_SOURCE, /id="gauge-meters"[^>]*class="gauge-meters"[^>]*hidden/);
  assert.match(CSS_SOURCE, /\.gauge-meters\[hidden\]\s*\{[^}]*display:\s*none;/s);
  assert.match(CSS_SOURCE, /html\[data-device="mobile"\]\s+\.gauge-meters\s*\{[^}]*repeat\(2,\s*minmax\(0,\s*1fr\)\)/s);

  const MIXED_METERS = {
    devices: [
      {
        id: "192.0.2.10:1470/1",
        label: "UPS",
        epoch: SAMPLE_EPOCH,
        error: null,
        values: { Voltage: 231.4, Current: 1.4, "Active power": 300 },
      },
      {
        id: "192.0.2.11:1470/2",
        label: null,
        epoch: SAMPLE_EPOCH,
        error: null,
        values: { Voltage: 230.2, Current: 3.1, "Active power": 700 },
      },
      {
        id: "192.0.2.12:1470/3",
        label: "Garage",
        epoch: SAMPLE_EPOCH,
        error: "timeout waiting for Modbus reply",
        values: { Voltage: null, Current: null, "Active power": null },
      },
    ],
    totals: { "Active power": null, Current: null },
    units: { Voltage: "V", Current: "A", "Active power": "W" },
  };
  const MIXED_HISTORY = {
    from: SAMPLE_EPOCH - 3600,
    to: SAMPLE_EPOCH,
    bucket_seconds: 3600,
    available_from: SAMPLE_EPOCH - 3600,
    available_to: SAMPLE_EPOCH,
    total_energy_wh: 1000,
    devices: [
      { id: "192.0.2.10:1470/1", label: "UPS", index: 0, total_energy_wh: 300 },
      { id: "192.0.2.11:1470/2", label: null, index: 1, total_energy_wh: 700 },
      { id: "192.0.2.12:1470/3", label: "Garage", index: 2, total_energy_wh: 0 },
    ],
    buckets: [
      {
        start: SAMPLE_EPOCH - 3600,
        end: SAMPLE_EPOCH,
        total_energy_wh: 1000,
        total_avg_power_w: 1000,
        total_peak_power_w: 1100,
        by_device: {
          "192.0.2.10:1470/1": { energy_wh: 300, avg_power_w: 300, peak_power_w: 330, samples: 10 },
          "192.0.2.11:1470/2": { energy_wh: 700, avg_power_w: 700, peak_power_w: 770, samples: 10 },
          "192.0.2.12:1470/3": { energy_wh: 0, avg_power_w: 0, peak_power_w: 0, samples: 0 },
        },
      },
    ],
  };

  // No meters configured keeps #gauge-meters hidden.
  const emptyApp = loadApplication([statusWith({ devices: [], totals: {}, units: {} })]);
  await settled();
  assert.equal(emptyApp.document.getElementById("gauge-meters").hidden, true);
  assert.equal(emptyApp.document.getElementById("gauge-meters").children.length, 0);

  // Configured meters render tiles with exact dark theme History series color parity.
  const app = loadApplication([statusWith(MIXED_METERS)], {
    env: { colorScheme: "dark" },
    historyResponse: MIXED_HISTORY,
  });
  await settled();

  const { THEME_PALETTES } = app.api;
  const gaugeMeters = app.document.getElementById("gauge-meters");
  assert.equal(gaugeMeters.hidden, false);
  assert.equal(gaugeMeters.children.length, 3);

  const [tile0, tile1, tile2] = gaugeMeters.children;
  // Tile 0: configured label, power, share %, voltage & current.
  assert.equal(tile0.className, "gauge-meter");
  assert.equal(tile0.style.borderLeftColor, THEME_PALETTES.dark.series[0]);
  assert.equal(tile0.children[0].children[0].style.backgroundColor, THEME_PALETTES.dark.series[0]);
  assert.equal(tile0.children[0].children[1].textContent, "UPS");
  assert.equal(tile0.children[1].textContent, "300 W");
  assert.equal(tile0.children[2].textContent, "30% · 231.4 V · 1.40 A");

  // Tile 1: fallback to raw ID when unlabeled.
  assert.equal(tile1.style.borderLeftColor, THEME_PALETTES.dark.series[1]);
  assert.equal(tile1.children[0].children[1].textContent, "192.0.2.11:1470/2");
  assert.equal(tile1.children[1].textContent, "700 W");
  assert.equal(tile1.children[2].textContent, "70% · 230.2 V · 3.10 A");

  // Tile 2: error state displayed in error style with unavailable power dash.
  assert.equal(tile2.style.borderLeftColor, THEME_PALETTES.dark.series[2]);
  assert.equal(tile2.children[0].children[1].textContent, "Garage");
  assert.equal(tile2.children[1].textContent, "—");
  assert.equal(tile2.children[2].className, "gauge-meter-meta error");
  assert.equal(tile2.children[2].textContent, "timeout waiting for Modbus reply");

  // Verify exact color parity with History legend and totals in dark mode.
  const darkLegendColors = app.document
    .getElementById("history-legend")
    .children.map((btn) => btn.children[0].style.backgroundColor);
  const darkTileColors = gaugeMeters.children.map((t) => t.style.borderLeftColor);
  assert.deepEqual(darkTileColors, darkLegendColors, "Dashboard tiles match History legend in dark mode");

  // Switch theme to light -> Dashboard tiles and History legend immediately adopt light series palette.
  app.setColorScheme("light");
  const lightTileColors = app.document
    .getElementById("gauge-meters")
    .children.map((t) => t.style.borderLeftColor);
  const lightLegendColors = app.document
    .getElementById("history-legend")
    .children.map((btn) => btn.children[0].style.backgroundColor);
  const lightTotalsColors = app.document
    .getElementById("history-totals")
    .children[0].children.map((item) => item.children[0].style.backgroundColor);
  assert.deepEqual(lightTileColors, Array.from(THEME_PALETTES.light.series.slice(0, 3)));
  assert.deepEqual(lightTileColors, lightLegendColors, "Dashboard tiles match History legend in light mode");
  assert.deepEqual(lightTileColors, lightTotalsColors, "Dashboard tiles match History totals in light mode");
});

// @satisfies REQ-123 REQ-128 REQ-133 TST-075 TST-078
test("History displays color-matched visible-window totals box between #history-detail and #history-legend in Power and Energy modes", async () => {
  // Verify exact HTML DOM ordering: #history-chart -> #history-detail -> #history-totals -> #history-legend.
  const chartIdx = HTML_SOURCE.indexOf('id="history-chart"');
  const detailIdx = HTML_SOURCE.indexOf('id="history-detail"');
  const totalsIdx = HTML_SOURCE.indexOf('id="history-totals"');
  const legendIdx = HTML_SOURCE.indexOf('id="history-legend"');
  assert.ok(
    chartIdx > 0 && detailIdx > chartIdx && totalsIdx > detailIdx && legendIdx > totalsIdx,
    "DOM order must be #history-chart -> #history-detail -> #history-totals -> #history-legend",
  );
  assert.match(HTML_SOURCE, /id="history-totals"[^>]*class="chart-totals"[^>]*hidden/);
  assert.match(CSS_SOURCE, /\.chart-totals\[hidden\]\s*\{[^}]*display:\s*none;/s);
  assert.match(SW_SOURCE, /CACHE_NAME\s*=\s*"eastronsdmmonitor-shell-v9"/);

  const TOTALS_HISTORY = {
    from: 1735682400,
    to: 1735689600,
    bucket_seconds: 3600,
    available_from: 1735682400,
    available_to: 1735689600,
    total_energy_wh: 1500,
    devices: [
      { id: "192.0.2.10:1470/1", label: "UPS", index: 0, total_energy_wh: 500 },
      { id: "192.0.2.11:1470/3", label: "Main", index: 1, total_energy_wh: 1000 },
    ],
    buckets: [
      {
        start: 1735682400,
        end: 1735686000,
        total_energy_wh: 400,
        total_avg_power_w: 900,
        total_peak_power_w: 1100,
        by_device: {
          "192.0.2.10:1470/1": { energy_wh: 150, avg_power_w: 200, peak_power_w: 250, samples: 10 },
          "192.0.2.11:1470/3": { energy_wh: 250, avg_power_w: 700, peak_power_w: 850, samples: 10 },
        },
      },
      {
        start: 1735686000,
        end: 1735689600,
        total_energy_wh: 1100,
        total_avg_power_w: 1400,
        total_peak_power_w: 1600,
        by_device: {
          "192.0.2.10:1470/1": { energy_wh: 350, avg_power_w: 280, peak_power_w: 320, samples: 10 },
          "192.0.2.11:1470/3": { energy_wh: 750, avg_power_w: 1120, peak_power_w: 1280, samples: 10 },
        },
      },
    ],
  };

  const app = loadApplication([statusWith(null)], {
    env: { colorScheme: "dark" },
    historyResponse: TOTALS_HISTORY,
  });
  await settled();

  const { THEME_PALETTES, computeChartModel } = app.api;
  // Pure model exposes color on visibleDeviceTotals.
  const model = computeChartModel(TOTALS_HISTORY, { metric: "power", theme: "dark" });
  assert.deepEqual(
    model.visibleDeviceTotals.map((e) => ({ id: e.id, color: e.color, energyWh: e.energyWh })),
    [
      { id: "192.0.2.10:1470/1", color: THEME_PALETTES.dark.series[0], energyWh: 500 },
      { id: "192.0.2.11:1470/3", color: THEME_PALETTES.dark.series[1], energyWh: 1000 },
    ],
  );

  // Visible in Power (W) mode (default on load).
  assert.equal(app.api.appState.history.metric, "power");
  const totalsEl = app.document.getElementById("history-totals");
  assert.equal(totalsEl.hidden, false, "#history-totals is visible in Power (W) mode");
  const powerItems = totalsEl.children[0].children;
  assert.equal(powerItems.length, 2);
  assert.equal(powerItems[0].children[0].style.backgroundColor, THEME_PALETTES.dark.series[0]);
  assert.equal(powerItems[0].textContent, "UPS:500.0 Wh");
  assert.equal(powerItems[1].children[0].style.backgroundColor, THEME_PALETTES.dark.series[1]);
  assert.equal(powerItems[1].textContent, "Main:1.00 kWh");
  assert.equal(totalsEl.children[1].textContent, "Total: 1.50 kWh");

  // Visible in Energy (Wh) mode and filters dynamically when a legend series is hidden.
  app.api.appState.history.metric = "energy";
  app.api.appState.history.hiddenDevices.add("192.0.2.10:1470/1");
  app.api.renderHistoryChart();
  assert.equal(totalsEl.hidden, false, "#history-totals stays visible in Energy (Wh) mode");
  const filteredItems = totalsEl.children[0].children;
  assert.equal(filteredItems.length, 1);
  assert.equal(filteredItems[0].children[0].style.backgroundColor, THEME_PALETTES.dark.series[1]);
  assert.equal(filteredItems[0].textContent, "Main:1.00 kWh");
  assert.equal(totalsEl.children[1].textContent, "Total: 1.00 kWh");

  // Hides and clears #history-totals when history data is unloaded.
  app.api.appState.history.data = null;
  app.api.renderHistoryChart();
  assert.equal(totalsEl.hidden, true, "#history-totals hides when no history data is loaded");
  assert.equal(totalsEl.children.length, 0);
});

/**
 * @brief Execute `sw.js` in an isolated `node:vm` context with stubbed CacheStorage and fetch (REQ-123).
 * @param [options] Optional `{ initialCaches, fetchHandler }` configuration.
 * @return Harness exposing registered listeners, cache map, and lifecycle helpers.
 */
function loadServiceWorker(options = {}) {
  const listeners = new Map();
  const cacheBuckets = new Map();
  for (const [name, entries] of Object.entries(options.initialCaches || {})) {
    cacheBuckets.set(name, new Map(Object.entries(entries)));
  }
  const fetchCalls = [];
  let skipWaitingCalls = 0;
  let claimCalls = 0;

  const keyOf = (requestOrUrl) => {
    if (typeof requestOrUrl === "string") {
      return new URL(requestOrUrl, "https://monitor.example.com/sdm/sw.js").href;
    }
    return new URL(requestOrUrl.url, "https://monitor.example.com/sdm/sw.js").href;
  };

  const makeCacheApi = (name) => {
    if (!cacheBuckets.has(name)) {
      cacheBuckets.set(name, new Map());
    }
    const bucket = cacheBuckets.get(name);
    return {
      put: async (req, res) => {
        bucket.set(keyOf(req), res);
      },
      addAll: async (assets) => {
        for (const asset of assets) {
          const response = await stubFetch(asset);
          bucket.set(keyOf(asset), response);
        }
      },
      match: async (req) => bucket.get(keyOf(req)),
    };
  };

  const stubCaches = {
    open: async (name) => makeCacheApi(name),
    keys: async () => Array.from(cacheBuckets.keys()),
    delete: async (name) => cacheBuckets.delete(name),
    match: async (req) => {
      const target = keyOf(req);
      for (const bucket of cacheBuckets.values()) {
        if (bucket.has(target)) {
          return bucket.get(target);
        }
      }
      return undefined;
    },
  };

  const stubFetch = async (input, init) => {
    const url = typeof input === "string" ? input : input.url;
    fetchCalls.push({ url, init: init || null });
    if (typeof options.fetchHandler === "function") {
      return options.fetchHandler(url, init);
    }
    return { ok: true, status: 200, body: `network:${url}`, clone() { return { ...this }; } };
  };

  const shownNotifications = [];
  const badgeActions = [];

  const selfObj = {
    location: new URL("https://monitor.example.com/sdm/sw.js"),
    registration: {
      scope: "https://monitor.example.com/sdm/",
      showNotification: async (title, opts) => {
        shownNotifications.push({ title, options: opts });
      },
    },
    navigator: {
      setAppBadge: async (count) => {
        badgeActions.push({ action: "set", count });
      },
      clearAppBadge: async () => {
        badgeActions.push({ action: "clear" });
      },
    },
    skipWaiting: async () => {
      skipWaitingCalls += 1;
    },
    clients: {
      claim: async () => {
        claimCalls += 1;
      },
    },
    addEventListener: (name, fn) => {
      listeners.set(name, fn);
    },
  };

  vm.runInContext(
    SW_SOURCE,
    vm.createContext({
      self: selfObj,
      caches: stubCaches,
      fetch: stubFetch,
      URL,
      atob,
    }),
    { filename: "sw.js" },
  );

  const dispatchLifecycle = async (name) => {
    const waitPromises = [];
    listeners.get(name)({
      waitUntil: (promise) => waitPromises.push(promise),
    });
    await Promise.all(waitPromises);
    return waitPromises;
  };

  const dispatchFetch = async (request) => {
    let responsePromise = null;
    const waitPromises = [];
    listeners.get("fetch")({
      request,
      respondWith: (promise) => {
        responsePromise = promise;
      },
      waitUntil: (promise) => {
        waitPromises.push(promise);
      },
    });
    const response = responsePromise ? await responsePromise : null;
    await Promise.all(waitPromises);
    return { handled: responsePromise !== null, response, waitUntilCount: waitPromises.length };
  };

  const dispatchPush = async (payload) => {
    const waitPromises = [];
    listeners.get("push")({
      data: {
        json: () => payload,
        text: () => JSON.stringify(payload),
      },
      waitUntil: (promise) => waitPromises.push(promise),
    });
    await Promise.all(waitPromises);
  };

  return {
    cacheBuckets,
    fetchCalls,
    shownNotifications,
    badgeActions,
    getSkipWaitingCalls: () => skipWaitingCalls,
    getClaimCalls: () => claimCalls,
    dispatchLifecycle,
    dispatchFetch,
    dispatchPush,
  };
}

// @satisfies REQ-069 REQ-076 REQ-123 TST-069 TST-078
test("sw.js uses network-first with offline fallback for app-shell code assets, cache-first for icons, and bypasses /api/*", async () => {
  const makeResp = (body, ok = true) => ({
    ok,
    status: ok ? 200 : 500,
    body,
    clone() {
      return makeResp(body, ok);
    },
  });

  // Install precaches shell assets into v8 using cache: "no-cache" and activate purges older caches.
  let failNetwork = false;
  const sw = loadServiceWorker({
    initialCaches: {
      "eastronsdmmonitor-shell-v6": { "https://monitor.example.com/sdm/app.js": makeResp("stale-v6-app") },
      "eastronsdmmonitor-shell-v7": { "https://monitor.example.com/sdm/app.js": makeResp("stale-v7-app") },
      "eastronsdmmonitor-shell-v8": { "https://monitor.example.com/sdm/app.js": makeResp("stale-v8-app") },
    },
    fetchHandler: async (url) => {
      if (failNetwork) {
        throw new Error("offline");
      }
      return makeResp(`fresh:${url}`);
    },
  });

  await sw.dispatchLifecycle("install");
  assert.equal(sw.getSkipWaitingCalls(), 1);
  assert.ok(sw.cacheBuckets.has("eastronsdmmonitor-shell-v9"), "install populates eastronsdmmonitor-shell-v9");
  assert.ok(
    sw.fetchCalls.length >= 5 && sw.fetchCalls.every((call) => call.init && call.init.cache === "no-cache"),
    "install precaches shell assets with cache: 'no-cache'",
  );

  await sw.dispatchLifecycle("activate");
  assert.equal(sw.getClaimCalls(), 1);
  assert.equal(sw.cacheBuckets.has("eastronsdmmonitor-shell-v6"), false, "activate deletes v6 cache");
  assert.equal(sw.cacheBuckets.has("eastronsdmmonitor-shell-v7"), false, "activate deletes v7 cache");
  assert.equal(sw.cacheBuckets.has("eastronsdmmonitor-shell-v8"), false, "activate deletes v8 cache");
  assert.equal(sw.cacheBuckets.has("eastronsdmmonitor-shell-v9"), true, "activate keeps v9 cache");

  // Seed v9 cache with older versions of shell assets and an icon to test fetch strategies.
  const v8 = sw.cacheBuckets.get("eastronsdmmonitor-shell-v9");
  v8.set("https://monitor.example.com/sdm/app.js", makeResp("cached-old-app"));
  v8.set("https://monitor.example.com/sdm/styles.css", makeResp("cached-old-css"));
  v8.set("https://monitor.example.com/sdm/manifest.webmanifest", makeResp("cached-old-manifest"));
  v8.set("https://monitor.example.com/sdm/index.html", makeResp("cached-old-html"));
  v8.set("https://monitor.example.com/sdm/icons/icon-192.png", makeResp("cached-icon"));
  v8.set("https://monitor.example.com/sdm/apple-touch-icon.png", makeResp("cached-apple-icon"));

  // /api/* requests bypass the Service Worker cache completely.
  const apiRes = await sw.dispatchFetch({ method: "GET", mode: "cors", url: "https://monitor.example.com/sdm/api/status" });
  assert.equal(apiRes.handled, false, "/api/* requests are bypassed");

  // Shell code assets use network-first and update cache via event.waitUntil.
  for (const assetUrl of [
    "https://monitor.example.com/sdm/app.js",
    "https://monitor.example.com/sdm/styles.css",
    "https://monitor.example.com/sdm/manifest.webmanifest",
    "https://monitor.example.com/sdm/index.html",
  ]) {
    const res = await sw.dispatchFetch({ method: "GET", mode: "no-cors", url: assetUrl });
    assert.equal(res.handled, true);
    assert.equal(res.response.body, `fresh:${assetUrl}`, `${assetUrl} returns fresh network response`);
    assert.ok(res.waitUntilCount >= 1, `${assetUrl} awaits cache update via event.waitUntil`);
    assert.equal(v8.get(assetUrl).body, `fresh:${assetUrl}`, `${assetUrl} updates cached copy`);
  }

  // Navigation requests also use network-first with event.waitUntil cache refresh.
  const navRes = await sw.dispatchFetch({ method: "GET", mode: "navigate", url: "https://monitor.example.com/sdm/" });
  assert.equal(navRes.handled, true);
  assert.equal(navRes.response.body, "fresh:https://monitor.example.com/sdm/");
  assert.ok(navRes.waitUntilCount >= 1, "navigate awaits cache update via event.waitUntil");

  // Immutable icons stay cache-first while refreshing in background via event.waitUntil.
  const iconRes = await sw.dispatchFetch({ method: "GET", mode: "no-cors", url: "https://monitor.example.com/sdm/icons/icon-192.png" });
  assert.equal(iconRes.handled, true);
  assert.equal(iconRes.response.body, "cached-icon", "icons return cached copy immediately");
  assert.ok(iconRes.waitUntilCount >= 1, "icon background refresh uses event.waitUntil");
  assert.equal(v8.get("https://monitor.example.com/sdm/icons/icon-192.png").body, "fresh:https://monitor.example.com/sdm/icons/icon-192.png");

  const appleIconRes = await sw.dispatchFetch({ method: "GET", mode: "no-cors", url: "https://monitor.example.com/sdm/apple-touch-icon.png" });
  assert.equal(appleIconRes.response.body, "cached-apple-icon", "apple-touch-icon uses cache-first");

  // Offline fallback serves cached shell assets when network fails.
  failNetwork = true;
  const offlineApp = await sw.dispatchFetch({ method: "GET", mode: "no-cors", url: "https://monitor.example.com/sdm/app.js" });
  assert.equal(offlineApp.response.body, "fresh:https://monitor.example.com/sdm/app.js", "offline app.js falls back to cache");
  const offlineNav = await sw.dispatchFetch({ method: "GET", mode: "navigate", url: "https://monitor.example.com/sdm/" });
  assert.equal(offlineNav.response.body, "fresh:https://monitor.example.com/sdm/", "offline navigate falls back to cached index.html");
});

// @satisfies REQ-123 TST-069 TST-078
test("app.js registers Service Worker with updateViaCache none, invokes update, and reloads once on controllerchange", async () => {
  const registerCalls = [];
  let updateCalls = 0;
  let reloadCalls = 0;
  const swListeners = new Map();
  const registration = {
    active: { state: "activated" },
    update: async () => {
      updateCalls += 1;
    },
    pushManager: { getSubscription: async () => null },
  };

  loadApplication([statusWith(null)], {
    onReload: () => {
      reloadCalls += 1;
    },
    serviceWorker: {
      controller: { scriptURL: "./sw.js" },
      addEventListener: (name, fn) => {
        if (!swListeners.has(name)) {
          swListeners.set(name, []);
        }
        swListeners.get(name).push(fn);
      },
      register: async (url, opts) => {
        registerCalls.push({ url, opts });
        return registration;
      },
      ready: Promise.resolve(registration),
    },
  });
  await settled();

  assert.equal(registerCalls.length, 1);
  assert.equal(registerCalls[0].url, "./sw.js");
  assert.deepEqual({ ...registerCalls[0].opts }, { scope: "./", updateViaCache: "none" });
  assert.equal(updateCalls, 1, "invokes registration.update() best-effort");
  assert.equal(reloadCalls, 0, "does not reload before controllerchange");

  // Trigger controllerchange twice -> reloads strictly once.
  const controllerHandlers = swListeners.get("controllerchange") || [];
  assert.ok(controllerHandlers.length >= 1, "registers controllerchange listener when already controlled");
  for (const fn of controllerHandlers) {
    fn();
    fn();
  }
  assert.equal(reloadCalls, 1, "reloads at most once when controller transitions");

  // Uncontrolled first visit must not reload on initial clients.claim() controllerchange.
  let firstVisitReloads = 0;
  const firstVisitListeners = new Map();
  loadApplication([statusWith(null)], {
    onReload: () => {
      firstVisitReloads += 1;
    },
    serviceWorker: {
      controller: null,
      addEventListener: (name, fn) => {
        if (!firstVisitListeners.has(name)) {
          firstVisitListeners.set(name, []);
        }
        firstVisitListeners.get(name).push(fn);
      },
      register: async () => registration,
      ready: Promise.resolve(registration),
    },
  });
  await settled();
  for (const fn of firstVisitListeners.get("controllerchange") || []) {
    fn();
  }
  assert.equal(firstVisitReloads, 0, "first uncontrolled visit does not reload on initial controller claim");
});

// @satisfies REQ-068 REQ-123 REQ-146 TST-050 TST-079
test("index.html post-app.js recovery guard clears stale shell caches and reloads once when setThemeSetting is missing", async () => {
  assert.ok(HTML_SOURCE.includes('<script src="./app.js"></script>'), "preserves exact app.js script tag");
  const recoveryMatch = HTML_SOURCE.match(/<script src="\.\/app\.js"><\/script>\s*<script>\s*([\s\S]*?)<\/script>/);
  assert.ok(recoveryMatch, "inline recovery guard follows <script src=\"./app.js\"></script>");
  const recoveryScript = recoveryMatch[1];

  const runRecovery = async ({ hasSetThemeSetting, sessionEntries = {}, sessionThrows = false, cacheKeys = [] }) => {
    const events = [];
    const deletedCaches = [];
    const sessionMap = new Map(Object.entries(sessionEntries));
    let reloadCount = 0;
    let swUpdateCount = 0;

    const sessionStorageStub = sessionThrows
      ? {
          getItem: () => {
            throw new Error("sessionStorage blocked");
          },
          setItem: () => {
            throw new Error("sessionStorage blocked");
          },
        }
      : {
          getItem: (k) => (sessionMap.has(k) ? sessionMap.get(k) : null),
          setItem: (k, v) => sessionMap.set(k, String(v)),
        };

    const windowStub = {
      location: {
        reload: () => {
          events.push("reload");
          reloadCount += 1;
        },
      },
    };
    if (hasSetThemeSetting) {
      windowStub.EastronSDMMonitor = { setThemeSetting: () => {} };
    } else {
      windowStub.EastronSDMMonitor = { applyTheme: () => {} };
    }

    const cachesStub = {
      keys: async () => cacheKeys,
      delete: async (name) => {
        events.push(`delete:${name}`);
        deletedCaches.push(name);
        return true;
      },
    };
    const navigatorStub = {
      serviceWorker: {
        getRegistration: async () => ({
          update: async () => {
            events.push("sw:update");
            swUpdateCount += 1;
          },
        }),
      },
    };

    vm.runInContext(
      recoveryScript,
      vm.createContext({
        window: windowStub,
        sessionStorage: sessionStorageStub,
        caches: cachesStub,
        navigator: navigatorStub,
      }),
      { filename: "index.html#stale-app-recovery" },
    );
    await settled();
    return { events, deletedCaches, sessionMap, reloadCount, swUpdateCount };
  };

  // Missing setThemeSetting -> clears stale shell caches before reloading once and triggers SW update.
  const staleRun = await runRecovery({
    hasSetThemeSetting: false,
    cacheKeys: ["eastronsdmmonitor-shell-v6", "eastronsdmmonitor-shell-v7", "other-app-cache"],
  });
  assert.deepEqual(staleRun.deletedCaches, ["eastronsdmmonitor-shell-v6", "eastronsdmmonitor-shell-v7"]);
  assert.equal(staleRun.swUpdateCount, 1);
  assert.equal(staleRun.reloadCount, 1);
  assert.ok(
    staleRun.events.indexOf("delete:eastronsdmmonitor-shell-v7") < staleRun.events.indexOf("reload"),
    "awaits stale cache deletion before calling reload",
  );
  const markerKey = Array.from(staleRun.sessionMap.keys())[0];
  assert.ok(markerKey, "records one-shot recovery marker in sessionStorage");

  // Re-running with sessionStorage marker already set must not reload loop.
  const guardedRun = await runRecovery({
    hasSetThemeSetting: false,
    sessionEntries: { [markerKey]: staleRun.sessionMap.get(markerKey) },
    cacheKeys: ["eastronsdmmonitor-shell-v7"],
  });
  assert.equal(guardedRun.reloadCount, 0, "does not loop when sessionStorage marker is set");
  assert.deepEqual(guardedRun.deletedCaches, []);

  // Healthy app.js with setThemeSetting present is a complete no-op.
  const healthyRun = await runRecovery({
    hasSetThemeSetting: true,
    cacheKeys: ["eastronsdmmonitor-shell-v9"],
  });
  assert.equal(healthyRun.reloadCount, 0);
  assert.deepEqual(healthyRun.deletedCaches, []);
  assert.equal(healthyRun.swUpdateCount, 0);

  // Restricted sessionStorage fails safely without reload loop.
  const blockedRun = await runRecovery({
    hasSetThemeSetting: false,
    sessionThrows: true,
    cacheKeys: ["eastronsdmmonitor-shell-v7"],
  });
  assert.equal(blockedRun.reloadCount, 0, "does not reload unconditionally when sessionStorage throws");
});

// @satisfies REQ-146 REQ-148 REQ-150 TST-079
test("theme slider supports pointer drag/swipe, keyboard arrow navigation, and non-blocking CSS highlight", async () => {
  // CSS hardening prevents the sliding ::before highlight from intercepting clicks and disables selection.
  assert.match(CSS_SOURCE, /\.theme-mode-switch::before\s*\{[^}]*pointer-events:\s*none;[^}]*z-index:\s*0;/s);
  assert.match(CSS_SOURCE, /\.theme-mode-switch\s*\{[^}]*user-select:\s*none;[^}]*-webkit-user-select:\s*none;[^}]*touch-action:\s*pan-y;/s);

  const app = loadApplication([statusWith(TWO_METERS)], {
    env: { colorScheme: "dark" },
    historyResponse: SAMPLE_HISTORY,
  });
  await settled();
  const { api } = app;
  const root = app.document.documentElement;
  const switchEl = app.document.getElementById("theme-mode-switch");
  const autoBtn = app.document.getElementById("theme-mode-auto");
  const lightBtn = app.document.getElementById("theme-mode-light");
  const darkBtn = app.document.getElementById("theme-mode-dark");

  const rect = { left: 100, width: 180 };
  // Level 0 atomic checks: coordinate-to-segment and keyboard step resolution.
  assert.equal(api.themeSettingForPointerX(110, rect), "auto");
  assert.equal(api.themeSettingForPointerX(190, rect), "light");
  assert.equal(api.themeSettingForPointerX(270, rect), "dark");
  assert.equal(api.themeSettingForPointerX(20, rect), "auto", "clamps left overflow to auto");
  assert.equal(api.themeSettingForPointerX(500, rect), "dark", "clamps right overflow to dark");
  assert.equal(api.themeSettingForPointerX(120, null), null);
  assert.equal(api.nextThemeSettingForKey("auto", "ArrowRight"), "light");
  assert.equal(api.nextThemeSettingForKey("auto", "ArrowLeft"), "auto");
  assert.equal(api.nextThemeSettingForKey("dark", "ArrowRight"), "dark");
  assert.equal(api.nextThemeSettingForKey("light", "Home"), "auto");
  assert.equal(api.nextThemeSettingForKey("auto", "End"), "dark");
  assert.equal(api.nextThemeSettingForKey("auto", "Escape"), null);

  switchEl.getBoundingClientRect = () => rect;
  const focused = [];
  for (const [btn, name] of [[autoBtn, "auto"], [lightBtn, "light"], [darkBtn, "dark"]]) {
    btn.focus = () => focused.push(name);
  }

  // Drag from Auto (x=120) across to Light (x=190) switches and persists Light without reverting on stray click.
  switchEl.dispatch("pointerdown", { pointerId: 1, button: 0, clientX: 120 });
  switchEl.dispatch("pointermove", { pointerId: 1, clientX: 190 });
  switchEl.dispatch("pointerup", { pointerId: 1, clientX: 190 });
  assert.equal(root.getAttribute("data-theme-setting"), "light");
  assert.equal(root.getAttribute("data-theme"), "light");
  assert.equal(app.storage.get("eastronsdm_theme_mode"), "light");
  // Trailing synthetic click right after drag must not revert to Auto.
  autoBtn.dispatch("click", { detail: 1 });
  assert.equal(root.getAttribute("data-theme-setting"), "light", "trailing click after drag is suppressed");

  // Forced Light from drag overrides live prefers-color-scheme changes.
  app.setColorScheme("dark");
  assert.equal(root.getAttribute("data-theme"), "light");

  // Fast swipe from Light (x=190) to Dark (x=265) without pointermove selects Dark.
  switchEl.dispatch("pointerdown", { pointerId: 2, button: 0, clientX: 190 });
  switchEl.dispatch("pointerup", { pointerId: 2, clientX: 265 });
  assert.equal(root.getAttribute("data-theme-setting"), "dark");
  assert.equal(root.getAttribute("data-theme"), "dark");
  assert.equal(app.storage.get("eastronsdm_theme_mode"), "dark");

  // Keyboard navigation: ArrowLeft -> light, Home -> auto, End -> dark, ArrowLeft -> light, ArrowRight -> dark.
  let prevented = 0;
  const keyEvent = (key) => ({
    key,
    preventDefault: () => {
      prevented += 1;
    },
    stopPropagation: () => {},
  });
  darkBtn.dispatch("keydown", keyEvent("ArrowLeft"));
  assert.equal(root.getAttribute("data-theme-setting"), "light");
  assert.equal(app.storage.get("eastronsdm_theme_mode"), "light");
  assert.equal(focused[focused.length - 1], "light");

  lightBtn.dispatch("keydown", keyEvent("Home"));
  assert.equal(root.getAttribute("data-theme-setting"), "auto");
  assert.equal(app.storage.get("eastronsdm_theme_mode"), "auto");
  assert.equal(focused[focused.length - 1], "auto");

  autoBtn.dispatch("keydown", keyEvent("End"));
  assert.equal(root.getAttribute("data-theme-setting"), "dark");
  assert.equal(app.storage.get("eastronsdm_theme_mode"), "dark");
  assert.equal(focused[focused.length - 1], "dark");

  darkBtn.dispatch("keydown", keyEvent("ArrowLeft"));
  assert.equal(root.getAttribute("data-theme-setting"), "light");
  lightBtn.dispatch("keydown", keyEvent("ArrowRight"));
  assert.equal(root.getAttribute("data-theme-setting"), "dark");
  assert.equal(prevented, 5, "handled arrow/home/end keys call preventDefault()");

  // Normal pointer tap + click works cleanly and does not double-fire.
  switchEl.dispatch("pointerdown", { pointerId: 3, button: 0, clientX: 190 });
  switchEl.dispatch("pointerup", { pointerId: 3, clientX: 191 });
  assert.equal(root.getAttribute("data-theme-setting"), "dark", "pointer tap below drag threshold defers to click");
  lightBtn.dispatch("click", { detail: 1 });
  assert.equal(root.getAttribute("data-theme-setting"), "light");
  assert.equal(api.appState.themeSetting, "light");
});

// @satisfies REQ-117 REQ-120 REQ-152 REQ-154 TST-080
test("Send Test Alert posts an empty body so the server broadcasts to every subscriber and the Pushover account, then renders both channel outcomes", async () => {
  // Level 0: pure feedback mapping of the dispatch report (REQ-154).
  const feedback = loadApplication([statusWith(null)]).api.testNotificationFeedback;
  const delivered = feedback({ sent: 2, pruned: 0, failed: 0, subscription_count: 2, error: null, pushover: { configured: true, sent: true, error: null } });
  assert.equal(delivered.text, "Test alert sent to 2 subscribed device(s). Pushover test notification sent.");
  assert.equal(delivered.isError, false);
  const pushoverOnly = feedback({ sent: 0, pruned: 0, failed: 0, subscription_count: 0, error: null, pushover: { configured: true, sent: true, error: null } });
  assert.equal(pushoverOnly.text, "No push devices subscribed yet. Pushover test notification sent.");
  assert.equal(pushoverOnly.isError, false);
  const nothingConfigured = feedback({ sent: 0, pruned: 0, failed: 0, subscription_count: 0, error: null, pushover: { configured: false, sent: false, error: null } });
  assert.equal(nothingConfigured.text, "No push devices subscribed and Pushover is not configured. Enable Push first.");
  assert.equal(nothingConfigured.isError, true);
  assert.equal(feedback(null).text, nothingConfigured.text, "a missing report degrades to the nothing-configured hint");
  const pushoverFailed = feedback({ sent: 2, pruned: 0, failed: 0, subscription_count: 2, error: null, pushover: { configured: true, sent: false, error: "HTTP 503" } });
  assert.equal(pushoverFailed.text, "Test alert sent to 2 subscribed device(s). Pushover test failed: HTTP 503.");
  assert.equal(pushoverFailed.isError, true, "a configured channel that fails is reported as an error");
  const webPushFailed = feedback({ sent: 0, pruned: 0, failed: 1, subscription_count: 1, error: "transport error", pushover: { configured: false, sent: false, error: null } });
  assert.equal(webPushFailed.text, "Web Push test failed: transport error. Pushover not configured.");
  assert.equal(webPushFailed.isError, true);

  // Level 1: the control posts `{}` (no per-endpoint filter) with same-origin credentials (REQ-152)
  // and renders the report returned by the server (REQ-154).
  const app = loadApplication([statusWith(null), statusWith(null)], {
    pushFetch: async (url) => {
      if (url !== "./api/push/test") {
        return { ok: true, status: 200, json: async () => ({}) };
      }
      return {
        ok: true,
        status: 200,
        json: async () => ({
          sent: 3,
          pruned: 0,
          failed: 0,
          subscription_count: 3,
          error: null,
          pushover: { configured: true, sent: true, error: null },
        }),
      };
    },
  });
  app.api.appState.pushSubscription = { endpoint: "https://web.push.apple.com/ThisDeviceOnly" };
  await settled();
  assert.equal(
    app.requests.filter((req) => req.url === "./api/push/test").length,
    0,
    "no test notification is sent before the control is used",
  );

  await app.api.sendTestNotification();
  const calls = app.requests.filter((req) => req.url === "./api/push/test");
  assert.equal(calls.length, 1);
  assert.equal(calls[0].options.method, "POST");
  assert.equal(calls[0].options.credentials, "same-origin");
  assert.equal(calls[0].options.body, "{}", "broadcasts to every subscriber instead of targeting this device");
  const pushFeedback = app.document.getElementById("push-feedback");
  assert.equal(pushFeedback.textContent, "Test alert sent to 3 subscribed device(s). Pushover test notification sent.");
  assert.equal(pushFeedback.className, "push-feedback");

  // A reverse-proxy 401 on the test endpoint surfaces the re-authentication banner (REQ-120).
  const authApp = loadApplication([statusWith(null), statusWith(null)], {
    pushFetch: async (url) =>
      url === "./api/push/test"
        ? { ok: false, status: 401, json: async () => ({}) }
        : { ok: true, status: 200, json: async () => ({}) },
  });
  await settled();
  await authApp.api.sendTestNotification();
  assert.equal(authApp.document.getElementById("auth-banner").hidden, false, "401 on the test endpoint shows the auth banner");
});

// @satisfies REQ-124 REQ-155 TST-070
test("dashboard peak-hold needle tracks configured sliding window, evicts expired peaks, handles warmup, and supports Reset Peak", async () => {
  const baseEpoch = 1735689600;
  const makeStatus = (epoch, liveWatts, windowSeconds, backendPeak) => {
    const doc = statusWith(null);
    doc.time.epoch = epoch;
    doc.application.configuration = {
      capture: windowSeconds == null ? {} : { "peak-hold-seconds": String(windowSeconds) },
    };
    doc.application.peak_power = backendPeak;
    doc.application.alerting = {
      state: "normal",
      threshold_watts: 4200,
      power_watts: liveWatts,
    };
    return doc;
  };
  const hasPeakNeedle = (doc) => {
    const svg = doc.getElementById("power-gauge").children[0];
    return Boolean(svg && svg.children.some((c) => c.getAttribute("data-peak-needle") === "true"));
  };

  // Warmup / empty state: no peak needle and dash KPI with default 10m label.
  const warmupApp = loadApplication([
    makeStatus(baseEpoch, null, null, { window_seconds: 600, watts: null, epoch: null }),
  ]);
  await settled();
  assert.equal(warmupApp.api.parsePeakHoldSeconds(null), 600);
  assert.equal(warmupApp.api.formatPeakWindowLabel(600), "10m");
  assert.equal(warmupApp.api.formatPeakWindowLabel(90), "1m 30s");
  assert.equal(warmupApp.api.formatPeakWindowLabel(45), "45s");
  assert.equal(warmupApp.api.formatPeakWindowLabel(3600), "1h");
  assert.equal(warmupApp.document.getElementById("kpi-peak-label").textContent, "Peak Hold (10m)");
  assert.equal(warmupApp.document.getElementById("kpi-peak").textContent, "—");
  assert.equal(hasPeakNeedle(warmupApp.document), false, "warmup hides dashed peak needle");

  // Initial load with historical backend peak immediately positions dashed needle and KPI.
  const app = loadApplication([
    makeStatus(baseEpoch, 1200, 120, { window_seconds: 120, watts: 3800, epoch: baseEpoch - 100 }),
  ]);
  await settled();
  assert.equal(app.api.appState.peakWindowSeconds, 120);
  assert.equal(app.api.appState.peakPowerWatts, 3800);
  assert.equal(app.document.getElementById("kpi-peak-label").textContent, "Peak Hold (2m)");
  assert.equal(hasPeakNeedle(app.document), true, "backend sliding-window peak renders dashed needle immediately");

  // Sliding-window eviction: advancing past peak epoch + 120s drops peak to live load.
  app.api.updatePeakHold(1400, baseEpoch + 25, 120, {
    window_seconds: 120,
    watts: 1400,
    epoch: baseEpoch + 25,
  });
  assert.equal(app.api.appState.peakPowerWatts, 1400);

  // Hot-reload shrinking window immediately evicts older client-side samples.
  app.api.updatePeakHold(3500, baseEpoch + 30, 120, null);
  assert.equal(app.api.appState.peakPowerWatts, 3500);
  app.api.updatePeakHold(900, baseEpoch + 100, 60, null);
  assert.equal(app.api.appState.peakWindowSeconds, 60);
  assert.equal(app.api.appState.peakPowerWatts, 900, "shrinking window evicts sample older than 60s");

  // Theme changes preserve current peak without mutation.
  app.api.applyTheme("light", "auto", { setting: "light" });
  assert.equal(app.api.appState.peakPowerWatts, 900);

  // Reset Peak sets watermark to current epoch/load and ignores pre-reset backend peak.
  app.api.appState.lastPowerWatts = 900;
  app.api.appState.lastServerEpoch = baseEpoch + 100;
  app.document.getElementById("gauge-reset-peak").dispatch("click");
  assert.equal(app.api.appState.peakPowerWatts, 900);
  assert.equal(app.api.appState.peakResetEpoch, baseEpoch + 100);
  app.api.updatePeakHold(950, baseEpoch + 105, 60, {
    window_seconds: 60,
    watts: 4100,
    epoch: baseEpoch + 90,
  });
  assert.equal(app.api.appState.peakPowerWatts, 950, "pre-reset backend peak is suppressed after Reset Peak");
  // New post-reset backend peak IS accepted.
  app.api.updatePeakHold(950, baseEpoch + 110, 60, {
    window_seconds: 60,
    watts: 3100,
    epoch: baseEpoch + 108,
  });
  assert.equal(app.api.appState.peakPowerWatts, 3100, "post-reset backend peak is accepted");
  // Reset watermark clears once older than windowStart.
  app.api.updatePeakHold(800, baseEpoch + 200, 60, null);
  assert.equal(app.api.appState.peakResetEpoch, null, "expired reset watermark clears automatically");
});

test("REQ-110 REQ-156 REQ-157 REQ-160 TST-081: renderAlerting displays prolonged tolerance countdown and curve-specific state", async () => {
  const doc = statusWith(null);
  doc.application.alerting = {
    state: "normal",
    power_watts: 3100,
    threshold_watts: 3600,
    check_seconds: 15,
    hysteresis_seconds: 60,
    hysteresis_elapsed_seconds: 0,
    hysteresis_remaining_seconds: 0,
    armed_since: null,
    armed_duration_seconds: 0,
    prolonged: {
      state: "counting",
      threshold_watts: 2970,
      minutes: 144,
      duration_seconds: 8640,
      hysteresis_seconds: 60,
      hysteresis_elapsed_seconds: 0,
      hysteresis_remaining_seconds: 0,
      counting_since: "2026-12-27 08:00:00 UTC",
      elapsed_seconds: 600,
      remaining_seconds: 8040,
      armed_since: null,
      armed_duration_seconds: 0,
      last_transition_at: "2026-12-27 08:00:00 UTC",
    },
    last_check_at: "2026-12-27 08:10:00 UTC",
    pushover: { configured: true, priority: 1, last_event: "prolonged_started", last_sent_at: "2026-12-27 08:00:00 UTC", last_error: null },
    physical_alarm: { configured: true, device: "192.0.2.10:1470/5", coil: 0, active: false, last_error: null },
    web_push: { enabled: true, subscription_count: 1, last_outcome: null, last_sent_at: null, last_error: null },
  };
  const app = loadApplication([doc]);
  await settled();
  const panelText = app.document.getElementById("alerting-panel").textContent;
  assert.match(panelText, /Prolonged tolerance countdown:/);
  assert.match(panelText, /Counting \(no alarm\)/);
  assert.match(panelText, /2970 W \/ 144 min/);
  assert.match(panelText, /60 s/);
  assert.equal(app.api.DEFAULT_THRESHOLD_WATTS || 3600, 3600);
});

// @satisfies REQ-102 REQ-157 REQ-158 REQ-159 REQ-160 TST-081
test("foreground notifications fire on disarming->normal recovery and suppress duplicate ARMED on disarming->armed bounce for both curves", async () => {
  const makeAlertStatus = (rapidState, prolongedState, powerWatts) => {
    const doc = statusWith(null);
    doc.application.alerting = {
      state: rapidState,
      power_watts: powerWatts,
      threshold_watts: 3600,
      check_seconds: 15,
      hysteresis_seconds: 60,
      hysteresis_elapsed_seconds: 0,
      hysteresis_remaining_seconds: 0,
      armed_since: null,
      armed_duration_seconds: 0,
      prolonged: {
        state: prolongedState,
        threshold_watts: 3267,
        minutes: 144,
        duration_seconds: 8640,
        hysteresis_seconds: 60,
        hysteresis_elapsed_seconds: 0,
        hysteresis_remaining_seconds: 0,
        counting_since: null,
        elapsed_seconds: 0,
        remaining_seconds: 0,
        armed_since: null,
        armed_duration_seconds: 0,
        last_transition_at: null,
      },
      last_check_at: "2027-01-02 10:00:00 UTC",
      pushover: { configured: false, priority: 1, last_event: null, last_sent_at: null, last_error: null },
      physical_alarm: { configured: false, device: "", coil: 0, active: false, last_error: null },
      web_push: { enabled: true, subscription_count: 0, last_outcome: null, last_sent_at: null, last_error: null },
    };
    return doc;
  };

  const emitted = [];
  function FakeNotification(title, opts) {
    emitted.push({ title, opts });
  }
  FakeNotification.permission = "granted";

  const sequence = [
    // Rapid-trip hysteresis lifecycle: normal -> arming -> armed -> disarming -> armed (bounce) -> disarming -> normal
    makeAlertStatus("normal", "normal", 1000),
    makeAlertStatus("arming", "normal", 3700),
    makeAlertStatus("armed", "normal", 3700),
    makeAlertStatus("disarming", "normal", 2500),
    makeAlertStatus("armed", "normal", 3800),
    makeAlertStatus("disarming", "normal", 2000),
    makeAlertStatus("normal", "normal", 1500),
    // Rapid-trip zero-hysteresis lifecycle and cancelled arming: normal -> arming -> normal, normal -> armed -> normal
    makeAlertStatus("arming", "normal", 3700),
    makeAlertStatus("normal", "normal", 1500),
    makeAlertStatus("armed", "normal", 3700),
    makeAlertStatus("normal", "normal", 1500),
    // Prolonged-tolerance hysteresis lifecycle:
    // normal -> arming -> counting -> disarming_counting -> counting (bounce) -> disarming_counting -> normal
    makeAlertStatus("normal", "arming", 3300),
    makeAlertStatus("normal", "counting", 3300),
    makeAlertStatus("normal", "disarming_counting", 2500),
    makeAlertStatus("normal", "counting", 3350),
    makeAlertStatus("normal", "disarming_counting", 2500),
    makeAlertStatus("normal", "normal", 2000),
    // Prolonged-tolerance expiry + bounce + recovery:
    // normal -> counting -> armed -> disarming -> armed (bounce) -> disarming -> normal
    makeAlertStatus("normal", "counting", 3300),
    makeAlertStatus("normal", "armed", 3300),
    makeAlertStatus("normal", "disarming", 2500),
    makeAlertStatus("normal", "armed", 3350),
    makeAlertStatus("normal", "disarming", 2000),
    makeAlertStatus("normal", "normal", 1500),
    // Prolonged expiry straight from disarming_counting -> armed
    makeAlertStatus("normal", "counting", 3300),
    makeAlertStatus("normal", "disarming_counting", 2500),
    makeAlertStatus("normal", "armed", 3350),
  ];

  const totalSteps = sequence.length;
  const app = loadApplication([...sequence], { notification: FakeNotification });
  await settled();
  const pollTick = app.intervals[0].callback;
  for (let i = 1; i < totalSteps; i += 1) {
    pollTick();
    await settled();
  }

  assert.deepEqual(
    emitted.map((n) => n.title),
    [
      "Rapid-Trip Alarm ARMED",
      "Rapid-Trip Alarm Recovered",
      "Rapid-Trip Alarm ARMED",
      "Rapid-Trip Alarm Recovered",
      "Prolonged Tolerance Started",
      "Prolonged Tolerance Recovered",
      "Prolonged Tolerance Started",
      "Prolonged Tolerance Alarm ARMED",
      "Prolonged Tolerance Recovered",
      "Prolonged Tolerance Started",
      "Prolonged Tolerance Alarm ARMED",
    ],
  );
});

// @satisfies REQ-118 REQ-123 REQ-159 TST-069 TST-081
test("sw.js push handler enables requireInteraction for both armed and prolonged_expired and honors aggregate badge_count", async () => {
  const sw = loadServiceWorker();

  await sw.dispatchPush({
    title: "Rapid-Trip Alarm ARMED",
    body: "Rapid-trip curve exceeded",
    tag: "eastronsdm-alert",
    event: "armed",
    badge_count: 1,
  });
  await sw.dispatchPush({
    title: "Prolonged Tolerance Alarm ARMED",
    body: "Prolonged-tolerance curve expired",
    tag: "eastronsdm-prolonged",
    event: "prolonged_expired",
    badge_count: 1,
  });
  await sw.dispatchPush({
    title: "Prolonged Tolerance Started",
    body: "Countdown started",
    tag: "eastronsdm-prolonged",
    event: "prolonged_started",
    badge_count: null,
  });
  await sw.dispatchPush({
    title: "Rapid-Trip Alarm Recovered",
    body: "Rapid-trip curve recovered while prolonged alarm stays active",
    tag: "eastronsdm-alert",
    event: "disarmed",
    badge_count: 1,
  });
  await sw.dispatchPush({
    title: "Prolonged Tolerance Alarm Recovered",
    body: "All curves recovered",
    tag: "eastronsdm-prolonged",
    event: "prolonged_disarmed",
    badge_count: 0,
  });

  assert.equal(sw.shownNotifications.length, 5);
  assert.equal(sw.shownNotifications[0].options.requireInteraction, true, "rapid armed requires interaction");
  assert.equal(sw.shownNotifications[1].options.requireInteraction, true, "prolonged_expired requires interaction");
  assert.equal(sw.shownNotifications[2].options.requireInteraction, false, "prolonged_started does not require interaction");
  assert.equal(sw.shownNotifications[3].options.requireInteraction, false, "disarmed does not require interaction");
  assert.equal(sw.shownNotifications[4].options.requireInteraction, false, "prolonged_disarmed does not require interaction");

  assert.deepEqual(sw.badgeActions, [
    { action: "set", count: 1 },
    { action: "set", count: 1 },
    { action: "set", count: 1 },
    { action: "clear" },
  ]);
});
