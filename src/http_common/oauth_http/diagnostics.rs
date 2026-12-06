//! Bounded, opt-in OAuth request diagnostics. All recorded labels are fixed.
use super::{IngressKind, Route, public_route};
use bytes::Bytes;
use http_body_util::Full;
use hyper::{
    Method, Request, Response, StatusCode, Version,
    body::{Body, Frame, SizeHint},
    header,
};
use std::{
    convert::Infallible,
    io::Write,
    pin::Pin,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc::{SyncSender, sync_channel},
    },
    task::{Context, Poll},
    time::Instant,
};

const LIMIT: usize = 128;
// The output queue is independently smaller than the event budget so a
// stalled writer retains only a small fraction of one diagnostic burst.
const QUEUE_LIMIT: usize = 64;
static OUTPUT: OnceLock<Option<SyncSender<String>>> = OnceLock::new();
static DROPPED: AtomicUsize = AtomicUsize::new(0);

fn output() -> Option<&'static SyncSender<String>> {
    OUTPUT
        .get_or_init(|| {
            let (send, receive) = sync_channel::<String>(QUEUE_LIMIT);
            std::thread::Builder::new()
                .name("veyl-oauth-trace".into())
                .spawn(move || {
                    for line in &receive {
                        if writeln!(std::io::stderr().lock(), "{line}").is_err() {
                            DROPPED.fetch_add(1 + receive.try_iter().count(), Ordering::Relaxed);
                            break;
                        }
                    }
                })
                .ok()
                .map(|_| send)
        })
        .as_ref()
}

fn enqueue(line: String) {
    if !OUTPUT
        .get()
        .and_then(Option::as_ref)
        .is_some_and(|sender| sender.try_send(line).is_ok())
    {
        DROPPED.fetch_add(1, Ordering::Relaxed);
    }
}

/// Local operator diagnostics. Disabled tracing has neither a queue nor a counter.
pub fn dropped_output() -> Option<usize> {
    OUTPUT.get().map(|_| DROPPED.load(Ordering::Relaxed))
}

fn trace_enabled() -> bool {
    std::env::var_os("VEYL_OAUTH_HTTP_TRACE").as_deref() == Some(std::ffi::OsStr::new("1"))
}

fn next_slot(counter: &AtomicUsize) -> Option<usize> {
    counter
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
            (count < LIMIT).then_some(count + 1)
        })
        .ok()
        .map(|prev| prev + 1)
}

/// Bounded pre-handler transport diagnostics for public ingress sockets.
pub struct TransportDiagnostics(AtomicUsize);

impl TransportDiagnostics {
    pub fn from_env() -> Option<Self> {
        trace_enabled().then(|| {
            let _ = output();
            Self(AtomicUsize::new(0))
        })
    }

    pub fn accept(&self) -> Option<ConnectionTrace> {
        let id = TraceId(next_slot(&self.0)?);
        id.record("tcp_accept", "public");
        Some(ConnectionTrace { id, closed: false })
    }
}

/// Each traced listener serves at most one HTTP request per connection.
#[derive(Clone, Copy)]
pub struct TraceId(usize);

impl TraceId {
    pub fn record(self, event: &'static str, detail: &'static str) {
        enqueue(format!(
            "VEYL_OAUTH_TRANSPORT event={event} id={} detail={detail}",
            self.0
        ));
    }

    pub fn activity(self, sequence: u64) {
        enqueue(format!(
            "VEYL_OAUTH_TRANSPORT event=activity id={} call=call-{sequence}",
            self.0
        ));
    }
}

pub struct ConnectionTrace {
    id: TraceId,
    closed: bool,
}

impl ConnectionTrace {
    pub fn id(&self) -> TraceId {
        self.id
    }

    pub fn close(mut self, result: Result<(), hyper::Error>) {
        match result {
            Ok(()) => self.finish("complete"),
            Err(err) => {
                let detail = if err.is_timeout() {
                    "timeout"
                } else if err.is_incomplete_message() {
                    "incomplete"
                } else if err.is_body_write_aborted() {
                    "body_aborted"
                } else if err.is_parse() {
                    "parse"
                } else if err.is_shutdown() {
                    "shutdown_io"
                } else {
                    "io_or_protocol"
                };
                self.id.record("http_error", detail);
                self.finish("error");
            }
        }
    }

    pub fn reject(mut self, detail: &'static str) {
        self.id.record("busy_drop", detail);
        self.finish("rejected");
    }

