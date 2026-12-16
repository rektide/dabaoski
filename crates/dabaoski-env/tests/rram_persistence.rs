//! End-to-end CTAP2 ES384 persistence & simulated-reboot integration test over
//! `EncryptedPersist<RramKvStore<MemSlotBackend>, TestEntropy>` (`baosk-llj.2`, `baosk-llj.3`).

extern crate alloc;

use dabaoski_crypto::TestEntropy;
use dabaoski_env::clock::ManualClock;
use dabaoski_env::customization::DabaoskiCustomization;
use dabaoski_env::{DabaoskiEnv, poll_hid_once};
use dabaoski_presence::AutoAcceptPresence;
use dabaoski_store::{EncryptedPersist, MemSlotBackend, RramKvStore, WrappingKey};
use dabaoski_usb::{HidPacket, MockTransport};
use opensk::Ctap;
use opensk::ctap::status_code::Ctap2StatusCode;
use sk_cbor as cbor;
use sk_cbor::{cbor_array, cbor_bytes, cbor_int, cbor_map, cbor_text};

const BROADCAST_CID: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
const CTAPHID_INIT: u8 = 0x06;
const CTAPHID_CBOR: u8 = 0x10;
const CTAPHID_KEEPALIVE: u8 = 0x3B;

const CTAP2_MAKE_CREDENTIAL: u8 = 0x01;
const CTAP2_GET_ASSERTION: u8 = 0x02;

const COSE_ALG_ES384: i64 = -35;
const COSE_CRV_P384: i64 = 2;

type EncryptedRramStore = EncryptedPersist<RramKvStore<MemSlotBackend>, TestEntropy>;
type RramCtapEnv =
    DabaoskiEnv<EncryptedRramStore, MockTransport, TestEntropy, AutoAcceptPresence, ManualClock>;

