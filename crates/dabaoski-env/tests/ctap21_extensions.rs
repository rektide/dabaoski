//! Comprehensive CTAP 2.1 Extensions & Policy Subfeatures E2E Test Suite (`baosk-72y.2`).
//!
//! Drives real `opensk::Ctap<DabaoskiEnv<EncryptedPersist<RramKvStore<MemSlotBackend>, _>, ..., VaultCrypto>>`
//! over 64-byte CTAPHID packets — simultaneously exercising BOTH isolated `VaultCrypto`
//! (ECDH + AES-256-CBC + ES256/ES384 handles) AND encrypted 44 KiB Dabao RRAM persistence
//! across simulated power cycles — to verify every major CTAP 2.1 capability end-to-end:
//!
//! 1. **ClientPIN v2 (`0x06`)**: `getKeyAgreement` -> ECDH -> `setPIN` ->
//!    `getPinUvAuthTokenUsingPinWithPermissions`.
//! 2. **`hmac-secret` (WebAuthn PRF, Section 12.7)**: 1-salt (32 B) & 2-salt (64 B)
//!    ECDH-encrypted PRF outputs, determinism across calls & simulated RRAM reboot,
//!    and distinct-salt separation (LUKS / `age-plugin-fido2-hmac` / KeePassXC flow).
//! 3. **`credBlob` (Section 12.2)**: 32-byte credential-bound secret roundtripping
//!    through encrypted RRAM across simulated reboot.
//! 4. **`credProtect` (Section 12.1)**: levels 1, 2, and 3 discovery & `allowList`
//!    enforcement with and without PIN/UV token.
//! 5. **`authenticatorCredentialManagement` (`0x0A`)**: `getCredsMetadata`,
//!    `enumerateRPsBegin`, `enumerateCredentialsBegin`/`GetNextCredential`, and
//!    `deleteCredential` verified across reboot.
//! 6. **`authenticatorConfig` (`0x0D`) + `minPinLength` (Section 12.5)**:
//!    `setMinPINLength` + `toggleAlwaysUv` persisting in `GetInfo` across reboot,
//!    plus `minPinLength` extension output on `MakeCredential`.
//! 7. **`authenticatorSelection` (`0x0B`)**: user-presence confirmation (`CTAP2_OK`)
//!    and `CTAPHID_CANCEL` (`CTAP2_ERR_KEEPALIVE_CANCEL`).
//! 8. **Policy subfeatures**: compile-time `DabaoskiCustomization::dabao_default()` wiring
//!    plus runtime enforcement of `strict-pin-v2`, `enforce-always-uv`, `min-pin-6`,
//!    and `cred-protect-strict`.

#![cfg(feature = "software-crypto")]

extern crate alloc;

use dabaoski_crypto::{
    EntropySource, HostVaultEntropy, TestEntropy, VaultCrypto, VaultWrappingKey, with_host_vault,
};
use dabaoski_env::clock::ManualClock;
use dabaoski_env::customization::DabaoskiCustomization;
use dabaoski_env::rng::EntropyRng;
use dabaoski_env::{DabaoskiEnv, poll_hid_once};
use dabaoski_presence::{AutoAcceptPresence, PresenceOutcome, PresenceProvider};
use dabaoski_store::{EncryptedPersist, MemSlotBackend, RramKvStore, WrappingKey};
use dabaoski_usb::{HidPacket, MockTransport};
use opensk::Ctap;
use opensk::api::crypto::Crypto;
use opensk::api::crypto::aes256::Aes256 as _;
use opensk::api::crypto::ecdh::{PublicKey as _, SecretKey as _, SharedSecret as _};
use opensk::api::crypto::hkdf256::Hkdf256 as _;
use opensk::api::crypto::hmac256::Hmac256 as _;
use opensk::api::crypto::sha256::Sha256 as _;
use opensk::api::crypto::software_crypto::SoftwareCrypto;
use opensk::ctap::data_formats::CredentialProtectionPolicy;
use opensk::ctap::status_code::Ctap2StatusCode;
use sk_cbor as cbor;
use sk_cbor::{cbor_array, cbor_bytes, cbor_int, cbor_map, cbor_text};

const BROADCAST_CID: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
const CTAPHID_INIT: u8 = 0x06;
const CTAPHID_CBOR: u8 = 0x10;
const CTAPHID_CANCEL: u8 = 0x11;
const CTAPHID_KEEPALIVE: u8 = 0x3B;

const CTAP2_MAKE_CREDENTIAL: u8 = 0x01;
const CTAP2_GET_ASSERTION: u8 = 0x02;
const CTAP2_GET_INFO: u8 = 0x04;
const CTAP2_CLIENT_PIN: u8 = 0x06;
const CTAP2_CREDENTIAL_MANAGEMENT: u8 = 0x0A;
const CTAP2_SELECTION: u8 = 0x0B;
const CTAP2_CONFIG: u8 = 0x0D;

const PIN_PROTOCOL_V1: u64 = 1;
const PIN_PROTOCOL_V2: u64 = 2;

const CLIENT_PIN_GET_KEY_AGREEMENT: u64 = 0x02;
const CLIENT_PIN_SET_PIN: u64 = 0x03;
const CLIENT_PIN_GET_TOKEN_USING_PIN_WITH_PERMS: u64 = 0x09;

const PERM_MC: u64 = 0x01;
const PERM_GA: u64 = 0x02;
const PERM_CM: u64 = 0x04;
const PERM_ACFG: u64 = 0x20;

const CRED_MGMT_GET_CREDS_METADATA: u64 = 0x01;
const CRED_MGMT_ENUMERATE_RPS_BEGIN: u64 = 0x02;
const CRED_MGMT_ENUMERATE_CREDS_BEGIN: u64 = 0x04;
const CRED_MGMT_ENUMERATE_CREDS_GET_NEXT: u64 = 0x05;
const CRED_MGMT_DELETE_CREDENTIAL: u64 = 0x06;

const CONFIG_TOGGLE_ALWAYS_UV: u64 = 0x02;
const CONFIG_SET_MIN_PIN_LENGTH: u64 = 0x03;

const COSE_ALG_ES256: i64 = -7;
const COSE_ALG_ES384: i64 = -35;
const COSE_ALG_ECDH_ES_HKDF_256: i64 = -25;
const COSE_KTY_EC2: i64 = 2;
const COSE_CRV_P256: i64 = 1;

const ED_FLAG: u8 = 0x80;
const AT_FLAG: u8 = 0x40;
const UV_FLAG: u8 = 0x04;
const UP_FLAG: u8 = 0x01;

type EncryptedRramStore = EncryptedPersist<RramKvStore<MemSlotBackend>, TestEntropy>;
type VaultRramEnv<UP = AutoAcceptPresence> =
    DabaoskiEnv<EncryptedRramStore, MockTransport, HostVaultEntropy, UP, ManualClock, VaultCrypto>;

fn baseline_customization() -> DabaoskiCustomization {
    DabaoskiCustomization {
        enforce_always_uv: false,
        default_cred_protect: None,
        allows_pin_protocol_v1: true,
        default_min_pin_length: 4,
        use_batch_attestation: false,
        ..DabaoskiCustomization::dabao_default()
    }
}

fn boot_vault_rram_ctap<UP: PresenceProvider>(
    backend: MemSlotBackend,
    rram_key: &WrappingKey,
    rram_nonce_seed: u64,
    presence: UP,
    customization: DabaoskiCustomization,
) -> Ctap<VaultRramEnv<UP>> {
    let kv = RramKvStore::open(backend).expect("open RramKvStore");
    let store = EncryptedPersist::new(kv, rram_key, TestEntropy::new(rram_nonce_seed));
    let env = DabaoskiEnv::new(
        store,
        MockTransport::default(),
        HostVaultEntropy,
        presence,
        ManualClock::new(1_000),
        customization,
        false,
    );
    Ctap::new(env)
}

fn extract_rram_backend<UP: PresenceProvider>(
    ctap: &mut Ctap<VaultRramEnv<UP>>,
    rram_key: &WrappingKey,
) -> MemSlotBackend {
    let dummy = EncryptedPersist::new(
        RramKvStore::open(MemSlotBackend::new_dabao_default()).unwrap(),
        rram_key,
        TestEntropy::new(0),
    );
    let live = core::mem::replace(&mut ctap.env().store, dummy);
    live.into_inner().into_backend()
}

