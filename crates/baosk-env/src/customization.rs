//! Authenticator customization & policy parameters for Dabao.
//!
//! Implements [`opensk::api::customization::Customization`] while upholding every
//! invariant documented in OpenSK's `libraries/opensk/src/api/customization.rs`.

use alloc::string::String;
use alloc::vec::Vec;
use opensk::api::customization::Customization;
use opensk::api::persist::keys as persist_keys;
use opensk::ctap::data_formats::{CredentialProtectionPolicy, EnterpriseAttestationMode};

/// Plaintext byte capacity of each OpenSK `LARGE_BLOB_SHARDS` key (`2000..2004`)
/// under `baosk-store::EncryptedPersist` (`1023 B wasefire-store cap - 28 B ChaCha20-Poly1305 AEAD = 995 B`).
pub const LARGE_BLOB_SHARD_PLAINTEXT_LEN: usize = 995;

/// Default opt-in CTAP 2.1 `largeBlobs` array budget when `large-blobs` / `large-blobs-2k`
/// is enabled (2048 B = 3 encrypted shards: `995 + 995 + 58` B).
pub const LARGE_BLOB_2K_MAX_SIZE: usize = 2048;

/// Maximum CTAP 2.1 `largeBlobs` array budget when `large-blobs-4k` is enabled:
/// `4 * 995 = 3,980` B across OpenSK's 4 `LARGE_BLOB_SHARDS` keys (`2000..2004`),
/// guaranteeing every encrypted shard stays at or below `wasefire-store`'s `1023`-byte cap.
pub const LARGE_BLOB_4K_MAX_SIZE: usize =
    LARGE_BLOB_SHARD_PLAINTEXT_LEN * (persist_keys::LARGE_BLOB_SHARDS.end - persist_keys::LARGE_BLOB_SHARDS.start);

/// Minimum non-zero `maxSerializedLargeBlobArray` mandated by CTAP 2.1 Section 6.4.
pub const LARGE_BLOB_MIN_ENABLED_SIZE: usize = 1024;

/// Policy extension exposing the configured `largeBlobs` array byte cap (`0` = disabled)
/// so [`crate::poll_hid_once`] can keep `authenticatorGetInfo` aligned with `baosk`'s
/// opt-in `large-blobs` feature flags.
pub trait LargeBlobPolicy {
    fn max_large_blob_array_size(&self) -> usize;
}

/// Configuration values advertised by `baosk` in CTAP2 `authenticatorGetInfo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BaoskCustomization {
    /// Authenticator Attestation GUID (16 bytes). Replace with a unique generated UUIDv4.
    pub aaguid: [u8; 16],
    /// Maximum discoverable (resident) credentials stored in RRAM.
    /// Sized conservatively for Dabao's 44 KiB reserved app-slot partition
    /// (`32` by default; `64` with `rk-budget-64`; `128` with `rk-budget-128`).
    pub max_supported_resident_keys: usize,
    /// Maximum CTAP2 CBOR message size in bytes (must be in `1024..=7609`).
    /// 2048 B suffices for ES256/ES384; raise to >= 4096 B when adding ML-DSA.
    pub max_msg_size: usize,
    /// Maximum serialized large-blob array length (0 disables largeBlobs to save RRAM).
    pub max_large_blob_array_size: usize,
    /// Initial minimum PIN length in Unicode code points (must be in `4..=63`).
    /// (`4` by default; `6` with `min-pin-6`).
    pub default_min_pin_length: u8,
    /// Whether PIN/UV Auth Protocol v1 is allowed alongside v2.
    /// (`true` by default; `false` with `strict-pin-v2`).
    pub allows_pin_protocol_v1: bool,
    /// Whether `alwaysUv` is enforced unconditionally.
    /// (`false` by default; `true` with `enforce-always-uv`).
    pub enforce_always_uv: bool,
    /// Default `credProtect` policy applied to newly created credentials when the RP
    /// does not request a higher level.
    /// (`None` / level 1 by default; `Some(UserVerificationRequired)` with `cred-protect-strict`).
    pub default_cred_protect: Option<CredentialProtectionPolicy>,
}

