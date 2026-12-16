//! End-to-end CTAPHID `0x90` integration tests for `dabaoski-vendor` (`0x44` Telemetry,
//! `0x43` ProvisionAttestation, `0x42` RawSign), RFC 4122 UUIDv4 AAGUID, and
//! `attestation-batch` mode over `opensk::Ctap<DabaoskiEnv<EncryptedPersist<RramKvStore<MemSlotBackend>, _>, ..., VaultCrypto>>`.

extern crate alloc;

use dabaoski_crypto::{HostVaultEntropy, TestEntropy, VaultCrypto, VaultWrappingKey, with_host_vault};
use dabaoski_env::clock::ManualClock;
use dabaoski_env::customization::{
    DabaoskiCustomization, DEFAULT_DABAO_AAGUID, is_valid_rfc4122_v4_aaguid,
};
use dabaoski_env::{DabaoskiEnv, poll_hid_once};
use dabaoski_presence::{AutoAcceptPresence, PresenceProvider};
#[cfg(feature = "vendor-raw-sign")]
use dabaoski_presence::PresenceOutcome;
use dabaoski_store::{EncryptedPersist, MemSlotBackend, RramKvStore, WrappingKey};
use dabaoski_usb::{HidPacket, MockTransport};
use opensk::Ctap;
use opensk::ctap::status_code::Ctap2StatusCode;
use sk_cbor as cbor;
use sk_cbor::{cbor_array, cbor_bytes, cbor_int, cbor_map, cbor_text};

const BROADCAST_CID: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
const CTAPHID_INIT: u8 = 0x06;
const CTAPHID_CBOR: u8 = 0x10;
#[cfg(feature = "vendor-raw-sign")]
const CTAPHID_CANCEL: u8 = 0x11;
const CTAPHID_KEEPALIVE: u8 = 0x3B;

const CTAP2_MAKE_CREDENTIAL: u8 = 0x01;
const CTAP2_GET_ASSERTION: u8 = 0x02;
const CTAP2_GET_INFO: u8 = 0x04;
#[cfg(feature = "vendor-provisioning")]
const CTAP2_RESET: u8 = 0x07;
const CTAP2_CREDENTIAL_MANAGEMENT: u8 = 0x0A;
const OPENSK_CONFIGURE: u8 = 0x40;
const CTAP2_LEGACY_CREDENTIAL_MANAGEMENT: u8 = 0x41;
const CRED_MGMT_GET_CREDS_METADATA: u8 = 0x01;

// Keep literal wire values here so the integration tests detect assignment changes.
const VENDOR_CMD_TELEMETRY: u8 = 0x44;
const VENDOR_CMD_PROVISION_ATTESTATION: u8 = 0x43;
const VENDOR_CMD_RAW_SIGN: u8 = 0x42;

const COSE_ALG_ES256: i64 = -7;
#[cfg(any(feature = "vendor-telemetry", feature = "vendor-raw-sign"))]
const COSE_ALG_ES384: i64 = -35;

type EncryptedRramStore = EncryptedPersist<RramKvStore<MemSlotBackend>, TestEntropy>;
type VaultRramEnv<UP = AutoAcceptPresence> =
    DabaoskiEnv<EncryptedRramStore, MockTransport, HostVaultEntropy, UP, ManualClock, VaultCrypto>;

#[cfg(feature = "vendor-raw-sign")]
#[derive(Clone, Copy, Debug, Default)]
struct AlwaysDeclinePresence;

#[cfg(feature = "vendor-raw-sign")]
impl PresenceProvider for AlwaysDeclinePresence {
    fn poll_presence(&mut self) -> PresenceOutcome {
        PresenceOutcome::Declined
    }
}

#[cfg(feature = "vendor-raw-sign")]
#[derive(Clone, Copy, Debug, Default)]
struct AlwaysPendingPresence;

#[cfg(feature = "vendor-raw-sign")]
impl PresenceProvider for AlwaysPendingPresence {
    fn poll_presence(&mut self) -> PresenceOutcome {
        PresenceOutcome::Pending
    }
}

