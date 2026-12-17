//! S-wind 统一命令行工具
//! 
//! 功能：
//! - optimize: 运行穷尽搜索优化
//! - paper: 生成 arXiv 标准论文
//! - batch: 批量处理所有项目
//! - list: 列出所有可用项目
//! 
//! 用法:
//!   swind optimize --project A1
//!   swind paper --project A1 --format md
//!   swind batch --all
//!   swind list

use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use s_wind::knowledge::storage;
use s_wind::{DiscoveryStatus, EPR, Fate, KnowledgeBase};

mod shared {
    pub fn format_number(n: u64) -> String {
        let s = n.to_string();
        let mut result = String::new();
        for (i, c) in s.chars().rev().enumerate() {
            if i > 0 && i % 3 == 0 {
                result.push(',');
            }
            result.push(c);
        }
        result.chars().rev().collect()
    }
}

use shared::format_number;

fn main() {
    let args: Vec<String> = env::args().collect();
    
    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║     S-wind v1.0 - Exact Algebraic Simulation System          ║");
    println!("║     穷尽搜索 · 自动论文 · 3D模型                              ║");
    println!("╚══════════════════════════════════════════════════════════════╝\n");
    
    if args.len() < 2 {
        print_help();
        return;
    }
    
    match args[1].as_str() {
        "help" | "--help" | "-h" => print_help(),
        "list" => list_projects(),
        "explore" | "detect" => run_explore(&args[2..]),
        "fit" => run_fit(&args[2..]),
        "pipeline" => {
            let Some(manifest) = args.get(2) else {
                println!("Usage: swind pipeline <manifest.json>");
                std::process::exit(2);
            };
            std::process::exit(s_wind::pipeline::run(manifest));
        },
        "industry" => run_industry(&args[2..]),
        "subjects" => run_subjects(&args[2..]),
        "export" => run_export(&args[2..]),
        "ai-host" => run_ai_host(&args[2..]),
        "evidence" => run_evidence(&args[2..]),
        "ingest" => run_ingest(&args[2..]),
        "cs" | "or" | "data" | "quality" | "edu" | "finance_ops" | "reliability"
        | "logistics_net" | "design_doe" | "climate_acct" => {
            run_kb_category(args[1].as_str(), &args[2..])
        }
        "optimize" => {
            let project_id = args.get(3).map(|s| s.as_str()).unwrap_or("A1");
            run_optimize(project_id);
        },
        "paper" => {
            let project_id = args.get(3).map(|s| s.as_str()).unwrap_or("A1");
            let format = args.get(5).map(|s| s.as_str()).unwrap_or("all");
            run_paper(project_id, format);
        },
        "batch" => run_batch(),
        _ => {
            println!("❌ Unknown command: {}", args[1]);
            print_help();
        }
    }
}

fn print_help() {
    println!("📖 Usage:");
    println!("  swind <command> [options]\n");
    println!("📋 Commands:");
    println!("  explore <seq> [options]  PRIMARY ENTRY: explore a sequence (e.g. \"10,17,24\" or \"1/2,1/3,1/4\")");
    println!("      --mode fast|verified|loop|full   (default: loop)");
    println!("      --kb <path>          Knowledge base JSON (loaded or created)");
    println!("      --save-pending       Queue surviving candidates for human review in the KB");
    println!("  fit <data.json> [options] Exhaustive exact search for the weights of y = Σ w_i·x_i (w on the simplex grid k/N)");
    println!("      --grid N             Grid resolution (default 20; every point of the simplex grid is evaluated — closure certified)");
    println!("      --top K              Keep the K best weight vectors (default 10)");
    println!("      --out <path>         Write the full result as JSON");
    println!("  pipeline <manifest.json> Fixed end-to-end workflow: full KB (fundamentals+OEIS+Blondle+industry library)");
    println!("                           -> industry exhaustive optimiser -> verified/self-loop/full + Voyager derivations");
    println!("                           -> optional fits -> PendingReview, KB JSON + TeX -> report (+ optional public PDF)");
    println!("  industry packs           List industry packs (standards-first catalog)");
    println!("  industry standards       List standard ids the catalog knows");
    println!("  industry library check [path|all]");
    println!("                           Self-test computation plug-ins (bind all keys + identities)");
    println!("  industry route <req.json> Route request (must include customer_id) → solve plan(s), K alternatives");
    println!("  industry assemble <req.json> <evidence.json>");
    println!("                           [--out run.json] [--md out.md] [--dir out_dir/]");
    println!("                           multi-channel delivery: json + md + excel CSV + scene_3d + AI context");
    println!("  industry batch [--out-dir DIR] [--include-sensitive]");
    println!("                           Synthetic delivery once per taxonomy industry (skips sensitive by default)");
    println!("  industry golden [--out-dir DIR] [--evidence-dir DIR]");
    println!("                           Evidence→assemble→dir for every compute pack (+ PENDING/provenance)");
    println!("  ai-host --dir <delivery/> --ask \"...\"");
    println!("                           Deterministic host: tools + verify_pending");
    println!("  ai-host --dir <d> --ask \"...\" --llm [--write-request p|--read-response p]");
    println!("                           Optional OpenAI-compatible LLM (env SWIND_LLM_*) + gate");
    println!("  ai-host --dir <delivery/> --tool <name> [--arg val]");
    println!("  evidence capture --example <name> [--out evidence.json]");
    println!("                           Capture EVIDENCE lines from cargo example → package");
    println!("  ingest --dir <delivery/> [--geojson f] [--activity f.csv] [--wms f.csv]");
    println!("                           Generic site overlay (CRS / activity / scans)");
    println!("  subjects list            Science markers ONLY (not compute packs — see CATEGORIES.md)");
    println!("  subjects check           Self-test all knowledge_base/subjects/** packs");
    println!("  <category> list|check    cs|or|data|quality|edu|finance_ops|reliability|");
    println!("                           logistics_net|design_doe|climate_acct");
    println!("  export list-profiles     Domain → channels + industry software + AI mode");
    println!("  export profile --pack <id>");
    println!("                           Show output profile for one pack");
    println!("  export all --pack <id> [--dir out/] [--channels a,b]");
    println!("                           Full multi-channel delivery (drawings/3D/Excel/integrations/AI)");
    println!("  export drawings --pack <id> [--dir out/]");
    println!("                           Alias of export all (demo bundle)");
    println!("  export connectors --pack <id> [--dir out/]");
    println!("                           Industry-software + AI host scaffolds under integrations/");
    println!("  export from-evidence --pack <id> --evidence <json> [--dir out/] [--channels a,b]");
    println!("  (SaaS / inf-vein)  python -m swind_sdk serve | install-inf-vein   # see sdk/");
    println!("                           Build delivery from evidence ranks (not demo stub)");
    println!("  export verify-pending --answer <text> --pending id1,id2");
    println!("                           Check AI answer does not upgrade PENDING");
    println!("  list                     List all available projects");
    println!("  optimize --project <ID>  Run optimization for a project");
    println!("  paper --project <ID> --format <md|tex|all>");
    println!("                           Generate paper for a project");
    println!("  batch                    Process all projects\n");
    println!("📁 Example:");
    println!("  swind explore \"10,17,24\"                      (default mode: loop)");
    println!("  swind explore \"12,21,34,51,72,97,126,159\" --mode verified --save-pending");
    println!("  swind explore \"1/2,1/3,1/4\" --mode full          (Formula/Grade/OOS are Fate's)");
    println!("  swind pipeline pipelines/<project>.json");
    println!("  (legacy catalog commands: list / optimize --project A1 / paper / batch)");
}

