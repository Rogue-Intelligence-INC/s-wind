//! Decision → geometry: kind catalog + pack layouts derived from decision tokens.
//!
//! Sizes are **planning envelopes** (metres), not fabrication solids.

use super::schema::Alternative;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Axis-aligned planning solid in metres.
#[derive(Debug, Clone, Serialize)]
pub struct SceneNode {
    pub id: String,
    pub kind: String,
    pub label: String,
    /// Axis-aligned box in metres: [sx, sy, sz]
    pub size_m: [f64; 3],
    /// Origin corner [x, y, z]
    pub origin_m: [f64; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_rgba: Option<[f64; 4]>,
    #[serde(default)]
    pub meta: BTreeMap<String, String>,
}

/// Default AABB [sx, sy, sz] metres and RGBA for a scene `kind`.
pub struct KindSpec {
    pub size_m: [f64; 3],
    pub color_rgba: [f64; 4],
    pub cad_layer: &'static str,
    pub bim_proxy: &'static str,
}

fn footprints_json() -> &'static Value {
    static FP: OnceLock<Value> = OnceLock::new();
    FP.get_or_init(|| {
        let paths = [
            "knowledge_base/export/footprints.json",
            "export/footprints.json",
        ];
        for p in paths {
            if let Ok(t) = std::fs::read_to_string(p) {
                if let Ok(v) = serde_json::from_str(&t) {
                    return v;
                }
            }
        }
        json!({"kinds": {}})
    })
}

/// Size from generic footprints table; optional power scaling via `scale_with` / `sx_per_mw`.
pub fn footprint_size(kind: &str, power_mw: Option<f64>) -> Option<[f64; 3]> {
    let kinds = footprints_json().get("kinds")?.as_object()?;
    let entry = kinds.get(kind).or_else(|| {
        // aliases
        match kind {
            "boiler" | "equipment" => kinds.get("equipment").or_else(|| kinds.get("e_boiler")),
            "hthp" => kinds.get("heat_pump"),
            "pipe_rack" => kinds.get("piping"),
            "survey_grid" => kinds.get("survey"),
            "inverter" => kinds.get("pcs"),
            "node" => kinds.get("replica"),
            "machine" => kinds.get("cut_bed"),
            "space" => kinds.get("cold_room"),
            _ => None,
        }
    })?;
    let arr = entry.get("size_m")?.as_array()?;
    if arr.len() < 3 {
        return None;
    }
    let mut size = [
        arr[0].as_f64()?,
        arr[1].as_f64()?,
        arr[2].as_f64()?,
    ];
    if entry.get("scale_with").and_then(|v| v.as_str()) == Some("power_mw") {
        if let Some(mw) = power_mw {
            let base = entry.get("sx_base").and_then(|v| v.as_f64()).unwrap_or(size[0]);
            let per = entry.get("sx_per_mw").and_then(|v| v.as_f64()).unwrap_or(0.0);
            size[0] = (base + per * mw).clamp(size[0] * 0.5, size[0] * 8.0);
        }
    }
    Some(size)
}

