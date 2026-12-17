# swind-sdk (encrypted)

Private S-wind product SDK: SaaS HTTP gateway, client, and inf-vein Fate Operation bridge.

- **Not** on PyPI. Wheel is AES-256-GCM bytecode (`SWIND_SDK_KEY_FILE`).
- Core algebraic compute stays in the `swind` binary / Rust crate; this SDK routes, explores, pipelines, assembles, and delivers.
- PENDING scopes are never cleared by drawings, Excel, 3D, or AI answers.

## Authority (Fate / Voyager)

| Role | Owns |
|------|------|
| **Fate** | Explore → Formula / Grade / OOS / Pending |
| **Voyager** | Reverse-verify Fate Formula + derivation TeX only |

Voyager does **not** invent a competing product Formula.

## Install / serve

```bash
export SWIND_SDK_KEY_FILE=/path/to/32byte.b64
export SWIND_BIN=/path/to/swind
python -m swind_sdk serve --host 127.0.0.1 --port 8788
```

## Python API

```python
from swind_sdk import Client, runner, install_inf_vein

# Local (subprocess → swind binary)
r = runner.explore("1101/4,1101/2,3303/4,1101,5505/4,3303/2,7707/4", mode="full")
assert r["authority"]["formula_grade"] == "Fate"
assert r["voyager_reverse_ok"] is True

ok = runner.pipeline("pipelines/ypf_pipeline_cleaning.json")
assert ok["ok"]

# SaaS HTTP
c = Client("http://127.0.0.1:8788", api_key="...")
c.explore("10,17,24", mode="full")
c.pipeline("/abs/path/to/manifest.json")
c.route({"customer_id": "demo", ...})
c.assemble(request, evidence, dir="...")
c.export_from_evidence("pack", evidence, dir="...")

# inf-vein Fate Operations
install_inf_vein(swind_bin=os.environ["SWIND_BIN"])
# industry.swind.explore | industry.swind.pipeline | industry.swind.route
# industry.swind.assemble | industry.swind.export
```

## HTTP surface

| Method | Path | Notes |
|--------|------|--------|
| GET | `/v1/health` | |
| GET | `/v1/packs` | |
| GET | `/v1/usage` | |
| POST | `/v1/explore` | `{sequence, mode?, save_pending?}` — Fate Formula + Voyager audit |
| POST | `/v1/pipeline` | `{manifest}` — full industry gates |
| POST | `/v1/route` | |
| POST | `/v1/assemble` | |
| POST | `/v1/export/from-evidence` | |
