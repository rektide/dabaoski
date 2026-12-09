//! `baosk-store-svc` — Xous server owning Dabao RRAM app slots `128..1536` (44 KiB).
//!
//! Wraps `baosk_store::RramKvStore` (`wasefire-store`) inside `EncryptedPersist`
//! (ChaCha20-Poly1305 with key-bound AAD) so every value persisted into Dabao's
//! `PartitionAccess::Open` application RRAM partition is encrypted and authenticated.

use baosk_crypto::EntropySource;
use baosk_store::api::{
    FindWire, InsertWire, ListKeysWire, SERVER_NAME_BAOSK_STORE, StoreOpcode, StoreStats,
    StoreStatus,
};
use baosk_store::opensk::api::persist::Persist;
use baosk_store::{EncryptedPersist, RramKvStore, SlotBackend, layout};
#[cfg(not(feature = "board-dabao"))]
use baosk_store::WrappingKey;
#[cfg(feature = "board-dabao")]
use baosk_store::{
    AesParBlockOracle, KEYSTORE_DOMAIN, SLOT_SIZE, StoreError, derive_wrapping_key,
    key_wrap::{AES_BLOCK_LEN, ORACLE_PAR_BLOCKS},
};
use xous_ipc::Buffer;

#[cfg(feature = "board-dabao")]
struct DabaoKeystoreBackend {
    ks: keystore::Keystore,
}

#[cfg(feature = "board-dabao")]
impl DabaoKeystoreBackend {
    fn new(xns: &xous_names::XousNames) -> Self {
        Self {
            ks: keystore::Keystore::new(xns),
        }
    }
}

#[cfg(feature = "board-dabao")]
impl SlotBackend for DabaoKeystoreBackend {
    fn slot_count(&self) -> usize {
        layout::BAOSK_SLOT_COUNT
    }

    fn read_slot(&self, index: usize) -> Result<[u8; SLOT_SIZE], StoreError> {
        let dabao_idx = layout::to_dabao_app_slot(index).ok_or(StoreError::OutOfBounds {
            index,
            count: layout::BAOSK_SLOT_COUNT,
        })?;
        self.ks
            .read_app_key(dabao_idx)
            .map_err(|_| StoreError::IoError)
    }

    fn write_slot(&mut self, index: usize, data: &[u8; SLOT_SIZE]) -> Result<(), StoreError> {
        let dabao_idx = layout::to_dabao_app_slot(index).ok_or(StoreError::OutOfBounds {
            index,
            count: layout::BAOSK_SLOT_COUNT,
        })?;
        self.ks
            .write_app_key(dabao_idx, data)
            .map_err(|_| StoreError::IoError)
    }
}

/// Domain-separated 16-block parallel AES-256 oracle over Dabao's Xous `keystore` server.
///
/// Uses `Keystore::new_key(xns, KEYSTORE_DOMAIN)` + `BlockEncrypt::encrypt_blocks` on a
/// 16-block array so the RPC takes `AesBlockType::ParBlock` (avoiding the by-value
/// `SingleBlock` bug in `xous-core@ce9a96e16`).
#[cfg(feature = "board-dabao")]
struct DabaoKeystoreOracle {
    ks: keystore::Keystore,
}

#[cfg(feature = "board-dabao")]
impl DabaoKeystoreOracle {
    fn new(xns: &xous_names::XousNames) -> Self {
        Self {
            ks: keystore::Keystore::new_key(xns, KEYSTORE_DOMAIN),
        }
    }
}

#[cfg(feature = "board-dabao")]
impl AesParBlockOracle for DabaoKeystoreOracle {
    fn encrypt_par_blocks(&self, blocks: &mut [[u8; AES_BLOCK_LEN]; ORACLE_PAR_BLOCKS]) {
        use keystore::{BlockEncrypt, GenericArray, U16};

        let mut ga_blocks: [GenericArray<u8, U16>; ORACLE_PAR_BLOCKS] =
            core::array::from_fn(|i| GenericArray::from(blocks[i]));
        self.ks.encrypt_blocks(&mut ga_blocks);
        for (dst, src) in blocks.iter_mut().zip(ga_blocks.iter_mut()) {
            dst.copy_from_slice(src.as_slice());
            baosk_store::crypto::zeroize_bytes(src.as_mut_slice());
        }
    }
}

