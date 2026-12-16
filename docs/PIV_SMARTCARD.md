---
type: guide
title: "NIST SP 800-73 ECC PIV Smartcard Support (`dabaoski-piv` & `dabaoski-piv-svc`)"
description: "Architecture, RRAM isolation, RV32IMAC C3/C2 size breakdown, USB CCID pairing, and host OpenSC / yubico-piv-tool / pkcs11-tool / ssh -I / age workflows for opt-in ECC PIV (P-256 & P-384) on Baochip Dabao."
resource: "/docs/PIV_SMARTCARD.md"
status: active
date: 2026-12-16
sources:
  - resource: "opencode://ses_d82e1c7bcffeKrGhIMlV8BmaGg"
    title: "Dabaoski naming migration and local link updates"
  - resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9"
    title: "Parent session commissioning ECC PIV (P-256 & P-384) smartcard support for le-baoski"
  - resource: "agy://ef6559b9-df7f-44ce-9392-0b98bf7a0dd9"
    title: "Implementation session building crates/baosk-piv, services/baosk-piv-svc, host verification suite, and RV32IMAC C3/C2 size measurements"
  - resource: "/crates/dabaoski-piv/README.md"
    title: "Crate overview and module layout for dabaoski-piv"
  - resource: "/crates/dabaoski-piv/src/applet.rs"
    title: "NIST SP 800-73-4 + Yubico-compatible PivApplet command dispatcher"
  - resource: "/crates/dabaoski-piv/src/storage.rs"
    title: "Second 256 KiB RRAM bank geometry (slots 9,728..17,920) and 995 B certificate sharding"
  - resource: "/crates/dabaoski-piv/tests/piv_workflow.rs"
    title: "Host integration suite verifying full OpenSC/yubico-piv-tool workflows and 17,920-slot RRAM reboot persistence"
  - resource: "/services/dabaoski-piv-svc/Cargo.toml"
    title: "Opt-in dabaoski-piv-svc Cargo feature flags and transport separation"
  - resource: "/services/dabaoski-piv-svc/src/main.rs"
    title: "Isolated Xous PIV service using Zkn AES-256, keystore domain baosk-piv-v1, and optional USB CCID WTX loop"
  - resource: "/docs/FEATURES.md"
    title: "Dabaoski opt-in feature catalog and keysize-256k RRAM bank map"
---

# NIST SP 800-73 ECC PIV Smartcard Support (`dabaoski-piv` & `dabaoski-piv-svc`)

`Dabaoski` includes opt-in **NIST SP 800-73-4 ECC PIV (NIST P-256 & NIST P-384)** smartcard support built as two clean, decoupled layers:

1. **[`crates/dabaoski-piv`](../crates/dabaoski-piv/README.md)** — `#![no_std]` (+ `alloc`), 100% host-testable ISO 7816-4 APDU + BER-TLV + ECC PIV state machine with zero `trussed` bloat.
2. **[`services/dabaoski-piv-svc`](../services/dabaoski-piv-svc/Cargo.toml)** — opt-in, standalone MMU-isolated Xous service (**OFF by default** so stock FIDO2 `xous.uf2` / `apps.uf2` builds remain 100% unchanged).

---

## 1. PIV vs. USB CCID Layering

Smartcards separate the **wire transport** from the **application protocol**:

```mermaid
flowchart LR
    Host["OpenSC / yubico-piv-tool / pkcs11-tool / ssh -I / age"]
    Pcscd["pcscd (PC/SC daemon)"]
    Ccid["USB CCID Transport (xous-core-ccid usb-bao1x)"]
    Ipc["Xous 4 KiB Single-Page IPC (_baosk piv applet_)"]
    Svc["dabaoski-piv-svc (Isolated Xous PID)"]
    Store["Second 256 KiB RRAM Bank (slots 9,728..17,920)"]
    Touch["dabaoski-presence-svc (PB12 Capacitive Touch)"]

    Host --> Pcscd --> Ccid --> Svc
    Ipc --> Svc
    Svc --> Store
    Svc --> Touch
```