impl BaoskCustomization {
    /// Conservative defaults tailored to Dabao's 44 KiB RRAM budget and modern CTAP2.1,
    /// honoring any enabled compile-time policy Cargo features (`strict-pin-v2`,
    /// `enforce-always-uv`, `min-pin-6`, `cred-protect-strict`, `rk-budget-64`,
    /// `rk-budget-128`).
    pub const fn dabao_default() -> Self {
        let max_supported_resident_keys = if cfg!(feature = "rk-budget-128") {
            128
        } else if cfg!(feature = "rk-budget-64") {
            64
        } else {
            32
        };

        let default_min_pin_length = if cfg!(feature = "min-pin-6") { 6 } else { 4 };

        let default_cred_protect = if cfg!(feature = "cred-protect-strict") {
            Some(CredentialProtectionPolicy::UserVerificationRequired)
        } else {
            None
        };

        let max_large_blob_array_size = if cfg!(feature = "large-blobs-4k") {
            LARGE_BLOB_4K_MAX_SIZE
        } else if cfg!(feature = "large-blobs-2k") {
            LARGE_BLOB_2K_MAX_SIZE
        } else {
            0
        };

        Self {
            // Development placeholder AAGUID — replace before production!
            aaguid: [
                0xBA, 0x05, 0xCA, 0xFE, 0x00, 0x01, 0x40, 0x00,
                0x80, 0x00, 0xDA, 0xBA, 0x00, 0x00, 0x00, 0x01,
            ],
            max_supported_resident_keys,
            max_msg_size: 2048,
            max_large_blob_array_size,
            default_min_pin_length,
            allows_pin_protocol_v1: !cfg!(feature = "strict-pin-v2"),
            enforce_always_uv: cfg!(feature = "enforce-always-uv"),
            default_cred_protect,
        }
    }

    /// Validate all OpenSK `Customization` invariants (`libraries/opensk/src/api/customization.rs`)
    /// plus `baosk`'s encrypted 4-shard `largeBlobs` budget (`0` or `1024..=3980`).
    pub const fn is_valid(&self) -> bool {
        self.default_min_pin_length >= 4
            && self.default_min_pin_length <= 63
            && self.max_msg_size >= 1024
            && self.max_msg_size <= 7609
            && self.max_supported_resident_keys <= 300
            && (self.max_large_blob_array_size == 0
                || (self.max_large_blob_array_size >= LARGE_BLOB_MIN_ENABLED_SIZE
                    && self.max_large_blob_array_size <= LARGE_BLOB_4K_MAX_SIZE))
    }

    /// Runtime invariant check covering every method on [`Customization`], mirroring
    /// OpenSK's `opensk::api::customization::is_valid`.
    pub fn check_invariants(&self) -> bool {
        if !self.is_valid() {
            return false;
        }
        if self.max_pin_retries() > 8 {
            return false;
        }
        if !(32..=64).contains(&self.max_cred_blob_length()) {
            return false;
        }
        if let Some(count) = self.max_credential_count_in_list()
            && count < 1
        {
            return false;
        }
        if self.max_rp_ids_length() == 0 && self.default_min_pin_length_rp_ids().is_empty() {
            return false;
        }
        if self.use_batch_attestation() && self.enterprise_attestation_mode().is_some() {
            return false;
        }
        true
    }
}

impl Default for BaoskCustomization {
    fn default() -> Self {
        Self::dabao_default()
    }
}

impl LargeBlobPolicy for BaoskCustomization {
    fn max_large_blob_array_size(&self) -> usize {
        self.max_large_blob_array_size
    }
}

impl Customization for BaoskCustomization {
    fn allows_pin_protocol_v1(&self) -> bool {
        self.allows_pin_protocol_v1
    }

    fn default_cred_protect(&self) -> Option<CredentialProtectionPolicy> {
        self.default_cred_protect
    }

    fn default_min_pin_length(&self) -> u8 {
        self.default_min_pin_length
    }

    fn default_min_pin_length_rp_ids(&self) -> Vec<String> {
        Vec::new()
    }

    fn enforce_always_uv(&self) -> bool {
        self.enforce_always_uv
    }

    fn enterprise_attestation_mode(&self) -> Option<EnterpriseAttestationMode> {
        None
    }

    fn is_enterprise_rp_id(&self, _rp_id: &str) -> bool {
        false
    }

    fn max_msg_size(&self) -> usize {
        self.max_msg_size
    }

    fn max_pin_retries(&self) -> u8 {
        8
    }

    fn use_batch_attestation(&self) -> bool {
        false
    }

    fn use_signature_counter(&self) -> bool {
        true
    }

    fn max_cred_blob_length(&self) -> usize {
        32
    }

    fn max_credential_count_in_list(&self) -> Option<usize> {
        None
    }

    fn max_rp_ids_length(&self) -> usize {
        8
    }

