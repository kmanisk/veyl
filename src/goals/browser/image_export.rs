//! A short-lived native messaging rendezvous keyed to the exact signed chat.
//! Only bounded bytes and a one-shot nonce cross the socket.
use super::*;
use crate::{goals::Owner, tools::image_export::MAX_ORIGINAL_BYTES, upstream::Cancellation};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    io,
    os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixListener, UnixStream},
    },
    time::{Duration, Instant},
};

pub(super) const MAX_FRAME: usize = MAX_ORIGINAL_BYTES.div_ceil(3) * 4 + 1024;
const MAX_WAIT: Duration = Duration::from_secs(9);
const IO_TIMEOUT: Duration = Duration::from_millis(500);
const UNAVAILABLE: &str = "Generated image unavailable in the signed provider chat";

fn connect_address(config: &Path, conversation: &[u8; 32]) -> io::Result<SocketAddr> {
    let mut digest = Sha256::new();
    digest.update(config.as_os_str().as_encoded_bytes());
    digest.update(conversation);
    SocketAddr::from_abstract_name(format!("veyl-image-{:x}", digest.finalize()))
}

fn same_user(socket: &UnixStream) -> bool {
    rustix::net::sockopt::socket_peercred(socket)
        .is_ok_and(|cred| cred.uid == rustix::process::geteuid())
}

pub(crate) fn request(
    config: &Path,
    owner: &Owner<'_>,
    (conversation, policy_digest): (&[u8; 32], &[u8; 32]),
    nth: u8,
    expires: u64,
    cancellation: Option<&Cancellation>,
) -> Result<Vec<u8>, &'static str> {
    let goal_id = {
        let store = super::super::runner::open_goal_store(config).map_err(|_| UNAVAILABLE)?;
        let id = signed_conversation_goal(&store, conversation, policy_digest)
            .map_err(|_| UNAVAILABLE)?
            .ok_or(UNAVAILABLE)?;
        let registry = load(&store).map_err(|_| UNAVAILABLE)?;
        super::super::get(&registry, &id, Some(owner)).map_err(|_| UNAVAILABLE)?;
        id
    };
    let address = connect_address(config, conversation).map_err(|_| UNAVAILABLE)?;
    let listener = UnixListener::bind_addr(&address).map_err(|_| UNAVAILABLE)?;
    listener.set_nonblocking(true).map_err(|_| UNAVAILABLE)?;
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).map_err(|_| UNAVAILABLE)?;
    let mut delivered = false;
    let deadline = Instant::now() + MAX_WAIT;
    while Instant::now() < deadline
        && crate::http::unix_seconds() < expires
        && cancellation.is_none_or(|token| token.check().is_ok())
    {
        let mut socket = match listener.accept() {
            Ok((socket, _)) => socket,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(35));
                continue;
            }
            Err(_) => return Err(UNAVAILABLE),
        };
        if !same_user(&socket)
            || socket.set_read_timeout(Some(IO_TIMEOUT)).is_err()
            || socket.set_write_timeout(Some(IO_TIMEOUT)).is_err()
        {
            continue;
        }
        let mut action = [0];
        if socket.read_exact(&mut action).is_err() {
            continue;
        }
        match action[0] {
            0 if !delivered => {
                let mut response = [nth; 17];
                response[..16].copy_from_slice(&nonce);
                delivered = socket.write_all(&response).is_ok();
            }
            1 if delivered => {
                let mut receipt = [0; 16];
                if socket.read_exact(&mut receipt).is_err() || receipt != nonce {
                    continue;
                }
                let mut bytes = Vec::new();
                socket
                    .take(MAX_ORIGINAL_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|_| UNAVAILABLE)?;
                if !bytes.is_empty()
                    && bytes.len() <= MAX_ORIGINAL_BYTES
                    && Instant::now() < deadline
                    && crate::http::unix_seconds() < expires
                    && cancellation.is_none_or(|token| token.check().is_ok())
                {
                    // Recheck enrollment and owner after a concurrent operator stop or move.
                    let store =
                        super::super::runner::open_goal_store(config).map_err(|_| UNAVAILABLE)?;
                    let enrolled = signed_conversation_goal(&store, conversation, policy_digest)
                        .map_err(|_| UNAVAILABLE)?;
                    if enrolled.as_deref() != Some(&goal_id) {
                        return Err(UNAVAILABLE);
                    }
                    let registry = load(&store).map_err(|_| UNAVAILABLE)?;
                    super::super::get(&registry, &goal_id, Some(owner)).map_err(|_| UNAVAILABLE)?;
                    return Ok(bytes);
                }
                return Err(UNAVAILABLE);
            }
            _ => (),
        }
    }
    Err(UNAVAILABLE)
}

pub(super) fn native(
    config: &Path,
    conversation: &str,
    reply: Option<(&str, Option<&str>)>,
) -> Result<Value, String> {
    if !message_id(conversation) {
        return Err(UNAVAILABLE.into());
    }
    let address = connect_address(config, &Sha256::digest(conversation.as_bytes()).into())
        .map_err(|_| UNAVAILABLE)?;
    let Ok(mut socket) = UnixStream::connect_addr(&address) else {
        return Ok(json!({"ok":false, "status":"image_export_idle"}));
    };
    if !same_user(&socket) {
        return Err(UNAVAILABLE.into());
    }
    socket
        .set_read_timeout(Some(IO_TIMEOUT))
        .map_err(|_| UNAVAILABLE)?;
    socket
        .set_write_timeout(Some(IO_TIMEOUT))
        .map_err(|_| UNAVAILABLE)?;
    if let Some((id, data)) = reply {
        if !is_id(id) {
            return Err(UNAVAILABLE.into());
        }
        let mut receipt = [0; 17];
        receipt[0] = 1;
        for (i, byte) in receipt[1..].iter_mut().enumerate() {
            *byte = u8::from_str_radix(&id[i * 2..i * 2 + 2], 16).map_err(|_| UNAVAILABLE)?;
        }
        let bytes = match data {
            Some(data) if data.len() <= MAX_ORIGINAL_BYTES.div_ceil(3) * 4 => {
                STANDARD.decode(data).map_err(|_| UNAVAILABLE)?
            }
            Some(_) => return Err(UNAVAILABLE.into()),
            None => Vec::new(),
        };
        if bytes.len() > MAX_ORIGINAL_BYTES {
            return Err(UNAVAILABLE.into());
        }
        socket
            .write_all(&receipt)
            .and_then(|()| socket.write_all(&bytes))
            .map_err(|_| UNAVAILABLE)?;
        return Ok(json!({"ok":true, "status":"image_export_replied"}));
    }
    socket.write_all(&[0]).map_err(|_| UNAVAILABLE)?;
    let mut response = [0; 17];
    if socket.read_exact(&mut response).is_err() {
        return Ok(json!({"ok":false, "status":"image_export_idle"}));
    }
    let mut nonce = [0; 16];
    nonce.copy_from_slice(&response[..16]);
    let id = format!("{:032x}", u128::from_be_bytes(nonce));
    Ok(json!({"ok":true, "status":"image_export_requested", "id":id, "nth":response[16]}))
}
