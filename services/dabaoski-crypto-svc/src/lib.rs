//! Client library for `dabaoski-crypto-svc` (`_baosk crypto vault_`).
//!
//! Provides:
//! - [`CryptoClient::init`]: connects once to `dabaoski-crypto-svc` (`max_conns = Some(1)`)
//!   and caches the Xous `CID` for [`RemoteCrypto`].
//! - [`RemoteCrypto`]: implements [`opensk::api::crypto::Crypto`] by holding ONLY
//!   opaque AEAD-wrapped key handles (`60 B` for ES256/ECDH, `76 B` for ES384)
//!   and delegating all signing, ECDH agreement, and AES-256-CBC operations to
//!   `dabaoski-crypto-svc` over single-page Xous IPC (`xous_ipc::Buffer`).
//! - [`RemoteEntropy`]: implements [`dabaoski_crypto::EntropySource`] over
//!   `CryptoOpcode::GetRandom`, allowing `dabaoski-ctap-svc` to drop local TRNG
//!   wiring completely.

use std::sync::OnceLock;

use dabaoski_crypto::api::{
    AES_BLOCK_LEN, AES_KEY_LEN, Aes256CbcWire, CryptoError, CryptoOpcode, EcdhAgreeWire,
    GeneratedKey256, GeneratedKey384, GetRandomWire, KeyGen256Wire, KeyGen384Wire, MAX_RANDOM_LEN,
    P256_FIELD_LEN, P384_FIELD_LEN, SERVER_NAME_DABAOSKI_CRYPTO, SignWire, WRAPPED_ECDH_HANDLE_LEN,
    WRAPPED_ES256_HANDLE_LEN, WRAPPED_ES384_HANDLE_LEN,
};
#[cfg(feature = "ml-dsa")]
use dabaoski_crypto::api::{
    GeneratedMlDsa44, GeneratedMlDsa65, MlDsaKeyGenWire, MlDsaSignWire,
    WRAPPED_ML_DSA44_HANDLE_LEN, WRAPPED_ML_DSA65_HANDLE_LEN,
};
#[cfg(feature = "ed25519")]
use dabaoski_crypto::api::{
    ED25519_PUBLIC_KEY_LEN, ED25519_SIG_LEN, Ed25519KeyGenWire, GeneratedEd25519,
    WRAPPED_ED25519_HANDLE_LEN,
};
#[cfg(feature = "ml-dsa")]
use dabaoski_crypto::pqc::{ML_DSA_44, ML_DSA_65};
use dabaoski_crypto::opensk_impl::{CryptoTransport, DelegatedCrypto, LocalSha256};
use dabaoski_crypto::EntropySource;
use xous::{CID, MemoryFlags, MemoryMessage, MemoryRange, MemorySize, Message, send_message};

/// Direct page-aligned Xous IPC buffer for fixed-layout binary wire codecs.
///
/// Unlike `xous_ipc::Buffer::new` (whose `used` length starts at `0` for `rkyv`
/// serialization), `Buffer::new(len)` exposes `&mut [u8]` of length `len`
/// immediately and volatile-scrubs the page before unmapping on drop.
struct Buffer {
    pages: MemoryRange,
    used: usize,
}

impl Buffer {
    fn new(len: usize) -> Self {
        let len_to_page = ((len + 4095) & !4095).max(4096);
        let pages = xous::syscall::map_memory(
            None,
            None,
            len_to_page,
            MemoryFlags::R | MemoryFlags::W,
        )
        .expect("dabaoski-crypto-svc client: OOM mapping IPC page");
        Self { pages, used: len }
    }

    fn as_ref(&self) -> &[u8] {
        // SAFETY: `pages` is mapped R|W for `>= used` bytes and uniquely owned by `self`.
        unsafe { &self.pages.as_slice::<u8>()[..self.used] }
    }

    fn as_mut(&mut self) -> &mut [u8] {
        // SAFETY: `pages` is mapped R|W for `>= used` bytes and uniquely owned by `self`.
        unsafe { &mut self.pages.as_slice_mut::<u8>()[..self.used] }
    }

