---
type: guide
title: "Device Settings & Persistent Preference Store (`DevicePrefs`)"
description: "User guide and complete desktop-app developer specification for Dabaoski's power-cut-safe A/B RRAM Device Preference Store (slots 124/125), live captouch sensitivity tuning, blink cadence, and multi-codec serial wire protocol."
resource: "/docs/SETTINGS.md"
status: active
date: 2026-12-16
sources:
  - resource: "opencode://ses_d82e1c7bcffeKrGhIMlV8BmaGg"
    title: "Dabaoski naming migration and local link updates"
  - resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9"
    title: "Parent session commissioning the persistent A/B RRAM Device Preference Store, live captouch tuning, and desktop-app settings specification"
  - resource: "agy://58942c56-3351-440c-9efc-42a9efd1d757"
    title: "Implementation session building DevicePrefs, A/B RRAM codec, wire protocol support, live captouch tuning IPC, baosk-monitor prefs CLI, and docs/SETTINGS.md"
  - resource: "/crates/dabaoski-signal/src/prefs.rs"
    title: "32-byte A/B RRAM DevicePrefs layout, IEEE 802.3 CRC-32, bounds clamping, and PrefKey registry"
  - resource: "/crates/dabaoski-signal/src/lib.rs"
    title: "HostCmd, SignalEvent, AckKind, SignalLevel, and BlinkConfig protocol types"
  - resource: "/crates/dabaoski-signal/src/wire/postcard.rs"
    title: "Postcard+COBS binary wire framing and envelope types"
  - resource: "/crates/dabaoski-signal/src/wire/jsonl.rs"
    title: "Compact zero-alloc JSONL wire encoder and decoder"
  - resource: "/crates/dabaoski-signal/src/wire/kv.rs"
    title: "Symmetric key=value text wire encoder and decoder"
  - resource: "/crates/dabaoski-signal/src/wire/text_cmd.rs"
    title: "Shared ASCII command parser and encoder for JSONL and KV codecs"
  - resource: "/crates/dabaoski-presence/src/logic.rs"
    title: "Live CaptouchFilter threshold/debounce tuning and LedStateMachine dim support"
  - resource: "/crates/dabao-platform-ipc/src/ctl.rs"
    title: "Unprivileged TuningCmd::SetCaptouchConfig scalar Xous IPC contract"
  - resource: "/crates/dabaoski-store/src/layout.rs"
    title: "Dabao RRAM application slot map (BIO 0..123, FIDO2 128..1536 / 1536..9728, PIV 9728..17920)"
  - resource: "/services/dabao-ctl-svc/src/main.rs"
    title: "Option 3 persistent DevicePrefs owner over keystore slots 124/125 and live IPC push"
  - resource: "/services/dabaoski-presence-svc/src/hardware.rs"
    title: "Trusted UP hard security clamps (threshold 2..=200, debounce 1..=25) and live hardware apply"
  - resource: "/services/dabaoski-presence-svc/src/delegated.rs"
    title: "Isolated unprivileged tuning_sid callback bridge in Option 3 topology"
  - resource: "/services/dabaoski-presence-svc/src/signal.rs"
    title: "Classic 4-ELF DevicePrefs command handlers and A/B RRAM persistence"
  - resource: "/crates/dabaoski-monitor/src/main.rs"
    title: "Host CLI dabaoski-monitor prefs subcommand implementation"
---

# Device Settings & Persistent Preference Store (`DevicePrefs`)

`Dabaoski` includes a **power-cut-safe, persistent Device Preference Store** stored directly in Baochip Dabao's on-chip RRAM (`slots 124/125`). It lets you tune capacitive-touch sensitivity, touch debounce duration, blink cadence, boot serial telemetry verbosity, and LED dimming **live in RAM** before committing your chosen values to non-volatile RRAM.

---

## Part 1 — User Guide

### What You Can Customize on Dabao

