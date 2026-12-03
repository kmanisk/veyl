#![forbid(unsafe_code)]
//! On-demand schema diagnostic; checks exact values and independent ownership.
use mcp_gateway::core::tools::Tool;
use serde_json::{Value, json};
use std::{hint::black_box, time::Instant};

fn main() {
    let reference: Vec<_> = Tool::ALL.into_iter().map(Tool::schema).collect();
    assert_eq!(reference.len(), 99);
    if std::env::args().nth(1).as_deref() == Some("dump") {
        println!("{}", serde_json::to_string_pretty(&reference).unwrap());
        return;
    }
    let mut ns = Vec::with_capacity(1000);
    for _ in 0..1000 {
        let start = Instant::now();
        let actual: Vec<Value> = black_box(Tool::ALL).into_iter().map(Tool::schema).collect();
        ns.push(start.elapsed().as_nanos());
        assert_eq!(actual, reference);
    }
    ns.sort_unstable();
    println!(
        "{}",
        json!({"n":ns.len(),"median_ns":ns[500],"p95_ns":ns[950],"raw_ns":ns})
    );
}
