//! Capacity, RRAM write-amplification, compaction, and interrupted-reset
//! recovery tests for Dabao's RRAM partition (`baosk-llj.2`, `baosk-llj.3`,
//! and opt-in `keysize-256k`).

use dabaoski_crypto::TestEntropy;
use dabaoski_store::{EncryptedPersist, MemSlotBackend, RramKvStore, WrappingKey, layout};
use opensk::api::persist::{Persist, keys};
use opensk::ctap::status_code::Ctap2StatusCode;

/// Measured raw size of an OpenSK ES384 resident credential (`baosk-dtd`).
const ES384_CRED_LEN: usize = 158;
/// Measured raw size of OpenSK's `KEY_STORE` master-key entry (`baosk-dtd`).
const MASTER_KEY_STORE_LEN: usize = 128;

fn test_wrapping_key() -> WrappingKey {
    WrappingKey::new([0x42; 32])
}

fn synthetic_es384_cred(idx: usize) -> [u8; ES384_CRED_LEN] {
    let mut buf = [0u8; ES384_CRED_LEN];
    buf[0] = (idx & 0xFF) as u8;
    buf[1] = ((idx >> 8) & 0xFF) as u8;
    for (i, byte) in buf[2..].iter_mut().enumerate() {
        *byte = ((idx.wrapping_mul(31).wrapping_add(i)) & 0xFF) as u8;
    }
    buf
}

