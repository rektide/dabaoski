//! Dabao Xous `keystore` adapters for Dabaoski services.
//!
//! Provides:
//! - [`DabaoKeystoreOracle`]: domain-separated 16-block parallel AES-256 oracle
//!   ([`AesParBlockOracle`]) over `keystore::Keystore::new_key(xns, domain)` +
//!   `BlockEncrypt::encrypt_blocks`. Parameterized by `domain: &str` so distinct
//!   services (such as `dabaoski-store-svc` with `"baosk-store-v1"` and
//!   `dabaoski-crypto-svc` with `"baosk-crypto-v1"`) derive cryptographically
//!   independent chip-bound keys without sharing key material.
//! - [`DabaoKeystoreBackend`]: [`SlotBackend`] over Dabao's reserved application
//!   RRAM slots (`128..1536` = 44 KiB stock, or `1536..9728` = 256 KiB under `keysize-256k`).

use dabaoski_store::key_wrap::{AES_BLOCK_LEN, ORACLE_PAR_BLOCKS};
use dabaoski_store::{AesParBlockOracle, SLOT_SIZE, SlotBackend, StoreError, layout};

/// Domain-separated 16-block parallel AES-256 oracle over Dabao's Xous `keystore` server.
///
/// Uses `Keystore::new_key(xns, domain)` + `BlockEncrypt::encrypt_blocks` on a
/// 16-block array so the RPC takes `AesBlockType::ParBlock` (avoiding the
/// by-value `SingleBlock` bug in `xous-core@ce9a96e16`).
pub struct DabaoKeystoreOracle {
    ks: keystore::Keystore,
}

impl DabaoKeystoreOracle {
    /// Connect to Dabao's Xous `keystore` server using an explicit HKDF domain separator.
    pub fn new(xns: &xous_names::XousNames, domain: &str) -> Self {
        Self {
            ks: keystore::Keystore::new_key(xns, domain),
        }
    }
}

impl AesParBlockOracle for DabaoKeystoreOracle {
    fn encrypt_par_blocks(&self, blocks: &mut [[u8; AES_BLOCK_LEN]; ORACLE_PAR_BLOCKS]) {
        use keystore::{BlockEncrypt, GenericArray, U16};

        let mut ga_blocks: [GenericArray<u8, U16>; ORACLE_PAR_BLOCKS] =
            core::array::from_fn(|i| GenericArray::from(blocks[i]));
        self.ks.encrypt_blocks(&mut ga_blocks);
        for (dst, src) in blocks.iter_mut().zip(ga_blocks.iter_mut()) {
            dst.copy_from_slice(src.as_slice());
            dabaoski_store::crypto::zeroize_bytes(src.as_mut_slice());
        }
    }
}

/// RRAM slot backend over Dabao's Xous `keystore` application key slots
/// (`layout::DABAOSKI_SLOT_RANGE`: `128..1536` stock, `1536..9728` under `keysize-256k`).
pub struct DabaoKeystoreBackend {
    ks: keystore::Keystore,
}

impl DabaoKeystoreBackend {
    /// Connect to Dabao's Xous `keystore` server for application RRAM slot I/O.
    pub fn new(xns: &xous_names::XousNames) -> Self {
        Self {
            ks: keystore::Keystore::new(xns),
        }
    }
}

impl SlotBackend for DabaoKeystoreBackend {
    fn slot_count(&self) -> usize {
        layout::DABAOSKI_SLOT_COUNT
    }

    fn read_slot(&self, index: usize) -> Result<[u8; SLOT_SIZE], StoreError> {
        let dabao_idx = layout::to_dabao_app_slot(index).ok_or(StoreError::OutOfBounds {
            index,
            count: layout::DABAOSKI_SLOT_COUNT,
        })?;
        self.ks.read_app_key(dabao_idx).map_err(|err| {
            // `xous::Error::AccessDenied == 23` (returned by stock `xous.uf2` for slots >= 1536).
            if err.to_usize() == 23 {
                StoreError::AccessDenied
            } else {
                StoreError::IoError
            }
        })
    }

    fn write_slot(&mut self, index: usize, data: &[u8; SLOT_SIZE]) -> Result<(), StoreError> {
        let dabao_idx = layout::to_dabao_app_slot(index).ok_or(StoreError::OutOfBounds {
            index,
            count: layout::DABAOSKI_SLOT_COUNT,
        })?;
        self.ks.write_app_key(dabao_idx, data).map_err(|err| {
            if err.to_usize() == 23 {
                StoreError::AccessDenied
            } else {
                StoreError::IoError
            }
        })
    }
}