pub fn kind_spec(kind: &str) -> KindSpec {
    let layer_from_fp = footprints_json()
        .pointer(&format!("/kinds/{}/cad_layer", kind))
        .and_then(|v| v.as_str());
    let size_from_fp = footprint_size(kind, None);
    let (size_m, color_rgba, cad_layer, bim_proxy) = match kind {
        "equipment" | "boiler" | "e_boiler" => (
            size_from_fp.unwrap_or([4.0, 2.2, 2.4]),
            [0.2, 0.45, 0.75, 1.0],
            layer_from_fp.unwrap_or("EQUIPMENT"),
            "IfcBuildingElementProxy",
        ),
        "heat_pump" | "hthp" => (
            size_from_fp.unwrap_or([3.2, 2.0, 2.2]),
            [0.15, 0.55, 0.65, 1.0],
            layer_from_fp.unwrap_or("EQUIPMENT"),
            "IfcBuildingElementProxy",
        ),
        "piping" | "pipe_rack" => (
            size_from_fp.unwrap_or([8.0, 0.6, 3.0]),
            [0.55, 0.55, 0.55, 1.0],
            layer_from_fp.unwrap_or("PIPING"),
            "IfcPipeSegment",
        ),
        "clearance" => (
            size_from_fp.unwrap_or([10.0, 6.0, 5.0]),
            [0.8, 0.8, 0.2, 0.15],
            layer_from_fp.unwrap_or("CLEARANCE"),
            "IfcSpace",
        ),
        "ess_cabinet" => (
            size_from_fp.unwrap_or([1.6, 1.2, 2.3]),
            [0.15, 0.6, 0.35, 1.0],
            layer_from_fp.unwrap_or("ESS"),
            "IfcBuildingElementProxy",
        ),
        "inverter" | "pcs" => (
            size_from_fp.unwrap_or([3.0, 2.0, 2.2]),
            [0.3, 0.3, 0.3, 1.0],
            layer_from_fp.unwrap_or("ELECTRICAL"),
            "IfcBuildingElementProxy",
        ),
        "pv_array" => (
            size_from_fp.unwrap_or([20.0, 10.0, 0.4]),
            [0.1, 0.2, 0.45, 0.85],
            layer_from_fp.unwrap_or("PV"),
            "IfcBuildingElementProxy",
        ),
        "survey" | "survey_grid" => (
            size_from_fp.unwrap_or([20.0, 20.0, 0.05]),
            [0.9, 0.7, 0.2, 0.4],
            layer_from_fp.unwrap_or("SURVEY"),
            "IfcGeographicElement",
        ),
        "utility_line" => (
            size_from_fp.unwrap_or([18.0, 0.4, 0.3]),
            [0.85, 0.25, 0.15, 0.9],
            layer_from_fp.unwrap_or("UTILITIES"),
            "IfcDistributionFlowElement",
        ),
        "rack" => (
            size_from_fp.unwrap_or([0.6, 1.0, 2.0]),
            [0.2, 0.25, 0.35, 1.0],
            layer_from_fp.unwrap_or("IT"),
            "IfcFurniture",
        ),
        "server" => (
            size_from_fp.unwrap_or([0.45, 0.7, 0.09]),
            [0.1, 0.55, 0.35, 1.0],
            layer_from_fp.unwrap_or("IT"),
            "IfcFurniture",
        ),
        "node" | "replica" => (
            size_from_fp.unwrap_or([0.8, 0.8, 1.6]),
            [0.25, 0.45, 0.7, 1.0],
            layer_from_fp.unwrap_or("IT"),
            "IfcBuildingElementProxy",
        ),
        "machine" | "cut_bed" => (
            size_from_fp.unwrap_or([6.0, 2.0, 1.0]),
            [0.4, 0.4, 0.45, 1.0],
            layer_from_fp.unwrap_or("MACHINERY"),
            "IfcMachine",
        ),
        "space" | "cold_room" => (
            size_from_fp.unwrap_or([12.0, 8.0, 6.0]),
            [0.6, 0.75, 0.95, 0.35],
            layer_from_fp.unwrap_or("SPACE"),
            "IfcSpace",
        ),
        "tes" => (
            size_from_fp.unwrap_or([4.0, 4.0, 5.0]),
            [0.2, 0.4, 0.8, 1.0],
            layer_from_fp.unwrap_or("TES"),
            "IfcTank",
        ),
        "annotation" => (
            size_from_fp.unwrap_or([5.0, 4.0, 0.05]),
            [0.85, 0.85, 0.7, 0.25],
            layer_from_fp.unwrap_or("ANNOTATION"),
            "IfcAnnotation",
        ),
        _ => (
            size_from_fp.unwrap_or([3.0, 2.0, 2.0]),
            [0.35, 0.5, 0.7, 1.0],
            layer_from_fp.unwrap_or("GENERAL"),
            "IfcBuildingElementProxy",
        ),
    };
    // Leak cad_layer string for 'static — use intern via Box::leak only for known statics;
    // KindSpec expects &'static str; map dynamic layers to known set or leak once.
    let cad_layer: &'static str = match cad_layer {
        "EQUIPMENT" => "EQUIPMENT",
        "PIPING" => "PIPING",
        "CLEARANCE" => "CLEARANCE",
        "ESS" => "ESS",
        "ELECTRICAL" => "ELECTRICAL",
        "PV" => "PV",
        "SURVEY" => "SURVEY",
        "UTILITIES" => "UTILITIES",
        "IT" => "IT",
        "MACHINERY" => "MACHINERY",
        "SPACE" => "SPACE",
        "TES" => "TES",
        "ANNOTATION" => "ANNOTATION",
        other => Box::leak(other.to_string().into_boxed_str()),
    };
    KindSpec {
        size_m,
        color_rgba,
        cad_layer,
        bim_proxy,
    }
}

