//! Industry exhaustive optimization: identification-cascade design for materials
//! receipt and returns (YPF "Intelligent Materials Traceability and Logistics").
//! Industry library: knowledge_base/logistics/materials_traceability.json
//!   keying error 1-(299/300)^n, barcode field error 1/84,000, visual retrieval
//!   R@1 50 % / R@5 75 % open catalogue, 95 % order-restricted (85 % few-shot low case),
//!   cascade expectation E = sum P(route) e(route).
//! Exact EPR arithmetic for every error/time/capacity decision.
//! Handling times, hardware prices, dimension-check discrimination and volumes are
//! declared planning assumptions to be measured in pilot week 1. They are declared
//! through `s_wind::evidence::param` so the pipeline's sensitivity stage can perturb them.

use s_wind::evidence as ev;
use s_wind::industry::Library;
use s_wind::EPR;
use std::collections::HashMap;

fn r(n: i128, d: i128) -> EPR { EPR::from_ratio(n, d) }
fn x(v: &EPR) -> f64 { v.to_f64_lossy() }

#[derive(Clone, Copy, PartialEq, Debug)] enum Lab { Scan, Key }
#[derive(Clone, Copy, PartialEq, Debug)] enum Ctx { VisAccept, VisDim, HumanPick, Expert }
#[derive(Clone, Copy, PartialEq, Debug)] enum Open { VisTop5Human, VisTop1Accept, Expert }

const LABS: &[Lab] = &[Lab::Scan, Lab::Key];
const CTXS: &[Ctx] = &[Ctx::VisAccept, Ctx::VisDim, Ctx::HumanPick, Ctx::Expert];
const OPENS: &[Open] = &[Open::VisTop5Human, Open::VisTop1Accept, Open::Expert];
const STATIONS: &[i128] = &[1, 2, 3];

/// Declared planning assumptions (see module doc); all perturbable by the sensitivity stage.
struct P {
    r1: EPR, r5: EPR, e_pick: EPR, e_expert: EPR, t_expert: EPR, q_dim: EPR, miss_escalation: EPR,
    t_scan: EPR, t_key: EPR, t_vis: EPR, t_visdim: EPR, t_reject: EPR, t_pick: EPR, t_top5: EPR,
    scanner: EPR, vision: EPR, dim: EPR, tooling: EPR, budget: EPR, utilisation: EPR, scan_err: EPR,
}

impl P {
    fn declare(lib: &Library) -> P {
        let pa = "planning assumption, measured in pilot week 1";
        P {
            r1: ev::param("visual_recall_at_1_open", lib.bind("VISUAL_RETRIEVAL_ACCURACY", "r_at_1"), "-", "industry library VISUAL_RETRIEVAL_ACCURACY"),
            r5: ev::param("visual_recall_at_5_open", lib.bind("VISUAL_RETRIEVAL_ACCURACY", "r_at_5"), "-", "industry library VISUAL_RETRIEVAL_ACCURACY"),
            e_pick: ev::param("operator_pick_error", r(1, 100), "-", pa),
            e_expert: ev::param("storekeeper_search_error", r(2, 100), "-", pa),
            t_expert: ev::param_i("storekeeper_search_s", 180, "s/item", pa),
            q_dim: ev::param("dimension_check_rejection", r(4, 5), "-", "share of confusable wrong candidates rejected by dims/weight; planning assumption"),
            miss_escalation: ev::param("top5_miss_escalation", r(4, 5), "-", "planning assumption: operator detects and escalates a missing correct top-5 candidate; unrecognised misses are wrong identifications"),
            t_scan: ev::param_i("scan_s", 2, "s/item", pa),
            t_key: ev::param_i("keying_s", 10, "s/item", pa),
            t_vis: ev::param_i("vision_accept_s", 3, "s/item", pa),
            t_visdim: ev::param_i("vision_dimension_s", 8, "s/item", pa),
            t_reject: ev::param_i("dimension_reject_review_s", 20, "s/item", pa),
            t_pick: ev::param_i("order_list_pick_s", 20, "s/item", pa),
            t_top5: ev::param_i("top5_pick_s", 18, "s/item", pa),
            scanner: ev::param_i("scanner_usd", 300, "USD/station", "rugged 2D scanner, planning price"),
            vision: ev::param_i("vision_station_usd", 4500, "USD/station", "camera rig 2,500 + edge PC 2,000, planning price"),
            dim: ev::param_i("dimension_station_usd", 4000, "USD/station", "dimensioner + scale, planning price"),
            tooling: ev::param_i("fixed_integration_tooling_usd", 6000, "USD", "staging integration + enrolment tooling"),
            budget: ev::param_i("capex_budget_usd", 20000, "USD", "challenge pilot budget (upper bound for equipment + tooling)"),
            utilisation: ev::param("shift_utilisation", r(3, 4), "-", "8 h shift, planning assumption"),
            scan_err: lib.bind("BARCODE_SUBSTITUTION_ERROR", "field"),
        }
    }
}

