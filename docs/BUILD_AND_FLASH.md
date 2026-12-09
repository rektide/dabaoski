# Building, Packaging, Flashing, and Verifying `baosk` on Dabao

This runbook covers the complete end-to-end workflow for building all three `baosk` Xous microkernel services (`baosk-store-svc`, `baosk-presence-svc`, `baosk-ctap-svc`) for **Baochip Dabao (Baochip-1x / RV32IMAC)**, packaging them into a multi-ELF `apps.uf2`, flashing a Dabao board, and verifying USB CTAPHID / CTAP2.1 operation from Linux.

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

1. `opensk` (`djmdjm/OpenSK@es384`) and `aes 0.9.4` require **Rust Edition 2024** (`rustc >= 1.89`).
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

**Option A — Automatic (via `services/baosk-ctap-svc/build.rs`):**
Running `cargo +1.100.1 build` on `services/` automatically queries `https://api.github.com/repos/betrusted-io/rust/releases`, downloads `riscv32imac-unknown-xous_1.100.1.zip`, and extracts it into your `1.100.1` toolchain sysroot.

Useful environment variables honored by [`services/baosk-ctap-svc/build.rs`](../services/baosk-ctap-svc/build.rs):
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

## 3. Building the Three `baosk` Xous Services

All three isolated Xous services live in the dedicated [`services/`](../services/) workspace and share `opt-level = "z"`, `lto = true`, and `codegen-units = 1` in [`services/Cargo.toml`](../services/Cargo.toml).

### Mode A — Milestone 1 Bring-Up (`ctap-bringup`: `CTAPHID_INIT` + `CTAPHID_PING`)

Use this lightweight build first on a fresh board to validate multi-service boot, `xous-names` registration, `baosk-store-svc` initialization, and raw 64-byte `usb-bao1x` FIDO HID packet framing:

```bash
cargo +1.100.1 build \
  --manifest-path services/Cargo.toml \
  --release \
  --target riscv32imac-unknown-xous-elf \
  --features baosk-ctap-svc/bao1x,baosk-ctap-svc/board-dabao,baosk-ctap-svc/ctap-bringup,baosk-store-svc/board-dabao,baosk-presence-svc/board-dabao
```

### Mode B — Full OpenSK CTAP2.1 + ES256 + ES384 (P-384)

Passing `--no-default-features` disables `baosk-ctap-svc`'s default `ctap-bringup` feature and links the full `opensk::Ctap<BaoskEnv<...>>` stack (`es384` + `software_crypto` + `config_command`) backed by `baosk-store-svc`, `baosk-presence-svc`, `usb-bao1x`, `ticktimer`, and Dabao's hardware TRNG:

```bash
cargo +1.100.1 build \
  --manifest-path services/Cargo.toml \
  --release \
  --target riscv32imac-unknown-xous-elf \
  --no-default-features \
  --features baosk-ctap-svc/bao1x,baosk-ctap-svc/board-dabao,baosk-store-svc/board-dabao,baosk-presence-svc/board-dabao
```

Both modes produce three RV32IMAC Xous ELFs in `services/target/riscv32imac-unknown-xous-elf/release/`:
- `baosk-store-svc`
- `baosk-presence-svc`
- `baosk-ctap-svc`

---

## 4. Measured Sizes & Dabao 872 KiB `APP_RRAM_LEN` Budget Analysis

On Dabao (`libs/bao1x-api/src/offsets/dabao.rs` in `xous-core@ce9a96e16`):
- `APP_RRAM_OFFSET = 0x30_0000`
- `SIGBLOCK_LEN = 768` bytes (`0x300`, Ed25519 signature + jump header)
- `APP_RRAM_START = 0x602F_FD00` (`0x6000_0000 + 0x30_0000 - 768`)
- **`APP_RRAM_LEN = 0xD_A000 + 768 = 893,696` bytes (`872.75 KiB`)** (`892,928` B payload + `768` B sigblock)
- Optional post-pended SLH-DSA signature (`xous-tools 0.1.3` PQ dual-signing): `SIGNATURE_PQ_LENGTH = 3,856` bytes

### Verified Measurements (`rustc 1.100.1`, `opt-level = "z"`, `lto = true`, `codegen-units = 1`, default `panic = "unwind"`)

#### Per-Service ELF & MiniELF Sizes

