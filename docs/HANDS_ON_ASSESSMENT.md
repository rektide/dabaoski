---
type: guide
title: "Hands-On Dabao Assessment Guide & `baosk-monitor` Reference"
description: "Reference explainer for `baosk-monitor` and `le-baoski` USB signalling, followed by a step-by-step live hardware assessment walkthrough (flash -> PB12 captouch tuning -> FIDO2 MakeCredential -> GetAssertion -> reboot persistence), observability ideation, and next-horizon ideas."
resource: "/docs/HANDS_ON_ASSESSMENT.md"
status: active
date: 2026-12-15
sources:
  - resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9"
    title: "Bare Dabao PB12 default, USB signalling stack (HID keepalive, serial telemetry/codecs, Scroll Lock, UP-10), Xous packaging capstone, live Dabao X6PKYD HIL verification, and hands-on assessment guide"
  - resource: "/crates/baosk-monitor/README.md"
    title: "baosk-monitor host CLI reference"
  - resource: "/crates/baosk-signal/README.md"
    title: "baosk-signal wire codecs and telemetry level contract"
  - resource: "/services/baosk-presence-svc/README.md"
    title: "baosk-presence-svc hardware modes, pins, and signalling features"
  - resource: "/docs/FEATURES.md"
    title: "le-baoski feature catalog and size recipes"
  - resource: "/docs/BUILD_AND_FLASH.md"
    title: "Build, packaging, emcc guard, and Dabao flashing runbook"
  - resource: "/docs/XOUS_PACKAGING_ANALYSIS.md"
    title: "Empirical Xous packaging & size-tradeoff capstone"
  - resource: "/docs/UPSTREAM_ISSUES.md"
    title: "Upstream xous-core / xous-tools / xous-ipc issue tracker (UP-1..UP-10)"
---

# Hands-On Dabao Assessment Guide & `baosk-monitor` Reference

A **bare Baochip Dabao** has **no onboard LED, no display, no buzzer, and no user-readable onboard buttons** (`RESET` pulls `RUN` low; `PROG` drives the `EMS4000RSW` USB mux / `boot1` entry). To make a bare Dabao feel tangible, inspectable, and tunable as a FIDO2 authenticator, `le-baoski` pairs:

- **Input (zero external parts):** `bare-presence` BIO capacitive touch on **`PB12` / `BIO[12]`** (the SE corner pad sitting directly above `GND` — bridging `PB12` + `GND` with a finger gives both a strong RC rise-time delta and an ESD path to ground).
- **Output & Telemetry (over the same single USB-C cable):** `baosk-monitor`, talking to `baosk-presence-svc` over Dabao's stock USB CDC-ACM serial interface (`/dev/ttyACM*`) while FIDO2 / CTAP2 runs simultaneously on USB HID (`Usage Page 0xF1D0`, `/dev/hidraw*`).

Use this document as a **self-contained reference and playbook** for driving, watching, tuning, and assessing Dabao live in a fresh session.

---

## Part 1 — Reference Explainer: `baosk-monitor` & Device Signalling

### 1.1 How the Pieces Fit Together

```mermaid
flowchart LR
  host_fido["Host FIDO2 Client (ctap_verify / fido2-token / ssh / browser)"] -->|USB HID 0xF1D0| usb_svc["usb-bao1x (Xous OS)"]
  host_mon["Host baosk-monitor CLI (/dev/ttyACM*)"] <-->|USB CDC-ACM Serial| usb_svc
  usb_svc <-->|u2f_wait_incoming / u2f_send| ctap_svc["baosk-ctap-svc (OpenSK CTAP2.1)"]
  usb_svc <-->|serial_send_nb / serial_wait_binary| pres_svc["baosk-presence-svc (PB12 captouch + WireCodec)"]
  ctap_svc <-->|Xous IPC: BeginCheck / SetWink / PresenceEvent| pres_svc
  ctap_svc <-->|Xous IPC: opaque crypto ops| crypto_svc["baosk-crypto-svc (Zkn AES + ComboHash SHA-2)"]
  ctap_svc <-->|Xous IPC: encrypted 44 KiB RRAM| store_svc["baosk-store-svc (RRAM slots 128..1536)"]
```

