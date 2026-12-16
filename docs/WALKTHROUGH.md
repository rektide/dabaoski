---
type: guide
title: "Dabao Walkthrough & `dabaoski-monitor` Reference"
description: "Canonical user walkthrough and `dabaoski-monitor` reference for `Dabaoski` on Baochip Dabao: flashing C3 images, verified outputs and troubleshooting cues across Steps 0–7, tuning bare `PB12` captouch, validating OpenSSH `ecdsa384-sk` (ES384 / NIST P-384) end-to-end with `ssh-keygen -Y sign/verify`, CTAP2 reboot persistence, launch-image decision matrix, and observability ideation."
resource: "/docs/WALKTHROUGH.md"
status: active
date: 2026-12-16
updated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI"
    title: "Align verifier, input prompts, vendor commands and four-service hardware recipes"
  - resource: "opencode://ses_d82e1c7bcffeKrGhIMlV8BmaGg"
    title: "Dabaoski naming migration and local link updates"
  - resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9"
    title: "Promoted from docs/HANDS_ON_ASSESSMENT.md to docs/WALKTHROUGH.md with live-verified C3 workflow and end-to-end OpenSSH ecdsa384-sk validation"
  - resource: "agy://6306bb65-88bd-4a52-ba60-a0d3d24f0498"
    title: "Polished walkthrough with verified Dabao X6PKYD silicon outputs, render.rs-exact baosk-monitor formatting, per-step troubleshooting cues, and stock-xous.uf2 launch image decision matrix"
  - resource: "/docs/HANDS_ON_ASSESSMENT.md"
    title: "Previous home of the hands-on assessment guide (now redirects here)"
  - resource: "/docs/OPENSSH_ES384_SK.md"
    title: "OpenSSH ecdsa384-sk (sk-ecdsa-sha2-nistp384@openssh.com) reference guide"
  - resource: "/docs/DAILY_DRIVER_FIDO2.md"
    title: "Canonical daily-driver OpenSSH, pam-u2f, and systemd-cryptenroll guide"
  - resource: "/docs/SIZE_OPTIMIZATION.md"
    title: "Canonical C0/C2/C3 size-optimization hub and live C3 Dabao verification"
  - resource: "/crates/dabaoski-monitor/README.md"
    title: "dabaoski-monitor host CLI reference"
  - resource: "/crates/dabaoski-monitor/src/render.rs"
    title: "Exact dabaoski-monitor event, virtual-LED banner, and captouch bar formatting"
  - resource: "/crates/dabaoski-signal/README.md"
    title: "dabaoski-signal wire codecs and telemetry level contract"
  - resource: "/services/dabaoski-presence-svc/README.md"
    title: "dabaoski-presence-svc hardware modes, pins, and signalling features"
  - resource: "/design/service-decomposition/option3-report.gem4n.md"
    title: "Option 3 7-ELF and 8-ELF + PQC C3/C2 measurements and symbol isolation proofs"
  - resource: "/scripts/build_services.sh"
    title: "Multi-profile (c0/c2/c3) and multi-topology (4elf/opt3/opt3-pqc) RV32IMAC build wrapper"
  - resource: "/scripts/package_apps.sh"
    title: "Ascending align_off sorted multi-ELF IniF packager and dual-signing wrapper"
  - resource: "/scripts/dabao_flash.py"
    title: "Serial UF2 flasher, boot1 REPL helper, and offline IniF verifier"
  - resource: "/scripts/ctap_verify.py"
    title: "CTAPHID INIT/PING and CTAP2.1 ES256/ES384 verification harness"
  - resource: "/docs/FEATURES.md"
    title: "Dabaoski feature catalog and size recipes"
  - resource: "/docs/BUILD_AND_FLASH.md"
    title: "Build, packaging, emcc guard, and Dabao flashing runbook"
  - resource: "/docs/UPSTREAM_ISSUES.md"
    title: "Upstream xous-core / xous-tools / xous-ipc issue tracker (UP-1..UP-10)"
---

# Dabao Walkthrough & `dabaoski-monitor` Reference

A **bare Baochip Dabao** has **no onboard LED, no display, no buzzer, and no user-readable onboard buttons** (`RESET` pulls `RUN` low; `PROG` drives the `EMS4000RSW` USB mux / `boot1` entry). To make a bare Dabao feel tangible, inspectable, and tunable as a FIDO2 authenticator, `Dabaoski` pairs:

- **Input (zero external parts):** `bare-presence` BIO capacitive touch on **`PB12` / `BIO[12]`** (the SE corner pad sitting directly above `GND` — bridging `PB12` + `GND` with a finger gives both a strong RC rise-time delta and an ESD path to ground).
- **Output & Telemetry (over the same single USB-C cable):** `dabaoski-monitor`, talking to `dabaoski-presence-svc` (or `dabao-ctl-svc` in Option 3) over Dabao's stock USB CDC-ACM serial interface (`/dev/ttyACM*`) while FIDO2 / CTAP2 runs simultaneously on USB HID (`Usage Page 0xF1D0`, `/dev/hidraw*`).

Use this walkthrough to go **step by step from flashing a C3 image → tuning `PB12` touch → creating and validating a real OpenSSH `ecdsa384-sk` (ES384 / NIST P-384) key → confirming RRAM persistence across reboot → choosing your production launch image**, with verified expected outputs and recovery cues at every step.

---

## Part 1 — Reference Explainer: `dabaoski-monitor` & Device Signalling

### 1.1 How the Pieces Fit Together

```mermaid
flowchart LR
  host_fido["Host FIDO2 Client (ssh-keygen -t ecdsa384-sk / fido2-token / browser)"] -->|USB HID 0xF1D0| usb_svc["usb-bao1x (Xous OS)"]
  host_mon["Host dabaoski-monitor CLI (/dev/ttyACM*)"] <-->|USB CDC-ACM Serial| usb_svc
  usb_svc <-->|u2f_wait_incoming / u2f_send| ctap_svc["dabaoski-ctap-svc (google/OpenSK ES256+ES384)"]
  usb_svc <-->|serial_send_nb / serial_wait_binary| pres_svc["dabaoski-presence-svc (PB12 captouch + WireCodec)"]
  ctap_svc <-->|Xous IPC: BeginCheck / SetWink / PresenceEvent| pres_svc
  ctap_svc <-->|Xous IPC: opaque crypto ops| crypto_svc["dabaoski-crypto-svc (Zkn AES + ComboHash SHA-2)"]
  ctap_svc <-->|Xous IPC: encrypted RRAM| store_svc["dabaoski-store-svc (44 KiB stock / 256 KiB --keysize)"]
```

- **Zero-interference separation:** FIDO2 CTAP2 traffic stays on USB HID (`0xF1D0`), while virtual-LED status, live captouch tuning, and runtime controls run on USB CDC-ACM (`/dev/ttyACM*`).
- **Non-blocking TX on device:** `serial_send_nb()` is fire-and-forget in `usb-bao1x` — if nothing on the host has `/dev/ttyACM*` open, packets drop silently and **never stall** CTAP2 or touch detection.
- **Zero-cost when disabled:** When none of the `signal-*` Cargo features are enabled, `dabaoski-presence-svc` links **0 symbols** from `dabaoski-signal`, `usb-bao1x`, `postcard`, and `cobs`.

### 1.2 Compile-Time Burn-In Ceiling vs. Runtime Dial

`crates/dabaoski-signal` separates **what gets compiled into RRAM** from **how noisy the device is right now**:

