---
type: Design
title: "Pinout · an editorial brief for Dabaoski"
description: "How the five campaign stories, the earlier technical drafts and the three readers meet in a hardware-first edition."
resource: /design/pinout/README.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:openai/gpt-6.2-sol#high", at: "2026-12-16" }
sources:
  - resource: "opencode://ses_d83a326afffe6tOdHjqy5mQpRj"
    title: "Verified the public Dabaoski repository and the revision used by the historical inventory"
  - resource: "opencode://ses_d842897e6ffeWI65qNXu4gvfum"
    title: "Connected the critique of short plates to the completed Xous execution study"
  - resource: /xous-diagrams/README.md
    title: "Xous wiring, reverse callback, execution schedules and evidence limits"
  - resource: "opencode://ses_d8433b7c8ffeujtVcuqENAYnJV"
    title: "Dabaoski naming, the home page and article relationship, reader roles and the human critique of the first diagram book"
  - resource: /tailwind/README.md
    title: "The prior edition’s print treatments, board links and illustrated registration"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/index.md"
    title: "Five independent articles and the illustrated Xous draft"
  - resource: "file:///home/rektide/src/le-baoski/blog/wave0/reader-key.md"
    title: "Continuous reading, optional detail and evidence near the claim"
  - resource: "file:///home/rektide/r/le-baoski/campaign/README.md"
    title: "Earlier ten-post technical series, figures and teaching notes"
  - resource: /dabao/README.md
    title: "Dabao v3c drawing, presentation model and upstream geometry"
  - resource: /personas/README.md
    title: "Reader silhouettes and optical sizing for each medium"
  - resource: /design/pinout/features0.gpt63a.md
    title: "Implementation alternatives, board history, host experiments and evidence boundaries"
  - resource: /pinout/README.md
    title: "The composed edition, eleven selected diagrams and browser checks"
---

# Pinout

For somebody with a Dabao on the desk, the striking thing about this
security key is that **neither of the two buttons is the touch target**.
For somebody with a Linux laptop, it might be that **a successful USB
ping can come from a build with no OpenSK worker**. Give them something
that specific on the first screen.

[Tailwind](../../tailwind/README.md) tried a poster and a record sleeve.
Pinout borrows the ink, type, illustrations and feel of a printed object.
Its unit of composition is a technical article. Open on the article itself.
An image can introduce a change of subject; a large image at the top
costs the reader their first piece of evidence. The [home page](../../afterglow/index.html)
introduces **Dabaoski**. The signature sets “The Little” above the name
in small type. Use just Dabaoski in prose. The [five articles](../../pinout/README.md)
are the main reading material. Pinout and Afterglow are design names.

**The carpet is the recurring motif.** Let [Dabao v3c on wool](../../rug/dabao-pile.webp)
set the colors and composition of a whole page. Bring the textile back
elsewhere in a different role: the flowers wired to the central chip in
[Royal bus](../../rug/loom-royal-bus.svg), for example, or the
[woven road](../../rug/dusk-switchback.webp) at the turn in a story.
For an instruction about a specific pad, move from the wool to the
accurately oriented board drawing.

## The key in the margin