fn self_att_customization() -> DabaoskiCustomization {
    DabaoskiCustomization {
        enforce_always_uv: false,
        default_cred_protect: None,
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

#[cfg(any(feature = "vendor-provisioning", feature = "vendor-raw-sign"))]
fn extract_rram_backend<UP: PresenceProvider>(
    ctap: &mut Ctap<VaultRramEnv<UP>>,
    rram_key: &WrappingKey,
) -> MemSlotBackend {
    let dummy = EncryptedPersist::new(
        RramKvStore::open(MemSlotBackend::new_dabao_default()).unwrap(),
        rram_key,
        TestEntropy::new(0xDEAD),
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
    read_ctaphid_response(ctap, cid)
}

fn read_ctaphid_response<UP: PresenceProvider>(
    ctap: &mut Ctap<VaultRramEnv<UP>>,
    cid: [u8; 4],
) -> (u8, Vec<u8>) {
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
    assert!(
        ctap.env().usb.pop_outgoing().is_none(),
        "unexpected trailing CTAPHID packet"
    );
    (resp_cmd, out)
}

fn ctaphid_init<UP: PresenceProvider>(ctap: &mut Ctap<VaultRramEnv<UP>>) -> [u8; 4] {
    let nonce = [0xA1, 0xB2, 0xC3, 0xD4, 0xE5, 0xF6, 0x07, 0x18];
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
) -> (u8, Vec<u8>, Option<cbor::Value>) {
    let mut payload = vec![ctap_cmd];
    if let Some(val) = body {
        cbor::writer::write(val, &mut payload).expect("CBOR encode");
    }
    let (resp_cmd, raw) = ctaphid_roundtrip(ctap, cid, CTAPHID_CBOR, &payload);
    assert_eq!(resp_cmd, CTAPHID_CBOR);
    assert!(!raw.is_empty());
    let status = raw[0];
    let decoded = if raw.len() > 1 {
        Some(cbor::reader::read(&raw[1..]).expect("CBOR decode"))
    } else {
        None
    };
    (status, raw, decoded)
}

fn map_get(map: &[(cbor::Value, cbor::Value)], key: cbor::Value) -> Option<&cbor::Value> {
    map.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
}

struct CreatedCred {
    cred_id: Vec<u8>,
    #[allow(dead_code)]
    pub_x: Vec<u8>,
    #[allow(dead_code)]
    pub_y: Vec<u8>,
    auth_data: Vec<u8>,
    att_stmt: Vec<(cbor::Value, cbor::Value)>,
}

fn make_credential<UP: PresenceProvider>(
    ctap: &mut Ctap<VaultRramEnv<UP>>,
    cid: [u8; 4],
    rp_id: &str,
    user_id: &[u8],
    alg: i64,
    rk: bool,
    cdh: [u8; 32],
) -> CreatedCred {
    let req = cbor_map! {
        1 => cbor_bytes!(cdh.to_vec()),
        2 => cbor_map! {
            "id" => rp_id,
            "name" => rp_id,
        },
        3 => cbor_map! {
            "id" => cbor_bytes!(user_id.to_vec()),
            "name" => "user@dabaoski.example",
            "displayName" => "Dabaoski User",
        },
        4 => cbor_array![
            cbor_map! {
                "alg" => alg,
                "type" => "public-key",
            }
        ],
        7 => cbor_map! {
            "rk" => rk,
        },
    };
    let (status, _raw, body) = send_cbor(ctap, cid, CTAP2_MAKE_CREDENTIAL, Some(req));
    assert_eq!(
        status,
        Ctap2StatusCode::CTAP2_OK as u8,
        "MakeCredential failed with status 0x{status:02X}"
    );
    let map = body.unwrap().extract_map().unwrap();
    let auth_data = map_get(&map, cbor_int!(2))
        .unwrap()
        .clone()
        .extract_byte_string()
        .unwrap();
    let att_stmt = map_get(&map, cbor_int!(3))
        .unwrap()
        .clone()
        .extract_map()
        .unwrap();
    let cred_id_len = u16::from_be_bytes([auth_data[53], auth_data[54]]) as usize;
    let cred_id = auth_data[55..55 + cred_id_len].to_vec();
    let cose_key = cbor::reader::read(&auth_data[55 + cred_id_len..])
        .unwrap()
        .extract_map()
        .unwrap();
    let pub_x = map_get(&cose_key, cbor_int!(-2))
        .unwrap()
        .clone()
        .extract_byte_string()
        .unwrap();
    let pub_y = map_get(&cose_key, cbor_int!(-3))
        .unwrap()
        .clone()
        .extract_byte_string()
        .unwrap();
    CreatedCred {
        cred_id,
        pub_x,
        pub_y,
        auth_data,
        att_stmt,
    }
}

/// Standard CTAP2 commands (`GetInfo`, `MakeCredential`, `GetAssertion`) work identically
/// regardless of whether `vendor-commands` is ON or OFF, and `GetInfo` advertises our
/// genuine RFC 4122 UUIDv4 AAGUID.
#[test]
fn standard_ctap2_unchanged_and_aaguid_is_rfc4122_v4() {
    let vault_key = VaultWrappingKey::new([0x51; 32]);
    let rram_key = WrappingKey::new([0x61; 32]);

    with_host_vault(vault_key, 0x5701_0001, || {
        let mut ctap = boot_vault_rram_ctap(
            MemSlotBackend::new_dabao_default(),
            &rram_key,
            0x5701,
            AutoAcceptPresence,
            self_att_customization(),
        );
        let cid = ctaphid_init(&mut ctap);

        // 1. GetInfo advertises RFC 4122 v4 DEFAULT_DABAO_AAGUID.
        let (status, _raw, info_val) = send_cbor(&mut ctap, cid, CTAP2_GET_INFO, None);
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let info_map = info_val.unwrap().extract_map().unwrap();
        let aaguid: [u8; 16] = map_get(&info_map, cbor_int!(3))
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap()
            .try_into()
            .unwrap();
        assert_eq!(aaguid, DEFAULT_DABAO_AAGUID);
        assert!(is_valid_rfc4122_v4_aaguid(&aaguid));

        // 2. MakeCredential + GetAssertion succeed identically with vendor-commands ON or OFF.
        let cred = make_credential(
            &mut ctap,
            cid,
            "standard.dabaoski.example",
            b"std-user",
            COSE_ALG_ES256,
            false,
            [0x19; 32],
        );
        assert_eq!(&cred.auth_data[37..53], &DEFAULT_DABAO_AAGUID);
        assert!(
            map_get(&cred.att_stmt, cbor_text!("x5c")).is_none(),
            "self-attestation must omit x5c"
        );

        let ga_req = cbor_map! {
            1 => "standard.dabaoski.example",
            2 => cbor_bytes!(vec![0x2A; 32]),
            3 => cbor_array![
                cbor_map! {
                    "id" => cbor_bytes!(cred.cred_id),
                    "type" => "public-key",
                }
            ],
        };
        let (ga_status, _raw, _body) = send_cbor(&mut ctap, cid, CTAP2_GET_ASSERTION, Some(ga_req));
        assert_eq!(ga_status, Ctap2StatusCode::CTAP2_OK as u8);

        // 3. The legacy Credential Management alias reaches the same authorization check
        // as the standard command, including when Dabaoski provisioning is enabled.
        for cmd in [CTAP2_CREDENTIAL_MANAGEMENT, CTAP2_LEGACY_CREDENTIAL_MANAGEMENT] {
            let request = cbor_map! { 1 => CRED_MGMT_GET_CREDS_METADATA };
            let (status, _, _) = send_cbor(&mut ctap, cid, cmd, Some(request));
            assert_eq!(
                status,
                Ctap2StatusCode::CTAP2_ERR_PUAT_REQUIRED as u8,
                "Credential Management command 0x{cmd:02X} must reach OpenSK's PIN/UV check",
            );
        }

        // Dabaoski doesn't implement OpenSK's firmware Configure command or claim its byte.
        let (st, _, _) = send_cbor(&mut ctap, cid, OPENSK_CONFIGURE, None);
        assert_eq!(st, Ctap2StatusCode::CTAP1_ERR_INVALID_COMMAND as u8);

        // 4. Disabled Dabaoski command bytes return CTAP1_ERR_INVALID_COMMAND.
        #[cfg(not(feature = "vendor-telemetry"))]
        {
            let (st, _, _) = send_cbor(&mut ctap, cid, VENDOR_CMD_TELEMETRY, None);
            assert_eq!(st, Ctap2StatusCode::CTAP1_ERR_INVALID_COMMAND as u8);
        }
        #[cfg(not(feature = "vendor-provisioning"))]
        {
            let (st, _, _) = send_cbor(&mut ctap, cid, VENDOR_CMD_PROVISION_ATTESTATION, None);
            assert_eq!(st, Ctap2StatusCode::CTAP1_ERR_INVALID_COMMAND as u8);
        }
        #[cfg(not(feature = "vendor-raw-sign"))]
        {
            let (st, _, _) = send_cbor(&mut ctap, cid, VENDOR_CMD_RAW_SIGN, None);
            assert_eq!(st, Ctap2StatusCode::CTAP1_ERR_INVALID_COMMAND as u8);
        }
    });
}

/// E2E `0x44` `VENDOR_CMD_TELEMETRY` over real `CTAPHID_CBOR` (`0x90`) + `EncryptedPersist<RramKvStore>` + `VaultCrypto`.
#[cfg(feature = "vendor-telemetry")]
#[test]
fn vendor_telemetry_e2e_over_ctaphid_and_rram() {
    use dabaoski_env::dabaoski_vendor::capability_flags;
    use dabaoski_env::dabaoski_vendor::telemetry::TelemetryReport;

    let vault_key = VaultWrappingKey::new([0x52; 32]);
    let rram_key = WrappingKey::new([0x62; 32]);

    with_host_vault(vault_key, 0x5702_0001, || {
        let mut ctap = boot_vault_rram_ctap(
            MemSlotBackend::new_dabao_default(),
            &rram_key,
            0x5702,
            AutoAcceptPresence,
            self_att_customization(),
        );
        let cid = ctaphid_init(&mut ctap);

        // 1. Fresh device telemetry.
        let (status, _raw, body) = send_cbor(&mut ctap, cid, VENDOR_CMD_TELEMETRY, None);
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let rep0 = TelemetryReport::try_from(body.unwrap()).expect("valid TelemetryReport");
        assert_eq!(rep0.aaguid, DEFAULT_DABAO_AAGUID);
        assert!(rep0.firmware_version.starts_with("dabaoski-"));
        assert!(!rep0.attestation_provisioned);
        assert_eq!(rep0.stored_credential_count, 0);
        assert_ne!(rep0.capabilities & capability_flags::CAP_VENDOR_TELEMETRY, 0);
        assert_ne!(rep0.capabilities & capability_flags::CAP_ES384, 0);

        // 2. Create 2 resident credentials (ES256 + ES384) and re-query telemetry.
        let _c1 = make_credential(
            &mut ctap,
            cid,
            "telemetry.dabaoski.example",
            b"user-es256",
            COSE_ALG_ES256,
            true,
            [0x11; 32],
        );
        let _c2 = make_credential(
            &mut ctap,
            cid,
            "telemetry.dabaoski.example",
            b"user-es384",
            COSE_ALG_ES384,
            true,
            [0x22; 32],
        );

        let (status, raw, body) = send_cbor(&mut ctap, cid, VENDOR_CMD_TELEMETRY, None);
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let rep1 = TelemetryReport::try_from(body.unwrap()).expect("valid TelemetryReport");
        assert_eq!(rep1.stored_credential_count, 2);
        assert!(rep1.total_kv_entries >= rep0.total_kv_entries + 2);
        assert_eq!(rep1.aaguid, DEFAULT_DABAO_AAGUID);
        assert!(!rep1.attestation_provisioned);

        // Verify raw telemetry bytes never contain our RRAM wrapping key or vault key.
        assert!(!raw.windows(32).any(|w| w == [0x52; 32] || w == [0x62; 32]));
    });
}

/// E2E `0x43` `VENDOR_CMD_PROVISION_ATTESTATION` over `CTAPHID_CBOR` (`0x90`):
/// writes OpenSK persistent keys `1..=4`, survives CTAP2 `Reset` (`0x07`) AND simulated
/// RRAM cold reboot, enforces lock-once (`CTAP2_ERR_NOT_ALLOWED`), and verifies real
/// `attestation-batch` `MakeCredential` with `x5c` signed by `VaultCrypto`!
#[cfg(feature = "vendor-provisioning")]
#[test]
fn vendor_provisioning_survives_reset_and_rram_reboot_and_locks_once() {
    use dabaoski_env::dabaoski_vendor::provisioning::ProvisionAttestationRequest;
    use opensk::api::crypto::Crypto;
    use opensk::api::crypto::ec_signing::{EcPublicKey as _, EcSecretKey as _, Ecdsa};
    use opensk::api::persist::{AttestationId, Persist as _, keys as persist_keys};
    use p256::ecdsa::signature::Verifier as _;

    let vault_key = VaultWrappingKey::new([0x53; 32]);
    let rram_key = WrappingKey::new([0x63; 32]);

    let provisioned_aaguid: [u8; 16] = [
        0x3A, 0x91, 0xC4, 0x20, 0x8F, 0x11, 0x4E, 0x77,
        0x9B, 0x02, 0xD1, 0x45, 0x67, 0x89, 0xAB, 0xCD,
    ];
    assert!(is_valid_rfc4122_v4_aaguid(&provisioned_aaguid));
    let raw_att_key = vec![0x44u8; 32];
    let att_cert = vec![0x30, 0x82, 0x00, 0x20, 0xBA, 0x05, 0xCE, 0x57, 0x01, 0x02];

    // Part A: Provision 32-byte key + cert + AAGUID + Batch ID, survive CTAP2 Reset & RRAM reboot, lock-once!
    let surviving_rram = with_host_vault(vault_key.clone(), 0x5703_0001, || {
        let mut ctap = boot_vault_rram_ctap(
            MemSlotBackend::new_dabao_default(),
            &rram_key,
            0x5703,
            AutoAcceptPresence,
            self_att_customization(),
        );
        let cid = ctaphid_init(&mut ctap);

        // 1. Create a resident credential before Reset so we prove Reset wipes credentials but keeps keys 1..=4.
        let _rk = make_credential(
            &mut ctap,
            cid,
            "reset.dabaoski.example",
            b"pre-reset-user",
            COSE_ALG_ES256,
            true,
            [0x33; 32],
        );

        // 2. Send 0x43 ProvisionAttestation over CTAPHID_CBOR (0x90).
        let req = ProvisionAttestationRequest {
            aaguid: provisioned_aaguid,
            private_key: raw_att_key.clone(),
            certificate: att_cert.clone(),
            attestation_id: AttestationId::Batch,
        };
        let (status, _raw, body) = send_cbor(
            &mut ctap,
            cid,
            VENDOR_CMD_PROVISION_ATTESTATION,
            Some(req.to_cbor()),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let resp_map = body.unwrap().extract_map().unwrap();
        assert_eq!(
            map_get(&resp_map, cbor_int!(1))
                .unwrap()
                .clone()
                .extract_byte_string()
                .unwrap(),
            provisioned_aaguid
        );
        assert_eq!(
            map_get(&resp_map, cbor_int!(3))
                .unwrap()
                .clone()
                .extract_bool()
                .unwrap(),
            !cfg!(feature = "vendor-provisioning-dev-unlock")
        );

        // Verify all 4 OpenSK persistent keys 1..=4 exist.
        assert_eq!(
            ctap.env().find(persist_keys::ATTESTATION_PRIVATE_KEY).unwrap(),
            Some(raw_att_key.clone())
        );
        assert_eq!(
            ctap.env().find(persist_keys::ATTESTATION_CERTIFICATE).unwrap(),
            Some(att_cert.clone())
        );
        assert_eq!(ctap.env().aaguid().unwrap(), provisioned_aaguid);
        assert_eq!(
            ctap.env().find(persist_keys::ATTESTATION_ID).unwrap(),
            Some(vec![AttestationId::Batch as u8])
        );

        // Extract raw RRAM slot bytes for simulated cold reboot #1 (after which CTAP2 Reset is permitted).
        extract_rram_backend(&mut ctap, &rram_key)
    });

    // Cold reboot #1: run real CTAP2 authenticatorReset (0x07) over CTAPHID_CBOR (0x90) within 10 s of boot!
    let post_reset_rram = with_host_vault(vault_key.clone(), 0x5703_0002, || {
        let mut ctap = boot_vault_rram_ctap(
            surviving_rram,
            &rram_key,
            0x5704,
            AutoAcceptPresence,
            self_att_customization(),
        );
        let cid = ctaphid_init(&mut ctap);

        // Resident credential is present before Reset.
        assert_eq!(ctap.env().iter_credentials().unwrap().count(), 1);

        // Execute real CTAP2 authenticatorReset (0x07) over CTAPHID_CBOR (0x90)!
        let (reset_status, _raw, _body) = send_cbor(&mut ctap, cid, CTAP2_RESET, None);
        assert_eq!(
            reset_status,
            Ctap2StatusCode::CTAP2_OK as u8,
            "CTAP2 Reset must succeed within 10 s of boot"
        );

        // Resident credential is gone, but persistent keys 1..=4 MUST survive Reset!
        assert_eq!(ctap.env().iter_credentials().unwrap().count(), 0);
        assert_eq!(ctap.env().aaguid().unwrap(), provisioned_aaguid);
        assert_eq!(
            ctap.env().find(persist_keys::ATTESTATION_PRIVATE_KEY).unwrap(),
            Some(raw_att_key.clone())
        );
        assert_eq!(
            ctap.env().find(persist_keys::ATTESTATION_CERTIFICATE).unwrap(),
            Some(att_cert.clone())
        );
        assert_eq!(
            ctap.env().find(persist_keys::ATTESTATION_ID).unwrap(),
            Some(vec![AttestationId::Batch as u8])
        );

        // Extract raw RRAM slot bytes for simulated cold reboot #2 (post-Reset)!
        extract_rram_backend(&mut ctap, &rram_key)
    });

    // Cold reboot #2 (post-Reset): verify keys 1..=4 survived Reset + reboot, and lock-once rejects overwrite!
    with_host_vault(vault_key.clone(), 0x5703_0003, || {
        let mut ctap = boot_vault_rram_ctap(
            post_reset_rram,
            &rram_key,
            0x5709,
            AutoAcceptPresence,
            self_att_customization(),
        );
        let cid = ctaphid_init(&mut ctap);

        // GetInfo after Reset + RRAM cold reboot still advertises provisioned AAGUID!
        let (status, _raw, info_val) = send_cbor(&mut ctap, cid, CTAP2_GET_INFO, None);
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let info_map = info_val.unwrap().extract_map().unwrap();
        assert_eq!(
            map_get(&info_map, cbor_int!(3))
                .unwrap()
                .clone()
                .extract_byte_string()
                .unwrap(),
            provisioned_aaguid
        );

        // Telemetry (if enabled) reports attestation_provisioned = true and 0 credentials post-Reset.
        #[cfg(feature = "vendor-telemetry")]
        {
            use dabaoski_env::dabaoski_vendor::telemetry::TelemetryReport;
            let (st, _, tb) = send_cbor(&mut ctap, cid, VENDOR_CMD_TELEMETRY, None);
            assert_eq!(st, Ctap2StatusCode::CTAP2_OK as u8);
            let rep = TelemetryReport::try_from(tb.unwrap()).unwrap();
            assert!(rep.attestation_provisioned);
            assert_eq!(rep.aaguid, provisioned_aaguid);
            assert_eq!(rep.stored_credential_count, 0);
        }

        // 4. Second overwrite attempt MUST fail with CTAP2_ERR_NOT_ALLOWED (lock-once)!
        let overwrite_req = ProvisionAttestationRequest {
            aaguid: [0x99; 16],
            private_key: vec![0x77; 32],
            certificate: vec![0x30, 0x05, 0x01, 0x02, 0x03],
            attestation_id: AttestationId::Batch,
        };
        let (st2, _raw, _body) = send_cbor(
            &mut ctap,
            cid,
            VENDOR_CMD_PROVISION_ATTESTATION,
            Some(overwrite_req.to_cbor()),
        );
        if cfg!(feature = "vendor-provisioning-dev-unlock") {
            assert_eq!(st2, Ctap2StatusCode::CTAP2_OK as u8);
        } else {
            assert_eq!(
                st2,
                Ctap2StatusCode::CTAP2_ERR_NOT_ALLOWED as u8,
                "second 0x43 overwrite must be rejected with CTAP2_ERR_NOT_ALLOWED"
            );
            // Verify original keys 1..=4 were not altered.
            assert_eq!(ctap.env().aaguid().unwrap(), provisioned_aaguid);
            assert_eq!(
                ctap.env().find(persist_keys::ATTESTATION_PRIVATE_KEY).unwrap(),
                Some(raw_att_key.clone())
            );
            assert_eq!(
                ctap.env().find(persist_keys::ATTESTATION_CERTIFICATE).unwrap(),
                Some(att_cert.clone())
            );
        }
    });

    // Part B: Full Batch Attestation MakeCredential E2E over VaultCrypto + EncryptedPersist<RramKvStore>!
    with_host_vault(vault_key, 0x5703_0003, || {
        // Generate an ES256 batch attestation key inside isolated VaultCrypto (60-byte handle).
        type VaultEcdsaSk = <<VaultCrypto as Crypto>::Ecdsa as Ecdsa>::SecretKey;
        let mut rng = dabaoski_env::rng::EntropyRng::new(HostVaultEntropy);
        let batch_sk = VaultEcdsaSk::random(&mut rng).expect("generate batch attestation key");
        let batch_handle = batch_sk.export();
        let mut att_x = [0u8; 32];
        let mut att_y = [0u8; 32];
        batch_sk.public_key().to_coordinates(&mut att_x, &mut att_y);

        let batch_cfg = DabaoskiCustomization {
            enforce_always_uv: false,
            default_cred_protect: None,
            use_batch_attestation: true,
            ..DabaoskiCustomization::dabao_default()
        };
        let mut ctap = boot_vault_rram_ctap(
            MemSlotBackend::new_dabao_default(),
            &rram_key,
            0x5705,
            AutoAcceptPresence,
            batch_cfg,
        );
        let cid = ctaphid_init(&mut ctap);

        // Provision the 60-byte vault handle + DER cert via 0x43.
        let batch_req = ProvisionAttestationRequest {
            aaguid: provisioned_aaguid,
            private_key: batch_handle,
            certificate: att_cert.clone(),
            attestation_id: AttestationId::Batch,
        };
        let (st, _, _) = send_cbor(
            &mut ctap,
            cid,
            VENDOR_CMD_PROVISION_ATTESTATION,
            Some(batch_req.to_cbor()),
        );
        assert_eq!(st, Ctap2StatusCode::CTAP2_OK as u8);

        // Run MakeCredential with batch attestation enabled!
        let cdh = [0xABu8; 32];
        let cred = make_credential(
            &mut ctap,
            cid,
            "batch-att.dabaoski.example",
            b"batch-user",
            COSE_ALG_ES256,
            false,
            cdh,
        );
        let x5c = map_get(&cred.att_stmt, cbor_text!("x5c"))
            .expect("batch attestation must include x5c")
            .clone()
            .extract_array()
            .unwrap();
        assert_eq!(x5c.len(), 1);
        assert_eq!(x5c[0].clone().extract_byte_string().unwrap(), att_cert);

        // Verify the packed attestation signature against the batch attestation public key!
        let sig_bytes = map_get(&cred.att_stmt, cbor_text!("sig"))
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();
        let mut signed_data = cred.auth_data.clone();
        signed_data.extend_from_slice(&cdh);

        let mut sec1 = vec![0x04u8];
        sec1.extend_from_slice(&att_x);
        sec1.extend_from_slice(&att_y);
        let att_vk = p256::ecdsa::VerifyingKey::from_sec1_bytes(&sec1).unwrap();
        let der_sig = p256::ecdsa::DerSignature::try_from(sig_bytes.as_slice()).unwrap();
        att_vk
            .verify(&signed_data, &der_sig)
            .expect("batch attestation signature must verify against provisioned VaultCrypto key");
    });
}

/// E2E `0x42` `VENDOR_CMD_RAW_SIGN` over `CTAPHID_CBOR` (`0x90`) + `VaultCrypto` + `EncryptedPersist<RramKvStore>`:
/// verifies ES256 and ES384 raw signatures over `"baosk-raw-v1:" || domain || digest` via `p256`/`p384`,
/// verifies UP enforcement (declined AND `CTAPHID_CANCEL`), and verifies empty domain tags are rejected!
#[cfg(feature = "vendor-raw-sign")]
#[test]
fn vendor_raw_sign_e2e_es256_es384_up_and_domain_separation() {
    use dabaoski_env::dabaoski_vendor::raw_sign::{
        RawSignAlgorithm, RawSignRequest, build_raw_sign_message, response_keys,
    };
    use p256::ecdsa::signature::Verifier as _;

    let vault_key = VaultWrappingKey::new([0x54; 32]);
    let rram_key = WrappingKey::new([0x64; 32]);

    let (es256_cred, es384_cred, non_rk_cred, surviving_rram) =
        with_host_vault(vault_key.clone(), 0x5704_0001, || {
            let mut ctap = boot_vault_rram_ctap(
                MemSlotBackend::new_dabao_default(),
                &rram_key,
                0x5706,
                AutoAcceptPresence,
                self_att_customization(),
            );
            let cid = ctaphid_init(&mut ctap);

            // 1. Create resident ES256, resident ES384, and non-resident ES256 credentials via VaultCrypto!
            let es256 = make_credential(
                &mut ctap,
                cid,
                "cli.dabaoski.example",
                b"cli-es256",
                COSE_ALG_ES256,
                true,
                [0xA1; 32],
            );
            let es384 = make_credential(
                &mut ctap,
                cid,
                "cli.dabaoski.example",
                b"cli-es384",
                COSE_ALG_ES384,
                true,
                [0xA2; 32],
            );
            let non_rk = make_credential(
                &mut ctap,
                cid,
                "nonrk.dabaoski.example",
                b"cli-nonrk",
                COSE_ALG_ES256,
                false,
                [0xA3; 32],
            );

            // 2. Sign with ES256 resident credential via 0x42 RawSign.
            let digest256 = [0x25u8; 32];
            let domain256 = "git-commit-v1";
            let req256 = RawSignRequest {
                key_ref: es256.cred_id.clone(),
                alg: RawSignAlgorithm::Es256,
                domain_tag: String::from(domain256),
                digest: digest256.to_vec(),
                rp_id: None,
            };
            let (st, _raw, body) = send_cbor(&mut ctap, cid, VENDOR_CMD_RAW_SIGN, Some(req256.to_cbor()));
            assert_eq!(st, Ctap2StatusCode::CTAP2_OK as u8);
            let resp_map = body.unwrap().extract_map().unwrap();
            let sig_der256 = map_get(&resp_map, cbor_int!(response_keys::SIGNATURE))
                .unwrap()
                .clone()
                .extract_byte_string()
                .unwrap();
            assert_eq!(
                map_get(&resp_map, cbor_int!(response_keys::ALG))
                    .unwrap()
                    .clone()
                    .extract_integer()
                    .unwrap(),
                COSE_ALG_ES256
            );

            // Verify against the MakeCredential P-256 public key over `"baosk-raw-v1:" || domain || digest`.
            let mut sec1_256 = vec![0x04u8];
            sec1_256.extend_from_slice(&es256.pub_x);
            sec1_256.extend_from_slice(&es256.pub_y);
            let vk256 = p256::ecdsa::VerifyingKey::from_sec1_bytes(&sec1_256).unwrap();
            let sig256 = p256::ecdsa::DerSignature::try_from(sig_der256.as_slice()).unwrap();
            let msg256 = build_raw_sign_message(domain256, &digest256);
            assert!(msg256.starts_with(b"baosk-raw-v1:git-commit-v1"));
            vk256
                .verify(&msg256, &sig256)
                .expect("VaultCrypto ES256 RawSign signature must verify via p256");
            // Domain separation check: raw digest without `"baosk-raw-v1:"` prefix MUST NOT verify.
            assert!(vk256.verify(&digest256, &sig256).is_err());

            // 3. Sign with ES384 resident credential via 0x42 RawSign.
            let digest384 = [0x38u8; 48];
            let domain384 = "firmware-manifest";
            let req384 = RawSignRequest {
                key_ref: es384.cred_id.clone(),
                alg: RawSignAlgorithm::Es384,
                domain_tag: String::from(domain384),
                digest: digest384.to_vec(),
                rp_id: None,
            };
            let (st, _raw, body) = send_cbor(&mut ctap, cid, VENDOR_CMD_RAW_SIGN, Some(req384.to_cbor()));
            assert_eq!(st, Ctap2StatusCode::CTAP2_OK as u8);
            let resp_map384 = body.unwrap().extract_map().unwrap();
            let sig_der384 = map_get(&resp_map384, cbor_int!(response_keys::SIGNATURE))
                .unwrap()
                .clone()
                .extract_byte_string()
                .unwrap();

            let mut sec1_384 = vec![0x04u8];
            sec1_384.extend_from_slice(&es384.pub_x);
            sec1_384.extend_from_slice(&es384.pub_y);
            let vk384 = p384::ecdsa::VerifyingKey::from_sec1_bytes(&sec1_384).unwrap();
            let sig384 = p384::ecdsa::DerSignature::try_from(sig_der384.as_slice()).unwrap();
            let msg384 = build_raw_sign_message(domain384, &digest384);
            vk384
                .verify(&msg384, &sig384)
                .expect("VaultCrypto ES384 RawSign signature must verify via p384");
            assert!(vk384.verify(&digest384, &sig384).is_err());

            // 4. Sign with non-resident ES256 credential using optional `rp_id` (key 5).
            let req_non_rk = RawSignRequest {
                key_ref: non_rk.cred_id.clone(),
                alg: RawSignAlgorithm::Es256,
                domain_tag: String::from("age-plugin"),
                digest: digest256.to_vec(),
                rp_id: Some(String::from("nonrk.dabaoski.example")),
            };
            let (st, _raw, body) =
                send_cbor(&mut ctap, cid, VENDOR_CMD_RAW_SIGN, Some(req_non_rk.to_cbor()));
            assert_eq!(st, Ctap2StatusCode::CTAP2_OK as u8);
            let non_rk_sig_bytes = map_get(
                &body.unwrap().extract_map().unwrap(),
                cbor_int!(response_keys::SIGNATURE),
            )
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();
            let mut sec1_non_rk = vec![0x04u8];
            sec1_non_rk.extend_from_slice(&non_rk.pub_x);
            sec1_non_rk.extend_from_slice(&non_rk.pub_y);
            let vk_non_rk = p256::ecdsa::VerifyingKey::from_sec1_bytes(&sec1_non_rk).unwrap();
            let sig_non_rk = p256::ecdsa::DerSignature::try_from(non_rk_sig_bytes.as_slice()).unwrap();
            vk_non_rk
                .verify(&build_raw_sign_message("age-plugin", &digest256), &sig_non_rk)
                .expect("non-resident ES256 RawSign signature must verify");

            // 5. Reject empty domain_tag!
            let empty_domain_req = RawSignRequest {
                key_ref: es256.cred_id.clone(),
                alg: RawSignAlgorithm::Es256,
                domain_tag: String::new(),
                digest: digest256.to_vec(),
                rp_id: None,
            };
            let (st, _, _) = send_cbor(
                &mut ctap,
                cid,
                VENDOR_CMD_RAW_SIGN,
                Some(empty_domain_req.to_cbor()),
            );
            assert_eq!(
                st,
                Ctap2StatusCode::CTAP1_ERR_INVALID_PARAMETER as u8,
                "empty domain_tag must be rejected"
            );

            // 6. Reject algorithm mismatch (ES384 credential requested with ES256)!
            let mismatch_req = RawSignRequest {
                key_ref: es384.cred_id.clone(),
                alg: RawSignAlgorithm::Es256,
                domain_tag: String::from("mismatch"),
                digest: digest256.to_vec(),
                rp_id: None,
            };
            let (st, _, _) = send_cbor(
                &mut ctap,
                cid,
                VENDOR_CMD_RAW_SIGN,
                Some(mismatch_req.to_cbor()),
            );
            assert_eq!(st, Ctap2StatusCode::CTAP2_ERR_INVALID_CREDENTIAL as u8);

            let rram_snapshot = extract_rram_backend(&mut ctap, &rram_key);
            (es256, es384, non_rk, rram_snapshot)
        });

    let _ = (es384_cred, non_rk_cred);

    // 7. Declined User Presence MUST reject 0x42 RawSign with CTAP2_ERR_OPERATION_DENIED!
    with_host_vault(vault_key.clone(), 0x5704_0002, || {
        let mut ctap = boot_vault_rram_ctap(
            surviving_rram.clone(),
            &rram_key,
            0x5707,
            AlwaysDeclinePresence,
            self_att_customization(),
        );
        let cid = ctaphid_init(&mut ctap);
        let req = RawSignRequest {
            key_ref: es256_cred.cred_id.clone(),
            alg: RawSignAlgorithm::Es256,
            domain_tag: String::from("declined-op"),
            digest: vec![0x99; 32],
            rp_id: None,
        };
        let (st, _raw, body) = send_cbor(&mut ctap, cid, VENDOR_CMD_RAW_SIGN, Some(req.to_cbor()));
        assert_eq!(
            st,
            Ctap2StatusCode::CTAP2_ERR_OPERATION_DENIED as u8,
            "declined UP must abort RawSign"
        );
        assert!(body.is_none(), "rejected RawSign must not return any signature payload");
    });

    // 8. Pending UP + CTAPHID_CANCEL MUST abort 0x42 RawSign with CTAP2_ERR_KEEPALIVE_CANCEL!
    with_host_vault(vault_key, 0x5704_0003, || {
        let mut ctap = boot_vault_rram_ctap(
            surviving_rram,
            &rram_key,
            0x5708,
            AlwaysPendingPresence,
            self_att_customization(),
        );
        let cid = ctaphid_init(&mut ctap);
        let req = RawSignRequest {
            key_ref: es256_cred.cred_id.clone(),
            alg: RawSignAlgorithm::Es256,
            domain_tag: String::from("canceled-op"),
            digest: vec![0x77; 32],
            rp_id: None,
        };
        let mut payload = vec![VENDOR_CMD_RAW_SIGN];
        cbor::writer::write(req.to_cbor(), &mut payload).unwrap();
        for pkt in frame_ctaphid_message(cid, CTAPHID_CBOR, &payload) {
            ctap.env().usb.push_incoming(pkt);
        }
        // Immediately queue CTAPHID_CANCEL so wait_with_timeout receives it during UP check!
        for pkt in frame_ctaphid_message(cid, CTAPHID_CANCEL, &[]) {
            ctap.env().usb.push_incoming(pkt);
        }
        while poll_hid_once(&mut ctap, 100).unwrap() {}
        let (resp_cmd, raw) = read_ctaphid_response(&mut ctap, cid);
        assert_eq!(resp_cmd, CTAPHID_CBOR);
        assert_eq!(
            raw,
            vec![Ctap2StatusCode::CTAP2_ERR_KEEPALIVE_CANCEL as u8],
            "CTAPHID_CANCEL during UP wait must abort RawSign"
        );
    });
}
