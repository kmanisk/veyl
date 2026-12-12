use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::Full;
use hyper::client::conn::http1;
use hyper::{Request, Uri, header};
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_rustls::rustls::pki_types::ServerName;

pub(super) fn server(value: &str, token: bool) -> Result<Uri, &'static str> {
    let uri: Uri = value.parse().map_err(|_| "NOTIFICATIONS_INVALID_SERVER")?;
    let host = uri.host().ok_or("NOTIFICATIONS_INVALID_SERVER")?;
    if uri.authority().is_none_or(|a| a.as_str().contains('@'))
        || uri.path() != "/"
        || uri.query().is_some()
        || uri.port_u16() == Some(0)
        || !matches!(uri.scheme_str(), Some("https" | "http"))
    {
        return Err("NOTIFICATIONS_INVALID_SERVER");
    }
    if token && uri.scheme_str() == Some("http") && !loopback(host) {
        return Err("NOTIFICATIONS_TOKEN_REQUIRES_HTTPS");
    }
    Ok(uri)
}

fn loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || matches!(host, "127.0.0.1" | "[::1]")
}

pub(super) async fn post(uri: Uri, token: Option<&str>, body: String) -> bool {
    matches!(
        tokio::time::timeout(Duration::from_secs(5), send(uri, token, body)).await,
        Ok(Ok(true))
    )
}

async fn send(
    uri: Uri,
    token: Option<&str>,
    body: String,
) -> Result<bool, Box<dyn std::error::Error>> {
    let invalid = || io::Error::other("Notification destination unavailable");
    let host = uri.host().ok_or_else(invalid)?;
    let https = uri.scheme_str() == Some("https");
    let port = uri.port_u16().unwrap_or(if https { 443 } else { 80 });
    // Force localhost to actual loopback for cleartext credentials, even if
    // the host resolver has a stale or locally overridden mapping.
    let tcp = if !https && loopback(host) {
        if host == "[::1]" {
            TcpStream::connect(SocketAddr::from((Ipv6Addr::LOCALHOST, port))).await?
        } else {
            match TcpStream::connect(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).await {
                Err(_) if host.eq_ignore_ascii_case("localhost") => {
                    TcpStream::connect(SocketAddr::from((Ipv6Addr::LOCALHOST, port))).await?
                }
                result => result?,
            }
        }
    } else {
        TcpStream::connect((host.trim_matches(['[', ']']), port)).await?
    };

    let mut builder = Request::post(uri.path_and_query().ok_or_else(invalid)?.as_str())
        .header(header::HOST, uri.authority().ok_or_else(invalid)?.as_str())
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::CONNECTION, "close");
    if let Some(token) = token {
        let mut value = header::HeaderValue::from_str(&format!("Bearer {token}"))?;
        value.set_sensitive(true);
        builder = builder.header(header::AUTHORIZATION, value);
    }
    let request = builder.body(Full::new(Bytes::from(body)))?;
    if https {
        let name = ServerName::try_from(host.trim_matches(['[', ']']).to_owned())?;
        let tls = crate::upstream::system_tls(None)?
            .connect(name, tcp)
            .await?;
        request_post(tls, request).await
    } else {
        request_post(tcp, request).await
    }
}

async fn request_post(
    stream: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
    request: Request<Full<Bytes>>,
) -> Result<bool, Box<dyn std::error::Error>> {
    let (mut sender, connection) = http1::Builder::new()
        .max_headers(32)
        .max_buf_size(16_384)
        .handshake(TokioIo::new(stream))
        .await?;
    let task = tokio::spawn(connection);
    let response = sender.send_request(request).await;
    task.abort();
    Ok(response?.status().is_success())
}
