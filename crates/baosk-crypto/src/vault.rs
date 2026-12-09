//! Isolated opaque-key-handle cryptographic vault engine (`baosk-uyc.2`).
//!
//! [`CryptoVault`] owns the 32-byte ChaCha20-Poly1305 key-vault wrapping key,
//! all raw elliptic-curve private scalars (`p256` / `p384`), and a pluggable
//! [`BlockCipher256`] AES-256 backend (software on host; RISC-V **`Zkn`**
//! hardware AES-256 in `baosk-crypto-svc` on Dabao).
//!
//! Private scalars NEVER leave [`CryptoVault`]: every generated key is wrapped
//! under the vault's chip-bound 256-bit key with a fresh 96-bit random nonce
//! and algorithm-bound AAD (`b"baosk-crypto-key-v1" || [alg_tag]`):
//! - ES256 (P-256 signing): `12 B nonce || 32 B ciphertext || 16 B tag = 60 B`
//! - ES384 (P-384 signing): `12 B nonce || 48 B ciphertext || 16 B tag = 76 B`
//! - ECDH (P-256 ephemeral): `12 B nonce || 32 B ciphertext || 16 B tag = 60 B`
//!
//! Cross-algorithm handle substitution (e.g., passing an ECDH handle to
//! `sign_ecdsa256` or an ES256 handle to `ecdh_agree`) fails Poly1305 tag
//! verification immediately because `alg_tag` is authenticated in the AAD.

use alloc::vec::Vec;
use core::fmt;
use core::marker::PhantomData;

use chacha20poly1305::aead::inout::InOutBuf;
use chacha20poly1305::{AeadInOut, ChaCha20Poly1305, Key, KeyInit, Nonce, Tag};
use p256::ecdsa::signature::{SignatureEncoding as _, Signer as _};
use p256::elliptic_curve::Generate as _;
use p256::elliptic_curve::sec1::ToSec1Point as _;
use rand_core::{Infallible, TryCryptoRng, TryRng};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::EntropySource;
use crate::api::{
    AES_BLOCK_LEN, AES_KEY_LEN, Aes256CbcWire, CryptoError, CryptoOpcode, CryptoStatus,
    EcdhAgreeWire, GeneratedKey256, GeneratedKey384, GetRandomWire, KeyGen256Wire, KeyGen384Wire,
    MAX_SIGN_MSG_LEN, P256_FIELD_LEN, P384_FIELD_LEN, SignWire, WRAPPED_ECDH_HANDLE_LEN,
    WRAPPED_ES256_HANDLE_LEN, WRAPPED_ES384_HANDLE_LEN,
};

/// Wrapping key length in bytes (256 bits).
pub const VAULT_KEY_LEN: usize = 32;

const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;

/// Domain-binding prefix for all wrapped key handle AADs (19 bytes + 1 byte `alg_tag` = 20 bytes).
const HANDLE_AAD_PREFIX: &[u8; 19] = b"baosk-crypto-key-v1";

/// Algorithm tag bound into the AEAD AAD of every wrapped key handle to prevent
/// cross-algorithm handle confusion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum KeyAlgTag {
    EcdsaP256 = 1,
    #[cfg(feature = "es384")]
    EcdsaP384 = 2,
    EcdhP256 = 3,
}

fn build_handle_aad(tag: KeyAlgTag) -> [u8; 20] {
    let mut aad = [0u8; 20];
    aad[..19].copy_from_slice(HANDLE_AAD_PREFIX);
    aad[19] = tag as u8;
    aad
}

/// 32-byte chip-bound vault key-wrapping key, automatically zeroized on drop.
#[derive(Clone, PartialEq, Eq)]
pub struct VaultWrappingKey {
    bytes: [u8; VAULT_KEY_LEN],
}

impl VaultWrappingKey {
    /// Construct a wrapping key from 32 raw bytes.
    pub const fn new(bytes: [u8; VAULT_KEY_LEN]) -> Self {
        Self { bytes }
    }

    /// Borrow the raw key bytes.
    pub const fn as_bytes(&self) -> &[u8; VAULT_KEY_LEN] {
        &self.bytes
    }
}

impl Zeroize for VaultWrappingKey {
    fn zeroize(&mut self) {
        self.bytes.zeroize();
    }
}

impl Drop for VaultWrappingKey {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl ZeroizeOnDrop for VaultWrappingKey {}

impl fmt::Debug for VaultWrappingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VaultWrappingKey([REDACTED])")
    }
}

/// Pluggable 256-bit AES block cipher backend for [`CryptoVault`].
///
/// - Host tests use [`SoftAes256Block`] (RustCrypto `aes 0.9`, enabled via `soft-aes`).
/// - Dabao `baosk-crypto-svc` plugs in `xous-core`'s RISC-V **`Zkn`** hardware
///   AES-256 (`aes::Aes256` with `feature = "bao1x"`).
pub trait BlockCipher256: Sized {
    /// Expand a 256-bit AES key into a ready block cipher instance.
    fn new(key: &[u8; AES_KEY_LEN]) -> Self;

