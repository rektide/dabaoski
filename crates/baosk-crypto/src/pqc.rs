//! Post-quantum ML-DSA (NIST FIPS 204 / `draft-vitap-ml-dsa-webauthn` / RFC 9964)
//! sizing constants, CTAPHID/Xous IPC framing calculations, and opt-in (`ml-dsa`)
//! pure-Rust verification helpers.
//!
//! Kept here so storage budgets (`baosk-store`), CTAP message buffers (`baosk-env`),
//! and the isolated crypto vault (`baosk-crypto-svc`) share exact FIPS 204 sizes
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
#[cfg(feature = "ml-dsa")]
pub fn verify_ml_dsa44(
    public_key: &[u8; ML_DSA_44.public_key_bytes],
    msg: &[u8],
    signature: &[u8; ML_DSA_44.signature_bytes],
) -> bool {
    verify_ml_dsa44_with_context(public_key, msg, &[], signature)
}

/// Verify a FIPS 204 ML-DSA-44 signature (`2,420 B`) with an explicit FIPS 204 context string (`<= 255 B`).
#[cfg(feature = "ml-dsa")]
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
#[cfg(feature = "ml-dsa")]
pub fn verify_ml_dsa65(
    public_key: &[u8; ML_DSA_65.public_key_bytes],
    msg: &[u8],
    signature: &[u8; ML_DSA_65.signature_bytes],
) -> bool {
    verify_ml_dsa65_with_context(public_key, msg, &[], signature)
}

/// Verify a FIPS 204 ML-DSA-65 signature (`3,309 B`) with an explicit FIPS 204 context string (`<= 255 B`).
#[cfg(feature = "ml-dsa")]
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

#[cfg(test)]
mod tests {
    use super::*;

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
