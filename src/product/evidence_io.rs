//! Generic **optimiser stdout → evidence package** capture.
//!
//! Any binary that prints `EVIDENCE {json}` lines (see [`crate::evidence`]) can be captured
//! into the assemble-ready package shape — pack-agnostic.

use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

/// Parse `EVIDENCE …` lines from optimiser stdout into an evidence package.
pub fn evidence_from_stdout(stdout: &str) -> Value {
    let mut reference = json!({});
    let mut ranks = Vec::new();
    let mut eliminated = Vec::new();
    let mut baselines = Vec::new();
    let mut params = Vec::new();
    let mut pending_scope = Vec::new();

    for line in stdout.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("EVIDENCE ") else {
            // Also harvest PENDING mentions from human lines
            if let Some(idx) = line.find("PENDING scope:") {
                let rest = line[idx + "PENDING scope:".len()..].trim();
                for part in rest.split(|c| c == ',' || c == ';') {
                    let id = part
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .trim_matches(|c: char| c == '(' || c == ')' || c == '.')
                        .to_string();
                    if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                        pending_scope.push(id);
                    }
                }
            }
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(rest) else {
            continue;
        };
        match v.get("kind").and_then(|k| k.as_str()) {
            Some("reference") => {
                reference = json!({
                    "case": v.get("case"),
                    "objective": v.get("objective"),
                    "unit": v.get("unit"),
                    "decision": v.get("decision"),
                    "detail": v.get("detail"),
                    "value": v.get("value"),
                    "value_f": v.get("value_f"),
                    "evaluated": v.get("evaluated"),
                    "feasible": v.get("feasible"),
                });
            }
            Some("rank") => {
                ranks.push(json!({
                    "decision": v.get("decision"),
                    "detail": v.get("detail"),
                    "value": v.get("value"),
                    "value_f": v.get("value_f"),
                    "gap": v.get("gap"),
                    "gap_f": v.get("gap_f"),
                    "position": v.get("position"),
                }));
            }
            Some("eliminated") => {
                eliminated.push(json!({
                    "reason": v.get("reason"),
                    "count": v.get("count"),
                }));
            }
            Some("baseline") => baselines.push(v),
            Some("param") => params.push(v),
            _ => {}
        }
    }

    // Sort ranks by position when present
    ranks.sort_by(|a, b| {
        let pa = a.get("position").and_then(|x| x.as_u64()).unwrap_or(0);
        let pb = b.get("position").and_then(|x| x.as_u64()).unwrap_or(0);
        pa.cmp(&pb)
    });

    json!({
        "schema": "swind.evidence_package.v1",
        "source": "optimiser_stdout",
        "reference": reference,
        "ranks": ranks,
        "eliminated": eliminated,
        "baselines": baselines,
        "params": params,
        "pending_scope": pending_scope,
    })
}

/// Run `cargo run --example <name>` (or an absolute command) and capture evidence.
pub fn capture_from_example(example: &str, manifest_dir: &Path) -> Result<Value, String> {
    let output = Command::new("cargo")
        .args(["run", "--quiet", "--example", example])
        .current_dir(manifest_dir)
        .output()
        .map_err(|e| format!("spawn cargo example {}: {}", example, e))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        return Err(format!(
            "example {} failed (status {:?}):\n{}",
            example,
            output.status.code(),
            stderr.chars().take(2000).collect::<String>()
        ));
    }
    let mut pkg = evidence_from_stdout(&stdout);
    if pkg.get("ranks").and_then(|r| r.as_array()).map(|a| a.is_empty()).unwrap_or(true)
        && pkg
            .pointer("/reference/decision")
            .and_then(|d| d.as_str())
            .unwrap_or("")
            .is_empty()
    {
        return Err(format!(
            "example {} produced no EVIDENCE ranks/reference (stdout lines={})",
            example,
            stdout.lines().count()
        ));
    }
    pkg.as_object_mut()
        .map(|o| o.insert("optimizer_example".into(), json!(example)));
    Ok(pkg)
}

/// Write evidence JSON to path.
pub fn write_evidence_file(pkg: &Value, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        path,
        serde_json::to_string_pretty(pkg).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_evidence_lines() {
        let stdout = r#"
EVIDENCE {"kind":"reference","case":"c","objective":"cost","unit":"USD","decision":"n=8","detail":"d","value":"1/2","value_f":0.5,"evaluated":4,"feasible":2}
EVIDENCE {"kind":"rank","position":1,"decision":"n=8","detail":"d","value":"1/2","value_f":0.5,"gap_f":0.0}
EVIDENCE {"kind":"rank","position":2,"decision":"n=4","detail":"d2","value":"1","value_f":1.0,"gap_f":1.0}
EVIDENCE {"kind":"eliminated","reason":"bad","count":2}
PENDING scope: VENDOR_SPEEDUP_CLAIM (Not computed)
"#;
        let pkg = evidence_from_stdout(stdout);
        assert_eq!(pkg["reference"]["decision"], "n=8");
        assert_eq!(pkg["ranks"].as_array().unwrap().len(), 2);
        assert_eq!(pkg["pending_scope"][0], "VENDOR_SPEEDUP_CLAIM");
    }
}
