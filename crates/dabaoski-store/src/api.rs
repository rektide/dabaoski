//! Xous IPC contract for `dabaoski-store-svc`.
//!
//! Kept in the host-testable `dabaoski-store` crate (mirroring `xous-core`'s
//! `libs/*-api` pattern) so both the Xous service server (`dabaoski-store-svc`)
//! and its clients (`dabaoski-ctap-svc` / `dabaoski-env`) share identical server
//! names, opcodes, payload limits, and fixed-size `no_std` wire codecs.
//!
//! Every memory-message payload fits well inside a single 4 KiB Xous IPC page
//! (`xous_ipc::Buffer`) and uses explicit little-endian byte encoding so there
//! is zero external serialization dependency in `no_std` / host tests.

use alloc::vec::Vec;
use opensk::ctap::status_code::Ctap2StatusCode;

use crate::StoreError;

/// XousNames server registration string for the RRAM KV store service.
///
/// Registered with `max_conns = Some(1)` so only the designated CTAP process
/// can connect after boot.
pub const SERVER_NAME_DABAOSKI_STORE: &str = "_baosk rram kv store_";

/// Maximum OpenSK `Persist` value length in bytes (from `opensk::api::persist` and `wasefire-store`).
pub const MAX_KV_VALUE_LEN: usize = 1023;

/// Maximum logical OpenSK key index (keys are `0..=4095`).
pub const MAX_KV_KEY: usize = 4095;

/// Maximum number of keys returned in a single [`ListKeysResponse`] IPC page.
///
/// Dabao's 44 KiB RRAM reservation holds at most ~250 resident credentials plus
/// ~20 metadata keys, so 512 keys (1024 bytes of `u16` indices) provides >2x headroom
/// while keeping the response well under one 4 KiB Xous IPC page.
pub const MAX_LIST_KEYS: usize = 512;

/// Xous IPC opcodes handled by `dabaoski-store-svc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum StoreOpcode {
    /// Initialize / verify store consistency on boot (runs reset-completion recovery).
    Init = 0,
    /// Find value for integer key `0..=4095` (memory message returning optional bytes).
    Find = 1,
    /// Insert or overwrite `(key, value)` (memory message carrying key + up to 1023 B).
    Insert = 2,
    /// Remove an entry by integer key (blocking scalar).
    Remove = 3,
    /// Enumerate all present keys (memory message returning list of `u16` keys).
    ListKeys = 4,
    /// Wipe non-persistent keys (CTAP2 Reset) while preserving persistent attestation keys.
    Reset = 5,
    /// Return storage telemetry (used words, total words, lifetime, entry count).
    Stats = 6,
}

impl TryFrom<usize> for StoreOpcode {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Init),
            1 => Ok(Self::Find),
            2 => Ok(Self::Insert),
            3 => Ok(Self::Remove),
            4 => Ok(Self::ListKeys),
            5 => Ok(Self::Reset),
            6 => Ok(Self::Stats),
            other => Err(other),
        }
    }
}

/// Wire status code returned by `dabaoski-store-svc` across scalar and memory IPC replies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum StoreStatus {
    /// Operation succeeded.
    Ok = 0,
    /// Key was not present in the store (used by `Find`).
    NotFound = 1,
    /// Store capacity or lifetime exhausted (`CTAP2_ERR_KEY_STORE_FULL`).
    Full = 2,
    /// Key or value length out of valid range.
    InvalidArgument = 3,
    /// Underlying storage format or RRAM data corrupted.
    Corrupted = 4,
    /// At-rest AEAD authentication tag mismatch (tamper or wrong key).
    AuthFailed = 5,
    /// Low-level hardware / keystore / IPC I/O failure.
    IoError = 6,
}

impl TryFrom<u8> for StoreStatus {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Ok),
            1 => Ok(Self::NotFound),
            2 => Ok(Self::Full),
            3 => Ok(Self::InvalidArgument),
            4 => Ok(Self::Corrupted),
            5 => Ok(Self::AuthFailed),
            6 => Ok(Self::IoError),
            other => Err(other),
        }
    }
}

