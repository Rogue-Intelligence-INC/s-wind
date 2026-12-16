//! Batch synthetic deliveries for every taxonomy industry (demo / interface soak).
//!
//! Skips sensitive sectors by default (healthcare / pharma / explosion / hazloc / …).
//! Output is multi-channel via [`super::export`] — not a live optimiser run.

use super::export::{deliver_bundle, write_delivery_dir, DeliveryPackage};
use super::schema::{Alternative, Objective, Rejection, SolutionBundle};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
struct TaxonomyFile {
    industries: Vec<TaxonomyIndustry>,
}

#[derive(Debug, Clone, Deserialize)]
struct TaxonomyIndustry {
    id: String,
    sector: String,
    title: String,
    #[serde(default)]
    standards: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    compute_hint: String,
    #[serde(default)]
    skip_generate: bool,
    #[serde(default)]
    related: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchItemResult {
    pub industry_id: String,
    pub sector: String,
    pub out_dir: String,
    pub candidates: usize,
    pub skipped: bool,
    pub skip_reason: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchReport {
    pub out_root: String,
    pub total: usize,
    pub written: usize,
    pub skipped_sensitive: usize,
    pub failed: usize,
    pub items: Vec<BatchItemResult>,
}

/// True when the industry should be excluded from public/demo batch runs.
pub fn is_sensitive_industry(sector: &str, id: &str) -> bool {
    let s = sector.to_ascii_lowercase();
    let id = id.to_ascii_lowercase();
    matches!(
        s.as_str(),
        "healthcare" | "pharma" | "defense" | "military" | "nuclear" | "weapons"
    ) || id.contains("vaccine")
        || id.contains("blood")
        || id.contains("autoclave")
        || id.contains("explosion")
        || id.contains("hazardous_area")
        || id.contains("atex")
        || id.contains("chem_weapon")
        || id.contains("ordnance")
        || id.contains("munitions")
}

fn taxonomy_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("knowledge_base/taxonomy.json")
}

fn load_taxonomy() -> Result<Vec<TaxonomyIndustry>, String> {
    let path = taxonomy_path();
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let file: TaxonomyFile =
        serde_json::from_str(&text).map_err(|e| format!("taxonomy parse: {}", e))?;
    Ok(file.industries)
}

/// Map taxonomy row to the product pack_id used in adapters when a compute pack exists.
fn pack_id_for(ind: &TaxonomyIndustry) -> String {
    if let Some(r) = ind.related.first() {
        // related entries point at compute pack ids without .json
        return r.clone();
    }
    match ind.id.as_str() {
        "industrial_steam_electrification" => "steam_electrification".into(),
        "pipeline_pigging" => "pipeline_cleaning".into(),
        "warehouse_traceability" => "materials_traceability".into(),
        "mining_truck_loader" => "adaptive_loading".into(),
        "subsurface_utility_pas128" => "utility_detection".into(),
        "municipal_crew_311" => "city_resource".into(),
        "bar_cutting_nesting" => "factory_cutting".into(),
        "pv_rooftop_cni" => "pv_bess_sizing".into(),
        "cold_storage_tes" => "cold_storage_tes".into(),
        other => other.to_string(),
    }
}

fn synthetic_bundle(ind: &TaxonomyIndustry) -> SolutionBundle {
    let pack_id = pack_id_for(ind);
    let customer = "cust-batch-demo";
    let case = format!("batch-{}", ind.id);
    let pending: Vec<String> = if ind.standards.len() > 2 {
        ind.standards[2..].iter().take(2).cloned().collect()
    } else {
        vec!["AHJ_REGISTRATION".into(), "VENDOR_LISTING".into()]
    };
    let standards = ind.standards.clone();
    let hint = if ind.compute_hint.is_empty() {
        "discrete planning screen".to_string()
    } else {
        ind.compute_hint.clone()
    };

    let alts = vec![
        Alternative {
            candidate_id: format!("{}/{}/alt-1", customer, case),
            rank: 1,
            decision: format!("{} | option-A", ind.id),
            objective_value: "100/1".into(),
            objective_value_f: Some(100.0),
            gap: Some("0".into()),
            gap_f: Some(0.0),
            detail: format!("synthetic optimum — {}", hint),
            standards_applied: standards.clone(),
            pending_scope: pending.clone(),
            labels: BTreeMap::from([
                ("batch".into(), "1".into()),
                ("sector".into(), ind.sector.clone()),
                ("maturity".into(), if ind.skip_generate { "compute".into() } else { "basic".into() }),
            ]),
        },
        Alternative {
            candidate_id: format!("{}/{}/alt-2", customer, case),
            rank: 2,
            decision: format!("{} | option-B", ind.id),
            objective_value: "110/1".into(),
            objective_value_f: Some(110.0),
            gap: Some("1/10".into()),
            gap_f: Some(0.1),
            detail: "synthetic alternative".into(),
            standards_applied: standards.clone(),
            pending_scope: pending.clone(),
            labels: BTreeMap::from([("batch".into(), "1".into())]),
        },
        Alternative {
            candidate_id: format!("{}/{}/alt-3", customer, case),
            rank: 3,
            decision: format!("{} | option-C", ind.id),
            objective_value: "125/1".into(),
            objective_value_f: Some(125.0),
            gap: Some("1/4".into()),
            gap_f: Some(0.25),
            detail: "synthetic stretch case".into(),
            standards_applied: standards,
            pending_scope: pending.clone(),
            labels: BTreeMap::from([("batch".into(), "1".into())]),
        },
    ];

    SolutionBundle {
        customer_id: customer.into(),
        case_id: case,
        pack_id,
        title: ind.title.clone(),
        labels: BTreeMap::from([
            ("sector".into(), ind.sector.clone()),
            ("industry_id".into(), ind.id.clone()),
        ]),
        standards_priority: ind.standards.clone(),
        objective: Objective {
            name: "planning_score".into(),
            sense: "minimize".into(),
            unit: "index".into(),
        },
        evaluated: 24,
        feasible: 3,
        alternatives: alts,
        rejections: vec![Rejection {
            reason: "outside declared design space (synthetic)".into(),
            count: 21,
        }],
        baselines: vec![],
        pending_scope: pending,
        library_paths: if ind.skip_generate {
            vec![]
        } else {
            vec![format!(
                "knowledge_base/sectors/{}/{}.json",
                ind.sector, ind.id
            )]
        },
        pipeline_manifest: None,
        notes: vec![
            "SYNTHETIC batch delivery — not an optimiser result.".into(),
            format!("tags: {}", ind.tags.join(", ")),
            format!("compute_hint: {}", hint),
        ],
    }
}

/// Run batch delivery for all taxonomy industries.
pub fn run_batch(out_root: &Path, include_sensitive: bool) -> Result<BatchReport, String> {
    let industries = load_taxonomy()?;
    std::fs::create_dir_all(out_root).map_err(|e| format!("{}: {}", out_root.display(), e))?;

    let mut report = BatchReport {
        out_root: out_root.display().to_string(),
        total: industries.len(),
        written: 0,
        skipped_sensitive: 0,
        failed: 0,
        items: Vec::new(),
    };

    for ind in &industries {
        if !include_sensitive && is_sensitive_industry(&ind.sector, &ind.id) {
            report.skipped_sensitive += 1;
            report.items.push(BatchItemResult {
                industry_id: ind.id.clone(),
                sector: ind.sector.clone(),
                out_dir: String::new(),
                candidates: 0,
                skipped: true,
                skip_reason: Some("sensitive".into()),
                error: None,
            });
            continue;
        }

        let dir = out_root.join(&ind.sector).join(&ind.id);
        let bundle = synthetic_bundle(ind);
        let n = bundle.alternatives.len();
        let pkg: DeliveryPackage = deliver_bundle(&bundle);
        match write_delivery_dir(&pkg, &dir) {
            Ok(_) => {
                report.written += 1;
                report.items.push(BatchItemResult {
                    industry_id: ind.id.clone(),
                    sector: ind.sector.clone(),
                    out_dir: dir.display().to_string(),
                    candidates: n,
                    skipped: false,
                    skip_reason: None,
                    error: None,
                });
            }
            Err(e) => {
                report.failed += 1;
                report.items.push(BatchItemResult {
                    industry_id: ind.id.clone(),
                    sector: ind.sector.clone(),
                    out_dir: dir.display().to_string(),
                    candidates: n,
                    skipped: false,
                    skip_reason: None,
                    error: Some(e),
                });
            }
        }
    }

    let report_path = out_root.join("BATCH_REPORT.json");
    std::fs::write(
        &report_path,
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitive_filter() {
        assert!(is_sensitive_industry("healthcare", "hospital_steam"));
        assert!(is_sensitive_industry("fire", "explosion_protection"));
        assert!(!is_sensitive_industry("process", "process_piping_b31_3"));
        assert!(!is_sensitive_industry("solar", "pv_rooftop_cni"));
    }
}
