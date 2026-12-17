//! Fixed end-to-end workflow: `swind pipeline <manifest.json>`.
//!
//! Stages (each one is a hard gate; any failure stops the run with a non-zero exit code):
//!   1. Knowledge base   fundamentals + OEIS b-files (data/oeis) + Blondle complete + industry libraries
//!                       (Not-computed formulas → PendingReview, never Verified)
//!   2. Optimisation     industry exhaustive example (EPR); exit 0, closure, OPTIMUM; data-check OK/PENDING protocol;
//!                       every Not-computed library id acknowledged PENDING (via Library::announce)
//!   3. Baseline         current practice scored under the same model (evidence protocol, `crate::evidence`);
//!                       the optimum must not be worse than any feasible baseline
//!   4. Sensitivity      reference case recomputed with every declared parameter scaled (and named scenarios)
//!   5. Verification     every sequence through all three Fate paths: verified, self-loop, full (Voyager + Space + OEIS),
//!                       plus the Voyager derivation documents (answer / reverse / derivation)
//!   6. Fit              optional exhaustive simplex-grid fits on empirical rows (`swind fit`)
//!   7. Review track     surviving candidates -> KnowledgeBase PendingReview; KB saved as JSON and exported to TeX
//!   8. Evidence         evidence.json + public evidence annex (inputs, alternatives, rejections, baselines, sensitivity, claims)
//!   9. Publish          PIPELINE_REPORT.md + run_manifest.json; public documents + annex rendered after a forbidden-term scan
//!
//! Relative paths in the manifest are resolved against the s-wind repository root, which is also the working
//! directory of the optimiser (industry examples write their own outputs relative to it).

use crate::blondle::BlondleBundle;
use crate::compliance::{self, ClaimView};
use crate::interface::{ExperimentConfig, ExperimentRunner, SignalBuilder};
use crate::knowledge::oeis::OeisLoader;
use crate::knowledge::{storage, KnowledgeBase, KnowledgeStatus, PhysicalLaw, PhysicsDomain, Variable};
use crate::{DiscoveryStatus, Fate, EPR};
use serde::Deserialize;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Deserialize)]
pub struct Manifest {
    pub project: String,
    pub title: String,
    pub output_dir: String,
    pub libraries: Vec<String>,
    pub optimizer: Optimizer,
    #[serde(default)]
    pub verify: Vec<VerifySeq>,
    #[serde(default)]
    pub fit: Vec<FitJob>,
    #[serde(default)]
    pub publish: Option<Publish>,
    #[serde(default)]
    pub evidence: Option<EvidenceCfg>,
}

/// Evidence package: baseline comparison, sensitivity reruns and the public evidence annex.
/// Requires an optimiser that reports through `crate::evidence`.
#[derive(Deserialize)]
pub struct EvidenceCfg {
    /// Exact multipliers applied to each declared parameter, one rerun per parameter and factor.
    #[serde(default = "default_factors")]
    pub factors: Vec<String>,
    /// Named what-if cases: several parameters multiplied together.
    #[serde(default)]
    pub scenarios: Vec<Scenario>,
    /// Key claims of the proposal with their evidence status.
    #[serde(default)]
    pub claims: Vec<Claim>,
    /// Implementation boundaries: what needs partners, permits, samples or field trials.
    #[serde(default)]
    pub boundaries: Vec<String>,
    /// Public annex (generated markdown + PDF); published with the proposal.
    #[serde(default)]
    pub annex: Option<ExtraDoc>,
}
fn default_factors() -> Vec<String> { vec!["4/5".into(), "6/5".into()] }

#[derive(Deserialize)]
pub struct Scenario { pub name: String, pub set: std::collections::BTreeMap<String, String> }