- **Zero-interference separation:** FIDO2 CTAP2 traffic stays on USB HID (`0xF1D0`), while virtual-LED status, live captouch tuning, and runtime controls run on USB CDC-ACM (`/dev/ttyACM*`).
- **Non-blocking TX on device:** `baosk-presence-svc` emits events via `usb.serial_send_nb()`, which is fire-and-forget in `usb-bao1x` — if nothing on the host has `/dev/ttyACM*` open, packets drop silently and **never stall** CTAP2 or touch detection.
- **Zero-cost when disabled:** When none of the `signal-*` Cargo features are enabled, `baosk-presence-svc` links **0 symbols** from `baosk-signal`, `usb-bao1x`, `postcard`, and `cobs` (`119,448 B` baseline).

### 1.2 Compile-Time Burn-In Ceiling vs. Runtime Dial

`crates/baosk-signal` separates **what gets compiled into RRAM** from **how noisy the device is right now**:

| Compile-Time Feature (`baosk-presence-svc`) | Burned-In `MAX_LEVEL` | What Gets Compiled In |
| --- | --- | --- |
| *(none — default)* | `Off` | **0 bytes** signalling overhead. |
| `signal-serial-status` | `Status` | Minimal virtual-LED events only: `BootReady`, `UpPrompt`, `UpConfirmed`, `UpDeclined`, `UpCancelled`, `Wink`, `Fault`. |
| `signal-serial-telemetry` | `Telemetry` | Adds `StatusSnapshot`, `Pong`, `Ack`, `Err`, uptime/check counters. |
| `signal-serial-tuning` | `Tuning` | Adds `CapCalibrated` and live `CapSample { pin, raw, baseline, delta, threshold, touched }` stream for `PB12` tuning. |

- **Default runtime level at boot:** Always starts at **`Status`** (clamped to `MAX_LEVEL`), even on a `signal-serial-tuning` build, so the board does **not** flood `/dev/ttyACM*` with idle captouch frames until you ask for them!
- **Runtime dialing (requires `signal-serial-rx`):** Dial verbosity up or down live (`off` → `status` → `telemetry` → `tuning`, clamped to `MAX_LEVEL`) via `baosk-monitor level <lvl>`.
- **Opt-in software reboot (`signal-serial-reboot`):** Separate gate so HIL builds can reboot back into `boot1` (`1d50:6196`) over USB (`baosk-monitor reboot`) without pressing physical buttons, while production builds leave reboot disabled.

> **Important `usb-bao1x` rule:** Do **not** enable `baosk-ctap-svc/hw-serial-ctl` and `baosk-presence-svc/signal-serial-rx` in the same image — `usb-bao1x` has only one CDC-ACM RX hook. Use `baosk-presence-svc/signal-serial-rx,baosk-presence-svc/signal-serial-reboot` for HIL.

### 1.3 Compile-Time Wire Codecs (Device & Host)

Both `baosk-presence-svc` and `baosk-monitor` share one `#![no_std]` `WireCodec` trait and `FrameAccumulator` in [`crates/baosk-signal`](../crates/baosk-signal/README.md). On the device you pick **one** codec at compile time (precedence: `postcard > kv > jsonl`):

| Codec | Device Feature | Delimiter | Bidirectional `Tuning+RX` Cost (`baosk-presence-svc`) | Best For |
| --- | --- | --- | ---: | --- |
| **Postcard + COBS** | `signal-wire-postcard` | `0x00` | **+11.57 KiB** (smallest bidirectional!) | Tightest RRAM budget + cleanest binary framing; requires `baosk-monitor` to decode. |
| **Symmetric KV Text** | `signal-wire-kv` | `\n` | +14.63 KiB *(+4.45 KiB TX-only!)* | Human-readable `verb key=val` lines directly with `cat` / `tio`; smallest TX-only footprint. |
| **JSONL** | `signal-wire-jsonl` *(default)* | `\n` | +14.86 KiB *(+4.52 KiB TX-only)* | Piping straight into `jq`, scripts, or `cat /dev/ttyACM0`. |

