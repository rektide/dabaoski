//! Post-quantum ML-DSA (NIST FIPS 204 / `draft-vitap-ml-dsa-webauthn` / RFC 9964)
//! sizing constants, CTAPHID/Xous IPC framing calculations, and opt-in (`ml-dsa`)
//! pure-Rust verification helpers.
//!
//! Kept here so storage budgets (`dabaoski-store`), CTAP message buffers (`dabaoski-env`),
//! and the isolated crypto vault (`dabaoski-crypto-svc`) share exact FIPS 204 sizes
//! while keeping the `ml-dsa` crate strictly opt-in (OFF by default).

use crate::api::WRAPPED_HANDLE_OVERHEAD;

/// FIPS 204 ML-DSA parameter set sizes (in bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MlDsaSizes {
    pub seed_bytes: usize,
    pub public_key_bytes: usize,
    pub expanded_secret_key_bytes: usize,
    pub signature_bytes: usize,
}

/// ML-DSA-44 (NIST Security Category 2, COSE alg `-48`).
pub const ML_DSA_44: MlDsaSizes = MlDsaSizes {
    seed_bytes: 32,
    public_key_bytes: 1312,
    expanded_secret_key_bytes: 2560,
    signature_bytes: 2420,
};

/// ML-DSA-65 (NIST Security Category 3, COSE alg `-49`).
pub const ML_DSA_65: MlDsaSizes = MlDsaSizes {
    seed_bytes: 32,
    public_key_bytes: 1952,
    expanded_secret_key_bytes: 4032,
    signature_bytes: 3309,
};

/// ML-DSA-87 (NIST Security Category 5, COSE alg `-50`).
pub const ML_DSA_87: MlDsaSizes = MlDsaSizes {
    seed_bytes: 32,
    public_key_bytes: 2592,
    expanded_secret_key_bytes: 4896,
    signature_bytes: 4627,
};

/// FIPS 204 ML-DSA root seed (`xi`) length in bytes across all parameter sets.
pub const ML_DSA_SEED_LEN: usize = 32;

/// ChaCha20-Poly1305 wrapped seed-only opaque handle length (`12 B nonce + 32 B seed + 16 B tag = 60 B`).
///
/// Identical in size to an ES256/ECDH wrapped handle, fitting trivially inside both
/// OpenSK's 1,023-byte `Persist` value limit and its 241-byte `CBOR_CREDENTIAL_ID_SIZE`.
pub const WRAPPED_ML_DSA_HANDLE_LEN: usize = ML_DSA_SEED_LEN + WRAPPED_HANDLE_OVERHEAD;

/// OpenSK's default `Persist` per-value maximum length (bytes).
pub const OPENSK_MAX_PERSIST_VALUE_BYTES: usize = 1023;

/// OpenSK's `CBOR_CREDENTIAL_ID_SIZE` maximum credential ID envelope (bytes).
pub const OPENSK_MAX_CREDENTIAL_ID_BYTES: usize = 241;

/// Single Xous IPC memory-message page size (bytes).
pub const XOUS_IPC_PAGE_BYTES: usize = 4096;

/// COSE Key Type `AKP` (Algorithm Key Pair) for ML-DSA per RFC 9964 / `draft-vitap-ml-dsa-webauthn`.
pub const COSE_KTY_AKP: i32 = 7;

/// COSE `AKP` public key parameter label (`pub`, byte string).
pub const COSE_AKP_PUB_LABEL: i32 = -1;

/// COSE `AKP` private key / seed parameter label (`priv`, byte string).
pub const COSE_AKP_PRIV_LABEL: i32 = -2;

/// Compute the number of 64-byte CTAPHID packets required to carry `payload_len` bytes.
/// Init packet carries up to 57 bytes; each continuation packet carries up to 59 bytes.
pub const fn ctaphid_packet_count(payload_len: usize) -> usize {
    if payload_len <= 57 {
        1
    } else {
        1 + (payload_len - 57).div_ceil(59)
    }
}

/// Compute the number of 4 KiB Xous IPC pages required to carry a wire frame of `wire_len` bytes.
pub const fn xous_ipc_page_count(wire_len: usize) -> usize {
    if wire_len == 0 {
        1
    } else {
        wire_len.div_ceil(XOUS_IPC_PAGE_BYTES)
    }
}

/// Verify a FIPS 204 ML-DSA-44 signature (`2,420 B`) against an encoded public key (`1,312 B`)
/// and message using an empty context string (`b""`, per `draft-vitap-ml-dsa-webauthn`).
#[cfg(any(feature = "ml-dsa", feature = "pqc-vault"))]
pub fn verify_ml_dsa44(
    public_key: &[u8; ML_DSA_44.public_key_bytes],
    msg: &[u8],
    signature: &[u8; ML_DSA_44.signature_bytes],
) -> bool {
    verify_ml_dsa44_with_context(public_key, msg, &[], signature)
}