    /// Encrypt a single 16-byte block in place.
    fn encrypt_block(&self, block: &mut [u8; AES_BLOCK_LEN]);

    /// Decrypt a single 16-byte block in place.
    fn decrypt_block(&self, block: &mut [u8; AES_BLOCK_LEN]);
}

/// Software AES-256 block cipher backed by RustCrypto `aes 0.9` (for host tests).
#[cfg(feature = "soft-aes")]
pub struct SoftAes256Block {
    cipher: aes::Aes256,
}

#[cfg(feature = "soft-aes")]
impl BlockCipher256 for SoftAes256Block {
    fn new(key: &[u8; AES_KEY_LEN]) -> Self {
        use aes::cipher::KeyInit as _;
        Self {
            cipher: aes::Aes256::new(key.into()),
        }
    }

    fn encrypt_block(&self, block: &mut [u8; AES_BLOCK_LEN]) {
        use aes::cipher::BlockCipherEncrypt as _;
        self.cipher.encrypt_block(block.into());
    }

    fn decrypt_block(&self, block: &mut [u8; AES_BLOCK_LEN]) {
        use aes::cipher::BlockCipherDecrypt as _;
        self.cipher.decrypt_block(block.into());
    }
}

/// Thin `rand_core 0.10` adapter over `&mut R` for `p256`/`p384` key generation.
struct VaultRngAdapter<'a, R>(&'a mut R);

impl<R: EntropySource> TryRng for VaultRngAdapter<'_, R> {
    type Error = Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        let mut buf = [0u8; 4];
        self.0.fill_random(&mut buf);
        Ok(u32::from_le_bytes(buf))
    }

    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        let mut buf = [0u8; 8];
        self.0.fill_random(&mut buf);
        Ok(u64::from_le_bytes(buf))
    }

    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
        self.0.fill_random(dst);
        Ok(())
    }
}

impl<R: EntropySource> TryCryptoRng for VaultRngAdapter<'_, R> {}

/// Host-testable isolated cryptographic vault engine.
///
/// Owns the ChaCha20-Poly1305 wrapping cipher (`ZeroizeOnDrop` via
/// `chacha20poly1305/zeroize`) and the health-checked entropy source `R`.
pub struct CryptoVault<A, R> {
    cipher: ChaCha20Poly1305,
    rng: R,
    _aes: PhantomData<A>,
}

impl<A, R> fmt::Debug for CryptoVault<A, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CryptoVault").finish_non_exhaustive()
    }
}

impl<A: BlockCipher256, R: EntropySource> CryptoVault<A, R> {
    /// Construct a new vault with chip-bound `wrapping_key` and entropy source `rng`.
    pub fn new(wrapping_key: &VaultWrappingKey, rng: R) -> Self {
        let mut key_arr = Key::from(*wrapping_key.as_bytes());
        let cipher = ChaCha20Poly1305::new(&key_arr);
        key_arr.as_mut_slice().zeroize();
        Self {
            cipher,
            rng,
            _aes: PhantomData,
        }
    }

    /// Fill `dest` from the vault's health-checked entropy source.
    pub fn fill_random(&mut self, dest: &mut [u8]) {
        self.rng.fill_random(dest);
    }

    fn wrap_scalar<const N: usize, const H: usize>(
        &mut self,
        tag: KeyAlgTag,
        scalar: &[u8; N],
    ) -> Result<[u8; H], CryptoError> {
        const {
            assert!(H == NONCE_LEN + N + TAG_LEN);
        }
        let aad = build_handle_aad(tag);
        let mut nonce_bytes = Zeroizing::new([0u8; NONCE_LEN]);
        self.rng.fill_random(&mut *nonce_bytes);
        let nonce = Nonce::from(*nonce_bytes);

        let mut handle = [0u8; H];
        handle[..NONCE_LEN].copy_from_slice(&*nonce_bytes);
        handle[NONCE_LEN..NONCE_LEN + N].copy_from_slice(scalar);

        let auth_tag = self
            .cipher
            .encrypt_inout_detached(
                &nonce,
                &aad,
                InOutBuf::from(&mut handle[NONCE_LEN..NONCE_LEN + N]),
            )
            .map_err(|_| CryptoError::CryptoError)?;
        handle[NONCE_LEN + N..].copy_from_slice(auth_tag.as_slice());
        Ok(handle)
    }

    fn unwrap_scalar<const N: usize, const H: usize>(
        &self,
        tag: KeyAlgTag,
        handle: &[u8; H],
    ) -> Result<Zeroizing<[u8; N]>, CryptoError> {
        const {
            assert!(H == NONCE_LEN + N + TAG_LEN);
        }
        let aad = build_handle_aad(tag);
        let mut nonce_bytes = [0u8; NONCE_LEN];
        nonce_bytes.copy_from_slice(&handle[..NONCE_LEN]);
        let nonce = Nonce::from(nonce_bytes);

        let mut tag_bytes = [0u8; TAG_LEN];
        tag_bytes.copy_from_slice(&handle[NONCE_LEN + N..]);
        let auth_tag = Tag::from(tag_bytes);

        let mut scalar = Zeroizing::new([0u8; N]);
        scalar.copy_from_slice(&handle[NONCE_LEN..NONCE_LEN + N]);

        self.cipher
            .decrypt_inout_detached(&nonce, &aad, InOutBuf::from(scalar.as_mut_slice()), &auth_tag)
            .map_err(|_| CryptoError::AuthFailed)?;

        Ok(scalar)
    }

