//! Isolated `no_std + alloc` vendor CTAP2 command suite (`0x40..=0x7F`) for Dabaoski.
//!
//! Plugs cleanly into [`opensk::env::Env::process_vendor_command`] without modifying
//! upstream OpenSK's CBOR command handling. OpenSK uses `0x40` for its firmware
//! Configure command and `0x41` for its legacy Credential Management alias.
//!
//! - **`0x44` (`VENDOR_CMD_TELEMETRY`, feature `telemetry`)**: Read-only non-secret
//!   device info (firmware version, active capability bitflags, AAGUID, attestation
//!   provisioned state, stored resident credential count, total KV entries). Zero
//!   secret material is ever read or exposed.
//! - **`0x43` (`VENDOR_CMD_PROVISION_ATTESTATION`, feature `provisioning`)**: Lock-once
//!   provisioning of OpenSK persistent keys `1..=4` (`ATTESTATION_PRIVATE_KEY`,
//!   `ATTESTATION_CERTIFICATE`, `AAGUID`, `ATTESTATION_ID`), surviving CTAP2 `Reset`
//!   (`0x07`). Refuses overwrite with `CTAP2_ERR_NOT_ALLOWED` once provisioned unless
//!   the explicit development-only feature `provisioning-dev-unlock` is enabled.
//! - **`0x42` (`VENDOR_CMD_RAW_SIGN`, feature `raw-sign`)**: Domain-separated raw
//!   ES256 (`-7`) / ES384 (`-35`) signing for non-WebAuthn CLI tools. Prepends the
//!   fixed `"baosk-raw-v1:"` domain prefix (making WebAuthn `authData || clientDataHash`
//!   collision infeasible), mandates explicit User Presence confirmation via
//!   `env.user_presence()`, and delegates signing through `E::Crypto` (running inside
//!   isolated `dabaoski-crypto-svc` on Dabao).

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

#[cfg(feature = "provisioning")]
pub mod provisioning;
#[cfg(feature = "raw-sign")]
pub mod raw_sign;
#[cfg(feature = "telemetry")]
pub mod telemetry;

#[cfg(any(feature = "telemetry", feature = "provisioning", feature = "raw-sign"))]
use alloc::vec;
use alloc::vec::Vec;
use opensk::ctap::Channel;
#[cfg(any(feature = "telemetry", feature = "provisioning", feature = "raw-sign"))]
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
use opensk::env::Env;
#[cfg(any(feature = "telemetry", feature = "provisioning", feature = "raw-sign"))]
use sk_cbor as cbor;

/// First CTAP2 vendor-reserved command byte (`0x40`).
pub const VENDOR_CMD_FIRST: u8 = 0x40;

/// Upper bound of Dabaoski's dispatch window, a subset of CTAP's vendor range.
pub const VENDOR_CMD_LAST: u8 = 0x7F;

/// Vendor command `0x44`: read-only device telemetry & storage counters.
pub const VENDOR_CMD_TELEMETRY: u8 = 0x44;

/// Vendor command `0x43`: lock-once batch/enterprise attestation provisioning (keys `1..=4`).
pub const VENDOR_CMD_PROVISION_ATTESTATION: u8 = 0x43;

/// Vendor command `0x42`: UP-gated, domain-separated raw ES256/ES384 signing.
pub const VENDOR_CMD_RAW_SIGN: u8 = 0x42;

