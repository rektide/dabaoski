---
type: reference
title: "Xous RV32IMAC Binary Size Optimization & Multi-Service Budget Guide"
description: "Canonical, empirically verified knowledge base of global (xN ELF), per-service, and single-subsystem size optimization levers for Dabaoski on Baochip Dabao (872.75 KiB APP_RRAM_LEN), plus revised 7-topology Xous microkernel architecture calculus under -Z build-std=std,panic_abort."
resource: "/docs/SIZE_OPTIMIZATION.md"
status: active
date: 2026-12-15
author: "Libstd Abort Engineer (Antigravity)"
updated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - { resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI", title: "Disambiguate older measurements from current build defaults and update guide links" }
  - resource: "opencode://ses_d82e1c7bcffeKrGhIMlV8BmaGg"
    title: "Dabaoski naming migration and local link updates"
  - resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9"
    title: "Parent session commissioning the libstd abort experiment and canonical size-optimization hub"
  - resource: "agy://0c763b56-4d62-46db-8875-c937c846c32e"
    title: "Empirical -Z build-std RV32IMAC experiments, corpus synthesis across baosk and ~/r/, and SIZE_OPTIMIZATION.md authoring"
  - resource: "/docs/LIBSTD_ABORT_EXPERIMENT.md"
    title: "Empirical -Z build-std=std,panic_abort, optimize_for_size, and panic=immediate-abort measurements (204–380 KiB saved) and ABI parity audit"
  - resource: "/docs/XOUS_PACKAGING_ANALYSIS.md"
    title: "Baseline std vs no_std probe ladder, Xous loader/IniF XIP mechanics, unwind bloat breakdown, and original 7-topology matrix"
  - resource: "/docs/BUILD_AND_FLASH.md"
    title: "Stock 872.75 KiB APP_RRAM_LEN geometry, 3-ELF/4-ELF panic=abort, compact AES/SHA-2 (-48 KiB), and HW ComboHash (-41.6 KiB) baselines"
  - resource: "/docs/FEATURES.md"
    title: "Mix-and-match Cargo feature catalog with per-feature RV32IMAC deltas (presence, crypto, CTAP2.2, USB signalling)"
  - resource: "/docs/XOUS_ARCHITECTURE.md"
    title: "4-service Xous trust boundaries, ML-DSA stack frame analysis (85.3 -> 2.44 KiB), and stock xous.uf2 vs baosk-kg6 tradeoffs"
  - resource: "/docs/DEVELOPMENT.md"
    title: "Direct xous::MemoryRange IPC vs xous_ipc::Buffer/rkyv rationale and offline symbol/instruction verification commands"
  - resource: "/services/README.md"
    title: "services/ workspace layout and multi-ELF packaging overview"
  - resource: "/services/dabaoski-presence-svc/README.md"
    title: "Native xous::create_thread_1 vs std::thread::spawn (~38 KiB saved), gpio-presence (-23 KiB), and serial/Scroll-Lock wire size matrix"
  - resource: "file:///home/rektide/r/le-baoski/campaign/upstream-signed-recipes-and-hil.mdx"
    title: "Campaign synthesis of stock 872.75 KiB APP_RRAM_LEN budgets and Recipe A–D feature profiles"
  - resource: "file:///home/rektide/r/le-baoski/campaign/combohash-sha2.mdx"
    title: "Baochip-1x SCE ComboHash -41.6 KiB MiniELF offload and future HwSha512 Ed25519 (~18 KiB) optimization note"
  - resource: "file:///home/rektide/r/le-baoski/campaign/zkn-aes.mdx"
    title: "Hardware RISC-V Zkn AES-256 (112 instructions in 882 B .text, zero T-tables)"
  - resource: "file:///home/rektide/r/le-baoski/campaign/presence-without-async.mdx"
    title: "Native create_thread_1 (-38 KiB), zero-async event multiplexer, and -23 KiB GPIO escape hatch"
  - resource: "file:///home/rektide/r/le-baoski/campaign/rram-encrypted-kv-store.mdx"
    title: "44 KiB RRAM wasefire-store word budgets, 995 B encrypted largeBlobs shards, and single-page IPC layout"
---

# Xous RV32IMAC Binary Size Optimization & Multi-Service Budget Guide

This document is the **canonical size-optimization reference** for `Dabaoski` on **Baochip Dabao (Baochip-1x / RV32IMAC / Xous microkernel)**. It consolidates every empirically verified code-density lever across the codebase, distinguishes **global `×N`-service multipliers** from **single-subsystem trims**, and updates `Dabaoski`'s multi-service architecture calculus after the [`docs/LIBSTD_ABORT_EXPERIMENT.md`](LIBSTD_ABORT_EXPERIMENT.md) breakthrough.

---

## 1. Hardware & Packaging Budgets on Stock Dabao (`xous-core@ce9a96e16`)

Every sizing decision in `Dabaoski` operates against three distinct hardware budgets—**code RRAM (`APP_RRAM_LEN`)**, **runtime SRAM**, and **encrypted persistent RRAM**:

| Budget Domain | Hard Limit on Stock Dabao | What Consumes It | Governing Source |
| --- | ---: | --- | --- |
| **Detached App Code Partition (`APP_RRAM_LEN`)** | **`893,696 B` (`872.75 KiB`)**<br/>*(net payload for ≥ 2 dual-signed ELFs: **`884,976 B` / `864.23 KiB`** after `768 B` Ed25519 sigblock + `3,856 B` SLH-DSA sig + `4,096 B` `XArg` page)* | Every `IniF` ELF's `.rodata`, `.text`, `.data`, unwind tables (if any), and per-ELF 4 KiB page-alignment padding | [`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md#11-dabao-app_rram_len-hard-ceiling), [`docs/BUILD_AND_FLASH.md`](BUILD_AND_FLASH.md#4-measured-sizes--dabao-872-kib-app_rram_len-budget-analysis) |
| **Runtime SRAM (`HW_SRAM_MEM_LEN`)** | **`2,097,152 B` (`2.0 MiB`)** *(shared across kernel, OS services, and all app processes)* | **NOT `.text`/`.rodata`** (Xous executes read-only `IniF` sections **XIP directly from RRAM**!). Consumed only by `.data`/`.bss` (~1 page / 4 KiB per `std` ELF), page tables, heap (`dlmalloc`), and thread stacks (`128 KiB` virtual default, demand-paged) | [`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md#33-inif-xip-execution--exact-4-kib-page-alignment-padding-overhead) |
| **Encrypted App RRAM Store (Slots `128..1536`)** | **`45,056 B` (`44.0 KiB`)**<br/>*(`10,411` usable `wasefire-store` words = `41,644 B`)* | Discoverable resident keys (`48` words / `192 B` per encrypted ES384 RK -> **215 RKs max**), `largeBlobs` (`995 B` encrypted shards: 5.2% for 2 KiB, 9.9% for 3,980 B), and `74` words of OpenSK metadata. Non-resident credentials (`-sk`, `pam-u2f`, `systemd-cryptenroll`) consume **`0 B`**. | [`crates/dabaoski-store/README.md`](../crates/dabaoski-store/README.md), [`rram-encrypted-kv-store.mdx`](file:///home/rektide/r/le-baoski/campaign/rram-encrypted-kv-store.mdx) |

**Why Xous multi-service sizing is uniquely sensitive to per-ELF overhead:**
Xous enforces **single-PID physical page ownership** in both the loader (`loader/src/bootconfig.rs:170–190`) and kernel (`kernel/src/mem.rs:907–976`), so detached `IniF` processes **cannot share `.text` pages** (no busybox-style multicall on stock `xous.uf2`; see [`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md#31-can-a-detached-appsuf2-inif-spawn-multiple-processes-sharing-text-busybox-style-multicall)). Every byte of `libstd`, unwind runtime, allocator, or IPC boilerplate is therefore **multiplied by the number of isolated `std` processes ($N$)**.

---

## 2. Master Taxonomy of Size Levers: Global (`×N`) vs. Per-Service vs. Single-Subsystem

Not all optimizations scale equally. A `45 KiB` per-ELF improvement saves **`180 KiB`** across 4 services and **`225 KiB`** across 5 services; a `40 KiB` crypto offload saves `40 KiB` once in `dabaoski-crypto-svc`.

### 2.1 Global & Toolchain Levers (Multiply Across Every `std` Service ELF — `×N`)

| Lever | Scope | Measured Savings (`4-ELF` Dual-Signed `apps.img` / Per-ELF) | Status in `Dabaoski` | Tradeoffs & Operational Notes | Primary Source |
| --- | :---: | ---: | :---: | --- | --- |
| **1. `[profile.release]` density defaults**<br/>(`opt-level = "z"`, `lto = true`, `codegen-units = 1`) | **Global (`×N`)** | Enables dead-code elimination of unused crypto, BIO and signalling code | **Active** in [`services/Cargo.toml`](../services/Cargo.toml) | Longer release link time; required for all symbol-isolation gates. | [Build Dabaoski](BUILD_AND_FLASH.md#3-build-dabaoski-firmware) |
| **2. `CARGO_PROFILE_RELEASE_PANIC=abort`** *(on prebuilt `1.100.1` sysroot)* | **Global (`×N`)** | **`−164.0 KiB`** on 4-ELF (`856.52 -> 692.52 KiB`); **`−140.0 KiB`** on 3-ELF (`~14–101 KiB/ELF`) | **Production opt-in** (default keeps `unwind` for dev bring-up) | Zero `-Z build-std` required (prebuilt `1.100.1` ships `libpanic_abort`), **but** still leaves **`174.71 KiB`** of prebuilt `libstd` unwind code (`27.18 KiB/ELF`) + unwind tables behind! | [`docs/BUILD_AND_FLASH.md`](BUILD_AND_FLASH.md#4-measured-sizes--dabao-872-kib-app_rram_len-budget-analysis), [`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md#13-quantifying-the-per-elf-fixed-tax-readelf--s--llvm-nm---size-sort) |
| **3. `-Z build-std=std,panic_abort -Z build-std-features=`** *(C1)* | **Global (`×N`)** | **`−204.00 KiB`** on top of `1.100.1` `panic = "abort"` (**`~−368 KiB`** vs. `1.100.1` `unwind`!; `−42` to `−76 KiB/ELF`) | **Verified offline** (`apps.uf2` passes `dabao_flash.py verify`; awaiting HIL boot test) | Eliminates 100% of `gimli`/`unwinding`/`rust_eh_personality`/`.eh_frame*`/`.gcc_except_table` (`174.71 KiB`) + cross-`std` LTO/`opt-level="z"` (`31.79 KiB`). **Full formatted panic messages preserved.** Must override `-Z build-std-features=` (default features pull `+29.2 KiB` of `backtrace`/`get_env_store` `HashMap`). | [`docs/LIBSTD_ABORT_EXPERIMENT.md`](LIBSTD_ABORT_EXPERIMENT.md#21-four-service-comparison-across-all-five-configurations) |
| **4. `+ -Z build-std-features=optimize_for_size`** *(C2 — Recommended)* | **Global (`×N`)** | **`−220.00 KiB`** vs. `1.100.1` `panic = "abort"` (**`−16.00 KiB`** beyond C1; `−44` to `−88 KiB/ELF`) | **Verified offline** on `+nightly` & `+stable 1.99.0` (`RUSTC_BOOTSTRAP=1`) | Uses size-optimized `core`/`alloc`/`std` formatting/sorting paths while keeping **100% of formatted panic strings** and **100% of 4-ELF MMU isolation**. Works on pinned stable `1.100.1` once `rust-src` is added. | [`docs/LIBSTD_ABORT_EXPERIMENT.md`](LIBSTD_ABORT_EXPERIMENT.md#21-four-service-comparison-across-all-five-configurations) |
| **5. `+ -Z panic-immediate-abort`** (`CARGO_PROFILE_RELEASE_PANIC=immediate-abort`, *C3 — Max Density*) | **Global (`×N`)** | **`−380.00 KiB`** vs. `1.100.1` `panic = "abort"` (**`−160.00 KiB`** beyond C2; **`−53.0%` `dec`**; `−72` to `−137 KiB/ELF`) | **Verified offline** (`apps.img = 352.52 KiB`, `+520.23 KiB` free!) | Replaces panic hooks and `.rodata` panic strings (`−71.6 KiB` `.rodata`) with 2-byte RISC-V `unimp` (`0x0000`) traps (`IllegalInstruction` -> kernel logs PID + EPC; requires offline `llvm-addr2line` symbolization). | [`docs/LIBSTD_ABORT_EXPERIMENT.md`](LIBSTD_ABORT_EXPERIMENT.md#42-important-caveats--tradeoffs) |

### 2.2 Per-Service Architecture, Threading, IPC & Packaging Levers (Multiply Across Adopting ELFs)

| Lever | Scope | Measured Savings | Status in `Dabaoski` | Tradeoffs & Operational Notes | Primary Source |
| --- | :---: | ---: | :---: | --- | --- |
| **6. Native `xous::create_thread_1` instead of `std::thread::spawn`** | **Per-ELF (`×N`)** | **`~−38 KiB` per ELF** | **Active** in `dabaoski-presence-svc` (HW monitor + `signal-serial-rx` threads) | Avoids pulling `std::thread::Builder`, `std::env`, `HashMap<OsString, OsString>`, and `SipHasher` into services that only need a bare worker thread. Note: under C1/C2 (`-Z build-std-features=` disabling `backtrace`), `std::env` is also no longer dragged in by panics, while `std::thread::spawn` still pulls thread-name/builder scaffolding. | [`services/dabaoski-presence-svc/README.md`](../services/dabaoski-presence-svc/README.md#measured-rv32imac-sizes-rustc-11001-opt-level--z-lto--true-cgu--1), [`presence-without-async.mdx`](file:///home/rektide/r/le-baoski/campaign/presence-without-async.mdx) |
| **7. Direct `xous::MemoryRange` + fixed LE wire codecs vs. `xous_ipc::Buffer` (`rkyv`)** | **Per-ELF (`×N`)** | **`~−4.6` to `−18.5 KiB` per ELF** *(e.g. `dabaoski-crypto-svc`'s `rkyv` `dispatch_rkyv` alone measured `14,590 B`; `rkyv`+`bytecheck`+`xous-ipc` totals `4.6–18.5 KiB/ELF`)* | **Design pattern** (`docs/DEVELOPMENT.md`; note working-copy `rkyv` refactor in `store`/`crypto` trades density for `xous-core` idiom alignment) | Fixed little-endian codecs (`<= 4 KiB` single-page) eliminate `rkyv`/`bytecheck` derive bloat on multi-variant IPC enums and enable explicit `volatile_clear()` scrubbing on `Drop`. Note: `xous-names`/`ticktimer`/`usb-bao1x` still link a base `~4.6–6.5 KiB` of `rkyv` in any `std` service that calls them. | [`docs/DEVELOPMENT.md`](DEVELOPMENT.md#how-dabaoski-uses-xous-os-ipc), [`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md#13-quantifying-the-per-elf-fixed-tax-readelf--s--llvm-nm---size-sort) |
| **8. Scalar Xous IPC funnel for cross-service events/signals** | **Per-caller (`×N`)** | **`~0.1–0.3 KiB`/caller** vs. `+4–8 KiB`/caller (direct `usb-bao1x`) or `+48–88 KiB` (dedicated 5th ELF) | **Recommended pattern** (`PresenceEvent` local SID already uses scalar IPC) | Zero `rkyv` and zero `usb-bao1x` in callers; preserves single-writer CDC-ACM framing safety inside `dabaoski-presence-svc` (or `dabaoski-ctap-svc` in T3). | [`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md#51-comparing-cross-cutting-ipc-patterns) |
| **9. Synchronous blocking Xous threads (zero async executor)** | **Per-ELF (`×N`)** | Avoids async runtime (`tokio`/`embassy`/future state machines) entirely | **Active** across all 4 services | Xous preemptively schedules OS threads; `xous::receive_message` sleeps at 0% CPU when idle. | [`docs/XOUS_ARCHITECTURE.md`](XOUS_ARCHITECTURE.md#what-we-are-doing-well-in-xous), [`presence-without-async.mdx`](file:///home/rektide/r/le-baoski/campaign/presence-without-async.mdx) |
| **10. `IniF` `align_off` ascending ordering + `--detached-offset 2494464`** | **Packager (`apps.uf2`)** | Saves **`~4 KiB` per mismatched phase transition** (`0x0f4` before `0x0f8` costs `4 B` vs. `4,092 B` reversed; `0x0f4` before `0x118` costs `36 B` vs. `4,060 B` reversed) | **Active** in [`scripts/package_apps.sh`](../scripts/package_apps.sh) (`store`, `presence`, `crypto`, `ctap`) | Every `IniF` ELF pads up to a 4 KiB multiple (~`2 KiB` avg rounding per ELF) and preserves `virt & 0xFFF == phys & 0xFFF`. Always list smaller `align_off` ELFs first (matters for `#![no_std]` mixed images and C3 `immediate-abort` where `store`/`presence` drop to `0x0f4` while `crypto`/`ctap` stay `0x0f8`). | [`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md#33-inif-xip-execution--exact-4-kib-page-alignment-padding-overhead), [`docs/LIBSTD_ABORT_EXPERIMENT.md`](LIBSTD_ABORT_EXPERIMENT.md#42-important-caveats--tradeoffs) |
| **11. `#![no_std]` `#![no_main]` Xous service** | **Per-ELF** | `2,928 B` (`4.0 KiB` `IniF`) bare; `6,744 B` (`8.0 KiB` `IniF`) w/ `dabaoski-signal` JSONL (`−80 KiB` vs. C0, `−40 KiB` vs. C2, only **`−12 KiB` vs. C3!**) | **Evaluated via probes** (not used in production services) | Works out of the box on `riscv32imac-unknown-xous-elf`, **but** `xous-api-names`, `xous-api-ticktimer`, `usb-bao1x`, and `bio-lib` all hard-depend on `std`+`rkyv`. Practical only for pure-MMIO / raw-SID daemons. | [`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md#23-what-experiment-b-proves-about-no_std-xous-services-and-what-you-give-up) |

### 2.3 Single-Subsystem, Hardware-Offload & Feature-Gated Levers (`×1` ELF)

| Lever | Target Service | Measured Delta | Status | Notes & Source |
| --- | --- | ---: | :---: | --- |
| **12. Hardware SCE ComboHash SHA-2 (`dabaoski-xous-sha2`)** | `dabaoski-crypto-svc` | **`−41.6 KiB`** MiniELF (**`−40.0 KiB`** RRAM) | **Default ON** on `board-dabao` | Eliminates **100%** of software `sha2::` symbols in `dabaoski-crypto-svc` (`HwSha256` + `HwSha384` drive message hashing + RFC 6979 DRBG; boot NIST KAT). Literally paid 1-for-1 for ML-DSA-44/65. Opt-out via `software-sha2`. ([`BUILD_AND_FLASH.md`](BUILD_AND_FLASH.md#4-service-isolated-crypto-vault--hardware-combohash-sha-2-spike-baosk-uyc4), [`combohash-sha2.mdx`](file:///home/rektide/r/le-baoski/campaign/combohash-sha2.mdx)) |
| **13. Hardware RISC-V `Zkn` AES-256** | `dabaoski-crypto-svc` | **`112` `aes32*` instructions (`882 B` `.text`)**, zero T-tables | **Default ON** (`bao1x`) | Replaces kilobytes of constant-time software AES / T-table `.rodata`; strictly confined to `dabaoski-crypto-svc` (`0` `aes::` symbols in `dabaoski-ctap-svc`). ([`zkn-aes.mdx`](file:///home/rektide/r/le-baoski/campaign/zkn-aes.mdx)) |
| **14. Compact software crypto (`RUSTFLAGS='--cfg aes_backend_soft="compact" --cfg sha2_backend_soft="compact"'`)** | `dabaoski-ctap-svc` *(and any `software-sha2` build)* | **`−48.0 KiB`** RRAM (`−50.5 KiB` `abort` / `−50.9 KiB` `unwind` on earlier 3-ELF software-crypto build; also trims `dabaoski-ctap-svc`'s `LocalSha256`) | **Opt-in `RUSTFLAGS`** | Disables manual round unrolling in RustCrypto `aes 0.9.4` and `sha2 0.11.3`. Zero source changes; orthogonal to `-Z build-std`. ([`BUILD_AND_FLASH.md`](BUILD_AND_FLASH.md#4-measured-sizes--dabao-872-kib-app_rram_len-budget-analysis)) |
| **15. Direct `"_TRNG manager_"` IPC (`dabaoski-xous-trng`)** | All 4 services | `0` `chacha8` software CSPRNG symbols | **Default ON** | Avoids pulling a redundant userspace CSPRNG crate on top of Baochip-1x's hardware TRNG + continuous CRNGT. ([`XOUS_ARCHITECTURE.md`](XOUS_ARCHITECTURE.md#2-staying-on-upstream-signed-xous-vs-forking-xous-core-baosk-kg6)) |
| **16. Presence backend selection (`gpio-presence` vs. `bare-presence`/`bio-presence`)** | `dabaoski-presence-svc` | **`−23.3 KiB`** (`gpio-presence` vs. BIO); `0` `ws2812` symbols in `bare-presence` | **Feature-gated** | Switching to plain GPIO (`PB1`/`PB5`) lets LTO strip 100% of `bio-lib`. `dev-auto-presence` strips `IoxHal` too (`−28.6 KiB`, bring-up only!). ([Input options](FEATURES.md#choose-your-input), [`dabaoski-presence-svc/README.md`](../services/dabaoski-presence-svc/README.md#measured-rv32imac-sizes-rustc-11001-opt-level--z-lto--true-cgu--1)) |
| **17. Wire-codec crossover (`dabaoski-signal`)** | `dabaoski-presence-svc` | TX-only: `kv` **`+4.45 KiB`** ≈ `jsonl` `+4.51 KiB` < `postcard` `+5.93 KiB`<br/>Bidirectional Tuning+RX: **`postcard`+COBS `+11.05 KiB`** beats `kv` (`+14.26 KiB`) & `jsonl` (`+14.48 KiB`) by **`3.2–3.4 KiB`** | **Feature-gated** (`0 B` when OFF) | Use `kv`/`jsonl` for tiny TX-only status logs; switch to `postcard`+COBS whenever `signal-serial-rx` + `signal-serial-tuning` are enabled (avoids text command parser + format strings). ([`XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md#52-measured-wire-encoding--feature-ceiling-cost-matrix-panic--abort)) |
| **18. Opt-in crypto & protocol feature gates** | `dabaoski-crypto-svc`, `dabaoski-ctap-svc` | `ed25519`: `+57.1 KiB` crypto + `+1.45 KiB` ctap<br/>`ml-dsa`: `+43.5 KiB` crypto (`+40.0 KiB` RRAM)<br/>`signal-hid-keepalive`: `+1.33–1.56 KiB` ctap<br/>`signal-scroll-lock`: `+2.95 KiB` standalone / `+2.14 KiB` marginal | **All OFF by default** (`0 B` linked when disabled) | Strict compile-time gating guarantees zero dead feature weight in minimal builds. ([`FEATURES.md`](FEATURES.md)) |
| **19. Future lever: `HwSha512`-backed RFC 8032 Ed25519** | `dabaoski-crypto-svc` | **`~−18 KiB`** *(projected)* | **Unbuilt** (`HwSha512` already KAT-verified in `dabaoski-xous-sha2`) | Replacing `ed25519-compact`'s unrolled software SHA-512 with `dabaoski-xous-sha2::HwSha512` would shrink `ed25519` from `+57.1 KiB` to `~+39 KiB`. ([`combohash-sha2.mdx`](file:///home/rektide/r/le-baoski/campaign/combohash-sha2.mdx)) |

### 2.4 Runtime Stack & SRAM Density Levers (Complementary to `APP_RRAM_LEN`)

- **`#[inline(never)]` stack-frame isolation for Xous's 128 KiB thread stack:** On RV32IMAC, inlining large PQC arrays into a shared IPC dispatcher causes silent stack blowups. Splitting `ml_dsa_expand_seed` and `ml_dsa_sign_expanded_randomized` with `#[inline(never)]` cut `CryptoVault::dispatch_wire`'s stack frame from **`85.33 KiB` -> `2.44 KiB`** (avoiding an immediate `~188 KiB` overflow on Xous's `DEFAULT_STACK_SIZE = 128 KiB`; see [`docs/XOUS_ARCHITECTURE.md`](XOUS_ARCHITECTURE.md#upgrade-b--isolated-signing--key-vault-service-dabaoski-crypto-svc-baosk-uyc2--implemented)).
- **Tiny writable `.data`/`.bss` (`< 1 KiB`/service):** Because every `Dabaoski` service holds only `472–588 B` of `.data` and `80–152 B` of `.bss`, each process consumes just **1 SRAM page (`4 KiB`)** for static globals alongside demand-paged stack/heap.

---

## 3. Revised Xous Multi-Service Architecture Calculus (Topologies T1–T7 Revisited)

### 3.1 How the `std` Service Floor Collapse Changes Everything

The single biggest architectural constraint documented in [`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md) was the **`84.0–88.0 KiB`** per-process `std` floor (`96–104 KiB` under `unwind`), which made a 5th `std` service unaffordable and forced serious consideration of merging `dabaoski-presence-svc` into `dabaoski-ctap-svc` (Topology 3) whenever `ed25519` + `ml-dsa` + `ctap22` + full signalling were combined.

Rebuilding `libstd` via `-Z build-std=std,panic_abort` cuts that per-service floor in half (**C2**) or by **83%** (**C3**):

```mermaid
flowchart LR
  subgraph Floor["Minimal std Xous Daemon Floor (probe-std-svc: std + xous + xous-names + log-server)"]
    direction TB
    f_unw["Prebuilt 1.100.1 (unwind)<br/>97.8 KiB dec / 96.0 KiB IniF"]
    f_c0["C0: Prebuilt 1.100.1 (abort)<br/>84.7 KiB dec / 84.0 KiB IniF"]
    f_c2["C2: build-std + optimize_for_size (abort)<br/>42.9 KiB dec / 44.0 KiB IniF (-49.4%)"]
    f_c3["C3: build-std + immediate-abort<br/>14.1 KiB dec / 16.0 KiB IniF (-83.3%)"]
    f_nostd["Reference: #![no_std] daemon<br/>2.9 KiB dec / 4.0 KiB IniF"]
    f_unw -->|"CARGO_PROFILE_RELEASE_PANIC=abort"| f_c0
    f_c0 -->|"-Z build-std=std,panic_abort<br/>+ optimize_for_size"| f_c2
    f_c2 -->|"-Z panic-immediate-abort"| f_c3
    f_c3 -.->|"drop std/rkyv/names"| f_nostd
  end
```

### 3.2 Revised 7-Topology Matrix (Dual-Signed `apps.img` w/ Full Signalling + Keepalive vs. `872.75 KiB` `APP_RRAM_LEN`)

All figures below include the `768 B` Ed25519 sigblock, `3,856 B` SLH-DSA signature, `4,096 B` multi-ELF `XArg` header (omitted for 1-ELF T5), and **`+14.5 KiB`** for full bidirectional USB signalling + Scroll Lock + CTAP HID keepalive (conservatively using C0's measured marginal delta across C2/C3 as well; actual C2/C3 signalling deltas are slightly smaller). **T2** baselines are directly measured (`732.52 KiB` C0 / `512.52 KiB` C2 / `352.52 KiB` C3); T1 and T3–T6 derive cleanly by adding or subtracting the directly measured `probe-std-svc` floor (`~84 KiB` C0 / `~44 KiB` C2 / `~16 KiB` C3) plus unique domain payload.

| Topology | ELFs | C0 Prebuilt `1.100.1` (`panic=abort`) | **C2 `-Z build-std` + `optimize_for_size` (`panic=abort`)** | **C3 `-Z build-std` + `immediate-abort`** | Architectural Verdict After `build-std` |
| --- | :---: | :---: | :---: | :---: | --- |
| **T1: 5-ELF Dedicated Signal (`std`)**<br/>`store` + `presence` + `signal` + `crypto` + `ctap` | 5 | `~832 KiB` (`+40 KiB` free)<br/>*Tight; overflows w/ `ed25519`* | **`~576 KiB`** (**`+297 KiB` free!**)<br/>*66% of budget* | **`~385 KiB`** (**`+488 KiB` free!**)<br/>*44% of budget* | **Now completely viable on stock `xous.uf2`!** Still unnecessary unless CDC-ACM signalling ever needs separate isolation from `presence`, because scalar funneling into `presence` (T2) remains simpler and saves `~48 KiB`. |
| **T2: Current 4-ELF *(Recommended)***<br/>`store` + `presence(+signal)` + `crypto` + `ctap(+keepalive)` | 4 | `~747 KiB` (`+126 KiB` free)<br/>*Measured base `732.52 KiB`* | **`~527 KiB`** (**`+346 KiB` free!**)<br/>*Measured base `512.52 KiB` (`58.7%`)* | **`~367 KiB`** (**`+506 KiB` free!**)<br/>*Measured base `352.52 KiB` (`40.4%`)* | **Clear winner.** Preserves **all 3 high-value MMU boundaries** (keys, RRAM/WrapKey, physical UP isolated from USB/CBOR) and comfortably fits *every* optional crypto + CTAP2.2 + signalling feature simultaneously! |
| **T3: 3-ELF "I/O-Merged"**<br/>`store` + `crypto` + `ctap(+presence+signal)` | 3 | `~657 KiB` (`+216 KiB` free)<br/>*Saved `~90 KiB` vs. T2* | **`~483 KiB`** (**`+390 KiB` free**)<br/>*Saves only `~44 KiB` vs. T2* | **`~351 KiB`** (**`+522 KiB` free**)<br/>*Saves only `~16 KiB` vs. T2* | **No longer needed for RRAM headroom.** Under C2/C3, merging `presence` into `ctap` trades away UP-vs-USB MMU isolation for only `~16–44 KiB`—adopt only if single-process USB ergonomics outweighs UP isolation. |
| **T4: 2-ELF "Vault + App"**<br/>`vault(crypto+store)` + `app(ctap+presence+signal)` | 2 | `~557 KiB` (`+316 KiB` free) | **`~435 KiB`** (**`+438 KiB` free**) | **`~331 KiB`** (**`+542 KiB` free**) | Emergency valve only; C2/C3 already deliver T4-class headroom (`+346` to `+506 KiB`) inside full 4-ELF T2. |
| **T5: 1-ELF Monolithic**<br/>`dabaoski-all` | 1 | `~461 KiB` (`+412 KiB` free) | **`~387 KiB`** (**`+486 KiB` free**) | **`~311 KiB`** (**`+562 KiB` free**) | **Strictly worse than T2+C2/C3:** forfeits 100% of Xous MMU isolation for just `~56 KiB` (C3) to `~140 KiB` (C2). |
| **T6: Hybrid `#![no_std]` Thin Service**<br/>4-ELF w/ `no_std` GPIO `presence` | 4 | `~644 KiB` (`+229 KiB` free) | **`~487 KiB`** (**`+386 KiB` free**) | **`~359 KiB`** (**`+514 KiB` free**) | **Diminishing returns:** under C3 (`probe-std-svc` = `16 KiB`), rewriting a service in `#![no_std]` saves only `~4–12 KiB` while forfeiting `xous-names`, `rkyv`, `bio-lib`, and `usb-bao1x`. |
| **T7: Custom Integrated `xous-core`**<br/>(`baosk-kg6`, inside `2.375–3.227 MiB`) | 4–6+ | `~735 KiB` (`>1.4 MiB` free) | **`~520 KiB`** (`>1.6 MiB` free) | **`~360 KiB`** (`>1.8 MiB` free) | **Never needed for code-size fit on stock FIDO2/PQC.** Reserve strictly for OS-level changes (`UP-10` Scroll Lock fix, `UP-9` FIDO-only USB descriptor, PID-bound `keystore` ACLs, or multi-MB PQC/attestation chains). |

### 3.3 Updated Feature-Growth Ceiling Projection (Inside Stock `872.75 KiB` `APP_RRAM_LEN`)

| Feature Bundle | Added Code (`~KiB`) | T2 (4-ELF) under C0 | **T2 (4-ELF) under C2** | **T2 (4-ELF) under C3** | **T1 (5-ELF) under C2** |
| --- | ---: | :---: | :---: | :---: | :---: |
| Baseline (`es256` + `es384` + `bare-presence`) | `+0 KiB` | `+140.2 KiB` | **`+360.2 KiB`** | **`+520.2 KiB`** | **`+312 KiB`** |
| + Full USB Signalling (`postcard` + RX + Scroll Lock + Keepalive) | `+14.5 KiB` | `+125.7 KiB` | **`+345.7 KiB`** | **`+505.7 KiB`** | **`+297 KiB`** |
| + Daily Driver (`ed25519` + `large-blobs-4k` + `ctap22`) | `+85.0 KiB` | `+55.2 KiB` | **`+275.2 KiB`** | **`+435.2 KiB`** | **`+227 KiB`** |
| + **Everything** (`ed25519` + `ml-dsa` + `large-blobs-4k` + `ctap22` + full signal) | `+129.0 KiB` | `+11.2 KiB` *(razor thin)* | **`+231.2 KiB` (comfortable!)** | **`+391.2 KiB` (abundant!)** | **`+183 KiB` (fits!)** |

**Strategic conclusion:** With C2 (`-Z build-std=std,panic_abort -Z build-std-features=optimize_for_size`), **you do not have to choose between Xous MMU privilege separation and feature richness**. Even a **5- or 6-service** microkernel design now fits comfortably inside stock upstream-signed Dabao `APP_RRAM_LEN`—making fine-grained process isolation (e.g., future isolated attestation, PQC, or telemetry services) an active architectural strength rather than an RRAM liability.

---

## 4. Practical Optimization Playbook, Verification & Pitfalls

### 4.1 Progressive Optimization Ladder

The size deltas here compare earlier four-service builds. The builder now
defaults to eight services with Ed25519 and encrypted large blobs. See
[current recipes](FEATURES.md#what-ships-by-default) for the comparison.

1. **Stage 0 — Bring-up / Debug (`1.100.1` default `panic = "unwind"`):** Keep full stack backtraces over UART2 while developing new IPC protocols or hardware drivers (`856.52 KiB` for 4-ELF HW ComboHash, `+16.2 KiB` free).
2. **Stage 1 — Stable Zero-Setup Release (`1.100.1` + `CARGO_PROFILE_RELEASE_PANIC=abort`):** Reclaims **`164.0 KiB`** immediately (`692.52 KiB` pre-`rkyv` / `732.52 KiB` w/ WC `rkyv`) with zero extra toolchain components; optionally add `RUSTFLAGS='--cfg aes_backend_soft="compact" --cfg sha2_backend_soft="compact"'` for extra software-crypto savings.
3. **Stage 2 — Debugging / UART2 Development Profile (`scripts/build_services.sh --profile c2`):** `-Z build-std=std,panic_abort -Z build-std-features=optimize_for_size` + `panic = "abort"` reclaims **`220.00 KiB`** beyond Stage 1 (`512.52 KiB` dual-signed, **`+360.23 KiB` free**) while preserving full formatted panic messages over UART2 `xous-log`. Use C2 whenever actively debugging a panicking service over UART2.
4. **Stage 3 — Adopted Running-Device Profile (`scripts/build_services.sh --profile c3`, Default):** Adds `-Z panic-immediate-abort` + `CARGO_PROFILE_RELEASE_PANIC=immediate-abort`, reclaiming **`380.00 KiB`** beyond Stage 1 (`352.52 KiB` baseline / **`365 KiB`** with `google/OpenSK@7d889497` + full Postcard+COBS + Tuning + RX + Reboot + HID Keepalive — **`+507–520 KiB` free**, **`16 KiB`** minimal `std` service floor!). Strips panic strings/paths from `.rodata` while keeping normal `log::info!`/`warn!` and `dabaoski-signal` `Fault` events 100% intact.

> **Live Dabao `X6PKYD` C3 Silicon Verification (2026-12-15 — PASSED):** Built all 4 services under C3 (`store` `46,553 B`, `presence` `53,396 B`, `crypto` `89,262 B`, `ctap` `163,900 B` = **`365 KiB`** dual-signed `apps-c3.img`, `41.8%` of `APP_RRAM_LEN`), flashed in **2.3 s** (1,459 UF2 blocks), booted first try on stock `xous.uf2` (`1d50:6197`), and passed `dabaoski-monitor --wire postcard` (`ping`, `status`, `level tuning`, `PB12 cap` `base=51 raw=53`, `blink 3x120/240`, `wink`, `level status`) plus `CTAPHID_INIT` (3.8 ms) and 3× `CTAPHID_PING` (3.9–4.0 ms).

```bash
# Adopted running-device C3 build + packaging (default profile in scripts/build_services.sh):
./scripts/build_services.sh --profile c3 --offline
./scripts/package_apps.sh --out-name apps-c3

# Switch to C2 when debugging panics over UART2:
./scripts/build_services.sh --profile c2 --offline
```

### 4.2 Standard Size & Symbol Audit Commands

```bash
# 1. Per-ELF text / data / bss / dec breakdown
llvm-size services/target/riscv32imac-unknown-xous-elf/release/dabaoski-{store,presence,crypto,ctap}-svc

# 2. Verify zero unwind sections (.gcc_except_table / .eh_frame_hdr / .eh_frame) and inspect align_off
readelf -SW services/target/riscv32imac-unknown-xous-elf/release/dabaoski-presence-svc \
  | grep -E "rodata|except|eh_frame|text|data|bss"

# 3. Verify zero unwind symbols (gimli / unwinding / rust_eh_personality)
llvm-nm -C --size-sort services/target/riscv32imac-unknown-xous-elf/release/dabaoski-presence-svc \
  | grep -iE "gimli::|unwinding::|rust_eh_personality" || echo "ZERO UNWIND SYMBOLS"

# 4. Verify hardware crypto & isolation gates (0 software sha2 in crypto; 0 p256/p384/aes in ctap; 112 Zkn aes32* insns)
llvm-nm -C services/target/riscv32imac-unknown-xous-elf/release/dabaoski-crypto-svc | grep "sha2::" || echo "CLEAN"
llvm-nm -C services/target/riscv32imac-unknown-xous-elf/release/dabaoski-ctap-svc | grep -E "p256|p384|aes::" || echo "CLEAN"
llvm-objdump -d services/target/riscv32imac-unknown-xous-elf/release/dabaoski-crypto-svc | grep -c "aes32"

# 5. Package, dual-sign, and offline-verify all IniF RRAM offsets (guards UP-1 and emcc trap)
scripts/package_apps.sh --xous-core /path/to/xous-core
```

### 4.3 Operational Gotchas to Keep in Mind

- **Always override `-Z build-std-features=` (or `=optimize_for_size`):** Omitting `-Z build-std-features` leaves `sysroot`'s default `panic-unwind` / `backtrace` enabled, costing `+29.2 KiB` across 4 ELFs (`get_backtrace_style` + `get_env_store` `HashMap`).
- **Offline `-Z build-std` vendoring:** When building `--offline` without `dlmalloc-0.2.14`, `unwinding-0.2.10`, and `rustc-literal-escaper-0.0.8` in `~/.cargo/registry`, point Cargo at `$SYSROOT/lib/rustlib/src/rust/library/vendor/*` via `--config patch.crates-io.<crate>.path=...` (exact recipe in [`docs/LIBSTD_ABORT_EXPERIMENT.md`](LIBSTD_ABORT_EXPERIMENT.md#51-recommended-build-command-c2-22000-kib-full-panic-messages-preserved)).
- **PDDB `std::fs` caveat:** Vanilla upstream `rust-src` omits `betrusted-io/rust`'s PDDB-backed `std::fs` PAL. Dabao has `PDDB_LEN = 0` and `Dabaoski` never calls `std::fs` on-target, so Dabao is unaffected; Precursor/Baosec apps using `std::fs` against PDDB must compile `betrusted-io/rust`'s patched `library/` sources instead.
- **`emcc` `PATH` guard:** Strip any directory containing a lazy `emcc` shim (`/usr/local/bin`, `~/.local/share/mise/shims`) before building host `libc` build scripts or `xous-sign-image` (automated in [`scripts/package_apps.sh`](../scripts/package_apps.sh)).
- **Multi-ELF `UP-1` offset (`--detached-offset 2494464`):** Never package multi-ELF Dabao apps with unmodified `xous-app-uf2`; always use `scripts/package_apps.sh` and verify with `scripts/dabao_flash.py verify` ([`docs/UPSTREAM_ISSUES.md`](UPSTREAM_ISSUES.md#up-1-multi-elf-detached-appsuf2-off-by-0x1000-inifload_offset-bug)).

---

## 5. Cross-Referenced Corpus Map

| Document | Role in the Sizing & Architecture Corpus |
| --- | --- |
| **[`docs/LIBSTD_ABORT_EXPERIMENT.md`](LIBSTD_ABORT_EXPERIMENT.md)** | Deep dive, exact section/symbol audit, `_start` disassembly, ABI parity verification, and exact build recipes for the `-Z build-std=std,panic_abort` / `optimize_for_size` / `immediate-abort` experiment (`−204` to `−380 KiB`). |
| **[`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md)** | Original empirical probe ladder (`std` vs. `#![no_std]`), `xous-core@ce9a96e16` loader XIP / single-PID ownership / `CreateProcess` verification, cross-cutting IPC funnel analysis, and baseline 7-topology matrix (whose per-ELF floor is updated by Section 3 above). |
| **[`docs/BUILD_AND_FLASH.md`](BUILD_AND_FLASH.md)** | Authoritative end-to-end Dabao build, packaging, flashing, and verification runbook, including the original 3-ELF and 4-ELF `panic = "unwind"` vs. `panic = "abort"`, compact AES/SHA-2 (`−48 KiB`), and HW ComboHash (`−41.6 KiB`) measurement tables. |
| **[`docs/FEATURES.md`](FEATURES.md)** | Mix-and-match Cargo feature catalog and exact per-feature RV32IMAC deltas (`ed25519`, `ml-dsa`, `gpio-presence`, `large-blobs-*`, `ctap22-*`, `signal-*`) plus Recipes A–D. |
| **[`docs/XOUS_ARCHITECTURE.md`](XOUS_ARCHITECTURE.md)** | Microkernel trust boundaries, capability sealing (`max_conns = Some(1)`), ML-DSA stack-frame analysis (`85.33 -> 2.44 KiB`), and criteria for deferring `baosk-kg6`. |
| **[`docs/DEVELOPMENT.md`](DEVELOPMENT.md)** | 3-tier host/RV32/HIL workflow, direct `MemoryRange` vs. `xous_ipc::Buffer` (`rkyv`) tradeoffs, and offline symbol/instruction inspection commands. |
| **[`services/dabaoski-presence-svc/README.md`](../services/dabaoski-presence-svc/README.md)** | Native `xous::create_thread_1` (`−38 KiB`) measurement, `gpio-presence` (`−23 KiB`), and complete serial/Scroll-Lock wire-encoding size matrix. |
| **[`design/service-decomposition/proposal0.gem4n.md`](../design/service-decomposition/proposal0.gem4n.md)** | Exploratory multi-service decomposition proposal leveraging C2/C3's 44 KiB / 16 KiB `std` floor for reusable Dabao platform services (`dabao-ctl`, `dabao-indicator`, `dabao-hil`) and Option 1–4 topologies. |
| **[`scripts/build_services.sh`](../scripts/build_services.sh)** | Unified C0/C2/C3 RV32IMAC build wrapper (`--profile c3` default, automatic `emcc` PATH guard and offline `rust-src` vendor patching). |
| **[`docs/DAILY_DRIVER_FIDO2.md`](DAILY_DRIVER_FIDO2.md)** | Daily-driver Linux FIDO2/OpenSSH/PAM/LUKS recipe (Recipe B+) and 44 KiB RRAM resident-key capacity guidance. |
| **[`upstream-signed-recipes-and-hil.mdx`](file:///home/rektide/r/le-baoski/campaign/upstream-signed-recipes-and-hil.mdx)**, **[`combohash-sha2.mdx`](file:///home/rektide/r/le-baoski/campaign/combohash-sha2.mdx)**, **[`zkn-aes.mdx`](file:///home/rektide/r/le-baoski/campaign/zkn-aes.mdx)**, **[`presence-without-async.mdx`](file:///home/rektide/r/le-baoski/campaign/presence-without-async.mdx)**, **[`rram-encrypted-kv-store.mdx`](file:///home/rektide/r/le-baoski/campaign/rram-encrypted-kv-store.mdx)** | Long-form technical essays in `~/r/le-baoski/campaign/` documenting hardware offload, RRAM sharding, and zero-async design decisions. |
