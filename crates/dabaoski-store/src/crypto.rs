//! At-rest authenticated encryption layer for Dabao RRAM persistence (`baosk-llj.3`).
//!
//! On Dabao (Baochip-1x), Xous `keystore` exposes `APPLICATION` RRAM slots (`384..1920`)
//! with `PartitionAccess::Open` — meaning any Xous process can read or overwrite raw
//! 32-byte slots. [`EncryptedPersist`] wraps any [`opensk::api::persist::Persist`]
//! backend with **ChaCha20-Poly1305 (RFC 8439)** authenticated encryption:
//!
//! - **Key**: 32-byte chip-bound wrapping key ([`WrappingKey`]), derived from Dabao's
//!   `keystore` (`ROOT_SEED` / `UUID`) on hardware and zeroized on drop.
//! - **Nonce**: fresh 12-byte random nonce per write drawn from [`dabaoski_crypto::EntropySource`].
//! - **AAD**: `b"baosk-store-v1\0\0" || (key as u32).to_le_bytes()` (20 bytes), cryptographically
//!   binding each ciphertext to its OpenSK logical key index so raw RRAM slot swaps between
//!   keys (e.g., swapping PIN, counter, or credential entries) fail tag verification.
//! - **Tag**: 16-byte Poly1305 authentication tag.
//! - **Wire format**: `[ nonce (12 B) || ciphertext (N B) || tag (16 B) ]` (`N + 28` bytes).
//! - **Max plaintext length**: `1023 - 28 = 995` bytes (under `wasefire-store`'s 1023 B entry cap).
//!
//! ChaCha20-Poly1305 was chosen over AES-GCM because it is constant-time on Baochip-1x's
//! RV32IMAC core without hardware AES/CLMUL table side channels, adds minimal code size,
//! and shares `cipher 0.5` / `zeroize 1.x` cleanly with OpenSK's dependency graph.

use alloc::borrow::Cow;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp;
use core::fmt;

use dabaoski_crypto::EntropySource;
use chacha20poly1305::aead::inout::InOutBuf;
use chacha20poly1305::{AeadInOut, ChaCha20Poly1305, Key, KeyInit, Nonce, Tag};
use opensk::api::persist::{LargeBlobBuffer, Persist, PersistIter, keys};
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::api::{MAX_KV_KEY, MAX_KV_VALUE_LEN};

/// ChaCha20-Poly1305 wrapping key length in bytes (256 bits).
pub const KEY_LEN: usize = 32;

/// ChaCha20-Poly1305 nonce length in bytes (96 bits).
pub const NONCE_LEN: usize = 12;

/// Poly1305 authentication tag length in bytes (128 bits).
pub const TAG_LEN: usize = 16;

/// Per-entry AEAD framing overhead in bytes (`12 B nonce + 16 B tag = 28 B`).
pub const AEAD_OVERHEAD: usize = NONCE_LEN + TAG_LEN;

/// Maximum plaintext value length in bytes that fits under `wasefire-store`'s
/// 1023-byte entry limit after adding [`AEAD_OVERHEAD`] (`1023 - 28 = 995` B).
pub const MAX_ENCRYPTED_PLAINTEXT_LEN: usize = MAX_KV_VALUE_LEN - AEAD_OVERHEAD;

/// Plaintext byte capacity of each OpenSK `LARGE_BLOB_SHARDS` key (`2000..2004`)
/// when stored through [`EncryptedPersist`] (`995` B plaintext -> `1023` B ciphertext).
pub const ENCRYPTED_LARGE_BLOB_SHARD_LEN: usize = MAX_ENCRYPTED_PLAINTEXT_LEN;

