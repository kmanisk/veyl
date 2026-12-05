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

pub(super) fn describe(status: &str, mapping: &str, native_sudo: bool) -> Value {
    let helper = crate::jobs::host::helper_status_for(mapping);
    json!({
        "gateway_no_new_privileges": no_new_privileges(status),
        "gateway_uid_map": uid_ranges(mapping),
        "supervised_job_no_new_privileges": !native_sudo,
        "standard_job_no_new_privileges": true,
        "native_sudo_configured": native_sudo,
        "host_approval_helper_installed": helper.installed(),
        "host_approval_helper_trust": helper.trust(),
        "host_approval_helper_status": helper.label(),
        "host_root_execution_requires_local_approval": !native_sudo,
        "privilege_contract": if native_sudo {
            "Locally enrolled native YOLO jobs use the host user manager and OS sudo policy, without Veyl per-job approval. OS authentication may still be required. Standard remains isolated."
        } else {
            "Native YOLO commands run as the gateway user. Privileged host jobs require the system-owned helper, local OS authentication and per-command approval."
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_restricted_gateway_without_claiming_root() {
        let v = describe("Name:\tveyl\nNoNewPrivs:\t1\n", "1000 1000 1\n", false);
        assert_eq!(v["gateway_no_new_privileges"], true);
        assert_eq!(v["gateway_uid_map"], json!([[1000, 1000, 1]]));
        assert_eq!(v["supervised_job_no_new_privileges"], true);
        assert_ne!(v["host_approval_helper_trust"], "verified_path");
    }

    #[test]
    fn native_gateway_does_not_imply_elevated_jobs() {
        let v = describe("NoNewPrivs: 0\n", "0 0 4294967295\n", false);
        assert_eq!(v["gateway_no_new_privileges"], false);
        assert_eq!(v["supervised_job_no_new_privileges"], true);
        assert_eq!(v["host_root_execution_requires_local_approval"], true);
    }

    #[test]
    fn enrolled_native_sudo_does_not_change_standard_isolation() {
        let v = describe("NoNewPrivs: 1", "1000 1000 1", true);
        assert_eq!(v["gateway_no_new_privileges"], true);
        assert_eq!(v["standard_job_no_new_privileges"], true);
        assert_eq!(v["native_sudo_configured"], true);
        assert_eq!(v["host_root_execution_requires_local_approval"], false);
    }

    #[test]
    fn missing_and_malformed_observations_are_unknown() {
        for map in ["", "0 0 0", "0 0 -1", "0 0 1 extra", "bad"] {
            assert_eq!(
                describe("NoNewPrivs: 2", map, false)["gateway_uid_map"],
                Value::Null
            );
        }
        assert_eq!(describe("", "", false)["gateway_no_new_privileges"], Value::Null);
    }
}