fn run_export(args: &[String]) {
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        println!("Usage: swind export list-profiles | profile | all | drawings | connectors | from-evidence | verify-pending");
        std::process::exit(2);
    };
    match cmd {
        "list-profiles" => {
            println!("domain\tchannels (summary)\tai_mode\tsoftware");
            for pack in [
                "steam_electrification",
                "utility_detection",
                "factory_cutting",
                "materials_traceability",
                "parallel_speedup",
                "city_resource",
                "batch_window_etl",
                "xbar_limits",
                "timetable_slots",
                "crf_annuity",
                "series_reliability",
                "hub_spoke_balance",
                "factorial_2k",
                "grid_factor",
            ] {
                let p = s_wind::product::profile_for_pack(pack);
                let soft: Vec<&str> = p.software.iter().map(|s| s.id).collect();
                println!(
                    "{}\t{}\t{}\t{}",
                    p.domain,
                    p.channels.join(","),
                    p.ai_mode,
                    soft.join(",")
                );
            }
            println!("\nall domains: {}", s_wind::product::all_domain_ids().join(", "));
        }
        "profile" => {
            let flags = export_parse_flags(args);
            let pack_id = flags.pack.unwrap_or_else(|| "steam_electrification".into());
            let p = s_wind::product::profile_for_pack(&pack_id);
            println!("{}", serde_json::to_string_pretty(&p).unwrap_or_default());
        }
        "all" | "drawings" => {
            let flags = export_parse_flags(args);
            let pack_id = flags.pack.unwrap_or_else(|| "steam_electrification".into());
            let dir = flags.dir.unwrap_or_else(|| "target/swind_export".into());
            let bundle = demo_bundle_for_pack(&pack_id);
            write_export_delivery(cmd, &pack_id, &dir, &bundle, flags.channels.as_ref());
        }
        "from-evidence" => {
            let flags = export_parse_flags(args);
            let pack_id = flags.pack.unwrap_or_else(|| "steam_electrification".into());
            let dir = flags.dir.unwrap_or_else(|| "target/swind_export".into());
            let Some(ev_path) = flags.evidence else {
                eprintln!("export from-evidence requires --evidence <json>");
                std::process::exit(2);
            };
            let text = std::fs::read_to_string(&ev_path).unwrap_or_else(|e| {
                eprintln!("read {}: {}", ev_path, e);
                std::process::exit(1);
            });
            let evidence: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| {
                eprintln!("parse evidence: {}", e);
                std::process::exit(1);
            });
            let bundle = bundle_from_evidence_export(&pack_id, &evidence);
            write_export_delivery("from-evidence", &pack_id, &dir, &bundle, flags.channels.as_ref());
        }
        "connectors" => {
            let flags = export_parse_flags(args);
            let pack_id = flags.pack.unwrap_or_else(|| "steam_electrification".into());
            let dir = flags.dir.unwrap_or_else(|| "target/swind_connectors".into());
            let bundle = demo_bundle_for_pack(&pack_id);
            let delivery = s_wind::product::deliver_bundle(&bundle);
            let root = std::path::Path::new(&dir);
            std::fs::create_dir_all(root.join("integrations")).unwrap_or(());
            let mut n = 0usize;
            for a in &delivery.channels.integrations.artifacts {
                let path = root.join(&a.path);
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(e) = std::fs::write(&path, &a.body) {
                    eprintln!("write {}: {}", a.path, e);
                    std::process::exit(1);
                }
                println!("  [{}] {}", a.format, a.path);
                n += 1;
            }
            let _ = std::fs::write(
                root.join("profile.json"),
                serde_json::to_string_pretty(&delivery.channels.profile).unwrap_or_default(),
            );
            println!(
                "export connectors: pack={} domain={} files={}",
                pack_id, delivery.channels.profile.domain, n
            );
        }
        "verify-pending" => {
            let flags = export_parse_flags(args);
            let answer = flags.answer.unwrap_or_default();
            if answer.is_empty() {
                eprintln!("export verify-pending requires --answer \"...\"");
                std::process::exit(2);
            }
            let pending: Vec<String> = flags
                .pending
                .unwrap_or_default()
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let res = s_wind::product::verify_pending(&answer, &pending);
            println!("{}", serde_json::to_string_pretty(&res).unwrap_or_default());
            if !res.ok {
                std::process::exit(1);
            }
        }
        _ => {
            println!("Unknown export subcommand: {}", cmd);
            println!("Usage: swind export list-profiles | profile | all | drawings | connectors | from-evidence | verify-pending");
            std::process::exit(2);
        }
    }
}

struct ExportFlags {
    pack: Option<String>,
    dir: Option<String>,
    evidence: Option<String>,
    channels: Option<std::collections::HashSet<String>>,
    answer: Option<String>,
    pending: Option<String>,
}

fn export_parse_flags(args: &[String]) -> ExportFlags {
    let mut flags = ExportFlags {
        pack: None,
        dir: None,
        evidence: None,
        channels: None,
        answer: None,
        pending: None,
    };
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--pack" => {
                flags.pack = args.get(i + 1).cloned();
                i += 2;
            }
            "--dir" => {
                flags.dir = args.get(i + 1).cloned();
                i += 2;
            }
            "--evidence" => {
                flags.evidence = args.get(i + 1).cloned();
                i += 2;
            }
            "--channels" => {
                let raw = args.get(i + 1).cloned().unwrap_or_default();
                let set = raw
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                flags.channels = Some(set);
                i += 2;
            }
            "--answer" => {
                flags.answer = args.get(i + 1).cloned();
                i += 2;
            }
            "--pending" => {
                flags.pending = args.get(i + 1).cloned();
                i += 2;
            }
            other => {
                eprintln!("unknown export flag: {}", other);
                std::process::exit(2);
            }
        }
    }
    flags
}

fn write_export_delivery(
    label: &str,
    pack_id: &str,
    dir: &str,
    bundle: &s_wind::product::SolutionBundle,
    channels: Option<&std::collections::HashSet<String>>,
) {
    let delivery = s_wind::product::deliver_bundle(bundle);
    let result = match channels {
        Some(set) => s_wind::product::write_delivery_dir_filtered(
            &delivery,
            std::path::Path::new(dir),
            Some(set),
        ),
        None => s_wind::product::write_delivery_dir(&delivery, std::path::Path::new(dir)),
    };
    match result {
        Ok(arts) => {
            println!(
                "export {}: pack={} domain={} ai_mode={} dir={} artifacts={}",
                label,
                pack_id,
                delivery.channels.profile.domain,
                delivery.channels.profile.ai_mode,
                dir,
                arts.len()
            );
            for a in &arts {
                println!("  [{}] {}", a.kind, a.path);
            }
            println!(
                "software: {}",
                delivery
                    .channels
                    .profile
                    .software
                    .iter()
                    .map(|s| s.id)
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            println!(
                "open: {}/profile.json | {}/integrations/contract.json | {}/ai_context.json",
                dir, dir, dir
            );
        }
        Err(e) => {
            eprintln!("export failed: {}", e);
            std::process::exit(1);
        }
    }
}

fn bundle_from_evidence_export(
    pack_id: &str,
    evidence: &serde_json::Value,
) -> s_wind::product::SolutionBundle {
    use s_wind::product::{Alternative, Objective, Rejection, SolutionBundle};
    use std::collections::BTreeMap;
    let ranks = evidence
        .get("ranks")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let evaluated = evidence
        .pointer("/reference/evaluated")
        .and_then(|v| v.as_u64())
        .unwrap_or(ranks.len() as u64);
    let feasible = evidence
        .pointer("/reference/feasible")
        .and_then(|v| v.as_u64())
        .unwrap_or(ranks.len() as u64);
    let mut alternatives = Vec::new();
    for (i, row) in ranks.iter().enumerate() {
        let rank = i + 1;
        let decision = row
            .get("decision")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        alternatives.push(Alternative {
            candidate_id: format!("cust-evidence/{}/alt-{}", pack_id, rank),
            rank,
            decision,
            objective_value: row
                .get("value")
                .and_then(|v| v.as_str())
                .unwrap_or("0")
                .to_string(),
            objective_value_f: row.get("value_f").and_then(|v| v.as_f64()),
            gap: row
                .get("gap")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            gap_f: row.get("gap_f").and_then(|v| v.as_f64()),
            detail: row
                .get("detail")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            standards_applied: vec![],
            pending_scope: vec![],
            labels: BTreeMap::new(),
        });
    }
    let mut rejections = Vec::new();
    if let Some(arr) = evidence.get("eliminated").and_then(|v| v.as_array()) {
        for r in arr {
            rejections.push(Rejection {
                reason: r
                    .get("reason")
                    .and_then(|v| v.as_str())
                    .unwrap_or("eliminated")
                    .into(),
                count: r.get("count").and_then(|v| v.as_u64()).unwrap_or(0),
            });
        }
    }
    let pending = evidence
        .get("pending_scope")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_else(|| vec!["AHJ_REGISTRATION".into()]);
    SolutionBundle {
        customer_id: "cust-evidence".into(),
        case_id: format!("ev-{}", pack_id),
        pack_id: pack_id.into(),
        title: format!("{} from evidence", pack_id),
        labels: BTreeMap::new(),
        standards_priority: vec![],
        objective: Objective {
            name: evidence
                .pointer("/reference/objective")
                .and_then(|v| v.as_str())
                .unwrap_or("objective")
                .into(),
            sense: "minimize".into(),
            unit: evidence
                .pointer("/reference/unit")
                .and_then(|v| v.as_str())
                .unwrap_or("1")
                .into(),
        },
        evaluated,
        feasible,
        alternatives,
        rejections,
        baselines: evidence
            .get("baselines")
            .cloned()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default(),
        pending_scope: pending,
        library_paths: vec![],
        pipeline_manifest: None,
        notes: vec!["Built from evidence JSON via export from-evidence.".into()],
    }
}

fn demo_bundle_for_pack(pack_id: &str) -> s_wind::product::SolutionBundle {
    use s_wind::product::{Alternative, Objective, Rejection, SolutionBundle};
    use std::collections::BTreeMap;
    let decision = match pack_id {
        "parallel_speedup" => "n=32",
        "pv_bess_sizing" | "battery_pack_config" => "pcs 2 MW | 4 cabinets",
        "steam_electrification" => "e-boiler 2 MW | no steam HP",
        "quorum_replication" => "N=5 majority",
        other => other,
    };
    SolutionBundle {
        customer_id: "cust-export-demo".into(),
        case_id: format!("draw-{}", pack_id),
        pack_id: pack_id.into(),
        title: format!("{} design export", pack_id),
        labels: BTreeMap::new(),
        standards_priority: vec![],
        objective: Objective {
            name: "planning".into(),
            sense: "minimize".into(),
            unit: "index".into(),
        },
        evaluated: 3,
        feasible: 1,
        alternatives: vec![Alternative {
            candidate_id: format!("cust-export-demo/draw-{}/alt-1", pack_id),
            rank: 1,
            decision: decision.into(),
            objective_value: "1".into(),
            objective_value_f: Some(1.0),
            gap: Some("0".into()),
            gap_f: Some(0.0),
            detail: "export demo candidate".into(),
            standards_applied: vec![],
            pending_scope: vec!["AHJ_REGISTRATION".into()],
            labels: BTreeMap::new(),
        }],
        rejections: vec![Rejection {
            reason: "demo only".into(),
            count: 2,
        }],
        baselines: vec![],
        pending_scope: vec!["AHJ_REGISTRATION".into()],
        library_paths: vec![],
        pipeline_manifest: None,
        notes: vec!["Demo drawing/3D export — not a sealed design package.".into()],
    }
}

fn run_kb_category(kind: &str, args: &[String]) {
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        println!("Usage: swind {} <list|check>", kind);
        std::process::exit(2);
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("knowledge_base")
        .join(kind);
    match cmd {
        "list" => {
            let list_md = root.join("LIST.md");
            if list_md.exists() {
                print!("{}", fs::read_to_string(&list_md).unwrap_or_default());
            } else {
                eprintln!(
                    "missing {}/LIST.md — run: python tools/gen_category_index.py",
                    root.display()
                );
                std::process::exit(1);
            }
        }
        "check" => {
            let index = root.join("INDEX.json");
            let text = fs::read_to_string(&index).unwrap_or_else(|e| {
                eprintln!("{}: {} (run python tools/gen_category_index.py)", index.display(), e);
                std::process::exit(1);
            });
            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| {
                eprintln!("parse INDEX: {}", e);
                std::process::exit(1);
            });
            let paths = v.get("paths").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let mut ok = 0usize;
            for p in &paths {
                let rel = p.as_str().unwrap_or("");
                match s_wind::industry::check_plug_in(rel) {
                    Ok(r) => {
                        println!(
                            "OK  {} — values={} identities={} NC={}",
                            r.path, r.value_keys, r.identities, r.not_computed.len()
                        );
                        ok += 1;
                    }
                    Err(e) => {
                        eprintln!("FAILED {}: {}", rel, e);
                        std::process::exit(1);
                    }
                }
            }
            println!(
                "{}-check: {}/{} OK (separate category under knowledge_base/{}/)",
                kind,
                ok,
                paths.len(),
                kind
            );
        }
        _ => {
            println!("Unknown {} subcommand: {}", kind, cmd);
            println!("Usage: swind {} <list|check>", kind);
            std::process::exit(2);
        }
    }
}

