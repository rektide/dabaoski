# Dabaoski — Multi-Service FIDO2 / CTAP2.2 / Post-Quantum Security Key for Baochip Dabao

**Dabaoski** (*Dabao* + *The Big Lebowski* — *a hardware key that really ties the stack together*) turns a **$9.50 open-hardware, IRIS-inspectable 22nm [Baochip Dabao](https://baochip.com)** running the pure-Rust **[Xous](https://github.com/betrusted-io/xous-core)** microkernel into a **modern, hardware-accelerated, MMU-isolated FIDO2 / CTAP 2.1 + 2.2 security key** — fitting **up to 8 isolated Xous services** inside stock upstream-signed Dabao firmware with hundreds of KiB to spare.

*(Internal Rust crates, Xous ELFs, XousNames, and keystore domain identifiers retain the compact `baosk-*` / `dabao-*` prefixes for wire and flashed-silicon stability.)*

---

## Why Dabaoski? (Verified on Dabao Silicon)

- **8 MMU-Isolated Xous Services on Stock `xous.uf2` (`565 KiB` / `+307 KiB` Free):** Rebuilding Rust's upstream Tier-3 Xous `libstd` with `-Z build-std=std,panic_abort -Z panic-immediate-abort` (**C3**) collapsed the minimal `std` Xous service floor from `84 KiB` → **`16 KiB`** (`−380 KiB` reclaimed on 4 ELFs: **`352–365 KiB`** total!). Even our full **8-service Option 3 + PQC** stack boots live on stock upstream-signed Dabao (`872.75 KiB` `APP_RRAM_LEN`) at **`565 KiB`** — isolating untrusted USB HID framing (`27 KiB`), OpenSK CBOR, classical ECC crypto, experimental post-quantum ML-DSA (`71 KiB`), encrypted RRAM storage, physical touch presence, serial telemetry (`26 KiB`), and visual feedback (`19 KiB`) in separate hardware MMU address spaces.
- **Native OpenSSH `ecdsa384-sk` (ES384 / NIST P-384) + `ed25519-sk` + `ecdsa-sk`:** Built on latest upstream **[`google/OpenSK`](https://github.com/google/OpenSK)** (`7d889497`, merged PR #850 ES384 + PR #854 unbounded CBOR credential ID v2). ES384 (`COSE -35`) is **ON by default in every recipe**, ready for OpenSSH's native `-t ecdsa384-sk` (`sk-ecdsa-sha2-nistp384@openssh.com`), alongside opt-in `ed25519-sk`, `pam-u2f` (`sudo`/login), `systemd-cryptenroll` (LUKS2 disk unlock via `hmac-secret`), and browser WebAuthn passkeys.
- **Real Silicon Crypto Offload — Zero Key Exposure:** `baosk-ctap-svc` links **0** `p256`/`p384`/`ed25519`/`ml-dsa`/`aes` symbols. Private keys stay sealed inside `baosk-crypto-svc` (and `baosk-pqc-svc`) as ChaCha20-Poly1305 AEAD opaque handles wrapped via Baochip-1x's chip-bound `ParBlock` KDF, accelerated by **hardware SCE ComboHash SHA-256/384** (`−41.6 KiB`, `0` software `sha2` symbols), **112 RISC-V `Zkn` `aes32*` instructions**, and hardware TRNG with continuous FIPS-style CRNGT.
- **Experimental Post-Quantum ML-DSA (`FIPS 204`):** Quarantined **ML-DSA-44 & ML-DSA-65** (`draft-vitap-ml-dsa-webauthn`) inside its own isolated `baosk-pqc-svc` (`256 KiB` stack, `"baosk-pqc-v1"` keystore domain, 60-byte seed-only handles).
- **Zero-Component Bare-Board UX (`PB12` BIO Captouch + USB Virtual-LED):** A bare Dabao has no onboard LED and no user-readable buttons (`RESET` → `RUN`, `PROG` → USB mux). Dabaoski uses Baochip-1x's 700 MHz quad-core **BIO coprocessor** for **SE-corner `PB12` + `GND` capacitive touch** with zero external components, paired with a zero-cost-when-off USB CDC-ACM signalling & tuning stack (**Postcard+COBS**, **Symmetric KV**, or **JSONL**, compile-time level ceilings + runtime dial, and our host **`baosk-monitor`** CLI + Scroll Lock virtual-LED blinker) — plus drop-in support for breadboard `PB1`/`PB5` WS2812 RGB or GPIO button/LED.
- **Full CTAP 2.1 + Opt-In CTAP 2.2 & Vendor Commands:** `MakeCredential`, `GetAssertion`, `ClientPIN` v1/v2, `CredentialManagement`, `AuthenticatorConfig`, `hmac-secret`, `credProtect`, `minPinLength`, `credBlob`, encrypted `largeBlobs` (2–4 KiB shards), CTAP 2.2 (`hmac-secret-mc` single-touch PRF, `pinComplexity`, `thirdPartyPayment` SPC), vendor telemetry (`0x40`), lock-once batch attestation provisioning (`0x41`), and domain-separated raw signing (`0x42`).
- **Measured Live Silicon Numbers (Dabao `X6PKYD`):** `2.4 ms` `CTAPHID_INIT`, `3.9 ms` `CTAPHID_PING`, `2–4 ms` Postcard+COBS RPC RTT, `2.3 s` (4-ELF C3) / `6.6 s` (8-ELF C3) single-USB-C flashing over `boot1`, and **0 bytes / 0 symbols** for every disabled optional feature.
- **Post-Launch Opt-In Frontiers Already Built:** One-flag **`--keysize`** expanding encrypted RRAM storage **6.15×** (`44 KiB` → **`256 KiB`**, ~1,330 ES384 RKs, `+24 B` code delta, fail-closed on stock `xous.uf2`), **USB CCID + NIST SP 800-73 ECC P-256/P-384 PIV smartcard** (`crates/baosk-piv` + `services/baosk-piv-svc` on its own isolated second 256 KiB RRAM bank), and **10+ documented upstream `xous-core` / `betrusted-io/rust` fixes** (`UP-1..UP-10`).

---

## Resource Map (Start Here)

### User & Hands-On Guides
- **[`docs/WALKTHROUGH.md`](docs/WALKTHROUGH.md)** — **Start here!** Complete `baosk-monitor` reference + step-by-step live walkthrough (C3 build/flash → `PB12` captouch tuning → live OpenSSH `ecdsa384-sk` sign/verify & reboot persistence → launch image decision matrix).
- **[`docs/SETTINGS.md`](docs/SETTINGS.md)** — **Device Settings & Desktop App Technical Spec:** User guide for live `PB12` touch sensitivity/debounce & blink tuning + complete 32-byte A/B RRAM (`slots 124/125`) & Postcard/JSONL/KV protocol spec for desktop app integration.
- **[`docs/DAILY_DRIVER_FIDO2.md`](docs/DAILY_DRIVER_FIDO2.md)** — **Canonical Linux Daily-Driver Guide:** Recipe B+ production build, udev, OpenSSH (`ecdsa384-sk`/`ed25519-sk`/`ecdsa-sk`), `pam-u2f` (`sudo`/login/lockscreen), and `systemd-cryptenroll` LUKS2 disk unlock (including Dabao `bootwait disable`).
- **[`docs/OPENSSH_ES384_SK.md`](docs/OPENSSH_ES384_SK.md)** — **OpenSSH ES384 (`ecdsa384-sk`) Deep Dive:** Native OpenSSH 10.7+ / `openssh-portable` `master` + `libfido2 >= 1.12` usage with Dabaoski, localhost `ssh-keygen -Y sign/verify`, side-by-side build recipe for `<= 10.6p2`, and mixed-fleet fallback.
- **[`docs/FEATURES.md`](docs/FEATURES.md)** — **Mix-and-Match Feature & Subfeature Catalog:** Every compile-time flag, exact RV32IMAC byte cost, wire-codec comparison, `--keysize`, PIV, and ready-to-paste build recipes.
- **[`docs/PIV_SMARTCARD.md`](docs/PIV_SMARTCARD.md)** — **Opt-In ECC PIV Smartcard Guide (Post-Launch Track):** PIV vs. USB CCID layering, P-256/P-384 slots `9A`/`9B`/`9C`/`9D`/`9E`, dedicated second 256 KiB RRAM bank, OpenSC/`yubico-piv-tool`/`ssh -I`/`age` usage.

### Architecture, Sizing & Engineering Deep Dives
- **[`docs/SIZE_OPTIMIZATION.md`](docs/SIZE_OPTIMIZATION.md)** — **Canonical Size-Optimization Hub:** Global (`×N` ELF), per-service, and single-subsystem RV32IMAC levers, live C3 silicon receipt, and revised 7-topology Xous calculus.
- **[`docs/LIBSTD_ABORT_EXPERIMENT.md`](docs/LIBSTD_ABORT_EXPERIMENT.md)** — **Reclaiming `libstd` Unwind Bloat:** Empirical `-Z build-std=std,panic_abort` study (**−220 KiB** C2 / **−380 KiB** C3 across 4 ELFs, 100% stock `xous.uf2` ABI parity).
- **[`docs/XOUS_PACKAGING_ANALYSIS.md`](docs/XOUS_PACKAGING_ANALYSIS.md)** — **Xous Packaging Capstone:** Measured `std` vs. `#![no_std]` (`4 KiB`) floors, `xous-core` loader XIP / single-PID page ownership / `CreateProcess` verification, and cross-cutting signalling placement.
- **[`docs/XOUS_ARCHITECTURE.md`](docs/XOUS_ARCHITECTURE.md)** — **Xous Microkernel Architecture:** Trust boundaries, `max_conns = Some(1)` capability sealing, event-driven SID multiplexing, and opaque-handle vault design.
- **[`design/service-decomposition/option3-report.gem4n.md`](design/service-decomposition/option3-report.gem4n.md)** & **[`proposal0.gem4n.md`](design/service-decomposition/proposal0.gem4n.md)** — **Option 3 (7/8-ELF) Decomposition:** Reusable `dabao-ctl-svc` + `dabao-indicator-svc`, `baosk-hid-svc`, purified `baosk-presence-svc`, isolated `baosk-pqc-svc`, and measured C3/C2 sizes.

### Build, HIL Tooling & Upstream Tracker
- **[`docs/BUILD_AND_FLASH.md`](docs/BUILD_AND_FLASH.md)** — End-to-end toolchain, `emcc` guard, multi-ELF `UP-1` packaging, UF2 flashing, udev, and serial console runbook.
- **[`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md)** — 3-tier host/RV32/HIL loop using [`scripts/build_services.sh`](scripts/build_services.sh), [`scripts/package_apps.sh`](scripts/package_apps.sh), [`scripts/dabao_flash.py`](scripts/dabao_flash.py), and [`scripts/ctap_verify.py`](scripts/ctap_verify.py).
- **[`docs/UPSTREAM_ISSUES.md`](docs/UPSTREAM_ISSUES.md)** — Living tracker of **10 upstream `xous-core` / `xous-tools` / `xous-ipc` issues (`UP-1..UP-10`)** and candidate fixes (including `UP-1` multi-ELF `IniF`, `UP-3` `u2f_wait_incoming_timeout`, `UP-4` `keystore::SingleBlock`, and `UP-10` `SendKeyCode` HID mis-mapping).

### Crate & Service References
- **Host & Shared Libraries (`crates/`):** [`baosk-store`](crates/baosk-store/README.md) · [`baosk-usb`](crates/baosk-usb/README.md) · [`baosk-hid-keepalive`](crates/baosk-hid-keepalive/README.md) · [`baosk-crypto`](crates/baosk-crypto/README.md) · [`baosk-presence`](crates/baosk-presence/README.md) · [`baosk-signal`](crates/baosk-signal/README.md) · [`baosk-monitor`](crates/baosk-monitor/README.md) · [`baosk-ctap22`](crates/baosk-ctap22/README.md) · [`baosk-vendor`](crates/baosk-vendor/README.md) · [`baosk-env`](crates/baosk-env/README.md) · [`baosk-piv`](crates/baosk-piv/README.md)
- **Xous Services (`services/`):** [`services/README.md`](services/README.md) · [`baosk-store-svc`](services/baosk-store-svc/README.md) · [`baosk-presence-svc`](services/baosk-presence-svc/README.md) · [`baosk-ctap-svc`](services/baosk-ctap-svc/README.md) · [`baosk-xous-sha2`](services/baosk-xous-sha2/README.md)

---

## Repository Architecture

```text
dabaoski/
├── Cargo.toml                          # Host-testable workspace (`cargo test --workspace`)
├── scripts/
│   ├── build_services.sh               # C0 / C2 / C3 RV32IMAC builder (--topology 4elf|opt3|opt3-pqc, --keysize)
│   ├── package_apps.sh                 # emcc-safe, align_off-sorted multi-ELF dual-signer + verifier
│   ├── dabao_flash.py                  # Zero-dep USB CDC-ACM UF2 flasher & IniF verifier (~2–6 s flash)
│   └── ctap_verify.py                  # CTAPHID INIT/PING & CTAP2 ES256/ES384 reboot-persistence verifier
├── crates/                             # Pure Rust `#![no_std]` / host-testable core & CLI crates
│   ├── baosk-store/                    # 32 B RRAM slot geometry (44 KiB stock / 256 KiB keysize-256k), AEAD KV
│   ├── baosk-usb/                      # 64 B FidoTransport trait, CTAPHID bring-up, zero-rkyv Xous HID IPC
│   ├── baosk-hid-keepalive/            # Opt-in zero-cost CTAPHID_KEEPALIVE observer & rate-limited emitter
│   ├── baosk-crypto/                   # Opaque 60/76 B handle vault, TRNG CRNGT, ES256/ES384/Ed25519/ML-DSA
│   ├── baosk-presence/                 # CaptouchFilter, DebounceFilter, LedStateMachine, ScrollLockBlinker
│   ├── baosk-signal/                   # Tiered telemetry, BlinkConfig, unified WireCodec (Postcard/KV/JSONL)
│   ├── baosk-monitor/                  # Host CLI: virtual-LED watch, PB12 tuner, blink/wink/reboot, --scroll-lock
│   ├── baosk-ctap22/                   # CTAP 2.2 extensions (hmac-secret-mc, pinComplexity, SPC)
│   ├── baosk-vendor/                   # RFC 4122 AAGUID, batch attestation, vendor 0x40..0x42
│   ├── baosk-env/                      # OpenSK `Env` adapter composing isolated Xous service clients
│   ├── baosk-piv/                      # Opt-in NIST SP 800-73 ECC P-256/P-384 PIV smartcard engine
│   └── dabao-platform-ipc/             # Zero-baosk-* `#![no_std]` scalar IPC contract for reusable Dabao services
└── services/                           # Dedicated Xous services workspace (riscv32imac-unknown-xous-elf)
    ├── dabao-ctl-svc/                  # Reusable USB CDC-ACM Postcard/KV/JSONL telemetry & control bus (26.5 KiB C3)
    ├── dabao-indicator-svc/            # Reusable virtual-LED / WS2812 / GPIO / Scroll Lock multiplexer (19.1 KiB C3)
    ├── baosk-hid-svc/                  # Isolated FIDO HID 64 B endpoint + keepalive observer (27.4 KiB C3)
    ├── baosk-presence-svc/             # Purified physical PB12/GPIO UP gate (0 usb-bao1x in Option 3, 47.6 KiB C3)
    ├── baosk-store-svc/                # Sole encrypted RRAM KV store writer (46.9 KiB C3, max_conns=1)
    ├── baosk-crypto-svc/               # Classical ECC vault: HW ComboHash SHA-2 + Zkn AES + Ed25519 (89–142 KiB C3)
    ├── baosk-pqc-svc/                  # Quarantined FIPS 204 ML-DSA-44/65 vault (71.3 KiB C3, 256 KiB stack)
    ├── baosk-ctap-svc/                 # Untrusted OpenSK CTAP2.1/2.2 CBOR engine (0 key symbols, 161–170 KiB C3)
    ├── baosk-piv-svc/                  # Opt-in isolated ECC PIV smartcard service (155 KiB C3, bank 9728..17920)
    └── baosk-xous-{trng,keystore,sha2}/ # Shared hardware root-of-trust, ParBlock KDF & ComboHash MMIO libs
```

---

## Quick Start

### 1. Run Host Tests & Build `baosk-monitor` (No Xous Toolchain Needed)

```bash
cargo test --workspace
cargo build --release -p baosk-monitor
```

### 2. Build, Package & Flash (C3 Ultra-Small — 4-ELF or Option 3 8-ELF)

```bash
# Build 4-ELF C3 (~353–365 KiB dual-signed, +507 KiB free) or 8-ELF Option 3 + PQC (~505–565 KiB, +307 KiB free):
./scripts/build_services.sh --profile c3 --topology opt3-pqc

# Package, sort by align_off, dual-sign (Ed25519 + SLH-DSA), and offline-verify IniF offsets:
./scripts/package_apps.sh --topology opt3-pqc --out-name apps-opt3

# Flash over USB-C in boot1 (1d50:6196) and boot (~2–6 s):
PORT=$(readlink -f /dev/serial/by-id/usb-Baochip_* | head -n 1)
DABAO_PORT="$PORT" python3 scripts/dabao_flash.py flash .test-agent/hil/apps-opt3.uf2
DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd boot 0.5

# Watch live PB12 captouch & virtual-LED events and test OpenSSH ES384:
./target/release/baosk-monitor --wire postcard level tuning
./target/release/baosk-monitor --wire postcard watch
```

See **[`docs/WALKTHROUGH.md`](docs/WALKTHROUGH.md)** for full expected outputs at every step, or **[`docs/DAILY_DRIVER_FIDO2.md`](docs/DAILY_DRIVER_FIDO2.md)** for production OpenSSH / `pam-u2f` / LUKS setup.

> **ABI Note:** Stock `4elf` and `opt3`/`opt3-pqc` images run directly on stock upstream-signed Dabao `xous.uf2` matching `xous-core@ce9a96e16` (no OS fork required). Optional `--keysize` (256 KiB RRAM) and `baosk-piv-svc/usb-ccid` require a matching custom `xous.uf2` and are OFF by default.

---

## Why Did Xous's USB API Look Like CTAP1?

`usb-bao1x` historically names its 64-byte HID methods `u2f_wait_incoming()` / `u2f_send()`, and stock `dabao-console/src/ctap.rs` only answers `INIT` + `PING`. **CTAP 2.1 / 2.2 (FIDO2) rides over the exact same 64-byte USB HID FIDO Usage Page (`0xF1D0`) pipe**, carrying CBOR inside `CTAPHID_CBOR` (`0x90`) frames. Dabaoski runs full upstream `google/OpenSK` over that pipe (with legacy CTAP1 disabled by default).
