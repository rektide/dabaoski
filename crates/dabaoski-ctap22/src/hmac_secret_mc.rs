//! CTAP 2.2 Section 12.8: HMAC Secret MakeCredential Extension (`hmac-secret-mc`).
//!
//! Enables single-touch WebAuthn PRF key derivation during `authenticatorMakeCredential`
//! (`0x01`) using the exact same encrypted salt/output protocol as CTAP 2.1 `hmac-secret`
//! during `authenticatorGetAssertion` (`0x02`).
//!
//! All cryptographic operations are generic over [`opensk::api::crypto::Crypto`] so this
//! module executes identically over both host `SoftwareCrypto` and `dabaoski-crypto`'s
//! isolated `VaultCrypto` / `RemoteCrypto` IPC boundary.
//!
//! ## Wire Format (CTAP 2.2 Sections 12.7 & 12.8)
//!
//! In `authenticatorMakeCredential` `extensions` (`0x06`):
//! - `"hmac-secret": true` — **MUST** also be present (otherwise return
//!   `CTAP2_ERR_MISSING_PARAMETER`).
//! - `"hmac-secret-mc"`: CBOR map:
//!   - `1` (`keyAgreement`): COSE_Key (EC2, P-256, `alg = -25` / `-7`, 32 B `x`, 32 B `y`)
//!   - `2` (`saltEnc`): `bstr` (`encrypt(sharedSecret, salt1)` or `encrypt(sharedSecret, salt1 || salt2)`)
//!   - `3` (`saltAuth`): `bstr` (`authenticate(sharedSecret, saltEnc)`)
//!   - `4` (`pinUvAuthProtocol`): optional `uint` (`1` or `2`; defaults to `1` if absent
//!     and Protocol 1 is allowed, else `CTAP2_ERR_PIN_AUTH_INVALID`)
//!
//! Authenticator extension output in `authenticatorData.extensions`:
//! - `"hmac-secret-mc"`: `bstr` (`encrypt(sharedSecret, output1)` or `encrypt(sharedSecret, output1 || output2)`),
//!   alongside `"hmac-secret": true`.

use alloc::vec;
use alloc::vec::Vec;
use core::convert::TryFrom;
use opensk::api::crypto::aes256::Aes256;
use opensk::api::crypto::ecdh::{
    Ecdh, PublicKey as EcdhPublicKey, SecretKey as EcdhSecretKey, SharedSecret as EcdhSharedSecret,
};
use opensk::api::crypto::hkdf256::Hkdf256;
use opensk::api::crypto::hmac256::Hmac256;
use opensk::api::crypto::sha256::Sha256;
use opensk::api::crypto::{
    AES_BLOCK_SIZE, AES_KEY_SIZE, Crypto, EC_FIELD_SIZE, HASH_SIZE, TRUNCATED_HMAC_SIZE,
};
use opensk::api::rng::Rng;
use opensk::ctap::data_formats::PinUvAuthProtocol;
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
use sk_cbor as cbor;
use sk_cbor::{cbor_bytes, cbor_map_options, cbor_text, destructure_cbor_map};
use zeroize::{Zeroize, Zeroizing};

/// Extension identifier for CTAP 2.1 `hmac-secret`.
pub const HMAC_SECRET_EXTENSION_ID: &str = "hmac-secret";

/// Extension identifier for CTAP 2.2 `hmac-secret-mc`.
pub const HMAC_SECRET_MC_EXTENSION_ID: &str = "hmac-secret-mc";

/// Single-salt plaintext length (32 bytes).
pub const SALT_LEN: usize = 32;

/// Two-salt plaintext length (`salt1 || salt2`, 64 bytes).
pub const TWO_SALTS_LEN: usize = 64;

/// COSE key type for EC2 (RFC 9053).
const COSE_KTY_EC2: i64 = 2;
/// COSE algorithm identifier for ECDH-ES + HKDF-256 (CTAP2 key agreement).
const COSE_ALG_ECDH_ES_HKDF_256: i64 = -25;
/// COSE algorithm identifier for ES256 (accepted for OpenSSH compatibility, matching OpenSK).
const COSE_ALG_ES256: i64 = -7;
/// COSE elliptic curve identifier for NIST P-256.
const COSE_CRV_P256: i64 = 1;

/// HKDF info label for PIN/UV Auth Protocol 2 HMAC key (CTAP 2.2 Section 6.5.7).
const CTAP2_V2_HMAC_INFO: &[u8] = b"CTAP2 HMAC key";
/// HKDF info label for PIN/UV Auth Protocol 2 AES key (CTAP 2.2 Section 6.5.7).
const CTAP2_V2_AES_INFO: &[u8] = b"CTAP2 AES key";
/// OpenSK HKDF info label for per-credential `credRandom` derivation (`ctap/mod.rs`).
const OPENSK_CRED_RANDOM_INFO: &[u8] = b"credRandom";

