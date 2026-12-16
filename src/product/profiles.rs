//! Domain-aware **output profiles**: which channels matter and which industry / AI hosts to hand off to.
//!
//! Algebraic [`crate::product::SolutionBundle`] stays the source of truth. Profiles only select
//! presentation + connector targets (CAD/BIM, GIS, OR solvers, Excel/BI, SRE tooling, LLM hosts).

use serde::Serialize;

pub const PROFILE_SCHEMA: &str = "swind.output_profile.v1";

/// One downstream software / host that can ingest S-wind artifacts.
#[derive(Debug, Clone, Serialize)]
pub struct SoftwareTarget {
    pub id: &'static str,
    pub title: &'static str,
    /// How the tool typically consumes our files: `import` | `open` | `api` | `csv` | `yaml`.
    pub handshake: &'static str,
    /// Artifact paths relative to a delivery directory.
    pub artifacts: Vec<&'static str>,
    pub notes: &'static str,
}

/// Resolved profile for one pack / category run.
#[derive(Debug, Clone, Serialize)]
pub struct OutputProfile {
    pub schema: &'static str,
    /// High-level domain: `industry` | `cs` | `or` | `data` | `quality` | …
    pub domain: String,
    pub pack_id: String,
    /// Human label for UI / AI system prompt.
    pub title: String,
    /// Channels that should be materialised (subset of delivery channels).
    pub channels: Vec<&'static str>,
    /// Industry / scientific software hand-offs.
    pub software: Vec<SoftwareTarget>,
    /// AI host flavour: shapes system prompt + tools.
    pub ai_mode: &'static str,
    pub notes: Vec<String>,
}

/// Map pack id (and optional category hint) → output profile.
pub fn profile_for_pack(pack_id: &str) -> OutputProfile {
    let domain = domain_for_pack(pack_id);
    match domain.as_str() {
        "cs" => cs_profile(pack_id),
        "or" => or_profile(pack_id),
        "data" => data_profile(pack_id),
        "quality" => quality_profile(pack_id),
        "edu" => edu_profile(pack_id),
        "finance_ops" => finance_profile(pack_id),
        "reliability" => reliability_profile(pack_id),
        "logistics_net" => logistics_net_profile(pack_id),
        "design_doe" => doe_profile(pack_id),
        "climate_acct" => climate_profile(pack_id),
        "subjects" => subjects_profile(pack_id),
        "gis" => gis_profile(pack_id),
        "cutting" => cutting_profile(pack_id),
        "traceability" => traceability_profile(pack_id),
        _ => industry_cad_profile(pack_id),
    }
}

/// Infer domain bucket from pack id / known catalog names.
pub fn domain_for_pack(pack_id: &str) -> String {
    match pack_id {
        "utility_detection" => "gis".into(),
        "factory_cutting" => "cutting".into(),
        "materials_traceability" => "traceability".into(),
        "parallel_speedup"
        | "queueing_littles"
        | "quorum_replication"
        | "roofline_capacity"
        | "shard_replica_layout"
        | "thread_pool_sizing"
        | "cache_tier_steps"
        | "bitrate_link_budget" => "cs".into(),
        "transport_hitchcock"
        | "crew_shift_cover"
        | "lot_sizing"
        | "knapsack_01"
        | "assignment_balanced"
        | "city_resource" => "or".into(),
        "ab_split_ratio"
        | "partition_cardinality"
        | "retention_tiers"
        | "batch_window_etl"
        | "sample_size_proportion" => "data".into(),
        "defect_cost"
        | "sampling_aql"
        | "process_capability"
        | "xbar_limits" => "quality".into(),
        "cohort_sections" | "timetable_slots" | "credit_load" => "edu".into(),
        "debt_service" | "current_ratio" | "crf_annuity" => "finance_ops".into(),
        "mtbf_availability" | "parallel_redundant" | "series_reliability" => "reliability".into(),
        "crossdock_waves" | "service_frequency" | "hub_spoke_balance" | "adaptive_loading" => {
            "logistics_net".into()
        }
        "contrast_ortho" | "replicate_blocks" | "factorial_2k" => "design_doe".into(),
        "activity_rollups" | "fuel_co2" | "grid_factor" => "climate_acct".into(),
        id if id.starts_with("subject_") || id.contains("/subjects/") => "subjects".into(),
        _ => "industry".into(),
    }
}

fn base(
    pack_id: &str,
    domain: &str,
    title: &str,
    channels: Vec<&'static str>,
    software: Vec<SoftwareTarget>,
    ai_mode: &'static str,
    notes: Vec<String>,
) -> OutputProfile {
    OutputProfile {
        schema: PROFILE_SCHEMA,
        domain: domain.into(),
        pack_id: pack_id.into(),
        title: title.into(),
        channels,
        software,
        ai_mode,
        notes,
    }
}

