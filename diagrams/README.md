---
type: Guide
title: "Inside a security key · the Pinout diagram book"
description: "Forty standalone SVG plates, paired readings, evidence boundaries, per-page inks and author-time embedding for Dabaoski."
resource: /diagrams/README.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:openai/gpt-6.2-sol#high", at: "2026-12-16" }
sources:
  - { resource: "opencode://ses_d83a326afffe6tOdHjqy5mQpRj", title: "Integrated the shared masthead with the book’s four inks and print treatment" }
  - { resource: /logos/README.md#masthead, title: "Dabaoski signature, image sizes and reverse lettering" }
  - { resource: "opencode://ses_d8433b7c8ffeujtVcuqENAYnJV", title: "Connected the book to the Dabaoski introduction and the thread-level Xous diagrams" }
  - { resource: /xous-diagrams/README.md, title: "GetAssertion, alternate schedules and page loans" }
  - resource: "opencode://ses_d842986b8ffe2W3Efadvqz69YP"
    title: "Read both Leaflet series against current services, drew and proofed the comparison book, and documented Pinout embedding"
  - { resource: /design/pinout/README.md, title: "Reader paths and question-led editorial brief" }
  - { resource: /design/pinout/features0.gpt63a.md, title: "Independent inventory: mixed revisions, board receipts, accounts, slot ranges and claim limits" }
  - { resource: /design/materials0.gpt63a.md, title: "Technical art and earlier scenes" }
  - { resource: /dabao/presence.svg, title: "Contact numbers and component-side orientation" }
  - { resource: /pinout/render.lua, title: "Pandoc manuscript and figure handling" }
  - { resource: /pinout/print.css, title: "Article tokens, figure sizing and typography" }
  - { resource: /pinout/pile.css, title: "Carpet ink and paper palette" }
  - { resource: /pinout/sign-in.md, title: "Calendar account names and PIN token example" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/README.md", title: "Ten early technical posts, ASCII and Mermaid figures" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/index.md", title: "Five later articles, their individual evidence notes and the scene handoff" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/kit/README.md", title: "Static-first illustration precedent, named scenes and narrow-screen checks" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-ctap-svc/src/main.rs", title: "Startup before the build fork and the MuxEvent paths" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-presence-svc/src/main.rs", title: "Receipt, monitor, outcomes and nonblocking callback" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-presence-svc/Cargo.toml", title: "Backend selection and optional signalling paths" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-store/src/layout.rs", title: "Application data coordinates and virtual pages" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-store/src/wasefire.rs", title: "Word and page geometry" }
  - { resource: "file:///home/rektide/src/le-baoski/docs/XOUS_PACKAGING_ANALYSIS.md", title: "Executable budget and the study’s working-copy caveat" }
  - { resource: "file:///home/rektide/src/le-baoski/docs/BUILD_AND_FLASH.md", title: "Reported X6PKYD evidence, §7.5" }
  - { resource: "file:///home/rektide/src/le-baoski/scripts/ctap_verify.py", title: "ID-supplied reboot verification" }
  - { resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs", title: "Cancellation loop and creation branches, inspected in the local Cargo checkout" }
  - { resource: "file:///home/rektide/archive/1jehuang/mermaid-rs-renderer/src/layout/sequence.rs", title: "Mermaid sequence layout reference: actor width and label clearance" }
---

# Inside a security key

Open [the book](index.html) directly or serve the site root. No install, build,
network access or script is needed to read the plates. Each **code** links to
its place in the book; **SVG** opens the reusable file. **Text & sources**
gives a prose equivalent and the paths, symbols or tests behind that drawing.

For the whole operation, [trace a sign-in through Xous](../xous-diagrams/index.html#receive).
The [shared masthead](../logos/README.md#masthead) at the top of the book links
to [Dabaoski](../afterglow/index.html). Night ink uses the reverse lettering;
the other inks and print use the dark lettering.

With JavaScript, use **Pair with** for a suggested comparison, or **Pick**
any set and open **Shortlist**. Copy the resulting address to keep the codes
and ink, for example `index.html#picks=A4,B2,E3,E4&ink=night`. Replace the
file path with the recipient’s copy when sharing between checkouts. The
shortlist uses the current tab’s session storage when available; the link
works independently of that storage. In G2, move the slider or use arrow
keys to inspect pages 0–21. The standalone file shows page zero.

## Pick by manuscript

| Reading | Start with | Alternatives and close-ups |
| --- | --- | --- |
| What survived the reboot? | [A3](A3.svg) Two builds can ping · [J2](J2.svg) Two restarts | [I1](I1.svg) GetInfo bytes and reported versions · [I3](I3.svg) SSH types · [F4](F4.svg) The board run |
| Where do I touch? | [C1](C1.svg) Last two contacts · [B4](B4.svg) Already touching | [C2](C2.svg) Feature priority · [C3](C3.svg) Two routes to Scroll Lock · [C4](C4.svg) Two reports of waiting |
| One site, three accounts | [E1](E1.svg) One then three · [E2](E2.svg) Which rule applied? | [D3](D3.svg) Second factor vs passkey · [J3](J3.svg) PIN token flags · [J4](J4.svg) Two conversations · [D4](D4.svg) Signed bytes · [D1](D1.svg) Custody after sign-in · [D2](D2.svg) Session lifetime |
| Who’s listening? | [A4](A4.svg) One inbox · [B1](B1.svg) Receipt · [E3](E3.svg) Cancellation | [A1](A1.svg) Process tree · [A2](A2.svg) Calls and returns · [B2](B2.svg) Reverse address · [B3](B3.svg) Latch states · [E4](E4.svg) Wait states · [H4](H4.svg) Four-program budget |
| What left the chip? | [J1](J1.svg) Two kinds of ID · [F1](F1.svg) Nested wrapping · [G1](G1.svg) Reservation · [G2](G2.svg) Page detail | [F2](F2.svg) Two vault calls · [F3](F3.svg) HID capacity · [G3](G3.svg) Encrypted shards · [G4](G4.svg) A very different page · [H1](H1.svg) Crypto placement · [H2](H2.svg) Hash streams |
| Further experiments | [I2](I2.svg) Direct PRF helper vs wire request | [H3](H3.svg) ML-DSA sizes · [I4](I4.svg) Vendor dispatch |

## In Pinout

For a self-contained image with its own paper, put a standalone image
paragraph in a manuscript. Pandoc’s figure handling links to the original:

```md
![The zero says the check opened. Confirmation comes in another message.](../diagrams/B1.svg)
```

For article inks, **inline the SVG at author time**. An external `img` loads a
different document and cannot inherit custom properties from the page. Keep
the caption and the link to the original. Here is a replacement for the
image callback inside the `Figure` walk of [the Pinout renderer](../pinout/render.lua)
if composing an inline edition. It uses that script’s `read` helper and its
working directory, and restricts inlining to the trusted local plate set:

```lua
Image = function(img)
  local src = img.src
  if src:match("^%.%./diagrams/[A-J][1-4]%.svg$") then
    local svg = read(src):gsub("<style>.-</style>", "")
    return pandoc.Link({ pandoc.RawInline("html", svg) }, src)
  end
  return pandoc.Link({ img }, src)
end
```

Load `../diagrams/plate.css` once in the article template if stripping the
embedded style. Alternatively, paste the whole trusted SVG into an HTML
figure, including its style. The book uses the single-stylesheet form.
Each asset has a `viewBox`, `role="img"`, `title` and `desc`. Arrowheads are
geometry, with **no fragment references or SVG IDs**, even when a drawing
appears twice. Keep a visible caption explaining the claim and its limits.

[The base rules](plate.css) style only `.lb-plate` and its descendants.
Use [the four palettes](palettes.css) with `data-ink="wool"`, `blue`, `night`
or `proof` on the figure, or override the seven properties on an article’s
figures. Pinout’s [print sheet](../pinout/print.css) already names these
tokens; [the pile sheet](../pinout/pile.css) changes the accents. For example:

```css
.waiting figure {
  --lb-paper: #fff3d6;
  --lb-ink: #182437;
  --lb-rule: #776650;
  --lb-signal: #98292e;
  --lb-return: #15545e;
  --lb-wash: #ffcb6c;
  --lb-shade: #a4dbca;
}
```

`.request` and `.reply` draw directed lines; `.signal` and `.return` use
the corresponding solid inks. `.wash` and `.shade` are the light or dark
grounds behind text. `.wire`, `.edge` and `.rule` distinguish paths,
boundaries and guides. Keep text legible on both grounds as well as paper.
Word labels and arrow direction carry the distinction in monochrome.

## Redrawing and checking

Edit the source, then regenerate the checked-in [HTML](index.html) and
individual SVGs. Node with built-in TypeScript stripping is enough; commands
run from the repository root:

```sh
node diagrams/make.ts
node diagrams/make.ts --check
```

- [Services](services.ts) draws A–C, [ceremonies](ceremonies.ts) D–F,
  [memory and capabilities](memory.ts) G–I and [contrasts](contrasts.ts) J.
  Keep codes stable; adjust pairings in the plate metadata.
- [Drawing primitives](draw.ts) use a 460 × 312 canvas and baseline-positioned
  text. [Assembly](make.ts) supplies the HTML and asset copies. [Book behavior](book.js)
  is optional; G2’s slider targets only the book’s `data-lens` groups.
- Proof the pair at desktop width and the isolated figure at phone width.
  Check long labels, the text disclosure, and all three slot ranges at page
  21. The last absolute slot is **1919**, not 1920. Browser proofing here
  covered Chromium and Firefox, offline files and local HTTP, including
  320/390/768/928/1330 CSS-pixel layouts. No physical board run was made.

## Source and interpretation

The [early campaign](file:///home/rektide/r/le-baoski/campaign/README.md)
supplied the Mermaid and ASCII starting points; the [later five articles](file:///home/rektide/src/le-baoski/blog/wave0/index.md)
and their evidence notes supplied the questions. B1 and G4 reinterpret
[the kit’s two scenes](file:///home/rektide/src/le-baoski/blog/kit/README.md)
as stills. The [mermaid-rs-renderer](https://github.com/1jehuang/mermaid-rs-renderer)
sequence layout was a particularly useful reference for separating actor
labels from message lanes. These are hand-positioned drawings, with no
Mermaid runtime, generated Mermaid SVG or copied renderer code.

Implementation reading: `~/src/le-baoski/` on 2026-12-15, Git parent
`f9d848c75e1d5e3619d84c6b24405c5564614b22` plus working-copy IPC and
signalling edits. The [feature inventory](../design/pinout/features0.gpt63a.md)
distinguishes that tree from the historical X6PKYD run and the packaging
study. Specific corrections to carry into an article:

- The default CTAP **worker** is the small responder. Its INIT bit and its
  actual command matcher answer different questions. The bare-board
  **presence profile** selects PB12 without an LED. These are independent
  build choices; see [the physical locator](../dabao/presence.svg).
- A request to start a check, the monitor’s decision, delivery of a callback
  and optional user feedback are four events. E3’s host result does not
  measure their ordering on silicon. F4’s board result predates PB12.
- G1–G3 describe data storage. A 2 KiB virtual storage page, G4’s 4 KiB
  Xous memory loan and H4’s padded executable pages have different owners
  and coordinate systems. F1 is one particular non-discoverable ID; the
  reboot run used discoverable credentials and supplied their IDs.
