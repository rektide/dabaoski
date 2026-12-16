//! RRAM/ReRAM persistent storage abstractions for Dabaoski on Dabao (Baochip-1x).
//!
//! This crate separates the low-level 32-byte slot backend ([`SlotBackend`]) from:
//! - [`wasefire::RramPageStorage`] and [`wasefire::RramKvStore`]: crash-safe, power-loss-atomic
//!   `wasefire-store` persistence implementing [`opensk::api::persist::Persist`] over 32-byte RRAM slots.
//! - [`crypto::EncryptedPersist`]: ChaCha20-Poly1305 authenticated encryption at rest with
//!   key-bound AAD to protect Dabao's `PartitionAccess::Open` application RRAM slots.
//! - [`api`]: fixed-size, `no_std` Xous IPC wire contract shared between `dabaoski-store-svc` and clients.

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod api;
pub mod crypto;
pub mod key_wrap;
pub mod layout;
pub mod wasefire;

pub use crate::crypto::{EncryptedPersist, WrappingKey};
pub use crate::key_wrap::{
    AesParBlockOracle, KEYSTORE_DOMAIN, KeyDerivationError, derive_wrapping_key,
};
pub use crate::wasefire::{RramKvStore, RramPageStorage};
pub use opensk;

use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

/// Size in bytes of a single Baochip-1x RRAM programming unit / keystore app slot.
pub const SLOT_SIZE: usize = 32;

/// Errors returned by a [`SlotBackend`] or [`RramKvStore`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// Slot index is outside the backend's valid bounds.
    OutOfBounds { index: usize, count: usize },
    /// Access denied by the underlying keystore/RRAM access control.
    AccessDenied,
    /// Underlying hardware or IPC I/O failure.
    IoError,
    /// Stored data failed integrity/magic/CRC checks.
    Corrupted,
    /// Not enough free space to complete the write.
    Full,
    /// Invalid key, value length, or storage geometry argument.
    InvalidArgument,
    /// Authenticated decryption tag verification failed (tampered or wrong key).
    AuthFailed,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds { index, count } => {
                write!(f, "slot index {index} out of bounds (len {count})")
            }
            Self::AccessDenied => write!(f, "slot access denied"),
            Self::IoError => write!(f, "slot I/O error"),
            Self::Corrupted => write!(f, "stored data corrupted"),
            Self::Full => write!(f, "store is full"),
            Self::InvalidArgument => write!(f, "invalid store argument"),
            Self::AuthFailed => write!(f, "AEAD authentication failed"),
        }
    }
}

/// Low-level 32-byte slot storage backend.
///
/// On Dabao under Xous, this wraps `keystore::Keystore::{read_app_key, write_app_key}`
/// over the reserved [`layout::DABAOSKI_SLOT_RANGE`]. On the host, [`MemSlotBackend`]
/// simulates RRAM for unit testing and fuzzing.
pub trait SlotBackend {
    /// Total number of 32-byte slots exposed by this backend (relative index `0..slot_count()`).
    fn slot_count(&self) -> usize;

    /// Read a single 32-byte slot at relative `index`.
    fn read_slot(&self, index: usize) -> Result<[u8; SLOT_SIZE], StoreError>;

    /// Write a single 32-byte slot at relative `index`.
    fn write_slot(&mut self, index: usize, data: &[u8; SLOT_SIZE]) -> Result<(), StoreError>;

    /// Total capacity in bytes.
    fn byte_len(&self) -> usize {
        self.slot_count() * SLOT_SIZE
    }
}

/// In-memory RRAM slot simulator for host unit tests and bring-up.
#[derive(Clone, Debug)]
pub struct MemSlotBackend {
    slots: Vec<[u8; SLOT_SIZE]>,
    write_count: usize,
}

impl MemSlotBackend {
    /// Create a new simulator initialized with `0xFF` (flash-like erased pattern)
    /// across `slot_count` 32-byte slots.
    pub fn new(slot_count: usize) -> Self {
        Self {
            slots: vec![[0xFF; SLOT_SIZE]; slot_count],
            write_count: 0,
        }
    }

    /// Create a simulator sized to the default Dabao Dabaoski reservation.
    pub fn new_dabao_default() -> Self {
        Self::new(layout::DABAOSKI_SLOT_COUNT)
    }

    /// Number of 32-byte slot writes performed since creation (for endurance/amplification metrics).
    pub fn write_count(&self) -> usize {
        self.write_count
    }

    /// Reset the write counter (useful for isolating per-phase write amplification in tests).
    pub fn reset_write_count(&mut self) {
        self.write_count = 0;
    }

    /// Inspect raw 32-byte slots (for crash/tamper simulation and persistence inspection).
    pub fn slots(&self) -> &[[u8; SLOT_SIZE]] {
        &self.slots
    }

    /// Mutably access raw 32-byte slots without incrementing `write_count`
    /// (simulates external RRAM tampering on `PartitionAccess::Open` slots).
    pub fn slots_mut(&mut self) -> &mut [[u8; SLOT_SIZE]] {
        &mut self.slots
    }

    /// Flip a single bit at `byte_offset` (`bit` in `0..8`) without incrementing `write_count`.
    pub fn flip_bit(&mut self, byte_offset: usize, bit: u8) -> Result<(), StoreError> {
        let total = self.byte_len();
        if byte_offset >= total || bit >= 8 {
            return Err(StoreError::OutOfBounds {
                index: byte_offset,
                count: total,
            });
        }
        let slot = byte_offset / SLOT_SIZE;
        let in_slot = byte_offset % SLOT_SIZE;
        self.slots[slot][in_slot] ^= 1u8 << bit;
        Ok(())
    }
}

impl SlotBackend for MemSlotBackend {
    fn slot_count(&self) -> usize {
        self.slots.len()
    }

    fn read_slot(&self, index: usize) -> Result<[u8; SLOT_SIZE], StoreError> {
        self.slots
            .get(index)
            .copied()
            .ok_or(StoreError::OutOfBounds {
                index,
                count: self.slots.len(),
            })
    }

    fn write_slot(&mut self, index: usize, data: &[u8; SLOT_SIZE]) -> Result<(), StoreError> {
        let count = self.slots.len();
        let slot = self
            .slots
            .get_mut(index)
            .ok_or(StoreError::OutOfBounds { index, count })?;
        *slot = *data;
        self.write_count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mem_slot_roundtrip_and_bounds() {
        let mut backend = MemSlotBackend::new_dabao_default();
        assert_eq!(backend.slot_count(), layout::DABAOSKI_SLOT_COUNT);
        assert_eq!(backend.byte_len(), layout::DABAOSKI_BYTE_LEN);

        let pattern = [0xA5; SLOT_SIZE];
        backend.write_slot(0, &pattern).unwrap();
        assert_eq!(backend.read_slot(0).unwrap(), pattern);
        assert_eq!(backend.write_count(), 1);

        let last = backend.slot_count() - 1;
        assert_eq!(backend.read_slot(last).unwrap(), [0xFF; SLOT_SIZE]);
        assert_eq!(
            backend.read_slot(backend.slot_count()),
            Err(StoreError::OutOfBounds {
                index: backend.slot_count(),
                count: backend.slot_count(),
            })
        );
    }
}
