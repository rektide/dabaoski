---
type: Design
title: "Key change · Dabaoski"
description: "A sunset loop with the brass key, Dabao and long-shackle lock, plus three two-subject sets. Progressive 3D and cutout playback."
resource: /use-gpu/scenes/README.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra#high"
  at: "2026-12-15"
sources:
  - resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q"
    title: "Updated the Key change header with League Dude and The Little Dabaoski"
  - resource: "opencode://ses_d845e67caffe5lTrY0ggqEgYiE"
    title: "Built Full cycle and staged loading, verified both renderers, slow assets, fallback and gallery navigation"
  - resource: /use-gpu/scenes/layers.ts
    title: "Per-subject cutout, GLB and first-frame readiness"
  - resource: /use-gpu/scenes/player.ts
    title: "Four-leg clock, holds, cue positions and scrub behaviour"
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

[Open Full cycle](index.html#cycle) · [Board turntable](../index.html) · [Gallery](../../index.html#artwork)

Serve the repository root [as for the turntable](../README.md). Start with
[**Full cycle**](http://127.0.0.1:8000/use-gpu/scenes/#cycle) in the sunset room.

[![Key, Dabao and silver padlock in the sunset room](cycle.webp)](index.html#cycle)

The brass key dissolves into the upright Dabao, then the silver padlock,
then the Dabao again, then the key. **Play** repeats four five-second holds
and four three-second fades. The last key is the first frame of the next
loop. **Replay** starts from there. Tap a name under the slider to park on
that subject, or scrub through the four dissolves. The positions at 25% and 75%
are the two board visits; 50% is the lock. The track follows the mix and
stays put during holds. Reduced motion starts paused.

For a two-subject dissolve, choose a set and a starting prop:

| [The room](http://127.0.0.1:8000/use-gpu/scenes/#room) | [Wall to wall](http://127.0.0.1:8000/use-gpu/scenes/#floor) | [Magic carpet](http://127.0.0.1:8000/use-gpu/scenes/#mini) |
| --- | --- | --- |
| ![Brass key in the sunset room](room.webp) | ![Giant rug under the key](floor.webp) | ![Key above a tiny fringed rug](mini.webp) |
| A still [room plate](../../carpet/backdrop.webp) | [3D wool](../../carpet/README.md) across the foreground | A full upright turn above the 66 mm rug |

Try the [padlock on the mini rug](http://127.0.0.1:8000/use-gpu/scenes/?prop=lock#mini).
**Play** loops from the [selected prop](../../hardware/README.md) to the
[Dabao](../../dabao/README.md) and back. **Replay** starts over. Tap either
slider label to fade that way, even partway through a fade. Scrub to hold a
mix. **Spin only** turns that mix; drag or use ← / → to inspect it by hand.
Reduced motion starts paused and makes the endpoint buttons instant.

## Behind the shot

[Use.GPU](gpu.tsx) draws each requested model on a separate transparent
canvases sharing one device. The [player](player.ts) fades complete images
so hidden components stay hidden. The silhouettes drift apart slightly at
50%; the soft shadow is a CSS layer. Both 3D renderers use the [same lens
and poses](scene.ts) and filter the rug’s embedded JPEG at several scales.

### Loading the shot

The [layer cache](layers.ts) starts with the backdrop, opening cutout and
opening GLB. At one second of playback the player requests the board, then
requests the lock at the start of the first board hold. A direct seek takes
priority. Paused on the opening pose, only the first subject loads. The two
room scenes never request the 3D carpet or its cutout.

| Full cycle · loopback trace | GLB bytes | First requested |
| --- | ---: | --- |
| [Skeleton key](../../hardware/skeleton-key.glb) | 601,700 | Opening frame |
| [Dabao](../../dabao/branded.glb) | 2,718,472 | During the key hold |
| [Padlock](../../hardware/padlock.glb) | 378,244 | During the board hold |
| [Rug](../../carpet/carpet.glb) | 3,638,936 | Only after switching to Magic carpet or Wall to wall |

Each model replaces its cutout after its own first draw. If neither is
ready, the clock waits on the last complete composition. A missing GLB
leaves just that subject on its cutout. Requests and layers are shared
across set changes. Without a WebGPU adapter the player skips the Use.GPU
bundle and opens the [turntable’s WebGL 2 stage](../webgl.ts). Lighting
differs between the two. With neither renderer or a `file://` preview the
cutouts keep all fades, without turning. Try [WebGL 2](index.html?renderer=webgl#cycle)
or [cutouts](index.html?renderer=stills#cycle).

## Browser checks and rebuild

Use.GPU: [Key](proof/key.webp) · [Dabao](proof/board.webp) ·
[Halfway to the lock](proof/dissolve.webp) · [Lock](proof/lock.webp) ·
[The room](proof/room.webp)

WebGL 2: [Phone layout](proof/phone.webp) · [Giant rug](proof/floor.webp)

[Local file · cutouts](proof/cutouts.webp)

Playwright exercised playback, pause, reversal, midpoint scrub, drag, keyboard
turning, spin and reduced motion on Linux in Chrome Headless Shell 160 with
[SwiftShader](../README.md#browser-evidence) and in Chromium 155 with its
default null WebGPU adapter. Captures changed during rotation and stayed
identical while paused. Simulated absent and rejected adapters also reached
WebGL 2; losing that context switched to cutouts. The 390 × 844 check was a
browser viewport, not a physical phone.

Chromium 155 played an entire cycle with WebGL 2. On both hardware changes
the board opacity was 1. Each GLB was fetched once, including after switching
sets. A delayed lock request followed by a return to The room kept the key
visible. A board HTTP 404 left the lock interactive. The five cue labels
fit at 16 viewport widths from 320 to 1680 px. The slider, 37.5% midpoint,
replay and keyboard turn were checked separately from autoplay. Software rendering can stretch the nominal
32-second cycle: the clock caps each step at 150 ms to avoid skipping fades.

The bundles and [notices](notices.txt) are checked in. To rebuild from the
repository root with the [parent lockfile](../pnpm-lock.yaml):

```sh
pnpm --dir use-gpu install --frozen-lockfile
pnpm --dir use-gpu exec tsgo -p scenes
pnpm --dir use-gpu exec node scenes/build.ts
```
