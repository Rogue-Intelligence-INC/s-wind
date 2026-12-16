//! Exact series/parallel configuration of a stationary battery rack for an IEC 62619 context
//! (industrial lithium secondary cells and batteries). The cell table is ILLUSTRATIVE (public-spec-like
//! values typical of each format), NOT a manufacturer's datasheet; requirement values and prices are
//! declared planning assumptions. Industry library: knowledge_base/engineering/battery_pack_iec62619.json.
//! All decisions use exact rational arithmetic (Q in examples/swind_exact/mod.rs; avoids an EPR divmod issue, see there).
use s_wind::{EPR as SwEPR, evidence as ev, industry::Library};
#[path="swind_exact/mod.rs"] mod qx;
use qx::{Q, cents, Fx};
use std::collections::HashMap;
fn r(n:i128,d:i128)->Q { Q::from_ratio(n,d) }
fn sr(n:i128,d:i128)->SwEPR { SwEPR::from_ratio(n,d) }
fn x(v:&Q)->f64 { v.fx() }
// ILLUSTRATIVE cells: (name, V_nom, V_min, V_max, Ah, mass kg, I_cont A, I_pulse A, price USD)
type R2=(i128,i128);
const CELLS:&[(&str,R2,R2,R2,i128,R2,i128,i128,i128)]=&[
    ("LFP-280Ah prismatic",(16,5),(5,2),(73,20),280,(27,5),140,280,75),
    ("LFP-100Ah prismatic",(16,5),(5,2),(73,20),100,(2,1),100,200,32),
    ("LFP-50Ah prismatic",(16,5),(5,2),(73,20),50,(11,10),50,150,18),
    ("NMC-60Ah pouch",(73,20),(3,1),(21,5),60,(9,10),120,180,30),
    ("NMC-21700 5Ah cylindrical",(18,5),(5,2),(21,5),5,(7,100),10,15,3)];
const S_MIN:i128=150; const S_MAX:i128=300; const P_MAX:i128=60;
#[derive(Clone,Copy)] struct Config { cell:usize, s:i128, p:i128 }
struct P { e_max:Q, e_req:Q, p_cont:Q, p_peak:Q, vmin:Q, vmax:Q, mass_lim:Q, dod:Q, soh:Q, overhead:Q, bms:Q, structure:Q, price_scale:Q }
struct Out { cost:Q, mass:Q, e_eol:Q, e_nom:Q, vlo:Q, vhi:Q, i_cont:Q, c_rate:Q }
fn req(p:&P,c:Config)->Result<Out,&'static str> {
    let (_,vn,vl,vh,ah,m,ic,ip,price)=CELLS[c.cell];
    let s=r(c.s,1); let pp=r(c.p,1); let ah=r(ah,1);
    let vlo=s.clone()*r(vl.0,vl.1); let vhi=s.clone()*r(vh.0,vh.1);
    if vlo<p.vmin {return Err("pack minimum voltage below inverter DC window");}
    if vhi>p.vmax {return Err("pack maximum voltage above inverter DC window");}
    let e_nom=s.clone()*pp.clone()*r(vn.0,vn.1)*ah.clone()/r(1000,1);
    // NFPA 855-2023 9.4.1 / Table 9.4.1: lithium-ion stored energy per fire area (library NFPA_855)
    if e_nom>p.e_max {return Err("nominal stored energy above NFPA 855 Table 9.4.1 limit per fire area (needs HMA + large-scale fire test)");}
    let e_eol=e_nom.clone()*p.dod.clone()*p.soh.clone();
    if e_eol<p.e_req {return Err("usable end-of-life energy below requirement");}
    let i_cont=p.p_cont.clone()*r(1000,1)/vlo.clone();
    if i_cont>pp.clone()*r(ic,1) {return Err("continuous current above cell rating");}
    if p.p_peak.clone()*r(1000,1)/vlo.clone()>pp.clone()*r(ip,1) {return Err("peak current above cell pulse rating");}
    let n=s.clone()*pp.clone();
    let mass=n.clone()*r(m.0,m.1)*(Q::one()+p.overhead.clone());
    if mass>p.mass_lim {return Err("pack mass above limit");}
    let cost=n*r(price,1)*p.price_scale.clone()+s*p.bms.clone()+mass.clone()*p.structure.clone();
    let c_rate=i_cont.clone()/(pp*ah);
    Ok(Out{cost,mass,e_eol,e_nom,vlo,vhi,i_cont,c_rate})
}
fn eval(p:&P,c:Config)->Result<Out,&'static str> {
    let o=req(p,c)?;
    if c.p>1 && req(p,Config{p:c.p-1,..c}).is_ok() {return Err("redundant parallel string (one fewer also meets every requirement)");}
    Ok(o)
}
fn label(c:Config)->String { format!("{} {}S{}P ({} cells)",CELLS[c.cell].0,c.s,c.p,c.s*c.p) }
fn detail(o:&Out)->String { format!("E_nom={:.1} kWh; E_usable_EOL={:.1} kWh; V={:.0}-{:.0} V; I_cont={:.1} A ({:.2} C); mass={:.0} kg; NFPA 855 9.4.2 groups of <=50 kWh needed: {}",
    x(&o.e_nom),x(&o.e_eol),x(&o.vlo),x(&o.vhi),x(&o.i_cont),x(&o.c_rate),x(&o.mass),(x(&o.e_nom)/50.0).ceil()) }
