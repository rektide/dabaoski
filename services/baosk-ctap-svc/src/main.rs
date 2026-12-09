//! `baosk-ctap-svc` — Xous CTAP2 authenticator service for Dabao (Baochip-1x).
//!
//! Owns the `usb-bao1x` FIDO HID interface and delegates RRAM persistence to
//! `baosk-store-svc` and physical user presence / LED wink to `baosk-presence-svc`.
//!
//! Build modes:
//! - With feature `ctap-bringup` (default during M1 bring-up): runs the lightweight
//!   `baosk_usb::bringup::BringupResponder` (`CTAPHID_INIT` + `CTAPHID_PING`) so USB HID
//!   framing can be verified before enabling full CTAP2.1.
//! - Without `ctap-bringup` (`--no-default-features --features bao1x,board-dabao`):
//!   runs full `opensk::Ctap<BaoskEnv<...>>` (CTAP2.1 + ES256 + ES384).

use baosk_presence_svc::PresenceClient;
use baosk_store_svc::StoreClient;
use usb_bao1x::{RawFidoReport, UsbHid};

#[cfg(not(feature = "ctap-bringup"))]
use baosk_crypto::CheckedEntropy;
#[cfg(all(not(feature = "ctap-bringup"), feature = "board-dabao"))]
use baosk_crypto::EntropySource;
#[cfg(not(feature = "ctap-bringup"))]
use baosk_env::{
    BaoskEnv, clock::ClockProvider, customization::BaoskCustomization, opensk::Ctap, poll_hid_once,
};
#[cfg(not(feature = "ctap-bringup"))]
use baosk_presence::PresenceProvider;
#[cfg(not(feature = "ctap-bringup"))]
use baosk_usb::{FidoTransport, HidPacket, RecvOutcome, TransportError};

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!("baosk-ctap-svc starting (PID {})", xous::process::id());

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");
    let tt = ticktimer::Ticktimer::new().unwrap();

    #[cfg(feature = "board-dabao")]
    let soft_reset = {
        let hal = bao1x_hal_service::Hal::new();
        hal.set_preemption(true);
        let clk = bao1x_hal_service::ClockManager::new();
        let reason = clk.reset_reason();
        log::info!("baosk-ctap-svc reset_reason: {:?}", reason);
        reason.sw_chip_reset() || reason.sw_core_reset()
    };

    #[cfg(not(feature = "board-dabao"))]
    let soft_reset = false;

    // Connect to sibling baosk Xous services (each enforces max_conns = Some(1)).
    let store = StoreClient::new(&xns).expect("failed to connect to baosk-store-svc");
    if let Err(e) = store.init() {
        log::error!("baosk-store-svc init failed: {e}");
    }
    let presence = PresenceClient::new(&xns).expect("failed to connect to baosk-presence-svc");

    // Brief settle time for USB enumeration.
    tt.sleep_ms(500).ok();

    #[cfg(feature = "ctap-bringup")]
    {
        let _ = (presence, soft_reset);
        spawn_ctap_bringup_worker();
    }

    #[cfg(not(feature = "ctap-bringup"))]
    spawn_opensk_worker(store, presence, soft_reset);

    loop {
        tt.sleep_ms(2_000).ok();
    }
}

/// Milestone 1 bring-up worker: owns `usb-bao1x` FIDO HID and runs
/// `baosk_usb::bringup::BringupResponder` (`CTAPHID_INIT` + `CTAPHID_PING`).
#[cfg(feature = "ctap-bringup")]
fn spawn_ctap_bringup_worker() {
    let _ = std::thread::spawn(|| {
        log::info!("baosk-ctap-svc CTAPHID bring-up worker started");
        let usb = UsbHid::new();
        let mut responder = baosk_usb::bringup::BringupResponder::new();
        let mut errcnt = 0usize;

        loop {
            match usb.u2f_wait_incoming() {
                Ok(msg) => {
                    log::debug!("ctap rx: {:02x?}", &msg.packet[..16]);
                    if let Some(reply) = responder.process_packet(&msg.packet) {
                        let mut resp = RawFidoReport::default();
                        resp.packet = reply;
                        if let Err(e) = usb.u2f_send(resp) {
                            log::warn!("ctap tx error: {e:?}");
                        }
                    }
                }
                Err(e) => {
                    if errcnt < 8 {
                        log::warn!("ctap rx error: {e:?}");
                    }
                    errcnt = errcnt.saturating_add(1);
                }
            }
        }
    });
}

#[cfg(not(feature = "ctap-bringup"))]
struct DabaoUsbTransport {
    usb: UsbHid,
}

#[cfg(not(feature = "ctap-bringup"))]
impl DabaoUsbTransport {
    fn new() -> Self {
        Self { usb: UsbHid::new() }
    }
}

#[cfg(not(feature = "ctap-bringup"))]
impl FidoTransport for DabaoUsbTransport {
    fn send_packet(&mut self, packet: &HidPacket) -> Result<(), TransportError> {
        let mut report = RawFidoReport::default();
        report.packet = *packet;
        self.usb.u2f_send(report).map_err(|err| match err {
            xous::Error::AccessDenied => TransportError::AccessDenied,
            xous::Error::ProcessTerminated => TransportError::Disconnected,
            _ => TransportError::Internal,
        })
    }

