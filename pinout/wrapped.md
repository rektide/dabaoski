---
type: Article
title: "What left the chip?"
description: "Inside a 241-byte credential ID: an encrypted signing key, a trip back through Xous, and what the Dabao still has to remember."
resource: /pinout/wrapped.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:google/antigravity", at: "2026-12-16" }
sources:
  - { resource: "agy://2b2b689b-2eb8-4464-b0c1-20b4eed48c3d", title: "Added rk-budget up to 300, opt-in 256 KiB --keysize RRAM expansion, disjoint PIV RRAM bank, measured Zkn/ComboHash savings, and standalone baosk-pqc-svc isolation" }
  - { resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9", title: "Parent session commissioning the Dabaoski website copy and technical accuracy pass" }
  - { resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q", title: "Updated the credential article’s project name to Dabaoski" }
  - { resource: "opencode://ses_d83a81695ffeXDqQlTD50rfIJ6", title: "Updated Da Baoski naming and identified the Xous diagram by its signing request" }
  - { resource: "opencode://ses_d842897e6ffeWI65qNXu4gvfum", title: "Linked the returning credential’s signing call to the drawing of the Xous page loan" }
  - { resource: /xous-diagrams/README.md, title: "Pinned fixed-layout signing exchange, page mappings and the later codec boundary" }
  - { resource: "opencode://ses_d842ba293ffeIV8KhXpw81jMFT", title: "Replaced the packing slip with the nested drawing, linked the storage page lens and contrasted signature sizes" }
  - { resource: /diagrams/F1.svg, title: "The two envelopes in the ES256 example" }
  - { resource: /diagrams/G1.svg, title: "Application-relative storage allocation" }
  - { resource: /diagrams/G2.svg, title: "A page at slot and word scale" }
  - { resource: /diagrams/H3.svg, title: "Experimental ML-DSA sizes before framing" }
  - { resource: "opencode://ses_d84265ef5ffeqUWxcTeBVlOR1Y", title: "Checked the two ID formats, delegated signer, persistence math, hardware paths and host test boundaries" }
  - { resource: /design/pinout/features0.gpt63a.md, title: "Source coordinates for wrapping, crypto, RRAM and optional features" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/system0.gpt63a.mdx", title: "The returning credential ID and stable handles" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/system0.gpt63a.md", title: "Host vault run and implementation references" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/zero-crypto-in-the-usb-parser.mdx", title: "Original vault boundary argument" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/rram-encrypted-kv-store.mdx", title: "Slot geometry and storage experiments" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/combohash-sha2.mdx", title: "Vault hashing and state interleaving" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/zkn-aes.mdx", title: "Two ciphers and the RISC-V AES path" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/experimental-ml-dsa-stack.mdx", title: "Seed handles and signature size contrast" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-crypto/src/opensk_impl.rs", title: "DelegatedEcdsaSecretKey and local protocol crypto at f9d848c7" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-crypto/src/vault.rs", title: "Vault handle layout and ECDSA implementations" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-env/src/lib.rs", title: "Host vault restart and hmac-secret-mc parity tests" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-store/src/layout.rs", title: "Dabao application slots and virtual pages" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-store/src/crypto.rs", title: "Per-value authentication and encrypted shard sizes" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-store/tests/capacity_and_recovery.rs", title: "Synthetic ES384 fill and metadata fixture" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-xous-sha2/src/device.rs", title: "ComboHash startup checks" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-xous-trng/src/lib.rs", title: "Hardware-seeded entropy via the Xous TRNG service" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-store-svc/src/main.rs", title: "Store open and reformat behavior" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-crypto/src/pqc.rs", title: "Experimental seed and signature lengths" }
  - { resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/api/key_store.rs", title: "Credential envelope and master record in the pinned OpenSK library" }
---

# What left the chip?

For one kind of credential, Dabaoski sends an encrypted copy of the signing key all the way to the website. The site keeps it. Next time you sign in, the site sends it back. Why does it still need the Dabao?

> **Donny.** The site has a package it can’t open. It can check the board’s signatures, but the package alone won’t make another one.

## Two kinds of ID

At registration the site gets a public key and a credential ID. The public key stays handy for verification. The ID can make the round trip over USB. What’s in it depends on a single choice in [OpenSK’s creation code](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L1064-L1114).

**Discoverable.** The ID is 32 random bytes. The board stores a record with the ID, site, user handle, wrapped signing key and other properties. It has enough information to [find a match by site](sign-in.md) even when the computer supplies no ID.

**Non-discoverable.** OpenSK packs the record into the ID itself. In the version we’re following, that’s **241 bytes**. The site has to give it back intact. Neither length is a rule for websites to rely on.

Here’s the second case with an ES256 credential. Start at the center:

![Read from the bottom up. The 60-byte vault handle is one field inside the encrypted record. The outer envelope ends with a 32-byte HMAC.](../diagrams/F1.svg)

The vault uses ChaCha20-Poly1305 to wrap the private number, binding the algorithm to the handle. With ES384 the number grows to 48 bytes and the handle to 76. The outer ID stays the same size. Its 192-byte center holds a padded, encrypted CBOR record containing the key representation, site ID hash and any applicable protection rule or small blob.

Even four 64-byte HID reports won’t carry that ID alone. After the headers there’s room for `57 + 59 + 59 + 59 = 234` bytes. The request crosses into a fifth report before we’ve even budgeted for the challenge hash.

## Back through Xous

When the ID comes back, the [USB-facing process](waiting.md) runs OpenSK’s [key-store helper](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/api/key_store.rs#L129-L208). It needs a 128-byte master record. The storage service reads and decrypts that value and **returns it to CTAP**. Four 32-byte secrets live there: encryption and authentication keys for the outer record, plus two roots for deriving credential secrets.

OpenSK checks the HMAC, opens the AES-256-CBC envelope and compares the enclosed site hash to the one for this request. It now has a handle. The raw P-256 signing number is still inside the inner wrapping.

Look at `DelegatedEcdsaSecretKey` in `crates/baosk-crypto/src/opensk_impl.rs`. The handle goes to the vault **twice**. On import the vault checks it and returns public coordinates. To sign, CTAP sends the handle again with the message. Back comes a DER-encoded signature.

The split is precise. CTAP handles protocol secrets and does hashing and message authentication locally. The vault handles the raw signing number. Its signing call takes a handle and a message, with no separate proof that someone touched PB12 or saw a particular site. OpenSK still has to decide when to ask.

In the interactive `GetAssertion` diagram, follow [CTAP’s signing send](../xous-diagrams/index.html#sign) into [the 4 KiB mutable page loan](../xous-diagrams/index.html#lend). The page-table view shows the same frame moving between the two mappings. The byte view separates the fixed-layout request and reply from the extent of the mapped page.

> **Walter.** Suppose the vault rewrapped the very same number with a fresh nonce every time CTAP called `export()`. Signatures would still verify. But OpenSK [hashes the exported representation](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L1187-L1200) when deriving `credRandom` for `hmac-secret`. The same input could stop unlocking the same data. That’s why [the trait requires a stable export](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/api/crypto/ec_signing.rs#L56-L72). The vault randomizes the wrap once; the adapter returns those same bytes again.

### Signing in versus unlocking data

An encrypted notebook needs something repeatable to unlock its contents. With `hmac-secret`, the client can supply one or two 32-byte inputs during an assertion and get credential-specific secret output. Verified and unverified requests use different roots. A web app asks for [WebAuthn PRF](https://www.w3.org/TR/webauthn-3/#prf-extension), where the browser transforms the inputs and uses the verified branch.

Could you get those bytes at registration, saving a second operation? That’s the attraction of CTAP 2.2’s `hmac-secret-mc`. A host test in `crates/baosk-env/src/lib.rs` calls `evaluate_hmac_secret_mc` **directly** and compares its output with OpenSK assertions. It gets a match. The helper isn’t wired into this `MakeCredential` path. The [board reported 2.0 and 2.1](index.md).

## What the board remembers

Even the credential stored at the website depends on local state. The store and vault derive different wrapping keys through the Xous keystore, under `baosk-store-v1` and `baosk-crypto-v1`. The store encrypts each value with ChaCha20-Poly1305 and authenticates its logical index. This protects values on an open application partition. It doesn’t make an old, authentic value distinguishable from the latest one.

In `crates/baosk-store/src/layout.rs`, application slots 0–122 belong to BIO. After five spare slots, Dabaoski gets 128–1535: **1,408 × 32 bytes = 44 KiB** of on-chip resistive memory. The `wasefire-store` library sees 22 virtual pages of 2 KiB each. Its log and compaction reserve leave 10,411 four-byte words for entries.

![Count from the start of the application range. Slot 128 is the first storage slot; 1536 marks the end, just beyond the last slot.](../diagrams/G1.svg)

[Zoom in on one of the 22 storage pages](../diagrams/index.html#G2) to see how its slots line up with the application’s numbering.

### How many passkeys is that?

The ordinary Dabao policy allows **32 discoverable credentials**. Builds can raise the ceiling to `64`, `128`, `256`, or `300` (OpenSK’s hard cap). A different number, **215**, comes from `crates/baosk-store/tests/capacity_and_recovery.rs`. That host test goes straight to simulated stock 44 KiB storage and fills it with synthetic 158-byte ES384 records:

```text
158 bytes + 28 bytes of wrapping = 186 bytes
47 words rounded up + 1 header  = 48 words per entry
(10,411 words − 74 for metadata) ÷ 48 = 215 whole entries
```

Real records vary. Even optional data has two different budgets. `credBlob` allows 32 bytes on a credential. The separate large-blob array, off by default, is shared. Each of four entries can hold 1,023 bytes less 28 for wrapping. That’s why `large-blobs-4k` tops out at **3,980 bytes** (leaving 194 ES384 slots on stock 44 KiB RRAM).

Need far more? Pairing `--keysize` (`keysize-256k`, `+24 B` app delta) with an opt-in custom `xous.uf2` expands the encrypted RRAM store **6.15×** to **256 KiB** (`64 × 4 KiB` pages = **1,331** encrypted ES384 entries, failing closed on stock `xous.uf2` without touching slots `0..1536`)—and reserves a **second disjoint 256 KiB bank** for the opt-in **USB CCID + ECC PIV smartcard** (`baosk-piv-svc`, P-256 & P-384 sign/ECDH + sharded X.509 certs).

## What the silicon buys

On the full Dabao profile the classical vault emits **`112` RISC-V `Zkn` `aes32*`** hardware instructions (zero AES T-tables). Baochip-1x’s SCE ComboHash engine supplies hardware SHA-256 and SHA-384 for ECDSA—both for hashing the message and for deriving the RFC 6979 deterministic signing nonce—eliminating **100%** of software `sha2::` symbols in `baosk-crypto-svc` (**`−41.6 KiB`** MiniELF). The store and vaults draw randomness from the Xous TRNG service two words at a time; `CheckedEntropy` rejects constant zero, all-ones, and immediately repeated 32-byte blocks.

The project recorded ComboHash startup checks on hardware. In `services/baosk-xous-sha2/src/device.rs`, three checks compare `abc` with known SHA-256, SHA-384 and SHA-512 digests. Three more split a 600-byte message and compare against the same engine processing it in one go. Those last three tell you about preserving state across calls.

Experimental post-quantum **FIPS 204 ML-DSA-44 and ML-DSA-65** now run in their own quarantined 8th service, **`baosk-pqc-svc`** (`71.3 KiB`, dedicated `256 KiB` stack, independent `"baosk-pqc-v1"` keystore domain, **0** `ml-dsa` symbols in `baosk-crypto-svc` or `baosk-ctap-svc`). Each fits a 32-byte seed into a familiar 60-byte handle, though their **signatures** alone take 2,420 and 3,309 bytes—both exceeding this CTAP profile’s 2,048-byte message budget. A working isolated vault operation is still a step ahead of mainstream browser post-quantum passkeys.

![The two experimental ML-DSA signers use equal-size handles. Even before framing, either signature is larger than the whole 2,048-byte message budget.](../diagrams/H3.svg)

## The ID alone

In the host test `end_to_end_ctap21_es256_and_es384_over_isolated_vault_crypto`, the old ES256 ID works after a simulated restart with the saved store and original vault wrapping key. Keep the store, change the vault key and the request fails. The host still has all 241 bytes.

A reboot and a CTAP Reset are different operations. [Reset requires permission and presence](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L1572-L1583). OpenSK grants that permission for at most ten seconds after a qualifying start. Reset clears resident credentials and the master record that opens the site’s envelope, while preserving attestation material.

Even on an ordinary boot, `services/baosk-store-svc/src/main.rs` can reformat its range if opening the store fails. The [successful physical reboot](index.md) demonstrated persistence on that run. It didn’t turn the website’s copy into a backup.
