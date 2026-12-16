//! Persistent key-value storage abstraction ([`PivStore`]), in-memory host
//! implementation ([`MemPivStore`]), and encrypted `dabaoski-store` RRAM adapter
//! ([`RramPivStore`]) targeting `xous-core-keysize`'s dedicated second 256 KiB
//! bank (`slots 9,728..17,920`, `64 × 4,096 B` pages) with automatic 995 B
//! certificate sharding.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::slots::{
    OBJ_CARD_CAPABILITY_CONTAINER, OBJ_CERT_9A, OBJ_CERT_9C, OBJ_CERT_9D, OBJ_CERT_9E, OBJ_CHUID,
    OBJ_DISCOVERY, OBJ_KEY_HISTORY, OBJ_PRINTED_INFO, PinPolicy, PivAlgorithm, PivSlot,
    TouchPolicy,
};

/// Dedicated second 256 KiB RRAM bank start in `xous-core-keysize` (inclusive).
///
/// Completely disjoint from stock `0..1,536` (BIO + 44 KiB FIDO2) and
/// `keysize-256k` FIDO2 `1,536..9,728`.
pub const PIV_SLOT_START: usize = 9_728;

/// Dedicated second 256 KiB RRAM bank end in `xous-core-keysize` (exclusive).
pub const PIV_SLOT_END: usize = 17_920;

/// Number of 32-byte RRAM slots reserved for PIV (`8,192` slots = `256 KiB`).
pub const PIV_SLOT_COUNT: usize = PIV_SLOT_END - PIV_SLOT_START;

/// Virtual page size in bytes for `wasefire-store` over the 256 KiB PIV bank
/// (`64 × 4,096 B` = exact `wasefire-store 0.2.4` single-bank maximum = `64,003` usable words).
pub const PIV_PAGE_SIZE: usize = 4_096;

/// Maximum plaintext bytes per encrypted `wasefire-store` KV entry
/// (`1023 B` entry ceiling − `12 B` nonce − `16 B` Poly1305 tag = `995 B`).
pub const PIV_SHARD_PLAINTEXT_LEN: usize = 995;

/// Number of KV shards reserved per PIV data/certificate object (`4 × 995 B = 3,980 B`).
pub const PIV_SHARDS_PER_OBJECT: u16 = 4;

/// Maximum serialized PIV data object / X.509 certificate length in bytes (`3,980 B`).
pub const MAX_PIV_OBJECT_LEN: usize =
    PIV_SHARD_PLAINTEXT_LEN * (PIV_SHARDS_PER_OBJECT as usize);

// Compile-time safety assertions guaranteeing zero RRAM overlap with BIO/FIDO2 banks.
const _: () = {
    assert!(PIV_SLOT_START == 9_728);
    assert!(PIV_SLOT_END == 17_920);
    assert!(PIV_SLOT_COUNT == 8_192);
    assert!(PIV_SLOT_COUNT * 32 == 256 * 1024);
    assert!((PIV_SLOT_START * 32).is_multiple_of(4096));
    assert!((PIV_SLOT_COUNT * 32).is_multiple_of(PIV_PAGE_SIZE));
    assert!((PIV_SLOT_COUNT * 32) / PIV_PAGE_SIZE == 64);
};

/// Logical KV keys in [`PivStore`] (all well within `wasefire-store`'s `0..4096` key range).
pub mod kv_keys {
    pub const PIN_META: u16 = 1;
    pub const PUK_META: u16 = 2;
    pub const MGMT_KEY: u16 = 3;
    pub const SERIAL: u16 = 4;

    pub const SLOT_9A: u16 = 10;
    pub const SLOT_9C: u16 = 11;
    pub const SLOT_9D: u16 = 12;
    pub const SLOT_9E: u16 = 13;

    // 4 consecutive shard keys per data object (`base .. base + 4`)
    pub const OBJ_BASE_CHUID: u16 = 100;
    pub const OBJ_BASE_CCC: u16 = 104;
    pub const OBJ_BASE_DISCOVERY: u16 = 108;
    pub const OBJ_BASE_KEY_HISTORY: u16 = 112;
    pub const OBJ_BASE_PRINTED_INFO: u16 = 116;
    pub const OBJ_BASE_CERT_9A: u16 = 120;
    pub const OBJ_BASE_CERT_9C: u16 = 124;
    pub const OBJ_BASE_CERT_9D: u16 = 128;
    pub const OBJ_BASE_CERT_9E: u16 = 132;
}

