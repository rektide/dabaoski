# `baosk-presence-svc` — Xous User Presence & LED Wink Service

`baosk-presence-svc` owns physical user-presence confirmation and visual feedback on Baochip Dabao in an isolated Xous process:
- **Server (`src/main.rs`):** Registers `"_baosk user presence_"` with `xous-names` (`max_conns = Some(1)`), serves `PresenceOpcode::{BeginCheck, Poll, EndCheck, SetWink, RegisterListener}`, and runs a lightweight native-Xous hardware monitor thread (`xous::create_thread_1`) that sleeps completely idle when inactive and ticks at 20 ms (`ticktimer`) only while a presence check, wink, or confirmation/decline LED flash is active.
- **Hardware Backends (`src/hardware.rs`):** Four selectable hardware modes via Cargo features plus fine-tuning subfeatures.
- **Client (`src/lib.rs`):** `PresenceClient`, implementing `baosk_presence::PresenceProvider` plus `register_listener(sid)` over lightweight scalar Xous IPC.

## Hardware Modes & Feature Precedence

Select the backend via Cargo features on `baosk-presence-svc`. Precedence (highest to lowest) is resolved cleanly at compile time so opt-in flags override `board-dabao`'s default without Cargo feature conflicts:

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
| **`CTAPHID_WINK`** (`SetWink(true)`) | Flashing white `(64, 64, 64)` / cyan `(0, 56, 64)` every 80 ms | Fast wink flash (80 ms on / 80 ms off) |
| **Confirmed** (`PresenceOutcome::Confirmed`) | Solid green `(0, 64, 0)` / `(0, 12, 0)` for 500 ms | Solid ON for 500 ms |
| **Declined / Error** (`PresenceOutcome::Declined`) | Solid red `(64, 0, 0)` / `(12, 0, 0)` for 500 ms | Rapid flash (40 ms on / 40 ms off) for 500 ms |

## Cross-Compiling for Dabao (`riscv32imac-unknown-xous-elf`)

```bash
# 1. Default bare-board SE-corner BIO captouch on PB12, no LED (optionally add ,captouch-sensitive)
cargo +1.100.1 build --manifest-path services/Cargo.toml -p baosk-presence-svc \
  --release --target riscv32imac-unknown-xous-elf --features board-dabao

# 2. Breadboard BIO captouch (PB1) + WS2812 RGB LED (PB5) (optionally add ,led-dim,captouch-sensitive)
cargo +1.100.1 build --manifest-path services/Cargo.toml -p baosk-presence-svc \
  --release --target riscv32imac-unknown-xous-elf --features board-dabao,bio-presence

# 3. Plain GPIO button (PB1) + LED (PB5) takeover (optionally add ,gpio-active-high,gpio-led-active-low)
cargo +1.100.1 build --manifest-path services/Cargo.toml -p baosk-presence-svc \
  --release --target riscv32imac-unknown-xous-elf --features board-dabao,gpio-presence

# 4. Day-1 USB CTAP2 bring-up only (NEVER for production!)
cargo +1.100.1 build --manifest-path services/Cargo.toml -p baosk-presence-svc \
  --release --target riscv32imac-unknown-xous-elf --features board-dabao,dev-auto-presence
```

## Measured RV32IMAC Sizes (`rustc 1.100.1`, `opt-level = "z"`, `lto = true`, `cgu = 1`)

Using native `xous::create_thread_1` instead of `std::thread::spawn` avoids ~38 KiB of `std::env`/`HashMap` overhead:

| `baosk-presence-svc` Mode | `panic = "unwind"` (`size` `text` / total `dec`) | `panic = "abort"` (`size` `text` / total `dec`) | Linked Backend Symbols (`llvm-nm`) |
| --- | ---: | ---: | --- |
| **`board-dabao` (`bare-presence`, default)** | 151,002 B / **151,694 B** (~148.1 KiB) | 118,790 B / **119,410 B** (~116.6 KiB) | `bio_lib::captouch` (5), `ws2812` (0), `IoxHal` (0), `AutoAcceptHardware` (0) |
| **`board-dabao,bio-presence`** | 152,222 B / **152,914 B** (~149.3 KiB) | 118,416 B / **119,036 B** (~116.2 KiB) | `bio_lib` (`captouch` + `ws2812`), `IoxHal` (0), `AutoAcceptHardware` (0) |
| **`board-dabao,gpio-presence`** | 110,806 B / **111,498 B** (~108.9 KiB) | 94,892 B / **95,512 B** (~93.3 KiB) | `bio_lib` (0), `IoxHal` (1), `AutoAcceptHardware` (0) |
| **`board-dabao,dev-auto-presence`** | 104,570 B / **105,262 B** (~102.8 KiB) | 89,466 B / **90,086 B** (~88.0 KiB) | `bio_lib` (0), `IoxHal` (0), `AutoAcceptHardware` (1) |
| **`--no-default-features` (`PendingHardware`)** | 103,458 B / **104,150 B** (~101.7 KiB) | — | — |

See [`crates/baosk-presence/README.md`](../../crates/baosk-presence/README.md) for the host-testable filter/LED logic and OpenSK keepalive/cancel coordination.
