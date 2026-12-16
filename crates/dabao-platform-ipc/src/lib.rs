//! Reusable `#![no_std]` scalar Xous IPC wire contracts and state machines for
//! Baochip Dabao platform services (`dabao-ctl-svc` and `dabao-indicator-svc`).
//!
//! Design principles:
//! - **Zero `dabaoski-*` CTAP coupling:** Any Dabao Xous application (authenticator,
//!   wallet, SSH agent, sensor logger) can link this crate to talk to
//!   `dabao-ctl-svc` and `dabao-indicator-svc`.
//! - **Zero `rkyv` / zero heap allocation:** Every IPC message fits in Xous's
//!   4-word scalar message registers (`arg1..=arg4`), keeping caller overhead
//!   under ~300 bytes.
//! - **Host-testable:** All bit-packing, state machines, and command routing
//!   logic run natively under `cargo test --workspace`.

#![cfg_attr(not(feature = "std"), no_std)]

pub mod ctl;
pub mod indicator;

pub use ctl::TuningCmd;

/// Pack a 128-bit Xous `SID` (`[u32; 4]`) into 4 scalar arguments.
#[inline]
pub const fn pack_sid_words(words: [u32; 4]) -> [usize; 4] {
    [
        words[0] as usize,
        words[1] as usize,
        words[2] as usize,
        words[3] as usize,
    ]
}

/// Unpack 4 scalar arguments back into a 128-bit Xous `SID` word array (`[u32; 4]`).
#[inline]
pub const fn unpack_sid_words(args: [usize; 4]) -> [u32; 4] {
    [
        args[0] as u32,
        args[1] as u32,
        args[2] as u32,
        args[3] as u32,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sid_words_roundtrip() {
        let words = [0x0123_4567, 0x89AB_CDEF, 0xCAFE_BABE, 0xDEAD_BEEF];
        assert_eq!(unpack_sid_words(pack_sid_words(words)), words);
    }
}