/// Maximum serialized CTAP 2.1 `largeBlobs` array size that fits across OpenSK's
/// 4 `LARGE_BLOB_SHARDS` keys (`2000..2004`) under [`EncryptedPersist`]:
/// `4 * 995 = 3,980` bytes (each full shard encrypts to the exact `1023`-byte
/// `wasefire-store` entry cap).
pub const MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE: usize =
    ENCRYPTED_LARGE_BLOB_SHARD_LEN * (keys::LARGE_BLOB_SHARDS.end - keys::LARGE_BLOB_SHARDS.start);

/// Read a sharded CTAP 2.1 `largeBlobs` slice from `store` using `shard_len`-byte shards
/// across `opensk::api::persist::keys::LARGE_BLOB_SHARDS`.
///
/// Mirrors OpenSK's default `Persist::get_large_blob` logic while honoring a custom
/// `shard_len` (specifically [`ENCRYPTED_LARGE_BLOB_SHARD_LEN`] = `995` B so encrypted
/// writes never trip `wasefire-store`'s `1023`-byte entry cap).
pub fn get_large_blob_sharded<'a, P: Persist>(
    store: &P,
    mut offset: usize,
    byte_count: usize,
    buffer: Option<&'a LargeBlobBuffer>,
    shard_len: usize,
) -> CtapResult<Option<Cow<'a, [u8]>>> {
    if let Some(buffer) = buffer {
        let start = cmp::min(offset, buffer.len());
        let end = cmp::min(offset.saturating_add(byte_count), buffer.len());
        return Ok(Some(Cow::from(&buffer[start..end])));
    }
    let mut result = Vec::with_capacity(byte_count);
    for key in keys::LARGE_BLOB_SHARDS {
        let value = store.find(key)?.unwrap_or_default();
        if key == keys::LARGE_BLOB_SHARDS.start && value.is_empty() {
            return Ok(None);
        }
        if offset < value.len() {
            let end = cmp::min(offset.saturating_add(byte_count - result.len()), value.len());
            result.extend_from_slice(&value[offset..end]);
        }
        if result.len() == byte_count || value.len() < shard_len {
            break;
        }
        offset = offset.saturating_sub(shard_len);
    }
    Ok(Some(Cow::from(result)))
}

/// Commit a serialized CTAP 2.1 `largeBlobs` array to `store` using `shard_len`-byte
/// shards across `opensk::api::persist::keys::LARGE_BLOB_SHARDS`, enforcing `max_size`.
pub fn commit_large_blob_sharded<P: Persist>(
    store: &mut P,
    buffer: &LargeBlobBuffer,
    shard_len: usize,
    max_size: usize,
) -> CtapResult<()> {
    let shard_capacity =
        shard_len.saturating_mul(keys::LARGE_BLOB_SHARDS.end - keys::LARGE_BLOB_SHARDS.start);
    let effective_max = cmp::min(max_size, shard_capacity);
    if buffer.len() > effective_max {
        return Err(Ctap2StatusCode::CTAP2_ERR_LARGE_BLOB_STORAGE_FULL);
    }
    let mut offset = 0;
    for key in keys::LARGE_BLOB_SHARDS {
        let cur_len = cmp::min(buffer.len().saturating_sub(offset), shard_len);
        let slice = &buffer[offset..offset + cur_len];
        if slice.is_empty() {
            store.remove(key)?;
        } else {
            store.insert(key, slice)?;
        }
        offset += cur_len;
    }
    Ok(())
}

/// Domain separation prefix bound into every entry's AEAD AAD.
const AAD_DOMAIN: &[u8; 16] = b"baosk-store-v1\0\0";

/// Zeroize a mutable byte slice in-place (compiler-barriered via `zeroize`).
pub fn zeroize_bytes(buf: &mut [u8]) {
    buf.zeroize();
}

/// 32-byte chip-bound wrapping key zeroized automatically on drop.
#[derive(Clone, PartialEq, Eq)]
pub struct WrappingKey {
    bytes: [u8; KEY_LEN],
}

