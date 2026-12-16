---
type: Design
title: "Da Baoski — logo book"
description: "The League Dude, two custom signatures, eight symbol studies and a reproducible transparent press kit."
resource: /logos/README.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra#high"
  at: "2026-12-15"
updated:
  by: "model:openai/gpt-6.2-sol#high"
  at: "2026-12-16"
sources:
  - resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q"
    title: "Drew Da Baoski in Cruise and dabaoski in Bus, paired both with League Dude, and verified the rebuilt kit"
  - resource: /personas/league/dude.svg
    title: "The full League portrait used in the site headers and press kit"
  - resource: "opencode://ses_d84563917ffeNxTpeR23TkgU6d"
    title: "Drew the eight symbol families, small cuts and lettering, built the specimen and checked the exports"
  - resource: /README.md
    title: "Gallery motifs, the spare and the story of mistaken identity"
  - resource: /dark-frames/tailwind.webp
    title: "The windswept locks, striped lenses and vermilion sun"
  - resource: /mark.svg
    title: "Earlier bowling-ball study"
  - resource: /dabao/README.md
    title: "Dabao USB-C socket, switches and existing Baochip artwork"
  - resource: /spare/foil-hot-swap.webp
    title: "A connector in the foot of a bowling pin"
  - resource: /rug/foil-sundaze.webp
    title: "Diamonds, lenses and the bowling-ball sun"
  - resource: /white-russian/dusk-bside.webp
    title: "Cream, ice and a low tumbler"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/reader-key.md"
    title: "Reader labels and exact accent and tint values"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/index.md"
    title: "The opening series and the two slips"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/xous0.gpt63a.mdx"
    title: "A receipt precedes the touch: the two desks and a partition"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/using-a-key0.gpt63a.mdx"
    title: "Two keys for one account and the case for a spare"
  - resource: "file:///home/rektide/r/le-baoski/campaign/README.md"
    title: "Campaign reference and the underlying hardware topics"
  - resource: "https://github.com/GoogleChrome/modern-web-guidance"
    title: "Modern Web Guidance on responsive grids, native dialog controls and accessible names"
---

# Da Baoski · Logo book

[Open the specimen](index.html) · [Download all SVGs and PNGs](da-baoski-logos.zip)

