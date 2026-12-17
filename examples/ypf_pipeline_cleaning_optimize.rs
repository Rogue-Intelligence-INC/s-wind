//! Industry exhaustive optimization: cleaning plan selection for short, non-piggable
//! oil & gas lines (YPF "Innovative Pipeline Cleaning Solutions").
//! Industry library: knowledge_base/engineering/pipeline_cleaning.json
//!   ASME B36.10M pipe data, ASME B16.5 flange ratings, ice-pig force balance
//!   dp = 4*tau*Lp/D, shear thresholds (400 Pa wax / 200 Pa sand), methane hydrate
//!   equilibrium, foam pig speed window, ice volume rule, water-use rule.
//! All feasibility decisions and rankings use EPR exact rational arithmetic.
//! pi is the declared rational 355/113 (|error| < 3e-7).
//! Unit prices are declared planning assumptions (USD 2026), to be replaced by
//! operator rates during the POC. They are declared through `s_wind::evidence::param`
//! so the pipeline's sensitivity stage can perturb them.

use s_wind::evidence as ev;
use s_wind::industry::Library;
use s_wind::EPR;
use std::collections::HashMap;
use std::fmt::Write as _;

fn r(n: i128, d: i128) -> EPR { EPR::from_ratio(n, d) }
fn x(v: &EPR) -> f64 { v.to_f64_lossy() }
fn emax(a: EPR, b: EPR) -> EPR { if a >= b { a } else { b } }
fn emin(a: EPR, b: EPR) -> EPR { if a <= b { a } else { b } }

