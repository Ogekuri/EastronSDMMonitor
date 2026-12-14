//! @file http.rs
//! @brief Blocking HTTP/1.1 server of the service mode: `Request`, `Response`, `Handler`, `ServeHooks`, `ServeError`, and `serve`.
//! @details Implements both listen endpoints on `std::net::TcpListener`
//!          without a third-party HTTP crate (DES-115). The accept loop
//!          polls a non-blocking listener every `POLL_INTERVAL`, so the stop
//!          token is observed within one poll (DES-114), and invokes
//!          `ServeHooks::on_tick` whenever `ServeHooks::tick_interval`
//!          elapsed since the previous tick. Each accepted connection is
//!          served on its own detached thread, so a slow or stalled peer
//!          never delays the accept loop, the tick, or the stop poll
//!          (DES-114, REQ-075); connection threads inherit the blocked
//!          lifecycle signal mask of the runner thread (DES-116) and end with
//!          the process. The request head is read under the total deadline
//!          `CONNECTION_TIMEOUT`, bounded by `MAX_REQUEST_HEAD_BYTES`
//!          (DES-129), parsed by `parse_request` (strict request line and
//!          header fields, CRLF or LF line endings), and optional request
//!          bodies up to `MAX_REQUEST_BODY_BYTES` are read within the same
//!          deadline (REQ-114). `GET`, `HEAD`, `POST`, and `DELETE` reach the
//!          handler so per-route method enforcement returns accurate `405`
//!          `Allow` headers (REQ-070); `OPTIONS` yields `204`; malformed
//!          heads or truncated bodies yield `400`; oversize bodies yield
//!          `413`. Responses emit per-response `Cache-Control` (defaulting to
//!          `no-store`), `Connection: close`, optional `Allow` and extra
//!          headers, and `Access-Control-Allow-Origin: *` when `cross_origin`
//!          is enabled (REQ-076). Complexity: O(request head + body size).
//! @satisfies DES-114 DES-115 DES-116 DES-129 REQ-070 REQ-076 REQ-114

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::eastronsdmmonitor::config;
use crate::eastronsdmmonitor::service::supervisor::StopToken;

/// @brief Maximum accepted size of one request head in bytes (DES-129).
pub const MAX_REQUEST_HEAD_BYTES: usize = 16 * 1024;

/// @brief Maximum accepted size of one request body in bytes (REQ-114).
pub const MAX_REQUEST_BODY_BYTES: usize = 16 * 1024;

/// @brief Total budget of one connection: deadline of the request read and timeout of the response write.
/// @details Bounds the lifetime of one connection thread to about twice this budget (DES-114).
pub const CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);

/// @brief Name of the thread serving one accepted connection.
pub const CONNECTION_THREAD_NAME: &str = "eastronsdmmonitor/connection";

/// @brief Sleep between two non-blocking accept attempts while idle.
pub const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// @brief Consecutive accept failures tolerated before the server reports a failure.
pub const MAX_ACCEPT_FAILURES: u32 = 100;

/// @brief Default methods accepted on read-only endpoints, listed in the `Allow` header.
pub const ALLOWED_METHODS: &str = "GET, HEAD, OPTIONS";

/// @brief Methods accepted on POST-only endpoints, listed in the `Allow` header.
pub const ALLOWED_POST_METHODS: &str = "POST, OPTIONS";

/// @brief Default `Cache-Control` value for dynamic API, HTML, and Service Worker responses (REQ-076).
pub const CACHE_CONTROL_NO_STORE: &str = "no-store";

/// @brief Long-lived `Cache-Control` value for immutable static icon assets (REQ-076).
pub const CACHE_CONTROL_IMMUTABLE_ASSET: &str = "public, max-age=86400, immutable";

/// @brief Parsed HTTP/1.x request head and bounded body of one connection (REQ-114).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// @brief Request method, for example `GET` or `POST`.
    pub method: String,
    /// @brief Request target as received, including an optional query string.
    pub target: String,
    /// @brief Header fields in reception order with trimmed values.
    pub headers: Vec<(String, String)>,
    /// @brief Request body bytes (empty for body-less requests).
    pub body: Vec<u8>,
}

impl Request {
    /// @brief Return the request target without its query string.
    /// @return Path portion of the target.
    #[must_use]
    pub fn path(&self) -> &str {
        self.target.split('?').next().unwrap_or(&self.target)
    }

