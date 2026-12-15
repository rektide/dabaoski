---
type: Design
title: "Dabao on the turntable"
description: "Dabao turntable with Use.GPU, a WebGL 2 fallback, and local still views of the branded SolidCraft assembly."
resource: /use-gpu/README.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-15"
updated:
  by: "model:openai/gpt-6.3-astra#high"
  at: "2026-12-15"
sources:
  - resource: "opencode://ses_d845e67caffe5lTrY0ggqEgYiE"
    title: "Linked Full cycle from the turntable and checked the scene renderer and return routes"
  - resource: "opencode://ses_d84b8bcc2ffeejmZIGoum1xn6z"
    title: "Inspected the GLB and upstream renderer, built the interactive shot and tested it in Chromium"
  - resource: "opencode://ses_d8948c2a5ffeVlS3GwtH3Pcfy8"
    title: "Linked the gallery, clarified local-file fallback and verified the round trip with updated captures"
  - resource: "opencode://ses_d8491e1deffet1sY98m9ocrW8F"
    title: "Verified the board renderer fallbacks and integrated Key change with the turntable and gallery"
  - resource: /dabao/README.md
    title: "Board reference, materials, assembly, switch and logo provenance"
  - resource: /dabao/branded.glb
    title: "SolidCraft 0.60.2 glTF 2.0 assembly used for the browser shots"
  - resource: "https://gitlab.com/unconed/use.gpu/-/tree/d1c9ebc695c5949c7994b5afe7a23c7988a13fa1/packages/gltf"
    title: "Upstream glTF sources compared to the local archive"
  - resource: "https://gitlab.com/unconed/use.gpu/-/blob/c2c0d761ef25e0b4e9fdfd95367d06a3d11f8373/packages/app/src/pages/geometry/gltf.tsx"
    title: "Native Use.GPU GLTFData and GLTFModel scene example"
  - resource: /use-gpu/scenes/README.md
    title: "Key change set design, playback controls and browser evidence"
---

# Dabao on the turntable

