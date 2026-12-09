//! Xous `usb-bao1x` transport adapter skeleton.
//!
//! When built with `--features xous` (inside `baosk-app`), this module wraps
//! `usb_bao1x::UsbHid`:
//! - `send_packet` -> `UsbHid::u2f_send(RawFidoReport { packet })`
//! - `recv_packet(None)` -> `UsbHid::u2f_wait_incoming()`
//! - `recv_packet(Some(ms))` -> `UsbHid::u2f_wait_incoming_timeout(ms)`
//!
//! Note: `u2f_wait_incoming_timeout` is marked untested in `xous-core`
//! (`services/usb-bao1x/src/lib.rs`) and must be validated on Dabao hardware
//! during Milestone 1.

#[cfg(feature = "xous")]
pub mod adapter {
    // Placeholder until `usb-bao1x` dependency is enabled for target builds.
    // Implement `crate::FidoTransport` around `usb_bao1x::UsbHid` here.
}