    pub fn timeout(mut self) {
        self.id.record("http_error", "timeout");
        self.finish("error");
    }

    fn finish(&mut self, detail: &'static str) {
        self.closed = true;
        self.id.record("close", detail);
    }
}

impl Drop for ConnectionTrace {
    fn drop(&mut self) {
        if !self.closed {
            self.id.record("close", "aborted");
        }
    }
}

/// Reports server-side body handoff. Hyper connection completion is recorded
/// separately, because polling a body does not establish socket delivery.
pub struct TracedBody {
    inner: Full<Bytes>,
    trace: Option<TraceId>,
}

impl TracedBody {
    pub fn response(
        mut reply: Response<Full<Bytes>>,
        trace: Option<TraceId>,
        head: bool,
        detail: &'static str,
    ) -> Response<Self> {
        let mut body_trace = trace;
        if let Some(id) = trace {
            let status = reply.status();
            enqueue(format!(
                "VEYL_OAUTH_TRANSPORT event=response id={} status={} detail={detail}",
                id.0,
                status.as_u16()
            ));
            // Never use a client-supplied correlation value.
            reply.headers_mut().insert(
                "x-veyl-request-id",
                header::HeaderValue::from_str(&id.0.to_string()).expect("numeric diagnostic ID"),
            );
            if head
                || status == StatusCode::NO_CONTENT
                || status == StatusCode::NOT_MODIFIED
                || reply.body().is_end_stream()
            {
                id.record("body", "empty");
                body_trace = None;
            }
        }
        reply.map(|inner| Self {
            inner,
            trace: body_trace,
        })
    }
}

impl Body for TracedBody {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        let frame = Pin::new(&mut self.inner).poll_frame(cx);
        if matches!(frame, Poll::Ready(Some(_)))
            && let Some(trace) = self.trace.take()
        {
            trace.record("body", "frame_polled");
        }
        frame
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}

impl Drop for TracedBody {
    fn drop(&mut self) {
        if let Some(trace) = self.trace {
            trace.record("body", "not_polled");
        }
    }
}

impl Event {
    pub(super) fn start(request: &Request<impl Sized>, ingress: IngressKind) -> Option<Event> {
        let id = request.extensions().get::<TraceId>()?.0;
        let event = Event {
            id,
            started: Instant::now(),
            stage: "proxy_validation",
            status: None,
        };
        let method = match *request.method() {
            Method::GET => "GET",
            Method::HEAD => "HEAD",
            Method::POST => "POST",
            Method::OPTIONS => "OPTIONS",
            Method::DELETE => "DELETE",
            _ => "other",
        };
        let route = match public_route(request.uri().path()) {
            Some(Route::Mcp) => "mcp",
            Some(Route::ProtectedResource) => "protected_resource",
            Some(Route::AuthorizationServer) => "authorization_server",
            Some(Route::Register) => "register",
            Some(Route::Authorize) => "authorize",
            Some(Route::Token) => "token",
            None => "other",
        };
        let ingress = match ingress {
            IngressKind::Direct => "direct",
            IngressKind::TailscaleFunnel => "tailscale",
            IngressKind::CloudflareTunnel => "cloudflare",
        };
        let http = match request.version() {
            Version::HTTP_10 => "1.0",
            Version::HTTP_11 => "1.1",
            _ => "other",
        };
        let origin = request.headers().contains_key(header::ORIGIN);
        let funnel_marked = request.headers().contains_key("tailscale-funnel-request");
        enqueue(format!(
            "VEYL_OAUTH_HTTP event=start id={id} method={method} route={route} ingress={ingress} http={http} origin={origin} funnel_marked={funnel_marked}"
        ));
        Some(event)
    }
}

pub(super) struct Event {
    id: usize,
    started: Instant,
    stage: &'static str,
    status: Option<StatusCode>,
}

impl Event {
    pub(super) fn stage(trace: &mut Option<Self>, stage: &'static str) {
        if let Some(trace) = trace {
            trace.stage = stage;
        }
    }

    pub(super) fn finish(&mut self, status: StatusCode) {
        self.status = Some(status);
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        let event = if self.status.is_some() {
            "end"
        } else {
            "aborted"
        };
        let status = self.status.map_or(0, |status| status.as_u16());
        enqueue(format!(
            "VEYL_OAUTH_HTTP event={event} id={} stage={} status={status} elapsed_ms={}",
            self.id,
            self.stage,
            self.started.elapsed().as_millis()
        ));
    }
}
