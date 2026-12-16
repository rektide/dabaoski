<!--
---
type: Reference
title: Dabaoski cryptographic backends
description: Classical vault, hardware entropy and the isolated ML-DSA service.
resource: /crates/dabaoski-crypto/README.md
status: active
updated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - { resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI", title: "Distinguish standard Ed25519 and isolated ML-DSA from legacy in-process experiments" }
  - { resource: /scripts/build_services.sh, title: "Standard firmware selection" }
  - { resource: /crates/dabaoski-crypto/src/pqc.rs, title: "ML-DSA vault, seed handles and signing" }
---
-->

# `dabaoski-crypto` — Cryptography, entropy and post-quantum signing

The [standard firmware](../../docs/FEATURES.md#what-ships-by-default) serves
ES256, ES384 and Ed25519 from `dabaoski-crypto-svc`. Experimental FIPS 204
signing runs in a separate `dabaoski-pqc-svc` process. This crate supplies
both implementations and the host-testable message codecs.

## 1. ES384 (NIST P-384 / SHA-384) via Upstream `google/OpenSK` (PR #850)

Yes — **ES384** in COSE/WebAuthn (algorithm ID `-35`) is **ECDSA over NIST P-384 (`secp384r1`) with SHA-384**.

In upstream `google/OpenSK` (`develop`, rev `7d889497`, including merged PR `#850` ES384 and PR `#854` unbounded CBOR credential ID v2):
- `opensk` enables `es384` by default (`default = ["config_command", "ctap1", "es384"]`).
- When built with `software_crypto` (`p256 = "0.14"`, `p384 = "0.14"`, `sha2 = "0.11"`, `hmac = "0.13"`, `hkdf = "0.13"`, `aes = "0.9"`, `cbc = "0.2"`), OpenSK provides `opensk::api::crypto::software_crypto::SoftwareCrypto`, which already implements:
  - **ES256** (`P-256` + `SHA-256`, COSE alg `-7`)
  - **ES384** (`P-384` + `SHA-384`, COSE alg `-35`, `EC_P384_FIELD_SIZE = 48`)
  - **EdDSA / Ed25519** (optional `software_crypto_ed25519` feature, COSE alg `-8`)
  - **ECDH P-256** (for CTAP2 PIN/UV Auth Protocol v1/v2)
  - **AES-256-CBC**, **SHA-256**, **HMAC-SHA-256**, **HKDF-SHA-256**

**Initial plan:** Start with `opensk`'s `SoftwareCrypto` (pure RustCrypto, `no_std + alloc`) so we get working ES256 + ES384 + optional Ed25519 immediately without fighting hardware driver quirks, then benchmark P-384 signing latency on Baochip-1x's RISC-V RV32IMAC core.

## 2. Entropy Bridge & Health Checks (`rand_core 0.10` vs. Xous `getrandom 0.2`)

- Upstream `google/OpenSK` (`rev = "7d889497"`) depends on `rand_core = "0.10.1"`. Its `opensk::api::rng::Rng` trait is `rand_core::CryptoRng + rand_core::Rng` (auto-implemented from `TryRng<Error = Infallible> + TryCryptoRng`).
- `xous-core` patches `getrandom = "=0.2.12"` to talk to `_TRNG manager_` (`bao1x-hal-service/src/servers/trng.rs`).
- **Audit of `xous-core@ce9a96e16` Dabao TRNG (`bao1x-hal-service/src/trng/dabao.rs`):**
  - On `board-dabao`, `bao1x_hal_service::trng::Trng` seeds an in-process `ChaCha8Rng` directly from two `xous::create_server_id()` kernel syscalls (32 bytes from the conditioned/whitened hardware ring-oscillator TRNG pool) and re-XORs 32 fresh kernel TRNG bytes every 128 calls — avoiding unnecessary IPC round-trips to `_TRNG manager_` (which on Dabao wraps that exact same `dabao::Trng`, with `HealthStats`/`ErrorStats` left `unimplemented!()`).
  - Calling `Trng::fill_bytes_via_next` uses 64-bit `get_u64()` draws (half the reseed-counter atomic checks of `fill_buf(&mut [u32])`, zero scratch buffer), has **zero dependency on `getrandom 0.2`**, and remains source-compatible with `board-baosec` (where `Trng` transparently uses `_TRNG manager_` IPC blending the avalanche + RO TRNGs).
- **Decoupling & Continuous Health Check Pipeline:**
  1. `DabaoTrngEntropy` (in `dabaoski-ctap-svc`) validates two raw `xous::create_server_id()` kernel TRNG probes at startup (catching a dead/stuck RO-TRNG before `ChaCha8Rng` can mask it) and implements `dabaoski_crypto::EntropySource` over `bao1x_hal_service::trng::Trng::fill_bytes_via_next`.
  2. `dabaoski_crypto::CheckedEntropy<E>` wraps any `EntropySource`, pulls in 32-byte blocks, and enforces a continuous CRNGT health check (rejecting all-`0x00`, all-`0xFF`, or consecutively repeated 32-byte blocks) while serving arbitrary/unaligned fills and scrubbing consumed staging bytes.
  3. `dabaoski_env::rng::EntropyRng<R>` bridges any `EntropySource` (including `CheckedEntropy`) directly to `opensk::api::rng::Rng` (`rand_core 0.10`), keeping `opensk` completely independent of `getrandom 0.2`.

## 3. Baochip-1x Hardware Acceleration (Phase 2)

Baochip-1x includes hardware crypto peripherals (exposed via Xous services/HAL):
- **Hardware AES** (`services/aes` with feature `bao1x`, and `keystore` AES-KWP / AES Oracle): natural fit for `opensk::api::crypto::aes256::Aes256` and at-rest RRAM encryption.
- **Hardware SHA / Curve25519 / TRNG**: investigate Baochip-1x's `engine-25519` / SHA peripherals in `xous-core` once `SoftwareCrypto` baselines are measured.
- Note on `subtle`: `opensk` currently specifies `subtle = { version = "2.2", default-features = false, features = ["nightly"] }`. Check during Milestone 2 whether the Xous Rust toolchain (often stable or a specific version matching `betrusted-io/rust` releases) accepts `subtle/nightly` or whether we need a tiny patch on our `opensk` fork removing `"nightly"` (or using `core_hint_black_box`).

## 4. Post-Quantum Track: FIPS 204 ML-DSA Prototype (`baosk-uyc.1`, `draft-vitap-ml-dsa-webauthn` / RFC 9964)

[`draft-vitap-ml-dsa-webauthn`](https://datatracker.ietf.org/doc/draft-vitap-ml-dsa-webauthn/) and **RFC 9964** (`draft-ietf-cose-dilithium`) specify **NIST FIPS 204 ML-DSA** (`ML-DSA-44` = COSE `-48`, `ML-DSA-65` = COSE `-49`, `ML-DSA-87` = COSE `-50`, COSE key type `AKP` / `kty: 7`, `pub: -1`, `priv: -2`) for WebAuthn/CTAP.

The default [isolated vault](../../services/dabaoski-pqc-svc/src/main.rs)
uses this crate's `pqc-vault` feature, a dedicated wrapping domain and a
256 KiB worker stack. Its [IPC client](../../services/dabaoski-pqc-svc/src/lib.rs)
supports ML-DSA-44 and ML-DSA-65. ML-DSA is not advertised over CTAP.

The measurements in §§4.1–4.3 describe the earlier **in-process prototype**
(`dabaoski-crypto-svc/ml-dsa`). That feature remains off in the standard
image so the classical vault does not need to load the ML-DSA implementation.

### 4.1 Seed-Only Opaque Handles & Single-Page Xous IPC Framing

| Parameter Set | COSE `alg` | Public Key | Signature | FIPS 204 Seed (`xi`) | Wrapped Vault Handle | Fits OpenSK `Persist` (1,023 B) & Cred ID (241 B)? | Xous IPC Pages (`4,096 B`) | CTAPHID Packets (59 B cont.) |
| --- | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: |
| **ES256 (P-256)** | `-7` | 64 B | ~72 B DER | 32 B scalar | **60 B** (`tag=1`) | Yes | 1 page (`2,128 B`) | ~2–4 |
| **ES384 (P-384)** | `-35` | 96 B | ~104 B DER | 48 B scalar | **76 B** (`tag=2`) | Yes | 1 page (`2,128 B`) | ~3–5 |
| **Ed25519 (EdDSA)** | `-8` | 32 B | 64 B raw | 32 B seed | **60 B** (`tag=6`) | Yes | 1 page (`96 B` / `2,128 B`) | ~2–3 |
| **ML-DSA-44** | `-48` | 1,312 B | 2,420 B | **32 B seed** | **60 B** (`tag=4`) | **Yes!** (PK re-derived from seed on demand) | **1 page** (`2,016 B` keygen / `3,373 B` sign) | 42+ (~2.5 KiB) |
| **ML-DSA-65** | `-49` | 1,952 B | 3,309 B | **32 B seed** | **60 B** (`tag=5`) | **Yes!** (PK re-derived from seed on demand) | **1 page** (`2,016 B` keygen / `3,373 B` sign) | 57+ (~3.4 KiB) |
| **ML-DSA-87** | `-50` | 2,592 B | 4,627 B | **32 B seed** | **60 B** (future) | **Yes!** (PK re-derived from seed on demand) | **2 pages** (`4,695 B` sign > `4,096 B`) | 79+ (~4.7 KiB) |

- **Seed-only wrapping (`60 B`):** `CryptoVault` wraps ONLY the 32-byte FIPS 204 seed `xi` under ChaCha20-Poly1305 (`12 B nonce || 32 B ciphertext || 16 B Poly1305 tag = 60 B`) with algorithm-bound AAD (`b"baosk-crypto-key-v1" || [KeyAlgTag]`, where `MlDsa44 = 4`, `MlDsa65 = 5`). Swapping an ML-DSA-44 handle into ML-DSA-65 or an ES256 handle (also 60 B) into ML-DSA immediately fails Poly1305 authentication (`CryptoError::AuthFailed`).
- **Hedged signing & zeroization:** `sign_ml_dsa44` / `sign_ml_dsa65` expand `xi` inside `CryptoVault`, sign using FIPS 204 hedged randomized signing (`ExpandedSigningKey::sign_randomized` fed by `CheckedEntropy` hardware TRNG for fault/side-channel resistance), and zeroize both `seed` and `SigningKey` on drop via `ml-dsa/zeroize` (`sign_ml_dsa*_deterministic` is also provided for reproducible/KAT testing).
- **Single-page Xous IPC for ML-DSA-44 & ML-DSA-65:** `MlDsaKeyGenWire::WIRE_LEN = 2,016 B` and `MlDsaSignWire::WIRE_LEN = 3,373 B` both fit in a **single 4 KiB Xous IPC page** (723 B spare for ML-DSA-65 signatures). Only ML-DSA-87 (`4,627 B` signature) requires 2 pages (`8,192 B`) or chunked transfer.

### 4.2 Empirical RV32IMAC Sizing (`dabaoski-crypto-svc` + 4-Service `apps.uf2`)

Measured on `rustc 1.100.1` (`riscv32imac-unknown-xous-elf`, `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `xous-app-uf2`, hardware SCE ComboHash SHA-2 + `Zkn` AES-256):

| `dabaoski-crypto-svc` Build | Raw ELF | `llvm-size` `text` (`.text`) | `dabaoski-crypto-svc` MiniELF (`IniF`) | 4-ELF `apps.uf2` RRAM | With SLH-DSA Sig (+3,856 B) | Stock Dabao `872.75 KiB` Free Headroom | Delta vs. Baseline |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Baseline ES256/ES384 (`panic = "abort"`) | 402,112 B | 179,990 B (140,588 B) | 180,648 B (176 KiB) | 705,280 B (688.75 KiB) | 709,136 B (692.52 KiB) | **+180.2 KiB** (+184.0 KiB raw) | — |
| **+ Opt-in ML-DSA-44 & ML-DSA-65 (`panic = "abort"`)** | 524,208 B | 224,548 B (178,124 B) | **225,208 B (219 KiB)** | **746,240 B (728.75 KiB)** | **750,096 B (732.52 KiB)** | **+140.2 KiB** (+144.0 KiB raw) | **+43.5 KiB MiniELF / +40.0 KiB RRAM** |
| + Opt-in ML-DSA-44 & ML-DSA-65 (`panic = "unwind"`) | — | 276,312 B | ~277.0 KiB | ~912.75 KiB *(est.)* | ~916.52 KiB *(over)* | *−43.8 KiB (over)* | *Requires `panic = "abort"`* |

**Key takeaway:** **Both ML-DSA-44 AND ML-DSA-65 fit inside stock upstream-signed Dabao's 872.75 KiB `APP_RRAM_LEN` with +140.2 KiB free (including SLH-DSA dual-sig)** under `CARGO_PROFILE_RELEASE_PANIC=abort`! The **+40.0 KiB** RRAM cost of adding full ML-DSA-44 + ML-DSA-65 + Keccak/SHAKE256 is completely offset by the **−40.0 KiB** reclaimed in `baosk-uyc.4` via hardware SCE ComboHash SHA-2.

### 4.3 RV32IMAC Stack-Frame & Heap Analysis

Disassembling `dabaoski-crypto-svc` (`llvm-objdump -d`, `riscv32imac-unknown-xous-elf`) revealed a critical embedded stack hazard and confirmed how `#[inline(never)]` frame separation mitigates it against Xous's **`DEFAULT_STACK_SIZE = 128 KiB`** (`xous-core/kernel/src/arch/riscv/process.rs:17`):

- **Before `#[inline(never)]` separation (hazard caught by disassembly):** LLVM inlined ML-DSA-65 signing scratch buffers into `CryptoVault::dispatch_wire` (`87,376 B` = **85.33 KiB** on every IPC call!) which then called `SigningKey<MlDsa65>::from_seed` (`88,592 B` = **86.52 KiB**) + `Vector<6>` callees (`13,376 B` = **13.06 KiB**) -> **~188 KiB worst-case call stack = immediate stack overflow on Xous's 128 KiB main thread stack!**
- **After `#[inline(never)]` separation (`ml_dsa_expand_seed` and `ml_dsa_sign_expanded_randomized` as non-overlapping sibling frames):**
  - `dabaoski_crypto_svc::main`: **2.58 KiB** (`2,640 B`), `serve_loop`: **0.17 KiB** (`176 B`), `CryptoVault::dispatch_wire`: **2.44 KiB** (`2,496 B`, **−82.89 KiB**!), `ml_dsa_derive_public_key::<MlDsa65>`: **1.98 KiB** (`2,032 B`).
  - **ML-DSA-44 peak frames:** `ml_dsa_expand_seed::<MlDsa44>` = **60.25 KiB** (`61,696 B`), `ml_dsa_sign_expanded_randomized::<MlDsa44>` = **58.50 KiB** (`59,904 B`), max callee `Vector<4>` = **9.06 KiB** (`9,280 B`) -> **~76 KiB worst-case call stack** (fits comfortably in Xous's 128 KiB default stack with ~52 KiB spare; transient heap ~72 KiB via `MaybeBox`).
  - **ML-DSA-65 peak frames:** `ml_dsa_expand_seed::<MlDsa65>` = **86.52 KiB** (`88,592 B`), `ml_dsa_sign_expanded_randomized::<MlDsa65>` = **82.41 KiB** (`84,384 B`), max callee `Vector<6>` = **13.06 KiB** (`13,376 B`) -> **~109 KiB worst-case call stack** (transient heap ~118 KiB via `MaybeBox`, trivial inside Baochip-1x's 2 MiB SRAM). Because `109 KiB` leaves only ~19 KiB before Xous's 128 KiB limit — and `panic_output` (`20 KiB`) / `XousLogger::log` (`16 KiB`) can exceed that margin — **production ML-DSA-65 in `dabaoski-crypto-svc` should spawn `serve_loop` on a dedicated `std::thread::Builder::new().stack_size(256 * 1024)` worker thread** (or upstream `ml-dsa` should construct `A_hat`/`ExpandedSigningKey` directly into heap-allocated boxes).

### 4.4 CTAP2 / OpenSK Integration Gaps (Next Steps Once CTAP Standardizes ML-DSA)

1. **COSE `AKP` (`kty: 7`) encoding in `opensk`:** Add `CoseKey::Akp` (`1: 7`, `3: -48/-49/-50`, `-1: bstr(pk)`) to `opensk`'s COSE key serializer/deserializer per RFC 9964 and `draft-vitap-ml-dsa-webauthn`.
2. **`opensk::api::crypto::Crypto` trait extension:** Add associated `MlDsa44` / `MlDsa65` key types following `google/OpenSK`'s `Ecdsa384` seam (PR `#850`), where `SecretKey::export()` stores the **60-byte wrapped seed handle** inside OpenSK's existing `241 B` v1 credential ID (or unbounded v2 credential ID from PR `#854`) and `1,023 B` `Persist` value budget (never persisting the 1,312–1,952 B public key or 2,560–4,032 B expanded key).
3. **CTAP2 message buffer sizing (`Customization::max_msg_size()`):** Raise `max_msg_size` to **`>= 4096 B`** (currently `1024–2048 B` for ES256/ES384) and verify CTAPHID TX/RX buffer sizing in `dabaoski-env` / `opensk` so 2,420 B (`GetAssertion` ML-DSA-44, 42+ packets) and 3,309 B (`GetAssertion` ML-DSA-65, 57+ packets) responses transmit without truncation.
4. **Xous IPC & stack sizing:** ML-DSA-44 and ML-DSA-65 already work over single-page (`4,096 B`) Xous IPC (`MlDsaKeyGenWire` / `MlDsaSignWire`). Adding ML-DSA-87 (`4,627 B` signature) later would require a 2-page (`8,192 B`) `xous_ipc::Buffer` or two-chunk transfer; enabling ML-DSA-65 in production `dabaoski-crypto-svc` should run `serve_loop` on a 256 KiB stack thread.

## 5. Ed25519 / COSE `-8` (OpenSSH `ed25519-sk`)

All three builder recipes enable `dabaoski-ctap-svc/ed25519`. The feature
propagates to `dabaoski-env` and `dabaoski-crypto-svc`, so the protocol
and signing backend agree. The standalone library feature remains optional.

- **Seed-only 60-byte opaque handles (`KeyAlgTag::Ed25519 = 6`):** `CryptoVault` wraps ONLY the 32-byte RFC 8032 Ed25519 seed (`12 B nonce || 32 B seed || 16 B Poly1305 tag = 60 B`) under `b"baosk-crypto-key-v1\x06"` AAD, preventing cross-algorithm confusion with ES256 (`tag=1`), ECDH (`tag=3`), or ML-DSA (`tag=4/5`) handles of identical 60 B length. Unwrapped seeds and expanded `ed25519_compact::KeyPair` secret bytes are scrubbed immediately on drop (`Zeroizing` + `ZeroizingEd25519KeyPair`).
- **Process isolation & zero `ed25519-compact` in `dabaoski-ctap-svc`:** `DelegatedCrypto` implements `opensk::api::crypto::ec_signing::Ed25519` exclusively over single-page Xous IPC (`Ed25519KeyGenWire` = `96 B`, `SignWire` = `2,128 B`; opcodes `GenerateEd25519 = 17`, `SignEd25519 = 18`, `Ed25519PublicKey = 19`). `dabaoski-ctap-svc` links **0 `ed25519_compact` symbols** (only `+1.45 KiB` MiniELF for OpenSK COSE `-8`/OKP + `Ed25519KeyGenWire`).
- **Measured RV32IMAC footprint (`rustc 1.100.1`, `CARGO_PROFILE_RELEASE_PANIC=abort`, 4-service Dabao build with BIO captouch/WS2812):**
  - Baseline (`ES256 + ES384`, 0 `ed25519` symbols across all 4 services): `dabaoski-crypto-svc` MiniELF `180,648 B` (`176 KiB`), `dabaoski-ctap-svc` MiniELF `287,920 B` (`281 KiB`), 4-ELF `apps.uf2` RRAM = `733,952 B` (`716.75 KiB`; `+152.2 KiB` free with SLH-DSA sig).
  - With opt-in `ed25519` (`ed25519-compact 1.0.16`, zero transitive deps): `dabaoski-crypto-svc` MiniELF `239,128 B` (`233 KiB`, **+58,480 B / +57.1 KiB**), `dabaoski-ctap-svc` MiniELF `289,400 B` (`282 KiB`, **+1,480 B / +1.45 KiB**), 4-ELF `apps.uf2` RRAM = `791,296 B` (`772.75 KiB`, **+56.0 KiB RRAM**; **+96.2 KiB free** with SLH-DSA sig inside stock Dabao `872.75 KiB` `APP_RRAM_LEN`).
  - **Future optimization note:** `llvm-nm` shows ~18 KiB of `ed25519-compact`'s RV32IMAC footprint is unrolled 64-bit software SHA-512 (`ed25519_compact::sha512::{State::blocks, W::G}`), plus ~37 KiB for Edwards25519/Field25519 arithmetic. A future `HwSha512`-backed RFC 8032 signer (reusing `dabaoski-xous-sha2`'s SCE ComboHash SHA-512) or Baochip-1x `engine-25519` hardware offload could reclaim ~18–45 KiB if co-deployed with ML-DSA.
