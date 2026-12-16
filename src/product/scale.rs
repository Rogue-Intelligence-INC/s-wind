//! Generic **enumeration scale policy** — when exhaustive search is large, say so in delivery.

use serde::Serialize;
use serde_json::{json, Value};

pub const SCALE_SCHEMA: &str = "swind.scale_policy.v1";

#[derive(Debug, Clone, Serialize)]
pub struct ScalePolicy {
    pub schema: &'static str,
    pub evaluated: u64,
    pub feasible: u64,
    pub tier: &'static str,
    pub guidance: Vec<String>,
    pub recommend_chunking: bool,
    pub recommend_timeout_budget_s: Option<u64>,
}

/// Derive a pack-agnostic scale tier from evaluated / feasible counts.
pub fn scale_for_counts(evaluated: u64, feasible: u64) -> ScalePolicy {
    let (tier, chunk, timeout, tips) = match evaluated {
        0..=50 => (
            "small",
            false,
            None,
            vec![
                "Full exhaustive enumeration is appropriate.".into(),
                "Keep every feasible rank in delivery unless product caps K.".into(),
            ],
        ),
        51..=500 => (
            "medium",
            false,
            Some(120),
            vec![
                "Enumeration is moderate; prefer exact EPR over heuristic pruning.".into(),
                "Emit rank_all; product may display top-K while retaining full evidence JSON.".into(),
            ],
        ),
        501..=5000 => (
            "large",
            true,
            Some(600),
            vec![
                "Chunk by decision family or bound variables before merge.".into(),
                "Report evaluated==declared per chunk; do not silently drop infeasible reasons.".into(),
                "Consider SWIND_MODE=reference for sensitivity reruns.".into(),
            ],
        ),
        _ => (
            "huge",
            true,
            Some(1800),
            vec![
                "Do not run a single flat Cartesian product in interactive UX.".into(),
                "Layer: coarse screen → exact re-enumeration on shortlist.".into(),
                "Document which dimensions were frozen vs enumerated.".into(),
            ],
        ),
    };
    let mut guidance = tips;
    if feasible == 0 && evaluated > 0 {
        guidance.push("Zero feasible: surface eliminated[] tallies prominently.".into());
    }
    if feasible > 0 && evaluated / feasible.max(1) > 20 {
        guidance.push("High reject ratio — check constraint binding in library PENDING scope.".into());
    }
    ScalePolicy {
        schema: SCALE_SCHEMA,
        evaluated,
        feasible,
        tier,
        guidance,
        recommend_chunking: chunk,
        recommend_timeout_budget_s: timeout,
    }
}

pub fn scale_json(p: &ScalePolicy) -> Value {
    json!(p)
}
