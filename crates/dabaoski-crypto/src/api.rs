//! Xous IPC wire protocol for `dabaoski-crypto-svc` (`_baosk crypto vault_`).
//!
//! Kept in the host-testable `dabaoski-crypto` crate (mirroring `dabaoski-store::api`
//! and `xous-core`'s `libs/*-api` pattern) so both the isolated Xous crypto
//! server (`dabaoski-crypto-svc`) and its client (`dabaoski-ctap-svc`) share exact
//! server names, opcodes, status codes, and single-page (`<= 4096 B`)
//! little-endian wire codecs with zero `rkyv` dependency.

use core::fmt;

use zeroize::Zeroize;

/// XousNames server registration string for `dabaoski-crypto-svc`.
///
/// Registered with `max_conns = Some(1)` so only `dabaoski-ctap-svc` can connect
/// after boot.
pub const SERVER_NAME_DABAOSKI_CRYPTO: &str = "_baosk crypto vault_";

/// AES-256 key size in bytes.
pub const AES_KEY_LEN: usize = 32;

/// AES block / CBC IV size in bytes.
pub const AES_BLOCK_LEN: usize = 16;

/// NIST P-256 coordinate / scalar length in bytes.
pub const P256_FIELD_LEN: usize = 32;

/// NIST P-384 coordinate / scalar length in bytes.
pub const P384_FIELD_LEN: usize = 48;

/// ChaCha20-Poly1305 AEAD framing overhead per wrapped key handle (`12 B nonce + 16 B tag`).
pub const WRAPPED_HANDLE_OVERHEAD: usize = 12 + 16;

/// Opaque wrapped handle length for an ES256 (P-256) signing key (`12 + 32 + 16 = 60 B`).
pub const WRAPPED_ES256_HANDLE_LEN: usize = P256_FIELD_LEN + WRAPPED_HANDLE_OVERHEAD;

/// Opaque wrapped handle length for an ES384 (P-384) signing key (`12 + 48 + 16 = 76 B`).
pub const WRAPPED_ES384_HANDLE_LEN: usize = P384_FIELD_LEN + WRAPPED_HANDLE_OVERHEAD;

/// Opaque wrapped handle length for an ephemeral P-256 ECDH key (`12 + 32 + 16 = 60 B`).
pub const WRAPPED_ECDH_HANDLE_LEN: usize = P256_FIELD_LEN + WRAPPED_HANDLE_OVERHEAD;

/// Opaque wrapped seed-only handle length for ML-DSA-44 (`12 + 32 + 16 = 60 B`).
#[cfg(feature = "ml-dsa")]
pub const WRAPPED_ML_DSA44_HANDLE_LEN: usize = crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN;

/// Opaque wrapped seed-only handle length for ML-DSA-65 (`12 + 32 + 16 = 60 B`).
#[cfg(feature = "ml-dsa")]
pub const WRAPPED_ML_DSA65_HANDLE_LEN: usize = crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN;

/// Ed25519 private seed length in bytes (RFC 8032).
#[cfg(feature = "ed25519")]
pub const ED25519_SEED_LEN: usize = 32;

/// Ed25519 compressed public key length in bytes (RFC 8032).
#[cfg(feature = "ed25519")]
pub const ED25519_PUBLIC_KEY_LEN: usize = 32;

/// Ed25519 raw signature length in bytes (RFC 8032).
#[cfg(feature = "ed25519")]
pub const ED25519_SIG_LEN: usize = 64;

/// Opaque wrapped seed-only handle length for Ed25519 (`12 + 32 + 16 = 60 B`).
#[cfg(feature = "ed25519")]
pub const WRAPPED_ED25519_HANDLE_LEN: usize = ED25519_SEED_LEN + WRAPPED_HANDLE_OVERHEAD;

/// Maximum ASN.1 DER ECDSA signature length (P-256 <= 72 B, P-384 <= 104 B).
pub const MAX_DER_SIG_LEN: usize = 112;

/// Maximum message length signed in a single IPC call (`authData || clientDataHash`).
///
/// CTAP2.1 signed payloads are typically 69..=512 bytes (max message ~1024 B);
/// 2048 B gives 2x headroom while keeping the full wire buffer under one 4 KiB page.
pub const MAX_SIGN_MSG_LEN: usize = 2048;

/// Maximum AES-256-CBC payload length per single IPC call (128 blocks = 2048 B).
///
/// Larger payloads are transparently chunked by chaining the last ciphertext block
/// as the next call's IV.
pub const MAX_AES_DATA_LEN: usize = 2048;

/// Maximum random bytes returned per single `GetRandom` IPC call.
pub const MAX_RANDOM_LEN: usize = 1024;

/// Generated P-256 keypair: `(wrapped_handle[60], pub_x[32], pub_y[32])`.
pub type GeneratedKey256 = (
    [u8; WRAPPED_ES256_HANDLE_LEN],
    [u8; P256_FIELD_LEN],
    [u8; P256_FIELD_LEN],
);

/// Generated P-384 keypair: `(wrapped_handle[76], pub_x[48], pub_y[48])`.
pub type GeneratedKey384 = (
    [u8; WRAPPED_ES384_HANDLE_LEN],
    [u8; P384_FIELD_LEN],
    [u8; P384_FIELD_LEN],
);

/// Generated ML-DSA-44 keypair: `(wrapped_seed_handle[60], encoded_public_key[1312])`.
#[cfg(feature = "ml-dsa")]
pub type GeneratedMlDsa44 = (
    [u8; WRAPPED_ML_DSA44_HANDLE_LEN],
    alloc::boxed::Box<[u8; crate::pqc::ML_DSA_44.public_key_bytes]>,
);

/// Generated ML-DSA-65 keypair: `(wrapped_seed_handle[60], encoded_public_key[1952])`.
#[cfg(feature = "ml-dsa")]
pub type GeneratedMlDsa65 = (
    [u8; WRAPPED_ML_DSA65_HANDLE_LEN],
    alloc::boxed::Box<[u8; crate::pqc::ML_DSA_65.public_key_bytes]>,
);

/// Generated Ed25519 keypair: `(wrapped_seed_handle[60], public_key[32])`.
#[cfg(feature = "ed25519")]
pub type GeneratedEd25519 = (
    [u8; WRAPPED_ED25519_HANDLE_LEN],
    [u8; ED25519_PUBLIC_KEY_LEN],
);

