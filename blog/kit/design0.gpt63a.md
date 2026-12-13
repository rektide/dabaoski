---
type: DesignNote
title: "One stage, two slips — a first post kit"
description: "Writer contract, first Lit and signals build, and a reproducible Leafbud 5 handoff for two interactive illustrations."
resource: /blog/kit/design0.gpt63a.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-13"
sources:
  - resource: "opencode://ses_d92acad6affe1DcAH7uh7gMdjw"
    title: "Commission, supplied reader sandbox constraints, API and integration design"
  - resource: /blog/wave0/xous0.gpt63a.md
    title: "Writer's direction, actions, captions and tests of fit"
  - resource: /blog/wave0/xous0.gpt63a.mdx
    title: "Native linear cut and insertion anchors"
  - resource: "https://github.com/lit/lit/blob/c42ee1e96b8fd61f7256f61d715daef572e76e52/packages/labs/signals/README.md"
    title: "SignalWatcher lifecycle and polyfill interoperability"
  - resource: "https://github.com/proposal-signals/signal-utils/blob/1b9b4be1d702e5627375d5ec6168eeaefec9c338/src/object.ts"
    title: "Shallow signalObject implementation"
  - resource: "https://github.com/wc-toolkit/cem-generator/blob/b6e02cb648b1073e1be14d83a77e0729d4563c09/README.md"
    title: "Custom Elements Manifest generation and Lit detection"
  - resource: "https://github.com/GoogleChrome/modern-web-guidance/tree/583b65a74d801452949eee62242c1e432b804b1e/skills/modern-web-guidance/guides"
    title: "Accessibility and motion: native controls, focus, live regions and static final states"
  - resource: "file:///home/rektide/src/leafbud/crates/document/mdx/src/parse.rs"
    title: "Leafbud Reader::props, Html and managed frontmatter"
  - resource: "file:///home/rektide/src/leafbud/crates/workflow/src/import.rs"
    title: "Offline check parses without preparing identities"
---

# One stage, two slips

