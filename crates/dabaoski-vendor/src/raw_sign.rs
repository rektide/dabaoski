//! Vendor command **`0x42` (`VENDOR_CMD_RAW_SIGN`)**: domain-separated raw ES256/ES384
//! signing for non-WebAuthn CLI tools.
//!
//! # Security Invariants
//! 1. **Strict Domain Separation**: The signed byte string is ALWAYS constructed as
//!    `"baosk-raw-v1:" || domain_tag || digest`, where `domain_tag` MUST be non-empty.
//!    Because WebAuthn signatures sign `SHA-256(rpId) || flags || signCount || ... || clientDataHash`,
//!    a signature produced by `0x42` can never collide with a valid WebAuthn assertion or
//!    attestation (collision would require finding a 104-bit SHA-256 prefix preimage of
//!    `"baosk-raw-v1:"`).
//! 2. **Mandatory User Presence**: Every `0x42` signing operation unconditionally requires
//!    explicit physical User Presence confirmation via `opensk::ctap::check_user_presence`
//!    (`env.user_presence()`). Declined, canceled, or timed-out UP aborts signing without
//!    invoking the crypto backend.
//! 3. **Process-Isolated Signing**: All ECDSA signing delegates strictly through
//!    `E::Crypto` (`<E::Crypto as Crypto>::Ecdsa` / `<E::Crypto as Crypto>::Ecdsa384`),
//!    so on Dabao raw private scalars stay inside isolated `dabaoski-crypto-svc`.

use alloc::string::String;
use alloc::vec::Vec;
use opensk::api::crypto::ec_signing::{EcPublicKey, EcSecretKey, EcSignature};
use opensk::api::crypto::sha256::Sha256;
use opensk::api::crypto::{EC_FIELD_SIZE, EC_P384_FIELD_SIZE};
use opensk::api::key_store::KeyStore;
use opensk::api::persist::Persist;
use opensk::api::private_key::PrivateKey;
use opensk::ctap::data_formats::{PublicKeyCredentialSource, SignatureAlgorithm};
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
use opensk::ctap::{Channel, check_user_presence};
use opensk::env::{Ecdsa384Sk, EcdsaSk, Env, Sha};
use sk_cbor as cbor;
use sk_cbor::{cbor_bytes, cbor_int, cbor_map};
use zeroize::Zeroize;

use crate::decode_cbor_map;

/// Mandatory ASCII domain-separation prefix prepended to every `0x42` (`RawSign`) message.
pub const RAW_SIGN_DOMAIN_PREFIX: &str = "baosk-raw-v1:";

/// Maximum UTF-8 byte length permitted for `domain_tag` (`1..=128` bytes).
pub const MAX_DOMAIN_TAG_LEN: usize = 128;

/// COSE algorithm identifier for ECDSA w/ SHA-256 on NIST P-256.
pub const COSE_ALG_ES256: i64 = -7;

/// COSE algorithm identifier for ECDSA w/ SHA-384 on NIST P-384.
pub const COSE_ALG_ES384: i64 = -35;

/// Expected digest length for ES256 (`SHA-256` = 32 bytes).
pub const ES256_DIGEST_LEN: usize = 32;

/// Expected digest length for ES384 (`SHA-384` = 48 bytes).
pub const ES384_DIGEST_LEN: usize = 48;

/// CBOR request map keys for `0x42` (`VENDOR_CMD_RAW_SIGN`).
pub mod request_keys {
    /// Resident credential ID, non-resident credential ID (with optional key `5`), or opaque key handle (`bstr`).
    pub const KEY_REF: i64 = 1;
    /// COSE signature algorithm (`-7` for ES256 or `-35` for ES384).
    pub const ALG: i64 = 2;
    /// Caller domain tag (`text`, non-empty, `1..=128` bytes; authenticator prepends `"baosk-raw-v1:"`).
    pub const DOMAIN_TAG: i64 = 3;
    /// Pre-hashed digest (`bstr`: 32 B for ES256, 48 B for ES384).
    pub const DIGEST: i64 = 4;
    /// Optional RP ID (`text`) for unwrapping non-resident OpenSK credential IDs.
    pub const RP_ID: i64 = 5;
}