    fn lend_mut(&mut self, conn: CID, id: u32) -> Result<xous::Result, xous::Error> {
        let msg = MemoryMessage {
            id: id as usize,
            buf: self.pages,
            offset: None,
            valid: MemorySize::new(self.used),
        };
        send_message(conn, Message::MutableBorrow(msg))
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        let ptr = self.pages.as_mut_ptr();
        for i in 0..self.used {
            unsafe {
                ptr.add(i).write_volatile(0);
            }
        }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
        xous::syscall::unmap_memory(self.pages).expect("dabaoski-crypto-svc client: unmap failed");
    }
}

/// Process-global cached Xous IPC connection ID to `dabaoski-crypto-svc`.
///
/// OpenSK's `EcSecretKey::import` / `sign` / `Aes256::new` trait methods do not
/// receive `&mut Env`, so [`RemoteCrypto`] reads the process-wide `CID` installed
/// once at startup by [`CryptoClient::init`].
static CRYPTO_CID: OnceLock<CID> = OnceLock::new();

fn crypto_cid() -> Result<CID, CryptoError> {
    CRYPTO_CID.get().copied().ok_or(CryptoError::IoError)
}

/// Xous IPC client handle for `dabaoski-crypto-svc`.
#[derive(Clone, Copy, Debug)]
pub struct CryptoClient {
    conn: CID,
}

impl CryptoClient {
    /// Connect to `dabaoski-crypto-svc` via `xous-names` and install the global
    /// connection ID used by [`RemoteCrypto`].
    ///
    /// Idempotent within the same process: subsequent calls return the cached `CID`.
    pub fn init(xns: &xous_names::XousNames) -> Result<Self, xous::Error> {
        if let Some(&conn) = CRYPTO_CID.get() {
            return Ok(Self { conn });
        }
        let conn = xns.request_connection_blocking(SERVER_NAME_DABAOSKI_CRYPTO)?;
        let _ = CRYPTO_CID.set(conn);
        Ok(Self { conn })
    }

    /// Create a [`RemoteEntropy`] source backed by `dabaoski-crypto-svc`'s
    /// health-checked hardware TRNG (`CryptoOpcode::GetRandom`).
    pub const fn entropy(&self) -> RemoteEntropy {
        RemoteEntropy { conn: self.conn }
    }

    /// Fill `dest` with health-checked random bytes from `dabaoski-crypto-svc`.
    pub fn fill_random(&self, dest: &mut [u8]) -> Result<(), CryptoError> {
        fill_random_via_cid(self.conn, dest)
    }

    /// Generate a FIPS 204 ML-DSA-44 keypair over a single 4 KiB Xous IPC page.
    #[cfg(feature = "ml-dsa")]
    pub fn generate_ml_dsa44(&self) -> Result<GeneratedMlDsa44, CryptoError> {
        let mut buf = Buffer::new(MlDsaKeyGenWire::WIRE_LEN);
        MlDsaKeyGenWire::encode_generate_request(buf.as_mut())?;
        buf.lend_mut(self.conn, CryptoOpcode::GenerateMlDsa44 as u32)
            .map_err(|_| CryptoError::IoError)?;
        let (handle, pk_slice) =
            MlDsaKeyGenWire::decode_reply(buf.as_ref(), ML_DSA_44.public_key_bytes)?;
        let pk: Box<[u8; ML_DSA_44.public_key_bytes]> = pk_slice
            .to_vec()
            .into_boxed_slice()
            .try_into()
            .map_err(|_| CryptoError::CryptoError)?;
        Ok((handle, pk))
    }

    /// Derive the 1,312-byte ML-DSA-44 public key from a 60-byte wrapped seed handle.
    #[cfg(feature = "ml-dsa")]
    pub fn ml_dsa44_public_key(
        &self,
        handle: &[u8; WRAPPED_ML_DSA44_HANDLE_LEN],
    ) -> Result<Box<[u8; ML_DSA_44.public_key_bytes]>, CryptoError> {
        let mut buf = Buffer::new(MlDsaKeyGenWire::WIRE_LEN);
        MlDsaKeyGenWire::encode_public_key_request(handle, buf.as_mut())?;
        buf.lend_mut(self.conn, CryptoOpcode::MlDsa44PublicKey as u32)
            .map_err(|_| CryptoError::IoError)?;
        let (_h, pk_slice) =
            MlDsaKeyGenWire::decode_reply(buf.as_ref(), ML_DSA_44.public_key_bytes)?;
        pk_slice
            .to_vec()
            .into_boxed_slice()
            .try_into()
            .map_err(|_| CryptoError::CryptoError)
    }

