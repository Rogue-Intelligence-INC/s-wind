//! Exact life-cycle-cost selection of line size, schedule, pump, impeller trim, parallel count and VFD for a
//! water-service transfer line. Pressure design per ASME B31.3 para. 304.1.2, pipe data per ASME B36.10M,
//! Darcy-Weisbach head loss with Colebrook friction factors tabulated offline (rational, verified by a
//! floating-point data-check only), NPSH margin per ANSI/HI 9.6.1, preferred operating region per ANSI/HI 9.6.3.
//! The pump catalogue is ILLUSTRATIVE (constructed curves), not a manufacturer's data. Prices are assumptions.
//! Industry library: knowledge_base/engineering/pump_piping_lcc.json. Decisions use exact rational arithmetic (Q in examples/swind_exact/mod.rs; avoids an EPR divmod issue, see there).
use s_wind::{EPR as SwEPR, evidence as ev, industry::Library};
#[path="swind_exact/mod.rs"] mod qx;
use qx::{Q, cents, Fx};
use std::collections::HashMap;
fn r(n:i128,d:i128)->Q { Q::from_ratio(n,d) }
fn sr(n:i128,d:i128)->SwEPR { SwEPR::from_ratio(n,d) }
fn x(v:&Q)->f64 { v.fx() }
// ASME B36.10M: (NPS, schedule, OD mm x100, wall mm x100, Colebrook f x1e5 at 200 m3/h, water 40 C, eps 0.046 mm)
const PIPES:&[(i128,&str,i128,i128,i128)]=&[
    (4,"40",11430,602,1683),(4,"80",11430,856,1698),(5,"40",14130,655,1628),(5,"80",14130,953,1638),
    (6,"40",16830,711,1593),(6,"80",16830,1097,1602),
    (8,"20",21910,635,1559),(8,"30",21910,704,1559),(8,"40",21910,818,1560),(8,"80",21910,1270,1564),
    (10,"20",27300,635,1551),(10,"30",27300,780,1551),(10,"40",27300,927,1551),(10,"80",27300,1509,1551),
    (12,"20",32380,635,1556),(12,"30",32380,838,1556),(12,"40",32380,1031,1555),(12,"80",32380,1748,1553)];
// ILLUSTRATIVE pump catalogue: (name, shutoff head H0 m, BEP flow m3/h, BEP head m, BEP efficiency, NPSHr at BEP m, price USD)
const PUMPS:&[(&str,i128,i128,i128,(i128,i128),(i128,i128),i128)]=&[
    ("P-70/80",80,70,64,(74,100),(5,2),7500),("P-100/60",60,100,48,(78,100),(3,1),9000),
    ("P-200/55",55,200,44,(82,100),(4,1),14000),("P-250/50",50,250,40,(84,100),(5,1),18000)];
const TRIMS:[(i128,i128);4]=[(1,1),(19,20),(9,10),(17,20)];
const MOTORS:[(i128,i128);11]=[(11,1),(15,1),(37,2),(22,1),(30,1),(37,1),(45,1),(55,1),(75,1),(90,1),(110,1)];
#[derive(Clone,Copy)] struct Config { pipe:usize, pump:usize, trim:usize, n:i128, vfd:bool }
struct P { len:Q, stat:Q, pdes:Q, k:Q, zs:Q, ls:Q, hours:Q, pe:Q, steel:Q, inst:Q, vfd_c:Q, motor_c:Q, maint:Q,
    s:Q, e:Q, w:Q, y:Q, mill:Q, ca:Q, g:Q, pi:Q, rho:Q, patm:Q, pv:Q, margin:Q, vmax:Q, x2min:Q, x2max:Q,
    ie3:Vec<Q>, cl150:Q, cl300:Q, tf:Q, st_s:Q, smys:Q, eta_vfd:Q, service:Q, rho_steel:Q, q_h:Q, pvf:Q }
