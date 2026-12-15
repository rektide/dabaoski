---
type: report
title: "Option 3 Max-Isolation + Reusable Dabao Platform Service Decomposition Report"
description: "Implementation and empirical C3/C2 size, packaging, and symbol-isolation verification of the 7-ELF Option 3 and 8-ELF Option 3 + PQC Xous microkernel decomposition for le-baoski on Baochip Dabao."
resource: "/design/service-decomposition/option3-report.gem4n.md"
status: active
date: 2026-12-15
author: "Option 3 Service Decomposition Engineer (Antigravity)"
sources:
  - resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9"
    title: "Parent session commissioning the Option 3 service decomposition on C3"
  - resource: "agy://9b08b8cb-dec9-4b2c-b7ad-ab133f2cc4bc"
    title: "Implementation of dabao-platform-ipc, dabao-ctl-svc, dabao-indicator-svc, baosk-hid-svc, baosk-pqc-svc, purified baosk-presence-svc/baosk-ctap-svc, ascending align_off packaging, and C3/C2 offline verification"
  - resource: "/design/service-decomposition/proposal0.gem4n.md"
    title: "Exploratory service decomposition proposal defining Option 3 boundaries and Xous anti-patterns"
  - resource: "/docs/LIBSTD_ABORT_EXPERIMENT.md"
    title: "C2/C3 -Z build-std=std,panic_abort measurements and align_off ordering rules"
  - resource: "/scripts/build_services.sh"
    title: "Multi-profile (c0/c2/c3) and multi-topology (4elf/opt3/opt3-pqc) RV32IMAC build driver"
  - resource: "/scripts/package_apps.sh"
    title: "Ascending align_off sorted multi-ELF IniF packager and dual-signing wrapper"
---

# Option 3 Max-Isolation + Reusable Dabao Platform Decomposition Report

## 1. Executive Summary

We implemented the full **Option 3 ("Max-Isolation + Reusable Dabao Platform")** Xous multi-service decomposition across **two composable topologies**:

- **`opt3` (7 ELFs):** Extracts reusable **`dabao-ctl-svc`** (CDC-ACM telemetry/tuning/control bus), reusable **`dabao-indicator-svc`** (pluggable visual/virtual-LED output multiplexer), and isolated **`baosk-hid-svc`** (USB FIDO HID 64-byte transport + `CTAPHID_KEEPALIVE` observer), while purifying **`baosk-presence-svc`** (zero `usb-bao1x`, zero `baosk-signal`) and **`baosk-ctap-svc`** (zero `usb-bao1x`).
- **`opt3-pqc` (8 ELFs):** Adds standalone **`baosk-pqc-svc`** (isolated FIPS 204 `ML-DSA-44` / `ML-DSA-65` vault on a dedicated `256 KiB` stack with its own `"baosk-pqc-v1"` keystore domain, touching **zero** lines of `baosk-crypto-svc`).

Both topologies fit comfortably inside stock Dabao's **`893,696 B` (`872.75 KiB`) `APP_RRAM_LEN`**, dual-sign cleanly (Ed25519 + SLH-DSA), and pass `scripts/dabao_flash.py verify`:

| Topology & Profile | ELF Count | Sum ELF `dec` | Dual-Signed `apps.img` | `%` of Stock `872.75 KiB` | Stock Free Headroom | `dabao_flash.py verify` |
| --- | :---: | ---: | ---: | :---: | ---: | :---: |
| **`4elf` — C3** *(classic regression check)* | 4 | `343,341 B` | **`360,976 B` (`352.52 KiB`)** | `40.4%` | **`+520.23 KiB`** | **PASS** |
| **`opt3` — C3** *(7-ELF Max-Isolation + Platform)* | 7 | `417,256 B` | **`442,896 B` (`432.52 KiB`)** | **`49.6%`** | **`+440.23 KiB`** | **PASS** |
| **`opt3-pqc` — C3** *(8-ELF + Isolated ML-DSA Vault)* | 8 | `488,820 B` | **`516,624 B` (`504.52 KiB`)** | **`57.8%`** | **`+368.23 KiB`** | **PASS** |
| **`opt3` — C2** *(7-ELF, full panic strings)* | 7 | `665,782 B` | **`696,848 B` (`680.52 KiB`)** | **`78.0%`** | **`+192.23 KiB`** | **PASS** |

---

## 2. Final Service Topology & Architectural Decisions