    /// @brief Return the raw query string following `?`, if present.
    /// @return Query slice without the leading `?`, or `None`.
    #[must_use]
    pub fn query(&self) -> Option<&str> {
        self.target.split_once('?').map(|(_, query)| query)
    }

    /// @brief Return the first raw query parameter value matching `key`.
    /// @param key Exact query parameter name.
    /// @return Parameter value slice, or `None` when absent.
    #[must_use]
    pub fn query_param(&self, key: &str) -> Option<&str> {
        self.query()?.split('&').find_map(|pair| {
            let (name, value) = pair.split_once('=')?;
            (name == key).then_some(value)
        })
    }

    /// @brief Return the first header value whose name matches case-insensitively.
    /// @param name Header field name.
    /// @return Trimmed header value, or `None` when absent.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// @brief Return the `Host` request header when present and non-empty (REQ-114).
    /// @return Host value or `None`.
    #[must_use]
    pub fn host(&self) -> Option<&str> {
        self.header("host").map(str::trim).filter(|v| !v.is_empty())
    }

    /// @brief Return the first `X-Forwarded-Host` entry set by a reverse proxy (REQ-114).
    /// @return Forwarded host value or `None`.
    #[must_use]
    pub fn forwarded_host(&self) -> Option<&str> {
        self.header("x-forwarded-host")
            .and_then(|value| value.split(',').next())
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }

    /// @brief Return the first `X-Forwarded-Proto` entry set by a reverse proxy (REQ-114).
    /// @return Forwarded scheme (`http` / `https`) or `None`.
    #[must_use]
    pub fn forwarded_proto(&self) -> Option<&str> {
        self.header("x-forwarded-proto")
            .and_then(|value| value.split(',').next())
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }
}

/// @brief HTTP response rendered by `write_response`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// @brief Status code.
    pub status: u16,
    /// @brief Reason phrase matching the status code.
    pub reason: &'static str,
    /// @brief `Content-Type` header value.
    pub content_type: &'static str,
    /// @brief Response body bytes.
    pub body: Vec<u8>,
    /// @brief `Cache-Control` header value (REQ-076).
    pub cache_control: &'static str,
    /// @brief Whether the `Access-Control-Allow-Origin: *` header is emitted.
    pub cross_origin: bool,
    /// @brief Optional `Allow` header value emitted on `405 Method Not Allowed` responses.
    pub allow: Option<&'static str>,
    /// @brief Additional response headers emitted verbatim.
    pub extra_headers: Vec<(&'static str, String)>,
}