/// CBOR response map keys for `0x42` (`VENDOR_CMD_RAW_SIGN`).
pub mod response_keys {
    /// ASN.1 DER-encoded ECDSA signature over `"baosk-raw-v1:" || domain_tag || digest` (`bstr`).
    pub const SIGNATURE: i64 = 1;
    /// COSE algorithm identifier (`-7` or `-35`).
    pub const ALG: i64 = 2;
    /// Public key encoded as a COSE_Key map (`{1: 2, 3: alg, -1: crv, -2: x, -3: y}`).
    pub const PUBLIC_KEY: i64 = 3;
}

/// Supported algorithms for `0x42` (`VENDOR_CMD_RAW_SIGN`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawSignAlgorithm {
    Es256,
    Es384,
}

impl RawSignAlgorithm {
    /// COSE algorithm identifier (`-7` or `-35`).
    pub const fn cose_alg(self) -> i64 {
        match self {
            Self::Es256 => COSE_ALG_ES256,
            Self::Es384 => COSE_ALG_ES384,
        }
    }

    /// Expected digest byte length (`32` for ES256, `48` for ES384).
    pub const fn expected_digest_len(self) -> usize {
        match self {
            Self::Es256 => ES256_DIGEST_LEN,
            Self::Es384 => ES384_DIGEST_LEN,
        }
    }

    /// Corresponding OpenSK [`SignatureAlgorithm`].
    pub const fn opensk_alg(self) -> SignatureAlgorithm {
        match self {
            Self::Es256 => SignatureAlgorithm::Es256,
            Self::Es384 => SignatureAlgorithm::Es384,
        }
    }

    /// Parse a COSE algorithm integer (`-7` or `-35`).
    pub const fn from_cose_alg(alg: i64) -> CtapResult<Self> {
        match alg {
            COSE_ALG_ES256 => Ok(Self::Es256),
            COSE_ALG_ES384 => Ok(Self::Es384),
            _ => Err(Ctap2StatusCode::CTAP2_ERR_UNSUPPORTED_ALGORITHM),
        }
    }
}

/// Construct the canonical domain-separated byte string signed by `0x42` (`RawSign`):
/// `"baosk-raw-v1:" || domain_tag || digest`.
pub fn build_raw_sign_message(domain_tag: &str, digest: &[u8]) -> Vec<u8> {
    let mut msg =
        Vec::with_capacity(RAW_SIGN_DOMAIN_PREFIX.len() + domain_tag.len() + digest.len());
    msg.extend_from_slice(RAW_SIGN_DOMAIN_PREFIX.as_bytes());
    msg.extend_from_slice(domain_tag.as_bytes());
    msg.extend_from_slice(digest);
    msg
}

/// Parsed `0x42` (`VENDOR_CMD_RAW_SIGN`) request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawSignRequest {
    pub key_ref: Vec<u8>,
    pub alg: RawSignAlgorithm,
    pub domain_tag: String,
    pub digest: Vec<u8>,
    pub rp_id: Option<String>,
}

impl RawSignRequest {
    /// Encode into the canonical CBOR request map for `0x42`.
    pub fn to_cbor(&self) -> cbor::Value {
        if let Some(rp_id) = &self.rp_id {
            cbor_map! {
                request_keys::KEY_REF => cbor_bytes!(self.key_ref.clone()),
                request_keys::ALG => cbor_int!(self.alg.cose_alg()),
                request_keys::DOMAIN_TAG => self.domain_tag.as_str(),
                request_keys::DIGEST => cbor_bytes!(self.digest.clone()),
                request_keys::RP_ID => rp_id.as_str(),
            }
        } else {
            cbor_map! {
                request_keys::KEY_REF => cbor_bytes!(self.key_ref.clone()),
                request_keys::ALG => cbor_int!(self.alg.cose_alg()),
                request_keys::DOMAIN_TAG => self.domain_tag.as_str(),
                request_keys::DIGEST => cbor_bytes!(self.digest.clone()),
            }
        }
    }

