//! Authenticator customization & policy parameters for Dabao.
//!
//! Implements [`opensk::api::customization::Customization`] while upholding every
//! invariant documented in OpenSK's `libraries/opensk/src/api/customization.rs`.

use alloc::string::String;
use alloc::vec::Vec;
use opensk::api::customization::Customization;
use opensk::ctap::data_formats::{CredentialProtectionPolicy, EnterpriseAttestationMode};

/// Configuration values advertised by `baosk` in CTAP2 `authenticatorGetInfo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BaoskCustomization {
    /// Authenticator Attestation GUID (16 bytes). Replace with a unique generated UUIDv4.
    pub aaguid: [u8; 16],
    /// Maximum discoverable (resident) credentials stored in RRAM.
    /// Sized conservatively for Dabao's 44 KiB reserved app-slot partition.
    pub max_supported_resident_keys: usize,
    /// Maximum CTAP2 CBOR message size in bytes (must be in `1024..=7609`).
    /// 2048 B suffices for ES256/ES384; raise to >= 4096 B when adding ML-DSA.
    pub max_msg_size: usize,
    /// Maximum serialized large-blob array length (0 disables largeBlobs to save RRAM).
    pub max_large_blob_array_size: usize,
    /// Initial minimum PIN length in Unicode code points (must be in `4..=63`).
    pub default_min_pin_length: u8,
    /// Whether PIN/UV Auth Protocol v1 is allowed alongside v2.
    pub allows_pin_protocol_v1: bool,
    /// Whether `alwaysUv` is enforced unconditionally.
    pub enforce_always_uv: bool,
}

impl BaoskCustomization {
    /// Conservative defaults tailored to Dabao's 44 KiB RRAM budget and modern CTAP2.1.
    pub const fn dabao_default() -> Self {
        Self {
            // Development placeholder AAGUID — replace before production!
            aaguid: [
                0xBA, 0x05, 0xCA, 0xFE, 0x00, 0x01, 0x40, 0x00,
                0x80, 0x00, 0xDA, 0xBA, 0x00, 0x00, 0x00, 0x01,
            ],
            max_supported_resident_keys: 32,
            max_msg_size: 2048,
            max_large_blob_array_size: 0,
            default_min_pin_length: 4,
            allows_pin_protocol_v1: true,
            enforce_always_uv: false,
        }
    }

    /// Validate all OpenSK `Customization` invariants.
    pub const fn is_valid(&self) -> bool {
        self.default_min_pin_length >= 4
            && self.default_min_pin_length <= 63
            && self.max_msg_size >= 1024
            && self.max_msg_size <= 7609
            && self.max_supported_resident_keys <= 300
    }
}

impl Default for BaoskCustomization {
    fn default() -> Self {
        Self::dabao_default()
    }
}

impl Customization for BaoskCustomization {
    fn allows_pin_protocol_v1(&self) -> bool {
        self.allows_pin_protocol_v1
    }

    fn default_cred_protect(&self) -> Option<CredentialProtectionPolicy> {
        None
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
        assert!((1024..=7609).contains(&cfg.max_msg_size()));
        assert!((4..=63).contains(&cfg.default_min_pin_length()));
        assert!(cfg.max_pin_retries() <= 8);
        assert!((32..=64).contains(&cfg.max_cred_blob_length()));
        assert!(cfg.max_rp_ids_length() > 0 || !cfg.default_min_pin_length_rp_ids().is_empty());
        assert!(!(cfg.use_batch_attestation() && cfg.enterprise_attestation_mode().is_some()));
        assert!(cfg.max_supported_resident_keys() <= 300);
    }
}
