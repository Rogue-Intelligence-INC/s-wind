//! Exact planning model for thermal energy storage in a US industrial cold store (public yet2 need:
//! TES for industrial cold storage). Three zones (-40 F blast, -10 F freezer, 35 F cooler), TOU energy and
//! demand charges, four daily time blocks. Loads, efficiencies, tariff and storage prices are declared
//! planning assumptions, not facility measurements or vendor quotes.
//! Industry library: knowledge_base/engineering/cold_storage_tes.json. All decisions use exact rational arithmetic (Q in examples/swind_exact/mod.rs; avoids an EPR divmod issue, see there).
use s_wind::{EPR as SwEPR, evidence as ev, industry::Library};
#[path="swind_exact/mod.rs"] mod qx;
use qx::{Q, cents, Fx};
use std::collections::HashMap;
fn r(n:i128,d:i128)->Q { Q::from_ratio(n,d) }
fn sr(n:i128,d:i128)->SwEPR { SwEPR::from_ratio(n,d) }
fn emin(a:Q,b:Q)->Q { if a < b {a} else {b} }
fn emax(a:Q,b:Q)->Q { if a > b {a} else {b} }
const ZONES:[&str;3]=["blast -40F","freezer -10F","cooler 35F"];
const HOURS:[i128;4]=[6,8,8,2]; // 00-06 off-peak, 06-14 mid-peak, 14-22 on-peak, 22-24 off-peak
// load factor per zone per block (fraction of design load), constructed planning profile
const LF:[[(i128,i128);4];3]=[[(2,5),(1,1),(1,1),(3,5)],[(7,10),(9,10),(1,1),(4,5)],[(7,10),(9,10),(1,1),(4,5)]];
const STORE:[i128;5]=[0,300,600,900,1200]; // TR-h per zone
const SCHED:[(&[usize],&[usize]);4]=[(&[2],&[0]),(&[2],&[0,3]),(&[1,2],&[0]),(&[1,2],&[0,3])]; // (discharge, charge)
#[derive(Clone,Copy)] struct Config { st:[usize;3], k:[i128;3], s:usize }
struct P { design:[Q;3], kwtr:[Q;3], price:[Q;3], dem_fac:Q, dem_peak:Q, capex:[Q;3], buffer:Q, penalty:Q, aux:Q,
    margin:Q, usable:Q, eff:Q, rate_h:Q, stage:Q, days:Q, crf:Q, tr_kw:Q }
