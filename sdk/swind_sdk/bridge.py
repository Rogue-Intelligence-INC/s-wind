"""Trusted Fate Operation registration for inf-vein (+ local valhalla_server).

HTTP callers may *name* these operations; they cannot register proof rules.
"""
from __future__ import annotations

import os
from pathlib import Path
from typing import Any

from . import runner

_REGISTERED: list[str] = []


def _tasks_module():
    # Prefer edition packages when present; fall back to gateway checkout.
    for name in (
        "inf_vein_experimental.tasks",
        "inf_vein_standard.tasks",
        "valhalla_server.fate_tasks",
    ):
        try:
            mod = __import__(name, fromlist=["register", "Operation", "OPERATIONS"])
            if hasattr(mod, "register") and hasattr(mod, "Operation"):
                return mod
        except Exception:
            continue
    raise ImportError(
        "No Fate tasks registry found. Install inf-vein edition or import valhalla_server.fate_tasks."
    )


def _binary_from_args(arguments: dict) -> str | None:
    return arguments.get("binary") or os.environ.get("SWIND_BIN")


def _assemble_produce(value, arguments, context):
    if not isinstance(value, dict):
        raise ValueError("swind_assemble_requires_object")
    request = value.get("request")
    evidence = value.get("evidence")
    if not isinstance(request, dict) or not isinstance(evidence, dict):
        raise ValueError("request_and_evidence_required")
    out = arguments.get("dir")
    delivery = Path(out) if out else None
    result = runner.assemble(request, evidence, out_dir=delivery, binary=_binary_from_args(arguments))
    return {"value": result, "paths": [[]]}


def _assemble_obligations(value, arguments, proposal, context):
    out = proposal.get("value") if isinstance(proposal, dict) else None
    ok_obj = isinstance(out, dict)
    pending_ok = True
    if ok_obj and out.get("delivery_dir"):
        pending_ok = bool(out.get("pending_md"))
    return {
        "json_object": ok_obj,
        "pending_page_present_when_dir": pending_ok,
    }


def _export_produce(value, arguments, context):
    if not isinstance(value, dict):
        raise ValueError("swind_export_requires_object")
    pack = arguments.get("pack") or value.get("pack")
    evidence = value.get("evidence") or value
    if not isinstance(pack, str) or not isinstance(evidence, dict):
        raise ValueError("pack_and_evidence_required")
    # If evidence nested under key, prefer it
    if "evidence" in value and isinstance(value["evidence"], dict):
        evidence = value["evidence"]
    out = arguments.get("dir")
    if not out:
        raise ValueError("dir_required")
    result = runner.export_from_evidence(
        pack,
        evidence,
        out_dir=Path(out),
        channels=arguments.get("channels"),
        binary=_binary_from_args(arguments),
    )
    return {"value": result, "paths": [[]]}


def _export_obligations(value, arguments, proposal, context):
    out = proposal.get("value") if isinstance(proposal, dict) else None
    return {
        "json_object": isinstance(out, dict),
        "pending_md": bool(isinstance(out, dict) and out.get("pending_md")),
        "disclaimer_md": bool(isinstance(out, dict) and out.get("disclaimer_md")),
    }


def _route_produce(value, arguments, context):
    if not isinstance(value, dict):
        raise ValueError("swind_route_requires_object")
    request = value.get("request") if isinstance(value.get("request"), dict) else value
    result = runner.route(request, binary=_binary_from_args(arguments))
    return {"value": result, "paths": [[]]}


def _route_obligations(value, arguments, proposal, context):
    out = proposal.get("value") if isinstance(proposal, dict) else None
    return {"json_object": isinstance(out, dict), "has_stdout": bool(isinstance(out, dict) and "stdout" in out)}


def _explore_produce(value, arguments, context):
    if isinstance(value, dict):
        sequence = value.get("sequence") or arguments.get("sequence")
        mode = value.get("mode") or arguments.get("mode") or "full"
        save_pending = bool(value.get("save_pending") or arguments.get("save_pending"))
    elif isinstance(value, str):
        sequence = value
        mode = arguments.get("mode") or "full"
        save_pending = bool(arguments.get("save_pending"))
    else:
        raise ValueError("swind_explore_requires_sequence")
    if not isinstance(sequence, str) or not sequence.strip():
        raise ValueError("sequence_required")
    result = runner.explore(
        sequence.strip(),
        mode=str(mode),
        save_pending=save_pending,
        binary=_binary_from_args(arguments),
    )
    return {"value": result, "paths": [[]]}


