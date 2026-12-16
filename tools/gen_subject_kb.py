#!/usr/bin/env python3
"""Generate science subject knowledge packs under knowledge_base/subjects/.

Separate from industry sectors/. Exact SI / classical identities only.
"""

from __future__ import annotations

import argparse
import json
from copy import deepcopy
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TAX = ROOT / "knowledge_base" / "subjects" / "taxonomy.json"
OUT = ROOT / "knowledge_base" / "subjects"

# Shared exact kits
SI_ENERGY = {
    "id": "UNIT_ENERGY",
    "name": "Energy unit identities",
    "latex": "1\\,\\mathrm{kWh}=3.6\\,\\mathrm{MJ}",
    "values": {"gj_per_kwh": "9/2500", "kj_per_kwh": "3600"},
    "source": "SI exact.",
}
SI_LENGTH = {
    "id": "UNIT_LENGTH",
    "name": "Length conversions",
    "latex": "1\\,\\mathrm{in}=25.4\\,\\mathrm{mm}",
    "values": {"mm_per_inch": "254/10", "m_per_ft": "3048/10000"},
    "source": "International yard/pound exact.",
}
PHYS_G_PI = {
    "id": "PHYS_CONST",
    "name": "g and π planning constants",
    "latex": "g=9.80665;\\ \\pi\\approx 355/113",
    "values": {"g": "980665/100000", "pi": "355/113"},
    "source": "standard gravity; π≈355/113.",
}

# Field-specific extra formulas (id -> list)
FIELD_EXTRAS: dict[str, list[dict]] = {
    "metrology": [
        {
            "id": "SI_DEFINING",
            "name": "SI defining constants (2019 exact integers)",
            "latex": "c,\\ h,\\ e,\\ k,\\ N_A",
            "values": {
                "c_m_s": "299792458",
                "h_js_x1e34": "662607015/100000000",
                "e_c_x1e19": "1602176634/1000000000",
                "k_jk_x1e23": "1380649/100000000",
                "na_x1e_neg23": "602214076/100000000",
            },
            "source": "BIPM SI Brochure 9th ed. (2019): c, h, e, k, N_A defined exact. Scaled numerators for EPR; reconstruct physical value with the stated power of ten.",
        },
        {
            "id": "SI_DERIVED",
            "name": "Derived unit compositions",
            "latex": "1\\,\\mathrm{N}=1\\,\\mathrm{kg\\,m/s^2};\\ 1\\,\\mathrm{J}=1\\,\\mathrm{N\\,m};\\ 1\\,\\mathrm{W}=1\\,\\mathrm{J/s}",
            "values": {"newton_as_one": "1", "joule_as_one": "1", "watt_as_one": "1"},
            "source": "SI coherent derived units (exact by definition).",
        },
    ],
    "mathematics": [
        {
            "id": "BINOMIAL_SQUARE",
            "name": "(a+b)^2 expansion marker",
            "latex": "(a+b)^2=a^2+2ab+b^2",
            "values": {"a": "3", "b": "4", "lhs": "49"},
            "source": "Elementary algebra identity check via numeric instance a=3,b=4.",
        },
        {
            "id": "PYTHAGORAS",
            "name": "Pythagorean triple marker",
            "latex": "a^2+b^2=c^2",
            "values": {"a": "3", "b": "4", "c": "5"},
            "source": "Classic 3-4-5 integer triple.",
        },
    ],
    "physics": [
        {
            "id": "NEWTON_II",
            "name": "Newton II marker",
            "latex": "F=ma",
            "values": {"m": "2", "a": "5", "F": "10"},
            "source": "Numeric instance m=2,a=5 ⇒ F=10 (SI coherent).",
        },
        {
            "id": "IDEAL_GAS_R",
            "name": "Ideal-gas constant marker",
            "latex": "R=N_A k",
            "values": {"r_j_per_mol_k_x1000": "8314"},
            "source": "R ≈ 8.314 J/(mol·K) planning value ×1000 as integer millijoule scale; exact SI from N_A·k in metrology pack.",
        },
    ],
    "chemistry": [
        {
            "id": "MOLE_MARKER",
            "name": "Mole / Avogadro marker",
            "latex": "n=N/N_A",
            "values": {"na_planning_x1e_neg23": "602214076/100000000"},
            "source": "N_A exact in SI 2019; synthesis procedures Not computed.",
        },
        {
            "id": "SYNTHESIS_SCOPE",
            "name": "Chemical synthesis procedures",
            "latex": "\\text{out of scope}",
            "source": "Reaction recipes, precursors, and yields are Not computed.",
        },
    ],
    "biology": [
        {
            "id": "MENDEL_MONOHYBRID",
            "name": "Mendel monohybrid F2 ratio",
            "latex": "3:1",
            "values": {"dominant": "3", "recessive": "1", "total": "4"},
            "source": "Classical Mendelian monohybrid ratio marker.",
        },
        {
            "id": "PATHWAY_SCOPE",
            "name": "Metabolic / pathogen pathways",
            "latex": "\\text{out of scope}",
            "source": "Detailed pathway engineering and pathogen work are Not computed.",
        },
    ],
    "earth_science": [
        {
            "id": "HYDROSTATIC",
            "name": "Hydrostatic pressure marker",
            "latex": "p=\\rho g h",
            "values": {"rho": "1000", "h": "10", "g": "980665/100000", "p_pa": "98066500/10"},
            "source": "Freshwater planning density 1000 kg/m³; g standard; p=ρgh instance.",
        },
    ],
    "astronomy": [
        {
            "id": "C_LIGHT",
            "name": "Speed of light (exact)",
            "latex": "c=299792458\\,\\mathrm{m/s}",
            "values": {"c_m_s": "299792458"},
            "source": "SI defining constant.",
        },
    ],
    "computing": [
        {
            "id": "BIT_ENTROPY_FAIR",
            "name": "Fair-coin Shannon entropy marker",
            "latex": "H=1\\,\\mathrm{bit}",
            "values": {"p": "1/2", "h_bits": "1"},
            "source": "H=-Σ p log2 p for fair coin = 1 bit.",
        },
    ],
    "materials": [
        {
            "id": "HOOKE",
            "name": "Hooke linear marker",
            "latex": "\\sigma=E\\varepsilon",
            "values": {"E": "200000", "eps": "1/1000", "sigma": "200"},
            "source": "Numeric instance E=200 GPa-scale units, ε=0.001 ⇒ σ=200 (consistent units).",
        },
    ],
    "economics": [
        {
            "id": "GDP_IDENTITY",
            "name": "Expenditure identity marker",
            "latex": "Y=C+I+G+NX",
            "values": {"C": "60", "I": "20", "G": "15", "NX": "5", "Y": "100"},
            "source": "National-accounts identity numeric instance.",
        },
        {
            "id": "CRF_MARKER",
            "name": "Capital recovery factor inputs",
            "latex": "CRF=i(1+i)^n/((1+i)^n-1)",
            "values": {"rate": "2/25", "years": "20"},
            "source": "Planning i=8%, n=20.",
        },
    ],
    "engineering_science": [
        {
            "id": "FOURIER_1D",
            "name": "1D conduction marker",
            "latex": "q=k\\Delta T/L",
            "values": {"k": "50", "dT": "100", "L": "2", "q": "2500"},
            "source": "Numeric instance q=kΔT/L.",
        },
    ],
}


