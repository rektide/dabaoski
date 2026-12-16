//! Adapter from [`dabaoski_crypto::EntropySource`] to [`opensk::api::rng::Rng`].

use dabaoski_crypto::EntropySource;
use opensk::api::rng::rand_core::{Infallible, TryCryptoRng, TryRng};

/// Wraps any [`dabaoski_crypto::EntropySource`] (such as
/// [`dabaoski_crypto::CheckedEntropy`]) to implement [`opensk::api::rng::Rng`]
/// (via `rand_core 0.10`'s [`TryRng`] and [`TryCryptoRng`] traits).
///
/// On Dabao, `R` is backed by `bao1x_hal_service::trng::Trng` wrapped in
/// [`dabaoski_crypto::CheckedEntropy`], avoiding any `getrandom` version mismatch
/// between Xous (`getrandom 0.2`) and OpenSK (`rand_core 0.10`).
#[derive(Debug)]
pub struct EntropyRng<R> {
    inner: R,
}

impl<R> EntropyRng<R> {
    pub const fn new(inner: R) -> Self {
        Self { inner }
    }

    pub const fn inner(&self) -> &R {
        &self.inner
    }

    pub fn inner_mut(&mut self) -> &mut R {
        &mut self.inner
    }

    pub fn into_inner(self) -> R {
        self.inner
    }
}

impl<R: EntropySource> TryRng for EntropyRng<R> {
    type Error = Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        let mut buf = [0u8; 4];
        self.inner.fill_random(&mut buf);
        Ok(u32::from_le_bytes(buf))
    }

    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        let mut buf = [0u8; 8];
        self.inner.fill_random(&mut buf);
        Ok(u64::from_le_bytes(buf))
    }

    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
        self.inner.fill_random(dst);
        Ok(())
    }
}

impl<R: EntropySource> TryCryptoRng for EntropyRng<R> {}

impl<R: EntropySource> opensk::api::rng::Rng for EntropyRng<R> {}

#[cfg(test)]
mod tests {
    use super::*;
    use dabaoski_crypto::{CheckedEntropy, TestEntropy};
    use opensk::api::rng::Rng as OpenSkRng;
    use opensk::api::rng::rand_core::Rng as CoreRng;

    #[test]
    fn entropy_rng_satisfies_opensk_rng() {
        let mut rng = EntropyRng::new(TestEntropy::new(0xBA05_CAFE));
        let a = rng.gen_uniform_u8x32();
        let b = rng.gen_uniform_u8x32();
        assert_ne!(a, [0u8; 32]);
        assert_ne!(a, b);
        assert_ne!(rng.next_u64(), rng.next_u64());
    }

    #[test]
    fn entropy_rng_composes_with_checked_entropy() {
        let checked = CheckedEntropy::new(TestEntropy::new(0xBA05_1234));
        let mut rng = EntropyRng::new(checked);
        let a = rng.gen_uniform_u8x32();
        let b = rng.gen_uniform_u8x32();
        assert_ne!(a, b);
        assert_ne!(rng.next_u32(), rng.next_u32());
        assert_ne!(rng.next_u64(), rng.next_u64());

        for len in [0usize, 1, 7, 32, 33, 48, 64, 100] {
            let mut buf = [0u8; 100];
            rng.fill_bytes(&mut buf[..len]);
            if len >= 8 {
                assert_ne!(&buf[..len], &[0u8; 100][..len]);
            }
        }
    }
}
