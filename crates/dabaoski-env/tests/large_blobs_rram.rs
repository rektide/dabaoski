//! End-to-end CTAP 2.1 `largeBlobs` (`largeBlobKey` + `authenticatorLargeBlobs` `0x0C`)
//! and Dabao 44 KiB encrypted RRAM budget tests (`baosk-72y.3`).
//!
//! Verifies:
//! 1. `GetInfo` gating: `largeBlobs: false`, no `"largeBlobKey"`, and absent
//!    `maxSerializedLargeBlobArray` in default builds (plus `0x0C` rejected cleanly);
//!    `largeBlobs: true`, `"largeBlobKey"`, and exact `maxSerializedLargeBlobArray`
//!    (`2048` for `large-blobs-2k`, `3980` for `large-blobs-4k`) when enabled.
//! 2. `MakeCredential` + `GetAssertion` with `largeBlobKey: true` returning the exact
//!    same 32-byte credential-bound key across simulated RRAM reboot.
//! 3. `authenticatorLargeBlobs` (`0x0C`) initial empty CBOR array (`[0x80] || trunc_sha256`),
//!    PIN/UV (`LargeBlobWrite`) auth enforcement, corrupted-hash rejection
//!    (`CTAP2_ERR_INTEGRITY_FAILURE`), cap enforcement (`CTAP2_ERR_LARGE_BLOB_STORAGE_FULL`),
//!    multi-chunk `set` across multiple 995-byte `EncryptedPersist` shards, at-rest
//!    confidentiality in raw RRAM slots, and exact multi-chunk `get` across reboot.
//! 4. Exact Dabao 44 KiB RRAM capacity alongside a full 2 KiB (`2048` B) and full
//!    max-supported 4-shard (`3980` B) `largeBlobs` array!

#![cfg(feature = "software-crypto")]

extern crate alloc;

use dabaoski_crypto::{
    EntropySource, HostVaultEntropy, TestEntropy, VaultCrypto, VaultWrappingKey, with_host_vault,
};
use dabaoski_env::clock::ManualClock;
use dabaoski_env::customization::{
    DabaoskiCustomization, LARGE_BLOB_2K_MAX_SIZE, LARGE_BLOB_4K_MAX_SIZE,
};
use dabaoski_env::rng::EntropyRng;
use dabaoski_env::{DabaoskiEnv, poll_hid_once};
use dabaoski_presence::AutoAcceptPresence;
use dabaoski_store::crypto::{
    ENCRYPTED_LARGE_BLOB_SHARD_LEN, MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE,
};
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
use opensk::api::persist::{Persist, keys as persist_keys};
use opensk::ctap::status_code::Ctap2StatusCode;
use sk_cbor as cbor;
use sk_cbor::{cbor_array, cbor_bytes, cbor_int, cbor_map, cbor_text};

const BROADCAST_CID: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
const CTAPHID_INIT: u8 = 0x06;
const CTAPHID_CBOR: u8 = 0x10;
const CTAPHID_KEEPALIVE: u8 = 0x3B;

const CTAP2_MAKE_CREDENTIAL: u8 = 0x01;
const CTAP2_GET_ASSERTION: u8 = 0x02;
const CTAP2_GET_INFO: u8 = 0x04;
const CTAP2_CLIENT_PIN: u8 = 0x06;
const CTAP2_LARGE_BLOBS: u8 = 0x0C;

const PIN_PROTOCOL_V2: u64 = 2;
const CLIENT_PIN_GET_KEY_AGREEMENT: u64 = 0x02;
const CLIENT_PIN_SET_PIN: u64 = 0x03;
const CLIENT_PIN_GET_TOKEN_USING_PIN_WITH_PERMS: u64 = 0x09;

const PERM_MC: u64 = 0x01;
const PERM_GA: u64 = 0x02;
const PERM_LBW: u64 = 0x10;

const COSE_ALG_ES384: i64 = -35;
const COSE_ALG_ECDH_ES_HKDF_256: i64 = -25;
const COSE_KTY_EC2: i64 = 2;
const COSE_CRV_P256: i64 = 1;

const EMPTY_LARGE_BLOB_ARRAY: [u8; 17] = [
    0x80, 0x76, 0xBE, 0x8B, 0x52, 0x8D, 0x00, 0x75, 0xF7, 0xAA, 0xE9, 0x8D, 0x6F, 0xA5, 0x7A,
    0x6D, 0x3C,
];

type EncryptedRramStore = EncryptedPersist<RramKvStore<MemSlotBackend>, TestEntropy>;
type VaultRramEnv = DabaoskiEnv<
    EncryptedRramStore,
    MockTransport,
    HostVaultEntropy,
    AutoAcceptPresence,
    ManualClock,
    VaultCrypto,
