//! Bounded native read batching. No interpreter, nested batch, mutation or
//! upstream call is admitted. Children use the original authenticated dispatcher.
use crate::tools::registry::{Tool, tool_text};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const MAX_CALLS: usize = 8;
const MAX_INPUT: usize = 32_768;
const MAX_OUTPUT: usize = 131_072;
const BUDGET: Duration = Duration::from_secs(3);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    calls: Vec<Call>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Call {
    name: String,
    arguments: serde_json::Map<String, Value>,
}

fn permitted(name: &str) -> bool {
    matches!(
        Tool::parse(name),
        Some(
            Tool::ReadFile
                | Tool::FileInfo
                | Tool::ListDirectory
                | Tool::GoalGet
                | Tool::GoalNext
                | Tool::GoalList
                | Tool::JobStatus
                | Tool::JobLogs
                | Tool::ListJobs
                | Tool::SkillsList
                | Tool::SkillsRead
        )
    )
}

pub(super) fn execute(
    args: Option<&Value>,
    mut dispatch: impl FnMut(&str, &Value) -> Option<Value>,
) -> Value {
    let Some(args) = args else {
        return tool_text(true, "Expected batch arguments");
    };
    if args.to_string().len() > MAX_INPUT {
        return tool_text(true, "Batch input exceeds 32 KiB");
    }
    let Ok(batch) = serde_json::from_value::<Batch>(args.clone()) else {
        return tool_text(true, "Invalid batch arguments");
    };
    if !(1..=MAX_CALLS).contains(&batch.calls.len())
        || batch.calls.iter().any(|c| !permitted(&c.name))
    {
        return tool_text(
            true,
            "Batch requires 1..=8 supported native read-only calls",
        );
    }
    let start = Instant::now();
    let total = batch.calls.len();
    let mut rows = Vec::with_capacity(total);
    let mut bytes = 256;
    let mut stop = "complete";
    for call in batch.calls {
        if start.elapsed() >= BUDGET {
            stop = "time_budget";
            break;
        }
        let result = dispatch(&call.name, &Value::Object(call.arguments))
            .unwrap_or_else(|| tool_text(true, "Read unavailable"));
        let failed = result["isError"] != false;
        let row = json!({"name":call.name,"result":result});
        let size = row.to_string().len() + 1;
        if bytes + size > MAX_OUTPUT {
            stop = "output_budget";
            break;
        }
        bytes += size;
        rows.push(row);
        if failed {
            stop = "child_error";
            break;
        }
    }
    tool_text(
        stop != "complete",
        &json!({
            "results":rows, "requested":total, "returned":rows.len(), "stop_reason":stop
        })
        .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn call(name: &str) -> Value {
        json!({"name":name,"arguments":{}})
    }

    #[test]
    fn invalid_child_rejects_whole_batch_before_execution() {
        for invalid in [
            "batch_read",
            "task_run",
            "write_file",
            "upstreams_call",
            "unknown",
        ] {
            let args = json!({"calls":[call("read_file"),call(invalid)]});
            let value = execute(Some(&args), |_, _| panic!("invalid batch dispatched"));
            assert_eq!(value["isError"], true);
        }
    }

    #[test]
    fn stops_on_child_error_and_bounds_output() {
        let args = json!({"calls":[call("read_file"),call("file_info")]});
        let mut count = 0;
        let value = execute(Some(&args), |_, _| {
            count += 1;
            Some(tool_text(true, "denied"))
        });
        assert_eq!(value["isError"], true);
        assert_eq!(count, 1);
        let value = execute(Some(&args), |_, _| {
            Some(tool_text(false, &"x".repeat(MAX_OUTPUT)))
        });
        assert_eq!(value["isError"], true);
        let result: Value =
            serde_json::from_str(value["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(result["stop_reason"], "output_budget");
        assert_eq!(result["returned"], 0);
    }
}
