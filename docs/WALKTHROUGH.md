---
type: guide
title: "Dabao Walkthrough & `baosk-monitor` Reference"
description: "Canonical user walkthrough and `baosk-monitor` reference for `le-baoski` on Baochip Dabao: flashing C3 images, tuning bare `PB12` captouch, validating OpenSSH `ecdsa384-sk` (ES384 / NIST P-384) end-to-end with `ssh-keygen -Y sign/verify`, CTAP2 reboot persistence, and observability ideation."
resource: "/docs/WALKTHROUGH.md"
status: active
date: 2026-12-15
sources:
  - resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9"
    title: "Promoted from docs/HANDS_ON_ASSESSMENT.md to docs/WALKTHROUGH.md with live-verified C3 workflow and end-to-end OpenSSH ecdsa384-sk validation"
  - resource: "/docs/HANDS_ON_ASSESSMENT.md"
    title: "Previous home of the hands-on assessment guide (now redirects here)"
  - resource: "/docs/OPENSSH_ES384_SK.md"
    title: "OpenSSH ecdsa384-sk (sk-ecdsa-sha2-nistp384@openssh.com) reference guide"
  - resource: "/docs/DAILY_DRIVER_FIDO2.md"
    title: "Canonical daily-driver OpenSSH, pam-u2f, and systemd-cryptenroll guide"
  - resource: "/docs/SIZE_OPTIMIZATION.md"
    title: "Canonical C0/C2/C3 size-optimization hub and live C3 Dabao verification"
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
  - resource: "/docs/UPSTREAM_ISSUES.md"
    title: "Upstream xous-core / xous-tools / xous-ipc issue tracker (UP-1..UP-10)"
---

# Dabao Walkthrough & `baosk-monitor` Reference

A **bare Baochip Dabao** has **no onboard LED, no display, no buzzer, and no user-readable onboard buttons** (`RESET` pulls `RUN` low; `PROG` drives the `EMS4000RSW` USB mux / `boot1` entry). To make a bare Dabao feel tangible, inspectable, and tunable as a FIDO2 authenticator, `le-baoski` pairs:

- **Input (zero external parts):** `bare-presence` BIO capacitive touch on **`PB12` / `BIO[12]`** (the SE corner pad sitting directly above `GND` — bridging `PB12` + `GND` with a finger gives both a strong RC rise-time delta and an ESD path to ground).
- **Output & Telemetry (over the same single USB-C cable):** `baosk-monitor`, talking to `baosk-presence-svc` (or `dabao-ctl-svc` in Option 3) over Dabao's stock USB CDC-ACM serial interface (`/dev/ttyACM*`) while FIDO2 / CTAP2 runs simultaneously on USB HID (`Usage Page 0xF1D0`, `/dev/hidraw*`).

Use this walkthrough to go **step by step from flashing a C3 image → tuning `PB12` touch → creating and validating a real OpenSSH `ecdsa384-sk` (ES384 / NIST P-384) key → confirming RRAM persistence across reboot**, watching every step live.

---

## Part 1 — Reference Explainer: `baosk-monitor` & Device Signalling

### 1.1 How the Pieces Fit Together

```mermaid
flowchart LR
  host_fido["Host FIDO2 Client (ssh-keygen -t ecdsa384-sk / fido2-token / browser)"] -->|USB HID 0xF1D0| usb_svc["usb-bao1x (Xous OS)"]
  host_mon["Host baosk-monitor CLI (/dev/ttyACM*)"] <-->|USB CDC-ACM Serial| usb_svc
  usb_svc <-->|u2f_wait_incoming / u2f_send| ctap_svc["baosk-ctap-svc (google/OpenSK ES256+ES384)"]
  usb_svc <-->|serial_send_nb / serial_wait_binary| pres_svc["baosk-presence-svc (PB12 captouch + WireCodec)"]
  ctap_svc <-->|Xous IPC: BeginCheck / SetWink / PresenceEvent| pres_svc
  ctap_svc <-->|Xous IPC: opaque crypto ops| crypto_svc["baosk-crypto-svc (Zkn AES + ComboHash SHA-2)"]
  ctap_svc <-->|Xous IPC: encrypted RRAM| store_svc["baosk-store-svc (44 KiB stock / 256 KiB --keysize)"]
```

