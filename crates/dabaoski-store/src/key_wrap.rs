//! Chip-bound wrapping key derivation over Dabao's Xous `keystore` AES oracle (`baosk-llj.4`).
//!
//! ## Dabao `xous-core@ce9a96e16` Keystore Behavior
//!
//! On `board-dabao`, Xous runs `services/keystore/src/platform/baosec/` which derives a
//! per-chip 256-bit `master_key` on boot via:
//! `HKDF-SHA256(salt = UUID || CP_ID, ikm = ROOT_SEED || NUISANCE_KEYS || XOR(CHAFF_KEYS), info = mode)`.
//!
//! Comparing the two `keystore` crypto opcodes on `board-dabao`:
//! - `Opcode::AesKwp` (`wrap_key`/`unwrap_key`): uses `master_key` directly and **ignores**
//!   `kwp.domain`.
//! - `Opcode::AesOracle` (`BlockEncrypt` on `Keystore::new_key(&xns, domain)`): derives a
//!   domain-separated AES-256 subkey `okm = HKDF-SHA256(None, master_key).expand(domain)` and
//!   encrypts 16-byte AES blocks under `okm`.
//!
//! **Upstream `SingleBlock` bug workaround (`xous-core@ce9a96e16`):**
//! In `services/keystore/src/platform/baosec/store.rs`, `AesBlockType::SingleBlock(b)` calls
//! `cipher.encrypt_block(&mut b.try_into().unwrap())` on a by-value temporary copy and returns
//! the unmodified plaintext `b`! By contrast, `AesBlockType::ParBlock(mut pb)` iterates
//! `for block in pb.iter_mut()` and encrypts all 16 blocks **in-place**.
//!
//! Therefore, [`derive_wrapping_key`] always invokes the 16-block parallel oracle
//! ([`AesParBlockOracle::encrypt_par_blocks`], matching `keystore::Keystore::encrypt_blocks`
//! over `[Block; 16]`) and enforces runtime sanity checks rejecting:
//! - all-zero derived keys ([`KeyDerivationError::ZeroKey`]),
//! - identity / unencrypted output ([`KeyDerivationError::IdentityOracle`]), and
//! - identical output blocks for distinct inputs ([`KeyDerivationError::DegenerateOutput`]).
//!
//! This design requires **zero extra RRAM header slots**, never persists any key material in
//! Dabao's `PartitionAccess::Open` application partition, and reproduces the exact same
//! 256-bit [`WrappingKey`] deterministically across reboots on the same chip.

use core::fmt;

use zeroize::Zeroize;

use crate::StoreError;
use crate::crypto::{KEY_LEN, WrappingKey};

/// Domain separator passed to `keystore::Keystore::new_key(&xns, KEYSTORE_DOMAIN)`.
///
/// Fed by Dabao's `keystore` server into `HKDF-SHA256(None, master_key).expand(domain)`
/// to derive an isolated AES-256 key dedicated exclusively to `dabaoski-store`.
pub const KEYSTORE_DOMAIN: &str = "baosk-store-v1";

/// AES block size in bytes (128 bits).
pub const AES_BLOCK_LEN: usize = 16;

/// Number of parallel AES blocks per `AesBlockType::ParBlock` RPC (`keystore_api::PAR_BLOCKS`).
///
/// Passing exactly 16 blocks to `keystore::Keystore::encrypt_blocks` guarantees dispatch
/// through `KeystoreEnc::proc_par_blocks` (`ParBlock`), bypassing the `SingleBlock` bug.
pub const ORACLE_PAR_BLOCKS: usize = 16;

/// Default 12-byte derivation label for `dabaoski-store`'s primary RRAM AEAD wrapping key.
pub const DEFAULT_DERIVATION_LABEL: [u8; 12] = *b"baosk-store\0";

/// Errors returned by [`derive_wrapping_key`] and [`derive_wrapping_key_for_label`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyDerivationError {
    /// Derived key was all-zeros (defends against uninitialized or mocked keystore).
    ZeroKey,
    /// Oracle returned an input block unchanged (defends against no-op / `SingleBlock` bug).
    IdentityOracle,
    /// Distinct input blocks encrypted to identical ciphertext (violates AES-256 PRP property).
    DegenerateOutput,
}

impl fmt::Display for KeyDerivationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroKey => write!(f, "derived wrapping key is all zeros"),
            Self::IdentityOracle => write!(f, "keystore AES oracle returned input unchanged"),
            Self::DegenerateOutput => {
                write!(f, "keystore AES oracle produced identical blocks for distinct inputs")
            }
        }
    }
}

impl From<KeyDerivationError> for StoreError {
    fn from(_: KeyDerivationError) -> Self {
        StoreError::AuthFailed
    }
}