struct Out { cost:Q, energy:Q, demand:Q, capex_m:Q, peak_kw:Q, max_kw:Q, shifted:Q }
fn price_of(p:&P,b:usize)->Q { match b {0|3=>p.price[0].clone(),1=>p.price[1].clone(),_=>p.price[2].clone()} }
fn eval(p:&P,c:Config,price_f:&Q)->Result<Out,&'static str> {
    let (dis,chg)=SCHED[c.s];
    let mut kw=[p.aux.clone(),p.aux.clone(),p.aux.clone(),p.aux.clone()];
    let mut shifted=Q::zero(); let mut used_b1=false; let mut used_b3=false;
    for z in 0..3 {
        let inst=p.design[z].clone()*p.margin.clone();
        let cap_store=r(STORE[c.st[z]],1);
        let buf=if z==1 {p.buffer.clone()} else {Q::zero()};
        let mut comp=Vec::new(); let mut e=Q::zero();
        for b in 0..4 {
            let l=p.design[z].clone()*r(LF[z][b].0,LF[z][b].1);
            let (cb,d)=if dis.contains(&b) { let cap=inst.clone()*(Q::one()-r(c.k[z],1)*p.stage.clone()); let d=emax(Q::zero(),l.clone()-cap); (l-d.clone(),d) } else {(l,Q::zero())};
            if d>(cap_store.clone()+buf.clone())/p.rate_h.clone() {return Err("discharge rate above storage power rating");}
            if b==1 && d.is_positive() {used_b1=true;}
            e=e+d*r(HOURS[b],1); comp.push(cb);
        }
        if e>cap_store.clone()*p.usable.clone()+buf {return Err("storage energy insufficient for scheduled discharge");}
        if c.k[z]>0 && !e.is_positive() {return Err("compressor stage-down has no effect: duplicate of fewer stages shed");}
        if STORE[c.st[z]]>0 && c.k[z]==0 {return Err("storage installed but never discharged");}
        let mut need=e.clone()/p.eff.clone(); shifted=shifted+e;
        let mut charge=[Q::zero(),Q::zero(),Q::zero(),Q::zero()];
        for &b in chg { let spare=(inst.clone()-comp[b].clone())*r(HOURS[b],1); let q=emin(spare,need.clone()); need=need-q.clone(); if b==3&&q.is_positive(){used_b3=true;} charge[b]=q; }
        if need.is_positive() {return Err("insufficient off-peak compressor capacity to recharge storage");}
        for b in 0..4 { kw[b]=kw[b].clone()+comp[b].clone()*p.kwtr[z].clone()+charge[b].clone()/r(HOURS[b],1)*p.kwtr[z].clone()*p.penalty.clone(); }
    }
    if dis.len()==2 && !used_b1 {return Err("mid-peak discharge unused: duplicate of on-peak-only schedule");}
    if chg.len()==2 && !used_b3 {return Err("late off-peak charging unused: duplicate of single charge block");}
    let mut energy=Q::zero(); let mut max_kw=Q::zero();
    for b in 0..4 { energy=energy+kw[b].clone()*r(HOURS[b],1)*price_of(p,b)*price_f.clone(); max_kw=emax(max_kw,kw[b].clone()); }
    energy=energy*p.days.clone();
    let peak_kw=kw[2].clone();
    let demand=max_kw.clone()*p.dem_fac.clone()+peak_kw.clone()*p.dem_peak.clone();
    let mut capex=Q::zero(); for z in 0..3 { capex=capex+r(STORE[c.st[z]],1)*p.capex[z].clone(); }
    let capex_m=capex*p.crf.clone()/r(12,1);
    let cost=energy.clone()+demand.clone()+capex_m.clone();
    assert!(cost.is_positive());
    Ok(Out{cost,energy,demand,capex_m,peak_kw,max_kw,shifted})
}
fn label(c:Config)->String { let (d,g)=SCHED[c.s];
    format!("storage TR-h blast/freezer/cooler={}/{}/{} stages shed={}/{}/{} discharge blocks={:?} charge blocks={:?}",STORE[c.st[0]],STORE[c.st[1]],STORE[c.st[2]],c.k[0],c.k[1],c.k[2],d,g) }
fn detail(o:&Out)->String { format!("energy={:.0} USD/mo; demand={:.0} USD/mo; storage annuity={:.0} USD/mo; max demand={:.0} kW; on-peak={:.0} kW; shifted={:.0} TR-h/day",
    o.energy.fx(),o.demand.fx(),o.capex_m.fx(),o.max_kw.fx(),o.peak_kw.fx(),o.shifted.fx()) }
fn all()->Vec<Config> { let mut v=Vec::new();
    for a in 0..5 {for b in 0..5 {for cc in 0..5 {for ka in 0..3 {for kb in 0..3 {for kc in 0..3 {for s in 0..4 { v.push(Config{st:[a,b,cc],k:[ka,kb,kc],s}); }}}}}}} v }
