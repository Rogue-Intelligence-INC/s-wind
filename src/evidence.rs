//! Evidence protocol between industry optimisers and `swind pipeline`.
//!
//! An optimiser declares its planning assumptions with [`param`] and reports its reference case with
//! [`reference`], [`rank`], [`eliminated`] and [`baseline`]. Each call prints one `EVIDENCE {json}` line on
//! stdout; the pipeline collects them into the evidence package and the public evidence annex.
//!
//! Environment (set by the pipeline's sensitivity stage):
//! - `SWIND_PARAMS="name=num/den;name2=num/den"` multiplies declared parameters by exact factors.
//! - `SWIND_MODE=reference` asks the optimiser to compute only the reference case.
//!
//! All comparisons (gap to optimum, baseline improvement, dominance) are computed here in exact arithmetic;
//! the floating-point fields in the JSON are for display only. Objectives are minimised.

use crate::EPR;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

fn overrides() -> &'static HashMap<String, (i128, i128)> {
    static O: OnceLock<HashMap<String, (i128, i128)>> = OnceLock::new();
    O.get_or_init(|| {
        let mut m = HashMap::new();
        if let Ok(s) = std::env::var("SWIND_PARAMS") {
            for kv in s.split(';').map(str::trim).filter(|t| !t.is_empty()) {
                let (k, v) = kv.split_once('=').unwrap_or_else(|| panic!("SWIND_PARAMS entry without '=': {}", kv));
                let (n, d) = match v.split_once('/') {
                    Some((n, d)) => (n.trim().parse().expect("factor numerator"), d.trim().parse().expect("factor denominator")),
                    None => (v.trim().parse().expect("factor"), 1),
                };
                assert!(d != 0, "zero denominator in SWIND_PARAMS factor for {}", k);
                m.insert(k.trim().to_string(), (n, d));
            }
        }
        m
    })
}

fn emit(v: serde_json::Value) { println!("EVIDENCE {}", v); }

/// Declares a planning assumption and returns its value after any sensitivity factor is applied.
/// Printed once per name, so it may be called inside loops.
pub fn param(name: &str, base: EPR, unit: &str, source: &str) -> EPR {
    let (n, d) = overrides().get(name).copied().unwrap_or((1, 1));
    let value = base.clone() * EPR::from_ratio(n, d);
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    if SEEN.get_or_init(Default::default).lock().unwrap().insert(name.to_string()) {
        emit(serde_json::json!({"kind": "param", "name": name, "unit": unit, "source": source,
            "base": base.to_string(), "base_f": base.to_f64_lossy(), "factor": format!("{}/{}", n, d),
            "value": value.to_string(), "value_f": value.to_f64_lossy()}));
    }
    value
}

/// Integer-valued convenience form of [`param`].
pub fn param_i(name: &str, base: i128, unit: &str, source: &str) -> EPR { param(name, EPR::from_i128(base), unit, source) }

/// True when only the reference case is requested (sensitivity reruns).
pub fn reference_only() -> bool { std::env::var("SWIND_MODE").map_or(false, |m| m == "reference") }

/// One configuration: its objective value, a stable decision key (identifies the configuration, so the
/// sensitivity stage can tell whether the optimum changed) and free descriptive detail.
pub struct Choice<'a> { pub value: &'a EPR, pub decision: &'a str, pub detail: &'a str }

/// The reference case and its optimum. `best = None` reports an infeasible reference case.
pub fn reference(case: &str, objective: &str, unit: &str, best: Option<Choice>, evaluated: u64, feasible: u64) {
    emit(serde_json::json!({"kind": "reference", "case": case, "objective": objective, "unit": unit,
        "decision": best.as_ref().map(|b| b.decision), "detail": best.as_ref().map(|b| b.detail),
        "value": best.as_ref().map(|b| b.value.to_string()), "value_f": best.as_ref().map(|b| b.value.to_f64_lossy()),
        "evaluated": evaluated, "feasible": feasible}));
}

/// One ranked alternative of the reference case; `gap` is relative to the optimum.
pub fn rank(position: usize, c: Choice, optimum: &EPR) {
    let gap = if optimum.is_zero() { EPR::zero() } else { (c.value.clone() - optimum.clone()) / optimum.clone() };
    emit(serde_json::json!({"kind": "rank", "position": position, "decision": c.decision, "detail": c.detail,
        "value": c.value.to_string(), "value_f": c.value.to_f64_lossy(), "gap_f": gap.to_f64_lossy()}));
}

/// Emit every feasible row as a ranked alternative — no top-K truncation.
/// Product assembly then keeps “however many came out”.
pub fn rank_all<'a, I>(rows: I, optimum: &EPR)
where
    I: IntoIterator<Item = Choice<'a>>,
{
    for (i, c) in rows.into_iter().enumerate() {
        rank(i + 1, c, optimum);
    }
}

/// Number of reference-case configurations rejected for one reason.
pub fn eliminated(reason: &str, count: u64) {
    emit(serde_json::json!({"kind": "eliminated", "reason": reason, "count": count}));
}

/// Current practice scored under the same model. `value = None` means the baseline violates the reference
/// requirement; `note` says how (coverage, failing constraint).
pub fn baseline(label: &str, value: Option<&EPR>, optimum: &EPR, note: &str) {
    let (dominates, improvement) = match value {
        Some(b) => (*optimum <= *b, if b.is_zero() { None } else { Some((b.clone() - optimum.clone()) / b.clone()) }),
        None => (true, None),
    };
    emit(serde_json::json!({"kind": "baseline", "label": label, "feasible": value.is_some(),
        "value": value.map(|v| v.to_string()), "value_f": value.map(|v| v.to_f64_lossy()),
        "improvement": improvement.as_ref().map(|i| i.to_string()), "improvement_f": improvement.map(|i| i.to_f64_lossy()),
        "optimum_dominates": dominates, "note": note}));
}

/// Reports `(reason, count)` pairs from a tally, largest first.
pub fn eliminated_all(tally: &HashMap<&'static str, u64>) {
    let mut v: Vec<_> = tally.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    for (r, c) in v { eliminated(r, *c); }
}
