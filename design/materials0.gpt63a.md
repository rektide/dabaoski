---
type: Design
title: "Pinout · an art desk for Dabaoski"
description: "A visual index of the 26 gallery originals, two Tailwind layouts, marks, type, board and scene assets, with crops, caption guidance and technical illustration sources."
resource: /design/materials0.gpt63a.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-15"
updated: { by: "model:openai/gpt-6.2-sol#high", at: "2026-12-16" }
sources:
  - resource: "opencode://ses_d83a326afffe6tOdHjqy5mQpRj"
    title: "Verified the current masthead exports and press-kit inventory during Dabaoski integration"
  - resource: "opencode://ses_d8433b7c8ffeujtVcuqENAYnJV"
    title: "Updated the current Dabaoski identity, article mark and artwork routes"
  - resource: /personas/README.md
    title: "League and Raster portraits and their optical cuts"
  - resource: /afterglow/art/README.md
    title: "The White Russian in the room and Tailwind's red print"
  - resource: "opencode://ses_d84331519ffeWd3l5OKiwT13kx"
    title: "Inspected the gallery, print and logo proofs, models’ stills, local visual references and technical drawings; checked dimensions, alpha and pad alignment; proposed Pinout selections"
  - resource: /README.md
    title: "Gallery, copy and studio source history"
  - resource: /contact-sheet.webp
    title: "All 26 compositions in reading order"
  - resource: /gallery.js
    title: "Original paths, placement modes, mats and copy"
  - resource: /tailwind/README.md
    title: "Poster, sleeve and the registration illustration"
  - resource: /logos/README.md
    title: "Press kit, optical cuts and lettering"
  - resource: /dark-frames/README.md
    title: "Portrait construction and supplied references"
  - resource: /dabao/README.md
    title: "Development board model, revision history, upstream design and limits"
  - resource: "file:///home/rektide/src/le/dabao-sideways-front.jpg"
    title: "Component-side photograph for orientation and silkscreen comparison"
  - resource: "https://github.com/baochip/dabao/tree/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd/docs/pinout"
    title: "Front, back and physical pad numbering inspected in the local archive at this revision"
  - resource: /carpet/README.md
    title: "Room plate placement, rug and textile sources"
  - resource: /hardware/README.md
    title: "Prop portraits and the supplied lock study"
  - resource: /use-gpu/README.md
    title: "Turntable, stills and browser captures"
  - resource: /use-gpu/scenes/README.md
    title: "Key change, still and live layers, sets and proofs"
  - resource: "file:///home/rektide/src/le-baoski/services/baosk-presence-svc/README.md"
    title: "Bare-board presence versus the two physical switches"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/reader-key.md"
    title: "Reader labels, colors and evidence distinctions"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/index.md"
    title: "Five reading routes and two illustrated scenes"
  - resource: "file:///home/rektide/src/le-baoski/blog/kit/README.md"
    title: "Live illustration sources versus generated previews"
  - resource: "file:///home/rektide/src/le-baoski/blog/kit/xous/feedback0.gpt63a.md"
    title: "What must survive a resize or rewind in Two slips and Two lamps"
  - resource: "file:///home/rektide/r/le-baoski/campaign/README.md"
    title: "Earlier campaign diagram and figure directory"
---

# Pinout · an art desk for Dabaoski

**Give the old gallery the covers. Give the board its own figure.** A woven highway
can introduce a journey through four processes much better than a small rendering of
a PCB. When the reader needs to find a contact, change registers completely: show
the board flat, name the face and connector end, put the callout on the actual pad.

