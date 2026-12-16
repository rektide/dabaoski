//! Pure-Rust CTAPHID + CTAP 2.1 + CTAP 2.2 + Dabaoski vendor client
//! and built-in simulated Dabao authenticator (`opensk::Ctap<DabaoskiEnv<EncryptedPersist<RramKvStore>>>`).
//!
//! Runs identically against:
//! 1. **Live USB FIDO HID (`/dev/hidraw*`, Usage Page `0xF1D0`)**, auto-discovering
//!    Baochip Dabao (`1d50:6197`) with zero `libudev` or `openssl-sys` C header dependencies.
//! 2. **Simulated Dabao** running real OpenSK CTAP2.1/2.2 + ChaCha20-Poly1305 encrypted
//!    44 KiB RRAM slots (`128..1536`) + Dabaoski vendor telemetry (`0x44`) and domain-separated
//!    raw signing (`0x42`), including full simulated SoC power-cycle reboots!

use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Instant;

use dabaoski_crypto::{EntropySource, TestEntropy};
use dabaoski_env::clock::ManualClock;
use dabaoski_env::customization::DabaoskiCustomization;
use dabaoski_env::rng::EntropyRng;
use dabaoski_env::{DabaoskiEnv, poll_hid_once};
use dabaoski_presence::{PresenceOutcome, PresenceProvider};
use dabaoski_store::{EncryptedPersist, MemSlotBackend, RramKvStore, WrappingKey};
use dabaoski_usb::{HidPacket, MockTransport};
use dabaoski_vendor::capability_flags;
use dabaoski_vendor::raw_sign::{
    RawSignAlgorithm, build_raw_sign_message, request_keys as raw_req, response_keys as raw_resp,
};
use dabaoski_vendor::telemetry::TelemetryReport;
use opensk::Ctap;
use opensk::api::crypto::Crypto;
use opensk::api::crypto::aes256::Aes256 as _;
use opensk::api::crypto::ecdh::{PublicKey as _, SecretKey as _, SharedSecret as _};
use opensk::api::crypto::hkdf256::Hkdf256 as _;
use opensk::api::crypto::hmac256::Hmac256 as _;
use opensk::api::crypto::sha256::Sha256 as _;
use opensk::api::crypto::software_crypto::SoftwareCrypto;
use p256::ecdsa::signature::Verifier as _;
use opensk::ctap::status_code::Ctap2StatusCode;
use sha2::{Digest as _, Sha384};
use sk_cbor as cbor;
use sk_cbor::{cbor_array, cbor_bytes, cbor_int, cbor_map, cbor_text};

use crate::signal_link::{SimulatedPresenceWire, WireChannel, WireDir, WireFrameLog, bytes_to_hex};

pub const BROADCAST_CID: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
pub const CTAPHID_PING: u8 = 0x01;
pub const CTAPHID_INIT: u8 = 0x06;
pub const CTAPHID_WINK: u8 = 0x08;
pub const CTAPHID_CBOR: u8 = 0x10;
pub const CTAPHID_CANCEL: u8 = 0x11;
pub const CTAPHID_KEEPALIVE: u8 = 0x3B;
pub const CTAPHID_ERROR: u8 = 0x3F;

pub const CTAP2_MAKE_CREDENTIAL: u8 = 0x01;
pub const CTAP2_GET_ASSERTION: u8 = 0x02;
pub const CTAP2_GET_INFO: u8 = 0x04;
pub const CTAP2_CLIENT_PIN: u8 = 0x06;
pub const CTAP2_RESET: u8 = 0x07;
pub const CTAP2_CREDENTIAL_MANAGEMENT: u8 = 0x0A;
pub const CTAP2_SELECTION: u8 = 0x0B;
pub const CTAP2_CONFIG: u8 = 0x0D;
pub const VENDOR_TELEMETRY: u8 = dabaoski_vendor::VENDOR_CMD_TELEMETRY;
pub const VENDOR_RAW_SIGN: u8 = dabaoski_vendor::VENDOR_CMD_RAW_SIGN;

pub const PIN_PROTOCOL_V2: u64 = 2;
const CLIENT_PIN_GET_RETRIES: u64 = 0x01;
const CLIENT_PIN_GET_KEY_AGREEMENT: u64 = 0x02;
const CLIENT_PIN_SET_PIN: u64 = 0x03;
const CLIENT_PIN_CHANGE_PIN: u64 = 0x04;
const CLIENT_PIN_GET_TOKEN_USING_PIN_WITH_PERMS: u64 = 0x09;

pub const PERM_MC: u64 = 0x01;
pub const PERM_GA: u64 = 0x02;
pub const PERM_CM: u64 = 0x04;
pub const PERM_ACFG: u64 = 0x20;

const CRED_MGMT_GET_CREDS_METADATA: u64 = 0x01;
const CRED_MGMT_ENUMERATE_RPS_BEGIN: u64 = 0x02;
const CRED_MGMT_ENUMERATE_RPS_NEXT: u64 = 0x03;
const CRED_MGMT_ENUMERATE_CREDS_BEGIN: u64 = 0x04;
const CRED_MGMT_ENUMERATE_CREDS_NEXT: u64 = 0x05;
const CRED_MGMT_DELETE_CREDENTIAL: u64 = 0x06;

const CONFIG_TOGGLE_ALWAYS_UV: u64 = 0x02;
const CONFIG_SET_MIN_PIN_LENGTH: u64 = 0x03;

pub const COSE_ALG_ES256: i64 = -7;
pub const COSE_ALG_EDDSA: i64 = -8;
pub const COSE_ALG_ES384: i64 = -35;
const COSE_ALG_ECDH_ES_HKDF_256: i64 = -25;
const COSE_KTY_EC2: i64 = 2;
const COSE_CRV_P256: i64 = 1;

const ED_FLAG: u8 = 0x80;

/// Discovered Linux `/dev/hidraw*` FIDO2 authenticator descriptor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HidrawDescriptor {
    pub path: PathBuf,
    pub vid_pid: String,
    pub is_dabao: bool,
}

/// Discover all accessible FIDO HID (`Usage Page 0xF1D0`) `/dev/hidraw*` devices,
/// sorting Baochip Dabao (`1d50:6197`) first.
pub fn discover_fido_hidraws() -> Vec<HidrawDescriptor> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/hidraw") else {
        return found;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let sys_dir = entry.path().join("device");
        let Ok(desc) = fs::read(sys_dir.join("report_descriptor")) else {
            continue;
        };
        if desc.len() < 3 || desc[..3] != [0x06, 0xD0, 0xF1] {
            continue;
        }
        let uevent = fs::read_to_string(sys_dir.join("uevent")).unwrap_or_default();
        let upper = uevent.to_ascii_uppercase();
        let is_dabao = upper.contains("1D50:00006197");
        let vid_pid = uevent
            .lines()
            .find_map(|l| l.strip_prefix("HID_ID="))
            .unwrap_or("FIDO-0xF1D0")
            .to_string();
        found.push(HidrawDescriptor {
            path: PathBuf::from("/dev").join(name),
            vid_pid,
            is_dabao,
        });
    }
    found.sort_by(|a, b| b.is_dabao.cmp(&a.is_dabao).then_with(|| a.path.cmp(&b.path)));
    found
}

/// Raw Linux `/dev/hidraw*` FIDO endpoint (`O_RDWR` + `libc::poll`).
pub struct LinuxHidrawDevice {
    fd: i32,
    pub path: PathBuf,
}