/// Xous IPC opcodes handled by `dabaoski-crypto-svc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum CryptoOpcode {
    /// Generate a P-256 ECDSA keypair -> `(wrapped_handle[60], x[32], y[32])`.
    GenerateEcdsa256 = 0,
    /// Unwrap P-256 handle and sign message -> DER signature bytes.
    SignEcdsa256 = 1,
    /// Validate P-256 handle and derive public coordinates `(x[32], y[32])`.
    Ecdsa256PublicKey = 2,
    /// Generate a P-384 ECDSA keypair -> `(wrapped_handle[76], x[48], y[48])`.
    GenerateEcdsa384 = 3,
    /// Unwrap P-384 handle and sign message -> DER signature bytes.
    SignEcdsa384 = 4,
    /// Validate P-384 handle and derive public coordinates `(x[48], y[48])`.
    Ecdsa384PublicKey = 5,
    /// Generate an ephemeral P-256 ECDH keypair -> `(wrapped_handle[60], x[32], y[32])`.
    EcdhGenerate = 6,
    /// Unwrap ephemeral P-256 ECDH handle and compute shared secret with peer `(x, y)`.
    EcdhAgree = 7,
    /// Encrypt multiple-of-16 buffer in place with AES-256-CBC (HW Zkn on Dabao).
    Aes256CbcEncrypt = 8,
    /// Decrypt multiple-of-16 buffer in place with AES-256-CBC (HW Zkn on Dabao).
    Aes256CbcDecrypt = 9,
    /// Fill caller buffer with health-checked hardware TRNG bytes.
    GetRandom = 10,
    /// Generate a FIPS 204 ML-DSA-44 keypair -> `(wrapped_seed_handle[60], pk[1312])`.
    #[cfg(feature = "ml-dsa")]
    GenerateMlDsa44 = 11,
    /// Unwrap ML-DSA-44 seed handle and sign message -> signature (`2,420 B`).
    #[cfg(feature = "ml-dsa")]
    SignMlDsa44 = 12,
    /// Unwrap ML-DSA-44 seed handle and deterministically derive public key (`1,312 B`).
    #[cfg(feature = "ml-dsa")]
    MlDsa44PublicKey = 13,
    /// Generate a FIPS 204 ML-DSA-65 keypair -> `(wrapped_seed_handle[60], pk[1952])`.
    #[cfg(feature = "ml-dsa")]
    GenerateMlDsa65 = 14,
    /// Unwrap ML-DSA-65 seed handle and sign message -> signature (`3,309 B`).
    #[cfg(feature = "ml-dsa")]
    SignMlDsa65 = 15,
    /// Unwrap ML-DSA-65 seed handle and deterministically derive public key (`1,952 B`).
    #[cfg(feature = "ml-dsa")]
    MlDsa65PublicKey = 16,
    /// Generate an Ed25519 (COSE `-8`) keypair -> `(wrapped_seed_handle[60], pk[32])`.
    #[cfg(feature = "ed25519")]
    GenerateEd25519 = 17,
    /// Unwrap Ed25519 seed handle and sign message -> raw 64-byte RFC 8032 signature.
    #[cfg(feature = "ed25519")]
    SignEd25519 = 18,
    /// Validate Ed25519 seed handle and derive 32-byte public key.
    #[cfg(feature = "ed25519")]
    Ed25519PublicKey = 19,
}

impl TryFrom<usize> for CryptoOpcode {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::GenerateEcdsa256),
            1 => Ok(Self::SignEcdsa256),
            2 => Ok(Self::Ecdsa256PublicKey),
            3 => Ok(Self::GenerateEcdsa384),
            4 => Ok(Self::SignEcdsa384),
            5 => Ok(Self::Ecdsa384PublicKey),
            6 => Ok(Self::EcdhGenerate),
            7 => Ok(Self::EcdhAgree),
            8 => Ok(Self::Aes256CbcEncrypt),
            9 => Ok(Self::Aes256CbcDecrypt),
            10 => Ok(Self::GetRandom),
            #[cfg(feature = "ml-dsa")]
            11 => Ok(Self::GenerateMlDsa44),
            #[cfg(feature = "ml-dsa")]
            12 => Ok(Self::SignMlDsa44),
            #[cfg(feature = "ml-dsa")]
            13 => Ok(Self::MlDsa44PublicKey),
            #[cfg(feature = "ml-dsa")]
            14 => Ok(Self::GenerateMlDsa65),
            #[cfg(feature = "ml-dsa")]
            15 => Ok(Self::SignMlDsa65),
            #[cfg(feature = "ml-dsa")]
            16 => Ok(Self::MlDsa65PublicKey),
            #[cfg(feature = "ed25519")]
            17 => Ok(Self::GenerateEd25519),
            #[cfg(feature = "ed25519")]
            18 => Ok(Self::SignEd25519),
            #[cfg(feature = "ed25519")]
            19 => Ok(Self::Ed25519PublicKey),
            other => Err(other),
        }
    }
}

/// Wire status code returned by `dabaoski-crypto-svc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CryptoStatus {
    /// Operation succeeded.
    Ok = 0,
    /// Malformed buffer, unsupported length, or invalid opcode.
    InvalidArgument = 1,
    /// Wrapped key handle AEAD tag verification failed (tampered, wrong key, or wrong algorithm).
    AuthFailed = 2,
    /// Underlying cryptographic operation failed.
    CryptoError = 3,
    /// Peer public key coordinates are not a valid point on the curve.
    InvalidPoint = 4,
    /// Low-level Xous IPC transport error.
    IoError = 5,
}

impl TryFrom<u8> for CryptoStatus {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Ok),
            1 => Ok(Self::InvalidArgument),
            2 => Ok(Self::AuthFailed),
            3 => Ok(Self::CryptoError),
            4 => Ok(Self::InvalidPoint),
            5 => Ok(Self::IoError),
            other => Err(other),
        }
    }
}

/// Error type returned by [`crate::vault::CryptoVault`] and crypto IPC clients.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CryptoError {
    /// Invalid length, misaligned AES block length, or malformed wire frame.
    InvalidArgument,
    /// Wrapped key handle failed AEAD authentication or domain binding.
    AuthFailed,
    /// Cryptographic primitive (key generation, signing, or scalar decode) failed.
    CryptoError,
    /// Peer elliptic-curve point failed on-curve validation.
    InvalidPoint,
    /// IPC transport failure or uninitialized crypto client connection.
    IoError,
}

impl fmt::Display for CryptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument => write!(f, "invalid crypto argument or wire frame"),
            Self::AuthFailed => write!(f, "wrapped key handle authentication failed"),
            Self::CryptoError => write!(f, "cryptographic operation failed"),
            Self::InvalidPoint => write!(f, "invalid elliptic-curve public point"),
            Self::IoError => write!(f, "crypto service IPC I/O error"),
        }
    }
}

