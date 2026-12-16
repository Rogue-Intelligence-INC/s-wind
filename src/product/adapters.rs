//! Per-industry output adapters — same [`SolutionBundle`], different presentation.
//!
//! The algebraic bundle is the source of truth; adapters only format for readers
//! (engineer memo, utility survey note, ESS layout brief, …).

use super::schema::SolutionBundle;
use serde_json::{json, Value};

/// Rendered industry delivery: always includes the raw bundle plus a pack-specific view.
#[derive(Debug, Clone, serde::Serialize)]
pub struct AdaptedOutput {
    pub pack_id: String,
    pub format: &'static str,
    pub markdown: String,
    pub view: Value,
}

/// Adapt a multi-candidate bundle into the pack’s preferred output shape.
pub fn adapt(bundle: &SolutionBundle) -> AdaptedOutput {
    match bundle.pack_id.as_str() {
        "steam_electrification" => steam(bundle),
        "utility_detection" => utility(bundle),
        "pipeline_cleaning" => pipeline_cleaning(bundle),
        "materials_traceability" => traceability(bundle),
        "pump_piping_lcc" => pump_lcc(bundle),
        "pv_bess_sizing" => pv_bess(bundle),
        "battery_pack_config" => battery(bundle),
        "cold_storage_tes" => cold_storage(bundle),
        "adaptive_loading" => adaptive_loading(bundle),
        "city_resource" => city_resource(bundle),
        "factory_cutting" => factory_cutting(bundle),
        "parallel_speedup" | "queueing_littles" | "quorum_replication" | "roofline_capacity"
        | "shard_replica_layout" | "thread_pool_sizing" | "cache_tier_steps" | "bitrate_link_budget" => {
            cs_systems(bundle)
        }
        _ => generic(bundle),
    }
}

fn cs_systems(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "CS systems — discrete decision candidates");
    md.push_str("Category: **cs** (not industry / not science-subjects). Exact EPR enumeration.\n\n");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | Decision | Value | Gap | Detail |\n|---|---|---|---|---|---|\n",
    ));
    if !bundle.pending_scope.is_empty() {
        md.push_str(&format!(
            "PENDING (do not upgrade to OK): {}\n",
            bundle.pending_scope.join(", ")
        ));
    }
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "cs_systems_memo",
        markdown: md,
        view: json!({
            "category": "cs",
            "candidates": candidates_json(bundle),
            "pending_scope": bundle.pending_scope,
        }),
    }
}

fn header(bundle: &SolutionBundle, headline: &str) -> String {
    let mut md = String::new();
    md.push_str(&format!("# {}\n\n", headline));
    md.push_str(&format!(
        "- **Customer:** `{}`  \n- **Case:** `{}`  \n- **Pack:** `{}`  \n- **Candidates:** {} (as emitted — not padded)  \n- **Evaluated / feasible:** {} / {}\n",
        bundle.customer_id,
        bundle.case_id,
        bundle.pack_id,
        bundle.alternatives.len(),
        bundle.evaluated,
        bundle.feasible
    ));
    if !bundle.labels.is_empty() {
        md.push_str("- **Labels:** ");
        let labs: Vec<String> = bundle.labels.iter().map(|(k, v)| format!("{}={}", k, v)).collect();
        md.push_str(&labs.join(", "));
        md.push('\n');
    }
    if !bundle.standards_priority.is_empty() {
        md.push_str(&format!(
            "- **Standards priority:** {}\n",
            bundle.standards_priority.join(" → ")
        ));
    }
    if !bundle.pending_scope.is_empty() {
        md.push_str(&format!(
            "- **PENDING scope:** {}\n",
            bundle.pending_scope.join(", ")
        ));
    }
    md.push('\n');
    md
}

fn candidate_table(bundle: &SolutionBundle, cols: &str) -> String {
    let mut md = String::new();
    md.push_str(cols);
    md.push('\n');
    for a in &bundle.alternatives {
        md.push_str(&format!(
            "| {} | `{}` | {} | {} | {:.4} | {} |\n",
            a.rank,
            a.candidate_id,
            esc(a.decision.as_str()),
            a.objective_value,
            a.gap_f.unwrap_or(0.0),
            esc(a.detail.as_str())
        ));
    }
    md.push('\n');
    md
}

fn esc(s: &str) -> String {
    s.replace('|', "/").replace('\n', " ")
}

fn candidates_json(bundle: &SolutionBundle) -> Value {
    Value::Array(
        bundle
            .alternatives
            .iter()
            .map(|a| {
                json!({
                    "candidate_id": a.candidate_id,
                    "rank": a.rank,
                    "decision": a.decision,
                    "objective_value": a.objective_value,
                    "objective_value_f": a.objective_value_f,
                    "gap_f": a.gap_f,
                    "detail": a.detail,
                    "pending_scope": a.pending_scope,
                })
            })
            .collect(),
    )
}

