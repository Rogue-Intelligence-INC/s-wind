#!/usr/bin/env python3
"""Generate fuller basic industry knowledge-base packs from taxonomy.json.

Each basic pack includes:
  - PACK_SCOPE + DESIGN_SPACE (enumerable axes)
  - sector unit / physics kits (exact or well-cited planning rationals only)
  - ECONOMICS_PLANNING (explicit assumptions)
  - STANDARDS_ANCHOR + per-standard PENDING stubs when useful
  - AHJ_REGISTRATION + VENDOR_LISTING (Not computed)
  - identities for every bindable constant that has an algebraic check

Usage:
  python tools/gen_basic_kb.py
  python tools/gen_basic_kb.py --dry-run
"""

from __future__ import annotations

import argparse
import json
from copy import deepcopy
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TAXONOMY = ROOT / "knowledge_base" / "taxonomy.json"
OUT_ROOT = ROOT / "knowledge_base" / "sectors"

# ---- reusable formula blocks (exact / cited planning only) ----------------

UNIT_ENERGY = {
    "id": "UNIT_ENERGY",
    "name": "Exact energy unit identities",
    "latex": "1\\,\\mathrm{kWh}=3.6\\,\\mathrm{MJ}=3600\\,\\mathrm{kJ}",
    "values": {"gj_per_kwh": "9/2500", "kj_per_kwh": "3600", "j_per_kwh": "3600000"},
    "source": "SI exact: 1 kWh = 3.6 MJ = 3.6e6 J.",
}
UNIT_LENGTH = {
    "id": "UNIT_LENGTH",
    "name": "Length conversion anchors",
    "latex": "1\\,\\mathrm{in}=25.4\\,\\mathrm{mm};\\ 1\\,\\mathrm{ft}=0.3048\\,\\mathrm{m}",
    "values": {"mm_per_inch": "254/10", "m_per_ft": "3048/10000", "mm_per_ft": "3048/10"},
    "source": "International yard/pound: inch and foot exact in SI.",
}
UNIT_PRESSURE = {
    "id": "UNIT_PRESSURE",
    "name": "Pressure conversion anchors",
    "latex": "1\\,\\mathrm{bar}=10^5\\,\\mathrm{Pa};\\ 1\\,\\mathrm{psi}=6894.757\\,\\mathrm{Pa}",
    "values": {"pa_per_bar": "100000", "pa_per_psi": "6894757/1000", "kpa_per_bar": "100"},
    "source": "SI bar exact; psi = 6894.757 Pa (international customary).",
}
UNIT_POWER_TR = {
    "id": "UNIT_POWER_TR",
    "name": "Ton of refrigeration",
    "latex": "1\\,\\mathrm{TR}=12000\\,\\mathrm{Btu/h}\\approx 3.517\\,\\mathrm{kW}",
    "values": {"btu_per_h_per_tr": "12000", "kw_per_tr": "3517/1000"},
    "source": "ASHRAE Handbook—Fundamentals conversions; 3.517 kW/TR rounded. Edition to be verified for hard gates.",
}
UNIT_TEMP = {
    "id": "UNIT_TEMP",
    "name": "Temperature conversion anchors",
    "latex": "T_K=T_{^\\circ C}+273.15;\\ T_{^\\circ F}=T_{^\\circ C}\\cdot 9/5+32",
    "values": {"kelvin_offset_c": "27315/100", "f_per_c": "9/5", "f_offset": "32"},
    "source": "ITS-90 / SI: 0 C = 273.15 K exact for this planning pack; F = C·9/5+32.",
}
UNIT_FLOW = {
    "id": "UNIT_FLOW",
    "name": "Volumetric flow conversion",
    "latex": "1\\,\\mathrm{m^3/h}=1/3600\\,\\mathrm{m^3/s}",
    "values": {"m3s_per_m3h": "1/3600", "seconds_hour": "3600"},
    "source": "Exact: 1 h = 3600 s.",
}
PHYS_CONST = {
    "id": "PHYS_CONST",
    "name": "Common physics planning constants",
    "latex": "g\\approx 9.80665\\,\\mathrm{m/s^2};\\ \\pi\\approx 355/113",
    "values": {"g": "980665/100000", "pi": "355/113"},
    "source": "standard gravity 9.80665 m/s²; π≈355/113 (|err|<3e-7). Planning arithmetic.",
}
FACTOR_125 = {
    "id": "FACTOR_125_PCT",
    "name": "125 percent continuous-load factor",
    "latex": "1.25=5/4",
    "values": {"factor": "5/4"},
    "source": "Common NEC continuous-load / PV Isc form. Confirm governing edition before hard gates.",
}
FACTOR_HYDRO_15 = {
    "id": "HYDROTEST_FACTOR",
    "name": "Hydrostatic test multiplier (planning)",
    "latex": "P_T\\ge 1.5\\,P",
    "values": {"factor": "3/2"},
    "source": "Common ASME B31 hydrostatic form P_T ≥ 1.5 P (e.g. B31.3 345.4 style). Confirm clause/edition; S_T/S may modify.",
}
FACTOR_MILL_125 = {
    "id": "MILL_UNDERTOLERANCE",
    "name": "Mill undertolerance (planning)",
    "latex": "t_{nom}(1-0.125)\\ge t_m",
    "values": {"fraction": "1/8"},
    "source": "Common ASTM A106 / B31 planning undertolerance 12.5 %. Confirm material specification.",
}
ECON = {
    "id": "ECONOMICS_PLANNING",
    "name": "Capital recovery planning defaults",
    "latex": "CRF=\\frac{i(1+i)^n}{(1+i)^n-1}",
    "values": {"rate": "2/25", "years": "20"},
    "source": "Planning defaults i=8 %, n=20 a (same convention as mature S-wind packs). Replace with project finance inputs.",
}
NPSH_MARGIN = {
    "id": "NPSH_MARGIN",
    "name": "NPSH margin planning ratio",
    "latex": "NPSH_a\\ge 1.3\\,NPSH_r",
    "values": {"margin_ratio": "13/10"},
    "source": "Planning margin ~1.3× (ANSI/HI guidance depends on service). Confirm for the purchased pump.",
}
POR_WINDOW = {
    "id": "POR_WINDOW",
    "name": "Preferred operating region (squared flow)",
    "latex": "0.7\\le Q/Q_{BEP}\\le 1.2\\Rightarrow 0.49\\le x^2\\le 1.44",
    "values": {"x2_min": "49/100", "x2_max": "36/25"},
    "source": "ANSI/HI 9.6.3 POR 70–120 % of BEP as squared-flow window used in mature pump pack.",
}
IE3_PLACEHOLDER = {
    "id": "MOTOR_IE_CLASS",
    "name": "Motor efficiency class gate (scope)",
    "latex": "\\eta_m\\ge \\eta_{IE3}(P)",
    "source": "IEC 60034-30-1 IE-class tables are edition-specific. Bind numeric IE3 rows only in compute maturity. Not computed.",
}
NFPA855_CAPS = {
    "id": "ESS_ENERGY_CAPS",
    "name": "ESS energy caps (widely cited planning figures)",
    "latex": "E_{fire}\\le 600\\,\\mathrm{kWh};\\ E_{group}\\le 50\\,\\mathrm{kWh}",
    "values": {"max_kwh_fire_area": "600", "group_kwh": "50", "group_spacing_mm": "914"},
    "source": "Figures widely cited from NFPA 855-2023 Table 9.4.1 / 9.4.2 secondary sources. Confirm adopted edition (2026 changes reported). Planning only.",
}
LV_DC = {
    "id": "LV_DC_LIMIT",
    "name": "Low-voltage d.c. upper bound",
    "latex": "V_{dc}\\le 1500\\,\\mathrm{V}",
    "values": {"max_vdc": "1500"},
    "source": "IEC 60038 / LVD 1500 V d.c. upper bound for LV. Local code may be tighter.",
}
LEGIONELLA = {
    "id": "LEGIONELLA_STORAGE",
    "name": "Hot-water storage Legionella gate",
    "latex": "T_{hw}\\ge 60^{\\circ}\\mathrm{C}",
    "values": {"min_storage_c": "60"},
    "source": "ASHRAE Guideline 12 / Std 188 commonly cited 60 C storage. Confirm potable vs process water applicability.",
}
FOOD_COLD = {
    "id": "FOOD_COLD_LIMITS",
    "name": "Food cold-hold temperature limits",
    "latex": "T_{frozen}\\le -18^{\\circ}\\mathrm{C};\\ T_{cool}\\le 5^{\\circ}\\mathrm{C}",
    "values": {
        "frozen_limit_c": "-18",
        "frozen_limit_f": "-2/5",
        "cooler_limit_c": "5",
        "cooler_limit_f": "41",
    },
    "source": "Codex CXC 8 quick-frozen −18 C; FDA Food Code cold-hold 5 C (41 F). Confirm jurisdiction.",
}

