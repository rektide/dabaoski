//! `dabaoski-hid-svc` — Isolated Xous USB FIDO CTAPHID 64-byte transport service.
//!
//! Trust-boundary guarantees:
//! - Sole owner of `usb-bao1x` FIDO HID (`u2f_wait_incoming` / `u2f_send`),
//!   removing `usb-bao1x` completely from `dabaoski-ctap-svc`.
//! - Registers `"_baosk fido hid_"` with `max_conns = Some(1)` so only
//!   `dabaoski-ctap-svc` can exchange raw 64-byte HID reports.
//! - Uses Xous's canonical deferred-reply pattern (`pending_recv: Option<MessageEnvelope>`)
//!   so blocking `RecvPacket` never stalls concurrent `SendPacket` calls.
//! - Optionally observes outgoing `CTAPHID_KEEPALIVE` (`0xBB`) packets via
//!   `dabaoski-hid-keepalive` and emits non-blocking scalar telemetry to `dabao-ctl-svc`.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use dabaoski_usb::xous::{
    HidOpcode, HidStatus, SERVER_NAME_DABAOSKI_HID, decode_send_request, encode_recv_reply,
    encode_send_reply,
};
use dabaoski_usb::{HidPacket, TransportError};
use usb_bao1x::{RawFidoReport, UsbDeviceState, UsbHid};
use xous::{Message, MessageEnvelope, SID};

/// Internal scalar wakeup sent by the blocking USB RX reader thread to the main
/// server SID whenever a 64-byte report or USB error is pushed into `rx_queue`.
const OPCODE_USB_RX_READY: usize = 0x8100;

/// Maximum buffered incoming 64-byte HID packets while `dabaoski-ctap-svc` is busy.
const MAX_RX_QUEUE_LEN: usize = 16;

fn map_usb_error(err: xous::Error) -> TransportError {
    match err {
        xous::Error::AccessDenied => TransportError::AccessDenied,
        xous::Error::ProcessTerminated | xous::Error::ServerNotFound => {
            TransportError::Disconnected
        }
        _ => TransportError::Internal,
    }
}

fn wait_for_usb_configured(usb: &UsbHid, tt: &ticktimer::Ticktimer) {
    const MAX_WAIT_MS: u64 = 500;
    const POLL_STEP_MS: usize = 20;

    let start = tt.elapsed_ms();
    loop {
        let state = usb.status();
        if state == UsbDeviceState::Configured {
            log::info!(
                "dabaoski-hid-svc: USB configured after {} ms",
                tt.elapsed_ms().saturating_sub(start)
            );
            return;
        }
        let elapsed = tt.elapsed_ms().saturating_sub(start);
        if elapsed >= MAX_WAIT_MS {
            log::info!(
                "dabaoski-hid-svc: USB state is {:?} after {} ms; proceeding",
                state,
                elapsed
            );
            return;
        }
        tt.sleep_ms(POLL_STEP_MS).ok();
    }
}

struct UsbRxContext {
    server_sid: SID,
    usb: Arc<UsbHid>,
    rx_queue: Arc<Mutex<VecDeque<Result<HidPacket, TransportError>>>>,
}

fn usb_rx_thread(ctx_ptr: usize) {
    // SAFETY: `ctx_ptr` was allocated once by `Box::into_raw` in `spawn_usb_rx_thread`.
    let UsbRxContext {
        server_sid,
        usb,
        rx_queue,
    } = *unsafe { Box::from_raw(ctx_ptr as *mut UsbRxContext) };

    let server_cid =
        xous::connect(server_sid).expect("failed to connect usb RX thread to dabaoski-hid-svc");
    let backoff_tt = ticktimer::Ticktimer::new().expect("failed to connect to ticktimer");

    loop {
        let item = match usb.u2f_wait_incoming() {
            Ok(msg) => Ok(msg.packet),
            Err(err) => {
                backoff_tt.sleep_ms(50).ok();
                Err(map_usb_error(err))
            }
        };
        if let Ok(mut q) = rx_queue.lock() {
            if q.len() >= MAX_RX_QUEUE_LEN {
                q.pop_front();
            }
            q.push_back(item);
        }
        let _ = xous::try_send_message(
            server_cid,
            Message::new_scalar(OPCODE_USB_RX_READY, 0, 0, 0, 0),
        );
    }
}

fn spawn_usb_rx_thread(
    server_sid: SID,
    usb: Arc<UsbHid>,
    rx_queue: Arc<Mutex<VecDeque<Result<HidPacket, TransportError>>>>,
) {
    let ctx_ptr = Box::into_raw(Box::new(UsbRxContext {
        server_sid,
        usb,
        rx_queue,
    })) as usize;
    let _ = xous::create_thread_1(usb_rx_thread, ctx_ptr)
        .expect("failed to spawn dabaoski-hid-svc USB RX thread");
}

fn fulfill_recv(mut msg: MessageEnvelope, item: Result<HidPacket, TransportError>) {
    if let Some(mem) = msg.body.memory_message_mut() {
        // SAFETY: `mem.buf` is a lent mutable 4 KiB IPC page owned for this reply.
        let slice = unsafe { core::slice::from_raw_parts_mut(mem.buf.as_mut_ptr(), mem.buf.len()) };
        let _ = encode_recv_reply(item.as_ref().map_err(|&e| e), slice);
    }
    // Dropping `msg` returns the lent page to `dabaoski-ctap-svc`, unblocking its RX thread.
    drop(msg);
}

