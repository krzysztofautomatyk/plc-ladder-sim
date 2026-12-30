//! The door: a loopback listener that lets through only requests with a valid
//! token, few enough and small enough. The protocol itself is the SDK's.

use super::call_log::{CallLog, HTTP};
use super::config::{AuthError, Config, Principal};
use super::service::TagServer;
use crate::stamp::Stamp;
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::header::{
    HeaderValue, AUTHORIZATION, CACHE_CONTROL, CONNECTION, ORIGIN, RETRY_AFTER, WWW_AUTHENTICATE,
};
use hyper::http::StatusCode;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::{TokioIo, TokioTimer};
use parking_lot::Mutex;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use std::convert::Infallible;
use std::pin::pin;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tracing::error;

pub const PATH: &str = "/mcp";
const ACCEPT_BACKOFF: Duration = Duration::from_millis(200);
/// How long a connection may finish its last request once its time is up.
const CLOSE_GRACE: Duration = Duration::from_secs(10);
const LOG_TICK: Duration = Duration::from_secs(5);

type Reply = Response<BoxBody<Bytes, Infallible>>;
/// The places that one connection takes, with the index of the principal.
type Held = Mutex<Vec<(usize, OwnedSemaphorePermit)>>;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub connections: usize,
    /// Of these, how many one principal may hold.
    pub connections_per_principal: usize,
    /// Requests per second of one principal; as many may come at once.
    pub requests_per_second: u32,
    pub body_bytes: usize,
    pub header_time: Duration,
    /// From the end of the headers to the reply.
    pub request_time: Duration,
    pub connection_time: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            connections: 32,
            connections_per_principal: 12,
            requests_per_second: 100,
            // A program of 200 networks fits.
            body_bytes: 256 * 1024,
            header_time: Duration::from_secs(5),
            // TIA Portal needs seconds for a small project, and a minute for a large one.
            request_time: Duration::from_secs(120),
            connection_time: Duration::from_secs(300),
        }
    }
}

/// Requests a principal may still send. It fills up evenly to one second's worth.
struct Allowance {
    left: f64,
    since: Instant,
}

pub struct Door {
    config: Config,
    limits: Limits,
    allowances: Mutex<Vec<Allowance>>,
    /// Connections of each principal.
    places: Vec<Arc<Semaphore>>,
    log: Arc<CallLog>,
    mcp: StreamableHttpService<TagServer, NeverSessionManager>,
}

impl Door {
    pub fn new(config: Config, limits: Limits, server: TagServer) -> Arc<Self> {
        let now = Instant::now();
        let allowances = config
            .principals
            .iter()
            .map(|_| Allowance {
                left: f64::from(limits.requests_per_second),
                since: now,
            })
            .collect();
        let places = config
            .principals
            .iter()
            .map(|_| Arc::new(Semaphore::new(limits.connections_per_principal)))
            .collect();
        let log = Arc::clone(&server.log);
        // No sessions, so no table of them that a client could fill. Loopback
        // hosts are the SDK's default list.
        let sdk = StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_json_response(true)
            .with_max_request_body_bytes(limits.body_bytes)
            .enforce_origin_validation();
        Arc::new(Self {
            config,
            limits,
            allowances: Mutex::new(allowances),
            places,
            log,
            mcp: StreamableHttpService::new(
                move || Ok(server.clone()),
                Arc::new(NeverSessionManager::default()),
                sdk,
            ),
        })
    }

    fn within_rate(&self, principal: &Principal, now: Instant) -> bool {
        let rate = f64::from(self.limits.requests_per_second);
        let mut allowances = self.allowances.lock();
        let Some(allowance) = allowances.get_mut(principal.index) else {
            return false;
        };
        let gained = now.saturating_duration_since(allowance.since).as_secs_f64() * rate;
        allowance.left = (allowance.left + gained).min(rate);
        allowance.since = now;
        if allowance.left < 1.0 {
            return false;
        }
        allowance.left -= 1.0;
        true
    }

    /// Whether this connection counts, or can now count, among those of the
    /// principal. `held` belongs to the connection and gives the places back.
    fn has_place(&self, principal: &Principal, held: &Held) -> bool {
        let mut held = held.lock();
        if held.iter().any(|(index, _)| *index == principal.index) {
            return true;
        }
        let place = self.places.get(principal.index);
        match place.and_then(|place| Arc::clone(place).try_acquire_owned().ok()) {
            Some(place) => {
                held.push((principal.index, place));
                true
            }
            None => false,
        }
    }