#[derive(Deserialize)]
pub struct Claim { pub claim: String, pub status: String, #[serde(default)] pub basis: String }

#[derive(Deserialize)]
pub struct Optimizer { pub example: String, #[serde(default)] pub args: Vec<String> }

#[derive(Deserialize)]
pub struct VerifySeq {
    pub name: String,
    pub sequence: String,
    /// Substring the recovered formula must contain (consistency check against the library law).
    #[serde(default)]
    pub expect: Option<String>,
    /// Optional minimum Fate grade (e.g. "CandidateLaw"). When declared, gate 5 also requires the real
    /// grade to reach it; the expect substring alone never certifies a law.
    #[serde(default)]
    pub min_grade: Option<String>,
}

#[derive(Deserialize)]
pub struct FitJob { pub name: String, pub data: String, #[serde(default = "default_grid")] pub grid: u32 }
fn default_grid() -> u32 { 40 }

#[derive(Deserialize)]
pub struct Publish {
    pub markdown: String,
    pub pdf: String,
    pub renderer: String,
    #[serde(default)]
    pub forbidden_terms: Vec<String>,
    /// Folder that receives a copy of the public PDF (e.g. a shared deliverables folder).
    #[serde(default)]
    pub collect_to: Option<String>,
    /// Further public documents (annexes) rendered and scanned the same way.
    #[serde(default)]
    pub extra: Vec<ExtraDoc>,
}

#[derive(Deserialize)]
pub struct ExtraDoc { pub markdown: String, pub pdf: String }

#[derive(Deserialize)]
struct LibFile { domain: String, formulas: Vec<LibFormula> }

#[derive(Deserialize)]
struct LibFormula {
    id: String,
    name: String,
    latex: String,
    #[serde(default)]
    variables: serde_json::Map<String, serde_json::Value>,
    source: String,
}

struct Stage { name: &'static str, ok: bool, detail: String }

fn root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")) }
fn resolve(p: &str) -> PathBuf {
    let q = Path::new(p);
    let joined = if q.is_absolute() { q.to_path_buf() } else { root().join(q) };
    let mut out = PathBuf::new();
    for c in joined.components() {
        match c { std::path::Component::ParentDir => { out.pop(); } std::path::Component::CurDir => {} other => out.push(other) }
    }
    out
}

fn cargo() -> String {
    if let Ok(c) = std::env::var("CARGO") { return c; }
    if let Ok(h) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        let p = Path::new(&h).join(".cargo").join("bin").join(if cfg!(windows) { "cargo.exe" } else { "cargo" });
        if p.exists() { return p.to_string_lossy().into_owned(); }
    }
    "cargo".into()
}

fn parse_epr_seq(s: &str) -> Result<Vec<EPR>, String> {
    s.split(',').map(str::trim).filter(|t| !t.is_empty()).map(|t| {
        if let Some((n, d)) = t.split_once('/') {
            let n: i128 = n.trim().parse().map_err(|_| format!("bad term {}", t))?;
            let d: i128 = d.trim().parse().map_err(|_| format!("bad term {}", t))?;
            if d == 0 { return Err(format!("zero denominator in {}", t)); }
            Ok(EPR::from_ratio(n, d))
        } else {
            t.parse::<i128>().map(EPR::from_i128).map_err(|_| format!("bad term {}", t))
        }
    }).collect()
}

fn surviving(status: &DiscoveryStatus) -> bool {
    matches!(status, DiscoveryStatus::CandidateLaw | DiscoveryStatus::StrongCandidate | DiscoveryStatus::GenuineDiscovery)
}

/// Stage 1: build the full knowledge base and register the industry libraries as verified laws.
fn build_kb(m: &Manifest, log: &mut String) -> Result<(KnowledgeBase, String), String> {
    let mut kb = KnowledgeBase::new();
    kb.initialize_fundamentals();
    let base_seq = kb.known_sequences.len();
    let mut oeis = OeisLoader::new();
    let n_bfiles = oeis.load_bfiles_from_dir(&root().join("data").join("oeis").to_string_lossy())?;
    let n_oeis_added = oeis.add_to_knowledge_base(&mut kb);
    let laws_before = kb.physical_laws.len();
    BlondleBundle::load_complete(&mut kb);
    let blondle_laws = kb.physical_laws.len() - laws_before;

    let mut lib_entries = 0usize;
    let mut not_computed_n = 0usize;
    let mut seen = std::collections::HashSet::new();
    for lib in &m.libraries {
        let path = resolve(lib);
        let text = fs::read_to_string(&path).map_err(|e| format!("library {}: {}", path.display(), e))?;
        let lf: LibFile = serde_json::from_str(&text).map_err(|e| format!("library {} schema: {}", path.display(), e))?;
        if lf.formulas.is_empty() { return Err(format!("library {} has no formulas", path.display())); }
        for f in lf.formulas {
            if f.latex.trim().is_empty() || f.source.trim().is_empty() {
                return Err(format!("library entry {} lacks latex or source", f.id));
            }
            if !seen.insert(f.id.clone()) { return Err(format!("duplicate library id {}", f.id)); }
            // Scope-only notes ("Not computed") must not enter the KB as Verified laws.
            let status = if compliance::source_not_computed(&f.source) {
                not_computed_n += 1;
                KnowledgeStatus::PendingReview
            } else {
                KnowledgeStatus::Verified
            };
            kb.physical_laws.push(PhysicalLaw {
                id: format!("industry::{}", f.id),
                name: f.name,
                domain: PhysicsDomain::Other(lf.domain.clone()),
                equation_tex: f.latex,
                description: format!("Industry library ({}) — {}", lf.domain, f.source),
                variables: f.variables.into_iter().map(|(k, v)| Variable {
                    symbol: k, name: v.as_str().unwrap_or_default().to_string(), unit: None }).collect(),
                source: f.source,
                status,
            });
            lib_entries += 1;
        }
    }
    let detail = format!(
        "fundamentals ({} known sequences) + OEIS b-files {} loaded / {} new sequences + Blondle complete ({} laws) + industry library {} entries from {} file(s) ({} not computed → PendingReview); KB total: {} sequences, {} laws, {} theorems",
        base_seq, n_bfiles, n_oeis_added, blondle_laws, lib_entries, m.libraries.len(), not_computed_n,
        kb.known_sequences.len(), kb.physical_laws.len(), kb.theorems.len());
    let _ = writeln!(log, "[1] {}", detail);
    Ok((kb, detail))
}

/// Cargo's target directory for this crate: CARGO_TARGET_DIR, else CARGO_BUILD_TARGET_DIR, else
/// <crate>/target. A relative value is relative to the crate root (the pipeline runs cargo there).
fn target_dir_from(cargo_target_dir: Option<String>, cargo_build_target_dir: Option<String>, crate_root: &Path) -> PathBuf {
    match cargo_target_dir.or(cargo_build_target_dir).filter(|s| !s.trim().is_empty()) {
        Some(d) => { let p = PathBuf::from(d); if p.is_absolute() { p } else { crate_root.join(p) } }
        None => crate_root.join("target"),
    }
}

fn target_dir() -> PathBuf {
    target_dir_from(std::env::var("CARGO_TARGET_DIR").ok(), std::env::var("CARGO_BUILD_TARGET_DIR").ok(), &root())
}

fn example_exe_in(target: &Path, example: &str) -> PathBuf {
    target.join("release").join("examples").join(format!("{}{}", example, std::env::consts::EXE_SUFFIX))
}

fn example_exe(m: &Manifest) -> PathBuf {
    example_exe_in(&target_dir(), &m.optimizer.example)
}

/// `EVIDENCE {json}` lines printed by an optimiser through `crate::evidence`.
#[derive(Default, Clone)]
struct Evidence { params: Vec<Value>, reference: Option<Value>, ranks: Vec<Value>, eliminated: Vec<Value>, baselines: Vec<Value> }
use serde_json::Value;

fn parse_evidence(stdout: &str) -> Evidence {
    let mut e = Evidence::default();
    for v in stdout.lines().filter_map(|l| l.strip_prefix("EVIDENCE ")).filter_map(|j| serde_json::from_str::<Value>(j).ok()) {
        match v["kind"].as_str() {
            Some("param") => e.params.push(v),
            Some("reference") => e.reference = Some(v),
            Some("rank") => e.ranks.push(v),
            Some("eliminated") => e.eliminated.push(v),
            Some("baseline") => e.baselines.push(v),
            _ => {}
        }
    }
    e
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn f(v: &Value, k: &str) -> Option<f64> { v[k].as_f64() }

/// Evidence accounting: every evaluated configuration is either feasible or eliminated for a reason.
fn evidence_partition(ev: &Evidence) -> Result<(), String> {
    let r = ev.reference.as_ref().ok_or("optimiser reported no reference case")?;
    let evaluated = r["evaluated"].as_u64().ok_or("reference missing evaluated count")?;
    let feasible = r["feasible"].as_u64().ok_or("reference missing feasible count")?;
    if feasible > evaluated {
        return Err(format!("evidence count contradiction: feasible {} > evaluated {}", feasible, evaluated));
    }
    let elim: u64 = ev.eliminated.iter().map(|e| e["count"].as_u64().unwrap_or(0)).sum();
    if evaluated != feasible.saturating_add(elim) {
        return Err(format!(
            "evidence count contradiction: evaluated {} != feasible {} + eliminated {} (partition broken)",
            evaluated, feasible, elim
        ));
    }
    Ok(())
}

/// Stage 3: current practice scored under the same model; the optimum must not be worse than any feasible baseline.
fn baseline_stage(ev: &Evidence) -> Result<String, String> {
    let r = ev.reference.as_ref().ok_or("optimiser reported no reference case")?;
    if r["decision"].is_null() { return Err("reference case has no feasible configuration".into()); }
    if ev.baselines.is_empty() { return Err("optimiser reported no baseline (current practice)".into()); }
    evidence_partition(ev)?;
    let unit = s(r, "unit");
    let mut parts = Vec::new();
    for b in &ev.baselines {
        if b["optimum_dominates"] != Value::Bool(true) {
            return Err(format!("baseline '{}' beats the reported optimum: the declared space misses a better option", s(b, "label")));
        }
        parts.push(match f(b, "value_f") {
            Some(v) => format!("{}: {:.2} {} (optimum better by {:.1} %)", s(b, "label"), v, unit, f(b, "improvement_f").unwrap_or(0.0) * 100.0),
            None => format!("{}: fails the requirement", s(b, "label")),
        });
    }
    Ok(format!("optimum {:.2} {} vs {} baseline(s): {}", f(r, "value_f").unwrap_or(f64::NAN), unit, ev.baselines.len(), parts.join("; ")))
}

struct SensRow { what: String, factor: String, decision: Option<String>, value: Option<f64>, failed: Option<String> }

/// Stage 4: rerun the reference case with each declared parameter scaled by each factor, and each named scenario.
fn sensitivity_stage(m: &Manifest, cfg: &EvidenceCfg, ev: &Evidence, out_dir: &Path) -> Result<(String, Vec<SensRow>), String> {
    let base = ev.reference.as_ref().ok_or("no reference case")?;
    let base_dec = s(base, "decision").to_string();
    let names: Vec<&str> = ev.params.iter().map(|p| s(p, "name")).collect();
    if names.is_empty() { return Err("optimiser declared no parameters".into()); }
    for sc in &cfg.scenarios {
        for k in sc.set.keys() {
            if !names.contains(&k.as_str()) { return Err(format!("scenario '{}' sets undeclared parameter '{}'", sc.name, k)); }
        }
    }
    let mut jobs: Vec<(String, String, String)> = Vec::new();
    for n in &names { for fac in &cfg.factors { jobs.push((n.to_string(), format!("×{}", fac), format!("{}={}", n, fac))); } }
    for sc in &cfg.scenarios {
        let set: Vec<String> = sc.set.iter().map(|(k, v)| format!("{}={}", k, v)).collect();
        jobs.push((format!("scenario: {}", sc.name), sc.set.iter().map(|(k, v)| format!("{} ×{}", k, v)).collect::<Vec<_>>().join(", "), set.join(";")));
    }
    let exe = example_exe(m);
    let mut rows = Vec::new();
    for (what, factor, env) in jobs {
        let o = Command::new(&exe).current_dir(root()).args(&m.optimizer.args)
            .env("SWIND_MODE", "reference").env("SWIND_PARAMS", &env)
            .env("SWIND_OUTPUT_DIR", out_dir.join("sensitivity_scratch")).output().map_err(|e| format!("run {}: {}", exe.display(), e))?;
        let row = if o.status.success() {
            let e = parse_evidence(&String::from_utf8_lossy(&o.stdout));
            let r = e.reference.ok_or_else(|| format!("rerun '{}' printed no reference case", env))?;
            SensRow { what, factor, decision: r["decision"].as_str().map(str::to_string), value: f(&r, "value_f"), failed: None }
        } else {
            let err = String::from_utf8_lossy(&o.stderr);
            let msg = err.lines().skip_while(|l| !l.contains("panicked")).nth(1).unwrap_or("non-zero exit").trim().to_string();
            SensRow { what, factor, decision: None, value: None, failed: Some(format!("data self-check rejected the perturbed input: {}", msg)) }
        };
        rows.push(row);
    }
    let single: Vec<&SensRow> = rows.iter().filter(|r| !r.what.starts_with("scenario:")).collect();
    let same = single.iter().filter(|r| r.decision.as_deref() == Some(base_dec.as_str())).count();
    let changed: Vec<String> = single.iter().filter(|r| r.failed.is_none() && r.decision.as_deref() != Some(base_dec.as_str()))
        .map(|r| format!("{} {}", r.what, r.factor)).collect();
    let d = format!("{} parameters × {:?}: optimum unchanged in {}/{} reruns{}; {} named scenario(s)",
        names.len(), cfg.factors, same, single.len(),
        if changed.is_empty() { String::new() } else { format!(" (changes under: {})", changed.join(", ")) }, cfg.scenarios.len());
    Ok((d, rows))
}

fn fnv64(s: &str) -> u64 { s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) }
fn md_cell(t: &str) -> String { t.replace('|', "/").replace('\n', " ") }

/// Stage 8: evidence.json + the public evidence annex (markdown; rendered by the publish stage).
fn evidence_stage(m: &Manifest, cfg: &EvidenceCfg, ev: &Evidence, sens: &[SensRow], opt_detail: &str, lib_lines: &[String], out: &Path) -> Result<String, String> {
    let r = ev.reference.as_ref().ok_or("no reference case")?;
    if ev.ranks.is_empty() { return Err("optimiser reported no ranked alternatives".into()); }
    let not_computed = library_not_computed_ids(m)?;
    let views: Vec<ClaimView<'_>> = cfg.claims.iter().map(|c| ClaimView {
        claim: &c.claim, status: &c.status, basis: &c.basis,
    }).collect();
    compliance::validate_claims(&views, &not_computed)?;
    let unit = s(r, "unit");
    let base_v = f(r, "value_f").unwrap_or(f64::NAN);
    let base_dec = s(r, "decision");
    let json = serde_json::json!({
        "project": m.project, "reference": r, "ranks": ev.ranks, "eliminated": ev.eliminated, "baselines": ev.baselines, "params": ev.params,
        "sensitivity": sens.iter().map(|x| serde_json::json!({"what": x.what, "factor": x.factor, "decision": x.decision, "value_f": x.value, "failed": x.failed})).collect::<Vec<_>>(),
        "optimisation": opt_detail,
        "libraries": lib_lines,
    });
    let json_s = serde_json::to_string_pretty(&json).unwrap_or_default();
    fs::write(out.join("evidence.json"), &json_s).map_err(|e| e.to_string())?;
    let fp = format!("{:016x}", fnv64(&json_s));