fn run_subjects(args: &[String]) {
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        println!("Usage: swind subjects <list|check>");
        std::process::exit(2);
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("knowledge_base/subjects");
    match cmd {
        "list" => {
            let list_md = root.join("LIST.md");
            let index = root.join("INDEX.json");
            if list_md.exists() {
                print!("{}", fs::read_to_string(&list_md).unwrap_or_default());
            } else if index.exists() {
                let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&index).unwrap()).unwrap();
                println!("{}", serde_json::to_string_pretty(&v).unwrap());
            } else {
                eprintln!("missing subjects LIST.md / INDEX.json — run: python tools/gen_subject_kb.py");
                std::process::exit(1);
            }
        }
        "check" => {
            let index = root.join("INDEX.json");
            let text = fs::read_to_string(&index).unwrap_or_else(|e| {
                eprintln!("{}: {} (run python tools/gen_subject_kb.py)", index.display(), e);
                std::process::exit(1);
            });
            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| {
                eprintln!("parse INDEX: {}", e);
                std::process::exit(1);
            });
            let paths = v.get("paths").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let mut ok = 0usize;
            for p in &paths {
                let rel = p.as_str().unwrap_or("");
                match s_wind::industry::check_plug_in(rel) {
                    Ok(r) => {
                        println!(
                            "OK  {} — values={} identities={} not_computed={}",
                            r.path, r.value_keys, r.identities, r.not_computed.len()
                        );
                        ok += 1;
                    }
                    Err(e) => {
                        eprintln!("FAILED {}: {}", rel, e);
                        std::process::exit(1);
                    }
                }
            }
            println!("subjects-check: {}/{} OK (separate from industry sectors)", ok, paths.len());
        }
        _ => {
            println!("Unknown subjects subcommand: {}", cmd);
            println!("Usage: swind subjects <list|check>");
            std::process::exit(2);
        }
    }
}

fn run_industry(args: &[String]) {
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        println!("Usage: swind industry <packs|standards|library|route|assemble|batch|golden …>");
        std::process::exit(2);
    };
    match cmd {
        "library" => run_industry_library(&args[1..]),
        "batch" => run_industry_batch(&args[1..]),
        "golden" => run_industry_golden(&args[1..]),
        "packs" => {
            for p in s_wind::product::builtin_packs() {
                println!(
                    "{}\n  standards: {}\n  tags: {}\n  pipeline: {}\n  pending: {}\n  {}\n",
                    p.id,
                    p.standards.join(", "),
                    p.tags.join(", "),
                    p.pipeline_manifest,
                    if p.pending_scope.is_empty() { "—".into() } else { p.pending_scope.join(", ") },
                    p.summary
                );
            }
        }
        "standards" => {
            for s in s_wind::product::all_standard_ids() {
                println!("{}", s);
            }
        }
        "route" => {
            let Some(path) = args.get(1) else {
                println!("Usage: swind industry route <request.json>");
                std::process::exit(2);
            };
            let req = read_industry_request(path);
            match s_wind::product::route(&req) {
                Ok(plans) => {
                    println!("{}", serde_json::to_string_pretty(&plans).unwrap());
                    println!(
                        "\n# customer={} case={} → swind pipeline {}   (alternatives_k={})",
                        plans[0].customer_id, plans[0].case_id, plans[0].pipeline_manifest, plans[0].alternatives_k
                    );
                }
                Err(e) => {
                    eprintln!("{}", e);
                    std::process::exit(1);
                }
            }
        }
        "assemble" => {
            let Some(req_path) = args.get(1) else {
                println!("Usage: swind industry assemble <request.json> <evidence.json> [--out run.json] [--md out.md] [--dir out_dir/]");
                std::process::exit(2);
            };
            let Some(ev_path) = args.get(2) else {
                println!("Usage: swind industry assemble <request.json> <evidence.json> [--out run.json] [--md out.md] [--dir out_dir/]");
                std::process::exit(2);
            };
            let mut out: Option<String> = None;
            let mut md_out: Option<String> = None;
            let mut dir_out: Option<String> = None;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--out" => { out = args.get(i + 1).cloned(); i += 2; }
                    "--md" => { md_out = args.get(i + 1).cloned(); i += 2; }
                    "--dir" => { dir_out = args.get(i + 1).cloned(); i += 2; }
                    other => {
                        eprintln!("unknown assemble flag: {}", other);
                        std::process::exit(2);
                    }
                }
            }
            let req = read_industry_request(req_path);
            let ev_text = fs::read_to_string(ev_path).unwrap_or_else(|e| {
                eprintln!("read {}: {}", ev_path, e);
                std::process::exit(1);
            });
            let evidence: serde_json::Value = serde_json::from_str(&ev_text).unwrap_or_else(|e| {
                eprintln!("parse evidence: {}", e);
                std::process::exit(1);
            });
            match s_wind::product::assemble(&req, &evidence) {
                Ok(record) => {
                    let delivery = s_wind::product::deliver(&record);
                    let n_cand = record.bundle.alternatives.len();
                    let customer = record.customer_id.clone();
                    let case = record.case_id.clone();
                    let fmt = delivery.channels.industry.format;
                    let md_body = delivery.channels.industry.markdown.clone();
                    let payload = serde_json::json!({
                        "schema": s_wind::product::DELIVERY_SCHEMA,
                        "run": record,
                        "delivery": {
                            "run_key": delivery.run_key,
                            "pack_id": delivery.pack_id,
                            "industry": {
                                "format": delivery.channels.industry.format,
                                "pack_id": delivery.channels.industry.pack_id,
                                "view": delivery.channels.industry.view,
                            },
                            "profile": delivery.channels.profile,
                            "excel": delivery.channels.excel,
                            "drawings": {
                                "schema": delivery.channels.drawings.schema,
                                "candidate_id": delivery.channels.drawings.candidate_id,
                                "title": delivery.channels.drawings.title,
                                "notes": delivery.channels.drawings.notes,
                                "files": ["drawings/plan.svg", "drawings/plan.dxf"]
                            },
                            "scene_3d": delivery.channels.scene_3d,
                            "integrations": {
                                "schema": delivery.channels.integrations.schema,
                                "domain": delivery.channels.integrations.domain,
                                "software_ids": delivery.channels.integrations.software_ids,
                                "files": delivery.channels.integrations.artifacts.iter().map(|a| a.path.clone()).collect::<Vec<_>>(),
                            },
                            "ai": delivery.channels.ai,
                        }
                    });
                    let json = serde_json::to_string_pretty(&payload).unwrap();
                    // Materialize --dir first so --out/--md can land inside it.
                    if let Some(dir) = &dir_out {
                        match s_wind::product::write_delivery_dir(&delivery, std::path::Path::new(dir)) {
                            Ok(arts) => {
                                println!(
                                    "wrote delivery dir {} — {} artifacts (profile/ excel/ drawings/ 3d/ integrations/ ai)",
                                    dir,
                                    arts.len()
                                );
                                for a in arts {
                                    println!("  [{}] {}", a.kind, a.path);
                                }
                            }
                            Err(e) => {
                                eprintln!("delivery dir: {}", e);
                                std::process::exit(1);
                            }
                        }
                    }
                    if let Some(path) = out {
                        if let Some(parent) = std::path::Path::new(&path).parent() {
                            if !parent.as_os_str().is_empty() {
                                let _ = fs::create_dir_all(parent);
                            }
                        }
                        fs::write(&path, &json).unwrap_or_else(|e| {
                            eprintln!("write {}: {}", path, e);
                            std::process::exit(1);
                        });
                        println!(
                            "wrote {} — customer={} case={} candidates={} adapter={} schema={}",
                            path, customer, case, n_cand, fmt, s_wind::product::DELIVERY_SCHEMA
                        );
                    } else if dir_out.is_none() {
                        println!("{}", json);
                    }
                    if let Some(path) = md_out {
                        if let Some(parent) = std::path::Path::new(&path).parent() {
                            if !parent.as_os_str().is_empty() {
                                let _ = fs::create_dir_all(parent);
                            }
                        }
                        fs::write(&path, &md_body).unwrap_or_else(|e| {
                            eprintln!("write {}: {}", path, e);
                            std::process::exit(1);
                        });
                        println!("wrote industry markdown {}", path);
                    }
                }
                Err(e) => {
                    eprintln!("{}", e);
                    std::process::exit(1);
                }
            }
        }
        _ => {
            println!("Unknown industry subcommand: {}", cmd);
            println!("Usage: swind industry <packs|standards|library|route|assemble|batch …>");
            std::process::exit(2);
        }
    }
}