// ASME B36.10M STD wall: (NPS, OD mm x100, t mm x100, published ID mm x100)
// (NPS, OD mm×100, wall mm×100, ID mm×100) — ID is exact OD−2t to match library identities.
const PIPES: &[(i128, i128, i128, i128)] = &[
    (4, 11430, 602, 10226),
    (6, 16830, 711, 15408),
    (8, 21910, 818, 20274),
    (10, 27300, 927, 25446),
    (12, 32380, 953, 30474),
    (16, 40640, 953, 38734),
];
const LENGTHS_M: &[i128] = &[100, 250, 500, 1000];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Dep { SoftWax, HardWax, Sand, Sludge, Residue, Scale, BariumScale }
const DEPOSIT_CASES: &[(&str, &[Dep])] = &[
    ("soft paraffin", &[Dep::SoftWax]),
    ("aged hard paraffin", &[Dep::HardWax]),
    ("sand/sediment", &[Dep::Sand]),
    ("sludge", &[Dep::Sludge]),
    ("hydrocarbon residue", &[Dep::Residue]),
    ("CaCO3 scale (assumed compatible treatment)", &[Dep::Scale]),
    ("BaSO4 scale (no validated treatment)", &[Dep::BariumScale]),
    ("mixed wax+sand+residue", &[Dep::SoftWax, Dep::Sand, Dep::Residue]),
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum St { Ice, Foam, Solvent, Flush, HotOil, Acid }
const PLANS: &[(&str, &[St])] = &[
    ("ice slurry pig", &[St::Ice]),
    ("foam pig train", &[St::Foam]),
    ("solvent soak + flush", &[St::Solvent]),
    ("high-velocity water flush", &[St::Flush]),
    ("hot oil circulation", &[St::HotOil]),
    ("solvent soak -> ice slurry pig", &[St::Solvent, St::Ice]),
    ("solvent soak -> foam pig train", &[St::Solvent, St::Foam]),
    ("hot oil -> foam pig train", &[St::HotOil, St::Foam]),
    ("acid/chelant soak -> ice slurry pig", &[St::Acid, St::Ice]),
    ("acid/chelant soak -> foam pig train", &[St::Acid, St::Foam]),
];
/// Methods YPF uses today (challenge statement): flushing, chemicals, conventional pigging.
const CURRENT_PRACTICE: &[(&str, &str)] = &[
    ("high-velocity water flush", "current practice: high-volume flushing"),
    ("solvent soak + flush", "current practice: chemical cleaning"),
    ("foam pig train", "current practice: conventional (foam) pigging"),
    ("solvent soak -> foam pig train", "current practice: chemicals followed by pigging"),
];

// pump options: (m3/h, USD/day)
const PUMPS: &[(i128, i128)] = &[(30, 600), (100, 1200), (400, 3000)];
// temporary connection class: (class, rating bar x10 @38C Group 1.1, premium USD)
const CLASSES: &[(i128, i128, i128)] = &[(150, 196, 0), (300, 511, 1500)];
const ICE_RUNS: &[i128] = &[1, 2, 4];
const DOWNTIME_USD_H: &[i128] = &[0, 250, 1000];

#[derive(Clone, Copy, PartialEq)]
enum Svc { Liquid, Gas }

/// Declared planning assumptions (see module doc); all perturbable by the sensitivity stage.
struct P {
    ice_usd_t: EPR, ice_mob: EPR, foam_mob: EPR, foam_pig_usd_in: EPR, solvent_usd_m3: EPR, solvent_fixed: EPR,
    flush_fixed: EPR, hot_oil_usd_day: EPR, acid_usd_m3: EPR, acid_fixed: EPR, water_usd_m3: EPR, waste_usd_m3: EPR,
    pump_rate: EPR, tau_wax: EPR, tau_other: EPR, trip: EPR, back_pa: EPR,
    ice_div: EPR, water_per_pipe: EPR, foam_vmin: EPR, foam_vmax: EPR, friction_f: EPR,
}

impl P {
    fn declare(lib: &Library) -> P {
        let a = "planning assumption, USD 2026";
        P {
            ice_usd_t: ev::param_i("ice_usd_per_t", 120, "USD/t", "planning assumption (delivered flake/slurry ice)"),
            ice_mob: ev::param_i("ice_skid_mobilisation_usd", 8000, "USD", a),
            foam_mob: ev::param_i("foam_train_mobilisation_usd", 3000, "USD", a),
            foam_pig_usd_in: ev::param_i("foam_pig_usd_per_inch", 25, "USD/inch per pig", a),
            solvent_usd_m3: ev::param_i("solvent_usd_per_m3", 1200, "USD/m3", a),
            solvent_fixed: ev::param_i("solvent_job_fixed_usd", 2000, "USD", a),
            flush_fixed: ev::param_i("flush_job_fixed_usd", 1000, "USD", a),
            hot_oil_usd_day: ev::param_i("hot_oil_unit_usd_per_day", 2500, "USD/day", a),
            acid_usd_m3: ev::param_i("acid_chelant_usd_per_m3", 600, "USD/m3", a),
            acid_fixed: ev::param_i("acid_job_fixed_usd", 2500, "USD", a),
            water_usd_m3: ev::param_i("water_usd_per_m3", 3, "USD/m3", a),
            waste_usd_m3: ev::param_i("waste_disposal_usd_per_m3", 20, "USD/m3", a),
            pump_rate: ev::param_i("pump_day_rate_factor", 1, "x table rate", "pump table 600/1200/3000 USD/day"),
            tau_wax: ev::param("ice_shear_soft_wax_pa", lib.bind("ICE_PIG_SHEAR_REQUIREMENT", "tau_soft_wax_pa"), "Pa", "industry library ICE_PIG_SHEAR_REQUIREMENT"),
            tau_other: ev::param("ice_shear_sand_sludge_pa", lib.bind("ICE_PIG_SHEAR_REQUIREMENT", "tau_sand_pa"), "Pa", "industry library ICE_PIG_SHEAR_REQUIREMENT"),
            trip: ev::param("pump_trip_fraction_of_rating", r(4, 5), "-", "operating rule: trip at 80 % of connection rating"),
            back_pa: ev::param_i("outlet_back_pressure_pa", 100000, "Pa", "operating rule: 1 bar"),
            friction_f: ev::param("carrier_darcy_friction_factor", r(3, 100), "-", "planning assumption for carrier-flow pressure allowance; not a validated slurry pressure model"),
            ice_div: lib.bind("ICE_VOLUME_RULE", "pipe_volumes_per_ice"),
            water_per_pipe: lib.bind("ICE_PIG_WATER_USE", "water_per_pipe"),
            foam_vmin: lib.bind("FOAM_PIG_SPEED", "v_min_m_s"),
            foam_vmax: lib.bind("FOAM_PIG_SPEED", "v_max_m_s"),
        }
    }
}

struct Eval { cost: EPR, hours: EPR, water: EPR, waste: EPR, dp_ratio: EPR }

fn removes(st: St, d: Dep, prior: &[St]) -> bool {
    let pre_dissolved = prior.iter().any(|p| *p == St::Acid);
    match st {
        St::Ice => matches!(d, Dep::SoftWax | Dep::Sand | Dep::Sludge | Dep::Residue) || (d == Dep::Scale && pre_dissolved),
        St::Foam => matches!(d, Dep::Sand | Dep::Sludge | Dep::Residue) || (d == Dep::Scale && pre_dissolved),
        St::Solvent => matches!(d, Dep::SoftWax | Dep::HardWax | Dep::Residue | Dep::Sludge),
        St::Flush => matches!(d, Dep::Sand | Dep::Sludge),
        St::HotOil => matches!(d, Dep::SoftWax | Dep::HardWax | Dep::Residue),
        St::Acid => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn evaluate(p: &P, plan: &[St], deps: &[Dep], svc: Svc, di_mm: &EPR, len: &EPR, pump: (i128, i128),
            class: (i128, i128, i128), runs: i128, h_rate: i128, pi: &EPR) -> Result<Eval, &'static str> {
    let di = di_mm.clone() / r(1000, 1);
    let area = pi.clone() * di.clone() * di.clone() / r(4, 1);
    let vol = area.clone() * len.clone();
    let q = r(pump.0, 3600); // m3/s
    let v_pump = q.clone() / area.clone();
    let rating_pa = r(class.1, 10) * r(100000, 1);

    let mut remaining: Vec<Dep> = deps.to_vec();
    let mut hours = r(2, 1); // isolation + connection
    let mut cost = r(class.2, 1);
    let mut water = EPR::zero();
    let mut waste = EPR::zero();
    let mut dp_ratio = EPR::zero();
    let mut wets_line = false;

    for (i, st) in plan.iter().enumerate() {
        let prior = &plan[..i];
        if *st == St::Foam && remaining.contains(&Dep::SoftWax) { return Err("foam pig with soft wax present (wax-plug risk)"); }
        if *st == St::HotOil && svc == Svc::Gas { return Err("hot oil not applicable in gas service"); }
        match st {
            St::Ice => {
                wets_line = true;
                let v = emin(v_pump.clone(), r(3, 2));
                if v < r(1, 4) { return Err("ice plug velocity below 0.25 m/s (pump too small)"); }
                let tau = if remaining.contains(&Dep::SoftWax) { p.tau_wax.clone() } else { p.tau_other.clone() };
                let lp = len.clone() / (p.ice_div.clone() * r(runs, 1));
                let carrier_dp = p.friction_f.clone() * len.clone() / di.clone() * r(1000, 1) * v.clone() * v.clone() / r(2, 1);
                let dp = r(4, 1) * tau * lp / di.clone() + carrier_dp + p.back_pa.clone();
                if dp > p.trip.clone() * rating_pa.clone() { return Err("ice plug pressure above pump-trip limit of the connection"); }
                dp_ratio = emax(dp_ratio, dp / rating_pa.clone());
                hours = hours + r(runs, 1) * (len.clone() / v / r(3600, 1) + r(1, 2)) + r(2, 1);
                let ice_t = vol.clone() / r(6, 1) * r(1, 2) * r(917, 1000);
                cost = cost + p.ice_mob.clone() + ice_t * p.ice_usd_t.clone();
                water = water + p.water_per_pipe.clone() * vol.clone();
                waste = waste + p.water_per_pipe.clone() * vol.clone();
            }
            St::Foam => {
                let v = emin(v_pump.clone(), p.foam_vmax.clone());
                if v < p.foam_vmin { return Err("foam pig velocity below the library minimum"); }
                hours = hours + r(1, 1) + r(3, 1) * (len.clone() / v / r(3600, 1) + r(1, 2));
                let nps_in = di_mm.clone() / r(254, 10);
                cost = cost + p.foam_mob.clone() + r(3, 1) * p.foam_pig_usd_in.clone() * nps_in;
                waste = waste + vol.clone() / r(10, 1);
            }
            St::Solvent => {
                let soak = if remaining.contains(&Dep::HardWax) { r(24, 1) } else { r(12, 1) };
                hours = hours + vol.clone() * r(3, 1) / q.clone() / r(3600, 1) + soak;
                cost = cost + p.solvent_fixed.clone() + vol.clone() * p.solvent_usd_m3.clone() + vol.clone() * r(300, 1);
                water = water + r(2, 1) * vol.clone();
                waste = waste + r(3, 1) * vol.clone();
                wets_line = true;
            }
            St::Flush => {
                let need = if remaining.contains(&Dep::Sand) { r(1, 1) } else { r(1, 2) };
                if v_pump < need { return Err("flush velocity below sediment lift threshold"); }
                hours = hours + r(3, 1) * vol.clone() / q.clone() / r(3600, 1);
                cost = cost + p.flush_fixed.clone();
                water = water + r(3, 1) * vol.clone();
                waste = waste + r(3, 1) * vol.clone();
                wets_line = true;
            }
            St::HotOil => {
                // thermal reach: T(L) = Ta + (T0-Ta) e^{-a}, a = U*pi*D*L/(m*cp); e^{-a} >= 1-a gives a
                // sufficient exact test. T0=90 C, Ta=15 C, T(L) >= 35 C (> WAT 28.2 C + margin),
                // U=3 W/m2K buried bare steel, m*cp = 850 kg/m3 * 20 m3/h * 2000 J/kgK.
                let mcp = r(850 * 20 * 2000, 3600);
                let a = r(3, 1) * pi.clone() * di.clone() * len.clone() / mcp;
                let t_end = r(15, 1) + r(75, 1) * (EPR::one() - a);
                if t_end < r(35, 1) { return Err("hot oil cools below 35 C before the line end"); }
                let t = r(2, 1) * vol.clone() / r(20, 1) + r(4, 1); // 20 m3/h hot-oil unit
                cost = cost + p.hot_oil_usd_day.clone() * emax(t.clone(), r(24, 1)) / r(24, 1);
                hours = hours + t;
            }
            St::Acid => {
                hours = hours + vol.clone() * r(3, 1) / q.clone() / r(3600, 1) + r(24, 1);
                cost = cost + p.acid_fixed.clone() + vol.clone() * p.acid_usd_m3.clone() + vol.clone() * r(200, 1);
                water = water + r(2, 1) * vol.clone();
                waste = waste + r(3, 1) * vol.clone();
                wets_line = true;
            }
        }
        remaining.retain(|d| !removes(*st, *d, prior));
    }
    if !remaining.is_empty() { return Err("method sequence leaves a deposit in the line"); }
    if svc == Svc::Gas && wets_line {
        // A pure-methane equilibrium point and a fixed drying allowance cannot establish
        // safety for an unknown hydrocarbon mixture. No wet gas plan is released.
        return Err("wet gas service blocked: composition-specific hydrate and isolation/drying review missing");
    }
    cost = cost + p.pump_rate.clone() * r(pump.1, 1) * emax(hours.clone(), r(24, 1)) / r(24, 1);
    cost = cost + water.clone() * p.water_usd_m3.clone() + waste.clone() * p.waste_usd_m3.clone();
    cost = cost + r(h_rate, 1) * hours.clone();
    Ok(Eval { cost, hours, water, waste, dp_ratio })
}

fn main() {
    let pi = r(355, 113);
    let lib = Library::load("knowledge_base/engineering/pipeline_cleaning.json");
    let p = P::declare(&lib);
    for (nps, od, t, id) in PIPES {
        assert_eq!(*od, lib.bind_i("PIPE_INTERNAL_VOLUME", &format!("nps{}_od_mm_x100", nps)), "pipe OD");
        assert_eq!(*t, lib.bind_i("PIPE_INTERNAL_VOLUME", &format!("nps{}_t_mm_x100", nps)), "pipe wall");
        assert_eq!(*id, lib.bind_i("PIPE_INTERNAL_VOLUME", &format!("nps{}_id_mm_x100", nps)), "pipe ID");
    }
    assert_eq!(CLASSES[0].1, lib.bind_i("ASME_B16_5_RATING", "class150_bar_x10"));
    assert_eq!(CLASSES[1].1, lib.bind_i("ASME_B16_5_RATING", "class300_bar_x10"));
    assert_eq!(lib.bind_i("ASME_B16_5_RATING", "class600_bar_x10"), 1021, "Class 600 is recorded in the library and is not a declared option");
    let wat_c = lib.bind("WAX_APPEARANCE_VACA_MUERTA", "wat_c_x10") / r(10, 1);
    assert!(r(35, 1) > wat_c, "hot-oil delivery temperature must stay above the library wax appearance temperature");
    // hydrate table monotonic in T (library self-check) — bind before announce (complete-bind gate)
    let hyd = [
        (lib.bind_i("METHANE_HYDRATE_EQUILIBRIUM", "t1_k_x100"), lib.bind_i("METHANE_HYDRATE_EQUILIBRIUM", "p1_mpa_x100")),
        (lib.bind_i("METHANE_HYDRATE_EQUILIBRIUM", "t2_k_x100"), lib.bind_i("METHANE_HYDRATE_EQUILIBRIUM", "p2_mpa_x100")),
        (lib.bind_i("METHANE_HYDRATE_EQUILIBRIUM", "t3_k_x100"), lib.bind_i("METHANE_HYDRATE_EQUILIBRIUM", "p3_mpa_x100")),
    ];
    assert!(hyd.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1), "hydrate table not monotonic");
    lib.announce();

    // data self-consistency: ID = OD - 2t must match the published ID within 0.1 %
    for (nps, od, t, id) in PIPES {
        let calc = r(od - 2 * t, 100);
        let dev = (calc.clone() - r(*id, 100)).abs() / r(*id, 100);
        println!("data-check NPS {}: ID calc {:.2} mm vs table {:.2} mm, dev {:.4}%: OK", nps, x(&calc), *id as f64 / 100.0, x(&dev) * 100.0);
        assert!(dev <= r(1, 1000), "pipe table inconsistent at NPS {}", nps);
    }
    // flange ratings monotonic
    assert!(CLASSES.windows(2).all(|w| w[0].1 < w[1].1));
    println!("data-check hydrate & ASME B16.5 tables: OK");
    assert!(p.trip > EPR::zero() && p.trip <= EPR::one(), "pump trip must lie within the connection rating");
    assert!(p.friction_f >= EPR::zero(), "carrier friction factor must be nonnegative");

    if !ev::reference_only() { full_sweep(&p, &pi); }
    reference_case(&p, &pi);
}

fn full_sweep(p: &P, pi: &EPR) {
    let services = [(Svc::Liquid, "liquid"), (Svc::Gas, "gas")];
    let space = (PLANS.len() * PUMPS.len() * CLASSES.len() * ICE_RUNS.len() * PIPES.len() * LENGTHS_M.len()
        * DEPOSIT_CASES.len() * services.len() * DOWNTIME_USD_H.len()) as u64;

    let mut evaluated = 0u64;
    let mut feasible_n = 0u64;
    let mut csv = String::from("nps,length_m,deposit,service,downtime_usd_h,best_plan,pump_m3h,class,ice_runs,cost_usd,hours,water_m3,waste_m3,dp_over_rating,feasible_configs\n");
    let mut no_solution: Vec<String> = Vec::new();
    let mut plan_wins = vec![0u32; PLANS.len()];
    let mut showcase: Vec<String> = Vec::new();

    for (nps, od, t, _) in PIPES {
        let di_mm = r(od - 2 * t, 100);
        for &l in LENGTHS_M {
            let len = r(l, 1);
            for (dname, deps) in DEPOSIT_CASES {
                for (svc, sname) in &services {
                    for &h in DOWNTIME_USD_H {
                        let mut best: Option<(EPR, usize, usize, usize, i128, Eval)> = None;
                        let mut ranked: Vec<(EPR, String)> = Vec::new();
                        let mut nfeas = 0u32;
                        for (pi_idx, (pname, plan)) in PLANS.iter().enumerate() {
                            for (pu, pump) in PUMPS.iter().enumerate() {
                                for (ci, class) in CLASSES.iter().enumerate() {
                                    for &runs in ICE_RUNS {
                                        evaluated += 1;
                                        if let Ok(e) = evaluate(p, plan, deps, *svc, &di_mm, &len, *pump, *class, runs, h, pi) {
                                            nfeas += 1;
                                            feasible_n += 1;
                                            let uses_ice = plan.contains(&St::Ice);
                                            if !uses_ice && runs != 1 { continue; } // runs only matter for ice
                                            ranked.push((e.cost.clone(), format!("{} | pump {} m3/h | class {} | ice runs {}", pname, pump.0, class.0, runs)));
                                            let better = match &best { None => true, Some(b) => e.cost < b.0 };
                                            if better { best = Some((e.cost.clone(), pi_idx, pu, ci, runs, e)); }
                                        }
                                    }
                                }
                            }
                        }
                        match best {
                            None => no_solution.push(format!("NPS {} L={} m {} {} (H={})", nps, l, dname, sname, h)),
                            Some((c, pl, pu, ci, runs, e)) => {
                                plan_wins[pl] += 1;
                                let _ = writeln!(csv, "{},{},{},{},{},{},{},{},{},{:.0},{:.2},{:.2},{:.2},{:.3},{}",
                                    nps, l, dname, sname, h, PLANS[pl].0, PUMPS[pu].0, CLASSES[ci].0, runs,
                                    x(&c), x(&e.hours), x(&e.water), x(&e.waste), x(&e.dp_ratio), nfeas);
                                if h == 250 && *svc == Svc::Liquid && (l == 1000) && (*nps == 4 || *nps == 16) && (*dname == "soft paraffin" || *dname == "mixed wax+sand+residue") {
                                    ranked.sort_by(|a, b| a.0.cmp(&b.0));
                                    let mut s = format!("\nCase NPS {} L={} m, {}, {} service, downtime {} USD/h — {} feasible configs; top 5:", nps, l, dname, sname, h, nfeas);
                                    for (i, (cc, d)) in ranked.iter().take(5).enumerate() {
                                        let _ = write!(s, "\n  #{} {:>9.0} USD  {}", i + 1, x(cc), d);
                                    }
                                    showcase.push(s);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    println!("\nExhaustive search: {} configurations evaluated (declared space {}), {} feasible", evaluated, space, feasible_n);
    assert_eq!(evaluated, space, "closure failed: not every configuration was evaluated");
    println!("Closure: evaluated == declared space  ✓");

    for s in &showcase { println!("{}", s); }

    println!("\nWinning plan frequency over all {} cases:", DEPOSIT_CASES.len() * PIPES.len() * LENGTHS_M.len() * 2 * DOWNTIME_USD_H.len());
    for (i, (n, _)) in PLANS.iter().enumerate() { if plan_wins[i] > 0 { println!("  {:>4}  {}", plan_wins[i], n); } }

    println!("\nCases with NO feasible plan in the declared space: {}", no_solution.len());
    for s in no_solution.iter().take(12) { println!("  {}", s); }

    // closed-form boundary from the library: max single-plug length vs flange class, soft wax
    println!("\nPlug-only analytical pressure boundary, NOT an operating limit (excludes carrier friction; soft wax tau={} Pa, back pressure {} bar, ice/pipe = 1/6, assumed trip {}):",
        p.tau_wax, x(&p.back_pa) / 1e5, p.trip);
    for (nps, od, t, _) in PIPES {
        let di = r(od - 2 * t, 100000);
        let mut line = format!("  NPS {:>2}:", nps);
        for (cls, rating, _) in CLASSES {
            let budget = p.trip.clone() * r(*rating, 10) * r(100000, 1) - p.back_pa.clone();
            let lmax = p.ice_div.clone() * budget * di.clone() / (r(4, 1) * p.tau_wax.clone());
            let _ = write!(line, "  class {} -> L_max {:>7.0} m per run", cls, x(&lmax));
        }
        println!("{}", line);
    }

    // Output dir: --out-dir <path>, else SWIND_OUTPUT_DIR (swind pipeline sets it to the manifest's declared
    // output dir), else a folder inside this repository's target/ (never a sibling project folder).
    let out = ev::output_dir().unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("ypf_pipeline_cleaning_engine_out"));
    std::fs::create_dir_all(&out).expect("create output dir");
    std::fs::write(out.join("best_plan_per_case.csv"), &csv).expect("write csv");
    println!("\nWrote {}", out.join("best_plan_per_case.csv").display());
}

/// Reference case 8" x 500 m, mixed deposit, liquid service, downtime 250 USD/h:
/// optimum, top 5, elimination reasons and current-practice baselines.
fn reference_case(p: &P, pi: &EPR) {
    let di_mm = r(21910 - 2 * 818, 100);
    let deps = DEPOSIT_CASES.iter().find(|(n, _)| *n == "mixed wax+sand+residue").unwrap().1;
    let len = r(500, 1);
    let mut evaluated = 0u64;
    let mut tally: HashMap<&'static str, u64> = HashMap::new();
    let mut ranked: Vec<(EPR, String, String)> = Vec::new();
    let mut best_by_plan: HashMap<&str, (EPR, String)> = HashMap::new();
    let mut reasons_by_plan: HashMap<&str, Vec<&'static str>> = HashMap::new();
    for (pname, plan) in PLANS { for pump in PUMPS { for class in CLASSES { for &runs in ICE_RUNS {
        evaluated += 1;
        match evaluate(p, plan, deps, Svc::Liquid, &di_mm, &len, *pump, *class, runs, 250, pi) {
            Ok(e) => {
                let uses_ice = plan.contains(&St::Ice);
                if !uses_ice && runs != 1 { continue; }
                let runs_s = if uses_ice { format!(" | ice runs {}", runs) } else { String::new() };
                let d = format!("{} | pump {} m3/h | class {}{}", pname, pump.0, class.0, runs_s);
                let detail = format!("{:.1} h, water {:.1} m3, waste {:.1} m3", x(&e.hours), x(&e.water), x(&e.waste));
                if best_by_plan.get(pname).map_or(true, |b| e.cost < b.0) { best_by_plan.insert(pname, (e.cost.clone(), format!("{} | {}", d, detail))); }
                ranked.push((e.cost, d, detail));
            }
            Err(why) => {
                *tally.entry(why).or_default() += 1;
                let v = reasons_by_plan.entry(pname).or_default();
                if !v.contains(&why) { v.push(why); }
            }
        }
    }}}}
    ranked.sort_by(|a, b| a.0.cmp(&b.0));
    let case = "8\" x 500 m line, mixed wax+sand+residue, liquid service, downtime 250 USD/h";
    let feasible = evaluated - tally.values().sum::<u64>();
    ev::reference(case, "total job cost", "USD", ranked.first().map(|(c, d, t)| ev::Choice { value: c, decision: d, detail: t }), evaluated, feasible);
    let Some((opt, d, _)) = ranked.first().cloned() else { return };
    for (i, (c, dd, t)) in ranked.iter().enumerate() { ev::rank(i + 1, ev::Choice { value: c, decision: dd, detail: t }, &opt); }
    ev::eliminated_all(&tally);
    for (plan, label) in CURRENT_PRACTICE {
        match best_by_plan.get(plan) {
            Some((c, dd)) => ev::baseline(label, Some(c), &opt, dd),
            None => ev::baseline(label, None, &opt, &reasons_by_plan.get(plan).map(|v| v.join("; ")).unwrap_or_default()),
        }
    }
    println!("\nOPTIMUM reference case 8\" x 500 m mixed deposit (proven by exhaustion over the declared space): {} @ {:.0} USD, exact = {}", d, x(&opt), opt);
}
