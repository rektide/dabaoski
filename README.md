# le-baoski — Multi-Service OpenSK CTAP2 Authenticator for Dabao (Baochip-1x / Xous)

`le-baoski` (Baochip-1x + OpenSK, with a quiet nod to *The Big Lebowski* — a hardware key that really ties the stack together) is a multi-crate, **Xous-native multi-service** Rust repository for building a modern **FIDO2 / CTAP 2.1 + 2.2** hardware authenticator on the **Dabao (Baochip-1x)** embedded board running **Xous**. It combines [`opensk`](https://github.com/google/OpenSK) (**ES256 + ES384** via merged PR #850 and opt-in **Ed25519 / `ed25519-sk`**), a **44 KiB encrypted RRAM/ReRAM** KV store, hardware **RISC-V `Zkn` AES + SCE ComboHash SHA-2** offload, opt-in **CTAP 2.2** extensions, and experimental post-quantum **ML-DSA** (`draft-vitap-ml-dsa-webauthn`). Internal Rust crates, Xous service ELFs, XousNames, and keystore domain identifiers retain the compact `baosk-*` prefix for wire and flashed-silicon stability.

## Wait — Why Did the Xous Code Look Like CTAP1?

- `usb-bao1x` names its raw 64-byte HID methods `u2f_wait_incoming()`, `u2f_wait_incoming_timeout()`, and `u2f_send()`.
- `apps-dabao/dabao-console/src/ctap.rs` only handles CTAPHID `INIT` (`0x86`) and `PING` (`0x81`).

Those names are historical from U2F/CTAP1, and `ctap.rs` is just a transport smoke test. **CTAP2 (FIDO2) rides over the exact same 64-byte USB HID FIDO Usage Page (`0xF1D0`) pipe**, carrying CBOR inside CTAPHID `CBOR` (`0x90`) frames. `opensk` (`libraries/opensk` from upstream `google/OpenSK`, with merged ES384 PR #850) is a **full CTAP2.1 authenticator** (`MakeCredential`, `GetAssertion`, `GetInfo`, `ClientPIN` v1/v2, `CredentialManagement`, `AuthenticatorConfig`, `LargeBlobs`, `Reset`, ES256 + **ES384 (P-384)** + optional Ed25519), with legacy CTAP1 gated behind its `ctap1` feature.

## Xous-Native Multi-Service Architecture

Rather than putting everything into one monolithic binary, `le-baoski` separates **host-testable core libraries & IPC APIs (`crates/`)** from **isolated Xous microkernel services (`services/`)** following the `xous-core/services/*` (`lib.rs` client + `main.rs` server) pattern:

```
le-baoski/
├── Cargo.toml                      # Host-testable library workspace (`cargo test` on x86_64)
├── crates/                         # Pure Rust libraries + Xous IPC API contracts
│   ├── baosk-store/                # RRAM 32B slot geometry, SlotBackend, RramPageStorage, EncryptedPersist
│   ├── baosk-usb/                  # 64B FidoTransport trait, CTAPHID bring-up responder, usb-bao1x notes
│   ├── baosk-crypto/               # Opaque 60/76 B handle vault, TRNG CRNGT, ES256/ES384/Ed25519/ML-DSA
│   ├── baosk-presence/             # UserPresence / Wink traits + event-driven Xous SID callback API
│   ├── baosk-ctap22/               # Isolated CTAP 2.2 extensions (hmac-secret-mc, pinComplexity, SPC)
│   ├── baosk-vendor/               # RFC 4122 AAGUID, batch attestation, vendor commands 0x40..0x42
│   └── baosk-env/                  # OpenSK `Env` adapter composing service clients (or host mocks)
└── services/                       # Dedicated Xous services workspace (riscv32imac-unknown-xous-elf)
    ├── Cargo.toml                  # Shared Xous `[patch.crates-io]` & `opt-level = "z"` release profile
    ├── baosk-xous-{trng,keystore,sha2}/  # Shared hardware root-of-trust, ParBlock KDF, ComboHash MMIO
    ├── baosk-store-svc/            # Xous service owning RRAM slots 128..1536 + wrapping key (max_conns=1)
    ├── baosk-presence-svc/         # Xous service owning BIO captouch/WS2812 or GPIO button/LED (max_conns=1)
    ├── baosk-crypto-svc/           # Isolated vault owning Zkn AES, ComboHash SHA-2, opaque handles (max_conns=1)
    └── baosk-ctap-svc/             # Untrusted USB HID + OpenSK Ctap<BaoskEnv> (0 crypto symbols)
```

### Component & Operational Guides

- [`docs/HANDS_ON_ASSESSMENT.md`](docs/HANDS_ON_ASSESSMENT.md) — **`baosk-monitor` Reference & Live Dabao Assessment Playbook** (how USB signalling & wire codecs work, step-by-step walkthrough from flashing → `PB12` captouch tuning → making/using a FIDO2 key across reboot, observability ideation, and next-horizon roadmap).
- [`docs/DAILY_DRIVER_FIDO2.md`](docs/DAILY_DRIVER_FIDO2.md) — **Canonical Daily-Driver Linux FIDO2 Guide** (Recipe B+ build/flash, udev, OpenSSH `ecdsa384-sk`/`ed25519-sk`/`ecdsa-sk`, `pam-u2f`, and `systemd-cryptenroll` LUKS2 with `hmac-secret` + Dabao `bootwait disable`).
- [`docs/OPENSSH_ES384_SK.md`](docs/OPENSSH_ES384_SK.md) — **OpenSSH ES384 (`ecdsa384-sk` / `sk-ecdsa-sha2-nistp384@openssh.com`) Guide** (OpenSSH 10.7+ / `openssh-portable` `master` + `libfido2 >= 1.12` usage with `le-baoski` on Dabao, side-by-side build recipe for `<= 10.6p2`, and mixed-fleet fallback).
- [`docs/SIZE_OPTIMIZATION.md`](docs/SIZE_OPTIMIZATION.md) — **Canonical Size-Optimization Knowledge Base** (per-service vs. single-service vs. global RV32IMAC levers, revised 7-topology Xous calculus under the 44 KiB / 16 KiB `std` floor, and audit playbook).
- [`docs/LIBSTD_ABORT_EXPERIMENT.md`](docs/LIBSTD_ABORT_EXPERIMENT.md) — **Reclaiming Prebuilt `libstd` Unwind Bloat** (offline `-Z build-std=std,panic_abort` experiments reclaiming **−220 KiB** C2 / **−380 KiB** C3 across all 4 services with 100% stock `xous.uf2` ABI parity).
- [`docs/FEATURES.md`](docs/FEATURES.md) — **Mix-and-match Feature & Subfeature Catalog** (BIO/GPIO/dev presence, HW ComboHash vs. `software-sha2`, Ed25519, ML-DSA, CTAP 2.1 policies, `large-blobs-2k/4k`, CTAP 2.2, attestation & vendor commands, and ready-to-paste build recipes).
- [`docs/XOUS_ARCHITECTURE.md`](docs/XOUS_ARCHITECTURE.md) — **Xous microkernel architecture**, trust boundaries, `max_conns = Some(1)` sealing, upstream-signed OS trade-offs, event-driven SID multiplexing, and opaque-handle `baosk-crypto-svc` design.
- [`docs/XOUS_PACKAGING_ANALYSIS.md`](docs/XOUS_PACKAGING_ANALYSIS.md) — **Xous packaging & multi-service size-tradeoff analysis** (measured RV32IMAC per-ELF `std` vs. `#![no_std]` floors, loader/multicall/`CreateProcess`/`IniF` XIP verification, 7-topology tradeoff matrix, and cross-cutting USB signalling placement inside Dabao's 872.75 KiB RRAM budget).
- [`docs/BUILD_AND_FLASH.md`](docs/BUILD_AND_FLASH.md) — **End-to-end build, packaging, flashing, udev, serial console, CTAPHID verification, and 872 KiB RRAM budget runbook** (verified with Rust `1.100.1` + `xous-core@ce9a96e16`).
- [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md) — **Repeatable 3-tier development, host emulation, timing, and Dabao HIL workflow** (using [`scripts/dabao_flash.py`](scripts/dabao_flash.py) and [`scripts/ctap_verify.py`](scripts/ctap_verify.py)).
- [`docs/UPSTREAM_ISSUES.md`](docs/UPSTREAM_ISSUES.md) — **Upstream `xous-core` / `xous-tools` / `xous-ipc` Issues & Candidate Fixes** (multi-ELF `xous-app-uf2` `-0x1000` bug, `u2f_wait_incoming_timeout` inversion, `keystore` `SingleBlock` bug, Dabao TRNG CRNGT, `xous_ipc::Buffer::new`, and Dabao HIL ergonomics).
- [`services/README.md`](services/README.md) — Process topology, XousNames `max_conns = Some(1)` capability isolation, multi-ELF `xous-app-uf2` packaging, and Dabao's 872 KiB `APP_RRAM_LEN` budget.
- [`crates/baosk-store/README.md`](crates/baosk-store/README.md) — Dabao has no PDDB/SPI flash; covers 32-byte RRAM slots (`128..1536`, 44 KiB avoiding BIO `0..123`), `wasefire-store` vs. RRAM-native log, and encryption over `PartitionAccess::Open`.
- [`crates/baosk-usb/README.md`](crates/baosk-usb/README.md) — `usb-bao1x` FIDO HID vs. HAL/baremetal layers, PID binding, and testing `u2f_wait_incoming_timeout`.
- [`crates/baosk-crypto/README.md`](crates/baosk-crypto/README.md) — upstream `google/OpenSK` ES384 (P-384), bypassing `getrandom 0.2` vs. `rand_core 0.10` via direct `_TRNG manager_` IPC, HW AES offload, and ML-DSA (`draft-vitap-ml-dsa-webauthn`) sizing.
- [`crates/baosk-presence/README.md`](crates/baosk-presence/README.md) — Isolating physical button/BIO captouch & WS2812 wink LED in `baosk-presence-svc`.
- [`crates/baosk-env/README.md`](crates/baosk-env/README.md) — Mapping every `opensk::env::Env` trait to Xous service clients, `sk-cbor` vs. `cbor4ii`, and OpenSK's synchronous UP thread model.

## Quick Start

### 1. Run Host Library Tests (No Xous Toolchain Needed)

```bash
cargo test --workspace
```

### 2. Build & Package All Three Xous Services (`apps.uf2`)

`xous-app-uf2` supports multiple `--elf` flags, bundling all three isolated Xous services into a single detached `apps.uf2`. See [`docs/BUILD_AND_FLASH.md`](docs/BUILD_AND_FLASH.md) for the complete toolchain, flashing, udev, and verification guide:

```bash
# One-time setup (services/rust-toolchain.toml pins 1.100.1)
rustup toolchain install 1.100.1
rustup target add --toolchain 1.100.1 riscv32imac-unknown-none-elf
cargo +1.100.1 install xous-tools

# Build all 3 Xous service ELFs — full OpenSK CTAP2.1 + ES256 + ES384
# (drop `--no-default-features` and add `baosk-ctap-svc/ctap-bringup` for M1 INIT/PING bring-up)
cargo +1.100.1 build \
  --manifest-path services/Cargo.toml \
  --release \
  --target riscv32imac-unknown-xous-elf \
  --no-default-features \
  --features baosk-ctap-svc/bao1x,baosk-ctap-svc/board-dabao,baosk-store-svc/board-dabao,baosk-presence-svc/board-dabao

# Bundle all 3 ELFs into apps.uf2
xous-app-uf2 \
  --elf services/target/riscv32imac-unknown-xous-elf/release/baosk-store-svc \
  --elf services/target/riscv32imac-unknown-xous-elf/release/baosk-presence-svc \
  --elf services/target/riscv32imac-unknown-xous-elf/release/baosk-ctap-svc
```

> **ABI Matching:** The `loader.uf2` and `xous.uf2` on your Dabao must match the `xous-core` revision pinned in [`services/Cargo.toml`](services/Cargo.toml) (`ce9a96e16`). Flashing developer firmware erases factory-provisioned secrets.

## Development Roadmap (Tracked in Beads: `baosk`)

Run `bd list` or `bd ready` to inspect the active epics and tasks:
1. **M1 (`baosk-ugy`) — Toolchain, Multi-Service Packaging & USB CTAPHID Bring-up**
2. **M2 (`baosk-dtd`) — OpenSK `es384` Cross-Compilation & In-Memory `BaoskEnv`**
3. **M3 (`baosk-llj`) — `baosk-store-svc` RRAM Persistent KV Store & At-Rest Encryption**
4. **M4 (`baosk-xqj`) — Hardware TRNG, `baosk-presence-svc` (Button/BIO + Wink) & Reset Reason**
5. **M5 (`baosk-uyc`) — Hardening, HW Crypto Offload, Optional `baosk-crypto-svc` & ML-DSA**
