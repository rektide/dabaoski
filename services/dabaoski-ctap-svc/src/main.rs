//! `dabaoski-ctap-svc` — Xous CTAP2 authenticator service for Dabao (Baochip-1x).
//!
//! Owns the `usb-bao1x` FIDO HID interface and delegates RRAM persistence to
//! `dabaoski-store-svc`, physical user presence / LED wink to `dabaoski-presence-svc`,
//! and all private-key ECC + HW `Zkn` AES-256 + TRNG operations to
//! `dabaoski-crypto-svc`.
//!
//! Event-driven architecture (full OpenSK mode):
//! - Registers a local Xous callback server `SID` with `dabaoski-presence-svc` so
//!   physical button/captouch confirmations push scalar `PresenceEvent` messages
//!   directly into this process without IPC polling.
//! - Spawns a dedicated USB RX reader thread blocking on `usb.u2f_wait_incoming()`
//!   (avoiding untested `u2f_wait_incoming_timeout`) and multiplexing incoming
//!   64-byte HID reports alongside presence events so `CTAPHID_CANCEL` or physical
//!   confirmation both wake `DabaoskiEnv::wait_with_timeout` immediately.
//!
//! Build modes:
//! - With feature `ctap-bringup` (default during M1 bring-up): runs the lightweight
//!   `dabaoski_usb::bringup::BringupResponder` (`CTAPHID_INIT` + `CTAPHID_PING`) so USB HID
//!   framing can be verified before enabling full CTAP2.1.
//! - Without `ctap-bringup` (`--no-default-features --features bao1x,board-dabao`):
//!   runs full `opensk::Ctap<DabaoskiEnv<...>>` (CTAP2.1 + ES256 + ES384).

use dabaoski_crypto_svc::CryptoClient;
#[cfg(not(feature = "ctap-bringup"))]
use dabaoski_crypto_svc::RemoteCrypto;
#[cfg(feature = "delegated-hid")]
use dabaoski_hid_svc::{HidClient, HidSender};
use dabaoski_presence_svc::PresenceClient;
use dabaoski_store_svc::StoreClient;
#[cfg(not(feature = "delegated-hid"))]
use usb_bao1x::{RawFidoReport, UsbDeviceState, UsbHid};

#[cfg(not(feature = "ctap-bringup"))]
use dabaoski_env::{
    DabaoskiEnv, clock::ClockProvider, customization::DabaoskiCustomization, opensk::Ctap, poll_hid_once,
};
#[cfg(not(feature = "ctap-bringup"))]
use dabaoski_presence::api::PresenceEvent;
#[cfg(not(feature = "ctap-bringup"))]
use dabaoski_presence::{PresenceOutcome, PresenceProvider};
#[cfg(not(feature = "ctap-bringup"))]
use dabaoski_usb::{FidoTransport, HidPacket, RecvOutcome, TransportError};
#[cfg(not(feature = "ctap-bringup"))]
use std::cell::RefCell;
#[cfg(not(feature = "ctap-bringup"))]
use std::collections::VecDeque;
#[cfg(not(feature = "ctap-bringup"))]
use std::rc::Rc;
#[cfg(all(not(feature = "ctap-bringup"), not(feature = "delegated-hid")))]
use std::sync::Arc;
#[cfg(not(feature = "ctap-bringup"))]
use std::sync::mpsc;
#[cfg(not(feature = "ctap-bringup"))]
use std::time::Duration;

/// Poll `usb.status()` briefly until `UsbDeviceState::Configured` (capped at
/// 500 ms) instead of sleeping unconditionally on boot.
#[cfg(not(feature = "delegated-hid"))]
fn wait_for_usb_configured(usb: &UsbHid, tt: &ticktimer::Ticktimer) {
    const MAX_WAIT_MS: u64 = 500;
    const POLL_STEP_MS: usize = 20;

    let start = tt.elapsed_ms();
    loop {
        let state = usb.status();
        if state == UsbDeviceState::Configured {
            log::info!(
                "dabaoski-ctap-svc: USB configured after {} ms",
                tt.elapsed_ms().saturating_sub(start)
            );
            return;
        }
        let elapsed = tt.elapsed_ms().saturating_sub(start);
        if elapsed >= MAX_WAIT_MS {
            log::info!(
                "dabaoski-ctap-svc: USB state is {:?} after {} ms; proceeding",
                state,
                elapsed
            );
            return;
        }
        tt.sleep_ms(POLL_STEP_MS).ok();
    }
}

