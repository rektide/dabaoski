---
type: Design
title: "Dabao v3c — a board for the camera"
description: "Editable SolidCraft model of the green Dabao, placement and material references, clean renders and optional legend."
resource: /dabao/README.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-15"
updated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-15"
sources:
  - resource: "opencode://ses_d8433b7c8ffeujtVcuqENAYnJV"
    title: "Drew the presence contact plate and checked its coordinates against the PCB and header table"
  - resource: "https://github.com/baochip/dabao/blob/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd/docs/pinout/pins.csv"
    title: "Header numbers and signal names"
  - resource: "file:///home/rektide/src/le-baoski/services/baosk-presence-svc/src/hardware.rs"
    title: "Input and indicator assignments in the three physical backends"
  - resource: "opencode://ses_d8948c2a5ffeVlS3GwtH3Pcfy8"
    title: "Rebuilt and lit the board, revised the switch shoulders, restored the silkscreen and verified the viewer"
  - resource: "file:///home/rektide/src/le/dabao-sideways-front.jpg"
    title: "Operator-supplied reference for orientation, population and finish"
  - resource: "https://github.com/baochip/dabao/tree/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd"
    title: "Baochip Dabao v3c: STEP, PCB, placement and bill of materials"
---

# Dabao v3c — a board for the camera

[SolidCraft design](dabao.sc) · [glTF binary](dabao.glb) · [Lighting scene](studio.blend)

![Green Dabao with USB-C at left, two gold switches and two rows of castellated contacts](angle.webp)

