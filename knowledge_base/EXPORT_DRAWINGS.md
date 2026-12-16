# Drawings / 3D export interface

Algebraic `SolutionBundle` is the source of truth. Drawings and models are **planning envelopes**, not sealed construction documents.

Domain-wide software + AI connectors: see [`EXPORT_INTERFACES.md`](EXPORT_INTERFACES.md).

## Channels (`swind.delivery.v1`)

| Channel | Files | Open with |
|---------|-------|-----------|
| 2D plan SVG | `drawings/plan.svg` | Browser, Inkscape, Illustrator, Figma |
| 2D plan DXF | `drawings/plan.dxf` | AutoCAD, LibreCAD, QCAD, FreeCAD |
| 3D OBJ | `scene_rank1.obj` | Blender, MeshLab, FreeCAD |
| 3D glTF | `scene_rank1.gltf` | Blender, Windows 3D Viewer, three.js |
| Scene JSON | `scene_3d.json` | Custom BIM / glTF builders |

## Commands

```bash
# Demo pack → full delivery including drawings + 3D
cargo run --bin swind -- export drawings --pack steam_electrification --dir target/swind_drawings

# After a real assemble
cargo run --bin swind -- industry assemble req.json evidence.json --dir target/run_out
```

## AI / host tools

`ai_context.json` tools include `export_channel` with:
`excel | scene_3d | drawings | markdown | json | gltf | svg | dxf`

## Limits

- AABB / schematic only — map `kind` to real families in CAD/BIM
- PENDING / AHJ is **not** cleared by exporting geometry
- Not a replacement for PE-stamped drawings
