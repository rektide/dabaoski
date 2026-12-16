//! `dabaoski-piv-svc` — Opt-in Isolated NIST SP 800-73 ECC PIV (P-256 & P-384)
//! Smartcard Applet Service for Baochip Dabao (Baochip-1x).
//!
//! ## Isolation & Hardware Architecture
//! - **Process boundary**: Runs in its own Xous PID, registering
//!   `"_baosk piv applet_"` (`max_conns = Some(1)`). Completely OFF by default
//!   so stock FIDO2 `xous.uf2` / `apps.uf2` builds are 100% unchanged.
//! - **Dedicated RRAM bank**: Persists PIV PIN/PUK hashes, `9B` management key,
//!   wrapped slot key handles (`9A`/`9C`/`9D`/`9E`), and sharded X.509
//!   certificates in `xous-core-keysize`'s reserved **second 256 KiB RRAM bank**
//!   (`slots 9,728..17,920`, `64 × 4,096 B` pages = `64,003` usable words),
//!   disjoint from both stock `0..1,536` and FIDO2 `1,536..9,728`. Fails closed
//!   with `AccessDenied` if accidentally booted on stock 1,536-slot `xous.uf2`.
//! - **Independent keystore domain**: Derives two domain-separated 256-bit keys
//!   from Dabao `keystore` under `"baosk-piv-v1"` via `ParBlock` KDF (independent
//!   from `"baosk-store-v1"`, `"baosk-crypto-v1"`, and `"baosk-pqc-v1"`):
//!   one for `RramPivStore` AEAD encryption at rest, and one for opaque ECC
//!   private-key handle wrapping inside `SoftwarePivCrypto`.
//! - **Zero MMIO contention**: Uses RISC-V **`Zkn`** user-mode AES-256
//!   instructions (`aes/bao1x`) and software `sha2 0.11` (never touches
//!   `dabaoski-crypto-svc`'s exclusive ComboHash MMIO `0x4002_b000`).
//! - **Physical touch (`PB12`) & telemetry**: Connects lazily to
//!   `dabaoski-presence-svc` (`PresenceClient`), plus optional `dabao-ctl-svc`
//!   (`delegated-ctl`) and `dabao-indicator-svc` (`delegated-indicator`).
//! - **Transport abstraction**:
//!   - Default: zero-`rkyv` single-page (`4 KiB`) Xous IPC APDU server
//!     (`PivIpcOpcode::SendApdu`), compiling cleanly against stock `xous-core@ce9a96e16`.
//!   - Opt-in `--features usb-ccid` (paired with `~/src/xous-core-ccid`):
//!     drives USB CCID via `usb.ccid_wait_incoming()` / `usb.ccid_send()` and
//!     emits `usb.ccid_send_wtx()` keepalives every 500 ms during `PB12` touch waits.

use dabaoski_piv::applet::PIV_FIRMWARE_VERSION;
use dabaoski_piv::crypto::{PivAes256Block, PivWrappingKey, SoftPivHashers, SoftwarePivCrypto};
use dabaoski_piv::ipc::{
    PivIpcOpcode, PivIpcStatus, SERVER_NAME_DABAOSKI_PIV, decode_request_page, encode_response_page,
};
use dabaoski_piv::storage::PivStore;
use dabaoski_piv::{ClockProvider, PivApplet};
use dabaoski_presence::{PresenceOutcome, PresenceProvider};
use zeroize::Zeroize as _;

#[cfg(feature = "board-dabao")]
use dabaoski_piv::storage::{PIV_SLOT_COUNT, PIV_SLOT_START, RramPivStore};
#[cfg(not(feature = "board-dabao"))]
use dabaoski_piv::storage::MemPivStore;
#[cfg(feature = "board-dabao")]
use dabaoski_store::{SLOT_SIZE, SlotBackend, StoreError, WrappingKey};

