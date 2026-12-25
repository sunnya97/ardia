use serde_json::Value;

use super::{items, text};

#[derive(Clone, Debug, PartialEq)]
pub struct ControlApproval {
    pub key: String,
    pub name: String,
    pub signed_by: String,
    pub until_ms: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ControlApprovals {
    pub approvals: Vec<ControlApproval>,
    pub problem: Option<String>,
    pub doorbell: bool,
}

pub const ALLOWED_PROGRAMS_BASE: &str = "A program that isn't part of Ardia asks before it can control Ardia. The ones you allowed for 30 minutes or always are listed here.";

pub fn control_approvals_of(value: &Value) -> ControlApprovals {
    ControlApprovals {
        approvals: items(value, "approvals")
            .filter_map(|row| {
                let key = text(row, "key");
                (!key.is_empty()).then(|| ControlApproval {
                    key,
                    name: text(row, "name"),
                    signed_by: text(row, "signedBy"),
                    until_ms: row.get("until").and_then(Value::as_f64),
                })
            })
            .collect(),
        problem: Some(text(value, "problem")).filter(|p| !p.is_empty()),
        doorbell: value
            .get("doorbell")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    }
}

pub fn approval_line(approval: &ControlApproval, now_ms: f64) -> String {
    let tail = match approval.until_ms {
        Some(until) if until <= now_ms => "Expired".to_owned(),
        Some(until) => {
            let minutes = (((until - now_ms) / 60_000.0).ceil() as i64).max(1);
            if minutes == 1 {
                "Allowed for 1 more minute".to_owned()
            } else {
                format!("Allowed for {minutes} more minutes")
            }
        }
        None => "Always allowed".to_owned(),
    };
    format!("{} · {tail}", approval.signed_by)
}

pub fn allowed_programs_note(approvals: &ControlApprovals) -> Option<String> {
    if let Some(problem) = &approvals.problem {
        return Some(problem.clone());
    }
    if !approvals.doorbell {
        return Some(format!(
            "{ALLOWED_PROGRAMS_BASE} This test instance lets every program of yours in without asking."
        ));
    }
    if approvals.approvals.is_empty() {
        return Some(format!("{ALLOWED_PROGRAMS_BASE} You haven't allowed any."));
    }
    None
}
