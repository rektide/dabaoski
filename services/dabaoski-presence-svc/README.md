# `dabaoski-presence-svc` — Xous User Presence & LED Wink Service

`dabaoski-presence-svc` owns physical user-presence confirmation and visual feedback on Baochip Dabao in an isolated Xous process:
- **Server (`src/main.rs`):** Registers `"_baosk user presence_"` with `xous-names` (`max_conns = Some(1)`), serves `PresenceOpcode::{BeginCheck, Poll, EndCheck, SetWink, RegisterListener}`, and runs a lightweight native-Xous hardware monitor thread (`xous::create_thread_1`) that sleeps completely idle when inactive and ticks at 20 ms (`ticktimer`) only while a presence check, wink, or confirmation/decline LED flash is active.
- **Hardware Backends (`src/hardware.rs`):** Four selectable hardware modes via Cargo features plus fine-tuning subfeatures.
- **Client (`src/lib.rs`):** `PresenceClient`, implementing `dabaoski_presence::PresenceProvider` plus `register_listener(sid)` over lightweight scalar Xous IPC.

## Hardware Modes & Feature Precedence

Select the backend via Cargo features on `dabaoski-presence-svc`. Precedence (highest to lowest) is resolved cleanly at compile time so opt-in flags override `board-dabao`'s default without Cargo feature conflicts:

```text
dev-auto-presence  >  gpio-presence  >  bio-presence  >  bare-presence (default on board-dabao)  >  PendingHardware (fallback)
```

| Mode | Feature Flag(s) | Input | Visual Indicator | Notes |
| --- | --- | --- | --- | --- |
| **1. Bare Dabao Captouch (Default on Dabao)** | `board-dabao` (enables `bare-presence`) | BIO Capacitive Touch on SE corner `PB12` / `BIO[12]` (`bio-lib/captouch`) | None (bare Dabao has no onboard LED) | Zero external parts: `PB12` sits directly above `GND` on the SE corner; touching `PB12`+`GND` gives a strong RC rise-time delta and ESD ground path. Does not link `ws2812` or claim `PB5`. |
| **2. Breadboard BIO + WS2812 (Takeover)** | `board-dabao,bio-presence` (or `bio-presence`) | BIO Capacitive Touch on `PB1` / `BIO[1]` (`bio-lib/captouch`) | BIO WS2812B RGB LED on `PB5` / `BIO[5]` (`bio-lib/ws2812`) | Overrides `bare-presence`; calibrates baseline on boot, 60 ms debounce, pre-held finger release guard, slow idle baseline drift tracking. |
| **3. Plain GPIO (Takeover)** | `board-dabao,gpio-presence` (or standalone `gpio-presence`) | Plain GPIO tactile button on `PB1` (`bao1x-api::IoxHal`) | Plain GPIO LED on `PB5` (`bao1x-api::IoxHal`) | Overrides `bio-presence` and `bare-presence`; LTO strips 100% of `bio-lib` symbols (0 bytes linked). |
| **4. Dev Auto-Presence (Bring-up)** | `board-dabao,dev-auto-presence` (or `dev-auto-presence`) | Auto-confirms after 40 ms (`2 × 20 ms` ticks) | None | **OFF by default — NEVER ship in production.** Logs `SECURITY WARNING: dev-auto-presence enabled — all UP checks auto-confirm!` at startup. |
| **5. Host/Sim Fallback** | `--no-default-features` | None (`PendingHardware`) | None | Fail-safe stub; never spoofs physical user presence. |

### Subfeature Tweaks

- **Captouch / BIO subfeatures:**
  - `captouch-sensitive` (`bare-presence` and `bio-presence`): Lowers capacitive touch delta threshold from `5` to `2` counts for thicker enclosures, lighter touches, or gloved fingers.
  - `led-dim` (`bio-presence` only): Scales WS2812 RGB channels down (~20% brightness, min `1` for non-zero channels) for desk comfort.
- **GPIO subfeatures (`gpio-presence`):**
  - `gpio-active-high`: Button wired active-high (disables internal pull-up; default is active-low to GND with internal pull-up enabled).
  - `gpio-led-active-low`: LED wired active-low / current-sinking (default is active-high sourcing).

## Dabao Default Pinout

Because a bare Dabao has **no onboard LED and no user-readable onboard buttons** (`RESET` is hardwired to `RUN` and `PROG` drives the USB mux / bootloader entry), `bare-presence` uses the SE-corner `PB12` pad directly above `GND`. External breadboard/carrier modes (`bio-presence` and `gpio-presence`) share `PB1` and `PB5` (matching stock `apps-dabao/dabao-console` defaults and avoiding `PB13`/`PB14` console UART2 and `PC13` USB SE0 switch):

