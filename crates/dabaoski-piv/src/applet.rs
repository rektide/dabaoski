//! `PivApplet<C, S, P, T>` — NIST SP 800-73-4 + Yubico-compatible ECC PIV
//! (P-256 & P-384) smartcard command dispatcher.

use alloc::vec::Vec;

use dabaoski_presence::{PresenceOutcome, PresenceProvider};
use subtle::ConstantTimeEq as _;
use zeroize::Zeroize as _;

use crate::ClockProvider;
use crate::apdu::{
    ApduResponse, ChainStep, CommandApdu, CommandChainer, ResponseChainer, SW_AUTH_BLOCKED,
    SW_CONDITIONS_NOT_SATISFIED, SW_FILE_NOT_FOUND, SW_INCORRECT_P1P2, SW_INS_NOT_SUPPORTED,
    SW_INTERNAL_ERROR, SW_REF_DATA_NOT_FOUND, SW_SECURITY_STATUS, SW_WRONG_DATA,
    SW_WRONG_LENGTH, sw_verify_fail,
};
use crate::crypto::{PivCrypto, PivCryptoError};
use crate::slots::{
    OBJ_CARD_CAPABILITY_CONTAINER, OBJ_CHUID, OBJ_DISCOVERY, OBJ_KEY_HISTORY, PIV_AID_PREFIX,
    PinPolicy, PivAlgorithm, PivSlot, TOUCH_CACHE_WINDOW_MS, TouchPolicy,
    build_application_property_template, build_default_ccc, build_default_chuid,
    build_default_discovery, build_default_key_history,
};
use crate::storage::{
    MAX_PIV_OBJECT_LEN, PinRecord, PivStore, SlotRecord, kv_keys, object_base_kv_key,
    read_sharded_object, slot_kv_key, write_sharded_object,
};
use crate::tlv::{TlvIter, encode_tlv, find_tag, parse_one, push_tlv, tag_from_bytes};

/// ISO 7816-4 / NIST SP 800-73 / Yubico PIV instruction bytes.
pub mod ins {
    pub const VERIFY: u8 = 0x20;
    pub const CHANGE_REFERENCE_DATA: u8 = 0x24;
    pub const RESET_RETRY_COUNTER: u8 = 0x2C;
    pub const GENERATE_ASYMMETRIC_KEY_PAIR: u8 = 0x47;
    pub const GENERAL_AUTHENTICATE: u8 = 0x87;
    pub const SELECT: u8 = 0xA4;
    pub const GET_RESPONSE: u8 = 0xC0;
    pub const GET_DATA: u8 = 0xCB;
    pub const PUT_DATA: u8 = 0xDB;

    // Yubico-compatible management extensions
    pub const GET_SERIAL: u8 = 0xF8;
    pub const RESET: u8 = 0xFB;
    pub const GET_VERSION: u8 = 0xFD;
    pub const SET_MGMT_KEY: u8 = 0xFF;
}

/// Reported Yubico-compatible PIV firmware version (`5.4.3`, signaling AES-256
/// management key and per-slot PIN/touch policy support).
pub const PIV_FIRMWARE_VERSION: [u8; 3] = [5, 4, 3];

/// Default PIV PIN (`"123456"` padded right with `0xFF` to 8 bytes).
pub const DEFAULT_PIN_PADDED: [u8; 8] = *b"123456\xFF\xFF";

/// Default PIV PUK (`"12345678"`, 8 bytes).
pub const DEFAULT_PUK_PADDED: [u8; 8] = *b"12345678";

/// Default PIN & PUK retry limit (3 attempts).
pub const DEFAULT_MAX_RETRIES: u8 = 3;

/// Default AES-256 Card Management Key (`9B`, 32 bytes: `01..08` repeated 4×).
pub const DEFAULT_AES256_MGMT_KEY: [u8; 32] = [
    0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
    0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
];

/// Default physical touch prompt timeout in milliseconds (15 seconds).
pub const DEFAULT_TOUCH_TIMEOUT_MS: u64 = 15_000;

/// NIST SP 800-73 ECC PIV smartcard applet state machine.
pub struct PivApplet<C, S, P, T> {
    crypto: C,
    store: S,
    presence: P,
    clock: T,
    selected: bool,
    pin_verified: bool,
    pin_verified_just_now: bool,
    mgmt_authenticated: bool,
    pending_mgmt_secret: Option<[u8; 16]>,
    last_touch_ms: Option<u64>,
    touch_timeout_ms: u64,
    cmd_chain: CommandChainer,
    resp_chain: ResponseChainer,
}