/// Verify a FIPS 204 ML-DSA-44 signature (`2,420 B`) with an explicit FIPS 204 context string (`<= 255 B`).
#[cfg(any(feature = "ml-dsa", feature = "pqc-vault"))]
pub fn verify_ml_dsa44_with_context(
    public_key: &[u8; ML_DSA_44.public_key_bytes],
    msg: &[u8],
    ctx: &[u8],
    signature: &[u8; ML_DSA_44.signature_bytes],
) -> bool {
    let Ok(enc_pk) = ml_dsa::EncodedVerifyingKey::<ml_dsa::MlDsa44>::try_from(public_key.as_slice())
    else {
        return false;
    };
    let Ok(enc_sig) = ml_dsa::EncodedSignature::<ml_dsa::MlDsa44>::try_from(signature.as_slice())
    else {
        return false;
    };
    let Some(sig) = ml_dsa::Signature::<ml_dsa::MlDsa44>::decode(&enc_sig) else {
        return false;
    };
    let vk = ml_dsa::VerifyingKey::<ml_dsa::MlDsa44>::decode(&enc_pk);
    vk.verify_with_context(msg, ctx, &sig)
}

/// Verify a FIPS 204 ML-DSA-65 signature (`3,309 B`) against an encoded public key (`1,952 B`)
/// and message using an empty context string (`b""`, per `draft-vitap-ml-dsa-webauthn`).
#[cfg(any(feature = "ml-dsa", feature = "pqc-vault"))]
pub fn verify_ml_dsa65(
    public_key: &[u8; ML_DSA_65.public_key_bytes],
    msg: &[u8],
    signature: &[u8; ML_DSA_65.signature_bytes],
) -> bool {
    verify_ml_dsa65_with_context(public_key, msg, &[], signature)
}

/// Verify a FIPS 204 ML-DSA-65 signature (`3,309 B`) with an explicit FIPS 204 context string (`<= 255 B`).
#[cfg(any(feature = "ml-dsa", feature = "pqc-vault"))]
pub fn verify_ml_dsa65_with_context(
    public_key: &[u8; ML_DSA_65.public_key_bytes],
    msg: &[u8],
    ctx: &[u8],
    signature: &[u8; ML_DSA_65.signature_bytes],
) -> bool {
    let Ok(enc_pk) = ml_dsa::EncodedVerifyingKey::<ml_dsa::MlDsa65>::try_from(public_key.as_slice())
    else {
        return false;
    };
    let Ok(enc_sig) = ml_dsa::EncodedSignature::<ml_dsa::MlDsa65>::try_from(signature.as_slice())
    else {
        return false;
    };
    let Some(sig) = ml_dsa::Signature::<ml_dsa::MlDsa65>::decode(&enc_sig) else {
        return false;
    };
    let vk = ml_dsa::VerifyingKey::<ml_dsa::MlDsa65>::decode(&enc_pk);
    vk.verify_with_context(msg, ctx, &sig)
}

/// XousNames server registration string for the standalone `dabaoski-pqc-svc`
/// ML-DSA vault process (`max_conns = Some(1)`).
pub const SERVER_NAME_DABAOSKI_PQC: &str = "_baosk pqc vault_";

/// Xous IPC opcodes handled by `dabaoski-pqc-svc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum PqcOpcode {
    GenerateMlDsa44 = 1,
    SignMlDsa44 = 2,
    MlDsa44PublicKey = 3,
    GenerateMlDsa65 = 4,
    SignMlDsa65 = 5,
    MlDsa65PublicKey = 6,
}

impl TryFrom<usize> for PqcOpcode {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::GenerateMlDsa44),
            2 => Ok(Self::SignMlDsa44),
            3 => Ok(Self::MlDsa44PublicKey),
            4 => Ok(Self::GenerateMlDsa65),
            5 => Ok(Self::SignMlDsa65),
            6 => Ok(Self::MlDsa65PublicKey),
            other => Err(other),
        }
    }
}

/// Zero-dependency, zero-`rkyv` single-page wire codec for `dabaoski-pqc-svc`
/// key generation and public-key derivation (`2,016 B <= 4,096 B`).
pub struct PqcKeyGenWire;

impl PqcKeyGenWire {
    pub const PK_OFFSET: usize = 4 + WRAPPED_ML_DSA_HANDLE_LEN;
    pub const MAX_PK_LEN: usize = ML_DSA_65.public_key_bytes;
    pub const WIRE_LEN: usize = Self::PK_OFFSET + Self::MAX_PK_LEN;

