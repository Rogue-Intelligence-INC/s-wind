//! Algebraic product contract for industry problems.
//!
//! Inputs and outputs stay in exact rationals (`n/d` strings). Floating fields are display-only.
//! Every industry output is tagged with `customer_id` / `case_id` and carries a multi-candidate short-list.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Exact rational as `n` or `n/d` (reduced by the engine when parsed).
pub type RatioStr = String;

/// One planning input the caller declares.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeclaredParam {
    pub name: String,
    pub value: RatioStr,
    #[serde(default)]
    pub unit: String,
    /// Evidence status vocabulary shared with pipeline claims.
    #[serde(default = "default_param_status")]
    pub status: String,
    #[serde(default)]
    pub source: String,
}

fn default_param_status() -> String {
    "to be validated".into()
}

/// What to minimise / maximise inside a declared finite design space.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Objective {
    pub name: String,
    /// `minimize` | `maximize` — engine treats maximise as minimise of negated value when needed.
    #[serde(default = "default_sense")]
    pub sense: String,
    #[serde(default)]
    pub unit: String,
}

fn default_sense() -> String {
    "minimize".into()
}

/// Industry problem instance (algebraic interface).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndustryRequest {
    /// Customer / account id — required product tag on every request and every candidate.
    pub customer_id: String,
    /// Stable id for this case under the customer (not a SaaS tenant API yet).
    pub case_id: String,
    #[serde(default)]
    pub title: String,
    /// Free-text description used by the standards router (keywords + domain hints).
    pub brief: String,
    /// Optional explicit standard ids the caller already wants (e.g. `ASME_BPVC`, `PAS128`).
    #[serde(default)]
    pub prefer_standards: Vec<String>,
    /// Domain tags for routing: `steam`, `battery`, `pas128`, …
    #[serde(default)]
    pub tags: Vec<String>,
    /// Free-form labels for CRM / plant / site (`plant=brampton`, `site=line-3`, …).
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    #[serde(default)]
    pub params: Vec<DeclaredParam>,
    #[serde(default)]
    pub objective: Option<Objective>,
    /// Max candidates to keep after assembly. **`0` = unlimited** (default): keep every
    /// `rank` row the optimiser emitted — do not force a short-list length.
    #[serde(default)]
    pub alternatives: usize,
}

impl IndustryRequest {
    /// `0` means unlimited (take all evidence ranks).
    pub fn alternatives_k(&self) -> usize {
        self.alternatives
    }

    pub fn validate_ids(&self) -> Result<(), String> {
        if self.customer_id.trim().is_empty() {
            return Err("customer_id is required".into());
        }
        if self.case_id.trim().is_empty() {
            return Err("case_id is required".into());
        }
        if self.customer_id.contains('/') || self.case_id.contains('/') {
            return Err("customer_id and case_id must not contain '/'".into());
        }
        Ok(())
    }

    /// Stable prefix for candidate ids: `{customer_id}/{case_id}`.
    pub fn run_key(&self) -> String {
        format!("{}/{}", self.customer_id.trim(), self.case_id.trim())
    }
}

/// One feasible configuration in the short-list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alternative {
    /// `{customer_id}/{case_id}/alt-{rank}` — stable handle for UI / CRM / follow-up.
    pub candidate_id: String,
    pub rank: usize,
    /// Stable decision key (must survive price/sensitivity reruns).
    pub decision: String,
    pub objective_value: RatioStr,
    #[serde(default)]
    pub objective_value_f: Option<f64>,
    /// Relative gap to the reported optimum (`0` for rank 1).
    #[serde(default)]
    pub gap: Option<RatioStr>,
    #[serde(default)]
    pub gap_f: Option<f64>,
    #[serde(default)]
    pub detail: String,
    /// Standards / library formula ids this alternative relies on (computed scope).
    #[serde(default)]
    pub standards_applied: Vec<String>,
    /// Scope-only / Not-computed items still PENDING for this alternative.
    #[serde(default)]
    pub pending_scope: Vec<String>,
    /// Copied request labels so each candidate is self-describing when exported alone.
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
}

/// Rejection bucket from exhaustive enumeration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rejection {
    pub reason: String,
    pub count: u64,
}

/// Product-facing solution bundle for an industry case — always multi-candidate when feasible.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolutionBundle {
    pub customer_id: String,
    pub case_id: String,
    pub pack_id: String,
    pub title: String,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    /// Standards that drove routing and library binding, in priority order.
    pub standards_priority: Vec<String>,
    pub objective: Objective,
    pub evaluated: u64,
    pub feasible: u64,
    /// Ranked short-list (length ≤ requested K; ≥1 when feasible > 0).
    pub alternatives: Vec<Alternative>,
    #[serde(default)]
    pub rejections: Vec<Rejection>,
    #[serde(default)]
    pub baselines: Vec<serde_json::Value>,
    #[serde(default)]
    pub pending_scope: Vec<String>,
    #[serde(default)]
    pub library_paths: Vec<String>,
    #[serde(default)]
    pub pipeline_manifest: Option<String>,
    #[serde(default)]
    pub notes: Vec<String>,
}

/// How the product intends to obtain a [`SolutionBundle`] for a routed pack.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolvePlan {
    pub customer_id: String,
    pub case_id: String,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    pub pack_id: String,
    pub standards_priority: Vec<String>,
    pub library_paths: Vec<String>,
    pub pipeline_manifest: String,
    pub optimizer_example: String,
    /// `0` = unlimited (all ranks from evidence).
    pub alternatives_k: usize,
    pub pending_scope: Vec<String>,
    pub rationale: Vec<String>,
}

/// Full product run record: tagged request + chosen plan + multi-candidate bundle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecord {
    pub customer_id: String,
    pub case_id: String,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    pub request: IndustryRequest,
    pub plan: SolvePlan,
    pub bundle: SolutionBundle,
}
