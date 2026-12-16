---
type: Guide
title: "Afterglow · Dabaoski introduction"
description: "The landing page and five articles, shared navigation, live and offline lighting, border comparisons and publishing the Markdown source."
resource: /afterglow/README.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-16" }
sources:
  - { resource: "opencode://ses_d838ae3efffeJpUynnIgTwi9LM", title: "Framed the floating Dabao, captured registered posters and verified the delayed WebGPU, WebGL and cutout handoffs" }
  - { resource: /afterglow/room.js, title: "Load gate, pause, dissolve and hover clock" }
  - { resource: /afterglow/stage.js, title: "Shared pose, asset paths, renderer selection and first-frame checks" }
  - { resource: /use-gpu/scenes/gpu.tsx, title: "Use.GPU model matrix, Afterglow lights and completion of the display pass" }
  - { resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q", title: "Drew the compact Dabaoski masthead and verified the translucent shared header across the landing page and five articles" }
  - { resource: "opencode://ses_d83a81695ffeXDqQlTD50rfIJ6", title: "Rebuilt the introduction and shared reading navigation, reviewed browser proofs and documented the six-page build" }
  - { resource: /afterglow/navigation.template, title: "Shared Pandoc header for the landing page and five articles" }
  - { resource: /afterglow/navigation.css, title: "Brand, sticky treatment and target clearance" }
  - { resource: /afterglow/room.css, title: "Camera framing, overlay and article list" }
  - { resource: "opencode://ses_d83f0ab2cffec6YmyLdkk0N7BC", title: "Composed Afterglow, staged the room and execution detail, and checked local-file and HTTP reading and playback" }
  - { resource: /afterglow/index.md, title: "Copy, source notes and reader destinations" }
  - { resource: /afterglow/art/README.md, title: "Nightcap framing and the Oxblood print" }
  - { resource: /design/materials0.gpt63a.md, title: "Scene registration, hardware, type and print choices" }
  - { resource: /design/pinout/README.md, title: "Reader context and why the short plates need a running-system view" }
  - { resource: /pinout/README.md, title: "Articles, editable preview and Pandoc publishing precedent" }
  - { resource: /diagrams/README.md, title: "Plate addresses, G2 lens and evidence" }
  - { resource: /xous-diagrams/README.md, title: "Xous diagram addresses, scope and route comparison" }
  - { resource: /xous-diagrams/flow.ts, title: "The two arrival schedules and exact step identities" }
  - { resource: /use-gpu/webgl.ts, title: "Turntable studio, draw interface and GLB grouping" }
  - { resource: /use-gpu/scenes/layers.ts, title: "Key change: one transparent canvas and one still per model" }
  - { resource: /use-gpu/scenes/scene.ts, title: "Orbit and model axes in metres" }
  - { resource: /hardware/README.md, title: "Long-shackle lock orientation and dimensions" }
  - { resource: /carpet/README.md, title: "Horizontal border registration and room scale" }
  - { resource: "file:///home/rektide/archive/GoogleChrome/modern-web-guidance/skills/modern-web-guidance/SKILL.md", title: "Modern Web Guidance: motion, offscreen rendering, image priority, responsive layout, semantics and accessibility" }
---

# Afterglow

Open [the introduction](index.html) directly, or serve the repository
root and visit [Afterglow on localhost](http://localhost:8000/afterglow/).
Keep the neighboring directories with it. The page is static HTML;
without JavaScript it opens on the board and all the reading links work.

## Reading routes

**[It really ties the identity together.](index.html#intro)** The two
Jeffrey Lebowskis carry the problem of mistaken identity into one league’s
website. The [sign-in example](index.html#sign-in) explains what the site
can verify and [what to expect at the computer](index.html#using-the-key).
The [board result](index.html#linux) comes before the engineering choices:
the reboot on hardware used saved IDs and predates the bare touch input.

The [four services](index.html#firmware) describe a specific build.
[Build choices](index.html#builds) cover [touch](index.html#touch),
[credential policy](index.html#storage) and [service alternatives](index.html#services).
The [five articles](index.html#articles) follow the order in the
[article generator](../pinout/render.lua). Keep their titles, prints and
targets paired when editing the list. The earlier `#pinout` fragment
also reaches this list. See the [article guide](../pinout/README.md)
for editing, the reader key and the plate index.

The [interactive diagrams](index.html#xous) follow one assertion through
[the wiring](../xous-diagrams/index.html#wiring). Compare [step 30](../xous-diagrams/index.html#early)
and [step 31](../xous-diagrams/index.html#race): keep the order of the
two inputs, change when the worker checks. Follow the successful path
to [the signing loan](../xous-diagrams/index.html#lend). The diagrams
reconstruct the source; [cancelling a registration](../pinout/waiting.html)
is a different operation with a host test.

The [manuscript](index.md) keeps evidence and author references in its
frontmatter. The [template](page.template) publishes just the public
title, description and article, with the room and references. Both templates
include [the same header](navigation.template) and [navigation CSS](navigation.css).
The League portrait and the reverse [Masthead cut](../logos/README.md#masthead)
of **The Little Dabaoski** link home. The bar uses a half-opacity tint with
backdrop blur, and the labels have dark edges for contrast over the room
and article paper. Text links use local fragments here and explicit sibling
paths on the articles.

The [footer](page.template) links to the public
[firmware repository](https://github.com/rektide/dabaoski). The manuscripts retain
their original source paths and revisions for the experimental results.

## Compare and edit

Use the **Border** menu at the foot of the page to switch without losing
your place. The choice updates the URL where browser history permits.

| Query | Treatment |
| --- | --- |
| [Wool](http://localhost:8000/afterglow/?border=wool) | Default. The [original selvedge](../rug/selvedge.webp) turned a quarter turn and mirrored on opposite edges. |
| [Circuit](http://localhost:8000/afterglow/?border=trace) | [Pinout's circuit flowers](../pinout/binding.svg) in the same positions. |
| [Kilim](http://localhost:8000/afterglow/?border=kilim) | Horizontal [Tailwind diamonds](../tailwind/weave.svg). |
| [None](http://localhost:8000/afterglow/?border=none) | Unbound paper. |

[Edit the introduction](http://localhost:8000/afterglow/?editable=true&border=wool#intro)
or add `?editable=true` to `index.html` on disk. Clicking text places
the caret, including in links. Use Ctrl/⌘+Z to undo. The changes live only
in the open document. Play and the border menu still operate. To keep
a revision, change [index.md](index.md) and run this from the repository
root with Pandoc 3.1.11.1:

```sh
pandoc afterglow/index.md -f markdown-implicit_figures --template=afterglow/page.template --wrap=none -o afterglow/index.html
pandoc lua pinout/render.lua
pandoc lua pinout/render.lua --check
rkt check --okf afterglow/index.md afterglow/README.md
```

Rebuild both outputs after editing the shared header. For a copy-only
change to the introduction, just the first command regenerates its HTML.

## The shot

The [room and print](art/README.md) stay still. The set keeps the 2:1
camera plate even when cropped. Leave the patch at x 25–30%, y 13–22%
clear for the glass. The shadow is a separate, soft patch over the rug.
[Room CSS](room.css) registers both canvases to the same 3:2 aperture.
The translucent panel and room share a grid cell. On narrow screens,
the carpet continues behind the panel below the controls. The
[turntable](../use-gpu/index.html) takes the board out of the dissolve.

### From poster to playback

The [opening board](board.webp) is an ordinary image in the HTML.
[Playback](room.js) waits for **both window load and three seconds since
navigation started**. If load takes five seconds, the stage can start at
five seconds. The page must be visible, with the turn in view. **Pause**
before that point cancels autoplay. Reduced motion starts paused. **Play**
opts in; it respects the same startup gate. Pausing during the warmup keeps
the poster in place, even if both models finish loading.

The [stage](stage.js) fetches the [Dabao](../dabao/branded.glb) and
[padlock](../hardware/padlock.glb) once and requests a WebGPU adapter.
The [Use.GPU scene renderer](../use-gpu/scenes/gpu.tsx) draws both subjects
on transparent canvases at their poster poses. The handoff waits for both
GPU submissions to finish. It blends the still into the live frame over
650 ms **before** starting the roll. The two layers share a 36 mm vertical
aperture, the back-left lamp, window fill and red bounce. The lock scales
to the length of the PCB; this isn't a physical size comparison.

As in [Key change](../use-gpu/scenes/README.md), whole images dissolve
so hidden parts stay hidden. A twelve-second loop slows at the two face-on
views. The lift and shadow follow the same clock. Pausing, leaving the
viewport or hiding the tab suspends it. Steps are capped at 100 ms; slow
software rendering can stretch the cycle considerably.

- An absent or failed WebGPU adapter, device or first frame falls back to
  the turntable's [WebGL 2 studio](../use-gpu/webgl.ts), with the same
  transforms but different reflections. Each backend has 15 seconds to
  deliver both frames. [Force WebGL](http://localhost:8000/afterglow/?renderer=webgl).
- If a GLB fails, neither renderer works, or the live device or context
  is lost, the two posters take over with a perspective tilt and dissolve.
  A local file or [forced cutouts](http://localhost:8000/afterglow/?renderer=stills)
  skips all 3D requests. Without scripting the board stays still.
- `?pose=board` or `?pose=lock` parks on the selected still. Add a renderer
  to park on the live [board](http://localhost:8000/afterglow/?renderer=webgpu&pose=board)
  or [lock](http://localhost:8000/afterglow/?renderer=webgpu&pose=lock).
  To recapture the posters, verify `gpu.js` loaded without `webgl.js` and
  wait for `.turn.live`. Capture the visible canvas alone with alpha at
  1440 × 960, retaining transparent margins. Encode as WebP at quality 94.

Keep `stage.js` beside `room.js` and ship the [scene bundle](../use-gpu/scenes/gpu.js)
and [notices](../use-gpu/scenes/notices.txt) along with the turntable files.
GLBs resolve relative to the stage module so the public homepage can also
use it. Follow the [scene build](../use-gpu/scenes/README.md#browser-checks-and-rebuild)
after changing the WebGPU lights or matrix handling.

### Execution detail

[The execution detail](xous-flow.webp) is a lossless WebP crop from the
[actual workbench](../xous-diagrams/index.html#race). At 1410 × 950 CSS
pixels and 2× device scale in Chromium, scroll the execution view until
step 23 sits just below the lane headings. Keep the headings, the action
column and the first seven lanes through step 32, ending at the right
edge of Presence. The linked image opens the selected row.

## Browser checks

On 2026-12-16, Playwright exercised the six pages in Chromium and Firefox.
HTTP layout checks covered 320–1920 CSS pixels, keyboard skips, sticky
clearance, the glass and the playback controls. File and HTTP checks
covered editing and undo, borders and a script-free trip from the article
list through all five pages and back home. Chromium also exercised both
live models, the file cutouts, Play/Pause and reduced motion. See the
[article checks](../pinout/README.md#browser-checks) for navigation and
markup checks. These checks concern the website; the [manuscript](index.md)
cites the evidence for the firmware.

The Dabaoski masthead was checked in Chromium at 320, 390, 800 and 1440 CSS
pixels, and in Firefox at 320 and 1440. Both browsers exercised all six
reading pages over HTTP and from disk, including keyboard skip links, the
`?editable=true` routes and script-free navigation.

For the poster handoff, Playwright checked the branded layout at 17 widths
from 280 to 1920 CSS pixels. Chrome Headless Shell 160 with
[SwiftShader](../use-gpu/README.md#browser-evidence) ran Use.GPU. Chromium
155 with its default null adapter ran WebGL 2. Both completed the roll to
the lock and back. These were browser viewports and software renderers,
not measurements of a hardware GPU or physical phone.

- On the 390 × 844 WebGPU run, `stage.js` started at 3001 ms. Both queue
  completions preceded the first blend step. At 2× screen scale, the poster
  and registered live board differed by a mean absolute 1.6 levels per RGB
  channel (out of 255) in the 690 × 450 px crop at (40, 220). The midpoint
  differed from the average of the endpoints by 0.53 levels. The pose stayed
  fixed until the handoff finished.
- Delaying an image held window load to 4543 ms. The first stage request
  began at 4544 ms. Pausing before the gate suppressed the requests; pausing
  during a delayed model fetch kept the still visible. Reduced motion,
  offscreen suspension, a simulated visibility change, resize and both
  parked poses were also exercised.
- A rejected adapter reached WebGL 2. Missing hardware data, unavailable
  3D APIs and forced device or context loss reached cutouts. The local file
  and explicit cutouts made no 3D requests. A script-free page showed the
  board without a playback button. The shared scene player and turntable
  also rendered their own views with WebGPU.