| Signal | Port / Pin | BIO Bit | Mode & Role |
| --- | --- | --- | --- |
| **Bare-Board Touch (Default)** | `PB12` | `BIO[12]` | `bare-presence`: SE-corner capacitive touch pad directly above `GND` (`Captouch`, `IoConfigMode::Overwrite`, FIFO3; no LED) |
| **External UP Input** | `PB1` | `BIO[1]` | `bio-presence`: external capacitive touch pad (`Captouch`, FIFO3) / `gpio-presence`: tactile button (`IoxDir::Input`, Schmitt trigger ON, internal pull-up ON unless `gpio-active-high`) |
| **External Status / Wink LED** | `PB5` | `BIO[5]` | `bio-presence`: WS2812B RGB LED data (`Ws2812`, `IoConfigMode::SetOnly`, FIFO1/FIFO2) / `gpio-presence`: single-color LED (`IoxDir::Output`, 4 mA drive, slow slew; active-high unless `gpio-led-active-low`) |

## LED Color Codes & Blink Patterns

Visual priority order (for `bio-presence` and `gpio-presence`; `bare-presence` has no onboard LED): **`Confirmed` / `Declined` flash > `Wink` > `UpPrompt` > `Idle`**.

| State | WS2812 RGB (`bio-presence`, normal / `led-dim`) | Plain GPIO LED (`gpio-presence`) |
| --- | --- | --- |
| **Idle** | Off `(0, 0, 0)` | Off |
| **UP Prompt** (`BeginCheck`) | Pulsing blue `(0, 0, 8..=58)` / `(0, 0, 1..=11)`, 1.0 s cycle | Medium blink (240 ms on / 240 ms off) |
| **`CTAPHID_WINK`** (`SetWink(true)`) | Alternating white `(64, 64, 64)` / cyan `(0, 56, 64)` (1.2 s on / ~0.75 s off) | Wink flash (1.2 s on / ~0.75 s off) |
| **Confirmed** (`PresenceOutcome::Confirmed`) | Solid green `(0, 64, 0)` / `(0, 12, 0)` for 500 ms | Solid ON for 500 ms |
| **Declined / Error** (`PresenceOutcome::Declined`) | Solid red `(64, 0, 0)` / `(12, 0, 0)` for 500 ms | Rapid flash (40 ms on / 40 ms off) for 500 ms |

## Cross-Compiling for Dabao (`riscv32imac-unknown-xous-elf`)

```bash
# 1. Default bare-board SE-corner BIO captouch on PB12, no LED (optionally add ,captouch-sensitive)
cargo +1.100.1 build --manifest-path services/Cargo.toml -p dabaoski-presence-svc \
  --release --target riscv32imac-unknown-xous-elf --features board-dabao

# 2. Breadboard BIO captouch (PB1) + WS2812 RGB LED (PB5) (optionally add ,led-dim,captouch-sensitive)
cargo +1.100.1 build --manifest-path services/Cargo.toml -p dabaoski-presence-svc \
  --release --target riscv32imac-unknown-xous-elf --features board-dabao,bio-presence

# 3. Plain GPIO button (PB1) + LED (PB5) takeover (optionally add ,gpio-active-high,gpio-led-active-low)
cargo +1.100.1 build --manifest-path services/Cargo.toml -p dabaoski-presence-svc \
  --release --target riscv32imac-unknown-xous-elf --features board-dabao,gpio-presence

# 4. Day-1 USB CTAP2 bring-up only (NEVER for production!)
cargo +1.100.1 build --manifest-path services/Cargo.toml -p dabaoski-presence-svc \
  --release --target riscv32imac-unknown-xous-elf --features board-dabao,dev-auto-presence
```

## Measured RV32IMAC Sizes (`rustc 1.100.1`, `opt-level = "z"`, `lto = true`, `cgu = 1`)

Using native `xous::create_thread_1` instead of `std::thread::spawn` avoids ~38 KiB of `std::env`/`HashMap` overhead:

