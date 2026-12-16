//! OpenSK [`opensk::env::Env`] implementation for Dabaoski (Dabao / Baochip-1x / Xous).
//!
//! Composes [`dabaoski_usb::FidoTransport`], [`dabaoski_crypto::EntropySource`],
//! [`dabaoski_presence::PresenceProvider`], [`clock::ClockProvider`], and any
//! [`opensk::api::persist::Persist`] backend (either [`persist::MemPersist`] on
//! the host or the RRAM/wasefire-store backend from `dabaoski-store` on Dabao)
//! together with [`customization::DabaoskiCustomization`].

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod clock;
pub mod customization;
pub mod hid;
pub mod persist;
pub mod rng;

pub use dabaoski_presence as user_presence;
#[cfg(feature = "keysize-256k")]
pub use dabaoski_store;
#[cfg(feature = "ctap22")]
pub use dabaoski_ctap22;
#[cfg(feature = "vendor-commands")]
pub use dabaoski_vendor;
pub use opensk;

use alloc::borrow::Cow;
use alloc::vec::Vec;
use dabaoski_crypto::EntropySource;
use dabaoski_presence::{PresenceOutcome, PresenceProvider};
use dabaoski_usb::{FidoTransport, RecvOutcome};
use core::fmt;
use core::marker::PhantomData;
use opensk::api::connection::{HidConnection, RecvStatus, UsbEndpoint};
use opensk::api::crypto::Crypto;
#[cfg(feature = "software-crypto")]
use opensk::api::crypto::software_crypto::SoftwareCrypto;
use opensk::api::key_store;
use opensk::api::persist::{
    AAGUID_LENGTH, LargeBlobBuffer, Persist, PersistIter, keys as persist_keys,
};
use opensk::api::user_presence::{
    UserPresence, UserPresenceError, UserPresenceWaitResult,
};
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
use opensk::env::Env;
use sk_cbor as cbor;

use crate::clock::{ClockAdapter, ClockProvider};
use crate::customization::{DabaoskiCustomization, LargeBlobPolicy};
use crate::rng::EntropyRng;

/// No-op [`core::fmt::Write`] sink for OpenSK debug output.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullWrite;

impl fmt::Write for NullWrite {
    fn write_str(&mut self, _s: &str) -> fmt::Result {
        Ok(())
    }
}

/// Top-level OpenSK [`Env`] implementation for Dabaoski.
///
/// Generic over:
/// - `P`: persistent key-value store ([`opensk::api::persist::Persist`]) — e.g.
///   [`persist::MemPersist`] on host or `dabaoski-store`'s RRAM backend on Dabao.
/// - `U`: 64-byte FIDO HID transport ([`dabaoski_usb::FidoTransport`]).
/// - `R`: cryptographic entropy source ([`dabaoski_crypto::EntropySource`]).
/// - `UP`: physical user-presence provider ([`dabaoski_presence::PresenceProvider`]).
/// - `C`: monotonic millisecond clock ([`clock::ClockProvider`]).
/// - `CR`: OpenSK cryptographic provider ([`opensk::api::crypto::Crypto`]) —
///   defaults to `SoftwareCrypto` when the `software-crypto` feature is enabled
///   on host, or `RemoteCrypto` (backed by `dabaoski-crypto-svc`) on Dabao.
#[cfg(feature = "software-crypto")]
#[derive(Debug)]
pub struct DabaoskiEnv<P, U, R, UP, C, CR = SoftwareCrypto> {
    pub store: P,
    pub usb: U,
    rng: EntropyRng<R>,
    pub user_presence: UP,
    clock: ClockAdapter<C>,
    pub customization: DabaoskiCustomization,
    pub soft_reset: bool,
    _crypto: PhantomData<CR>,
}

/// Top-level OpenSK [`Env`] implementation for Dabaoski (without `software-crypto` default).
#[cfg(not(feature = "software-crypto"))]
#[derive(Debug)]
pub struct DabaoskiEnv<P, U, R, UP, C, CR> {
    pub store: P,
    pub usb: U,
    rng: EntropyRng<R>,
    pub user_presence: UP,
    clock: ClockAdapter<C>,
    pub customization: DabaoskiCustomization,
    pub soft_reset: bool,
    _crypto: PhantomData<CR>,
}

impl<P, U, R, UP, C, CR> DabaoskiEnv<P, U, R, UP, C, CR>
where
    P: Persist,
    U: FidoTransport,
    R: EntropySource,
    UP: PresenceProvider,
    C: ClockProvider,
    CR: Crypto,
{
    /// Construct a new `DabaoskiEnv` from its hardware/mock platform components.
    pub fn new(
        store: P,
        usb: U,
        rng: R,
        user_presence: UP,
        clock: C,
        customization: DabaoskiCustomization,
        soft_reset: bool,
    ) -> Self {
        Self {
            store,
            usb,
            rng: EntropyRng::new(rng),
            user_presence,
            clock: ClockAdapter::new(clock),
            customization,
            soft_reset,
            _crypto: PhantomData,
        }
    }

    /// Borrow the underlying [`EntropySource`].
    pub const fn rng_source(&self) -> &R {
        self.rng.inner()
    }

    /// Mutably borrow the underlying [`EntropySource`].
    pub fn rng_source_mut(&mut self) -> &mut R {
        self.rng.inner_mut()
    }

    /// Borrow the underlying [`ClockProvider`].
    pub const fn clock_source(&self) -> &C {
        self.clock.inner()
    }

    /// Mutably borrow the underlying [`ClockProvider`].
    pub fn clock_source_mut(&mut self) -> &mut C {
        self.clock.inner_mut()
    }

    /// Whether the authenticator booted after a software reset rather than power-on.
    pub const fn boots_after_soft_reset(&self) -> bool {
        self.soft_reset
    }

    /// Return the compiled-in CTAP 2.2 capability descriptor for this authenticator.
    #[cfg(feature = "ctap22")]
    pub fn ctap22_capabilities(&self) -> dabaoski_ctap22::Ctap22Capabilities {
        dabaoski_ctap22::Ctap22Capabilities::from_features()
    }

    /// Return the active CTAP 2.2 PIN complexity policy, synchronized with
    /// [`DabaoskiCustomization::default_min_pin_length`].
    #[cfg(feature = "ctap22-pin-complexity")]
    pub fn pin_complexity_policy(&self) -> dabaoski_ctap22::pin_complexity::PinComplexityPolicy {
        dabaoski_ctap22::pin_complexity::PinComplexityPolicy::from_features()
            .with_min_pin_length(self.customization.default_min_pin_length)
    }

    /// Evaluate a CTAP 2.2 Section 12.8 `hmac-secret-mc` request using this environment's
    /// [`opensk::api::key_store::KeyStore::cred_random`] master secret and [`Crypto`] backend.
    ///
    /// Derives the exact same per-credential `credRandom` as OpenSK's `GetAssertion`
    /// `hmac-secret` (`HKDF-SHA-256(salt = SHA-256(wrapped_private_key), IKM = key_store.cred_random(has_uv), info = "credRandom")`),
    /// then runs PIN/UV Protocol 1 or 2 decapsulation, `saltAuth` verification, AES-256-CBC
    /// salt decryption, HMAC-SHA-256 evaluation, and AES-256-CBC output encryption over `CR`.
    #[cfg(feature = "ctap22-hmac-secret-mc")]
    pub fn evaluate_hmac_secret_mc(
        &mut self,
        authenticator_key_agreement: &<CR::Ecdh as opensk::api::crypto::ecdh::Ecdh>::SecretKey,
        input: &dabaoski_ctap22::hmac_secret_mc::HmacSecretMcInput,
        wrapped_private_key: &[u8],
        has_uv: bool,
    ) -> CtapResult<Vec<u8>> {
        use opensk::api::key_store::KeyStore as _;

        let master_cred_random = self
            .cred_random(has_uv)
            .map_err(|_| Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR)?;
        let cred_random = dabaoski_ctap22::hmac_secret_mc::derive_opensk_cred_random::<CR>(
            &master_cred_random,
            wrapped_private_key,
        );
        dabaoski_ctap22::hmac_secret_mc::process_hmac_secret_mc::<CR, _>(
            authenticator_key_agreement,
            &mut self.rng,
            input,
            &cred_random,
            self.customization.allows_pin_protocol_v1,
        )
    }
}

impl<P, U, R, UP, C, CR> Persist for DabaoskiEnv<P, U, R, UP, C, CR>
where
    P: Persist,
    U: FidoTransport,
    R: EntropySource,
    UP: PresenceProvider,
    C: ClockProvider,
    CR: Crypto,
{
    fn find(&self, key: usize) -> CtapResult<Option<Vec<u8>>> {
        self.store.find(key)
    }

    fn insert(&mut self, key: usize, value: &[u8]) -> CtapResult<()> {
        self.store.insert(key, value)
    }

    fn remove(&mut self, key: usize) -> CtapResult<()> {
        self.store.remove(key)
    }

    fn iter(&self) -> CtapResult<PersistIter<'_>> {
        self.store.iter()
    }

    fn init(&mut self) -> CtapResult<()> {
        self.store.init()
    }

    fn reset(&mut self) -> CtapResult<()> {
        self.store.reset()
    }

    /// Return the persisted AAGUID if provisioned, otherwise fall back to
    /// [`DabaoskiCustomization::aaguid`] without incurring a storage write.
    fn aaguid(&self) -> CtapResult<[u8; AAGUID_LENGTH]> {
        if self.store.find(persist_keys::AAGUID)?.is_some() {
            self.store.aaguid()
        } else {
            Ok(self.customization.aaguid)
        }
    }

    fn set_aaguid(&mut self, aaguid: &[u8; AAGUID_LENGTH]) -> CtapResult<()> {
        self.store.set_aaguid(aaguid)
    }

    fn init_large_blob(&mut self, expected_length: usize) -> CtapResult<LargeBlobBuffer> {
        let max_size = self.customization.max_large_blob_array_size;
        if max_size == 0 {
            return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_COMMAND);
        }
        if expected_length > max_size {
            return Err(Ctap2StatusCode::CTAP2_ERR_LARGE_BLOB_STORAGE_FULL);
        }
        self.store.init_large_blob(expected_length)
    }

    fn write_large_blob_chunk(
        &mut self,
        offset: usize,
        chunk: &[u8],
        buffer: &mut LargeBlobBuffer,
    ) -> CtapResult<()> {
        let max_size = self.customization.max_large_blob_array_size;
        if max_size == 0 {
            return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_COMMAND);
        }
        if offset.saturating_add(chunk.len()) > max_size {
            return Err(Ctap2StatusCode::CTAP2_ERR_LARGE_BLOB_STORAGE_FULL);
        }
        self.store.write_large_blob_chunk(offset, chunk, buffer)
    }

    fn get_large_blob<'a>(
        &self,
        offset: usize,
        byte_count: usize,
        buffer: Option<&'a LargeBlobBuffer>,
    ) -> CtapResult<Option<Cow<'a, [u8]>>> {
        if self.customization.max_large_blob_array_size == 0 && buffer.is_none() {
            return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_COMMAND);
        }
        self.store.get_large_blob(offset, byte_count, buffer)
    }

    fn commit_large_blob_array(&mut self, buffer: &LargeBlobBuffer) -> CtapResult<()> {
        let max_size = self.customization.max_large_blob_array_size;
        if max_size == 0 {
            return Err(Ctap2StatusCode::CTAP1_ERR_INVALID_COMMAND);
        }
        if buffer.len() > max_size {
            return Err(Ctap2StatusCode::CTAP2_ERR_LARGE_BLOB_STORAGE_FULL);
        }
        self.store.commit_large_blob_array(buffer)
    }
}

