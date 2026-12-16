---
type: Design
title: "Dabaoski · Tailwind, sides A and B"
description: "A two-sided introduction to an experimental security key, with a sign-in story, optional reader notes and a registration you can interrupt."
resource: /tailwind/README.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra#high"
  at: "2026-12-15"
sources:
  - resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q"
    title: "Updated both Tailwind headers with League Dude and The Little Dabaoski, keeping the original campaign headline and print styles"
  - resource: "opencode://ses_d84563922ffe72efQG0IA721jM"
    title: "Two static landing pages, interactive registration, gallery integration, Day trip + Cruise trial and Chromium checks"
  - resource: /logos/README.md
    title: "Day trip symbol, Cruise lettering and optical cuts for the Side B trial"
  - resource: /README.md
    title: "Tailwind art, site identity, campaign copy and local type"
  - resource: /dabao/README.md
    title: "Dabao v3c render provenance and the limits of the model"
  - resource: "file:///home/rektide/src/le-baoski/README.md"
    title: "Dabao, Baochip-1x, OpenSK and Xous project context"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/index.md"
    title: "Opening series, independent source drafts and their evidence notes"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/reader-key.md"
    title: "Reader labels, exact colors, optionality and experiment boundaries"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/using-a-key0.gpt63a.mdx"
    title: "Registration, ordinary web session, unplugging and registering a spare"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/using-a-key0.gpt63a.md"
    title: "Simulated restart: identity, counter and signature shape"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/ctap0.gpt63a.mdx"
    title: "WebAuthn versus CTAP; user presence and verification"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/system0.gpt63a.mdx"
    title: "Wrapped credential ID example, storage and crypto handoffs"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/system0.gpt63a.md"
    title: "Scope of the host experiments and full-worker selection"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/lead0.gpt63a.mdx"
    title: "OpenSK, the shared inbox and the cancellation of the original request"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/lead0.gpt63a.md"
    title: "Host reproduction of the same-channel cancellation test"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/xous0.gpt63a.mdx"
    title: "A successful start reply and a later touch are separate messages"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/xous0.gpt63a.md"
    title: "Limits of the illustrated presence exchange"
  - resource: "file:///home/rektide/archive/GoogleChrome/modern-web-guidance/skills/modern-web-guidance/SKILL.md"
    title: "Modern Web Guidance on semantics, image priority, disclosures, accessibility and responsive design"
---

# Tailwind · two sides of Dabaoski

**Start with [Side A](index.html)** — [open on localhost](http://127.0.0.1:8000/tailwind/).
The poster gives the full [Tailwind illustration](../dark-frames/tailwind.webp)
room to breathe. The live headline sits in the vacant gold on the right.
On a narrow screen the portrait sits above the same type, with the right
edge of the print supplying the stock beneath it. The little strip of
[rug](weave.svg) marks the change from illustration to explanation.

**Flip to [Side B](side-b.html)** — [open on localhost](http://127.0.0.1:8000/tailwind/side-b.html).
The same print becomes a square record sleeve. Try **Wait**, **Touch** and
**Cancel** in *The pause*. The first receipt stays put. Only the next event
and its consequence change. This is a diagram of three possible paths through
registration. It neither talks to a key nor starts a real authentication.

Open either HTML file directly, or serve the **repository root** with the
[gallery’s static server](../README.md#interactive-board).
The pages use native links, radio groups and disclosures, with no JavaScript,
remote assets or build step. The [board viewer](../use-gpu/index.html) and
[Full cycle](../use-gpu/scenes/index.html#cycle) have still or cutout views on
disk. Serve over HTTP to try the interactive 3D renderers.

## Editing the print

- [print.css](print.css) owns the paper, local typography, wordmark, reader
  colors and disclosures. Both headers pair the [League Dude](../personas/league/dude.svg)
  with [The Little Dabaoski Masthead](../logos/README.md#masthead). Side B keeps the
  [reverse Day trip + Cruise study](../logos/day-trip/day-trip-cruise-reverse.svg)
  from the [logo book](../logos/index.html) in its footer.
  Both pitch lines are live text. [poster.css](poster.css) and
  [sleeve.css](sleeve.css) own their respective compositions.
- Side A follows an ordinary second-factor sign-in. The green board below
  the story is a [studio render of the development board](../dabao/README.md),
  not a photograph. The storage result in *Checking claims* comes from a host
  test with simulated storage; it does not establish physical persistence.
- Side B follows the four-process design. The cancellation result in *Checking
  claims* comes from an existing host test with simulated inputs. The start
  receipt is a drawing of a return value, not a stored object or a recorded
  hardware trace. Both pages use the four labels and tints from the
  [reader key](file:///home/rektide/src/le-baoski/blog/wave0/reader-key.md).
  The story reads through with every optional note shut.

## Browser checks · 2026-12-15

Chromium via Playwright: inspected desktop and mobile screenshots, exercised
both flip links, the story links, all eight disclosures, and all three radio
choices with touch and keyboard. Checked HTTP at 320, 390, 801 and 1440 CSS
pixels, plus `file:` at 360 and 1024 with scripts disabled. Followed the
gallery, room and viewer links on both transports. After gallery integration,
checked the [Tailwind selection](../index.html#tailwind), both takes, Full cycle,
logo book and ZIP download on both transports. Checked for horizontal
overflow with the browser default font at 32 px and notes open at twelve
widths from 320 through 1440. Axe reported no violations on either page with
notes open at 390 and 1440. These checks cover the site, not firmware or
physical devices.
