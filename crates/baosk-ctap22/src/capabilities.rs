//! CTAP 2.2 `authenticatorGetInfo` capabilities & feature reflection.
//!
//! Implements the CTAP 2.2 Section 6.4 `authenticatorGetInfo` identifiers and
//! Section 9 mandatory-feature checklist:
//!
//! - `versions` (`0x01`): [`FIDO_2_2_VERSION`] (`"FIDO_2_2"`)
//! - `extensions` (`0x02`): `"hmac-secret-mc"`, `"pinComplexityPolicy"`, `"thirdPartyPayment"`
//! - `pinComplexityPolicy` (`0x1B`): optional `bool`
//! - `pinComplexityPolicyURL` (`0x1C`): optional `bstr` (UTF-8 URL bytes)
//! - `maxPINLength` (`0x1D`): optional `uint` (default `63` code points / bytes)

use alloc::vec::Vec;
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
use sk_cbor as cbor;
use sk_cbor::{cbor_array_vec, cbor_bool, cbor_bytes, cbor_int, cbor_text, cbor_unsigned};

/// CTAP 2.2 protocol version string advertised in `authenticatorGetInfo.versions`.
pub const FIDO_2_2_VERSION: &str = "FIDO_2_2";

/// CTAP 2.2 Section 12.8 extension identifier (`hmac-secret-mc`).
pub const EXT_HMAC_SECRET_MC: &str = "hmac-secret-mc";

/// CTAP 2.2 Section 12.6 extension identifier (`pinComplexityPolicy`).
pub const EXT_PIN_COMPLEXITY_POLICY: &str = "pinComplexityPolicy";

/// CTAP 2.2 Section 12.9 extension identifier (`thirdPartyPayment`).
pub const EXT_THIRD_PARTY_PAYMENT: &str = "thirdPartyPayment";

/// `authenticatorGetInfo` CBOR key for `versions` (array of text strings).
pub const GET_INFO_KEY_VERSIONS: i64 = 0x01;
/// `authenticatorGetInfo` CBOR key for `extensions` (array of text strings).
pub const GET_INFO_KEY_EXTENSIONS: i64 = 0x02;
/// `authenticatorGetInfo` CBOR key for `pinComplexityPolicy` (boolean, Section 6.4).
pub const GET_INFO_KEY_PIN_COMPLEXITY_POLICY: i64 = 0x1B;
/// `authenticatorGetInfo` CBOR key for `pinComplexityPolicyURL` (byte string, Section 6.4).
pub const GET_INFO_KEY_PIN_COMPLEXITY_POLICY_URL: i64 = 0x1C;
/// `authenticatorGetInfo` CBOR key for `maxPINLength` (unsigned integer, Section 6.4).
pub const GET_INFO_KEY_MAX_PIN_LENGTH: i64 = 0x1D;

/// Default maximum PIN length in CTAP 2.2 Section 6.4 / 6.5.1 (63 code points / UTF-8 bytes).
pub const DEFAULT_MAX_PIN_LENGTH: u8 = 63;

/// Descriptor of CTAP 2.2 capabilities enabled on an authenticator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ctap22Capabilities {
    /// Protocol version string (`"FIDO_2_2"`).
    pub version: &'static str,
    /// Whether CTAP 2.2 Section 12.8 `hmac-secret-mc` is supported.
    pub hmac_secret_mc: bool,
    /// Whether CTAP 2.2 Section 12.9 `thirdPartyPayment` is supported.
    pub third_party_payment: bool,
    /// CTAP 2.2 Section 6.4 / 7.5 `pinComplexityPolicy` (`0x1B`) flag:
    /// - `None`: PIN complexity policy feature is not compiled in / not advertised.
    /// - `Some(false)`: feature supported, no additional complexity rules currently active.
    /// - `Some(true)`: authenticator is actively enforcing a PIN complexity policy beyond `minPINLength`.
    pub pin_complexity_policy: Option<bool>,
    /// Optional CTAP 2.2 Section 6.4 `pinComplexityPolicyURL` (`0x1C`) byte string
    /// (UTF-8 URL explaining the enforced PIN complexity rules to the user).
    pub pin_complexity_policy_url: Option<Vec<u8>>,
    /// Optional CTAP 2.2 Section 6.4 `maxPINLength` (`0x1D`) in Unicode code points
    /// (must be in `8..=63` when specified).
    pub max_pin_length: Option<u8>,
}