    fn max_supported_resident_keys(&self) -> usize {
        self.max_supported_resident_keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dabao_defaults_satisfy_opensk_invariants() {
        let cfg = BaoskCustomization::dabao_default();
        assert!(cfg.is_valid());
        assert!(cfg.check_invariants());
        assert!((1024..=7609).contains(&cfg.max_msg_size()));
        assert!((4..=63).contains(&cfg.default_min_pin_length()));
        assert!(cfg.max_pin_retries() <= 8);
        assert!((32..=64).contains(&cfg.max_cred_blob_length()));
        assert!(cfg.max_rp_ids_length() > 0 || !cfg.default_min_pin_length_rp_ids().is_empty());
        assert!(!(cfg.use_batch_attestation() && cfg.enterprise_attestation_mode().is_some()));
        assert!(cfg.max_supported_resident_keys() <= 300);

        // Verify compile-time policy feature wiring matches active cfg flags.
        assert_eq!(cfg.allows_pin_protocol_v1(), !cfg!(feature = "strict-pin-v2"));
        assert_eq!(cfg.enforce_always_uv(), cfg!(feature = "enforce-always-uv"));
        assert_eq!(
            cfg.default_min_pin_length(),
            if cfg!(feature = "min-pin-6") { 6 } else { 4 }
        );
        assert_eq!(
            cfg.default_cred_protect(),
            if cfg!(feature = "cred-protect-strict") {
                Some(CredentialProtectionPolicy::UserVerificationRequired)
            } else {
                None
            }
        );
        let expected_rk = if cfg!(feature = "rk-budget-128") {
            128
        } else if cfg!(feature = "rk-budget-64") {
            64
        } else {
            32
        };
        assert_eq!(cfg.max_supported_resident_keys(), expected_rk);

        let expected_lb = if cfg!(feature = "large-blobs-4k") {
            LARGE_BLOB_4K_MAX_SIZE
        } else if cfg!(feature = "large-blobs-2k") {
            LARGE_BLOB_2K_MAX_SIZE
        } else {
            0
        };
        assert_eq!(cfg.max_large_blob_array_size, expected_lb);
        assert_eq!(LARGE_BLOB_4K_MAX_SIZE, 3980);
    }

    #[test]
    fn all_policy_subfeature_combinations_satisfy_invariants() {
        let cred_protects = [
            None,
            Some(CredentialProtectionPolicy::UserVerificationOptional),
            Some(CredentialProtectionPolicy::UserVerificationOptionalWithCredentialIdList),
            Some(CredentialProtectionPolicy::UserVerificationRequired),
        ];
        for allows_pin_protocol_v1 in [false, true] {
            for enforce_always_uv in [false, true] {
                for default_min_pin_length in [4u8, 6, 8, 63] {
                    for default_cred_protect in cred_protects {
                        for max_supported_resident_keys in [32usize, 64, 128, 300] {
                            let cfg = BaoskCustomization {
                                allows_pin_protocol_v1,
                                enforce_always_uv,
                                default_min_pin_length,
                                default_cred_protect,
                                max_supported_resident_keys,
                                ..BaoskCustomization::dabao_default()
                            };
                            assert!(
                                cfg.is_valid() && cfg.check_invariants(),
                                "policy combination failed invariants: {cfg:?}"
                            );
                        }
                    }
                }
            }
        }

        // Negative checks for boundary violations.
        let bad_pin = BaoskCustomization {
            default_min_pin_length: 3,
            ..BaoskCustomization::dabao_default()
        };
        assert!(!bad_pin.is_valid());
        assert!(!bad_pin.check_invariants());

        let bad_rk = BaoskCustomization {
            max_supported_resident_keys: 301,
            ..BaoskCustomization::dabao_default()
        };
        assert!(!bad_rk.is_valid());
        assert!(!bad_rk.check_invariants());

        let bad_msg = BaoskCustomization {
            max_msg_size: 512,
            ..BaoskCustomization::dabao_default()
        };
        assert!(!bad_msg.is_valid());
        assert!(!bad_msg.check_invariants());

        let bad_lb_small = BaoskCustomization {
            max_large_blob_array_size: 512,
            ..BaoskCustomization::dabao_default()
        };
        assert!(!bad_lb_small.is_valid());

        let bad_lb_over_aead = BaoskCustomization {
            max_large_blob_array_size: LARGE_BLOB_4K_MAX_SIZE + 1,
            ..BaoskCustomization::dabao_default()
        };
        assert!(!bad_lb_over_aead.is_valid());

        for valid_lb in [0usize, 1024, LARGE_BLOB_2K_MAX_SIZE, LARGE_BLOB_4K_MAX_SIZE] {
            let cfg = BaoskCustomization {
                max_large_blob_array_size: valid_lb,
                ..BaoskCustomization::dabao_default()
            };
            assert!(cfg.is_valid() && cfg.check_invariants());
        }
    }
}