- **Zero-interference separation:** FIDO2 CTAP2 traffic stays on USB HID (`0xF1D0`), while virtual-LED status, live captouch tuning, and runtime controls run on USB CDC-ACM (`/dev/ttyACM*`).
- **Non-blocking TX on device:** `serial_send_nb()` is fire-and-forget in `usb-bao1x` — if nothing on the host has `/dev/ttyACM*` open, packets drop silently and **never stall** CTAP2 or touch detection.
- **Zero-cost when disabled:** When none of the `signal-*` Cargo features are enabled, `baosk-presence-svc` links **0 symbols** from `baosk-signal`, `usb-bao1x`, `postcard`, and `cobs`.

### 1.2 Compile-Time Burn-In Ceiling vs. Runtime Dial

`crates/baosk-signal` separates **what gets compiled into RRAM** from **how noisy the device is right now**:

| Compile-Time Feature (`baosk-presence-svc`) | Burned-In `MAX_LEVEL` | What Gets Compiled In |
| --- | --- | --- |
| *(none — default)* | `Off` | **0 bytes** signalling overhead. |
| `signal-serial-status` | `Status` | Minimal virtual-LED events only: `BootReady`, `UpPrompt`, `UpConfirmed`, `UpDeclined`, `UpCancelled`, `Wink`, `Fault`. |
| `signal-serial-telemetry` | `Telemetry` | Adds `StatusSnapshot`, `Pong`, `Ack`, `Err`, uptime/check counters. |
| `signal-serial-tuning` | `Tuning` | Adds `CapCalibrated` and live `CapSample { pin, raw, baseline, delta, threshold, touched }` stream for `PB12` tuning. |

- **Default runtime level at boot:** Always starts at **`Status`** (clamped to `MAX_LEVEL`), even on a `signal-serial-tuning` build, so the board does **not** flood `/dev/ttyACM*` with idle captouch frames until you ask for them.
- **Runtime dialing (`signal-serial-rx`):** Dial verbosity up or down live (`off` → `status` → `telemetry` → `tuning`, clamped to `MAX_LEVEL`) via `baosk-monitor level <lvl>`.
- **Opt-in software reboot (`signal-serial-reboot`):** Lets HIL builds reboot back into `boot1` (`1d50:6196`) over USB (`baosk-monitor reboot`) without pressing physical buttons, while production builds leave reboot disabled.

> **Important `usb-bao1x` rule:** Do **not** enable `baosk-ctap-svc/hw-serial-ctl` and `baosk-presence-svc/signal-serial-rx` in the same image — `usb-bao1x` has only one CDC-ACM RX hook. Use `baosk-presence-svc/signal-serial-rx,baosk-presence-svc/signal-serial-reboot` for HIL.

### 1.3 Compile-Time Wire Codecs (Device & Host)

Both device and host share one `#![no_std]` `WireCodec` trait and `FrameAccumulator` in [`crates/baosk-signal`](../crates/baosk-signal/README.md). On the device you pick **one** codec at compile time (precedence: `postcard > kv > jsonl`):

| Codec | Device Feature | Delimiter | Bidirectional `Tuning+RX` Cost (`baosk-presence-svc`, C0) | Best For |
| --- | --- | --- | ---: | --- |
| **Postcard + COBS** | `signal-wire-postcard` | `0x00` | **+11.57 KiB** (smallest bidirectional!) | Tightest RRAM budget + cleanest binary framing; requires `baosk-monitor` to decode. |
| **Symmetric KV Text** | `signal-wire-kv` | `\n` | +14.63 KiB *(+4.45 KiB TX-only!)* | Human-readable `verb key=val` lines directly with `cat` / `tio`; smallest TX-only footprint. |
| **JSONL** | `signal-wire-jsonl` *(default)* | `\n` | +14.86 KiB *(+4.52 KiB TX-only)* | Piping straight into `jq`, scripts, or `cat /dev/ttyACM0`. |

