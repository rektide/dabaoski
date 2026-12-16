//! OpenSK [`opensk::api::crypto::Crypto`] implementation delegating all
//! asymmetric signing/ECDH and AES-256-CBC operations to an isolated crypto
//! backend ([`CryptoTransport`]), plus local SHA-256 / HMAC-256 / HKDF-256.
//!
//! Because [`DelegatedCrypto`] only ever holds opaque AEAD-wrapped key handles
//! (`60 B` for ES256/ECDH, `76 B` for ES384) and never touches raw private
//! scalars, `dabaoski-ctap-svc` can run full OpenSK CTAP2.1 + ES384 without
//! linking `p256`, `p384`, `aes`, `cbc`, or `opensk/software_crypto`.

use alloc::vec::Vec;
use core::marker::PhantomData;

use opensk::api::crypto::aes256::Aes256;
use opensk::api::crypto::ec_signing::{self, EcPublicKey, EcSecretKey, EcSignature, Ecdsa};
#[cfg(feature = "ed25519")]
use opensk::api::crypto::ec_signing::{Ed25519, EdPublicKey, EdSecretKey, EdSignature};
use opensk::api::crypto::ecdh::{self, Ecdh};
use opensk::api::crypto::hkdf256::Hkdf256;
use opensk::api::crypto::hmac256::Hmac256;
use opensk::api::crypto::sha256::Sha256;
use opensk::api::crypto::{
    AES_BLOCK_SIZE, AES_KEY_SIZE, Crypto, EC_FIELD_SIZE, HASH_SIZE, HMAC_KEY_SIZE,
    TRUNCATED_HMAC_SIZE,
};
#[cfg(feature = "es384")]
use opensk::api::crypto::EC_P384_FIELD_SIZE;
use opensk::api::rng::Rng;
use sha2::Digest as _;
use subtle::ConstantTimeEq as _;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::api::{
    CryptoError, GeneratedKey256, MAX_AES_DATA_LEN, P256_FIELD_LEN, WRAPPED_ECDH_HANDLE_LEN,
    WRAPPED_ES256_HANDLE_LEN,
};
#[cfg(feature = "es384")]
use crate::api::{GeneratedKey384, P384_FIELD_LEN, WRAPPED_ES384_HANDLE_LEN};
#[cfg(feature = "ed25519")]
use crate::api::{
    ED25519_PUBLIC_KEY_LEN, ED25519_SIG_LEN, GeneratedEd25519, WRAPPED_ED25519_HANDLE_LEN,
};

/// SHA-256 block size in bytes (512 bits).
const SHA256_BLOCK_LEN: usize = 64;

/// Local software SHA-256 implementation over `sha2::Sha256` (respects
/// `--cfg sha2_backend_soft="compact"` for compact RV32IMAC builds).
pub struct LocalSha256 {
    hasher: sha2::Sha256,
}

impl Sha256 for LocalSha256 {
    fn digest(data: &[u8]) -> [u8; HASH_SIZE] {
        sha2::Sha256::digest(data).into()
    }

    fn new() -> Self {
        Self {
            hasher: sha2::Sha256::new(),
        }
    }

    fn update(&mut self, data: &[u8]) {
        self.hasher.update(data);
    }

    fn finalize(self, output: &mut [u8; HASH_SIZE]) {
        let digest: [u8; HASH_SIZE] = self.hasher.finalize().into();
        output.copy_from_slice(&digest);
    }
}

/// RFC 2104 HMAC-SHA256 parameterized over any [`Sha256`] backend `H`
/// (supports both [`LocalSha256`] and future hardware SHA-256 adapters).
pub struct GenericHmac256<H = LocalSha256>(PhantomData<H>);

impl<H: Sha256> GenericHmac256<H> {
    /// Compute HMAC-SHA256 over a two-part message `(part1 || part2)`.
    fn mac_parts(
        key: &[u8; HMAC_KEY_SIZE],
        part1: &[u8],
        part2: &[u8],
        output: &mut [u8; HASH_SIZE],
    ) {
        let mut ipad = [0x36u8; SHA256_BLOCK_LEN];
        let mut opad = [0x5Cu8; SHA256_BLOCK_LEN];
        for i in 0..HMAC_KEY_SIZE {
            ipad[i] ^= key[i];
            opad[i] ^= key[i];
        }

        let mut inner = H::new();
        inner.update(&ipad);
        inner.update(part1);
        inner.update(part2);
        let mut inner_hash = [0u8; HASH_SIZE];
        inner.finalize(&mut inner_hash);

        let mut outer = H::new();
        outer.update(&opad);
        outer.update(&inner_hash);
        outer.finalize(output);

        ipad.zeroize();
        opad.zeroize();
        inner_hash.zeroize();
    }
}

impl<H: Sha256> Hmac256 for GenericHmac256<H> {
    fn mac(key: &[u8; HMAC_KEY_SIZE], data: &[u8], output: &mut [u8; HASH_SIZE]) {
        Self::mac_parts(key, data, &[], output);
    }

    fn verify(key: &[u8; HMAC_KEY_SIZE], data: &[u8], mac: &[u8; HASH_SIZE]) -> bool {
        let mut computed = [0u8; HASH_SIZE];
        Self::mac(key, data, &mut computed);
        let ok = bool::from(computed.ct_eq(mac));
        computed.zeroize();
        ok
    }

    fn verify_truncated_left(
        key: &[u8; HMAC_KEY_SIZE],
        data: &[u8],
        mac: &[u8; TRUNCATED_HMAC_SIZE],
    ) -> bool {
        let mut computed = [0u8; HASH_SIZE];
        Self::mac(key, data, &mut computed);
        let ok = bool::from(computed[..TRUNCATED_HMAC_SIZE].ct_eq(mac));
        computed.zeroize();
        ok
    }
}

