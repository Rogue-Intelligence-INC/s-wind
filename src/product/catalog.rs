//! Industry packs keyed by **which standards** they operationalise — not by customer name.
//!
//! Product rule: routing prefers standard ids / tags; customer labels are only case metadata.

use serde::{Deserialize, Serialize};

/// One shippable industry pack (library + exhaustive model + pipeline).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndustryPack {
    pub id: String,
    pub title: String,
    /// Primary standards this pack is built to respect (priority within the pack).
    pub standards: Vec<String>,
    /// Router tags (`steam`, `battery`, `pas128`, …).
    pub tags: Vec<String>,
    pub libraries: Vec<String>,
    pub pipeline_manifest: String,
    pub optimizer_example: String,
    /// Formula / standard ids that remain Not computed (must stay PENDING in outputs).
    #[serde(default)]
    pub pending_scope: Vec<String>,
    #[serde(default)]
    pub summary: String,
}

/// Built-in catalog — standards first. Extend here as packs mature; SaaS packaging comes later.
pub fn builtin_packs() -> Vec<IndustryPack> {
    vec![
        IndustryPack {
            id: "steam_electrification".into(),
            title: "Industrial steam / hot-water electrification".into(),
            standards: vec![
                "ASME_BPVC".into(),
                "CSA_B51_ONTARIO".into(),
                "ASHRAE_G12_LEGIONELLA".into(),
                "EPA_40CFR98_C1".into(),
                "CSA_B52_ASHRAE_15_34".into(),
            ],
            tags: vec!["steam".into(), "electrification".into(), "food_process".into(), "heat_pump".into(), "boiler".into()],
            libraries: vec!["knowledge_base/engineering/steam_electrification.json".into()],
            pipeline_manifest: "pipelines/maple_leaf_steam_electrification.json".into(),
            optimizer_example: "maple_leaf_steam_electrification_optimize".into(),
            pending_scope: vec!["CSA_B51_ONTARIO".into(), "REFRIG_CODE_HP".into()],
            summary: "ASME I/IV/VIII scope triage, EPA CO2 factor, Legionella supply setpoint; CRN/registration and refrigerant codes PENDING.".into(),
        },
        IndustryPack {
            id: "utility_detection".into(),
            title: "Subsurface utility detection planning".into(),
            standards: vec!["PAS128".into(), "ASCE38".into(), "EPA_GPR".into()],
            tags: vec!["utility".into(), "gpr".into(), "pas128".into(), "geophysics".into(), "syria".into()],
            libraries: vec!["knowledge_base/geophysics/utility_detection.json".into()],
            pipeline_manifest: "pipelines/syria_utility_detection.json".into(),
            optimizer_example: "syria_utility_detect_optimize".into(),
            pending_scope: vec![],
            summary: "Internal geometric buckets vs PAS128/ASCE38 — not an assigned quality level; depth-bearing grades require depth error.".into(),
        },
        IndustryPack {
            id: "pipeline_cleaning".into(),
            title: "Oil & gas gathering / facility pipeline cleaning".into(),
            standards: vec!["ASME_B36_10M".into(), "ASME_B16_5".into()],
            tags: vec!["pipeline".into(), "pigging".into(), "cleaning".into(), "oil_gas".into()],
            libraries: vec!["knowledge_base/engineering/pipeline_cleaning.json".into()],
            pipeline_manifest: "pipelines/ypf_pipeline_cleaning.json".into(),
            optimizer_example: "ypf_pipeline_cleaning_optimize".into(),
            pending_scope: vec![],
            summary: "Pipe OD/wall/ID identities, ice/foam/chemical plans under B16.5 class ratings.".into(),
        },
        IndustryPack {
            id: "materials_traceability".into(),
            title: "Materials identification / traceability".into(),
            standards: vec!["BARCODE_SUBSTITUTION".into(), "VISUAL_RETRIEVAL".into()],
            tags: vec!["traceability".into(), "logistics".into(), "barcode".into(), "warehouse".into()],
            libraries: vec!["knowledge_base/logistics/materials_traceability.json".into()],
            pipeline_manifest: "pipelines/ypf_materials_traceability.json".into(),
            optimizer_example: "ypf_traceability_optimize".into(),
            pending_scope: vec![],
            summary: "Keying / scan / visual retrieval error budgets vs labour time.".into(),
        },
        IndustryPack {
            id: "pump_piping_lcc".into(),
            title: "Pump + piping life-cycle cost".into(),
            standards: vec!["ASME_B31_3".into(), "ASME_B36_10M".into(), "ASME_B16_5".into(), "IEC_60034_30_1".into(), "ANSI_HI_NPSH".into()],
            tags: vec!["pump".into(), "piping".into(), "lcc".into(), "b31_3".into()],
            libraries: vec!["knowledge_base/engineering/pump_piping_lcc.json".into()],
            pipeline_manifest: "pipelines/pump_piping_lcc.json".into(),
            optimizer_example: "pump_piping_lcc_optimize".into(),
            pending_scope: vec![],
            summary: "B31.3 wall, B16.5 flanges, IE3 motors, NPSH / POR gates; minimise LCC.".into(),
        },
        IndustryPack {
            id: "pv_bess_sizing".into(),
            title: "PV + BESS sizing".into(),
            standards: vec!["GB_50797".into(), "NEC_690".into(), "IEC_62548".into(), "IEC_60038".into()],
            tags: vec!["pv".into(), "bess".into(), "solar".into(), "storage".into()],
            libraries: vec!["knowledge_base/engineering/pv_bess_sizing.json".into()],
            pipeline_manifest: "pipelines/pv_bess_sizing.json".into(),
            optimizer_example: "pv_bess_optimize".into(),
            pending_scope: vec![],
            summary: "String/inverter/DC window and tariff-coupled PV+BESS enumeration.".into(),
        },
        IndustryPack {
            id: "battery_pack_config".into(),
            title: "Stationary battery pack series/parallel config".into(),
            standards: vec!["IEC_62619".into(), "NFPA_855".into(), "IEC_60038".into(), "UL_9540".into()],
            tags: vec!["battery".into(), "ess".into(), "nfpa855".into(), "iec62619".into()],
            libraries: vec!["knowledge_base/engineering/battery_pack_iec62619.json".into()],
            pipeline_manifest: "pipelines/battery_pack_config.json".into(),
            optimizer_example: "battery_pack_config_optimize".into(),
            pending_scope: vec!["UL_9540".into()],
            summary: "NFPA 855 fire-area energy cap + LV DC window; UL 9540 listing PENDING.".into(),
        },
        IndustryPack {
            id: "cold_storage_tes".into(),
            title: "Cold storage + thermal energy storage".into(),
            standards: vec!["CODEX_CXC8".into(), "FDA_FOOD_CODE".into(), "ASHRAE_15".into(), "IIAR".into()],
            tags: vec!["cold_storage".into(), "tes".into(), "refrigeration".into(), "food".into()],
            libraries: vec!["knowledge_base/engineering/cold_storage_tes.json".into()],
            pipeline_manifest: "pipelines/cold_storage_thermal_storage.json".into(),
            optimizer_example: "cold_storage_tes_optimize".into(),
            pending_scope: vec!["REFRIG_SAFETY".into()],
            summary: "Product temperature gates + TOU/storage; ammonia plant codes PENDING.".into(),
        },
        IndustryPack {
            id: "adaptive_loading".into(),
            title: "Closed-fleet adaptive loading".into(),
            standards: vec!["CAT_PRODUCTIVITY".into()],
            tags: vec!["loading".into(), "fleet".into(), "mining".into(), "earthmoving".into()],
            libraries: vec!["knowledge_base/engineering/adaptive_loading.json".into()],
            pipeline_manifest: "pipelines/adaptive_loading.json".into(),
            optimizer_example: "adaptive_loading_optimize".into(),
            pending_scope: vec![],
            summary: "Bucket mass / cycle productivity under payload and weigh constraints.".into(),
        },
        IndustryPack {
            id: "city_resource".into(),
            title: "Municipal crew allocation".into(),
            standards: vec![],
            tags: vec!["city".into(), "311".into(), "crew".into(), "municipal".into()],
            libraries: vec!["knowledge_base/engineering/city_resource.json".into()],
            pipeline_manifest: "pipelines/city_resource.json".into(),
            optimizer_example: "city_resource_optimize".into(),
            pending_scope: vec![],
            summary: "Allocate limited crews across demand areas (planning model).".into(),
        },
        IndustryPack {
            id: "factory_cutting".into(),
            title: "Factory bar cutting pilot".into(),
            standards: vec![],
            tags: vec!["cutting".into(), "factory".into(), "steel".into(), "nesting".into()],
            libraries: vec!["knowledge_base/engineering/factory_cutting_pilot_20261122.json".into()],
            pipeline_manifest: "pipelines/factory_cutting_pilot_20261122.json".into(),
            optimizer_example: "factory_cutting_pilot_20261122".into(),
            pending_scope: vec![],
            summary: "Exact integer mm/fen cutting assignment pilot.".into(),
        },
        // --- CS category (knowledge_base/cs/) — systems discrete decisions ---
        IndustryPack {
            id: "parallel_speedup".into(),
            title: "CS parallel speedup (Amdahl / Gustafson)".into(),
            standards: vec!["AMDAHL_1967".into(), "GUSTAFSON_1988".into()],
            tags: vec!["cs".into(), "parallel".into(), "amdahl".into(), "gustafson".into(), "scalability".into()],
            libraries: vec!["knowledge_base/cs/parallel_speedup.json".into()],
            pipeline_manifest: "pipelines/cs_parallel_speedup.json".into(),
            optimizer_example: "cs_parallel_speedup_optimize".into(),
            pending_scope: vec!["VENDOR_SPEEDUP_CLAIM".into()],
            summary: "Enumerate processor counts; exact Amdahl/Gustafson; vendor claims PENDING.".into(),
        },
        IndustryPack {
            id: "queueing_littles".into(),
            title: "CS queueing (Little's Law)".into(),
            standards: vec!["LITTLE_1961".into()],
            tags: vec!["cs".into(), "queue".into(), "littles".into(), "sre".into(), "latency".into()],
            libraries: vec!["knowledge_base/cs/queueing_littles.json".into()],
            pipeline_manifest: "pipelines/cs_parallel_speedup.json".into(),
            optimizer_example: "".into(),
            pending_scope: vec!["DISTRIBUTION_TAIL".into()],
            summary: "L=λW capacity markers; percentile SLO Not computed. Optimiser example pending.".into(),
        },
        IndustryPack {
            id: "quorum_replication".into(),
            title: "CS quorum / replication".into(),
            standards: vec!["MAJORITY_QUORUM".into()],
            tags: vec!["cs".into(), "quorum".into(), "raft".into(), "replication".into(), "consensus".into()],
            libraries: vec!["knowledge_base/cs/quorum_replication.json".into()],
            pipeline_manifest: "pipelines/cs_parallel_speedup.json".into(),
            optimizer_example: "".into(),
            pending_scope: vec!["BYZANTINE_SCOPE".into()],
            summary: "Odd-N majority quorum table; BFT Not computed. Optimiser example pending.".into(),
        },
        IndustryPack {
            id: "roofline_capacity".into(),
            title: "CS Roofline capacity".into(),
            standards: vec!["ROOFLINE_2009".into()],
            tags: vec!["cs".into(), "roofline".into(), "hpc".into(), "bandwidth".into()],
            libraries: vec!["knowledge_base/cs/roofline_capacity.json".into()],
            pipeline_manifest: "pipelines/cs_parallel_speedup.json".into(),
            optimizer_example: "".into(),
            pending_scope: vec!["PERF_COUNTER_TRACE".into()],
            summary: "π/β ridge identity; PMU traces PENDING. Optimiser example pending.".into(),
        },
    ]
}

pub fn pack_by_id(id: &str) -> Option<IndustryPack> {
    builtin_packs().into_iter().find(|p| p.id == id)
}

pub fn all_standard_ids() -> Vec<String> {
    let mut s: Vec<String> = builtin_packs()
        .into_iter()
        .flat_map(|p| p.standards)
        .collect();
    s.sort();
    s.dedup();
    s
}