impl LinuxHidrawDevice {
    pub fn open(path: &Path) -> Result<Self, String> {
        let cpath = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| "hidraw path contains NUL".to_string())?;
        let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC) };
        if fd < 0 {
            return Err(format!(
                "failed to open {}: {}",
                path.display(),
                std::io::Error::last_os_error()
            ));
        }
        Ok(Self {
            fd,
            path: path.to_path_buf(),
        })
    }

    pub fn send_packet(&mut self, pkt: &[u8; 64]) -> Result<(), String> {
        // Linux hidraw expects leading Report ID 0x00 when unnumbered reports are used.
        let mut out = [0u8; 65];
        out[0] = 0x00;
        out[1..].copy_from_slice(pkt);
        let n = unsafe { libc::write(self.fd, out.as_ptr().cast(), out.len()) };
        if n < 64 {
            return Err(format!(
                "hidraw write failed on {}: {}",
                self.path.display(),
                std::io::Error::last_os_error()
            ));
        }
        Ok(())
    }

    pub fn recv_packet(&mut self, timeout_ms: i32) -> Result<Option<[u8; 64]>, String> {
        let mut pfd = libc::pollfd {
            fd: self.fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let ready = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if ready < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::Interrupted {
                return Ok(None);
            }
            return Err(format!("hidraw poll failed: {err}"));
        }
        if ready == 0 {
            return Ok(None);
        }
        let mut pkt = [0u8; 64];
        let n = unsafe { libc::read(self.fd, pkt.as_mut_ptr().cast(), 64) };
        if n < 0 {
            return Err(format!(
                "hidraw read failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        if n == 0 {
            return Ok(None);
        }
        Ok(Some(pkt))
    }
}

impl Drop for LinuxHidrawDevice {
    fn drop(&mut self) {
        unsafe {
            libc::close(self.fd);
        }
    }
}

/// Interactive/automated User Presence latch shared between UI controls and `SimulatedDabao`.
/// States: `0 = Pending`, `1 = Confirmed`, `2 = Declined`, `3 = AutoConfirm`.
#[derive(Clone, Debug)]
pub struct SimPresenceHandle {
    mode: Arc<AtomicU8>,
    check_active: Arc<AtomicU8>,
    wink_active: Arc<AtomicU8>,
}

impl Default for SimPresenceHandle {
    fn default() -> Self {
        Self::new(true)
    }
}

impl SimPresenceHandle {
    pub fn new(auto_confirm: bool) -> Self {
        Self {
            mode: Arc::new(AtomicU8::new(if auto_confirm { 3 } else { 0 })),
            check_active: Arc::new(AtomicU8::new(0)),
            wink_active: Arc::new(AtomicU8::new(0)),
        }
    }

    pub fn set_auto_confirm(&self, auto: bool) {
        self.mode
            .store(if auto { 3 } else { 0 }, Ordering::Release);
    }

    pub fn is_auto_confirm(&self) -> bool {
        self.mode.load(Ordering::Acquire) == 3
    }

    pub fn confirm_once(&self) {
        if self.mode.load(Ordering::Acquire) != 3 {
            self.mode.store(1, Ordering::Release);
        }
    }

    pub fn decline_once(&self) {
        if self.mode.load(Ordering::Acquire) != 3 {
            self.mode.store(2, Ordering::Release);
        }
    }

    pub fn is_waiting_for_touch(&self) -> bool {
        self.check_active.load(Ordering::Acquire) != 0
    }

    pub fn take_wink_edge(&self) -> bool {
        self.wink_active.swap(0, Ordering::AcqRel) != 0
    }
}

impl PresenceProvider for SimPresenceHandle {
    fn begin_check(&mut self) {
        self.check_active.store(1, Ordering::Release);
    }

    fn poll_presence(&mut self) -> PresenceOutcome {
        match self.mode.load(Ordering::Acquire) {
            3 => PresenceOutcome::Confirmed,
            1 => {
                self.mode.store(0, Ordering::Release);
                PresenceOutcome::Confirmed
            }
            2 => {
                self.mode.store(0, Ordering::Release);
                PresenceOutcome::Declined
            }
            _ => PresenceOutcome::Pending,
        }
    }

    fn end_check(&mut self) {
        self.check_active.store(0, Ordering::Release);
    }

    fn set_wink(&mut self, active: bool) {
        if active {
            self.wink_active.store(1, Ordering::Release);
        }
    }
}

type SimStore = EncryptedPersist<RramKvStore<MemSlotBackend>, TestEntropy>;
type SimEnv = DabaoskiEnv<SimStore, MockTransport, TestEntropy, SimPresenceHandle, ManualClock, SoftwareCrypto>;

/// Cycle-accurate host simulator running real OpenSK CTAP 2.1/2.2 + 44 KiB ChaCha20-Poly1305
/// encrypted RRAM + Dabaoski vendor commands.
pub struct SimulatedDabao {
    ctap: Ctap<SimEnv>,
    rram_key: WrappingKey,
    boot_generation: u64,
    pub presence: SimPresenceHandle,
}

impl SimulatedDabao {
    pub fn new(auto_touch: bool) -> Self {
        let rram_key = WrappingKey::new([0xBA; 32]);
        let presence = SimPresenceHandle::new(auto_touch);
        let ctap = Self::boot_from_backend(
            MemSlotBackend::new_dabao_default(),
            &rram_key,
            1,
            presence.clone(),
        );
        Self {
            ctap,
            rram_key,
            boot_generation: 1,
            presence,
        }
    }

    fn boot_from_backend(
        backend: MemSlotBackend,
        rram_key: &WrappingKey,
        gen_seed: u64,
        presence: SimPresenceHandle,
    ) -> Ctap<SimEnv> {
        let kv = RramKvStore::open(backend).expect("open RramKvStore");
        let store = EncryptedPersist::new(kv, rram_key, TestEntropy::new(0xAE00 ^ gen_seed));
        let customization = DabaoskiCustomization {
            enforce_always_uv: false,
            default_cred_protect: None,
            allows_pin_protocol_v1: true,
            default_min_pin_length: 4,
            use_batch_attestation: false,
            ..DabaoskiCustomization::dabao_default()
        };
        let env = DabaoskiEnv::new(
            store,
            MockTransport::default(),
            TestEntropy::new(0x5150_0000 ^ gen_seed),
            presence,
            ManualClock::new(1_000 + gen_seed * 10_000),
            customization,
            gen_seed > 1,
        );
        Ctap::new(env)
    }

    /// Perform a full simulated SoC reboot, preserving only the raw ChaCha20-Poly1305
    /// encrypted 44 KiB RRAM slots (`128..1536`) across a fresh `Ctap<DabaoskiEnv>` boot!
    pub fn reboot_preserving_rram(&mut self, sig: &mut SimulatedPresenceWire) {
        self.boot_generation += 1;
        let dummy = EncryptedPersist::new(
            RramKvStore::open(MemSlotBackend::new_dabao_default()).unwrap(),
            &self.rram_key,
            TestEntropy::new(0),
        );
        let live_store = core::mem::replace(&mut self.ctap.env().store, dummy);
        let surviving_backend = live_store.into_inner().into_backend();
        self.ctap = Self::boot_from_backend(
            surviving_backend,
            &self.rram_key,
            self.boot_generation,
            self.presence.clone(),
        );
        sig.emit_event(dabaoski_signal::SignalEvent::BootReady { mode: sig.mode });
    }

    pub const fn boot_generation(&self) -> u64 {
        self.boot_generation
    }
}

/// Decoded CTAPHID_INIT response metadata.
#[derive(Clone, Debug, PartialEq)]
pub struct CtaphidInitInfo {
    pub cid: [u8; 4],
    pub protocol_version: u8,
    pub version_major: u8,
    pub version_minor: u8,
    pub version_build: u8,
    pub capabilities: u8,
    pub rtt_ms: f64,
}

/// Decoded `authenticatorGetInfo` (`0x04`) summary.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuthenticatorInfo {
    pub versions: Vec<String>,
    pub extensions: Vec<String>,
    pub aaguid_uuid: String,
    pub aaguid_bytes: [u8; 16],
    pub options: Vec<(String, bool)>,
    pub max_msg_size: Option<u64>,
    pub pin_protocols: Vec<u64>,
    pub algorithms: Vec<String>,
    pub remaining_rk: Option<u64>,
    pub min_pin_length: Option<u64>,
    pub max_large_blob_array: Option<u64>,
}

impl AuthenticatorInfo {
    pub fn option_flag(&self, name: &str) -> Option<bool> {
        self.options
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| *v)
    }
}

/// Decoded Dabaoski vendor `0x44` (`VENDOR_CMD_TELEMETRY`) summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VendorTelemetrySummary {
    pub report: TelemetryReport,
    pub active_capability_names: Vec<&'static str>,
}

/// Summary of a discoverable passkey returned by `CredentialManagement` (`0x0A`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredCredentialSummary {
    pub rp_id: String,
    pub rp_id_hash_hex: String,
    pub cred_id: Vec<u8>,
    pub cred_id_hex: String,
    pub user_name: String,
    pub user_display_name: String,
    pub cose_alg: i64,
    pub cred_protect: u64,
}

/// Result of `CredentialManagement` enumeration (`0x0A`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CredManagementReport {
    pub existing_rk_count: u64,
    pub remaining_rk_count: u64,
    pub credentials: Vec<StoredCredentialSummary>,
}

/// Output from `MakeCredential` (`0x01`) with parsed COSE public key.
#[derive(Clone, Debug)]
pub struct CreatedCredential {
    pub rp_id: String,
    pub user_name: String,
    pub cose_alg: i64,
    pub cred_id: Vec<u8>,
    pub cred_id_hex: String,
    pub fmt: String,
    pub sign_count: u32,
    pub flags: u8,
    pub pub_x: Vec<u8>,
    pub pub_y: Vec<u8>,
    pub elapsed_ms: f64,
}

/// Output from `GetAssertion` (`0x02`) with optional cryptographic verification.
#[derive(Clone, Debug)]
pub struct AssertionReport {
    pub rp_id: String,
    pub cred_id: Vec<u8>,
    pub user_name: Option<String>,
    pub sign_count: u32,
    pub flags: u8,
    pub signature_verified: Option<bool>,
    pub hmac_secret_hex: Option<String>,
    pub hmac_secret_bytes: Option<Vec<u8>>,
    pub cred_blob: Option<Vec<u8>>,
    pub elapsed_ms: f64,
}

/// Output from Dabaoski vendor `0x42` (`VENDOR_CMD_RAW_SIGN`).
#[derive(Clone, Debug)]
pub struct RawSignSummary {
    pub domain_tag: String,
    pub cose_alg: i64,
    pub signature_der: Vec<u8>,
    pub signature_hex: String,
    pub verified: bool,
    pub elapsed_ms: f64,
}

pub fn format_uuid(bytes: &[u8; 16]) -> String {
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    )
}

