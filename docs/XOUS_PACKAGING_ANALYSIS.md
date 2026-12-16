---
type: analysis
title: "Xous Packaging & Multi-Service Size-Tradeoff Analysis for Dabaoski"
description: "Empirical RV32IMAC size breakdown, std vs no_std floors, Xous loader/multicall/CreateProcess verification, 7-topology tradeoff matrix, and cross-cutting USB signalling placement recommendations inside Dabao's 872.75 KiB APP_RRAM_LEN."
resource: "/docs/XOUS_PACKAGING_ANALYSIS.md"
status: current
date: 2026-12-15
author: "Xous Packaging Architect (Antigravity)"
sources:
  - resource: "opencode://ses_d82e1c7bcffeKrGhIMlV8BmaGg"
    title: "Dabaoski naming migration and local link updates"
  - resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9"
    title: "Parent session commissioning the Xous packaging & cross-cutting signalling size-tradeoff analysis under baosk-usb-signal"
  - resource: "agy://2f1feb91-f814-4e8e-84d1-3abd31484597"
    title: "Empirical RV32IMAC builds, std/no_std probe measurements, xous-core@ce9a96e16 loader/kernel inspection, and capstone analysis authoring"
  - resource: "/docs/BUILD_AND_FLASH.md"
    title: "Verified Dabao build, multi-ELF IniF packaging, and 872 KiB RRAM baseline measurements"
  - resource: "/docs/XOUS_ARCHITECTURE.md"
    title: "Existing Xous microkernel trust boundaries and 4-service vault design"
  - resource: "/docs/FEATURES.md"
    title: "Feature catalog and measured USB signalling / crypto / presence deltas"
  - resource: "/docs/UPSTREAM_ISSUES.md"
    title: "Upstream xous-core@ce9a96e16 bugs (UP-1..UP-10) affecting packaging and USB signalling"
---

# Xous Packaging & Multi-Service Size-Tradeoff Analysis for `Dabaoski`

> **Update & consolidated sizing hub:** The prebuilt `1.100.1` `libstd` unwind floor (`84.0–88.0 KiB` per `std` ELF) documented here was subsequently broken open via `-Z build-std=std,panic_abort` in [`docs/LIBSTD_ABORT_EXPERIMENT.md`](LIBSTD_ABORT_EXPERIMENT.md) (reclaiming **`204–380 KiB`** across 4 ELFs and dropping the minimal `std` service floor from `84.0 KiB` to **`44.0 KiB`** / **`16.0 KiB`**). See [`docs/SIZE_OPTIMIZATION.md`](SIZE_OPTIMIZATION.md) for the canonical consolidated lever catalog and the **revised 7-topology architecture matrix** under the new `libstd` floor.

## Executive Summary

Cross-cutting capabilities—USB CDC-ACM virtual-LED signalling, tiered telemetry, captouch tuning, Scroll Lock blinking, and CTAPHID keepalive observation—naturally span multiple `Dabaoski` concerns. In Xous on Baochip Dabao, however, **every additional `std` ELF process carries a steep fixed RRAM tax inside stock `APP_RRAM_LEN = 893,696 B` (`872.75 KiB`)**.

Using offline `rustc 1.100.1` (`riscv32imac-unknown-xous-elf`, `opt-level = "z"`, `lto = true`, `codegen-units = 1`) measurements against both the live 4-service workspace and six dedicated throwaway probes in [`.test-agent/xous-packaging/`](../.test-agent/xous-packaging/README.md), plus source verification of pinned `xous-core@ce9a96e16`, we established five hard empirical facts:

1. **Irreducible `std` service floor is `84.0–88.0 KiB` (`IniF`, `panic = "abort"`) or `96.0–104.0 KiB` (`panic = "unwind"`):**
   - A minimal `std` Xous daemon (`xous` + `xous-names` + `log-server`) measures **`84,654 B` (`dec`) / `86,016 B` (`84.0 KiB` `IniF`)** under `panic = "abort"`, and adding `usb-bao1x::serial_send_nb` + `dabaoski-signal` (JSONL) brings it to **`89,874 B` (`dec`) / `90,112 B` (`88.0 KiB` `IniF`)** (`104.0 KiB` under `panic = "unwind"`).
   - **Hidden root cause:** Even with `CARGO_PROFILE_RELEASE_PANIC=abort`, **every `std` ELF still links `20,452 B` of `gimli` + `unwinding` + `rust_eh_personality` code plus `10–28 KiB` of `.eh_frame*`/`.gcc_except_table`** (~`31–48 KiB` per ELF, ~`130–145 KiB` across 4 ELFs) because `betrusted-io/rust`'s prebuilt `libstd` is compiled with unwinding enabled.
2. **A genuine `#![no_std]` Xous service fits in a single 4 KiB page (`2,928 B` `dec` / `4.0 KiB` `IniF`) — 21× smaller than `std`:**
   - `probe-nostd-svc` compiles directly for `riscv32imac-unknown-xous-elf` with zero custom linker script. Adding `dabaoski-signal` JSONL (`probe-nostd-signal`) is only **`6,744 B` (`8.0 KiB` `IniF`)**.
   - **The ecosystem catch:** Only `xous` itself is `#![no_std]`. Every upstream Xous client crate (`xous-ipc`, `xous-api-names`, `xous-api-ticktimer`, `usb-bao1x`, `bio-lib`) hard-depends on `std` and `rkyv 0.8`. A `#![no_std]` service cannot call `usb-bao1x` or `bio-lib` without hand-rolling raw IPC wire frames.
3. **Xous cannot share `.text` across processes (no busybox-style multicall on stock `xous.uf2`):**
   - Detached `IniF` ELFs **do execute in place (XIP)** directly from RRAM (`loader/src/minielf.rs:310–391`), but both the loader (`loader/src/bootconfig.rs:170–190`) and kernel (`kernel/src/mem.rs:907–976`) enforce **single-PID physical page ownership**.
   - Userspace processes *can* call `SysCall::CreateProcess` (`kernel/src/syscall.rs:1057` has no PID-1 gate), **but** `Process::create` copies the stub into **SRAM** and *moves* (`mm.move_page`) those SRAM pages out of the parent (`kernel/src/services.rs:1383–1457`). It cannot share RRAM XIP pages.
4. **Co-locating signalling in `dabaoski-presence-svc` (+ optional HID keepalive in `dabaoski-ctap-svc`) costs `+4.5–14.9 KiB` instead of `+88–104 KiB`:**
   - Because `dabaoski-presence-svc` already pays the `std` + `xous-names` + `rkyv` + `log-server` floor (`dabaoski_presence_svc` business logic is only **5.09 KiB / 4.4%** of its 114.65 KiB binary), adding `signal-serial-status` (JSONL) adds only **`+4,618 B` (`+4.51 KiB`)**, and enabling the full bidirectional stack (`postcard` + tuning + RX + Scroll Lock + CTAP HID keepalive) adds **`+14,868 B` (`+14.52 KiB`)** total—leaving **`+132.2 KiB`** free in stock `APP_RRAM_LEN`.
