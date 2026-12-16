//! `dabaoski-store-svc` — Xous server owning Dabao RRAM app slots `128..1536` (44 KiB).
//!
//! Wraps `dabaoski_store::RramKvStore` (`wasefire-store`) inside `EncryptedPersist`
//! (ChaCha20-Poly1305 with key-bound AAD) so every value persisted into Dabao's
//! `PartitionAccess::Open` application RRAM partition is encrypted and authenticated.

#[cfg(not(feature = "hw-slot128-verify"))]
use dabaoski_crypto::EntropySource;
#[cfg(not(feature = "hw-slot128-verify"))]
use dabaoski_store::api::{FindWire, InsertWire, ListKeysWire};
use dabaoski_store::api::{SERVER_NAME_DABAOSKI_STORE, StoreOpcode, StoreStats, StoreStatus};
#[cfg(not(feature = "hw-slot128-verify"))]
use dabaoski_store::opensk::api::persist::Persist;
#[cfg(not(feature = "hw-slot128-verify"))]
use dabaoski_store::{EncryptedPersist, RramKvStore};
use dabaoski_store::{SlotBackend, layout};
#[cfg(not(feature = "board-dabao"))]
use dabaoski_store::WrappingKey;
#[cfg(feature = "board-dabao")]
use dabaoski_store::{KEYSTORE_DOMAIN, derive_wrapping_key};
#[cfg(feature = "board-dabao")]
use dabaoski_xous_keystore::{DabaoKeystoreBackend, DabaoKeystoreOracle};
#[cfg(all(feature = "board-dabao", not(feature = "hw-slot128-verify")))]
use dabaoski_xous_trng::checked_dabao_trng;
/// Borrow the valid byte slice of a lent Xous `MemoryMessage`.
fn memory_slice_mut(mem: &mut xous::MemoryMessage) -> &mut [u8] {
    let valid_len = mem
        .valid
        .map(|v| v.get())
        .unwrap_or(mem.buf.len())
        .min(mem.buf.len());
    // SAFETY: `mem.buf` is a valid mutable borrow mapped into this server's address space.
    unsafe { &mut mem.buf.as_slice_mut::<u8>()[..valid_len] }
}

/// Non-hardware simulation wrapping key (never compiled into `board-dabao` firmware).
#[cfg(not(feature = "board-dabao"))]
fn simulation_wrapping_key() -> WrappingKey {
    WrappingKey::new([0xBA; 32])
}

#[cfg(not(feature = "hw-slot128-verify"))]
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
                log::info!("dabaoski-store-svc: Init -> {status:?}");
                xous::return_scalar(msg.sender, status as usize).ok();
            }
            Ok(StoreOpcode::Find) => {
                let Some(mem) = msg.body.memory_message_mut() else {
                    log::warn!("dabaoski-store-svc: Find expected memory message");
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, StoreStatus::InvalidArgument as usize).ok();
                    }
                    continue;
                };
                let slice = memory_slice_mut(mem);
                let mut wire = match FindWire::decode(slice) {
                    Ok(w) => w,
                    Err(err) => {
                        let mut reply = FindWire::new_request(0);
                        reply.status = StoreStatus::from(err);
                        let _ = reply.encode(slice);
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
                let _ = wire.encode(slice);
            }
            Ok(StoreOpcode::Insert) => {
                let Some(mem) = msg.body.memory_message_mut() else {
                    log::warn!("dabaoski-store-svc: Insert expected memory message");
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, StoreStatus::InvalidArgument as usize).ok();
                    }
                    continue;
                };
                let slice = memory_slice_mut(mem);
                let mut wire = match InsertWire::decode(slice) {
                    Ok(w) => w,
                    Err(err) => {
                        let reply = InsertWire {
                            key: 0,
                            status: StoreStatus::from(err),
                            value_len: 0,
                            value: [0u8; dabaoski_store::api::MAX_KV_VALUE_LEN],
                        };
                        let _ = reply.encode(slice);
                        continue;
                    }
                };
                wire.status = match store.insert(wire.key as usize, wire.value_slice()) {
                    Ok(()) => StoreStatus::Ok,
                    Err(code) => StoreStatus::from(code),
                };
                let _ = wire.encode(slice);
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
                    log::warn!("dabaoski-store-svc: ListKeys expected memory message");
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, StoreStatus::InvalidArgument as usize).ok();
                    }
                    continue;
                };
                let slice = memory_slice_mut(mem);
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
                let _ = wire.encode(slice);
            }
            Ok(StoreOpcode::Reset) => {
                let status = match store.reset() {
                    Ok(()) => StoreStatus::Ok,
                    Err(code) => StoreStatus::from(code),
                };
                log::info!("dabaoski-store-svc: Reset -> {status:?}");
                xous::return_scalar(msg.sender, status as usize).ok();
            }
            Ok(StoreOpcode::Stats) => {
                let Some(mem) = msg.body.memory_message_mut() else {
                    log::warn!("dabaoski-store-svc: Stats expected memory message");
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, StoreStatus::InvalidArgument as usize).ok();
                    }
                    continue;
                };
                let slice = memory_slice_mut(mem);
                match store.inner().stats() {
                    Ok(stats) => {
                        let _ = stats.encode(StoreStatus::Ok, slice);
                    }
                    Err(err) => {
                        let _ = StoreStats::default().encode(StoreStatus::from(err), slice);
                    }
                }
            }
            Err(unknown) => {
                log::warn!("dabaoski-store-svc: unknown opcode {unknown}");
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, StoreStatus::InvalidArgument as usize).ok();
                }
            }
        }
    }
}

