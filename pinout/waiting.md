---
type: Article
title: "Who’s listening while the key waits?"
description: "Follow a registration into four Xous processes and see why a touch can wake the worker with a timeout, and Cancel gets no reply of its own."
resource: /pinout/waiting.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:google/antigravity", at: "2026-12-16" }
sources:
  - { resource: "agy://2b2b689b-2eb8-4464-b0c1-20b4eed48c3d", title: "Updated Xous process sizing with the C3 build-std breakthrough (84 KiB to 16 KiB floor) and 7/8-service Option 3 + PQC decomposition" }
  - { resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9", title: "Parent session commissioning the Dabaoski website copy and technical accuracy pass" }
  - { resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q", title: "Updated the Xous article’s project name to Dabaoski" }
  - { resource: "opencode://ses_d83a81695ffeXDqQlTD50rfIJ6", title: "Updated Da Baoski naming and described the linked execution diagrams by operation" }
  - { resource: "opencode://ses_d842897e6ffeWI65qNXu4gvfum", title: "Linked the registration fixture to the Xous diagrams and distinguished the evidence for each operation" }
  - { resource: /xous-diagrams/README.md, title: "Reconstructed GetAssertion schedules with the first worker poll before or inside receive" }
  - { resource: "opencode://ses_d842ba293ffeIV8KhXpw81jMFT", title: "Set the three return paths, worker inbox and cancellation exchange beside their explanations" }
  - { resource: /diagrams/A2.svg, title: "What the peer processes give CTAP" }
  - { resource: /diagrams/A4.svg, title: "Two producers and one OpenSK worker" }
  - { resource: /diagrams/E3.svg, title: "Cancellation of the original registration" }
  - { resource: "opencode://ses_d84265ef5ffeqUWxcTeBVlOR1Y", title: "Traced registration, callback and cancellation through the worker, hardware monitor and host test" }
  - { resource: /design/pinout/features0.gpt63a.md, title: "Service topology and timing evidence" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/xous0.gpt63a.mdx", title: "Reply semantics and the deferred timer comparison" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/xous0.gpt63a.md", title: "Kernel and service references for the illustrated exchange" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/lead0.gpt63a.md", title: "Recorded passing cancellation test and its limits" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/presence-without-async.mdx", title: "Earlier monitor, listener and blocking reader design" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/attestation-and-vendor-commands.mdx", title: "Distinguishing registration attestation from private commands" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-env/tests/vendor_commands.rs", title: "Self-attestation and provisioned batch signature tests" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-ctap-svc/src/main.rs", title: "run_opensk_service, MuxConsumer and EventPresenceProvider at f9d848c7" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-presence/src/api.rs", title: "Scalar vocabulary and SID encoding" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-presence-svc/src/main.rs", title: "Monitor, start acknowledgment and listener notification" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-env/src/lib.rs", title: "Adapter wait and same-channel cancellation test" }
  - { resource: "file:///home/rektide/src/le-baoski/docs/BUILD_AND_FLASH.md", title: "Three idle receive timing samples on Dabao, section 7.6" }
  - { resource: "file:///home/rektide/src/le-baoski/docs/XOUS_PACKAGING_ANALYSIS.md", title: "Four-service RV32 image accounting, section 1.2" }
  - { resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L390-L456", title: "OpenSK packet handling during the presence wait" }
---

# Who’s listening while the key waits?

You’re halfway through adding a security key. The computer asks you to touch it. You reach past the Dabao and click **Cancel** instead. How does a program blocked waiting for your finger hear about your mouse?

> **Donny.** The key can still hear the computer while it waits. If the client cancels the pending registration, you don’t have to touch the board to finish cancelling.

OpenSK gives away the answer in its [Rust interface for user presence](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/api/user_presence.rs#L29-L46). Along with a time limit, the function that waits for a touch takes a **64-byte USB packet buffer**.

## Four programs on one chip

Here’s the path through Dabaoski’s full firmware, as laid out in the source. Xous gives the four application processes separate memory maps on the Baochip-1x. To get work done across those lines they send messages. The USB driver itself belongs to the operating system.

| Process | Its part in adding a discoverable credential |
| --- | --- |
| `baosk-ctap-svc` | Runs OpenSK, interprets `MakeCredential` and decides which checks apply. |
| `baosk-presence-svc` | Watches the selected input and reports an action. |
| `baosk-crypto-svc` | Generates the signing key, returns a handle and public key, and signs on request. |
| `baosk-store-svc` | Persists the credential record in encrypted storage. |

OpenSK has run on Xous before. The [Vault app records the January 2023 merge](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/apps/vault/src/main.rs#L43-L46). On Dabao, Dabaoski takes a pinned Rust library and supplies its [environment](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/env/mod.rs#L62-L97). Look just above `Ctap::new(env)` in `services/baosk-ctap-svc/src/main.rs`. Where a desktop test can put a simulated clock and a queue of packets, this program puts Xous’s timer and a live USB connection.

![Three exchanges with CTAP, not a timeline. Store returns a value and Crypto returns a signature. The event from Presence travels separately from the reply that starts the check.](../diagrams/A2.svg)

## The first reply beats your finger

At startup, CTAP looks up `_baosk user presence_` through the Xous name service. It also creates a server of its own, a local destination where it can receive messages. Then it gives Presence that return address. The 128-bit server ID fits exactly in the four argument words of a scalar message on this 32-bit machine.

The named service allows one connection. [The name server counts places](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/services/xous-names/src/main.rs#L172-L197); it doesn’t establish who took the place. Which programs boot together still matters.

Now pause the registration just as OpenSK calls `check_init`. This is the successful exchange while your hand is still in the air:

```text
CTAP → Presence    BeginCheck    0  0  0  0
CTAP ← Presence    reply         0
```

`BeginCheck` itself is operation zero, so the request payload is five zeroes. The part that tells Xous **where** to send them is the connection. The sending thread blocks until Presence answers. Presence opens the check, asks its monitor thread to arm the input and returns zero. The client discards that receipt. It says nothing about a finger, or even whether the monitor has finished arming.

If you touch [the right contact](presence.md), the monitor filters the readings and reports to its own server. Presence then sends a **new message** to the address CTAP supplied at startup:

```text
CTAP ← Presence    PREV          1  0  0  0
```

In `crates/baosk-presence/src/api.rs`, `PREV` is `0x50524556` and the first argument means confirmed. This send is nonblocking. If the listener’s queue is full, `notify_listener` logs the drop. The sensor can see an action without the worker ever learning about it.

The monitor itself uses the opposite arrangement. Between samples it asks [the Xous timer service](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/services/xous-ticktimer/src/main.rs#L141-L184) to sleep for 20 ms. The timer keeps the return address and replies **when the wait is over**. Same blocking call, different promise.

## Two ways to wake one worker

Inside the CTAP process a reader thread blocks on USB. A listener waits for those `PREV` messages. Both feed one inbox, which a third thread running OpenSK consumes. The physical sensor still gets sampled. When `EventPresenceProvider` polls, though, it reads local state instead of sending a fresh question across the process boundary every 20 ms.

![Inside CTAP, two threads can wake the worker. The queue holds messages from both. The order shown is illustrative.](../diagrams/A4.svg)

There’s a hardware story behind the extra reader. On Dabao X6PKYD, three idle USB receives with a requested 250 ms timeout returned in **0–1 ms** (`docs/BUILD_AND_FLASH.md` §7.6). The full service uses the blocking `u2f_wait_incoming()` instead and puts the timed wait on the local inbox.

> **Walter.** A perfectly good touch can wake `MuxConsumer::recv_usb` with `RecvOutcome::Timeout`. It has a presence result and no USB report to return. Look at `BaoskEnv::wait_with_timeout` in `crates/baosk-env/src/lib.rs`: it checks presence again after the receive. The pair it can hand OpenSK is **presence succeeded, no packet**. The human’s deadline hasn’t expired.

### If nobody acts

[OpenSK’s wait loop](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L390-L456) asks for 100 ms at a time, with a 30-second overall timer. While presence is pending it can send `UPNEEDED` keepalives. A request on another channel gets a busy response. The optional `signal-hid-keepalive` observer logs traffic; the ordinary worker already sends the keepalives.

### If you click Cancel

When the client sends `CTAPHID_CANCEL` on the waiting channel, the worker can receive it in that 64-byte buffer. The cancel command gets **no reply of its own**. Instead the outstanding `MakeCredential` ends with `CTAP2_ERR_KEEPALIVE_CANCEL`, or `0x2D`. OpenSK calls `check_complete` to end the presence check.

![Follow the bracket back to the request that owns the error. The host test simulates both commands on one channel.](../diagrams/E3.svg)

There’s a focused test for this in the Dabaoski host workspace:

```sh
cargo test --locked -p baosk-env --lib \
  user_presence_can_be_canceled_via_ctaphid_cancel
```

The test queues registration and cancellation on the same channel and supplies a person who will never confirm. It checks that the wait began and ended, then finds `0x2D` at offset seven in the first reply. It exercises OpenSK and the adapter with simulated USB. It doesn’t settle which event wins if a real touch and a cancel arrive together.

For the sign-in case, compare [both inputs before the worker’s first poll](../xous-diagrams/index.html#early) and [both inside receive](../xous-diagrams/index.html#race). The diagrams reconstruct `GetAssertion` from source. Touch and Cancel keep their order, but moving the first poll changes whether OpenSK gets a USB packet to inspect before it accepts the touch. The test here exercises `MakeCredential` with no touch.

### If the touch gets through

On the ordinary successful registration path, the worker can now ask the vault to make a key and the store to save a record. For the default self-attestation, the new credential key signs the registration data. The optional batch path uses separately provisioned signing material and a certificate. Neither tells the site whose finger landed on the pad.

You can see the difference in `crates/baosk-env/tests/vendor_commands.rs`. The host test for self-attestation checks that the certificate array `x5c` is absent. The batch test checks the returned certificate bytes and verifies the signature with the test public key. Whether a site trusts that certificate is another question.

## What four—and now eight—processes cost

The application processes have to fit together in [Dabao’s detached application partition](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/libs/bao1x-api/src/offsets/dabao.rs#L20-L27) (`893,696` bytes / `872.75 KiB`). Early on, prebuilt Tier-3 Xous `libstd` charged every `std` service an `84–119 KiB` floor: in the original `docs/XOUS_PACKAGING_ANALYSIS.md` §1.2 study, the four processes rounded to **746,000 of 893,696 bytes**, leaving only ~144 KiB free.

Rebuilding upstream Xous `libstd` with `-Z build-std=std,panic_abort -Z panic-immediate-abort` (**C3**) eliminated **100% of unwind symbols** and collapsed the minimal `std` service floor from **`84 KiB` down to `16 KiB`**. That reclaimed **`380 KiB`** on the four-service image (**`352–365 KiB`** total, flashing in `2.3 s`)—and unlocked the **Option 3** decomposition on stock upstream-signed `xous.uf2`:

- **[7-service Option 3](../xous-diagrams/index.html#wiring)** (`432.5 KiB`, `+440 KiB` free): extracts `baosk-hid-svc` (`27.4 KiB`, zero `rkyv`), reusable `dabao-ctl-svc` (`26.5 KiB`), and reusable `dabao-indicator-svc` (`19.1 KiB`), leaving `baosk-ctap-svc` and `baosk-presence-svc` with **0** `usb-bao1x` symbols.
- **[8-service Option 3 + PQC](../xous-diagrams/index.html#opt3-pqc)** (`505–565 KiB`, `+307–368 KiB` free, `6.6 s` flash): adds a quarantined **`baosk-pqc-svc`** (`71.3 KiB`, dedicated `256 KiB` stack, `"baosk-pqc-v1"` keystore domain) for experimental ML-DSA-44 and ML-DSA-65 without touching the classical vault.

And all of that is space for programs. The [credentials have a different budget](wrapped.md).