/// Parsed quantitative hints from a decision string.
#[derive(Debug, Clone, Default)]
pub struct DecisionHints {
    pub power_mw: Option<f64>,
    pub n: Option<f64>,
    pub cabinets: Option<i32>,
    pub has_heat_pump: bool,
    pub has_e_boiler: bool,
    pub pipe_dn_mm: Option<f64>,
    pub tokens: Vec<String>,
}

pub fn parse_decision(decision: &str) -> DecisionHints {
    let lower = decision.to_ascii_lowercase();
    let mw = extract_number_before(decision, &["MW", "mw"]);
    let kw = extract_number_before(decision, &["kW", "kw"]);
    let power_mw = mw.or_else(|| kw.map(|k| k / 1000.0));
    let n = extract_key_number(decision, "n=")
        .or_else(|| extract_key_number(decision, "N="))
        .or_else(|| extract_key_number(&lower, "cores="));
    let cabinets = extract_key_number(&lower, "cabinets")
        .or_else(|| extract_number_before(&lower, &[" cabinets", " cabinet"]))
        .map(|c| c as i32);
    let pipe_dn_mm = extract_key_number(&lower, "dn")
        .or_else(|| extract_number_before(decision, &["DN", "dn"]));
    let tokens: Vec<String> = decision
        .split(|c: char| c == '|' || c == ',' || c == ';')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let has_heat_pump = tokens.iter().any(|t| {
        let t = t.to_ascii_lowercase();
        if t.starts_with("no ") || t.contains("no steam") || t.contains("without") {
            return false;
        }
        t.contains("hthp")
            || t.contains("heat pump")
            || t.contains(" steam hp")
            || t.starts_with("hp ")
            || t == "hp"
            || (t.contains("hp") && !t.contains("e-boiler") && !t.contains("no "))
    });
    let has_e_boiler = tokens.iter().any(|t| {
        let t = t.to_ascii_lowercase();
        t.contains("boiler") || t.contains("e-boiler") || t.contains("eboiler") || t.contains("electrode")
    });
    DecisionHints {
        power_mw,
        n,
        cabinets,
        has_heat_pump,
        has_e_boiler,
        pipe_dn_mm,
        tokens,
    }
}

/// Build scene nodes for one alternative under a pack.
pub fn layout_nodes(pack_id: &str, alt: &Alternative) -> Vec<SceneNode> {
    let hints = parse_decision(&alt.decision);
    let power_mw = hints.power_mw.unwrap_or(1.0);
    let mut nodes = match pack_id {
        "steam_electrification" => layout_steam(&hints, power_mw),
        "pump_piping_lcc" | "pipeline_cleaning" => layout_piping(&hints, power_mw, pack_id),
        "pv_bess_sizing" => layout_pv_bess(&hints, power_mw),
        "battery_pack_config" => layout_battery(&hints, power_mw),
        "cold_storage_tes" => layout_cold(),
        "utility_detection" => layout_utility(&hints),
        "factory_cutting" => layout_cutting(),
        "parallel_speedup" | "roofline_capacity" | "thread_pool_sizing" => layout_parallel(&hints),
        "quorum_replication" | "shard_replica_layout" => layout_quorum(&hints),
        "materials_traceability" => layout_traceability(),
        "adaptive_loading" | "city_resource" => layout_ops_yard(pack_id),
        _ => layout_generic(&alt.decision, power_mw),
    };

    for n in &mut nodes {
        let spec = kind_spec(&n.kind);
        n.meta.insert("candidate_id".into(), alt.candidate_id.clone());
        n.meta.insert("rank".into(), alt.rank.to_string());
        n.meta.insert("pack_id".into(), pack_id.to_string());
        n.meta.insert("cad_layer".into(), spec.cad_layer.into());
        n.meta.insert("bim_proxy".into(), spec.bim_proxy.into());
        n.meta.insert("decision".into(), alt.decision.clone());
    }
    nodes
}

