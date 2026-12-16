---
type: Design
title: "Pinout · reader portraits"
description: "League and Raster: two sets of three standalone SVG illustrations, with optical cuts and a local size proof."
resource: /personas/README.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
sources:
  - resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q"
    title: "Paired the full League Dude portrait with The Little Dabaoski masthead in the site headers"
  - resource: "opencode://ses_d8433151affecK2vnl7hz0owjG"
    title: "Costume studies, hand-drawn vectors, pixel grids, size comparisons and Chromium inspections"
  - resource: /design/pinout/README.md
    title: "Three reader roles and the editorial job of a labeled key"
  - resource: /pinout/page.template
    title: "64 px reader links and their accompanying text"
  - resource: /tailwind/print.css
    title: "Local type and paper and ink colors for the proof sheet"
  - resource: "file:///home/rektide/Downloads/donny.webp"
    title: "Parted hair, pale yellow bowling shirt, open collar, embroidered detail and two pockets"
  - resource: "file:///home/rektide/Downloads/walter.webp"
    title: "Amber aviators, dark polo sleeves and a light utility vest"
  - resource: "file:///home/rektide/Downloads/dude.webp"
    title: "Hair, dark frames, raised hands and gray robe with a white V-neck underneath"
  - resource: "file:///home/rektide/Downloads/The-Big-Lebowski.jpg"
    title: "The fall of the hair and the proportions of a loose shawl collar"
  - resource: "file:///home/rektide/Downloads/biglebd002_lyrd04.jpg"
    title: "Silhouette contrast between brushed short hair and loose waves; shape of the vest armhole"
  - resource: "file:///home/rektide/archive/GoogleChrome/modern-web-guidance/skills/modern-web-guidance/SKILL.md"
    title: "Modern Web Guidance: HTML, CSS layout and accessibility for the proof sheet"
---

# Pinout · reader portraits

[Open the proof sheet](index.html) directly from disk. Compare both families
at **24, 32, 48, 72, 128 and 224 CSS pixels** on paper and dark ink. The
family links in the size runs open the small cuts. The large portraits on
paper link to the full cuts. Each file works on its own, with a transparent
background and no fonts, script or external images.

The Dabaoski headers pair [League Dude](league/dude.svg) with
[the Masthead lettering](../logos/README.md#masthead). The reader key below
uses League and Raster as independent editorial portraits.

**Use League at 64 px for the [Pinout reader key](../design/pinout/README.md#the-key-in-the-margin).**
The pale rim separates the enamel pins from dark ink, and the three
costumes still read next to a short label. At 24–32 px switch to the
small drawing: wider gaps, fewer folds, a larger `1x` and fewer chip leads.
Keep the reader’s name and purpose in the link text, as in the
[article template](../pinout/page.template).

```html
<a href="#walter">
  <img src="../personas/league/walter.svg" width="64" height="64" alt="">
  <span><b>Walter Sobchak</b> · Embedded security</span>
</a>
```

| Reader | League · full / small | Raster · 32 / 24 columns |
| --- | --- | --- |
| The Dude · main story | [Full](league/dude.svg) / [Small](league/dude-small.svg) | [32](raster/dude.svg) / [24](raster/dude-small.svg) |
| Walter Sobchak · engineering | [Full](league/walter.svg) / [Small](league/walter-small.svg) | [32](raster/walter.svg) / [24](raster/walter-small.svg) |
| Donny · practical answer | [Full](league/donny.svg) / [Small](league/donny-small.svg) | [32](raster/donny.svg) / [24](raster/donny-small.svg) |

**Raster** suits a compact, scoreboard-like key. The profiles look toward
the text. Pick a whole multiple of the grid: `-small.svg` for 24, 48 or
72 px, the 32-column version for 32, 64, 128 or 224 px. Arbitrary scales
can make a one-cell detail uneven. Select the cut by layout size rather
than display density.

## Drawing notes

The local film stills informed the wardrobe and hair. Both families were
drawn from scratch in SVG. There are no eyes, mouths or portrait details.
The tilted drink and bowling ball balance Walter’s conspicuously large
Baochip-1x in League. In Raster, the Dude raises two fingers and Walter
holds the chip out in profile. The printed `BAO` / `1x` and gold leads
are pictorial shorthand; consult the [Dabao material](../dabao/README.md)
for the hardware.

## Proof checks · 2026-12-15

Inspected Chromium renders of the small and large cuts and a 64 px sample
using the template’s link text. Checked the local HTML with scripts disabled
at 320, 375, 390, 520, 768, 1024, 1280 and 1440 px. All 72 portrait samples
loaded at the marked dimensions without horizontal overflow. Opened all
12 SVG links and checked their titles.
