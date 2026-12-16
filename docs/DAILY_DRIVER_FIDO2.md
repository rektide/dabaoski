---
type: guide
title: "Daily-Driver Linux FIDO2 Guide for `Dabaoski` on Dabao"
description: "Canonical one-stop Linux daily-driver guide for Baochip Dabao running `Dabaoski`: recommended Recipe B+ firmware profile, udev & PIN setup, OpenSSH (`ecdsa384-sk` / `ed25519-sk` / `ecdsa-sk`), `pam-u2f` (`sudo`, login, screen unlock), `systemd-cryptenroll` (LUKS2 + `hmac-secret` + `bootwait`), lockout prevention, and troubleshooting."
resource: "/docs/DAILY_DRIVER_FIDO2.md"
status: active
date: 2026-12-15
sources:
  - resource: "opencode://ses_d82e1c7bcffeKrGhIMlV8BmaGg"
    title: "Dabaoski naming migration and local link updates"
  - resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9"
    title: "Parent session commissioning the canonical daily-driver Linux FIDO2 guide for le-baoski"
  - resource: "agy://1341302c-d653-4438-a9f6-1f900b2db562"
    title: "Authoring session researching ~/r/ notes, xous-core bootwait, and baosk capabilities to produce docs/DAILY_DRIVER_FIDO2.md"
  - resource: "agy://5b898006-1225-4b81-b534-f6610cd33f50"
    title: "Reconciliation session updating OpenSSH -sk guidance for December 2026 OpenSSH `ecdsa384-sk` support and linking docs/OPENSSH_ES384_SK.md"
  - resource: "agy://dbe6d3d7-37dd-4d40-a89f-0bd4e228f857"
    title: "OpenSK upgrade session updating upstream google/OpenSK@7d889497 (merged PR #850 ES384) reference"
  - resource: "agy://37d6e438-ce5b-47cf-9fd8-e100676bab7b"
    title: "Keysize integration session documenting optional `--keysize` / `keysize-256k` 256 KiB RRAM expansion"
  - resource: "/docs/OPENSSH_ES384_SK.md"
    title: "Dedicated OpenSSH ES384 (`ecdsa384-sk` / `sk-ecdsa-sha2-nistp384@openssh.com`) guide for Dabaoski on Dabao"
  - resource: "/docs/FEATURES.md"
    title: "Dabaoski mix-and-match Cargo feature catalog, RRAM sizes, and Recipe B baseline"
  - resource: "/docs/BUILD_AND_FLASH.md"
    title: "Toolchain setup, 4-service packaging, flashing, udev rules, and fido2-token verification"
  - resource: "/docs/WALKTHROUGH.md"
    title: "Promoted Dabao walkthrough, PB12 capacitive touch tuning, OpenSSH ecdsa384-sk validation, and dabaoski-monitor reference"
  - resource: "/crates/dabaoski-env/README.md"
    title: "DabaoskiCustomization policy flags and 44 KiB RRAM largeBlobs / resident-key budget"
  - resource: "/crates/dabaoski-env/tests/ctap21_extensions.rs"
    title: "End-to-end CTAP 2.1 ClientPIN v2 and hmac-secret PRF verification across RRAM reboot"
  - resource: "/crates/dabaoski-monitor/README.md"
    title: "dabaoski-monitor host CLI options, wire codecs, and host Scroll Lock mirroring"
  - resource: "/services/dabaoski-ctap-svc/Cargo.toml"
    title: "Exact dabaoski-ctap-svc Cargo feature flags"
  - resource: "/services/dabaoski-crypto-svc/Cargo.toml"
    title: "Exact dabaoski-crypto-svc Cargo feature flags"
  - resource: "/services/dabaoski-presence-svc/Cargo.toml"
    title: "Exact dabaoski-presence-svc Cargo feature flags"
  - resource: "/scripts/dabao_flash.py"
    title: "Serial UF2 flasher and boot1 REPL command helper"
  - resource: "/scripts/package_apps.sh"
    title: "Multi-ELF packaging, PQ dual-signing, emcc guard, and IniF verifier"
  - resource: "file:///home/rektide/r/le-baoski/campaign/ctap22-and-sk-keys.mdx"
    title: "Historical OpenSSH -sk vs COSE architecture and CTAP 2.2 notes (written 2026-12-11, predating December 2026 OpenSSH `ecdsa384-sk` support)"
  - resource: "file:///home/rektide/r/le-baoski/campaign/upstream-signed-recipes-and-hil.mdx"
    title: "Recipe B daily-driver profile breakdown and stock 872.75 KiB RRAM headroom"
  - resource: "file:///home/rektide/r/bao/01-boot-delivery.md"
    title: "Baochip-1x boot0/boot1 boot chain and bootwait bootloader behavior"
  - resource: "file:///home/rektide/archive/betrusted-io/xous-core/bao1x-boot/boot1/src/repl.rs"
    title: "Authoritative boot1 REPL syntax for `bootwait [check | toggle | enable | disable]`"
---

# Daily-Driver Linux FIDO2 Guide for `Dabaoski` on Dabao

This is the **canonical, self-contained daily-driver Linux guide** for using a **Baochip Dabao** running **`Dabaoski`** across three core host security workflows:

1. **OpenSSH** — hardware-backed `ed25519-sk`, `ecdsa-sk`, and `ecdsa384-sk` keys (resident & non-resident, `verify-required`, multi-host import; see also [`docs/OPENSSH_ES384_SK.md`](OPENSSH_ES384_SK.md)).
2. **`pam-u2f`** — physical-touch `sudo`, TTY / display manager login, and screen unlock with strict lockout prevention.
3. **`systemd-cryptenroll`** — LUKS2 full-disk encryption unlock via CTAP2 **`hmac-secret`**, `/etc/crypttab`, initramfs hooks, Dabao **`bootwait`** setup, and mandatory offline recovery keys.

```mermaid
flowchart LR
  subgraph Host["Linux Host"]
    ssh_client["OpenSSH (ecdsa384-sk / ed25519-sk / ecdsa-sk)"]
    pam_u2f["pam-u2f (sudo / login / locker)"]
    crypt_enroll["systemd-cryptenroll (LUKS2 hmac-secret)"]
    mon_cli["dabaoski-monitor watch (optional virtual LED)"]
  end

  subgraph Dabao["Baochip Dabao (USB 1d50:6197)"]
    usb_hid["USB FIDO HID 0xF1D0 (/dev/hidraw*)"]
    usb_cdc["USB CDC-ACM (/dev/ttyACM*)"]
    ctap_svc["dabaoski-ctap-svc (OpenSK CTAP2.1)"]
    crypto_svc["dabaoski-crypto-svc (Zkn AES + ComboHash SHA-2 + Ed25519)"]
    store_svc["dabaoski-store-svc (Encrypted 44 KiB RRAM)"]
    pres_svc["dabaoski-presence-svc (PB12 captouch or GPIO button)"]
  end

  ssh_client --> usb_hid
  pam_u2f --> usb_hid
  crypt_enroll --> usb_hid
  mon_cli -.->|TX-only virtual LED| usb_cdc
  usb_hid <--> ctap_svc
  usb_cdc <-- "signal-serial-status" --- pres_svc
  ctap_svc <--> crypto_svc
  ctap_svc <--> store_svc
  ctap_svc <--> pres_svc
```