| `dabaoski-presence-svc` Mode | `panic = "unwind"` (`size` `text` / total `dec`) | `panic = "abort"` (`size` `text` / total `dec`) | Linked Backend Symbols (`llvm-nm`) |
| --- | ---: | ---: | --- |
| **`board-dabao` (`bare-presence`, default)** | 151,002 B / **151,694 B** (~148.1 KiB) | 118,828 B / **119,448 B** (~116.6 KiB) | `bio_lib::captouch` (5), `ws2812` (0), `dabaoski_signal` (0), `usb_bao1x` (0), `postcard` (0) |
| **`board-dabao,bio-presence`** | 152,222 B / **152,914 B** (~149.3 KiB) | 118,416 B / **119,036 B** (~116.2 KiB) | `bio_lib` (`captouch` + `ws2812`), `IoxHal` (0), `AutoAcceptHardware` (0) |
| **`board-dabao,gpio-presence`** | 110,806 B / **111,498 B** (~108.9 KiB) | 94,892 B / **95,512 B** (~93.3 KiB) | `bio_lib` (0), `IoxHal` (1), `AutoAcceptHardware` (0) |
| **`board-dabao,dev-auto-presence`** | 104,570 B / **105,262 B** (~102.8 KiB) | 89,466 B / **90,086 B** (~88.0 KiB) | `bio_lib` (0), `IoxHal` (0), `AutoAcceptHardware` (1) |
| **`--no-default-features` (`PendingHardware`)** | 103,458 B / **104,150 B** (~101.7 KiB) | — | — |

## Opt-In USB CDC-ACM Serial Signalling, Tuning & Control (`dabaoski-signal`)

All serial signalling features are **OFF by default** (0 bytes / 0 symbols from `dabaoski_signal`, `usb_bao1x`, and `postcard` linked in baseline builds).

- **Tiered compile-time ceilings:**
  - `signal-serial-status`: Virtual-LED status events (`BootReady`, `UpPrompt`, `UpConfirmed`, `UpDeclined`, `UpCancelled`, `Wink`, `Fault`) via non-blocking `usb-bao1x::serial_send_nb`.
  - `signal-serial-telemetry`: Extends `signal-serial-status` with operational non-PII snapshots (`StatusSnapshot`, `LevelInfo`, `BlinkInfo`, `Ack`, `Err`, `Pong`).
  - `signal-serial-tuning`: Extends `signal-serial-telemetry` with boot-time captouch calibration (`CapCalibrated`) and live `CapSample` streaming (100 ms during active checks, 250 ms while idle once the host enables `level tuning`, or on-demand via `SampleCap`). Runtime level initializes to `Status.min(MAX_LEVEL)` so boot never floods idle `CapSample` frames.
- **Compile-time wire encodings** (`WireCodec` + shared `FrameAccumulator`, precedence: `signal-wire-postcard` > `signal-wire-kv` > `signal-wire-jsonl`, defaulting to `jsonl` whenever any `signal-serial-*` is enabled):
  - `signal-wire-jsonl` (`JsonlCodec`): Zero-alloc stack-formatted compact JSONL outbound, concise/KV text commands inbound.
  - `signal-wire-kv` (`KvCodec`): Symmetric bidirectional `verb [name] key=val` text protocol.
  - `signal-wire-postcard` (`PostcardCodec`): Compact binary `postcard` + COBS (`0x00`-delimited) framing.
- **Opt-in RX & reboot:**
  - `signal-serial-rx`: Spawns a lightweight `xous::create_thread_1` serial RX command thread (`ping`, `status`, `cap`, `level`, `blink`, `wink`, `reboot`) backed by `usb.serial_wait_binary()` + `FrameAccumulator::for_codec::<ActiveCodec>()` across all three codecs (avoiding `usb-bao1x` `from_utf8_lossy` corruption and silently ignoring empty/whitespace/`0x00` resync frames). Updates `MonitorBlinkConfig` dynamically via `HwCmd::SetBlinkConfig` and triggers finite wink/Scroll-Lock test bursts via `HwCmd::TriggerWinkBurst`.
  - `signal-serial-reboot`: Explicitly authorizes host-initiated reboot via `_Suspend/resume manager_` (`RebootRequest = 7`, `RebootSocConfirm = 8` after 50 ms).