/// Parsed P-256 EC2 COSE key-agreement public key (`keyAgreement`, CBOR key `1`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EcdhP256CoseKey {
    /// 32-byte big-endian X affine coordinate (`-2`).
    pub x: [u8; EC_FIELD_SIZE],
    /// 32-byte big-endian Y affine coordinate (`-3`).
    pub y: [u8; EC_FIELD_SIZE],
    /// COSE algorithm identifier (`3`): `-25` (`ECDH-ES+HKDF-256`) or `-7` (compat).
    pub algorithm: i64,
}

impl EcdhP256CoseKey {
    /// Construct a standard CTAP2 ECDH-ES+HKDF-256 P-256 COSE key from coordinates.
    pub const fn new(x: [u8; EC_FIELD_SIZE], y: [u8; EC_FIELD_SIZE]) -> Self {
        Self {
            x,
            y,
            algorithm: COSE_ALG_ECDH_ES_HKDF_256,
        }
    }

    /// Construct from an [`opensk::api::crypto::ecdh::PublicKey`].
    pub fn from_ecdh_public_key<C: Crypto>(pk: &<C::Ecdh as Ecdh>::PublicKey) -> Self {
        let mut x = [0u8; EC_FIELD_SIZE];
        let mut y = [0u8; EC_FIELD_SIZE];
        pk.to_coordinates(&mut x, &mut y);
        Self::new(x, y)
    }

    /// Convert into an [`opensk::api::crypto::ecdh::PublicKey`] for any [`Crypto`] backend.
    pub fn to_ecdh_public_key<C: Crypto>(&self) -> CtapResult<<C::Ecdh as Ecdh>::PublicKey> {
        <C::Ecdh as Ecdh>::PublicKey::from_coordinates(&self.x, &self.y)
            .ok_or(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)
    }
}

impl TryFrom<cbor::Value> for EcdhP256CoseKey {
    type Error = Ctap2StatusCode;

    fn try_from(cbor_value: cbor::Value) -> CtapResult<Self> {
        let map = cbor_value
            .extract_map()
            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
        destructure_cbor_map! {
            let {
                1 => key_type,
                3 => algorithm,
                -1 => curve,
                -2 => x_bytes,
                -3 => y_bytes,
            } = map;
        }

        let key_type = extract_integer(ok_or_missing(key_type)?)?;
        let algorithm = extract_integer(ok_or_missing(algorithm)?)?;
        let curve = extract_integer(ok_or_missing(curve)?)?;
        let x_bytes = extract_byte_string(ok_or_missing(x_bytes)?)?;
        let y_bytes = extract_byte_string(ok_or_missing(y_bytes)?)?;

        if key_type != COSE_KTY_EC2
            || curve != COSE_CRV_P256
            || (algorithm != COSE_ALG_ECDH_ES_HKDF_256 && algorithm != COSE_ALG_ES256)
        {
            return Err(Ctap2StatusCode::CTAP2_ERR_UNSUPPORTED_ALGORITHM);
        }

        let x: [u8; EC_FIELD_SIZE] = x_bytes
            .try_into()
            .map_err(|_| Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)?;
        let y: [u8; EC_FIELD_SIZE] = y_bytes
            .try_into()
            .map_err(|_| Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)?;

        Ok(Self { x, y, algorithm })
    }
}

impl From<EcdhP256CoseKey> for cbor::Value {
    fn from(key: EcdhP256CoseKey) -> Self {
        cbor_map_options! {
            1 => COSE_KTY_EC2,
            3 => key.algorithm,
            -1 => COSE_CRV_P256,
            -2 => key.x.to_vec(),
            -3 => key.y.to_vec(),
        }
    }
}

/// Parsed CTAP 2.2 Section 12.8 `hmac-secret-mc` authenticator extension input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HmacSecretMcInput {
    /// Key `1`: Platform P-256 ephemeral key-agreement public key.
    pub key_agreement: EcdhP256CoseKey,
    /// Key `2`: AES-256-CBC encrypted `salt1` (32 B) or `salt1 || salt2` (64 B),
    /// prefixed with a 16-byte random IV under PIN/UV Auth Protocol 2.
    pub salt_enc: Vec<u8>,
    /// Key `3`: `authenticate(sharedSecret, saltEnc)` (16 B for Protocol 1, 32 B for Protocol 2).
    pub salt_auth: Vec<u8>,
    /// Key `4`: Optional PIN/UV Auth Protocol version (`1` or `2`).
    ///
    /// Kept as `Option` so processing enforces CTAP 2.2 Section 12.7's exact rule:
    /// if absent and Protocol 1 is allowed, default to `V1`; if absent and Protocol 1
    /// is disabled (`strict-pin-v2`), return `CTAP2_ERR_PIN_AUTH_INVALID`.
    pub pin_uv_auth_protocol: Option<PinUvAuthProtocol>,
}