- **USB CCID (USB Class `0x0B`)** carries raw ISO 7816-4 Command/Response APDUs, power/ATR control, and **WTX (Waiting Time Extension)** keepalives over USB bulk endpoints. Because `usb-bao1x` owns the Baochip-1x USB device controller inside the base Xous kernel image (`xous.uf2`), enabling native USB CCID requires pairing `dabaoski-piv-svc --features usb-ccid` with a CCID-enabled `xous.uf2` (such as `/home/rektide/src/xous-core-ccid`).
- **PIV (NIST SP 800-73-4)** is the smartcard applet speaking ISO 7816-4 APDUs (`SELECT`, `VERIFY`, `GENERAL AUTHENTICATE`, `GENERATE ASYMMETRIC KEY PAIR`, `GET DATA`, `PUT DATA`, …).
- **Default transport (`not(feature = "usb-ccid")`)**: `dabaoski-piv-svc` compiles cleanly against stock upstream `xous-core@ce9a96e16` with **zero `usb-bao1x` symbols**, exposing a zero-`rkyv` single-page (`4,096 B`) Xous IPC APDU interface on `"_baosk piv applet_"` (`max_conns = Some(1)`) for test harnesses or an external bridge.
- **Opt-in `--features usb-ccid`**: connects directly to `usb_bao1x::UsbHid` (`ccid_wait_incoming()` / `ccid_send()` / `ccid_send_wtx()`), automatically emitting a CCID WTX keepalive every **500 ms** while waiting for physical `PB12` user touch so `pcscd` never times out.

---

## 2. Supported Slots, Algorithms, Commands & Policies

### Slots & Default Policies

| Slot | Role | Default `PinPolicy` | Default `TouchPolicy` | Cert Object Tag |
| :---: | --- | :---: | :---: | :---: |
| `9A` | PIV Authentication (SSH, TLS client auth) | `Once` | `Never` | `5FC105` |
| `9B` | Card Management Key (AES-256 admin auth) | — | — | — |
| `9C` | Digital Signature (Git / document / code signing) | `Always` | `Never` | `5FC10A` |
| `9D` | Key Management (ECDH encryption / `age` / S/MIME) | `Once` | `Never` | `5FC10B` |
| `9E` | Card Authentication (PIN-less physical/device auth) | `Never` | `Never` | `5FC101` |

Per-slot Yubico-compatible policy override tags (`0xAA` PIN policy: `Default`/`Never`/`Once`/`Always`; `0xAB` touch policy: `Default`/`Never`/`Always`/`Cached` with a 15-second cache window) are honored during `GENERATE ASYMMETRIC KEY PAIR` (`0x47`).

### Algorithms (NIST SP 800-78-5)

| Alg ID | Algorithm | Usage |
| :---: | --- | --- |
| `0x0C` | **AES-256** | `9B` Card Management Key (NIST witness mutual auth & challenge-response; executed with RISC-V `Zkn` `aes32*` hardware instructions on Dabao) |
| `0x11` | **ECC NIST P-256** (`secp256r1`) | RFC 6979 deterministic ECDSA signing (`7C [81 digest]`) & ECDH key agreement (`7C [85 04||X||Y]`) |
| `0x14` | **ECC NIST P-384** (`secp384r1`) | RFC 6979 deterministic ECDSA signing (`7C [81 digest]`) & ECDH key agreement (`7C [85 04||X||Y]`) |

### Supported ISO 7816-4 / PIV / Yubico Commands

- `SELECT` (`0xA4`, `P1=0x04`): matches PIV AID prefix `A0 00 00 03 08` (5–11 bytes), resets volatile session auth, lazily initializes CHUID/CCC/Discovery/Key History/serial/default credentials, returns NIST PIV Application Property Template (`61 ...`).
- `VERIFY` (`0x20`, `P2=0x80`): verifies 6–8 byte `0xFF`-padded PIN (default `123456`), supports `Lc=0` verification-status / retry-count query (`90 00` or `63 CX`), `P1=0xFF` logout, and 3-attempt lockout (`69 83`).
- `CHANGE REFERENCE DATA` (`0x24`, `P2=0x80` PIN / `0x81` PUK): rotates PIN or PUK (default PUK `12345678`) with fresh 16-byte random salts.
- `RESET RETRY COUNTER` (`0x2C`, `P2=0x80`): unblocks a locked PIN using the PUK (3 PUK retries).
- `GENERAL AUTHENTICATE` (`0x87`):
  - Slot `9B` (`0x0C`): supports both NIST witness mutual auth (`7C [80]`) and challenge-response (`7C [81]`/`[82]`) with optional mutual host challenge (`81 <16B>`).
  - Slots `9A`/`9C`/`9D`/`9E` (`0x11` / `0x14`): enforces `PinPolicy` + `TouchPolicy` (`dabaoski-presence-svc` `PB12` touch), performs ECDSA prehash signing (`81`) or ECDH (`85`).
