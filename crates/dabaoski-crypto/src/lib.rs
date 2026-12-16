//! Cryptography, entropy source, continuous TRNG health checks, and post-quantum
//! sizing primitives for Dabaoski.

#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(any(
    feature = "opensk-crypto",
    feature = "vault",
    feature = "ml-dsa",
    feature = "pqc-vault"
))]
extern crate alloc;

pub mod api;
#[cfg(feature = "opensk-crypto")]
pub mod opensk_impl;
pub mod pqc;
#[cfg(feature = "vault")]
pub mod vault;

pub use api::{CryptoError, CryptoOpcode, CryptoStatus, SERVER_NAME_DABAOSKI_CRYPTO};
#[cfg(all(
    feature = "std",
    feature = "opensk-crypto",
    feature = "vault",
    feature = "soft-aes"
))]
pub use opensk_impl::host_vault::{HostVaultEntropy, VaultCrypto, with_host_vault};
#[cfg(all(feature = "vault", feature = "soft-sha2"))]
pub use vault::SoftVaultHashers;
#[cfg(feature = "vault")]
pub use vault::{BlockCipher256, CryptoVault, VaultHashers, VaultWrappingKey};

use core::fmt;
use core::ptr;

/// Block size (in bytes) used by [`CheckedEntropy`] for continuous health checks.
///
/// 32 bytes (256 bits) gives a false-positive probability of $2^{-256}$ for a
/// healthy entropy source while catching stuck-zero, stuck-high, or repeating
/// hardware TRNG outputs immediately.
pub const HEALTH_BLOCK_SIZE: usize = 32;

/// Supported COSE algorithm identifiers (`iana.org/assignments/cose`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum CoseAlgorithm {
    /// ECDSA w/ SHA-256 on NIST P-256 (mandatory baseline CTAP2).
    Es256 = -7,
    /// EdDSA (Ed25519).
    EdDsa = -8,
    /// ECDSA w/ SHA-384 on NIST P-384 (enabled via upstream `google/OpenSK` `es384`, PR #850).
    Es384 = -35,
    /// Future: NIST FIPS 204 ML-DSA-44 (`draft-vitap-ml-dsa-webauthn`).
    MlDsa44 = -48,
    /// Future: NIST FIPS 204 ML-DSA-65 (`draft-vitap-ml-dsa-webauthn`).
    MlDsa65 = -49,
    /// Future: NIST FIPS 204 ML-DSA-87 (`draft-vitap-ml-dsa-webauthn`).
    MlDsa87 = -50,
}

/// Platform-independent entropy source trait.
///
/// On Dabao under Xous, this is backed by `bao1x_hal_service::trng::Trng`
/// (bypassing `getrandom 0.2` vs `rand_core 0.10` mismatches), wrapped in
/// [`CheckedEntropy`], and adapted to `opensk::api::rng::Rng` by
/// `dabaoski_env::rng::EntropyRng`.
pub trait EntropySource {
    /// Fill `dest` with cryptographically strong random bytes.
    fn fill_random(&mut self, dest: &mut [u8]);
}

/// Failure modes detected by [`CheckedEntropy`]'s continuous TRNG health test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntropyHealthError {
    /// A 32-byte block consisted entirely of `0x00` bytes.
    AllZeroBlock,
    /// A 32-byte block consisted entirely of `0xFF` bytes.
    AllOnesBlock,
    /// Two consecutive 32-byte blocks were identical (stuck or looping output).
    RepeatedBlock,
}

impl fmt::Display for EntropyHealthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AllZeroBlock => write!(f, "entropy source emitted an all-zero 32-byte block"),
            Self::AllOnesBlock => write!(f, "entropy source emitted an all-0xFF 32-byte block"),
            Self::RepeatedBlock => {
                write!(f, "entropy source emitted consecutive identical 32-byte blocks")
            }
        }
    }
}

impl core::error::Error for EntropyHealthError {}

/// Continuous health-checked wrapper around any [`EntropySource`].
///
/// Always pulls from the underlying source in [`HEALTH_BLOCK_SIZE`] (32-byte)
/// blocks, verifying each block is neither all-`0x00`, all-`0xFF`, nor equal
/// to the immediately preceding 32-byte block (FIPS 140-2/140-3 CRNGT style).
///
/// At construction, an initial 32-byte reference block is drawn, checked for
/// stuck-zero / stuck-high output, and retained only as the comparison baseline
/// (never returned to callers). Arbitrary-length fills (including 1-byte or
/// unaligned reads) are served cleanly from the checked internal buffer and
/// immediately scrubbed after consumption.
pub struct CheckedEntropy<E> {
    inner: E,
    prev_block: [u8; HEALTH_BLOCK_SIZE],
    buf: [u8; HEALTH_BLOCK_SIZE],
    pos: usize,
}

impl<E> fmt::Debug for CheckedEntropy<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CheckedEntropy")
            .field("buffered_bytes", &(HEALTH_BLOCK_SIZE - self.pos))
            .finish_non_exhaustive()
    }
}

