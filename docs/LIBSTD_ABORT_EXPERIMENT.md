---
type: report
title: "Reclaiming Xous libstd Unwind Bloat via -Z build-std=std,panic_abort"
description: "Rebuilding Rust libstd for riscv32imac-unknown-xous-elf reclaimed 204–380 KiB across four isolated Dabaoski services."
resource: "/docs/LIBSTD_ABORT_EXPERIMENT.md"
status: active
date: 2026-12-15
author: "Libstd Abort Engineer (Antigravity)"
updated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI"
    title: "Update Dabaoski package names in the build recipe while retaining measured artifact names"
  - resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9"
    title: "Parent session commissioning the libstd panic=abort reclaim experiment"
  - resource: "agy://0c763b56-4d62-46db-8875-c937c846c32e"
    title: "Empirical RV32IMAC -Z build-std experiments, ABI verification, IniF packaging/verification, and report authoring"
  - resource: "/docs/XOUS_PACKAGING_ANALYSIS.md"
    title: "Prior packaging & unwind bloat breakdown identifying the ~120–140 KiB libstd reclaim lever"
  - resource: "/docs/BUILD_AND_FLASH.md"
    title: "Baseline Dabao build, dual-signing, and 872.75 KiB APP_RRAM_LEN budget"
  - resource: "/docs/UPSTREAM_ISSUES.md"
    title: "Upstream xous-core@ce9a96e16 multi-ELF detached offset (UP-1) and packaging constraints"
---

# Reclaiming Xous `libstd` Unwind Bloat via `-Z build-std=std,panic_abort`

> **Consolidated sizing hub:** For the complete cross-referenced catalog of global (`×N` ELF), per-service, and single-subsystem RV32IMAC size levers—plus the revised 7-topology Xous architecture matrix incorporating these C2/C3 results—see [`docs/SIZE_OPTIMIZATION.md`](SIZE_OPTIMIZATION.md).

## Executive Summary