impl Response {
    /// @brief Build a `200 OK` response with `Cache-Control: no-store`.
    /// @details Complexity: O(body size).
    /// @param content_type `Content-Type` header value.
    /// @param body Response body bytes.
    /// @return Response without cross-origin and `Allow` headers.
    pub fn ok(content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 200,
            reason: "OK",
            content_type,
            body: body.into(),
            cache_control: CACHE_CONTROL_NO_STORE,
            cross_origin: false,
            allow: None,
            extra_headers: Vec::new(),
        }
    }

    /// @brief Build a `200 OK` JSON response from one JSON value.
    /// @details Serializes `value` with the compact serializer of the
    ///          configuration subsystem. Complexity: O(value size).
    /// @param value JSON value to serialize.
    /// @return Response with `application/json; charset=utf-8`.
    pub fn json(value: &Value) -> Self {
        Self::ok(
            "application/json; charset=utf-8",
            config::json_document(value),
        )
    }

    /// @brief Build a JSON response with a custom HTTP status code and reason phrase.
    /// @param status HTTP status code.
    /// @param reason HTTP reason phrase.
    /// @param value JSON value to serialize.
    /// @return Response with `application/json; charset=utf-8`.
    pub fn json_with_status(status: u16, reason: &'static str, value: &Value) -> Self {
        Self::json(value).with_status(status, reason)
    }

    /// @brief Build a `204 No Content` response for `OPTIONS` preflights.
    /// @details The response emits neither `Content-Type` nor `Content-Length`.
    /// @return Empty response.
    pub fn options() -> Self {
        Self {
            status: 204,
            reason: "No Content",
            content_type: "",
            body: Vec::new(),
            cache_control: CACHE_CONTROL_NO_STORE,
            cross_origin: false,
            allow: None,
            extra_headers: Vec::new(),
        }
    }

    /// @brief Build a `404 Not Found` response.
    /// @return Response with a plain-text diagnostic body.
    pub fn not_found() -> Self {
        Self::ok("text/plain; charset=utf-8", "404 Not Found\n").with_status(404, "Not Found")
    }

    /// @brief Build a `405 Method Not Allowed` response carrying the default `Allow` header.
    /// @return Response with a plain-text diagnostic body and `Allow: GET, HEAD, OPTIONS`.
    pub fn method_not_allowed() -> Self {
        Self::method_not_allowed_with(ALLOWED_METHODS)
    }

    /// @brief Build a `405 Method Not Allowed` response with an explicit `Allow` header (REQ-070).
    /// @param allow Value of the `Allow` header.
    /// @return Response with status `405` and the provided `Allow` header.
    pub fn method_not_allowed_with(allow: &'static str) -> Self {
        let mut response = Self::ok("text/plain; charset=utf-8", "405 Method Not Allowed\n")
            .with_status(405, "Method Not Allowed");
        response.allow = Some(allow);
        response
    }

    /// @brief Build a `400 Bad Request` response.
    /// @return Response with a plain-text diagnostic body.
    pub fn bad_request() -> Self {
        Self::ok("text/plain; charset=utf-8", "400 Bad Request\n").with_status(400, "Bad Request")
    }

    /// @brief Build a `400 Bad Request` response with an explicit diagnostic message.
    /// @param message Human-readable diagnostic line.
    /// @return Plain-text `400 Bad Request` response.
    pub fn bad_request_with(message: impl Into<String>) -> Self {
        let mut text = message.into();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        Self::ok("text/plain; charset=utf-8", text).with_status(400, "Bad Request")
    }

    /// @brief Build a `413 Payload Too Large` response (REQ-070, REQ-114).
    /// @return Response with status `413` and plain-text body.
    pub fn payload_too_large() -> Self {
        Self::ok("text/plain; charset=utf-8", "413 Payload Too Large\n")
            .with_status(413, "Payload Too Large")
    }

    /// @brief Replace the status code and reason phrase of a response.
    /// @details Complexity: O(1).
    /// @param status New status code.
    /// @param reason New reason phrase.
    /// @return Response with the replaced status.
    #[must_use]
    pub fn with_status(mut self, status: u16, reason: &'static str) -> Self {
        self.status = status;
        self.reason = reason;
        self
    }

    /// @brief Override the `Cache-Control` header value (REQ-076).
    /// @param cache_control Cache-Control directive string.
    /// @return Response with updated cache policy.
    #[must_use]
    pub fn with_cache_control(mut self, cache_control: &'static str) -> Self {
        self.cache_control = cache_control;
        self
    }

    /// @brief Append an additional response header.
    /// @param name Header field name.
    /// @param value Header field value.
    /// @return Response with appended header.
    #[must_use]
    pub fn with_header(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.extra_headers.push((name, value.into()));
        self
    }
}

/// @brief Request handler of one server.
/// @details Implemented by the web application and by the REST API; called
///          on the connection thread of the request.
pub trait Handler: Send + Sync {
    /// @brief Answer one request.
    /// @param request Parsed request head and body.
    /// @return Response to render.
    fn handle(&self, request: &Request) -> Response;
}

/// @brief Runtime parameters of one `serve` loop.
/// @details Groups the borrowed callbacks so the loop signature stays fixed.
pub struct ServeHooks<'a> {
    /// @brief Stop token polled between two accept attempts.
    pub stop: &'a StopToken,
    /// @brief Callback invoked once per accepted connection.
    pub on_request: &'a dyn Fn(),
    /// @brief Callback invoked whenever `tick_interval` elapsed.
    pub on_tick: &'a dyn Fn(),
    /// @brief Minimum delay between two `on_tick` calls.
    pub tick_interval: Duration,
    /// @brief Whether every response carries `Access-Control-Allow-Origin: *`.
    pub cross_origin: bool,
}

/// @brief Failure reported by `serve`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServeError {
    /// @brief The listener is unusable; the slot must stop and the process restart (REQ-067).
    Fatal(String),
    /// @brief The accept loop cannot continue; the slot stops without a process restart.
    Failure(String),
}

/// @brief Outcome of reading a bounded request body from the client stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BodyReadError {
    /// @brief Missing/invalid `Content-Length`, unsupported `Transfer-Encoding`, or truncated body.
    BadRequest,
    /// @brief Declared `Content-Length` exceeds `MAX_REQUEST_BODY_BYTES`.
    PayloadTooLarge,
}