5. **Recommended strategy:**
   - **Now (stock `xous.uf2`):** Keep **Topology 2 (Current 4-ELF)** with signalling in `dabaoski-presence-svc` + optional `signal-hid-keepalive` in `dabaoski-ctap-svc`, funneling cross-service status/fault events into `dabaoski-presence-svc` via **scalar Xous IPC** (zero `rkyv` in callers).
   - **Medium-term (simultaneous `ed25519` + `ml-dsa` + `large-blobs-4k` + `ctap22` + full signalling on stock `xous.uf2`):** Adopt **Topology 3 (3-ELF "I/O-Merged": `store` + `crypto` + `ctap(+presence+signal)`)**, reclaiming **`~88–94 KiB`** (`+220.2 KiB` free headroom) and unifying all USB endpoints in one process while preserving the two highest-value MMU isolation boundaries (`dabaoski-crypto-svc` keys and `dabaoski-store-svc` RRAM/wrapping key).
   - **Long-term (`baosk-kg6`):** Move to **Topology 7 (Custom integrated `xous-core`)** only when owning the full OS signing lifecycle or when OS-level fixes (`UP-1..UP-10`, FIDO-only USB descriptor, PID-enforced keystore slot ACLs) are required.

---

## 1. Current 4-Service Baseline & Per-ELF Tax Anatomy

### 1.1 Dabao `APP_RRAM_LEN` Hard Ceiling

From `libs/bao1x-api/src/offsets/dabao.rs:25–27` and `common.rs:13–16` in `xous-core@ce9a96e16`:

| Region / Overhead | Hex / Formula | Exact Bytes | KiB |
| --- | --- | ---: | ---: |
| Total Dabao RRAM storage (`0x6000_0000..0x603D_A000`) | `RRAM_STORAGE_LEN = 0x3D_A000` | `4,038,656 B` | `3,944.00 KiB` |
| Stock `xous.uf2` kernel + OS partition (`0x600A_0000..0x6030_0000`) | `APP_RRAM_START - KERNEL_START = 0x26_0000` | `2,490,368 B` | `2,432.00 KiB` (`2.375 MiB`) |
| **Stock detached `apps.uf2` partition (`APP_RRAM_LEN`)** | `0xD_A000 + 768` | **`893,696 B`** | **`872.75 KiB`** |
| Less: Ed25519 signature + jump header (`SIGBLOCK_LEN`) | `0x300` | `−768 B` | `−0.75 KiB` |
| Less: Post-pended SLH-DSA-SHA2-128-24 PQ signature | `SIGNATURE_PQ_LENGTH` | `−3,856 B` | `−3.77 KiB` |
| Less: Multi-ELF `XArg` header page (≥ 2 ELFs, `len > 0x118`) | `0x1000` | `−4,096 B` | `−4.00 KiB` |
| **Net usable `IniF` payload budget (≥ 2 ELFs, dual-signed)** | `APP_RRAM_LEN − 8,720` | **`884,976 B`** | **`864.23 KiB`** |

### 1.2 Measured 4-Service Workspace Baseline (`panic = "abort"`)

Measured offline with `SKIP_TOOLKIT_INSTALL=1 CARGO_PROFILE_RELEASE_PANIC=abort cargo +1.100.1 build --offline --manifest-path services/Cargo.toml --release --target riscv32imac-unknown-xous-elf --no-default-features --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao`:

> **Working-copy transparency note:** At measurement time, the workspace working copy contained uncommitted `rkyv` / `xous-ipc` refactoring edits (`ipc.rs`) in `dabaoski-store-svc` and `dabaoski-crypto-svc`, and `dabaoski-presence-svc`'s `board-dabao` default now enables `bare-presence` (PB12 BIO captouch via `bio-lib`). Both the live working-copy measurements and the prior committed [`docs/BUILD_AND_FLASH.md`](BUILD_AND_FLASH.md#4-measured-sizes--dabao-872-kib-app_rram_len-budget-analysis) pre-`rkyv` / pre-BIO baseline (`705,280 B` raw / `709,136 B` dual-signed) are documented below.

| Service ELF | `llvm-size` `text` | `.data` | `.bss` | `dec` | `PT_LOAD` FileSiz | `SHF_ALLOC` PROGBITS | `align_off` | `IniF` 4 KiB-Padded | Prior Doc MiniELF (`BUILD_AND_FLASH.md`) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: |
| `dabaoski-store-svc` *(w/ WC `rkyv`)* | `127,478 B` | `484 B` | `136 B` | `128,098 B` | `128,242 B` | `127,962 B` | `0x118` | `131,072 B` (`128.0 KiB`) | `136,624 B` (`133 KiB`) |
| `dabaoski-presence-svc` *(`bare-presence`)* | `116,778 B` | `484 B` | `136 B` | `117,398 B` | `117,542 B` | `117,262 B` | `0x118` | `118,784 B` (`116.0 KiB`) | `87,112 B` (`85 KiB`, pre-BIO) |
| `dabaoski-crypto-svc` *(HW SHA-2, WC `rkyv`)* | `183,638 B` | `520 B` | `136 B` | `184,294 B` | `184,438 B` | `184,158 B` | `0x118` | `184,320 B` (`180.0 KiB`) | `180,648 B` (`176 KiB`) |
| `dabaoski-ctap-svc` *(full OpenSK `es384`)* | `298,890 B` | `584 B` | `152 B` | `299,626 B` | `299,786 B` | `299,474 B` | `0x118` | `303,104 B` (`296.0 KiB`) | ~`300 KiB` (post-vault split) |
| **4-ELF Total (loaded payloads)** | **`726,784 B`** | **`2,072 B`** | **`560 B`** | **`729,416 B`** | **`730,008 B`** | **`728,856 B`** (`711.8 KiB`) | — | **`737,280 B`** (`720.0 KiB`) | `704,512 B` (`688.0 KiB`) |
| **+ `XArg` (4 KiB) + Sig (768 B) + SLH-DSA (3,856 B)** | — | — | — | — | — | — | — | **`746,000 B` (`728.52 KiB`)** | `709,136 B` (`692.52 KiB`) |
| **% of `893,696 B` (`872.75 KiB`) / Headroom** | — | — | — | — | — | — | — | **`83.5%` / `+144.2 KiB` free** | `79.4%` / `+180.2 KiB` free |

*(Note on Cargo workspace feature unification: building `-p dabaoski-presence-svc` standalone yields `text=118,828 B` vs `116,778 B` in a full workspace build—a ~2.0 KiB difference from unified `bao1x-api`/`rkyv` feature sets. Marginal feature deltas in Section 5 are measured cleanly against the same `-p` baseline.)*

### 1.3 Quantifying the Per-ELF Fixed Tax (`readelf -S` & `llvm-nm --size-sort`)

Inspecting `SHF_ALLOC` sections and demangled symbol sizes in `dabaoski-presence-svc` and `dabaoski-ctap-svc` reveals exactly where every kilobyte goes:

| Section / Symbol Subsystem | `dabaoski-presence-svc` (`117,398 B`) | `dabaoski-ctap-svc` (`299,626 B`) | `dabaoski-store-svc` (`128,098 B`) | `dabaoski-crypto-svc` (`184,294 B`) | Duplicated per `std` ELF? |
| --- | ---: | ---: | ---: | ---: | :---: |
| **Unwind code (`gimli` + `unwinding` + `rust_eh_personality`)** | **`20,452 B`** (`19.97 KiB`) | **`20,452 B`** (`19.97 KiB`) | **`20,452 B`** (`19.97 KiB`) | **`20,452 B`** (`19.97 KiB`) | **100% duplicated** |
| **Unwind tables (`.gcc_except_table` + `.eh_frame_hdr` + `.eh_frame`)** | **`11,712 B`** (`11.44 KiB`) | **`28,136 B`** (`27.48 KiB`) | **`13,108 B`** (`12.80 KiB`) | **`14,620 B`** (`14.28 KiB`) | **Per-ELF (`libstd` floor ~`9.5 KiB`)** |
| **Rust runtime (`std` + `core` + `alloc` + `compiler_builtins` + `__rustc`)** | `25,491 B` (`24.89 KiB`) | `82,331 B` (`80.40 KiB`) | `26,355 B` (`25.74 KiB`) | `26,153 B` (`25.54 KiB`) | **Base ~`20 KiB` duplicated** |
| **Allocator (`dlmalloc`)** | `4,442 B` (`4.34 KiB`) | `5,346 B` (`5.22 KiB`) | `4,442 B` (`4.34 KiB`) | `4,442 B` (`4.34 KiB`) | **100% duplicated** |
| **`.rodata` (panic/fmt strings + tables)** | `16,136 B` (`15.76 KiB`) | `29,836 B` (`29.14 KiB`) | `18,004 B` (`17.58 KiB`) | `24,560 B` (`23.98 KiB`) | **Base ~`12 KiB` duplicated** |
| **`xous` syscall + `Debug` formatters** (`MemoryMessage`/`ScalarMessage`/`Result`) | `8,180 B` (`7.99 KiB`) | `8,734 B` (`8.53 KiB`) | `8,498 B` (`8.30 KiB`) | `8,270 B` (`8.08 KiB`) | **100% duplicated** |
| **`rkyv` + `bytecheck` + `xous-ipc`** | `6,642 B` (`6.49 KiB`) | `4,986 B` (`4.87 KiB`) | `4,672 B` (`4.56 KiB`) | `18,934 B` (`18.49 KiB`)* | **Shared infra duplicated** |
| **`xous-api-log` (`log-server`)** | `804 B` (`0.79 KiB`) | `~820 B` | `822 B` (`0.80 KiB`) | `~820 B` | **100% duplicated** |
| **Domain payload (hardware / protocol / crypto)** | `bio-lib` `11.60 KiB` + **`dabaoski_presence_svc` `5.09 KiB`** | `opensk` `59.02 KiB` + `dabaoski_ctap_svc` `16.07 KiB` + `sha2` `12.10 KiB` + `sk_cbor` `4.94 KiB` + `dabaoski_env` `4.34 KiB` | `dabaoski_store_svc` `7.04 KiB` + `wasefire` `6.96 KiB` + `dabaoski_store` `6.11 KiB` + AEAD `~3.0 KiB` | `crypto_bigint`/`primeorder`/`p256`/`der`/`ec` `~35 KiB` + `dabaoski_crypto_svc` `5.50 KiB` + `dabaoski_xous_sha2` `3.79 KiB` | Unique to service |

*(\*In `dabaoski-crypto-svc`, the uncommitted working-copy `dispatch_rkyv` function itself is `14,590 B`, reflecting the cost of deriving `rkyv` across multi-variant crypto IPC structs.)*

**Two striking takeaways from this symbol audit:**
1. **`dabaoski_presence_svc` itself is only `5,216 B` (`5.09 KiB`) — `4.4%` of its `117,398 B` binary.** The remaining **95.6%** is `bio-lib` (`11.60 KiB`) plus per-ELF `std`/`gimli`/`dlmalloc`/`xous`/`rkyv` infrastructure.
2. **Prebuilt `libstd` unwind tax (`~130–145 KiB` across 4 ELFs):** Even under `CARGO_PROFILE_RELEASE_PANIC=abort`, every single `std` ELF links the exact same `20,452 B` of `gimli::read::cfi::UnwindTable` (`7,368 B`), `rust_eh_personality` (`2,144 B`), `gimli::read::cfi::EhFrame` (`1,850 B`), and `unwinding::unwinder::frame::Frame::from_context` (`1,776 B`), plus `11.4–27.5 KiB` of unwind tables! Rebuilding `libstd` itself with `panic = "abort"` (either via nightly `-Zbuild-std` or an upstream `betrusted-io/rust` abort sysroot) is an orthogonal **~120–140 KiB** reclaim lever across 4 ELFs that sacrifices **zero** MMU isolation.

---

## 2. Experiments A & B: Measured `std` vs. `#![no_std]` Service Floors

Six isolated probe binaries were built offline in [`.test-agent/xous-packaging/`](../.test-agent/xous-packaging/README.md) with identical flags (`rustc 1.100.1`, `riscv32imac-unknown-xous-elf`, `opt-level = "z"`, `lto = true`, `codegen-units = 1`).

### 2.1 Measured Probe Ladder (`panic = "abort"` vs. `panic = "unwind"`)

| Experiment / Probe | Linked Crates & Behavior | `text` | `.data` | `.bss` | `dec` | `PT_LOAD` FileSiz | `align_off` | `IniF` 4 KiB-Padded | Step Delta (`dec`) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | :---: | ---: | ---: |
| **B1: `probe-nostd-svc`** *(abort)* | `#![no_std]` `#![no_main]`, `xous` raw `CreateServerWithAddress` + scalar loop | `2,928 B` | `0 B` | `0 B` | **`2,928 B`** (`2.86 KiB`) | `3,172 B` | `0x0f4` | **`4,096 B` (`4.0 KiB`)** | *floor* |
| **B2: `probe-nostd-signal`** *(abort)* | `probe-nostd-svc` + `dabaoski-signal` (`level-status`, `wire-jsonl`, `encode_jsonl`) | `6,744 B` | `0 B` | `0 B` | **`6,744 B`** (`6.59 KiB`) | `6,988 B` | `0x0f4` | **`8,192 B` (`8.0 KiB`)** | `+3,816 B` (`+3.73 KiB`) |
| **A1: `probe-std-bare`** *(abort)* | `std` + `xous` only (no `xous-names`, no `log-server`, no `rkyv`) | `66,794 B` | `476 B` | `112 B` | **`67,382 B`** (`65.80 KiB`) | `67,546 B` | `0x114` | **`69,632 B` (`68.0 KiB`)** | **`+64,454 B` (`+62.94 KiB` vs B1!)** |
| **A2: `probe-std-svc`** *(abort)* | `std` + `xous` + `xous-names` (`max_conns=1`) + `log-server` + `log` | `84,042 B` | `484 B` | `128 B` | **`84,654 B`** (`82.67 KiB`) | `84,806 B` | `0x118` | **`86,016 B` (`84.0 KiB`)** | `+17,272 B` (`+16.87 KiB` vs A1) |
| **A3: `probe-std-usb`** *(abort)* | `probe-std-svc` + `usb-bao1x` (`UsbHid::new` + `serial_send_nb` + `rkyv`) | `88,014 B` | `484 B` | `136 B` | **`88,634 B`** (`86.56 KiB`) | `88,778 B` | `0x118` | **`90,112 B` (`88.0 KiB`)** | `+3,980 B` (`+3.89 KiB` vs A2) |
| **A4: `probe-std-usb-signal`** *(abort)* | `probe-std-usb` + `dabaoski-signal` (`level-status`, `wire-jsonl`, `encode_jsonl`) | `89,254 B` | `484 B` | `136 B` | **`89,874 B`** (`87.77 KiB`) | `90,018 B` | `0x118` | **`90,112 B` (`88.0 KiB`)** | `+1,240 B` (`+1.21 KiB` vs A3) |
| *A2u: `probe-std-svc` (unwind)* | Same as A2, default `panic = "unwind"` | `97,112 B` | `556 B` | `128 B` | `97,796 B` (`95.50 KiB`) | — | `0x118` | **`98,304 B` (`96.0 KiB`)** | `+13,142 B` vs A2 abort |
| *A3u: `probe-std-usb` (unwind)* | Same as A3, default `panic = "unwind"` | `103,152 B` | `556 B` | `128 B` | `103,836 B` (`101.40 KiB`) | — | `0x118` | **`106,496 B` (`104.0 KiB`)** | `+15,202 B` vs A3 abort |
| *A4u: `probe-std-usb-signal` (unwind)* | Same as A4, default `panic = "unwind"` | `104,516 B` | `556 B` | `128 B` | `105,200 B` (`102.73 KiB`) | — | `0x118` | **`106,496 B` (`104.0 KiB`)** | `+15,326 B` vs A4 abort |