impl WrappingKey {
    /// Wrap raw 32-byte key material (derived from Dabao `keystore` on hardware).
    pub const fn new(bytes: [u8; KEY_LEN]) -> Self {
        Self { bytes }
    }

    /// Borrow the raw key bytes.
    pub const fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.bytes
    }
}

impl Zeroize for WrappingKey {
    fn zeroize(&mut self) {
        self.bytes.zeroize();
    }
}

impl Drop for WrappingKey {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl ZeroizeOnDrop for WrappingKey {}

impl fmt::Debug for WrappingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WrappingKey([REDACTED])")
    }
}

/// Authenticated-encryption wrapper around any [`Persist`] backend.
///
/// Encrypts every `insert(key, value)` with a fresh random 12-byte nonce and authenticates
/// the OpenSK integer `key` via AEAD AAD. `ChaCha20Poly1305` zeroizes its internal 32-byte
/// key material automatically on drop (via `chacha20poly1305/zeroize`).
#[derive(Debug)]
pub struct EncryptedPersist<P, R> {
    inner: P,
    cipher: ChaCha20Poly1305,
    rng: R,
}

impl<P, R> EncryptedPersist<P, R> {
    /// Wrap `inner` using `key` and entropy source `rng` for per-write nonces.
    pub fn new(inner: P, key: &WrappingKey, rng: R) -> Self {
        Self::from_raw_key(inner, key.as_bytes(), rng)
    }

    /// Wrap `inner` using a raw 32-byte wrapping key and entropy source `rng`.
    pub fn from_raw_key(inner: P, key: &[u8; KEY_LEN], rng: R) -> Self {
        let mut key_arr = Key::from(*key);
        let cipher = ChaCha20Poly1305::new(&key_arr);
        key_arr.as_mut_slice().zeroize();
        Self { inner, cipher, rng }
    }

    /// Borrow the underlying [`Persist`] store.
    pub const fn inner(&self) -> &P {
        &self.inner
    }

    /// Mutably borrow the underlying [`Persist`] store.
    pub fn inner_mut(&mut self) -> &mut P {
        &mut self.inner
    }

    /// Consume this wrapper (zeroizing the AEAD key) and return the underlying store.
    pub fn into_inner(self) -> P {
        self.inner
    }

    /// Consume this wrapper (zeroizing the AEAD key) and return `(inner, rng)`.
    pub fn into_parts(self) -> (P, R) {
        (self.inner, self.rng)
    }

    /// Borrow the entropy source.
    pub const fn rng(&self) -> &R {
        &self.rng
    }

    /// Mutably borrow the entropy source.
    pub fn rng_mut(&mut self) -> &mut R {
        &mut self.rng
    }

    /// Maximum plaintext value length supported by this encrypted store (`995` bytes).
    pub const fn max_plaintext_len(&self) -> usize {
        MAX_ENCRYPTED_PLAINTEXT_LEN
    }
}

fn build_aad(key: usize) -> CtapResult<[u8; 20]> {
    if key > MAX_KV_KEY {
        return Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR);
    }
    let mut aad = [0u8; 20];
    aad[..16].copy_from_slice(AAD_DOMAIN);
    aad[16..20].copy_from_slice(&(key as u32).to_le_bytes());
    Ok(aad)
}

impl<P: Persist, R: EntropySource> Persist for EncryptedPersist<P, R> {
    fn find(&self, key: usize) -> CtapResult<Option<Vec<u8>>> {
        let aad = build_aad(key)?;
        let Some(blob) = self.inner.find(key)? else {
            return Ok(None);
        };
        if blob.len() < AEAD_OVERHEAD {
            return Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE);
        }

        let nonce_bytes: [u8; NONCE_LEN] = blob[..NONCE_LEN]
            .try_into()
            .map_err(|_| Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE)?;
        let nonce = Nonce::from(nonce_bytes);