/// Dedicated HKDF domain separator passed to Dabao's Xous `keystore` server.
#[cfg(feature = "board-dabao")]
const PIV_KEYSTORE_DOMAIN: &str = "baosk-piv-v1";

/// 12-byte derivation label for RRAM store AEAD wrapping key.
#[cfg(feature = "board-dabao")]
const PIV_STORE_LABEL: [u8; 12] = *b"baosk-piv-s\0";

/// 12-byte derivation label for opaque ECC key-handle wrapping key.
#[cfg(feature = "board-dabao")]
const PIV_HANDLE_LABEL: [u8; 12] = *b"baosk-piv-k\0";

/// Poll slice in milliseconds while awaiting physical `PB12` user touch.
const TOUCH_WAIT_STEP_MS: usize = 50;

/// Emit one USB CCID WTX (Waiting Time Extension) keepalive every 10 × 50 ms = 500 ms.
#[cfg(feature = "usb-ccid")]
const CCID_WTX_CADENCE_STEPS: u32 = 10;

/// Custom `dabao-ctl-svc` scalar telemetry source ID (`0x5049` = ASCII `"PI"`).
#[cfg(feature = "delegated-ctl")]
const CTL_SOURCE_PIV: usize = 0x5049;

/// Hardware RISC-V `Zkn` AES-256 block cipher wrapper (`xous-core/services/aes`
/// with `feature = "bao1x"`). Executes purely in user-mode ISA instructions
/// with zero MMIO contention against `dabaoski-crypto-svc`.
struct ZknAes256;

impl PivAes256Block for ZknAes256 {
    fn encrypt_block(key: &[u8; 32], block: &mut [u8; 16]) {
        use aes::cipher::{BlockEncrypt as _, KeyInit as _, generic_array::GenericArray};
        let mut cipher = aes::Aes256::new(GenericArray::from_slice(key));
        cipher.encrypt_block(GenericArray::from_mut_slice(block));
        #[cfg(feature = "bao1x")]
        cipher.clear();
    }

    fn decrypt_block(key: &[u8; 32], block: &mut [u8; 16]) {
        use aes::cipher::{BlockDecrypt as _, KeyInit as _, generic_array::GenericArray};
        let mut cipher = aes::Aes256::new(GenericArray::from_slice(key));
        cipher.decrypt_block(GenericArray::from_mut_slice(block));
        #[cfg(feature = "bao1x")]
        cipher.clear();
    }
}

/// RRAM slot backend over `xous-core-keysize`'s dedicated second 256 KiB bank
/// (`slots 9,728..17,920`, `8,192 × 32 B` slots, 4 KiB-aligned).
///
/// Fails closed with [`StoreError::AccessDenied`] on stock 1,536-slot `xous.uf2`
/// without touching legacy `0..1,536` or FIDO2 `1,536..9,728`.
#[cfg(feature = "board-dabao")]
struct DabaoPivSlotBackend {
    ks: keystore::Keystore,
}

#[cfg(feature = "board-dabao")]
impl DabaoPivSlotBackend {
    fn new(xns: &xous_names::XousNames) -> Self {
        Self {
            ks: keystore::Keystore::new(xns),
        }
    }
}

#[cfg(feature = "board-dabao")]
impl SlotBackend for DabaoPivSlotBackend {
    fn slot_count(&self) -> usize {
        PIV_SLOT_COUNT
    }

    fn read_slot(&self, index: usize) -> Result<[u8; SLOT_SIZE], StoreError> {
        if index >= PIV_SLOT_COUNT {
            return Err(StoreError::OutOfBounds {
                index,
                count: PIV_SLOT_COUNT,
            });
        }
        self.ks.read_app_key(PIV_SLOT_START + index).map_err(|err| {
            if err.to_usize() == 23 {
                StoreError::AccessDenied
            } else {
                StoreError::IoError
            }
        })
    }