def _explore_obligations(value, arguments, proposal, context):
    out = proposal.get("value") if isinstance(proposal, dict) else None
    return {
        "json_object": isinstance(out, dict),
        "has_authority": bool(isinstance(out, dict) and out.get("authority")),
        "formula_from_fate": bool(isinstance(out, dict) and "formula" in out),
    }


def _pipeline_produce(value, arguments, context):
    if isinstance(value, dict):
        manifest = value.get("manifest") or arguments.get("manifest")
    elif isinstance(value, str):
        manifest = value
    else:
        manifest = arguments.get("manifest")
    if not isinstance(manifest, str) or not manifest.strip():
        raise ValueError("manifest_required")
    result = runner.pipeline(manifest.strip(), binary=_binary_from_args(arguments))
    return {"value": result, "paths": [[]]}


def _pipeline_obligations(value, arguments, proposal, context):
    out = proposal.get("value") if isinstance(proposal, dict) else None
    return {
        "json_object": isinstance(out, dict),
        "pipeline_ok_field": bool(isinstance(out, dict) and "ok" in out),
    }


def install(*, swind_bin: str | None = None, force: bool = False) -> list[str]:
    """Register industry.swind.* operations. Idempotent unless force=True."""
    global _REGISTERED
    if swind_bin:
        os.environ["SWIND_BIN"] = swind_bin
    tasks = _tasks_module()
    specs: list[tuple[str, Any]] = [
        (
            "industry.swind.route",
            tasks.Operation(
                "Route an S-wind industry request to a solve plan (customer_id required).",
                {},
                _route_produce,
                _route_obligations,
                "industry_compute",
            ),
        ),
        (
            "industry.swind.explore",
            tasks.Operation(
                "Fate explores sequence (Formula/Grade); Voyager reverse-audits when mode=full.",
                {
                    "sequence": {"type": "string"},
                    "mode": {"type": "string"},
                    "save_pending": {"type": "boolean"},
                },
                _explore_produce,
                _explore_obligations,
                "industry_compute",
            ),
        ),
        (
            "industry.swind.pipeline",
            tasks.Operation(
                "Run fixed end-to-end industry pipeline (Fate Formula + Voyager reverse-audit gates).",
                {"manifest": {"type": "string"}},
                _pipeline_produce,
                _pipeline_obligations,
                "industry_compute",
            ),
        ),
        (
            "industry.swind.assemble",
            tasks.Operation(
                "Assemble S-wind SolutionBundle + delivery dir from request+evidence JSON.",
                {"dir": {"type": "string"}},
                _assemble_produce,
                _assemble_obligations,
                "industry_compute",
            ),
        ),
        (
            "industry.swind.export",
            tasks.Operation(
                "Export multi-channel delivery (drawings/3D/Excel/AI) from evidence; PENDING mandatory.",
                {"pack": {"type": "string"}, "dir": {"type": "string"}},
                _export_produce,
                _export_obligations,
                "industry_compute",
            ),
        ),
    ]
    registered = []
    for name, op in specs:
        if name in getattr(tasks, "OPERATIONS", {}):
            if force:
                # Fate registry forbids duplicates; skip silently for idempotent install.
                registered.append(name)
            else:
                registered.append(name)
            continue
        # Edition Operation may accept extra kwargs; gateway only takes the 5-field form.
        try:
            tasks.register(name, op)
        except TypeError:
            # Rebuild without unexpected kwargs if dataclass differs
            tasks.register(
                name,
                tasks.Operation(
                    op.description,
                    op.parameters,
                    op.produce,
                    op.obligations,
                    getattr(op, "authority", "industry_compute"),
                ),
            )
        registered.append(name)
    _REGISTERED = registered
    return registered


def registered() -> list[str]:
    return list(_REGISTERED)
