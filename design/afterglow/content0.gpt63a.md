---
type: Index
title: "Dabaoski · the material behind Afterglow"
description: "A reader’s map of the technical stories, execution explorer, drawings, hardware studies, early campaign writing and design archive."
resource: /design/afterglow/content0.gpt63a.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:openai/gpt-6.2-sol#high", at: "2026-12-16" }
sources:
  - { resource: "opencode://ses_d83a326afffe6tOdHjqy5mQpRj", title: "Verified the public firmware repository and connected it to the pinned evidence map" }
  - { resource: "opencode://ses_d842897e6ffeWI65qNXu4gvfum", title: "Linked the Afterglow content outline to the delivered introduction and checked the site entry routes" }
  - { resource: /afterglow/README.md, title: "Finished introduction and stable reading routes" }
  - { resource: "opencode://ses_d8433b7c8ffeujtVcuqENAYnJV", title: "Dabaoski name, capability-first introduction, reading routes and feedback on the first landing page" }
  - { resource: /design/pinout/features0.gpt63a.md, title: "Board, host and build evidence; older technical essays" }
  - { resource: /pinout/README.md, title: "Five linked field notes and reader routes" }
  - { resource: /xous-diagrams/README.md, title: "Source model of one GetAssertion, including schedule comparisons and the loan" }
  - { resource: /diagrams/README.md, title: "Forty small plates grouped by the question illustrated" }
  - { resource: /drafting/README.md, title: "Web reading copies and the optional local campaign shelf" }
  - { resource: /design/materials0.gpt63a.md, title: "Visual desk, technical figures, original artwork and source media" }
  - { resource: /tailwind/README.md, title: "Two earlier stand-alone introductions" }
  - { resource: /use-gpu/scenes/README.md, title: "Key change props, stages and renderers" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/index.md", title: "The five OpenSK meets Xous articles" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/README.md", title: "Ten implementation essays and a drill sheet" }
---

# Dabaoski · the material behind Afterglow

Start on the [home page](../../afterglow/index.html). The articles below
are chapters of the same site; the diagrams let a reader follow a specific
operation in more detail.