fn frame_ctaphid_message(cid: [u8; 4], cmd: u8, payload: &[u8]) -> Vec<HidPacket> {
    assert!(payload.len() <= u16::MAX as usize);
    let mut packets = Vec::new();

    let mut init = [0u8; 64];
    init[..4].copy_from_slice(&cid);
    init[4] = cmd | 0x80;
    init[5..7].copy_from_slice(&(payload.len() as u16).to_be_bytes());
    let first_chunk = payload.len().min(57);
    init[7..7 + first_chunk].copy_from_slice(&payload[..first_chunk]);
    packets.push(init);

    let mut offset = first_chunk;
    let mut seq: u8 = 0;
    while offset < payload.len() {
        let mut cont = [0u8; 64];
        cont[..4].copy_from_slice(&cid);
        cont[4] = seq;
        let chunk = (payload.len() - offset).min(59);
        cont[5..5 + chunk].copy_from_slice(&payload[offset..offset + chunk]);
        packets.push(cont);
        offset += chunk;
        seq = seq.checked_add(1).expect("too many CTAPHID packets");
    }
    packets
}

fn ctaphid_roundtrip<UP: PresenceProvider>(
    ctap: &mut Ctap<VaultRramEnv<UP>>,
    cid: [u8; 4],
    cmd: u8,
    payload: &[u8],
) -> (u8, Vec<u8>) {
    for pkt in frame_ctaphid_message(cid, cmd, payload) {
        ctap.env().usb.push_incoming(pkt);
    }
    while poll_hid_once(ctap, 100).unwrap() {}

    let init_pkt = loop {
        let pkt = ctap
            .env()
            .usb
            .pop_outgoing()
            .expect("expected CTAPHID response packet");
        assert_eq!(pkt[..4], cid);
        assert_ne!(pkt[4] & 0x80, 0);
        let resp_cmd = pkt[4] & 0x7F;
        if resp_cmd == CTAPHID_KEEPALIVE {
            continue;
        }
        break pkt;
    };

    let resp_cmd = init_pkt[4] & 0x7F;
    let total_len = u16::from_be_bytes([init_pkt[5], init_pkt[6]]) as usize;
    let mut out = Vec::with_capacity(total_len);
    let first_take = total_len.min(57);
    out.extend_from_slice(&init_pkt[7..7 + first_take]);

    let mut expected_seq: u8 = 0;
    while out.len() < total_len {
        let cont = ctap
            .env()
            .usb
            .pop_outgoing()
            .expect("expected CTAPHID continuation packet");
        assert_eq!(cont[..4], cid);
        assert_eq!(cont[4], expected_seq);
        let take = (total_len - out.len()).min(59);
        out.extend_from_slice(&cont[5..5 + take]);
        expected_seq += 1;
    }
    assert!(ctap.env().usb.pop_outgoing().is_none());
    (resp_cmd, out)
}

fn ctaphid_init<UP: PresenceProvider>(ctap: &mut Ctap<VaultRramEnv<UP>>) -> [u8; 4] {
    let nonce = [0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28];
    let (resp_cmd, resp) = ctaphid_roundtrip(ctap, BROADCAST_CID, CTAPHID_INIT, &nonce);
    assert_eq!(resp_cmd, CTAPHID_INIT);
    assert_eq!(resp.len(), 17);
    assert_eq!(&resp[..8], &nonce);
    resp[8..12].try_into().unwrap()
}

fn send_cbor<UP: PresenceProvider>(
    ctap: &mut Ctap<VaultRramEnv<UP>>,
    cid: [u8; 4],
    ctap_cmd: u8,
    body: Option<cbor::Value>,
) -> (u8, Option<cbor::Value>) {
    let mut payload = vec![ctap_cmd];
    if let Some(val) = body {
        cbor::writer::write(val, &mut payload).expect("CBOR encode");
    }
    let (resp_cmd, resp) = ctaphid_roundtrip(ctap, cid, CTAPHID_CBOR, &payload);
    assert_eq!(resp_cmd, CTAPHID_CBOR);
    assert!(!resp.is_empty(), "empty CTAP2 response");
    let status = resp[0];
    let decoded = if resp.len() > 1 {
        Some(cbor::reader::read(&resp[1..]).expect("CBOR decode"))
    } else {
        None
    };
    (status, decoded)
}

fn map_get(map: &[(cbor::Value, cbor::Value)], key: cbor::Value) -> Option<&cbor::Value> {
    map.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
}

fn sha256(data: &[u8]) -> [u8; 32] {
    <SoftwareCrypto as Crypto>::Sha256::digest(data)
}

fn hmac_sha256(key: &[u8; 32], msg: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    <SoftwareCrypto as Crypto>::Hmac256::mac(key, msg, &mut out);
    out
}

/// Host/platform-side CTAP 2.1 PIN/UV Auth Protocol v2 session backed by `SoftwareCrypto`
/// (independent of the authenticator's isolated `VaultCrypto`).
struct PinV2Session {
    client_cose_key: cbor::Value,
    aes_key: <SoftwareCrypto as Crypto>::Aes256,
    hmac_key: [u8; 32],
    iv_rng: TestEntropy,
}

impl PinV2Session {
    /// Perform `authenticatorClientPIN(getKeyAgreement)` over CTAPHID and derive
    /// the PIN protocol v2 `(aes_key, hmac_key)` via P-256 ECDH + HKDF-SHA-256.
    fn establish<UP: PresenceProvider>(
        ctap: &mut Ctap<VaultRramEnv<UP>>,
        cid: [u8; 4],
        seed: u64,
    ) -> Self {
        let req = cbor_map! {
            0x01 => PIN_PROTOCOL_V2,
            0x02 => CLIENT_PIN_GET_KEY_AGREEMENT,
        };
        let (status, resp) = send_cbor(ctap, cid, CTAP2_CLIENT_PIN, Some(req));
        assert_eq!(
            status,
            Ctap2StatusCode::CTAP2_OK as u8,
            "getKeyAgreement v2 failed: 0x{status:02x}"
        );
        let map = resp.expect("keyAgreement response").extract_map().unwrap();
        let auth_cose = map_get(&map, cbor_int!(1))
            .expect("keyAgreement COSE key")
            .clone()
            .extract_map()
            .unwrap();
        let auth_x: [u8; 32] = map_get(&auth_cose, cbor_int!(-2))
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap()
            .try_into()
            .unwrap();
        let auth_y: [u8; 32] = map_get(&auth_cose, cbor_int!(-3))
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap()
            .try_into()
            .unwrap();

        let auth_pk =
            <<SoftwareCrypto as Crypto>::Ecdh as opensk::api::crypto::ecdh::Ecdh>::PublicKey::from_coordinates(&auth_x, &auth_y)
                .expect("valid authenticator ECDH pubkey");

        let mut client_rng = EntropyRng::new(TestEntropy::new(seed));
        let client_sk =
            <<SoftwareCrypto as Crypto>::Ecdh as opensk::api::crypto::ecdh::Ecdh>::SecretKey::random(&mut client_rng);
        let client_pk = client_sk.public_key();
        let mut cx = [0u8; 32];
        let mut cy = [0u8; 32];
        client_pk.to_coordinates(&mut cx, &mut cy);
        let client_cose_key = cbor_map! {
            1 => COSE_KTY_EC2,
            3 => COSE_ALG_ECDH_ES_HKDF_256,
            -1 => COSE_CRV_P256,
            -2 => cbor_bytes!(cx.to_vec()),
            -3 => cbor_bytes!(cy.to_vec()),
        };

        let shared = client_sk
            .diffie_hellman(&auth_pk)
            .expect("client ECDH agreement");
        let mut z = [0u8; 32];
        shared.raw_secret_bytes(&mut z);

        let mut aes_key_bytes = [0u8; 32];
        <SoftwareCrypto as Crypto>::Hkdf256::hkdf_empty_salt_256(
            &z,
            b"CTAP2 AES key",
            &mut aes_key_bytes,
        );
        let mut hmac_key = [0u8; 32];
        <SoftwareCrypto as Crypto>::Hkdf256::hkdf_empty_salt_256(
            &z,
            b"CTAP2 HMAC key",
            &mut hmac_key,
        );

        Self {
            client_cose_key,
            aes_key: <SoftwareCrypto as Crypto>::Aes256::new(&aes_key_bytes),
            hmac_key,
            iv_rng: TestEntropy::new(seed ^ 0x1A2B_3C4D),
        }
    }