impl<E: EntropySource> CheckedEntropy<E> {
    /// Construct a health-checked entropy wrapper, performing a startup self-test
    /// by drawing and validating an initial 32-byte baseline block.
    pub fn try_new(mut inner: E) -> Result<Self, EntropyHealthError> {
        let mut baseline = [0u8; HEALTH_BLOCK_SIZE];
        inner.fill_random(&mut baseline);
        check_not_stuck_constant(&baseline)?;
        Ok(Self {
            inner,
            prev_block: baseline,
            buf: [0u8; HEALTH_BLOCK_SIZE],
            pos: HEALTH_BLOCK_SIZE,
        })
    }

    /// Construct a health-checked entropy wrapper, panicking if the startup health
    /// check fails.
    pub fn new(inner: E) -> Self {
        Self::try_new(inner).expect("entropy source failed startup health check")
    }

    /// Borrow the underlying entropy source.
    pub const fn inner(&self) -> &E {
        &self.inner
    }

    /// Fallibly fill `dest` with health-checked random bytes.
    ///
    /// If `dest` is empty, returns `Ok(())` without pulling from the underlying source.
    pub fn try_fill_random(&mut self, dest: &mut [u8]) -> Result<(), EntropyHealthError> {
        let mut remaining = dest;
        while !remaining.is_empty() {
            if self.pos == HEALTH_BLOCK_SIZE {
                self.refill()?;
            }
            let take = (HEALTH_BLOCK_SIZE - self.pos).min(remaining.len());
            let slice = &mut self.buf[self.pos..self.pos + take];
            remaining[..take].copy_from_slice(slice);
            // Scrub consumed bytes immediately from the internal staging buffer.
            volatile_zero(slice);
            self.pos += take;
            remaining = &mut remaining[take..];
        }
        Ok(())
    }

    fn refill(&mut self) -> Result<(), EntropyHealthError> {
        let mut next = [0u8; HEALTH_BLOCK_SIZE];
        self.inner.fill_random(&mut next);
        check_not_stuck_constant(&next)?;
        if next == self.prev_block {
            volatile_zero(&mut next);
            return Err(EntropyHealthError::RepeatedBlock);
        }
        self.prev_block = next;
        self.buf = next;
        self.pos = 0;
        Ok(())
    }
}

impl<E: EntropySource> EntropySource for CheckedEntropy<E> {
    fn fill_random(&mut self, dest: &mut [u8]) {
        self.try_fill_random(dest)
            .expect("entropy source failed continuous health check");
    }
}

impl<E> Drop for CheckedEntropy<E> {
    fn drop(&mut self) {
        volatile_zero(&mut self.prev_block);
        volatile_zero(&mut self.buf);
    }
}

fn check_not_stuck_constant(block: &[u8; HEALTH_BLOCK_SIZE]) -> Result<(), EntropyHealthError> {
    if block.iter().all(|&b| b == 0x00) {
        return Err(EntropyHealthError::AllZeroBlock);
    }
    if block.iter().all(|&b| b == 0xFF) {
        return Err(EntropyHealthError::AllOnesBlock);
    }
    Ok(())
}

fn volatile_zero(buf: &mut [u8]) {
    for byte in buf.iter_mut() {
        // SAFETY: `byte` is a valid, aligned, uniquely borrowed mutable reference.
        unsafe {
            ptr::write_volatile(byte, 0);
        }
    }
}

/// Deterministic test-only entropy source for host unit tests.
///
/// NEVER use on hardware.
#[derive(Clone, Debug)]
pub struct TestEntropy {
    state: u64,
}

impl TestEntropy {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        // SplitMix64 (test-only deterministic generator).
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

impl EntropySource for TestEntropy {
    fn fill_random(&mut self, dest: &mut [u8]) {
        for chunk in dest.chunks_mut(8) {
            let word = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&word[..chunk.len()]);
        }
    }
}

