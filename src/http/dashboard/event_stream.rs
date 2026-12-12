//! Explicitly opened event streams. The ordinary HTTP/MCP response
//! stays a Full body; only this admitted route allocates a streaming task.
use super::*;
use crate::goals::chronological;
use bytes::Bytes;
use hyper::body::{Body, Frame, SizeHint};
use rustix::event::{EventfdFlags, PollFd, PollFlags, Timespec, eventfd, poll};
use std::{
    convert::Infallible,
    future::{Future, poll_fn},
    os::fd::OwnedFd,
    pin::{Pin, pin},
    task::{Context, Poll},
};
use tokio::sync::{OwnedSemaphorePermit, mpsc, watch};

const MAX_STREAMS: usize = 4;
const MAX_LIFE: Duration = Duration::from_secs(30 * 60);
const RECHECK: Duration = Duration::from_secs(5);
const SEND_DEADLINE: Duration = Duration::from_secs(1);
const MAX_FRAME: usize = 32 * 1024;

pub(super) fn slots() -> Arc<tokio::sync::Semaphore> {
    Arc::new(tokio::sync::Semaphore::new(MAX_STREAMS))
}

// Response extensions are cloneable; the actual stream is consumed only
// once at the service boundary. Keep its permit through body drop.
#[derive(Clone)]
pub(in crate::http) struct Start {
    state: Arc<State>,
    scope: Scope,
    query: ReadQuery,
    page: Value,
    watch: Option<Arc<OwnedFd>>,
    permit: Arc<OwnedSemaphorePermit>,
    auth_changes: Option<watch::Receiver<u64>>,
}

#[derive(Clone)]
enum ReadQuery {
    Browser(Value),
    OwnerState(Value),
    Chronological(chronological::Query),
}

impl ReadQuery {
    fn after(&self) -> Option<String> {
        match self {
            Self::Browser(query) | Self::OwnerState(query) => query["after"].as_str().map(str::to_owned),
            Self::Chronological(query) => Some(query.after()),
        }
    }

    fn advance(&mut self, page: &Value) {
        match self {
            Self::Browser(query) | Self::OwnerState(query) => query["after"] = page["next_after"].clone(),
            Self::Chronological(query) => query.advance(page),
        }
    }
}

#[derive(Clone)]
pub(in crate::http) enum Scope {
    Local(String),
    Owner(Arc<OwnerStream>),
}

pub(in crate::http) struct OwnerStream {
    pub identity: mcp_gateway::http_common::oauth_http::Identity,
    pub bearer: header::HeaderValue,
    pub client: String,
    pub workspace: PathBuf,
    pub session_id: Option<String>,
    pub session_scope: super::super::SessionScope,
}

pub(super) async fn prepare(state: &Arc<State>, key: &str, query: Value) -> Reply {
    let Some(admin) = &state.admin else {
        return missing();
    };
    let Ok(permit) = admin.event_slots.clone().try_acquire_owned() else {
        return simple(Status::SERVICE_UNAVAILABLE, "Too many open event streams");
    };
    // Subscribe before the read and revalidate after it, so a concurrent
    // logout cannot leave a stale session admitted to the stream.
    let auth_changes = admin.event_auth_changes.subscribe();
    let scope = Scope::Local(key.to_owned());
    let query = ReadQuery::Browser(query);
    let (page, watcher) =
        match read_page(state.policy.path().to_owned(), query.clone(), scope.clone()).await {
            Ok(result) => result,
            Err(error) => return json_response(Status::CONFLICT, json!({"error":error}), None),
        };
    if !authorized(state, &scope).await {
        return simple(Status::UNAUTHORIZED, "Pair to open the dashboard");
    }
    reply(
        state,
        scope,
        query,
        page,
        watcher,
        permit,
        Some(auth_changes),
    )
}

