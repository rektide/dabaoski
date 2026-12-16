//! Vendor command **`0x44` (`VENDOR_CMD_TELEMETRY`)**: read-only device info and storage counters.
//!
//! Security invariant: this command NEVER reads, copies, hashes, or exposes any
//! private keys, master keys, PIN hashes, credential secrets, or attestation keys.
//! It only inspects non-secret metadata and key-presence indicators.

use alloc::string::String;
use alloc::vec::Vec;
use opensk::api::customization::Customization;
use opensk::api::persist::{AAGUID_LENGTH, Persist, keys as persist_keys};
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
use opensk::env::Env;
use sk_cbor as cbor;
use sk_cbor::{cbor_bool, cbor_bytes, cbor_map, cbor_text, cbor_unsigned};

use crate::{VendorConfig, capability_flags, decode_cbor_map};

/// CBOR response map keys for `0x44` (`VENDOR_CMD_TELEMETRY`).
pub mod response_keys {
    /// Human-readable firmware version string (`text`).
    pub const FIRMWARE_VERSION: i64 = 1;
    /// Active capability bitmask (`u64`; see [`crate::capability_flags`]).
    pub const CAPABILITIES: i64 = 2;
    /// Active 16-byte authenticator AAGUID (`bstr[16]`).
    pub const AAGUID: i64 = 3;
    /// Whether batch/enterprise attestation material (keys `1`, `2`, `4`) is provisioned (`bool`).
    pub const ATTESTATION_PROVISIONED: i64 = 4;
    /// Number of stored resident (discoverable) credentials (`u64`).
    pub const STORED_CREDENTIAL_COUNT: i64 = 5;
    /// Total number of live key-value entries in persistent storage (`u64`).
    pub const TOTAL_KV_ENTRIES: i64 = 6;
    /// Configured maximum resident credential capacity (`u64`).
    pub const MAX_RESIDENT_KEYS: i64 = 7;
    /// Numeric firmware version code (`u64`).
    pub const FIRMWARE_VERSION_CODE: i64 = 8;
}

/// Decoded non-secret telemetry report returned by `0x44` (`VENDOR_CMD_TELEMETRY`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TelemetryReport {
    pub firmware_version: String,
    pub capabilities: u64,
    pub aaguid: [u8; AAGUID_LENGTH],
    pub attestation_provisioned: bool,
    pub stored_credential_count: u64,
    pub total_kv_entries: u64,
    pub max_resident_keys: u64,
    pub firmware_version_code: u64,
}

impl TelemetryReport {
    /// Encode this report into a canonical `sk-cbor` map.
    pub fn to_cbor(&self) -> cbor::Value {
        cbor_map! {
            response_keys::FIRMWARE_VERSION => cbor_text!(self.firmware_version.as_str()),
            response_keys::CAPABILITIES => cbor_unsigned!(self.capabilities),
            response_keys::AAGUID => cbor_bytes!(self.aaguid.to_vec()),
            response_keys::ATTESTATION_PROVISIONED => cbor_bool!(self.attestation_provisioned),
            response_keys::STORED_CREDENTIAL_COUNT => cbor_unsigned!(self.stored_credential_count),
            response_keys::TOTAL_KV_ENTRIES => cbor_unsigned!(self.total_kv_entries),
            response_keys::MAX_RESIDENT_KEYS => cbor_unsigned!(self.max_resident_keys),
            response_keys::FIRMWARE_VERSION_CODE => cbor_unsigned!(self.firmware_version_code),
        }
    }
}

impl TryFrom<cbor::Value> for TelemetryReport {
    type Error = Ctap2StatusCode;