struct Out { err: EPR, secs: EPR, auto: EPR }

#[allow(clippy::too_many_arguments)]
fn evaluate(p: &P, lab: Lab, ctx: Ctx, open: Open, has_dim: bool, p_l: &EPR, p_c: &EPR, acc_ctx: &EPR, key_err: &EPR) -> Result<Out, &'static str> {
    if ctx == Ctx::VisDim && !has_dim { return Err("vision + dimension check without a dimension station"); }
    let one = EPR::one;
    let (e1, t1, a1) = match lab { Lab::Scan => (p.scan_err.clone(), p.t_scan.clone(), one()), Lab::Key => (key_err.clone(), p.t_key.clone(), EPR::zero()) };
    let wrong = one() - acc_ctx.clone();
    let (e2, t2, a2) = match ctx {
        Ctx::VisAccept => (wrong.clone(), p.t_vis.clone(), one()),
        Ctx::VisDim => {
            let rej = wrong.clone() * p.q_dim.clone();
            (wrong.clone() * (one() - p.q_dim.clone()) + rej.clone() * p.e_pick.clone(),
             p.t_visdim.clone() + rej.clone() * p.t_reject.clone(), one() - rej)
        }
        Ctx::HumanPick => (p.e_pick.clone(), p.t_pick.clone(), EPR::zero()),
        Ctx::Expert => (p.e_expert.clone(), p.t_expert.clone(), EPR::zero()),
    };
    let (e3, t3, a3) = match open {
        Open::VisTop5Human => (p.r5.clone() * p.e_pick.clone() + (one() - p.r5.clone()) *
                               (p.miss_escalation.clone() * p.e_expert.clone() + (one() - p.miss_escalation.clone())),
                               p.t_top5.clone() + (one() - p.r5.clone()) * p.miss_escalation.clone() * p.t_expert.clone(), EPR::zero()),
        Open::VisTop1Accept => (one() - p.r1.clone(), p.t_vis.clone(), one()),
        Open::Expert => (p.e_expert.clone(), p.t_expert.clone(), EPR::zero()),
    };
    let w1 = p_l.clone();
    let w2 = (one() - p_l.clone()) * p_c.clone();
    let w3 = (one() - p_l.clone()) * (one() - p_c.clone());
    Ok(Out {
        err: w1.clone() * e1 + w2.clone() * e2 + w3.clone() * e3,
        secs: w1.clone() * t1 + w2.clone() * t2 + w3.clone() * t3,
        auto: w1 * a1 + w2 * a2 + w3 * a3,
    })
}

fn capex(p: &P, lab: Lab, ctx: Ctx, open: Open, has_dim: bool, stations: i128) -> EPR {
    let vision = matches!(ctx, Ctx::VisAccept | Ctx::VisDim) || matches!(open, Open::VisTop5Human | Open::VisTop1Accept);
    let mut per = EPR::zero();
    if lab == Lab::Scan { per = per + p.scanner.clone(); }
    if vision { per = per + p.vision.clone(); }
    if has_dim { per = per + p.dim.clone(); }
    p.tooling.clone() + r(stations, 1) * per
}

/// Full feasibility test of one configuration in one scenario.
#[allow(clippy::too_many_arguments)]
fn check(p: &P, lab: Lab, ctx: Ctx, open: Open, has_dim: bool, st: i128, p_l: &EPR, p_c: &EPR, acc: &EPR, key_err: &EPR,
         e_max: &EPR, vol: i128, shift: &EPR) -> Result<(Out, EPR), &'static str> {
    let o = evaluate(p, lab, ctx, open, has_dim, p_l, p_c, acc, key_err)?;
    let cap = capex(p, lab, ctx, open, has_dim, st);
    if cap > p.budget { return Err("equipment + tooling above the capex budget"); }
    if o.err > *e_max { return Err("expected identification error above E_max"); }
    if o.secs.clone() * r(vol, 1) > shift.clone() * r(st, 1) { return Err("daily volume exceeds station shift capacity"); }
    Ok((o, cap))
}

