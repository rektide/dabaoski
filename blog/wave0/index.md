---
type: Index
title: "OpenSK meets Xous — le-baoski, opening series"
description: "Reading order, evidence notes and authoring handoffs for the independent le-baoski campaign drafts."
resource: /blog/wave0/index.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-13 }
sources:
  - { resource: "opencode://ses_d930e056fffeVGOWId7pPDKo66", title: "Campaign direction, reader primer, editorial assembly, private draft handoff and offline Firefox scene checks" }
  - { resource: "agy://9b417bb9-bae3-46a0-b35e-c2c348ee1125", title: "Original campaign planning and request for independent writing" }
  - { resource: /blog/wave0/lead0.gpt63a.mdx, title: "Launch article" }
  - { resource: /blog/wave0/using-a-key0.gpt63a.mdx, title: "Everyday reader’s route into security keys" }
  - { resource: /blog/wave0/xous0.gpt63a.mdx, title: "Day 2 Xous screenplay" }
  - { resource: /blog/wave0/ctap0.gpt63a.mdx, title: "CTAP course and native extension subpage" }
  - { resource: /blog/wave0/system0.gpt63a.mdx, title: "The port, seen through a returning credential" }
  - { resource: /blog/kit/design0.gpt63a.md, title: "Author interface and intended behavior of the illustrations" }
  - { resource: /blog/kit/xous/feedback0.gpt63a.md, title: "The Xous writer’s consumer account and source-to-illustration handoff" }
  - { resource: "opencode://ses_d92a96153ffe6I34Qs5PLxSyYl", title: "Additional viewport tests and locked predictions after writer feedback" }
  - { resource: "opencode://ses_d92b46f9fffeTWx3gbCYQAl2yK", title: "Same-draft saves, verification of all 58 block identities on revision, and live mobile reader checks" }
---

# OpenSK meets Xous

The `.mdx` files are unbound Leafbud sources. The companion notes are for
writers and reviewers. The order below is a reading order, not a release log.

## Opening

1. **Day 1 · [OpenSK meets Xous: le-baoski, a security key in four processes](lead0.gpt63a.mdx).**
   Start with a signature crossing a process boundary. Press Cancel while the
   key waits. Who is still listening? [Host reproduction and sources](lead0.gpt63a.md).
2. **A gentler way in · [Can I unplug my security key now?](using-a-key0.gpt63a.mdx).**
   Follow a sign-in and account for what stays on the site, in the browser and
   in your pocket. [Reader question and evidence](using-a-key0.gpt63a.md).
3. **Day 2 · [Meet Xous: the reply that beats your finger](xous0.gpt63a.mdx).**
   Stop just before the tap. One reply has already arrived. What could it mean?
   [Screenplay and source notes](xous0.gpt63a.md) · [Try the two scenes](#try-the-two-scenes).

## Go deeper

- **[A crash course in CTAP](ctap0.gpt63a.mdx).** One key, three accounts,
  only one match. Includes a linked Leaflet page covering all nine extensions
  in CTAP 2.2 §12. [Test conditions and standards comparisons](ctap0.gpt63a.md).
- **[OpenSK meets Xous: the system design of le-baoski](system0.gpt63a.mdx).**
  Trace a 241-byte credential ID through the four processes. Who gets to see
  what’s inside, and what still has to survive a reboot?
  [Source map and experiment boundaries](system0.gpt63a.md).

## Try the two scenes

From `blog/kit/`, run `pnpm install --frozen-lockfile` and then
`pnpm preview xous/post.json` to open the local preview. The
[placement plan](../kit/xous/post.json) adds illustrations to a generated
copy. The native article above also works on its own.

- **[Two slips](../kit/xous/slips.ts)** — take the reply, touch the key,
  then wind back the touch. Which slip stays on the desk?
- **[Two lamps](../kit/xous/lamps.ts)** — predict what the reader will
  see. Lend the page and return it. Watch the nick in the paper.

**Leaflet draft · 2026-12-13.** The owner can find *Meet Xous: the reply
that beats your finger* in [Leaflet Home](https://leaflet.pub/home). The
first illustrated cut in the [writer's report](../kit/xous/feedback0.gpt63a.md)
showed a jump when the prediction disappeared. The revised kit at `bf293ca0`
keeps it visible and locked. In the saved draft, **Show loan → Return page**
moved 0 px for both guesses and no guess at a 390 px viewport (Chromium,
emulated touch and reduced motion). The same 58 blocks survived the update.
The prose was also readable with scripts off. This was an editor check,
not publication or a physical phone test.

## For writers

- [Reader key](reader-key.md) — who a post is for, where to rejoin after an
  optional section, and what must survive without a running illustration.
- [Leaflet draft handoff](leaflet-drafts.md) — prepare an unbound source,
  create one standalone draft, then update and verify that same draft.
- [One stage, two slips](../kit/design0.gpt63a.md) — design for step-by-step
  interactive scenes. The first Xous cut at `a2a015b5` is the linear version
  saved in Leaflet before any toolkit work.
- [Scene kit](../kit/README.md) — build a new illustration or run the
  [Xous interaction checks](../kit/xous/journey.ts). The [writer's
  feedback](../kit/xous/feedback0.gpt63a.md) explains the choice of heights.