fn layout_steam(hints: &DecisionHints, power_mw: f64) -> Vec<SceneNode> {
    let mut nodes = Vec::new();
    let boiler_sz = footprint_size("e_boiler", Some(power_mw)).unwrap_or([
        (2.0 + power_mw * 1.5).clamp(2.0, 14.0),
        2.2,
        2.4,
    ]);
    let boiler_l = boiler_sz[0];
    if hints.has_e_boiler || !hints.has_heat_pump {
        nodes.push(node_scaled(
            "e_boiler",
            "e_boiler",
            &format!("e-boiler ~{:.2} MW", power_mw),
            "equipment",
            boiler_sz,
            [0.0, 0.0, 0.0],
        ));
    }
    if hints.has_heat_pump {
        let hp_sz = footprint_size("heat_pump", Some(power_mw)).unwrap_or([
            (2.0 + power_mw * 0.8).clamp(2.0, 8.0),
            2.0,
            2.2,
        ]);
        let x = if hints.has_e_boiler || !hints.has_heat_pump {
            boiler_l + 2.0
        } else {
            0.0
        };
        nodes.push(node_scaled(
            "hthp",
            "hthp",
            &format!("heat pump ~{:.2} MW", power_mw),
            "heat_pump",
            hp_sz,
            [x, 0.0, 0.0],
        ));
    }
    let span = nodes
        .iter()
        .map(|n| n.origin_m[0] + n.size_m[0])
        .fold(boiler_l, f64::max);
    nodes.push(node_scaled(
        "pipe_rack",
        "pipe_rack",
        "pipe rack",
        "piping",
        [span + 2.0, 0.6, 3.0],
        [0.0, 2.5, 0.0],
    ));
    nodes.push(node_scaled(
        "clearance",
        "clearance",
        "maintenance envelope",
        "clearance",
        [span + 4.0, 6.0, 5.0],
        [-1.0, -1.0, -0.5],
    ));
    nodes
}

fn layout_piping(hints: &DecisionHints, power_mw: f64, pack_id: &str) -> Vec<SceneNode> {
    let dn = hints.pipe_dn_mm.unwrap_or(150.0);
    let od_m = (dn / 1000.0).clamp(0.05, 1.2);
    let len = (8.0 + power_mw * 2.0).clamp(6.0, 40.0);
    let mut nodes = vec![
        node_scaled(
            "pipe_run",
            "pipe_run",
            &format!("{} DN{:.0}", pack_id, dn),
            "piping",
            [len, od_m.max(0.4), od_m.max(0.4)],
            [0.0, 0.0, 0.5],
        ),
        node_scaled(
            "pump_skid",
            "pump_skid",
            "pump / launcher skid",
            "equipment",
            [2.5, 1.8, 1.8],
            [-3.0, 0.0, 0.0],
        ),
    ];
    nodes.push(node_scaled(
        "clearance",
        "clearance",
        "access envelope",
        "clearance",
        [len + 6.0, 4.0, 3.5],
        [-4.0, -1.0, 0.0],
    ));
    nodes
}

fn layout_pv_bess(hints: &DecisionHints, power_mw: f64) -> Vec<SceneNode> {
    let cabinets = hints
        .cabinets
        .unwrap_or_else(|| (power_mw * 4.0).ceil().clamp(1.0, 24.0) as i32);
    let mut nodes = Vec::new();
    let array_w = (10.0 + power_mw * 8.0).clamp(10.0, 80.0);
    nodes.push(node_scaled(
        "pv_array",
        "pv_array",
        &format!("PV field ~{:.1} MW", power_mw),
        "pv_array",
        [array_w, array_w * 0.45, 0.4],
        [0.0, 0.0, 0.0],
    ));
    for i in 0..cabinets {
        let x = (i % 6) as f64 * 1.8;
        let y = -4.0 - (i / 6) as f64 * 1.4;
        nodes.push(node_scaled(
            &format!("ess_cab_{}", i + 1),
            "ess_cabinet",
            "BESS cabinet",
            "ess_cabinet",
            kind_spec("ess_cabinet").size_m,
            [x, y, 0.0],
        ));
    }
    nodes.push(node_scaled(
        "pcs",
        "pcs",
        "PCS / inverter skid",
        "pcs",
        kind_spec("pcs").size_m,
        [0.0, -3.0, 0.0],
    ));
    nodes
}