    let mut md = String::new();
    let _ = writeln!(md, "# Computational evidence annex — {}\n", m.title);
    let _ = writeln!(md, "This annex lets a reviewer check the decision computation behind the proposal: what was computed, from which inputs, which alternatives lost and why, how the result compares with current practice, and whether it survives changes in the assumptions.\n");
    let _ = writeln!(md, "## 1. What the computation proves, and what it does not\n");
    let _ = writeln!(md, "- **Proved:** every configuration in the declared design space was evaluated in exact rational arithmetic (no floating-point rounding), and the number evaluated equals the size of the declared space. Run record: {}.", md_cell(opt_detail));
    let _ = writeln!(md, "- **Therefore:** the optimum below is the best option *within the declared space, under the declared inputs*.");
    let _ = writeln!(md, "- **Not proved:** that the physical models, equipment performance figures and prices are right. They are listed in section 6 with their sources, tested in section 7, and classified in section 8.");
    let _ = writeln!(md, "- **Who did what:** the constraint model, design space and input values were written by the engineering team from the cited sources; the engine evaluates the whole space exactly, certifies completeness, runs the data self-checks and ranks the results.");
    if !lib_lines.is_empty() {
        let _ = writeln!(md, "- **Industry library:** the physical constants were read from the library file and bound into the model. The run stops if a constant is missing or disagrees with the model. Formulas whose source says Not computed stay PendingReview and must be acknowledged as PENDING data-checks — they are never treated as verified compliance. {}", lib_lines.join("; "));
    }
    let _ = writeln!(md);

