---
type: EditorialGuide
title: "OpenSK meets Xous: the reader key"
description: "How to introduce the reader, mark a detour, and leave the story intact on Leaflet, in email and in a feed."
resource: /blog/wave0/reader-key.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-13 }
sources:
  - { resource: "opencode://ses_d930e056fffeVGOWId7pPDKo66", title: "Human direction on headline, reader audiences, skippable detail and micro-experiences; preview and author conventions" }
  - { resource: "opencode://ses_d92feb210ffe3jtwdN3H5iLbuy", title: "Sol’s Leaflet and Leafbud source investigation and format checks" }
  - { resource: "https://github.com/hyperlink-academy/leaflet/blob/600c7b5f1f7b31b66fb626c293cc104312a12caf/app/%28app%29/%28published%29/lish/%5Bdid%5D/%5Bpublication%5D/%5Brkey%5D/PostContent.tsx#L837-L910", title: "Heading text determines anchor names" }
  - { resource: "https://github.com/hyperlink-academy/leaflet/blob/600c7b5f1f7b31b66fb626c293cc104312a12caf/app/%28app%29/%28published%29/lish/%5Bdid%5D/%5Bpublication%5D/%5Brkey%5D/Blocks/TextBlockCore.tsx#L168-L180", title: "Rich text links open another browsing context" }
  - { resource: "file:///home/rektide/src/leafbud/crates/document/mdx/tests/fixtures/rich-authoring.mdx", title: "Leafbud format 5 subpage syntax" }
  - { resource: /blog/wave0/using-a-key0.gpt63a.mdx, title: "An optional storage experiment with a named return to the user’s question" }
---

# Who picked up this post, and why?

**OpenSK meets Xous** is the story. Someone might enter it from a login
prompt, an OpenSK issue, a new Dabao or an interest in operating systems.
Give that person a reason to stay in the first few lines. Name the particular
question they can answer by the end. A strong first sentence can come first.

Use these labels for what someone wants to do **today**. The same person can
come back tomorrow for a different reason.

| Label | Reader's question | Accent / light tint |
| --- | --- | --- |
| Using a key | What is this prompt asking me to do? | Teal `#006451` / `#e4f4ed` |
| Building sign-in | What can my application ask for and verify? | Blue `#22539b` / `#eaf2ff` |
| Building a key | What does OpenSK need from the board and the OS? | Copper `#8c410b` / `#fff0d9` |
| Checking claims | What would convince me? What actually ran? | Plum `#704080` / `#f4ecfa` |

Use the words everywhere. In a renderer we control, use the accent for a
label and border and a pale background for the whole detour. Leave the main
story on paper. A reader should never have to consult a color legend first.

## A detour needs an exit before the entrance

Start short interludes like this:

> **Building a key · Optional.** To see who waits for a touch, read on.
> To keep following the sign-in, skip to **What does the site see?**

Make the return heading visible and unique. Leaflet derives its slug from
the text; a fragment link can open another tab. The words must work on
their own. For a longer excursion, link a native page once and let the
reader carry on underneath the card.

```mdx
**Building a key · Optional.** Open the diagram notes or keep reading.

<PageLink page="draft:diagram-notes" />

# What does the site see?

The site gets a signed answer.

<Page draft="diagram-notes" kind="linear">

# Who waits for the tap?

OpenSK needs to hear from the computer even while it waits for you.

</Page>
```

## Give the reader something to change

Use an embedded app for an action: delay a reply, advance one step, compare
two outcomes. Keep the question, essential observations and conclusion in
native article blocks outside the frame. The article must make sense with
the app and every optional section removed. Read it once that way.

When we show an experiment, distinguish **a drawn example**, **a test on a
host** and **a measurement on a board** where the claim appears. A detail
needed to understand the limits of a claim belongs in the main text.
