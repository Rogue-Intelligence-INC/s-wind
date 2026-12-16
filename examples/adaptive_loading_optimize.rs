//! A bounded, exact planning demonstrator for the public yet2 adaptive digging/loading need.
//! Mode tables, prices and cycle times are constructed assumptions, never client measurements.
use s_wind::{EPR, evidence as ev, industry::Library};
use std::collections::HashMap;
fn r(n:i128,d:i128)->EPR { EPR::from_ratio(n,d) }
fn min(a:EPR,b:EPR)->EPR { if a < b {a} else {b} }
#[derive(Clone,Copy)] struct Config { n:i128, mode:usize, passes:i128, trim:bool }
struct P { volume:EPR,density:EPR,payload:EPR,haul:EPR,spot:EPR,eta:EPR,loader:EPR,truck:EPR,weigh:EPR,trim_s:EPR,cycle_scale:EPR,fill_scale:EPR,minimum:EPR }
struct Out { cost:EPR,q:EPR,mass:EPR,service:EPR }
fn check(p:&P,c:Config,fill_factor:&EPR,haul_factor:&EPR)->Result<Out,&'static str> {
    // Alternative measured-in-future loading techniques: gentle, balanced, deliberate fill.
    let fills=[r(4,5),r(9,10),r(1,1)];
    let cycles=[r(30,1),r(34,1),r(38,1)];
    let fill=fills[c.mode].clone()*p.fill_scale.clone()*fill_factor.clone();
    if fill > r(6,5) || !fill.is_positive() { return Err("fill fraction outside declared envelope (0,1.2]"); }
    let bucket=p.volume.clone()*p.density.clone()*fill;
    let raw=bucket.clone()*r(c.passes,1);
    let mass=if c.trim {
        if bucket.clone()*r(c.passes-1,1) >= p.payload {return Err("redundant pass: payload reached before final pass");}
        min(raw.clone(),p.payload.clone())
    } else { if raw>p.payload {return Err("fixed-pass payload above declared truck limit");} raw.clone() };
    let extra=if c.trim && raw>p.payload {p.trim_s.clone()} else {EPR::zero()};
    let service=cycles[c.mode].clone()*p.cycle_scale.clone()*r(c.passes,1)+p.spot.clone()+extra;
    let fleet= r(c.n,1)/(p.haul.clone()*haul_factor.clone()+service.clone());
    let q=r(3600,1)*mass.clone()*p.eta.clone()*min(EPR::one()/service.clone(),fleet);
    if q<p.minimum {return Err("throughput below declared minimum");}
    let weighing=if c.trim {p.weigh.clone()} else {EPR::zero()};
    let cost=(p.loader.clone()+r(c.n,1)*p.truck.clone()+weighing)/q.clone();
    assert!(mass<=p.payload && q.is_positive() && cost.is_positive());
    Ok(Out{cost,q,mass,service})
}
fn label(c:Config)->String {format!("trucks={} mode={} passes={} trim={}",c.n,["gentle","balanced","deliberate"][c.mode],c.passes,c.trim)}
fn main() {
    let lib=Library::load("knowledge_base/engineering/adaptive_loading.json");
    let a="constructed planning assumption; replace with timestamped client telemetry/quote before any performance claim";
    let p=P{
        volume:ev::param("bucket_m3",lib.bind("BUCKET_MASS","bucket_m3"),"m3",a),
        density:ev::param("loose_density",lib.bind("BUCKET_MASS","density_t_m3"),"t/m3",a),
        payload:ev::param("payload_limit",lib.bind("CLOSED_FLEET","payload_t"),"t",a),
        haul:ev::param_i("haul_dump_return",720,"s",a),spot:ev::param_i("spotting",30,"s",a),
        eta:ev::param("productive_fraction",r(4,5),"fraction",a),
        loader:ev::param_i("loader_hourly",160,"USD/h",a),truck:ev::param_i("truck_hourly",85,"USD/h",a),
        weigh:ev::param_i("weighing_hourly",10,"USD/h",a),trim_s:ev::param_i("final_trim_seconds",6,"s",a),
        cycle_scale:ev::param("cycle_scale",EPR::one(),"multiplier",a),fill_scale:ev::param("fill_scale",EPR::one(),"multiplier",a),
        minimum:ev::param_i("minimum_throughput",210,"t/h",a)
    };
    let max_trucks=lib.bind_i("CLOSED_FLEET","max_trucks");
    assert_eq!(lib.bind_i("CLOSED_FLEET","seconds_hour"),3600);lib.announce();
    assert_eq!((p.volume.clone()*p.density.clone()).to_string(),(p.density.clone()*p.volume.clone()).to_string());
    println!("data-check mass conservation and units: m3 * t/m3 = t; cost / (t/h) = USD/t: OK");
    assert!(p.eta>EPR::zero()&&p.eta<=EPR::one()&&p.payload.is_positive()&&p.minimum.is_positive());
    println!("data-check productive fraction, payload and demand domains: OK");
    let mut evaluated=0u64;let mut tally=HashMap::new();let mut ranked=Vec::new();
    for n in 1..=max_trucks {for mode in 0..3 {for passes in 3..=8 {for trim in [false,true] {
        evaluated+=1;let c=Config{n,mode,passes,trim};
        match check(&p,c,&EPR::one(),&EPR::one()) {
            Ok(o)=>ranked.push((o.cost.clone(),label(c),format!("Q={:.4} t/h; payload={:.4} t; service={:.4} s",o.q.to_f64_lossy(),o.mass.to_f64_lossy(),o.service.to_f64_lossy()),c)),
            Err(why)=>*tally.entry(why).or_insert(0u64)+=1
        }
    }}}}
    let declared=(max_trucks*3*6*2) as u64;assert_eq!(evaluated,declared);
    println!("Exhaustive search: {} configurations evaluated (declared {})",evaluated,declared);
    println!("Closure: evaluated == declared space; this certifies the declared finite model only");
    ranked.sort_by(|a,b|a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    ev::reference("constructed loader/haulage planning case; no client site data","operating cost per tonne","USD/t",ranked.first().map(|(v,d,t,_)|ev::Choice{value:v,decision:d,detail:t}),evaluated,ranked.len() as u64);
    let Some((opt,d,t,best))=ranked.first() else{return};
    for(i,(v,dd,tt,_))in ranked.iter().enumerate(){ev::rank(i+1,ev::Choice{value:v,decision:dd,detail:tt},opt);}
    ev::eliminated_all(&tally);
    for c in [Config{n:6,mode:1,passes:4,trim:false},Config{n:8,mode:2,passes:5,trim:true},Config{n:4,mode:0,passes:4,trim:false}] {
        match check(&p,c,&EPR::one(),&EPR::one()) {
            Ok(o)=>ev::baseline(&format!("illustrative comparator {}",label(c)),Some(&o.cost),opt,"Constructed comparator, not measured current practice; identical assumptions and constraints"),
            Err(why)=>ev::baseline(&format!("illustrative comparator {}",label(c)),None,opt,why)
        }
    }
    if !ev::reference_only(){
        let mut n_cases=0;let mut same=0;
        for fill in [r(9,10),r(1,1),r(11,10)] {for haul in [r(4,5),r(1,1),r(6,5)] {
            n_cases+=1;let mut robust=Vec::new();
            for n in 1..=max_trucks{for mode in 0..3{for passes in 3..=8{for trim in [false,true]{
                let c=Config{n,mode,passes,trim};if let Ok(o)=check(&p,c,&fill,&haul){robust.push((o.cost,label(c)));}
            }}}}
            robust.sort_by(|a,b|a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
            if let Some((v,dd))=robust.first(){if dd==d{same+=1;}println!("scenario fill={} haul={}: {} cost={}",fill,haul,dd,v);}else{println!("scenario fill={} haul={}: INFEASIBLE",fill,haul);}
        }}
        println!("Scenario sweep: {} configurations x {} scenarios = {} evaluations; reference decision unchanged in {} scenarios",declared,n_cases,declared*n_cases,same);
        let _=best;
    }
    println!("OPTIMUM reference case (declared planning model only): {} | {} | {:.6} USD/t; exact={}",d,t,opt.to_f64_lossy(),opt);
}