fn label(lab: Lab, ctx: Ctx, open: Open, has_dim: bool, st: i128) -> String {
    format!("{:?}/{:?}/{:?} dim={} stations={}", lab, ctx, open, has_dim, st)
}

fn main() {
    let lib = Library::load("knowledge_base/logistics/materials_traceability.json");
    let p = P::declare(&lib);
    let p_char = lib.bind("KEYING_ERROR_PER_CODE", "p_char");
    let n_code = lib.bind_i("KEYING_ERROR_PER_CODE", "code_length");
    let scan_spec = lib.bind("BARCODE_SUBSTITUTION_ERROR", "spec");
    let restricted = lib.bind("VISUAL_RETRIEVAL_ACCURACY", "restricted");
    let few_shot = lib.bind("VISUAL_RETRIEVAL_ACCURACY", "few_shot_low");
    lib.announce();
    // library self-checks
    let key_err = EPR::one() - (EPR::one() - p_char).pow(n_code as u32);
    println!("data-check keying error, 12-char code: {:.4} (= 1-(299/300)^12, exact {}): OK", x(&key_err), key_err);
    assert!(key_err > r(1, 300) && key_err < r(12, 300), "keying error must lie between per-char and union bound");
    assert!(p.scan_err > scan_spec, "field scan error must exceed spec error");
    assert!(p.r1 < p.r5 && p.r5 < restricted && few_shot <= restricted, "retrieval accuracies must be ordered R@1 < R@5 < restricted");
    println!("data-check accuracy ordering: OK");
    for (n, v) in [("operator_pick_error", &p.e_pick), ("storekeeper_search_error", &p.e_expert), ("dimension_check_rejection", &p.q_dim), ("top5_miss_escalation", &p.miss_escalation), ("shift_utilisation", &p.utilisation)] {
        assert!(*v >= EPR::zero() && *v <= EPR::one(), "{} must be a probability in [0, 1]", n);
    }
    let shift = r(8 * 3600, 1) * p.utilisation.clone();

    if !ev::reference_only() { full_sweep(&p, &key_err, &shift); }
    reference_case(&p, &key_err, &shift);
}

fn full_sweep(p: &P, key_err: &EPR, shift: &EPR) {
    let p_ls = [r(3, 10), r(1, 2), r(7, 10)];
    let p_cs = [r(1, 2), r(9, 10)];
    let accs = [r(85, 100), r(95, 100)];
    let e_maxs = [r(1, 100), r(1, 200), r(1, 500)];
    let volumes: [i128; 2] = [300, 1000]; // receipt + return lines per day

    let declared = (LABS.len() * CTXS.len() * OPENS.len() * 2 * STATIONS.len() * p_ls.len() * p_cs.len() * accs.len() * e_maxs.len() * volumes.len()) as u64;
    let mut evaluated = 0u64;
    let mut infeasible_scenarios: Vec<String> = Vec::new();
    let mut table: Vec<String> = Vec::new();
    let mut wins: std::collections::BTreeMap<String, u32> = Default::default();

    for p_l in &p_ls { for p_c in &p_cs { for acc in &accs { for e_max in &e_maxs { for &vol in &volumes {
        let mut feas: Vec<(EPR, EPR, EPR, EPR, String)> = Vec::new();
        for &lab in LABS { for &ctx in CTXS { for &open in OPENS { for has_dim in [false, true] { for &st in STATIONS {
            evaluated += 1;
            let Ok((o, cap)) = check(p, lab, ctx, open, has_dim, st, p_l, p_c, acc, key_err, e_max, vol, shift) else { continue };
            feas.push((o.secs, o.err, o.auto, cap, label(lab, ctx, open, has_dim, st)));
        }}}}}
        let tag = format!("labelled {:.0}% | context {:.0}% | vision-in-context {:.0}% | E_max {} | {} lines/day",
            x(p_l) * 100.0, x(p_c) * 100.0, x(acc) * 100.0, e_max, vol);
        if feas.is_empty() { infeasible_scenarios.push(tag); continue; }
        feas.sort_by(|a, b| a.0.cmp(&b.0).then(a.3.cmp(&b.3)));
        let b = &feas[0];
        let policy = b.4.split(" stations").next().unwrap().to_string();
        *wins.entry(policy).or_default() += 1;
        table.push(format!("{} -> {} | {:.1} s/item, err {:.4}, auto {:.0}%, capex {:.0} ({} feasible)", tag, b.4, x(&b.0), x(&b.1), x(&b.2) * 100.0, x(&b.3), feas.len()));
    }}}}}

    println!("\nExhaustive search: {} configurations evaluated (declared {})", evaluated, declared);
    assert_eq!(evaluated, declared, "closure failed");
    println!("Closure: evaluated == declared space  ✓\n");
    println!("Optimum per scenario (min seconds/item s.t. error <= E_max, capex <= {:.0} USD, shift capacity):", x(&p.budget));
    for t in &table { println!("  {}", t); }
    println!("\nWinning policies (lab/context/open, dimension check) across {} feasible scenarios:", table.len());
    for (k, v) in &wins { println!("  {:>3}  {}", v, k); }
    println!("\nScenarios with NO feasible policy: {}", infeasible_scenarios.len());
    for s in &infeasible_scenarios { println!("  {}", s); }
}