impl From<StoreError> for StoreStatus {
    fn from(err: StoreError) -> Self {
        match err {
            StoreError::Full => Self::Full,
            StoreError::InvalidArgument | StoreError::OutOfBounds { .. } => Self::InvalidArgument,
            StoreError::Corrupted => Self::Corrupted,
            StoreError::AuthFailed => Self::AuthFailed,
            StoreError::AccessDenied | StoreError::IoError => Self::IoError,
        }
    }
}

impl From<Ctap2StatusCode> for StoreStatus {
    fn from(code: Ctap2StatusCode) -> Self {
        match code {
            Ctap2StatusCode::CTAP2_OK => Self::Ok,
            Ctap2StatusCode::CTAP2_ERR_KEY_STORE_FULL => Self::Full,
            Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR => Self::InvalidArgument,
            Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE => Self::IoError,
            _ => Self::IoError,
        }
    }
}

impl StoreStatus {
    /// Convert a non-`Ok` status to [`StoreError`].
    pub fn into_store_error(self) -> StoreError {
        match self {
            Self::Ok | Self::NotFound => StoreError::IoError,
            Self::Full => StoreError::Full,
            Self::InvalidArgument => StoreError::InvalidArgument,
            Self::Corrupted => StoreError::Corrupted,
            Self::AuthFailed => StoreError::AuthFailed,
            Self::IoError => StoreError::IoError,
        }
    }

    /// Convert a non-`Ok` status to [`Ctap2StatusCode`] for `opensk::api::persist::Persist`.
    pub fn into_ctap_error(self) -> Ctap2StatusCode {
        match self {
            Self::Ok | Self::NotFound => Ctap2StatusCode::CTAP2_OK,
            Self::Full => Ctap2StatusCode::CTAP2_ERR_KEY_STORE_FULL,
            Self::InvalidArgument => Ctap2StatusCode::CTAP2_ERR_VENDOR_INTERNAL_ERROR,
            Self::Corrupted | Self::AuthFailed | Self::IoError => {
                Ctap2StatusCode::CTAP2_ERR_VENDOR_HARDWARE_FAILURE
            }
        }
    }
}

/// Wire payload for [`StoreOpcode::Find`] (in-place mutable lend buffer).
///
/// Layout (1028 bytes total):
/// - `[0..2]`: `key: u16` (little-endian, request)
/// - `[2]`: `status: u8` ([`StoreStatus`], response)
/// - `[3]`: reserved (`0`)
/// - `[4..6]`: `value_len: u16` (little-endian, `0..=1023`, response)
/// - `[6..1029]`: `value` bytes (`0..value_len` valid when `status == StoreStatus::Ok`)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindWire {
    pub key: u16,
    pub status: StoreStatus,
    pub value_len: u16,
    pub value: [u8; MAX_KV_VALUE_LEN],
}

impl FindWire {
    /// Fixed encoded wire length in bytes (`6 + 1023 = 1029`).
    pub const WIRE_LEN: usize = 6 + MAX_KV_VALUE_LEN;

    /// Construct a new request for `key`.
    pub const fn new_request(key: u16) -> Self {
        Self {
            key,
            status: StoreStatus::Ok,
            value_len: 0,
            value: [0u8; MAX_KV_VALUE_LEN],
        }
    }

    /// Encode into `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn encode(&self, buf: &mut [u8]) -> Result<(), StoreError> {
        if buf.len() < Self::WIRE_LEN || (self.value_len as usize) > MAX_KV_VALUE_LEN {
            return Err(StoreError::InvalidArgument);
        }
        buf[0..2].copy_from_slice(&self.key.to_le_bytes());
        buf[2] = self.status as u8;
        buf[3] = 0;
        buf[4..6].copy_from_slice(&self.value_len.to_le_bytes());
        let n = self.value_len as usize;
        buf[6..6 + n].copy_from_slice(&self.value[..n]);
        buf[6 + n..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    /// Decode from `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn decode(buf: &[u8]) -> Result<Self, StoreError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(StoreError::InvalidArgument);
        }
        let key = u16::from_le_bytes([buf[0], buf[1]]);
        let status = StoreStatus::try_from(buf[2]).map_err(|_| StoreError::Corrupted)?;
        let value_len = u16::from_le_bytes([buf[4], buf[5]]);
        if (value_len as usize) > MAX_KV_VALUE_LEN {
            return Err(StoreError::Corrupted);
        }
        let mut value = [0u8; MAX_KV_VALUE_LEN];
        let n = value_len as usize;
        value[..n].copy_from_slice(&buf[6..6 + n]);
        Ok(Self {
            key,
            status,
            value_len,
            value,
        })
    }

    /// Populate this buffer as a successful `Found` reply.
    pub fn set_found(&mut self, data: &[u8]) -> Result<(), StoreError> {
        if data.len() > MAX_KV_VALUE_LEN {
            return Err(StoreError::InvalidArgument);
        }
        self.status = StoreStatus::Ok;
        self.value_len = data.len() as u16;
        self.value[..data.len()].copy_from_slice(data);
        Ok(())
    }

    /// Extract the value bytes if `status == StoreStatus::Ok`.
    pub fn value_slice(&self) -> Option<&[u8]> {
        match self.status {
            StoreStatus::Ok => Some(&self.value[..self.value_len as usize]),
            _ => None,
        }
    }
}