    fn try_from(value: cbor::Value) -> CtapResult<Self> {
        let map = value
            .extract_map()
            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;

        let mut firmware_version = None;
        let mut capabilities = None;
        let mut aaguid = None;
        let mut attestation_provisioned = None;
        let mut stored_credential_count = None;
        let mut total_kv_entries = None;
        let mut max_resident_keys = None;
        let mut firmware_version_code = None;

        for (k, v) in map {
            let key = k
                .extract_integer()
                .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
            match key {
                response_keys::FIRMWARE_VERSION => {
                    firmware_version = Some(
                        v.extract_text_string()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                response_keys::CAPABILITIES => {
                    capabilities = Some(
                        v.extract_unsigned()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                response_keys::AAGUID => {
                    let bytes = v
                        .extract_byte_string()
                        .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
                    let arr: [u8; AAGUID_LENGTH] = bytes
                        .try_into()
                        .map_err(|_| Ctap2StatusCode::CTAP1_ERR_INVALID_LENGTH)?;
                    aaguid = Some(arr);
                }
                response_keys::ATTESTATION_PROVISIONED => {
                    attestation_provisioned = Some(
                        v.extract_bool()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                response_keys::STORED_CREDENTIAL_COUNT => {
                    stored_credential_count = Some(
                        v.extract_unsigned()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                response_keys::TOTAL_KV_ENTRIES => {
                    total_kv_entries = Some(
                        v.extract_unsigned()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                response_keys::MAX_RESIDENT_KEYS => {
                    max_resident_keys = Some(
                        v.extract_unsigned()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                response_keys::FIRMWARE_VERSION_CODE => {
                    firmware_version_code = Some(
                        v.extract_unsigned()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                _ => {}
            }
        }

        Ok(Self {
            firmware_version: firmware_version
                .ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?,
            capabilities: capabilities.ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?,
            aaguid: aaguid.ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?,
            attestation_provisioned: attestation_provisioned
                .ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?,
            stored_credential_count: stored_credential_count
                .ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?,
            total_kv_entries: total_kv_entries
                .ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?,
            max_resident_keys: max_resident_keys
                .ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?,
            firmware_version_code: firmware_version_code
                .ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?,
        })
    }
}

/// Compute active capability bitflags from compiled vendor features, `env.customization()`,
/// and `config.extra_capabilities`.
pub fn active_capabilities<E: Env>(env: &E, config: &VendorConfig) -> u64 {
    let mut caps = config.extra_capabilities | capability_flags::CAP_VENDOR_TELEMETRY;

    if cfg!(feature = "provisioning") {
        caps |= capability_flags::CAP_VENDOR_PROVISIONING;
    }
    if cfg!(feature = "raw-sign") {
        caps |= capability_flags::CAP_VENDOR_RAW_SIGN;
    }
    if cfg!(feature = "provisioning-dev-unlock") {
        caps |= capability_flags::CAP_PROVISIONING_DEV_UNLOCK;
    }

    let customization = env.customization();
    if customization.use_batch_attestation() {
        caps |= capability_flags::CAP_BATCH_ATTESTATION;
    }
    if customization.enforce_always_uv() {
        caps |= capability_flags::CAP_ALWAYS_UV_ENFORCED;
    }
    if customization.allows_pin_protocol_v1() {
        caps |= capability_flags::CAP_PIN_PROTOCOL_V1;
    }
    // Workspace `opensk` always enables `es384`.
    caps |= capability_flags::CAP_ES384;

    caps
}

/// Collect a non-secret [`TelemetryReport`] from `env` and `config`.
pub fn collect_telemetry<E: Env>(
    env: &mut E,
    config: &VendorConfig,
) -> CtapResult<TelemetryReport> {
    let capabilities = active_capabilities(env, config);
    let max_resident_keys = env.customization().max_supported_resident_keys() as u64;
    let firmware_version_code = env
        .firmware_version()
        .unwrap_or(config.firmware_version_code);

    let persist = env.persist();
    let aaguid = persist.aaguid()?;

    // Count KV entries & credentials strictly by key ID — NEVER fetch secret key values!
    let mut stored_credential_count: u64 = 0;
    let mut total_kv_entries: u64 = 0;
    let mut has_att_priv_key = false;
    let mut has_att_cert = false;
    let mut has_att_id = false;

    for key_res in persist.iter()? {
        let key = key_res?;
        total_kv_entries = total_kv_entries.saturating_add(1);
        if persist_keys::CREDENTIALS.contains(&key) {
            stored_credential_count = stored_credential_count.saturating_add(1);
        } else if key == persist_keys::ATTESTATION_PRIVATE_KEY {
            has_att_priv_key = true;
        } else if key == persist_keys::ATTESTATION_CERTIFICATE {
            has_att_cert = true;
        } else if key == persist_keys::ATTESTATION_ID {
            has_att_id = true;
        }
    }

    let attestation_provisioned = has_att_priv_key && has_att_cert && has_att_id;

    Ok(TelemetryReport {
        firmware_version: String::from(config.firmware_version),
        capabilities,
        aaguid,
        attestation_provisioned,
        stored_credential_count,
        total_kv_entries,
        max_resident_keys,
        firmware_version_code,
    })
}

/// Handle `0x44` (`VENDOR_CMD_TELEMETRY`) request payload.
///
/// Accepts an empty payload or an empty CBOR map `{}`. Any unexpected parameters or
/// malformed CBOR are rejected.
pub(crate) fn handle_telemetry<E: Env>(
    env: &mut E,
    payload: &[u8],
    config: &VendorConfig,
) -> CtapResult<Option<cbor::Value>> {
    if !payload.is_empty() {
        let map: Vec<(cbor::Value, cbor::Value)> = decode_cbor_map(payload)?;
        if !map.is_empty() {
            return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER);
        }
    }
    let report = collect_telemetry(env, config)?;
    Ok(Some(report.to_cbor()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockVendorEnv;
    use crate::{VENDOR_CMD_TELEMETRY, process_vendor_command};
    use opensk::ctap::Channel;

    const TEST_CHANNEL: Channel = Channel::MainHid([0x10, 0x20, 0x30, 0x40]);

    #[test]
    fn telemetry_reports_non_secret_state_and_counts() {
        let mut env = MockVendorEnv {
            fw_version: Some(0x0002_0304),
            ..MockVendorEnv::default()
        };
        env.customization.use_batch_attestation = true;
        env.customization.enforce_always_uv = true;

        // Populate a fake secret key store entry, 2 credential entries, and attestation keys 1..=4.
        let secret_sentinel = [0xDEu8, 0xAD, 0xBE, 0xEF, 0xCA, 0xFE, 0xBA, 0xBE];
        env.persist()
            .insert(persist_keys::KEY_STORE, &secret_sentinel)
            .unwrap();
        env.persist()
            .insert(persist_keys::CREDENTIALS.start, &[0x01, 0x02])
            .unwrap();
        env.persist()
            .insert(persist_keys::CREDENTIALS.start + 1, &[0x03, 0x04])
            .unwrap();

        let cfg = VendorConfig::default()
            .with_firmware_version("dabaoski-test-1.2.3")
            .with_extra_capabilities(capability_flags::CAP_CTAP22);

        // Before attestation provisioning.
        let raw = process_vendor_command(&mut env, &[VENDOR_CMD_TELEMETRY], TEST_CHANNEL, &cfg)
            .expect("handled");
        assert_eq!(raw[0], Ctap2StatusCode::CTAP2_OK as u8);
        // Secret sentinel must NEVER appear anywhere in wire response!
        assert!(
            !raw.windows(secret_sentinel.len())
                .any(|w| w == secret_sentinel),
            "telemetry response must never leak secret bytes"
        );

        let report = TelemetryReport::try_from(opensk::ctap::cbor_read(&raw[1..]).unwrap()).unwrap();
        assert_eq!(report.firmware_version, "dabaoski-test-1.2.3");
        assert_eq!(report.firmware_version_code, 0x0002_0304);
        assert_eq!(report.aaguid, env.customization.aaguid);
        assert!(!report.attestation_provisioned);
        assert_eq!(report.stored_credential_count, 2);
        assert_eq!(report.total_kv_entries, 3);
        assert_eq!(report.max_resident_keys, 32);
        assert_ne!(report.capabilities & capability_flags::CAP_VENDOR_TELEMETRY, 0);
        assert_ne!(report.capabilities & capability_flags::CAP_BATCH_ATTESTATION, 0);
        assert_ne!(report.capabilities & capability_flags::CAP_ALWAYS_UV_ENFORCED, 0);
        assert_ne!(report.capabilities & capability_flags::CAP_CTAP22, 0);

        // Provision keys 1, 2, 4 -> attestation_provisioned becomes true.
        env.persist()
            .insert(persist_keys::ATTESTATION_PRIVATE_KEY, &[0xAA; 32])
            .unwrap();
        env.persist()
            .insert(persist_keys::ATTESTATION_CERTIFICATE, &[0x30, 0x03, 0x01, 0x01, 0x00])
            .unwrap();
        env.persist()
            .insert(persist_keys::ATTESTATION_ID, &[0x01])
            .unwrap();

        let raw2 = process_vendor_command(&mut env, &[VENDOR_CMD_TELEMETRY, 0xA0], TEST_CHANNEL, &cfg)
            .expect("empty CBOR map accepted");
        assert_eq!(raw2[0], Ctap2StatusCode::CTAP2_OK as u8);
        let report2 =
            TelemetryReport::try_from(opensk::ctap::cbor_read(&raw2[1..]).unwrap()).unwrap();
        assert!(report2.attestation_provisioned);
        assert_eq!(report2.stored_credential_count, 2);
        assert_eq!(report2.total_kv_entries, 6);
    }

    #[test]
    fn telemetry_rejects_unexpected_parameters_or_bad_cbor() {
        let mut env = MockVendorEnv::default();
        let cfg = VendorConfig::default();

        // Malformed CBOR
        let bad = process_vendor_command(&mut env, &[VENDOR_CMD_TELEMETRY, 0xFF], TEST_CHANNEL, &cfg)
            .unwrap();
        assert_eq!(bad, alloc::vec![Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR as u8]);

        // Non-empty CBOR map `{1: 1}`
        let mut req = alloc::vec![VENDOR_CMD_TELEMETRY];
        opensk::ctap::cbor_write(cbor_map! { 1 => 1u64 }, &mut req).unwrap();
        let rejected = process_vendor_command(&mut env, &req, TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(
            rejected,
            alloc::vec![Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER as u8]
        );
    }
}