pub fn ctap_status_name(code: u8) -> String {
    let label = match code {
        0x00 => Some("CTAP2_OK"),
        0x01 => Some("CTAP1_ERR_INVALID_COMMAND"),
        0x02 => Some("CTAP1_ERR_INVALID_PARAMETER"),
        0x03 => Some("CTAP1_ERR_INVALID_LENGTH"),
        0x04 => Some("CTAP1_ERR_INVALID_SEQ"),
        0x05 => Some("CTAP1_ERR_TIMEOUT"),
        0x06 => Some("CTAP1_ERR_CHANNEL_BUSY"),
        0x0A => Some("CTAP1_ERR_LOCK_REQUIRED"),
        0x0B => Some("CTAP1_ERR_INVALID_CHANNEL"),
        0x11 => Some("CTAP2_ERR_CBOR_UNEXPECTED_TYPE"),
        0x12 => Some("CTAP2_ERR_INVALID_CBOR"),
        0x14 => Some("CTAP2_ERR_MISSING_PARAMETER"),
        0x15 => Some("CTAP2_ERR_LIMIT_EXCEEDED"),
        0x18 => Some("CTAP2_ERR_LARGE_BLOB_STORAGE_FULL"),
        0x19 => Some("CTAP2_ERR_CREDENTIAL_EXCLUDED"),
        0x21 => Some("CTAP2_ERR_PROCESSING"),
        0x22 => Some("CTAP2_ERR_INVALID_CREDENTIAL"),
        0x23 => Some("CTAP2_ERR_USER_ACTION_PENDING"),
        0x26 => Some("CTAP2_ERR_UNSUPPORTED_ALGORITHM"),
        0x27 => Some("CTAP2_ERR_OPERATION_DENIED"),
        0x28 => Some("CTAP2_ERR_KEY_STORE_FULL"),
        0x2B => Some("CTAP2_ERR_UNSUPPORTED_OPTION"),
        0x2C => Some("CTAP2_ERR_INVALID_OPTION"),
        0x2D => Some("CTAP2_ERR_KEEPALIVE_CANCEL"),
        0x2E => Some("CTAP2_ERR_NO_CREDENTIALS"),
        0x2F => Some("CTAP2_ERR_USER_ACTION_TIMEOUT"),
        0x30 => Some("CTAP2_ERR_NOT_ALLOWED"),
        0x31 => Some("CTAP2_ERR_PIN_INVALID"),
        0x32 => Some("CTAP2_ERR_PIN_BLOCKED"),
        0x33 => Some("CTAP2_ERR_PIN_AUTH_INVALID"),
        0x34 => Some("CTAP2_ERR_PIN_AUTH_BLOCKED"),
        0x35 => Some("CTAP2_ERR_PIN_NOT_SET"),
        0x36 => Some("CTAP2_ERR_PUAT_REQUIRED"),
        0x37 => Some("CTAP2_ERR_PIN_POLICY_VIOLATION"),
        0x38 => Some("CTAP2_ERR_PIN_TOKEN_EXPIRED"),
        0x39 => Some("CTAP2_ERR_REQUEST_TOO_LARGE"),
        0x3B => Some("CTAP2_ERR_UP_REQUIRED"),
        0x3E => Some("CTAP2_ERR_INVALID_SUBCOMMAND"),
        0x40 => Some("CTAP2_ERR_UNAUTHORIZED_PERMISSION"),
        0x7F => Some("CTAP1_ERR_OTHER"),
        0xF2 => Some("CTAP2_ERR_VENDOR_INTERNAL_ERROR"),
        0xF3 => Some("CTAP2_ERR_VENDOR_HARDWARE_FAILURE"),
        _ => None,
    };
    match label {
        Some(name) => format!("{name} (0x{code:02x})"),
        None => format!("CTAP_ERR_0x{code:02x}"),
    }
}

pub fn cose_alg_label(alg: i64) -> &'static str {
    match alg {
        COSE_ALG_ES256 => "ES256 (P-256 / -7)",
        COSE_ALG_ES384 => "ES384 (P-384 / -35)",
        COSE_ALG_EDDSA => "EdDSA (Ed25519 / -8)",
        _ => "COSE Unknown",
    }
}

pub fn decode_vendor_capability_names(mask: u64) -> Vec<&'static str> {
    let table = [
        (capability_flags::CAP_VENDOR_TELEMETRY, "vendor-0x44-telemetry"),
        (capability_flags::CAP_VENDOR_PROVISIONING, "vendor-0x43-provision"),
        (capability_flags::CAP_VENDOR_RAW_SIGN, "vendor-0x42-raw-sign"),
        (capability_flags::CAP_PROVISIONING_DEV_UNLOCK, "dev-unlock"),
        (capability_flags::CAP_BATCH_ATTESTATION, "batch-attestation"),
        (capability_flags::CAP_ALWAYS_UV_ENFORCED, "enforce-always-uv"),
        (capability_flags::CAP_PIN_PROTOCOL_V1, "pin-v1-compat"),
        (capability_flags::CAP_ES384, "es384-p384"),
        (capability_flags::CAP_ED25519, "ed25519-sk"),
        (capability_flags::CAP_LARGE_BLOBS, "large-blobs"),
        (capability_flags::CAP_CTAP22, "ctap-2.2"),
    ];
    table
        .iter()
        .filter(|(bit, _)| (mask & *bit) != 0)
        .map(|(_, name)| *name)
        .collect()
}

pub fn frame_ctaphid_message(cid: [u8; 4], cmd: u8, payload: &[u8]) -> Result<Vec<HidPacket>, String> {
    if payload.len() > u16::MAX as usize {
        return Err("CTAPHID payload exceeds 65535 bytes".to_string());
    }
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
        seq = seq
            .checked_add(1)
            .ok_or_else(|| "CTAPHID packet sequence overflow".to_string())?;
    }
    Ok(packets)
}

enum CtapBackend {
    Usb(LinuxHidrawDevice),
    Sim(Box<SimulatedDabao>),
}

/// Stateful CTAPHID + CTAP2.1/2.2 + Dabaoski vendor client.
pub struct CtapEngine {
    backend: CtapBackend,
    cid: Option<[u8; 4]>,
    rng_seed: u64,
    next_wire_id: u64,
    boot: Instant,
}

impl CtapEngine {
    pub fn connect_auto(force_sim: bool, auto_touch: bool) -> Self {
        if !force_sim {
            for cand in discover_fido_hidraws() {
                if let Ok(dev) = LinuxHidrawDevice::open(&cand.path) {
                    return Self {
                        backend: CtapBackend::Usb(dev),
                        cid: None,
                        rng_seed: 0xBA05_C7A9,
                        next_wire_id: 10_000,
                        boot: Instant::now(),
                    };
                }
            }
        }
        Self {
            backend: CtapBackend::Sim(Box::new(SimulatedDabao::new(auto_touch))),
            cid: None,
            rng_seed: 0xBA05_C7A9,
            next_wire_id: 10_000,
            boot: Instant::now(),
        }
    }

    pub fn is_simulated(&self) -> bool {
        matches!(self.backend, CtapBackend::Sim(_))
    }

    pub fn transport_label(&self) -> String {
        match &self.backend {
            CtapBackend::Usb(dev) => format!("USB FIDO HID ({})", dev.path.display()),
            CtapBackend::Sim(sim) => format!("Sim Dabao (RRAM boot #{})", sim.boot_generation()),
        }
    }

    pub fn sim_mut(&mut self) -> Option<&mut SimulatedDabao> {
        match &mut self.backend {
            CtapBackend::Sim(sim) => Some(sim),
            CtapBackend::Usb(_) => None,
        }
    }

    fn push_wire(
        &mut self,
        wire_log: &mut Vec<WireFrameLog>,
        dir: WireDir,
        summary: String,
        raw: &[u8],
    ) {
        let id = self.next_wire_id;
        self.next_wire_id += 1;
        wire_log.push(WireFrameLog {
            id,
            uptime_ms: self.boot.elapsed().as_millis() as u32,
            dir,
            channel: WireChannel::CtapHid,
            summary,
            raw_hex: bytes_to_hex(raw, 28),
            byte_len: raw.len(),
        });
    }

