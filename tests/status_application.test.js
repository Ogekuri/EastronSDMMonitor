"use strict";

/**
 * @file status_application.test.js
 * @brief Node test suite of the embedded status application `app.js` (TST-060).
 * @details Executes the served script inside a `node:vm` context built from a minimal DOM stub, a
 *          scripted `fetch` queue, and recorded `setInterval` callbacks, so no timer, network, or
 *          browser is involved. The REST port placeholder is substituted exactly as the HTTP server
 *          does (REQ-069). Each case queues one status document per poll, drives the recorded poll
 *          callback, and asserts the rendered meter panel: individual metrics carry their unit,
 *          unavailable readings render the placeholder, the `Combined` group renders the cached
 *          totals, and the only request target is `/api/status` (REQ-077, REQ-095, REQ-096,
 *          REQ-097). `Number.prototype.toLocaleString` is pinned inside the context so the rendered
 *          numbers do not depend on the host locale. The Rust suite runs this file through
 *          `node --test`. Complexity: O(number of queued documents).
 * @satisfies REQ-077 REQ-095 REQ-096 REQ-097 TST-060
 */

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const REST_PORT = "18081";
const SOURCE_PATH = path.join(
  __dirname,
  "..",
  "src",
  "eastronsdmmonitor",
  "service",
  "web",
  "app.js",
);
const SOURCE = fs.readFileSync(SOURCE_PATH, "utf8");
const SAMPLE_EPOCH = 1797156000;
const SAMPLE_ISO = "2026-12-13T10:00:00.000Z";

/**
 * @brief Minimal DOM element: ordered children plus an optional own text.
 */
class Element {
  /**
   * @param tag Tag name reported by `document.createElement`.
   */
  constructor(tag) {
    this.tag = tag;
    this.children = [];
    this.className = "";
    this.value = 0;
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
 * @return Object exposing `getElementById`, `createElement`, and `createTextNode`.
 */
function createDocument() {
  const byId = new Map();
  return {
    getElementById(id) {
      if (!byId.has(id)) {
        byId.set(id, new Element("div"));
      }
      return byId.get(id);
    },
    createElement: (tag) => new Element(tag),
    createTextNode: (text) => {
      const node = new Element("#text");
      node.textContent = text;
      return node;
    },
  };
}

/**
 * @brief Load the application with one scripted status document per poll.
 * @param documents Queue consumed by successive polls; an `Error` entry rejects the fetch.
 * @return Context handles: `document`, `intervals`, `requests`, and `panel` (the meter container).
 */
function loadApplication(documents) {
  const intervals = [];
  const requests = [];
  const document = createDocument();
  const context = vm.createContext({
    document,
    window: { location: { hostname: "127.0.0.1" } },
    fetch: async (url, options) => {
      requests.push({ url, options });
      const next = documents.shift();
      if (next instanceof Error) {
        throw next;
      }
      return { ok: true, status: 200, json: async () => next };
    },
    setInterval: (callback, delay) => {
      intervals.push({ callback, delay });
      return intervals.length;
    },
  });
  vm.runInContext(
    "Number.prototype.toLocaleString = function toLocaleStringPinned() { return String(this); };",
    context,
  );
  vm.runInContext(SOURCE.replaceAll("__REST_PORT__", REST_PORT), context, {
    filename: "app.js",
  });
  return { document, intervals, requests, panel: document.getElementById("meters") };
}

/**
 * @brief Let the pending microtasks of one started poll complete.
 * @return Promise resolved on the next macrotask.
 */
function settled() {
  return new Promise((resolve) => setImmediate(resolve));
}

/**
 * @brief Build one status document around a meter view.
 * @param meters Value of `application.meters`.
 * @return Complete `/api/status` document.
 */
function statusWith(meters) {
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

test("the application polls only the cached status document of the REST service", async () => {
  const app = loadApplication([statusWith(null), statusWith(null)]);
  await settled();
  assert.deepEqual(
    app.requests.map((request) => [request.url, request.options.cache, request.options.headers.Accept]),
    [["http://127.0.0.1:18081/api/status", "no-store", "application/json"]],
  );
  assert.deepEqual(
    app.intervals.map((interval) => interval.delay),
    [2000, 1000],
    "poll every two seconds (REQ-077) and refresh the clock every second",
  );
  await app.intervals[0].callback();
  assert.equal(app.requests.length, 2);
  assert.equal(app.requests[1].url, "http://127.0.0.1:18081/api/status");
  const callSites = SOURCE.match(/\bfetch\(/g) || [];
  assert.equal(callSites.length, 1, "exactly one request site exists in the application");
  assert.ok(!/TcpStream|1470|\/unit|modbus/i.test(SOURCE), "no acquisition code in the application");
  assert.equal(app.document.getElementById("connection").textContent, "online (poll every 2 s)");
});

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
