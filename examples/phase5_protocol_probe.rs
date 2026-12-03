//! On-demand Phase 5 diagnostic; no runtime instrumentation or dependencies.
use mcp_gateway::core::{
    protocol::{MCP_VERSION, Session},
    tools::Tool,
};
use serde_json::{Value, json};
use std::{hint::black_box, time::Instant};

fn ready() -> Session {
    let mut s = Session::new("fixture", "1");
    let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "protocolVersion":MCP_VERSION,"capabilities":{},"clientInfo":{"name":"fixture","version":"1"}
    }});
    assert!(s.dispatch(init, Vec::new, |_, _| None).unwrap()["result"].is_object());
    assert!(
        s.dispatch(
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            Vec::new,
            |_, _| None
        )
        .is_none()
    );
    s
}

fn main() {
    let schemas: Vec<_> = Tool::ALL.into_iter().map(Tool::schema).collect();
    assert_eq!(schemas.len(), 99);
    let listing = json!({"jsonrpc":"2.0","id":"listing","method":"tools/list"});
    let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"fixture"}});
    let payload = json!({"content":[{"type":"text","text":"x".repeat(65536)}],"isError":false});
    let expected_listing = json!({"jsonrpc":"2.0","id":"listing","result":{"tools":schemas}});
    let expected_call = json!({"jsonrpc":"2.0","id":2,"result":payload});
    let mut s = ready();
    let list = schemas.clone();
    let ptr = list.as_ptr();
    let result = s.dispatch(listing.clone(), || list, |_, _| None).unwrap();
    assert_eq!(result, expected_listing);
    let list_moves = result["result"]["tools"].as_array().unwrap().as_ptr() == ptr;
    let body = payload.clone();
    let ptr = body["content"][0]["text"].as_str().unwrap().as_ptr();
    let result = s
        .dispatch(call.clone(), Vec::new, |_, _| Some(body))
        .unwrap();
    assert_eq!(result, expected_call);
    let body_moves = result["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .as_ptr()
        == ptr;
    // Compare exactly the dispatcher with prebuilt owned input; setup and drop
    // are outside the measured interval. Values are checked after timing.
    for kind in ["listing", "64k_response"] {
        let mut elapsed = Vec::with_capacity(1000);
        for _ in 0..1000 {
            let mut s = ready();
            let input = if kind == "listing" {
                listing.clone()
            } else {
                call.clone()
            };
            let tools = if kind == "listing" {
                schemas.clone()
            } else {
                Vec::new()
            };
            let body = if kind == "listing" {
                Value::Null
            } else {
                payload.clone()
            };
            let start = Instant::now();
            let response =
                black_box(s.dispatch(black_box(input), || tools, |_, _| Some(body))).unwrap();
            let ns = start.elapsed().as_nanos();
            assert_eq!(
                &response,
                if kind == "listing" {
                    &expected_listing
                } else {
                    &expected_call
                }
            );
            elapsed.push(ns);
        }
        elapsed.sort_unstable();
        println!(
            "{}",
            json!({"kind":kind,"n":elapsed.len(),"median_ns":elapsed[500],"p95_ns":elapsed[950],"raw_ns":elapsed})
        );
    }
    println!(
        "{}",
        json!({"list_storage_preserved":list_moves,"body_storage_preserved":body_moves})
    );
}
