//! Dabao hardware TRNG entropy bridge for `baosk` Xous services.
//!
//! Audited against `xous-core@ce9a96e16` (`bao1x-hal-service/src/trng/dabao.rs`):
//! on Dabao, `Trng` draws 256-bit seeds directly from the kernel's conditioned
//! hardware RO-TRNG (`xous::create_server_id()`) into an in-process `ChaCha8Rng`
//! reseeded every 128 draws (avoiding `_TRNG manager_` IPC overhead and any
//! dependency on `getrandom 0.2`). `fill_bytes_via_next` pulls 64-bit chunks
//! with half the reseed-check overhead of `fill_buf(&mut [u32])`.
//!
//! Because upstream `dabao::Trng` has no stuck-output check on the raw kernel
//! RO-TRNG pool, [`DabaoTrngEntropy::new`] probes two independent raw draws via
//! `xous::create_server_id()` before constructing `Trng`, and
//! [`checked_dabao_trng`] wraps the stream in [`CheckedEntropy`] so stuck,
//! all-zero, all-ones, or repeating 32-byte blocks fail loud.

use baosk_crypto::{CheckedEntropy, EntropySource};

/// Hardware TRNG entropy source backed by Dabao's `bao1x_hal_service::trng::Trng`.
pub struct DabaoTrngEntropy {
    trng: bao1x_hal_service::trng::Trng,
}

impl DabaoTrngEntropy {
    /// Perform a two-draw raw kernel RO-TRNG startup health probe and construct
    /// a Dabao hardware TRNG handle.
    ///
    /// # Panics
    /// Panics if either raw kernel TRNG probe fails, returns all-zeros or
    /// all-ones, or if both probes return identical 128-bit values, or if
    /// initializing `bao1x_hal_service::trng::Trng` fails.
    pub fn new(xns: &xous_names::XousNames) -> Self {
        let probe_a = xous::create_server_id()
            .expect("Dabao kernel TRNG startup probe A failed")
            .to_array();
        let probe_b = xous::create_server_id()
            .expect("Dabao kernel TRNG startup probe B failed")
            .to_array();
        assert!(
            probe_a != [0; 4]
                && probe_a != [u32::MAX; 4]
                && probe_b != [0; 4]
                && probe_b != [u32::MAX; 4]
                && probe_a != probe_b,
            "Dabao kernel TRNG failed startup health check"
        );

        Self {
            trng: bao1x_hal_service::trng::Trng::new(xns)
                .expect("failed to initialize Dabao TRNG"),
        }
    }
}

impl EntropySource for DabaoTrngEntropy {
    fn fill_random(&mut self, dest: &mut [u8]) {
        self.trng.fill_bytes_via_next(dest);
    }
}

/// Construct a Dabao hardware TRNG wrapped in [`CheckedEntropy`] for continuous
/// 32-byte FIPS-style repetition/constant health checking and staging-buffer
/// scrubbing.
pub fn checked_dabao_trng(xns: &xous_names::XousNames) -> CheckedEntropy<DabaoTrngEntropy> {
    CheckedEntropy::new(DabaoTrngEntropy::new(xns))
}