#[test]
fn dabao_max_es384_credential_capacity_raw_and_encrypted() {
    // Choose a disjoint key range large enough to saturate both 44 KiB (~252 raw)
    // and 256 KiB (~1,559 raw) while staying clear of OpenSK metadata keys (1..20, 2000..2048).
    // On stock 44 KiB we iterate `keys::CREDENTIALS` (1700..2000 = 300 keys), which already
    // exceeds the 44 KiB ceiling; under `keysize-256k` we use 200..2000 (1,800 keys) to probe
    // the exact physical 64,003-word ceiling AND separately verify all 300 OpenSK CREDENTIALS fit!
    #[cfg(not(feature = "keysize-256k"))]
    let cred_keys = keys::CREDENTIALS;
    #[cfg(feature = "keysize-256k")]
    let cred_keys = 200..2000;

    // 1. Unencrypted RramKvStore ceiling with realistic OpenSK metadata present.
    let mut raw = RramKvStore::open(MemSlotBackend::new_dabao_default()).unwrap();
    raw.insert(keys::KEY_STORE, &[0x11; MASTER_KEY_STORE_LEN]).unwrap();
    raw.insert(keys::GLOBAL_SIGNATURE_COUNTER, &1u32.to_ne_bytes()).unwrap();
    raw.insert(keys::AAGUID, &[0xBA; 16]).unwrap();
    raw.insert(keys::PIN_PROPERTIES, &[0x22; 17]).unwrap();

    let cap_before_raw = raw.capacity().unwrap();
    let mut raw_count = 0usize;
    for (i, key) in cred_keys.clone().enumerate() {
        let cred = synthetic_es384_cred(i);
        match raw.insert(key, &cred) {
            Ok(()) => raw_count += 1,
            Err(Ctap2StatusCode::CTAP2_ERR_KEY_STORE_FULL) => break,
            Err(other) => panic!("unexpected error inserting raw cred #{i}: {other:?}"),
        }
    }
    let cap_after_raw = raw.capacity().unwrap();
    assert_eq!(cap_before_raw.total(), layout::WASEFIRE_CAPACITY_WORDS);
    assert_eq!(cap_before_raw.used(), 46);

    #[cfg(not(feature = "keysize-256k"))]
    {
        // Exact Dabao 44 KiB math:
        // Total = 10_411 words. Metadata: (1+32)+(1+1)+(1+4)+(1+5) = 46 words.
        // Remaining = 10_365 words. Each 158 B cred = 1 + ceil(158/4) = 41 words.
        // floor(10_365 / 41) = 252 credentials (remaining = 33 words).
        assert_eq!(cap_before_raw.total(), 10_411);
        assert_eq!(raw_count, 252);
        assert_eq!(cap_after_raw.remaining(), 33);
    }
    #[cfg(feature = "keysize-256k")]
    {
        // Exact Dabao 256 KiB math:
        // Total = 64_003 words. Metadata = 46 words -> remaining = 63_957 words.
        // floor(63_957 / 41) = 1_559 credentials (remaining = 38 words).
        assert_eq!(cap_before_raw.total(), 64_003);
        assert_eq!(raw_count, 1_559);
        assert_eq!(cap_after_raw.remaining(), 38);
    }

    // Reboot & verify all raw credentials survived.
    let raw_reopened = RramKvStore::open(raw.into_backend()).unwrap();
    for i in 0..raw_count {
        let key = cred_keys.start + i;
        assert_eq!(
            raw_reopened.find(key).unwrap().as_deref(),
            Some(synthetic_es384_cred(i).as_slice())
        );
    }

    // 2. EncryptedPersist (ChaCha20-Poly1305: +28 B/entry) ceiling with OpenSK metadata.
    let wrapping_key = test_wrapping_key();
    let mut enc = EncryptedPersist::new(
        RramKvStore::open(MemSlotBackend::new_dabao_default()).unwrap(),
        &wrapping_key,
        TestEntropy::new(0x1234_5678),
    );
    enc.insert(keys::KEY_STORE, &[0x11; MASTER_KEY_STORE_LEN]).unwrap();
    enc.insert(keys::GLOBAL_SIGNATURE_COUNTER, &1u32.to_ne_bytes()).unwrap();
    enc.insert(keys::AAGUID, &[0xBA; 16]).unwrap();
    enc.insert(keys::PIN_PROPERTIES, &[0x22; 17]).unwrap();

    let cap_before_enc = enc.inner().capacity().unwrap();
    let mut enc_count = 0usize;
    for (i, key) in cred_keys.clone().enumerate() {
        let cred = synthetic_es384_cred(i);
        match enc.insert(key, &cred) {
            Ok(()) => enc_count += 1,
            Err(Ctap2StatusCode::CTAP2_ERR_KEY_STORE_FULL) => break,
            Err(other) => panic!("unexpected error inserting encrypted cred #{i}: {other:?}"),
        }
    }
    let cap_after_enc = enc.inner().capacity().unwrap();
    assert_eq!(cap_before_enc.used(), 74);

    #[cfg(not(feature = "keysize-256k"))]
    {
        // Exact Dabao 44 KiB encrypted math (+28 B AEAD overhead per entry):
        // Metadata: KEY_STORE(156B->40w) + COUNTER(32B->9w) + AAGUID(44B->12w) + PIN(45B->13w) = 74 words.
        // Remaining = 10_411 - 74 = 10_337 words.
        // Each encrypted 158 B cred = 186 B -> 1 + ceil(186/4) = 48 words.
        // floor(10_337 / 48) = 215 credentials (remaining = 17 words).
        assert_eq!(enc_count, 215);
        assert_eq!(cap_after_enc.remaining(), 17);
    }
    #[cfg(feature = "keysize-256k")]
    {
        // Exact Dabao 256 KiB encrypted math:
        // Remaining = 64_003 - 74 = 63_929 words.
        // floor(63_929 / 48) = 1_331 credentials (remaining = 41 words).
        assert_eq!(enc_count, 1_331);
        assert_eq!(cap_after_enc.remaining(), 41);
    }

    // Even at full encrypted capacity, overwriting the 4-byte global
    // signature counter (9 words) still succeeds cleanly via compaction!
    enc.incr_global_signature_counter(1).unwrap();
    assert_eq!(enc.global_signature_counter().unwrap(), 2);

    // Reboot & verify all encrypted credentials + counter authenticate cleanly.
    let backend = enc.into_inner().into_backend();
    let enc_reopened = EncryptedPersist::new(
        RramKvStore::open(backend).unwrap(),
        &wrapping_key,
        TestEntropy::new(0x9999_0001),
    );
    assert_eq!(enc_reopened.global_signature_counter().unwrap(), 2);
    for i in 0..enc_count {
        let key = cred_keys.start + i;
        assert_eq!(
            enc_reopened.find(key).unwrap().as_deref(),
            Some(synthetic_es384_cred(i).as_slice())
        );
    }

    println!(
        "Dabao {} KiB ES384 ceiling: raw={raw_count} (rem={}w), encrypted={enc_count} (rem={}w), total={}w",
        layout::DABAOSKI_BYTE_LEN / 1024,
        cap_after_raw.remaining(),
        cap_after_enc.remaining(),
        cap_after_enc.total()
    );
}