| Setting | CLI / Wire Key | Default | Range | What It Controls |
|---------|----------------|---------|-------|------------------|
| **Touch sensitivity threshold** | `cap_threshold` | `5` | `2..=200` | Capacitive delta above baseline on bare `PB12` (or breadboard `PB1`) needed to register a finger touch. Lower = more sensitive; higher = firmer touch. |
| **Touch debounce duration** | `cap_debounce` | `3` (`60 ms`) | `1..=25` (`20..=500 ms`) | Consecutive 20 ms readings that must stay above `cap_threshold` before confirming User Presence (UP). |
| **Blink repeat count** | `blink_count` | `0` | `0..=255` | Blink cycles during a prompt (`0` = blink continuously while active; `1..=255` = fixed number of cycles). |
| **Blink ON time** | `blink_on_ms` | `200` ms | `20..=5000` ms | Duration the indicator stays illuminated in each blink cycle. |
| **Blink OFF time** | `blink_off_ms` | `300` ms | `20..=5000` ms | Duration the indicator stays off between blinks (independent of `blink_on_ms`). |
| **Boot telemetry level** | `boot_level` | `status` | `off`, `status`, `telemetry`, `tuning` | Default USB CDC-ACM serial verbosity applied automatically at boot (clamped to firmware's compiled `MAX_LEVEL`). |
| **LED dim mode** | `led_dim` | `false` | `false` / `true` | Scales WS2812 RGB LED output to ~20% brightness (applies to `bio-presence` RGB LEDs; bare Dabao has no onboard LED). |

### Live Preview vs. Saving to RRAM

`DevicePrefs` deliberately separates **live RAM experimentation** from **persistent RRAM commits**:

1. **Adjust freely (`prefs set` / dragging sliders):** Every update takes effect immediately in RAM and pushes live to the capacitive-touch sensor or indicator service with **zero RRAM writes**. You can test dozens of sensitivity thresholds or blink timings without touching non-volatile memory.
2. **Save when it feels right (`prefs save` / "Save to Device"):** Writes a single 32-byte CRC-32-protected record to the alternate A/B RRAM slot (`124` ↔ `125`) and increments the monotonic sequence counter (`seq`). Even if USB power is yanked mid-write, the previous slot remains intact and loads cleanly on next boot.
3. **Survives reboots, firmware updates, and FIDO2 `Reset`:** Because slots `124/125` sit outside `dabaoski-store`'s encrypted credential partition (`128..1536` stock / `1536..9728` `--keysize`), resetting FIDO2 credentials or flashing a new `apps.uf2` never wipes your touch sensitivity or blink preferences.
4. **Factory defaults (`prefs reset`):** Restores every preference to its factory default, applies it live immediately, and commits the reset record to the next A/B RRAM slot.

### Quick `dabaoski-monitor prefs` CLI Examples

```bash
# 1. Inspect current RAM and persisted preferences
dabaoski-monitor prefs

# 2. Live-tune captouch threshold and debounce in RAM (zero RRAM writes)
dabaoski-monitor prefs set cap_threshold 8
dabaoski-monitor prefs set cap_debounce 4

# 3. Customize asymmetric blink cadence (continuous, 120 ms ON / 400 ms OFF)
dabaoski-monitor prefs set blink_count 0
dabaoski-monitor prefs set blink_on_ms 120
dabaoski-monitor prefs set blink_off_ms 400

# 4. Change boot-time serial telemetry tier or dim WS2812 RGB LED
dabaoski-monitor prefs set boot_level telemetry
dabaoski-monitor prefs set led_dim true

# 5. Commit current RAM settings atomically to RRAM (slots 124/125)
dabaoski-monitor prefs save

# 6. Restore factory defaults (applies live + saves to RRAM)
dabaoski-monitor prefs reset
```

Typical output from `dabaoski-monitor prefs`:

```text
[PREFS]      cap_threshold=8 cap_debounce=4(80ms) blink=0x120/400ms boot_level=telemetry led_dim=true saved=true seq=2
```

### Safe Captouch Sensitivity Tuning Tips (Bare `PB12`)

1. Open a second terminal and enable live captouch streaming:
   ```bash
   dabaoski-monitor level tuning
   dabaoski-monitor watch
   ```
2. Watch the idle `delta` values while your hand is away from the board (typically `+0..+2`), then touch the SE-corner `PB12` pad (bridging lightly toward `GND` right beside it) and note the touched `delta` (typically `+8..+30` depending on enclosure or grounding).
3. Choose `cap_threshold` roughly **halfway** between idle peak noise and your lightest deliberate touch (never lower than `2`; firmware hard-clamps `2..=200`).
4. If brief electrostatic spikes cause false touches, raise `cap_debounce` from `3` (`60 ms`) to `4..=6` (`80..=120 ms`). If touch feels sluggish, lower it to `2` (`40 ms`).
5. Trigger a real FIDO2 touch prompt (e.g. `ssh-keygen -t ecdsa-sk` or `dabaoski-monitor wink` + FIDO2 test) to verify the feel, then run `dabaoski-monitor prefs save` and restore `dabaoski-monitor level status`.

---

## Part 2 — Desktop App Developer Technical Reference

This section specifies every byte, enum discriminant, wire frame, state transition, and security invariant needed to integrate `DevicePrefs` into the `Dabaoski` desktop application (or any third-party host client).

### 1. RRAM Slot Map & Non-Overlap Guarantee

Baochip Dabao exposes 32-byte application slots via `keystore::Keystore::{read_app_key, write_app_key}` (`services/keystore`). `DevicePrefs` occupies two slots (`124` and `125`) inside the 5-slot alignment gap between Dabao's BIO loader (`0..123`) and `dabaoski-store`'s 4 KiB-aligned start (`128`):

| Relative Slot Range | Size | Owner | Notes |
|---------------------|------|-------|-------|
| `0..123` | 3,936 B | Dabao BIO loader | `APP_BIO_CLK_INDEX`, `APP_BIO_PINS_INDEX`, `APP_BIO_CODE_VALID`, `APP_BIO_CODE_INDICES` |
| `123` | 32 B | Unused guard | Preserved untouched |
| **`124`** (`PREFS_SLOT_A`) | **32 B** | **`DevicePrefs` A** | First A/B double-buffered preference slot |
| **`125`** (`PREFS_SLOT_B`) | **32 B** | **`DevicePrefs` B** | Second A/B double-buffered preference slot |
| `126..128` | 64 B | Unused guard | Alignment padding to 4 KiB boundary (`128 × 32 B = 4,096 B`) |
| `128..1536` | 44 KiB | `dabaoski-store` (stock) | Stock `xous.uf2` encrypted FIDO2 credential store |
| `1536..9728` | 256 KiB | `dabaoski-store` (`--keysize`) | Extended FIDO2 store on `xous-core-keysize` (`9479ef27`) |
| `9728..17920` | 256 KiB | `dabaoski-piv` (`--keysize`) | Optional NIST SP 800-73 ECC PIV smartcard bank |

Because slots `124` and `125` fall strictly inside `0..1536` and outside `0..123` and `128..17920`, `DevicePrefs` works identically on both stock `44 KiB` `xous.uf2` and `--keysize` `256 KiB` firmware, and is untouched by `CTAP2 Reset`.

### 2. Fixed 32-Byte Little-Endian RRAM Record Layout

Defined in [`crates/dabaoski-signal/src/prefs.rs`](../crates/dabaoski-signal/src/prefs.rs) (`PREFS_RECORD_LEN = 32`):

| Byte Offset | Length | Type | Field | Encoding & Validation |
|-------------|--------|------|-------|-----------------------|
| `0..4` | 4 | `[u8; 4]` | `magic` | ASCII `b"BPRF"` (`0x42, 0x50, 0x52, 0x46`) |
| `4` | 1 | `u8` | `version` | Must equal `1` (`PREFS_VERSION`) |
| `5` | 1 | `u8` | `captouch_debounce_ticks` | Clamped `1..=25` on both encode and decode |
| `6..8` | 2 | `u16` LE | `captouch_threshold` | Clamped `2..=200` on both encode and decode |
| `8` | 1 | `u8` | `blink_count` | `0..=255` (`0` = continuous while active) |
| `9` | 1 | `u8` | `boot_signal_level` | `0=Off`, `1=Status`, `2=Telemetry`, `3=Tuning` (values `> 3` reject record) |
| `10..12` | 2 | `u16` LE | `blink_on_ms` | Clamped `20..=5000` on both encode and decode |
| `12..14` | 2 | `u16` LE | `blink_off_ms` | Clamped `20..=5000` on both encode and decode |
| `14` | 1 | `u8` | `flags` | Bit 0 (`0x01`): `led_dim`; bits `1..=7` reserved (`0`) |
| `15` | 1 | `u8` | `reserved` | `0` |
| `16..20` | 4 | `u32` LE | `seq` | Monotonic save counter, starts at `1` (`0` is invalid) |
| `20..28` | 8 | `[u8; 8]` | `reserved2` | `[0; 8]`, reserved for forward-compatible fields |
| `28..32` | 4 | `u32` LE | `crc32` | Standard IEEE 802.3 CRC-32 (reflected polynomial `0xEDB8_8320`, init `0xFFFF_FFFF`, final XOR `0xFFFF_FFFF`) over bytes `[0..28]` |

#### Atomic A/B Selection & Power-Cut Recovery

- **On boot (`load_ab_prefs`):** Both slots `124` (A) and `125` (B) are read and independently validated (`magic == "BPRF"`, `version == 1`, `crc32` match, `seq > 0`, valid `boot_signal_level`).
  - Both valid: slot with higher `seq` wins (tie favors A); `next_slot` targets the *other* slot.
  - Only one valid (e.g. uninitialized `0xFF` or torn power-cut write in the other slot): the valid slot wins; `next_slot` targets the invalid/torn slot.
  - Neither valid: falls back to `DevicePrefs::DEFAULT`, `seq = 0`, `next_slot = 124`.
- **On save (`next_write_slot`):** Always writes `seq + 1` into `next_slot` (`124` ↔ `125`) without modifying the currently active slot, then flips `next_slot` on success.

### 3. `PrefKey` Registry

| `PrefKey` ID | Rust Variant | Canonical Key Name | Accepted Text Aliases | Wire `value: u32` Encoding | Clamped Bounds | Default | Effect Timing |
|--------------|--------------|--------------------|-----------------------|----------------------------|----------------|---------|---------------|
| `0` | `CaptouchThreshold` | `cap_threshold` | `captouch_threshold`, `threshold`, `thr` | Unsigned integer (`u16`) | `2..=200` | `5` | **Live** (immediate hardware update) |
| `1` | `CaptouchDebounceTicks` | `cap_debounce` | `captouch_debounce_ticks`, `captouch_debounce`, `debounce` | Unsigned integer ticks (`u8`, 20 ms/tick) | `1..=25` | `3` (60 ms) | **Live** (immediate filter update) |
| `2` | `BlinkCount` | `blink_count` | — | Unsigned integer (`u8`, `0` = continuous) | `0..=255` | `0` | **Live** (indicator blink spec) |
| `3` | `BlinkOnMs` | `blink_on_ms` | — | Unsigned integer ms (`u16`) | `20..=5000` | `200` | **Live** (indicator blink spec) |
| `4` | `BlinkOffMs` | `blink_off_ms` | — | Unsigned integer ms (`u16`) | `20..=5000` | `300` | **Live** (indicator blink spec) |
| `5` | `BootSignalLevel` | `boot_level` | `boot_signal_level` | `0`=off, `1`=status, `2`=telemetry, `3`=tuning (values `> 3` -> `InvalidArgs`) | `0..=3` (clamped to `MAX_LEVEL` at boot) | `1` (`status`) | **Boot** (use `SetLevel` for live verbosity) |
| `6` | `LedDim` | `led_dim` | `dim` | `0`=false, `1`=true (values `> 1` -> `InvalidArgs`) | `0` or `1` | `0` (`false`) | **Live** on 4-ELF `bio-presence` WS2812; stored & persisted on all topologies |

### 4. Wire Protocol Reference

All preference commands and snapshots work identically across all three compile-time wire codecs (`wire-postcard`, `wire-jsonl`, `wire-kv`). Existing Postcard enum discriminants are **100% preserved** because all new variants are appended at the end of their enums.

#### 4.1 Postcard + COBS (`wire-postcard`, Default in Option 3 `opt3` / `opt3-pqc`)

Frames are `postcard` binary payloads COBS-encoded and terminated with a single `0x00` delimiter byte (`MAX_POSTCARD_FRAME_LEN = 128`). Host transmissions should prefix a leading `0x00` COBS resync byte on a freshly opened port (`encode_host_command_for_tx`).

- **Host -> Device envelope:** `PostcardHostFrame { seq: u16, cmd: HostCmd }`
- **Device -> Host envelope:** `PostcardDeviceFrame { uptime_ms: u32, event: SignalEvent }`

**Exact Postcard Enum Discriminants (LEB128 varint `u32`):**

| Enum | Index | Variant & Payload Fields (in exact serde field order) |
|------|-------|-------------------------------------------------------|
| `HostCmd` | `0..=8` | `0=Ping`, `1=GetStatus`, `2=GetLevel`, `3=SetLevel(SignalLevel)`, `4=GetBlink`, `5=SetBlink(BlinkConfig)`, `6=SampleCap`, `7=Reboot`, `8=Wink` |
| `HostCmd` | **`9`** | **`GetPrefs`** (unit) |
| `HostCmd` | **`10`** | **`SetPref { key: PrefKey, value: u32 }`** |
| `HostCmd` | **`11`** | **`SavePrefs`** (unit) |
| `HostCmd` | **`12`** | **`ResetPrefs`** (unit) |
| `SignalEvent` | `0..=14` | `0=BootReady`, `1=UpPrompt`, `2=UpConfirmed`, `3=UpDeclined`, `4=UpCancelled`, `5=Wink`, `6=Fault`, `7=StatusSnapshot`, `8=LevelInfo`, `9=BlinkInfo`, `10=Ack`, `11=Err`, `12=Pong`, `13=CapCalibrated`, `14=CapSample` |
| `SignalEvent` | **`15`** | **`PrefsSnapshot { prefs: DevicePrefs, persisted: bool, seq: u32 }`** |
| `PrefKey` | `0..=6` | `0=CaptouchThreshold`, `1=CaptouchDebounceTicks`, `2=BlinkCount`, `3=BlinkOnMs`, `4=BlinkOffMs`, `5=BootSignalLevel`, `6=LedDim` |
| `AckKind` | `0..=5` | `0=SetLevel`, `1=SetBlink`, `2=Reboot`, `3=Wink`, **`4=SavePrefs`**, **`5=ResetPrefs`** |
| `SignalLevel` | `0..=3` | `0=Off`, `1=Status`, `2=Telemetry`, `3=Tuning` |
| `CmdError` | `0..=5` | `0=UnknownCmd`, `1=InvalidArgs`, `2=LevelNotCompiled`, `3=RebootDisabled`, `4=DecodeError`, `5=Unavailable` |

**Exact `DevicePrefs` Postcard Field Order:**
1. `captouch_threshold: u16` (varint)
2. `captouch_debounce_ticks: u8` (1 byte)
3. `blink_count: u8` (1 byte)
4. `blink_on_ms: u16` (varint)
5. `blink_off_ms: u16` (varint)
6. `boot_signal_level: SignalLevel` (variant varint `0..=3`)
7. `led_dim: bool` (`0x00` or `0x01`)

**Concrete Postcard + COBS Wire Examples:**

| Operation | Unframed Postcard Hex | COBS-Framed Wire Hex (with trailing `0x00`) |
|-----------|-----------------------|---------------------------------------------|
| `HostCmd::GetPrefs` (`seq = 1`) | `01 09` | `03 01 09 00` |
| `HostCmd::SetPref { key: CaptouchThreshold(0), value: 8 }` (`seq = 2`) | `02 0a 00 08` | `03 02 0a 02 08 00` |
| `HostCmd::SavePrefs` (`seq = 3`) | `03 0b` | `03 03 0b 00` |
| `HostCmd::ResetPrefs` (`seq = 4`) | `04 0c` | `03 04 0c 00` |

> **Rust desktop apps:** Link `crates/dabaoski-signal` (`wire-postcard`) directly rather than hand-rolling Postcard encoders so wire framing stays compile-time synchronized with firmware.

#### 4.2 JSONL (`wire-jsonl`, `MAX_JSONL_FRAME_LEN = 256`)

Inbound host commands (`\n`-terminated ASCII):
```text
prefs
prefs set cap_threshold 8
prefs set cap_debounce 4
prefs set boot_level telemetry
prefs set led_dim true
prefs save
prefs reset
```

Outbound device reply (`PrefsSnapshot`):
```json
{"ev":"prefs","cap_threshold":8,"cap_debounce":4,"blink_count":0,"blink_on_ms":200,"blink_off_ms":300,"boot_level":"telemetry","led_dim":true,"saved":false,"seq":1,"t":45120}
```

#### 4.3 Symmetric KV (`wire-kv`, `MAX_KV_FRAME_LEN = 256`)

Inbound host commands (`\n`-terminated ASCII; also accepts concise forms above and `prefs set key=<k> val=<v>`):
```text
get prefs
prefs set cap_threshold=8
prefs set boot_level=telemetry
prefs save
prefs reset
```

Outbound device reply (`PrefsSnapshot`):
```text
ok prefs cap_threshold=8 cap_debounce=4 blink_count=0 blink_on_ms=200 blink_off_ms=300 boot_level=telemetry led_dim=1 saved=0 seq=1 t=45120
```

> **Note:** Both `SavePrefs` and `ResetPrefs` reply directly with `SignalEvent::PrefsSnapshot { prefs, persisted, seq }` (confirming the exact committed values, `persisted: true`, and incremented `seq` in one round-trip). If RRAM persistence is unavailable or fails, `SavePrefs` replies with `SignalEvent::Err { code: CmdError::Unavailable }`.

### 5. Desktop App UX & State Machine Guidelines

```mermaid
sequenceDiagram
    participant UI as Desktop App UI
    participant Bus as Serial Transport
    participant Ctl as dabao-ctl-svc
    participant Pres as dabaoski-presence-svc
    participant RRAM as Keystore RRAM (124/125)

    UI->>Bus: Connect / BootReady -> GetPrefs
    Bus->>Ctl: HostCmd::GetPrefs
    Ctl-->>UI: PrefsSnapshot(persisted=true, seq=N)

    Note over UI: User drags captouch slider (debounce 50-100 ms)
    UI->>Bus: HostCmd::SetPref(CaptouchThreshold, 8)
    Bus->>Ctl: SetPref (RAM only, 0 RRAM writes)
    Ctl->>Pres: TuningCmd::SetCaptouchConfig(8, deb)
    Ctl-->>UI: PrefsSnapshot(thr=8, persisted=false, seq=N)
    Note over UI: Sync controls to echoed values; enable "Save to Device"

    Note over UI: User clicks "Save to Device"
    UI->>Bus: HostCmd::SavePrefs
    Bus->>Ctl: SavePrefs
    Ctl->>RRAM: write_app_key(next_slot, seq=N+1, crc32)
    Ctl-->>UI: PrefsSnapshot(thr=8, persisted=true, seq=N+1)
    Note over UI: Clear dirty badge; display Saved (rev N+1)
```

Follow these five state-machine rules in the desktop app:

1. **Debounce live slider drags (`50–100 ms`):** While the user drags a slider (e.g. `cap_threshold`, `blink_on_ms`, `blink_off_ms`), coalesce rapid pointer ticks into a single `SetPref` every 50–100 ms plus a trailing send on release. Because `SetPref` only updates RAM and pushes one 4-word scalar IPC, there is zero RRAM wear.
2. **Drive dirty state strictly from `persisted`:** Enable the **"Save to Device"** button and dirty indicator whenever `PrefsSnapshot.persisted == false`. Clear them only when `SavePrefs` or `ResetPrefs` returns `PrefsSnapshot { persisted: true, seq }` with the updated values.
3. **Always adopt clamped echoes:** Never assume the device accepted an out-of-range value verbatim. Whenever `PrefsSnapshot` arrives, update local UI state from the returned `DevicePrefs` fields (e.g., sending `cap_threshold = 1` returns `2`; sending `blink_on_ms = 5` returns `20`). If a field is actively being dragged by the user, hold visual snap-back until pointer release or show the clamped value cleanly.
4. **Re-sync on reconnect and `BootReady`:** Whenever the USB serial port reconnects or emits `SignalEvent::BootReady`, issue `HostCmd::GetPrefs` immediately to hydrate UI controls from the device's authoritative boot state and clear any stale pre-disconnect dirty flags.
5. **Keep `boot_level` distinct from live telemetry level:** Changing `boot_level` via `SetPref(BootSignalLevel, ...)` configures what level the device starts with *after reboot* — it does **not** interrupt an active `level tuning` captouch graph session. Use `HostCmd::SetLevel(...)` to toggle live tuning streaming while the Settings / Captouch Tuning panel is open.

### 6. Security Boundary & Trust Architecture

Physical User Presence (UP) is a critical FIDO2 security invariant: an untrusted USB host must **never** be able to turn touch sensitivity down to `0` or `1` (where baseline noise would auto-confirm UP without a finger).

`Dabaoski` enforces defense-in-depth across three layers:

1. **Protocol & RRAM codec (`crates/dabaoski-signal/src/prefs.rs`):** `DevicePrefs::apply_pref`, `encode_prefs_record`, and `decode_prefs_record` all clamp `captouch_threshold` into `2..=200` and `captouch_debounce_ticks` into `1..=25`. Even a forged valid-CRC RRAM slot containing `0` is clamped on load.
2. **Process isolation (`dabao-ctl-svc` vs. `dabaoski-presence-svc`):** In Option 3 (`opt3` / `opt3-pqc`), `dabao-ctl-svc` owns USB serial parsing and RRAM slots `124/125`, while `dabaoski-presence-svc` owns the physical BIO captouch hardware and `"_baosk user presence_"` (`max_conns = Some(1)`, exclusively for `dabaoski-ctap-svc`). `dabao-ctl-svc` holds **only** an unprivileged `tuning_sid` callback whose bridge thread (`services/dabaoski-presence-svc/src/delegated.rs`) accepts strictly `TuningCmd::{SetTuningStream, SampleCapNow, SetCaptouchConfig}` — it has no opcode to forge `PresenceOutcome::Confirmed`, arm checks, or bypass debounce.
3. **Trusted UP hard clamps (`services/dabaoski-presence-svc/src/hardware.rs`):** Both the `tuning_sid` bridge and `hardware::set_captouch_config` independently enforce `clamp_captouch_config`:
   - `threshold.clamp(2, 200)` — `0` and `1` are physically unreachable inside `dabaoski-presence-svc`.
   - `debounce_ticks.clamp(1, 25)` — `0` is physically unreachable; at least one full 20 ms tick is always required.
   - Live updates never reset `CaptouchFilter`'s calibrated baseline or `DebounceFilter`'s `awaiting_release` pre-held finger guard.

### 7. Measured RV32IMAC C3 Footprint (`opt3-pqc` & 4-ELF)

Measured with `scripts/build_services.sh --profile c3` (`opt-level = "z"`, LTO, `-Z build-std=std,panic_abort`, `-Z panic-immediate-abort`):

| Service & Topology | `text` | `data` | `bss` | Total (`dec`) | Delta vs. Pre-`DevicePrefs` Baseline |
|--------------------|--------|--------|-------|---------------|--------------------------------------|
| `dabao-ctl-svc` (`opt3-pqc`: postcard + RX + tuning + reboot + A/B `keystore`) | `31,658 B` | `472 B` | `88 B` | `32,218 B` (`31.5 KiB`) | `+5,718 B` (`+5.6 KiB`) |
| `dabaoski-presence-svc` (`opt3-pqc`: `PB12` + `delegated-tuning`, 0 `keystore`) | `47,416 B` | `472 B` | `80 B` | `47,968 B` (`46.8 KiB`) | `+404 B` (`+0.4 KiB`) |
| `dabaoski-presence-svc` (`4elf`: `PB12` + `signal-serial-rx` + `signal-serial-tuning` + postcard + A/B `keystore`) | `57,412 B` | `472 B` | `88 B` | `57,972 B` (`56.6 KiB`) | — |