    /// Perform one CTAPHID command roundtrip (`INIT`, `PING`, `WINK`, `CBOR`).
    pub fn ctaphid_roundtrip(
        &mut self,
        cid: [u8; 4],
        cmd: u8,
        payload: &[u8],
        sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<(u8, Vec<u8>), String> {
        let packets = frame_ctaphid_message(cid, cmd, payload)?;
        self.push_wire(
            wire_log,
            WireDir::Tx,
            format!("CTAPHID cmd=0x{:02x} ({} pkts, {} B)", cmd | 0x80, packets.len(), payload.len()),
            payload,
        );

        let (resp_cmd, out) = match &mut self.backend {
            CtapBackend::Usb(dev) => {
                for pkt in &packets {
                    dev.send_packet(pkt)?;
                }
                let deadline = Instant::now() + std::time::Duration::from_secs(15);
                let init_pkt = loop {
                    if Instant::now() >= deadline {
                        return Err("CTAPHID USB response timed out (15s)".to_string());
                    }
                    let Some(pkt) = dev.recv_packet(250)? else {
                        continue;
                    };
                    if pkt[..4] != cid {
                        continue;
                    }
                    let rcmd = pkt[4] & 0x7F;
                    if rcmd == CTAPHID_KEEPALIVE {
                        continue;
                    }
                    break pkt;
                };
                let rcmd = init_pkt[4] & 0x7F;
                let total_len = u16::from_be_bytes([init_pkt[5], init_pkt[6]]) as usize;
                let mut buf = Vec::with_capacity(total_len);
                let first_take = total_len.min(57);
                buf.extend_from_slice(&init_pkt[7..7 + first_take]);
                let mut expected_seq: u8 = 0;
                while buf.len() < total_len {
                    let cont = dev
                        .recv_packet(2000)?
                        .ok_or_else(|| "missing CTAPHID continuation packet".to_string())?;
                    if cont[..4] != cid || cont[4] != expected_seq {
                        return Err("out-of-sequence CTAPHID continuation packet".to_string());
                    }
                    let take = (total_len - buf.len()).min(59);
                    buf.extend_from_slice(&cont[5..5 + take]);
                    expected_seq = expected_seq.wrapping_add(1);
                }
                (rcmd, buf)
            }
            CtapBackend::Sim(sim) => {
                let mut sig_opt = sig_wire;
                let was_waiting = sim.presence.is_waiting_for_touch();
                for pkt in packets {
                    sim.ctap.env().usb.push_incoming(pkt);
                }
                while poll_hid_once(&mut sim.ctap, 50)
                    .map_err(|e| format!("OpenSK poll error: {e:?}"))?
                {}
                if sim.ctap.should_wink()
                    && let Some(sig) = sig_opt.as_deref_mut()
                {
                    sig.emit_event(dabaoski_signal::SignalEvent::Wink { active: true });
                }
                if !was_waiting
                    && cmd == CTAPHID_CBOR
                    && matches!(
                        payload.first().copied(),
                        Some(CTAP2_MAKE_CREDENTIAL | CTAP2_GET_ASSERTION | CTAP2_SELECTION | VENDOR_RAW_SIGN)
                    )
                    && let Some(sig) = sig_opt.as_deref_mut()
                {
                    sig.record_up_prompt();
                    if sim.presence.is_auto_confirm() {
                        sig.record_up_confirmed();
                    }
                }

                let init_pkt = loop {
                    let pkt = sim
                        .ctap
                        .env()
                        .usb
                        .pop_outgoing()
                        .ok_or_else(|| "simulated Dabao produced no CTAPHID reply".to_string())?;
                    let rcmd = pkt[4] & 0x7F;
                    if rcmd == CTAPHID_KEEPALIVE {
                        continue;
                    }
                    break pkt;
                };
                let rcmd = init_pkt[4] & 0x7F;
                let total_len = u16::from_be_bytes([init_pkt[5], init_pkt[6]]) as usize;
                let mut buf = Vec::with_capacity(total_len);
                let first_take = total_len.min(57);
                buf.extend_from_slice(&init_pkt[7..7 + first_take]);
                let mut expected_seq: u8 = 0;
                while buf.len() < total_len {
                    let cont = sim
                        .ctap
                        .env()
                        .usb
                        .pop_outgoing()
                        .ok_or_else(|| "missing sim CTAPHID continuation packet".to_string())?;
                    if cont[4] != expected_seq {
                        return Err("sim continuation sequence mismatch".to_string());
                    }
                    let take = (total_len - buf.len()).min(59);
                    buf.extend_from_slice(&cont[5..5 + take]);
                    expected_seq = expected_seq.wrapping_add(1);
                }
                while sim.ctap.env().usb.pop_outgoing().is_some() {}
                (rcmd, buf)
            }
        };

        self.push_wire(
            wire_log,
            WireDir::Rx,
            format!("CTAPHID resp=0x{:02x} ({} B)", resp_cmd | 0x80, out.len()),
            &out,
        );
        if resp_cmd == CTAPHID_ERROR {
            let code = out.first().copied().unwrap_or(0x7F);
            return Err(format!("CTAPHID transport error 0x{code:02x}"));
        }
        Ok((resp_cmd, out))
    }

    pub fn ensure_cid(
        &mut self,
        sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<[u8; 4], String> {
        if let Some(cid) = self.cid {
            return Ok(cid);
        }
        let info = self.ctaphid_init(sig_wire, wire_log)?;
        Ok(info.cid)
    }

    pub fn ctaphid_init(
        &mut self,
        sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<CtaphidInitInfo, String> {
        self.rng_seed = self.rng_seed.wrapping_add(0x9E37_79B9);
        let nonce = self.rng_seed.to_be_bytes();
        let t0 = Instant::now();
        let (rcmd, resp) =
            self.ctaphid_roundtrip(BROADCAST_CID, CTAPHID_INIT, &nonce, sig_wire, wire_log)?;
        let rtt_ms = t0.elapsed().as_secs_f64() * 1000.0;
        if rcmd != CTAPHID_INIT || resp.len() < 17 || resp[..8] != nonce {
            return Err("invalid CTAPHID_INIT response".to_string());
        }
        let cid: [u8; 4] = resp[8..12].try_into().unwrap();
        self.cid = Some(cid);
        Ok(CtaphidInitInfo {
            cid,
            protocol_version: resp[12],
            version_major: resp[13],
            version_minor: resp[14],
            version_build: resp[15],
            capabilities: resp[16],
            rtt_ms,
        })
    }

    pub fn ctaphid_ping(
        &mut self,
        payload: &[u8],
        mut sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<f64, String> {
        let cid = self.ensure_cid(sig_wire.as_deref_mut(), wire_log)?;
        let t0 = Instant::now();
        let (rcmd, resp) = self.ctaphid_roundtrip(cid, CTAPHID_PING, payload, sig_wire, wire_log)?;
        let rtt_ms = t0.elapsed().as_secs_f64() * 1000.0;
        if rcmd != CTAPHID_PING || resp != payload {
            return Err("CTAPHID_PING echo mismatch".to_string());
        }
        Ok(rtt_ms)
    }

    pub fn ctaphid_wink(
        &mut self,
        mut sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<f64, String> {
        let cid = self.ensure_cid(sig_wire.as_deref_mut(), wire_log)?;
        let t0 = Instant::now();
        let (rcmd, _) = self.ctaphid_roundtrip(cid, CTAPHID_WINK, &[], sig_wire, wire_log)?;
        if rcmd != CTAPHID_WINK {
            return Err(format!("unexpected CTAPHID_WINK reply 0x{rcmd:02x}"));
        }
        Ok(t0.elapsed().as_secs_f64() * 1000.0)
    }

    pub fn send_cbor(
        &mut self,
        ctap_cmd: u8,
        body: Option<cbor::Value>,
        mut sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<(u8, Option<cbor::Value>), String> {
        let cid = self.ensure_cid(sig_wire.as_deref_mut(), wire_log)?;
        let mut payload = vec![ctap_cmd];
        if let Some(val) = body {
            cbor::writer::write(val, &mut payload)
                .map_err(|e| format!("CBOR encode failed: {e:?}"))?;
        }
        let (rcmd, resp) = self.ctaphid_roundtrip(cid, CTAPHID_CBOR, &payload, sig_wire, wire_log)?;
        if rcmd != CTAPHID_CBOR || resp.is_empty() {
            return Err("malformed CTAPHID_CBOR response".to_string());
        }
        let status = resp[0];
        let decoded = if resp.len() > 1 {
            Some(
                cbor::reader::read(&resp[1..])
                    .map_err(|e| format!("CBOR decode failed: {e:?}"))?,
            )
        } else {
            None
        };
        Ok((status, decoded))
    }

    /// Query CTAP2 `authenticatorGetInfo` (`0x04`).
    pub fn get_info(
        &mut self,
        sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<AuthenticatorInfo, String> {
        let (status, val) = self.send_cbor(CTAP2_GET_INFO, None, sig_wire, wire_log)?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("GetInfo failed: {}", ctap_status_name(status)));
        }
        let map = val
            .and_then(|v| v.extract_map())
            .ok_or_else(|| "GetInfo missing CBOR map".to_string())?;

        let mut info = AuthenticatorInfo::default();
        for (k, v) in map {
            let Some(key) = k.extract_integer() else {
                continue;
            };
            match key {
                0x01 => {
                    if let Some(arr) = v.extract_array() {
                        info.versions = arr
                            .into_iter()
                            .filter_map(|x| x.extract_text_string())
                            .collect();
                    }
                }
                0x02 => {
                    if let Some(arr) = v.extract_array() {
                        info.extensions = arr
                            .into_iter()
                            .filter_map(|x| x.extract_text_string())
                            .collect();
                    }
                }
                0x03 => {
                    if let Some(bytes) = v.extract_byte_string()
                        && let Ok(arr) = <[u8; 16]>::try_from(bytes.as_slice())
                    {
                        info.aaguid_bytes = arr;
                        info.aaguid_uuid = format_uuid(&arr);
                    }
                }
                0x04 => {
                    if let Some(opts) = v.extract_map() {
                        for (ok, ov) in opts {
                            if let (Some(name), Some(flag)) =
                                (ok.extract_text_string(), ov.extract_bool())
                            {
                                info.options.push((name, flag));
                            }
                        }
                    }
                }
                0x05 => info.max_msg_size = v.extract_unsigned(),
                0x06 => {
                    if let Some(arr) = v.extract_array() {
                        info.pin_protocols =
                            arr.into_iter().filter_map(|x| x.extract_unsigned()).collect();
                    }
                }
                0x0A => {
                    if let Some(arr) = v.extract_array() {
                        for item in arr {
                            if let Some(m) = item.extract_map()
                                && let Some(alg) =
                                    map_get(&m, cbor_text!("alg")).and_then(|x| x.clone().extract_integer())
                            {
                                info.algorithms.push(cose_alg_label(alg).to_string());
                            }
                        }
                    }
                }
                0x0B => info.max_large_blob_array = v.extract_unsigned(),
                0x0D => info.min_pin_length = v.extract_unsigned(),
                0x14 => info.remaining_rk = v.extract_unsigned(),
                _ => {}
            }
        }
        Ok(info)
    }

    /// Query Dabaoski vendor `0x44` (`VENDOR_CMD_TELEMETRY`).
    pub fn vendor_telemetry(
        &mut self,
        sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<VendorTelemetrySummary, String> {
        let (status, val) = self.send_cbor(VENDOR_TELEMETRY, None, sig_wire, wire_log)?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!(
                "Vendor 0x{VENDOR_TELEMETRY:02X} Telemetry failed: {}",
                ctap_status_name(status)
            ));
        }
        let cbor_val = val.ok_or_else(|| format!("Vendor 0x{VENDOR_TELEMETRY:02X} empty body"))?;
        let report = TelemetryReport::try_from(cbor_val)
            .map_err(|e| format!("Vendor 0x{VENDOR_TELEMETRY:02X} decode error: {e:?}"))?;
        let active_capability_names = decode_vendor_capability_names(report.capabilities);
        Ok(VendorTelemetrySummary {
            report,
            active_capability_names,
        })
    }

    /// Query `ClientPIN(getPINRetries)` (`0x06`, subcommand `0x01`).
    pub fn get_pin_retries(
        &mut self,
        sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<(u64, bool), String> {
        let req = cbor_map! {
            0x01 => PIN_PROTOCOL_V2,
            0x02 => CLIENT_PIN_GET_RETRIES,
        };
        let (status, val) = self.send_cbor(CTAP2_CLIENT_PIN, Some(req), sig_wire, wire_log)?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("getPINRetries: {}", ctap_status_name(status)));
        }
        let map = val
            .and_then(|v| v.extract_map())
            .ok_or_else(|| "missing retries map".to_string())?;
        let retries = map_get(&map, cbor_int!(3))
            .and_then(|v| v.clone().extract_unsigned())
            .unwrap_or(0);
        let power_cycle = map_get(&map, cbor_int!(4))
            .and_then(|v| v.clone().extract_bool())
            .unwrap_or(false);
        Ok((retries, power_cycle))
    }

    fn establish_pin_v2(
        &mut self,
        sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<PinV2Client, String> {
        self.rng_seed = self.rng_seed.wrapping_add(0x517C_C1B7);
        let seed = self.rng_seed;
        let req = cbor_map! {
            0x01 => PIN_PROTOCOL_V2,
            0x02 => CLIENT_PIN_GET_KEY_AGREEMENT,
        };
        let (status, resp) = self.send_cbor(CTAP2_CLIENT_PIN, Some(req), sig_wire, wire_log)?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("getKeyAgreement v2: {}", ctap_status_name(status)));
        }
        let map = resp
            .and_then(|v| v.extract_map())
            .ok_or_else(|| "missing keyAgreement map".to_string())?;
        let auth_cose = map_get(&map, cbor_int!(1))
            .and_then(|v| v.clone().extract_map())
            .ok_or_else(|| "missing COSE key".to_string())?;
        let auth_x: [u8; 32] = map_get(&auth_cose, cbor_int!(-2))
            .and_then(|v| v.clone().extract_byte_string())
            .and_then(|b| b.try_into().ok())
            .ok_or_else(|| "invalid P-256 X".to_string())?;
        let auth_y: [u8; 32] = map_get(&auth_cose, cbor_int!(-3))
            .and_then(|v| v.clone().extract_byte_string())
            .and_then(|b| b.try_into().ok())
            .ok_or_else(|| "invalid P-256 Y".to_string())?;

        let auth_pk = <<SoftwareCrypto as Crypto>::Ecdh as opensk::api::crypto::ecdh::Ecdh>::PublicKey::from_coordinates(&auth_x, &auth_y)
            .ok_or_else(|| "invalid authenticator ECDH point".to_string())?;

        let mut client_rng = EntropyRng::new(TestEntropy::new(seed));
        let client_sk = <<SoftwareCrypto as Crypto>::Ecdh as opensk::api::crypto::ecdh::Ecdh>::SecretKey::random(&mut client_rng);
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
            .ok_or_else(|| "ECDH shared secret failed".to_string())?;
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

        Ok(PinV2Client {
            client_cose_key,
            aes_key: <SoftwareCrypto as Crypto>::Aes256::new(&aes_key_bytes),
            hmac_key,
            iv_rng: TestEntropy::new(seed ^ 0xA5A5_5A5A),
        })
    }

    pub fn set_pin(
        &mut self,
        new_pin: &str,
        mut sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<(), String> {
        if new_pin.len() >= 64 {
            return Err("PIN must be < 64 UTF-8 bytes".to_string());
        }
        let mut sess = self.establish_pin_v2(sig_wire.as_deref_mut(), wire_log)?;
        let mut padded = [0u8; 64];
        padded[..new_pin.len()].copy_from_slice(new_pin.as_bytes());
        let new_pin_enc = sess.encrypt(&padded);
        let auth = sess.authenticate(&new_pin_enc);
        let req = cbor_map! {
            0x01 => PIN_PROTOCOL_V2,
            0x02 => CLIENT_PIN_SET_PIN,
            0x03 => sess.client_cose_key,
            0x04 => cbor_bytes!(auth),
            0x05 => cbor_bytes!(new_pin_enc),
        };
        let (status, _) = self.send_cbor(CTAP2_CLIENT_PIN, Some(req), sig_wire, wire_log)?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("setPIN failed: {}", ctap_status_name(status)));
        }
        Ok(())
    }

    pub fn change_pin(
        &mut self,
        old_pin: &str,
        new_pin: &str,
        mut sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<(), String> {
        if new_pin.len() >= 64 {
            return Err("new PIN must be < 64 UTF-8 bytes".to_string());
        }
        let mut sess = self.establish_pin_v2(sig_wire.as_deref_mut(), wire_log)?;
        let mut padded = [0u8; 64];
        padded[..new_pin.len()].copy_from_slice(new_pin.as_bytes());
        let new_pin_enc = sess.encrypt(&padded);
        let old_hash = sha256(old_pin.as_bytes());
        let old_hash_enc = sess.encrypt(&old_hash[..16]);

        let mut auth_msg = Vec::with_capacity(new_pin_enc.len() + old_hash_enc.len());
        auth_msg.extend_from_slice(&new_pin_enc);
        auth_msg.extend_from_slice(&old_hash_enc);
        let auth = sess.authenticate(&auth_msg);

        let req = cbor_map! {
            0x01 => PIN_PROTOCOL_V2,
            0x02 => CLIENT_PIN_CHANGE_PIN,
            0x03 => sess.client_cose_key,
            0x04 => cbor_bytes!(auth),
            0x05 => cbor_bytes!(new_pin_enc),
            0x06 => cbor_bytes!(old_hash_enc),
        };
        let (status, _) = self.send_cbor(CTAP2_CLIENT_PIN, Some(req), sig_wire, wire_log)?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("changePIN failed: {}", ctap_status_name(status)));
        }
        Ok(())
    }

