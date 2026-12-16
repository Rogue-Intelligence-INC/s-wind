//! Product shell around industry **computation** (not the knowledge plug-in itself).
//!
//! Computation truth lives in external libraries (`knowledge_base/`, `crate::industry::Library`)
//! + optimiser drivers. This module only:
//! 1. Tags requests (`customer_id` / labels) and routes which library-backed pack to run
//! 2. Assembles however many evidence `rank` rows were computed (`alternatives: 0` = all)
//! 3. Adapts / **exports** the algebraic [`SolutionBundle`] into multi-channel delivery
//!    (markdown, Excel CSV, 3D scene, AI context) via [`export::deliver`]
//!
//! Plug-in contract: `knowledge_base/README.md`. Export contract: [`export`].

pub mod adapters;
pub mod ai_host;
pub mod ai_verify;
pub mod batch;
pub mod catalog;
pub mod contracts;
pub mod evidence_io;
pub mod export;
pub mod golden;
pub mod hashutil;
pub mod ingest;
pub mod integrations;
pub mod layout;
pub mod llm_adapter;
pub mod profiles;
pub mod provenance;
pub mod router;
pub mod scale;
pub mod schema;

pub use adapters::{adapt, AdaptedOutput};
pub use ai_host::{AiHost, AiHostAnswer};
pub use ai_verify::{prompt_template, verify_pending, VerifyPendingResult};
pub use batch::{is_sensitive_industry, run_batch, BatchReport};
pub use catalog::{all_standard_ids, builtin_packs, pack_by_id, IndustryPack};
pub use contracts::{contract_from_bundle, ContractPack, CONTRACT_SCHEMA};
pub use evidence_io::{capture_from_example, evidence_from_stdout, write_evidence_file};
pub use export::{
    deliver, deliver_bundle, write_delivery_dir, write_delivery_dir_filtered, DeliveryPackage,
    DELIVERY_SCHEMA,
};
pub use golden::{run_golden_suite, run_golden_suite_opts, GoldenReport};
pub use ingest::{ingest_site_data, IngestReport};
pub use integrations::{integrations_from_bundle, IntegrationSet, INTEGRATIONS_SCHEMA};
pub use layout::{layout_nodes, parse_decision, SceneNode};
pub use llm_adapter::{apply_response_file, gate_answer, live_ask, write_request_file};
pub use profiles::{all_domain_ids, domain_for_pack, profile_for_pack, OutputProfile, PROFILE_SCHEMA};
pub use provenance::{
    library_checks_for_bundle, verify_provenance_signature, Provenance, PROVENANCE_SCHEMA,
};
pub use router::{route, route_best};
pub use scale::{scale_for_counts, ScalePolicy};
pub use schema::{
    Alternative, DeclaredParam, IndustryRequest, Objective, Rejection, RunRecord, SolutionBundle,
    SolvePlan,
};

use schema::RatioStr;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

