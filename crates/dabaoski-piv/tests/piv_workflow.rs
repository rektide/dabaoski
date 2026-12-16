//! Comprehensive host integration tests for `dabaoski-piv`:
//! - ISO 7816-4 APDU parsing (Cases 1..4E), command chaining, and `GET RESPONSE` chaining
//! - BER-TLV multi-byte tags & extended lengths
//! - Full OpenSC / `yubico-piv-tool` workflow (SELECT, CHUID/CCC/Discovery/VERSION/SERIAL,
//!   PIN verify/change/logout, AES-256 9B witness & challenge mutual auth, SET MGMT KEY,
//!   P-256 & P-384 keygen, 2.2 KiB chained PUT DATA + GET RESPONSE cert round-trip,
//!   P-256 & P-384 ECDSA signing + cryptographic verification, P-256 & P-384 ECDH parity)
//! - Per-slot `PinPolicy::{Never, Once, Always}` and `TouchPolicy::{Never, Always, Cached}`
//! - 3x PIN lockout, PUK `RESET RETRY COUNTER`, and locked-out factory `RESET` (`0xFB`)
//! - Full 17,920-slot Dabao `xous-core-keysize` RRAM reboot persistence over
//!   `slots 9,728..17,920` verifying 0-byte overlap with `0..1,536` and `1,536..9,728`.

use std::collections::VecDeque;

use dabaoski_crypto::TestEntropy;
use dabaoski_piv::apdu::{
    ApduResponse, CommandApdu, SW_AUTH_BLOCKED, SW_CLA_NOT_SUPPORTED,
    SW_CONDITIONS_NOT_SATISFIED, SW_FILE_NOT_FOUND, SW_OK, SW_SECURITY_STATUS, SW_WRONG_LENGTH,
    sw_bytes_remaining, sw_verify_fail,
};
use dabaoski_piv::applet::{
    DEFAULT_AES256_MGMT_KEY, DEFAULT_PIN_PADDED, DEFAULT_PUK_PADDED, PIV_FIRMWARE_VERSION,
    build_get_data_apdu, build_put_data_payload, ins, pad_pin,
};
use dabaoski_piv::crypto::{HostPivCrypto, PivAes256Block, PivWrappingKey, SoftAes256};
use dabaoski_piv::ipc::{
    PivIpcStatus, decode_request_page, decode_response_page, encode_request_page,
    encode_response_page,
};
use dabaoski_piv::slots::{
    OBJ_CARD_CAPABILITY_CONTAINER, OBJ_CERT_9A, OBJ_CHUID, OBJ_DISCOVERY, PIV_AID_FULL,
    PIV_AID_PREFIX, PinPolicy, PivAlgorithm, PivSlot, TouchPolicy,
};
use dabaoski_piv::storage::{
    MemPivStore, PIV_SLOT_COUNT, PIV_SLOT_END, PIV_SLOT_START, PartitionedSlotBackend,
    RramPivStore,
};
use dabaoski_piv::tlv::{TlvError, encode_tlv, find_tag, parse_one, push_tlv};
use dabaoski_piv::{MockClock, PivApplet};
use dabaoski_presence::{AutoAcceptPresence, PresenceOutcome, PresenceProvider};
use dabaoski_store::{MemSlotBackend, SLOT_SIZE, SlotBackend, StoreError, WrappingKey};
use p256::ecdsa::signature::hazmat::PrehashVerifier as _;

/// Controllable presence provider recording check cycles and serving queued outcomes.
struct ScriptedPresence {
    outcomes: VecDeque<PresenceOutcome>,
    begin_calls: usize,
    end_calls: usize,
}

impl ScriptedPresence {
    fn new(outcomes: impl IntoIterator<Item = PresenceOutcome>) -> Self {
        Self {
            outcomes: outcomes.into_iter().collect(),
            begin_calls: 0,
            end_calls: 0,
        }
    }

    fn push(&mut self, outcome: PresenceOutcome) {
        self.outcomes.push_back(outcome);
    }
}

impl PresenceProvider for ScriptedPresence {
    fn begin_check(&mut self) {
        self.begin_calls += 1;
    }

    fn poll_presence(&mut self) -> PresenceOutcome {
        self.outcomes.pop_front().unwrap_or(PresenceOutcome::Pending)
    }

    fn end_check(&mut self) {
        self.end_calls += 1;
    }
}

fn send_and_collect<C, S, P, T>(
    applet: &mut PivApplet<C, S, P, T>,
    cmd: &[u8],
) -> (Vec<u8>, u16, usize)
where
    C: dabaoski_piv::PivCrypto,
    S: dabaoski_piv::PivStore,
    P: PresenceProvider,
    T: dabaoski_piv::ClockProvider,
{
    let mut resp = applet.process_apdu(cmd);
    let mut full = resp.data;
    let mut get_resp_count = 0usize;
    while (resp.sw & 0xFF00) == 0x6100 {
        let le_byte = (resp.sw & 0x00FF) as u8;
        let get_resp = [0x00, ins::GET_RESPONSE, 0x00, 0x00, le_byte];
        resp = applet.process_apdu(&get_resp);
        full.extend_from_slice(&resp.data);
        get_resp_count += 1;
    }
    (full, resp.sw, get_resp_count)
}

fn send_chained<C, S, P, T>(
    applet: &mut PivApplet<C, S, P, T>,
    ins_byte: u8,
    p1: u8,
    p2: u8,
    payload: &[u8],
    chunk_size: usize,
) -> ApduResponse
where
    C: dabaoski_piv::PivCrypto,
    S: dabaoski_piv::PivStore,
    P: PresenceProvider,
    T: dabaoski_piv::ClockProvider,
{
    let chunks: Vec<&[u8]> = payload.chunks(chunk_size).collect();
    assert!(!chunks.is_empty());
    for (idx, chunk) in chunks.iter().enumerate() {
        let is_last = idx + 1 == chunks.len();
        let apdu = CommandApdu {
            cla: if is_last { 0x00 } else { 0x10 },
            ins: ins_byte,
            p1,
            p2,
            data: chunk.to_vec(),
            le: None,
        }
        .to_bytes();
        let resp = applet.process_apdu(&apdu);
        if !is_last {
            assert_eq!(resp.sw, SW_OK, "chained intermediate chunk {idx} must return 9000");
        } else {
            return resp;
        }
    }
    unreachable!()
}

