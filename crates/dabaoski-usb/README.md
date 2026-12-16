# `dabaoski-usb` — USB CTAPHID Transport Layer for Dabao

`dabaoski-usb` owns the 64-byte USB FIDO HID packet boundary between Baochip-1x USB hardware/services and OpenSK (`opensk::api::connection::HidConnection`).

## Clarifying CTAP1 vs. CTAP2 Over USB HID

When reading `xous-core` (`services/usb-bao1x/src/lib.rs` and `apps-dabao/dabao-console/src/ctap.rs`), it is easy to think Xous only supports CTAP1/U2F because the client methods are named:

- `usb.u2f_wait_incoming() -> Result<RawFidoReport, xous::Error>`
- `usb.u2f_wait_incoming_timeout(timeout_ms: u64) -> Result<RawFidoReport, xous::Error>`
- `usb.u2f_send(report: RawFidoReport) -> Result<(), xous::Error>`

In reality:
- `RawFidoReport` is simply a raw **64-byte HID report** (`packet: [u8; 64]`) on the FIDO Usage Page (`0xF1D0`) interface.
- Both CTAP1/U2F (`CTAPHID_MSG = 0x83`) and **CTAP2/FIDO2 (`CTAPHID_CBOR = 0x90`)** use the exact same 64-byte HID transport.
- `dabao-console/src/ctap.rs` only handles `CTAPHID_INIT` (`0x86`) and `CTAPHID_PING` (`0x81`) as a bring-up smoke test; feeding those same 64-byte packets into `opensk::Ctap::process_hid_packet()` gives us full CTAP2.1.

## Three USB Layers in `xous-core`

| Layer | Where in `xous-core` | When `Dabaoski` Needs It |
| --- | --- | --- |
| **1. Xous Application Client (start here)** | `services/usb-bao1x/src/lib.rs` (`UsbHid`) | Ordinary Xous app sending/receiving 64-byte FIDO HID reports. Composite device (Keyboard HID + FIDO HID + CDC serial), Dabao VID:PID `1d50:6197`. |
| **2. Xous USB Service & Descriptors** | `services/usb-bao1x/src/{main.rs, hw.rs, api.rs}` | Changing USB VID/PID, removing unused classes (keyboard/CDC) to free endpoints, adding Vendor HID, or fixing `u2f_wait_incoming_timeout`. |
| **3. Baochip USB Controller HAL & Baremetal** | `libs/bao1x-hal/src/usb/`, `libs/bao1x-hal/src/udma/`, `baremetal/src/platform/bao1x/usb/glue.rs` | Low-level endpoint/interrupt debugging, SE0 hotplug behavior, or if we ever build a baremetal (`no_std`) firmware without Xous. |

### Known Gotchas & Traps to Validate Early

1. **Single-Process Ownership:** `services/usb-bao1x/src/main.rs` binds FIDO HID access to the first process PID that calls it. Do not run `dabaoski-app` alongside another FIDO owner (like `vault2` or `dabao-console --features ctap-bringup`).
2. **Untested Timeout Path:** `usb_bao1x::UsbHid::u2f_wait_incoming_timeout(timeout_ms)` is explicitly annotated `/// Note: this variant is not tested.` in `xous-core`! Because OpenSK's `HidConnection::recv(buf, timeout_ms)` and `UserPresence::wait_with_timeout()` rely on timed receives to send `CTAPHID_KEEPALIVE` (`0xBB`) packets and detect `CTAPHID_CANCEL` (`0x91`), validating `u2f_wait_incoming_timeout` on real Dabao hardware is a **Milestone 1 priority**.
3. **Unimplemented Generic HID API:** `UsbHid` exposes `connect_hid_app`, `read_report`, and `write_report`, but `usb-bao1x`'s server dispatch does not implement them — stick to the `u2f_*` raw report methods.
4. **CDC Serial Coexistence:** During development, CDC serial (`screen /dev/ttyACM0 1000000`) is invaluable for debug logs/shell, while FIDO HID runs concurrently on its own interface. For a hardened production authenticator, we may want to disable keyboard HID and CDC serial in `usb-bao1x/src/hw.rs`.

## Crate Contents

- [`src/lib.rs`](src/lib.rs) — `FidoTransport` trait (`send_packet`, `recv_packet_timeout`), `Packet` (`[u8; 64]`), and a host `LoopbackTransport` for tests.
- [`src/bringup.rs`](src/bringup.rs) — Sans-I/O minimal CTAPHID `INIT` (`0x86`) + `PING` (`0x81`) responder (generalized from `dabao-console/src/ctap.rs`), with proper nonce echoing, dynamic CID allocation, and capability flags.
- [`src/xous.rs`](src/xous.rs) — Skeleton adapter for `usb_bao1x::UsbHid` (`#[cfg(feature = "xous")]`).