impl HmacSecretMcInput {
    /// Resolve the effective PIN/UV Auth Protocol per CTAP 2.2 Section 12.7 / 12.8.
    pub fn resolve_protocol(&self, allows_pin_protocol_v1: bool) -> CtapResult<PinUvAuthProtocol> {
        match self.pin_uv_auth_protocol {
            Some(PinUvAuthProtocol::V2) => Ok(PinUvAuthProtocol::V2),
            Some(PinUvAuthProtocol::V1) => {
                if allows_pin_protocol_v1 {
                    Ok(PinUvAuthProtocol::V1)
                } else {
                    Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)
                }
            }
            None => {
                if allows_pin_protocol_v1 {
                    Ok(PinUvAuthProtocol::V1)
                } else {
                    Err(Ctap2StatusCode::CTAP2_ERR_PIN_AUTH_INVALID)
                }
            }
        }
    }

    /// Encode this input as the CTAP 2.2 CBOR map value for the `"hmac-secret-mc"` extension.
    pub fn to_cbor(&self) -> cbor::Value {
        cbor_map_options! {
            1 => cbor::Value::from(self.key_agreement.clone()),
            2 => self.salt_enc.clone(),
            3 => self.salt_auth.clone(),
            4 => self.pin_uv_auth_protocol.map(|p| p as u64),
        }
    }
}

impl TryFrom<cbor::Value> for HmacSecretMcInput {
    type Error = Ctap2StatusCode;

    fn try_from(cbor_value: cbor::Value) -> CtapResult<Self> {
        let map = cbor_value
            .extract_map()
            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
        destructure_cbor_map! {
            let {
                1 => key_agreement,
                2 => salt_enc,
                3 => salt_auth,
                4 => pin_uv_auth_protocol,
            } = map;
        }

        let key_agreement = EcdhP256CoseKey::try_from(ok_or_missing(key_agreement)?)?;
        let salt_enc = extract_byte_string(ok_or_missing(salt_enc)?)?;
        let salt_auth = extract_byte_string(ok_or_missing(salt_auth)?)?;
        let pin_uv_auth_protocol = pin_uv_auth_protocol
            .map(PinUvAuthProtocol::try_from)
            .transpose()?;

        Ok(Self {
            key_agreement,
            salt_enc,
            salt_auth,
            pin_uv_auth_protocol,
        })
    }
}

/// Extract and validate `"hmac-secret-mc"` from a `MakeCredential` extensions CBOR map.
///
/// Enforces CTAP 2.2 Section 12.8's normative prerequisite:
/// if `"hmac-secret-mc"` is present, `"hmac-secret"` **MUST** also be present with
/// value `true`; otherwise returns `Err(CTAP2_ERR_MISSING_PARAMETER)`.
pub fn parse_from_make_credential_extensions(
    extensions_cbor: cbor::Value,
) -> CtapResult<Option<HmacSecretMcInput>> {
    let map = extensions_cbor
        .extract_map()
        .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
    destructure_cbor_map! {
        let {
            "hmac-secret" => hmac_secret,
            "hmac-secret-mc" => hmac_secret_mc,
        } = map;
    }

    let hmac_secret_enabled = match hmac_secret {
        Some(v) => v
            .extract_bool()
            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?,
        None => false,
    };

    match hmac_secret_mc {
        Some(mc_val) => {
            if !hmac_secret_enabled {
                return Err(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER);
            }
            Ok(Some(HmacSecretMcInput::try_from(mc_val)?))
        }
        None => Ok(None),
    }
}

/// Encode the encrypted `hmac-secret-mc` output as a CBOR map entry for `authData.extensions`.
pub fn encode_extension_output(encrypted_output: Vec<u8>) -> (cbor::Value, cbor::Value) {
    (
        cbor_text!(HMAC_SECRET_MC_EXTENSION_ID),
        cbor_bytes!(encrypted_output),
    )
}

/// Derive OpenSK's exact per-credential `CredRandom` (`CredRandomWithUV` / `CredRandomWithoutUV`).
///
/// Mirrors `opensk::ctap::CtapState::generate_cred_random` byte-for-byte:
/// ```text
/// salt = SHA-256(wrapped_private_key_bytes)
/// credRandom = HKDF-SHA-256(salt = salt, IKM = master_cred_random, info = b"credRandom", L = 32)
/// ```
/// so `hmac-secret-mc` during `MakeCredential` yields the **exact same 32-byte PRF output**
/// as `hmac-secret` during subsequent `GetAssertion` calls for the same credential and salt.
pub fn derive_opensk_cred_random<C: Crypto>(
    master_cred_random: &[u8; HASH_SIZE],
    wrapped_private_key_bytes: &[u8],
) -> Zeroizing<[u8; HASH_SIZE]> {
    let salt = C::Sha256::digest(wrapped_private_key_bytes);
    let mut output = Zeroizing::new([0u8; HASH_SIZE]);
    C::Hkdf256::hkdf_256(master_cred_random, &salt, OPENSK_CRED_RANDOM_INFO, &mut output);
    output
}

