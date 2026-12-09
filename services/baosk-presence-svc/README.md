# `baosk-presence-svc` — Xous User Presence & LED Wink Service

`baosk-presence-svc` owns physical user-presence confirmation and visual feedback on Baochip Dabao in an isolated Xous process:
- **Server (`src/main.rs`):** Registers `"_baosk user presence_"` with `xous-names` (`max_conns = Some(1)`), serves `PresenceOpcode::{BeginCheck, Poll, EndCheck, SetWink, RegisterListener}`, and runs a lightweight native-Xous hardware monitor thread (`xous::create_thread_1`) that sleeps completely idle when inactive and ticks at 20 ms (`ticktimer`) only while a presence check, wink, or confirmation/decline LED flash is active.
- **Hardware Backends (`src/hardware.rs`):** Three selectable hardware modes via Cargo features plus fine-tuning subfeatures.
- **Client (`src/lib.rs`):** `PresenceClient`, implementing `baosk_presence::PresenceProvider` plus `register_listener(sid)` over lightweight scalar Xous IPC.

## Hardware Modes & Feature Precedence

Select the backend via Cargo features on `baosk-presence-svc`. Precedence (highest to lowest) is resolved cleanly at compile time so opt-in flags override `board-dabao`'s default without Cargo feature conflicts:

```text
dev-auto-presence  >  gpio-presence  >  bio-presence (default on board-dabao)  >  PendingHardware (fallback)
```

| Mode | Feature Flag(s) | Input | Visual Indicator | Notes |
| --- | --- | --- | --- | --- |
| **1. BIO (Default on Dabao)** | `board-dabao` (enables `bio-presence`) | BIO Capacitive Touch (`bio-lib/captouch`) | BIO WS2812B RGB LED (`bio-lib/ws2812`) | Calibrates baseline on boot, 60 ms debounce, pre-held finger release guard, slow idle baseline drift tracking. |
| **2. Plain GPIO (Takeover)** | `board-dabao,gpio-presence` (or standalone `gpio-presence`) | Plain GPIO tactile button (`bao1x-api::IoxHal`) | Plain GPIO LED (`bao1x-api::IoxHal`) | Overrides `bio-presence`; LTO strips 100% of `bio-lib` symbols (0 bytes linked). |
| **3. Dev Auto-Presence (Bring-up)** | `board-dabao,dev-auto-presence` (or `dev-auto-presence`) | Auto-confirms after 40 ms (`2 × 20 ms` ticks) | None | **OFF by default — NEVER ship in production.** Logs `SECURITY WARNING: dev-auto-presence enabled — all UP checks auto-confirm!` at startup. |
| **4. Host/Sim Fallback** | `--no-default-features` | None (`PendingHardware`) | None | Fail-safe stub; never spoofs physical user presence. |

### Subfeature Tweaks

- **BIO subfeatures (`bio-presence`):**
  - `led-dim`: Scales WS2812 RGB channels down (~20% brightness, min `1` for non-zero channels) for desk comfort.
  - `captouch-sensitive`: Lowers capacitive touch delta threshold from `5` to `2` counts for thick enclosures or gloved fingers.
- **GPIO subfeatures (`gpio-presence`):**
  - `gpio-active-high`: Button wired active-high (disables internal pull-up; default is active-low to GND with internal pull-up enabled).
  - `gpio-led-active-low`: LED wired active-low / current-sinking (default is active-high sourcing).

## Dabao Default Pinout

Both `bio-presence` and `gpio-presence` use the **same two Dabao header pins** (matching stock `apps-dabao/dabao-console` defaults and avoiding `PB13`/`PB14` console UART2, `PB11`/`PB12` I2C0, and `PC13` USB SE0 / boot switch):

| Signal | Port / Pin | BIO Bit | `bio-presence` Role | `gpio-presence` Role |
| --- | --- | --- | --- | --- |
| **User Presence Input** | `PB1` | `BIO[1]` | Capacitive touch pad (`Captouch`, `IoConfigMode::Overwrite`, FIFO3) | Tactile button (`IoxDir::Input`, Schmitt trigger ON, internal pull-up ON unless `gpio-active-high`) |
| **Status / Wink LED** | `PB5` | `BIO[5]` | WS2812B RGB LED data (`Ws2812`, `IoConfigMode::SetOnly`, FIFO1/FIFO2) | Single-color LED (`IoxDir::Output`, 4 mA drive, slow slew; active-high unless `gpio-led-active-low`) |