    fn write_slot(&mut self, index: usize, data: &[u8; SLOT_SIZE]) -> Result<(), StoreError> {
        if index >= PIV_SLOT_COUNT {
            return Err(StoreError::OutOfBounds {
                index,
                count: PIV_SLOT_COUNT,
            });
        }
        self.ks
            .write_app_key(PIV_SLOT_START + index, data)
            .map_err(|err| {
                if err.to_usize() == 23 {
                    StoreError::AccessDenied
                } else {
                    StoreError::IoError
                }
            })
    }
}

/// Fail-closed lazy `dabaoski-presence-svc` (`PB12` touch) + optional indicator/ctl bridge.
struct XousPivPresence {
    client: Option<dabaoski_presence_svc::PresenceClient>,
    #[cfg(feature = "delegated-indicator")]
    indicator: dabao_indicator_svc::DabaoIndicatorClient,
    #[cfg(feature = "delegated-ctl")]
    ctl: dabao_ctl_svc::DabaoCtlClient,
}

impl XousPivPresence {
    fn new(xns: &xous_names::XousNames) -> Self {
        // Non-blocking connection attempt so missing or busy presence service never
        // deadlocks boot; `begin_check` / `poll_presence` fail closed as `Pending`.
        let client = xns
            .request_connection(dabaoski_presence::api::SERVER_NAME_DABAOSKI_PRESENCE)
            .ok()
            .and_then(|_| dabaoski_presence_svc::PresenceClient::new(xns).ok());
        Self {
            client,
            #[cfg(feature = "delegated-indicator")]
            indicator: dabao_indicator_svc::DabaoIndicatorClient::try_connect(xns),
            #[cfg(feature = "delegated-ctl")]
            ctl: dabao_ctl_svc::DabaoCtlClient::try_connect(xns),
        }
    }
}

impl PresenceProvider for XousPivPresence {
    fn begin_check(&mut self) {
        if let Some(ref c) = self.client {
            c.begin_check();
        }
        #[cfg(feature = "delegated-indicator")]
        self.indicator.set_check_active(true);
        #[cfg(feature = "delegated-ctl")]
        self.ctl
            .emit_up_event(dabao_ctl_svc::UpEventKind::Prompt);
    }

    fn poll_presence(&mut self) -> PresenceOutcome {
        match self.client {
            Some(ref c) => c.poll_presence(),
            None => PresenceOutcome::Pending,
        }
    }

    fn end_check(&mut self) {
        if let Some(ref c) = self.client {
            c.end_check();
        }
        #[cfg(feature = "delegated-indicator")]
        self.indicator.set_check_active(false);
    }

    fn set_wink(&mut self, active: bool) {
        if let Some(ref c) = self.client {
            c.set_wink(active);
        }
        #[cfg(feature = "delegated-indicator")]
        self.indicator.set_wink(active);
    }
}

/// Xous `ticktimer` clock with optional USB CCID WTX keepalive emission during touch waits.
struct XousPivClock {
    tt: ticktimer::Ticktimer,
    wait_steps: u32,
    #[cfg(feature = "usb-ccid")]
    usb: usb_bao1x::UsbHid,
}

impl XousPivClock {
    fn new(#[cfg(feature = "usb-ccid")] usb: usb_bao1x::UsbHid) -> Self {
        Self {
            tt: ticktimer::Ticktimer::new().expect("dabaoski-piv-svc: ticktimer init failed"),
            wait_steps: 0,
            #[cfg(feature = "usb-ccid")]
            usb,
        }
    }
}

impl ClockProvider for XousPivClock {
    fn now_ms(&self) -> u64 {
        self.tt.elapsed_ms()
    }

    fn on_touch_wait(&mut self) {
        self.tt.sleep_ms(TOUCH_WAIT_STEP_MS).ok();
        self.wait_steps = self.wait_steps.wrapping_add(1);
        #[cfg(feature = "usb-ccid")]
        if self.wait_steps % CCID_WTX_CADENCE_STEPS == 0 {
            let _ = self.usb.ccid_send_wtx();
        }
    }
}

