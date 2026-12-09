# `baosk-env` — OpenSK `Env` Adapter for Xous / Dabao

`baosk-env` implements OpenSK's `opensk::env::Env` trait by composing [`baosk-store`](../baosk-store), [`baosk-usb`](../baosk-usb), [`baosk-crypto`](../baosk-crypto), and Dabao board services (timers, user presence, LED wink, reset reason, logging).

## Execution Model (Why a Dedicated Thread, Not Strictly Sans-I/O)

OpenSK's `Ctap<E>` is **platform-independent** (all OS hooks go through `Env`), and is `no_std + alloc`, so it links cleanly into an ordinary `std` Xous application without IPC overhead inside the protocol layer.

However, OpenSK is **not strictly sans-I/O**:
- `UserPresence::wait_with_timeout(&mut self, packet: &mut [u8; 64], timeout_ms: usize)` **blocks** inside command processing while waiting for a human touch/button press, periodically returning to let OpenSK send `CTAPHID_KEEPALIVE` (`0xBB`) packets and checking `packet` for incoming `CTAPHID_CANCEL` (`0x91`) or other-channel traffic.
- Under Xous, the cleanest architecture is to run `opensk::Ctap<BaoskEnv>` inside **one dedicated `std::thread`** inside `baosk-app`. Xous preemptively schedules other threads/services while that worker blocks on USB or user presence.

## Mapping `opensk::env::Env` to Dabao / Xous

Every associated type on `opensk::env::Env` (`libraries/opensk/src/env/mod.rs` on `djmdjm/OpenSK@es384`):

| `opensk::env::Env` Item | `baosk` Backing Implementation | Xous / Dabao Service Boundary |
| --- | --- | --- |
| `type HidConnection` | `baosk-usb` wrapping `usb_bao1x::UsbHid` (`u2f_send`, `u2f_wait_incoming_timeout`) | IPC to base OS `usb-bao1x` service |
| `type Persist` | `baosk_store_svc::StoreClient` -> `baosk-store-svc` (RRAM slots `128..1536`) | IPC to `baosk-store-svc` (`_baosk rram kv store_`, `max_conns = 1`) -> `keystore` |
| `type KeyStore` | Default `opensk::api::key_store::Helper` over `Persist` + `Crypto` (future: isolated `baosk-crypto-svc`) | In-process initially; optionally isolated behind Xous IPC in M5 |
| `type Rng` | `baosk-crypto` direct IPC client to `_TRNG manager_` (`rand_core 0.10`) | IPC to base OS `bao1x-hal-service` (`_TRNG manager_`) |
| `type Crypto` | `opensk::api::crypto::software_crypto::SoftwareCrypto` (ES256 + **ES384** + opt. Ed25519); later HW AES/SHA | In-process RustCrypto (optional `services/aes` IPC offload) |
| `type Clock` | `ticktimer::Ticktimer::elapsed_ms()` monotonic millisecond timer | IPC to base OS `xous-ticktimer` |
| `type UserPresence` | `baosk_presence_svc::PresenceClient` -> `baosk-presence-svc` (GPIO button / BIO captouch + WS2812 LED) coordinated with USB timed receive | IPC to `baosk-presence-svc` (`_baosk user presence_`, `max_conns = 1`) |
| `type Customization` | `BaoskCustomization` (AAGUID, resident key budget tuned for 44 KiB RRAM, PIN policy, `max_msg_size`) | Local `src/customization.rs` |
| `type Write` | Line-buffered adapter to `log::debug!` / `log-server` | IPC to base OS `xous-log` |
| `boots_after_soft_reset()` | `bao1x_hal_service::Hal::reset_reason()` | IPC to base OS `bao1x-hal-service` |
| `firmware_version()` | `Some(semver_u64)` | `baosk-ctap-svc` package version |

## What About CBOR (`sk-cbor` vs. `cbor4ii`)?

- `opensk` bundles its own zero-dependency, `no_std`, canonical-CTAP2 CBOR library: **`sk-cbor`** (`libraries/cbor`, 0 external dependencies!).
- You **do not** need to replace `sk-cbor` to run OpenSK — OpenSK's entire CTAP2 command parser, serializer, COSE key encoding, and credential IDs already use `sk-cbor` and pass FIDO conformance rules (deterministic CTAP2 CBOR map ordering).
- Where `cbor4ii` (`1.2.5`) *could* be useful later: if we add custom vendor HID commands (`Env::process_vendor_command`) or a custom on-RRAM record format in `baosk-store` where serde-based streaming CBOR is nicer than `sk-cbor`'s `Value` DOM.

## Open Questions for Dabao Hardware

- [ ] **User Presence Input on Dabao:** Which physical input should confirm UP? Dabao's on-board button (if wired to GPIO), BIO capacitive touch (`bio-lib/captouch` — note BIO uses app slots `0..123`!), or an external GPIO button?
- [ ] **User Feedback (Wink / UP Prompt):** Use Dabao's WS2812 RGB LED via `bio-lib/ws2812`, a plain GPIO LED, or serial log notice during bring-up?
- [ ] **Resident Key Cap:** With 44 KiB RRAM (~36-40 KiB usable after `wasefire-store` reserve pages), set `max_supported_resident_keys` conservatively (e.g. `32` or `50` credentials) and verify actual bytes-per-ES384-credential!
