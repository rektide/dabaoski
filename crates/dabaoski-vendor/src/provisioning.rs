//! Vendor command **`0x43` (`VENDOR_CMD_PROVISION_ATTESTATION`)**: lock-once provisioning
//! of OpenSK persistent keys `1..=4` (`ATTESTATION_PRIVATE_KEY`, `ATTESTATION_CERTIFICATE`,
//! `AAGUID`, `ATTESTATION_ID`).
//!
//! Because OpenSK keys `1..=4` are strictly below `opensk::api::persist::keys::NUM_PERSISTENT_KEYS`
//! (`20`), provisioned attestation credentials survive CTAP2 `authenticatorReset` (`0x07`) and
//! device reboots.
//!
//! # Lock-Once Security Invariant
//! Once either `keys::ATTESTATION_CERTIFICATE` (key `2`) or `keys::ATTESTATION_PRIVATE_KEY`
//! (key `1`) exists in persistent storage, subsequent `0x43` commands are unconditionally
//! rejected with [`Ctap2StatusCode::CTAP2_ERR_NOT_ALLOWED`] unless the explicit
//! development-only Cargo feature **`provisioning-dev-unlock`** is enabled.

use alloc::vec::Vec;
use opensk::api::crypto::EC_FIELD_SIZE;
use opensk::api::crypto::ec_signing::EcSecretKey;
use opensk::api::persist::{AAGUID_LENGTH, AttestationId, Persist, keys as persist_keys};
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
use opensk::env::{EcdsaSk, Env};
use sk_cbor as cbor;
use sk_cbor::{cbor_bool, cbor_bytes, cbor_map, cbor_unsigned};
use zeroize::Zeroize;

use crate::decode_cbor_map;

/// Maximum DER certificate size permitted by OpenSK's `Persist` value contract (`1023 B`).
/// (Under `dabaoski-store::EncryptedPersist`, the underlying store enforces the 995 B plaintext cap.)
pub const MAX_ATTESTATION_CERT_LEN: usize = 1023;

/// Wrapped ES256 key handle length used by `dabaoski-crypto`'s isolated `CryptoVault` / `RemoteCrypto`
/// (`12 B nonce || 32 B ciphertext || 16 B Poly1305 tag = 60 B`).
pub const VAULT_WRAPPED_ES256_KEY_LEN: usize = 60;

/// CBOR request map keys for `0x43` (`VENDOR_CMD_PROVISION_ATTESTATION`).
pub mod request_keys {
    /// 16-byte authenticator AAGUID (`bstr[16]`).
    pub const AAGUID: i64 = 1;
    /// Attestation P-256 private key (`bstr[32]` raw scalar, or `bstr[60]` validated vault handle).
    pub const PRIVATE_KEY: i64 = 2;
    /// DER-encoded X.509 attestation certificate (`bstr`, `1..=1023` bytes).
    pub const CERTIFICATE: i64 = 3;
    /// OpenSK [`AttestationId`] byte (`1` = Batch, `2` = Enterprise).
    pub const ATTESTATION_ID: i64 = 4;
}

/// CBOR response map keys for `0x43` (`VENDOR_CMD_PROVISION_ATTESTATION`).
pub mod response_keys {
    /// Provisioned 16-byte AAGUID (`bstr[16]`).
    pub const AAGUID: i64 = 1;
    /// Provisioned [`AttestationId`] (`u64`: `1` = Batch, `2` = Enterprise).
    pub const ATTESTATION_ID: i64 = 2;
    /// Whether provisioning is now locked against further overwrites (`bool`).
    pub const LOCKED: i64 = 3;
}

/// Parsed `0x43` (`VENDOR_CMD_PROVISION_ATTESTATION`) request.
///
/// Automatically zeroizes `private_key` on drop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProvisionAttestationRequest {
    pub aaguid: [u8; AAGUID_LENGTH],
    pub private_key: Vec<u8>,
    pub certificate: Vec<u8>,
    pub attestation_id: AttestationId,
}

impl Drop for ProvisionAttestationRequest {
    fn drop(&mut self) {
        self.private_key.zeroize();
    }
}