fn select_piv<C, S, P, T>(applet: &mut PivApplet<C, S, P, T>, aid: &[u8]) -> ApduResponse
where
    C: dabaoski_piv::PivCrypto,
    S: dabaoski_piv::PivStore,
    P: PresenceProvider,
    T: dabaoski_piv::ClockProvider,
{
    let apdu = CommandApdu {
        cla: 0x00,
        ins: ins::SELECT,
        p1: 0x04,
        p2: 0x00,
        data: aid.to_vec(),
        le: Some(256),
    }
    .to_bytes();
    applet.process_apdu(&apdu)
}

fn verify_pin<C, S, P, T>(applet: &mut PivApplet<C, S, P, T>, pin: &[u8; 8]) -> ApduResponse
where
    C: dabaoski_piv::PivCrypto,
    S: dabaoski_piv::PivStore,
    P: PresenceProvider,
    T: dabaoski_piv::ClockProvider,
{
    let apdu = CommandApdu {
        cla: 0x00,
        ins: ins::VERIFY,
        p1: 0x00,
        p2: 0x80,
        data: pin.to_vec(),
        le: None,
    }
    .to_bytes();
    applet.process_apdu(&apdu)
}

fn authenticate_9b_witness_mutual<C, S, P, T>(
    applet: &mut PivApplet<C, S, P, T>,
    mgmt_key: &[u8; 32],
) -> ApduResponse
where
    C: dabaoski_piv::PivCrypto,
    S: dabaoski_piv::PivStore,
    P: PresenceProvider,
    T: dabaoski_piv::ClockProvider,
{
    // Step 1: Request encrypted witness (`7C 02 80 00`)
    let req1 = CommandApdu {
        cla: 0x00,
        ins: ins::GENERAL_AUTHENTICATE,
        p1: PivAlgorithm::Aes256 as u8,
        p2: PivSlot::CardManagement as u8,
        data: encode_tlv(0x7C, &encode_tlv(0x80, &[])),
        le: Some(256),
    }
    .to_bytes();
    let resp1 = applet.process_apdu(&req1);
    assert_eq!(resp1.sw, SW_OK);

    let (t7c, rest) = parse_one(&resp1.data).unwrap();
    assert_eq!(t7c.tag, 0x7C);
    assert!(rest.is_empty());
    let enc_witness = find_tag(t7c.value, 0x80).unwrap().unwrap();
    assert_eq!(enc_witness.len(), 16);

    let mut plain_witness = [0u8; 16];
    plain_witness.copy_from_slice(enc_witness);
    SoftAes256::decrypt_block(mgmt_key, &mut plain_witness);

    // Step 2: Return decrypted witness + host challenge for mutual authentication
    let host_challenge: [u8; 16] = [
        0xA1, 0xB2, 0xC3, 0xD4, 0xE5, 0xF6, 0x07, 0x18, 0x29, 0x3A, 0x4B, 0x5C, 0x6D, 0x7E, 0x8F,
        0x90,
    ];
    let mut inner = Vec::new();
    push_tlv(&mut inner, 0x80, &plain_witness);
    push_tlv(&mut inner, 0x81, &host_challenge);
    let req2 = CommandApdu {
        cla: 0x00,
        ins: ins::GENERAL_AUTHENTICATE,
        p1: PivAlgorithm::Aes256 as u8,
        p2: PivSlot::CardManagement as u8,
        data: encode_tlv(0x7C, &inner),
        le: Some(256),
    }
    .to_bytes();
    let resp2 = applet.process_apdu(&req2);
    if resp2.sw == SW_OK {
        // Verify card encrypted our host_challenge accurately
        let (r7c, _) = parse_one(&resp2.data).unwrap();
        let card_resp = find_tag(r7c.value, 0x82).unwrap().unwrap();
        let mut expected = host_challenge;
        SoftAes256::encrypt_block(mgmt_key, &mut expected);
        assert_eq!(card_resp, &expected);
    }
    resp2
}

fn generate_key<C, S, P, T>(
    applet: &mut PivApplet<C, S, P, T>,
    slot: PivSlot,
    alg: PivAlgorithm,
    pin_policy: Option<PinPolicy>,
    touch_policy: Option<TouchPolicy>,
) -> (Vec<u8>, u16)
where
    C: dabaoski_piv::PivCrypto,
    S: dabaoski_piv::PivStore,
    P: PresenceProvider,
    T: dabaoski_piv::ClockProvider,
{
    let mut inner = Vec::new();
    push_tlv(&mut inner, 0x80, &[alg as u8]);
    if let Some(pp) = pin_policy {
        push_tlv(&mut inner, 0xAA, &[pp as u8]);
    }
    if let Some(tp) = touch_policy {
        push_tlv(&mut inner, 0xAB, &[tp as u8]);
    }
    let apdu = CommandApdu {
        cla: 0x00,
        ins: ins::GENERATE_ASYMMETRIC_KEY_PAIR,
        p1: 0x00,
        p2: slot as u8,
        data: encode_tlv(0xAC, &inner),
        le: Some(256),
    }
    .to_bytes();
    let resp = applet.process_apdu(&apdu);
    if resp.sw != SW_OK {
        return (Vec::new(), resp.sw);
    }
    let (t7f49, rest) = parse_one(&resp.data).unwrap();
    assert_eq!(t7f49.tag, 0x7F49);
    assert!(rest.is_empty());
    let pub_sec1 = find_tag(t7f49.value, 0x86).unwrap().unwrap().to_vec();
    (pub_sec1, resp.sw)
}

