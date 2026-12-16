"""Trusted subprocess wrapper around the `swind` binary."""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from typing import Any


class SwindError(RuntimeError):
    pass


def resolve_binary(explicit: str | None = None) -> str:
    for candidate in (
        explicit,
        os.environ.get("SWIND_BIN"),
        shutil.which("swind"),
    ):
        if candidate and Path(candidate).is_file():
            return str(Path(candidate).resolve())
    # Dev fallback: cargo-built binary under this repo
    root = Path(__file__).resolve().parents[2]
    for name in ("swind.exe", "swind"):
        p = root / "target" / "debug" / name
        if p.is_file():
            return str(p)
        p = root / "target" / "release" / name
        if p.is_file():
            return str(p)
    raise SwindError("swind binary not found; set SWIND_BIN or install swind on PATH")


def run_swind(args: list[str], *, binary: str | None = None, cwd: Path | None = None) -> subprocess.CompletedProcess[str]:
    bin_path = resolve_binary(binary)
    proc = subprocess.run(
        [bin_path, *args],
        cwd=str(cwd) if cwd else None,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if proc.returncode != 0:
        raise SwindError(f"swind {' '.join(args)} failed ({proc.returncode}): {proc.stderr[-2000:]}")
    return proc


def write_json(path: Path, data: Any) -> None:
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def route(request: dict, *, binary: str | None = None) -> dict:
    with tempfile.TemporaryDirectory(prefix="swind-route-") as tmp:
        req = Path(tmp) / "req.json"
        write_json(req, request)
        proc = run_swind(["industry", "route", str(req)], binary=binary)
        # CLI prints plan JSON lines / text — capture last JSON object if present
        text = proc.stdout.strip()
        for line in reversed(text.splitlines()):
            line = line.strip()
            if line.startswith("{") or line.startswith("["):
                try:
                    return {"stdout": text, "plan": json.loads(line)}
                except json.JSONDecodeError:
                    continue
        return {"stdout": text, "plan": None}


def assemble(request: dict, evidence: dict, *, out_dir: Path | None = None, binary: str | None = None) -> dict:
    with tempfile.TemporaryDirectory(prefix="swind-assemble-") as tmp:
        t = Path(tmp)
        req = t / "req.json"
        ev = t / "evidence.json"
        write_json(req, request)
        write_json(ev, evidence)
        args = ["industry", "assemble", str(req), str(ev)]
        delivery = out_dir
        if delivery is not None:
            delivery.mkdir(parents=True, exist_ok=True)
            args += ["--dir", str(delivery)]
        run_json = t / "run.json"
        args += ["--out", str(run_json)]
        proc = run_swind(args, binary=binary)
        payload: dict[str, Any] = {"stdout": proc.stdout}
        if run_json.is_file():
            payload["run"] = json.loads(run_json.read_text(encoding="utf-8"))
        if delivery is not None:
            payload["delivery_dir"] = str(delivery.resolve())
            payload["artifacts"] = sorted(p.name for p in delivery.iterdir())
            pending = delivery / "PENDING.md"
            payload["pending_md"] = pending.is_file()
        return payload


def export_from_evidence(
    pack: str,
    evidence: dict,
    *,
    out_dir: Path,
    channels: str | None = None,
    binary: str | None = None,
) -> dict:
    out_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="swind-export-") as tmp:
        ev = Path(tmp) / "evidence.json"
        write_json(ev, evidence)
        args = ["export", "from-evidence", "--pack", pack, "--evidence", str(ev), "--dir", str(out_dir)]
        if channels:
            args += ["--channels", channels]
        proc = run_swind(args, binary=binary)
        return {
            "stdout": proc.stdout,
            "delivery_dir": str(out_dir.resolve()),
            "artifacts": sorted(p.name for p in out_dir.iterdir()),
            "pending_md": (out_dir / "PENDING.md").is_file(),
            "disclaimer_md": (out_dir / "DISCLAIMER.md").is_file(),
        }


def list_packs(*, binary: str | None = None) -> str:
    return run_swind(["industry", "packs"], binary=binary).stdout
