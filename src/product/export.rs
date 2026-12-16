//! Unified multi-channel delivery for industry / category runs.
//!
//! Algebraic [`SolutionBundle`] remains the source of truth. This module projects it into
//! channels that stay compatible with each other:
//! - **json** — versioned envelope (`swind.delivery.v1`)
//! - **profile** — domain output profile (which channels + industry software targets)
//! - **markdown** — industry adapter memo
//! - **excel** — CSV sheets Excel / LibreOffice / Sheets can open (no xlsx dependency)
//! - **drawings** — 2D design drawings: SVG (plan) + DXF (CAD)
//! - **scene_3d** — parametric scene + OBJ + glTF (Blender / FreeCAD / viewers)
//! - **integrations** — CAD/BIM/GIS/OR/SRE/BI/AI host connector scaffolds
//! - **ai** — OpenAI-compatible chat + tool schemas for downstream LLMs (never invent OK)
//!
//! Drawings/models are **planning envelopes**, not stamped fabrication or AHJ-approved plans.

use super::adapters::{adapt, AdaptedOutput};
use super::ai_verify::{host_tool_dispatch_spec, prompt_template};
use super::contracts::{contract_from_bundle, dxf_handoff_json, ContractPack};
use super::integrations::{integrations_from_bundle, channel_enabled, IntegrationSet};
use super::layout::{layout_nodes, SceneNode};
use super::profiles::{profile_for_pack, OutputProfile};
use super::provenance::{
    build_provenance, disclaimer_markdown, pending_markdown, provenance_to_json,
};
use super::scale::{scale_for_counts, scale_json};
use super::schema::{RunRecord, SolutionBundle};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

pub const DELIVERY_SCHEMA: &str = "swind.delivery.v1";
pub const SCENE_SCHEMA: &str = "swind.scene.v1";
pub const DRAWING_SCHEMA: &str = "swind.drawing.v1";
pub const AI_SCHEMA: &str = "swind.ai_context.v1";
pub const EXCEL_SCHEMA: &str = "swind.excel_workbook.v1";

/// One written artifact path relative to an export directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactRef {
    pub kind: String,
    pub path: String,
    #[serde(default)]
    pub media_type: String,
}