#[test]
fn apdu_cases_tlv_and_ipc_framing() {
    // Case 1
    let c1 = CommandApdu::parse(&[0x00, 0xFD, 0x00, 0x00]).unwrap();
    assert!(c1.data.is_empty() && c1.le.is_none());

    // Case 2S (`Le = 0x00` => 256)
    let c2s = CommandApdu::parse(&[0x00, 0xC0, 0x00, 0x00, 0x00]).unwrap();
    assert_eq!(c2s.le, Some(256));

    // Case 2E (`00 02 00` => 512)
    let c2e = CommandApdu::parse(&[0x00, 0xCB, 0x3F, 0xFF, 0x00, 0x02, 0x00]).unwrap();
    assert_eq!(c2e.le, Some(512));

    // Case 3S & 4S
    let c3s = CommandApdu::parse(&[0x00, 0x20, 0x00, 0x80, 0x02, 0xAA, 0xBB]).unwrap();
    assert_eq!(c3s.data, vec![0xAA, 0xBB]);
    assert_eq!(c3s.le, None);

    let c4s = CommandApdu::parse(&[0x00, 0xA4, 0x04, 0x00, 0x02, 0xA0, 0x00, 0x00]).unwrap();
    assert_eq!(c4s.data, vec![0xA0, 0x00]);
    assert_eq!(c4s.le, Some(256));

    // Case 3E & 4E round-trip
    let big = CommandApdu {
        cla: 0x00,
        ins: ins::PUT_DATA,
        p1: 0x3F,
        p2: 0xFF,
        data: vec![0x5A; 300],
        le: Some(1024),
    };
    let parsed_big = CommandApdu::parse(&big.to_bytes()).unwrap();
    assert_eq!(parsed_big, big);

    // Invalid lengths
    assert_eq!(CommandApdu::parse(&[0x00, 0xA4, 0x04]), Err(SW_WRONG_LENGTH));
    assert_eq!(
        CommandApdu::parse(&[0x00, 0x20, 0x00, 0x80, 0x05, 0x01]),
        Err(SW_WRONG_LENGTH)
    );

    // ISO 7816-4 `61 XX` SW semantics
    assert_eq!(sw_bytes_remaining(500), 0x6100);
    assert_eq!(sw_bytes_remaining(256), 0x6100);
    assert_eq!(sw_bytes_remaining(255), 0x61FF);
    assert_eq!(sw_bytes_remaining(17), 0x6111);

    // BER-TLV multi-byte tags & 0x82 length round-trip
    let big_val = vec![0xCC; 2200];
    let encoded = encode_tlv(0x5FC105, &big_val);
    let (decoded, rest) = parse_one(&encoded).unwrap();
    assert!(rest.is_empty());
    assert_eq!(decoded.tag, 0x5FC105);
    assert_eq!(decoded.value, big_val.as_slice());
    // Indefinite length rejected
    assert_eq!(parse_one(&[0x53, 0x80, 0x00, 0x00]), Err(TlvError::InvalidLength));

    // Xous single-page IPC framing
    let mut page = [0u8; 4096];
    let sample_cmd = [0x00, 0xFD, 0x00, 0x00];
    encode_request_page(&mut page, &sample_cmd).unwrap();
    assert_eq!(decode_request_page(&page).unwrap(), &sample_cmd);
    let sample_resp = [5, 4, 3, 0x90, 0x00];
    encode_response_page(&mut page, PivIpcStatus::Ok, &sample_resp);
    assert_eq!(
        decode_response_page(&page).unwrap(),
        (PivIpcStatus::Ok, &sample_resp[..])
    );
}

