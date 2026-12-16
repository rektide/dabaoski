//! Zero-`ml-dsa`, zero-`rkyv` Xous IPC client for `dabaoski-pqc-svc` (`_baosk pqc vault_`).
//!
//! Exchanges FIPS 204 ML-DSA-44 and ML-DSA-65 seed handles (`60 B`), public
//! keys (`1,312 B` / `1,952 B`), and signatures (`2,420 B` / `3,309 B`) over a
//! single reusable 4 KiB Xous IPC `MemoryRange` page with zero `rkyv` overhead.

use core::num::NonZeroUsize;

use dabaoski_crypto::api::CryptoError;
use dabaoski_crypto::pqc::{
    ML_DSA_44, ML_DSA_65, PqcKeyGenWire, PqcOpcode, PqcSignWire, SERVER_NAME_DABAOSKI_PQC,
    WRAPPED_ML_DSA_HANDLE_LEN, XOUS_IPC_PAGE_BYTES,
};
use xous::{CID, MemoryFlags, MemoryRange, Message, send_message};

/// Xous IPC client handle for `dabaoski-pqc-svc`.
pub struct PqcClient {
    conn: CID,
    page: MemoryRange,
}

// SAFETY: `PqcClient` exclusively owns its private 4 KiB IPC page and `CID`.
unsafe impl Send for PqcClient {}

impl PqcClient {
    /// Attempt a non-blocking connection to `dabaoski-pqc-svc` (returns `None` if
    /// the optional PQC ELF is not packaged in `apps.uf2`).
    pub fn try_connect(xns: &xous_names::XousNames) -> Option<Self> {
        let conn = xns.request_connection(SERVER_NAME_DABAOSKI_PQC).ok()?;
        let page = xous::syscall::map_memory(
            None,
            None,
            XOUS_IPC_PAGE_BYTES,
            MemoryFlags::R | MemoryFlags::W,
        )
        .ok()?;
        Some(Self { conn, page })
    }

    /// Connect to `dabaoski-pqc-svc` via `xous-names` (blocking until ready).
    pub fn new(xns: &xous_names::XousNames) -> Result<Self, xous::Error> {
        let conn = xns.request_connection_blocking(SERVER_NAME_DABAOSKI_PQC)?;
        let page = xous::syscall::map_memory(
            None,
            None,
            XOUS_IPC_PAGE_BYTES,
            MemoryFlags::R | MemoryFlags::W,
        )?;
        Ok(Self { conn, page })
    }

    fn lend_page(&mut self, op: PqcOpcode, valid_len: usize) -> Result<(), CryptoError> {
        send_message(
            self.conn,
            Message::new_lend_mut(op as usize, self.page, None, NonZeroUsize::new(valid_len)),
        )
        .map_err(|_| CryptoError::IoError)?;
        Ok(())
    }

    /// Generate a FIPS 204 ML-DSA-44 keypair -> `(wrapped_seed_handle[60], pk[1312])`.
    pub fn generate_ml_dsa44(
        &mut self,
    ) -> Result<
        (
            [u8; WRAPPED_ML_DSA_HANDLE_LEN],
            Box<[u8; ML_DSA_44.public_key_bytes]>,
        ),
        CryptoError,
    > {
        let slice =
            unsafe { core::slice::from_raw_parts_mut(self.page.as_mut_ptr(), self.page.len()) };
        PqcKeyGenWire::encode_generate_request(slice)?;
        self.lend_page(PqcOpcode::GenerateMlDsa44, PqcKeyGenWire::WIRE_LEN)?;
        let reply = unsafe { core::slice::from_raw_parts(self.page.as_ptr(), self.page.len()) };
        let (handle, pk_slice) = PqcKeyGenWire::decode_reply(reply, ML_DSA_44.public_key_bytes)?;
        let mut pk = Box::new([0u8; ML_DSA_44.public_key_bytes]);
        pk.copy_from_slice(pk_slice);
        Ok((handle, pk))
    }

    /// Sign `msg` with an ML-DSA-44 wrapped seed handle -> `sig[2420]`.
    pub fn sign_ml_dsa44(
        &mut self,
        handle: &[u8; WRAPPED_ML_DSA_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Box<[u8; ML_DSA_44.signature_bytes]>, CryptoError> {
        let slice =
            unsafe { core::slice::from_raw_parts_mut(self.page.as_mut_ptr(), self.page.len()) };
        PqcSignWire::encode_request(handle, msg, slice)?;
        self.lend_page(PqcOpcode::SignMlDsa44, PqcSignWire::WIRE_LEN)?;
        let reply = unsafe { core::slice::from_raw_parts(self.page.as_ptr(), self.page.len()) };
        let sig_slice = PqcSignWire::decode_reply(reply, ML_DSA_44.signature_bytes)?;
        let mut sig = Box::new([0u8; ML_DSA_44.signature_bytes]);
        sig.copy_from_slice(sig_slice);
        Ok(sig)
    }

    /// Generate a FIPS 204 ML-DSA-65 keypair -> `(wrapped_seed_handle[60], pk[1952])`.
    pub fn generate_ml_dsa65(
        &mut self,
    ) -> Result<
        (
            [u8; WRAPPED_ML_DSA_HANDLE_LEN],
            Box<[u8; ML_DSA_65.public_key_bytes]>,
        ),
        CryptoError,
    > {
        let slice =
            unsafe { core::slice::from_raw_parts_mut(self.page.as_mut_ptr(), self.page.len()) };
        PqcKeyGenWire::encode_generate_request(slice)?;
        self.lend_page(PqcOpcode::GenerateMlDsa65, PqcKeyGenWire::WIRE_LEN)?;
        let reply = unsafe { core::slice::from_raw_parts(self.page.as_ptr(), self.page.len()) };
        let (handle, pk_slice) = PqcKeyGenWire::decode_reply(reply, ML_DSA_65.public_key_bytes)?;
        let mut pk = Box::new([0u8; ML_DSA_65.public_key_bytes]);
        pk.copy_from_slice(pk_slice);
        Ok((handle, pk))
    }

    /// Sign `msg` with an ML-DSA-65 wrapped seed handle -> `sig[3309]`.
    pub fn sign_ml_dsa65(
        &mut self,
        handle: &[u8; WRAPPED_ML_DSA_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Box<[u8; ML_DSA_65.signature_bytes]>, CryptoError> {
        let slice =
            unsafe { core::slice::from_raw_parts_mut(self.page.as_mut_ptr(), self.page.len()) };
        PqcSignWire::encode_request(handle, msg, slice)?;
        self.lend_page(PqcOpcode::SignMlDsa65, PqcSignWire::WIRE_LEN)?;
        let reply = unsafe { core::slice::from_raw_parts(self.page.as_ptr(), self.page.len()) };
        let sig_slice = PqcSignWire::decode_reply(reply, ML_DSA_65.signature_bytes)?;
        let mut sig = Box::new([0u8; ML_DSA_65.signature_bytes]);
        sig.copy_from_slice(sig_slice);
        Ok(sig)
    }
}