fn industry_cad_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "industry",
        "Industry / plant — drawings + 3D + Excel",
        vec![
            "algebraic",
            "markdown",
            "excel",
            "drawings",
            "scene_3d",
            "gltf",
            "obj",
            "integrations",
            "ai",
        ],
        vec![
            SoftwareTarget {
                id: "autocad_librecad",
                title: "AutoCAD / LibreCAD / QCAD",
                handshake: "import",
                artifacts: vec!["drawings/plan.dxf"],
                notes: "DXF R12 plan envelope — map blocks to plant families.",
            },
            SoftwareTarget {
                id: "blender_freecad",
                title: "Blender / FreeCAD / MeshLab",
                handshake: "import",
                artifacts: vec!["scene_rank1.gltf", "scene_rank1.obj", "scene_3d.json"],
                notes: "AABB planning solids; not fabrication BIM.",
            },
            SoftwareTarget {
                id: "excel_sheets",
                title: "Excel / Google Sheets / LibreOffice",
                handshake: "csv",
                artifacts: vec!["excel/alternatives.csv", "excel/summary.csv", "excel/pending.csv"],
                notes: "UTF-8 BOM CSV.",
            },
            SoftwareTarget {
                id: "ifc_spatial",
                title: "BIM / IFC spatial (handoff JSON)",
                handshake: "import",
                artifacts: vec!["integrations/bim_envelope.json"],
                notes: "Spatial AABB nodes for Revit/IFC mappers — not IFC4 binary.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Messages + tools + guardrails; never upgrade PENDING.",
            },
        ],
        "plant_engineer",
        vec![
            "Primary: SVG/DXF plan + glTF/OBJ + Excel BOM-style sheets.".into(),
            "AHJ / listing / CRN remain PENDING until external evidence.".into(),
        ],
    )
}

fn gis_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "gis",
        "Utility / survey — GeoJSON + plan drawings",
        vec![
            "algebraic",
            "markdown",
            "excel",
            "drawings",
            "scene_3d",
            "integrations",
            "ai",
        ],
        vec![
            SoftwareTarget {
                id: "qgis_arcgis",
                title: "QGIS / ArcGIS",
                handshake: "import",
                artifacts: vec!["integrations/survey.geojson"],
                notes: "WGS84 placeholder polygon; replace with site CRS in host.",
            },
            SoftwareTarget {
                id: "autocad",
                title: "AutoCAD / Civil 3D",
                handshake: "import",
                artifacts: vec!["drawings/plan.dxf"],
                notes: "Plan view survey envelope.",
            },
            SoftwareTarget {
                id: "excel",
                title: "Excel",
                handshake: "csv",
                artifacts: vec!["excel/alternatives.csv"],
                notes: "Quality-level / method candidates.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "PAS128/ASCE38 language; do not invent QL.",
            },
        ],
        "utility_surveyor",
        vec!["GeoJSON is a planning footprint, not a surveyed as-built.".into()],
    )
}

fn cutting_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "cutting",
        "Factory cutting — cut list + nest DXF",
        vec!["algebraic", "markdown", "excel", "drawings", "integrations", "ai"],
        vec![
            SoftwareTarget {
                id: "cam_nesting",
                title: "Nesting / CAM (CSV + DXF)",
                handshake: "import",
                artifacts: vec!["integrations/cut_list.csv", "drawings/plan.dxf"],
                notes: "Integer mm assignment; host maps to toolpaths.",
            },
            SoftwareTarget {
                id: "excel",
                title: "Excel",
                handshake: "csv",
                artifacts: vec!["excel/alternatives.csv", "integrations/cut_list.csv"],
                notes: "Shop floor cut list.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Explain yield / scrap without inventing stock lengths.",
            },
        ],
        "manufacturing_planner",
        vec!["Cut list is algebraic assignment, not CNC G-code.".into()],
    )
}

fn traceability_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "traceability",
        "Materials traceability — WMS / ERP CSV",
        vec!["algebraic", "markdown", "excel", "integrations", "ai"],
        vec![
            SoftwareTarget {
                id: "wms_erp",
                title: "WMS / ERP (SAP-style CSV)",
                handshake: "csv",
                artifacts: vec!["integrations/wms_handoff.csv", "excel/alternatives.csv"],
                notes: "Keying / scan / visual retrieval candidates.",
            },
            SoftwareTarget {
                id: "excel",
                title: "Excel",
                handshake: "csv",
                artifacts: vec!["excel/alternatives.csv"],
                notes: "Labour-time vs error budget.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Warehouse ops language.",
            },
        ],
        "logistics_ops",
        vec!["No barcode symbology claim beyond decision tokens.".into()],
    )
}