### 2.2 What Experiment A Proves About a Dedicated 5th `std` `dabaoski-signal-svc`

- Spinning up a dedicated 5th `std` service just to own USB CDC-ACM signalling costs **`88.0 KiB` `IniF` minimum (`panic = "abort"`)** for status-only JSONL—rising to **`~100–104 KiB`** once full `tuning` + `rx` + `scroll-lock` are enabled (and **`~116–120 KiB`** under `panic = "unwind"`).
- Notice how tiny the incremental `usb-bao1x` + `dabaoski-signal` payload actually is once `std` + `xous-names` + `rkyv` are already paid: `A2 -> A4` is only **`+5,220 B` (`+5.10 KiB`)**. Putting that exact logic inside an existing `std` service (`dabaoski-presence-svc`) pays only the `~5 KiB` marginal delta and **avoids `84.0 KiB` of pure duplicate boilerplate**.

### 2.3 What Experiment B Proves About `#![no_std]` Xous Services (and What You Give Up)

- **Feasibility & size:** `#![no_std]` `#![no_main]` works out of the box on the prebuilt `riscv32imac-unknown-xous-elf` target with no custom linker script and no `-Zbuild-std` (compare `xous-core/services/test-spawn/spawn/src/main.rs`). Dropping `std` reclaims **`~82 KiB` per service** (`2,928 B` vs `84,654 B`), collapsing an idle IPC daemon to **1 RRAM page (`4.0 KiB`)**.
- **Ecosystem cliff (verified from `xous-core@ce9a96e16` manifests):**

| `xous-core` Crate | `#![no_std]`? | Blocking Dependencies in `Cargo.toml` |
| --- | :---: | --- |
| `xous` (`xous-rs/Cargo.toml`) | **Yes** | Zero required RV32 deps; raw syscalls (`rsyscall`, `create_server_with_address`, `receive_message`, `map_memory`, `return_scalar*`) work cleanly. |
| `xous-ipc` (`xous-ipc/Cargo.toml`) | **No** | Hard-depends on `rkyv = { features = ["std", "alloc", "bytecheck"] }`. |
| `xous-api-names` (`api/xous-api-names/Cargo.toml`) | **No** | Hard-depends on `xous-ipc` + `rkyv` (`std`, `alloc`). |
| `xous-api-ticktimer` (`api/xous-api-ticktimer/Cargo.toml`) | **No** | Hard-depends on `xous-ipc` + `xous-names` + `rkyv` (`std`, `alloc`). |
| `xous-api-log` (`api/xous-api-log/Cargo.toml`) | **Partial** | Has a `nostd` feature flag, but still lists `xous-ipc` unconditionally in `[dependencies]`. |
| `usb-bao1x` (`services/usb-bao1x/Cargo.toml`) | **No** | Hard-depends on `xous-names`, `ticktimer`, `xous-ipc`, `rkyv` (`std`, `alloc`), `bao1x-api/std`, `locales`. `serial_send_nb()` builds `UsbSerialBinary { d: Vec::from(...) }` and sends it via `rkyv` (`services/usb-bao1x/src/lib.rs:282–298`). |
| `bio-lib` (`libs/bio-lib/Cargo.toml`) | **No** | Hard-depends on `bao1x-hal` (`features = ["std"]`), `xous-names`, `ticktimer`. |

- **Practical implication:** A `#![no_std]` service can easily own **direct MMIO / raw scalar IPC** (for example, a pure GPIO button + LED `dabaoski-presence-svc` mapping IOX registers directly via `xous::map_memory`, registering a well-known 128-bit SID via `create_server_with_address`, or speaking raw `xous::send_message` to `b"xous-name-server"` as `xous-log` itself does at `services/xous-log/src/main.rs:254–258`). It **cannot** directly reuse `bio-lib` (PB12 captouch) or `usb-bao1x` (`serial_send_nb` / `send_keycode`) without reimplementing their `rkyv 0.8` IPC serialization or kernel BIO resource claims by hand.

---

## 3. Experiment C: Xous Loader, Multicall, `CreateProcess`, and `IniF` XIP Reality Check

All claims below are verified directly against pinned `xous-core@ce9a96e16c18aaff69a3a17635c177c3e4026df6`.

### 3.1 Can a Detached `apps.uf2` (`IniF`) Spawn Multiple Processes Sharing `.text` (Busybox-Style Multicall)?

**No.** Three independent architectural invariants block shared-`.text` multicall on stock `xous.uf2`:

1. **Packager emits disjoint payloads per `IniF`:** `tools/src/bin/xous-create-detached-app.rs:58–73` and `tools/src/xous_arguments.rs:163–207` append each `--inif`'s `arg.last_data()` sequentially; there is no aliasing or shared-blob tag.
2. **Single-PID physical page ownership in loader and kernel:**
   - During boot, `loader/src/minielf.rs:366` calls `allocator.map_page(tt, map_phys_addr, virt_page, flags, pid)`, which calls `change_owner(owner, phys)` (`loader/src/bootconfig.rs:170–190`). Every 4 KiB physical page in both RAM (`runtime_page_tracker`) and RRAM (`extra_page_tracker`) has **exactly one `XousPid` owner slot** (`self.extra_page_tracker[...] = XousPid::from(pid)`). Pointing two `IniF` tags at the same RRAM `load_offset` would silently overwrite PID A's ownership with PID B, violating kernel page-reclamation invariants if PID B ever terminates.
   - At runtime, `kernel/src/mem.rs:907–976` (`claim_release_move`) strictly enforces single-PID ownership (`if current_pid != pid { return Err(Error::MemoryInUse) }`), allowing aliasing only *within the same process* (`allow_alias && previous_owner == pid`).