    /// Generate an ES256 (NIST P-256) signing keypair and return `(wrapped_handle, x, y)`.
    pub fn generate_ecdsa256(&mut self) -> Result<GeneratedKey256, CryptoError> {
        let signing_key = {
            let mut rng = VaultRngAdapter(&mut self.rng);
            p256::ecdsa::SigningKey::generate_from_rng(&mut rng)
        };
        let (x, y) = p256_verifying_coords(&p256::ecdsa::VerifyingKey::from(&signing_key))?;
        let mut raw_scalar = Zeroizing::new([0u8; P256_FIELD_LEN]);
        raw_scalar.copy_from_slice(signing_key.to_bytes().as_slice());
        drop(signing_key);

        let handle = self.wrap_scalar::<P256_FIELD_LEN, WRAPPED_ES256_HANDLE_LEN>(
            KeyAlgTag::EcdsaP256,
            &raw_scalar,
        )?;
        Ok((handle, x, y))
    }

    /// Validate an ES256 wrapped key handle and return its public coordinates `(x, y)`.
    pub fn ecdsa256_public_key(
        &self,
        handle: &[u8; WRAPPED_ES256_HANDLE_LEN],
    ) -> Result<([u8; P256_FIELD_LEN], [u8; P256_FIELD_LEN]), CryptoError> {
        let scalar = self.unwrap_scalar::<P256_FIELD_LEN, WRAPPED_ES256_HANDLE_LEN>(
            KeyAlgTag::EcdsaP256,
            handle,
        )?;
        let signing_key = p256::ecdsa::SigningKey::from_slice(&*scalar)
            .map_err(|_| CryptoError::CryptoError)?;
        p256_verifying_coords(&p256::ecdsa::VerifyingKey::from(&signing_key))
    }

