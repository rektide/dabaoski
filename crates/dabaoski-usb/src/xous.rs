//! Xous IPC wire protocol for `dabaoski-hid-svc` (`_baosk fido hid_`).
//!
//! Isolates `usb-bao1x` FIDO HID 64-byte packet ownership and `CTAPHID_KEEPALIVE`
//! observation into a dedicated USB edge service (`dabaoski-hid-svc`) so
//! `dabaoski-ctap-svc` (OpenSK CBOR engine) links **zero** `usb-bao1x` symbols and
//! **zero** extra `rkyv` boilerplate.
//!
//! Transport layout:
//! - Single 4 KiB Xous IPC page (`Lend` for TX, `LendMut` for RX) carrying raw
//!   bytes with zero serialization overhead:
//!   - **`HidOpcode::SendPacket` (`Lend`):** `page[0..64]` = raw 64-byte HID IN
//!     report to transmit to the host; server returns status in scalar/memory reply
//!     or `HidOpcode::SendPacket` (`LendMut`) writes `[0] = HidStatus as u8`.
//!   - **`HidOpcode::RecvPacket` (`LendMut`):** deferred-reply blocking receive;
//!     when a 64-byte HID OUT report arrives from `usb-bao1x`, server writes
//!     `page[0] = HidStatus as u8` and `page[1..65]` = raw 64-byte packet.
//!   - **`HidOpcode::GetStatus` (blocking scalar):** returns `1` if USB is
//!     configured, `0` otherwise.

use crate::{HID_PACKET_SIZE, HidPacket, TransportError};

/// XousNames server registration string for `dabaoski-hid-svc`.
///
/// Registered with `max_conns = Some(1)` so only `dabaoski-ctap-svc` can send and
/// receive FIDO HID reports.
pub const SERVER_NAME_DABAOSKI_HID: &str = "_baosk fido hid_";

/// Xous IPC page size used for zero-copy 64-byte HID packet transfers.
pub const HID_IPC_PAGE_LEN: usize = 4096;

/// Wire length for a single-page HID packet transfer (`1 B status + 64 B packet`).
pub const HID_WIRE_FRAME_LEN: usize = 1 + HID_PACKET_SIZE;

/// Xous IPC opcodes handled by `dabaoski-hid-svc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum HidOpcode {
    /// Transmit a 64-byte HID IN report to the USB host (`LendMut`, writes status to `page[0]`).
    SendPacket = 1,
    /// Wait for the next 64-byte HID OUT report from the USB host (`LendMut`, deferred reply).
    RecvPacket = 2,
    /// Query current USB configured state (blocking scalar: `1` = configured, `0` = not configured).
    GetStatus = 3,
}

impl TryFrom<usize> for HidOpcode {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::SendPacket),
            2 => Ok(Self::RecvPacket),
            3 => Ok(Self::GetStatus),
            other => Err(other),
        }
    }
}

/// Wire status byte written into `page[0]` of `HidOpcode::{SendPacket, RecvPacket}` replies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HidStatus {
    Ok = 0,
    AccessDenied = 1,
    Disconnected = 2,
    Internal = 3,
}

impl TryFrom<u8> for HidStatus {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Ok),
            1 => Ok(Self::AccessDenied),
            2 => Ok(Self::Disconnected),
            3 => Ok(Self::Internal),
            other => Err(other),
        }
    }
}

impl From<TransportError> for HidStatus {
    fn from(err: TransportError) -> Self {
        match err {
            TransportError::AccessDenied => Self::AccessDenied,
            TransportError::Disconnected => Self::Disconnected,
            TransportError::Internal => Self::Internal,
        }
    }
}

impl HidStatus {
    /// Convert a wire status byte into `Result<(), TransportError>`.
    pub const fn into_result(self) -> Result<(), TransportError> {
        match self {
            Self::Ok => Ok(()),
            Self::AccessDenied => Err(TransportError::AccessDenied),
            Self::Disconnected => Err(TransportError::Disconnected),
            Self::Internal => Err(TransportError::Internal),
        }
    }
}

/// Encode a 64-byte TX packet into a lent IPC page for [`HidOpcode::SendPacket`].
pub fn encode_send_request(packet: &HidPacket, page: &mut [u8]) -> Result<(), TransportError> {
    if page.len() < HID_WIRE_FRAME_LEN {
        return Err(TransportError::Internal);
    }
    page[0] = HidStatus::Internal as u8;
    page[1..HID_WIRE_FRAME_LEN].copy_from_slice(packet);
    Ok(())
}