SECTOR_KITS: dict[str, list[dict]] = {
    "process": [UNIT_PRESSURE, PHYS_CONST, UNIT_FLOW, FACTOR_HYDRO_15, FACTOR_MILL_125],
    "oil_gas": [UNIT_PRESSURE, PHYS_CONST, UNIT_FLOW, FACTOR_HYDRO_15],
    "rotating": [UNIT_PRESSURE, PHYS_CONST, UNIT_FLOW, NPSH_MARGIN, POR_WINDOW, FACTOR_HYDRO_15],
    "thermal": [UNIT_POWER_TR, UNIT_TEMP, UNIT_PRESSURE, LEGIONELLA],
    "hvac": [UNIT_POWER_TR, UNIT_TEMP, UNIT_FLOW, PHYS_CONST],
    "cold_chain": [UNIT_POWER_TR, UNIT_TEMP, FOOD_COLD],
    "food": [UNIT_POWER_TR, UNIT_TEMP, LEGIONELLA, FOOD_COLD],
    "pharma": [UNIT_TEMP, UNIT_PRESSURE, LEGIONELLA],
    "fire": [UNIT_PRESSURE, UNIT_FLOW, PHYS_CONST],
    "water": [UNIT_PRESSURE, UNIT_FLOW, PHYS_CONST],
    "utilities": [UNIT_PRESSURE, UNIT_FLOW, PHYS_CONST, UNIT_TEMP],
    "electrical": [FACTOR_125, PHYS_CONST, IE3_PLACEHOLDER],
    "solar": [FACTOR_125, UNIT_ENERGY, LV_DC],
    "energy_storage": [FACTOR_125, UNIT_ENERGY, NFPA855_CAPS, LV_DC],
    "mobility": [FACTOR_125, UNIT_ENERGY],
    "datacenter": [UNIT_POWER_TR, UNIT_TEMP, FACTOR_125],
    "buildings": [UNIT_POWER_TR, UNIT_TEMP, UNIT_FLOW],
    "marine": [UNIT_POWER_TR, UNIT_FLOW, PHYS_CONST],
    "mining": [UNIT_FLOW, PHYS_CONST, UNIT_LENGTH],
    "ports": [UNIT_LENGTH, PHYS_CONST],
    "logistics": [UNIT_LENGTH, UNIT_FLOW],
    "manufacturing": [UNIT_LENGTH, PHYS_CONST],
    "municipal": [UNIT_LENGTH, UNIT_FLOW],
    "healthcare": [UNIT_TEMP, UNIT_PRESSURE, LEGIONELLA],
    "rail": [FACTOR_125, UNIT_LENGTH],
    "aviation": [UNIT_LENGTH, UNIT_FLOW],
    "agri": [UNIT_FLOW, UNIT_TEMP, UNIT_POWER_TR],
    "electronics": [UNIT_TEMP, FACTOR_125, UNIT_FLOW],
    "telecom": [FACTOR_125, UNIT_ENERGY],
    "assurance": [UNIT_ENERGY],
    "geophysics": [UNIT_LENGTH],
}