fn run_industry_golden(args: &[String]) {
    let mut out_dir = "target/golden_deliveries".to_string();
    let mut evidence_dir = "examples/golden".to_string();
    let mut prefer_optimizer = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out-dir" => {
                out_dir = args.get(i + 1).cloned().unwrap_or_else(|| {
                    eprintln!("--out-dir needs a path");
                    std::process::exit(2);
                });
                i += 2;
            }
            "--evidence-dir" => {
                evidence_dir = args.get(i + 1).cloned().unwrap_or_else(|| {
                    eprintln!("--evidence-dir needs a path");
                    std::process::exit(2);
                });
                i += 2;
            }
            "--from-optimizer" => {
                prefer_optimizer = true;
                i += 1;
            }
            other => {
                eprintln!("unknown golden flag: {}", other);
                println!("Usage: swind industry golden [--out-dir DIR] [--evidence-dir DIR] [--from-optimizer]");
                std::process::exit(2);
            }
        }
    }
    match s_wind::product::run_golden_suite_opts(
        std::path::Path::new(&out_dir),
        std::path::Path::new(&evidence_dir),
        true,
        prefer_optimizer,
    ) {
        Ok(report) => {
            println!(
                "industry-golden: ok={} fail={} out={}",
                report.ok_count, report.fail_count, report.out_root
            );
            for it in &report.items {
                if it.ok {
                    println!(
                        "  OK {} artifacts={} pending_md={} provenance={} disclaimer={}",
                        it.pack_id, it.artifacts, it.has_pending_md, it.has_provenance, it.has_disclaimer
                    );
                } else {
                    eprintln!(
                        "  FAIL {}: {}",
                        it.pack_id,
                        it.error.as_deref().unwrap_or("?")
                    );
                }
            }
            println!("report: {}/golden_report.json", report.out_root);
            if report.fail_count > 0 {
                std::process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("industry golden FAILED: {}", e);
            std::process::exit(1);
        }
    }
}

fn run_evidence(args: &[String]) {
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        println!("Usage: swind evidence capture --example <name> [--out path]");
        std::process::exit(2);
    };
    match cmd {
        "capture" => {
            let mut example: Option<String> = None;
            let mut out = "target/evidence_capture.json".to_string();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--example" => {
                        example = args.get(i + 1).cloned();
                        i += 2;
                    }
                    "--out" => {
                        out = args.get(i + 1).cloned().unwrap_or(out);
                        i += 2;
                    }
                    other => {
                        eprintln!("unknown evidence flag: {}", other);
                        std::process::exit(2);
                    }
                }
            }
            let Some(ex) = example else {
                eprintln!("--example required");
                std::process::exit(2);
            };
            match s_wind::product::capture_from_example(&ex, std::path::Path::new(".")) {
                Ok(pkg) => {
                    if let Err(e) =
                        s_wind::product::write_evidence_file(&pkg, std::path::Path::new(&out))
                    {
                        eprintln!("{}", e);
                        std::process::exit(1);
                    }
                    let n = pkg
                        .get("ranks")
                        .and_then(|r| r.as_array())
                        .map(|a| a.len())
                        .unwrap_or(0);
                    println!(
                        "evidence capture: example={} ranks={} out={}",
                        ex, n, out
                    );
                }
                Err(e) => {
                    eprintln!("capture failed: {}", e);
                    std::process::exit(1);
                }
            }
        }
        _ => {
            println!("Usage: swind evidence capture --example <name> [--out path]");
            std::process::exit(2);
        }
    }
}

fn run_ingest(args: &[String]) {
    let mut dir: Option<String> = None;
    let mut geojson: Option<String> = None;
    let mut activity: Option<String> = None;
    let mut wms: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" => {
                dir = args.get(i + 1).cloned();
                i += 2;
            }
            "--geojson" => {
                geojson = args.get(i + 1).cloned();
                i += 2;
            }
            "--activity" => {
                activity = args.get(i + 1).cloned();
                i += 2;
            }
            "--wms" => {
                wms = args.get(i + 1).cloned();
                i += 2;
            }
            other => {
                eprintln!("unknown ingest flag: {}", other);
                std::process::exit(2);
            }
        }
    }
    let Some(dir) = dir else {
        eprintln!("ingest requires --dir");
        std::process::exit(2);
    };
    match s_wind::product::ingest_site_data(
        std::path::Path::new(&dir),
        geojson.as_deref().map(std::path::Path::new),
        activity.as_deref().map(std::path::Path::new),
        wms.as_deref().map(std::path::Path::new),
    ) {
        Ok(rep) => {
            println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
        }
        Err(e) => {
            eprintln!("ingest failed: {}", e);
            std::process::exit(1);
        }
    }
}

fn run_ai_host(args: &[String]) {
    let mut dir: Option<String> = None;
    let mut ask: Option<String> = None;
    let mut tool: Option<String> = None;
    let mut arg: Option<String> = None;
    let mut llm = false;
    let mut write_request: Option<String> = None;
    let mut read_response: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" => {
                dir = args.get(i + 1).cloned();
                i += 2;
            }
            "--ask" => {
                ask = args.get(i + 1).cloned();
                i += 2;
            }
            "--tool" => {
                tool = args.get(i + 1).cloned();
                i += 2;
            }
            "--arg" => {
                arg = args.get(i + 1).cloned();
                i += 2;
            }
            "--llm" => {
                llm = true;
                i += 1;
            }
            "--write-request" => {
                write_request = args.get(i + 1).cloned();
                i += 2;
            }
            "--read-response" => {
                read_response = args.get(i + 1).cloned();
                i += 2;
            }
            other => {
                eprintln!("unknown ai-host flag: {}", other);
                println!("Usage: swind ai-host --dir <delivery/> (--ask \"...\" | --tool name [--arg val])");
                std::process::exit(2);
            }
        }
    }
    let Some(dir) = dir else {
        eprintln!("ai-host requires --dir");
        std::process::exit(2);
    };
    let host = match s_wind::product::AiHost::open(std::path::Path::new(&dir)) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("ai-host open failed: {}", e);
            std::process::exit(1);
        }
    };
    if let Some(q) = ask {
        if let Some(path) = write_request {
            match s_wind::product::write_request_file(&host, &q, std::path::Path::new(&path)) {
                Ok(_) => {
                    println!("wrote LLM request: {}", path);
                    return;
                }
                Err(e) => {
                    eprintln!("{}", e);
                    std::process::exit(1);
                }
            }
        }
        if let Some(path) = read_response {
            match s_wind::product::apply_response_file(&host, std::path::Path::new(&path)) {
                Ok(r) => {
                    println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
                    if !r.verify_pending_ok {
                        std::process::exit(1);
                    }
                    return;
                }
                Err(e) => {
                    eprintln!("{}", e);
                    std::process::exit(1);
                }
            }
        }
        if llm {
            match s_wind::product::live_ask(&host, &q) {
                Ok(r) => {
                    println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
                    if !r.verify_pending_ok {
                        std::process::exit(1);
                    }
                    return;
                }
                Err(e) => {
                    eprintln!("llm ask failed: {} — falling back to deterministic host", e);
                }
            }
        }
        let ans = host.ask(&q);
        println!("{}", serde_json::to_string_pretty(&ans).unwrap_or_default());
        if !ans.ok || !ans.verify_pending_ok {
            std::process::exit(1);
        }
        return;
    }
    if let Some(name) = tool {
        let out = match name.as_str() {
            "list_pending_scope" => host.tool_list_pending_scope(),
            "list_software_targets" => host.tool_list_software_targets(),
            "get_candidate" => {
                let id = arg.unwrap_or_default();
                host.tool_get_candidate(&id)
            }
            "verify_pending" => {
                let a = arg.unwrap_or_default();
                host.tool_verify_pending(&a)
            }
            "export_channel" => {
                let ch = arg.unwrap_or_else(|| "markdown".into());
                match host.tool_export_channel(&ch) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("{}", e);
                        std::process::exit(1);
                    }
                }
            }
            other => {
                eprintln!("unknown tool: {}", other);
                std::process::exit(2);
            }
        };
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
        return;
    }
    eprintln!("ai-host requires --ask or --tool");
    std::process::exit(2);
}