impl ProvisionAttestationRequest {
    /// Encode into the canonical CBOR request map for `0x43`.
    pub fn to_cbor(&self) -> cbor::Value {
        cbor_map! {
            request_keys::AAGUID => cbor_bytes!(self.aaguid.to_vec()),
            request_keys::PRIVATE_KEY => cbor_bytes!(self.private_key.clone()),
            request_keys::CERTIFICATE => cbor_bytes!(self.certificate.clone()),
            request_keys::ATTESTATION_ID => cbor_unsigned!(self.attestation_id as u64),
        }
    }

    /// Decode and structurally validate a CBOR request map.
    pub fn from_cbor_payload(payload: &[u8]) -> CtapResult<Self> {
        if payload.is_empty() {
            return Err(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER);
        }
        let map = decode_cbor_map(payload)?;

        let mut aaguid = None;
        let mut private_key = None;
        let mut certificate = None;
        let mut attestation_id = None;

        for (k, v) in map {
            let key = k
                .extract_integer()
                .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
            match key {
                request_keys::AAGUID => {
                    if aaguid.is_some() {
                        return Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR);
                    }
                    let bytes = v
                        .extract_byte_string()
                        .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
                    let arr: [u8; AAGUID_LENGTH] = bytes
                        .try_into()
                        .map_err(|_| Ctap2StatusCode::CTAP1_ERR_INVALID_LENGTH)?;
                    aaguid = Some(arr);
                }
                request_keys::PRIVATE_KEY => {
                    if private_key.is_some() {
                        return Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR);
                    }
                    private_key = Some(
                        v.extract_byte_string()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                request_keys::CERTIFICATE => {
                    if certificate.is_some() {
                        return Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR);
                    }
                    certificate = Some(
                        v.extract_byte_string()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                request_keys::ATTESTATION_ID => {
                    if attestation_id.is_some() {
                        return Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR);
                    }
                    let raw = v
                        .extract_unsigned()
                        .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
                    let byte =
                        u8::try_from(raw).map_err(|_| Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)?;
                    let id = AttestationId::try_from(byte)
                        .map_err(|_| Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)?;
                    attestation_id = Some(id);
                }
                _ => return Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR),
            }
        }

        let aaguid = aaguid.ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?;
        let private_key = private_key.ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?;
        let certificate = certificate.ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?;
        let attestation_id = attestation_id.ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?;

        if aaguid == [0u8; AAGUID_LENGTH] {
            return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER);
        }
        if certificate.is_empty() || certificate.len() > MAX_ATTESTATION_CERT_LEN {
            return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_LENGTH);
        }

        Ok(Self {
            aaguid,
            private_key,
            certificate,
            attestation_id,
        })
    }
}

/// Returns `true` if either `keys::ATTESTATION_CERTIFICATE` or `keys::ATTESTATION_PRIVATE_KEY`
/// is already present in persistent storage.
pub fn is_attestation_locked<E: Env>(env: &mut E) -> CtapResult<bool> {
    let persist = env.persist();
    let has_cert = persist.find(persist_keys::ATTESTATION_CERTIFICATE)?.is_some();
    let has_priv = persist.find(persist_keys::ATTESTATION_PRIVATE_KEY)?.is_some();
    Ok(has_cert || has_priv)
}