fn boot_ctap(backend: MemSlotBackend, wrapping_key: &WrappingKey, boot_seed: u64) -> Ctap<RramCtapEnv> {
    let kv = RramKvStore::open(backend).expect("open RramKvStore");
    let store = EncryptedPersist::new(kv, wrapping_key, TestEntropy::new(boot_seed ^ 0xAEAD));
    let customization = DabaoskiCustomization {
        enforce_always_uv: false,
        default_cred_protect: None,
        use_batch_attestation: false,
        ..DabaoskiCustomization::dabao_default()
    };
    let env = DabaoskiEnv::new(
        store,
        MockTransport::default(),
        TestEntropy::new(boot_seed),
        AutoAcceptPresence,
        ManualClock::new(1_000),
        customization,
        false,
    );
    // `Ctap::new(env)` runs `env.persist().init()` automatically on boot.
    Ctap::new(env)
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

fn ctaphid_roundtrip(
    ctap: &mut Ctap<RramCtapEnv>,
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

fn ctaphid_init(ctap: &mut Ctap<RramCtapEnv>) -> [u8; 4] {
    let nonce = [0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80];
    let (resp_cmd, resp) = ctaphid_roundtrip(ctap, BROADCAST_CID, CTAPHID_INIT, &nonce);
    assert_eq!(resp_cmd, CTAPHID_INIT);
    assert_eq!(resp.len(), 17);
    assert_eq!(&resp[..8], &nonce);
    resp[8..12].try_into().unwrap()
}

fn send_cbor(
    ctap: &mut Ctap<RramCtapEnv>,
    cid: [u8; 4],
    ctap_cmd: u8,
    body: cbor::Value,
) -> (u8, Option<cbor::Value>) {
    let mut payload = vec![ctap_cmd];
    cbor::writer::write(body, &mut payload).expect("CBOR encode");
    let (resp_cmd, resp) = ctaphid_roundtrip(ctap, cid, CTAPHID_CBOR, &payload);
    assert_eq!(resp_cmd, CTAPHID_CBOR);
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

fn extract_sign_count(auth_data: &[u8]) -> u32 {
    assert!(auth_data.len() >= 37, "authData shorter than 37 bytes");
    u32::from_be_bytes([auth_data[33], auth_data[34], auth_data[35], auth_data[36]])
}

#[test]
fn ctap2_es384_resident_credential_persists_across_simulated_rram_reboot() {
    let wrapping_key = WrappingKey::new([0x7E; 32]);
    let rp_id = "es384-reboot.example.com";
    let user_id = b"user-es384-rram-001";
    let user_name = "alice-rram@example.com";

    // =========================================================================
    // Boot #1: Fresh 44 KiB Dabao RRAM -> MakeCredential (ES384, rk=true) -> GetAssertion
    // =========================================================================
    let mut ctap1 = boot_ctap(MemSlotBackend::new_dabao_default(), &wrapping_key, 0xB007_0001);
    let cid1 = ctaphid_init(&mut ctap1);

    let mc_req = cbor_map! {
        1 => cbor_bytes!(vec![0xAA; 32]),
        2 => cbor_map! {
            "id" => rp_id,
            "name" => "Dabaoski RRAM Persistence RP",
        },
        3 => cbor_map! {
            "id" => cbor_bytes!(user_id.to_vec()),
            "name" => user_name,
            "displayName" => "Alice RRAM",
        },
        4 => cbor_array![
            cbor_map! {
                "alg" => COSE_ALG_ES384,
                "type" => "public-key",
            }
        ],
        7 => cbor_map! {
            "rk" => true,
        },
    };
    let (status, mc_resp) = send_cbor(&mut ctap1, cid1, CTAP2_MAKE_CREDENTIAL, mc_req);
    assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
    let mc_map = mc_resp.expect("MakeCredential payload").extract_map().unwrap();
    let mc_auth_data = map_get(&mc_map, cbor_int!(2))
        .expect("authData")
        .clone()
        .extract_byte_string()
        .unwrap();
    let mc_sign_count = extract_sign_count(&mc_auth_data);
    let cred_id_len = u16::from_be_bytes([mc_auth_data[53], mc_auth_data[54]]) as usize;
    let cred_id = mc_auth_data[55..55 + cred_id_len].to_vec();

    // Confirm COSE key is ES384 / P-384 (48-byte coordinates).
    let cose_map = cbor::reader::read(&mc_auth_data[55 + cred_id_len..])
        .unwrap()
        .extract_map()
        .unwrap();
    assert_eq!(
        map_get(&cose_map, cbor_int!(3)).unwrap().clone().extract_integer().unwrap(),
        COSE_ALG_ES384
    );
    assert_eq!(
        map_get(&cose_map, cbor_int!(-1)).unwrap().clone().extract_integer().unwrap(),
        COSE_CRV_P384
    );

    // Pre-reboot discoverable GetAssertion (no allowList).
    let ga_req = || {
        cbor_map! {
            1 => rp_id,
            2 => cbor_bytes!(vec![0xBB; 32]),
        }
    };
    let (status, ga1_resp) = send_cbor(&mut ctap1, cid1, CTAP2_GET_ASSERTION, ga_req());
    assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
    let ga1_map = ga1_resp.expect("GetAssertion #1").extract_map().unwrap();
    let ga1_auth_data = map_get(&ga1_map, cbor_int!(2))
        .expect("authData")
        .clone()
        .extract_byte_string()
        .unwrap();
    let ga1_sig = map_get(&ga1_map, cbor_int!(3))
        .expect("signature")
        .clone()
        .extract_byte_string()
        .unwrap();
    let ga1_sign_count = extract_sign_count(&ga1_auth_data);
    assert!(
        ga1_sign_count > mc_sign_count,
        "GetAssertion #1 signCount ({ga1_sign_count}) must exceed MakeCredential ({mc_sign_count})"
    );
    assert_eq!(ga1_sig[0], 0x30, "DER SEQUENCE tag for ES384 signature");
    assert!(
        (98..=104).contains(&ga1_sig.len()),
        "unexpected P-384 DER signature length: {}",
        ga1_sig.len()
    );

    // =========================================================================
    // Simulated Power Loss / Reboot: extract raw MemSlotBackend and drop Ctap
    // =========================================================================
    let dummy_store = EncryptedPersist::new(
        RramKvStore::open(MemSlotBackend::new_dabao_default()).unwrap(),
        &wrapping_key,
        TestEntropy::new(0),
    );
    let live_store = core::mem::replace(&mut ctap1.env().store, dummy_store);
    drop(ctap1);
    let surviving_rram = live_store.into_inner().into_backend();
    assert!(
        surviving_rram.write_count() > 0,
        "RRAM backend must have recorded slot writes before reboot"
    );

    // Verify at-rest confidentiality: neither RP ID nor username appears in raw RRAM slots.
    let raw_rram_bytes: Vec<u8> = surviving_rram
        .slots()
        .iter()
        .flat_map(|s| s.iter().copied())
        .collect();
    assert!(
        !raw_rram_bytes.windows(rp_id.len()).any(|w| w == rp_id.as_bytes()),
        "RP ID leaked in plaintext to RRAM slots!"
    );
    assert!(
        !raw_rram_bytes
            .windows(user_name.len())
            .any(|w| w == user_name.as_bytes()),
        "user name leaked in plaintext to RRAM slots!"
    );

    // =========================================================================
    // Boot #2: Fresh Ctap from surviving MemSlotBackend -> discoverable GetAssertion
    // =========================================================================
    let mut ctap2 = boot_ctap(surviving_rram.clone(), &wrapping_key, 0xB007_0002);
    let cid2 = ctaphid_init(&mut ctap2);

    let (status, ga2_resp) = send_cbor(&mut ctap2, cid2, CTAP2_GET_ASSERTION, ga_req());
    assert_eq!(
        status,
        Ctap2StatusCode::CTAP2_OK as u8,
        "post-reboot discoverable ES384 GetAssertion must succeed"
    );
    let ga2_map = ga2_resp.expect("GetAssertion #2").extract_map().unwrap();
    let ga2_cred = map_get(&ga2_map, cbor_int!(1))
        .expect("credential descriptor")
        .clone()
        .extract_map()
        .unwrap();
    let ga2_cred_id = map_get(&ga2_cred, cbor_text!("id"))
        .expect("credential id")
        .clone()
        .extract_byte_string()
        .unwrap();
    assert_eq!(
        ga2_cred_id, cred_id,
        "post-reboot assertion must use the persisted ES384 credential"
    );

    let ga2_auth_data = map_get(&ga2_map, cbor_int!(2))
        .expect("authData")
        .clone()
        .extract_byte_string()
        .unwrap();
    assert_ne!(ga2_auth_data[32] & 0x01, 0, "UP flag must be set");
    let ga2_sign_count = extract_sign_count(&ga2_auth_data);
    assert!(
        ga2_sign_count > ga1_sign_count,
        "post-reboot signCount ({ga2_sign_count}) must increment past pre-reboot ({ga1_sign_count})"
    );

    let ga2_sig = map_get(&ga2_map, cbor_int!(3))
        .expect("signature")
        .clone()
        .extract_byte_string()
        .unwrap();
    assert_eq!(ga2_sig[0], 0x30);
    assert!((98..=104).contains(&ga2_sig.len()));
    assert_ne!(ga2_sig, ga1_sig, "ECDSA signatures must use fresh nonces");

    // =========================================================================
    // Boot #3 (negative test): Wrong wrapping key fails to read persisted state
    // =========================================================================
    let wrong_key = WrappingKey::new([0x00; 32]);
    let mut ctap_wrong = boot_ctap(surviving_rram, &wrong_key, 0xB007_0003);
    let cid_wrong = ctaphid_init(&mut ctap_wrong);
    let (wrong_status, _) = send_cbor(&mut ctap_wrong, cid_wrong, CTAP2_GET_ASSERTION, ga_req());
    assert_ne!(
        wrong_status,
        Ctap2StatusCode::CTAP2_OK as u8,
        "booting with wrong wrapping key must not succeed on GetAssertion"
    );
}
