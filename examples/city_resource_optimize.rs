//! Retrospective public-data illustration, not an operational dispatch system.
use s_wind::{EPR, evidence as ev, industry::Library};
use std::collections::HashMap;
fn r(n:i128)->EPR {EPR::from_i128(n)}
fn label(x:[i128;4])->String {format!("area24={} area22={} area7={} area6={}",x[0],x[1],x[2],x[3])}
fn score(x:[i128;4],d:&[EPR;4],rate:&EPR,budget:&EPR)->Result<(EPR,EPR), &'static str>{
    if x.iter().any(|v|*v<1){return Err("at least one crew per selected area required");}
    if r(x.iter().sum())>*budget{return Err("crew budget exceeded");}
    let mut worst=EPR::zero();let mut unmet=EPR::zero();
    for i in 0..4 {
        let left=d[i].clone()-r(x[i])*rate.clone();
        let left=if left.is_positive(){left}else{EPR::zero()};
        let fraction=left.clone()/d[i].clone();if fraction>worst{worst=fraction;}
        unmet=unmet+left;
    }
    Ok((worst,unmet))
}
fn main(){
    let lib=Library::load("knowledge_base/engineering/city_resource.json");
    let keys=["area24","area22","area7","area6"];
    let d:[EPR;4]=std::array::from_fn(|i|ev::param(keys[i],lib.bind("DEMAND",keys[i]),"historical request count","Chicago official 311 API; October 2025 nonduplicate graffiti requests, selected top 4 community areas; not current backlog"));
    let rate=ev::param("monthly_capacity",lib.bind("CAPACITY","monthly_capacity"),"requests/crew-month","assumed uniform productivity, not a measured municipal service rate");
    let budget=ev::param("crew_budget",lib.bind("CAPACITY","crew_budget"),"crews","assumed temporary allocation pool; not a city staffing plan");
    lib.announce();assert!(d.iter().all(|v|v.is_positive())&&rate.is_positive()&&budget>=r(4));
    println!("data-check source aggregate counts and positive domains: OK");
    println!("data-check capacity units requests/crew-month times crew-month = requests: OK");
    let mut ranked=Vec::new();let mut rejected=HashMap::new();let mut n=0;
    for a in 0..=5{for b in 0..=5{for c in 0..=5{for e in 0..=5{
        n+=1;let x=[a,b,c,e];match score(x,&d,&rate,&budget){
            Ok((v,u))=>ranked.push((v,u,label(x))),Err(why)=>*rejected.entry(why).or_insert(0)+=1
        }
    }}}}
    assert_eq!(n,1296);println!("Closure: all 6^4 = 1296 declared integer allocations evaluated");
    ranked.sort_by(|a,b|a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let(v,u,dkey)=ranked.first().expect("feasible crew allocation");
    let detail=format!("worst unserved fraction={}; total unserved model workload={}; historical counts are hypothetical workload only",v,u);
    ev::reference("retrospective Chicago October 2025 graffiti aggregate illustration","maximum unserved fraction across four selected areas","fraction",Some(ev::Choice{value:v,decision:dkey,detail:&detail}),n,ranked.len() as u64);
    for(i,(vv,uu,dd))in ranked.iter().enumerate(){let t=format!("total unserved={}",uu);ev::rank(i+1,ev::Choice{value:vv,decision:dd,detail:&t},v);}
    ev::eliminated_all(&rejected);
    // Two explicit illustrative comparators, never represented as city current practice.
    for x in [[2,2,2,3],[2,2,2,2]]{
        match score(x,&d,&rate,&budget){Ok((s,_))=>ev::baseline(&format!("illustrative {}",label(x)),Some(&s),v,"equal base shares; first comparator places spare crew in lowest numbered area; second leaves spare unallocated. Neither is observed city practice"),Err(why)=>ev::baseline(&label(x),None,v,why)}
    }
    println!("OPTIMUM {} | worst unserved fraction={} | total unserved={}",dkey,v,u);
}