#[test]
fn full_opensc_yubico_ecc_piv_workflow() {
    let crypto = HostPivCrypto::new(&PivWrappingKey::new([0x42; 32]), TestEntropy::new(0x101));
    let mut applet = PivApplet::new(
        crypto,
        MemPivStore::new(),
        ScriptedPresence::new([]),
        MockClock::new(1_000),
    );

    // Reject commands before SELECT
    assert_eq!(
        applet.process_apdu(&[0x00, ins::GET_VERSION, 0x00, 0x00]).sw,
        SW_CONDITIONS_NOT_SATISFIED
    );

    // Reject invalid CLA
    assert_eq!(
        applet.process_apdu(&[0x80, ins::SELECT, 0x04, 0x00]).sw,
        SW_CLA_NOT_SUPPORTED
    );

    // Reject non-PIV AID
    assert_eq!(
        select_piv(&mut applet, &[0xA0, 0x00, 0x00, 0x00, 0x01]).sw,
        SW_FILE_NOT_FOUND
    );

    // SELECT with 5-byte prefix AND full 11-byte AID
    let sel_prefix = select_piv(&mut applet, PIV_AID_PREFIX);
    assert_eq!(sel_prefix.sw, SW_OK);
    let sel = select_piv(&mut applet, PIV_AID_FULL);
    assert_eq!(sel.sw, SW_OK);
    let (apt, rest) = parse_one(&sel.data).unwrap();
    assert_eq!(apt.tag, 0x61);
    assert!(rest.is_empty());
    assert_eq!(find_tag(apt.value, 0x50).unwrap(), Some(&b"baosk-piv"[..]));

    // GET VERSION & GET SERIAL
    let ver = applet.process_apdu(&[0x00, ins::GET_VERSION, 0x00, 0x00]);
    assert_eq!(ver.sw, SW_OK);
    assert_eq!(ver.data, PIV_FIRMWARE_VERSION);
    let ser = applet.process_apdu(&[0x00, ins::GET_SERIAL, 0x00, 0x00]);
    assert_eq!(ser.sw, SW_OK);
    assert_eq!(ser.data.len(), 4);
    assert_ne!(ser.data, [0, 0, 0, 0]);

    // GET DATA for default CHUID, CCC, Discovery
    let (chuid, sw, _) = send_and_collect(&mut applet, &build_get_data_apdu(OBJ_CHUID));
    assert_eq!(sw, SW_OK);
    assert_eq!(parse_one(&chuid).unwrap().0.tag, 0x53);

    let (ccc, sw, _) =
        send_and_collect(&mut applet, &build_get_data_apdu(OBJ_CARD_CAPABILITY_CONTAINER));
    assert_eq!(sw, SW_OK);
    assert_eq!(parse_one(&ccc).unwrap().0.tag, 0x53);

    let (disc, sw, _) = send_and_collect(&mut applet, &build_get_data_apdu(OBJ_DISCOVERY));
    assert_eq!(sw, SW_OK);
    assert_eq!(parse_one(&disc).unwrap().0.tag, 0x7E);

    // Query PIN retries (`Lc=0`), verify default PIN, logout, change PIN
    assert_eq!(
        applet.process_apdu(&[0x00, ins::VERIFY, 0x00, 0x80]).sw,
        sw_verify_fail(3)
    );
    assert_eq!(verify_pin(&mut applet, &DEFAULT_PIN_PADDED).sw, SW_OK);
    assert_eq!(applet.process_apdu(&[0x00, ins::VERIFY, 0x00, 0x80]).sw, SW_OK);
    // Logout (`P1=0xFF`)
    assert_eq!(applet.process_apdu(&[0x00, ins::VERIFY, 0xFF, 0x80]).sw, SW_OK);
    assert_eq!(
        applet.process_apdu(&[0x00, ins::VERIFY, 0x00, 0x80]).sw,
        sw_verify_fail(3)
    );

    // Change PIN from `123456` to `654321`
    let new_pin = pad_pin(b"654321").unwrap();
    let mut chg_data = Vec::with_capacity(16);
    chg_data.extend_from_slice(&DEFAULT_PIN_PADDED);
    chg_data.extend_from_slice(&new_pin);
    let chg_apdu = CommandApdu {
        cla: 0x00,
        ins: ins::CHANGE_REFERENCE_DATA,
        p1: 0x00,
        p2: 0x80,
        data: chg_data,
        le: None,
    }
    .to_bytes();
    assert_eq!(applet.process_apdu(&chg_apdu).sw, SW_OK);
    // Old PIN now fails (`63 C2`), new PIN succeeds and restores 3 retries
    assert_eq!(verify_pin(&mut applet, &DEFAULT_PIN_PADDED).sw, sw_verify_fail(2));
    assert_eq!(verify_pin(&mut applet, &new_pin).sw, SW_OK);

    // Keygen BEFORE 9B auth is rejected
    let (_, sw) = generate_key(&mut applet, PivSlot::Authentication, PivAlgorithm::EccP256, None, None);
    assert_eq!(sw, SW_SECURITY_STATUS);

    // Authenticate 9B with AES-256 Witness mutual auth
    assert_eq!(
        authenticate_9b_witness_mutual(&mut applet, &DEFAULT_AES256_MGMT_KEY).sw,
        SW_OK
    );

    // Rotate 9B management key via SET MGMT KEY (`0xFF`) and re-authenticate with Challenge-Response
    let rotated_key = [0x99u8; 32];
    let mut set_mk = vec![PivAlgorithm::Aes256 as u8, PivSlot::CardManagement as u8, 32];
    set_mk.extend_from_slice(&rotated_key);
    let set_mk_apdu = CommandApdu {
        cla: 0x00,
        ins: ins::SET_MGMT_KEY,
        p1: 0xFF,
        p2: 0xFF,
        data: set_mk,
        le: None,
    }
    .to_bytes();
    assert_eq!(applet.process_apdu(&set_mk_apdu).sw, SW_OK);

    // Challenge-Response (`7C 02 81 00` -> `7C 12 82 10 <enc>`) with rotated key
    let req_ch = CommandApdu {
        cla: 0x00,
        ins: ins::GENERAL_AUTHENTICATE,
        p1: PivAlgorithm::Aes256 as u8,
        p2: PivSlot::CardManagement as u8,
        data: encode_tlv(0x7C, &encode_tlv(0x81, &[])),
        le: Some(256),
    }
    .to_bytes();
    let ch_resp = applet.process_apdu(&req_ch);
    assert_eq!(ch_resp.sw, SW_OK);
    let chal = find_tag(parse_one(&ch_resp.data).unwrap().0.value, 0x81)
        .unwrap()
        .unwrap();
    let mut enc_chal = [0u8; 16];
    enc_chal.copy_from_slice(chal);
    SoftAes256::encrypt_block(&rotated_key, &mut enc_chal);
    let verify_ch = CommandApdu {
        cla: 0x00,
        ins: ins::GENERAL_AUTHENTICATE,
        p1: PivAlgorithm::Aes256 as u8,
        p2: PivSlot::CardManagement as u8,
        data: encode_tlv(0x7C, &encode_tlv(0x82, &enc_chal)),
        le: None,
    }
    .to_bytes();
    assert_eq!(applet.process_apdu(&verify_ch).sw, SW_OK);

    // Generate keys:
    // - 9A: P-256, PinPolicy::Once, TouchPolicy::Never
    // - 9C: P-384, PinPolicy::Always, TouchPolicy::Always
    // - 9D: P-384, PinPolicy::Once, TouchPolicy::Cached
    // - 9E: P-256, PinPolicy::Never, TouchPolicy::Never
    let (pub_9a, sw) = generate_key(
        &mut applet,
        PivSlot::Authentication,
        PivAlgorithm::EccP256,
        Some(PinPolicy::Once),
        Some(TouchPolicy::Never),
    );
    assert_eq!(sw, SW_OK);
    assert_eq!(pub_9a.len(), 65);

    let (pub_9c, sw) = generate_key(
        &mut applet,
        PivSlot::Signature,
        PivAlgorithm::EccP384,
        Some(PinPolicy::Always),
        Some(TouchPolicy::Always),
    );
    assert_eq!(sw, SW_OK);
    assert_eq!(pub_9c.len(), 97);

    let (pub_9d, sw) = generate_key(
        &mut applet,
        PivSlot::KeyManagement,
        PivAlgorithm::EccP384,
        Some(PinPolicy::Once),
        Some(TouchPolicy::Cached),
    );
    assert_eq!(sw, SW_OK);
    assert_eq!(pub_9d.len(), 97);

    let (pub_9e, sw) = generate_key(
        &mut applet,
        PivSlot::CardAuth,
        PivAlgorithm::EccP256,
        Some(PinPolicy::Never),
        Some(TouchPolicy::Never),
    );
    assert_eq!(sw, SW_OK);
    assert_eq!(pub_9e.len(), 65);

    // Chained PUT DATA + GET RESPONSE for a 2.2 KiB X.509 certificate in slot 9A (5FC105)
    let fake_der_cert: Vec<u8> = (0..2200).map(|i| ((i * 29 + 7) & 0xFF) as u8).collect();
    let mut cert_inner = Vec::new();
    push_tlv(&mut cert_inner, 0x70, &fake_der_cert);
    push_tlv(&mut cert_inner, 0x71, &[0x00]); // uncompressed
    push_tlv(&mut cert_inner, 0xFE, &[]); // LRC
    let cert_obj = encode_tlv(0x53, &cert_inner);
    let put_payload = build_put_data_payload(OBJ_CERT_9A, &cert_obj);
    let put_resp = send_chained(&mut applet, ins::PUT_DATA, 0x3F, 0xFF, &put_payload, 240);
    assert_eq!(put_resp.sw, SW_OK);

    let (read_cert_obj, sw, chunks) =
        send_and_collect(&mut applet, &build_get_data_apdu(OBJ_CERT_9A));
    assert_eq!(sw, SW_OK);
    assert!(chunks >= 8, "2.2 KiB cert must paginate across multiple GET RESPONSE calls");
    assert_eq!(read_cert_obj, cert_obj);

    // ECDSA P-256 sign on 9A (PinPolicy::Once, already verified) + cryptographic verification!
    let digest256 = [0x25u8; 32];
    let mut sign_9a_inner = Vec::new();
    push_tlv(&mut sign_9a_inner, 0x82, &[]);
    push_tlv(&mut sign_9a_inner, 0x81, &digest256);
    let sign_9a_apdu = CommandApdu {
        cla: 0x00,
        ins: ins::GENERAL_AUTHENTICATE,
        p1: PivAlgorithm::EccP256 as u8,
        p2: PivSlot::Authentication as u8,
        data: encode_tlv(0x7C, &sign_9a_inner),
        le: Some(256),
    }
    .to_bytes();
    let sign_9a_resp = applet.process_apdu(&sign_9a_apdu);
    assert_eq!(sign_9a_resp.sw, SW_OK);
    let sig_9a_der = find_tag(parse_one(&sign_9a_resp.data).unwrap().0.value, 0x82)
        .unwrap()
        .unwrap();
    let vk256 = p256::ecdsa::VerifyingKey::from_sec1_bytes(&pub_9a).unwrap();
    let sig256 = p256::ecdsa::DerSignature::from_bytes(sig_9a_der).unwrap();
    vk256.verify_prehash(&digest256, &sig256).unwrap();

    // ECDSA P-384 sign on 9C (`PinPolicy::Always` + `TouchPolicy::Always`):
    let digest384 = [0x38u8; 48];
    let mut sign_9c_inner = Vec::new();
    push_tlv(&mut sign_9c_inner, 0x82, &[]);
    push_tlv(&mut sign_9c_inner, 0x81, &digest384);
    let sign_9c_apdu = CommandApdu {
        cla: 0x00,
        ins: ins::GENERAL_AUTHENTICATE,
        p1: PivAlgorithm::EccP384 as u8,
        p2: PivSlot::Signature as u8,
        data: encode_tlv(0x7C, &sign_9c_inner),
        le: Some(256),
    }
    .to_bytes();
    // 1. Fails without immediate preceding VERIFY (`PinPolicy::Always`)
    assert_eq!(applet.process_apdu(&sign_9c_apdu).sw, SW_SECURITY_STATUS);
    assert_eq!(applet.presence_mut().begin_calls, 0);

    // 2. Verify PIN, but user DECLINES physical touch -> 69 82
    assert_eq!(verify_pin(&mut applet, &new_pin).sw, SW_OK);
    applet.presence_mut().push(PresenceOutcome::Pending);
    applet.presence_mut().push(PresenceOutcome::Declined);
    assert_eq!(applet.process_apdu(&sign_9c_apdu).sw, SW_SECURITY_STATUS);
    assert_eq!(applet.presence_mut().begin_calls, 1);
    assert_eq!(applet.presence_mut().end_calls, 1);

    // 3. Verify PIN, user CONFIRMS physical touch after 2 pending polls -> 90 00 + valid P-384 sig!
    assert_eq!(verify_pin(&mut applet, &new_pin).sw, SW_OK);
    applet.presence_mut().push(PresenceOutcome::Pending);
    applet.presence_mut().push(PresenceOutcome::Pending);
    applet.presence_mut().push(PresenceOutcome::Confirmed);
    let sign_9c_resp = applet.process_apdu(&sign_9c_apdu);
    assert_eq!(sign_9c_resp.sw, SW_OK);
    assert_eq!(applet.presence_mut().begin_calls, 2);
    assert_eq!(applet.presence_mut().end_calls, 2);
    let sig_9c_der = find_tag(parse_one(&sign_9c_resp.data).unwrap().0.value, 0x82)
        .unwrap()
        .unwrap();
    let vk384 = p384::ecdsa::VerifyingKey::from_sec1_bytes(&pub_9c).unwrap();
    let sig384 = p384::ecdsa::DerSignature::from_bytes(sig_9c_der).unwrap();
    vk384.verify_prehash(&digest384, &sig384).unwrap();

    // 4. Immediate second sign on 9C without fresh VERIFY fails (`PinPolicy::Always` consumed!)
    applet.presence_mut().push(PresenceOutcome::Confirmed);
    assert_eq!(applet.process_apdu(&sign_9c_apdu).sw, SW_SECURITY_STATUS);
    assert_eq!(applet.presence_mut().begin_calls, 2); // never even prompted touch

    // ECDH P-384 on 9D (`TouchPolicy::Cached` 15 s window) + shared-secret parity!
    let host_sk384 = p384::SecretKey::from_bytes((&[0x77u8; 48]).into()).unwrap();
    let host_pub384_sec1 = {
        use p384::elliptic_curve::sec1::ToSec1Point as _;
        host_sk384.public_key().to_sec1_point(false).as_bytes().to_vec()
    };
    let card_pk384 = p384::PublicKey::from_sec1_bytes(&pub_9d).unwrap();
    let expected_shared =
        p384::ecdh::diffie_hellman(host_sk384.to_nonzero_scalar(), card_pk384.as_affine());

    let mut ecdh_inner = Vec::new();
    push_tlv(&mut ecdh_inner, 0x82, &[]);
    push_tlv(&mut ecdh_inner, 0x85, &host_pub384_sec1);
    let ecdh_apdu = CommandApdu {
        cla: 0x00,
        ins: ins::GENERAL_AUTHENTICATE,
        p1: PivAlgorithm::EccP384 as u8,
        p2: PivSlot::KeyManagement as u8,
        data: encode_tlv(0x7C, &ecdh_inner),
        le: Some(256),
    }
    .to_bytes();

    // Touch cache is still warm from the 9C touch just 0 ms ago -> no new touch prompt!
    let ecdh_resp1 = applet.process_apdu(&ecdh_apdu);
    assert_eq!(ecdh_resp1.sw, SW_OK);
    assert_eq!(applet.presence_mut().begin_calls, 2);
    let shared1 = find_tag(parse_one(&ecdh_resp1.data).unwrap().0.value, 0x82)
        .unwrap()
        .unwrap();
    assert_eq!(shared1, expected_shared.raw_secret_bytes().as_slice());

    // Advance clock 16 seconds past the 15 s cache window -> must prompt touch again!
    applet.clock_mut().advance_ms(16_000);
    // Clear the unused Confirmed we pushed earlier? No, let's verify it consumes it now.
    let ecdh_resp2 = applet.process_apdu(&ecdh_apdu);
    assert_eq!(ecdh_resp2.sw, SW_OK);
    assert_eq!(applet.presence_mut().begin_calls, 3);
    let shared2 = find_tag(parse_one(&ecdh_resp2.data).unwrap().0.value, 0x82)
        .unwrap()
        .unwrap();
    assert_eq!(shared2, expected_shared.raw_secret_bytes().as_slice());

    // Slot 9E (`PinPolicy::Never`) works even after logging out PIN!
    assert_eq!(applet.process_apdu(&[0x00, ins::VERIFY, 0xFF, 0x80]).sw, SW_OK);
    let mut sign_9e_inner = Vec::new();
    push_tlv(&mut sign_9e_inner, 0x82, &[]);
    push_tlv(&mut sign_9e_inner, 0x81, &digest256);
    let sign_9e_apdu = CommandApdu {
        cla: 0x00,
        ins: ins::GENERAL_AUTHENTICATE,
        p1: PivAlgorithm::EccP256 as u8,
        p2: PivSlot::CardAuth as u8,
        data: encode_tlv(0x7C, &sign_9e_inner),
        le: Some(256),
    }
    .to_bytes();
    let sign_9e_resp = applet.process_apdu(&sign_9e_apdu);
    assert_eq!(sign_9e_resp.sw, SW_OK);
    let sig_9e_der = find_tag(parse_one(&sign_9e_resp.data).unwrap().0.value, 0x82)
        .unwrap()
        .unwrap();
    let vk_9e = p256::ecdsa::VerifyingKey::from_sec1_bytes(&pub_9e).unwrap();
    vk_9e
        .verify_prehash(
            &digest256,
            &p256::ecdsa::DerSignature::from_bytes(sig_9e_der).unwrap(),
        )
        .unwrap();
}