/// Map a PIV asymmetric slot to its metadata KV key.
pub const fn slot_kv_key(slot: PivSlot) -> Option<u16> {
    match slot {
        PivSlot::Authentication => Some(kv_keys::SLOT_9A),
        PivSlot::Signature => Some(kv_keys::SLOT_9C),
        PivSlot::KeyManagement => Some(kv_keys::SLOT_9D),
        PivSlot::CardAuth => Some(kv_keys::SLOT_9E),
        PivSlot::CardManagement => None,
    }
}

/// Map a supported NIST SP 800-73 data object tag to its base KV shard key.
pub const fn object_base_kv_key(tag: u32) -> Option<u16> {
    match tag {
        OBJ_CHUID => Some(kv_keys::OBJ_BASE_CHUID),
        OBJ_CARD_CAPABILITY_CONTAINER => Some(kv_keys::OBJ_BASE_CCC),
        OBJ_DISCOVERY => Some(kv_keys::OBJ_BASE_DISCOVERY),
        OBJ_KEY_HISTORY => Some(kv_keys::OBJ_BASE_KEY_HISTORY),
        OBJ_PRINTED_INFO => Some(kv_keys::OBJ_BASE_PRINTED_INFO),
        OBJ_CERT_9A => Some(kv_keys::OBJ_BASE_CERT_9A),
        OBJ_CERT_9C => Some(kv_keys::OBJ_BASE_CERT_9C),
        OBJ_CERT_9D => Some(kv_keys::OBJ_BASE_CERT_9D),
        OBJ_CERT_9E => Some(kv_keys::OBJ_BASE_CERT_9E),
        _ => None,
    }
}

/// Errors returned by [`PivStore`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PivStoreError {
    Full,
    Corrupted,
    IoError,
    InvalidArgument,
}

/// Persistent KV interface required by [`crate::PivApplet`].
pub trait PivStore {
    fn get(&self, key: u16) -> Result<Option<Vec<u8>>, PivStoreError>;
    fn put(&mut self, key: u16, value: &[u8]) -> Result<(), PivStoreError>;
    fn delete(&mut self, key: u16) -> Result<(), PivStoreError>;
    fn clear_all(&mut self) -> Result<(), PivStoreError>;
}

/// Read a potentially multi-shard PIV data object (up to [`MAX_PIV_OBJECT_LEN`] bytes).
pub fn read_sharded_object<S: PivStore>(
    store: &S,
    base_key: u16,
) -> Result<Option<Vec<u8>>, PivStoreError> {
    let Some(first) = store.get(base_key)? else {
        return Ok(None);
    };
    let mut out = Vec::with_capacity(first.len());
    out.extend_from_slice(&first);
    if first.len() < PIV_SHARD_PLAINTEXT_LEN {
        return Ok(Some(out));
    }
    for i in 1..PIV_SHARDS_PER_OBJECT {
        let Some(chunk) = store.get(base_key + i)? else {
            break;
        };
        let chunk_len = chunk.len();
        out.extend_from_slice(&chunk);
        if chunk_len < PIV_SHARD_PLAINTEXT_LEN {
            break;
        }
    }
    Ok(Some(out))
}

/// Write a potentially multi-shard PIV data object (up to [`MAX_PIV_OBJECT_LEN`] bytes),
/// removing any stale trailing shards if the object shrank.
pub fn write_sharded_object<S: PivStore>(
    store: &mut S,
    base_key: u16,
    data: &[u8],
) -> Result<(), PivStoreError> {
    if data.len() > MAX_PIV_OBJECT_LEN {
        return Err(PivStoreError::InvalidArgument);
    }
    if data.is_empty() {
        for i in 0..PIV_SHARDS_PER_OBJECT {
            store.delete(base_key + i)?;
        }
        return Ok(());
    }
    let mut offset = 0usize;
    for i in 0..PIV_SHARDS_PER_OBJECT {
        let rem = data.len().saturating_sub(offset);
        if rem == 0 {
            store.delete(base_key + i)?;
        } else {
            let take = rem.min(PIV_SHARD_PLAINTEXT_LEN);
            store.put(base_key + i, &data[offset..offset + take])?;
            offset += take;
        }
    }
    Ok(())
}

/// Serialized PIN or PUK record: `[salt(16) || sha256(salt || padded_secret)(32) || retries(1) || max_retries(1)]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinRecord {
    pub salt: [u8; 16],
    pub hash: [u8; 32],
    pub retries: u8,
    pub max_retries: u8,
}