/// Handle `0x43` (`VENDOR_CMD_PROVISION_ATTESTATION`).
///
/// Enforces the lock-once security rule before modifying any storage entries, validates
/// every field, writes persistent keys `1..=4` (with `ATTESTATION_ID` written last so
/// interrupted writes stay detectable), and zeroizes the temporary private key buffer.
pub(crate) fn handle_provision_attestation<E: Env>(
    env: &mut E,
    payload: &[u8],
) -> CtapResult<Option<cbor::Value>> {
    // 1. Lock-once security check FIRST — reject immediately before any write!
    if !cfg!(feature = "provisioning-dev-unlock") && is_attestation_locked(env)? {
        return Err(Ctap2StatusCode::CTAP2_ERR_NOT_ALLOWED);
    }

    // 2. Parse & validate request fields.
    let req = ProvisionAttestationRequest::from_cbor_payload(payload)?;

    // Validate private key:
    // - 32-byte raw P-256 scalar (must be non-zero), OR
    // - 60-byte AEAD-wrapped ES256 vault handle validated by `EcdsaSk::<E>::import`.
    let key_valid = if req.private_key.len() == EC_FIELD_SIZE {
        !req.private_key.iter().all(|&b| b == 0)
    } else if req.private_key.len() == VAULT_WRAPPED_ES256_KEY_LEN {
        EcdsaSk::<E>::import(&req.private_key).is_some()
    } else {
        false
    };
    if !key_valid {
        return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_LENGTH);
    }

    // 3. Write OpenSK persistent keys 1..=4 (all < NUM_PERSISTENT_KEYS = 20, surviving Reset).
    //    Write ATTESTATION_ID last to match OpenSK's idempotent-write crash-safety ordering.
    let persist = env.persist();
    if cfg!(feature = "provisioning-dev-unlock") {
        let _ = persist.remove(persist_keys::ATTESTATION_ID);
    }
    persist.set_aaguid(&req.aaguid)?;
    persist.insert(persist_keys::ATTESTATION_PRIVATE_KEY, &req.private_key)?;
    persist.insert(persist_keys::ATTESTATION_CERTIFICATE, &req.certificate)?;
    persist.insert(persist_keys::ATTESTATION_ID, &[req.attestation_id as u8])?;

    let locked = !cfg!(feature = "provisioning-dev-unlock");
    let response = cbor_map! {
        response_keys::AAGUID => cbor_bytes!(req.aaguid.to_vec()),
        response_keys::ATTESTATION_ID => cbor_unsigned!(req.attestation_id as u64),
        response_keys::LOCKED => cbor_bool!(locked),
    };
    Ok(Some(response))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockVendorEnv;
    use crate::{VENDOR_CMD_PROVISION_ATTESTATION, VendorConfig, process_vendor_command};
    use opensk::ctap::Channel;

    const TEST_CHANNEL: Channel = Channel::MainHid([0x11, 0x22, 0x33, 0x44]);

    fn sample_request(seed: u8) -> ProvisionAttestationRequest {
        ProvisionAttestationRequest {
            aaguid: [
                seed, 0x22, 0x33, 0x44, 0x55, 0x66, 0x47, 0x88,
                0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x01,
            ],
            private_key: alloc::vec![seed.max(1); 32],
            certificate: alloc::vec![0x30, 0x82, 0x01, 0x00, seed, 0xAA, 0xBB],
            attestation_id: AttestationId::Batch,
        }
    }

    fn encode_cmd(req: &ProvisionAttestationRequest) -> Vec<u8> {
        let mut bytes = alloc::vec![VENDOR_CMD_PROVISION_ATTESTATION];
        opensk::ctap::cbor_write(req.to_cbor(), &mut bytes).unwrap();
        bytes
    }

    #[test]
    fn provision_writes_keys_1_to_4_survives_reset_and_enforces_lock_once() {
        let mut env = MockVendorEnv::default();
        let cfg = VendorConfig::default();

        let req1 = sample_request(0x41);
        let resp1 = process_vendor_command(&mut env, &encode_cmd(&req1), TEST_CHANNEL, &cfg)
            .expect("handled");
        assert_eq!(resp1[0], Ctap2StatusCode::CTAP2_OK as u8);

        // Verify all 4 OpenSK persistent keys were written accurately.
        assert_eq!(
            env.persist().find(persist_keys::ATTESTATION_PRIVATE_KEY).unwrap(),
            Some(req1.private_key.clone())
        );
        assert_eq!(
            env.persist().find(persist_keys::ATTESTATION_CERTIFICATE).unwrap(),
            Some(req1.certificate.clone())
        );
        assert_eq!(env.persist().aaguid().unwrap(), req1.aaguid);
        assert_eq!(
            env.persist().find(persist_keys::ATTESTATION_ID).unwrap(),
            Some(alloc::vec![AttestationId::Batch as u8])
        );
        let att = env
            .persist()
            .get_attestation(AttestationId::Batch)
            .unwrap()
            .expect("OpenSK get_attestation must find provisioned Batch attestation");
        assert_eq!(att.wrapped_private_key, req1.private_key);
        assert_eq!(att.certificate, req1.certificate);

        // Verify all 4 keys survive CTAP2 Reset (`Persist::reset`).
        env.persist().insert(persist_keys::CREDENTIALS.start, &[0x99]).unwrap();
        env.persist().reset().unwrap();
        assert_eq!(
            env.persist().find(persist_keys::CREDENTIALS.start).unwrap(),
            None,
            "non-persistent credential must be wiped on Reset"
        );
        assert_eq!(env.persist().aaguid().unwrap(), req1.aaguid);
        assert!(
            env.persist()
                .get_attestation(AttestationId::Batch)
                .unwrap()
                .is_some(),
            "provisioned attestation must survive Reset"
        );

        // Second provisioning attempt: MUST be rejected unless `provisioning-dev-unlock` is enabled!
        let req2 = sample_request(0x77);
        let resp2 = process_vendor_command(&mut env, &encode_cmd(&req2), TEST_CHANNEL, &cfg)
            .expect("handled");
        if cfg!(feature = "provisioning-dev-unlock") {
            assert_eq!(resp2[0], Ctap2StatusCode::CTAP2_OK as u8);
            assert_eq!(env.persist().aaguid().unwrap(), req2.aaguid);
            assert_eq!(
                env.persist().find(persist_keys::ATTESTATION_PRIVATE_KEY).unwrap(),
                Some(req2.private_key.clone())
            );
        } else {
            assert_eq!(
                resp2,
                alloc::vec![Ctap2StatusCode::CTAP2_ERR_NOT_ALLOWED as u8],
                "lock-once must reject overwrite with CTAP2_ERR_NOT_ALLOWED"
            );
            // Original keys must remain untouched.
            assert_eq!(env.persist().aaguid().unwrap(), req1.aaguid);
            assert_eq!(
                env.persist().find(persist_keys::ATTESTATION_PRIVATE_KEY).unwrap(),
                Some(req1.private_key.clone())
            );
        }
    }

    #[test]
    fn provision_validates_inputs_strictly() {
        let mut env = MockVendorEnv::default();
        let cfg = VendorConfig::default();

        // Empty payload -> missing parameter
        let r = process_vendor_command(&mut env, &[VENDOR_CMD_PROVISION_ATTESTATION], TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER as u8]);

        // Bad AAGUID length (15 bytes)
        let mut bad_aaguid = alloc::vec![VENDOR_CMD_PROVISION_ATTESTATION];
        opensk::ctap::cbor_write(
            cbor_map! {
                1 => cbor_bytes!(alloc::vec![0x11; 15]),
                2 => cbor_bytes!(alloc::vec![0x22; 32]),
                3 => cbor_bytes!(alloc::vec![0x30, 0x01]),
                4 => 1u64,
            },
            &mut bad_aaguid,
        )
        .unwrap();
        let r = process_vendor_command(&mut env, &bad_aaguid, TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP1_ERR_INVALID_LENGTH as u8]);

        // All-zero AAGUID -> rejected
        let mut zero_aaguid = sample_request(0x11);
        zero_aaguid.aaguid = [0u8; 16];
        let r = process_vendor_command(&mut env, &encode_cmd(&zero_aaguid), TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER as u8]);

        // All-zero private key -> rejected
        let mut zero_key = sample_request(0x11);
        zero_key.private_key = alloc::vec![0u8; 32];
        let r = process_vendor_command(&mut env, &encode_cmd(&zero_key), TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP1_ERR_INVALID_LENGTH as u8]);

        // Wrong private key length (16 bytes) -> rejected
        let mut short_key = sample_request(0x11);
        short_key.private_key = alloc::vec![0x55; 16];
        let r = process_vendor_command(&mut env, &encode_cmd(&short_key), TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP1_ERR_INVALID_LENGTH as u8]);

        // Empty certificate -> rejected
        let mut empty_cert = sample_request(0x11);
        empty_cert.certificate.clear();
        let r = process_vendor_command(&mut env, &encode_cmd(&empty_cert), TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP1_ERR_INVALID_LENGTH as u8]);

        // Invalid attestation_id (3) -> rejected
        let mut bad_att_id = alloc::vec![VENDOR_CMD_PROVISION_ATTESTATION];
        opensk::ctap::cbor_write(
            cbor_map! {
                1 => cbor_bytes!(alloc::vec![0x11; 16]),
                2 => cbor_bytes!(alloc::vec![0x22; 32]),
                3 => cbor_bytes!(alloc::vec![0x30, 0x01]),
                4 => 3u64,
            },
            &mut bad_att_id,
        )
        .unwrap();
        let r = process_vendor_command(&mut env, &bad_att_id, TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER as u8]);
    }
}
