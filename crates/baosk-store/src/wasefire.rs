//! `wasefire-store` (`Storage` + `Store`) and `opensk::api::persist::Persist`
//! adapter over any 32-byte [`SlotBackend`] (Dabao RRAM or [`crate::MemSlotBackend`]).
//!
//! ## Dabao 44 KiB Geometry Math (`wasefire-store 0.2.4`)
//!
//! `wasefire-store` enforces the following `Storage` invariants (`format.rs`):
//! - `word_size == 4` bytes (`WORD_SIZE = 4`)
//! - `page_size` is a multiple of `word_size`, in `32..=4096` bytes
//! - `num_pages` in `3..=64`
//! - `max_word_writes >= 2`
//! - `max_page_erases <= 65_535` (16-bit erase cycle field)
//!
//! On Dabao's reserved 44 KiB RRAM partition (`1408` slots of `32` bytes = `45_056` B)
//! with `VIRTUAL_PAGE_SIZE = 2048` bytes (`64` RRAM slots per virtual page):
//! - `P = page_size / word_size = 512` words/page
//! - `N = num_pages = 45_056 / 2048 = 22` pages (`3 <= 22 <= 64`)
//! - `Q = virt_page_size = P - 2 = 510` words/virtual-page (2-word page header)
//! - `max_value_len = min((Q - 1) * 4, 1023) = 1023` bytes
//! - `M = max_prefix_len = ceil(1023 / 4) = 256` words
//! - `W = window_size = (N - 1) * Q - M = 10_454` words (`41_816` B)
//! - `V = virt_size = (N - 1) * (Q - 1) - M = 10_433` words (`41_732` B)
//! - `C = total_capacity = V - N = 10_411` words (`41_644` B usable KV capacity)
//!
//! Because Baochip-1x RRAM writes in 32-byte units without flash-style erase constraints,
//! [`RramPageStorage`] performs read-modify-write on partial 32-byte slots and emulates
//! `erase_page` by writing `0xFF` only to non-erased slots in the virtual page.

use alloc::borrow::Cow;
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::fmt;

use opensk::api::persist::{Persist, PersistIter};
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
use wasefire_store::{
    Storage as WasefireStorage, StorageError as WasefireStorageError, StorageIndex,
    StorageResult as WasefireStorageResult, Store as WasefireStore,
    StoreError as WasefireStoreError, StoreRatio,
};

use crate::api::StoreStats;
use crate::{SLOT_SIZE, SlotBackend, StoreError, layout};

/// Word size in bytes required by `wasefire-store 0.2.4` (`format::WORD_SIZE`).
pub const WASEFIRE_WORD_SIZE: usize = 4;

/// Maximum writes per 4-byte word between virtual page erasures.
///
/// `wasefire-store` requires `>= 2` (it writes a header word once on insert and at most
/// once more to set the `deleted` or `padding` bit). RRAM has no NOR-flash 1->0 wear
/// restriction between erases.
pub const MAX_WORD_WRITES: usize = 2;

/// Maximum virtual page erase cycles (`wasefire_store::format::MAX_ERASE_CYCLE`).
///
/// `wasefire-store` tracks per-page erase cycles in a 16-bit counter (`0..=65_535`).
/// RRAM does not suffer physical flash-block erase stress beyond per-cell write endurance.
pub const MAX_PAGE_ERASES: usize = 65_535;

/// Virtual page-oriented wrapper around any [`SlotBackend`] implementing
/// [`wasefire_store::Storage`].
#[derive(Debug)]
pub struct RramPageStorage<B: SlotBackend> {
    backend: B,
    page_size: usize,
}

impl<B: SlotBackend> RramPageStorage<B> {
    /// Check whether `(byte_len, page_size)` is valid for [`RramPageStorage`].
    const fn is_valid_geometry(byte_len: usize, page_size: usize) -> bool {
        page_size > 0 && page_size.is_multiple_of(SLOT_SIZE) && byte_len.is_multiple_of(page_size)
    }