On the host, `baosk-monitor` defaults to compiling **all three** (`--wire auto` auto-detects JSONL, KV, or Postcard+COBS on the fly), or you can compile a single-codec host binary with zero extra dependencies:

```bash
# Multi-wire host binary (default — auto-detects all 3 codecs)
cargo build --release -p baosk-monitor

# Single-codec host binaries (JSONL/KV builds compile 0 postcard/cobs/serde crates)
cargo build --release -p baosk-monitor --no-default-features --features wire-postcard
cargo build --release -p baosk-monitor --no-default-features --features wire-jsonl
cargo build --release -p baosk-monitor --no-default-features --features wire-kv
```

### 1.4 `baosk-monitor` CLI Reference

Global options (valid before or after subcommands):
- `-p, --port <PATH>` — serial port (auto-discovers `/dev/serial/by-id/usb-Baochip*` or `/dev/ttyACM0` if omitted).
- `-w, --wire <auto|jsonl|kv|postcard>` — wire codec (defaults to `auto`, or to the sole codec in single-codec builds).
- `--raw` — also print raw wire frames (raw text lines or hex bytes for Postcard+COBS).
- `--timeout-ms <MS>` — reply timeout for one-shot commands (default `2000`).

Subcommands:

| Command | What It Does | Example Output |
| --- | --- | --- |
| `baosk-monitor watch [--scroll-lock]` *(default)* | Streams virtual-LED state banners and live `PB12` captouch bars continuously. Add `--scroll-lock` to mirror UP/Wink events onto host `/sys/class/leds/*::scrolllock/brightness`. | `[UP PROMPT]  touch PB12 to confirm (t=14210ms)` |
| `baosk-monitor ping` | Sends `Ping`, prints device uptime. | `[PONG]       uptime=1605ms` |
| `baosk-monitor status` | Queries full status snapshot (mode, runtime/max level, blink config, UP check/confirm counters, uptime). | `[STATUS]     mode=bare level=status/tuning blink=0x200/300ms checks=1 confirms=1 uptime=9412ms` |
| `baosk-monitor level [off\|status\|telemetry\|tuning]` | Queries or sets runtime verbosity (clamped to compiled `MAX_LEVEL`). | `[LEVEL]      level=tuning max=tuning (t=1613ms)` |
| `baosk-monitor cap` | Requests an immediate `PB12` captouch reading (works even while runtime level is `status`!). | `PB12 raw=57   base=55   delta=+2   thr=5  [##........] idle` |
| `baosk-monitor blink [--count N] [--on-ms X] [--off-ms Y]` | Queries or rewrites runtime blink pattern (`count=0` continuous, `count=N` finite cycles, independent `on_ms`/`off_ms` in `20..=5000` ms). | `[BLINK]      count=3 on_ms=120 off_ms=240 (t=1680ms)` |
| `baosk-monitor wink` | Triggers a visual wink / blink test burst on the device. | `[ACK]        wink (t=1685ms)` |
| `baosk-monitor reboot` | Reboots Dabao into `boot1` (`1d50:6196`) if built with `signal-serial-reboot`. | *(device re-enumerates in `boot1`)* |

### 1.5 Every Channel Available Today to Watch Dabao

