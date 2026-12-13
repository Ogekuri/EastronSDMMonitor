"use strict";

// Dummy status application of eastronsdmmonitor (REQ-077).
// Loads the status document from the REST service and renders the
// application state, the thread states, the date/time, the CPU load, and
// the memory usage. The REST port is injected by the HTTP server in place
// of the placeholder below (REQ-069).

const REST_PORT = "__REST_PORT__";
const STATUS_URL = `http://${window.location.hostname}:${REST_PORT}/api/status`;
const POLL_INTERVAL_MS = 2000;
const CLOCK_INTERVAL_MS = 1000;

const elements = {
  connection: document.getElementById("connection"),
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

function setConnection(text, online) {
  elements.connection.textContent = text;
  elements.connection.className = `badge ${online ? "online" : "offline"}`;
}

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

function formatUptime(seconds) {
  const total = Number(seconds) || 0;
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const secs = total % 60;
  const pad = (value) => String(value).padStart(2, "0");
  return `${hours}:${pad(minutes)}:${pad(secs)}`;
}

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

/** @brief Render only cached measurements; null is unavailable and zero is a reading.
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

async function poll() {
  try {
    const status = await fetchStatus();
    setConnection(`online (poll every ${POLL_INTERVAL_MS / 1000} s)`, true);
    renderApplication(status.application);
    renderMeters(status.application.meters);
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
