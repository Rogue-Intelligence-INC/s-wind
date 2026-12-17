# `swind pipeline` — fixed end-to-end workflow

```bash
swind pipeline pipelines/ypf_pipeline_cleaning.json   # one project
swind pipeline pipelines                              # every manifest in the folder
```

Desktop app: `SwindStudio.exe` (s-wind root; source `studio/swind_studio.py`, rebuild with
`python -m PyInstaller --noconfirm --onefile --windowed --name SwindStudio --distpath .. --workpath build --specpath build swind_studio.py`
from `studio/`). It runs the same command, shows each gate live, opens the produced PDFs and scaffolds new
projects (library JSON + optimiser example + manifest).

Exit code 0 only if every gate passes. Relative paths resolve against the s-wind root, which is also the
optimiser's working directory.

| Stage | What runs | Gate |
|---|---|---|
| 1 Knowledge base | `initialize_fundamentals` + 183 OEIS b-files (`data/oeis`) + `BlondleBundle::load_complete` + manifest industry libraries (`industry::<ID>`; formulas whose source says **Not computed** are `PendingReview`, not Verified) | library schema valid, non-empty, unique ids, latex and source present |
| 2 Optimisation | `cargo build --example <optimizer>` then run it from the real cargo target dir (`CARGO_TARGET_DIR` honoured) with `SWIND_OUTPUT_DIR` = output_dir | exit 0; every `data-check` / `data-check-scope` ends with `: OK` or `: PENDING`; ≥1 OK; every Not-computed library id acknowledged PENDING (emitted by `Library::announce`); no OK line that names a Not-computed id; `Closure:` + ≥1 optimum |
| 3 Baseline | current-practice configurations reported by the optimiser (`evidence::baseline`) | reference case feasible, ≥1 baseline, optimum not worse than any feasible baseline |
| 4 Sensitivity | optimiser rerun with `SWIND_MODE=reference` and `SWIND_PARAMS` for every declared parameter × factor, plus named scenarios | scenarios only set declared parameters; every rerun reports a reference case (reruns rejected by a data self-check are reported, not failed) |
| 5 Verification | each sequence through Fate `explore_with_verification` / self-loop / `full_exploration` (Fate → Voyager reverse-audit + Space + OEIS); `ExperimentRunner.run_with_result` reuses that Fate result for reverse/derivation TeX only | (a) Fate formula contains `expect`; (b) Voyager reverse-verify of that Fate formula must pass when `expect` is declared; (c) optional `min_grade` vs real Fate grade. Without `min_grade` the gate does not certify a law |
| 6 Fit | `swind fit` on each declared dataset | fit command succeeds |
| 7 Review track | surviving candidates → `add_discovery` (PendingReview); KB → `kb.json`, `kb_export.tex` | save and export succeed |
| 8 Evidence | `evidence.json` + `EVIDENCE.md`; the public annex markdown if `evidence.annex` is set | reference, ≥1 ranked alternative, valid claim statuses |
| 9 Publish (optional) | forbidden-term scan of every public markdown (proposal, extras, evidence annex), render to PDF, copy to `collect_to` | no forbidden term, renderer succeeds; skipped if any earlier gate failed |

Stages 3, 4 and 8 pass as "not declared" when the manifest has no `evidence` section.

Outputs in `output_dir`: `PIPELINE_REPORT.md|pdf`, `run_manifest.json`, `optimizer_log.txt`, `derivations/`,
`kb.json`, `kb_export.tex`, `fit_*.json|log`, `evidence.json`, `EVIDENCE.md`.

## Manifest

```json
{
  "project": "id",
  "title": "Human title",
  "output_dir": "../project/swind_run",
  "libraries": ["knowledge_base/<domain>/<file>.json"],
  "optimizer": { "example": "<examples/*.rs name>", "args": [] },
  "verify": [ { "name": "law_check", "sequence": "1/2,1,3/2", "expect": "1/2·n", "min_grade": "CandidateLaw" } ],
  "fit": [ { "name": "rows", "data": "path/to/fit.json", "grid": 60 } ],
  "evidence": {
    "factors": ["7/10", "13/10"],
    "scenarios": [ { "name": "what-if", "set": { "<param>": "1/3" } } ],
    "claims": [ { "claim": "...", "status": "model prediction", "basis": "..." } ],
    "boundaries": [ "what needs partners, permits, samples or field trials" ],
    "annex": { "markdown": "../project/EVIDENCE_ANNEX.md", "pdf": "../project/Project_Evidence_Annex.pdf" }
  },
  "publish": { "markdown": "...md", "pdf": "...pdf", "renderer": "../utils/md2pdf.py", "forbidden_terms": ["s-wind"],
               "collect_to": "../deliverables", "extra": [ { "markdown": "...", "pdf": "..." } ] }
}
```

min_grade is optional (Known < TrivialInterpolation < DescriptiveOnly < CandidateLaw < StrongCandidate < GenuineDiscovery).

Claim statuses: `measured by us`, `third-party measured`, `published specification or quote`, `model prediction`,
`to be validated`. Strong statuses (measured / published) are rejected if the claim or basis admits
`not computed` or names a Not-computed library formula id — use `model prediction` or `to be validated`.

## Evidence protocol (optimiser side)

`s_wind::evidence` (see `src/evidence.rs`); worked examples: `examples/ypf_pipeline_cleaning_optimize.rs`,
`syria_utility_detect_optimize.rs`, `ypf_traceability_optimize.rs`.

- `param(name, base, unit, source)` / `param_i` — declare every planning assumption; returns the value scaled by
  `SWIND_PARAMS`. Build the parameter struct once in `main`.
- `reference_only()` — skip the full sweep, compute only the reference case.
- `reference(case, objective, unit, Some(Choice{value, decision, detail}), evaluated, feasible)` — the optimum;
  `decision` must identify the configuration (stable under price changes), `detail` is free text.
- `rank(i, Choice, &optimum)`, `eliminated(reason, count)` / `eliminated_all(&tally)` — top alternatives and
  rejection reasons (return `Result<_, &'static str>` from the evaluator to tally reasons).
- `baseline(label, Option<&value>, &optimum, note)` — current practice under the same model; `None` if it fails the
  requirement. Objectives are minimised.

## Industry knowledge = external plug-in for computation

S-wind **computes**; `knowledge_base/**/*.json` is an **external library** hung on the engine via
`Library::load` / `bind` (see `knowledge_base/README.md`). The optimiser example is only the driver that
enumerates a finite design space using those bound values.

Fail-closed plug-in rules:
- Every `values` key must be `bind`/`bind_i`'d before `Library::announce` (unique-key coverage).
- Optional `identities` checked in EPR (`FormulaId.key`, `n/d`, `+ - * /`; optional `rel_tol`).
- `source` containing `Not computed` → scope PENDING (not a verified computation).
- Duplicate `id.key` rejected at load.
- Evidence partition: `evaluated == feasible + Σ eliminated.count`.
- Prefer emitting **all** feasible `rank` rows (however many the run produced).

New industry computation = external library JSON + optimiser driver (data-checks, Closure, OPTIMUM, evidence) +
pipeline manifest that lists the library path(s).