/// Wire payload for [`StoreOpcode::Insert`] (in-place mutable lend buffer).
///
/// Layout (`6 + 1023 = 1029` bytes):
/// - `[0..2]`: `key: u16` (little-endian, request)
/// - `[2]`: `status: u8` ([`StoreStatus`], response)
/// - `[3]`: reserved (`0`)
/// - `[4..6]`: `value_len: u16` (little-endian, `0..=1023`, request)
/// - `[6..1029]`: `value` bytes
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsertWire {
    pub key: u16,
    pub status: StoreStatus,
    pub value_len: u16,
    pub value: [u8; MAX_KV_VALUE_LEN],
}

impl InsertWire {
    /// Fixed encoded wire length in bytes (`6 + 1023 = 1029`).
    pub const WIRE_LEN: usize = 6 + MAX_KV_VALUE_LEN;

    /// Construct a new insert request for `(key, data)`.
    pub fn new_request(key: usize, data: &[u8]) -> Result<Self, StoreError> {
        if key > MAX_KV_KEY || data.len() > MAX_KV_VALUE_LEN {
            return Err(StoreError::InvalidArgument);
        }
        let mut value = [0u8; MAX_KV_VALUE_LEN];
        value[..data.len()].copy_from_slice(data);
        Ok(Self {
            key: key as u16,
            status: StoreStatus::Ok,
            value_len: data.len() as u16,
            value,
        })
    }

    /// Encode into `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn encode(&self, buf: &mut [u8]) -> Result<(), StoreError> {
        if buf.len() < Self::WIRE_LEN || (self.value_len as usize) > MAX_KV_VALUE_LEN {
            return Err(StoreError::InvalidArgument);
        }
        buf[0..2].copy_from_slice(&self.key.to_le_bytes());
        buf[2] = self.status as u8;
        buf[3] = 0;
        buf[4..6].copy_from_slice(&self.value_len.to_le_bytes());
        let n = self.value_len as usize;
        buf[6..6 + n].copy_from_slice(&self.value[..n]);
        buf[6 + n..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    /// Decode from `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn decode(buf: &[u8]) -> Result<Self, StoreError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(StoreError::InvalidArgument);
        }
        let key = u16::from_le_bytes([buf[0], buf[1]]);
        let status = StoreStatus::try_from(buf[2]).map_err(|_| StoreError::Corrupted)?;
        let value_len = u16::from_le_bytes([buf[4], buf[5]]);
        if (key as usize) > MAX_KV_KEY || (value_len as usize) > MAX_KV_VALUE_LEN {
            return Err(StoreError::InvalidArgument);
        }
        let mut value = [0u8; MAX_KV_VALUE_LEN];
        let n = value_len as usize;
        value[..n].copy_from_slice(&buf[6..6 + n]);
        Ok(Self {
            key,
            status,
            value_len,
            value,
        })
    }

    /// Borrow the value payload slice.
    pub fn value_slice(&self) -> &[u8] {
        &self.value[..self.value_len as usize]
    }
}

/// Wire payload for [`StoreOpcode::ListKeys`] (in-place mutable lend buffer).
///
/// Layout (`4 + 2 * MAX_LIST_KEYS = 1028` bytes):
/// - `[0]`: `status: u8` ([`StoreStatus`])
/// - `[1]`: reserved (`0`)
/// - `[2..4]`: `count: u16` (little-endian, `0..=MAX_LIST_KEYS`)
/// - `[4..1028]`: `keys: [u16; MAX_LIST_KEYS]` (little-endian)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListKeysWire {
    pub status: StoreStatus,
    pub count: u16,
    pub keys: [u16; MAX_LIST_KEYS],
}