pub(in crate::http) async fn prepare_owner(
    state: &Arc<State>,
    request: &Request<Incoming>,
    admission: OwnerStream,
) -> Reply {
    let Some(goal) = super::super::one(request.headers(), "Veyl-Goal-Id")
        .filter(|id| id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
    else {
        return simple(Status::BAD_REQUEST, "Invalid goal identity");
    };
    if super::super::one(request.headers(), "accept") != Some("text/event-stream")
        || !request.body().is_end_stream()
        || request.uri().query().is_some()
    {
        return simple(Status::BAD_REQUEST, "Invalid goal stream request");
    }
    let after = if request.headers().contains_key("last-event-id") {
        let Some(after) = super::super::one(request.headers(), "last-event-id").and_then(|value| {
            let parsed = value.parse::<u64>().ok()?;
            (value.len() <= 20
                && value.bytes().all(|b| b.is_ascii_digit())
                && (value.len() == 1 || !value.starts_with('0')))
            .then_some(parsed)
        }) else {
            return simple(Status::BAD_REQUEST, "Invalid event cursor");
        };
        after
    } else {
        0
    };
    let Ok(permit) = state.goal_event_slots.clone().try_acquire_owned() else {
        return simple(Status::SERVICE_UNAVAILABLE, "Too many open goal streams");
    };
    let scope = Scope::Owner(Arc::new(admission));
    let query = ReadQuery::OwnerState(json!({"goal_id":goal, "after":after.to_string()}));
    let (page, watcher) =
        match read_page(state.policy.path().to_owned(), query.clone(), scope.clone()).await {
            Ok(result) => result,
            Err(error) if error == "Goal unavailable" => {
                return simple(Status::NOT_FOUND, "Goal unavailable");
            }
            Err(error) if error == "Event cursor is ahead of current revision" => {
                return simple(
                    Status::CONFLICT,
                    "Event cursor is ahead of current revision",
                );
            }
            Err(_) => return simple(Status::SERVICE_UNAVAILABLE, "Goal events unavailable"),
        };
    if !authorized(state, &scope).await {
        return simple(Status::UNAUTHORIZED, "Goal stream authorization expired");
    }
    reply(state, scope, query, page, watcher, permit, None)
}

pub(in crate::http) async fn chronology(
    state: &Arc<State>,
    request: &Request<Incoming>,
    mut query: chronological::Query,
    scope: Scope,
    force_stream: bool,
) -> Reply {
    if request.method() != Method::GET || !request.body().is_end_stream() {
        return bad();
    }
    let headers = request.headers();
    let cursor = super::super::one(headers, "last-event-id");
    let stream = force_stream || super::super::one(headers, "accept") == Some("text/event-stream");
    if headers.contains_key("last-event-id") && (!stream || cursor.is_none())
        || stream && query.stream(cursor).is_none()
    {
        return bad();
    }
    let (slots, changes) = match &scope {
        Scope::Local(_) => {
            let Some(admin) = &state.admin else { return missing(); };
            (&admin.event_slots, Some(admin.event_auth_changes.subscribe()))
        }
        Scope::Owner(_) => (&state.goal_event_slots, None),
    };
    let permit = if stream {
        let Ok(permit) = slots.clone().try_acquire_owned() else {
            return simple(Status::SERVICE_UNAVAILABLE, "Too many open goal streams");
        };
        Some(permit)
    } else {
        None
    };
    let query = ReadQuery::Chronological(query);
    let (page, watcher) = match read_page(state.policy.path().to_owned(), query.clone(), scope.clone()).await {
        Ok(result) => result,
        Err(error) if error == "Goal unavailable" => return missing(),
        Err(error) if error == "Event cursor is ahead of current revision" =>
            return simple(Status::CONFLICT, "Event cursor is ahead of current revision"),
        Err(_) => return unavailable(),
    };
    if !authorized(state, &scope).await {
        return simple(Status::UNAUTHORIZED, "Goal event authorization expired");
    }
    match permit {
        Some(permit) => reply(state, scope, query, page, watcher, permit, changes),
        None => ok(page),
    }
}

fn reply(
    state: &Arc<State>,
    scope: Scope,
    query: ReadQuery,
    page: Value,
    watcher: Option<Arc<OwnedFd>>,
    permit: OwnedSemaphorePermit,
    auth_changes: Option<watch::Receiver<u64>>,
) -> Reply {
    let mut reply = asset("", "text/event-stream; charset=utf-8");
    reply
        .headers_mut()
        .insert("x-accel-buffering", header::HeaderValue::from_static("no"));
    reply.extensions_mut().insert(Start {
        state: state.clone(),
        scope,
        query,
        page,
        watch: watcher,
        permit: Arc::new(permit),
        auth_changes,
    });
    reply
}

async fn authorized(state: &Arc<State>, scope: &Scope) -> bool {
    let key = match scope {
        Scope::Local(key) => key,
        Scope::Owner(owner) => {
            if let Some(id) = &owner.session_id
                && !state.sessions
                .lock()
                .await
                .get(id)
                .is_some_and(|session| {
                    session.is_live() && session.belongs_to(&owner.client, &owner.session_scope)
                })
            {
                return false;
            }
            let state = state.clone();
            let owner = owner.clone();
            return tokio::task::spawn_blocking(move || owner.authorized(&state))
                .await
                .unwrap_or(false);
        }
    };
    let Some(admin) = &state.admin else {
        return false;
    };
    admin
        .sessions
        .lock()
        .await
        .get(key)
        .is_some_and(|session| !session.remote && session.active_at(Instant::now()))
}

impl OwnerStream {
    fn authorized(&self, state: &State) -> bool {
        let now = super::super::unix_seconds();
        if now >= self.identity.expires_at {
            return false;
        }
        let Some(oauth) = &state.oauth else {
            return false;
        };
        let Ok((_policy, settings)) = state.policy.read() else {
            return false;
        };
        let Some((index, identity)) = oauth.admit(&settings, self.bearer.to_str().ok(), now) else {
            return false;
        };
        if identity != self.identity || identity.mode != super::super::ConnectionMode::Standard {
            return false;
        }
        let owned;
        let client = if let Some(index) = index {
            &settings.clients[index]
        } else {
            let Ok(client) = oauth.resolve_unified_client(&settings, &identity, now) else {
                return false;
            };
            owned = client;
            &owned
        };
        client.root == self.workspace
            && client.id == self.client
            && super::super::permit_tool(Tool::GoalGet, client, state, &settings, true, now, true)
                .is_ok()
    }

    fn page(&self, config: &std::path::Path, query: Value) -> Result<Value, String> {
        let owner_id = super::super::oauth::job_owner(&self.identity);
        let owner = crate::goals::Owner {
            id: &owner_id,
            workspace: &self.workspace,
        };
        let goal = query["goal_id"].as_str().ok_or("Goal unavailable")?;
        let after = query["after"]
            .as_str()
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or("Invalid event cursor")?;
        let (revision, snapshot) =
            crate::goals::sessions::owner_state(config, goal, &owner)?.ok_or("Goal unavailable")?;
        if revision < after {
            return Err("Event cursor is ahead of current revision".into());
        }
        Ok(json!({
            "after":after.to_string(),
            "next_after":revision.to_string(),
            "history_gap":after != 0 && revision > after.saturating_add(1),
            "snapshot":snapshot,
        }))
    }
}

async fn read_page(
    config: PathBuf,
    query: ReadQuery,
    scope: Scope,
) -> Result<(Value, Option<Arc<OwnedFd>>), String> {
    // Register before the snapshot to cover a publication between the
    // snapshot and waiting. A failed watch falls back to the bounded
    // active-stream recheck, never to an idle gateway polling service.
    let (page, watcher) = tokio::task::spawn_blocking(move || {
        let watcher = crate::goals::supervisor::watch_progress(None, &config).ok();
        let page = match (scope, query) {
            (Scope::Local(_), ReadQuery::Browser(query)) => crate::goals::browser::dashboard(&config, query),
            (Scope::Owner(owner), ReadQuery::OwnerState(query)) => owner.page(&config, query),
            (Scope::Local(_), ReadQuery::Chronological(query)) => query.read(&config, None),
            (Scope::Owner(owner), ReadQuery::Chronological(query)) => {
                let owner_id = super::super::oauth::job_owner(&owner.identity);
                let binding = crate::goals::Owner { id: &owner_id, workspace: &owner.workspace };
                query.read(&config, Some(&binding))
            }
            _ => Err("Incompatible goal event scope".into()),
        }?;
        Ok::<_, String>((page, watcher))
    })
    .await
    .map_err(|_| "Event read unavailable".to_owned())??;
    Ok((page, watcher.map(Arc::new)))
}

fn owner_frame(page: &Value) -> Result<Bytes, String> {
    let next = page["next_after"]
        .as_str()
        .ok_or("Event cursor unavailable")?;
    let mut frame = String::new();
    use std::fmt::Write as _;
    if page["history_gap"] == true {
        writeln!(
            frame,
            "event: history_gap\ndata: {}\n",
            json!({
                "after":page["after"], "current":next
            })
        )
        .map_err(|_| "Event encoding unavailable")?;
    }
    writeln!(
        frame,
        "id: {next}\nevent: goal_state\ndata: {}\n",
        page["snapshot"]
    )
    .map_err(|_| "Event encoding unavailable")?;
    Ok(Bytes::from(frame))
}

fn page_frame(page: &Value, chronological: bool) -> Result<Bytes, String> {
    let mut frame = String::new();
    use std::fmt::Write as _;
    if page["history_gap"] == true {
        writeln!(
            frame,
            "event: history_gap\ndata: {}\n",
            json!({"retained_from":page["retained_from"]})
        )
        .map_err(|_| "Event encoding unavailable")?;
    }
    let rows = page["events"].as_array().ok_or("Event rows unavailable")?;
    for row in rows {
        let sequence = row["sequence"]
            .as_str()
            .ok_or("Event sequence unavailable")?;
        let kind = if chronological {
            row["kind"].as_str().ok_or("Event kind unavailable")?
        } else {
            "browser_transition"
        };
        writeln!(
            frame,
            "id: {sequence}\nevent: {kind}\ndata: {row}\n"
        )
        .map_err(|_| "Event encoding unavailable")?;
    }
    // Cursor frames let Last-Event-ID advance over other goals without
    // disclosing their events. The client can reconnect between rows.
    let cursor = page["next_after"]
        .as_str()
        .ok_or("Event cursor unavailable")?;
    writeln!(
        frame,
        "id: {cursor}\nevent: cursor\ndata: {}\n",
        json!({
            "next_after":page["next_after"], "high_watermark":page["high_watermark"],
            "has_more":page["has_more"], "history_gap":page["history_gap"]
        })
    )
    .map_err(|_| "Event encoding unavailable")?;
    if frame.len() > MAX_FRAME {
        return Err("Event page exceeds stream limit".into());
    }
    Ok(Bytes::from(frame))
}

async fn send(tx: &mpsc::Sender<Bytes>, bytes: Bytes) -> bool {
    matches!(
        tokio::time::timeout(SEND_DEADLINE, tx.send(bytes)).await,
        Ok(Ok(()))
    )
}

async fn end(tx: &mpsc::Sender<Bytes>, reason: &'static str) {
    let _ = send(
        tx,
        Bytes::from(format!(
            "event: end\ndata: {}\n\n",
            json!({"reason":reason})
        )),
    )
    .await;
}

enum Wake {
    Closed,
    Shutdown,
    Read,
}

// The existing safe inotify watch is waited on only by admitted streams.
// Cancellation wakes the blocking poll immediately, and the worker holds
// the slot until it returns. No detached wait survives repeated reconnects.
struct CancelWatch(Arc<OwnedFd>);

impl Drop for CancelWatch {
    fn drop(&mut self) {
        let _ = rustix::io::write(self.0.as_ref(), &1_u64.to_ne_bytes());
    }
}

async fn wait(
    tx: &mpsc::Sender<Bytes>,
    shutdown: &mut watch::Receiver<bool>,
    auth: &mut Option<watch::Receiver<u64>>,
    watcher: Option<Arc<OwnedFd>>,
    duration: Duration,
    permit: &Arc<OwnedSemaphorePermit>,
) -> Wake {
    if *shutdown.borrow() {
        return Wake::Shutdown;
    }
    let mut closed = pin!(tx.closed());
    let mut stopping = pin!(shutdown.changed());
    let mut auth_changed = pin!(async {
        if let Some(receiver) = auth {
            let _ = receiver.changed().await;
        } else {
            std::future::pending::<()>().await;
        }
    });
    let mut deadline = pin!(tokio::time::sleep(duration));
    let (mut reader, cancel) = if let Some(watcher) = watcher
        && let Ok(fd) = eventfd(0, EventfdFlags::NONBLOCK | EventfdFlags::CLOEXEC)
    {
        let fd = Arc::new(fd);
        let cancel = CancelWatch(fd.clone());
        let permit = permit.clone();
        let reader = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let mut descriptors = [
                PollFd::new(watcher.as_ref(), PollFlags::IN),
                PollFd::new(fd.as_ref(), PollFlags::IN),
            ];
            let timeout = Timespec {
                tv_sec: duration.as_secs() as i64,
                tv_nsec: duration.subsec_nanos().into(),
            };
            let _ = poll(&mut descriptors, Some(&timeout));
        });
        (Some(reader), Some(cancel))
    } else {
        (None, None)
    };
    let wake = poll_fn(|cx| {
        if closed.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Wake::Closed);
        }
        if stopping.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Wake::Shutdown);
        }
        if auth_changed.as_mut().poll(cx).is_ready() || deadline.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Wake::Read);
        }
        if reader
            .as_mut()
            .is_some_and(|job| Pin::new(job).poll(cx).is_ready())
        {
            reader = None;
            return Poll::Ready(Wake::Read);
        }
        Poll::Pending
    })
    .await;
    drop(cancel);
    if let Some(reader) = reader {
        let _ = reader.await;
    }
    wake
}

