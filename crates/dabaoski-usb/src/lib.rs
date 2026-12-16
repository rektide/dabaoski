//! USB CTAPHID 64-byte raw report transport abstractions for Dabaoski.

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod bringup;
pub mod xous;

use alloc::collections::VecDeque;
use core::fmt;

/// Standard USB Full-Speed FIDO HID report size (64 bytes).
pub const HID_PACKET_SIZE: usize = 64;

/// A single raw 64-byte CTAPHID packet.
pub type HidPacket = [u8; HID_PACKET_SIZE];

/// Outcome of a timed receive operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecvOutcome {
    /// A 64-byte report was received from the host.
    Packet(HidPacket),
    /// The timeout elapsed before any packet arrived.
    Timeout,
}

/// Transport-layer errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportError {
    /// Another process owns the FIDO HID interface.
    AccessDenied,
    /// Host disconnected or USB service terminated.
    Disconnected,
    /// Internal IPC or driver error.
    Internal,
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AccessDenied => write!(f, "FIDO HID access denied"),
            Self::Disconnected => write!(f, "USB transport disconnected"),
            Self::Internal => write!(f, "USB transport internal error"),
        }
    }
}

/// Abstraction over a raw 64-byte FIDO HID endpoint.
///
/// Mirrors what `opensk::api::connection::HidConnection` requires, while staying
/// independent of `usb-bao1x` so protocol and framing code can be tested on host.
pub trait FidoTransport {
    /// Send a 64-byte HID IN report to the host.
    fn send_packet(&mut self, packet: &HidPacket) -> Result<(), TransportError>;

    /// Wait up to `timeout_ms` for a 64-byte HID OUT report from the host.
    /// If `timeout_ms` is `None`, blocks until a packet arrives.
    fn recv_packet(&mut self, timeout_ms: Option<u64>) -> Result<RecvOutcome, TransportError>;
}

/// In-memory queue transport for host unit tests.
#[derive(Default, Debug)]
pub struct MockTransport {
    pub rx_queue: VecDeque<HidPacket>,
    pub tx_log: VecDeque<HidPacket>,
}

impl MockTransport {
    pub fn push_incoming(&mut self, packet: HidPacket) {
        self.rx_queue.push_back(packet);
    }

    pub fn pop_outgoing(&mut self) -> Option<HidPacket> {
        self.tx_log.pop_front()
    }
}

impl FidoTransport for MockTransport {
    fn send_packet(&mut self, packet: &HidPacket) -> Result<(), TransportError> {
        self.tx_log.push_back(*packet);
        Ok(())
    }

    fn recv_packet(&mut self, _timeout_ms: Option<u64>) -> Result<RecvOutcome, TransportError> {
        match self.rx_queue.pop_front() {
            Some(pkt) => Ok(RecvOutcome::Packet(pkt)),
            None => Ok(RecvOutcome::Timeout),
        }
    }
}
