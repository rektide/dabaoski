//! Isolated opaque-key-handle cryptographic vault engine (`baosk-uyc.2`).
//!
//! [`CryptoVault`] owns the 32-byte ChaCha20-Poly1305 key-vault wrapping key,
//! all raw elliptic-curve private scalars (`p256` / `p384`), a pluggable
//! [`BlockCipher256`] AES-256 backend (software on host; RISC-V **`Zkn`**
//! hardware AES-256 in `dabaoski-crypto-svc` on Dabao), and pluggable
//! [`VaultHashers`] SHA-256/SHA-384 backends (software on host / opt-in
//! `software-sha2`; Baochip-1x SCE ComboHash hardware SHA-2 by default on Dabao).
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

#[cfg(feature = "ml-dsa")]
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::fmt;
use core::marker::PhantomData;

use chacha20poly1305::aead::inout::InOutBuf;
use chacha20poly1305::{AeadInOut, ChaCha20Poly1305, Key, KeyInit, Nonce, Tag};
use digest::Digest;
use digest::block_api::BlockSizeUser;
use ecdsa::signature::SignatureEncoding as _;
use p256::elliptic_curve::Generate as _;
use p256::elliptic_curve::sec1::ToSec1Point as _;
use rand_core::{Infallible, TryCryptoRng, TryRng};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::EntropySource;
use crate::api::{
    AES_BLOCK_LEN, AES_KEY_LEN, Aes256CbcWire, CryptoError, CryptoOpcode, CryptoStatus,
    EcdhAgreeWire, GeneratedKey256, GetRandomWire, KeyGen256Wire, KeyGen384Wire, MAX_SIGN_MSG_LEN,
    P256_FIELD_LEN, SignWire, WRAPPED_ECDH_HANDLE_LEN, WRAPPED_ES256_HANDLE_LEN,
};
#[cfg(feature = "es384")]
use crate::api::{GeneratedKey384, P384_FIELD_LEN, WRAPPED_ES384_HANDLE_LEN};
#[cfg(feature = "ed25519")]
use crate::api::{
    ED25519_PUBLIC_KEY_LEN, ED25519_SEED_LEN, ED25519_SIG_LEN, Ed25519KeyGenWire, GeneratedEd25519,
    WRAPPED_ED25519_HANDLE_LEN,
};
#[cfg(feature = "ml-dsa")]
use crate::api::{
    GeneratedMlDsa44, GeneratedMlDsa65, MlDsaKeyGenWire, MlDsaSignWire, WRAPPED_ML_DSA44_HANDLE_LEN,
    WRAPPED_ML_DSA65_HANDLE_LEN,
};
#[cfg(feature = "ml-dsa")]
use crate::pqc::{ML_DSA_44, ML_DSA_65, ML_DSA_SEED_LEN};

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
    #[cfg(feature = "ml-dsa")]
    MlDsa44 = 4,
    #[cfg(feature = "ml-dsa")]
    MlDsa65 = 5,
    #[cfg(feature = "ed25519")]
    Ed25519 = 6,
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
/// - Dabao `dabaoski-crypto-svc` plugs in `xous-core`'s RISC-V **`Zkn`** hardware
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

/// Pluggable SHA-2 digest backends for [`CryptoVault`] ECDSA signing
/// (both message hashing and RFC 6979 deterministic nonce generation).
///
/// - Host tests and `--features software-sha2` builds use [`SoftVaultHashers`]
///   (RustCrypto software `sha2 0.11`).
/// - Dabao `dabaoski-crypto-svc` (default) plugs in Baochip-1x SCE ComboHash
///   hardware `dabaoski_xous_sha2::{HwSha256, HwSha384}`.
pub trait VaultHashers {
    /// SHA-256 digest used for ES256 (NIST P-256) message hashing and RFC 6979 `k` generation.
    type Sha256: Digest<OutputSize = digest::consts::U32> + BlockSizeUser;

    /// SHA-384 digest used for ES384 (NIST P-384) message hashing and RFC 6979 `k` generation.
    #[cfg(feature = "es384")]
    type Sha384: Digest<OutputSize = digest::consts::U48> + BlockSizeUser;
}

/// Software SHA-256 / SHA-384 [`VaultHashers`] backed by RustCrypto `sha2 0.11`.
#[cfg(feature = "soft-sha2")]
pub struct SoftVaultHashers;

#[cfg(feature = "soft-sha2")]
impl VaultHashers for SoftVaultHashers {
    type Sha256 = sha2::Sha256;

    #[cfg(feature = "es384")]
    type Sha384 = sha2::Sha384;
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
/// `chacha20poly1305/zeroize`), the health-checked entropy source `R`, the
/// pluggable AES-256 block cipher `A`, and the pluggable SHA-2 hashers `H`.
pub struct CryptoVault<A, R, H> {
    cipher: ChaCha20Poly1305,
    rng: R,
    _aes: PhantomData<A>,
    _hashers: PhantomData<H>,
}

impl<A, R, H> fmt::Debug for CryptoVault<A, R, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CryptoVault").finish_non_exhaustive()
    }
}

impl<A: BlockCipher256, R: EntropySource, H: VaultHashers> CryptoVault<A, R, H> {
    /// Construct a new vault with chip-bound `wrapping_key` and entropy source `rng`.
    pub fn new(wrapping_key: &VaultWrappingKey, rng: R) -> Self {
        let mut key_arr = Key::from(*wrapping_key.as_bytes());
        let cipher = ChaCha20Poly1305::new(&key_arr);
        key_arr.as_mut_slice().zeroize();
        Self {
            cipher,
            rng,
            _aes: PhantomData,
            _hashers: PhantomData,
        }
    }

    /// Fill `dest` from the vault's health-checked entropy source.
    pub fn fill_random(&mut self, dest: &mut [u8]) {
        self.rng.fill_random(dest);
    }