/// Build a customer-tagged multi-candidate [`SolutionBundle`] from a routed plan + evidence JSON.
///
/// - `alternatives_k == 0` (default): keep **every** evidence `rank` row — do not truncate.
/// - `alternatives_k > 0`: optional cap; prefer decision-family diversity when capping.
pub fn bundle_from_evidence(
    plan: &SolvePlan,
    title: &str,
    evidence: &Value,
) -> Result<SolutionBundle, String> {
    if plan.customer_id.trim().is_empty() || plan.case_id.trim().is_empty() {
        return Err("plan missing customer_id or case_id".into());
    }
    let reference = evidence.get("reference").ok_or("evidence missing reference")?;
    let evaluated = reference.get("evaluated").and_then(|v| v.as_u64()).unwrap_or(0);
    let feasible = reference.get("feasible").and_then(|v| v.as_u64()).unwrap_or(0);
    let unit = reference.get("unit").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let objective_name = reference
        .get("objective")
        .and_then(|v| v.as_str())
        .unwrap_or("objective")
        .to_string();

    let ranks = evidence
        .get("ranks")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let selected = select_ranks(&ranks, plan.alternatives_k);

    let mut alternatives = Vec::new();
    for (i, row) in selected.iter().enumerate() {
        let rank = i + 1;
        alternatives.push(Alternative {
            candidate_id: format!("{}/{}/alt-{}", plan.customer_id, plan.case_id, rank),
            rank,
            decision: row.get("decision").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            objective_value: ratio_field(row, "value"),
            objective_value_f: row.get("value_f").and_then(|v| v.as_f64()),
            gap: row.get("gap").and_then(|v| v.as_str()).map(str::to_string),
            gap_f: row.get("gap_f").and_then(|v| v.as_f64()),
            detail: row.get("detail").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            standards_applied: plan.standards_priority.clone(),
            pending_scope: plan.pending_scope.clone(),
            labels: plan.labels.clone(),
        });
    }
    // If ranks missing but reference has a decision, synthesise rank-1.
    if alternatives.is_empty() {
        if let Some(dec) = reference.get("decision").and_then(|v| v.as_str()) {
            if !dec.is_empty() {
                alternatives.push(Alternative {
                    candidate_id: format!("{}/{}/alt-1", plan.customer_id, plan.case_id),
                    rank: 1,
                    decision: dec.to_string(),
                    objective_value: ratio_field(reference, "value"),
                    objective_value_f: reference.get("value_f").and_then(|v| v.as_f64()),
                    gap: Some("0".into()),
                    gap_f: Some(0.0),
                    detail: reference.get("detail").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    standards_applied: plan.standards_priority.clone(),
                    pending_scope: plan.pending_scope.clone(),
                    labels: plan.labels.clone(),
                });
            }
        }
    }

    let rejections = evidence
        .get("eliminated")
        .and_then(|v| v.as_array())
        .map(|rows| {
            rows.iter()
                .map(|r| Rejection {
                    reason: r.get("reason").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    count: r.get("count").and_then(|v| v.as_u64()).unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default();

    let baselines = evidence
        .get("baselines")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut notes = vec![
        format!(
            "customer_id={} case_id={} — {} candidate(s) ({})",
            plan.customer_id,
            plan.case_id,
            alternatives.len(),
            if plan.alternatives_k == 0 {
                "unlimited — all evidence ranks".to_string()
            } else {
                format!("capped at {}", plan.alternatives_k)
            }
        ),
        "Each alternative carries candidate_id = {customer_id}/{case_id}/alt-{rank}".into(),
    ];
    notes.extend(plan.rationale.iter().cloned());

    Ok(SolutionBundle {
        customer_id: plan.customer_id.clone(),
        case_id: plan.case_id.clone(),
        pack_id: plan.pack_id.clone(),
        title: title.to_string(),
        labels: plan.labels.clone(),
        standards_priority: plan.standards_priority.clone(),
        objective: Objective {
            name: objective_name,
            sense: "minimize".into(),
            unit,
        },
        evaluated,
        feasible,
        alternatives,
        rejections,
        baselines,
        pending_scope: plan.pending_scope.clone(),
        library_paths: plan.library_paths.clone(),
        pipeline_manifest: Some(plan.pipeline_manifest.clone()),
        notes,
    })
}

/// Route the request, then assemble a tagged multi-candidate [`RunRecord`] from evidence.
pub fn assemble(req: &IndustryRequest, evidence: &Value) -> Result<RunRecord, String> {
    req.validate_ids()?;
    let plan = route_best(req)?;
    let title = if req.title.trim().is_empty() {
        plan.pack_id.as_str()
    } else {
        req.title.as_str()
    };
    let bundle = bundle_from_evidence(&plan, title, evidence)?;
    Ok(RunRecord {
        customer_id: req.customer_id.clone(),
        case_id: req.case_id.clone(),
        labels: req.labels.clone(),
        request: req.clone(),
        plan,
        bundle,
    })
}

/// `k == 0` → all ranks in order. `k > 0` → at most k, preferring distinct decision families.
fn select_ranks(ranks: &[Value], k: usize) -> Vec<Value> {
    if ranks.is_empty() {
        return Vec::new();
    }
    if k == 0 {
        return ranks.to_vec();
    }
    let mut out = Vec::new();
    let mut seen_family = HashSet::new();
    for row in ranks {
        if out.len() >= k {
            break;
        }
        let dec = row.get("decision").and_then(|v| v.as_str()).unwrap_or("");
        let fam = decision_family(dec);
        if seen_family.insert(fam) {
            out.push(row.clone());
        }
    }
    if out.len() < k {
        for row in ranks {
            if out.len() >= k {
                break;
            }
            if out.iter().any(|x| x.get("decision") == row.get("decision")) {
                continue;
            }
            out.push(row.clone());
        }
    }
    out
}

fn decision_family(decision: &str) -> String {
    let d = decision.trim();
    if let Some((a, _)) = d.split_once('|') {
        return a.trim().to_string();
    }
    if let Some((a, _)) = d.split_once(" x ") {
        return a.trim().to_string();
    }
    d.to_string()
}

fn ratio_field(v: &Value, key: &str) -> RatioStr {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| "0".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn req(customer: &str, case: &str, alts: usize) -> IndustryRequest {
        IndustryRequest {
            customer_id: customer.into(),
            case_id: case.into(),
            title: "test".into(),
            brief: "need registration path for steam boiler electrification".into(),
            prefer_standards: vec!["ASME_BPVC".into()],
            tags: vec![],
            labels: BTreeMap::from([("plant".into(), "demo".into())]),
            params: vec![],
            objective: None,
            alternatives: alts,
        }
    }

    #[test]
    fn route_stamps_customer_and_prefers_standard() {
        let plan = route_best(&req("cust-acme", "case-1", 0)).unwrap();
        assert_eq!(plan.customer_id, "cust-acme");
        assert_eq!(plan.case_id, "case-1");
        assert_eq!(plan.pack_id, "steam_electrification");
        assert_eq!(plan.labels.get("plant").map(String::as_str), Some("demo"));
        assert_eq!(plan.alternatives_k, 0);
    }

    #[test]
    fn route_rejects_empty_customer() {
        let mut r = req("", "case-1", 0);
        r.customer_id.clear();
        assert!(route_best(&r).is_err());
    }

    #[test]
    fn unlimited_keeps_all_ranks() {
        let plan = SolvePlan {
            customer_id: "cust-acme".into(),
            case_id: "steam-01".into(),
            labels: BTreeMap::from([("site".into(), "a".into())]),
            pack_id: "steam_electrification".into(),
            standards_priority: vec!["ASME_BPVC".into()],
            library_paths: vec![],
            pipeline_manifest: "pipelines/x.json".into(),
            optimizer_example: "x".into(),
            alternatives_k: 0,
            pending_scope: vec![],
            rationale: vec!["unit".into()],
        };
        let evidence = json!({
            "reference": {
                "objective": "LCC", "unit": "USD", "decision": "A | pump 1", "detail": "best",
                "value": "10/1", "value_f": 10.0, "evaluated": 100, "feasible": 4
            },
            "ranks": [
                {"decision": "A | pump 1", "detail": "best", "value": "10/1", "value_f": 10.0, "gap_f": 0.0},
                {"decision": "A | pump 2", "detail": "same family", "value": "10.5/1", "value_f": 10.5, "gap_f": 0.05},
                {"decision": "B | pump 1", "detail": "alt family", "value": "11/1", "value_f": 11.0, "gap_f": 0.1},
                {"decision": "C | pump 1", "detail": "third", "value": "12/1", "value_f": 12.0, "gap_f": 0.2}
            ],
            "eliminated": [{"reason": "NPSH", "count": 96}],
            "baselines": []
        });
        let bundle = bundle_from_evidence(&plan, "demo", &evidence).unwrap();
        assert_eq!(bundle.alternatives.len(), 4);
        assert_eq!(bundle.alternatives[1].decision, "A | pump 2");
        let adapted = adapt(&bundle);
        assert_eq!(adapted.format, "steam_memo");
        assert!(adapted.markdown.contains("cust-acme/steam-01/alt-1"));
    }

    #[test]
    fn catalog_lists_standards() {
        assert!(all_standard_ids().iter().any(|s| s == "ASME_BPVC"));
        assert!(pack_by_id("utility_detection").unwrap().standards.contains(&"PAS128".into()));
    }
}