impl Ctap22Capabilities {
    /// Construct capabilities directly from this crate's active compile-time Cargo features.
    pub fn from_features() -> Self {
        let pin_complexity_policy = if cfg!(feature = "pin-complexity") {
            Some(cfg!(any(
                feature = "pin-min-classes-2",
                feature = "pin-forbid-trivial"
            )))
        } else {
            None
        };

        let max_pin_length = if cfg!(feature = "pin-complexity") {
            Some(DEFAULT_MAX_PIN_LENGTH)
        } else {
            None
        };

        Self {
            version: FIDO_2_2_VERSION,
            hmac_secret_mc: cfg!(feature = "hmac-secret-mc"),
            third_party_payment: cfg!(feature = "third-party-payment"),
            pin_complexity_policy,
            pin_complexity_policy_url: None,
            max_pin_length,
        }
    }

    /// Attach a `pinComplexityPolicyURL` (`0x1C`) UTF-8 URL as CBOR byte string bytes.
    pub fn with_pin_complexity_policy_url(mut self, url: &str) -> Self {
        self.pin_complexity_policy_url = Some(url.as_bytes().to_vec());
        self
    }

    /// Override the advertised `maxPINLength` (`0x1D`) when valid (`8..=63` per Section 6.4).
    pub fn with_max_pin_length(mut self, max_len: u8) -> Option<Self> {
        if (8..=DEFAULT_MAX_PIN_LENGTH).contains(&max_len) {
            self.max_pin_length = Some(max_len);
            Some(self)
        } else {
            None
        }
    }

