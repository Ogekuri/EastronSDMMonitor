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

const CACHE_NAME = "eastronsdmmonitor-shell-v5";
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
 * @brief Precache core app-shell assets during Service Worker installation.
 */
self.addEventListener("install", (event) => {
  event.waitUntil(
    caches
      .open(CACHE_NAME)
      .then((cache) => cache.addAll(SHELL_ASSETS))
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
 * @brief Route fetches: bypass cache for `/api/*`, network-first for navigations, cache-first for static assets.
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
            const copy = response.clone();
            caches.open(CACHE_NAME).then((cache) => cache.put("./index.html", copy)).catch(() => undefined);
          }
          return response;
        })
        .catch(() => caches.match("./index.html").then((hit) => hit || caches.match("./"))),
    );
    return;
  }
  event.respondWith(
    caches.match(request).then((cached) => {
      const networkFetch = fetch(request)
        .then((response) => {
          if (response && response.ok) {
            const copy = response.clone();
            caches.open(CACHE_NAME).then((cache) => cache.put(request, copy)).catch(() => undefined);
          }
          return response;
        })
        .catch(() => cached);
      return cached || networkFetch;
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
    requireInteraction: data.event === "armed",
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
