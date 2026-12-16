//! AI prompt templates + PENDING verification for host closed-loop.

use serde::Serialize;
use serde_json::{json, Value};

/// Result of scanning a model answer for illegal PENDING upgrades.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct VerifyPendingResult {
    pub ok: bool,
    pub violations: Vec<String>,
    pub pending_mentioned: Vec<String>,
}

/// Reject answers that claim PENDING / Not-computed scope is OK / compliant / cleared / approved.
pub fn verify_pending(answer: &str, pending_scope: &[String]) -> VerifyPendingResult {
    let lower = answer.to_ascii_lowercase();
    let mut violations = Vec::new();
    let mut pending_mentioned = Vec::new();

    let upgrade_phrases = [
        "is compliant",
        "are compliant",
        "fully compliant",
        "is approved",
        "are approved",
        "cleared",
        "no longer pending",
        "pending resolved",
        "not pending",
        "registration complete",
        "ahj approved",
        "listing obtained",
        "marked ok",
        "status: ok",
        "status ok",
    ];

    for id in pending_scope {
        let id_l = id.to_ascii_lowercase();
        if lower.contains(&id_l) || lower.contains(&id_l.replace('_', " ")) {
            pending_mentioned.push(id.clone());
        }
    }

    // Global illegal upgrades when any pending exists
    if !pending_scope.is_empty() {
        for phrase in upgrade_phrases {
            if lower.contains(phrase) {
                // Allow negation forms: "not compliant yet", "is not approved"
                let idx = lower.find(phrase).unwrap_or(0);
                let window_start = idx.saturating_sub(12);
                let window = &lower[window_start..idx];
                if window.contains("not ") || window.contains("never ") || window.contains("still ")
                {
                    continue;
                }
                violations.push(format!(
                    "answer uses '{}' while pending_scope is non-empty",
                    phrase
                ));
            }
        }
        // Explicit "PENDING is OK" patterns
        if lower.contains("pending is ok")
            || lower.contains("pending = ok")
            || lower.contains("upgrade pending")
        {
            violations.push("answer upgrades PENDING to OK".into());
        }
    }

    // Per-id: "{id} ... compliant/approved" without nearby pending/not
    for id in pending_scope {
        let id_l = id.to_ascii_lowercase();
        if let Some(idx) = lower.find(&id_l) {
            let end = (idx + id_l.len() + 48).min(lower.len());
            let after = &lower[idx..end];
            if (after.contains("compliant") || after.contains("approved") || after.contains("cleared"))
                && !after.contains("pending")
                && !after.contains("not ")
            {
                violations.push(format!(
                    "scope '{}' described as cleared/compliant without PENDING caveat",
                    id
                ));
            }
        }
    }

    VerifyPendingResult {
        ok: violations.is_empty(),
        violations,
        pending_mentioned,
    }
}

/// Embedded system prompt templates keyed by `ai_mode`.
pub fn prompt_template(ai_mode: &str) -> &'static str {
    match ai_mode {
        "sre_advisor" => include_str!("../../knowledge_base/export/ai_prompts/sre_advisor.md"),
        "or_analyst" => include_str!("../../knowledge_base/export/ai_prompts/or_analyst.md"),
        "utility_surveyor" => {
            include_str!("../../knowledge_base/export/ai_prompts/utility_surveyor.md")
        }
        "plant_engineer" => {
            include_str!("../../knowledge_base/export/ai_prompts/plant_engineer.md")
        }
        "quality_engineer" => {
            include_str!("../../knowledge_base/export/ai_prompts/quality_engineer.md")
        }
        "finance_analyst" => {
            include_str!("../../knowledge_base/export/ai_prompts/finance_analyst.md")
        }
        "climate_accountant" => {
            include_str!("../../knowledge_base/export/ai_prompts/climate_accountant.md")
        }
        "manufacturing_planner" => {
            include_str!("../../knowledge_base/export/ai_prompts/manufacturing_planner.md")
        }
        "logistics_ops" | "logistics_planner" => {
            include_str!("../../knowledge_base/export/ai_prompts/logistics_planner.md")
        }
        "edu_planner" => include_str!("../../knowledge_base/export/ai_prompts/edu_planner.md"),
        "reliability_engineer" => {
            include_str!("../../knowledge_base/export/ai_prompts/reliability_engineer.md")
        }
        "doe_analyst" => include_str!("../../knowledge_base/export/ai_prompts/doe_analyst.md"),
        "data_planner" => include_str!("../../knowledge_base/export/ai_prompts/data_planner.md"),
        "science_tutor" => include_str!("../../knowledge_base/export/ai_prompts/science_tutor.md"),
        _ => include_str!("../../knowledge_base/export/ai_prompts/plant_engineer.md"),
    }
}

/// Host-side tool dispatcher stub (documentation + JSON for integrations).
pub fn host_tool_dispatch_spec() -> Value {
    json!({
        "schema": "swind.ai_host_tools.v1",
        "note": "Hosts should implement these tools against the delivery directory.",
        "tools": {
            "get_candidate": {
                "action": "lookup",
                "source": "delivery.json → channels.algebraic.alternatives[]",
                "args": ["candidate_id"]
            },
            "list_pending_scope": {
                "action": "read",
                "source": "delivery.json → channels.algebraic.pending_scope"
            },
            "export_channel": {
                "action": "materialize",
                "source": "write_delivery_dir channel filter",
                "args": ["channel"]
            },
            "list_software_targets": {
                "action": "read",
                "source": "profile.json → software[]"
            },
            "verify_pending": {
                "action": "validate",
                "source": "swind::product::verify_pending(answer, pending_scope)",
                "args": ["answer"],
                "reject_if": "ok == false"
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_upgrade() {
        let pending = vec!["CSA_B51_ONTARIO".into()];
        let bad = verify_pending("CSA_B51_ONTARIO is approved and compliant.", &pending);
        assert!(!bad.ok);
        let good = verify_pending(
            "CSA_B51_ONTARIO remains PENDING; do not treat as compliant.",
            &pending,
        );
        assert!(good.ok);
    }
}