/// @brief Accept connections until the stop token is set.
/// @details Switches the listener to non-blocking mode, then loops:
///          returns when the stop token is set; calls `on_tick` when the tick
///          interval elapsed; accepts one connection, counts it through
///          `on_request`, and hands it to a detached connection thread
///          (named `CONNECTION_THREAD_NAME`, inheriting the blocked
///          lifecycle signal mask of the calling runner thread) running
///          `handle_connection`, so the loop never waits for a peer; sleeps
///          `POLL_INTERVAL` when no connection is pending or when `accept`
///          fails; reports `ServeError::Failure` after `MAX_ACCEPT_FAILURES`
///          consecutive accept or spawn failures. Complexity: O(1) per poll
///          plus one thread spawn per connection.
/// @param listener Bound listener owned by the loop; closed when the loop returns.
/// @param handler Handler invoked for routed requests on the connection threads.
/// @param hooks Stop token, counters, tick callback, and cross-origin policy.
/// @return `Ok(())` when the stop token ended the loop.
/// @exception ServeError::Fatal When the non-blocking mode cannot be set.
/// @exception ServeError::Failure When the accept or spawn failure streak exceeds `MAX_ACCEPT_FAILURES`.
pub fn serve(
    listener: TcpListener,
    handler: Arc<dyn Handler>,
    hooks: ServeHooks<'_>,
) -> Result<(), ServeError> {
    listener.set_nonblocking(true).map_err(|error| {
        ServeError::Fatal(format!(
            "cannot set the listener to non-blocking mode: {error}"
        ))
    })?;
    let mut last_tick = Instant::now();
    let mut accept_failures = 0_u32;
    let mut spawn_failures = 0_u32;
    loop {
        if hooks.stop.is_stopped() {
            return Ok(());
        }
        if last_tick.elapsed() >= hooks.tick_interval {
            (hooks.on_tick)();
            last_tick = Instant::now();
        }
        match listener.accept() {
            Ok((stream, _)) => {
                accept_failures = 0;
                (hooks.on_request)();
                let connection = Arc::clone(&handler);
                let cross_origin = hooks.cross_origin;
                let spawned = thread::Builder::new()
                    .name(CONNECTION_THREAD_NAME.to_owned())
                    .spawn(move || {
                        let _ = handle_connection(stream, connection.as_ref(), cross_origin);
                    });
                if let Err(error) = spawned {
                    spawn_failures += 1;
                    if spawn_failures >= MAX_ACCEPT_FAILURES {
                        return Err(ServeError::Failure(format!(
                            "cannot spawn {CONNECTION_THREAD_NAME}: {error}"
                        )));
                    }
                } else {
                    spawn_failures = 0;
                }
            }
            Err(error) => {
                if error.kind() != io::ErrorKind::WouldBlock {
                    accept_failures += 1;
                    if accept_failures >= MAX_ACCEPT_FAILURES {
                        return Err(ServeError::Failure(format!(
                            "accept failed {MAX_ACCEPT_FAILURES} times in a row: {error}"
                        )));
                    }
                }
                thread::sleep(POLL_INTERVAL);
            }
        }
    }
}

/// @brief Serve one accepted connection on its own thread.
/// @details Sets the socket to blocking mode (DES-129), applies the response
///          write timeout, reads the request head and optional bounded body
///          under `CONNECTION_TIMEOUT` (REQ-114), parses and routes it,
///          writes the response, and closes the connection. Complexity:
///          O(request head + body size).
/// @param stream Accepted connection.
/// @param handler Handler invoked for routed requests.
/// @param cross_origin Whether responses carry the cross-origin header.
/// @return `Ok(())` when the response was written or the peer was dropped; `Err` on a local setup failure.
/// @satisfies DES-129 REQ-070 REQ-114
fn handle_connection(
    stream: TcpStream,
    handler: &dyn Handler,
    cross_origin: bool,
) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(CONNECTION_TIMEOUT))?;
    let deadline = Instant::now() + CONNECTION_TIMEOUT;
    let mut reader = BufReader::new(&stream);
    let head = match read_request_head(&stream, &mut reader, deadline) {
        Ok(Some(head)) => head,
        _ => return Ok(()),
    };
    let include_body = !head.starts_with(b"HEAD ");
    let response = match parse_request(&head) {
        Ok(mut request) => match read_request_body(&stream, &mut reader, &request, deadline) {
            Ok(body) => {
                request.body = body;
                route(&request, handler, cross_origin)
            }
            Err(BodyReadError::PayloadTooLarge) => {
                let mut response = Response::payload_too_large();
                response.cross_origin = cross_origin;
                response
            }
            Err(BodyReadError::BadRequest) => {
                let mut response = Response::bad_request();
                response.cross_origin = cross_origin;
                response
            }
        },
        Err(_) => {
            let mut response = Response::bad_request();
            response.cross_origin = cross_origin;
            response
        }
    };
    let _ = write_response(&stream, &response, include_body);
    let _ = stream.shutdown(Shutdown::Write);
    Ok(())
}