/// Decapsulated PIN/UV Auth Protocol 1 or 2 shared secret keys (scrubbed on drop).
enum DerivedSharedSecret {
    V1 {
        common_secret: Zeroizing<[u8; HASH_SIZE]>,
    },
    V2 {
        aes_key: Zeroizing<[u8; AES_KEY_SIZE]>,
        hmac_key: Zeroizing<[u8; HASH_SIZE]>,
    },
}

impl DerivedSharedSecret {
    fn decapsulate<C: Crypto>(
        sk: &<C::Ecdh as Ecdh>::SecretKey,
        peer_cose_key: &EcdhP256CoseKey,
        protocol: PinUvAuthProtocol,
    ) -> CtapResult<Self> {
        let peer_pk = peer_cose_key.to_ecdh_public_key::<C>()?;
        let shared = sk
            .diffie_hellman(&peer_pk)
            .ok_or(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)?;
        let mut z = Zeroizing::new([0u8; EC_FIELD_SIZE]);
        shared.raw_secret_bytes(&mut z);
        Ok(Self::from_raw_ecdh_secret::<C>(&z, protocol))
    }

    fn from_raw_ecdh_secret<C: Crypto>(
        z: &[u8; EC_FIELD_SIZE],
        protocol: PinUvAuthProtocol,
    ) -> Self {
        match protocol {
            PinUvAuthProtocol::V1 => {
                let mut common_secret = Zeroizing::new([0u8; HASH_SIZE]);
                C::Sha256::digest_mut(z, &mut common_secret);
                Self::V1 { common_secret }
            }
            PinUvAuthProtocol::V2 => {
                let mut aes_key = Zeroizing::new([0u8; AES_KEY_SIZE]);
                C::Hkdf256::hkdf_empty_salt_256(z, CTAP2_V2_AES_INFO, &mut aes_key);
                let mut hmac_key = Zeroizing::new([0u8; HASH_SIZE]);
                C::Hkdf256::hkdf_empty_salt_256(z, CTAP2_V2_HMAC_INFO, &mut hmac_key);
                Self::V2 { aes_key, hmac_key }
            }
        }
    }

    fn verify<C: Crypto>(&self, message: &[u8], signature: &[u8]) -> CtapResult<()> {
        match self {
            Self::V1 { common_secret } => {
                let mac: &[u8; TRUNCATED_HMAC_SIZE] = signature
                    .try_into()
                    .map_err(|_| Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)?;
                if C::Hmac256::verify_truncated_left(common_secret, message, mac) {
                    Ok(())
                } else {
                    Err(Ctap2StatusCode::CTAP2_ERR_PIN_AUTH_INVALID)
                }
            }
            Self::V2 { hmac_key, .. } => {
                let mac: &[u8; HASH_SIZE] = signature
                    .try_into()
                    .map_err(|_| Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)?;
                if C::Hmac256::verify(hmac_key, message, mac) {
                    Ok(())
                } else {
                    Err(Ctap2StatusCode::CTAP2_ERR_PIN_AUTH_INVALID)
                }
            }
        }
    }

    fn authenticate<C: Crypto>(&self, message: &[u8]) -> Vec<u8> {
        let mut mac = Zeroizing::new([0u8; HASH_SIZE]);
        match self {
            Self::V1 { common_secret } => {
                C::Hmac256::mac(common_secret, message, &mut mac);
                mac[..TRUNCATED_HMAC_SIZE].to_vec()
            }
            Self::V2 { hmac_key, .. } => {
                C::Hmac256::mac(hmac_key, message, &mut mac);
                mac.to_vec()
            }
        }
    }

