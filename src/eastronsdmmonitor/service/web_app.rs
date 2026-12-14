//! @file web_app.rs
//! @brief `http-server` slot of the service mode: `WebApp`, `WebHandler`, `HTTP_LISTEN_ENDPOINT`, and embedded PWA asset constants.
//! @details Serves the embedded multi-device PWA status application (DES-119,
//!          DES-134) and delegates `/api/*` directly to the shared
//!          `RestHandler` (DES-130) on the configured `http:host`/`http:port`
//!          listen endpoint (REQ-130, REQ-131; default `127.0.0.1:18080`,
//!          CTN-015) so an nginx reverse proxy requires only one upstream at
//!          root or any subpath. Serves `/`, `/index.html`, `/styles.css`,
//!          `/app.js`, `/sw.js` (with `Service-Worker-Allowed: /`),
//!          `/manifest.webmanifest`, `/favicon.ico`, `/apple-touch-icon.png`,
//!          `/apple-touch-icon-precomposed.png`, and `/icons/*` with accurate
//!          MIME types and cache policies
//!          (REQ-068, REQ-069, REQ-076). Rejects unsupported methods with
//!          `405 Method Not Allowed` carrying an accurate `Allow` header and
//!          unknown paths with `404 Not Found` (REQ-070), and refreshes the
//!          system metrics sampler once per second via `SystemSampler::refresh`
//!          (REQ-075). Complexity: O(asset size) per static asset request,
//!          O(REST route) for `/api/*`, plus O(proc file size) per tick.
//! @satisfies DES-113 DES-119 DES-130 DES-134 REQ-055 REQ-067 REQ-068 REQ-069 REQ-070 REQ-075 REQ-076 REQ-131 CTN-015

use std::net::TcpListener;
use std::sync::Arc;

use crate::eastronsdmmonitor::config;
use crate::eastronsdmmonitor::service::http::{
    self, Request, Response, ServeError, ServeHooks, ALLOWED_METHODS,
    CACHE_CONTROL_IMMUTABLE_ASSET,
};
use crate::eastronsdmmonitor::service::rest_api::RestHandler;
use crate::eastronsdmmonitor::service::supervisor::{
    Service, ServiceContext, ServiceError, SlotId,
};
use crate::eastronsdmmonitor::service::syslog::{DebugSection, SyslogLogger};

/// @brief Default loopback listen endpoint of the HTTP server when unconfigured (CTN-015).
pub const HTTP_LISTEN_ENDPOINT: &str = "127.0.0.1:18080";

/// @brief Content type of served HTML documents.
pub const TEXT_HTML: &str = "text/html; charset=utf-8";

/// @brief Content type of served CSS stylesheets.
pub const TEXT_CSS: &str = "text/css; charset=utf-8";

/// @brief Content type of served JavaScript scripts (REQ-069).
pub const TEXT_JAVASCRIPT: &str = "application/javascript; charset=utf-8";

/// @brief Content type of the Web App Manifest (REQ-068).
pub const APPLICATION_MANIFEST: &str = "application/manifest+json; charset=utf-8";

/// @brief Content type of SVG vector icons.
pub const IMAGE_SVG: &str = "image/svg+xml";

/// @brief Content type of PNG raster icons.
pub const IMAGE_PNG: &str = "image/png";

/// @brief Content type of multi-size ICO favicons.
pub const IMAGE_ICO: &str = "image/x-icon";

/// @brief Embedded HTML document of the status application (DES-119).
const INDEX_HTML: &str = include_str!("web/index.html");

/// @brief Embedded stylesheet of the status application (DES-119).
const STYLES_CSS: &str = include_str!("web/styles.css");

/// @brief Embedded JavaScript application using strictly relative proxy paths (DES-119, REQ-069).
const APP_JS: &str = include_str!("web/app.js");

/// @brief Embedded Progressive Web App Service Worker (DES-119, REQ-123).
const SW_JS: &str = include_str!("web/sw.js");

/// @brief Embedded Web App Manifest (DES-119, REQ-122).
const MANIFEST_WEBMANIFEST: &str = include_str!("web/manifest.webmanifest");

/// @brief Embedded master vector icon (DES-134).
const ICON_SVG: &str = include_str!("web/icons/icon.svg");

/// @brief Embedded maskable vector icon (DES-134).
const ICON_MASKABLE_SVG: &str = include_str!("web/icons/icon-maskable.svg");

/// @brief Embedded multi-size favicon ICO (16/32/48, DES-134).
const ICON_FAVICON_ICO: &[u8] = include_bytes!("web/icons/favicon.ico");