**Draw one picture that can change its mind.** When I wind back the touch I should be able to keep my fingertip on the same torn `0` while the other slip folds away. In the [second experiment](../wave0/xous0.gpt63a.md#scene-two--two-lamps-second-priority), keep my fingertip on the nick in the paper. Only the light moves.

**Sol first:** in `blog/kit/` deliver one `<post-scene>`, the packer and a tiny neutral fixture exercising a choice, revisit and replay in a real frame. Hand that to the writer as soon as it works. Add optional prediction for Lamps next. **Writer:** own `blog/kit/xous/{post.json,slips.ts,lamps.ts}`, drawing, choreography, words, placement and final height. Start with Slips alone. The [screenplay](../wave0/xous0.gpt63a.mdx) remains the complete article; the [director's table](../wave0/xous0.gpt63a.md#scene-one--two-slips-first-build) supplies the copy.

## What the writer imports

One browser entry per picture. `import { mount, html, svg, css } from '../scene.ts'`; call `mount<Beat>({...})` once with a union of your beat names. Tags are Lit's. This is the whole contract:

```ts
type Scene<B extends string> = {
  title: string
  start: B
  beats: Record<B, {
    caption: string | ((guess?: string) => string)
    previous?: B
    actions: readonly { label: string; to: B; say?: string }[]
    prediction?: { prompt: string; options: readonly string[] }
  }>
  draw(view: { beat: B; from?: B; guess?: string }): TemplateResult
  still: CSSResult
  motion?: CSSResult
}
declare function mount<B extends string>(scene: Scene<B>): void
```

`draw` returns **the same outer tagged template** each time. Bind text and attributes on persistent props. The kit wraps it in `.stage[data-beat]` with `data-from` on transitions. Scope art CSS there. `still` must tell the complete truth with motion absent. The kit wraps `motion` in `@media (prefers-reduced-motion: no-preference)`. No animation callback advances the story.

| Beat | Actions in reading order | Previous |
| --- | --- | --- |
| `ready` | Begin check → `waiting` | disabled |
| `waiting` | Take reply → `open` | `ready` |
| `open` | Keep hovering → `open` with `say`; Touch the key → `touched` | `waiting` |
| `touched` | Wind back the touch → `open` with `say` | `open` |

`say` replaces the destination caption for this action only. Use the writer's two special lines for hovering and winding back. Previous follows the named edge and reads the destination caption; repeated hovering costs no extra steps. Replay returns to `start`, clears guess, override and `from`. Reject unknown targets. No ticking clock or history stack.

For Lamps use `predict → loan → returned`, Previous along the reverse edges. Only `predict` has a prediction: optional labelled native radios, no initial selection. Change the guess in place; let the radio announce it. Show loan is always enabled. Include the guess, if any, in the loan caption. Previous preserves it even back at `predict`.

## What makes it feel like one kit

- **Sol:** give the stage a quiet paper ground, ink, accent, fine rule and a low raised edge on real buttons. Share `--paper`, `--ink`, `--accent`, `--travel` (260ms), `--ease` (ease-out). Press settles the edge; focus gets a contrasting outline. Reserve caption and action space with minimums, never fixed text boxes. Use wrapping, ≥44 × 44 CSS px targets, system fonts and visible labels. Normal text contrast ≥4.5:1. Keep action choices equally legible.
- **Writer:** stack Sign-in, Xous seam and Presence at phone width; turn the seam vertical on wide screens. Reserve both slip positions from arrival. Lay down the pencil while the request travels; raise it as the stub returns. On touch dip the shadow, ink the ledger, then unfold the note, staggering short transform/opacity transitions. On rewind fold **only the note** away, lift the shadow and clear the result. Keep the stub planted. For Lamps, hold the sheet and both words still; extinguish one cone before lighting the other to the foot. Keep mapping labels outside the sheet in reserved space. No simultaneous access, score or approval badge.
- **Sol:** one named main, noninteractive art, visible caption, optional prediction, named buttons, Previous and Replay, in that order. Hide decorative art from assistive tech; writer puts every essential change in text. Keep one atomic `role="status"` caption mounted; replace just its inner span per action (Lit `keyed` with a turn number for repeated text). No second announcer. Retain focus on surviving controls; if the focused action disappears or becomes disabled, focus the first enabled story action, otherwise Previous then Replay, after render. Never steal focus on load. Tab must leave the frame normally.

Implement `SignalWatcher(LitElement)` from `@lit-labs/signals`, one `signalObject` from `signal-utils/object` per instance holding a replaceable snapshot `{beat, from, guess, say, turn}`. Read in render; replace once per click/change. Lock a single compatible `signal-polyfill` in the bundle (archived Labs requires `^0.2.2`, utils peers `^0.2.0`). No global store. Use descriptive element/property JSDoc; wire wc-toolkit CEM generation into `check` and assert it actually finds `post-scene` through the mixin.

## From small sources to a local handoff

Proposed commands from `blog/kit/` (Sol supplies scripts, lockfile and pinned tool versions):

```sh
pnpm install --frozen-lockfile
pnpm check
node pack.ts xous/post.json
pnpm preview xous/post.json
pnpm test:frames xous/post.json
leafbud check ../../.test-agent/kit/xous/upload.mdx
```

`post.json` is `{ "source": "../../wave0/xous0.gpt63a.mdx", "scenes": [...] }`, paths relative to the plan. Each row has `entry` (e.g. `slips.ts`), `height` (integer CSS px, 16–1600), `heading` and `after` (exact last sentence of introductory paragraph):

| Entry | Exact H2 text | `after` |
| --- | --- | --- |
| `slips.ts` | The reply that beats your finger | You get to decide when the finger comes down. |
| `lamps.ts` | A page under two lamps | No button or sign-in required. |

Require one matching section and one matching paragraph end within it. Insert a blank-line-separated block immediately after, before the first static beat. Fail on drift, duplicates, existing embeds or bound/marked source. Work from the original every run. Removing insertions must reproduce the input byte for byte, including frontmatter. Keep its local ID verbatim in the scratch copy only; never allocate, prepare, bind or sync. Leafbud Sol alone reconciles the candidate with the private draft.

Bundle each entry independently with esbuild (browser IIFE, inline-script escaping, no external imports, chunks, maps or fetched assets). Reject a surviving case-insensitive closing script tag in JS. Wrap in UTF-8 English HTML with viewport, title, zero body margin and an inline script. Emit exactly `<Html height={640} html={"…"} />` using the chosen height and `JSON.stringify(srcdoc)`; 640 is illustrative. Check decoded equality, including quotes, braces and newlines. Write only ignored `.test-agent/kit/<plan-directory>/` outputs at repo root: `upload.mdx`, `preview.html`, scratch README. Report byte counts and digest; identical inputs must rebuild identically. Commit small sources and lockfile.

## Reader test and return

`preview` opens the local HTML and exits. Build it from the **decoded upload blocks**, setting `srcdoc` on titled iframes with exactly `sandbox="allow-scripts allow-popups allow-forms"` and the emitted heights. No same-origin grant, parent messaging, storage, devices or network. Playwright uses frame locators, blocks external requests and fails on attempted fetches or script errors. Exercise the neutral fixture in `check`; writer adds the real paths to `test:frames`.

1. At 320, 390 and 720 px, measure every still in tests only. Choose the smallest height with breathing room over the tallest normal still. No horizontal overflow or normal-size inner scrolling. At 200% text allow vertical scroll, never clip controls. Check keyboard, touch, focus exit, rapid reversal and reduced motion. Listen for one result per action, especially repeated hovering.
2. Assert the same visible `0` node and rectangle through hover twice, touch, rewind; blank news until touch, both slips together, Replay clears both. For Lamps run both guesses and none; check the same sheet node and bounds through return and Previous. Inspect motion as well as endpoints.
3. Writer and Leafbud Sol check the private reader at phone width, then with embeds denied: both lists, both branches, prediction before reveal and the return must still read in order. Report actual reader observations separately from local results. Writer returns the smallest awkward bit of source, what the reader did, and one requested kit change. If only Slips passes, pack only Slips.