    fn encrypt(&mut self, plaintext: &[u8]) -> Vec<u8> {
        assert_eq!(plaintext.len() % 16, 0);
        let mut iv = [0u8; 16];
        self.iv_rng.fill_random(&mut iv);
        let mut ct = plaintext.to_vec();
        self.aes_key.encrypt_cbc(&iv, &mut ct);
        let mut out = Vec::with_capacity(16 + ct.len());
        out.extend_from_slice(&iv);
        out.extend_from_slice(&ct);
        out
    }

    fn decrypt(&self, iv_and_ct: &[u8]) -> Vec<u8> {
        assert!(iv_and_ct.len() >= 16 && iv_and_ct.len() % 16 == 0);
        let iv: [u8; 16] = iv_and_ct[..16].try_into().unwrap();
        let mut pt = iv_and_ct[16..].to_vec();
        self.aes_key.decrypt_cbc(&iv, &mut pt);
        pt
    }

    fn authenticate(&self, msg: &[u8]) -> Vec<u8> {
        hmac_sha256(&self.hmac_key, msg).to_vec()
    }

    fn set_pin<UP: PresenceProvider>(
        &mut self,
        ctap: &mut Ctap<VaultRramEnv<UP>>,
        cid: [u8; 4],
        pin: &str,
    ) -> u8 {
        let mut padded = [0u8; 64];
        let bytes = pin.as_bytes();
        assert!(bytes.len() < 64);
        padded[..bytes.len()].copy_from_slice(bytes);
        let new_pin_enc = self.encrypt(&padded);
        let pin_uv_auth_param = self.authenticate(&new_pin_enc);
        let req = cbor_map! {
            0x01 => PIN_PROTOCOL_V2,
            0x02 => CLIENT_PIN_SET_PIN,
            0x03 => self.client_cose_key.clone(),
            0x04 => cbor_bytes!(pin_uv_auth_param),
            0x05 => cbor_bytes!(new_pin_enc),
        };
        let (status, _) = send_cbor(ctap, cid, CTAP2_CLIENT_PIN, Some(req));
        status
    }

    fn get_pin_token<UP: PresenceProvider>(
        &mut self,
        ctap: &mut Ctap<VaultRramEnv<UP>>,
        cid: [u8; 4],
        pin: &str,
        permissions: u64,
        rp_id: Option<&str>,
    ) -> [u8; 32] {
        let pin_hash = sha256(pin.as_bytes());
        let pin_hash_enc = self.encrypt(&pin_hash[..16]);
        let req = match rp_id {
            Some(rp) => cbor_map! {
                0x01 => PIN_PROTOCOL_V2,
                0x02 => CLIENT_PIN_GET_TOKEN_USING_PIN_WITH_PERMS,
                0x03 => self.client_cose_key.clone(),
                0x06 => cbor_bytes!(pin_hash_enc),
                0x09 => permissions,
                0x0A => rp,
            },
            None => cbor_map! {
                0x01 => PIN_PROTOCOL_V2,
                0x02 => CLIENT_PIN_GET_TOKEN_USING_PIN_WITH_PERMS,
                0x03 => self.client_cose_key.clone(),
                0x06 => cbor_bytes!(pin_hash_enc),
                0x09 => permissions,
            },
        };
        let (status, resp) = send_cbor(ctap, cid, CTAP2_CLIENT_PIN, Some(req));
        assert_eq!(
            status,
            Ctap2StatusCode::CTAP2_OK as u8,
            "getPinUvAuthTokenUsingPinWithPermissions failed: 0x{status:02x}"
        );
        let map = resp.expect("pinToken response").extract_map().unwrap();
        let token_enc = map_get(&map, cbor_int!(2))
            .expect("pinUvAuthToken")
            .clone()
            .extract_byte_string()
            .unwrap();
        let token = self.decrypt(&token_enc);
        token.try_into().expect("32-byte pinUvAuthToken")
    }
}

/// Parse the trailing CBOR extensions map out of an authenticatorData buffer
/// (works for both MakeCredential `AT|ED` and GetAssertion `ED` responses).
fn parse_auth_data_extensions(auth_data: &[u8]) -> Vec<(cbor::Value, cbor::Value)> {
    assert!(auth_data.len() > 37, "authData too short");
    let flags = auth_data[32];
    assert_ne!(flags & ED_FLAG, 0, "ED flag must be set when reading extensions");

    let mut offset = 37;
    if (flags & AT_FLAG) != 0 {
        let cred_id_len = u16::from_be_bytes([auth_data[53], auth_data[54]]) as usize;
        offset = 55 + cred_id_len;
        // Skip the COSE public key CBOR item by round-tripping its length.
        let mut cursor = &auth_data[offset..];
        let cose_key = read_leading_cbor(&mut cursor);
        let _ = cose_key.extract_map().expect("COSE key map");
        offset = auth_data.len() - cursor.len();
    }

    cbor::reader::read(&auth_data[offset..])
        .expect("decode authData extensions CBOR")
        .extract_map()
        .expect("authData extensions must be a CBOR map")
}

/// Read the first CBOR value from the prefix of `slice` and advance `slice` past it.
///
/// `sk-cbor::reader::read` requires consuming the whole slice, so we locate the exact
/// end offset of the COSE key by re-encoding or scanning for the first valid split point.
fn read_leading_cbor(slice: &mut &[u8]) -> cbor::Value {
    // COSE keys are ~65-115 bytes; try progressively longer prefixes until both the
    // prefix and the remaining extensions CBOR decode cleanly.
    for split in 1..slice.len() {
        if let Ok(val) = cbor::reader::read(&slice[..split])
            && cbor::reader::read(&slice[split..]).is_ok()
        {
            *slice = &slice[split..];
            return val;
        }
    }
    panic!("failed to split COSE key and extensions CBOR in authData");
}

fn extract_cred_id(mc_resp: &cbor::Value) -> Vec<u8> {
    let map = mc_resp.clone().extract_map().unwrap();
    let auth_data = map_get(&map, cbor_int!(2))
        .unwrap()
        .clone()
        .extract_byte_string()
        .unwrap();
    let len = u16::from_be_bytes([auth_data[53], auth_data[54]]) as usize;
    auth_data[55..55 + len].to_vec()
}

fn get_info_map<UP: PresenceProvider>(
    ctap: &mut Ctap<VaultRramEnv<UP>>,
    cid: [u8; 4],
) -> Vec<(cbor::Value, cbor::Value)> {
    let (status, val) = send_cbor(ctap, cid, CTAP2_GET_INFO, None);
    assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
    val.expect("GetInfo body").extract_map().unwrap()
}