def identities_for(formulas: list[dict]) -> list[dict]:
    ids = {f["id"] for f in formulas}
    out = []
    if "UNIT_ENERGY" in ids:
        out.append({"name": "kwh_3_6_mj", "lhs": "UNIT_ENERGY.gj_per_kwh", "rhs": "9/2500"})
    if "UNIT_LENGTH" in ids:
        out.append({"name": "inch_25_4", "lhs": "UNIT_LENGTH.mm_per_inch", "rhs": "254/10"})
    if "PHYS_CONST" in ids:
        out.append({"name": "pi_355_113", "lhs": "PHYS_CONST.pi", "rhs": "355/113"})
    if "PYTHAGORAS" in ids:
        out.append({"name": "triple_3_4_5", "lhs": "PYTHAGORAS.a*PYTHAGORAS.a+PYTHAGORAS.b*PYTHAGORAS.b", "rhs": "PYTHAGORAS.c*PYTHAGORAS.c"})
    if "NEWTON_II" in ids:
        out.append({"name": "f_eq_ma", "lhs": "NEWTON_II.F", "rhs": "NEWTON_II.m*NEWTON_II.a"})
    if "MENDEL_MONOHYBRID" in ids:
        out.append({"name": "mendel_sum", "lhs": "MENDEL_MONOHYBRID.dominant+MENDEL_MONOHYBRID.recessive", "rhs": "MENDEL_MONOHYBRID.total"})
    if "GDP_IDENTITY" in ids:
        out.append({"name": "y_equals_sum", "lhs": "GDP_IDENTITY.Y", "rhs": "GDP_IDENTITY.C+GDP_IDENTITY.I+GDP_IDENTITY.G+GDP_IDENTITY.NX"})
    if "HOOKE" in ids:
        out.append({"name": "hooke_instance", "lhs": "HOOKE.sigma", "rhs": "HOOKE.E*HOOKE.eps"})
    if "FOURIER_1D" in ids:
        out.append({"name": "fourier_instance", "lhs": "FOURIER_1D.q", "rhs": "FOURIER_1D.k*FOURIER_1D.dT/FOURIER_1D.L"})
    if "C_LIGHT" in ids:
        out.append({"name": "c_exact", "lhs": "C_LIGHT.c_m_s", "rhs": "299792458"})
    if "SI_DEFINING" in ids:
        out.append({"name": "c_si", "lhs": "SI_DEFINING.c_m_s", "rhs": "299792458"})
    if "BIT_ENTROPY_FAIR" in ids:
        out.append({"name": "fair_coin_p", "lhs": "BIT_ENTROPY_FAIR.p", "rhs": "1/2"})
    if "CRF_MARKER" in ids:
        out.append({"name": "rate_8pct", "lhs": "CRF_MARKER.rate", "rhs": "2/25"})
    if "BINOMIAL_SQUARE" in ids:
        out.append({"name": "seven_squared", "lhs": "BINOMIAL_SQUARE.lhs", "rhs": "(BINOMIAL_SQUARE.a+BINOMIAL_SQUARE.b)*(BINOMIAL_SQUARE.a+BINOMIAL_SQUARE.b)"})
    return out