#[cfg(feature = "board-dabao")]
fn init_piv_keys(xns: &xous_names::XousNames) -> (WrappingKey, PivWrappingKey) {
    let oracle = dabaoski_xous_keystore::DabaoKeystoreOracle::new(xns, PIV_KEYSTORE_DOMAIN);
    let store_key =
        dabaoski_store::key_wrap::derive_wrapping_key_for_label(&oracle, PIV_STORE_LABEL)
            .expect("dabaoski-piv-svc: failed to derive RRAM store wrapping key");
    let mut handle_raw =
        dabaoski_store::key_wrap::derive_wrapping_key_for_label(&oracle, PIV_HANDLE_LABEL)
            .expect("dabaoski-piv-svc: failed to derive ECC handle wrapping key");
    let handle_key = PivWrappingKey::new(*handle_raw.as_bytes());
    handle_raw.zeroize();
    (store_key, handle_key)
}

#[cfg(not(feature = "board-dabao"))]
fn serve_ipc<C, S, P, T>(sid: xous::SID, applet: &mut PivApplet<C, S, P, T>) -> !
where
    C: dabaoski_piv::PivCrypto,
    S: PivStore,
    P: PresenceProvider,
    T: ClockProvider,
{
    serve_ipc_inner(sid, applet)
}

#[cfg(all(feature = "board-dabao", not(feature = "usb-ccid")))]
fn serve_ipc<C, S, P, T>(sid: xous::SID, applet: &mut PivApplet<C, S, P, T>) -> !
where
    C: dabaoski_piv::PivCrypto,
    S: PivStore,
    P: PresenceProvider,
    T: ClockProvider,
{
    serve_ipc_inner(sid, applet)
}

#[cfg(not(feature = "usb-ccid"))]
fn serve_ipc_inner<C, S, P, T>(sid: xous::SID, applet: &mut PivApplet<C, S, P, T>) -> !
where
    C: dabaoski_piv::PivCrypto,
    S: PivStore,
    P: PresenceProvider,
    T: ClockProvider,
{
    loop {
        let mut msg = xous::receive_message(sid).expect("dabaoski-piv-svc receive_message failed");
        match PivIpcOpcode::try_from(msg.body.id()) {
            Ok(PivIpcOpcode::SendApdu) => {
                if let Some(mem) = msg.body.memory_message_mut() {
                    // SAFETY: `mem.buf` is a lent mutable 4 KiB Xous IPC page.
                    let page = unsafe {
                        core::slice::from_raw_parts_mut(mem.buf.as_mut_ptr(), mem.buf.len())
                    };
                    match decode_request_page(page) {
                        Ok(cmd) => {
                            let resp = applet.process_apdu_bytes(cmd);
                            encode_response_page(page, PivIpcStatus::Ok, &resp);
                        }
                        Err(status) => {
                            encode_response_page(page, status, &[]);
                        }
                    }
                }
            }
            Ok(PivIpcOpcode::ResetSession) => {
                applet.reset_volatile_state();
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, 0).ok();
                }
            }
            Ok(PivIpcOpcode::GetVersion) => {
                let [maj, min, pat] = PIV_FIRMWARE_VERSION;
                let packed = ((maj as usize) << 16) | ((min as usize) << 8) | (pat as usize);
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, packed).ok();
                }
            }
            Err(unknown) => {
                log::warn!("dabaoski-piv-svc: unknown opcode {unknown}");
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, usize::MAX).ok();
                }
            }
        }
    }
}