    fn decrypt<C: Crypto>(&self, ciphertext: &[u8]) -> CtapResult<Zeroizing<Vec<u8>>> {
        if !ciphertext.len().is_multiple_of(AES_BLOCK_SIZE) {
            return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER);
        }
        match self {
            Self::V1 { common_secret } => {
                let aes = C::Aes256::new(common_secret);
                let mut plaintext = Zeroizing::new(ciphertext.to_vec());
                aes.decrypt_cbc(&[0u8; AES_BLOCK_SIZE], &mut plaintext);
                Ok(plaintext)
            }
            Self::V2 { aes_key, .. } => {
                if ciphertext.len() < AES_BLOCK_SIZE {
                    return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER);
                }
                let (iv_slice, ct) = ciphertext.split_at(AES_BLOCK_SIZE);
                let iv: &[u8; AES_BLOCK_SIZE] = iv_slice
                    .try_into()
                    .map_err(|_| Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)?;
                let aes = C::Aes256::new(aes_key);
                let mut plaintext = Zeroizing::new(ct.to_vec());
                aes.decrypt_cbc(iv, &mut plaintext);
                Ok(plaintext)
            }
        }
    }

    fn encrypt<C: Crypto, R: Rng>(&self, rng: &mut R, plaintext: &[u8]) -> CtapResult<Vec<u8>> {
        if !plaintext.len().is_multiple_of(AES_BLOCK_SIZE) {
            return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER);
        }
        match self {
            Self::V1 { common_secret } => {
                let aes = C::Aes256::new(common_secret);
                let mut out = plaintext.to_vec();
                aes.encrypt_cbc(&[0u8; AES_BLOCK_SIZE], &mut out);
                Ok(out)
            }
            Self::V2 { aes_key, .. } => {
                let aes = C::Aes256::new(aes_key);
                let mut iv = [0u8; AES_BLOCK_SIZE];
                rng.fill_bytes(&mut iv);
                let mut out = Vec::with_capacity(AES_BLOCK_SIZE + plaintext.len());
                out.extend_from_slice(&iv);
                out.extend_from_slice(plaintext);
                aes.encrypt_cbc(&iv, &mut out[AES_BLOCK_SIZE..]);
                Ok(out)
            }
        }
    }
}

/// Process a CTAP 2.2 Section 12.8 `hmac-secret-mc` request on the authenticator side.
///
/// Steps (CTAP 2.2 Sections 12.7 & 12.8):
/// 1. Resolve `pinUvAuthProtocol` (respecting `allows_pin_protocol_v1`).
/// 2. `decapsulate(authenticator_key_agreement, input.key_agreement)` -> `shared_secret`.
/// 3. `verify(shared_secret, input.salt_enc, input.salt_auth)` -> `CTAP2_ERR_PIN_AUTH_INVALID` on mismatch.
/// 4. `decrypt(shared_secret, input.salt_enc)` -> must be 32 B (`salt1`) or 64 B (`salt1 || salt2`),
///    else `CTAP1_ERR_INVALID_PARAMETER`.
/// 5. Compute `output1 = HMAC-SHA-256(cred_random, salt1)` and, if 64 B,
///    `output2 = HMAC-SHA-256(cred_random, salt2)`.
/// 6. Return `encrypt(shared_secret, output1 [|| output2])` (scrubbing all intermediate secrets).
pub fn process_hmac_secret_mc<C: Crypto, R: Rng>(
    authenticator_key_agreement: &<C::Ecdh as Ecdh>::SecretKey,
    rng: &mut R,
    input: &HmacSecretMcInput,
    cred_random: &[u8; HASH_SIZE],
    allows_pin_protocol_v1: bool,
) -> CtapResult<Vec<u8>> {
    let protocol = input.resolve_protocol(allows_pin_protocol_v1)?;
    let shared_secret =
        DerivedSharedSecret::decapsulate::<C>(authenticator_key_agreement, &input.key_agreement, protocol)?;
    shared_secret.verify::<C>(&input.salt_enc, &input.salt_auth)?;

    let decrypted_salts = shared_secret.decrypt::<C>(&input.salt_enc)?;
    if decrypted_salts.len() != SALT_LEN && decrypted_salts.len() != TWO_SALTS_LEN {
        return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER);
    }

    let mut output = Zeroizing::new(vec![0u8; decrypted_salts.len()]);
    let mut out1 = [0u8; HASH_SIZE];
    C::Hmac256::mac(cred_random, &decrypted_salts[..SALT_LEN], &mut out1);
    output[..HASH_SIZE].copy_from_slice(&out1);
    out1.zeroize();

    if decrypted_salts.len() == TWO_SALTS_LEN {
        let mut out2 = [0u8; HASH_SIZE];
        C::Hmac256::mac(cred_random, &decrypted_salts[SALT_LEN..], &mut out2);
        output[HASH_SIZE..].copy_from_slice(&out2);
        out2.zeroize();
    }

    shared_secret.encrypt::<C, R>(rng, &output)
}

