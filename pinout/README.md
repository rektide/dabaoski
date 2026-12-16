---
type: Guide
title: "Dabaoski · Pinout"
description: "Five technical field notes for Baochip-1x, their Markdown originals, reader routes, illustrated plates and static publishing recipe."
resource: /pinout/README.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:openai/gpt-6.2-sol#high", at: "2026-12-16" }
sources:
  - { resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q", title: "Updated the five Pinout pages for Dabaoski and verified shared Masthead navigation" }
  - { resource: "opencode://ses_d83a81695ffeXDqQlTD50rfIJ6", title: "Integrated the Da Baoski home page with all five articles, checked navigation and updated the publishing recipe" }
  - { resource: /afterglow/index.md, title: "Project introduction and ordered article links" }
  - { resource: /afterglow/navigation.template, title: "Shared navigation partial" }
  - { resource: /afterglow/navigation.css, title: "Shared header and sticky offsets" }
  - resource: "opencode://ses_d842ba293ffeIV8KhXpw81jMFT"
    title: "Designed and implemented Pinout, set the five manuscripts with the carpet and eleven diagram plates, and checked the generated edition on disk and HTTP"
  - resource: "opencode://ses_d840eb35effewz5gjrGGWNol90"
    title: "Added and verified opt-in browser editing across the five Pinout articles"
  - { resource: /design/pinout/README.md, title: "Three reader roles and the hardware-first brief" }
  - { resource: /design/materials0.gpt63a.md, title: "Gallery compositions, crop guidance and local type" }
  - { resource: /pinout/index.md, title: "Linux and the two restarts" }
  - { resource: /pinout/presence.md, title: "Bare-board presence and feedback" }
  - { resource: /pinout/sign-in.md, title: "Three accounts, credential selection and signed bytes" }
  - { resource: /pinout/waiting.md, title: "Xous processes, messages and cancellation" }
  - { resource: /pinout/wrapped.md, title: "Credential envelopes, storage and signature sizes" }
  - { resource: /pinout/render.lua, title: "Reading order and Pandoc transformations" }
  - { resource: /pinout/page.template, title: "Navigation, reader key and page structure" }
  - { resource: /pinout/print.css, title: "Type, responsive layout and figure inks" }
  - { resource: /pinout/pile.css, title: "Dabao on wool and circuit borders" }
  - { resource: /tailwind/README.md, title: "The poster and record sleeve that preceded Pinout" }
  - { resource: /carpet/README.md, title: "Dabao’s flat weave and continuous border" }
  - { resource: /dabao/README.md, title: "Board rendering and physical contact map" }
  - { resource: /personas/README.md, title: "League portraits and optical cuts" }
  - { resource: /diagrams/README.md, title: "Book codes, per-page color and inline SVG recipe" }
  - { resource: /diagrams/plate.css, title: "Shared drawing vocabulary" }
  - { resource: "file:///home/rektide/archive/GoogleChrome/modern-web-guidance/skills/modern-web-guidance/SKILL.md", title: "Modern Web Guidance on layout, tables, type, navigation and accessibility" }
---

# Dabaoski · Pinout

The [introduction](../afterglow/index.html) explains the USB key and
[links to these five articles in order](../afterglow/index.html#articles).
The League Dude and The Little Dabaoski signature in the sticky header link
home. **Sign-in** and **Firmware** go to the two overview sections. The numbered **Articles**
link beside each title goes to that page’s footer index.

**[What survived the reboot?](index.html)** starts at a Linux terminal.
The simplest firmware can answer a ping. A different build on the same kind
of board did something more interesting with two old credentials.

Open the checked-in HTML directly, or serve the repository root and visit
[Pinout on localhost](http://127.0.0.1:8000/pinout/). Keep the neighboring
asset directories with it. The articles use local type, styles, images and
ordinary links. Reading them requires no JavaScript or build step.

| Field note | Manuscript | A place to look closely |
| --- | --- | --- |
| 01 · [What survived the reboot?](index.html) | [index.md](index.md) | [A3](index.html#A3) separates two workers that can ping. [J2](index.html#J2) compares what the board and the host test each proved. |
| 02 · [Where do I touch?](presence.html) | [presence.md](presence.md) | Find PB12 on the [physical map](../dabao/presence.svg). Then try starting with a finger already there: [B4](presence.html#B4). |
| 03 · [One site, three accounts, one match](sign-in.html) | [sign-in.md](sign-in.md) | Follow the band’s credential through [E2](sign-in.html#E2), then see which bytes each side contributes in [D4](sign-in.html#D4). |
| 04 · [Who’s listening while the key waits?](waiting.html) | [waiting.md](waiting.md) | [A2](waiting.html#A2) compares return paths. [A4](waiting.html#A4) follows two threads into one inbox. [E3](waiting.html#E3) shows which command gets the error. |
| 05 · [What left the chip?](wrapped.html) | [wrapped.md](wrapped.md) | Open the [nested ID](wrapped.html#F1), count the [storage slots](wrapped.html#G1) and compare [signature sizes](wrapped.html#H3). |

## Try edits in your browser

Add `?editable=true` to any article URL, including `file://` URLs. For
example, [edit the touch article](http://127.0.0.1:8000/pinout/presence.html?editable=true#B4).
If the URL already has a query, add `&editable=true` before any `#` fragment.

Click or tap visible text—including link labels, captions, table cells and
the reader key—and type. Use Ctrl/⌘+Z to undo. You can paste formatted text;
shortcuts such as Ctrl/⌘+B depend on the browser. Clicking link text places
the caret; use a regular reading tab to follow links. Images and SVG artwork
aren’t live text. Edits live only in the open document; reloading discards
them. Editing requires JavaScript. To browse normally, open the article
without the parameter.

## Reading the margin

The [League portraits](../personas/README.md) are links. **The Dude** goes to
the main Linux, 2FA and chip story; **Walter Sobchak** goes to an embedded
security detail; **Donny** goes to the short practical answer. Try all three
on the same page: [the puzzle](waiting.html#dude), [the surprising timeout](waiting.html#walter)
and [what Cancel means for you](waiting.html#donny).

On a phone the answer precedes the compact key. On a wide screen the key
and section links follow the reader down the page. The numbered topics at
the top and the full titles at the bottom use the same order. **Next** on
the fourth article leads to the fifth, which links back home.

## From wool to wiring

[Tailwind](../tailwind/README.md) gave the board a poster and a record
sleeve. Here the prints sit beside the opening or mark a change of subject:
the record for the band’s calendar, the two pins for a spare, the freeway
for an ID’s return trip. The [art desk](../design/materials0.gpt63a.md)
describes the crops; the [gallery](../index.html#artwork) has the full prints.

The circuit flowers of [Royal Bus](../rug/loom-royal-bus.svg) open the
series. The [star-and-diamond border](../carpet/README.md#the-carpet-under-dabao)
on every page comes from the actual rug under [Dabao v3c](../rug/dabao-pile.webp).
On the touch page, [pile.css](pile.css) brings the wool up behind the
topic links and [binding.svg](binding.svg) runs copper traces down the edges.
The angled board is a studio render. Use the [component-side drawing](../dabao/README.md#presence-contacts)
to locate a pad.

Select a diagram to open the standalone SVG. Select its **Plate** code for
the [book](../diagrams/index.html), including text equivalents, sources and
alternative views. The [G2 page lens](../diagrams/index.html#G2) opens on
page zero; with scripts enabled in the book, use its slider to inspect all
22 pages. The article’s G1 overview and the standalone drawings are static.

## Publishing another impression

The five Markdown files are the copy of record. From the repository root,
with **Pandoc 3.1.11.1** and its bundled Lua:

```sh
pandoc lua pinout/render.lua
pandoc lua pinout/render.lua --check
```

The first command writes all five sibling `.html` files. Commit them with
the sources. The second renders in memory and compares bytes without writing.
Rebuild after changing a manuscript, template, renderer or embedded drawing.
Linked CSS and external images are read directly by the browser.

- [render.lua](render.lua) sets reading order, short topic names, the number
  of closing headline words in italic, each upper print and any wordless
  break before a named `##` heading. A missing cut target stops the build.
  [page.template](page.template) holds the article layout and reader links.
  Both editions include [navigation.template](../afterglow/navigation.template)
  and [navigation.css](../afterglow/navigation.css). A shared header edit
  needs [both builds](../afterglow/README.md#compare-and-edit). If you change
  the order, art or titles, update [the landing list](../afterglow/index.md) too.
  [print.css](print.css) sets the type, paper, column widths and figure inks.
- Supply OKF `title` and `description`, one `#` title, a short opening
  paragraph, then `> **Donny.**` and the practical answer. Use
  `> **Walter.**` for a deeper note. Keep quoted blank lines between
  paragraphs in the same note. Ordinary prose is The Dude. Frontmatter
  sources and work history stay out of the HTML.
- Use `##` and `###` headings and normal sibling links such as
  `[the check](presence.md#what-counts-as-a-touch)`. The exporter uses
  GitHub-style heading IDs and changes sibling `.md` links to `.html`.
  Reserve `top`, `articles`, `reader-key`, `dude`, `donny`, `walter` and
  any plate codes used on the page.
- Put a figure in its own paragraph: `![Caption](../diagrams/A4.svg)`.
  The Markdown stays readable in other tools. For a trusted book path
  `A1`–`J4`, the renderer embeds the SVG geometry, title and description,
  links the caption code to the book and uses [plate.css](../diagrams/plate.css)
  once per page. Use a code only once per article. Other figures stay
  external. See the [book’s embedding recipe](../diagrams/README.md#in-pinout)
  for the seven color properties. Wide layouts set captions beside the
  drawing; narrow layouts put them below.

## Browser checks

On 2026-12-16, checked the new shared header, keyboard skips, plate
anchors, reader margin clearance, mobile links and the final route home
in Chromium and Firefox. The five pages remained editable with undo on
disk and HTTP. HTML passed strict html5lib parsing; local references
resolved, including the gallery’s print identifier. Axe reported no
violations on the six HTTP pages at 390 and 1440 pixels in Chromium.

### Previous edition · 2026-12-15

Chromium via Playwright, with scripts disabled in the articles, on `file:`
and `http://127.0.0.1:8000/`: checked all five pages at 320, 390, 768, 912,
913, 1024 and 1440 CSS pixels, at normal and doubled root text sizes.
Checked keyboard skips, reader and section jumps, reading order, mobile
next links, gallery and diagram destinations, local fonts, image decoding,
page overflow and SVG text bounds. Wide preformatted examples scroll
within their own focusable blocks. Also exercised the linked G2 slider with
scripts enabled in the book.

In the 390 × 844 proofs the opening paragraph starts at y=217–280 and
Donny at y=351–463. At 1440 × 900 the opening starts at y=274–333; both
Linux commands on the first page fit on screen. Axe reported no violations
on the five HTTP pages at those two sizes. The HTML parsed with html5lib
in strict mode; local link, fragment and asset destinations resolved.
All 23 distinct external article links returned HTTP 200 when checked.
These are publishing checks; the manuscripts carry the evidence for each
firmware claim.
