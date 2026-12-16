//! Dabao RRAM application-slot map and reservation constants.
//!
//! Mirrors the application slot definitions in `xous-core`:
//! - Stock `xous.uf2` (`libs/bao1x-api/src/offsets/common.rs` `APPLICATION = DataRange(384..1920)`
//!   and `libs/bao1x-api/src/offsets/dabao.rs` `APP_BIO_*` reservations in `0..123`):
//!   exposes relative app slots `0..1536` (48 KiB), of which stock Dabaoski reserves `128..1536`
//!   (**44 KiB**, `22 × 2,048 B` virtual pages = `10,411` usable `wasefire-store` words).
//! - Opt-in `keysize-256k` feature (requires `xous.uf2` from `xous-core-keysize`, bookmark
//!   `keysize`, commit `9479ef27`, which carves 512 KiB `APP_KEY_EXT` at `0x6027_0000..0x602F_0000`
//!   without altering `APP_RRAM_START`/`APP_RRAM_LEN`):
//!   exposes contiguous slots `0..17,920` (560 KiB). Under `keysize-256k`, Dabaoski uses
//!   slots `1536..9728` (**256 KiB**, `64 × 4,096 B` virtual pages = `64,003` usable words =
//!   **6.15×** stock), completely disjoint from `0..1536` (BIO + stock 44 KiB credentials) and
//!   4 KiB-aligned in RRAM, while leaving `9728..17,920` (second 256 KiB bank) reserved for
//!   future expansion. On stock `xous.uf2`, any access to slot `>= 1536` fails closed with
//!   `AccessDenied`.

use core::ops::Range;

use crate::SLOT_SIZE;

/// Total number of legacy hardware `DATA_SLOT` application slots exposed by stock `keystore`
/// on Dabao (`384..1920`, relative indices `0..1536` = 48 KiB).
pub const DABAO_TOTAL_APP_SLOTS: usize = 1536;

/// Application slots reserved by the stock Dabao BIO loader (`0..123`).
/// - `0`: `APP_BIO_CLK_INDEX`
/// - `1`: `APP_BIO_PINS_INDEX`
/// - `2`: `APP_BIO_CODE_VALID`
/// - `3..123`: `APP_BIO_CODE_INDICES` (120 slots = `0xF00` bytes)
pub const DABAO_BIO_RESERVED_SLOTS: Range<usize> = 0..123;

/// Start of the 512 KiB `APP_KEY_EXT` extended RRAM region (`0x6027_0000..0x602F_0000`,
/// `16,384 × 32 B` slots) exposed by `xous-core-keysize` (`9479ef27`) immediately after the
/// legacy `0..1536` `DATA_SLOT` range.
pub const EXT_SLOT_START: usize = DABAO_TOTAL_APP_SLOTS;

/// Start of the second 256 KiB extended bank (`9,728..17,920`), reserved for future
/// multi-bank or custom RRAM-native storage beyond `wasefire-store 0.2.4`'s single-bank
/// maximum (`64 × 4,096 B = 256 KiB`).
pub const EXT_SLOT_RESERVED_START: usize = 9728;

/// Exclusive end of the contiguous application-slot range exposed by `xous-core-keysize`
/// (`1,536 + 16,384 = 17,920` slots = 560 KiB total).
pub const EXT_SLOT_TOTAL_END: usize = 17_920;

/// Reserved second 256 KiB extended RRAM bank (`9,728..17,920`).
pub const EXT_SLOT_RESERVED_RANGE: Range<usize> = EXT_SLOT_RESERVED_START..EXT_SLOT_TOTAL_END;

/// Start of Dabaoski slot reservation (inclusive).
///
/// - Stock default (`not(feature = "keysize-256k")`): `128`, leaving `123..128` as a guard gap
///   after BIO slots and aligning to a 128-slot (4 KiB) boundary.
/// - Opt-in `keysize-256k`: `1536` (`EXT_SLOT_START`), completely disjoint from `0..1536`
///   (BIO and stock 44 KiB credentials) and 4 KiB-aligned in RRAM (`0x6027_0000`).
#[cfg(not(feature = "keysize-256k"))]
pub const DABAOSKI_SLOT_START: usize = 128;

/// Start of Dabaoski slot reservation (inclusive) under opt-in `keysize-256k`.
#[cfg(feature = "keysize-256k")]
pub const DABAOSKI_SLOT_START: usize = EXT_SLOT_START;

