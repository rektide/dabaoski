//! Dabao Xous `keystore` adapters for `baosk` services.
//!
//! Provides:
//! - [`DabaoKeystoreOracle`]: domain-separated 16-block parallel AES-256 oracle
//!   ([`AesParBlockOracle`]) over `keystore::Keystore::new_key(xns, domain)` +
//!   `BlockEncrypt::encrypt_blocks`. Parameterized by `domain: &str` so distinct
//!   services (such as `baosk-store-svc` with `"baosk-store-v1"` and
//!   `baosk-crypto-svc` with `"baosk-crypto-v1"`) derive cryptographically
//!   independent chip-bound keys without sharing key material.
//! - [`DabaoKeystoreBackend`]: [`SlotBackend`] over Dabao's reserved application
//!   RRAM slots `128..1536` (44 KiB).

use baosk_store::key_wrap::{AES_BLOCK_LEN, ORACLE_PAR_BLOCKS};
use baosk_store::{AesParBlockOracle, SLOT_SIZE, SlotBackend, StoreError, layout};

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
            baosk_store::crypto::zeroize_bytes(src.as_mut_slice());
        }
    }
}

/// RRAM slot backend over Dabao's Xous `keystore` application key slots (`128..1536`).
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
        layout::BAOSK_SLOT_COUNT
    }

    fn read_slot(&self, index: usize) -> Result<[u8; SLOT_SIZE], StoreError> {
        let dabao_idx = layout::to_dabao_app_slot(index).ok_or(StoreError::OutOfBounds {
            index,
            count: layout::BAOSK_SLOT_COUNT,
        })?;
        self.ks
            .read_app_key(dabao_idx)
            .map_err(|_| StoreError::IoError)
    }

    fn write_slot(&mut self, index: usize, data: &[u8; SLOT_SIZE]) -> Result<(), StoreError> {
        let dabao_idx = layout::to_dabao_app_slot(index).ok_or(StoreError::OutOfBounds {
            index,
            count: layout::BAOSK_SLOT_COUNT,
        })?;
        self.ks
            .write_app_key(dabao_idx, data)
            .map_err(|_| StoreError::IoError)
    }
}