/// Versioned multi-channel delivery package.
#[derive(Debug, Clone, Serialize)]
pub struct DeliveryPackage {
    pub schema: &'static str,
    pub customer_id: String,
    pub case_id: String,
    pub pack_id: String,
    pub channels: DeliveryChannels,
    /// Stable handle: `{customer}/{case}`.
    pub run_key: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeliveryChannels {
    /// Domain-aware channel + software target selection.
    pub profile: OutputProfile,
    pub algebraic: SolutionBundle,
    pub industry: AdaptedOutput,
    pub excel: ExcelWorkbook,
    /// 2D design drawings (plan SVG + DXF).
    pub drawings: DrawingSet,
    pub scene_3d: Scene3d,
    /// Industry software + AI host connector scaffolds.
    pub integrations: IntegrationSet,
    /// Minimal connector contract + JSON Schemas.
    pub contract: ContractPack,
    pub ai: AiContext,
}

/// 2D drawing pack derived from the same AABB nodes as the 3D scene (top-down plan).
#[derive(Debug, Clone, Serialize)]
pub struct DrawingSet {
    pub schema: &'static str,
    pub unit: &'static str,
    pub pack_id: String,
    pub candidate_id: String,
    pub title: String,
    /// SVG plan view (open in browser / Inkscape / Illustrator).
    pub svg_plan: String,
    /// Minimal DXF R12 entities (AutoCAD / LibreCAD / QCAD).
    pub dxf_plan: String,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExcelWorkbook {
    pub schema: &'static str,
    /// Sheet name → CSV text (UTF-8). Open in Excel via Data → From Text/CSV or double-click after save.
    pub sheets: BTreeMap<String, String>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Scene3d {
    pub schema: &'static str,
    pub unit: &'static str,
    pub pack_id: String,
    pub variants: Vec<SceneVariant>,
    pub export_targets: Vec<&'static str>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SceneVariant {
    pub candidate_id: String,
    pub rank: usize,
    pub decision: String,
    pub nodes: Vec<SceneNode>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiContext {
    pub schema: &'static str,
    /// OpenAI Chat Completions–shaped messages (`role` + `content`).
    pub messages: Vec<Value>,
    /// Tool / function definitions for tool-calling models.
    pub tools: Vec<Value>,
    /// Compact digest for RAG embeddings (no secrets beyond case metadata).
    pub rag_digest: String,
    /// Hard rules the model must not violate.
    pub guardrails: Vec<String>,
    pub preferred_response_schema: Value,
}

/// Build the full delivery package from a run record.
pub fn deliver(record: &RunRecord) -> DeliveryPackage {
    let profile = profile_for_pack(&record.bundle.pack_id);
    let industry = adapt(&record.bundle);
    let excel = excel_from_bundle(record);
    let scene_3d = scene_from_bundle(&record.bundle);
    let drawings = drawings_from_scene(&record.bundle, &scene_3d);
    let integrations = integrations_from_bundle(&record.bundle, &profile);
    let contract = contract_from_bundle(&record.bundle);
    let ai = ai_from_record(record, &industry, &profile);
    DeliveryPackage {
        schema: DELIVERY_SCHEMA,
        customer_id: record.customer_id.clone(),
        case_id: record.case_id.clone(),
        pack_id: record.bundle.pack_id.clone(),
        run_key: format!("{}/{}", record.customer_id, record.case_id),
        channels: DeliveryChannels {
            profile,
            algebraic: record.bundle.clone(),
            industry,
            excel,
            drawings,
            scene_3d,
            integrations,
            contract,
            ai,
        },
    }
}

/// Convenience when only a bundle is available (no request echo).
pub fn deliver_bundle(bundle: &SolutionBundle) -> DeliveryPackage {
    let profile = profile_for_pack(&bundle.pack_id);
    let industry = adapt(bundle);
    let excel = excel_from_bundle_only(bundle);
    let scene_3d = scene_from_bundle(bundle);
    let drawings = drawings_from_scene(bundle, &scene_3d);
    let integrations = integrations_from_bundle(bundle, &profile);
    let contract = contract_from_bundle(bundle);
    let ai = ai_from_bundle(bundle, &industry, &profile);
    DeliveryPackage {
        schema: DELIVERY_SCHEMA,
        customer_id: bundle.customer_id.clone(),
        case_id: bundle.case_id.clone(),
        pack_id: bundle.pack_id.clone(),
        run_key: format!("{}/{}", bundle.customer_id, bundle.case_id),
        channels: DeliveryChannels {
            profile,
            algebraic: bundle.clone(),
            industry,
            excel,
            drawings,
            scene_3d,
            integrations,
            contract,
            ai,
        },
    }
}

fn excel_from_bundle(record: &RunRecord) -> ExcelWorkbook {
    let mut wb = excel_from_bundle_only(&record.bundle);
    let mut params = String::from("name,value,unit,status,source\n");
    for p in &record.request.params {
        params.push_str(&format!(
            "{},{},{},{},{}\n",
            csv_esc(&p.name),
            csv_esc(&p.value),
            csv_esc(&p.unit),
            csv_esc(&p.status),
            csv_esc(&p.source)
        ));
    }
    wb.sheets.insert("params".into(), params);
    wb.sheets.insert(
        "request".into(),
        format!(
            "field,value\ncustomer_id,{}\ncase_id,{}\ntitle,{}\nbrief,{}\nalternatives,{}\n",
            csv_esc(&record.request.customer_id),
            csv_esc(&record.request.case_id),
            csv_esc(&record.request.title),
            csv_esc(&record.request.brief),
            record.request.alternatives
        ),
    );
    wb
}

fn excel_from_bundle_only(bundle: &SolutionBundle) -> ExcelWorkbook {
    let mut sheets = BTreeMap::new();
    sheets.insert(
        "summary".into(),
        format!(
            "field,value\ncustomer_id,{}\ncase_id,{}\npack_id,{}\nobjective,{}\nunit,{}\nevaluated,{}\nfeasible,{}\ncandidates,{}\npending,{}\nstandards,{}\n",
            csv_esc(&bundle.customer_id),
            csv_esc(&bundle.case_id),
            csv_esc(&bundle.pack_id),
            csv_esc(&bundle.objective.name),
            csv_esc(&bundle.objective.unit),
            bundle.evaluated,
            bundle.feasible,
            bundle.alternatives.len(),
            csv_esc(&bundle.pending_scope.join("; ")),
            csv_esc(&bundle.standards_priority.join("; ")),
        ),
    );

    let mut alts = String::from(
        "rank,candidate_id,decision,objective_value,objective_value_f,gap,gap_f,detail,pending_scope\n",
    );
    for a in &bundle.alternatives {
        alts.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            a.rank,
            csv_esc(&a.candidate_id),
            csv_esc(&a.decision),
            csv_esc(&a.objective_value),
            a.objective_value_f.map(|x| x.to_string()).unwrap_or_default(),
            csv_esc(a.gap.as_deref().unwrap_or("")),
            a.gap_f.map(|x| x.to_string()).unwrap_or_default(),
            csv_esc(&a.detail),
            csv_esc(&a.pending_scope.join("; ")),
        ));
    }
    sheets.insert("alternatives".into(), alts);

    let mut rej = String::from("reason,count\n");
    for r in &bundle.rejections {
        rej.push_str(&format!("{},{}\n", csv_esc(&r.reason), r.count));
    }
    sheets.insert("rejections".into(), rej);

    let mut pending = String::from("scope_id,status,rule\n");
    for id in &bundle.pending_scope {
        pending.push_str(&format!(
            "{},PENDING,Do not upgrade to OK without external evidence\n",
            csv_esc(id)
        ));
    }
    if bundle.pending_scope.is_empty() {
        pending.push_str(",,No pack-level PENDING; site AHJ may still apply\n");
    }
    sheets.insert("pending".into(), pending);

    // Cover sheet for compliance visibility
    let mut cover = String::from("field,value\n");
    cover.push_str(&format!("pack_id,{}\n", csv_esc(&bundle.pack_id)));
    cover.push_str(&format!(
        "pending_count,{}\n",
        bundle.pending_scope.len()
    ));
    cover.push_str(&format!(
        "pending_ids,{}\n",
        csv_esc(&bundle.pending_scope.join("|"))
    ));
    cover.push_str("drawing_status,PLANNING_ENVELOPE_NOT_SEALED\n");
    cover.push_str("read_first,PENDING.md|DISCLAIMER.md|provenance.json\n");
    sheets.insert("pending_cover".into(), cover);

    ExcelWorkbook {
        schema: EXCEL_SCHEMA,
        sheets,
        notes: vec![
            "CSV UTF-8; open in Excel via Data > From Text/CSV (comma, UTF-8).".into(),
            "objective_value is exact rational n/d; *_f columns are display-only floats.".into(),
            "Do not treat PENDING rows as cleared compliance.".into(),
            "Open excel/pending_cover.csv first — compliance visibility sheet.".into(),
        ],
    }
}

fn csv_esc(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn scene_from_bundle(bundle: &SolutionBundle) -> Scene3d {
    let variants = bundle
        .alternatives
        .iter()
        .map(|a| SceneVariant {
            candidate_id: a.candidate_id.clone(),
            rank: a.rank,
            decision: a.decision.clone(),
            nodes: layout_nodes(bundle.pack_id.as_str(), a),
        })
        .collect();
    Scene3d {
        schema: SCENE_SCHEMA,
        unit: "m",
        pack_id: bundle.pack_id.clone(),
        variants,
        export_targets: vec!["gltf", "obj", "svg_plan", "dxf_plan", "freecad", "blender_json"],
        notes: vec![
            "Parametric AABB scene — not a certified fabrication model.".into(),
            "Downstream tools should map `kind` to BIM/CAD families.".into(),
            "Sizes are planning placeholders derived from decision tokens when possible.".into(),
            "2D plan drawings (SVG/DXF) project X–Y; Z is height.".into(),
        ],
    }
}

fn drawings_from_scene(bundle: &SolutionBundle, scene: &Scene3d) -> DrawingSet {
    let (cand, nodes) = scene
        .variants
        .first()
        .map(|v| (v.candidate_id.as_str(), v.nodes.as_slice()))
        .unwrap_or(("", &[]));
    DrawingSet {
        schema: DRAWING_SCHEMA,
        unit: "m",
        pack_id: bundle.pack_id.clone(),
        candidate_id: cand.to_string(),
        title: format!("{} — plan (rank-1)", bundle.title),
        svg_plan: nodes_to_svg_simple(
            &bundle.title,
            &bundle.pack_id,
            cand,
            nodes,
            &bundle.pending_scope,
        ),
        dxf_plan: nodes_to_dxf(cand, nodes),
        notes: vec![
            "SVG/DXF are schematic planning drawings, not sealed construction documents.".into(),
            "Scale bar is approximate; verify units before fabrication.".into(),
            "PENDING / AHJ items are not cleared by exporting a drawing.".into(),
            "Higher ranks written under drawings/rankN/ when multiple alternatives exist.".into(),
            "See PENDING.md and DISCLAIMER.md in the delivery root.".into(),
        ],
    }
}

fn nodes_to_svg_simple(
    title: &str,
    pack_id: &str,
    candidate_id: &str,
    nodes: &[SceneNode],
    pending_scope: &[String],
) -> String {
    let pad = 1.0;
    let mut min_x = 0.0f64;
    let mut min_y = 0.0f64;
    let mut max_x = 10.0f64;
    let mut max_y = 10.0f64;
    for n in nodes {
        min_x = min_x.min(n.origin_m[0]);
        min_y = min_y.min(n.origin_m[1]);
        max_x = max_x.max(n.origin_m[0] + n.size_m[0]);
        max_y = max_y.max(n.origin_m[1] + n.size_m[1]);
    }
    let w = (max_x - min_x + 2.0 * pad).max(1.0);
    let h = (max_y - min_y + 2.0 * pad).max(1.0);
    let scale = 40.0; // px per metre
    let vw = w * scale;
    let vh = h * scale + 48.0;
    let mut out = format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{vw:.0}" height="{vh:.0}" viewBox="0 0 {vw:.1} {vh:.1}">
  <title>{title}</title>
  <desc>swind {schema} pack={pack} candidate={cand}</desc>
  <rect width="100%" height="100%" fill="#f7f7f4"/>
  <g font-family="Segoe UI, Helvetica, Arial, sans-serif" font-size="12" fill="#222">
    <text x="12" y="18">{title}</text>
    <text x="12" y="34" fill="#555">pack={pack} · candidate={cand} · unit=m · PLAN (top view)</text>
    <text x="12" y="50" fill="#a33" font-size="11">{watermark}</text>
  </g>
  <g transform="translate({tx:.2},{ty:.2}) scale({scale},{scale})">
    <rect x="{gx:.3}" y="{gy:.3}" width="{gw:.3}" height="{gh:.3}" fill="none" stroke="#bbb" stroke-width="{sw:.4}"/>
"##,
        vw = vw,
        vh = vh + 16.0,
        title = xml_esc(title),
        schema = DRAWING_SCHEMA,
        pack = xml_esc(pack_id),
        cand = xml_esc(candidate_id),
        watermark = xml_esc(&if pending_scope.is_empty() {
            "PLANNING ENVELOPE — not a sealed / AHJ-approved drawing".to_string()
        } else {
            format!(
                "PLANNING ENVELOPE — PENDING: {}",
                pending_scope.join(", ")
            )
        }),
        tx = pad * scale,
        ty = 56.0 + pad * scale,
        scale = scale,
        gx = min_x,
        gy = min_y,
        gw = max_x - min_x,
        gh = max_y - min_y,
        sw = 0.05,
    );
    for n in nodes {
        let (r, g, b, a) = n
            .color_rgba
            .map(|c| {
                (
                    (c[0] * 255.0) as u8,
                    (c[1] * 255.0) as u8,
                    (c[2] * 255.0) as u8,
                    c[3],
                )
            })
            .unwrap_or((90, 120, 160, 0.85));
        out.push_str(&format!(
            r##"    <rect x="{x:.3}" y="{y:.3}" width="{w:.3}" height="{h:.3}" fill="rgba({r},{g},{b},{a:.2})" stroke="#222" stroke-width="{sw:.4}"/>
    <text x="{tx:.3}" y="{ty:.3}" font-size="{fs:.3}" fill="#111">{label}</text>
"##,
            x = n.origin_m[0],
            y = n.origin_m[1],
            w = n.size_m[0],
            h = n.size_m[1],
            r = r,
            g = g,
            b = b,
            a = a,
            sw = 0.03,
            tx = n.origin_m[0] + 0.08,
            ty = n.origin_m[1] + 0.35,
            fs = 0.28,
            label = xml_esc(&format!("{} ({})", n.label, n.kind)),
        ));
    }
    // 1 m scale bar
    let sbx = min_x;
    let sby = max_y + 0.4;
    out.push_str(&format!(
        r##"    <line x1="{x0:.3}" y1="{y:.3}" x2="{x1:.3}" y2="{y:.3}" stroke="#000" stroke-width="{sw:.4}"/>
    <text x="{x0:.3}" y="{ty:.3}" font-size="0.25">1 m</text>
  </g>
</svg>
"##,
        x0 = sbx,
        x1 = sbx + 1.0,
        y = sby,
        ty = sby + 0.35,
        sw = 0.04,
    ));
    out
}

fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn nodes_to_dxf(candidate_id: &str, nodes: &[SceneNode]) -> String {
    // Minimal DXF R12: HEADER + ENTITIES (LINE rectangles) + ENDSEC/EOF
    // Layers prefer `meta.cad_layer` then kind (AutoCAD / LibreCAD friendly).
    let mut out = String::from("0\nSECTION\n2\nHEADER\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    out.push_str(&format!(
        "0\nTEXT\n8\nTITLE\n10\n0.0\n20\n-1.0\n40\n0.4\n1\nswind plan {cand}\n",
        cand = candidate_id
    ));
    for n in nodes {
        let layer = n
            .meta
            .get("cad_layer")
            .map(|s| s.as_str())
            .unwrap_or(n.kind.as_str());
        let x0 = n.origin_m[0];
        let y0 = n.origin_m[1];
        let x1 = x0 + n.size_m[0];
        let y1 = y0 + n.size_m[1];
        let pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
        for w in pts.windows(2) {
            out.push_str(&format!(
                "0\nLINE\n8\n{layer}\n10\n{x0:.4}\n20\n{y0:.4}\n11\n{x1:.4}\n21\n{y1:.4}\n",
                layer = layer,
                x0 = w[0].0,
                y0 = w[0].1,
                x1 = w[1].0,
                y1 = w[1].1,
            ));
        }
        out.push_str(&format!(
            "0\nTEXT\n8\nLABELS\n10\n{x:.4}\n20\n{y:.4}\n40\n0.25\n1\n{label}\n",
            x = x0 + 0.1,
            y = y0 + 0.3,
            label = n.id,
        ));
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    out
}

/// Minimal glTF 2.0 JSON (embedded buffer of box meshes) for one scene variant.
pub fn scene_variant_to_gltf(v: &SceneVariant) -> Value {
    let mut meshes = Vec::new();
    let mut nodes = Vec::new();
    let mut accessors = Vec::new();
    let mut buffer_views = Vec::new();
    let mut bin: Vec<u8> = Vec::new();

    let faces: [[u16; 3]; 12] = [
        [0, 1, 2],
        [0, 2, 3],
        [4, 6, 5],
        [4, 7, 6],
        [0, 5, 1],
        [0, 4, 5],
        [3, 2, 6],
        [3, 6, 7],
        [0, 3, 7],
        [0, 7, 4],
        [1, 5, 6],
        [1, 6, 2],
    ];

    for n in &v.nodes {
        let [sx, sy, sz] = n.size_m;
        let [ox, oy, oz] = n.origin_m;
        let corners = [
            [ox, oy, oz],
            [ox + sx, oy, oz],
            [ox + sx, oy + sy, oz],
            [ox, oy + sy, oz],
            [ox, oy, oz + sz],
            [ox + sx, oy, oz + sz],
            [ox + sx, oy + sy, oz + sz],
            [ox, oy + sy, oz + sz],
        ];
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let pos_start = bin.len();
        for c in &corners {
            for x in c {
                bin.extend_from_slice(&(*x as f32).to_le_bytes());
            }
        }
        let pos_len = bin.len() - pos_start;
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let idx_start = bin.len();
        for f in &faces {
            for &vi in f {
                bin.extend_from_slice(&vi.to_le_bytes());
            }
        }
        let idx_len = bin.len() - idx_start;

        let bv_pos = buffer_views.len();
        buffer_views.push(json!({
            "buffer": 0, "byteOffset": pos_start, "byteLength": pos_len, "target": 34962
        }));
        let acc_pos = accessors.len();
        accessors.push(json!({
            "bufferView": bv_pos, "componentType": 5126, "count": 8, "type": "VEC3",
            "max": [ox + sx, oy + sy, oz + sz], "min": [ox, oy, oz]
        }));
        let bv_idx = buffer_views.len();
        buffer_views.push(json!({
            "buffer": 0, "byteOffset": idx_start, "byteLength": idx_len, "target": 34963
        }));
        let acc_idx = accessors.len();
        accessors.push(json!({
            "bufferView": bv_idx, "componentType": 5123, "count": 36, "type": "SCALAR"
        }));
        let mesh_i = meshes.len();
        meshes.push(json!({
            "name": n.id,
            "primitives": [{ "attributes": { "POSITION": acc_pos }, "indices": acc_idx, "mode": 4 }]
        }));
        nodes.push(json!({ "name": n.id, "mesh": mesh_i }));
    }

    let uri = format!("data:application/octet-stream;base64,{}", base64_encode(&bin));
    json!({
        "asset": { "version": "2.0", "generator": "swind.scene.v1" },
        "scenes": [{ "nodes": (0..nodes.len()).collect::<Vec<_>>() }],
        "scene": 0,
        "nodes": nodes,
        "meshes": meshes,
        "accessors": accessors,
        "bufferViews": buffer_views,
        "buffers": [{ "byteLength": bin.len(), "uri": uri }],
        "extras": {
            "candidate_id": v.candidate_id,
            "decision": v.decision,
            "note": "Planning AABB mesh — not a fabrication solid model"
        }
    })
}

fn base64_encode(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let a = chunk[0] as u32;
        let b = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let c = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (a << 16) | (b << 8) | c;
        out.push(T[((triple >> 18) & 63) as usize] as char);
        out.push(T[((triple >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(T[((triple >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(T[(triple & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn ai_from_record(
    record: &RunRecord,
    industry: &AdaptedOutput,
    profile: &OutputProfile,
) -> AiContext {
    let mut ctx = ai_from_bundle(&record.bundle, industry, profile);
    ctx.messages.insert(
        1,
        json!({
            "role": "user",
            "content": format!(
                "Case brief:\n{}\n\nLabels: {:?}\nPrefer standards: {:?}\nTags: {:?}",
                record.request.brief,
                record.request.labels,
                record.request.prefer_standards,
                record.request.tags
            )
        }),
    );
    ctx
}

fn ai_mode_system(profile: &OutputProfile, industry_format: &str) -> String {
    let template = prompt_template(profile.ai_mode);
    format!(
        "{template}\n\n---\nDelivery schema={schema} domain={domain} pack={pack} ai_mode={mode} industry_format={fmt}. \
         Algebraic evidence is authoritative. Host MUST run verify_pending on your answers.",
        template = template.trim(),
        schema = DELIVERY_SCHEMA,
        domain = profile.domain,
        pack = profile.pack_id,
        mode = profile.ai_mode,
        fmt = industry_format
    )
}

fn ai_from_bundle(
    bundle: &SolutionBundle,
    industry: &AdaptedOutput,
    profile: &OutputProfile,
) -> AiContext {
    let summary = json!({
        "customer_id": bundle.customer_id,
        "case_id": bundle.case_id,
        "pack_id": bundle.pack_id,
        "domain": profile.domain,
        "ai_mode": profile.ai_mode,
        "software_targets": profile.software.iter().map(|s| s.id).collect::<Vec<_>>(),
        "objective": bundle.objective,
        "evaluated": bundle.evaluated,
        "feasible": bundle.feasible,
        "pending_scope": bundle.pending_scope,
        "standards_priority": bundle.standards_priority,
        "alternatives": bundle.alternatives.iter().map(|a| json!({
            "candidate_id": a.candidate_id,
            "rank": a.rank,
            "decision": a.decision,
            "objective_value": a.objective_value,
            "gap_f": a.gap_f,
            "pending_scope": a.pending_scope,
        })).collect::<Vec<_>>(),
    });

    let guardrails = vec![
        "Never upgrade PENDING / Not-computed scope to OK or 'compliant'.".into(),
        "Treat objective_value rationals as exact; floats are display-only.".into(),
        "Do not invent standard clause numbers or table values not present in context.".into(),
        "If asked for registration/listing/AHJ, answer PENDING and name the scope id.".into(),
        "Prefer citing candidate_id when discussing a design.".into(),
        "When recommending software import, use only artifacts listed in the output profile.".into(),
    ];

    let tools = vec![
        json!({
            "type": "function",
            "function": {
                "name": "get_candidate",
                "description": "Fetch one alternative by candidate_id from the S-wind bundle.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "candidate_id": { "type": "string" }
                    },
                    "required": ["candidate_id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_pending_scope",
                "description": "List Not-computed / PENDING scope ids for the run.",
                "parameters": { "type": "object", "properties": {} }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "export_channel",
                "description": "Ask host to materialize a delivery channel or connector.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "channel": {
                            "type": "string",
                            "enum": [
                                "excel", "scene_3d", "drawings", "markdown", "json",
                                "gltf", "svg", "dxf", "integrations", "geojson", "mps"
                            ]
                        }
                    },
                    "required": ["channel"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_software_targets",
                "description": "List CAD/BIM/GIS/OR/BI/SRE software connectors for this pack.",
                "parameters": { "type": "object", "properties": {} }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "verify_pending",
                "description": "Host validates a draft answer does not upgrade PENDING scope to OK/compliant.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "answer": { "type": "string" }
                    },
                    "required": ["answer"]
                }
            }
        }),
    ];

    let soft: Vec<String> = profile
        .software
        .iter()
        .map(|s| format!("{} ({})", s.title, s.artifacts.join(", ")))
        .collect();

    let messages = vec![
        json!({
            "role": "system",
            "content": ai_mode_system(profile, industry.format)
        }),
        json!({
            "role": "user",
            "content": format!(
                "S-wind solution bundle JSON:\n{}\n\nMemo (truncated):\n{}\n\nSoftware targets:\n- {}",
                serde_json::to_string_pretty(&summary).unwrap_or_default(),
                industry.markdown.chars().take(4000).collect::<String>(),
                soft.join("\n- ")
            )
        }),
    ];

    let rag_digest = format!(
        "swind domain={} pack={} customer={} case={} ai_mode={} objective={} evaluated={} feasible={} pending={} top={}",
        profile.domain,
        bundle.pack_id,
        bundle.customer_id,
        bundle.case_id,
        profile.ai_mode,
        bundle.objective.name,
        bundle.evaluated,
        bundle.feasible,
        bundle.pending_scope.join("|"),
        bundle
            .alternatives
            .first()
            .map(|a| a.decision.as_str())
            .unwrap_or("-")
    );

    AiContext {
        schema: AI_SCHEMA,
        messages,
        tools,
        rag_digest,
        guardrails,
        preferred_response_schema: json!({
            "type": "object",
            "properties": {
                "answer": { "type": "string" },
                "cited_candidate_ids": { "type": "array", "items": { "type": "string" } },
                "pending_reminders": { "type": "array", "items": { "type": "string" } },
                "software_next_steps": { "type": "array", "items": { "type": "string" } },
                "verify_pending_ok": { "type": "boolean" },
                "confidence": { "type": "string", "enum": ["high", "medium", "low"] }
            },
            "required": ["answer", "pending_reminders", "verify_pending_ok"]
        }),
    }
}

/// Write channel files under `dir` (created if needed). Returns artifact list.
///
/// Channels are filtered by the pack's [`OutputProfile`] (algebraic / AI / integrations always on).
pub fn write_delivery_dir(pkg: &DeliveryPackage, dir: &std::path::Path) -> Result<Vec<ArtifactRef>, String> {
    write_delivery_dir_filtered(pkg, dir, None)
}

/// Like [`write_delivery_dir`], but optionally restrict to an explicit channel allow-list
/// (e.g. `drawings,ai,integrations`). Profile defaults still apply when `only` is `None`.
pub fn write_delivery_dir_filtered(
    pkg: &DeliveryPackage,
    dir: &std::path::Path,
    only: Option<&HashSet<String>>,
) -> Result<Vec<ArtifactRef>, String> {
    use std::fs;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    let mut arts = Vec::new();
    let profile = &pkg.channels.profile;
    let allow = |name: &str| -> bool {
        if let Some(set) = only {
            if set.is_empty() {
                return true;
            }
            // aliases
            let hit = set.contains(name)
                || (name == "scene_3d" && (set.contains("gltf") || set.contains("obj")))
                || (name == "drawings" && (set.contains("svg") || set.contains("dxf")))
                || (name == "ai" && set.contains("ai_context"))
                || set.contains("all");
            return hit;
        }
        channel_enabled(profile, name)
    };

    let delivery_path = dir.join("delivery.json");
    fs::write(
        &delivery_path,
        serde_json::to_string_pretty(pkg).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    arts.push(ArtifactRef {
        kind: "delivery".into(),
        path: "delivery.json".into(),
        media_type: "application/json".into(),
    });

    fs::write(
        dir.join("profile.json"),
        serde_json::to_string_pretty(profile).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    arts.push(ArtifactRef {
        kind: "profile".into(),
        path: "profile.json".into(),
        media_type: "application/json".into(),
    });

    if allow("markdown") {
        fs::write(dir.join("industry.md"), &pkg.channels.industry.markdown).map_err(|e| e.to_string())?;
        arts.push(ArtifactRef {
            kind: "markdown".into(),
            path: "industry.md".into(),
            media_type: "text/markdown".into(),
        });
    }

    if allow("excel") {
        let excel_dir = dir.join("excel");
        fs::create_dir_all(&excel_dir).map_err(|e| e.to_string())?;
        for (name, csv) in &pkg.channels.excel.sheets {
            let file = format!("{}.csv", name);
            let mut body = String::from("\u{FEFF}");
            body.push_str(csv);
            fs::write(excel_dir.join(&file), body).map_err(|e| e.to_string())?;
            arts.push(ArtifactRef {
                kind: "excel_csv".into(),
                path: format!("excel/{}", file),
                media_type: "text/csv".into(),
            });
        }
        fs::write(
            excel_dir.join("workbook.json"),
            serde_json::to_string_pretty(&pkg.channels.excel).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        arts.push(ArtifactRef {
            kind: "excel_manifest".into(),
            path: "excel/workbook.json".into(),
            media_type: "application/json".into(),
        });
    }

    if allow("scene_3d") {
        fs::write(
            dir.join("scene_3d.json"),
            serde_json::to_string_pretty(&pkg.channels.scene_3d).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        arts.push(ArtifactRef {
            kind: "scene_3d".into(),
            path: "scene_3d.json".into(),
            media_type: "application/json".into(),
        });
    }

    if allow("drawings") {
        let draw_dir = dir.join("drawings");
        fs::create_dir_all(&draw_dir).map_err(|e| e.to_string())?;
        // Per-rank drawings (rank1 = plan.*; higher ranks under drawings/rankN/)
        for v in &pkg.channels.scene_3d.variants {
            let svg_body = nodes_to_svg_simple(
                &pkg.channels.algebraic.title,
                &pkg.channels.algebraic.pack_id,
                &v.candidate_id,
                &v.nodes,
                &pkg.channels.algebraic.pending_scope,
            );
            let dxf_body = nodes_to_dxf(&v.candidate_id, &v.nodes);
            if v.rank <= 1 {
                fs::write(draw_dir.join("plan.svg"), &svg_body).map_err(|e| e.to_string())?;
                fs::write(draw_dir.join("plan.dxf"), &dxf_body).map_err(|e| e.to_string())?;
                arts.push(ArtifactRef {
                    kind: "drawing_svg".into(),
                    path: "drawings/plan.svg".into(),
                    media_type: "image/svg+xml".into(),
                });
                arts.push(ArtifactRef {
                    kind: "drawing_dxf".into(),
                    path: "drawings/plan.dxf".into(),
                    media_type: "application/dxf".into(),
                });
            } else {
                let rank_dir = draw_dir.join(format!("rank{}", v.rank));
                fs::create_dir_all(&rank_dir).map_err(|e| e.to_string())?;
                fs::write(rank_dir.join("plan.svg"), &svg_body).map_err(|e| e.to_string())?;
                fs::write(rank_dir.join("plan.dxf"), &dxf_body).map_err(|e| e.to_string())?;
                arts.push(ArtifactRef {
                    kind: "drawing_svg".into(),
                    path: format!("drawings/rank{}/plan.svg", v.rank),
                    media_type: "image/svg+xml".into(),
                });
                arts.push(ArtifactRef {
                    kind: "drawing_dxf".into(),
                    path: format!("drawings/rank{}/plan.dxf", v.rank),
                    media_type: "application/dxf".into(),
                });
            }
        }
        if pkg.channels.scene_3d.variants.is_empty() {
            fs::write(draw_dir.join("plan.svg"), &pkg.channels.drawings.svg_plan)
                .map_err(|e| e.to_string())?;
            fs::write(draw_dir.join("plan.dxf"), &pkg.channels.drawings.dxf_plan)
                .map_err(|e| e.to_string())?;
            arts.push(ArtifactRef {
                kind: "drawing_svg".into(),
                path: "drawings/plan.svg".into(),
                media_type: "image/svg+xml".into(),
            });
            arts.push(ArtifactRef {
                kind: "drawing_dxf".into(),
                path: "drawings/plan.dxf".into(),
                media_type: "application/dxf".into(),
            });
        }
        // DXF handoff sidecar + layers
        let layers: Vec<String> = pkg
            .channels
            .scene_3d
            .variants
            .first()
            .map(|v| {
                v.nodes
                    .iter()
                    .map(|n| {
                        n.meta
                            .get("cad_layer")
                            .cloned()
                            .unwrap_or_else(|| n.kind.clone())
                    })
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .collect()
            })
            .unwrap_or_default();
        let dxf_meta = dxf_handoff_json(
            &pkg.channels.algebraic,
            &layers,
            &["drawings/plan.dxf"],
        );
        fs::write(draw_dir.join("dxf_handoff.json"), dxf_meta).map_err(|e| e.to_string())?;
        arts.push(ArtifactRef {
            kind: "dxf_handoff".into(),
            path: "drawings/dxf_handoff.json".into(),
            media_type: "application/json".into(),
        });
        fs::write(
            draw_dir.join("drawings.json"),
            serde_json::to_string_pretty(&pkg.channels.drawings).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        arts.push(ArtifactRef {
            kind: "drawing_manifest".into(),
            path: "drawings/drawings.json".into(),
            media_type: "application/json".into(),
        });
    }

    let want_mesh = allow("obj") || allow("gltf") || allow("scene_3d");
    if want_mesh {
        for v in &pkg.channels.scene_3d.variants {
            let stem = format!("scene_rank{}", v.rank);
            let obj = scene_variant_to_obj(v);
            fs::write(dir.join(format!("{}.obj", stem)), obj).map_err(|e| e.to_string())?;
            arts.push(ArtifactRef {
                kind: "obj".into(),
                path: format!("{}.obj", stem),
                media_type: "model/obj".into(),
            });
            let gltf = scene_variant_to_gltf(v);
            fs::write(
                dir.join(format!("{}.gltf", stem)),
                serde_json::to_string_pretty(&gltf).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            arts.push(ArtifactRef {
                kind: "gltf".into(),
                path: format!("{}.gltf", stem),
                media_type: "model/gltf+json".into(),
            });
        }
    }

    if allow("integrations") || allow("contract") {
        let integ_dir = dir.join("integrations");
        fs::create_dir_all(&integ_dir).map_err(|e| e.to_string())?;
        if allow("integrations") {
            for a in &pkg.channels.integrations.artifacts {
                let path = dir.join(&a.path);
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                fs::write(&path, &a.body).map_err(|e| e.to_string())?;
                arts.push(ArtifactRef {
                    kind: format!("integration_{}", a.format),
                    path: a.path.clone(),
                    media_type: a.media_type.clone(),
                });
            }
            fs::write(
                integ_dir.join("integrations.json"),
                serde_json::to_string_pretty(&pkg.channels.integrations).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            arts.push(ArtifactRef {
                kind: "integrations_manifest".into(),
                path: "integrations/integrations.json".into(),
                media_type: "application/json".into(),
            });
            fs::write(
                integ_dir.join("host_tools.json"),
                serde_json::to_string_pretty(&host_tool_dispatch_spec()).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            arts.push(ArtifactRef {
                kind: "host_tools".into(),
                path: "integrations/host_tools.json".into(),
                media_type: "application/json".into(),
            });
        }
        // Contract + JSON schemas
        let schema_dir = integ_dir.join("schemas");
        fs::create_dir_all(&schema_dir).map_err(|e| e.to_string())?;
        fs::write(
            integ_dir.join("contract.json"),
            serde_json::to_string_pretty(&pkg.channels.contract).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        arts.push(ArtifactRef {
            kind: "contract".into(),
            path: "integrations/contract.json".into(),
            media_type: "application/json".into(),
        });
        for (name, schema) in &pkg.channels.contract.json_schemas {
            let file = format!("{}.json", name);
            fs::write(
                schema_dir.join(&file),
                serde_json::to_string_pretty(schema).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            arts.push(ArtifactRef {
                kind: "json_schema".into(),
                path: format!("integrations/schemas/{}", file),
                media_type: "application/schema+json".into(),
            });
        }
    }

    if allow("ai") {
        fs::write(
            dir.join("ai_context.json"),
            serde_json::to_string_pretty(&pkg.channels.ai).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        arts.push(ArtifactRef {
            kind: "ai_context".into(),
            path: "ai_context.json".into(),
            media_type: "application/json".into(),
        });
    }

    // Mandatory compliance companions (always written)
    fs::write(
        dir.join("PENDING.md"),
        pending_markdown(&pkg.channels.algebraic),
    )
    .map_err(|e| e.to_string())?;
    arts.push(ArtifactRef {
        kind: "pending_page".into(),
        path: "PENDING.md".into(),
        media_type: "text/markdown".into(),
    });
    fs::write(
        dir.join("DISCLAIMER.md"),
        disclaimer_markdown(&pkg.channels.algebraic),
    )
    .map_err(|e| e.to_string())?;
    arts.push(ArtifactRef {
        kind: "disclaimer".into(),
        path: "DISCLAIMER.md".into(),
        media_type: "text/markdown".into(),
    });
    fs::write(
        dir.join("PENDING_COVER.svg"),
        pending_cover_svg(&pkg.channels.algebraic),
    )
    .map_err(|e| e.to_string())?;
    arts.push(ArtifactRef {
        kind: "pending_cover".into(),
        path: "PENDING_COVER.svg".into(),
        media_type: "image/svg+xml".into(),
    });

    let scale = scale_for_counts(
        pkg.channels.algebraic.evaluated,
        pkg.channels.algebraic.feasible,
    );
    fs::write(
        dir.join("scale_policy.json"),
        serde_json::to_string_pretty(&scale_json(&scale)).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    arts.push(ArtifactRef {
        kind: "scale_policy".into(),
        path: "scale_policy.json".into(),
        media_type: "application/json".into(),
    });

    // Provenance: hash artifacts already on disk
    let mut hash_paths: Vec<(String, PathBuf)> = Vec::new();
    for a in &arts {
        let abs = dir.join(&a.path);
        if abs.is_file() {
            hash_paths.push((a.path.clone(), abs));
        }
    }
    // Also hash delivery.json / profile.json
    for name in ["delivery.json", "profile.json"] {
        let abs = dir.join(name);
        if abs.is_file() {
            hash_paths.push((name.into(), abs));
        }
    }
    let prov = build_provenance(&pkg.channels.algebraic, &pkg.run_key, &hash_paths);
    fs::write(
        dir.join("provenance.json"),
        serde_json::to_string_pretty(&provenance_to_json(&prov)).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    arts.push(ArtifactRef {
        kind: "provenance".into(),
        path: "provenance.json".into(),
        media_type: "application/json".into(),
    });

    let manifest = json!({
        "schema": DELIVERY_SCHEMA,
        "run_key": pkg.run_key,
        "pack_id": pkg.pack_id,
        "domain": profile.domain,
        "ai_mode": profile.ai_mode,
        "pending_scope": pkg.channels.algebraic.pending_scope,
        "software": profile.software.iter().map(|s| s.id).collect::<Vec<_>>(),
        "artifacts": arts,
        "mandatory": ["PENDING.md", "DISCLAIMER.md", "provenance.json"],
    });
    fs::write(
        dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(arts)
}

fn pending_cover_svg(bundle: &SolutionBundle) -> String {
    let pending = if bundle.pending_scope.is_empty() {
        "(none at pack level — site AHJ may still apply)".to_string()
    } else {
        bundle.pending_scope.join(", ")
    };
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="960" height="540" viewBox="0 0 960 540">
  <rect width="100%" height="100%" fill="#1a1a1a"/>
  <text x="48" y="80" fill="#f5f5f5" font-size="36" font-family="Segoe UI, Helvetica, Arial, sans-serif">S-wind PENDING COVER</text>
  <text x="48" y="130" fill="#ccc" font-size="18" font-family="Segoe UI, Helvetica, Arial, sans-serif">pack={pack} · {customer}/{case}</text>
  <text x="48" y="200" fill="#ff6b6b" font-size="22" font-family="Segoe UI, Helvetica, Arial, sans-serif">Not sealed / Not AHJ-approved / Not listing-cleared</text>
  <text x="48" y="260" fill="#eee" font-size="16" font-family="Segoe UI, Helvetica, Arial, sans-serif">PENDING scope:</text>
  <foreignObject x="48" y="280" width="860" height="160">
    <div xmlns="http://www.w3.org/1999/xhtml" style="color:#fff;font:16px Segoe UI,Helvetica,sans-serif;white-space:pre-wrap">{pending}</div>
  </foreignObject>
  <text x="48" y="500" fill="#888" font-size="14" font-family="Segoe UI, Helvetica, Arial, sans-serif">See PENDING.md · DISCLAIMER.md · provenance.json · excel/pending_cover.csv</text>
</svg>
"##,
        pack = xml_esc(&bundle.pack_id),
        customer = xml_esc(&bundle.customer_id),
        case = xml_esc(&bundle.case_id),
        pending = xml_esc(&pending),
    )
}

fn scene_variant_to_obj(v: &SceneVariant) -> String {
    let mut out = format!("# swind scene {} rank {}\n# decision {}\n", v.candidate_id, v.rank, v.decision);
    let mut vid = 1usize;
    for n in &v.nodes {
        let [sx, sy, sz] = n.size_m;
        let [ox, oy, oz] = n.origin_m;
        out.push_str(&format!("o {}\n", n.id));
        let corners = [
            [ox, oy, oz],
            [ox + sx, oy, oz],
            [ox + sx, oy + sy, oz],
            [ox, oy + sy, oz],
            [ox, oy, oz + sz],
            [ox + sx, oy, oz + sz],
            [ox + sx, oy + sy, oz + sz],
            [ox, oy + sy, oz + sz],
        ];
        for c in &corners {
            out.push_str(&format!("v {} {} {}\n", c[0], c[1], c[2]));
        }
        let base = vid;
        // 1-based OBJ faces
        let faces = [
            [0, 1, 2, 3],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 3, 7, 4],
            [1, 2, 6, 5],
        ];
        for f in &faces {
            out.push_str(&format!(
                "f {} {} {} {}\n",
                base + f[0],
                base + f[1],
                base + f[2],
                base + f[3]
            ));
        }
        vid += 8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::product::schema::*;
    use std::collections::BTreeMap;

    fn sample_bundle() -> SolutionBundle {
        SolutionBundle {
            customer_id: "cust-x".into(),
            case_id: "case-1".into(),
            pack_id: "steam_electrification".into(),
            title: "demo".into(),
            labels: BTreeMap::new(),
            standards_priority: vec!["ASME_BPVC".into()],
            objective: Objective {
                name: "cost".into(),
                sense: "minimize".into(),
                unit: "CAD/a".into(),
            },
            evaluated: 10,
            feasible: 2,
            alternatives: vec![
                Alternative {
                    candidate_id: "cust-x/case-1/alt-1".into(),
                    rank: 1,
                    decision: "e-boiler 2 MW | no HP".into(),
                    objective_value: "100/1".into(),
                    objective_value_f: Some(100.0),
                    gap: Some("0".into()),
                    gap_f: Some(0.0),
                    detail: "best".into(),
                    standards_applied: vec!["ASME_BPVC".into()],
                    pending_scope: vec!["CSA_B51_ONTARIO".into()],
                    labels: BTreeMap::new(),
                },
                Alternative {
                    candidate_id: "cust-x/case-1/alt-2".into(),
                    rank: 2,
                    decision: "HTHP 500 kW".into(),
                    objective_value: "110/1".into(),
                    objective_value_f: Some(110.0),
                    gap: Some("1/10".into()),
                    gap_f: Some(0.1),
                    detail: "alt".into(),
                    standards_applied: vec![],
                    pending_scope: vec![],
                    labels: BTreeMap::new(),
                },
            ],
            rejections: vec![Rejection {
                reason: "COP".into(),
                count: 8,
            }],
            baselines: vec![],
            pending_scope: vec!["CSA_B51_ONTARIO".into()],
            library_paths: vec![],
            pipeline_manifest: None,
            notes: vec![],
        }
    }

    #[test]
    fn delivery_has_all_channels() {
        let pkg = deliver_bundle(&sample_bundle());
        assert_eq!(pkg.schema, DELIVERY_SCHEMA);
        assert_eq!(pkg.channels.profile.domain, "industry");
        assert!(pkg.channels.excel.sheets.contains_key("alternatives"));
        assert!(!pkg.channels.scene_3d.variants.is_empty());
        assert!(!pkg.channels.ai.messages.is_empty());
        assert!(pkg.channels.ai.guardrails.iter().any(|g| g.contains("PENDING")));
        assert!(pkg.channels.ai.tools.iter().any(|t| t["function"]["name"] == "list_software_targets"));
        assert!(pkg.channels.ai.tools.iter().any(|t| t["function"]["name"] == "verify_pending"));
        assert!(!pkg.channels.integrations.artifacts.is_empty());
        assert!(!pkg.channels.contract.records.is_empty());
        assert!(pkg
            .channels
            .integrations
            .artifacts
            .iter()
            .any(|a| a.path.contains("ai_host.json")));
        let obj = scene_variant_to_obj(&pkg.channels.scene_3d.variants[0]);
        assert!(obj.contains("v "));
        assert!(obj.contains("f "));
        assert!(pkg.channels.drawings.svg_plan.contains("<svg"));
        assert!(pkg.channels.drawings.dxf_plan.contains("SECTION"));
        assert!(pkg.channels.drawings.dxf_plan.contains("EQUIPMENT") || pkg.channels.drawings.dxf_plan.contains("equipment"));
        let gltf = scene_variant_to_gltf(&pkg.channels.scene_3d.variants[0]);
        assert_eq!(gltf["asset"]["version"], "2.0");
        assert!(gltf["meshes"].as_array().unwrap().len() >= 1);
        // decision→geometry: 2 MW e-boiler should be longer than default 2m
        let boiler = pkg.channels.scene_3d.variants[0]
            .nodes
            .iter()
            .find(|n| n.id.contains("boiler") || n.kind == "equipment")
            .expect("boiler node");
        assert!(boiler.size_m[0] >= 4.0);
    }

    #[test]
    fn golden_channel_subset_and_ranks() {
        let mut b = sample_bundle();
        b.pack_id = "parallel_speedup".into();
        b.alternatives[0].decision = "n=8".into();
        b.alternatives[1].decision = "n=16".into();
        let pkg = deliver_bundle(&b);
        assert_eq!(pkg.channels.scene_3d.variants.len(), 2);
        let dir = std::env::temp_dir().join(format!("swind_golden_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut only = HashSet::new();
        only.insert("drawings".into());
        only.insert("ai".into());
        only.insert("integrations".into());
        let arts = write_delivery_dir_filtered(&pkg, &dir, Some(&only)).expect("write");
        assert!(arts.iter().any(|a| a.path == "drawings/plan.svg"));
        assert!(arts.iter().any(|a| a.path == "drawings/rank2/plan.svg"));
        assert!(arts.iter().any(|a| a.path == "ai_context.json"));
        assert!(arts.iter().any(|a| a.path == "integrations/contract.json"));
        assert!(arts.iter().any(|a| a.path == "PENDING.md"));
        assert!(arts.iter().any(|a| a.path == "DISCLAIMER.md"));
        assert!(arts.iter().any(|a| a.path == "provenance.json"));
        assert!(!arts.iter().any(|a| a.path.starts_with("excel/")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cs_profile_emits_topology() {
        let mut b = sample_bundle();
        b.pack_id = "parallel_speedup".into();
        b.alternatives[0].decision = "n=32".into();
        let pkg = deliver_bundle(&b);
        assert_eq!(pkg.channels.profile.domain, "cs");
        assert_eq!(pkg.channels.profile.ai_mode, "sre_advisor");
        assert!(pkg
            .channels
            .integrations
            .artifacts
            .iter()
            .any(|a| a.path.ends_with("service_topology.json")));
    }
}