/// Hardware TRNG entropy bridge for AEAD nonces on Dabao.
///
/// Mirrors `baosk-ctap-svc`: probes two raw kernel TRNG draws (`xous::create_server_id()`)
/// before constructing `bao1x_hal_service::trng::Trng` and is wrapped in
/// `baosk_crypto::CheckedEntropy` so a stuck TRNG can never produce repeated AEAD nonces.
#[cfg(feature = "board-dabao")]
struct DabaoTrngEntropy {
    trng: bao1x_hal_service::trng::Trng,
}

#[cfg(feature = "board-dabao")]
impl DabaoTrngEntropy {
    fn new(xns: &xous_names::XousNames) -> Self {
        let s0 = xous::create_server_id()
            .expect("kernel TRNG probe 0 failed")
            .to_array();
        let s1 = xous::create_server_id()
            .expect("kernel TRNG probe 1 failed")
            .to_array();
        assert!(
            s0 != [0; 4] && s0 != [u32::MAX; 4] && s1 != [0; 4] && s1 != [u32::MAX; 4] && s0 != s1,
            "Dabao kernel TRNG startup health check failed"
        );
        Self {
            trng: bao1x_hal_service::trng::Trng::new(xns)
                .expect("failed to connect to TRNG manager"),
        }
    }
}

#[cfg(feature = "board-dabao")]
impl EntropySource for DabaoTrngEntropy {
    fn fill_random(&mut self, dest: &mut [u8]) {
        self.trng.fill_bytes_via_next(dest);
    }
}

/// Non-hardware simulation wrapping key (never compiled into `board-dabao` firmware).
#[cfg(not(feature = "board-dabao"))]
fn simulation_wrapping_key() -> WrappingKey {
    WrappingKey::new([0xBA; 32])
}