fn run_industry_batch(args: &[String]) {
    let mut out_dir = "target/industry_batch".to_string();
    let mut include_sensitive = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out-dir" => {
                out_dir = args.get(i + 1).cloned().unwrap_or_else(|| {
                    eprintln!("--out-dir needs a path");
                    std::process::exit(2);
                });
                i += 2;
            }
            "--include-sensitive" => {
                include_sensitive = true;
                i += 1;
            }
            other => {
                eprintln!("unknown batch flag: {}", other);
                println!("Usage: swind industry batch [--out-dir DIR] [--include-sensitive]");
                std::process::exit(2);
            }
        }
    }
    match s_wind::product::run_batch(std::path::Path::new(&out_dir), include_sensitive) {
        Ok(report) => {
            println!(
                "industry-batch: total={} written={} skipped_sensitive={} failed={} out={}",
                report.total, report.written, report.skipped_sensitive, report.failed, report.out_root
            );
            if report.failed > 0 {
                for it in report.items.iter().filter(|x| x.error.is_some()) {
                    eprintln!("  FAIL {}/{}: {}", it.sector, it.industry_id, it.error.as_deref().unwrap_or(""));
                }
                std::process::exit(1);
            }
            println!("report: {}/BATCH_REPORT.json", report.out_root);
        }
        Err(e) => {
            eprintln!("industry batch FAILED: {}", e);
            std::process::exit(1);
        }
    }
}

fn run_industry_library(args: &[String]) {
    let Some(sub) = args.first().map(|s| s.as_str()) else {
        println!("Usage: swind industry library check [path|all]");
        std::process::exit(2);
    };
    match sub {
        "check" => {
            let target = args.get(1).map(|s| s.as_str()).unwrap_or("all");
            if target == "all" {
                match s_wind::industry::check_all_compute_libraries() {
                    Ok(reports) => {
                        let mut ok = 0usize;
                        for r in &reports {
                            println!(
                                "OK  {} — formulas={} values={} identities={} not_computed={}",
                                r.path,
                                r.formulas,
                                r.value_keys,
                                r.identities,
                                r.not_computed.len()
                            );
                            ok += 1;
                        }
                        println!("library-check-all: {} compute plug-in(s) OK", ok);
                    }
                    Err(e) => {
                        eprintln!("library-check FAILED: {}", e);
                        std::process::exit(1);
                    }
                }
            } else {
                match s_wind::industry::check_plug_in(target) {
                    Ok(r) => {
                        println!(
                            "OK  {} — formulas={} values={} identities={} not_computed={} bound={}",
                            r.path, r.formulas, r.value_keys, r.identities, r.not_computed.len(), r.bound_complete
                        );
                    }
                    Err(e) => {
                        eprintln!("library-check FAILED: {}", e);
                        std::process::exit(1);
                    }
                }
            }
        }
        _ => {
            println!("Unknown industry library subcommand: {}", sub);
            println!("Usage: swind industry library check [path|all]");
            std::process::exit(2);
        }
    }
}

fn read_industry_request(path: &str) -> s_wind::product::IndustryRequest {
    let text = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("read {}: {}", path, e);
        std::process::exit(1);
    });
    serde_json::from_str(&text).unwrap_or_else(|e| {
        eprintln!("parse request: {}", e);
        std::process::exit(1);
    })
}

/// THE single supported entry point for sequence exploration.
/// All other commands are project-catalog utilities; the 87 research
/// binaries under src/bin are archived experiments, not entry points.
fn run_explore(args: &[String]) {
    // Parse: first positional arg = sequence; options may follow.
    let mut seq_str: Option<String> = None;
    let mut mode = "loop".to_string();
    let mut kb_path: Option<String> = None;
    let mut save_pending = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--mode" => { mode = args.get(i + 1).cloned().unwrap_or_else(|| "loop".into()); i += 2; }
            "--kb" => { kb_path = args.get(i + 1).cloned(); i += 2; }
            "--save-pending" => { save_pending = true; i += 1; }
            other => { if seq_str.is_none() { seq_str = Some(other.to_string()); } i += 1; }
        }
    }
    let seq_str = match seq_str {
        Some(s) => s,
        None => {
            println!("Usage: swind explore \"10,17,24\" [--mode fast|verified|loop|full] [--kb path] [--save-pending]");
            std::process::exit(2);
        }
    };

    // Parse integers or a/b fractions into exact EPR values.
    let mut signal: Vec<EPR> = Vec::new();
    for tok in seq_str.split(',') {
        let tok = tok.trim();
        if tok.is_empty() { continue; }
        let parsed = if let Some((n, d)) = tok.split_once('/') {
            match (n.trim().parse::<i128>(), d.trim().parse::<i128>()) {
                (Ok(n), Ok(d)) if d != 0 => Ok(EPR::from_ratio(n, d)),
                _ => Err(tok.to_string()),
            }
        } else {
            tok.parse::<i128>().map(EPR::from_i128).map_err(|_| tok.to_string())
        };
        match parsed {
            Ok(v) => signal.push(v),
            Err(t) => { println!("Cannot parse term: {}", t); std::process::exit(2); }
        }
    }
    if signal.len() < 2 {
        println!("Need at least 2 terms.");
        std::process::exit(2);
    }

    // Knowledge base: from --kb JSON if given (created if missing), else built-ins.
    let kb_file = kb_path.clone().unwrap_or_else(|| "swind_kb.json".to_string());
    let mut kb = match &kb_path {
        Some(p) if Path::new(p).exists() => storage::load_from_json(p).unwrap_or_else(|_| {
            let mut k = KnowledgeBase::new();
            k.initialize_fundamentals();
            k
        }),
        _ => {
            let mut k = KnowledgeBase::new();
            k.initialize_fundamentals();
            k
        }
    };

    let mut fate = Fate::new();
    let result = match mode.as_str() {
        "fast" => {
            let r = fate.explore(&signal, &kb);
            println!("Mode: fast (explore) — NOTE: fast-path labels are ungated; use verified/loop for graded candidates.");
            r
        }
        "verified" => fate.explore_with_verification(&signal, &kb),
        "full" => {
            let full = fate.full_exploration(&signal, &kb);
            println!("Final status: {:?}", full.final_status);
            println!("Voyager audit (of Fate formula): {} (reverse_ok: {:?})", full.fate_voyager_note, full.fate_voyager_agree);
            println!("{}", s_wind::VOYAGER_VERIFIED_MEANING);
            if full.formula_mismatch_warning() {
                println!("⚠ WARNING: Voyager reverse-verify of Fate formula FAILED: {}", full.fate_voyager_note);
                println!("⚠ Formula / Grade / OOS remain Fate's. Voyager does not invent a competing Formula.");
            } else {
                println!("Fate → Voyager: {}", full.fate_voyager_note);
            }
            full.full_result
        }
        _ => { // loop (default): continued exploration until settled or MYSTERY
            let (r, _history, stats) = fate.explore_with_self_loop(&signal, &kb);
            println!("Self-loop: {}", stats.summary());
            if stats.truly_exhausted {
                println!("Result: MYSTERY — all transforms exhausted, no pattern survived.");
            }
            r
        }
    };

    println!("\nStatus: {:?}", result.status);
    if let Some(f) = &result.formula {
        println!("Formula: {}", f);
    }
    println!("Fit level: {:?}", result.fit_level);
    println!("Is discovery (engine label): {}", result.is_discovery);

    if let Some(a) = &result.discovery_assessment {
        println!("\n--- Discovery assessment (candidate for human review, not a conclusion) ---");
        println!("Grade: {:?}", a.discovery_status);
        println!("OEIS sequences searched: {}", a.oeis_sequences_searched);
        println!("Verification: {}", a.verification_desc);
        println!("Non-triviality: {}", a.non_trivial_desc);
        println!("Conclusion: {}", a.conclusion);
        for e in &a.negative_evidence {
            println!("  negative evidence: {}", e);
        }

        if save_pending {
            // Queue on the graded result only (the engine's is_discovery label is not a grade).
            let eligible = matches!(
                a.discovery_status,
                DiscoveryStatus::CandidateLaw | DiscoveryStatus::StrongCandidate | DiscoveryStatus::GenuineDiscovery
            );
            if eligible {
                if let Some(f) = &result.formula {
                    let derivation: String = result.derivation_steps.join("\n").chars().take(4000).collect();
                    let id = kb.add_discovery(
                        f.clone(),
                        format!("swind explore candidate: {:?}", a.discovery_status),
                        derivation,
                    );
                    match storage::save_to_json(&kb, &kb_file) {
                        Ok(()) => println!("\n📥 Queued for human review: {} (pending total: {}) -> {}", id, kb.get_pending_review().len(), kb_file),
                        Err(e) => println!("\nFailed to save KB: {}", e),
                    }
                }
            } else {
                println!("\nNot queued: candidate did not survive grading (grade: {:?}).", a.discovery_status);
            }
        }
    } else if save_pending {
        println!("\nNot queued: no graded assessment in this mode (use --mode verified or loop).");
    }
}

