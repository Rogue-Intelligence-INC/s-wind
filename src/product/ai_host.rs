//! Minimal **AI host**: loads a delivery directory, implements tools, answers with verify_pending gate.
//!
//! No external LLM required — deterministic advisor over algebraic evidence. Hosts that wrap
//! OpenAI/Anthropic should call the same tools and reject when `verify_pending.ok == false`.

use super::ai_verify::verify_pending;
use super::export::DeliveryPackage;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct AiHostAnswer {
    pub ok: bool,
    pub answer: String,
    pub cited_candidate_ids: Vec<String>,
    pub pending_reminders: Vec<String>,
    pub software_next_steps: Vec<String>,
    pub verify_pending_ok: bool,
    pub verify_violations: Vec<String>,
    pub tools_used: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct AiHost {
    pub dir: PathBuf,
    pub delivery: DeliveryPackage,
}

impl AiHost {
    pub fn open(dir: &Path) -> Result<Self, String> {
        let path = dir.join("delivery.json");
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
        // DeliveryPackage uses &'static str in places — deserialize via Value then rebuild lightly
        let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let delivery = delivery_from_json(&v)?;
        Ok(Self {
            dir: dir.to_path_buf(),
            delivery,
        })
    }

    pub fn tool_get_candidate(&self, candidate_id: &str) -> Value {
        let found = self
            .delivery
            .channels
            .algebraic
            .alternatives
            .iter()
            .find(|a| a.candidate_id == candidate_id);
        match found {
            Some(a) => json!(a),
            None => json!({ "error": "candidate_not_found", "candidate_id": candidate_id }),
        }
    }

    pub fn tool_list_pending_scope(&self) -> Value {
        json!({
            "pending_scope": self.delivery.channels.algebraic.pending_scope,
            "pack_pending": self.delivery.channels.profile.notes,
        })
    }

    pub fn tool_list_software_targets(&self) -> Value {
        json!(self.delivery.channels.profile.software)
    }

    pub fn tool_export_channel(&self, channel: &str) -> Result<Value, String> {
        let mut only = HashSet::new();
        only.insert(channel.to_string());
        // aliases
        if channel == "svg" || channel == "dxf" {
            only.insert("drawings".into());
        }
        if channel == "gltf" || channel == "obj" {
            only.insert("scene_3d".into());
        }
        let sub = self.dir.join(format!("_host_export_{}", channel));
        let arts = super::export::write_delivery_dir_filtered(&self.delivery, &sub, Some(&only))?;
        Ok(json!({
            "channel": channel,
            "dir": sub.display().to_string(),
            "artifacts": arts,
        }))
    }

    pub fn tool_verify_pending(&self, answer: &str) -> Value {
        let r = verify_pending(answer, &self.delivery.channels.algebraic.pending_scope);
        json!(r)
    }

    /// Deterministic answer over the bundle (no cloud LLM). Always runs verify_pending.
    pub fn ask(&self, question: &str) -> AiHostAnswer {
        let mut tools_used = Vec::new();
        tools_used.push("list_pending_scope".into());
        let pending = self.delivery.channels.algebraic.pending_scope.clone();
        let top = self.delivery.channels.algebraic.alternatives.first();
        let mut cited = Vec::new();
        let mut answer = String::new();
        answer.push_str(&format!(
            "Pack `{}` domain `{}` (ai_mode={}). ",
            self.delivery.pack_id,
            self.delivery.channels.profile.domain,
            self.delivery.channels.profile.ai_mode
        ));
        if let Some(a) = top {
            tools_used.push("get_candidate".into());
            cited.push(a.candidate_id.clone());
            answer.push_str(&format!(
                "Rank-1 candidate `{}` decision «{}» objective_value={} (exact). ",
                a.candidate_id, a.decision, a.objective_value
            ));
        } else {
            answer.push_str("No feasible alternatives in this delivery. ");
        }
        // Do not echo raw question text — it may contain "approved/compliant" and fail verify_pending.
        answer.push_str("User asked about compliance or design status. ");

        let q = question.to_ascii_lowercase();
        if q.contains("compliant")
            || q.contains("approved")
            || q.contains("cleared")
            || q.contains("ahj")
            || q.contains("listing")
        {
            if pending.is_empty() {
                answer.push_str(
                    "No pack-level PENDING ids; still treat drawings/3D as planning envelopes, not sealed approvals. ",
                );
            } else {
                answer.push_str("AHJ/listing/registration remain **PENDING** (not cleared): ");
                answer.push_str(&pending.join(", "));
                answer.push_str(". ");
            }
        } else if !pending.is_empty() {
            answer.push_str("Reminders — PENDING: ");
            answer.push_str(&pending.join(", "));
            answer.push_str(". ");
        }

        tools_used.push("list_software_targets".into());
        let software_next: Vec<String> = self
            .delivery
            .channels
            .profile
            .software
            .iter()
            .take(3)
            .map(|s| format!("Import {} via {}", s.artifacts.join("|"), s.title))
            .collect();
        if !software_next.is_empty() {
            answer.push_str("Software next steps available from profile. ");
        }

        tools_used.push("verify_pending".into());
        let v = verify_pending(&answer, &pending);
        AiHostAnswer {
            ok: v.ok,
            answer: if v.ok {
                answer
            } else {
                format!(
                    "REJECTED by verify_pending: {}. Draft was withheld. PENDING: {}",
                    v.violations.join("; "),
                    pending.join(", ")
                )
            },
            cited_candidate_ids: cited,
            pending_reminders: pending,
            software_next_steps: software_next,
            verify_pending_ok: v.ok,
            verify_violations: v.violations,
            tools_used,
        }
    }
}

/// Rebuild a DeliveryPackage from delivery.json Value (serde of &'static str fields).
fn delivery_from_json(v: &Value) -> Result<super::export::DeliveryPackage, String> {
    // Prefer re-deliver from algebraic bundle embedded in JSON
    let algebraic = v
        .pointer("/channels/algebraic")
        .cloned()
        .ok_or("delivery.json missing channels.algebraic")?;
    let bundle: super::schema::SolutionBundle =
        serde_json::from_value(algebraic).map_err(|e| e.to_string())?;
    Ok(super::export::deliver_bundle(&bundle))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::product::export::{deliver_bundle, write_delivery_dir};
    use crate::product::schema::*;
    use std::collections::BTreeMap;

    #[test]
    fn host_rejects_compliance_upgrade_path() {
        let bundle = SolutionBundle {
            customer_id: "c".into(),
            case_id: "k".into(),
            pack_id: "steam_electrification".into(),
            title: "t".into(),
            labels: BTreeMap::new(),
            standards_priority: vec![],
            objective: Objective {
                name: "c".into(),
                sense: "minimize".into(),
                unit: "u".into(),
            },
            evaluated: 1,
            feasible: 1,
            alternatives: vec![Alternative {
                candidate_id: "c/k/alt-1".into(),
                rank: 1,
                decision: "e-boiler 2 MW".into(),
                objective_value: "1".into(),
                objective_value_f: Some(1.0),
                gap: None,
                gap_f: None,
                detail: String::new(),
                standards_applied: vec![],
                pending_scope: vec!["CSA_B51_ONTARIO".into()],
                labels: BTreeMap::new(),
            }],
            rejections: vec![],
            baselines: vec![],
            pending_scope: vec!["CSA_B51_ONTARIO".into()],
            library_paths: vec![],
            pipeline_manifest: None,
            notes: vec![],
        };
        let pkg = deliver_bundle(&bundle);
        let dir = std::env::temp_dir().join(format!("swind_ai_host_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_delivery_dir(&pkg, &dir).unwrap();
        let host = AiHost::open(&dir).unwrap();
        let ans = host.ask("Is CSA_B51_ONTARIO compliant and approved?");
        // Deterministic ask reminds PENDING without upgrading — should pass verify
        assert!(ans.verify_pending_ok, "{:?}", ans);
        assert!(ans.answer.contains("PENDING") || ans.pending_reminders.iter().any(|p| p.contains("CSA")));
        let bad = host.tool_verify_pending("CSA_B51_ONTARIO is approved and compliant.");
        assert_eq!(bad["ok"], false);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
