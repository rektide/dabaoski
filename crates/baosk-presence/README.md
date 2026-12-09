# `baosk-presence` — User Presence, Wink & Hardware I/O Contract

`baosk-presence` defines the hardware-independent user-presence (`PresenceProvider`) and LED wink (`WinkState`) abstractions alongside the Xous IPC contract (`api`) used by [`services/baosk-presence-svc`](../../services/baosk-presence-svc).

## Why User Presence Deserves Its Own Xous Service

Separating human-confirmation hardware into `baosk-presence-svc` gives us idiomatic Xous privilege separation:
1. **Hardware ownership:** Only `baosk-presence-svc` touches Dabao's GPIO button or BIO capacitive touch (`bio-lib/captouch`) and WS2812 RGB LED (`bio-lib/ws2812`).
2. **Trust boundary:** `baosk-ctap-svc` parses untrusted USB HID / CBOR bytes from the host; isolating physical touch detection in a separate Xous process prevents USB-parser memory bugs from directly forging hardware GPIO/BIO reads.
3. **Clean animation & debounce:** Wink LED patterns and touch debouncing run in `baosk-presence-svc` without complicating `baosk-ctap-svc`'s synchronous OpenSK worker loop.

## Coordinating with OpenSK's `UserPresence` Trait

OpenSK's `UserPresence::wait_with_timeout(&mut self, packet: &mut [u8; 64], timeout_ms: usize)` expects:
- `check_init()` -> sends `PresenceOpcode::BeginCheck` (arms button/captouch, starts prompt LED blink).
- `wait_with_timeout(packet, timeout_ms)` -> polls `PresenceOpcode::Poll` while waiting on `usb-bao1x` `u2f_wait_incoming_timeout` in short slices (e.g., 50–100 ms) so `CTAPHID_CANCEL` (`0x91`) and `CTAPHID_KEEPALIVE` (`0xBB`) stay responsive.
- `check_complete()` -> sends `PresenceOpcode::EndCheck` (disarms sensor, restores idle LED).

## Open Hardware Decisions on Dabao

- [ ] **Primary confirmation input:** On-board tactile/GPIO button vs. BIO capacitive touch pad (`bio-lib/captouch`) vs. external GPIO jumper/button?
- [ ] **Visual indicator:** BIO WS2812 RGB LED (`bio-lib/ws2812`: e.g. blue pulse = UP prompt, white flash = wink, green = confirmed, red = error) vs. plain GPIO LED?
- [ ] **BIO slot coexistence:** If using `bio-lib`, confirm `baosk-store-svc` does not touch Dabao's BIO app slots `0..123` (already enforced by `baosk_store::layout::BAOSK_SLOT_START = 128`).