    /// Sign `msg` with an ML-DSA-44 wrapped seed handle over a single 4 KiB Xous IPC page.
    #[cfg(feature = "ml-dsa")]
    pub fn sign_ml_dsa44(
        &self,
        handle: &[u8; WRAPPED_ML_DSA44_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Box<[u8; ML_DSA_44.signature_bytes]>, CryptoError> {
        let mut buf = Buffer::new(MlDsaSignWire::WIRE_LEN);
        MlDsaSignWire::encode_request(handle, msg, buf.as_mut())?;
        buf.lend_mut(self.conn, CryptoOpcode::SignMlDsa44 as u32)
            .map_err(|_| CryptoError::IoError)?;
        let sig_slice = MlDsaSignWire::decode_reply(buf.as_ref(), ML_DSA_44.signature_bytes)?;
        sig_slice
            .to_vec()
            .into_boxed_slice()
            .try_into()
            .map_err(|_| CryptoError::CryptoError)
    }

    /// Generate a FIPS 204 ML-DSA-65 keypair over a single 4 KiB Xous IPC page.
    #[cfg(feature = "ml-dsa")]
    pub fn generate_ml_dsa65(&self) -> Result<GeneratedMlDsa65, CryptoError> {
        let mut buf = Buffer::new(MlDsaKeyGenWire::WIRE_LEN);
        MlDsaKeyGenWire::encode_generate_request(buf.as_mut())?;
        buf.lend_mut(self.conn, CryptoOpcode::GenerateMlDsa65 as u32)
            .map_err(|_| CryptoError::IoError)?;
        let (handle, pk_slice) =
            MlDsaKeyGenWire::decode_reply(buf.as_ref(), ML_DSA_65.public_key_bytes)?;
        let pk: Box<[u8; ML_DSA_65.public_key_bytes]> = pk_slice
            .to_vec()
            .into_boxed_slice()
            .try_into()
            .map_err(|_| CryptoError::CryptoError)?;
        Ok((handle, pk))
    }

    /// Derive the 1,952-byte ML-DSA-65 public key from a 60-byte wrapped seed handle.
    #[cfg(feature = "ml-dsa")]
    pub fn ml_dsa65_public_key(
        &self,
        handle: &[u8; WRAPPED_ML_DSA65_HANDLE_LEN],
    ) -> Result<Box<[u8; ML_DSA_65.public_key_bytes]>, CryptoError> {
        let mut buf = Buffer::new(MlDsaKeyGenWire::WIRE_LEN);
        MlDsaKeyGenWire::encode_public_key_request(handle, buf.as_mut())?;
        buf.lend_mut(self.conn, CryptoOpcode::MlDsa65PublicKey as u32)
            .map_err(|_| CryptoError::IoError)?;
        let (_h, pk_slice) =
            MlDsaKeyGenWire::decode_reply(buf.as_ref(), ML_DSA_65.public_key_bytes)?;
        pk_slice
            .to_vec()
            .into_boxed_slice()
            .try_into()
            .map_err(|_| CryptoError::CryptoError)
    }

    /// Sign `msg` with an ML-DSA-65 wrapped seed handle over a single 4 KiB Xous IPC page.
    #[cfg(feature = "ml-dsa")]
    pub fn sign_ml_dsa65(
        &self,
        handle: &[u8; WRAPPED_ML_DSA65_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Box<[u8; ML_DSA_65.signature_bytes]>, CryptoError> {
        let mut buf = Buffer::new(MlDsaSignWire::WIRE_LEN);
        MlDsaSignWire::encode_request(handle, msg, buf.as_mut())?;
        buf.lend_mut(self.conn, CryptoOpcode::SignMlDsa65 as u32)
            .map_err(|_| CryptoError::IoError)?;
        let sig_slice = MlDsaSignWire::decode_reply(buf.as_ref(), ML_DSA_65.signature_bytes)?;
        sig_slice
            .to_vec()
            .into_boxed_slice()
            .try_into()
            .map_err(|_| CryptoError::CryptoError)
    }
}

/// [`EntropySource`] delegating random-byte generation to `dabaoski-crypto-svc`
/// (`CheckedEntropy<OsTrngClient>` over Xous IPC).
#[derive(Clone, Copy, Debug)]
pub struct RemoteEntropy {
    conn: CID,
}

impl EntropySource for RemoteEntropy {
    fn fill_random(&mut self, dest: &mut [u8]) {
        fill_random_via_cid(self.conn, dest)
            .expect("dabaoski-crypto-svc GetRandom IPC failed");
    }
}

fn fill_random_via_cid(conn: CID, dest: &mut [u8]) -> Result<(), CryptoError> {
    if dest.is_empty() {
        return Ok(());
    }
    let mut buf = Buffer::new(GetRandomWire::WIRE_LEN);
    for chunk in dest.chunks_mut(MAX_RANDOM_LEN) {
        GetRandomWire::encode_request(chunk.len(), buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::GetRandom as u32)
            .map_err(|_| CryptoError::IoError)?;
        GetRandomWire::decode_reply_into(buf.as_mut(), chunk)?;
    }
    Ok(())
}

/// Xous IPC [`CryptoTransport`] sending single-page `xous_ipc::Buffer` requests
/// to `dabaoski-crypto-svc`.
pub struct XousCryptoTransport;

/// OpenSK [`opensk::api::crypto::Crypto`] implementation backed by `dabaoski-crypto-svc`.
///
/// Generic over `H` (`Sha256`, defaulting to [`LocalSha256`]). `dabaoski-ctap-svc`
/// intentionally keeps [`LocalSha256`] for small 32-byte CTAP2/HMAC/HKDF hashes
/// (avoiding per-hash IPC round-trips), while `dabaoski-crypto-svc` retains exclusive
/// single-process MMIO ownership of Baochip-1x's SCE ComboHash engine for ES256/ES384
/// signing and RFC 6979 nonce generation.
pub type RemoteCrypto<H = LocalSha256> = DelegatedCrypto<XousCryptoTransport, H>;

impl CryptoTransport for XousCryptoTransport {
    fn generate_ecdsa256() -> Result<GeneratedKey256, CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(KeyGen256Wire::WIRE_LEN);
        KeyGen256Wire::new_generate().encode(buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::GenerateEcdsa256 as u32)
            .map_err(|_| CryptoError::IoError)?;
        let reply = KeyGen256Wire::decode(buf.as_ref())?;
        reply.status.into_result()?;
        Ok((reply.handle, reply.x, reply.y))
    }

    fn sign_ecdsa256(
        handle: &[u8; WRAPPED_ES256_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(SignWire::WIRE_LEN);
        SignWire::encode_request(handle, msg, buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::SignEcdsa256 as u32)
            .map_err(|_| CryptoError::IoError)?;
        Ok(SignWire::decode_reply(buf.as_ref())?.to_vec())
    }

    fn ecdsa256_public_key(
        handle: &[u8; WRAPPED_ES256_HANDLE_LEN],
    ) -> Result<([u8; P256_FIELD_LEN], [u8; P256_FIELD_LEN]), CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(KeyGen256Wire::WIRE_LEN);
        KeyGen256Wire::new_public_key_request(*handle).encode(buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::Ecdsa256PublicKey as u32)
            .map_err(|_| CryptoError::IoError)?;
        let reply = KeyGen256Wire::decode(buf.as_ref())?;
        reply.status.into_result()?;
        Ok((reply.x, reply.y))
    }

    fn generate_ecdsa384() -> Result<GeneratedKey384, CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(KeyGen384Wire::WIRE_LEN);
        KeyGen384Wire::new_generate().encode(buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::GenerateEcdsa384 as u32)
            .map_err(|_| CryptoError::IoError)?;
        let reply = KeyGen384Wire::decode(buf.as_ref())?;
        reply.status.into_result()?;
        Ok((reply.handle, reply.x, reply.y))
    }

    fn sign_ecdsa384(
        handle: &[u8; WRAPPED_ES384_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(SignWire::WIRE_LEN);
        SignWire::encode_request(handle, msg, buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::SignEcdsa384 as u32)
            .map_err(|_| CryptoError::IoError)?;
        Ok(SignWire::decode_reply(buf.as_ref())?.to_vec())
    }

    fn ecdsa384_public_key(
        handle: &[u8; WRAPPED_ES384_HANDLE_LEN],
    ) -> Result<([u8; P384_FIELD_LEN], [u8; P384_FIELD_LEN]), CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(KeyGen384Wire::WIRE_LEN);
        KeyGen384Wire::new_public_key_request(*handle).encode(buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::Ecdsa384PublicKey as u32)
            .map_err(|_| CryptoError::IoError)?;
        let reply = KeyGen384Wire::decode(buf.as_ref())?;
        reply.status.into_result()?;
        Ok((reply.x, reply.y))
    }

    #[cfg(feature = "ed25519")]
    fn generate_ed25519() -> Result<GeneratedEd25519, CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(Ed25519KeyGenWire::WIRE_LEN);
        Ed25519KeyGenWire::new_generate().encode(buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::GenerateEd25519 as u32)
            .map_err(|_| CryptoError::IoError)?;
        let reply = Ed25519KeyGenWire::decode(buf.as_ref())?;
        reply.status.into_result()?;
        Ok((reply.handle, reply.public_key))
    }

    #[cfg(feature = "ed25519")]
    fn sign_ed25519(
        handle: &[u8; WRAPPED_ED25519_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<[u8; ED25519_SIG_LEN], CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(SignWire::WIRE_LEN);
        SignWire::encode_request(handle, msg, buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::SignEd25519 as u32)
            .map_err(|_| CryptoError::IoError)?;
        SignWire::decode_reply(buf.as_ref())?
            .try_into()
            .map_err(|_| CryptoError::CryptoError)
    }

    #[cfg(feature = "ed25519")]
    fn ed25519_public_key(
        handle: &[u8; WRAPPED_ED25519_HANDLE_LEN],
    ) -> Result<[u8; ED25519_PUBLIC_KEY_LEN], CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(Ed25519KeyGenWire::WIRE_LEN);
        Ed25519KeyGenWire::new_public_key_request(*handle).encode(buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::Ed25519PublicKey as u32)
            .map_err(|_| CryptoError::IoError)?;
        let reply = Ed25519KeyGenWire::decode(buf.as_ref())?;
        reply.status.into_result()?;
        Ok(reply.public_key)
    }

    fn ecdh_generate() -> Result<GeneratedKey256, CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(KeyGen256Wire::WIRE_LEN);
        KeyGen256Wire::new_generate().encode(buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::EcdhGenerate as u32)
            .map_err(|_| CryptoError::IoError)?;
        let reply = KeyGen256Wire::decode(buf.as_ref())?;
        reply.status.into_result()?;
        Ok((reply.handle, reply.x, reply.y))
    }