>;

fn boot_ctap(
    backend: MemSlotBackend,
    rram_key: &WrappingKey,
    nonce_seed: u64,
    customization: DabaoskiCustomization,
) -> Ctap<VaultRramEnv> {
    let kv = RramKvStore::open(backend).expect("open RramKvStore");
    let store = EncryptedPersist::new(kv, rram_key, TestEntropy::new(nonce_seed));
    let env = DabaoskiEnv::new(
        store,
        MockTransport::default(),
        HostVaultEntropy,
        AutoAcceptPresence,
        ManualClock::new(1_000),
        customization,
        false,
    );
    Ctap::new(env)
}

fn extract_rram_backend(ctap: &mut Ctap<VaultRramEnv>, rram_key: &WrappingKey) -> MemSlotBackend {
    let dummy = EncryptedPersist::new(
        RramKvStore::open(MemSlotBackend::new_dabao_default()).unwrap(),
        rram_key,
        TestEntropy::new(0),
    );
    let live = core::mem::replace(&mut ctap.env().store, dummy);
    live.into_inner().into_backend()
}

fn frame_ctaphid_message(cid: [u8; 4], cmd: u8, payload: &[u8]) -> Vec<HidPacket> {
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
    ctap: &mut Ctap<VaultRramEnv>,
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

fn ctaphid_init(ctap: &mut Ctap<VaultRramEnv>) -> [u8; 4] {
    let nonce = [0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38];
    let (resp_cmd, resp) = ctaphid_roundtrip(ctap, BROADCAST_CID, CTAPHID_INIT, &nonce);
    assert_eq!(resp_cmd, CTAPHID_INIT);
    resp[8..12].try_into().unwrap()
}

fn send_cbor(
    ctap: &mut Ctap<VaultRramEnv>,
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

struct PinV2Client {
    client_cose_key: cbor::Value,
    aes_key: <SoftwareCrypto as Crypto>::Aes256,
    hmac_key: [u8; 32],
    iv_rng: TestEntropy,
}

impl PinV2Client {
    fn establish(ctap: &mut Ctap<VaultRramEnv>, cid: [u8; 4], seed: u64) -> Self {
        let (status, resp) = send_cbor(
            ctap,
            cid,
            CTAP2_CLIENT_PIN,
            Some(cbor_map! {
                0x01 => PIN_PROTOCOL_V2,
                0x02 => CLIENT_PIN_GET_KEY_AGREEMENT,
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let map = resp.unwrap().extract_map().unwrap();
        let auth_cose = map_get(&map, cbor_int!(1))
            .unwrap()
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
                .unwrap();

        let mut rng = EntropyRng::new(TestEntropy::new(seed));
        let sk =
            <<SoftwareCrypto as Crypto>::Ecdh as opensk::api::crypto::ecdh::Ecdh>::SecretKey::random(&mut rng);
        let pk = sk.public_key();
        let mut cx = [0u8; 32];
        let mut cy = [0u8; 32];
        pk.to_coordinates(&mut cx, &mut cy);
        let client_cose_key = cbor_map! {
            1 => COSE_KTY_EC2,
            3 => COSE_ALG_ECDH_ES_HKDF_256,
            -1 => COSE_CRV_P256,
            -2 => cbor_bytes!(cx.to_vec()),
            -3 => cbor_bytes!(cy.to_vec()),
        };

        let shared = sk.diffie_hellman(&auth_pk).unwrap();
        let mut z = [0u8; 32];
        shared.raw_secret_bytes(&mut z);

        let mut aes_bytes = [0u8; 32];
        <SoftwareCrypto as Crypto>::Hkdf256::hkdf_empty_salt_256(&z, b"CTAP2 AES key", &mut aes_bytes);
        let mut hmac_key = [0u8; 32];
        <SoftwareCrypto as Crypto>::Hkdf256::hkdf_empty_salt_256(&z, b"CTAP2 HMAC key", &mut hmac_key);

        Self {
            client_cose_key,
            aes_key: <SoftwareCrypto as Crypto>::Aes256::new(&aes_bytes),
            hmac_key,
            iv_rng: TestEntropy::new(seed ^ 0x55AA),
        }
    }

    fn encrypt(&mut self, pt: &[u8]) -> Vec<u8> {
        let mut iv = [0u8; 16];
        self.iv_rng.fill_random(&mut iv);
        let mut ct = pt.to_vec();
        self.aes_key.encrypt_cbc(&iv, &mut ct);
        let mut out = Vec::with_capacity(16 + ct.len());
        out.extend_from_slice(&iv);
        out.extend_from_slice(&ct);
        out
    }

    fn decrypt(&self, iv_and_ct: &[u8]) -> Vec<u8> {
        let iv: [u8; 16] = iv_and_ct[..16].try_into().unwrap();
        let mut pt = iv_and_ct[16..].to_vec();
        self.aes_key.decrypt_cbc(&iv, &mut pt);
        pt
    }

    fn set_pin(&mut self, ctap: &mut Ctap<VaultRramEnv>, cid: [u8; 4], pin: &str) {
        let mut padded = [0u8; 64];
        padded[..pin.len()].copy_from_slice(pin.as_bytes());
        let enc = self.encrypt(&padded);
        let auth = hmac_sha256(&self.hmac_key, &enc);
        let (status, _) = send_cbor(
            ctap,
            cid,
            CTAP2_CLIENT_PIN,
            Some(cbor_map! {
                0x01 => PIN_PROTOCOL_V2,
                0x02 => CLIENT_PIN_SET_PIN,
                0x03 => self.client_cose_key.clone(),
                0x04 => cbor_bytes!(auth.to_vec()),
                0x05 => cbor_bytes!(enc),
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
    }

    fn get_token(
        &mut self,
        ctap: &mut Ctap<VaultRramEnv>,
        cid: [u8; 4],
        pin: &str,
        perms: u64,
        rp_id: Option<&str>,
    ) -> [u8; 32] {
        let hash = sha256(pin.as_bytes());
        let hash_enc = self.encrypt(&hash[..16]);
        let req = match rp_id {
            Some(rp) => cbor_map! {
                0x01 => PIN_PROTOCOL_V2,
                0x02 => CLIENT_PIN_GET_TOKEN_USING_PIN_WITH_PERMS,
                0x03 => self.client_cose_key.clone(),
                0x06 => cbor_bytes!(hash_enc),
                0x09 => perms,
                0x0A => rp,
            },
            None => cbor_map! {
                0x01 => PIN_PROTOCOL_V2,
                0x02 => CLIENT_PIN_GET_TOKEN_USING_PIN_WITH_PERMS,
                0x03 => self.client_cose_key.clone(),
                0x06 => cbor_bytes!(hash_enc),
                0x09 => perms,
            },
        };
        let (status, resp) = send_cbor(ctap, cid, CTAP2_CLIENT_PIN, Some(req));
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let map = resp.unwrap().extract_map().unwrap();
        let enc = map_get(&map, cbor_int!(2))
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();
        self.decrypt(&enc).try_into().unwrap()
    }
}

/// Build CTAP 2.1 `authenticatorLargeBlobs` (`0x0C`) `pinUvAuthParam` for a `set` fragment:
/// `HMAC-SHA-256(token, [0xFF; 32] || 0x0C || 0x00 || offset_le32 || SHA-256(fragment))`.
fn large_blob_set_auth(token: &[u8; 32], offset: usize, fragment: &[u8]) -> Vec<u8> {
    let mut msg = vec![0xFFu8; 32];
    msg.extend_from_slice(&[CTAP2_LARGE_BLOBS, 0x00]);
    msg.extend_from_slice(&(offset as u32).to_le_bytes());
    msg.extend_from_slice(&sha256(fragment));
    hmac_sha256(token, &msg).to_vec()
}

/// Build a valid serialized CTAP 2.1 large-blob array of exact length `total_len`
/// (`cbor_bytes || LEFT(SHA-256(cbor_bytes), 16)`), embedding a recognizable marker
/// so tests can assert at-rest encryption in raw RRAM slots.
fn build_serialized_large_blob(total_len: usize, marker: &[u8]) -> Vec<u8> {
    assert!(total_len > 16 + marker.len() + 8);
    let data_len = total_len - 16;
    let mut buf = Vec::with_capacity(total_len);
    // Start with a valid CBOR array prefix (`[ bstr(...) ]`) padded to exact `data_len`.
    buf.push(0x81); // 1-element CBOR array
    let payload_len = data_len - 4; // 1 (array) + 3 (bstr16 header: 0x59, hi, lo)
    buf.push(0x59);
    buf.extend_from_slice(&(payload_len as u16).to_be_bytes());
    buf.extend_from_slice(marker);
    for i in marker.len()..payload_len {
        buf.push(((i * 29 + 0x5A) & 0xFF) as u8);
    }
    assert_eq!(buf.len(), data_len);
    let digest = sha256(&buf);
    buf.extend_from_slice(&digest[..16]);
    assert_eq!(buf.len(), total_len);
    buf
}

fn write_large_blob_chunked(
    ctap: &mut Ctap<VaultRramEnv>,
    cid: [u8; 4],
    token: &[u8; 32],
    blob: &[u8],
    chunk_size: usize,
) -> u8 {
    let mut offset = 0usize;
    while offset < blob.len() {
        let end = (offset + chunk_size).min(blob.len());
        let frag = &blob[offset..end];
        let auth = large_blob_set_auth(token, offset, frag);
        let req = if offset == 0 {
            cbor_map! {
                0x02 => cbor_bytes!(frag.to_vec()),
                0x03 => offset as u64,
                0x04 => blob.len() as u64,
                0x05 => cbor_bytes!(auth),
                0x06 => PIN_PROTOCOL_V2,
            }
        } else {
            cbor_map! {
                0x02 => cbor_bytes!(frag.to_vec()),
                0x03 => offset as u64,
                0x05 => cbor_bytes!(auth),
                0x06 => PIN_PROTOCOL_V2,
            }
        };
        let (status, _) = send_cbor(ctap, cid, CTAP2_LARGE_BLOBS, Some(req));
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return status;
        }
        offset = end;
    }
    Ctap2StatusCode::CTAP2_OK as u8
}

fn read_large_blob_chunked(
    ctap: &mut Ctap<VaultRramEnv>,
    cid: [u8; 4],
    chunk_size: usize,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    loop {
        let (status, resp) = send_cbor(
            ctap,
            cid,
            CTAP2_LARGE_BLOBS,
            Some(cbor_map! {
                0x01 => chunk_size as u64,
                0x03 => offset as u64,
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let map = resp.unwrap().extract_map().unwrap();
        let piece = map_get(&map, cbor_int!(1))
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();
        let piece_len = piece.len();
        out.extend_from_slice(&piece);
        offset += piece_len;
        if piece_len < chunk_size {
            break;
        }
    }
    out
}

/// Verify `GetInfo` advertising and command gating match the active compile-time
/// `large-blobs` / `large-blobs-2k` / `large-blobs-4k` feature flags.
#[test]
fn get_info_and_gate_match_active_large_blobs_feature() {
    let vault_key = VaultWrappingKey::new([0x3A; 32]);
    let rram_key = WrappingKey::new([0x7A; 32]);

    with_host_vault(vault_key, 0x1B01_0001, || {
        let cfg = DabaoskiCustomization::dabao_default();
        assert!(cfg.is_valid() && cfg.check_invariants());
        let mut ctap = boot_ctap(MemSlotBackend::new_dabao_default(), &rram_key, 0x1B01, cfg);
        let cid = ctaphid_init(&mut ctap);

        let (status, info_val) = send_cbor(&mut ctap, cid, CTAP2_GET_INFO, None);
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let info = info_val.unwrap().extract_map().unwrap();
        let exts: Vec<String> = map_get(&info, cbor_int!(2))
            .unwrap()
            .clone()
            .extract_array()
            .unwrap()
            .into_iter()
            .map(|v| v.extract_text_string().unwrap())
            .collect();
        let opts = map_get(&info, cbor_int!(4))
            .unwrap()
            .clone()
            .extract_map()
            .unwrap();
        let lb_opt = map_get(&opts, cbor_text!("largeBlobs"))
            .unwrap()
            .clone()
            .extract_bool()
            .unwrap();
        let max_lb_field = map_get(&info, cbor_int!(0x0B))
            .map(|v| v.clone().extract_integer().unwrap());

        if cfg!(feature = "large-blobs-4k") {
            assert!(lb_opt);
            assert!(exts.iter().any(|e| e == "largeBlobKey"));
            assert_eq!(max_lb_field, Some(LARGE_BLOB_4K_MAX_SIZE as i64));
        } else if cfg!(feature = "large-blobs-2k") {
            assert!(lb_opt);
            assert!(exts.iter().any(|e| e == "largeBlobKey"));
            assert_eq!(max_lb_field, Some(LARGE_BLOB_2K_MAX_SIZE as i64));
        } else {
            // Default build: largeBlobs OFF!
            assert!(!lb_opt, "largeBlobs must be false in default build");
            assert!(
                !exts.iter().any(|e| e == "largeBlobKey"),
                "largeBlobKey must be omitted from extensions in default build"
            );
            assert!(
                max_lb_field.is_none(),
                "maxSerializedLargeBlobArray must be absent when largeBlobs is disabled"
            );

            // Direct `authenticatorLargeBlobs` (0x0C) get must be rejected cleanly.
            let (lb_status, _) = send_cbor(
                &mut ctap,
                cid,
                CTAP2_LARGE_BLOBS,
                Some(cbor_map! {
                    0x01 => 17u64,
                    0x03 => 0u64,
                }),
            );
            assert_eq!(lb_status, Ctap2StatusCode::CTAP1_ERR_INVALID_COMMAND as u8);
        }
    });
}

/// Full E2E `largeBlobKey` + `authenticatorLargeBlobs` (`0x0C`) flow across `VaultCrypto`
/// and encrypted 44 KiB RRAM reboot (covering both 2 KiB and max 3,980 B 4-shard blobs!).
#[test]
fn large_blobs_e2e_multi_chunk_pin_integrity_and_rram_reboot() {
    let vault_key = VaultWrappingKey::new([0x4B; 32]);
    let rram_key = WrappingKey::new([0x8B; 32]);
    let rp_id = "largeblob.example.com";
    let cdh = [0x99u8; 32];
    let marker = b"DABAOSKI-CLIENT-ENCRYPTED-LARGE-BLOB-MARKER";
    let blob_2k_payload = build_serialized_large_blob(1_600, marker);

    let cfg_2k = DabaoskiCustomization {
        max_large_blob_array_size: LARGE_BLOB_2K_MAX_SIZE,
        enforce_always_uv: false,
        default_cred_protect: None,
        use_batch_attestation: false,
        ..DabaoskiCustomization::dabao_default()
    };
    assert!(cfg_2k.is_valid());

    let (cred_id, lb_key_mc, surviving_rram) = with_host_vault(vault_key.clone(), 0x1B02_0001, || {
        let mut ctap = boot_ctap(
            MemSlotBackend::new_dabao_default(),
            &rram_key,
            0x2B01,
            cfg_2k,
        );
        let cid = ctaphid_init(&mut ctap);

        // 1. Verify GetInfo advertises largeBlobs=true, largeBlobKey, and maxSerializedLargeBlobArray=2048.
        let (status, info_val) = send_cbor(&mut ctap, cid, CTAP2_GET_INFO, None);
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let info = info_val.unwrap().extract_map().unwrap();
        let opts = map_get(&info, cbor_int!(4))
            .unwrap()
            .clone()
            .extract_map()
            .unwrap();
        assert!(
            map_get(&opts, cbor_text!("largeBlobs"))
                .unwrap()
                .clone()
                .extract_bool()
                .unwrap()
        );
        assert_eq!(
            map_get(&info, cbor_int!(0x0B))
                .unwrap()
                .clone()
                .extract_integer()
                .unwrap(),
            LARGE_BLOB_2K_MAX_SIZE as i64
        );

        // 2. Set PIN v2 so largeBlob writes require `LargeBlobWrite` PIN/UV token.
        let mut pin = PinV2Client::establish(&mut ctap, cid, 0x7101);
        pin.set_pin(&mut ctap, cid, "123456");

        // 3. MakeCredential (ES384, rk=true, largeBlobKey=true) -> 32-byte largeBlobKey!
        let mc_tok = pin.get_token(&mut ctap, cid, "123456", PERM_MC, Some(rp_id));
        let mc_auth = hmac_sha256(&mc_tok, &cdh);
        let (status, mc_resp) = send_cbor(
            &mut ctap,
            cid,
            CTAP2_MAKE_CREDENTIAL,
            Some(cbor_map! {
                1 => cbor_bytes!(cdh.to_vec()),
                2 => cbor_map! { "id" => rp_id, "name" => "LargeBlob RP" },
                3 => cbor_map! { "id" => cbor_bytes!(b"lb-user".to_vec()), "name" => "bob" },
                4 => cbor_array![cbor_map! { "alg" => COSE_ALG_ES384, "type" => "public-key" }],
                6 => cbor_map! { "largeBlobKey" => true },
                7 => cbor_map! { "rk" => true },
                8 => cbor_bytes!(mc_auth.to_vec()),
                9 => PIN_PROTOCOL_V2,
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let mc_map = mc_resp.unwrap().extract_map().unwrap();
        let lb_key_mc = map_get(&mc_map, cbor_int!(0x05))
            .expect("largeBlobKey in MakeCredential response")
            .clone()
            .extract_byte_string()
            .unwrap();
        assert_eq!(lb_key_mc.len(), 32);
        let auth_data = map_get(&mc_map, cbor_int!(2))
            .unwrap()
            .clone()
            .extract_byte_string()
            .unwrap();
        let cred_id_len = u16::from_be_bytes([auth_data[53], auth_data[54]]) as usize;
        let cred_id = auth_data[55..55 + cred_id_len].to_vec();

        // 4. Initial `authenticatorLargeBlobs` get returns exact 17-byte empty CBOR array + hash.
        let initial = read_large_blob_chunked(&mut ctap, cid, 512);
        assert_eq!(initial.as_slice(), &EMPTY_LARGE_BLOB_ARRAY);

        // 5. `set` WITHOUT PIN/UV auth must fail with CTAP2_ERR_PUAT_REQUIRED.
        let (status, _) = send_cbor(
            &mut ctap,
            cid,
            CTAP2_LARGE_BLOBS,
            Some(cbor_map! {
                0x02 => cbor_bytes!(blob_2k_payload[..600].to_vec()),
                0x03 => 0u64,
                0x04 => blob_2k_payload.len() as u64,
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_ERR_PUAT_REQUIRED as u8);

        // Obtain LargeBlobWrite PIN/UV token.
        let lbw_tok = pin.get_token(&mut ctap, cid, "123456", PERM_LBW, None);

        // 6. Oversized `set` (> 2048 B) must fail with CTAP2_ERR_LARGE_BLOB_STORAGE_FULL.
        let oversized = build_serialized_large_blob(LARGE_BLOB_2K_MAX_SIZE + 1, marker);
        assert_eq!(
            write_large_blob_chunked(&mut ctap, cid, &lbw_tok, &oversized, 600),
            Ctap2StatusCode::CTAP2_ERR_LARGE_BLOB_STORAGE_FULL as u8
        );

        // 7. Corrupted SHA-256 truncation must fail with CTAP2_ERR_INTEGRITY_FAILURE.
        let mut corrupted = blob_2k_payload.clone();
        *corrupted.last_mut().unwrap() ^= 0xFF;
        assert_eq!(
            write_large_blob_chunked(&mut ctap, cid, &lbw_tok, &corrupted, 600),
            Ctap2StatusCode::CTAP2_ERR_INTEGRITY_FAILURE as u8
        );
        // Failed integrity write must NOT overwrite the empty array.
        assert_eq!(
            read_large_blob_chunked(&mut ctap, cid, 512).as_slice(),
            &EMPTY_LARGE_BLOB_ARRAY
        );

        // 8. Valid multi-chunk `set` (1,600 B in 600 B chunks across 2 encrypted 995 B shards!).
        assert_eq!(
            write_large_blob_chunked(&mut ctap, cid, &lbw_tok, &blob_2k_payload, 600),
            Ctap2StatusCode::CTAP2_OK as u8
        );

        // Verify at-rest confidentiality: marker bytes never appear in raw RRAM slots.
        let surviving_rram = extract_rram_backend(&mut ctap, &rram_key);
        let raw_bytes: Vec<u8> = surviving_rram
            .slots()
            .iter()
            .flat_map(|s| s.iter().copied())
            .collect();
        assert!(
            !raw_bytes.windows(marker.len()).any(|w| w == marker),
            "largeBlob payload leaked in plaintext to RRAM slots!"
        );

        (cred_id, lb_key_mc, surviving_rram)
    });

    // 9. Simulated RRAM + Vault reboot: verify GetAssertion returns identical largeBlobKey
    // AND multi-chunk `authenticatorLargeBlobs` get returns byte-identical 1,600 B blob!
    with_host_vault(vault_key, 0x1B02_0002, || {
        let mut ctap2 = boot_ctap(surviving_rram, &rram_key, 0x2B02, cfg_2k);
        let cid2 = ctaphid_init(&mut ctap2);

        let restored = read_large_blob_chunked(&mut ctap2, cid2, 512);
        assert_eq!(restored, blob_2k_payload);

        let mut pin2 = PinV2Client::establish(&mut ctap2, cid2, 0x7202);
        let ga_tok = pin2.get_token(&mut ctap2, cid2, "123456", PERM_GA, Some(rp_id));
        let ga_auth = hmac_sha256(&ga_tok, &cdh);
        let (status, ga_resp) = send_cbor(
            &mut ctap2,
            cid2,
            CTAP2_GET_ASSERTION,
            Some(cbor_map! {
                1 => rp_id,
                2 => cbor_bytes!(cdh.to_vec()),
                3 => cbor_array![cbor_map! {
                    "id" => cbor_bytes!(cred_id),
                    "type" => "public-key",
                }],
                4 => cbor_map! { "largeBlobKey" => true },
                6 => cbor_bytes!(ga_auth.to_vec()),
                7 => PIN_PROTOCOL_V2,
            }),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let ga_map = ga_resp.unwrap().extract_map().unwrap();
        let lb_key_ga = map_get(&ga_map, cbor_int!(0x07))
            .expect("largeBlobKey in GetAssertion response")
            .clone()
            .extract_byte_string()
            .unwrap();
        assert_eq!(lb_key_ga, lb_key_mc);

        // 10. Verify max 4-shard encrypted array (3,980 B) also roundtrips cleanly when configured!
        ctap2.env().customization.max_large_blob_array_size = LARGE_BLOB_4K_MAX_SIZE;
        let max_blob = build_serialized_large_blob(LARGE_BLOB_4K_MAX_SIZE, marker);
        let lbw_tok = pin2.get_token(&mut ctap2, cid2, "123456", PERM_LBW, None);
        assert_eq!(
            write_large_blob_chunked(&mut ctap2, cid2, &lbw_tok, &max_blob, 900),
            Ctap2StatusCode::CTAP2_OK as u8
        );
        assert_eq!(read_large_blob_chunked(&mut ctap2, cid2, 900), max_blob);
    });
}

/// The host supplies opaque data, not a new WebAuthn signing algorithm. Exercise
/// the fourth encrypted shard with a real signature larger than the 2 KiB profile.
#[cfg(feature = "large-blobs-4k")]
#[test]
fn ml_dsa65_signature_survives_chunked_large_blob_write_and_reboot() {
    use dabaoski_crypto::pqc::{PqcVault, PqcWrappingKey, verify_ml_dsa65};

    let mut pqc = PqcVault::new(&PqcWrappingKey::new([0xA1; 32]), TestEntropy::new(0x6500));
    let (handle, public) = pqc.generate_ml_dsa65().unwrap();
    let message = b"Dabaoski large-blob round trip";
    let signature = pqc.sign_ml_dsa65(&handle, message).unwrap();
    let mut array = Vec::new();
    cbor::writer::write(cbor_array![cbor_bytes!(signature.to_vec())], &mut array).unwrap();
    let checksum = sha256(&array);
    array.extend_from_slice(&checksum[..16]);
    assert!(array.len() > 3 * ENCRYPTED_LARGE_BLOB_SHARD_LEN);

    let vault_key = VaultWrappingKey::new([0x4C; 32]);
    let rram_key = WrappingKey::new([0x8C; 32]);
    let cfg = DabaoskiCustomization::dabao_default();
    let slots = with_host_vault(vault_key.clone(), 0x6501, || {
        let mut ctap = boot_ctap(MemSlotBackend::new_dabao_default(), &rram_key, 1, cfg);
        let cid = ctaphid_init(&mut ctap);
        let mut pin = PinV2Client::establish(&mut ctap, cid, 0x6502);
        pin.set_pin(&mut ctap, cid, "123456");
        let token = pin.get_token(&mut ctap, cid, "123456", PERM_LBW, None);
        assert_eq!(
            write_large_blob_chunked(&mut ctap, cid, &token, &array, 768),
            Ctap2StatusCode::CTAP2_OK as u8
        );
        extract_rram_backend(&mut ctap, &rram_key)
    });
    let restored = with_host_vault(vault_key, 0x6503, || {
        let mut ctap = boot_ctap(slots, &rram_key, 2, cfg);
        let cid = ctaphid_init(&mut ctap);
        read_large_blob_chunked(&mut ctap, cid, 512)
    });
    assert_eq!(restored, array);
    let payload = cbor::reader::read(&restored[..restored.len() - 16]).unwrap();
    let mut entries = payload.extract_array().unwrap();
    let bytes = entries.pop().unwrap().extract_byte_string().unwrap();
    assert!(verify_ml_dsa65(&public, message, bytes.as_slice().try_into().unwrap()));
}

/// Measure & assert exact Dabao 44 KiB encrypted RRAM capacity:
/// how many 158 B encrypted ES384 resident credentials still fit alongside a full
/// `large-blobs-2k` (2,048 B) array AND alongside a full `large-blobs-4k` (3,980 B) array.
#[test]
fn dabao_44k_rram_budget_with_2k_and_max_4k_large_blobs() {
    assert_eq!(ENCRYPTED_LARGE_BLOB_SHARD_LEN, 995);
    assert_eq!(MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE, 3980);
    assert_eq!(LARGE_BLOB_4K_MAX_SIZE, MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE);

    let rram_key = WrappingKey::new([0xCC; 32]);
    let sample_es384_rk = [0x38u8; 158]; // Measured ES384 RK plaintext size in OpenSK

    let measure_rk_capacity = |blob_size: usize| -> (usize, usize, usize) {
        let backend = MemSlotBackend::new_dabao_default();
        let kv = RramKvStore::open(backend).unwrap();
        let mut store = EncryptedPersist::new(kv, &rram_key, TestEntropy::new(blob_size as u64));

        // Seed baseline OpenSK metadata (AAGUID, signature counter, key store, PIN).
        store.insert(persist_keys::AAGUID, &[0xBA; 16]).unwrap();
        store
            .insert(persist_keys::GLOBAL_SIGNATURE_COUNTER, &1u32.to_ne_bytes())
            .unwrap();
        store.insert(persist_keys::KEY_STORE, &[0x11; 64]).unwrap();
        store.insert(persist_keys::PIN_PROPERTIES, &[0x22; 17]).unwrap();

        let words_before_blob = store.inner().capacity().unwrap().used();
        let blob = build_serialized_large_blob(blob_size, b"BUDGET-CHECK");
        store.commit_large_blob_array(&blob).unwrap();
        let words_after_blob = store.inner().capacity().unwrap().used();
        let blob_words = words_after_blob - words_before_blob;

        let mut stored_rks = 0usize;
        for key in persist_keys::CREDENTIALS {
            match store.insert(key, &sample_es384_rk) {
                Ok(()) => stored_rks += 1,
                Err(Ctap2StatusCode::CTAP2_ERR_KEY_STORE_FULL) => break,
                Err(other) => panic!("unexpected RRAM store error after {stored_rks} RKs: {other:?}"),
            }
        }

        // Verify the full large blob is still 100% intact after filling RRAM to capacity!
        let readback = store
            .get_large_blob(0, blob_size, None)
            .unwrap()
            .unwrap();
        assert_eq!(readback.as_ref(), blob.as_slice());

        let total_words = store.inner().capacity().unwrap().total();
        (blob_words, stored_rks, total_words)
    };

    // Baseline: 0 B large blob -> 215 encrypted ES384 RKs fit in 44 KiB (10,411 words),
    // and all 300 OpenSK `CREDENTIALS` keys fit effortlessly in 256 KiB (64,003 words).
    let (words_2k, rks_with_2k, total_words) = measure_rk_capacity(LARGE_BLOB_2K_MAX_SIZE);
    let (words_4k, rks_with_4k, _) = measure_rk_capacity(LARGE_BLOB_4K_MAX_SIZE);

    // 2,048 B -> 3 shards: (1023 B = 257 words) + (1023 B = 257 words) + (86 B = 23 words) = 537 words (2,148 B).
    assert_eq!(words_2k, 537, "exact wasefire-store words for 2048 B encrypted largeBlobs");
    // 3,980 B -> 4 full shards: 4 * 257 words = 1,028 words (4,112 B).
    assert_eq!(words_4k, 1_028, "exact wasefire-store words for 3980 B encrypted largeBlobs");

    #[cfg(not(feature = "keysize-256k"))]
    {
        assert_eq!(total_words, 10_411);
        // Exact Dabao 44 KiB capacity (measured with baseline metadata + 158 B encrypted ES384 RKs):
        // - With full 2 KiB (2,048 B) largeBlobs (537 words): 204 encrypted ES384 RKs still fit!
        // - With full 4-shard (3,980 B) largeBlobs (1,028 words): 194 encrypted ES384 RKs still fit!
        assert_eq!(
            rks_with_2k, 204,
            "exact encrypted ES384 RK count alongside 2 KiB largeBlobs"
        );
        assert_eq!(
            rks_with_4k, 194,
            "exact encrypted ES384 RK count alongside 3980 B largeBlobs"
        );
    }
    #[cfg(feature = "keysize-256k")]
    {
        assert_eq!(total_words, 64_003);
        // Under keysize-256k (64,003 usable words), all 300 OpenSK `CREDENTIALS` keys
        // (`1700..2000`) fit alongside both 2 KiB and max 3,980 B largeBlobs with >48,000 words free!
        assert_eq!(
            rks_with_2k, 300,
            "all 300 OpenSK CREDENTIALS fit alongside 2 KiB largeBlobs in 256 KiB"
        );
        assert_eq!(
            rks_with_4k, 300,
            "all 300 OpenSK CREDENTIALS fit alongside 3980 B largeBlobs in 256 KiB"
        );
    }
    // Print measured counts when run with `--nocapture`.
    println!(
        "Dabao RRAM budget (total={total_words} words = {} B): \
         2048 B largeBlobs uses {words_2k} words ({} B) leaving {rks_with_2k} encrypted ES384 RKs; \
         3980 B largeBlobs uses {words_4k} words ({} B) leaving {rks_with_4k} encrypted ES384 RKs",
        total_words * 4,
        words_2k * 4,
        words_4k * 4,
    );
}