```mermaid
flowchart TB
  usb_os["usb-bao1x (Base Xous OS)"]
  ks_os["keystore & TRNG (Base Xous OS)"]

  subgraph Platform["Reusable Dabao Platform Services (Zero CTAP Coupling)"]
    ctl_svc["dabao-ctl-svc (CDC-ACM TX/RX, WireCodec, Reboot)"]
    ind_svc["dabao-indicator-svc (WS2812 / GPIO / ScrollLock / Ctl Mirror)"]
  end

  subgraph Edge["Untrusted USB FIDO Edge"]
    hid_svc["baosk-hid-svc (FIDO HID 64B, Deferred RX, Keepalive)"]
  end

  subgraph Core["Protocol & Trusted Vaults"]
    ctap_svc["baosk-ctap-svc (OpenSK CBOR Only — 0 usb_bao1x)"]
    pres_svc["baosk-presence-svc (PB12/PB1 Physical UP Only — 0 usb_bao1x, 0 baosk_signal)"]
    store_svc["baosk-store-svc (RRAM 44 KiB + EncryptedPersist)"]
    crypto_svc["baosk-crypto-svc (Classical ECC / Zkn / ComboHash)"]
    pqc_svc["baosk-pqc-svc (Optional 8th ELF: ML-DSA-44/65, 256 KiB Stack)"]
  end

  usb_os <-->|"FIDO HID 64B"| hid_svc
  usb_os <-->|"CDC-ACM"| ctl_svc
  ind_svc -.->|"Optional KBD HID"| usb_os

  hid_svc <-->|"Zero-rkyv 64B Page Lend (max_conns=1)"| ctap_svc
  ctap_svc -->|"max_conns=1"| store_svc
  ctap_svc -->|"max_conns=1"| crypto_svc
  ctap_svc -.->|"Optional Zero-rkyv 4 KiB Page Lend (max_conns=1)"| pqc_svc
  ctap_svc <-->|"max_conns=1 + local SID"| pres_svc

  pres_svc -.->|"Non-blocking 4-word Scalar"| ind_svc
  pres_svc -.->|"Non-blocking 4-word Scalar + Unpriv Tuning SID"| ctl_svc
  ind_svc -.->|"Non-blocking 4-word Scalar + Blink Callback SID"| ctl_svc
  hid_svc -.->|"Non-blocking 4-word Keepalive Scalar"| ctl_svc
  ctap_svc -.->|"Non-blocking 4-word Op/Fault Scalar"| ctl_svc
  pqc_svc -.->|"Non-blocking 4-word Boot Scalar"| ctl_svc

  store_svc --> ks_os
  crypto_svc --> ks_os
  pqc_svc --> ks_os
```

### Key Design Adjustments from `proposal0`

1. **Zero-`rkyv` across every new IPC boundary:** All new platform services (`dabao-ctl-svc`, `dabao-indicator-svc`) use pure 4-word scalar IPC defined in a new `#![no_std]` crate [`crates/dabao-platform-ipc`](/crates/dabao-platform-ipc/src/lib.rs) (zero `baosk-*` coupling). Both new domain vaults (`baosk-hid-svc` and `baosk-pqc-svc`) use raw reusable 4 KiB `xous::MemoryRange` `LendMut` pages (defined in [`crates/baosk-usb/src/xous.rs`](/crates/baosk-usb/src/xous.rs) and [`crates/baosk-crypto/src/pqc.rs`](/crates/baosk-crypto/src/pqc.rs)), completely avoiding the `14.6 KiB/service` `rkyv` dispatch tax flagged in `proposal0` Section 4.5.
2. **Strict startup DAG with lazy non-blocking connects:** `DabaoCtlClient` and `DabaoIndicatorClient` use non-blocking `XousNames::request_connection` + `try_send_message`. Peer services boot and serve FIDO2 cleanly regardless of startup order or whether `dabao-ctl-svc` / `dabao-indicator-svc` are omitted in a minimal image.
3. **Unprivileged tuning callback bridge in `baosk-presence-svc`:** Rather than relaxing `max_conns = Some(1)` on `"_baosk user presence_"` or sharing the main UP `SID`, `baosk-presence-svc` (`delegated-tuning`) spawns a native `xous::create_thread_1` bridge on a separate `tuning_sid` that strictly forwards only `SetTuningStream` and `SampleCapNow` to the hardware monitor. Even full compromise of `dabao-ctl-svc` cannot forge `PresenceOutcome::Confirmed`.
4. **Zero-fork `baosk-hid-svc` via deferred-reply Xous IPC:** `baosk-hid-svc` owns `usb-bao1x` FIDO HID and uses Xous's canonical `pending_recv: Option<MessageEnvelope>` deferred-reply pattern with a 16-slot RX queue so `baosk-ctap-svc`'s OpenSK worker thread can transmit (`HidSender`) concurrently while its RX thread blocks on `HidReceiver::recv_packet_blocking()`—with zero OpenSK patches and zero `usb-bao1x` symbols in `baosk-ctap-svc`.
5. **Additive standalone `baosk-pqc-svc`:** To respect pre-existing uncommitted sibling edits in `services/baosk-crypto-svc`, `baosk-pqc-svc` was built as a purely additive 8th ELF backed by a standalone `PqcVault` (`baosk-crypto/pqc-vault`), linking zero `p256`/`p384`/`ecdsa`/`aes`/`baosk-xous-sha2` and running on a dedicated `256 KiB` stack under keystore domain `"baosk-pqc-v1"`.
6. **Automatic ascending `align_off` sorting in `scripts/package_apps.sh`:** The packager inspects each ELF's first `SHT_PROGBITS | SHF_ALLOC` section (`.rodata`) and sorts all ELFs by ascending `sh_addr & 0xfff` (`0x0f4` before `0x0f8`) before invoking `xous-create-detached-app`, eliminating `4,092 B` phase-wrap waste across 7–8 ELFs.

