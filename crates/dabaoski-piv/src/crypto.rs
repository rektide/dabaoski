//! Hardware-agnostic PIV cryptographic provider trait ([`PivCrypto`]) and
//! `#![no_std]` software ECC/AEAD reference implementation ([`SoftwarePivCrypto`]).

use alloc::vec::Vec;
use core::fmt;

#[cfg(feature = "sw-crypto")]
use dabaoski_crypto::EntropySource;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::slots::PivAlgorithm;

/// Length in bytes of a ChaCha20-Poly1305 PIV key-wrapping key (256 bits).
pub const PIV_WRAPPING_KEY_LEN: usize = 32;

/// Wrapped P-256 opaque handle length (`12 B nonce + 32 B scalar + 16 B Poly1305 tag`).
pub const WRAPPED_P256_HANDLE_LEN: usize = 60;

/// Wrapped P-384 opaque handle length (`12 B nonce + 48 B scalar + 16 B Poly1305 tag`).
pub const WRAPPED_P384_HANDLE_LEN: usize = 76;

/// Errors returned by [`PivCrypto`] operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PivCryptoError {
    UnsupportedAlgorithm,
    InvalidHandle,
    InvalidDigest,
    InvalidPeerPoint,
    AuthFailed,
    InternalError,
}

/// 32-byte chip-bound wrapping key for opaque PIV private-key handles,
/// automatically zeroized on drop and redacted in [`fmt::Debug`].
#[derive(Clone, PartialEq, Eq)]
pub struct PivWrappingKey {
    bytes: [u8; PIV_WRAPPING_KEY_LEN],
}

impl PivWrappingKey {
    pub const fn new(bytes: [u8; PIV_WRAPPING_KEY_LEN]) -> Self {
        Self { bytes }
    }

    pub const fn as_bytes(&self) -> &[u8; PIV_WRAPPING_KEY_LEN] {
        &self.bytes
    }
}

impl Zeroize for PivWrappingKey {
    fn zeroize(&mut self) {
        self.bytes.zeroize();
    }
}

impl Drop for PivWrappingKey {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl ZeroizeOnDrop for PivWrappingKey {}

impl fmt::Debug for PivWrappingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PivWrappingKey([REDACTED])")
    }
}

/// Hardware-agnostic cryptographic operations required by [`crate::PivApplet`].
pub trait PivCrypto {
    /// Fill `dest` with cryptographically secure random bytes.
    fn random_bytes(&mut self, dest: &mut [u8]);

    /// Compute SHA-256 over `data` (used for salted PIN/PUK verification hashes).
    fn sha256(&self, data: &[u8]) -> [u8; 32];

    /// Generate an ECC keypair (`EccP256` or `EccP384`) and return
    /// `(opaque_wrapped_handle, sec1_uncompressed_pubkey)`.
    fn generate_key(&mut self, alg: PivAlgorithm) -> Result<(Vec<u8>, Vec<u8>), PivCryptoError>;

    /// Sign a prehashed `digest` with the wrapped key `handle` and return an ASN.1 DER signature.
    fn ecdsa_sign_prehash(
        &mut self,
        alg: PivAlgorithm,
        handle: &[u8],
        digest: &[u8],
    ) -> Result<Vec<u8>, PivCryptoError>;

    /// Compute raw ECDH shared secret x-coordinate against uncompressed SEC1 `peer_sec1`.
    fn ecdh(
        &mut self,
        alg: PivAlgorithm,
        handle: &[u8],
        peer_sec1: &[u8],
    ) -> Result<Vec<u8>, PivCryptoError>;

    /// Encrypt one 16-byte AES-256 block in place (for `9B` management key auth).
    fn aes256_encrypt_block(&self, key: &[u8; 32], block: &mut [u8; 16]);

    /// Decrypt one 16-byte AES-256 block in place (for `9B` management key auth).
    fn aes256_decrypt_block(&self, key: &[u8; 32], block: &mut [u8; 16]);
}

/// Pluggable AES-256 single-block cipher for [`SoftwarePivCrypto`].
///
/// - On host builds (`feature = "soft-aes"`), [`SoftAes256`] uses RustCrypto `aes 0.9`.
/// - On Baochip Dabao (`dabaoski-piv-svc`), plug in hardware RISC-V `Zkn` AES-256 (`aes` from `xous-core`).
pub trait PivAes256Block {
    fn encrypt_block(key: &[u8; 32], block: &mut [u8; 16]);
    fn decrypt_block(key: &[u8; 32], block: &mut [u8; 16]);
}