fn serve_loop<B: SlotBackend, R: EntropySource>(
    sid: xous::SID,
    mut store: EncryptedPersist<RramKvStore<B>, R>,
) -> ! {
    loop {
        let mut msg = xous::receive_message(sid).expect("receive_message failed");
        match StoreOpcode::try_from(msg.body.id()) {
            Ok(StoreOpcode::Init) => {
                let status = match store.init() {
                    Ok(()) => StoreStatus::Ok,
                    Err(code) => StoreStatus::from(code),
                };
                log::info!("baosk-store-svc: Init -> {status:?}");
                xous::return_scalar(msg.sender, status as usize).ok();
            }
            Ok(StoreOpcode::Find) => {
                let Some(mem) = msg.body.memory_message_mut() else {
                    log::warn!("baosk-store-svc: Find expected memory message");
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, StoreStatus::InvalidArgument as usize).ok();
                    }
                    continue;
                };
                let mut buf = unsafe { Buffer::from_memory_message_mut(mem) };
                let mut wire = match FindWire::decode(buf.as_ref()) {
                    Ok(w) => w,
                    Err(err) => {
                        let mut reply = FindWire::new_request(0);
                        reply.status = StoreStatus::from(err);
                        let _ = reply.encode(buf.as_mut());
                        continue;
                    }
                };
                match store.find(wire.key as usize) {
                    Ok(Some(bytes)) => {
                        if let Err(err) = wire.set_found(&bytes) {
                            wire.status = StoreStatus::from(err);
                        }
                    }
                    Ok(None) => {
                        wire.status = StoreStatus::NotFound;
                        wire.value_len = 0;
                    }
                    Err(code) => {
                        wire.status = StoreStatus::from(code);
                        wire.value_len = 0;
                    }
                }
                let _ = wire.encode(buf.as_mut());
            }
            Ok(StoreOpcode::Insert) => {
                let Some(mem) = msg.body.memory_message_mut() else {
                    log::warn!("baosk-store-svc: Insert expected memory message");
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, StoreStatus::InvalidArgument as usize).ok();
                    }
                    continue;
                };
                let mut buf = unsafe { Buffer::from_memory_message_mut(mem) };
                let mut wire = match InsertWire::decode(buf.as_ref()) {
                    Ok(w) => w,
                    Err(err) => {
                        let reply = InsertWire {
                            key: 0,
                            status: StoreStatus::from(err),
                            value_len: 0,
                            value: [0u8; baosk_store::api::MAX_KV_VALUE_LEN],
                        };
                        let _ = reply.encode(buf.as_mut());
                        continue;
                    }
                };
                wire.status = match store.insert(wire.key as usize, wire.value_slice()) {
                    Ok(()) => StoreStatus::Ok,
                    Err(code) => StoreStatus::from(code),
                };
                let _ = wire.encode(buf.as_mut());
            }
            Ok(StoreOpcode::Remove) => {
                let key = msg.body.scalar_message().map(|s| s.arg1).unwrap_or(usize::MAX);
                let status = match store.remove(key) {
                    Ok(()) => StoreStatus::Ok,
                    Err(code) => StoreStatus::from(code),
                };
                xous::return_scalar(msg.sender, status as usize).ok();
            }
            Ok(StoreOpcode::ListKeys) => {
                let Some(mem) = msg.body.memory_message_mut() else {
                    log::warn!("baosk-store-svc: ListKeys expected memory message");
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, StoreStatus::InvalidArgument as usize).ok();
                    }
                    continue;
                };
                let mut buf = unsafe { Buffer::from_memory_message_mut(mem) };
                let mut wire = ListKeysWire::new();
                match store.inner().list_keys() {
                    Ok(keys) => {
                        if let Err(err) = wire.set_keys(&keys) {
                            wire.status = StoreStatus::from(err);
                        }
                    }
                    Err(err) => {
                        wire.status = StoreStatus::from(err);
                    }
                }
                let _ = wire.encode(buf.as_mut());
            }
            Ok(StoreOpcode::Reset) => {
                let status = match store.reset() {
                    Ok(()) => StoreStatus::Ok,
                    Err(code) => StoreStatus::from(code),
                };
                log::info!("baosk-store-svc: Reset -> {status:?}");
                xous::return_scalar(msg.sender, status as usize).ok();
            }
            Ok(StoreOpcode::Stats) => {
                let Some(mem) = msg.body.memory_message_mut() else {
                    log::warn!("baosk-store-svc: Stats expected memory message");
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, StoreStatus::InvalidArgument as usize).ok();
                    }
                    continue;
                };
                let mut buf = unsafe { Buffer::from_memory_message_mut(mem) };
                match store.inner().stats() {
                    Ok(stats) => {
                        let _ = stats.encode(StoreStatus::Ok, buf.as_mut());
                    }
                    Err(err) => {
                        let _ = StoreStats::default().encode(StoreStatus::from(err), buf.as_mut());
                    }
                }
            }
            Err(unknown) => {
                log::warn!("baosk-store-svc: unknown opcode {unknown}");
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, StoreStatus::InvalidArgument as usize).ok();
                }
            }
        }
    }
}

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!(
        "baosk-store-svc starting (PID {}, reserved app slots {:?}, {} KiB)",
        xous::process::id(),
        layout::BAOSK_SLOT_RANGE,
        layout::BAOSK_BYTE_LEN / 1024,
    );

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");

    // Cap connections at 1 so only `baosk-ctap-svc` can connect after boot.
    let sid = xns
        .register_name(SERVER_NAME_BAOSK_STORE, Some(1))
        .expect("failed to register baosk-store-svc");

    #[cfg(feature = "board-dabao")]
    {
        let oracle = DabaoKeystoreOracle::new(&xns);
        let wrapping_key = derive_wrapping_key(&oracle)
            .expect("failed to derive chip-bound wrapping key from Dabao keystore");
        log::info!(
            "baosk-store-svc: derived chip-bound wrapping key via keystore AesOracle (domain={KEYSTORE_DOMAIN})"
        );
        let backend = DabaoKeystoreBackend::new(&xns);
        let kv = RramKvStore::open(backend)
            .map_err(|(e, _)| e)
            .expect("failed to open RramKvStore over Dabao keystore");
        let rng = baosk_crypto::CheckedEntropy::new(DabaoTrngEntropy::new(&xns));
        let store = EncryptedPersist::new(kv, &wrapping_key, rng);
        serve_loop(sid, store);
    }

    #[cfg(not(feature = "board-dabao"))]
    {
        let wrapping_key = simulation_wrapping_key();
        let backend = baosk_store::MemSlotBackend::new_dabao_default();
        let kv = RramKvStore::open(backend)
            .map_err(|(e, _)| e)
            .expect("failed to open in-memory RramKvStore");
        let rng = baosk_crypto::TestEntropy::new(0xBA05_0001);
        let store = EncryptedPersist::new(kv, &wrapping_key, rng);
        serve_loop(sid, store);
    }
}