/// Reference case: 50 % labelled, 90 % with order context, 95 % in-context vision, E_max 1/100, 1000 lines/day.
fn reference_case(p: &P, key_err: &EPR, shift: &EPR) {
    let (p_l, p_c, acc, e_max, vol) = (r(1, 2), r(9, 10), r(95, 100), r(1, 100), 1000);
    let mut evaluated = 0u64;
    let mut tally: HashMap<&'static str, u64> = HashMap::new();
    let mut feas: Vec<(EPR, EPR, String, String)> = Vec::new();
    for &lab in LABS { for &ctx in CTXS { for &open in OPENS { for has_dim in [false, true] { for &st in STATIONS {
        evaluated += 1;
        match check(p, lab, ctx, open, has_dim, st, &p_l, &p_c, &acc, key_err, &e_max, vol, shift) {
            Ok((o, cap)) => feas.push((o.secs, cap.clone(), label(lab, ctx, open, has_dim, st),
                format!("err {:.5}, auto {:.1}%, capex {:.0} USD", x(&o.err), x(&o.auto) * 100.0, x(&cap)))),
            Err(why) => *tally.entry(why).or_default() += 1,
        }
    }}}}}
    feas.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let case = "50 % of items labelled, 90 % with order context, 95 % in-context vision accuracy, E_max 1/100, 1,000 lines/day";
    ev::reference(case, "handling time per item", "s/item", feas.first().map(|(s, _, d, t)| ev::Choice { value: s, decision: d, detail: t }), evaluated, feas.len() as u64);
    let Some((opt, _, d, t)) = feas.first().cloned() else { return };
    for (i, (s, _, dd, tt)) in feas.iter().enumerate() { ev::rank(i + 1, ev::Choice { value: s, decision: dd, detail: tt }, &opt); }
    ev::eliminated_all(&tally);
    for (lab, ctx, open, lbl) in [
        (Lab::Key, Ctx::Expert, Open::Expert, "current practice: manual keying + storekeeper catalogue search"),
        (Lab::Scan, Ctx::Expert, Open::Expert, "barcode scan + storekeeper catalogue search"),
        (Lab::Scan, Ctx::HumanPick, Open::Expert, "barcode scan + operator picks from the order list (no vision)"),
    ] {
        let mut best: Option<(EPR, String)> = None;
        let mut why: Vec<&str> = Vec::new();
        for &st in STATIONS {
            match check(p, lab, ctx, open, false, st, &p_l, &p_c, &acc, key_err, &e_max, vol, shift) {
                Ok((o, cap)) => if best.is_none() { best = Some((o.secs.clone(), format!("{} stations | err {:.5} | capex {:.0} USD", st, x(&o.err), x(&cap)))); },
                Err(w) => if !why.contains(&w) { why.push(w) },
            }
        }
        match best {
            Some((s, note)) => ev::baseline(lbl, Some(&s), &opt, &note),
            None => {
                let o = evaluate(p, lab, ctx, open, false, &p_l, &p_c, &acc, key_err).ok();
                let detail = o.map(|o| format!(" ({:.1} s/item, err {:.5})", x(&o.secs), x(&o.err))).unwrap_or_default();
                ev::baseline(lbl, None, &opt, &format!("{}{}", why.join("; "), detail));
            }
        }
    }
    println!("\nOPTIMUM reference case (proven by exhaustion over the declared space): {} | {} @ {:.2} s/item, exact = {}", d, t, x(&opt), opt);
}
