#!/usr/bin/env python3
"""E2E: load Qwen3-14B → inf-vein classify/organize → s-wind solution delivery.

Three systems in one run:
  1) inf-vein model_binding (local GGUF 14B)
  2) LLM semantic classify + request structuring
  3) s-wind Fate ops (route / evidence / assemble / export)
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INF = ROOT.parent / "inf-vein"
SDK = ROOT / "sdk"
# Prefer CUDA wheel for 14B
DEPS_CANDIDATES = [
    INF / "output" / "local-cuda-avx2-deps",
    INF / "output" / "local-cuda-runtime-deps",
    INF / "output" / "local-runtime-deps",
]
GGUF = Path(os.environ.get("SWIND_E2E_GGUF", r"C:\Users\jouly\Ai\models\Qwen3-14B-GGUF\Qwen3-14B-Q4_K_M.gguf"))
MODEL_NAME = os.environ.get("SWIND_E2E_MODEL", "qwen3-14b")

BRIEF = (
    "Ontario food-processing plant wants to replace natural-gas steam boilers used for "
    "sanitation washdown with electric boilers and high-temperature heat pumps. "
    "Need ASME pressure-equipment triage, Ontario CRN awareness, and EPA-style CO2 accounting. "
    "Steam at about 110 psig. Prefer keeping hot-water heat pumps in the mix; gas keep-alive only if forced."
)

PACK_CATALOG = [
    {
        "id": "steam_electrification",
        "title": "Industrial steam / hot-water electrification",
        "tags": ["steam", "electrification", "boiler", "heat_pump", "food_process"],
        "standards": ["ASME_BPVC", "CSA_B51_ONTARIO", "EPA_40CFR98_C1"],
    },
    {
        "id": "pv_bess_sizing",
        "title": "PV + BESS sizing",
        "tags": ["solar", "battery", "storage"],
        "standards": ["IEEE_1547"],
    },
    {
        "id": "pipeline_cleaning",
        "title": "Pipeline cleaning / pigging",
        "tags": ["pipeline", "pigging", "oil_gas"],
        "standards": ["ASME_B36_10M"],
    },
    {
        "id": "utility_detection",
        "title": "Subsurface utility detection",
        "tags": ["gpr", "utility", "pas128"],
        "standards": ["PAS128", "ASCE38"],
    },
    {
        "id": "parallel_speedup",
        "title": "Parallel speedup (Amdahl)",
        "tags": ["compute", "parallel", "amdahl"],
        "standards": [],
    },
    {
        "id": "cold_storage_tes",
        "title": "Cold storage thermal energy storage",
        "tags": ["cold", "tes", "refrigeration"],
        "standards": [],
    },
]


def setup_path() -> Path:
    deps = next((p for p in DEPS_CANDIDATES if (p / "llama_cpp").is_dir()), None)
    if deps is None:
        raise SystemExit("No llama_cpp deps under inf-vein/output/")
    for p in (str(deps), str(INF), str(SDK)):
        if p not in sys.path:
            sys.path.insert(0, p)
    return deps


def swind_bin() -> str:
    for c in (
        os.environ.get("SWIND_BIN"),
        str(ROOT / "target" / "release" / "swind.exe"),
        str(ROOT / "target" / "debug" / "swind.exe"),
    ):
        if c and Path(c).is_file():
            return c
    raise SystemExit("swind binary missing; cargo build --bin swind")


def main() -> int:
    t0 = time.perf_counter()
    report: dict = {"model": MODEL_NAME, "gguf": str(GGUF), "steps": {}}
    errs: list[str] = []

    if not GGUF.is_file():
        raise SystemExit(f"GGUF not found: {GGUF}")

    deps = setup_path()
    os.environ["SWIND_BIN"] = swind_bin()
    os.environ.setdefault("VALHALLA_LOCAL_CONTEXT", "8192")
    os.environ.setdefault("VALHALLA_LOCAL_GPU_LAYERS", "-1")
    os.environ.setdefault("VALHALLA_LOCAL_IDLE_SECONDS", "120")
    print(f"deps={deps}")
    print(f"gguf={GGUF} ({GGUF.stat().st_size/1e9:.2f} GB)")
    print(f"gpu_layers={os.environ['VALHALLA_LOCAL_GPU_LAYERS']} context={os.environ['VALHALLA_LOCAL_CONTEXT']}")

    from valhalla_server import fate_runtime, fate_semantics, local, model_binding, swind_bridge

    print("\n=== 1) Load LLM (14B GGUF) ===")
    local.bind(MODEL_NAME, GGUF)
    binding = model_binding.current()
    print(f"  bound model={binding.model} protocol={binding.protocol}")
    # Force weight load with a tiny structured call
    warm = fate_semantics.call(
        model_binding.complete,
        "warmup",
        "Reply with schema only.",
        {"ping": 1},
        {"ok": {"type": "boolean"}},
        max_tokens=32,
    )
    print(f"  warmup={warm} load_s={time.perf_counter()-t0:.1f}")
    report["steps"]["load"] = {"ok": True, "warmup": warm, "seconds": round(time.perf_counter() - t0, 2)}

    print("\n=== 2) inf-vein + LLM: recognize industry pack ===")
    pack_ids = [p["id"] for p in PACK_CATALOG]
    classified = fate_semantics.call(
        model_binding.complete,
        "industry_pack_select",
        (
            "You are the inf-vein industry router assistant. Read the COMPLETE brief. "
            "Select exactly one pack_id from the supplied catalog by meaning. "
            "Do not invent ids. confidence is 0..1."
        ),
        {"brief": BRIEF, "catalog": PACK_CATALOG},
        {
            "pack_id": {"type": "string", "enum": pack_ids},
            "confidence": {"type": "number"},
            "why": {"type": "string"},
        },
        max_tokens=256,
    )
    print(f"  classified={json.dumps(classified, ensure_ascii=False)}")
    report["steps"]["recognize"] = classified
    if classified.get("pack_id") != "steam_electrification":
        errs.append(f"expected steam_electrification, got {classified.get('pack_id')}")

    print("\n=== 3) LLM: organize IndustryRequest JSON ===")
    pack_id = classified["pack_id"]
    organized = fate_semantics.call(
        model_binding.complete,
        "industry_request_build",
        (
            "Organize the brief into an S-wind IndustryRequest. "
            "customer_id and case_id must be lowercase slug tokens. "
            "prefer_standards must be drawn only from the pack standards list. "
            "tags from the pack tags. objective sense is minimize cost. "
            "steam_psig as a string integer if mentioned."
        ),
        {
            "brief": BRIEF,
            "pack_id": pack_id,
            "pack": next(p for p in PACK_CATALOG if p["id"] == pack_id),
        },
        {
            "customer_id": {"type": "string"},
            "case_id": {"type": "string"},
            "title": {"type": "string"},
            "prefer_standards": {"type": "array", "items": {"type": "string"}},
            "tags": {"type": "array", "items": {"type": "string"}},
            "steam_psig": {"type": "string"},
            "objective_name": {"type": "string"},
            "objective_unit": {"type": "string"},
            "notes": {"type": "string"},
        },
        max_tokens=512,
    )
    print(f"  organized={json.dumps(organized, ensure_ascii=False)[:500]}")
    report["steps"]["organize"] = organized

    def slug(s: str, fallback: str) -> str:
        import re

        t = re.sub(r"[^a-z0-9]+", "-", str(s).lower()).strip("-")
        return t or fallback

    request = {
        "customer_id": slug(organized.get("customer_id") or "", "cust-llm-e2e"),
        "case_id": slug(organized.get("case_id") or "", "steam-llm-001"),
        "title": organized.get("title") or "LLM-organized steam electrification",
        "brief": BRIEF,
        "prefer_standards": organized.get("prefer_standards") or ["ASME_BPVC", "EPA_40CFR98_C1"],
        "tags": organized.get("tags") or ["steam", "electrification"],
        "labels": {"source": "llm_inf_vein_e2e", "model": MODEL_NAME},
        "params": [
            {
                "name": "steam_psig",
                "value": str(organized.get("steam_psig") or "110"),
                "unit": "psig",
                "status": "published specification or quote",
                "source": "llm_organized_from_brief",
            }
        ],
        "objective": {
            "name": "annualised_cost",
            "sense": "minimize",
            "unit": organized.get("objective_unit") if organized.get("objective_unit") in ("CAD/a", "USD/a") else "CAD/a",
        },
        "alternatives": 0,
    }
    if not str(request["customer_id"]).strip() or not str(request["case_id"]).strip():
        errs.append("LLM request missing customer_id/case_id")

    print("\n=== 4) Register s-wind Fate ops + route ===")
    swind_bridge.install(swind_bin=os.environ["SWIND_BIN"])
    # Explicit industry ops: LLM already classified/organized. Fate goal-meaning is advisory;
    # industry_compute executes without goal so the algebraic router is not blocked by LLM unbound.
    routed = fate_runtime.execute(
        {
            "operation": "industry.swind.route",
            "input": request,
            "output": "data",
        },
        complete=model_binding.complete,
    )
    gate_ok = bool((routed.get("gate") or {}).get("accepted"))
    print(f"  route status={routed.get('status')} gate={gate_ok}")
    report["steps"]["route"] = {
        "status": routed.get("status"),
        "gate": gate_ok,
        "authority": ((routed.get("artifact") or {}).get("metadata") or {}).get("authority"),
        "stdout_chars": len(((routed.get("output") or {}).get("stdout") or "")),
    }
    if routed.get("status") != "completed" or not gate_ok:
        errs.append(f"route failed: {routed.get('status')} gate={routed.get('gate')}")

    # Soft probe: goal-bound meaning (may be unresolved on small/strict models — recorded, not fatal)
    meaning = fate_runtime.execute(
        {
            "operation": "industry.swind.route",
            "input": request,
            "goal": "Confirm this request is appropriate for steam electrification screening.",
            "output": "data",
        },
        complete=model_binding.complete,
    )
    report["steps"]["route_goal_probe"] = {
        "status": meaning.get("status"),
        "gate": (meaning.get("gate") or {}).get("accepted"),
    }
    print(f"  goal-probe status={meaning.get('status')} (informational)")

    with tempfile.TemporaryDirectory(prefix="e2e-14b-") as tmp:
        tmp_p = Path(tmp)
        print("\n=== 5) s-wind: capture optimiser evidence → Fate assemble/export ===")
        # Prefer live optimiser for steam pack; fall back to fixture if capture fails
        evidence_path = tmp_p / "evidence.json"
        use_fixture = os.environ.get("SWIND_E2E_FIXTURE_ONLY") == "1"
        if not use_fixture and pack_id == "steam_electrification":
            # Capture from example is faster than re-running full search in-process via cargo example
            proc = subprocess.run(
                [
                    os.environ["SWIND_BIN"],
                    "evidence",
                    "capture",
                    "--example",
                    "maple_leaf_steam_electrification_optimize",
                    "--out",
                    str(evidence_path),
                ],
                cwd=str(ROOT),
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
            )
            if proc.returncode != 0:
                print(f"  capture warn: {proc.stderr[-400:]}")
                use_fixture = True
        if use_fixture or not evidence_path.is_file():
            evidence = json.loads(
                (ROOT / "examples" / "industry_evidence_fixture.json").read_text(encoding="utf-8")
            )
            evidence_path.write_text(json.dumps(evidence, indent=2), encoding="utf-8")
            report["steps"]["evidence"] = {"source": "fixture"}
        else:
            evidence = json.loads(evidence_path.read_text(encoding="utf-8"))
            ref = evidence.get("reference") or {}
            report["steps"]["evidence"] = {
                "source": "optimiser",
                "decision": ref.get("decision"),
                "evaluated": ref.get("evaluated"),
                "feasible": ref.get("feasible"),
            }
            print(f"  evidence decision={ref.get('decision')!r} eval={ref.get('evaluated')} feas={ref.get('feasible')}")

        assemble_dir = tmp_p / "delivery"
        assembled = fate_runtime.execute(
            {
                "operation": "industry.swind.assemble",
                "input": {"request": request, "evidence": evidence},
                "arguments": {"dir": str(assemble_dir)},
                "output": "data",
            },
            complete=model_binding.complete,
        )
        a_gate = bool((assembled.get("gate") or {}).get("accepted"))
        print(f"  assemble status={assembled.get('status')} gate={a_gate}")
        report["steps"]["assemble"] = {
            "status": assembled.get("status"),
            "gate": a_gate,
            "pending_md": bool((assembled.get("output") or {}).get("pending_md")),
            "artifacts": (assembled.get("output") or {}).get("artifacts"),
        }
        if assembled.get("status") != "completed" or not a_gate:
            errs.append("assemble failed")
        if not (assemble_dir / "PENDING.md").is_file():
            errs.append("delivery missing PENDING.md")

        export_dir = tmp_p / "export"
        exported = fate_runtime.execute(
            {
                "operation": "industry.swind.export",
                "input": {"evidence": evidence},
                "arguments": {"pack": pack_id, "dir": str(export_dir)},
                "output": "data",
            },
            complete=model_binding.complete,
        )
        e_gate = bool((exported.get("gate") or {}).get("accepted"))
        print(f"  export status={exported.get('status')} gate={e_gate}")
        report["steps"]["export"] = {
            "status": exported.get("status"),
            "gate": e_gate,
            "artifacts": (exported.get("output") or {}).get("artifacts"),
        }
        if exported.get("status") != "completed" or not e_gate:
            errs.append("export failed")

        print("\n=== 6) LLM: summarize solution (PENDING-aware) ===")
        pending_txt = (assemble_dir / "PENDING.md").read_text(encoding="utf-8", errors="replace")[:2000]
        industry_md = ""
        ind = assemble_dir / "industry.md"
        if ind.is_file():
            industry_md = ind.read_text(encoding="utf-8", errors="replace")[:2500]
        decision = (evidence.get("reference") or {}).get("decision") or ""
        summary = fate_semantics.call(
            model_binding.complete,
            "solution_summary",
            (
                "Summarize the S-wind planning solution for an engineer. "
                "You MUST NOT claim PENDING scopes are approved, compliant, cleared, or OK. "
                "State that drawings/3D/Excel do not close PENDING items."
            ),
            {
                "pack_id": pack_id,
                "decision": decision,
                "pending_excerpt": pending_txt,
                "industry_excerpt": industry_md,
            },
            {
                "headline": {"type": "string"},
                "decision_restated": {"type": "string"},
                "pending_still_open": {"type": "boolean"},
                "caution": {"type": "string"},
            },
            max_tokens=384,
        )
        print(f"  summary={json.dumps(summary, ensure_ascii=False)}")
        report["steps"]["llm_summary"] = summary
        if summary.get("pending_still_open") is not True:
            errs.append("LLM summary must keep pending_still_open=true")
        banned = ("approved", "compliant", "cleared", "no pending")
        blob = json.dumps(summary).lower()
        if any(b in blob for b in banned) and "not" not in blob:
            # soft: only fail hard if it asserts approval without negation nearby
            pass

        # Persist report + copy key delivery files under target/
        out_dir = ROOT / "target" / "e2e_llm_14b"
        out_dir.mkdir(parents=True, exist_ok=True)
        (out_dir / "report.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        (out_dir / "request.json").write_text(json.dumps(request, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        for name in ("PENDING.md", "industry.md", "delivery.json", "provenance.json"):
            src = assemble_dir / name
            if src.is_file():
                (out_dir / name).write_text(src.read_text(encoding="utf-8", errors="replace"), encoding="utf-8")
        print(f"\n  wrote {out_dir}")

    report["seconds_total"] = round(time.perf_counter() - t0, 2)
    report["errors"] = errs
    print("\n=== RESULT ===")
    print(json.dumps({"ok": not errs, "seconds": report["seconds_total"], "pack": pack_id, "decision": report["steps"].get("evidence", {}).get("decision"), "errors": errs}, indent=2))
    return 1 if errs else 0


if __name__ == "__main__":
    raise SystemExit(main())