impl<C, S, P, T> PivApplet<C, S, P, T>
where
    C: PivCrypto,
    S: PivStore,
    P: PresenceProvider,
    T: ClockProvider,
{
    /// Construct a new PIV applet instance. Persisted defaults (PIN/PUK/9B/CHUID/CCC/Discovery)
    /// are lazily initialized on first `SELECT` or via [`Self::ensure_initialized`].
    pub fn new(crypto: C, store: S, presence: P, clock: T) -> Self {
        Self {
            crypto,
            store,
            presence,
            clock,
            selected: false,
            pin_verified: false,
            pin_verified_just_now: false,
            mgmt_authenticated: false,
            pending_mgmt_secret: None,
            last_touch_ms: None,
            touch_timeout_ms: DEFAULT_TOUCH_TIMEOUT_MS,
            cmd_chain: CommandChainer::new(),
            resp_chain: ResponseChainer::new(),
        }
    }

    /// Override physical touch confirmation timeout (in milliseconds).
    pub fn set_touch_timeout_ms(&mut self, timeout_ms: u64) {
        self.touch_timeout_ms = timeout_ms;
    }

    pub fn crypto(&self) -> &C {
        &self.crypto
    }

    pub fn crypto_mut(&mut self) -> &mut C {
        &mut self.crypto
    }

    pub fn store(&self) -> &S {
        &self.store
    }

    pub fn store_mut(&mut self) -> &mut S {
        &mut self.store
    }

    pub fn presence_mut(&mut self) -> &mut P {
        &mut self.presence
    }

    pub fn clock_mut(&mut self) -> &mut T {
        &mut self.clock
    }

    pub fn into_parts(self) -> (C, S, P, T) {
        (self.crypto, self.store, self.presence, self.clock)
    }

    /// Reset volatile authentication state (e.g., on USB CCID card power-off/reset or `SELECT`).
    pub fn reset_volatile_state(&mut self) {
        self.pin_verified = false;
        self.pin_verified_just_now = false;
        self.mgmt_authenticated = false;
        if let Some(ref mut s) = self.pending_mgmt_secret {
            s.zeroize();
        }
        self.pending_mgmt_secret = None;
        self.last_touch_ms = None;
        self.cmd_chain.clear();
        self.resp_chain.clear();
    }

    /// Ensure default PIN, PUK, AES-256 management key, serial, CHUID, CCC, Discovery,
    /// and Key History records exist in persistent storage.
    pub fn ensure_initialized(&mut self) -> Result<(), u16> {
        if self.store.get(kv_keys::PIN_META).map_err(|_| SW_INTERNAL_ERROR)?.is_none() {
            let rec = self.make_pin_record(&DEFAULT_PIN_PADDED, DEFAULT_MAX_RETRIES);
            self.store
                .put(kv_keys::PIN_META, &rec.encode())
                .map_err(|_| SW_INTERNAL_ERROR)?;
        }
        if self.store.get(kv_keys::PUK_META).map_err(|_| SW_INTERNAL_ERROR)?.is_none() {
            let rec = self.make_pin_record(&DEFAULT_PUK_PADDED, DEFAULT_MAX_RETRIES);
            self.store
                .put(kv_keys::PUK_META, &rec.encode())
                .map_err(|_| SW_INTERNAL_ERROR)?;
        }
        if self.store.get(kv_keys::MGMT_KEY).map_err(|_| SW_INTERNAL_ERROR)?.is_none() {
            let mut val = [0u8; 33];
            val[0] = PivAlgorithm::Aes256 as u8;
            val[1..33].copy_from_slice(&DEFAULT_AES256_MGMT_KEY);
            self.store
                .put(kv_keys::MGMT_KEY, &val)
                .map_err(|_| SW_INTERNAL_ERROR)?;
        }
        if self.store.get(kv_keys::SERIAL).map_err(|_| SW_INTERNAL_ERROR)?.is_none() {
            let mut serial = [0u8; 4];
            self.crypto.random_bytes(&mut serial);
            // Keep serial non-zero and positive when interpreted as signed 32-bit by OpenSC.
            serial[0] &= 0x7F;
            if serial == [0; 4] {
                serial[3] = 1;
            }
            self.store
                .put(kv_keys::SERIAL, &serial)
                .map_err(|_| SW_INTERNAL_ERROR)?;
        }
        if read_sharded_object(&self.store, kv_keys::OBJ_BASE_CHUID)
            .map_err(|_| SW_INTERNAL_ERROR)?
            .is_none()
        {
            let mut guid = [0u8; 16];
            self.crypto.random_bytes(&mut guid);
            let chuid = build_default_chuid(&guid);
            write_sharded_object(&mut self.store, kv_keys::OBJ_BASE_CHUID, &chuid)
                .map_err(|_| SW_INTERNAL_ERROR)?;
        }
        if read_sharded_object(&self.store, kv_keys::OBJ_BASE_CCC)
            .map_err(|_| SW_INTERNAL_ERROR)?
            .is_none()
        {
            let mut card_id = [0u8; 14];
            self.crypto.random_bytes(&mut card_id);
            let ccc = build_default_ccc(&card_id);
            write_sharded_object(&mut self.store, kv_keys::OBJ_BASE_CCC, &ccc)
                .map_err(|_| SW_INTERNAL_ERROR)?;
        }
        if read_sharded_object(&self.store, kv_keys::OBJ_BASE_DISCOVERY)
            .map_err(|_| SW_INTERNAL_ERROR)?
            .is_none()
        {
            let disc = build_default_discovery();
            write_sharded_object(&mut self.store, kv_keys::OBJ_BASE_DISCOVERY, &disc)
                .map_err(|_| SW_INTERNAL_ERROR)?;
        }
        if read_sharded_object(&self.store, kv_keys::OBJ_BASE_KEY_HISTORY)
            .map_err(|_| SW_INTERNAL_ERROR)?
            .is_none()
        {
            let kh = build_default_key_history();
            write_sharded_object(&mut self.store, kv_keys::OBJ_BASE_KEY_HISTORY, &kh)
                .map_err(|_| SW_INTERNAL_ERROR)?;
        }
        Ok(())
    }

    /// Process one raw ISO 7816-4 Command APDU and return raw Response APDU bytes (`data || SW1 || SW2`).
    pub fn process_apdu_bytes(&mut self, raw_cmd: &[u8]) -> Vec<u8> {
        self.process_apdu(raw_cmd).to_bytes()
    }

    /// Process one raw ISO 7816-4 Command APDU and return structured [`ApduResponse`].
    pub fn process_apdu(&mut self, raw_cmd: &[u8]) -> ApduResponse {
        let parsed = match CommandApdu::parse(raw_cmd) {
            Ok(cmd) => cmd,
            Err(sw) => return ApduResponse::status(sw),
        };

        // `GET RESPONSE` (`0xC0`) bypasses command chaining and delivers pending response chunks.
        if parsed.ins == ins::GET_RESPONSE && !parsed.is_chained() {
            if parsed.cla != 0x00 {
                return ApduResponse::status(crate::apdu::SW_CLA_NOT_SUPPORTED);
            }
            if parsed.p1 != 0x00 || parsed.p2 != 0x00 {
                return ApduResponse::status(SW_INCORRECT_P1P2);
            }
            if !parsed.data.is_empty() {
                return ApduResponse::status(SW_WRONG_LENGTH);
            }
            return self.resp_chain.next_chunk(parsed.le);
        }

        let cmd = match self.cmd_chain.push(parsed) {
            Ok(ChainStep::MoreExpected) => return ApduResponse::ok_empty(),
            Ok(ChainStep::Complete(c)) => c,
            Err(sw) => return ApduResponse::status(sw),
        };

        // Any new command clears stale pending response chunks.
        self.resp_chain.clear();

        if cmd.ins == ins::SELECT {
            return self.handle_select(&cmd);
        }

        if !self.selected {
            return ApduResponse::status(SW_CONDITIONS_NOT_SATISFIED);
        }

        // Any command other than VERIFY or GENERAL AUTHENTICATE clears `pin_verified_just_now`
        // (and non-GENERAL-AUTHENTICATE commands clear any half-finished 9B challenge).
        if cmd.ins != ins::VERIFY && cmd.ins != ins::GENERAL_AUTHENTICATE {
            self.pin_verified_just_now = false;
        }
        if cmd.ins != ins::GENERAL_AUTHENTICATE {
            if let Some(ref mut s) = self.pending_mgmt_secret {
                s.zeroize();
            }
            self.pending_mgmt_secret = None;
        }

        let res = match cmd.ins {
            ins::VERIFY => self.handle_verify(&cmd),
            ins::CHANGE_REFERENCE_DATA => self.handle_change_reference_data(&cmd),
            ins::RESET_RETRY_COUNTER => self.handle_reset_retry_counter(&cmd),
            ins::GENERAL_AUTHENTICATE => self.handle_general_authenticate(&cmd),
            ins::GENERATE_ASYMMETRIC_KEY_PAIR => self.handle_generate_keypair(&cmd),
            ins::GET_DATA => self.handle_get_data(&cmd),
            ins::PUT_DATA => self.handle_put_data(&cmd),
            ins::GET_VERSION => self.handle_get_version(&cmd),
            ins::GET_SERIAL => self.handle_get_serial(&cmd),
            ins::SET_MGMT_KEY => self.handle_set_mgmt_key(&cmd),
            ins::RESET => self.handle_reset(&cmd),
            _ => Err(SW_INS_NOT_SUPPORTED),
        };

        match res {
            Ok(data) if data.is_empty() => ApduResponse::ok_empty(),
            Ok(data) => self.resp_chain.start(data, cmd.le),
            Err(sw) => ApduResponse::status(sw),
        }
    }

    fn handle_select(&mut self, cmd: &CommandApdu) -> ApduResponse {
        if cmd.p1 != 0x04 || cmd.p2 != 0x00 {
            return ApduResponse::status(SW_INCORRECT_P1P2);
        }
        self.reset_volatile_state();
        if cmd.data.len() < PIV_AID_PREFIX.len()
            || cmd.data.len() > 11
            || !cmd.data.starts_with(PIV_AID_PREFIX)
        {
            self.selected = false;
            return ApduResponse::status(SW_FILE_NOT_FOUND);
        }

        if let Err(sw) = self.ensure_initialized() {
            self.selected = false;
            return ApduResponse::status(sw);
        }

        self.selected = true;
        let apt = build_application_property_template();
        self.resp_chain.start(apt, cmd.le)
    }

    fn handle_verify(&mut self, cmd: &CommandApdu) -> Result<Vec<u8>, u16> {
        if cmd.p2 != 0x80 {
            return Err(SW_INCORRECT_P1P2);
        }
        // Logout / clear PIN verification status (`P1 = 0xFF, Lc = 0`)
        if cmd.p1 == 0xFF {
            if !cmd.data.is_empty() {
                return Err(SW_WRONG_LENGTH);
            }
            self.pin_verified = false;
            self.pin_verified_just_now = false;
            return Ok(Vec::new());
        }
        if cmd.p1 != 0x00 {
            return Err(SW_INCORRECT_P1P2);
        }

        let mut rec = self.load_pin_record(kv_keys::PIN_META)?;

        // Empty data: query verification state / remaining retries (NIST SP 800-73-4 §3.2.1).
        if cmd.data.is_empty() {
            if self.pin_verified {
                return Ok(Vec::new());
            }
            return Err(sw_verify_fail(rec.retries));
        }

        if cmd.data.len() != 8 {
            return Err(SW_WRONG_LENGTH);
        }
        if rec.retries == 0 {
            self.pin_verified = false;
            self.pin_verified_just_now = false;
            return Err(SW_AUTH_BLOCKED);
        }

        let mut candidate = [0u8; 8];
        candidate.copy_from_slice(&cmd.data);
        let ok = self.verify_pin_hash(&rec, &candidate);
        candidate.zeroize();

        if ok {
            if rec.retries != rec.max_retries {
                rec.retries = rec.max_retries;
                self.store_pin_record(kv_keys::PIN_META, &rec)?;
            }
            self.pin_verified = true;
            self.pin_verified_just_now = true;
            Ok(Vec::new())
        } else {
            rec.retries = rec.retries.saturating_sub(1);
            self.store_pin_record(kv_keys::PIN_META, &rec)?;
            self.pin_verified = false;
            self.pin_verified_just_now = false;
            Err(sw_verify_fail(rec.retries))
        }
    }

    fn handle_change_reference_data(&mut self, cmd: &CommandApdu) -> Result<Vec<u8>, u16> {
        if cmd.p1 != 0x00 || (cmd.p2 != 0x80 && cmd.p2 != 0x81) {
            return Err(SW_INCORRECT_P1P2);
        }
        if cmd.data.len() != 16 {
            return Err(SW_WRONG_LENGTH);
        }
        let kv_key = if cmd.p2 == 0x80 {
            kv_keys::PIN_META
        } else {
            kv_keys::PUK_META
        };

        let mut rec = self.load_pin_record(kv_key)?;
        if rec.retries == 0 {
            return Err(SW_AUTH_BLOCKED);
        }

        let mut old_val = [0u8; 8];
        let mut new_val = [0u8; 8];
        old_val.copy_from_slice(&cmd.data[..8]);
        new_val.copy_from_slice(&cmd.data[8..16]);

        let ok = self.verify_pin_hash(&rec, &old_val);
        old_val.zeroize();
        if !ok {
            new_val.zeroize();
            rec.retries = rec.retries.saturating_sub(1);
            self.store_pin_record(kv_key, &rec)?;
            if cmd.p2 == 0x80 {
                self.pin_verified = false;
                self.pin_verified_just_now = false;
            }
            return Err(sw_verify_fail(rec.retries));
        }

        if !validate_padded_pin(&new_val) {
            new_val.zeroize();
            return Err(SW_WRONG_DATA);
        }

        let updated = self.make_pin_record(&new_val, rec.max_retries);
        new_val.zeroize();
        self.store_pin_record(kv_key, &updated)?;
        if cmd.p2 == 0x80 {
            self.pin_verified = true;
            self.pin_verified_just_now = true;
        }
        Ok(Vec::new())
    }

    fn handle_reset_retry_counter(&mut self, cmd: &CommandApdu) -> Result<Vec<u8>, u16> {
        if cmd.p1 != 0x00 || cmd.p2 != 0x80 {
            return Err(SW_INCORRECT_P1P2);
        }
        if cmd.data.len() != 16 {
            return Err(SW_WRONG_LENGTH);
        }

        let mut puk_rec = self.load_pin_record(kv_keys::PUK_META)?;
        if puk_rec.retries == 0 {
            return Err(SW_AUTH_BLOCKED);
        }

        let mut puk_in = [0u8; 8];
        let mut new_pin = [0u8; 8];
        puk_in.copy_from_slice(&cmd.data[..8]);
        new_pin.copy_from_slice(&cmd.data[8..16]);

        let ok = self.verify_pin_hash(&puk_rec, &puk_in);
        puk_in.zeroize();
        if !ok {
            new_pin.zeroize();
            puk_rec.retries = puk_rec.retries.saturating_sub(1);
            self.store_pin_record(kv_keys::PUK_META, &puk_rec)?;
            return Err(sw_verify_fail(puk_rec.retries));
        }

        if !validate_padded_pin(&new_pin) {
            new_pin.zeroize();
            return Err(SW_WRONG_DATA);
        }

        if puk_rec.retries != puk_rec.max_retries {
            puk_rec.retries = puk_rec.max_retries;
            self.store_pin_record(kv_keys::PUK_META, &puk_rec)?;
        }
        let pin_max = self
            .load_pin_record(kv_keys::PIN_META)
            .map(|r| r.max_retries)
            .unwrap_or(DEFAULT_MAX_RETRIES);
        let new_pin_rec = self.make_pin_record(&new_pin, pin_max);
        new_pin.zeroize();
        self.store_pin_record(kv_keys::PIN_META, &new_pin_rec)?;

        self.pin_verified = false;
        self.pin_verified_just_now = false;
        Ok(Vec::new())
    }

    fn handle_general_authenticate(&mut self, cmd: &CommandApdu) -> Result<Vec<u8>, u16> {
        let alg = PivAlgorithm::from_u8(cmd.p1).ok_or(SW_INCORRECT_P1P2)?;
        let slot = PivSlot::from_u8(cmd.p2).ok_or(SW_INCORRECT_P1P2)?;

        let (outer, trailing) = parse_one(&cmd.data).map_err(|_| SW_WRONG_DATA)?;
        if outer.tag != 0x7C || !trailing.is_empty() {
            return Err(SW_WRONG_DATA);
        }

        if slot == PivSlot::CardManagement {
            if alg != PivAlgorithm::Aes256 {
                return Err(SW_INCORRECT_P1P2);
            }
            return self.handle_mgmt_auth(outer.value);
        }

        if !alg.is_ecc() {
            return Err(SW_INCORRECT_P1P2);
        }
        self.handle_ecc_auth(slot, alg, outer.value)
    }

    fn handle_mgmt_auth(&mut self, template: &[u8]) -> Result<Vec<u8>, u16> {
        let witness = find_tag(template, 0x80).map_err(|_| SW_WRONG_DATA)?;
        let challenge = find_tag(template, 0x81).map_err(|_| SW_WRONG_DATA)?;
        let response = find_tag(template, 0x82).map_err(|_| SW_WRONG_DATA)?;

        let mut mgmt_key = self.load_mgmt_key()?;

        let result = (|| -> Result<Vec<u8>, u16> {
            // Step 1A: Witness request (`7C 02 80 00`) -> return encrypted 16-byte witness (`7C 12 80 10 <enc>`)
            if let Some(w) = witness
                && w.is_empty()
                && challenge.is_none()
                && response.is_none()
            {
                let mut plain = [0u8; 16];
                self.crypto.random_bytes(&mut plain);
                self.pending_mgmt_secret = Some(plain);
                self.mgmt_authenticated = false;
                let mut enc = plain;
                self.crypto.aes256_encrypt_block(&mgmt_key, &mut enc);
                let inner = encode_tlv(0x80, &enc);
                return Ok(encode_tlv(0x7C, &inner));
            }

            // Step 1B: Challenge request (`7C 02 81 00`) -> return plaintext 16-byte challenge (`7C 12 81 10 <ch>`)
            if let Some(c) = challenge
                && c.is_empty()
                && witness.is_none()
                && response.is_none()
            {
                let mut chal = [0u8; 16];
                self.crypto.random_bytes(&mut chal);
                self.pending_mgmt_secret = Some(chal);
                self.mgmt_authenticated = false;
                let inner = encode_tlv(0x81, &chal);
                return Ok(encode_tlv(0x7C, &inner));
            }

            // Step 2A: Witness verification (`80 <16B plain witness>` + optional `81 <16B host challenge>`)
            if let Some(w) = witness {
                if w.len() != 16 {
                    return Err(SW_WRONG_DATA);
                }
                let mut expected = self
                    .pending_mgmt_secret
                    .take()
                    .ok_or(SW_CONDITIONS_NOT_SATISFIED)?;
                let matched = bool::from(w.ct_eq(&expected));
                expected.zeroize();
                if !matched {
                    self.mgmt_authenticated = false;
                    return Err(SW_SECURITY_STATUS);
                }
                self.mgmt_authenticated = true;
                if let Some(host_ch) = challenge {
                    if host_ch.len() != 16 {
                        return Err(SW_WRONG_DATA);
                    }
                    let mut resp_blk = [0u8; 16];
                    resp_blk.copy_from_slice(host_ch);
                    self.crypto.aes256_encrypt_block(&mgmt_key, &mut resp_blk);
                    let inner = encode_tlv(0x82, &resp_blk);
                    return Ok(encode_tlv(0x7C, &inner));
                }
                return Ok(Vec::new());
            }

            // Step 2B: Challenge-response verification (`82 <16B enc challenge>` + optional `81 <16B host challenge>`)
            if let Some(r) = response {
                if r.len() != 16 {
                    return Err(SW_WRONG_DATA);
                }
                let mut pending = self
                    .pending_mgmt_secret
                    .take()
                    .ok_or(SW_CONDITIONS_NOT_SATISFIED)?;
                let mut expected = pending;
                pending.zeroize();
                self.crypto.aes256_encrypt_block(&mgmt_key, &mut expected);
                let matched = bool::from(r.ct_eq(&expected));
                expected.zeroize();
                if !matched {
                    self.mgmt_authenticated = false;
                    return Err(SW_SECURITY_STATUS);
                }
                self.mgmt_authenticated = true;
                if let Some(host_ch) = challenge {
                    if host_ch.len() != 16 {
                        return Err(SW_WRONG_DATA);
                    }
                    let mut resp_blk = [0u8; 16];
                    resp_blk.copy_from_slice(host_ch);
                    self.crypto.aes256_encrypt_block(&mgmt_key, &mut resp_blk);
                    let inner = encode_tlv(0x82, &resp_blk);
                    return Ok(encode_tlv(0x7C, &inner));
                }
                return Ok(Vec::new());
            }

            Err(SW_WRONG_DATA)
        })();

        mgmt_key.zeroize();
        result
    }

    fn handle_ecc_auth(
        &mut self,
        slot: PivSlot,
        alg: PivAlgorithm,
        template: &[u8],
    ) -> Result<Vec<u8>, u16> {
        let kv_key = slot_kv_key(slot).ok_or(SW_INCORRECT_P1P2)?;
        let raw_slot = self
            .store
            .get(kv_key)
            .map_err(|_| SW_INTERNAL_ERROR)?
            .ok_or(SW_REF_DATA_NOT_FOUND)?;
        let rec = SlotRecord::decode(&raw_slot).map_err(|_| SW_INTERNAL_ERROR)?;
        if rec.alg != alg {
            return Err(SW_WRONG_DATA);
        }

        // Enforce per-slot PIN policy before prompting for touch or touching private keys.
        let pin_policy = rec.pin_policy.resolve(slot);
        match pin_policy {
            PinPolicy::Never => {}
            PinPolicy::Once | PinPolicy::Default => {
                if !self.pin_verified {
                    return Err(SW_SECURITY_STATUS);
                }
            }
            PinPolicy::Always => {
                if !self.pin_verified_just_now {
                    return Err(SW_SECURITY_STATUS);
                }
            }
        }

        // Validate TLV payload (`82 00` + either `81 <digest>` for ECDSA or `85 <peer_point>` for ECDH).
        let resp_req = find_tag(template, 0x82).map_err(|_| SW_WRONG_DATA)?;
        if resp_req != Some(&[][..]) {
            return Err(SW_WRONG_DATA);
        }
        let digest = find_tag(template, 0x81).map_err(|_| SW_WRONG_DATA)?;
        let peer_point = find_tag(template, 0x85).map_err(|_| SW_WRONG_DATA)?;
        if digest.is_some() == peer_point.is_some() {
            return Err(SW_WRONG_DATA);
        }

        // Enforce per-slot physical touch policy (`PB12`).
        let touch_policy = rec.touch_policy.resolve(slot);
        self.enforce_touch_policy(touch_policy)?;

        // Consume single-use PIN verification for `PinPolicy::Always`.
        if pin_policy == PinPolicy::Always {
            self.pin_verified_just_now = false;
        }

        let output = if let Some(d) = digest {
            self.crypto
                .ecdsa_sign_prehash(alg, &rec.handle, d)
                .map_err(map_crypto_err)?
        } else if let Some(p) = peer_point {
            self.crypto
                .ecdh(alg, &rec.handle, p)
                .map_err(map_crypto_err)?
        } else {
            return Err(SW_WRONG_DATA);
        };

        let inner = encode_tlv(0x82, &output);
        Ok(encode_tlv(0x7C, &inner))
    }

    fn enforce_touch_policy(&mut self, policy: TouchPolicy) -> Result<(), u16> {
        match policy {
            TouchPolicy::Never | TouchPolicy::Default => Ok(()),
            TouchPolicy::Cached => {
                let now = self.clock.now_ms();
                if let Some(last) = self.last_touch_ms
                    && now.saturating_sub(last) < TOUCH_CACHE_WINDOW_MS
                {
                    return Ok(());
                }
                self.wait_for_touch()
            }
            TouchPolicy::Always => self.wait_for_touch(),
        }
    }

    fn wait_for_touch(&mut self) -> Result<(), u16> {
        let start = self.clock.now_ms();
        self.presence.begin_check();
        let outcome = loop {
            match self.presence.poll_presence() {
                PresenceOutcome::Confirmed => break PresenceOutcome::Confirmed,
                PresenceOutcome::Declined => break PresenceOutcome::Declined,
                PresenceOutcome::Pending => {
                    let now = self.clock.now_ms();
                    if now.saturating_sub(start) >= self.touch_timeout_ms {
                        break PresenceOutcome::Pending;
                    }
                    self.clock.on_touch_wait();
                    // Guard against a non-advancing clock in broken harnesses.
                    if self.clock.now_ms() == now && self.touch_timeout_ms == 0 {
                        break PresenceOutcome::Pending;
                    }
                }
            }
        };
        self.presence.end_check();

        match outcome {
            PresenceOutcome::Confirmed => {
                self.last_touch_ms = Some(self.clock.now_ms());
                Ok(())
            }
            PresenceOutcome::Declined | PresenceOutcome::Pending => Err(SW_SECURITY_STATUS),
        }
    }

    fn handle_generate_keypair(&mut self, cmd: &CommandApdu) -> Result<Vec<u8>, u16> {
        if cmd.p1 != 0x00 {
            return Err(SW_INCORRECT_P1P2);
        }
        let slot = PivSlot::from_u8(cmd.p2).ok_or(SW_INCORRECT_P1P2)?;
        let kv_key = slot_kv_key(slot).ok_or(SW_INCORRECT_P1P2)?;

        if !self.mgmt_authenticated {
            return Err(SW_SECURITY_STATUS);
        }

        let (outer, trailing) = parse_one(&cmd.data).map_err(|_| SW_WRONG_DATA)?;
        if outer.tag != 0xAC || !trailing.is_empty() {
            return Err(SW_WRONG_DATA);
        }

        let mut alg: Option<PivAlgorithm> = None;
        let mut pin_policy = PinPolicy::Default;
        let mut touch_policy = TouchPolicy::Default;

        for item in TlvIter::new(outer.value) {
            let tlv = item.map_err(|_| SW_WRONG_DATA)?;
            match tlv.tag {
                0x80 => {
                    if tlv.value.len() != 1 {
                        return Err(SW_WRONG_DATA);
                    }
                    let parsed =
                        PivAlgorithm::from_u8(tlv.value[0]).ok_or(SW_WRONG_DATA)?;
                    if !parsed.is_ecc() {
                        return Err(SW_WRONG_DATA);
                    }
                    alg = Some(parsed);
                }
                0xAA => {
                    if tlv.value.len() != 1 {
                        return Err(SW_WRONG_DATA);
                    }
                    pin_policy = PinPolicy::from_u8(tlv.value[0]).ok_or(SW_WRONG_DATA)?;
                }
                0xAB => {
                    if tlv.value.len() != 1 {
                        return Err(SW_WRONG_DATA);
                    }
                    touch_policy = TouchPolicy::from_u8(tlv.value[0]).ok_or(SW_WRONG_DATA)?;
                }
                _ => {}
            }
        }

        let alg = alg.ok_or(SW_WRONG_DATA)?;
        let resolved_pin = pin_policy.resolve(slot);
        let resolved_touch = touch_policy.resolve(slot);

        let (handle, pubkey_sec1) = self.crypto.generate_key(alg).map_err(map_crypto_err)?;
        let rec = SlotRecord {
            alg,
            pin_policy: resolved_pin,
            touch_policy: resolved_touch,
            handle,
            pubkey_sec1: pubkey_sec1.clone(),
        };
        self.store
            .put(kv_key, &rec.encode())
            .map_err(|_| SW_INTERNAL_ERROR)?;

        // Return NIST SP 800-73-4 ECC Public Key Template: `7F 49 <len> 86 <len> <04||X||Y>`
        let point_tlv = encode_tlv(0x86, &pubkey_sec1);
        Ok(encode_tlv(0x7F49, &point_tlv))
    }

    fn handle_get_data(&mut self, cmd: &CommandApdu) -> Result<Vec<u8>, u16> {
        if cmd.p1 != 0x3F || cmd.p2 != 0xFF {
            return Err(SW_INCORRECT_P1P2);
        }
        let (tag_tlv, trailing) = parse_one(&cmd.data).map_err(|_| SW_WRONG_DATA)?;
        if tag_tlv.tag != 0x5C || !trailing.is_empty() {
            return Err(SW_WRONG_DATA);
        }
        let obj_tag = tag_from_bytes(tag_tlv.value).map_err(|_| SW_WRONG_DATA)?;
        let base_key = object_base_kv_key(obj_tag).ok_or(SW_FILE_NOT_FOUND)?;

        let data = read_sharded_object(&self.store, base_key)
            .map_err(|_| SW_INTERNAL_ERROR)?
            .ok_or(SW_FILE_NOT_FOUND)?;
        Ok(data)
    }

    fn handle_put_data(&mut self, cmd: &CommandApdu) -> Result<Vec<u8>, u16> {
        if cmd.p1 != 0x3F || cmd.p2 != 0xFF {
            return Err(SW_INCORRECT_P1P2);
        }
        if !self.mgmt_authenticated {
            return Err(SW_SECURITY_STATUS);
        }
        let (tag_tlv, rest) = parse_one(&cmd.data).map_err(|_| SW_WRONG_DATA)?;
        if tag_tlv.tag != 0x5C {
            return Err(SW_WRONG_DATA);
        }
        let obj_tag = tag_from_bytes(tag_tlv.value).map_err(|_| SW_WRONG_DATA)?;
        let base_key = object_base_kv_key(obj_tag).ok_or(SW_FILE_NOT_FOUND)?;

        // Validate that `rest` is a single well-formed BER-TLV (`53 ...` or `7E ...`).
        let (data_tlv, trailing) = parse_one(rest).map_err(|_| SW_WRONG_DATA)?;
        if !trailing.is_empty() {
            return Err(SW_WRONG_DATA);
        }
        let expected_wrapper = if obj_tag == OBJ_DISCOVERY { 0x7E } else { 0x53 };
        if data_tlv.tag != expected_wrapper {
            return Err(SW_WRONG_DATA);
        }
        if rest.len() > MAX_PIV_OBJECT_LEN {
            return Err(SW_WRONG_LENGTH);
        }

        // Empty `53 00` deletes the stored object cleanly; non-empty stores exact outer TLV.
        if data_tlv.value.is_empty() {
            write_sharded_object(&mut self.store, base_key, &[]).map_err(|_| SW_INTERNAL_ERROR)?;
        } else {
            write_sharded_object(&mut self.store, base_key, rest)
                .map_err(|_| SW_INTERNAL_ERROR)?;
        }
        Ok(Vec::new())
    }

    fn handle_get_version(&self, cmd: &CommandApdu) -> Result<Vec<u8>, u16> {
        if cmd.p1 != 0x00 || cmd.p2 != 0x00 {
            return Err(SW_INCORRECT_P1P2);
        }
        if !cmd.data.is_empty() {
            return Err(SW_WRONG_LENGTH);
        }
        Ok(PIV_FIRMWARE_VERSION.to_vec())
    }

    fn handle_get_serial(&self, cmd: &CommandApdu) -> Result<Vec<u8>, u16> {
        if cmd.p1 != 0x00 || cmd.p2 != 0x00 {
            return Err(SW_INCORRECT_P1P2);
        }
        if !cmd.data.is_empty() {
            return Err(SW_WRONG_LENGTH);
        }
        let serial = self
            .store
            .get(kv_keys::SERIAL)
            .map_err(|_| SW_INTERNAL_ERROR)?
            .ok_or(SW_INTERNAL_ERROR)?;
        Ok(serial)
    }

    fn handle_set_mgmt_key(&mut self, cmd: &CommandApdu) -> Result<Vec<u8>, u16> {
        // Yubico PIV `SET MANAGEMENT KEY`: P1=0xFF, P2=0xFF (normal) or 0xFE (touch-required)
        if cmd.p1 != 0xFF || (cmd.p2 != 0xFF && cmd.p2 != 0xFE) {
            return Err(SW_INCORRECT_P1P2);
        }
        if !self.mgmt_authenticated {
            return Err(SW_SECURITY_STATUS);
        }
        // Payload: `[alg(1), 0x9B, key_len(1), key(key_len)]`
        if cmd.data.len() != 3 + 32 {
            return Err(SW_WRONG_LENGTH);
        }
        if cmd.data[0] != PivAlgorithm::Aes256 as u8
            || cmd.data[1] != PivSlot::CardManagement as u8
            || cmd.data[2] != 32
        {
            return Err(SW_WRONG_DATA);
        }

        let mut val = [0u8; 33];
        val[0] = PivAlgorithm::Aes256 as u8;
        val[1..33].copy_from_slice(&cmd.data[3..35]);
        let res = self
            .store
            .put(kv_keys::MGMT_KEY, &val)
            .map_err(|_| SW_INTERNAL_ERROR);
        val.zeroize();
        res?;
        Ok(Vec::new())
    }

    fn handle_reset(&mut self, cmd: &CommandApdu) -> Result<Vec<u8>, u16> {
        if cmd.p1 != 0x00 || cmd.p2 != 0x00 {
            return Err(SW_INCORRECT_P1P2);
        }
        if !cmd.data.is_empty() {
            return Err(SW_WRONG_LENGTH);
        }
        let pin = self.load_pin_record(kv_keys::PIN_META)?;
        let puk = self.load_pin_record(kv_keys::PUK_META)?;
        if pin.retries != 0 || puk.retries != 0 {
            return Err(SW_CONDITIONS_NOT_SATISFIED);
        }

        self.store.clear_all().map_err(|_| SW_INTERNAL_ERROR)?;
        self.reset_volatile_state();
        self.ensure_initialized()?;
        Ok(Vec::new())
    }

    fn load_pin_record(&self, key: u16) -> Result<PinRecord, u16> {
        let bytes = self
            .store
            .get(key)
            .map_err(|_| SW_INTERNAL_ERROR)?
            .ok_or(SW_INTERNAL_ERROR)?;
        PinRecord::decode(&bytes).map_err(|_| SW_INTERNAL_ERROR)
    }

    fn store_pin_record(&mut self, key: u16, rec: &PinRecord) -> Result<(), u16> {
        self.store
            .put(key, &rec.encode())
            .map_err(|_| SW_INTERNAL_ERROR)
    }

    fn make_pin_record(&mut self, padded_secret: &[u8; 8], max_retries: u8) -> PinRecord {
        let mut salt = [0u8; 16];
        self.crypto.random_bytes(&mut salt);
        let hash = self.hash_pin(&salt, padded_secret);
        PinRecord {
            salt,
            hash,
            retries: max_retries,
            max_retries,
        }
    }

    fn hash_pin(&self, salt: &[u8; 16], padded_secret: &[u8; 8]) -> [u8; 32] {
        let mut input = [0u8; 16 + 8];
        input[..16].copy_from_slice(salt);
        input[16..].copy_from_slice(padded_secret);
        let h = self.crypto.sha256(&input);
        input.zeroize();
        h
    }

    fn verify_pin_hash(&self, rec: &PinRecord, candidate: &[u8; 8]) -> bool {
        let h = self.hash_pin(&rec.salt, candidate);
        bool::from(h.ct_eq(&rec.hash))
    }

    fn load_mgmt_key(&self) -> Result<[u8; 32], u16> {
        let raw = self
            .store
            .get(kv_keys::MGMT_KEY)
            .map_err(|_| SW_INTERNAL_ERROR)?
            .ok_or(SW_INTERNAL_ERROR)?;
        if raw.len() != 33 || raw[0] != PivAlgorithm::Aes256 as u8 {
            return Err(SW_INTERNAL_ERROR);
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&raw[1..33]);
        Ok(key)
    }
}

