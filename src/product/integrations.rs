//! Industry-software + AI **connector payloads** derived from a [`SolutionBundle`] + [`OutputProfile`].
//!
//! These are handoff scaffolds (CSV / JSON / YAML / MPS / GeoJSON), not live pushes into Autodesk /
//! SAP / Prometheus / etc. Hosts map fields into their native schemas.

use super::ai_verify::{host_tool_dispatch_spec, prompt_template};
use super::profiles::OutputProfile;
use super::schema::SolutionBundle;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const INTEGRATIONS_SCHEMA: &str = "swind.integrations.v1";

/// One file-ready connector artifact.
#[derive(Debug, Clone, Serialize)]
pub struct ConnectorArtifact {
    pub id: String,
    pub format: String,
    pub path: String,
    pub media_type: String,
    pub body: String,
}

/// Full integrations channel for a delivery package.
#[derive(Debug, Clone, Serialize)]
pub struct IntegrationSet {
    pub schema: &'static str,
    pub domain: String,
    pub pack_id: String,
    pub artifacts: Vec<ConnectorArtifact>,
    pub software_ids: Vec<String>,
    pub notes: Vec<String>,
}

/// Build connector files for the pack's output profile.
pub fn integrations_from_bundle(bundle: &SolutionBundle, profile: &OutputProfile) -> IntegrationSet {
    let mut artifacts = Vec::new();
    // Always: AI host mirror + software index
    artifacts.push(ai_host(bundle, profile));
    artifacts.push(software_index(profile));

    match profile.domain.as_str() {
        "industry" => {
            artifacts.push(bim_envelope(bundle));
        }
        "gis" => {
            artifacts.push(survey_geojson(bundle));
            artifacts.push(bim_envelope(bundle));
        }
        "cutting" => {
            artifacts.push(cut_list_csv(bundle));
        }
        "traceability" => {
            artifacts.push(wms_handoff_csv(bundle));
        }
        "cs" => {
            artifacts.push(service_topology(bundle));
            artifacts.push(sre_recording_rules(bundle));
        }
        "or" => {
            artifacts.push(mps_stub(bundle));
        }
        "data" => {
            artifacts.push(pipeline_spec_yaml(bundle));
        }
        "quality" => {
            artifacts.push(spc_points_csv(bundle));
        }
        "edu" => {
            artifacts.push(timetable_csv(bundle));
        }
        "finance_ops" => {
            artifacts.push(powerbi_tables(bundle));
        }
        "reliability" => {
            artifacts.push(rbd_json(bundle));
        }
        "logistics_net" => {
            artifacts.push(lanes_geojson(bundle));
        }
        "design_doe" => {
            artifacts.push(design_matrix_csv(bundle));
        }
        "climate_acct" => {
            artifacts.push(ghg_inventory(bundle));
        }
        _ => {}
    }

    IntegrationSet {
        schema: INTEGRATIONS_SCHEMA,
        domain: profile.domain.clone(),
        pack_id: bundle.pack_id.clone(),
        software_ids: profile.software.iter().map(|s| s.id.to_string()).collect(),
        notes: vec![
            "Connectors are handoff scaffolds — hosts perform native import / API apply.".into(),
            "Algebraic SolutionBundle remains authoritative; connectors may omit PENDING proofs.".into(),
        ],
        artifacts,
    }
}

fn art(id: &str, format: &str, path: &str, media: &str, body: String) -> ConnectorArtifact {
    ConnectorArtifact {
        id: id.into(),
        format: format.into(),
        path: path.into(),
        media_type: media.into(),
        body,
    }
}

fn software_index(profile: &OutputProfile) -> ConnectorArtifact {
    let body = serde_json::to_string_pretty(&json!({
        "schema": INTEGRATIONS_SCHEMA,
        "domain": profile.domain,
        "pack_id": profile.pack_id,
        "ai_mode": profile.ai_mode,
        "channels": profile.channels,
        "software": profile.software,
        "notes": profile.notes,
    }))
    .unwrap_or_else(|_| "{}".into());
    art(
        "software_index",
        "json",
        "integrations/software_index.json",
        "application/json",
        body,
    )
}

