---
type: Design
title: "The hotel key and the night safe"
description: "Two text-free, upright brass props for the le Baoski turntable, with transparent portrait renders."
resource: /hardware/README.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-15"
sources:
  - resource: "opencode://ses_d849afbe1ffeA9TanuYbTrGjf2"
    title: "Designed, modelled, lit and verified the two props"
  - resource: /dabao/README.md
    title: "Physical scale and palette of the Dabao v3c assembly"
  - resource: /mark.svg
    title: "Three finger holes for the padlock's reverse"
  - resource: /hardware/build.py
    title: "Original profiles, finishes, mesh checks and glTF packing"
  - resource: /hardware/studio.py
    title: "Cycles portrait rig and surface grain"
---

# The hotel key and the night safe

| [Skeleton key · GLB](skeleton-key.glb) | [Padlock · GLB](padlock.glb) |
| --- | --- |
| [![Pierced brass trefoil, green cabochon and stepped bit](skeleton-key.webp)](skeleton-key.webp) | [![Steel shackle and brass body with a recessed keyhole](padlock.webp)](padlock.webp) |

Original props for a transition to the [green Dabao](../dabao/branded.glb).
Turn the padlock around to find the [bowling mark](../mark.svg) in green enamel.
The linked portraits are transparent 1440 × 1800 WebPs.

## Placement

Both files use **metres**. The bounding box is centred on the origin. **+Y** is up
toward the bow or shackle, **+Z** faces the viewer, and the bit extends toward **+X**.
Rotate about Y. No root transform or unit conversion is needed.

| Asset | Full X × Y × Z extent (m) | Triangles | Materials |
| --- | --- | ---: | ---: |
| Key | 0.0194983 × 0.0499991 × 0.0058800 | 23,016 | 7 |
| Lock | 0.0275000 × 0.0380000 × 0.0122197 | 21,212 | 9 |

Each GLB has one node and one static mesh, split by finish into indexed
`POSITION` + `NORMAL` triangle primitives. Only core metallic-roughness factors
are used. Give the metals an environment to reflect, as in the
[Use.GPU viewer](../use-gpu/viewer.tsx). The portraits add fine procedural grain.

## Rebuild

From this directory with [uv](https://docs.astral.sh/uv/):

```sh
export TMPDIR="$HOME/.cache/opencode/tmp"
mkdir -p "$TMPDIR"
uv run build.py
uv run studio.py --samples 48
```

[Edit the millimetre profiles](build.py) to reshape the castings. The generator
checks closed edges, winding, unit normals and positive volume for each shell
before splitting by material. Fittings overlap their seats; the keyhole has a
dark floor. Both GLBs passed Khronos glTF Validator with no errors or warnings.
[The studio](studio.py) imports the binaries into Blender 4.5.4. Use
`--rear --size 900 --samples 12` to inspect the backs in `$TMPDIR/lebaosite-hardware/`.
