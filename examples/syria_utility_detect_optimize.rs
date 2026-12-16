//! Industry exhaustive optimization: detection kit selection for hidden underground
//! utilities in Syrian urban corridors (UNDP challenge, cross-sections A/B/C).
//! Industry library: knowledge_base/geophysics/utility_detection.json
//!   GPR v = c/sqrt(er), alpha = 1.69 sigma/sqrt(er), d_max = min(d_antenna, B/(2 alpha)),
//!   lambda = v/f; RD8200 accuracy +/-5 % depth; sonde 6.1 m; gyro 0.03 % of run;
//!   acoustic PE locator <=1.2 m, +/-0.6 m, no depth; PAS 128 quality levels; RTK GNSS.
//! Soil permittivities are chosen as perfect squares so sqrt(er) stays exact (EPR).
//! Equipment prices are sourced list prices where available; productivity, crew cost,
//! depreciation and the usable GPR budget are declared planning assumptions, declared
//! through `s_wind::evidence::param` so the pipeline's sensitivity stage can perturb them.

use s_wind::evidence as ev;
use s_wind::industry::Library;
use s_wind::EPR;
use std::collections::HashMap;
use std::fmt::Write as _;

fn r(n: i128, d: i128) -> EPR { EPR::from_ratio(n, d) }
fn x(v: &EPR) -> f64 { v.to_f64_lossy() }
fn emin(a: EPR, b: EPR) -> EPR { if a <= b { a } else { b } }