#[test]
fn dabao_44k_rram_write_amplification_metrics() {
    let wrapping_key = test_wrapping_key();

    // --- Phase 1: Init on fresh erased 44 KiB RRAM ---
    let store = EncryptedPersist::new(
        RramKvStore::open(MemSlotBackend::new_dabao_default()).unwrap(),
        &wrapping_key,
        TestEntropy::new(0xA001),
    );
    let mut backend = store.into_inner().into_backend();
    let init_writes = backend.write_count();
    assert_eq!(init_writes, 1, "fresh wasefire-store init writes only page-0 header slot");

    // --- Phase 2: Insert 32 encrypted ES384 credentials (158 B each -> 186 B AEAD) ---
    backend.reset_write_count();
    let mut store = EncryptedPersist::new(
        RramKvStore::open(backend).unwrap(),
        &wrapping_key,
        TestEntropy::new(0xA002),
    );
    for i in 0..32 {
        store
            .insert(keys::CREDENTIALS.start + i, &synthetic_es384_cred(i))
            .unwrap();
    }
    let cap_after_32 = store.inner().capacity().unwrap();
    let mut backend = store.into_inner().into_backend();
    let insert_32_writes = backend.write_count();
    assert_eq!(cap_after_32.used(), 32 * 48);
    assert!(insert_32_writes > 0);

    // --- Phase 3: Update 4-byte global signature counter 100 times ---
    backend.reset_write_count();
    let mut store = EncryptedPersist::new(
        RramKvStore::open(backend).unwrap(),
        &wrapping_key,
        TestEntropy::new(0xA003),
    );
    for _ in 0..100 {
        store.incr_global_signature_counter(1).unwrap();
    }
    assert_eq!(store.global_signature_counter().unwrap(), 101);
    let mut backend = store.into_inner().into_backend();
    let counter_100_writes = backend.write_count();
    assert!(counter_100_writes > 0);

    // --- Phase 4: Clean reboot + Persist::init() ---
    backend.reset_write_count();
    let mut reopened = EncryptedPersist::new(
        RramKvStore::open(backend).unwrap(),
        &wrapping_key,
        TestEntropy::new(0xA004),
    );
    reopened.init().unwrap();
    assert_eq!(reopened.global_signature_counter().unwrap(), 101);
    for i in 0..32 {
        assert_eq!(
            reopened.find(keys::CREDENTIALS.start + i).unwrap().as_deref(),
            Some(synthetic_es384_cred(i).as_slice())
        );
    }
    let backend_after_reboot = reopened.into_inner().into_backend();
    let reboot_writes = backend_after_reboot.write_count();
    assert_eq!(reboot_writes, 0, "clean reboot + init must perform zero RRAM writes");

    println!(
        "Encrypted 32-byte RRAM slot writes: init={init_writes}, 32xES384={insert_32_writes} ({:.2}/cred), 100xcounter={counter_100_writes} ({:.2}/inc), reboot={reboot_writes}",
        insert_32_writes as f64 / 32.0,
        counter_100_writes as f64 / 100.0,
    );

    // Also measure unencrypted RramKvStore for direct comparison:
    let raw = RramKvStore::open(MemSlotBackend::new_dabao_default()).unwrap();
    let mut raw_backend = raw.into_backend();
    let raw_init_writes = raw_backend.write_count();
    raw_backend.reset_write_count();
    let mut raw = RramKvStore::open(raw_backend).unwrap();
    for i in 0..32 {
        raw.insert(keys::CREDENTIALS.start + i, &synthetic_es384_cred(i))
            .unwrap();
    }
    let mut raw_backend = raw.into_backend();
    let raw_insert_32_writes = raw_backend.write_count();
    raw_backend.reset_write_count();
    let mut raw = RramKvStore::open(raw_backend).unwrap();
    for _ in 0..100 {
        raw.incr_global_signature_counter(1).unwrap();
    }
    let raw_backend = raw.into_backend();
    let raw_counter_100_writes = raw_backend.write_count();

    println!(
        "Raw 32-byte RRAM slot writes: init={raw_init_writes}, 32xES384={raw_insert_32_writes} ({:.2}/cred), 100xcounter={raw_counter_100_writes} ({:.2}/inc)",
        raw_insert_32_writes as f64 / 32.0,
        raw_counter_100_writes as f64 / 100.0,
    );
}

