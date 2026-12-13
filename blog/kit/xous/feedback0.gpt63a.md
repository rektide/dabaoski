---
type: ConsumerAccount
title: "Two slips, two lamps — using the post kit for Xous"
description: "What the screenplay needed, what survived the real sandbox, why width sampling matters and how to reproduce the offline handoff."
resource: /blog/kit/xous/feedback0.gpt63a.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-13"
sources:
  - resource: "opencode://ses_d92b4a057ffeRQxbpffz0jzRK5"
    title: "Original Xous screenplay, then Lit drawings, reader journeys, screenshot review and local handoff"
  - resource: /blog/wave0/xous0.gpt63a.md
    title: "Original art direction and two tests of fit"
  - resource: /blog/kit/README.md
    title: "Author guide and frame measurement instructions"
  - resource: /blog/kit/design0.gpt63a.md
    title: "Stage, navigation and delivery contract"
  - resource: /blog/kit/xous/journey.ts
    title: "Reader actions and invariants exercised in packed frames"
  - resource: /blog/kit/frames.ts
    title: "Sandbox constraints, width cases and height checks"
  - resource: /blog/kit/xous/post.json
    title: "Source, placement and chosen heights"
  - resource: "file:///home/rektide/archive/GoogleChrome/modern-web-guidance/skills/modern-web-guidance/guides/user-experience/natural-interactions.md"
    title: "Modern Web Guidance on transform and opacity, reduced motion and keyboard reachability"
---

# Two slips, two lamps

**Keep the scene API. Let the writer add test widths.** The [original commission](../../wave0/xous0.gpt63a.md#what-i-need-from-the-kit) had two physical tests: the receipt survives rewind; the sheet never moves. Both worked with the [kit](../README.md) at `7df98b5db766e45994d2c2f5d58ba23a220dd08d`. Art, plan and journey: `69e76ada0e2017564be4594403d96269a858eef6`.

## What it felt like to use

- **[Slips](slips.ts).** I expected to need a history stack for a rewind that leaves one thing exactly where it was. An edge back to `open` plus `say` did it. Two hovers change the live caption turn without replaying the arrival. A persistent SVG group keeps the ticket planted; the folded note recedes, the ledger clears and the finger lifts. The same thread can be followed left-to-right and back on the extra routing diagram from 600 px up.
- **[Lamps](lamps.ts).** I expected to have to reset a guess myself. Previous keeps it, Replay clears it, and an unguessed loan works. One drawn sheet stays under both rigs. The departing cone fades over 115 ms; the next starts after 130 ms. A paused 125 ms frame shows the dark interval. Reduced motion goes straight to the new reading light. The final state needs no action button: focus lands on Previous.
- **Illustration review mattered.** The first print let a cuff cross the seam, an envelope cover the ends of “Confirmed” and a light wash out its own label. I clipped the hand to its desk, lowered the envelope lip and gave the lettering dark paper backs. The [shared stock](print.ts) is a tiny SVG tile, with no font or image fetch. The kit’s `still`/`motion` split let me adjust the print before touching the timing.

## Smallest useful change for the builder

The [guide](../README.md#pack-and-try-a-draft) says to pick a height just above the tallest normal still. The [runner](../frames.ts) samples 320, 390 and 720 px. I would have chosen too small a margin from that alone. **Let `test:frames` accept optional additional normal, reduced-motion widths**, e.g. `FRAME_WIDTHS=280,599,600,1024`, running the same journey and `checkStill`. The proposed variable is not implemented. No new browser API or scene field needed.

To reproduce today: open the local preview at 599 CSS px, measure the first frame’s `document.body.getBoundingClientRect().height` inside its own frame, then widen by one pixel. The stacked desks need **683 px** (rounded up); the side-by-side desks with routes need **511 px**. The largest standard Slips sample was **673 px**. At 280 px, open the check: two actions wrap, so that still is taller than the first. For Lamps the tallest standard sample was 684 px; wider padding took it to 688 px at 1024. The editor’s outer width is a poor proxy for a frame’s available width.

One ergonomic limit for the designer: try **Show loan** at 320 px. The optional radio group leaves the layout. The next action moves up about 140 px; keyboard focus follows, a stationary finger does not. The returned beat has an empty action row and the fixed frame leaves space below the card. I’d watch this in the actual reader before adding any layout option. The stage itself stays fixed.

## Local handoff and reproduction

[Source](../../wave0/xous0.gpt63a.mdx) at `a2a015b5463510eda72462f73d1c960cd14e7871`, SHA-256 `499b116e2a8cb1d23e9acf021ac129cb4169c0d93078ed775d4e303beca6a684`. [Plan](post.json): after “You get to decide when the finger comes down.” under **The reply that beats your finger** (700 px); after “No button or sign-in required.” under **A page under two lamps** (712 px). Removing the two standalone blocks with their added line breaks restored the source byte for byte. The source keeps all linear beats.

From `blog/kit/` with installed dependencies:

```sh
TMPDIR="$HOME/.cache/opencode/tmp" pnpm check
node pack.ts xous/post.json
pnpm test:frames xous/post.json
```

From the repository root:

```sh
leafbud check --root . "$PWD/.test-agent/kit/xous/upload.mdx"
```

All passed. The [journey](journey.ts) exercises keyboard and touch, repeated hover, interrupted rewind, both predictions and none, navigation, frame exit by Tab, DOM identity and page-relative bounds. Chromium’s opaque-origin sandbox saw no unexpected network requests or script errors. No horizontal overflow in the standard matrix. At 320 px with doubled root text the tallest cards were 1,119 and 1,303 px; vertical scrolling is needed. Additional normal stills at 280, 520, 599, 600 and 1024 px fit. These are sampled Chromium results; I did not exercise the live editor’s overlay, deployed reader, a physical touch screen or a screen reader.

Ignored directory `.test-agent/kit/xous/`: `preview.html`, `upload.mdx` (111,155 bytes; 58 blocks; SHA-256 `4e86cef6ea40a03909de702d7eccebaf628c53f2b88b76a9f6b19c88c738b5a6`). Local inspection extras: `screens/320-slips-3.png`, `screens/720-slips-3.png`, `screens/280-lamps-1.png`, `screens/slips-film.png` and `screens/lamps-film.png`. The film sheets are sampled animations, not live recordings. The scratch capture helpers and images are not packer outputs. The candidate remains unbound; the draft owner handles reconciliation.