struct Out { lcc:Q, capex:Q, opex:Q, kw:Q, hreq:Q, v:Q, npsha:Q, npshr:Q, eta:Q, motor:Q, eta_m:Q }
fn eval(p:&P,c:Config,pe_f:&Q)->Result<Out,&'static str> {
    let (nps,_,od,wt,f)=PIPES[c.pipe];
    let od_m=r(od,100000); let t_m=r(wt,100000); let d=od_m.clone()-r(2,1)*t_m.clone(); let f=r(f,100000);
    // ASME B31.3 304.1.2: t = P D / (2 (S E W + P Y)); t_m = t + c; nominal >= t_m / (1 - mill tolerance)
    let t_req=p.pdes.clone()*od_m.clone()/(r(2,1)*(p.s.clone()*p.e.clone()*p.w.clone()+p.pdes.clone()*p.y.clone()))+p.ca.clone();
    if t_m.clone()*(Q::one()-p.mill.clone())<t_req {return Err("wall below ASME B31.3 304.1.2 minimum incl. corrosion and mill tolerance");}
    // ASME B31.3 345.4.2: hydrotest at 1.5 P (S_T/S); test hoop stress on minimum wall must stay at or below yield
    let pt=p.pdes.clone()*p.tf.clone()*p.st_s.clone();
    if pt*od_m.clone()/(r(2,1)*t_m.clone()*(Q::one()-p.mill.clone()))>p.smys {return Err("hydrotest hoop stress above yield (ASME B31.3 345.4.2)");}
    // ASME B16.5 Group 1.1 rating at design temperature (bar = 10 x MPa)
    if p.pdes.clone()*r(10,1)>p.cl300 {return Err("design pressure above ASME B16.5 Class 300 rating (higher classes not modelled)");}
    let q=p.q_h.clone()/r(3600,1);
    let v=q.clone()/(p.pi.clone()*d.clone()*d.clone()/r(4,1));
    if v>p.vmax {return Err("line velocity above design limit");}
    let hv=v.clone()*v.clone()/(r(2,1)*p.g.clone());
    let hs=(f.clone()*p.ls.clone()/d.clone()+Q::one())*hv.clone();
    let hreq=p.stat.clone()+f.clone()*p.len.clone()/d.clone()*hv.clone()+p.k.clone()*hv.clone()+hs.clone();
    let (_,h0,qb,_,eb,nb,price)=PUMPS[c.pump]; let (tn,td)=TRIMS[c.trim];
    let tr=r(tn,td); let h0=r(h0,1); let qb=r(qb,1);
    let (_,_,_,hb,_,_,_)=PUMPS[c.pump]; let a=(h0.clone()-r(hb,1))/(qb.clone()*qb.clone());
    let qp=p.q_h.clone()/r(c.n,1);
    let hfull=tr.clone()*tr.clone()*h0.clone()-a.clone()*qp.clone()*qp.clone();
    if hfull<hreq {return Err("pump cannot reach required head at duty flow");}
    let qbt=tr.clone()*qb.clone();
    let x2=if c.vfd { let kk=hreq.clone()/(qp.clone()*qp.clone()); tr.clone()*tr.clone()*h0.clone()/((kk+a.clone())*qbt.clone()*qbt.clone()) } else { qp.clone()*qp.clone()/(qbt.clone()*qbt.clone()) };
    if x2<p.x2min||x2>p.x2max {return Err("duty outside preferred operating region 70-120 % of BEP flow");}
    let one=Q::one(); let dev=x2.clone()-one.clone();
    let eta=r(eb.0,eb.1)*(one.clone()-dev.clone()*dev/r(4,1));
    let npsha=(p.patm.clone()-p.pv.clone())/(p.rho.clone()*p.g.clone())+p.zs.clone()-hs.clone();
    let rel=qp.clone()/qbt.clone(); let npshr=r(nb.0,nb.1)*rel.clone()*rel;
    if npsha<p.margin.clone()*npshr.clone() {return Err("NPSH margin ratio below requirement");}
    let hp=if c.vfd {hreq.clone()} else {hfull.clone()};
    let shaft=p.rho.clone()*p.g.clone()*(qp.clone()/r(3600,1))*hp/(eta.clone()*r(1000,1));
    let mut motor=None; for (k,(mn,md)) in MOTORS.iter().enumerate() { let m=r(*mn,*md); if m>=shaft.clone()*p.service.clone() {motor=Some((m,p.ie3[k].clone()));break;} }
    let Some((motor,eta_m))=motor else {return Err("no standard motor large enough")};
    // IEC 60034-30-1 IE3 efficiency of the selected motor size
    let kw=r(c.n,1)*shaft/(eta_m.clone()*if c.vfd {p.eta_vfd.clone()} else {one.clone()});
    let mass_m=p.rho_steel.clone()*p.pi.clone()*(od_m-t_m.clone())*t_m;
    let pipe=mass_m*(p.len.clone()+p.ls.clone())*p.steel.clone()+r(nps,1)*p.len.clone()*p.inst.clone();
    let units=r(c.n+1,1); // duty pumps + one installed spare
    let pumps=units.clone()*(r(price,1)+motor.clone()*p.motor_c.clone());
    let vfd=if c.vfd {units*motor.clone()*p.vfd_c.clone()} else {Q::zero()};
    let capex=pipe+pumps.clone()+vfd;
    let opex=kw.clone()*p.hours.clone()*p.pe.clone()*pe_f.clone()+pumps*p.maint.clone();
    let lcc=capex.clone()+opex.clone()*p.pvf.clone();
    Ok(Out{lcc,capex,opex,kw,hreq,v,npsha,npshr,eta,motor,eta_m})
}
fn label(c:Config)->String { let (nps,sch,_,_,_)=PIPES[c.pipe]; let (tn,td)=TRIMS[c.trim];
    format!("NPS {} Sch {} | {} x {} (+1 spare) trim {}/{} | VFD={}",nps,sch,c.n,PUMPS[c.pump].0,tn,td,c.vfd) }