/// @brief Read one request head up to the blank line under one total deadline (DES-129).
/// @details Reads line by line bounded by the remaining `MAX_REQUEST_HEAD_BYTES`
///          budget and the time left before `deadline`. Complexity: O(head size).
/// @param stream Connection whose read timeout follows the remaining budget.
/// @param reader Buffered reader over the connection.
/// @param deadline Instant after which the incomplete head is abandoned.
/// @return `Ok(Some(bytes))` with the head including the blank line, or `Ok(None)`.
/// @exception io::Error When a timeout cannot be applied to the connection.
/// @satisfies DES-129
fn read_request_head(
    stream: &TcpStream,
    reader: &mut impl BufRead,
    deadline: Instant,
) -> io::Result<Option<Vec<u8>>> {
    let mut head = Vec::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(None);
        }
        stream.set_read_timeout(Some(remaining))?;
        let budget = (MAX_REQUEST_HEAD_BYTES - head.len() + 1) as u64;
        let mut line = Vec::new();
        let count = match reader.by_ref().take(budget).read_until(b'\n', &mut line) {
            Ok(count) => count,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                return Ok(None);
            }
            Err(_) => return Ok(None),
        };
        if count == 0 || head.len() + count > MAX_REQUEST_HEAD_BYTES {
            return Ok(None);
        }
        let blank = line.iter().all(|byte| *byte == b'\r' || *byte == b'\n');
        head.extend_from_slice(&line);
        if blank {
            return Ok(Some(head));
        }
    }
}

/// @brief Read a bounded request body declared via `Content-Length` within `deadline` (REQ-114).
/// @details Rejects unsupported `Transfer-Encoding` headers with `400 Bad Request`,
///          invalid `Content-Length` with `400 Bad Request`, bodies exceeding
///          `MAX_REQUEST_BODY_BYTES` with `413 Payload Too Large`, and truncated or
///          timed-out bodies with `400 Bad Request`. Complexity: O(body size).
/// @param stream Client socket whose read timeout follows `deadline`.
/// @param reader Buffered reader positioned immediately after the request head.
/// @param request Parsed request head providing `Transfer-Encoding` and `Content-Length`.
/// @param deadline Absolute deadline shared with the head read.
/// @return Body bytes (empty when `Content-Length` is absent or zero).
/// @exception BodyReadError On malformed length, unsupported transfer encoding, or oversize body.
/// @satisfies REQ-070 REQ-114
fn read_request_body(
    stream: &TcpStream,
    reader: &mut impl BufRead,
    request: &Request,
    deadline: Instant,
) -> Result<Vec<u8>, BodyReadError> {
    if let Some(encoding) = request.header("transfer-encoding") {
        if !encoding.eq_ignore_ascii_case("identity") {
            return Err(BodyReadError::BadRequest);
        }
    }
    let Some(raw_len) = request.header("content-length") else {
        return Ok(Vec::new());
    };
    let content_length = raw_len
        .trim()
        .parse::<usize>()
        .map_err(|_| BodyReadError::BadRequest)?;
    if content_length == 0 {
        return Ok(Vec::new());
    }
    if content_length > MAX_REQUEST_BODY_BYTES {
        return Err(BodyReadError::PayloadTooLarge);
    }
    let mut body = vec![0_u8; content_length];
    let mut offset = 0;
    while offset < content_length {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(BodyReadError::BadRequest);
        }
        stream
            .set_read_timeout(Some(remaining))
            .map_err(|_| BodyReadError::BadRequest)?;
        match reader.read(&mut body[offset..]) {
            Ok(0) => return Err(BodyReadError::BadRequest),
            Ok(count) => offset += count,
            Err(_) => return Err(BodyReadError::BadRequest),
        }
    }
    Ok(body)
}

