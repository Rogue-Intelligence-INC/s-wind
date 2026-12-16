#!/usr/bin/env python3
"""Analyze knowledge_base outputs: taxonomy, sectors, compute packs, checkability."""

from __future__ import annotations

import json
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
KB = ROOT / "knowledge_base"


def load_json(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def formula_stats(doc: dict) -> dict:
    formulas = doc.get("formulas") or []
    n_vals = 0
    n_nc = 0
    for f in formulas:
        vals = f.get("values") or {}
        n_vals += len(vals)
        src = f.get("source") or ""
        if "Not computed" in src or "not computed" in src:
            n_nc += 1
    return {
        "formulas": len(formulas),
        "values": n_vals,
        "identities": len(doc.get("identities") or []),
        "not_computed": n_nc,
        "status": doc.get("status", "compute" if n_vals else "reference"),
        "sector": doc.get("sector"),
        "industry_id": doc.get("industry_id"),
        "standards": len(doc.get("standards_anchor") or []),
    }


def main() -> int:
    tax = load_json(KB / "taxonomy.json")
    rows = []
    by_sector: dict[str, list] = defaultdict(list)

    for path in sorted(KB.rglob("*.json")):
        if path.name in {"taxonomy.json", "INDEX.json"}:
            continue
        if "sectors" in path.parts and path.name == "INDEX.json":
            continue
        rel = path.relative_to(ROOT).as_posix()
        try:
            doc = load_json(path)
        except Exception as e:
            rows.append({"path": rel, "error": str(e)})
            continue
        if "formulas" not in doc:
            continue
        st = formula_stats(doc)
        st["path"] = rel
        rows.append(st)
        if st.get("sector"):
            by_sector[st["sector"]].append(st)

    basic = [r for r in rows if r.get("status") == "basic"]
    compute_eng = [
        r
        for r in rows
        if r.get("status") != "basic"
        and r.get("values", 0) > 0
        and "/sectors/" not in r["path"]
    ]
    reference = [r for r in rows if r.get("values", 0) == 0 and r.get("status") != "basic"]

    print("=== S-wind knowledge_base analysis ===")
    print(f"taxonomy industries: {len(tax['industries'])} (version {tax.get('version')})")
    print(f"JSON packs with formulas: {len(rows)}")
    print(f"  basic (sectors/*):     {len(basic)}")
    print(f"  compute (non-sector):  {len(compute_eng)}")
    print(f"  reference (0 values):  {len(reference)}")
    print()
    if basic:
        print(
            "basic averages — formulas={:.1f} values={:.1f} identities={:.1f} not_computed={:.1f} standards={:.1f}".format(
                sum(r["formulas"] for r in basic) / len(basic),
                sum(r["values"] for r in basic) / len(basic),
                sum(r["identities"] for r in basic) / len(basic),
                sum(r["not_computed"] for r in basic) / len(basic),
                sum(r["standards"] for r in basic) / len(basic),
            )
        )
    print()
    print("sectors (basic pack counts):")
    for sec, items in sorted(by_sector.items(), key=lambda kv: (-len(kv[1]), kv[0])):
        print(f"  {sec:16s} {len(items):3d}  values_sum={sum(i['values'] for i in items)}")
    print()
    print("compute packs (non-sector, values>0):")
    for r in sorted(compute_eng, key=lambda x: x["path"]):
        print(
            f"  {r['path']}  formulas={r['formulas']} values={r['values']} "
            f"identities={r['identities']} NC={r['not_computed']}"
        )

    # Run swind check and capture summary
    print()
    print("=== swind industry library check all ===")
    proc = subprocess.run(
        ["cargo", "run", "--quiet", "--bin", "swind", "--", "industry", "library", "check", "all"],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    lines = [ln for ln in (proc.stdout or "").splitlines() if ln.startswith("OK  ") or ln.startswith("library-check")]
    fails = [ln for ln in (proc.stderr or "").splitlines() if "FAILED" in ln or "error:" in ln.lower()]
    ok_lines = [ln for ln in lines if ln.startswith("OK  ")]
    print(f"check exit={proc.returncode} OK_lines={len(ok_lines)}")
    for ln in lines[-5:]:
        print(ln)
    if fails:
        print("stderr highlights:")
        for ln in fails[:20]:
            print(" ", ln)

    # Sample richness
    sample = KB / "sectors" / "process" / "process_piping_b31_3.json"
    if sample.exists():
        doc = load_json(sample)
        print()
        print("=== sample pack: process_piping_b31_3 ===")
        print(f"formulas={len(doc['formulas'])} identities={len(doc.get('identities') or [])}")
        print("formula ids:", ", ".join(f["id"] for f in doc["formulas"]))
        nc = [f["id"] for f in doc["formulas"] if "Not computed" in (f.get("source") or "")]
        print("not_computed ids:", ", ".join(nc) if nc else "—")

    out = {
        "taxonomy_industries": len(tax["industries"]),
        "basic_packs": len(basic),
        "compute_packs": len(compute_eng),
        "reference_packs": len(reference),
        "check_exit": proc.returncode,
        "check_ok": len(ok_lines),
        "by_sector": {k: len(v) for k, v in sorted(by_sector.items())},
    }
    out_path = KB / "sectors" / "ANALYSIS.json"
    out_path.write_text(json.dumps(out, indent=2) + "\n", encoding="utf-8")
    print()
    print(f"wrote {out_path.relative_to(ROOT).as_posix()}")
    return 0 if proc.returncode == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