impl core::error::Error for CryptoError {}

impl From<CryptoError> for CryptoStatus {
    fn from(err: CryptoError) -> Self {
        match err {
            CryptoError::InvalidArgument => Self::InvalidArgument,
            CryptoError::AuthFailed => Self::AuthFailed,
            CryptoError::CryptoError => Self::CryptoError,
            CryptoError::InvalidPoint => Self::InvalidPoint,
            CryptoError::IoError => Self::IoError,
        }
    }
}

impl CryptoStatus {
    /// Convert a wire status into `Result<(), CryptoError>`.
    pub const fn into_result(self) -> Result<(), CryptoError> {
        match self {
            Self::Ok => Ok(()),
            Self::InvalidArgument => Err(CryptoError::InvalidArgument),
            Self::AuthFailed => Err(CryptoError::AuthFailed),
            Self::CryptoError => Err(CryptoError::CryptoError),
            Self::InvalidPoint => Err(CryptoError::InvalidPoint),
            Self::IoError => Err(CryptoError::IoError),
        }
    }
}

/// Wire payload for P-256 key generation / public-key lookup (`GenerateEcdsa256`,
/// `Ecdsa256PublicKey`, `EcdhGenerate`).
///
/// Layout (`128` bytes total):
/// - `[0]`: `status: u8`
/// - `[1..4]`: reserved (`0`)
/// - `[4..64]`: `handle: [u8; 60]`
/// - `[64..96]`: `x: [u8; 32]`
/// - `[96..128]`: `y: [u8; 32]`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyGen256Wire {
    pub status: CryptoStatus,
    pub handle: [u8; WRAPPED_ES256_HANDLE_LEN],
    pub x: [u8; P256_FIELD_LEN],
    pub y: [u8; P256_FIELD_LEN],
}

impl KeyGen256Wire {
    /// Fixed encoded wire length in bytes (`128`).
    pub const WIRE_LEN: usize = 4 + WRAPPED_ES256_HANDLE_LEN + P256_FIELD_LEN * 2;

    /// Construct an empty request for `GenerateEcdsa256` or `EcdhGenerate`.
    pub const fn new_generate() -> Self {
        Self {
            status: CryptoStatus::Ok,
            handle: [0u8; WRAPPED_ES256_HANDLE_LEN],
            x: [0u8; P256_FIELD_LEN],
            y: [0u8; P256_FIELD_LEN],
        }
    }

    /// Construct a public-key lookup request for `handle`.
    pub const fn new_public_key_request(handle: [u8; WRAPPED_ES256_HANDLE_LEN]) -> Self {
        Self {
            status: CryptoStatus::Ok,
            handle,
            x: [0u8; P256_FIELD_LEN],
            y: [0u8; P256_FIELD_LEN],
        }
    }

    /// Encode into `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn encode(&self, buf: &mut [u8]) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        buf[0] = self.status as u8;
        buf[1..4].fill(0);
        buf[4..64].copy_from_slice(&self.handle);
        buf[64..96].copy_from_slice(&self.x);
        buf[96..128].copy_from_slice(&self.y);
        Ok(())
    }

    /// Decode from `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn decode(buf: &[u8]) -> Result<Self, CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let status = CryptoStatus::try_from(buf[0]).map_err(|_| CryptoError::IoError)?;
        let mut handle = [0u8; WRAPPED_ES256_HANDLE_LEN];
        let mut x = [0u8; P256_FIELD_LEN];
        let mut y = [0u8; P256_FIELD_LEN];
        handle.copy_from_slice(&buf[4..64]);
        x.copy_from_slice(&buf[64..96]);
        y.copy_from_slice(&buf[96..128]);
        Ok(Self {
            status,
            handle,
            x,
            y,
        })
    }
}

/// Wire payload for P-384 key generation / public-key lookup (`GenerateEcdsa384`,
/// `Ecdsa384PublicKey`).
///
/// Layout (`176` bytes total):
/// - `[0]`: `status: u8`
/// - `[1..4]`: reserved (`0`)
/// - `[4..80]`: `handle: [u8; 76]`
/// - `[80..128]`: `x: [u8; 48]`
/// - `[128..176]`: `y: [u8; 48]`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyGen384Wire {
    pub status: CryptoStatus,
    pub handle: [u8; WRAPPED_ES384_HANDLE_LEN],
    pub x: [u8; P384_FIELD_LEN],
    pub y: [u8; P384_FIELD_LEN],
}

impl KeyGen384Wire {
    /// Fixed encoded wire length in bytes (`176`).
    pub const WIRE_LEN: usize = 4 + WRAPPED_ES384_HANDLE_LEN + P384_FIELD_LEN * 2;

    /// Construct an empty request for `GenerateEcdsa384`.
    pub const fn new_generate() -> Self {
        Self {
            status: CryptoStatus::Ok,
            handle: [0u8; WRAPPED_ES384_HANDLE_LEN],
            x: [0u8; P384_FIELD_LEN],
            y: [0u8; P384_FIELD_LEN],
        }
    }

    /// Construct a public-key lookup request for `handle`.
    pub const fn new_public_key_request(handle: [u8; WRAPPED_ES384_HANDLE_LEN]) -> Self {
        Self {
            status: CryptoStatus::Ok,
            handle,
            x: [0u8; P384_FIELD_LEN],
            y: [0u8; P384_FIELD_LEN],
        }
    }

    /// Encode into `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn encode(&self, buf: &mut [u8]) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        buf[0] = self.status as u8;
        buf[1..4].fill(0);
        buf[4..80].copy_from_slice(&self.handle);
        buf[80..128].copy_from_slice(&self.x);
        buf[128..176].copy_from_slice(&self.y);
        Ok(())
    }

    /// Decode from `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn decode(buf: &[u8]) -> Result<Self, CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let status = CryptoStatus::try_from(buf[0]).map_err(|_| CryptoError::IoError)?;
        let mut handle = [0u8; WRAPPED_ES384_HANDLE_LEN];
        let mut x = [0u8; P384_FIELD_LEN];
        let mut y = [0u8; P384_FIELD_LEN];
        handle.copy_from_slice(&buf[4..80]);
        x.copy_from_slice(&buf[80..128]);
        y.copy_from_slice(&buf[128..176]);
        Ok(Self {
            status,
            handle,
            x,
            y,
        })
    }
}

