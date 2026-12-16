//! Authenticator customization & policy parameters for Dabao.
//!
//! Implements [`opensk::api::customization::Customization`] while upholding every
//! invariant documented in OpenSK's `libraries/opensk/src/api/customization.rs`.

use alloc::string::String;
use alloc::vec::Vec;
use opensk::api::customization::Customization;
use opensk::api::persist::keys as persist_keys;
use opensk::ctap::data_formats::{CredentialProtectionPolicy, EnterpriseAttestationMode};

/// Default Dabao authenticator AAGUID (`f9ecb29a-ecd3-412e-a212-a7b62eb18a83`).
///
/// Genuine RFC 4122 version-4 / variant-1 UUIDv4:
/// - `byte[6] = 0x41` (`(byte[6] & 0x0F) | 0x40` -> Version 4)
/// - `byte[8] = 0xA2` (`(byte[8] & 0x3F) | 0x80` -> RFC 4122 Variant 1)
pub const DEFAULT_DABAO_AAGUID: [u8; 16] = [
    0xF9, 0xEC, 0xB2, 0x9A, 0xEC, 0xD3, 0x41, 0x2E,
    0xA2, 0x12, 0xA7, 0xB6, 0x2E, 0xB1, 0x8A, 0x83,
];

/// Validate that a 16-byte AAGUID is a non-nil RFC 4122 version-4 / variant-1 UUIDv4.
pub const fn is_valid_rfc4122_v4_aaguid(aaguid: &[u8; 16]) -> bool {
    let version_ok = (aaguid[6] & 0xF0) == 0x40;
    let variant_ok = (aaguid[8] & 0xC0) == 0x80;
    // A valid v4/variant-1 UUID can never be all-zeros because byte[6] >= 0x40 and byte[8] >= 0x80.
    version_ok && variant_ok
}

/// Plaintext byte capacity of each OpenSK `LARGE_BLOB_SHARDS` key (`2000..2004`)
/// under `dabaoski-store::EncryptedPersist` (`1023 B wasefire-store cap - 28 B ChaCha20-Poly1305 AEAD = 995 B`).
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
/// so [`crate::poll_hid_once`] can keep `authenticatorGetInfo` aligned with Dabaoski's
/// opt-in `large-blobs` feature flags.
pub trait LargeBlobPolicy {
    fn max_large_blob_array_size(&self) -> usize;
}

/// Configuration values advertised by Dabaoski in CTAP2 `authenticatorGetInfo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DabaoskiCustomization {
    /// Authenticator Attestation GUID (16-byte RFC 4122 UUIDv4).
    pub aaguid: [u8; 16],
    /// Maximum discoverable (resident) credentials stored in RRAM.
    /// Sized conservatively for Dabao's 44 KiB reserved app-slot partition
    /// (`32` by default; `64` with `rk-budget-64`; `128` with `rk-budget-128`;
    /// `256` with `rk-budget-256`; `300` with `rk-budget-300`, matching upstream OpenSK's
    /// `keys::CREDENTIALS = 1700..2000` ceiling).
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
    /// Whether FIDO2 `MakeCredential` uses batch attestation (`x5c` + attestation private key
    /// stored in OpenSK persistent keys `1..=4`) instead of privacy-preserving self-attestation.
    /// (`false` by default; `true` with `attestation-batch`).
    pub use_batch_attestation: bool,
}

impl DabaoskiCustomization {
    /// Conservative defaults tailored to Dabao's RRAM budget and modern CTAP2.1,
    /// honoring any enabled compile-time policy Cargo features (`strict-pin-v2`,
    /// `enforce-always-uv`, `min-pin-6`, `cred-protect-strict`, `rk-budget-64`,
    /// `rk-budget-128`, `rk-budget-256`, `rk-budget-300`).
    pub const fn dabao_default() -> Self {
        let max_supported_resident_keys = if cfg!(feature = "rk-budget-300") {
            300
        } else if cfg!(feature = "rk-budget-256") {
            256
        } else if cfg!(feature = "rk-budget-128") {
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
            aaguid: DEFAULT_DABAO_AAGUID,
            max_supported_resident_keys,
            max_msg_size: 2048,
            max_large_blob_array_size,
            default_min_pin_length,
            allows_pin_protocol_v1: !cfg!(feature = "strict-pin-v2"),
            enforce_always_uv: cfg!(feature = "enforce-always-uv"),
            default_cred_protect,
            use_batch_attestation: cfg!(feature = "attestation-batch"),
        }
    }

    /// Override the default AAGUID (builder helper).
    pub const fn with_aaguid(mut self, aaguid: [u8; 16]) -> Self {
        self.aaguid = aaguid;
        self
    }

    /// Enable or disable batch attestation (builder helper).
    ///
    /// When `false` (the default), `MakeCredential` uses self-attestation (no pre-provisioned
    /// X.509 certificate required, maximum privacy). When `true`, `MakeCredential` signs
    /// attestation statements with the batch attestation private key and certificate stored in
    /// OpenSK persistent keys `1..=4`.
    pub const fn with_batch_attestation(mut self, use_batch_attestation: bool) -> Self {
        self.use_batch_attestation = use_batch_attestation;
        self
    }