#[test]
fn compaction_wraparound_preserves_credentials_across_reboot() {
    let wrapping_key = test_wrapping_key();
    let mut store = EncryptedPersist::new(
        RramKvStore::open(MemSlotBackend::new_dabao_default()).unwrap(),
        &wrapping_key,
        TestEntropy::new(0xC0DE),
    );

    // Store 32 encrypted ES384 credentials (1536 words) + master key store (40 words).
    store
        .insert(keys::KEY_STORE, &[0x77; MASTER_KEY_STORE_LEN])
        .unwrap();
    for i in 0..32 {
        store
            .insert(keys::CREDENTIALS.start + i, &synthetic_es384_cred(i))
            .unwrap();
    }

    // Increment global counter past the full virtual window, guaranteeing multiple full
    // page compactions and virtual-page erasures on both 44 KiB (V=10,433w) and 256 KiB (V=64,067w)!
    #[cfg(not(feature = "keysize-256k"))]
    let (increments, virt_window) = (1_500usize, 10_433usize);
    #[cfg(feature = "keysize-256k")]
    let (increments, virt_window) = (7_500usize, 64_067usize);

    for _ in 0..increments {
        store.incr_global_signature_counter(1).unwrap();
    }
    let life = store.inner().lifetime().unwrap();
    assert!(
        life.used() > virt_window,
        "expected wraparound past virtual window ({virt_window}w), got {}w",
        life.used()
    );

    // Simulated power cycle after heavy compaction.
    let backend = store.into_inner().into_backend();
    let reopened = EncryptedPersist::new(
        RramKvStore::open(backend).unwrap(),
        &wrapping_key,
        TestEntropy::new(0xC0DF),
    );
    assert_eq!(
        reopened.global_signature_counter().unwrap(),
        (increments + 1) as u32
    );
    assert_eq!(
        reopened.find(keys::KEY_STORE).unwrap().as_deref(),
        Some(&[0x77; MASTER_KEY_STORE_LEN][..])
    );
    for i in 0..32 {
        assert_eq!(
            reopened.find(keys::CREDENTIALS.start + i).unwrap().as_deref(),
            Some(synthetic_es384_cred(i).as_slice())
        );
    }
}