impl PinRecord {
    pub const ENCODED_LEN: usize = 50;

    pub fn encode(&self) -> [u8; Self::ENCODED_LEN] {
        let mut out = [0u8; Self::ENCODED_LEN];
        out[0..16].copy_from_slice(&self.salt);
        out[16..48].copy_from_slice(&self.hash);
        out[48] = self.retries;
        out[49] = self.max_retries;
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, PivStoreError> {
        if bytes.len() != Self::ENCODED_LEN {
            return Err(PivStoreError::Corrupted);
        }
        let mut salt = [0u8; 16];
        let mut hash = [0u8; 32];
        salt.copy_from_slice(&bytes[0..16]);
        hash.copy_from_slice(&bytes[16..48]);
        Ok(Self {
            salt,
            hash,
            retries: bytes[48],
            max_retries: bytes[49],
        })
    }
}

/// Persisted asymmetric slot metadata + opaque wrapped key handle + SEC1 uncompressed public key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotRecord {
    pub alg: PivAlgorithm,
    pub pin_policy: PinPolicy,
    pub touch_policy: TouchPolicy,
    pub handle: Vec<u8>,
    pub pubkey_sec1: Vec<u8>,
}

impl SlotRecord {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(5 + self.handle.len() + self.pubkey_sec1.len());
        out.push(self.alg as u8);
        out.push(self.pin_policy as u8);
        out.push(self.touch_policy as u8);
        out.push(self.handle.len() as u8);
        out.extend_from_slice(&self.handle);
        out.push(self.pubkey_sec1.len() as u8);
        out.extend_from_slice(&self.pubkey_sec1);
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, PivStoreError> {
        if bytes.len() < 5 {
            return Err(PivStoreError::Corrupted);
        }
        let alg = PivAlgorithm::from_u8(bytes[0]).ok_or(PivStoreError::Corrupted)?;
        let pin_policy = PinPolicy::from_u8(bytes[1]).ok_or(PivStoreError::Corrupted)?;
        let touch_policy = TouchPolicy::from_u8(bytes[2]).ok_or(PivStoreError::Corrupted)?;
        let handle_len = bytes[3] as usize;
        let pub_len_idx = 4 + handle_len;
        if pub_len_idx >= bytes.len() {
            return Err(PivStoreError::Corrupted);
        }
        let pub_len = bytes[pub_len_idx] as usize;
        if pub_len_idx + 1 + pub_len != bytes.len() {
            return Err(PivStoreError::Corrupted);
        }
        Ok(Self {
            alg,
            pin_policy,
            touch_policy,
            handle: bytes[4..pub_len_idx].to_vec(),
            pubkey_sec1: bytes[pub_len_idx + 1..].to_vec(),
        })
    }
}

/// In-memory [`PivStore`] for fast unit tests.
#[derive(Clone, Debug, Default)]
pub struct MemPivStore {
    entries: BTreeMap<u16, Vec<u8>>,
}

impl MemPivStore {
    pub const fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl PivStore for MemPivStore {
    fn get(&self, key: u16) -> Result<Option<Vec<u8>>, PivStoreError> {
        Ok(self.entries.get(&key).cloned())
    }

    fn put(&mut self, key: u16, value: &[u8]) -> Result<(), PivStoreError> {
        if value.len() > PIV_SHARD_PLAINTEXT_LEN {
            return Err(PivStoreError::InvalidArgument);
        }
        self.entries.insert(key, value.to_vec());
        Ok(())
    }

    fn delete(&mut self, key: u16) -> Result<(), PivStoreError> {
        self.entries.remove(&key);
        Ok(())
    }

    fn clear_all(&mut self) -> Result<(), PivStoreError> {
        self.entries.clear();
        Ok(())
    }
}

#[cfg(feature = "rram-store")]
mod rram_impl {
    use super::*;

    use dabaoski_crypto::EntropySource;
    use dabaoski_store::opensk::api::persist::Persist as _;
    use dabaoski_store::opensk::ctap::status_code::Ctap2StatusCode;
    use dabaoski_store::{EncryptedPersist, RramKvStore, SLOT_SIZE, SlotBackend, StoreError, WrappingKey};