#[test]
fn pin_lockout_puk_unblock_and_factory_reset() {
    let crypto = HostPivCrypto::new(&PivWrappingKey::new([0x55; 32]), TestEntropy::new(0x202));
    let mut applet = PivApplet::new(
        crypto,
        MemPivStore::new(),
        AutoAcceptPresence,
        MockClock::new(0),
    );
    assert_eq!(select_piv(&mut applet, PIV_AID_FULL).sw, SW_OK);

    // 3 wrong PINs lock PIN (`63 C2`, `63 C1`, `63 C0`)
    let wrong_pin = pad_pin(b"000000").unwrap();
    assert_eq!(verify_pin(&mut applet, &wrong_pin).sw, sw_verify_fail(2));
    assert_eq!(verify_pin(&mut applet, &wrong_pin).sw, sw_verify_fail(1));
    assert_eq!(verify_pin(&mut applet, &wrong_pin).sw, sw_verify_fail(0));
    // Even correct PIN now returns 69 83 (blocked)
    assert_eq!(verify_pin(&mut applet, &DEFAULT_PIN_PADDED).sw, SW_AUTH_BLOCKED);

    // Factory RESET (`0xFB`) fails while PUK still has retries!
    assert_eq!(
        applet.process_apdu(&[0x00, ins::RESET, 0x00, 0x00]).sw,
        SW_CONDITIONS_NOT_SATISFIED
    );

    // Unblock PIN with PUK via RESET RETRY COUNTER (`0x2C`)
    let recovered_pin = pad_pin(b"987654").unwrap();
    let mut rrc = Vec::with_capacity(16);
    rrc.extend_from_slice(&DEFAULT_PUK_PADDED);
    rrc.extend_from_slice(&recovered_pin);
    let rrc_apdu = CommandApdu {
        cla: 0x00,
        ins: ins::RESET_RETRY_COUNTER,
        p1: 0x00,
        p2: 0x80,
        data: rrc,
        le: None,
    }
    .to_bytes();
    assert_eq!(applet.process_apdu(&rrc_apdu).sw, SW_OK);
    assert_eq!(verify_pin(&mut applet, &recovered_pin).sw, SW_OK);

    // Generate a 9A key so we can verify RESET wipes it
    assert_eq!(
        authenticate_9b_witness_mutual(&mut applet, &DEFAULT_AES256_MGMT_KEY).sw,
        SW_OK
    );
    let (_, sw) = generate_key(&mut applet, PivSlot::Authentication, PivAlgorithm::EccP256, None, None);
    assert_eq!(sw, SW_OK);

    // Lock BOTH PIN (3x) and PUK (3x)
    for expected_left in [2, 1, 0] {
        assert_eq!(verify_pin(&mut applet, &wrong_pin).sw, sw_verify_fail(expected_left));
    }
    let wrong_puk = pad_pin(b"99999999").unwrap();
    for expected_left in [2, 1, 0] {
        let mut bad_rrc = Vec::with_capacity(16);
        bad_rrc.extend_from_slice(&wrong_puk);
        bad_rrc.extend_from_slice(&recovered_pin);
        let apdu = CommandApdu {
            cla: 0x00,
            ins: ins::RESET_RETRY_COUNTER,
            p1: 0x00,
            p2: 0x80,
            data: bad_rrc,
            le: None,
        }
        .to_bytes();
        assert_eq!(applet.process_apdu(&apdu).sw, sw_verify_fail(expected_left));
    }

    // Now RESET (`0xFB`) succeeds, wipes keys, and restores default PIN/PUK/9B
    assert_eq!(applet.process_apdu(&[0x00, ins::RESET, 0x00, 0x00]).sw, SW_OK);
    assert_eq!(verify_pin(&mut applet, &DEFAULT_PIN_PADDED).sw, SW_OK);

    // Slot 9A key was wiped (`6A 88` reference data not found)
    let mut sign_inner = Vec::new();
    push_tlv(&mut sign_inner, 0x82, &[]);
    push_tlv(&mut sign_inner, 0x81, &[0x11; 32]);
    let sign_apdu = CommandApdu {
        cla: 0x00,
        ins: ins::GENERAL_AUTHENTICATE,
        p1: PivAlgorithm::EccP256 as u8,
        p2: PivSlot::Authentication as u8,
        data: encode_tlv(0x7C, &sign_inner),
        le: Some(256),
    }
    .to_bytes();
    assert_eq!(
        applet.process_apdu(&sign_apdu).sw,
        dabaoski_piv::apdu::SW_REF_DATA_NOT_FOUND
    );
}