| Channel | Works on Stock `xous.uf2`? | Extra Hardware? | What You Can See |
| --- | :---: | :---: | --- |
| **`baosk-monitor` over USB CDC-ACM (`/dev/ttyACM*`)** | **Yes** | None | Virtual-LED states (`UpPrompt`, `Confirmed`, `Declined`, `Wink`), live `PB12` captouch `raw`/`base`/`delta` meter, status/check counters, runtime `level`/`blink`/`wink`/`reboot`. |
| **FIDO HID (`0xF1D0`) + `CTAPHID_KEEPALIVE`** | **Yes** | None | Active CTAP2 client sees `KEEPALIVE(PROCESSING)` / `KEEPALIVE(UPNEEDED)` every ~100 ms; `signal-hid-keepalive` logs CID/keepalive transitions; `vendor-telemetry` (`0x40`) exposes KV/credential counts. |
| **Host `--scroll-lock` (`baosk-monitor watch --scroll-lock`)** | **Yes** *(needs writable sysfs LED)* | None | Blinks your desk keyboard's Scroll Lock LED from serial events using your runtime `count`/`on_ms`/`off_ms` config. |
| **Device HID `signal-scroll-lock`** | **No (`UP-10`)** | None | Native zero-daemon Scroll Lock LED blinking — **blocked on stock `xous.uf2` by [`UP-10`](UPSTREAM_ISSUES.md)** (stock `usb-bao1x` mis-maps `ScrollLock` to ASCII `'G'` and types `'g'`). Ready once `xous.uf2` has the 3-line patch. |
| **Hardware UART2 (`PB13` RX / `PB14` TX @ 1 Mbaud)** | **Yes** | 3.3 V USB-UART adapter | Full Xous kernel + service `log::info!`/`warn!` stream (boot order, `baosk-crypto-svc` SHA-2 KAT, `baosk-store-svc` RRAM format/compaction, `baosk-hid-keepalive` CID logs). |
| **External LED (`bio-presence` WS2812 or `gpio-presence` LED on `PB5`)** | **Yes** | Breadboard + LED | Physical RGB / single-color blink feedback alongside external `PB1` touch/button. |

---

## Part 2 — Step-by-Step Hands-On Assessment Playbook

Open **two terminal windows** in `/home/rektide/src/baosk`:
- **Terminal A (Observer):** dedicated to `baosk-monitor watch` so you see every device transition happen in real time.
- **Terminal B (Driver):** runs build/flash commands, one-shot `baosk-monitor` queries, and FIDO2 client operations.

### Step 0 — Preflight Check (Terminal B)

Verify Dabao is visible on USB and check whether it is in **`boot1` (`1d50:6196`)** or **Xous (`1d50:6197`)**:

```bash
lsusb | grep -i 1d50
ls -la /dev/serial/by-id/usb-Baochip* /dev/ttyACM* /dev/hidraw* 2>/dev/null || true
```

- `1d50:6196` = `boot1` (ready to flash).
- `1d50:6197` = Xous running (already booted; if built with `signal-serial-reboot`, you can return to `boot1` anytime via `./target/release/baosk-monitor reboot`).
- Build the host monitor binary once:
  ```bash
  cargo build --release -p baosk-monitor
  ```

### Step 1 — Build, Package & Flash (Terminal B)

Build all 4 isolated Xous services with **`bare-presence` (`PB12`)**, **Postcard+COBS** (or swap `signal-wire-postcard` → `signal-wire-jsonl` if you want raw JSON lines), **`signal-serial-tuning`**, **`signal-serial-rx`**, **`signal-serial-reboot`**, and **`signal-hid-keepalive`**:

```bash
CARGO_PROFILE_RELEASE_PANIC=abort cargo +1.100.1 build \
  --manifest-path services/Cargo.toml --release \
  --target riscv32imac-unknown-xous-elf --no-default-features \
  --features baosk-ctap-svc/bao1x,baosk-ctap-svc/board-dabao,baosk-ctap-svc/signal-hid-keepalive,baosk-crypto-svc/bao1x,baosk-crypto-svc/board-dabao,baosk-store-svc/board-dabao,baosk-presence-svc/board-dabao,baosk-presence-svc/signal-serial-tuning,baosk-presence-svc/signal-wire-postcard,baosk-presence-svc/signal-serial-rx,baosk-presence-svc/signal-serial-reboot
```

Package and dual-sign with `scripts/package_apps.sh` (automatically guards against the `libc 0.2.174` / `emcc` shim hang and runs `dabao_flash.py verify` offline):

```bash
./scripts/package_apps.sh --out-name apps-hil
```

