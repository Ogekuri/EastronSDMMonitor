//! @file web_app.rs
//! @brief `http-server` slot of the service mode: `WebApp`, `WebHandler`, `HTTP_LISTEN_ENDPOINT`, and `WEB_PORT_PLACEHOLDER`.
//! @details Serves the embedded status application (DES-119) on the
//!          hardcoded loopback endpoint (CTN-015): `GET /` and
//!          `GET /index.html` return `index.html` as
//!          `text/html; charset=utf-8` (REQ-068), `GET /app.js` returns
//!          `app.js` as `application/javascript; charset=utf-8` with the
//!          REST listen port substituted in place of
//!          `WEB_PORT_PLACEHOLDER` (REQ-069), and every other path returns
//!          `404` (REQ-070). The runner binds the listener (a bind failure
//!          is fatal, REQ-067) and enters the shared `http::serve` loop,
//!          counting every served connection on the status board. The
//!          application polls the REST service every two seconds (REQ-077).
//!          Complexity: O(1) per request plus the asset size.
//! @satisfies DES-113 DES-119 REQ-055 REQ-067 REQ-068 REQ-069 REQ-070 CTN-015

use std::net::TcpListener;
use std::sync::Arc;

use crate::eastronsdmmonitor::service::http::{self, Request, Response, ServeError, ServeHooks};
use crate::eastronsdmmonitor::service::rest_api;
use crate::eastronsdmmonitor::service::supervisor::{
    Service, ServiceContext, ServiceError, SlotId,
};
use crate::eastronsdmmonitor::service::syslog::{DebugSection, SyslogLogger};

/// @brief Loopback listen endpoint of the HTTP server (CTN-015).
pub const HTTP_LISTEN_ENDPOINT: &str = "127.0.0.1:18080";

/// @brief Placeholder replaced by the REST listen port inside `app.js` (REQ-069).
pub const WEB_PORT_PLACEHOLDER: &str = "__REST_PORT__";

/// @brief Content type of the served HTML document.
pub const TEXT_HTML: &str = "text/html; charset=utf-8";

/// @brief Content type of the served JavaScript module.
pub const TEXT_JAVASCRIPT: &str = "application/javascript; charset=utf-8";

/// @brief Embedded HTML document of the status application (DES-119).
const INDEX_HTML: &str = include_str!("web/index.html");

/// @brief Embedded JavaScript module of the status application (DES-119).
const APP_JS: &str = include_str!("web/app.js");

/// @brief Minimum delay between two idle ticks of the HTTP server loop.
const TICK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);

/// @brief Runner of the `http-server` slot.
/// @details Stateless; every run binds a fresh listener.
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
    /// @brief Bind the HTTP endpoint and serve until the stop token is set.
    /// @details A bind failure is `ServiceError::Fatal` (REQ-067); the
    ///          shared `http::serve` loop handles connections and observes
    ///          the stop token within one poll. Complexity: O(connections).
    /// @param context Execution context of the current run.
    /// @return `Ok(())` after a requested stop.
    /// @exception ServiceError::Fatal When `HTTP_LISTEN_ENDPOINT` cannot be bound.
    /// @exception ServiceError::Failure When the accept loop cannot continue.
    fn run(&self, context: ServiceContext) -> Result<(), ServiceError> {
        let listener = TcpListener::bind(HTTP_LISTEN_ENDPOINT).map_err(|error| {
            ServiceError::Fatal(format!("cannot bind {HTTP_LISTEN_ENDPOINT}: {error}"))
        })?;
        let handler = Arc::new(WebHandler {
            app_js: APP_JS.replace(WEB_PORT_PLACEHOLDER, rest_api::rest_port()),
            logger: Arc::clone(&context.logger),
        });
        let on_request = || context.board.record_request(SlotId::HttpServer);
        let hooks = ServeHooks {
            stop: &context.stop,
            on_request: &on_request,
            on_tick: &|| {},
            tick_interval: TICK_INTERVAL,
            cross_origin: false,
        };
        http::serve(listener, handler, hooks).map_err(|error| match error {
            ServeError::Fatal(text) => ServiceError::Fatal(text),
            ServeError::Failure(text) => ServiceError::Failure(text),
        })
    }
}

/// @brief Request handler of the status application.
#[derive(Debug)]
struct WebHandler {
    /// @brief JavaScript module with the REST port already substituted.
    app_js: String,
    /// @brief Shared syslog logger for `DebugSection::Http` tracing.
    logger: Arc<SyslogLogger>,
}

impl http::Handler for WebHandler {
    /// @brief Map the request path to an embedded asset.
    /// @details `/` and `/index.html` -> HTML document; `/app.js` ->
    ///          JavaScript module; every other path -> `404 Not Found`
    ///          (REQ-068 to REQ-070). Complexity: O(asset size).
    /// @param request Parsed request.
    /// @return Response of the matched asset.
    fn handle(&self, request: &Request) -> Response {
        let response = match request.path() {
            "/" | "/index.html" => Response::ok(TEXT_HTML, INDEX_HTML),
            "/app.js" => Response::ok(TEXT_JAVASCRIPT, self.app_js.as_str()),
            _ => Response::not_found(),
        };
        self.logger.debug(DebugSection::Http, || {
            format!("{} {} -> {}", request.method, request.target, response.status)
        });
        response
    }
}