    /// Decode and strictly validate a `0x42` CBOR request payload.
    pub fn from_cbor_payload(payload: &[u8]) -> CtapResult<Self> {
        if payload.is_empty() {
            return Err(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER);
        }
        let map = decode_cbor_map(payload)?;

        let mut key_ref = None;
        let mut alg = None;
        let mut domain_tag = None;
        let mut digest = None;
        let mut rp_id = None;

        for (k, v) in map {
            let key = k
                .extract_integer()
                .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
            match key {
                request_keys::KEY_REF => {
                    if key_ref.is_some() {
                        return Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR);
                    }
                    key_ref = Some(
                        v.extract_byte_string()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                request_keys::ALG => {
                    if alg.is_some() {
                        return Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR);
                    }
                    let alg_int = v
                        .extract_integer()
                        .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
                    alg = Some(RawSignAlgorithm::from_cose_alg(alg_int)?);
                }
                request_keys::DOMAIN_TAG => {
                    if domain_tag.is_some() {
                        return Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR);
                    }
                    domain_tag = Some(
                        v.extract_text_string()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                request_keys::DIGEST => {
                    if digest.is_some() {
                        return Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR);
                    }
                    digest = Some(
                        v.extract_byte_string()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                request_keys::RP_ID => {
                    if rp_id.is_some() {
                        return Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR);
                    }
                    rp_id = Some(
                        v.extract_text_string()
                            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
                    );
                }
                _ => return Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CBOR),
            }
        }

        let key_ref = key_ref.ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?;
        let alg = alg.ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?;
        let domain_tag = domain_tag.ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?;
        let digest = digest.ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)?;

        if key_ref.is_empty() {
            return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER);
        }
        if domain_tag.is_empty() || domain_tag.len() > MAX_DOMAIN_TAG_LEN {
            return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER);
        }
        if digest.len() != alg.expected_digest_len() {
            return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_LENGTH);
        }

        Ok(Self {
            key_ref,
            alg,
            domain_tag,
            digest,
            rp_id,
        })
    }
}

/// Resolved signing key backed by `E::Crypto`.
enum ResolvedSigningKey<E: Env> {
    Es256(EcdsaSk<E>),
    Es384(Ecdsa384Sk<E>),
}

impl<E: Env> ResolvedSigningKey<E> {
    fn import_for_alg(alg: RawSignAlgorithm, wrapped_bytes: &[u8]) -> Option<Self> {
        match alg {
            RawSignAlgorithm::Es256 => EcdsaSk::<E>::import(wrapped_bytes).map(Self::Es256),
            RawSignAlgorithm::Es384 => Ecdsa384Sk::<E>::import(wrapped_bytes).map(Self::Es384),
        }
    }

    fn sign_der(&self, message: &[u8]) -> CtapResult<Vec<u8>> {
        match self {
            Self::Es256(key) => Ok(key.sign(message)?.to_der()),
            Self::Es384(key) => Ok(key.sign(message)?.to_der()),
        }
    }

    fn public_cose_key(&self) -> cbor::Value {
        match self {
            Self::Es256(key) => {
                let mut x = [0u8; EC_FIELD_SIZE];
                let mut y = [0u8; EC_FIELD_SIZE];
                key.public_key().to_coordinates(&mut x, &mut y);
                cbor_map! {
                    1 => 2i64,              // kty: EC2
                    3 => COSE_ALG_ES256,    // alg: ES256 (-7)
                    -1 => 1i64,             // crv: P-256 (1)
                    -2 => cbor_bytes!(x.to_vec()),
                    -3 => cbor_bytes!(y.to_vec()),
                }
            }
            Self::Es384(key) => {
                let mut x = [0u8; EC_P384_FIELD_SIZE];
                let mut y = [0u8; EC_P384_FIELD_SIZE];
                key.public_key().to_coordinates(&mut x, &mut y);
                cbor_map! {
                    1 => 2i64,              // kty: EC2
                    3 => COSE_ALG_ES384,    // alg: ES384 (-35)
                    -1 => 2i64,             // crv: P-384 (2)
                    -2 => cbor_bytes!(x.to_vec()),
                    -3 => cbor_bytes!(y.to_vec()),
                }
            }
        }
    }
}

