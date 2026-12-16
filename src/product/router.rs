//! Standards-first router: choose which industry pack to run from brief / tags / explicit standards.
//!
//! Priority is **which standard applies**, not which customer logo. Ties break on tag overlap, then pack id.

use super::catalog::{builtin_packs, IndustryPack};
use super::schema::{IndustryRequest, SolvePlan};

#[derive(Debug, Clone)]
struct Scored {
    pack: IndustryPack,
    score: i32,
    reasons: Vec<String>,
}

/// Route an industry request to an ordered list of solve plans (best first).
pub fn route(req: &IndustryRequest) -> Result<Vec<SolvePlan>, String> {
    req.validate_ids()?;
    let packs = builtin_packs();
    if packs.is_empty() {
        return Err("no industry packs registered".into());
    }
    let brief = req.brief.to_ascii_lowercase();
    let tags: Vec<String> = req.tags.iter().map(|t| t.to_ascii_lowercase()).collect();
    let prefer: Vec<String> = req
        .prefer_standards
        .iter()
        .map(|s| s.to_ascii_uppercase().replace('-', "_"))
        .collect();

    let mut scored: Vec<Scored> = Vec::new();
    for pack in packs {
        let mut score = 0i32;
        let mut reasons = Vec::new();

        for std in &pack.standards {
            let key = std.to_ascii_uppercase().replace('-', "_");
            if prefer.iter().any(|p| p == &key || key.contains(p) || p.contains(&key)) {
                score += 100;
                reasons.push(format!("explicit standard preference matched {}", std));
            }
            // Brief mentions standard token as a whole word (ASME, PAS128, NFPA, …)
            let token = std.split('_').next().unwrap_or(std).to_ascii_lowercase();
            if token.len() >= 3 && contains_word(&brief, &token) {
                score += 40;
                reasons.push(format!("brief mentions standard token '{}'", token));
            }
        }

        for tag in &pack.tags {
            let t = tag.to_ascii_lowercase();
            if tags.iter().any(|x| x == &t) {
                score += 50;
                reasons.push(format!("tag '{}'", t));
            } else if contains_word(&brief, &t) || contains_word(&brief, &t.replace('_', " ")) {
                score += 25;
                reasons.push(format!("brief mentions tag '{}'", t));
            }
        }

        // Weak title/id hint in brief (whole tokens only)
        let id_words = pack.id.replace('_', " ");
        if contains_word(&brief, &pack.id) || brief.contains(&id_words) {
            score += 15;
            reasons.push(format!("brief mentions pack id {}", pack.id));
        }

        if score > 0 {
            scored.push(Scored { pack, score, reasons });
        }
    }

    if scored.is_empty() {
        return Err(format!(
            "no industry pack matched brief/tags/standards; known tags include: {}",
            sample_tags()
        ));
    }

    scored.sort_by(|a, b| b.score.cmp(&a.score).then(a.pack.id.cmp(&b.pack.id)));

    let k = req.alternatives_k();
    Ok(scored
        .into_iter()
        .map(|s| SolvePlan {
            customer_id: req.customer_id.clone(),
            case_id: req.case_id.clone(),
            labels: req.labels.clone(),
            pack_id: s.pack.id.clone(),
            standards_priority: s.pack.standards.clone(),
            library_paths: s.pack.libraries.clone(),
            pipeline_manifest: s.pack.pipeline_manifest.clone(),
            optimizer_example: s.pack.optimizer_example.clone(),
            alternatives_k: k,
            pending_scope: s.pack.pending_scope.clone(),
            rationale: {
                let mut r = vec![
                    format!("customer_id={} case_id={}", req.customer_id, req.case_id),
                    format!("score {}", s.score),
                ];
                r.extend(s.reasons);
                r.push(s.pack.summary.clone());
                r
            },
        })
        .collect())
}

fn sample_tags() -> String {
    let mut t: Vec<String> = builtin_packs().into_iter().flat_map(|p| p.tags).collect();
    t.sort();
    t.dedup();
    t.into_iter().take(24).collect::<Vec<_>>().join(", ")
}

/// Whole-word / whole-phrase match so tag `ess` does not hit `processing`.
fn contains_word(hay: &str, needle: &str) -> bool {
    let n = needle.trim();
    if n.is_empty() {
        return false;
    }
    if n.contains(' ') {
        return hay.contains(n);
    }
    hay.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w == n)
}

/// Best single plan (convenience).
pub fn route_best(req: &IndustryRequest) -> Result<SolvePlan, String> {
    route(req)?.into_iter().next().ok_or_else(|| "empty route".into())
}
