"use strict";

/**
 * @file sw.js
 * @brief Progressive Web App Service Worker for Eastron SDM Monitor (REQ-123).
 * @details Precaches relative app-shell assets for reliable reverse-proxy subpath
 *          deployment, always bypasses cache for `/api/*` endpoints, renders OS
 *          Web Push notifications with app badges for iOS/desktop/Android,
 *          focuses or opens the PWA window on click, and re-subscribes on
 *          browser push subscription rotation. Complexity: O(assets) on install,
 *          O(1) per fetch or push event.
 * @satisfies DES-119 REQ-069 REQ-123
 */

const CACHE_NAME = "eastronsdmmonitor-shell-v9";
const SHELL_ASSETS = [
  "./",
  "./index.html",
  "./styles.css",
  "./app.js",
  "./manifest.webmanifest",
  "./apple-touch-icon.png",
  "./icons/apple-touch-icon-180.png",
  "./icons/icon-192.png",
  "./icons/badge-96.png",
];

/**
 * @brief Identify immutable icon assets eligible for cache-first routing (REQ-076, REQ-123).
 * @details Matches `/favicon.ico`, `/apple-touch-icon*.png`, and `/icons/*` at root or any
 *          reverse-proxy subpath so HTML, CSS, JavaScript, and manifest assets stay network-first.
 *          Complexity: O(1). Side effects: none.
 * @param {string} pathname URL pathname to inspect.
 * @return {boolean} True when the pathname targets an immutable icon asset.
 * @satisfies REQ-076 REQ-123
 */
function isImmutableIconAsset(pathname) {
  return (
    pathname.endsWith("/favicon.ico") ||
    /\/apple-touch-icon[^/]*\.png$/.test(pathname) ||
    pathname.includes("/icons/")
  );
}

/**
 * @brief Persist a successful response clone into the active shell cache best-effort (REQ-123).
 * @details Clones `response` synchronously before returning the original response to the client,
 *          writing the clone into `CACHE_NAME` and ignoring storage failures.
 *          Complexity: O(1). Side effects: updates CacheStorage.
 * @param {object|string} cacheKey Request or relative URL cache key.
 * @param {object} response Fetch Response object cached when `response.ok`.
 * @return {Promise<void>} Resolves once caching finishes or is skipped.
 * @satisfies REQ-123
 */
function cacheIfOk(cacheKey, response) {
  if (!response || !response.ok) {
    return Promise.resolve();
  }
  const copy = response.clone();
  return caches
    .open(CACHE_NAME)
    .then((cache) => cache.put(cacheKey, copy))
    .catch(() => undefined);
}

/**
 * @brief Precache app-shell assets using fresh network fetches (`cache: "no-cache"`) (REQ-123).
 * @details Fetches each entry in `SHELL_ASSETS` bypassing stale HTTP/proxy caches and writes OK
 *          responses into `cache`, tolerating individual asset failures during installation.
 *          Complexity: O(assets). Side effects: populates CacheStorage.
 * @param {object} cache Opened CacheStorage bucket.
 * @return {Promise<void>} Resolves once all precache attempts settle.
 * @satisfies REQ-123
 */
function precacheShellAssets(cache) {
  return Promise.all(
    SHELL_ASSETS.map((asset) =>
      fetch(asset, { cache: "no-cache" })
        .then((response) => (response && response.ok ? cache.put(asset, response) : undefined))
        .catch(() => undefined),
    ),
  ).then(() => undefined);
}

/**
 * @brief Precache core app-shell assets during Service Worker installation (REQ-123).
 */
self.addEventListener("install", (event) => {
  event.waitUntil(
    caches
      .open(CACHE_NAME)
      .then((cache) => precacheShellAssets(cache))
      .catch(() => undefined)
      .then(() => self.skipWaiting()),
  );
});

/**
 * @brief Purge superseded shell caches and claim active clients on activation.
 */
self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter((key) => key !== CACHE_NAME)
            .map((key) => caches.delete(key)),
        ),
      )
      .then(() => self.clients.claim()),
  );
});

/**
 * @brief Route fetches: bypass `/api/*`, network-first for app-shell code assets, cache-first for immutable icons (REQ-076, REQ-123).
 */