/// Validate an 8-byte right-`0xFF`-padded PIN or PUK (6..=8 non-`0xFF` bytes followed only by `0xFF`).
pub fn validate_padded_pin(padded: &[u8; 8]) -> bool {
    let mut pad_started = false;
    let mut len = 0usize;
    for &b in padded {
        if b == 0xFF {
            pad_started = true;
        } else if pad_started {
            return false;
        } else {
            len += 1;
        }
    }
    (6..=8).contains(&len)
}

/// Encode an ASCII PIN/PUK string (6..=8 bytes) into NIST SP 800-73 8-byte `0xFF`-padded form.
pub fn pad_pin(pin: &[u8]) -> Option<[u8; 8]> {
    if !(6..=8).contains(&pin.len()) || pin.contains(&0xFF) {
        return None;
    }
    let mut out = [0xFFu8; 8];
    out[..pin.len()].copy_from_slice(pin);
    Some(out)
}

fn map_crypto_err(err: PivCryptoError) -> u16 {
    match err {
        PivCryptoError::UnsupportedAlgorithm => SW_INCORRECT_P1P2,
        PivCryptoError::InvalidDigest | PivCryptoError::InvalidPeerPoint => SW_WRONG_DATA,
        PivCryptoError::InvalidHandle | PivCryptoError::AuthFailed => SW_INTERNAL_ERROR,
        PivCryptoError::InternalError => SW_INTERNAL_ERROR,
    }
}