    /// Translates relative PIV slots (`0..PIV_SLOT_COUNT`) into a dedicated slice
    /// (`slot_start..slot_start + slot_count`) of an outer [`SlotBackend`]
    /// (e.g., a full 17,920-slot `MemSlotBackend` simulating `xous-core-keysize`).
    #[derive(Clone, Debug)]
    pub struct PartitionedSlotBackend<B> {
        inner: B,
        slot_start: usize,
        slot_count: usize,
    }

    impl<B: SlotBackend> PartitionedSlotBackend<B> {
        /// Create a partitioned view over `slot_start..slot_start + slot_count`.
        pub fn new(inner: B, slot_start: usize, slot_count: usize) -> Option<Self> {
            let end = slot_start.checked_add(slot_count)?;
            if end > inner.slot_count() {
                return None;
            }
            Some(Self {
                inner,
                slot_start,
                slot_count,
            })
        }

        /// Create the canonical PIV second-bank view (`slots 9,728..17,920`).
        pub fn new_piv_bank(inner: B) -> Option<Self> {
            Self::new(inner, PIV_SLOT_START, PIV_SLOT_COUNT)
        }

        pub fn inner(&self) -> &B {
            &self.inner
        }

        pub fn into_inner(self) -> B {
            self.inner
        }
    }

    impl<B: SlotBackend> SlotBackend for PartitionedSlotBackend<B> {
        fn slot_count(&self) -> usize {
            self.slot_count
        }

        fn read_slot(&self, index: usize) -> Result<[u8; SLOT_SIZE], StoreError> {
            if index >= self.slot_count {
                return Err(StoreError::OutOfBounds {
                    index,
                    count: self.slot_count,
                });
            }
            self.inner.read_slot(self.slot_start + index)
        }

        fn write_slot(&mut self, index: usize, data: &[u8; SLOT_SIZE]) -> Result<(), StoreError> {
            if index >= self.slot_count {
                return Err(StoreError::OutOfBounds {
                    index,
                    count: self.slot_count,
                });
            }
            self.inner.write_slot(self.slot_start + index, data)
        }
    }

    fn map_ctap_err(err: Ctap2StatusCode) -> PivStoreError {
        match err {
            Ctap2StatusCode::CTAP2_ERR_KEY_STORE_FULL => PivStoreError::Full,
            Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR => PivStoreError::InvalidArgument,
            _ => PivStoreError::IoError,
        }
    }

    /// Encrypted crash-safe `wasefire-store` PIV store backed by `dabaoski-store`'s
    /// [`EncryptedPersist`] + [`RramKvStore`] over the 256 KiB (`64 × 4,096 B`) PIV RRAM bank.
    pub struct RramPivStore<B: SlotBackend, R: EntropySource> {
        inner: EncryptedPersist<RramKvStore<B>, R>,
    }

    impl<B: SlotBackend, R: EntropySource> RramPivStore<B, R> {
        /// Open or initialize an encrypted `64 × 4,096 B` PIV store over `backend`.
        pub fn open(
            backend: B,
            wrapping_key: &WrappingKey,
            rng: R,
        ) -> Result<Self, (StoreError, B)> {
            let kv = RramKvStore::open_with_page_size(backend, PIV_PAGE_SIZE)?;
            Ok(Self {
                inner: EncryptedPersist::new(kv, wrapping_key, rng),
            })
        }

        /// Consume this store (zeroizing the AEAD key) and return the underlying [`SlotBackend`].
        pub fn into_backend(self) -> B {
            self.inner.into_inner().into_backend()
        }

        /// Borrow the underlying [`RramKvStore`] for telemetry/capacity checks.
        pub fn kv(&self) -> &RramKvStore<B> {
            self.inner.inner()
        }
    }

    impl<B: SlotBackend, R: EntropySource> PivStore for RramPivStore<B, R> {
        fn get(&self, key: u16) -> Result<Option<Vec<u8>>, PivStoreError> {
            self.inner.find(key as usize).map_err(map_ctap_err)
        }

        fn put(&mut self, key: u16, value: &[u8]) -> Result<(), PivStoreError> {
            self.inner
                .insert(key as usize, value)
                .map_err(map_ctap_err)
        }

        fn delete(&mut self, key: u16) -> Result<(), PivStoreError> {
            self.inner.remove(key as usize).map_err(map_ctap_err)
        }

        fn clear_all(&mut self) -> Result<(), PivStoreError> {
            self.inner
                .inner_mut()
                .clear(0)
                .map_err(|_| PivStoreError::IoError)
        }
    }
}

#[cfg(feature = "rram-store")]
pub use rram_impl::{PartitionedSlotBackend, RramPivStore};
