//! Adapter from [`dabaoski_usb::FidoTransport`] to [`opensk::api::connection::HidConnection`].

use dabaoski_usb::{FidoTransport, RecvOutcome};
use opensk::api::connection::{HidConnection, RecvStatus, UsbEndpoint};
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};

/// Adapts any [`dabaoski_usb::FidoTransport`] to [`opensk::api::connection::HidConnection`].
#[derive(Debug)]
pub struct HidTransportAdapter<U> {
    inner: U,
}

impl<U> HidTransportAdapter<U> {
    pub const fn new(inner: U) -> Self {
        Self { inner }
    }

    pub const fn inner(&self) -> &U {
        &self.inner
    }

    pub fn inner_mut(&mut self) -> &mut U {
        &mut self.inner
    }

    pub fn into_inner(self) -> U {
        self.inner
    }
}

impl<U: FidoTransport> HidConnection for HidTransportAdapter<U> {
    fn send(&mut self, buf: &[u8; 64], _endpoint: UsbEndpoint) -> CtapResult<()> {
        self.inner
            .send_packet(buf)
            .map_err(|_| Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE)
    }

    fn recv(&mut self, buf: &mut [u8; 64], timeout_ms: usize) -> CtapResult<RecvStatus> {
        match self.inner.recv_packet(Some(timeout_ms as u64)) {
            Ok(RecvOutcome::Packet(pkt)) => {
                *buf = pkt;
                Ok(RecvStatus::Received(UsbEndpoint::MainHid))
            }
            Ok(RecvOutcome::Timeout) => Ok(RecvStatus::Timeout),
            Err(_) => Err(Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE),
        }
    }
}
