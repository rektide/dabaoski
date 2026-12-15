---
type: Design
title: "Dabao on the turntable"
description: "Static Use.GPU viewer for the branded SolidCraft assembly, camera and lighting choices, and browser evidence."
resource: /use-gpu/README.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-15"
sources:
  - resource: "opencode://ses_d84b8bcc2ffeejmZIGoum1xn6z"
    title: "Inspected the GLB and upstream renderer, built the interactive shot and tested it in Chromium"
  - resource: "opencode://ses_d8948c2a5ffeVlS3GwtH3Pcfy8"
    title: "Linked the gallery, clarified local-file fallback and verified the round trip with updated captures"
  - resource: /dabao/README.md
    title: "Board reference, materials, assembly, switch and logo provenance"
  - resource: /dabao/branded.glb
    title: "SolidCraft 0.60.2 glTF 2.0 assembly used for the browser shots"
  - resource: "https://gitlab.com/unconed/use.gpu/-/tree/d1c9ebc695c5949c7994b5afe7a23c7988a13fa1/packages/gltf"
    title: "Upstream glTF sources compared to the local archive"
  - resource: "https://gitlab.com/unconed/use.gpu/-/blob/c2c0d761ef25e0b4e9fdfd95367d06a3d11f8373/packages/app/src/pages/geometry/gltf.tsx"
    title: "Native Use.GPU GLTFData and GLTFModel scene example"
---

# Dabao on the turntable

[Open the viewer](index.html) · [Download the model](../dabao/branded.glb) · [Board notes and hardware license](../dabao/README.md#geometry-and-provenance)

![Browser capture of the green Dabao angled toward its USB-C end](turntable.webp)

Serve **the repository root**. The page at `/use-gpu/` uses the same origin for
the model, cutout and fonts. The browser bundle is checked in; no dev server,
CDN, package install or build step is needed to see it.

```sh
python3 -m http.server 8000 --bind 127.0.0.1
```

Open <http://127.0.0.1:8000/use-gpu/>. Use HTTPS away from localhost. Drag or
use arrow keys on the focused board to turn it over. Pinch, scroll or use
the zoom buttons or +/− keys. **USB-C** looks into the socket. **Logo** reads
the mark upright; uncheck **Silkscreen** to see the bare mask. **Reset view**
or Home restores the camera independently of the ink.

**Gallery** goes back to the [contact sheet](../index.html#artwork), including the
[Dabao portraits](../dark-frames/README.md). Opening the viewer as a local file
shows the cutout and serving instructions instead of trying to fetch the GLB.

## Making the shot

The board floats over warm paper. The type, controls and shadow under the
cutout are HTML/CSS. The [camera](camera.ts) starts with USB-C at left on a
wide stage and at the top on a tall one. A 94 mm camera radius and a variable
field of view let the lens get close without crossing the parts. The original
root rotates the board into Y-up and converts millimetres to metres; the
imported STEP subtree has its own placement matrix. Both stay in the scene.

The [renderer](viewer.tsx) feeds the fetched binary directly to `GLTFData`.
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
Software rasterization is slow, especially while dragging. The model has no
trace maps: the more detailed [overhead fallback](../dabao/branded.svg) uses
the separate [Blender cutout](../dabao/README.md#working-with-the-files).
It is visible before startup and on missing WebGPU, load failure or device loss.

## Rebuilding

From the repository root, with Node 26.14.0 and pnpm 12.16.1 as tested:

```sh
pnpm --dir use-gpu install --frozen-lockfile
pnpm --dir use-gpu check
pnpm --dir use-gpu build
```

[Build source](build.ts) produces `viewer.js` and [third-party notices](notices.txt).
Keep those together. It excludes the unused glyph and tangent WASM paths:
labels are DOM text and this model has no UVs or normal maps. Revisit the
build before enabling GPU text or generated tangents.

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

The original interaction checks used Playwright Core 1.66.0; the updated WebP
captures followed the gallery link with Playwright 1.58.2. Both used Chrome
Headless Shell 160.0.8195.19 on Linux with software WebGPU (SwiftShader).
The test server served the repo over loopback. For this
headless setup the launch arguments were:

```text
--enable-unsafe-webgpu --use-angle=swiftshader --enable-unsafe-swiftshader
--enable-features=Vulkan --use-vulkan=swiftshader --disable-vulkan-surface
```

- At 1344 × 840 the page fetched `../dabao/branded.glb` once. A draw probe
  counted 258 color draws and 224,808 vertices in the whole-board view.
  In the Logo view, frustum culling reduced that to 54 draws; hiding the
  12 ink meshes reduced it to 42. In a separate run without the probe the
  two 1290 × 641 canvas captures differed only in a 321 × 375 region at
  (490, 130), covering the emblem and wordmark.
- Dragging and scrolling changed the canvas pixels. Pressing Home restored a
  byte-identical canvas PNG. At 390 × 844 the board turns upright, with no
  horizontal page overflow. This tested the layout, not physical touch input.
- Hiding `navigator.gpu` and returning HTTP 404 for the GLB both produced the
  still with the interactive controls hidden. System Chromium 155 could read
  the rendered pixels from the canvas but omitted them from page screenshots
  in this headless configuration. The captures above use Headless Shell.
  Hardware GPU performance and other browser engines remain unmeasured.

Model SHA-256: `694a8dd306b853e22d0b95209f346b64f4160b60994e4bbcd6c9be190db6e0a5`.