If Dabao is currently in Xous (`1d50:6197`), reboot it to `boot1` first (`./target/release/baosk-monitor --wire postcard reboot`, or hold **PROG** + tap **RESET**). Then flash (~4–6 s) and boot:

```bash
PORT=$(readlink -f /dev/serial/by-id/usb-Baochip_* | head -n 1)
DABAO_PORT="$PORT" python3 scripts/dabao_flash.py flash .test-agent/hil/apps-hil.uf2
DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd boot 0.5
```

Wait ~2 seconds and confirm `1d50:6197` (`OpenMoko, Inc. Dabao`) appears in `lsusb`.

### Step 2 — First Contact & Sanity Check (Terminal B)

```bash
MON=./target/release/baosk-monitor
"$MON" --wire postcard ping
"$MON" --wire postcard status
"$MON" --wire postcard cap
python3 scripts/ctap_verify.py ping
```

What "healthy" looks like:
- `ping` → `[PONG] uptime=...ms` on the very first try (no decode errors, no buffered flood).
- `status` → `mode=bare level=status/tuning blink=0x200/300ms checks=0 confirms=0`.
- `cap` → `PB12 raw=55 base=55 delta=+0 thr=5 [..........] idle` (baseline around ~50–60 on a bare Dabao; `base > 0` proves BIO captouch calibrated cleanly).
- `ctap_verify.py ping` → `CTAPHID_INIT OK` + 3× `CTAPHID_PING OK` (~4 ms each) — proves `baosk-ctap-svc`, `baosk-crypto-svc`, `baosk-store-svc`, and `baosk-presence-svc` all started and wired up their `max_conns = Some(1)` Xous IPC links.

### Step 3 — Live `PB12` Capacitive Touch Tuning

1. In **Terminal A**, start the live watcher:
   ```bash
   ./target/release/baosk-monitor --wire postcard watch
   ```
   *(Add `--raw` if you want to inspect the exact hex COBS frames or raw JSONL lines alongside the rendered bars!)*

2. In **Terminal B**, dial verbosity up to `tuning`:
   ```bash
   ./target/release/baosk-monitor --wire postcard level tuning
   ```
   Terminal A immediately starts printing live `PB12` readings every 250 ms.

