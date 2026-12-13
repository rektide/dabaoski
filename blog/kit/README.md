---
type: Guide
title: "Post scene kit"
description: "Author an inline Lit illustration, run it in the local reader sandbox, and pack a native Leafbud MDX draft."
resource: /blog/kit/README.md
status: draft
generated:
  by: "model:openai/gpt-6.2-sol"
  at: "2026-12-13"
sources:
  - resource: "opencode://ses_d92a96153ffe6I34Qs5PLxSyYl"
    title: "Kit implementation, offline verification, extra test widths and locked predictions for Xous"
  - resource: /blog/kit/design0.gpt63a.md
    title: "Author interface and reader sandbox contract"
  - resource: /blog/wave0/xous0.gpt63a.md
    title: "The writer’s illustration and interaction requirements"
  - resource: /blog/kit/xous/feedback0.gpt63a.md
    title: "Consumer account of the width breakpoint and frame-height measurements"
---

# Post scene kit

One entry module supplies the drawing and manual beats for one illustration.
The kit gives it a stage, a live caption, optional prediction, and keyboard-
and touch-operable controls. The built copy inserts one standalone `<Html>`
block per picture into an otherwise byte-identical linear draft.

## Run

From `blog/kit/`, with Node ≥22.18 and pnpm:

```sh
export TMPDIR="$HOME/.cache/opencode/tmp"
pnpm install --frozen-lockfile
pnpm check
pnpm preview fixture/post.json
```

`check` type-checks the sources, generates and checks the Custom Elements
Manifest, verifies packing, and runs the [folded card journey](fixture/journey.ts)
in Chromium. `CHROMIUM` can override `/usr/bin/chromium`. `preview` packs and
opens the local HTML with `xdg-open`; its path is also printed.

## Author one picture

Use [`fixture/card.ts`](fixture/card.ts) as an example. From a picture directory,
`import { mount, html, svg, css } from "../scene.ts"` and call `mount<Beat>()` once.
Supply `title`, `start`, a definition of each beat (`caption`, `actions`, optional
`previous` and `prediction`), `draw({ beat, from, guess })`, `still` and optional
`motion`. The [full contract](design0.gpt63a.md#what-the-writer-imports) describes
the beat graph.

- Return the same outer Lit template in `draw` and keep lasting props in
  that markup. Use `.stage[data-beat="…"]` / `[data-from="…"]` for visual
  states. Initial load and Replay have no `from`; a self-loop leaves `from`
  alone so a repeated observation can leave the artwork alone.
- Put the complete ending pose in `still`. Use `motion` for short CSS
  transitions; the kit wraps it in the reduced-motion preference query.
  `--paper`, `--ink`, `--accent`, `--travel` and `--ease` are available in
  the stage. The stage is inert; include the meaning of your art in the
  visible captions. Inline SVG, local source and data images work in the
  sandbox.
- Give each action a distinct label within its beat. Buttons with the same
  label across beats keep their DOM identity. `say` replaces that turn’s
  caption; Previous follows the explicit edge and restores the destination
  caption. Predictions update `guess` without changing the caption turn. A
  later caption function receives the guess, Previous preserves it, and
  Replay clears it. To keep the choice visible for comparison on a later
  beat, reuse the same prediction prompt and options with `locked: true`.
  The disabled group shows the existing selection and keeps the same space.
  A beat without `prediction` shows no group.

## Pack and try a draft

Copy the [example plan](fixture/post.json). Paths are relative to the plan.
Use an unbound linear `leafbud-mdx/5` draft, its exact plain-text H2, and the
exact source spelling of the last sentence of one paragraph in that section.
Set the frame `height` in CSS px (16–1600). Build always starts from the draft
and writes to `.test-agent/kit/<plan-directory>/` at the repository root.
Choose a separate plan directory for each set of outputs.

```sh
node pack.ts xous/post.json
pnpm preview xous/post.json
pnpm test:frames xous/post.json
```

The preview runs the decoded upload blocks in opaque-origin iframes. The
generic frame test checks the first still of each picture at 320, 390 and
720 px, and at 320 px with touch enabled or root text doubled. For interactive
coverage, place `journey.ts` beside the plan and default-export an `async`
function typed as `Journey` from [`frames.ts`](frames.ts). It receives
`{ page, frames, width, motion, touch, textScale, checkStill }`. `frames` is in
article order; when a beat has rendered, call `await checkStill(frame)` to
assert its fit and get its content height in px. Use your own locators to test
persistent props, captions and paths. Set the plan height just above the
tallest normal-size still; enlarged text may scroll vertically.

Add widths when an illustration changes layout between the standard samples:

```sh
FRAME_WIDTHS=280,599,600,1024 pnpm test:frames xous/post.json
```

The added cases run the same journey at normal text size with reduced motion
and no touch emulation. `FRAME_WIDTHS` takes comma-separated whole CSS-pixel
widths (1–10,000,000, Chromium’s limit). Spaces around values are fine;
repeats and widths already in the standard set are skipped. The
[Xous consumer report](xous/feedback0.gpt63a.md#smallest-useful-change-for-the-builder)
shows why the still at 599 px matters even when the one at 600 px fits.

From the **repository root**, check the generated candidate offline:

```sh
leafbud check --root . "$PWD/.test-agent/kit/xous/upload.mdx"
```

The pack command prints byte counts and SHA-256 digests. Keep the plan and
entries in version control; the built candidate, preview and manifest are
scratch output.