async fn run(mut start: Start, tx: mpsc::Sender<Bytes>, mut shutdown: watch::Receiver<bool>) {
    let deadline = Instant::now() + MAX_LIFE;
    let browser = matches!(&start.query, ReadQuery::Browser(_));
    let mut heartbeat_at = Instant::now();
    let mut first = true;
    loop {
        if tx.is_closed() {
            return;
        }
        if *shutdown.borrow() {
            end(&tx, "shutdown").await;
            return;
        }
        if Instant::now() >= deadline {
            end(&tx, "lifetime").await;
            return;
        }
        if !authorized(&start.state, &start.scope).await {
            end(&tx, "revoked").await;
            return;
        }
        let previous = start.query.after();
        let next = start.page["next_after"].as_str();
        let changed = previous.as_deref() != next || start.page["history_gap"] == true;
        if changed || first && browser {
            let frame = match &start.query {
                ReadQuery::Browser(_) => page_frame(&start.page, false),
                ReadQuery::OwnerState(_) => owner_frame(&start.page),
                ReadQuery::Chronological(_) => page_frame(&start.page, true),
            };
            let Ok(bytes) = frame else {
                end(&tx, "invalid_page").await;
                return;
            };
            if !send(&tx, bytes).await {
                return;
            }
            heartbeat_at = Instant::now() + RECHECK;
        } else if browser || Instant::now() >= heartbeat_at {
            if !send(&tx, Bytes::from_static(b": heartbeat\n\n")).await {
                return;
            }
            heartbeat_at = Instant::now() + RECHECK;
        }
        first = false;
        start.query.advance(&start.page);
        if start.page["has_more"] != true {
            // A shared directory wake can include updates for another owner.
            // Only this goal's revision and the fixed heartbeat affect output.
            let interval = if browser {
                RECHECK
            } else {
                heartbeat_at.saturating_duration_since(Instant::now())
            };
            match wait(
                &tx,
                &mut shutdown,
                &mut start.auth_changes,
                start.watch.clone(),
                interval.min(deadline.saturating_duration_since(Instant::now())),
                &start.permit,
            )
            .await
            {
                Wake::Closed => return,
                Wake::Shutdown => {
                    end(&tx, "shutdown").await;
                    return;
                }
                Wake::Read => {}
            }
        }
        if !authorized(&start.state, &start.scope).await {
            end(&tx, "revoked").await;
            return;
        }
        if *shutdown.borrow() {
            end(&tx, "shutdown").await;
            return;
        }
        match read_page(
            start.state.policy.path().to_owned(),
            start.query.clone(),
            start.scope.clone(),
        )
        .await
        {
            Ok((page, watcher)) => {
                start.page = page;
                start.watch = watcher;
            }
            Err(_) => {
                end(&tx, "read_unavailable").await;
                return;
            }
        }
    }
}