/// Helper to build a `GET DATA` APDU for `obj_tag` (`00 CB 3F FF <lc> 5C <len> <tag> 00`).
pub fn build_get_data_apdu(obj_tag: u32) -> Vec<u8> {
    let mut tag_bytes = Vec::with_capacity(4);
    crate::tlv::push_tag(&mut tag_bytes, obj_tag);
    let data = encode_tlv(0x5C, &tag_bytes);
    CommandApdu {
        cla: 0x00,
        ins: ins::GET_DATA,
        p1: 0x3F,
        p2: 0xFF,
        data,
        le: Some(256),
    }
    .to_bytes()
}

/// Helper to build a `PUT DATA` command payload (`5C <len> <tag> || wrapped_value`).
pub fn build_put_data_payload(obj_tag: u32, wrapped_value: &[u8]) -> Vec<u8> {
    let mut tag_bytes = Vec::with_capacity(4);
    crate::tlv::push_tag(&mut tag_bytes, obj_tag);
    let mut payload = Vec::with_capacity(tag_bytes.len() + 2 + wrapped_value.len());
    push_tlv(&mut payload, 0x5C, &tag_bytes);
    payload.extend_from_slice(wrapped_value);
    payload
}

/// Helper to return a summary of default built-in objects for diagnostics.
pub const fn is_known_object_tag(tag: u32) -> bool {
    matches!(
        tag,
        OBJ_CHUID | OBJ_CARD_CAPABILITY_CONTAINER | OBJ_DISCOVERY | OBJ_KEY_HISTORY
    ) || object_base_kv_key(tag).is_some()
}