#[test]
fn rram_second_bank_persistence_across_reboot_with_zero_fido2_overlap() {
    // Full 17,920-slot Dabao `xous-core-keysize` RRAM map:
    //   0..1,536       = BIO + stock 44 KiB FIDO2
    //   1,536..9,728   = 256 KiB FIDO2 `keysize-256k` bank
    //   9,728..17,920  = 256 KiB PIV second bank
    let mut full_rram = MemSlotBackend::new(PIV_SLOT_END);
    for slot in 0..1_536 {
        full_rram.write_slot(slot, &[0xA1; SLOT_SIZE]).unwrap();
    }
    for slot in 1_536..PIV_SLOT_START {
        full_rram.write_slot(slot, &[0xF2; SLOT_SIZE]).unwrap();
    }
    full_rram.reset_write_count();

    let store_key = WrappingKey::new([0x71; 32]);
    let handle_key = PivWrappingKey::new([0x72; 32]);

    // --- Boot 1: provision PIV keys + 2.2 KiB sharded cert on slots 9,728..17,920 ---
    let piv_part = PartitionedSlotBackend::new_piv_bank(full_rram).unwrap();
    assert_eq!(piv_part.slot_count(), PIV_SLOT_COUNT);
    let rram_store = RramPivStore::open(piv_part, &store_key, TestEntropy::new(0x301)).unwrap();
    assert_eq!(rram_store.kv().capacity().unwrap().total(), 64_003);

    let crypto1 = HostPivCrypto::new(&handle_key, TestEntropy::new(0x302));
    let mut applet1 = PivApplet::new(crypto1, rram_store, AutoAcceptPresence, MockClock::new(0));
    assert_eq!(select_piv(&mut applet1, PIV_AID_FULL).sw, SW_OK);

    // Change PIN, auth 9B, generate 9A (P-256) & 9D (P-384), store 2.2 KiB cert
    let custom_pin = pad_pin(b"246810").unwrap();
    let mut chg = Vec::with_capacity(16);
    chg.extend_from_slice(&DEFAULT_PIN_PADDED);
    chg.extend_from_slice(&custom_pin);
    assert_eq!(
        applet1
            .process_apdu(
                &CommandApdu {
                    cla: 0x00,
                    ins: ins::CHANGE_REFERENCE_DATA,
                    p1: 0x00,
                    p2: 0x80,
                    data: chg,
                    le: None,
                }
                .to_bytes()
            )
            .sw,
        SW_OK
    );
    assert_eq!(
        authenticate_9b_witness_mutual(&mut applet1, &DEFAULT_AES256_MGMT_KEY).sw,
        SW_OK
    );
    let (pub_9a, sw) = generate_key(
        &mut applet1,
        PivSlot::Authentication,
        PivAlgorithm::EccP256,
        None,
        None,
    );
    assert_eq!(sw, SW_OK);
    let (pub_9d, sw) = generate_key(
        &mut applet1,
        PivSlot::KeyManagement,
        PivAlgorithm::EccP384,
        None,
        None,
    );
    assert_eq!(sw, SW_OK);

    let cert_bytes: Vec<u8> = (0..2250).map(|i| ((i * 17 + 3) & 0xFF) as u8).collect();
    let cert_tlv = encode_tlv(0x53, &encode_tlv(0x70, &cert_bytes));
    let put_payload = build_put_data_payload(OBJ_CERT_9A, &cert_tlv);
    assert_eq!(
        send_chained(&mut applet1, ins::PUT_DATA, 0x3F, 0xFF, &put_payload, 240).sw,
        SW_OK
    );

    // Extract surviving raw 17,920-slot RRAM image (simulated power-off)
    let (_, store1, _, _) = applet1.into_parts();
    let surviving_rram = store1.into_backend().into_inner();
    assert!(surviving_rram.write_count() > 0);

    // Verify 0-byte overlap: stock 0..1,536 and FIDO2 1,536..9,728 are 100% untouched!
    for slot in 0..1_536 {
        assert_eq!(surviving_rram.read_slot(slot).unwrap(), [0xA1; SLOT_SIZE]);
    }
    for slot in 1_536..PIV_SLOT_START {
        assert_eq!(surviving_rram.read_slot(slot).unwrap(), [0xF2; SLOT_SIZE]);
    }

    // --- Boot 2: reopen from raw RRAM and verify all secrets/certs survived ---
    let piv_part2 = PartitionedSlotBackend::new_piv_bank(surviving_rram).unwrap();
    let rram_store2 = RramPivStore::open(piv_part2, &store_key, TestEntropy::new(0x401)).unwrap();
    let crypto2 = HostPivCrypto::new(&handle_key, TestEntropy::new(0x402));
    let mut applet2 = PivApplet::new(crypto2, rram_store2, AutoAcceptPresence, MockClock::new(0));

    assert_eq!(select_piv(&mut applet2, PIV_AID_FULL).sw, SW_OK);
    // Custom PIN persisted across reboot
    assert_eq!(verify_pin(&mut applet2, &custom_pin).sw, SW_OK);
    // Sharded 2.2 KiB cert persisted across reboot
    let (cert_back, sw, _) = send_and_collect(&mut applet2, &build_get_data_apdu(OBJ_CERT_9A));
    assert_eq!(sw, SW_OK);
    assert_eq!(cert_back, cert_tlv);

    // 9A P-256 key still signs validly after reboot
    let digest = [0xABu8; 32];
    let mut sign_inner = Vec::new();
    push_tlv(&mut sign_inner, 0x82, &[]);
    push_tlv(&mut sign_inner, 0x81, &digest);
    let sign_resp = applet2.process_apdu(
        &CommandApdu {
            cla: 0x00,
            ins: ins::GENERAL_AUTHENTICATE,
            p1: PivAlgorithm::EccP256 as u8,
            p2: PivSlot::Authentication as u8,
            data: encode_tlv(0x7C, &sign_inner),
            le: Some(256),
        }
        .to_bytes(),
    );
    assert_eq!(sign_resp.sw, SW_OK);
    let sig_der = find_tag(parse_one(&sign_resp.data).unwrap().0.value, 0x82)
        .unwrap()
        .unwrap();
    p256::ecdsa::VerifyingKey::from_sec1_bytes(&pub_9a)
        .unwrap()
        .verify_prehash(
            &digest,
            &p256::ecdsa::DerSignature::from_bytes(sig_der).unwrap(),
        )
        .unwrap();

    // 9D P-384 ECDH matches after reboot
    let host_sk = p384::SecretKey::from_bytes((&[0x33u8; 48]).into()).unwrap();
    let host_pub_sec1 = {
        use p384::elliptic_curve::sec1::ToSec1Point as _;
        host_sk.public_key().to_sec1_point(false).as_bytes().to_vec()
    };
    let expected = p384::ecdh::diffie_hellman(
        host_sk.to_nonzero_scalar(),
        p384::PublicKey::from_sec1_bytes(&pub_9d).unwrap().as_affine(),
    );
    let mut ecdh_inner = Vec::new();
    push_tlv(&mut ecdh_inner, 0x82, &[]);
    push_tlv(&mut ecdh_inner, 0x85, &host_pub_sec1);
    let ecdh_resp = applet2.process_apdu(
        &CommandApdu {
            cla: 0x00,
            ins: ins::GENERAL_AUTHENTICATE,
            p1: PivAlgorithm::EccP384 as u8,
            p2: PivSlot::KeyManagement as u8,
            data: encode_tlv(0x7C, &ecdh_inner),
            le: Some(256),
        }
        .to_bytes(),
    );
    assert_eq!(ecdh_resp.sw, SW_OK);
    let shared = find_tag(parse_one(&ecdh_resp.data).unwrap().0.value, 0x82)
        .unwrap()
        .unwrap();
    assert_eq!(shared, expected.raw_secret_bytes().as_slice());

    // Fail-closed check: opening PIV bank on a stock 1,536-slot keystore rejects with AccessDenied
    struct Stock1536Sim;
    impl SlotBackend for Stock1536Sim {
        fn slot_count(&self) -> usize {
            PIV_SLOT_COUNT
        }
        fn read_slot(&self, _index: usize) -> Result<[u8; SLOT_SIZE], StoreError> {
            Err(StoreError::AccessDenied)
        }
        fn write_slot(&mut self, _index: usize, _data: &[u8; SLOT_SIZE]) -> Result<(), StoreError> {
            Err(StoreError::AccessDenied)
        }
    }
    let res = RramPivStore::open(Stock1536Sim, &store_key, TestEntropy::new(0x501));
    assert!(matches!(res, Err((StoreError::AccessDenied, _))));
}

