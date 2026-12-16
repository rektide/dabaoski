//! Direct Xous `"_TRNG manager_"` IPC entropy bridge for Dabaoski Xous services.
//!
//! Audited against `xous-core@ce9a96e16` (`services/bao1x-hal-service/src/servers/trng.rs`
//! and `services/bao1x-hal-service/src/trng/mod.rs`):
//! - Server name: `"_TRNG manager_"` (`api::SERVER_NAME_TRNG`)
//! - Blocking scalar opcode `0` (`api::Opcode::GetTrng`) with `arg1 = 2` returns
//!   `xous::Result::Scalar2(w0, w1)` carrying two 32-bit hardware-seeded TRNG words
//!   (8 bytes per IPC call).
//!
//! By speaking directly to the base OS `"_TRNG manager_"` server instead of linking
//! `bao1x_hal_service::trng::Trng`, zero in-process `ChaCha8Rng` CSPRNG code is linked
//! into any Dabaoski service ELF.
//!
//! [`OsTrngClient::new`] additionally probes two raw kernel RO-TRNG draws via
//! `xous::create_server_id()` at startup, and [`checked_dabao_trng`] wraps the
//! stream in [`CheckedEntropy`] so any stuck, all-zero, all-`0xFF`, or repeating
//! 32-byte block fails loud.

use core::ptr;

use dabaoski_crypto::{CheckedEntropy, EntropySource};

/// Base Xous OS TRNG server name (`bao1x_hal_service::trng::api::SERVER_NAME_TRNG`).
pub const SERVER_NAME_TRNG: &str = "_TRNG manager_";

/// Blocking scalar opcode `api::Opcode::GetTrng = 0` returning `Scalar2(w0, w1)`
/// when `arg1 = 2`.
const OPCODE_GET_TRNG: usize = 0;

/// Hardware TRNG entropy client backed directly by Xous OS `"_TRNG manager_"` IPC.
#[derive(Debug)]
pub struct OsTrngClient {
    conn: xous::CID,
}

/// Compatibility alias preserving the `DabaoTrngEntropy` name for sibling services.
pub type DabaoTrngEntropy = OsTrngClient;

impl OsTrngClient {
    /// Perform a two-draw raw kernel RO-TRNG startup health probe and connect to
    /// the base Xous OS `"_TRNG manager_"` server.
    ///
    /// # Panics
    /// Panics if either raw kernel TRNG probe fails, returns all-zeros or
    /// all-ones, or if both probes return identical 128-bit values, or if
    /// connecting to `"_TRNG manager_"` fails.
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

        let conn = xns
            .request_connection_blocking(SERVER_NAME_TRNG)
            .expect("failed to connect to Xous _TRNG manager_");
        Self { conn }
    }

    fn fetch_u32_pair(&self) -> (u32, u32) {
        match xous::send_message(
            self.conn,
            xous::Message::new_blocking_scalar(OPCODE_GET_TRNG, 2, 0, 0, 0),
        ) {
            Ok(xous::Result::Scalar2(w0, w1)) => (w0 as u32, w1 as u32),
            Ok(other) => panic!("unexpected _TRNG manager_ GetTrng response: {other:?}"),
            Err(err) => panic!("_TRNG manager_ GetTrng IPC failed: {err:?}"),
        }
    }
}

impl EntropySource for OsTrngClient {
    fn fill_random(&mut self, dest: &mut [u8]) {
        let mut block = [0u8; 8];
        for chunk in dest.chunks_mut(8) {
            let (w0, w1) = self.fetch_u32_pair();
            block[0..4].copy_from_slice(&w0.to_le_bytes());
            block[4..8].copy_from_slice(&w1.to_le_bytes());
            chunk.copy_from_slice(&block[..chunk.len()]);
        }
        // Scrub staging bytes before returning.
        for byte in &mut block {
            // SAFETY: `byte` is a valid, uniquely borrowed mutable reference.
            unsafe {
                ptr::write_volatile(byte, 0);
            }
        }
    }
}

/// Construct a direct Xous `"_TRNG manager_"` entropy client wrapped in
/// [`CheckedEntropy`] for continuous 32-byte FIPS-style repetition/constant
/// health checking and staging-buffer scrubbing.
pub fn checked_dabao_trng(xns: &xous_names::XousNames) -> CheckedEntropy<OsTrngClient> {
    CheckedEntropy::new(OsTrngClient::new(xns))
}