    let _ = writeln!(md, "## 2. Reference case and optimum\n");
    let _ = writeln!(md, "| Item | Value |\n|---|---|");
    let _ = writeln!(md, "| Case | {} |", md_cell(s(r, "case")));
    let _ = writeln!(md, "| Objective (minimised) | {} ({}) |", s(r, "objective"), unit);
    let _ = writeln!(md, "| Configurations evaluated / feasible — reference case only (the whole declared space is in section 1) | {} / {} |", r["evaluated"], r["feasible"]);
    let _ = writeln!(md, "| Optimum | {} |", md_cell(base_dec));
    let _ = writeln!(md, "| Detail | {} |", md_cell(s(r, "detail")));
    let _ = writeln!(md, "| Objective value | {:.2} {} (exact {}) |\n", base_v, unit, s(r, "value"));

    let _ = writeln!(md, "## 3. Best alternatives\n\n| # | Configuration | {} | Gap to optimum | Detail |\n|---|---|---|---|---|", unit);
    for k in &ev.ranks {
        let _ = writeln!(md, "| {} | {} | {:.2} | {:+.1} % | {} |", k["position"], md_cell(s(k, "decision")), f(k, "value_f").unwrap_or(f64::NAN), f(k, "gap_f").unwrap_or(0.0) * 100.0, md_cell(s(k, "detail")));
    }
    let _ = writeln!(md, "\n## 4. Why the other configurations were rejected\n\n| Reason | Configurations |\n|---|---|");
    for e in &ev.eliminated { let _ = writeln!(md, "| {} | {} |", md_cell(s(e, "reason")), e["count"]); }

    let _ = writeln!(md, "\n## 5. Comparison with current practice (same model, same case)\n\n| Practice | Meets the requirement | {} | Optimum better by | Note |\n|---|---|---|---|---|", unit);
    for b in &ev.baselines {
        let feasible = b["feasible"] == Value::Bool(true);
        let _ = writeln!(md, "| {} | {} | {} | {} | {} |", md_cell(s(b, "label")), if feasible { "yes" } else { "no" },
            f(b, "value_f").map(|v| format!("{:.2}", v)).unwrap_or_else(|| "—".into()),
            f(b, "improvement_f").map(|v| format!("{:.1} %", v * 100.0)).unwrap_or_else(|| "not comparable (fails requirement)".into()),
            md_cell(s(b, "note")));
    }

    let _ = writeln!(md, "\n## 6. Declared inputs\n\n| Parameter | Value | Unit | Source / status |\n|---|---|---|---|");
    for p in &ev.params { let _ = writeln!(md, "| `{}` | {} | {} | {} |", s(p, "name"), s(p, "value"), md_cell(s(p, "unit")), md_cell(s(p, "source"))); }

    let single: Vec<&SensRow> = sens.iter().filter(|x| !x.what.starts_with("scenario:")).collect();
    let same = single.iter().filter(|x| x.decision.as_deref() == Some(base_dec)).count();
    let _ = writeln!(md, "\n## 7. Sensitivity: does the optimum survive changed assumptions?\n");
    let rejected = single.iter().filter(|x| x.failed.is_some()).count();
    let factors = cfg.factors.iter().map(|f| format!("×{}", f)).collect::<Vec<_>>().join(" and ");
    let _ = writeln!(md, "Each parameter of section 6 was scaled by {} one at a time and the reference case was recomputed exactly. **The optimum configuration is unchanged in {} of {} reruns; it changes in {}.** {}\n",
        factors, same, single.len(), single.len() - same - rejected,
        if rejected > 0 { format!("{} perturbation(s) were rejected by the data self-checks because the scaled value leaves its valid range (e.g. a probability above 1).", rejected) } else { String::new() });
    let _ = writeln!(md, "| Parameter | Factor | Optimum | {} | Change |\n|---|---|---|---|---|", unit);
    let row = |x: &SensRow| -> String {
        let dec = match (&x.failed, &x.decision) {
            (Some(e), _) => md_cell(e),
            (None, None) => "no feasible configuration".into(),
            (None, Some(d)) if d == base_dec => "unchanged".into(),
            (None, Some(d)) => format!("**changes to:** {}", md_cell(d)),
        };
        let v = x.value.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "—".into());
        let ch = x.value.map(|v| format!("{:+.1} %", (v - base_v) / base_v * 100.0)).unwrap_or_else(|| "—".into());
        format!("| {} | {} | {} | {} | {} |", md_cell(&x.what), x.factor, dec, v, ch)
    };
    for x in &single { let _ = writeln!(md, "{}", row(x)); }
    let scen: Vec<&SensRow> = sens.iter().filter(|x| x.what.starts_with("scenario:")).collect();
    if !scen.is_empty() {
        let _ = writeln!(md, "\n**Named scenarios**\n\n| Scenario | Parameters | Optimum | {} | Change |\n|---|---|---|---|---|", unit);
        for x in scen { let _ = writeln!(md, "{}", row(x).replacen("scenario: ", "", 1)); }
    }
    if !cfg.claims.is_empty() {
        let _ = writeln!(md, "\n## 8. Evidence status of the key claims\n\n| Claim | Status | Basis |\n|---|---|---|");
        for c in &cfg.claims { let _ = writeln!(md, "| {} | {} | {} |", md_cell(&c.claim), c.status, md_cell(&c.basis)); }
    }
    if !cfg.boundaries.is_empty() {
        let _ = writeln!(md, "\n## 9. Implementation boundaries\n");
        for b in &cfg.boundaries { let _ = writeln!(md, "- {}", b); }
    }
    let _ = writeln!(md, "\n---\nRun fingerprint `{}` (hash of the machine-readable evidence record, available on request with the full input set).", fp);
    fs::write(out.join("EVIDENCE.md"), &md).map_err(|e| e.to_string())?;
    if let Some(a) = &cfg.annex {
        let p = resolve(&a.markdown);
        fs::write(&p, &md).map_err(|e| format!("{}: {}", p.display(), e))?;
    }
    Ok(format!("evidence.json + EVIDENCE.md ({} inputs, {} ranked alternatives, {} rejection reasons, {} baselines, {} sensitivity reruns, {} claims); fingerprint {}",
        ev.params.len(), ev.ranks.len(), ev.eliminated.len(), ev.baselines.len(), sens.len(), cfg.claims.len(), fp))
}

/// Collect formula ids whose library source says Not computed (for honesty gates).
fn library_not_computed_ids(m: &Manifest) -> Result<Vec<String>, String> {
    let mut ids = Vec::new();
    for lib in &m.libraries {
        let path = resolve(lib);
        let text = fs::read_to_string(&path).map_err(|e| format!("library {}: {}", path.display(), e))?;
        let lf: LibFile = serde_json::from_str(&text).map_err(|e| format!("library {} schema: {}", path.display(), e))?;
        for f in lf.formulas {
            if compliance::source_not_computed(&f.source) {
                ids.push(f.id);
            }
        }
    }
    Ok(ids)
}

