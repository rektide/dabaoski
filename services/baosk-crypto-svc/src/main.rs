//! `baosk-crypto-svc` — Isolated Xous cryptographic vault service for Dabao (Baochip-1x).
//!
//! Trust-boundary guarantees:
//! - Registers `_baosk crypto vault_` with `max_conns = Some(1)` so only
//!   `baosk-ctap-svc` can connect after boot.
//! - Derives its own chip-bound 256-bit wrapping key via Dabao's `keystore`
//!   parallel AES-256 oracle under domain `"baosk-crypto-v1"` (completely
//!   independent from `baosk-store-svc`'s `"baosk-store-v1"` domain).
//! - Owns all raw ES256 (P-256), ES384 (P-384), and ECDH private scalars,
//!   exporting only ChaCha20-Poly1305 AEAD-wrapped opaque handles (`60 B` / `76 B`).
//! - Executes AES-256-CBC via `xous-core`'s RISC-V **`Zkn`** hardware AES-256
//!   instructions (`aes::Aes256` with `feature = "bao1x"`).
//! - Draws hardware entropy directly from Xous OS `"_TRNG manager_"` IPC wrapped
//!   in `CheckedEntropy` (32-byte FIPS-style CRNGT).

use baosk_crypto::api::{
    AES_BLOCK_LEN, AES_KEY_LEN, CryptoOpcode, CryptoStatus, SERVER_NAME_BAOSK_CRYPTO,
};
use baosk_crypto::{BlockCipher256, CryptoVault, EntropySource, VaultWrappingKey};
#[cfg(feature = "board-dabao")]
use baosk_xous_keystore::DabaoKeystoreOracle;
#[cfg(feature = "board-dabao")]
use baosk_xous_trng::checked_dabao_trng;
use xous_ipc::Buffer;

/// Dedicated HKDF domain separator passed to Dabao's Xous `keystore` server.
///
/// Separate from `baosk-store-svc`'s `"baosk-store-v1"` so storage encryption
/// and private-key handle wrapping use independent chip-bound root subkeys.
#[cfg(feature = "board-dabao")]
const CRYPTO_KEYSTORE_DOMAIN: &str = "baosk-crypto-v1";

/// 12-byte derivation label fed into `baosk_store::derive_wrapping_key_for_label`.
#[cfg(feature = "board-dabao")]
const CRYPTO_DERIVATION_LABEL: [u8; 12] = *b"baosk-crypt\0";

/// Hardware RISC-V `Zkn` AES-256 block cipher wrapper (`xous-core/services/aes`
/// with `feature = "bao1x"`). Falls back to `aes::Aes256Soft` when built without
/// `bao1x`.
struct ZknAes256Block {
    inner: aes::Aes256,
}

impl Drop for ZknAes256Block {
    fn drop(&mut self) {
        #[cfg(feature = "bao1x")]
        self.inner.clear();
    }
}

impl BlockCipher256 for ZknAes256Block {
    fn new(key: &[u8; AES_KEY_LEN]) -> Self {
        use aes::cipher::{KeyInit, generic_array::GenericArray};
        Self {
            inner: aes::Aes256::new(GenericArray::from_slice(key)),
        }
    }

    fn encrypt_block(&self, block: &mut [u8; AES_BLOCK_LEN]) {
        use aes::cipher::{BlockEncrypt, generic_array::GenericArray};
        self.inner.encrypt_block(GenericArray::from_mut_slice(block));
    }

    fn decrypt_block(&self, block: &mut [u8; AES_BLOCK_LEN]) {
        use aes::cipher::{BlockDecrypt, generic_array::GenericArray};
        self.inner.decrypt_block(GenericArray::from_mut_slice(block));
    }
}

#[cfg(not(feature = "board-dabao"))]
fn simulation_wrapping_key() -> VaultWrappingKey {
    VaultWrappingKey::new([0xC0; 32])
}

fn serve_loop<R: EntropySource>(
    sid: xous::SID,
    mut vault: CryptoVault<ZknAes256Block, R>,
) -> ! {
    loop {
        let mut msg = xous::receive_message(sid).expect("baosk-crypto-svc receive_message failed");
        match CryptoOpcode::try_from(msg.body.id()) {
            Ok(opcode) => {
                let Some(mem) = msg.body.memory_message_mut() else {
                    log::warn!("baosk-crypto-svc: opcode {opcode:?} expected memory message");
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, CryptoStatus::InvalidArgument as usize)
                            .ok();
                    }
                    continue;
                };
                let mut buf = unsafe { Buffer::from_memory_message_mut(mem) };
                vault.dispatch_wire(opcode, buf.as_mut());
            }
            Err(unknown) => {
                log::warn!("baosk-crypto-svc: unknown opcode {unknown}");
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, CryptoStatus::InvalidArgument as usize).ok();
                }
            }
        }
    }
}

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!("baosk-crypto-svc starting (PID {})", xous::process::id());

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");

    // Cap connections at 1 so only `baosk-ctap-svc` can connect after boot.
    let sid = xns
        .register_name(SERVER_NAME_BAOSK_CRYPTO, Some(1))
        .expect("failed to register baosk-crypto-svc");

    #[cfg(feature = "board-dabao")]
    {
        let oracle = DabaoKeystoreOracle::new(&xns, CRYPTO_KEYSTORE_DOMAIN);
        let derived =
            baosk_store::key_wrap::derive_wrapping_key_for_label(&oracle, CRYPTO_DERIVATION_LABEL)
                .expect("failed to derive chip-bound crypto vault key from Dabao keystore");
        let wrapping_key = VaultWrappingKey::new(*derived.as_bytes());
        drop(derived);
        log::info!(
            "baosk-crypto-svc: derived chip-bound key-vault wrapping key (domain={CRYPTO_KEYSTORE_DOMAIN})"
        );

        let rng = checked_dabao_trng(&xns);
        let vault = CryptoVault::<ZknAes256Block, _>::new(&wrapping_key, rng);
        drop(wrapping_key);
        serve_loop(sid, vault);
    }

    #[cfg(not(feature = "board-dabao"))]
    {
        let wrapping_key = simulation_wrapping_key();
        let rng = baosk_crypto::CheckedEntropy::new(baosk_crypto::TestEntropy::new(0xBA05_C001));
        let vault = CryptoVault::<ZknAes256Block, _>::new(&wrapping_key, rng);
        drop(wrapping_key);
        serve_loop(sid, vault);
    }
}
