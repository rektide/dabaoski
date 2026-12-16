# `dabaoski-presence` — User Presence, Wink & Hardware I/O Contract

`dabaoski-presence` defines the hardware-independent user-presence (`PresenceProvider`, `PresenceHardware`), server-side state machine (`PresenceStateMachine`), pure host-testable input/LED logic (`logic`), and Xous IPC contract (`api`) used by [`services/dabaoski-presence-svc`](../../services/dabaoski-presence-svc).

## Why User Presence Deserves Its Own Xous Service

Separating human-confirmation hardware into `dabaoski-presence-svc` gives us idiomatic Xous privilege separation:
1. **Hardware ownership:** Only `dabaoski-presence-svc` touches Dabao's BIO capacitive touch (`bio-lib/captouch`) + WS2812 RGB LED (`bio-lib/ws2812`) or plain GPIO button/LED (`bao1x-api::IoxHal`).
2. **Trust boundary:** `dabaoski-ctap-svc` parses untrusted USB HID / CBOR bytes from the host; isolating physical touch detection in a separate Xous process prevents USB-parser memory bugs from directly forging hardware GPIO/BIO reads.
3. **Clean animation & debounce:** Wink LED patterns, pulsing UP prompts, confirmation/decline flashes, and touch/button debouncing run on a lightweight 20 ms monitor loop inside `dabaoski-presence-svc` (sleeping idle when inactive) without complicating `dabaoski-ctap-svc`'s synchronous OpenSK worker loop.

## Host-Testable Logic Primitives (`dabaoski_presence::logic`)

All hardware-independent signal processing lives in `crates/dabaoski-presence/src/logic.rs` (`no_std`-compatible) so debounce, polarity, threshold, and LED behavior are unit-tested on the host:

- **`DebounceFilter`:** Requires 3 consecutive active 20 ms ticks (60 ms) to confirm, rejects brief glitches, fires at most once per armed check, and guards against pre-held buttons/fingers (if already active at `BeginCheck`, requires release before qualifying a fresh press).
- **`CaptouchFilter`:** Saturating delta detection (`raw.saturating_sub(baseline) >= threshold`, immune to noise underflow), fallback baseline averaging, slow idle baseline drift tracking (ignores touch spikes), and configurable threshold (`DEFAULT_CAPTOUCH_THRESHOLD = 5`, `SENSITIVE_CAPTOUCH_THRESHOLD = 2`).
- **`LedStateMachine` & `RgbColor`:** Integer-only 50 Hz visual state machine with priority order **feedback flash (`Confirmed` / `Declined`) > `Wink` > `UpPrompt` > `Idle`**, supporting both 24-bit WS2812 GRB output (with optional `led-dim` low-brightness scaling) and 1-bit GPIO LED blink patterns.
- **`GpioLogic`:** Combines configurable button polarity (`gpio-active-high`), LED polarity (`gpio-led-active-low`), `DebounceFilter`, and `LedStateMachine`.
- **`AutoAcceptHardware`:** Deterministic `PresenceHardware` backend for host tests and opt-in `dev-auto-presence` USB CTAP2 bring-up.

## Coordinating with OpenSK's `UserPresence` Trait

`dabaoski-ctap-svc` registers a local Xous callback server `SID` with `dabaoski-presence-svc` via `PresenceOpcode::RegisterListener`:
- `check_init()` -> sends `PresenceOpcode::BeginCheck` (arms captouch/button, starts pulsing blue UP prompt).
- `wait_with_timeout(packet, timeout_ms)` -> waits on multiplexed USB RX reports and asynchronous scalar `PRESENCE_EVENT_OPCODE` notifications pushed directly by `dabaoski-presence-svc` (with `PresenceOpcode::Poll` retained as a fallback), keeping `CTAPHID_CANCEL` (`0x91`) and `CTAPHID_KEEPALIVE` (`0xBB`) responsive.
- `check_complete()` -> sends `PresenceOpcode::EndCheck` (disarms sensor; any active 500 ms green/red confirmation flash finishes cleanly before returning to idle).

## Dabao Hardware Choices & BIO Slot Coexistence

- **Default on `board-dabao` (`bare-presence`):** Bare-board SE-corner BIO capacitive touch on `PB12` (`BIO[12]`, directly above `GND`) with no external LED — works on a stock Dabao with zero external components.
- **Opt-in breadboard BIO (`bio-presence`):** BIO capacitive touch on `PB1` (`BIO[1]`) + BIO WS2812 RGB LED on `PB5` (`BIO[5]`), matching stock `dabao-console` defaults.
- **Opt-in plain GPIO (`gpio-presence`):** Tactile button on `PB1` + single-color LED on `PB5` via `bao1x-api::IoxHal` (same two header pins as `bio-presence`).
- **Opt-in bring-up (`dev-auto-presence`):** Auto-confirms `BeginCheck` with a loud startup security warning for day-1 USB CTAP2 bring-up.
- **BIO slot coexistence:** `dabaoski-store-svc` reserves keystore slots `128..1504` (`DABAOSKI_SLOT_START = 128`), leaving Dabao's BIO app slots `0..123` untouched.

See [`services/dabaoski-presence-svc/README.md`](../../services/dabaoski-presence-svc/README.md) for feature flags, subfeatures, wiring, LED color codes, and RV32IMAC binary sizing.