self.addEventListener("fetch", (event) => {
  const { request } = event;
  if (request.method !== "GET") {
    return;
  }
  const url = new URL(request.url);
  if (url.origin !== self.location.origin) {
    return;
  }
  if (url.pathname.includes("/api/")) {
    return;
  }
  if (request.mode === "navigate") {
    event.respondWith(
      fetch(request)
        .then((response) => {
          if (response && response.ok) {
            event.waitUntil(cacheIfOk("./index.html", response));
          }
          return response;
        })
        .catch(() => caches.match("./index.html").then((hit) => hit || caches.match("./"))),
    );
    return;
  }
  if (!isImmutableIconAsset(url.pathname)) {
    event.respondWith(
      fetch(request)
        .then((response) => {
          if (response && response.ok) {
            event.waitUntil(cacheIfOk(request, response));
          }
          return response;
        })
        .catch(() => caches.match(request)),
    );
    return;
  }
  event.respondWith(
    caches.match(request).then((cached) => {
      const networkFetch = fetch(request)
        .then((response) => {
          if (response && response.ok) {
            return cacheIfOk(request, response).then(() => response);
          }
          return response;
        })
        .catch(() => cached);
      if (cached) {
        event.waitUntil(networkFetch.then(() => undefined));
        return cached;
      }
      return networkFetch;
    }),
  );
});

/**
 * @brief Update the OS home-screen app badge when supported (iOS 16.4+ PWA, Chromium).
 * @param {number|null|undefined} badgeCount Badge count (`0` clears the badge).
 * @return {Promise<void>} Resolves once badge update completes or is ignored.
 */
async function syncAppBadge(badgeCount) {
  if (typeof badgeCount !== "number") {
    return;
  }
  try {
    if (badgeCount > 0 && typeof self.navigator.setAppBadge === "function") {
      await self.navigator.setAppBadge(badgeCount);
    } else if (badgeCount === 0 && typeof self.navigator.clearAppBadge === "function") {
      await self.navigator.clearAppBadge();
    }
  } catch {
    // Badge API is optional across platforms.
  }
}

/**
 * @brief Parse incoming RFC 8291 push payload and display an OS notification (REQ-123).
 */
self.addEventListener("push", (event) => {
  let data = {
    title: "Eastron SDM Monitor Alert",
    body: "Power threshold status changed.",
    tag: "eastronsdm-alert",
    event: "alert",
    badge_count: null,
    url: "./",
  };
  if (event.data) {
    try {
      const parsed = event.data.json();
      if (parsed && typeof parsed === "object") {
        data = { ...data, ...parsed };
      }
    } catch {
      const text = event.data.text();
      if (text) {
        data.body = text;
      }
    }
  }

  const options = {
    body: data.body,
    tag: data.tag || "eastronsdm-alert",
    renotify: true,
    icon: "./icons/icon-192.png",
    badge: "./icons/badge-96.png",
    vibrate: [200, 100, 200],
    requireInteraction: data.event === "armed" || data.event === "prolonged_expired",
    data: {
      url: data.url || "./",
      event: data.event || "alert",
    },
  };

  event.waitUntil(
    Promise.all([
      self.registration.showNotification(data.title || "Eastron SDM Monitor", options),
      syncAppBadge(data.badge_count),
    ]),
  );
});

/**
 * @brief Focus an open dashboard window or open the PWA entry URL on notification tap (REQ-123).
 */
self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const targetUrl = new URL(
    (event.notification.data && event.notification.data.url) || "./",
    self.registration.scope,
  ).href;

  event.waitUntil(
    self.clients
      .matchAll({ type: "window", includeUncontrolled: true })
      .then((windowClients) => {
        for (const client of windowClients) {
          if (client.url.startsWith(self.registration.scope) && "focus" in client) {
            return client.focus();
          }
        }
        if (self.clients.openWindow) {
          return self.clients.openWindow(targetUrl);
        }
        return undefined;
      }),
  );
});

/**
 * @brief Re-register rotated browser push subscriptions automatically (REQ-123).
 */
self.addEventListener("pushsubscriptionchange", (event) => {
  event.waitUntil(
    (async () => {
      try {
        const keyResponse = await fetch("./api/push/vapid-public-key", {
          credentials: "same-origin",
          cache: "no-store",
        });
        if (!keyResponse.ok) {
          return;
        }
        const keyDoc = await keyResponse.json();
        if (!keyDoc.public_key) {
          return;
        }
        const rawKey = keyDoc.public_key.replace(/-/g, "+").replace(/_/g, "/");
        const padded = rawKey + "=".repeat((4 - (rawKey.length % 4)) % 4);
        const binary = atob(padded);
        const applicationServerKey = new Uint8Array(binary.length);
        for (let i = 0; i < binary.length; i += 1) {
          applicationServerKey[i] = binary.charCodeAt(i);
        }
        const subscription = await self.registration.pushManager.subscribe({
          userVisibleOnly: true,
          applicationServerKey,
        });
        await fetch("./api/push/subscribe", {
          method: "POST",
          credentials: "same-origin",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(subscription.toJSON()),
        });
      } catch {
        // Subscription renewal will be retried on next foreground visit.
      }
    })(),
  );
});