/// @brief Embedded 16x16 PNG favicon (DES-134).
const ICON_FAVICON_16: &[u8] = include_bytes!("web/icons/favicon-16.png");

/// @brief Embedded 32x32 PNG favicon (DES-134).
const ICON_FAVICON_32: &[u8] = include_bytes!("web/icons/favicon-32.png");

/// @brief Embedded 152x152 opaque iPad Apple Touch Icon (DES-134).
const ICON_APPLE_152: &[u8] = include_bytes!("web/icons/apple-touch-icon-152.png");

/// @brief Embedded 167x167 opaque iPad Pro Apple Touch Icon (DES-134).
const ICON_APPLE_167: &[u8] = include_bytes!("web/icons/apple-touch-icon-167.png");

/// @brief Embedded 180x180 opaque iPhone Apple Touch Icon (DES-134).
const ICON_APPLE_180: &[u8] = include_bytes!("web/icons/apple-touch-icon-180.png");

/// @brief Embedded 192x192 standard PWA icon (DES-134).
const ICON_192: &[u8] = include_bytes!("web/icons/icon-192.png");

/// @brief Embedded 512x512 standard PWA icon (DES-134).
const ICON_512: &[u8] = include_bytes!("web/icons/icon-512.png");

/// @brief Embedded 192x192 maskable PWA icon (DES-134).
const ICON_MASKABLE_192: &[u8] = include_bytes!("web/icons/icon-maskable-192.png");

/// @brief Embedded 512x512 maskable PWA icon (DES-134).
const ICON_MASKABLE_512: &[u8] = include_bytes!("web/icons/icon-maskable-512.png");

/// @brief Embedded 96x96 monochrome Web Push notification badge (DES-134).
const ICON_BADGE_96: &[u8] = include_bytes!("web/icons/badge-96.png");

/// @brief Minimum delay between two idle ticks of the HTTP server loop.
const TICK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);

/// @brief Runner of the `http-server` slot.
/// @details Stateless; every run binds a fresh listener and delegates `/api/*`
///          to the shared `RestHandler` (DES-130).
#[derive(Debug, Clone, Copy, Default)]
pub struct WebApp;

impl WebApp {
    /// @brief Build the runner.
    /// @details Complexity: O(1).
    /// @return Runner instance.
    pub fn new() -> Self {
        Self
    }
}

impl Service for WebApp {
    /// @brief Bind the configured HTTP endpoint and serve static PWA assets plus same-origin `/api/*` until stopped.
    /// @details Reads the effective `(host, port)` from `context.configuration` via
    ///          `config::listen_endpoint` (falling back to the CTN-015 default when
    ///          unavailable). A bind failure is `ServiceError::Fatal` (REQ-067); the
    ///          shared `http::serve` loop handles connections, refreshes the system
    ///          metrics sampler once per second via `SystemSampler::refresh`
    ///          (REQ-075), and observes the stop token within one poll.
    ///          Complexity: O(connections) plus O(proc file size) per tick.
    /// @param context Execution context of the current run.
    /// @return `Ok(())` after a requested stop.
    /// @exception ServiceError::Fatal When the configured HTTP listen endpoint cannot be bound.
    /// @exception ServiceError::Failure When the accept loop cannot continue.
    /// @satisfies CTN-015 DES-130 REQ-067 REQ-068 REQ-069 REQ-075 REQ-131
    fn run(&self, context: ServiceContext) -> Result<(), ServiceError> {
        let (host, port) = context
            .configuration
            .read()
            .ok()
            .and_then(|effective| config::listen_endpoint(&effective.schema, config::HTTP.token))
            .unwrap_or_else(|| {
                (
                    config::DEFAULT_HTTP_HOST.to_owned(),
                    config::DEFAULT_HTTP_PORT.parse().unwrap_or(18080),
                )
            });
        let endpoint = config::format_endpoint(&host, port);
        let listener = TcpListener::bind((host.as_str(), port))
            .map_err(|error| ServiceError::Fatal(format!("cannot bind {endpoint}: {error}")))?;
        let rest = RestHandler::new(
            Arc::clone(&context.board),
            Arc::clone(&context.configuration),
            Arc::clone(&context.metrics),
            Arc::clone(&context.logger),
            std::process::id(),
        );
        let handler = Arc::new(WebHandler {
            rest,
            logger: Arc::clone(&context.logger),
        });
        let on_request = || context.board.record_request(SlotId::HttpServer);
        let on_tick = || {
            if let Ok(mut sampler) = context.metrics.lock() {
                if let Err(error) = sampler.refresh() {
                    sampler.record_failure(error);
                }
            }
        };
        let hooks = ServeHooks {
            stop: &context.stop,
            on_request: &on_request,
            on_tick: &on_tick,
            tick_interval: TICK_INTERVAL,
        };
        http::serve(listener, handler, hooks).map_err(|error| match error {
            ServeError::Fatal(text) => ServiceError::Fatal(text),
            ServeError::Failure(text) => ServiceError::Failure(text),
        })
    }
}