/// Capability bitflags reported in `0x44` (`VENDOR_CMD_TELEMETRY`) responses.
pub mod capability_flags {
    /// Vendor command `0x44` (`Telemetry`) is compiled in.
    pub const CAP_VENDOR_TELEMETRY: u64 = 1 << 0;
    /// Vendor command `0x43` (`ProvisionAttestation`) is compiled in.
    pub const CAP_VENDOR_PROVISIONING: u64 = 1 << 1;
    /// Vendor command `0x42` (`RawSign`) is compiled in.
    pub const CAP_VENDOR_RAW_SIGN: u64 = 1 << 2;
    /// Development-only `provisioning-dev-unlock` overwrite flag is enabled.
    pub const CAP_PROVISIONING_DEV_UNLOCK: u64 = 1 << 3;
    /// Batch attestation (`use_batch_attestation() == true`) is active.
    pub const CAP_BATCH_ATTESTATION: u64 = 1 << 4;
    /// `alwaysUv` is unconditionally enforced by customization.
    pub const CAP_ALWAYS_UV_ENFORCED: u64 = 1 << 5;
    /// Legacy PIN/UV Auth Protocol v1 is allowed alongside v2.
    pub const CAP_PIN_PROTOCOL_V1: u64 = 1 << 6;
    /// ES384 (NIST P-384 / COSE `-35`) is supported.
    pub const CAP_ES384: u64 = 1 << 7;
    /// Ed25519 (COSE `-8`) is supported (set via `VendorConfig::extra_capabilities`).
    pub const CAP_ED25519: u64 = 1 << 8;
    /// CTAP 2.1 `largeBlobs` is enabled (set via `VendorConfig::extra_capabilities`).
    pub const CAP_LARGE_BLOBS: u64 = 1 << 9;
    /// CTAP 2.2 capability suite (`dabaoski-ctap22`) is enabled (set via `VendorConfig::extra_capabilities`).
    pub const CAP_CTAP22: u64 = 1 << 10;
}

/// Configuration supplied to [`process_vendor_command`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VendorConfig {
    /// Human-readable firmware version string reported by `0x44` (`Telemetry`).
    pub firmware_version: &'static str,
    /// Fallback numeric firmware version reported when `Env::firmware_version()` returns `None`.
    pub firmware_version_code: u64,
    /// Additional non-secret capability bitflags OR'd into `0x44` (`Telemetry`) `capabilities`.
    pub extra_capabilities: u64,
}

impl VendorConfig {
    /// Default configuration using this crate's package version.
    pub const fn new() -> Self {
        Self {
            firmware_version: concat!("dabaoski-", env!("CARGO_PKG_VERSION")),
            firmware_version_code: 0x0000_0100,
            extra_capabilities: 0,
        }
    }

    /// Override the firmware version string.
    pub const fn with_firmware_version(mut self, firmware_version: &'static str) -> Self {
        self.firmware_version = firmware_version;
        self
    }

    /// Override the numeric fallback firmware version code.
    pub const fn with_firmware_version_code(mut self, code: u64) -> Self {
        self.firmware_version_code = code;
        self
    }

    /// OR additional capability bits into telemetry reporting.
    pub const fn with_extra_capabilities(mut self, extra_capabilities: u64) -> Self {
        self.extra_capabilities = extra_capabilities;
        self
    }
}

impl Default for VendorConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// Dispatch an incoming CTAP2 CBOR command to an enabled Dabaoski vendor handler.
///
/// - Returns `None` for empty inputs, disabled Dabaoski commands, and all other
///   command bytes, including OpenSK's Configure (`0x40`) and legacy Credential
///   Management (`0x41`).
/// - For enabled Dabaoski vendor commands (`0x42`, `0x43`, `0x44`), returns
///   `Some([status_byte] || canonical_cbor_payload)` suitable for returning directly
///   from [`opensk::env::Env::process_vendor_command`].
pub fn process_vendor_command<E: Env>(
    env: &mut E,
    bytes: &[u8],
    channel: Channel,
    config: &VendorConfig,
) -> Option<Vec<u8>> {
    let (&cmd, payload) = bytes.split_first()?;
    if !(VENDOR_CMD_FIRST..=VENDOR_CMD_LAST).contains(&cmd) {
        return None;
    }

    // Suppress unused-variable warnings when individual command features are disabled.
    let _ = (&env, payload, channel, config);

    match cmd {
        #[cfg(feature = "telemetry")]
        VENDOR_CMD_TELEMETRY => Some(encode_vendor_response(telemetry::handle_telemetry(
            env, payload, config,
        ))),
        #[cfg(feature = "provisioning")]
        VENDOR_CMD_PROVISION_ATTESTATION => Some(encode_vendor_response(
            provisioning::handle_provision_attestation(env, payload),
        )),
        #[cfg(feature = "raw-sign")]
        VENDOR_CMD_RAW_SIGN => Some(encode_vendor_response(raw_sign::handle_raw_sign(
            env, payload, channel,
        ))),
        _ => None,
    }
}