/// Stage 2: build and run the industry optimiser; gate on exit code, closure certificate and optimum.
fn run_optimizer(m: &Manifest, out: &Path) -> Result<(String, Vec<String>, String), String> {
    let b = Command::new(cargo()).current_dir(root())
        .args(["build", "--release", "--quiet", "--example", &m.optimizer.example])
        .output().map_err(|e| format!("cargo: {}", e))?;
    if !b.status.success() {
        return Err(format!("build of example {} failed:\n{}", m.optimizer.example, String::from_utf8_lossy(&b.stderr)));
    }
    let exe = example_exe(m);
    if !exe.exists() {
        return Err(format!("built example not found at {} (target dir {})", exe.display(), target_dir().display()));
    }
    // Optimisers write their own files under the manifest's declared output dir (crate::evidence::output_dir).
    let o = Command::new(&exe).current_dir(root()).args(&m.optimizer.args).env("SWIND_OUTPUT_DIR", out).output()
        .map_err(|e| format!("run {}: {}", exe.display(), e))?;
    let stdout = String::from_utf8_lossy(&o.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
    fs::write(out.join("optimizer_log.txt"), format!("{}\n--- stderr ---\n{}", stdout, stderr)).ok();
    if !o.status.success() { return Err(format!("optimiser exited with {} (data-check or closure assertion failed?)", o.status)); }
    let closure = stdout.lines().find(|l| l.starts_with("Closure:")).map(str::to_string)
        .ok_or("optimiser printed no closure certificate")?;
    let (ok_n, pending_n) = compliance::summarise_data_checks(&stdout)?;
    let not_computed = library_not_computed_ids(m)?;
    compliance::require_not_computed_ack(&stdout, &not_computed)?;
    let optima: Vec<String> = stdout.lines().filter(|l| !l.starts_with("EVIDENCE ") && (l.trim_start().starts_with("OPTIMUM") || l.contains("optimum "))).map(|l| l.trim().to_string()).collect();
    let space = stdout.lines().find(|l| l.starts_with("Exhaustive search")).unwrap_or("").to_string();
    if optima.is_empty() { return Err("optimiser reported no optimum".into()); }
    for lib in &m.libraries {
        let needle = format!("library-check: {}", lib);
        if !stdout.lines().any(|l| l.contains(&needle)) {
            return Err(format!("optimiser did not bind industry library {} (missing library-check)", lib));
        }
    }
    Ok((format!("{} | {} | {} data-check OK, {} PENDING (scope-only)", space, closure, ok_n, pending_n), optima, stdout))
}

struct VerifyRow {
    name: String,
    verified: String,
    grade: String,
    loop_status: String,
    full_status: String,
    formula: String,
    expect_ok: Option<bool>,
    grade_ok: Option<bool>,
    /// Voyager reverse-verify of Fate formula (required when expect is declared)
    reverse_ok: Option<bool>,
    min_grade: Option<String>,
    queued: Option<String>,
}

/// Rank of a Fate grade label (Debug form of DiscoveryStatus); higher is stronger. Known is not a law.
fn grade_rank(label: &str) -> Option<u8> {
    match label {
        "Known" => Some(0), "TrivialInterpolation" => Some(1), "DescriptiveOnly" => Some(2),
        "CandidateLaw" => Some(3), "StrongCandidate" => Some(4), "GenuineDiscovery" => Some(5),
        "none" => Some(0), _ => None,
    }
}

/// Gate 5. Checks per sequence:
/// - expectation: recovered Fate formula contains the declared substring;
/// - Voyager reverse-verify of that Fate formula (when expect is declared);
/// - grade: only when min_grade is declared.
/// Without min_grade the gate does NOT certify a law.
fn verification_gate(rows: &[VerifyRow]) -> (bool, String) {
    let bad_expect: Vec<&str> = rows.iter().filter(|r| r.expect_ok == Some(false)).map(|r| r.name.as_str()).collect();
    let bad_reverse: Vec<&str> = rows.iter().filter(|r| r.reverse_ok == Some(false)).map(|r| r.name.as_str()).collect();
    let bad_grade: Vec<String> = rows.iter().filter(|r| r.grade_ok == Some(false))
        .map(|r| format!("{} ({} < {})", r.name, r.grade, r.min_grade.clone().unwrap_or_default())).collect();
    let grades = rows.iter().map(|r| format!("{}={}", r.name, r.grade)).collect::<Vec<_>>().join(", ");
    let required = rows.iter().filter(|r| r.min_grade.is_some()).count();
    let d = format!(
        "{} sequence(s) × {{verified, self-loop, full}} + Voyager reverse-audit; expectation mismatches: {}; reverse-verify failures: {}; grade requirement: {}; Fate grades: {}",
        rows.len(),
        if bad_expect.is_empty() { "none".into() } else { bad_expect.join(", ") },
        if bad_reverse.is_empty() { "none".into() } else { bad_reverse.join(", ") },
        if required == 0 { "none declared — this gate checks formula consistency only and does not certify a law".to_string() }
        else if bad_grade.is_empty() { format!("{} declared, all met", required) } else { format!("{} declared, NOT met: {}", required, bad_grade.join(", ")) },
        if grades.is_empty() { "—".to_string() } else { grades });
    (bad_expect.is_empty() && bad_reverse.is_empty() && bad_grade.is_empty(), d)
}

/// Stage 3 + review track: all three Fate paths and the Voyager derivation documents per sequence.
fn verify(m: &Manifest, kb: &mut KnowledgeBase, out: &Path) -> Result<Vec<VerifyRow>, String> {
    let deriv_dir = out.join("derivations");
    let _ = fs::remove_dir_all(&deriv_dir);
    fs::create_dir_all(&deriv_dir).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    for v in &m.verify {
        let sig = parse_epr_seq(&v.sequence)?;
        if sig.len() < 2 { return Err(format!("{}: need at least 2 terms", v.name)); }

        let mut fate = Fate::new();
        let r = fate.explore_with_verification(&sig, kb);
        let formula = r.formula.clone().unwrap_or_default();
        let grade = r.discovery_assessment.as_ref().map(|a| format!("{:?}", a.discovery_status)).unwrap_or_else(|| "none".into());

        let mut fate_loop = Fate::new();
        let (lr, _hist, stats) = fate_loop.explore_with_self_loop(&sig, kb);
        let loop_status = format!("{:?} | {}{}", lr.status, stats.summary().replace('\n', " "), if stats.truly_exhausted { " | MYSTERY" } else { "" });

        let mut fate_full = Fate::new();
        let full = fate_full.full_exploration(&sig, kb);
        let full_status = format!("{:?} | Voyager: {} verified(in-sample)={} | Fate vs Voyager: {}{} | Space: {} | OEIS: {}",
            full.final_status, full.voyager_equation.clone().unwrap_or_else(|| "no equation".into()), full.voyager_verified,
            if full.formula_mismatch_warning() { "WARNING " } else { "" }, full.fate_voyager_note,
            full.space_hausdorff, full.oeis_match.clone().unwrap_or_else(|| "no match".into()));

        let vsig = SignalBuilder::from_string(&v.sequence)?.build();
        let mut cfg = ExperimentConfig::default();
        cfg.name = v.name.replace(' ', "_");
        cfg.output_dir = deriv_dir.to_string_lossy().into_owned();
        cfg.verbose = false;
        // Reuse Fate verified result — Voyager only reverse-audits / emits TeX
        let er = ExperimentRunner::new(cfg).run_with_result(vsig, &r);

        let mut queued = None;
        if let Some(a) = &r.discovery_assessment {
            // Queue on the graded result only (the engine's is_discovery label is not a grade).
            if surviving(&a.discovery_status) {
                let id = kb.add_discovery(formula.clone(), format!("pipeline {} / {}: {:?}", m.project, v.name, a.discovery_status),
                    r.derivation_steps.join("\n").chars().take(4000).collect());
                queued = Some(id);
            }
        }
        let expect_ok = v.expect.as_ref().map(|e| formula.contains(e.as_str()));
        // When expect is declared, Voyager reverse-verify of Fate formula must pass
        let reverse_ok = if v.expect.is_some() {
            Some(er.voyager_reverse_ok == Some(true))
        } else {
            None
        };
        let grade_ok = match &v.min_grade {
            None => None,
            Some(g) => match (grade_rank(&grade), grade_rank(g)) {
                (Some(have), Some(need)) => Some(have >= need),
                (_, None) => return Err(format!("{}: unknown min_grade {}", v.name, g)),
                (None, _) => Some(false),
            },
        };
        let mut detail = String::new();
        let _ = writeln!(detail, "# {}\n\nsequence: {}\n\n## verified\nstatus: {:?}\nformula: {}\ngrade: {}", v.name, v.sequence, r.status, formula, grade);
        if let Some(a) = &r.discovery_assessment {
            let _ = writeln!(detail, "verification: {}\nnon-triviality: {}\nconclusion: {}\nnegative evidence: {:?}", a.verification_desc, a.non_trivial_desc, a.conclusion, a.negative_evidence);
        }
        let _ = writeln!(detail, "\n## self-loop\n{}\n\n## full\n{}\n\n## Voyager reverse audit\nFate formula: {}\nFate grade: {}\nReverse OK: {:?}\nNote: {}\nEquation id: {}\n{}",
            loop_status, full_status,
            er.fate_formula.clone().unwrap_or_else(|| "(none)".into()),
            er.fate_grade.clone().unwrap_or_else(|| "(none)".into()),
            er.voyager_reverse_ok, er.voyager_audit_note, er.equation_id, er.formatted_trace.unwrap_or_default());
        fs::write(deriv_dir.join(format!("{}_fate.md", v.name.replace(' ', "_"))), detail).ok();

        rows.push(VerifyRow {
            name: v.name.clone(),
            verified: format!("{:?}", r.status),
            grade,
            loop_status,
            full_status,
            formula,
            expect_ok,
            grade_ok,
            reverse_ok,
            min_grade: v.min_grade.clone(),
            queued,
        });
    }
    Ok(rows)
}

/// Stage 4: exhaustive fits through the CLI's own `fit` implementation.
fn run_fits(m: &Manifest, out: &Path) -> Result<Vec<String>, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut res = Vec::new();
    for f in &m.fit {
        let out_json = out.join(format!("fit_{}.json", f.name.replace(' ', "_")));
        let o = Command::new(&exe).args(["fit", &resolve(&f.data).to_string_lossy(), "--grid", &f.grid.to_string(), "--top", "5", "--out", &out_json.to_string_lossy()])
            .output().map_err(|e| e.to_string())?;
        let s = String::from_utf8_lossy(&o.stdout).into_owned();
        fs::write(out.join(format!("fit_{}.log", f.name.replace(' ', "_"))), &s).ok();
        if !o.status.success() { return Err(format!("fit {} failed", f.name)); }
        let grade = s.lines().find(|l| l.contains("Grade")).unwrap_or("Grade: ?").trim().to_string();
        res.push(format!("{}: {}", f.name, grade));
    }
    Ok(res)
}

