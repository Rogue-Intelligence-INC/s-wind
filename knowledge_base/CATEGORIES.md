# S-wind knowledge categories

| Category | Path | CLI | Role |
|---|---|---|---|
| `industry` | `knowledge_base/sectors + engineering` | `swind industry …` | Engineering / plant standards |
| `subjects` | `knowledge_base/subjects` | `swind subjects list|check` | Science & math subject markers |
| `cs` | `knowledge_base/cs` | `swind cs list|check` | CS systems discrete decisions |
| `or` | `knowledge_base/or` | `swind or list|check` | Operations research |
| `data` | `knowledge_base/data` | `swind data list|check` | Data & analytics planning |
| `quality` | `knowledge_base/quality` | `swind quality list|check` | SPC / quality planning |
| `edu` | `knowledge_base/edu` | `swind edu list|check` | Credits / timetable / sections |
| `finance_ops` | `knowledge_base/finance_ops` | `swind finance_ops list|check` | CRF / ratios / DSCR markers |
| `reliability` | `knowledge_base/reliability` | `swind reliability list|check` | RBD / MTBF markers (cert PENDING) |
| `logistics_net` | `knowledge_base/logistics_net` | `swind logistics_net list|check` | Hub-spoke / frequency / cross-dock |
| `design_doe` | `knowledge_base/design_doe` | `swind design_doe list|check` | Small 2^k DOE markers |
| `climate_acct` | `knowledge_base/climate_acct` | `swind climate_acct list|check` | Emission-factor identities |

## Still open (optional later)

| Category | Why it fits | Notes |
|---|---|---|
| `energy_markets` | TOU / block tariffs | Overlaps industry PV |
| `linguistics` | Eval split ratios | Metrics only |

Do **not** create categories for weapons, pathogen engineering, or explosive synthesis.

## Output interfaces

Each category maps to an **output profile** (channels + industry software + AI mode). See [`EXPORT_INTERFACES.md`](EXPORT_INTERFACES.md) and:

```bash
cargo run --bin swind -- export list-profiles
```

## Compute vs subjects (do not conflate)

| Kind | Path | Meaning |
|------|------|---------|
| **Compute pack** | `engineering/`, `cs/`, … + `src/product/catalog.rs` | Bindable library + exhaustive optimiser + delivery |
| **Subjects** | `knowledge_base/subjects/` | Science/math **markers & identities only** — not sealed designs, not plant CAD |
| **Sectors basic** | `knowledge_base/sectors/` | Standards anchors + unit identities; most are **not** full compute packs |

CLI: `swind subjects …` never implies an industry optimiser ran. Use `swind industry packs` / `industry golden` for compute.