struct Soil { name: &'static str, sqrt_er: i128, sigma_ms_m: i128 }
const SOILS: &[Soil] = &[
    Soil { name: "S1 dry calcareous/gypsic loam (er 9, 5 mS/m)", sqrt_er: 3, sigma_ms_m: 5 },
    Soil { name: "S2 moist loam / mixed fill (er 16, 20 mS/m)", sqrt_er: 4, sigma_ms_m: 20 },
    Soil { name: "S3 saline irrigated Euphrates alluvium (er 25, 100 mS/m)", sqrt_er: 5, sigma_ms_m: 100 },
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum M { Em, Sonde, Gpr, Array, Acoustic, Gyro }
const OPTIONAL: &[M] = &[M::Em, M::Sonde, M::Gpr, M::Array, M::Acoustic, M::Gyro];

fn name(m: M) -> &'static str {
    match m {
        M::Em => "EM locator+Tx", M::Sonde => "sonde+flexrod", M::Gpr => "GPR 350HS cart",
        M::Array => "GPR array", M::Acoustic => "acoustic PE locator", M::Gyro => "gyro in-pipe mapper",
    }
}

/// Declared prices and planning figures (see module doc); all perturbable by the sensitivity stage.
struct P { capex: [EPR; 6], km_day: [EPR; 6], gnss: EPR, crew: EPR, b_db: EPR, b_array_db: EPR, annual_rate: EPR, iso_days: EPR, field_tools: EPR, qa_km: EPR, gpr_horizontal: EPR }

impl P {
    fn declare() -> P {
        let pa = "planning assumption";
        P {
            capex: [
                ev::param_i("capex_em_locator_usd", 5600, "USD", "legacy package planning input; no current delivered quote"),
                ev::param_i("capex_sonde_flexrod_usd", 1800, "USD", "legacy sonde/rod allowance; exact unit and delivered quote unverified"),
                ev::param_i("capex_gpr_cart_usd", 28000, "USD", "legacy radar cart allowance, not a confirmed quote"),
                ev::param_i("capex_gpr_array_usd", 80785, "USD", "legacy radar array allowance, not a confirmed quote"),
                ev::param_i("capex_acoustic_usd", 10000, "USD", "declared (no public list price found)"),
                ev::param_i("capex_gyro_mapper_usd", 149900, "USD", "legacy gyro allowance, not a confirmed delivered quote"),
            ],
            km_day: [
                ev::param_i("km_per_day_em", 1, "km/crew-day", pa),
                ev::param("km_per_day_sonde", r(1, 2), "km/crew-day", pa),
                ev::param("km_per_day_gpr_cart", r(1, 2), "km/crew-day", pa),
                ev::param_i("km_per_day_gpr_array", 2, "km/crew-day", pa),
                ev::param_i("km_per_day_acoustic", 1, "km/crew-day", pa),
                ev::param_i("km_per_day_gyro", 1, "km/crew-day", pa),
            ],
            gnss: ev::param_i("capex_rtk_gnss_usd", 2 * 2999, "USD", "legacy RTK pair allowance; availability and delivered quote unverified"),
            field_tools: ev::param_i("tablet_and_conductivity_probe_usd", 2300, "USD", "planning allowances: tablet 800 + conductivity/moisture probe 1500; not vendor quotes"),
            qa_km: ev::param_i("verification_allowance_usd_per_km", 200, "USD/km", "planning allowance only; local survey verification, access, excavation and clearance quotes required"),
            gpr_horizontal: ev::param("gpr_horizontal_error_m", r(1, 4), "m", "planning assumption; vertical wavelength resolution is not a horizontal location accuracy certificate"),
            crew: ev::param_i("crew_usd_per_day", 200, "USD/day", "local crew cost, planning assumption"),
            b_db: ev::param_i("gpr_cart_budget_db", 50, "dB", "usable two-way budget, single-channel cart (declared)"),
            b_array_db: ev::param_i("gpr_array_budget_db", 70, "dB", "planning assumption: array budget 1.4x cart; not validated in field"),
            annual_rate: ev::param("capex_annual_rate", r(3, 10), "1/yr", "5-year straight-line depreciation + 10 %/yr maintenance"),
            iso_days: ev::param("isolation_coordination_days_per_km", r(1, 2), "crew-day/km", "scheduled isolation of mains, planning assumption"),
        }
    }
    fn i(m: M) -> usize { OPTIONAL.iter().position(|o| *o == m).unwrap() }
}

#[derive(Clone, Copy, PartialEq)]
enum T { Sewer, Water, Fiber, Power, Telecom }
const TARGETS: &[(T, &str)] = &[(T::Sewer, "sewer 1.0-1.2 m"), (T::Water, "water main"), (T::Fiber, "fibre bundle"),
    (T::Power, "power duct bank"), (T::Telecom, "telecom ducts")];

struct Scn { soil: usize, active: bool, water_metal: bool, sewer_depth: i128, accessible: bool }

fn depth_of(t: T, s: &Scn) -> EPR {
    match t { T::Sewer => r(s.sewer_depth, 1), T::Water | T::Fiber => r(18, 10), T::Power | T::Telecom => r(8, 10) }
}

/// Returns (horizontal error m, Some(depth error ratio) or None if no depth).
fn locate(p: &P, m: M, t: T, s: &Scn, iso: bool) -> Option<(EPR, Option<EPR>)> {
    let d = depth_of(t, s);
    let soil = &SOILS[s.soil];
    let pipe_open = !s.active || iso; // main may be isolated for in-pipe tools
    match m {
        M::Em => {
            let metallic = matches!(t, T::Power | T::Telecom) || (t == T::Water && s.water_metal);
            if !metallic || d > phys().em_dmax.clone() { return None; }
            Some((d * phys().em_err.clone(), Some(phys().em_err.clone())))
        }
        M::Sonde => {
            if !s.accessible { return None; }
            let access = match t { T::Sewer | T::Fiber | T::Telecom => true, T::Water => pipe_open, T::Power => false };
            if !access || d > phys().sonde_dmax.clone() { return None; }
            Some((d * phys().em_err.clone(), Some(phys().em_err.clone())))
        }
        M::Gpr | M::Array => {
            let (budget, cap, f_ghz) = if m == M::Gpr { (p.b_db.clone(), r(55, 10), r(35, 100)) } else { (p.b_array_db.clone(), r(7, 1), r(6, 10)) };
            let alpha = phys().alpha.clone() * r(soil.sigma_ms_m, soil.sqrt_er);
            let dmax = emin(cap, budget / (r(2, 1) * alpha));
            if d > dmax { return None; }
            let contrast = match t {
                T::Water => s.water_metal || s.active, // empty plastic main: weak contrast, not credited
                T::Sewer => !s.water_metal,           // section B: metallic main directly above shadows the sewer
                _ => true,
            };
            if !contrast { return None; }
            let _vertical_resolution = phys().c.clone() / r(soil.sqrt_er, 1) / f_ghz / r(4, 1);
            Some((p.gpr_horizontal.clone(), Some(r(10, 100))))
        }
        M::Acoustic => {
            if t != T::Water || s.water_metal || !s.active || d > phys().acoustic_dmax.clone() { return None; }
            Some((phys().acoustic_h.clone(), None))
        }
        M::Gyro => {
            if !s.accessible { return None; }
            let access = match t { T::Sewer => true, T::Water => pipe_open, _ => false };
            if !access { return None; }
            let h = phys().gyro_frac.clone() * phys().gyro_run.clone() + phys().gyro_floor.clone();
            // The library quotes horizontal run-length accuracy, not a vertical guarantee.
            Some((h, None))
        }
    }
}

// Internal geometric buckets only — NOT an assigned PAS 128 / ASCE 38 quality level.
// Depth-bearing grades (4/3 ≈ B1/B2-like) require a declared depth error; methods that
// return None for depth (e.g. gyro run-length XY only) cannot meet those buckets.
// grade: 4 ≈ B1-like, 3 ≈ B2-like, 2 ≈ B3-like (horizontal only), 1 = meter-level XY, 0 = fail
fn grade(e: &(EPR, Option<EPR>)) -> u8 {
    let (h, dz) = e;
    match dz {
        Some(z) if *h <= phys().b1_h.clone() && *z <= phys().b1_z.clone() => 4,
        Some(z) if *h <= phys().b2_h.clone() && *z <= phys().b2_z.clone() => 3,
        _ if *h <= phys().b3_h.clone() => 2,
        _ if *h <= r(1, 1) => 1,
        _ => 0,
    }
}

fn scn_label(s: &Scn) -> String {
    format!("{} {} {} main, sewer {} m", &SOILS[s.soil].name[..2], if s.active { "active" } else { "inactive" }, if s.water_metal { "metal" } else { "plastic" }, s.sewer_depth)
}

struct KitRes { mask: u32, iso: bool, km: i128, cost_km: EPR, capex: EPR, min_grade: Vec<u8>, redundancy: Vec<u8> }

fn kit_methods(mask: u32) -> Vec<M> {
    OPTIONAL.iter().enumerate().filter(|(i, _)| mask >> i & 1 == 1).map(|(_, m)| *m).collect()
}

fn kit_name(k: &KitRes) -> String {
    let mut v: Vec<&str> = kit_methods(k.mask).into_iter().map(name).collect();
    v.push("RTK GNSS");
    format!("{}{}", v.join(" + "), if k.iso { " [with scheduled isolation of mains]" } else { "" })
}

/// First target (in TARGETS order) that the kit cannot locate to meter level in some scenario.
fn first_gap(p: &P, k: &KitRes, scns: &[Scn]) -> Option<String> {
    let ms = kit_methods(k.mask);
    for (t, tname) in TARGETS {
        for s in scns {
            let best = ms.iter().filter_map(|m| locate(p, *m, *t, s, k.iso)).map(|e| grade(&e)).max().unwrap_or(0);
            if best < 1 { return Some(format!("{} not located to meter level (e.g. {})", tname, scn_label(s))); }
        }
    }
    None
}

struct Phys {
    c: EPR, alpha: EPR, em_err: EPR, em_dmax: EPR, sonde_dmax: EPR, gyro_frac: EPR, gyro_run: EPR, gyro_floor: EPR,
    acoustic_dmax: EPR, acoustic_h: EPR, b1_h: EPR, b1_z: EPR, b2_h: EPR, b2_z: EPR, b3_h: EPR,
}
fn phys() -> &'static Phys { PHYS.get().expect("industry library not bound") }
static PHYS: std::sync::OnceLock<Phys> = std::sync::OnceLock::new();

fn main() {
    let lib = Library::load("knowledge_base/geophysics/utility_detection.json");
    PHYS.set(Phys {
        c: lib.bind("GPR_VELOCITY", "c_m_per_ns"),
        alpha: lib.bind("GPR_LOW_LOSS_ATTENUATION", "coeff"),
        em_err: lib.bind("EM_LOCATOR_ACCURACY", "error_fraction"),
        em_dmax: lib.bind("EM_LOCATOR_ACCURACY", "dmax_line_m"),
        sonde_dmax: lib.bind("SONDE_RANGE", "dmax_m"),
        gyro_frac: lib.bind("GYRO_MAPPING_ACCURACY", "error_fraction_of_run"),
        gyro_run: lib.bind("GYRO_MAPPING_ACCURACY", "reference_run_m"),
        gyro_floor: lib.bind("GYRO_MAPPING_ACCURACY", "floor_m"),
        acoustic_dmax: lib.bind("ACOUSTIC_PE_LOCATOR", "dmax_m"),
        acoustic_h: lib.bind("ACOUSTIC_PE_LOCATOR", "horizontal_error_m"),
        b1_h: lib.bind("PAS128_QUALITY_LEVELS", "b1_horizontal_m"),
        b1_z: lib.bind("PAS128_QUALITY_LEVELS", "b1_depth_fraction"),
        b2_h: lib.bind("PAS128_QUALITY_LEVELS", "b2_horizontal_m"),
        b2_z: lib.bind("PAS128_QUALITY_LEVELS", "b2_depth_fraction"),
        b3_h: lib.bind("PAS128_QUALITY_LEVELS", "b3_horizontal_m"),
    }).ok();
    lib.announce();
    let p = P::declare();
    // data self-consistency
    let mut prev_alpha = EPR::zero();
    for s in SOILS {
        let v = phys().c.clone() / r(s.sqrt_er, 1);
        let alpha = phys().alpha.clone() * r(s.sigma_ms_m, s.sqrt_er);
        println!("data-check {}: v={:.3} m/ns, alpha={:.2} dB/m, d_max(cart)={:.2} m, d_max(array)={:.2} m: OK", s.name, x(&v), x(&alpha),
            x(&emin(r(55, 10), p.b_db.clone() / (r(2, 1) * alpha.clone()))), x(&emin(r(7, 1), p.b_array_db.clone() / (r(2, 1) * alpha.clone()))));
        assert!(v >= r(5, 100) && v <= r(15, 100), "velocity outside soil range");
        assert!(alpha > prev_alpha, "soil classes must be ordered by attenuation");
        assert!(alpha <= r(300, 1), "attenuation outside library range (<=300 dB/m)");
        prev_alpha = alpha;
    }
    // EPA reference point: er=4 (sqrt 2), sigma=5 -> 1.69*5/2 = 4.2 dB/m, same order as EPA 3.8 dB/m at er=5
    let a_ref = phys().alpha.clone() * r(5, 2);
    assert!(a_ref > r(35, 10) && a_ref < r(45, 10));
    println!("data-check attenuation formula vs EPA reference: {:.2} dB/m (EPA er=5: 3.8): OK", x(&a_ref));

    let mut scns: Vec<Scn> = Vec::new();
    for soil in 0..SOILS.len() { for active in [true, false] { for wm in [false, true] { for sd in 3..=7 {
        scns.push(Scn { soil, active, water_metal: wm, sewer_depth: sd, accessible: true });
    }}}}

    if !ev::reference_only() {
        // depth-degradation table (answers "how does performance degrade with depth")
        println!("\nGPR reach by soil (declared budgets): sewer depth 3..7 m detectable?");
        for (i, s) in SOILS.iter().enumerate() {
            let mut line = format!("  {:<58}", s.name);
            for sd in 3..=7 {
                let sc = Scn { soil: i, active: true, water_metal: false, sewer_depth: sd, accessible: true };
                let c = locate(&p, M::Gpr, T::Sewer, &sc, false).is_some();
                let a = locate(&p, M::Array, T::Sewer, &sc, false).is_some();
                let _ = write!(line, " {}m:{}{}", sd, if c { "C" } else { "-" }, if a { "A" } else { "-" });
            }
            println!("{}", line);
        }
    }

    let annual_km: [i128; 3] = [24, 50, 100];
    let n_kits = (1u64 << OPTIONAL.len()) * 2 * annual_km.len() as u64;
    let declared = n_kits * scns.len() as u64;
    let mut evaluated = 0u64;
    let mut kits: Vec<KitRes> = Vec::new();
    for mask in 0u32..(1 << OPTIONAL.len()) {
        let ms = kit_methods(mask);
        for iso in [false, true] {
            for &km in &annual_km {
                let mut cap = p.gnss.clone() + p.field_tools.clone();
                let mut days_per_km = EPR::zero();
                for m in &ms { cap = cap + p.capex[P::i(*m)].clone(); days_per_km = days_per_km + EPR::one() / p.km_day[P::i(*m)].clone(); }
                if iso { days_per_km = days_per_km + p.iso_days.clone(); }
                let cost_km = cap.clone() * p.annual_rate.clone() / r(km, 1) + p.crew.clone() * days_per_km + p.qa_km.clone();
                let mut min_grade = Vec::with_capacity(scns.len());
                let mut redundancy = Vec::with_capacity(scns.len());
                for s in &scns {
                    evaluated += 1;
                    let mut worst = 4u8;
                    let mut single = 0u8;
                    for (t, _) in TARGETS {
                        let mut best = 0u8;
                        let mut n_ok = 0u8;
                        for m in &ms {
                            if let Some(e) = locate(&p, *m, *t, s, iso) {
                                let g = grade(&e);
                                if g >= 1 { n_ok += 1; }
                                best = best.max(g);
                            }
                        }
                        worst = worst.min(best);
                        if n_ok < 2 { single += 1; }
                    }
                    min_grade.push(worst);
                    redundancy.push(single);
                }
                kits.push(KitRes { mask, iso, km, cost_km, capex: cap, min_grade, redundancy });
            }
        }
    }
    println!("\nExhaustive search: {} kit configurations x {} field scenarios = {} evaluations (declared {})", n_kits, scns.len(), evaluated, declared);
    assert_eq!(evaluated, declared, "closure failed");
    println!("Closure: evaluated == declared space  ✓");

    // Failure disclosure: a blocked bore or unavailable duct must not be treated as accessible.
    let all_methods = kit_methods((1 << OPTIONAL.len()) - 1);
    let no_access_covered = scns.iter().filter(|s| {
        let blocked = Scn { soil: s.soil, active: s.active, water_metal: s.water_metal, sewer_depth: s.sewer_depth, accessible: false };
        TARGETS.iter().all(|(t, _)| all_methods.iter().filter_map(|m| locate(&p, *m, *t, &blocked, true)).any(|e| grade(&e) >= 1))
    }).count();
    let saline_blocked = Scn { soil: 2, active: false, water_metal: false, sewer_depth: 7, accessible: false };
    assert!(!all_methods.iter().filter_map(|m| locate(&p, *m, T::Fiber, &saline_blocked, true)).any(|e| grade(&e) >= 1));
    println!("data-check access stress: full kit covers {}/{} scenarios when in-pipe access is unavailable; saline inaccessible fibre remains unresolved (not a clearance certificate): PENDING", no_access_covered, scns.len());

    if !ev::reference_only() { reports(&kits, &scns, &annual_km); }
    reference_case(&p, &kits, &scns);
}

fn reports(kits: &[KitRes], scns: &[Scn], annual_km: &[i128]) {
    let robust_sets: Vec<(String, Vec<usize>)> = {
        let mut v: Vec<(String, Vec<usize>)> = (0..SOILS.len()).map(|k| (format!("{} only", &SOILS[k].name[..2]),
            scns.iter().enumerate().filter(|(_, s)| s.soil == k).map(|(i, _)| i).collect())).collect();
        v.push(("ALL soils".into(), (0..scns.len()).collect()));
        v
    };
    // req=3 needs depth error on every target; kits whose best methods omit depth
    // (gyro XY-only, acoustic no-depth, …) correctly yield 0 feasible — that is a
    // model honesty result, not a PAS 128 clearance.
    for (req, label) in [(1u8, "meter-level geometric planning threshold"), (3u8, "internal B2-like geometric bucket (not a PAS quality assignment; depth error required)")] {
        for (set_name, idx) in &robust_sets {
            for &km in annual_km {
                let mut ok: Vec<&KitRes> = kits.iter().filter(|k| k.km == km && idx.iter().all(|&i| k.min_grade[i] >= req)).collect();
                ok.sort_by(|a, b| a.cost_km.cmp(&b.cost_km));
                if km != 50 && !ok.is_empty() {
                    println!("  [{} | {} | {} km/yr] optimum {:.0} USD/km: {}", label, set_name, km, x(&ok[0].cost_km), kit_name(ok[0]));
                    continue;
                }
                println!("\nRequirement: {} | scenario set: {} | {} km/yr — {} feasible kits", label, set_name, km, ok.len());
                if ok.is_empty() {
                    let best = kits.iter().filter(|k| k.km == km).max_by_key(|k| idx.iter().filter(|&&i| k.min_grade[i] >= req).count()).unwrap();
                    let fails: Vec<String> = idx.iter().filter(|&&i| best.min_grade[i] < req).take(4).map(|&i| scn_label(&scns[i])).collect();
                    println!("  NO feasible kit. Most complete kit ({}) still fails e.g.: {}", kit_name(best), fails.join("; "));
                    continue;
                }
                for (i, k) in ok.iter().take(5).enumerate() {
                    let single_max = idx.iter().map(|&j| k.redundancy[j]).max().unwrap_or(0);
                    println!("  #{} {:>7.0} USD/km  capex {:>7.0} USD  single-method targets (worst scenario) {}  {}", i + 1, x(&k.cost_km), x(&k.capex), single_max, kit_name(k));
                }
                println!("  OPTIMUM (proven by exhaustion over the declared space): {} @ {:.2} USD/km, exact = {}", kit_name(ok[0]), x(&ok[0].cost_km), ok[0].cost_km);
            }
        }
    }

    // capex-capped view: maximum scenario coverage (meter-level) for a limited equipment budget
    println!("\nCapex-capped kits (ALL soils, 50 km/yr, meter-level): max scenarios covered of {}", scns.len());
    for cap in [25000i128, 60000, 120000, 200000] {
        let best = kits.iter().filter(|k| k.km == 50 && k.capex <= r(cap, 1))
            .max_by(|a, b| {
                let ca = a.min_grade.iter().filter(|&&g| g >= 1).count();
                let cb = b.min_grade.iter().filter(|&&g| g >= 1).count();
                ca.cmp(&cb).then(b.cost_km.cmp(&a.cost_km))
            }).unwrap();
        let cov = best.min_grade.iter().filter(|&&g| g >= 1).count();
        let fails: Vec<String> = scns.iter().zip(&best.min_grade).filter(|(_, &g)| g < 1).take(3).map(|(s, _)| scn_label(s)).collect();
        println!("  capex <= {:>6}: {}/{} covered, {:.0} USD/km, {} | uncovered e.g. {}", cap, cov, scns.len(), x(&best.cost_km), kit_name(best), fails.join("; "));
    }
}

/// Reference case: meter-level on every target in all 60 scenarios, 50 km/yr.
fn reference_case(p: &P, kits: &[KitRes], scns: &[Scn]) {
    let pool: Vec<&KitRes> = kits.iter().filter(|k| k.km == 50).collect();
    let covers = |k: &KitRes| k.min_grade.iter().filter(|&&g| g >= 1).count();
    let mut ok: Vec<&KitRes> = pool.iter().copied().filter(|k| covers(k) == scns.len()).collect();
    ok.sort_by(|a, b| a.cost_km.cmp(&b.cost_km).then(a.capex.cmp(&b.capex)));
    let mut tally: HashMap<&'static str, u64> = HashMap::new();
    for k in pool.iter().filter(|k| covers(k) < scns.len()) {
        let g = first_gap(p, k, scns).unwrap_or_default();
        let key = TARGETS.iter().map(|t| t.1).find(|t| g.starts_with(t)).unwrap_or("other");
        *tally.entry(key).or_default() += 1;
    }
    let tally: HashMap<&'static str, u64> = tally.into_iter().map(|(k, v)| (match k {
        "sewer 1.0-1.2 m" => "deep or shadowed sewer not located to meter level in some scenario",
        "water main" => "water main not located to meter level in some scenario",
        "fibre bundle" => "fibre bundle not located to meter level in some scenario",
        "power duct bank" => "power duct bank not located to meter level in some scenario",
        "telecom ducts" => "telecom ducts not located to meter level in some scenario",
        _ => "other",
    }, v)).collect();
    let case = "all 60 field scenarios (3 soils x active/inactive x metal/plastic main x sewer 3-7 m), meter-level or better on every target, 50 km/yr";
    let detail = |k: &KitRes| format!("capex {:.0} USD", x(&k.capex));
    let first = ok.first().map(|k| (kit_name(k), detail(k)));
    ev::reference(case, "cost per surveyed km", "USD/km", ok.first().zip(first.as_ref()).map(|(k, (n, d))| ev::Choice { value: &k.cost_km, decision: n, detail: d }),
        (pool.len() * scns.len()) as u64, ok.len() as u64);
    let Some(opt) = ok.first() else { return };
    for (i, k) in ok.iter().enumerate() {
        ev::rank(i + 1, ev::Choice { value: &k.cost_km, decision: &kit_name(k), detail: &detail(k) }, &opt.cost_km);
    }
    ev::eliminated_all(&tally);
    let find = |ms: &[M], iso: bool| pool.iter().copied().find(|k| k.iso == iso && kit_methods(k.mask) == ms).unwrap();
    for (ms, iso, lbl) in [
        (vec![M::Em], false, "current practice: EM locator only (conductors only; the challenge cites ~USD 20k for today's EM solution)"),
        (vec![M::Em, M::Gpr], false, "usual upgrade: EM locator + GPR cart"),
        (vec![M::Em, M::Sonde], true, "core kit without the deep-sewer module (EM + sonde, scheduled isolation)"),
    ] {
        let k = find(&ms, iso);
        let note = format!("covers {}/{} scenarios at meter level; {:.0} USD/km; capex {:.0} USD{}", covers(k), scns.len(), x(&k.cost_km), x(&k.capex),
            first_gap(p, k, scns).map(|g| format!("; first gap: {}", g)).unwrap_or_default());
        ev::baseline(lbl, if covers(k) == scns.len() { Some(&k.cost_km) } else { None }, &opt.cost_km, &note);
    }
}