impl Default for ListKeysWire {
    fn default() -> Self {
        Self::new()
    }
}

impl ListKeysWire {
    /// Fixed encoded wire length in bytes (`4 + 2 * 512 = 1028`).
    pub const WIRE_LEN: usize = 4 + 2 * MAX_LIST_KEYS;

    /// Construct an empty `ListKeys` buffer.
    pub const fn new() -> Self {
        Self {
            status: StoreStatus::Ok,
            count: 0,
            keys: [0u16; MAX_LIST_KEYS],
        }
    }

    /// Populate from a slice of key indices.
    pub fn set_keys(&mut self, keys: &[u16]) -> Result<(), StoreError> {
        if keys.len() > MAX_LIST_KEYS {
            return Err(StoreError::Full);
        }
        self.status = StoreStatus::Ok;
        self.count = keys.len() as u16;
        self.keys[..keys.len()].copy_from_slice(keys);
        Ok(())
    }

    /// Return the populated key indices as `Vec<usize>`.
    pub fn to_key_vec(&self) -> Vec<usize> {
        self.keys[..self.count as usize]
            .iter()
            .map(|&k| usize::from(k))
            .collect()
    }

    /// Encode into `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn encode(&self, buf: &mut [u8]) -> Result<(), StoreError> {
        if buf.len() < Self::WIRE_LEN || (self.count as usize) > MAX_LIST_KEYS {
            return Err(StoreError::InvalidArgument);
        }
        buf[0] = self.status as u8;
        buf[1] = 0;
        buf[2..4].copy_from_slice(&self.count.to_le_bytes());
        let n = self.count as usize;
        for (i, &k) in self.keys[..n].iter().enumerate() {
            let off = 4 + i * 2;
            buf[off..off + 2].copy_from_slice(&k.to_le_bytes());
        }
        buf[4 + n * 2..Self::WIRE_LEN].fill(0);
        Ok(())
    }

    /// Decode from `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn decode(buf: &[u8]) -> Result<Self, StoreError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(StoreError::InvalidArgument);
        }
        let status = StoreStatus::try_from(buf[0]).map_err(|_| StoreError::Corrupted)?;
        let count = u16::from_le_bytes([buf[2], buf[3]]);
        if (count as usize) > MAX_LIST_KEYS {
            return Err(StoreError::Corrupted);
        }
        let mut keys = [0u16; MAX_LIST_KEYS];
        for (i, slot) in keys[..count as usize].iter_mut().enumerate() {
            let off = 4 + i * 2;
            *slot = u16::from_le_bytes([buf[off], buf[off + 1]]);
        }
        Ok(Self {
            status,
            count,
            keys,
        })
    }
}

/// Storage telemetry returned by [`StoreOpcode::Stats`] and [`crate::RramKvStore::stats`].
///
/// Fixed 28-byte little-endian wire encoding:
/// - `[0]`: `status: u8` ([`StoreStatus`])
/// - `[1..4]`: reserved (`0`)
/// - `[4..8]`: `used_words: u32`
/// - `[8..12]`: `total_words: u32`
/// - `[12..16]`: `lifetime_used_words: u32`
/// - `[16..20]`: `lifetime_total_words: u32`
/// - `[20..24]`: `entry_count: u32`
/// - `[24..28]`: `max_value_len: u32`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StoreStats {
    pub used_words: u32,
    pub total_words: u32,
    pub lifetime_used_words: u32,
    pub lifetime_total_words: u32,
    pub entry_count: u32,
    pub max_value_len: u32,
}

impl StoreStats {
    /// Fixed encoded wire length in bytes (`28`).
    pub const WIRE_LEN: usize = 28;

    /// Remaining user capacity in 4-byte words.
    pub const fn remaining_words(&self) -> u32 {
        self.total_words.saturating_sub(self.used_words)
    }