---

## 3. Exact Per-ELF Size & `IniF` Measurements

### 3.1 Option 3 (`opt3`, 7 ELFs) & Option 3 + PQC (`opt3-pqc`, 8 ELFs) under C3

| PID | Service ELF | `align_off` | `.rodata` | `.text` | `.data` | `.bss` | `size dec` | `IniF` Disk Size |
| :---: | --- | :---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | `dabao-ctl-svc` *(postcard+RX+tuning+reboot)* | `0x0f4` | `1,932 B` | `24,016 B` | `472 B` | `80 B` | `26,499 B` | `26,500 B` (`25 KiB`) |
| 2 | `dabao-indicator-svc` *(ctl-mirror)* | `0x0f4` | `1,016 B` | `17,532 B` | `472 B` | `80 B` | `19,100 B` | `19,100 B` (`18 KiB`) |
| 3 | `baosk-hid-svc` *(FIDO HID + keepalive + ctl)* | `0x0f4` | `1,500 B` | `25,312 B` | `472 B` | `80 B` | `27,362 B` | `27,364 B` (`26 KiB`) |
| 4 | `baosk-presence-svc` *(PB12 + delegated-tuning)* | `0x0f4` | `4,108 B` | `42,904 B` | `472 B` | `80 B` | `47,562 B` | `47,564 B` (`46 KiB`) |
| 5 | `baosk-store-svc` *(RRAM 44 KiB + AEAD)* | `0x0f4` | `2,274 B` | `43,730 B` | `472 B` | `80 B` | `46,553 B` | `46,556 B` (`45 KiB`) |
| 6 | `baosk-crypto-svc` *(ES256/ES384/Zkn/ComboHash)* | `0x0f8` | `3,984 B` | `84,704 B` | `504 B` | `80 B` | `89,272 B` | `89,272 B` (`87 KiB`) |
| 7 *(opt3-pqc)* | `baosk-pqc-svc` *(ML-DSA-44/65, 256 KiB stack)* | `0x0f8` | `4,116 B` | `66,580 B` | `552 B` | `88 B` | `71,330 B` | `71,336 B` (`69 KiB`) |
| 7 / 8 | `baosk-ctap-svc` *(OpenSK CBOR, `delegated-hid`)* | `0x0f8` | `6,220 B` | `154,044 B` | `564 B` | `80 B` | `160,908 B` | `160,912 B` (`157 KiB`) |

*(In `opt3-pqc`, enabling `baosk-ctap-svc/pqc-vault` adds only `+244 B` to `baosk-ctap-svc` -> `161,152 B` `dec` / `161,160 B` `IniF`, confirming zero `ml-dsa` leakage into the CTAP process.)*

### 3.2 Option 3 (`opt3`, 7 ELFs) under C2 (Full Panic Strings Preserved)

