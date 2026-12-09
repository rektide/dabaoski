//! Dabao RRAM application-slot map and reservation constants.
//!
//! Mirrors the application slot definitions in `xous-core`:
//! - `libs/bao1x-api/src/offsets/common.rs` (`APPLICATION = DataRange(384..1920)`)
//! - `libs/bao1x-api/src/offsets/dabao.rs` (`APP_BIO_*` reservations in `0..123`)

use core::ops::Range;

use crate::SLOT_SIZE;

/// Total number of relative application slots exposed by `keystore` on Dabao (`384..1920`).
pub const DABAO_TOTAL_APP_SLOTS: usize = 1536;

/// Application slots reserved by the stock Dabao BIO loader (`0..123`).
/// - `0`: `APP_BIO_CLK_INDEX`
/// - `1`: `APP_BIO_PINS_INDEX`
/// - `2`: `APP_BIO_CODE_VALID`
/// - `3..123`: `APP_BIO_CODE_INDICES` (120 slots = `0xF00` bytes)
pub const DABAO_BIO_RESERVED_SLOTS: Range<usize> = 0..123;

/// Guard/unassigned gap between BIO slots and `baosk` slots (`123..128`),
/// aligning `baosk` storage to a clean 128-slot (4 KiB) boundary.
pub const BAOSK_SLOT_START: usize = 128;

/// End of `baosk` slot reservation (exclusive).
pub const BAOSK_SLOT_END: usize = DABAO_TOTAL_APP_SLOTS;

/// Relative `keystore` app-key index range reserved for `baosk`.
pub const BAOSK_SLOT_RANGE: Range<usize> = BAOSK_SLOT_START..BAOSK_SLOT_END;

/// Number of 32-byte slots reserved for `baosk` (1,408 slots = 44 KiB).
pub const BAOSK_SLOT_COUNT: usize = BAOSK_SLOT_END - BAOSK_SLOT_START;

/// Byte capacity of the reserved `baosk` RRAM region (45,056 bytes = 44 KiB).
pub const BAOSK_BYTE_LEN: usize = BAOSK_SLOT_COUNT * SLOT_SIZE;

/// Suggested virtual page size (2 KiB = 64 RRAM slots) if using `wasefire-store`.
/// Gives 22 virtual pages across 44 KiB (20 active + 2 compaction/reserve pages).
pub const VIRTUAL_PAGE_SIZE: usize = 2048;

/// Number of virtual pages fitting in [`BAOSK_BYTE_LEN`].
pub const VIRTUAL_PAGE_COUNT: usize = BAOSK_BYTE_LEN / VIRTUAL_PAGE_SIZE;

/// Translate a `baosk`-local slot index (`0..BAOSK_SLOT_COUNT`) into a
/// Dabao `keystore::Keystore::{read_app_key, write_app_key}` index.
pub const fn to_dabao_app_slot(local_slot: usize) -> Option<usize> {
    if local_slot < BAOSK_SLOT_COUNT {
        Some(BAOSK_SLOT_START + local_slot)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_reservation_does_not_overlap_bio() {
        const {
            assert!(BAOSK_SLOT_START >= DABAO_BIO_RESERVED_SLOTS.end);
        }
        assert_eq!(BAOSK_SLOT_COUNT, 1408);
        assert_eq!(BAOSK_BYTE_LEN, 44 * 1024);
        assert_eq!(BAOSK_BYTE_LEN % VIRTUAL_PAGE_SIZE, 0);
        assert_eq!(VIRTUAL_PAGE_COUNT, 22);
        assert_eq!(to_dabao_app_slot(0), Some(128));
        assert_eq!(to_dabao_app_slot(BAOSK_SLOT_COUNT - 1), Some(1535));
        assert_eq!(to_dabao_app_slot(BAOSK_SLOT_COUNT), None);
    }
}