fn list_projects() {
    println!("📋 Available Projects:\n");
    println!("┌────────┬─────────────────────────────────────────────────────────────┬─────────────────────┐");
    println!("│ ID     │ Name                                                        │ Category            │");
    println!("├────────┼─────────────────────────────────────────────────────────────┼─────────────────────┤");
    
    let projects = vec![
        ("A1", "30-Story High-Rise Building Design", "Civil Engineering"),
        ("A2", "Electric Vehicle Aerodynamic Design", "Automotive"),
        ("A3", "WiFi 7/8 Parameter Optimization", "Communications"),
        ("B1", "LLM Inference Cost Optimization", "AI Infrastructure"),
        ("B5", "Chip Microarchitecture Search", "Hardware"),
        ("C1", "Battery Fast Charging Strategy", "Energy"),
        ("D2", "Semiconductor Yield Optimization", "Manufacturing"),
        ("E1", "Catalyst Formulation Optimization", "Materials"),
        ("F1", "Drug Combination Screening", "Biomedical"),
        ("G2", "eVTOL Urban Aircraft Design", "Aerospace"),
        ("I1", "Mars Habitat Module Design", "Space"),
        ("I3", "Deep Sea Explorer Design", "Ocean"),
        ("Q1", "Wastewater Treatment Optimization", "Environment"),
        ("Q5", "Carbon Neutrality Pathway", "Environment"),
        ("R1", "Market Price Mechanism", "Economics"),
        ("R2", "Real Estate Market Regulation", "Economics"),
        ("S1", "Poverty Alleviation Strategy", "Social Policy"),
        ("S5", "Universal Basic Income (UBI)", "Social Policy"),
    ];
    
    for (id, name, cat) in projects {
        println!("│ {:6} │ {:59} │ {:19} │", id, name, cat);
    }
    
    println!("└────────┴─────────────────────────────────────────────────────────────┴─────────────────────┘");
    println!("\n📊 Total: 133 projects (18 shown above)");
    println!("\n💡 Use 'swind optimize --project <ID>' to run optimization");
}

fn run_optimize(project_id: &str) {
    println!("🔄 Running optimization for project: {}\n", project_id);
    
    // 简化的优化演示
    let search_space = match project_id {
        "A1" => 673_920u64,
        "A2" => 290_594_304,
        "A3" => 87_048_192,
        "B1" => 20_971_520,
        _ => 1_000_000,
    };
    
    println!("  📊 Search space: {} combinations", format_number(search_space));
    println!("  ⏳ Running sampled search (same convention as batch_optimizer)...");
    
    // 与 batch_optimizer::optimize_project 相同的评估逻辑：
    // 确定性 LCG 采样 sqrt(N) 个配置（上限 10,000），通用目标 = 参数均值，取最小。
    let sample_size = ((search_space as f64).sqrt().min(10_000.0) as u64).max(1);
    let mut seed: u64 = 12345;
    let mut rand_simple = |seed: &mut u64, max: i32| -> i32 {
        *seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        ((*seed >> 16) as i32 % (max + 1)).abs()
    };
    let mut optimal_value = f64::MAX;
    let mut valid_solutions: u64 = 0;
    for _ in 0..sample_size {
        // 6 个归一化参数（101 点网格，与 batch_optimizer 的步进网格一致）
        let mut sum = 0.0;
        for _ in 0..6 {
            sum += rand_simple(&mut seed, 100) as f64 / 100.0;
        }
        let objective = sum / 6.0; // evaluate_generic: 参数均值
        if objective > 0.0 {
            valid_solutions += 1;
            if objective < optimal_value {
                optimal_value = objective;
            }
        }
    }
    if optimal_value == f64::MAX { optimal_value = 0.0; }
    
    println!("  ✅ Optimization complete! ({} samples evaluated)", format_number(sample_size));
    println!("\n📈 Results:");
    println!("  Optimal value: {:.4}", optimal_value);
    println!("  Valid solutions: {} of {} sampled ({:.2}%)", 
        format_number(valid_solutions),
        format_number(sample_size),
        100.0 * valid_solutions as f64 / sample_size as f64
    );
    
    // 保存结果
    let output_dir = Path::new("swind_output");
    fs::create_dir_all(output_dir).ok();
    
    let result_path = output_dir.join(format!("{}_result.json", project_id));
    let result_json = format!(
        r#"{{"project_id": "{}", "search_space": {}, "evaluated_samples": {}, "optimal_value": {:.4}, "valid_solutions": {}}}"#,
        project_id, search_space, sample_size, optimal_value, valid_solutions
    );
    
    let mut file = File::create(&result_path).unwrap();
    file.write_all(result_json.as_bytes()).unwrap();
    
    println!("\n📁 Output: {}", result_path.display());
}

fn run_paper(project_id: &str, format: &str) {
    println!("📝 Generating paper for project: {}\n", project_id);
    
    let output_dir = Path::new("swind_output/papers");
    fs::create_dir_all(output_dir).ok();
    
    let title = match project_id {
        "A1" => "Optimal Structural Design for 30-Story High-Rise Buildings",
        "A2" => "Optimal Aerodynamic Shape Design for Electric Vehicles",
        "A3" => "Next-Generation WiFi 7/8 Parameter Optimization",
        "B1" => "Cost Optimization for Large Language Model Inference",
        "S1" => "Optimization of Targeted Poverty Alleviation Strategies",
        "S5" => "Universal Basic Income Parameter Optimization",
        "Q5" => "Optimal Pathway to Carbon Neutrality",
        _ => "Generic Optimization Study",
    };
    
    if format == "md" || format == "all" {
        let md_content = generate_markdown_stub(project_id, title);
        let md_path = output_dir.join(format!("{}_paper.md", project_id));
        let mut file = File::create(&md_path).unwrap();
        file.write_all(md_content.as_bytes()).unwrap();
        println!("  📄 Markdown: {}", md_path.display());
    }
    
    if format == "tex" || format == "all" {
        let tex_content = generate_latex_stub(project_id, title);
        let tex_path = output_dir.join(format!("{}_paper.tex", project_id));
        let mut file = File::create(&tex_path).unwrap();
        file.write_all(tex_content.as_bytes()).unwrap();
        println!("  📄 LaTeX: {}", tex_path.display());
    }
    
    println!("\n✅ Paper generation complete!");
}