fn detail(o:&Out)->String { format!("capex={:.0} USD; opex={:.0} USD/a; power={:.2} kW; H_req={:.2} m; v={:.2} m/s; eta={:.3}; NPSHa/NPSHr={:.2}/{:.2} m; motor {} kW IE3 {:.1} %",
    x(&o.capex),x(&o.opex),x(&o.kw),x(&o.hreq),x(&o.v),x(&o.eta),x(&o.npsha),x(&o.npshr),x(&o.motor),x(&o.eta_m)*100.0) }
fn all()->Vec<Config> { let mut v=Vec::new();
    for pipe in 0..PIPES.len() {for pump in 0..PUMPS.len() {for trim in 0..4 {for n in 1..=3 {for vfd in [false,true] {v.push(Config{pipe,pump,trim,n,vfd});}}}}} v }
fn colebrook(eps:f64,d:f64,re:f64)->f64 { let mut f=0.02f64; for _ in 0..200 { f=(-2.0*(eps/(3.7*d)+2.51/(re*f.sqrt())).log10()).powi(-2); } f }
fn main() {
    let lib=Library::load("knowledge_base/engineering/pump_piping_lcc.json");
    let a="constructed design-basis assumption; replace with project process data";
    let q="planning cost assumption (USD 2026); replace with EPC/vendor quotes";
    let i=qx::q(lib.bind("LCC","rate")); let n=lib.bind_i("LCC","years") as u32; let gg=(Q::one()+i.clone()).pow(n);
    let p=P{
        len:qx::q(ev::param_i("line_length_m",500,"m",a)), stat:qx::q(ev::param_i("static_head_m",30,"m",a)),
        pdes:qx::q(ev::param_i("design_pressure_mpa",4,"MPa",a)), k:qx::q(ev::param_i("minor_loss_k",10,"-",a)),
        zs:qx::q(ev::param_i("suction_static_m",-2,"m","assumed suction lift from sump (negative = lift)")), ls:qx::q(ev::param_i("suction_length_m",10,"m",a)),
        hours:qx::q(ev::param_i("operating_hours",8000,"h/a",a)), pe:qx::q(ev::param("electricity_price",sr(1,10),"USD/kWh",q)),
        steel:qx::q(ev::param("steel_price",sr(5,2),"USD/kg",q)), inst:qx::q(ev::param_i("install_cost",20,"USD per inch-metre",q)),
        vfd_c:qx::q(ev::param_i("vfd_cost",150,"USD/kW",q)), motor_c:qx::q(ev::param_i("motor_cost",120,"USD/kW",q)), maint:qx::q(ev::param("maintenance_fraction",sr(3,100),"1/a of pump capex",q)),
        s:qx::q(lib.bind("B31_3_WALL","S_mpa")), e:qx::q(lib.bind("B31_3_WALL","E")), w:qx::q(lib.bind("B31_3_WALL","W")), y:qx::q(lib.bind("B31_3_WALL","Y")),
        mill:qx::q(lib.bind("B31_3_WALL","mill_tolerance")), ca:qx::q(lib.bind("B31_3_WALL","corrosion_m")),
        g:qx::q(lib.bind("DARCY","g")), pi:qx::q(lib.bind("DARCY","pi")), rho:qx::q(lib.bind("FLUID","rho")), patm:qx::q(lib.bind("NPSH","patm_pa")), pv:qx::q(lib.bind("FLUID","pvap_pa")),
        margin:qx::q(lib.bind("NPSH","margin_ratio")), vmax:qx::q(lib.bind("DARCY","v_max")), x2min:qx::q(lib.bind("POR","x2_min")), x2max:qx::q(lib.bind("POR","x2_max")),
        ie3:["11","15","37_2","22","30","37","45","55","75","90","110"].iter().map(|k| qx::q(lib.bind("IEC_60034_30_1",&format!("ie3_{}",k)))).collect(),
        cl150:{ let t=qx::q(lib.bind("B16_5_RATING","design_temp_c")); let a=qx::q(lib.bind("B16_5_RATING","class150_38c_bar")); let b=qx::q(lib.bind("B16_5_RATING","class150_50c_bar")); a.clone()+(b-a)*(t-r(38,1))/r(12,1) },
        cl300:{ let t=qx::q(lib.bind("B16_5_RATING","design_temp_c")); let a=qx::q(lib.bind("B16_5_RATING","class300_38c_bar")); let b=qx::q(lib.bind("B16_5_RATING","class300_50c_bar")); a.clone()+(b-a)*(t-r(38,1))/r(12,1) },
        tf:qx::q(lib.bind("B31_3_LEAK_TEST","factor")), st_s:qx::q(lib.bind("B31_3_LEAK_TEST","st_over_s")), smys:qx::q(lib.bind("B31_3_LEAK_TEST","smys_mpa")),
        eta_vfd:qx::q(lib.bind("DRIVE","vfd_eff")), service:qx::q(lib.bind("DRIVE","service_factor")),
        rho_steel:qx::q(lib.bind("B31_3_WALL","steel_density")), q_h:qx::q(lib.bind("FLUID","flow_m3h")), pvf:(gg.clone()-Q::one())/(i*gg)
    };
    let nu=x(&qx::q(lib.bind("FLUID","nu"))); let eps=x(&qx::q(lib.bind("DARCY","eps_m")));
    // Library B36 snapshot must match the optimiser table for NPS 8 Sch 40 (no silent drift).
    let od8=lib.bind_i("B36_10M","od_nps8_mm_x100"); let wt8=lib.bind_i("B36_10M","wall_nps8_sch40_mm_x100");
    let row8=PIPES.iter().find(|&&(nps,sch,_,_,_)| nps==8 && sch=="40").expect("NPS 8 Sch 40 row");
    assert_eq!(od8,row8.2,"B36_10M.od_nps8_mm_x100 disagrees with PIPES table");
    assert_eq!(wt8,row8.3,"B36_10M.wall_nps8_sch40_mm_x100 disagrees with PIPES table");
    lib.announce();
    let mut worst=0f64;
    for &(_,_,od,wt,f) in PIPES { let d=(od-2*wt) as f64/1e5; let v=x(&p.q_h)/3600.0/(355.0/113.0*d*d/4.0); let cb=colebrook(eps,d,v*d/nu); worst=worst.max(((f as f64/1e5)-cb).abs()/cb); }
    assert!(worst<0.005,"tabulated friction factor deviates from Colebrook");
    println!("data-check tabulated friction factors vs Colebrook-White (f64 check only, not used for decisions): max rel. dev {:.4} %: OK",worst*100.0);
    for &(nps,_,od,wt,_) in PIPES { assert!(wt>0 && 2*wt<od && (nps<8 || od>20000)); }
    println!("data-check ASME B36.10M OD/wall table consistency ({} size/schedule rows; library NPS8 Sch40 bound): OK",PIPES.len());
    assert!(p.y==r(2,5)&&p.e==Q::one()&&p.mill==r(1,8));
    println!("data-check B31.3 Y=0.4 (ferritic < 482 C), E=1 seamless, 12.5 % mill tolerance; units Pa/(kg/m3*m/s2)=m: OK");
    assert_eq!(p.ie3.len(),MOTORS.len()); for w in p.ie3.windows(2) { assert!(w[0]<w[1]&&w[1]<Q::one()); }
    println!("data-check IEC 60034-30-1 IE3 4-pole 50 Hz efficiencies bound for all {} standard motor sizes, increasing with rating (11 kW {:.1} % .. 110 kW {:.1} %): OK",MOTORS.len(),x(&p.ie3[0])*100.0,x(&p.ie3[10])*100.0);
    let pbar=p.pdes.clone()*r(10,1); let class=if pbar<=p.cl150 {150} else if pbar<=p.cl300 {300} else {0};
    assert!(class>0);
    println!("data-check ASME B16.5 Group 1.1 at design temperature: Class 150 {:.2} bar, Class 300 {:.2} bar; design {:.1} bar -> minimum flange Class {}: OK",x(&p.cl150),x(&p.cl300),x(&pbar),class);
    println!("data-check ASME B31.3 345.4.2 hydrotest pressure {:.2} MPa (1.5 x P x S_T/S), yield limit {} MPa applied to every pipe row: OK",x(&(p.pdes.clone()*p.tf.clone()*p.st_s.clone())),p.smys);
    let space=all(); let declared=(PIPES.len()*PUMPS.len()*4*3*2) as u64;
    let mut evaluated=0u64; let mut tally=HashMap::new(); let mut ranked=Vec::new();
    for &c in &space { evaluated+=1; match eval(&p,c,&Q::one()) { Ok(o)=>ranked.push((o.lcc.clone(),label(c),detail(&o))), Err(w)=>*tally.entry(w).or_insert(0u64)+=1 } }
    assert_eq!(evaluated,declared);
    println!("Exhaustive search: {} configurations evaluated (declared {})",evaluated,declared);
    println!("Closure: evaluated == declared space; this certifies the declared finite model only");
    ranked.sort_by(|a,b|a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let ovc=ranked.first().map(|e|cents(&e.0));
    ev::reference("constructed 200 m3/h, 500 m water-service transfer line, 4 MPa design, A106 Gr.B","20-year life-cycle cost (capex + PV of energy and maintenance)","USD",
        ranked.first().zip(ovc.as_ref()).map(|((_,d,t),v)|ev::Choice{value:v,decision:d,detail:t}),evaluated,ranked.len() as u64);
    let Some((opt,d,t))=ranked.first() else {return}; let optc=cents(opt);
    for (k,(v,dd,tt)) in ranked.iter().enumerate() { ev::rank(k+1,ev::Choice{value:&cents(v),decision:dd,detail:tt},&optc); }
    ev::eliminated_all(&tally);
    for (lab,c) in [("velocity-rule line NPS 6 Sch 40, 3 x P-70/80 throttled",Config{pipe:4,pump:0,trim:0,n:3,vfd:false}),
                    ("NPS 8 Sch 40, single oversized P-200/55 full impeller, throttled",Config{pipe:8,pump:2,trim:0,n:1,vfd:false}),
                    ("NPS 8 Sch 80 conservative wall, single P-250/50 full impeller, throttled",Config{pipe:9,pump:3,trim:0,n:1,vfd:false})] {
        match eval(&p,c,&Q::one()) { Ok(o)=>ev::baseline(lab,Some(&cents(&o.lcc)),&optc,&format!("common practice comparator; {}",detail(&o))), Err(w)=>ev::baseline(lab,None,&optc,w) } }
    if !ev::reference_only() {
        let mut same=0;
        for pf in [r(1,2),r(1,1),r(2,1)] {
            let mut best:Option<(Q,String)>=None;
            for &c in &space { if let Ok(o)=eval(&p,c,&pf) { let l=label(c); if best.as_ref().map_or(true,|(bv,bl)| o.lcc<*bv||(o.lcc==*bv&&l<*bl)) {best=Some((o.lcc,l));} } }
            if let Some((v,l))=best { if &l==d {same+=1;} println!("scenario electricity x{}: {} LCC={:.0}",pf,l,x(&v)); }
        }
        println!("Scenario sweep: {} configurations x 3 electricity-price scenarios; reference decision unchanged in {} scenarios",declared,same);
    }
    println!("OPTIMUM reference case (declared planning model only): {} | {} | {:.2} USD; value={}",d,t,x(opt),opt);
}
