<!--
---
type: Reference
title: Dabaoski OpenSK environment
description: Service adapters, PIN policies and encrypted large-blob limits.
resource: /crates/dabaoski-env/README.md
status: active
updated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - { resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI", title: "Firmware defaults and service bindings" }
  - { resource: /services/dabaoski-ctap-svc/src/main.rs, title: "Delegated transport and remote crypto" }
  - { resource: /crates/dabaoski-env/src/customization.rs, title: "Credential policy selection" }
---
-->

# `dabaoski-env` — OpenSK `Env` Adapter for Xous / Dabao

`dabaoski-env` implements OpenSK's `opensk::env::Env` trait by composing [`dabaoski-store`](../dabaoski-store), [`dabaoski-usb`](../dabaoski-usb), [`dabaoski-crypto`](../dabaoski-crypto), and Dabao board services (timers, user presence, LED wink, reset reason, logging).

## Execution Model (Why a Dedicated Thread, Not Strictly Sans-I/O)

OpenSK's `Ctap<E>` is **platform-independent** (all OS hooks go through `Env`), and is `no_std + alloc`, so it links cleanly into an ordinary `std` Xous application without IPC overhead inside the protocol layer.

However, OpenSK is **not strictly sans-I/O**:
- `UserPresence::wait_with_timeout(&mut self, packet: &mut [u8; 64], timeout_ms: usize)` **blocks** inside command processing while waiting for a human touch/button press, periodically returning to let OpenSK send `CTAPHID_KEEPALIVE` (`0xBB`) packets and checking `packet` for incoming `CTAPHID_CANCEL` (`0x91`) or other-channel traffic.
- `dabaoski-ctap-svc` runs the protocol in a dedicated worker thread. Its event queue receives both HID packets and presence outcomes while waiting for a tap.

## Mapping `opensk::env::Env` to Dabao / Xous

Every associated type on `opensk::env::Env` (`libraries/opensk/src/env/mod.rs` on `google/OpenSK@7d889497`):

| `opensk::env::Env` Item | `Dabaoski` Backing Implementation | Xous / Dabao Service Boundary |
| --- | --- | --- |
| `type HidConnection` | `DabaoskiEnv` over `DelegatedHidTransport` | `dabaoski-hid-svc` owns FIDO HID; `4elf` uses `EventUsbTransport` directly |
| `type Persist` | `dabaoski_store_svc::StoreClient` -> `dabaoski-store-svc` (RRAM slots `128..1536`) | IPC to `dabaoski-store-svc` (`_baosk rram kv store_`, `max_conns = 1`) -> `keystore` |
| `type KeyStore` | `opensk::api::key_store::Helper` over `Persist` + `Crypto` | Uses the encrypted store and opaque vault handles |
| `type Rng` | `EntropyRng` over `CryptoClient::entropy()` | `dabaoski-crypto-svc` supplies checked hardware entropy |
| `type Crypto` | `RemoteCrypto` (ES256, ES384 and Ed25519) | IPC to `dabaoski-crypto-svc`; see the [worker setup](../../services/dabaoski-ctap-svc/src/main.rs) |
| `type Clock` | `ticktimer::Ticktimer::elapsed_ms()` monotonic millisecond timer | IPC to base OS `xous-ticktimer` |
| `type UserPresence` | `dabaoski_presence_svc::PresenceClient` -> `dabaoski-presence-svc` (GPIO button / BIO captouch + WS2812 LED) coordinated with USB timed receive | IPC to `dabaoski-presence-svc` (`_baosk user presence_`, `max_conns = 1`) |
| `type Customization` | `DabaoskiCustomization` (AAGUID, resident key budget tuned for 44 KiB RRAM, PIN policy, `max_msg_size`) | Local `src/customization.rs` |
| `type Write` | Line-buffered adapter to `log::debug!` / `log-server` | IPC to base OS `xous-log` |
| `boots_after_soft_reset()` | `bao1x_hal_service::Hal::reset_reason()` | IPC to base OS `bao1x-hal-service` |
| `firmware_version()` | `Some(semver_u64)` | `dabaoski-ctap-svc` package version |

## What About CBOR (`sk-cbor` vs. `cbor4ii`)?

- `opensk` bundles its own zero-dependency, `no_std`, canonical-CTAP2 CBOR library: **`sk-cbor`** (`libraries/cbor`, 0 external dependencies!).
- You **do not** need to replace `sk-cbor` to run OpenSK — OpenSK's entire CTAP2 command parser, serializer, COSE key encoding, and credential IDs already use `sk-cbor` and pass FIDO conformance rules (deterministic CTAP2 CBOR map ordering).
- Where `cbor4ii` (`1.2.5`) *could* be useful later: if we add custom vendor HID commands (`Env::process_vendor_command`) or a custom on-RRAM record format in `dabaoski-store` where serde-based streaming CBOR is nicer than `sk-cbor`'s `Value` DOM.

## Composable CTAP 2.1 Policy & `largeBlobs` Cargo Features

With no policy features, the library allows 32 resident keys, PIN v1+v2,
`alwaysUv = false` and `minPinLength = 4`. The [standard firmware](../../docs/FEATURES.md#what-ships-by-default)
also enables Ed25519 and `large-blobs-4k` via `dabaoski-ctap-svc`.

| Feature | Effect on `DabaoskiCustomization::dabao_default()` | Notes |
| --- | --- | --- |
| `strict-pin-v2` | `allows_pin_protocol_v1 = false` | FIPS / modern PIN/UV Auth Protocol v2 only |
| `enforce-always-uv` | `enforce_always_uv = true` | Require PIN verification for registration and interactive assertions, including older credentials. Reject attempts to toggle it off. |
| `min-pin-6` | `default_min_pin_length = 6` | NIST SP 800-63B minimum PIN length |
| `cred-protect-strict` | `default_cred_protect = Some(UserVerificationRequired)` | New credentials require verification for discovery and use, even with an explicit credential ID. Existing policies are unchanged. |
| `rk-budget-64` | `max_supported_resident_keys = 64` | Raises RK cap from `32` to `64` |
| `rk-budget-128` | `max_supported_resident_keys = 128` | Raises RK cap to `128` (takes precedence over `rk-budget-64`) |
| `rk-budget-256` | `max_supported_resident_keys = 256` | Raises RK cap to `256` (pair with `keysize-256k`) |
| `rk-budget-300` | `max_supported_resident_keys = 300` | Raises RK cap to upstream OpenSK's `keys::CREDENTIALS` (`1700..2000`) ceiling of `300` (pair with `keysize-256k`) |
| `keysize-256k` | Activates `dabaoski-store/keysize-256k` | Opt-in 256 KiB extended RRAM partition (`slots 1536..9728`, `64,003` usable words; OFF by default; requires `xous-core-keysize` `xous.uf2`) |
| `large-blobs` / `large-blobs-2k` | `max_large_blob_array_size = 2048` | Enables `largeBlobKey` + `authenticatorLargeBlobs` (`0x0C`) with 2 KiB cap (3 encrypted shards) |
| `large-blobs-4k` | `max_large_blob_array_size = 3980` | Exact 4-shard encrypted RRAM ceiling (`4 * 995 B`; takes precedence over `large-blobs-2k`) |

### `largeBlobs` Sharding Invariant & Dabao 44 KiB RRAM Budget

OpenSK shards serialized `largeBlobs` arrays across `keys::LARGE_BLOB_SHARDS = 2000..2004` (4 keys) assuming 1,023 B per raw KV entry (`4 * 1023 = 4,092` B). Because `dabaoski-store`'s `EncryptedPersist` adds **28 bytes** of ChaCha20-Poly1305 AEAD framing (`12 B nonce + 16 B Poly1305 tag`) per entry, each encrypted shard holds at most **`1023 - 28 = 995` bytes** of plaintext (`ENCRYPTED_LARGE_BLOB_SHARD_LEN = 995`), making the exact 4-shard encrypted ceiling **`4 * 995 = 3,980` bytes** (`LARGE_BLOB_4K_MAX_SIZE = 3980`).

Both `EncryptedPersist` and `dabaoski-store-svc`'s `StoreClient` override `Persist::{get_large_blob, commit_large_blob_array}` with 995-byte sharding, and `DabaoskiEnv` + `poll_hid_once` align `GetInfo` (`largeBlobs`, `largeBlobKey`, `maxSerializedLargeBlobArray`) and `0x0C` limits with `max_large_blob_array_size`.

Measured on Dabao's 44 KiB RRAM partition (`10,411` usable `wasefire-store` words = `41,644` B, with baseline metadata + 158 B ES384 resident keys):

| Mode | Max `largeBlobs` Array | Encrypted Shards (`2000..2004`) | `wasefire-store` Footprint | Remaining 158 B ES384 RKs |
| --- | --- | --- | --- | --- |
| Library without blob features | `0` B (disabled) | `0` | `0` words (`0` B) | **215** |
| `large-blobs` / `large-blobs-2k` | `2,048` B | 3 (`995 + 995 + 58` B) | `537` words (`2,148` B, 5.2%) | **204** |
| `large-blobs-4k` | `3,980` B | 4 (`4 × 995` B) | `1,028` words (`4,112` B, 9.9%) | **194** |

## Open Questions for Dabao Hardware

- [ ] **User Presence Input on Dabao:** Which physical input should confirm UP? Dabao's on-board button (if wired to GPIO), BIO capacitive touch (`bio-lib/captouch` — note BIO uses app slots `0..123`!), or an external GPIO button?
- [ ] **User Feedback (Wink / UP Prompt):** Use Dabao's WS2812 RGB LED via `bio-lib/ws2812`, a plain GPIO LED, or serial log notice during bring-up?
- [ ] **Resident Key Cap:** With 44 KiB RRAM (~36-40 KiB usable after `wasefire-store` reserve pages), set `max_supported_resident_keys` conservatively (e.g. `32` or `50` credentials) and verify actual bytes-per-ES384-credential!