/// Software AES-256 single-block cipher backed by RustCrypto `aes 0.9`.
#[cfg(feature = "soft-aes")]
#[derive(Clone, Copy, Debug, Default)]
pub struct SoftAes256;

#[cfg(feature = "soft-aes")]
impl PivAes256Block for SoftAes256 {
    fn encrypt_block(key: &[u8; 32], block: &mut [u8; 16]) {
        use aes::cipher::{BlockCipherEncrypt as _, KeyInit as _};
        let cipher = aes::Aes256::new(key.into());
        cipher.encrypt_block(block.into());
    }

    fn decrypt_block(key: &[u8; 32], block: &mut [u8; 16]) {
        use aes::cipher::{BlockCipherDecrypt as _, KeyInit as _};
        let cipher = aes::Aes256::new(key.into());
        cipher.decrypt_block(block.into());
    }
}

/// Pluggable SHA-256 / SHA-384 digest pair for RFC 6979 ECDSA signing and PIN/PUK hashing.
#[cfg(feature = "sw-crypto")]
pub trait PivHashers {
    type Sha256: digest::Digest<OutputSize = digest::consts::U32> + digest::block_api::BlockSizeUser;
    type Sha384: digest::Digest<OutputSize = digest::consts::U48> + digest::block_api::BlockSizeUser;
}

/// Software SHA-256 / SHA-384 backed by RustCrypto `sha2 0.11`.
#[cfg(all(feature = "sw-crypto", feature = "soft-sha2"))]
#[derive(Clone, Copy, Debug, Default)]
pub struct SoftPivHashers;

#[cfg(all(feature = "sw-crypto", feature = "soft-sha2"))]
impl PivHashers for SoftPivHashers {
    type Sha256 = sha2::Sha256;
    type Sha384 = sha2::Sha384;
}

#[cfg(feature = "sw-crypto")]
mod sw_impl {
    use super::*;
    use core::marker::PhantomData;

    use chacha20poly1305::aead::inout::InOutBuf;
    use chacha20poly1305::{AeadInOut, ChaCha20Poly1305, Key, KeyInit, Nonce, Tag};
    use digest::Digest;
    use ecdsa::signature::SignatureEncoding as _;
    use p256::elliptic_curve::Generate as _;
    use p256::elliptic_curve::sec1::ToSec1Point as _;
    use rand_core::{Infallible, TryCryptoRng, TryRng};
    use zeroize::Zeroizing;

    const NONCE_LEN: usize = 12;
    const TAG_LEN: usize = 16;
    const HANDLE_AAD_PREFIX: &[u8; 19] = b"baosk-piv-key-v1\0\0\0";

    fn build_handle_aad(alg: PivAlgorithm) -> [u8; 20] {
        let mut aad = [0u8; 20];
        aad[..19].copy_from_slice(HANDLE_AAD_PREFIX);
        aad[19] = alg as u8;
        aad
    }