fn layout_battery(hints: &DecisionHints, power_mw: f64) -> Vec<SceneNode> {
    let cabinets = hints
        .cabinets
        .unwrap_or_else(|| (power_mw * 4.0).ceil().clamp(1.0, 24.0) as i32);
    let mut nodes = Vec::new();
    for i in 0..cabinets {
        let x = (i % 6) as f64 * 1.8;
        let y = (i / 6) as f64 * 1.4;
        nodes.push(node_scaled(
            &format!("ess_cab_{}", i + 1),
            "ess_cabinet",
            "pack cabinet",
            "ess_cabinet",
            kind_spec("ess_cabinet").size_m,
            [x, y, 0.0],
        ));
    }
    nodes.push(node_scaled(
        "pcs",
        "pcs",
        "PCS skid",
        "pcs",
        kind_spec("pcs").size_m,
        [0.0, -3.0, 0.0],
    ));
    nodes
}

fn layout_cold() -> Vec<SceneNode> {
    vec![
        node_scaled(
            "cold_room",
            "cold_room",
            "cold room",
            "cold_room",
            kind_spec("cold_room").size_m,
            [0.0, 0.0, 0.0],
        ),
        node_scaled(
            "tes_tank",
            "tes",
            "TES tank",
            "tes",
            kind_spec("tes").size_m,
            [14.0, 0.0, 0.0],
        ),
    ]
}

fn layout_utility(hints: &DecisionHints) -> Vec<SceneNode> {
    let grid = hints.n.map(|n| (10.0 + n).clamp(10.0, 50.0)).unwrap_or(20.0);
    vec![
        node_scaled(
            "survey_grid",
            "survey_grid",
            "GPR survey envelope",
            "survey",
            [grid, grid, 0.05],
            [0.0, 0.0, 0.0],
        ),
        node_scaled(
            "utility_a",
            "utility_line",
            "suspected utility A",
            "utility_line",
            [grid * 0.9, 0.4, 0.3],
            [grid * 0.05, grid * 0.35, -0.5],
        ),
        node_scaled(
            "utility_b",
            "utility_line",
            "suspected utility B",
            "utility_line",
            [grid * 0.7, 0.35, 0.25],
            [grid * 0.15, grid * 0.6, -0.8],
        ),
        node_scaled(
            "mark_out",
            "annotation",
            "mark-out corridor",
            "annotation",
            [grid * 0.3, grid, 0.05],
            [grid * 0.35, 0.0, 0.02],
        ),
    ]
}

fn layout_cutting() -> Vec<SceneNode> {
    vec![
        node_scaled(
            "cut_bed",
            "cut_bed",
            "cutting bed",
            "cut_bed",
            kind_spec("cut_bed").size_m,
            [0.0, 0.0, 0.0],
        ),
        node_scaled(
            "stock",
            "annotation",
            "stock staging",
            "annotation",
            [3.0, 1.5, 0.8],
            [-3.5, 0.0, 0.0],
        ),
    ]
}

fn layout_parallel(hints: &DecisionHints) -> Vec<SceneNode> {
    let cores = hints.n.unwrap_or(8.0).clamp(1.0, 64.0) as i32;
    let racks = ((cores + 15) / 16).clamp(1, 4);
    let mut nodes = Vec::new();
    for r in 0..racks {
        nodes.push(node_scaled(
            &format!("rack_{}", r + 1),
            "rack",
            "compute rack",
            "rack",
            kind_spec("rack").size_m,
            [r as f64 * 0.9, 0.0, 0.0],
        ));
    }
    let per_rack = (cores + racks - 1) / racks;
    for i in 0..cores.min(64) {
        let rack = i / per_rack;
        let slot = i % per_rack;
        nodes.push(node_scaled(
            &format!("node_{}", i + 1),
            "server",
            "worker",
            "server",
            kind_spec("server").size_m,
            [
                rack as f64 * 0.9 + 0.08,
                0.15,
                0.15 + slot as f64 * 0.11,
            ],
        ));
    }
    nodes
}

fn layout_quorum(hints: &DecisionHints) -> Vec<SceneNode> {
    let n = hints.n.unwrap_or(5.0).clamp(3.0, 9.0) as i32;
    (0..n)
        .map(|i| {
            node_scaled(
                &format!("replica_{}", i + 1),
                "replica",
                "replica node",
                "replica",
                kind_spec("replica").size_m,
                [i as f64 * 1.2, 0.0, 0.0],
            )
        })
        .collect()
}