def make_pack(field_id: str, field_title: str, sub: dict) -> dict:
    formulas = [
        {
            "id": "SUBJECT_SCOPE",
            "name": "Subject pack scope",
            "latex": "\\text{science subject library}",
            "variables": {"hint": sub.get("hint", ""), "field": field_id},
            "source": (
                f"S-wind subject pack '{sub['title']}' under field '{field_title}'. "
                "Separate from industry sectors/. Exact identities and SI markers only."
            ),
        },
        deepcopy(SI_ENERGY),
        deepcopy(SI_LENGTH),
        deepcopy(PHYS_G_PI),
    ]
    for extra in FIELD_EXTRAS.get(field_id, []):
        formulas.append(deepcopy(extra))
    formulas.append(
        {
            "id": "EXPERIMENT_SCOPE",
            "name": "Laboratory / field campaign execution",
            "latex": "\\text{Not computed}",
            "source": "Physical experiments, clinical protocols, and field campaigns are Not computed.",
        }
    )
    # dedupe
    seen = set()
    uniq = []
    for f in formulas:
        if f["id"] in seen:
            continue
        seen.add(f["id"])
        uniq.append(f)
    return {
        "domain": sub["title"],
        "kind": "subject",
        "status": "basic",
        "field": field_id,
        "subject_id": sub["id"],
        "hint": sub.get("hint", ""),
        "identities": identities_for(uniq),
        "formulas": uniq,
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--dry-run", action="store_true")
    args = ap.parse_args()
    tax = json.loads(TAX.read_text(encoding="utf-8"))
    paths = []
    list_lines = [
        "# S-wind science subjects (separate from industry)",
        "",
        "| Field | Subject id | Title |",
        "|---|---|---|",
    ]
    for field in tax["fields"]:
        for sub in field["subjects"]:
            pack = make_pack(field["id"], field["title"], sub)
            rel = Path("knowledge_base") / "subjects" / field["id"] / f"{sub['id']}.json"
            if not args.dry_run:
                path = ROOT / rel
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(json.dumps(pack, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
            paths.append(rel.as_posix())
            list_lines.append(f"| {field['id']} | {sub['id']} | {sub['title']} |")

    list_lines.extend(
        [
            "",
            f"Total subjects: **{len(paths)}**",
            "",
            "Industry packs live under `knowledge_base/sectors/` and `knowledge_base/taxonomy.json` — do not mix.",
            "",
        ]
    )
    index = {
        "version": tax.get("version", 1),
        "kind": "subjects",
        "count": len(paths),
        "paths": paths,
        "fields": [
            {"id": f["id"], "title": f["title"], "n": len(f["subjects"])} for f in tax["fields"]
        ],
    }
    if not args.dry_run:
        (OUT / "INDEX.json").write_text(json.dumps(index, indent=2) + "\n", encoding="utf-8")
        (OUT / "LIST.md").write_text("\n".join(list_lines) + "\n", encoding="utf-8")
    print(f"subjects: {len(paths)} fields: {len(tax['fields'])}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
