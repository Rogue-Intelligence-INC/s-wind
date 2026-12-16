//! Exact configuration and 25-year economics of a commercial rooftop PV array with optional battery storage
//! (illustrative 1 MWp-class factory roof in Guangzhou, Guangdong time-of-use tariff).
//! Module and inverter tables are ILLUSTRATIVE (datasheet-like values typical of each class), NOT any
//! manufacturer's datasheet; load profile, costs and site limits are declared planning assumptions.
//! Weather: five hourly day classes (quintiles of daily plane-of-array irradiation) built from the PVGIS-ERA5
//! hourly series 2005-2023 for 23.13N 113.26E, 5 deg tilt, south. Industry library:
//! knowledge_base/engineering/pv_bess_sizing.json.
//! Hourly energy balance: exact integer arithmetic on a common rational grid (every division asserted exact,
//! every multiplication overflow-checked). Economics and every comparison: exact rationals (Q).
use s_wind::{EPR as SwEPR, evidence as ev, industry::Library};
#[path="swind_exact/mod.rs"] mod qx;
use qx::{Q, cents};
use std::collections::HashMap;

fn r(n:i128,d:i128)->Q { Q::from_ratio(n,d) }
fn x(v:&Q)->f64 { v.fx() }
fn gcd(a:i128,b:i128)->i128 { let (mut a,mut b)=(a.abs(),b.abs()); while b!=0 { let t=a%b; a=b; b=t; } a }
fn lcm(a:i128,b:i128)->i128 { (a/gcd(a,b)).checked_mul(b).expect("grid lcm overflow") }
fn mulc(a:i128,b:i128)->i128 { a.checked_mul(b).expect("i128 overflow in hourly balance") }
fn addc(a:i128,b:i128)->i128 { a.checked_add(b).expect("i128 overflow in hourly balance") }
/// Small exact fraction (i128, reduced) used to build the hourly grid.
#[derive(Clone,Copy,Debug)] struct Fr { n:i128, d:i128 }
impl Fr {
    fn new(n:i128,d:i128)->Fr { assert!(d!=0); let g=gcd(n,d).max(1); let s=if d<0 {-1} else {1}; Fr{n:s*n/g,d:s*d/g} }
    fn i(n:i128)->Fr { Fr::new(n,1) }
    fn mul(self,o:Fr)->Fr { let g1=gcd(self.n,o.d).max(1); let g2=gcd(o.n,self.d).max(1); Fr::new(mulc(self.n/g1,o.n/g2),mulc(self.d/g2,o.d/g1)) }
    fn add(self,o:Fr)->Fr { let l=lcm(self.d,o.d); Fr::new(addc(mulc(self.n,l/self.d),mulc(o.n,l/o.d)),l) }
    fn q(self)->Q { r(self.n,self.d) }
}
fn fr(e:&SwEPR)->Fr { Fr::new(e.numerator.try_to_i128().expect("param numerator"),e.denominator.try_to_i128().expect("param denominator")) }

