"use strict";

// Status application of eastronsdmmonitor (REQ-077, REQ-096, REQ-097, REQ-110).
// Loads the status document from the REST service and renders the application
// state, meter readings, alerting configuration and hysteresis state, thread
// states, date/time, CPU load, and memory usage. The REST port is injected by
// the HTTP server in place of the placeholder below (REQ-069).

const REST_PORT = "__REST_PORT__";
const STATUS_URL = `http://${window.location.hostname}:${REST_PORT}/api/status`;
const POLL_INTERVAL_MS = 2000;
const CLOCK_INTERVAL_MS = 1000;

const elements = {
  connection: document.getElementById("connection"),
  application: document.getElementById("application-fields"),
  alerting: document.getElementById("alerting-panel"),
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

/**
 * @brief Update the top-level connection status badge.
 * @param {string} text Status description.
 * @param {boolean} online True when the latest poll succeeded.
 */
function setConnection(text, online) {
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
 * @param {object} application Application record from `/api/status`.
 */
function renderApplication(application) {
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
 * @brief Render only cached measurements; null is unavailable and zero is a reading.
 * @param {object|null} view REST snapshot containing devices, totals and unit labels.
 */
function renderMeters(view) {
  const panel = document.getElementById("meters");
  if (!view || !view.devices.length) {
    panel.textContent = view ? "No meters configured." : "Waiting for meter data…";
    return;
  }
  const groups = [...view.devices, { id: "Combined", values: view.totals }];
  panel.replaceChildren(...groups.map((group) => {
    const section = document.createElement("article");
    const title = document.createElement("h3");
    title.textContent = group.id;
    section.appendChild(title);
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
 * @brief Render configured alerting settings, live state, intermediate hysteresis progress, Pushover status, and RS-485 physical alarm state (REQ-110).
 * @param {object|null|undefined} alerting REST snapshot from `application.alerting`.
 */
function renderAlerting(alerting) {
  const panel = elements.alerting;
  if (!alerting) {
    panel.textContent = "Waiting for alerting status…";
    return;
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

  const rows = [
    ["Power / Threshold", powerText],
    ["Check interval", `${alerting.check_seconds} s`],
    ["Hysteresis window", `${alerting.hysteresis_seconds} s`],
    ["Armed since (UTC)", alerting.armed_since || "—"],
    ["Last evaluation (UTC)", alerting.last_check_at || "—"],
    ["Pushover", pushoverText],
    ["Physical RS-485 alarm", physicalText],
  ];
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
 * @param {Array<object>} threads Slot status records from `/api/status`.
 */
function renderThreads(threads) {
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
 * @param {object|null} system System metrics snapshot from `/api/status`.
 */
function renderSystem(system) {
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
  const now = epoch ? new Date(epoch * 1000) : new Date();
  const pad = (value) => String(value).padStart(2, "0");
  const date = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
  const time = `${pad(now.getHours())}:${pad(now.getMinutes())}:${pad(now.getSeconds())}`;
  elements.clock.innerHTML = "";
  elements.clock.append(document.createTextNode(`${date} ${time}`));
  const small = document.createElement("small");
  small.textContent = `UTC ${now.toISOString().slice(11, 19)} (sampled ${systemSampledAt || "-"})`;
  elements.clock.appendChild(small);
}

let systemSampledAt = "";

/**
 * @brief Fetch the cached status JSON document from the REST endpoint.
 * @return {Promise<object>} Parsed `/api/status` document.
 */
async function fetchStatus() {
  const response = await fetch(STATUS_URL, {
    cache: "no-store",
    headers: { Accept: "application/json" },
  });
  if (!response.ok) {
    throw new Error(`HTTP ${response.status}`);
  }
  return response.json();
}

/**
 * @brief Execute one status poll cycle and refresh all dashboard panels.
 */
async function poll() {
  try {
    const status = await fetchStatus();
    setConnection(`online (poll every ${POLL_INTERVAL_MS / 1000} s)`, true);
    renderApplication(status.application);
    renderMeters(status.application.meters);
    renderAlerting(status.application.alerting);
    renderThreads(status.threads);
    systemSampledAt = status.system && status.system.sampled_at ? status.system.sampled_at : "";
    renderSystem(status.system);
    renderClock(status.time.epoch);
  } catch (error) {
    setConnection(`offline: ${error.message}`, false);
  }
}

poll();
setInterval(poll, POLL_INTERVAL_MS);
setInterval(() => renderClock(0), CLOCK_INTERVAL_MS);