| Service | Raw ELF on Disk | `.text` + `.rodata` + unwind (`llvm-size text`) | `.data` | `.bss` | `xous-app-uf2` MiniELF (`IniF`) |
| --- | ---: | ---: | ---: | ---: | ---: |
| `baosk-store-svc` | 327,120 B | 156,226 B | 556 B | 136 B | 156,928 B (153 KiB) |
| `baosk-presence-svc` | 196,604 B | 98,088 B | 556 B | 136 B | 98,784 B (96 KiB) |
| `baosk-ctap-svc` (`ctap-bringup`) | 290,924 B | 145,222 B | 636 B | 144 B | 146,012 B (142 KiB) |
| `baosk-ctap-svc` (**full OpenSK `es384`**) | 872,644 B | 460,422 B | 636 B | 152 B | 461,220 B (450 KiB) |

#### Combined Multi-ELF `apps.uf2` Footprint vs. `APP_RRAM_LEN` (893,696 B)

| Build Mode | UF2 File Size | UF2 Blocks (`0xa7d76373`) | RRAM Footprint (`xous-tools 0.1.2`) | Est. with SLH-DSA Sig (+3,856 B) | Budget Used | Remaining Headroom |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| **Mode A (`ctap-bringup`)** | 845,312 B | 1,651 | **422,656 B** (412.75 KiB) | 426,512 B (416.52 KiB) | **47.7%** | **467,184 B (456.2 KiB)** |
| **Mode B (full OpenSK `es384`)** | 1,476,096 B | 2,883 | **738,048 B** (720.75 KiB) | 741,904 B (724.52 KiB) | **83.0%** | **151,792 B (148.2 KiB)** |

Target RRAM write range verified from UF2 headers:
- Mode A: `0x602ffd00..0x60367000`
- Mode B: `0x602ffd00..0x603b4000` (limit: `0x603da000`)

### Budget Takeaways & When to Use a Custom `xous-core` Image (`baosk-kg6`)

1. **All 3 isolated Xous services with full OpenSK CTAP2.1 + ES256 + ES384 fit inside stock Dabao's 872 KiB `APP_RRAM_LEN` with ~148 KiB of headroom** — even with `panic = "unwind"` left enabled so Xous prints stack backtraces on serial console.
2. **Low-effort extra headroom (+128 KiB):** Across the 3 services, unwind tables (`.eh_frame` + `.eh_frame_hdr` + `.gcc_except_table`) consume **131,004 B (127.9 KiB)** (`28.2 KiB` in `baosk-store-svc`, `15.4 KiB` in `baosk-presence-svc`, `84.3 KiB` in `baosk-ctap-svc`). Setting `panic = "abort"` in `services/Cargo.toml`'s `[profile.release]` reclaims ~128 KiB immediately (raising headroom to ~276 KiB) at the cost of panic backtraces.
3. **Custom `xous-core` Dabao image (`baosk-kg6`) is NOT required for M1–M4.** Defer `baosk-kg6` to Milestone 5 — you only need it when adding post-quantum **ML-DSA** (`fips204`/`ml-dsa`), splitting out a 4th `std` service (`baosk-crypto-svc`), or building a production-signed image with kernel-bound anti-rollback.

---

## 5. Packaging All Three Services into `apps.uf2`

`xous-app-uf2` accepts multiple `--elf` flags and writes `apps.uf2` into the **current working directory** (do not commit `apps.uf2`; `*.uf2` is gitignored).

```bash
mkdir -p /tmp/baosk-out
(
  cd /tmp/baosk-out
  xous-app-uf2 \
    --elf "$OLDPWD/services/target/riscv32imac-unknown-xous-elf/release/baosk-store-svc" \
    --elf "$OLDPWD/services/target/riscv32imac-unknown-xous-elf/release/baosk-presence-svc" \
    --elf "$OLDPWD/services/target/riscv32imac-unknown-xous-elf/release/baosk-ctap-svc"
)
ls -lh /tmp/baosk-out/apps.uf2
```

Verify the `Programs:` summary printed by `xous-app-uf2`:
- PID 1: `baosk-store-svc`
- PID 2: `baosk-presence-svc`
- PID 3: `baosk-ctap-svc`

> **Signing note (`xous-tools 0.1.2` vs. `xous-core` `tools 0.1.3`):** `xous-tools 0.1.2` (crates.io) signs with the Baochip developer Ed25519 key (`SIGBLOCK_LEN = 768`). `xous-core@ce9a96e16`'s loader accepts devkey Ed25519-only detached apps in developer mode (logging `pq No PQ sig OK`). If you later enable mandatory PQ verification, build `xous-app-uf2` from your matching `xous-core` checkout so the post-pended SLH-DSA signature is included.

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