[![The League Dude with the Da Baoski Cruise signature](league-dude/league-dude-cruise.svg)](index.html#identity)

| [Day trip](day-trip/day-trip.svg) | [Counterpart](counterpart/counterpart.svg) | [Side spin](side-spin/side-spin.svg) | [Kilim](kilim/kilim.svg) |
| --- | --- | --- | --- |
| ![Sun in shades](day-trip/png/day-trip-128.png) | ![Leaning L and b](counterpart/png/counterpart-128.png) | ![Bowling planet](side-spin/png/side-spin-128.png) | ![Rug medallion](kilim/png/kilim-128.png) |
| [Bao to go](bao/bao.svg) | [Exchange](exchange/exchange.svg) | [Last call](last-call/last-call.svg) | [Spare](spare/spare.svg) |
| ![Steamed bun](bao/png/bao-128.png) | ![Two slips](exchange/png/exchange-128.png) | ![Ice and cream](last-call/png/last-call-128.png) | ![USB-C bowling pin](spare/png/spare-128.png) |

## Start here

- **Site mark:** [League Dude](../personas/league/dude.svg), drawn in color.
  Pair him with [Cruise](league-dude/league-dude-cruise.svg) or
  [Bus](league-dude/league-dude-bus.svg). The reverse versions keep the
  portrait in color and set the lettering in white.
- **Tailwind:** [Day trip + Cruise](day-trip/day-trip-cruise.svg). For the
  [Tailwind portrait](../dark-frames/tailwind.webp), use the [lettering alone](lettering/cruise.svg)
  on the right. The board already wears the glasses.
- **Hardware study:** [Counterpart in one ink](counterpart/counterpart-ink.svg). The L
  cups the b; the counter is a miniature USB-C opening. This is the cleanest
  candidate for a board legend: two filled paths, no strokes, no background.
  At 5 mm square its 7-unit horizontal channel is about 0.27 mm. Check the
  actual footprint and fab clearances before printing. The board renders use
  the [Baochip legend](../dabao/README.md#baochip-silkscreen).
- **Docs:** [Exchange + Bus](exchange/exchange-bus.svg) uses the code spelling
  `dabaoski`. The opposing slips borrow the opening series’ image of two
  programs exchanging messages before a touch. For the smallest browser tab,
  try [Counterpart micro](counterpart/counterpart-micro.svg).
- **Editorial:** [Kilim](kilim/kilim.svg) as a recurring divider,
  [Spare](spare/spare.svg) beside the second-key reminder. Try
  [Side spin](side-spin/side-spin-reverse.svg) in white on a dark avatar,
  [Bao to go](bao/bao.svg) on stickers and [Last call](last-call/last-call.svg)
  at events.

## Pick and download

Open `index.html` from disk or visit [the local book](http://127.0.0.1:8000/logos/)
when serving the repository root. The page uses the gallery's local
[Fraunces](../type/fraunces/LICENSE) and [DM Sans](../type/dm-sans/LICENSE).
The art in the ZIP needs neither font. Every SVG is self-contained.

1. **Studio** mixes color and white marks. **One ink** and **Reverse** compare
   the whole set on light and dark stock. Choose a mark, or open its named
   fragment directly, e.g. [Day trip](http://127.0.0.1:8000/logos/#day-trip).
2. In the preview, **← / →** browse marks (or options when a radio has focus).
   **Esc** closes it. The small specimens show the actual PNGs at 16, 32 and
   64 CSS pixels. All six PNG size links follow the selected color.
3. **Try with lettering** pairs the mark with both signatures. You can also
   choose **The Dude** or download lettering alone with **No symbol**.
   Both signatures have independent
   letter paths; the lockups group `symbol` and `lettering` separately.
4. In **Reader key**, choose any mark. Each tile downloads the accent SVG;
   supply its light background and label in the article. These colors identify
   reader questions, independent of a symbol’s normal campaign colors.

| Label | Mark, label and border | Background |
| --- | --- | --- |
| [Using a key](counterpart/counterpart-using-a-key.svg) | `#006451` | `#e4f4ed` |
| [Building sign-in](counterpart/counterpart-building-sign-in.svg) | `#22539b` | `#eaf2ff` |
| [Building a key](counterpart/counterpart-building-a-key.svg) | `#8c410b` | `#fff0d9` |
| [Checking claims](counterpart/counterpart-checking-claims.svg) | `#704080` | `#f4ecfa` |

## Files and regeneration

For a symbol named `N`, edit `N/N.svg` (128-unit drawing) and `N/N-micro.svg`
(separate 16-unit drawing). The micro versions simplify silhouettes, enlarge
openings and drop details like the star in Side spin. They supply the **color**
16 and 32 px PNGs. All other color sizes use the full drawing.

Edit `N/N-ink.svg` for **Day trip, Kilim, Bao to go, Last call and Spare**.
These are dedicated single-color cuts with open knockouts. For **Counterpart,
Side spin and Exchange**, the fills do not overlap; the exporter generates the
ink version from the color master. The ink cuts supply all one-ink and reverse
PNGs and the four reader SVGs. Edit [Cruise](lettering/cruise.svg) and
[Bus](lettering/bus.svg) separately. Keep six-digit hex fills for recoloring.

Run from the repo root with Python 3, [Pillow](https://python-pillow.org/)
and [resvg](https://github.com/linebender/resvg) on `PATH` (exported with
Pillow 12.2.0 and resvg 0.46.0):

```sh
python3 logos/export.py
```

[The exporter](export.py) regenerates all derived SVGs, transparent PNGs
and the ZIP. It supersamples from vectors and resizes with premultiplied
alpha. Keep experiments outside the family folders: the archive takes every
SVG and PNG in the symbol and lettering folders, plus the League portrait
from `personas/league/`. The old ZIP address serves a copy of the current kit.

| Example | Output |
| --- | --- |
| [league-dude/png/league-dude-512.png](league-dude/png/league-dude-512.png) | Site mark alone, at 128 and 512 px. The SVG in the kit is the League original. |
| [day-trip/png/day-trip-16.png](day-trip/png/day-trip-16.png) | Square icons at 16, 32, 64, 128, 256 and 512 px; `-ink` and `-reverse` before the size select ink and white. |
| [day-trip/day-trip-cruise.svg](day-trip/day-trip-cruise.svg) | Horizontal symbol + lettering, `-cruise` or `-bus`, also with `-reverse`; PNGs at 640 × 128 and 1280 × 256. |
| [lettering/png/bus-1112.png](lettering/png/bus-1112.png) | Lettering alone, ink or white. Bus at 556 / 1112 px wide; Cruise at 520 / 1040 px wide. |

The kit contains **105 SVGs and 226 PNGs**. All PNG dimensions and alpha
extrema were checked and the archive compared with the loose files.

The original eight studies were exercised in Chromium at widths from 320
to 1400 CSS pixels. The Da Baoski edition was checked from disk and over
HTTP at 320, 390, 800 and 1440 CSS pixels, including the portrait lockups,
reverse lettering, symbol dialog and ZIP download.