impl<P, U, R, UP, C, CR> HidConnection for DabaoskiEnv<P, U, R, UP, C, CR>
where
    P: Persist,
    U: FidoTransport,
    R: EntropySource,
    UP: PresenceProvider,
    C: ClockProvider,
    CR: Crypto,
{
    fn send(&mut self, buf: &[u8; 64], _endpoint: UsbEndpoint) -> CtapResult<()> {
        self.usb
            .send_packet(buf)
            .map_err(|_| Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE)
    }

    fn recv(&mut self, buf: &mut [u8; 64], timeout_ms: usize) -> CtapResult<RecvStatus> {
        match self.usb.recv_packet(Some(timeout_ms as u64)) {
            Ok(RecvOutcome::Packet(pkt)) => {
                *buf = pkt;
                Ok(RecvStatus::Received(UsbEndpoint::MainHid))
            }
            Ok(RecvOutcome::Timeout) => Ok(RecvStatus::Timeout),
            Err(_) => Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE),
        }
    }
}

impl<P, U, R, UP, C, CR> UserPresence for DabaoskiEnv<P, U, R, UP, C, CR>
where
    P: Persist,
    U: FidoTransport,
    R: EntropySource,
    UP: PresenceProvider,
    C: ClockProvider,
    CR: Crypto,
{
    fn check_init(&mut self) {
        self.user_presence.begin_check();
    }

    fn wait_with_timeout(
        &mut self,
        packet: &mut [u8; 64],
        timeout_ms: usize,
    ) -> UserPresenceWaitResult {
        match self.user_presence.poll_presence() {
            PresenceOutcome::Confirmed => return Ok((Ok(()), RecvStatus::Timeout)),
            PresenceOutcome::Declined => {
                return Ok((Err(UserPresenceError::Declined), RecvStatus::Timeout));
            }
            PresenceOutcome::Pending => {}
        }

        // Coordinate USB receive during presence wait so OpenSK can handle
        // CTAPHID_CANCEL and busy-channel packets cleanly.
        let recv_status = match self.usb.recv_packet(Some(timeout_ms as u64)) {
            Ok(RecvOutcome::Packet(pkt)) => {
                *packet = pkt;
                RecvStatus::Received(UsbEndpoint::MainHid)
            }
            Ok(RecvOutcome::Timeout) => RecvStatus::Timeout,
            Err(_) => return Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE),
        };

        let up_result = match self.user_presence.poll_presence() {
            PresenceOutcome::Confirmed => Ok(()),
            PresenceOutcome::Declined => Err(UserPresenceError::Declined),
            PresenceOutcome::Pending => Err(UserPresenceError::Timeout),
        };

        Ok((up_result, recv_status))
    }

    fn check_complete(&mut self) {
        self.user_presence.end_check();
    }
}

impl<P, U, R, UP, C, CR> key_store::Helper for DabaoskiEnv<P, U, R, UP, C, CR>
where
    P: Persist,
    U: FidoTransport,
    R: EntropySource,
    UP: PresenceProvider,
    C: ClockProvider,
    CR: Crypto,
{
}

impl<P, U, R, UP, C, CR> Env for DabaoskiEnv<P, U, R, UP, C, CR>
where
    P: Persist,
    U: FidoTransport,
    R: EntropySource,
    UP: PresenceProvider,
    C: ClockProvider,
    CR: Crypto,
{
    type Rng = EntropyRng<R>;
    type UserPresence = Self;
    type Persist = Self;
    type KeyStore = Self;
    type Write = NullWrite;
    type Customization = DabaoskiCustomization;
    type HidConnection = Self;
    type Clock = ClockAdapter<C>;
    type Crypto = CR;

    fn rng(&mut self) -> &mut Self::Rng {
        &mut self.rng
    }

    fn user_presence(&mut self) -> &mut Self::UserPresence {
        self
    }

    fn persist(&mut self) -> &mut Self::Persist {
        self
    }

    fn key_store(&mut self) -> &mut Self::KeyStore {
        self
    }

    fn clock(&mut self) -> &mut Self::Clock {
        &mut self.clock
    }

    fn write(&mut self) -> Self::Write {
        NullWrite
    }

    fn customization(&self) -> &Self::Customization {
        &self.customization
    }

    fn hid_connection(&mut self) -> &mut Self::HidConnection {
        self
    }

    fn boots_after_soft_reset(&self) -> bool {
        self.soft_reset
    }

    #[cfg(feature = "vendor-commands")]
    fn process_vendor_command(
        &mut self,
        bytes: &[u8],
        channel: opensk::ctap::Channel,
    ) -> Option<Vec<u8>> {
        let extra_caps = (if cfg!(feature = "ed25519") {
            dabaoski_vendor::capability_flags::CAP_ED25519
        } else {
            0
        }) | (if cfg!(any(feature = "large-blobs-2k", feature = "large-blobs-4k")) {
            dabaoski_vendor::capability_flags::CAP_LARGE_BLOBS
        } else {
            0
        }) | (if cfg!(feature = "ctap22") {
            dabaoski_vendor::capability_flags::CAP_CTAP22
        } else {
            0
        });
        let config = dabaoski_vendor::VendorConfig::default().with_extra_capabilities(extra_caps);
        dabaoski_vendor::process_vendor_command(self, bytes, channel, &config)
    }
}

/// Process a single incoming CTAPHID packet from `ctap.env().hid_connection()`
/// and transmit all generated response packets back over the same connection.
///
/// Aligns `authenticatorGetInfo` (`0x04`) `largeBlobs` / `largeBlobKey` /
/// `maxSerializedLargeBlobArray` fields with [`LargeBlobPolicy::max_large_blob_array_size`],
/// since upstream OpenSK advertises `largeBlobs: true` unconditionally.
///
/// Returns `Ok(true)` if a packet was received and processed, or `Ok(false)` on timeout.
pub fn poll_hid_once<E>(ctap: &mut opensk::Ctap<E>, timeout_ms: usize) -> CtapResult<bool>
where
    E: Env,
    E::Customization: LargeBlobPolicy,
{
    let mut packet = [0u8; 64];
    match ctap.env().hid_connection().recv(&mut packet, timeout_ms)? {
        RecvStatus::Timeout => Ok(false),
        RecvStatus::Received(UsbEndpoint::MainHid) => {
            let max_large_blob = ctap.env().customization().max_large_blob_array_size();
            let is_get_info = is_ctaphid_get_info_packet(&packet);
            let responses: Vec<[u8; 64]> = ctap
                .process_hid_packet(&packet, opensk::Transport::MainHid)
                .collect();
            let responses = if is_get_info {
                patch_get_info_hid_response(&responses, max_large_blob).unwrap_or(responses)
            } else {
                responses
            };
            for reply in responses {
                ctap.env()
                    .hid_connection()
                    .send(&reply, UsbEndpoint::MainHid)?;
            }
            Ok(true)
        }
    }
}

/// Returns `true` when `packet` is a single-frame CTAPHID_CBOR `authenticatorGetInfo` (`0x04`).
fn is_ctaphid_get_info_packet(packet: &[u8; 64]) -> bool {
    const CTAPHID_CBOR_INIT: u8 = 0x80 | 0x10;
    const CTAP2_GET_INFO: u8 = 0x04;
    packet[4] == CTAPHID_CBOR_INIT && packet[5] == 0x00 && packet[6] == 0x01 && packet[7] == CTAP2_GET_INFO
}

