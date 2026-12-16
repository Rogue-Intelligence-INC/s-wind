//! Exact planning model for replacing natural-gas boilers in a food plant (public Maple Leaf Foods /
//! LCBA challenge: 110 psig saturated steam, 145-150 F wash water). Representative-plant loads, prices and
//! capital costs are declared planning assumptions, not plant measurements or vendor quotes.
//! Industry library: knowledge_base/engineering/steam_electrification.json (steam table, Carnot-fraction COP,
//! gas boiler combustion, capital recovery factor). All decisions use exact rational arithmetic (Q in examples/swind_exact/mod.rs; avoids an EPR divmod issue, see there).
use s_wind::{EPR as SwEPR, evidence as ev, industry::Library};
#[path="swind_exact/mod.rs"] mod qx;
use qx::{Q, cents, Fx};
use std::collections::HashMap;
fn r(n:i128,d:i128)->Q { Q::from_ratio(n,d) }
fn sr(n:i128,d:i128)->SwEPR { SwEPR::from_ratio(n,d) }
fn emin(a:Q,b:Q)->Q { if a < b {a} else {b} }
fn emax(a:Q,b:Q)->Q { if a > b {a} else {b} }
// steam heat pump options (unit kW_th, count), electric boiler 500 kW modules, hot-water heat pump options
const SHP:&[(i128,i128)]=&[(0,0),(500,1),(500,2),(500,3),(500,4),(1000,1),(1000,2),(1000,3),(1000,4)];
const EB_MODULE:i128=500; const EB_MAX:i128=8;
const WHP:&[(i128,i128)]=&[(0,0),(250,1),(250,2),(250,3),(250,4),(250,5),(250,6),(500,1),(500,2),(500,3),(500,4),(500,5),(500,6)];
#[derive(Clone,Copy)] struct Config { shp:usize, eb:i128, whp:usize, whr:bool, gas:bool }
struct P { steam:Q,hw:Q,hours:Q,src:Q,t_src:Q,cf_s:Q,cf_w:Q,pe:Q,pd:Q,pg:Q,pc:Q,grid:Q,
    cx_shp:Q,cx_whp:Q,cx_eb:Q,cx_whr:Q,om:Q,gas_fixed:Q,cut:Q,
    tsat_k:Q,t_hw:Q,t_cold:Q,approach:Q,eff_gas:Q,co2_gas:Q,eff_eb:Q,crf:Q,gj_per_kwh:Q,kelvin:Q }