The [campaign key](file:///home/rektide/src/le-baoski/blog/wave0/reader-key.md)
marked four kinds of questions. The new sidebar introduces three *readers*.
Let the reader move between them in a single article.

| Reader | What to give them | Example of a useful destination |
| --- | --- | --- |
| The Dude | The main text. Assumes a Linux user comfortable with 2FA and interested in chips. | What does my machine see, and what can I conclude from it? |
| Walter Sobchak | An embedded/security engineer's close look at Baochip-1x and Xous. | Which process has the raw signing key? Which process decides whether to sign? |
| Donny | One or two plain sentences with the practical consequence. | If I unplug it, am I signed out? |

Pair each face with a name and purpose. Have the key take the reader to a
real passage on this page. Keep Donny's answer visible, and let Walter
go deep without making readers expand every technical section. A reader
arriving on page three should understand the marks. On a phone, keep the
opening answer ahead of a long explanation of how to read.

Compare the [League and Raster portraits](../../personas/index.html#large)
and [size runs](../../personas/index.html#sizes). League keeps the shape of
Walter's vest and the chip in his outstretched hand at sidebar size. Raster
reads like the scoreboard at the alley. For another setting, choose the
[cut that matches the display size](../../personas/README.md).

## What to carry forward

The [technical inventory](features0.gpt63a.md#find-a-thread) is the source
map for these pages. Start with its [board results](features0.gpt63a.md#evidence-ledger):
the reported reboot test verified fresh signatures with the saved credential
IDs. The test that finds a credential *without* being given its ID uses
simulated storage. Putting those two observations side by side tells a
better story than claiming that one experiment proved both.

Use the unbound drafts as starting points for *new* copy. The earlier
[technical series](file:///home/rektide/r/le-baoski/campaign/README.md)
has unusually good questions about implementation choices. The later
[opening series](file:///home/rektide/src/le-baoski/blog/wave0/index.md)
shows how to teach through a single observation. These pairings are
editorial leads, not a release sequence:

| Start here | Put it beside | Keep this distinction |
| --- | --- | --- |
| [OpenSK meets Xous](file:///home/rektide/src/le-baoski/blog/wave0/lead0.gpt63a.mdx) | [Build recipes and hardware tests](file:///home/rektide/r/le-baoski/campaign/upstream-signed-recipes-and-hil.mdx) | The library, four application processes and the smaller transport responder. What ran where? |
| [The early reply](file:///home/rektide/src/le-baoski/blog/wave0/xous0.gpt63a.mdx) | [Presence without async](file:///home/rektide/r/le-baoski/campaign/presence-without-async.mdx) and the [contact plate](../../dabao/README.md#presence-contacts) | Starting a check, sensing a touch, delivering the event and showing feedback are four jobs. The older article predates the bare-board selection. |
| [The three accounts](file:///home/rektide/src/le-baoski/blog/wave0/ctap0.gpt63a.mdx) | [SSH and CTAP extensions](file:///home/rektide/r/le-baoski/campaign/ctap22-and-sk-keys.mdx) | The protocol, what a particular authenticator advertises, and what a Linux application can actually request. |
| [The returning ID](file:///home/rektide/src/le-baoski/blog/wave0/system0.gpt63a.mdx) | [RRAM](file:///home/rektide/r/le-baoski/campaign/rram-encrypted-kv-store.mdx) and [the parser](file:///home/rektide/r/le-baoski/campaign/zero-crypto-in-the-usb-parser.mdx) | Which bytes travel, which persist, which service can read them. A 241-byte example is not a fixed WebAuthn ID size. |
| [Can I unplug it?](file:///home/rektide/src/le-baoski/blog/wave0/using-a-key0.gpt63a.mdx) | [The campaign's skeptical questions](file:///home/rektide/r/le-baoski/campaign/expert-drill-sheet.md) | Pulling a key, signing out of an account and recovering from a lost key have different consequences. |

At the point of a claim, distinguish a drawn example, a host test, a
compiled image and an observation on hardware. Give the reader something
they can check: a command and its interpretation, an upstream source
permalink, a named test, a file and symbol in the project checkout.
The [Dabaoski firmware repository](https://github.com/rektide/dabaoski) is
public. Use the [revision key](features0.gpt63a.md#revision-key) for claims
based on earlier versions; check the specific commit and file before linking
to them. Keep local-only evidence identified by its checkout and revision.

## Deciding on the next edition

**Reader feedback, December 15:** the short plates work as reminders of
individual facts, but the collection does too little to explain a running
system. Look at [the services](../../diagrams/index.html#A1) and
[the callback](../../diagrams/index.html#B2). To follow one request the
reader still has to work out which thread owns that inbox, whether it can
run, what the sender is waiting for and where control goes next.
The [Xous wiring map](../../xous-diagrams/index.html#wiring) starts with those
questions. The [reverse callback](../../xous-diagrams/index.html#reverse) shows
which thread receives the presence message. Compare
[both inputs before the poll](../../xous-diagrams/index.html#early) with
[both inside receive](../../xous-diagrams/index.html#race): the input order
holds fixed while the first poll moves. This follows `GetAssertion` in
[the revisions documented in the Xous guide](../../xous-diagrams/README.md); the
registration test in Pinout establishes a different result.

Use the [five printed articles](../../pinout/README.md) as the first comparison.
The [drafting desk](../../drafting/index.html#editions) puts their manuscripts
beside the finished pages. Try [the inbox in context](../../pinout/waiting.html#A4)
and [the two service views](../../diagrams/index.html#pair=A1,A2&ink=wool)
to decide whether the reader needs a thread, process or message diagram.

Try three readings, starting on a phone as well as a desktop. Can the
Dude explain what a successful ping established before scrolling through
a poster? Can Walter trace a touch from a particular contact to the
waiting worker? Can Donny get an answer and leave? Keep the Markdown
independent enough that a later named composition can answer those same
questions differently, with the previous one still available to compare.