/// Patch the CBOR `authenticatorGetInfo` response payload inside CTAPHID reply packets
/// so `largeBlobs`, `largeBlobKey`, and `maxSerializedLargeBlobArray` match `max_large_blob`.
fn patch_get_info_hid_response(
    packets: &[[u8; 64]],
    max_large_blob: usize,
) -> Option<Vec<[u8; 64]>> {
    const CTAPHID_CBOR_INIT: u8 = 0x80 | 0x10;
    let first = packets.first()?;
    if first[4] != CTAPHID_CBOR_INIT {
        return None;
    }
    let cid: [u8; 4] = first[..4].try_into().ok()?;
    let total_len = u16::from_be_bytes([first[5], first[6]]) as usize;
    if total_len < 2 {
        return None;
    }

    let mut payload = Vec::with_capacity(total_len);
    let first_take = total_len.min(57);
    payload.extend_from_slice(&first[7..7 + first_take]);
    for (idx, cont) in packets.iter().skip(1).enumerate() {
        if cont[..4] != cid || cont[4] != idx as u8 {
            return None;
        }
        let take = (total_len - payload.len()).min(59);
        payload.extend_from_slice(&cont[5..5 + take]);
    }
    if payload.len() != total_len || payload[0] != Ctap2StatusCode::CTAP2_OK as u8 {
        return None;
    }

    let mut map = cbor::reader::read(&payload[1..]).ok()?.extract_map()?;

    if max_large_blob == 0 {
        // Remove `"largeBlobKey"` from extensions (key 2).
        if let Some((_, ext_val)) = map.iter_mut().find(|(k, _)| *k == cbor::cbor_int!(2))
            && let Some(mut exts) = ext_val.clone().extract_array()
        {
            exts.retain(|v| v != &cbor::cbor_text!("largeBlobKey"));
            *ext_val = cbor::cbor_array_vec!(exts);
        }
        // Set `"largeBlobs"` to `false` in options (key 4).
        if let Some((_, opts_val)) = map.iter_mut().find(|(k, _)| *k == cbor::cbor_int!(4))
            && let Some(mut opts) = opts_val.clone().extract_map()
        {
            if let Some((_, v)) = opts
                .iter_mut()
                .find(|(k, _)| *k == cbor::cbor_text!("largeBlobs"))
            {
                *v = cbor::cbor_bool!(false);
            }
            *opts_val = cbor::Value::map(opts);
        }
        // Omit `maxSerializedLargeBlobArray` (key 0x0B = 11) when disabled.
        map.retain(|(k, _)| *k != cbor::cbor_int!(0x0B));
    } else {
        // Advertise the exact configured `maxSerializedLargeBlobArray` cap (key 0x0B = 11).
        if let Some((_, v)) = map.iter_mut().find(|(k, _)| *k == cbor::cbor_int!(0x0B)) {
            *v = cbor::cbor_unsigned!(max_large_blob as u64);
        } else {
            map.push((cbor::cbor_int!(0x0B), cbor::cbor_unsigned!(max_large_blob as u64)));
        }
    }

    let mut new_payload = Vec::with_capacity(payload.len());
    new_payload.push(Ctap2StatusCode::CTAP2_OK as u8);
    cbor::writer::write(cbor::Value::map(map), &mut new_payload).ok()?;
    if new_payload.len() > u16::MAX as usize {
        return None;
    }

    let mut out = Vec::new();
    let mut init = [0u8; 64];
    init[..4].copy_from_slice(&cid);
    init[4] = CTAPHID_CBOR_INIT;
    init[5..7].copy_from_slice(&(new_payload.len() as u16).to_be_bytes());
    let first_chunk = new_payload.len().min(57);
    init[7..7 + first_chunk].copy_from_slice(&new_payload[..first_chunk]);
    out.push(init);

    let mut offset = first_chunk;
    let mut seq: u8 = 0;
    while offset < new_payload.len() {
        let mut cont = [0u8; 64];
        cont[..4].copy_from_slice(&cid);
        cont[4] = seq;
        let chunk = (new_payload.len() - offset).min(59);
        cont[5..5 + chunk].copy_from_slice(&new_payload[offset..offset + chunk]);
        out.push(cont);
        offset += chunk;
        seq = seq.checked_add(1)?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ManualClock;
    use crate::persist::MemPersist;
    use alloc::vec;
    use dabaoski_crypto::TestEntropy;
    use dabaoski_presence::AutoAcceptPresence;
    use dabaoski_usb::{HidPacket, MockTransport};
    use opensk::Ctap;
    use opensk::ctap::hid::CtapHid;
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
    #[cfg(feature = "ed25519")]
    const CTAP2_GET_NEXT_ASSERTION: u8 = 0x08;

    const COSE_ALG_ES256: i64 = -7;
    const COSE_ALG_EDDSA: i64 = -8;
    const COSE_ALG_ES384: i64 = -35;
    #[cfg(feature = "ed25519")]
    const COSE_KTY_OKP: i64 = 1;
    const COSE_KTY_EC2: i64 = 2;
    const COSE_CRV_P256: i64 = 1;
    const COSE_CRV_P384: i64 = 2;
    #[cfg(feature = "ed25519")]
    const COSE_CRV_ED25519: i64 = 6;

    type HostEnv<UP = AutoAcceptPresence, R = TestEntropy, CR = SoftwareCrypto> =
        DabaoskiEnv<MemPersist, MockTransport, R, UP, ManualClock, CR>;

    /// Baseline customization for legacy no-PIN unit tests so they remain green
    /// even when `--features enforce-always-uv,cred-protect-strict` are enabled.
    fn test_baseline_customization() -> DabaoskiCustomization {
        DabaoskiCustomization {
            enforce_always_uv: false,
            default_cred_protect: None,
            use_batch_attestation: false,
            ..DabaoskiCustomization::dabao_default()
        }
    }

    fn make_host_ctap() -> Ctap<HostEnv> {
        let env = DabaoskiEnv::new(
            MemPersist::new(),
            MockTransport::default(),
            TestEntropy::new(0xBA05_CAFE_2026),
            AutoAcceptPresence,
            ManualClock::new(1_000),
            test_baseline_customization(),
            false,
        );
        Ctap::new(env)
    }

    fn make_vault_host_ctap() -> Ctap<
        HostEnv<
            AutoAcceptPresence,
            dabaoski_crypto::HostVaultEntropy,
            dabaoski_crypto::VaultCrypto,
        >,
    > {
        let env = DabaoskiEnv::new(
            MemPersist::new(),
            MockTransport::default(),
            dabaoski_crypto::HostVaultEntropy,
            AutoAcceptPresence,
            ManualClock::new(1_000),
            test_baseline_customization(),
            false,
        );
        Ctap::new(env)
    }

    /// Frame a CTAPHID command and payload into 64-byte init + continuation packets.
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

    /// Push framed CTAPHID request packets into `MockTransport`, pump `Ctap`
    /// via `poll_hid_once`, and reassemble the final (non-keepalive) CTAPHID reply.
    fn ctaphid_roundtrip<UP: PresenceProvider, R: EntropySource, CR: Crypto>(
        ctap: &mut Ctap<HostEnv<UP, R, CR>>,
        cid: [u8; 4],
        cmd: u8,
        payload: &[u8],
    ) -> (u8, Vec<u8>) {
        let req_packets = frame_ctaphid_message(cid, cmd, payload);
        for pkt in req_packets {
            ctap.env().usb.push_incoming(pkt);
        }
        while poll_hid_once(ctap, 100).unwrap() {}

        // Pop packets from MockTransport::tx_log, skipping KEEPALIVE frames.
        let init_pkt = loop {
            let pkt = ctap
                .env()
                .usb
                .pop_outgoing()
                .expect("expected CTAPHID response packet");
            assert_eq!(pkt[..4], cid, "unexpected response CID");
            assert_ne!(pkt[4] & 0x80, 0, "expected init packet");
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

    /// Perform CTAPHID_INIT and return `(allocated_cid, capabilities)`.
    fn ctaphid_init<UP: PresenceProvider, R: EntropySource, CR: Crypto>(
        ctap: &mut Ctap<HostEnv<UP, R, CR>>,
    ) -> ([u8; 4], u8) {
        let nonce = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
        let (resp_cmd, resp) = ctaphid_roundtrip(ctap, BROADCAST_CID, CTAPHID_INIT, &nonce);
        assert_eq!(resp_cmd, CTAPHID_INIT);
        assert_eq!(resp.len(), 17);
        assert_eq!(&resp[..8], &nonce);
        let cid: [u8; 4] = resp[8..12].try_into().unwrap();
        assert_ne!(cid, [0, 0, 0, 0]);
        assert_ne!(cid, BROADCAST_CID);
        let caps = resp[16];
        (cid, caps)
    }

    fn send_cbor_command<UP: PresenceProvider, R: EntropySource, CR: Crypto>(
        ctap: &mut Ctap<HostEnv<UP, R, CR>>,
        cid: [u8; 4],
        ctap_cmd: u8,
        cbor_body: Option<cbor::Value>,
    ) -> (u8, Option<cbor::Value>) {
        let mut payload = vec![ctap_cmd];
        if let Some(val) = cbor_body {
            cbor::writer::write(val, &mut payload).expect("CBOR encode");
        }
        let (resp_cmd, resp) = ctaphid_roundtrip(ctap, cid, CTAPHID_CBOR, &payload);
        assert_eq!(resp_cmd, CTAPHID_CBOR);
        assert!(!resp.is_empty(), "empty CTAP2 response");
        let status = resp[0];
        let body = if resp.len() > 1 {
            Some(cbor::reader::read(&resp[1..]).expect("CBOR decode response"))
        } else {
            None
        };
        (status, body)
    }

    fn cbor_map_get(map: &[(cbor::Value, cbor::Value)], key: cbor::Value) -> Option<&cbor::Value> {
        map.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    struct ParsedMakeCredential {
        aaguid: [u8; 16],
        cred_id: Vec<u8>,
        cose_kty: i64,
        cose_alg: i64,
        cose_crv: i64,
        pub_x: Vec<u8>,
        pub_y: Vec<u8>,
    }

    fn parse_make_credential_response(resp: cbor::Value) -> ParsedMakeCredential {
        let map = resp.extract_map().expect("MakeCredential response map");
        let auth_data = cbor_map_get(&map, cbor_int!(2))
            .expect("authData")
            .clone()
            .extract_byte_string()
            .expect("authData bytes");

        // authData layout: rpIdHash(32) | flags(1) | signCount(4) | aaguid(16) | credIdLen(2) | credId | COSE pubkey
        assert!(auth_data.len() > 55, "authData too short");
        let flags = auth_data[32];
        assert_ne!(flags & 0x01, 0, "UP flag must be set");
        assert_ne!(flags & 0x40, 0, "AT flag must be set");

        let aaguid: [u8; 16] = auth_data[37..53].try_into().unwrap();
        let cred_id_len = u16::from_be_bytes([auth_data[53], auth_data[54]]) as usize;
        let cred_id = auth_data[55..55 + cred_id_len].to_vec();
        let cose_key_bytes = &auth_data[55 + cred_id_len..];
        let cose_map = cbor::reader::read(cose_key_bytes)
            .expect("COSE key CBOR")
            .extract_map()
            .expect("COSE key map");

        let cose_kty = cbor_map_get(&cose_map, cbor_int!(1))
            .expect("kty")
            .clone()
            .extract_integer()
            .expect("kty int");

        let cose_alg = cbor_map_get(&cose_map, cbor_int!(3))
            .expect("alg")
            .clone()
            .extract_integer()
            .expect("alg int");
        let cose_crv = cbor_map_get(&cose_map, cbor_int!(-1))
            .expect("crv")
            .clone()
            .extract_integer()
            .expect("crv int");
        let pub_x = cbor_map_get(&cose_map, cbor_int!(-2))
            .expect("x")
            .clone()
            .extract_byte_string()
            .expect("x bytes");
        let pub_y = if cose_kty == COSE_KTY_EC2 {
            cbor_map_get(&cose_map, cbor_int!(-3))
                .expect("y")
                .clone()
                .extract_byte_string()
                .expect("y bytes")
        } else {
            assert!(
                cbor_map_get(&cose_map, cbor_int!(-3)).is_none(),
                "OKP COSE key must not contain y coordinate (-3)"
            );
            Vec::new()
        };

        ParsedMakeCredential {
            aaguid,
            cred_id,
            cose_kty,
            cose_alg,
            cose_crv,
            pub_x,
            pub_y,
        }
    }

    fn make_credential_request(
        rp_id: &str,
        user_id: &[u8],
        alg: i64,
        resident_key: bool,
    ) -> cbor::Value {
        if resident_key {
            cbor_map! {
                1 => cbor_bytes!(vec![0xAA; 32]),
                2 => cbor_map! {
                    "id" => rp_id,
                    "name" => "Dabaoski Test RP",
                },
                3 => cbor_map! {
                    "id" => cbor_bytes!(user_id.to_vec()),
                    "name" => "alice@example.com",
                    "displayName" => "Alice",
                },
                4 => cbor_array![
                    cbor_map! {
                        "alg" => alg,
                        "type" => "public-key",
                    }
                ],
                7 => cbor_map! {
                    "rk" => true,
                },
            }
        } else {
            cbor_map! {
                1 => cbor_bytes!(vec![0xAA; 32]),
                2 => cbor_map! {
                    "id" => rp_id,
                    "name" => "Dabaoski Test RP",
                },
                3 => cbor_map! {
                    "id" => cbor_bytes!(user_id.to_vec()),
                    "name" => "alice@example.com",
                    "displayName" => "Alice",
                },
                4 => cbor_array![
                    cbor_map! {
                        "alg" => alg,
                        "type" => "public-key",
                    }
                ],
            }
        }
    }

    fn get_assertion_request(rp_id: &str, cred_id: Option<&[u8]>) -> cbor::Value {
        match cred_id {
            Some(id) => cbor_map! {
                1 => rp_id,
                2 => cbor_bytes!(vec![0xBB; 32]),
                3 => cbor_array![
                    cbor_map! {
                        "id" => cbor_bytes!(id.to_vec()),
                        "type" => "public-key",
                    }
                ],
            },
            None => cbor_map! {
                1 => rp_id,
                2 => cbor_bytes!(vec![0xBB; 32]),
            },
        }
    }

    #[test]
    fn construct_host_dabaoski_env() {
        let mut env: HostEnv = DabaoskiEnv::new(
            MemPersist::new(),
            MockTransport::default(),
            TestEntropy::new(1337),
            AutoAcceptPresence,
            ManualClock::default(),
            DabaoskiCustomization::dabao_default(),
            false,
        );
        assert!(!env.boots_after_soft_reset());
        assert_eq!(env.user_presence.poll_presence(), PresenceOutcome::Confirmed);
        assert_eq!(
            env.persist().aaguid().unwrap(),
            DabaoskiCustomization::dabao_default().aaguid
        );
    }

    #[test]
    fn end_to_end_ctap21_es256_and_es384_over_mock_transport() {
        let mut ctap = make_host_ctap();
        let expected_aaguid = DabaoskiCustomization::dabao_default().aaguid;

        // 1. CTAPHID_INIT
        let (cid, caps) = ctaphid_init(&mut ctap);
        assert_ne!(
            caps & CtapHid::<HostEnv>::CAPABILITY_CBOR,
            0,
            "CAPABILITY_CBOR must be advertised"
        );
        assert_ne!(
            caps & CtapHid::<HostEnv>::CAPABILITY_WINK,
            0,
            "CAPABILITY_WINK must be advertised"
        );

        // 2. authenticatorGetInfo (0x04)
        let (status, info_val) = send_cbor_command(&mut ctap, cid, CTAP2_GET_INFO, None);
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let info_map = info_val
            .expect("GetInfo payload")
            .extract_map()
            .expect("GetInfo CBOR map");

        // Verify versions include FIDO_2_0 and FIDO_2_1.
        let versions: Vec<alloc::string::String> = cbor_map_get(&info_map, cbor_int!(1))
            .expect("versions")
            .clone()
            .extract_array()
            .expect("versions array")
            .into_iter()
            .map(|v| v.extract_text_string().expect("version string"))
            .collect();
        assert!(versions.iter().any(|v| v == "FIDO_2_0"));
        assert!(versions.iter().any(|v| v == "FIDO_2_1"));

        // Verify AAGUID matches DabaoskiCustomization::dabao_default().aaguid.
        let aaguid = cbor_map_get(&info_map, cbor_int!(3))
            .expect("aaguid")
            .clone()
            .extract_byte_string()
            .expect("aaguid bytes");
        assert_eq!(aaguid.as_slice(), &expected_aaguid);

        // Verify algorithms list advertises both ES256 (-7) and ES384 (-35).
        let algorithms = cbor_map_get(&info_map, cbor_int!(10))
            .expect("algorithms")
            .clone()
            .extract_array()
            .expect("algorithms array");
        let alg_ids: Vec<i64> = algorithms
            .into_iter()
            .map(|entry| {
                let m = entry.extract_map().expect("algorithm entry map");
                cbor_map_get(&m, cbor_text!("alg"))
                    .expect("alg key")
                    .clone()
                    .extract_integer()
                    .expect("alg integer")
            })
            .collect();
        assert!(
            alg_ids.contains(&COSE_ALG_ES256),
            "expected ES256 (-7) in algorithms: {alg_ids:?}"
        );
        assert!(
            alg_ids.contains(&COSE_ALG_ES384),
            "expected ES384 (-35) in algorithms: {alg_ids:?}"
        );
        #[cfg(feature = "ed25519")]
        assert!(
            alg_ids.contains(&COSE_ALG_EDDSA),
            "expected EdDSA (-8) in algorithms when ed25519 feature is enabled: {alg_ids:?}"
        );
        #[cfg(not(feature = "ed25519"))]
        assert!(
            !alg_ids.contains(&COSE_ALG_EDDSA),
            "EdDSA (-8) must NOT be advertised when ed25519 feature is disabled: {alg_ids:?}"
        );

        // 3. authenticatorMakeCredential (0x01) — ES256 (-7)
        let (status, mc_es256_val) = send_cbor_command(
            &mut ctap,
            cid,
            CTAP2_MAKE_CREDENTIAL,
            Some(make_credential_request(
                "es256.example.com",
                b"user-es256",
                COSE_ALG_ES256,
                false,
            )),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let es256 = parse_make_credential_response(mc_es256_val.expect("ES256 MC response"));
        assert_eq!(es256.aaguid, expected_aaguid);
        assert_eq!(es256.cose_kty, COSE_KTY_EC2);
        assert_eq!(es256.cose_alg, COSE_ALG_ES256);
        assert_eq!(es256.cose_crv, COSE_CRV_P256);
        assert_eq!(es256.pub_x.len(), 32);
        assert_eq!(es256.pub_y.len(), 32);
        assert!(!es256.cred_id.is_empty());

        // 4. authenticatorMakeCredential (0x01) — ES384 (-35, NIST P-384)
        let (status, mc_es384_val) = send_cbor_command(
            &mut ctap,
            cid,
            CTAP2_MAKE_CREDENTIAL,
            Some(make_credential_request(
                "es384.example.com",
                b"user-es384",
                COSE_ALG_ES384,
                false,
            )),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let es384 = parse_make_credential_response(mc_es384_val.expect("ES384 MC response"));
        assert_eq!(es384.aaguid, expected_aaguid);
        assert_eq!(es384.cose_alg, COSE_ALG_ES384);
        assert_eq!(es384.cose_crv, COSE_CRV_P384);
        assert_eq!(es384.pub_x.len(), 48, "P-384 x coordinate must be 48 bytes");
        assert_eq!(es384.pub_y.len(), 48, "P-384 y coordinate must be 48 bytes");
        assert!(!es384.cred_id.is_empty());

        // 5. authenticatorGetAssertion (0x02) — ES256
        let (status, ga_es256_val) = send_cbor_command(
            &mut ctap,
            cid,
            CTAP2_GET_ASSERTION,
            Some(get_assertion_request(
                "es256.example.com",
                Some(&es256.cred_id),
            )),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let ga_es256_map = ga_es256_val
            .expect("ES256 GetAssertion response")
            .extract_map()
            .unwrap();
        let sig_es256 = cbor_map_get(&ga_es256_map, cbor_int!(3))
            .expect("signature")
            .clone()
            .extract_byte_string()
            .unwrap();
        assert!(!sig_es256.is_empty());
        assert_eq!(sig_es256[0], 0x30, "DER SEQUENCE tag for ES256 signature");
        // P-256 DER signatures are 68..=72 bytes.
        assert!(
            (68..=72).contains(&sig_es256.len()),
            "unexpected ES256 DER signature len {}",
            sig_es256.len()
        );

        // 6. authenticatorGetAssertion (0x02) — ES384
        let (status, ga_es384_val) = send_cbor_command(
            &mut ctap,
            cid,
            CTAP2_GET_ASSERTION,
            Some(get_assertion_request(
                "es384.example.com",
                Some(&es384.cred_id),
            )),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let ga_es384_map = ga_es384_val
            .expect("ES384 GetAssertion response")
            .extract_map()
            .unwrap();
        let sig_es384 = cbor_map_get(&ga_es384_map, cbor_int!(3))
            .expect("signature")
            .clone()
            .extract_byte_string()
            .unwrap();
        assert!(!sig_es384.is_empty());
        assert_eq!(sig_es384[0], 0x30, "DER SEQUENCE tag for ES384 signature");
        // P-384 DER signatures are ~100..=104 bytes.
        assert!(
            (96..=105).contains(&sig_es384.len()),
            "unexpected ES384 DER signature len {}",
            sig_es384.len()
        );
    }

    #[test]
    fn resident_es384_credential_storage_and_discovery() {
        let mut ctap = make_host_ctap();
        let (cid, _) = ctaphid_init(&mut ctap);

        assert_eq!(ctap.env().store.credential_count(), 0);
        let baseline_bytes = ctap.env().store.total_value_bytes();

        // Create a discoverable (resident) ES384 credential.
        let (status, mc_val) = send_cbor_command(
            &mut ctap,
            cid,
            CTAP2_MAKE_CREDENTIAL,
            Some(make_credential_request(
                "rk-es384.example.com",
                b"resident-user-01",
                COSE_ALG_ES384,
                true,
            )),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let parsed = parse_make_credential_response(mc_val.expect("resident ES384 MC response"));
        assert_eq!(parsed.cose_alg, COSE_ALG_ES384);
        assert_eq!(parsed.cose_crv, COSE_CRV_P384);
        assert_eq!(parsed.pub_x.len(), 48);
        assert_eq!(parsed.pub_y.len(), 48);

        // Inspect MemPersist telemetry for RRAM budget planning (Agent 2 / baosk-llj).
        assert_eq!(ctap.env().store.credential_count(), 1);
        let (es384_key, es384_len) = ctap
            .env()
            .store
            .credential_entries()
            .next()
            .map(|(k, v)| (k, v.len()))
            .expect("resident ES384 credential stored");
        let after_es384_bytes = ctap.env().store.total_value_bytes();
        assert!(es384_len > 0 && es384_len <= persist::MAX_PERSIST_VALUE_LEN);
        assert!(after_es384_bytes > baseline_bytes);

        // Also store a resident ES256 credential with identical metadata for comparison.
        let (status, _) = send_cbor_command(
            &mut ctap,
            cid,
            CTAP2_MAKE_CREDENTIAL,
            Some(make_credential_request(
                "rk-es256.example.com",
                b"resident-user-01",
                COSE_ALG_ES256,
                true,
            )),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        assert_eq!(ctap.env().store.credential_count(), 2);
        let es256_len = ctap
            .env()
            .store
            .credential_entries()
            .find(|(k, _)| *k != es384_key)
            .map(|(_, v)| v.len())
            .expect("resident ES256 credential stored");
        // P-384 private key is 48 B vs P-256 32 B (+16 B, plus CBOR length prefix).
        assert!(
            es384_len > es256_len,
            "ES384 resident credential ({es384_len} B) should exceed ES256 ({es256_len} B)"
        );

        // Authenticate WITHOUT allowList (discoverable resident key lookup).
        let (status, ga_val) = send_cbor_command(
            &mut ctap,
            cid,
            CTAP2_GET_ASSERTION,
            Some(get_assertion_request("rk-es384.example.com", None)),
        );
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        let ga_map = ga_val
            .expect("resident GetAssertion response")
            .extract_map()
            .unwrap();
        let sig = cbor_map_get(&ga_map, cbor_int!(3))
            .expect("signature")
            .clone()
            .extract_byte_string()
            .unwrap();
        assert_eq!(sig[0], 0x30);
        assert!((96..=105).contains(&sig.len()));

        let post_ga_entries = ctap.env().store.len();
        let post_ga_bytes = ctap.env().store.total_value_bytes();
        let counter_len = ctap
            .env()
            .store
            .entries()
            .get(&persist_keys::GLOBAL_SIGNATURE_COUNTER)
            .map(Vec::len)
            .unwrap_or(0);

        #[cfg(feature = "std")]
        std::eprintln!(
            "Resident credential telemetry: ES384={es384_len} B (key {es384_key}), \
             ES256={es256_len} B, delta={} B, sig_counter={counter_len} B, \
             post_ga_entries={post_ga_entries}, post_ga_total_bytes={post_ga_bytes} B",
            es384_len - es256_len
        );
    }

    #[test]
    fn user_presence_can_be_canceled_via_ctaphid_cancel() {
        /// Presence provider that always stays pending until canceled.
        struct AlwaysPendingPresence {
            begun: bool,
            ended: bool,
        }
        impl PresenceProvider for AlwaysPendingPresence {
            fn begin_check(&mut self) {
                self.begun = true;
            }
            fn poll_presence(&mut self) -> PresenceOutcome {
                PresenceOutcome::Pending
            }
            fn end_check(&mut self) {
                self.ended = true;
            }
        }

        let env: HostEnv<AlwaysPendingPresence> = DabaoskiEnv::new(
            MemPersist::new(),
            MockTransport::default(),
            TestEntropy::new(42),
            AlwaysPendingPresence {
                begun: false,
                ended: false,
            },
            ManualClock::new(0),
            test_baseline_customization(),
            false,
        );
        let mut ctap = Ctap::new(env);
        let (cid, _) = ctaphid_init(&mut ctap);

        // Queue a MakeCredential request followed immediately by CTAPHID_CANCEL
        // on the same channel; OpenSK's check_user_presence reads the CANCEL
        // packet through DabaoskiEnv::wait_with_timeout and aborts.
        let mut mc_payload = vec![CTAP2_MAKE_CREDENTIAL];
        cbor::writer::write(
            make_credential_request("cancel.example.com", b"u", COSE_ALG_ES256, false),
            &mut mc_payload,
        )
        .unwrap();
        for pkt in frame_ctaphid_message(cid, CTAPHID_CBOR, &mc_payload) {
            ctap.env().usb.push_incoming(pkt);
        }
        for pkt in frame_ctaphid_message(cid, CTAPHID_CANCEL, &[]) {
            ctap.env().usb.push_incoming(pkt);
        }

        while poll_hid_once(&mut ctap, 100).unwrap() {}

        assert!(ctap.env().user_presence.begun);
        assert!(ctap.env().user_presence.ended);

        let resp_pkt = ctap
            .env()
            .usb
            .pop_outgoing()
            .expect("expected CTAP2 cancel error packet");
        assert_eq!(resp_pkt[..4], cid);
        assert_eq!(resp_pkt[4], CTAPHID_CBOR | 0x80);
        assert_eq!(resp_pkt[7], Ctap2StatusCode::CTAP2_ERR_KEEPALIVE_CANCEL as u8);
    }

    #[test]
    fn end_to_end_ctap21_es256_and_es384_over_isolated_vault_crypto() {
        use dabaoski_crypto::{VaultWrappingKey, with_host_vault};
        use opensk::api::key_store::{CBOR_CREDENTIAL_ID_SIZE, CredentialSource, KeyStore};
        use opensk::api::private_key::PrivateKey;
        use opensk::ctap::data_formats::{CredentialProtectionPolicy, SignatureAlgorithm};

        let vault_key = VaultWrappingKey::new([0xC7; 32]);
        let (es256_cred_id, es384_cred_id, saved_store) =
            with_host_vault(vault_key.clone(), 0xBA05_A001, || {
                let mut ctap = make_vault_host_ctap();
                let (cid, _) = ctaphid_init(&mut ctap);

                // 1. Verify KeyStore::wrap_credential fits 60 B (ES256) and 76 B (ES384)
                //    opaque handles PLUS maximum 64-byte credBlob inside CBOR_CREDENTIAL_ID_SIZE (241 B).
                for alg in [SignatureAlgorithm::Es256, SignatureAlgorithm::Es384] {
                    let pk = PrivateKey::new(ctap.env(), alg).unwrap();
                    let source = CredentialSource {
                        wrapped_private_key: pk.to_cbor(),
                        rp_id_hash: [0x55; 32],
                        cred_protect_policy: Some(
                            CredentialProtectionPolicy::UserVerificationRequired,
                        ),
                        cred_blob: Some(vec![0xBB; 64]),
                    };
                    let wrapped_id = ctap.env().key_store().wrap_credential(source).unwrap();
                    assert_eq!(
                        wrapped_id.len(),
                        CBOR_CREDENTIAL_ID_SIZE,
                        "wrapped credential ID must match CBOR_CREDENTIAL_ID_SIZE (241 B) for {alg:?}"
                    );
                    let unwrapped = ctap
                        .env()
                        .key_store()
                        .unwrap_credential(&wrapped_id, &[0x55; 32])
                        .unwrap()
                        .expect("unwrap_credential must succeed");
                    let restored = PrivateKey::<
                        HostEnv<
                            AutoAcceptPresence,
                            dabaoski_crypto::HostVaultEntropy,
                            dabaoski_crypto::VaultCrypto,
                        >,
                    >::from_cbor(unwrapped.wrapped_private_key)
                    .unwrap();
                    assert_eq!(restored.export(), pk.export());
                }

                // 2. Non-resident ES256 MakeCredential + GetAssertion via VaultCrypto
                let (status, mc256) = send_cbor_command(
                    &mut ctap,
                    cid,
                    CTAP2_MAKE_CREDENTIAL,
                    Some(make_credential_request(
                        "vault-es256.example.com",
                        b"vault-u256",
                        COSE_ALG_ES256,
                        false,
                    )),
                );
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let p256 = parse_make_credential_response(mc256.unwrap());
                assert_eq!(p256.cred_id.len(), CBOR_CREDENTIAL_ID_SIZE);
                assert_eq!(p256.pub_x.len(), 32);
                assert_eq!(p256.pub_y.len(), 32);

                let (status, ga256) = send_cbor_command(
                    &mut ctap,
                    cid,
                    CTAP2_GET_ASSERTION,
                    Some(get_assertion_request(
                        "vault-es256.example.com",
                        Some(&p256.cred_id),
                    )),
                );
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let ga256_map = ga256.unwrap().extract_map().unwrap();
                let sig256 = cbor_map_get(&ga256_map, cbor_int!(3))
                    .unwrap()
                    .clone()
                    .extract_byte_string()
                    .unwrap();
                assert_eq!(sig256[0], 0x30);
                assert!((68..=72).contains(&sig256.len()));

                // 3. Resident ES384 MakeCredential + discoverable GetAssertion via VaultCrypto
                let (status, mc384) = send_cbor_command(
                    &mut ctap,
                    cid,
                    CTAP2_MAKE_CREDENTIAL,
                    Some(make_credential_request(
                        "vault-es384.example.com",
                        b"vault-u384",
                        COSE_ALG_ES384,
                        true,
                    )),
                );
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let p384 = parse_make_credential_response(mc384.unwrap());
                assert_eq!(p384.cose_alg, COSE_ALG_ES384);
                assert_eq!(p384.cose_crv, COSE_CRV_P384);
                assert_eq!(p384.pub_x.len(), 48);
                assert_eq!(p384.pub_y.len(), 48);

                let (status, ga384) = send_cbor_command(
                    &mut ctap,
                    cid,
                    CTAP2_GET_ASSERTION,
                    Some(get_assertion_request("vault-es384.example.com", None)),
                );
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let ga384_map = ga384.unwrap().extract_map().unwrap();
                let sig384 = cbor_map_get(&ga384_map, cbor_int!(3))
                    .unwrap()
                    .clone()
                    .extract_byte_string()
                    .unwrap();
                assert_eq!(sig384[0], 0x30);
                assert!((96..=105).contains(&sig384.len()));

                (p256.cred_id, p384.cred_id, ctap.env().store.clone())
            });

        // 4. Simulated reboot with the SAME vault key: both credentials still sign!
        with_host_vault(vault_key, 0xBA05_A002, || {
            let env: HostEnv<
                AutoAcceptPresence,
                dabaoski_crypto::HostVaultEntropy,
                dabaoski_crypto::VaultCrypto,
            > = DabaoskiEnv::new(
                saved_store.clone(),
                MockTransport::default(),
                dabaoski_crypto::HostVaultEntropy,
                AutoAcceptPresence,
                ManualClock::new(2_000),
                test_baseline_customization(),
                false,
            );
            let mut ctap = Ctap::new(env);
            let (cid, _) = ctaphid_init(&mut ctap);

            let (status, _) = send_cbor_command(
                &mut ctap,
                cid,
                CTAP2_GET_ASSERTION,
                Some(get_assertion_request(
                    "vault-es256.example.com",
                    Some(&es256_cred_id),
                )),
            );
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);

            let (status, _) = send_cbor_command(
                &mut ctap,
                cid,
                CTAP2_GET_ASSERTION,
                Some(get_assertion_request(
                    "vault-es384.example.com",
                    Some(&es384_cred_id),
                )),
            );
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        });

        // 5. Wrong chip/vault wrapping key: opaque handles fail AEAD auth cleanly!
        with_host_vault(VaultWrappingKey::new([0xFF; 32]), 0xBA05_A003, || {
            let env: HostEnv<
                AutoAcceptPresence,
                dabaoski_crypto::HostVaultEntropy,
                dabaoski_crypto::VaultCrypto,
            > = DabaoskiEnv::new(
                saved_store,
                MockTransport::default(),
                dabaoski_crypto::HostVaultEntropy,
                AutoAcceptPresence,
                ManualClock::new(3_000),
                test_baseline_customization(),
                false,
            );
            let mut ctap = Ctap::new(env);
            let (cid, _) = ctaphid_init(&mut ctap);

            let (status, _) = send_cbor_command(
                &mut ctap,
                cid,
                CTAP2_GET_ASSERTION,
                Some(get_assertion_request(
                    "vault-es256.example.com",
                    Some(&es256_cred_id),
                )),
            );
            assert_ne!(
                status,
                Ctap2StatusCode::CTAP2_OK as u8,
                "wrong vault wrapping key must reject wrapped ES256 handle"
            );
        });
    }

    #[cfg(feature = "ed25519")]
    #[test]
    fn end_to_end_openssh_ed25519_sk_and_ecdsa_sk_over_vault_crypto() {
        use dabaoski_crypto::{VaultWrappingKey, with_host_vault};
        use opensk::api::key_store::{CBOR_CREDENTIAL_ID_SIZE, CredentialSource, KeyStore};
        use opensk::api::private_key::PrivateKey;
        use opensk::ctap::data_formats::{CredentialProtectionPolicy, SignatureAlgorithm};
        use p256::ecdsa::signature::Verifier as _;

        type VaultEnv = HostEnv<
            AutoAcceptPresence,
            dabaoski_crypto::HostVaultEntropy,
            dabaoski_crypto::VaultCrypto,
        >;

        const SSH_RP_ID: &str = "ssh:";
        const CLIENT_DATA_HASH: [u8; 32] = [0xBB; 32];

        fn verify_ed25519_assertion(
            pub_x: &[u8],
            ga_map: &[(cbor::Value, cbor::Value)],
        ) {
            let auth_data = cbor_map_get(ga_map, cbor_int!(2))
                .expect("authData")
                .clone()
                .extract_byte_string()
                .unwrap();
            let sig_bytes = cbor_map_get(ga_map, cbor_int!(3))
                .expect("signature")
                .clone()
                .extract_byte_string()
                .unwrap();
            assert_eq!(sig_bytes.len(), 64, "Ed25519 signature must be 64 bytes");

            let mut signed = Vec::with_capacity(auth_data.len() + CLIENT_DATA_HASH.len());
            signed.extend_from_slice(&auth_data);
            signed.extend_from_slice(&CLIENT_DATA_HASH);

            let pk = ed25519_compact::PublicKey::from_slice(pub_x).unwrap();
            let sig = ed25519_compact::Signature::from_slice(&sig_bytes).unwrap();
            pk.verify(&signed, &sig)
                .expect("independent Ed25519 verification over authData || clientDataHash failed");

            // Flipping 1 bit of signed payload must fail verification.
            let mut bad_signed = signed;
            bad_signed[0] ^= 0x01;
            assert!(pk.verify(&bad_signed, &sig).is_err());
        }

        fn verify_ecdsa_p256_assertion(
            pub_x: &[u8],
            pub_y: &[u8],
            ga_map: &[(cbor::Value, cbor::Value)],
        ) {
            let auth_data = cbor_map_get(ga_map, cbor_int!(2))
                .expect("authData")
                .clone()
                .extract_byte_string()
                .unwrap();
            let sig_bytes = cbor_map_get(ga_map, cbor_int!(3))
                .expect("signature")
                .clone()
                .extract_byte_string()
                .unwrap();
            assert_eq!(sig_bytes[0], 0x30, "ES256 DER SEQUENCE tag");

            let mut signed = Vec::with_capacity(auth_data.len() + CLIENT_DATA_HASH.len());
            signed.extend_from_slice(&auth_data);
            signed.extend_from_slice(&CLIENT_DATA_HASH);

            let x_arr: [u8; 32] = pub_x.try_into().unwrap();
            let y_arr: [u8; 32] = pub_y.try_into().unwrap();
            let sec1 =
                p256::Sec1Point::from_affine_coordinates((&x_arr).into(), (&y_arr).into(), false);
            let vk = p256::ecdsa::VerifyingKey::from_sec1_point(&sec1).unwrap();
            let sig = p256::ecdsa::Signature::from_der(&sig_bytes).unwrap();
            vk.verify(&signed, &sig)
                .expect("independent ES256 verification over authData || clientDataHash failed");

            let mut bad_signed = signed;
            bad_signed[0] ^= 0x01;
            assert!(vk.verify(&bad_signed, &sig).is_err());
        }

        let vault_key = VaultWrappingKey::new([0xED; 32]);
        let (non_rk_ed_cred, rk_ed_pub, saved_store) =
            with_host_vault(vault_key.clone(), 0x5548_2551, || {
                let mut ctap = make_vault_host_ctap();
                let (cid, _) = ctaphid_init(&mut ctap);

                // 1. GetInfo advertises EdDSA (-8) alongside ES256 (-7) and ES384 (-35).
                let (status, info_val) = send_cbor_command(&mut ctap, cid, CTAP2_GET_INFO, None);
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let info_map = info_val.unwrap().extract_map().unwrap();
                let alg_ids: Vec<i64> = cbor_map_get(&info_map, cbor_int!(10))
                    .expect("algorithms")
                    .clone()
                    .extract_array()
                    .unwrap()
                    .into_iter()
                    .map(|entry| {
                        let m = entry.extract_map().unwrap();
                        cbor_map_get(&m, cbor_text!("alg"))
                            .unwrap()
                            .clone()
                            .extract_integer()
                            .unwrap()
                    })
                    .collect();
                assert!(alg_ids.contains(&COSE_ALG_ES256), "missing ES256: {alg_ids:?}");
                assert!(alg_ids.contains(&COSE_ALG_ES384), "missing ES384: {alg_ids:?}");
                assert!(alg_ids.contains(&COSE_ALG_EDDSA), "missing EdDSA (-8): {alg_ids:?}");

                // 2. Credential wrapping + cross-algorithm handle tampering checks.
                let ed_pk = PrivateKey::new(ctap.env(), SignatureAlgorithm::Eddsa).unwrap();
                let es256_pk = PrivateKey::new(ctap.env(), SignatureAlgorithm::Es256).unwrap();
                assert_eq!(ed_pk.export().len(), dabaoski_crypto::api::WRAPPED_ED25519_HANDLE_LEN);
                assert!(
                    PrivateKey::<VaultEnv>::from_raw(SignatureAlgorithm::Es256, &ed_pk.export())
                        .is_err(),
                    "Ed25519 handle must be rejected when imported as ES256"
                );
                assert!(
                    PrivateKey::<VaultEnv>::from_raw(SignatureAlgorithm::Eddsa, &es256_pk.export())
                        .is_err(),
                    "ES256 handle must be rejected when imported as Ed25519"
                );
                let wrapped_id = ctap
                    .env()
                    .key_store()
                    .wrap_credential(CredentialSource {
                        wrapped_private_key: ed_pk.to_cbor(),
                        rp_id_hash: [0x22; 32],
                        cred_protect_policy: Some(
                            CredentialProtectionPolicy::UserVerificationRequired,
                        ),
                        cred_blob: Some(vec![0xCC; 64]),
                    })
                    .unwrap();
                assert_eq!(wrapped_id.len(), CBOR_CREDENTIAL_ID_SIZE);

                // 3. OpenSSH non-resident `ed25519-sk` (rp.id = "ssh:", alg = -8, rk = false)
                let (status, mc_ed_val) = send_cbor_command(
                    &mut ctap,
                    cid,
                    CTAP2_MAKE_CREDENTIAL,
                    Some(make_credential_request(
                        SSH_RP_ID,
                        b"ssh-nonrk-ed25519",
                        COSE_ALG_EDDSA,
                        false,
                    )),
                );
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let non_rk_ed = parse_make_credential_response(mc_ed_val.unwrap());
                assert_eq!(non_rk_ed.cose_kty, COSE_KTY_OKP);
                assert_eq!(non_rk_ed.cose_alg, COSE_ALG_EDDSA);
                assert_eq!(non_rk_ed.cose_crv, COSE_CRV_ED25519);
                assert_eq!(non_rk_ed.pub_x.len(), 32);
                assert!(non_rk_ed.pub_y.is_empty());
                assert_eq!(non_rk_ed.cred_id.len(), CBOR_CREDENTIAL_ID_SIZE);

                let (status, ga_ed_val) = send_cbor_command(
                    &mut ctap,
                    cid,
                    CTAP2_GET_ASSERTION,
                    Some(get_assertion_request(SSH_RP_ID, Some(&non_rk_ed.cred_id))),
                );
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let ga_ed_map = ga_ed_val.unwrap().extract_map().unwrap();
                verify_ed25519_assertion(&non_rk_ed.pub_x, &ga_ed_map);

                // 4. OpenSSH non-resident `ecdsa-sk` (rp.id = "ssh:", alg = -7, rk = false)
                let (status, mc_ec_val) = send_cbor_command(
                    &mut ctap,
                    cid,
                    CTAP2_MAKE_CREDENTIAL,
                    Some(make_credential_request(
                        SSH_RP_ID,
                        b"ssh-nonrk-ecdsa",
                        COSE_ALG_ES256,
                        false,
                    )),
                );
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let non_rk_ec = parse_make_credential_response(mc_ec_val.unwrap());
                assert_eq!(non_rk_ec.cose_kty, COSE_KTY_EC2);
                assert_eq!(non_rk_ec.cose_alg, COSE_ALG_ES256);
                assert_eq!(non_rk_ec.cose_crv, COSE_CRV_P256);
                assert_eq!(non_rk_ec.pub_x.len(), 32);
                assert_eq!(non_rk_ec.pub_y.len(), 32);

                let (status, ga_ec_val) = send_cbor_command(
                    &mut ctap,
                    cid,
                    CTAP2_GET_ASSERTION,
                    Some(get_assertion_request(SSH_RP_ID, Some(&non_rk_ec.cred_id))),
                );
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let ga_ec_map = ga_ec_val.unwrap().extract_map().unwrap();
                verify_ecdsa_p256_assertion(&non_rk_ec.pub_x, &non_rk_ec.pub_y, &ga_ec_map);

                // 5. OpenSSH discoverable (resident) `ed25519-sk` + `ecdsa-sk` under rp.id = "ssh:"
                let (status, rk_ed_val) = send_cbor_command(
                    &mut ctap,
                    cid,
                    CTAP2_MAKE_CREDENTIAL,
                    Some(make_credential_request(
                        SSH_RP_ID,
                        b"openssh-resident-ed25519-sk",
                        COSE_ALG_EDDSA,
                        true,
                    )),
                );
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let rk_ed = parse_make_credential_response(rk_ed_val.unwrap());
                assert_eq!(rk_ed.cose_kty, COSE_KTY_OKP);
                assert_eq!(rk_ed.cose_alg, COSE_ALG_EDDSA);
                assert_eq!(rk_ed.cose_crv, COSE_CRV_ED25519);
                assert_eq!(rk_ed.pub_x.len(), 32);

                let (status, rk_ec_val) = send_cbor_command(
                    &mut ctap,
                    cid,
                    CTAP2_MAKE_CREDENTIAL,
                    Some(make_credential_request(
                        SSH_RP_ID,
                        b"openssh-resident-ecdsa-sk",
                        COSE_ALG_ES256,
                        true,
                    )),
                );
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let rk_ec = parse_make_credential_response(rk_ec_val.unwrap());
                assert_eq!(rk_ec.cose_kty, COSE_KTY_EC2);
                assert_eq!(rk_ec.cose_alg, COSE_ALG_ES256);
                assert_eq!(ctap.env().store.credential_count(), 2);

                // Discoverable GetAssertion without allowList returns both resident keys
                // via GetAssertion (numberOfCredentials = 2) + GetNextAssertion (0x08).
                let (status, ga1_val) = send_cbor_command(
                    &mut ctap,
                    cid,
                    CTAP2_GET_ASSERTION,
                    Some(get_assertion_request(SSH_RP_ID, None)),
                );
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let ga1_map = ga1_val.unwrap().extract_map().unwrap();
                let num_creds = cbor_map_get(&ga1_map, cbor_int!(5))
                    .expect("numberOfCredentials")
                    .clone()
                    .extract_integer()
                    .unwrap();
                assert_eq!(num_creds, 2);

                let (status, ga2_val) =
                    send_cbor_command(&mut ctap, cid, CTAP2_GET_NEXT_ASSERTION, None);
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let ga2_map = ga2_val.unwrap().extract_map().unwrap();

                let mut verified_ed = false;
                let mut verified_ec = false;
                for ga_map in [&ga1_map, &ga2_map] {
                    let cred_desc = cbor_map_get(ga_map, cbor_int!(1))
                        .expect("credential descriptor")
                        .clone()
                        .extract_map()
                        .unwrap();
                    let returned_id = cbor_map_get(&cred_desc, cbor_text!("id"))
                        .expect("cred id")
                        .clone()
                        .extract_byte_string()
                        .unwrap();
                    if returned_id == rk_ed.cred_id {
                        verify_ed25519_assertion(&rk_ed.pub_x, ga_map);
                        verified_ed = true;
                    } else if returned_id == rk_ec.cred_id {
                        verify_ecdsa_p256_assertion(&rk_ec.pub_x, &rk_ec.pub_y, ga_map);
                        verified_ec = true;
                    } else {
                        panic!("unexpected resident credential ID returned for ssh:");
                    }
                }
                assert!(verified_ed && verified_ec);

                (non_rk_ed, rk_ed, ctap.env().store.clone())
            });

        // 6. Simulated reboot with same vault key: both non-resident and resident ed25519-sk sign & verify!
        with_host_vault(vault_key, 0x5548_2552, || {
            let env: VaultEnv = DabaoskiEnv::new(
                saved_store.clone(),
                MockTransport::default(),
                dabaoski_crypto::HostVaultEntropy,
                AutoAcceptPresence,
                ManualClock::new(2_000),
                test_baseline_customization(),
                false,
            );
            let mut ctap = Ctap::new(env);
            let (cid, _) = ctaphid_init(&mut ctap);

            let (status, ga_non_rk) = send_cbor_command(
                &mut ctap,
                cid,
                CTAP2_GET_ASSERTION,
                Some(get_assertion_request(SSH_RP_ID, Some(&non_rk_ed_cred.cred_id))),
            );
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
            verify_ed25519_assertion(
                &non_rk_ed_cred.pub_x,
                &ga_non_rk.unwrap().extract_map().unwrap(),
            );

            let (status, ga_rk) = send_cbor_command(
                &mut ctap,
                cid,
                CTAP2_GET_ASSERTION,
                Some(get_assertion_request(SSH_RP_ID, Some(&rk_ed_pub.cred_id))),
            );
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
            verify_ed25519_assertion(
                &rk_ed_pub.pub_x,
                &ga_rk.unwrap().extract_map().unwrap(),
            );
        });

        // 7. Wrong vault key rejects wrapped Ed25519 handle cleanly.
        with_host_vault(VaultWrappingKey::new([0x11; 32]), 0x5548_2553, || {
            let env: VaultEnv = DabaoskiEnv::new(
                saved_store,
                MockTransport::default(),
                dabaoski_crypto::HostVaultEntropy,
                AutoAcceptPresence,
                ManualClock::new(3_000),
                test_baseline_customization(),
                false,
            );
            let mut ctap = Ctap::new(env);
            let (cid, _) = ctaphid_init(&mut ctap);

            let (status, _) = send_cbor_command(
                &mut ctap,
                cid,
                CTAP2_GET_ASSERTION,
                Some(get_assertion_request(SSH_RP_ID, Some(&non_rk_ed_cred.cred_id))),
            );
            assert_ne!(
                status,
                Ctap2StatusCode::CTAP2_OK as u8,
                "wrong vault wrapping key must reject wrapped Ed25519 handle"
            );
        });
    }

    #[cfg(feature = "ctap22")]
    #[test]
    fn dabaoski_env_exposes_ctap22_capabilities_matching_features() {
        let env = DabaoskiEnv::<_, _, _, _, _, SoftwareCrypto>::new(
            MemPersist::new(),
            MockTransport::default(),
            TestEntropy::new(0xC7A2_0001),
            AutoAcceptPresence,
            ManualClock::new(1_000),
            DabaoskiCustomization::dabao_default(),
            false,
        );
        let caps = env.ctap22_capabilities();
        assert_eq!(caps.version(), dabaoski_ctap22::FIDO_2_2_VERSION);
        assert_eq!(caps.hmac_secret_mc, cfg!(feature = "ctap22-hmac-secret-mc"));
        assert_eq!(
            caps.third_party_payment,
            cfg!(feature = "ctap22-third-party-payment")
        );
        assert_eq!(
            caps.pin_complexity_policy.is_some(),
            cfg!(feature = "ctap22-pin-complexity")
        );

        #[cfg(feature = "ctap22-pin-complexity")]
        {
            let policy = env.pin_complexity_policy();
            assert_eq!(
                policy.min_pin_length,
                env.customization.default_min_pin_length
            );
            assert!(policy.validate_pin("Abc123").is_ok());
            #[cfg(feature = "ctap22-pin-forbid-trivial")]
            {
                assert!(policy.validate_pin("111111").is_err());
                assert!(policy.validate_pin("123456").is_err());
            }
            #[cfg(feature = "ctap22-pin-min-classes-2")]
            {
                assert!(policy.validate_pin("135792").is_err());
            }
        }
    }

    #[cfg(feature = "ctap22-hmac-secret-mc")]
    #[test]
    fn ctap22_hmac_secret_mc_over_vault_crypto_matches_opensk_get_assertion_prf() {
        use dabaoski_crypto::{VaultCrypto, VaultWrappingKey, with_host_vault};
        use dabaoski_ctap22::hmac_secret_mc::{
            EcdhP256CoseKey, decrypt_hmac_secret_output, encapsulate_hmac_secret_input,
        };
        use opensk::api::crypto::ecdh::{Ecdh, SecretKey as _};
        use opensk::api::crypto::sha256::Sha256 as _;
        use opensk::api::key_store::KeyStore as _;
        use opensk::api::private_key::PrivateKey;
        use opensk::ctap::data_formats::PinUvAuthProtocol;

        const CTAP2_CLIENT_PIN: u8 = 0x06;
        const RP_ID: &str = "prf.dabaoski.example";

        type VaultEnv = HostEnv<
            AutoAcceptPresence,
            dabaoski_crypto::HostVaultEntropy,
            VaultCrypto,
        >;

        let vault_key = VaultWrappingKey::new([0xC2; 32]);
        with_host_vault(vault_key, 0xC7A2_2026, || {
            let mut ctap = make_vault_host_ctap();
            // This test explicitly exercises both PIN/UV Protocol V1 and V2 parity
            // even when compiled under `--features strict-pin-v2`.
            ctap.env().customization.allows_pin_protocol_v1 = true;
            let (cid, _) = ctaphid_init(&mut ctap);

            // 1. Create a real ES256 credential with `"hmac-secret": true` via CTAP2 MakeCredential.
            let mc_req = cbor_map! {
                1 => cbor_bytes!(vec![0xAB; 32]),
                2 => cbor_map! {
                    "id" => RP_ID,
                    "name" => "PRF Test RP",
                },
                3 => cbor_map! {
                    "id" => cbor_bytes!(b"prf-user-01".to_vec()),
                    "name" => "prf@example.com",
                    "displayName" => "PRF User",
                },
                4 => cbor_array![
                    cbor_map! {
                        "alg" => COSE_ALG_ES256,
                        "type" => "public-key",
                    }
                ],
                6 => cbor_map! {
                    "hmac-secret" => true,
                },
            };
            let (status, mc_resp) =
                send_cbor_command(&mut ctap, cid, CTAP2_MAKE_CREDENTIAL, Some(mc_req));
            assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);

            let mc_map = mc_resp.unwrap().extract_map().unwrap();
            let mc_auth_data = cbor_map_get(&mc_map, cbor_int!(2))
                .expect("authData")
                .clone()
                .extract_byte_string()
                .unwrap();
            assert_ne!(mc_auth_data[32] & 0x80, 0, "ED flag must be set for hmac-secret");
            let cred_id_len = u16::from_be_bytes([mc_auth_data[53], mc_auth_data[54]]) as usize;
            let cred_id = mc_auth_data[55..55 + cred_id_len].to_vec();

            // 2. Unwrap the credential using DabaoskiEnv's KeyStore to obtain the wrapped private key bytes
            //    exactly as OpenSK passes them into `generate_cred_random`.
            let rp_id_hash = <VaultCrypto as Crypto>::Sha256::digest(RP_ID.as_bytes());
            let cred_source = ctap
                .env()
                .unwrap_credential(&cred_id, &rp_id_hash)
                .unwrap()
                .expect("unwrapped credential");
            let priv_key = PrivateKey::<VaultEnv>::from_cbor(cred_source.wrapped_private_key)
                .expect("valid wrapped private key");
            let wrapped_priv_bytes = priv_key.export();

            let salt1 = [0x19u8; 32];
            let salt2 = [0x84u8; 32];

            // Ephemeral keypairs created via isolated VaultCrypto ECDH.
            type VaultEcdhSk = <<VaultCrypto as Crypto>::Ecdh as Ecdh>::SecretKey;
            let mut client_rng = crate::rng::EntropyRng::new(TestEntropy::new(0x1234_5678));
            let plat_sk = VaultEcdhSk::random(&mut client_rng);
            let auth_sk_mc = VaultEcdhSk::random(&mut client_rng);
            let auth_pk_mc =
                EcdhP256CoseKey::from_ecdh_public_key::<VaultCrypto>(&auth_sk_mc.public_key());

            for protocol in [PinUvAuthProtocol::V1, PinUvAuthProtocol::V2] {
                // Fetch OpenSK's live ClientPIN keyAgreement public key for this protocol.
                let ka_req = cbor_map! {
                    1 => protocol as u64,
                    2 => 2u64, // GetKeyAgreement
                };
                let (status, ka_resp) =
                    send_cbor_command(&mut ctap, cid, CTAP2_CLIENT_PIN, Some(ka_req));
                assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
                let ka_map = ka_resp.unwrap().extract_map().unwrap();
                let auth_pk_live = EcdhP256CoseKey::try_from(
                    cbor_map_get(&ka_map, cbor_int!(1))
                        .expect("keyAgreement")
                        .clone(),
                )
                .expect("valid authenticator keyAgreement COSE key");

                for maybe_salt2 in [None, Some(&salt2)] {
                    // A. Run `dabaoski-ctap22` `hmac-secret-mc` over isolated `VaultCrypto` (has_uv = false).
                    let mc_input = encapsulate_hmac_secret_input::<VaultCrypto, _>(
                        &plat_sk,
                        &auth_pk_mc,
                        &mut client_rng,
                        protocol,
                        &salt1,
                        maybe_salt2,
                        false,
                    )
                    .unwrap();
                    let mc_enc_out = ctap
                        .env()
                        .evaluate_hmac_secret_mc(
                            &auth_sk_mc,
                            &mc_input,
                            &wrapped_priv_bytes,
                            false,
                        )
                        .expect("evaluate_hmac_secret_mc over VaultCrypto");
                    let (mc_out1, mc_out2) = decrypt_hmac_secret_output::<VaultCrypto>(
                        &plat_sk,
                        &auth_pk_mc,
                        protocol,
                        &mc_enc_out,
                    )
                    .unwrap();

                    // B. Run OpenSK's CTAP2 `GetAssertion` with `hmac-secret` over CTAPHID.
                    let ga_hmac_input = encapsulate_hmac_secret_input::<VaultCrypto, _>(
                        &plat_sk,
                        &auth_pk_live,
                        &mut client_rng,
                        protocol,
                        &salt1,
                        maybe_salt2,
                        false,
                    )
                    .unwrap();
                    let ga_req = cbor_map! {
                        1 => RP_ID,
                        2 => cbor_bytes!(vec![0xCD; 32]),
                        3 => cbor_array![
                            cbor_map! {
                                "id" => cbor_bytes!(cred_id.clone()),
                                "type" => "public-key",
                            }
                        ],
                        4 => cbor_map! {
                            "hmac-secret" => ga_hmac_input.to_cbor(),
                        },
                    };
                    let (status, ga_resp) =
                        send_cbor_command(&mut ctap, cid, CTAP2_GET_ASSERTION, Some(ga_req));
                    assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);

                    let ga_map = ga_resp.unwrap().extract_map().unwrap();
                    let ga_auth_data = cbor_map_get(&ga_map, cbor_int!(2))
                        .expect("GetAssertion authData")
                        .clone()
                        .extract_byte_string()
                        .unwrap();
                    assert_ne!(
                        ga_auth_data[32] & 0x80,
                        0,
                        "GetAssertion authData must set ED flag"
                    );
                    let ext_map = cbor::reader::read(&ga_auth_data[37..])
                        .expect("GetAssertion extensions CBOR")
                        .extract_map()
                        .unwrap();
                    let ga_enc_out = cbor_map_get(&ext_map, cbor_text!("hmac-secret"))
                        .expect("hmac-secret output")
                        .clone()
                        .extract_byte_string()
                        .unwrap();
                    let (ga_out1, ga_out2) = decrypt_hmac_secret_output::<VaultCrypto>(
                        &plat_sk,
                        &auth_pk_live,
                        protocol,
                        &ga_enc_out,
                    )
                    .unwrap();

                    // C. Exact 32-byte PRF parity!
                    assert_eq!(
                        mc_out1, ga_out1,
                        "hmac-secret-mc output1 must match OpenSK GetAssertion hmac-secret ({protocol:?})"
                    );
                    assert_eq!(
                        mc_out2, ga_out2,
                        "hmac-secret-mc output2 must match OpenSK GetAssertion hmac-secret ({protocol:?})"
                    );

                    // D. Verify UV separation (`CredRandomWithUV != CredRandomWithoutUV`).
                    let mc_uv_enc_out = ctap
                        .env()
                        .evaluate_hmac_secret_mc(
                            &auth_sk_mc,
                            &mc_input,
                            &wrapped_priv_bytes,
                            true,
                        )
                        .expect("evaluate_hmac_secret_mc with UV");
                    let (mc_uv_out1, _) = decrypt_hmac_secret_output::<VaultCrypto>(
                        &plat_sk,
                        &auth_pk_mc,
                        protocol,
                        &mc_uv_enc_out,
                    )
                    .unwrap();
                    assert_ne!(
                        mc_uv_out1, mc_out1,
                        "CredRandomWithUV must produce a distinct PRF key from CredRandomWithoutUV"
                    );
                }
            }
        });
    }
}