[Open the viewer](index.html) · [Key change](scenes/index.html#cycle) · [Download the model](../dabao/branded.glb) · [Board notes and hardware license](../dabao/README.md#geometry-and-provenance)

![Browser capture of the green Dabao angled toward its USB-C end](turntable.webp)

Serve **the repository root**, so `/use-gpu/` can reach the model and fonts in
sibling directories. The browser bundles are checked in. A static HTTP server
is enough; there is no package install or build step for viewing.

```sh
python3 -m http.server 8000 --bind 127.0.0.1
```

Open <http://127.0.0.1:8000/use-gpu/>. Use HTTPS away from localhost so WebGPU
can run. Drag or use arrow keys on the focused board to turn it over. Pinch,
scroll or use the zoom buttons or +/− keys. **USB-C** looks into the socket.
**Logo** reads the mark upright; uncheck **Silkscreen** to see the bare mask.
**Reset view** or Home restores the camera independently of the ink.

**Gallery** goes back to the [contact sheet](../index.html#artwork), including the
[Dabao portraits](../dark-frames/README.md).

## Key change scenes

Choose **Key change** in the turntable header for
[Full cycle](http://127.0.0.1:8000/use-gpu/scenes/#cycle): skeleton key →
Dabao → long-shackle padlock → Dabao → key. The player loads each model
ahead of its fade and skips the 3D carpet in the sunset room. **Turntable**
and **Gallery** bring you back. For just one prop and the board, try
[The room](http://127.0.0.1:8000/use-gpu/scenes/#room),
[Wall to wall](http://127.0.0.1:8000/use-gpu/scenes/#floor),
[Magic carpet](http://127.0.0.1:8000/use-gpu/scenes/#mini), or with the
[padlock on the miniature rug](http://127.0.0.1:8000/use-gpu/scenes/?prop=lock#mini).

The [scene notes](scenes/README.md) cover the controls and include captures.
The [local player](scenes/index.html#cycle) keeps the dissolve when opened from
disk, using cutouts. Source assets: [Dabao](../dabao/README.md),
[skeleton key and padlock](../hardware/README.md), and
[carpet and room](../carpet/README.md).

## Renderer and still views

The control line names the active renderer: **Use.GPU** or **WebGL 2**. The
[boot script](boot.ts) fetches the GLB once and tries Use.GPU first when
`navigator.gpu` is present. The API can exist even when `requestAdapter()`
returns `null`. If the adapter or device is unavailable, the first frame does
not arrive within 15 seconds, or the device is lost, the boot script opens
three.js WebGL 2 with the same GLB on a fresh canvas. It loads only the
renderer bundles it tries. The two renderers share [camera controls and
presets](camera.ts), and both toggle the original silkscreen node.

- [`?renderer=webgl`](http://127.0.0.1:8000/use-gpu/?renderer=webgl) starts with
  WebGL 2; the console records why an attempted renderer failed.
- [`?renderer=stills`](http://127.0.0.1:8000/use-gpu/?renderer=stills) previews
  the still views without fetching the GLB or a renderer.
- Opening `use-gpu/index.html` directly as a `file://` URL also skips 3D. If
  neither renderer can run, the WebGL context is lost, or the model cannot
  load, the same **Angle**, **USB-C**, **Logo**, and **Overhead** buttons
  remain available.

The [angle](stills/board.webp), [USB-C](stills/socket.webp) and
[logo](stills/ink.webp) stills are transparent WebPs from the actual Use.GPU
stage and presets. They were captured at 1344 × 840 with the page background
and CSS drop shadow disabled. The angle is trimmed to the board and the logo
is cropped in closer. The [overhead](../dabao/branded.svg) is the separate
[Blender cutout](../dabao/README.md#working-with-the-files), with more surface
detail than the GLB.

## Making the shot

The board floats over warm paper. The type, controls and shadow under the
cutout are HTML/CSS. The [camera](camera.ts) starts with USB-C at left on a
wide stage and at the top on a tall one. A 94 mm camera radius and a variable
field of view let the lens get close without crossing the parts. The original
root rotates the board into Y-up and converts millimetres to metres; the
imported STEP subtree has its own placement matrix. Both stay in the scene.

The [Use.GPU renderer](viewer.tsx) feeds the fetched binary directly to `GLTFData`.
`GLTFModel` walks the nodes, binds the normals and indices, and reads the
metallic/roughness factors. The 2,718,472-byte asset has 205 nodes, 202 meshes,
258 indexed primitives, 74,936 triangles and 130 material entries. These are
packed float attributes and unsigned 32-bit indices; no extra loader or mesh
conversion is needed. The ink switch swaps just the child list on
`Baochip silkscreen:1`, reusing the uploaded buffers.

A warm directional key casts component shadows across a 50 mm field. A cooler
fill and Use.GPU's `pisa` environment give the shields and lands something to
reflect. A 4× multisampled linear half-float target feeds an ACES display pass.
Rendering responds to camera, ink and size changes; there is no automatic spin.
Software rasterization is slower, especially while dragging. The WebGL 2
lighting uses a generated studio environment and directional lights, so its
materials and shadows look different.

For additional scenes, [`createStage`](webgl.ts) takes an HTML canvas, a record
of named GLB `ArrayBuffer`s, and a context-loss callback. The returned `models`
are named three.js groups for scene placement; their imported hierarchies keep
the source transforms and scale. `draw(orbit)` takes a target, radius and clip
planes in world units, plus bearing, pitch and vertical field of view in
radians. Call `dispose()` when done. The board page's `start` wrapper binds DOM
controls on top of this helper.

## Rebuilding

From the repository root, with Node 26.14.0 and pnpm 12.16.1 as tested:

```sh
pnpm --dir use-gpu install --frozen-lockfile
pnpm --dir use-gpu check
pnpm --dir use-gpu build
```

[Build source](build.ts) produces `boot.js`, `viewer.js`, `webgl.js` and
[third-party notices](notices.txt). Keep those together. `boot.js` is a classic
script so the still controls work directly from disk. The Use.GPU bundle
excludes the unused glyph and tangent WASM paths: labels are DOM text and this
model has no UVs or normal maps. Revisit the build before enabling GPU text or
generated tangents.

Use.GPU **0.21.0** is the latest npm release checked on 2026-12-15 and is
pinned in [the lockfile](pnpm-lock.yaml). The local archive was at
[`c2c0d761`](https://gitlab.com/unconed/use.gpu/-/commit/c2c0d761ef25e0b4e9fdfd95367d06a3d11f8373)
(Nov 24); [upstream HEAD](https://gitlab.com/unconed/use.gpu/-/commit/d1c9ebc695c5949c7994b5afe7a23c7988a13fa1)
was Dec 9. A separate shallow clone showed only inspector and light-debug
changes under `packages/`. The glTF source also matches the
[0.21.0 bump](https://gitlab.com/unconed/use.gpu/-/commit/9b838750c5c3437a0c3f3e4ae48b6cade43398eb).
The shipped code comes from npm.

## Browser evidence

[Portrait](portrait.webp) · [USB-C](socket.webp) · [Ink on](ink.webp) · [Ink off](bare.webp)

The Use.GPU evidence uses Chrome Headless Shell 160.0.8195.19 on Linux with
software WebGPU (SwiftShader). The test server served the repo over loopback.
These arguments enable WebGPU in that headless setup:

```text
--enable-unsafe-webgpu --use-angle=swiftshader --enable-unsafe-swiftshader
--enable-features=Vulkan --use-vulkan=swiftshader --disable-vulkan-surface
```

- At 1344 × 840 the original viewer fetched `../dabao/branded.glb` once. A draw probe
  counted 258 color draws and 224,808 vertices in the whole-board view.
  In the Logo view, frustum culling reduced that to 54 draws; hiding the
  12 ink meshes reduced it to 42. In a separate run without the probe the
  two 1290 × 641 canvas captures differed only in a 321 × 375 region at
  (490, 130), covering the emblem and wordmark.
- Dragging and scrolling changed the canvas pixels. Pressing Home restored a
  byte-identical canvas PNG. At 390 × 844 the board turns upright, with no
  horizontal page overflow. This tested the layout, not physical touch input.
- Chromium 155.0.8059.79 on the same machine exposed `navigator.gpu` but
  returned a null adapter with its default launch flags. WebGL 2 displayed the
  interactive board. An absent `navigator.gpu`, a rejected device request and
  the `?renderer=webgl` override also started WebGL 2 and fetched the GLB once.
  A deliberately stalled adapter request triggered the first-frame timeout;
  destroying the WebGPU device after a successful frame switched to WebGL 2
  without refetching the board.
- The current Use.GPU and WebGL 2 checks exercised both close-ups, the ink
  toggle, keyboard orbit, zoom, and a pixel-identical Home reset with the
  keyboard focus outline excluded. At 390 × 844 there was no horizontal
  overflow. The successful Use.GPU path did not request `webgl.js`.
- All four stills decoded and selected correctly on `file://`, with both
  graphics APIs disabled, after WebGL context loss, on an HTTP 404 for the
  GLB, and with `?renderer=stills`. The explicit stills and local-file paths
  did not request the GLB or either renderer. Hardware GPU performance and
  other browser engines remain unmeasured.
- A separate page check imported `createStage` from `webgl.js`, positioned two
  named GLB groups, verified rendered pixels and disposed the stage.

Model SHA-256: `694a8dd306b853e22d0b95209f346b64f4160b60994e4bbcd6c9be190db6e0a5`.