#[test]
fn p256_ecdh_touch_timeout_puk_change_and_handle_tamper() {
    use dabaoski_piv::crypto::{PivCrypto, PivCryptoError};

    let mut crypto =
        HostPivCrypto::new(&PivWrappingKey::new([0x66; 32]), TestEntropy::new(0x601));
    let (mut handle256, pub256) = crypto.generate_key(PivAlgorithm::EccP256).unwrap();
    assert_eq!(pub256.len(), 65);

    // Cross-algorithm handle substitution (P-256 handle passed as P-384) fails cleanly
    assert_eq!(
        crypto.ecdsa_sign_prehash(PivAlgorithm::EccP384, &handle256, &[0x11; 48]),
        Err(PivCryptoError::InvalidHandle)
    );
    // Single-bit handle tamper fails Poly1305 authentication
    handle256[20] ^= 0x01;
    assert_eq!(
        crypto.ecdsa_sign_prehash(PivAlgorithm::EccP256, &handle256, &[0x11; 32]),
        Err(PivCryptoError::AuthFailed)
    );

    // P-256 ECDH parity + TouchPolicy::Always timeout + PUK change + PUT DATA deletion
    let mut applet = PivApplet::new(
        crypto,
        MemPivStore::new(),
        ScriptedPresence::new([]),
        MockClock::with_wait_step(0, 50),
    );
    applet.set_touch_timeout_ms(200);
    assert_eq!(select_piv(&mut applet, PIV_AID_FULL).sw, SW_OK);
    assert_eq!(verify_pin(&mut applet, &DEFAULT_PIN_PADDED).sw, SW_OK);
    assert_eq!(
        authenticate_9b_witness_mutual(&mut applet, &DEFAULT_AES256_MGMT_KEY).sw,
        SW_OK
    );

    let (pub_9d_256, sw) = generate_key(
        &mut applet,
        PivSlot::KeyManagement,
        PivAlgorithm::EccP256,
        Some(PinPolicy::Once),
        Some(TouchPolicy::Always),
    );
    assert_eq!(sw, SW_OK);
    assert_eq!(pub_9d_256.len(), 65);

    let host_sk = p256::SecretKey::from_bytes((&[0x44u8; 32]).into()).unwrap();
    let host_pub_sec1 = {
        use p256::elliptic_curve::sec1::ToSec1Point as _;
        host_sk.public_key().to_sec1_point(false).as_bytes().to_vec()
    };
    let expected_shared = p256::ecdh::diffie_hellman(
        host_sk.to_nonzero_scalar(),
        p256::PublicKey::from_sec1_bytes(&pub_9d_256)
            .unwrap()
            .as_affine(),
    );

    let mut ecdh_inner = Vec::new();
    push_tlv(&mut ecdh_inner, 0x82, &[]);
    push_tlv(&mut ecdh_inner, 0x85, &host_pub_sec1);
    let ecdh_apdu = CommandApdu {
        cla: 0x00,
        ins: ins::GENERAL_AUTHENTICATE,
        p1: PivAlgorithm::EccP256 as u8,
        p2: PivSlot::KeyManagement as u8,
        data: encode_tlv(0x7C, &ecdh_inner),
        le: Some(256),
    }
    .to_bytes();

    // No touch arrives within 200 ms -> times out (`69 82`) after 4 x 50 ms steps!
    assert_eq!(applet.process_apdu(&ecdh_apdu).sw, SW_SECURITY_STATUS);
    assert_eq!(applet.clock_mut().wait_calls(), 4);

    // Touch confirmed -> returns exact 32-byte P-256 ECDH shared secret!
    applet.presence_mut().push(PresenceOutcome::Confirmed);
    let resp = applet.process_apdu(&ecdh_apdu);
    assert_eq!(resp.sw, SW_OK);
    let shared = find_tag(parse_one(&resp.data).unwrap().0.value, 0x82)
        .unwrap()
        .unwrap();
    assert_eq!(shared, expected_shared.raw_secret_bytes().as_slice());

    // Change PUK (`0x24`, P2=`0x81`) and verify empty `53 00` PUT DATA deletes cert
    let new_puk = pad_pin(b"87654321").unwrap();
    let mut chg_puk = Vec::with_capacity(16);
    chg_puk.extend_from_slice(&DEFAULT_PUK_PADDED);
    chg_puk.extend_from_slice(&new_puk);
    assert_eq!(
        applet
            .process_apdu(
                &CommandApdu {
                    cla: 0x00,
                    ins: ins::CHANGE_REFERENCE_DATA,
                    p1: 0x00,
                    p2: 0x81,
                    data: chg_puk,
                    le: None,
                }
                .to_bytes()
            )
            .sw,
        SW_OK
    );

    // Store & then delete 9A cert object via empty `53 00`
    let put_cert = build_put_data_payload(OBJ_CERT_9A, &encode_tlv(0x53, &[0x70, 0x01, 0xAA]));
    assert_eq!(
        send_chained(&mut applet, ins::PUT_DATA, 0x3F, 0xFF, &put_cert, 64).sw,
        SW_OK
    );
    let (_, sw, _) = send_and_collect(&mut applet, &build_get_data_apdu(OBJ_CERT_9A));
    assert_eq!(sw, SW_OK);

    let del_cert = build_put_data_payload(OBJ_CERT_9A, &encode_tlv(0x53, &[]));
    assert_eq!(
        send_chained(&mut applet, ins::PUT_DATA, 0x3F, 0xFF, &del_cert, 64).sw,
        SW_OK
    );
    let (_, sw, _) = send_and_collect(&mut applet, &build_get_data_apdu(OBJ_CERT_9A));
    assert_eq!(sw, SW_FILE_NOT_FOUND);
}