[Shortlist](#shortlist) · [26 prints](#gallery) · [Page forms](#forms) ·
[Type and surface](#stock) · [Marks](#marks) · [Board](#board) ·
[Props and scenes](#sets) · [Technical art](#technical) · [References and sources](#sources)

The original gallery inventory is from lebaosite
`3a3d9b447d3f5ed42f76d5ef449984c95b4321f2`, before the separate persona work.
The site masthead pairs the [League Dude](../personas/league/dude.svg)
with [The Little Dabaoski](../logos/lettering/masthead.svg). See also
[the two new prints](../afterglow/art/README.md)
and [the recovered wool and border](../carpet/README.md#the-carpet-under-dabao).
Paths are from the repo root unless prefixed with `~/`. The recommendations and
sample captions below are editorial proposals. Everything needed for the page
compositions already exists here.

<a id="shortlist"></a>

## What I’d put on the first pages

| Assignment | First choice | How I’d set it |
| --- | --- | --- |
| Technical home | [Royal bus](../rug/loom-royal-bus.svg) | **Show the entire rug.** Navy title panel on the left, print on the right. At first glance it’s a rug; at second glance every flower has a route to the chip. That discovery is the best introduction to the name and the stack. |
| Hardware or first connection · Dude, Linux user | [Dabao v3c on wool](../rug/dabao-pile.webp) → [socket detail](../use-gpu/stills/socket.webp) | A short cream title over shaded wool at left; cut to USB-C at the reader’s eye level beside the first practical step. Use the [overhead](#board) for touch. |
| Following a request · Walter, security engineer | [Switchback](../rug/dusk-switchback.webp) → [Two slips](#technical) | Lead with the road and one question: **Who’s listening while the key waits?** At the handoff, replace the landscape with the receipt and the later message. Keep results on plain paper. |
| What a key does · Donny, high-level | [Vacancy](../rug/dusk-vacancy.webp) → [Seven–ten](../spare/studio-seven-ten.webp) | Open on the improbable floating rug. Answer the sign-in question in the text. Leave a two-word reminder between the pins at the end: **Register another.** |
| Across a long page | [Interchange](../rug/noir-interchange.webp) or [Sundaze](../rug/foil-sundaze.webp) | One wide, wordless interruption at a change of viewpoint. Road into town for a return trip; twin lenses for what site and key each see. Put the next question **below**. |
| Background or small break | [Paper](../tailwind/grain.svg) + [weave](../tailwind/weave.svg) | One narrow woven selvedge between opening art and article. Keep commands, tables, receipts and figures on an even field. Reserve the [sunset room](../carpet/backdrop.webp) for a single floating object. |

**Best double bill:** [Deep pile](../rug/studio-pile.webp) and
[Dabao v3c](../rug/dabao-pile.webp), locked to the very same rectangle. Label the
first *Imagined key · bowling-ball touch disc* and the second *Dabao v3c · studio
render of the development board*. Let the reader compare the round corners, loop
and disc with the square board, four mounting holes and two switches. Keep both
labels visible. This is worth a full spread about the design; on a setup page
lead directly with the second shot.

<a id="gallery"></a>

## The gallery · 26 clean prints

[Open the picker](../index.html#artwork) to try live copy, turn **Show copy** off
to see the full print, and use **Original** for the asset. A page link is
`index.html#` plus the filename without its extension, e.g.
[Vacancy with type](../index.html#dusk-vacancy). The hearts are local to the
browser; send the link. Numbers here follow **All**, left to right across each
row of the [sheet](../contact-sheet.webp): 01–02 / 03–06 / 07–10 / 11–13 /
14–16 / 17–19 / 20–22 / 23–26.

[![The complete contact sheet: two board studies, eight more rugs, six cocktails, six spares and four board portraits](../contact-sheet.webp)](../index.html#artwork)

**Read across the families.** The noun sets the subject; the prefix tells you
how it will take type. All are 2:1. **Studio** (2400 × 1200 WebP) builds volume
with real shadows, reflections and depth of field. **Loom** (1600 × 800 SVG)
draws the world in lines and repeat motifs, with embedded grain. **Noir**
(2000 × 1000 WebP) gives it a light source and a camera. **Dusk** (2200 × 1100
WebP) moves the incident right and opens up the left. **Foil** (2000 × 1000
WebP) hides electronics in familiar objects; let people find the joke.
**Dark frames** and the **Dabao** rug study are 2400 × 1200 WebPs.

In the tables, **L/R/C** is the suggested position of *live lettering*, **out**
means on adjoining stock. Percentages describe the original image, from the left
or top. They’re crop starting points, not tested contrast guarantees. For a 2:1
print in a square, you get half the width: `object-position: 90% center` keeps
x≈45–95%, not the last 10%. A 3:1 strip keeps just two thirds of the height.
When both edges tell the story, use the full print and stack the heading on mobile.

### Rug · who or what is travelling?

| # · original | What carries the picture | Set / protect |
| --- | --- | --- |
| 01 [Deep pile · `rug/studio-pile.webp`](../rug/studio-pile.webp) | A diagonal of gold pads almost disappears into the diamonds of the wool. A pool of warm light catches the little three-hole disc and lanyard eye. | **L** shaded. Keep the lower USB lip and upper eye together; square at 95% works. Concept. |
| 02 [Dabao v3c · `rug/dabao-pile.webp`](../rug/dabao-pile.webp) | The same highlight now catches two raised plungers. The dark, diamond-set chip sits in a surprisingly large green clearing amid the knots. | **L** first third. Keep x≈50–95%, y≈18–88%. Don’t shave off the corner holes for a shallow masthead. Model. |
| 03 [Royal bus · `rug/loom-royal-bus.svg`](../rug/loom-royal-bus.svg) | Tiny paired birds and branching flowers give way to gold traces, then a square chip inside the indigo lozenge. Pale fringes close the composition. | **Out** on `#162538`. Full edges for a cover; a centered 3:1 detail can sacrifice the borders if the caption names the chip. |
| 04 [The deep end · `rug/noir-deep-end.webp`](../rug/noir-deep-end.webp) | Top-down, nearly abstract turquoise glare, with an orange curve of deck and a steel ladder fixing the scale. Sunlight bends across the red textile. | **Out**. Keep the left rail and a dry corner or the pool becomes a pattern. Strong cold opening before a warm paper page. |
| 05 [Night flight · `rug/loom-night-flight.svg`](../rug/loom-night-flight.svg) | A broad teal wave with a lifted corner cutting into a cream moon. The distant violet ridges and black cypresses make it look high. | **Out**. Keep both tips and the sliver of valley below; use as an interlude rather than a thin ribbon. |
| 06 [Interchange · `rug/noir-interchange.webp`](../rug/noir-interchange.webp) | An outsize tasselled edge becomes a freeway. A tiny yellow car and palm silhouettes pull the eye up toward the city against the orange disc. | **Out**, or very short **L** with shade. Keep the low fringe and the right skyline. Good lead-in to 08. |
| 07 [Vacancy · `rug/dusk-vacancy.webp`](../rug/dusk-vacancy.webp) | Now we’re at water level. A string of bulbs and a pink balcony run behind a buckling carpet; its reflection breaks in the pool. | **L** cream, x≈5–40%. Retain moon, flying hem and water together on the right. Best atmospheric header. |
| 08 [Switchback · `rug/dusk-switchback.webp`](../rug/dusk-switchback.webp) | The weave comes up out of shadow at the bottom, winds past telegraph poles, and carries the wagon straight into a white-hot sun. | **L** over the mesa, not over the glowing road. Square at 85–90%; leave the road’s entry visible below the car. |
| 09 [Kilim · `rug/foil-kilim.webp`](../rug/foil-kilim.webp) | The carpet **is** the key: a chunky socket at lower left, jewel-like disc, repeating gold edge and thread at upper right. Hard offset shadow on orange. | **Out** on oxblood. Both ends make the joke. Excellent illustrated cover for a design story; a poor hardware locator. |
| 10 [Sundaze · `rug/foil-sundaze.webp`](../rug/foil-sundaze.webp) | Tortoiseshell on a woven border; left lens has three holes in the sun, right lens a sweep of luminous road. A bridge from 06 to the portraits. | **Out**. A 3:1 center cut keeps both views and sheds some border. Never center-crop to a square of just the bridge. |

### White Russian · a pause, a mix, a change of state

| # · original | What carries the picture | Set / protect |
| --- | --- | --- |
| 11 [On the rocks · `white-russian/studio-on-the-rocks.webp`](../white-russian/studio-on-the-rocks.webp) | A heavy fluted base on polished wood; the tiny green concept key is almost a second reflection. Mint and amber bar lights run horizontally. | **L** with shade crossing the mint line. Preserve the lowest fifth or the key vanishes. An aside on scale, not a measurement. |
| 12 [Sundown · `white-russian/loom-sundown.svg`](../white-russian/loom-sundown.svg) | Hard blue facets of ice, a thin pour entering from the top, loose cream shapes below. Beans scatter into the palm shadows. | **Out**. For a square, center just right of midpoint and keep the full height. The descending line is the action. |
| 13 [Undertow · `white-russian/noir-undertow.webp`](../white-russian/noir-undertow.webp) | Front-on, amber rim light and a pale whirlpool in the glass echo the crescent outside. The mirrored base doubles the weight. | **Out**. A centered square is a fine spot; favor the right slightly for the crescent. Put the caption under the reflection. |
| 14 [Poolside · `white-russian/studio-poolside.webp`](../white-russian/studio-poolside.webp) | Dark jade grout lines counter the diagonal napkin. Seen from above, the swirl is a great round dial beside the little concept key. | **L** on tile. The key sits near x=50%, not at the far right; leave some cloth to its left. Best daylight alternative to 11. |
| 15 [B-side · `white-russian/dusk-bside.webp`](../white-russian/dusk-bside.webp) | Ice lights up like a marquee against pleated burgundy curtains. A needle reaches in from the left: the coaster has grooves. | **L** high. Keep the tonearm and lower rim; ideal link back to the record sleeve. This is a separate print from Tailwind B. |
| 16 [Cold boot · `white-russian/foil-cold-boot.webp`](../white-russian/foil-cold-boot.webp) | Turquoise packages trapped in three ice cubes, coffee spiral and an orange square coaster tipped across a teal field. | **L** upper left. Square at 90% for all three cubes. A witty restart break; the three chips carry no architectural count. |

### Spare · preserve the pair

| # · original | What carries the picture | Set / protect |
| --- | --- | --- |
| 17 [Seven–ten · `spare/studio-seven-ten.webp`](../spare/studio-seven-ten.webp) | White pins at the quarter marks under a symmetrical stepped marquee. The vacant green wall between them is the point. | **C** short, x≈34–66%, above the reflections. A 3:1 crop biased slightly upward keeps both pins; on a phone move words below. |
| 18 [Comet · `spare/loom-comet.svg`](../spare/loom-comet.svg) | A marbled pink ball, yellow-hot diagonal streaks and arrows in the lane. The pins frame the trajectory like opening curtains. | **Out**. Keep width, including the left tail. Use at a decisive action, not behind instructions. |
| 19 [Long odds · `spare/noir-long-odds.webp`](../spare/noir-long-odds.webp) | Low and dead center behind a black ball, with red on one shoulder and cyan on the other. Two vertical reflections meet a bright star overhead. | **Out**. Keep symmetry and the foreground ball. A good question before explaining why a spare matters. |
| 20 [Twins · `spare/studio-twins.webp`](../spare/studio-twins.webp) | Green/gold and ivory/copper concept keys lie slightly out of step across a sweeping stack of paper stripes. | **L** with shade. Right half for a square pair. Say *two separately registered keys*; these are imagined finishes, not devices for sale or cloned credentials. |
| 21 [Perigee · `spare/dusk-perigee.webp`](../spare/dusk-perigee.webp) | The ball has become a molten planet; two pins tilt around its rings. A small dim planet balances the lower left. | **L** on the star field. Keep the far-right pin. Best spare header for a longer question that won’t fit 17. |
| 22 [Hot swap · `spare/foil-hot-swap.webp`](../spare/foil-hot-swap.webp) | Stripes shoot in low from the left; two startled pins reveal sockets in their feet. A dark bowling ball eclipses the explosion. | **L** high, above the stripes. Keep both sockets, especially the small one at right. Put this *after* the practical USB figure as a punchline. |

### Dark frames · the board is the face

| # · original | What carries the picture | Set / protect |
| --- | --- | --- |
| 23 [Last exit · `dark-frames/last-exit.webp`](../dark-frames/last-exit.webp) | A small, tilted silhouette emerges from near-black. Copper strands part at the socket; two sunset horizons light the shades. | **L** cream, almost half a frame free. Square at 90%. Use [the layers](../dark-frames/source/last-exit.svg) if the head must move. |
| 24 [Room service · `dark-frames/room-service.webp`](../dark-frames/room-service.webp) | Extreme close-up, silver-black hair at the edges. The contact rows run across the forehead and jaw; red medallions stare back. | **Out**. Keep both lenses, especially in a shallow center strip. The [cover supplied two actual samples](../dark-frames/README.md#working-layers); use 10 for a different treatment of the motif. |
| 25 [Tailwind · `dark-frames/tailwind.webp`](../dark-frames/tailwind.webp) | Ink ribbons stream off the left edge, enclosing a tilted green board, striped shades and a red sun. The gold on the right is printed paper, not a flat fill. | **R** dark, begin around x=56%. For a square use the left side; see the two deliberate cuts below. Save this for the campaign entrance. |
| 26 [House lights · `dark-frames/house-lights.webp`](../dark-frames/house-lights.webp) | The horizontal board almost floats in black. Blue and pink edge light picks up the hair; the lanes converge in two pinpricks inside the glasses. | **R** light, last third. A left-biased crop can keep the face, but the tiny pin decks need a large reproduction. Pair with 19. |

<a id="forms"></a>

## Three page forms to borrow

- **[Gallery](../index.html#loom-royal-bus) · the spread.** The most useful
  template for technical titles of unpredictable length. [The placement list](../gallery.js)
  supplies each mat and alt description. [The stage](../site.css) uses 36:64
  title to art for `spread`, a removable left fade for most right-heavy prints,
  and a radial shade for 17. At ≤720 px it puts the image above the copy. The
  normal wide stage is 2.26:1; **clean** restores the original. The ink-brown
  navigation, fine rules, numbered contact sheet and little inset stars are
  useful references for an article directory. The heart, grid, arrow, open-link
  and spark are inline symbols in `index.html`, not files.
- **[Tailwind A · poster](../tailwind/index.html) · the invitation.**
  [poster.css](../tailwind/poster.css) gives the print the whole width, splits
  it 55:45, and tilts the live question −4° with two flashes and a cut-paper
  underline. Below 50rem the face sits above the type (`13% 33%`); the far
  right of the same print supplies more stock behind the words. The real gem
  for Pinout is **below the woven rule**: numbered steps at left, an angled
  board over a striped CSS sun at right, a figure number and *Studio render*.
  Borrow that spread for a first run, with one short action per step.
- **[Tailwind B · record sleeve](../tailwind/side-b.html) · the explanation.**
  [sleeve.css](../tailwind/sleeve.css) gives the question a 42% left column.
  The right holds a −6° square sleeve: 87% image at `4% center`, 13% dark
  caption rail. The partly exposed vinyl, glint, grooves and three speed
  stripes are CSS. On narrow screens the title, sleeve and blurb read down.
  Borrow **The pause** for comparisons: radio choices *Wait / Touch / Cancel*
  leave the first receipt fixed while the next line and its explanation change.
  Caption it *Illustrated registration · no device needed*. This example runs
  in HTML/CSS; it neither measures the board nor initiates a registration.

Both use [print.css](../tailwind/print.css), real links, and four optional
question drawers. The [editing guide](../tailwind/README.md#editing-the-print)
connects these to the underlying stories. Take one opening treatment per page.
Hold the type, rule weights and caption position steady as the art changes.

<a id="stock"></a>

## Type, paper and small repeatable parts

| Material | Use |
| --- | --- |
| [Fraunces roman](../type/fraunces/files/fraunces-latin-full-normal.woff2) · [italic](../type/fraunces/files/fraunces-latin-full-italic.woff2) | Local Latin variable faces, 100–900. Tailwind’s starting point is 830, `SOFT` 75, `WONK` 1, `opsz` 90. Tight dark shapes and a rust italic last phrase make a question read like speech. Relax tracking and line height for longer technical headings. |
| [DM Sans](../type/dm-sans/files/dm-sans-latin-wght-normal.woff2) | Local Latin upright, 100–1000. Use 500/1.55 for explanation, heavier for labels. The small tracked uppercase figure style belongs on the number and medium; let a full caption be ordinary sentence case. Use system monospace for commands and aligned diagrams. [DM Sans](../type/dm-sans/LICENSE) and [Fraunces](../type/fraunces/LICENSE) carry OFL 1.1 terms. |
| [Gallery stock](../site.css) · [Tailwind stock](../tailwind/print.css) | Gallery: warm `#faf4e6`, brown `#302118`, rust `#a53f24`, gold `#ffbf68`. Tailwind pushes the paper to `#fff3d6`, ink to aubergine `#211826`, red `#ab301b`, gold `#ffc258`. I’d use the quieter gallery paper under long reads. |
| [Print grain](../tailwind/grain.svg) · [proof grain](../logos/grain.svg) | Two 160 px stitched noise tiles. Print has its own .28 opacity. The book applies the second via a [.13 multiply overlay](../logos/book.css); don’t substitute it at full strength. Let one layer do the work. |
| [Weave](../tailwind/weave.svg) · [flashes](../tailwind/flashes.svg) | The actual horizontal repeat is **104 × 28**: red rails, alternating gold diamonds, ivory triangles. Repeat on x at natural height or 21 px as on A’s phone layout. The two black/red glints share a 72-unit square. For a plainer rule choose B’s `--stripes` instead. |

For a closer view of the textile, [Royal bus](../rug/loom-royal-bus.svg) has
`trace`, `bird`, `rail`, `shortRail`, `border` and `pins` groups. Its origin is
the center (`viewBox="-800 -400 1600 800"`); keep referenced definitions with
the artwork. The other Loom files similarly contain useful pieces (`star` and
`cypress`, `bean` and `palm`, `bottle` and `ball`). These prints have edges,
lighting or embedded grain. Don’t tile the whole picture behind paragraphs.

<a id="marks"></a>

## Which signature?

For site headers, use the [masthead guide](../logos/README.md#masthead): pair
the League Dude with the **280 × 82** lettering cut. The small “The Little”
sits above Dabaoski. Use the [reverse cut](../logos/lettering/masthead-reverse.svg)
on dark stock. [The shared stylesheet](../logos/brand.css) sizes the portrait
and lettering independently.

| Campaign | Technical series |
| --- | --- |
| [![Day trip with Cruise](../logos/day-trip/png/day-trip-cruise-640.png)](../logos/day-trip/day-trip-cruise.svg) | [![Exchange with Bus](../logos/exchange/png/exchange-bus-640.png)](../logos/exchange/exchange-bus.svg) |
| **Dabaoski** · [Cruise](../logos/lettering/cruise.svg), sloping script and a swash under the name. | [Bus](../logos/lettering/bus.svg) · the square-cut technical lettering. |

An [earlier mark](../mark.svg) pairs a rust bowling ball, three speed
trails and a glint with **live** Fraunces. Compare Day trip + Cruise on paper
and in [reverse](../logos/day-trip/day-trip-cruise-reverse.svg).
For lettering *on* the Tailwind print use **Cruise alone**:
the board already has sunglasses. Keep one site signature through navigation;
the other marks can introduce a story without competing for the masthead.

| Mark master | Silhouette and best size of job |
| --- | --- |
| [Day trip](../logos/day-trip/day-trip.svg) | Red smiling sun, flyaway black wave, diagonal lens stripes. A pocket Tailwind for a cover, sticker or avatar. |
| [Counterpart](../logos/counterpart/counterpart.svg) | Orange L cradles a leaning black b with a socket-shaped counter. [Micro](../logos/counterpart/counterpart-micro.svg) for a tab; [one ink](../logos/counterpart/counterpart-ink.svg) for a restrained hardware heading. |
| [Exchange](../logos/exchange/exchange.svg) | Two opposing slips, teal and ink, meet at an orange dot on a diagonal. Strong at small sizes; introduces message passing without pretending to be a flowchart. |
| [Kilim](../logos/kilim/kilim.svg) | Nested stepped diamond and four loose stitches. A single centered section stop when the full weave would be too loud. |
| [Side spin](../logos/side-spin/side-spin.svg) | Saturn with three finger holes and a glint. Echo of Perigee; a good dark endpaper in [reverse](../logos/side-spin/side-spin-reverse.svg). |
| [Spare](../logos/spare/spare.svg) | Leaning pin, impact rays, tiny yellow connector. The whole Hot swap joke in the margin of a backup reminder. |
| [Bao to go](../logos/bao/bao.svg) | Pleated smiling bun, two steam wisps and red tray. Community or thank-you mark; not the chip maker’s emblem. |
| [Last call](../logos/last-call/last-call.svg) | Tilted tumbler, red cherry, blue ice, cream wave. End-of-article aside or event, not an error or status icon. |

[Logo book](../logos/index.html) · [ZIP](../logos/dabaoski-logos.zip) ·
[master/export rules](../logos/README.md#files-and-regeneration) · [exporter](../logos/export.py).
The kit contains **109 SVGs and 234 transparent PNGs**:

- [League Dude](../logos/README.md#start-here) comes as a portrait and paired
  with [Masthead](../logos/league-dude/league-dude-masthead.svg),
  [Cruise](../logos/league-dude/league-dude-cruise.svg) or
  [Bus](../logos/league-dude/league-dude-bus.svg). The reverse lockups
  keep him in color against white lettering.
- For slug `N`, `logos/N/N.svg` is the 128-unit drawing, `-micro.svg` a separate
  16-unit cut, `-ink.svg` and `-reverse.svg` single-color versions. The four
  reader suffixes below use the ink drawing. Add `-cruise` or `-bus`, optionally
  `-reverse`, for a 5:1 lockup. `symbol` and `lettering` are separate groups.
- In `logos/N/png/`, `N-32.png`, `N-ink-128.png`, `N-reverse-512.png` illustrate
  the pattern. Sizes 16/32/64/128/256/512; only 16 and 32 **color** use the
  micro. Lockups are 640 × 128 or 1280 × 256; e.g.
  [Exchange on dark](../logos/exchange/png/exchange-bus-reverse-1280.png).
  [Lettering alone](../logos/lettering/) is drawn paths, no font required:
  Masthead 280/560 px wide, Cruise 520/1040, Bus 556/1112, each also in reverse.

The [reader key](file:///home/rektide/src/le-baoski/blog/wave0/reader-key.md)
colors a *question*, not a person. Anyone can open any note. Keep its words,
border and pale ground together; don’t assign four permanent identities to three
personas. Examples with Exchange:

| Reader question | Accent / ground |
| --- | --- |
| [Using a key](../logos/exchange/exchange-using-a-key.svg) · What do I do? | `#006451` / `#e4f4ed` |
| [Building sign-in](../logos/exchange/exchange-building-sign-in.svg) · What can a site ask? | `#22539b` / `#eaf2ff` |
| [Building a key](../logos/exchange/exchange-building-a-key.svg) · What runs where? | `#8c410b` / `#fff0d9` |
| [Checking claims](../logos/exchange/exchange-checking-claims.svg) · What actually ran? | `#704080` / `#f4ecfa` |

<a id="board"></a>

## At the bench · which green board?

**The imagined key** appears in 01, 11, 14 and 20; 09 turns it into a rug.
Its source is [Twins, Blender 4.5](../spare/studio-twins.blend), including both
finishes, parent objects, ribbons, lighting and camera. The disc with three
holes is the fastest giveaway. It has no place under a “touch here” arrow.

**The development board model** in 02 and underneath 23–26 is a presentation
adaptation of [Dabao v3c](../dabao/README.md#geometry-and-provenance) by bunnie /
Baochip ([CERN-OHL-W-2.0](../dabao/LICENSE)). The PCB is 41 × 21 mm. A diamond-set
package, USB-C receptacle, two tactile switches and the paired rows of 16 lands
match the [reference photograph](file:///home/rektide/src/le/dabao-sideways-front.jpg).
The model includes estimated switch profiles, a simplified added package and
illustrative finishes. It is not a photograph, fabrication drawing or test result.

| Use | File and framing |
| --- | --- |
| Hero figure on stock | [Angle](../dabao/angle.webp), 2400 × 1728, transparent, USB-C forward left. Soft highlights, surface traces, baseline sloping up to the right. More headroom above than below. Works over A’s sun; use `contain` and cast a shadow from the alpha, not the rectangular box. |
| Flat locator | [Switches](../dabao/switches.webp), revised 2400 × 1200 transparent overhead with no lettering. Use [branded.svg](../dabao/branded.svg) for the same base with the real white Baochip emblem and wordmark beside RESET. The embedded layer is raster; `silkscreen` is vector. **No pin names** in either. [Upright emblem](../dabao/baochip.svg) is white manufacturer artwork, distinct from the eight project marks. |
| What changed | [Original overhead](../dabao/overhead.webp) is registered to the same frame. [Switch comparison](../dabao/switch-comparison.webp) is a 1372 × 680 opaque two-up: angular shield at left, longer flats and rolled lip at right. Use in a model-making note, not a choice of controls. |
| Small insets | [GPU board](../use-gpu/stills/board.webp) 888 × 524, brighter green, harder shadows, branded and trimmed to the edges; add padding. [Socket](../use-gpu/stills/socket.webp) 1292 × 641, head-on mouth with the board running off the top/right. Both have alpha. [Ink detail](../use-gpu/stills/ink.webp) 812 × 641 is **opaque RGB**: upright white legend, green edge to edge, switch just entering below. Treat as a rectangular macro. |
| Edit or relight | SolidCraft [original](../dabao/dabao.sc) → [revised switches](../dabao/switches.sc) → [branded](../dabao/branded.sc); [build](../dabao/build.ts), [revision](../dabao/switches.ts), [ink](../dabao/silkscreen.ts). [Original GLB](../dabao/dabao.glb) or [branded GLB](../dabao/branded.glb) for 3D; keep root scale. [Studio Blender scene](../dabao/studio.blend) has packed top-face maps, two cameras and a separate factory `SILKSCREEN` material switch, off by default. |

### A callout that lands on the right contact

For the [default bare-board presence configuration](file:///home/rektide/src/le-baoski/services/baosk-presence-svc/README.md),
the target is **PB12 beside GND**, not PROG, RESET or a rendered round button.
With the component face up and USB-C **at the top**, PB12 is second from the
bottom on the right, above GND. In the **USB-left** photo and flat cutouts,
that pair is at the **top right**, PB12 just left of GND. The
[pin table](https://github.com/baochip/dabao/blob/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd/docs/pinout/pins.csv#L18-L19)
names physical indices 26 and 25 respectively.

For an overlay on the untrimmed 2400 × 1200 `switches.webp`, the two bore
centers are approximately **(2088, 136)** and **(2220, 136)**, from the upper
left, measured from the alpha openings and cross-checked against the photo.
Ring the gold around the first and label the neighbor outside the board.
Keep art and annotations in one coordinate system. Don’t transfer those pixels
to the oblique cut, dark portraits or viewer. For a literal pin map use the
[upstream front, back, labels and tables](https://github.com/baochip/dabao/tree/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd/docs/pinout);
the front PNG alone shows exposed footprints where the populated model has the
socket and central package.

<a id="sets"></a>

## Set dressing and live views

| Need | Material and limits |
| --- | --- |
| Empty stage | [Room plate](../carpet/backdrop.webp), 2240 × 1120 opaque. Table lamp and record cabinet at left, low chair and striped cushion at right, empty amber paneling in the middle. The rug is baked in. Set **one** object over the medallion, base at about (50%, 75%); keep its shadow separate. No second carpet. |
| Just the textile | [Carpet cutout](../carpet/proof.webp), 1800 × 1062 **transparent** despite the filename; [carpet.glb](../carpet/carpet.glb) for a different view. Ivory stepped center, madder field, indigo flowers, flax cords and curled corners. A third design, neither the Deep pile ground nor Royal bus. [Weave chart](../carpet/weave.py), [mesh](../carpet/carpet.py), [room](../carpet/room.py), [lighting](../carpet/render.py). [Scale notes](../carpet/README.md#placement): ~66 mm including fringe, 1× for a 50 mm key, 55× in the room. |
| Old key / lock metaphor | [Brass trefoil](../hardware/skeleton-key.webp) with green stone and stepped bit · [silver padlock](../hardware/padlock.webp) with a high bright arch and green bowling badge. Transparent 1440 × 1800 portraits; the subjects use only about half the frame width. Align by height, leave the bow and shackle intact. [Key GLB](../hardware/skeleton-key.glb), [lock GLB](../hardware/padlock.glb), [profiles](../hardware/build.py), [studio](../hardware/studio.py). Both ~50 mm tall, Y up. They’re metaphors, not separate parts supplied with the board. |
| Inspect hardware | [Turntable](../use-gpu/index.html) on warm stock: orbit, USB-C and upright logo close-ups, ink toggle. Use the [stills](../use-gpu/stills/) above for print. [Turntable](../use-gpu/turntable.webp), [portrait](../use-gpu/portrait.webp), [socket](../use-gpu/socket.webp), [ink on](../use-gpu/ink.webp) and [off](../use-gpu/bare.webp) **outside** `stills/` are UI captures. Useful for a guide to the controls. |
| Show a transformation | [Full cycle](../use-gpu/scenes/index.html#cycle) dissolves brass → board → silver → board → brass. [Cycle thumbnail](../use-gpu/scenes/cycle.webp) shows all three together at 480 × 261; that is a menu picture, not one instant in the loop. [Room](../use-gpu/scenes/room.webp), [floor](../use-gpu/scenes/floor.webp) and [mini](../use-gpu/scenes/mini.webp) are 320 × 174 previews: furnished room, horizon of wool against amber, tiny flying rug against teal. Don’t enlarge these for headers. |

The player’s `#room`, `#floor` and `#mini` sets pair one prop with the board;
[lock on mini](../use-gpu/scenes/index.html?prop=lock#mini) is a good scale joke.
[Proofs](../use-gpu/scenes/proof/) record key, board, dissolve, lock, room, floor,
phone and cutout states **with controls**. See [layers](../use-gpu/scenes/layers.ts),
[framing and shadow](../use-gpu/scenes/player.css) and [playback](../use-gpu/scenes/README.md).
Serve the repository root for 3D. On disk the viewer offers stills and the
player can dissolve flat cutouts. For a technical article I’d link the live
view from a still; the reader can inspect it without a moving background.

<a id="technical"></a>

## The other illustration studio · `~/src/le-baoski/`

The [opening series](file:///home/rektide/src/le-baoski/blog/wave0/index.md)
already has a visual language for **explaining** things. There is more useful
art in the drawing code and text diagrams than a search for image files suggests.

- [Two slips](file:///home/rektide/src/le-baoski/blog/kit/xous/slips.ts):
  mint sign-in desk, golden ticket marked **0**, coral envelope, Xous partition,
  cream ledger and a finger over a red button. Rewind the touch; the ticket
  remains. That is the more detailed cousin of B’s receipt and the Exchange
  mark. Caption: *The check has started. Confirmation is a separate message.*
  Keep both desks; the button stands for an event, not a Dabao component.
- [Two lamps](file:///home/rektide/src/le-baoski/blog/kit/xous/lamps.ts):
  two orange pendants against starry blue. A single nicked sheet stays still
  while the light changes sides. The underlined **SUN** and the **MOON** below
  must both fit. Caption: *The reader can see the whole loaned page, even below
  the three bytes marked valid.* A particularly good follow-on to Night flight.
- [Printed stock](file:///home/rektide/src/le-baoski/blog/kit/xous/print.ts)
  supplies a 53 × 41 fiber tile, cut-paper shadows, Georgia and small Arial
  labels. [Placement plan](file:///home/rektide/src/le-baoski/blog/kit/xous/post.json)
  and [kit guide](file:///home/rektide/src/le-baoski/blog/kit/README.md) lead
  to the editable Lit/SVG scenes, captions and controls. The two desks stack
  below 600 px. The [folded card](file:///home/rektide/src/le-baoski/blog/kit/fixture/card.ts)
  is a small prediction/reveal example. The local filmstrips and reader-key
  study under `.test-agent/` are review proofs, not dependencies. The latter’s
  four tinted questions beside a plain article are a useful wide-page precedent.
- [System design](file:///home/rektide/src/le-baoski/blog/wave0/system0.gpt63a.mdx),
  **What fits inside an ID** and **The return trip**, has a nested packing
  slip and a short process tree. Use these as legible live text; keep the
  241-byte ID attached to its worked example. For a fuller drawing compare
  [packaging §4.1, T2](file:///home/rektide/src/le-baoski/docs/XOUS_PACKAGING_ANALYSIS.md)
  with [architecture §1](file:///home/rektide/src/le-baoski/docs/XOUS_ARCHITECTURE.md):
  the latter’s opening box diagram omits the separate crypto process and shows
  optional LED hardware. Don’t reproduce it as a complete default-board map.
- [Earlier campaign figure index](file:///home/rektide/r/le-baoski/campaign/README.md):
  ASCII layouts, chart briefs and Mermaid **source**, including
  [the callback sequence and state chart](file:///home/rektide/r/le-baoski/campaign/presence-without-async.mdx),
  [trust boundaries and byte layouts](file:///home/rektide/r/le-baoski/campaign/zero-crypto-in-the-usb-parser.mdx)
  and [the protocol matrix](file:///home/rektide/r/le-baoski/campaign/ctap22-and-sk-keys.mdx).
  Check the build and revision before redrawing a claim.

**Caption discipline:** name what the eye cannot tell. *Dabao v3c · studio
render · component side, USB-C left.* For a diagram, state what stays put and
what changes. For a result, name the run: the [opening cancellation
example](file:///home/rektide/src/le-baoski/blog/wave0/lead0.gpt63a.mdx)
is a host test with simulated inputs. A print can pose a question; only put
*measured on board* beside an actual board measurement. Decorative dividers
need no repeated narration; a locator needs the same orientation and contact
names in nearby text.

<a id="sources"></a>

## Reference shelf · not site assets

**Local studies, 15 December.** Names here are relative to `~/Downloads/`.
Use them for art direction only; no page needs to read from Downloads.

| Reference | What to carry forward |
| --- | --- |
| `dude.webp`, `walter.webp`, `donny.webp` | Small, roughly 210–230 px studies. Open palms, relaxed gray layers and dark glasses; amber lenses, close crop and khaki vest; pale yellow bowling shirt, paired pockets and puzzled forward look. The first is letterboxed. Match **eye lines and head size**, not file bounds, when judging the separately produced personas. |
| `biglebd002_lyrd04.jpg` | Two figures turn toward us on opposite sides of a scoring console; the lanes recede behind them. Better cue for two viewpoints sharing a question than two unrelated portrait boxes. |
| `47BSLA8cni7P9Ztjz9Pwtf.jpg` | A long arm along a rust banquette, cream-and-brown geometric knit, mauve tee, striped trousers. A quieter, lived-in palette for reading than another blazing sunset. |
| `The-Big-Lebowski.jpg` and smaller `images.jpeg` | Same seated composition, sleeves falling toward the knees, center part and dark frames against dotted wallpaper. The larger file matches `~/src/le/The-Big-Lebowski.jpg` byte for byte. [Dark frames](../dark-frames/README.md#working-layers) records how it informed the hair. |
| `81vw+WzITmL._AC_UF1000,1000_QL80_.jpg` | Collector cover, monochrome face, red carpet confined to two lenses, narrow bridge. Identical to the same basename in `~/src/le/`. Direct provenance for 24, distinct from the original highway reflections in 10 and 23. |
| `Biglebowskiposter.jpg` | Vertical amber cloudburst, diagonal pair balanced on a receding checkerboard, dark billing at both ends. The raised ball closes the diagonal. A useful precedent for vertical hierarchy, not a source of lettering for the site. |
| `61ko3QdgI1L._AC_SL1000_.avif` | Three short-loop silver locks in a row. The [prop study](../hardware/README.md) deliberately lengthens the loop and substitutes a bowling badge. Use the project portrait for a clean silhouette. |

**If a new crop really needs layers:** the [Last exit SVG](../dark-frames/source/last-exit.svg)
has a `portrait` group over `backlight`; `hair-back`, `dabao`, `hair-part`,
`frames` and `hair-loose` carry embedded WebPs and shadows. Move the group as
one first. The finished print adds glow and grain. This is a layered composite,
not an infinitely scalable vector.

For recovery only, these **local working studies** were present under
`~/.cache/opencode/tmp/` at inspection. They may disappear or point at an
earlier cut. Prefer the linked repo masters above; these are leads for a
redraw, not a reproducible build or a place to link from the site.

| Directory | Where to look |
| --- | --- |
| `lebaosite-dailies/` · `lebaosite-dabao/` | `studio.py` (concept token and pile), `weave.py`, `bar.py` (lane and pour), `encore.py` (pair and overhead drink); `shoot.py` in the second directory imports the studio rig for the board. The dailies `twins.blend` matches the committed Blender file. |
| `lebaoski-loom-q2T1RP/` · `lebaosite-noir-5aVu7xVB/` | Loom `bus.py`, `night.py`, `pour.py`, `seven.py`; Noir `pool.py`, `freeway.py`, `drink.py`, `bowling.py`. Each has its own `art.py`. |
| `lebaosite-dusk/` · `lebaosite-foil/` | Dusk `motel.py`, `mesa.py`, `club.py`, `orbit.py` with `draw.py`; Foil `kilim.py`, `sundaze.py`, `rocks.py`, `split.py` with `ink.py`. |
| `frame-d84b8b/` | `portrait.py`, `art.py`, `layers.py` and `pulp.py` (the gold Tailwind print). The supplied stills are reference material; use the checked-in finished portraits for layout. |