fn ai_host(bundle: &SolutionBundle, profile: &OutputProfile) -> ConnectorArtifact {
    let system = prompt_template(profile.ai_mode).trim().to_string();
    let tools = json!([
        {
            "type": "function",
            "function": {
                "name": "get_candidate",
                "description": "Fetch one alternative by candidate_id",
                "parameters": {
                    "type": "object",
                    "properties": { "candidate_id": { "type": "string" } },
                    "required": ["candidate_id"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "list_pending_scope",
                "description": "List PENDING / Not-computed scope ids",
                "parameters": { "type": "object", "properties": {} }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "export_channel",
                "description": "Materialize a delivery channel for host download",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "channel": {
                            "type": "string",
                            "enum": [
                                "excel", "scene_3d", "drawings", "markdown", "json",
                                "gltf", "svg", "dxf", "integrations", "geojson", "mps", "openapi"
                            ]
                        }
                    },
                    "required": ["channel"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "list_software_targets",
                "description": "List industry software connectors for this pack profile",
                "parameters": { "type": "object", "properties": {} }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "verify_pending",
                "description": "Validate draft answer does not upgrade PENDING to OK",
                "parameters": {
                    "type": "object",
                    "properties": { "answer": { "type": "string" } },
                    "required": ["answer"]
                }
            }
        }
    ]);
    let body = serde_json::to_string_pretty(&json!({
        "schema": "swind.ai_host.v1",
        "compatible": ["openai.chat.completions", "anthropic.messages"],
        "ai_mode": profile.ai_mode,
        "domain": profile.domain,
        "pack_id": bundle.pack_id,
        "system": system,
        "guardrails": [
            "Never upgrade PENDING / Not-computed to OK or compliant.",
            "Treat objective_value rationals as exact; floats are display-only.",
            "Do not invent standard clause numbers absent from context.",
            "Cite candidate_id when discussing a design.",
            "Host must reject answers when verify_pending.ok == false."
        ],
        "tools": tools,
        "host_tool_dispatch": host_tool_dispatch_spec(),
        "pending_scope": bundle.pending_scope,
        "preferred_response_schema": {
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
        },
        "rag_digest": format!(
            "swind domain={} pack={} case={} feasible={} pending={}",
            profile.domain,
            bundle.pack_id,
            bundle.case_id,
            bundle.feasible,
            bundle.pending_scope.join("|")
        )
    }))
    .unwrap_or_else(|_| "{}".into());
    art(
        "ai_host",
        "json",
        "integrations/ai_host.json",
        "application/json",
        body,
    )
}

fn bim_envelope(bundle: &SolutionBundle) -> ConnectorArtifact {
    let alt = bundle.alternatives.first();
    let spaces = alt
        .map(|a| {
            json!([{
                "id": "space_primary",
                "name": a.decision,
                "candidate_id": a.candidate_id,
                "bbox_m": { "dx": 12.0, "dy": 8.0, "dz": 4.0 },
                "elements": [{
                    "kind": "IfcBuildingElementProxy",
                    "name": a.decision,
                    "origin_m": [0.0, 0.0, 0.0],
                    "size_m": [3.5, 2.2, 2.4]
                }]
            }])
        })
        .unwrap_or_else(|| json!([]));
    let body = serde_json::to_string_pretty(&json!({
        "schema": "swind.bim_envelope.v1",
        "note": "Spatial AABB handoff for IFC/Revit mappers — not IFC4 STEP.",
        "pack_id": bundle.pack_id,
        "project": {
            "customer_id": bundle.customer_id,
            "case_id": bundle.case_id,
            "units": "m"
        },
        "spaces": spaces,
        "pending_scope": bundle.pending_scope
    }))
    .unwrap_or_else(|_| "{}".into());
    art(
        "bim_envelope",
        "json",
        "integrations/bim_envelope.json",
        "application/json",
        body,
    )
}

fn survey_geojson(bundle: &SolutionBundle) -> ConnectorArtifact {
    let props = json!({
        "pack_id": bundle.pack_id,
        "case_id": bundle.case_id,
        "decision": bundle.alternatives.first().map(|a| a.decision.clone()),
        "candidate_id": bundle.alternatives.first().map(|a| a.candidate_id.clone()).unwrap_or_default(),
        "objective_value": bundle.alternatives.first().map(|a| a.objective_value.clone()),
        "pending_scope": bundle.pending_scope,
        "note": "Placeholder WGS84 footprint — replace with site survey CRS."
    });
    let body = serde_json::to_string_pretty(&json!({
        "type": "FeatureCollection",
        "features": [{
            "type": "Feature",
            "properties": props,
            "geometry": {
                "type": "Polygon",
                "coordinates": [[
                    [0.0, 0.0], [0.001, 0.0], [0.001, 0.001], [0.0, 0.001], [0.0, 0.0]
                ]]
            }
        }]
    }))
    .unwrap_or_else(|_| "{}".into());
    art(
        "survey_geojson",
        "geojson",
        "integrations/survey.geojson",
        "application/geo+json",
        body,
    )
}

fn lanes_geojson(bundle: &SolutionBundle) -> ConnectorArtifact {
    let mut features = Vec::new();
    for (i, a) in bundle.alternatives.iter().take(5).enumerate() {
        let x0 = i as f64 * 0.002;
        features.push(json!({
            "type": "Feature",
            "properties": {
                "rank": a.rank,
                "candidate_id": a.candidate_id,
                "decision": a.decision
            },
            "geometry": {
                "type": "LineString",
                "coordinates": [[x0, 0.0], [x0 + 0.0015, 0.001]]
            }
        }));
    }
    let body = serde_json::to_string_pretty(&json!({
        "type": "FeatureCollection",
        "features": features
    }))
    .unwrap_or_else(|_| "{}".into());
    art(
        "lanes_geojson",
        "geojson",
        "integrations/lanes.geojson",
        "application/geo+json",
        body,
    )
}

fn cut_list_csv(bundle: &SolutionBundle) -> ConnectorArtifact {
    let mut csv = String::from("rank,candidate_id,decision,objective_value,length_mm_hint,qty_hint\n");
    for a in &bundle.alternatives {
        csv.push_str(&format!(
            "{},{},{},{},,\n",
            a.rank,
            esc(&a.candidate_id),
            esc(&a.decision),
            esc(&a.objective_value)
        ));
    }
    art(
        "cut_list",
        "csv",
        "integrations/cut_list.csv",
        "text/csv",
        csv,
    )
}

fn wms_handoff_csv(bundle: &SolutionBundle) -> ConnectorArtifact {
    let mut csv =
        String::from("rank,candidate_id,method,objective_value,gap,pending\n");
    for a in &bundle.alternatives {
        csv.push_str(&format!(
            "{},{},{},{},{},{}\n",
            a.rank,
            esc(&a.candidate_id),
            esc(&a.decision),
            esc(&a.objective_value),
            esc(a.gap.as_deref().unwrap_or("")),
            esc(&a.pending_scope.join(";"))
        ));
    }
    art(
        "wms_handoff",
        "csv",
        "integrations/wms_handoff.csv",
        "text/csv",
        csv,
    )
}

fn service_topology(bundle: &SolutionBundle) -> ConnectorArtifact {
    let nodes: Vec<Value> = bundle
        .alternatives
        .iter()
        .take(1)
        .flat_map(|a| {
            vec![json!({
                "id": "primary",
                "role": "decision",
                "decision": a.decision,
                "candidate_id": a.candidate_id,
                "objective_value": a.objective_value
            })]
        })
        .collect();
    let body = serde_json::to_string_pretty(&json!({
        "schema": "swind.service_topology.v1",
        "pack_id": bundle.pack_id,
        "kind": "logical",
        "nodes": nodes,
        "edges": [],
        "pending_scope": bundle.pending_scope,
        "note": "Logical topology from discrete decision — not a kubectl apply manifest."
    }))
    .unwrap_or_else(|_| "{}".into());
    art(
        "service_topology",
        "json",
        "integrations/service_topology.json",
        "application/json",
        body,
    )
}

fn sre_recording_rules(bundle: &SolutionBundle) -> ConnectorArtifact {
    let decision = bundle
        .alternatives
        .first()
        .map(|a| a.decision.as_str())
        .unwrap_or("n=1");
    let body = format!(
        "# swind SRE recording-rules stub (Prometheus YAML shape)\n\
         # pack={} decision={}\n\
         # Host must bind real metric names; do not treat as production config.\n\
         groups:\n\
         - name: swind_{}\n\
           rules:\n\
           - record: swind:decision_info\n\
             expr: vector(1)\n\
             labels:\n\
               pack: \"{}\"\n\
               decision: \"{}\"\n\
               case: \"{}\"\n",
        bundle.pack_id,
        decision,
        sanitize_id(&bundle.pack_id),
        bundle.pack_id,
        decision.replace('"', ""),
        bundle.case_id
    );
    art(
        "sre_recording_rules",
        "yaml",
        "integrations/sre_recording_rules.yaml",
        "text/yaml",
        body,
    )
}

fn mps_stub(bundle: &SolutionBundle) -> ConnectorArtifact {
    let mut body = String::from("* swind MPS handoff (schematic)\nNAME          SWIND\nROWS\n N  COST\nCOLUMNS\n");
    for a in bundle.alternatives.iter().take(16) {
        let col = format!("X{}", a.rank);
        let c = a.objective_value_f.unwrap_or(a.rank as f64);
        body.push_str(&format!("    {:<8}  COST      {}\n", col, c));
    }
    body.push_str("RHS\nBOUNDS\n");
    for a in bundle.alternatives.iter().take(16) {
        body.push_str(&format!(" BV BND       X{}\n", a.rank));
    }
    body.push_str("ENDATA\n");
    art("model_mps", "mps", "integrations/model.mps", "text/plain", body)
}

fn pipeline_spec_yaml(bundle: &SolutionBundle) -> ConnectorArtifact {
    let decision = bundle
        .alternatives
        .first()
        .map(|a| a.decision.clone())
        .unwrap_or_default();
    let body = format!(
        "# swind data pipeline stub (Airflow/dbt-shaped)\n\
         schema: swind.pipeline_spec.v1\n\
         pack_id: \"{}\"\n\
         case_id: \"{}\"\n\
         decision: \"{}\"\n\
         pending_scope: [{}]\n\
         params:\n\
           objective: \"{}\"\n\
           note: \"Bind warehouse tables in host; this is not an executable DAG.\"\n",
        bundle.pack_id,
        bundle.case_id,
        decision.replace('"', "\\\""),
        bundle
            .pending_scope
            .iter()
            .map(|s| format!("\"{}\"", s))
            .collect::<Vec<_>>()
            .join(", "),
        bundle.objective.name
    );
    art(
        "pipeline_spec",
        "yaml",
        "integrations/pipeline_spec.yaml",
        "text/yaml",
        body,
    )
}

fn spc_points_csv(bundle: &SolutionBundle) -> ConnectorArtifact {
    let mut csv = String::from("rank,candidate_id,decision,objective_value,ucl_hint,lcl_hint,cl_hint\n");
    for a in &bundle.alternatives {
        csv.push_str(&format!(
            "{},{},{},{},,,\n",
            a.rank,
            esc(&a.candidate_id),
            esc(&a.decision),
            esc(&a.objective_value)
        ));
    }
    art(
        "spc_points",
        "csv",
        "integrations/spc_points.csv",
        "text/csv",
        csv,
    )
}

fn timetable_csv(bundle: &SolutionBundle) -> ConnectorArtifact {
    let mut csv = String::from("rank,candidate_id,slot_or_section,objective_value,detail\n");
    for a in &bundle.alternatives {
        csv.push_str(&format!(
            "{},{},{},{},{}\n",
            a.rank,
            esc(&a.candidate_id),
            esc(&a.decision),
            esc(&a.objective_value),
            esc(&a.detail)
        ));
    }
    art(
        "timetable",
        "csv",
        "integrations/timetable.csv",
        "text/csv",
        csv,
    )
}

fn powerbi_tables(bundle: &SolutionBundle) -> ConnectorArtifact {
    let rows: Vec<Value> = bundle
        .alternatives
        .iter()
        .map(|a| {
            json!({
                "rank": a.rank,
                "candidate_id": a.candidate_id,
                "decision": a.decision,
                "objective_value": a.objective_value,
                "objective_value_f": a.objective_value_f,
                "gap": a.gap,
            })
        })
        .collect();
    let body = serde_json::to_string_pretty(&json!({
        "schema": "swind.powerbi_tables.v1",
        "tables": [{
            "name": "Alternatives",
            "columns": [
                {"name": "rank", "type": "Int64"},
                {"name": "candidate_id", "type": "String"},
                {"name": "decision", "type": "String"},
                {"name": "objective_value", "type": "String"},
                {"name": "objective_value_f", "type": "Double"},
                {"name": "gap", "type": "String"}
            ],
            "rows": rows
        }],
        "pending_scope": bundle.pending_scope
    }))
    .unwrap_or_else(|_| "{}".into());
    art(
        "powerbi_tables",
        "json",
        "integrations/powerbi_tables.json",
        "application/json",
        body,
    )
}

fn rbd_json(bundle: &SolutionBundle) -> ConnectorArtifact {
    let blocks: Vec<Value> = bundle
        .alternatives
        .iter()
        .take(3)
        .map(|a| {
            json!({
                "id": a.candidate_id,
                "label": a.decision,
                "kind": "block",
                "objective_value": a.objective_value
            })
        })
        .collect();
    let body = serde_json::to_string_pretty(&json!({
        "schema": "swind.rbd.v1",
        "pack_id": bundle.pack_id,
        "structure": "series_or_parallel_from_decision",
        "blocks": blocks,
        "pending_scope": bundle.pending_scope,
        "note": "Structural RBD handoff — not a certified Weibull fit."
    }))
    .unwrap_or_else(|_| "{}".into());
    art(
        "rbd",
        "json",
        "integrations/rbd.json",
        "application/json",
        body,
    )
}

fn design_matrix_csv(bundle: &SolutionBundle) -> ConnectorArtifact {
    let mut csv = String::from("run,candidate_id,decision,objective_value\n");
    for a in &bundle.alternatives {
        csv.push_str(&format!(
            "{},{},{},{}\n",
            a.rank,
            esc(&a.candidate_id),
            esc(&a.decision),
            esc(&a.objective_value)
        ));
    }
    art(
        "design_matrix",
        "csv",
        "integrations/design_matrix.csv",
        "text/csv",
        csv,
    )
}

fn ghg_inventory(bundle: &SolutionBundle) -> ConnectorArtifact {
    let body = serde_json::to_string_pretty(&json!({
        "schema": "swind.ghg_inventory.v1",
        "pack_id": bundle.pack_id,
        "case_id": bundle.case_id,
        "factor_candidates": bundle.alternatives.iter().map(|a| json!({
            "candidate_id": a.candidate_id,
            "decision": a.decision,
            "objective_value": a.objective_value,
            "rank": a.rank
        })).collect::<Vec<_>>(),
        "pending_scope": bundle.pending_scope,
        "note": "Emission-factor identities from library; host supplies activity data (t, kWh, …)."
    }))
    .unwrap_or_else(|_| "{}".into());
    art(
        "ghg_inventory",
        "json",
        "integrations/ghg_inventory.json",
        "application/json",
        body,
    )
}

fn esc(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn sanitize_id(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// Whether a channel name is enabled on the profile (always allow algebraic + ai + profile).
pub fn channel_enabled(profile: &OutputProfile, channel: &str) -> bool {
    matches!(channel, "algebraic" | "ai" | "profile" | "integrations")
        || profile.channels.iter().any(|c| *c == channel)
}

/// Helper: collect path → body for writing.
pub fn artifacts_map(set: &IntegrationSet) -> BTreeMap<String, String> {
    set.artifacts
        .iter()
        .map(|a| (a.path.clone(), a.body.clone()))
        .collect()
}
