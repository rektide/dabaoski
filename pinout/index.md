---
type: Article
title: "What survived the reboot?"
description: "A Linux query that tells a USB echo from OpenSK, and two signatures a Dabao made after restarting."
resource: /pinout/index.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:google/antigravity", at: "2026-12-16" }
sources:
  - { resource: "agy://2b2b689b-2eb8-4464-b0c1-20b4eed48c3d", title: "Corrected OpenSSH ES384 (ecdsa384-sk) support, added upstream google/OpenSK merge and live Dabao X6PKYD C3/OpenSSH verification metrics" }
  - { resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9", title: "Parent session commissioning the Dabaoski website copy and technical accuracy pass" }
  - { resource: "opencode://ses_d83796ff0ffeTdaV8zvNhMHikj", title: "Linked the bring-up and OpenSK paths, verifier and reboot test to public firmware source" }
  - { resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q", title: "Updated project wording for Dabaoski; kept the verifier’s test domain and source references" }
  - { resource: "opencode://ses_d83a81695ffeXDqQlTD50rfIJ6", title: "Updated the project name for the shared Da Baoski site; retained the verifier’s test domain" }
  - { resource: "opencode://ses_d842ba293ffeIV8KhXpw81jMFT", title: "Composed the Linux article with a build fork and a side-by-side reading of the restart experiments" }
  - { resource: /diagrams/A3.svg, title: "Two builds can ping" }
  - { resource: /diagrams/J2.svg, title: "Board and host restarts" }
  - { resource: "opencode://ses_d84265ef5ffeqUWxcTeBVlOR1Y", title: "Compared the board record, verifier, HID responder and host persistence test; wrote the Linux article" }
  - { resource: /design/pinout/README.md, title: "Pinout editorial brief" }
  - { resource: /design/pinout/features0.gpt63a.md, title: "Revision key, evidence ledger and build identities" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/lead0.gpt63a.mdx", title: "OpenSK meets Xous and the two workers" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/lead0.gpt63a.md", title: "Host test receipts and scope" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/upstream-signed-recipes-and-hil.mdx", title: "Earlier hardware and build narrative" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/ctap22-and-sk-keys.mdx", title: "Comparing the SSH key types with the authenticator algorithms" }
  - { resource: "file:///home/rektide/src/le-baoski/docs/BUILD_AND_FLASH.md", title: "X6PKYD GetInfo and timing report, section 7.5; hardware work recorded at 27fd824" }
  - { resource: "file:///home/rektide/src/le-baoski/scripts/ctap_verify.py", title: "test_ctap2 request construction, timer and verifier" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-usb/src/bringup.rs", title: "BringupResponder capability bits and dispatch at f9d848c7" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-ctap-svc/src/main.rs", title: "Startup and worker selection" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-env/src/lib.rs", title: "GetInfo framing and large-blob policy" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-env/tests/rram_persistence.rs", title: "ES384 discovery after simulated restart" }
---

# What survived the reboot?

On a Dabao, Dabaoski’s experimental FIDO2 firmware can answer a USB ping without even running OpenSK. With OpenSK running on Xous, the Baochip-1x did something better: after a reboot, the board signed two fresh requests. Both signatures checked out against public keys saved **before** the reboot.

> **Donny.** A ping tells you the board can hear you. Ask for `GetInfo` to see which security key requests it says it understands.

## Ask Linux what answered

On Linux you can learn quite a bit about an already configured board without making a credential. List the keys with [libfido2’s command-line tools](https://manpages.debian.org/trixie/fido2-tools/fido2-token.1.en.html), then replace `/dev/hidrawX` with the Dabao path from the list.

```sh
fido2-token -L
fido2-token -I /dev/hidrawX
```

One USB plug gives Linux several interfaces. In the recorded run the device was `1d50:6197`. The interesting interface is FIDO HID, usage page `0xF1D0`. The keyboard interface can have a `hidraw` node too. The serial port is [useful for something else](presence.md).

Here’s how to read the project’s [recorded results](https://github.com/rektide/dabaoski/blob/main/docs/BUILD_AND_FLASH.md) on board **X6PKYD**:

| Part of the exchange | Reported value |
| --- | --- |
| HID channel setup | Protocol `0x02`, capabilities `0x0d`: wink, CBOR, no legacy MSG |
| Authenticator versions | `FIDO_2_0`, `FIDO_2_1` |
| Public-key algorithms | ES256 and ES384 |
| Extensions | `hmac-secret`, `credProtect`, `minPinLength`, `credBlob` |

The first line comes from `INIT`. The next three come from `authenticatorGetInfo`, a command in the Client to Authenticator Protocol, or CTAP. OpenSK is the Rust library that speaks the key’s side of that protocol. You can get through the first line without it.

## A convincing echo

The [`baosk-ctap-svc` manifest](https://github.com/rektide/dabaoski/blob/main/services/baosk-ctap-svc/Cargo.toml) defaults to `ctap-bringup`. Its little responder allocates a channel and echoes up to 57 bytes of `PING` data. It even sets the **CBOR** and **wink** bits in its `INIT` answer (`0x05`). Look at the two arms of `BringupResponder::process_packet` in [`crates/baosk-usb/src/bringup.rs`](https://github.com/rektide/dabaoski/blob/main/crates/baosk-usb/src/bringup.rs). Neither advertised operation has a handler.

![Both workers can echo a short ping. Only the right-hand path hands a request to OpenSK.](../diagrams/A3.svg)

Here’s the start of a `GetInfo` request, drawn without the padding of the 64-byte report:

```text
cc cc cc cc    90       00 01     04
channel        CBOR     length    GetInfo
```

The four `cc` bytes stand for the assigned channel. The payload is one byte. A successful reply starts its payload with `00`, then a map of capabilities encoded in CBOR. That’s the answer the echo program can’t give.

> **Walter.** Even seeing all four Dabaoski processes start isn’t decisive. In [`services/baosk-ctap-svc/src/main.rs`](https://github.com/rektide/dabaoski/blob/main/services/baosk-ctap-svc/src/main.rs), the service connects to storage, presence and crypto **before** the choice of responder. With `ctap-bringup` disabled, `run_opensk_service` hands a `BaoskEnv` to `Ctap::new`. Now the [OpenSK command engine](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L1476-L1569) gets a vote.
>
> So does the adapter. In [`crates/baosk-env/src/lib.rs`](https://github.com/rektide/dabaoski/blob/main/crates/baosk-env/src/lib.rs), `poll_hid_once` recognizes those eight bytes. It can reassemble OpenSK’s reply, adjust the large-blob fields to match the store’s budget and split it into reports again. Reading the library’s list of extensions alone can give you a different answer from Linux.

### Would SSH use both curves?

**Yes—native OpenSSH ES384 (`ecdsa384-sk`) is real.** In December 2026, Damien Miller (`djmdjm`) landed native P-384 / SHA-384 FIDO2 security-key support in [OpenSSH](https://man.openbsd.org/ssh-keygen.1) (`ssh-keygen -t ecdsa384-sk`, emitting `sk-ecdsa-sha2-nistp384@openssh.com` and `webauthn-sk-ecdsa-sha2-nistp384@openssh.com`, targeting OpenSSH 10.7+ with `libfido2 >= 1.12`)—explicitly tested against OpenSK’s ES384 implementation, now merged upstream into [google/OpenSK](https://github.com/google/OpenSK/pull/850) (`7d889497`, including unbounded CBOR credential ID v2).

Dabaoski ships **ES384 ON by default** alongside ES256 (`ecdsa-sk`) and opt-in `ed25519-sk`. On live Dabao **X6PKYD** silicon running the C3 build, `ssh-keygen -t ecdsa384-sk`, `ssh-keygen -Y sign`/`verify`, and `ssh-keygen -K` resident-key roaming all pass end-to-end across reboots with bare `PB12` touch (see [`docs/OPENSSH_ES384_SK.md`](https://github.com/rektide/dabaoski/blob/main/docs/OPENSSH_ES384_SK.md), alongside the [host test](https://github.com/rektide/dabaoski/blob/main/crates/baosk-env/src/lib.rs) `end_to_end_openssh_ed25519_sk_and_ecdsa_sk_over_vault_crypto`). Notice the exact flag is `-t ecdsa384-sk` (not `es384-sk`); older hosts on OpenSSH `<= 10.6p2` fall back to `ecdsa-sk` (P-256) or opt-in `ed25519-sk` (`ssh -Q key | grep nistp384` checks your local binary).

## Keep the public keys

The next question takes two boots to answer. On December 9, 2026, the project recorded this experiment on X6PKYD in developer mode, with four application processes and Xous revision `ce9a96e16`.

For a test site, `le-baoski.example.test`, the host requested two discoverable credentials. One used P-256 with SHA-256, the other P-384 with SHA-384. It checked an assertion from each and saved the IDs, public keys and signature counters. Then the chip rebooted.

On the second boot the host supplied each old ID with a **new client-data hash**. A recording of yesterday’s answer wouldn’t verify. The original public keys verified both new signatures, and neither counter went backwards.

| Algorithm | Create | Answer a signature request |
| --- | ---: | ---: |
| ES256 (`-7`) | 241 ms | 238–245 ms |
| ES384 (`-35`) | 475 ms | 465–466 ms |

These are USB round-trip samples from [`docs/BUILD_AND_FLASH.md`](https://github.com/rektide/dabaoski/blob/main/docs/BUILD_AND_FLASH.md) §7.5. In [`scripts/ctap_verify.py`](https://github.com/rektide/dabaoski/blob/main/scripts/ctap_verify.py), `test_ctap2` stops the timer **before** the host verifies the signature. Later live runs on **X6PKYD** with the C3 build and bare [PB12 touch input](presence.md) measured **`2.4–3.8 ms`** `CTAPHID_INIT`, **`3.9 ms`** `CTAPHID_PING`, **`2–4 ms`** Postcard+COBS serial RPC round-trips, and **`2.3 s`** single-USB-C flashing (`6.6 s` for the 8-service C3 image), plus end-to-end OpenSSH `ecdsa384-sk` signing and post-reboot roaming.

## Leave out the ID

There’s a lovely loose end in the experiment. It asked for discoverable credentials, then told the board exactly which ones to find. What happens if the computer supplies only the site and a request to sign?

The companion **host test** in [`crates/baosk-env/tests/rram_persistence.rs`](https://github.com/rektide/dabaoski/blob/main/crates/baosk-env/tests/rram_persistence.rs) does just that. It drops the running authenticator, starts another with the same simulated storage and wrapping key, and gets the ES384 credential back without an ID list. It checks the ID, counter and shape of the signature. The cryptographic verification of a fresh answer came from the **board** experiment.

![Read across the two restarts. Only the host test left out the ID list. Only the board run verified the new signatures.](../diagrams/J2.svg)

So the board remembered enough to sign again. Whether it will volunteer an account name is a [different question, with three surprisingly different answers](sign-in.md).