#[cfg(all(feature = "hw-serial-ctl", not(feature = "delegated-hid")))]
use std::sync::Mutex;

#[cfg(all(feature = "hw-serial-ctl", not(feature = "delegated-hid")))]
#[derive(Clone)]
struct HwDiagLog {
    buf: std::sync::Arc<Mutex<String>>,
}

#[cfg(all(feature = "hw-serial-ctl", not(feature = "delegated-hid")))]
impl HwDiagLog {
    fn new() -> Self {
        Self {
            buf: std::sync::Arc::new(Mutex::new(String::new())),
        }
    }

    fn log_line(&self, usb: &UsbHid, line: &str) {
        log::info!("{line}");
        let mut framed = String::with_capacity(line.len() + 2);
        framed.push_str(line);
        framed.push_str("\r\n");
        if let Ok(mut guard) = self.buf.lock() {
            if guard.len() < 3072 {
                guard.push_str(&framed);
            }
        }
        let _ = usb.serial_send(framed.as_bytes());
    }

    fn dump_to(&self, usb: &UsbHid) {
        let snapshot = self
            .buf
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| String::from("diag lock poisoned\r\n"));
        for chunk in snapshot.as_bytes().chunks(512) {
            let _ = usb.serial_send(chunk);
        }
        let _ = usb.serial_send(b"--- END STATUS ---\r\n");
    }

    fn spawn_serial_ctl(&self) {
        let diag = self.clone();
        let _ = std::thread::spawn(move || {
            let usb = UsbHid::new();
            loop {
                let line = usb.serial_wait_ascii(Some('\n'));
                let cmd = line.trim();
                if cmd == "status" || cmd.is_empty() {
                    diag.dump_to(&usb);
                } else if cmd == "reboot" {
                    let _ = usb.serial_send(b"[dabaoski] rebooting to boot1...\r\n");
                    #[cfg(feature = "board-dabao")]
                    {
                        let tt = ticktimer::Ticktimer::new().unwrap();
                        tt.sleep_ms(50).ok();
                        let xns = xous_names::XousNames::new().unwrap();
                        if let Ok(conn) = xns.request_connection("_Suspend/resume manager_") {
                            // xous_api_susres::api::Opcode::{RebootRequest = 7, RebootSocConfirm = 8}
                            let _ = xous::send_message(conn, xous::Message::new_scalar(7, 0, 0, 0, 0));
                            let _ = xous::send_message(conn, xous::Message::new_scalar(8, 0, 0, 0, 0));
                        }
                    }
                } else {
                    let msg = format!("[dabaoski] unknown cmd: {cmd:?} (try: status, reboot)\r\n");
                    let _ = usb.serial_send(msg.as_bytes());
                }
            }
        });
    }
}

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!("dabaoski-ctap-svc starting (PID {})", xous::process::id());

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");
    #[cfg(not(feature = "delegated-hid"))]
    let tt = ticktimer::Ticktimer::new().unwrap();

    #[cfg(any(feature = "board-dabao", feature = "board-dabao-opt3"))]
    let (soft_reset, reset_desc) = {
        let hal = bao1x_hal_service::Hal::new();
        hal.set_preemption(true);
        let clk = bao1x_hal_service::ClockManager::new();
        let reason = clk.reset_reason();
        log::info!("dabaoski-ctap-svc reset_reason: {:?}", reason);
        (
            reason.sw_chip_reset() || reason.sw_core_reset(),
            format!("{reason:?}"),
        )
    };

    #[cfg(not(any(feature = "board-dabao", feature = "board-dabao-opt3")))]
    let (soft_reset, reset_desc) = (false, String::from("hosted"));
    let _ = &reset_desc;

    #[cfg(feature = "delegated-ctl")]
    let mut ctl = dabao_ctl_svc::DabaoCtlClient::try_connect(&xns);

    #[cfg(not(feature = "delegated-hid"))]
    let usb = {
        let u = UsbHid::new();
        wait_for_usb_configured(&u, &tt);
        u
    };

    #[cfg(feature = "delegated-hid")]
    let hid = HidClient::new(&xns).expect("failed to connect to dabaoski-hid-svc");

    #[cfg(all(feature = "hw-serial-ctl", not(feature = "delegated-hid")))]
    let diag = {
        let d = HwDiagLog::new();
        d.spawn_serial_ctl();
        d.log_line(
            &usb,
            &format!(
                "[dabaoski] ctap-svc PID={} usb={:?} reset_reason={}",
                xous::process::id(),
                usb.status(),
                reset_desc
            ),
        );
        d
    };

    // Connect to sibling Dabaoski Xous services (each enforces max_conns = Some(1)).
    #[cfg(all(feature = "hw-serial-ctl", not(feature = "delegated-hid")))]
    diag.log_line(&usb, "[dabaoski] connecting dabaoski-store-svc...");
    let store = StoreClient::new(&xns).expect("failed to connect to dabaoski-store-svc");
    let store_init_res = store.init();
    if let Err(e) = &store_init_res {
        log::error!("dabaoski-store-svc init failed: {e}");
        #[cfg(feature = "delegated-ctl")]
        ctl.emit_fault(dabao_ctl_svc::FaultKind::StorageError);
    }
    #[cfg(all(feature = "hw-serial-ctl", not(feature = "delegated-hid")))]
    {
        let stats_res = store.stats();
        diag.log_line(
            &usb,
            &format!("[dabaoski] store init={store_init_res:?} stats={stats_res:?}"),
        );
        diag.log_line(&usb, "[dabaoski] connecting dabaoski-presence-svc...");
    }

    let presence = PresenceClient::new(&xns).expect("failed to connect to dabaoski-presence-svc");
    #[cfg(all(feature = "hw-serial-ctl", not(feature = "delegated-hid")))]
    diag.log_line(&usb, "[dabaoski] presence connected; connecting dabaoski-crypto-svc...");

    let crypto = CryptoClient::init(&xns).expect("failed to connect to dabaoski-crypto-svc");
    #[cfg(all(feature = "hw-serial-ctl", not(feature = "delegated-hid")))]
    diag.log_line(&usb, "[dabaoski] crypto connected OK!");

    #[cfg(feature = "pqc-vault")]
    let _pqc = {
        let client = dabaoski_pqc_svc::PqcClient::try_connect(&xns);
        log::info!(
            "dabaoski-ctap-svc: optional dabaoski-pqc-svc {}",
            if client.is_some() {
                "connected"
            } else {
                "not present"
            }
        );
        client
    };

    #[cfg(feature = "delegated-ctl")]
    ctl.emit_ctap_op(1, 0, usize::from(soft_reset), 0);

    #[cfg(all(feature = "ctap-bringup", not(feature = "delegated-hid")))]
    {
        let _ = (store, presence, crypto, soft_reset);
        #[cfg(feature = "hw-serial-ctl")]
        run_ctap_bringup_worker(usb, &tt, Some(&diag));
        #[cfg(not(feature = "hw-serial-ctl"))]
        run_ctap_bringup_worker(usb, &tt);
    }

    #[cfg(all(feature = "ctap-bringup", feature = "delegated-hid"))]
    {
        let _ = (store, presence, crypto, soft_reset);
        run_ctap_bringup_delegated(hid);
    }

    #[cfg(all(not(feature = "ctap-bringup"), not(feature = "delegated-hid")))]
    {
        #[cfg(feature = "hw-serial-ctl")]
        diag.log_line(&usb, "[dabaoski] starting OpenSK CTAP2.1 worker...");
        run_opensk_service(store, presence, crypto, usb, soft_reset);
    }

    #[cfg(all(not(feature = "ctap-bringup"), feature = "delegated-hid"))]
    {
        run_opensk_service_delegated(store, presence, crypto, hid, soft_reset);
    }
}

