//! `dabaoski-crypto-svc` — Isolated Xous cryptographic vault service for Dabao (Baochip-1x).
//!
//! Trust-boundary guarantees:
//! - Registers `_baosk crypto vault_` with `max_conns = Some(1)` so only
//!   `dabaoski-ctap-svc` can connect after boot.
//! - Derives its own chip-bound 256-bit wrapping key via Dabao's `keystore`
//!   parallel AES-256 oracle under domain `"baosk-crypto-v1"` (completely
//!   independent from `dabaoski-store-svc`'s `"baosk-store-v1"` domain).
//! - Owns all raw ES256 (P-256), ES384 (P-384), and ECDH private scalars,
//!   exporting only ChaCha20-Poly1305 AEAD-wrapped opaque handles (`60 B` / `76 B`).
//! - Executes AES-256-CBC via `xous-core`'s RISC-V **`Zkn`** hardware AES-256
//!   instructions (`aes::Aes256` with `feature = "bao1x"`).
//! - Defaults on `board-dabao` to Baochip-1x's SCE ComboHash hardware SHA-256 /
//!   SHA-384 engine (`dabaoski-xous-sha2`, single-process MMIO owner) for ES256 and
//!   ES384 message hashing + RFC 6979 nonce generation, with startup NIST KAT
//!   self-test; opt-in `--features software-sha2` swaps back to software `sha2 0.11`.
//! - Draws hardware entropy directly from Xous OS `"_TRNG manager_"` IPC wrapped
//!   in `CheckedEntropy` (32-byte FIPS-style CRNGT).

use dabaoski_crypto::api::{
    AES_BLOCK_LEN, AES_KEY_LEN, CryptoOpcode, CryptoStatus, SERVER_NAME_DABAOSKI_CRYPTO,
};
use dabaoski_crypto::{BlockCipher256, CryptoVault, EntropySource, VaultHashers, VaultWrappingKey};
#[cfg(feature = "board-dabao")]
use dabaoski_xous_keystore::DabaoKeystoreOracle;
#[cfg(feature = "board-dabao")]
use dabaoski_xous_trng::checked_dabao_trng;

/// Dedicated HKDF domain separator passed to Dabao's Xous `keystore` server.
///
/// Separate from `dabaoski-store-svc`'s `"baosk-store-v1"` so storage encryption
/// and private-key handle wrapping use independent chip-bound root subkeys.
#[cfg(feature = "board-dabao")]
const CRYPTO_KEYSTORE_DOMAIN: &str = "baosk-crypto-v1";

/// 12-byte derivation label fed into `dabaoski_store::derive_wrapping_key_for_label`.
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

/// Baochip-1x SCE ComboHash hardware SHA-256 / SHA-384 backend (`dabaoski-xous-sha2`).
///
/// Active by default on `board-dabao` (`dabaoski-crypto-svc` is the sole Xous
/// process mapping ComboHash MMIO `0x4002_b000` + SCE RAM `0x4002_0000`).
#[cfg(all(feature = "board-dabao", not(feature = "software-sha2")))]
struct ComboHashVaultHashers;

#[cfg(all(feature = "board-dabao", not(feature = "software-sha2")))]
impl VaultHashers for ComboHashVaultHashers {
    type Sha256 = dabaoski_xous_sha2::HwSha256;
    type Sha384 = dabaoski_xous_sha2::HwSha384;
}

#[cfg(all(feature = "board-dabao", not(feature = "software-sha2")))]
type ActiveVaultHashers = ComboHashVaultHashers;

#[cfg(any(not(feature = "board-dabao"), feature = "software-sha2"))]
type ActiveVaultHashers = dabaoski_crypto::SoftVaultHashers;

// Keep `dabaoski-xous-sha2` marked used for Cargo's `unused_dependencies` lint when
// `board-dabao` is combined with the opt-in `software-sha2` fallback (emits zero symbols).
#[cfg(all(feature = "board-dabao", feature = "software-sha2"))]
use dabaoski_xous_sha2 as _;