/// Opt-in USB CCID transport loop targeting `/home/rektide/src/xous-core-ccid`.
///
/// Receives raw ISO 7816-4 APDUs via `usb.ccid_wait_incoming()`, dispatches them
/// through `PivApplet` (emitting `usb.ccid_send_wtx()` keepalives every 500 ms
/// via `XousPivClock::on_touch_wait()` while waiting for `PB12` touch), and sends
/// raw response APDUs back via `usb.ccid_send()`.
#[cfg(feature = "usb-ccid")]
fn serve_ccid<C, S, P, T>(
    usb: &usb_bao1x::UsbHid,
    applet: &mut PivApplet<C, S, P, T>,
) -> !
where
    C: dabaoski_piv::PivCrypto,
    S: PivStore,
    P: PresenceProvider,
    T: ClockProvider,
{
    loop {
        match usb.ccid_wait_incoming() {
            Ok(cmd_apdu) => {
                if cmd_apdu.is_empty() {
                    applet.reset_volatile_state();
                    continue;
                }
                let resp = applet.process_apdu_bytes(&cmd_apdu);
                if let Err(err) = usb.ccid_send(&resp) {
                    log::warn!("dabaoski-piv-svc: ccid_send failed: {err:?}");
                }
            }
            Err(err) => {
                log::warn!("dabaoski-piv-svc: ccid_wait_incoming error: {err:?}");
                applet.reset_volatile_state();
            }
        }
    }
}

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!("dabaoski-piv-svc starting (PID {})", xous::process::id());

    let xns = xous_names::XousNames::new().expect("dabaoski-piv-svc: xous-names init failed");
    let sid = xns
        .register_name(SERVER_NAME_DABAOSKI_PIV, Some(1))
        .expect("dabaoski-piv-svc: failed to register server name");

    let presence = XousPivPresence::new(&xns);

    #[cfg(feature = "usb-ccid")]
    let usb_loop = usb_bao1x::UsbHid::new();
    #[cfg(feature = "usb-ccid")]
    let clock = XousPivClock::new(usb_bao1x::UsbHid::new());
    #[cfg(not(feature = "usb-ccid"))]
    let clock = XousPivClock::new();

    #[cfg(feature = "board-dabao")]
    let mut applet = {
        let (store_key, handle_key) = init_piv_keys(&xns);
        let trng_crypto = dabaoski_xous_trng::checked_dabao_trng(&xns);
        let trng_store = dabaoski_xous_trng::checked_dabao_trng(&xns);

        let backend = DabaoPivSlotBackend::new(&xns);
        let store = match RramPivStore::open(backend, &store_key, trng_store) {
            Ok(s) => s,
            Err((err, _)) => {
                panic!(
                    "dabaoski-piv-svc: failed to open second 256 KiB RRAM bank (slots 9728..17920): {err} (requires xous-core-keysize xous.uf2)"
                );
            }
        };
        let crypto = SoftwarePivCrypto::<ZknAes256, _, SoftPivHashers>::new(&handle_key, trng_crypto);
        drop(store_key);
        drop(handle_key);
        PivApplet::new(crypto, store, presence, clock)
    };

    #[cfg(not(feature = "board-dabao"))]
    let mut applet = {
        let handle_key = PivWrappingKey::new([0x50; 32]);
        let crypto = SoftwarePivCrypto::<ZknAes256, _, SoftPivHashers>::new(
            &handle_key,
            dabaoski_crypto::TestEntropy::new(0x5049_5601),
        );
        drop(handle_key);
        PivApplet::new(crypto, MemPivStore::new(), presence, clock)
    };

    #[cfg(feature = "delegated-ctl")]
    {
        let mut ctl = dabao_ctl_svc::DabaoCtlClient::try_connect(&xns);
        ctl.emit_custom_scalar(CTL_SOURCE_PIV, 1, 0, 0); // PIV applet ready
    }

    log::info!(
        "dabaoski-piv-svc ready on '{}' (ECC P-256/P-384, RRAM bank 9728..17920)",
        SERVER_NAME_DABAOSKI_PIV
    );

    #[cfg(feature = "usb-ccid")]
    {
        let _ = sid;
        serve_ccid(&usb_loop, &mut applet);
    }

    #[cfg(not(feature = "usb-ccid"))]
    {
        serve_ipc(sid, &mut applet);
    }
}