/// Algorithms advertised by Dabaoski under the active feature set.
pub fn enabled_algorithms() -> &'static [CoseAlgorithm] {
    #[cfg(all(feature = "es384", feature = "ed25519"))]
    {
        &[CoseAlgorithm::Es256, CoseAlgorithm::Es384, CoseAlgorithm::EdDsa]
    }
    #[cfg(all(feature = "es384", not(feature = "ed25519")))]
    {
        &[CoseAlgorithm::Es256, CoseAlgorithm::Es384]
    }
    #[cfg(all(not(feature = "es384"), feature = "ed25519"))]
    {
        &[CoseAlgorithm::Es256, CoseAlgorithm::EdDsa]
    }
    #[cfg(all(not(feature = "es384"), not(feature = "ed25519")))]
    {
        &[CoseAlgorithm::Es256]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ConstEntropy(u8);
    impl EntropySource for ConstEntropy {
        fn fill_random(&mut self, dest: &mut [u8]) {
            dest.fill(self.0);
        }
    }

    struct SequenceEntropy {
        blocks: [[u8; HEALTH_BLOCK_SIZE]; 3],
        idx: usize,
    }
    impl EntropySource for SequenceEntropy {
        fn fill_random(&mut self, dest: &mut [u8]) {
            assert_eq!(dest.len(), HEALTH_BLOCK_SIZE);
            let block = self.blocks[self.idx.min(self.blocks.len() - 1)];
            dest.copy_from_slice(&block);
            self.idx += 1;
        }
    }

    #[test]
    fn default_features_include_es384() {
        let algs = enabled_algorithms();
        assert!(algs.contains(&CoseAlgorithm::Es256));
        assert!(algs.contains(&CoseAlgorithm::Es384));
    }

    #[test]
    fn test_entropy_produces_non_zero_bytes() {
        let mut rng = TestEntropy::new(42);
        let mut buf = [0u8; 32];
        rng.fill_random(&mut buf);
        assert_ne!(buf, [0u8; 32]);
    }

    #[test]
    fn checked_entropy_rejects_all_zero_and_all_ones_on_startup() {
        assert_eq!(
            CheckedEntropy::try_new(ConstEntropy(0x00)).unwrap_err(),
            EntropyHealthError::AllZeroBlock
        );
        assert_eq!(
            CheckedEntropy::try_new(ConstEntropy(0xFF)).unwrap_err(),
            EntropyHealthError::AllOnesBlock
        );
    }

    #[test]
    fn checked_entropy_rejects_stuck_repeated_block_on_first_read() {
        let mut checked = CheckedEntropy::try_new(ConstEntropy(0xA5)).unwrap();
        let mut out = [0u8; 1];
        assert_eq!(
            checked.try_fill_random(&mut out),
            Err(EntropyHealthError::RepeatedBlock)
        );
    }

    #[test]
    fn checked_entropy_rejects_midstream_zero_ones_and_repeat() {
        // Valid baseline, then all-zero block.
        let mut zero_mid = CheckedEntropy::try_new(SequenceEntropy {
            blocks: [[0x11; 32], [0x00; 32], [0x22; 32]],
            idx: 0,
        })
        .unwrap();
        assert_eq!(
            zero_mid.try_fill_random(&mut [0u8; 8]),
            Err(EntropyHealthError::AllZeroBlock)
        );

        // Valid baseline, then all-0xFF block.
        let mut ones_mid = CheckedEntropy::try_new(SequenceEntropy {
            blocks: [[0x11; 32], [0xFF; 32], [0x22; 32]],
            idx: 0,
        })
        .unwrap();
        assert_eq!(
            ones_mid.try_fill_random(&mut [0u8; 8]),
            Err(EntropyHealthError::AllOnesBlock)
        );

        // Valid baseline -> valid block A -> repeated block A.
        let mut repeat_mid = CheckedEntropy::try_new(SequenceEntropy {
            blocks: [[0x11; 32], [0x22; 32], [0x22; 32]],
            idx: 0,
        })
        .unwrap();
        let mut first = [0u8; 32];
        repeat_mid.try_fill_random(&mut first).unwrap();
        assert_eq!(first, [0x22; 32]);
        assert_eq!(
            repeat_mid.try_fill_random(&mut [0u8; 1]),
            Err(EntropyHealthError::RepeatedBlock)
        );
    }

    #[test]
    #[should_panic(expected = "continuous health check")]
    fn checked_entropy_panics_via_entropy_source_trait_on_repeat() {
        let mut checked = CheckedEntropy::new(ConstEntropy(0x5A));
        let mut out = [0u8; 16];
        checked.fill_random(&mut out);
    }

    #[test]
    fn checked_entropy_handles_arbitrary_and_unaligned_lengths() {
        // Pull a contiguous stream of 32-byte blocks from a reference TestEntropy
        // (matching CheckedEntropy's 32-byte block fetches) and verify arbitrary/
        // unaligned reads consume the exact byte stream with zero dropped or
        // duplicated bytes after the 32-byte startup baseline.
        let mut reference = TestEntropy::new(0xDEAD_BEEF_CAFE);
        let mut discard_baseline = [0u8; HEALTH_BLOCK_SIZE];
        reference.fill_random(&mut discard_baseline);

        // Total bytes requested below: 0 + 1 + 7 + 32 + 33 + 64 + 100 = 237 bytes (<= 8 * 32).
        let mut expected_stream = [0u8; 8 * HEALTH_BLOCK_SIZE];
        for block in expected_stream.as_chunks_mut::<HEALTH_BLOCK_SIZE>().0 {
            reference.fill_random(block);
        }

        let mut checked = CheckedEntropy::new(TestEntropy::new(0xDEAD_BEEF_CAFE));
        let mut cursor = 0usize;
        for len in [0usize, 1, 7, 32, 33, 64, 100] {
            let mut got = [0u8; 100];
            checked.fill_random(&mut got[..len]);
            assert_eq!(
                &got[..len],
                &expected_stream[cursor..cursor + len],
                "stream mismatch for fill length {len}"
            );
            cursor += len;
        }
    }
}
