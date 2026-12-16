#!/usr/bin/env python3
"""Append additional industry rows to knowledge_base/taxonomy.json."""

from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PATH = ROOT / "knowledge_base" / "taxonomy.json"

EXTRA = [
    {"id": "asme_b16_34_valves", "sector": "process", "title": "Steel valves (ASME B16.34)", "standards": ["ASME_B16_34", "API_598"], "tags": ["valve", "process"], "compute_hint": "pressure class x size discrete"},
    {"id": "control_valves_iec60534", "sector": "process", "title": "Control valve sizing (IEC 60534)", "standards": ["IEC_60534", "ISA_75"], "tags": ["control_valve"], "compute_hint": "Cv ladder discrete"},
    {"id": "steam_traps", "sector": "thermal", "title": "Steam trap selection", "standards": ["ISO_6552", "ASME"], "tags": ["steam_trap"], "compute_hint": "orifice/capacity discrete"},
    {"id": "deaerator_selection", "sector": "utilities", "title": "Deaerator selection", "standards": ["HEI", "ASME_BPVC"], "tags": ["deaerator"], "compute_hint": "tray/spray type x capacity"},
    {"id": "baghouse_fans", "sector": "process", "title": "Baghouse / dust collector fans", "standards": ["NFPA_68", "AMCA"], "tags": ["dust", "fan"], "compute_hint": "fan size + venting"},
    {"id": "scrubber_pumps", "sector": "process", "title": "Scrubber recirculation pumps", "standards": ["ASME_B73", "HI"], "tags": ["scrubber", "pump"], "compute_hint": "pump N + material class"},
    {"id": "api_682_seals", "sector": "rotating", "title": "Mechanical seals (API 682)", "standards": ["API_682"], "tags": ["seal", "pump"], "compute_hint": "seal plan discrete"},
    {"id": "api_674_pd_pumps", "sector": "rotating", "title": "Positive-displacement pumps (API 674)", "standards": ["API_674", "API_675"], "tags": ["pd_pump"], "compute_hint": "plunger/size discrete"},
    {"id": "heat_tracing", "sector": "process", "title": "Electric heat tracing circuits", "standards": ["IEEE_515", "IEC_62395"], "tags": ["heat_trace"], "compute_hint": "circuit count x W/m"},
    {"id": "tank_mixers", "sector": "process", "title": "Tank mixer selection", "standards": ["HI", "ASME_BPVC_VIII"], "tags": ["mixer"], "compute_hint": "impeller/power discrete"},
    {"id": "blowers_pd", "sector": "utilities", "title": "Positive-displacement blowers", "standards": ["ASME", "CAGI"], "tags": ["blower"], "compute_hint": "lobe size x staging"},
    {"id": "vacuum_systems", "sector": "utilities", "title": "Industrial vacuum systems", "standards": ["HEI", "ASME"], "tags": ["vacuum"], "compute_hint": "pump train discrete"},
    {"id": "chilled_beams", "sector": "hvac", "title": "Active chilled beams", "standards": ["ASHRAE", "AHRI"], "tags": ["chilled_beam"], "compute_hint": "beam count x zone"},
    {"id": "doas_units", "sector": "hvac", "title": "Dedicated outdoor air systems", "standards": ["ASHRAE_62_1", "AHRI"], "tags": ["doas"], "compute_hint": "unit size ladder"},
    {"id": "energy_recovery_wheels", "sector": "hvac", "title": "Energy recovery ventilators", "standards": ["AHRI_1060", "ASHRAE_90_1"], "tags": ["erv"], "compute_hint": "wheel size discrete"},
    {"id": "data_hall_containment", "sector": "datacenter", "title": "Data hall aisle containment", "standards": ["ASHRAE_TC9_9"], "tags": ["containment"], "compute_hint": "hot/cold aisle config enum"},
    {"id": "liquid_cooling_cdu", "sector": "datacenter", "title": "Liquid cooling CDUs", "standards": ["ASHRAE", "OpenCompute"], "tags": ["cdu", "liquid_cooling"], "compute_hint": "CDU count x rack"},
    {"id": "hospital_isolation_rooms", "sector": "healthcare", "title": "Isolation room HVAC", "standards": ["ASHRAE_170", "CDC"], "tags": ["isolation", "airborne"], "compute_hint": "ACH / pressure discrete"},
    {"id": "or_suite_hvac", "sector": "healthcare", "title": "Operating room HVAC", "standards": ["ASHRAE_170"], "tags": ["or", "hvac"], "compute_hint": "OR class x ACH"},
    {"id": "pharma_autoclaves", "sector": "pharma", "title": "Autoclave / sterilizer utilities", "standards": ["EN_285", "ASME_BPE"], "tags": ["autoclave"], "compute_hint": "chamber count x cycle"},
    {"id": "upw_loops", "sector": "electronics", "title": "Ultrapure water loops", "standards": ["SEMI", "ASTM_D5127"], "tags": ["upw"], "compute_hint": "loop redundancy N+1"},
    {"id": "clean_dry_air", "sector": "electronics", "title": "Clean dry air (CDA) systems", "standards": ["ISO_8573", "SEMI"], "tags": ["cda"], "compute_hint": "dryer/compressor discrete"},
    {"id": "ev_fleet_v2g", "sector": "mobility", "title": "V2G depot planning", "standards": ["ISO_15118", "IEC_61851"], "tags": ["v2g"], "compute_hint": "bidirectional port discrete"},
    {"id": "hydrogen_refueling", "sector": "mobility", "title": "Hydrogen refueling stations", "standards": ["NFPA_2", "SAE_J2601"], "tags": ["h2", "refueling"], "compute_hint": "dispenser count x storage"},
    {"id": "battery_swap_stations", "sector": "mobility", "title": "Battery swap stations", "standards": ["GB_T", "IEC"], "tags": ["swap"], "compute_hint": "slot count discrete"},
    {"id": "airport_gpu", "sector": "aviation", "title": "Aircraft ground power units", "standards": ["ISO_6858", "SAE"], "tags": ["gpu"], "compute_hint": "GPU count x stand"},
    {"id": "ship_scrubbers", "sector": "marine", "title": "Ship exhaust scrubbers", "standards": ["IMO_MARPOL", "ABS"], "tags": ["scrubber", "imo"], "compute_hint": "open/closed loop enum"},
    {"id": "ballast_water_treatment", "sector": "marine", "title": "Ballast water treatment", "standards": ["IMO_BWM", "USCG"], "tags": ["bwt"], "compute_hint": "system capacity discrete"},
    {"id": "metro_escalators", "sector": "rail", "title": "Metro station escalators", "standards": ["EN_115", "ASME_A17_1"], "tags": ["metro", "escalator"], "compute_hint": "bank count"},
    {"id": "rail_depot_charging", "sector": "rail", "title": "Rail depot charging / stabling power", "standards": ["IEC_60850", "EN_50122"], "tags": ["depot"], "compute_hint": "feeder discrete"},
    {"id": "greenhouse_co2", "sector": "agri", "title": "Greenhouse CO2 enrichment", "standards": ["ASABE"], "tags": ["co2", "greenhouse"], "compute_hint": "burner/tank discrete"},
    {"id": "cold_chain_reefers", "sector": "cold_chain", "title": "Reefer container power planning", "standards": ["ISO_1496", "IEC"], "tags": ["reefer"], "compute_hint": "reefer plug count"},
    {"id": "blood_bank_cold", "sector": "healthcare", "title": "Blood bank cold storage", "standards": ["AABB", "FDA"], "tags": ["blood", "cold"], "compute_hint": "cabinet count x temp class"},
    {"id": "municipal_water_towers", "sector": "municipal", "title": "Elevated water storage", "standards": ["AWWA_D100"], "tags": ["water_tower"], "compute_hint": "tank volume discrete"},
    {"id": "landfill_gas", "sector": "municipal", "title": "Landfill gas to energy", "standards": ["EPA", "ASME_BPVC"], "tags": ["lfg"], "compute_hint": "engine count discrete"},
    {"id": "biogas_chp", "sector": "thermal", "title": "Biogas CHP blocks", "standards": ["ISO_8528", "ASME_BPVC"], "tags": ["biogas", "chp"], "compute_hint": "engine discrete"},
    {"id": "solar_thermal_fields", "sector": "solar", "title": "Solar thermal collector fields", "standards": ["ISO_9806", "ASHRAE_93"], "tags": ["solar_thermal"], "compute_hint": "collector count x tilt"},
    {"id": "csp_power_blocks", "sector": "solar", "title": "CSP power blocks", "standards": ["ASME_BPVC", "IEC"], "tags": ["csp"], "compute_hint": "turbine/block discrete"},
    {"id": "wind_turbine_pad_mount", "sector": "electrical", "title": "Wind turbine pad-mount transformers", "standards": ["IEEE_C57", "IEC_60076"], "tags": ["wind", "transformer"], "compute_hint": "MVA steps per turbine"},
    {"id": "substation_bay_config", "sector": "electrical", "title": "Substation bay configuration", "standards": ["IEEE_C37", "IEC_62271"], "tags": ["substation"], "compute_hint": "bay scheme enum"},
    {"id": "switchgear_lineups", "sector": "electrical", "title": "MV/LV switchgear lineups", "standards": ["IEEE_C37", "IEC_61439"], "tags": ["switchgear"], "compute_hint": "cubicle count discrete"},
    {"id": "cable_sizing_ampacity", "sector": "electrical", "title": "Cable ampacity selection", "standards": ["IEC_60364", "NEC_310", "IEEE_835"], "tags": ["cable"], "compute_hint": "size ladder discrete"},
    {"id": "busway_systems", "sector": "electrical", "title": "Busway / bus duct systems", "standards": ["IEC_61439", "NEC_368"], "tags": ["busway"], "compute_hint": "ampere rating discrete"},
    {"id": "lightning_protection", "sector": "buildings", "title": "Lightning protection systems", "standards": ["NFPA_780", "IEC_62305"], "tags": ["lightning"], "compute_hint": "class / conductor discrete"},
    {"id": "smoke_control", "sector": "buildings", "title": "Smoke control systems", "standards": ["NFPA_92", "IBC"], "tags": ["smoke"], "compute_hint": "fan / damper discrete"},
    {"id": "stair_pressurization", "sector": "buildings", "title": "Stair pressurization", "standards": ["NFPA_92", "IBC"], "tags": ["pressurization"], "compute_hint": "fan discrete"},
    {"id": "clean_agent_suppression", "sector": "fire", "title": "Clean-agent fire suppression", "standards": ["NFPA_2001"], "tags": ["clean_agent"], "compute_hint": "cylinder bank discrete"},
    {"id": "foam_systems", "sector": "fire", "title": "Foam fire suppression", "standards": ["NFPA_11", "NFPA_16"], "tags": ["foam"], "compute_hint": "proportioner discrete"},
    {"id": "water_mist", "sector": "fire", "title": "Water mist systems", "standards": ["NFPA_750"], "tags": ["water_mist"], "compute_hint": "pump / nozzle discrete"},
    {"id": "gas_detection", "sector": "process", "title": "Fixed gas detection layouts", "standards": ["ISA_60079", "IEC_60079"], "tags": ["gas_detection"], "compute_hint": "detector count discrete"},
    {"id": "emergency_showers", "sector": "process", "title": "Emergency shower / eyewash", "standards": ["ANSI_Z358_1"], "tags": ["safety_shower"], "compute_hint": "fixture count"},
    {"id": "crane_duty_selection", "sector": "manufacturing", "title": "Overhead crane duty selection", "standards": ["CMAA_70", "ISO_4301"], "tags": ["crane"], "compute_hint": "class x capacity discrete"},
    {"id": "robot_cell_energy", "sector": "manufacturing", "title": "Robot cell energy planning", "standards": ["ISO_10218", "IEC"], "tags": ["robot"], "compute_hint": "robot count x shift"},
    {"id": "paint_booth_ventilation", "sector": "manufacturing", "title": "Paint booth ventilation", "standards": ["NFPA_33", "OSHA"], "tags": ["paint_booth"], "compute_hint": "booth fan discrete"},
    {"id": "warehouse_sprinklers", "sector": "fire", "title": "Warehouse storage sprinklers", "standards": ["NFPA_13"], "tags": ["warehouse", "sprinkler"], "compute_hint": "commodity class x density"},
    {"id": "cold_aisle_retail", "sector": "cold_chain", "title": "Retail cold aisle cabinets", "standards": ["ASHRAE", "AHRI"], "tags": ["retail", "cabinet"], "compute_hint": "cabinet count discrete"},
    {"id": "vaccine_cold_chain", "sector": "healthcare", "title": "Vaccine cold chain equipment", "standards": ["WHO_PQS", "CDC"], "tags": ["vaccine"], "compute_hint": "device type discrete"},
    {"id": "audit_iso50001", "sector": "assurance", "title": "ISO 50001 energy baseline packs", "standards": ["ISO_50001"], "tags": ["iso50001", "energy"], "compute_hint": "EnPI discrete baselines"},
    {"id": "mrv_emissions", "sector": "assurance", "title": "MRV emissions factor packs", "standards": ["IPCC", "EPA_40CFR98", "GHG_PROTOCOL"], "tags": ["mrv", "emissions"], "compute_hint": "factor identities + activity data"},
]


def main() -> int:
    tax = json.loads(PATH.read_text(encoding="utf-8"))
    have = {i["id"] for i in tax["industries"]}
    added = 0
    for e in EXTRA:
        if e["id"] not in have:
            tax["industries"].append(e)
            have.add(e["id"])
            added += 1
    tax["version"] = 2
    PATH.write_text(json.dumps(tax, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"industries={len(tax['industries'])} added={added}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