fn cs_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "cs",
        "CS systems — topology JSON + SRE handoff",
        vec!["algebraic", "markdown", "excel", "scene_3d", "gltf", "integrations", "ai"],
        vec![
            SoftwareTarget {
                id: "k8s_topology",
                title: "Orchestration / topology JSON",
                handshake: "yaml",
                artifacts: vec!["integrations/service_topology.json"],
                notes: "Logical replica/worker counts — not a live cluster apply.",
            },
            SoftwareTarget {
                id: "prometheus",
                title: "Prometheus-style recording stub",
                handshake: "yaml",
                artifacts: vec!["integrations/sre_recording_rules.yaml"],
                notes: "Illustrative rules from decision; host must bind real metrics.",
            },
            SoftwareTarget {
                id: "blender",
                title: "Blender (rack visualisation)",
                handshake: "import",
                artifacts: vec!["scene_rank1.gltf", "scene_rank1.obj"],
                notes: "Optional physical rack AABB for capacity talks.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM / SRE copilot",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Amdahl/Little/quorum exact; vendor claims PENDING.",
            },
        ],
        "sre_advisor",
        vec!["CS outputs are discrete capacity decisions, not deploy manifests.".into()],
    )
}

fn or_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "or",
        "Operations research — MPS stub + Excel",
        vec!["algebraic", "markdown", "excel", "integrations", "ai"],
        vec![
            SoftwareTarget {
                id: "mps_solver",
                title: "CBC / Gurobi / HiGHS (MPS handoff)",
                handshake: "import",
                artifacts: vec!["integrations/model.mps"],
                notes: "Schematic binary ranking model — host replaces with full LP/MIP.",
            },
            SoftwareTarget {
                id: "excel",
                title: "Excel",
                handshake: "csv",
                artifacts: vec!["excel/alternatives.csv", "excel/rejections.csv"],
                notes: "Assignment / cover candidates.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Explain duals/gaps only from provided numbers.",
            },
        ],
        "or_analyst",
        vec!["MPS is a handoff scaffold, not the exhaustive EPR search itself.".into()],
    )
}

fn data_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "data",
        "Data / analytics — pipeline YAML + Excel",
        vec!["algebraic", "markdown", "excel", "integrations", "ai"],
        vec![
            SoftwareTarget {
                id: "airflow_dbt",
                title: "Airflow / dbt-style pipeline stub",
                handshake: "yaml",
                artifacts: vec!["integrations/pipeline_spec.yaml"],
                notes: "Window / split / retention decisions as DAG params.",
            },
            SoftwareTarget {
                id: "excel",
                title: "Excel",
                handshake: "csv",
                artifacts: vec!["excel/alternatives.csv"],
                notes: "Sample size / partition candidates.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Do not invent p-values not in bundle.",
            },
        ],
        "data_planner",
        vec!["Statistical claims beyond exact identities stay PENDING.".into()],
    )
}

fn quality_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "quality",
        "Quality / SPC — control CSV + chart SVG",
        vec!["algebraic", "markdown", "excel", "drawings", "integrations", "ai"],
        vec![
            SoftwareTarget {
                id: "minitab_excel",
                title: "Minitab-style / Excel SPC",
                handshake: "csv",
                artifacts: vec!["integrations/spc_points.csv", "excel/alternatives.csv"],
                notes: "Limits from identities; host supplies subgroup data.",
            },
            SoftwareTarget {
                id: "svg_chart",
                title: "SVG plan / chart",
                handshake: "open",
                artifacts: vec!["drawings/plan.svg"],
                notes: "Schematic control layout when scene nodes exist.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Capability indices only if present in bundle.",
            },
        ],
        "quality_engineer",
        vec!["SPC CSV is template + decision meta, not live plant data.".into()],
    )
}

fn edu_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "edu",
        "Education — timetable CSV",
        vec!["algebraic", "markdown", "excel", "integrations", "ai"],
        vec![
            SoftwareTarget {
                id: "sheets_sis",
                title: "Sheets / SIS CSV",
                handshake: "csv",
                artifacts: vec!["integrations/timetable.csv", "excel/alternatives.csv"],
                notes: "Section / credit / slot candidates.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Registrar language; no FERPA data in demo exports.",
            },
        ],
        "edu_planner",
        vec!["No student PII in algebraic exports.".into()],
    )
}

fn finance_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "finance_ops",
        "Finance ops — Excel + Power BI schema",
        vec!["algebraic", "markdown", "excel", "integrations", "ai"],
        vec![
            SoftwareTarget {
                id: "excel",
                title: "Excel",
                handshake: "csv",
                artifacts: vec!["excel/alternatives.csv", "excel/summary.csv"],
                notes: "CRF / ratio / DSCR markers.",
            },
            SoftwareTarget {
                id: "power_bi",
                title: "Power BI / Tableau (table schema JSON)",
                handshake: "api",
                artifacts: vec!["integrations/powerbi_tables.json"],
                notes: "Column types for BI import; values from alternatives.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Do not invent covenant thresholds.",
            },
        ],
        "finance_analyst",
        vec!["Exact rationals in objective_value; floats display-only.".into()],
    )
}

