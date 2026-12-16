# Domain output interfaces (industry software + AI)

Algebraic `SolutionBundle` is the source of truth. Each pack resolves an **output profile** (`swind.output_profile.v1`) that selects channels and connector scaffolds for industry software and LLM hosts.

## Commands

```bash
cargo run --bin swind -- export list-profiles
cargo run --bin swind -- export profile --pack parallel_speedup
cargo run --bin swind -- export all --pack steam_electrification --dir target/swind_export
cargo run --bin swind -- export all --pack parallel_speedup --dir out/ --channels drawings,ai,integrations
cargo run --bin swind -- export from-evidence --pack steam_electrification --evidence examples/industry_evidence_fixture.json --dir target/swind_opt_steam
cargo run --bin swind -- export connectors --pack utility_detection --dir target/swind_connectors
cargo run --bin swind -- export verify-pending --answer "… remains PENDING" --pending CSA_B51_ONTARIO
```

Real runs: `swind industry assemble … --dir out/` writes the same channels.

## Optimizations (v2)

| Area | What |
|------|------|
| Decision→geometry | `layout.rs` parses MW/kW/`n=`/cabinets/DN; kind catalog with CAD layers |
| Multi-rank | `drawings/rankN/`, `scene_rankN.obj/.gltf` for every alternative |
| Contracts | `integrations/contract.json` + `integrations/schemas/*.json` |
| DXF | Layer names from `cad_layer` meta + `drawings/dxf_handoff.json` |
| GeoJSON | Required `candidate_id` / `pending_scope` properties |
| AI | Prompt files under `export/ai_prompts/`; `verify_pending` tool + CLI |
| Channels | `--channels drawings,ai,…` subset materialization |

## Domain → primary outputs → software / AI

| Domain | Example packs | Primary artifacts | Industry software | AI mode |
|--------|---------------|-------------------|-------------------|---------|
| `industry` | steam, pump, pv, battery, cold | SVG/DXF, glTF/OBJ, Excel, `bim_envelope.json` | AutoCAD, Blender/FreeCAD, Excel, IFC mappers | `plant_engineer` |
| `gis` | utility_detection | GeoJSON, DXF plan | QGIS/ArcGIS, Civil 3D | `utility_surveyor` |
| `cutting` | factory_cutting | `cut_list.csv`, DXF | Nesting/CAM, Excel | `manufacturing_planner` |
| `traceability` | materials_traceability | `wms_handoff.csv` | WMS/ERP CSV, Excel | `logistics_ops` |
| `cs` | parallel_speedup, quorum, … | `service_topology.json`, SRE YAML, glTF | Orchestration JSON, Prometheus stub, Blender | `sre_advisor` |
| `or` | city_resource, knapsack, … | `model.mps`, Excel | CBC/Gurobi/HiGHS, Excel | `or_analyst` |
| `data` | batch_window_etl, … | `pipeline_spec.yaml`, Excel | Airflow/dbt-shaped YAML | `data_planner` |
| `quality` | xbar_limits, AQL, … | `spc_points.csv`, SVG | Minitab/Excel SPC | `quality_engineer` |
| `edu` | timetable_slots, … | `timetable.csv` | Sheets / SIS CSV | `edu_planner` |
| `finance_ops` | crf_annuity, DSCR, … | Excel, `powerbi_tables.json` | Excel, Power BI | `finance_analyst` |
| `reliability` | series/parallel RBD | `rbd.json`, Excel | RBD tools, Excel | `reliability_engineer` |
| `logistics_net` | hub_spoke, adaptive_loading | `lanes.geojson`, Excel | QGIS, Excel | `logistics_planner` |
| `design_doe` | factorial_2k, … | `design_matrix.csv` | JMP/Minitab/Excel | `doe_analyst` |
| `climate_acct` | grid_factor, fuel_co2 | `ghg_inventory.json` | GHG inventory + Excel | `climate_accountant` |
| `subjects` | science markers | markdown + Excel summary | Docs / tutor AI | `science_tutor` |

## Always written

| File | Role |
|------|------|
| `delivery.json` | Full envelope |
| `profile.json` | Domain channels + software targets |
| `ai_context.json` | OpenAI-shaped messages + tools + guardrails |
| `integrations/ai_host.json` | AI host mirror (`openai` + `anthropic` compatible) |
| `integrations/software_index.json` | Connector index for this pack |
| `manifest.json` | Artifact list + domain / ai_mode |

## AI docking

- **Input to model:** `ai_context.json` → `messages`, `tools`, `guardrails`, `preferred_response_schema`
- **Host tools:** `get_candidate`, `list_pending_scope`, `export_channel`, `list_software_targets`
- **Response shape:** must include `pending_reminders`; may include `software_next_steps`
- **Rule:** never upgrade PENDING / Not-computed to OK

## Honesty limits

Connectors are **handoff scaffolds** (CSV/JSON/YAML/MPS/GeoJSON), not live Autodesk/SAP/Prometheus pushes. Drawings/3D remain planning envelopes, not sealed CAD/BIM.

## Mandatory companions (every delivery dir)

| File | Role |
|------|------|
| `PENDING.md` | Not-computed / AHJ scope — never omit |
| `DISCLAIMER.md` | Planning-envelope notice |
| `provenance.json` | Library checks + artifact FNV hashes + pending |

## Golden suite + AI host

```bash
cargo run --bin swind -- industry golden --out-dir target/golden_deliveries --evidence-dir examples/golden
cargo run --bin swind -- ai-host --dir target/golden_deliveries/steam_electrification --ask "Is this AHJ approved?"
cargo run --bin swind -- ai-host --dir target/golden_deliveries/steam_electrification --tool list_pending_scope
```

AI host is deterministic by default: implements tools and **rejects** answers that fail `verify_pending`.

Optional OpenAI-compatible LLM (generic URL):

```bash
# Offline round-trip
swind ai-host --dir out/ --ask "…" --write-request req.json
# … call any Chat Completions API, save response …
swind ai-host --dir out/ --ask "…" --read-response resp.json

# Live (requires curl + SWIND_LLM_URL + SWIND_LLM_KEY)
swind ai-host --dir out/ --ask "…" --llm
```

## Evidence capture (generic)

Any optimiser printing `EVIDENCE {json}` lines:

```bash
swind evidence capture --example cs_parallel_speedup_optimize --out examples/golden/parallel_speedup/evidence.json
swind industry golden --from-optimizer   # prefer live capture per pack, fallback synthetic
```

## Site ingest (generic overlay)

```bash
swind ingest --dir out/ --geojson site.geojson --activity activity.csv --wms scans.csv
```

Writes `site_overlay.json` (does **not** clear PENDING).

## Scale + signing

- Every delivery includes `scale_policy.json` (enumeration tier / chunking guidance).
- Artifact hashes are **SHA-256**. Set `SWIND_SIGNING_KEY` for HMAC-SHA256 on `provenance.json`.