Use [the cutout above](angle.webp) or the [overhead cutout](overhead.webp) on any background.
Both have transparent margins. [The rug shot](../rug/dabao-pile.webp) uses the same board
and the textile from [Deep pile](../rug/studio-pile.webp). Compare them in the
[microsite](../index.html#dabao-pile): the printed board here is the development hardware;
the gold bowling-ball disc in the original is a design concept.

## Presence contacts

[![Dabao front, USB-C left. The upper edge ends in PB12 at pin 26 and ground at 25. External input and indicator use 29 and 35.](presence.svg)](presence.svg)

There are **two switches** on this board, and neither is the ordinary
confirmation input. The bare-board implementation senses capacitance on
**PB12** beside ground. For an external touch pad or button, the service
instead reads **PB1**; **PB5** drives the corresponding LED. See
[the three physical backends](file:///home/rektide/src/le-baoski/services/baosk-presence-svc/src/hardware.rs)
and [Baochip's header numbering](https://github.com/baochip/dabao/blob/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd/docs/pinout/pins.csv).

The [SVG plate](presence.svg) is a simplified component-side drawing for
Pinout. It uses the same rotation as the cutouts. With USB-C on the left,
the top row runs from **40 to 25**. The four outlined holes were checked
against the [U3 footprint](https://github.com/baochip/dabao/blob/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd/dabao_v3c.kicad_pcb#L1061)
at 20 drawing units per mm. Component outlines and population are illustrative.

## Baochip silkscreen

[Branded SolidCraft model](branded.sc) · [Branded GLB](branded.glb) · [Layered cutout](branded.svg) · [Upright artwork](baochip.svg)

![Revised board with the white Baochip emblem and wordmark beside RESET](branded.svg)

This version builds on the [revised switches](#switch-comparison). The white **ba / chip-symbol + o**
emblem and lowercase **baochip** below it come from the
[front LOGO footprint](https://github.com/baochip/dabao/blob/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd/dabao_v3c.kicad_pcb#L11189).
The `Baochip detail` view turns the board upright to read it. The artwork spans
4.848 × 5.661 mm; the 0.015 mm ink thickness is illustrative.

Hide **Baochip silkscreen** in SolidCraft or its corresponding GLB node to remove
all 12 ink shapes together. In the layered SVG, `silkscreen` contains separate
`emblem` and `wordmark` groups above the clean [switches cutout](switches.webp).
The [Use.GPU viewer](../use-gpu/README.md) opens this same GLB and toggles that
node on the fly. Choose **Logo** for an upright close-up.

To regenerate with [silkscreen.ts](silkscreen.ts):

```sh
node silkscreen.ts | solidcraft-cli run - --in switches.sc --param-check strict \
  --save branded.sc --out branded.glb --chord 0.008
node silkscreen.ts --preview > branded.svg
```

## Switch comparison

[Revised SolidCraft model](switches.sc) · [Revised overhead cutout](switches.webp) · [Close-up comparison](switch-comparison.webp)

The original STEP uses TL3342 switch models. The BOM calls for XKB TS-1187A switches,
and the photo shows longer straight sides. In `switches.sc`, the corner cut on each
5.2 mm shield comes back **1.18 mm** along each edge, down from **1.52 mm**.
The raised crown has a 0.94 mm cut and a rolled lip. These are visual estimates.
Both gold plungers keep their original centres and top height.

![Original PROG switch at left and shorter, rounded corner cuts at right](switch-comparison.webp)

Use the `PROG detail` and `RESET detail` views. Adjust `switchClip` to tune both
switches together; smaller values give longer flats. The variant rebuilt at 1.0,
1.18 and 1.4 mm with 190 closed solids. To replay [the correction](switches.ts)
and get the updated mesh:

```sh
node switches.ts | solidcraft-cli run - --in dabao.sc --param-check strict \
  --save revised.sc --out revised.glb --chord 0.008
```

## Working with the files

- **SolidCraft:** open `dabao.sc` directly. The STEP assembly is embedded. The `Photo` view
  puts USB-C at left with the component face toward you, matching `dabao-sideways-front.jpg`.
  `Three quarter` and `Socket` show the relief. `landHeight` and `qfnHeight` are editable.
- **GLB:** use `dabao.glb` to relight the solids or place them in a new scene. The root
  handles the millimetres-to-metres conversion. Keep both the component and the lands
  under it when moving the board.
- **Blender 4.5:** `studio.blend` adds the lights, two cameras, and packed maps made from
  the board's front copper, solder-mask openings and silkscreen with KiCad 10. The
  silkscreen is **off**. Select `dabao_v3c_PCB`, open its first material in the Shader
  Editor and change the orange **SILKSCREEN** value from `0` to `1` for the factory
  legend. The maps describe the top face only. Package serial numbers are omitted.

## Geometry and provenance

Based on [Baochip's Dabao v3c design by bunnie](https://github.com/baochip/dabao/tree/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd),
under [CERN-OHL-W-2.0](LICENSE). Presentation adaptation, 2026-12-15:

1. Rotate the [STEP](https://github.com/baochip/dabao/blob/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd/dabao_v3c_step.zip)
   by 90° and centre the PCB on XY. Remove one duplicated U1 solder ball, leaving 71.
2. Match the green mask and dark chip to the supplied photo. Add gold lands on both
   faces and colour the hole walls using the
   [U3 footprint](https://github.com/baochip/dabao/blob/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd/dabao_v3c.kicad_pcb).
3. The STEP omits U5. Place a simplified 1.4 × 1.8 mm package and ten terminals from
   the [BOM](https://github.com/baochip/dabao/blob/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd/production/bom.csv),
   footprint and [placement table](https://github.com/baochip/dabao/blob/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd/production/positions.csv).
   The 0.55 mm package height and 0.045 mm surface build-up are illustrative.

Rebuild from this directory with Node and the SolidCraft CLI, using the unzipped STEP:

```sh
node build.ts /path/to/dabao_v3c.step | solidcraft-cli run - --param-check strict \
  --save rebuilt.sc --out rebuilt.glb --chord 0.008
solidcraft-cli eval rebuilt.sc
solidcraft-cli snapshot rebuilt.sc --view Photo --width 2400 --height 1200 \
  --no-grid --no-axes --transparent --out proof.png
```

[The generator](build.ts) checks the STEP digest before using its body names. On reopening
the saved model, SolidCraft measured 184 closed solids with no failed features. The
41 × 21 mm outline, four Ø2.2 mm mounting holes, and two rows of 16 Ø1.02 mm bores
with matching half-bores on a 2.54 mm pitch agree with the board file. Both parameter
extremes rebuilt (`landHeight` 0.035–0.055 mm, `qfnHeight` 0.4–0.8 mm). SolidCraft
reports edge-to-surface tolerances on the upstream STEP import. For fabrication, use the
upstream board files; the added package and finishes are for imagery.