- **Opt-in Keyboard HID Scroll Lock Virtual-LED (`signal-scroll-lock`):**
  - Completely **OFF by default** (`0 B` / `0` `scroll_lock` or `usb_bao1x` symbols when disabled) and orthogonal to both presence input modes (`bare-presence`, `bio-presence`, `gpio-presence`, `dev-auto-presence`) and `signal-serial-*`.
  - Driven by `dabaoski_presence::ScrollLockBlinker` (20 ms integer tick accumulator, independent `on_ms`/`off_ms` clamped to `20..=5000` ms, finite `count > 0` or continuous `count == 0`, live reconfiguration via `HwCmd::SetBlinkConfig`, `Confirmed`/`Declined` pulses, and automatic restoration of the host's initial Scroll Lock LED state captured via `usb.get_led_state().scroll_lock`).
  - **Upstream `UP-10` Warning:** Stock `xous-core@ce9a96e16` `usb-bao1x` `Opcode::SendKeyCode` mis-maps raw HID usage IDs through ASCII keymap tables (causing `UsbKeyCode::ScrollLock = 0x47` to type `'g'`/`'u'`). See [`docs/UPSTREAM_ISSUES.md`](../../docs/UPSTREAM_ISSUES.md) (`UP-10`) for the 3-line upstream fix (`Keyboard::from(code as u8)`). On stock `xous.uf2`, use `dabaoski-monitor watch --scroll-lock` over `signal-serial-status` to drive Linux `/sys/class/leds/*::scrolllock/brightness` LEDs directly with the same `ScrollLockBlinker` engine.

### Measured Serial & Scroll Lock RV32IMAC Size Matrix (`panic = "abort"`, `rustc 1.100.1`, `opt-level = "z"`, `lto = true`, `cgu = 1`)

| `dabaoski-presence-svc` Feature Set | `text` | Total `dec` | Delta vs `board-dabao` | Linked Symbols (`llvm-nm -C`) |
| --- | ---: | ---: | ---: | --- |
| **`board-dabao`** (baseline, all serial & Scroll Lock OFF) | 118,828 B | **119,448 B** (~116.6 KiB) | **0 B** | `scroll_lock=0`, `dabaoski_signal=0`, `usb_bao1x=0`, `postcard=0`, `cobs=0` |
| **`board-dabao,signal-scroll-lock`** (bare `PB12` + Scroll Lock only, no serial) | 121,844 B | **122,464 B** (~119.6 KiB) | **+3,016 B (+2.95 KiB)** | `scroll_lock=8`, `usb_bao1x=1`, `dabaoski_signal=0`, `postcard=0`, `cobs=0` |
| **`board-dabao,gpio-presence,signal-scroll-lock`** (GPIO + Scroll Lock, no serial) | 99,714 B | **100,334 B** (~98.0 KiB) | *(+4,822 B vs `gpio-presence`)* | `scroll_lock=8`, `usb_bao1x=1`, `dabaoski_signal=0`, `postcard=0`, `cobs=0` |
| **`board-dabao,signal-serial-status`** (JSONL TX-only) | 123,446 B | **124,074 B** (~121.2 KiB) | **+4,626 B (+4.52 KiB)** | `dabaoski_signal=6`, `usb_bao1x=3`, `postcard=0`, `cobs=0` |
| **`board-dabao,signal-serial-tuning,signal-wire-jsonl,signal-serial-rx`** (JSONL + RX) | 133,688 B | **134,308 B** (~131.2 KiB) | **+14,860 B (+14.51 KiB)** | `dabaoski_signal=10`, `usb_bao1x=5`, `postcard=0`, `cobs=0` |
| **`board-dabao,signal-serial-status,signal-wire-kv`** (KV TX-only) | 123,382 B | **124,010 B** (~121.1 KiB) | **+4,562 B (+4.45 KiB)** | `dabaoski_signal=6`, `usb_bao1x=3`, `postcard=0`, `cobs=0` |
| **`board-dabao,signal-serial-tuning,signal-wire-kv,signal-serial-rx`** (KV + RX) | 133,456 B | **134,076 B** (~130.9 KiB) | **+14,628 B (+14.29 KiB)** | `dabaoski_signal=10`, `usb_bao1x=5`, `postcard=0`, `cobs=0` |
| **`board-dabao,signal-serial-status,signal-wire-postcard`** (Postcard+COBS TX-only) | 124,902 B | **125,530 B** (~122.6 KiB) | **+6,082 B (+5.94 KiB)** | `dabaoski_signal=3`, `usb_bao1x=3`, `postcard=9`, `cobs=1` |
| **`board-dabao,signal-serial-tuning,signal-wire-postcard,signal-serial-rx`** (Postcard+COBS + RX + `wink`) | 130,394 B | **131,014 B** (~127.9 KiB) | **+11,566 B (+11.29 KiB)** | `scroll_lock=0`, `dabaoski_signal=3`, `usb_bao1x=5`, `postcard=12`, `cobs=1` |
| **`board-dabao,signal-serial-tuning,signal-wire-postcard,signal-serial-rx,signal-scroll-lock`** (Full Tuning/RX + Scroll Lock) | 132,334 B | **132,954 B** (~129.8 KiB) | **+13,506 B (+13.19 KiB)** *(+2,194 B marginal)* | `scroll_lock=8`, `dabaoski_signal=3`, `usb_bao1x=5`, `postcard=12` |

See [`crates/dabaoski-signal/README.md`](../../crates/dabaoski-signal/README.md) for the wire protocol specification, [`crates/dabaoski-monitor/README.md`](../../crates/dabaoski-monitor/README.md) for the host CLI monitor/tuner, and [`crates/dabaoski-presence/README.md`](../../crates/dabaoski-presence/README.md) for the host-testable filter/LED logic and OpenSK keepalive/cancel coordination.