/// RFC 5869 single-block (32-byte OKM) HKDF-SHA256 parameterized over any [`Sha256`] backend `H`.
pub struct GenericHkdf256<H = LocalSha256>(PhantomData<H>);

impl<H: Sha256> Hkdf256 for GenericHkdf256<H> {
    fn hkdf_256(ikm: &[u8], salt: &[u8; HASH_SIZE], info: &[u8], okm: &mut [u8; HASH_SIZE]) {
        // Extract: PRK = HMAC-SHA256(salt, IKM)
        let mut prk = [0u8; HASH_SIZE];
        GenericHmac256::<H>::mac(salt, ikm, &mut prk);
        // Expand (L = 32 = HashLen): OKM = T(1) = HMAC-SHA256(PRK, info || 0x01)
        GenericHmac256::<H>::mac_parts(&prk, info, &[0x01], okm);
        prk.zeroize();
    }
}

/// Transport backend connecting [`DelegatedCrypto`] to an isolated crypto vault.
///
/// - On Dabao (`services/dabaoski-crypto-svc`), implemented over Xous IPC (`OnceLock<CID>`).
/// - On host (`VaultCrypto`), implemented over a thread-local wire-loopback [`crate::vault::CryptoVault`].
pub trait CryptoTransport: 'static {
    fn generate_ecdsa256() -> Result<GeneratedKey256, CryptoError>;

    fn sign_ecdsa256(
        handle: &[u8; WRAPPED_ES256_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Vec<u8>, CryptoError>;

    fn ecdsa256_public_key(
        handle: &[u8; WRAPPED_ES256_HANDLE_LEN],
    ) -> Result<([u8; P256_FIELD_LEN], [u8; P256_FIELD_LEN]), CryptoError>;

    #[cfg(feature = "es384")]
    fn generate_ecdsa384() -> Result<GeneratedKey384, CryptoError>;

    #[cfg(feature = "es384")]
    fn sign_ecdsa384(
        handle: &[u8; WRAPPED_ES384_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<Vec<u8>, CryptoError>;

    #[cfg(feature = "es384")]
    fn ecdsa384_public_key(
        handle: &[u8; WRAPPED_ES384_HANDLE_LEN],
    ) -> Result<([u8; P384_FIELD_LEN], [u8; P384_FIELD_LEN]), CryptoError>;

    #[cfg(feature = "ed25519")]
    fn generate_ed25519() -> Result<GeneratedEd25519, CryptoError>;

    #[cfg(feature = "ed25519")]
    fn sign_ed25519(
        handle: &[u8; WRAPPED_ED25519_HANDLE_LEN],
        msg: &[u8],
    ) -> Result<[u8; ED25519_SIG_LEN], CryptoError>;

    #[cfg(feature = "ed25519")]
    fn ed25519_public_key(
        handle: &[u8; WRAPPED_ED25519_HANDLE_LEN],
    ) -> Result<[u8; ED25519_PUBLIC_KEY_LEN], CryptoError>;

    fn ecdh_generate() -> Result<GeneratedKey256, CryptoError>;

    fn ecdh_agree(
        handle: &[u8; WRAPPED_ECDH_HANDLE_LEN],
        peer_x: &[u8; P256_FIELD_LEN],
        peer_y: &[u8; P256_FIELD_LEN],
    ) -> Result<[u8; P256_FIELD_LEN], CryptoError>;

    fn aes256_cbc_encrypt(
        key: &[u8; AES_KEY_SIZE],
        iv: &[u8; AES_BLOCK_SIZE],
        data: &mut [u8],
    ) -> Result<(), CryptoError>;

    fn aes256_cbc_decrypt(
        key: &[u8; AES_KEY_SIZE],
        iv: &[u8; AES_BLOCK_SIZE],
        data: &mut [u8],
    ) -> Result<(), CryptoError>;
}

/// [`opensk::api::crypto::Crypto`] implementation delegating ECC + AES-256-CBC
/// to [`CryptoTransport`] `T` while running SHA-256 / HMAC-256 / HKDF-256 via `H`.
pub struct DelegatedCrypto<T: CryptoTransport, H: Sha256 = LocalSha256>(PhantomData<(T, H)>);

impl<T: CryptoTransport, H: Sha256> Crypto for DelegatedCrypto<T, H> {
    type Aes256 = DelegatedAes256<T>;
    type Ecdh = DelegatedEcdh<T>;
    type Ecdsa = DelegatedEcdsa<T>;
    #[cfg(feature = "es384")]
    type Ecdsa384 = DelegatedEcdsa384<T>;
    #[cfg(feature = "ed25519")]
    type Ed25519 = DelegatedEd25519<T>;
    type Sha256 = H;
    type Hmac256 = GenericHmac256<H>;
    type Hkdf256 = GenericHkdf256<H>;
}

/// Delegated AES-256-CBC cipher (backed by HW `Zkn` AES-256 in `dabaoski-crypto-svc` on Dabao).
pub struct DelegatedAes256<T: CryptoTransport> {
    key: [u8; AES_KEY_SIZE],
    _transport: PhantomData<T>,
}

impl<T: CryptoTransport> Drop for DelegatedAes256<T> {
    fn drop(&mut self) {
        self.key.zeroize();
    }
}

impl<T: CryptoTransport> ZeroizeOnDrop for DelegatedAes256<T> {}

impl<T: CryptoTransport> Aes256 for DelegatedAes256<T> {
    fn new(key: &[u8; AES_KEY_SIZE]) -> Self {
        Self {
            key: *key,
            _transport: PhantomData,
        }
    }

    fn encrypt_cbc(&self, iv: &[u8; AES_BLOCK_SIZE], plaintext: &mut [u8]) {
        assert!(
            plaintext.len().is_multiple_of(AES_BLOCK_SIZE),
            "AES-256-CBC plaintext length must be a multiple of 16 bytes"
        );
        if plaintext.is_empty() {
            return;
        }
        let mut cur_iv = *iv;
        for chunk in plaintext.chunks_mut(MAX_AES_DATA_LEN) {
            T::aes256_cbc_encrypt(&self.key, &cur_iv, chunk)
                .expect("crypto vault AES-256-CBC encrypt failed");
            cur_iv.copy_from_slice(&chunk[chunk.len() - AES_BLOCK_SIZE..]);
        }
    }

    fn decrypt_cbc(&self, iv: &[u8; AES_BLOCK_SIZE], ciphertext: &mut [u8]) {
        assert!(
            ciphertext.len().is_multiple_of(AES_BLOCK_SIZE),
            "AES-256-CBC ciphertext length must be a multiple of 16 bytes"
        );
        if ciphertext.is_empty() {
            return;
        }
        let mut cur_iv = *iv;
        for chunk in ciphertext.chunks_mut(MAX_AES_DATA_LEN) {
            let mut next_iv = [0u8; AES_BLOCK_SIZE];
            next_iv.copy_from_slice(&chunk[chunk.len() - AES_BLOCK_SIZE..]);
            T::aes256_cbc_decrypt(&self.key, &cur_iv, chunk)
                .expect("crypto vault AES-256-CBC decrypt failed");
            cur_iv = next_iv;
        }
    }
}

/// Delegated P-256 ECDH family.
pub struct DelegatedEcdh<T: CryptoTransport>(PhantomData<T>);

impl<T: CryptoTransport> Ecdh for DelegatedEcdh<T> {
    type SecretKey = DelegatedEcdhSecretKey<T>;
    type PublicKey = DelegatedEcdhPublicKey;
    type SharedSecret = DelegatedEcdhSharedSecret;
}

/// Ephemeral P-256 ECDH secret key holding ONLY an opaque 60-byte wrapped handle.
pub struct DelegatedEcdhSecretKey<T: CryptoTransport> {
    handle: [u8; WRAPPED_ECDH_HANDLE_LEN],
    pub_x: [u8; EC_FIELD_SIZE],
    pub_y: [u8; EC_FIELD_SIZE],
    _transport: PhantomData<T>,
}

impl<T: CryptoTransport> ecdh::SecretKey for DelegatedEcdhSecretKey<T> {
    type PublicKey = DelegatedEcdhPublicKey;
    type SharedSecret = DelegatedEcdhSharedSecret;

    fn random(_rng: &mut impl Rng) -> Self {
        // Key generation uses the vault's own health-checked hardware TRNG so no
        // private scalar entropy ever originates in or traverses the caller process.
        let (handle, pub_x, pub_y) =
            T::ecdh_generate().expect("crypto vault ECDH key generation failed");
        Self {
            handle,
            pub_x,
            pub_y,
            _transport: PhantomData,
        }
    }

    fn public_key(&self) -> Self::PublicKey {
        DelegatedEcdhPublicKey {
            x: self.pub_x,
            y: self.pub_y,
        }
    }

    fn diffie_hellman(&self, public_key: &Self::PublicKey) -> Option<Self::SharedSecret> {
        let secret = T::ecdh_agree(&self.handle, &public_key.x, &public_key.y).ok()?;
        Some(DelegatedEcdhSharedSecret { secret })
    }
}

/// P-256 ECDH public point coordinates (full on-curve validation is performed inside the vault).
pub struct DelegatedEcdhPublicKey {
    x: [u8; EC_FIELD_SIZE],
    y: [u8; EC_FIELD_SIZE],
}

impl ecdh::PublicKey for DelegatedEcdhPublicKey {
    fn from_coordinates(x: &[u8; EC_FIELD_SIZE], y: &[u8; EC_FIELD_SIZE]) -> Option<Self> {
        if *x == [0u8; EC_FIELD_SIZE] && *y == [0u8; EC_FIELD_SIZE] {
            return None;
        }
        Some(Self { x: *x, y: *y })
    }

    fn to_coordinates(&self, x: &mut [u8; EC_FIELD_SIZE], y: &mut [u8; EC_FIELD_SIZE]) {
        x.copy_from_slice(&self.x);
        y.copy_from_slice(&self.y);
    }
}

/// P-256 ECDH shared secret zeroized automatically on drop.
pub struct DelegatedEcdhSharedSecret {
    secret: [u8; EC_FIELD_SIZE],
}

impl Drop for DelegatedEcdhSharedSecret {
    fn drop(&mut self) {
        self.secret.zeroize();
    }
}

impl ZeroizeOnDrop for DelegatedEcdhSharedSecret {}

impl ecdh::SharedSecret for DelegatedEcdhSharedSecret {
    fn raw_secret_bytes(&self, secret: &mut [u8; EC_FIELD_SIZE]) {
        secret.copy_from_slice(&self.secret);
    }
}

/// DER-encoded ECDSA signature returned by the vault.
pub struct DelegatedEcSignature {
    der: Vec<u8>,
}

impl EcSignature for DelegatedEcSignature {
    fn to_der(&self) -> Vec<u8> {
        self.der.clone()
    }
}

/// Delegated ES256 (NIST P-256) ECDSA family.
pub struct DelegatedEcdsa<T: CryptoTransport>(PhantomData<T>);

impl<T: CryptoTransport> Ecdsa for DelegatedEcdsa<T> {
    type SecretKey = DelegatedEcdsaSecretKey<T>;
    type PublicKey = DelegatedEcdsaPublicKey;
    type Signature = DelegatedEcSignature;
}

/// ES256 signing key holding ONLY an opaque 60-byte AEAD-wrapped handle and
/// cached public coordinates (ZERO raw private key bytes in caller memory).
pub struct DelegatedEcdsaSecretKey<T: CryptoTransport> {
    handle: [u8; WRAPPED_ES256_HANDLE_LEN],
    pub_x: [u8; EC_FIELD_SIZE],
    pub_y: [u8; EC_FIELD_SIZE],
    _transport: PhantomData<T>,
}

impl<T: CryptoTransport> EcSecretKey for DelegatedEcdsaSecretKey<T> {
    type PublicKey = DelegatedEcdsaPublicKey;
    type Signature = DelegatedEcSignature;

    fn random(_rng: &mut impl Rng) -> Result<Self, ec_signing::Error> {
        let (handle, pub_x, pub_y) = T::generate_ecdsa256().map_err(|_| ec_signing::Error)?;
        Ok(Self {
            handle,
            pub_x,
            pub_y,
            _transport: PhantomData,
        })
    }

    fn public_key(&self) -> Self::PublicKey {
        DelegatedEcdsaPublicKey {
            x: self.pub_x,
            y: self.pub_y,
        }
    }

    fn sign(&self, message: &[u8]) -> Result<Self::Signature, ec_signing::Error> {
        let der = T::sign_ecdsa256(&self.handle, message).map_err(|_| ec_signing::Error)?;
        Ok(DelegatedEcSignature { der })
    }

    fn export(&self) -> Vec<u8> {
        self.handle.to_vec()
    }

    fn import(bytes: &[u8]) -> Option<Self> {
        let handle: [u8; WRAPPED_ES256_HANDLE_LEN] = bytes.try_into().ok()?;
        // Validate the AEAD tag + scalar inside the vault and fetch public coords.
        let (pub_x, pub_y) = T::ecdsa256_public_key(&handle).ok()?;
        Some(Self {
            handle,
            pub_x,
            pub_y,
            _transport: PhantomData,
        })
    }
}

/// P-256 ECDSA public key coordinates.
pub struct DelegatedEcdsaPublicKey {
    x: [u8; EC_FIELD_SIZE],
    y: [u8; EC_FIELD_SIZE],
}

impl EcPublicKey for DelegatedEcdsaPublicKey {
    type Signature = DelegatedEcSignature;

    fn to_coordinates(&self, x: &mut [u8; EC_FIELD_SIZE], y: &mut [u8; EC_FIELD_SIZE]) {
        x.copy_from_slice(&self.x);
        y.copy_from_slice(&self.y);
    }
}

/// Delegated ES384 (NIST P-384) ECDSA family.
#[cfg(feature = "es384")]
pub struct DelegatedEcdsa384<T: CryptoTransport>(PhantomData<T>);

#[cfg(feature = "es384")]
impl<T: CryptoTransport> Ecdsa<EC_P384_FIELD_SIZE> for DelegatedEcdsa384<T> {
    type SecretKey = DelegatedEcdsa384SecretKey<T>;
    type PublicKey = DelegatedEcdsa384PublicKey;
    type Signature = DelegatedEcSignature;
}

/// ES384 signing key holding ONLY an opaque 76-byte AEAD-wrapped handle and
/// cached public coordinates (ZERO raw private key bytes in caller memory).
#[cfg(feature = "es384")]
pub struct DelegatedEcdsa384SecretKey<T: CryptoTransport> {
    handle: [u8; WRAPPED_ES384_HANDLE_LEN],
    pub_x: [u8; EC_P384_FIELD_SIZE],
    pub_y: [u8; EC_P384_FIELD_SIZE],
    _transport: PhantomData<T>,
}

#[cfg(feature = "es384")]
impl<T: CryptoTransport> EcSecretKey<EC_P384_FIELD_SIZE> for DelegatedEcdsa384SecretKey<T> {
    type PublicKey = DelegatedEcdsa384PublicKey;
    type Signature = DelegatedEcSignature;

    fn random(_rng: &mut impl Rng) -> Result<Self, ec_signing::Error> {
        let (handle, pub_x, pub_y) = T::generate_ecdsa384().map_err(|_| ec_signing::Error)?;
        Ok(Self {
            handle,
            pub_x,
            pub_y,
            _transport: PhantomData,
        })
    }

    fn public_key(&self) -> Self::PublicKey {
        DelegatedEcdsa384PublicKey {
            x: self.pub_x,
            y: self.pub_y,
        }
    }

    fn sign(&self, message: &[u8]) -> Result<Self::Signature, ec_signing::Error> {
        let der = T::sign_ecdsa384(&self.handle, message).map_err(|_| ec_signing::Error)?;
        Ok(DelegatedEcSignature { der })
    }

    fn export(&self) -> Vec<u8> {
        self.handle.to_vec()
    }

    fn import(bytes: &[u8]) -> Option<Self> {
        let handle: [u8; WRAPPED_ES384_HANDLE_LEN] = bytes.try_into().ok()?;
        let (pub_x, pub_y) = T::ecdsa384_public_key(&handle).ok()?;
        Some(Self {
            handle,
            pub_x,
            pub_y,
            _transport: PhantomData,
        })
    }
}

/// P-384 ECDSA public key coordinates.
#[cfg(feature = "es384")]
pub struct DelegatedEcdsa384PublicKey {
    x: [u8; EC_P384_FIELD_SIZE],
    y: [u8; EC_P384_FIELD_SIZE],
}

#[cfg(feature = "es384")]
impl EcPublicKey<EC_P384_FIELD_SIZE> for DelegatedEcdsa384PublicKey {
    type Signature = DelegatedEcSignature;

    fn to_coordinates(&self, x: &mut [u8; EC_P384_FIELD_SIZE], y: &mut [u8; EC_P384_FIELD_SIZE]) {
        x.copy_from_slice(&self.x);
        y.copy_from_slice(&self.y);
    }
}

/// Delegated Ed25519 (COSE `-8` / RFC 8032) signing family.
#[cfg(feature = "ed25519")]
pub struct DelegatedEd25519<T: CryptoTransport>(PhantomData<T>);

#[cfg(feature = "ed25519")]
impl<T: CryptoTransport> Ed25519 for DelegatedEd25519<T> {
    type SecretKey = DelegatedEd25519SecretKey<T>;
    type PublicKey = DelegatedEd25519PublicKey;
    type Signature = DelegatedEd25519Signature;
}

/// Ed25519 signing key holding ONLY an opaque 60-byte AEAD-wrapped seed handle and
/// cached 32-byte public key (ZERO raw private seeds or `ed25519-compact` code in caller).
#[cfg(feature = "ed25519")]
pub struct DelegatedEd25519SecretKey<T: CryptoTransport> {
    handle: [u8; WRAPPED_ED25519_HANDLE_LEN],
    public_key: [u8; EC_FIELD_SIZE],
    _transport: PhantomData<T>,
}

#[cfg(feature = "ed25519")]
impl<T: CryptoTransport> EdSecretKey for DelegatedEd25519SecretKey<T> {
    type PublicKey = DelegatedEd25519PublicKey;
    type Signature = DelegatedEd25519Signature;

    fn random(_rng: &mut impl Rng) -> Result<Self, ec_signing::Error> {
        let (handle, public_key) = T::generate_ed25519().map_err(|_| ec_signing::Error)?;
        Ok(Self {
            handle,
            public_key,
            _transport: PhantomData,
        })
    }

    fn public_key(&self) -> Self::PublicKey {
        DelegatedEd25519PublicKey {
            bytes: self.public_key,
        }
    }

    fn sign(&self, message: &[u8]) -> Result<Self::Signature, ec_signing::Error> {
        let bytes = T::sign_ed25519(&self.handle, message).map_err(|_| ec_signing::Error)?;
        Ok(DelegatedEd25519Signature { bytes })
    }

    fn export(&self) -> Vec<u8> {
        self.handle.to_vec()
    }

    fn import(bytes: &[u8]) -> Option<Self> {
        let handle: [u8; WRAPPED_ED25519_HANDLE_LEN] = bytes.try_into().ok()?;
        let public_key = T::ed25519_public_key(&handle).ok()?;
        Some(Self {
            handle,
            public_key,
            _transport: PhantomData,
        })
    }
}

/// Ed25519 compressed 32-byte public key.
#[cfg(feature = "ed25519")]
pub struct DelegatedEd25519PublicKey {
    bytes: [u8; EC_FIELD_SIZE],
}

#[cfg(feature = "ed25519")]
impl EdPublicKey for DelegatedEd25519PublicKey {
    type Signature = DelegatedEd25519Signature;

    fn to_slice(&self, x: &mut [u8; EC_FIELD_SIZE]) {
        x.copy_from_slice(&self.bytes);
    }
}

/// Raw 64-byte RFC 8032 Ed25519 signature returned by the vault.
#[cfg(feature = "ed25519")]
pub struct DelegatedEd25519Signature {
    bytes: [u8; ED25519_SIG_LEN],
}

#[cfg(feature = "ed25519")]
impl EdSignature for DelegatedEd25519Signature {
    fn to_bytes(&self) -> Vec<u8> {
        self.bytes.to_vec()
    }
}

/// Host-side wire-loopback vault transport & [`VaultCrypto`] type for end-to-end
/// testing of `opensk::Ctap` over the exact single-page IPC wire protocol.
#[cfg(all(feature = "std", feature = "vault", feature = "soft-aes"))]
pub mod host_vault {
    use core::cell::RefCell;

    use super::*;
    use crate::api::{
        Aes256CbcWire, CryptoOpcode, EcdhAgreeWire, GetRandomWire, KeyGen256Wire, MAX_RANDOM_LEN,
        SignWire,
    };
    #[cfg(feature = "es384")]
    use crate::api::KeyGen384Wire;
    #[cfg(feature = "ed25519")]
    use crate::api::Ed25519KeyGenWire;
    use crate::vault::{CryptoVault, SoftAes256Block, SoftVaultHashers, VaultWrappingKey};
    use crate::{CheckedEntropy, EntropySource, TestEntropy};

    type HostVault = CryptoVault<SoftAes256Block, CheckedEntropy<TestEntropy>, SoftVaultHashers>;

    std::thread_local! {
        static HOST_VAULT: RefCell<Option<HostVault>> = const { RefCell::new(None) };
    }

    /// Transport routing every call through the single-page `api.rs` wire codec
    /// and [`CryptoVault::dispatch_wire`] on the current thread's host vault.
    pub struct HostVaultTransport;

    /// [`opensk::api::crypto::Crypto`] implementation backed by the thread-local
    /// wire-loopback [`CryptoVault`] for host E2E tests.
    pub type VaultCrypto = DelegatedCrypto<HostVaultTransport>;

    /// [`EntropySource`] backed by the thread-local host vault's `GetRandom` wire opcode.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct HostVaultEntropy;

    fn dispatch(opcode: CryptoOpcode, page: &mut [u8]) -> Result<(), CryptoError> {
        HOST_VAULT.with(|cell| {
            let mut borrow = cell.borrow_mut();
            let vault = borrow.as_mut().ok_or(CryptoError::IoError)?;
            vault.dispatch_wire(opcode, page);
            Ok(())
        })
    }

    /// Run `f` with an isolated thread-local [`CryptoVault`] installed for [`VaultCrypto`].
    pub fn with_host_vault<F, R>(wrapping_key: VaultWrappingKey, seed: u64, f: F) -> R
    where
        F: FnOnce() -> R,
    {
        struct Guard {
            prev: Option<HostVault>,
        }
        impl Drop for Guard {
            fn drop(&mut self) {
                HOST_VAULT.with(|cell| {
                    *cell.borrow_mut() = self.prev.take();
                });
            }
        }

        let vault = CryptoVault::new(&wrapping_key, CheckedEntropy::new(TestEntropy::new(seed)));
        let prev = HOST_VAULT.with(|cell| cell.borrow_mut().replace(vault));
        let _guard = Guard { prev };
        f()
    }

    impl EntropySource for HostVaultEntropy {
        fn fill_random(&mut self, dest: &mut [u8]) {
            let mut page = [0u8; GetRandomWire::WIRE_LEN];
            for chunk in dest.chunks_mut(MAX_RANDOM_LEN) {
                GetRandomWire::encode_request(chunk.len(), &mut page)
                    .expect("GetRandom encode_request failed");
                dispatch(CryptoOpcode::GetRandom, &mut page)
                    .expect("host vault not installed for HostVaultEntropy");
                GetRandomWire::decode_reply_into(&mut page, chunk)
                    .expect("GetRandom decode_reply failed");
            }
        }
    }

    impl CryptoTransport for HostVaultTransport {
        fn generate_ecdsa256() -> Result<GeneratedKey256, CryptoError> {
            let mut page = [0u8; KeyGen256Wire::WIRE_LEN];
            KeyGen256Wire::new_generate().encode(&mut page)?;
            dispatch(CryptoOpcode::GenerateEcdsa256, &mut page)?;
            let reply = KeyGen256Wire::decode(&page)?;
            reply.status.into_result()?;
            Ok((reply.handle, reply.x, reply.y))
        }

        fn sign_ecdsa256(
            handle: &[u8; WRAPPED_ES256_HANDLE_LEN],
            msg: &[u8],
        ) -> Result<Vec<u8>, CryptoError> {
            let mut page = alloc::vec![0u8; SignWire::WIRE_LEN];
            SignWire::encode_request(handle, msg, &mut page)?;
            dispatch(CryptoOpcode::SignEcdsa256, &mut page)?;
            Ok(SignWire::decode_reply(&page)?.to_vec())
        }

        fn ecdsa256_public_key(
            handle: &[u8; WRAPPED_ES256_HANDLE_LEN],
        ) -> Result<([u8; P256_FIELD_LEN], [u8; P256_FIELD_LEN]), CryptoError> {
            let mut page = [0u8; KeyGen256Wire::WIRE_LEN];
            KeyGen256Wire::new_public_key_request(*handle).encode(&mut page)?;
            dispatch(CryptoOpcode::Ecdsa256PublicKey, &mut page)?;
            let reply = KeyGen256Wire::decode(&page)?;
            reply.status.into_result()?;
            Ok((reply.x, reply.y))
        }

        #[cfg(feature = "es384")]
        fn generate_ecdsa384() -> Result<GeneratedKey384, CryptoError> {
            let mut page = [0u8; KeyGen384Wire::WIRE_LEN];
            KeyGen384Wire::new_generate().encode(&mut page)?;
            dispatch(CryptoOpcode::GenerateEcdsa384, &mut page)?;
            let reply = KeyGen384Wire::decode(&page)?;
            reply.status.into_result()?;
            Ok((reply.handle, reply.x, reply.y))
        }

        #[cfg(feature = "es384")]
        fn sign_ecdsa384(
            handle: &[u8; WRAPPED_ES384_HANDLE_LEN],
            msg: &[u8],
        ) -> Result<Vec<u8>, CryptoError> {
            let mut page = alloc::vec![0u8; SignWire::WIRE_LEN];
            SignWire::encode_request(handle, msg, &mut page)?;
            dispatch(CryptoOpcode::SignEcdsa384, &mut page)?;
            Ok(SignWire::decode_reply(&page)?.to_vec())
        }

        #[cfg(feature = "es384")]
        fn ecdsa384_public_key(
            handle: &[u8; WRAPPED_ES384_HANDLE_LEN],
        ) -> Result<([u8; P384_FIELD_LEN], [u8; P384_FIELD_LEN]), CryptoError> {
            let mut page = [0u8; KeyGen384Wire::WIRE_LEN];
            KeyGen384Wire::new_public_key_request(*handle).encode(&mut page)?;
            dispatch(CryptoOpcode::Ecdsa384PublicKey, &mut page)?;
            let reply = KeyGen384Wire::decode(&page)?;
            reply.status.into_result()?;
            Ok((reply.x, reply.y))
        }

        #[cfg(feature = "ed25519")]
        fn generate_ed25519() -> Result<GeneratedEd25519, CryptoError> {
            let mut page = [0u8; Ed25519KeyGenWire::WIRE_LEN];
            Ed25519KeyGenWire::new_generate().encode(&mut page)?;
            dispatch(CryptoOpcode::GenerateEd25519, &mut page)?;
            let reply = Ed25519KeyGenWire::decode(&page)?;
            reply.status.into_result()?;
            Ok((reply.handle, reply.public_key))
        }

        #[cfg(feature = "ed25519")]
        fn sign_ed25519(
            handle: &[u8; WRAPPED_ED25519_HANDLE_LEN],
            msg: &[u8],
        ) -> Result<[u8; ED25519_SIG_LEN], CryptoError> {
            let mut page = alloc::vec![0u8; SignWire::WIRE_LEN];
            SignWire::encode_request(handle, msg, &mut page)?;
            dispatch(CryptoOpcode::SignEd25519, &mut page)?;
            SignWire::decode_reply(&page)?
                .try_into()
                .map_err(|_| CryptoError::CryptoError)
        }

        #[cfg(feature = "ed25519")]
        fn ed25519_public_key(
            handle: &[u8; WRAPPED_ED25519_HANDLE_LEN],
        ) -> Result<[u8; ED25519_PUBLIC_KEY_LEN], CryptoError> {
            let mut page = [0u8; Ed25519KeyGenWire::WIRE_LEN];
            Ed25519KeyGenWire::new_public_key_request(*handle).encode(&mut page)?;
            dispatch(CryptoOpcode::Ed25519PublicKey, &mut page)?;
            let reply = Ed25519KeyGenWire::decode(&page)?;
            reply.status.into_result()?;
            Ok(reply.public_key)
        }

        fn ecdh_generate() -> Result<GeneratedKey256, CryptoError> {
            let mut page = [0u8; KeyGen256Wire::WIRE_LEN];
            KeyGen256Wire::new_generate().encode(&mut page)?;
            dispatch(CryptoOpcode::EcdhGenerate, &mut page)?;
            let reply = KeyGen256Wire::decode(&page)?;
            reply.status.into_result()?;
            Ok((reply.handle, reply.x, reply.y))
        }

        fn ecdh_agree(
            handle: &[u8; WRAPPED_ECDH_HANDLE_LEN],
            peer_x: &[u8; P256_FIELD_LEN],
            peer_y: &[u8; P256_FIELD_LEN],
        ) -> Result<[u8; P256_FIELD_LEN], CryptoError> {
            let mut page = [0u8; EcdhAgreeWire::WIRE_LEN];
            EcdhAgreeWire::new_request(*handle, *peer_x, *peer_y).encode(&mut page)?;
            dispatch(CryptoOpcode::EcdhAgree, &mut page)?;
            let reply = EcdhAgreeWire::decode(&page)?;
            page.zeroize();
            reply.status.into_result()?;
            Ok(reply.x_or_secret)
        }

        fn aes256_cbc_encrypt(
            key: &[u8; AES_KEY_SIZE],
            iv: &[u8; AES_BLOCK_SIZE],
            data: &mut [u8],
        ) -> Result<(), CryptoError> {
            let mut page = alloc::vec![0u8; Aes256CbcWire::WIRE_LEN];
            Aes256CbcWire::encode_request(key, iv, data, &mut page)?;
            dispatch(CryptoOpcode::Aes256CbcEncrypt, &mut page)?;
            Aes256CbcWire::decode_reply_into(&page, data)
        }

        fn aes256_cbc_decrypt(
            key: &[u8; AES_KEY_SIZE],
            iv: &[u8; AES_BLOCK_SIZE],
            data: &mut [u8],
        ) -> Result<(), CryptoError> {
            let mut page = alloc::vec![0u8; Aes256CbcWire::WIRE_LEN];
            Aes256CbcWire::encode_request(key, iv, data, &mut page)?;
            dispatch(CryptoOpcode::Aes256CbcDecrypt, &mut page)?;
            Aes256CbcWire::decode_reply_into(&page, data)
        }
    }
}

#[cfg(all(test, feature = "std", feature = "vault", feature = "soft-aes"))]
mod tests {
    use super::host_vault::*;
    use super::*;
    use crate::vault::VaultWrappingKey;
    use opensk::api::crypto::ecdh::{SecretKey as _, SharedSecret as _};

    struct DummyRng;
    impl opensk::api::rng::rand_core::TryRng for DummyRng {
        type Error = opensk::api::rng::rand_core::Infallible;
        fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
            Ok(0)
        }
        fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
            Ok(0)
        }
        fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
            dst.fill(0);
            Ok(())
        }
    }
    impl opensk::api::rng::rand_core::TryCryptoRng for DummyRng {}
    impl opensk::api::rng::Rng for DummyRng {}

    #[test]
    fn local_sha256_hmac256_hkdf256_match_opensk_vectors() {
        // SHA-256 streaming vs one-shot
        let data = [0x55u8; 64];
        let mut h = LocalSha256::new();
        h.update(&data[..17]);
        h.update(&data[17..]);
        let mut out = [0u8; HASH_SIZE];
        h.finalize(&mut out);
        assert_eq!(out, LocalSha256::digest(&data));

        // HMAC-SHA256 + truncated verify
        let key = [0xAAu8; HMAC_KEY_SIZE];
        let mut mac = [0u8; HASH_SIZE];
        GenericHmac256::<LocalSha256>::mac(&key, &data, &mut mac);
        assert!(GenericHmac256::<LocalSha256>::verify(&key, &data, &mac));
        let trunc: &[u8; TRUNCATED_HMAC_SIZE] = mac[..TRUNCATED_HMAC_SIZE].try_into().unwrap();
        assert!(GenericHmac256::<LocalSha256>::verify_truncated_left(
            &key, &data, trunc
        ));
        let mut bad = mac;
        bad[0] ^= 0x01;
        assert!(!GenericHmac256::<LocalSha256>::verify(&key, &data, &bad));

        // OpenSK's exact HKDF-SHA256 vector from opensk/src/api/crypto/mod.rs
        let expected_okm = [
            0xf9, 0xbe, 0x72, 0x11, 0x6c, 0xb9, 0x7f, 0x41, 0x82, 0x82, 0x10, 0x28, 0x9c, 0xaa,
            0xfe, 0xab, 0xde, 0x1f, 0x3d, 0xfb, 0x97, 0x23, 0xbf, 0x43, 0x53, 0x8a, 0xb1, 0x8f,
            0x36, 0x66, 0x78, 0x3a,
        ];
        let mut okm = [0u8; HASH_SIZE];
        GenericHkdf256::<LocalSha256>::hkdf_empty_salt_256(b"0", &[0], &mut okm);
        assert_eq!(okm, expected_okm);
    }

    #[test]
    fn vault_crypto_ecdsa_ecdh_and_multi_chunk_aes_cbc() {
        with_host_vault(VaultWrappingKey::new([0x99; 32]), 0xCAFE_1234, || {
            let mut rng = DummyRng;

            // ES256 export/import determinism and signing
            let sk256 = <DelegatedEcdsa<HostVaultTransport> as Ecdsa>::SecretKey::random(&mut rng)
                .unwrap();
            let exported = sk256.export();
            assert_eq!(exported.len(), WRAPPED_ES256_HANDLE_LEN);
            assert_eq!(exported, sk256.export());
            let imported =
                <DelegatedEcdsa<HostVaultTransport> as Ecdsa>::SecretKey::import(&exported)
                    .unwrap();
            assert_eq!(imported.export(), exported);
            assert_eq!(
                sk256.sign(b"hello").unwrap().to_der(),
                imported.sign(b"hello").unwrap().to_der()
            );
            // Tampered handle rejected at import()
            let mut bad_handle = exported;
            bad_handle[0] ^= 0xFF;
            assert!(
                <DelegatedEcdsa<HostVaultTransport> as Ecdsa>::SecretKey::import(&bad_handle)
                    .is_none()
            );

            // ES384 export/import determinism and signing
            #[cfg(feature = "es384")]
            {
                let sk384 = <DelegatedEcdsa384<HostVaultTransport> as Ecdsa<EC_P384_FIELD_SIZE>>::SecretKey::random(&mut rng).unwrap();
                let exp384 = sk384.export();
                assert_eq!(exp384.len(), WRAPPED_ES384_HANDLE_LEN);
                let imp384 = <DelegatedEcdsa384<HostVaultTransport> as Ecdsa<EC_P384_FIELD_SIZE>>::SecretKey::import(&exp384).unwrap();
                assert_eq!(
                    sk384.sign(b"hello-384").unwrap().to_der(),
                    imp384.sign(b"hello-384").unwrap().to_der()
                );
            }

            // Ed25519 export/import determinism, signing, and cross-algorithm isolation
            #[cfg(feature = "ed25519")]
            {
                let sk_ed =
                    <DelegatedEd25519<HostVaultTransport> as Ed25519>::SecretKey::random(&mut rng)
                        .unwrap();
                let exp_ed = sk_ed.export();
                assert_eq!(exp_ed.len(), WRAPPED_ED25519_HANDLE_LEN);
                assert_eq!(exp_ed, sk_ed.export());
                let imp_ed =
                    <DelegatedEd25519<HostVaultTransport> as Ed25519>::SecretKey::import(&exp_ed)
                        .unwrap();
                assert_eq!(imp_ed.export(), exp_ed);

                let mut pk1 = [0u8; EC_FIELD_SIZE];
                let mut pk2 = [0u8; EC_FIELD_SIZE];
                sk_ed.public_key().to_slice(&mut pk1);
                imp_ed.public_key().to_slice(&mut pk2);
                assert_eq!(pk1, pk2);

                let sig1 = sk_ed.sign(b"hello-ed25519").unwrap().to_bytes();
                let sig2 = imp_ed.sign(b"hello-ed25519").unwrap().to_bytes();
                assert_eq!(sig1.len(), ED25519_SIG_LEN);
                assert_eq!(sig1, sig2);

                // Independent RFC 8032 verification
                let vpk = ed25519_compact::PublicKey::from_slice(&pk1).unwrap();
                let vsig = ed25519_compact::Signature::from_slice(&sig1).unwrap();
                vpk.verify(b"hello-ed25519", &vsig).unwrap();

                // Tampered Ed25519 handle rejected at import()
                let mut bad_ed = exp_ed.clone();
                bad_ed[10] ^= 0x80;
                assert!(
                    <DelegatedEd25519<HostVaultTransport> as Ed25519>::SecretKey::import(&bad_ed)
                        .is_none()
                );

                // Cross-algorithm handle swap rejected at import()
                assert!(
                    <DelegatedEcdsa<HostVaultTransport> as Ecdsa>::SecretKey::import(&exp_ed)
                        .is_none(),
                    "Ed25519 handle must be rejected by ES256 import"
                );
                assert!(
                    <DelegatedEd25519<HostVaultTransport> as Ed25519>::SecretKey::import(
                        &sk256.export()
                    )
                    .is_none(),
                    "ES256 handle must be rejected by Ed25519 import"
                );
            }

            // ECDH symmetry
            let a = DelegatedEcdhSecretKey::<HostVaultTransport>::random(&mut rng);
            let b = DelegatedEcdhSecretKey::<HostVaultTransport>::random(&mut rng);
            let mut s1 = [0u8; 32];
            let mut s2 = [0u8; 32];
            a.diffie_hellman(&b.public_key())
                .unwrap()
                .raw_secret_bytes(&mut s1);
            b.diffie_hellman(&a.public_key())
                .unwrap()
                .raw_secret_bytes(&mut s2);
            assert_eq!(s1, s2);
            assert_ne!(s1, [0u8; 32]);

            // Multi-chunk AES-256-CBC (> MAX_AES_DATA_LEN = 2048 B -> 4096 B)
            let aes = DelegatedAes256::<HostVaultTransport>::new(&[0x42; AES_KEY_SIZE]);
            let iv = [0x13; AES_BLOCK_SIZE];
            let original: Vec<u8> = (0usize..4096)
                .map(|i| (i.wrapping_mul(7) & 0xFF) as u8)
                .collect();
            let mut buf = original.clone();
            aes.encrypt_cbc(&iv, &mut buf);
            assert_ne!(buf, original);
            aes.decrypt_cbc(&iv, &mut buf);
            assert_eq!(buf, original);
        });
    }
}