/// 16-block parallel AES-256 encryption oracle backed by Dabao's Xous `keystore` server.
///
/// On Dabao (`board-dabao`), implement this over `keystore::Keystore::new_key(&xns, KEYSTORE_DOMAIN)`
/// by calling `BlockEncrypt::encrypt_blocks` on a 16-block array. On the host, unit tests supply
/// deterministic or fault-injecting mock oracles.
pub trait AesParBlockOracle {
    /// Encrypt all [`ORACLE_PAR_BLOCKS`] 16-byte blocks in-place under the chip-bound key.
    fn encrypt_par_blocks(&self, blocks: &mut [[u8; AES_BLOCK_LEN]; ORACLE_PAR_BLOCKS]);
}

/// Build the 16 pairwise-distinct domain-separated input blocks for `label`.
///
/// Block 0 (`label || b"k0\0\0"`) and Block 1 (`label || b"k1\0\0"`) form the two 128-bit
/// halves of the derived 256-bit ChaCha20-Poly1305 wrapping key; Blocks 2..16 fill the
/// 16-block parallel batch with distinct counter-tagged domain blocks.
fn build_input_blocks(label: [u8; 12]) -> [[u8; AES_BLOCK_LEN]; ORACLE_PAR_BLOCKS] {
    let mut blocks = [[0u8; AES_BLOCK_LEN]; ORACLE_PAR_BLOCKS];
    for (i, block) in blocks.iter_mut().enumerate() {
        block[..12].copy_from_slice(&label);
        block[12] = b'k';
        block[13] = if i < 10 {
            b'0' + (i as u8)
        } else {
            b'a' + ((i - 10) as u8)
        };
        block[14] = 0;
        block[15] = i as u8;
    }
    blocks
}

/// Derive the primary 256-bit chip-bound [`WrappingKey`] for `dabaoski-store` RRAM encryption.
///
/// Computes `E_K(label || "k0\0\0") || E_K(label || "k1\0\x01")` using a single 16-block
/// parallel AES-256 oracle call under [`KEYSTORE_DOMAIN`], validating that the oracle
/// genuinely transformed the inputs and did not yield an all-zero or degenerate key.
pub fn derive_wrapping_key<O: AesParBlockOracle>(
    oracle: &O,
) -> Result<WrappingKey, KeyDerivationError> {
    derive_wrapping_key_for_label(oracle, DEFAULT_DERIVATION_LABEL)
}

/// Derive a 256-bit chip-bound [`WrappingKey`] for an explicit 12-byte domain `label`.
pub fn derive_wrapping_key_for_label<O: AesParBlockOracle>(
    oracle: &O,
    label: [u8; 12],
) -> Result<WrappingKey, KeyDerivationError> {
    let inputs = build_input_blocks(label);
    let mut blocks = inputs;
    oracle.encrypt_par_blocks(&mut blocks);

    let result = validate_and_extract(&inputs, &blocks);
    blocks.zeroize();
    result
}