def dedupe(formulas: list[dict]) -> list[dict]:
    seen: set[str] = set()
    out: list[dict] = []
    for f in formulas:
        if f["id"] in seen:
            continue
        seen.add(f["id"])
        out.append(deepcopy(f))
    return out


def identities_for(formulas: list[dict]) -> list[dict]:
    ids = {f["id"] for f in formulas}
    out: list[dict] = []
    if "UNIT_ENERGY" in ids:
        out.append({"name": "kwh_is_3_6_mj", "lhs": "UNIT_ENERGY.gj_per_kwh", "rhs": "9/2500"})
        out.append({"name": "kwh_is_3600_kj", "lhs": "UNIT_ENERGY.kj_per_kwh", "rhs": "3600"})
    if "UNIT_LENGTH" in ids:
        out.append({"name": "inch_is_25_4_mm", "lhs": "UNIT_LENGTH.mm_per_inch", "rhs": "254/10"})
        out.append({"name": "ft_is_0_3048_m", "lhs": "UNIT_LENGTH.m_per_ft", "rhs": "3048/10000"})
    if "UNIT_PRESSURE" in ids:
        out.append({"name": "bar_is_1e5_pa", "lhs": "UNIT_PRESSURE.pa_per_bar", "rhs": "100000"})
    if "UNIT_TEMP" in ids:
        out.append({"name": "c_to_f_slope", "lhs": "UNIT_TEMP.f_per_c", "rhs": "9/5"})
        out.append(
            {
                "name": "neg18c_as_f",
                "lhs": "(-18)*UNIT_TEMP.f_per_c+UNIT_TEMP.f_offset",
                "rhs": "-2/5",
            }
        )
    if "UNIT_FLOW" in ids:
        out.append({"name": "hour_has_3600_s", "lhs": "UNIT_FLOW.seconds_hour", "rhs": "3600"})
    if "PHYS_CONST" in ids:
        out.append({"name": "pi_355_over_113", "lhs": "PHYS_CONST.pi", "rhs": "355/113"})
    if "FACTOR_125_PCT" in ids:
        out.append({"name": "factor_125_is_5_over_4", "lhs": "FACTOR_125_PCT.factor", "rhs": "5/4"})
    if "HYDROTEST_FACTOR" in ids:
        out.append({"name": "hydro_1_5", "lhs": "HYDROTEST_FACTOR.factor", "rhs": "3/2"})
    if "MILL_UNDERTOLERANCE" in ids:
        out.append({"name": "mill_12_5_pct", "lhs": "MILL_UNDERTOLERANCE.fraction", "rhs": "1/8"})
    if "ECONOMICS_PLANNING" in ids:
        out.append({"name": "planning_rate_8pct", "lhs": "ECONOMICS_PLANNING.rate", "rhs": "2/25"})
    if "POR_WINDOW" in ids:
        out.append({"name": "por_x2_min", "lhs": "POR_WINDOW.x2_min", "rhs": "(7/10)*(7/10)"})
        out.append({"name": "por_x2_max", "lhs": "POR_WINDOW.x2_max", "rhs": "(6/5)*(6/5)"})
    if "NPSH_MARGIN" in ids:
        out.append({"name": "npsh_margin_1_3", "lhs": "NPSH_MARGIN.margin_ratio", "rhs": "13/10"})
    if "ESS_ENERGY_CAPS" in ids:
        out.append(
            {
                "name": "group_spacing_3ft_mm",
                "lhs": "ESS_ENERGY_CAPS.group_spacing_mm",
                "rhs": "3 * 3048 / 10",
                "rel_tol": "1/1000",
            }
        )
    if "FOOD_COLD_LIMITS" in ids:
        out.append(
            {
                "name": "frozen_limit_f_matches_neg18c",
                "lhs": "FOOD_COLD_LIMITS.frozen_limit_f",
                "rhs": "(-18)*(9/5)+32",
            }
        )
        out.append(
            {
                "name": "cooler_limit_f_matches_5c",
                "lhs": "FOOD_COLD_LIMITS.cooler_limit_f",
                "rhs": "5*(9/5)+32",
            }
        )
    if "UNIT_POWER_TR" in ids:
        out.append({"name": "tr_kw", "lhs": "UNIT_POWER_TR.kw_per_tr", "rhs": "3517/1000"})
    return out