    fn acquire_pin_token(
        &mut self,
        pin: &str,
        permissions: u64,
        rp_id: Option<&str>,
        mut sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<([u8; 32], PinV2Client), String> {
        let mut sess = self.establish_pin_v2(sig_wire.as_deref_mut(), wire_log)?;
        let pin_hash = sha256(pin.as_bytes());
        let pin_hash_enc = sess.encrypt(&pin_hash[..16]);
        let req = match rp_id {
            Some(rp) => cbor_map! {
                0x01 => PIN_PROTOCOL_V2,
                0x02 => CLIENT_PIN_GET_TOKEN_USING_PIN_WITH_PERMS,
                0x03 => sess.client_cose_key.clone(),
                0x06 => cbor_bytes!(pin_hash_enc),
                0x09 => permissions,
                0x0A => rp,
            },
            None => cbor_map! {
                0x01 => PIN_PROTOCOL_V2,
                0x02 => CLIENT_PIN_GET_TOKEN_USING_PIN_WITH_PERMS,
                0x03 => sess.client_cose_key.clone(),
                0x06 => cbor_bytes!(pin_hash_enc),
                0x09 => permissions,
            },
        };
        let (status, resp) = self.send_cbor(CTAP2_CLIENT_PIN, Some(req), sig_wire, wire_log)?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!(
                "PIN token failed: {}",
                ctap_status_name(status)
            ));
        }
        let map = resp
            .and_then(|v| v.extract_map())
            .ok_or_else(|| "missing pinUvAuthToken map".to_string())?;
        let token_enc = map_get(&map, cbor_int!(2))
            .and_then(|v| v.clone().extract_byte_string())
            .ok_or_else(|| "missing encrypted token".to_string())?;
        let token_vec = sess.decrypt(&token_enc)?;
        let token: [u8; 32] = token_vec
            .try_into()
            .map_err(|_| "invalid 32B pinUvAuthToken".to_string())?;
        Ok((token, sess))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn make_credential(
        &mut self,
        rp_id: &str,
        user_name: &str,
        cose_alg: i64,
        resident_key: bool,
        cred_protect: Option<u64>,
        enable_hmac_secret: bool,
        cred_blob: Option<&[u8]>,
        pin: Option<&str>,
        mut sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<CreatedCredential, String> {
        let cdh = sha256(format!("mc-{rp_id}-{user_name}-{}", self.rng_seed).as_bytes());
        self.rng_seed = self.rng_seed.wrapping_add(1);

        let pin_auth = if let Some(p) = pin.filter(|s| !s.is_empty()) {
            let (tok, _) = self.acquire_pin_token(
                p,
                PERM_MC,
                Some(rp_id),
                sig_wire.as_deref_mut(),
                wire_log,
            )?;
            Some(hmac_sha256(&tok, &cdh))
        } else {
            None
        };

        let mut ext_entries: Vec<(cbor::Value, cbor::Value)> = Vec::new();
        if enable_hmac_secret {
            ext_entries.push((cbor_text!("hmac-secret"), cbor::Value::bool_value(true)));
        }
        if let Some(level) = cred_protect {
            ext_entries.push((cbor_text!("credProtect"), cbor::Value::unsigned(level)));
        }
        if let Some(blob) = cred_blob {
            ext_entries.push((cbor_text!("credBlob"), cbor_bytes!(blob.to_vec())));
        }

        let mut req_entries: Vec<(cbor::Value, cbor::Value)> = vec![
            (cbor_int!(1), cbor_bytes!(cdh.to_vec())),
            (
                cbor_int!(2),
                cbor_map! { "id" => rp_id, "name" => rp_id },
            ),
            (
                cbor_int!(3),
                cbor_map! {
                    "id" => cbor_bytes!(sha256(user_name.as_bytes())[..16].to_vec()),
                    "name" => user_name,
                    "displayName" => user_name,
                },
            ),
            (
                cbor_int!(4),
                cbor_array![cbor_map! { "alg" => cose_alg, "type" => "public-key" }],
            ),
        ];
        if !ext_entries.is_empty() {
            req_entries.push((cbor_int!(6), cbor::Value::map(ext_entries)));
        }
        if resident_key {
            req_entries.push((
                cbor_int!(7),
                cbor_map! { "rk" => true },
            ));
        }
        if let Some(auth) = pin_auth {
            req_entries.push((cbor_int!(8), cbor_bytes!(auth.to_vec())));
            req_entries.push((cbor_int!(9), cbor::Value::unsigned(PIN_PROTOCOL_V2)));
        }

        let t0 = Instant::now();
        let (status, resp) = self.send_cbor(
            CTAP2_MAKE_CREDENTIAL,
            Some(cbor::Value::map(req_entries)),
            sig_wire,
            wire_log,
        )?;
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("MakeCredential failed: {}", ctap_status_name(status)));
        }

