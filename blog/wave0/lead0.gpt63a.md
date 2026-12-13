---
type: ResearchNote
title: "OpenSK meets Xous — launch draft evidence"
description: "Source and host-run record for the four-service Dabao introduction and its cancellation example."
resource: /blog/wave0/lead0.gpt63a.md
status: draft
generated:
  at: 2026-12-13
  by: model:openai/gpt-6.3-astra
sources:
  - resource: "opencode://ses_d92b51ed4ffeU3YiaCToXs89V4"
    title: "Independent source research, host reproduction and Day 1 launch draft; human steering on OpenSK meets Xous and Vault precedent"
  - resource: /Cargo.toml
    title: "Host workspace and djmdjm/OpenSK revision"
  - resource: /services/Cargo.toml
    title: "Dabao service workspace and pinned xous-core revision"
  - resource: /services/baosk-ctap-svc/Cargo.toml
    title: "Default bring-up worker and feature switches"
  - resource: /services/baosk-ctap-svc/src/main.rs
    title: "Worker selection, inbox, USB thread and presence callback"
  - resource: /services/baosk-crypto-svc/src/lib.rs
    title: "RemoteCrypto sign_via_ipc request and response"
  - resource: /crates/baosk-env/src/lib.rs
    title: "UserPresence adapter, cancellation test and separate CTAP 2.2 helpers"
  - resource: /crates/baosk-presence/src/api.rs
    title: "PresenceEvent scalar carries outcome"
  - resource: /crates/baosk-env/tests/rram_persistence.rs
    title: "Separate host persistence experiment considered for the lead"
  - resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/env/mod.rs"
    title: "OpenSK Env trait"
  - resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/api/user_presence.rs"
    title: "Packet buffer and wait contract"
  - resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs"
    title: "Endpoint and channel matching, cancellation and check completion"
  - resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/status_code.rs"
    title: "UserPresenceError::Canceled and CTAP2_ERR_KEEPALIVE_CANCEL = 0x2D"
  - resource: "https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/apps/vault/src/main.rs"
    title: "Existing Vault merge and main HID processing"
  - resource: "https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/services/usb-bao1x/src/lib.rs"
    title: "Xous RawFidoReport receive and transmit IPC"
  - resource: "https://fidoalliance.org/specs/fido-v2.1-ps-20210615/fido-client-to-authenticator-protocol-v2.1-ps-20210615.html#usb-hid-cancel"
    title: "CTAP 2.1 §11.2.9.1.5: cancellation response belongs to the outstanding transaction"
---

# OpenSK meets Xous — launch evidence

[Public draft](lead0.gpt63a.mdx). The headline is the pairing. A signature request
shows the process split immediately; canceling registration shows why a presence
interface takes USB packets. This gives builders a runnable example and readers
one question about message delivery, leaving the Xous primer and full design for
later. “Checking claims” is an optional terminal walkthrough. “Building a key”
brings everyone back to the limits of the host test. Explicit `publication: null`
keeps this standalone draft from inheriting a global publication.

## Source trail

Local starting parent `997e88f873b5a0bf1c07b59f1f0c86ee6bb29aca`; service work
was concurrent. Line references describe the inspected working files, including
in-progress crypto client edits, not a claim that every line is in that parent.
Upstream sources were read in the Cargo checkouts pinned above.

- [CTAP service](../../services/baosk-ctap-svc/src/main.rs), lines 198–239,
  337–484 and 513–644: four le-baoski service roles, distinct from the total
  process count on Xous. Full worker combines an OS USB reader and a scalar
  presence listener in a Rust channel. [Crypto client](../../services/baosk-crypto-svc/src/lib.rs),
  lines 286–312, 361–366 and 395–400: ECDSA requests carry handle and message;
  the reply supplies the signature. This is code evidence, not an isolation audit.
- [Host adapter and test](../../crates/baosk-env/src/lib.rs), lines 330–379,
  479–491 and 1277–1340: `AlwaysPendingPresence`, a manual clock and mock
  transport; `MakeCredential` and same-channel `CANCEL` prequeued. Asserts both
  lifecycle flags, reply channel, CBOR command and `resp_pkt[7]`. The spec
  requires silence on `CANCEL` itself; the test checks the first reply, not
  absence of all subsequent packets. OpenSK `ctap/mod.rs` lines 390–455 and
  `status_code.rs` lines 54 and 96 establish the handling and numeric status.
- [Worker features](../../services/baosk-ctap-svc/Cargo.toml), lines 37–51
  and 68–74, and [bring-up responder](../../crates/baosk-usb/src/bringup.rs):
  default INIT and short PING. Full service lines 582–592 log optional 2.2
  capabilities; the adapter exposes helpers separately. No USB 2.2 claim.
- [Presence event](../../crates/baosk-presence/src/api.rs), lines 56–79:
  outcome only. The worker drains events and tracks an active check. A delayed
  callback crossing two checks is a proposed experiment, not a reported failure.
  No assumption about a fitted button, touch surface or LED.

## Reproduction and handoff

Both commands passed here, one matching test each, without board hardware:

```sh
cargo test --locked -p baosk-env --lib user_presence_can_be_canceled_via_ctaphid_cancel
cargo test --locked -p baosk-env --test rram_persistence
```

The first printed the exact `ok` line in the draft (11 tests filtered out).
The second checked discoverable ES384 credential recovery from simulated slots
and a wrong-key control. It checks signature shape, not cryptographic validity;
it was left out to keep the story on OpenSK and Xous.

**Publication question:** Which public checkout URL should wrap “le-baoski
checkout”? Anonymous GitHub repository lookups for `rektide/baosk` (local
origin name) and `rektide/le-baoski` both returned 404. The draft uses a
checkout-relative command and verified upstream links rather than guessing.
Leafbud source is an unbound draft; key preparation and delivery belong to the
publication handoff.
