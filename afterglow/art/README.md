---
type: Design
title: "Afterglow · the nightcap and the red print"
description: "A White Russian on the record console, lit with the room, and a new ink separation of the windswept board portrait."
resource: /afterglow/art/README.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
sources:
  - { resource: "opencode://ses_d8433b7c8ffeujtVcuqENAYnJV", title: "Modeled, lit and rendered the glass in the original room, then separated the Tailwind print for red stock" }
  - { resource: /carpet/room.py, title: "Console position, lamp, light through the louvers and set geometry" }
  - { resource: /carpet/render.py, title: "Original lens, set lighting, print finish and new dressing callback" }
  - { resource: /dark-frames/tailwind.webp, title: "The original gold print with the Dabao in striped shades" }
  - { resource: /dark-frames/README.md, title: "Dark frames composition, print dimensions and layers" }
  - { resource: /white-russian/studio-on-the-rocks.webp, title: "Studio cocktail in the older gallery" }
  - { resource: "file:///home/rektide/.cache/opencode/tmp/lebaosite-dailies/bar.py", title: "Earlier fluted tumbler, ice and procedural cream study" }
  - { resource: "file:///home/rektide/.cache/opencode/tmp/frame-d84b8b/pulp.py", title: "Position and radii of the original sun, and the ink colors" }
---

# Afterglow · two new plates

## Nightcap

[![A short glass of cream, ice and coffee liqueur sits beside the lamp above the red carpet.](backdrop.webp)](backdrop.webp)

Compare [the empty room](../../carpet/backdrop.webp). The camera still
looks over the big [medallion rug](../../carpet/README.md) through a 35 mm
lens. At f/2.8 we can see the cream falling into coffee on the left.
The lamp behind the drink gives it an amber rim. A long, narrow reflection
from the window side picks out the other edge and the ice above it.

The glass occupies **x 25–30%, y 13–22%** in the 2240 × 1120 plate.
Protect that patch and the center of the carpet when adjusting a crop.
The drink, fluted foot, four ice cubes and gold-edged leather coaster
are part of the rendered room; the live board and lock can move independently.

## Oxblood

[![A green circuit board in sunglasses, surrounded by flowing copper and black hair, silhouetted against a gold sun on red stock.](tailwind-red.webp)](tailwind-red.webp)

The [gold Tailwind](../../dark-frames/tailwind.webp) has gold hair
highlights, gold contacts **and** a gold ground. The [new separation](oxblood.py)
follows the connected field of paper from the open right edge to leave
those contacts and highlights alone. The center of the red sun becomes
gold. The wide right side of the 2400 × 1200 print can still take live type.

## Rebuild

Run from the repository root. The [dressing script](nightcap.py) reuses the
[original stage](../../carpet/room.py) and [camera rig](../../carpet/render.py).
Both scripts use checked-in inputs; the earlier studio studies are provenance.

```sh
export TMPDIR="$HOME/.cache/opencode/tmp"
uv run --no-project --python 3.11 --with bpy==4.5.4 --with pillow==13.0.0 --with numpy==1.26.4 --with scipy==1.17.1 python -B afterglow/art/nightcap.py
python3 -B afterglow/art/oxblood.py
```

The full scene used 28 Cycles samples. For a proof, add `--width 1120
--samples 6 --out PATH.webp` to the first render. The red print used
Pillow 12.2.0, NumPy 2.4.6 and SciPy 1.17.1.