/// Wire payload for [`CryptoOpcode::EcdhAgree`].
///
/// Layout (`128` bytes total):
/// - `[0]`: `status: u8`
/// - `[1..4]`: reserved (`0`)
/// - `[4..64]`: `handle: [u8; 60]` (ephemeral ECDH wrapped handle)
/// - `[64..96]`: `peer_x: [u8; 32]` (request) / `shared_secret: [u8; 32]` (reply)
/// - `[96..128]`: `peer_y: [u8; 32]` (request; zeroed on reply)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EcdhAgreeWire {
    pub status: CryptoStatus,
    pub handle: [u8; WRAPPED_ECDH_HANDLE_LEN],
    pub x_or_secret: [u8; P256_FIELD_LEN],
    pub peer_y: [u8; P256_FIELD_LEN],
}

impl Drop for EcdhAgreeWire {
    fn drop(&mut self) {
        self.x_or_secret.zeroize();
        self.peer_y.zeroize();
    }
}

impl EcdhAgreeWire {
    /// Fixed encoded wire length in bytes (`128`).
    pub const WIRE_LEN: usize = 4 + WRAPPED_ECDH_HANDLE_LEN + P256_FIELD_LEN * 2;

    /// Construct an ECDH agreement request.
    pub const fn new_request(
        handle: [u8; WRAPPED_ECDH_HANDLE_LEN],
        peer_x: [u8; P256_FIELD_LEN],
        peer_y: [u8; P256_FIELD_LEN],
    ) -> Self {
        Self {
            status: CryptoStatus::Ok,
            handle,
            x_or_secret: peer_x,
            peer_y,
        }
    }

    /// Encode into `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn encode(&self, buf: &mut [u8]) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        buf[0] = self.status as u8;
        buf[1..4].fill(0);
        buf[4..64].copy_from_slice(&self.handle);
        buf[64..96].copy_from_slice(&self.x_or_secret);
        buf[96..128].copy_from_slice(&self.peer_y);
        Ok(())
    }

    /// Decode from `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn decode(buf: &[u8]) -> Result<Self, CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let status = CryptoStatus::try_from(buf[0]).map_err(|_| CryptoError::IoError)?;
        let mut handle = [0u8; WRAPPED_ECDH_HANDLE_LEN];
        let mut x_or_secret = [0u8; P256_FIELD_LEN];
        let mut peer_y = [0u8; P256_FIELD_LEN];
        handle.copy_from_slice(&buf[4..64]);
        x_or_secret.copy_from_slice(&buf[64..96]);
        peer_y.copy_from_slice(&buf[96..128]);
        Ok(Self {
            status,
            handle,
            x_or_secret,
            peer_y,
        })
    }
}

/// Wire payload for Ed25519 key generation / public-key lookup (`GenerateEd25519`,
/// `Ed25519PublicKey`).
///
/// Layout (`96` bytes total, fits in one 4 KiB Xous page):
/// - `[0]`: `status: u8`
/// - `[1..4]`: reserved (`0`)
/// - `[4..64]`: `handle: [u8; 60]` (wrapped 32-byte Ed25519 seed)
/// - `[64..96]`: `public_key: [u8; 32]` (RFC 8032 compressed Edwards public key)
#[cfg(feature = "ed25519")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ed25519KeyGenWire {
    pub status: CryptoStatus,
    pub handle: [u8; WRAPPED_ED25519_HANDLE_LEN],
    pub public_key: [u8; ED25519_PUBLIC_KEY_LEN],
}

#[cfg(feature = "ed25519")]
impl Ed25519KeyGenWire {
    /// Fixed encoded wire length in bytes (`96`).
    pub const WIRE_LEN: usize = 4 + WRAPPED_ED25519_HANDLE_LEN + ED25519_PUBLIC_KEY_LEN;

    /// Construct an empty request for `GenerateEd25519`.
    pub const fn new_generate() -> Self {
        Self {
            status: CryptoStatus::Ok,
            handle: [0u8; WRAPPED_ED25519_HANDLE_LEN],
            public_key: [0u8; ED25519_PUBLIC_KEY_LEN],
        }
    }

    /// Construct a public-key lookup request for `handle`.
    pub const fn new_public_key_request(handle: [u8; WRAPPED_ED25519_HANDLE_LEN]) -> Self {
        Self {
            status: CryptoStatus::Ok,
            handle,
            public_key: [0u8; ED25519_PUBLIC_KEY_LEN],
        }
    }

    /// Encode into `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn encode(&self, buf: &mut [u8]) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        buf[0] = self.status as u8;
        buf[1..4].fill(0);
        buf[4..64].copy_from_slice(&self.handle);
        buf[64..96].copy_from_slice(&self.public_key);
        Ok(())
    }

    /// Decode from `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn decode(buf: &[u8]) -> Result<Self, CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let status = CryptoStatus::try_from(buf[0]).map_err(|_| CryptoError::IoError)?;
        let mut handle = [0u8; WRAPPED_ED25519_HANDLE_LEN];
        let mut public_key = [0u8; ED25519_PUBLIC_KEY_LEN];
        handle.copy_from_slice(&buf[4..64]);
        public_key.copy_from_slice(&buf[64..96]);
        Ok(Self {
            status,
            handle,
            public_key,
        })
    }
}

/// Zero-copy single-page wire codec for [`CryptoOpcode::SignEcdsa256`],
/// [`CryptoOpcode::SignEcdsa384`], and (with `ed25519`) `SignEd25519`.
///
/// Layout (`2128` bytes total, fits in one 4 KiB Xous page):
/// - `[0]`: `status: u8`
/// - `[1]`: `handle_len: u8` (`60` for ES256/Ed25519 or `76` for ES384)
/// - `[2..4]`: `data_len: u16` (LE: request = message length `0..=2048`; reply = DER/raw sig len `0..=112`)
/// - `[4..80]`: `handle` bytes (`0..handle_len` valid)
/// - `[80..2128]`: `data` bytes (request = message; reply = DER ECDSA or 64 B Ed25519 signature)
pub struct SignWire;

impl SignWire {
    /// Fixed header + handle slot length (`4 + 76 = 80`).
    pub const DATA_OFFSET: usize = 4 + WRAPPED_ES384_HANDLE_LEN;

    /// Total wire length in bytes (`80 + 2048 = 2128`).
    pub const WIRE_LEN: usize = Self::DATA_OFFSET + MAX_SIGN_MSG_LEN;

