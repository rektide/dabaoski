---
type: Design
title: "The hotel key and the long shackle"
description: "Brass skeleton key and satin silver padlock for Key change, with transparent portrait renders."
resource: /hardware/README.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-15"
sources:
  - resource: "opencode://ses_d845e67caffe5lTrY0ggqEgYiE"
    title: "Decoded the supplied AVIF, redesigned the lock, rendered the portrait and validated the mesh"
  - resource: "file:///home/rektide/Downloads/61ko3QdgI1L._AC_SL1000_.avif"
    title: "Operator-supplied three-padlock reference; frame zero, SHA-256 97dfe5da0dd108acb5f1877786369a22d810cc9a8db288252459cf17ad70af35"
  - resource: "opencode://ses_d849afbe1ffeA9TanuYbTrGjf2"
    title: "Designed, modelled, lit and verified the two props"
  - resource: /dabao/README.md
    title: "Physical scale and palette of the Dabao v3c assembly"
  - resource: /mark.svg
    title: "Three finger holes for the enamel bowling ball"
  - resource: /hardware/build.py
    title: "Original profiles, finishes, mesh checks and glTF packing"
  - resource: /hardware/studio.py
    title: "Cycles portrait rig and surface grain"
---

# The hotel key and the long shackle

| [Skeleton key · GLB](skeleton-key.glb) | [Padlock · GLB](padlock.glb) |
| --- | --- |
| [![Pierced brass trefoil, green cabochon and stepped bit](skeleton-key.webp)](skeleton-key.webp) | [![Tall polished shackle, satin silver body and enamel badge](padlock.webp)](padlock.webp) |

Watch them trade places via the [green Dabao](../dabao/branded.glb) in
[Full cycle](http://127.0.0.1:8000/use-gpu/scenes/#cycle).
The linked portraits are transparent 1440 × 1800 WebPs.

The three locks in the supplied photo have a bright round bar, a gently
bowed silver case and a horizontal badge. The exposed loop rises about
0.76 case widths in the photo (222 / 293 pixels). Here it rises **31.6 mm
over a 22.4 mm case**, or 1.41 widths. The longer straight legs meet a
semicircular crown. The [bowling mark](../mark.svg) in green enamel takes
the place of the lettering. The previous brass design is in `197cd3b0`.

## Placement

Both files use **metres**. The bounding box is centred on the origin. **+Y** is up
toward the bow or shackle, **+Z** faces the viewer, and the bit extends toward **+X**.
Rotate about Y. No root transform or unit conversion is needed.

| Asset | Full X × Y × Z extent (m) | Triangles | Materials |
| --- | --- | ---: | ---: |
| Key | 0.0194983 × 0.0499991 × 0.0058800 | 23,016 | 7 |
| Lock | 0.0224000 × 0.0502850 × 0.0106121 | 16,776 | 9 |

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
before splitting by material. Fittings overlap their seats. The 378,244-byte
lock has 17 closed parts. Both GLBs passed Khronos glTF Validator with no errors or warnings.
[The studio](studio.py) imports the binaries into Blender 4.5.4. Use
`--rear --size 900 --samples 12` to inspect the backs in `$TMPDIR/lebaosite-hardware/`.
