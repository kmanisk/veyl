//! Report actual gateway and supervised-job privilege boundaries.
//! These observations are diagnostic, never an authorization decision.

use serde_json::{Value, json};

fn no_new_privileges(status: &str) -> Option<bool> {
    match status
        .lines()
        .find_map(|line| line.strip_prefix("NoNewPrivs:"))?
        .trim()
    {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

fn uid_ranges(mapping: &str) -> Option<Vec<[u64; 3]>> {
    let mut ranges = Vec::new();
    for line in mapping.lines() {
        let mut fields = line.split_ascii_whitespace();
        let inside = fields.next()?.parse().ok()?;
        let outside = fields.next()?.parse().ok()?;
        let count = fields.next()?.parse().ok()?;
        if fields.next().is_some() || count == 0 || ranges.len() >= 340 {
            return None;
        }
        ranges.push([inside, outside, count]);
    }
    if ranges.is_empty() {
        return None;
    }
    Some(ranges)
}

pub(super) fn describe(status: &str, mapping: &str) -> Value {
    let helper = crate::jobs::host::helper_status_for(mapping);
    json!({
        "gateway_no_new_privileges": no_new_privileges(status),
        "gateway_uid_map": uid_ranges(mapping),
        "supervised_job_no_new_privileges": true,
        "host_approval_helper_installed": helper.installed(),
        "host_approval_helper_trust": helper.trust(),
        "host_approval_helper_status": helper.label(),
        "host_root_execution_requires_local_approval": true,
        "privilege_contract": "Native YOLO commands run as the gateway user. Privileged host jobs require the system-owned helper, local OS authentication and per-command approval."
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_restricted_gateway_without_claiming_root() {
        let v = describe("Name:\tveyl\nNoNewPrivs:\t1\n", "1000 1000 1\n");
        assert_eq!(v["gateway_no_new_privileges"], true);
        assert_eq!(v["gateway_uid_map"], json!([[1000, 1000, 1]]));
        assert_eq!(v["supervised_job_no_new_privileges"], true);
        assert_ne!(v["host_approval_helper_trust"], "verified_path");
    }

    #[test]
    fn native_gateway_does_not_imply_elevated_jobs() {
        let v = describe("NoNewPrivs: 0\n", "0 0 4294967295\n");
        assert_eq!(v["gateway_no_new_privileges"], false);
        assert_eq!(v["supervised_job_no_new_privileges"], true);
        assert_eq!(v["host_root_execution_requires_local_approval"], true);
    }

    #[test]
    fn missing_and_malformed_observations_are_unknown() {
        for map in ["", "0 0 0", "0 0 -1", "0 0 1 extra", "bad"] {
            assert_eq!(
                describe("NoNewPrivs: 2", map)["gateway_uid_map"],
                Value::Null
            );
        }
        assert_eq!(describe("", "")["gateway_no_new_privileges"], Value::Null);
    }
}