    /// Unwrap an ES256 handle, sign `msg` (RFC 6979 deterministic ECDSA-SHA256),
    /// immediately zeroize the scalar, and return the ASN.1 DER signature.
    pub fn sign_ecdsa256(
        &self,
        handle: &[u8; WRAPPED_ES256_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        if msg.len() > MAX_SIGN_MSG_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let scalar = self.unwrap_scalar::<P256_FIELD_LEN, WRAPPED_ES256_HANDLE_LEN>(
            KeyAlgTag::EcdsaP256,
            handle,
        )?;
        let signing_key = p256::ecdsa::SigningKey::from_slice(&*scalar)
            .map_err(|_| CryptoError::CryptoError)?;
        let sig: p256::ecdsa::Signature = signing_key
            .try_sign(msg)
            .map_err(|_| CryptoError::CryptoError)?;
        Ok(sig.to_der().to_vec())
    }

    /// Generate an ES384 (NIST P-384) signing keypair and return `(wrapped_handle, x, y)`.
    #[cfg(feature = "es384")]
    pub fn generate_ecdsa384(&mut self) -> Result<GeneratedKey384, CryptoError> {
        let signing_key = {
            let mut rng = VaultRngAdapter(&mut self.rng);
            p384::ecdsa::SigningKey::generate_from_rng(&mut rng)
        };
        let (x, y) = p384_verifying_coords(&p384::ecdsa::VerifyingKey::from(&signing_key))?;
        let mut raw_scalar = Zeroizing::new([0u8; P384_FIELD_LEN]);
        raw_scalar.copy_from_slice(signing_key.to_bytes().as_slice());
        drop(signing_key);

        let handle = self.wrap_scalar::<P384_FIELD_LEN, WRAPPED_ES384_HANDLE_LEN>(
            KeyAlgTag::EcdsaP384,
            &raw_scalar,
        )?;
        Ok((handle, x, y))
    }

    /// Validate an ES384 wrapped key handle and return its public coordinates `(x, y)`.
    #[cfg(feature = "es384")]
    pub fn ecdsa384_public_key(
        &self,
        handle: &[u8; WRAPPED_ES384_HANDLE_LEN],
    ) -> Result<([u8; P384_FIELD_LEN], [u8; P384_FIELD_LEN]), CryptoError> {
        let scalar = self.unwrap_scalar::<P384_FIELD_LEN, WRAPPED_ES384_HANDLE_LEN>(
            KeyAlgTag::EcdsaP384,
            handle,
        )?;
        let signing_key = p384::ecdsa::SigningKey::from_bytes((&*scalar).into())
            .map_err(|_| CryptoError::CryptoError)?;
        p384_verifying_coords(&p384::ecdsa::VerifyingKey::from(&signing_key))
    }

    /// Unwrap an ES384 handle, sign `msg` (RFC 6979 deterministic ECDSA-SHA384),
    /// immediately zeroize the scalar, and return the ASN.1 DER signature.
    #[cfg(feature = "es384")]
    pub fn sign_ecdsa384(
        &self,
        handle: &[u8; WRAPPED_ES384_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        if msg.len() > MAX_SIGN_MSG_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let scalar = self.unwrap_scalar::<P384_FIELD_LEN, WRAPPED_ES384_HANDLE_LEN>(
            KeyAlgTag::EcdsaP384,
            handle,
        )?;
        let signing_key = p384::ecdsa::SigningKey::from_bytes((&*scalar).into())
            .map_err(|_| CryptoError::CryptoError)?;
        let sig: p384::ecdsa::Signature = signing_key
            .try_sign(msg)
            .map_err(|_| CryptoError::CryptoError)?;
        Ok(sig.to_der().to_vec())
    }

    /// Generate an ephemeral P-256 ECDH keypair and return `(wrapped_handle, x, y)`.
    pub fn ecdh_generate(&mut self) -> Result<GeneratedKey256, CryptoError> {
        let secret_key = {
            let mut rng = VaultRngAdapter(&mut self.rng);
            p256::SecretKey::generate_from_rng(&mut rng)
        };
        let point = secret_key.public_key().to_sec1_point(false);
        let (x, y) = p256_point_coords(&point)?;

        let mut raw_scalar = Zeroizing::new([0u8; P256_FIELD_LEN]);
        raw_scalar.copy_from_slice(secret_key.to_bytes().as_slice());
        drop(secret_key);

        let handle = self.wrap_scalar::<P256_FIELD_LEN, WRAPPED_ECDH_HANDLE_LEN>(
            KeyAlgTag::EcdhP256,
            &raw_scalar,
        )?;
        Ok((handle, x, y))
    }

    /// Unwrap an ECDH handle, validate the peer's P-256 public point, compute
    /// the ECDH shared secret x-coordinate, and immediately zeroize the scalar.
    pub fn ecdh_agree(
        &self,
        handle: &[u8; WRAPPED_ECDH_HANDLE_LEN],
        peer_x: &[u8; P256_FIELD_LEN],
        peer_y: &[u8; P256_FIELD_LEN],
    ) -> Result<[u8; P256_FIELD_LEN], CryptoError> {
        let scalar = self.unwrap_scalar::<P256_FIELD_LEN, WRAPPED_ECDH_HANDLE_LEN>(
            KeyAlgTag::EcdhP256,
            handle,
        )?;
        let secret_key = p256::SecretKey::from_bytes((&*scalar).into())
            .map_err(|_| CryptoError::CryptoError)?;

        let encoded =
            p256::Sec1Point::from_affine_coordinates(peer_x.into(), peer_y.into(), false);
        let peer_pk = p256::PublicKey::from_sec1_bytes(encoded.as_bytes())
            .map_err(|_| CryptoError::InvalidPoint)?;

        let shared = p256::ecdh::diffie_hellman(secret_key.to_nonzero_scalar(), peer_pk.as_affine());
        let mut out = [0u8; P256_FIELD_LEN];
        out.copy_from_slice(shared.raw_secret_bytes().as_slice());
        Ok(out)
    }

    /// Encrypt `data` in place using AES-256-CBC via the configured [`BlockCipher256`].
    pub fn aes256_cbc_encrypt(
        &self,
        key: &[u8; AES_KEY_LEN],
        iv: &[u8; AES_BLOCK_LEN],
        data: &mut [u8],
    ) -> Result<(), CryptoError> {
        if !data.len().is_multiple_of(AES_BLOCK_LEN) {
            return Err(CryptoError::InvalidArgument);
        }
        if data.is_empty() {
            return Ok(());
        }
        let cipher = A::new(key);
        let mut chain = *iv;
        for chunk in data.as_chunks_mut::<AES_BLOCK_LEN>().0 {
            let mut block = *chunk;
            for (dst, &c) in block.iter_mut().zip(chain.iter()) {
                *dst ^= c;
            }
            cipher.encrypt_block(&mut block);
            *chunk = block;
            chain = block;
        }
        chain.zeroize();
        Ok(())
    }

    /// Decrypt `data` in place using AES-256-CBC via the configured [`BlockCipher256`].
    pub fn aes256_cbc_decrypt(
        &self,
        key: &[u8; AES_KEY_LEN],
        iv: &[u8; AES_BLOCK_LEN],
        data: &mut [u8],
    ) -> Result<(), CryptoError> {
        if !data.len().is_multiple_of(AES_BLOCK_LEN) {
            return Err(CryptoError::InvalidArgument);
        }
        if data.is_empty() {
            return Ok(());
        }
        let cipher = A::new(key);
        let mut chain = *iv;
        for chunk in data.as_chunks_mut::<AES_BLOCK_LEN>().0 {
            let ct_block = *chunk;
            let mut pt_block = ct_block;
            cipher.decrypt_block(&mut pt_block);
            for (dst, (&d, &c)) in chunk.iter_mut().zip(pt_block.iter().zip(chain.iter())) {
                *dst = d ^ c;
            }
            chain = ct_block;
            pt_block.zeroize();
        }
        chain.zeroize();
        Ok(())
    }

    /// Dispatch a single-page wire IPC request directly in place on `page`.
    ///
    /// Shared verbatim between `baosk-crypto-svc`'s Xous server loop and
    /// host-side wire-loopback E2E tests.
    pub fn dispatch_wire(&mut self, opcode: CryptoOpcode, page: &mut [u8]) {
        match opcode {
            CryptoOpcode::GenerateEcdsa256 => {
                let mut reply = KeyGen256Wire::new_generate();
                match self.generate_ecdsa256() {
                    Ok((handle, x, y)) => {
                        reply.status = CryptoStatus::Ok;
                        reply.handle = handle;
                        reply.x = x;
                        reply.y = y;
                    }
                    Err(err) => reply.status = CryptoStatus::from(err),
                }
                let _ = reply.encode(page);
            }
            CryptoOpcode::Ecdsa256PublicKey => {
                let mut wire = match KeyGen256Wire::decode(page) {
                    Ok(w) => w,
                    Err(err) => {
                        let mut reply = KeyGen256Wire::new_generate();
                        reply.status = CryptoStatus::from(err);
                        let _ = reply.encode(page);
                        return;
                    }
                };
                match self.ecdsa256_public_key(&wire.handle) {
                    Ok((x, y)) => {
                        wire.status = CryptoStatus::Ok;
                        wire.x = x;
                        wire.y = y;
                    }
                    Err(err) => {
                        wire.status = CryptoStatus::from(err);
                        wire.x = [0u8; P256_FIELD_LEN];
                        wire.y = [0u8; P256_FIELD_LEN];
                    }
                }
                let _ = wire.encode(page);
            }
            CryptoOpcode::SignEcdsa256 => {
                let result = SignWire::decode_request(page, WRAPPED_ES256_HANDLE_LEN).and_then(
                    |(handle_slice, msg)| {
                        let handle: [u8; WRAPPED_ES256_HANDLE_LEN] = handle_slice
                            .try_into()
                            .map_err(|_| CryptoError::InvalidArgument)?;
                        self.sign_ecdsa256(&handle, msg)
                    },
                );
                match result {
                    Ok(sig) => {
                        let _ = SignWire::encode_reply(CryptoStatus::Ok, &sig, page);
                    }
                    Err(err) => {
                        let _ = SignWire::encode_reply(CryptoStatus::from(err), &[], page);
                    }
                }
            }
            CryptoOpcode::GenerateEcdsa384 => {
                #[cfg(feature = "es384")]
                {
                    let mut reply = KeyGen384Wire::new_generate();
                    match self.generate_ecdsa384() {
                        Ok((handle, x, y)) => {
                            reply.status = CryptoStatus::Ok;
                            reply.handle = handle;
                            reply.x = x;
                            reply.y = y;
                        }
                        Err(err) => reply.status = CryptoStatus::from(err),
                    }
                    let _ = reply.encode(page);
                }
                #[cfg(not(feature = "es384"))]
                {
                    let mut reply = KeyGen384Wire::new_generate();
                    reply.status = CryptoStatus::InvalidArgument;
                    let _ = reply.encode(page);
                }
            }
            CryptoOpcode::Ecdsa384PublicKey => {
                #[cfg(feature = "es384")]
                {
                    let mut wire = match KeyGen384Wire::decode(page) {
                        Ok(w) => w,
                        Err(err) => {
                            let mut reply = KeyGen384Wire::new_generate();
                            reply.status = CryptoStatus::from(err);
                            let _ = reply.encode(page);
                            return;
                        }
                    };
                    match self.ecdsa384_public_key(&wire.handle) {
                        Ok((x, y)) => {
                            wire.status = CryptoStatus::Ok;
                            wire.x = x;
                            wire.y = y;
                        }
                        Err(err) => {
                            wire.status = CryptoStatus::from(err);
                            wire.x = [0u8; P384_FIELD_LEN];
                            wire.y = [0u8; P384_FIELD_LEN];
                        }
                    }
                    let _ = wire.encode(page);
                }
                #[cfg(not(feature = "es384"))]
                {
                    let mut reply = KeyGen384Wire::new_generate();
                    reply.status = CryptoStatus::InvalidArgument;
                    let _ = reply.encode(page);
                }
            }
            CryptoOpcode::SignEcdsa384 => {
                #[cfg(feature = "es384")]
                {
                    let result = SignWire::decode_request(page, WRAPPED_ES384_HANDLE_LEN).and_then(
                        |(handle_slice, msg)| {
                            let handle: [u8; WRAPPED_ES384_HANDLE_LEN] = handle_slice
                                .try_into()
                                .map_err(|_| CryptoError::InvalidArgument)?;
                            self.sign_ecdsa384(&handle, msg)
                        },
                    );
                    match result {
                        Ok(sig) => {
                            let _ = SignWire::encode_reply(CryptoStatus::Ok, &sig, page);
                        }
                        Err(err) => {
                            let _ = SignWire::encode_reply(CryptoStatus::from(err), &[], page);
                        }
                    }
                }
                #[cfg(not(feature = "es384"))]
                {
                    let _ = SignWire::encode_reply(CryptoStatus::InvalidArgument, &[], page);
                }
            }
            CryptoOpcode::EcdhGenerate => {
                let mut reply = KeyGen256Wire::new_generate();
                match self.ecdh_generate() {
                    Ok((handle, x, y)) => {
                        reply.status = CryptoStatus::Ok;
                        reply.handle = handle;
                        reply.x = x;
                        reply.y = y;
                    }
                    Err(err) => reply.status = CryptoStatus::from(err),
                }
                let _ = reply.encode(page);
            }
            CryptoOpcode::EcdhAgree => {
                let mut wire = match EcdhAgreeWire::decode(page) {
                    Ok(w) => w,
                    Err(err) => {
                        let mut reply = EcdhAgreeWire::new_request(
                            [0u8; WRAPPED_ECDH_HANDLE_LEN],
                            [0u8; P256_FIELD_LEN],
                            [0u8; P256_FIELD_LEN],
                        );
                        reply.status = CryptoStatus::from(err);
                        let _ = reply.encode(page);
                        return;
                    }
                };
                match self.ecdh_agree(&wire.handle, &wire.x_or_secret, &wire.peer_y) {
                    Ok(shared) => {
                        wire.status = CryptoStatus::Ok;
                        wire.x_or_secret = shared;
                        wire.peer_y.zeroize();
                    }
                    Err(err) => {
                        wire.status = CryptoStatus::from(err);
                        wire.x_or_secret.zeroize();
                        wire.peer_y.zeroize();
                    }
                }
                let _ = wire.encode(page);
            }
            CryptoOpcode::Aes256CbcEncrypt => {
                let (mut key, iv, data_len) = match Aes256CbcWire::decode_header(page) {
                    Ok(parts) => parts,
                    Err(err) => {
                        Aes256CbcWire::finalize_reply(CryptoStatus::from(err), 0, page);
                        return;
                    }
                };
                let data_slice =
                    &mut page[Aes256CbcWire::DATA_OFFSET..Aes256CbcWire::DATA_OFFSET + data_len];
                let status = match self.aes256_cbc_encrypt(&key, &iv, data_slice) {
                    Ok(()) => CryptoStatus::Ok,
                    Err(err) => CryptoStatus::from(err),
                };
                key.zeroize();
                Aes256CbcWire::finalize_reply(status, data_len, page);
            }
            CryptoOpcode::Aes256CbcDecrypt => {
                let (mut key, iv, data_len) = match Aes256CbcWire::decode_header(page) {
                    Ok(parts) => parts,
                    Err(err) => {
                        Aes256CbcWire::finalize_reply(CryptoStatus::from(err), 0, page);
                        return;
                    }
                };
                let data_slice =
                    &mut page[Aes256CbcWire::DATA_OFFSET..Aes256CbcWire::DATA_OFFSET + data_len];
                let status = match self.aes256_cbc_decrypt(&key, &iv, data_slice) {
                    Ok(()) => CryptoStatus::Ok,
                    Err(err) => CryptoStatus::from(err),
                };
                key.zeroize();
                Aes256CbcWire::finalize_reply(status, data_len, page);
            }
            CryptoOpcode::GetRandom => match GetRandomWire::decode_request(page) {
                Ok(len) => {
                    page[0] = CryptoStatus::Ok as u8;
                    page[1] = 0;
                    page[2..4].copy_from_slice(&(len as u16).to_le_bytes());
                    self.fill_random(
                        &mut page[GetRandomWire::DATA_OFFSET..GetRandomWire::DATA_OFFSET + len],
                    );
                    page[GetRandomWire::DATA_OFFSET + len..GetRandomWire::WIRE_LEN].fill(0);
                }
                Err(err) => {
                    if page.len() >= GetRandomWire::WIRE_LEN {
                        page[0] = CryptoStatus::from(err) as u8;
                        page[1] = 0;
                        page[2..4].fill(0);
                        page[GetRandomWire::DATA_OFFSET..GetRandomWire::WIRE_LEN].fill(0);
                    }
                }
            },
        }
    }
}

fn p256_point_coords(
    point: &p256::Sec1Point,
) -> Result<([u8; P256_FIELD_LEN], [u8; P256_FIELD_LEN]), CryptoError> {
    let x_bytes = point.x().ok_or(CryptoError::CryptoError)?;
    let y_bytes = point.y().ok_or(CryptoError::CryptoError)?;
    let mut x = [0u8; P256_FIELD_LEN];
    let mut y = [0u8; P256_FIELD_LEN];
    x.copy_from_slice(x_bytes.as_slice());
    y.copy_from_slice(y_bytes.as_slice());
    Ok((x, y))
}

fn p256_verifying_coords(
    vk: &p256::ecdsa::VerifyingKey,
) -> Result<([u8; P256_FIELD_LEN], [u8; P256_FIELD_LEN]), CryptoError> {
    let point = vk.to_sec1_point(false);
    p256_point_coords(&point)
}

#[cfg(feature = "es384")]
fn p384_verifying_coords(
    vk: &p384::ecdsa::VerifyingKey,
) -> Result<([u8; P384_FIELD_LEN], [u8; P384_FIELD_LEN]), CryptoError> {
    let point = vk.to_sec1_point(false);
    let x_bytes = point.x().ok_or(CryptoError::CryptoError)?;
    let y_bytes = point.y().ok_or(CryptoError::CryptoError)?;
    let mut x = [0u8; P384_FIELD_LEN];
    let mut y = [0u8; P384_FIELD_LEN];
    x.copy_from_slice(x_bytes.as_slice());
    y.copy_from_slice(y_bytes.as_slice());
    Ok((x, y))
}

#[cfg(all(test, feature = "soft-aes"))]
mod tests {
    use super::*;
    use crate::{CheckedEntropy, TestEntropy};
    use p256::ecdsa::signature::Verifier as _;

    fn make_vault(key_byte: u8, seed: u64) -> CryptoVault<SoftAes256Block, CheckedEntropy<TestEntropy>> {
        let key = VaultWrappingKey::new([key_byte; VAULT_KEY_LEN]);
        CryptoVault::new(&key, CheckedEntropy::new(TestEntropy::new(seed)))
    }

    #[test]
    fn vault_wrapping_key_is_zeroize_on_drop_and_redacted() {
        fn assert_zod<T: ZeroizeOnDrop>() {}
        assert_zod::<VaultWrappingKey>();
        let key = VaultWrappingKey::new([0xAB; VAULT_KEY_LEN]);
        let dbg = alloc::format!("{key:?}");
        assert_eq!(dbg, "VaultWrappingKey([REDACTED])");
        assert!(!dbg.contains("ab") && !dbg.contains("AB"));
    }

    #[test]
    fn es256_generate_pubkey_sign_verify_and_tamper_checks() {
        let mut vault = make_vault(0x11, 100);
        let (handle, x, y) = vault.generate_ecdsa256().unwrap();
        assert_eq!(vault.ecdsa256_public_key(&handle).unwrap(), (x, y));

        let msg = b"webauthn-es256-assertion-message";
        let sig_der = vault.sign_ecdsa256(&handle, msg).unwrap();
        // RFC 6979 determinism check
        assert_eq!(sig_der, vault.sign_ecdsa256(&handle, msg).unwrap());

        // Independently verify signature with p256 VerifyingKey
        let sec1 = p256::Sec1Point::from_affine_coordinates((&x).into(), (&y).into(), false);
        let vk = p256::ecdsa::VerifyingKey::from_sec1_point(&sec1).unwrap();
        let sig = p256::ecdsa::Signature::from_der(&sig_der).unwrap();
        vk.verify(msg, &sig).unwrap();

        // 1-bit tamper in handle fails AEAD authentication
        let mut tampered = handle;
        tampered[20] ^= 0x01;
        assert_eq!(vault.sign_ecdsa256(&tampered, msg), Err(CryptoError::AuthFailed));
        assert_eq!(vault.ecdsa256_public_key(&tampered), Err(CryptoError::AuthFailed));

        // Wrong wrapping key fails AEAD authentication
        let other_vault = make_vault(0x22, 101);
        assert_eq!(
            other_vault.sign_ecdsa256(&handle, msg),
            Err(CryptoError::AuthFailed)
        );
    }

    #[cfg(feature = "es384")]
    #[test]
    fn es384_generate_pubkey_sign_verify_and_tamper_checks() {
        use p384::ecdsa::signature::Verifier as _;

        let mut vault = make_vault(0x33, 200);
        let (handle, x, y) = vault.generate_ecdsa384().unwrap();
        assert_eq!(vault.ecdsa384_public_key(&handle).unwrap(), (x, y));

        let msg = b"webauthn-es384-assertion-message";
        let sig_der = vault.sign_ecdsa384(&handle, msg).unwrap();
        assert_eq!(sig_der, vault.sign_ecdsa384(&handle, msg).unwrap());

        let sec1 = p384::Sec1Point::from_affine_coordinates((&x).into(), (&y).into(), false);
        let vk = p384::ecdsa::VerifyingKey::from_sec1_point(&sec1).unwrap();
        let sig = p384::ecdsa::Signature::from_der(&sig_der).unwrap();
        vk.verify(msg, &sig).unwrap();

        let mut tampered = handle;
        tampered[60] ^= 0x80;
        assert_eq!(vault.sign_ecdsa384(&tampered, msg), Err(CryptoError::AuthFailed));
    }

    #[test]
    fn ecdh_agreement_symmetry_invalid_point_and_cross_alg_isolation() {
        let mut vault = make_vault(0x44, 300);
        let (h_a, ax, ay) = vault.ecdh_generate().unwrap();
        let (h_b, bx, by) = vault.ecdh_generate().unwrap();

        let s_ab = vault.ecdh_agree(&h_a, &bx, &by).unwrap();
        let s_ba = vault.ecdh_agree(&h_b, &ax, &ay).unwrap();
        assert_eq!(s_ab, s_ba);
        assert_ne!(s_ab, [0u8; 32]);

        // Off-curve point is rejected with InvalidPoint
        assert_eq!(
            vault.ecdh_agree(&h_a, &[0x01; 32], &[0x02; 32]),
            Err(CryptoError::InvalidPoint)
        );

        // Cross-algorithm handle confusion MUST fail AEAD AAD authentication!
        let (es256_h, _, _) = vault.generate_ecdsa256().unwrap();
        assert_eq!(
            vault.ecdh_agree(&es256_h, &bx, &by),
            Err(CryptoError::AuthFailed),
            "ES256 handle must not be usable as an ECDH handle"
        );
        assert_eq!(
            vault.sign_ecdsa256(&h_a, b"forged"),
            Err(CryptoError::AuthFailed),
            "ECDH handle must not be usable as an ES256 signing handle"
        );
    }

    #[test]
    fn aes256_cbc_roundtrip_and_nist_sp800_38a_vector() {
        let vault = make_vault(0x55, 400);
        // NIST SP 800-38A F.2.5 CBC-AES256.Encrypt
        let key: [u8; 32] = [
            0x60, 0x3d, 0xeb, 0x10, 0x15, 0xca, 0x71, 0xbe, 0x2b, 0x73, 0xae, 0xf0, 0x85, 0x7d,
            0x77, 0x81, 0x1f, 0x35, 0x2c, 0x07, 0x3b, 0x61, 0x08, 0xd7, 0x2d, 0x98, 0x10, 0xa3,
            0x09, 0x14, 0xdf, 0xf4,
        ];
        let iv: [u8; 16] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f,
        ];
        let pt: [u8; 32] = [
            0x6b, 0xc1, 0xbe, 0xe2, 0x2e, 0x40, 0x9f, 0x96, 0xe9, 0x3d, 0x7e, 0x11, 0x73, 0x93,
            0x17, 0x2a, 0xae, 0x2d, 0x8a, 0x57, 0x1e, 0x03, 0xac, 0x9c, 0x9e, 0xb7, 0x6f, 0xac,
            0x45, 0xaf, 0x8e, 0x51,
        ];
        let expected_ct: [u8; 32] = [
            0xf5, 0x8c, 0x4c, 0x04, 0xd6, 0xe5, 0xf1, 0xba, 0x77, 0x9e, 0xab, 0xfb, 0x5f, 0x7b,
            0xfb, 0xd6, 0x9c, 0xfc, 0x4e, 0x96, 0x7e, 0xdb, 0x80, 0x8d, 0x67, 0x9f, 0x77, 0x7b,
            0xc6, 0x70, 0x2c, 0x7d,
        ];

        let mut buf = pt;
        vault.aes256_cbc_encrypt(&key, &iv, &mut buf).unwrap();
        assert_eq!(buf, expected_ct);

        vault.aes256_cbc_decrypt(&key, &iv, &mut buf).unwrap();
        assert_eq!(buf, pt);

        // Misaligned length rejected
        assert_eq!(
            vault.aes256_cbc_encrypt(&key, &iv, &mut [0u8; 17]),
            Err(CryptoError::InvalidArgument)
        );
    }

    #[test]
    fn wire_dispatch_roundtrip_all_opcodes() {
        let mut vault = make_vault(0x77, 500);
        let mut page = [0u8; 4096];

        // GenerateEcdsa256 -> SignEcdsa256 -> Ecdsa256PublicKey
        vault.dispatch_wire(CryptoOpcode::GenerateEcdsa256, &mut page);
        let kg = KeyGen256Wire::decode(&page).unwrap();
        assert_eq!(kg.status, CryptoStatus::Ok);

        SignWire::encode_request(&kg.handle, b"wire-msg", &mut page).unwrap();
        vault.dispatch_wire(CryptoOpcode::SignEcdsa256, &mut page);
        let sig = SignWire::decode_reply(&page).unwrap().to_vec();
        assert_eq!(sig[0], 0x30);

        KeyGen256Wire::new_public_key_request(kg.handle)
            .encode(&mut page)
            .unwrap();
        vault.dispatch_wire(CryptoOpcode::Ecdsa256PublicKey, &mut page);
        let pk = KeyGen256Wire::decode(&page).unwrap();
        assert_eq!(pk.status, CryptoStatus::Ok);
        assert_eq!((pk.x, pk.y), (kg.x, kg.y));

        // GetRandom
        GetRandomWire::encode_request(32, &mut page).unwrap();
        vault.dispatch_wire(CryptoOpcode::GetRandom, &mut page);
        let mut rnd = [0u8; 32];
        GetRandomWire::decode_reply_into(&mut page, &mut rnd).unwrap();
        assert_ne!(rnd, [0u8; 32]);
    }
}
