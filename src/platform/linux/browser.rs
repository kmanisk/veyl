//! Explicit local CDP tab discovery. No automatic browser attachment,
//! credential access, navigation, arbitrary URL requests or MCP grants.
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Request, StatusCode, Uri, client::conn::http1};
use hyper_util::rt::TokioIo;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{ffi::OsString, time::Duration};

const USAGE: &str = "Usage: veyl platform --browser-tabs --port N --confirm-browser";
const RESPONSE_MAX: usize = 256 * 1024;
const TARGET_MAX: usize = 256;

#[derive(Deserialize)]
struct Target {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    url: String,
}

#[derive(Serialize)]
struct Page {
    id: String,
    origin: Option<String>,
}

fn project(raw: &[u8]) -> Result<Vec<Page>, &'static str> {
    let targets: Vec<Target> =
        serde_json::from_slice(raw).map_err(|_| "Invalid CDP target list")?;
    if targets.len() > TARGET_MAX {
        return Err("Too many browser targets");
    }
    let mut ids = std::collections::BTreeSet::new();
    let mut pages = Vec::new();
    for target in targets {
        if target.kind != "page" {
            continue;
        }
        if target.id.is_empty()
            || target.id.len() > 128
            || !target
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            || !ids.insert(target.id.clone())
        {
            return Err("Invalid or duplicate browser target identity");
        }
        let origin = target.url.parse::<Uri>().ok().and_then(|uri| {
            let scheme = uri.scheme_str()?;
            let authority = uri.authority()?;
            if !matches!(scheme, "http" | "https")
                || authority.as_str().contains('@')
                || authority.as_str().len() > 256
                || authority.host().is_empty()
            {
                return None;
            }
            Some(format!("{scheme}://{authority}"))
        });
        pages.push(Page {
            id: target.id,
            origin,
        });
    }
    Ok(pages)
}

async fn query(port: u16) -> Result<Value, &'static str> {
    let socket = tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))
        .await
        .map_err(|_| "CDP endpoint unavailable")?;
    let (mut tx, connection) = http1::handshake(TokioIo::new(socket))
        .await
        .map_err(|_| "CDP connection failed")?;
    let task = tokio::spawn(async move {
        let _ = connection.await;
    });
    let result = async {
        let request = Request::get("/json/list")
            .header("host", format!("127.0.0.1:{port}"))
            .header("connection", "close")
            .body(Full::new(Bytes::new()))
            .map_err(|_| "CDP request invalid")?;
        let response = tx.send_request(request).await.map_err(|_| "CDP request failed")?;
        // Never follow redirects or execute endpoint-supplied URLs.
        if response.status() != StatusCode::OK { return Err("CDP endpoint rejected discovery"); }
        let bytes = Limited::new(response.into_body(), RESPONSE_MAX).collect().await
            .map_err(|_| "CDP response unavailable or oversized")?.to_bytes();
        let pages = project(&bytes)?;
        Ok(json!({"authority":"local_operator_only","source":"operator_selected_cdp","pages":pages}))
    }.await;
    task.abort();
    result
}

pub(super) fn cli(args: &[OsString]) -> Result<(), String> {
    let [port_flag, port, confirm] = args else {
        return Err(USAGE.into());
    };
    if port_flag != "--port" || confirm != "--confirm-browser" {
        return Err(USAGE.into());
    }
    let port = port
        .to_str()
        .and_then(|p| p.parse::<u16>().ok())
        .filter(|p| *p != 0)
        .ok_or(USAGE)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|_| "Browser runtime unavailable")?;
    let value = runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(2), query(port))
            .await
            .map_err(|_| "CDP discovery timed out")?
    })?;
    println!("{value}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_page_identity_and_origin_are_returned() {
        let input = br#"[{"id":"A","type":"page","url":"https://example.test/private?token=secret","title":"secret","webSocketDebuggerUrl":"ws://secret"},{"id":"B","type":"worker","url":"https://example.test/secret"},{"id":"C","type":"page","url":"file:///private"},{"id":"D","type":"page","url":"https://user:password@example.test/"}]"#;
        let pages = serde_json::to_value(project(input).unwrap()).unwrap();
        assert_eq!(
            pages,
            json!([{"id":"A","origin":"https://example.test"},{"id":"C","origin":null},{"id":"D","origin":null}])
        );
        assert!(!pages.to_string().contains("secret"));
    }

    #[test]
    fn malformed_duplicate_or_excessive_targets_refused() {
        assert!(project(br#"[{"id":"x","type":"page","url":"about:blank"},{"id":"x","type":"page","url":"about:blank"}]"#).is_err());
        assert!(project(br#"[{"id":"bad/path","type":"page","url":"about:blank"}]"#).is_err());
        let rows = vec![json!({"id":"x","type":"worker","url":"about:blank"}); TARGET_MAX + 1];
        assert!(project(serde_json::to_string(&rows).unwrap().as_bytes()).is_err());
    }
}