    /// Return the CTAP 2.2 version string (`"FIDO_2_2"`).
    pub const fn version(&self) -> &'static str {
        self.version
    }

    /// Return all active CTAP 2.2 extension identifiers to advertise in
    /// `authenticatorGetInfo.extensions` (`0x02`).
    ///
    /// Includes:
    /// - `"hmac-secret-mc"` when `hmac_secret_mc` is true (Section 12.8).
    /// - `"pinComplexityPolicy"` when `pin_complexity_policy.is_some()` (Section 7.5.3).
    /// - `"thirdPartyPayment"` when `third_party_payment` is true (Section 12.9).
    pub fn extensions(&self) -> Vec<&'static str> {
        let mut exts = Vec::new();
        if self.hmac_secret_mc {
            exts.push(EXT_HMAC_SECRET_MC);
        }
        if self.pin_complexity_policy.is_some() {
            exts.push(EXT_PIN_COMPLEXITY_POLICY);
        }
        if self.third_party_payment {
            exts.push(EXT_THIRD_PARTY_PAYMENT);
        }
        exts
    }

    /// Whether any CTAP 2.2 extension or policy feature is active.
    pub const fn has_any_feature(&self) -> bool {
        self.hmac_secret_mc
            || self.third_party_payment
            || self.pin_complexity_policy.is_some()
    }

    /// Check CTAP 2.2 Section 9 mandatory prerequisites for advertising `"FIDO_2_2"`:
    /// 1. `hmac-secret` extension MUST be supported.
    /// 2. PIN/UV Auth Protocol 2 MUST be included in `pinUvAuthProtocols`.
    /// 3. If `rk = true`, `credMgmt` (or built-in UI) and ClientPIN/UV MUST be supported.
    /// 4. If UV is supported, `credProtect` MUST be supported.
    pub const fn satisfies_fido_2_2_mandatory_requirements(
        supports_hmac_secret: bool,
        supports_pin_protocol_v2: bool,
        supports_cred_mgmt: bool,
        supports_cred_protect: bool,
    ) -> bool {
        supports_hmac_secret
            && supports_pin_protocol_v2
            && supports_cred_mgmt
            && supports_cred_protect
    }

    /// Apply these CTAP 2.2 capabilities to a decoded `authenticatorGetInfo` CBOR map.
    ///
    /// Adds `"FIDO_2_2"` to `versions` (`0x01`), appends active CTAP 2.2 extension
    /// identifiers to `extensions` (`0x02`), and populates `pinComplexityPolicy` (`0x1B`),
    /// `pinComplexityPolicyURL` (`0x1C`), and `maxPINLength` (`0x1D`) when configured.
    pub fn apply_to_get_info_map(&self, map: &mut Vec<(cbor::Value, cbor::Value)>) {
        // 0x01: versions
        if let Some((_, val)) = map
            .iter_mut()
            .find(|(k, _)| *k == cbor_int!(GET_INFO_KEY_VERSIONS))
            && let Some(mut versions) = val.clone().extract_array()
        {
            let v22 = cbor_text!(self.version);
            if !versions.contains(&v22) {
                versions.push(v22);
            }
            *val = cbor_array_vec!(versions);
        }

        // 0x02: extensions
        let active_exts = self.extensions();
        if !active_exts.is_empty() {
            if let Some((_, val)) = map
                .iter_mut()
                .find(|(k, _)| *k == cbor_int!(GET_INFO_KEY_EXTENSIONS))
                && let Some(mut exts) = val.clone().extract_array()
            {
                for ext in active_exts {
                    let item = cbor_text!(ext);
                    if !exts.contains(&item) {
                        exts.push(item);
                    }
                }
                *val = cbor_array_vec!(exts);
            } else {
                let exts: Vec<cbor::Value> = active_exts.into_iter().map(|e| cbor_text!(e)).collect();
                map.push((cbor_int!(GET_INFO_KEY_EXTENSIONS), cbor_array_vec!(exts)));
            }
        }

        // 0x1B: pinComplexityPolicy
        if let Some(enforcing) = self.pin_complexity_policy {
            upsert_map_entry(
                map,
                cbor_int!(GET_INFO_KEY_PIN_COMPLEXITY_POLICY),
                cbor_bool!(enforcing),
            );
        }

        // 0x1C: pinComplexityPolicyURL (CBOR byte string)
        if let Some(url_bytes) = &self.pin_complexity_policy_url {
            upsert_map_entry(
                map,
                cbor_int!(GET_INFO_KEY_PIN_COMPLEXITY_POLICY_URL),
                cbor_bytes!(url_bytes.clone()),
            );
        }

        // 0x1D: maxPINLength
        if let Some(max_pin) = self.max_pin_length {
            upsert_map_entry(
                map,
                cbor_int!(GET_INFO_KEY_MAX_PIN_LENGTH),
                cbor_unsigned!(max_pin as u64),
            );
        }
    }

    /// Decode a CBOR-encoded `authenticatorGetInfo` response map, apply these CTAP 2.2
    /// capabilities, and re-encode in CTAP2 canonical CBOR form.
    pub fn patch_get_info_cbor(&self, cbor_bytes_in: &[u8]) -> CtapResult<Vec<u8>> {
        let mut map = cbor::reader::read(cbor_bytes_in)
            .map_err(|_| Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR)?
            .extract_map()
            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
        self.apply_to_get_info_map(&mut map);
        let mut out = Vec::with_capacity(cbor_bytes_in.len() + 64);
        cbor::writer::write(cbor::Value::map(map), &mut out)
            .map_err(|_| Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR)?;
        Ok(out)
    }
}

impl Default for Ctap22Capabilities {
    fn default() -> Self {
        Self::from_features()
    }
}