    fn ecdh_agree(
        handle: &[u8; WRAPPED_ECDH_HANDLE_LEN],
        peer_x: &[u8; P256_FIELD_LEN],
        peer_y: &[u8; P256_FIELD_LEN],
    ) -> Result<[u8; P256_FIELD_LEN], CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(EcdhAgreeWire::WIRE_LEN);
        EcdhAgreeWire::new_request(*handle, *peer_x, *peer_y).encode(buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::EcdhAgree as u32)
            .map_err(|_| CryptoError::IoError)?;
        let reply = EcdhAgreeWire::decode(buf.as_ref())?;
        // Scrub shared secret from the IPC page immediately after decoding.
        for b in buf.as_mut().iter_mut() {
            unsafe {
                core::ptr::write_volatile(b, 0);
            }
        }
        reply.status.into_result()?;
        Ok(reply.x_or_secret)
    }

    fn aes256_cbc_encrypt(
        key: &[u8; AES_KEY_LEN],
        iv: &[u8; AES_BLOCK_LEN],
        data: &mut [u8],
    ) -> Result<(), CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(Aes256CbcWire::WIRE_LEN);
        Aes256CbcWire::encode_request(key, iv, data, buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::Aes256CbcEncrypt as u32)
            .map_err(|_| CryptoError::IoError)?;
        Aes256CbcWire::decode_reply_into(buf.as_ref(), data)
    }

    fn aes256_cbc_decrypt(
        key: &[u8; AES_KEY_LEN],
        iv: &[u8; AES_BLOCK_LEN],
        data: &mut [u8],
    ) -> Result<(), CryptoError> {
        let conn = crypto_cid()?;
        let mut buf = Buffer::new(Aes256CbcWire::WIRE_LEN);
        Aes256CbcWire::encode_request(key, iv, data, buf.as_mut())?;
        buf.lend_mut(conn, CryptoOpcode::Aes256CbcDecrypt as u32)
            .map_err(|_| CryptoError::IoError)?;
        Aes256CbcWire::decode_reply_into(buf.as_ref(), data)
    }
}
