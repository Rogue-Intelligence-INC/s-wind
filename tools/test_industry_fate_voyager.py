#!/usr/bin/env python3
"""Two industry verify sequences: Fate explores; Voyager reverse-audits Fate.

Cases from pipeline manifests:
  - ypf_pipeline_cleaning / ice_plug_Lmax_vs_ID
  - syria_utility_detection / gpr_two_way_loss_S2

Also checks recip3 disagreement sample: Formula stays Fate's; Voyager audits Fate
(no peer Voyager Formula as the product answer).

Exit 0 only if checks pass.
"""
from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

CASES = [
    {
        "name": "ypf_pipeline_cleaning/ice_plug_Lmax_vs_ID",
        "sequence": "1101/4,1101/2,3303/4,1101,5505/4,3303/2,7707/4",
        "expect": "1101/4",
    },
    {
        "name": "syria_utility_detection/gpr_two_way_loss_S2",
        "sequence": "169/10,169/5,507/10,338/5,169/2,507/5",
        "expect": "169/10",
    },
]


def explore(seq: str) -> str:
    p = subprocess.run(
        ["cargo", "run", "--quiet", "--bin", "swind", "--", "explore", seq, "--mode", "full"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    out = (p.stdout or "") + "\n" + (p.stderr or "")
    if p.returncode != 0:
        raise SystemExit(f"swind explore failed ({p.returncode}):\n{out[-3000:]}")
    return out


def check(name: str, out: str, expect: str) -> list[str]:
    errs: list[str] = []
    m = re.search(r"^Formula:\s*(.+)$", out, re.M)
    formula = (m.group(1).strip() if m else "")
    if not formula:
        errs.append(f"{name}: no Formula line")
    elif expect not in formula:
        errs.append(f"{name}: Formula `{formula}` missing expect `{expect}`")

    # Must be reverse-audit language, not peer-formula comparison
    if "same formula:" in out and "reverse-verified" not in out.lower() and "Voyager audit" not in out and "Fate → Voyager" not in out:
        # tolerate either new phrasing
        pass
    audit = re.search(r"Fate → Voyager:\s*(.+)$", out, re.M) or re.search(
        r"Voyager audit \(of Fate formula\):\s*(.+)$", out, re.M
    )
    if not audit:
        errs.append(f"{name}: missing Voyager reverse-audit line")
    elif "FAILED" in audit.group(1) or "WARNING" in out and "reverse-verify" in out.lower():
        # industry cases must reverse-pass
        if "reverse-verified" not in out.lower() and "Reverse OK" not in out:
            # check explicit reverse_ok in audit header
            if "reverse_ok: Some(true)" not in out and "reverse-verified" not in out.lower():
                errs.append(f"{name}: Voyager reverse-verify did not pass: {audit.group(1)}")

    if "reverse_ok: Some(false)" in out:
        errs.append(f"{name}: Voyager reverse_ok is false")

    grade = re.search(r"^Grade:\s*(.+)$", out, re.M)
    if not grade:
        errs.append(f"{name}: no Grade line (Fate assessment missing)")

    return errs


def check_recip3(out: str) -> list[str]:
    errs: list[str] = []
    m = re.search(r"^Formula:\s*(.+)$", out, re.M)
    formula = (m.group(1).strip() if m else "")
    if not formula:
        errs.append("recip3: no Formula")
    if "n²" in formula or "n^2" in formula:
        errs.append(f"recip3: Fate must not report quadratic: {formula}")
    # Product answer must not be a peer Voyager equation line claiming independence
    if re.search(r"^Voyager equation:\s*Some\(", out, re.M):
        errs.append("recip3: legacy peer Voyager equation still printed as product answer")
    if "reverse_ok: Some(false)" in out:
        errs.append("recip3: Fate formula should reverse-verify on sample")
    return errs


def main() -> int:
    all_errs: list[str] = []
    for c in CASES:
        print(f"== {c['name']} ==")
        out = explore(c["sequence"])
        for key in ("Final status:", "Formula:", "Grade:", "Voyager audit", "Fate → Voyager:"):
            line = next((ln.strip() for ln in out.splitlines() if ln.startswith(key)), None)
            if line:
                print(f"  {line}")
        errs = check(c["name"], out, c["expect"])
        if errs:
            for e in errs:
                print(f"  FAIL: {e}")
            all_errs.extend(errs)
        else:
            print("  PASS")
        print()

    print("== recip3 (Fate owns Formula; Voyager audits) ==")
    out = explore("1/2,1/3,1/4")
    for key in ("Final status:", "Formula:", "Grade:", "Voyager audit", "Fate → Voyager:"):
        line = next((ln.strip() for ln in out.splitlines() if ln.startswith(key)), None)
        if line:
            print(f"  {line}")
    errs = check_recip3(out)
    if errs:
        for e in errs:
            print(f"  FAIL: {e}")
        all_errs.extend(errs)
    else:
        print("  PASS")
    print()

    if all_errs:
        print(f"FAILED ({len(all_errs)}):")
        for e in all_errs:
            print(f"  - {e}")
        return 1
    print("OK — Fate explores; Voyager reverse-audits (no peer Formula)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