pub(in crate::http) struct LiveBody {
    rx: mpsc::Receiver<Bytes>,
    _permit: Arc<OwnedSemaphorePermit>,
    _lifetime: tokio::sync::oneshot::Sender<()>,
}

impl Start {
    pub(in crate::http) fn body(
        self,
        shutdown: watch::Receiver<bool>,
        abort: watch::Sender<bool>,
    ) -> LiveBody {
        let (tx, rx) = mpsc::channel(1);
        let (lifetime, dropped) = tokio::sync::oneshot::channel();
        let permit = self.permit.clone();
        tokio::spawn(async move {
            run(self, tx, shutdown).await;
            // The channel is closed. Give the socket a bounded chance to
            // drain; a stalled peer cannot indefinitely occupy a stream slot.
            if tokio::time::timeout(Duration::from_secs(2), dropped)
                .await
                .is_err()
            {
                let _ = abort.send(true);
            }
        });
        LiveBody {
            rx,
            _permit: permit,
            _lifetime: lifetime,
        }
    }
}

impl Body for LiveBody {
    type Data = Bytes;
    type Error = Infallible;
    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        self.rx
            .poll_recv(cx)
            .map(|value| value.map(|bytes| Ok(Frame::data(bytes))))
    }
    fn is_end_stream(&self) -> bool {
        self.rx.is_closed() && self.rx.is_empty()
    }
    fn size_hint(&self) -> SizeHint {
        SizeHint::default()
    }
}
