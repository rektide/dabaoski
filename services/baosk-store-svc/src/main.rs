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
use baosk_store::{KEYSTORE_DOMAIN, derive_wrapping_key};
#[cfg(feature = "board-dabao")]
use baosk_xous_keystore::{DabaoKeystoreBackend, DabaoKeystoreOracle};
#[cfg(feature = "board-dabao")]
use baosk_xous_trng::checked_dabao_trng;
use xous_ipc::Buffer;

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
        let oracle = DabaoKeystoreOracle::new(&xns, KEYSTORE_DOMAIN);
        let wrapping_key = derive_wrapping_key(&oracle)
            .expect("failed to derive chip-bound wrapping key from Dabao keystore");
        log::info!(
            "baosk-store-svc: derived chip-bound wrapping key via keystore AesOracle (domain={KEYSTORE_DOMAIN})"
        );
        let backend = DabaoKeystoreBackend::new(&xns);
        let kv = RramKvStore::open(backend)
            .map_err(|(e, _)| e)
            .expect("failed to open RramKvStore over Dabao keystore");
        let rng = checked_dabao_trng(&xns);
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