        let map = resp
            .and_then(|v| v.extract_map())
            .ok_or_else(|| "MakeCredential missing CBOR map".to_string())?;
        let fmt = map_get(&map, cbor_int!(1))
            .and_then(|v| v.clone().extract_text_string())
            .unwrap_or_else(|| "none".to_string());
        let auth_data = map_get(&map, cbor_int!(2))
            .and_then(|v| v.clone().extract_byte_string())
            .ok_or_else(|| "MakeCredential missing authData".to_string())?;
        if auth_data.len() < 55 {
            return Err("MakeCredential authData truncated".to_string());
        }
        let flags = auth_data[32];
        let sign_count = u32::from_be_bytes(auth_data[33..37].try_into().unwrap());
        let cred_len = u16::from_be_bytes([auth_data[53], auth_data[54]]) as usize;
        if auth_data.len() < 55 + cred_len {
            return Err("MakeCredential credId truncated".to_string());
        }
        let cred_id = auth_data[55..55 + cred_len].to_vec();
        let cose_slice = &auth_data[55 + cred_len..];
        let cose_map = decode_first_cbor_map(cose_slice)?;
        let pub_x = map_get(&cose_map, cbor_int!(-2))
            .and_then(|v| v.clone().extract_byte_string())
            .unwrap_or_default();
        let pub_y = map_get(&cose_map, cbor_int!(-3))
            .and_then(|v| v.clone().extract_byte_string())
            .unwrap_or_default();