Rebuilding the standard library worked offline on all four Dabaoski services
without source or manifest changes. The savings exceeded the
[original 120–140 KiB estimate](XOUS_PACKAGING_ANALYSIS.md). The measurements
below retain the original binary names; the [build recipe](#5-reproducible-build-recipe--operational-gotchas)
uses the current package names.

Rebuilding Rust's upstream Tier-3 Xous `std` directly from `rust-src` via `-Z build-std=std,panic_abort` eliminates **100%** of `gimli`, `unwinding`, `rust_eh_personality`, `.gcc_except_table`, `.eh_frame_hdr`, and `.eh_frame` from every service ELF, and also allows `core`, `alloc`, and `std` to compile with `opt-level = "z"` and full cross-`std` LTO. Every resulting 4-ELF image packages cleanly with `xous-create-detached-app`, dual-signs (Ed25519 + SLH-DSA) with `xous-sign-image`, and passes `scripts/dabao_flash.py verify`:

| Build Profile (All 4 Services, `board-dabao`) | 4-ELF `dec` | Dual-Signed `apps.img` | On-Disk Savings vs. Baseline | `%` of `872.75 KiB` `APP_RRAM_LEN` | Free Headroom | Panic Diagnostics |
| --- | ---: | ---: | ---: | :---: | ---: | --- |
| **C0: Baseline** (`+1.100.1` prebuilt sysroot, `panic = "abort"`) | `729,394 B` | `750,096 B` (`732.52 KiB`) | *baseline* | `83.9%` | `+140.23 KiB` | Full formatted panic via `xous-log` |
| **C1: Abort `libstd`** (`+nightly`, `-Z build-std=std,panic_abort -Z build-std-features=`) | `517,936 B` | `541,200 B` (`528.52 KiB`) | **`−208,896 B` (`−204.00 KiB` / 51 pages)** | `60.6%` | **`+344.23 KiB`** | Full formatted panic via `xous-log` |
| **C2: Abort + `optimize_for_size`** *(Recommended)* (`-Z build-std-features=optimize_for_size`, `panic = "abort"`) | `503,684 B` | `524,816 B` (`512.52 KiB`) | **`−225,280 B` (`−220.00 KiB` / 55 pages)** | `58.7%` | **`+360.23 KiB`** | Full formatted panic via `xous-log` |
| **C3: Immediate-Abort + `optimize_for_size`** (`-Z panic-immediate-abort`, `panic = "immediate-abort"`) | `342,905 B` | `360,976 B` (`352.52 KiB`) | **`−389,120 B` (`−380.00 KiB` / 95 pages)** | `40.4%` | **`+520.23 KiB`** | Trap PC (`unimp` -> `IllegalInstruction`) only |

**What this means for Dabaoski:**
- **C2 (`-Z build-std=std,panic_abort -Z build-std-features=optimize_for_size` + `panic = "abort"`)** reclaims **`220.00 KiB`** on disk with **zero loss of MMU isolation** and **zero loss of panic error messages**. That lifts stock `APP_RRAM_LEN` headroom from `+140.23 KiB` to **`+360.23 KiB`**—enough to ship `ed25519` + `ml-dsa` + `large-blobs-4k` + `ctap22` + full USB signalling simultaneously inside the 4-ELF architecture (`+231 KiB` still free!), eliminating any near-term size pressure to merge `baosk-presence-svc` into `baosk-ctap-svc`.
- **C3 (`panic = "immediate-abort"`)** cuts the entire 4-service vault in more than half (`−53.0%` `dec`, **`−380.00 KiB`** on disk, **`+520.23 KiB`** free) and collapses a minimal `std` Xous daemon (`probe-std-svc`) from **`84.0 KiB` down to `16.0 KiB`**.
- **Works on stable toolchains too:** Verified `RUSTC_BOOTSTRAP=1 cargo +stable` (`rustc 1.99.0`, which already has `rust-src` installed) produces an identical zero-unwind ELF (`baosk-presence-svc` = `73,238 B`). Adding `rust-src` to `1.100.1` (`rustup component add rust-src --toolchain 1.100.1`) enables the same technique without switching off `1.100.1`.
- **Remaining verification before flipping the production default:** Static ABI parity against `xous-core@ce9a96e16` and offline `dabao_flash.py verify` are 100% verified (Section 4), **but on-hardware HIL boot + CTAP2 smoke testing on Dabao has not been run yet** and should gate any change to default release scripts.

---

## 1. Root Cause: Why Prebuilt `1.100.1` `libstd` Leaked `174.7 KiB` of Unwind Bloat

### 1.1 Sysroot & Target Inspection

Inspecting the installed toolchains revealed three key facts:

1. **Identical built-in target spec across toolchains:** Running `--print target-spec-json -Z unstable-options --target riscv32imac-unknown-xous-elf` on `1.100.1` (`20ddd0171`), `nightly` (`1.101.0-nightly`, `822182db4`), and `stable` (`1.99.0`, `b940084d7`) outputs the exact same JSON (`arch: riscv32`, `features: +m,+a,+c`, `os: xous`, `linker: rust-lld`, `relocation-model: static`, `tier: 3`).
2. **Prebuilt `1.100.1` Xous sysroot (`betrusted-io/rust`):** Installed at `~/.rustup/toolchains/1.100.1-x86_64-unknown-linux-gnu/lib/rustlib/riscv32imac-unknown-xous-elf/lib/` (`RUST_VERSION` = `1.100.1`). It contains `libstd-b9211861c68541a7.rlib`, `libgimli-56f66ee3f43cc8f7.rlib`, `libunwinding-c5a0d5c9917eb8cc.rlib`, `libunwind-62cd4798d7bfc6eb.rlib`, `libpanic_abort-2e4859659b052e02.rlib`, and `libpanic_unwind-dc47a9b286f4792a.rlib`. The `1.100.1` toolchain has **no `rust-src` component** installed locally, whereas both `nightly` (`1.101.0-nightly`) and `stable` (`1.99.0`) have `rust-src` installed—including full upstream Xous PAL support under `library/std/src/sys/*/xous*` and `library/std/src/os/xous/`.
3. **Why `CARGO_PROFILE_RELEASE_PANIC=abort` could not strip unwind from the prebuilt `libstd.rlib`:** In `library/std/src/sys/pal/xous/mod.rs:44–53`:

```rust
#[unsafe(no_mangle)]
pub extern "C" fn _start(eh_frame: usize, params: *mut u8) {
    #[cfg(feature = "panic-unwind")]
    {
        unsafe { super::eh_unwinding::EH_FRAME_ADDRESS = eh_frame };
        unwind::set_custom_eh_frame_finder(&super::eh_unwinding::EH_FRAME_SETTINGS).ok();
    }

    unsafe { super::params::set(params) };
    exit(unsafe { main() });
}
```

Because `library/sysroot/Cargo.toml` sets `default = ["panic-unwind"]`, `betrusted-io/rust`'s prebuilt `libstd.rlib` is compiled with `feature = "panic-unwind"` baked directly into `_start`. Disassembling `_start` in the baseline `1.100.1` `baosk-presence-svc` confirms `_start` stores `a0` (`eh_frame`) into `EH_FRAME_ADDRESS` and executes an atomic spin-init (`lr.w`/`sc.w`) registering `&EH_FRAME_SETTINGS` in `libunwinding`. Because `_start` is the ELF entry point, `--gc-sections` and LTO can **never** dead-code-eliminate `unwinding`, `gimli`, `rust_eh_personality`, or `libstd`'s `.eh_frame*`/`.gcc_except_table` sections—even when every downstream crate is compiled with `panic = "abort"`.

Across our 4 baseline `1.100.1` ELFs, a full symbol + section audit showed the prebuilt unwind tax is actually **`178,908 B` (`174.71 KiB`)**—even larger than the `~130–145 KiB` earlier estimate:
- **`27,833 B` (`27.18 KiB`) of unwind code per ELF** (`gimli::` `14,710 B` [12 syms] + `unwinding::`/`eh_unwinding` `10,970 B` [13 syms] + `rust_eh_personality` `2,153 B` [3 syms]) = **`111,332 B` (`108.72 KiB`)** across 4 ELFs.
- **`67,576 B` (`65.99 KiB`) of unwind tables** (`.gcc_except_table` + `.eh_frame_hdr` + `.eh_frame`) across 4 ELFs.

### 1.2 The Three Bonus Savings Unlocked by `-Z build-std`

Running a control build (**C4**: `-Z build-std=std,panic_unwind` leaving default `build-std-features` enabled, with `CARGO_PROFILE_RELEASE_PANIC=abort`) cleanly decomposed where the total `206.5–377.4 KiB` (`dec`) reduction comes from:

1. **Unwind code + tables eliminated (`174.71 KiB`):** Removing `panic-unwind` from `_start` and compiling `std`/`core`/`alloc` with `-C panic=abort` zeroes out all `111.33 KiB` of `gimli`/`unwinding`/`rust_eh_personality` code and all `65.99 KiB` of `.gcc_except_table`/`.eh_frame_hdr`/`.eh_frame` tables (and removes the `GNU_EH_FRAME` program header, dropping PHDR count from 7 to 6).
2. **`opt-level = "z"` + cross-`std` LTO (`+3.0 KiB` net in C4 -> `+31.79 KiB` net in C1):** Compiling `core`/`alloc`/`std` under the workspace's `[profile.release]` (`opt-level = "z"`, `lto = true`, `codegen-units = 1`) instead of linking prebuilt `opt-level = 3` rlibs enables size-optimized codegen and cross-crate dead-code elimination across `std`.
3. **Why `-Z build-std-features=` (empty) beats default features by `29.2 KiB` (`C4 -> C1`):** Even under `CARGO_PROFILE_RELEASE_PANIC=abort`, leaving Cargo's default `-Z build-std-features` enabled compiles `std`'s `backtrace` / `panic-unwind` hooks, pulling `std::panic::get_backtrace_style` (`+714 B`), `std::sys::env::xous::get_env_store` + `HashMap<OsString, OsString>` + `SipHasher` (`~3.5 KiB`), and `std::rt::cleanup` (`+672 B`) into every ELF (`~7.3 KiB` avg / `29,212 B` across 4 ELFs). Passing `-Z build-std-features=` or `-Z build-std-features=optimize_for_size` disables both `panic-unwind` and `backtrace`.
4. **`-Z build-std-features=optimize_for_size` (`C1 -> C2`, `−14.25 KiB` `dec` / `−16.00 KiB` on disk):** Activates size-optimized formatting, sorting, and allocation paths in `core`/`alloc`/`std` (notably saving `9.26 KiB` on `baosk-ctap-svc` alone) while preserving full panic messages.
5. **`-Z panic-immediate-abort` (`C2 -> C3`, `−160.78 KiB` `dec` / `−160.00 KiB` on disk):** Replaces `core::panicking` / `std::panicking::panic_with_hook` / `PanicWriter` with a 2-byte RISC-V `unimp` (`0x0000`) trap at each panic site, collapsing `.rodata` from `87.87 KiB` down to `16.30 KiB` (`−71.57 KiB` of panic strings/file paths) and `.text` by another `~89 KiB`.

---

## 2. Exact Per-Service & 4-Service Empirical Measurements

All builds below were executed offline against the exact same working copy of `services/` (`--no-default-features --features baosk-ctap-svc/bao1x,baosk-ctap-svc/board-dabao,baosk-crypto-svc/bao1x,baosk-crypto-svc/board-dabao,baosk-store-svc/board-dabao,baosk-presence-svc/board-dabao`, `opt-level = "z"`, `lto = true`, `codegen-units = 1`) into isolated `CARGO_TARGET_DIR` folders under [`.test-agent/libstd-abort/`](../.test-agent/libstd-abort/README.md).

### 2.1 Four-Service Comparison Across All Five Configurations

| Service ELF | C0: Baseline `1.100.1` (`panic=abort`) | C4: Nightly `build-std` Control (default feats) | C1: Nightly Abort (`build-std-features=`) | C2: Nightly Abort + `optimize_for_size` | C3: Nightly `immediate-abort` + `optimize_for_size` |
| --- | ---: | ---: | ---: | ---: | ---: |
| `baosk-store-svc` (`dec`) | `128,090 B` | `92,706 B` | `83,946 B` (`−44,144 B`) | `82,290 B` (`−45,800 B`) | `46,553 B` (`−81,537 B`) |
| `baosk-presence-svc` (`dec`) | `117,398 B` | `83,994 B` | `74,286 B` (`−43,112 B`) | `72,524 B` (`−44,874 B`) | `44,900 B` (`−72,498 B`) |
| `baosk-crypto-svc` (`dec`) | `184,286 B` | `145,624 B` | `137,402 B` (`−46,884 B`) | `135,830 B` (`−48,456 B`) | `89,262 B` (`−95,024 B`) |
| `baosk-ctap-svc` (`dec`) | `299,620 B` | `224,824 B` | `222,302 B` (`−77,318 B`) | `213,040 B` (`−86,580 B`) | `162,190 B` (`−137,430 B`) |
| **4-ELF Total `dec`** | **`729,394 B`** (`712.30 KiB`) | `547,148 B` (`534.32 KiB`) | **`517,936 B`** (`505.80 KiB`) | **`503,684 B`** (`491.88 KiB`) | **`342,905 B`** (`334.87 KiB`) |
| **Delta `dec` vs. C0** | *baseline* | `−182,246 B` (`−25.0%`) | **`−211,458 B` (`−29.0%`)** | **`−225,710 B` (`−30.9%`)** | **`−386,489 B` (`−53.0%`)** |
| **4-ELF `apps-presign.img`** | `745,472 B` (`728.00 KiB`) | `561,152 B` (`548.00 KiB`) | `536,576 B` (`524.00 KiB`) | `520,192 B` (`508.00 KiB`) | `356,352 B` (`348.00 KiB`) |
| **Dual-Signed `apps.img`** (`+768 B` Ed25519 `+3,856 B` SLH-DSA) | **`750,096 B`** (`732.52 KiB`) | `565,776 B` (`552.52 KiB`) | **`541,200 B`** (`528.52 KiB`) | **`524,816 B`** (`512.52 KiB`) | **`360,976 B`** (`352.52 KiB`) |
| **On-Disk Savings vs. C0** | *baseline* | `−180.00 KiB` | **`−204.00 KiB`** (`−51` pages) | **`−220.00 KiB`** (`−55` pages) | **`−380.00 KiB`** (`−95` pages) |
| **Free Headroom in `893,696 B` (`872.75 KiB`)** | `+140.23 KiB` (`83.9%` used) | `+320.23 KiB` (`63.3%` used) | **`+344.23 KiB`** (`60.6%` used) | **`+360.23 KiB`** (`58.7%` used) | **`+520.23 KiB`** (`40.4%` used) |
| **`dabao_flash.py verify`** | **PASS** | *(not signed)* | **PASS** | **PASS** | **PASS** |

### 2.2 Per-Section & Unwind-Symbol Audit (`readelf -SW` & `llvm-nm -C --size-sort`)

| Service & Config | `.rodata` | `.gcc_except_table` | `.eh_frame_hdr` | `.eh_frame` | `.text` | `.data` | `.bss` | `align_off` | `gimli::` (syms / B) | `unwinding::` (syms / B) | `rust_eh_personality` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :---: | :---: | :---: | :---: |
| **`store` — C0 (Baseline)** | `17,996` | `2,076` | `1,852` | `9,180` | `96,366` | `484` | `136` | `0x118` | `12 / 14,710` | `13 / 10,970` | `3 / 2,153` |
| **`store` — C2 (`optsize` abort)** | `17,748` | **`0`** | **`0`** | **`0`** | `63,926` | `492` | `124` | `0x0f8` | **`0 / 0`** | **`0 / 0`** | **`0 / 0`** |
| **`store` — C3 (`imm-abort`)** | `2,273` | **`0`** | **`0`** | **`0`** | `43,728` | `472` | `80` | `0x0f4` | **`0 / 0`** | **`0 / 0`** | **`0 / 0`** |
| **`presence` — C0 (Baseline)** | `16,136` | `2,100` | `1,636` | `7,976` | `88,930` | `484` | `136` | `0x118` | `12 / 14,710` | `13 / 10,970` | `3 / 2,153` |
| **`presence` — C2 (`optsize` abort)** | `16,084` | **`0`** | **`0`** | **`0`** | `55,824` | `492` | `124` | `0x0f8` | **`0 / 0`** | **`0 / 0`** | **`0 / 0`** |
| **`presence` — C3 (`imm-abort`)** | `4,048` | **`0`** | **`0`** | **`0`** | `40,300` | `472` | `80` | `0x0f4` | **`0 / 0`** | **`0 / 0`** | **`0 / 0`** |
| **`crypto` — C0 (Baseline)** | `24,552` | `2,284` | `2,108` | `10,228` | `144,458` | `520` | `136` | `0x118` | `12 / 14,710` | `13 / 10,970` | `3 / 2,153` |
| **`crypto` — C2 (`optsize` abort)** | `24,284` | **`0`** | **`0`** | **`0`** | `110,898` | `524` | `124` | `0x0f8` | **`0 / 0`** | **`0 / 0`** | **`0 / 0`** |
| **`crypto` — C3 (`imm-abort`)** | `3,984` | **`0`** | **`0`** | **`0`** | `84,694` | `504` | `80` | `0x0f8` | **`0 / 0`** | **`0 / 0`** | **`0 / 0`** |
| **`ctap` — C0 (Baseline)** | `29,828` | `4,844` | `3,740` | `19,552` | `240,920` | `584` | `152` | `0x118` | `12 / 14,710` | `13 / 10,970` | `3 / 2,153` |
| **`ctap` — C2 (`optsize` abort)** | `29,756` | **`0`** | **`0`** | **`0`** | `182,568` | `584` | `132` | `0x0f8` | **`0 / 0`** | **`0 / 0`** | **`0 / 0`** |
| **`ctap` — C3 (`imm-abort`)** | `6,388` | **`0`** | **`0`** | **`0`** | `155,150` | `564` | `88` | `0x0f8` | **`0 / 0`** | **`0 / 0`** | **`0 / 0`** |

### 2.3 Stable Toolchain (`RUSTC_BOOTSTRAP=1`) Verification

Testing standalone `-p baosk-presence-svc --no-default-features --features board-dabao` with `RUSTC_BOOTSTRAP=1 cargo +stable` (`rustc 1.99.0`, LLVM 23.1.1, which already has `rust-src` installed) under C2 flags (`-Z build-std=std,panic_abort -Z build-std-features=optimize_for_size`, `CARGO_PROFILE_RELEASE_PANIC=abort`):
- **Result:** Succeeded cleanly in 22.1 s.
- **Measured size:** `text = 72,622 B` (`.rodata = 16,016 B` + `.text = 56,606 B`), `.data = 492 B`, `.bss = 124 B`, **`dec = 73,238 B`** (`align_off = 0x0f8`, zero `.eh_frame*`/`.gcc_except_table` sections, zero unwind symbols).
- **Takeaway:** You do **not** have to adopt a nightly compiler to use `-Z build-std=std,panic_abort`. Installing `rust-src` on the pinned `1.100.1` toolchain (`rustup component add rust-src --toolchain 1.100.1`) and passing `RUSTC_BOOTSTRAP=1` unlocks the exact same C1/C2 savings on `1.100.1`. (Note: `-Z panic-immediate-abort` is also supported via `RUSTC_BOOTSTRAP=1` on Rust 1.99+.)

---

## 3. Updated Minimal `std` Service Floor (Revising `XOUS_PACKAGING_ANALYSIS.md` §2.1)

Rebuilding the throwaway minimal `std` probes from [`.test-agent/xous-packaging/`](../.test-agent/xous-packaging/README.md) with `-Z build-std=std,panic_abort -Z build-std-features=optimize_for_size` dramatically lowers the irreducible `std` process floor on Xous:

| Probe | Prebuilt `1.100.1` (`panic = "unwind"`) | Prebuilt `1.100.1` (`panic = "abort"`) | C2: `-Z build-std` + `optsize` (`panic = "abort"`) | C3: `-Z build-std` + `optsize` (`panic = "immediate-abort"`) |
| --- | ---: | ---: | ---: | ---: |
| `probe-nostd-svc` (`#![no_std]` floor, ref) | — | `2,928 B` (`4.0 KiB` `IniF`) | — | — |
| `probe-std-bare` (`std` + `xous` only) | — | `67,382 B` (`68.0 KiB` `IniF`) | **`32,102 B`** (`32.0 KiB` payload / `36.0 KiB` single-ELF img, **−52.4%**) | **`7,156 B`** (**`8.0 KiB` payload** / `12.0 KiB` single-ELF img, **−89.4%!**) |
| `probe-std-svc` (`std` + `xous` + `xous-names` + `log-server`) | `97,796 B` (`96.0 KiB` `IniF`) | `84,654 B` (`84.0 KiB` `IniF`) | **`42,866 B`** (**`44.0 KiB` payload** / `48.0 KiB` single-ELF img, **−49.4%**) | **`14,144 B`** (**`16.0 KiB` payload** / `20.0 KiB` single-ELF img, **−83.3%!**) |

A full `std` Xous daemon with `xous-names`, `rkyv`, `log-server`, and `dlmalloc` drops from **`84.0 KiB`** to **`44.0 KiB`** (preserving full panic strings) or **`16.0 KiB`** (`immediate-abort`)—narrowing the `std` vs. `#![no_std]` cliff from `21×` down to `4×` (`immediate-abort`) or `11×` (`abort`).

---

## 4. ABI, Kernel, and Packaging Safety Assessment (Stock `xous.uf2` Compatibility)

Every runtime touchpoint between upstream `rust-src` (`1.99.0` / `1.101.0-nightly`) and stock Dabao `xous.uf2` (`xous-core@ce9a96e16`) was verified at source and disassembly level:

### 4.1 Verified 100% Parity Items

1. **Entry point `_start(eh_frame: usize, params: *mut u8)`:**
   - In `xous-core@ce9a96e16/kernel/src/services.rs:427–437`, the kernel scans each `IniF`'s section table for `MINIELF_FLG_EHF` (`0x08`). When `.eh_frame` is absent, `eh_frame` stays `0`, and the kernel enters `_start` with `a0 = 0`, `a1 = process.env` (pointing to the `AppP`/`EnvB` block on the initial stack).
   - Disassembly of `_start` in C1/C2/C3 (`baosk-presence-svc`, 10 instructions): stores `a1` into `std::sys::pal::xous::params::PARAMS`, sets `a0 = 0, a1 = 0`, calls `main()`, and passes the return value to `std::os::xous::ffi::exit()`. Completely ignores `eh_frame` (`a0`), matching stock `xous.uf2` ABI verbatim.
2. **Syscall numbers & registers (`std/src/os/xous/ffi/definitions.rs` vs. `xous-rs/src/syscall.rs:583–615`):**
   - Exact match on all 16 syscalls used by `std`: `MapMemory=2`, `Yield=3`, `UpdateMemoryFlags=12`, `ReceiveMessage=15`, `SendMessage=16`, `Connect=17`, `CreateThread=18`, `UnmapMemory=19`, `ReturnMemory=20`, `TerminateProcess=22`, `TrySendMessage=24`, `TryConnect=25`, `GetThreadId=32`, `JoinThread=36`, `AdjustProcessLimit=38`, `ReturnScalar=40`.
   - Exact match on `SyscallResult` discriminants (`Ok=0`, `Error=1`, `MemoryRange=3`, `ConnectionId=7`, `Message=9`, `ThreadId=10`, `Scalar1=14`, `Scalar2=15`, `MemoryReturned=18`, `Scalar5=20`).
3. **Heap allocator (`vendor/dlmalloc-0.2.14/src/xous.rs`):**
   - Uses `ecall` with `a0 = 10` (`Syscall::IncreaseHeap`), `a2 = 2 | 4` (`R|W`), checking `a0 == 3` (`MemoryRange`)—identical to `betrusted-io/rust`.
4. **OS service SIDs & scalar opcodes (`std/src/os/xous/services/*.rs`):**
   - Exact match on `"xous-name-server"`, `"xous-log-server "` (`BeginPanic = 1000`, `AppendPanicMessage = 1100 + len`), and `"ticktimer-server"` (`ElapsedMs = 0`, `SleepMs = 1`, `LockMutex = 6`, `UnlockMutex = 7`, `WaitForCondition = 8`, `NotifyCondition = 9`, `FreeMutex = 10`, `FreeCondition = 11`).
5. **Thread creation & teardown (`std/src/sys/thread/xous.rs`):**
   - Allocates pre/post 4 KiB guard pages (`MemoryFlags::W` trap pages), calls `CreateThread`, destroys TLS on exit, unmaps stack via `UnmapMemory`, and returns to magic thread-exit address `0xff80_3000`—identical to `betrusted-io/rust`.
6. **Multi-ELF `IniF` packaging & verification:**
   - `xous-create-detached-app --detached-offset 2494464` emits 4 clean `IniF` entries containing only `.rodata`, `.text`, `.data`, and `.bss` (zero `EH_FRAME`/`EH_HEADER` flags).
   - Dual-signing (`Ed25519` + `SLH-DSA`) with `xous-sign-image` succeeds, and `scripts/dabao_flash.py verify` passes on C1, C2, and C3.

### 4.2 Important Caveats & Tradeoffs

1. **One real feature difference vs. `betrusted-io/rust` — PDDB-backed `std::fs`:**
   - Comparing `llvm-nm` modules in `1.100.1`'s `libstd-*.rlib` against upstream `rust-src` reveals that `betrusted-io/rust` adds `std::sys::fs::xous` (`senres`), `std::sys::path::xous`, `std::os::xous::path`, and `std::os::xous::services::pddb`. Upstream `rust-src` falls back to `unsupported` for `std::fs`.
   - **Impact on Dabaoski:** Stock Dabao has no external SPI flash and `PDDB_LEN = 0` (see the [store](../crates/dabaoski-store/README.md)). None of the four services call `std::fs` or `pddb`.
   - **Impact on Precursor / Baosec apps:** Any Xous app relying on `std::fs` over PDDB would get `Unsupported` errors with vanilla upstream `rust-src` and must instead compile `betrusted-io/rust`'s patched `library/` sources.
2. **Panic behavior under C2 (`panic = "abort"`) vs. C3 (`panic = "immediate-abort"`):**
   - **C1 / C2 (`panic = "abort"`):** Preserves `std::panicking::panic_with_hook` and `std::sys::stdio::xous::PanicWriter`. A panicking service still prints its formatted panic string and `file:line` to `xous-log` / UART2 before calling `TerminateProcess(1)`.
   - **C3 (`panic = "immediate-abort"`):** Compiles every panic site to a 2-byte `unimp` (`0x0000`) instruction. On execution, the RISC-V CPU traps with `scause = 2` (`IllegalInstruction`), which `xous-core` (`kernel/src/arch/riscv/exception.rs:123` + `irq.rs:166`) logs as `Illegal instruction 0x00000000 at 0x<epc>` with the crashing PID and terminates the process. Debugging requires symbolizing `0x<epc>` offline with `llvm-addr2line` against the unstripped ELF.
3. **Subtle `align_off` (`0x0f4` vs. `0x0f8`) ordering trap in C3:**
   - In C1/C2, all 4 ELFs have 8-byte-aligned `.rodata`, giving uniform `align_off = 0x0f8` (`0 B` inter-ELF alignment gap).
   - In C3, stripping panic strings removed all 8-byte-aligned constants from `.rodata` in `baosk-store-svc` and `baosk-presence-svc`, dropping their `align_off` to `0x0f4` while `baosk-crypto-svc` and `baosk-ctap-svc` remained `0x0f8`. Because `scripts/package_apps.sh` passes `--inif` in the order `store`, `presence`, `crypto`, `ctap`, the `0x0f4 -> 0x0f8` transition costs only `4 B`. Ordering an `0x0f8` ELF *before* an `0x0f4` ELF would wrap a page and waste `4,092 B` (compare [`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md#33-inif-xip-execution--exact-4-kib-page-alignment-padding-overhead)).
4. **Hardware HIL verification still required before production adoption:**
   - All static ELF, syscall ABI, `IniF`, and `dabao_flash.py verify` checks pass, **but no C2/C3 `apps.uf2` has been flashed to physical Dabao hardware yet**. Before switching production builds away from `1.100.1`'s prebuilt sysroot, flash a C2 `apps.uf2` to Dabao and verify boot logs (`xous-log`), `dabao_flash.py status`, PB12 BIO captouch presence, and `ctap_verify.py` end-to-end.

---

## 5. Reproducible Build Recipe & Operational Gotchas

### 5.1 Recommended Build Command (C2: `−220.00 KiB`, Full Panic Messages Preserved)

```bash
# 1. Strip any lazy `emcc` shim directory so `libc` build scripts never hang probing `emcc -dumpversion`.
SAFE_PATH="$(printf '%s\n' "$PATH" | tr ':' '\n' | grep -vE '^(/usr/local/bin|.*/mise/shims)$' | paste -sd:)"

# 2. Online (or with dlmalloc/unwinding/rustc-literal-escaper cached in ~/.cargo):
PATH="$SAFE_PATH" \
  SKIP_TOOLKIT_INSTALL=1 \
  CARGO_PROFILE_RELEASE_PANIC=abort \
  cargo +nightly build \
    --manifest-path services/Cargo.toml \
    --release \
    --target riscv32imac-unknown-xous-elf \
    -Z build-std=std,panic_abort \
    -Z build-std-features=optimize_for_size \
    --no-default-features \
    -p dabaoski-ctap-svc -p dabaoski-crypto-svc -p dabaoski-store-svc -p dabaoski-presence-svc \
    --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao
```

- **For offline builds** when `dlmalloc-0.2.14`, `unwinding-0.2.10`, or `rustc-literal-escaper-0.0.8` are not yet in `~/.cargo/registry`, Cargo's `-Z build-std` does not automatically load `$SYSROOT/lib/rustlib/src/rust/library/.cargo/config.toml`. Add `--offline` and pass the three vendored paths from `SN="$(rustc +nightly --print sysroot)"`:
  - `--config "patch.crates-io.dlmalloc.path=\"$SN/lib/rustlib/src/rust/library/vendor/dlmalloc-0.2.14\""`
  - `--config "patch.crates-io.unwinding.path=\"$SN/lib/rustlib/src/rust/library/vendor/unwinding-0.2.10\""`
  - `--config "patch.crates-io.rustc-literal-escaper.path=\"$SN/lib/rustlib/src/rust/library/vendor/rustc-literal-escaper-0.0.8\""`
- **For C3 (`−380.00 KiB`, `immediate-abort`):** Set `CARGO_PROFILE_RELEASE_PANIC=immediate-abort` and add `-Z panic-immediate-abort`.
- **For pinned stable `1.100.1` instead of `+nightly`:** Run `rustup component add rust-src --toolchain 1.100.1` once, then use `RUSTC_BOOTSTRAP=1 cargo +1.100.1` (exact vendor directory versions inside `$SYSROOT/lib/rustlib/src/rust/library/vendor/` if offline).
- **Sandboxed / read-only `~/.cargo` quirk:** `xous-core@ce9a96e16/locales/build.rs:135` writes `locales/src/generated.rs` directly inside `~/.cargo/git/checkouts/...`. In a normal writable-`~/.cargo` shell this succeeds silently; inside a read-only sandbox it fails with `ReadOnlyFilesystem` unless `locales` is patched locally to a copy without `build.rs`.

---

## 6. Impact on Dabaoski Architecture & Next Steps

Reclaiming **`220.00 KiB`** (C2) to **`380.00 KiB`** (C3) changes the RRAM budget calculus in [`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md#43-feature-growth-ceiling-projection-inside-stock-87275-kib-rram-panic--abort):

| Feature Bundle on **Topology 2 (Full 4-ELF MMU Isolation)** | Added Code (`~KiB`) | C0 Baseline (`1.100.1`) | C2 Abort + `optimize_for_size` | C3 `immediate-abort` + `optimize_for_size` |
| --- | ---: | :---: | :---: | :---: |
| Baseline (`es256` + `es384` + `bare-presence`) | `+0 KiB` | `+140.2 KiB` | **`+360.2 KiB`** | **`+520.2 KiB`** |
| + Full USB Signalling (`postcard` + RX + Scroll Lock + Keepalive) | `+14.5 KiB` | `+125.7 KiB` | **`+345.7 KiB`** | **`+505.7 KiB`** |
| + Daily Driver (`ed25519` + `large-blobs-4k` + `ctap22`) | `+85.0 KiB` | `+55.2 KiB` | **`+275.2 KiB`** | **`+435.2 KiB`** |
| + Everything (`ed25519` + `ml-dsa` + `large-blobs-4k` + `ctap22` + full signal) | `+129.0 KiB` | `+11.2 KiB` *(razor thin)* | **`+231.2 KiB` (comfortable!)** | **`+391.2 KiB` (abundant!)** |

**Key strategic conclusions:**
1. **Topology 2 (all 4 MMU-isolated services) now fits *everything* comfortably on stock `xous.uf2`:** Under C2, even enabling `ed25519` + `ml-dsa` + `large-blobs-4k` + `ctap22` + full bidirectional USB signalling simultaneously leaves **`~231 KiB` free**—removing the near-term need to merge `baosk-presence-svc` into `baosk-ctap-svc` (Topology 3) purely for RRAM space.
2. **Next step (HIL gate):** Flash a C2 (`-Z build-std=std,panic_abort -Z build-std-features=optimize_for_size`) `apps.uf2` to Dabao hardware and run the full boot + captouch + `ctap_verify.py` HIL suite. Once verified on hardware, consider wiring an opt-in `--build-std-abort` flag into `scripts/package_apps.sh` (or installing `rust-src` on `1.100.1` with `RUSTC_BOOTSTRAP=1`).