    struct EntropyRngAdapter<'a, R>(&'a mut R);

    impl<R: EntropySource> TryRng for EntropyRngAdapter<'_, R> {
        type Error = Infallible;

        fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
            let mut b = [0u8; 4];
            self.0.fill_random(&mut b);
            Ok(u32::from_le_bytes(b))
        }

        fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
            let mut b = [0u8; 8];
            self.0.fill_random(&mut b);
            Ok(u64::from_le_bytes(b))
        }

        fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
            self.0.fill_random(dst);
            Ok(())
        }
    }

    impl<R: EntropySource> TryCryptoRng for EntropyRngAdapter<'_, R> {}

    /// Left-pad (right-align) a prehashed ECDSA digest into a curve-field-sized buffer
    /// per FIPS 186-4 / NIST SP 800-73-4 (rejecting empty or oversized digests).
    fn align_digest<const N: usize>(digest: &[u8]) -> Result<[u8; N], PivCryptoError> {
        if digest.is_empty() || digest.len() > N {
            return Err(PivCryptoError::InvalidDigest);
        }
        let mut out = [0u8; N];
        out[N - digest.len()..].copy_from_slice(digest);
        Ok(out)
    }

    /// Pure-Rust `#![no_std]` ECC PIV cryptographic engine with ChaCha20-Poly1305
    /// opaque key-handle wrapping, pluggable AES-256 block cipher `A`, entropy `R`,
    /// and SHA-2 hashers `H`.
    pub struct SoftwarePivCrypto<A, R, H> {
        cipher: ChaCha20Poly1305,
        rng: R,
        _aes: PhantomData<A>,
        _hashers: PhantomData<H>,
    }

    impl<A, R, H> fmt::Debug for SoftwarePivCrypto<A, R, H> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("SoftwarePivCrypto").finish_non_exhaustive()
        }
    }

    impl<A: PivAes256Block, R: EntropySource, H: PivHashers> SoftwarePivCrypto<A, R, H> {
        /// Create a new engine using chip-bound `wrapping_key` and entropy `rng`.
        pub fn new(wrapping_key: &PivWrappingKey, rng: R) -> Self {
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

        fn wrap_scalar<const N: usize>(
            &mut self,
            alg: PivAlgorithm,
            scalar: &[u8; N],
        ) -> Result<Vec<u8>, PivCryptoError> {
            let aad = build_handle_aad(alg);
            let mut nonce_bytes = Zeroizing::new([0u8; NONCE_LEN]);
            self.rng.fill_random(&mut *nonce_bytes);
            let nonce = Nonce::from(*nonce_bytes);

            let mut handle = alloc::vec![0u8; NONCE_LEN + N + TAG_LEN];
            handle[..NONCE_LEN].copy_from_slice(&*nonce_bytes);
            handle[NONCE_LEN..NONCE_LEN + N].copy_from_slice(scalar);

            let tag = self
                .cipher
                .encrypt_inout_detached(
                    &nonce,
                    &aad,
                    InOutBuf::from(&mut handle[NONCE_LEN..NONCE_LEN + N]),
                )
                .map_err(|_| PivCryptoError::InternalError)?;
            handle[NONCE_LEN + N..].copy_from_slice(tag.as_slice());
            Ok(handle)
        }

        fn unwrap_scalar<const N: usize>(
            &self,
            alg: PivAlgorithm,
            handle: &[u8],
        ) -> Result<Zeroizing<[u8; N]>, PivCryptoError> {
            if handle.len() != NONCE_LEN + N + TAG_LEN {
                return Err(PivCryptoError::InvalidHandle);
            }
            let aad = build_handle_aad(alg);
            let mut nonce_bytes = [0u8; NONCE_LEN];
            nonce_bytes.copy_from_slice(&handle[..NONCE_LEN]);
            let nonce = Nonce::from(nonce_bytes);

            let mut tag_bytes = [0u8; TAG_LEN];
            tag_bytes.copy_from_slice(&handle[NONCE_LEN + N..]);
            let tag = Tag::from(tag_bytes);

            let mut scalar = Zeroizing::new([0u8; N]);
            scalar.copy_from_slice(&handle[NONCE_LEN..NONCE_LEN + N]);

            self.cipher
                .decrypt_inout_detached(
                    &nonce,
                    &aad,
                    InOutBuf::from(scalar.as_mut_slice()),
                    &tag,
                )
                .map_err(|_| PivCryptoError::AuthFailed)?;
            Ok(scalar)
        }
    }

    impl<A: PivAes256Block, R: EntropySource, H: PivHashers> PivCrypto
        for SoftwarePivCrypto<A, R, H>
    {
        fn random_bytes(&mut self, dest: &mut [u8]) {
            self.rng.fill_random(dest);
        }

        fn sha256(&self, data: &[u8]) -> [u8; 32] {
            let digest = <H::Sha256 as Digest>::digest(data);
            let mut out = [0u8; 32];
            out.copy_from_slice(digest.as_slice());
            out
        }

        fn generate_key(
            &mut self,
            alg: PivAlgorithm,
        ) -> Result<(Vec<u8>, Vec<u8>), PivCryptoError> {
            match alg {
                PivAlgorithm::EccP256 => {
                    let sk = {
                        let mut rng = EntropyRngAdapter(&mut self.rng);
                        p256::SecretKey::generate_from_rng(&mut rng)
                    };
                    let pub_sec1 = sk.public_key().to_sec1_point(false).as_bytes().to_vec();
                    let mut raw = Zeroizing::new([0u8; 32]);
                    raw.copy_from_slice(sk.to_bytes().as_slice());
                    drop(sk);
                    let handle = self.wrap_scalar::<32>(alg, &raw)?;
                    Ok((handle, pub_sec1))
                }
                PivAlgorithm::EccP384 => {
                    let sk = {
                        let mut rng = EntropyRngAdapter(&mut self.rng);
                        p384::SecretKey::generate_from_rng(&mut rng)
                    };
                    let pub_sec1 = sk.public_key().to_sec1_point(false).as_bytes().to_vec();
                    let mut raw = Zeroizing::new([0u8; 48]);
                    raw.copy_from_slice(sk.to_bytes().as_slice());
                    drop(sk);
                    let handle = self.wrap_scalar::<48>(alg, &raw)?;
                    Ok((handle, pub_sec1))
                }
                PivAlgorithm::Aes256 => Err(PivCryptoError::UnsupportedAlgorithm),
            }
        }

        fn ecdsa_sign_prehash(
            &mut self,
            alg: PivAlgorithm,
            handle: &[u8],
            digest: &[u8],
        ) -> Result<Vec<u8>, PivCryptoError> {
            match alg {
                PivAlgorithm::EccP256 => {
                    let aligned = align_digest::<32>(digest)?;
                    let scalar = self.unwrap_scalar::<32>(alg, handle)?;
                    let sk = p256::SecretKey::from_bytes((&*scalar).into())
                        .map_err(|_| PivCryptoError::InvalidHandle)?;
                    let nonzero = Zeroizing::new(sk.to_nonzero_scalar());
                    drop(sk);
                    let (sig, _recid) =
                        ecdsa::hazmat::sign_prehashed_rfc6979::<p256::NistP256, H::Sha256>(
                            &nonzero,
                            &aligned,
                            &[],
                        );
                    Ok(sig.to_der().to_vec())
                }
                PivAlgorithm::EccP384 => {
                    let aligned = align_digest::<48>(digest)?;
                    let scalar = self.unwrap_scalar::<48>(alg, handle)?;
                    let sk = p384::SecretKey::from_bytes((&*scalar).into())
                        .map_err(|_| PivCryptoError::InvalidHandle)?;
                    let nonzero = Zeroizing::new(sk.to_nonzero_scalar());
                    drop(sk);
                    let (sig, _recid) =
                        ecdsa::hazmat::sign_prehashed_rfc6979::<p384::NistP384, H::Sha384>(
                            &nonzero,
                            &aligned,
                            &[],
                        );
                    Ok(sig.to_der().to_vec())
                }
                PivAlgorithm::Aes256 => Err(PivCryptoError::UnsupportedAlgorithm),
            }
        }

        fn ecdh(
            &mut self,
            alg: PivAlgorithm,
            handle: &[u8],
            peer_sec1: &[u8],
        ) -> Result<Vec<u8>, PivCryptoError> {
            match alg {
                PivAlgorithm::EccP256 => {
                    if peer_sec1.len() != 65 || peer_sec1[0] != 0x04 {
                        return Err(PivCryptoError::InvalidPeerPoint);
                    }
                    let scalar = self.unwrap_scalar::<32>(alg, handle)?;
                    let sk = p256::SecretKey::from_bytes((&*scalar).into())
                        .map_err(|_| PivCryptoError::InvalidHandle)?;
                    let peer = p256::PublicKey::from_sec1_bytes(peer_sec1)
                        .map_err(|_| PivCryptoError::InvalidPeerPoint)?;
                    let shared =
                        p256::ecdh::diffie_hellman(sk.to_nonzero_scalar(), peer.as_affine());
                    Ok(shared.raw_secret_bytes().as_slice().to_vec())
                }
                PivAlgorithm::EccP384 => {
                    if peer_sec1.len() != 97 || peer_sec1[0] != 0x04 {
                        return Err(PivCryptoError::InvalidPeerPoint);
                    }
                    let scalar = self.unwrap_scalar::<48>(alg, handle)?;
                    let sk = p384::SecretKey::from_bytes((&*scalar).into())
                        .map_err(|_| PivCryptoError::InvalidHandle)?;
                    let peer = p384::PublicKey::from_sec1_bytes(peer_sec1)
                        .map_err(|_| PivCryptoError::InvalidPeerPoint)?;
                    let shared =
                        p384::ecdh::diffie_hellman(sk.to_nonzero_scalar(), peer.as_affine());
                    Ok(shared.raw_secret_bytes().as_slice().to_vec())
                }
                PivAlgorithm::Aes256 => Err(PivCryptoError::UnsupportedAlgorithm),
            }
        }

        fn aes256_encrypt_block(&self, key: &[u8; 32], block: &mut [u8; 16]) {
            A::encrypt_block(key, block);
        }

        fn aes256_decrypt_block(&self, key: &[u8; 32], block: &mut [u8; 16]) {
            A::decrypt_block(key, block);
        }
    }
}

#[cfg(feature = "sw-crypto")]
pub use sw_impl::SoftwarePivCrypto;

/// Ergonomic host-side software crypto provider using `aes 0.9` + `sha2 0.11`.
#[cfg(all(feature = "sw-crypto", feature = "soft-aes", feature = "soft-sha2"))]
pub type HostPivCrypto<R> = SoftwarePivCrypto<SoftAes256, R, SoftPivHashers>;