/// End of Dabaoski slot reservation (exclusive).
///
/// - Stock default (`not(feature = "keysize-256k")`): `1536` (`1,408` slots = 44 KiB).
/// - Opt-in `keysize-256k`: `9728` (`8,192` slots = 256 KiB).
#[cfg(not(feature = "keysize-256k"))]
pub const DABAOSKI_SLOT_END: usize = DABAO_TOTAL_APP_SLOTS;

/// End of Dabaoski slot reservation (exclusive) under opt-in `keysize-256k`.
#[cfg(feature = "keysize-256k")]
pub const DABAOSKI_SLOT_END: usize = EXT_SLOT_RESERVED_START;

/// Relative `keystore` app-key index range reserved for Dabaoski.
pub const DABAOSKI_SLOT_RANGE: Range<usize> = DABAOSKI_SLOT_START..DABAOSKI_SLOT_END;

/// Number of 32-byte slots reserved for Dabaoski
/// (`1,408` slots = 44 KiB stock; `8,192` slots = 256 KiB under `keysize-256k`).
pub const DABAOSKI_SLOT_COUNT: usize = DABAOSKI_SLOT_END - DABAOSKI_SLOT_START;

/// Byte capacity of the reserved Dabaoski RRAM region
/// (`45,056` B = 44 KiB stock; `262,144` B = 256 KiB under `keysize-256k`).
pub const DABAOSKI_BYTE_LEN: usize = DABAOSKI_SLOT_COUNT * SLOT_SIZE;

/// Virtual page size in bytes for `wasefire-store`:
/// - Stock default: `2048` B (`64` RRAM slots/page -> `22` virtual pages across 44 KiB).
/// - Opt-in `keysize-256k`: `4096` B (`128` RRAM slots/page -> `64` virtual pages across 256 KiB,
///   exact `wasefire-store 0.2.4` single-bank maximum).
#[cfg(not(feature = "keysize-256k"))]
pub const VIRTUAL_PAGE_SIZE: usize = 2048;

/// Virtual page size in bytes for `wasefire-store` under opt-in `keysize-256k` (`4096` B).
#[cfg(feature = "keysize-256k")]
pub const VIRTUAL_PAGE_SIZE: usize = 4096;

/// Number of virtual pages fitting in [`DABAOSKI_BYTE_LEN`]
/// (`22` stock; `64` under `keysize-256k`).
pub const VIRTUAL_PAGE_COUNT: usize = DABAOSKI_BYTE_LEN / VIRTUAL_PAGE_SIZE;

/// Exact usable `wasefire-store 0.2.4` capacity in 4-byte words for the active layout:
/// - Stock 44 KiB (`22 × 2,048 B`): `10,411` words (`41,644` B).
/// - Opt-in `keysize-256k` (`64 × 4,096 B`): `64,003` words (`256,012` B = 6.15× stock).
pub const WASEFIRE_CAPACITY_WORDS: usize = {
    let words_per_page = VIRTUAL_PAGE_SIZE / 4;
    let virt_page_words = words_per_page - 2;
    let max_prefix_words = 256; // ceil(1023 / 4)
    let virt_size = (VIRTUAL_PAGE_COUNT - 1) * (virt_page_words - 1) - max_prefix_words;
    virt_size - VIRTUAL_PAGE_COUNT
};

// Compile-time geometry invariants enforced for both stock (44 KiB) and `keysize-256k` (256 KiB).
const _: () = {
    assert!(DABAOSKI_SLOT_START >= DABAO_BIO_RESERVED_SLOTS.end);
    assert!(DABAOSKI_SLOT_START < DABAOSKI_SLOT_END);
    assert!(DABAOSKI_BYTE_LEN % VIRTUAL_PAGE_SIZE == 0);
    // `wasefire-store 0.2.4` hard Storage invariants:
    // page_size in 32..=4096 (multiple of SLOT_SIZE), num_pages in 3..=64.
    assert!(VIRTUAL_PAGE_SIZE >= SLOT_SIZE && VIRTUAL_PAGE_SIZE <= 4096);
    assert!(VIRTUAL_PAGE_SIZE % SLOT_SIZE == 0);
    assert!(VIRTUAL_PAGE_COUNT >= 3 && VIRTUAL_PAGE_COUNT <= 64);
    // Extended region constants consistency.
    assert!(EXT_SLOT_START == DABAO_TOTAL_APP_SLOTS);
    assert!(EXT_SLOT_RESERVED_START < EXT_SLOT_TOTAL_END);
    assert!((EXT_SLOT_TOTAL_END - EXT_SLOT_START) * SLOT_SIZE == 512 * 1024);
    assert!((EXT_SLOT_TOTAL_END - EXT_SLOT_RESERVED_START) * SLOT_SIZE == 256 * 1024);
};