# Step 3: baosk detached multi-service app image
cp /tmp/baosk-out/apps.uf2 "$UF2_MNT/"
sync
```

For day-to-day `baosk` iteration (once matching `loader.uf2` and `xous.uf2` are already flashed), **you only need Step 3 (`apps.uf2`)**.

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

Create `/etc/udev/rules.d/70-baochip-dabao.rules` so non-root users (`fido2-token`, browsers, Python test scripts, and `screen`) can access Dabao's FIDO HID and serial console devices:

```bash
sudo tee /etc/udev/rules.d/70-baochip-dabao.rules > /dev/null <<'EOF'
# Baochip Dabao (Xous composite USB: FIDO HID + Keyboard HID + CDC-ACM serial)
KERNEL=="hidraw*", SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1d50", ATTRS{idProduct}=="6197", TAG+="uaccess", MODE="0660"
SUBSYSTEM=="tty", ATTRS{idVendor}=="1d50", ATTRS{idProduct}=="6197", TAG+="uaccess", MODE="0660"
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

Attach to the Xous debug serial console (`1,000,000` baud, 8N1):

```bash
screen /dev/ttyACM0 1000000
# Exit screen with: Ctrl-a then k then y
# Alternative: picocom -b 1000000 /dev/ttyACM0
```

Expected startup log sequence:
1. Loader detached-app verification:
   - `*** Detached app signature check by key @ ... OK ***`
   - `Developer key detected on detached app. Proceeding in developer mode!`
2. Service startup messages:
   - `baosk-store-svc starting (PID ..., reserved app slots 128..1536, 44 KiB)`
   - `baosk-presence-svc starting (PID ...)`
   - `baosk-ctap-svc starting (PID ...)`
   - `baosk-ctap-svc reset_reason: ResetReason { ... }`
   - `baosk-store-svc: Init -> Ok`
   - Mode A: `baosk-ctap-svc CTAPHID bring-up worker started`
   - Mode B: `baosk-ctap-svc OpenSK CTAP2.1 (ES256+ES384) worker started`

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

# 2. CTAPHID_PING (allocated CID, cmd 0x81, 16-byte payload)
payload = b"baosk-dabao-ping"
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

Expected `fido2-token -I` output highlights:
- `proto: 0x02`
- `version strings: FIDO_2_0, FIDO_2_1_PRE, FIDO_2_1`
- `aaguid: ba05c001000040008000ba05c0000001` (from `BaoskCustomization::dabao_default()`)
- `algorithms: es256 (public-key), es384 (public-key)`

> Note: Mode A (`ctap-bringup`) intentionally advertises `capabilities = 0x00` (no `CAPABILITY_CBOR`), so `fido2-token -I` will not see a CTAP2 authenticator in Mode A — use the Python `INIT`/`PING` smoke test above for Mode A.

### 7.6 Checking `u2f_wait_incoming_timeout` on Hardware

In `xous-core@ce9a96e16`, `usb_bao1x::UsbHid::u2f_wait_incoming_timeout(ms)` carries an upstream comment `/// Note: this variant is not tested.` Full OpenSK mode (`baosk-ctap-svc` Mode B) calls `u2f_wait_incoming_timeout(100)` inside `poll_hid_once` so OpenSK can service keepalives, channel timeouts, and `CTAPHID_CANCEL` during user presence waits.

To confirm `u2f_wait_incoming_timeout` works on your Dabao:
1. Boot Mode B and watch `/dev/ttyACM0` while the device is idle (no host packets sent).
2. Confirm `baosk-ctap-svc` does **not** log repeated `opensk poll_hid_once error` lines (`xous::Error::Timeout` is cleanly mapped to `RecvOutcome::Timeout`).
3. Run `fido2-token -I /dev/hidrawX` twice, waiting >5 seconds between runs. Both calls must return immediately without hanging.
4. If `u2f_wait_incoming_timeout` ever blocks indefinitely or returns an unexpected error on hardware, see [`crates/baosk-usb/README.md`](../crates/baosk-usb/README.md) for the fallback dual-thread RX queue design.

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
| `xous-app-uf2` output exceeds 872 KiB (`APP_RRAM_LEN`) | Extra crates or unwind tables pushed RRAM footprint past `0xDA000` | Check `llvm-size` on the 3 ELFs; add `panic = "abort"` to `services/Cargo.toml` `[profile.release]` (~128 KiB saved), or migrate to an integrated `xous-core` build (`baosk-kg6`). |
| `usb.u2f_send` returns `AccessDenied` | Another Xous process already claimed the FIDO HID interface | Ensure stock `dabao-console` is not bundled in `apps.uf2` alongside `baosk-ctap-svc`. |