        Ok(CreatedCredential {
            rp_id: rp_id.to_string(),
            user_name: user_name.to_string(),
            cose_alg,
            cred_id_hex: hex_compact(&cred_id),
            cred_id,
            fmt,
            sign_count,
            flags,
            pub_x,
            pub_y,
            elapsed_ms,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_assertion(
        &mut self,
        rp_id: &str,
        allow_cred_id: Option<&[u8]>,
        verify_key: Option<(i64, &[u8], &[u8])>,
        hmac_salts: Option<&[u8]>,
        request_cred_blob: bool,
        pin: Option<&str>,
        mut sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<AssertionReport, String> {
        let cdh = sha256(format!("ga-{rp_id}-{}", self.rng_seed).as_bytes());
        self.rng_seed = self.rng_seed.wrapping_add(1);

        let mut pin_sess: Option<PinV2Client> = None;
        let pin_auth = if let Some(p) = pin.filter(|s| !s.is_empty()) {
            let (tok, sess) = self.acquire_pin_token(
                p,
                PERM_GA,
                Some(rp_id),
                sig_wire.as_deref_mut(),
                wire_log,
            )?;
            pin_sess = Some(sess);
            Some(hmac_sha256(&tok, &cdh))
        } else if hmac_salts.is_some() {
            pin_sess = Some(self.establish_pin_v2(sig_wire.as_deref_mut(), wire_log)?);
            None
        } else {
            None
        };

        let mut req_entries: Vec<(cbor::Value, cbor::Value)> = vec![
            (cbor_int!(1), cbor_text!(rp_id)),
            (cbor_int!(2), cbor_bytes!(cdh.to_vec())),
        ];
        if let Some(cid_bytes) = allow_cred_id {
            req_entries.push((
                cbor_int!(3),
                cbor_array![cbor_map! {
                    "id" => cbor_bytes!(cid_bytes.to_vec()),
                    "type" => "public-key",
                }],
            ));
        }

        let mut ext_entries: Vec<(cbor::Value, cbor::Value)> = Vec::new();
        if request_cred_blob {
            ext_entries.push((
                cbor_text!("credBlob"),
                cbor::Value::bool_value(true),
            ));
        }
        if let Some(salts) = hmac_salts {
            let sess = pin_sess
                .as_mut()
                .ok_or_else(|| "missing ECDH session for hmac-secret".to_string())?;
            let salt_enc = sess.encrypt(salts);
            let salt_auth = sess.authenticate(&salt_enc);
            ext_entries.push((
                cbor_text!("hmac-secret"),
                cbor_map! {
                    1 => sess.client_cose_key.clone(),
                    2 => cbor_bytes!(salt_enc),
                    3 => cbor_bytes!(salt_auth),
                    4 => PIN_PROTOCOL_V2,
                },
            ));
        }
        if !ext_entries.is_empty() {
            req_entries.push((cbor_int!(4), cbor::Value::map(ext_entries)));
        }
        if let Some(auth) = pin_auth {
            req_entries.push((cbor_int!(6), cbor_bytes!(auth.to_vec())));
            req_entries.push((cbor_int!(7), cbor::Value::unsigned(PIN_PROTOCOL_V2)));
        }

        let t0 = Instant::now();
        let (status, resp) = self.send_cbor(
            CTAP2_GET_ASSERTION,
            Some(cbor::Value::map(req_entries)),
            sig_wire,
            wire_log,
        )?;
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("GetAssertion failed: {}", ctap_status_name(status)));
        }
        let map = resp
            .and_then(|v| v.extract_map())
            .ok_or_else(|| "GetAssertion missing CBOR map".to_string())?;

        let cred_id = map_get(&map, cbor_int!(1))
            .and_then(|v| v.clone().extract_map())
            .and_then(|m| map_get(&m, cbor_text!("id")).cloned())
            .and_then(|v| v.extract_byte_string())
            .or_else(|| allow_cred_id.map(|s| s.to_vec()))
            .unwrap_or_default();

        let auth_data = map_get(&map, cbor_int!(2))
            .and_then(|v| v.clone().extract_byte_string())
            .ok_or_else(|| "GetAssertion missing authData".to_string())?;
        let signature = map_get(&map, cbor_int!(3))
            .and_then(|v| v.clone().extract_byte_string())
            .ok_or_else(|| "GetAssertion missing signature".to_string())?;
        let user_name = map_get(&map, cbor_int!(4))
            .and_then(|v| v.clone().extract_map())
            .and_then(|m| map_get(&m, cbor_text!("name")).cloned())
            .and_then(|v| v.extract_text_string());

        let flags = auth_data[32];
        let sign_count = u32::from_be_bytes(auth_data[33..37].try_into().unwrap());

        let signature_verified = verify_key.map(|(alg, px, py)| {
            let mut signed = Vec::with_capacity(auth_data.len() + cdh.len());
            signed.extend_from_slice(&auth_data);
            signed.extend_from_slice(&cdh);
            verify_cose_signature(alg, px, py, &signed, &signature)
        });

        let mut hmac_secret_bytes = None;
        let mut cred_blob = None;
        if (flags & ED_FLAG) != 0 && auth_data.len() > 37
            && let Ok(ext_val) = cbor::reader::read(&auth_data[37..])
            && let Some(ext_map) = ext_val.extract_map()
        {
            if let Some(enc) =
                map_get(&ext_map, cbor_text!("hmac-secret")).and_then(|v| v.clone().extract_byte_string())
                && let Some(sess) = &pin_sess
                && let Ok(pt) = sess.decrypt(&enc)
            {
                hmac_secret_bytes = Some(pt);
            }
            if let Some(blob) =
                map_get(&ext_map, cbor_text!("credBlob")).and_then(|v| v.clone().extract_byte_string())
            {
                cred_blob = Some(blob);
            }
        }

        Ok(AssertionReport {
            rp_id: rp_id.to_string(),
            cred_id,
            user_name,
            sign_count,
            flags,
            signature_verified,
            hmac_secret_hex: hmac_secret_bytes.as_deref().map(hex_compact),
            hmac_secret_bytes,
            cred_blob,
            elapsed_ms,
        })
    }

    /// Enumerate all discoverable passkeys via `CredentialManagement` (`0x0A`).
    pub fn list_credentials(
        &mut self,
        pin: &str,
        mut sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<CredManagementReport, String> {
        let (cm_tok, _) =
            self.acquire_pin_token(pin, PERM_CM, None, sig_wire.as_deref_mut(), wire_log)?;

        let meta_auth = hmac_sha256(&cm_tok, &[CRED_MGMT_GET_CREDS_METADATA as u8]);
        let (status, meta_resp) = self.send_cbor(
            CTAP2_CREDENTIAL_MANAGEMENT,
            Some(cbor_map! {
                1 => CRED_MGMT_GET_CREDS_METADATA,
                3 => PIN_PROTOCOL_V2,
                4 => cbor_bytes!(meta_auth.to_vec()),
            }),
            sig_wire.as_deref_mut(),
            wire_log,
        )?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("getCredsMetadata: {}", ctap_status_name(status)));
        }
        let meta_map = meta_resp
            .and_then(|v| v.extract_map())
            .ok_or_else(|| "missing credsMetadata map".to_string())?;
        let existing_rk_count = map_get(&meta_map, cbor_int!(1))
            .and_then(|v| v.clone().extract_unsigned())
            .unwrap_or(0);
        let remaining_rk_count = map_get(&meta_map, cbor_int!(2))
            .and_then(|v| v.clone().extract_unsigned())
            .unwrap_or(0);

        if existing_rk_count == 0 {
            return Ok(CredManagementReport {
                existing_rk_count,
                remaining_rk_count,
                credentials: Vec::new(),
            });
        }

        let rps_auth = hmac_sha256(&cm_tok, &[CRED_MGMT_ENUMERATE_RPS_BEGIN as u8]);
        let (status, rps_resp) = self.send_cbor(
            CTAP2_CREDENTIAL_MANAGEMENT,
            Some(cbor_map! {
                1 => CRED_MGMT_ENUMERATE_RPS_BEGIN,
                3 => PIN_PROTOCOL_V2,
                4 => cbor_bytes!(rps_auth.to_vec()),
            }),
            sig_wire.as_deref_mut(),
            wire_log,
        )?;
        if status == Ctap2StatusCode::CTAP2_ERR_NO_CREDENTIALS as u8 {
            return Ok(CredManagementReport {
                existing_rk_count,
                remaining_rk_count,
                credentials: Vec::new(),
            });
        }
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("enumerateRPsBegin: {}", ctap_status_name(status)));
        }

        let mut rps: Vec<(String, Vec<u8>)> = Vec::new();
        if let Some(first_rp_map) = rps_resp.and_then(|v| v.extract_map()) {
            let total_rps = map_get(&first_rp_map, cbor_int!(5))
                .and_then(|v| v.clone().extract_unsigned())
                .unwrap_or(1);
            if let Some(pair) = parse_rp_entry(&first_rp_map) {
                rps.push(pair);
            }
            for _ in 1..total_rps {
                let (st, next_rp) = self.send_cbor(
                    CTAP2_CREDENTIAL_MANAGEMENT,
                    Some(cbor_map! { 1 => CRED_MGMT_ENUMERATE_RPS_NEXT }),
                    sig_wire.as_deref_mut(),
                    wire_log,
                )?;
                if st == Ctap2StatusCode::CTAP2_OK as u8
                    && let Some(m) = next_rp.and_then(|v| v.extract_map())
                    && let Some(pair) = parse_rp_entry(&m)
                {
                    rps.push(pair);
                }
            }
        }

        let mut credentials = Vec::new();
        for (rp_id, rp_hash) in rps {
            let enum_params = cbor_map! { 1 => cbor_bytes!(rp_hash.clone()) };
            let mut enum_msg = vec![CRED_MGMT_ENUMERATE_CREDS_BEGIN as u8];
            let _ = cbor::writer::write(enum_params.clone(), &mut enum_msg);
            let enum_auth = hmac_sha256(&cm_tok, &enum_msg);
            let (st, c_resp) = self.send_cbor(
                CTAP2_CREDENTIAL_MANAGEMENT,
                Some(cbor_map! {
                    1 => CRED_MGMT_ENUMERATE_CREDS_BEGIN,
                    2 => enum_params,
                    3 => PIN_PROTOCOL_V2,
                    4 => cbor_bytes!(enum_auth.to_vec()),
                }),
                sig_wire.as_deref_mut(),
                wire_log,
            )?;
            if st != Ctap2StatusCode::CTAP2_OK as u8 {
                continue;
            }
            if let Some(c_map) = c_resp.and_then(|v| v.extract_map()) {
                let total_creds = map_get(&c_map, cbor_int!(9))
                    .and_then(|v| v.clone().extract_unsigned())
                    .unwrap_or(1);
                if let Some(summary) = parse_cred_entry(&rp_id, &rp_hash, &c_map) {
                    credentials.push(summary);
                }
                for _ in 1..total_creds {
                    let (nst, nresp) = self.send_cbor(
                        CTAP2_CREDENTIAL_MANAGEMENT,
                        Some(cbor_map! { 1 => CRED_MGMT_ENUMERATE_CREDS_NEXT }),
                        sig_wire.as_deref_mut(),
                        wire_log,
                    )?;
                    if nst == Ctap2StatusCode::CTAP2_OK as u8
                        && let Some(nm) = nresp.and_then(|v| v.extract_map())
                        && let Some(summary) = parse_cred_entry(&rp_id, &rp_hash, &nm)
                    {
                        credentials.push(summary);
                    }
                }
            }
        }

        Ok(CredManagementReport {
            existing_rk_count,
            remaining_rk_count,
            credentials,
        })
    }

    pub fn delete_credential(
        &mut self,
        pin: &str,
        cred_id: &[u8],
        mut sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<(), String> {
        let (cm_tok, _) =
            self.acquire_pin_token(pin, PERM_CM, None, sig_wire.as_deref_mut(), wire_log)?;
        let del_params = cbor_map! {
            2 => cbor_map! {
                "id" => cbor_bytes!(cred_id.to_vec()),
                "type" => "public-key",
            },
        };
        let mut del_msg = vec![CRED_MGMT_DELETE_CREDENTIAL as u8];
        let _ = cbor::writer::write(del_params.clone(), &mut del_msg);
        let del_auth = hmac_sha256(&cm_tok, &del_msg);
        let (status, _) = self.send_cbor(
            CTAP2_CREDENTIAL_MANAGEMENT,
            Some(cbor_map! {
                1 => CRED_MGMT_DELETE_CREDENTIAL,
                2 => del_params,
                3 => PIN_PROTOCOL_V2,
                4 => cbor_bytes!(del_auth.to_vec()),
            }),
            sig_wire,
            wire_log,
        )?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("deleteCredential: {}", ctap_status_name(status)));
        }
        Ok(())
    }

    pub fn toggle_always_uv(
        &mut self,
        pin: &str,
        mut sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<(), String> {
        let (acfg_tok, _) =
            self.acquire_pin_token(pin, PERM_ACFG, None, sig_wire.as_deref_mut(), wire_log)?;
        let mut msg = vec![0xFFu8; 32];
        msg.extend_from_slice(&[CTAP2_CONFIG, CONFIG_TOGGLE_ALWAYS_UV as u8]);
        let auth = hmac_sha256(&acfg_tok, &msg);
        let (status, _) = self.send_cbor(
            CTAP2_CONFIG,
            Some(cbor_map! {
                0x01 => CONFIG_TOGGLE_ALWAYS_UV,
                0x03 => PIN_PROTOCOL_V2,
                0x04 => cbor_bytes!(auth.to_vec()),
            }),
            sig_wire,
            wire_log,
        )?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("toggleAlwaysUv: {}", ctap_status_name(status)));
        }
        Ok(())
    }

    pub fn set_min_pin_length(
        &mut self,
        pin: &str,
        new_min: u64,
        mut sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<(), String> {
        let (acfg_tok, _) =
            self.acquire_pin_token(pin, PERM_ACFG, None, sig_wire.as_deref_mut(), wire_log)?;
        let params = cbor_map! { 0x01 => new_min };
        let mut msg = vec![0xFFu8; 32];
        msg.extend_from_slice(&[CTAP2_CONFIG, CONFIG_SET_MIN_PIN_LENGTH as u8]);
        let _ = cbor::writer::write(params.clone(), &mut msg);
        let auth = hmac_sha256(&acfg_tok, &msg);
        let (status, _) = self.send_cbor(
            CTAP2_CONFIG,
            Some(cbor_map! {
                0x01 => CONFIG_SET_MIN_PIN_LENGTH,
                0x02 => params,
                0x03 => PIN_PROTOCOL_V2,
                0x04 => cbor_bytes!(auth.to_vec()),
            }),
            sig_wire,
            wire_log,
        )?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("setMinPINLength: {}", ctap_status_name(status)));
        }
        Ok(())
    }

    pub fn authenticator_selection(
        &mut self,
        sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<(), String> {
        let (status, _) = self.send_cbor(CTAP2_SELECTION, None, sig_wire, wire_log)?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!(
                "authenticatorSelection: {}",
                ctap_status_name(status)
            ));
        }
        Ok(())
    }

    /// Test `CTAPHID_CANCEL` (`0x11`) while a simulated ceremony is awaiting User Presence!
    pub fn test_simulated_cancel_ceremony(
        &mut self,
        sig_wire: &mut SimulatedPresenceWire,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<u8, String> {
        let cid = self.ensure_cid(Some(sig_wire), wire_log)?;
        let CtapBackend::Sim(sim) = &mut self.backend else {
            return self
                .authenticator_selection(Some(sig_wire), wire_log)
                .map(|()| Ctap2StatusCode::CTAP2_OK as u8);
        };

        let prev_auto = sim.presence.is_auto_confirm();
        sim.presence.set_auto_confirm(false);
        sig_wire.record_up_prompt();

        let sel_pkts = frame_ctaphid_message(cid, CTAPHID_CBOR, &[CTAP2_SELECTION])?;
        let cancel_pkts = frame_ctaphid_message(cid, CTAPHID_CANCEL, &[])?;
        for p in sel_pkts {
            sim.ctap.env().usb.push_incoming(p);
        }
        for p in cancel_pkts {
            sim.ctap.env().usb.push_incoming(p);
        }
        while poll_hid_once(&mut sim.ctap, 50).map_err(|e| format!("{e:?}"))? {}
        sim.presence.set_auto_confirm(prev_auto);
        sig_wire.record_up_cancelled();

        let mut final_status = Ctap2StatusCode::CTAP2_ERR_KEEPALIVE_CANCEL as u8;
        while let Some(pkt) = sim.ctap.env().usb.pop_outgoing() {
            if (pkt[4] & 0x7F) == CTAPHID_CBOR && pkt[6] >= 1 {
                final_status = pkt[7];
            }
        }
        self.push_wire(
            wire_log,
            WireDir::Rx,
            format!("CTAPHID_CANCEL resolved -> {}", ctap_status_name(final_status)),
            &[final_status],
        );
        Ok(final_status)
    }

    /// Execute Dabaoski vendor `0x42` (`VENDOR_CMD_RAW_SIGN`) and cryptographically verify
    /// the returned DER ECDSA signature against `"baosk-raw-v1:" || domain_tag || digest`.
    pub fn vendor_raw_sign(
        &mut self,
        key_ref: &[u8],
        alg: RawSignAlgorithm,
        domain_tag: &str,
        message: &[u8],
        rp_id: Option<&str>,
        sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<RawSignSummary, String> {
        let digest: Vec<u8> = match alg {
            RawSignAlgorithm::Es256 => sha256(message).to_vec(),
            RawSignAlgorithm::Es384 => Sha384::digest(message).to_vec(),
        };
        let cose_alg = alg.cose_alg();
        let req = match rp_id {
            Some(rp) => cbor_map! {
                raw_req::KEY_REF => cbor_bytes!(key_ref.to_vec()),
                raw_req::ALG => cose_alg,
                raw_req::DOMAIN_TAG => domain_tag,
                raw_req::DIGEST => cbor_bytes!(digest.clone()),
                raw_req::RP_ID => rp,
            },
            None => cbor_map! {
                raw_req::KEY_REF => cbor_bytes!(key_ref.to_vec()),
                raw_req::ALG => cose_alg,
                raw_req::DOMAIN_TAG => domain_tag,
                raw_req::DIGEST => cbor_bytes!(digest.clone()),
            },
        };
        let t0 = Instant::now();
        let (status, val) = self.send_cbor(VENDOR_RAW_SIGN, Some(req), sig_wire, wire_log)?;
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("Vendor 0x42 RawSign: {}", ctap_status_name(status)));
        }
        let map = val
            .and_then(|v| v.extract_map())
            .ok_or_else(|| "Vendor 0x42 missing CBOR map".to_string())?;
        let signature_der = map_get(&map, cbor_int!(raw_resp::SIGNATURE))
            .and_then(|v| v.clone().extract_byte_string())
            .ok_or_else(|| "Vendor 0x42 missing signature".to_string())?;
        let pub_cose = map_get(&map, cbor_int!(raw_resp::PUBLIC_KEY))
            .and_then(|v| v.clone().extract_map())
            .ok_or_else(|| "Vendor 0x42 missing public key".to_string())?;
        let px = map_get(&pub_cose, cbor_int!(-2))
            .and_then(|v| v.clone().extract_byte_string())
            .unwrap_or_default();
        let py = map_get(&pub_cose, cbor_int!(-3))
            .and_then(|v| v.clone().extract_byte_string())
            .unwrap_or_default();

        let signed_payload = build_raw_sign_message(domain_tag, &digest);
        let verified = verify_cose_signature(cose_alg, &px, &py, &signed_payload, &signature_der);

        Ok(RawSignSummary {
            domain_tag: domain_tag.to_string(),
            cose_alg,
            signature_hex: hex_compact(&signature_der),
            signature_der,
            verified,
            elapsed_ms,
        })
    }

    pub fn factory_reset(
        &mut self,
        sig_wire: Option<&mut SimulatedPresenceWire>,
        wire_log: &mut Vec<WireFrameLog>,
    ) -> Result<(), String> {
        let (status, _) = self.send_cbor(CTAP2_RESET, None, sig_wire, wire_log)?;
        if status != Ctap2StatusCode::CTAP2_OK as u8 {
            return Err(format!("Reset failed: {}", ctap_status_name(status)));
        }
        Ok(())
    }
}

