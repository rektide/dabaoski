//! Zero-`rkyv` Xous IPC client library for `dabaoski-piv-svc` (`_baosk piv applet_`).
//!
//! When imported with `default-features = false`, links zero ECC, zero RRAM,
//! and zero `usb-bao1x` symbols into callers.

pub use dabaoski_piv::ipc::{
    MAX_IPC_APDU_LEN, PivIpcOpcode, PivIpcStatus, SERVER_NAME_DABAOSKI_PIV, decode_response_page,
    encode_request_page,
};

use xous::{CID, MemoryRange, Message, send_message};

/// Page-aligned 4 KiB IPC transfer buffer for single-page APDU exchange.
#[repr(C, align(4096))]
struct AlignedPage([u8; 4096]);

/// Xous IPC client for `dabaoski-piv-svc`.
#[derive(Debug)]
pub struct PivClient {
    conn: CID,
}

impl PivClient {
    /// Connect to `dabaoski-piv-svc` via `xous-names`.
    pub fn new(xns: &xous_names::XousNames) -> Result<Self, xous::Error> {
        let conn = xns.request_connection_blocking(SERVER_NAME_DABAOSKI_PIV)?;
        Ok(Self { conn })
    }

    /// Attempt a non-blocking connection to `dabaoski-piv-svc`.
    pub fn try_connect(xns: &xous_names::XousNames) -> Option<Self> {
        xns.request_connection(SERVER_NAME_DABAOSKI_PIV)
            .ok()
            .map(|conn| Self { conn })
    }

    /// Send one raw ISO 7816-4 Command APDU and return the raw Response APDU (`data || SW1 || SW2`).
    pub fn send_apdu(&self, cmd: &[u8]) -> Result<Vec<u8>, PivIpcStatus> {
        let mut page = Box::new(AlignedPage([0u8; 4096]));
        encode_request_page(&mut page.0, cmd)?;

        // SAFETY: `page.0` is heap-allocated, 4096-byte aligned, and 4096 bytes long.
        let range = unsafe {
            MemoryRange::new(page.0.as_mut_ptr() as usize, page.0.len())
                .map_err(|_| PivIpcStatus::InvalidLength)?
        };
        let msg = Message::new_lend_mut(PivIpcOpcode::SendApdu as usize, range, None, None);
        send_message(self.conn, msg).map_err(|_| PivIpcStatus::InvalidLength)?;

        let (status, resp) = decode_response_page(&page.0)?;
        if status != PivIpcStatus::Ok {
            return Err(status);
        }
        Ok(resp.to_vec())
    }

    /// Reset volatile PIV session authentication state (cold card reset / CCID power-off).
    pub fn reset_session(&self) -> Result<(), xous::Error> {
        let _ = send_message(
            self.conn,
            Message::new_blocking_scalar(PivIpcOpcode::ResetSession as usize, 0, 0, 0, 0),
        )?;
        Ok(())
    }

    /// Query reported PIV applet firmware version `(major, minor, patch)`.
    pub fn get_version(&self) -> Result<(u8, u8, u8), xous::Error> {
        match send_message(
            self.conn,
            Message::new_blocking_scalar(PivIpcOpcode::GetVersion as usize, 0, 0, 0, 0),
        )? {
            xous::Result::Scalar1(packed) => Ok((
                ((packed >> 16) & 0xFF) as u8,
                ((packed >> 8) & 0xFF) as u8,
                (packed & 0xFF) as u8,
            )),
            _ => Err(xous::Error::InternalError),
        }
    }
}