    /// Construct a virtual page storage over `backend` using `page_size` bytes per page.
    ///
    /// Returns `None` if `page_size` is not a non-zero multiple of [`SLOT_SIZE`] or
    /// does not evenly divide `backend.byte_len()`.
    pub fn new(backend: B, page_size: usize) -> Option<Self> {
        if !Self::is_valid_geometry(backend.byte_len(), page_size) {
            return None;
        }
        Some(Self { backend, page_size })
    }

    /// Construct with the default Dabao virtual page size ([`layout::VIRTUAL_PAGE_SIZE`]).
    pub fn new_default(backend: B) -> Option<Self> {
        Self::new(backend, layout::VIRTUAL_PAGE_SIZE)
    }

    pub fn page_size(&self) -> usize {
        self.page_size
    }

    pub fn num_pages(&self) -> usize {
        self.backend.byte_len() / self.page_size
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Consume this adapter and return the underlying [`SlotBackend`].
    pub fn into_backend(self) -> B {
        self.backend
    }

    /// Read `len` bytes starting at byte offset `byte_offset` across underlying 32-byte slots.
    pub fn read_bytes(&self, byte_offset: usize, len: usize) -> Result<Vec<u8>, StoreError> {
        let total = self.backend.byte_len();
        let end = byte_offset
            .checked_add(len)
            .ok_or(StoreError::OutOfBounds {
                index: byte_offset,
                count: total,
            })?;
        if end > total {
            return Err(StoreError::OutOfBounds {
                index: end,
                count: total,
            });
        }

        let mut out = Vec::with_capacity(len);
        let mut cursor = byte_offset;
        while cursor < end {
            let slot_idx = cursor / SLOT_SIZE;
            let in_slot = cursor % SLOT_SIZE;
            let take = (SLOT_SIZE - in_slot).min(end - cursor);
            let slot = self.backend.read_slot(slot_idx)?;
            out.extend_from_slice(&slot[in_slot..in_slot + take]);
            cursor += take;
        }
        Ok(out)
    }

    /// Write `data` starting at `byte_offset` using read-modify-write on partial 32-byte slots.
    ///
    /// Elides the underlying `write_slot` call when a partial-slot RMW produces no byte changes.
    pub fn write_bytes(&mut self, byte_offset: usize, data: &[u8]) -> Result<(), StoreError> {
        let total = self.backend.byte_len();
        let end = byte_offset
            .checked_add(data.len())
            .ok_or(StoreError::OutOfBounds {
                index: byte_offset,
                count: total,
            })?;
        if end > total {
            return Err(StoreError::OutOfBounds {
                index: end,
                count: total,
            });
        }

        let mut cursor = byte_offset;
        let mut src_off = 0;
        while cursor < end {
            let slot_idx = cursor / SLOT_SIZE;
            let in_slot = cursor % SLOT_SIZE;
            let put = (SLOT_SIZE - in_slot).min(end - cursor);

            let original = self.backend.read_slot(slot_idx)?;
            let mut updated = original;
            updated[in_slot..in_slot + put].copy_from_slice(&data[src_off..src_off + put]);
            if updated != original {
                self.backend.write_slot(slot_idx, &updated)?;
            }

            cursor += put;
            src_off += put;
        }
        Ok(())
    }

    /// Emulate a flash page erase by filling every non-erased 32-byte slot in `page` with `0xFF`.
    pub fn erase_page(&mut self, page: usize) -> Result<(), StoreError> {
        let num_pages = self.num_pages();
        if page >= num_pages {
            return Err(StoreError::OutOfBounds {
                index: page,
                count: num_pages,
            });
        }
        let slots_per_page = self.page_size / SLOT_SIZE;
        let start_slot = page * slots_per_page;
        let erased = [0xFF; SLOT_SIZE];
        for idx in start_slot..start_slot + slots_per_page {
            if self.backend.read_slot(idx)? != erased {
                self.backend.write_slot(idx, &erased)?;
            }
        }
        Ok(())
    }
}

fn map_slot_err(err: StoreError) -> WasefireStorageError {
    match err {
        StoreError::OutOfBounds { .. } => WasefireStorageError::OutOfBounds,
        _ => WasefireStorageError::CustomError,
    }
}

impl<B: SlotBackend> WasefireStorage for RramPageStorage<B> {
    fn word_size(&self) -> usize {
        WASEFIRE_WORD_SIZE
    }