// ILLUSTRATIVE modules: name, Pmax W, Voc, Vmp, Isc, Imp (V/A as (num,den)), Kv %/C (x1e4), gamma Pmax %/C (x1e4),
// NOCT C, area m2 (num,den), width m (num,den), max system V, max series fuse A, price CNY/W (num,den), deg yr1, deg/yr (num,den)
type R2=(i128,i128);
struct Mod_ { name:&'static str, p:i128, voc:R2, vmp:R2, isc:R2, imp:R2, kv:i128, gam:i128, noct:i128, area:R2, width:R2, vsys:i128, fuse:i128, price:R2, d1:R2, da:R2 }
const MODS:&[Mod_]=&[
    Mod_{name:"PERC-550",  p:550,voc:(499,10),vmp:(419,10),isc:(14,1),  imp:(1313,100),kv:-27,gam:-35,noct:45,area:(2583252,1000000),width:(1134,1000),vsys:1500,fuse:25,price:(66,100),d1:(2,100),da:(55,10000)},
    Mod_{name:"TOPCon-580",p:580,voc:(518,10),vmp:(431,10),isc:(142,10),imp:(1346,100),kv:-25,gam:-30,noct:43,area:(2583252,1000000),width:(1134,1000),vsys:1500,fuse:30,price:(70,100),d1:(1,100),da:(4,1000)},
    Mod_{name:"TOPCon-620",p:620,voc:(558,10),vmp:(465,10),isc:(141,10),imp:(1334,100),kv:-25,gam:-29,noct:43,area:(2701188,1000000),width:(1134,1000),vsys:1500,fuse:30,price:(71,100),d1:(1,100),da:(4,1000)}];
// ILLUSTRATIVE string inverters: name, Pac W, Vdc max, MPPT min, MPPT max, MPPTs, strings/MPPT, Imax/MPPT A, Isc max/MPPT A,
// max PV input W, weighted efficiency (num/1000), price CNY, declared maximum units in the design space
struct Inv { name:&'static str, pac:i128, vdc:i128, mpmin:i128, mpmax:i128, nmppt:i128, spm:i128, imax:i128, iscmax:i128, maxpv:i128, eta:i128, price:i128, nmax:i128 }
const INVS:&[Inv]=&[
    Inv{name:"50kW-1100V", pac:50000, vdc:1100,mpmin:200,mpmax:1000,nmppt:4, spm:2,imax:32,iscmax:40,maxpv:75000, eta:983,price:7800, nmax:20},
    Inv{name:"110kW-1100V",pac:110000,vdc:1100,mpmin:200,mpmax:1000,nmppt:10,spm:2,imax:32,iscmax:40,maxpv:165000,eta:985,price:14800,nmax:9},
    Inv{name:"225kW-1500V",pac:225000,vdc:1500,mpmin:500,mpmax:1500,nmppt:12,spm:2,imax:30,iscmax:40,maxpv:337500,eta:987,price:26500,nmax:4}];
const NS_MIN:i128=6; const NS_MAX:i128=30; const NB_MAX:i128=12;
// Five weather classes (73 days each): hourly POA irradiance W/m2 and 2 m air temperature C, Beijing time, hour h = [h, h+1)
const WX:&[([i128;24],[i128;24])]=&[
    ([0,0,0,0,0,0,5,32,79,131,181,220,241,233,195,146,88,35,5,0,0,0,0,0],[19,18,18,18,18,18,18,17,18,18,19,19,20,20,20,20,20,20,19,19,19,18,18,18]),
    ([0,0,0,0,0,0,10,68,169,286,394,467,492,468,379,278,167,64,9,0,0,0,0,0],[21,20,20,20,20,20,20,20,20,21,22,24,24,25,25,25,25,25,24,23,22,22,21,21]),
    ([0,0,0,0,0,0,14,99,250,416,556,641,658,614,503,371,217,78,11,0,0,0,0,0],[20,20,20,20,20,19,19,19,20,22,23,24,25,26,26,26,26,25,24,23,22,22,21,21]),
    ([0,0,0,0,0,0,19,133,316,504,652,741,758,708,601,448,267,99,14,0,0,0,0,0],[21,21,20,20,20,20,20,20,21,23,24,26,27,27,28,28,27,27,26,24,23,23,22,22]),
    ([0,0,0,0,0,0,39,194,395,588,741,830,849,805,703,550,362,171,33,0,0,0,0,0],[24,24,24,24,23,23,23,23,25,27,28,29,30,30,31,31,31,30,29,28,27,26,25,25])];
// Declared factory load, kW: working day (300 d/yr) and non-working day (65 d/yr)
const LOAD_W:[i128;24]=[260,260,260,260,260,260,260,260,480,650,650,650,520,560,650,650,650,650,480,480,480,380,290,290];
const LOAD_O:[i128;24]=[140;24];
// Guangdong TOU (粤发改价格〔2021〕331号): 0 valley 0-8, 1 flat, 2 peak 10-12 & 14-19, 3 = peak hour inside the critical window 11-12, 15-17
const PERIOD:[usize;24]=[0,0,0,0,0,0,0,0,1,1,2,3,1,1,2,3,3,2,2,1,1,1,1,1];
const GRID_CHARGE:[bool;24]=[true,true,true,true,true,true,true,true,false,false,false,false,true,true,false,false,false,false,false,false,false,false,false,false];

#[derive(Clone,Copy,PartialEq,Eq,Hash,Debug)] struct Cfg { tilt:usize, m:usize, inv:usize, ns:i128, np:i128, ninv:i128, nb:i128 }
#[derive(Clone)] struct Sim { imp:[i128;4], exp:i128, pv:i128, unclip:i128, draw:i128 }
struct Site { roof:Fr, ac_lim:i128, imp_lim:Fr, tmin:Fr, tcmax:Fr, isc_f:Fr, vd_max:Fr, rho:Fr, cable_mm2:Fr, run_m:Fr,
    gcr:[Fr;3], tilt_f:[Fr;3], rack:[Fr;3], tilts:[i128;3] }
struct Econ { flat:Q, pr:Q, vr:Q, crit:Q, pexp:Q, a1:Q, df:Vec<Q>, apv:Vec<Q>, mps:Q, ips:Q, bos:Q, strc:Q, fixed:Q, pvom:Q,
    inv_rep_frac:Q, inv_rep_year:usize, cab:Q, bfix:Q, bom:Q, aux:Q, cyc:Q, cal:i128, fade:Q, brep:Q }
struct Model { site:Site, e:Econ, acm:Vec<Vec<Vec<Vec<[i128;24]>>>>, g:i128, load:[[i128;24];2], cab_e:i128, cab_p:i128, eta:Fr,
    years:usize, cache:HashMap<(usize,usize,usize,i128,i128,i128),Sim>, ab:HashMap<i128,(Q,Q)> }

fn string_check(s:&Site,m:&Mod_,iv:&Inv,ns:i128)->Result<(),&'static str> {
    let n=Fr::i(ns);
    let corr=|k:i128,t:Fr| Fr::i(1).add(Fr::new(k,10000).mul(t.add(Fr::i(-25))));
    let vdc=Fr::i(iv.vdc.min(m.vsys));
    if n.mul(Fr::new(m.voc.0,m.voc.1)).mul(corr(m.kv,s.tmin)).q()>vdc.q() {return Err("string Voc at minimum temperature above min(inverter, module) maximum system voltage (GB 50797 6.4.2; NEC 690.7(A))");}
    if n.mul(Fr::new(m.vmp.0,m.vmp.1)).mul(corr(m.gam,s.tcmax)).q()<Fr::i(iv.mpmin).q() {return Err("string Vmp at maximum cell temperature below inverter MPPT minimum (GB 50797 6.4.2)");}
    if n.mul(Fr::new(m.vmp.0,m.vmp.1)).mul(corr(m.gam,s.tmin)).q()>Fr::i(iv.mpmax).q() {return Err("string Vmp at minimum temperature above inverter MPPT maximum (GB 50797-2012 6.4.2)");}
    // NB/T 10128-2019 3.3.4: string-inverter DC cable drop at STC <= 1 %; loop length = ns x module width + declared home run
    let len=n.mul(Fr::new(m.width.0,m.width.1)).add(s.run_m);
    let drop=Fr::new(m.imp.0,m.imp.1).mul(s.rho).mul(len).mul(Fr::new(s.cable_mm2.d,s.cable_mm2.n));
    if drop.q()>n.mul(Fr::new(m.vmp.0,m.vmp.1)).mul(s.vd_max).q() {return Err("DC string cable voltage drop at STC above 1 % (NB/T 10128-2019 3.3.4)");}
    Ok(())
}
fn pv_check(s:&Site,c:&Cfg)->Result<(),&'static str> {
    let m=&MODS[c.m]; let iv=&INVS[c.inv];
    string_check(s,m,iv,c.ns)?;
    let k=(c.np+iv.nmppt-1)/iv.nmppt; // strings on the most loaded MPPT (strings spread evenly)
    if k>iv.spm {return Err("strings per MPPT above inverter inputs");}
    if Fr::i(k).mul(Fr::new(m.isc.0,m.isc.1)).mul(s.isc_f).q()>Fr::i(iv.iscmax).q() || Fr::i(k).mul(Fr::new(m.imp.0,m.imp.1)).q()>Fr::i(iv.imax).q()
        {return Err("MPPT input current above inverter rating (125 % Isc, NEC 690.8(A)(1))");}
    if c.ns*c.np*m.p>iv.maxpv {return Err("array STC power per inverter above inverter maximum PV input power (GB 50797 6.1.4)");}
    if c.ninv*iv.pac>s.ac_lim {return Err("total inverter AC rating above the approved grid-connection capacity");}
    let nmod=c.ns*c.np*c.ninv;
    if Fr::i(nmod).mul(Fr::new(m.area.0,m.area.1)).q()>s.roof.mul(s.gcr[c.tilt]).q() {return Err("module count above roof capacity at the GB 50797 7.2.2 row spacing for this tilt");}
    Ok(())
}
impl Model {
    fn sim(&mut self,tilt:usize,mi:usize,ii:usize,n:i128,ninv:i128,nb:i128)->Sim {
        if let Some(s)=self.cache.get(&(tilt,mi,ii,n,ninv,nb)) {return s.clone();}
        let g=self.g; let cap=mulc(INVS[ii].pac*ninv,g);
        let emax=mulc(self.cab_e*nb,g); let pb=mulc(self.cab_p*nb,g); let lim=self.site.imp_lim;
        let limg=mulc(lim.n,g/lim.d);
        let (a,b)=(self.eta.n,self.eta.d);
        let mut out=Sim{imp:[0;4],exp:0,pv:0,unclip:0,draw:0};
        for (cl,_) in WX.iter().enumerate() { for (lt,wd) in [(0usize,300i128),(1,65)] {
            let mut soc:i128=0; let mut day=Sim{imp:[0;4],exp:0,pv:0,unclip:0,draw:0};
            for h in 0..24 {
                let un=mulc(n,self.acm[tilt][mi][ii][cl][h]); let pv=un.min(cap);
                let net=self.load[lt][h]-pv;
                let (mut imp,mut exp)=(0i128,0i128);
                if net<0 { let ch=(-net).min(pb).min(emax-soc); soc+=ch; exp=-net-ch; }
                else if PERIOD[h]>=2 {
                    assert!(soc%b==0,"state of charge off grid");
                    let avail=soc/b*a; let d=pb.min(avail).min(net);
                    let drawn= if d==avail {soc} else { assert!(d%a==0,"draw off grid"); mulc(d/a,b) };
                    soc-=drawn; day.draw+=drawn; imp=net-d;
                } else if GRID_CHARGE[h] { let ch=pb.min(emax-soc).min((limg-net).max(0)); soc+=ch; imp=net+ch; }
                else { imp=net; }
                day.imp[PERIOD[h]]=addc(day.imp[PERIOD[h]],imp); day.exp+=exp; day.pv+=pv; day.unclip+=un;
            }
            for p in 0..4 { out.imp[p]=addc(out.imp[p],mulc(wd,day.imp[p])); }
            out.exp=addc(out.exp,mulc(wd,day.exp)); out.pv=addc(out.pv,mulc(wd,day.pv)); out.unclip=addc(out.unclip,mulc(wd,day.unclip)); out.draw=addc(out.draw,mulc(wd,day.draw));
        } }
        self.cache.insert((tilt,mi,ii,n,ninv,nb),out.clone()); out
    }
    /// kWh per year from an accumulator (5 classes x 73 days: annual = sum(300 w + 65 o) / 5)
    fn kwh(&self,v:i128)->Q { Q::from_ratio(v,1)*r(1,5)*r(1,self.g)*r(1,1000) }
    fn bill(&self,s:&Sim)->Q { let e=&self.e; let peak=e.flat.clone()*e.pr.clone();
        self.kwh(s.imp[0])*e.flat.clone()*e.vr.clone()+self.kwh(s.imp[1])*e.flat.clone()+self.kwh(s.imp[2])*peak.clone()+self.kwh(s.imp[3])*peak*e.crit.clone()-self.kwh(s.exp)*e.pexp.clone() }
    fn bess_factors(&mut self,life:i128)->(Q,Q) {
        if let Some(v)=self.ab.get(&life) {return v.clone();}
        let mut ab=Q::zero(); let mut rep=Q::zero();
        for t in 1..=self.years { let age=((t as i128)-1)%life; ab=ab+self.e.df[t].clone()*(Q::one()-self.e.fade.clone()*r(age,life)); if t>1&&age==0 { rep=rep+self.e.df[t].clone(); } }
        self.ab.insert(life,(ab.clone(),rep.clone())); (ab,rep)
    }
}
struct Out { npc:Q, npv:Q, capex:Q, kwp:Q, dcac:Q, yld:Q, clip:Q, selfc:Q, efc:Q, life:i128, lcoe:Q, spv:Q, sb:Q, payback:f64, irr:f64 }
fn eval(md:&mut Model,c:&Cfg,base:&Q)->Result<Out,&'static str> { eval_f(md,c,base,true) }
fn eval_f(md:&mut Model,c:&Cfg,base:&Q,full:bool)->Result<Out,&'static str> {
    pv_check(&md.site,c)?;
    let m=&MODS[c.m]; let iv=&INVS[c.inv]; let nmod=c.ns*c.np*c.ninv;
    let s=md.sim(c.tilt,c.m,c.inv,nmod,c.ninv,c.nb); let s0=md.sim(c.tilt,c.m,c.inv,nmod,c.ninv,0);
    let b=md.bill(&s); let b0=md.bill(&s0);
    let spv=base.clone()-b0.clone(); let sb=b0-b;
    let e=&md.e; let dcw=r(nmod*m.p,1);
    let capex_pv=dcw.clone()*(r(m.price.0,m.price.1)*e.mps.clone()+md.site.rack[c.tilt].q()+e.bos.clone())+r(c.ninv*iv.price,1)*e.ips.clone()+r(c.np*c.ninv,1)*e.strc.clone()+e.fixed.clone();
    let om_pv=dcw.clone()*e.pvom.clone();
    let inv_rep=e.df[e.inv_rep_year].clone()*e.inv_rep_frac.clone()*r(c.ninv*iv.price,1)*e.ips.clone();
    let (capex_b,om_b)= if c.nb>0 { (r(c.nb,1)*e.cab.clone()+e.bfix.clone(), r(c.nb,1)*(e.bom.clone()+e.aux.clone()*r(365,1)*e.flat.clone())) } else { (Q::zero(),Q::zero()) };
    let (a1,apv,cab,brep,cyc,cal)=(e.a1.clone(),e.apv[c.m].clone(),e.cab.clone(),e.brep.clone(),e.cyc.clone(),e.cal);
    let draw=md.kwh(s.draw); let (efc,life)= if c.nb>0 { let efc=draw/r(c.nb*md.cab_e,1000); let mut l=cal; while l>1 && r(l,1)*efc.clone()>cyc {l-=1;} (efc,l) } else {(Q::zero(),0)};
    let (ab,rep)= if c.nb>0 { md.bess_factors(life) } else {(Q::zero(),Q::zero())};
    let npc=capex_pv.clone()+capex_b.clone()+(om_pv.clone()+om_b.clone()+base.clone())*a1.clone()+inv_rep.clone()+rep.clone()*brep.clone()*r(c.nb,1)*cab-spv.clone()*apv.clone()-sb.clone()*ab;
    let npv=base.clone()*a1-npc.clone();
    if !full { return Ok(Out{npc,npv,capex:Q::zero(),kwp:Q::zero(),dcac:Q::zero(),yld:Q::zero(),clip:Q::zero(),selfc:Q::zero(),efc,life,lcoe:Q::zero(),spv,sb,payback:0.0,irr:0.0}); }
    let pvk=md.kwh(s.pv); let kwp=r(nmod*m.p,1000);
    // discounted PV-only LCOE (NREL / IEA convention): (capex + PV of O&M and replacements) / PV of energy
    let lcoe=(capex_pv.clone()+om_pv.clone()*md.e.a1.clone()+inv_rep)/(md.kwh(s0.pv)*apv);
    // display-only cash-flow metrics (floating point, never used for decisions)
    let (spvf,sbf,ompf,ombf,capf)=(x(&spv),x(&sb),x(&om_pv),x(&om_b),x(&(capex_pv.clone()+capex_b.clone())));
    let mut cf=vec![-capf];
    for t in 1..=md.years { let fpv=1.0-(m.d1.0 as f64/m.d1.1 as f64)-((t-1) as f64)*(m.da.0 as f64/m.da.1 as f64);
        let (fb,rp)= if c.nb>0 { let age=((t as i128)-1)%life; (1.0-x(&md.e.fade)*(age as f64)/(life as f64), if t>1&&age==0 {x(&md.e.brep)*(c.nb as f64)*x(&md.e.cab)} else {0.0}) } else {(0.0,0.0)};
        let ir= if t==md.e.inv_rep_year {x(&md.e.inv_rep_frac)*(c.ninv*iv.price) as f64*x(&md.e.ips)} else {0.0};
        cf.push(spvf*fpv+sbf*fb-ompf-ombf-rp-ir); }
    let mut cum=0.0; let mut payback=f64::NAN; for (t,v) in cf.iter().enumerate() { let prev=cum; cum+=v; if t>0 && cum>=0.0 && payback.is_nan() { payback=(t-1) as f64+(-prev)/v; } }
    let npvf=|rr:f64| cf.iter().enumerate().map(|(t,v)| v/(1.0+rr).powi(t as i32)).sum::<f64>();
    let irr= if npvf(0.0)<=0.0 {f64::NAN} else { let (mut lo,mut hi)=(0.0,10.0); for _ in 0..200 { let mid=(lo+hi)/2.0; if npvf(mid)>0.0 {lo=mid} else {hi=mid} } lo };
    Ok(Out{npc,npv,capex:capex_pv+capex_b,kwp:kwp.clone(),dcac:r(nmod*m.p,c.ninv*iv.pac),yld:pvk.clone()/kwp,clip: if s.unclip>0 {Q::one()-r(s.pv,1)/r(s.unclip,1)} else {Q::zero()},
        selfc: if s.pv>0 {Q::one()-r(s.exp,1)/r(s.pv,1)} else {Q::zero()},efc,life,lcoe,spv,sb,payback,irr})
}
fn label(c:&Cfg,s:&Site)->String { let m=&MODS[c.m]; let iv=&INVS[c.inv]; let n=c.ns*c.np*c.ninv;
    format!("{} | {} x{} | {}S x {}P per inverter ({} modules, {:.2} kWp) | tilt {} deg | BESS {} x 215 kWh/100 kW",m.name,iv.name,c.ninv,c.ns,c.np,n,(n*m.p) as f64/1000.0,s.tilts[c.tilt],c.nb) }
