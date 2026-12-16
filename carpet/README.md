---
type: Design
title: "Da Baoski — The rug"
description: "An original Persian-inspired medallion carpet, a transparent cutout and an empty sunset room for the floating key."
resource: /carpet/README.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-15"
updated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-15"
sources:
  - resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q"
    title: "Updated the gallery and model credits for Da Baoski"
  - resource: "opencode://ses_d8433b7c8ffeujtVcuqENAYnJV"
    title: "Recovered the original Dabao carpet chart and made a flat weave and continuous page border"
  - resource: /rug/pile-chart.png
    title: "355 × 229 knot plan from the original Deep pile studio work"
  - resource: /rug/pile.py
    title: "Separate lighting and border treatment for the Pinout edition"
  - resource: "opencode://ses_d849afbd0ffeToaC9yLYBJznJu"
    title: "Knot chart, wool simulation, glTF geometry, studio proof, furnished set and asset checks"
  - resource: /README.md
    title: "The original Deep pile and Royal bus art direction"
  - resource: "file:///home/rektide/.cache/opencode/tmp/lebaosite-dailies/weave.py"
    title: "Earlier Deep pile study: counted knots, dye variance and displaced wool tips"
  - resource: /use-gpu/viewer.tsx
    title: "Native Use.GPU GLTFData and GLTFModel path"
---

# The rug

[Model](carpet.glb) · [Transparent three-quarter view](proof.webp) · [2:1 room plate](backdrop.webp)

![Madder-red carpet with ivory stepped medallion, indigo floral border and flax fringe](proof.webp)

The [knot chart](weave.py) is an original Persian-inspired design, drawn one
quadrant at a time. It carries the wool treatment from [Deep pile](../rug/studio-pile.webp)
into a new pattern. The [mesh generator](carpet.py) raises tufts, curls two corners,
rolls the edge over a backing and splits 78 knots at each end into loose cords.

## The carpet under Dabao

Look at [Dabao v3c](../rug/dabao-pile.webp) and
[the imagined key](../rug/studio-pile.webp) side by side. Both rest on
the same wool. The board covers one of two red medallions. Here is the
whole pattern with the hardware lifted off:

[![Two red medallions, six green octagons and a border of alternating brick and blue flowers](../rug/pile.webp)](../rug/pile-chart.png)

The [original studio chart](../rug/pile-chart.png) has one pixel per
knot, 355 × 229. The [flat weave](../rug/pile.webp) lights that chart
afresh at 1420 × 916. It is a separate textile from the single-medallion
[3D model](carpet.glb) above.

![Repeatable strip of the original three borders](../rug/selvedge.webp)

For a horizontal divider, use `url("../rug/selvedge.webp") center / auto
35px repeat-x` on a 35 px band. The flower colors repeat after 34 knots;
the outer stitches repeat after six and the inner diamonds after eight.
The three meet again at 408 knots, wider than the original carpet.
The [renderer](../rug/pile.py) samples each band separately before
adding the wool texture. Run `python3 rug/pile.py` from the repository
root with Pillow, NumPy and SciPy to remake both WebPs.

## Placement

Use the GLB at **1× for a 50 mm key**. X runs between the fringes, Z across
the short side, Y up. The pile is near Y = 0, centred on the origin. To sit
on a floor at Y = 0, translate up by `0.00054 × scale` metres. Scale all axes
together. The 61 × 39.8 mm woven field spans 66.32 × 40.60 mm with fringe
and irregular edges.

| Bounds (m) | X | Y | Z |
| --- | ---: | ---: | ---: |
| Min | −0.03314522 | −0.00054000 | −0.02038244 |
| Max | +0.03317039 | +0.00057157 | +0.02021983 |

The 2240 × 1120 [room plate](backdrop.webp) uses the same GLB at 55×.
Place the live subject over the quiet centre with its base just above the
medallion (50% across, 75% down). The [set](room.py), lights and
[camera](render.py) are separate from the model.

![Late sun falling across the rug between a record cabinet and lounge chair](backdrop.webp)

## Rebuild

From the repository root, with Python 3.11 and `uv`:

```sh
export TMPDIR="$HOME/.cache/opencode/tmp"
mkdir -p "$TMPDIR"
run() {
  uv run --no-project --python 3.11 --with bpy==4.5.4 --with pillow==13.0.0 \
    --with numpy==1.26.4 --with scipy==1.17.1 python -B "$@"
}
run carpet/carpet.py
run carpet/render.py proof
run carpet/render.py backdrop
```

Both shots import the finished GLB. For a lighting test add
`--width 1024 --samples 6 --out "$TMPDIR/preview.webp"` to a render command.

## Checks

Khronos glTF Validator 2.0.0-dev.3.10 reported zero errors and warnings;
its one notice is the non-power-of-two JPEG (2505 × 1747, linear filtering,
clamped edges). The 3,638,936-byte GLB has one node, one mesh, one opaque
PBR material and one draw: 25,536 vertices, 48,916 indexed triangles, float
positions, unit normals and UVs in [0, 1], unsigned 32-bit indices. Each
directed triangle edge has a matching reverse edge. The JPEG is embedded;
no extensions, maps beyond base colour or external assets are required.

I also substituted the GLB for the board response in a Playwright session
with the [turntable](../use-gpu/viewer.tsx). Chrome Headless Shell 160.0.8195.19
on SwiftShader reported **Use.GPU**; the canvas capture showed the stepped
medallion, the full colour pattern and both fringes. For a stationary rug
under a rotating key, keep the rug's transform outside the key's pivot.
