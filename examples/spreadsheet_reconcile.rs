//! Small-job evidence: exact source-to-master reconciliation, not an optimizer.
//! Numeric comparisons use the existing S-WIND EPR implementation.
use s_wind::EPR;
use serde_json::{Value,json};
use std::{collections::BTreeMap,env,fs};
fn decimal(s:&str)->EPR{
    assert!(!s.is_empty());
    let (whole,fraction)=s.split_once('.').unwrap_or((s,""));
    assert!(fraction.len()<=6 && !whole.starts_with('-'),"demo parser accepts nonnegative decimals with up to six places");
    let den=10_i128.pow(fraction.len() as u32);
    let n=whole.parse::<i128>().expect("integer")*den+if fraction.is_empty(){0}else{fraction.parse::<i128>().expect("fraction")};
    EPR::from_ratio(n,den)
}
fn main(){
    let args:Vec<_>=env::args().collect();assert_eq!(args.len(),3,"input JSON and output JSON required");
    let d:Value=serde_json::from_str(&fs::read_to_string(&args[1]).unwrap()).unwrap();
    let master=d["master"].as_array().unwrap();let mut index=0;let mut reports=Vec::new();
    let mut group_totals:BTreeMap<String,(EPR,EPR,u64)>=BTreeMap::new();
    for source in d["sources"].as_array().unwrap(){
        let name=source["name"].as_str().unwrap();let hs=source["headers"].as_array().unwrap();
        let pos=|aliases:&[&str]|hs.iter().position(|h|aliases.contains(&h.as_str().unwrap())).expect("required source header");
        let p=[pos(&["SKU","Item Code"]),pos(&["Product","Item Name"]),pos(&["Date","Sales Date"]),pos(&["Qty","Units"]),pos(&["Unit Price","Price"]),pos(&["Currency","CCY"])];
        let mut sq=EPR::zero();let mut sv=EPR::zero();let mut mq=EPR::zero();let mut mv=EPR::zero();let mut missing=0;
        let rows=source["rows"].as_array().unwrap();
        for (i,row) in rows.iter().enumerate(){
            let out=&master[index];index+=1;
            assert_eq!(out["source"].as_str().unwrap(),name);assert_eq!(out["source_row"].as_u64().unwrap(),(i+2) as u64);
            for (key,j) in ["sku","product","date_raw","qty_raw","price_raw","currency"].iter().zip(p){assert_eq!(out[*key],row[j],"source value altered: {name} row {} {key}",i+2);}
            let q=row[p[3]].as_str().unwrap();let price=row[p[4]].as_str().unwrap();
            let oq=out["qty_raw"].as_str().unwrap();let op=out["price_raw"].as_str().unwrap();
            if !q.is_empty(){sq=sq+decimal(q);mq=mq+decimal(oq);}
            if !q.is_empty()&&!price.is_empty(){
                let val=decimal(q)*decimal(price);sv=sv+val.clone();mv=mv+decimal(oq)*decimal(op);
                let currency=out["currency"].as_str().unwrap().to_string();let total=group_totals.entry(currency).or_insert((EPR::zero(),EPR::zero(),0));
                total.0=total.0.clone()+val;total.2+=1;
            }else{missing+=1;}
            if !oq.is_empty(){let total=group_totals.entry(out["currency"].as_str().unwrap().to_string()).or_insert((EPR::zero(),EPR::zero(),0));total.1=total.1.clone()+decimal(oq);}
        }
        assert_eq!(sq,mq);assert_eq!(sv,mv);
        reports.push(json!({"source":name,"rows":rows.len(),"qty_exact":sq.to_string(),"complete_line_value_exact":sv.to_string(),"missing_numeric_rows":missing,"source_master_match":true}));
    }
    assert_eq!(index,master.len(),"extra or missing output rows");
    let totals:Vec<_>=group_totals.iter().map(|(ccy,(v,q,n))|json!({"currency":ccy,"complete_line_value_exact":v.to_string(),"complete_line_value_f":v.to_f64_lossy(),"qty_exact":q.to_string(),"qty_f":q.to_f64_lossy(),"complete_numeric_rows":n})).collect();
    let out=json!({"status":"PASS","engine":"S-WIND EPR exact arithmetic","scope":"row-preserving reconciliation only; not semantic source validation or optimization","rows":index,"source_reports":reports,"currency_totals":totals});
    fs::write(&args[2],serde_json::to_string_pretty(&out).unwrap()).unwrap();println!("{}",out);
}