fn main() {
    let lib=Library::load("knowledge_base/engineering/battery_pack_iec62619.json");
    let a="constructed application requirement (stationary rack); replace with the customer specification";
    let q="planning cost assumption (USD 2026); replace with supplier quotes";
    let p=P{
        e_max:qx::q(lib.bind("NFPA_855","max_kwh_fire_area")),
        e_req:qx::q(ev::param_i("usable_energy_kwh",200,"kWh",a)), p_cont:qx::q(ev::param_i("continuous_power_kw",100,"kW",a)), p_peak:qx::q(ev::param_i("peak_power_kw",150,"kW",a)),
        vmin:qx::q(ev::param_i("inverter_vmin",600,"V",a)), vmax:qx::q(ev::param_i("inverter_vmax",1000,"V",a)), mass_lim:qx::q(ev::param_i("mass_limit_kg",2800,"kg",a)),
        dod:qx::q(ev::param("depth_of_discharge",lib.bind("PACK_ENERGY","dod"),"fraction",a)), soh:qx::q(ev::param("eol_state_of_health",lib.bind("PACK_ENERGY","soh_eol"),"fraction","common end-of-life definition (80 % capacity retention); confirm with warranty")),
        overhead:qx::q(ev::param("pack_mass_overhead",lib.bind("PACK_MASS","overhead"),"fraction","planning cell-to-pack mass overhead")),
        bms:qx::q(ev::param_i("bms_cost_per_series_cell",4,"USD",q)), structure:qx::q(ev::param_i("structure_cost_per_kg",3,"USD/kg",q)),
        price_scale:qx::q(ev::param("cell_price_scale",SwEPR::one(),"multiplier","illustrative cell prices; replace with quotes"))
    };
    let group_kwh=qx::q(lib.bind("NFPA_855","group_kwh")); let spacing=lib.bind_i("NFPA_855","group_spacing_mm"); let lv_max=qx::q(lib.bind("LV_DC_LIMIT","max_vdc"));
    lib.announce();
    for &(_,vn,vl,vh,ah,m,ic,ip,price) in CELLS { assert!(r(vl.0,vl.1)<r(vn.0,vn.1)&&r(vn.0,vn.1)<r(vh.0,vh.1)&&ah>0&&m.0>0&&ic>0&&ip>=ic&&price>0); }
    println!("data-check cell table: V_min < V_nom < V_max, pulse >= continuous current, positive capacity/mass/price (5 ILLUSTRATIVE cells): OK");
    assert!(p.dod<=Q::one()&&p.soh<=Q::one()&&p.vmin<p.vmax);
    println!("data-check energy derating fractions <= 1 and DC window ordered; units V*A*h/1000=kWh, kW*1000/V=A: OK");
    assert!(p.vmax<=lv_max);
    println!("data-check inverter DC window max {} V <= low-voltage d.c. limit {} V (IEC 60038 / LVD 2014/35/EU): OK",p.vmax,lv_max);
    assert!(group_kwh<p.e_max&&spacing>0);
    println!("data-check NFPA 855-2023: hard limit E_nom <= {} kWh per fire area (Table 9.4.1); layout note groups <= {} kWh at {} mm spacing (9.4.2) unless UL 9540A data justify otherwise: OK",p.e_max,group_kwh,spacing);
    let declared=(CELLS.len() as i128*(S_MAX-S_MIN+1)*P_MAX) as u64;
    let mut evaluated=0u64; let mut tally=HashMap::new(); let mut ranked=Vec::new();
    for cell in 0..CELLS.len() { for s in S_MIN..=S_MAX { for pp in 1..=P_MAX { evaluated+=1; let c=Config{cell,s,p:pp};
        match eval(&p,c) { Ok(o)=>ranked.push((o.cost.clone(),label(c),detail(&o),o.mass.clone())), Err(w)=>*tally.entry(w).or_insert(0u64)+=1 } } } }
    assert_eq!(evaluated,declared);
    println!("Exhaustive search: {} configurations evaluated (declared {})",evaluated,declared);
    println!("Closure: evaluated == declared space; this certifies the declared finite model only");
    ranked.sort_by(|a,b|a.0.cmp(&b.0).then(a.3.cmp(&b.3)).then(a.1.cmp(&b.1)));
    let ovc=ranked.first().map(|e|cents(&e.0));
    ev::reference("constructed 200 kWh usable (end of life), 100/150 kW, 600-1000 V stationary rack","pack cost (cells + BMS channels + structure)","USD",
        ranked.first().zip(ovc.as_ref()).map(|((_,d,t,_),v)|ev::Choice{value:v,decision:d,detail:t}),evaluated,ranked.len() as u64);
    let Some((opt,d,t,_))=ranked.first() else {return}; let optc=cents(opt);
    for (k,(v,dd,tt,_)) in ranked.iter().enumerate() { ev::rank(k+1,ev::Choice{value:&cents(v),decision:dd,detail:tt},&optc); }
    ev::eliminated_all(&tally);
    for (lab,c) in [("common 1P LFP-280Ah rack, 260 series",Config{cell:0,s:260,p:1}),("LFP-280Ah 2P x 240S (conservative double string)",Config{cell:0,s:240,p:2}),("NMC-60Ah pouch 6P x 230S (typical NMC rack)",Config{cell:3,s:230,p:6})] {
        match req(&p,c) { Ok(o)=>ev::baseline(lab,Some(&cents(&o.cost)),&optc,&format!("typical configuration comparator; {}",detail(&o))), Err(w)=>ev::baseline(lab,None,&optc,w) } }
    if !ev::reference_only() {
        // lightest feasible pack (mass objective) reported for information
        let mut lightest=ranked.clone(); lightest.sort_by(|a,b|a.3.cmp(&b.3).then(a.0.cmp(&b.0)));
        if let Some((v,l,_,m))=lightest.first() { println!("lightest feasible pack: {} mass={:.1} kg cost={:.0} USD",l,x(m),x(v)); }
    }
    println!("OPTIMUM reference case (declared planning model only): {} | {} | {:.2} USD; value={}",d,t,x(opt),opt);
}