#[cfg(not(feature = "board-dabao"))]
fn simulation_wrapping_key() -> VaultWrappingKey {
    VaultWrappingKey::new([0xC0; 32])
}

fn serve_loop<R: EntropySource, H: VaultHashers>(
    sid: xous::SID,
    mut vault: CryptoVault<ZknAes256Block, R, H>,
) -> ! {
    loop {
        let mut msg = xous::receive_message(sid).expect("dabaoski-crypto-svc receive_message failed");
        match CryptoOpcode::try_from(msg.body.id()) {
            Ok(opcode) => {
                let Some(mem) = msg.body.memory_message_mut() else {
                    log::warn!("dabaoski-crypto-svc: opcode {opcode:?} expected memory message");
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, CryptoStatus::InvalidArgument as usize)
                            .ok();
                    }
                    continue;
                };
                let valid_len = mem
                    .valid
                    .map(|v| v.get())
                    .unwrap_or(mem.buf.len())
                    .min(mem.buf.len());
                // SAFETY: `mem.buf` is a valid mutable borrow mapped into this server's address space.
                let slice = unsafe { &mut mem.buf.as_slice_mut::<u8>()[..valid_len] };
                vault.dispatch_wire(opcode, slice);
            }
            Err(unknown) => {
                log::warn!("dabaoski-crypto-svc: unknown opcode {unknown}");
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
    log::info!("dabaoski-crypto-svc starting (PID {})", xous::process::id());

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");

    // Cap connections at 1 so only `dabaoski-ctap-svc` can connect after boot.
    let sid = xns
        .register_name(SERVER_NAME_DABAOSKI_CRYPTO, Some(1))
        .expect("failed to register dabaoski-crypto-svc");

    #[cfg(feature = "board-dabao")]
    {
        #[cfg(not(feature = "software-sha2"))]
        {
            dabaoski_xous_sha2::init_and_self_test().expect("ComboHash SHA-2 self-test failed");
            log::info!("dabaoski-crypto-svc: SCE ComboHash hardware SHA-256/384/512 self-test OK");
        }
        #[cfg(feature = "software-sha2")]
        {
            log::info!("dabaoski-crypto-svc: using opt-in software SHA-2 (sha2 0.11)");
        }

        let oracle = DabaoKeystoreOracle::new(&xns, CRYPTO_KEYSTORE_DOMAIN);
        let derived =
            dabaoski_store::key_wrap::derive_wrapping_key_for_label(&oracle, CRYPTO_DERIVATION_LABEL)
                .expect("failed to derive chip-bound crypto vault key from Dabao keystore");
        let wrapping_key = VaultWrappingKey::new(*derived.as_bytes());
        drop(derived);
        log::info!(
            "dabaoski-crypto-svc: derived chip-bound key-vault wrapping key (domain={CRYPTO_KEYSTORE_DOMAIN})"
        );
        #[cfg(feature = "ml-dsa")]
        log::info!("dabaoski-crypto-svc: opt-in FIPS 204 ML-DSA-44/65 seed-handle vault enabled");
        #[cfg(feature = "ed25519")]
        log::info!("dabaoski-crypto-svc: opt-in Ed25519 (COSE -8) seed-handle vault enabled");

        let rng = checked_dabao_trng(&xns);
        let vault = CryptoVault::<ZknAes256Block, _, ActiveVaultHashers>::new(&wrapping_key, rng);
        drop(wrapping_key);
        serve_loop(sid, vault);
    }

    #[cfg(not(feature = "board-dabao"))]
    {
        let wrapping_key = simulation_wrapping_key();
        let rng = dabaoski_crypto::CheckedEntropy::new(dabaoski_crypto::TestEntropy::new(0xBA05_C001));
        let vault = CryptoVault::<ZknAes256Block, _, ActiveVaultHashers>::new(&wrapping_key, rng);
        drop(wrapping_key);
        serve_loop(sid, vault);
    }
}