/// Decode a 64-byte TX packet from a lent IPC page in `dabaoski-hid-svc`.
pub fn decode_send_request(page: &[u8]) -> Result<HidPacket, TransportError> {
    if page.len() < HID_WIRE_FRAME_LEN {
        return Err(TransportError::Internal);
    }
    let mut pkt = [0u8; HID_PACKET_SIZE];
    pkt.copy_from_slice(&page[1..HID_WIRE_FRAME_LEN]);
    Ok(pkt)
}

/// Write the [`HidStatus`] reply byte for [`HidOpcode::SendPacket`].
pub fn encode_send_reply(status: HidStatus, page: &mut [u8]) {
    if !page.is_empty() {
        page[0] = status as u8;
    }
}

/// Read the [`HidStatus`] reply byte after [`HidOpcode::SendPacket`] returns.
pub fn decode_send_reply(page: &[u8]) -> Result<(), TransportError> {
    let raw = *page.first().ok_or(TransportError::Internal)?;
    HidStatus::try_from(raw)
        .map_err(|_| TransportError::Internal)?
        .into_result()
}

/// Write a received 64-byte packet (or error status) into a deferred-reply page
/// for [`HidOpcode::RecvPacket`].
pub fn encode_recv_reply(
    result: Result<&HidPacket, TransportError>,
    page: &mut [u8],
) -> Result<(), TransportError> {
    if page.len() < HID_WIRE_FRAME_LEN {
        return Err(TransportError::Internal);
    }
    match result {
        Ok(pkt) => {
            page[0] = HidStatus::Ok as u8;
            page[1..HID_WIRE_FRAME_LEN].copy_from_slice(pkt);
        }
        Err(err) => {
            page[0] = HidStatus::from(err) as u8;
            page[1..HID_WIRE_FRAME_LEN].fill(0);
        }
    }
    Ok(())
}

/// Read the received 64-byte packet (or transport error) from a completed
/// [`HidOpcode::RecvPacket`] page.
pub fn decode_recv_reply(page: &[u8]) -> Result<HidPacket, TransportError> {
    if page.len() < HID_WIRE_FRAME_LEN {
        return Err(TransportError::Internal);
    }
    let status = HidStatus::try_from(page[0]).map_err(|_| TransportError::Internal)?;
    status.into_result()?;
    let mut pkt = [0u8; HID_PACKET_SIZE];
    pkt.copy_from_slice(&page[1..HID_WIRE_FRAME_LEN]);
    Ok(pkt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hid_opcodes_and_status_roundtrip() {
        for raw in 1..=3 {
            let op = HidOpcode::try_from(raw).unwrap();
            assert_eq!(op as usize, raw);
        }
        assert_eq!(HidOpcode::try_from(0), Err(0));
        assert_eq!(HidOpcode::try_from(4), Err(4));

        for raw in 0..=3 {
            let st = HidStatus::try_from(raw).unwrap();
            assert_eq!(st as u8, raw);
        }
        assert_eq!(HidStatus::try_from(4), Err(4));
        assert_eq!(
            HidStatus::from(TransportError::AccessDenied).into_result(),
            Err(TransportError::AccessDenied)
        );
        assert_eq!(
            HidStatus::from(TransportError::Disconnected).into_result(),
            Err(TransportError::Disconnected)
        );
        assert_eq!(
            HidStatus::from(TransportError::Internal).into_result(),
            Err(TransportError::Internal)
        );
    }

    #[test]
    fn hid_send_and_recv_page_roundtrip() {
        let mut page = [0u8; HID_WIRE_FRAME_LEN];
        let mut pkt = [0u8; HID_PACKET_SIZE];
        for (i, b) in pkt.iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(3).wrapping_add(1);
        }

        encode_send_request(&pkt, &mut page).unwrap();
        assert_eq!(decode_send_request(&page).unwrap(), pkt);
        encode_send_reply(HidStatus::Ok, &mut page);
        assert_eq!(decode_send_reply(&page), Ok(()));
        encode_send_reply(HidStatus::Disconnected, &mut page);
        assert_eq!(decode_send_reply(&page), Err(TransportError::Disconnected));

        encode_recv_reply(Ok(&pkt), &mut page).unwrap();
        assert_eq!(decode_recv_reply(&page).unwrap(), pkt);

        encode_recv_reply(Err(TransportError::AccessDenied), &mut page).unwrap();
        assert_eq!(decode_recv_reply(&page), Err(TransportError::AccessDenied));
    }
}
