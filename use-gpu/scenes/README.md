---
type: Design
title: "Key change · le Baoski"
description: "Three scenes for dissolving a brass key or padlock into an upright Dabao, with a live turn and a cutout player."
resource: /use-gpu/scenes/README.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra#high"
  at: "2026-12-15"
sources:
  - resource: "opencode://ses_d848ccab6ffeaBJFpVxytYpDJL"
    title: "Built the player, staged all four models, inspected the fades and captured browser evidence"
  - resource: /hardware/README.md
    title: "Key and padlock orientation, dimensions and studio portraits"
  - resource: /carpet/README.md
    title: "Model scale, wool and room composition"
  - resource: /use-gpu/viewer.tsx
    title: "Turntable glTF, lighting and ACES pass"
  - resource: /use-gpu/webgl.ts
    title: "Shared three.js group and orbit interface"
  - resource: "file:///home/rektide/archive/unconed/use.gpu/packages/workbench/src/data/image-texture.ts"
    title: "Filtered mip levels for the woven texture"
---

# Key change

[Open the player](index.html) · [Board turntable](../index.html) · [Gallery](../../index.html#artwork)

Serve the repository root [as for the turntable](../README.md) and choose a set:

| [The room](http://127.0.0.1:8000/use-gpu/scenes/#room) | [Wall to wall](http://127.0.0.1:8000/use-gpu/scenes/#floor) | [Magic carpet](http://127.0.0.1:8000/use-gpu/scenes/#mini) |
| --- | --- | --- |
| ![Brass key in the sunset room](room.webp) | ![Giant rug under the key](floor.webp) | ![Key above a tiny fringed rug](mini.webp) |
| A still [room plate](../../carpet/backdrop.webp) | [3D wool](../../carpet/README.md) across the foreground | A full upright turn above the 66 mm rug |

Try the [padlock on the mini rug](http://127.0.0.1:8000/use-gpu/scenes/?prop=lock#mini).
**Play** loops from the [brass prop](../../hardware/README.md) to the
[Dabao](../../dabao/README.md) and back. **Replay** starts over. Tap either
slider label to fade that way, even partway through a fade. Scrub to hold a
mix. **Spin only** turns that mix; drag or use ← / → to inspect it by hand.
Reduced motion starts paused and makes the endpoint buttons instant.

## Behind the shot

[Use.GPU](gpu.tsx) draws the prop, board and rug on separate transparent
canvases sharing one device. The [player](player.ts) fades complete images
so hidden components stay hidden. The silhouettes drift apart slightly at
50%; the soft shadow is a CSS layer. Both 3D renderers use the [same lens
and poses](scene.ts) and filter the rug’s embedded JPEG at several scales.

If WebGPU fails, the player loads the [turntable’s WebGL 2 stage](../webgl.ts).
Lighting differs between the two. With neither renderer, missing models or a
`file://` preview, the rendered cutouts keep all sets and fades, without 3D
turning. To preview either fallback use `?renderer=webgl` or `?renderer=stills`.

## Browser checks and rebuild

[Room · Use.GPU](proof/room.webp) · [Halfway · Use.GPU](proof/dissolve.webp) ·
[Phone layout · WebGL 2](proof/floor.webp) · [Local file · cutouts](proof/cutouts.webp)

Playwright exercised playback, pause, reversal, midpoint scrub, drag, keyboard
turning, spin and reduced motion on Linux in Chrome Headless Shell 160 with
[SwiftShader](../README.md#browser-evidence) and in Chromium 155 with its
default null WebGPU adapter. Captures changed during rotation and stayed
identical while paused. Simulated absent and rejected adapters also reached
WebGL 2; losing that context switched to cutouts. The 390 × 844 check was a
browser viewport, not a physical phone.

The bundles and [notices](notices.txt) are checked in. To rebuild from the
repository root with the [parent lockfile](../pnpm-lock.yaml):

```sh
pnpm --dir use-gpu install --frozen-lockfile
pnpm --dir use-gpu exec tsgo -p scenes
pnpm --dir use-gpu exec node scenes/build.ts
```
