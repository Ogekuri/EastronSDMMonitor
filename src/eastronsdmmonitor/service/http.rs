//! @file http.rs
//! @brief Minimal blocking HTTP/1.1 server of the service mode: `Request`, `Response`, `Handler`, `ServeHooks`, `ServeError`, and `serve`.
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
//!          `CONNECTION_TIMEOUT`, bounded by `MAX_REQUEST_HEAD_BYTES`,
//!          parsed by `parse_request` (strict request line and header
//!          fields, CRLF or LF line endings), and routed; `GET` and `HEAD`
//!          reach the handler, `OPTIONS` yields `204`, every other method
//!          yields `405` with `Allow`, and a malformed head yields `400`.
//!          Every response carries `Cache-Control: no-store` and
//!          `Connection: close`; servers enabled through
//!          `ServeHooks::cross_origin` add `Access-Control-Allow-Origin: *`
//!          to every response (REQ-076). Per-connection I/O failures are
//!          client-side and dropped; an accept or connection-thread spawn
//!          failure streak reports `ServeError::Failure` so the slot stops
//!          spinning on a dead listener. Complexity: O(1) per accepted
//!          connection plus O(request head size) on its connection thread.
//! @satisfies DES-114 DES-115 DES-116 REQ-070 REQ-076

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::eastronsdmmonitor::config;
use crate::eastronsdmmonitor::service::supervisor::StopToken;

/// @brief Maximum accepted size of one request head in bytes.
pub const MAX_REQUEST_HEAD_BYTES: usize = 16 * 1024;

/// @brief Total budget of one connection: deadline of the request head read and timeout of the response write.
/// @details Bounds the lifetime of one connection thread to about twice this budget (DES-114).
pub const CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);

/// @brief Name of the thread serving one accepted connection.
pub const CONNECTION_THREAD_NAME: &str = "eastronsdmmonitor/connection";

/// @brief Sleep between two non-blocking accept attempts while idle.
pub const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// @brief Consecutive accept failures tolerated before the server reports a failure.
pub const MAX_ACCEPT_FAILURES: u32 = 100;

/// @brief Methods accepted by both servers, listed in the `Allow` header.
pub const ALLOWED_METHODS: &str = "GET, HEAD, OPTIONS";

/// @brief Parsed request head of one connection.
/// @details The body is never read because only body-less methods are
///          accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// @brief Request method, for example `GET`.
    pub method: String,
    /// @brief Request target as received, including an optional query string.
    pub target: String,
    /// @brief Header fields in reception order with trimmed values.
    pub headers: Vec<(String, String)>,
}

impl Request {
    /// @brief Return the request target without its query string.
    /// @return Path portion of the target.
    #[must_use]
    pub fn path(&self) -> &str {
        self.target.split('?').next().unwrap_or(&self.target)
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
    /// @brief Whether the `Access-Control-Allow-Origin: *` header is emitted.
    pub cross_origin: bool,
    /// @brief Whether the `Allow` header is emitted.
    pub allow: bool,
}

impl Response {
    /// @brief Build a `200 OK` response.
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
            cross_origin: false,
            allow: false,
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

    /// @brief Build a `204 No Content` response for `OPTIONS` preflights.
    /// @details The response emits neither `Content-Type` nor
    ///          `Content-Length`.
    /// @return Empty response.
    pub fn options() -> Self {
        Self {
            status: 204,
            reason: "No Content",
            content_type: "",
            body: Vec::new(),
            cross_origin: false,
            allow: false,
        }
    }

    /// @brief Build a `404 Not Found` response.
    /// @return Empty response with a plain-text diagnostic body.
    pub fn not_found() -> Self {
        Self::ok("text/plain; charset=utf-8", "404 Not Found\n").with_status(404, "Not Found")
    }

    /// @brief Build a `405 Method Not Allowed` response carrying `Allow`.
    /// @return Empty response with a plain-text diagnostic body and `Allow`.
    pub fn method_not_allowed() -> Self {
        let mut response = Self::ok("text/plain; charset=utf-8", "405 Method Not Allowed\n")
            .with_status(405, "Method Not Allowed");
        response.allow = true;
        response
    }