fn generate_markdown_stub(id: &str, title: &str) -> String {
    format!(r#"# {}

**Authors**: S-wind Research Team  
**Date**: January 2026  
**Project ID**: {}

---

## Abstract

This paper presents a systematic exhaustive search methodology for optimization.
[Full content would be generated by paper_generator binary]

---

*Generated by S-wind CLI v1.0*
"#, title, id)
}

fn generate_latex_stub(id: &str, title: &str) -> String {
    format!(r#"\documentclass{{article}}
\title{{{}}}
\author{{S-wind Research Team}}
\date{{January 2026}}
\begin{{document}}
\maketitle
\begin{{abstract}}
This paper presents a systematic exhaustive search methodology for optimization.
Project ID: {}
\end{{abstract}}
\end{{document}}
"#, title, id)
}

fn run_batch() {
    println!("🚀 Running batch processing for all projects...\n");
    println!("💡 For full batch processing, use:");
    println!("   cargo run --release --bin batch_optimizer");
    println!("   cargo run --release --bin paper_generator\n");
    
    println!("📁 Output directories:");
    println!("   batch_output/        - Optimization results + 3D models");
    println!("   papers_output/       - arXiv papers (MD + LaTeX)");
}

// ============================================================================
// fit — exhaustive exact search for the weights of a weighted-mean equation
//
//   data.json: { "name": "...", "features": ["x1","x2",...],
//                "rows": [ { "label": "...", "x": ["87.7", "82.3", ...], "y": "84.8" }, ... ] }
//   Values may be decimals ("87.7"), integers or fractions ("877/10"); all are converted to exact EPR.
//
//   Hypothesis space H = { w ∈ (ℚ≥0)^m : w_i = k_i / N, Σ k_i = N }  (the simplex grid; |H| = C(N+m-1, m-1))
//   Objective       SSE(w) = Σ_rows ( y − Σ_i w_i x_i )²            (exact rational)
//   Every point of H is evaluated — the search is complete over H by construction (closure certificate), so the
//   reported optimum is the global optimum on the grid, not a sampled one. Verification mirrors Fate's grading:
//   degrees of freedom (rows − free parameters), improvement over the equal-weight baseline, and leave-one-out
//   prediction error against the same baseline. The grade is a candidate for human review, not a conclusion.
// ============================================================================

#[derive(serde::Deserialize)]
struct FitRow { label: Option<String>, x: Vec<serde_json::Value>, y: serde_json::Value }

#[derive(serde::Deserialize)]
struct FitData { name: Option<String>, features: Vec<String>, rows: Vec<FitRow> }

fn epr_from_json(v: &serde_json::Value) -> Result<EPR, String> {
    match v {
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() { return Ok(EPR::from_i128(i as i128)); }
            epr_from_str(&n.to_string())
        }
        serde_json::Value::String(s) => epr_from_str(s),
        _ => Err(format!("unsupported value {}", v)),
    }
}

/// "87.7" -> 877/10, "-1/3" -> -1/3, "12" -> 12 (exact; no f64 in the path)
fn epr_from_str(s: &str) -> Result<EPR, String> {
    let s = s.trim();
    if let Some((n, d)) = s.split_once('/') {
        let n: i128 = n.trim().parse().map_err(|_| format!("bad numerator in {}", s))?;
        let d: i128 = d.trim().parse().map_err(|_| format!("bad denominator in {}", s))?;
        if d == 0 { return Err(format!("zero denominator in {}", s)); }
        return Ok(EPR::from_ratio(n, d));
    }
    let neg = s.starts_with('-');
    let body = s.trim_start_matches(['-', '+']);
    let (int_part, frac_part) = body.split_once('.').unwrap_or((body, ""));
    let frac_part = frac_part.trim_end_matches(|c: char| c == 'e' || c == 'E');
    let digits = format!("{}{}", int_part, frac_part);
    let n: i128 = if digits.is_empty() { 0 } else { digits.parse().map_err(|_| format!("bad number {}", s))? };
    let d: i128 = 10i128.pow(frac_part.len() as u32);
    Ok(EPR::from_ratio(if neg { -n } else { n }, d))
}

/// All k ∈ ℕ^m with Σ k = n, in lexicographic order.
fn compositions(n: u32, m: usize, prefix: &mut Vec<u32>, out: &mut dyn FnMut(&[u32])) {
    if m == 1 { prefix.push(n); out(prefix); prefix.pop(); return; }
    for k in 0..=n {
        prefix.push(k);
        compositions(n - k, m - 1, prefix, out);
        prefix.pop();
    }
}

fn binomial(n: u64, k: u64) -> u64 {
    let k = k.min(n - k);
    let mut r: u128 = 1;
    for i in 0..k { r = r * (n - i) as u128 / (i + 1) as u128; }
    r as u64
}

fn sse_for(w: &[EPR], xs: &[Vec<EPR>], ys: &[EPR]) -> EPR {
    let mut sse = EPR::zero();
    for (x, y) in xs.iter().zip(ys) {
        let mut pred = EPR::zero();
        for (wi, xi) in w.iter().zip(x) { pred = pred + wi.clone() * xi.clone(); }
        let r = y.clone() - pred;
        sse = sse + r.clone() * r;
    }
    sse
}

struct FitBest { w: Vec<EPR>, sse: EPR }

/// Exact integer form of the data: every value scaled by a common denominator D so that, for weights k_i/N,
///   SSE · (N·D)² = Σ_r ( (N·D·y_r − Σ_i k_i·D·x_ir) )²      — all i128, no rounding anywhere.
/// `None` when the common denominator (or the squared residual sum) could not be guaranteed to fit in i128;
/// the caller then falls back to EPR arithmetic, which is exact but ~1000× slower.
struct FastRows { xs: Vec<Vec<i128>>, ys: Vec<i128>, n_d: i128 }

fn gcd_i128(mut a: i128, mut b: i128) -> i128 { a = a.abs(); b = b.abs(); while b != 0 { let t = a % b; a = b; b = t; } if a == 0 { 1 } else { a } }

fn fast_prepare(xs: &[Vec<EPR>], ys: &[EPR], grid: u32) -> Option<FastRows> {
    let parts = |e: &EPR| -> Option<(i128, i128)> { Some((e.numerator.try_to_i128()?, e.denominator.try_to_i128()?)) };
    let mut d: i128 = 1;
    let mut max_abs: f64 = 0.0;
    for (x, y) in xs.iter().zip(ys) {
        for e in x.iter().chain(std::iter::once(y)) {
            let (n, den) = parts(e)?;
            d = d.checked_mul(den / gcd_i128(d, den))?;
            if d > (1i128 << 62) { return None; }
            max_abs = max_abs.max((n as f64 / den as f64).abs());
        }
    }
    let n_d = d.checked_mul(grid as i128)?;
    // residual numerator ≤ N·D·(|y| + |x|max) ; sum of squares ≤ rows · that² — keep well inside i128
    let bound = (n_d as f64) * (2.0 * max_abs.max(1.0));
    if bound * bound * (xs.len().max(1) as f64) > 1.0e37 { return None; }
    let scale = |e: &EPR, mult: i128| -> Option<i128> { let (n, den) = parts(e)?; Some(n * (mult / den)) };
    let mut fx = Vec::with_capacity(xs.len());
    let mut fy = Vec::with_capacity(ys.len());
    for (x, y) in xs.iter().zip(ys) {
        fx.push(x.iter().map(|e| scale(e, d)).collect::<Option<Vec<_>>>()?);
        fy.push(scale(y, n_d)?);
    }
    Some(FastRows { xs: fx, ys: fy, n_d })
}

#[inline]
fn sse_fast(ks: &[u32], rows: &FastRows) -> i128 {
    let mut sse: i128 = 0;
    for (x, y) in rows.xs.iter().zip(&rows.ys) {
        let mut pred: i128 = 0;
        for (k, xi) in ks.iter().zip(x) { pred += (*k as i128) * xi; }
        let r = y - pred;
        sse += r * r;
    }
    sse
}

/// Complete enumeration of the simplex grid; returns the best `top` vectors (ties kept in enumeration order).
fn fit_grid(xs: &[Vec<EPR>], ys: &[EPR], m: usize, grid: u32, top: usize) -> (Vec<FitBest>, u64) {
    let mut evaluated: u64 = 0;
    let n_epr = EPR::from_i128(grid as i128);
    let to_w = |ks: &[u32]| -> Vec<EPR> { ks.iter().map(|k| EPR::from_i128(*k as i128) / n_epr.clone()).collect() };
    let mut prefix = Vec::with_capacity(m);
    if let Some(rows) = fast_prepare(xs, ys, grid) {
        // exact integer path: keep the top K as (integer SSE·(N·D)², k-vector); convert to EPR only at the end
        let mut best: Vec<(i128, Vec<u32>)> = Vec::new();
        compositions(grid, m, &mut prefix, &mut |ks: &[u32]| {
            evaluated += 1;
            let s = sse_fast(ks, &rows);
            let pos = best.iter().position(|b| s < b.0).unwrap_or(best.len());
            if pos < top {
                best.insert(pos, (s, ks.to_vec()));
                if best.len() > top { best.pop(); }
            }
        });
        let denom = EPR::from_i128(rows.n_d) * EPR::from_i128(rows.n_d);
        let out = best.into_iter().map(|(s, ks)| FitBest { w: to_w(&ks), sse: EPR::from_i128(s) / denom.clone() }).collect();
        return (out, evaluated);
    }
    let mut best: Vec<FitBest> = Vec::new();
    compositions(grid, m, &mut prefix, &mut |ks: &[u32]| {
        evaluated += 1;
        let w = to_w(ks);
        let sse = sse_for(&w, xs, ys);
        let pos = best.iter().position(|b| sse < b.sse).unwrap_or(best.len());
        if pos < top {
            best.insert(pos, FitBest { w, sse });
            if best.len() > top { best.pop(); }
        }
    });
    (best, evaluated)
}

fn run_fit(args: &[String]) {
    let mut path: Option<String> = None;
    let mut grid: u32 = 20;
    let mut top: usize = 10;
    let mut out_path: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--grid" => { grid = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(20); i += 2; }
            "--top" => { top = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(10); i += 2; }
            "--out" => { out_path = args.get(i + 1).cloned(); i += 2; }
            other => { if path.is_none() { path = Some(other.to_string()); } i += 1; }
        }
    }
    let path = match path { Some(p) => p, None => { println!("Usage: swind fit <data.json> [--grid N] [--top K] [--out result.json]"); std::process::exit(2); } };
    let raw = match fs::read_to_string(&path) { Ok(s) => s, Err(e) => { println!("Cannot read {}: {}", path, e); std::process::exit(2); } };
    let data: FitData = match serde_json::from_str(&raw) { Ok(d) => d, Err(e) => { println!("Bad data file: {}", e); std::process::exit(2); } };
    let m = data.features.len();
    if m < 2 || data.rows.is_empty() { println!("Need ≥2 features and ≥1 row."); std::process::exit(2); }
    let mut xs: Vec<Vec<EPR>> = Vec::new();
    let mut ys: Vec<EPR> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    for (ri, row) in data.rows.iter().enumerate() {
        if row.x.len() != m { println!("Row {} has {} features, expected {}.", ri, row.x.len(), m); std::process::exit(2); }
        let x: Result<Vec<EPR>, String> = row.x.iter().map(epr_from_json).collect();
        let y = epr_from_json(&row.y);
        match (x, y) {
            (Ok(x), Ok(y)) => { xs.push(x); ys.push(y); labels.push(row.label.clone().unwrap_or_else(|| format!("row{}", ri + 1))); }
            (Err(e), _) | (_, Err(e)) => { println!("Row {}: {}", ri, e); std::process::exit(2); }
        }
    }
    let n_rows = xs.len();
    let space = binomial((grid as u64) + (m as u64) - 1, (m as u64) - 1);
    println!("Mode: fit (exhaustive exact search on the simplex grid)");
    println!("Data: {} — {} rows × {} features", data.name.clone().unwrap_or_else(|| path.clone()), n_rows, m);
    println!("Hypothesis space: w_i = k_i/{}, Σk = {} → |H| = {} points (all evaluated)", grid, grid, format_number(space));

    let arithmetic = if fast_prepare(&xs, &ys, grid).is_some() { "i128 common-denominator (exact)" } else { "EPR arbitrary precision (exact, slow)" };
    println!("Arithmetic: {}", arithmetic);
    let t0 = std::time::Instant::now();
    let (best, evaluated) = fit_grid(&xs, &ys, m, grid, top);
    let elapsed = t0.elapsed();
    let closure = evaluated == space;

    // baseline: equal weights (the 行言 SUM/n convention)
    let equal: Vec<EPR> = (0..m).map(|_| EPR::from_ratio(1, m as i128)).collect();
    let sse_equal = sse_for(&equal, &xs, &ys);
    let opt = &best[0];
    let free_params = m as i64 - 1;
    let dof = n_rows as i64 - free_params;
    let rmse = |sse: &EPR| (sse.to_f64_lossy() / n_rows as f64).sqrt();
    let improvement = if sse_equal.is_zero() { 0.0 } else { 1.0 - opt.sse.to_f64_lossy() / sse_equal.to_f64_lossy() };

    // leave-one-out: refit on n−1 rows, predict the held-out row, compare with the equal-weight prediction
    let mut loo_sq = 0.0f64;
    let mut loo_sq_equal = 0.0f64;
    let mut loo_rows: Vec<serde_json::Value> = Vec::new();
    if n_rows >= 3 {
        for h in 0..n_rows {
            let xs_h: Vec<Vec<EPR>> = xs.iter().enumerate().filter(|(i, _)| *i != h).map(|(_, x)| x.clone()).collect();
            let ys_h: Vec<EPR> = ys.iter().enumerate().filter(|(i, _)| *i != h).map(|(_, y)| y.clone()).collect();
            let (b, _) = fit_grid(&xs_h, &ys_h, m, grid, 1);
            let pred = |w: &[EPR]| { let mut p = EPR::zero(); for (wi, xi) in w.iter().zip(&xs[h]) { p = p + wi.clone() * xi.clone(); } p };
            let p_fit = pred(&b[0].w);
            let p_eq = pred(&equal);
            let e_fit = (ys[h].clone() - p_fit.clone()).to_f64_lossy();
            let e_eq = (ys[h].clone() - p_eq.clone()).to_f64_lossy();
            loo_sq += e_fit * e_fit;
            loo_sq_equal += e_eq * e_eq;
            loo_rows.push(serde_json::json!({ "label": labels[h], "y": ys[h].to_string(), "pred": p_fit.to_string(), "predEqual": p_eq.to_string(),
                                              "weights": b[0].w.iter().map(|w| w.to_string()).collect::<Vec<_>>() }));
        }
    }
    let loo_rmse = if n_rows >= 3 { (loo_sq / n_rows as f64).sqrt() } else { f64::NAN };
    let loo_rmse_equal = if n_rows >= 3 { (loo_sq_equal / n_rows as f64).sqrt() } else { f64::NAN };

    let grade = if dof <= 0 { "TrivialInterpolation" }
        else if improvement < 0.05 { "EqualWeightsSuffice" }
        else if n_rows >= 3 && loo_rmse < loo_rmse_equal { "CrossValidatedCandidate" }
        else { "DescriptiveOnly" };
    let conclusion = match grade {
        "TrivialInterpolation" => "Free parameters ≥ rows: any weights can be fitted — the optimum carries no information.",
        "EqualWeightsSuffice" => "The exhaustive optimum beats the equal-weight mean by < 5 % of SSE — keep SUM/n.",
        "CrossValidatedCandidate" => "Optimum beats equal weights in-sample and on leave-one-out prediction — candidate for human review.",
        _ => "Fits the given rows better than equal weights but does not predict held-out rows better — descriptive only.",
    };

    println!("\nEvaluated: {} / {} grid points in {:.2?} — closure: {}", format_number(evaluated), format_number(space), elapsed, if closure { "COMPLETE" } else { "INCOMPLETE" });
    println!("Optimal weights (exact):");
    for (f, w) in data.features.iter().zip(&opt.w) { println!("  {:<14} {}  (≈ {:.4})", f, w, w.to_f64_lossy()); }
    println!("SSE(optimal) = {}  (≈ {:.6}, RMSE {:.4})", opt.sse, opt.sse.to_f64_lossy(), rmse(&opt.sse));
    println!("SSE(equal)   = {}  (≈ {:.6}, RMSE {:.4})  improvement {:.1}%", sse_equal, sse_equal.to_f64_lossy(), rmse(&sse_equal), improvement * 100.0);
    println!("Non-triviality: rows={} free params={} DoF={}", n_rows, free_params, dof);
    if n_rows >= 3 { println!("Leave-one-out RMSE: fitted {:.4} vs equal {:.4}", loo_rmse, loo_rmse_equal); }
    println!("\n--- Assessment (candidate for human review, not a conclusion) ---");
    println!("Grade: {}", grade);
    println!("Conclusion: {}", conclusion);
    if best.len() > 1 {
        println!("\nRunners-up:");
        for b in best.iter().skip(1).take(top - 1) {
            let ws: Vec<String> = b.w.iter().map(|w| w.to_string()).collect();
            println!("  [{}]  SSE {} (≈ {:.6})", ws.join(", "), b.sse, b.sse.to_f64_lossy());
        }
    }

    if let Some(out) = out_path {
        let result = serde_json::json!({
            "name": data.name,
            "features": data.features,
            "rows": n_rows,
            "grid": grid,
            "hypothesisSpace": space,
            "evaluated": evaluated,
            "closure": closure,
            "arithmetic": arithmetic,
            "elapsedMs": elapsed.as_millis() as u64,
            "weights": opt.w.iter().map(|w| w.to_string()).collect::<Vec<_>>(),
            "weightsApprox": opt.w.iter().map(|w| w.to_f64_lossy()).collect::<Vec<_>>(),
            "sse": opt.sse.to_string(),
            "sseApprox": opt.sse.to_f64_lossy(),
            "sseEqual": sse_equal.to_string(),
            "sseEqualApprox": sse_equal.to_f64_lossy(),
            "improvement": improvement,
            "dof": dof,
            "looRmse": if loo_rmse.is_nan() { serde_json::Value::Null } else { serde_json::json!(loo_rmse) },
            "looRmseEqual": if loo_rmse_equal.is_nan() { serde_json::Value::Null } else { serde_json::json!(loo_rmse_equal) },
            "loo": loo_rows,
            "grade": grade,
            "conclusion": conclusion,
            "runnersUp": best.iter().skip(1).map(|b| serde_json::json!({ "weights": b.w.iter().map(|w| w.to_string()).collect::<Vec<_>>(), "sse": b.sse.to_string() })).collect::<Vec<_>>(),
        });
        match fs::write(&out, serde_json::to_string_pretty(&result).unwrap()) {
            Ok(()) => println!("\n📁 Output: {}", out),
            Err(e) => println!("\nFailed to write {}: {}", out, e),
        }
    }
}