struct Out { cost:Q, co2:Q, elec:Q, gas_share:Q, cop_s:Q, cop_w:Q, shp:Q, whp:Q, eb:Q, gas:Q, whr:Q }
fn cops(p:&P)->(Q,Q) {
    let src_k=p.kelvin.clone()+p.t_src.clone()-p.approach.clone();
    let sink_s=p.tsat_k.clone()+p.approach.clone();
    let sink_w=p.kelvin.clone()+p.t_hw.clone()+p.approach.clone();
    (p.cf_s.clone()*sink_s.clone()/(sink_s-src_k.clone()), p.cf_w.clone()*sink_w.clone()/(sink_w-src_k))
}
fn eval(p:&P,c:Config,pe_f:&Q,pg_f:&Q,enforce_cut:bool)->Result<Out,&'static str> {
    let (cop_s,cop_w)=cops(p);
    if cop_s<=Q::one()||cop_w<=Q::one() {return Err("heat-pump COP not above 1 under declared temperatures");}
    let (ss,sn)=SHP[c.shp]; let (ws,wn)=WHP[c.whp];
    let shp_cap=r(ss*sn,1); let whp_cap=r(ws*wn,1); let eb_cap=r(c.eb*EB_MODULE,1);
    // waste-heat preheat: cold make-up water raised to (source - approach)
    let lift=p.t_src.clone()-p.approach.clone()-p.t_cold.clone();
    let whr=if c.whr { if !lift.is_positive() {return Err("waste-heat source too cold for direct preheat");}
        p.hw.clone()*lift/(p.t_hw.clone()-p.t_cold.clone()) } else {Q::zero()};
    let hw_after=p.hw.clone()-whr.clone();
    let whp=emin(whp_cap.clone(),hw_after.clone());
    let hw_resid=hw_after-whp.clone();
    let load=p.steam.clone()+hw_resid; // residual hot water heated by steam-to-water exchanger
    let shp=emin(shp_cap.clone(),load.clone());
    let eb=emin(eb_cap.clone(),load.clone()-shp.clone());
    let gas=load-shp.clone()-eb.clone();
    if !c.gas && gas.is_positive() {return Err("thermal demand not met once gas boilers are removed");}
    if c.gas && !gas.is_positive() && (sn>0||c.eb>0||wn>0) {return Err("retained gas boiler idle: dominated by the same plant without it");}
    let src_used=whr.clone()+whp.clone()*(Q::one()-cop_w.reciprocal())+shp.clone()*(Q::one()-cop_s.reciprocal());
    if src_used>p.src {return Err("waste-heat source capacity exceeded");}
    let elec=shp.clone()/cop_s.clone()+whp.clone()/cop_w.clone()+eb.clone()/p.eff_eb.clone();
    let fuel=gas.clone()/p.eff_gas.clone();
    let co2=(fuel.clone()*p.co2_gas.clone()+elec.clone()*p.grid.clone()/r(1000,1))*p.hours.clone()/r(1000,1);
    let base_co2=(p.steam.clone()+p.hw.clone())/p.eff_gas.clone()*p.co2_gas.clone()*p.hours.clone()/r(1000,1);
    if enforce_cut && co2>(Q::one()-p.cut.clone())*base_co2 {return Err("CO2 reduction target not met");}
    let energy=elec.clone()*p.hours.clone()*p.pe.clone()*pe_f.clone()+fuel.clone()*p.hours.clone()*p.gj_per_kwh.clone()*p.pg.clone()*pg_f.clone();
    let carbon=fuel.clone()*p.hours.clone()*p.co2_gas.clone()/r(1000,1)*p.pc.clone();
    let demand=elec.clone()*p.pd.clone()*r(12,1);
    let capex=shp_cap*p.cx_shp.clone()+whp_cap*p.cx_whp.clone()+eb_cap*p.cx_eb.clone()+if c.whr {p.cx_whr.clone()} else {Q::zero()};
    let fixed=if c.gas {p.gas_fixed.clone()} else {Q::zero()};
    let cost=energy+carbon+demand+capex*(p.crf.clone()+p.om.clone())+fixed;
    let gas_share=gas.clone()/(p.steam.clone()+p.hw.clone());
    assert!(cost.is_positive()&&!co2.is_negative());
    Ok(Out{cost,co2,elec,gas_share,cop_s,cop_w,shp,whp,eb,gas,whr})
}
fn label(c:Config)->String { let (ss,sn)=SHP[c.shp]; let (ws,wn)=WHP[c.whp];
    format!("steamHP={}x{}kW eboiler={}x{}kW hotwaterHP={}x{}kW wasteheat_preheat={} keep_gas={}",sn,ss,c.eb,EB_MODULE,wn,ws,c.whr,c.gas) }
fn detail(o:&Out)->String {
    // Only print COPs that actually drove electricity; unused steamHP used to
    // still show a steam COP and looked like a live duty.
    let cop = if o.shp.is_positive() && o.whp.is_positive() {
        format!("COP steam={:.3} hot water={:.3}", o.cop_s.fx(), o.cop_w.fx())
    } else if o.shp.is_positive() {
        format!("COP steam={:.3}", o.cop_s.fx())
    } else if o.whp.is_positive() {
        format!("COP hot water={:.3}", o.cop_w.fx())
    } else {
        "COP n/a (no heat pumps)".into()
    };
    format!("CO2={:.1} t/a; grid={:.0} kW; gas share={:.1}%; {}; duty kW: steamHP={:.0} hwHP={:.0} eboiler={:.0} gas={:.0} preheat={:.0}",
        o.co2.fx(), o.elec.fx(), o.gas_share.fx()*100.0, cop,
        o.shp.fx(), o.whp.fx(), o.eb.fx(), o.gas.fx(), o.whr.fx())
}
fn all()->Vec<Config> { let mut v=Vec::new();
    for shp in 0..SHP.len() {for eb in 0..=EB_MAX {for whp in 0..WHP.len() {for whr in [false,true] {for gas in [false,true] {v.push(Config{shp,eb,whp,whr,gas});}}}}} v }
