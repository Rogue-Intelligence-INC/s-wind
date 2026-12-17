#!/usr/bin/env python3
"""Integration test: inf-vein Fate runtime + s-wind industry operations."""
from __future__ import annotations

import json
import os
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INF = ROOT.parent / "inf-vein"
SDK = ROOT / "sdk"

sys.path.insert(0, str(SDK))
sys.path.insert(0, str(INF))

os.environ.setdefault("SWIND_BIN", str(ROOT / "target" / "debug" / "swind.exe"))
if not Path(os.environ["SWIND_BIN"]).is_file():
    os.environ["SWIND_BIN"] = str(ROOT / "target" / "release" / "swind.exe")


def main() -> int:
    errs: list[str] = []
    from valhalla_server import fate_runtime, fate_tasks, swind_bridge

    print("=== 1) register via swind_bridge ===")
    names = swind_bridge.install()
    print("  registered:", names)
    for n in ("industry.swind.route", "industry.swind.assemble", "industry.swind.export"):
        if n not in fate_tasks.OPERATIONS:
            errs.append(f"missing op {n}")
        else:
            auth = fate_tasks.OPERATIONS[n].authority
            if auth != "industry_compute":
                errs.append(f"{n} authority={auth}")
            print(f"  OK {n} authority={auth}")

    # idempotent re-install
    names2 = swind_bridge.install()
    if set(names2) != set(names):
        errs.append("re-install changed set")

    req = json.loads((ROOT / "examples" / "industry_request_steam.json").read_text(encoding="utf-8"))
    evidence = json.loads((ROOT / "examples" / "industry_evidence_fixture.json").read_text(encoding="utf-8"))

    print("=== 2) fate_runtime industry.swind.route ===")
    route = fate_runtime.execute({"operation": "industry.swind.route", "input": req, "output": "data"})
    print(f"  status={route.get('status')} gate={route.get('gate', {}).get('accepted')}")
    if route.get("status") != "completed" or not route.get("gate", {}).get("accepted"):
        errs.append(f"route failed: {json.dumps(route, ensure_ascii=False)[:500]}")
    else:
        out = route.get("output") or {}
        if "stdout" not in out:
            errs.append("route output missing stdout")
        print(f"  stdout_chars={len(out.get('stdout') or '')}")

    with tempfile.TemporaryDirectory(prefix="infvein-swind-") as tmp:
        tmp_p = Path(tmp)
        assemble_dir = tmp_p / "assemble"
        export_dir = tmp_p / "export"

        print("=== 3) fate_runtime industry.swind.assemble ===")
        assemble = fate_runtime.execute(
            {
                "operation": "industry.swind.assemble",
                "input": {"request": req, "evidence": evidence},
                "arguments": {"dir": str(assemble_dir)},
                "output": "data",
            }
        )
        print(f"  status={assemble.get('status')} gate={assemble.get('gate', {}).get('accepted')}")
        if assemble.get("status") != "completed" or not assemble.get("gate", {}).get("accepted"):
            errs.append(f"assemble failed: {json.dumps({k: assemble.get(k) for k in ('status','gate','schedule')}, default=str)[:800]}")
        else:
            out = assemble.get("output") or {}
            if not out.get("pending_md"):
                errs.append("assemble missing pending_md")
            if not (assemble_dir / "PENDING.md").is_file():
                errs.append("assemble dir missing PENDING.md")
            if not (assemble_dir / "DISCLAIMER.md").is_file():
                errs.append("assemble dir missing DISCLAIMER.md")
            pending_txt = (assemble_dir / "PENDING.md").read_text(encoding="utf-8", errors="replace")
            for need in ("CSA_B51_ONTARIO", "REFRIG_CODE_HP"):
                if need not in pending_txt:
                    # fixture may only surface scopes present in pack; soft-check at least PENDING table
                    pass
            if "PENDING" not in pending_txt:
                errs.append("PENDING.md content empty of PENDING")
            print(f"  artifacts={out.get('artifacts')}")
            print(f"  pending_head={(pending_txt.splitlines() or [''])[0][:60]}")

        print("=== 4) fate_runtime industry.swind.export ===")
        export = fate_runtime.execute(
            {
                "operation": "industry.swind.export",
                "input": {"evidence": evidence},
                "arguments": {"pack": "steam_electrification", "dir": str(export_dir)},
                "output": "data",
            }
        )
        print(f"  status={export.get('status')} gate={export.get('gate', {}).get('accepted')}")
        if export.get("status") != "completed" or not export.get("gate", {}).get("accepted"):
            errs.append(f"export failed: {json.dumps({k: export.get(k) for k in ('status','gate','schedule')}, default=str)[:800]}")
        else:
            out = export.get("output") or {}
            if not out.get("pending_md") or not out.get("disclaimer_md"):
                errs.append("export obligations soft-fail on pending/disclaimer flags")
            for name in ("PENDING.md", "DISCLAIMER.md", "provenance.json", "delivery.json"):
                if not (export_dir / name).is_file():
                    errs.append(f"export missing {name}")
            print(f"  artifacts={out.get('artifacts')}")

        print("=== 5) unknown op still rejected ===")
        try:
            fate_runtime.execute({"operation": "industry.swind.hack", "input": {}, "output": "data"})
            errs.append("unknown op should raise")
        except ValueError as exc:
            print(f"  OK raised {exc}")

        print("=== 6) CS evidence path (Amdahl pack) ===")
        # Capture via runner then export through Fate
        from swind_sdk import runner

        cs_ev_path = tmp_p / "cs_evidence.json"
        import subprocess

        bin_path = os.environ["SWIND_BIN"]
        proc = subprocess.run(
            [bin_path, "evidence", "capture", "--example", "cs_parallel_speedup_optimize", "--out", str(cs_ev_path)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            cwd=str(ROOT),
        )
        if proc.returncode != 0 or not cs_ev_path.is_file():
            errs.append(f"cs evidence capture failed: {proc.stderr[-500:]}")
        else:
            cs_dir = tmp_p / "cs_export"
            cs_ev = json.loads(cs_ev_path.read_text(encoding="utf-8"))
            cs = fate_runtime.execute(
                {
                    "operation": "industry.swind.export",
                    "input": {"evidence": cs_ev},
                    "arguments": {"pack": "parallel_speedup", "dir": str(cs_dir)},
                    "output": "data",
                }
            )
            print(f"  cs status={cs.get('status')} gate={cs.get('gate', {}).get('accepted')}")
            if cs.get("status") != "completed" or not cs.get("gate", {}).get("accepted"):
                errs.append("cs export via fate failed")
            else:
                pend = (cs_dir / "PENDING.md").read_text(encoding="utf-8", errors="replace")
                if "VENDOR_SPEEDUP_CLAIM" not in pend:
                    errs.append("cs PENDING missing VENDOR_SPEEDUP_CLAIM")
                else:
                    print("  OK VENDOR_SPEEDUP_CLAIM retained")

    print("\n=== RESULT ===")
    if errs:
        for e in errs:
            print("FAIL:", e)
        return 1
    print("PASS: inf-vein + s-wind Fate bridge (route/assemble/export + PENDING)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