def design_space(ind: dict) -> dict:
    hint = ind.get("compute_hint", "discrete enumerable designs")
    return {
        "id": "DESIGN_SPACE",
        "name": "Enumerable design axes (basic)",
        "latex": "\\mathcal{D}=\\prod_i D_i\\quad(\\text{finite})",
        "variables": {
            "axes": hint,
            "closure": "evaluated == declared cardinality",
        },
        "source": (
            f"Basic design-space contract for '{ind['title']}': {hint}. "
            "Graduate to compute maturity by binding real option tables and writing an exhaustive optimiser. "
            "Closure: evaluated designs must equal declared |D|."
        ),
    }


def data_check_policy(ind: dict) -> dict:
    return {
        "id": "DATA_CHECK_POLICY",
        "name": "OK vs PENDING policy",
        "latex": "\\mathrm{claim}\\in\\{\\mathrm{OK},\\mathrm{PENDING}\\}",
        "source": (
            "Numeric gates that bind library values may print OK. "
            "Registration, listing, AHJ acceptance, and edition-unverified clauses must print PENDING. "
            f"Industry={ind['id']}."
        ),
    }


def evidence_policy() -> dict:
    return {
        "id": "EVIDENCE_POLICY",
        "name": "Evidence partition",
        "latex": "n_{eval}=n_{feas}+n_{elim}",
        "source": "S-wind evidence rule: evaluated = feasible + eliminated. Rank all feasible alternatives (alternatives:0 = unlimited).",
    }