- `GENERATE ASYMMETRIC KEY PAIR` (`0x47`, `P2=slot`): requires `9B` auth, accepts `AC [80 alg, AA? pin_policy, AB? touch_policy]`, persists AEAD-wrapped opaque scalar handle (`60 B` P-256 / `76 B` P-384), returns `7F49 [86 <04||X||Y>]`.
- `GET DATA` (`0xCB`) / `PUT DATA` (`0xDB`) / `GET RESPONSE` (`0xC0`): reads/writes CHUID (`5FC102`), CCC (`5FC107`), Discovery (`7E`), Key History (`5FC10C`), Printed Info (`5FC109`), and X.509 certificates (`5FC105`/`5FC10A`/`5FC10B`/`5FC101`) with command chaining (`CLA=0x10`, up to 4 KiB) and `61 XX` + `GET RESPONSE` response chaining.
- Yubico management extensions: `GET VERSION` (`0xFD` → `5.4.3`), `GET SERIAL` (`0xF8` → 4-byte serial), `SET MGMT KEY` (`0xFF` → AES-256 `9B` rotation), `RESET` (`0xFB` → wipes PIV store & restores defaults **only** when both PIN and PUK retries are `0`).

---

## 3. RRAM Bank & Cryptographic Isolation

| RRAM Region (`keystore` App Slots) | Size | Owner | Notes |
| --- | :---: | --- | --- |
| `0..123` | `3.84 KiB` | Dabao BIO loader | Hardware reserved |
| `128..1,536` | `44 KiB` | Stock FIDO2 (`dabaoski-store-svc`) | Default upstream-signed `xous.uf2` |
| `1,536..9,728` | `256 KiB` | Opt-in FIDO2 (`keysize-256k`) | `xous-core-keysize` Bank 1 (`64 × 4,096 B`) |
| **`9,728..17,920`** | **`256 KiB`** | **Opt-in PIV (`dabaoski-piv-svc`)** | **`xous-core-keysize` Bank 2 (`64 × 4,096 B`, `64,003` usable words)** |

- **Zero overlap & fail-closed**: `dabaoski-piv-svc` maps relative slots `0..8,192` strictly onto `9,728..17,920`. `RramKvStore::open_with_page_size(..., 4096)` probes the partition bounds before touching `wasefire-store`; booting `dabaoski-piv-svc` on stock 1,536-slot `xous.uf2` fails closed with `StoreError::AccessDenied` without modifying a single byte of `0..9,728`.
- **Independent keystore domain (`"baosk-piv-v1"`)**: derives two independent 256-bit keys via `DabaoKeystoreOracle` `ParBlock` KDF — one for `RramPivStore` ChaCha20-Poly1305 encryption at rest (`995 B` plaintext ceiling per shard; 4 shards = `3,980 B` per X.509 certificate), and one for `SoftwarePivCrypto` opaque ECC private-key handles (`baosk-piv-key-v1` + algorithm-bound AAD).
- **Zero MMIO contention**: `dabaoski-piv-svc` executes AES-256 via user-mode RISC-V `Zkn` ISA instructions and uses software `sha2 0.11`, never touching `dabaoski-crypto-svc`'s exclusive ComboHash MMIO (`0x4002_b000`).

---

## 4. Measured RV32IMAC Binary Sizes (`dabaoski-piv-svc`)

Measured with `board-dabao,bao1x,delegated-ctl,delegated-indicator` targeting `riscv32imac-unknown-xous-elf`:

| Profile | `.text` | `.rodata` | `.data` | `.bss` | PT_LOAD `FileSiz` (RRAM) | PT_LOAD `MemSiz` | Notes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| **C3** (`-Z build-std` + `panic-immediate-abort`) | `152,838 B` | `5,093 B` | `472 B` | `80 B` | **`158,651 B` (`154.93 KiB`)** | `158,735 B` (`155.01 KiB`) | **64** `Zkn` `aes32*` insns; **0** `trussed` / `usb_bao1x` / `opensk::ctap` symbols |
| **C2** (`-Z build-std` + `panic=abort`) | `182,434 B` | `28,188 B` | `492 B` | `124 B` | **`211,362 B` (`206.41 KiB`)** | `211,490 B` (`206.53 KiB`) | Full panic messages retained (`+51.48 KiB` vs C3) |

Under **C3**, `dabaoski-piv-svc` (`154.93 KiB`) plus the full 4-ELF FIDO2 stack (`344.3 KiB`) totals **`~499.2 KiB`** — leaving **`>373 KiB`** of free headroom inside Dabao's `872.75 KiB` `APP_RRAM_LEN`!

---

## 5. Pairing with `/home/rektide/src/xous-core-ccid` & Building