    pub fn encode_generate_request(buf: &mut [u8]) -> Result<(), crate::api::CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(crate::api::CryptoError::InvalidArgument);
        }
        buf[..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    pub fn encode_public_key_request(
        handle: &[u8; WRAPPED_ML_DSA_HANDLE_LEN],
        buf: &mut [u8],
    ) -> Result<(), crate::api::CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(crate::api::CryptoError::InvalidArgument);
        }
        buf[0] = crate::api::CryptoStatus::Ok as u8;
        buf[1] = 0;
        buf[2..4].fill(0);
        buf[4..Self::PK_OFFSET].copy_from_slice(handle);
        buf[Self::PK_OFFSET..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    pub fn decode_public_key_request(
        buf: &[u8],
    ) -> Result<[u8; WRAPPED_ML_DSA_HANDLE_LEN], crate::api::CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(crate::api::CryptoError::InvalidArgument);
        }
        let mut handle = [0u8; WRAPPED_ML_DSA_HANDLE_LEN];
        handle.copy_from_slice(&buf[4..Self::PK_OFFSET]);
        Ok(handle)
    }

    pub fn encode_reply(
        status: crate::api::CryptoStatus,
        handle: &[u8; WRAPPED_ML_DSA_HANDLE_LEN],
        pk: &[u8],
        buf: &mut [u8],
    ) -> Result<(), crate::api::CryptoError> {
        if buf.len() < Self::WIRE_LEN || pk.len() > Self::MAX_PK_LEN {
            return Err(crate::api::CryptoError::InvalidArgument);
        }
        buf[0] = status as u8;
        buf[1] = 0;
        buf[2..4].copy_from_slice(&(pk.len() as u16).to_le_bytes());
        buf[4..Self::PK_OFFSET].copy_from_slice(handle);
        buf[Self::PK_OFFSET..Self::PK_OFFSET + pk.len()].copy_from_slice(pk);
        buf[Self::PK_OFFSET + pk.len()..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    pub fn decode_reply(
        buf: &[u8],
        expected_pk_len: usize,
    ) -> Result<([u8; WRAPPED_ML_DSA_HANDLE_LEN], &[u8]), crate::api::CryptoError> {
        if buf.len() < Self::WIRE_LEN || expected_pk_len > Self::MAX_PK_LEN {
            return Err(crate::api::CryptoError::InvalidArgument);
        }
        let status = crate::api::CryptoStatus::try_from(buf[0])
            .map_err(|_| crate::api::CryptoError::IoError)?;
        status.into_result()?;
        let pk_len = usize::from(u16::from_le_bytes([buf[2], buf[3]]));
        if pk_len != expected_pk_len {
            return Err(crate::api::CryptoError::CryptoError);
        }
        let mut handle = [0u8; WRAPPED_ML_DSA_HANDLE_LEN];
        handle.copy_from_slice(&buf[4..Self::PK_OFFSET]);
        Ok((handle, &buf[Self::PK_OFFSET..Self::PK_OFFSET + pk_len]))
    }
}

/// Zero-dependency, zero-`rkyv` single-page wire codec for `dabaoski-pqc-svc`
/// ML-DSA-44 and ML-DSA-65 signing (`3,373 B <= 4,096 B`).
pub struct PqcSignWire;

impl PqcSignWire {
    pub const DATA_OFFSET: usize = 4 + WRAPPED_ML_DSA_HANDLE_LEN;
    pub const MAX_SIG_LEN: usize = ML_DSA_65.signature_bytes;
    pub const WIRE_LEN: usize = Self::DATA_OFFSET + Self::MAX_SIG_LEN;

    pub fn encode_request(
        handle: &[u8; WRAPPED_ML_DSA_HANDLE_LEN],
        msg: &[u8],
        buf: &mut [u8],
    ) -> Result<(), crate::api::CryptoError> {
        if buf.len() < Self::WIRE_LEN || msg.len() > crate::api::MAX_SIGN_MSG_LEN {
            return Err(crate::api::CryptoError::InvalidArgument);
        }
        buf[0] = crate::api::CryptoStatus::Ok as u8;
        buf[1] = handle.len() as u8;
        buf[2..4].copy_from_slice(&(msg.len() as u16).to_le_bytes());
        buf[4..Self::DATA_OFFSET].copy_from_slice(handle);
        buf[Self::DATA_OFFSET..Self::DATA_OFFSET + msg.len()].copy_from_slice(msg);
        buf[Self::DATA_OFFSET + msg.len()..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    pub fn decode_request(
        buf: &[u8],
    ) -> Result<([u8; WRAPPED_ML_DSA_HANDLE_LEN], &[u8]), crate::api::CryptoError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(crate::api::CryptoError::InvalidArgument);
        }
        let handle_len = usize::from(buf[1]);
        let msg_len = usize::from(u16::from_le_bytes([buf[2], buf[3]]));
        if handle_len != WRAPPED_ML_DSA_HANDLE_LEN || msg_len > crate::api::MAX_SIGN_MSG_LEN {
            return Err(crate::api::CryptoError::InvalidArgument);
        }
        let mut handle = [0u8; WRAPPED_ML_DSA_HANDLE_LEN];
        handle.copy_from_slice(&buf[4..Self::DATA_OFFSET]);
        Ok((handle, &buf[Self::DATA_OFFSET..Self::DATA_OFFSET + msg_len]))
    }

    pub fn encode_reply(
        status: crate::api::CryptoStatus,
        sig: &[u8],
        buf: &mut [u8],
    ) -> Result<(), crate::api::CryptoError> {
        if buf.len() < Self::WIRE_LEN || sig.len() > Self::MAX_SIG_LEN {
            return Err(crate::api::CryptoError::InvalidArgument);
        }
        buf[0] = status as u8;
        buf[1] = 0;
        buf[2..4].copy_from_slice(&(sig.len() as u16).to_le_bytes());
        buf[4..Self::DATA_OFFSET].fill(0);
        buf[Self::DATA_OFFSET..Self::DATA_OFFSET + sig.len()].copy_from_slice(sig);
        buf[Self::DATA_OFFSET + sig.len()..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    pub fn decode_reply(
        buf: &[u8],
        expected_sig_len: usize,
    ) -> Result<&[u8], crate::api::CryptoError> {
        if buf.len() < Self::WIRE_LEN || expected_sig_len > Self::MAX_SIG_LEN {
            return Err(crate::api::CryptoError::InvalidArgument);
        }
        let status = crate::api::CryptoStatus::try_from(buf[0])
            .map_err(|_| crate::api::CryptoError::IoError)?;
        status.into_result()?;
        let sig_len = usize::from(u16::from_le_bytes([buf[2], buf[3]]));
        if sig_len != expected_sig_len {
            return Err(crate::api::CryptoError::CryptoError);
        }
        Ok(&buf[Self::DATA_OFFSET..Self::DATA_OFFSET + sig_len])
    }
}

/// 256-bit wrapping key dedicated to `dabaoski-pqc-svc` (domain `"baosk-pqc-v1"`).
#[cfg(feature = "pqc-vault")]
pub struct PqcWrappingKey {
    bytes: [u8; 32],
}

#[cfg(feature = "pqc-vault")]
impl PqcWrappingKey {
    pub const fn new(bytes: [u8; 32]) -> Self {
        Self { bytes }
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.bytes
    }
}

#[cfg(feature = "pqc-vault")]
impl zeroize::Zeroize for PqcWrappingKey {
    fn zeroize(&mut self) {
        self.bytes.zeroize();
    }
}

#[cfg(feature = "pqc-vault")]
impl Drop for PqcWrappingKey {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.zeroize();
    }
}

#[cfg(feature = "pqc-vault")]
impl core::fmt::Debug for PqcWrappingKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("PqcWrappingKey([REDACTED])")
    }
}