fn main() {
    let lib=Library::load("knowledge_base/engineering/cold_storage_tes.json");
    let a="constructed facility planning assumption; replace with metered compressor/zone data";
    let t="assumed TOU tariff (US utility style); replace with the facility's actual tariff";
    let q="planning installed-cost assumption (USD 2026); replace with vendor quotes";
    let i=qx::q(lib.bind("CRF","rate")); let n=lib.bind_i("CRF","years") as u32; let g=(Q::one()+i.clone()).pow(n);
    let p=P{
        design:[qx::q(ev::param_i("design_blast_tr",150,"TR",a)),qx::q(ev::param_i("design_freezer_tr",350,"TR",a)),qx::q(ev::param_i("design_cooler_tr",200,"TR",a))],
        kwtr:[qx::q(ev::param("kw_per_tr_blast",sr(13,5),"kW/TR",a)),qx::q(ev::param("kw_per_tr_freezer",sr(8,5),"kW/TR",a)),qx::q(ev::param("kw_per_tr_cooler",SwEPR::one(),"kW/TR",a))],
        price:[qx::q(ev::param("price_offpeak",sr(9,100),"USD/kWh",t)),qx::q(ev::param("price_midpeak",sr(13,100),"USD/kWh",t)),qx::q(ev::param("price_onpeak",sr(1,5),"USD/kWh",t))],
        dem_fac:qx::q(ev::param_i("demand_facility",18,"USD/kW-month",t)), dem_peak:qx::q(ev::param_i("demand_onpeak",14,"USD/kW-month",t)),
        capex:[qx::q(ev::param_i("capex_pcm_blast",220,"USD/TR-h",q)),qx::q(ev::param_i("capex_pcm_freezer",180,"USD/TR-h",q)),qx::q(ev::param_i("capex_ice_cooler",100,"USD/TR-h",q))],
        buffer:{ let b=qx::q(ev::param_i("freezer_product_buffer",400,"TR-h","assumed product thermal mass usable within a 2 F drift; to be validated by product temperature logging"));
            // Codex CXC 8-1976: frozen product at or below -18 C; coasting allowed only if setpoint + drift stays within it
            if qx::q(lib.bind("FOOD_TEMP","freezer_set_f"))+qx::q(lib.bind("FOOD_TEMP","drift_f"))<=qx::q(lib.bind("FOOD_TEMP","frozen_limit_f")) {b} else {Q::zero()} },
        penalty:qx::q(ev::param("charging_kw_penalty",lib.bind("CHARGE_PENALTY","factor"),"multiplier","lower suction temperature while charging; planning value")),
        aux:qx::q(ev::param_i("auxiliary_kw",150,"kW",a)),
        margin:qx::q(lib.bind("STAGING","installed_margin")), usable:qx::q(lib.bind("STORAGE_BALANCE","usable_fraction")), eff:qx::q(lib.bind("STORAGE_BALANCE","round_trip")),
        rate_h:qx::q(lib.bind("STORAGE_BALANCE","min_discharge_h")), stage:qx::q(lib.bind("STAGING","stage_fraction")), days:qx::q(lib.bind("TARIFF","days_month")),
        crf:i.clone()*g.clone()/(g-Q::one()), tr_kw:qx::q(lib.bind("REFRIG_TON","kw_per_tr"))
    };
    let (fs,fd,fl,cs,cl)=(qx::q(lib.bind("FOOD_TEMP","freezer_set_f")),qx::q(lib.bind("FOOD_TEMP","drift_f")),qx::q(lib.bind("FOOD_TEMP","frozen_limit_f")),qx::q(lib.bind("FOOD_TEMP","cooler_set_f")),qx::q(lib.bind("FOOD_TEMP","cooler_limit_f")));
    lib.announce();
    assert!(fs.clone()+fd.clone()<=fl&&cs<=cl);
    println!("data-check product temperatures: freezer {} F + {} F drift = {} F <= {} F (-18 C, Codex CXC 8-1976), so product coasting is admissible; cooler setpoint {} F <= {} F (FDA Food Code 3-501.16(A)(2)); cooler storage carries the full shed load (no coasting): OK",fs,fd,fs.clone()+fd.clone(),fl.fx(),cs,cl);
    let total=p.design[0].clone()+p.design[1].clone()+p.design[2].clone();
    assert!(total>=r(600,1)&&total<=r(800,1));
    println!("data-check facility size {} TR within the 600-800 TR need ({:.0} kW_th at 3.517 kW/TR): OK",total,(total.clone()*p.tr_kw.clone()).fx());
    assert_eq!(HOURS.iter().sum::<i128>(),24); assert!(p.price[0]<p.price[1]&&p.price[1]<p.price[2]);
    println!("data-check time blocks cover 24 h and TOU prices ordered off < mid < on-peak: OK");
    assert!(p.kwtr[0]>p.kwtr[1]&&p.kwtr[1]>p.kwtr[2]&&p.eff<=Q::one()&&p.usable<=Q::one());
    println!("data-check specific power ordering (colder zone needs more kW/TR) and storage efficiencies <= 1: OK");
    let space=all(); let declared=(5u64*5*5)*(3*3*3)*4;
    let mut evaluated=0u64; let mut tally=HashMap::new(); let mut ranked=Vec::new();
    for &c in &space { evaluated+=1; match eval(&p,c,&Q::one()) { Ok(o)=>ranked.push((o.cost.clone(),label(c),detail(&o))), Err(w)=>*tally.entry(w).or_insert(0u64)+=1 } }
    assert_eq!(evaluated,declared);
    println!("Exhaustive search: {} configurations evaluated (declared {})",evaluated,declared);
    println!("Closure: evaluated == declared space; this certifies the declared finite model only");
    ranked.sort_by(|a,b|a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let ovc=ranked.first().map(|e|cents(&e.0));
    ev::reference("constructed 700 TR three-zone US cold store under a TOU + demand tariff","monthly electricity cost incl. storage annuity","USD/month",
        ranked.first().zip(ovc.as_ref()).map(|((_,d,t),v)|ev::Choice{value:v,decision:d,detail:t}),evaluated,ranked.len() as u64);
    let Some((opt,d,t))=ranked.first() else {return}; let optc=cents(opt);
    for (k,(v,dd,tt)) in ranked.iter().enumerate() { ev::rank(k+1,ev::Choice{value:&cents(v),decision:dd,detail:tt},&optc); }
    ev::eliminated_all(&tally);
    for (lab,c,note) in [("no storage, compressors follow load",Config{st:[0,0,0],k:[0,0,0],s:0},"current practice without TES"),
        ("manual peak shaving: shed one freezer stage on-peak, coast on product mass",Config{st:[0,0,0],k:[0,1,0],s:0},"operator-driven load shedding without installed storage"),
        ("vendor-style ice storage on cooler only (1200 TR-h, 2 stages shed, on+mid-peak discharge)",Config{st:[0,0,4],k:[0,0,2],s:2},"single-zone ice TES comparator")] {
        match eval(&p,c,&Q::one()) { Ok(o)=>ev::baseline(lab,Some(&cents(&o.cost)),&optc,&format!("{}; {}",note,detail(&o))), Err(w)=>ev::baseline(lab,None,&optc,w) } }
    if !ev::reference_only() {
        let mut same=0;
        for pf in [r(4,5),r(1,1),r(6,5)] {
            let mut best:Option<(Q,String)>=None;
            for &c in &space { if let Ok(o)=eval(&p,c,&pf) { let l=label(c); if best.as_ref().map_or(true,|(bv,bl)| o.cost<*bv||(o.cost==*bv&&l<*bl)) {best=Some((o.cost,l));} } }
            if let Some((v,l))=best { if &l==d {same+=1;} println!("scenario energy prices x{}: {} cost={:.0}",pf,l,v.fx()); }
        }
        println!("Scenario sweep: {} configurations x 3 energy-price scenarios; reference decision unchanged in {} scenarios",declared,same);
    }
    let _=ZONES;
    println!("OPTIMUM reference case (declared planning model only): {} | {} | {:.2} USD/month; value={}",d,t,opt.fx(),opt);
}