#[cfg(feature = "signal-hid-keepalive")]
struct KeepaliveMonitor {
    counter: u32,
    last_cid: Option<[u8; 4]>,
    last_status: Option<dabaoski_hid_keepalive::KeepaliveStatus>,
    #[cfg(feature = "delegated-ctl")]
    ctl: dabao_ctl_svc::DabaoCtlClient,
}

#[cfg(feature = "signal-hid-keepalive")]
impl KeepaliveMonitor {
    fn new(#[cfg(feature = "delegated-ctl")] xns: &xous_names::XousNames) -> Self {
        Self {
            counter: 0,
            last_cid: None,
            last_status: None,
            #[cfg(feature = "delegated-ctl")]
            ctl: dabao_ctl_svc::DabaoCtlClient::try_connect(xns),
        }
    }

    fn observe_outgoing(&mut self, pkt: &HidPacket) {
        let Some((cid, raw_status)) = dabaoski_hid_keepalive::parse_keepalive_packet(pkt) else {
            return;
        };
        if !dabaoski_hid_keepalive::is_valid_channel_cid(cid) {
            return;
        }
        let Some(status) = dabaoski_hid_keepalive::KeepaliveStatus::from_byte(raw_status) else {
            return;
        };
        self.counter = self.counter.wrapping_add(1);
        let transitioned = self.last_cid != Some(cid) || self.last_status != Some(status);
        self.last_cid = Some(cid);
        self.last_status = Some(status);
        let cid_be = u32::from_be_bytes(cid);
        if transitioned {
            log::info!(
                "dabaoski-hid-svc: CTAPHID_KEEPALIVE cid=0x{cid_be:08x} status={status} (#{})",
                self.counter
            );
            #[cfg(feature = "delegated-ctl")]
            self.ctl.emit_ctap_keepalive(cid_be, raw_status, self.counter);
        } else {
            log::debug!(
                "dabaoski-hid-svc: CTAPHID_KEEPALIVE cid=0x{cid_be:08x} status={status} (#{})",
                self.counter
            );
        }
    }
}

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!("dabaoski-hid-svc starting (PID {})", xous::process::id());

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");
    let tt = ticktimer::Ticktimer::new().expect("failed to connect to ticktimer");
    let usb = Arc::new(UsbHid::new());
    wait_for_usb_configured(&usb, &tt);

    let sid = xns
        .register_name(SERVER_NAME_DABAOSKI_HID, Some(1))
        .expect("failed to register dabaoski-hid-svc");

    let rx_queue = Arc::new(Mutex::new(VecDeque::with_capacity(MAX_RX_QUEUE_LEN)));
    spawn_usb_rx_thread(sid, Arc::clone(&usb), Arc::clone(&rx_queue));

    #[cfg(feature = "signal-hid-keepalive")]
    let mut keepalive = KeepaliveMonitor::new(
        #[cfg(feature = "delegated-ctl")]
        &xns,
    );

    let mut pending_recv: Option<MessageEnvelope> = None;

    loop {
        let mut msg = xous::receive_message(sid).expect("dabaoski-hid-svc receive_message failed");

        if msg.body.id() == OPCODE_USB_RX_READY {
            if let Some(waiter) = pending_recv.take() {
                let next_item = rx_queue.lock().ok().and_then(|mut q| q.pop_front());
                if let Some(item) = next_item {
                    fulfill_recv(waiter, item);
                } else {
                    pending_recv = Some(waiter);
                }
            }
            if msg.body.is_blocking() {
                xous::return_scalar(msg.sender, 0).ok();
            }
            continue;
        }

        match HidOpcode::try_from(msg.body.id()) {
            Ok(HidOpcode::SendPacket) => {
                if let Some(mem) = msg.body.memory_message_mut() {
                    // SAFETY: `mem.buf` is a lent mutable 4 KiB IPC page.
                    let slice = unsafe {
                        core::slice::from_raw_parts_mut(mem.buf.as_mut_ptr(), mem.buf.len())
                    };
                    let status = match decode_send_request(slice) {
                        Ok(pkt) => {
                            let mut report = RawFidoReport::default();
                            report.packet = pkt;
                            match usb.u2f_send(report) {
                                Ok(()) => {
                                    #[cfg(feature = "signal-hid-keepalive")]
                                    keepalive.observe_outgoing(&pkt);
                                    HidStatus::Ok
                                }
                                Err(err) => HidStatus::from(map_usb_error(err)),
                            }
                        }
                        Err(err) => HidStatus::from(err),
                    };
                    encode_send_reply(status, slice);
                }
            }
            Ok(HidOpcode::RecvPacket) => {
                let next_item = rx_queue.lock().ok().and_then(|mut q| q.pop_front());
                if let Some(item) = next_item {
                    fulfill_recv(msg, item);
                } else {
                    if let Some(stale) = pending_recv.replace(msg) {
                        fulfill_recv(stale, Err(TransportError::Internal));
                    }
                }
            }
            Ok(HidOpcode::GetStatus) => {
                let configured = usize::from(usb.status() == UsbDeviceState::Configured);
                xous::return_scalar(msg.sender, configured).ok();
            }
            Err(unknown) => {
                log::warn!("dabaoski-hid-svc: unknown opcode {unknown}");
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, usize::MAX).ok();
                }
            }
        }
    }
}