/// @brief Parse one request head into a `Request`.
/// @details Strict grammar: `METHOD SP TARGET SP HTTP/1.0|1.1` request line
///          with exactly two spaces, header fields shaped `Name: value`
///          with a non-empty name free of spaces, LF or CRLF line endings.
///          Complexity: O(head size).
/// @param head Request head bytes including the terminating blank line.
/// @return Parsed request with an empty body vector.
/// @exception `Err(reason)` When the head violates the grammar.
/// @satisfies REQ-070 REQ-114
pub fn parse_request(head: &[u8]) -> Result<Request, &'static str> {
    let text = std::str::from_utf8(head).map_err(|_| "request head is not valid UTF-8")?;
    let mut lines = text.lines();
    let request_line = lines.next().ok_or("empty request head")?;
    let mut parts = request_line.split(' ');
    let method = parts.next().ok_or("missing method")?;
    let target = parts.next().ok_or("missing target")?;
    let version = parts.next().ok_or("missing HTTP version")?;
    if parts.next().is_some() || method.is_empty() || target.is_empty() {
        return Err("malformed request line");
    }
    if version != "HTTP/1.1" && version != "HTTP/1.0" {
        return Err("unsupported HTTP version");
    }
    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (name, value) = line.split_once(':').ok_or("malformed header field")?;
        if name.is_empty() || name.contains(' ') {
            return Err("malformed header name");
        }
        headers.push((name.to_owned(), value.trim().to_owned()));
    }
    Ok(Request {
        method: method.to_owned(),
        target: target.to_owned(),
        headers,
        body: Vec::new(),
    })
}

/// @brief Route one parsed request by method.
/// @details `GET`, `HEAD`, `POST`, and `DELETE` reach the handler so each
///          route enforces its own allowed methods with an accurate `Allow`
///          header; `OPTIONS` yields `204`; every other method yields `405`
///          with `Allow`. The cross-origin flag is applied to every produced
///          response (REQ-076). Complexity: O(handler cost).
/// @param request Parsed request.
/// @param handler Handler of the server.
/// @param cross_origin Whether the response carries the cross-origin header.
/// @return Response of the selected branch.
fn route(request: &Request, handler: &dyn Handler, cross_origin: bool) -> Response {
    let mut response = match request.method.as_str() {
        "GET" | "HEAD" | "POST" | "DELETE" => handler.handle(request),
        "OPTIONS" => {
            let mut resp = Response::options();
            if cross_origin {
                resp = resp
                    .with_header("Access-Control-Allow-Methods", "GET, HEAD, POST, OPTIONS")
                    .with_header("Access-Control-Allow-Headers", "Content-Type, Accept");
            }
            resp
        }
        _ => Response::method_not_allowed(),
    };
    response.cross_origin = cross_origin;
    response
}

/// @brief Write one response and close the connection.
/// @details Renders the status line, `Content-Type`, `Content-Length`,
///          per-response `Cache-Control`, `Connection: close`, optional
///          `Access-Control-Allow-Origin`, `Allow`, and extra headers, the
///          blank line, and the body unless `include_body` is `false` (`HEAD`).
///          A `204` response omits the entity headers. Complexity: O(response
///          size).
/// @param stream Connection to write.
/// @param response Response to render.
/// @param include_body Whether the body bytes are written.
/// @return `Ok(())` when every byte was written.
/// @exception io::Error When the peer closed the connection or the write timed out.
fn write_response(
    mut stream: &TcpStream,
    response: &Response,
    include_body: bool,
) -> io::Result<()> {
    let mut head = String::new();
    if response.status == 204 {
        head.push_str("HTTP/1.1 204 No Content\r\n");
    } else {
        head.push_str(&format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n",
            response.status,
            response.reason,
            response.content_type,
            response.body.len()
        ));
    }
    head.push_str(&format!(
        "Cache-Control: {}\r\nConnection: close\r\n",
        response.cache_control
    ));
    if response.cross_origin {
        head.push_str("Access-Control-Allow-Origin: *\r\n");
    }
    if let Some(allow) = response.allow {
        head.push_str(&format!("Allow: {allow}\r\n"));
    }
    for (name, value) in &response.extra_headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    if include_body {
        stream.write_all(&response.body)?;
    }
    stream.flush()
}