/// Standalone, isolated FIPS 204 ML-DSA-44 / ML-DSA-65 vault for `dabaoski-pqc-svc`.
///
/// Links **zero** `p256`, `p384`, `ecdsa`, `aes`, `sha2`, or `rkyv` crates so
/// experimental large-stack PQC signing runs in its own Xous PID and heap
/// without putting classical keys at risk.
#[cfg(feature = "pqc-vault")]
pub struct PqcVault<R> {
    cipher: chacha20poly1305::ChaCha20Poly1305,
    rng: R,
}

#[cfg(feature = "pqc-vault")]
mod pqc_vault_impl {
    use alloc::boxed::Box;
    use alloc::vec::Vec;
    use core::convert::Infallible;

    use chacha20poly1305::aead::inout::InOutBuf;
    use chacha20poly1305::{AeadInOut, ChaCha20Poly1305, Key, KeyInit, Nonce, Tag};
    use rand_core::{TryCryptoRng, TryRng};
    use zeroize::Zeroizing;

    use super::{
        ML_DSA_44, ML_DSA_65, ML_DSA_SEED_LEN, PqcKeyGenWire, PqcOpcode, PqcSignWire, PqcVault,
        PqcWrappingKey, WRAPPED_ML_DSA_HANDLE_LEN,
    };
    use crate::EntropySource;
    use crate::api::{CryptoError, CryptoStatus};

    const AAD_ML_DSA_44: &[u8] = b"baosk-pqc-v1:ml-dsa-44";
    const AAD_ML_DSA_65: &[u8] = b"baosk-pqc-v1:ml-dsa-65";
    const NONCE_LEN: usize = 12;
    const TAG_LEN: usize = 16;