        let ct_end = blob.len() - TAG_LEN;
        let tag_bytes: [u8; TAG_LEN] = blob[ct_end..]
            .try_into()
            .map_err(|_| Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE)?;
        let tag = Tag::from(tag_bytes);

        let mut plaintext = blob[NONCE_LEN..ct_end].to_vec();
        if self
            .cipher
            .decrypt_inout_detached(&nonce, &aad, InOutBuf::from(plaintext.as_mut_slice()), &tag)
            .is_err()
        {
            plaintext.zeroize();
            return Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE);
        }

        Ok(Some(plaintext))
    }

    fn insert(&mut self, key: usize, value: &[u8]) -> CtapResult<()> {
        let aad = build_aad(key)?;
        if value.len() > MAX_ENCRYPTED_PLAINTEXT_LEN {
            return Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR);
        }

        let mut nonce_bytes = [0u8; NONCE_LEN];
        self.rng.fill_random(&mut nonce_bytes);
        let nonce = Nonce::from(nonce_bytes);

        let mut blob = vec![0u8; NONCE_LEN + value.len() + TAG_LEN];
        blob[..NONCE_LEN].copy_from_slice(&nonce_bytes);
        blob[NONCE_LEN..NONCE_LEN + value.len()].copy_from_slice(value);

        let tag = self
            .cipher
            .encrypt_inout_detached(
                &nonce,
                &aad,
                InOutBuf::from(&mut blob[NONCE_LEN..NONCE_LEN + value.len()]),
            )
            .map_err(|_| Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR)?;
        blob[NONCE_LEN + value.len()..].copy_from_slice(tag.as_slice());

        nonce_bytes.zeroize();
        self.inner.insert(key, &blob)
    }

    fn remove(&mut self, key: usize) -> CtapResult<()> {
        if key > MAX_KV_KEY {
            return Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR);
        }
        self.inner.remove(key)
    }

    fn iter(&self) -> CtapResult<PersistIter<'_>> {
        self.inner.iter()
    }

    fn get_large_blob<'a>(
        &self,
        offset: usize,
        byte_count: usize,
        buffer: Option<&'a LargeBlobBuffer>,
    ) -> CtapResult<Option<Cow<'a, [u8]>>> {
        get_large_blob_sharded(
            self,
            offset,
            byte_count,
            buffer,
            ENCRYPTED_LARGE_BLOB_SHARD_LEN,
        )
    }

    fn commit_large_blob_array(&mut self, buffer: &LargeBlobBuffer) -> CtapResult<()> {
        commit_large_blob_sharded(
            self,
            buffer,
            ENCRYPTED_LARGE_BLOB_SHARD_LEN,
            MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemSlotBackend, RramKvStore};
    use dabaoski_crypto::TestEntropy;
    use opensk::api::persist::keys;

    fn test_key(seed: u8) -> WrappingKey {
        WrappingKey::new([seed; KEY_LEN])
    }

    #[test]
    fn encrypt_decrypt_roundtrip_empty_and_max_plaintext() {
        let backend = MemSlotBackend::new_dabao_default();
        let raw = RramKvStore::open(backend).unwrap();
        let key = test_key(0x5A);
        let mut store = EncryptedPersist::new(raw, &key, TestEntropy::new(1));

        // Empty value (used by RESET_COMPLETION, ALWAYS_UV, FORCE_PIN_CHANGE)
        store.insert(keys::ALWAYS_UV, &[]).unwrap();
        assert_eq!(store.find(keys::ALWAYS_UV).unwrap(), Some(Vec::new()));
        // Raw ciphertext on RRAM is 28 bytes (12 B nonce + 16 B tag)
        assert_eq!(
            store.inner().find(keys::ALWAYS_UV).unwrap().unwrap().len(),
            AEAD_OVERHEAD
        );

        // Realistic ES384 credential (158 B) -> 186 B ciphertext
        let cred = vec![0x38; 158];
        store.insert(keys::CREDENTIALS.start, &cred).unwrap();
        let raw_ct = store
            .inner()
            .find(keys::CREDENTIALS.start)
            .unwrap()
            .unwrap();
        assert_eq!(raw_ct.len(), 158 + AEAD_OVERHEAD);
        assert_ne!(&raw_ct[NONCE_LEN..NONCE_LEN + 158], cred.as_slice());
        assert_eq!(store.find(keys::CREDENTIALS.start).unwrap(), Some(cred));

        // Exact maximum plaintext length (995 B -> 1023 B stored)
        let max_pt: Vec<u8> = (0..MAX_ENCRYPTED_PLAINTEXT_LEN)
            .map(|i| (i & 0xFF) as u8)
            .collect();
        store.insert(keys::ATTESTATION_CERTIFICATE, &max_pt).unwrap();
        assert_eq!(
            store.find(keys::ATTESTATION_CERTIFICATE).unwrap(),
            Some(max_pt)
        );

        // One byte over max plaintext length is rejected cleanly
        let too_large = vec![0xAA; MAX_ENCRYPTED_PLAINTEXT_LEN + 1];
        assert_eq!(
            store.insert(keys::ATTESTATION_CERTIFICATE, &too_large),
            Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR)
        );
    }

    #[test]
    fn tamper_single_bit_in_rram_and_key_swap_fail_authentication() {
        let backend = MemSlotBackend::new_dabao_default();
        let raw = RramKvStore::open(backend).unwrap();
        let key = test_key(0xC3);
        let mut store = EncryptedPersist::new(raw, &key, TestEntropy::new(42));

        let pin_data = b"secret-pin-hash!";
        let cred_data = [0xEE; 158];
        store.insert(keys::PIN_PROPERTIES, pin_data).unwrap();
        store.insert(keys::CREDENTIALS.start, &cred_data).unwrap();

        // 1. Key-swap attack: copy encrypted blob from CREDENTIALS.start onto PIN_PROPERTIES
        let cred_blob = store
            .inner()
            .find(keys::CREDENTIALS.start)
            .unwrap()
            .unwrap();
        store
            .inner_mut()
            .insert(keys::PIN_PROPERTIES, &cred_blob)
            .unwrap();
        assert_eq!(
            store.find(keys::PIN_PROPERTIES),
            Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE),
            "swapping encrypted blobs across keys must fail AAD authentication"
        );
        // Restore original PIN_PROPERTIES for the bit-flip test
        store.insert(keys::PIN_PROPERTIES, pin_data).unwrap();

        // 2. Wrong wrapping key fails authentication after reboot
        let raw_backend = store.into_inner().into_backend();
        let reopened_wrong = EncryptedPersist::new(
            RramKvStore::open(raw_backend.clone()).unwrap(),
            &test_key(0xFF),
            TestEntropy::new(99),
        );
        assert_eq!(
            reopened_wrong.find(keys::CREDENTIALS.start),
            Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE)
        );

        // 3. Flip 1 bit inside the stored ciphertext in raw MemSlotBackend
        let mut tampered_backend = raw_backend;
        // Locate the ciphertext bytes directly in the raw RRAM slots
        let flat: Vec<u8> = tampered_backend
            .slots()
            .iter()
            .flat_map(|s| s.iter().copied())
            .collect();
        let offset = flat
            .windows(cred_blob.len())
            .position(|w| w == cred_blob.as_slice())
            .expect("ciphertext must exist in raw RRAM slots");
        // Flip 1 bit in the middle of the ciphertext payload (after the 12-byte nonce)
        tampered_backend.flip_bit(offset + NONCE_LEN + 20, 3).unwrap();

        let reopened_tampered = EncryptedPersist::new(
            RramKvStore::open(tampered_backend).unwrap(),
            &key,
            TestEntropy::new(100),
        );
        assert_eq!(
            reopened_tampered.find(keys::CREDENTIALS.start),
            Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE),
            "1-bit RRAM corruption inside ciphertext must fail AEAD authentication"
        );
    }

    #[test]
    fn wrapping_key_debug_is_redacted() {
        let key = test_key(0xAB);
        let debug_str = alloc::format!("{key:?}");
        assert_eq!(debug_str, "WrappingKey([REDACTED])");
        assert!(!debug_str.contains("ab"));
        assert!(!debug_str.contains("AB"));
    }

    #[test]
    fn encrypted_large_blob_sharding_respects_995b_aead_limit() {
        assert_eq!(ENCRYPTED_LARGE_BLOB_SHARD_LEN, 995);
        assert_eq!(MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE, 3980);

        let backend = MemSlotBackend::new_dabao_default();
        let raw = RramKvStore::open(backend).unwrap();
        let key = test_key(0x7B);
        let mut store = EncryptedPersist::new(raw, &key, TestEntropy::new(77));

        // 1. 2 KiB blob (large-blobs-2k): spans 3 shards (995 + 995 + 58 = 2048 B).
        let blob_2k: Vec<u8> = (0..2048).map(|i| ((i * 37) & 0xFF) as u8).collect();
        store.commit_large_blob_array(&blob_2k).unwrap();
        assert_eq!(store.inner().find(2000).unwrap().unwrap().len(), 1023);
        assert_eq!(store.inner().find(2001).unwrap().unwrap().len(), 1023);
        assert_eq!(store.inner().find(2002).unwrap().unwrap().len(), 58 + AEAD_OVERHEAD);
        assert_eq!(store.inner().find(2003).unwrap(), None);

        // Read full blob and cross-shard slices.
        assert_eq!(
            store.get_large_blob(0, 2048, None).unwrap().unwrap().as_ref(),
            blob_2k.as_slice()
        );
        assert_eq!(
            store.get_large_blob(990, 20, None).unwrap().unwrap().as_ref(),
            &blob_2k[990..1010]
        );
        assert_eq!(
            store.get_large_blob(1985, 63, None).unwrap().unwrap().as_ref(),
            &blob_2k[1985..2048]
        );

        // 2. Max 4-shard encrypted blob (3980 B = 4 * 995 B): all 4 shards exact 1023 B ciphertext.
        let blob_max: Vec<u8> = (0..MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE)
            .map(|i| ((i * 13 + 7) & 0xFF) as u8)
            .collect();
        store.commit_large_blob_array(&blob_max).unwrap();
        for shard_key in keys::LARGE_BLOB_SHARDS {
            assert_eq!(store.inner().find(shard_key).unwrap().unwrap().len(), 1023);
        }
        assert_eq!(
            store
                .get_large_blob(0, MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE, None)
                .unwrap()
                .unwrap()
                .as_ref(),
            blob_max.as_slice()
        );

        // 3. One byte over 3980 B is rejected without corrupting existing 3980 B blob.
        let oversized = vec![0x55; MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE + 1];
        assert_eq!(
            store.commit_large_blob_array(&oversized),
            Err(Ctap2StatusCode::CTAP2_ERR_LARGE_BLOB_STORAGE_FULL)
        );
        assert_eq!(
            store
                .get_large_blob(0, MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE, None)
                .unwrap()
                .unwrap()
                .as_ref(),
            blob_max.as_slice()
        );

        // 4. Shrinking blob removes trailing shards cleanly.
        let small = vec![0xAA; 64];
        store.commit_large_blob_array(&small).unwrap();
        assert!(store.inner().find(2000).unwrap().is_some());
        assert_eq!(store.inner().find(2001).unwrap(), None);
        assert_eq!(store.inner().find(2002).unwrap(), None);
        assert_eq!(store.inner().find(2003).unwrap(), None);
        assert_eq!(
            store.get_large_blob(0, 128, None).unwrap().unwrap().as_ref(),
            small.as_slice()
        );
    }
}