fn validate_and_extract(
    inputs: &[[u8; AES_BLOCK_LEN]; ORACLE_PAR_BLOCKS],
    outputs: &[[u8; AES_BLOCK_LEN]; ORACLE_PAR_BLOCKS],
) -> Result<WrappingKey, KeyDerivationError> {
    let k0 = &outputs[0];
    let k1 = &outputs[1];

    // Constant-time-friendly check for all-zero output (must precede identity check if input != 0,
    // and defends against an uninitialized/mocked keystore returning zeroes).
    let mut or_acc = 0u8;
    for &b in k0.iter().chain(k1.iter()) {
        or_acc |= b;
    }
    if or_acc == 0 {
        return Err(KeyDerivationError::ZeroKey);
    }

    // Reject identity / unencrypted blocks (directly catches xous-core's SingleBlock bug).
    if k0 == &inputs[0] || k1 == &inputs[1] {
        return Err(KeyDerivationError::IdentityOracle);
    }

    // Reject degenerate constant output across distinct plaintext blocks.
    if k0 == k1 {
        return Err(KeyDerivationError::DegenerateOutput);
    }

    let mut raw = [0u8; KEY_LEN];
    raw[..AES_BLOCK_LEN].copy_from_slice(k0);
    raw[AES_BLOCK_LEN..].copy_from_slice(k1);
    let key = WrappingKey::new(raw);
    raw.zeroize();
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EncryptedPersist, MemSlotBackend, RramKvStore};
    use dabaoski_crypto::TestEntropy;
    use chacha20poly1305::aead::inout::InOutBuf;
    use chacha20poly1305::{AeadInOut, ChaCha20Poly1305, Key, KeyInit, Nonce};
    use opensk::api::persist::{Persist, keys};
    use zeroize::ZeroizeOnDrop;

    /// Deterministic keyed host test oracle backed by ChaCha20-Poly1305 tag PRF.
    struct KeyedTestOracle {
        cipher: ChaCha20Poly1305,
    }

    impl KeyedTestOracle {
        fn new(chip_secret: [u8; 32]) -> Self {
            Self {
                cipher: ChaCha20Poly1305::new(&Key::from(chip_secret)),
            }
        }
    }

    impl AesParBlockOracle for KeyedTestOracle {
        fn encrypt_par_blocks(&self, blocks: &mut [[u8; AES_BLOCK_LEN]; ORACLE_PAR_BLOCKS]) {
            for (idx, block) in blocks.iter_mut().enumerate() {
                let mut nonce_bytes = [0u8; 12];
                nonce_bytes[0] = idx as u8;
                let nonce = Nonce::from(nonce_bytes);
                let mut scratch = *block;
                let tag = self
                    .cipher
                    .encrypt_inout_detached(&nonce, b"test-oracle-prf", InOutBuf::from(&mut scratch[..]))
                    .expect("test oracle encrypt");
                block.copy_from_slice(tag.as_slice());
            }
        }
    }

    struct ZeroOracle;
    impl AesParBlockOracle for ZeroOracle {
        fn encrypt_par_blocks(&self, blocks: &mut [[u8; AES_BLOCK_LEN]; ORACLE_PAR_BLOCKS]) {
            for block in blocks.iter_mut() {
                *block = [0u8; AES_BLOCK_LEN];
            }
        }
    }

    struct IdentityOracle;
    impl AesParBlockOracle for IdentityOracle {
        fn encrypt_par_blocks(&self, _blocks: &mut [[u8; AES_BLOCK_LEN]; ORACLE_PAR_BLOCKS]) {
            // Simulates xous-core@ce9a96e16's SingleBlock by-value bug.
        }
    }

    struct ConstantOracle;
    impl AesParBlockOracle for ConstantOracle {
        fn encrypt_par_blocks(&self, blocks: &mut [[u8; AES_BLOCK_LEN]; ORACLE_PAR_BLOCKS]) {
            for block in blocks.iter_mut() {
                *block = [0xA5; AES_BLOCK_LEN];
            }
        }
    }

    fn assert_zeroize_on_drop<T: ZeroizeOnDrop>() {}

    #[test]
    fn derivation_is_deterministic_chip_bound_and_domain_separated() {
        assert_zeroize_on_drop::<WrappingKey>();

        let chip_a = KeyedTestOracle::new([0x11; 32]);
        let chip_b = KeyedTestOracle::new([0x22; 32]);

        // Deterministic across simulated reboots on the same chip.
        let key_a1 = derive_wrapping_key(&chip_a).unwrap();
        let key_a2 = derive_wrapping_key(&chip_a).unwrap();
        assert_eq!(key_a1, key_a2);
        assert_ne!(key_a1.as_bytes(), &[0u8; 32]);
        assert_ne!(&key_a1.as_bytes()[..16], &key_a1.as_bytes()[16..]);

        // Distinct chips yield distinct wrapping keys.
        let key_b = derive_wrapping_key(&chip_b).unwrap();
        assert_ne!(key_a1, key_b);

        // Distinct labels yield distinct wrapping keys on the same chip.
        let key_alt = derive_wrapping_key_for_label(&chip_a, *b"baosk-alt00\0").unwrap();
        assert_ne!(key_a1, key_alt);

        // End-to-end compatibility with EncryptedPersist across reboot.
        let mut store = EncryptedPersist::new(
            RramKvStore::open(MemSlotBackend::new_dabao_default()).unwrap(),
            &key_a1,
            TestEntropy::new(7),
        );
        store.insert(keys::AAGUID, &[0xBA; 16]).unwrap();

        let surviving = store.into_inner().into_backend();
        let reopened = EncryptedPersist::new(
            RramKvStore::open(surviving).unwrap(),
            &derive_wrapping_key(&chip_a).unwrap(),
            TestEntropy::new(8),
        );
        assert_eq!(reopened.find(keys::AAGUID).unwrap().as_deref(), Some(&[0xBA; 16][..]));
    }

    #[test]
    fn rejects_zero_identity_and_degenerate_oracles() {
        assert_eq!(derive_wrapping_key(&ZeroOracle), Err(KeyDerivationError::ZeroKey));
        assert_eq!(
            derive_wrapping_key(&IdentityOracle),
            Err(KeyDerivationError::IdentityOracle)
        );
        assert_eq!(
            derive_wrapping_key(&ConstantOracle),
            Err(KeyDerivationError::DegenerateOutput)
        );
    }

    #[test]
    fn wrapping_key_zeroize_clears_memory() {
        let mut key = WrappingKey::new([0x5C; KEY_LEN]);
        assert_eq!(key.as_bytes(), &[0x5C; KEY_LEN]);
        key.zeroize();
        assert_eq!(key.as_bytes(), &[0u8; KEY_LEN]);
    }
}