    struct PqcRngAdapter<'a, R>(&'a mut R);

    impl<R: EntropySource> TryRng for PqcRngAdapter<'_, R> {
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

    impl<R: EntropySource> TryCryptoRng for PqcRngAdapter<'_, R> {}

    impl<R: EntropySource> PqcVault<R> {
        pub fn new(wrapping_key: &PqcWrappingKey, rng: R) -> Self {
            let cipher = ChaCha20Poly1305::new(&Key::from(*wrapping_key.as_bytes()));
            Self { cipher, rng }
        }

        fn wrap_seed(
            &mut self,
            aad: &[u8],
            seed: &[u8; ML_DSA_SEED_LEN],
        ) -> Result<[u8; WRAPPED_ML_DSA_HANDLE_LEN], CryptoError> {
            let mut nonce_bytes = [0u8; NONCE_LEN];
            self.rng.fill_random(&mut nonce_bytes);
            let mut ct = *seed;
            let nonce = Nonce::from(nonce_bytes);
            let tag = self
                .cipher
                .encrypt_inout_detached(&nonce, aad, InOutBuf::from(&mut ct[..]))
                .map_err(|_| CryptoError::CryptoError)?;
            let mut out = [0u8; WRAPPED_ML_DSA_HANDLE_LEN];
            out[..NONCE_LEN].copy_from_slice(&nonce_bytes);
            out[NONCE_LEN..NONCE_LEN + ML_DSA_SEED_LEN].copy_from_slice(&ct);
            out[NONCE_LEN + ML_DSA_SEED_LEN..NONCE_LEN + ML_DSA_SEED_LEN + TAG_LEN]
                .copy_from_slice(tag.as_slice());
            Ok(out)
        }

        fn unwrap_seed(
            &self,
            aad: &[u8],
            handle: &[u8; WRAPPED_ML_DSA_HANDLE_LEN],
        ) -> Result<Zeroizing<[u8; ML_DSA_SEED_LEN]>, CryptoError> {
            let mut nonce_bytes = [0u8; NONCE_LEN];
            nonce_bytes.copy_from_slice(&handle[..NONCE_LEN]);
            let nonce = Nonce::from(nonce_bytes);
            let mut pt = Zeroizing::new([0u8; ML_DSA_SEED_LEN]);
            pt.copy_from_slice(&handle[NONCE_LEN..NONCE_LEN + ML_DSA_SEED_LEN]);
            let mut tag_bytes = [0u8; TAG_LEN];
            tag_bytes.copy_from_slice(&handle[NONCE_LEN + ML_DSA_SEED_LEN..]);
            let tag = Tag::from(tag_bytes);
            self.cipher
                .decrypt_inout_detached(&nonce, aad, InOutBuf::from(&mut pt[..]), &tag)
                .map_err(|_| CryptoError::AuthFailed)?;
            Ok(pt)
        }

        #[inline(never)]
        fn generate_inner<P: ml_dsa::MlDsaParams, const PK_LEN: usize>(
            &mut self,
            aad: &[u8],
        ) -> Result<([u8; WRAPPED_ML_DSA_HANDLE_LEN], Box<[u8; PK_LEN]>), CryptoError> {
            let mut seed = Zeroizing::new([0u8; ML_DSA_SEED_LEN]);
            self.rng.fill_random(&mut *seed);
            let pk = derive_pk::<P, PK_LEN>(&seed)?;
            let handle = self.wrap_seed(aad, &seed)?;
            Ok((handle, pk))
        }

        #[inline(never)]
        fn public_key_inner<P: ml_dsa::MlDsaParams, const PK_LEN: usize>(
            &self,
            aad: &[u8],
            handle: &[u8; WRAPPED_ML_DSA_HANDLE_LEN],
        ) -> Result<Box<[u8; PK_LEN]>, CryptoError> {
            let seed = self.unwrap_seed(aad, handle)?;
            derive_pk::<P, PK_LEN>(&seed)
        }

        #[inline(never)]
        fn sign_inner<P: ml_dsa::MlDsaParams, const SIG_LEN: usize>(
            &mut self,
            aad: &[u8],
            handle: &[u8; WRAPPED_ML_DSA_HANDLE_LEN],
            msg: &[u8],
        ) -> Result<Box<[u8; SIG_LEN]>, CryptoError> {
            let seed = self.unwrap_seed(aad, handle)?;
            let sk = expand_seed::<P>(&seed);
            let mut adapter = PqcRngAdapter(&mut self.rng);
            sign_randomized::<P, _, SIG_LEN>(&sk, msg, &mut adapter)
        }

        pub fn generate_ml_dsa44(
            &mut self,
        ) -> Result<
            (
                [u8; WRAPPED_ML_DSA_HANDLE_LEN],
                Box<[u8; ML_DSA_44.public_key_bytes]>,
            ),
            CryptoError,
        > {
            self.generate_inner::<ml_dsa::MlDsa44, { ML_DSA_44.public_key_bytes }>(AAD_ML_DSA_44)
        }

        pub fn ml_dsa44_public_key(
            &self,
            handle: &[u8; WRAPPED_ML_DSA_HANDLE_LEN],
        ) -> Result<Box<[u8; ML_DSA_44.public_key_bytes]>, CryptoError> {
            self.public_key_inner::<ml_dsa::MlDsa44, { ML_DSA_44.public_key_bytes }>(
                AAD_ML_DSA_44,
                handle,
            )
        }

        pub fn sign_ml_dsa44(
            &mut self,
            handle: &[u8; WRAPPED_ML_DSA_HANDLE_LEN],
            msg: &[u8],
        ) -> Result<Box<[u8; ML_DSA_44.signature_bytes]>, CryptoError> {
            self.sign_inner::<ml_dsa::MlDsa44, { ML_DSA_44.signature_bytes }>(
                AAD_ML_DSA_44,
                handle,
                msg,
            )
        }

        pub fn generate_ml_dsa65(
            &mut self,
        ) -> Result<
            (
                [u8; WRAPPED_ML_DSA_HANDLE_LEN],
                Box<[u8; ML_DSA_65.public_key_bytes]>,
            ),
            CryptoError,
        > {
            self.generate_inner::<ml_dsa::MlDsa65, { ML_DSA_65.public_key_bytes }>(AAD_ML_DSA_65)
        }

        pub fn ml_dsa65_public_key(
            &self,
            handle: &[u8; WRAPPED_ML_DSA_HANDLE_LEN],
        ) -> Result<Box<[u8; ML_DSA_65.public_key_bytes]>, CryptoError> {
            self.public_key_inner::<ml_dsa::MlDsa65, { ML_DSA_65.public_key_bytes }>(
                AAD_ML_DSA_65,
                handle,
            )
        }

        pub fn sign_ml_dsa65(
            &mut self,
            handle: &[u8; WRAPPED_ML_DSA_HANDLE_LEN],
            msg: &[u8],
        ) -> Result<Box<[u8; ML_DSA_65.signature_bytes]>, CryptoError> {
            self.sign_inner::<ml_dsa::MlDsa65, { ML_DSA_65.signature_bytes }>(
                AAD_ML_DSA_65,
                handle,
                msg,
            )
        }

        /// Dispatch a single-page (`4,096 B`) zero-`rkyv` IPC buffer in place.
        pub fn dispatch_page(&mut self, opcode: PqcOpcode, page: &mut [u8]) {
            match opcode {
                PqcOpcode::GenerateMlDsa44 => match self.generate_ml_dsa44() {
                    Ok((handle, pk)) => {
                        let _ = PqcKeyGenWire::encode_reply(CryptoStatus::Ok, &handle, &*pk, page);
                    }
                    Err(err) => {
                        let _ = PqcKeyGenWire::encode_reply(
                            CryptoStatus::from(err),
                            &[0u8; WRAPPED_ML_DSA_HANDLE_LEN],
                            &[],
                            page,
                        );
                    }
                },
                PqcOpcode::MlDsa44PublicKey => {
                    let res = PqcKeyGenWire::decode_public_key_request(page)
                        .and_then(|h| self.ml_dsa44_public_key(&h).map(|pk| (h, pk)));
                    match res {
                        Ok((h, pk)) => {
                            let _ = PqcKeyGenWire::encode_reply(CryptoStatus::Ok, &h, &*pk, page);
                        }
                        Err(err) => {
                            let _ = PqcKeyGenWire::encode_reply(
                                CryptoStatus::from(err),
                                &[0u8; WRAPPED_ML_DSA_HANDLE_LEN],
                                &[],
                                page,
                            );
                        }
                    }
                }
                PqcOpcode::SignMlDsa44 => {
                    let res = PqcSignWire::decode_request(page).and_then(|(h, msg)| {
                        let msg_copy = msg.to_vec();
                        self.sign_ml_dsa44(&h, &msg_copy)
                    });
                    match res {
                        Ok(sig) => {
                            let _ = PqcSignWire::encode_reply(CryptoStatus::Ok, &*sig, page);
                        }
                        Err(err) => {
                            let _ = PqcSignWire::encode_reply(CryptoStatus::from(err), &[], page);
                        }
                    }
                }
                PqcOpcode::GenerateMlDsa65 => match self.generate_ml_dsa65() {
                    Ok((handle, pk)) => {
                        let _ = PqcKeyGenWire::encode_reply(CryptoStatus::Ok, &handle, &*pk, page);
                    }
                    Err(err) => {
                        let _ = PqcKeyGenWire::encode_reply(
                            CryptoStatus::from(err),
                            &[0u8; WRAPPED_ML_DSA_HANDLE_LEN],
                            &[],
                            page,
                        );
                    }
                },
                PqcOpcode::MlDsa65PublicKey => {
                    let res = PqcKeyGenWire::decode_public_key_request(page)
                        .and_then(|h| self.ml_dsa65_public_key(&h).map(|pk| (h, pk)));
                    match res {
                        Ok((h, pk)) => {
                            let _ = PqcKeyGenWire::encode_reply(CryptoStatus::Ok, &h, &*pk, page);
                        }
                        Err(err) => {
                            let _ = PqcKeyGenWire::encode_reply(
                                CryptoStatus::from(err),
                                &[0u8; WRAPPED_ML_DSA_HANDLE_LEN],
                                &[],
                                page,
                            );
                        }
                    }
                }
                PqcOpcode::SignMlDsa65 => {
                    let res = PqcSignWire::decode_request(page).and_then(|(h, msg)| {
                        let msg_copy = msg.to_vec();
                        self.sign_ml_dsa65(&h, &msg_copy)
                    });
                    match res {
                        Ok(sig) => {
                            let _ = PqcSignWire::encode_reply(CryptoStatus::Ok, &*sig, page);
                        }
                        Err(err) => {
                            let _ = PqcSignWire::encode_reply(CryptoStatus::from(err), &[], page);
                        }
                    }
                }
            }
        }
    }

    #[inline(never)]
    fn expand_seed<P: ml_dsa::MlDsaParams>(seed: &[u8; ML_DSA_SEED_LEN]) -> ml_dsa::SigningKey<P> {
        ml_dsa::SigningKey::<P>::from_seed(seed.into())
    }

    #[inline(never)]
    fn derive_pk<P: ml_dsa::MlDsaParams, const PK_LEN: usize>(
        seed: &[u8; ML_DSA_SEED_LEN],
    ) -> Result<Box<[u8; PK_LEN]>, CryptoError> {
        let sk = expand_seed::<P>(seed);
        let vk: &ml_dsa::VerifyingKey<P> = sk.as_ref();
        box_array::<PK_LEN>(vk.encode().as_slice())
    }

    #[inline(never)]
    fn sign_randomized<P: ml_dsa::MlDsaParams, R: TryCryptoRng, const SIG_LEN: usize>(
        sk: &ml_dsa::SigningKey<P>,
        msg: &[u8],
        rng: &mut R,
    ) -> Result<Box<[u8; SIG_LEN]>, CryptoError> {
        let sig = sk
            .expanded_key()
            .sign_randomized(msg, &[], rng)
            .map_err(|_| CryptoError::CryptoError)?;
        box_array::<SIG_LEN>(sig.encode().as_slice())
    }

    fn box_array<const N: usize>(slice: &[u8]) -> Result<Box<[u8; N]>, CryptoError> {
        if slice.len() != N {
            return Err(CryptoError::CryptoError);
        }
        let mut vec = Vec::with_capacity(N);
        vec.extend_from_slice(slice);
        vec.into_boxed_slice()
            .try_into()
            .map_err(|_| CryptoError::CryptoError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pqc_opcodes_and_wire_roundtrip() {
        for raw in 1..=6 {
            assert_eq!(PqcOpcode::try_from(raw).unwrap() as usize, raw);
        }
        assert_eq!(PqcOpcode::try_from(0), Err(0));
        assert_eq!(PqcOpcode::try_from(7), Err(7));

        let mut page = [0u8; XOUS_IPC_PAGE_BYTES];
        let h = [0xA5u8; WRAPPED_ML_DSA_HANDLE_LEN];
        let pk = [0x33u8; ML_DSA_44.public_key_bytes];
        PqcKeyGenWire::encode_public_key_request(&h, &mut page).unwrap();
        assert_eq!(PqcKeyGenWire::decode_public_key_request(&page).unwrap(), h);
        PqcKeyGenWire::encode_reply(crate::api::CryptoStatus::Ok, &h, &pk, &mut page).unwrap();
        let (rh, rpk) = PqcKeyGenWire::decode_reply(&page, ML_DSA_44.public_key_bytes).unwrap();
        assert_eq!(rh, h);
        assert_eq!(rpk, &pk[..]);

        let msg = b"isolated-pqc-vault-test";
        let sig = [0x77u8; ML_DSA_65.signature_bytes];
        PqcSignWire::encode_request(&h, msg, &mut page).unwrap();
        let (sh, smsg) = PqcSignWire::decode_request(&page).unwrap();
        assert_eq!(sh, h);
        assert_eq!(smsg, msg);
        PqcSignWire::encode_reply(crate::api::CryptoStatus::Ok, &sig, &mut page).unwrap();
        assert_eq!(
            PqcSignWire::decode_reply(&page, ML_DSA_65.signature_bytes).unwrap(),
            &sig[..]
        );
    }

    #[cfg(feature = "pqc-vault")]
    #[test]
    fn pqc_vault_standalone_dispatch_and_aad_isolation() {
        let mut vault = PqcVault::new(
            &PqcWrappingKey::new([0x5Au8; 32]),
            crate::TestEntropy::new(0x1337_BEEF),
        );
        let mut page = [0u8; XOUS_IPC_PAGE_BYTES];

        // ML-DSA-44 keygen -> pubkey -> sign -> verify
        PqcKeyGenWire::encode_generate_request(&mut page).unwrap();
        vault.dispatch_page(PqcOpcode::GenerateMlDsa44, &mut page);
        let (h44, pk44_slice) =
            PqcKeyGenWire::decode_reply(&page, ML_DSA_44.public_key_bytes).unwrap();
        let pk44: [u8; ML_DSA_44.public_key_bytes] = pk44_slice.try_into().unwrap();

        let msg = b"pqc-svc-standalone-ml-dsa-roundtrip";
        PqcSignWire::encode_request(&h44, msg, &mut page).unwrap();
        vault.dispatch_page(PqcOpcode::SignMlDsa44, &mut page);
        let sig44_slice = PqcSignWire::decode_reply(&page, ML_DSA_44.signature_bytes).unwrap();
        let sig44: [u8; ML_DSA_44.signature_bytes] = sig44_slice.try_into().unwrap();
        assert!(verify_ml_dsa44(&pk44, msg, &sig44));

        // Cross-algorithm AAD rejection: ML-DSA-44 handle must fail under ML-DSA-65!
        PqcSignWire::encode_request(&h44, msg, &mut page).unwrap();
        vault.dispatch_page(PqcOpcode::SignMlDsa65, &mut page);
        assert_eq!(
            PqcSignWire::decode_reply(&page, ML_DSA_65.signature_bytes),
            Err(crate::api::CryptoError::AuthFailed)
        );
    }

    #[test]
    fn seed_storage_fits_opensk_persist_limit() {
        const {
            assert!(ML_DSA_44.seed_bytes <= OPENSK_MAX_PERSIST_VALUE_BYTES);
            assert!(ML_DSA_65.seed_bytes <= OPENSK_MAX_PERSIST_VALUE_BYTES);
            assert!(ML_DSA_87.seed_bytes <= OPENSK_MAX_PERSIST_VALUE_BYTES);
            // ChaCha20-Poly1305 wrapped seed handle is exactly 60 B (fits both Persist and 241 B cred ID).
            assert!(WRAPPED_ML_DSA_HANDLE_LEN == 60);
            assert!(WRAPPED_ML_DSA_HANDLE_LEN <= OPENSK_MAX_CREDENTIAL_ID_BYTES);
            assert!(WRAPPED_ML_DSA_HANDLE_LEN <= OPENSK_MAX_PERSIST_VALUE_BYTES);
            // Raw public keys exceed 1023 B — confirming seed-only persistence is required.
            assert!(ML_DSA_44.public_key_bytes > OPENSK_MAX_PERSIST_VALUE_BYTES);
        }
    }

    #[test]
    fn ctaphid_and_xous_ipc_framing_math() {
        // 2420-byte ML-DSA-44 signature alone needs 42 CTAPHID packets.
        assert_eq!(ctaphid_packet_count(ML_DSA_44.signature_bytes), 42);
        // 3309-byte ML-DSA-65 signature alone needs 57 CTAPHID packets.
        assert_eq!(ctaphid_packet_count(ML_DSA_65.signature_bytes), 57);
        // 4627-byte ML-DSA-87 signature alone needs 79 CTAPHID packets.
        assert_eq!(ctaphid_packet_count(ML_DSA_87.signature_bytes), 79);

        // Xous IPC 4 KiB page counts (4 B status/len header + 60 B handle + payload):
        assert_eq!(
            xous_ipc_page_count(4 + WRAPPED_ML_DSA_HANDLE_LEN + ML_DSA_44.public_key_bytes),
            1
        );
        assert_eq!(
            xous_ipc_page_count(4 + WRAPPED_ML_DSA_HANDLE_LEN + ML_DSA_65.public_key_bytes),
            1
        );
        assert_eq!(
            xous_ipc_page_count(4 + WRAPPED_ML_DSA_HANDLE_LEN + ML_DSA_44.signature_bytes),
            1
        );
        assert_eq!(
            xous_ipc_page_count(4 + WRAPPED_ML_DSA_HANDLE_LEN + ML_DSA_65.signature_bytes),
            1
        );
        // ML-DSA-87 signatures (4,627 B) spill into 2 Xous pages.
        assert_eq!(
            xous_ipc_page_count(4 + WRAPPED_ML_DSA_HANDLE_LEN + ML_DSA_87.signature_bytes),
            2
        );
    }
}
