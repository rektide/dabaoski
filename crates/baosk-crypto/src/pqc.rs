//! Post-quantum ML-DSA (NIST FIPS 204 / `draft-vitap-ml-dsa-webauthn`)
//! sizing constants and CTAPHID framing calculations.
//!
//! Kept here so storage budgets (`baosk-store`) and CTAP message buffers
//! (`baosk-env`) can plan for future ML-DSA credentials without requiring
//! PQC crates during initial ES256/ES384 bring-up.

/// FIPS 204 ML-DSA parameter set sizes (in bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MlDsaSizes {
    pub seed_bytes: usize,
    pub public_key_bytes: usize,
    pub expanded_secret_key_bytes: usize,
    pub signature_bytes: usize,
}

/// ML-DSA-44 (NIST Security Category 2).
pub const ML_DSA_44: MlDsaSizes = MlDsaSizes {
    seed_bytes: 32,
    public_key_bytes: 1312,
    expanded_secret_key_bytes: 2560,
    signature_bytes: 2420,
};

/// ML-DSA-65 (NIST Security Category 3).
pub const ML_DSA_65: MlDsaSizes = MlDsaSizes {
    seed_bytes: 32,
    public_key_bytes: 1952,
    expanded_secret_key_bytes: 4032,
    signature_bytes: 3309,
};

/// ML-DSA-87 (NIST Security Category 5).
pub const ML_DSA_87: MlDsaSizes = MlDsaSizes {
    seed_bytes: 32,
    public_key_bytes: 2592,
    expanded_secret_key_bytes: 4896,
    signature_bytes: 4627,
};

/// OpenSK's default `Persist` per-value maximum length (bytes).
pub const OPENSK_MAX_PERSIST_VALUE_BYTES: usize = 1023;

/// Compute the number of 64-byte CTAPHID packets required to carry `payload_len` bytes.
/// Init packet carries up to 57 bytes; each continuation packet carries up to 59 bytes.
pub const fn ctaphid_packet_count(payload_len: usize) -> usize {
    if payload_len <= 57 {
        1
    } else {
        1 + (payload_len - 57).div_ceil(59)
    }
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
            // Raw public keys exceed 1023 B — confirming seed-only persistence is required.
            assert!(ML_DSA_44.public_key_bytes > OPENSK_MAX_PERSIST_VALUE_BYTES);
        }
    }

    #[test]
    fn ctaphid_packet_math_for_mldsa44_sig() {
        // 2420-byte ML-DSA-44 signature alone needs 42 CTAPHID packets.
        assert_eq!(ctaphid_packet_count(ML_DSA_44.signature_bytes), 42);
    }
}
