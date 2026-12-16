//! Client library for `dabaoski-store-svc` (`_baosk rram kv store_`).
//!
//! Provides both ergonomic [`StoreClient`] methods and a direct
//! [`opensk::api::persist::Persist`] implementation over Xous IPC (`xous_ipc::Buffer`)
//! so `dabaoski-ctap-svc` can plug `StoreClient` straight into `DabaoskiEnv`.

use std::borrow::Cow;

use dabaoski_store::StoreError;
use dabaoski_store::api::{
    FindWire, InsertWire, ListKeysWire, MAX_KV_KEY, SERVER_NAME_DABAOSKI_STORE, StoreOpcode,
    StoreStats, StoreStatus,
};
use dabaoski_store::crypto::{
    ENCRYPTED_LARGE_BLOB_SHARD_LEN, MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE, commit_large_blob_sharded,
    get_large_blob_sharded,
};
use dabaoski_store::opensk::api::persist::{LargeBlobBuffer, Persist, PersistIter};
use dabaoski_store::opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
use xous::{CID, MemoryFlags, MemoryMessage, MemoryRange, MemorySize, Message, send_message};

/// Direct page-aligned Xous IPC buffer for fixed-layout binary wire codecs.
///
/// Unlike `xous_ipc::Buffer::new` (whose `used` length starts at `0` for `rkyv`
/// serialization), `Buffer::new(len)` exposes `&mut [u8]` of length `len`
/// immediately and volatile-scrubs the page before unmapping on drop.
struct Buffer {
    pages: MemoryRange,
    used: usize,
}

impl Buffer {
    fn new(len: usize) -> Self {
        let len_to_page = ((len + 4095) & !4095).max(4096);
        let pages = xous::syscall::map_memory(
            None,
            None,
            len_to_page,
            MemoryFlags::R | MemoryFlags::W,
        )
        .expect("dabaoski-store-svc client: OOM mapping IPC page");
        Self { pages, used: len }
    }

    fn as_ref(&self) -> &[u8] {
        // SAFETY: `pages` is mapped R|W for `>= used` bytes and uniquely owned by `self`.
        unsafe { &self.pages.as_slice::<u8>()[..self.used] }
    }

    fn as_mut(&mut self) -> &mut [u8] {
        // SAFETY: `pages` is mapped R|W for `>= used` bytes and uniquely owned by `self`.
        unsafe { &mut self.pages.as_slice_mut::<u8>()[..self.used] }
    }

    fn lend_mut(&mut self, conn: CID, id: u32) -> Result<xous::Result, xous::Error> {
        let msg = MemoryMessage {
            id: id as usize,
            buf: self.pages,
            offset: None,
            valid: MemorySize::new(self.used),
        };
        send_message(conn, Message::MutableBorrow(msg))
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        let ptr = self.pages.as_mut_ptr();
        for i in 0..self.used {
            unsafe {
                ptr.add(i).write_volatile(0);
            }
        }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
        xous::syscall::unmap_memory(self.pages).expect("dabaoski-store-svc client: unmap failed");
    }
}

/// Xous IPC client handle for `dabaoski-store-svc`.
#[derive(Debug)]
pub struct StoreClient {
    conn: CID,
}

impl StoreClient {
    /// Connect to `dabaoski-store-svc` via `xous-names`.
    pub fn new(xns: &xous_names::XousNames) -> Result<Self, xous::Error> {
        let conn = xns.request_connection_blocking(SERVER_NAME_DABAOSKI_STORE)?;
        Ok(Self { conn })
    }

    /// Ask `dabaoski-store-svc` to verify/initialize its RRAM store on boot
    /// (completes any interrupted `RESET_COMPLETION` wipe).
    pub fn init(&self) -> Result<(), StoreError> {
        scalar_status(send_message(
            self.conn,
            Message::new_blocking_scalar(StoreOpcode::Init as usize, 0, 0, 0, 0),
        ))
    }

    /// Look up the decrypted value for logical OpenSK key `0..=4095`.
    pub fn find(&self, key: usize) -> Result<Option<Vec<u8>>, StoreError> {
        if key > MAX_KV_KEY {
            return Err(StoreError::InvalidArgument);
        }
        let req = FindWire::new_request(key as u16);
        let mut buf = Buffer::new(FindWire::WIRE_LEN);
        req.encode(buf.as_mut())?;
        buf.lend_mut(self.conn, StoreOpcode::Find as u32)
            .map_err(|_| StoreError::IoError)?;

        let resp = FindWire::decode(buf.as_ref())?;
        match resp.status {
            StoreStatus::Ok => Ok(Some(
                resp.value_slice()
                    .ok_or(StoreError::Corrupted)?
                    .to_vec(),
            )),
            StoreStatus::NotFound => Ok(None),
            err => Err(err.into_store_error()),
        }
    }