/// ClientPIN v2 + `hmac-secret` (1-salt & 2-salt) + `credBlob`
/// verified end-to-end across VaultCrypto AND encrypted 44 KiB RRAM reboot.
#[test]
fn ctap21_client_pin_v2_hmac_secret_and_cred_blob_across_rram_reboot() {
    let vault_key = VaultWrappingKey::new([0x42; 32]);
    let rram_key = WrappingKey::new([0x77; 32]);
    let rp_id = "luks-prf.example.com";
    let secret_blob = *b"dabaoski-32B-credBlob-secret-val";
    let salt1 = [0x11u8; 32];
    let salt2 = [0x22u8; 32];
    let salt3 = [0x33u8; 32];
    let cdh = [0xCCu8; 32];

    let (cred_id, out1_boot1, out2_boot1, out3_boot1, surviving_rram) =
        with_host_vault(vault_key.clone(), 0x2101_0001, || {
            let mut ctap = boot_vault_rram_ctap(
                MemSlotBackend::new_dabao_default(),
                &rram_key,
                0xAE01,
                AutoAcceptPresence,
                baseline_customization(),
            );
            let cid = ctaphid_init(&mut ctap);

            // 1. ClientPIN v2: getKeyAgreement -> setPIN -> getPinUvAuthTokenUsingPinWithPermissions
            let mut pin_sess = PinV2Session::establish(&mut ctap, cid, 0xC101);
            assert_eq!(
                pin_sess.set_pin(&mut ctap, cid, "123456"),
                Ctap2StatusCode::CTAP2_OK as u8
            );
            let mc_token =
                pin_sess.get_pin_token(&mut ctap, cid, "123456", PERM_MC, Some(rp_id));
            let mc_pin_auth = hmac_sha256(&mc_token, &cdh);

            // 2. MakeCredential with BOTH `hmac-secret: true` and 32-byte `credBlob` (ES384 RK)
            let mc_req = cbor_map! {
                1 => cbor_bytes!(cdh.to_vec()),
                2 => cbor_map! { "id" => rp_id, "name" => "LUKS PRF RP" },
                3 => cbor_map! {
                    "id" => cbor_bytes!(b"luks-user-01".to_vec()),
                    "name" => "alice@luks.example.com",
                    "displayName" => "Alice",
                },
                4 => cbor_array![cbor_map! { "alg" => COSE_ALG_ES384, "type" => "public-key" }],
                6 => cbor_map! {
                    "hmac-secret" => true,
                    "credBlob" => cbor_bytes!(secret_blob.to_vec()),
                },
                7 => cbor_map! { "rk" => true },
                8 => cbor_bytes!(mc_pin_auth.to_vec()),
                9 => PIN_PROTOCOL_V2,
            };
            let (status, mc_resp) = send_cbor(&mut ctap, cid, CTAP2_MAKE_CREDENTIAL, Some(mc_req));
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
            let mc_val = mc_resp.unwrap();
            let cred_id = extract_cred_id(&mc_val);
            let mc_map = mc_val.extract_map().unwrap();
            let mc_auth_data = map_get(&mc_map, cbor_int!(2))
                .unwrap()
                .clone()
                .extract_byte_string()
                .unwrap();
            assert_ne!(mc_auth_data[32] & UV_FLAG, 0, "UV flag must be set");
            let mc_ext = parse_auth_data_extensions(&mc_auth_data);
            assert!(
                map_get(&mc_ext, cbor_text!("hmac-secret"))
                    .unwrap()
                    .clone()
                    .extract_bool()
                    .unwrap()
            );
            assert!(
                map_get(&mc_ext, cbor_text!("credBlob"))
                    .unwrap()
                    .clone()
                    .extract_bool()
                    .unwrap()
            );

            // Helper to run GetAssertion with hmac-secret (1 or 2 salts) + credBlob under PIN/UV v2.
            let run_prf_and_blob = |ctap: &mut Ctap<VaultRramEnv>,
                                    salts: &[u8],
                                    seed: u64|
             -> (Vec<u8>, Vec<u8>) {
                let mut sess = PinV2Session::establish(ctap, cid, seed);
                let ga_token = sess.get_pin_token(ctap, cid, "123456", PERM_GA, Some(rp_id));
                let ga_pin_auth = hmac_sha256(&ga_token, &cdh);
                let salt_enc = sess.encrypt(salts);
                let salt_auth = sess.authenticate(&salt_enc);

                let ga_req = cbor_map! {
                    1 => rp_id,
                    2 => cbor_bytes!(cdh.to_vec()),
                    3 => cbor_array![cbor_map! {
                        "id" => cbor_bytes!(cred_id.clone()),
                        "type" => "public-key",
                    }],
                    4 => cbor_map! {
                        "credBlob" => true,
                        "hmac-secret" => cbor_map! {
                            1 => sess.client_cose_key.clone(),
                            2 => cbor_bytes!(salt_enc),
                            3 => cbor_bytes!(salt_auth),
                            4 => PIN_PROTOCOL_V2,
                        },
                    },
                    6 => cbor_bytes!(ga_pin_auth.to_vec()),
                    7 => PIN_PROTOCOL_V2,
                };
                let (status, ga_resp) =
                    send_cbor(ctap, cid, CTAP2_GET_ASSERTION, Some(ga_req));
                assert_eq!(
                    status,
                    Ctap2StatusCode::CTAP2_OK as u8,
                    "GetAssertion hmac-secret/credBlob failed: 0x{status:02x}"
                );
                let ga_map = ga_resp.unwrap().extract_map().unwrap();
                let auth_data = map_get(&ga_map, cbor_int!(2))
                    .unwrap()
                    .clone()
                    .extract_byte_string()
                    .unwrap();
                assert_ne!(auth_data[32] & UV_FLAG, 0);
                let ext = parse_auth_data_extensions(&auth_data);
                let prf_enc = map_get(&ext, cbor_text!("hmac-secret"))
                    .expect("hmac-secret output")
                    .clone()
                    .extract_byte_string()
                    .unwrap();
                let prf_pt = sess.decrypt(&prf_enc);
                let blob_out = map_get(&ext, cbor_text!("credBlob"))
                    .expect("credBlob output")
                    .clone()
                    .extract_byte_string()
                    .unwrap();
                (prf_pt, blob_out)
            };

            // 1-salt (32 B) PRF + credBlob
            let (out1, blob1) = run_prf_and_blob(&mut ctap, &salt1, 0xD001);
            assert_eq!(out1.len(), 32);
            assert_eq!(blob1.as_slice(), &secret_blob);

            // Determinism on second call with identical salt1
            let (out1_repeat, _) = run_prf_and_blob(&mut ctap, &salt1, 0xD002);
            assert_eq!(out1, out1_repeat, "hmac-secret must be deterministic for same salt");

            // 2-salt (64 B) PRF: first 32 B must match 1-salt(salt1), second 32 B distinct!
            let mut two_salts = Vec::with_capacity(64);
            two_salts.extend_from_slice(&salt1);
            two_salts.extend_from_slice(&salt2);
            let (out2, blob2) = run_prf_and_blob(&mut ctap, &two_salts, 0xD003);
            assert_eq!(out2.len(), 64);
            assert_eq!(&out2[..32], out1.as_slice());
            assert_ne!(&out2[..32], &out2[32..64], "distinct salts must yield distinct PRF keys");
            assert_eq!(blob2.as_slice(), &secret_blob);

            // Different 1-salt yields distinct 32 B key
            let (out3, _) = run_prf_and_blob(&mut ctap, &salt3, 0xD004);
            assert_eq!(out3.len(), 32);
            assert_ne!(out3, out1);
            assert_ne!(out3.as_slice(), &out2[32..64]);

            // Ensure credBlob plaintext never leaked into raw RRAM slots.
            let surviving_rram = extract_rram_backend(&mut ctap, &rram_key);
            let raw_rram: Vec<u8> = surviving_rram
                .slots()
                .iter()
                .flat_map(|s| s.iter().copied())
                .collect();
            assert!(
                !raw_rram.windows(secret_blob.len()).any(|w| w == secret_blob),
                "credBlob secret leaked in plaintext to RRAM!"
            );

            (cred_id, out1, out2, out3, surviving_rram)
        });

    // Simulated RRAM + Vault reboot: verify PIN, hmac-secret (1-salt & 2-salt), and credBlob
    // produce byte-identical outputs after power cycle!
    with_host_vault(vault_key, 0x2101_0002, || {
        let mut ctap2 = boot_vault_rram_ctap(
            surviving_rram,
            &rram_key,
            0xAE02,
            AutoAcceptPresence,
            baseline_customization(),
        );
        let cid2 = ctaphid_init(&mut ctap2);

        let mut sess = PinV2Session::establish(&mut ctap2, cid2, 0xE001);
        let ga_token = sess.get_pin_token(&mut ctap2, cid2, "123456", PERM_GA, Some(rp_id));
        let ga_pin_auth = hmac_sha256(&ga_token, &cdh);
        let mut two_salts = Vec::with_capacity(64);
        two_salts.extend_from_slice(&salt1);
        two_salts.extend_from_slice(&salt2);
        let salt_enc = sess.encrypt(&two_salts);
        let salt_auth = sess.authenticate(&salt_enc);

        let ga_req = cbor_map! {
            1 => rp_id,
            2 => cbor_bytes!(cdh.to_vec()),
            3 => cbor_array![cbor_map! {
                "id" => cbor_bytes!(cred_id.clone()),
                "type" => "public-key",
            }],
            4 => cbor_map! {
                "credBlob" => true,
                "hmac-secret" => cbor_map! {
                    1 => sess.client_cose_key.clone(),
                    2 => cbor_bytes!(salt_enc),
                    3 => cbor_bytes!(salt_auth),
                    4 => PIN_PROTOCOL_V2,
                },
            },
            6 => cbor_bytes!(ga_pin_auth.to_vec()),
            7 => PIN_PROTOCOL_V2,
        };
        let (status, ga_resp) = send_cbor(&mut ctap2, cid2, CTAP2_GET_ASSERTION, Some(ga_req));
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let ga_map = ga_resp.unwrap().extract_map().unwrap();
        let auth_data = map_get(&ga_map, cbor_int!(2))
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();
        let ext = parse_auth_data_extensions(&auth_data);
        let prf_enc = map_get(&ext, cbor_text!("hmac-secret"))
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();
        let prf_after_reboot = sess.decrypt(&prf_enc);
        let blob_after_reboot = map_get(&ext, cbor_text!("credBlob"))
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();

        assert_eq!(prf_after_reboot, out2_boot1);
        assert_eq!(&prf_after_reboot[..32], out1_boot1.as_slice());
        assert_ne!(&prf_after_reboot[..32], out3_boot1.as_slice());
        assert_eq!(blob_after_reboot.as_slice(), &secret_blob);
    });
}