On the host, `baosk-monitor` defaults to compiling **all three** (`--wire auto`), or you can compile a single-codec host binary with zero extra dependencies:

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

| Command | What It Does | Example Output |
| --- | --- | --- |
| `baosk-monitor watch [--scroll-lock]` *(default)* | Streams virtual-LED state banners and live `PB12` captouch bars continuously. Add `--scroll-lock` to mirror UP/Wink events onto host `/sys/class/leds/*::scrolllock/brightness`. | `[UP PROMPT]  touch PB12 to confirm (t=14210ms)` |
| `baosk-monitor ping` | Sends `Ping`, prints device uptime. | `[PONG]       uptime=1759ms` |
| `baosk-monitor status` | Queries full status snapshot (mode, runtime/max level, blink config, UP check/confirm counters, uptime). | `[STATUS]     mode=bare level=status/tuning blink=0x200/300ms checks=1 confirms=1 uptime=9412ms` |
| `baosk-monitor level [off\|status\|telemetry\|tuning]` | Queries or sets runtime verbosity (clamped to compiled `MAX_LEVEL`). | `[LEVEL]      level=tuning max=tuning (t=1765ms)` |
| `baosk-monitor cap` | Requests an immediate `PB12` captouch reading (works even while runtime level is `status`!). | `PB12 raw=53   base=51   delta=+2   thr=5  [##........] idle` |
| `baosk-monitor blink [--count N] [--on-ms X] [--off-ms Y]` | Queries or rewrites runtime blink pattern (`count=0` continuous, `count=N` finite cycles, independent `on_ms`/`off_ms` in `20..=5000` ms). | `[BLINK]      count=3 on_ms=120 off_ms=240 (t=1818ms)` |
| `baosk-monitor wink` | Triggers a visual wink / blink test burst on the device. | `[ACK]        wink (t=1821ms)` |
| `baosk-monitor reboot` | Reboots Dabao into `boot1` (`1d50:6196`) if built with `signal-serial-reboot`. | `[ACK]        reboot (t=...)` |

### 1.5 Every Channel Available Today to Watch Dabao

| Channel | Works on Stock `xous.uf2`? | Extra Hardware? | What You Can See |
| --- | :---: | :---: | --- |
| **`baosk-monitor` over USB CDC-ACM (`/dev/ttyACM*`)** | **Yes** | None | Virtual-LED states (`UpPrompt`, `Confirmed`, `Declined`, `Wink`), live `PB12` captouch `raw`/`base`/`delta` meter, status/check counters, runtime `level`/`blink`/`wink`/`reboot`. |
| **FIDO HID (`0xF1D0`) + `CTAPHID_KEEPALIVE`** | **Yes** | None | Active CTAP2 client sees `KEEPALIVE(PROCESSING)` / `KEEPALIVE(UPNEEDED)` every ~100 ms; `signal-hid-keepalive` logs CID/keepalive transitions; `vendor-telemetry` (`0x40`) exposes KV/credential counts. |
| **Host `--scroll-lock` (`baosk-monitor watch --scroll-lock`)** | **Yes** *(needs writable sysfs LED)* | None | Blinks your desk keyboard's Scroll Lock LED from serial events using your runtime `count`/`on_ms`/`off_ms` config. |
| **Device HID `signal-scroll-lock`** | **No (`UP-10`)** | None | Native zero-daemon Scroll Lock LED blinking — blocked on stock `xous.uf2` by [`UP-10`](UPSTREAM_ISSUES.md); fixed in `~/src/xous-core-hidfix` (`bf747e88`). |
| **Hardware UART2 (`PB13` RX / `PB14` TX @ 1 Mbaud)** | **Yes** | 3.3 V USB-UART adapter | Full Xous kernel + service `log::info!`/`warn!` stream. |
| **External LED (`bio-presence` WS2812 or `gpio-presence` LED on `PB5`)** | **Yes** | Breadboard + LED | Physical RGB / single-color blink feedback alongside external `PB1` touch/button. |

