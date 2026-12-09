# `baosk-crypto` — Cryptography, Entropy & Post-Quantum Roadmap

`baosk-crypto` bridges OpenSK's cryptographic traits (`opensk::api::crypto::Crypto` and `opensk::api::rng::Rng`) to Dabao's hardware TRNG, software RustCrypto implementations (including **ES384 / P-384** from `djmdjm/OpenSK@es384`), optional Baochip hardware accelerators, and a future post-quantum **ML-DSA** track.

## 1. ES384 (NIST P-384 / SHA-384) via `djmdjm/OpenSK@es384`

Yes — **ES384** in COSE/WebAuthn (algorithm ID `-35`) is **ECDSA over NIST P-384 (`secp384r1`) with SHA-384**.

In our local checkout `~/archive/google/OpenSK` (`djmdjm/es384`, commit `46a7593`):
- `opensk` enables `es384` by default (`default = ["config_command", "ctap1", "es384"]`).
- When built with `software_crypto` (`p256 = "0.14"`, `p384 = "0.14"`, `sha2 = "0.11"`, `hmac = "0.13"`, `hkdf = "0.13"`, `aes = "0.9"`, `cbc = "0.2"`), OpenSK provides `opensk::api::crypto::software_crypto::SoftwareCrypto`, which already implements:
  - **ES256** (`P-256` + `SHA-256`, COSE alg `-7`)
  - **ES384** (`P-384` + `SHA-384`, COSE alg `-35`, `EC_P384_FIELD_SIZE = 48`)
  - **EdDSA / Ed25519** (optional `software_crypto_ed25519` feature, COSE alg `-8`)
  - **ECDH P-256** (for CTAP2 PIN/UV Auth Protocol v1/v2)
  - **AES-256-CBC**, **SHA-256**, **HMAC-SHA-256**, **HKDF-SHA-256**

**Initial plan:** Start with `opensk`'s `SoftwareCrypto` (pure RustCrypto, `no_std + alloc`) so we get working ES256 + ES384 + optional Ed25519 immediately without fighting hardware driver quirks, then benchmark P-384 signing latency on Baochip-1x's RISC-V RV32IMAC core.

## 2. Entropy Bridge & Health Checks (`rand_core 0.10` vs. Xous `getrandom 0.2`)

- `djmdjm/OpenSK@es384` depends on `rand_core = "0.10.1"`. Its `opensk::api::rng::Rng` trait is `rand_core::CryptoRng + rand_core::Rng` (auto-implemented from `TryRng<Error = Infallible> + TryCryptoRng`).
- `xous-core` patches `getrandom = "=0.2.12"` to talk to `_TRNG manager_` (`bao1x-hal-service/src/servers/trng.rs`).
- **Audit of `xous-core@ce9a96e16` Dabao TRNG (`bao1x-hal-service/src/trng/dabao.rs`):**
  - On `board-dabao`, `bao1x_hal_service::trng::Trng` seeds an in-process `ChaCha8Rng` directly from two `xous::create_server_id()` kernel syscalls (32 bytes from the conditioned/whitened hardware ring-oscillator TRNG pool) and re-XORs 32 fresh kernel TRNG bytes every 128 calls — avoiding unnecessary IPC round-trips to `_TRNG manager_` (which on Dabao wraps that exact same `dabao::Trng`, with `HealthStats`/`ErrorStats` left `unimplemented!()`).
  - Calling `Trng::fill_bytes_via_next` uses 64-bit `get_u64()` draws (half the reseed-counter atomic checks of `fill_buf(&mut [u32])`, zero scratch buffer), has **zero dependency on `getrandom 0.2`**, and remains source-compatible with `board-baosec` (where `Trng` transparently uses `_TRNG manager_` IPC blending the avalanche + RO TRNGs).