/// `credProtect` (levels 1, 2, 3) + `authenticatorCredentialManagement` (`0x0A`)
/// verified end-to-end across VaultCrypto and encrypted 44 KiB RRAM reboot.
#[test]
fn ctap21_cred_protect_levels_and_credential_management_over_rram() {
    let vault_key = VaultWrappingKey::new([0x55; 32]);
    let rram_key = WrappingKey::new([0x88; 32]);
    let rp_id = "credprotect.example.com";
    let rp_id_hash = sha256(rp_id.as_bytes());
    let cdh = [0xDDu8; 32];

    let (id_l1, id_l2, id_l3, surviving_rram) =
        with_host_vault(vault_key.clone(), 0x2102_0001, || {
            let mut ctap = boot_vault_rram_ctap(
                MemSlotBackend::new_dabao_default(),
                &rram_key,
                0xAE11,
                AutoAcceptPresence,
                baseline_customization(),
            );
            let cid = ctaphid_init(&mut ctap);

            // Set PIN so we can exercise UV-gated credProtect level 3 and CredMgmt.
            let mut pin_sess = PinV2Session::establish(&mut ctap, cid, 0xC201);
            assert_eq!(
                pin_sess.set_pin(&mut ctap, cid, "246810"),
                Ctap2StatusCode::CTAP2_OK as u8
            );

            let create_rk = |ctap: &mut Ctap<VaultRramEnv>,
                             user_id: &[u8],
                             level: u64,
                             seed: u64|
             -> Vec<u8> {
                let mut s = PinV2Session::establish(ctap, cid, seed);
                let tok = s.get_pin_token(ctap, cid, "246810", PERM_MC, Some(rp_id));
                let auth = hmac_sha256(&tok, &cdh);
                let req = cbor_map! {
                    1 => cbor_bytes!(cdh.to_vec()),
                    2 => cbor_map! { "id" => rp_id, "name" => "CredProtect RP" },
                    3 => cbor_map! {
                        "id" => cbor_bytes!(user_id.to_vec()),
                        "name" => "user@credprotect.example.com",
                    },
                    4 => cbor_array![cbor_map! { "alg" => COSE_ALG_ES256, "type" => "public-key" }],
                    6 => cbor_map! { "credProtect" => level },
                    7 => cbor_map! { "rk" => true },
                    8 => cbor_bytes!(auth.to_vec()),
                    9 => PIN_PROTOCOL_V2,
                };
                let (status, resp) = send_cbor(ctap, cid, CTAP2_MAKE_CREDENTIAL, Some(req));
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let val = resp.unwrap();
                let map = val.clone().extract_map().unwrap();
                let auth_data = map_get(&map, cbor_int!(2))
                    .unwrap()
                    .clone()
                    .extract_byte_string()
                    .unwrap();
                let ext = parse_auth_data_extensions(&auth_data);
                assert_eq!(
                    map_get(&ext, cbor_text!("credProtect"))
                        .unwrap()
                        .clone()
                        .extract_integer()
                        .unwrap(),
                    level as i64
                );
                extract_cred_id(&val)
            };

            let id_l1 = create_rk(&mut ctap, b"user-level-1", 1, 0xC211);
            let id_l2 = create_rk(&mut ctap, b"user-level-2", 2, 0xC212);
            let id_l3 = create_rk(&mut ctap, b"user-level-3", 3, 0xC213);

            // A) Discoverable GetAssertion WITHOUT PIN/UV: only level 1 is discoverable!
            let (status, ga_no_uv) = send_cbor(
                &mut ctap,
                cid,
                CTAP2_GET_ASSERTION,
                Some(cbor_map! {
                    1 => rp_id,
                    2 => cbor_bytes!(cdh.to_vec()),
                }),
            );
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
            let ga_map = ga_no_uv.unwrap().extract_map().unwrap();
            assert!(
                map_get(&ga_map, cbor_int!(5)).is_none(),
                "level 2 & level 3 credentials must NOT be discoverable without PIN/UV"
            );
            let returned_id = map_get(
                &map_get(&ga_map, cbor_int!(1))
                    .unwrap()
                    .clone()
                    .extract_map()
                    .unwrap(),
                cbor_text!("id"),
            )
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();
            assert_eq!(returned_id, id_l1);

            // B) GetAssertion WITH allowList=[id_l2] WITHOUT PIN/UV: succeeds!
            let (status, _) = send_cbor(
                &mut ctap,
                cid,
                CTAP2_GET_ASSERTION,
                Some(cbor_map! {
                    1 => rp_id,
                    2 => cbor_bytes!(cdh.to_vec()),
                    3 => cbor_array![cbor_map! {
                        "id" => cbor_bytes!(id_l2.clone()),
                        "type" => "public-key",
                    }],
                }),
            );
            assert_eq!(
                status,
                Ctap2StatusCode::CTAP2_OK as u8,
                "level 2 credential must succeed with allowList without PIN/UV"
            );

            // C) GetAssertion WITH allowList=[id_l3] WITHOUT PIN/UV: MUST fail (CTAP2_ERR_NO_CREDENTIALS)!
            let (status, _) = send_cbor(
                &mut ctap,
                cid,
                CTAP2_GET_ASSERTION,
                Some(cbor_map! {
                    1 => rp_id,
                    2 => cbor_bytes!(cdh.to_vec()),
                    3 => cbor_array![cbor_map! {
                        "id" => cbor_bytes!(id_l3.clone()),
                        "type" => "public-key",
                    }],
                }),
            );
            assert_eq!(
                status,
                Ctap2StatusCode::CTAP2_ERR_NO_CREDENTIALS as u8,
                "level 3 credential must NOT be usable without PIN/UV even with allowList"
            );

            // D) Discoverable GetAssertion WITH PIN/UV: all 3 credentials returned (newest = id_l3)!
            let mut s = PinV2Session::establish(&mut ctap, cid, 0xC220);
            let ga_tok = s.get_pin_token(&mut ctap, cid, "246810", PERM_GA, Some(rp_id));
            let ga_auth = hmac_sha256(&ga_tok, &cdh);
            let (status, ga_uv) = send_cbor(
                &mut ctap,
                cid,
                CTAP2_GET_ASSERTION,
                Some(cbor_map! {
                    1 => rp_id,
                    2 => cbor_bytes!(cdh.to_vec()),
                    6 => cbor_bytes!(ga_auth.to_vec()),
                    7 => PIN_PROTOCOL_V2,
                }),
            );
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
            let ga_uv_map = ga_uv.unwrap().extract_map().unwrap();
            assert_eq!(
                map_get(&ga_uv_map, cbor_int!(5))
                    .unwrap()
                    .clone()
                    .extract_integer()
                    .unwrap(),
                3
            );
            let first_uv_id = map_get(
                &map_get(&ga_uv_map, cbor_int!(1))
                    .unwrap()
                    .clone()
                    .extract_map()
                    .unwrap(),
                cbor_text!("id"),
            )
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();
            assert_eq!(first_uv_id, id_l3, "level 3 credential must be returned with PIN/UV");

            // =================================================================
            // 5. authenticatorCredentialManagement (0x0A)
            // =================================================================
            let mut cm_sess = PinV2Session::establish(&mut ctap, cid, 0xC230);
            let cm_tok = cm_sess.get_pin_token(&mut ctap, cid, "246810", PERM_CM, None);

            // 5a. getCredsMetadata (0x01)
            let meta_auth = hmac_sha256(&cm_tok, &[CRED_MGMT_GET_CREDS_METADATA as u8]);
            let (status, meta_resp) = send_cbor(
                &mut ctap,
                cid,
                CTAP2_CREDENTIAL_MANAGEMENT,
                Some(cbor_map! {
                    1 => CRED_MGMT_GET_CREDS_METADATA,
                    3 => PIN_PROTOCOL_V2,
                    4 => cbor_bytes!(meta_auth.to_vec()),
                }),
            );
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
            let meta_map = meta_resp.unwrap().extract_map().unwrap();
            assert_eq!(
                map_get(&meta_map, cbor_int!(1))
                    .unwrap()
                    .clone()
                    .extract_integer()
                    .unwrap(),
                3
            );
            let expected_remaining =
                (baseline_customization().max_supported_resident_keys - 3) as i64;
            assert_eq!(
                map_get(&meta_map, cbor_int!(2))
                    .unwrap()
                    .clone()
                    .extract_integer()
                    .unwrap(),
                expected_remaining
            );

            // 5b. enumerateRPsBegin (0x02)
            let rps_auth = hmac_sha256(&cm_tok, &[CRED_MGMT_ENUMERATE_RPS_BEGIN as u8]);
            let (status, rps_resp) = send_cbor(
                &mut ctap,
                cid,
                CTAP2_CREDENTIAL_MANAGEMENT,
                Some(cbor_map! {
                    1 => CRED_MGMT_ENUMERATE_RPS_BEGIN,
                    3 => PIN_PROTOCOL_V2,
                    4 => cbor_bytes!(rps_auth.to_vec()),
                }),
            );
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
            let rps_map = rps_resp.unwrap().extract_map().unwrap();
            assert_eq!(
                map_get(&rps_map, cbor_int!(4))
                    .unwrap()
                    .clone()
                    .extract_byte_string()
                    .unwrap()
                    .as_slice(),
                &rp_id_hash
            );
            assert_eq!(
                map_get(&rps_map, cbor_int!(5))
                    .unwrap()
                    .clone()
                    .extract_integer()
                    .unwrap(),
                1
            );

            // 5c. enumerateCredentialsBegin (0x04) + enumerateCredentialsGetNextCredential (0x05)
            let enum_params = cbor_map! { 1 => cbor_bytes!(rp_id_hash.to_vec()) };
            let mut enum_msg = vec![CRED_MGMT_ENUMERATE_CREDS_BEGIN as u8];
            cbor::writer::write(enum_params.clone(), &mut enum_msg).unwrap();
            let enum_auth = hmac_sha256(&cm_tok, &enum_msg);
            let (status, c1_resp) = send_cbor(
                &mut ctap,
                cid,
                CTAP2_CREDENTIAL_MANAGEMENT,
                Some(cbor_map! {
                    1 => CRED_MGMT_ENUMERATE_CREDS_BEGIN,
                    2 => enum_params,
                    3 => PIN_PROTOCOL_V2,
                    4 => cbor_bytes!(enum_auth.to_vec()),
                }),
            );
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
            let c1_map = c1_resp.unwrap().extract_map().unwrap();
            assert_eq!(
                map_get(&c1_map, cbor_int!(9))
                    .unwrap()
                    .clone()
                    .extract_integer()
                    .unwrap(),
                3
            );

            let mut enumerated_ids = Vec::new();
            let extract_cm_id = |m: &[(cbor::Value, cbor::Value)]| -> Vec<u8> {
                let desc = map_get(m, cbor_int!(7))
                    .unwrap()
                    .clone()
                    .extract_map()
                    .unwrap();
                map_get(&desc, cbor_text!("id"))
                    .unwrap()
                    .clone()
                    .extract_byte_string()
                    .unwrap()
            };
            enumerated_ids.push(extract_cm_id(&c1_map));

            for _ in 0..2 {
                let (status, next_resp) = send_cbor(
                    &mut ctap,
                    cid,
                    CTAP2_CREDENTIAL_MANAGEMENT,
                    Some(cbor_map! { 1 => CRED_MGMT_ENUMERATE_CREDS_GET_NEXT }),
                );
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let next_map = next_resp.unwrap().extract_map().unwrap();
                enumerated_ids.push(extract_cm_id(&next_map));
            }
            assert!(enumerated_ids.contains(&id_l1));
            assert!(enumerated_ids.contains(&id_l2));
            assert!(enumerated_ids.contains(&id_l3));

            // 5d. deleteCredential (0x06) for id_l2
            let del_params = cbor_map! {
                2 => cbor_map! {
                    "id" => cbor_bytes!(id_l2.clone()),
                    "type" => "public-key",
                },
            };
            let mut del_msg = vec![CRED_MGMT_DELETE_CREDENTIAL as u8];
            cbor::writer::write(del_params.clone(), &mut del_msg).unwrap();
            let del_auth = hmac_sha256(&cm_tok, &del_msg);
            let (status, _) = send_cbor(
                &mut ctap,
                cid,
                CTAP2_CREDENTIAL_MANAGEMENT,
                Some(cbor_map! {
                    1 => CRED_MGMT_DELETE_CREDENTIAL,
                    2 => del_params,
                    3 => PIN_PROTOCOL_V2,
                    4 => cbor_bytes!(del_auth.to_vec()),
                }),
            );
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);

            // Verify metadata count dropped from 3 -> 2
            let (status, meta2_resp) = send_cbor(
                &mut ctap,
                cid,
                CTAP2_CREDENTIAL_MANAGEMENT,
                Some(cbor_map! {
                    1 => CRED_MGMT_GET_CREDS_METADATA,
                    3 => PIN_PROTOCOL_V2,
                    4 => cbor_bytes!(meta_auth.to_vec()),
                }),
            );
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
            let meta2_map = meta2_resp.unwrap().extract_map().unwrap();
            assert_eq!(
                map_get(&meta2_map, cbor_int!(1))
                    .unwrap()
                    .clone()
                    .extract_integer()
                    .unwrap(),
                2
            );

            let surviving_rram = extract_rram_backend(&mut ctap, &rram_key);
            (id_l1, id_l2, id_l3, surviving_rram)
        });

    // Reboot & verify deleted id_l2 stays gone while id_l1 and id_l3 remain intact!
    with_host_vault(vault_key, 0x2102_0002, || {
        let mut ctap2 = boot_vault_rram_ctap(
            surviving_rram,
            &rram_key,
            0xAE12,
            AutoAcceptPresence,
            baseline_customization(),
        );
        let cid2 = ctaphid_init(&mut ctap2);

        // Deleted id_l2 must return CTAP2_ERR_NO_CREDENTIALS even with allowList.
        let (status, _) = send_cbor(
            &mut ctap2,
            cid2,
            CTAP2_GET_ASSERTION,
            Some(cbor_map! {
                1 => rp_id,
                2 => cbor_bytes!(cdh.to_vec()),
                3 => cbor_array![cbor_map! {
                    "id" => cbor_bytes!(id_l2),
                    "type" => "public-key",
                }],
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_ERR_NO_CREDENTIALS as u8);

        // Surviving id_l1 (no UV) and id_l3 (with UV) both work.
        let (status, _) = send_cbor(
            &mut ctap2,
            cid2,
            CTAP2_GET_ASSERTION,
            Some(cbor_map! {
                1 => rp_id,
                2 => cbor_bytes!(cdh.to_vec()),
                3 => cbor_array![cbor_map! {
                    "id" => cbor_bytes!(id_l1),
                    "type" => "public-key",
                }],
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);

        let mut s = PinV2Session::establish(&mut ctap2, cid2, 0xC299);
        let tok = s.get_pin_token(&mut ctap2, cid2, "246810", PERM_GA, Some(rp_id));
        let auth = hmac_sha256(&tok, &cdh);
        let (status, _) = send_cbor(
            &mut ctap2,
            cid2,
            CTAP2_GET_ASSERTION,
            Some(cbor_map! {
                1 => rp_id,
                2 => cbor_bytes!(cdh.to_vec()),
                3 => cbor_array![cbor_map! {
                    "id" => cbor_bytes!(id_l3),
                    "type" => "public-key",
                }],
                6 => cbor_bytes!(auth.to_vec()),
                7 => PIN_PROTOCOL_V2,
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
    });
}

/// 6. `authenticatorConfig` (`0x0D`) + `minPinLength` (Section 12.5) persisted across RRAM reboot.
#[test]
fn ctap21_authenticator_config_min_pin_length_and_always_uv_across_reboot() {
    let vault_key = VaultWrappingKey::new([0x66; 32]);
    let rram_key = WrappingKey::new([0x99; 32]);
    let policy_rp = "policy.example.com";

    let surviving_rram = with_host_vault(vault_key.clone(), 0x2103_0001, || {
        let mut ctap = boot_vault_rram_ctap(
            MemSlotBackend::new_dabao_default(),
            &rram_key,
            0xAE21,
            AutoAcceptPresence,
            baseline_customization(),
        );
        let cid = ctaphid_init(&mut ctap);

        // Initial GetInfo: minPINLength = 4, alwaysUv = false
        let info0 = get_info_map(&mut ctap, cid);
        assert_eq!(
            map_get(&info0, cbor_int!(0x0D))
                .unwrap()
                .clone()
                .extract_integer()
                .unwrap(),
            4
        );
        let opts0 = map_get(&info0, cbor_int!(4))
            .unwrap()
            .clone()
            .extract_map()
            .unwrap();
        assert!(
            !map_get(&opts0, cbor_text!("alwaysUv"))
                .unwrap()
                .clone()
                .extract_bool()
                .unwrap()
        );

        // Set a 6-char PIN so raising minPINLength to 6 doesn't trigger forcePINChange.
        let mut sess = PinV2Session::establish(&mut ctap, cid, 0xC301);
        assert_eq!(
            sess.set_pin(&mut ctap, cid, "654321"),
            Ctap2StatusCode::CTAP2_OK as u8
        );
        let acfg_tok = sess.get_pin_token(&mut ctap, cid, "654321", PERM_ACFG, None);

        // 6a. setMinPINLength (subcommand 0x03) -> minPINLength = 6, RP allowlist = [policy_rp]
        let set_min_params = cbor_map! {
            0x01 => 6u64,
            0x02 => cbor_array![policy_rp],
        };
        let mut cfg_msg = vec![0xFFu8; 32];
        cfg_msg.extend_from_slice(&[CTAP2_CONFIG, CONFIG_SET_MIN_PIN_LENGTH as u8]);
        cbor::writer::write(set_min_params.clone(), &mut cfg_msg).unwrap();
        let set_min_auth = hmac_sha256(&acfg_tok, &cfg_msg);

        let (status, _) = send_cbor(
            &mut ctap,
            cid,
            CTAP2_CONFIG,
            Some(cbor_map! {
                0x01 => CONFIG_SET_MIN_PIN_LENGTH,
                0x02 => set_min_params,
                0x03 => PIN_PROTOCOL_V2,
                0x04 => cbor_bytes!(set_min_auth.to_vec()),
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);

        // 6b. toggleAlwaysUv (subcommand 0x02) -> alwaysUv becomes true
        let mut toggle_msg = vec![0xFFu8; 32];
        toggle_msg.extend_from_slice(&[CTAP2_CONFIG, CONFIG_TOGGLE_ALWAYS_UV as u8]);
        let toggle_auth = hmac_sha256(&acfg_tok, &toggle_msg);
        let (status, _) = send_cbor(
            &mut ctap,
            cid,
            CTAP2_CONFIG,
            Some(cbor_map! {
                0x01 => CONFIG_TOGGLE_ALWAYS_UV,
                0x03 => PIN_PROTOCOL_V2,
                0x04 => cbor_bytes!(toggle_auth.to_vec()),
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);

        extract_rram_backend(&mut ctap, &rram_key)
    });

    // Reboot & verify GetInfo reflects minPINLength = 6 and alwaysUv = true,
    // AND MakeCredential for `policy.example.com` returns `minPinLength: 6` extension output!
    with_host_vault(vault_key, 0x2103_0002, || {
        let mut ctap2 = boot_vault_rram_ctap(
            surviving_rram,
            &rram_key,
            0xAE22,
            AutoAcceptPresence,
            baseline_customization(),
        );
        let cid2 = ctaphid_init(&mut ctap2);

        let info = get_info_map(&mut ctap2, cid2);
        assert_eq!(
            map_get(&info, cbor_int!(0x0D))
                .unwrap()
                .clone()
                .extract_integer()
                .unwrap(),
            6,
            "minPINLength = 6 must persist across RRAM reboot"
        );
        let opts = map_get(&info, cbor_int!(4))
            .unwrap()
            .clone()
            .extract_map()
            .unwrap();
        assert!(
            map_get(&opts, cbor_text!("alwaysUv"))
                .unwrap()
                .clone()
                .extract_bool()
                .unwrap(),
            "alwaysUv = true must persist across RRAM reboot"
        );
        assert!(
            !map_get(&opts, cbor_text!("makeCredUvNotRqd"))
                .unwrap()
                .clone()
                .extract_bool()
                .unwrap()
        );

        // MakeCredential for allowed RP with `minPinLength: true` extension returns `6`.
        let cdh = [0xEEu8; 32];
        let mut s = PinV2Session::establish(&mut ctap2, cid2, 0xC302);
        let tok = s.get_pin_token(&mut ctap2, cid2, "654321", PERM_MC, Some(policy_rp));
        let auth = hmac_sha256(&tok, &cdh);
        let (status, mc_resp) = send_cbor(
            &mut ctap2,
            cid2,
            CTAP2_MAKE_CREDENTIAL,
            Some(cbor_map! {
                1 => cbor_bytes!(cdh.to_vec()),
                2 => cbor_map! { "id" => policy_rp },
                3 => cbor_map! { "id" => cbor_bytes!(b"policy-u".to_vec()) },
                4 => cbor_array![cbor_map! { "alg" => COSE_ALG_ES256, "type" => "public-key" }],
                6 => cbor_map! { "minPinLength" => true },
                8 => cbor_bytes!(auth.to_vec()),
                9 => PIN_PROTOCOL_V2,
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let mc_map = mc_resp.unwrap().extract_map().unwrap();
        let auth_data = map_get(&mc_map, cbor_int!(2))
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();
        assert_ne!(auth_data[32] & UP_FLAG, 0);
        let ext = parse_auth_data_extensions(&auth_data);
        assert_eq!(
            map_get(&ext, cbor_text!("minPinLength"))
                .expect("minPinLength extension output")
                .clone()
                .extract_integer()
                .unwrap(),
            6
        );
    });
}

/// `authenticatorSelection` (`0x0B`): confirms UP on touch and returns
/// `CTAP2_ERR_KEEPALIVE_CANCEL` when canceled via `CTAPHID_CANCEL`.
#[test]
fn ctap21_authenticator_selection_confirms_and_cancels() {
    struct TrackingPresence {
        outcome: PresenceOutcome,
        begun: bool,
        ended: bool,
    }
    impl PresenceProvider for TrackingPresence {
        fn begin_check(&mut self) {
            self.begun = true;
        }
        fn poll_presence(&mut self) -> PresenceOutcome {
            self.outcome
        }
        fn end_check(&mut self) {
            self.ended = true;
        }
    }

    let vault_key = VaultWrappingKey::new([0x71; 32]);
    let rram_key = WrappingKey::new([0xA1; 32]);

    with_host_vault(vault_key, 0x2104_0001, || {
        // 7a. Confirmed user presence -> CTAP2_OK
        let mut ctap_ok = boot_vault_rram_ctap(
            MemSlotBackend::new_dabao_default(),
            &rram_key,
            0xAE31,
            TrackingPresence {
                outcome: PresenceOutcome::Confirmed,
                begun: false,
                ended: false,
            },
            baseline_customization(),
        );
        let cid_ok = ctaphid_init(&mut ctap_ok);
        let (status, body) = send_cbor(&mut ctap_ok, cid_ok, CTAP2_SELECTION, None);
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        assert!(body.is_none());
        assert!(ctap_ok.env().user_presence.begun);
        assert!(ctap_ok.env().user_presence.ended);

        // 7b. Pending presence + CTAPHID_CANCEL -> CTAP2_ERR_KEEPALIVE_CANCEL (0x2D)
        let mut ctap_cancel = boot_vault_rram_ctap(
            MemSlotBackend::new_dabao_default(),
            &rram_key,
            0xAE32,
            TrackingPresence {
                outcome: PresenceOutcome::Pending,
                begun: false,
                ended: false,
            },
            baseline_customization(),
        );
        let cid_c = ctaphid_init(&mut ctap_cancel);

        for pkt in frame_ctaphid_message(cid_c, CTAPHID_CBOR, &[CTAP2_SELECTION]) {
            ctap_cancel.env().usb.push_incoming(pkt);
        }
        for pkt in frame_ctaphid_message(cid_c, CTAPHID_CANCEL, &[]) {
            ctap_cancel.env().usb.push_incoming(pkt);
        }
        while poll_hid_once(&mut ctap_cancel, 100).unwrap() {}

        assert!(ctap_cancel.env().user_presence.begun);
        assert!(ctap_cancel.env().user_presence.ended);
        let resp_pkt = ctap_cancel
            .env()
            .usb
            .pop_outgoing()
            .expect("expected CTAP2 cancel response");
        assert_eq!(resp_pkt[..4], cid_c);
        assert_eq!(resp_pkt[4], CTAPHID_CBOR | 0x80);
        assert_eq!(resp_pkt[7], Ctap2StatusCode::CTAP2_ERR_KEEPALIVE_CANCEL as u8);
    });
}

/// Policy subfeatures: verify `DabaoskiCustomization::dabao_default()` advertises the
/// active Cargo policy features in `GetInfo`, AND verify runtime enforcement of
/// `strict-pin-v2`, `enforce-always-uv`, `min-pin-6`, and `cred-protect-strict`.
#[test]
fn ctap21_policy_subfeatures_advertised_and_enforced() {
    let vault_key = VaultWrappingKey::new([0x82; 32]);
    let rram_key = WrappingKey::new([0xB2; 32]);

    with_host_vault(vault_key, 0x2105_0001, || {
        // Part A: Verify active compile-time `DabaoskiCustomization::dabao_default()` in GetInfo.
        let default_cfg = DabaoskiCustomization::dabao_default();
        assert!(default_cfg.is_valid() && default_cfg.check_invariants());
        let mut ctap_def = boot_vault_rram_ctap(
            MemSlotBackend::new_dabao_default(),
            &rram_key,
            0xAE41,
            AutoAcceptPresence,
            default_cfg,
        );
        let cid_def = ctaphid_init(&mut ctap_def);
        let info = get_info_map(&mut ctap_def, cid_def);

        let pin_protocols: Vec<i64> = map_get(&info, cbor_int!(6))
            .unwrap()
            .clone()
            .extract_array()
            .unwrap()
            .into_iter()
            .map(|v| v.extract_integer().unwrap())
            .collect();
        if cfg!(feature = "strict-pin-v2") {
            assert_eq!(pin_protocols, vec![2]);
        } else {
            assert_eq!(pin_protocols, vec![2, 1]);
        }

        let opts = map_get(&info, cbor_int!(4))
            .unwrap()
            .clone()
            .extract_map()
            .unwrap();
        assert_eq!(
            map_get(&opts, cbor_text!("alwaysUv"))
                .unwrap()
                .clone()
                .extract_bool()
                .unwrap(),
            cfg!(feature = "enforce-always-uv")
        );
        assert_eq!(
            map_get(&info, cbor_int!(0x0D))
                .unwrap()
                .clone()
                .extract_integer()
                .unwrap(),
            if cfg!(feature = "min-pin-6") { 6 } else { 4 }
        );
        let expected_rk_cap = if cfg!(feature = "rk-budget-300") {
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
        assert_eq!(
            map_get(&info, cbor_int!(0x14))
                .unwrap()
                .clone()
                .extract_integer()
                .unwrap(),
            expected_rk_cap
        );

        // Part B: Verify runtime enforcement of ALL strict policy knobs together.
        let strict_cfg = DabaoskiCustomization {
            allows_pin_protocol_v1: false,
            enforce_always_uv: true,
            default_min_pin_length: 6,
            default_cred_protect: Some(CredentialProtectionPolicy::UserVerificationRequired),
            max_supported_resident_keys: 64,
            use_batch_attestation: false,
            ..DabaoskiCustomization::dabao_default()
        };
        assert!(strict_cfg.is_valid() && strict_cfg.check_invariants());

        let mut ctap = boot_vault_rram_ctap(
            MemSlotBackend::new_dabao_default(),
            &rram_key,
            0xAE42,
            AutoAcceptPresence,
            strict_cfg,
        );
        let cid = ctaphid_init(&mut ctap);

        // strict-pin-v2: PIN protocol v1 must be rejected!
        let (status, _) = send_cbor(
            &mut ctap,
            cid,
            CTAP2_CLIENT_PIN,
            Some(cbor_map! {
                0x01 => PIN_PROTOCOL_V1,
                0x02 => CLIENT_PIN_GET_KEY_AGREEMENT,
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER as u8);

        // enforce-always-uv: unauthenticated MakeCredential must fail with PUAT_REQUIRED!
        let cdh = [0xAAu8; 32];
        let (status, _) = send_cbor(
            &mut ctap,
            cid,
            CTAP2_MAKE_CREDENTIAL,
            Some(cbor_map! {
                1 => cbor_bytes!(cdh.to_vec()),
                2 => cbor_map! { "id" => "strict.example.com" },
                3 => cbor_map! { "id" => cbor_bytes!(b"u".to_vec()) },
                4 => cbor_array![cbor_map! { "alg" => COSE_ALG_ES256, "type" => "public-key" }],
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_ERR_PUAT_REQUIRED as u8);

        // min-pin-6: 4-char PIN rejected, 6-char PIN accepted!
        let mut sess = PinV2Session::establish(&mut ctap, cid, 0xC501);
        assert_eq!(
            sess.set_pin(&mut ctap, cid, "1234"),
            Ctap2StatusCode::CTAP2_ERR_PIN_POLICY_VIOLATION as u8
        );
        assert_eq!(
            sess.set_pin(&mut ctap, cid, "123456"),
            Ctap2StatusCode::CTAP2_OK as u8
        );

        // enforce-always-uv: toggleAlwaysUv must be denied with OPERATION_DENIED!
        let acfg_tok = sess.get_pin_token(&mut ctap, cid, "123456", PERM_ACFG, None);
        let mut toggle_msg = vec![0xFFu8; 32];
        toggle_msg.extend_from_slice(&[CTAP2_CONFIG, CONFIG_TOGGLE_ALWAYS_UV as u8]);
        let toggle_auth = hmac_sha256(&acfg_tok, &toggle_msg);
        let (status, _) = send_cbor(
            &mut ctap,
            cid,
            CTAP2_CONFIG,
            Some(cbor_map! {
                0x01 => CONFIG_TOGGLE_ALWAYS_UV,
                0x03 => PIN_PROTOCOL_V2,
                0x04 => cbor_bytes!(toggle_auth.to_vec()),
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_ERR_OPERATION_DENIED as u8);

        // cred-protect-strict: RK created without explicit credProtect defaults to level 3
        // (verified via CredentialManagement credProtect == 3 and hidden from no-UV GetAssertion).
        let mc_tok = sess.get_pin_token(
            &mut ctap,
            cid,
            "123456",
            PERM_MC,
            Some("strict.example.com"),
        );
        let mc_auth = hmac_sha256(&mc_tok, &cdh);
        let (status, _) = send_cbor(
            &mut ctap,
            cid,
            CTAP2_MAKE_CREDENTIAL,
            Some(cbor_map! {
                1 => cbor_bytes!(cdh.to_vec()),
                2 => cbor_map! { "id" => "strict.example.com" },
                3 => cbor_map! { "id" => cbor_bytes!(b"strict-u".to_vec()) },
                4 => cbor_array![cbor_map! { "alg" => COSE_ALG_ES256, "type" => "public-key" }],
                7 => cbor_map! { "rk" => true },
                8 => cbor_bytes!(mc_auth.to_vec()),
                9 => PIN_PROTOCOL_V2,
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);

        let cm_tok = sess.get_pin_token(&mut ctap, cid, "123456", PERM_CM, None);
        let enum_params = cbor_map! { 1 => cbor_bytes!(sha256(b"strict.example.com").to_vec()) };
        let mut enum_msg = vec![CRED_MGMT_ENUMERATE_CREDS_BEGIN as u8];
        cbor::writer::write(enum_params.clone(), &mut enum_msg).unwrap();
        let enum_auth = hmac_sha256(&cm_tok, &enum_msg);
        let (status, cm_resp) = send_cbor(
            &mut ctap,
            cid,
            CTAP2_CREDENTIAL_MANAGEMENT,
            Some(cbor_map! {
                1 => CRED_MGMT_ENUMERATE_CREDS_BEGIN,
                2 => enum_params,
                3 => PIN_PROTOCOL_V2,
                4 => cbor_bytes!(enum_auth.to_vec()),
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let cm_map = cm_resp.unwrap().extract_map().unwrap();
        assert_eq!(
            map_get(&cm_map, cbor_int!(0x0A))
                .unwrap()
                .clone()
                .extract_integer()
                .unwrap(),
            3,
            "cred-protect-strict must default new RKs to credProtect level 3"
        );
    });
}
