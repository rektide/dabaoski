//! Zero-`rkyv`, zero-`usb-bao1x` Xous IPC client for `dabaoski-hid-svc` (`_baosk fido hid_`).
//!
//! Splits cleanly into independent [`HidSender`] (TX) and [`HidReceiver`] (RX)
//! handles, each owning a single reusable 4 KiB Xous IPC `MemoryRange` page so
//! `dabaoski-ctap-svc`'s OpenSK worker thread can transmit 64-byte HID IN reports
//! concurrently while its RX reader thread blocks on incoming HID OUT reports
//! with **zero** heap allocation and **zero** `usb-bao1x` symbols.

use core::num::NonZeroUsize;

use dabaoski_usb::xous::{
    HID_IPC_PAGE_LEN, HID_WIRE_FRAME_LEN, HidOpcode, SERVER_NAME_DABAOSKI_HID, decode_recv_reply,
    decode_send_reply, encode_send_request,
};
use dabaoski_usb::{HidPacket, TransportError};
use xous::{CID, MemoryFlags, MemoryRange, Message, send_message};

fn alloc_ipc_page() -> Result<MemoryRange, xous::Error> {
    xous::syscall::map_memory(
        None,
        None,
        HID_IPC_PAGE_LEN,
        MemoryFlags::R | MemoryFlags::W,
    )
}

/// Xous IPC client handle for `dabaoski-hid-svc`.
#[derive(Debug)]
pub struct HidClient {
    conn: CID,
}

impl HidClient {
    /// Connect to `dabaoski-hid-svc` via `xous-names` (`max_conns = Some(1)`).
    pub fn new(xns: &xous_names::XousNames) -> Result<Self, xous::Error> {
        let conn = xns.request_connection_blocking(SERVER_NAME_DABAOSKI_HID)?;
        Ok(Self { conn })
    }

    /// Query whether `usb-bao1x` is currently in `UsbDeviceState::Configured`.
    pub fn is_usb_configured(&self) -> bool {
        matches!(
            send_message(
                self.conn,
                Message::new_blocking_scalar(HidOpcode::GetStatus as usize, 0, 0, 0, 0),
            ),
            Ok(xous::Result::Scalar1(1))
        )
    }

    /// Split this connection into independent TX ([`HidSender`]) and RX
    /// ([`HidReceiver`]) handles, each with its own dedicated 4 KiB IPC page.
    pub fn split(self) -> Result<(HidSender, HidReceiver), xous::Error> {
        let tx_page = alloc_ipc_page()?;
        let rx_page = alloc_ipc_page()?;
        Ok((
            HidSender {
                conn: self.conn,
                page: tx_page,
            },
            HidReceiver {
                conn: self.conn,
                page: rx_page,
            },
        ))
    }
}

/// Reusable single-page TX handle sending 64-byte HID IN reports to `dabaoski-hid-svc`.
pub struct HidSender {
    conn: CID,
    page: MemoryRange,
}

// SAFETY: `HidSender` exclusively owns its private 4 KiB IPC page and `CID`.
unsafe impl Send for HidSender {}

impl HidSender {
    /// Transmit a 64-byte FIDO HID IN report to the USB host via `dabaoski-hid-svc`.
    pub fn send_packet(&mut self, packet: &HidPacket) -> Result<(), TransportError> {
        // SAFETY: `self.page` is a valid, exclusively owned 4 KiB R/W mapping.
        let slice = unsafe { core::slice::from_raw_parts_mut(self.page.as_mut_ptr(), self.page.len()) };
        encode_send_request(packet, slice)?;
        let valid = NonZeroUsize::new(HID_WIRE_FRAME_LEN);
        send_message(
            self.conn,
            Message::new_lend_mut(HidOpcode::SendPacket as usize, self.page, None, valid),
        )
        .map_err(map_ipc_err)?;
        // SAFETY: kernel returned ownership of `self.page` when `send_message` completed.
        let reply = unsafe { core::slice::from_raw_parts(self.page.as_ptr(), self.page.len()) };
        decode_send_reply(reply)
    }
}

/// Reusable single-page RX handle receiving 64-byte HID OUT reports from `dabaoski-hid-svc`.
pub struct HidReceiver {
    conn: CID,
    page: MemoryRange,
}

// SAFETY: `HidReceiver` exclusively owns its private 4 KiB IPC page and `CID`.
unsafe impl Send for HidReceiver {}

impl HidReceiver {
    /// Block until `dabaoski-hid-svc` delivers the next 64-byte FIDO HID OUT report.
    pub fn recv_packet_blocking(&mut self) -> Result<HidPacket, TransportError> {
        let valid = NonZeroUsize::new(HID_WIRE_FRAME_LEN);
        send_message(
            self.conn,
            Message::new_lend_mut(HidOpcode::RecvPacket as usize, self.page, None, valid),
        )
        .map_err(map_ipc_err)?;
        // SAFETY: kernel returned ownership of `self.page` when deferred reply completed.
        let reply = unsafe { core::slice::from_raw_parts(self.page.as_ptr(), self.page.len()) };
        decode_recv_reply(reply)
    }
}

fn map_ipc_err(err: xous::Error) -> TransportError {
    match err {
        xous::Error::AccessDenied => TransportError::AccessDenied,
        xous::Error::ServerNotFound | xous::Error::ProcessTerminated => {
            TransportError::Disconnected
        }
        _ => TransportError::Internal,
    }
}
