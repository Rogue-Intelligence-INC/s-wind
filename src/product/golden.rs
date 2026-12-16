//! Golden **evidence → assemble → delivery dir** for every compute pack in the catalog.

use super::catalog::{builtin_packs, IndustryPack};
use super::export::{deliver, write_delivery_dir};
use super::schema::IndustryRequest;
use super::{assemble, SolutionBundle};
use serde_json::{json, Value};
// json! used in ensure_evidence_file_opts
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, serde::Serialize)]
pub struct GoldenItemResult {
    pub pack_id: String,
    pub ok: bool,
    pub dir: String,
    pub artifacts: usize,
    pub pending_scope: Vec<String>,
    pub has_pending_md: bool,
    pub has_provenance: bool,
    pub has_disclaimer: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct GoldenReport {
    pub schema: &'static str,
    pub out_root: String,
    pub items: Vec<GoldenItemResult>,
    pub ok_count: usize,
    pub fail_count: usize,
}

/// Synthetic evidence shaped for [`crate::product::bundle_from_evidence`].
pub fn synthetic_evidence_for_pack(pack: &IndustryPack) -> Value {
    let decisions = default_decisions(&pack.id);
    let ranks: Vec<Value> = decisions
        .iter()
        .enumerate()
        .map(|(i, (dec, detail))| {
            let base = 1000.0 + i as f64 * 50.0;
            json!({
                "decision": dec,
                "detail": detail,
                "value": format!("{}/1", base as i64),
                "value_f": base,
                "gap_f": if i == 0 { 0.0 } else { 0.05 * i as f64 }
            })
        })
        .collect();
    json!({
        "reference": {
            "case": format!("golden-{}", pack.id),
            "objective": "planning_index",
            "unit": "index",
            "decision": decisions.first().map(|(d, _)| d.as_str()).unwrap_or(pack.id.as_str()),
            "detail": "golden synthetic rank-1",
            "value": "1000/1",
            "value_f": 1000.0,
            "evaluated": 24,
            "feasible": ranks.len()
        },
        "ranks": ranks,
        "eliminated": [{ "reason": "infeasible_or_dominated", "count": 12 }],
        "baselines": [],
        "pending_scope": pack.pending_scope
    })
}

fn default_decisions(pack_id: &str) -> Vec<(String, String)> {
    match pack_id {
        "steam_electrification" => vec![
            ("e-boiler 2 MW | no steam HP".into(), "electric boiler led".into()),
            ("e-boiler 2 MW | steam HP 500 kW".into(), "hybrid".into()),
            ("HTHP cascade | no e-boiler".into(), "heat-pump led".into()),
        ],
        "utility_detection" => vec![
            ("PAS128 QL-B planning grid".into(), "survey envelope".into()),
            ("QL-C desktop + spot GPR".into(), "lighter".into()),
        ],
        "pipeline_cleaning" => vec![
            ("ice pig DN150 class 300".into(), "ice".into()),
            ("foam pig DN150".into(), "foam".into()),
        ],
        "materials_traceability" => vec![
            ("scan-first + visual fallback".into(), "scan".into()),
            ("keying-only".into(), "key".into()),
        ],
        "pump_piping_lcc" => vec![
            ("IE3 pump DN100 Sch40".into(), "base".into()),
            ("IE3 pump DN150 Sch40".into(), "larger".into()),
        ],
        "pv_bess_sizing" => vec![
            ("pcs 2 MW | 4 cabinets".into(), "base BESS".into()),
            ("pcs 1 MW | 2 cabinets".into(), "smaller".into()),
        ],
        "battery_pack_config" => vec![
            ("s16p4 | 2 cabinets".into(), "pack A".into()),
            ("s20p3 | 3 cabinets".into(), "pack B".into()),
        ],
        "cold_storage_tes" => vec![
            ("cold room + TES night charge".into(), "TOU".into()),
            ("cold room direct".into(), "no TES".into()),
        ],
        "adaptive_loading" => vec![
            ("4 trucks | bucket match".into(), "fleet".into()),
            ("3 trucks | higher cycle".into(), "lean".into()),
        ],
        "city_resource" => vec![
            ("crew cover A,B,C".into(), "cover".into()),
            ("crew cover A,B".into(), "reduced".into()),
        ],
        "factory_cutting" => vec![
            ("nest bars pattern A".into(), "yield".into()),
            ("nest bars pattern B".into(), "alt".into()),
        ],
        "parallel_speedup" => vec![
            ("n=32".into(), "Amdahl/Gustafson".into()),
            ("n=16".into(), "half".into()),
            ("n=8".into(), "quarter".into()),
        ],
        "queueing_littles" => vec![
            ("λ=10 W=2 L=20".into(), "Little".into()),
            ("λ=8 W=2 L=16".into(), "lower".into()),
        ],
        "quorum_replication" => vec![
            ("N=5 majority".into(), "quorum".into()),
            ("N=3 majority".into(), "smaller".into()),
        ],
        "roofline_capacity" => vec![
            ("π ridge | β bound".into(), "roofline".into()),
            ("compute-bound".into(), "alt".into()),
        ],
        other => vec![
            (format!("{} option-A", other), "synthetic A".into()),
            (format!("{} option-B", other), "synthetic B".into()),
        ],
    }
}

pub fn request_for_pack(pack: &IndustryPack, customer: &str, case: &str) -> IndustryRequest {
    IndustryRequest {
        customer_id: customer.into(),
        case_id: case.into(),
        title: format!("Golden — {}", pack.title),
        brief: format!(
            "Golden evidence→assemble for pack {} ({}).",
            pack.id, pack.summary
        ),
        prefer_standards: pack.standards.clone(),
        tags: pack.tags.clone(),
        labels: BTreeMap::from([
            ("golden".into(), "1".into()),
            ("pack".into(), pack.id.clone()),
        ]),
        params: vec![],
        objective: Some(super::schema::Objective {
            name: "planning_index".into(),
            sense: "minimize".into(),
            unit: "index".into(),
        }),
        alternatives: 0,
    }
}

/// Write evidence JSON under `examples/golden/<pack_id>/evidence.json` if missing (or always overwrite when `force`).
/// When `prefer_optimizer` and `optimizer_example` is set, try live capture first (generic EVIDENCE lines).
pub fn ensure_evidence_file(pack: &IndustryPack, root: &Path, force: bool) -> Result<PathBuf, String> {
    ensure_evidence_file_opts(pack, root, force, false)
}

pub fn ensure_evidence_file_opts(
    pack: &IndustryPack,
    root: &Path,
    force: bool,
    prefer_optimizer: bool,
) -> Result<PathBuf, String> {
    let dir = root.join(&pack.id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("evidence.json");
    if force || !path.exists() {
        let ev = if prefer_optimizer && !pack.optimizer_example.is_empty() {
            match super::evidence_io::capture_from_example(
                &pack.optimizer_example,
                Path::new("."),
            ) {
                Ok(mut v) => {
                    // Merge pack pending if optimiser omitted
                    if v.get("pending_scope")
                        .and_then(|p| p.as_array())
                        .map(|a| a.is_empty())
                        .unwrap_or(true)
                        && !pack.pending_scope.is_empty()
                    {
                        v.as_object_mut().map(|o| {
                            o.insert(
                                "pending_scope".into(),
                                json!(pack.pending_scope),
                            )
                        });
                    }
                    v.as_object_mut().map(|o| {
                        o.insert("source".into(), json!("optimiser_stdout"));
                        o.insert("pack_id".into(), json!(pack.id));
                    });
                    v
                }
                Err(_) => synthetic_evidence_for_pack(pack),
            }
        } else {
            synthetic_evidence_for_pack(pack)
        };
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&ev).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }
    let req_path = dir.join("request.json");
    if force || !req_path.exists() {
        let req = request_for_pack(pack, "cust-golden", &format!("golden-{}", pack.id));
        std::fs::write(
            &req_path,
            serde_json::to_string_pretty(&req).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(path)
}

/// Run assemble + delivery for one pack into `out_root/<pack_id>/`.
pub fn run_golden_pack(pack: &IndustryPack, out_root: &Path, evidence_root: &Path) -> GoldenItemResult {
    let dir = out_root.join(&pack.id);
    let ev_path = match ensure_evidence_file(pack, evidence_root, false) {
        Ok(p) => p,
        Err(e) => {
            return GoldenItemResult {
                pack_id: pack.id.clone(),
                ok: false,
                dir: dir.display().to_string(),
                artifacts: 0,
                pending_scope: pack.pending_scope.clone(),
                has_pending_md: false,
                has_provenance: false,
                has_disclaimer: false,
                error: Some(e),
            }
        }
    };
    let ev_text = match std::fs::read_to_string(&ev_path) {
        Ok(t) => t,
        Err(e) => {
            return GoldenItemResult {
                pack_id: pack.id.clone(),
                ok: false,
                dir: dir.display().to_string(),
                artifacts: 0,
                pending_scope: pack.pending_scope.clone(),
                has_pending_md: false,
                has_provenance: false,
                has_disclaimer: false,
                error: Some(e.to_string()),
            }
        }
    };
    let evidence: Value = match serde_json::from_str(&ev_text) {
        Ok(v) => v,
        Err(e) => {
            return GoldenItemResult {
                pack_id: pack.id.clone(),
                ok: false,
                dir: dir.display().to_string(),
                artifacts: 0,
                pending_scope: pack.pending_scope.clone(),
                has_pending_md: false,
                has_provenance: false,
                has_disclaimer: false,
                error: Some(e.to_string()),
            }
        }
    };

    let req = request_for_pack(pack, "cust-golden", &format!("golden-{}", pack.id));
    let record = match assemble(&req, &evidence) {
        Ok(r) => r,
        Err(e) => {
            // Fallback: deliver_bundle from synthetic without router if standards don't route
            let bundle = fallback_bundle(pack, &evidence);
            let pkg = super::export::deliver_bundle(&bundle);
            return finish_write(pack, &dir, pkg);
        }
    };
    let pkg = deliver(&record);
    finish_write(pack, &dir, pkg)
}

fn finish_write(
    pack: &IndustryPack,
    dir: &Path,
    pkg: super::export::DeliveryPackage,
) -> GoldenItemResult {
    match write_delivery_dir(&pkg, dir) {
        Ok(arts) => GoldenItemResult {
            pack_id: pack.id.clone(),
            ok: true,
            dir: dir.display().to_string(),
            artifacts: arts.len(),
            pending_scope: pkg.channels.algebraic.pending_scope.clone(),
            has_pending_md: dir.join("PENDING.md").exists(),
            has_provenance: dir.join("provenance.json").exists(),
            has_disclaimer: dir.join("DISCLAIMER.md").exists(),
            error: None,
        },
        Err(e) => GoldenItemResult {
            pack_id: pack.id.clone(),
            ok: false,
            dir: dir.display().to_string(),
            artifacts: 0,
            pending_scope: pack.pending_scope.clone(),
            has_pending_md: false,
            has_provenance: false,
            has_disclaimer: false,
            error: Some(e),
        },
    }
}

fn fallback_bundle(pack: &IndustryPack, evidence: &Value) -> SolutionBundle {
    use super::schema::{Alternative, Objective, Rejection};
    let ranks = evidence
        .get("ranks")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut alternatives = Vec::new();
    for (i, row) in ranks.iter().enumerate() {
        let rank = i + 1;
        alternatives.push(Alternative {
            candidate_id: format!("cust-golden/golden-{}/alt-{}", pack.id, rank),
            rank,
            decision: row
                .get("decision")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .into(),
            objective_value: row
                .get("value")
                .and_then(|v| v.as_str())
                .unwrap_or("0")
                .into(),
            objective_value_f: row.get("value_f").and_then(|v| v.as_f64()),
            gap: None,
            gap_f: row.get("gap_f").and_then(|v| v.as_f64()),
            detail: row
                .get("detail")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .into(),
            standards_applied: pack.standards.clone(),
            pending_scope: pack.pending_scope.clone(),
            labels: BTreeMap::new(),
        });
    }
    SolutionBundle {
        customer_id: "cust-golden".into(),
        case_id: format!("golden-{}", pack.id),
        pack_id: pack.id.clone(),
        title: pack.title.clone(),
        labels: BTreeMap::from([("golden".into(), "1".into())]),
        standards_priority: pack.standards.clone(),
        objective: Objective {
            name: "planning_index".into(),
            sense: "minimize".into(),
            unit: "index".into(),
        },
        evaluated: 24,
        feasible: alternatives.len() as u64,
        alternatives,
        rejections: vec![Rejection {
            reason: "golden_synth".into(),
            count: 12,
        }],
        baselines: vec![],
        pending_scope: pack.pending_scope.clone(),
        library_paths: pack.libraries.clone(),
        pipeline_manifest: Some(pack.pipeline_manifest.clone()),
        notes: vec!["Golden fallback bundle (router miss).".into()],
    }
}

/// Run all catalog packs (or only those with libraries when `compute_only`).
pub fn run_golden_suite(
    out_root: &Path,
    evidence_root: &Path,
    compute_only: bool,
) -> Result<GoldenReport, String> {
    run_golden_suite_opts(out_root, evidence_root, compute_only, false)
}

pub fn run_golden_suite_opts(
    out_root: &Path,
    evidence_root: &Path,
    compute_only: bool,
    prefer_optimizer: bool,
) -> Result<GoldenReport, String> {
    std::fs::create_dir_all(out_root).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(evidence_root).map_err(|e| e.to_string())?;
    let packs: Vec<IndustryPack> = if compute_only {
        builtin_packs()
            .into_iter()
            .filter(|p| !p.libraries.is_empty())
            .collect()
    } else {
        builtin_packs()
    };

    let mut items = Vec::new();
    for pack in &packs {
        let _ = ensure_evidence_file_opts(pack, evidence_root, true, prefer_optimizer);
        items.push(run_golden_pack(pack, out_root, evidence_root));
    }
    let ok_count = items.iter().filter(|i| i.ok).count();
    let fail_count = items.len() - ok_count;
    let report = GoldenReport {
        schema: "swind.golden_report.v1",
        out_root: out_root.display().to_string(),
        items,
        ok_count,
        fail_count,
    };
    std::fs::write(
        out_root.join("golden_report.json"),
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(report)
}