def make_pack(ind: dict) -> dict:
    standards = ind.get("standards") or []
    tags = ind.get("tags") or []
    hint = ind.get("compute_hint", "discrete enumerable design space")
    sector = ind["sector"]

    formulas: list[dict] = [
        {
            "id": "PACK_SCOPE",
            "name": "Industry pack scope (basic)",
            "latex": "\\text{standards-first discrete enumeration}",
            "variables": {"hint": hint, "maturity": "basic"},
            "source": (
                f"Basic S-wind industry shell for '{ind['title']}'. "
                f"Sector={sector}; tags={', '.join(tags) if tags else '—'}. "
                f"Compute hint: {hint}. "
                "Do not treat this file as a completed compliance model."
            ),
        },
        design_space(ind),
        UNIT_ENERGY,
        UNIT_LENGTH,
    ]
    formulas.extend(SECTOR_KITS.get(sector, [PHYS_CONST]))
    formulas.append(ECON)
    formulas.append(data_check_policy(ind))
    formulas.append(evidence_policy())

    if standards:
        formulas.append(
            {
                "id": "STANDARDS_ANCHOR",
                "name": "Primary standards anchors",
                "latex": "\\{" + ",\\ ".join(standards) + "\\}",
                "source": (
                    "Routing / evidence header anchors only. "
                    "Not a certificate. Editions and local amendments: to be verified."
                ),
            }
        )
        for i, sid in enumerate(standards[:6]):
            formulas.append(
                {
                    "id": f"STD_{sid}"[:64],
                    "name": f"Standard scope stub: {sid}",
                    "latex": f"\\text{{{sid}}}",
                    "source": (
                        f"Named anchor {sid} for '{ind['title']}'. "
                        "Clause-level numeric tables are not embedded at basic maturity. "
                        "Bind verified rationals only after edition check. "
                        + ("Not computed." if i >= 3 else "Scope triage only until compute upgrade.")
                    ),
                }
            )

    formulas.append(
        {
            "id": "AHJ_REGISTRATION",
            "name": "Authority having jurisdiction / registration",
            "latex": "\\text{CRN / permit / AHJ acceptance}",
            "source": "Local registration, permit, and AHJ acceptance are outside enumeration. Not computed.",
        }
    )
    formulas.append(
        {
            "id": "VENDOR_LISTING",
            "name": "Vendor listing / type test",
            "latex": "\\text{UL / CSA / IECEE / notified-body}",
            "source": "Accredited listing and type tests are not performed by S-wind. Not computed.",
        }
    )

    formulas = dedupe(formulas)
    # Mark Not computed on IE class and late STD stubs already handled; ensure MOTOR_IE stays Not computed
    for f in formulas:
        if f["id"] == "MOTOR_IE_CLASS" and "Not computed" not in f.get("source", ""):
            f["source"] = f.get("source", "") + " Not computed."

    return {
        "domain": ind["title"],
        "status": "basic",
        "sector": sector,
        "industry_id": ind["id"],
        "standards_anchor": standards,
        "tags": tags,
        "compute_hint": hint,
        "maturity_note": "basic: units+planning factors+PENDING scope; upgrade to compute for full tables+optimiser",
        "identities": identities_for(formulas),
        "formulas": formulas,
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--dry-run", action="store_true")
    args = ap.parse_args()

    tax = json.loads(TAXONOMY.read_text(encoding="utf-8"))
    written: list[str] = []
    skipped: list[str] = []
    for ind in tax["industries"]:
        if ind.get("skip_generate"):
            skipped.append(ind["id"])
            continue
        pack = make_pack(ind)
        rel = Path("knowledge_base") / "sectors" / ind["sector"] / f"{ind['id']}.json"
        path = ROOT / rel
        if not args.dry_run:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(pack, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        written.append(rel.as_posix())

    index = {
        "version": tax.get("version", 1),
        "generator": "tools/gen_basic_kb.py",
        "basic_count": len(written),
        "skipped_existing_compute": skipped,
        "existing_compute_packs": tax.get("existing_compute_packs", []),
        "basic_paths": written,
    }
    if not args.dry_run:
        OUT_ROOT.mkdir(parents=True, exist_ok=True)
        (OUT_ROOT / "INDEX.json").write_text(json.dumps(index, indent=2) + "\n", encoding="utf-8")

    print(f"basic packs: {len(written)}")
    print(f"skipped (existing compute): {len(skipped)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
