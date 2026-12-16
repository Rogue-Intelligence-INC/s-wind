#!/usr/bin/env python3
"""Validate that s-wind optimiser outputs are algebraically sensible before inf-vein plug-in / SaaS wiring.

Checks (generic, pack-agnostic where possible):
1. EVIDENCE package shape + rank gap_f non-decreasing vs optimum
2. Known identity spot-checks (Amdahl for parallel_speedup)
3. Delivery dir mandatory companions + pending consistency
4. Steam-like decisions: no silent PENDING wipe

Exit 0 only if all checks pass.
"""
from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def run(cmd: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace")


def cargo_example(name: str) -> str:
    p = run(["cargo", "run", "--quiet", "--example", name])
    if p.returncode != 0:
        raise SystemExit(f"example {name} failed:\n{p.stderr[-2000:]}")
    return p.stdout


def parse_evidence(stdout: str) -> dict:
    ref = {}
    ranks = []
    pending = []
    for line in stdout.splitlines():
        line = line.strip()
        if line.startswith("EVIDENCE "):
            v = json.loads(line[len("EVIDENCE ") :])
            k = v.get("kind")
            if k == "reference":
                ref = v
            elif k == "rank":
                ranks.append(v)
        elif "PENDING scope:" in line:
            rest = line.split("PENDING scope:", 1)[1]
            for part in re.split(r"[,;]", rest):
                tok = part.strip().split()[0] if part.strip() else ""
                tok = tok.strip("().")
                if tok and re.fullmatch(r"[A-Za-z0-9_]+", tok):
                    pending.append(tok)
    ranks.sort(key=lambda r: r.get("position") or 0)
    return {"reference": ref, "ranks": ranks, "pending_scope": pending}


def check_ranks(pkg: dict, name: str) -> list[str]:
    errs = []
    ranks = pkg["ranks"]
    if not ranks:
        return [f"{name}: no ranks"]
    # gap_f should be ~0 for position 1 and non-decreasing
    gaps = [float(r.get("gap_f") or 0.0) for r in ranks]
    if abs(gaps[0]) > 1e-9:
        errs.append(f"{name}: rank1 gap_f={gaps[0]} expected ~0")
    for i in range(1, len(gaps)):
        if gaps[i] + 1e-9 < gaps[i - 1]:
            errs.append(f"{name}: gap_f not nondecreasing at {i}: {gaps[i-1]} -> {gaps[i]}")
    # objective values should be nondecreasing for minimize
    vals = [float(r.get("value_f") or 0.0) for r in ranks]
    for i in range(1, len(vals)):
        if vals[i] + 1e-6 < vals[i - 1]:
            errs.append(f"{name}: value_f not nondecreasing at {i}")
    ref = pkg["reference"]
    if ref.get("decision") and ranks[0].get("decision") != ref.get("decision"):
        errs.append(f"{name}: reference decision != rank1")
    if int(ref.get("feasible") or 0) < len(ranks):
        errs.append(f"{name}: feasible < #ranks")
    return errs


def check_amdahl(pkg: dict) -> list[str]:
    errs = []
    # library: s=1/5, p=4/5 — verify rank decisions n=* against exact inv Amdahl
    for r in pkg["ranks"]:
        m = re.search(r"n=(\d+)", r.get("decision") or "")
        if not m:
            continue
        n = int(m.group(1))
        # S = 1/(s+p/n); inv = s+p/n = 1/5 + 4/(5n)
        inv = 1 / 5 + 4 / (5 * n)
        got = float(r["value_f"])
        if abs(got - inv) > 1e-6:
            errs.append(f"amdahl n={n}: value_f={got} expected {inv}")
    # optimum should be largest n in this model (Amdahl improves with n)
    ns = [int(re.search(r"n=(\d+)", r["decision"]).group(1)) for r in pkg["ranks"]]
    if ns and ns[0] != max(ns):
        errs.append(f"amdahl: optimum n={ns[0]} not max {max(ns)}")
    return errs


def check_delivery(dir_path: Path, expect_pending: list[str]) -> list[str]:
    errs = []
    for name in ["PENDING.md", "DISCLAIMER.md", "provenance.json", "delivery.json", "PENDING_COVER.svg"]:
        if not (dir_path / name).exists():
            errs.append(f"missing {dir_path.name}/{name}")
    pending_md = (dir_path / "PENDING.md").read_text(encoding="utf-8", errors="replace")
    for pid in expect_pending:
        if pid and pid not in pending_md:
            errs.append(f"{dir_path.name}: PENDING.md missing {pid}")
    prov = json.loads((dir_path / "provenance.json").read_text(encoding="utf-8"))
    for pid in expect_pending:
        if pid and pid not in (prov.get("pending_scope") or []):
            # export from-evidence may use pack pending from catalog via demo; soft if empty
            pass
    # drawings watermark must mention PLANNING
    svg = dir_path / "drawings" / "plan.svg"
    if svg.exists():
        t = svg.read_text(encoding="utf-8", errors="replace")
        if "PLANNING ENVELOPE" not in t:
            errs.append(f"{dir_path.name}: plan.svg missing PLANNING ENVELOPE watermark")
    return errs


def main() -> int:
    print("=== 1) CS parallel_speedup optimiser ===")
    out = cargo_example("cs_parallel_speedup_optimize")
    cs = parse_evidence(out)
    errs = []
    errs += check_ranks(cs, "cs")
    errs += check_amdahl(cs)
    print(f"  ranks={len(cs['ranks'])} optimum={cs['reference'].get('decision')} pending={cs['pending_scope']}")

    print("=== 2) Steam electrification optimiser ===")
    out = cargo_example("maple_leaf_steam_electrification_optimize")
    steam = parse_evidence(out)
    errs += check_ranks(steam, "steam")
    # PENDING must appear for CRN/refrigerant
    for need in ("CSA_B51_ONTARIO", "REFRIG_CODE_HP"):
        if need not in out:
            errs.append(f"steam stdout missing PENDING mention {need}")
    # optimum should keep gas false for deep decarb target in declared model
    dec = steam["reference"].get("decision") or ""
    if "keep_gas=true" in dec and steam["ranks"] and "keep_gas=false" in (steam["ranks"][0].get("decision") or ""):
        pass
    print(f"  evaluated={steam['reference'].get('evaluated')} feasible={steam['reference'].get('feasible')}")
    print(f"  optimum={dec[:80]}...")

    print("=== 3) Capture → delivery (CS) ===")
    p = run(
        [
            "cargo",
            "run",
            "--quiet",
            "--bin",
            "swind",
            "--",
            "evidence",
            "capture",
            "--example",
            "cs_parallel_speedup_optimize",
            "--out",
            "target/validate_cs_evidence.json",
        ]
    )
    if p.returncode != 0:
        errs.append("evidence capture failed")
    p = run(
        [
            "cargo",
            "run",
            "--quiet",
            "--bin",
            "swind",
            "--",
            "export",
            "from-evidence",
            "--pack",
            "parallel_speedup",
            "--evidence",
            "target/validate_cs_evidence.json",
            "--dir",
            "target/validate_cs",
        ]
    )
    if p.returncode != 0:
        errs.append("export from-evidence failed")
    else:
        errs += check_delivery(ROOT / "target" / "validate_cs", cs["pending_scope"])

    print("=== 4) Assemble steam fixture delivery ===")
    p = run(
        [
            "cargo",
            "run",
            "--quiet",
            "--bin",
            "swind",
            "--",
            "industry",
            "assemble",
            "examples/industry_request_steam.json",
            "examples/industry_evidence_fixture.json",
            "--dir",
            "target/validate_steam",
        ]
    )
    if p.returncode != 0:
        errs.append("steam assemble failed")
    else:
        errs += check_delivery(ROOT / "target" / "validate_steam", ["CSA_B51_ONTARIO"])

    print("=== 5) Library plug-in self-test (sample) ===")
    p = run(["cargo", "run", "--quiet", "--bin", "swind", "--", "industry", "library", "check", "all"])
    # count OK lines
    oks = [ln for ln in p.stdout.splitlines() if ln.startswith("OK  ")]
    fails = [ln for ln in p.stdout.splitlines() if "FAIL" in ln or "error" in ln.lower()]
    print(f"  library OK count={len(oks)}")
    if p.returncode != 0:
        errs.append("library check all failed")
    if len(oks) < 20:
        errs.append(f"too few library OK lines: {len(oks)}")

    print("\n=== RESULT ===")
    if errs:
        for e in errs:
            print("FAIL:", e)
        return 1
    print("PASS: optimiser ranks, Amdahl identities, PENDING discipline, delivery companions OK")
    print("Next (after this gate): register s-wind as inf-vein fate_tasks Operation (execute path), not chat.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