> **Three Non-Negotiable Safety Rules Before You Start**
>
> 1. **Developer firmware wipes factory secrets:** Flashing developer-signed `loader.uf2`, `xous.uf2`, or `apps.uf2` transitions Dabao into developer mode and permanently erases factory-provisioned secrets. Never flash a board holding unbacked-up production credentials.
> 2. **Always enroll a backup authenticator (and offline LUKS recovery key):** Treat a single hardware key as a single point of failure. Enroll a second Dabao or commercial FIDO2 key in `authorized_keys`, `u2f_keys` / `/etc/u2f_mappings`, and LUKS2, **and** generate a `--recovery-key` before touching disk encryption.
> 3. **Keep a rescue root shell open during PAM edits:** Whenever editing `/etc/pam.d/*`, keep an active `sudo -i` root shell open in a separate terminal until every authentication path (key present *and* key absent) is verified.

---

## 0. Recommended `Dabaoski` Daily-Driver Build & Flash Profile (Recipe B+)

For daily-driver Linux use, build **Recipe B+** — an evolution of [Recipe B](FEATURES.md#recipe-b--daily-driver-openssh-ed25519-sk-2-kib-largeblobs-64-rks-gpio-buttonled) tuned for bare Dabao (`PB12` capacitive touch) or an external GPIO button, with OpenSSH `ed25519-sk`, expanded resident keys, `largeBlobs`, and optional TX-only virtual-LED status prompts.

### Feature Selection & Production Hardening Checklist

| Concern | Recommended Setting | Why |
| --- | --- | --- |
| **Algorithms** | Default `es256` + `es384`, **plus** `dabaoski-ctap-svc/ed25519,dabaoski-crypto-svc/ed25519` | Enables OpenSSH `ed25519-sk` (COSE `-8`) alongside default `ecdsa-sk` (`-7`) and `ES384` (`-35`, used by WebAuthn and OpenSSH `ecdsa384-sk` on OpenSSH `-current` / 10.7+). `ed25519_compact` stays completely isolated inside `dabaoski-crypto-svc` (`+57.1 KiB` crypto / `+1.45 KiB` ctap). |
| **CTAP2 Extensions** | Built-in `hmac-secret`, `credProtect`, `minPinLength`, `credBlob`, **plus** `dabaoski-ctap-svc/rk-budget-64,dabaoski-ctap-svc/large-blobs-2k` | `hmac-secret` (required by `systemd-cryptenroll`) is always on; `rk-budget-64` raises advertised resident-key capacity to 64; `large-blobs-2k` enables 2 KiB on-device `largeBlobs` (`5.2%` of 44 KiB RRAM). |
| **Optional CTAP 2.2** | `dabaoski-ctap-svc/ctap22-hmac-secret-mc` *(optional)* | Compiles in clean-seam single-touch CTAP 2.2 PRF support (`dabaoski-ctap22`). |
| **Physical Presence** | Default `bare-presence` (`PB12`/`GND` SE corner) **or** `dabaoski-presence-svc/gpio-presence` | Bare Dabao needs zero external parts; add `dabaoski-presence-svc/captouch-sensitive` (`threshold 5 -> 2`) if you prefer lighter touches. Swap to `gpio-presence` (`PB1` button + `PB5` LED) for a tactile switch (`−23 KiB` MiniELF). |
| **Virtual-LED Status** | `dabaoski-presence-svc/signal-serial-status,dabaoski-presence-svc/signal-wire-kv` *(optional, TX-only, `+4.45 KiB`)* | Emits non-blocking `[UP PROMPT]` / `[CONFIRMED]` lines over `/dev/ttyACM*` for `dabaoski-monitor watch` (or `watch --scroll-lock`) without opening an inbound command parser. Omit entirely for `0 B` serial overhead. |
| **Hardening (MUST OMIT)** | **NO** `dev-auto-presence`, **NO** `signal-serial-reboot`, **NO** `hw-serial-ctl`, **NO** `vendor-provisioning-dev-unlock` | Guarantees physical human touch is mandatory and prevents unprivileged host processes with `/dev/ttyACM*` access from rebooting Dabao into `boot1`. Optionally add `dabaoski-ctap-svc/min-pin-6` or `dabaoski-ctap-svc/strict-pin-v2`. |

### Build, Package & Flash Commands

Assumes the `1.100.1` Xous sysroot and matching `loader.uf2` + `xous.uf2` (`xous-core@ce9a96e16`) are already installed (see [`docs/BUILD_AND_FLASH.md`](BUILD_AND_FLASH.md)):

```bash
# 1. Build Recipe B+ (bare Dabao PB12 + Ed25519 + 64 RKs + 2 KiB largeBlobs + TX-only status)
#    Optional swaps/additions:
#      - Tactile switch + LED: append ,dabaoski-presence-svc/gpio-presence
#      - Lighter PB12 touch:   append ,dabaoski-presence-svc/captouch-sensitive
#      - CTAP 2.2 PRF seam:    append ,dabaoski-ctap-svc/ctap22-hmac-secret-mc
#      - Stricter PIN policy:  append ,dabaoski-ctap-svc/min-pin-6,dabaoski-ctap-svc/strict-pin-v2
CARGO_PROFILE_RELEASE_PANIC=abort cargo +1.100.1 build \
  --manifest-path services/Cargo.toml --release \
  --target riscv32imac-unknown-xous-elf --no-default-features \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-ctap-svc/ed25519,dabaoski-ctap-svc/rk-budget-64,dabaoski-ctap-svc/large-blobs-2k,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-crypto-svc/ed25519,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao,dabaoski-presence-svc/signal-serial-status,dabaoski-presence-svc/signal-wire-kv

# 2. Package + PQ dual-sign + verify multi-ELF IniF alignment (.test-agent/hil/apps-daily.uf2)
./scripts/package_apps.sh --out-name apps-daily

# 3. Enter boot1 (1d50:6196): hold PROG while plugging USB-C (or hold PROG + tap RESET)
PORT=$(readlink -f /dev/serial/by-id/usb-Baochip_* | head -n 1)
DABAO_PORT="$PORT" python3 scripts/dabao_flash.py flash .test-agent/hil/apps-daily.uf2
```

### Enable Cold-Boot Auto-Start (`bootwait disable`)

Out of the box, Dabao's loader sets **`bootwait = Enable`**, which pauses cold power-on inside **`boot1` (`1d50:6196`)** instead of automatically launching Xous (`1d50:6197`). For a daily-driver security key — and **especially for LUKS2 early-boot unlock** — disable `bootwait` once while still in `boot1`:

```bash
PORT=$(readlink -f /dev/serial/by-id/usb-Baochip_* | head -n 1)
DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd "bootwait check" 1.0
DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd "bootwait disable" 1.0
DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd "bootwait check" 1.0
# Expected: bootwait is Disable

# Boot Xous now (and test an unplug + replug to verify cold boot lands directly on 1d50:6197)
DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd boot 0.5
```

> **How to re-enter `boot1` later:** With `bootwait` disabled, simply hold the **PROG** button while plugging in USB (or hold **PROG** + tap **RESET**) whenever you want to flash a firmware update. Because `BootWaitCoding` is stored in a finite RRAM one-way counter (`offset = 80`), set it deliberately rather than toggling it in loops.

### RRAM Code & Credential Capacity Reminder

- **Code partition (`APP_RRAM_LEN = 872.75 KiB`):** The 4-service `panic = "abort"` baseline (`688.75 KiB` raw / `692.52 KiB` with SLH-DSA signature) leaves `+180.2 KiB` free. Adding `ed25519` (`~58.6 KiB`) + `signal-serial-status` (`+4.45 KiB` KV / `+4.52 KiB` JSONL) still leaves **> 110 KiB** of stock RRAM headroom without modifying `xous-core`.
- **Encrypted credential store (`44 KiB` RRAM default, slots `128..1536`):** `wasefire-store` exposes `10,411` usable words (`41,644 B`). Even with `large-blobs-2k` enabled (3 encrypted 995 B shards = `2,148 B`, `5.2%` of store), **~204 encrypted ES384 resident keys** physically fit in RRAM (leaving generous compaction slack under `rk-budget-64`). Non-resident credentials (default OpenSSH `-sk`, `pam-u2f`, and `systemd-cryptenroll`) store **0 bytes** per credential in RRAM — they wrap their credential state inside the host-stored key handle!
- **Optional 256 KiB expansion (`--keysize` / `keysize-256k`, OFF by default):** Need maximum resident-key headroom (`rk-budget-256` / `rk-budget-300`) plus `large-blobs-4k` with >75% compaction slack? Build with `./scripts/build_services.sh --profile c3 --keysize` and flash the matching `xous.uf2` from `~/src/xous-core-keysize` (bookmark `keysize`, `9479ef27`) to expand the encrypted store to **`256 KiB` (`slots 1536..9728`, `64,003` usable words = 6.15× stock)** while keeping `APP_RRAM_LEN` unchanged and failing closed (`AccessDenied`) if accidentally booted on stock `xous.uf2` (see [`docs/FEATURES.md`](FEATURES.md#7-opt-in-256-kib-rram-storage-expansion-keysize-256k----keysize)).

---

## 1. Host Prerequisites (Linux)

### 1.1 Install Required Packages

```bash
# Debian / Ubuntu
sudo apt update
sudo apt install -y libfido2-1 fido2-tools openssh-client libpam-u2f pamu2fcfg usbutils

# Arch Linux
sudo pacman -S --needed libfido2 openssh pam-u2f usbutils

# Fedora
sudo dnf install -y libfido2 fido2-tools openssh-clients pam-u2f pamu2fcfg usbutils
```

Check that your installed tools are recent enough:
- **OpenSSH >= 8.2** for `ed25519-sk` / `ecdsa-sk` (8.3+ recommended for `verify-required` and `ssh-keygen -K` / `ssh-add -K`), or **OpenSSH `-current` / 10.7+** (December 2026+) + **`libfido2 >= 1.12.0`** for **`ecdsa384-sk`** (see [`docs/OPENSSH_ES384_SK.md`](OPENSSH_ES384_SK.md)): `ssh -V`
- **systemd >= 248** built with `libfido2` support (250+ recommended): `systemd-cryptenroll --version` and `systemd-cryptenroll --fido2-device=list`

### 1.2 udev Rules for Dabao (`1d50:6197` + ModemManager Ignore)

Create `/etc/udev/rules.d/70-baochip-dabao.rules` so your desktop user can access Dabao's FIDO HID device without `sudo`, and so **ModemManager** never probes Dabao's CDC-ACM serial port with `AT` commands:

```bash
sudo tee /etc/udev/rules.d/70-baochip-dabao.rules > /dev/null <<'EOF'
# Baochip Dabao — Xous composite USB (FIDO HID 0xF1D0 + Keyboard HID + CDC-ACM serial)
KERNEL=="hidraw*", SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1d50", ATTRS{idProduct}=="6197", TAG+="uaccess", MODE="0660"
SUBSYSTEM=="tty", ATTRS{idVendor}=="1d50", ATTRS{idProduct}=="6197", TAG+="uaccess", MODE="0660", ENV{ID_MM_DEVICE_IGNORE}="1"

# Baochip Dabao — boot1 bootloader CDC-ACM (prevent ModemManager probing during flashing)
SUBSYSTEM=="tty", ATTRS{idVendor}=="1d50", ATTRS{idProduct}=="6196", TAG+="uaccess", MODE="0660", ENV{ID_MM_DEVICE_IGNORE}="1"
EOF

sudo udevadm control --reload-rules
sudo udevadm trigger
```

Unplug and replug Dabao after reloading udev rules.

### 1.3 Verify Device Enumeration & Capabilities

```bash
# 1. Confirm Dabao booted into Xous (1d50:6197), not boot1 (1d50:6196)
lsusb -d 1d50:6197

# 2. List FIDO2 / CTAP2 authenticators visible to libfido2
fido2-token -L
# Example output:
# /dev/hidraw4: vendor=0x1d50, product=0x6197 (Baochip Dabao)

# 3. Inspect authenticatorGetInfo (replace /dev/hidrawX with the path from -L)
DEV="$(fido2-token -L | awk -F: '/vendor=0x1d50, product=0x6197/{print $1; exit}')"
fido2-token -I "$DEV"
```

Confirm these highlights in `fido2-token -I "$DEV"`:
- `proto: 0x02`, `caps: 0x0d (wink, cbor, nomsg)`
- `version strings: FIDO_2_0, FIDO_2_1`
- `extension strings: hmac-secret, credProtect, minPinLength, credBlob` *(plus `largeBlobKey` if built with `large-blobs-2k`)*
- `aaguid: f9ecb29aecd3412ea212a7b62eb18a83` (`DEFAULT_DABAO_AAGUID`)
- `algorithms: es256 (public-key), es384 (public-key), eddsa (public-key)` *(`eddsa` appears when built with `ed25519`)*
- `options: rk, up, clientPin, ...`

### 1.4 Set a FIDO2 PIN & Inspect Resident Keys

A CTAP2 ClientPIN is **required** for resident SSH keys (`-O resident`), `verify-required`, `pam-u2f` `pinverification=1`, and `systemd-cryptenroll --fido2-with-client-pin=yes`:

```bash
DEV="$(fido2-token -L | awk -F: '/vendor=0x1d50, product=0x6197/{print $1; exit}')"

# Set initial FIDO2 PIN (4..63 UTF-8 bytes; 6+ characters recommended)
fido2-token -S "$DEV"

# Later, change an existing PIN:
# fido2-token -C "$DEV"

# Check remaining PIN retries and resident-key slots
fido2-token -I "$DEV" | grep -E 'pin retries|rk|remaining'

# List relying parties with stored resident keys (prompts for PIN)
fido2-token -L -r "$DEV"

# List resident credentials for a specific RP (e.g. OpenSSH default "ssh:")
fido2-token -L -k ssh: "$DEV"

# Delete a specific resident credential by its base64 credential ID (prompts for PIN)
# fido2-token -D -i <base64_cred_id> "$DEV"
```

> **PIN Lockout Warning:** Per CTAP2, 8 consecutive wrong PIN attempts permanently lock the authenticator until a full CTAP2 factory reset (`fido2-token -R "$DEV"`, which requires a touch within 10 seconds of cold power-on and **destroys all credentials and wrapped key handles**).

### 1.5 Optional Virtual-LED Companion (`dabaoski-monitor`)

Because a bare Dabao has no onboard LED, you can watch real-time `[UP PROMPT]` / `[CONFIRMED]` banners whenever OpenSSH, `pam-u2f`, or your browser waits for a touch (requires `dabaoski-presence-svc/signal-serial-status`):

```bash
# Build once from this repo
cargo build --release -p dabaoski-monitor

# Stream virtual-LED prompts in a side terminal (auto-discovers /dev/serial/by-id/*Baochip*)
./target/release/dabaoski-monitor watch

# Optional: mirror prompts onto your desktop keyboard's Scroll Lock LED
./target/release/dabaoski-monitor watch --scroll-lock
```

When prompted on bare Dabao, bridge the **SE corner `PB12` pad and adjacent `GND` pad** lightly with one fingertip for **≥ 60 ms** (3× 20 ms debounce ticks). See [`docs/WALKTHROUGH.md`](WALKTHROUGH.md#step-3--live-pb12-capacitive-touch-tuning) for live threshold tuning if touches feel insensitive.

---

## 2. OpenSSH (`ecdsa384-sk`, `ed25519-sk` & `ecdsa-sk`)

### 2.1 Algorithm Choice: `ecdsa384-sk` vs. `ed25519-sk` vs. `ecdsa-sk`

OpenSSH's `PROTOCOL.u2f` now spans **three** hardware security-key algorithms — with an important version boundary between released OpenSSH <= `10.6p2` and December 2026 upstream (`-current` / `10.7+`):

| OpenSSH Key Type | Wire / COSE Algorithm | Min OpenSSH (Client & Server) | `Dabaoski` Firmware Requirement | Notes |
| --- | --- | --- | --- | --- |
| **`ecdsa384-sk`** (`sk-ecdsa-sha2-nistp384@openssh.com`) | NIST P-384 + SHA-384 (COSE `-35`) | **OpenSSH `-current` / 10.7+** *(Dec 2026)* + `libfido2 >= 1.12.0` | Enabled in **every** `Dabaoski` build (Recipe A/B/B+/C) | **Hardware-accelerated ES384:** tested upstream against Damien Miller's OpenSK ES384 implementation (now merged in `google/OpenSK` PR `#850`, pinned in `Dabaoski`)! Zero extra RRAM cost. See [`docs/OPENSSH_ES384_SK.md`](OPENSSH_ES384_SK.md). |
| **`ed25519-sk`** (`sk-ssh-ed25519@openssh.com`) | Ed25519 (COSE `-8`) | **OpenSSH >= 8.2** *(2020)* | Recipe B+ (`dabaoski-ctap-svc/ed25519,dabaoski-crypto-svc/ed25519`) | **Broad daily-driver compatibility today:** compact keys, deterministic signatures, supported across existing Linux servers, GitHub, and GitLab. |
| **`ecdsa-sk`** (`sk-ecdsa-sha2-nistp256@openssh.com`) | NIST P-256 + SHA-256 (COSE `-7`) | **OpenSSH >= 8.2** *(2020)* | Enabled in **every** `Dabaoski` build (Recipe A/B/B+/C) | Universal legacy hardware/server compatibility on minimal Recipe A builds without `ed25519`. |

Historically (OpenSSH `8.2` through `10.6p2`), OpenSSH only shipped `ecdsa-sk` (P-256) and `ed25519-sk` — there was no `es384-sk` or `ecdsa-sk -b 384`. In **December 2026**, OpenSSH upstream added **`ecdsa384-sk`** (`sk-ecdsa-sha2-nistp384@openssh.com`, distinct `-t ecdsa384-sk` syntax). For complete `ecdsa384-sk` usage, side-by-side `openssh-portable` builds on distros still shipping `<= 10.6p2`, server `sshd_config`, and fleet fallback strategies, see the dedicated **[OpenSSH ES384 (`ecdsa384-sk`) Guide](OPENSSH_ES384_SK.md)**.

### 2.2 Non-Resident vs. Resident (Discoverable) Keys

| Mode | Command Flag | Stored on Dabao RRAM? | Stored on Host (`~/.ssh/`) | Best For |
| --- | --- | :---: | --- | --- |
| **Non-resident** *(default)* | *(none)* | **No (0 B)** — Dabao wraps the private key into an opaque key handle | `~/.ssh/id_ed25519_sk` (contains wrapped key handle — useless without Dabao) + `.pub` | Unlimited keys without spending any of Dabao's 64 advertised RK slots. |
| **Resident (discoverable)** | `-O resident` | **Yes (1 RK slot)** | Optional stub file; can be re-extracted on any fresh machine with `ssh-keygen -K` or `ssh-add -K` | Roaming between laptops/workstations without copying key-handle files. |

### 2.3 Creating Daily-Driver SSH Keys

**Option A — Resident + PIN-Verified Key (Recommended for primary roaming identity):**

```bash
ssh-keygen -t ed25519-sk \
  -O resident \
  -O verify-required \
  -O application=ssh:personal \
  -O user="$USER-dabao-primary" \
  -C "$USER@dabao-primary" \
  -f ~/.ssh/id_ed25519_sk_dabao_primary
```

**Option B — Non-Resident Touch-Only Key (Zero RRAM slots used, fast repeated logins):**

```bash
ssh-keygen -t ed25519-sk \
  -O application=ssh:workstation \
  -C "$USER@dabao-nonrk" \
  -f ~/.ssh/id_ed25519_sk_dabao
```

*(Substitute `-t ecdsa384-sk` on OpenSSH `-current` / 10.7+ — see [`docs/OPENSSH_ES384_SK.md`](OPENSSH_ES384_SK.md) — or `-t ecdsa-sk` if your Dabao image was built without the `ed25519` feature.)*

**Key generation options explained:**
- **`-O verify-required`:** Requires CTAP2 User Verification (your FIDO2 PIN) **plus** physical touch (`PB12`) on every SSH sign operation. Strongest protection if your Dabao is ever stolen.
- **`-O application=ssh:<label>`:** Sets the CTAP2 Relying Party ID (must start with `ssh:`). Defaults to `ssh:`; scoping by role (e.g. `ssh:personal`, `ssh:prod`) keeps keys cleanly separated on-device.
- **`-O user=<label>`:** Distinguishes multiple resident keys under the same `application` string so `ssh-keygen` does not overwrite an existing resident credential!
- **`-O no-touch-required`:** Requests signatures without physical touch. **Use with extreme caution** — it defeats physical-presence confirmation if the host is compromised; reserve only for deliberate automation tradeoffs, and remember servers **still** require touch unless `authorized_keys` explicitly grants `no-touch-required`.

### 2.4 Using Resident Keys on a New Machine

Plug Dabao into any Linux/macOS/BSD machine with OpenSSH >= 8.2:

```bash
# Option 1: Load directly into ssh-agent in RAM (leaves zero key stub files on disk!)
eval "$(ssh-agent -s)"   # if no agent is already running
ssh-add -K               # prompts for FIDO2 PIN, loads all resident ssh:* keys

# Option 2: Extract persistent key-handle stubs into ~/.ssh/
mkdir -p ~/.ssh && chmod 700 ~/.ssh
(cd ~/.ssh && ssh-keygen -K)
# Writes id_ed25519_sk_rk_<application> and .pub into ~/.ssh/
```

### 2.5 Server-Side `authorized_keys` Enforcement & `~/.ssh/config`

On remote servers (`~/.ssh/authorized_keys`), OpenSSH lets the **server** enforce hardware flags independently of the client:

```text
# Enforce PIN + physical touch on the server side (rejects assertions without UV bit set)
verify-required sk-ssh-ed25519@openssh.com AAAA... user@dabao-primary

# Always enroll a second hardware key (backup Dabao or commercial key) on the very next line!
verify-required sk-ssh-ed25519@openssh.com AAAA... user@backup-fido2-key

# Only if BOTH client key (-O no-touch-required) AND server opt in:
# no-touch-required sk-ssh-ed25519@openssh.com AAAA... automation@dabao
```

In `~/.ssh/config`, prevent SSH from blindly offering unrelated keys (and keep multi-key fallback ergonomic):

```sshconfig
Host *
    IdentitiesOnly yes
    AddKeysToAgent yes

Host prod-*.example.com
    IdentityFile ~/.ssh/id_ed25519_sk_dabao_primary
    IdentityFile ~/.ssh/id_ed25519_sk_backup
```

When connecting, OpenSSH prints:
- `Enter PIN for ED25519-SK key ...:` (if `verify-required` is set), then
- `Confirm user presence for key ED25519-SK SHA256:...` — tap **`PB12`+`GND`** (if `dabaoski-monitor watch` is running, it flashes `[UP PROMPT]` at the exact same instant).

---

## 3. `pam-u2f` (`sudo`, Login, Screen Unlock)

`pam-u2f` uses CTAP2/FIDO2 non-resident credentials (0 RRAM slots consumed on Dabao!) to authenticate local Linux PAM stacks.

### 3.1 Enroll Primary + Backup Keys

Choose **where** to store the mapping file based on your filesystem layout:

| Mapping Location | Use When | Permissions |
| --- | --- | --- |
| `~/.config/Yubico/u2f_keys` *(default)* | `$HOME` is always decrypted and mounted before PAM runs (`sudo`, screen unlock, standard LUKS root). | `0700` dir, `0600` file, owned by `$USER` |
| **`/etc/u2f_mappings`** *(recommended for login / encrypted `$HOME` / `root`)* | `$HOME` is encrypted (`fscrypt`, `ecryptfs`, `systemd-homed`) or unmounted at TTY/DM login, OR you want one root-owned file that unprivileged processes cannot tamper with. | `0644` file, owned by `root:root` |

#### Enrolling into `~/.config/Yubico/u2f_keys`

```bash
mkdir -p ~/.config/Yubico
chmod 700 ~/.config/Yubico

# 1. Plug in PRIMARY Dabao and enroll (tap PB12 when prompted; add -V to require PIN/UV)
pamu2fcfg -u "$USER" > ~/.config/Yubico/u2f_keys

# 2. Unplug primary Dabao, plug in BACKUP Dabao / commercial FIDO2 key, and append with -n!
pamu2fcfg -n >> ~/.config/Yubico/u2f_keys

chmod 600 ~/.config/Yubico/u2f_keys
```

#### Enrolling into `/etc/u2f_mappings` (Safer & Required for Encrypted `$HOME`)

```bash
# Generate into a temporary local file in $HOME, inspect, then install as root
pamu2fcfg -u "$USER" > ~/u2f_mappings.new
# Swap to your BACKUP key and append:
pamu2fcfg -n >> ~/u2f_mappings.new

# Verify the file has ONE line starting with "<username>:<key1>:<key2>"
cat ~/u2f_mappings.new

# Install atomically as root:root (0644 so non-root PAM stacks like screen lockers can read it)
sudo install -o root -g root -m 0644 ~/u2f_mappings.new /etc/u2f_mappings
rm -f ~/u2f_mappings.new
```

> **`pamu2fcfg` Flags Worth Knowing:**
> - `-u "$USER"` — writes `<user>:<keyhandle>,<pubkey>,<cose_type>,<opts>` (first key for a user).
> - `-n` — omits the username prefix so you can `>>` append a backup key onto the same line (`:<key2>`).
> - `-N` — sets `+presence` (no user presence required — **avoid** for interactive auth).
> - `-V` — marks the enrolled credential for User Verification (`+verification`).
> - `-P` — marks the enrolled credential for PIN verification (`+pin`).
> - `-o pam://my-origin` — sets a custom origin (defaults to `pam://$HOSTNAME`; pin an explicit origin if your hostname changes frequently or you sync `/etc/u2f_mappings` across hosts).

### 3.2 Configure PAM Stacks (`sudo`, Login, Polkit, Screen Lockers)

#### Key `pam_u2f.so` Options

| Option | Effect |
| --- | --- |
| `sufficient` | Touching Dabao immediately grants access **without** typing your password; if Dabao is unplugged or fails, PAM falls through to your normal password prompt. Great for `sudo` convenience! |
| `required` | Enforces **true 2FA**: you must pass **both** your password and a Dabao tap (pair with `nouserok` so un-enrolled accounts like `root` or service users are not locked out). |
| `cue` | Prints a terminal/greeter prompt telling you to touch the security key. |
| `cue_prompt=[Tap Dabao PB12]` | Customizes the prompt text shown by `cue`. |
| `pinverification=1` | Requires your CTAP2 PIN before accepting the touch (set `0` for tap-only `sudo`). |
| `userpresence=1` | Explicitly requires physical UP touch (default `1`). |
| `nouserok` | Allows authentication to proceed if the user has no entry in the mapping file (essential safety net with `required`). |
| `authfile=/etc/u2f_mappings` | Reads mappings from the root-owned `/etc/u2f_mappings` instead of `~/.config/Yubico/u2f_keys`. |

#### Example 1: `/etc/pam.d/sudo` (Tap-to-Sudo with Password Fallback)

Add this line at the **top** of `/etc/pam.d/sudo` (immediately above `@include common-auth` on Debian/Ubuntu, `auth include system-auth` on Arch/Fedora):

```pam
# Passwordless tap-to-sudo when Dabao is plugged in; falls back to password if absent.
# Add `pinverification=1` if you want PIN + tap instead of tap-only.
auth sufficient pam_u2f.so authfile=/etc/u2f_mappings cue cue_prompt=[Tap Dabao PB12 for sudo]
```

*(For strict 2FA on `sudo` — password **AND** Dabao tap — place `auth required pam_u2f.so authfile=/etc/u2f_mappings nouserok cue cue_prompt=[Tap Dabao PB12]` **after** the password auth include.)*

#### Example 2: TTY Login & Display Managers (`/etc/pam.d/login`, `gdm-password`, `sddm`, `greetd`, `polkit-1`)

For desktop/TTY login, **2FA (`required` + `nouserok`)** or **PIN-verified `sufficient`** is strongly recommended so someone walking up to a plugged-in Dabao cannot log in with a single tap alone:

```pam
# Inside /etc/pam.d/login, /etc/pam.d/gdm-password, /etc/pam.d/sddm, or /etc/pam.d/polkit-1
# Option A — 2FA (password first, then Dabao tap): place AFTER password auth include
auth required pam_u2f.so authfile=/etc/u2f_mappings nouserok cue cue_prompt=[Tap Dabao PB12]

# Option B — PIN + tap (no Linux password needed when Dabao present, falls back to password if absent):
# place BEFORE password auth include
# auth sufficient pam_u2f.so authfile=/etc/u2f_mappings pinverification=1 cue cue_prompt=[Enter Dabao PIN + tap PB12]
```

> **Keyring Note:** Using `sufficient` for display manager login skips your Linux password, which means `pam_gnome_keyring` / `pam_kwallet` cannot auto-unlock your login keyring automatically. Using **Option A (`required` after password)** keeps keyring auto-unlock working seamlessly!

#### Example 3: Wayland / X11 Screen Lockers (`/etc/pam.d/swaylock`, `/etc/pam.d/hyprlock`)

Screen lockers run as your user (or setuid helper), so `/etc/u2f_mappings` MUST be `0644` (or use `~/.config/Yubico/u2f_keys`):

```pam
# /etc/pam.d/swaylock or /etc/pam.d/hyprlock
auth sufficient pam_u2f.so authfile=/etc/u2f_mappings pinverification=1 cue cue_prompt=[Dabao PIN + PB12]
auth include login
```

### 3.3 Mandatory Lockout-Safety Testing Ritual

**Never skip this ritual after editing any `/etc/pam.d/*` file:**

```bash
# Terminal 1 (RESCUE SHELL — keep open and untouched until everything passes!)
sudo -i
cp -a /etc/pam.d/sudo /etc/pam.d/sudo.bak

# Edit /etc/pam.d/sudo carefully (e.g. from Terminal 1)
```

Now open **Terminal 2** (unprivileged user) and test **both** code paths:

```bash
# Test 1 — Dabao PLUGGED IN:
sudo -k && sudo true
# Expected: prints "[Tap Dabao PB12 for sudo]", succeeds immediately when you touch PB12!

# Test 2 — Dabao UNPLUGGED:
sudo -k && sudo true
# Expected (for `sufficient`): falls through cleanly to normal password prompt and succeeds!
# Expected (for `required`): prompts for password, then fails cleanly when Dabao is absent.

# Test 3 — BACKUP key plugged in:
sudo -k && sudo true
# Expected: succeeds with your backup FIDO2 key too!
```

If anything misbehaves, restore instantly from **Terminal 1**: `cp -a /etc/pam.d/sudo.bak /etc/pam.d/sudo`. Only close Terminal 1 once all three tests pass.

---

## 4. `systemd-cryptenroll` (LUKS2 Full-Disk Encryption)

### 4.1 How It Works Under the Hood

`systemd-cryptenroll --fido2-device=...` uses the CTAP2 **`hmac-secret`** extension (WebAuthn PRF):
1. At enrollment, `systemd-cryptenroll` generates a random 32-byte salt and asks Dabao to create a non-resident CTAP2 credential with `hmac-secret: true` (consuming **0 RRAM slots** on Dabao!).
2. It evaluates `hmac-secret(salt)` on Dabao to obtain a deterministic 32-byte hardware-bound secret, then uses that secret to seal your LUKS2 volume master key into a new LUKS2 keyslot while storing the salt + wrapped credential ID in the LUKS2 JSON token header.
3. At every boot, `systemd-cryptsetup` reads the token header, sends the salt to Dabao over USB HID (`0xF1D0`), prompts for your PIN + physical touch on `PB12`, receives the identical 32-byte PRF output, and unlocks the root filesystem.

`Dabaoski` natively supports CTAP2.1 `hmac-secret` via OpenSK — advertised in `fido2-token -I` (`extension strings: hmac-secret, ...`) and verified end-to-end across simulated RRAM reboots in [`crates/dabaoski-env/tests/ctap21_extensions.rs`](../crates/dabaoski-env/tests/ctap21_extensions.rs).

### 4.2 CRITICAL Dabao Boot-Time Prerequisite: Disable `bootwait`!

> **READ THIS BEFORE REBOOTING INTO LUKS UNLOCK!**
>
> Out of the box, Dabao enables **`bootwait`** (`BootWaitCoding::Enable`). On a **cold power-on** (or USB power cycle during BIOS/UEFI POST), Dabao boots into **`boot1` (`1d50:6196`)** and waits indefinitely for a serial `boot` command instead of starting Xous (`1d50:6197`).
>
> During early-boot initramfs LUKS unlock, **nothing will send `boot` to `/dev/ttyACM0`** — so `systemd-cryptsetup` will never see a FIDO2 device unless `bootwait` is disabled!

Verify and disable `bootwait` **before** relying on Dabao for LUKS boot unlock:

1. Enter `boot1` (`1d50:6196`) — hold **PROG** + tap **RESET** (or hold **PROG** while plugging USB).
2. Run:
   ```bash
   PORT=$(readlink -f /dev/serial/by-id/usb-Baochip_* | head -n 1)
   DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd "bootwait check" 1.0
   # If it says "bootwait is Enable", disable it:
   DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd "bootwait disable" 1.0
   DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd "bootwait check" 1.0
   # Must say: bootwait is Disable
   ```
3. **Cold power-cycle test:** Physically **unplug** Dabao, wait 3 seconds, plug it back in **without pressing any buttons**, wait 2–3 seconds, and verify:
   ```bash
   lsusb -d 1d50:6197
   systemd-cryptenroll --fido2-device=list
   ```
   You MUST see `1d50:6197` and Dabao listed as a `fido2` device automatically on cold plug-in!

### 4.3 Step 1 (MANDATORY) — Enroll an Offline Recovery Key FIRST

Identify your LUKS2 partition (`lsblk -f` — look for `crypto_LUKS`, e.g. `/dev/nvme0n1p2`, and verify it is LUKS2 via `sudo cryptsetup isLuks --type luks2 /dev/nvme0n1p2 && echo LUKS2`).

Before adding or wiping any FIDO2 slot, enroll a high-entropy recovery key and store it offline (printed paper in a safe or offline password vault):

```bash
LUKS_DEV="/dev/nvme0n1p2"   # Replace with your actual LUKS2 partition!

sudo systemd-cryptenroll --recovery-key "$LUKS_DEV"
# Prints an 8-group recovery key like: xxxxxxxx-xxxxxxxx-...
# Write it down / print it / store it offline NOW!
```

### 4.4 Step 2 — Enroll Primary Dabao (and a Backup FIDO2 Key)

```bash
# Confirm systemd sees Dabao as a FIDO2 token
systemd-cryptenroll --fido2-device=list

# Enroll Dabao with ClientPIN + User Presence (recommended!)
sudo systemd-cryptenroll \
  --fido2-device=auto \
  --fido2-with-client-pin=yes \
  --fido2-with-user-presence=yes \
  "$LUKS_DEV"
```

**Option tradeoffs:**
- `--fido2-with-client-pin=yes` *(recommended)*: Requires your FIDO2 PIN at boot (protects against theft of laptop + plugged-in Dabao). Set `no` only if you want tap-only unlock with no PIN.
- `--fido2-with-user-presence=yes` *(recommended)*: Requires touching `PB12` at boot. Set `no` only for unattended kiosk/server auto-unlock while plugged in.
- `--fido2-with-user-verification=yes`: Dabao has no onboard biometric sensor, so CTAP2 user verification maps to ClientPIN (`--fido2-with-client-pin=yes` is clearer and avoids ambiguity across `libfido2` versions).

**Enroll a backup FIDO2 key right away:** Unplug your primary Dabao, plug in your backup Dabao or commercial FIDO2 key, and run the exact same `systemd-cryptenroll --fido2-device=auto ...` command again — LUKS2 supports multiple independent `systemd-fido2` keyslots simultaneously!

### 4.5 Step 3 — Update `/etc/crypttab`

Find your partition UUID (`sudo blkid -s UUID -o value "$LUKS_DEV"`) and add `fido2-device=auto` to `/etc/crypttab`:

```text
# /etc/crypttab
# <name>   <device>                                  <password>  <options>
cryptroot  UUID=11111111-2222-3333-4444-555555555555 none        luks,discard,fido2-device=auto,tries=3,token-timeout=30
```

- `fido2-device=auto` tells `systemd-cryptsetup` to probe any attached FIDO2 token matching a LUKS2 `systemd-fido2` token header.
- `token-timeout=30` waits up to 30 seconds for Dabao to appear before automatically falling back to your passphrase / recovery key prompt (prevents hanging indefinitely if you boot without Dabao plugged in!).
- `tries=3` allows 3 attempts before failing over.

### 4.6 Step 4 — Regenerate Initramfs (with USB HID + `fido2` Support)

Your initramfs **must** include `systemd-cryptsetup`, `libfido2`, and USB HID drivers (`usbhid`, `hid_generic`) so early boot can talk to Dabao's `0xF1D0` interface:

#### Arch Linux (`mkinitcpio`)
Edit `/etc/mkinitcpio.conf` — you **must** use the **`systemd` + `sd-encrypt`** hooks (the legacy BusyBox `encrypt` hook does **not** support FIDO2!):

```bash
# /etc/mkinitcpio.conf
MODULES=(usbhid hid_generic)
HOOKS=(base systemd autodetect microcode modconf kms keyboard sd-vconsole block sd-encrypt filesystems fsck)
```

Ensure your bootloader kernel command line uses `rd.luks.name=<UUID>=cryptroot` (or ships `/etc/crypttab.initramfs` / `/etc/crypttab`), then rebuild:

```bash
sudo mkinitcpio -P
```

#### Fedora / RHEL / openSUSE (`dracut`)
Create `/etc/dracut.conf.d/fido2.conf` and regenerate:

```bash
sudo tee /etc/dracut.conf.d/fido2.conf > /dev/null <<'EOF'
add_dracutmodules+=" fido2 "
add_drivers+=" usbhid hid_generic "
EOF

sudo dracut --regenerate-all --force
```

#### Debian / Ubuntu Note
Debian/Ubuntu's default `initramfs-tools` (`cryptsetup-initramfs`) **does not natively process `fido2-device=auto` via `systemd-cryptsetup`** in initramfs. For native `systemd-cryptenroll` FIDO2 root unlock on Debian/Ubuntu, switch initramfs generation to `dracut` (`sudo apt install dracut` + the `dracut.conf.d/fido2.conf` snippet above — note `dracut` replaces `initramfs-tools`, so test carefully on a non-production kernel first!) or use FIDO2 for non-root data volumes unlocked by systemd after initramfs.

### 4.7 Step 5 — Inspect & Manage Enrolled LUKS2 Slots

```bash
# Summary table of enrolled slots (password, recovery, fido2)
systemd-cryptenroll "$LUKS_DEV"

# Detailed LUKS2 header + systemd-fido2 token metadata
sudo cryptsetup luksDump "$LUKS_DEV"

# Remove ONE specific lost FIDO2 slot by slot number (leaves backup key + recovery key intact!)
# sudo systemd-cryptenroll --wipe-slot=3 "$LUKS_DEV"

# Remove ALL FIDO2 slots (keeps password and recovery slots untouched)
# sudo systemd-cryptenroll --wipe-slot=fido2 "$LUKS_DEV"
```

> **Never wipe your last password or recovery slot** unless you have verified that at least two independent hardware keys unlock the volume cleanly on a cold reboot — and even then, keeping one `--recovery-key` slot offline is strongly recommended!

---

## 5. Quick-Reference Cheat Sheet & Troubleshooting

### Quick-Reference Cheat Sheet

| Task | Command |
| --- | --- |
| Check Dabao USB mode | `lsusb \| grep 1d50` (`6196` = `boot1`, `6197` = Xous/`Dabaoski`) |
| Disable `bootwait` (in `boot1`) | `DABAO_PORT="$PORT" python3 scripts/dabao_flash.py cmd "bootwait disable" 1.0` |
| List & inspect FIDO2 token | `fido2-token -L` then `fido2-token -I /dev/hidrawX` |
| Set / change FIDO2 PIN | `fido2-token -S /dev/hidrawX` / `fido2-token -C /dev/hidrawX` |
| List OpenSSH resident keys | `fido2-token -L -k ssh: /dev/hidrawX` |
| Watch bare Dabao UP prompts | `./target/release/dabaoski-monitor watch` *(or `watch --scroll-lock`)* |
| New resident PIN-verified SSH key | `ssh-keygen -t ed25519-sk -O resident -O verify-required -O application=ssh:personal -f ~/.ssh/id_ed25519_sk` |
| Load resident SSH keys in RAM | `ssh-add -K` *(or extract stubs with `ssh-keygen -K`)* |
| Enroll primary + backup `pam-u2f` | `pamu2fcfg -u "$USER" > ~/u2f && pamu2fcfg -n >> ~/u2f` |
| Safe `pam-u2f` test | Keep `sudo -i` open in Terminal 1; run `sudo -k && sudo true` in Terminal 2 |
| Enroll LUKS2 recovery key | `sudo systemd-cryptenroll --recovery-key /dev/nvme0n1pX` |
| Enroll LUKS2 FIDO2 slot | `sudo systemd-cryptenroll --fido2-device=auto --fido2-with-client-pin=yes --fido2-with-user-presence=yes /dev/nvme0n1pX` |
| Inspect LUKS2 slots | `systemd-cryptenroll /dev/nvme0n1pX` |

### Troubleshooting Table

| Symptom | Likely Cause | Fix |
| --- | --- | --- |
| `fido2-token -L` prints nothing (while `lsusb` shows `1d50:6197`) | Missing udev `uaccess` rule on `/dev/hidraw*`, or Dabao was not replugged after reload | Install `/etc/udev/rules.d/70-baochip-dabao.rules` (§1.2), run `sudo udevadm control --reload-rules && sudo udevadm trigger`, and unplug/replug Dabao. |
| `lsusb` shows `1d50:6196` instead of `1d50:6197` after reboot or cold plug-in | Dabao **`bootwait`** is still enabled, pausing in `boot1` | Run `bootwait disable` in `boot1` (§4.2) and verify with a cold unplug/replug. |
| LUKS early boot skips FIDO2 and asks for passphrase immediately | Either `bootwait` is enabled, initramfs lacks `fido2`/`sd-encrypt`/`usbhid`, or Debian `initramfs-tools` ignored `fido2-device=auto` | Check `bootwait check` (`Disable`), confirm `usbhid`/`hid_generic` + `fido2`/`sd-encrypt` in initramfs (§4.6), and add `token-timeout=30` in `/etc/crypttab`. |
| `ssh-keygen -t ed25519-sk` fails with `Key enrollment failed: invalid format` or unsupported algorithm | Dabao was flashed without the opt-in `ed25519` feature on **both** `dabaoski-ctap-svc` and `dabaoski-crypto-svc` | Verify `eddsa (public-key)` appears in `fido2-token -I`; rebuild Recipe B+ with `dabaoski-ctap-svc/ed25519,dabaoski-crypto-svc/ed25519` (§0), or use `-t ecdsa-sk`. |
| `dabaoski-monitor` or `dabao_flash.py` gets garbage/busy errors on `/dev/ttyACM0` | ModemManager is probing Dabao's CDC-ACM port | Add `ENV{ID_MM_DEVICE_IGNORE}="1"` for both `1d50:6197` and `1d50:6196` in `70-baochip-dabao.rules` (§1.2) and reload udev. |
| Touching bare Dabao doesn't confirm `[UP PROMPT]` | Finger not bridging `PB12`+`GND` for ≥ 60 ms, light touch below default `threshold = 5`, or damp skin hard-shorting `PB12` below `V_IH` (pauses BIO rising edge until release) | Bridge the SE-corner `PB12` and `GND` pads cleanly for ~0.2 s then lift; if light touches stay at `delta = 3–4`, rebuild with `dabaoski-presence-svc/captouch-sensitive` (`threshold = 2`) or tune live per [`WALKTHROUGH.md`](WALKTHROUGH.md#step-3--live-pb12-capacitive-touch-tuning). |
| You hit `Ctrl-C` during a prompt — is Dabao stuck waiting for touch? | Client sent `CTAPHID_CANCEL` (`0x91`) | No — `dabaoski-ctap-svc` forwards cancel cleanly to `dabaoski-presence-svc`, disarming `PB12` (`[UP CANCELLED]`) immediately. |
| `pam-u2f` fails at login / screen unlock when `$HOME` is encrypted or after `su` | `~/.config/Yubico/u2f_keys` is inaccessible before `$HOME` decrypts, or `/etc/u2f_mappings` has `0600` permissions | Move mappings to `/etc/u2f_mappings` (`root:root`, `0644`) and add `authfile=/etc/u2f_mappings` to your PAM line (§3.1). |
| Locked out of `sudo` or login after a PAM mistake | Missing `nouserok`, typo in `/etc/pam.d/*`, or key not enrolled | Restore `/etc/pam.d/*.bak` from your open rescue root shell (§3.3). If no rescue shell is open, boot a Linux live USB, mount root, and revert `/etc/pam.d/*`. |
| `systemd-cryptenroll` fails with `CTAP2_ERR_PIN_NOT_SET` or `FIDO2_ERR_PIN_REQUIRED` | FIDO2 PIN has not been set on Dabao yet | Run `fido2-token -S "$DEV"` (§1.4) before enrolling with `--fido2-with-client-pin=yes`. |
| Forgot FIDO2 PIN (or hit 8 wrong PIN attempts) | CTAP2 PIN permanently locked | Use your **backup key** or **offline LUKS recovery key** to retain access. To repurpose the locked Dabao, unplug/replug it and run `fido2-token -R "$DEV"` within 10 seconds of power-on (wipes all credentials on that Dabao), then re-enroll. |

---

## 6. Related Documentation & Reference Notes

### Inside This Repository
- [`docs/OPENSSH_ES384_SK.md`](OPENSSH_ES384_SK.md) — Dedicated guide to OpenSSH ES384 (`ecdsa384-sk` / `sk-ecdsa-sha2-nistp384@openssh.com`) with `Dabaoski` on Dabao, version/libfido2 checks, side-by-side `openssh-portable` builds, and mixed-fleet fallbacks.
- [`docs/FEATURES.md`](FEATURES.md) — Complete Cargo feature & subfeature catalog, RRAM deltas, and Recipes A–D.
- [`docs/BUILD_AND_FLASH.md`](BUILD_AND_FLASH.md) — Rust `1.100.1` Xous sysroot setup, matching `xous-core@ce9a96e16` images, multi-ELF `apps.uf2` packaging, and hardware verification.
- [`docs/WALKTHROUGH.md`](WALKTHROUGH.md) — Canonical Dabao walkthrough, `dabaoski-monitor` reference, live `PB12` captouch tuning, and end-to-end OpenSSH `ecdsa384-sk` validation.
- [`crates/dabaoski-env/README.md`](../crates/dabaoski-env/README.md) — CTAP 2.1 customization flags (`strict-pin-v2`, `enforce-always-uv`, `min-pin-6`, `cred-protect-strict`) and 44 KiB RRAM sharding math.
- [`crates/dabaoski-env/tests/ctap21_extensions.rs`](../crates/dabaoski-env/tests/ctap21_extensions.rs) — E2E verification of ClientPIN v2, `hmac-secret` (1-salt & 2-salt PRF), `credBlob`, and `credProtect` across encrypted RRAM reboots.
- [`crates/dabaoski-monitor/README.md`](../crates/dabaoski-monitor/README.md) — Host companion CLI build options and commands.

### Operator Reference Space (`~/r/`)
- [`ctap22-and-sk-keys.mdx`](file:///home/rektide/r/le-baoski/campaign/ctap22-and-sk-keys.mdx) — Technical breakdown of `Dabaoski`'s `-sk` vault handles and CTAP 2.2 extensions *(note: its "no `es384-sk`" claim was written 2026-12-11 and predates December 2026 OpenSSH `ecdsa384-sk` support — see [`docs/OPENSSH_ES384_SK.md`](OPENSSH_ES384_SK.md))*.
- [`upstream-signed-recipes-and-hil.mdx`](file:///home/rektide/r/le-baoski/campaign/upstream-signed-recipes-and-hil.mdx) — Recipe B daily-driver profile rationale and stock 872.75 KiB RRAM budget math.
- [`01-boot-delivery.md`](file:///home/rektide/r/bao/01-boot-delivery.md) — Baochip-1x `boot0` → `boot1` → `loader` boot chain and `bootwait` mechanics.