| Compile-Time Feature (`dabaoski-presence-svc`) | Burned-In `MAX_LEVEL` | What Gets Compiled In |
| --- | --- | --- |
| *(none — default)* | `Off` | **0 bytes** signalling overhead. |
| `signal-serial-status` | `Status` | Minimal virtual-LED events only: `BootReady`, `UpPrompt`, `UpConfirmed`, `UpDeclined`, `UpCancelled`, `Wink`, `Fault`. |
| `signal-serial-telemetry` | `Telemetry` | Adds `StatusSnapshot`, `Pong`, `Ack`, `Err`, uptime/check counters. |
| `signal-serial-tuning` | `Tuning` | Adds `CapCalibrated` and live `CapSample { pin, raw, baseline, delta, threshold, touched }` stream for `PB12` tuning. |

- **Default runtime level at boot:** Always starts at **`Status`** (clamped to `MAX_LEVEL`), even on a `signal-serial-tuning` build, so the board does **not** flood `/dev/ttyACM*` with idle captouch frames until you ask for them.
- **Runtime dialing (`signal-serial-rx`):** Dial verbosity up or down live (`off` → `status` → `telemetry` → `tuning`, clamped to `MAX_LEVEL`) via `dabaoski-monitor level <lvl>`.
- **Opt-in software reboot (`signal-serial-reboot`):** Lets HIL builds reboot back into `boot1` (`1d50:6196`) over USB (`dabaoski-monitor reboot`) without pressing physical buttons, while production builds leave reboot disabled.

> **Important `usb-bao1x` rule:** Do **not** enable `dabaoski-ctap-svc/hw-serial-ctl` and `dabaoski-presence-svc/signal-serial-rx` in the same image — `usb-bao1x` has only one CDC-ACM RX hook. Use `dabaoski-presence-svc/signal-serial-rx,dabaoski-presence-svc/signal-serial-reboot` for HIL.

### 1.3 Compile-Time Wire Codecs (Device & Host)

Both device and host share one `#![no_std]` `WireCodec` trait and `FrameAccumulator` in [`crates/dabaoski-signal`](../crates/dabaoski-signal/README.md). On the device you pick **one** codec at compile time (precedence: `postcard > kv > jsonl`):

| Codec | Device Feature | Delimiter | Bidirectional `Tuning+RX` Cost (`dabaoski-presence-svc`, C0) | Best For |
| --- | --- | --- | ---: | --- |
| **Postcard + COBS** | `signal-wire-postcard` | `0x00` | **+11.57 KiB** (smallest bidirectional!) | Tightest RRAM budget + cleanest binary framing; requires `dabaoski-monitor` to decode. |
| **Symmetric KV Text** | `signal-wire-kv` | `\n` | +14.63 KiB *(+4.45 KiB TX-only!)* | Human-readable `verb key=val` lines directly with `cat` / `tio`; smallest TX-only footprint. |
| **JSONL** | `signal-wire-jsonl` *(default)* | `\n` | +14.86 KiB *(+4.52 KiB TX-only)* | Piping straight into `jq`, scripts, or `cat /dev/ttyACM0`. |

On the host, `dabaoski-monitor` defaults to compiling **all three** (`--wire auto`), or you can compile a single-codec host binary with zero extra dependencies:

```bash
# Multi-wire host binary (default — auto-detects all 3 codecs)
cargo build --release -p dabaoski-monitor

# Single-codec host binaries (JSONL/KV builds compile 0 postcard/cobs/serde crates)
cargo build --release -p dabaoski-monitor --no-default-features --features wire-postcard
cargo build --release -p dabaoski-monitor --no-default-features --features wire-jsonl
cargo build --release -p dabaoski-monitor --no-default-features --features wire-kv
```

### 1.4 `dabaoski-monitor` CLI Reference

Global options (valid before or after subcommands):
- `-p, --port <PATH>` — serial port (auto-discovers `/dev/serial/by-id/usb-Baochip*` or `/dev/ttyACM0` if omitted).
- `-w, --wire <auto|jsonl|kv|postcard>` — wire codec (defaults to `auto`, or to the sole codec in single-codec builds). Always pass `--wire postcard` for one-shot commands against `signal-wire-postcard` builds before unsolicited frames arrive.
- `--raw` — also print raw wire frames (`raw(Jsonl): ...`, `raw(Kv): ...`, or `raw(Postcard NB): ...` hex bytes).
- `--timeout-ms <MS>` — reply timeout for one-shot commands (default `2000`).

Exact formatted lines (matching [`crates/dabaoski-monitor/src/render.rs`](../crates/dabaoski-monitor/src/render.rs)):

| Command | What It Does | Exact Rendered Output |
| --- | --- | --- |
| `dabaoski-monitor watch [--scroll-lock]` *(default)* | Streams prompt banners and live capacitive readings. Add `--scroll-lock` to mirror prompts and winks onto a host keyboard LED. | `[UP PROMPT]  Touch or press the key to confirm (t=14210ms)` |
| `dabaoski-monitor ping` | Sends `Ping`, prints device uptime. | `[PONG]       uptime=1759ms` |
| `dabaoski-monitor status` | Queries full status snapshot (mode, runtime/max level, blink config, UP check/confirm counters, uptime). | `[STATUS]     mode=bare level=status/tuning blink=0x200/300ms checks=0 confirms=0 uptime=1762ms` |
| `dabaoski-monitor level [off\|status\|telemetry\|tuning]` | Queries or sets runtime verbosity (clamped to compiled `MAX_LEVEL`). | `[LEVEL]      level=tuning max=tuning (t=1765ms)` |
| `dabaoski-monitor cap` | Requests an immediate `PB12` captouch reading (works even while runtime level is `status`!). | `PB12 raw=53   base=51   delta=+2   thr=5  [##........] idle` |
| `dabaoski-monitor blink [--count N] [--on-ms X] [--off-ms Y]` | Queries or rewrites runtime blink pattern (`count=0` continuous, `count=N` finite cycles, independent `on_ms`/`off_ms` in `20..=5000` ms). | `[BLINK]      count=3 on_ms=120 off_ms=240 (t=1818ms)` |
| `dabaoski-monitor wink` | Triggers a visual wink / blink test burst on the device. | `[ACK]        wink (t=1821ms)` |
| `dabaoski-monitor reboot` | Reboots Dabao into `boot1` (`1d50:6196`) if built with `signal-serial-reboot`. | `[ACK]        reboot (t=4145328ms)` |

### 1.5 Every Channel Available Today to Watch Dabao