fn reliability_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "reliability",
        "Reliability — RBD JSON + Excel",
        vec!["algebraic", "markdown", "excel", "integrations", "ai"],
        vec![
            SoftwareTarget {
                id: "rbd_tool",
                title: "RBD / ReliaSoft-style JSON",
                handshake: "import",
                artifacts: vec!["integrations/rbd.json"],
                notes: "Series/parallel structure from decision tokens.",
            },
            SoftwareTarget {
                id: "excel",
                title: "Excel",
                handshake: "csv",
                artifacts: vec!["excel/alternatives.csv"],
                notes: "MTBF / availability candidates.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Certification / Weibull fits stay PENDING unless in library.",
            },
        ],
        "reliability_engineer",
        vec!["RBD export is structural, not a certified failure model.".into()],
    )
}

fn logistics_net_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "logistics_net",
        "Logistics network — lanes GeoJSON + Excel",
        vec!["algebraic", "markdown", "excel", "drawings", "integrations", "ai"],
        vec![
            SoftwareTarget {
                id: "qgis",
                title: "QGIS / mapping",
                handshake: "import",
                artifacts: vec!["integrations/lanes.geojson"],
                notes: "Hub-spoke placeholder geometry.",
            },
            SoftwareTarget {
                id: "excel",
                title: "Excel",
                handshake: "csv",
                artifacts: vec!["excel/alternatives.csv"],
                notes: "Frequency / wave / balance candidates.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Network planning language.",
            },
        ],
        "logistics_planner",
        vec!["Coordinates are schematic unless site CRS provided.".into()],
    )
}

fn doe_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "design_doe",
        "DOE — design matrix CSV",
        vec!["algebraic", "markdown", "excel", "integrations", "ai"],
        vec![
            SoftwareTarget {
                id: "jmp_minitab",
                title: "JMP / Minitab / Excel",
                handshake: "csv",
                artifacts: vec!["integrations/design_matrix.csv", "excel/alternatives.csv"],
                notes: "2^k / replicate / contrast markers.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Do not invent ANOVA tables.",
            },
        ],
        "doe_analyst",
        vec!["Matrix is combinatorial identity, not experimental results.".into()],
    )
}

fn climate_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "climate_acct",
        "Climate accounting — GHG inventory JSON",
        vec!["algebraic", "markdown", "excel", "integrations", "ai"],
        vec![
            SoftwareTarget {
                id: "ghg_protocol",
                title: "GHG inventory handoff",
                handshake: "import",
                artifacts: vec!["integrations/ghg_inventory.json", "excel/alternatives.csv"],
                notes: "Factor identities only; activity data from host.",
            },
            SoftwareTarget {
                id: "excel",
                title: "Excel",
                handshake: "csv",
                artifacts: vec!["excel/summary.csv", "excel/alternatives.csv"],
                notes: "Grid / fuel factor candidates.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM host",
                handshake: "api",
                artifacts: vec!["ai_context.json", "integrations/ai_host.json"],
                notes: "Do not invent Scope 3 without library coverage.",
            },
        ],
        "climate_accountant",
        vec!["Emission factors from library; site activity is external.".into()],
    )
}

fn subjects_profile(pack_id: &str) -> OutputProfile {
    base(
        pack_id,
        "subjects",
        "Science subjects — identities memo",
        vec!["algebraic", "markdown", "excel", "ai"],
        vec![
            SoftwareTarget {
                id: "markdown_docs",
                title: "Docs / notebook",
                handshake: "open",
                artifacts: vec!["industry.md", "excel/summary.csv"],
                notes: "Subject markers — not an optimiser pack.",
            },
            SoftwareTarget {
                id: "openai_compatible",
                title: "OpenAI-compatible LLM tutor",
                handshake: "api",
                artifacts: vec!["ai_context.json"],
                notes: "Teach identities; do not invent constants.",
            },
        ],
        "science_tutor",
        vec!["Subjects KB is markers / identities, not sealed designs.".into()],
    )
}

/// Catalog of all known domain ids for CLI `export list-profiles`.
pub fn all_domain_ids() -> Vec<&'static str> {
    vec![
        "industry",
        "gis",
        "cutting",
        "traceability",
        "cs",
        "or",
        "data",
        "quality",
        "edu",
        "finance_ops",
        "reliability",
        "logistics_net",
        "design_doe",
        "climate_acct",
        "subjects",
    ]
}