fn layout_traceability() -> Vec<SceneNode> {
    vec![
        node_scaled(
            "scan_station",
            "equipment",
            "scan / keying station",
            "equipment",
            [1.2, 0.8, 1.2],
            [0.0, 0.0, 0.0],
        ),
        node_scaled(
            "aisle",
            "annotation",
            "pick aisle",
            "annotation",
            [12.0, 2.0, 0.05],
            [2.0, 0.0, 0.0],
        ),
    ]
}

fn layout_ops_yard(pack_id: &str) -> Vec<SceneNode> {
    vec![
        node_scaled(
            "yard",
            "annotation",
            pack_id,
            "annotation",
            [30.0, 20.0, 0.05],
            [0.0, 0.0, 0.0],
        ),
        node_scaled(
            "asset",
            "equipment",
            "primary asset",
            "equipment",
            [4.0, 2.5, 3.0],
            [5.0, 5.0, 0.0],
        ),
    ]
}

fn layout_generic(decision: &str, power_mw: f64) -> Vec<SceneNode> {
    vec![
        node_scaled(
            "asset_primary",
            "equipment",
            decision,
            "equipment",
            [3.0 + power_mw, 2.0, 2.0],
            [0.0, 0.0, 0.0],
        ),
        node_scaled(
            "annotation_zone",
            "annotation",
            "design envelope",
            "annotation",
            [5.0 + power_mw, 4.0, 0.05],
            [-0.5, -0.5, 0.0],
        ),
    ]
}

fn node_scaled(
    id: &str,
    _kind_id: &str,
    label: &str,
    kind: &str,
    size_m: [f64; 3],
    origin_m: [f64; 3],
) -> SceneNode {
    let spec = kind_spec(kind);
    SceneNode {
        id: id.into(),
        kind: kind.into(),
        label: label.into(),
        size_m,
        origin_m,
        color_rgba: Some(spec.color_rgba),
        meta: BTreeMap::new(),
    }
}

pub fn extract_number_before(text: &str, suffixes: &[&str]) -> Option<f64> {
    for suf in suffixes {
        if let Some(idx) = text.find(suf) {
            let before = text[..idx].trim_end();
            let num: String = before
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            if !num.is_empty() {
                if let Ok(v) = num.parse::<f64>() {
                    return Some(v);
                }
            }
        }
    }
    None
}

pub fn extract_key_number(text: &str, key: &str) -> Option<f64> {
    let idx = text.find(key)?;
    let rest = &text[idx + key.len()..];
    let rest = rest.trim_start_matches(|c: char| c == '=' || c == ':' || c.is_whitespace());
    let num: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if num.is_empty() {
        None
    } else {
        num.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::product::schema::Alternative;
    use std::collections::BTreeMap;

    #[test]
    fn steam_scales_with_mw() {
        let alt = Alternative {
            candidate_id: "c/a/1".into(),
            rank: 1,
            decision: "e-boiler 2 MW | no steam HP".into(),
            objective_value: "1".into(),
            objective_value_f: Some(1.0),
            gap: None,
            gap_f: None,
            detail: String::new(),
            standards_applied: vec![],
            pending_scope: vec![],
            labels: BTreeMap::new(),
        };
        let nodes = layout_nodes("steam_electrification", &alt);
        assert!(nodes.iter().any(|n| n.kind == "equipment" || n.kind == "e_boiler" || n.id.contains("boiler")));
        let boiler = nodes.iter().find(|n| n.id.contains("boiler")).unwrap();
        assert!(boiler.size_m[0] >= 4.0);
    }

    #[test]
    fn parallel_uses_n() {
        let alt = Alternative {
            candidate_id: "c/a/1".into(),
            rank: 1,
            decision: "n=32".into(),
            objective_value: "1".into(),
            objective_value_f: Some(1.0),
            gap: None,
            gap_f: None,
            detail: String::new(),
            standards_applied: vec![],
            pending_scope: vec![],
            labels: BTreeMap::new(),
        };
        let nodes = layout_nodes("parallel_speedup", &alt);
        let servers = nodes.iter().filter(|n| n.kind == "server").count();
        assert_eq!(servers, 32);
    }

}