    /// Validate all OpenSK `Customization` invariants (`libraries/opensk/src/api/customization.rs`)
    /// plus Dabaoski's encrypted 4-shard `largeBlobs` budget (`0` or `1024..=3980`).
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

impl Default for DabaoskiCustomization {
    fn default() -> Self {
        Self::dabao_default()
    }
}

impl LargeBlobPolicy for DabaoskiCustomization {
    fn max_large_blob_array_size(&self) -> usize {
        self.max_large_blob_array_size
    }
}

impl Customization for DabaoskiCustomization {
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
        self.use_batch_attestation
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
        let cfg = DabaoskiCustomization::dabao_default();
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
        let expected_rk = if cfg!(feature = "rk-budget-300") {
            300
        } else if cfg!(feature = "rk-budget-256") {
            256
        } else if cfg!(feature = "rk-budget-128") {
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
        assert_eq!(cfg.use_batch_attestation(), cfg!(feature = "attestation-batch"));
        assert_eq!(cfg.aaguid, DEFAULT_DABAO_AAGUID);
    }

    #[test]
    fn default_dabao_aaguid_is_valid_rfc4122_uuid_v4() {
        let aaguid = DEFAULT_DABAO_AAGUID;
        assert_ne!(aaguid, [0u8; 16]);
        // Must not be the old development placeholder (`BA 05 CA FE ...`).
        assert_ne!(&aaguid[..4], &[0xBA, 0x05, 0xCA, 0xFE]);
        // RFC 4122 Section 4.4: version 4 in upper nibble of byte 6, variant 1 (10xxxxxx) in byte 8.
        assert_eq!(aaguid[6] & 0xF0, 0x40, "UUIDv4 version nibble must be 0x4");
        assert_eq!((aaguid[6] & 0x0F) | 0x40, aaguid[6]);
        assert_eq!(aaguid[8] & 0xC0, 0x80, "UUIDv4 variant bits must be RFC 4122 (10xxxxxx)");
        assert_eq!((aaguid[8] & 0x3F) | 0x80, aaguid[8]);
        assert!(is_valid_rfc4122_v4_aaguid(&aaguid));

        // Builder helper `with_aaguid` & `with_batch_attestation`.
        let custom_aaguid = [
            0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x47, 0x88,
            0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x00,
        ];
        assert!(is_valid_rfc4122_v4_aaguid(&custom_aaguid));
        let cfg = DabaoskiCustomization::dabao_default()
            .with_aaguid(custom_aaguid)
            .with_batch_attestation(true);
        assert_eq!(cfg.aaguid, custom_aaguid);
        assert!(cfg.use_batch_attestation());
        assert!(cfg.check_invariants());

        let self_att = cfg.with_batch_attestation(false);
        assert!(!self_att.use_batch_attestation());
        assert!(self_att.check_invariants());

        // Negative RFC 4122 checks.
        let mut bad_ver = aaguid;
        bad_ver[6] = 0x31; // version 3
        assert!(!is_valid_rfc4122_v4_aaguid(&bad_ver));

        let mut bad_var = aaguid;
        bad_var[8] = 0xC2; // variant 2 (Microsoft)
        assert!(!is_valid_rfc4122_v4_aaguid(&bad_var));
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
                        for max_supported_resident_keys in [32usize, 64, 128, 256, 300] {
                            let cfg = DabaoskiCustomization {
                                allows_pin_protocol_v1,
                                enforce_always_uv,
                                default_min_pin_length,
                                default_cred_protect,
                                max_supported_resident_keys,
                                ..DabaoskiCustomization::dabao_default()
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
        let bad_pin = DabaoskiCustomization {
            default_min_pin_length: 3,
            ..DabaoskiCustomization::dabao_default()
        };
        assert!(!bad_pin.is_valid());
        assert!(!bad_pin.check_invariants());

        let bad_rk = DabaoskiCustomization {
            max_supported_resident_keys: 301,
            ..DabaoskiCustomization::dabao_default()
        };
        assert!(!bad_rk.is_valid());
        assert!(!bad_rk.check_invariants());

        let bad_msg = DabaoskiCustomization {
            max_msg_size: 512,
            ..DabaoskiCustomization::dabao_default()
        };
        assert!(!bad_msg.is_valid());
        assert!(!bad_msg.check_invariants());

        let bad_lb_small = DabaoskiCustomization {
            max_large_blob_array_size: 512,
            ..DabaoskiCustomization::dabao_default()
        };
        assert!(!bad_lb_small.is_valid());

        let bad_lb_over_aead = DabaoskiCustomization {
            max_large_blob_array_size: LARGE_BLOB_4K_MAX_SIZE + 1,
            ..DabaoskiCustomization::dabao_default()
        };
        assert!(!bad_lb_over_aead.is_valid());

        for valid_lb in [0usize, 1024, LARGE_BLOB_2K_MAX_SIZE, LARGE_BLOB_4K_MAX_SIZE] {
            let cfg = DabaoskiCustomization {
                max_large_blob_array_size: valid_lb,
                ..DabaoskiCustomization::dabao_default()
            };
            assert!(cfg.is_valid() && cfg.check_invariants());
        }
    }
}