fn publish_doc(p: &Publish, markdown: &str, pdf: &str) -> Result<String, String> {
    let md = resolve(markdown);
    let pdf = resolve(pdf);
    let text = fs::read_to_string(&md).map_err(|e| format!("{}: {}", md.display(), e))?;
    let low = text.to_lowercase();
    for t in &p.forbidden_terms {
        if low.contains(&t.to_lowercase()) { return Err(format!("public document {} contains forbidden term '{}'", md.display(), t)); }
    }
    let o = Command::new("python").args([resolve(&p.renderer).to_string_lossy().as_ref(), md.to_string_lossy().as_ref(), pdf.to_string_lossy().as_ref()])
        .output().map_err(|e| format!("renderer: {}", e))?;
    if !o.status.success() { return Err(format!("renderer failed: {}", String::from_utf8_lossy(&o.stderr))); }
    let mut d = format!("{} (scan clean)", pdf.display());
    if let Some(dir) = &p.collect_to {
        let dir = resolve(dir);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let dst = dir.join(pdf.file_name().unwrap_or_default());
        fs::copy(&pdf, &dst).map_err(|e| format!("collect {}: {}", dst.display(), e))?;
        let _ = write!(d, " → {}", dst.display());
    }
    Ok(d)
}

fn publish(p: &Publish, annex: Option<&ExtraDoc>) -> Result<String, String> {
    let mut done = vec![publish_doc(p, &p.markdown, &p.pdf)?];
    for x in p.extra.iter().chain(annex) { done.push(publish_doc(p, &x.markdown, &x.pdf)?); }
    Ok(format!("{}; forbidden terms {:?}", done.join("; "), p.forbidden_terms))
}

/// Runs one manifest, or every `*.json` manifest in a directory (exit code = worst result).
pub fn run(path: &str) -> i32 {
    let p = Path::new(path);
    if !p.is_dir() { return run_one(path); }
    let mut manifests: Vec<PathBuf> = fs::read_dir(p).map(|rd| rd.flatten().map(|e| e.path())
        .filter(|x| x.extension().map_or(false, |e| e == "json")).collect()).unwrap_or_default();
    manifests.sort();
    let mut worst = 0;
    let mut summary = Vec::new();
    for m in &manifests {
        let code = run_one(&m.to_string_lossy());
        summary.push(format!("{} {}", if code == 0 { "PASS" } else { "FAIL" }, m.display()));
        worst = worst.max(code);
    }
    println!("\n== {} manifest(s):", manifests.len());
    for s in summary { println!("   {}", s); }
    worst
}