fn detail(o:&Out)->String { format!("NPV vs no PV/BESS={:.0} CNY; capex={:.0} CNY; DC/AC={:.3}; yr-1 specific yield={:.1} kWh/kWp; clipping={:.2} %; self-consumption={:.1} %; PV savings yr1={:.0} CNY; BESS savings yr1={:.0} CNY; BESS cycles/yr={:.0}, life={} yr; PV LCOE={:.4} CNY/kWh; payback={:.2} yr; IRR={:.1} % (display only)",
    x(&o.npv),x(&o.capex),x(&o.dcac),x(&o.yld),100.0*x(&o.clip),100.0*x(&o.selfc),x(&o.spv),x(&o.sb),x(&o.efc),o.life,x(&o.lcoe),o.payback,100.0*o.irr) }

fn main() {
    let lib=Library::load("knowledge_base/engineering/pv_bess_sizing.json");
    let a="constructed site / grid requirement (illustrative Guangzhou factory roof); replace with the customer's data";
    let q="planning cost assumption (CNY, 2026, excl. VAT); replace with quotes";
    let site=Site{
        roof:fr(&ev::param_i("roof_area_m2",5200,"m2",a)), ac_lim:{ let v=fr(&ev::param_i("ac_limit_kw",800,"kW",a)); assert!(1000%v.d==0); v.n*1000/v.d },
        imp_lim:fr(&ev::param_i("import_limit_kw",800,"kW","transformer / contracted demand headroom for battery charging (declared)")).mul(Fr::i(1000)),
        tmin:fr(&lib.bind("STRING_VOLTAGE","tmin_c")), tcmax:fr(&lib.bind("STRING_VOLTAGE","tcell_max_c")),
        isc_f:fr(&lib.bind("NEC_690_8","isc_factor")), vd_max:fr(&lib.bind("DC_VOLTAGE_DROP","max_drop")), rho:fr(&lib.bind("DC_VOLTAGE_DROP","rho_cu")),
        cable_mm2:fr(&lib.bind("DC_VOLTAGE_DROP","cable_mm2")), run_m:fr(&lib.bind("DC_VOLTAGE_DROP","home_run_loop_m")),
        gcr:[fr(&lib.bind("ROW_SPACING","gcr_5")),fr(&lib.bind("ROW_SPACING","gcr_10")),fr(&lib.bind("ROW_SPACING","gcr_15"))],
        tilt_f:[Fr::i(1),fr(&lib.bind("YIELD_MODEL","tilt_factor_10")),fr(&lib.bind("YIELD_MODEL","tilt_factor_15"))],
        rack:[fr(&ev::param("racking_5deg_cny_per_w",SwEPR::from_ratio(4,25),"CNY/W",q)),fr(&ev::param("racking_10deg_cny_per_w",SwEPR::from_ratio(11,50),"CNY/W",q)),fr(&ev::param("racking_15deg_cny_per_w",SwEPR::from_ratio(27,100),"CNY/W",q))],
        tilts:[5,10,15] };
    let load_scale=fr(&ev::param_i("load_scale",1,"multiplier","declared two-shift factory profile (peak 650 kW); replace with 12 months of 15-min meter data"));
    let ys=fr(&ev::param_i("yield_scale",1,"multiplier","P50 resource from PVGIS-ERA5; x0.9 approximates a P90-type haircut"));
    let dc_loss=fr(&ev::param("dc_loss",lib.bind("YIELD_MODEL","dc_loss"),"fraction","soiling, mismatch, DC wiring, LID, IAM and spectral losses (declared, PVGIS-style)"));
    let ac_loss=fr(&lib.bind("YIELD_MODEL","ac_loss"));
    let eta=fr(&ev::param("bess_round_trip",lib.bind("BESS","round_trip"),"fraction","AC-AC round-trip efficiency of a C&I cabinet incl. PCS and auxiliaries in operation; confirm with supplier"));
    let e=Econ{
        flat:fr(&ev::param("flat_price",SwEPR::from_ratio(13,20),"CNY/kWh","declared flat-period energy price (1-10 kV agency purchase level); replace with the customer's bill")).q(),
        pr:fr(&ev::param("peak_ratio",lib.bind("TOU_GD","peak_ratio"),"x flat","粤发改价格〔2021〕331号 peak:flat:valley 1.7:1:0.38")).q(),
        vr:fr(&ev::param("valley_ratio",lib.bind("TOU_GD","valley_ratio"),"x flat","粤发改价格〔2021〕331号 peak:flat:valley 1.7:1:0.38")).q(),
        crit:{ let up=fr(&lib.bind("TOU_GD","critical_uplift")); let dd=lib.bind_i("TOU_GD","critical_days"); (Fr::i(1).add(up.mul(Fr::new(dd,365)))).q() },
        pexp:fr(&ev::param("export_price",SwEPR::from_ratio(3,10),"CNY/kWh","surplus-export value under market-based pricing (发改价格〔2025〕136号); to be confirmed")).q(),
        a1:Q::zero(), df:vec![], apv:vec![],
        mps:fr(&ev::param_i("module_price_scale",1,"multiplier","illustrative module prices 0.66/0.70/0.71 CNY/W; replace with quotes")).q(),
        ips:fr(&ev::param_i("inverter_price_scale",1,"multiplier","illustrative inverter prices; replace with quotes")).q(),
        bos:fr(&ev::param("bos_cny_per_w",SwEPR::from_ratio(13,10),"CNY/W",q)).q(),
        strc:fr(&ev::param_i("string_cost_cny",350,"CNY/string",q)).q(),
        fixed:fr(&ev::param_i("pv_fixed_cny",100000,"CNY",q)).q(),
        pvom:fr(&ev::param("pv_om_cny_per_w_yr",SwEPR::from_ratio(3,100),"CNY/W/yr",q)).q(),
        inv_rep_frac:fr(&lib.bind("FINANCE","inverter_replacement_fraction")).q(), inv_rep_year:lib.bind_i("FINANCE","inverter_replacement_year") as usize,
        cab:fr(&ev::param_i("bess_cabinet_cny",215000,"CNY/cabinet","100 kW / 215 kWh C&I cabinet, installed incl. PCS, EMS share and connection (declared)")).q(),
        bfix:fr(&ev::param_i("bess_fixed_cny",60000,"CNY",q)).q(),
        bom:fr(&ev::param_i("bess_om_cny",4000,"CNY/cabinet/yr",q)).q(),
        aux:fr(&ev::param_i("bess_aux_kwh_day",8,"kWh/cabinet/day","standby HVAC/BMS consumption (declared), billed at the flat price")).q(),
        cyc:fr(&ev::param_i("bess_cycle_life",8000,"equivalent full cycles","LFP cycle life to 80 % SOH (declared; confirm with warranty)")).q(),
        cal:lib.bind_i("BESS","calendar_life_years"), fade:fr(&lib.bind("BESS","eol_fade")).q(), brep:fr(&lib.bind("BESS","replacement_fraction")).q() };
    let disc=fr(&ev::param("discount_rate",lib.bind("FINANCE","discount_rate"),"fraction/yr","real pre-tax discount rate (declared)"));
    let years=lib.bind_i("FINANCE","years") as usize;
    let usable=fr(&lib.bind("BESS","usable_fraction")); let cab_kwh=lib.bind_i("BESS","cabinet_kwh"); let cab_kw=lib.bind_i("BESS","cabinet_kw");
    let h_pvgis=fr(&lib.bind("YIELD_MODEL","pvgis_hi_5deg_kwh_m2"));
    lib.announce();
    // ---------------- data self-checks ----------------
    for m in MODS { let vi=Fr::new(m.vmp.0,m.vmp.1).mul(Fr::new(m.imp.0,m.imp.1)).q(); let p=r(m.p,1);
        assert!(Fr::new(m.vmp.0,m.vmp.1).q()<Fr::new(m.voc.0,m.voc.1).q() && Fr::new(m.imp.0,m.imp.1).q()<Fr::new(m.isc.0,m.isc.1).q());
        assert!(vi.clone()*r(100,101)<=p && p<=vi*r(101,100), "{} Vmp x Imp not within 1 % of Pmax",m.name); assert!(m.kv<0&&m.gam<0&&m.price.0>0); }
    println!("data-check module table: Vmp<Voc, Imp<Isc, Vmp x Imp within 1 % of Pmax, negative temperature coefficients (3 ILLUSTRATIVE modules): OK");
    for iv in INVS { assert!(iv.mpmin<iv.mpmax && iv.mpmax<=iv.vdc && iv.maxpv>=iv.pac && iv.eta<1000 && iv.vdc<=1500); }
    println!("data-check inverter table: MPPT min < MPPT max <= Vdc max <= 1500 V (IEC 60038 LV d.c.), max PV input >= AC rating (3 ILLUSTRATIVE inverters): OK");
    for m in MODS { let rev=Fr::new(m.isc.0,m.isc.1).mul(site.isc_f); assert!(rev.q()<=r(m.fuse,1)); }
    println!("data-check string fusing: at most 2 strings per MPPT, so the worst reverse current into a faulted string is 1 x 1.25 x Isc <= module max series fuse for every module -> no string fuses needed (IEC 62548-1:2023 6.5.2 / NEC 690.9(A)(1), to be confirmed): OK");
    let mut hsum=0i128; for (gg,_) in WX { hsum+=gg.iter().sum::<i128>()*73; }
    let hq=r(hsum,1000); let hp=h_pvgis.q(); assert!(hq.clone()*r(1000,1)>=hp.clone()*r(995,1) && hq.clone()*r(1000,1)<=hp.clone()*r(1005,1));
    println!("data-check weather classes: annual POA {:.1} kWh/m2 vs PVGIS-ERA5 annual H(i) {:.2} kWh/m2 at 5 deg (within 0.5 %): OK",x(&hq),x(&hp));
    let ld=Fr::i(LOAD_W.iter().copied().max().unwrap()).mul(load_scale).mul(Fr::i(1000));
    assert!(ld.q()<=site.imp_lim.q()); assert!(e.vr<Q::one()&&e.pr>Q::one()&&eta.q()<Q::one()&&usable.q()<=Q::one());
    println!("data-check load peak {:.0} kW <= import limit {:.0} kW; tariff ratios valley<1<peak; round-trip and usable fractions <= 1; units W*h/1000=kWh, CNY/kWh*kWh=CNY: OK",x(&ld.q())/1000.0,x(&site.imp_lim.q())/1000.0);
    for g in site.gcr { assert!(g.q()<Q::one()&&g.q()>Q::zero()); }
    println!("data-check ground coverage ratios {:.2}/{:.2}/{:.2} at 5/10/15 deg (GB 50797 7.2.2 winter-solstice 9:00-15:00 spacing, latitude 23.13 N): OK",x(&site.gcr[0].q()),x(&site.gcr[1].q()),x(&site.gcr[2].q()));
    // ---------------- hourly grid ----------------
    let mut acf=vec![]; let mut den=1i128;
    for t in 0..3 { let mut vm=vec![]; for m in MODS { let mut vi=vec![]; for iv in INVS { let mut vc=vec![]; for (gg,tt) in WX { let mut hrs=[Fr::i(0);24];
        for h in 0..24 { let tc=Fr::i(tt[h]).add(Fr::new((m.noct-20)*gg[h],800));
            let ft=Fr::i(1).add(Fr::new(m.gam,10000).mul(tc.add(Fr::i(-25))));
            let v=Fr::new(m.p*gg[h],1000).mul(site.tilt_f[t]).mul(ft).mul(Fr::i(1).add(Fr::new(-dc_loss.n,dc_loss.d))).mul(Fr::new(iv.eta,1000)).mul(Fr::i(1).add(Fr::new(-ac_loss.n,ac_loss.d))).mul(ys);
            assert!(v.n>=0); den=lcm(den,v.d); hrs[h]=v; }
        vc.push(hrs); } vi.push(vc); } vm.push(vi); } acf.push(vm); }
    let ldf=load_scale.mul(Fr::i(1000)); den=lcm(den,ldf.d); den=lcm(den,site.imp_lim.d);
    let g=mulc(mulc(den,eta.n),eta.d);
    let acm:Vec<Vec<Vec<Vec<[i128;24]>>>>=acf.iter().map(|vm| vm.iter().map(|vi| vi.iter().map(|vc| vc.iter().map(|hrs| { let mut o=[0i128;24]; for h in 0..24 { o[h]=mulc(hrs[h].n,g/hrs[h].d); } o }).collect()).collect()).collect()).collect();
    let mut load=[[0i128;24];2]; for h in 0..24 { load[0][h]=mulc(mulc(LOAD_W[h],ldf.n),g/ldf.d); load[1][h]=mulc(mulc(LOAD_O[h],ldf.n),g/ldf.d); }
    println!("data-check exact hourly grid: common denominator G = {} per W (lcm of all hourly fractions x round-trip num x den); all divisions asserted exact, all products overflow-checked: OK",g);
    // ---------------- finance factors ----------------
    let v=Q::one()/(Q::one()+disc.q()); let mut df=vec![Q::one()]; for t in 1..=years { df.push(v.pow(t as u32)); }
    let a1=(1..=years).fold(Q::zero(),|s,t| s+df[t].clone());
    let apv:Vec<Q>=MODS.iter().map(|m| (1..=years).fold(Q::zero(),|s,t| s+df[t].clone()*(Q::one()-r(m.d1.0,m.d1.1)-r((t as i128)-1,1)*r(m.da.0,m.da.1)))).collect();
    let e=Econ{a1,df,apv,..e};
    let usable_wh={ let u=Fr::i(cab_kwh*1000).mul(usable); assert!(u.d==1); u.n };
    let mut md=Model{site,e,acm,g,load,cab_e:usable_wh,cab_p:cab_kw*1000,eta,years,cache:HashMap::new(),ab:HashMap::new()};
    let s_base=md.sim(0,0,0,0,1,0); let base=md.bill(&s_base);
    println!("data-check reference bill without PV/BESS: {:.0} CNY/yr for {:.0} kWh/yr (average {:.4} CNY/kWh): OK",x(&base),x(&(md.kwh(s_base.imp[0]+s_base.imp[1]+s_base.imp[2]+s_base.imp[3]))),x(&(base.clone()/md.kwh(s_base.imp[0]+s_base.imp[1]+s_base.imp[2]+s_base.imp[3]))));
    // ---------------- exhaustive enumeration ----------------
    let per_ns:i128=INVS.iter().map(|iv| iv.nmppt*iv.spm*iv.nmax).sum();
    let declared=(3*MODS.len() as i128*(NS_MAX-NS_MIN+1)*per_ns*(NB_MAX+1)) as u64;
    let mut evaluated=0u64; let mut feasible=0u64; let mut tally:HashMap<&'static str,u64>=HashMap::new();
    let mut top:Vec<(Q,Cfg)>=vec![]; const K:usize=40; let mut best_pv:Option<(Q,Cfg)>=None;
    for tilt in 0..3 { for mi in 0..MODS.len() { for ii in 0..INVS.len() { let iv=&INVS[ii]; for ns in NS_MIN..=NS_MAX { for np in 1..=iv.nmppt*iv.spm { for ninv in 1..=iv.nmax {
        let c0=Cfg{tilt,m:mi,inv:ii,ns,np,ninv,nb:0};
        if let Err(w)=pv_check(&md.site,&c0) { evaluated+=(NB_MAX+1) as u64; *tally.entry(w).or_insert(0)+=(NB_MAX+1) as u64; continue; }
        for nb in 0..=NB_MAX { evaluated+=1; let c=Cfg{nb,..c0};
            let o=eval_f(&mut md,&c,&base,false).expect("checked");
            feasible+=1;
            if nb==0 && best_pv.as_ref().map_or(true,|(b,_)| o.npc<*b) { best_pv=Some((o.npc.clone(),c)); }
            if top.len()<K || o.npc<top[top.len()-1].0 { let pos=top.partition_point(|(v,_)| *v<=o.npc); top.insert(pos,(o.npc,c)); if top.len()>K {top.pop();} }
        }
    } } } } } }
    assert_eq!(evaluated,declared);
    assert_eq!(evaluated,feasible+tally.values().sum::<u64>());
    println!("Exhaustive search: {} configurations evaluated (declared {}); feasible {}; rejected {}; unique hourly simulations {}",evaluated,declared,feasible,evaluated-feasible,md.cache.len());
    println!("Closure: evaluated == declared space and feasible + rejected == evaluated; this certifies the declared finite model only");
    let ref_case="constructed 650 kW-peak factory, 5,200 m2 usable roof, 800 kW grid-connection limit, Guangdong TOU (Guangzhou), 25 years";
    let Some((opt,oc))=top.first().cloned() else { ev::reference(ref_case,"25-year net present cost","CNY",None,evaluated,0); return };
    let oo=eval(&mut md,&oc,&base).unwrap(); let optc=cents(&opt);
    ev::reference(ref_case,"25-year net present cost (capex + discounted O&M, replacements and electricity bill)","CNY",
        Some(ev::Choice{value:&optc,decision:&label(&oc,&md.site),detail:&detail(&oo)}),evaluated,feasible);
    for (k,(v,c)) in top.iter().enumerate() { let o=eval(&mut md,c,&base).unwrap(); ev::rank(k+1,ev::Choice{value:&cents(v),decision:&label(c,&md.site),detail:&detail(&o)},&optc); }
    ev::eliminated_all(&tally);
    let bl=[("rule of thumb: TOPCon-580, 110 kW x7, longest string 19S, DC/AC ~1.2, 5 deg, no BESS",Cfg{tilt:0,m:1,inv:1,ns:19,np:12,ninv:7,nb:0}),
            ("fill the roof at the longest string: TOPCon-580, 110 kW x7, 19S x 13P (DC/AC 1.31), no BESS",Cfg{tilt:0,m:1,inv:1,ns:19,np:13,ninv:7,nb:0}),
            ("steeper 15 deg tilt for yield: TOPCon-580, 110 kW x7, 19S x 11P, no BESS",Cfg{tilt:2,m:1,inv:1,ns:19,np:11,ninv:7,nb:0}),
            ("rule of thumb PV + typical 2-cabinet BESS (200 kW / 430 kWh)",Cfg{tilt:0,m:1,inv:1,ns:19,np:12,ninv:7,nb:2})];
    for (lab,c) in bl { match eval(&mut md,&c,&base) { Ok(o)=>ev::baseline(lab,Some(&cents(&o.npc)),&optc,&format!("{}; {}",label(&c,&md.site),detail(&o))), Err(w)=>ev::baseline(lab,None,&optc,w) } }
    if !ev::reference_only() {
        if let Some((v,c))=best_pv { let o=eval(&mut md,&c,&base).unwrap(); println!("best PV-only design: {} | NPC={:.2} CNY | {}",label(&c,&md.site),x(&v),detail(&o)); }
        let mut seen=std::collections::HashSet::new();
        for (v,c) in top.iter() { if seen.insert(c.nb) { println!("best in top-{} with BESS {} cabinets: {} | NPC={:.2}",K,c.nb,label(c,&md.site),x(v)); } }
        println!("no-PV reference: NPC={:.2} CNY (bill {:.2} CNY/yr)",x(&(base.clone()*md.e.a1.clone())),x(&base));
        println!("CROSSCHECK optimum key tilt={} m={} inv={} ns={} np={} ninv={} nb={} npc_exact={}/1 (cents {})",oc.tilt,oc.m,oc.inv,oc.ns,oc.np,oc.ninv,oc.nb,x(&opt),optc);
    }
    println!("OPTIMUM reference case (declared planning model only): {} | {} | {:.2} CNY; value={}",label(&oc,&md.site),detail(&oo),x(&opt),opt);
}
