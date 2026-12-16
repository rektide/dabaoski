//! Host-testable `#![no_std]` (+ `alloc`) **NIST SP 800-73 ECC PIV (P-256 & P-384)**
//! smartcard applet engine for `Dabaoski`.
//!
//! Designed with zero `trussed` bloat, reusing `p256`, `p384`, `chacha20poly1305`,
//! `dabaoski-store`, and `dabaoski-presence`.

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod apdu;
pub mod applet;
pub mod crypto;
pub mod ipc;
pub mod slots;
pub mod storage;
pub mod tlv;

pub use crate::apdu::{ApduResponse, CommandApdu};
pub use crate::applet::PivApplet;
pub use crate::crypto::{PivAes256Block, PivCrypto, PivCryptoError, PivWrappingKey};
#[cfg(all(feature = "sw-crypto", feature = "soft-aes", feature = "soft-sha2"))]
pub use crate::crypto::HostPivCrypto;
#[cfg(feature = "sw-crypto")]
pub use crate::crypto::{PivHashers, SoftwarePivCrypto};
pub use crate::slots::{PinPolicy, PivAlgorithm, PivSlot, TouchPolicy};
pub use crate::storage::{
    MAX_PIV_OBJECT_LEN, MemPivStore, PIV_PAGE_SIZE, PIV_SHARD_PLAINTEXT_LEN, PIV_SLOT_COUNT,
    PIV_SLOT_END, PIV_SLOT_START, PivStore, PivStoreError,
};
#[cfg(feature = "rram-store")]
pub use crate::storage::{PartitionedSlotBackend, RramPivStore};

/// Monotonic millisecond clock and touch-wait hook used by [`PivApplet`] for
/// [`TouchPolicy::Cached`] (15 s window) and physical touch timeouts / CCID WTX keepalives.
pub trait ClockProvider {
    /// Current monotonic timestamp in milliseconds.
    fn now_ms(&self) -> u64;

    /// Called once per poll iteration while [`PivApplet`] waits for physical user presence.
    ///
    /// - On Xous (`dabaoski-piv-svc`), sleeps ~50 ms and emits USB CCID WTX keepalives every 500 ms.
    /// - In host tests, [`MockClock`] advances time deterministically by `wait_step_ms`.
    fn on_touch_wait(&mut self) {}
}

/// Deterministic mock clock for host unit tests.
#[derive(Clone, Copy, Debug)]
pub struct MockClock {
    now_ms: u64,
    wait_step_ms: u64,
    wait_calls: usize,
}

impl Default for MockClock {
    fn default() -> Self {
        Self::new(0)
    }
}

impl MockClock {
    pub const fn new(initial_ms: u64) -> Self {
        Self {
            now_ms: initial_ms,
            wait_step_ms: 50,
            wait_calls: 0,
        }
    }

    pub const fn with_wait_step(initial_ms: u64, wait_step_ms: u64) -> Self {
        Self {
            now_ms: initial_ms,
            wait_step_ms,
            wait_calls: 0,
        }
    }

    pub fn advance_ms(&mut self, delta: u64) {
        self.now_ms = self.now_ms.saturating_add(delta);
    }

    pub const fn wait_calls(&self) -> usize {
        self.wait_calls
    }
}

impl ClockProvider for MockClock {
    fn now_ms(&self) -> u64 {
        self.now_ms
    }

    fn on_touch_wait(&mut self) {
        self.wait_calls = self.wait_calls.saturating_add(1);
        self.now_ms = self.now_ms.saturating_add(self.wait_step_ms);
    }
}