    /// Encode with `status` into `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn encode(&self, status: StoreStatus, buf: &mut [u8]) -> Result<(), StoreError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(StoreError::InvalidArgument);
        }
        buf[0] = status as u8;
        buf[1..4].fill(0);
        buf[4..8].copy_from_slice(&self.used_words.to_le_bytes());
        buf[8..12].copy_from_slice(&self.total_words.to_le_bytes());
        buf[12..16].copy_from_slice(&self.lifetime_used_words.to_le_bytes());
        buf[16..20].copy_from_slice(&self.lifetime_total_words.to_le_bytes());
        buf[20..24].copy_from_slice(&self.entry_count.to_le_bytes());
        buf[24..28].copy_from_slice(&self.max_value_len.to_le_bytes());
        Ok(())
    }

    /// Decode `(status, stats)` from `buf` (must be at least [`Self::WIRE_LEN`] bytes).
    pub fn decode(buf: &[u8]) -> Result<(StoreStatus, Self), StoreError> {
        if buf.len() < Self::WIRE_LEN {
            return Err(StoreError::InvalidArgument);
        }
        let status = StoreStatus::try_from(buf[0]).map_err(|_| StoreError::Corrupted)?;
        let stats = Self {
            used_words: u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]),
            total_words: u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]),
            lifetime_used_words: u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]),
            lifetime_total_words: u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]),
            entry_count: u32::from_le_bytes([buf[20], buf[21], buf[22], buf[23]]),
            max_value_len: u32::from_le_bytes([buf[24], buf[25], buf[26], buf[27]]),
        };
        Ok((status, stats))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn store_opcodes_roundtrip() {
        for raw in 0..=6 {
            let op = StoreOpcode::try_from(raw).unwrap();
            assert_eq!(op as usize, raw);
        }
        assert_eq!(StoreOpcode::try_from(7), Err(7));
    }

    #[test]
    fn wire_payloads_fit_in_one_xous_page_and_roundtrip() {
        const {
            assert!(FindWire::WIRE_LEN <= 4096);
            assert!(InsertWire::WIRE_LEN <= 4096);
            assert!(ListKeysWire::WIRE_LEN <= 4096);
            assert!(StoreStats::WIRE_LEN <= 4096);
        }

        // FindWire
        let mut find = FindWire::new_request(1700);
        find.set_found(b"es384-cred-bytes").unwrap();
        let mut buf = vec![0u8; FindWire::WIRE_LEN];
        find.encode(&mut buf).unwrap();
        let decoded_find = FindWire::decode(&buf).unwrap();
        assert_eq!(decoded_find.key, 1700);
        assert_eq!(decoded_find.status, StoreStatus::Ok);
        assert_eq!(decoded_find.value_slice(), Some(&b"es384-cred-bytes"[..]));

        // InsertWire
        let insert = InsertWire::new_request(2047, &[1, 2, 3, 4]).unwrap();
        let mut buf = vec![0u8; InsertWire::WIRE_LEN];
        insert.encode(&mut buf).unwrap();
        let decoded_insert = InsertWire::decode(&buf).unwrap();
        assert_eq!(decoded_insert.key, 2047);
        assert_eq!(decoded_insert.value_slice(), &[1, 2, 3, 4]);

        // ListKeysWire
        let mut list = ListKeysWire::new();
        list.set_keys(&[3, 1700, 1701, 2046, 2047]).unwrap();
        let mut buf = vec![0u8; ListKeysWire::WIRE_LEN];
        list.encode(&mut buf).unwrap();
        let decoded_list = ListKeysWire::decode(&buf).unwrap();
        assert_eq!(decoded_list.status, StoreStatus::Ok);
        assert_eq!(decoded_list.to_key_vec(), vec![3, 1700, 1701, 2046, 2047]);

        // StoreStats
        let stats = StoreStats {
            used_words: 120,
            total_words: 10_411,
            lifetime_used_words: 512,
            lifetime_total_words: 735_600_000,
            entry_count: 5,
            max_value_len: 1023,
        };
        let mut buf = vec![0u8; StoreStats::WIRE_LEN];
        stats.encode(StoreStatus::Ok, &mut buf).unwrap();
        let (st, decoded_stats) = StoreStats::decode(&buf).unwrap();
        assert_eq!(st, StoreStatus::Ok);
        assert_eq!(decoded_stats, stats);
        assert_eq!(decoded_stats.remaining_words(), 10_291);
    }
}