**Dabaoski is experimental FIDO2 security-key firmware for the Dabao
development board.** OpenSK speaks the authenticator side of the protocol.
Xous lets the USB-facing program, the signer, the store and the program
watching for a touch live in separate address spaces on one Baochip-1x.
See the [public firmware repository](https://github.com/rektide/dabaoski)
and the [revision key](../pinout/features0.gpt63a.md#revision-key) for the
sources behind the design notes.

## What can I do with it?

| As a user | As an engineer |
| --- | --- |
| Register a security key as a second factor, or use a discoverable credential for a passkey sign-in where the site supports it. | Follow the [WebAuthn and CTAP handoff](../../diagrams/index.html#J4) and inspect [the signed bytes](../../diagrams/index.html#D4). |
| Respond to a touch prompt. Use the key’s PIN when the computer asks for local verification. | Compare [three physical inputs](../../pinout/presence.html), their feedback options and the service that reports presence. |
| Inspect what the firmware advertises from Linux and see what survived a restart. | Distinguish the [bring-up responder from full OpenSK](../../pinout/index.html#A3). Compare the reported ES256 and ES384 board run with host tests. |
| Understand what travels on the key and how a second registered key can help with recovery. | Trace [credential storage and signing](../../pinout/wrapped.html) through an encrypted store and a separate service for cryptographic operations. |

The first landing-page cut led with a cancellation puzzle. The reader’s
feedback was to first establish **what the key does** and **what a builder
can change**. The detailed Xous diagrams are a destination for that second
question.

## Follow one operation on Xous

The [wiring map](../../xous-diagrams/index.html#wiring) is the best first
look at the architecture. Pick **04** to follow the [private return route](../../xous-diagrams/index.html#reverse).
The thread that asked for a touch and the thread that receives the event
are in the same process. They are different threads.

- **Where can work proceed?** [Start a USB receive](../../xous-diagrams/index.html#receive).
  The execution view follows one `GetAssertion` across 12 lanes. The five
  schedules share 49 numbered events; a given run follows a subset.
- **What changes the answer?** Hold the input order fixed. Compare
  [both messages before the poll](../../xous-diagrams/index.html#early)
  with [both inside receive](../../xous-diagrams/index.html#race).
  Watch which test the worker reaches first.
- **Whose memory is this?** Step from [the request to sign](../../xous-diagrams/index.html#sign)
  to [the mapping change](../../xous-diagrams/index.html#lend).
  The 69-byte message, the 2,128-byte request layout and the 4,096-byte
  page answer three different questions about size.

The [Xous guide](../../xous-diagrams/README.md) documents these source reconstructions.
The execution model follows a non-discoverable ES256 credential. The
physical reboot test below used discoverable credentials.

## Choose a question · Pinout

| Question | Read | Look closer |
| --- | --- | --- |
| What replied to Linux? | [A ping, `GetInfo` and the reboot test](../../pinout/index.html) | [Two restarts](../../pinout/index.html#J2): the host supplied IDs and verified fresh signatures on one run. A separate simulation left out the ID list. |
| Which bit of the board do I touch? | [PB12, external alternatives and feedback](../../pinout/presence.html) | [Physical contact drawing](../../dabao/presence.svg) · [a finger already on the pad](../../pinout/presence.html#B4). |
| Why did only one of three accounts appear? | [2FA, PINs, passkeys and discovery](../../pinout/sign-in.html) | [The decision tree](../../pinout/sign-in.html#E2) · [the bytes covered by a signature](../../pinout/sign-in.html#D4). |
| Who notices Cancel during registration? | [The `MakeCredential` path](../../pinout/waiting.html) | [One inbox](../../pinout/waiting.html#A4) · [which request gets the reply](../../pinout/waiting.html#E3). |
| Can a website hold a copy of a signing key? | [Open the returning credential ID](../../pinout/wrapped.html) | [Two layers of wrapping](../../pinout/wrapped.html#F1) · [the separate storage budget](../../pinout/wrapped.html#G1). |

The Dude gets the continuous article. Walter gets the embedded engineering
notes. Donny gets the short practical answer. [Compare their two sets of
portraits](../../personas/index.html#large).

## Look up a detail

- **Pictures:** [40 small plates](../../diagrams/index.html) in ten chapters.
  A pair is useful for one distinction, e.g. [presence and verification](../../diagrams/index.html#pair=D3,J3&ink=wool)
  or [a store page and a Xous loan](../../diagrams/index.html#pair=G2,G4&ink=blue).
  [G2](../../diagrams/index.html#G2) zooms into any of the 22 storage pages.
- **Evidence:** the [feature inventory](../pinout/features0.gpt63a.md#find-a-thread)
  connects alternatives to manifests, tests and named revisions.
  [Board observations](../pinout/features0.gpt63a.md#evidence-ledger),
  [protocol coverage](../pinout/features0.gpt63a.md#ctap-feature-ledger)
  and [experimental crypto](../pinout/features0.gpt63a.md#crypto-and-entropy)
  have different kinds of support.
- **Earlier writing:** the [local campaign shelf](../../drafting/README.md#local-campaign-shelf)
  gathers the five *OpenSK meets Xous* essays, ten earlier technical
  drafts, the expert drill sheet and supporting material. Topics include
  persistent storage, hardware AES and hashing, SSH, attestation, ML-DSA
  and packaging. The [pairing guide](../pinout/README.md#what-to-carry-forward)
  connects these drafts to the current stories.

## See the object and the world around it

- [Turn the board](../../use-gpu/index.html), inspect the socket and toggle
  the manufacturer’s mark. The [Dabao model notes](../../dabao/README.md)
  explain which shapes follow the board files and which are artistic estimates.
- [Key change](../../use-gpu/scenes/index.html#cycle) stages the board between
  a brass key and a silver padlock. A [room, a floor and a miniature carpet](../../use-gpu/scenes/README.md#key-change)
  give the same hardware three different scales.
- **Tailwind:** [the sign-in poster](../../tailwind/index.html) and
  [the registration sleeve](../../tailwind/side-b.html#pause).
  Try Wait, Touch and Cancel to change the event while keeping the receipt.
- [26 gallery prints](../../index.html#artwork), [eight logo families](../../logos/index.html)
  and [art direction and crop notes](../materials0.gpt63a.md#shortlist).
  Compare [Dabao v3c on wool](../../index.html#dabao-pile) with
  [the imagined key](../../index.html#studio-pile) on exactly the same carpet.

For the complete review index, use the [drafting desk](../../drafting/index.html).
It puts the rendered pages, editable browser views, source manuscripts
and discussion together.