3. **No `argv[0]` / per-instance dispatch metadata in `IniF`:** `loader/src/phase2.rs:51–73` builds each process's initial stack env block (`loader/src/env.rs`) containing only a random `SEED` variable (plus `SWAP_TAG` when swap is enabled). While a custom multicall binary could branch on `xous::current_pid()`, it cannot bypass invariant #2 safely on stock firmware.

### 3.2 Can a Userspace Detached Process Call `xous::create_process` (`SysCall::CreateProcess`)?

**Yes—with a decisive catch that rules it out for RRAM deduplication:**

- **No PID-1 restriction:** `kernel/src/syscall.rs:1057–1059` dispatches `SysCall::CreateProcess(process_init)` directly to `SystemServices::create_process` (`kernel/src/services.rs:473–525`) with **no caller-PID check** (the kernel only guards `PID 3`—Baochip-1x's privileged `keystore` slot—at `services.rs:491–498` and `SWAPPER_PID` at `:485–490`, up to `MAX_PROCESS_COUNT = 64` at `kernel/src/arch/riscv/process.rs:18`).
- **RAM-move semantics, NOT RRAM XIP sharing:**
  - `xous-rs/src/arch/riscv/process.rs:131–151` (`create_process_pre`) allocates fresh `R|W|X` **SRAM** pages (`map_memory(None, None, spawn_stub_rounded, R|W|X)`) and copies `args.stub` into RAM.
  - `kernel/src/arch/riscv/process.rs:513–518` (`Process::create`) transfers `init_data.text` into the child via `services.send_memory(...)` (`kernel/src/services.rs:1383–1457`), which calls `mm.move_page(...)` (`:1443`)—**unmapping those pages from the parent and moving ownership to the child**.
- **Why this cannot save RRAM for `std` services:** Spawning a `std` child via `CreateProcess` requires either embedding a second copy of its image or copying `.text`+`.rodata` into Dabao's **`2 MiB` SRAM** (`HW_SRAM_MEM_LEN = 2,097,152 B`, `utralib/src/generated/bao1x.rs:318`), plus synthesizing the full `AppP`/`EnvB` stack block (`loader/src/env.rs`) expected by Xous `libstd`. It is practical only for tiny `#![no_std]` worker stubs (`services/test-spawn/spawn`).

### 3.3 `IniF` XIP Execution & Exact 4 KiB Page-Alignment Padding Overhead

- **True XIP from RRAM:** In `loader/src/minielf.rs:231–391`, any `IniF` section without `MINIELF_FLG_W` (`.rodata`, `.eh_frame*`, `.gcc_except_table`, `.text`) takes the `else` branch (`:310–391`) and maps **physical RRAM addresses directly (`(image_phys_base + section_map_phys_offset) & !0xFFF`)** into the process's Sv32 page table—consuming **0 bytes of SRAM** for code/rodata! Only writable sections (`MINIELF_FLG_W`: `.data` + `.bss`, typically 1 page = 4 KiB per `std` service) plus stack/heap/page-tables consume SRAM (`:236–309`).
- **Per-ELF 4 KiB padding & phase-alignment math:**
  1. `tools/src/elf.rs:436–438` records each ELF's `alignment_offset = first_alloc_section_va & 0xFFF` so that every XIP section preserves `virt & 0xFFF == phys_rram & 0xFFF` (checked by `loader/src/minielf.rs:102–105`).
  2. `tools/src/tags/inif.rs:72` calls `align_data_up(&self.data, 0)` (`tools/src/tags/mod.rs:28–36`), padding **every ELF's packed payload up to a multiple of `4,096 B`** (`0..4,095 B` padding, averaging `~2 KiB` per ELF; across our 4 services: `737,280 − 728,856 = 8,424 B` / `8.23 KiB` total).
  3. **Phase-transition trap when mixing `no_std` and `std` ELFs:** Because `self.data.len()` is a multiple of `4,096`, the stream position after ELF $k$ has the *same* page phase as ELF $k$'s start (`pos % 4096 == align_off_k`). All `std` ELFs share `align_off = 0x118` (`0 B` inter-ELF gap). However, `probe-nostd-svc` has `align_off = 0x0f4` (6 PHDRs instead of 7). If a `no_std` ELF (`0x0f4`) is placed *after* a `std` ELF (`0x118`), `align_size_up(pos, 0x0f4)` (`tools/src/tags/mod.rs:16–26`) wraps to the next page and wastes **`4,060 B`**; placing `no_std` ELFs **first** (`0x0f4` -> `0x118`) wastes only **`36 B`**.
  4. **Multi-ELF `XArg` header + `UP-1`:** Single-ELF `XArg` is `132 B <= 0x118`, sharing page 0 with ELF 0 (`0 B` extra page). Multi-ELF `XArg` (≥ 2 ELFs, `424 B` for 4 ELFs) exceeds `0x118` and consumes one dedicated `4,096 B` page before ELF 0—which also triggers upstream `UP-1` unless packaged with `xous-create-detached-app --detached-offset 2494464` (see [`docs/UPSTREAM_ISSUES.md`](UPSTREAM_ISSUES.md#up-1-multi-elf-detached-appsuf2-off-by-0x1000-inifload_offset-bug)).

---

## 4. Packaging Topology Tradeoff Matrix (Topologies 1–7)

### 4.1 Architectural Comparison of Key Topologies

```mermaid
flowchart LR
  subgraph T2["Topology 2: Current 4-ELF (Recommended Now)"]
    direction TB
    t2_usb["usb-bao1x (OS)"] --> t2_ctap["dabaoski-ctap-svc<br/>OpenSK + HID Keepalive"]
    t2_ctap -->|IPC max_conns=1| t2_store["dabaoski-store-svc<br/>RRAM 44 KiB + WrapKey"]
    t2_ctap -->|IPC max_conns=1| t2_crypto["dabaoski-crypto-svc<br/>Keys + Zkn + ComboHash"]
    t2_ctap <-->|SID + scalar IPC| t2_pres["dabaoski-presence-svc<br/>Captouch/GPIO + Serial/ScrollLock"]
    t2_pres -->|CDC-ACM / KBD| t2_usb
  end

  subgraph T3["Topology 3: 3-ELF I/O-Merged (Medium-Term)"]
    direction TB
    t3_usb["usb-bao1x (OS)"] <--> t3_ctap["dabaoski-ctap-svc<br/>OpenSK + Presence + All USB Signalling"]
    t3_ctap -->|IPC max_conns=1| t3_store["dabaoski-store-svc<br/>RRAM 44 KiB + WrapKey"]
    t3_ctap -->|IPC max_conns=1| t3_crypto["dabaoski-crypto-svc<br/>Keys + Zkn + ComboHash"]
  end

  subgraph T4["Topology 4: 2-ELF Vault + App"]
    direction TB
    t4_usb["usb-bao1x (OS)"] <--> t4_app["dabaoski-app-svc<br/>OpenSK + Presence + All USB Signalling"]
    t4_app -->|IPC max_conns=1| t4_vault["dabaoski-vault-svc<br/>Keys + Zkn + ComboHash + RRAM 44 KiB"]
  end
```

### 4.2 Quantitative Byte-Budget & Security Comparison (`panic = "abort"`, Dual-Signed w/ SLH-DSA)

All totals below include `768 B` Ed25519 sigblock + `3,856 B` SLH-DSA signature + `4,096 B` multi-ELF `XArg` (omitted for 1-ELF T5 where `XArg` shares page 0) against stock Dabao `APP_RRAM_LEN = 893,696 B` (`872.75 KiB`). `T1`/`T2` use directly measured ELFs and probes; `T3`–`T6` derive merged payloads by subtracting measured duplicate `std` floors (`84.5 KiB`) and shared IPC/allocator/keystore overhead while keeping 100% of unique domain code (`bio-lib` + presence logic `~26 KiB`, `wasefire-store` + `dabaoski-store` + store logic `~25 KiB`, `dabaoski-crypto` + `p256`/`p384`/`sha2` `~95 KiB`).

| Topology | Process Layout | ELFs | Baseline RRAM (Dual-Signed) | With Full Signal + Keepalive\* | Stock Budget Used (`872.75 KiB`) | Free Headroom (w/ Full Signal) | MMU Security Boundaries Preserved | Signalling & Cross-Cutting Ergonomics |
| --- | --- | :---: | ---: | ---: | :---: | ---: | --- | --- |
| **T1: 5-ELF Dedicated Signal (`std`)** | `store` + `presence` + `signal` + `crypto` + `ctap` | 5 | `816.52 KiB` *(status JSONL)* | `828.52 KiB` | `93.6%`–`94.9%` | **`+44.2 KiB`** *(tight!)* | Same 3 useful boundaries as T2; `signal` adds **zero** meaningful security isolation | Clean ownership of CDC-ACM, **but** burns `88–104 KiB` of RRAM; leaves no room for `ed25519` (`+58.5 KiB`) or `ml-dsa` (`+43.5 KiB`) |
| **T2: Current 4-ELF *(Recommended Now)*** | `store` + `presence(+signal)` + `crypto` + `ctap(+keepalive)` | 4 | **`728.52 KiB`** *(measured)* | **`740.52 KiB`** *(measured)* | `83.5%`–`84.8%` | **`+132.2 KiB`** | **All 3 high-value boundaries:** keys (`crypto`), RRAM/WrapKey (`store`), physical UP (`presence`) isolated from untrusted USB/CBOR (`ctap`) | **Zero-waste on `presence`** (`+4.5–13.5 KiB`); other services funnel status/faults via scalar IPC; `ctap` owns FIDO HID, `presence` owns CDC-ACM + KBD |
| **T3: 3-ELF "I/O-Merged" *(Medium-Term)*** | `store` + `crypto` + `ctap(+presence+signal)` | 3 | `~636.52 KiB` | `~652.52 KiB` | `72.9%`–`74.8%` | **`+220.2 KiB`** | **Preserves top 2 boundaries:** raw private keys (`crypto`) + RRAM/WrapKey (`store`) strictly MMU-isolated from USB/CBOR. Trades away UP-vs-CBOR isolation (a compromised `ctap` could forge UP in-process) | **Best USB ergonomics:** single process owns FIDO HID + CDC-ACM + KBD HID + captouch; zero cross-process USB or presence IPC; reclaims `~88–94 KiB` |
| **T4: 2-ELF "Vault + App"** | `vault(crypto+store)` + `app(ctap+presence+signal)` | 2 | `~536.52 KiB` | `~552.52 KiB` | `61.5%`–`63.3%` | **`+320.2 KiB`** | **Strict Untrusted-vs-Trusted split:** entire untrusted USB/CBOR parser isolated from ALL secrets (private keys + RRAM wrapping key + RRAM slots). Merges two trusted secret-holders (`crypto` + `store`) | Same single-owner USB ergonomics as T3; reclaims `~188 KiB` vs T2; allows shipping every optional crypto & CTAP2.2 feature simultaneously on stock `xous.uf2` |
| **T5: 1-ELF Monolithic** | `dabaoski-all` (single process) | 1 | `~440.52 KiB` | `~456.52 KiB` | `50.5%`–`52.3%` | **`+416.2 KiB`** | **None (0 MMU isolation):** any CBOR/CTAPHID memory bug or logic flaw has direct access to private keys, wrapping keys, RRAM, and UP | Simplest IPC (in-process function calls); defeats Xous's core security value proposition |
| **T6: Hybrid `#![no_std]` Thin Services** | (a) 4-ELF w/ `no_std` GPIO `presence` (~`12 KiB`)<br/>(b) 5-ELF w/ `no_std` `signal` (~`12 KiB`) | 4–5 | (a) `~624.52 KiB`<br/>(b) `~740.52 KiB` | (a) `~640.52 KiB` *(if USB in ctap)*<br/>(b) *blocked by `usb-bao1x` `std`/`rkyv`* | `71.6%`–`84.8%` | (a) **`+232.2 KiB`**<br/>(b) `+132.2 KiB` | Preserves full 4-ELF isolation in (a) at 3-ELF RRAM cost! | **High maintenance friction:** works well for pure MMIO GPIO presence (no `bio-lib`, no `usb-bao1x`), but **impractical** for BIO captouch or USB serial because `bio-lib` & `usb-bao1x` hard-depend on `std`+`rkyv` |
| **T7: Custom Integrated `xous-core` (`baosk-kg6`)** | Any (4-ELF or 5-ELF) compiled directly into `xous.uf2` | 4–5+ | `~720 KiB` inside **`2.375 MiB`–`3.227 MiB`** RRAM | `~735 KiB` | `~23%`–`30%` *(of combined OS+App RRAM)* | **`>1,400 KiB`** *(after ~1.1 MiB base OS)* | **Strongest possible:** can add OS-level PID ACLs in `keystore`, strip KBD/CDC descriptors from `usb-bao1x`, and fix `UP-1..UP-10` directly | **Breaks stock upstream-signed `xous.uf2`:** forces developer mode (erases factory secrets) and transfers full OS build + dual Ed25519/SLH-DSA signing lifecycle to `Dabaoski` |

*(\*Full Signal + Keepalive = `signal-serial-tuning` + `signal-serial-rx` + `signal-wire-postcard` + `signal-scroll-lock` on presence/IO + `signal-hid-keepalive` on CTAP = `+14,868 B` / `+14.52 KiB`.)*

### 4.3 Feature-Growth Ceiling Projection Inside Stock `872.75 KiB` RRAM (`panic = "abort"`)

Using measured feature deltas (`ed25519`: `+57.1 KiB` crypto + `+1.45 KiB` ctap = `+58.6 KiB`; `ml-dsa`: `+43.5 KiB` crypto; `large-blobs-4k` + `ctap22` + `vendor-*`: `~+12 KiB` ctap; full signalling + keepalive: `+14.5 KiB`):

| Feature Bundle | Added Code (`~KiB`) | T1 (5-ELF) | T2 (Current 4-ELF) | T3 (3-ELF I/O-Merged) | T4 (2-ELF Vault+App) |
| --- | ---: | :---: | :---: | :---: | :---: |
| Baseline (`es256` + `es384` + `bare-presence`) | `+0 KiB` | `+56.2 KiB` *(status)* | **`+144.2 KiB`** | **`+236.2 KiB`** | **`+336.2 KiB`** |
| + Full USB Signalling (`postcard`+RX+ScrollLock+Keepalive) | `+14.5 KiB` | `+44.2 KiB` | **`+132.2 KiB`** | **`+220.2 KiB`** | **`+320.2 KiB`** |
| + Daily Driver (`ed25519` + `large-blobs-4k` + `ctap22`) | `+85 KiB` | **OVER (`−27 KiB`)** | **`+61 KiB` (fits!)** | **`+150 KiB`** | **`+250 KiB`** |
| + Everything (`ed25519` + `ml-dsa` + `large-blobs-4k` + `ctap22` + full signal) | `+129 KiB` | **OVER (`−71 KiB`)** | **`+17 KiB` (razor thin!)** | **`+106 KiB` (comfortable!)** | **`+206 KiB`** |

**Key threshold:** Topology 2 (Current 4-ELF) comfortably handles Daily Driver (`ed25519` + `large-blobs-4k` + `ctap22` + full signalling = `+61 KiB` free), and even barely squeezes in `ml-dsa` (`+17 KiB` free). Only when combining `ed25519` + `ml-dsa` + `ctap22` + full signalling + future extensions (or needing `panic = "unwind"` during bring-up) does **Topology 3** become decisively superior on stock `xous.uf2`.

---

## 5. Cross-Cutting Signalling Placement & Wire-Encoding Analysis

### 5.1 Comparing Cross-Cutting IPC Patterns

| Pattern | RRAM Cost in Callers | Framing / Interleaving Safety | Bidirectional Host Control (`rx`) | Verdict |
| --- | --- | --- | --- | --- |
| **1. Direct `usb-bao1x::serial_send_nb()` from multiple services** | `+4–8 KiB` (`usb-bao1x` + `rkyv` types) per caller; `+88 KiB` if new ELF | **Hazardous:** Each `Opcode::SerialSendData` IPC is processed sequentially (`usb-bao1x/src/main.rs:782–797`), **but** `serial_write_irq_safe` breaks on first short write (`:794`). A truncated JSONL/COBS frame from Service A gets concatenated with Service B's next frame, corrupting framing. | Broken if >1 caller registers `serial_wait_*` (`usb-bao1x` holds a single `serial_listener: Option<MessageEnvelope>`). | **Avoid.** Never let two services write the same CDC-ACM wire protocol. |
| **2. Single-owner funnel via scalar Xous IPC** *(into `dabaoski-presence-svc` in T2, or `dabaoski-ctap-svc` in T3/T4)* | **`~0.1–0.3 KiB`** (a single `xous::send_message(conn, Message::new_scalar(op, a1, a2, a3, a4))` — **zero `rkyv`, zero `usb-bao1x` in callers!**) | **Strict single writer:** One event loop owns sequence numbers, runtime `SignalLevel` gating, framing buffers, and CDC-ACM TX/RX. | **Full support:** Single `signal-serial-rx` thread owns `serial_wait_ascii`/`serial_wait_binary` and dispatches commands cleanly. | **Winner.** Best fit for Xous's microkernel design. |
| **3. Piggybacking on `xous-log` (`log-server` + `TryHookUsbMirror`)** | **`0 B`** (every `std` service already links `log-server`) | Serialized line-by-line by `xous-log`, **but** interleaves structured events with OS/kernel debug logs (`INFO:crate:...`) and adds UART2 latency. | **Incompatible:** `usb.serial_console_input_injection()` (`TryHookUsbMirror`) explicitly *overrides and discards* all `serial_wait_*` listeners (`usb-bao1x/src/lib.rs:255–263`). Text-only (no `postcard`+COBS). | **Good for human debug bring-up only; unsuitable for structured virtual-LED / `dabaoski-monitor` control.** |
| **4. Dedicated 5th `dabaoski-signal-svc` (`std` vs `#![no_std]`)** | Same scalar funnel for callers, **but `+88–104 KiB`** for a `std` server (or unbuildable w/ `usb-bao1x` in `#![no_std]`) | Clean single writer, identical to Pattern 2. | Full support, but adds extra IPC hops for high-frequency captouch tuning samples (100 ms ticks from `presence`). | **Reject on stock `xous.uf2`.** Strictly dominated by Pattern 2. |

> **Special note on `CTAPHID_KEEPALIVE` (`0xBB`):** Because `usb-bao1x` binds the FIDO HID endpoint to `dabaoski-ctap-svc`'s PID, `signal-hid-keepalive` **must** live in `dabaoski-ctap-svc` at the `FidoTransport` boundary. It costs only **`+1,362–1,594 B`** and is completely independent of CDC-ACM serial signalling.

### 5.2 Measured Wire-Encoding & Feature-Ceiling Cost Matrix (`panic = "abort"`)

Measured directly on `dabaoski-presence-svc` (`-p dabaoski-presence-svc`, baseline `board-dabao` = `118,828 B` text / `484 B` data / `136 B` bss = `119,448 B` dec) and `dabaoski-ctap-svc` (`signal-hid-keepalive` vs workspace baseline `298,890 B` text):

| Feature Profile | Target Service | `text` | `.data` | `.bss` | `dec` | Marginal Delta vs. Baseline | `IniF` 4 KiB-Padded |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `board-dabao` (`bare-presence`, PB12 captouch) | `dabaoski-presence-svc` | `118,828 B` | `484 B` | `136 B` | `119,448 B` | *baseline (0 signal symbols)* | `120.0 KiB` *(116 KiB ws)* |
| `board-dabao,gpio-presence` (strips `bio-lib`) | `dabaoski-presence-svc` | `94,960 B` | `484 B` | `136 B` | `95,580 B` | **`−23,868 B` (`−23.31 KiB`)** | `96.0 KiB` |
| `+ signal-serial-status` (TX-only, **`kv`**) | `dabaoski-presence-svc` | `123,382 B` | `484 B` | `144 B` | `124,010 B` | **`+4,554 B` (`+4.45 KiB`)** | `124.0 KiB` |
| `+ signal-serial-status` (TX-only, **`jsonl`**, default) | `dabaoski-presence-svc` | `123,446 B` | `484 B` | `144 B` | `124,074 B` | **`+4,618 B` (`+4.51 KiB`)** | `124.0 KiB` |
| `+ signal-serial-status` (TX-only, **`postcard`+COBS**) | `dabaoski-presence-svc` | `124,902 B` | `484 B` | `144 B` | `125,530 B` | **`+6,074 B` (`+5.93 KiB`)** | `124.0 KiB` |
| `+ signal-serial-tuning,signal-serial-rx` (**`postcard`+COBS**) | `dabaoski-presence-svc` | `130,140 B` | `484 B` | `136 B` | `130,760 B` | **`+11,312 B` (`+11.05 KiB`)** *(smallest bidirectional!)* | `132.0 KiB` |
| `+ signal-serial-tuning,signal-serial-rx` (**`kv`**) | `dabaoski-presence-svc` | `133,430 B` | `484 B` | `136 B` | `134,050 B` | `+14,602 B` (`+14.26 KiB`) | `132.0 KiB` |
| `+ signal-serial-tuning,signal-serial-rx` (**`jsonl`**) | `dabaoski-presence-svc` | `133,652 B` | `484 B` | `136 B` | `134,272 B` | `+14,824 B` (`+14.48 KiB`) | `132.0 KiB` |
| `+ signal-scroll-lock` (standalone, requires `UP-10` fix) | `dabaoski-presence-svc` | `121,844 B` | `484 B` | `136 B` | `122,464 B` | **`+3,016 B` (`+2.95 KiB`)** | `120.0 KiB` |
| `+ tuning + rx + postcard + scroll-lock` (all presence signals) | `dabaoski-presence-svc` | `132,334 B` | `484 B` | `136 B` | `132,954 B` | **`+13,506 B` (`+13.19 KiB`)** | `132.0 KiB` |
| `+ signal-hid-keepalive` (FIDO HID `0xBB` wrapper) | `dabaoski-ctap-svc` | `300,252 B` | `584 B` | `152 B` | `300,988 B` | **`+1,362 B` (`+1.33 KiB`)** *(+1.56 KiB pre-rkyv)* | `296.0 KiB` *(0 extra page!)* |

**Wire-encoding crossover insight:**
- For **TX-only status** (`signal-serial-status`), zero-alloc `kv` (`+4.45 KiB`) and `jsonl` (`+4.51 KiB`) beat `postcard`+COBS (`+5.93 KiB`) because `serde` serialization adds ~1.4 KiB of glue over simple `core::fmt::Write`.
- For **bidirectional Tuning + RX** (`signal-serial-tuning` + `signal-serial-rx`), **`postcard`+COBS (`+11.05 KiB`) beats `kv` (`+14.26 KiB`) and `jsonl` (`+14.48 KiB`) by `3.2–3.4 KiB`** because the text command parser (`text_cmd.rs`) + full JSONL/KV formatting strings exceed `postcard`'s compact `serde` deserializer!

---

## 6. Concrete Ranked Recommendations for `Dabaoski`

### 1. Short-Term (Now, on Stock Upstream-Signed `xous.uf2`): Keep Topology 2 (4-ELF) + Scalar Signalling Funnel
- **Do NOT create a 5th `std` `dabaoski-signal-svc`.** It burns `88–104 KiB` of RRAM for zero security gain and kills headroom for `ed25519` / `ml-dsa`.
- **Keep USB serial signalling + Scroll Lock inside `dabaoski-presence-svc` and `signal-hid-keepalive` inside `dabaoski-ctap-svc`:** total signalling footprint is only **`+4.5 KiB`** (TX-only JSONL) to **`+14.5 KiB`** (full bidirectional `postcard`+RX+Scroll Lock+keepalive), keeping **`+132.2 KiB`** free in stock `APP_RRAM_LEN` under `CARGO_PROFILE_RELEASE_PANIC=abort`.
- **Cross-service signalling rule:** If `dabaoski-ctap-svc`, `dabaoski-store-svc`, or `dabaoski-crypto-svc` ever needs to emit a structured fault or status event (`FaultCode::TrngFault`, `FaultCode::StorageError`), add a single non-blocking **scalar IPC opcode** (`EmitSignal { code, arg }`) into `dabaoski-presence-svc`. Callers pay ~100 bytes and zero `rkyv`/`usb-bao1x` bloat; `dabaoski-presence-svc` remains the sole CDC-ACM framing owner.
- **Zero-cost presence trim when using external hardware:** Switching to `gpio-presence` immediately reclaims **`23.3 KiB`** by eliminating `bio-lib`.

### 2. Medium-Term (If Shipping `ed25519` + `ml-dsa` + `large-blobs-4k` + `ctap22` + Full Signalling Together on Stock `xous.uf2`): Topology 3 (3-ELF "I/O-Merged") + Abort `libstd` Investigation
- **Primary RRAM valve — Topology 3 (`store` + `crypto` + `ctap(+presence+signal)`):** Merging `dabaoski-presence-svc` into `dabaoski-ctap-svc` reclaims **`~88–94 KiB`** (lifting headroom from `+132 KiB` to **`+220 KiB`**, leaving **`+106 KiB`** free even with *every* crypto/CTAP2.2/signalling feature enabled simultaneously). It also eliminates cross-process USB ownership split (one process owns FIDO HID, CDC-ACM, Keyboard HID, and captouch) while **preserving the two highest-value MMU security boundaries**: `dabaoski-crypto-svc` (raw private keys + Zkn/ComboHash) and `dabaoski-store-svc` (44 KiB RRAM + wrapping key).
- **Secondary RRAM valve — Orthogonal `panic = "abort"` `libstd` rebuild:** If preserving 4-ELF UP isolation is mandatory alongside `ed25519` + `ml-dsa`, building a `panic = "abort"` `libstd` (removing the `20.5 KiB` `gimli`/`unwinding` code + `10–28 KiB` `.eh_frame*` tables currently baked into every ELF by `betrusted-io/rust`'s prebuilt sysroot) reclaims **`~120–140 KiB` across 4 ELFs** with zero architectural consolidation.
- **Emergency RRAM valve on stock `xous.uf2` — Topology 4 (2-ELF Vault + App):** Merging `store` + `crypto` into `dabaoski-vault-svc` reclaims another **`~100 KiB`** (`+320 KiB` free before extra crypto) while still strictly isolating untrusted USB/CBOR parsing from all secret keys and RRAM.

### 3. Long-Term (Custom Integrated `xous-core`, `baosk-kg6`): Topology 7
- Defer `baosk-kg6` until `Dabaoski` either:
  1. Needs OS-level fixes that cannot wait for upstream `xous.uf2` releases—especially **`UP-10`** (3-line `Opcode::SendKeyCode` fix to unlock hardware Scroll Lock blinking), **`UP-9`** (stripping Keyboard HID / CDC-ACM descriptors for a FIDO-only production USB profile), or **`UP-3`/`UP-4`/`UP-5`/`UP-6`**;
  2. Wants hardware/OS-enforced **PID-bound `keystore` slot ACLs** (preventing any non-store process from accessing app RRAM slots `128..1536`); or
  3. Needs multi-megabyte PQC algorithms (e.g., SLH-DSA / full ML-DSA-87 + large attestation chains) exceeding `872.75 KiB`.
- Integrating directly into `xous.uf2` unlocks the combined `0x600A_0000..0x603D_A000` RRAM span (`3.227 MiB` total, leaving **`>1.4 MiB`** free after base OS services)—at the deliberate operational cost of maintaining a custom OS build and signing key lifecycle.