/// Encode a `CtapResult<Option<cbor::Value>>` into standard CTAP2 wire framing:
/// `[status_byte] || canonical_cbor_payload`.
#[cfg(any(feature = "telemetry", feature = "provisioning", feature = "raw-sign"))]
pub(crate) fn encode_vendor_response(result: CtapResult<Option<cbor::Value>>) -> Vec<u8> {
    match result {
        Ok(None) => vec![Ctap2StatusCode::CTAP2_OK as u8],
        Ok(Some(val)) => {
            let mut out = vec![Ctap2StatusCode::CTAP2_OK as u8];
            if opensk::ctap::cbor_write(val, &mut out).is_err() {
                return vec![Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR as u8];
            }
            out
        }
        Err(status) => vec![status as u8],
    }
}

/// Decode a CBOR request payload into a map of `(key, value)` pairs, respecting OpenSK's
/// CTAP2 nesting limit.
#[cfg(any(feature = "telemetry", feature = "provisioning", feature = "raw-sign"))]
pub(crate) fn decode_cbor_map(payload: &[u8]) -> CtapResult<Vec<(cbor::Value, cbor::Value)>> {
    let val = opensk::ctap::cbor_read(payload)?;
    val.extract_map()
        .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)
}

#[cfg(test)]
pub(crate) mod test_support {
    use alloc::boxed::Box;
    use alloc::collections::BTreeMap;
    use alloc::string::String;
    use alloc::vec::Vec;
    use core::fmt;
    use opensk::api::clock::Clock;
    use opensk::api::connection::{HidConnection, RecvStatus, UsbEndpoint};
    use opensk::api::crypto::software_crypto::SoftwareCrypto;
    use opensk::api::customization::Customization;
    use opensk::api::key_store;
    use opensk::api::persist::{AAGUID_LENGTH, Persist, PersistIter, keys as persist_keys};
    use opensk::api::rng::Rng;
    use opensk::api::user_presence::{UserPresence, UserPresenceError, UserPresenceWaitResult};
    use opensk::ctap::data_formats::{CredentialProtectionPolicy, EnterpriseAttestationMode};
    use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
    use opensk::env::Env;
    use rand_core::{Infallible, TryCryptoRng, TryRng};

    pub struct NullWrite;
    impl fmt::Write for NullWrite {
        fn write_str(&mut self, _s: &str) -> fmt::Result {
            Ok(())
        }
    }