/// @brief Request handler of the reverse-proxy-ready web application and same-origin `/api/*` proxy (DES-130).
#[derive(Debug)]
struct WebHandler {
    /// @brief Shared REST handler serving `/api/*` under the HTTP origin (DES-130).
    rest: RestHandler,
    /// @brief Shared syslog logger for `DebugSection::Http` tracing.
    logger: Arc<SyslogLogger>,
}

impl http::Handler for WebHandler {
    /// @brief Delegate `/api/*` to `RestHandler` and map static paths to embedded PWA assets.
    /// @details Enforces `GET`/`HEAD` on static assets (`405` with `Allow: GET, HEAD, OPTIONS`
    ///          otherwise), emits `Cache-Control: no-store` on HTML/CSS/JS/SW/manifest,
    ///          `Service-Worker-Allowed: /` on `/sw.js`, and immutable cache headers on icons
    ///          (REQ-068, REQ-069, REQ-070, REQ-076). Complexity: O(asset size).
    /// @param request Parsed request.
    /// @return Response of the matched route or asset.
    /// @satisfies DES-119 DES-130 DES-134 REQ-068 REQ-069 REQ-070 REQ-076
    fn handle(&self, request: &Request) -> Response {
        let path = request.path();
        if path.starts_with("/api/") {
            return self.rest.handle(request);
        }
        let response = if !matches!(request.method.as_str(), "GET" | "HEAD") {
            Response::method_not_allowed_with(ALLOWED_METHODS)
        } else {
            match path {
                "/" | "/index.html" => Response::ok(TEXT_HTML, INDEX_HTML),
                "/styles.css" => Response::ok(TEXT_CSS, STYLES_CSS),
                "/app.js" => Response::ok(TEXT_JAVASCRIPT, APP_JS),
                "/sw.js" => Response::ok(TEXT_JAVASCRIPT, SW_JS)
                    .with_header("Service-Worker-Allowed", "/"),
                "/manifest.webmanifest" => Response::ok(APPLICATION_MANIFEST, MANIFEST_WEBMANIFEST),
                "/favicon.ico" | "/icons/favicon.ico" => {
                    Response::ok(IMAGE_ICO, ICON_FAVICON_ICO)
                        .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET)
                }
                "/apple-touch-icon.png"
                | "/apple-touch-icon-precomposed.png"
                | "/icons/apple-touch-icon-180.png" => {
                    Response::ok(IMAGE_PNG, ICON_APPLE_180)
                        .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET)
                }
                "/icons/apple-touch-icon-167.png" => Response::ok(IMAGE_PNG, ICON_APPLE_167)
                    .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET),
                "/icons/apple-touch-icon-152.png" => Response::ok(IMAGE_PNG, ICON_APPLE_152)
                    .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET),
                "/icons/favicon-16.png" => Response::ok(IMAGE_PNG, ICON_FAVICON_16)
                    .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET),
                "/icons/favicon-32.png" => Response::ok(IMAGE_PNG, ICON_FAVICON_32)
                    .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET),
                "/icons/icon-192.png" => Response::ok(IMAGE_PNG, ICON_192)
                    .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET),
                "/icons/icon-512.png" => Response::ok(IMAGE_PNG, ICON_512)
                    .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET),
                "/icons/icon-maskable-192.png" => Response::ok(IMAGE_PNG, ICON_MASKABLE_192)
                    .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET),
                "/icons/icon-maskable-512.png" => Response::ok(IMAGE_PNG, ICON_MASKABLE_512)
                    .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET),
                "/icons/badge-96.png" => Response::ok(IMAGE_PNG, ICON_BADGE_96)
                    .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET),
                "/icons/icon.svg" => Response::ok(IMAGE_SVG, ICON_SVG)
                    .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET),
                "/icons/icon-maskable.svg" => Response::ok(IMAGE_SVG, ICON_MASKABLE_SVG)
                    .with_cache_control(CACHE_CONTROL_IMMUTABLE_ASSET),
                _ => Response::not_found(),
            }
        };
        self.logger.debug(DebugSection::Http, || {
            format!("{} {} -> {}", request.method, request.target, response.status)
        });
        response
    }
}