#[cfg(all(feature = "ctap-bringup", feature = "delegated-hid"))]
fn run_ctap_bringup_delegated(hid: HidClient) -> ! {
    log::info!("dabaoski-ctap-svc CTAPHID bring-up worker started (delegated-hid)");
    let (mut tx, mut rx) = hid.split().expect("failed to split HidClient");
    let mut responder = dabaoski_usb::bringup::BringupResponder::new();
    loop {
        match rx.recv_packet_blocking() {
            Ok(pkt) => {
                if let Some(reply) = responder.process_packet(&pkt) {
                    let _ = tx.send_packet(&reply);
                }
            }
            Err(e) => {
                log::warn!("dabaoski-ctap-svc delegated hid rx error: {e:?}");
            }
        }
    }
}

/// Milestone 1 bring-up worker: owns `usb-bao1x` FIDO HID and runs
/// `dabaoski_usb::bringup::BringupResponder` (`CTAPHID_INIT` + `CTAPHID_PING`).
#[cfg(all(feature = "ctap-bringup", not(feature = "delegated-hid")))]
fn run_ctap_bringup_worker(
    usb: UsbHid,
    tt: &ticktimer::Ticktimer,
    #[cfg(feature = "hw-serial-ctl")] diag: Option<&HwDiagLog>,
) -> ! {
    log::info!("dabaoski-ctap-svc CTAPHID bring-up worker started");
    let mut responder = dabaoski_usb::bringup::BringupResponder::new();
    let mut errcnt = 0usize;

    #[cfg(feature = "hw-timeout-verify")]
    {
        for i in 0..3u8 {
            let t0 = tt.elapsed_ms();
            let res = usb.u2f_wait_incoming_timeout(250);
            let dt = tt.elapsed_ms().saturating_sub(t0);
            let msg = match res {
                Ok(pkt) => {
                    if let Some(reply) = responder.process_packet(&pkt.packet) {
                        let mut resp = RawFidoReport::default();
                        resp.packet = reply;
                        let _ = usb.u2f_send(resp);
                    }
                    format!(
                        "HW_VERIFY[baosk-ugy.2]: idle probe #{i} (req=250ms) early rx elapsed={dt}ms"
                    )
                }
                Err(e) => format!(
                    "HW_VERIFY[baosk-ugy.2]: idle probe #{i} (req=250ms) elapsed={dt}ms -> {e:?}"
                ),
            };
            if let Some(d) = diag {
                d.log_line(&usb, &msg);
            } else {
                log::info!("{msg}");
            }
        }
        if let Some(d) = diag {
            d.log_line(
                &usb,
                "[dabaoski] bring-up ready: entering blocking u2f_wait_incoming() CTAPHID loop",
            );
        }
    }

    let _ = tt;

    loop {
        match usb.u2f_wait_incoming() {
            Ok(msg) => {
                #[cfg(feature = "hw-serial-ctl")]
                if let Some(d) = diag {
                    d.log_line(
                        &usb,
                        &format!("[dabaoski] ctap rx cmd=0x{:02x}", msg.packet[4]),
                    );
                }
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
}

/// Unified event stream feeding the OpenSK worker thread from both the blocking
/// USB RX reader thread and the local Xous presence-event callback server SID.
#[cfg(not(feature = "ctap-bringup"))]
enum MuxEvent {
    UsbPacket(HidPacket),
    UsbError(TransportError),
    Presence(PresenceOutcome),
}

#[cfg(all(not(feature = "ctap-bringup"), not(feature = "delegated-hid")))]
fn map_usb_error(err: xous::Error) -> TransportError {
    match err {
        xous::Error::AccessDenied => TransportError::AccessDenied,
        xous::Error::ProcessTerminated => TransportError::Disconnected,
        _ => TransportError::Internal,
    }
}

/// Single-threaded event inbox owned by the OpenSK worker and shared via
/// `Rc<RefCell<_>>` between [`EventUsbTransport`] and [`EventPresenceProvider`].
#[cfg(not(feature = "ctap-bringup"))]
struct MuxConsumer {
    rx: mpsc::Receiver<MuxEvent>,
    clock: ticktimer::Ticktimer,
    pending_usb: VecDeque<Result<HidPacket, TransportError>>,
    check_active: bool,
    presence_outcome: PresenceOutcome,
}

#[cfg(not(feature = "ctap-bringup"))]
impl MuxConsumer {
    fn new(rx: mpsc::Receiver<MuxEvent>) -> Self {
        Self {
            rx,
            clock: ticktimer::Ticktimer::new().expect("failed to connect to ticktimer"),
            pending_usb: VecDeque::new(),
            check_active: false,
            presence_outcome: PresenceOutcome::Pending,
        }
    }

    fn handle_event(&mut self, event: MuxEvent) {
        match event {
            MuxEvent::UsbPacket(pkt) => self.pending_usb.push_back(Ok(pkt)),
            MuxEvent::UsbError(err) => self.pending_usb.push_back(Err(err)),
            MuxEvent::Presence(outcome) => {
                if self.check_active
                    && outcome != PresenceOutcome::Pending
                    && self.presence_outcome == PresenceOutcome::Pending
                {
                    self.presence_outcome = outcome;
                }
            }
        }
    }

    fn drain_nonblocking(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            self.handle_event(ev);
        }
    }

    fn begin_check(&mut self) {
        self.drain_nonblocking();
        self.check_active = true;
        self.presence_outcome = PresenceOutcome::Pending;
    }

    fn end_check(&mut self) {
        self.check_active = false;
        self.presence_outcome = PresenceOutcome::Pending;
        self.drain_nonblocking();
    }

    fn poll_presence(&mut self) -> PresenceOutcome {
        self.drain_nonblocking();
        self.presence_outcome
    }

    /// Wait for the next USB HID report, an asynchronous presence resolution
    /// (returning `RecvOutcome::Timeout` immediately so `DabaoskiEnv::wait_with_timeout`
    /// observes the resolved presence outcome with zero latency), or timeout.
    fn recv_usb(&mut self, timeout_ms: Option<u64>) -> Result<RecvOutcome, TransportError> {
        let start_ms = self.clock.elapsed_ms();
        loop {
            self.drain_nonblocking();
            if let Some(item) = self.pending_usb.pop_front() {
                return item.map(RecvOutcome::Packet);
            }
            if self.check_active && self.presence_outcome != PresenceOutcome::Pending {
                return Ok(RecvOutcome::Timeout);
            }

            match timeout_ms {
                Some(limit_ms) => {
                    let elapsed = self.clock.elapsed_ms().saturating_sub(start_ms);
                    let Some(remaining) = limit_ms.checked_sub(elapsed) else {
                        return Ok(RecvOutcome::Timeout);
                    };
                    if remaining == 0 {
                        return Ok(RecvOutcome::Timeout);
                    }
                    match self.rx.recv_timeout(Duration::from_millis(remaining)) {
                        Ok(ev) => self.handle_event(ev),
                        Err(mpsc::RecvTimeoutError::Timeout) => return Ok(RecvOutcome::Timeout),
                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                            return Err(TransportError::Disconnected);
                        }
                    }
                }
                None => match self.rx.recv() {
                    Ok(ev) => self.handle_event(ev),
                    Err(_) => return Err(TransportError::Disconnected),
                },
            }
        }
    }
}

#[cfg(all(not(feature = "ctap-bringup"), not(feature = "delegated-hid")))]
struct EventUsbTransport {
    usb: Arc<UsbHid>,
    mux: Rc<RefCell<MuxConsumer>>,
}

#[cfg(all(not(feature = "ctap-bringup"), not(feature = "delegated-hid")))]
impl FidoTransport for EventUsbTransport {
    fn send_packet(&mut self, packet: &HidPacket) -> Result<(), TransportError> {
        let mut report = RawFidoReport::default();
        report.packet = *packet;
        self.usb.u2f_send(report).map_err(map_usb_error)
    }

    fn recv_packet(&mut self, timeout_ms: Option<u64>) -> Result<RecvOutcome, TransportError> {
        self.mux.borrow_mut().recv_usb(timeout_ms)
    }
}

#[cfg(all(not(feature = "ctap-bringup"), feature = "delegated-hid"))]
struct DelegatedHidTransport {
    tx: HidSender,
    mux: Rc<RefCell<MuxConsumer>>,
}

#[cfg(all(not(feature = "ctap-bringup"), feature = "delegated-hid"))]
impl FidoTransport for DelegatedHidTransport {
    fn send_packet(&mut self, packet: &HidPacket) -> Result<(), TransportError> {
        self.tx.send_packet(packet)
    }

    fn recv_packet(&mut self, timeout_ms: Option<u64>) -> Result<RecvOutcome, TransportError> {
        self.mux.borrow_mut().recv_usb(timeout_ms)
    }
}

/// Opt-in [`dabaoski_hid_keepalive::KeepaliveObserver`] logging `CTAPHID_KEEPALIVE`
/// transitions at `info` and steady-state repeats at `debug`.
#[cfg(all(not(feature = "ctap-bringup"), feature = "signal-hid-keepalive"))]
struct LogKeepaliveObserver {
    last_cid: Option<[u8; 4]>,
    last_status: Option<dabaoski_hid_keepalive::KeepaliveStatus>,
}

#[cfg(all(not(feature = "ctap-bringup"), feature = "signal-hid-keepalive"))]
impl LogKeepaliveObserver {
    const fn new() -> Self {
        Self {
            last_cid: None,
            last_status: None,
        }
    }
}

#[cfg(all(not(feature = "ctap-bringup"), feature = "signal-hid-keepalive"))]
impl dabaoski_hid_keepalive::KeepaliveObserver for LogKeepaliveObserver {
    fn on_keepalive(&mut self, event: dabaoski_hid_keepalive::KeepaliveEvent) {
        let transitioned =
            self.last_cid != Some(event.cid) || self.last_status != Some(event.status);
        self.last_cid = Some(event.cid);
        self.last_status = Some(event.status);
        let cid = u32::from_be_bytes(event.cid);
        if transitioned {
            log::info!(
                "dabaoski-ctap-svc: CTAPHID_KEEPALIVE cid=0x{cid:08x} status={} (#{})",
                event.status,
                event.counter
            );
        } else {
            log::debug!(
                "dabaoski-ctap-svc: CTAPHID_KEEPALIVE cid=0x{cid:08x} status={} (#{})",
                event.status,
                event.counter
            );
        }
    }
}

/// Event-driven [`PresenceProvider`] backed by `dabaoski-presence-svc` plus local
/// Xous SID scalar callbacks (never calls `PresenceOpcode::Poll` in steady state).
#[cfg(not(feature = "ctap-bringup"))]
struct EventPresenceProvider {
    client: PresenceClient,
    mux: Rc<RefCell<MuxConsumer>>,
}

#[cfg(not(feature = "ctap-bringup"))]
impl PresenceProvider for EventPresenceProvider {
    fn begin_check(&mut self) {
        self.mux.borrow_mut().begin_check();
        self.client.begin_check();
    }

    fn poll_presence(&mut self) -> PresenceOutcome {
        self.mux.borrow_mut().poll_presence()
    }

    fn end_check(&mut self) {
        self.client.end_check();
        self.mux.borrow_mut().end_check();
    }

    fn set_wink(&mut self, active: bool) {
        self.client.set_wink(active);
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

/// Full OpenSK CTAP2.1 + ES256/ES384 service orchestration:
/// 1. Creates a local Xous callback server `SID` and registers it with `dabaoski-presence-svc`.
/// 2. Spawns a thin USB RX reader thread blocking on `usb.u2f_wait_incoming()`.
/// 3. Spawns the OpenSK CTAP2.1 worker consuming multiplexed USB + presence events.
/// 4. Serves the local Xous presence-event `SID` directly on the main thread.
#[cfg(all(not(feature = "ctap-bringup"), not(feature = "delegated-hid")))]
fn run_opensk_service(
    store: StoreClient,
    presence: PresenceClient,
    crypto: CryptoClient,
    usb: UsbHid,
    soft_reset: bool,
) -> ! {
    let event_sid = xous::create_server().expect("failed to create local presence event server");
    presence
        .register_listener(event_sid)
        .expect("failed to register presence event listener");

    let (event_tx, event_rx) = mpsc::channel::<MuxEvent>();
    let usb = Arc::new(usb);

    // Thin USB RX reader thread: blocks on `u2f_wait_incoming()` so we never
    // depend on upstream's untested `u2f_wait_incoming_timeout`.
    let usb_rx = Arc::clone(&usb);
    let usb_tx = event_tx.clone();
    let _ = std::thread::spawn(move || {
        let backoff_tt = ticktimer::Ticktimer::new().expect("failed to connect to ticktimer");
        loop {
            match usb_rx.u2f_wait_incoming() {
                Ok(msg) => {
                    if usb_tx.send(MuxEvent::UsbPacket(msg.packet)).is_err() {
                        break;
                    }
                }
                Err(err) => {
                    if usb_tx.send(MuxEvent::UsbError(map_usb_error(err))).is_err() {
                        break;
                    }
                    backoff_tt.sleep_ms(50).ok();
                }
            }
        }
    });

    // OpenSK CTAP2.1 worker thread.
    let _ = std::thread::spawn(move || {
        #[cfg(feature = "ed25519")]
        log::info!(
            "dabaoski-ctap-svc OpenSK CTAP2.1 (ES256+ES384+Ed25519) event-driven worker started"
        );
        #[cfg(not(feature = "ed25519"))]
        log::info!("dabaoski-ctap-svc OpenSK CTAP2.1 (ES256+ES384) event-driven worker started");
        let mux = Rc::new(RefCell::new(MuxConsumer::new(event_rx)));
        let raw_transport = EventUsbTransport {
            usb,
            mux: Rc::clone(&mux),
        };
        #[cfg(feature = "signal-hid-keepalive")]
        let transport = {
            log::info!("dabaoski-ctap-svc: signal-hid-keepalive observer enabled");
            dabaoski_hid_keepalive::KeepaliveTransport::with_observer(
                raw_transport,
                LogKeepaliveObserver::new(),
            )
        };
        #[cfg(not(feature = "signal-hid-keepalive"))]
        let transport = raw_transport;
        let event_presence = EventPresenceProvider {
            client: presence,
            mux,
        };
        let clock = TicktimerClock::new();
        let backoff_tt = ticktimer::Ticktimer::new().expect("failed to connect to ticktimer");

        let rng = crypto.entropy();

        let env: DabaoskiEnv<_, _, _, _, _, RemoteCrypto> = DabaoskiEnv::new(
            store,
            transport,
            rng,
            event_presence,
            clock,
            DabaoskiCustomization::dabao_default(),
            soft_reset,
        );
        #[cfg(feature = "ctap22")]
        {
            let caps = env.ctap22_capabilities();
            log::info!(
                "dabaoski-ctap-svc CTAP 2.2 capabilities compiled in: version={}, extensions={:?}, pinComplexityPolicy={:?}",
                caps.version(),
                caps.extensions(),
                caps.pin_complexity_policy,
            );
        }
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
                    backoff_tt.sleep_ms(50).ok();
                }
            }

            // Edge-triggered sync of OpenSK's 5s CTAPHID_WINK timer to dabaoski-presence-svc.
            let should_wink = ctap.should_wink();
            if should_wink != wink_active {
                ctap.env().user_presence.set_wink(should_wink);
                wink_active = should_wink;
            }
        }
    });

    // Local Xous event server loop receiving scalar PresenceEvent pushes from dabaoski-presence-svc.
    run_presence_event_loop(event_sid, event_tx);
}