1. Flash a `xous.uf2` containing both the `keysize` extended RRAM map (`slots 0..17,920`) and the USB CCID interface from `/home/rektide/src/xous-core-ccid`.
2. Build `dabaoski-piv-svc` (default Xous IPC mode against stock `xous-core`, or add `,dabaoski-piv-svc/usb-ccid` when pointing `services/Cargo.toml`'s `usb-bao1x` at `xous-core-ccid`):

```bash
# Host test suite (no Xous toolchain required):
cargo test --offline -p dabaoski-piv

# RV32IMAC C3 build (isolated IPC mode, compiles cleanly against stock xous-core):
CARGO_PROFILE_RELEASE_PANIC=immediate-abort cargo +nightly build \
  --manifest-path services/Cargo.toml --release \
  --target riscv32imac-unknown-xous-elf -p dabaoski-piv-svc \
  --no-default-features \
  --features dabaoski-piv-svc/bao1x,dabaoski-piv-svc/board-dabao,dabaoski-piv-svc/delegated-ctl,dabaoski-piv-svc/delegated-indicator \
  -Z build-std=std,panic_abort -Z build-std-features=optimize_for_size -Z panic-immediate-abort
```

---

## 6. Host Workflows (OpenSC, `yubico-piv-tool`, `pkcs11-tool`, `ssh -I`, `age`)

Once `pcscd` detects the USB CCID reader exposed by `xous-core-ccid`:

### Provisioning with `yubico-piv-tool`

```bash
# Inspect applet status, version (5.4.3), serial, and CHUID
yubico-piv-tool -a status

# Change default PIN (123456) and PUK (12345678), and rotate AES-256 9B management key
yubico-piv-tool -a change-pin -P 123456 -N <NEW_PIN>
yubico-piv-tool -a change-puk -P 12345678 -N <NEW_PUK>
yubico-piv-tool -a set-mgm-key --algorithm AES256 \
  -k 0102030405060708010203040506070801020304050607080102030405060708

# Generate ECC P-256 auth key (9A), P-384 signing key (9C, touch always), and P-384 ECDH key (9D, touch cached)
yubico-piv-tool -s 9a -a generate -A ECCP256 --pin-policy once   --touch-policy never  -o 9a.pub
yubico-piv-tool -s 9c -a generate -A ECCP384 --pin-policy always --touch-policy always -o 9c.pub
yubico-piv-tool -s 9d -a generate -A ECCP384 --pin-policy once   --touch-policy cached -o 9d.pub

# Issue self-signed X.509 certificates and write them via chained PUT DATA
yubico-piv-tool -s 9a -a verify-pin -a selfsign-certificate -S "/CN=dabaoski-ssh/"  -i 9a.pub -o 9a.crt
yubico-piv-tool -s 9a -a import-certificate -i 9a.crt
yubico-piv-tool -s 9c -a verify-pin -a selfsign-certificate -S "/CN=dabaoski-sign/" -i 9c.pub -o 9c.crt
yubico-piv-tool -s 9c -a import-certificate -i 9c.crt
yubico-piv-tool -s 9d -a verify-pin -a selfsign-certificate -S "/CN=dabaoski-ecdh/" -i 9d.pub -o 9d.crt
yubico-piv-tool -s 9d -a import-certificate -i 9d.crt
```

### PKCS#11 Inspection & Signing (`pkcs11-tool` / OpenSC)

```bash
# List PIV slots, public keys, and certificates via OpenSC PKCS#11
pkcs11-tool --module /usr/lib/x86_64-linux-gnu/opensc-pkcs11.so -L
pkcs11-tool --module /usr/lib/x86_64-linux-gnu/opensc-pkcs11.so --login --list-objects

# Sign a file with slot 9C (P-384, triggers PB12 touch when TouchPolicy::Always is set)
pkcs11-tool --module /usr/lib/x86_64-linux-gnu/opensc-pkcs11.so \
  --login --id 02 --sign --mechanism ECDSA-SHA384 -i payload.bin -o payload.sig
```

### OpenSSH Hardware Authentication (`ssh -I`)

```bash
# Export OpenSSH public keys from PIV slots via OpenSC PKCS#11
ssh-keygen -D /usr/lib/x86_64-linux-gnu/opensc-pkcs11.so

# Authenticate to a remote host using slot 9A
ssh -I /usr/lib/x86_64-linux-gnu/opensc-pkcs11.so user@example.com
```

### File Encryption (`age` / `age-plugin-yubikey` on Slot `9D`)

Slot `9D` supports ECC P-256 and P-384 ECDH (`GENERAL AUTHENTICATE` tag `0x85`) and Yubico-compatible `GET VERSION` / `GET SERIAL` / `TouchPolicy::{Always, Cached}`, enabling hardware-backed ECDH file encryption workflows with `age` + `age-plugin-yubikey` (using P-256 on `9D` as required by `age-plugin-yubikey`):

```bash
# Export age recipient from PIV slot 9D (P-256) and encrypt/decrypt
age-plugin-yubikey --list
age -r age1yubikey1... -o secret.age secret.txt
age -d -i <(age-plugin-yubikey --identity) secret.age
```