/// Resolve `req.key_ref` to an isolated `E::Crypto` signing key matching `req.alg`.
///
/// Lookup order:
/// 1. Stored resident credentials (`keys::CREDENTIALS`) matching `credential_id == key_ref`.
/// 2. If optional `rp_id` is supplied, unwrap non-resident OpenSK `credential_id` via `KeyStore`.
/// 3. Direct opaque key handle import via `EcdsaSk::import` / `Ecdsa384Sk::import`.
fn resolve_signing_key<E: Env>(
    env: &mut E,
    req: &RawSignRequest,
) -> CtapResult<ResolvedSigningKey<E>> {
    // 1. Search stored resident credentials by `credential_id`.
    let mut matched_resident: Option<cbor::Value> = None;
    {
        let persist = env.persist();
        for item in persist.iter_credentials()? {
            let (_slot, bytes) = item?;
            let cbor_val = opensk::ctap::cbor_read(&bytes)
                .map_err(|_| Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR)?;
            let cred = PublicKeyCredentialSource::try_from(cbor_val)
                .map_err(|_| Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR)?;
            if cred.credential_id == req.key_ref {
                matched_resident = Some(cred.wrapped_private_key);
                break;
            }
        }
    }

    if let Some(wrapped_cbor) = matched_resident {
        return import_wrapped_credential_key::<E>(req.alg, wrapped_cbor);
    }

    // 2. If `rp_id` was supplied, try unwrapping a non-resident credential ID via `KeyStore`.
    if let Some(rp_id) = &req.rp_id {
        let rp_id_hash = Sha::<E>::digest(rp_id.as_bytes());
        if let Some(cred_source) = env.key_store().unwrap_credential(&req.key_ref, &rp_id_hash)? {
            return import_wrapped_credential_key::<E>(req.alg, cred_source.wrapped_private_key);
        }
    }

    // 3. Fall back to direct opaque key handle import (`EcdsaSk` / `Ecdsa384Sk`).
    ResolvedSigningKey::import_for_alg(req.alg, &req.key_ref)
        .ok_or(Ctap2StatusCode::CTAP2_ERR_NO_CREDENTIALS)
}

fn import_wrapped_credential_key<E: Env>(
    requested_alg: RawSignAlgorithm,
    wrapped_cbor: cbor::Value,
) -> CtapResult<ResolvedSigningKey<E>> {
    let (stored_alg, mut wrapped_bytes) = PrivateKey::<E>::parse_cbor(wrapped_cbor)?;
    if stored_alg != requested_alg.opensk_alg() {
        wrapped_bytes.zeroize();
        return Err(Ctap2StatusCode::CTAP2_ERR_INVALID_CREDENTIAL);
    }
    let resolved = ResolvedSigningKey::import_for_alg(requested_alg, &wrapped_bytes)
        .ok_or(Ctap2StatusCode::CTAP2_ERR_INVALID_CREDENTIAL);
    wrapped_bytes.zeroize();
    resolved
}

