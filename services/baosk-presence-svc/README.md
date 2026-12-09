# `baosk-presence-svc` — Xous User Presence & LED Wink Service

`baosk-presence-svc` owns physical user confirmation (GPIO button or BIO captouch) and visual feedback (WS2812 RGB LED) on Dabao:
- **Server (`src/main.rs`):** Registers `"_baosk user presence_"` with `xous-names` (`max_conns = Some(1)`) and handles `PresenceOpcode::{BeginCheck, Poll, EndCheck, SetWink}`.
- **Client (`src/lib.rs`):** `PresenceClient`, implementing `baosk_presence::PresenceProvider` over lightweight blocking scalar Xous messages.

See [`crates/baosk-presence/README.md`](../../crates/baosk-presence/README.md) for hardware input choices and OpenSK keepalive/cancel coordination.