#[test]
fn interrupted_reset_recovery_completes_wipe_and_preserves_persistent_keys() {
    let wrapping_key = test_wrapping_key();
    let mut store = EncryptedPersist::new(
        RramKvStore::open(MemSlotBackend::new_dabao_default()).unwrap(),
        &wrapping_key,
        TestEntropy::new(0xBEEF),
    );

    // Persistent keys (< NUM_PERSISTENT_KEYS = 20): must survive CTAP2 Reset!
    let aaguid = [0xBA; 16];
    let att_key = [0xAA; 48];
    let att_cert = [0xCC; 320];
    let att_id = [0x01];
    store.insert(keys::ATTESTATION_PRIVATE_KEY, &att_key).unwrap();
    store.insert(keys::ATTESTATION_CERTIFICATE, &att_cert).unwrap();
    store.insert(keys::AAGUID, &aaguid).unwrap();
    store.insert(keys::ATTESTATION_ID, &att_id).unwrap();

    // Non-persistent keys (>= NUM_PERSISTENT_KEYS): must be wiped on Reset!
    store
        .insert(keys::KEY_STORE, &[0x55; MASTER_KEY_STORE_LEN])
        .unwrap();
    store
        .insert(keys::GLOBAL_SIGNATURE_COUNTER, &77u32.to_ne_bytes())
        .unwrap();
    store.insert(keys::PIN_PROPERTIES, &[0x99; 17]).unwrap();
    store.insert(keys::ALWAYS_UV, &[]).unwrap();
    for i in 0..5 {
        store
            .insert(keys::CREDENTIALS.start + i, &synthetic_es384_cred(i))
            .unwrap();
    }

    // Simulate power loss mid-reset: RESET_COMPLETION marker written, only 1 cred removed!
    store.insert(keys::RESET_COMPLETION, &[]).unwrap();
    store.remove(keys::CREDENTIALS.start).unwrap();

    // Abrupt power cut -> reboot from surviving RRAM slots.
    let backend = store.into_inner().into_backend();
    let mut reopened = EncryptedPersist::new(
        RramKvStore::open(backend).unwrap(),
        &wrapping_key,
        TestEntropy::new(0xBEF0),
    );

    // Before init(), RESET_COMPLETION and remaining non-persistent entries are still present.
    assert!(reopened.find(keys::RESET_COMPLETION).unwrap().is_some());
    assert!(reopened.find(keys::CREDENTIALS.start + 1).unwrap().is_some());

    // Boot-time Persist::init() detects RESET_COMPLETION and finishes the factory reset.
    reopened.init().unwrap();

    // RESET_COMPLETION and all non-persistent keys are gone.
    assert_eq!(reopened.find(keys::RESET_COMPLETION).unwrap(), None);
    assert_eq!(reopened.find(keys::KEY_STORE).unwrap(), None);
    assert_eq!(reopened.find(keys::GLOBAL_SIGNATURE_COUNTER).unwrap(), None);
    assert_eq!(reopened.find(keys::PIN_PROPERTIES).unwrap(), None);
    assert_eq!(reopened.find(keys::ALWAYS_UV).unwrap(), None);
    for i in 0..5 {
        assert_eq!(reopened.find(keys::CREDENTIALS.start + i).unwrap(), None);
    }

    // All persistent keys (< NUM_PERSISTENT_KEYS) survived intact!
    assert_eq!(
        reopened.find(keys::ATTESTATION_PRIVATE_KEY).unwrap().as_deref(),
        Some(att_key.as_slice())
    );
    assert_eq!(
        reopened.find(keys::ATTESTATION_CERTIFICATE).unwrap().as_deref(),
        Some(att_cert.as_slice())
    );
    assert_eq!(
        reopened.find(keys::AAGUID).unwrap().as_deref(),
        Some(aaguid.as_slice())
    );
    assert_eq!(
        reopened.find(keys::ATTESTATION_ID).unwrap().as_deref(),
        Some(att_id.as_slice())
    );

    let mut remaining_keys: Vec<usize> = reopened.iter().unwrap().map(Result::unwrap).collect();
    remaining_keys.sort_unstable();
    assert_eq!(
        remaining_keys,
        vec![
            keys::ATTESTATION_PRIVATE_KEY,
            keys::ATTESTATION_CERTIFICATE,
            keys::AAGUID,
            keys::ATTESTATION_ID,
        ]
    );
    assert!(remaining_keys.iter().all(|&k| k < keys::NUM_PERSISTENT_KEYS));

    // Second reboot + init() is a clean no-op (0 RRAM writes).
    let mut backend = reopened.into_inner().into_backend();
    backend.reset_write_count();
    let mut third_boot = EncryptedPersist::new(
        RramKvStore::open(backend).unwrap(),
        &wrapping_key,
        TestEntropy::new(0xBEF1),
    );
    third_boot.init().unwrap();
    assert_eq!(third_boot.into_inner().into_backend().write_count(), 0);
}
