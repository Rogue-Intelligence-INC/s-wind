//! Connector **contracts**: minimal shared fields + JSON Schema stubs for host validators.

use super::schema::SolutionBundle;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const CONTRACT_SCHEMA: &str = "swind.connector_contract.v1";

/// Minimal fields every industry-software / AI handoff should preserve.
#[derive(Debug, Clone, Serialize)]
pub struct MinimalRecord {
    pub candidate_id: String,
    pub rank: usize,
    pub decision: String,
    pub objective_value: String,
    pub pending_scope: Vec<String>,
    pub pack_id: String,
    pub case_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContractPack {
    pub schema: &'static str,
    pub pack_id: String,
    pub required_fields: Vec<&'static str>,
    pub records: Vec<MinimalRecord>,
    pub json_schemas: BTreeMap<&'static str, Value>,
    pub notes: Vec<String>,
}

pub fn contract_from_bundle(bundle: &SolutionBundle) -> ContractPack {
    let records = bundle
        .alternatives
        .iter()
        .map(|a| MinimalRecord {
            candidate_id: a.candidate_id.clone(),
            rank: a.rank,
            decision: a.decision.clone(),
            objective_value: a.objective_value.clone(),
            pending_scope: if a.pending_scope.is_empty() {
                bundle.pending_scope.clone()
            } else {
                a.pending_scope.clone()
            },
            pack_id: bundle.pack_id.clone(),
            case_id: bundle.case_id.clone(),
        })
        .collect();

    let mut json_schemas = BTreeMap::new();
    json_schemas.insert("minimal_record", schema_minimal_record());
    json_schemas.insert("geojson_feature", schema_geojson());
    json_schemas.insert("ai_host", schema_ai_host());
    json_schemas.insert("dxf_notes", schema_dxf_notes());

    ContractPack {
        schema: CONTRACT_SCHEMA,
        pack_id: bundle.pack_id.clone(),
        required_fields: vec![
            "candidate_id",
            "decision",
            "objective_value",
            "pending_scope",
            "pack_id",
        ],
        records,
        json_schemas,
        notes: vec![
            "Hosts MUST refuse to treat missing pending_scope as empty compliance.".into(),
            "objective_value is exact rational text (n/d); do not round-trip via float.".into(),
        ],
    }
}

fn schema_minimal_record() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "swind.minimal_record.v1",
        "type": "object",
        "required": ["candidate_id", "decision", "objective_value", "pending_scope", "pack_id"],
        "properties": {
            "candidate_id": { "type": "string", "minLength": 1 },
            "rank": { "type": "integer", "minimum": 1 },
            "decision": { "type": "string" },
            "objective_value": { "type": "string", "description": "Exact rational n/d" },
            "pending_scope": { "type": "array", "items": { "type": "string" } },
            "pack_id": { "type": "string" },
            "case_id": { "type": "string" }
        },
        "additionalProperties": true
    })
}

fn schema_geojson() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "swind.survey_geojson.v1",
        "type": "object",
        "required": ["type", "features"],
        "properties": {
            "type": { "const": "FeatureCollection" },
            "features": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["type", "properties", "geometry"],
                    "properties": {
                        "type": { "const": "Feature" },
                        "properties": {
                            "type": "object",
                            "required": ["candidate_id", "pack_id", "pending_scope"],
                            "properties": {
                                "candidate_id": { "type": "string" },
                                "pack_id": { "type": "string" },
                                "decision": { "type": "string" },
                                "pending_scope": { "type": "array", "items": { "type": "string" } }
                            }
                        },
                        "geometry": { "type": "object" }
                    }
                }
            }
        }
    })
}

fn schema_ai_host() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "swind.ai_host.v1",
        "type": "object",
        "required": ["schema", "system", "tools", "guardrails"],
        "properties": {
            "schema": { "const": "swind.ai_host.v1" },
            "system": { "type": "string" },
            "tools": { "type": "array" },
            "guardrails": { "type": "array", "items": { "type": "string" } },
            "verify_pending": {
                "type": "object",
                "description": "Host must run verify_pending before accepting model answers"
            }
        }
    })
}

fn schema_dxf_notes() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "swind.dxf_handoff.v1",
        "type": "object",
        "required": ["format", "units", "layers", "pending_scope"],
        "properties": {
            "format": { "const": "DXF_R12" },
            "units": { "const": "m" },
            "layers": {
                "type": "array",
                "items": { "type": "string" },
                "description": "CAD layers mapped from scene node kinds / cad_layer meta"
            },
            "pending_scope": { "type": "array", "items": { "type": "string" } },
            "files": { "type": "array", "items": { "type": "string" } }
        }
    })
}

/// DXF handoff sidecar (JSON) describing layers + contract fields.
pub fn dxf_handoff_json(bundle: &SolutionBundle, layers: &[String], files: &[&str]) -> String {
    serde_json::to_string_pretty(&json!({
        "schema": "swind.dxf_handoff.v1",
        "format": "DXF_R12",
        "units": "m",
        "pack_id": bundle.pack_id,
        "case_id": bundle.case_id,
        "layers": layers,
        "pending_scope": bundle.pending_scope,
        "required_fields": ["candidate_id", "decision", "objective_value", "pending_scope", "pack_id"],
        "files": files,
        "note": "Import DXF as schematic plan; map LAYER names to plant families in CAD."
    }))
    .unwrap_or_else(|_| "{}".into())
}