/// Platform/client-side helper: build an [`HmacSecretMcInput`] encrypted to the
/// authenticator's key-agreement public key (`authenticatorClientPIN.getKeyAgreement`).
///
/// Useful for host client tooling and end-to-end interoperability tests.
pub fn encapsulate_hmac_secret_input<C: Crypto, R: Rng>(
    platform_sk: &<C::Ecdh as Ecdh>::SecretKey,
    authenticator_pk: &EcdhP256CoseKey,
    rng: &mut R,
    protocol: PinUvAuthProtocol,
    salt1: &[u8; SALT_LEN],
    salt2: Option<&[u8; SALT_LEN]>,
    omit_protocol_field: bool,
) -> CtapResult<HmacSecretMcInput> {
    let shared_secret =
        DerivedSharedSecret::decapsulate::<C>(platform_sk, authenticator_pk, protocol)?;

    let mut plain_salts = Zeroizing::new(Vec::with_capacity(if salt2.is_some() {
        TWO_SALTS_LEN
    } else {
        SALT_LEN
    }));
    plain_salts.extend_from_slice(salt1);
    if let Some(s2) = salt2 {
        plain_salts.extend_from_slice(s2);
    }

    let salt_enc = shared_secret.encrypt::<C, R>(rng, &plain_salts)?;
    let salt_auth = shared_secret.authenticate::<C>(&salt_enc);
    let platform_pk = EcdhP256CoseKey::from_ecdh_public_key::<C>(&platform_sk.public_key());

    Ok(HmacSecretMcInput {
        key_agreement: platform_pk,
        salt_enc,
        salt_auth,
        pin_uv_auth_protocol: if omit_protocol_field {
            None
        } else {
            Some(protocol)
        },
    })
}

/// Platform/client-side helper: decrypt the authenticator's encrypted `hmac-secret-mc`
/// (or `hmac-secret`) extension output back into `(output1, Option<output2>)`.
pub fn decrypt_hmac_secret_output<C: Crypto>(
    platform_sk: &<C::Ecdh as Ecdh>::SecretKey,
    authenticator_pk: &EcdhP256CoseKey,
    protocol: PinUvAuthProtocol,
    encrypted_output: &[u8],
) -> CtapResult<([u8; HASH_SIZE], Option<[u8; HASH_SIZE]>)> {
    let shared_secret =
        DerivedSharedSecret::decapsulate::<C>(platform_sk, authenticator_pk, protocol)?;
    let plaintext = shared_secret.decrypt::<C>(encrypted_output)?;
    match plaintext.len() {
        SALT_LEN => {
            let mut out1 = [0u8; HASH_SIZE];
            out1.copy_from_slice(&plaintext[..HASH_SIZE]);
            Ok((out1, None))
        }
        TWO_SALTS_LEN => {
            let mut out1 = [0u8; HASH_SIZE];
            let mut out2 = [0u8; HASH_SIZE];
            out1.copy_from_slice(&plaintext[..HASH_SIZE]);
            out2.copy_from_slice(&plaintext[HASH_SIZE..]);
            Ok((out1, Some(out2)))
        }
        _ => Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER),
    }
}

fn ok_or_missing(val: Option<cbor::Value>) -> CtapResult<cbor::Value> {
    val.ok_or(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)
}

fn extract_integer(val: cbor::Value) -> CtapResult<i64> {
    val.extract_integer()
        .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)
}