## LED Color Codes & Blink Patterns

Visual priority order: **`Confirmed` / `Declined` flash > `Wink` > `UpPrompt` > `Idle`**.

| State | WS2812 RGB (`bio-presence`, normal / `led-dim`) | Plain GPIO LED (`gpio-presence`) |
| --- | --- | --- |
| **Idle** | Off `(0, 0, 0)` | Off |
| **UP Prompt** (`BeginCheck`) | Pulsing blue `(0, 0, 8..=58)` / `(0, 0, 1..=11)`, 1.0 s cycle | Medium blink (240 ms on / 240 ms off) |
| **`CTAPHID_WINK`** (`SetWink(true)`) | Flashing white `(64, 64, 64)` / cyan `(0, 56, 64)` every 80 ms | Fast wink flash (80 ms on / 80 ms off) |
| **Confirmed** (`PresenceOutcome::Confirmed`) | Solid green `(0, 64, 0)` / `(0, 12, 0)` for 500 ms | Solid ON for 500 ms |
| **Declined / Error** (`PresenceOutcome::Declined`) | Solid red `(64, 0, 0)` / `(12, 0, 0)` for 500 ms | Rapid flash (40 ms on / 40 ms off) for 500 ms |

## Cross-Compiling for Dabao (`riscv32imac-unknown-xous-elf`)

```bash
# 1. Default BIO captouch + WS2812 RGB LED (optionally add ,led-dim,captouch-sensitive)
cargo +1.100.1 build --manifest-path services/Cargo.toml -p baosk-presence-svc \
  --release --target riscv32imac-unknown-xous-elf --features board-dabao

# 2. Plain GPIO button + LED takeover (optionally add ,gpio-active-high,gpio-led-active-low)
cargo +1.100.1 build --manifest-path services/Cargo.toml -p baosk-presence-svc \
  --release --target riscv32imac-unknown-xous-elf --features board-dabao,gpio-presence

# 3. Day-1 USB CTAP2 bring-up only (NEVER for production!)
cargo +1.100.1 build --manifest-path services/Cargo.toml -p baosk-presence-svc \
  --release --target riscv32imac-unknown-xous-elf --features board-dabao,dev-auto-presence
```

## Measured RV32IMAC Sizes (`rustc 1.100.1`, `opt-level = "z"`, `lto = true`, `cgu = 1`)

Using native `xous::create_thread_1` instead of `std::thread::spawn` avoids ~38 KiB of `std::env`/`HashMap` overhead:

| `baosk-presence-svc` Mode | `panic = "unwind"` (`llvm-size` `text` / total `dec`) | `panic = "abort"` (`llvm-size` `text` / total `dec`) | Linked Backend Symbols (`llvm-nm`) |
| --- | ---: | ---: | --- |
| **`board-dabao` (`bio-presence`)** | 152,222 B / **152,914 B** (~149.3 KiB) | 118,414 B / **119,034 B** (~116.2 KiB) | `bio_lib` (9), `IoxHal` (0), `AutoAcceptHardware` (0) |
| **`board-dabao,gpio-presence`** | 110,806 B / **111,498 B** (~108.9 KiB) | 94,892 B / **95,512 B** (~93.3 KiB) | `bio_lib` (0), `IoxHal` (1), `AutoAcceptHardware` (0) |
| **`board-dabao,dev-auto-presence`** | 104,570 B / **105,262 B** (~102.8 KiB) | 89,466 B / **90,086 B** (~88.0 KiB) | `bio_lib` (0), `IoxHal` (0), `AutoAcceptHardware` (1) |
| **`--no-default-features` (`PendingHardware`)** | 103,458 B / **104,150 B** (~101.7 KiB) | — | — |

See [`crates/baosk-presence/README.md`](../../crates/baosk-presence/README.md) for the host-testable filter/LED logic and OpenSK keepalive/cancel coordination.