    /// Encode a signing request directly into an IPC page buffer.
    pub fn encode_request(handle: &[u8], msg: &[u8], buf: &mut [u8]) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN
            || (handle.len() != WRAPPED_ES256_HANDLE_LEN
                && handle.len() != WRAPPED_ES384_HANDLE_LEN)
            || msg.len() > MAX_SIGN_MSG_LEN
        {
            return Err(CryptoError::InvalidArgument);
        }
        buf[0] = CryptoStatus::Ok as u8;
        buf[1] = handle.len() as u8;
        buf[2..4].copy_from_slice(&(msg.len() as u16).to_le_bytes());
        buf[4..4 + handle.len()].copy_from_slice(handle);
        buf[4 + handle.len()..Self::DATA_OFFSET].fill(0);
        buf[Self::DATA_OFFSET..Self::DATA_OFFSET + msg.len()].copy_from_slice(msg);
        buf[Self::DATA_OFFSET + msg.len()..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    /// Borrow `(handle, message)` from a signing request buffer without copying.
    pub fn decode_request(
        buf: &[u8],
        expected_handle_len: usize,
    ) -> Result<(&[u8], &[u8]), CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let handle_len = usize::from(buf[1]);
        let msg_len = usize::from(u16::from_le_bytes([buf[2], buf[3]]));
        if handle_len != expected_handle_len || msg_len > MAX_SIGN_MSG_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let handle = &buf[4..4 + handle_len];
        let msg = &buf[Self::DATA_OFFSET..Self::DATA_OFFSET + msg_len];
        Ok((handle, msg))
    }

    /// Encode a signing reply (either `Ok` with DER signature bytes, or an error status).
    pub fn encode_reply(status: CryptoStatus, sig: &[u8], buf: &mut [u8]) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN || sig.len() > MAX_DER_SIG_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        buf[0] = status as u8;
        buf[1] = 0;
        buf[2..4].copy_from_slice(&(sig.len() as u16).to_le_bytes());
        buf[4..Self::DATA_OFFSET].fill(0);
        buf[Self::DATA_OFFSET..Self::DATA_OFFSET + sig.len()].copy_from_slice(sig);
        buf[Self::DATA_OFFSET + sig.len()..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    /// Borrow the DER signature bytes from a signing reply buffer.
    pub fn decode_reply(buf: &[u8]) -> Result<&[u8], CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let status = CryptoStatus::try_from(buf[0]).map_err(|_| CryptoError::IoError)?;
        status.into_result()?;
        let sig_len = usize::from(u16::from_le_bytes([buf[2], buf[3]]));
        if sig_len == 0 || sig_len > MAX_DER_SIG_LEN {
            return Err(CryptoError::CryptoError);
        }
        Ok(&buf[Self::DATA_OFFSET..Self::DATA_OFFSET + sig_len])
    }
}

/// Zero-copy single-page wire codec for [`CryptoOpcode::Aes256CbcEncrypt`] and
/// [`CryptoOpcode::Aes256CbcDecrypt`].
///
/// Layout (`2100` bytes total, fits in one 4 KiB Xous page):
/// - `[0]`: `status: u8`
/// - `[1]`: reserved (`0`)
/// - `[2..4]`: `data_len: u16` (LE: multiple of 16, `0..=2048`)
/// - `[4..36]`: `key: [u8; 32]` (scrubbed to zeros by server on reply)
/// - `[36..52]`: `iv: [u8; 16]`
/// - `[52..2100]`: `data` bytes (transformed in place)
pub struct Aes256CbcWire;

impl Aes256CbcWire {
    /// Offset of the data payload (`4 + 32 + 16 = 52`).
    pub const DATA_OFFSET: usize = 4 + AES_KEY_LEN + AES_BLOCK_LEN;

    /// Total wire length in bytes (`52 + 2048 = 2100`).
    pub const WIRE_LEN: usize = Self::DATA_OFFSET + MAX_AES_DATA_LEN;

    /// Encode an AES-256-CBC request directly into an IPC page buffer.
    pub fn encode_request(
        key: &[u8; AES_KEY_LEN],
        iv: &[u8; AES_BLOCK_LEN],
        data: &[u8],
        buf: &mut [u8],
    ) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN
            || data.len() > MAX_AES_DATA_LEN
            || !data.len().is_multiple_of(AES_BLOCK_LEN)
        {
            return Err(CryptoError::InvalidArgument);
        }
        buf[0] = CryptoStatus::Ok as u8;
        buf[1] = 0;
        buf[2..4].copy_from_slice(&(data.len() as u16).to_le_bytes());
        buf[4..36].copy_from_slice(key);
        buf[36..52].copy_from_slice(iv);
        buf[Self::DATA_OFFSET..Self::DATA_OFFSET + data.len()].copy_from_slice(data);
        buf[Self::DATA_OFFSET + data.len()..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    /// Extract `(key, iv, data_len)` from a request buffer and validate alignment.
    pub fn decode_header(
        buf: &[u8],
    ) -> Result<([u8; AES_KEY_LEN], [u8; AES_BLOCK_LEN], usize), CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let data_len = usize::from(u16::from_le_bytes([buf[2], buf[3]]));
        if data_len > MAX_AES_DATA_LEN || !data_len.is_multiple_of(AES_BLOCK_LEN) {
            return Err(CryptoError::InvalidArgument);
        }
        let mut key = [0u8; AES_KEY_LEN];
        let mut iv = [0u8; AES_BLOCK_LEN];
        key.copy_from_slice(&buf[4..36]);
        iv.copy_from_slice(&buf[36..52]);
        Ok((key, iv, data_len))
    }

    /// Finalize an AES-256-CBC reply in place, scrubbing the key bytes from the shared page.
    pub fn finalize_reply(status: CryptoStatus, data_len: usize, buf: &mut [u8]) {
        if buf.len() < Self::WIRE_LEN {
            return;
        }
        buf[0] = status as u8;
        buf[1] = 0;
        buf[4..36].zeroize();
        if status != CryptoStatus::Ok {
            buf[2..4].fill(0);
            buf[Self::DATA_OFFSET..Self::WIRE_LEN].zeroize();
        } else {
            let clamped = data_len.min(MAX_AES_DATA_LEN);
            buf[2..4].copy_from_slice(&(clamped as u16).to_le_bytes());
            buf[Self::DATA_OFFSET + clamped..Self::WIRE_LEN].zeroize();
        }
    }

    /// Decode an AES-256-CBC reply directly into `out` (whose length must match `data_len`).
    pub fn decode_reply_into(buf: &[u8], out: &mut [u8]) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let status = CryptoStatus::try_from(buf[0]).map_err(|_| CryptoError::IoError)?;
        status.into_result()?;
        let data_len = usize::from(u16::from_le_bytes([buf[2], buf[3]]));
        if data_len != out.len() || data_len > MAX_AES_DATA_LEN {
            return Err(CryptoError::IoError);
        }
        out.copy_from_slice(&buf[Self::DATA_OFFSET..Self::DATA_OFFSET + data_len]);
        Ok(())
    }
}