/// Hardware verification probe for `baosk-llj.1`:
/// writes a tagged 32-byte record to Dabao app slot 128 (`index = 0`), measures
/// `write_app_key` / `read_app_key` latency, and verifies byte-for-byte persistence
/// across reboot without formatting the RRAM partition.
#[cfg(all(feature = "board-dabao", feature = "hw-slot128-verify"))]
fn run_hw_slot128_verify(sid: xous::SID, xns: &xous_names::XousNames) -> ! {
    const TAG: [u8; 32] = *b"BAOSK-LLJ1-SLOT128-PERSIST-0001!";
    const ERASED: [u8; 32] = [0xFF; 32];

    let tt = ticktimer::Ticktimer::new().expect("failed to connect to ticktimer");

    let t_kdf = tt.elapsed_ms();
    let oracle = DabaoKeystoreOracle::new(xns, KEYSTORE_DOMAIN);
    let _wrapping_key = derive_wrapping_key(&oracle)
        .expect("failed to derive chip-bound wrapping key from Dabao keystore");
    let kdf_ms = tt.elapsed_ms().saturating_sub(t_kdf);
    log::info!(
        "HW_VERIFY[baosk-llj.1]: keystore ParBlock KDF OK in {} ms (domain={KEYSTORE_DOMAIN})",
        kdf_ms
    );

    let mut backend = DabaoKeystoreBackend::new(xns);
    let t_r0 = tt.elapsed_ms();
    let initial = backend.read_slot(0).expect("read_app_key(128) failed");
    let dt_r0 = tt.elapsed_ms().saturating_sub(t_r0);
    let init_prefix = u32::from_be_bytes([initial[0], initial[1], initial[2], initial[3]]);

    let mut report = StoreStats {
        used_words: 0,
        total_words: kdf_ms as u32,
        lifetime_used_words: 0,
        lifetime_total_words: 0,
        entry_count: dt_r0 as u32,
        max_value_len: init_prefix,
    };

    if initial == TAG {
        log::info!(
            "HW_VERIFY[baosk-llj.1]: PERSISTENCE PASS! Slot 128 matched exact 32-byte tag across reboot (read={} ms)",
            dt_r0
        );
        let t_clr = tt.elapsed_ms();
        backend
            .write_slot(0, &ERASED)
            .expect("cleanup write_app_key(128) failed");
        let dt_clr = tt.elapsed_ms().saturating_sub(t_clr);
        let check = backend
            .read_slot(0)
            .expect("cleanup read_app_key(128) failed");
        if check == ERASED {
            report.used_words = 2;
            report.lifetime_used_words = dt_clr as u32;
            log::info!(
                "HW_VERIFY[baosk-llj.1]: CLEANUP PASS — slot 128 restored to 0xFF in {} ms",
                dt_clr
            );
        } else {
            report.used_words = 0xDEAD;
        }
    } else {
        log::info!(
            "HW_VERIFY[baosk-llj.1]: initial slot 128 read={} ms first8={:02x?}",
            dt_r0,
            &initial[..8]
        );
        let mut write_ms = [0u64; 5];
        let t_total = tt.elapsed_ms();
        for slot_ms in &mut write_ms {
            let t0 = tt.elapsed_ms();
            backend
                .write_slot(0, &TAG)
                .expect("write_app_key(128) failed");
            *slot_ms = tt.elapsed_ms().saturating_sub(t0);
        }
        let dt_total = tt.elapsed_ms().saturating_sub(t_total);
        let max_w = write_ms.into_iter().max().unwrap_or(0);

        let t_rb = tt.elapsed_ms();
        let readback = backend
            .read_slot(0)
            .expect("readback read_app_key(128) failed");
        let dt_rb = tt.elapsed_ms().saturating_sub(t_rb);
        report.lifetime_used_words = dt_total as u32;
        report.lifetime_total_words = max_w as u32;
        report.entry_count = dt_rb as u32;
        if readback == TAG {
            report.used_words = 1;
            log::info!(
                "HW_VERIFY[baosk-llj.1]: WRITE+READBACK PASS (5 writes total={} ms, each={:?} ms, read={} ms) — reboot Dabao to verify persistence",
                dt_total,
                write_ms,
                dt_rb
            );
        } else {
            report.used_words = 0xDEAD;
            log::error!(
                "HW_VERIFY[baosk-llj.1]: READBACK MISMATCH! got={:02x?}",
                &readback[..8]
            );
        }
    }

    loop {
        let mut msg = xous::receive_message(sid).expect("receive_message failed");
        match StoreOpcode::try_from(msg.body.id()) {
            Ok(StoreOpcode::Init) => {
                log::info!("dabaoski-store-svc(hw-slot128-verify): Init -> Ok (deferred)");
                xous::return_scalar(msg.sender, StoreStatus::Ok as usize).ok();
            }
            Ok(StoreOpcode::Stats) => {
                if let Some(mem) = msg.body.memory_message_mut() {
                    let slice = memory_slice_mut(mem);
                    let _ = report.encode(StoreStatus::Ok, slice);
                } else if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, StoreStatus::InvalidArgument as usize).ok();
                }
            }
            _ => {
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, StoreStatus::IoError as usize).ok();
                }
            }
        }
    }
}

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!(
        "dabaoski-store-svc starting (PID {}, reserved app slots {:?}, {} KiB)",
        xous::process::id(),
        layout::DABAOSKI_SLOT_RANGE,
        layout::DABAOSKI_BYTE_LEN / 1024,
    );

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");

    // Cap connections at 1 so only `dabaoski-ctap-svc` can connect after boot.
    let sid = xns
        .register_name(SERVER_NAME_DABAOSKI_STORE, Some(1))
        .expect("failed to register dabaoski-store-svc");

    #[cfg(all(feature = "board-dabao", feature = "hw-slot128-verify"))]
    {
        run_hw_slot128_verify(sid, &xns);
    }

    #[cfg(all(feature = "board-dabao", not(feature = "hw-slot128-verify")))]
    {
        let oracle = DabaoKeystoreOracle::new(&xns, KEYSTORE_DOMAIN);
        let wrapping_key = derive_wrapping_key(&oracle)
            .expect("failed to derive chip-bound wrapping key from Dabao keystore");
        log::info!(
            "dabaoski-store-svc: derived chip-bound wrapping key via keystore AesOracle (domain={KEYSTORE_DOMAIN})"
        );
        let backend = DabaoKeystoreBackend::new(&xns);
        let kv = match RramKvStore::open(backend) {
            Ok(kv) => kv,
            Err((err, mut backend)) => {
                log::warn!(
                    "dabaoski-store-svc: RramKvStore::open failed ({err:?}); formatting {} RRAM slots to 0xFF",
                    backend.slot_count()
                );
                let erased = [0xFFu8; dabaoski_store::SLOT_SIZE];
                for idx in 0..backend.slot_count() {
                    if backend.read_slot(idx).ok().as_ref() != Some(&erased) {
                        backend
                            .write_slot(idx, &erased)
                            .expect("failed to erase Dabao RRAM slot during initial format");
                    }
                }
                RramKvStore::open(backend)
                    .map_err(|(e, _)| e)
                    .expect("failed to open RramKvStore after formatting Dabao RRAM slots")
            }
        };
        let rng = checked_dabao_trng(&xns);
        let store = EncryptedPersist::new(kv, &wrapping_key, rng);
        serve_loop(sid, store);
    }

    #[cfg(not(feature = "board-dabao"))]
    {
        let wrapping_key = simulation_wrapping_key();
        let backend = dabaoski_store::MemSlotBackend::new_dabao_default();
        let kv = RramKvStore::open(backend)
            .map_err(|(e, _)| e)
            .expect("failed to open in-memory RramKvStore");
        let rng = dabaoski_crypto::TestEntropy::new(0xBA05_0001);
        let store = EncryptedPersist::new(kv, &wrapping_key, rng);
        serve_loop(sid, store);
    }
}
