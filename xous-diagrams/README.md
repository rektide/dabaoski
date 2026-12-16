---
type: Guide
title: "Xous wiring and execution · Dabaoski"
description: "Compare the four, seven and eight app images and the separate PIV applet. Read and regenerate the drawings, including an earlier GetAssertion and its SignWire loan."
resource: /xous-diagrams/README.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-16" }
sources:
  - { resource: "opencode://ses_d838b62bfffe0KIuL8gpLeCahi", title: "Read the new presets and working copy, mapped the processes, grounded all five earlier schedules and checked the interactive and offline editions" }
  - { resource: /logos/README.md, title: "Masthead lettering and League Dude sizes" }
  - { resource: "https://github.com/rektide/dabaoski/blob/9b5a5c6998e08787b936229a8dc811e0512a922a/scripts/build_services.sh#L74-L159", title: "N: selected application packages, feature defaults and overrides" }
  - { resource: "https://github.com/rektide/dabaoski/blob/9b5a5c6998e08787b936229a8dc811e0512a922a/scripts/package_apps.sh#L201-L242", title: "N: independent preset ELF lists and explicit service override" }
  - { resource: "https://github.com/rektide/dabaoski/blob/9b5a5c6998e08787b936229a8dc811e0512a922a/services/baosk-ctap-svc/src/main.rs", title: "N: optional PQC lookup and split HID transport" }
  - { resource: "https://github.com/rektide/dabaoski/blob/9b5a5c6998e08787b936229a8dc811e0512a922a/services/baosk-piv-svc/src/main.rs", title: "N: PIV IPC and CCID loop selection" }
  - { resource: /xous-diagrams/source.ts, title: "Revision and file keys for the per-route source ranges, including the local D changes" }
  - { resource: /xous-diagrams/wiring.ts, title: "Wiring audit: source intervals and findings for each endpoint and route" }
  - { resource: "opencode://ses_d8433b7c8ffeujtVcuqENAYnJV", title: "Used the project identity and linked the self-contained Xous view back to the introduction" }
  - { resource: /personas/league/dude.svg, title: "Dude portrait embedded in the diagram header" }
  - resource: "opencode://ses_d84108308ffebg36I0GaEl3SbY"
    title: "Traced two different Cancel orderings, mapped the firmware and OS, drew the loans and checked both browser engines"
  - { resource: /design/pinout/features0.gpt63a.md, title: "Revision split, profile A and evidence boundaries" }
  - { resource: /pinout/waiting.md, title: "Registration, the callback and what the host cancellation fixture exercises" }
  - { resource: /pinout/wrapped.md, title: "The credential envelope and handle on the return journey" }
  - { resource: /diagrams/README.md, title: "Earlier independent comparison drawings and their embedding contract" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/xous0.gpt63a.md", title: "Previous treatment of deferred replies and generic page loans" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/presence-without-async.mdx", title: "Earlier channel and callback design, before the PB12 profile" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-ctap-svc/src/main.rs", title: "L: thread creation, mux state and worker adapters" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-presence-svc/src/main.rs", title: "L: monitor and main server routes" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-env/src/lib.rs", title: "L: presence pre-poll, receive and post-poll" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-crypto/src/api.rs", title: "L: fixed-layout SignWire request and reply" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-crypto-svc/src/lib.rs", title: "Read two Git versions: L Buffer::lend_mut and W serialized signing" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-store-svc/src/lib.rs", title: "Read two Git versions: L FindWire and W FindRequest" }
  - { resource: "https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/kernel/src/arch/riscv/mem.rs#L897-L1001", title: "RISC-V lend and return page-table changes" }
  - { resource: "https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/services/usb-bao1x/src/main.rs#L325-L478", title: "Held envelope, first PID and software-interrupt handshake" }
  - { resource: "https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/libs/bio-lib/src/captouch.rs#L245-L290", title: "The other program running during the wait: BIO sensing loop" }
  - { resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L390-L456", title: "OpenSK packet handling and the outer UP timer" }
  - { resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L1289-L1466", title: "Selection before UP; counter and assertion response afterwards" }
---

# Xous wiring and execution

Open [the interactive diagrams](index.html) by file or HTTP. The checked-in
HTML contains the SVGs, portrait, CSS, classic script, text edition and source
coordinates. Copying that one file is enough to explore the diagrams. In
the full site the Dude links back to [Dabaoski](../afterglow/index.html).

## Five wiring sheets

Select a number or a connection, or choose a reading under **Inspect**.
The same component stays in the same position across the three FIDO sheets.
On a small screen use **Note ↓** to reach the selected explanation.

| Sheet | What to follow |
| --- | --- |
| [7 · opt3](index.html#wiring) | Opening sheet. HID holds a [second deferred receive](index.html#hid). Control takes serial traffic. Indicator mirrors feedback; the presets do not select a physical indicator sink. |
| [8 · opt3-pqc](index.html#opt3-pqc) | Adds a [PQC vault](index.html#pqc). CTAP attempts a lookup, but does not pass that client into its OpenSK worker. |
| [4 · 4elf](index.html#4elf) | Build and packaging default. CTAP [calls USB directly](index.html#direct). The C3 default is a size and panic choice, independent of topology. |
| [PIV](index.html#piv) | Separate workspace member outside all three presets. Named IPC and the optional CCID loop are alternative entrances. CCID requires matching OS support and the board store requires an extended keystore. |
| [Earlier · L](index.html#legacy) | Companion to Execution and Page loan. Its [reverse route](index.html#reverse) and [direct USB reader](index.html#reader) keep their original addresses. |

For the new [touch callback](index.html#touch-return), compare the
[tuning bridge](index.html#tuning) and the [Indicator mirror](index.html#indicator).
They serve different recipients. A [sheet-qualified link](index.html#hid~opt3-pqc)
keeps the eight-app context when a route exists in multiple builds.

## One assertion on the earlier system

1. The [earlier map](index.html#legacy) shows four application address spaces
   and the six base services in `xtask dabao`. CTAP main, rather than the
   requesting OpenSK worker, receives the pushed presence scalar.
2. [Execution](index.html#receive) follows the last inbound report through the
   reply. The introduction names the task and the selected schedule’s outcome
   even when opening a row directly. Choose a row, **Jump**, or use **[** and **]** outside form controls.
   Rows keep their IDs when **Schedule** changes. The inspector counts only
   the steps on the selected path. Hatching shows selected waits, including
   the loan held open by USB. Vertical distance is not elapsed time.
3. From [the signing send](index.html#sign), open [the page loan](index.html#lend).
   Read the PTE history first. The lower enlargement separates `valid`,
   payload length and mapped extent. Request offsets are proportional;
   the variable-length reply is schematic. A and B are symbolic virtual
   addresses, F the common frame.

The sharpest comparison is [both before poll](index.html#early) against
[both inside receive](index.html#race). Preserve the order of the two inputs
and move the worker’s first poll across them. At entry, a confirmed latch
short-circuits USB. Inside `recv_usb`, a packet is popped before testing the
latch, and OpenSK inspects a received Cancel before returning the UP result.
Neither deduction establishes a universal tie-breaker for physical arrivals.

Use **Permalink** to address the current selection, including a schedule
suffix such as `#closed~expire`. With scripting off, the drawing shows the
touch path and fragments lead into the [annotated text](index.html#notes),
including every alternative. Printing uses this edition. On a phone the
timeline reflows; pan the maps or use **Fit all** and **Enlarge**.

## Wiring audit · 2026-12-16

The [local firmware checkout](file:///home/rektide/src/le-baoski/) was active.
The drawing uses **D**, the recorded working snapshot
`90dab07c0041951b69922dfbdf634b82d12f7579`, with public citations to
[**N** · `9b5a5c69`](https://github.com/rektide/dabaoski/tree/9b5a5c6998e08787b936229a8dc811e0512a922a)
for matching lines. N includes the
[service split](https://github.com/rektide/dabaoski/commit/13e5edb9ea4df823e034c056191fb20c8776394c)
and [PIV](https://github.com/rektide/dabaoski/commit/fa05a1c4990641e6625acb0ee7c94793b53b6c94).
For the N and L commits, all local tracked blob paths and IDs matched the
public GitHub trees at review. D and W are local Git objects; their source
references give relative paths and line ranges instead of guessed URLs.

The [build](https://github.com/rektide/dabaoski/blob/9b5a5c6998e08787b936229a8dc811e0512a922a/scripts/build_services.sh#L74-L159)
and [packaging](https://github.com/rektide/dabaoski/blob/9b5a5c6998e08787b936229a8dc811e0512a922a/scripts/package_apps.sh#L201-L242)
scripts determine the presets. These are source selections, not evidence
that every combination built, fit or ran. Neither the workspace membership
nor the README’s three-ELF example defines the default.

N’s root manifest points at [**G** · Google OpenSK](https://github.com/google/OpenSK/tree/7d8894978439727363d0aa0399b06e8b26f4dfaa)
but N’s services lock still names O. D’s lock names G. N’s `FindWire` and
`SignWire` differ from D’s `rkyv` requests and responses. The byte plate
is **only** a reading of L. [Text & sources](index.html#notes) gives the
complete revision key and the [wiring annotations](index.html#text-wiring)
cite the source of each claim.

**Moving checkout.** After the D reading, local snapshot
`4ff037e55d8e472ea2871f1cee6ac750176bc854` added `SetCaptouchConfig` to
`crates/dabao-platform-ipc/src/ctl.rs:102–172` and preference records in
`crates/baosk-signal/src/prefs.rs:39–46`. Its service loops were still D’s.
In subsequent on-disk edits the corresponding bridge appeared in
`services/baosk-presence-svc/src/delegated.rs:291–332` (Git blob
`748716d8f851efe5866bbf0d38112946fabc3948`) and preference handling in
`services/dabao-ctl-svc/src/main.rs:497–613` (blob
`a8537d149ab0df34e1093a715f4b86f0c19edcdc`). A future refresh should check
the selected keystore feature and the live bridge together. These later
edits do not change the three preset service lists and are outside D.

## Execution and page loan · scope and evidence

The model chooses a non-discoverable ES256 allow-list match, bare PB12,
UP requested, no UV or extensions, no resident entries and an existing
master record. An illustrative quiet slice lets a keepalive go out. The
success path includes one conditional entropy refill. Repeated traffic,
clock reads, logging, scheduler details and nonparticipating threads are
compressed. The source key and specific line ranges are in each inspection.

- **L** — [earlier firmware](https://github.com/rektide/dabaoski/tree/f9d848c75e1d5e3619d84c6b24405c5564614b22).
  Profile A source, including the fixed Store and Crypto codecs. L's
  services manifest lacks two inherited workspace dependencies.
- **W** — local working snapshot `33c4cb68df09bb39d78469f6341f8161e03b26db`.
  It supplies those entries and introduces serialized Store/Crypto payloads.
  Do not carry the `SignWire` offsets or its scrub extent into W.
- **X** — [Xous](https://github.com/betrusted-io/xous-core/tree/ce9a96e16c18aaff69a3a17635c177c3e4026df6).
  Even at L the OS USB client has its own buffer convention.
- **O** — [OpenSK es384 lineage](https://github.com/djmdjm/OpenSK/tree/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src).

The [Pinout source inventory](../design/pinout/features0.gpt63a.md) gives
the wider build and hardware context. [Waiting](../pinout/waiting.md)
follows registration, the operation exercised in the host Cancel fixture;
[Wrapped](../pinout/wrapped.md) explains the ID chosen here. The reported
X6PKYD reboot run used discoverable credentials. This desk is a code
reading, with no firmware build, hardware timing capture or account run.

## Regenerate and check

From the repository root with Node supporting native TypeScript stripping:

```sh
node xous-diagrams/make.ts
node xous-diagrams/make.ts --check
node xous-diagrams/audit.ts
rkt check --okf xous-diagrams/README.md
```

- [Wiring](wiring.ts) owns the preset, endpoint and source inventory.
  [Board](board.ts) draws the new sheets. [Model](model.ts) owns the earlier
  map and loan readings. [Flow](flow.ts) owns
  the execution edges, alternatives and waits. [Drawing](draw.ts) holds the
  map and page geometry. [Assembly](make.ts) lays out the timeline, wait
  bands and text. [Desk](desk.js) and [style](style.css) enhance native links.
- [Source keys](source.ts) expand to Git paths. The optional [audit](audit.ts)
  needs this operator’s local firmware and Cargo checkouts. It reads pinned
  Git objects, checks citation ranges, compares shared N and D passages, and
  compares each FIDO drawing’s process labels with both script lists.
  Add `--list` for endpoints. It cannot establish semantic accuracy or
  public availability of those objects.
- Browser checks here covered Chromium and Firefox, local HTTP and offline
  files, all five paths, fragment reload and history, keyboard stepping,
  cross-view links, the no-script reading and fit/enlarge at widths 320, 390,
  768, 1024, 1280 and 1920 CSS pixels. Inspect the arrowheads, hatching,
  sticky lane labels and selected branch on any redraw. In particular, keep
  the shared SVG definitions in the render tree.