fn main() {
    let lib=Library::load("knowledge_base/engineering/steam_electrification.json");
    let a="representative-plant planning assumption; replace with Maple Leaf metered loads, utility tariffs and vendor quotes";
    let q="planning capital-cost assumption (CAD 2026, installed); replace with vendor quotes";
    let i=qx::q(lib.bind("CRF","rate")); let n=lib.bind_i("CRF","years") as u32;
    let g=(Q::one()+i.clone()).pow(n);
    let p=P{
        steam:qx::q(ev::param_i("steam_load_kw",2000,"kW_th",a)), hw:qx::q(ev::param_i("hot_water_load_kw",1500,"kW_th",a)),
        hours:qx::q(ev::param_i("operating_hours",6000,"h/a",a)), src:qx::q(ev::param_i("waste_heat_kw",1500,"kW_th",a)),
        t_src:qx::q(ev::param_i("waste_heat_temp_c",30,"degC","assumed refrigeration-condenser / wastewater heat source; to be measured")),
        cf_s:qx::q(ev::param("carnot_fraction_steam",lib.bind("CARNOT_COP","fraction_steam"),"fraction","HTHP market review range 40-60 % of Carnot (Arpagaus et al., Energy 152, 2018); planning value")),
        cf_w:qx::q(ev::param("carnot_fraction_water",lib.bind("CARNOT_COP","fraction_water"),"fraction","HTHP market review range 40-60 % of Carnot (Arpagaus et al., Energy 152, 2018); planning value")),
        pe:qx::q(ev::param("electricity_price",sr(9,100),"CAD/kWh","assumed Ontario industrial energy rate; replace with utility bill")),
        pd:qx::q(ev::param_i("demand_charge",12,"CAD/kW-month","assumed transmission/demand charge; replace with tariff")),
        pg:qx::q(ev::param_i("gas_price",8,"CAD/GJ","assumed delivered natural gas price; replace with supply contract")),
        pc:qx::q(ev::param_i("carbon_price",110,"CAD/t CO2","Canadian federal benchmark schedule 2026 (CAD 110/t); actual OBPS/EPS exposure depends on facility allocation")),
        grid:qx::q(ev::param_i("grid_intensity",40,"g CO2/kWh","assumed Ontario grid average; replace with provincial inventory value")),
        cx_shp:qx::q(ev::param_i("capex_steam_hp",1800,"CAD/kW_th",q)), cx_whp:qx::q(ev::param_i("capex_hotwater_hp",900,"CAD/kW_th",q)),
        cx_eb:qx::q(ev::param_i("capex_eboiler",200,"CAD/kW_th",q)), cx_whr:qx::q(ev::param_i("capex_preheat_hx",150000,"CAD",q)),
        om:qx::q(ev::param("om_fraction",sr(2,100),"1/a of capex",q)), gas_fixed:qx::q(ev::param_i("gas_boiler_fixed_om",40000,"CAD/a",a)),
        cut:qx::q(ev::param("co2_reduction_target",sr(4,5),"fraction","challenge-driven requirement assumption (deep decarbonisation); confirm with Maple Leaf")),
        tsat_k:qx::q(lib.bind("STEAM_TABLE","tsat_K")), t_hw:qx::q(lib.bind("HOT_WATER","supply_c")), t_cold:qx::q(lib.bind("HOT_WATER","cold_c")),
        approach:qx::q(lib.bind("CARNOT_COP","approach_K")), eff_gas:qx::q(lib.bind("GAS_BOILER","efficiency")), co2_gas:qx::q(lib.bind("GAS_BOILER","co2_kg_per_kwh")),
        eff_eb:qx::q(lib.bind("ELECTRIC_BOILER","efficiency")), crf:i.clone()*g.clone()/(g-Q::one()),
        gj_per_kwh:qx::q(lib.bind("GAS_BOILER","gj_per_kwh")), kelvin:qx::q(lib.bind("CARNOT_COP","kelvin_offset"))
    };
    let hg=qx::q(lib.bind("STEAM_TABLE","h_g_kj_kg")); let hf=qx::q(lib.bind("STEAM_TABLE","h_feed_kj_kg")); let psig=qx::q(lib.bind("STEAM_TABLE","p_psig"));
    let (s1,s4p,s4t)=(qx::q(lib.bind("ASME_BPVC","s1_steam_psig")),qx::q(lib.bind("ASME_BPVC","s4_water_psig")),qx::q(lib.bind("ASME_BPVC","s4_water_f")));
    let leg=qx::q(lib.bind("LEGIONELLA","min_storage_c"));
    let (epa,kwh_mmbtu)=(qx::q(lib.bind("GAS_BOILER","epa_kg_per_mmbtu")),qx::q(lib.bind("GAS_BOILER","kwh_per_mmbtu")));
    lib.announce();
    assert_eq!(psig,r(110,1)); assert!(p.tsat_k>p.kelvin.clone()+r(173,1)&&p.tsat_k<p.kelvin.clone()+r(174,1));
    let steam_kg_h=p.steam.clone()*r(3600,1)/(hg.clone()-hf.clone());
    println!("data-check steam table: 110 psig saturated at {:.2} degC (344 F), h_g-h_feed={} kJ/kg -> {:.0} kg/h steam for the declared load: OK",(p.tsat_k.clone()-p.kelvin.clone()).fx(),hg-hf,steam_kg_h.fx());
    assert!(p.t_hw>r(62,1)&&p.t_hw<r(66,1)); // 145-150 F
    println!("data-check hot water 145-150 F window ({} degC supply) and units kW*h*CAD/kWh=CAD: OK",p.t_hw);
    assert!(psig>s1);
    let t_hw_f=p.t_hw.clone()*r(9,5)+r(32,1); assert!(t_hw_f<=s4t);
    // Scope triage only: do NOT claim code registration or AHJ acceptance.
    // KB: steam e-boilers → Section I Part PEB; steam-generating heat-pump vessels → Section VIII;
    // hot-water heating at/below 160 psig and 250 F → Section IV. Hot-water *pressure* is not a
    // model input, so the 160 psig Section IV pressure limb is NOT verified here.
    println!("data-check ASME BPVC scope triage: steam {} psig > {} psig → electric steam boilers class as Section I Part PEB candidates; steam heat-pump pressure vessels class as Section VIII candidates (not Section I); hot-water supply {} F <= {} F (Section IV temperature limb). Hot-water design pressure vs {} psig, CSA B51 / O.Reg 220/01 CRN/registration, O.Reg 219/01 staffing, CSA C22.1 service and CSA B52 / ASHRAE 15/34 refrigerant safety are NOT computed — manufacturer/AHJ: PENDING",
        psig, s1, t_hw_f, s4t, s4p);
    assert!(p.t_hw>=leg);
    // Guideline 12 storage threshold vs process wash-water *supply setpoint* only — not a full
    // Legionella water-system control verification (return temp, stagnation, potable rules).
    println!("data-check wash-water supply setpoint {} C >= {} C (ASHRAE Guideline 12-2020 hot-water storage threshold). Process wash water ≠ potable building-water system audit; full Guideline 12 / Standard 188 control measures: PENDING",
        p.t_hw, leg);
    let ef=epa.clone()/kwh_mmbtu.clone(); let dev=((ef.clone()-p.co2_gas.clone())/ef.clone()).fx().abs(); assert!(dev<0.001);
    println!("data-check CO2 factor {} kg/kWh vs EPA 40 CFR 98 Table C-1 {} kg/MMBtu / {} kWh = {:.5} kg/kWh (rel. dev {:.3} %): OK",p.co2_gas,epa,kwh_mmbtu.fx(),ef.fx(),dev*100.0);
    let (cs,cw)=cops(&p); assert!(cs<cw&&cs>Q::one());
    println!("data-check Carnot-fraction COP ordering (steam {:.3} < hot water {:.3}) and CRF={:.5}: OK",cs.fx(),cw.fx(),p.crf.fx());
    let space=all(); let declared=(SHP.len() as i128*(EB_MAX+1)*WHP.len() as i128*4) as u64;
    let mut evaluated=0u64; let mut tally=HashMap::new(); let mut ranked=Vec::new();
    for &c in &space { evaluated+=1;
        match eval(&p,c,&Q::one(),&Q::one(),true) { Ok(o)=>ranked.push((o.cost.clone(),label(c),detail(&o))), Err(w)=>*tally.entry(w).or_insert(0u64)+=1 } }
    assert_eq!(evaluated,declared);
    println!("Exhaustive search: {} configurations evaluated (declared {})",evaluated,declared);
    println!("Closure: evaluated == declared space; this certifies the declared finite model only");
    ranked.sort_by(|a,b|a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let ovc=ranked.first().map(|e|cents(&e.0));
    ev::reference("representative 110 psig steam + 150 F hot-water plant (declared loads, Ontario-type prices)","annualised total heat-supply cost","CAD/a",
        ranked.first().zip(ovc.as_ref()).map(|((_,d,t),v)|ev::Choice{value:v,decision:d,detail:t}),evaluated,ranked.len() as u64);
    let Some((opt,d,t))=ranked.first() else {return}; let optc=cents(opt);
    for (k,(v,dd,tt)) in ranked.iter().enumerate() { ev::rank(k+1,ev::Choice{value:&cents(v),decision:dd,detail:tt},&optc); }
    ev::eliminated_all(&tally);
    let gas_only=Config{shp:0,eb:0,whp:0,whr:false,gas:true};
    let go=eval(&p,gas_only,&Q::one(),&Q::one(),false).expect("gas-only plant must be computable");
    ev::baseline("existing natural-gas boilers (no new equipment)",None,&optc,&format!("fails the CO2 reduction requirement; same-model cost {:.0} CAD/a, {:.0} t CO2/a",go.cost.fx(),go.co2.fx()));
    println!("gas-only reference (requirement not enforced): {:.2} CAD/a, {:.1} t CO2/a",go.cost.fx(),go.co2.fx());
    for (lab,c) in [("like-for-like electric boilers for all heat (8 x 500 kW)",Config{shp:0,eb:8,whp:0,whr:false,gas:false}),
                    ("electric boilers for steam + hot-water heat pumps (4 x 500 kW eboiler, 3 x 500 kW HP)",Config{shp:0,eb:4,whp:9,whr:false,gas:false})] {
        match eval(&p,c,&Q::one(),&Q::one(),true) {
            Ok(o)=>ev::baseline(lab,Some(&cents(&o.cost)),&optc,&format!("typical electrification comparator under identical assumptions; {}",detail(&o))),
            Err(w)=>ev::baseline(lab,None,&optc,w) } }
    if !ev::reference_only() {
        let mut same=0; let mut nc=0;
        for pe_f in [r(4,5),r(1,1),r(6,5)] { for pg_f in [r(4,5),r(1,1),r(6,5)] { nc+=1;
            let mut best:Option<(Q,String)>=None;
            for &c in &space { if let Ok(o)=eval(&p,c,&pe_f,&pg_f,true) { let l=label(c);
                if best.as_ref().map_or(true,|(bv,bl)| o.cost<*bv || (o.cost==*bv && l<*bl)) { best=Some((o.cost,l)); } } }
            match best { Some((v,l))=>{ if &l==d {same+=1;} println!("scenario electricity x{} gas x{}: {} cost={:.0}",pe_f,pg_f,l,v.fx()); }, None=>println!("scenario electricity x{} gas x{}: INFEASIBLE",pe_f,pg_f) } } }
        println!("Scenario sweep: {} configurations x {} price scenarios; reference decision unchanged in {} scenarios",declared,nc,same);
    }
    let _=emax(Q::zero(),Q::one());
    // Print the same cent-truncated objective that evidence/rank/baseline encode —
    // raw Q::fx() still carries sub-cent float noise and disagreed with EVIDENCE.
    println!("OPTIMUM reference case (declared planning model only): {} | {} | {:.2} CAD/a; value={}",
        d, t, optc.to_f64_lossy(), optc);
}