    fn page_size(&self) -> usize {
        self.page_size
    }

    fn num_pages(&self) -> usize {
        RramPageStorage::num_pages(self)
    }

    fn max_word_writes(&self) -> usize {
        MAX_WORD_WRITES
    }

    fn max_page_erases(&self) -> usize {
        MAX_PAGE_ERASES
    }

    fn read_slice(&self, index: StorageIndex, length: usize) -> WasefireStorageResult<Cow<'_, [u8]>> {
        let range = index.range(length, self)?;
        let bytes = self
            .read_bytes(range.start, length)
            .map_err(map_slot_err)?;
        Ok(Cow::Owned(bytes))
    }

    fn write_slice(&mut self, index: StorageIndex, value: &[u8]) -> WasefireStorageResult<()> {
        if !index.byte.is_multiple_of(WASEFIRE_WORD_SIZE)
            || !value.len().is_multiple_of(WASEFIRE_WORD_SIZE)
        {
            return Err(WasefireStorageError::NotAligned);
        }
        let range = index.range(value.len(), self)?;
        self.write_bytes(range.start, value).map_err(map_slot_err)
    }

    fn erase_page(&mut self, page: usize) -> WasefireStorageResult<()> {
        RramPageStorage::erase_page(self, page).map_err(map_slot_err)
    }
}

/// Convert a [`wasefire_store::StoreError`] into [`crate::StoreError`].
pub fn map_wasefire_error(err: WasefireStoreError) -> StoreError {
    match err {
        WasefireStoreError::InvalidArgument => StoreError::InvalidArgument,
        WasefireStoreError::NoCapacity | WasefireStoreError::NoLifetime => StoreError::Full,
        WasefireStoreError::StorageError => StoreError::IoError,
        WasefireStoreError::InvalidStorage => StoreError::Corrupted,
    }
}

/// Convert a [`wasefire_store::StoreError`] into OpenSK's [`Ctap2StatusCode`].
pub fn wasefire_error_to_ctap(err: WasefireStoreError) -> Ctap2StatusCode {
    match err {
        WasefireStoreError::NoCapacity => Ctap2StatusCode::CTAP2_ERR_KEY_STORE_FULL,
        WasefireStoreError::InvalidArgument => Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR,
        WasefireStoreError::NoLifetime
        | WasefireStoreError::StorageError
        | WasefireStoreError::InvalidStorage => Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE,
    }
}

/// Persistent OpenSK key-value store backed by `wasefire-store` over [`RramPageStorage`].
///
/// Implements [`opensk::api::persist::Persist`] directly (`find`, `insert`, `remove`, `iter`)
/// with crash-safe recovery on [`RramKvStore::open`]. Wrap in [`crate::EncryptedPersist`]
/// before storing secrets in Dabao's `PartitionAccess::Open` RRAM slots.
pub struct RramKvStore<B: SlotBackend> {
    store: WasefireStore<RramPageStorage<B>>,
}

impl<B: SlotBackend> fmt::Debug for RramKvStore<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RramKvStore")
            .field("max_value_length", &self.store.max_value_length())
            .field("capacity", &self.store.capacity())
            .field("lifetime", &self.store.lifetime())
            .finish()
    }
}

impl<B: SlotBackend> RramKvStore<B> {
    /// Open or initialize a `wasefire-store` KV engine over `backend` using
    /// Dabao's default virtual page size ([`layout::VIRTUAL_PAGE_SIZE`] = 2048 B).
    pub fn open(backend: B) -> Result<Self, (StoreError, B)> {
        Self::open_with_page_size(backend, layout::VIRTUAL_PAGE_SIZE)
    }

    /// Open or initialize a `wasefire-store` KV engine over `backend` with a custom `page_size`.
    ///
    /// On error, returns ownership of `backend` so callers can inspect or reformat it.
    pub fn open_with_page_size(backend: B, page_size: usize) -> Result<Self, (StoreError, B)> {
        if !RramPageStorage::<B>::is_valid_geometry(backend.byte_len(), page_size) {
            return Err((StoreError::InvalidArgument, backend));
        }
        let storage = RramPageStorage::new(backend, page_size)
            .expect("geometry validated above");
        match WasefireStore::new(storage) {
            Ok(store) => Ok(Self { store }),
            Err((err, storage)) => Err((map_wasefire_error(err), storage.into_backend())),
        }
    }

