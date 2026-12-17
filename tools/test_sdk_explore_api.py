#!/usr/bin/env python3
"""Smoke-test swind_sdk explore API against the local swind binary."""
from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "sdk"))

from swind_sdk import runner  # noqa: E402


def main() -> int:
    r = runner.explore("10,17,24", mode="full")
    assert r.get("authority", {}).get("formula_grade") == "Fate", r
    assert r.get("authority", {}).get("reverse_derivation") == "Voyager", r
    assert r.get("formula"), r
    assert "7" in (r.get("formula") or ""), r
    assert r.get("voyager_reverse_ok") is True, r
    print("explore API OK:", r.get("formula"), "reverse_ok=", r.get("voyager_reverse_ok"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
