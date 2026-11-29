//! Bounded, opt-in OAuth request diagnostics. All recorded labels are fixed.
use super::{IngressKind, Route, public_route};
use hyper::{Method, Request, StatusCode, Version, header};
use std::{
    io::Write,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc::{SyncSender, sync_channel},
    },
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

    pub fn record(&self, event: &'static str, detail: &'static str) {
        let Some(id) = next_slot(&self.0) else {
            return;
        };
        enqueue(format!(
            "VEYL_OAUTH_TRANSPORT event={event} id={id} detail={detail}"
        ));
    }
}

pub(super) struct Diagnostics(AtomicUsize);

impl Diagnostics {
    pub(super) fn from_env() -> Option<Self> {
        trace_enabled().then(|| {
            let _ = output();
            Self(AtomicUsize::new(0))
        })
    }

    pub(super) fn start(
        &self,
        request: &Request<impl Sized>,
        ingress: IngressKind,
    ) -> Option<Event> {
        let id = next_slot(&self.0)?;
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