    /// Consume this store and return the underlying [`SlotBackend`].
    ///
    /// Allows host tests to simulate a power cycle by extracting the raw `MemSlotBackend`,
    /// inspecting `write_count()`, or injecting bit flips before reopening a fresh `RramKvStore`.
    pub fn into_backend(self) -> B {
        self.store.extract_storage().into_backend()
    }

    /// Current and total usable capacity in 4-byte words.
    pub fn capacity(&self) -> Result<StoreRatio, StoreError> {
        self.store.capacity().map_err(map_wasefire_error)
    }

    /// Current and total lifetime consumption in 4-byte words.
    pub fn lifetime(&self) -> Result<StoreRatio, StoreError> {
        self.store.lifetime().map_err(map_wasefire_error)
    }

    /// Maximum single-entry value length in bytes supported by the underlying `wasefire-store`.
    pub fn max_value_length(&self) -> usize {
        self.store.max_value_length()
    }

    /// Atomically remove all keys `>= min_key` via `wasefire-store::Store::clear`.
    pub fn clear(&mut self, min_key: usize) -> Result<(), StoreError> {
        self.store.clear(min_key).map_err(map_wasefire_error)
    }

    /// Re-run `wasefire-store` recovery after a transient storage I/O error.
    pub fn recover(&mut self) -> Result<(), StoreError> {
        self.store.recover().map_err(map_wasefire_error)
    }

    /// Collect all currently stored key indices as `u16` values (for `baosk-store-svc` `ListKeys`).
    pub fn list_keys(&self) -> Result<Vec<u16>, StoreError> {
        let mut keys = Vec::new();
        for handle in self.store.iter().map_err(map_wasefire_error)? {
            let handle = handle.map_err(map_wasefire_error)?;
            keys.push(handle.get_key() as u16);
        }
        Ok(keys)
    }

    /// Collect storage capacity and lifetime telemetry (for `baosk-store-svc` `Stats`).
    pub fn stats(&self) -> Result<StoreStats, StoreError> {
        let cap = self.capacity()?;
        let life = self.lifetime()?;
        let mut entry_count: u32 = 0;
        for handle in self.store.iter().map_err(map_wasefire_error)? {
            let _ = handle.map_err(map_wasefire_error)?;
            entry_count = entry_count.saturating_add(1);
        }
        Ok(StoreStats {
            used_words: cap.used() as u32,
            total_words: cap.total() as u32,
            lifetime_used_words: life.used() as u32,
            lifetime_total_words: life.total() as u32,
            entry_count,
            max_value_len: self.max_value_length() as u32,
        })
    }
}

impl<B: SlotBackend> Persist for RramKvStore<B> {
    fn find(&self, key: usize) -> CtapResult<Option<Vec<u8>>> {
        self.store.find(key).map_err(wasefire_error_to_ctap)
    }

    fn insert(&mut self, key: usize, value: &[u8]) -> CtapResult<()> {
        self.store.insert(key, value).map_err(wasefire_error_to_ctap)
    }

    fn remove(&mut self, key: usize) -> CtapResult<()> {
        self.store.remove(key).map_err(wasefire_error_to_ctap)
    }