fn steam(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "Steam / hot-water electrification — candidate set");
    md.push_str("Objective: annualised cost / emissions trade space under ASME scope triage.\n\n");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | Configuration | Value | Gap | Detail |\n|---|---|---|---|---|---|\n",
    ));
    md.push_str("Registration / refrigerant codes remain PENDING unless listed as computed.\n");
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "steam_memo",
        markdown: md,
        view: json!({
            "kind": "steam_electrification",
            "customer_id": bundle.customer_id,
            "case_id": bundle.case_id,
            "objective": bundle.objective,
            "pending_scope": bundle.pending_scope,
            "candidates": candidates_json(bundle),
        }),
    }
}

fn utility(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "Utility detection — kit short-list");
    md.push_str("Geometric planning only — not a PAS 128 / ASCE 38 quality assignment.\n\n");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | Kit | Cost / km | Gap | Coverage note |\n|---|---|---|---|---|---|\n",
    ));
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "utility_survey_note",
        markdown: md,
        view: json!({
            "kind": "utility_detection",
            "disclaimer": "not a PAS/ASCE quality assignment",
            "candidates": candidates_json(bundle),
        }),
    }
}

fn pipeline_cleaning(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "Pipeline cleaning — feasible plans");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | Plan | Cost | Gap | Detail |\n|---|---|---|---|---|---|\n",
    ));
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "pipeline_cleaning_plans",
        markdown: md,
        view: json!({ "kind": "pipeline_cleaning", "candidates": candidates_json(bundle) }),
    }
}

fn traceability(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "Materials traceability — identification stacks");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | Stack | Seconds/item | Gap | Detail |\n|---|---|---|---|---|---|\n",
    ));
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "traceability_stacks",
        markdown: md,
        view: json!({ "kind": "materials_traceability", "candidates": candidates_json(bundle) }),
    }
}

fn pump_lcc(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "Pump + piping LCC — configurations");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | NPS / pump / VFD | LCC | Gap | Detail |\n|---|---|---|---|---|---|\n",
    ));
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "pump_piping_lcc",
        markdown: md,
        view: json!({ "kind": "pump_piping_lcc", "candidates": candidates_json(bundle) }),
    }
}

fn pv_bess(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "PV + BESS — sizing candidates");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | Layout | Objective | Gap | Detail |\n|---|---|---|---|---|---|\n",
    ));
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "pv_bess_sizing",
        markdown: md,
        view: json!({ "kind": "pv_bess_sizing", "candidates": candidates_json(bundle) }),
    }
}

fn battery(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "Battery pack — series/parallel candidates");
    md.push_str("UL 9540 listing stays PENDING unless separately evidenced.\n\n");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | Pack | Cost | Gap | Detail |\n|---|---|---|---|---|---|\n",
    ));
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "battery_pack_config",
        markdown: md,
        view: json!({
            "kind": "battery_pack_config",
            "pending_scope": bundle.pending_scope,
            "candidates": candidates_json(bundle),
        }),
    }
}

fn cold_storage(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "Cold storage + TES — operating candidates");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | Schedule / storage | Cost | Gap | Detail |\n|---|---|---|---|---|---|\n",
    ));
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "cold_storage_tes",
        markdown: md,
        view: json!({ "kind": "cold_storage_tes", "candidates": candidates_json(bundle) }),
    }
}

fn adaptive_loading(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "Adaptive loading — fleet settings");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | Setting | Cost / t | Gap | Detail |\n|---|---|---|---|---|---|\n",
    ));
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "adaptive_loading",
        markdown: md,
        view: json!({ "kind": "adaptive_loading", "candidates": candidates_json(bundle) }),
    }
}

fn city_resource(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "Municipal crew allocation — assignments");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | Assignment | Unserved | Gap | Detail |\n|---|---|---|---|---|---|\n",
    ));
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "city_resource",
        markdown: md,
        view: json!({ "kind": "city_resource", "candidates": candidates_json(bundle) }),
    }
}

fn factory_cutting(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "Factory cutting — assignments");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | Cut plan | Objective | Gap | Detail |\n|---|---|---|---|---|---|\n",
    ));
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "factory_cutting",
        markdown: md,
        view: json!({ "kind": "factory_cutting", "candidates": candidates_json(bundle) }),
    }
}

fn generic(bundle: &SolutionBundle) -> AdaptedOutput {
    let mut md = header(bundle, "Industry candidates");
    md.push_str(&candidate_table(
        bundle,
        "| # | Candidate id | Decision | Value | Gap | Detail |\n|---|---|---|---|---|---|\n",
    ));
    AdaptedOutput {
        pack_id: bundle.pack_id.clone(),
        format: "generic",
        markdown: md,
        view: json!({ "kind": "generic", "candidates": candidates_json(bundle) }),
    }
}
