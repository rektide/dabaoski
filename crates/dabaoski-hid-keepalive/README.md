# `dabaoski-hid-keepalive`

Opt-in, zero-alloc (`#![no_std]`) FIDO `CTAPHID_KEEPALIVE` (`0xBB` = `0x80 | 0x3B`) signalling and observation wrapper for `Dabaoski`.

## Design

- **Zero upstream OpenSK changes:** wraps any `dabaoski_usb::FidoTransport` cleanly at the 64-byte raw HID report boundary.
- **Disabled by default & zero-cost when off:** wired behind `dabaoski-ctap-svc`'s opt-in `signal-hid-keepalive` feature. When off, zero symbols from `dabaoski_hid_keepalive` are linked.
- **CID tracking:** records the active unicast CTAPHID channel ID (`CID`) from incoming CTAPHID initialization packets (`cmd & 0x80 != 0`), rejecting broadcast (`0xFFFFFFFF`), zero (`0x00000000`), and continuation packets (`cmd & 0x80 == 0`).
- **Keepalive observation:** inspects outgoing `CTAPHID_KEEPALIVE` frames (`STATUS_PROCESSING = 0x01`, `STATUS_UPNEEDED = 0x02`, and optional vendor-range bytes `0x80..=0xFF`), updating `KeepaliveStats` and invoking a pluggable `KeepaliveObserver` (defaulting to zero-sized `NoopObserver`).
- **Rate-limited explicit emission:** provides `emit_keepalive` and `emit_keepalive_if_due` backed by `KeepalivePolicy` / `KeepaliveRateLimiter` (default `100` ms minimum interval per CTAPHID spec), safely acting as a no-op if no active unicast CID is established.

## Testing

```bash
cargo test -p dabaoski-hid-keepalive
cargo test -p dabaoski-hid-keepalive --no-default-features
```