fn extract_byte_string(val: cbor::Value) -> CtapResult<Vec<u8>> {
    val.extract_byte_string()
        .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use opensk::api::crypto::software_crypto::SoftwareCrypto;
    use opensk::api::rng::rand_core::{Infallible, TryCryptoRng, TryRng};
    use sk_cbor::{cbor_bool, cbor_map};

    type SoftEcdhSk = <<SoftwareCrypto as Crypto>::Ecdh as Ecdh>::SecretKey;

    struct TestRng(u64);

    impl TestRng {
        fn new(seed: u64) -> Self {
            Self(seed)
        }
    }

    impl TryRng for TestRng {
        type Error = Infallible;

        fn try_next_u32(&mut self) -> Result<u32, Infallible> {
            Ok(self.try_next_u64()? as u32)
        }

        fn try_next_u64(&mut self) -> Result<u64, Infallible> {
            // SplitMix64 deterministic PRNG for unit tests only.
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            Ok(z ^ (z >> 31))
        }

        fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Infallible> {
            for chunk in dest.chunks_mut(8) {
                let bytes = self.try_next_u64()?.to_le_bytes();
                chunk.copy_from_slice(&bytes[..chunk.len()]);
            }
            Ok(())
        }
    }

    impl TryCryptoRng for TestRng {}
    impl Rng for TestRng {}

    #[test]
    fn hmac_secret_mc_v1_and_v2_single_and_dual_salt_roundtrip() {
        let mut rng = TestRng::new(0xC7A2_2026_0001);
        let auth_sk = SoftEcdhSk::random(&mut rng);
        let auth_pk = EcdhP256CoseKey::from_ecdh_public_key::<SoftwareCrypto>(&auth_sk.public_key());
        let plat_sk = SoftEcdhSk::random(&mut rng);

        let master_cred_random = [0x42u8; 32];
        let wrapped_priv = [0x99u8; 64];
        let cred_random =
            derive_opensk_cred_random::<SoftwareCrypto>(&master_cred_random, &wrapped_priv);

        let salt1 = [0x11u8; 32];
        let salt2 = [0x22u8; 32];

        let mut expected_out1 = [0u8; 32];
        let mut expected_out2 = [0u8; 32];
        <SoftwareCrypto as Crypto>::Hmac256::mac(&cred_random, &salt1, &mut expected_out1);
        <SoftwareCrypto as Crypto>::Hmac256::mac(&cred_random, &salt2, &mut expected_out2);

        for protocol in [PinUvAuthProtocol::V1, PinUvAuthProtocol::V2] {
            // 1-salt case (32 B plaintext -> 32 B v1 / 48 B v2 ciphertext).
            let input_1 = encapsulate_hmac_secret_input::<SoftwareCrypto, _>(
                &plat_sk,
                &auth_pk,
                &mut rng,
                protocol,
                &salt1,
                None,
                false,
            )
            .unwrap();
            // Roundtrip through CBOR parser.
            let parsed_1 = HmacSecretMcInput::try_from(input_1.to_cbor()).unwrap();
            assert_eq!(parsed_1, input_1);

            let enc_out_1 = process_hmac_secret_mc::<SoftwareCrypto, _>(
                &auth_sk,
                &mut rng,
                &parsed_1,
                &cred_random,
                true,
            )
            .unwrap();
            let expected_len_1 = match protocol {
                PinUvAuthProtocol::V1 => 32,
                PinUvAuthProtocol::V2 => 48,
            };
            assert_eq!(enc_out_1.len(), expected_len_1);

            let (out1, out2) = decrypt_hmac_secret_output::<SoftwareCrypto>(
                &plat_sk,
                &auth_pk,
                protocol,
                &enc_out_1,
            )
            .unwrap();
            assert_eq!(out1, expected_out1);
            assert!(out2.is_none());

            // 2-salt case (64 B plaintext -> 64 B v1 / 80 B v2 ciphertext).
            let input_2 = encapsulate_hmac_secret_input::<SoftwareCrypto, _>(
                &plat_sk,
                &auth_pk,
                &mut rng,
                protocol,
                &salt1,
                Some(&salt2),
                false,
            )
            .unwrap();
            let parsed_2 = HmacSecretMcInput::try_from(input_2.to_cbor()).unwrap();
            let enc_out_2 = process_hmac_secret_mc::<SoftwareCrypto, _>(
                &auth_sk,
                &mut rng,
                &parsed_2,
                &cred_random,
                true,
            )
            .unwrap();
            let expected_len_2 = match protocol {
                PinUvAuthProtocol::V1 => 64,
                PinUvAuthProtocol::V2 => 80,
            };
            assert_eq!(enc_out_2.len(), expected_len_2);

            let (out1, out2) = decrypt_hmac_secret_output::<SoftwareCrypto>(
                &plat_sk,
                &auth_pk,
                protocol,
                &enc_out_2,
            )
            .unwrap();
            assert_eq!(out1, expected_out1);
            assert_eq!(out2, Some(expected_out2));
        }
    }

    #[test]
    fn hmac_secret_mc_rejects_bad_salt_auth_and_bad_lengths() {
        let mut rng = TestRng::new(0xC7A2_2026_0002);
        let auth_sk = SoftEcdhSk::random(&mut rng);
        let auth_pk = EcdhP256CoseKey::from_ecdh_public_key::<SoftwareCrypto>(&auth_sk.public_key());
        let plat_sk = SoftEcdhSk::random(&mut rng);
        let cred_random = [0xABu8; 32];
        let salt1 = [0x33u8; 32];

        for protocol in [PinUvAuthProtocol::V1, PinUvAuthProtocol::V2] {
            let mut bad_mac = encapsulate_hmac_secret_input::<SoftwareCrypto, _>(
                &plat_sk,
                &auth_pk,
                &mut rng,
                protocol,
                &salt1,
                None,
                false,
            )
            .unwrap();
            bad_mac.salt_auth[0] ^= 0xFF;
            assert_eq!(
                process_hmac_secret_mc::<SoftwareCrypto, _>(
                    &auth_sk,
                    &mut rng,
                    &bad_mac,
                    &cred_random,
                    true,
                ),
                Err(Ctap2StatusCode::CTAP2_ERR_PIN_AUTH_INVALID)
            );

            // Wrong saltAuth length -> CTAP1_ERR_INVALID_PARAMETER.
            let mut short_mac = bad_mac.clone();
            short_mac.salt_auth.pop();
            assert_eq!(
                process_hmac_secret_mc::<SoftwareCrypto, _>(
                    &auth_sk,
                    &mut rng,
                    &short_mac,
                    &cred_random,
                    true,
                ),
                Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)
            );

            // Valid MAC over invalid saltEnc plaintext length (16 B instead of 32/64 B).
            let shared = DerivedSharedSecret::decapsulate::<SoftwareCrypto>(
                &plat_sk, &auth_pk, protocol,
            )
            .unwrap();
            let bad_enc = shared.encrypt::<SoftwareCrypto, _>(&mut rng, &[0x55u8; 16]).unwrap();
            let valid_auth_over_bad_len = shared.authenticate::<SoftwareCrypto>(&bad_enc);
            let bad_len_input = HmacSecretMcInput {
                key_agreement: EcdhP256CoseKey::from_ecdh_public_key::<SoftwareCrypto>(
                    &plat_sk.public_key(),
                ),
                salt_enc: bad_enc,
                salt_auth: valid_auth_over_bad_len,
                pin_uv_auth_protocol: Some(protocol),
            };
            assert_eq!(
                process_hmac_secret_mc::<SoftwareCrypto, _>(
                    &auth_sk,
                    &mut rng,
                    &bad_len_input,
                    &cred_random,
                    true,
                ),
                Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)
            );
        }
    }

    #[test]
    fn hmac_secret_mc_protocol_v1_omission_and_strict_v2_rules() {
        let mut rng = TestRng::new(0xC7A2_2026_0003);
        let auth_sk = SoftEcdhSk::random(&mut rng);
        let auth_pk = EcdhP256CoseKey::from_ecdh_public_key::<SoftwareCrypto>(&auth_sk.public_key());
        let plat_sk = SoftEcdhSk::random(&mut rng);
        let cred_random = [0x77u8; 32];
        let salt1 = [0x44u8; 32];

        // Protocol field omitted: defaults to V1 when V1 is allowed.
        let omitted_v1 = encapsulate_hmac_secret_input::<SoftwareCrypto, _>(
            &plat_sk,
            &auth_pk,
            &mut rng,
            PinUvAuthProtocol::V1,
            &salt1,
            None,
            true,
        )
        .unwrap();
        assert!(omitted_v1.pin_uv_auth_protocol.is_none());
        assert!(
            process_hmac_secret_mc::<SoftwareCrypto, _>(
                &auth_sk,
                &mut rng,
                &omitted_v1,
                &cred_random,
                true,
            )
            .is_ok()
        );

        // Per CTAP 2.2 Section 12.7: absent pinUvAuthProtocol when V1 unsupported -> CTAP2_ERR_PIN_AUTH_INVALID.
        assert_eq!(
            process_hmac_secret_mc::<SoftwareCrypto, _>(
                &auth_sk,
                &mut rng,
                &omitted_v1,
                &cred_random,
                false,
            ),
            Err(Ctap2StatusCode::CTAP2_ERR_PIN_AUTH_INVALID)
        );

        // Explicit V1 when V1 unsupported -> CTAP1_ERR_INVALID_PARAMETER.
        let mut explicit_v1 = omitted_v1;
        explicit_v1.pin_uv_auth_protocol = Some(PinUvAuthProtocol::V1);
        assert_eq!(
            process_hmac_secret_mc::<SoftwareCrypto, _>(
                &auth_sk,
                &mut rng,
                &explicit_v1,
                &cred_random,
                false,
            ),
            Err(Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER)
        );
    }

    #[test]
    fn make_credential_requires_hmac_secret_true_alongside_hmac_secret_mc() {
        let mut rng = TestRng::new(0xC7A2_2026_0004);
        let auth_sk = SoftEcdhSk::random(&mut rng);
        let auth_pk = EcdhP256CoseKey::from_ecdh_public_key::<SoftwareCrypto>(&auth_sk.public_key());
        let plat_sk = SoftEcdhSk::random(&mut rng);
        let input = encapsulate_hmac_secret_input::<SoftwareCrypto, _>(
            &plat_sk,
            &auth_pk,
            &mut rng,
            PinUvAuthProtocol::V2,
            &[0x5A; 32],
            None,
            false,
        )
        .unwrap();

        // Missing "hmac-secret" -> CTAP2_ERR_MISSING_PARAMETER.
        let missing_prereq = cbor_map! {
            "hmac-secret-mc" => input.to_cbor(),
        };
        assert_eq!(
            parse_from_make_credential_extensions(missing_prereq),
            Err(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)
        );

        // "hmac-secret": false -> CTAP2_ERR_MISSING_PARAMETER.
        let false_prereq = cbor_map! {
            "hmac-secret" => cbor_bool!(false),
            "hmac-secret-mc" => input.to_cbor(),
        };
        assert_eq!(
            parse_from_make_credential_extensions(false_prereq),
            Err(Ctap2StatusCode::CTAP2_ERR_MISSING_PARAMETER)
        );

        // "hmac-secret": true -> Ok(Some(input)).
        let valid = cbor_map! {
            "hmac-secret" => cbor_bool!(true),
            "hmac-secret-mc" => input.to_cbor(),
        };
        assert_eq!(parse_from_make_credential_extensions(valid), Ok(Some(input)));

        // Neither present -> Ok(None).
        let empty = cbor_map! {};
        assert_eq!(parse_from_make_credential_extensions(empty), Ok(None));
    }
}