/// Option 3 OpenSK CTAP2.1 service orchestration backed by isolated `dabaoski-hid-svc`
/// (`_baosk fido hid_`): zero `usb-bao1x` linked into `dabaoski-ctap-svc`.
#[cfg(all(not(feature = "ctap-bringup"), feature = "delegated-hid"))]
fn run_opensk_service_delegated(
    store: StoreClient,
    presence: PresenceClient,
    crypto: CryptoClient,
    hid: HidClient,
    soft_reset: bool,
) -> ! {
    let event_sid = xous::create_server().expect("failed to create local presence event server");
    presence
        .register_listener(event_sid)
        .expect("failed to register presence event listener");

    let (hid_tx, mut hid_rx) = hid.split().expect("failed to split HidClient");
    let (event_tx, event_rx) = mpsc::channel::<MuxEvent>();

    // Thin HID IPC RX reader thread: blocks on `dabaoski-hid-svc`'s deferred-reply RecvPacket.
    let rx_tx = event_tx.clone();
    let _ = std::thread::spawn(move || {
        let backoff_tt = ticktimer::Ticktimer::new().expect("failed to connect to ticktimer");
        loop {
            match hid_rx.recv_packet_blocking() {
                Ok(pkt) => {
                    if rx_tx.send(MuxEvent::UsbPacket(pkt)).is_err() {
                        break;
                    }
                }
                Err(err) => {
                    if rx_tx.send(MuxEvent::UsbError(err)).is_err() {
                        break;
                    }
                    backoff_tt.sleep_ms(50).ok();
                }
            }
        }
    });

    // OpenSK CTAP2.1 worker thread.
    let _ = std::thread::spawn(move || {
        log::info!(
            "dabaoski-ctap-svc OpenSK CTAP2.1 worker started (Option 3 delegated-hid, zero usb-bao1x)"
        );
        let mux = Rc::new(RefCell::new(MuxConsumer::new(event_rx)));
        let raw_transport = DelegatedHidTransport {
            tx: hid_tx,
            mux: Rc::clone(&mux),
        };
        #[cfg(feature = "signal-hid-keepalive")]
        let transport = dabaoski_hid_keepalive::KeepaliveTransport::with_observer(
            raw_transport,
            LogKeepaliveObserver::new(),
        );
        #[cfg(not(feature = "signal-hid-keepalive"))]
        let transport = raw_transport;
        let event_presence = EventPresenceProvider {
            client: presence,
            mux,
        };
        let clock = TicktimerClock::new();
        let backoff_tt = ticktimer::Ticktimer::new().expect("failed to connect to ticktimer");
        let rng = crypto.entropy();

        let env: DabaoskiEnv<_, _, _, _, _, RemoteCrypto> = DabaoskiEnv::new(
            store,
            transport,
            rng,
            event_presence,
            clock,
            DabaoskiCustomization::dabao_default(),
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
                    backoff_tt.sleep_ms(50).ok();
                }
            }

            let should_wink = ctap.should_wink();
            if should_wink != wink_active {
                ctap.env().user_presence.set_wink(should_wink);
                wink_active = should_wink;
            }
        }
    });

    run_presence_event_loop(event_sid, event_tx);
}

#[cfg(not(feature = "ctap-bringup"))]
fn run_presence_event_loop(event_sid: xous::SID, event_tx: mpsc::Sender<MuxEvent>) -> ! {
    loop {
        let msg = xous::receive_message(event_sid).expect("local presence event receive failed");
        if let Some(s) = msg.body.scalar_message() {
            match PresenceEvent::from_scalar(msg.body.id(), s.arg1) {
                Some(Ok(ev)) => {
                    if event_tx.send(MuxEvent::Presence(ev.outcome)).is_err() {
                        log::warn!("dabaoski-ctap-svc: OpenSK worker channel closed");
                    }
                }
                Some(Err(raw)) => {
                    log::warn!("dabaoski-ctap-svc: ignoring invalid presence outcome {raw}");
                }
                None => {
                    log::warn!(
                        "dabaoski-ctap-svc: ignoring unexpected local event opcode {}",
                        msg.body.id()
                    );
                }
            }
        }
        if msg.body.is_blocking() {
            xous::return_scalar(msg.sender, 0).ok();
        }
    }
}