---

## Part 2 — Step-by-Step Live Walkthrough

Open **two terminal windows** in `/home/rektide/src/baosk`:
- **Terminal A (Observer):** dedicated to `baosk-monitor watch` so you see every device transition happen in real time.
- **Terminal B (Driver):** runs build/flash commands, one-shot `baosk-monitor` queries, and OpenSSH / FIDO2 operations.

### Step 0 — Preflight Check (Terminal B)

Verify Dabao's USB state (`1d50:6196` = `boot1`, `1d50:6197` = Xous) AND confirm your local OpenSSH advertises ES384 (`sk-ecdsa-sha2-nistp384@openssh.com`):

```bash
lsusb | grep -i 1d50
ls -la /dev/serial/by-id/usb-Baochip* /dev/ttyACM* /dev/hidraw* 2>/dev/null || true

ssh -V
ssh -Q key | grep -i nistp384
ssh -Q sig | grep -i nistp384
```

Expected OpenSSH output on an ES384-capable host:
```text
sk-ecdsa-sha2-nistp384@openssh.com
sk-ecdsa-sha2-nistp384-cert-v01@openssh.com
sk-ecdsa-sha2-nistp384@openssh.com
webauthn-sk-ecdsa-sha2-nistp384@openssh.com
```
*(Note: builds from `openssh-portable` `master` before 10.7 is tagged still report `OpenSSH_10.6p2` in `ssh -V` — always trust `ssh -Q key | grep nistp384`! If your host lacks it, see [`docs/OPENSSH_ES384_SK.md`](OPENSSH_ES384_SK.md) for the side-by-side build recipe.)*

Build the host monitor binary once:
```bash
cargo build --release -p baosk-monitor
```

### Step 1 — Build (C3 Ultra-Small), Package & Flash (Terminal B)

Build all 4 isolated Xous services using our live-verified **C3** profile (`365 KiB` dual-signed, `+507 KiB` free, 2.3 s flash — switch `--profile c2` if you want full UART2 panic strings during debugging):

```bash
./scripts/build_services.sh --profile c3 --offline \
  --features baosk-ctap-svc/bao1x,baosk-ctap-svc/board-dabao,baosk-ctap-svc/signal-hid-keepalive,baosk-crypto-svc/bao1x,baosk-crypto-svc/board-dabao,baosk-store-svc/board-dabao,baosk-presence-svc/board-dabao,baosk-presence-svc/signal-serial-tuning,baosk-presence-svc/signal-wire-postcard,baosk-presence-svc/signal-serial-rx,baosk-presence-svc/signal-serial-reboot
```

Package, dual-sign, and offline-verify `IniF` alignment (automatically strips lazy `emcc` shims and sorts ELFs by `align_off`):

```bash
./scripts/package_apps.sh --out-name apps-hil
```