struct PinV2Client {
    client_cose_key: cbor::Value,
    aes_key: <SoftwareCrypto as Crypto>::Aes256,
    hmac_key: [u8; 32],
    iv_rng: TestEntropy,
}

impl PinV2Client {
    fn encrypt(&mut self, plaintext: &[u8]) -> Vec<u8> {
        let mut iv = [0u8; 16];
        self.iv_rng.fill_random(&mut iv);
        let mut ct = plaintext.to_vec();
        self.aes_key.encrypt_cbc(&iv, &mut ct);
        let mut out = Vec::with_capacity(16 + ct.len());
        out.extend_from_slice(&iv);
        out.extend_from_slice(&ct);
        out
    }

    fn decrypt(&self, iv_and_ct: &[u8]) -> Result<Vec<u8>, String> {
        if iv_and_ct.len() < 16 || iv_and_ct.len() % 16 != 0 {
            return Err("invalid PIN v2 ciphertext length".to_string());
        }
        let iv: [u8; 16] = iv_and_ct[..16].try_into().unwrap();
        let mut pt = iv_and_ct[16..].to_vec();
        self.aes_key.decrypt_cbc(&iv, &mut pt);
        Ok(pt)
    }

    fn authenticate(&self, msg: &[u8]) -> Vec<u8> {
        hmac_sha256(&self.hmac_key, msg).to_vec()
    }
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    <SoftwareCrypto as Crypto>::Sha256::digest(data)
}

pub fn hmac_sha256(key: &[u8; 32], msg: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    <SoftwareCrypto as Crypto>::Hmac256::mac(key, msg, &mut out);
    out
}

pub fn hex_compact(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn map_get(map: &[(cbor::Value, cbor::Value)], key: cbor::Value) -> Option<&cbor::Value> {
    map.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
}

fn decode_first_cbor_map(slice: &[u8]) -> Result<Vec<(cbor::Value, cbor::Value)>, String> {
    if let Ok(v) = cbor::reader::read(slice)
        && let Some(m) = v.extract_map()
    {
        return Ok(m);
    }
    for split in 1..slice.len() {
        if let Ok(v) = cbor::reader::read(&slice[..split])
            && cbor::reader::read(&slice[split..]).is_ok()
            && let Some(m) = v.extract_map()
        {
            return Ok(m);
        }
    }
    Err("unable to decode COSE key CBOR map from authData".to_string())
}

fn parse_rp_entry(m: &[(cbor::Value, cbor::Value)]) -> Option<(String, Vec<u8>)> {
    let rp_hash = map_get(m, cbor_int!(4))?.clone().extract_byte_string()?;
    let rp_id = map_get(m, cbor_int!(3))
        .and_then(|v| v.clone().extract_map())
        .and_then(|rm| map_get(&rm, cbor_text!("id")).cloned())
        .and_then(|v| v.extract_text_string())
        .unwrap_or_else(|| format!("rp:{}", &hex_compact(&rp_hash)[..12]));
    Some((rp_id, rp_hash))
}

fn parse_cred_entry(
    rp_id: &str,
    rp_hash: &[u8],
    m: &[(cbor::Value, cbor::Value)],
) -> Option<StoredCredentialSummary> {
    let user_map = map_get(m, cbor_int!(6))
        .and_then(|v| v.clone().extract_map())
        .unwrap_or_default();
    let user_name = map_get(&user_map, cbor_text!("name"))
        .and_then(|v| v.clone().extract_text_string())
        .unwrap_or_else(|| "(unnamed)".to_string());
    let user_display_name = map_get(&user_map, cbor_text!("displayName"))
        .and_then(|v| v.clone().extract_text_string())
        .unwrap_or_else(|| user_name.clone());
    let cred_desc = map_get(m, cbor_int!(7))?.clone().extract_map()?;
    let cred_id = map_get(&cred_desc, cbor_text!("id"))?
        .clone()
        .extract_byte_string()?;
    let cose_alg = map_get(m, cbor_int!(8))
        .and_then(|v| v.clone().extract_map())
        .and_then(|pk| map_get(&pk, cbor_int!(3)).cloned())
        .and_then(|v| v.extract_integer())
        .unwrap_or(COSE_ALG_ES256);
    let cred_protect = map_get(m, cbor_int!(10))
        .and_then(|v| v.clone().extract_unsigned())
        .unwrap_or(1);

    Some(StoredCredentialSummary {
        rp_id: rp_id.to_string(),
        rp_id_hash_hex: hex_compact(rp_hash),
        cred_id_hex: hex_compact(&cred_id),
        cred_id,
        user_name,
        user_display_name,
        cose_alg,
        cred_protect,
    })
}

pub fn verify_cose_signature(
    cose_alg: i64,
    pub_x: &[u8],
    pub_y: &[u8],
    message: &[u8],
    der_sig: &[u8],
) -> bool {
    match cose_alg {
        COSE_ALG_ES256 => {
            let (Ok(x), Ok(y)) = (<[u8; 32]>::try_from(pub_x), <[u8; 32]>::try_from(pub_y)) else {
                return false;
            };
            let sec1 = p256::Sec1Point::from_affine_coordinates((&x).into(), (&y).into(), false);
            let Ok(vk) = p256::ecdsa::VerifyingKey::from_sec1_point(&sec1) else {
                return false;
            };
            let Ok(sig) = p256::ecdsa::Signature::from_der(der_sig) else {
                return false;
            };
            vk.verify(message, &sig).is_ok()
        }
        COSE_ALG_ES384 => {
            let (Ok(x), Ok(y)) = (<[u8; 48]>::try_from(pub_x), <[u8; 48]>::try_from(pub_y)) else {
                return false;
            };
            let sec1 = p384::Sec1Point::from_affine_coordinates((&x).into(), (&y).into(), false);
            let Ok(vk) = p384::ecdsa::VerifyingKey::from_sec1_point(&sec1) else {
                return false;
            };
            let Ok(sig) = p384::ecdsa::Signature::from_der(der_sig) else {
                return false;
            };
            vk.verify(message, &sig).is_ok()
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendor_telemetry_uses_0x44_and_labels_active_commands() {
        let mut client = CtapEngine::connect_auto(true, true);
        let mut wire_log = Vec::new();

        let summary = client.vendor_telemetry(None, &mut wire_log).unwrap();
        let request = wire_log
            .iter()
            .find(|frame| {
                matches!(frame.dir, WireDir::Tx) && frame.summary.starts_with("CTAPHID cmd=0x90")
            })
            .unwrap();
        assert_eq!(request.raw_hex, "44");
        assert_eq!(request.byte_len, 1);
        for name in [
            "vendor-0x42-raw-sign",
            "vendor-0x43-provision",
            "vendor-0x44-telemetry",
        ] {
            assert!(summary.active_capability_names.contains(&name));
        }
    }

    #[test]
    fn legacy_credential_management_returns_metadata_with_provisioning_enabled() {
        let mut client = CtapEngine::connect_auto(true, true);
        let mut wire_log = Vec::new();
        let pin = "246810";
        client.set_pin(pin, None, &mut wire_log).unwrap();
        let (token, _) = client
            .acquire_pin_token(pin, PERM_CM, None, None, &mut wire_log)
            .unwrap();
        let auth = hmac_sha256(&token, &[CRED_MGMT_GET_CREDS_METADATA as u8]);
        let request = cbor_map! {
            1 => CRED_MGMT_GET_CREDS_METADATA,
            3 => PIN_PROTOCOL_V2,
            4 => cbor_bytes!(auth.to_vec()),
        };
        let (status, legacy) = client
            .send_cbor(0x41, Some(request.clone()), None, &mut wire_log)
            .unwrap();
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        assert!(legacy.is_some());

        let (status, canonical) = client
            .send_cbor(CTAP2_CREDENTIAL_MANAGEMENT, Some(request), None, &mut wire_log)
            .unwrap();
        assert_eq!(status, Ctap2StatusCode::CTAP2_OK as u8);
        assert_eq!(legacy, canonical);
    }
}
