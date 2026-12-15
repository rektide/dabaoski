---
type: Guide
title: "Afterglow · A security key, inside out"
description: "Reading routes through the introduction, live and offline lighting, border comparisons and publishing the Markdown source."
resource: /afterglow/README.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
sources:
  - { resource: "opencode://ses_d83f0ab2cffec6YmyLdkk0N7BC", title: "Composed Afterglow, staged the room and execution detail, and checked local-file and HTTP reading and playback" }
  - { resource: /afterglow/index.md, title: "Copy, source notes and reader destinations" }
  - { resource: /afterglow/art/README.md, title: "Nightcap framing and the Oxblood print" }
  - { resource: /design/materials0.gpt63a.md, title: "Scene registration, hardware, type and print choices" }
  - { resource: /design/pinout/README.md, title: "Reader context and why the short plates need a running-system view" }
  - { resource: /pinout/README.md, title: "Articles, editable preview and Pandoc publishing precedent" }
  - { resource: /diagrams/README.md, title: "Plate addresses, G2 lens and evidence" }
  - { resource: /xous-diagrams/README.md, title: "Switchyard addresses, scope and route comparison" }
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

- **One USB key, four programs.** The room opens on the Dabao. The
  [turntable](../use-gpu/index.html) takes the board out of the dissolve
  for inspection. These are renders of the v3c presentation model.
- **Can you take back a touch?** The first feature goes straight into
  [Switchyard](../xous-diagrams/index.html#wiring). Compare [step 30](../xous-diagrams/index.html#early)
  and [step 31](../xous-diagrams/index.html#race): keep the order of the
  two inputs, change when the worker checks. Follow the successful path
  to [the signing loan](../xous-diagrams/index.html#lend). The schedules
  are readings of one assertion in source. Pinout's [registration](../pinout/waiting.html)
  is a different operation with a host test.
- **At a Linux prompt.** [Ask for GetInfo](../pinout/index.html) and
  compare [the two restarts](../diagrams/index.html#J2). The reboot on
  hardware used saved IDs and predates [PB12](../pinout/presence.html).
  [The account puzzle](../pinout/sign-in.html) uses simulated inputs.
- **What goes home with you?** [The signed bytes](../diagrams/index.html#D4),
  [the ID the site returns](../pinout/wrapped.html), [on-chip storage](../diagrams/index.html#G2)
  and [the experimental helper](../diagrams/index.html#I2) each have a
  different job. The [diagram book](../diagrams/index.html) has forty
  drawings with text and source notes.

The [manuscript](index.md) keeps evidence and author references in its
frontmatter. The [template](page.template) publishes just the public
title, description and article, with the room, navigation and references.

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
rkt check --okf afterglow/index.md afterglow/README.md
```

## The shot

The [room and print](art/README.md) stay still. The set keeps the 2:1
camera plate even when cropped. Leave the patch at x 25–30%, y 13–22%
clear for the glass. The shadow is a separate, soft patch over the rug.
[Room CSS](room.css) registers both canvases to the same 3:2 aperture.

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

[The execution detail](switchyard.webp) is a lossless WebP crop from the
[actual workbench](../xous-diagrams/index.html#race). At 1410 × 950 CSS
pixels and 2× device scale in Chromium, scroll the execution view until
step 23 sits just below the lane headings. Keep the headings, the action
column and the first seven lanes through step 32, ending at the right
edge of Presence. The linked image opens the selected row.

## Browser checks

Playwright in Chromium and Firefox exercised local HTTP and `file:` at
16 widths from 320 to 1920 CSS pixels, at ordinary and doubled root text
sizes. Checked page overflow, the glass inside the crop, keyboard skip and
Play/Pause, reduced motion, border changes, in-browser editing and undo,
and the selected steps at `#wiring`, `#early`, `#race` and `#lend`.
The script-free page kept its board and reading links.

Chromium also played the complete WebGL loop with both layers, returned
to cutouts after simulated context loss and resumed playback on returning
from the footer. The four plate links opened their respective figures.
Axe reported no violations at 390 and 1440 pixels. The HTML passed strict
html5lib parsing and the five external destinations returned HTTP 200.
These checks concern the website; the [manuscript](index.md) cites the
evidence for the firmware.
