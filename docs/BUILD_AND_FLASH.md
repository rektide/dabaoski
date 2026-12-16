<!--
---
type: Guide
title: Building and flashing Dabaoski
description: Build and package a service set, flash a Dabao and verify USB operation.
resource: /docs/BUILD_AND_FLASH.md
status: active
updated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - { resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI", title: "Separate current eight-service builds from historical hardware measurements" }
  - { resource: /scripts/service_topology.sh, title: "Service sets" }
  - { resource: /scripts/build_services.sh, title: "Firmware build defaults" }
  - { resource: /scripts/package_apps.sh, title: "Packaging workflow" }
---
-->

# Building, Packaging, Flashing, and Verifying `Dabaoski` on Dabao

The standard Dabaoski image packages [eight application services](../README.md#eight-isolated-services)
into one `apps.uf2`. Use the same `--topology` for building and packaging
when selecting a smaller image. The measurements in §4 cover earlier builds.

> **Hardware Safety & Developer Mode Warning**
>
> Flashing a developer-signed Xous image (`loader.uf2` + `xous.uf2`) or detached `apps.uf2` puts Dabao into **developer mode** and **permanently erases factory-provisioned secrets**. Do not flash developer firmware onto a board holding irreplaceable production keys.
>
> **ABI Matching Requirement**
>
> Xous syscall/IPC ABIs evolve across `xous-core` commits. The `loader.uf2` and `xous.uf2` flashed onto your Dabao **must match** the `xous-core` revision pinned in [`services/Cargo.toml`](../services/Cargo.toml):
>
> ```text
> betrusted-io/xous-core @ ce9a96e16c18aaff69a3a17635c177c3e4026df6
> ```

---

## 1. Prerequisites & Verified Toolchain Setup

### Why Rust `1.100.1`?

1. `opensk` (`google/OpenSK`, `develop` rev `7d889497`) and `aes 0.9.4` require **Rust Edition 2024** (`rustc >= 1.89`).
2. [`betrusted-io/rust`](https://github.com/betrusted-io/rust/releases) publishes prebuilt `riscv32imac-unknown-xous-elf` Tier-3 `std` sysroots keyed to exact **stable** `rustc` patch versions (not nightlies).
3. [`services/rust-toolchain.toml`](../services/rust-toolchain.toml) pins **`1.100.1`** (matching release tag [`1.100.1.1`](https://github.com/betrusted-io/rust/releases/tag/1.100.1.1) and asset `riscv32imac-unknown-xous_1.100.1.zip`).

### One-Time Host Installation

```bash
# 1. Install the pinned stable toolchain + bare-metal RV32IMAC kernel target
rustup toolchain install 1.100.1
rustup target add --toolchain 1.100.1 riscv32imac-unknown-none-elf

# 2. Install xous-app-uf2 (detached UF2 packager)
cargo +1.100.1 install xous-tools
```

> **Note on `RUSTUP_TOOLCHAIN`:** If your shell environment exports `RUSTUP_TOOLCHAIN` (for example, a nightly override), `rustup` gives the environment variable precedence over `services/rust-toolchain.toml`. Either `unset RUSTUP_TOOLCHAIN` when working inside `services/`, or explicitly invoke `cargo +1.100.1 ...` (all commands below use `cargo +1.100.1` so they work from the repo root regardless of shell defaults).

### Installing the `riscv32imac-unknown-xous-elf` Sysroot

You have two options:

**Option A — Automatic (via `services/dabaoski-ctap-svc/build.rs`):**
Running `cargo +1.100.1 build` on `services/` automatically queries `https://api.github.com/repos/betrusted-io/rust/releases`, downloads `riscv32imac-unknown-xous_1.100.1.zip`, and extracts it into your `1.100.1` toolchain sysroot.

Useful environment variables honored by [`services/dabaoski-ctap-svc/build.rs`](../services/dabaoski-ctap-svc/build.rs):
- `SKIP_TOOLKIT_INSTALL=1` — skip all sysroot/target checks (for offline or air-gapped builds once installed).
- `REINSTALL_TOOLKIT=1` — delete the existing `riscv32imac-unknown-xous-elf` sysroot directory and re-download a fresh copy.

**Option B — Manual / Reproducible Install:**

```bash
SYSROOT="$(rustc +1.100.1 --print sysroot)"
curl -fSL \
  https://github.com/betrusted-io/rust/releases/download/1.100.1.1/riscv32imac-unknown-xous_1.100.1.zip \
  -o /tmp/riscv32imac-unknown-xous_1.100.1.zip
unzip -o /tmp/riscv32imac-unknown-xous_1.100.1.zip -d "$SYSROOT"
cat "$SYSROOT/lib/rustlib/riscv32imac-unknown-xous-elf/RUST_VERSION"
# Expected: 1.100.1
```

### Host Tools for Flashing & Testing (Linux)

```bash
# Debian / Ubuntu
sudo apt install -y libfido2-1 fido2-tools screen picocom usbutils

# Arch Linux
sudo pacman -S libfido2 screen picocom usbutils
```

---

## 2. Obtaining Matching `loader.uf2` and `xous.uf2`

Your Dabao needs base Xous OS images (`loader.uf2` and `xous.uf2`) built from **`xous-core@ce9a96e16c18aaff69a3a17635c177c3e4026df6`**, which runs the six stock Dabao system services:
`xous-ticktimer`, `keystore`, `xous-log`, `xous-names`, `usb-bao1x`, and `bao1x-hal-service`.

### Option A — Build `loader.uf2` and `xous.uf2` from Source

```bash
git clone https://github.com/betrusted-io/xous-core.git
cd xous-core
git checkout ce9a96e16c18aaff69a3a17635c177c3e4026df6

# One-time toolkit check inside xous-core (if not already installed for 1.100.1)
cargo +1.100.1 xtask install-toolkit --no-verify

# Build Dabao base OS image (produces loader.uf2 + xous.uf2 in target/riscv32imac-unknown-xous-elf/release/)
cargo +1.100.1 xtask dabao --no-verify
```

Expected outputs in `xous-core/target/riscv32imac-unknown-xous-elf/release/`:
- `loader.uf2`
- `xous.uf2`

### Option B — Fetch Prebuilt CI / Container Artifacts

`betrusted-io/xous-core` builds Dabao firmware in GitHub Actions (`.github/workflows/build.yml` and `.github/workflows/docker.yml`, task `dabao`). Download the `dabao` artifact matching commit `ce9a96e16` (or the corresponding `ghcr.io/betrusted-io/xous-core/dabao:sha-ce9a96e` image) and extract `loader.uf2` and `xous.uf2`.

> **Important:** Dev-signed `loader.uf2` + `xous.uf2` transition the chip into developer mode (`ERASURE_PROOF` set). If you skip flashing dev `loader.uf2` + `xous.uf2` on a factory-sealed board and only flash a dev-signed `apps.uf2`, the loader will refuse to boot the detached app with:
> `Detached app is devkey signed, but system is not in developer mode. Dying!`

---

<a id="3-building-the-three-dabaoski-xous-services"></a>

## 3. Build Dabaoski firmware

**Mode B: full CTAP 2.1 (default).** Run from the repository root. The
builder uses Rust nightly and `rust-src` for C3. It selects the board
features, Ed25519 and `large-blobs-4k` and builds the `opt3-pqc` service set.

```bash
rustup toolchain install nightly --component rust-src
./scripts/build_services.sh
```

Go to [packaging](#5-package-the-firmware) next. The build outputs are under
`services/target/riscv32imac-unknown-xous-elf/release/`. The [feature guide](FEATURES.md)
explains how to select the seven- or four-process variant.

**Mode A: diagnostic bring-up only.** For `CTAPHID_INIT` and `CTAPHID_PING`
without the full authenticator, build and package the four-service variant:

```bash
./scripts/build_services.sh --topology 4elf -- --features dabaoski-ctap-svc/ctap-bringup
./scripts/package_apps.sh --topology 4elf --xous-core /path/to/xous-core
```

---

## 4. Measured Sizes & Dabao 872 KiB `APP_RRAM_LEN` Budget Analysis

On Dabao (`libs/bao1x-api/src/offsets/dabao.rs` in `xous-core@ce9a96e16`):
- `APP_RRAM_OFFSET = 0x30_0000`
- `SIGBLOCK_LEN = 768` bytes (`0x300`, Ed25519 signature + jump header)
- `APP_RRAM_START = 0x602F_FD00` (`0x6000_0000 + 0x30_0000 - 768`)
- **`APP_RRAM_LEN = 0xD_A000 + 768 = 893,696` bytes (`872.75 KiB`)** (`892,928` B payload + `768` B sigblock)
- Optional post-pended SLH-DSA signature (`xous-tools 0.1.3` PQ dual-signing): `SIGNATURE_PQ_LENGTH = 3,856` bytes

### Verified Measurements (`rustc 1.100.1`, `opt-level = "z"`, `lto = true`, `codegen-units = 1`)

Default `services/Cargo.toml` intentionally keeps **`panic = "unwind"`** so Xous prints serial stack backtraces during bring-up. Because `betrusted-io/rust`'s prebuilt `1.100.1` `riscv32imac-unknown-xous-elf` sysroot ships `libpanic_abort-*.rlib` alongside `libpanic_unwind-*.rlib`, `CARGO_PROFILE_RELEASE_PANIC=abort` works directly on stable `cargo +1.100.1` **without `-Zbuild-std` or editing `services/Cargo.toml`**.

Optional compact software crypto flags (`RUSTFLAGS='--cfg aes_backend_soft="compact" --cfg sha2_backend_soft="compact"'`, supported by `aes 0.9.4` and `sha2 0.11.3` used inside OpenSK) disable manual round unrolling and reclaim an additional ~48 KiB of `.text`.

#### Per-Service ELF & MiniELF Sizes (`panic = "unwind"` Default vs. `panic = "abort"` & Compact Crypto)

| Service & Build Flags | Raw ELF on Disk | `llvm-size` `text` | `.data` | `.bss` | `xous-app-uf2` MiniELF (`IniF`) | Delta vs. Default |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `dabaoski-store-svc` (default `unwind`) | 345,864 B | 161,136 B | 556 B | 136 B | 161,832 B (158 KiB) | — |
| `dabaoski-store-svc` (`panic = "abort"`) | 304,408 B | 135,998 B | 484 B | 136 B | 136,624 B (133 KiB) | **−25,208 B (−24.6 KiB)** |
| `dabaoski-presence-svc` (default `unwind`) | 201,884 B | 100,330 B | 556 B | 136 B | 101,032 B (98 KiB) | — |
| `dabaoski-presence-svc` (`panic = "abort"`) | 176,216 B | 86,486 B | 484 B | 136 B | 87,112 B (85 KiB) | **−13,920 B (−13.6 KiB)** |
| `dabaoski-ctap-svc` (`ctap-bringup`, default `unwind`) | 220,864 B | 108,060 B | 556 B | 136 B | 108,756 B (106 KiB) | — |
| `dabaoski-ctap-svc` (`ctap-bringup`, `panic = "abort"`) | — | 93,212 B | 484 B | 144 B | 93,840 B (91 KiB) | **−14,916 B (−14.6 KiB)** |
| `dabaoski-ctap-svc` (**full OpenSK `es384`**, default `unwind`) | 971,132 B | 502,938 B | 652 B | 152 B | 503,756 B (491 KiB) | — |
| `dabaoski-ctap-svc` (**full OpenSK `es384`**, `unwind` + compact AES/SHA-2) | 918,168 B | 452,024 B | 652 B | 152 B | 452,836 B (442 KiB) | **−50,920 B (−49.7 KiB)** |
| `dabaoski-ctap-svc` (**full OpenSK `es384`**, `panic = "abort"`) | 815,592 B | 399,680 B | 576 B | 152 B | 400,408 B (391 KiB) | **−103,348 B (−100.9 KiB)** |
| `dabaoski-ctap-svc` (**full OpenSK `es384`**, `panic = "abort"` + compact AES/SHA-2) | 763,668 B | 349,222 B | 576 B | 152 B | 349,952 B (341 KiB) | **−153,804 B (−150.2 KiB)** |

#### Combined Multi-ELF `apps.uf2` Footprint vs. `APP_RRAM_LEN` (893,696 B)

| Build Mode & Flags | UF2 File Size | UF2 Blocks (`0xa7d76373`) | RRAM Footprint (`xous-tools 0.1.2`) | Est. with SLH-DSA Sig (+3,856 B) | Budget Used | Remaining Headroom | Delta vs. Mode B Default |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **Mode A (`ctap-bringup`, default `unwind`)** | 779,776 B | 1,523 | **389,888 B** (380.75 KiB) | 393,744 B (384.52 KiB) | **44.1%** | **499,952 B (488.2 KiB)** | −384.0 KiB |
| **Mode A (`ctap-bringup`, `panic = "abort"`)** | 665,088 B | 1,299 | **332,544 B** (324.75 KiB) | 336,400 B (328.52 KiB) | **37.6%** | **557,296 B (544.2 KiB)** | −440.0 KiB |
| **Mode B (full OpenSK `es384`, default `unwind`)** | 1,566,208 B | 3,059 | **783,104 B** (764.75 KiB) | 786,960 B (768.52 KiB) | **88.1%** | **106,736 B (104.2 KiB)** | — |
| **Mode B (full OpenSK `es384`, `unwind` + compact AES/SHA-2)** | 1,467,904 B | 2,867 | **733,952 B** (716.75 KiB) | 737,808 B (720.52 KiB) | **82.6%** | **155,888 B (152.2 KiB)** | **−48.0 KiB** |
| **Mode B (full OpenSK `es384`, `panic = "abort"`)** | 1,279,488 B | 2,499 | **639,744 B** (624.75 KiB) | 643,600 B (628.52 KiB) | **72.0%** | **250,096 B (244.2 KiB)** | **−140.0 KiB** |
| **Mode B (full OpenSK `es384`, `panic = "abort"` + compact AES/SHA-2)** | 1,181,184 B | 2,307 | **590,592 B** (576.75 KiB) | 594,448 B (580.52 KiB) | **66.5%** | **299,248 B (292.2 KiB)** | **−188.0 KiB** |

Target RRAM write ranges verified from UF2 headers (limit: `0x603da000`):
- Mode A (`unwind` / `abort`): `0x602ffd00..0x6035f000` / `0x602ffd00..0x60351000`
- Mode B (`unwind` / `abort` / `abort`+compact): `0x602ffd00..0x603bf000` / `0x602ffd00..0x6039c000` / `0x602ffd00..0x60390000`

#### 4-Service Isolated Crypto Vault + Hardware ComboHash SHA-2 Spike (`baosk-uyc.4`)

With `dabaoski-crypto-svc` added as the 4th isolated service (`dabaoski-store-svc`, `dabaoski-presence-svc`, `dabaoski-crypto-svc`, `dabaoski-ctap-svc`), `dabaoski-crypto-svc` **defaults on `board-dabao` to Baochip-1x SCE ComboHash hardware SHA-2** (`services/dabaoski-xous-sha2`: `HwSha256` + `HwSha384`) for both ES256/ES384 message hashing and RFC 6979 deterministic nonce generation (running a startup NIST FIPS 180-4 KAT self-test before serving IPC). Passing `--features dabaoski-crypto-svc/software-sha2` (OFF by default) swaps back to RustCrypto software `sha2 0.11` for A/B benchmarking or bring-up fallback.

`dabaoski-ctap-svc` intentionally retains `LocalSha256` for small 32-byte CTAP2/HMAC/HKDF hashes to avoid per-hash IPC round-trips and preserve **single-process MMIO ownership** of ComboHash (`0x4002_b000` + `0x4002_0000`) inside `dabaoski-crypto-svc`.

| `dabaoski-crypto-svc` Configuration (`rustc 1.100.1`, `opt-level = "z"`, `lto = true`, `cgu = 1`) | Raw ELF | `llvm-size` `text` (`.text`) | `.data` | `.bss` | `dabaoski-crypto-svc` MiniELF (`IniF`) | 4-ELF `apps.uf2` (RRAM Payload) | With SLH-DSA Sig (+3,856 B) | Budget Used (`872.75 KiB`) | Remaining Headroom | Delta vs. `software-sha2` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **Default HW ComboHash (`panic = "unwind"`)** | 455,844 B | 215,068 B | 592 B | 136 B | **215,804 B (210 KiB)** | **873,216 B (852.75 KiB)** | 877,072 B (856.52 KiB) | **98.1%** | **+16.2 KiB** (+20.0 KiB raw) | **−40.0 KiB (−40,960 B)** |
| Opt-in `software-sha2` (`panic = "unwind"`) | — | 256,232 B | 556 B | 136 B | 256,932 B (250 KiB) | 914,176 B (892.75 KiB) | 918,032 B (896.52 KiB) | 102.3% | *−20.0 KiB (over)* | — |
| **Default HW ComboHash (`panic = "abort"`)** | 402,112 B | 179,990 B (140,588 B) | 520 B | 136 B | **180,648 B (176 KiB)** | **705,280 B (688.75 KiB)** | 709,136 B (692.52 KiB) | **79.4%** | **+180.2 KiB** (+184.0 KiB raw) | **−40.0 KiB (−40,960 B)** |
| Opt-in `software-sha2` (`panic = "abort"`) | 432,300 B | 222,666 B (183,732 B) | 484 B | 136 B | 223,288 B (218 KiB) | 746,240 B (728.75 KiB) | 750,096 B (732.52 KiB) | 83.9% | +140.2 KiB (+144.0 KiB raw) | — |

**LTO & Hardware Symbol Verification (`llvm-nm` / `llvm-objdump`):**
- **Default HW ComboHash `dabaoski-crypto-svc`:** **0** `sha2::` symbols (`sha2::sha256::compress256`, `sha2::sha512::compress512`, and `sha2::consts::SHA256_RK` are 100% dead-code-eliminated by LTO; `dabaoski-crypto` no longer enables `p256/sha256` or `p384/sha384`). Instead, LTO links `dabaoski_xous_sha2::device::{compress256, compress512}`, `ComboHashDriver<XousComboHashRegs>::run_batch`, `rfc6979::hmac_drbg::HmacDrbg<HwSha256>`, and `HmacDrbg<HwSha384>`, alongside all **112** hardware RISC-V `Zkn` `aes32*` instructions.
- **Result:** Replacing software SHA-256 + SHA-384 with SCE ComboHash reclaims **42,640 B (41.6 KiB)** from `dabaoski-crypto-svc`'s MiniELF (**40,960 B / 40.0 KiB / 160 UF2 blocks** from `apps.uf2`), bringing the 4-service `panic = "abort"` footprint down to **688.75 KiB** and even allowing all 4 isolated services to fit inside stock Dabao's 872.75 KiB `APP_RRAM_LEN` under default `panic = "unwind"` (**852.75 KiB**, +20.0 KiB raw headroom).

#### Reproducing the 4-Service Builds (HW ComboHash Default vs. Opt-In `software-sha2`)

```bash
# Default: 4 services with hardware SCE ComboHash SHA-2 + Zkn AES-256 (panic = "abort")
CARGO_PROFILE_RELEASE_PANIC=abort \
cargo +1.100.1 build \
  --manifest-path services/Cargo.toml \
  --release \
  --target riscv32imac-unknown-xous-elf \
  --no-default-features \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao

# Opt-in A/B fallback: swap dabaoski-crypto-svc back to RustCrypto software sha2 0.11
CARGO_PROFILE_RELEASE_PANIC=abort \
cargo +1.100.1 build \
  --manifest-path services/Cargo.toml \
  --release \
  --target riscv32imac-unknown-xous-elf \
  --no-default-features \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-crypto-svc/software-sha2
```

#### Reproducing the 3-Service Size-Optimized Build (Without Editing `services/Cargo.toml`)

```bash
CARGO_PROFILE_RELEASE_PANIC=abort \
RUSTFLAGS='--cfg aes_backend_soft="compact" --cfg sha2_backend_soft="compact"' \
cargo +1.100.1 build \
  --manifest-path services/Cargo.toml \
  --release \
  --target riscv32imac-unknown-xous-elf \
  --no-default-features \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao
```

### Budget Takeaways & When to Use a Custom `xous-core` Image (`baosk-kg6`)

1. **All 3 isolated Xous services with full OpenSK CTAP2.1 + ES256 + ES384 (including the event-driven presence SID + USB RX multiplexer) fit inside stock Dabao's 872 KiB `APP_RRAM_LEN` with 104.2 KiB of headroom** — even with default `panic = "unwind"` left enabled so Xous prints stack backtraces on serial console.
2. **Verified `panic = "abort"` savings (−140.0 KiB, zero `-Zbuild-std` needed):** Because `betrusted-io/rust`'s prebuilt `1.100.1` sysroot includes `libpanic_abort`, passing `CARGO_PROFILE_RELEASE_PANIC=abort` reclaims **143,360 B (140.0 KiB)** across the 3 services (removing both user-crate unwind tables and `.text` landing-pad cleanup code, raising headroom from 104.2 KiB to **244.2 KiB**). A small residual `.eh_frame`/`.gcc_except_table` (~13.5 KiB / ~9.9 KiB / ~28.8 KiB) remains from prebuilt `libstd` itself.
3. **Verified compact AES/SHA-2 savings (−48.0 KiB additional):** Adding `RUSTFLAGS='--cfg aes_backend_soft="compact" --cfg sha2_backend_soft="compact"'` trims another **49,152 B (48.0 KiB)** from `dabaoski-ctap-svc` (`aes 0.9.4` + `sha2 0.11.3`), bringing combined full OpenSK `es384` RRAM usage down to **576.75 KiB (66.5% with SLH-DSA sig) and 292.2 KiB of free headroom** — enough room to add a 4th isolated `std` service (`dabaoski-crypto-svc`) inside stock upstream-signed Dabao firmware.
4. **Custom `xous-core` Dabao image (`baosk-kg6`) is NOT required for M1–M4.** Defer `baosk-kg6` to Milestone 5 — you only need it when adding post-quantum **ML-DSA** (`fips204`/`ml-dsa`) if the combined footprint exceeds 872 KiB, or when building a production-signed image with kernel-bound anti-rollback.

---

<a id="5-packaging-all-four-services-into-appsuf2"></a>

## 5. Package the firmware

The default command includes all eight ELFs. Check for `Creating detached
8-ELF image (topology=opt3-pqc, ...)` and `[verify] OK` before flashing.

```sh
./scripts/package_apps.sh --xous-core /path/to/xous-core
```

The builder records the service list's topology and SHA-256 checksums in
`.dabaoski-build` beside the ELFs. Packaging checks that record before
signing. If it reports a missing record, an incomplete build, a topology
mismatch or a changed ELF, rerun the builder for the intended topology,
then package with the same `--topology`. This also applies to seven- and
eight-service outputs built before the record was introduced.

For separate build directories, pair `--target-dir DIR` with
`--elf-dir DIR/riscv32imac-unknown-xous-elf/release`. Both scripts use
`flock` and `sha256sum` (Linux `util-linux` and `coreutils`).

<details>
<summary>Why the wrapper matters, with a manual four-service example</summary>

> **CRITICAL UPSTREAM BUG — Multi-ELF `xous-app-uf2` (`0.1.2` / `0.1.3`) Off-By-`0x1000` Alignment:**
>
> Upstream `xous-app-uf2` hardcodes `detached_offset = (APP_RRAM_START - KERNEL_START) - 0x1000` (`0x25F000`). That `-0x1000` fudge factor only works for single-ELF images where `XArg` (`132 B`) fits before the first ELF's `alignment_offset` (`0x114`/`0x118`). With 4 services, `XArg` grows to `424 B` (`0x1A8 > 0x114`), so `XousArguments::write()` places ELF 0 on page 1 (`0x6030_1114`), while `IniF.load_offset` still points to page 0 (`0x6030_0114`) — shifting every service's XIP mapping off by 4,096 bytes into zeroes.
>
> **Verified fix (hardware-validated on Dabao `X6PKYD`):** Package multi-ELF detached apps using [`scripts/package_apps.sh`](../scripts/package_apps.sh), which wraps `xous-create-detached-app --detached-offset 2494464` (`0x261000` = `APP_RRAM_START - KERNEL_START + 0x1000`, compensating for the `-0x1000` fudge) + `xous-sign-image` from matching `xous-core@ce9a96e16` (embedding the PQ SLH-DSA signature) + offline `scripts/dabao_flash.py verify`, while guarding against the `libc 0.2.174` / `emcc` host build trap (see §8):

```bash
# Only for a matching --topology 4elf build
scripts/package_apps.sh --topology 4elf --xous-core /path/to/xous-core
```

Equivalent manual commands from your matching `xous-core@ce9a96e16` checkout:

```bash
DABAOSKI=/path/to/dabaoski
mkdir -p "$DABAOSKI/.test-agent/hil"
./target/release/xous-create-detached-app "$DABAOSKI/.test-agent/hil/apps-presign.img" \
  --detached-offset 2494464 \
  --inif "$DABAOSKI/services/target/riscv32imac-unknown-xous-elf/release/dabaoski-store-svc" \
  --inif "$DABAOSKI/services/target/riscv32imac-unknown-xous-elf/release/dabaoski-presence-svc" \
  --inif "$DABAOSKI/services/target/riscv32imac-unknown-xous-elf/release/dabaoski-crypto-svc" \
  --inif "$DABAOSKI/services/target/riscv32imac-unknown-xous-elf/release/dabaoski-ctap-svc"

./target/release/xous-sign-image \
  --kernel-image "$DABAOSKI/.test-agent/hil/apps-presign.img" \
  --kernel-key devkey/dev.key \
  --kernel-output "$DABAOSKI/.test-agent/hil/apps.img" \
  --min-xous-ver v0.9.8-791 \
  --sig-length 768 \
  --with-jump \
  --bao1x \
  --function-code app \
  --pq-key devkey/dev-pq.key \
  --pq-key-cache devkey/dev-pq.cache

python3 "$DABAOSKI/scripts/dabao_flash.py" verify "$DABAOSKI/.test-agent/hil/apps.uf2"
ls -lh "$DABAOSKI/.test-agent/hil/apps.uf2"
```

Verify the `Arguments:` summary printed by `xous-create-detached-app`:
- PID 1: `dabaoski-store-svc` (`loaded from 00261114` / `00261118` -> physical `0x6030_1114` / `0x6030_1118`)
- PID 2: `dabaoski-presence-svc`
- PID 3: `dabaoski-crypto-svc`
- PID 4: `dabaoski-ctap-svc`

> *(For single-ELF test builds only, standalone `xous-app-uf2 --elf ...` continues to work.)*

</details>

---

## 6. Flashing Dabao (UF2 Bootloader Procedure)

### Entering UF2 Bootloader Mode

1. Unplug Dabao from USB (or prepare to reset it).
2. Hold down the **BOOT** button on Dabao while plugging the USB-C cable into your host (or hold **BOOT**, press/release **RESET**, then release **BOOT**).
3. Dabao enumerates as a USB Mass Storage drive (typically mounted at `/media/$USER/BAOCHIP` or `/run/media/$USER/BAOCHIP`; check `lsblk` or `dmesg | tail`).

### Copy Order (First Time or After `xous-core` Upgrade)

Copy the UF2 images **one at a time**, waiting for `sync` and letting the board finish writing before proceeding. If Dabao automatically reboots after a UF2 copy, re-enter UF2 bootloader mode before copying the next file:

```bash
UF2_MNT="/run/media/$USER/BAOCHIP"   # Adjust to your actual mount point

# Step 1: Loader (first-time / xous-core update only)
cp /path/to/xous-core/target/riscv32imac-unknown-xous-elf/release/loader.uf2 "$UF2_MNT/"
sync

# (Re-enter UF2 bootloader if Dabao rebooted)

# Step 2: Base Xous OS kernel + system services (first-time / xous-core update only)
cp /path/to/xous-core/target/riscv32imac-unknown-xous-elf/release/xous.uf2 "$UF2_MNT/"
sync

# (Re-enter UF2 bootloader if Dabao rebooted)

# Step 3: Dabaoski detached multi-service app image
cp /tmp/Dabaoski-out/apps.uf2 "$UF2_MNT/"
sync
```

For day-to-day `Dabaoski` iteration (once matching `loader.uf2` and `xous.uf2` are already flashed), **you only need Step 3 (`apps.uf2`)**.

### Expected USB Re-Enumeration

After `apps.uf2` completes and Dabao boots Xous, the mass-storage drive disappears and Dabao enumerates as a composite USB device:
- **VID:PID:** `1d50:6197`
- **Manufacturer / Product:** `Baochip` / `Dabao`
- **Interfaces:**
  - USB CDC-ACM serial console (`/dev/ttyACM0`)
  - USB HID FIDO2 / CTAPHID (`Usage Page 0xF1D0`, `/dev/hidrawX`)
  - USB HID Keyboard (`/dev/hidrawY`)

---

## 7. Linux Host Setup & Verification

### 7.1 udev Rules (`1d50:6197` — `hidraw` + `ttyACM`)

Create `/etc/udev/rules.d/70-baochip-dabao.rules` so browsers, `fido2-token`,
the desktop apps and `dabaoski-monitor` can access the key as your user:

```bash
sudo tee /etc/udev/rules.d/70-baochip-dabao.rules > /dev/null <<'EOF'
# Baochip Dabao (Xous composite USB: FIDO HID + Keyboard HID + CDC-ACM serial)
KERNEL=="hidraw*", SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1d50", ATTRS{idProduct}=="6197", TAG+="uaccess", MODE="0660"
SUBSYSTEM=="tty", ATTRS{idVendor}=="1d50", ATTRS{idProduct}=="6197", TAG+="uaccess", MODE="0660", ENV{ID_MM_DEVICE_IGNORE}="1"
SUBSYSTEM=="tty", ATTRS{idVendor}=="1d50", ATTRS{idProduct}=="6196", TAG+="uaccess", MODE="0660", ENV{ID_MM_DEVICE_IGNORE}="1"
EOF

sudo udevadm control --reload-rules
sudo udevadm trigger
```

Unplug and replug Dabao after reloading udev rules.

### 7.2 Verify USB Enumeration & Serial Console

Check `lsusb`:

```bash
lsusb -d 1d50:6197
# Expected: Bus XXX Device YYY: ID 1d50:6197 OpenMoko, Inc. ... (Manufacturer: Baochip, Product: Dabao)

lsusb -d 1d50:6197 -v 2>/dev/null | grep -E "idVendor|idProduct|iManufacturer|iProduct|bInterfaceClass"
```

**Dabaoski status and touch prompts** use the USB CDC-ACM port
(`/dev/ttyACM*`). The default wire format is binary Postcard + COBS.
Stop Wink and other serial readers before opening that port directly:

```bash
cargo run -p dabaoski-monitor -- --wire postcard status
cargo run -p dabaoski-monitor -- --wire postcard watch
```

The monitor discovers the port automatically. Use `watch` alone for
TX-only images. The stock `4elf` recipe has no serial output.

**Xous startup logs** use a separate [UART2 connection](WALKTHROUGH.md#15-every-channel-available-today-to-watch-dabao)
(`PB14` TX, `PB13` RX, 3.3 V USB-UART adapter, 1,000,000 baud, 8N1).
For example, if the adapter appears at `/dev/ttyUSB0`, run
`picocom -b 1000000 /dev/ttyUSB0`.

Example startup messages (the exact order and services depend on the build):
1. Loader detached-app verification:
   - `*** Detached app signature check by key @ ... OK ***`
   - `Developer key detected on detached app. Proceeding in developer mode!`
2. Service startup messages:
   - `dabaoski-store-svc starting (PID ..., reserved app slots 128..1536, 44 KiB)`
   - `dabaoski-presence-svc starting (PID ...)`
   - `dabaoski-ctap-svc starting (PID ...)`
   - `dabaoski-ctap-svc reset_reason: ResetReason { ... }`
   - `dabaoski-store-svc: Init -> Ok`
   - Mode A: `dabaoski-ctap-svc CTAPHID bring-up worker started`
   - Mode B, default image: `dabaoski-ctap-svc OpenSK CTAP2.1 worker started (Option 3 delegated-hid, zero usb-bao1x)`

### 7.3 Identify the FIDO `hidraw` Node

Because Dabao exposes both Keyboard HID and FIDO HID (`Usage Page 0xF1D0`), find the FIDO `/dev/hidraw*` node:

```bash
for dev in /sys/class/hidraw/hidraw*; do
  if grep -q "1D50:00006197" "$dev/device/uevent" 2>/dev/null; then
    # FIDO Usage Page 0xF1D0 starts with report descriptor bytes 0x06 0xd0 0xf1
    if xxd -p -l 3 "$dev/device/report_descriptor" | grep -qi "^06d0f1"; then
      echo "FIDO HID device: /dev/$(basename "$dev")"
    fi
  fi
done
```

### 7.4 CTAPHID `INIT` + `PING` Smoke Test (Works in Both Mode A and Mode B)

Save or run this zero-dependency Python 3 snippet against your FIDO `/dev/hidrawX` node to verify 64-byte `CTAPHID_INIT` (`0x86`) channel allocation and `CTAPHID_PING` (`0x81`) echo:

```bash
python3 - /dev/hidrawX <<'PY'
import os, struct, sys

dev = sys.argv[1]
fd = os.open(dev, os.O_RDWR)

def send_pkt(pkt: bytes):
    assert len(pkt) == 64
    # Linux hidraw requires a leading 0x00 report-ID byte when reports are unnumbered.
    os.write(fd, b"\x00" + pkt)

def recv_pkt() -> bytes:
    return os.read(fd, 64)

# 1. CTAPHID_INIT (broadcast CID 0xFFFFFFFF, cmd 0x86, 8-byte nonce)
nonce = b"\x11\x22\x33\x44\x55\x66\x77\x88"
init_req = struct.pack(">IBH8s", 0xFFFFFFFF, 0x86, 8, nonce).ljust(64, b"\x00")
send_pkt(init_req)
init_resp = recv_pkt()
rcid, rcmd, rlen = struct.unpack(">IBH", init_resp[:7])
assert rcid == 0xFFFFFFFF and rcmd == 0x86 and rlen == 17, f"bad INIT resp: {init_resp[:24].hex()}"
assert init_resp[7:15] == nonce, "nonce mismatch"
cid = init_resp[15:19]
caps = init_resp[23]
print(f"CTAPHID_INIT OK: CID={cid.hex()} proto={init_resp[19]} caps=0x{caps:02x}")

# 2. CTAPHID_PING (allocated CID, cmd 0x81, 20-byte payload)
payload = b"Dabaoski-dabao-ping"
ping_req = cid + struct.pack(">BH", 0x81, len(payload)) + payload
send_pkt(ping_req.ljust(64, b"\x00"))
ping_resp = recv_pkt()
assert ping_resp[:4] == cid and ping_resp[4] == 0x81, f"bad PING resp: {ping_resp[:24].hex()}"
plen = struct.unpack(">H", ping_resp[5:7])[0]
echo = ping_resp[7:7 + plen]
assert echo == payload, f"payload mismatch: {echo!r}"
print(f"CTAPHID_PING OK: echoed {echo!r}")
os.close(fd)
PY
```

### 7.5 `fido2-token` Verification (Mode B — Full OpenSK)

When running Mode B (full OpenSK CTAP2.1 + ES384):

```bash
# List detected FIDO2 / CTAP2 authenticators
fido2-token -L

# Query authenticatorGetInfo (versions, AAGUID, options, algorithms including ES256 & ES384)
fido2-token -I /dev/hidrawX
```

The standard image should also report `eddsa (public-key)`, `largeBlobKey`,
`largeBlobs` and a maximum serialized array of 3,980 bytes. The separate
ML-DSA vault does not add a CTAP algorithm.

Earlier four-service output highlights (verified on Dabao `X6PKYD`):
- `proto: 0x02`, `caps: 0x0d (wink, cbor, nomsg)`
- `version strings: FIDO_2_0, FIDO_2_1`
- `extension strings: hmac-secret, credProtect, minPinLength, credBlob`
- `aaguid: f9ecb29aecd3412ea212a7b62eb18a83` (`DEFAULT_DABAO_AAGUID` from `DabaoskiCustomization::dabao_default()`)
- `algorithms: es256 (public-key), es384 (public-key)`

Verified real-silicon timings (4 isolated services, HW ComboHash SHA-2 + Zkn AES-256 + ChaCha20-Poly1305 encrypted 44 KiB RRAM):
- `CTAPHID_INIT` / `CTAPHID_PING`: `3.2–4.1 ms`
- `MakeCredential` / `GetAssertion` ES256 (`-7`, discoverable RK): `241 ms` / `238–245 ms` (persisted across reboot)
- `MakeCredential` / `GetAssertion` ES384 (`-35`, discoverable RK): `475 ms` / `465–466 ms` (persisted across reboot)
- Dabao RRAM `write_app_key(128)`: `~0.2 ms` per 32-byte slot (`1 ms` total for 5 writes); `ParBlock` keystore KDF: `3 ms`

> Note: Mode A (`ctap-bringup`) advertises `capabilities = 0x05` (no `CAPABILITY_CBOR`), so `fido2-token -I` will not see a CTAP2 authenticator in Mode A — use the Python `INIT`/`PING` smoke test above for Mode A.

### 7.6 Hardware Finding: `u2f_wait_incoming_timeout` Bug in `xous-core@ce9a96e16`

In `xous-core@ce9a96e16` (`services/usb-bao1x/src/main.rs:204`), `usb_bao1x::UsbHid::u2f_wait_incoming_timeout(ms)` has an **inverted timeout comparison**:
- `U2fRxDeferred` sets `target = tt.elapsed_ms() + to`, and the timeout thread checks `if tt_lsb >= (now as u32)` — which is immediately true!
- Verified empirically on Dabao `X6PKYD` with `hw-timeout-verify` (`req = 250 ms`): all 3 probes returned `Err(xous::Error::Timeout)` in **`0–1 ms`**.
- **Mitigation in `dabaoski-ctap-svc`:** Full OpenSK mode spawns a dedicated blocking USB RX reader thread calling `usb.u2f_wait_incoming()` and multiplexes HID packets with `dabaoski-presence-svc` local-SID events via `mpsc::Receiver::recv_timeout`, completely avoiding `u2f_wait_incoming_timeout`.

---

## 8. Troubleshooting

| Symptom | Likely Cause | Fix |
| --- | --- | --- |
| `No toolchain release found for Rust 1.102.0-nightly` | `RUSTUP_TOOLCHAIN` is set to nightly or `cargo` ran without `+1.100.1` | Run `unset RUSTUP_TOOLCHAIN` or pass `cargo +1.100.1 ...`. |
| `Toolchain version mismatch: running X, installed Y` | Sysroot in `lib/rustlib/riscv32imac-unknown-xous-elf` belongs to another `rustc` version | Run with `REINSTALL_TOOLKIT=1` once, or manually extract the matching zip from `betrusted-io/rust`. |
| `locales` build script panics with `Read-only file system` | `xous-core`'s `locales/build.rs` writes `locales/src/generated.rs` inside `~/.cargo/git/checkouts/...` | Ensure `~/.cargo` is writable when building `locales` the first time for each profile (`dev`/`release`). |
| Loader prints `Detached app is devkey signed, but system is not in developer mode. Dying!` | Stock factory `loader.uf2`/`xous.uf2` is still on the board | Flash developer-signed `loader.uf2` and `xous.uf2` from `xous-core@ce9a96e16` first (warning: erases factory secrets). |
| Services crash or hang immediately after `apps.uf2` flash | ABI mismatch between `xous.uf2` on Dabao and `xous-core@ce9a96e16` in `services/Cargo.toml` | Rebuild/reflash `loader.uf2` and `xous.uf2` from exact commit `ce9a96e16c18aaff69a3a17635c177c3e4026df6`. |
| `Permission denied` on `/dev/hidrawX` or `/dev/ttyACM0` | Missing udev rule or board not replugged after reload | Install `70-baochip-dabao.rules`, run `udevadm control --reload-rules && udevadm trigger`, and replug Dabao. |
| `fido2-token -L` shows nothing in Mode A (`ctap-bringup`) | Bring-up responder only implements `CTAPHID_INIT`/`PING` (`caps = 0x00`, no CBOR) | Verify with the Python `INIT`/`PING` script in §7.4, or build Mode B (`--no-default-features`) for full CTAP2.1. |
| `xous-app-uf2` output exceeds 872 KiB (`APP_RRAM_LEN`) | Extra crates or unwind tables pushed RRAM footprint past `0xDA000` | Check `llvm-size` on the 3 ELFs; build with `CARGO_PROFILE_RELEASE_PANIC=abort` (−140.0 KiB verified) and/or `RUSTFLAGS='--cfg aes_backend_soft="compact" --cfg sha2_backend_soft="compact"'` (−48.0 KiB additional), or migrate to an integrated `xous-core` build (`baosk-kg6`). |
| `usb.u2f_send` returns `AccessDenied` | Another Xous process already claimed the FIDO HID interface | Ensure stock `dabao-console` is not bundled in `apps.uf2` alongside `dabaoski-ctap-svc`. |
| Building `xous-sign-image` from `xous-core@ce9a96e16` hangs or fails inside `libc 0.2.174` `build.rs` on `emcc -dumpversion` | `libc 0.2.174`'s `build.rs` unconditionally probes `emcc -dumpversion` even on Linux host builds; a lazy `emcc` wrapper (e.g. `/usr/local/bin/emcc` invoking `mise x emsdk@latest -- emcc` or `~/.local/share/mise/shims/emcc`) triggers a network install or fails offline | Use [`scripts/package_apps.sh`](../scripts/package_apps.sh) (`--build-tools`), which automatically strips any `PATH` directory containing an `emcc` shim before building `xous-sign-image` and fails fast if `xous-sign-image` lacks `--pq-key`. |