- **Decoupling & Continuous Health Check Pipeline:**
  1. `DabaoTrngEntropy` (in `baosk-ctap-svc`) validates two raw `xous::create_server_id()` kernel TRNG probes at startup (catching a dead/stuck RO-TRNG before `ChaCha8Rng` can mask it) and implements `baosk_crypto::EntropySource` over `bao1x_hal_service::trng::Trng::fill_bytes_via_next`.
  2. `baosk_crypto::CheckedEntropy<E>` wraps any `EntropySource`, pulls in 32-byte blocks, and enforces a continuous CRNGT health check (rejecting all-`0x00`, all-`0xFF`, or consecutively repeated 32-byte blocks) while serving arbitrary/unaligned fills and scrubbing consumed staging bytes.
  3. `baosk_env::rng::EntropyRng<R>` bridges any `EntropySource` (including `CheckedEntropy`) directly to `opensk::api::rng::Rng` (`rand_core 0.10`), keeping `opensk` completely independent of `getrandom 0.2`.

## 3. Baochip-1x Hardware Acceleration (Phase 2)

Baochip-1x includes hardware crypto peripherals (exposed via Xous services/HAL):
- **Hardware AES** (`services/aes` with feature `bao1x`, and `keystore` AES-KWP / AES Oracle): natural fit for `opensk::api::crypto::aes256::Aes256` and at-rest RRAM encryption.
- **Hardware SHA / Curve25519 / TRNG**: investigate Baochip-1x's `engine-25519` / SHA peripherals in `xous-core` once `SoftwareCrypto` baselines are measured.
- Note on `subtle`: `opensk` currently specifies `subtle = { version = "2.2", default-features = false, features = ["nightly"] }`. Check during Milestone 2 whether the Xous Rust toolchain (often stable or a specific version matching `betrusted-io/rust` releases) accepts `subtle/nightly` or whether we need a tiny patch on our `opensk` fork removing `"nightly"` (or using `core_hint_black_box`).

## 4. Future Post-Quantum Track: ML-DSA (`draft-vitap-ml-dsa-webauthn`)

[`draft-vitap-ml-dsa-webauthn`](https://datatracker.ietf.org/doc/draft-vitap-ml-dsa-webauthn/) specifies **FIPS 204 ML-DSA** (ML-DSA-44 / ML-DSA-65 / ML-DSA-87) for WebAuthn/CTAP. Supporting ML-DSA on Dabao has real embedded constraints we should design around early (captured as constants/tests in `src/pqc.rs`):

| Parameter Set | Public Key | Signature | Seed (Private Key) | Fit in OpenSK 1023 B `Persist` Value? | CTAPHID Packets (59 B cont.) |
| --- | --- | --- | --- | --- | --- |
| **ES256 (P-256)** | 64 B | ~72 B DER | 32 B | Trivial (~241 B wrapped ID) | ~2-4 packets |
| **ES384 (P-384)** | 96 B | ~104 B DER | 48 B | Easy | ~3-5 packets |
| **ML-DSA-44** | 1,312 B | 2,420 B | 32 B seed | **Seed fits (32 B)!** Public key (1,312 B) exceeds 1,023 B if stored raw, so derive PK from 32 B seed on demand or shard! | ~42+ packets (~2.5 KiB response) |
| **ML-DSA-65** | 1,952 B | 3,309 B | 32 B seed | **Seed fits (32 B)!** | ~57+ packets (~3.4 KiB response) |

Key architectural takeaways for ML-DSA readiness:
1. **Store the 32-byte FIPS 204 seed (`xi`), NOT the expanded secret key (2.5-4 KiB).** That keeps RRAM storage tiny and fits inside OpenSK's `CBOR_CREDENTIAL_ID_SIZE` / 1023-byte `Persist` limit!
2. **Check `Customization::max_msg_size()` and CTAPHID buffer sizes:** A `MakeCredential` or `GetAssertion` response carrying an ML-DSA-44/65 public key or signature requires `max_msg_size >= 4096` bytes (standard OpenSK default is ~1024-2048 B) and heap headroom for keygen/signing stack frames (note RISC-V stack size in Xous threads!).
3. **Crypto trait extension:** OpenSK's `Crypto` trait will need a new associated type (e.g. `MlDsa44` / `MlDsa65`, following the exact pattern `djmdjm/es384` used to add `Ecdsa384`).