    fn recv_packet(&mut self, timeout_ms: Option<u64>) -> Result<RecvOutcome, TransportError> {
        let res = match timeout_ms {
            Some(ms) => self.usb.u2f_wait_incoming_timeout(ms),
            None => self.usb.u2f_wait_incoming(),
        };
        match res {
            Ok(msg) => Ok(RecvOutcome::Packet(msg.packet)),
            Err(xous::Error::Timeout) => Ok(RecvOutcome::Timeout),
            Err(xous::Error::AccessDenied) => Err(TransportError::AccessDenied),
            Err(xous::Error::ProcessTerminated) => Err(TransportError::Disconnected),
            Err(_) => Err(TransportError::Internal),
        }
    }
}

#[cfg(not(feature = "ctap-bringup"))]
struct TicktimerClock {
    tt: ticktimer::Ticktimer,
}

#[cfg(not(feature = "ctap-bringup"))]
impl TicktimerClock {
    fn new() -> Self {
        Self {
            tt: ticktimer::Ticktimer::new().expect("failed to connect to ticktimer"),
        }
    }
}

#[cfg(not(feature = "ctap-bringup"))]
impl ClockProvider for TicktimerClock {
    fn now_ms(&self) -> u64 {
        self.tt.elapsed_ms()
    }
}

/// Hardware TRNG adapter for Dabao (`board-dabao`).
///
/// Audited against `xous-core@ce9a96e16` (`bao1x-hal-service/src/trng/dabao.rs`):
/// on Dabao, `Trng` draws 256-bit seeds directly from the kernel's conditioned
/// hardware RO-TRNG (`xous::create_server_id()`) into an in-process `ChaCha8Rng`
/// reseeded every 128 draws (avoiding `_TRNG manager_` IPC overhead and any
/// dependency on `getrandom 0.2`). `fill_bytes_via_next` pulls 64-bit chunks
/// with half the reseed-check overhead of `fill_buf(&mut [u32])`.
///
/// Wrapped in [`CheckedEntropy`] so stuck/zero/repeated 32-byte blocks fail loud.
#[cfg(all(not(feature = "ctap-bringup"), feature = "board-dabao"))]
struct DabaoTrngEntropy {
    trng: bao1x_hal_service::trng::Trng,
}

#[cfg(all(not(feature = "ctap-bringup"), feature = "board-dabao"))]
impl DabaoTrngEntropy {
    fn new(xns: &xous_names::XousNames) -> Self {
        // Startup probe on the raw kernel RO-TRNG pool (`create_server_id`)
        // before `dabao::Trng` seeds `ChaCha8Rng`, catching a dead/stuck
        // peripheral that a CSPRNG layer would otherwise mask.
        let probe_a = xous::create_server_id()
            .expect("Dabao kernel TRNG startup probe A failed")
            .to_array();
        let probe_b = xous::create_server_id()
            .expect("Dabao kernel TRNG startup probe B failed")
            .to_array();
        assert!(
            probe_a != [0; 4]
                && probe_a != [u32::MAX; 4]
                && probe_b != [0; 4]
                && probe_b != [u32::MAX; 4]
                && probe_a != probe_b,
            "Dabao kernel TRNG failed startup health check"
        );

        Self {
            trng: bao1x_hal_service::trng::Trng::new(xns)
                .expect("failed to initialize Dabao TRNG"),
        }
    }
}

#[cfg(all(not(feature = "ctap-bringup"), feature = "board-dabao"))]
impl EntropySource for DabaoTrngEntropy {
    fn fill_random(&mut self, dest: &mut [u8]) {
        self.trng.fill_bytes_via_next(dest);
    }
}

/// Full OpenSK CTAP2.1 + ES256/ES384 worker wired to `baosk-store-svc`,
/// `baosk-presence-svc`, `usb-bao1x`, `ticktimer`, and Dabao's health-checked
/// hardware TRNG.
#[cfg(not(feature = "ctap-bringup"))]
fn spawn_opensk_worker(store: StoreClient, presence: PresenceClient, soft_reset: bool) {
    let _ = std::thread::spawn(move || {
        log::info!("baosk-ctap-svc OpenSK CTAP2.1 (ES256+ES384) worker started");
        let usb = DabaoUsbTransport::new();
        let clock = TicktimerClock::new();
        let backoff_tt = ticktimer::Ticktimer::new().expect("failed to connect to ticktimer");

        #[cfg(feature = "board-dabao")]
        let rng = {
            let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");
            CheckedEntropy::new(DabaoTrngEntropy::new(&xns))
        };

        #[cfg(not(feature = "board-dabao"))]
        let rng = CheckedEntropy::new(baosk_crypto::TestEntropy::new(0xBA05_0002));

        let env = BaoskEnv::new(
            store,
            usb,
            rng,
            presence,
            clock,
            BaoskCustomization::dabao_default(),
            soft_reset,
        );
        let mut ctap = Ctap::new(env);
        let mut wink_active = false;
        let mut errcnt = 0usize;

        loop {
            match poll_hid_once(&mut ctap, 100) {
                Ok(_) => {
                    errcnt = 0;
                }
                Err(code) => {
                    if errcnt < 8 {
                        log::warn!("opensk poll_hid_once error: {code:?}");
                    }
                    errcnt = errcnt.saturating_add(1);
                    // Avoid tight spin loop if USB is temporarily disconnected.
                    backoff_tt.sleep_ms(50).ok();
                }
            }

            // Edge-triggered sync of OpenSK's 5s CTAPHID_WINK timer to baosk-presence-svc.
            let should_wink = ctap.should_wink();
            if should_wink != wink_active {
                ctap.env().user_presence.set_wink(should_wink);
                wink_active = should_wink;
            }
        }
    });
}