#[cfg(not(feature = "keysize-256k"))]
const _: () = {
    assert!(DABAOSKI_SLOT_START == 128);
    assert!(DABAOSKI_SLOT_END == DABAO_TOTAL_APP_SLOTS);
    assert!(DABAOSKI_BYTE_LEN == 44 * 1024);
    assert!(VIRTUAL_PAGE_SIZE == 2048);
    assert!(VIRTUAL_PAGE_COUNT == 22);
    assert!(WASEFIRE_CAPACITY_WORDS == 10_411);
};

#[cfg(feature = "keysize-256k")]
const _: () = {
    // Disjoint from legacy 0..1536 (never touches BIO or stock 44 KiB credentials) and 4 KiB-aligned.
    assert!(DABAOSKI_SLOT_START >= DABAO_TOTAL_APP_SLOTS);
    assert!(DABAOSKI_SLOT_END <= EXT_SLOT_TOTAL_END);
    assert!((DABAOSKI_SLOT_START * SLOT_SIZE) % 4096 == 0);
    assert!(DABAOSKI_SLOT_COUNT == 8192);
    assert!(DABAOSKI_BYTE_LEN == 256 * 1024);
    assert!(VIRTUAL_PAGE_SIZE == 4096);
    assert!(VIRTUAL_PAGE_COUNT == 64);
    assert!(WASEFIRE_CAPACITY_WORDS == 64_003);
};

/// Translate a Dabaoski-local slot index (`0..DABAOSKI_SLOT_COUNT`) into a
/// Dabao `keystore::Keystore::{read_app_key, write_app_key}` index.
pub const fn to_dabao_app_slot(local_slot: usize) -> Option<usize> {
    if local_slot < DABAOSKI_SLOT_COUNT {
        Some(DABAOSKI_SLOT_START + local_slot)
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
            assert!(DABAOSKI_SLOT_START >= DABAO_BIO_RESERVED_SLOTS.end);
        }
        assert_eq!(DABAOSKI_BYTE_LEN % VIRTUAL_PAGE_SIZE, 0);
        assert_eq!(to_dabao_app_slot(0), Some(DABAOSKI_SLOT_START));
        assert_eq!(to_dabao_app_slot(DABAOSKI_SLOT_COUNT - 1), Some(DABAOSKI_SLOT_END - 1));
        assert_eq!(to_dabao_app_slot(DABAOSKI_SLOT_COUNT), None);

        #[cfg(not(feature = "keysize-256k"))]
        {
            assert_eq!(DABAOSKI_SLOT_START, 128);
            assert_eq!(DABAOSKI_SLOT_END, 1536);
            assert_eq!(DABAOSKI_SLOT_COUNT, 1408);
            assert_eq!(DABAOSKI_BYTE_LEN, 44 * 1024);
            assert_eq!(VIRTUAL_PAGE_SIZE, 2048);
            assert_eq!(VIRTUAL_PAGE_COUNT, 22);
            assert_eq!(WASEFIRE_CAPACITY_WORDS, 10_411);
            assert_eq!(to_dabao_app_slot(0), Some(128));
            assert_eq!(to_dabao_app_slot(DABAOSKI_SLOT_COUNT - 1), Some(1535));
        }

        #[cfg(feature = "keysize-256k")]
        {
            // Completely disjoint from legacy 0..1536 (BIO + stock 44 KiB partition).
            assert!(DABAOSKI_SLOT_START >= DABAO_TOTAL_APP_SLOTS);
            assert_eq!(DABAOSKI_SLOT_START, 1536);
            assert_eq!(DABAOSKI_SLOT_END, 9728);
            assert_eq!(DABAOSKI_SLOT_COUNT, 8192);
            assert_eq!(DABAOSKI_BYTE_LEN, 256 * 1024);
            assert_eq!(VIRTUAL_PAGE_SIZE, 4096);
            assert_eq!(VIRTUAL_PAGE_COUNT, 64);
            assert_eq!(WASEFIRE_CAPACITY_WORDS, 64_003);
            assert_eq!(to_dabao_app_slot(0), Some(1536));
            assert_eq!(to_dabao_app_slot(DABAOSKI_SLOT_COUNT - 1), Some(9727));
            assert_eq!(EXT_SLOT_RESERVED_RANGE, 9728..17_920);
            assert_eq!(EXT_SLOT_RESERVED_RANGE.len() * SLOT_SIZE, 256 * 1024);
        }
    }
}