    fn iter(&self) -> CtapResult<PersistIter<'_>> {
        let iter = self.store.iter().map_err(wasefire_error_to_ctap)?;
        Ok(Box::new(iter.map(|item| {
            item.map(|handle| handle.get_key())
                .map_err(wasefire_error_to_ctap)
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemSlotBackend;
    use alloc::vec;
    use opensk::api::persist::keys;

    #[test]
    fn unaligned_read_write_and_erase_page() {
        let backend = MemSlotBackend::new_dabao_default();
        let mut storage = RramPageStorage::new_default(backend).unwrap();
        assert_eq!(storage.num_pages(), layout::VIRTUAL_PAGE_COUNT);

        // Write across a 32-byte slot boundary (bytes 28..44)
        let msg = b"baosk-rram-hello";
        storage.write_bytes(28, msg).unwrap();
        assert_eq!(storage.read_bytes(28, msg.len()).unwrap(), msg);
        // Neighboring bytes remain erased (0xFF)
        assert_eq!(storage.read_bytes(27, 1).unwrap(), [0xFF]);
        assert_eq!(storage.read_bytes(28 + msg.len(), 1).unwrap(), [0xFF]);

        // Erase page 0 restores 0xFF and only writes the 2 dirty slots (eliding 62 clean slots)
        let writes_before_erase = storage.backend().write_count();
        storage.erase_page(0).unwrap();
        assert_eq!(storage.backend().write_count() - writes_before_erase, 2);
        assert_eq!(
            storage.read_bytes(28, msg.len()).unwrap(),
            vec![0xFF; msg.len()]
        );
    }

    #[test]
    fn dabao_44k_geometry_and_crud_across_reboot() {
        let backend = MemSlotBackend::new_dabao_default();
        let mut store = RramKvStore::open(backend).unwrap();

        // Verify exact Dabao 44 KiB wasefire-store geometry math:
        // N = 22 pages, P = 512 words/page, Q = 510, M = 256 -> C = 21*509 - 256 - 22 = 10_411 words.
        assert_eq!(store.max_value_length(), 1023);
        let cap = store.capacity().unwrap();
        assert_eq!(cap.total(), 10_411);
        assert_eq!(cap.used(), 0);

        // Insert, overwrite, find, iter, remove.
        store.insert(keys::AAGUID, &[0xBA; 16]).unwrap();
        store.insert(keys::GLOBAL_SIGNATURE_COUNTER, &42u32.to_ne_bytes()).unwrap();
        store.insert(keys::CREDENTIALS.start, &[0xE3; 158]).unwrap();
        assert_eq!(store.find(keys::AAGUID).unwrap(), Some(vec![0xBA; 16]));

        // Simulate power cycle: extract raw RRAM backend and open fresh store.
        let backend = store.into_backend();
        assert!(backend.write_count() > 0);
        let mut reopened = RramKvStore::open(backend).unwrap();

        assert_eq!(reopened.find(keys::AAGUID).unwrap(), Some(vec![0xBA; 16]));
        assert_eq!(
            reopened.find(keys::GLOBAL_SIGNATURE_COUNTER).unwrap(),
            Some(42u32.to_ne_bytes().to_vec())
        );
        assert_eq!(
            reopened.find(keys::CREDENTIALS.start).unwrap(),
            Some(vec![0xE3; 158])
        );

        let mut present: Vec<usize> = reopened.iter().unwrap().map(Result::unwrap).collect();
        present.sort_unstable();
        assert_eq!(
            present,
            vec![
                keys::AAGUID,
                keys::CREDENTIALS.start,
                keys::GLOBAL_SIGNATURE_COUNTER
            ]
        );

        // Enforce bounds -> InvalidArgument -> CTAP2_ERR_VENDOR_INTERNAL_ERROR.
        assert_eq!(
            reopened.insert(4096, b"oob"),
            Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR)
        );
        assert_eq!(
            reopened.insert(100, &[0u8; 1024]),
            Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR)
        );
    }

    #[test]
    fn wasefire_storage_enforces_alignment_and_bounds() {
        let backend = MemSlotBackend::new_dabao_default();
        let mut storage = RramPageStorage::new_default(backend).unwrap();

        assert_eq!(
            storage.write_slice(StorageIndex { page: 0, byte: 2 }, &[0u8; 4]),
            Err(WasefireStorageError::NotAligned)
        );
        assert_eq!(
            storage.write_slice(StorageIndex { page: 0, byte: 0 }, &[0u8; 3]),
            Err(WasefireStorageError::NotAligned)
        );
        assert_eq!(
            storage.write_slice(
                StorageIndex {
                    page: layout::VIRTUAL_PAGE_COUNT,
                    byte: 0
                },
                &[0u8; 4]
            ),
            Err(WasefireStorageError::OutOfBounds)
        );
        assert_eq!(
            storage.read_slice(StorageIndex { page: 0, byte: 2044 }, 8),
            Err(WasefireStorageError::OutOfBounds)
        );
    }
}