    fn wrap_scalar<const N: usize, const HANDLE: usize>(
        &mut self,
        tag: KeyAlgTag,
        scalar: &[u8; N],
    ) -> Result<[u8; HANDLE], CryptoError> {
        const {
            assert!(HANDLE == NONCE_LEN + N + TAG_LEN);
        }
        let aad = build_handle_aad(tag);
        let mut nonce_bytes = Zeroizing::new([0u8; NONCE_LEN]);
        self.rng.fill_random(&mut *nonce_bytes);
        let nonce = Nonce::from(*nonce_bytes);

        let mut handle = [0u8; HANDLE];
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

    fn unwrap_scalar<const N: usize, const HANDLE: usize>(
        &self,
        tag: KeyAlgTag,
        handle: &[u8; HANDLE],
    ) -> Result<Zeroizing<[u8; N]>, CryptoError> {
        const {
            assert!(HANDLE == NONCE_LEN + N + TAG_LEN);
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
        let secret_key = {
            let mut rng = VaultRngAdapter(&mut self.rng);
            p256::SecretKey::generate_from_rng(&mut rng)
        };
        let point = secret_key.public_key().to_sec1_point(false);
        let (x, y) = p256_point_coords(&point)?;
        let mut raw_scalar = Zeroizing::new([0u8; P256_FIELD_LEN]);
        raw_scalar.copy_from_slice(secret_key.to_bytes().as_slice());
        drop(secret_key);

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
        let secret_key = p256::SecretKey::from_bytes((&*scalar).into())
            .map_err(|_| CryptoError::CryptoError)?;
        let point = secret_key.public_key().to_sec1_point(false);
        p256_point_coords(&point)
    }

    /// Unwrap an ES256 handle, sign `msg` (RFC 6979 deterministic ECDSA-SHA256
    /// using `H::Sha256` for both message hashing and nonce derivation),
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
        let secret_key = p256::SecretKey::from_bytes((&*scalar).into())
            .map_err(|_| CryptoError::CryptoError)?;
        let nonzero = Zeroizing::new(secret_key.to_nonzero_scalar());
        drop(secret_key);

        let digest = <H::Sha256 as Digest>::digest(msg);
        let (sig, _recid) = ecdsa::hazmat::sign_prehashed_rfc6979::<p256::NistP256, H::Sha256>(
            &nonzero, &digest, &[],
        );
        Ok(sig.to_der().to_vec())
    }

    /// Generate an ES384 (NIST P-384) signing keypair and return `(wrapped_handle, x, y)`.
    #[cfg(feature = "es384")]
    pub fn generate_ecdsa384(&mut self) -> Result<GeneratedKey384, CryptoError> {
        let secret_key = {
            let mut rng = VaultRngAdapter(&mut self.rng);
            p384::SecretKey::generate_from_rng(&mut rng)
        };
        let point = secret_key.public_key().to_sec1_point(false);
        let (x, y) = p384_point_coords(&point)?;
        let mut raw_scalar = Zeroizing::new([0u8; P384_FIELD_LEN]);
        raw_scalar.copy_from_slice(secret_key.to_bytes().as_slice());
        drop(secret_key);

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
        let secret_key = p384::SecretKey::from_bytes((&*scalar).into())
            .map_err(|_| CryptoError::CryptoError)?;
        let point = secret_key.public_key().to_sec1_point(false);
        p384_point_coords(&point)
    }

    /// Unwrap an ES384 handle, sign `msg` (RFC 6979 deterministic ECDSA-SHA384
    /// using `H::Sha384` for both message hashing and nonce derivation),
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
        let secret_key = p384::SecretKey::from_bytes((&*scalar).into())
            .map_err(|_| CryptoError::CryptoError)?;
        let nonzero = Zeroizing::new(secret_key.to_nonzero_scalar());
        drop(secret_key);

        let digest = <H::Sha384 as Digest>::digest(msg);
        let (sig, _recid) = ecdsa::hazmat::sign_prehashed_rfc6979::<p384::NistP384, H::Sha384>(
            &nonzero, &digest, &[],
        );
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

    /// Generate an Ed25519 (COSE `-8` / RFC 8032) signing keypair from a fresh 32-byte TRNG seed
    /// and return `(wrapped_seed_handle[60], public_key[32])`.
    ///
    /// Only the 32-byte Ed25519 seed is wrapped inside the opaque ChaCha20-Poly1305 handle
    /// (`12 B nonce || 32 B seed || 16 B tag = 60 B`, bound to `KeyAlgTag::Ed25519 = 6`).
    /// Both the seed and expanded keypair are zeroized immediately on drop.
    #[cfg(feature = "ed25519")]
    pub fn generate_ed25519(&mut self) -> Result<GeneratedEd25519, CryptoError> {
        let mut seed = Zeroizing::new([0u8; ED25519_SEED_LEN]);
        self.rng.fill_random(&mut *seed);

        let kp = ed25519_keypair_from_seed(&seed)?;
        let pk: [u8; ED25519_PUBLIC_KEY_LEN] = *kp.0.pk;
        drop(kp);

        let handle = self.wrap_scalar::<ED25519_SEED_LEN, WRAPPED_ED25519_HANDLE_LEN>(
            KeyAlgTag::Ed25519,
            &seed,
        )?;
        Ok((handle, pk))
    }

    /// Validate an Ed25519 wrapped seed handle and derive its 32-byte public key.
    #[cfg(feature = "ed25519")]
    pub fn ed25519_public_key(
        &self,
        handle: &[u8; WRAPPED_ED25519_HANDLE_LEN],
    ) -> Result<[u8; ED25519_PUBLIC_KEY_LEN], CryptoError> {
        let seed = self.unwrap_scalar::<ED25519_SEED_LEN, WRAPPED_ED25519_HANDLE_LEN>(
            KeyAlgTag::Ed25519,
            handle,
        )?;
        let kp = ed25519_keypair_from_seed(&seed)?;
        Ok(*kp.0.pk)
    }

    /// Unwrap an Ed25519 seed handle, compute a deterministic RFC 8032 signature (`64 B`)
    /// over `msg`, and immediately zeroize the unwrapped seed and expanded keypair.
    #[cfg(feature = "ed25519")]
    pub fn sign_ed25519(
        &self,
        handle: &[u8; WRAPPED_ED25519_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<[u8; ED25519_SIG_LEN], CryptoError> {
        if msg.len() > MAX_SIGN_MSG_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let seed = self.unwrap_scalar::<ED25519_SEED_LEN, WRAPPED_ED25519_HANDLE_LEN>(
            KeyAlgTag::Ed25519,
            handle,
        )?;
        let kp = ed25519_keypair_from_seed(&seed)?;
        let sig = kp.0.sk.sign(msg, None);
        Ok(*sig)
    }

    /// Generate a FIPS 204 ML-DSA-44 keypair from a fresh 32-byte TRNG seed `xi`,
    /// returning `(wrapped_seed_handle[60], encoded_public_key[1312])`.
    ///
    /// Only the 32-byte FIPS 204 seed is wrapped into the opaque handle (`12 B nonce +
    /// 32 B seed + 16 B Poly1305 tag = 60 B`, bound to `KeyAlgTag::MlDsa44`); the expanded
    /// signing key and seed are zeroized immediately on drop.
    #[cfg(feature = "ml-dsa")]
    pub fn generate_ml_dsa44(&mut self) -> Result<GeneratedMlDsa44, CryptoError> {
        self.generate_ml_dsa_inner::<ml_dsa::MlDsa44, { ML_DSA_44.public_key_bytes }>(
            KeyAlgTag::MlDsa44,
        )
    }

    /// Unwrap an ML-DSA-44 seed handle and deterministically re-derive its 1,312-byte public key.
    #[cfg(feature = "ml-dsa")]
    pub fn ml_dsa44_public_key(
        &self,
        handle: &[u8; WRAPPED_ML_DSA44_HANDLE_LEN],
    ) -> Result<Box<[u8; ML_DSA_44.public_key_bytes]>, CryptoError> {
        self.ml_dsa_public_key_inner::<ml_dsa::MlDsa44, { ML_DSA_44.public_key_bytes }>(
            KeyAlgTag::MlDsa44,
            handle,
        )
    }

    /// Unwrap an ML-DSA-44 seed handle and compute a FIPS 204 hedged (randomized) signature
    /// (`2,420 B`) over `msg` with empty context string (`b""`).
    #[cfg(feature = "ml-dsa")]
    pub fn sign_ml_dsa44(
        &mut self,
        handle: &[u8; WRAPPED_ML_DSA44_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Box<[u8; ML_DSA_44.signature_bytes]>, CryptoError> {
        self.sign_ml_dsa_hedged_inner::<ml_dsa::MlDsa44, { ML_DSA_44.signature_bytes }>(
            KeyAlgTag::MlDsa44,
            handle,
            msg,
        )
    }

    /// Unwrap an ML-DSA-44 seed handle and compute a FIPS 204 deterministic signature
    /// (`2,420 B`) over `msg` with empty context string (`b""`).
    #[cfg(feature = "ml-dsa")]
    pub fn sign_ml_dsa44_deterministic(
        &self,
        handle: &[u8; WRAPPED_ML_DSA44_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Box<[u8; ML_DSA_44.signature_bytes]>, CryptoError> {
        self.sign_ml_dsa_deterministic_inner::<ml_dsa::MlDsa44, { ML_DSA_44.signature_bytes }>(
            KeyAlgTag::MlDsa44,
            handle,
            msg,
        )
    }

    /// Generate a FIPS 204 ML-DSA-65 keypair from a fresh 32-byte TRNG seed `xi`,
    /// returning `(wrapped_seed_handle[60], encoded_public_key[1952])`.
    ///
    /// Only the 32-byte FIPS 204 seed is wrapped into the opaque handle (`12 B nonce +
    /// 32 B seed + 16 B Poly1305 tag = 60 B`, bound to `KeyAlgTag::MlDsa65`); the expanded
    /// signing key and seed are zeroized immediately on drop.
    #[cfg(feature = "ml-dsa")]
    pub fn generate_ml_dsa65(&mut self) -> Result<GeneratedMlDsa65, CryptoError> {
        self.generate_ml_dsa_inner::<ml_dsa::MlDsa65, { ML_DSA_65.public_key_bytes }>(
            KeyAlgTag::MlDsa65,
        )
    }

    /// Unwrap an ML-DSA-65 seed handle and deterministically re-derive its 1,952-byte public key.
    #[cfg(feature = "ml-dsa")]
    pub fn ml_dsa65_public_key(
        &self,
        handle: &[u8; WRAPPED_ML_DSA65_HANDLE_LEN],
    ) -> Result<Box<[u8; ML_DSA_65.public_key_bytes]>, CryptoError> {
        self.ml_dsa_public_key_inner::<ml_dsa::MlDsa65, { ML_DSA_65.public_key_bytes }>(
            KeyAlgTag::MlDsa65,
            handle,
        )
    }

    /// Unwrap an ML-DSA-65 seed handle and compute a FIPS 204 hedged (randomized) signature
    /// (`3,309 B`) over `msg` with empty context string (`b""`).
    #[cfg(feature = "ml-dsa")]
    pub fn sign_ml_dsa65(
        &mut self,
        handle: &[u8; WRAPPED_ML_DSA65_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Box<[u8; ML_DSA_65.signature_bytes]>, CryptoError> {
        self.sign_ml_dsa_hedged_inner::<ml_dsa::MlDsa65, { ML_DSA_65.signature_bytes }>(
            KeyAlgTag::MlDsa65,
            handle,
            msg,
        )
    }

    /// Unwrap an ML-DSA-65 seed handle and compute a FIPS 204 deterministic signature
    /// (`3,309 B`) over `msg` with empty context string (`b""`).
    #[cfg(feature = "ml-dsa")]
    pub fn sign_ml_dsa65_deterministic(
        &self,
        handle: &[u8; WRAPPED_ML_DSA65_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Box<[u8; ML_DSA_65.signature_bytes]>, CryptoError> {
        self.sign_ml_dsa_deterministic_inner::<ml_dsa::MlDsa65, { ML_DSA_65.signature_bytes }>(
            KeyAlgTag::MlDsa65,
            handle,
            msg,
        )
    }

    #[cfg(feature = "ml-dsa")]
    #[inline(never)]
    fn generate_ml_dsa_inner<P: ml_dsa::MlDsaParams, const PK_LEN: usize>(
        &mut self,
        tag: KeyAlgTag,
    ) -> Result<([u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN], Box<[u8; PK_LEN]>), CryptoError> {
        let mut seed = Zeroizing::new([0u8; ML_DSA_SEED_LEN]);
        self.rng.fill_random(&mut *seed);

        let pk = ml_dsa_derive_public_key::<P, PK_LEN>(&seed)?;
        let handle = self
            .wrap_scalar::<ML_DSA_SEED_LEN, { crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN }>(tag, &seed)?;
        Ok((handle, pk))
    }

    #[cfg(feature = "ml-dsa")]
    #[inline(never)]
    fn ml_dsa_public_key_inner<P: ml_dsa::MlDsaParams, const PK_LEN: usize>(
        &self,
        tag: KeyAlgTag,
        handle: &[u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN],
    ) -> Result<Box<[u8; PK_LEN]>, CryptoError> {
        let seed = self
            .unwrap_scalar::<ML_DSA_SEED_LEN, { crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN }>(
                tag, handle,
            )?;
        ml_dsa_derive_public_key::<P, PK_LEN>(&seed)
    }

    #[cfg(feature = "ml-dsa")]
    #[inline(never)]
    fn sign_ml_dsa_hedged_inner<P: ml_dsa::MlDsaParams, const SIG_LEN: usize>(
        &mut self,
        tag: KeyAlgTag,
        handle: &[u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Box<[u8; SIG_LEN]>, CryptoError> {
        if msg.len() > MAX_SIGN_MSG_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let seed = self
            .unwrap_scalar::<ML_DSA_SEED_LEN, { crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN }>(
                tag, handle,
            )?;
        // Keep `from_seed` (~60–86 KiB RV32IMAC stack frame) and `sign_randomized` in
        // separate non-inlined sibling frames so their peak stack footprints never overlap.
        let sk = ml_dsa_expand_seed::<P>(&seed);
        drop(seed);
        let mut rng = VaultRngAdapter(&mut self.rng);
        ml_dsa_sign_expanded_randomized::<P, _, SIG_LEN>(&sk, msg, &mut rng)
    }

    #[cfg(feature = "ml-dsa")]
    #[inline(never)]
    fn sign_ml_dsa_deterministic_inner<P: ml_dsa::MlDsaParams, const SIG_LEN: usize>(
        &self,
        tag: KeyAlgTag,
        handle: &[u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Box<[u8; SIG_LEN]>, CryptoError> {
        if msg.len() > MAX_SIGN_MSG_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let seed = self
            .unwrap_scalar::<ML_DSA_SEED_LEN, { crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN }>(
                tag, handle,
            )?;
        let sk = ml_dsa_expand_seed::<P>(&seed);
        drop(seed);
        ml_dsa_sign_expanded_deterministic::<P, SIG_LEN>(&sk, msg)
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
    /// Shared verbatim between `dabaoski-crypto-svc`'s Xous server loop and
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
            #[cfg(feature = "ml-dsa")]
            CryptoOpcode::GenerateMlDsa44 => match self.generate_ml_dsa44() {
                Ok((handle, pk)) => {
                    let _ = MlDsaKeyGenWire::encode_reply(CryptoStatus::Ok, &handle, &*pk, page);
                }
                Err(err) => {
                    let _ = MlDsaKeyGenWire::encode_reply(
                        CryptoStatus::from(err),
                        &[0u8; WRAPPED_ML_DSA44_HANDLE_LEN],
                        &[],
                        page,
                    );
                }
            },
            #[cfg(feature = "ml-dsa")]
            CryptoOpcode::MlDsa44PublicKey => {
                let result = MlDsaKeyGenWire::decode_public_key_request(page)
                    .and_then(|handle| self.ml_dsa44_public_key(&handle).map(|pk| (handle, pk)));
                match result {
                    Ok((handle, pk)) => {
                        let _ =
                            MlDsaKeyGenWire::encode_reply(CryptoStatus::Ok, &handle, &*pk, page);
                    }
                    Err(err) => {
                        let _ = MlDsaKeyGenWire::encode_reply(
                            CryptoStatus::from(err),
                            &[0u8; WRAPPED_ML_DSA44_HANDLE_LEN],
                            &[],
                            page,
                        );
                    }
                }
            }
            #[cfg(feature = "ml-dsa")]
            CryptoOpcode::SignMlDsa44 => {
                let result = MlDsaSignWire::decode_request(page).and_then(|(handle, msg)| {
                    // Copy message out so `self.sign_ml_dsa44` can borrow `&mut self` without
                    // aliasing the shared IPC page slice.
                    let msg_copy = msg.to_vec();
                    self.sign_ml_dsa44(&handle, &msg_copy)
                });
                match result {
                    Ok(sig) => {
                        let _ = MlDsaSignWire::encode_reply(CryptoStatus::Ok, &*sig, page);
                    }
                    Err(err) => {
                        let _ = MlDsaSignWire::encode_reply(CryptoStatus::from(err), &[], page);
                    }
                }
            }
            #[cfg(feature = "ml-dsa")]
            CryptoOpcode::GenerateMlDsa65 => match self.generate_ml_dsa65() {
                Ok((handle, pk)) => {
                    let _ = MlDsaKeyGenWire::encode_reply(CryptoStatus::Ok, &handle, &*pk, page);
                }
                Err(err) => {
                    let _ = MlDsaKeyGenWire::encode_reply(
                        CryptoStatus::from(err),
                        &[0u8; WRAPPED_ML_DSA65_HANDLE_LEN],
                        &[],
                        page,
                    );
                }
            },
            #[cfg(feature = "ml-dsa")]
            CryptoOpcode::MlDsa65PublicKey => {
                let result = MlDsaKeyGenWire::decode_public_key_request(page)
                    .and_then(|handle| self.ml_dsa65_public_key(&handle).map(|pk| (handle, pk)));
                match result {
                    Ok((handle, pk)) => {
                        let _ =
                            MlDsaKeyGenWire::encode_reply(CryptoStatus::Ok, &handle, &*pk, page);
                    }
                    Err(err) => {
                        let _ = MlDsaKeyGenWire::encode_reply(
                            CryptoStatus::from(err),
                            &[0u8; WRAPPED_ML_DSA65_HANDLE_LEN],
                            &[],
                            page,
                        );
                    }
                }
            }
            #[cfg(feature = "ml-dsa")]
            CryptoOpcode::SignMlDsa65 => {
                let result = MlDsaSignWire::decode_request(page).and_then(|(handle, msg)| {
                    let msg_copy = msg.to_vec();
                    self.sign_ml_dsa65(&handle, &msg_copy)
                });
                match result {
                    Ok(sig) => {
                        let _ = MlDsaSignWire::encode_reply(CryptoStatus::Ok, &*sig, page);
                    }
                    Err(err) => {
                        let _ = MlDsaSignWire::encode_reply(CryptoStatus::from(err), &[], page);
                    }
                }
            }
            #[cfg(feature = "ed25519")]
            CryptoOpcode::GenerateEd25519 => {
                let mut reply = Ed25519KeyGenWire::new_generate();
                match self.generate_ed25519() {
                    Ok((handle, pk)) => {
                        reply.status = CryptoStatus::Ok;
                        reply.handle = handle;
                        reply.public_key = pk;
                    }
                    Err(err) => reply.status = CryptoStatus::from(err),
                }
                let _ = reply.encode(page);
            }
            #[cfg(feature = "ed25519")]
            CryptoOpcode::Ed25519PublicKey => {
                let mut wire = match Ed25519KeyGenWire::decode(page) {
                    Ok(w) => w,
                    Err(err) => {
                        let mut reply = Ed25519KeyGenWire::new_generate();
                        reply.status = CryptoStatus::from(err);
                        let _ = reply.encode(page);
                        return;
                    }
                };
                match self.ed25519_public_key(&wire.handle) {
                    Ok(pk) => {
                        wire.status = CryptoStatus::Ok;
                        wire.public_key = pk;
                    }
                    Err(err) => {
                        wire.status = CryptoStatus::from(err);
                        wire.public_key = [0u8; ED25519_PUBLIC_KEY_LEN];
                    }
                }
                let _ = wire.encode(page);
            }
            #[cfg(feature = "ed25519")]
            CryptoOpcode::SignEd25519 => {
                let result = SignWire::decode_request(page, WRAPPED_ED25519_HANDLE_LEN).and_then(
                    |(handle_slice, msg)| {
                        let handle: [u8; WRAPPED_ED25519_HANDLE_LEN] = handle_slice
                            .try_into()
                            .map_err(|_| CryptoError::InvalidArgument)?;
                        self.sign_ed25519(&handle, msg)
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

#[cfg(feature = "es384")]
fn p384_point_coords(
    point: &p384::Sec1Point,
) -> Result<([u8; P384_FIELD_LEN], [u8; P384_FIELD_LEN]), CryptoError> {
    let x_bytes = point.x().ok_or(CryptoError::CryptoError)?;
    let y_bytes = point.y().ok_or(CryptoError::CryptoError)?;
    let mut x = [0u8; P384_FIELD_LEN];
    let mut y = [0u8; P384_FIELD_LEN];
    x.copy_from_slice(x_bytes.as_slice());
    y.copy_from_slice(y_bytes.as_slice());
    Ok((x, y))
}

/// RAII wrapper ensuring `ed25519_compact::SecretKey` (seed + pk) is scrubbed on drop.
#[cfg(feature = "ed25519")]
struct ZeroizingEd25519KeyPair(ed25519_compact::KeyPair);

#[cfg(feature = "ed25519")]
impl Drop for ZeroizingEd25519KeyPair {
    fn drop(&mut self) {
        self.0.sk.zeroize();
    }
}

#[cfg(feature = "ed25519")]
impl ZeroizeOnDrop for ZeroizingEd25519KeyPair {}

#[cfg(feature = "ed25519")]
fn ed25519_keypair_from_seed(
    seed: &[u8; ED25519_SEED_LEN],
) -> Result<ZeroizingEd25519KeyPair, CryptoError> {
    // Guard against `ed25519_compact::KeyPair::from_seed`'s panic on an all-zero seed.
    if seed.iter().all(|&b| b == 0) {
        return Err(CryptoError::CryptoError);
    }
    let mut ed_seed = ed25519_compact::Seed::new(*seed);
    let kp = ed25519_compact::KeyPair::from_seed(ed_seed);
    ed_seed.zeroize();
    Ok(ZeroizingEd25519KeyPair(kp))
}

#[cfg(feature = "ml-dsa")]
#[inline(never)]
fn ml_dsa_expand_seed<P: ml_dsa::MlDsaParams>(seed: &[u8; ML_DSA_SEED_LEN]) -> ml_dsa::SigningKey<P> {
    ml_dsa::SigningKey::<P>::from_seed(seed.into())
}

#[cfg(feature = "ml-dsa")]
#[inline(never)]
fn ml_dsa_derive_public_key<P: ml_dsa::MlDsaParams, const PK_LEN: usize>(
    seed: &[u8; ML_DSA_SEED_LEN],
) -> Result<Box<[u8; PK_LEN]>, CryptoError> {
    let sk = ml_dsa_expand_seed::<P>(seed);
    let vk_ref: &ml_dsa::VerifyingKey<P> = sk.as_ref();
    let pk_enc = vk_ref.encode();
    box_array_from_slice::<PK_LEN>(pk_enc.as_slice())
}

#[cfg(feature = "ml-dsa")]
#[inline(never)]
fn ml_dsa_sign_expanded_randomized<P: ml_dsa::MlDsaParams, R: TryCryptoRng, const SIG_LEN: usize>(
    sk: &ml_dsa::SigningKey<P>,
    msg: &[u8],
    rng: &mut R,
) -> Result<Box<[u8; SIG_LEN]>, CryptoError> {
    let sig = sk
        .expanded_key()
        .sign_randomized(msg, &[], rng)
        .map_err(|_| CryptoError::CryptoError)?;
    let sig_enc = sig.encode();
    box_array_from_slice::<SIG_LEN>(sig_enc.as_slice())
}

#[cfg(feature = "ml-dsa")]
#[inline(never)]
fn ml_dsa_sign_expanded_deterministic<P: ml_dsa::MlDsaParams, const SIG_LEN: usize>(
    sk: &ml_dsa::SigningKey<P>,
    msg: &[u8],
) -> Result<Box<[u8; SIG_LEN]>, CryptoError> {
    let sig = sk
        .expanded_key()
        .sign_deterministic(msg, &[])
        .map_err(|_| CryptoError::CryptoError)?;
    let sig_enc = sig.encode();
    box_array_from_slice::<SIG_LEN>(sig_enc.as_slice())
}

#[cfg(feature = "ml-dsa")]
fn box_array_from_slice<const N: usize>(slice: &[u8]) -> Result<Box<[u8; N]>, CryptoError> {
    if slice.len() != N {
        return Err(CryptoError::CryptoError);
    }
    let mut vec = Vec::with_capacity(N);
    vec.extend_from_slice(slice);
    vec.into_boxed_slice()
        .try_into()
        .map_err(|_| CryptoError::CryptoError)
}

#[cfg(all(test, feature = "soft-aes", feature = "soft-sha2"))]
mod tests {
    use super::*;
    use crate::{CheckedEntropy, TestEntropy};
    use core::sync::atomic::{AtomicUsize, Ordering};
    use p256::ecdsa::signature::{Signer as _, Verifier as _};

    fn make_vault(
        key_byte: u8,
        seed: u64,
    ) -> CryptoVault<SoftAes256Block, CheckedEntropy<TestEntropy>, SoftVaultHashers> {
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

    // Custom Digest wrappers that count every finalize() call to prove CryptoVault
    // routes BOTH message hashing AND RFC 6979 HMAC-DRBG through `VaultHashers`.
    static CUSTOM_SHA256_FINALIZES: AtomicUsize = AtomicUsize::new(0);
    #[cfg(feature = "es384")]
    static CUSTOM_SHA384_FINALIZES: AtomicUsize = AtomicUsize::new(0);

    #[derive(Clone, Default)]
    struct CountingSha256(sha2::Sha256);

    impl digest::HashMarker for CountingSha256 {}

    impl digest::OutputSizeUser for CountingSha256 {
        type OutputSize = digest::consts::U32;
    }

    impl BlockSizeUser for CountingSha256 {
        type BlockSize = <sha2::Sha256 as BlockSizeUser>::BlockSize;
    }

    impl digest::Update for CountingSha256 {
        fn update(&mut self, data: &[u8]) {
            digest::Update::update(&mut self.0, data);
        }
    }

    impl digest::Reset for CountingSha256 {
        fn reset(&mut self) {
            digest::Reset::reset(&mut self.0);
        }
    }

    impl digest::FixedOutput for CountingSha256 {
        fn finalize_into(self, out: &mut digest::Output<Self>) {
            CUSTOM_SHA256_FINALIZES.fetch_add(1, Ordering::Relaxed);
            digest::FixedOutput::finalize_into(self.0, out);
        }
    }

    impl digest::FixedOutputReset for CountingSha256 {
        fn finalize_into_reset(&mut self, out: &mut digest::Output<Self>) {
            CUSTOM_SHA256_FINALIZES.fetch_add(1, Ordering::Relaxed);
            digest::FixedOutputReset::finalize_into_reset(&mut self.0, out);
        }
    }

    #[cfg(feature = "es384")]
    #[derive(Clone, Default)]
    struct CountingSha384(sha2::Sha384);

    #[cfg(feature = "es384")]
    impl digest::HashMarker for CountingSha384 {}

    #[cfg(feature = "es384")]
    impl digest::OutputSizeUser for CountingSha384 {
        type OutputSize = digest::consts::U48;
    }

    #[cfg(feature = "es384")]
    impl BlockSizeUser for CountingSha384 {
        type BlockSize = <sha2::Sha384 as BlockSizeUser>::BlockSize;
    }

    #[cfg(feature = "es384")]
    impl digest::Update for CountingSha384 {
        fn update(&mut self, data: &[u8]) {
            digest::Update::update(&mut self.0, data);
        }
    }

    #[cfg(feature = "es384")]
    impl digest::Reset for CountingSha384 {
        fn reset(&mut self) {
            digest::Reset::reset(&mut self.0);
        }
    }

    #[cfg(feature = "es384")]
    impl digest::FixedOutput for CountingSha384 {
        fn finalize_into(self, out: &mut digest::Output<Self>) {
            CUSTOM_SHA384_FINALIZES.fetch_add(1, Ordering::Relaxed);
            digest::FixedOutput::finalize_into(self.0, out);
        }
    }

    #[cfg(feature = "es384")]
    impl digest::FixedOutputReset for CountingSha384 {
        fn finalize_into_reset(&mut self, out: &mut digest::Output<Self>) {
            CUSTOM_SHA384_FINALIZES.fetch_add(1, Ordering::Relaxed);
            digest::FixedOutputReset::finalize_into_reset(&mut self.0, out);
        }
    }

    struct CountingVaultHashers;

    impl VaultHashers for CountingVaultHashers {
        type Sha256 = CountingSha256;

        #[cfg(feature = "es384")]
        type Sha384 = CountingSha384;
    }

    #[test]
    fn custom_vault_hashers_match_rfc6979_and_reference_es256_es384() {
        let key = VaultWrappingKey::new([0x88; VAULT_KEY_LEN]);
        let mut vault = CryptoVault::<SoftAes256Block, _, CountingVaultHashers>::new(
            &key,
            CheckedEntropy::new(TestEntropy::new(0x6979)),
        );

        // RFC 6979 Appendix A.2.5 (NIST P-256 + SHA-256)
        let p256_x: [u8; 32] = [
            0xc9, 0xaf, 0xa9, 0xd8, 0x45, 0xba, 0x75, 0x16, 0x6b, 0x5c, 0x21, 0x57, 0x67, 0xb1,
            0xd6, 0x93, 0x4e, 0x50, 0xc3, 0xdb, 0x36, 0xe8, 0x9b, 0x12, 0x7b, 0x8a, 0x62, 0x2b,
            0x12, 0x0f, 0x67, 0x21,
        ];
        let p256_handle = vault
            .wrap_scalar::<P256_FIELD_LEN, WRAPPED_ES256_HANDLE_LEN>(KeyAlgTag::EcdsaP256, &p256_x)
            .unwrap();
        let ref_p256 = p256::ecdsa::SigningKey::from_bytes((&p256_x).into()).unwrap();

        let long_msg = [0x42u8; 600];
        for msg in [&b""[..], b"sample", b"test", &long_msg[..]] {
            let before = CUSTOM_SHA256_FINALIZES.load(Ordering::Relaxed);
            let vault_der = vault.sign_ecdsa256(&p256_handle, msg).unwrap();
            let after = CUSTOM_SHA256_FINALIZES.load(Ordering::Relaxed);
            // At least 1 message digest + multiple RFC 6979 HMAC-DRBG calls (>4).
            assert!(
                after - before >= 4,
                "expected custom SHA-256 hasher to drive message hash + RFC 6979, got {} calls",
                after - before
            );

            let ref_sig: p256::ecdsa::Signature = ref_p256.sign(msg);
            assert_eq!(
                vault_der,
                ref_sig.to_der().to_vec(),
                "ES256 DER mismatch vs reference p256::ecdsa::SigningKey"
            );
        }

        // Exact RFC 6979 Appendix A.2.5 raw (r || s) check on b"sample"
        let sample_sig256 =
            p256::ecdsa::Signature::from_der(&vault.sign_ecdsa256(&p256_handle, b"sample").unwrap())
                .unwrap();
        assert_eq!(
            sample_sig256.to_bytes().as_slice(),
            &[
                0xef, 0xd4, 0x8b, 0x2a, 0xac, 0xb6, 0xa8, 0xfd, 0x11, 0x40, 0xdd, 0x9c, 0xd4, 0x5e,
                0x81, 0xd6, 0x9d, 0x2c, 0x87, 0x7b, 0x56, 0xaa, 0xf9, 0x91, 0xc3, 0x4d, 0x0e, 0xa8,
                0x4e, 0xaf, 0x37, 0x16, 0xf7, 0xcb, 0x1c, 0x94, 0x2d, 0x65, 0x7c, 0x41, 0xd4, 0x36,
                0xc7, 0xa1, 0xb6, 0xe2, 0x9f, 0x65, 0xf3, 0xe9, 0x00, 0xdb, 0xb9, 0xaf, 0xf4, 0x06,
                0x4d, 0xc4, 0xab, 0x2f, 0x84, 0x3a, 0xcd, 0xa8,
            ]
        );

        #[cfg(feature = "es384")]
        {
            // RFC 6979 Appendix A.2.6 (NIST P-384 + SHA-384)
            let p384_x: [u8; 48] = [
                0x6b, 0x9d, 0x3d, 0xad, 0x2e, 0x1b, 0x8c, 0x1c, 0x05, 0xb1, 0x98, 0x75, 0xb6, 0x65,
                0x9f, 0x4d, 0xe2, 0x3c, 0x3b, 0x66, 0x7b, 0xf2, 0x97, 0xba, 0x9a, 0xa4, 0x77, 0x40,
                0x78, 0x71, 0x37, 0xd8, 0x96, 0xd5, 0x72, 0x4e, 0x4c, 0x70, 0xa8, 0x25, 0xf8, 0x72,
                0xc9, 0xea, 0x60, 0xd2, 0xed, 0xf5,
            ];
            let p384_handle = vault
                .wrap_scalar::<P384_FIELD_LEN, WRAPPED_ES384_HANDLE_LEN>(
                    KeyAlgTag::EcdsaP384,
                    &p384_x,
                )
                .unwrap();
            let ref_p384 = p384::ecdsa::SigningKey::from_bytes((&p384_x).into()).unwrap();

            for msg in [&b""[..], b"sample", b"test", &long_msg[..]] {
                let before = CUSTOM_SHA384_FINALIZES.load(Ordering::Relaxed);
                let vault_der = vault.sign_ecdsa384(&p384_handle, msg).unwrap();
                let after = CUSTOM_SHA384_FINALIZES.load(Ordering::Relaxed);
                assert!(
                    after - before >= 4,
                    "expected custom SHA-384 hasher to drive message hash + RFC 6979, got {} calls",
                    after - before
                );

                let ref_sig: p384::ecdsa::Signature = ref_p384.sign(msg);
                assert_eq!(
                    vault_der,
                    ref_sig.to_der().to_vec(),
                    "ES384 DER mismatch vs reference p384::ecdsa::SigningKey"
                );
            }

            // Exact RFC 6979 Appendix A.2.6 raw (r || s) check on b"sample"
            let sample_sig384 = p384::ecdsa::Signature::from_der(
                &vault.sign_ecdsa384(&p384_handle, b"sample").unwrap(),
            )
            .unwrap();
            assert_eq!(
                sample_sig384.to_bytes().as_slice(),
                &[
                    0x94, 0xed, 0xbb, 0x92, 0xa5, 0xec, 0xb8, 0xaa, 0xd4, 0x73, 0x6e, 0x56, 0xc6,
                    0x91, 0x91, 0x6b, 0x3f, 0x88, 0x14, 0x06, 0x66, 0xce, 0x9f, 0xa7, 0x3d, 0x64,
                    0xc4, 0xea, 0x95, 0xad, 0x13, 0x3c, 0x81, 0xa6, 0x48, 0x15, 0x2e, 0x44, 0xac,
                    0xf9, 0x6e, 0x36, 0xdd, 0x1e, 0x80, 0xfa, 0xbe, 0x46, 0x99, 0xef, 0x4a, 0xeb,
                    0x15, 0xf1, 0x78, 0xce, 0xa1, 0xfe, 0x40, 0xdb, 0x26, 0x03, 0x13, 0x8f, 0x13,
                    0x0e, 0x74, 0x0a, 0x19, 0x62, 0x45, 0x26, 0x20, 0x3b, 0x63, 0x51, 0xd0, 0xa3,
                    0xa9, 0x4f, 0xa3, 0x29, 0xc1, 0x45, 0x78, 0x6e, 0x67, 0x9e, 0x7b, 0x82, 0xc7,
                    0x1a, 0x38, 0x62, 0x8a, 0xc8,
                ]
            );
        }
    }

    #[cfg(feature = "ml-dsa")]
    #[test]
    fn ml_dsa44_and_ml_dsa65_seed_handles_roundtrip_and_aad_isolation() {
        use crate::pqc::{verify_ml_dsa44, verify_ml_dsa65};

        let mut vault = make_vault(0x4D, 0x2040_0044);
        let other_vault = make_vault(0x9E, 0x2040_0099);

        // --- ML-DSA-44 ---
        let (h44, pk44) = vault.generate_ml_dsa44().unwrap();
        assert_eq!(h44.len(), 60);
        assert_eq!(pk44.len(), ML_DSA_44.public_key_bytes);

        // Deterministic public-key re-derivation from 60 B seed handle matches verbatim.
        let pk44_rederived = vault.ml_dsa44_public_key(&h44).unwrap();
        assert_eq!(pk44_rederived, pk44);

        let msg = b"ctap2-ml-dsa-webauthn-authenticator-data||client-data-hash";
        let sig44_hedged = vault.sign_ml_dsa44(&h44, msg).unwrap();
        assert_eq!(sig44_hedged.len(), ML_DSA_44.signature_bytes);
        assert!(verify_ml_dsa44(&pk44, msg, &sig44_hedged));
        assert!(!verify_ml_dsa44(&pk44, b"tampered-message", &sig44_hedged));

        // Deterministic signing produces reproducible valid FIPS 204 signatures.
        let sig44_det_a = vault.sign_ml_dsa44_deterministic(&h44, msg).unwrap();
        let sig44_det_b = vault.sign_ml_dsa44_deterministic(&h44, msg).unwrap();
        assert_eq!(sig44_det_a, sig44_det_b);
        assert!(verify_ml_dsa44(&pk44, msg, &sig44_det_a));

        // Flipping a bit in the signature must fail verification.
        let mut bad_sig44 = sig44_hedged.clone();
        bad_sig44[0] ^= 0x01;
        assert!(!verify_ml_dsa44(&pk44, msg, &bad_sig44));

        // --- ML-DSA-65 ---
        let (h65, pk65) = vault.generate_ml_dsa65().unwrap();
        assert_eq!(h65.len(), 60);
        assert_eq!(pk65.len(), ML_DSA_65.public_key_bytes);

        let pk65_rederived = vault.ml_dsa65_public_key(&h65).unwrap();
        assert_eq!(pk65_rederived, pk65);

        let sig65_hedged = vault.sign_ml_dsa65(&h65, msg).unwrap();
        assert_eq!(sig65_hedged.len(), ML_DSA_65.signature_bytes);
        assert!(verify_ml_dsa65(&pk65, msg, &sig65_hedged));
        assert!(!verify_ml_dsa65(&pk65, b"tampered-message", &sig65_hedged));

        let sig65_det = vault.sign_ml_dsa65_deterministic(&h65, msg).unwrap();
        assert!(verify_ml_dsa65(&pk65, msg, &sig65_det));

        let mut bad_sig65 = sig65_hedged.clone();
        bad_sig65[sig65_hedged.len() - 1] ^= 0x80;
        assert!(!verify_ml_dsa65(&pk65, msg, &bad_sig65));

        // --- AEAD tamper & cross-algorithm domain isolation ---
        // 1. Swapping ML-DSA-44 <-> ML-DSA-65 fails Poly1305 AAD check.
        assert_eq!(
            vault.ml_dsa65_public_key(&h44),
            Err(CryptoError::AuthFailed)
        );
        assert_eq!(
            vault.sign_ml_dsa65(&h44, msg),
            Err(CryptoError::AuthFailed)
        );
        assert_eq!(
            vault.ml_dsa44_public_key(&h65),
            Err(CryptoError::AuthFailed)
        );
        assert_eq!(
            vault.sign_ml_dsa44(&h65, msg),
            Err(CryptoError::AuthFailed)
        );

        // 2. Swapping a 60 B ES256 handle into ML-DSA (and vice versa) fails AAD check.
        let (h_es256, _, _) = vault.generate_ecdsa256().unwrap();
        assert_eq!(
            vault.ml_dsa44_public_key(&h_es256),
            Err(CryptoError::AuthFailed)
        );
        assert_eq!(
            vault.ml_dsa65_public_key(&h_es256),
            Err(CryptoError::AuthFailed)
        );
        assert_eq!(
            vault.ecdsa256_public_key(&h44),
            Err(CryptoError::AuthFailed)
        );
        assert_eq!(
            vault.ecdsa256_public_key(&h65),
            Err(CryptoError::AuthFailed)
        );

        // 3. Bit-flipped handle fails AEAD tag check.
        let mut tampered_h44 = h44;
        tampered_h44[15] ^= 0x04;
        assert_eq!(
            vault.ml_dsa44_public_key(&tampered_h44),
            Err(CryptoError::AuthFailed)
        );
        assert_eq!(
            vault.sign_ml_dsa44(&tampered_h44, msg),
            Err(CryptoError::AuthFailed)
        );

        // 4. Different chip wrapping key fails AEAD tag check.
        assert_eq!(
            other_vault.ml_dsa44_public_key(&h44),
            Err(CryptoError::AuthFailed)
        );
        assert_eq!(
            other_vault.ml_dsa65_public_key(&h65),
            Err(CryptoError::AuthFailed)
        );
    }

    #[cfg(feature = "ml-dsa")]
    #[test]
    fn ml_dsa_single_page_wire_dispatch_e2e() {
        use crate::pqc::{verify_ml_dsa44, verify_ml_dsa65};

        let mut vault = make_vault(0x61, 0x2040_BEEF);
        let mut page = [0u8; 4096];
        let msg = b"xous-single-page-ipc-ml-dsa-roundtrip";

        // ML-DSA-44 keygen -> public-key lookup -> sign over 1x 4 KiB page
        MlDsaKeyGenWire::encode_generate_request(&mut page).unwrap();
        vault.dispatch_wire(CryptoOpcode::GenerateMlDsa44, &mut page);
        let (h44, pk44_slice) =
            MlDsaKeyGenWire::decode_reply(&page, ML_DSA_44.public_key_bytes).unwrap();
        let pk44: [u8; ML_DSA_44.public_key_bytes] = pk44_slice.try_into().unwrap();

        MlDsaKeyGenWire::encode_public_key_request(&h44, &mut page).unwrap();
        vault.dispatch_wire(CryptoOpcode::MlDsa44PublicKey, &mut page);
        let (h44_reply, pk44_lookup) =
            MlDsaKeyGenWire::decode_reply(&page, ML_DSA_44.public_key_bytes).unwrap();
        assert_eq!(h44_reply, h44);
        assert_eq!(pk44_lookup, &pk44);

        MlDsaSignWire::encode_request(&h44, msg, &mut page).unwrap();
        vault.dispatch_wire(CryptoOpcode::SignMlDsa44, &mut page);
        let sig44_slice = MlDsaSignWire::decode_reply(&page, ML_DSA_44.signature_bytes).unwrap();
        let sig44: [u8; ML_DSA_44.signature_bytes] = sig44_slice.try_into().unwrap();
        assert!(verify_ml_dsa44(&pk44, msg, &sig44));

        // ML-DSA-65 keygen -> public-key lookup -> sign over 1x 4 KiB page
        MlDsaKeyGenWire::encode_generate_request(&mut page).unwrap();
        vault.dispatch_wire(CryptoOpcode::GenerateMlDsa65, &mut page);
        let (h65, pk65_slice) =
            MlDsaKeyGenWire::decode_reply(&page, ML_DSA_65.public_key_bytes).unwrap();
        let pk65: [u8; ML_DSA_65.public_key_bytes] = pk65_slice.try_into().unwrap();

        MlDsaKeyGenWire::encode_public_key_request(&h65, &mut page).unwrap();
        vault.dispatch_wire(CryptoOpcode::MlDsa65PublicKey, &mut page);
        let (h65_reply, pk65_lookup) =
            MlDsaKeyGenWire::decode_reply(&page, ML_DSA_65.public_key_bytes).unwrap();
        assert_eq!(h65_reply, h65);
        assert_eq!(pk65_lookup, &pk65);

        MlDsaSignWire::encode_request(&h65, msg, &mut page).unwrap();
        vault.dispatch_wire(CryptoOpcode::SignMlDsa65, &mut page);
        let sig65_slice = MlDsaSignWire::decode_reply(&page, ML_DSA_65.signature_bytes).unwrap();
        let sig65: [u8; ML_DSA_65.signature_bytes] = sig65_slice.try_into().unwrap();
        assert!(verify_ml_dsa65(&pk65, msg, &sig65));

        // Cross-algorithm opcode rejection over wire IPC
        MlDsaSignWire::encode_request(&h44, msg, &mut page).unwrap();
        vault.dispatch_wire(CryptoOpcode::SignMlDsa65, &mut page);
        assert_eq!(
            MlDsaSignWire::decode_reply(&page, ML_DSA_65.signature_bytes),
            Err(CryptoError::AuthFailed)
        );
    }

    #[cfg(feature = "ed25519")]
    #[test]
    fn ed25519_generate_pubkey_sign_verify_tamper_and_cross_alg_isolation() {
        let mut vault = make_vault(0x88, 0xED25_5190);
        let (handle, pk) = vault.generate_ed25519().unwrap();
        assert_eq!(handle.len(), WRAPPED_ED25519_HANDLE_LEN);
        assert_eq!(pk.len(), ED25519_PUBLIC_KEY_LEN);
        assert_eq!(vault.ed25519_public_key(&handle).unwrap(), pk);

        let msg = b"openssh-ed25519-sk-assertion-payload";
        let sig1 = vault.sign_ed25519(&handle, msg).unwrap();
        let sig2 = vault.sign_ed25519(&handle, msg).unwrap();
        assert_eq!(sig1, sig2, "RFC 8032 Ed25519 signing must be deterministic");

        // Independent verification via ed25519-compact PublicKey
        let ed_pk = ed25519_compact::PublicKey::from_slice(&pk).unwrap();
        let ed_sig = ed25519_compact::Signature::from_slice(&sig1).unwrap();
        ed_pk.verify(msg, &ed_sig).unwrap();
        assert!(ed_pk.verify(b"tampered-message", &ed_sig).is_err());

        // 1-bit tamper in handle fails Poly1305 authentication
        let mut tampered = handle;
        tampered[25] ^= 0x01;
        assert_eq!(vault.sign_ed25519(&tampered, msg), Err(CryptoError::AuthFailed));
        assert_eq!(
            vault.ed25519_public_key(&tampered),
            Err(CryptoError::AuthFailed)
        );

        // Wrong vault wrapping key fails authentication
        let other_vault = make_vault(0x89, 0xED25_5191);
        assert_eq!(
            other_vault.sign_ed25519(&handle, msg),
            Err(CryptoError::AuthFailed)
        );
        assert_eq!(
            other_vault.ed25519_public_key(&handle),
            Err(CryptoError::AuthFailed)
        );

        // Cross-algorithm handle confusion MUST fail AEAD AAD authentication
        // even though ES256, ECDH, and Ed25519 all use 60-byte handles!
        let (es256_h, _, _) = vault.generate_ecdsa256().unwrap();
        let (ecdh_h, ecdh_x, ecdh_y) = vault.ecdh_generate().unwrap();
        assert_eq!(
            vault.sign_ecdsa256(&handle, msg),
            Err(CryptoError::AuthFailed),
            "Ed25519 handle must not be usable as ES256"
        );
        assert_eq!(
            vault.ecdsa256_public_key(&handle),
            Err(CryptoError::AuthFailed),
            "Ed25519 handle must not derive ES256 pubkey"
        );
        assert_eq!(
            vault.ecdh_agree(&handle, &ecdh_x, &ecdh_y),
            Err(CryptoError::AuthFailed),
            "Ed25519 handle must not be usable as ECDH"
        );
        assert_eq!(
            vault.sign_ed25519(&es256_h, msg),
            Err(CryptoError::AuthFailed),
            "ES256 handle must not be usable as Ed25519"
        );
        assert_eq!(
            vault.ed25519_public_key(&es256_h),
            Err(CryptoError::AuthFailed),
            "ES256 handle must not derive Ed25519 pubkey"
        );
        assert_eq!(
            vault.sign_ed25519(&ecdh_h, msg),
            Err(CryptoError::AuthFailed),
            "ECDH handle must not be usable as Ed25519"
        );

        // Wire dispatch roundtrip for GenerateEd25519, Ed25519PublicKey, SignEd25519
        let mut page = [0u8; 4096];
        Ed25519KeyGenWire::new_generate().encode(&mut page).unwrap();
        vault.dispatch_wire(CryptoOpcode::GenerateEd25519, &mut page);
        let kg = Ed25519KeyGenWire::decode(&page).unwrap();
        assert_eq!(kg.status, CryptoStatus::Ok);

        Ed25519KeyGenWire::new_public_key_request(kg.handle)
            .encode(&mut page)
            .unwrap();
        vault.dispatch_wire(CryptoOpcode::Ed25519PublicKey, &mut page);
        let pk_reply = Ed25519KeyGenWire::decode(&page).unwrap();
        assert_eq!(pk_reply.status, CryptoStatus::Ok);
        assert_eq!(pk_reply.public_key, kg.public_key);

        SignWire::encode_request(&kg.handle, b"wire-ed25519", &mut page).unwrap();
        vault.dispatch_wire(CryptoOpcode::SignEd25519, &mut page);
        let wire_sig = SignWire::decode_reply(&page).unwrap();
        assert_eq!(wire_sig.len(), ED25519_SIG_LEN);
        let w_pk = ed25519_compact::PublicKey::from_slice(&kg.public_key).unwrap();
        let w_sig = ed25519_compact::Signature::from_slice(wire_sig).unwrap();
        w_pk.verify(b"wire-ed25519", &w_sig).unwrap();

        // Cross-alg wire rejection (ES256 handle sent to SignEd25519)
        SignWire::encode_request(&es256_h, b"forged", &mut page).unwrap();
        vault.dispatch_wire(CryptoOpcode::SignEd25519, &mut page);
        assert_eq!(SignWire::decode_reply(&page), Err(CryptoError::AuthFailed));
    }
}