    /// Insert or overwrite `(key, value)` (AEAD-encrypted by `dabaoski-store-svc`).
    pub fn insert(&self, key: usize, value: &[u8]) -> Result<(), StoreError> {
        let req = InsertWire::new_request(key, value)?;
        let mut buf = Buffer::new(InsertWire::WIRE_LEN);
        req.encode(buf.as_mut())?;
        buf.lend_mut(self.conn, StoreOpcode::Insert as u32)
            .map_err(|_| StoreError::IoError)?;

        let resp = InsertWire::decode(buf.as_ref())?;
        match resp.status {
            StoreStatus::Ok => Ok(()),
            err => Err(err.into_store_error()),
        }
    }

    /// Remove a logical OpenSK key (`0..=4095`).
    pub fn remove(&self, key: usize) -> Result<(), StoreError> {
        if key > MAX_KV_KEY {
            return Err(StoreError::InvalidArgument);
        }
        scalar_status(send_message(
            self.conn,
            Message::new_blocking_scalar(StoreOpcode::Remove as usize, key, 0, 0, 0),
        ))
    }

    /// Enumerate all present logical key indices.
    pub fn list_keys(&self) -> Result<Vec<usize>, StoreError> {
        let req = ListKeysWire::new();
        let mut buf = Buffer::new(ListKeysWire::WIRE_LEN);
        req.encode(buf.as_mut())?;
        buf.lend_mut(self.conn, StoreOpcode::ListKeys as u32)
            .map_err(|_| StoreError::IoError)?;

        let resp = ListKeysWire::decode(buf.as_ref())?;
        match resp.status {
            StoreStatus::Ok => Ok(resp.to_key_vec()),
            err => Err(err.into_store_error()),
        }
    }

    /// Perform a CTAP2 factory reset, wiping all keys `>= NUM_PERSISTENT_KEYS`
    /// while preserving persistent attestation keys (`< NUM_PERSISTENT_KEYS`).
    pub fn reset(&self) -> Result<(), StoreError> {
        scalar_status(send_message(
            self.conn,
            Message::new_blocking_scalar(StoreOpcode::Reset as usize, 0, 0, 0, 0),
        ))
    }

    /// Query RRAM KV store capacity and lifetime telemetry.
    pub fn stats(&self) -> Result<StoreStats, StoreError> {
        let mut buf = Buffer::new(StoreStats::WIRE_LEN);
        StoreStats::default().encode(StoreStatus::Ok, buf.as_mut())?;
        buf.lend_mut(self.conn, StoreOpcode::Stats as u32)
            .map_err(|_| StoreError::IoError)?;

        let (status, stats) = StoreStats::decode(buf.as_ref())?;
        match status {
            StoreStatus::Ok => Ok(stats),
            err => Err(err.into_store_error()),
        }
    }
}

fn scalar_status(res: Result<xous::Result, xous::Error>) -> Result<(), StoreError> {
    match res {
        Ok(xous::Result::Scalar1(code)) => {
            let status = StoreStatus::try_from(code as u8).map_err(|_| StoreError::IoError)?;
            match status {
                StoreStatus::Ok => Ok(()),
                err => Err(err.into_store_error()),
            }
        }
        _ => Err(StoreError::IoError),
    }
}

fn store_err_to_ctap(err: StoreError) -> Ctap2StatusCode {
    StoreStatus::from(err).into_ctap_error()
}

impl Persist for StoreClient {
    fn find(&self, key: usize) -> CtapResult<Option<Vec<u8>>> {
        StoreClient::find(self, key).map_err(store_err_to_ctap)
    }

    fn insert(&mut self, key: usize, value: &[u8]) -> CtapResult<()> {
        StoreClient::insert(self, key, value).map_err(store_err_to_ctap)
    }

    fn remove(&mut self, key: usize) -> CtapResult<()> {
        StoreClient::remove(self, key).map_err(store_err_to_ctap)
    }

    fn iter(&self) -> CtapResult<PersistIter<'_>> {
        let keys = StoreClient::list_keys(self).map_err(store_err_to_ctap)?;
        Ok(Box::new(keys.into_iter().map(Ok)))
    }

    fn init(&mut self) -> CtapResult<()> {
        StoreClient::init(self).map_err(store_err_to_ctap)
    }

    fn reset(&mut self) -> CtapResult<()> {
        StoreClient::reset(self).map_err(store_err_to_ctap)
    }

    fn get_large_blob<'a>(
        &self,
        offset: usize,
        byte_count: usize,
        buffer: Option<&'a LargeBlobBuffer>,
    ) -> CtapResult<Option<Cow<'a, [u8]>>> {
        get_large_blob_sharded(
            self,
            offset,
            byte_count,
            buffer,
            ENCRYPTED_LARGE_BLOB_SHARD_LEN,
        )
    }

    fn commit_large_blob_array(&mut self, buffer: &LargeBlobBuffer) -> CtapResult<()> {
        commit_large_blob_sharded(
            self,
            buffer,
            ENCRYPTED_LARGE_BLOB_SHARD_LEN,
            MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE,
        )
    }
}