    async fn answer(&self, mut request: Request<Incoming>, held: &Held) -> Reply {
        if self.log.is_closed() {
            return closing(refusal(
                StatusCode::SERVICE_UNAVAILABLE,
                "the application is closing",
            ));
        }
        // A web page. The SDK refuses it as well, but only one that has a token; without one it
        // would look like a client with a wrong token.
        if request.headers().contains_key(ORIGIN) {
            self.log.note(None, HTTP, "HOST_OR_ORIGIN", "");
            return closing(refusal(StatusCode::FORBIDDEN, "not for web pages"));
        }
        let mut authorization = request.headers().get_all(AUTHORIZATION).iter();
        let header = match (authorization.next(), authorization.next()) {
            (Some(value), None) => value.to_str().ok(),
            _ => None,
        };
        let principal = match self.config.authenticate(header, Stamp::now()) {
            Ok(principal) => principal,
            Err(e) => {
                let outcome = match e {
                    AuthError::Unknown => "BAD_TOKEN",
                    AuthError::Expired => "TOKEN_EXPIRED",
                };
                self.log.note(None, HTTP, outcome, "");
                // The same answer for both, and the connection ends, so a caller
                // without a token does not keep one.
                let mut reply = refusal(StatusCode::UNAUTHORIZED, "missing or wrong token");
                reply
                    .headers_mut()
                    .insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
                return closing(reply);
            }
        };
        if !self.has_place(&principal, held) {
            self.log
                .note(Some(&principal), HTTP, "TOO_MANY_CONNECTIONS", "");
            return closing(refusal(
                StatusCode::TOO_MANY_REQUESTS,
                "too many connections",
            ));
        }
        if !self.within_rate(&principal, Instant::now()) {
            self.log.note(Some(&principal), HTTP, "RATE_LIMITED", "");
            let mut reply = refusal(StatusCode::TOO_MANY_REQUESTS, "too many requests");
            reply
                .headers_mut()
                .insert(RETRY_AFTER, HeaderValue::from_static("1"));
            // Its place is free for others while it waits.
            return closing(reply);
        }
        if request.uri().path() != PATH {
            return refusal(StatusCode::NOT_FOUND, "not found");
        }
        // The SDK gets the principal and never the token.
        request.headers_mut().remove(AUTHORIZATION);
        request.extensions_mut().insert(Arc::clone(&principal));

        let handled = tokio::time::timeout(self.limits.request_time, self.mcp.handle(request));
        let mut reply = match handled.await {
            Ok(reply) => reply,
            Err(_) => closing(refusal(
                StatusCode::REQUEST_TIMEOUT,
                "request took too long",
            )),
        };
        let outcome = match reply.status() {
            StatusCode::FORBIDDEN => Some("HOST_OR_ORIGIN"),
            StatusCode::PAYLOAD_TOO_LARGE => Some("TOO_LARGE"),
            StatusCode::REQUEST_TIMEOUT => Some("TIMEOUT"),
            status if status.is_server_error() => Some("INTERNAL_ERROR"),
            status if status.is_client_error() => Some("BAD_REQUEST"),
            _ => None,
        };
        if let Some(outcome) = outcome {
            self.log.note(Some(&principal), HTTP, outcome, "");
        }
        reply
            .headers_mut()
            .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        reply
    }

    async fn serve_connection(self: Arc<Self>, stream: TcpStream) {
        let door = Arc::clone(&self);
        let held = Arc::new(Held::default());
        let service = service_fn(move |request| {
            let (door, held) = (Arc::clone(&door), Arc::clone(&held));
            async move { Ok::<_, Infallible>(door.answer(request, &held).await) }
        });
        let connection = http1::Builder::new()
            .timer(TokioTimer::new())
            .header_read_timeout(self.limits.header_time)
            .max_buf_size(32 * 1024)
            .serve_connection(TokioIo::new(stream), service);
        let mut connection = pin!(connection);
        // How a connection ends is not logged: any local process could then push
        // everything else out of the log.
        tokio::select! {
            _ = connection.as_mut() => {}
            () = tokio::time::sleep(self.limits.connection_time) => {
                connection.as_mut().graceful_shutdown();
                let _ = tokio::time::timeout(CLOSE_GRACE, connection).await;
            }
        }
    }

    /// Serves until it is dropped, and the connections end with it.
    pub async fn serve(self: Arc<Self>, listener: TcpListener) {
        let slots = Arc::new(Semaphore::new(self.limits.connections));
        let mut tick = tokio::time::interval(LOG_TICK);
        let mut connections = tokio::task::JoinSet::new();
        loop {
            let accepted = tokio::select! {
                accepted = listener.accept() => accepted,
                // Takes the finished ones out, so that they do not pile up.
                Some(_) = connections.join_next() => continue,
                _ = tick.tick() => {
                    self.log.tick();
                    continue;
                }
            };
            let stream = match accepted {
                Ok((stream, _)) => stream,
                Err(e) => {
                    error!(error = %e, "MCP accept failed");
                    tokio::time::sleep(ACCEPT_BACKOFF).await;
                    continue;
                }
            };
            let Ok(slot) = Arc::clone(&slots).try_acquire_owned() else {
                // Closed at once rather than left to wait without an answer.
                self.log.note(None, HTTP, "TOO_MANY_CONNECTIONS", "");
                continue;
            };
            let _ = stream.set_nodelay(true);
            let door = Arc::clone(&self);
            connections.spawn(async move {
                door.serve_connection(stream).await;
                drop(slot);
            });
        }
    }
}

/// The connection ends after this reply.
fn closing(mut reply: Reply) -> Reply {
    reply
        .headers_mut()
        .insert(CONNECTION, HeaderValue::from_static("close"));
    reply
}

fn refusal(status: StatusCode, message: &str) -> Reply {
    let body = serde_json::json!({ "error": message }).to_string();
    let mut reply = Response::new(Full::new(Bytes::from(body)).boxed());
    *reply.status_mut() = status;
    let headers = reply.headers_mut();
    headers.insert(
        hyper::header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    reply
}