| PID | Service ELF | `align_off` | `.rodata` | `.text` | `.data` | `.bss` | `size dec` | `IniF` Disk Size |
| :---: | --- | :---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | `dabao-ctl-svc` | `0x0f8` | `14,768 B` | `42,088 B` | `492 B` | `124 B` | `57,470 B` | `57,476 B` (`56 KiB`) |
| 2 | `dabao-indicator-svc` | `0x0f8` | `12,316 B` | `34,944 B` | `492 B` | `124 B` | `47,874 B` | `47,876 B` (`46 KiB`) |
| 3 | `baosk-hid-svc` | `0x0f8` | `13,532 B` | `41,872 B` | `492 B` | `132 B` | `56,026 B` | `56,028 B` (`54 KiB`) |
| 4 | `baosk-presence-svc` | `0x0f8` | `16,328 B` | `57,436 B` | `492 B` | `124 B` | `74,368 B` | `74,380 B` (`72 KiB`) |
| 5 | `baosk-store-svc` | `0x0f8` | `17,748 B` | `63,928 B` | `492 B` | `124 B` | `82,290 B` | `82,292 B` (`80 KiB`) |
| 6 | `baosk-crypto-svc` | `0x0f8` | `24,284 B` | `110,900 B` | `524 B` | `124 B` | `135,830 B` | `135,836 B` (`132 KiB`) |
| 7 | `baosk-ctap-svc` | `0x0f8` | `29,228 B` | `181,980 B` | `584 B` | `132 B` | `211,924 B` | `211,924 B` (`206 KiB`) |

---

## 4. Symbol Isolation Proofs (`llvm-nm -C`)

Verified directly against the compiled Option 3 RV32IMAC C3 ELFs:

| Service ELF | Checked Symbol Pattern | Symbol Count | Proof Meaning |
| --- | --- | :---: | --- |
| `baosk-presence-svc` | `usb_bao1x` | **`0`** | Zero USB driver / CDC-ACM / HID surface in physical UP root |
| `baosk-presence-svc` | `baosk_signal` | **`0`** | Zero untrusted wire parser (`PostcardCodec`/`KvCodec`/`JsonlCodec`) in UP root |
| `baosk-presence-svc` | `ScrollLock` | **`0`** | Zero blocking keyboard HID blinker on 20 ms touch polling loop |
| `baosk-ctap-svc` | `usb_bao1x` | **`0`** | Zero USB driver surface inside OpenSK CBOR engine (`baosk-hid-svc` owns FIDO HID) |
| `baosk-ctap-svc` | `ml_dsa::` | **`0`** | Zero ML-DSA code in OpenSK CBOR even with `pqc-vault` client enabled |
| `baosk-crypto-svc` | `ml_dsa::` | **`0`** | Classical vault remains untouched and free of experimental PQC code |
| `baosk-pqc-svc` | `\bp256::\|\bp384::\|\becdsa::` | **`0`** | PQC sandbox links only `ml-dsa` (`121` syms) + ChaCha20-Poly1305, zero classical ECC |
| `dabao-indicator-svc` | `baosk_` | **`0`** | 100% reusable Dabao platform service with zero FIDO/baosk coupling |
| `dabao-ctl-svc` | `baosk_presence\|baosk_env\|opensk` | **`0`** | Zero CTAP2/presence domain coupling in telemetry/control bus |

---

## 5. Build, Packaging & Test Recipes

```bash
# 1. Host unit tests (including dabao-platform-ipc, baosk-usb HID wire, and standalone PqcVault)
cargo test --offline --workspace
cargo test --offline -p baosk-crypto --features pqc-vault pqc::tests

# 2. Build Option 3 (7 ELFs) or Option 3 + PQC (8 ELFs) under C3 (or --profile c2)
scripts/build_services.sh --topology opt3 --profile c3 --offline
scripts/build_services.sh --topology opt3-pqc --profile c3 --offline

# 3. Package, sort ascending by align_off, dual-sign (Ed25519 + SLH-DSA), and verify IniF offsets
scripts/package_apps.sh --topology opt3 --out-name apps-opt3-c3
scripts/package_apps.sh --topology opt3-pqc --out-name apps-opt3-pqc-c3
```

---

## 6. Verification Status & Next Hardware Gate

- **Host tests:** `cargo test --offline --workspace` + `baosk-crypto --features pqc-vault pqc::tests` — **100% PASS** (including 7 new `dabao-platform-ipc` tests, 2 new `baosk-usb::xous` HID page-codec tests, and 2 new `baosk-crypto::pqc` standalone `PqcVault` + cross-alg AAD tests).
- **Offline packaging & `IniF` verification:** `scripts/dabao_flash.py verify` — **PASS** on `apps-opt3-c3.uf2`, `apps-opt3-pqc-c3.uf2`, `apps-opt3-c2.uf2`, and regression `apps-4elf-c3.uf2`.
- **Next step (not yet run):** Flash `apps-opt3-c3.uf2` (or `apps-opt3-c2.uf2` first for panic diagnostics) to physical Dabao hardware and run end-to-end CTAP2 (`ctap_verify.py`), PB12 captouch, and Postcard CDC-ACM telemetry/tuning HIL verification, plus cross-PID BIO pin-sharing (`PB1` captouch + `PB5` WS2812) when using breadboard RGB LEDs.