/// Handle `0x42` (`VENDOR_CMD_RAW_SIGN`).
///
/// Validates all inputs and resolves the key first, then unconditionally requires physical
/// User Presence via `opensk::ctap::check_user_presence` before delegating signing to `E::Crypto`.
pub(crate) fn handle_raw_sign<E: Env>(
    env: &mut E,
    payload: &[u8],
    channel: Channel,
) -> CtapResult<Option<cbor::Value>> {
    // 1. Validate request parameters strictly before prompting the user.
    let req = RawSignRequest::from_cbor_payload(payload)?;

    // 2. Resolve and validate the signing key (resident cred_id, non-resident cred_id, or handle).
    let signing_key = resolve_signing_key(env, &req)?;

    // 3. MANDATORY User Presence confirmation before ANY signature is produced!
    check_user_presence(env, channel)?;

    // 4. Construct domain-separated message `"baosk-raw-v1:" || domain_tag || digest` & sign via `E::Crypto`.
    let message = build_raw_sign_message(&req.domain_tag, &req.digest);
    let signature = signing_key.sign_der(&message)?;
    let public_key = signing_key.public_cose_key();

    Ok(Some(cbor_map! {
        response_keys::SIGNATURE => cbor_bytes!(signature),
        response_keys::ALG => cbor_int!(req.alg.cose_alg()),
        response_keys::PUBLIC_KEY => public_key,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{MockUpBehavior, MockVendorEnv};
    use crate::{VENDOR_CMD_RAW_SIGN, VendorConfig, process_vendor_command};
    use opensk::api::crypto::software_crypto::{SoftwareEcdsa384SecretKey, SoftwareEcdsaSecretKey};
    use p256::ecdsa::signature::Verifier as _;

    const TEST_CHANNEL: Channel = Channel::MainHid([0xAA, 0xBB, 0xCC, 0xDD]);

    fn encode_cmd(req: &RawSignRequest) -> Vec<u8> {
        let mut bytes = alloc::vec![VENDOR_CMD_RAW_SIGN];
        opensk::ctap::cbor_write(req.to_cbor(), &mut bytes).unwrap();
        bytes
    }

    fn extract_map_val(map: &[(cbor::Value, cbor::Value)], key: i64) -> Option<&cbor::Value> {
        map.iter().find(|(k, _)| *k == cbor_int!(key)).map(|(_, v)| v)
    }

    #[test]
    fn raw_sign_es256_and_es384_verify_with_domain_separation() {
        let mut env = MockVendorEnv::default();
        let cfg = VendorConfig::default();

        // 1. ES256 via direct key handle
        let sk256 = SoftwareEcdsaSecretKey::random(env.rng()).unwrap();
        let handle256 = sk256.export();
        let digest256 = [0x42u8; 32];
        let req256 = RawSignRequest {
            key_ref: handle256,
            alg: RawSignAlgorithm::Es256,
            domain_tag: String::from("git-commit"),
            digest: digest256.to_vec(),
            rp_id: None,
        };
        let resp256 = process_vendor_command(&mut env, &encode_cmd(&req256), TEST_CHANNEL, &cfg)
            .expect("handled");
        assert_eq!(resp256[0], Ctap2StatusCode::CTAP2_OK as u8);
        assert_eq!(env.up_checks, 1, "UP must be checked before signing");

        let map256 = opensk::ctap::cbor_read(&resp256[1..]).unwrap().extract_map().unwrap();
        let sig_der = extract_map_val(&map256, response_keys::SIGNATURE)
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();
        let pk_map = extract_map_val(&map256, response_keys::PUBLIC_KEY)
            .unwrap()
            .clone()
            .extract_map()
            .unwrap();
        let pub_x = extract_map_val(&pk_map, -2).unwrap().clone().extract_byte_string().unwrap();
        let pub_y = extract_map_val(&pk_map, -3).unwrap().clone().extract_byte_string().unwrap();

        let mut sec1 = alloc::vec![0x04u8];
        sec1.extend_from_slice(&pub_x);
        sec1.extend_from_slice(&pub_y);
        let vk256 = p256::ecdsa::VerifyingKey::from_sec1_bytes(&sec1).unwrap();
        let sig256 = p256::ecdsa::DerSignature::try_from(sig_der.as_slice()).unwrap();

        let expected_msg = build_raw_sign_message("git-commit", &digest256);
        assert!(expected_msg.starts_with(b"baosk-raw-v1:git-commit"));
        vk256.verify(&expected_msg, &sig256).expect("ES256 raw signature must verify");
        // Without prefix, verification MUST fail!
        assert!(vk256.verify(&digest256, &sig256).is_err());

        // 2. ES384 via direct key handle
        let sk384 = SoftwareEcdsa384SecretKey::random(env.rng()).unwrap();
        let handle384 = sk384.export();
        let digest384 = [0x84u8; 48];
        let req384 = RawSignRequest {
            key_ref: handle384,
            alg: RawSignAlgorithm::Es384,
            domain_tag: String::from("firmware-release"),
            digest: digest384.to_vec(),
            rp_id: None,
        };
        let resp384 = process_vendor_command(&mut env, &encode_cmd(&req384), TEST_CHANNEL, &cfg)
            .expect("handled");
        assert_eq!(resp384[0], Ctap2StatusCode::CTAP2_OK as u8);
        assert_eq!(env.up_checks, 2);

        let map384 = opensk::ctap::cbor_read(&resp384[1..]).unwrap().extract_map().unwrap();
        let sig_der384 = extract_map_val(&map384, response_keys::SIGNATURE)
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();
        let pk_map384 = extract_map_val(&map384, response_keys::PUBLIC_KEY)
            .unwrap()
            .clone()
            .extract_map()
            .unwrap();
        let pub_x384 = extract_map_val(&pk_map384, -2).unwrap().clone().extract_byte_string().unwrap();
        let pub_y384 = extract_map_val(&pk_map384, -3).unwrap().clone().extract_byte_string().unwrap();

        let mut sec1_384 = alloc::vec![0x04u8];
        sec1_384.extend_from_slice(&pub_x384);
        sec1_384.extend_from_slice(&pub_y384);
        let vk384 = p384::ecdsa::VerifyingKey::from_sec1_bytes(&sec1_384).unwrap();
        let sig384 = p384::ecdsa::DerSignature::try_from(sig_der384.as_slice()).unwrap();

        let expected_msg384 = build_raw_sign_message("firmware-release", &digest384);
        vk384.verify(&expected_msg384, &sig384).expect("ES384 raw signature must verify");
        assert!(vk384.verify(&digest384, &sig384).is_err());
    }

    #[test]
    fn raw_sign_enforces_user_presence_and_rejects_bad_inputs() {
        let mut env = MockVendorEnv::default();
        let cfg = VendorConfig::default();
        let sk256 = SoftwareEcdsaSecretKey::random(env.rng()).unwrap();
        let handle = sk256.export();

        // Declined UP -> CTAP2_ERR_OPERATION_DENIED
        env.up_behavior = MockUpBehavior::Decline;
        let req = RawSignRequest {
            key_ref: handle.clone(),
            alg: RawSignAlgorithm::Es256,
            domain_tag: String::from("cli-tool"),
            digest: alloc::vec![0x11; 32],
            rp_id: None,
        };
        let r = process_vendor_command(&mut env, &encode_cmd(&req), TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP2_ERR_OPERATION_DENIED as u8]);

        // Canceled UP -> CTAP2_ERR_KEEPALIVE_CANCEL
        env.up_behavior = MockUpBehavior::Cancel;
        let r = process_vendor_command(&mut env, &encode_cmd(&req), TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP2_ERR_KEEPALIVE_CANCEL as u8]);

        // Timed out UP -> CTAP2_ERR_USER_ACTION_TIMEOUT
        env.up_behavior = MockUpBehavior::Timeout;
        let r = process_vendor_command(&mut env, &encode_cmd(&req), TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP2_ERR_USER_ACTION_TIMEOUT as u8]);

        // Restore Confirm UP for input validation checks (invalid inputs must fail BEFORE UP!)
        env.up_behavior = MockUpBehavior::Confirm;
        let checks_before = env.up_checks;

        // Empty domain tag -> rejected BEFORE UP
        let mut empty_domain = req.clone();
        empty_domain.domain_tag = String::new();
        let r = process_vendor_command(&mut env, &encode_cmd(&empty_domain), TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER as u8]);
        assert_eq!(env.up_checks, checks_before);

        // Wrong digest length (48 bytes for ES256) -> rejected BEFORE UP
        let mut bad_digest = req.clone();
        bad_digest.digest = alloc::vec![0x11; 48];
        let r = process_vendor_command(&mut env, &encode_cmd(&bad_digest), TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP1_ERR_INVALID_LENGTH as u8]);
        assert_eq!(env.up_checks, checks_before);

        // Unsupported alg (-8) -> CTAP2_ERR_UNSUPPORTED_ALGORITHM
        let mut bad_alg = alloc::vec![VENDOR_CMD_RAW_SIGN];
        opensk::ctap::cbor_write(
            cbor_map! {
                1 => cbor_bytes!(handle),
                2 => -8i64,
                3 => "cli-tool",
                4 => cbor_bytes!(alloc::vec![0x11; 32]),
            },
            &mut bad_alg,
        )
        .unwrap();
        let r = process_vendor_command(&mut env, &bad_alg, TEST_CHANNEL, &cfg).unwrap();
        assert_eq!(r, alloc::vec![Ctap2StatusCode::CTAP2_ERR_UNSUPPORTED_ALGORITHM as u8]);
        assert_eq!(env.up_checks, checks_before);
    }
}