| Channel | Works on Stock `xous.uf2`? | Extra Hardware? | What You Can See |
| --- | :---: | :---: | --- |
| **`dabaoski-monitor` over USB CDC-ACM (`/dev/ttyACM*`)** | **Yes** | None | Virtual-LED states (`UpPrompt`, `Confirmed`, `Declined`, `Cancelled`, `Wink`), live `PB12` captouch `raw`/`base`/`delta` meter, status/check counters, runtime `level`/`blink`/`wink`/`reboot`. |
| **FIDO HID (`0xF1D0`) + `CTAPHID_KEEPALIVE`** | **Yes** | None | Active CTAP2 client sees `KEEPALIVE(PROCESSING)` / `KEEPALIVE(UPNEEDED)` every ~100 ms; `signal-hid-keepalive` logs CID/keepalive transitions; `vendor-telemetry` (`0x44`) exposes KV/credential counts. |
| **Host `--scroll-lock` (`dabaoski-monitor watch --scroll-lock`)** | **Yes** *(needs writable sysfs LED)* | None | Blinks your desk keyboard's Scroll Lock LED from serial events using your runtime `count`/`on_ms`/`off_ms` config. |
| **Device HID `signal-scroll-lock`** | **No (`UP-10`)** | None | Native zero-daemon Scroll Lock LED blinking — blocked on stock `xous.uf2` by [`UP-10`](UPSTREAM_ISSUES.md#up-10-usb-bao1x-opcodesendkeycode-maps-raw-hid-usage-ids-as-ascii-characters); fixed in `~/src/xous-core-hidfix` (`bf747e88`). |
| **Hardware UART2 (`PB13` RX / `PB14` TX @ 1 Mbaud)** | **Yes** | 3.3 V USB-UART adapter | Full Xous kernel + service `log::info!`/`warn!` stream. |
| **External LED (`bio-presence` WS2812 or `gpio-presence` LED on `PB5`)** | **Yes** | Breadboard + LED | Physical RGB / single-color blink feedback alongside external `PB1` touch/button. |

---

## Part 2 — Step-by-Step Live Walkthrough

Open **two terminal windows** at the root of your Dabaoski checkout:
- **Terminal A (Observer):** dedicated to `dabaoski-monitor watch` so you see every device transition happen in real time.
- **Terminal B (Driver):** runs build/flash commands, one-shot `dabaoski-monitor` queries, and OpenSSH / FIDO2 operations.

> **Linux `/dev/ttyACM0` concurrency note:** FIDO2 HID (`/dev/hidraw*` in Terminal B) and `dabaoski-monitor watch` (`/dev/ttyACM0` in Terminal A) use **separate USB interfaces** and run simultaneously with zero contention. By contrast, running a one-shot `dabaoski-monitor` serial command in Terminal B while `watch` already holds `/dev/ttyACM0` open in Terminal A means Linux delivers each incoming serial byte to only one reader (often Terminal A). Whenever a step runs one-shot `dabaoski-monitor` commands (`level`, `blink`, `wink`, `status`), either run them right before starting `watch` or pause `watch` (`Ctrl-C`) briefly if you want Terminal B to print the reply itself.

### Step 0 — Preflight Check (Terminal B)

Verify Dabao's USB state (`1d50:6196` = `boot1`, `1d50:6197` = Xous), confirm device permissions, and check that your local OpenSSH advertises ES384 (`sk-ecdsa-sha2-nistp384@openssh.com`):

```bash
lsusb | grep -i 1d50
ls -la /dev/serial/by-id/usb-Baochip* /dev/ttyACM* /dev/hidraw* 2>/dev/null || true

ssh -V
ssh -Q key | grep -i nistp384
ssh -Q sig | grep -i nistp384
```

**Expected output (verified on Dabao `X6PKYD` and local upgraded OpenSSH):**

```text
# lsusb — in boot1 bootloader:
Bus 003 Device 112: ID 1d50:6196 OpenMoko, Inc. Baochip-1x

# lsusb — once Xous is running:
Bus 003 Device 124: ID 1d50:6197 OpenMoko, Inc. Dabao

# /dev/serial/by-id & /dev/ttyACM0:
lrwxrwxrwx 1 root root 13 ... /dev/serial/by-id/usb-Baochip_Baochip-1x_X6PKYD-if00 -> ../../ttyACM0   # in boot1
lrwxrwxrwx 1 root root 13 ... /dev/serial/by-id/usb-Baochip_Dabao_X6PKYD-if02 -> ../../ttyACM0        # in Xous
crw-rw----+ 1 root dialout 166, 0 ... /dev/ttyACM0

# OpenSSH ES384 check:
OpenSSH_10.6p2, OpenSSL 3.6.3 9 Jun 2026
sk-ecdsa-sha2-nistp384@openssh.com
sk-ecdsa-sha2-nistp384-cert-v01@openssh.com
sk-ecdsa-sha2-nistp384@openssh.com
webauthn-sk-ecdsa-sha2-nistp384@openssh.com
```

*(Note: builds from `openssh-portable` `master` before `10.7` is tagged still report `OpenSSH_10.6p2` in `ssh -V` — always trust `ssh -Q key | grep -i nistp384`!)*

Build the host monitor binary once:

```bash
cargo build --release -p dabaoski-monitor
```

**Troubleshooting Step 0:**
- **No `1d50` line from `lsusb`:** Verify you are using a data-capable USB-C cable (not charge-only), then hold **PROG** while plugging in to force `boot1` (`1d50:6196`).
- **`/dev/ttyACM0` or `/dev/hidraw*` lacks `+` ACL or your user gets `Permission denied`:** Install `/etc/udev/rules.d/70-baochip-dabao.rules` from [`docs/BUILD_AND_FLASH.md`](BUILD_AND_FLASH.md#71-udev-rules-1d506197--hidraw--ttyacm), add yourself to `dialout`, reload udev rules, and replug Dabao.
- **`ssh -Q key | grep -i nistp384` prints nothing:** Your host still runs distro OpenSSH <= `10.6p2`. Either build `openssh-portable` side-by-side into `/opt/openssh-es384` (see [`docs/OPENSSH_ES384_SK.md`](OPENSSH_ES384_SK.md#if-your-host-still-ships-openssh--106p2-build-openssh-portable-side-by-side)) or use `-t ecdsa-sk` (P-256) in Step 5.

### Step 1 — Build (C3 Ultra-Small), Package & Flash (Terminal B)

Build all 4 isolated Xous services using our live-verified **C3** profile (`365 KiB` dual-signed, `+507 KiB` free, 2.3 s flash — switch `--profile c2` if you want full UART2 panic strings during debugging):

```bash
./scripts/build_services.sh --profile c3 --topology 4elf --offline \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-ctap-svc/signal-hid-keepalive,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao,dabaoski-presence-svc/signal-serial-tuning,dabaoski-presence-svc/signal-wire-postcard,dabaoski-presence-svc/signal-serial-rx,dabaoski-presence-svc/signal-serial-reboot
```

**Expected `[build_services]` banner & ELF `size` totals (verified on Dabao `X6PKYD`):**

```text
[build_services] topology=4elf profile=c3 keysize=stock-44k toolchain=nightly panic=immediate-abort packages=(dabaoski-store-svc dabaoski-presence-svc dabaoski-crypto-svc dabaoski-ctap-svc)
   Compiling ...
    Finished `release` profile [optimized] target(s) in ...s
```

Verified C3 4-ELF sizes: `dabaoski-store-svc` `46,553 B`, `dabaoski-presence-svc` `53,396 B`, `dabaoski-crypto-svc` `89,262 B`, `dabaoski-ctap-svc` `163,900 B` → dual-signed `apps-hil.img` = **`365 KiB`** (`apps-hil.uf2` = `747,008 B`, `1,459` UF2 blocks).

Package, dual-sign, and offline-verify `IniF` alignment (automatically strips lazy `emcc` shims and sorts ELFs by ascending `align_off`):

```bash
./scripts/package_apps.sh --topology 4elf --out-name apps-hil
```

**Expected `package_apps.sh` output:**

```text
[package_apps] IniF order: dabaoski-store-svc (align_off=0x0f4)
[package_apps] IniF order: dabaoski-presence-svc (align_off=0x0f4)
[package_apps] IniF order: dabaoski-crypto-svc (align_off=0x0f8)
[package_apps] IniF order: dabaoski-ctap-svc (align_off=0x0f8)
[package_apps] Creating detached 4-ELF image (topology=4elf, --detached-offset 2494464)...
...
[package_apps] Dual-signing (Ed25519 + SLH-DSA) with .../xous-sign-image...
...
[package_apps] Verifying IniF offsets via scripts/dabao_flash.py verify...
[verify] OK: .test-agent/hil/apps-hil.uf2
-rw-r--r-- 1 ... 365K ... .test-agent/hil/apps-hil.img
-rw-r--r-- 1 ... 730K ... .test-agent/hil/apps-hil.uf2
```

If Dabao is currently in Xous (`1d50:6197`), reboot it to `boot1` first (`./target/release/dabaoski-monitor --wire postcard reboot`, or hold **PROG** + tap **RESET**). Then flash (~2.3 s for C3!) and boot:

```bash
PORT=$(readlink -f /dev/serial/by-id/usb-Baochip_* | head -n 1)
DABAO_PORT="$PORT" python3 scripts/dabao_flash.py flash .test-agent/hil/apps-hil.uf2
DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd boot 0.5
```

**Expected flash & boot output (verified live on Dabao `X6PKYD`):**

```text
[flash] .test-agent/hil/apps-hil.uf2: 747008 bytes (1459 UF2 blocks)
  250/1459 blocks (17.1%, 645 blk/s, 0.4s)
  500/1459 blocks (34.3%, 647 blk/s, 0.8s)
  750/1459 blocks (51.4%, 647 blk/s, 1.2s)
  1000/1459 blocks (68.5%, 647 blk/s, 1.5s)
  1250/1459 blocks (85.7%, 647 blk/s, 1.9s)
  1459/1459 blocks (100.0%, 647 blk/s, 2.3s)
[flash] DONE .test-agent/hil/apps-hil.uf2: range 0x602ffd00..0x6035b000 in 2.3s
```

`cmd boot 0.5` prints `boot1`'s brief handoff message (or disconnects cleanly as USB re-enumerates). Wait ~2 seconds and confirm `1d50:6197` (`OpenMoko, Inc. Dabao`) appears in `lsusb`.

**Troubleshooting Step 1:**
- **`error: rust-src is not installed for toolchain 'nightly'`:** Run `rustup component add rust-src --toolchain nightly` (or fall back to `--profile c0` on prebuilt `1.100.1`).
- **`error: xous-core@ce9a96e16 checkout not found`:** Pass `--xous-core /path/to/xous-core` (or `export XOUS_CORE_DIR=...`) to `scripts/package_apps.sh`.
- **`RuntimeError: Dabao is NOT in boot1 mode (1d50:6196); refusing to flash!`:** Dabao is still in Xous (`1d50:6197`). Reboot to `boot1` via `./target/release/dabaoski-monitor --wire postcard reboot` or hold **PROG** + tap **RESET**.
- **After `cmd boot`, Dabao stays on `1d50:6196` or refuses to boot detached apps:** A factory-sealed board rejects dev-signed `apps.uf2` until matching dev-signed `loader.uf2` + `xous.uf2` from `xous-core@ce9a96e16` are flashed once (see [`docs/BUILD_AND_FLASH.md`](BUILD_AND_FLASH.md#2-obtaining-matching-loaderuf2-and-xousuf2); note that entering developer mode erases factory secrets).

### Step 2 — First Contact & Sanity Check (Terminal B)

```bash
MON=./target/release/dabaoski-monitor
"$MON" --wire postcard ping
"$MON" --wire postcard status
"$MON" --wire postcard cap
python3 scripts/ctap_verify.py ping
fido2-token -L
DEV="$(fido2-token -L | awk -F: '/vendor=0x1d50, product=0x6197/{print $1; exit}')"
fido2-token -I "$DEV" | grep -E 'proto|caps|version strings|extension strings|aaguid|algorithms'
```

**Expected output** (timings from Dabao `X6PKYD`, with the current command and ping labels):

```text
# dabaoski-monitor --wire postcard ping / status / cap:
[PONG]       uptime=1759ms
[STATUS]     mode=bare level=status/tuning blink=0x200/300ms checks=0 confirms=0 uptime=1762ms
PB12 raw=53   base=51   delta=+2   thr=5  [##........] idle

# scripts/ctap_verify.py ping:
CTAPHID_INIT OK (3.8 ms): dev=/dev/hidraw13 CID=00000001 proto=2 caps=0x0d
CTAPHID_PING #0 OK (3.9 ms): echoed b'dabaoski-dabao-ping-0'
CTAPHID_PING #1 OK (4.0 ms): echoed b'dabaoski-dabao-ping-1'
CTAPHID_PING #2 OK (4.0 ms): echoed b'dabaoski-dabao-ping-2'

# fido2-token -L:
/dev/hidraw13: vendor=0x1d50, product=0x6197 (Baochip Dabao)

# fido2-token -I "$DEV" (key lines):
proto: 0x02
caps: 0x0d (wink, cbor, nomsg)
version strings: FIDO_2_0, FIDO_2_1
extension strings: hmac-secret, credProtect, minPinLength, credBlob
aaguid: f9ecb29aecd3412ea212a7b62eb18a83
algorithms: es256 (public-key), es384 (public-key)
```

What "healthy" looks like:
- `ping` → `[PONG]       uptime=...ms` on the very first try (no decode errors, no buffered flood).
- `status` → `mode=bare level=status/tuning blink=0x200/300ms checks=0 confirms=0` (`status/tuning` confirms runtime starts quiet while `tuning` is compiled in).
- `cap` → `PB12 raw=53   base=51   delta=+2   thr=5  [##........] idle` (`base > 0` confirms BIO captouch calibrated cleanly).
- `ctap_verify.py ping` → `CTAPHID_INIT OK` + 3× `CTAPHID_PING OK` (~3.8–4.0 ms each).
- `fido2-token -I` → `FIDO_2_0, FIDO_2_1`, `DEFAULT_DABAO_AAGUID` (`f9ecb29a-ecd3-412e-a212-a7b62eb18a83`), and **`algorithms: es256 (public-key), es384 (public-key)`** (`es256 (-7), es384 (-35)`).

*(If you build with `signal-wire-jsonl` and pass `--raw`, `dabaoski-monitor` prints the raw wire frame right above each rendered line — verified on Dabao `X6PKYD`:)*

```text
raw(Jsonl): {"ev":"status","mode":"bare","level":"tuning","max":"tuning","blink_count":0,"blink_on_ms":200,"blink_off_ms":300,"up_checks":0,"up_confirms":0,"uptime_ms":1622,"t":1622}
raw(Jsonl): {"ev":"cap","pin":12,"raw":55,"base":55,"d":0,"thr":5,"touch":false,"t":858}
```

**Troubleshooting Step 2:**
- **`dabaoski-monitor: timed out after 2000 ms waiting for reply to Ping`:** Confirm you passed `--wire postcard` (in `--wire auto`, outbound commands default to text until a postcard frame is observed), ensure no other process (`screen`, `picocom`, or another `dabaoski-monitor watch`) has `/dev/ttyACM0` open, and verify `dabaoski-ctap-svc/hw-serial-ctl` was not enabled alongside `signal-serial-rx`.
- **`No Dabao FIDO HID device (1d50:6197, Usage Page 0xF1D0) found` or `fido2-token -L` is empty:** Verify `lsusb | grep 1d50:6197` and check `/dev/hidraw*` ACL permissions (`70-baochip-dabao.rules`).
- **`cap` returns `[ERR]        unavailable` or `[FAULT]      captouch_init_failed`:** BIO captouch failed to initialize on `PB12` (or firmware was built with `gpio-presence` / `dev-auto-presence`). Check `status` for `mode=bare`.

### Step 3 — Live `PB12` Capacitive Touch Tuning

1. In **Terminal B**, dial verbosity up to `tuning` first (so Terminal B receives the clean `[LEVEL]` reply before Terminal A opens `/dev/ttyACM0`):
   ```bash
   ./target/release/dabaoski-monitor --wire postcard level tuning
   ```
   **Expected Terminal B output (verified on Dabao `X6PKYD`):**
   ```text
   [LEVEL]      level=tuning max=tuning (t=1765ms)
   ```

2. In **Terminal A**, start the live watcher:
   ```bash
   ./target/release/dabaoski-monitor --wire postcard watch
   ```
   *(Add `--raw` to see raw `raw(Postcard NB): ...` hex frames alongside the bars.)*

   **Expected Terminal A output** (idle noise → placing a fingertip across Dabao's SE corner `PB12` + `GND` → releasing):
   ```text
   dabaoski-monitor: watching /dev/serial/by-id/usb-Baochip_Dabao_X6PKYD-if02 ...
   PB12 raw=51   base=51   delta=+0   thr=5  [..........] idle
   PB12 raw=53   base=51   delta=+2   thr=5  [##........] idle
   PB12 raw=52   base=51   delta=+1   thr=5  [#.........] idle
   PB12 raw=58   base=51   delta=+7   thr=5  [#######...] TOUCHED
   PB12 raw=64   base=51   delta=+13  thr=5  [##########] TOUCHED
   PB12 raw=66   base=51   delta=+15  thr=5  [##########] TOUCHED
   PB12 raw=52   base=51   delta=+1   thr=5  [#.........] idle
   ```
   *(Each `#` equals `10%` of `2 × thr`, so at default `thr=5` the bar reaches `[#####.....]` right at threshold `delta=+5` and saturates at `[##########]` for `delta >= +10`.)*

3. **Run physical touch experiments on Dabao's SE corner (`PB12` + `GND`) and interpret the readings:**

   | Observed `PB12` Behavior | Meaning | What to Do |
   | --- | --- | --- |
   | `delta=+0..+2`, `[..........]`–`[##........]`, `idle` | Normal untouched noise floor (`base` ~45–60 on bare Dabao). | Healthy baseline; no false UP triggers. |
   | `delta=+3..+4`, `[###.......]`–`[####......]`, `idle` while touching | Touch capacitance is just below default `thr=5` (`DEFAULT_CAPTOUCH_THRESHOLD`). | Bridge **both** `PB12` and the adjacent `GND` pad firmly, or rebuild with `dabaoski-presence-svc/captouch-sensitive` (`thr=2`). |
   | `delta >= +5`, `[#####.....]`–`[##########]`, `TOUCHED` | Solid capacitive touch recognized (`≥ 60 ms` debounce confirms UP). | Ready for Step 5 OpenSSH / FIDO2 signing. |
   | Readings briefly freeze while pressed firmly, then jump/resume on release | **Damp-finger / low-impedance pause:** damp skin pulled `PB12` below `V_IH`, pausing `bio-lib/captouch` at `mv x20, x0` until release. | Dry fingertip slightly or use lighter pad contact across `PB12` + `GND`. |

4. When finished tuning, dial back to `status` (pause Terminal A with `Ctrl-C` first if you want Terminal B to print `[LEVEL]`, or keep `tuning` active through Step 5 to watch live `PB12` bars during real SSH prompts!):
   ```bash
   ./target/release/dabaoski-monitor --wire postcard level status
   ```
   **Expected Terminal B output (verified on Dabao `X6PKYD`):**
   ```text
   [LEVEL]      level=status max=tuning (t=1824ms)
   ```

**Troubleshooting Step 3:**
- **`[ERR]        level_not_compiled (t=...)`:** Firmware was built with `signal-serial-status` or `signal-serial-telemetry` instead of `signal-serial-tuning`. Rebuild with `dabaoski-presence-svc/signal-serial-tuning`.
- **Terminal B times out on `level tuning` while Terminal A immediately starts printing `PB12` lines:** Normal Linux `/dev/ttyACM0` reader contention — the command succeeded and Terminal A consumed the `[LEVEL]` frame.

### Step 4 — Virtual-LED, Blink Config & Wink Test

Test runtime blink reconfiguration and wink from **Terminal B** (pause Terminal A `watch` briefly to inspect the direct replies, then resume `watch --scroll-lock` to observe host LED mirroring):

```bash
./target/release/dabaoski-monitor --wire postcard blink --count 3 --on-ms 120 --off-ms 240
./target/release/dabaoski-monitor --wire postcard wink
./target/release/dabaoski-monitor --wire postcard status
```

**Expected Terminal B output (exact verified Dabao `X6PKYD` lines):**

```text
[BLINK]      count=3 on_ms=120 off_ms=240 (t=1818ms)
[ACK]        wink (t=1821ms)
[STATUS]     mode=bare level=status/tuning blink=3x120/240ms checks=0 confirms=0 uptime=1825ms
```

*(Note: when a FIDO2 client sends `CTAPHID_WINK` over USB HID rather than `dabaoski-monitor wink` over serial, **Terminal A** prints `[WINK ON]    Authenticator wink active (t=...)` followed by `[WINK OFF]   Authenticator wink ended (t=...)`.)*

**Optional — host-side Scroll Lock LED on stock `xous.uf2`:**

```bash
# Grant temporary group write access to host keyboard Scroll Lock LEDs
sudo chgrp "$USER" /sys/class/leds/input*::scrolllock/brightness
sudo chmod g+w /sys/class/leds/input*::scrolllock/brightness
```

Start **Terminal A** with `--scroll-lock`:

```bash
./target/release/dabaoski-monitor --wire postcard watch --scroll-lock
```

**Expected Terminal A startup + response to `dabaoski-monitor --wire postcard wink` from Terminal B:**

```text
dabaoski-monitor: --scroll-lock active on 1 LED device(s)
dabaoski-monitor: watching /dev/serial/by-id/usb-Baochip_Dabao_X6PKYD-if02 ...
[ACK]        wink (t=24110ms)
```

Your desk keyboard's physical Scroll Lock LED blinks `3× (120 ms ON / 240 ms OFF)` and automatically restores its original on/off state.

**Troubleshooting Step 4:**
- **`dabaoski-monitor: --scroll-lock: found 1 Scroll Lock LED(s) ... but cannot write (Permission denied (os error 13)) ... — continuing with terminal banners only`:** Run the `chgrp`/`chmod g+w` commands above (or add a udev rule) so `dabaoski-monitor` can toggle `/sys/class/leds/*::scrolllock/brightness`.
- **`to set blink config, provide all of --count, --on-ms, and --off-ms`:** Either pass all three flags to update the blink pattern, or omit all three (`dabaoski-monitor --wire postcard blink`) to query the current pattern.
- **Want continuous blinking during UP prompts again?** Restore default `count=0`: `./target/release/dabaoski-monitor --wire postcard blink --count 0 --on-ms 200 --off-ms 300`.

### Step 5 — Validate OpenSSH `ecdsa384-sk` (ES384 / NIST P-384) End-to-End!

Keep **Terminal A** running `dabaoski-monitor --wire postcard watch` (with `level tuning` enabled beforehand so you see `[UP PROMPT]` **plus** the live `PB12` bar crossing `thr=5` as you touch the corner!). Because OpenSSH talks over USB HID (`/dev/hidraw*`), Terminal A and Terminal B run concurrently with zero interference.

#### 5A. Generate a Real Resident `ecdsa384-sk` Key on Dabao (Terminal B)

*(Note: `-O resident` requires a FIDO2 ClientPIN on Dabao. If you have not set a PIN yet, run `fido2-token -S "$DEV"` once — or omit `-O resident` for a non-resident ES384 test key.)*

```bash
mkdir -p .test-agent/hil/ssh-es384
ssh-keygen -t ecdsa384-sk -O resident -O application=ssh:dabao-walkthrough \
  -C "dabao-es384-test" -f .test-agent/hil/ssh-es384/id_ecdsa384_sk
```

**Watch Terminal A + Terminal B side-by-side:**

**Terminal A (Observer — exact `render.rs` output):**

```text
[UP PROMPT]  Touch or press the key to confirm (t=48120ms)
PB12 raw=52   base=51   delta=+1   thr=5  [#.........] idle
PB12 raw=63   base=51   delta=+12  thr=5  [##########] TOUCHED
[CONFIRMED]  User presence confirmed (t=48840ms)
```

**Terminal B (Driver):**

```text
Generating public/private ecdsa384-sk key pair.
You may need to touch your authenticator to authorize key generation.
Enter PIN for authenticator:
Enter passphrase for ".test-agent/hil/ssh-es384/id_ecdsa384_sk" (empty for no passphrase):
Enter same passphrase again:
Your identification has been saved in .test-agent/hil/ssh-es384/id_ecdsa384_sk
Your public key has been saved in .test-agent/hil/ssh-es384/id_ecdsa384_sk.pub
The key fingerprint is:
SHA256:... dabao-es384-test
```

What happened on Dabao: `dabaoski-crypto-svc` generated the NIST P-384 key using hardware SCE ComboHash SHA-384 + `Zkn` AES wrapping (inside its MMU-isolated vault), and `dabaoski-store-svc` persisted the encrypted resident key in RRAM.

Inspect the generated public key — it MUST begin with **`sk-ecdsa-sha2-nistp384@openssh.com`**:

```bash
cat .test-agent/hil/ssh-es384/id_ecdsa384_sk.pub
```

**Expected output:**

```text
sk-ecdsa-sha2-nistp384@openssh.com AAAAInNrLWVjZHNhLXNoYTItbmlzdHAzODRAb3BlbnNzaC5jb20AAAAI... dabao-es384-test
```

#### 5B. Cryptographically Sign & Verify Locally with `ssh-keygen -Y` (Zero Remote Server Needed!)

Prove Dabao produces a genuine hardware P-384 / SHA-384 signature that OpenSSH verifies cleanly:

```bash
# 1. Create a test payload and an allowed_signers file referencing our new key
printf 'Dabaoski ES384 hardware signature test\n' > .test-agent/hil/ssh-es384/msg.txt
printf 'dabao@local %s\n' "$(cat .test-agent/hil/ssh-es384/id_ecdsa384_sk.pub)" \
  > .test-agent/hil/ssh-es384/allowed_signers

# 2. Sign with Dabao (watch [UP PROMPT] in Terminal A, touch PB12 -> [CONFIRMED]!)
ssh-keygen -Y sign -f .test-agent/hil/ssh-es384/id_ecdsa384_sk -n file \
  .test-agent/hil/ssh-es384/msg.txt

# 3. Verify the hardware ES384 signature offline with OpenSSH!
ssh-keygen -Y verify -f .test-agent/hil/ssh-es384/allowed_signers \
  -I dabao@local -n file -s .test-agent/hil/ssh-es384/msg.txt.sig \
  < .test-agent/hil/ssh-es384/msg.txt
```

**Expected Terminal A output during `ssh-keygen -Y sign`:**

```text
[UP PROMPT]  Touch or press the key to confirm (t=62410ms)
PB12 raw=61   base=51   delta=+10  thr=5  [##########] TOUCHED
[CONFIRMED]  User presence confirmed (t=63090ms)
```

**Expected Terminal B output (`sign` + `verify`):**

```text
Signing file .test-agent/hil/ssh-es384/msg.txt
Confirm user presence for key ECDSA-SK SHA256:...
User presence confirmed
Write signature to .test-agent/hil/ssh-es384/msg.txt.sig

Good "file" signature for dabao@local with SK-ECDSA-SHA2-NISTP384 key SHA256:...
```

#### 5C. Bonus: Low-Level CTAP2 Script & WebAuthn Check

- **Python CTAP2 ES256 + ES384 timing harness** *(run on a Dabao with no ClientPIN set yet — touch `PB12` for each of the 4 prompts)*:
  ```bash
  python3 scripts/ctap_verify.py ctap2-make .test-agent/hil/ctap2-state.json
  ```
  **Expected output (`scripts/ctap_verify.py` format; pure Dabao crypto+RRAM time is ~241 ms ES256 / ~475 ms ES384 plus your touch reaction time):**
  ```text
  GetInfo OK: versions=['FIDO_2_0', 'FIDO_2_1'] aaguid=f9ecb29aecd3412ea212a7b62eb18a83 options={'rk': True, 'up': True, 'plat': False, 'clientPin': False, ...}
    algorithms=[{'alg': -7, 'type': 'public-key'}, {'alg': -35, 'type': 'public-key'}] max_msg_size=1024
  MakeCredential ES256 (alg=-7, rk=True) OK in ... ms: cred_id=...B fmt=packed
  GetAssertion (immediate) ES256 OK in ... ms: sign_count=1 sig_verified=True
  MakeCredential ES384 (alg=-35, rk=True) OK in ... ms: cred_id=...B fmt=packed
  GetAssertion (immediate) ES384 OK in ... ms: sign_count=1 sig_verified=True
  Saved 2 credentials to .test-agent/hil/ctap2-state.json
  ```
- **Browser WebAuthn:** Open `https://webauthn.io`, click Register and wait for `[UP PROMPT]  Touch or press the key to confirm` in Terminal A. On the bare board, tap `PB12` and `GND` together.

**Troubleshooting Step 5:**
- **`unknown key type ecdsa384-sk`:** Your `ssh-keygen` binary predates December 2026 ES384 support (`ssh -Q key | grep nistp384` is empty). Use `/opt/openssh-es384/bin/ssh-keygen` per [`docs/OPENSSH_ES384_SK.md`](OPENSSH_ES384_SK.md) or substitute `-t ecdsa-sk`.
- **`Key enrollment failed: invalid format` or `PIN required` when passing `-O resident`:** Set a FIDO2 PIN on Dabao first with `fido2-token -S "$DEV"`, then retry `ssh-keygen`.
- **`ctap_verify.py ctap2-make` fails with `CTAP error: 0x36 (PIN_REQUIRED)`:** `ctap_verify.py` sends unauthenticated CTAP2 calls intended for fresh/no-PIN HIL testing; once a PIN is set, use OpenSSH (`ssh-keygen -Y`) or WebAuthn instead.
- **`[UP PROMPT]` appears, you touch `PB12`, but `[CONFIRMED]` never fires:** Watch the `PB12` bar in Terminal A — if `delta < 5`, bridge `PB12` + `GND` more squarely or rebuild with `dabaoski-presence-svc/captouch-sensitive` (`thr=2`).

### Step 6 — Test `CTAPHID_CANCEL`, Reboot Persistence, & Resident Key Roaming

1. **Test `CTAPHID_CANCEL`:** Start another `ssh-keygen -Y sign`, wait until Terminal A prints `[UP PROMPT]`, then press **`Ctrl-C`** in Terminal B *without* touching `PB12`:

   **Expected Terminal A output:**
   ```text
   [UP PROMPT]  Touch or press the key to confirm (t=84120ms)
   [CANCELLED]  User presence check cancelled (t=86350ms)
   ```
   Confirm `dabaoski-presence-svc` disarms `PB12` cleanly (touching `PB12` afterward emits no stray `[CONFIRMED]`).

2. **Reboot Dabao cleanly over USB and prove the resident `ecdsa384-sk` key survived in RRAM:**
   Pause Terminal A (`Ctrl-C`) during reboot (the USB CDC-ACM device disappears while rebooting to `boot1`), then run in Terminal B:

   ```bash
   ./target/release/dabaoski-monitor --wire postcard reboot
   sleep 2.5
   PORT=$(readlink -f /dev/serial/by-id/usb-Baochip_* | head -n 1)
   DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd boot 0.5
   sleep 2.5
   ```

   **Expected `reboot` output (verified on Dabao `X6PKYD`):**
   ```text
   [ACK]        reboot (t=4145328ms)
   ```

   Re-open `watch` in Terminal A if desired, then verify signing **still** works post-reboot (touch `PB12` when prompted!):

   ```bash
   ssh-keygen -Y sign -f .test-agent/hil/ssh-es384/id_ecdsa384_sk -n file \
     .test-agent/hil/ssh-es384/msg.txt
   ssh-keygen -Y verify -f .test-agent/hil/ssh-es384/allowed_signers \
     -I dabao@local -n file -s .test-agent/hil/ssh-es384/msg.txt.sig \
     < .test-agent/hil/ssh-es384/msg.txt
   ```

   **Expected output:**
   ```text
   Signing file .test-agent/hil/ssh-es384/msg.txt
   Confirm user presence for key ECDSA-SK SHA256:...
   User presence confirmed
   Write signature to .test-agent/hil/ssh-es384/msg.txt.sig

   Good "file" signature for dabao@local with SK-ECDSA-SHA2-NISTP384 key SHA256:...
   ```

3. **Test resident-key roaming (downloads the key handle straight off Dabao RRAM onto a fresh directory):**

   ```bash
   mkdir -p .test-agent/hil/ssh-roam
   (cd .test-agent/hil/ssh-roam && ssh-keygen -K)
   ls -la .test-agent/hil/ssh-roam
   ```

   **Expected output:**
   ```text
   Enter PIN for authenticator:
   You may need to touch your authenticator to authorize key download.
   Enter passphrase for "id_ecdsa384_sk_rk_dabao-walkthrough" (empty for no passphrase):
   ...
   id_ecdsa384_sk_rk_dabao-walkthrough
   id_ecdsa384_sk_rk_dabao-walkthrough.pub
   ```

   *(If you ran `ctap2-make` in Step 5C, also verify post-reboot `sign_count` monotonicity:)*
   ```bash
   python3 scripts/ctap_verify.py ctap2-assert .test-agent/hil/ctap2-state.json
   ```
   ```text
   GetAssertion (POST-REBOOT) ES256 OK in ... ms: sign_count=2 (prev=1) sig_verified=True
   GetAssertion (POST-REBOOT) ES384 OK in ... ms: sign_count=2 (prev=1) sig_verified=True
   ```

**Troubleshooting Step 6:**
- **`[ERR]        reboot_disabled (t=...)`:** Firmware was built without `dabaoski-presence-svc/signal-serial-reboot` (intended for production images!). Reboot manually by unplugging/replugging USB-C or pressing **RESET**.
- **`serial read error` in Terminal A right after `reboot`:** Expected — USB disconnects when Dabao drops to `boot1` (`1d50:6196`) and re-enumerates once Xous boots (`1d50:6197`). Restart `dabaoski-monitor --wire postcard watch` after Xous comes back up.
- **`ssh-keygen -K` fails with `No FIDO authenticator found` or `PIN required`:** Confirm `1d50:6197` finished re-enumerating (`sleep 2.5`) and that a ClientPIN is set (`fido2-token -S "$DEV"`).

### Step 7 — Check Counters & Clean Wrap-Up

Pause `watch` in Terminal A (if running) and query final device status from Terminal B:

```bash
./target/release/dabaoski-monitor --wire postcard status
```

**Expected output** *(remember: runtime counters and RAM-only `blink` settings reset to defaults on the Step 6 reboot, so `checks` and `confirms` reflect every UP prompt completed since that reboot)*:

```text
[STATUS]     mode=bare level=status/tuning blink=0x200/300ms checks=2 confirms=2 uptime=38412ms
```

Verify `checks` and `confirms` incremented accurately for your post-reboot operations (and `confirms < checks` if you also ran a cancelled prompt after reboot). Next, pick your production launch image below, then follow [`docs/DAILY_DRIVER_FIDO2.md`](DAILY_DRIVER_FIDO2.md) and [`docs/OPENSSH_ES384_SK.md`](OPENSSH_ES384_SK.md) for daily-driver OpenSSH, `pam-u2f`, `systemd-cryptenroll`, and disabling `bootwait`.

---

## Part 3 — Choosing Your Launch Image (Decision Matrix)

All three **Launch-Ready FIDO2 Candidates** below run on **stock upstream-signed `xous.uf2`** (`872.75 KiB` `APP_RRAM_LEN`, `44 KiB` encrypted RRAM store = up to `204` encrypted ES384 resident keys with `large-blobs-2k`, zero `xous-core` fork required).

### 3.1 Stock `xous.uf2` Launch Candidates

The measurements below describe earlier builds. The [current default](FEATURES.md#what-ships-by-default)
is eight services with Ed25519, Postcard and `large-blobs-4k`. The commands
in this walkthrough explicitly select `4elf` to reproduce the recorded runs.

| Launch Candidate | Topology & ELFs | Dual-Signed Size (C3) & Stock Headroom | Key Capabilities & Isolation | Verification Status | When to Choose |
| --- | --- | --- | --- | --- | --- |
| **Candidate A — 4-ELF C3 Launch Key *(Recommended Today)*** | `4elf` (`store`, `presence`, `crypto`, `ctap`) | **`~365–440 KiB`**<br/>(**`+430–507 KiB` free**, `42–50%` of stock RRAM) | `es256` + `es384` + `ed25519` + `rk-budget-64` + `large-blobs-2k` + `ctap22-hmac-secret-mc` + `bare-presence` `PB12` + optional TX-only `signal-serial-status` (`signal-wire-kv`, `+4.45 KiB`). **Omit `signal-serial-reboot` in production!** | **Live-verified on Dabao `X6PKYD`** | **Ready to flash today** as your daily-driver FIDO2 key with proven silicon stability and >430 KiB free headroom. |
| **Candidate B — Option 3 7-ELF C3 Max-Isolation** | `opt3` (`dabao-ctl`, `dabao-indicator`, `dabaoski-hid`, `dabaoski-presence`, `dabaoski-store`, `dabaoski-crypto`, `dabaoski-ctap`) | **`432.5 KiB` base / `~500 KiB` daily-driver**<br/>(**`+370–440 KiB` free**, `50–57%` of stock RRAM) | Separates reusable `dabao-ctl-svc` + `dabao-indicator-svc`, isolates untrusted USB FIDO HID in `dabaoski-hid-svc`, and purifies `dabaoski-presence-svc` (`0` `usb_bao1x`, `0` `dabaoski_signal`) and `dabaoski-ctap-svc` (`0` `usb_bao1x`). *(Omit `dabao-ctl-svc/serial-reboot` for production!)* | **Offline-verified** (`dabao_flash.py verify` + 100% symbol isolation in [`option3-report.gem4n.md`](../design/service-decomposition/option3-report.gem4n.md)) — **needs 1 live silicon boot pass** | Choose for **maximum Xous MMU privilege separation** and reusable Dabao platform services once the single live silicon boot pass completes. |
| **Candidate C — Option 3 + PQC 8-ELF C3** | `opt3-pqc` (`opt3` + standalone `dabaoski-pqc-svc`) | **`504.5 KiB` base**<br/>(**`+368 KiB` free**, `57.8%` of stock RRAM) | Adds isolated FIPS 204 `ML-DSA-44` / `ML-DSA-65` vault on a dedicated `256 KiB` stack under its own `"baosk-pqc-v1"` keystore domain (`0` `ml-dsa` symbols in `dabaoski-crypto-svc` or `dabaoski-ctap-svc`). | **Offline-verified** (`dabao_flash.py verify` + symbol isolation proofs) — **needs live silicon boot pass** | Choose if you want an **isolated post-quantum ML-DSA sandbox** on stock `xous.uf2` without bloating the classical ECC vault. |

**Copy-paste build for Launch Candidate A (production-hardened 4-ELF C3 daily driver — zero `signal-serial-reboot`, TX-only `kv` status):**

```bash
./scripts/build_services.sh --profile c3 --topology 4elf --offline \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-ctap-svc/ed25519,dabaoski-ctap-svc/rk-budget-64,dabaoski-ctap-svc/large-blobs-2k,dabaoski-ctap-svc/ctap22-hmac-secret-mc,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-crypto-svc/ed25519,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao,dabaoski-presence-svc/signal-serial-status,dabaoski-presence-svc/signal-wire-kv

./scripts/package_apps.sh --topology 4elf --out-name apps-launch-c3
```

*(Append `,dabaoski-presence-svc/captouch-sensitive` if Step 3 showed light touches below `thr=5`, or drop `signal-serial-status,signal-wire-kv` entirely for `0 B` serial overhead.)*

### 3.2 Post-Launch Optional Tracks *(NOT Required for Launch — Require Custom `xous.uf2`)*

Do **not** block your FIDO2 launch on any of these tracks — each requires building and flashing a matching custom `xous.uf2` alongside `apps.uf2`:

| Post-Launch Track | Custom `xous.uf2` Branch | What It Unlocks | Why Defer Post-Launch |
| --- | --- | --- | --- |
| **`--keysize` (`keysize-256k` RRAM expansion)** | `~/src/xous-core-keysize` (`9479ef27`, `512 KiB` `APP_KEY_EXT`) | Expands encrypted storage from 44 to 256 KiB for higher resident-key limits. | The default blob array and 32 resident slots already fit in the stock store. See [storage options](FEATURES.md#7-optional-256-kib-credential-store). |
| **USB CCID + PIV Smartcard (`dabaoski-piv`)** | `~/src/xous-core-ccid` (USB CCID + `512 KiB` `APP_KEY_EXT`) | Adds ECC P-256/P-384 PIV smartcard applets (X.509 / GPG / PKCS#11) alongside FIDO2 over the same USB-C cable. | Separate smartcard track beyond launch FIDO2 / OpenSSH / `pam-u2f` / LUKS2 scope. |
| **Native Device HID Scroll Lock (`signal-scroll-lock`)** | `~/src/xous-core-hidfix` (`bf747e88`, fixes [`UP-10`](UPSTREAM_ISSUES.md#up-10-usb-bao1x-opcodesendkeycode-maps-raw-hid-usage-ids-as-ascii-characters)) | Zero-daemon device-driven keyboard Scroll Lock LED blinking. | `dabaoski-monitor watch --scroll-lock` already provides identical host Scroll Lock blinking on stock `xous.uf2`. |
| **Expanded App Code Partition (`1.89 MiB` `APP_RRAM_LEN`)** | `~/src/xous-core-rram` | Raises detached app partition ceiling from `872.75 KiB` to `1.89 MiB`. | Unnecessary under C2/C3 (`+368–507 KiB` already free on stock `xous.uf2`); reserved for future multi-MB applets. |

### 3.3 Production Hardening Checklist Before Daily-Driver Rollout

1. **Strip all bring-up / HIL controls:** Confirm your launch build omits `signal-serial-reboot`, `dev-auto-presence`, `hw-serial-ctl`, and `vendor-provisioning-dev-unlock`.
2. **Disable `bootwait` once in `boot1`:** Run `dabao_flash.py cmd "bootwait disable" 1.0` so cold USB plug-in (and LUKS2 early boot) lands directly in Xous `1d50:6197` (hold **PROG** while plugging in to re-enter `boot1` later).
3. **Set a ClientPIN & enroll a backup key:** Run `fido2-token -S "$DEV"` and always enroll a second hardware authenticator (and offline LUKS recovery key) before relying on Dabao for login or disk encryption (see [`docs/DAILY_DRIVER_FIDO2.md`](DAILY_DRIVER_FIDO2.md)).

---

## Part 4 — Ideation: Making Everything Visibly Apparent

### 4.1 Cross-Service Scalar IPC "Flight Recorder"
With our Option 3 `dabao-ctl-svc` (`_dabao ctl bus_`, only 26.5 KiB under C3!), peer services (`dabaoski-ctap-svc`, `dabaoski-crypto-svc`, `dabaoski-store-svc`, `dabaoski-hid-svc`, `dabaoski-presence-svc`) can emit non-blocking 4-word scalar Xous IPC milestones with **zero `rkyv` and zero `usb-bao1x` in callers** — turning `dabaoski-monitor watch` into a live transaction timeline over one USB-C cable:

```text
[CTAP]       MakeCredential (0x01) started
[UP PROMPT]  Touch or press the key to confirm (keepalive #1..#8)
PB12 raw=79  base=55 delta=+24 thr=5 [##########] TOUCHED
[CONFIRMED]  UP resolved in 840ms
[CRYPTO]     ES384 keygen + wrap in 42ms (HW ComboHash + Zkn AES)
[STORE]      RRAM write 158B (12/22 pages, 0 compactions)
[CTAP]       MakeCredential OK in 918ms
```

### 4.2 Runtime Captouch Tuning Commands (No Reflash Needed!)
Add compact `HostCmd` variants under `level-tuning` so you can tune `PB12` interactively in one session:
- `cap threshold <N>` — live-adjust `CaptouchFilter` delta threshold (`2`, `3`, `5`, `8`, `12`).
- `cap debounce <ticks>` — live-adjust debounce ticks (`1..10` × 20 ms).
- `cap recalibrate` — re-run `Captouch::calibrate()` on demand.
- `cap stats` — report min/max/avg noise floor and touch-peak histogram since boot.

### 4.3 Damp-Finger / Hard-GND-Short Guard in `bare-presence`
Because `bio-lib/src/captouch.rs:267` pauses at `mv x20, x0` waiting for a rising edge on `PB12`, damp skin pulling `PB12` below `V_IH` holds `raw_status()` stale until release. Either sampling `IoxHal::get_gpio_pin_value(PB, 12) == Low` on stale reads or adding a bounded BIO timeout makes bare `PB12`+`GND` touch work for both dry and damp fingers.

### 4.4 Richer Host-Side UX in `dabaoski-monitor`
- **Desktop daemon (`dabaoski-monitord` + udev rule):** Auto-connects on `1d50:6197` plug-in, fires desktop notifications (`notify-send` / D-Bus) or Waybar JSON status on `UpPrompt`/`Wink`, and plays a subtle PipeWire audio chime on `Confirmed`/`Declined`.
- **Live terminal oscilloscope (`dabaoski-monitor tune`):** In-place ANSI sparkline plotting rolling `PB12` baseline, live `raw`, threshold line, and touch-trigger markers.
- **Correlated HID + Serial trace tool:** Runs `ssh-keygen -Y sign` / `ctap_verify.py` while teeing `dabaoski-monitor --raw` into one timestamped trace for benchmarking.
- **Terminal bell virtual wink (`dabaoski-monitor watch --bell`):** Zero-permission instant feedback even without writable sysfs Scroll Lock LEDs.

---

## Part 5 — What Else We Might Get Up To Next

1. **HIL-verify the new Option 3 7/8-ELF decomposition on Dabao:** Boot `opt3` (7 ELFs, `432.5 KiB` C3) and `opt3-pqc` (8 ELFs + isolated ML-DSA, `504.5 KiB` C3) from [`design/service-decomposition/option3-report.gem4n.md`](../design/service-decomposition/option3-report.gem4n.md) to promote Candidate B/C from offline-verified to live-verified.
2. **Test the post-launch 256 KiB expanded keystore (`--keysize`) & USB CCID + PIV tracks:** Flash `xous.uf2` from `~/src/xous-core-keysize` (512 KiB `APP_KEY_EXT`, 6.15× FIDO2 capacity via `--keysize`) or `~/src/xous-core-ccid` (USB CCID smartcard + 512 KiB `APP_KEY_EXT`) to run ECC P-256/P-384 PIV alongside FIDO2.
3. **Daily-driver Linux FIDO2 rollout:** Follow [`docs/DAILY_DRIVER_FIDO2.md`](DAILY_DRIVER_FIDO2.md) for `ecdsa384-sk`/`ed25519-sk` OpenSSH, `pam-u2f` (`sudo` / login), and `systemd-cryptenroll` LUKS2 disk unlock (with `bootwait disable`).
4. **Hardware ergonomics / enclosure experiments:** Compare bare `PB12` vs. `PC12` vs. a copper-tape touch tab or a minimal 2-part carrier with a single LED on `PB5`.
5. **Upstream PR wave (from `/home/rektide/r/upstream.md`):** Submit clean upstream PRs to `betrusted-io/xous-core` (`UP-10` from `~/src/xous-core-hidfix`, `UP-1` from `~/src/xous-core-rram`, `UP-4` `keystore::SingleBlock`, `UP-3` `u2f_wait_incoming_timeout`) and `betrusted-io/rust` (`abort-std-sysroot`).