    pub struct TestRng(u64);
    impl TestRng {
        pub fn new(seed: u64) -> Self {
            Self(seed)
        }
        fn next_u64_inner(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
    }
    impl TryRng for TestRng {
        type Error = Infallible;
        fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
            Ok(self.next_u64_inner() as u32)
        }
        fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
            Ok(self.next_u64_inner())
        }
        fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
            for chunk in dst.chunks_mut(8) {
                let w = self.next_u64_inner().to_le_bytes();
                chunk.copy_from_slice(&w[..chunk.len()]);
            }
            Ok(())
        }
    }
    impl TryCryptoRng for TestRng {}
    impl Rng for TestRng {}

    #[derive(Clone, Copy)]
    pub struct TestClock(usize);
    impl Clock for TestClock {
        type Timer = usize;
        fn make_timer(&mut self, milliseconds: usize) -> Self::Timer {
            self.0.saturating_add(milliseconds)
        }
        fn is_elapsed(&mut self, timer: &Self::Timer) -> bool {
            self.0 >= *timer
        }
    }

    pub struct TestCustomization {
        pub aaguid: [u8; 16],
        pub use_batch_attestation: bool,
        pub enforce_always_uv: bool,
        pub allows_pin_protocol_v1: bool,
        pub max_supported_resident_keys: usize,
    }
    impl Default for TestCustomization {
        fn default() -> Self {
            Self {
                aaguid: [
                    0xF9, 0xEC, 0xB2, 0x9A, 0xEC, 0xD3, 0x41, 0x2E,
                    0xA2, 0x12, 0xA7, 0xB6, 0x2E, 0xB1, 0x8A, 0x83,
                ],
                use_batch_attestation: false,
                enforce_always_uv: false,
                allows_pin_protocol_v1: true,
                max_supported_resident_keys: 32,
            }
        }
    }
    impl Customization for TestCustomization {
        fn allows_pin_protocol_v1(&self) -> bool {
            self.allows_pin_protocol_v1
        }
        fn default_cred_protect(&self) -> Option<CredentialProtectionPolicy> {
            None
        }
        fn default_min_pin_length(&self) -> u8 {
            4
        }
        fn default_min_pin_length_rp_ids(&self) -> Vec<String> {
            Vec::new()
        }
        fn enforce_always_uv(&self) -> bool {
            self.enforce_always_uv
        }
        fn enterprise_attestation_mode(&self) -> Option<EnterpriseAttestationMode> {
            None
        }
        fn is_enterprise_rp_id(&self, _rp_id: &str) -> bool {
            false
        }
        fn max_msg_size(&self) -> usize {
            2048
        }
        fn max_pin_retries(&self) -> u8 {
            8
        }
        fn use_batch_attestation(&self) -> bool {
            self.use_batch_attestation
        }
        fn use_signature_counter(&self) -> bool {
            true
        }
        fn max_cred_blob_length(&self) -> usize {
            32
        }
        fn max_credential_count_in_list(&self) -> Option<usize> {
            None
        }
        fn max_rp_ids_length(&self) -> usize {
            8
        }
        fn max_supported_resident_keys(&self) -> usize {
            self.max_supported_resident_keys
        }
    }

    #[allow(dead_code)]
    #[derive(Clone, Copy, Debug)]
    pub enum MockUpBehavior {
        Confirm,
        Decline,
        Cancel,
        Timeout,
    }

    pub struct MockVendorEnv {
        pub entries: BTreeMap<usize, Vec<u8>>,
        pub rng: TestRng,
        pub clock: TestClock,
        pub customization: TestCustomization,
        pub up_behavior: MockUpBehavior,
        pub up_checks: usize,
        pub tx_packets: Vec<[u8; 64]>,
        pub fw_version: Option<u64>,
    }

    impl Default for MockVendorEnv {
        fn default() -> Self {
            Self {
                entries: BTreeMap::new(),
                rng: TestRng::new(0x5645_4E44_0001),
                clock: TestClock(1_000),
                customization: TestCustomization::default(),
                up_behavior: MockUpBehavior::Confirm,
                up_checks: 0,
                tx_packets: Vec::new(),
                fw_version: None,
            }
        }
    }

    impl Persist for MockVendorEnv {
        fn find(&self, key: usize) -> CtapResult<Option<Vec<u8>>> {
            Ok(self.entries.get(&key).cloned())
        }
        fn insert(&mut self, key: usize, value: &[u8]) -> CtapResult<()> {
            if key > 4095 || value.len() > 1023 {
                return Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR);
            }
            self.entries.insert(key, value.to_vec());
            Ok(())
        }
        fn remove(&mut self, key: usize) -> CtapResult<()> {
            self.entries.remove(&key);
            Ok(())
        }
        fn iter(&self) -> CtapResult<PersistIter<'_>> {
            Ok(Box::new(self.entries.keys().copied().map(Ok)))
        }
        fn aaguid(&self) -> CtapResult<[u8; AAGUID_LENGTH]> {
            if let Some(val) = self.entries.get(&persist_keys::AAGUID) {
                let arr: [u8; AAGUID_LENGTH] = val
                    .as_slice()
                    .try_into()
                    .map_err(|_| Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR)?;
                Ok(arr)
            } else {
                Ok(self.customization.aaguid)
            }
        }
    }

    impl HidConnection for MockVendorEnv {
        fn send(&mut self, buf: &[u8; 64], _endpoint: UsbEndpoint) -> CtapResult<()> {
            self.tx_packets.push(*buf);
            Ok(())
        }
        fn recv(&mut self, _buf: &mut [u8; 64], _timeout_ms: usize) -> CtapResult<RecvStatus> {
            Ok(RecvStatus::Timeout)
        }
    }

    impl UserPresence for MockVendorEnv {
        fn check_init(&mut self) {
            self.up_checks += 1;
        }
        fn wait_with_timeout(
            &mut self,
            _packet: &mut [u8; 64],
            timeout_ms: usize,
        ) -> UserPresenceWaitResult {
            match self.up_behavior {
                MockUpBehavior::Confirm => Ok((Ok(()), RecvStatus::Timeout)),
                MockUpBehavior::Decline => {
                    Ok((Err(UserPresenceError::Declined), RecvStatus::Timeout))
                }
                MockUpBehavior::Cancel => {
                    Ok((Err(UserPresenceError::Canceled), RecvStatus::Timeout))
                }
                MockUpBehavior::Timeout => {
                    self.clock.0 = self.clock.0.saturating_add(timeout_ms);
                    Ok((Err(UserPresenceError::Timeout), RecvStatus::Timeout))
                }
            }
        }
        fn check_complete(&mut self) {}
    }

    impl key_store::Helper for MockVendorEnv {}

    impl Env for MockVendorEnv {
        type Rng = TestRng;
        type UserPresence = Self;
        type Persist = Self;
        type KeyStore = Self;
        type Write = NullWrite;
        type Customization = TestCustomization;
        type HidConnection = Self;
        type Clock = TestClock;
        type Crypto = SoftwareCrypto;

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
            false
        }
        fn firmware_version(&self) -> Option<u64> {
            self.fw_version
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockVendorEnv;

    const TEST_CHANNEL: Channel = Channel::MainHid([0x01, 0x02, 0x03, 0x04]);

    #[test]
    fn non_vendor_commands_always_pass_through() {
        let mut env = MockVendorEnv::default();
        let cfg = VendorConfig::default();

        // Empty payload -> None
        assert!(process_vendor_command(&mut env, &[], TEST_CHANNEL, &cfg).is_none());

        // Standard CTAP2 commands (< 0x40) -> always None
        for cmd in [0x01u8, 0x02, 0x04, 0x06, 0x07, 0x08, 0x0A, 0x0B, 0x0C, 0x0D, 0x3F] {
            assert!(
                process_vendor_command(&mut env, &[cmd], TEST_CHANNEL, &cfg).is_none(),
                "standard command 0x{cmd:02X} must return None"
            );
        }

        // Unallocated vendor commands (0x45..=0x7F) and > 0x7F -> None
        for cmd in [0x45u8, 0x55, 0x7F, 0x80, 0xFF] {
            assert!(
                process_vendor_command(&mut env, &[cmd], TEST_CHANNEL, &cfg).is_none(),
                "unallocated command 0x{cmd:02X} must return None"
            );
        }
    }

    #[test]
    fn opensk_vendor_commands_pass_through() {
        let mut env = MockVendorEnv::default();
        let cfg = VendorConfig::default();
        let configure = [0x40, 0xA0]; // OpenSK firmware Configure with an empty map
        let get_creds_metadata = [0x41, 0xA1, 0x01, 0x01]; // Legacy Credential Management

        assert!(process_vendor_command(&mut env, &configure, TEST_CHANNEL, &cfg).is_none());
        assert!(
            process_vendor_command(&mut env, &get_creds_metadata, TEST_CHANNEL, &cfg).is_none()
        );
    }

    #[test]
    #[allow(unused_mut, unused_variables)]
    fn disabled_vendor_commands_return_none() {
        let mut env = MockVendorEnv::default();
        let cfg = VendorConfig::default();

        #[cfg(not(feature = "telemetry"))]
        assert!(process_vendor_command(&mut env, &[VENDOR_CMD_TELEMETRY], TEST_CHANNEL, &cfg).is_none());
        #[cfg(not(feature = "provisioning"))]
        assert!(
            process_vendor_command(
                &mut env,
                &[VENDOR_CMD_PROVISION_ATTESTATION],
                TEST_CHANNEL,
                &cfg
            )
            .is_none()
        );
        #[cfg(not(feature = "raw-sign"))]
        assert!(process_vendor_command(&mut env, &[VENDOR_CMD_RAW_SIGN], TEST_CHANNEL, &cfg).is_none());
    }
}