fn run_one(manifest_path: &str) -> i32 {
    let text = match fs::read_to_string(manifest_path) { Ok(t) => t, Err(e) => { eprintln!("manifest: {}", e); return 2; } };
    let m: Manifest = match serde_json::from_str(text.trim_start_matches('\u{feff}')) { Ok(m) => m, Err(e) => { eprintln!("manifest schema: {}", e); return 2; } };
    let out = resolve(&m.output_dir);
    if let Err(e) = fs::create_dir_all(&out) { eprintln!("output dir: {}", e); return 2; }
    println!("== S-wind pipeline: {} ({})\n   output: {}", m.title, m.project, out.display());

    let mut stages: Vec<Stage> = Vec::new();
    let mut log = String::new();
    let fail = |stages: &mut Vec<Stage>, name: &'static str, e: String| { println!("   ✗ {}: {}", name, e); stages.push(Stage { name, ok: false, detail: e }); };

    let mut kb = match build_kb(&m, &mut log) {
        Ok((kb, d)) => { println!("   ✓ knowledge base: {}", d); stages.push(Stage { name: "1 knowledge base", ok: true, detail: d }); kb }
        Err(e) => { fail(&mut stages, "1 knowledge base", e); return finish(&m, &out, &stages, &[], &[], &[], None); }
    };

    let (opt_detail, optima, opt_stdout) = match run_optimizer(&m, &out) {
        Ok((d, o, so)) => { println!("   ✓ optimisation: {}", d); stages.push(Stage { name: "2 optimisation", ok: true, detail: d.clone() }); (d, o, so) }
        Err(e) => { fail(&mut stages, "2 optimisation", e); return finish(&m, &out, &stages, &[], &[], &[], None); }
    };
    let ev = parse_evidence(&opt_stdout);

    let not_declared = |stages: &mut Vec<Stage>, name: &'static str, label: &str| {
        println!("   ✓ {}: no evidence section in the manifest", label);
        stages.push(Stage { name, ok: true, detail: "no evidence section in the manifest".into() });
    };
    let mut sens_rows: Vec<SensRow> = Vec::new();
    match &m.evidence {
        None => { not_declared(&mut stages, "3 baseline", "baseline"); not_declared(&mut stages, "4 sensitivity", "sensitivity"); }
        Some(cfg) => {
            match baseline_stage(&ev) {
                Ok(d) => { println!("   ✓ baseline: {}", d); stages.push(Stage { name: "3 baseline", ok: true, detail: d }); }
                Err(e) => fail(&mut stages, "3 baseline", e),
            }
            match sensitivity_stage(&m, cfg, &ev, &out) {
                Ok((d, rows)) => { println!("   ✓ sensitivity: {}", d); stages.push(Stage { name: "4 sensitivity", ok: true, detail: d }); sens_rows = rows; }
                Err(e) => fail(&mut stages, "4 sensitivity", e),
            }
        }
    }

    let rows = match verify(&m, &mut kb, &out) {
        Ok(rows) => {
            let (ok, d) = verification_gate(&rows);
            println!("   {} verification: {}", if ok { "✓" } else { "✗" }, d);
            stages.push(Stage { name: "5 verification", ok, detail: d });
            rows
        }
        Err(e) => { fail(&mut stages, "5 verification", e); Vec::new() }
    };

    let fits = if m.fit.is_empty() {
        println!("   ✓ fit: no empirical rows declared for this project");
        stages.push(Stage { name: "6 fit", ok: true, detail: "no empirical rows declared for this project".into() });
        Vec::new()
    } else {
        match run_fits(&m, &out) {
            Ok(f) => { println!("   ✓ fit: {}", f.join("; ")); stages.push(Stage { name: "6 fit", ok: true, detail: f.join("; ") }); f }
            Err(e) => { fail(&mut stages, "6 fit", e); Vec::new() }
        }
    };

    let kb_json = out.join("kb.json");
    let kb_tex = out.join("kb_export.tex");
    let pending = kb.get_pending_review().len();
    match storage::save_to_json(&kb, &kb_json.to_string_lossy()).and_then(|_| storage::export_to_tex_file(&kb, &kb_tex.to_string_lossy())) {
        Ok(()) => {
            let d = format!("{} pending review; KB -> {}; TeX -> {}", pending, kb_json.display(), kb_tex.display());
            println!("   ✓ review track: {}", d);
            stages.push(Stage { name: "7 review track", ok: true, detail: d });
        }
        Err(e) => fail(&mut stages, "7 review track", e),
    }

    match &m.evidence {
        None => not_declared(&mut stages, "8 evidence", "evidence"),
        Some(cfg) => {
            let lib_lines: Vec<String> = opt_stdout.lines().filter(|l| l.contains("library-check:")).map(|l| l.trim().to_string()).collect();
            match evidence_stage(&m, cfg, &ev, &sens_rows, &opt_detail, &lib_lines, &out) {
                Ok(d) => { println!("   ✓ evidence: {}", d); stages.push(Stage { name: "8 evidence", ok: true, detail: d }); }
                Err(e) => fail(&mut stages, "8 evidence", e),
            }
        }
    }

    let annex = m.evidence.as_ref().and_then(|c| c.annex.as_ref());
    let pub_detail = match &m.publish {
        None => None,
        Some(p) if stages.iter().all(|s| s.ok) => match publish(p, annex) {
            Ok(d) => { println!("   ✓ publish: {}", d); Some(Stage { name: "9 publish", ok: true, detail: d }) }
            Err(e) => { println!("   ✗ publish: {}", e); Some(Stage { name: "9 publish", ok: false, detail: e }) }
        },
        Some(_) => Some(Stage { name: "9 publish", ok: false, detail: "skipped: an earlier gate failed".into() }),
    };
    finish(&m, &out, &stages, &optima, &rows, &fits, pub_detail)
}

