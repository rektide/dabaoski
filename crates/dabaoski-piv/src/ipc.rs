//! Zero-`rkyv`, single-page (`4,096 B`) Xous IPC APDU framing for `dabaoski-piv-svc`.
//!
//! Layout inside a lent mutable 4 KiB Xous IPC page (`MemoryRange`):
//! - Request (`SendApdu`):
//!   - `bytes[0..4]`: little-endian `u32` command APDU byte length (`0..=MAX_IPC_APDU_LEN`)
//!   - `bytes[4..4+len]`: raw ISO 7816-4 Command APDU bytes
//! - Response (written in-place into the same page):
//!   - `bytes[0..4]`: little-endian `u32` status code (`PivIpcStatus as u32`)
//!   - `bytes[4..8]`: little-endian `u32` response APDU byte length (`data || SW1 || SW2`)
//!   - `bytes[8..8+len]`: raw ISO 7816-4 Response APDU bytes

/// Xous `xous-names` server registration string for `dabaoski-piv-svc`.
pub const SERVER_NAME_DABAOSKI_PIV: &str = "_baosk piv applet_";

/// Maximum single-page IPC payload bytes (`4096 - 8 = 4088` bytes, plenty for extended APDUs).
pub const MAX_IPC_APDU_LEN: usize = 4096 - 8;

/// Xous IPC opcodes accepted by `dabaoski-piv-svc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum PivIpcOpcode {
    /// Mutable memory message: process one ISO 7816-4 Command APDU in-place.
    SendApdu = 1,
    /// Blocking scalar: reset volatile PIV authentication state (card power-off / cold reset).
    ResetSession = 2,
    /// Blocking scalar: query applet firmware version (`Scalar1((major<<16)|(minor<<8)|patch)`).
    GetVersion = 3,
}

impl TryFrom<usize> for PivIpcOpcode {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::SendApdu),
            2 => Ok(Self::ResetSession),
            3 => Ok(Self::GetVersion),
            other => Err(other),
        }
    }
}

/// Transport status returned in `page[0..4]` of a `SendApdu` reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum PivIpcStatus {
    Ok = 0,
    InvalidLength = 1,
    ResponseTooLarge = 2,
}

impl TryFrom<u32> for PivIpcStatus {
    type Error = u32;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Ok),
            1 => Ok(Self::InvalidLength),
            2 => Ok(Self::ResponseTooLarge),
            other => Err(other),
        }
    }
}

/// Encode a raw Command APDU into a 4 KiB IPC page buffer.
pub fn encode_request_page(page: &mut [u8], cmd: &[u8]) -> Result<(), PivIpcStatus> {
    if page.len() < 8 || cmd.len() > MAX_IPC_APDU_LEN || 4 + cmd.len() > page.len() {
        return Err(PivIpcStatus::InvalidLength);
    }
    page[0..4].copy_from_slice(&(cmd.len() as u32).to_le_bytes());
    page[4..4 + cmd.len()].copy_from_slice(cmd);
    Ok(())
}

/// Decode a raw Command APDU slice from a 4 KiB IPC page buffer.
pub fn decode_request_page(page: &[u8]) -> Result<&[u8], PivIpcStatus> {
    if page.len() < 8 {
        return Err(PivIpcStatus::InvalidLength);
    }
    let len = u32::from_le_bytes([page[0], page[1], page[2], page[3]]) as usize;
    if len > MAX_IPC_APDU_LEN || 4 + len > page.len() {
        return Err(PivIpcStatus::InvalidLength);
    }
    Ok(&page[4..4 + len])
}

/// Encode a raw Response APDU (`data || SW1 || SW2`) into a 4 KiB IPC page buffer.
pub fn encode_response_page(page: &mut [u8], status: PivIpcStatus, resp: &[u8]) {
    if page.len() < 8 {
        return;
    }
    if resp.len() > MAX_IPC_APDU_LEN || 8 + resp.len() > page.len() {
        page[0..4].copy_from_slice(&(PivIpcStatus::ResponseTooLarge as u32).to_le_bytes());
        page[4..8].copy_from_slice(&0u32.to_le_bytes());
        return;
    }
    page[0..4].copy_from_slice(&(status as u32).to_le_bytes());
    page[4..8].copy_from_slice(&(resp.len() as u32).to_le_bytes());
    page[8..8 + resp.len()].copy_from_slice(resp);
}

/// Decode `(PivIpcStatus, response_apdu_bytes)` from a returned 4 KiB IPC page buffer.
pub fn decode_response_page(page: &[u8]) -> Result<(PivIpcStatus, &[u8]), PivIpcStatus> {
    if page.len() < 8 {
        return Err(PivIpcStatus::InvalidLength);
    }
    let raw_status = u32::from_le_bytes([page[0], page[1], page[2], page[3]]);
    let status = PivIpcStatus::try_from(raw_status).map_err(|_| PivIpcStatus::InvalidLength)?;
    let len = u32::from_le_bytes([page[4], page[5], page[6], page[7]]) as usize;
    if len > MAX_IPC_APDU_LEN || 8 + len > page.len() {
        return Err(PivIpcStatus::InvalidLength);
    }
    Ok((status, &page[8..8 + len]))
}