3. **Run physical touch experiments on Dabao's SE corner (`PB12` + `GND`):**
   - **Baseline noise:** Leave the board untouched for 10 seconds and note max idle `delta` (typically `0..+2`).
   - **Bare `PB12` touch (isolated):** Lightly touch only the `PB12` castellated pad — note `delta`.
   - **`PB12` + `GND` bridge (intended gesture):** Place your fingertip naturally across the SE corner touching both `PB12` and the `GND` pad right below it — note how much `delta` jumps and whether `[##########] TOUCHED` lights up reliably!
   - **Damp / firm press check:** Press firmly with slightly damp skin and watch whether readings keep climbing or pause until release (remember `bio-lib/captouch` waits on rising edge `mv x20, x0` — if your finger shorts `PB12` hard below `V_IH`, you'll see the reading pause while held and spike on release!).
   - **Threshold call:** Default threshold is `5` counts (`DEFAULT_CAPTOUCH_THRESHOLD`). If idle noise stays `<= 2` and light touches only reach `3–4`, rebuild with `baosk-presence-svc/captouch-sensitive` (`threshold = 2`).

4. Dial back down to `status` (or leave in `tuning` if you want to watch live `PB12` bars during the FIDO2 test!):
   ```bash
   ./target/release/baosk-monitor --wire postcard level status
   ```

### Step 4 — Virtual-LED, Blink Config & Wink Test

With **Terminal A** still running `watch`, test runtime blink reconfiguration and wink from **Terminal B**:

```bash
./target/release/baosk-monitor --wire postcard blink --count 3 --on-ms 120 --off-ms 240
./target/release/baosk-monitor --wire postcard wink
./target/release/baosk-monitor --wire postcard status
```

*(Optional — host-side Scroll Lock LED on stock `xous.uf2`)*: Your desk keyboard LEDs live at `/sys/class/leds/input*::scrolllock/brightness` (root-owned by default). For a quick one-session test without permanent udev changes, you can temporarily `sudo chgrp $USER /sys/class/leds/input*::scrolllock/brightness && sudo chmod g+w /sys/class/leds/input*::scrolllock/brightness`, then run:

```bash
./target/release/baosk-monitor --wire postcard watch --scroll-lock
```

Trigger `wink` from Terminal B and watch your physical keyboard's Scroll Lock LED blink `3× (120 ms ON / 240 ms OFF)` and restore its original state!

### Step 5 — Make a Real FIDO2 Key (and Watch Every Stage Happen)

Keep **Terminal A** on `baosk-monitor --wire postcard watch` (try it at `level tuning` so you see `[UP PROMPT]` **plus** the live `PB12` delta bar crossing `thr=5` at 100 ms intervals while you touch the corner!).

In **Terminal B**, run a real CTAP2 `MakeCredential` (ES256 + ES384) that waits for your physical touch on `PB12`:

```bash
python3 scripts/ctap_verify.py ctap2-make .test-agent/hil/ctap2-state.json
```

**Watch Terminal A + Terminal B side-by-side:**
1. Terminal B sends CTAP2 `MakeCredential` over USB HID (`0xF1D0`).
2. `baosk-ctap-svc` calls `baosk-presence-svc` (`BeginCheck`) → **Terminal A immediately prints `[UP PROMPT]`** (and starts sending `CTAPHID_KEEPALIVE(UPNEEDED)` to the host every ~100 ms).
3. Touch the **SE corner (`PB12` + `GND`)** for ≥ 60 ms (3 consecutive 20 ms debounce ticks) → Terminal A shows `delta >= 5` → **`[CONFIRMED]`**!
4. `baosk-crypto-svc` generates the key pair (hardware ComboHash SHA-2 + `Zkn` AES opaque key wrap), `baosk-store-svc` writes the encrypted credential into Dabao's 44 KiB RRAM, and Terminal B prints verified `MakeCredential` timings for ES256 and ES384!

**Want to test with real daily-driver tools too?**
- **Inspect device info (`fido2-token`):** `fido2-token -L` then `fido2-token -I /dev/hidrawX` (shows AAGUID, `FIDO_2_1`, algorithms `-7`/`-35`, resident-key slots).
- **OpenSSH resident/non-resident key:** `ssh-keygen -t ecdsa-sk -f .test-agent/hil/test_dabao_sk` (or `-t ed25519-sk` if you add `baosk-ctap-svc/ed25519,baosk-crypto-svc/ed25519` to the build!).
- **Browser WebAuthn:** Open `https://webauthn.io` in Chrome/Firefox, click Register, watch the browser prompt *"Touch your security key"* (driven by `CTAPHID_KEEPALIVE(UPNEEDED)`) simultaneously with Terminal A's `[UP PROMPT]`, and tap `PB12`!

### Step 6 — Use the Key, Test Cancel, & Verify RRAM Persistence Across Reboot

1. **Test `CTAPHID_CANCEL`:** Start `ctap2-assert` (or `ssh-keygen`), wait until Terminal A prints `[UP PROMPT]`, then hit **`Ctrl-C`** in Terminal B *without* touching `PB12`. Confirm Terminal A exits the prompt cleanly (`[UP CANCELLED]` / idle) and `baosk-presence-svc` disarms `PB12`.
2. **Test RRAM persistence across full reboot:**
   ```bash
   ./target/release/baosk-monitor --wire postcard reboot
   sleep 2.5
   PORT=$(readlink -f /dev/serial/by-id/usb-Baochip_* | head -n 1)
   DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd boot 0.5
   sleep 2.5
   python3 scripts/ctap_verify.py ctap2-assert .test-agent/hil/ctap2-state.json
   ```
   Touch `PB12` when prompted — Terminal B verifies the post-reboot ECDSA signature and asserts the RRAM `sign_count` monotonically advanced!

### Step 7 — Check Counters & Clean Wrap-Up

```bash
./target/release/baosk-monitor --wire postcard status
```

Verify `checks` and `confirms` incremented accurately. When ready for a hardened daily-driver flash, drop `signal-serial-reboot` (and optionally `signal-serial-rx` / `signal-serial-tuning`, keeping just `signal-serial-status` at `+4.45 KiB` KV or `+4.52 KiB` JSONL, or zero serial features at `0 B`!).

---

## Part 3 — Ideation: Making Everything Visibly Apparent

Right now `baosk-monitor` gives us clear visibility into **presence + `PB12` captouch**, while `baosk-ctap-svc`, `baosk-crypto-svc`, and `baosk-store-svc` remain mostly opaque unless you wire a 3.3 V UART adapter to `PB13`/`PB14`. Here are high-leverage ways to make the *entire* board transparent:

### 3.1 Cross-Service Scalar IPC "Flight Recorder" (Zero Extra ELFs, Zero `rkyv` in Callers!)
Per [`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md), spinning up a 5th `std` service costs ~88–104 KiB, **but** `baosk-presence-svc` already owns the CDC-ACM serial encoder. Adding 1–2 non-blocking **scalar Xous IPC opcodes** to `baosk-presence-svc` (e.g., `EmitTelemetry(tag, arg1, arg2)`) lets the other 3 services report live milestones with **zero `rkyv` and zero `usb-bao1x` duplication**:
- **`baosk-ctap-svc`:** `CtapCmdStart(cmd_byte)`, `CtapCmdDone(status_code, elapsed_ms)`, `KeepaliveSent(UPNEEDED | PROCESSING, count)`, `CtapCancel`. *(Strictly non-PII — opcodes & timings only, never RP IDs or user handles!)*
- **`baosk-crypto-svc`:** `CryptoOp(ES256|ES384|Ed25519|ML-DSA, elapsed_ms)`, `Sha2KatOk`, `TrngHealthWarn`.
- **`baosk-store-svc`:** `RramStats(used_pages, free_words, compactions, cred_count)`, `RramWrite(bytes)`.

Suddenly `baosk-monitor watch` turns into a **live end-to-end transaction timeline** over one USB-C cable:
```text
[CTAP]       MakeCredential (0x01) started
[UP PROMPT]  touch PB12 to confirm (keepalive #1..#8)
PB12 raw=79  base=55 delta=+24 thr=5 [##########] TOUCHED
[CONFIRMED]  UP resolved in 840ms
[CRYPTO]     ES384 keygen + wrap in 42ms (HW ComboHash + Zkn AES)
[STORE]      RRAM write 158B (12/22 pages, 0 compactions)
[CTAP]       MakeCredential OK in 918ms
```

### 3.2 Runtime Captouch Tuning Commands (No Reflash Needed!)
Add 3 tiny `HostCmd` variants under `level-tuning` so you can dial in `PB12` (or compare `PB12` vs `PC12` vs `PB1`) interactively in one session:
- `cap threshold <N>` — live-adjust `CaptouchFilter`'s delta threshold (test `2`, `3`, `5`, `8`, `12` in seconds!).
- `cap debounce <ticks>` — live-adjust debounce window (`1..10` × 20 ms).
- `cap recalibrate` — re-run `Captouch::calibrate()` on demand (great when moving the board from desk to hand or changing enclosures).
- `cap stats` — report min/max/avg noise floor and touch-peak histogram since boot.

### 3.3 Damp-Finger / Hard-GND-Short Guard in `bare-presence`
Remember what we found in `bio-lib/src/captouch.rs:267`: the BIO assembly pauses at `mv x20, x0` waiting for a rising edge on `PB12`. If damp skin or a metal clip pulls `PB12` below `V_IH` continuously, `raw_status()` stays stale until release. We can make bare `PB12`+`GND` touch 100% bulletproof by either:
- Checking `raw_status()` staleness + sampling `IoxHal::get_gpio_pin_value(PB, 12) == Low` (if `PB12` is pinned low for 60 ms during `BeginCheck`, treat it as a confirmed touch too!), or
- Shipping a small custom BIO captouch loop with a bounded timeout register so hard shorts saturate immediately instead of stalling `x20`.

### 3.4 Richer Host-Side UX in `baosk-monitor`
- **Desktop daemon (`baosk-monitord` + udev rule):** Automatically connects when `1d50:6197` plugs in, pops a desktop notification (`notify-send` / `org.freedesktop.Notifications`) or Waybar JSON status icon on `UpPrompt` / `Wink`, plays a subtle PipeWire audio chime on `Confirmed` / `Declined`, and updates host Scroll Lock cleanly.
- **Live terminal oscilloscope / sparkline (`baosk-monitor tune`):** In-place single-line or compact ANSI graph showing rolling `PB12` baseline, live `raw`, threshold line, and touch-trigger markers — super fast visual feedback when testing finger placement or 3D-printed cases.
- **Correlated HID + Serial trace tool:** A small host command that runs `ctap2-make` / `ctap2-assert` while teeing `baosk-monitor --raw` into a single timestamped trace file for benchmarking and bug reports.
- **Audio/haptic "virtual wink":** Even without a writable Scroll Lock sysfs LED, `baosk-monitor watch --bell` (emitting `\x07` or desktop notify) gives zero-permission instant feedback in any terminal!

---

## Part 4 — What Else We Might Get Up To Next

Once you've played with the board live and tuned `PB12`, here are the most rewarding next tracks (ordered by bang-for-buck):

1. **Reclaim `~120–140 KiB` across all 4 services (abort-built `libstd` experiment):**
   - Our capstone ([`docs/XOUS_PACKAGING_ANALYSIS.md`](XOUS_PACKAGING_ANALYSIS.md)) proved every `std` service carries `~31–48 KiB` of `gimli`/unwinding/eh_frame bloat from `betrusted-io/rust`'s prebuilt `libstd` even under `panic = "abort"`.
   - Prototyping `-Z build-std=std,panic_abort` (or an abort-built Xous `1.100.1` sysroot) would shrink **all 4 ELFs simultaneously** with **zero** loss of Xous MMU privilege separation — opening massive headroom for `ed25519` + `ml-dsa` + `large-blobs-4k` + `ctap22` + full telemetry inside stock 872 KiB `APP_RRAM_LEN`!
2. **Custom `xous-core` Dabao OS image (`baosk-kg6`):**
   - Apply our documented upstream fixes (`UP-10` 3-line `SendKeyCode` fix for native zero-daemon Scroll Lock LED blinking!, `UP-1`, `UP-3`, `UP-4`, optional early USB log mirror `UP-9`, and/or a dedicated vendor HID `0xFF00` endpoint so we don't even need `/dev/ttyACM*` or ModemManager ignore rules!) and unlock the full **2.375 MiB** RRAM partition.
3. **Daily-driver FIDO2 profile bake-off:**
   - Flash Recipe B (`ed25519-sk` + `large-blobs-2k` + `rk-budget-64` + `ctap22-hmac-secret-mc`) and test real Linux workflows: OpenSSH `ed25519-sk`, `pam-u2f` (`sudo` / screen unlock), `systemd-cryptenroll` (LUKS), and WebAuthn PRF passkeys.
4. **Hardware ergonomics / enclosure experiments:**
   - A/B test bare `PB12` vs `PC12` vs a tiny strip of copper tape on `PB12` (or a minimal 2-part carrier with a single 0603/WS2812 LED on `PB5` + tactile dome or copper pad on `PB1`).
5. **Upstream PR wave (from `/home/rektide/r/upstream.md`):**
   - File clean, minimal upstream PRs to `betrusted-io/xous-core` (`UP-10` `SendKeyCode`, `UP-1` multi-ELF `IniF`, `UP-4` `keystore::SingleBlock`, `UP-3` `u2f_wait_incoming_timeout`) and `betrusted-io/rust` (`abort-std-sysroot`).