If Dabao is currently in Xous (`1d50:6197`), reboot it to `boot1` first (`./target/release/baosk-monitor --wire postcard reboot`, or hold **PROG** + tap **RESET**). Then flash (~2.3 s for C3!) and boot:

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
fido2-token -L
```

What "healthy" looks like:
- `ping` → `[PONG] uptime=...ms` on the very first try (no decode errors, no buffered flood).
- `status` → `mode=bare level=status/tuning blink=0x200/300ms checks=0 confirms=0`.
- `cap` → `PB12 raw=53 base=51 delta=+2 thr=5 [##........] idle` (`base > 0` confirms BIO captouch calibrated cleanly).
- `ctap_verify.py ping` → `CTAPHID_INIT OK` + 3× `CTAPHID_PING OK` (~3.8–4.0 ms each).
- `fido2-token -I /dev/hidrawX` (using the path from `fido2-token -L`) shows `versions: FIDO_2_0, FIDO_2_1` and **`algorithms: es256 (-7), es384 (-35)`**!

### Step 3 — Live `PB12` Capacitive Touch Tuning

1. In **Terminal A**, start the live watcher:
   ```bash
   ./target/release/baosk-monitor --wire postcard watch
   ```
   *(Add `--raw` to see raw hex COBS frames or JSONL lines alongside the bars.)*

2. In **Terminal B**, dial verbosity up to `tuning`:
   ```bash
   ./target/release/baosk-monitor --wire postcard level tuning
   ```
   Terminal A immediately starts streaming `PB12` readings every 250 ms.

3. **Run physical touch experiments on Dabao's SE corner (`PB12` + `GND`):**
   - **Baseline noise:** Leave untouched for 10 seconds and note max idle `delta` (typically `0..+2`).
   - **Bare `PB12` touch vs. `PB12` + `GND` bridge:** Place your fingertip naturally across the SE corner bridging `PB12` and the `GND` pad right below it — watch `delta` cross `thr=5` and light up `[##########] TOUCHED`.
   - **Damp / firm press check:** Press firmly with slightly damp skin and note whether readings climb continuously or pause until release (if skin pulls `PB12` below `V_IH`, `bio-lib/captouch` pauses at `mv x20, x0` until release).
   - **Threshold call:** Default threshold is `5` counts (`DEFAULT_CAPTOUCH_THRESHOLD`). If light touches only reach `3–4`, rebuild with `baosk-presence-svc/captouch-sensitive` (`threshold = 2`).

4. Dial back to `status` (or keep `tuning` active if you want to watch live `PB12` bars during Step 5!):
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

*(Optional — host-side Scroll Lock LED on stock `xous.uf2`)*: Temporarily `sudo chgrp $USER /sys/class/leds/input*::scrolllock/brightness && sudo chmod g+w /sys/class/leds/input*::scrolllock/brightness`, then run `./target/release/baosk-monitor --wire postcard watch --scroll-lock` in Terminal A and send `wink` from Terminal B to watch your physical keyboard Scroll Lock LED blink `3× (120 ms ON / 240 ms OFF)` and restore its original state.

### Step 5 — Validate OpenSSH `ecdsa384-sk` (ES384 / NIST P-384) End-to-End!

Keep **Terminal A** on `baosk-monitor --wire postcard watch` (at `level tuning` so you see `[UP PROMPT]` **plus** the live `PB12` bar crossing `thr=5` as you touch the corner!).

#### 5A. Generate a Real Resident `ecdsa384-sk` Key on Dabao (Terminal B)

```bash
mkdir -p .test-agent/hil/ssh-es384
ssh-keygen -t ecdsa384-sk -O resident -O application=ssh:dabao-walkthrough \
  -C "dabao-es384-test" -f .test-agent/hil/ssh-es384/id_ecdsa384_sk
```

**Watch Terminal A + Terminal B side-by-side:**
1. OpenSSH asks `Confirm user presence for key ECDSA384-SK` (driven by `CTAPHID_KEEPALIVE(UPNEEDED)`).
2. **Terminal A immediately prints `[UP PROMPT]`**.
3. Touch Dabao's **SE corner (`PB12` + `GND`)** for ≥ 60 ms → Terminal A prints **`[CONFIRMED]`**!
4. `baosk-crypto-svc` generates the NIST P-384 key using hardware SCE ComboHash SHA-384 + `Zkn` AES wrapping, `baosk-store-svc` persists the encrypted resident key in RRAM, and `ssh-keygen` writes the keypair.

Inspect the generated public key — it MUST begin with **`sk-ecdsa-sha2-nistp384@openssh.com`**:
```bash
cat .test-agent/hil/ssh-es384/id_ecdsa384_sk.pub
```

#### 5B. Cryptographically Sign & Verify Locally with `ssh-keygen -Y` (Zero Remote Server Needed!)

Prove Dabao produces a genuine hardware P-384 / SHA-384 signature that OpenSSH verifies cleanly:

```bash
# 1. Create a test payload and an allowed_signers file referencing our new key
printf 'le-baoski ES384 hardware signature test\n' > .test-agent/hil/ssh-es384/msg.txt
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

Expected output:
```text
Good "file" signature for dabao@local with SK-ECDSA-SHA2-NISTP384 key SHA256:...
```

#### 5C. Bonus: Low-Level CTAP2 Script & WebAuthn Check
- **Python CTAP2 ES256 + ES384 timing harness:**
  ```bash
  python3 scripts/ctap_verify.py ctap2-make .test-agent/hil/ctap2-state.json
  ```
- **Browser WebAuthn:** Open `https://webauthn.io`, click Register, watch the browser prompt *"Touch your security key"* simultaneously with Terminal A's `[UP PROMPT]`, and tap `PB12`!

### Step 6 — Test `CTAPHID_CANCEL`, Reboot Persistence, & Resident Key Roaming

1. **Test `CTAPHID_CANCEL`:** Start another `ssh-keygen -Y sign` (or `ctap2-assert`), wait until Terminal A prints `[UP PROMPT]`, then press **`Ctrl-C`** in Terminal B *without* touching `PB12`. Confirm Terminal A clears the prompt cleanly and `baosk-presence-svc` disarms `PB12`.
2. **Reboot Dabao cleanly over USB and prove the resident `ecdsa384-sk` key survived in RRAM:**
   ```bash
   ./target/release/baosk-monitor --wire postcard reboot
   sleep 2.5
   PORT=$(readlink -f /dev/serial/by-id/usb-Baochip_* | head -n 1)
   DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd boot 0.5
   sleep 2.5

   # Verify signing STILL works post-reboot (touch PB12 when prompted!)
   ssh-keygen -Y sign -f .test-agent/hil/ssh-es384/id_ecdsa384_sk -n file \
     .test-agent/hil/ssh-es384/msg.txt
   ssh-keygen -Y verify -f .test-agent/hil/ssh-es384/allowed_signers \
     -I dabao@local -n file -s .test-agent/hil/ssh-es384/msg.txt.sig \
     < .test-agent/hil/ssh-es384/msg.txt

   # Optional: test resident-key roaming (downloads key handle straight off Dabao!)
   mkdir -p .test-agent/hil/ssh-roam
   (cd .test-agent/hil/ssh-roam && ssh-keygen -K)
   ls -la .test-agent/hil/ssh-roam
   ```
   *(If you also ran `ctap2-make`, verify post-reboot `sign_count` monotonicity with `python3 scripts/ctap_verify.py ctap2-assert .test-agent/hil/ctap2-state.json`.)*

### Step 7 — Check Counters & Clean Wrap-Up

```bash
./target/release/baosk-monitor --wire postcard status
```

Verify `checks` and `confirms` incremented accurately. For daily-driver Linux SSH, `pam-u2f`, and `systemd-cryptenroll` setup (including disabling `bootwait` for cold-boot LUKS unlock and stripping `signal-serial-reboot`), continue to [`docs/DAILY_DRIVER_FIDO2.md`](DAILY_DRIVER_FIDO2.md) and [`docs/OPENSSH_ES384_SK.md`](OPENSSH_ES384_SK.md).

---

## Part 3 — Ideation: Making Everything Visibly Apparent

### 3.1 Cross-Service Scalar IPC "Flight Recorder"
With our Option 3 `dabao-ctl-svc` (`_dabao ctl bus_`, only 26.5 KiB under C3!), peer services (`baosk-ctap-svc`, `baosk-crypto-svc`, `baosk-store-svc`, `baosk-hid-svc`, `baosk-presence-svc`) can emit non-blocking 4-word scalar Xous IPC milestones with **zero `rkyv` and zero `usb-bao1x` in callers** — turning `baosk-monitor watch` into a live transaction timeline over one USB-C cable:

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
Add compact `HostCmd` variants under `level-tuning` so you can tune `PB12` interactively in one session:
- `cap threshold <N>` — live-adjust `CaptouchFilter` delta threshold (`2`, `3`, `5`, `8`, `12`).
- `cap debounce <ticks>` — live-adjust debounce ticks (`1..10` × 20 ms).
- `cap recalibrate` — re-run `Captouch::calibrate()` on demand.
- `cap stats` — report min/max/avg noise floor and touch-peak histogram since boot.

### 3.3 Damp-Finger / Hard-GND-Short Guard in `bare-presence`
Because `bio-lib/src/captouch.rs:267` pauses at `mv x20, x0` waiting for a rising edge on `PB12`, damp skin pulling `PB12` below `V_IH` holds `raw_status()` stale until release. Either sampling `IoxHal::get_gpio_pin_value(PB, 12) == Low` on stale reads or adding a bounded BIO timeout makes bare `PB12`+`GND` touch work for both dry and damp fingers.

### 3.4 Richer Host-Side UX in `baosk-monitor`
- **Desktop daemon (`baosk-monitord` + udev rule):** Auto-connects on `1d50:6197` plug-in, fires desktop notifications (`notify-send` / D-Bus) or Waybar JSON status on `UpPrompt`/`Wink`, and plays a subtle PipeWire audio chime on `Confirmed`/`Declined`.
- **Live terminal oscilloscope (`baosk-monitor tune`):** In-place ANSI sparkline plotting rolling `PB12` baseline, live `raw`, threshold line, and touch-trigger markers.
- **Correlated HID + Serial trace tool:** Runs `ssh-keygen -Y sign` / `ctap_verify.py` while teeing `baosk-monitor --raw` into one timestamped trace for benchmarking.
- **Terminal bell virtual wink (`baosk-monitor watch --bell`):** Zero-permission instant feedback even without writable sysfs Scroll Lock LEDs.

---

## Part 4 — What Else We Might Get Up To Next

1. **HIL-verify the new Option 3 7/8-ELF decomposition on Dabao:** Boot `opt3` (7 ELFs, `432.5 KiB` C3) and `opt3-pqc` (8 ELFs + isolated ML-DSA, `504.5 KiB` C3) from [`design/service-decomposition/option3-report.gem4n.md`](../design/service-decomposition/option3-report.gem4n.md).
2. **Test the 256 KiB expanded keystore (`--keysize`) & USB CCID + PIV:** Flash `xous.uf2` from `~/src/xous-core-keysize` (512 KiB `APP_KEY_EXT`, 6.15× FIDO2 capacity via `--keysize`) or `~/src/xous-core-ccid` (USB CCID smartcard + 512 KiB `APP_KEY_EXT`) to run ECC P-256/P-384 PIV alongside FIDO2.
3. **Daily-driver Linux FIDO2 rollout:** Follow [`docs/DAILY_DRIVER_FIDO2.md`](DAILY_DRIVER_FIDO2.md) for `ecdsa384-sk`/`ed25519-sk` OpenSSH, `pam-u2f` (`sudo` / login), and `systemd-cryptenroll` LUKS2 disk unlock (with `bootwait disable`).
4. **Hardware ergonomics / enclosure experiments:** Compare bare `PB12` vs. `PC12` vs. a copper-tape touch tab or a minimal 2-part carrier with a single LED on `PB5`.
5. **Upstream PR wave (from `/home/rektide/r/upstream.md`):** Submit clean upstream PRs to `betrusted-io/xous-core` (`UP-10` from `~/src/xous-core-hidfix`, `UP-1` from `~/src/xous-core-rram`, `UP-4` `keystore::SingleBlock`, `UP-3` `u2f_wait_incoming_timeout`) and `betrusted-io/rust` (`abort-std-sysroot`).