fn finish(m: &Manifest, out: &Path, stages: &[Stage], optima: &[String], rows: &[VerifyRow], fits: &[String], publish: Option<Stage>) -> i32 {
    let mut all: Vec<&Stage> = stages.iter().collect();
    if let Some(p) = &publish { all.push(p); }
    let ok = all.iter().all(|s| s.ok);
    let mut md = String::new();
    let _ = writeln!(md, "# Pipeline report — {}\n\nProject `{}` · result: **{}**\n", m.title, m.project, if ok { "PASS" } else { "FAIL" });
    let _ = writeln!(md, "| Stage | Gate | Detail |\n|---|---|---|");
    for s in &all { let _ = writeln!(md, "| {} | {} | {} |", s.name, if s.ok { "PASS" } else { "FAIL" }, s.detail.replace('|', "/")); }
    if !optima.is_empty() {
        let _ = writeln!(md, "\n## Optima (proven by exhaustion over the declared space)\n");
        for o in optima { let _ = writeln!(md, "- {}", o); }
    }
    if !rows.is_empty() {
        let _ = writeln!(md, "\n## Verification\n\nExpectation = Fate formula contains the declared substring. Voyager reverse = in-sample reverse-verify of that Fate formula (not a peer Formula). Grade requirement = manifest min_grade vs real Fate grade.\n\n| Sequence | Fate formula | Grade | Expectation | Voyager reverse | Grade requirement | Queued | Self-loop | Full |\n|---|---|---|---|---|---|---|---|---|");
        for r in rows {
            let _ = writeln!(md, "| {} | `{}` | {} | {} | {} | {} | {} | {} | {} |", r.name, r.formula, r.grade,
                match r.expect_ok { Some(true) => "match", Some(false) => "MISMATCH", None => "—" },
                match r.reverse_ok { Some(true) => "PASS", Some(false) => "FAIL", None => "—" },
                match (&r.min_grade, r.grade_ok) { (Some(g), Some(true)) => format!(">= {} met", g), (Some(g), _) => format!(">= {} NOT met", g), (None, _) => "none declared".to_string() },
                r.queued.clone().unwrap_or_else(|| "not queued".into()), r.loop_status.replace('|', "/"), r.full_status.replace('|', "/"));
        }
        let _ = writeln!(md, "\nVerified-path status per sequence: {}", rows.iter().map(|r| format!("{} = {}", r.name, r.verified)).collect::<Vec<_>>().join("; "));
    }
    if !fits.is_empty() { let _ = writeln!(md, "\n## Fits\n"); for f in fits { let _ = writeln!(md, "- {}", f); } }
    let _ = writeln!(md, "\n## Artifacts\n");
    if let Ok(rd) = fs::read_dir(out) {
        let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        for n in names { let _ = writeln!(md, "- `{}`", n); }
    }
    fs::write(out.join("PIPELINE_REPORT.md"), &md).ok();
    if let Some(p) = &m.publish {
        let report = out.join("PIPELINE_REPORT.md");
        let pdf = out.join("PIPELINE_REPORT.pdf");
        let rendered = Command::new("python")
            .args([resolve(&p.renderer).to_string_lossy().as_ref(), report.to_string_lossy().as_ref(), pdf.to_string_lossy().as_ref()])
            .output().map(|o| o.status.success()).unwrap_or(false);
        println!("   {} internal report PDF: {}", if rendered { "✓" } else { "✗" }, pdf.display());
    }
    let manifest = serde_json::json!({
        "project": m.project, "result": if ok { "PASS" } else { "FAIL" },
        "stages": all.iter().map(|s| serde_json::json!({"stage": s.name, "ok": s.ok, "detail": s.detail})).collect::<Vec<_>>(),
        "optima": optima,
    });
    fs::write(out.join("run_manifest.json"), serde_json::to_string_pretty(&manifest).unwrap_or_default()).ok();
    println!("== {} — report: {}", if ok { "PASS" } else { "FAIL" }, out.join("PIPELINE_REPORT.md").display());
    if ok { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, grade: &str, expect_ok: Option<bool>, min: Option<&str>) -> VerifyRow {
        let grade_ok = min.map(|g| grade_rank(grade).unwrap() >= grade_rank(g).unwrap());
        VerifyRow {
            name: name.into(), verified: String::new(), grade: grade.into(), loop_status: String::new(),
            full_status: String::new(), formula: "7·n+3".into(), expect_ok, grade_ok,
            reverse_ok: expect_ok.map(|_| true),
            min_grade: min.map(str::to_string), queued: None,
        }
    }

    // Regression (2026-12-17) issue 4: the substring check and the grade requirement are separate.
    #[test]
    fn gate5_substring_only_does_not_certify_a_law() {
        let (ok, d) = verification_gate(&[row("a", "DescriptiveOnly", Some(true), None)]);
        assert!(ok);
        assert!(d.contains("does not certify a law"), "{}", d);
        assert!(d.contains("a=DescriptiveOnly"), "{}", d);
    }

    #[test]
    fn gate5_min_grade_uses_the_real_grade() {
        let (ok, d) = verification_gate(&[row("a", "DescriptiveOnly", Some(true), Some("CandidateLaw"))]);
        assert!(!ok, "{}", d);
        assert!(d.contains("NOT met"), "{}", d);
        let (ok, _) = verification_gate(&[row("b", "StrongCandidate", Some(true), Some("CandidateLaw"))]);
        assert!(ok);
    }

    #[test]
    fn gate5_expect_mismatch_still_fails() {
        let (ok, _) = verification_gate(&[row("a", "StrongCandidate", Some(false), None)]);
        assert!(!ok);
    }

    #[test]
    fn verify_seq_min_grade_is_optional() {
        let v: VerifySeq = serde_json::from_str(r#"{"name":"x","sequence":"1,2,3","expect":"n"}"#).unwrap();
        assert!(v.min_grade.is_none());
        let v: VerifySeq = serde_json::from_str(r#"{"name":"x","sequence":"1,2,3","min_grade":"CandidateLaw"}"#).unwrap();
        assert_eq!(v.min_grade.as_deref(), Some("CandidateLaw"));
        assert!(grade_rank("CandidateLaw").is_some() && grade_rank("Bogus").is_none());
    }

    // Regression issue 6: the example path follows the real cargo target dir.
    #[test]
    fn target_dir_honours_cargo_target_dir() {
        let root = std::env::temp_dir().join("swind-root");
        assert_eq!(target_dir_from(None, None, &root), root.join("target"));
        assert_eq!(target_dir_from(Some("ct".into()), None, &root), root.join("ct"));
        assert_eq!(target_dir_from(None, Some("bt".into()), &root), root.join("bt"));
        let abs = std::env::temp_dir().join("swind-ct");
        assert_eq!(target_dir_from(Some(abs.to_string_lossy().into_owned()), Some("bt".into()), &root), abs);
        assert_eq!(target_dir_from(Some("  ".into()), None, &root), root.join("target"));
        let exe = example_exe_in(&abs, "industry_beam_optimize");
        assert_eq!(exe, abs.join("release").join("examples").join(format!("industry_beam_optimize{}", std::env::consts::EXE_SUFFIX)));
    }

    // Regression issues 7 and 9: no manifest uses an absolute output dir, and the YPF optimiser no longer
    // hardcodes a sibling folder outside the declared output dir.
    #[test]
    fn manifests_use_relative_output_dirs() {
        let dir = root().join("pipelines");
        let mut n = 0;
        for e in fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.extension().map_or(true, |x| x != "json") { continue; }
            let text = fs::read_to_string(&p).unwrap();
            let m: Manifest = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_else(|e| panic!("{}: {}", p.display(), e));
            let od = m.output_dir.replace('\\', "/");
            assert!(!Path::new(&m.output_dir).is_absolute() && !od.contains(":/") && !od.starts_with('/'), "{}: absolute output_dir {}", p.display(), m.output_dir);
            n += 1;
        }
        assert!(n > 0);
    }

    #[test]
    fn ypf_optimizer_writes_under_declared_output_dir() {
        let src = fs::read_to_string(root().join("examples").join("ypf_pipeline_cleaning_optimize.rs")).unwrap();
        assert!(!src.contains("../ypf-pipeline-cleaning/engine_out"), "hardcoded sibling output path is back");
        assert!(src.contains("ev::output_dir()"), "YPF optimiser must take its output dir from the pipeline / argument");
    }
}