fn upsert_map_entry(map: &mut Vec<(cbor::Value, cbor::Value)>, key: cbor::Value, value: cbor::Value) {
    if let Some((_, existing)) = map.iter_mut().find(|(k, _)| *k == key) {
        *existing = value;
    } else {
        map.push((key, value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use sk_cbor::{cbor_array, cbor_map};

    #[test]
    fn from_features_matches_active_cfg_flags() {
        let caps = Ctap22Capabilities::from_features();
        assert_eq!(caps.version(), FIDO_2_2_VERSION);
        assert_eq!(caps.hmac_secret_mc, cfg!(feature = "hmac-secret-mc"));
        assert_eq!(caps.third_party_payment, cfg!(feature = "third-party-payment"));

        let expected_pin = if cfg!(feature = "pin-complexity") {
            Some(cfg!(any(
                feature = "pin-min-classes-2",
                feature = "pin-forbid-trivial"
            )))
        } else {
            None
        };
        assert_eq!(caps.pin_complexity_policy, expected_pin);
        assert_eq!(
            caps.max_pin_length,
            if cfg!(feature = "pin-complexity") {
                Some(63)
            } else {
                None
            }
        );

        let exts = caps.extensions();
        assert_eq!(exts.contains(&EXT_HMAC_SECRET_MC), cfg!(feature = "hmac-secret-mc"));
        assert_eq!(
            exts.contains(&EXT_PIN_COMPLEXITY_POLICY),
            cfg!(feature = "pin-complexity")
        );
        assert_eq!(
            exts.contains(&EXT_THIRD_PARTY_PAYMENT),
            cfg!(feature = "third-party-payment")
        );
    }

    #[test]
    fn apply_to_get_info_map_populates_ctap22_fields() {
        let caps = Ctap22Capabilities {
            version: FIDO_2_2_VERSION,
            hmac_secret_mc: true,
            third_party_payment: true,
            pin_complexity_policy: Some(true),
            pin_complexity_policy_url: Some(b"https://example.invalid/pin-policy".to_vec()),
            max_pin_length: Some(63),
        };

        let base = cbor_map! {
            1 => cbor_array!["FIDO_2_0", "FIDO_2_1"],
            2 => cbor_array!["hmac-secret", "credProtect"],
        };
        let mut map = base.extract_map().unwrap();
        caps.apply_to_get_info_map(&mut map);

        // Apply twice to verify idempotency (no duplicates).
        caps.apply_to_get_info_map(&mut map);

        let versions = map
            .iter()
            .find(|(k, _)| *k == cbor_int!(0x01))
            .unwrap()
            .1
            .clone()
            .extract_array()
            .unwrap();
        assert_eq!(
            versions,
            vec![
                cbor_text!("FIDO_2_0"),
                cbor_text!("FIDO_2_1"),
                cbor_text!("FIDO_2_2")
            ]
        );

        let exts = map
            .iter()
            .find(|(k, _)| *k == cbor_int!(0x02))
            .unwrap()
            .1
            .clone()
            .extract_array()
            .unwrap();
        assert!(exts.contains(&cbor_text!("hmac-secret")));
        assert!(exts.contains(&cbor_text!("hmac-secret-mc")));
        assert!(exts.contains(&cbor_text!("pinComplexityPolicy")));
        assert!(exts.contains(&cbor_text!("thirdPartyPayment")));
        assert_eq!(exts.len(), 5);

        let pin_policy = map
            .iter()
            .find(|(k, _)| *k == cbor_int!(0x1B))
            .unwrap()
            .1
            .clone()
            .extract_bool()
            .unwrap();
        assert!(pin_policy);

        let pin_url = map
            .iter()
            .find(|(k, _)| *k == cbor_int!(0x1C))
            .unwrap()
            .1
            .clone()
            .extract_byte_string()
            .unwrap();
        assert_eq!(pin_url, b"https://example.invalid/pin-policy");

        let max_pin = map
            .iter()
            .find(|(k, _)| *k == cbor_int!(0x1D))
            .unwrap()
            .1
            .clone()
            .extract_unsigned()
            .unwrap();
        assert_eq!(max_pin, 63);

        // Also verify canonical CBOR roundtrip via patch_get_info_cbor.
        let mut encoded = Vec::new();
        cbor::writer::write(
            cbor_map! { 1 => cbor_array!["FIDO_2_1"] },
            &mut encoded,
        )
        .unwrap();
        let patched = caps.patch_get_info_cbor(&encoded).unwrap();
        let decoded = cbor::reader::read(&patched).unwrap().extract_map().unwrap();
        assert!(decoded.iter().any(|(k, _)| *k == cbor_int!(0x1B)));
        assert_eq!(
            caps.patch_get_info_cbor(&[0xFF]),
            Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR)
        );
    }

    #[test]
    fn max_pin_length_builder_enforces_ctap22_bounds() {
        let caps = Ctap22Capabilities::from_features();
        assert!(caps.clone().with_max_pin_length(7).is_none());
        assert!(caps.clone().with_max_pin_length(64).is_none());
        assert_eq!(caps.clone().with_max_pin_length(8).unwrap().max_pin_length, Some(8));
        assert_eq!(caps.with_max_pin_length(63).unwrap().max_pin_length, Some(63));
    }

    #[test]
    fn mandatory_requirements_check() {
        assert!(Ctap22Capabilities::satisfies_fido_2_2_mandatory_requirements(
            true, true, true, true
        ));
        assert!(!Ctap22Capabilities::satisfies_fido_2_2_mandatory_requirements(
            false, true, true, true
        ));
        assert!(!Ctap22Capabilities::satisfies_fido_2_2_mandatory_requirements(
            true, false, true, true
        ));
    }
}