    /// @brief Build a `400 Bad Request` response.
    /// @return Empty response with a plain-text diagnostic body.
    pub fn bad_request() -> Self {
        Self::ok("text/plain; charset=utf-8", "400 Bad Request\n").with_status(400, "Bad Request")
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
}

/// @brief Request handler of one server.
/// @details Implemented by the web application and by the REST API; called
///          on the connection thread of the request for `GET` and `HEAD`.
pub trait Handler: Send + Sync {
    /// @brief Answer one request.
    /// @param request Parsed request head.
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
///          consecutive accept or spawn failures. Connection threads still
///          running when the loop returns are terminated by the process exit.
///          Complexity: O(1) per poll plus one thread spawn per connection.
/// @param listener Bound listener owned by the loop; closed when the loop returns.
/// @param handler Handler invoked for `GET` and `HEAD` requests on the connection threads.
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
/// @details Applies the response write timeout, reads the request head under
///          the total deadline `CONNECTION_TIMEOUT` (a peer dripping bytes
///          cannot hold the thread longer), parses and routes it, writes the
///          response, and closes the connection; every I/O failure and every
///          expired deadline is client-side and discarded. Complexity:
///          O(request head size).
/// @param stream Accepted connection.
/// @param handler Handler invoked for `GET` and `HEAD`.
/// @param cross_origin Whether responses carry the cross-origin header.
/// @return `Ok(())` when the response was written or the peer was dropped; `Err` on a local setup failure.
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
        Ok(request) => route(&request, handler, cross_origin),
        Err(_) => {
            let mut response = Response::bad_request();
            response.cross_origin = cross_origin;
            response
        }
    };
    let _ = write_response(&stream, &response, include_body);
    Ok(())
}

/// @brief Read one request head up to the blank line under one total deadline.
/// @details Reads line by line until a blank line ends the head; every read is
///          bounded by the time left before `deadline`, so a peer that keeps
///          sending bytes without completing the head cannot hold the
///          connection thread longer than the budget. `None` results when the
///          peer closes first, when the deadline expires, when the head
///          exceeds `MAX_REQUEST_HEAD_BYTES`, or when a read fails.
///          Complexity: O(head size).
/// @param stream Connection whose read timeout follows the remaining budget.
/// @param reader Buffered reader over the connection.
/// @param deadline Instant after which the incomplete head is abandoned.
/// @return `Ok(Some(bytes))` with the head including the blank line, or `Ok(None)`.
/// @exception io::Error When a timeout cannot be applied to the connection.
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

/// @brief Parse one request head into a `Request`.
/// @details Strict grammar: `METHOD SP TARGET SP HTTP/1.0|1.1` request line
///          with exactly two spaces, header fields shaped `Name: value`
///          with a non-empty name free of spaces, LF or CRLF line endings.
///          Complexity: O(head size).
/// @param head Request head bytes including the terminating blank line.
/// @return Parsed request.
/// @exception `Err(reason)` When the head violates the grammar.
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
    })
}

/// @brief Route one parsed request by method.
/// @details `GET` and `HEAD` reach the handler; `OPTIONS` yields `204`;
///          every other method yields `405` with `Allow`. The cross-origin
///          flag is applied to every produced response (REQ-076).
///          Complexity: O(handler cost).
/// @param request Parsed request.
/// @param handler Handler of the server.
/// @param cross_origin Whether the response carries the cross-origin header.
/// @return Response of the selected branch.
fn route(request: &Request, handler: &dyn Handler, cross_origin: bool) -> Response {
    let mut response = match request.method.as_str() {
        "GET" | "HEAD" => handler.handle(request),
        "OPTIONS" => Response::options(),
        _ => Response::method_not_allowed(),
    };
    response.cross_origin = cross_origin;
    response
}

/// @brief Write one response and close the connection.
/// @details Renders the status line, `Content-Type`, `Content-Length`,
///          `Cache-Control`, `Connection: close`, the optional
///          `Access-Control-Allow-Origin` and `Allow` headers, the blank
///          line, and the body unless `include_body` is `false` (`HEAD`).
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
    head.push_str("Cache-Control: no-store\r\nConnection: close\r\n");
    if response.cross_origin {
        head.push_str("Access-Control-Allow-Origin: *\r\n");
    }
    if response.allow {
        head.push_str(&format!("Allow: {ALLOWED_METHODS}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    if include_body {
        stream.write_all(&response.body)?;
    }
    stream.flush()
}
