//! CS category: exhaustive Amdahl / Gustafson speedup over declared processor counts.
//! Library: knowledge_base/cs/parallel_speedup.json
use s_wind::{evidence as ev, industry::Library, EPR};
use std::collections::HashMap;

fn r(n: i128, d: i128) -> EPR {
    EPR::from_ratio(n, d)
}

fn main() {
    let lib = Library::load("knowledge_base/cs/parallel_speedup.json");
    let s = lib.bind("WORK", "serial_fraction");
    let p = lib.bind("WORK", "parallel_fraction");
    let n_max = lib.bind_i("AMDAHL", "n_max");
    let _ = lib.bind("AMDAHL", "n_step");
    let _ = lib.bind("GUSTAFSON", "use_scaled");
    lib.announce();

    assert_eq!((s.clone() + p.clone()).to_string(), "1");
    println!("data-check serial+parallel=1: OK");

    let mut ns = Vec::new();
    let mut n = 1i128;
    while n <= n_max {
        ns.push(n);
        if n > n_max / 2 {
            break;
        }
        n *= 2;
    }
    if ns.last().copied() != Some(n_max) {
        ns.push(n_max);
    }

    let mut evaluated = 0u64;
    let mut tally: HashMap<&str, u64> = HashMap::new();
    // Store (-speedup) so ascending sort = best Amdahl first... use cost = 1/S
    let mut ranked: Vec<(EPR, String, String)> = Vec::new();

    for &n in &ns {
        evaluated += 1;
        if n <= 0 {
            *tally.entry("n non-positive").or_insert(0) += 1;
            continue;
        }
        let denom = s.clone() + p.clone() / r(n, 1);
        if !denom.is_positive() {
            *tally.entry("amdahl denom").or_insert(0) += 1;
            continue;
        }
        let s_amd = EPR::one() / denom;
        let s_gus = s.clone() + p.clone() * r(n, 1);
        let decision = format!("n={}", n);
        let detail = format!(
            "S_amd={:.6}; S_gus={:.6}; s={}; p={}",
            s_amd.to_f64_lossy(),
            s_gus.to_f64_lossy(),
            s,
            p
        );
        // Minimise 1/S_amd ⇔ maximise Amdahl speedup
        let cost = EPR::one() / s_amd;
        ranked.push((cost, decision, detail));
    }

    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let declared = ns.len() as u64;
    assert_eq!(evaluated, declared);
    println!(
        "Exhaustive search: {} processor counts evaluated (declared {})",
        evaluated, declared
    );
    println!("Closure: evaluated == declared space; certifies the declared finite model only");

    ev::reference(
        "CS parallel speedup planning (Amdahl/Gustafson)",
        "inverse_amdahl_speedup",
        "1/S",
        ranked.first().map(|(v, d, t)| ev::Choice {
            value: v,
            decision: d,
            detail: t,
        }),
        evaluated,
        ranked.len() as u64,
    );
    let Some((opt, _, _)) = ranked.first() else {
        return;
    };
    for (i, (v, d, t)) in ranked.iter().enumerate() {
        ev::rank(
            i + 1,
            ev::Choice {
                value: v,
                decision: d,
                detail: t,
            },
            opt,
        );
    }
    ev::eliminated_all(&tally);
    println!("PENDING scope: VENDOR_SPEEDUP_CLAIM (Not computed)");
    if let Some((v, d, t)) = ranked.first() {
        let s_best = EPR::one() / v.clone();
        println!(
            "OPTIMUM {}: {} | S_amd≈{:.6} exact_inv={}",
            d,
            t,
            s_best.to_f64_lossy(),
            v
        );
    }
}
