<!--
---
type: Architecture
title: Dabaoski service architecture and design history
description: Original process boundaries, measured trade-offs and the transition to separate vaults.
resource: /docs/XOUS_ARCHITECTURE.md
status: historical
updated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - { resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI", title: "Distinguish historical service diagrams from current builds" }
  - { resource: /services/README.md, title: "Current service topology" }
---
-->

# How Dabaoski's service architecture evolved

**For the current eight-service build, see the [service diagram](../services/README.md#service-topology).**
This earlier design account starts with three processes and follows the
decision to move signing into a fourth. The [decomposition report](../design/service-decomposition/option3-report.gem4n.md)
continues the story with dedicated HID, serial, indicator and ML-DSA services.

---

## 1. Original service topology and trust boundaries

Rather than shipping a monolithic authenticator binary, `Dabaoski` splits responsibilities across isolated Xous processes using the same dual `lib.rs` (client) + `main.rs` (server) crate structure as `xous-core/services/*`:

```
                     (Untrusted USB Host: 64-byte CTAPHID)
                                      │
                             ┌────────▼────────┐
                             │    usb-bao1x    │  Base Xous OS (upstream-signed)
                             └────────┬────────┘
                                      │ IPC (PID-bound FIDO HID)
                      ┌───────────────▼────────────────┐
                      │        dabaoski-ctap-svc       │   Untrusted CTAPHID/CBOR
                      │ opensk::Ctap<DabaoskiEnv<...>> │   protocol state machine
                      └──┬──────────┬──────────┬───────┘
                         │          │          │
     IPC (max_conns=1)   │          │ OS IPC   │ IPC (max_conns=1)
          ┌──────────────▼───┐  ┌───▼──────┐  ┌▼────────────────────┐
          │dabaoski-store-svc│  │ hal/trng │  │dabaoski-presence-svc│
          │  RRAM KV store   │  │ ticktimer│  │ GPIO/BIO button +   │
          │  wasefire-store  │  │ log      │  │ WS2812 wink LED     │
          │  ChaCha20-P1305  │  └──────────┘  └─────────────────────┘
          └────────┬─────────┘
                   │ IPC (read/write_app_key + ParBlock AesOracle)
          ┌────────▼────────┐
          │    keystore     │  Base Xous OS (owns Reram + ROOT_SEED)
          └─────────────────┘
```

### What We Are Doing Well in Xous

1. **Deliberate Privilege & Hardware Separation:**
   - `dabaoski-ctap-svc` owns the untrusted USB/CBOR attack surface (`usb-bao1x` binds FIDO HID to its PID) and has no direct access to RRAM slots, `keystore`, or GPIO/BIO hardware.
   - `dabaoski-store-svc` is the sole writer/compactor over Dabao RRAM app slots `128..1536` (44 KiB) and holds the chip-bound `WrappingKey` in its own MMU address space.
   - `dabaoski-presence-svc` owns physical user-confirmation inputs and visual wink/prompt indicators, isolating hardware confirmation from USB/CBOR parsing bugs.
2. **Xous Capability Sealing (`max_conns = Some(1)`):**
   - Both `dabaoski-store-svc` (`_baosk rram kv store_`) and `dabaoski-presence-svc` (`_baosk user presence_`) register with `xous_names.register_name(..., Some(1))`. Once `dabaoski-ctap-svc` connects at boot (`request_connection_blocking` also provides clean startup ordering), the nameserver refuses any additional clients.
3. **Working *With* Base Xous OS Services (and Upstream Audit Mitigations):**
   - We reuse `usb-bao1x`, `keystore`, `bao1x-hal-service`, `xous-ticktimer`, `xous-log`, and `xous-names` instead of contesting hardware CSRs or IRQs.
   - Auditing `xous-core@ce9a96e16` caught and mitigated two subtle upstream gaps in our wrappers:
     - `keystore`'s `AesBlockType::SingleBlock` encrypts a by-value copy and returns plaintext (`services/keystore/src/platform/baosec/store.rs:394–400`), so `dabaoski-store-svc` uses `AesBlockType::ParBlock` (16-block `encrypt_blocks`) + runtime `ZeroKey`/`IdentityOracle`/`DegenerateOutput` checks.
     - `bao1x-hal-service`'s Dabao `Trng` (`dabao.rs`) has no stuck-output check on `xous::create_server_id()`, so both `dabaoski-ctap-svc` and `dabaoski-store-svc` perform startup raw kernel TRNG probes and wrap all draws in `CheckedEntropy` (continuous 32-byte CRNGT + volatile scrubbing).
4. **Single-Page Zero-`rkyv` Memory Messages:**
   - Xous memory messages lend 4 KiB pages between address spaces. `dabaoski-store/src/api.rs` uses fixed-size little-endian wire buffers (`≤ 1,029 B`) that fit in one Xous page without pulling `rkyv` bloat into every service.
5. **Synchronous Blocking Worker Thread (No Fake Async Runtime):**
   - OpenSK's `UserPresence` is synchronous/blocking; running `opensk::Ctap` in a dedicated Xous thread lets the Xous kernel preemptively schedule sibling services without pulling an async executor into RV32IMAC flash/RAM.

---

## 2. Staying on Upstream-Signed Xous vs. Forking `xous-core` (`baosk-kg6`)

An important security trade-off on Baochip-1x:
- Stock `loader.uf2` and `xous.uf2` are built and signed upstream by Baochip/Betrusted (dual Ed25519 + SLH-DSA-SHA2-128-24 PQ boot chain). Replacing `xous.uf2` with a self-built developer image puts the board into developer mode (erasing factory secrets and forfeiting upstream-signed OS updates / boot-chain trust unless you maintain your own full OS build and signing lifecycle).
- **Good news from our RV32IMAC measurements:** We do **not** need a custom `xous-core` fork to run a multi-service `Dabaoski`!

### Dabao Detached App RRAM Budget (`APP_RRAM_LEN = 872.75 KiB`)

All 3-service rows below are **empirically measured** on `rustc 1.100.1` (`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `xous-app-uf2`) against stock `APP_RRAM_LEN = 893,696 B` (`872.75 KiB`). Default `services/Cargo.toml` keeps `panic = "unwind"` for serial panic backtraces during bring-up; `betrusted-io/rust`'s prebuilt `1.100.1` sysroot includes `libpanic_abort`, so `CARGO_PROFILE_RELEASE_PANIC=abort` works directly on stable `cargo +1.100.1` with zero `-Zbuild-std` required:

| Configuration | RRAM Payload (`xous-app-uf2`) | With SLH-DSA Sig (+3,856 B) | Budget Used | Free Headroom |
| --- | ---: | ---: | ---: | ---: |
| 3 services (`ctap-bringup`, default `panic = "unwind"`) | 380.75 KiB | 384.52 KiB | 44.1% | **488.2 KiB** |
| 3 services (`ctap-bringup`, `panic = "abort"`) | 324.75 KiB | 328.52 KiB | 37.6% | **544.2 KiB** |
| 3 services (full OpenSK `es384`, default `panic = "unwind"`) | 764.75 KiB | 768.52 KiB | 88.1% | **104.2 KiB** |
| 3 services (full OpenSK `es384`, `unwind` + compact AES/SHA-2) | 716.75 KiB | 720.52 KiB | 82.6% | **152.2 KiB** |
| 3 services (full OpenSK `es384`, `panic = "abort"` — verified **−140.0 KiB**) | 624.75 KiB | 628.52 KiB | 72.0% | **244.2 KiB** |
| 3 services (full OpenSK `es384`, `panic = "abort"` + compact AES/SHA-2 — verified **−188.0 KiB**) | 576.75 KiB | 580.52 KiB | 66.5% | **292.2 KiB** |
| **4 services (+ `dabaoski-crypto-svc`, `software-sha2`, `panic = "unwind"`)** | 892.75 KiB | 896.52 KiB | 102.3% | *−20.0 KiB (over)* |
| **4 services (+ `dabaoski-crypto-svc`, default HW ComboHash SHA-2, `panic = "unwind"` — verified)** | **852.75 KiB** | **856.52 KiB** | **98.1%** | **+16.2 KiB (+20.0 KiB raw)** |
| **4 services (+ `dabaoski-crypto-svc`, `software-sha2`, `panic = "abort"` — verified)** | 728.75 KiB | 732.52 KiB | 83.9% | +140.2 KiB (+144.0 KiB raw) |
| **4 services (+ `dabaoski-crypto-svc`, default HW ComboHash SHA-2, `panic = "abort"` — verified −40.0 KiB)** | **688.75 KiB** | **692.52 KiB** | **79.4%** | **+180.2 KiB (+184.0 KiB raw)** |
| **4 services (+ `dabaoski-crypto-svc`, HW ComboHash + opt-in ML-DSA-44 & ML-DSA-65, `panic = "abort"` — verified +40.0 KiB)** | **728.75 KiB** | **732.52 KiB** | **83.9%** | **+140.2 KiB (+144.0 KiB raw)** |

*(Moving `p256`/`p384`/`chacha20poly1305`/`aes` into `dabaoski-crypto-svc` removes **0** `p256`/`p384`/`aes` symbols from `dabaoski-ctap-svc` and emits **112** hardware RISC-V `Zkn` `aes32*` instructions inside `dabaoski-crypto-svc`; defaulting `dabaoski-crypto-svc` to Baochip-1x SCE ComboHash (`dabaoski-xous-sha2`) eliminates **100%** of software `sha2::` compression symbols from `dabaoski-crypto-svc` (−41.6 KiB MiniELF / −40.0 KiB RRAM); Option B direct `"_TRNG manager_"` IPC leaves **0** `chacha8` symbols across all 4 ELFs. Under `panic = "abort"`, a small ~10–29 KiB residual `.eh_frame`/`.gcc_except_table` remains per ELF from prebuilt `libstd`.)*

---

## 3. Architectural Upgrades Roadmap

### Upgrade A — Event-Driven User Presence via Local Xous Server SID (`baosk-xqj.2`)
Implemented at the IPC/multiplexer layer (with physical Dabao GPIO/BIO `PresenceHardware` driver plug-in remaining for hardware bring-up):
- `dabaoski-ctap-svc` creates a **local Xous callback server SID** (`xous::create_server()`) and registers its 128-bit SID words with `dabaoski-presence-svc` via a single blocking scalar (`PresenceOpcode::RegisterListener`).
- `dabaoski-presence-svc` connects once to the client SID and pushes non-blocking scalar `PRESENCE_EVENT_OPCODE` notifications (`PresenceEvent`) whenever `PresenceStateMachine<H: PresenceHardware>` resolves a check — eliminating `PresenceOpcode::Poll` IPC traffic in steady state.
- A dedicated thin USB RX reader thread blocks on `usb.u2f_wait_incoming()` (avoiding upstream's untested `u2f_wait_incoming_timeout`) and multiplexes 64-byte HID reports alongside presence events into the OpenSK worker, while startup polls `usb.status() == UsbDeviceState::Configured` (capped) instead of sleeping blindly.
- Result: zero busy-polling, immediate wake on either touch or `CTAPHID_CANCEL`, and clean keepalive (`0xBB`) pacing.

### Upgrade B — Isolated Signing & Key Vault Service: `dabaoski-crypto-svc` (`baosk-uyc.2`) — **Implemented**
`dabaoski-ctap-svc` no longer holds any `p256`, `p384`, `aes`, or `chacha20poly1305` code or raw private keys. Using OpenSK's opaque `SecretKey::export()` handle seam (zero fork of upstream `opensk`):
- `services/dabaoski-crypto-svc` registers `_baosk crypto vault_` (`max_conns = Some(1)`), derives its own chip-bound domain key via `dabaoski-xous-keystore` (`ParBlock` `AesOracle`, domain `"baosk-crypto-v1"`), uses `dabaoski-xous-trng` (direct OS `"_TRNG manager_"` IPC + `CheckedEntropy`), and executes hardware RISC-V **`Zkn` AES-256** (`112` `aes32*` instructions) for `Aes256` CBC.
- `GenerateEcdsa256` / `GenerateEcdsa384` / `EcdhGenerate` return public coordinates + AEAD-wrapped opaque handles (`60 B` ES256 / `76 B` ES384 — verified to fit inside OpenSK's `CBOR_CREDENTIAL_ID_SIZE = 241 B` even with max 64 B `credBlob`).
- `SignEcdsa256` / `SignEcdsa384` / `EcdhAgree` unwrap the scalar inside `dabaoski-crypto-svc`, compute the signature/shared secret, and zeroize immediately.
- **Hardware ComboHash SHA-2 ON by default (`baosk-uyc.3` + `baosk-uyc.4`):** `CryptoVault` is parameterized over `VaultHashers` and signs ES256/ES384 via `ecdsa::hazmat::sign_prehashed_rfc6979` so both message hashing and RFC 6979 HMAC-DRBG run on Baochip-1x's SCE ComboHash (`dabaoski-xous-sha2::{HwSha256, HwSha384}`, mapping `0x4002_b000` + `0x4002_0000` with `IFSTART = 0` stateless context switching, `Mutex` serialization, SRAM scrubbing, and startup NIST KAT self-test). Passing `--features dabaoski-crypto-svc/software-sha2` (OFF by default) swaps cleanly back to RustCrypto `sha2 0.11` for A/B benchmarking or fallback. `dabaoski-ctap-svc` intentionally keeps `LocalSha256` for tiny 32-byte CTAP2/HMAC/HKDF hashes to avoid IPC overhead and maintain single-process ComboHash MMIO ownership inside `dabaoski-crypto-svc`.
- **Opt-in FIPS 204 ML-DSA-44 & ML-DSA-65 Prototype (`baosk-uyc.1`, OFF by default):** Passing `--features dabaoski-crypto-svc/ml-dsa` links RustCrypto `ml-dsa 0.1.2` (`alloc`, `rand_core`, `zeroize`; zero `ml_dsa`/`keccak`/`shake` symbols in default builds), wrapping only the 32-byte FIPS 204 seed `xi` into a **60-byte** AEAD handle (`KeyAlgTag::{MlDsa44 = 4, MlDsa65 = 5}`) over single-page (`<= 4096 B`) Xous IPC (`MlDsaKeyGenWire` = `2,016 B`, `MlDsaSignWire` = `3,373 B`; ML-DSA-87 at `4,627 B` would need 2 pages).
  - **RRAM sizing (verified on RV32IMAC):** Adds **+43.5 KiB** to `dabaoski-crypto-svc` MiniELF (`180,648 B -> 225,208 B`) and **+40.0 KiB** to 4-service `apps.uf2` (`728.75 KiB` raw / `732.52 KiB` w/ SLH-DSA sig under `panic = "abort"` — **fitting inside stock upstream-signed Dabao's 872.75 KiB `APP_RRAM_LEN` with +140.2 KiB free**!). Under `panic = "unwind"`, `dabaoski-crypto-svc` grows to `276.3 KiB` text (~913 KiB 4-ELF total), so `panic = "abort"` is required when shipping ML-DSA inside stock Dabao RRAM.
  - **RV32IMAC stack analysis (`llvm-objdump -d` vs. Xous `DEFAULT_STACK_SIZE = 128 KiB`):** Separating `ml_dsa_expand_seed` and `ml_dsa_sign_expanded_randomized` with `#[inline(never)]` cut `CryptoVault::dispatch_wire`'s stack frame from **85.33 KiB -> 2.44 KiB** (avoiding an immediate **~188 KiB** stack overflow on Xous's 128 KiB main thread stack). Peak sibling frames are **60.25 KiB** (`MlDsa44` expand, ~76 KiB total call stack) and **86.52 KiB** (`MlDsa65` expand, ~109 KiB total call stack with `Vector<6>` callees, plus ~118 KiB transient heap via `MaybeBox`). Production ML-DSA-65 should run `serve_loop` on a dedicated 256 KiB stack thread so `panic_output` (20 KiB) or `XousLogger::log` (16 KiB) cannot breach 128 KiB.
  - **OpenSK / CTAP2 integration gaps:** Requires RFC 9964 COSE `AKP` (`kty: 7`, `-1: pub`, `-2: priv`), `opensk::api::crypto::Crypto` ML-DSA associated types storing only the 60 B wrapped seed handle, and `Customization::max_msg_size() >= 4096 B` for 2,420–3,309 B CTAPHID assertion responses.

### Upgrade C — Binary Density & Hardening
- Keep default `panic = "unwind"` in `services/Cargo.toml` during bring-up so serial panic backtraces remain intact, and opt into `CARGO_PROFILE_RELEASE_PANIC=abort` (verified **−140.0 KiB** across the 3 services with stock `1.100.1` `libpanic_abort`, zero `-Zbuild-std`) plus `RUSTFLAGS='--cfg aes_backend_soft="compact" --cfg sha2_backend_soft="compact"'` (verified **−48.0 KiB** additional) when adding `dabaoski-crypto-svc` or tightening release builds.
- Evaluate making `dabaoski-presence-svc` thinner (or `no_std`) if future ML-DSA (`baosk-uyc.1`) needs additional RRAM space inside stock 872 KiB `APP_RRAM_LEN`.
- Keep `baosk-kg6` (custom `xous-core` image) strictly optional for future scenarios that genuinely need OS-level changes (e.g., PID-enforced `keystore` slot partitioning, stripping keyboard HID/CDC serial from `usb-bao1x`, or multi-megabyte PQC firmware).
