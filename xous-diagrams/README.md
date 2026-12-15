---
type: Guide
title: "One assertion on Xous · Da Baoski"
description: "Read and regenerate the Dabao process map, five GetAssertion schedules and the RV32 SignWire page-table and byte drawing."
resource: /xous-diagrams/README.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-16" }
sources:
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

# One assertion on Xous

Open [the interactive diagrams](index.html) by file or HTTP. The checked-in
HTML contains the SVGs, portrait, CSS, classic script, text edition and source
coordinates. Copying that one file is enough to explore the diagrams. In
the full site the Dude links back to [Da Baoski](../afterglow/index.html).

## Three ways into one operation

1. [Wiring](index.html#wiring) shows four application address spaces and the
   six base services in `xtask dabao`. Select a number or a connection.
   [Reverse route](index.html#reverse) shows why CTAP main, rather than the
   requesting OpenSK worker, receives the pushed presence scalar.
2. [Execution](index.html#receive) follows the last inbound report through the
   reply. Choose a row, **Jump**, or use **[** and **]** outside form controls.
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

## Scope and evidence

The model chooses a non-discoverable ES256 allow-list match, bare PB12,
UP requested, no UV or extensions, no resident entries and an existing
master record. An illustrative quiet slice lets a keepalive go out. The
success path includes one conditional entropy refill. Repeated traffic,
clock reads, logging, scheduler details and nonparticipating threads are
compressed. The source key and specific line ranges are in each inspection.

- **L** — `~/src/le-baoski` at `f9d848c75e1d5e3619d84c6b24405c5564614b22`.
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

- [Model](model.ts) owns the map and loan readings. [Flow](flow.ts) owns
  the execution edges, alternatives and waits. [Drawing](draw.ts) holds the
  map and page geometry. [Assembly](make.ts) lays out the timeline, wait
  bands and text. [Desk](desk.js) and [style](style.css) enhance native links.
- [Source keys](source.ts) expand to Git paths. The optional [audit](audit.ts)
  needs this operator’s local firmware and Cargo checkouts. It reads pinned
  Git objects, including W, and checks that the 281 distinct ranges fit 63
  blobs. Add `--list` for endpoints. It cannot establish semantic accuracy or
  public availability of those objects.
- Browser checks here covered Chromium and Firefox, local HTTP and offline
  files, all five paths, fragment reload and history, keyboard stepping,
  cross-view links, the no-script reading and fit/enlarge at widths 320, 390,
  768, 1024, 1280 and 1920 CSS pixels. Inspect the arrowheads, hatching,
  sticky lane labels and selected branch on any redraw. In particular, keep
  the shared SVG definitions in the render tree.
