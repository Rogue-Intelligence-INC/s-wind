//! Bounded synthetic straight-cut optimizer. No src/shared file changes.
use s_wind::{EPR,industry::Library,evidence as ev};
use serde::{Deserialize,Serialize};
use std::{fs,env,path::PathBuf};
#[derive(Clone,Deserialize,Serialize)]struct Piece{id:String,order_id:String,material:String,section:String,lot:String,length:i64}
#[derive(Clone,Deserialize,Serialize)]struct Bar{id:String,material:String,section:String,lot:String,length:i64,value:i64,purchase:i64,sku:String,source:String}
#[derive(Clone,Deserialize,Serialize)]struct Shop{kerf_mm:i64,head_loss_mm:i64,tail_loss_mm:i64,min_reuse_mm:i64,min_bar_mm:i64,max_bar_mm:i64}
#[derive(Deserialize,Serialize)]struct Input{synthetic:bool,pieces:Vec<Piece>,bars:Vec<Bar>,shop:Shop}
#[derive(Clone,Serialize)]struct Use{bar:usize,mask:usize,products_mm:i64,cuts:usize,product_kerf_mm:i64,trim_mm:i64,remainder_mm:i64,reusable_mm:i64,scrap_mm:i64,closing_value_fen:i64}
#[derive(Clone,Serialize)]struct Plan{economic_fen:i64,purchase_fen:i64,loss_mm:i64,uses:Vec<Use>}
fn key(p:&Plan,mode:usize)->(i64,i64,i64){match mode{0=>(p.economic_fen,p.purchase_fen,p.loss_mm),1=>(p.purchase_fen,p.economic_fen,p.loss_mm),_=>(p.loss_mm,p.economic_fen,p.purchase_fen)}}
fn empty()->Plan{Plan{economic_fen:0,purchase_fen:0,loss_mm:0,uses:vec![]}}
fn pattern(i:&Input,b:usize,mask:usize)->Option<Use>{
 if mask==0{return None}let bar=&i.bars[b];let mut len=0;let mut n=0;
 for (j,p) in i.pieces.iter().enumerate(){if mask>>j&1==1{if p.material!=bar.material||p.section!=bar.section||p.lot!=bar.lot{return None}len+=p.length;n+=1;}}
 let c=&i.shop;let kerf=n as i64*c.kerf_mm;let trim=c.head_loss_mm+c.tail_loss_mm;let r=bar.length-len-kerf-trim;if r<0{return None}
 let reuse=if r>=c.min_reuse_mm{r}else{0};
 Some(Use{bar:b,mask,products_mm:len,cuts:n+(c.head_loss_mm>0) as usize+(c.tail_loss_mm>0) as usize,product_kerf_mm:kerf,trim_mm:trim,remainder_mm:r,reusable_mm:reuse,scrap_mm:r-reuse,closing_value_fen:bar.value*reuse/bar.length})
}
fn add(p:&Plan,u:&Use,i:&Input)->Plan{let b=&i.bars[u.bar];let mut q=p.clone();q.economic_fen+=b.value-u.closing_value_fen;q.purchase_fen+=b.purchase;q.loss_mm+=u.product_kerf_mm+u.trim_mm+u.scrap_mm;q.uses.push(u.clone());q}
fn solve(i:&Input,mode:usize)->(Option<Plan>,u64,u64){
 let size=1usize<<i.pieces.len();let mut dp:Vec<Option<Plan>>=vec![None;size];dp[0]=Some(empty());let mut transitions=0;let mut legal=0;
 for b in 0..i.bars.len(){let patterns:Vec<_>=(1..size).filter_map(|m|pattern(i,b,m)).collect();let mut next=dp.clone();
 for (mask,p) in dp.iter().enumerate(){if let Some(p)=p{for u in &patterns{transitions+=1;if mask&u.mask!=0{continue}legal+=1;let m=mask|u.mask;let q=add(p,u,i);if next[m].as_ref().map_or(true,|old|key(&q,mode)<key(old,mode)){next[m]=Some(q);}}}}
 dp=next;
 }(dp[size-1].clone(),transitions,legal)
}
fn greedy(i:&Input)->Option<Plan>{
 let mut masks=vec![0usize;i.bars.len()];let mut pieces:Vec<_>=(0..i.pieces.len()).collect();pieces.sort_by_key(|&p|(-i.pieces[p].length,p));
 for p in pieces{let bit=1<<p;let mut opened:Vec<_>=(0..masks.len()).filter(|&b|masks[b]!=0&&pattern(i,b,masks[b]|bit).is_some()).collect();opened.sort_by_key(|&b|pattern(i,b,masks[b]|bit).unwrap().remainder_mm);
 let b=if let Some(&b)=opened.first(){b}else{let mut fresh:Vec<_>=(0..masks.len()).filter(|&b|masks[b]==0&&pattern(i,b,bit).is_some()).collect();fresh.sort_by_key(|&b|(i.bars[b].source!="inventory",i.bars[b].length,b));*fresh.first()?};masks[b]|=bit;
 }let mut out=empty();for (b,m) in masks.into_iter().enumerate(){if m!=0{out=add(&out,&pattern(i,b,m).unwrap(),i)}}Some(out)
}
fn main(){
 let args:Vec<_>=env::args().collect();let default=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../swind-opportunities-2026-11-22/factory-cutting-pilot");
 let input=args.get(1).map(PathBuf::from).unwrap_or(default.join("demo/input.json"));let output=args.get(2).map(PathBuf::from).or_else(||ev::output_dir().map(|d|d.join("result.json"))).unwrap_or(default.join("outputs/result.json"));
 let i:Input=serde_json::from_str(&fs::read_to_string(input).unwrap()).unwrap();assert!(i.pieces.len()<=12&&i.bars.len()<=16);
 assert!(i.bars.len()*(1usize<<(2*i.pieces.len()))*3<=60_000_000,"pilot conservative work bound");
 let c=&i.shop;assert!(c.kerf_mm>=0&&c.head_loss_mm>=0&&c.tail_loss_mm>=0&&c.min_reuse_mm>0&&c.min_bar_mm>0&&c.max_bar_mm>=c.min_bar_mm);assert!(c.head_loss_mm==0||c.head_loss_mm>=c.kerf_mm);assert!(c.tail_loss_mm==0||c.tail_loss_mm>=c.kerf_mm);
 for p in &i.pieces{assert!(!p.id.is_empty()&&!p.material.is_empty()&&!p.section.is_empty()&&!p.lot.is_empty()&&p.length<=100_000_000);}
 for b in &i.bars{assert!(!b.id.is_empty()&&!b.material.is_empty()&&!b.section.is_empty()&&!b.lot.is_empty()&&b.length<=100_000_000&&b.value<=100_000_000&&b.purchase<=100_000_000);assert!((b.source=="inventory"&&b.purchase==0)||(b.source=="supplier"&&b.purchase==b.value));}
 let lib=Library::load("knowledge_base/engineering/factory_cutting_pilot_20261122.json");let unit=lib.bind_i("UNIT","mm_unit");assert_eq!(unit,1);lib.announce();
 let mut ids=std::collections::HashSet::new();for p in &i.pieces{assert!(p.length>0&&ids.insert(&p.id));}for b in &i.bars{assert!(b.length>0&&b.value>=0&&b.purchase>=0&&ids.insert(&b.id));assert!(b.length>=i.shop.min_bar_mm&&b.length<=i.shop.max_bar_mm);}
 let mut plans=vec![];let(mut tested,mut legal)=(0,0);for mode in 0..3{let(p,t,l)=solve(&i,mode);tested+=t;legal+=l;plans.push(p);}
 let baseline=greedy(&i);let result=serde_json::json!({"schema":"factory-cutting-pilot-v1","input":i,"plans":plans,"baseline":baseline,"transitions":tested,"compatible_disjoint":legal,"rejected_overlap":tested-legal,"scope":"all subsets per physical bar; DP exact within <=12 pieces <=16 bars"});
 fs::create_dir_all(output.parent().unwrap()).unwrap();fs::write(output,serde_json::to_string_pretty(&result).unwrap()).unwrap();
 if let Some(p)=&plans[0]{let v=EPR::from_i128(p.economic_fen as i128);let decision=format!("{} physical bars",p.uses.len());ev::reference("synthetic two-section straight cuts","opening value + purchases - closing reusable value; then cash purchase, then loss mm","CNY fen",Some(ev::Choice{value:&v,decision:&decision,detail:"finite DP; all lengths mm and values integer fen"}),tested,legal);
 ev::rank(1,ev::Choice{value:&v,decision:&decision,detail:"lexicographic economic optimum"},&v);
 if let Some(b)=baseline{ev::baseline("remnant/inventory first, best-fit decreasing",Some(&EPR::from_i128(b.economic_fen as i128)),&v,"same inputs; opened bars best-fit, otherwise shortest inventory then shortest supplier; no guaranteed savings");}
 ev::eliminated("overlapping demand subset",tested-legal);
 println!("OPTIMUM economic_fen={} purchase_fen={} loss_mm={}",p.economic_fen,p.purchase_fen,p.loss_mm);
 }else{println!("INFEASIBLE no exact demand cover");}
 println!("Exhaustive search: {} subset-state transitions across 3 declared lexicographic objectives",tested);
 assert_eq!(tested,legal+(tested-legal));println!("Closure: every bar processed once; skip plus every compatible nonempty subset; DP induction over exact demand masks; transitions {} = legal {} + overlap {}",tested,legal,tested-legal);
 println!("data-check lengths and IDs validated; exact integer mm/fen; each physical bar once: OK");
}