/// Zero-copy single-page wire codec for [`CryptoOpcode::GetRandom`].
///
/// Layout (`1028` bytes total, fits in one 4 KiB Xous page):
/// - `[0]`: `status: u8`
/// - `[1]`: reserved (`0`)
/// - `[2..4]`: `len: u16` (LE: `0..=1024`)
/// - `[4..1028]`: random bytes
pub struct GetRandomWire;

impl GetRandomWire {
    /// Offset of random bytes payload (`4`).
    pub const DATA_OFFSET: usize = 4;

    /// Total wire length in bytes (`4 + 1024 = 1028`).
    pub const WIRE_LEN: usize = Self::DATA_OFFSET + MAX_RANDOM_LEN;

    /// Encode a `GetRandom(len)` request into `buf`.
    pub fn encode_request(len: usize, buf: &mut [u8]) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN || len > MAX_RANDOM_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        buf[0] = CryptoStatus::Ok as u8;
        buf[1] = 0;
        buf[2..4].copy_from_slice(&(len as u16).to_le_bytes());
        buf[Self::DATA_OFFSET..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    /// Decode the requested byte length from `buf`.
    pub fn decode_request(buf: &[u8]) -> Result<usize, CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let len = usize::from(u16::from_le_bytes([buf[2], buf[3]]));
        if len > MAX_RANDOM_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        Ok(len)
    }

    /// Copy the returned random bytes into `out` and scrub the shared page afterwards if mutable.
    pub fn decode_reply_into(buf: &mut [u8], out: &mut [u8]) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let status = CryptoStatus::try_from(buf[0]).map_err(|_| CryptoError::IoError)?;
        status.into_result()?;
        let len = usize::from(u16::from_le_bytes([buf[2], buf[3]]));
        if len != out.len() || len > MAX_RANDOM_LEN {
            return Err(CryptoError::IoError);
        }
        out.copy_from_slice(&buf[Self::DATA_OFFSET..Self::DATA_OFFSET + len]);
        buf[Self::DATA_OFFSET..Self::DATA_OFFSET + len].zeroize();
        Ok(())
    }
}

/// Zero-copy single-page wire codec for ML-DSA-44 and ML-DSA-65 key generation and
/// public-key derivation (`GenerateMlDsa44`, `MlDsa44PublicKey`, `GenerateMlDsa65`,
/// `MlDsa65PublicKey`).
///
/// Layout (`2,016` bytes total — fits comfortably in one 4 KiB Xous IPC page):
/// - `[0]`: `status: u8`
/// - `[1]`: reserved (`0`)
/// - `[2..4]`: `pk_len: u16` (LE: `1312` for ML-DSA-44, `1952` for ML-DSA-65)
/// - `[4..64]`: `handle: [u8; 60]` (wrapped 32-byte FIPS 204 seed)
/// - `[64..2016]`: `pk` bytes (`0..pk_len` valid)
#[cfg(feature = "ml-dsa")]
pub struct MlDsaKeyGenWire;

#[cfg(feature = "ml-dsa")]
impl MlDsaKeyGenWire {
    /// Offset of the encoded public key payload (`4 + 60 = 64`).
    pub const PK_OFFSET: usize = 4 + crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN;

    /// Maximum public key payload length supported on a single page (`1,952 B`, ML-DSA-65).
    pub const MAX_PK_LEN: usize = crate::pqc::ML_DSA_65.public_key_bytes;

    /// Total wire length in bytes (`64 + 1952 = 2016 <= 4096`).
    pub const WIRE_LEN: usize = Self::PK_OFFSET + Self::MAX_PK_LEN;

