//! `dabaoski-pqc-svc` — Isolated Experimental FIPS 204 ML-DSA-44 / ML-DSA-65 Vault.
//!
//! Trust-boundary & safety guarantees:
//! - Quarantines large-stack / large-heap ML-DSA-44/65 (`86.5 KiB` stack frames
//!   + `~118 KiB` transient heap) in its own Xous PID and dedicated `256 KiB`
//!   worker thread stack, completely isolating `dabaoski-crypto-svc`'s classical
//!   ES256/ES384/Ed25519 keys and ComboHash MMIO.
//! - Derives its own chip-bound 256-bit wrapping key via Dabao's `keystore`
//!   under domain `"baosk-pqc-v1"` (independent from `"baosk-crypto-v1"` and
//!   `"baosk-store-v1"`).
//! - Links **zero** `p256`, `p384`, `ecdsa`, `aes`, `dabaoski-xous-sha2`, or `rkyv`.
//! - Registers `"_baosk pqc vault_"` with `max_conns = Some(1)`.

use dabaoski_crypto::pqc::{PqcOpcode, PqcVault, PqcWrappingKey, SERVER_NAME_DABAOSKI_PQC};
use zeroize::Zeroize;

#[cfg(feature = "board-dabao")]
const PQC_KEYSTORE_DOMAIN: &str = "baosk-pqc-v1";
#[cfg(feature = "board-dabao")]
const PQC_DERIVATION_LABEL: [u8; 12] = *b"baosk-pqc\0\0\0";

/// Dedicated stack size (256 KiB) for ML-DSA-65 seed expansion & hedged signing.
const PQC_WORKER_STACK_BYTES: usize = 256 * 1024;

#[cfg(not(feature = "board-dabao"))]
fn init_wrapping_key(_xns: &xous_names::XousNames) -> PqcWrappingKey {
    PqcWrappingKey::new([0xD5; 32])
}

#[cfg(feature = "board-dabao")]
fn init_wrapping_key(xns: &xous_names::XousNames) -> PqcWrappingKey {
    let oracle = dabaoski_xous_keystore::DabaoKeystoreOracle::new(xns, PQC_KEYSTORE_DOMAIN);
    let mut derived =
        dabaoski_store::key_wrap::derive_wrapping_key_for_label(&oracle, PQC_DERIVATION_LABEL)
            .expect("dabaoski-pqc-svc: failed to derive chip-bound wrapping key");
    let key = PqcWrappingKey::new(*derived.as_bytes());
    derived.zeroize();
    key
}

fn serve_loop(sid: xous::SID) -> ! {
    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");
    let wrapping_key = init_wrapping_key(&xns);

    #[cfg(feature = "board-dabao")]
    let mut vault = {
        let trng = dabaoski_xous_trng::checked_dabao_trng(&xns);
        PqcVault::new(&wrapping_key, trng)
    };

    #[cfg(not(feature = "board-dabao"))]
    let mut vault = PqcVault::new(&wrapping_key, dabaoski_crypto::TestEntropy::new(0x5051_4301));

    drop(wrapping_key);
    #[cfg(feature = "delegated-ctl")]
    {
        let mut ctl = dabao_ctl_svc::DabaoCtlClient::try_connect(&xns);
        ctl.emit_custom_scalar(0x5051, 1, 0, 0); // PQC vault ready
    }
    log::info!(
        "dabaoski-pqc-svc ready on '{}' (256 KiB stack sandbox)",
        SERVER_NAME_DABAOSKI_PQC
    );

    loop {
        let mut msg = xous::receive_message(sid).expect("dabaoski-pqc-svc receive_message failed");
        match PqcOpcode::try_from(msg.body.id()) {
            Ok(opcode) => {
                if let Some(mem) = msg.body.memory_message_mut() {
                    // SAFETY: `mem.buf` is a lent mutable 4 KiB Xous IPC page.
                    let page = unsafe {
                        core::slice::from_raw_parts_mut(mem.buf.as_mut_ptr(), mem.buf.len())
                    };
                    vault.dispatch_page(opcode, page);
                }
            }
            Err(unknown) => {
                log::warn!("dabaoski-pqc-svc: unknown opcode {unknown}");
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, usize::MAX).ok();
                }
            }
        }
    }
}

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!("dabaoski-pqc-svc starting (PID {})", xous::process::id());

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");
    let sid = xns
        .register_name(SERVER_NAME_DABAOSKI_PQC, Some(1))
        .expect("failed to register dabaoski-pqc-svc");

    // Run ML-DSA vault dispatch on a dedicated 256 KiB stack so ML-DSA-65's
    // 86.5 KiB frame peak has ample headroom without risking overflow.
    let handle = std::thread::Builder::new()
        .name(String::from("pqc-vault"))
        .stack_size(PQC_WORKER_STACK_BYTES)
        .spawn(move || serve_loop(sid))
        .expect("failed to spawn 256 KiB pqc-vault worker thread");

    let _ = handle.join();
}
