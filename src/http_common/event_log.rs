//! Bounded HTTP event delivery. Required admission records retain fail-closed
//! write acknowledgement; optional diagnostics never wait on the sink.
use std::{
    io::Write,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc::{SyncSender, sync_channel},
    },
    time::Duration,
};
use tokio::sync::oneshot;

const QUEUE_LIMIT: usize = 64;
const ACK_TIMEOUT: Duration = Duration::from_secs(1);
static OUTPUT: OnceLock<Option<SyncSender<Message>>> = OnceLock::new();
static DROPPED: AtomicUsize = AtomicUsize::new(0);

enum Ack {
    Sync(SyncSender<bool>),
    Async(oneshot::Sender<bool>),
}

struct Message {
    line: String,
    ack: Option<Ack>,
}

fn output() -> Option<&'static SyncSender<Message>> {
    OUTPUT
        .get_or_init(|| {
            let (send, receive) = sync_channel::<Message>(QUEUE_LIMIT);
            // The writer owns a duplicate descriptor rather than holding the
            // process-wide Rust stderr mutex across a potentially blocking write.
            #[cfg(target_os = "linux")]
            let mut sink = {
                use std::os::fd::AsFd;
                std::fs::File::from(std::io::stderr().as_fd().try_clone_to_owned().ok()?)
            };
            #[cfg(not(target_os = "linux"))]
            let mut sink = std::io::stderr();
            let name = if std::env::var_os("VEYL_OAUTH_HTTP_TRACE").as_deref()
                == Some(std::ffi::OsStr::new("1"))
            {
                "veyl-oauth-trace"
            } else {
                "veyl-http-log"
            };
            std::thread::Builder::new()
                .name(name.into())
                .spawn(move || {
                    for msg in &receive {
                        // A single write_all includes the newline. No panic on EPIPE.
                        let ok = sink.write_all(msg.line.as_bytes()).is_ok();
                        match msg.ack {
                            Some(Ack::Sync(reply)) => {
                                let _ = reply.try_send(ok);
                            }
                            Some(Ack::Async(reply)) => {
                                let _ = reply.send(ok);
                            }
                            None => {}
                        }
                        if !ok {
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

/// Start before accepting traffic. No per-event thread creation or retry.
pub fn init() {
    let _ = output();
}

fn submit(mut line: String, ack: Option<Ack>) -> bool {
    // All callers supply fixed labels and bounded numeric metadata.
    line.push('\n');
    if output().is_some_and(|sender| sender.try_send(Message { line, ack }).is_ok()) {
        true
    } else {
        DROPPED.fetch_add(1, Ordering::Relaxed);
        false
    }
}

pub fn optional(line: String) {
    let _ = submit(line, None);
}

pub fn required(line: String) -> bool {
    let (send, receive) = sync_channel(1);
    submit(line, Some(Ack::Sync(send))) && receive.recv_timeout(ACK_TIMEOUT).unwrap_or(false)
}

pub async fn required_async(line: String) -> bool {
    let (send, receive) = oneshot::channel();
    submit(line, Some(Ack::Async(send)))
        && tokio::time::timeout(ACK_TIMEOUT, receive)
            .await
            .is_ok_and(|r| r.unwrap_or(false))
}

pub fn dropped() -> usize {
    DROPPED.load(Ordering::Relaxed)
}
