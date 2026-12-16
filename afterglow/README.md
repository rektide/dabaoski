---
type: Guide
title: "Afterglow · Dabaoski introduction"
description: "The landing page and five articles, shared navigation, live and offline lighting, border comparisons and publishing the Markdown source."
resource: /afterglow/README.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:openai/gpt-6.2-sol#high", at: "2026-12-16" }
sources:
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

[Playback](room.js) uses the turntable's compiled [WebGL 2 stage](../use-gpu/webgl.ts)
with the [branded board](../dabao/branded.glb) and [padlock](../hardware/padlock.glb).
Like [Key change](../use-gpu/scenes/README.md), it dissolves complete
images rather than changing the opacity of individual components.
Here both models roll about the long axis. The lock scales to the length
of the PCB for the transition; it isn't a physical size comparison. The
back-left key, window fill, colored ground bounce and a view-space tint
on the studio reflections belong to this shot.

The loop lasts twelve seconds at normal speed, slowing at the two
face-on views. Offscreen or hidden tabs suspend the clock. Reduced motion
starts paused and avoids loading the renderer until **Play**. Opening a
file or choosing [cutouts](http://localhost:8000/afterglow/?renderer=stills)
uses [board](board.webp) and [lock](lock.webp) with a perspective tilt
and dissolve. A lost context returns that layer to its cutout.

To replace the posters, park on the live [opening board](http://localhost:8000/afterglow/?renderer=webgl&pose=board)
and [lock](http://localhost:8000/afterglow/?renderer=webgl&pose=lock).
Capture the visible canvas alone with alpha at 1440 × 960, keeping all
the transparent margins. Encode as WebP at quality 94. For a different
second subject, the `lock` layer in the template, GLB path, orientation,
scale and poster in `room.js` are the points of substitution.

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
