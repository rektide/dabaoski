---
type: Design
title: "Dark frames — Da Baoski"
description: "Four static portraits of the Dabao in sunglasses, with live-copy placements and a layered source for Last exit."
resource: /dark-frames/README.md
status: draft
generated:
  by: "model:openai/gpt-6.3-astra"
  at: "2026-12-15"
sources:
  - resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q"
    title: "Updated the site identity while preserving the Dark frames art"
  - resource: "opencode://ses_d84b8bcbdffe0FCa0yy572o0RO"
    title: "Drew the hair and frames, composed and inspected the four portraits, and separated the Last exit layers"
  - resource: "file:///home/rektide/src/le/The-Big-Lebowski.jpg"
    title: "Supplied still: loose centre part, hair falling over the frames and the tilt of the head"
  - resource: "file:///home/rektide/src/le/81vw+WzITmL._AC_UF1000,1000_QL80_.jpg"
    title: "Supplied cover: double bridge, silhouette and the two rug details used in Room service"
  - resource: "file:///home/rektide/src/le/dabao-sideways-front.jpg"
    title: "Supplied photograph of the green board, contacts and switches"
  - resource: /dabao/README.md
    title: "Dabao v3c geometry and provenance"
  - resource: /dabao/switches.webp
    title: "Legend-free overhead render of the revised switches and board"
---

# Dark frames

The [Dabao](../dabao/README.md) is the whole face. The chip sits under the bridge
of the sunglasses. Turn the board upright and the USB-C socket peeks through the part.
All four WebPs are standalone 2400 × 1200 stills, with the lettering left to the
[gallery](../index.html).

| [Last exit](last-exit.webp) | [Room service](room-service.webp) |
| --- | --- |
| ![Copper hair and a highway at sunset in both lenses](last-exit.webp) | ![Silver hair framing a close-up of the board with a red rug in the lenses](room-service.webp) |
| Set a cream headline over the black left half. | Use the spread layout with copy beside the image. Keep both lenses in the crop. |
| **[Tailwind](tailwind.webp)** | **[House lights](house-lights.webp)** |
| ![Windswept ink curls, striped shades and a vermilion sun on yellow paper](tailwind.webp) | ![Blue and red light grazing the hair, with the pins set in each lens](house-lights.webp) |
| Set dark type on the right, past the ends of the curls. | Light type on the right. The pin deck is easiest to see at full size. |

## Working layers

[Last exit, layered SVG](source/last-exit.svg) embeds its own WebP cutouts. Move
`portrait` as a unit or adjust `hair-back`, `dabao`, `hair-part`, `frames` and
`hair-loose` individually. The cast shadows travel with their groups. The finished
WebP adds glow and grain across the composite.

The still guided the fall of the hair, drawn in individual strands except for the
ink ribbons in *Tailwind*. The cover supplied the shape of the double bridge and
the two small carpet samples reflected in *Room service*. The board in every shot
comes from the [clean render](../dabao/switches.webp) matched to the supplied photo.