    /// Encode a key-generation request (all zeros).
    pub fn encode_generate_request(buf: &mut [u8]) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        buf[..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    /// Encode a public-key derivation request carrying a 60-byte wrapped seed handle.
    pub fn encode_public_key_request(
        handle: &[u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN],
        buf: &mut [u8],
    ) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        buf[0] = CryptoStatus::Ok as u8;
        buf[1] = 0;
        buf[2..4].fill(0);
        buf[4..Self::PK_OFFSET].copy_from_slice(handle);
        buf[Self::PK_OFFSET..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    /// Extract the 60-byte wrapped seed handle from a public-key derivation request.
    pub fn decode_public_key_request(
        buf: &[u8],
    ) -> Result<[u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN], CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let mut handle = [0u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN];
        handle.copy_from_slice(&buf[4..Self::PK_OFFSET]);
        Ok(handle)
    }

    /// Encode a keygen or public-key reply directly into `buf`.
    pub fn encode_reply(
        status: CryptoStatus,
        handle: &[u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN],
        pk: &[u8],
        buf: &mut [u8],
    ) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN || pk.len() > Self::MAX_PK_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        buf[0] = status as u8;
        buf[1] = 0;
        buf[2..4].copy_from_slice(&(pk.len() as u16).to_le_bytes());
        buf[4..Self::PK_OFFSET].copy_from_slice(handle);
        buf[Self::PK_OFFSET..Self::PK_OFFSET + pk.len()].copy_from_slice(pk);
        buf[Self::PK_OFFSET + pk.len()..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    /// Decode `(handle, pk_slice)` from a keygen or public-key reply, validating `expected_pk_len`.
    pub fn decode_reply(
        buf: &[u8],
        expected_pk_len: usize,
    ) -> Result<([u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN], &[u8]), CryptoError> {
        if buf.len() < Self::WIRE_LEN || expected_pk_len > Self::MAX_PK_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let status = CryptoStatus::try_from(buf[0]).map_err(|_| CryptoError::IoError)?;
        status.into_result()?;
        let pk_len = usize::from(u16::from_le_bytes([buf[2], buf[3]]));
        if pk_len != expected_pk_len {
            return Err(CryptoError::CryptoError);
        }
        let mut handle = [0u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN];
        handle.copy_from_slice(&buf[4..Self::PK_OFFSET]);
        Ok((handle, &buf[Self::PK_OFFSET..Self::PK_OFFSET + pk_len]))
    }
}

/// Zero-copy single-page wire codec for [`CryptoOpcode::SignMlDsa44`] and
/// [`CryptoOpcode::SignMlDsa65`].
///
/// Layout (`3,373` bytes total — fits in ONE 4 KiB Xous IPC page with 723 B spare;
/// ML-DSA-87 at `4,627 B` would require 2 pages or chunked transfer):
/// - `[0]`: `status: u8`
/// - `[1]`: `handle_len: u8` (`60`)
/// - `[2..4]`: `data_len: u16` (LE: request = `msg.len() <= 2048`; reply = `2420` or `3309`)
/// - `[4..64]`: `handle: [u8; 60]` (zeroed on reply)
/// - `[64..3373]`: `data` bytes (request = message; reply = encoded ML-DSA signature)
#[cfg(feature = "ml-dsa")]
pub struct MlDsaSignWire;

#[cfg(feature = "ml-dsa")]
impl MlDsaSignWire {
    /// Fixed header + wrapped seed handle slot length (`4 + 60 = 64`).
    pub const DATA_OFFSET: usize = 4 + crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN;

    /// Maximum single-page signature payload (`3,309 B`, ML-DSA-65).
    pub const MAX_SIG_LEN: usize = crate::pqc::ML_DSA_65.signature_bytes;

    /// Total wire length in bytes (`64 + 3309 = 3373 <= 4096`).
    pub const WIRE_LEN: usize = Self::DATA_OFFSET + Self::MAX_SIG_LEN;

    /// Encode an ML-DSA signing request directly into a single IPC page.
    pub fn encode_request(
        handle: &[u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN],
        msg: &[u8],
        buf: &mut [u8],
    ) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN || msg.len() > MAX_SIGN_MSG_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        buf[0] = CryptoStatus::Ok as u8;
        buf[1] = handle.len() as u8;
        buf[2..4].copy_from_slice(&(msg.len() as u16).to_le_bytes());
        buf[4..Self::DATA_OFFSET].copy_from_slice(handle);
        buf[Self::DATA_OFFSET..Self::DATA_OFFSET + msg.len()].copy_from_slice(msg);
        buf[Self::DATA_OFFSET + msg.len()..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    /// Borrow `(handle, message)` from an ML-DSA signing request buffer.
    pub fn decode_request(
        buf: &[u8],
    ) -> Result<([u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN], &[u8]), CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let handle_len = usize::from(buf[1]);
        let msg_len = usize::from(u16::from_le_bytes([buf[2], buf[3]]));
        if handle_len != crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN || msg_len > MAX_SIGN_MSG_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let mut handle = [0u8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN];
        handle.copy_from_slice(&buf[4..Self::DATA_OFFSET]);
        let msg = &buf[Self::DATA_OFFSET..Self::DATA_OFFSET + msg_len];
        Ok((handle, msg))
    }

    /// Encode an ML-DSA signing reply directly into `buf`.
    pub fn encode_reply(
        status: CryptoStatus,
        sig: &[u8],
        buf: &mut [u8],
    ) -> Result<(), CryptoError> {
        if buf.len() < Self::WIRE_LEN || sig.len() > Self::MAX_SIG_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        buf[0] = status as u8;
        buf[1] = 0;
        buf[2..4].copy_from_slice(&(sig.len() as u16).to_le_bytes());
        buf[4..Self::DATA_OFFSET].fill(0);
        buf[Self::DATA_OFFSET..Self::DATA_OFFSET + sig.len()].copy_from_slice(sig);
        buf[Self::DATA_OFFSET + sig.len()..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    /// Borrow the signature bytes from an ML-DSA signing reply buffer, verifying `expected_sig_len`.
    pub fn decode_reply(buf: &[u8], expected_sig_len: usize) -> Result<&[u8], CryptoError> {
        if buf.len() < Self::WIRE_LEN || expected_sig_len > Self::MAX_SIG_LEN {
            return Err(CryptoError::InvalidArgument);
        }
        let status = CryptoStatus::try_from(buf[0]).map_err(|_| CryptoError::IoError)?;
        status.into_result()?;
        let sig_len = usize::from(u16::from_le_bytes([buf[2], buf[3]]));
        if sig_len != expected_sig_len {
            return Err(CryptoError::CryptoError);
        }
        Ok(&buf[Self::DATA_OFFSET..Self::DATA_OFFSET + sig_len])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opcodes_and_statuses_roundtrip() {
        for raw in 0..=10 {
            let op = CryptoOpcode::try_from(raw).unwrap();
            assert_eq!(op as usize, raw);
        }

        for raw in 11..=16 {
            #[cfg(feature = "ml-dsa")]
            {
                let op = CryptoOpcode::try_from(raw).unwrap();
                assert_eq!(op as usize, raw);
            }
            #[cfg(not(feature = "ml-dsa"))]
            assert_eq!(CryptoOpcode::try_from(raw), Err(raw));
        }

        for raw in 17..=19 {
            #[cfg(feature = "ed25519")]
            {
                let op = CryptoOpcode::try_from(raw).unwrap();
                assert_eq!(op as usize, raw);
            }
            #[cfg(not(feature = "ed25519"))]
            assert_eq!(CryptoOpcode::try_from(raw), Err(raw));
        }

        assert_eq!(CryptoOpcode::try_from(20), Err(20));

        for raw in 0..=5 {
            let st = CryptoStatus::try_from(raw).unwrap();
            assert_eq!(st as u8, raw);
        }
        assert_eq!(CryptoStatus::try_from(6), Err(6));
    }

    #[test]
    fn all_wire_frames_fit_in_single_xous_page_and_roundtrip() {
        const {
            assert!(KeyGen256Wire::WIRE_LEN <= 4096);
            assert!(KeyGen384Wire::WIRE_LEN <= 4096);
            assert!(EcdhAgreeWire::WIRE_LEN <= 4096);
            assert!(SignWire::WIRE_LEN <= 4096);
            assert!(Aes256CbcWire::WIRE_LEN <= 4096);
            assert!(GetRandomWire::WIRE_LEN <= 4096);
        }

        // KeyGen256Wire
        let kg256 = KeyGen256Wire {
            status: CryptoStatus::Ok,
            handle: [0x11; WRAPPED_ES256_HANDLE_LEN],
            x: [0x22; P256_FIELD_LEN],
            y: [0x33; P256_FIELD_LEN],
        };
        let mut page = [0u8; 4096];
        kg256.encode(&mut page).unwrap();
        assert_eq!(KeyGen256Wire::decode(&page).unwrap(), kg256);

        // KeyGen384Wire
        let kg384 = KeyGen384Wire {
            status: CryptoStatus::Ok,
            handle: [0x44; WRAPPED_ES384_HANDLE_LEN],
            x: [0x55; P384_FIELD_LEN],
            y: [0x66; P384_FIELD_LEN],
        };
        kg384.encode(&mut page).unwrap();
        assert_eq!(KeyGen384Wire::decode(&page).unwrap(), kg384);

        // EcdhAgreeWire
        let agree = EcdhAgreeWire::new_request(
            [0x77; WRAPPED_ECDH_HANDLE_LEN],
            [0x88; P256_FIELD_LEN],
            [0x99; P256_FIELD_LEN],
        );
        agree.encode(&mut page).unwrap();
        assert_eq!(EcdhAgreeWire::decode(&page).unwrap(), agree);

        // SignWire request + reply
        let handle = [0xAA; WRAPPED_ES384_HANDLE_LEN];
        let msg = b"ctap2-auth-data-plus-client-data-hash";
        SignWire::encode_request(&handle, msg, &mut page).unwrap();
        let (dec_h, dec_m) = SignWire::decode_request(&page, WRAPPED_ES384_HANDLE_LEN).unwrap();
        assert_eq!(dec_h, &handle);
        assert_eq!(dec_m, msg);
        assert_eq!(
            SignWire::decode_request(&page, WRAPPED_ES256_HANDLE_LEN),
            Err(CryptoError::InvalidArgument)
        );
        let fake_sig = [0x30u8; 102];
        SignWire::encode_reply(CryptoStatus::Ok, &fake_sig, &mut page).unwrap();
        assert_eq!(SignWire::decode_reply(&page).unwrap(), &fake_sig);

        // Aes256CbcWire request + reply + key scrub
        let key = [0xCC; AES_KEY_LEN];
        let iv = [0xDD; AES_BLOCK_LEN];
        let pt = [0xEE; 48];
        Aes256CbcWire::encode_request(&key, &iv, &pt, &mut page).unwrap();
        let (dec_key, dec_iv, dec_len) = Aes256CbcWire::decode_header(&page).unwrap();
        assert_eq!(dec_key, key);
        assert_eq!(dec_iv, iv);
        assert_eq!(dec_len, 48);
        Aes256CbcWire::finalize_reply(CryptoStatus::Ok, 48, &mut page);
        assert_eq!(
            &page[4..36],
            &[0u8; AES_KEY_LEN],
            "AES key must be scrubbed on reply"
        );
        let mut out = [0u8; 48];
        Aes256CbcWire::decode_reply_into(&page, &mut out).unwrap();
        assert_eq!(out, pt);

        // Reject unaligned AES payload length
        assert_eq!(
            Aes256CbcWire::encode_request(&key, &iv, &[0u8; 17], &mut page),
            Err(CryptoError::InvalidArgument)
        );

        // GetRandomWire
        GetRandomWire::encode_request(64, &mut page).unwrap();
        assert_eq!(GetRandomWire::decode_request(&page).unwrap(), 64);
        page[GetRandomWire::DATA_OFFSET..GetRandomWire::DATA_OFFSET + 64].fill(0x5A);
        let mut rnd = [0u8; 64];
        GetRandomWire::decode_reply_into(&mut page, &mut rnd).unwrap();
        assert_eq!(rnd, [0x5A; 64]);
        assert_eq!(
            &page[GetRandomWire::DATA_OFFSET..GetRandomWire::DATA_OFFSET + 64],
            &[0u8; 64],
            "random staging page must be scrubbed after read"
        );

        #[cfg(feature = "ml-dsa")]
        {
            const {
                assert!(MlDsaKeyGenWire::WIRE_LEN == 2016);
                assert!(MlDsaKeyGenWire::WIRE_LEN <= 4096);
                assert!(MlDsaSignWire::WIRE_LEN == 3373);
                assert!(MlDsaSignWire::WIRE_LEN <= 4096);
            }

            let h = [0x3Cu8; crate::pqc::WRAPPED_ML_DSA_HANDLE_LEN];
            let fake_pk = [0x65u8; crate::pqc::ML_DSA_65.public_key_bytes];
            MlDsaKeyGenWire::encode_public_key_request(&h, &mut page).unwrap();
            assert_eq!(MlDsaKeyGenWire::decode_public_key_request(&page).unwrap(), h);
            MlDsaKeyGenWire::encode_reply(CryptoStatus::Ok, &h, &fake_pk, &mut page).unwrap();
            let (dec_h, dec_pk) =
                MlDsaKeyGenWire::decode_reply(&page, crate::pqc::ML_DSA_65.public_key_bytes)
                    .unwrap();
            assert_eq!(dec_h, h);
            assert_eq!(dec_pk, &fake_pk);

            let msg = b"ml-dsa-ctap2-authenticator-data-plus-client-data-hash";
            MlDsaSignWire::encode_request(&h, msg, &mut page).unwrap();
            let (dec_sh, dec_sm) = MlDsaSignWire::decode_request(&page).unwrap();
            assert_eq!(dec_sh, h);
            assert_eq!(dec_sm, msg);
            let fake_sig = [0x7Au8; crate::pqc::ML_DSA_65.signature_bytes];
            MlDsaSignWire::encode_reply(CryptoStatus::Ok, &fake_sig, &mut page).unwrap();
            let dec_sig =
                MlDsaSignWire::decode_reply(&page, crate::pqc::ML_DSA_65.signature_bytes).unwrap();
            assert_eq!(dec_sig, &fake_sig);
        }

        #[cfg(feature = "ed25519")]
        {
            const {
                assert!(Ed25519KeyGenWire::WIRE_LEN == 96);
                assert!(Ed25519KeyGenWire::WIRE_LEN <= 4096);
            }

            let kg_ed = Ed25519KeyGenWire {
                status: CryptoStatus::Ok,
                handle: [0xE1; WRAPPED_ED25519_HANDLE_LEN],
                public_key: [0xE2; ED25519_PUBLIC_KEY_LEN],
            };
            kg_ed.encode(&mut page).unwrap();
            assert_eq!(Ed25519KeyGenWire::decode(&page).unwrap(), kg_ed);

            let msg = b"openssh-ed25519-sk-authdata-plus-clientdatahash";
            SignWire::encode_request(&kg_ed.handle, msg, &mut page).unwrap();
            let (dec_h, dec_m) =
                SignWire::decode_request(&page, WRAPPED_ED25519_HANDLE_LEN).unwrap();
            assert_eq!(dec_h, &kg_ed.handle);
            assert_eq!(dec_m, msg);
            let fake_ed_sig = [0xEDu8; ED25519_SIG_LEN];
            SignWire::encode_reply(CryptoStatus::Ok, &fake_ed_sig, &mut page).unwrap();
            assert_eq!(SignWire::decode_reply(&page).unwrap(), &fake_ed_sig);
        }
    }
}
