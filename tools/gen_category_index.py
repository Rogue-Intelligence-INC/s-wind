#!/usr/bin/env python3
"""Write INDEX.json + LIST.md for knowledge_base/{or,data,quality}/ from taxonomy.json."""

from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
KINDS = (
    "or",
    "data",
    "quality",
    "edu",
    "finance_ops",
    "reliability",
    "logistics_net",
    "design_doe",
    "climate_acct",
)


def main() -> int:
    for kind in KINDS:
        base = ROOT / "knowledge_base" / kind
        tax = json.loads((base / "taxonomy.json").read_text(encoding="utf-8"))
        paths = [p["path"] for p in tax["packs"]]
        index = {"version": tax.get("version", 1), "kind": kind, "count": len(paths), "paths": paths}
        (base / "INDEX.json").write_text(json.dumps(index, indent=2) + "\n", encoding="utf-8")
        lines = [
            f"# S-wind `{kind}` category (separate from industry / subjects / cs)",
            "",
            f"{tax.get('title', kind)}",
            "",
            "| Pack id | Title | Path |",
            "|---|---|---|",
        ]
        for p in tax["packs"]:
            lines.append(f"| {p['id']} | {p['title']} | `{p['path']}` |")
        lines += ["", f"Total: **{len(paths)}**", ""]
        (base / "LIST.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
        print(f"{kind}: {len(paths)} packs")

    # Master category map
    cats = [
        ("industry", "knowledge_base/sectors + engineering", "swind industry …", "Engineering / plant standards"),
        ("subjects", "knowledge_base/subjects", "swind subjects list|check", "Science & math subject markers"),
        ("cs", "knowledge_base/cs", "swind cs list|check", "CS systems discrete decisions"),
        ("or", "knowledge_base/or", "swind or list|check", "Operations research"),
        ("data", "knowledge_base/data", "swind data list|check", "Data & analytics planning"),
        ("quality", "knowledge_base/quality", "swind quality list|check", "SPC / quality planning"),
        ("edu", "knowledge_base/edu", "swind edu list|check", "Credits / timetable / sections"),
        ("finance_ops", "knowledge_base/finance_ops", "swind finance_ops list|check", "CRF / ratios / DSCR markers"),
        ("reliability", "knowledge_base/reliability", "swind reliability list|check", "RBD / MTBF markers (cert PENDING)"),
        ("logistics_net", "knowledge_base/logistics_net", "swind logistics_net list|check", "Hub-spoke / frequency / cross-dock"),
        ("design_doe", "knowledge_base/design_doe", "swind design_doe list|check", "Small 2^k DOE markers"),
        ("climate_acct", "knowledge_base/climate_acct", "swind climate_acct list|check", "Emission-factor identities"),
    ]
    md = [
        "# S-wind knowledge categories",
        "",
        "| Category | Path | CLI | Role |",
        "|---|---|---|---|",
    ]
    for c, path, cli, role in cats:
        md.append(f"| `{c}` | `{path}` | `{cli}` | {role} |")
    md += [
        "",
        "## Still open (optional later)",
        "",
        "| Category | Why it fits | Notes |",
        "|---|---|---|",
        "| `energy_markets` | TOU / block tariffs | Overlaps industry PV |",
        "| `linguistics` | Eval split ratios | Metrics only |",
        "",
        "Do **not** create categories for weapons, pathogen engineering, or explosive synthesis.",
        "",
    ]
    out = ROOT / "knowledge_base" / "CATEGORIES.md"
    out.write_text("\n".join(md) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(ROOT).as_posix()}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
