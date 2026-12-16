//! Xous-safe hardware SHA-2 (SHA-256, SHA-384, SHA-512) backed by the
//! Baochip-1x SCE ComboHash accelerator.
//!
//! # Architecture
//! - **Virtual memory (Xous `bao1x`)**: Maps `HW_COMBOHASH_BASE` (`0x4002_b000`,
//!   4 KiB) and SCE RAM page 0 (`HW_SEG_LKEY_MEM = 0x4002_0000`, 4 KiB, which
//!   contains both `HW_SEG_MSG_MEM` at `+0x400` and `HW_SEG_HOUT_MEM` at
//!   `+0x600`) via `xous::syscall::map_memory`.
//! - **Single-process ownership + intra-process concurrency**: Only ONE Xous
//!   process (such as `dabaoski-crypto-svc`) may map ComboHash. Within that
//!   process, all hardware access is serialized by a process-wide
//!   `std::sync::Mutex`.
//! - **Stateless per-batch context switching**: Every compression batch loads
//!   the hasher's local chaining state into `HW_SEG_HOUT_MEM` and runs with
//!   `SFR_OPT2 = 0` (`CR_OPT_IFSTART = 0`), then reads back the updated state
//!   and scrubs both `HW_SEG_MSG_MEM` and `HW_SEG_HOUT_MEM`. This allows
//!   arbitrary concurrent/interleaved hashers, `Clone`, `Reset`, `hmac::Hmac`,
//!   `hkdf::Hkdf`, and full hardware-accelerated **SHA-384** (SHA-512
//!   compression initialized with FIPS 180-4 SHA-384 IVs).
//! - **Host / Mock mode**: On non-Xous / non-`bao1x` builds, the identical
//!   [`driver::ComboHashDriver`] runs against a register-accurate
//!   [`mock::MockComboHashRegs`] simulator so NIST KATs, multi-batch chunking,
//!   HMAC/HKDF, and multi-threaded concurrency tests execute on the host.

pub mod block_api;
pub mod constants;
pub mod device;
pub mod driver;

#[cfg(any(test, not(all(target_os = "xous", feature = "bao1x"))))]
pub mod mock;

#[cfg(all(target_os = "xous", feature = "bao1x"))]
mod xous_hw;

pub use block_api::{HwSha256Core, HwSha384Core, HwSha512Core};
pub use device::{ComboHashError, init, init_and_self_test, init_constants, self_test};
pub use digest::{self, Digest};

digest::buffer_fixed!(
    /// Xous-safe hardware-accelerated SHA-256 hasher (Baochip-1x SCE ComboHash).
    pub struct HwSha256(block_api::HwSha256Core);
    oid: "2.16.840.1.101.3.4.2.1";
    impl: BaseFixedTraits AlgorithmName Default Clone HashMarker
        Reset FixedOutputReset ZeroizeOnDrop;
);

digest::buffer_fixed!(
    /// Xous-safe hardware-accelerated SHA-384 hasher (Baochip-1x SCE ComboHash).
    ///
    /// Runs ComboHash `HashFunction::Sha512` with `CR_OPT_IFSTART = 0`
    /// (`MFSM_LD_ST`) initialized with FIPS 180-4 §5.3.4 SHA-384 IVs and
    /// truncates the finalized 64-byte state to its leftmost 48 bytes.
    pub struct HwSha384(block_api::HwSha384Core);
    oid: "2.16.840.1.101.3.4.2.2";
    impl: BaseFixedTraits AlgorithmName Default Clone HashMarker
        Reset FixedOutputReset ZeroizeOnDrop;
);

digest::buffer_fixed!(
    /// Xous-safe hardware-accelerated SHA-512 hasher (Baochip-1x SCE ComboHash).
    pub struct HwSha512(block_api::HwSha512Core);
    oid: "2.16.840.1.101.3.4.2.3";
    impl: BaseFixedTraits AlgorithmName Default Clone HashMarker
        Reset FixedOutputReset ZeroizeOnDrop;
);

impl HwSha256 {
    /// One-shot SHA-256 returning a `[u8; 32]` array (ergonomic for
    /// `opensk::api::crypto::sha256::Sha256::digest`).
    #[inline]
    pub fn digest_array(data: &[u8]) -> [u8; 32] {
        let mut out = [0u8; 32];
        Self::digest_into(data, &mut out);
        out
    }

    /// One-shot SHA-256 writing directly into `output` (ergonomic for
    /// `opensk::api::crypto::sha256::Sha256::digest_mut`).
    #[inline]
    pub fn digest_into(data: &[u8], output: &mut [u8; 32]) {
        let mut hasher = Self::default();
        digest::Update::update(&mut hasher, data);
        hasher.finalize_into_array(output);
    }

    /// Finalize this streaming hasher directly into `output` (ergonomic for
    /// `opensk::api::crypto::sha256::Sha256::finalize`).
    #[inline]
    pub fn finalize_into_array(self, output: &mut [u8; 32]) {
        digest::FixedOutput::finalize_into(self, output.into());
    }
}

impl HwSha384 {
    /// One-shot SHA-384 returning a `[u8; 48]` array (useful for ES384 / NIST P-384).
    #[inline]
    pub fn digest_array(data: &[u8]) -> [u8; 48] {
        let mut out = [0u8; 48];
        Self::digest_into(data, &mut out);
        out
    }

    /// One-shot SHA-384 writing directly into `output`.
    #[inline]
    pub fn digest_into(data: &[u8], output: &mut [u8; 48]) {
        let mut hasher = Self::default();
        digest::Update::update(&mut hasher, data);
        hasher.finalize_into_array(output);
    }

    /// Finalize this streaming hasher directly into `output`.
    #[inline]
    pub fn finalize_into_array(self, output: &mut [u8; 48]) {
        digest::FixedOutput::finalize_into(self, output.into());
    }
}

impl HwSha512 {
    /// One-shot SHA-512 returning a `[u8; 64]` array.
    #[inline]
    pub fn digest_array(data: &[u8]) -> [u8; 64] {
        let mut out = [0u8; 64];
        Self::digest_into(data, &mut out);
        out
    }

    /// One-shot SHA-512 writing directly into `output`.
    #[inline]
    pub fn digest_into(data: &[u8], output: &mut [u8; 64]) {
        let mut hasher = Self::default();
        digest::Update::update(&mut hasher, data);
        hasher.finalize_into_array(output);
    }

    /// Finalize this streaming hasher directly into `output`.
    #[inline]
    pub fn finalize_into_array(self, output: &mut [u8; 64]) {
        digest::FixedOutput::finalize_into(self, output.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{
        INIT_CONSTANTS_WORD_LEN, SHA256_BLOCK_LEN, SHA256_IV_BE, SHA512_BLOCK_LEN, SHA512_IV_BE,
    };
    use crate::driver::ComboHashDriver;
    use crate::mock::MockComboHashRegs;
    use hkdf::Hkdf;
    use hmac::{Hmac, KeyInit, Mac};

    fn hex_decode<const N: usize>(s: &str) -> [u8; N] {
        let bytes = s.as_bytes();
        assert_eq!(bytes.len(), N * 2, "hex length mismatch");
        let mut out = [0u8; N];
        for (dst, pair) in out.iter_mut().zip(bytes.as_chunks::<2>().0.iter()) {
            let hi = hex_nibble(pair[0]);
            let lo = hex_nibble(pair[1]);
            *dst = (hi << 4) | lo;
        }
        out
    }

    fn hex_nibble(b: u8) -> u8 {
        match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            b'A'..=b'F' => b - b'A' + 10,
            _ => panic!("invalid hex byte: {b}"),
        }
    }

    #[test]
    fn startup_init_and_self_test_passes() {
        init_and_self_test().expect("ComboHash init_and_self_test must pass");
    }

    #[test]
    fn nist_fips_180_4_sha256_kats() {
        // Empty string
        assert_eq!(
            HwSha256::digest_array(b""),
            hex_decode::<32>("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );

        // "abc"
        assert_eq!(
            HwSha256::digest_array(b"abc"),
            hex_decode::<32>("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );

        // 448-bit (56-byte) two-block boundary vector
        assert_eq!(
            HwSha256::digest_array(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            hex_decode::<32>("248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1")
        );

        // 896-bit (112-byte) multi-block vector
        assert_eq!(
            HwSha256::digest_array(
                b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmno\
                  ijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"
            ),
            hex_decode::<32>("cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1")
        );

        // 1,000,000 × 'a' (NIST FIPS 180-4 long-message KAT, >15,625 SHA-256 blocks)
        let chunk = [b'a'; 1000];
        let mut h = HwSha256::new();
        for _ in 0..1000 {
            h.update(chunk);
        }
        let mut out = [0u8; 32];
        h.finalize_into_array(&mut out);
        assert_eq!(
            out,
            hex_decode::<32>("cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0")
        );
    }

    #[test]
    fn nist_fips_180_4_sha384_kats() {
        // Empty string
        assert_eq!(
            HwSha384::digest_array(b""),
            hex_decode::<48>(
                "38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da\
                 274edebfe76f65fbd51ad2f14898b95b"
            )
        );

        // "abc"
        assert_eq!(
            HwSha384::digest_array(b"abc"),
            hex_decode::<48>(
                "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed\
                 8086072ba1e7cc2358baeca134c825a7"
            )
        );

        // 896-bit (112-byte) two-block boundary vector
        assert_eq!(
            HwSha384::digest_array(
                b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmno\
                  ijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"
            ),
            hex_decode::<48>(
                "09330c33f71147e83d192fc782cd1b4753111b173b3b05d22fa08086e3b0f712\
                 fcc7c71a557e2db966c3e9fa91746039"
            )
        );

        // 1,000,000 × 'a' (NIST FIPS 180-4 long-message KAT)
        let chunk = [b'a'; 1000];
        let mut h = HwSha384::new();
        for _ in 0..1000 {
            h.update(chunk);
        }
        let mut out = [0u8; 48];
        h.finalize_into_array(&mut out);
        assert_eq!(
            out,
            hex_decode::<48>(
                "9d0e1809716474cb086e834e310a4a1ced149e9c00f248527972cec5704c2a5b\
                 07b8b3dc38ecc4ebae97ddd87f3d8985"
            )
        );
    }

    #[test]
    fn nist_fips_180_4_sha512_kats() {
        // Empty string
        assert_eq!(
            HwSha512::digest_array(b""),
            hex_decode::<64>(
                "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce\
                 47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"
            )
        );

        // "abc"
        assert_eq!(
            HwSha512::digest_array(b"abc"),
            hex_decode::<64>(
                "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
                 2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
            )
        );

        // 896-bit (112-byte) two-block boundary vector
        assert_eq!(
            HwSha512::digest_array(
                b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmno\
                  ijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"
            ),
            hex_decode::<64>(
                "8e959b75dae313da8cf4f72814fc143f8f7779c6eb9f7fa17299aeadb6889018\
                 501d289e4900f7e4331b99dec4b5433ac7d329eeb6dd26545e96e55b874be909"
            )
        );

        // Exact boot0/src/platform/bao1x/bao1x.rs KAT vector
        assert_eq!(
            HwSha512::digest_array(b"0NlY  TH3   50Urce   c@n 5et You fr3e"),
            hex_decode::<64>(
                "00000007a8d4c9f11f6ad8a8d71aa73a53c7ac392098f7a731b159d50586d7d0\
                 8e5174218dbb2eaa7c9599165e6746e199410b9a86e74840052afa23e4976189"
            )
        );

        // 1,000,000 × 'a' (NIST FIPS 180-4 long-message KAT)
        let chunk = [b'a'; 1000];
        let mut h = HwSha512::new();
        for _ in 0..1000 {
            h.update(chunk);
        }
        let mut out = [0u8; 64];
        h.finalize_into_array(&mut out);
        assert_eq!(
            out,
            hex_decode::<64>(
                "e718483d0ce769644e2e42c7bc15b4638e1f98b13b2044285632a803afa973eb\
                 de0ff244877ea60a4cb0432ce577c31beb009c5c2c49aa2e4eadb217ad8cc09b"
            )
        );
    }

    #[test]
    fn chunked_streaming_across_all_block_and_batch_boundaries() {
        let payload: Vec<u8> = (0..1300u32).map(|i| (i.wrapping_mul(37) ^ 0xA5) as u8).collect();
        let ref256 = HwSha256::digest_array(&payload);
        let ref384 = HwSha384::digest_array(&payload);
        let ref512 = HwSha512::digest_array(&payload);

        for step in [1usize, 3, 7, 55, 56, 63, 64, 65, 111, 112, 127, 128, 129, 511, 512, 513] {
            let mut h256 = HwSha256::new();
            let mut h384 = HwSha384::new();
            let mut h512 = HwSha512::new();
            for chunk in payload.chunks(step) {
                h256.update(chunk);
                h384.update(chunk);
                h512.update(chunk);
            }
            assert_eq!(h256.finalize().as_slice(), ref256, "SHA-256 mismatch at step {step}");
            assert_eq!(h384.finalize().as_slice(), ref384, "SHA-384 mismatch at step {step}");
            assert_eq!(h512.finalize().as_slice(), ref512, "SHA-512 mismatch at step {step}");
        }
    }

    #[test]
    fn interleaved_hashers_clone_and_reset_do_not_clobber() {
        let msg_a = b"interleaved message alpha -- crosses multiple 64-byte and 128-byte blocks when repeated! ".repeat(10);
        let msg_b = b"interleaved message beta  -- completely independent digest stream! ".repeat(12);

        let expected_a_256 = HwSha256::digest_array(&msg_a);
        let expected_b_256 = HwSha256::digest_array(&msg_b);
        let expected_a_384 = HwSha384::digest_array(&msg_a);
        let expected_b_512 = HwSha512::digest_array(&msg_b);

        let mut ha_256 = HwSha256::new();
        let mut hb_256 = HwSha256::new();
        let mut ha_384 = HwSha384::new();
        let mut hb_512 = HwSha512::new();

        // Interleave updates across all four live hashers on the single ComboHash engine.
        let split_a = msg_a.len() / 2;
        let split_b = msg_b.len() / 2;

        ha_256.update(&msg_a[..split_a]);
        hb_256.update(&msg_b[..split_b]);
        ha_384.update(&msg_a[..split_a]);
        hb_512.update(&msg_b[..split_b]);

        // Clone mid-stream and diverge one copy!
        let mut ha_256_clone = ha_256.clone();
        ha_256_clone.update(b"extra suffix");

        ha_256.update(&msg_a[split_a..]);
        hb_256.update(&msg_b[split_b..]);
        ha_384.update(&msg_a[split_a..]);
        hb_512.update(&msg_b[split_b..]);

        assert_eq!(ha_256.finalize_reset().as_slice(), expected_a_256);
        assert_eq!(hb_256.finalize().as_slice(), expected_b_256);
        assert_eq!(ha_384.finalize().as_slice(), expected_a_384);
        assert_eq!(hb_512.finalize().as_slice(), expected_b_512);

        // Verify cloned mid-stream diverged cleanly.
        let mut expected_clone_input = msg_a[..split_a].to_vec();
        expected_clone_input.extend_from_slice(b"extra suffix");
        assert_eq!(
            ha_256_clone.finalize().as_slice(),
            HwSha256::digest_array(&expected_clone_input)
        );

        // Verify `finalize_reset()` left `ha_256` cleanly reset to SHA-256 IV.
        ha_256.update(b"abc");
        assert_eq!(ha_256.finalize().as_slice(), HwSha256::digest_array(b"abc"));
    }

    #[test]
    fn multithreaded_concurrent_hashers_serialize_cleanly() {
        let handles: Vec<_> = (0..8u8)
            .map(|tid| {
                std::thread::spawn(move || {
                    let data: Vec<u8> = (0..1024usize)
                        .map(|i| tid.wrapping_mul(17).wrapping_add(i as u8))
                        .collect();
                    let exp256 = HwSha256::digest_array(&data);
                    let exp384 = HwSha384::digest_array(&data);
                    let exp512 = HwSha512::digest_array(&data);

                    for _ in 0..16 {
                        let mut h256 = HwSha256::new();
                        let mut h384 = HwSha384::new();
                        let mut h512 = HwSha512::new();
                        for chunk in data.chunks(73) {
                            h256.update(chunk);
                            h384.update(chunk);
                            h512.update(chunk);
                        }
                        assert_eq!(h256.finalize().as_slice(), exp256);
                        assert_eq!(h384.finalize().as_slice(), exp384);
                        assert_eq!(h512.finalize().as_slice(), exp512);
                    }
                })
            })
            .collect();

        for handle in handles {
            handle.join().expect("worker thread panicked");
        }
    }

    #[test]
    fn rfc4231_hmac_and_rfc5869_hkdf_compatibility() {
        // RFC 4231 Test Case 1: key = 0x0b * 20, data = "Hi There"
        let key = [0x0bu8; 20];
        let data = b"Hi There";

        let mut mac256 = Hmac::<HwSha256>::new_from_slice(&key).unwrap();
        mac256.update(data);
        assert_eq!(
            mac256.finalize().into_bytes().as_slice(),
            hex_decode::<32>("b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7")
        );

        let mut mac384 = Hmac::<HwSha384>::new_from_slice(&key).unwrap();
        mac384.update(data);
        assert_eq!(
            mac384.finalize().into_bytes().as_slice(),
            hex_decode::<48>(
                "afd03944d84895626b0825f4ab46907f15f9dadbe4101ec682aa034c7cebc59c\
                 faea9ea9076ede7f4af152e8b2fa9cb6"
            )
        );

        let mut mac512 = Hmac::<HwSha512>::new_from_slice(&key).unwrap();
        mac512.update(data);
        assert_eq!(
            mac512.finalize().into_bytes().as_slice(),
            hex_decode::<64>(
                "87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cde\
                 daa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854"
            )
        );

        // RFC 5869 Test Case 1 (HKDF-SHA256)
        let ikm = hex_decode::<22>("0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b");
        let salt = hex_decode::<13>("000102030405060708090a0b0c");
        let info = hex_decode::<10>("f0f1f2f3f4f5f6f7f8f9");
        let expected_okm = hex_decode::<42>(
            "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf\
             34007208d5b887185865",
        );

        let hk = Hkdf::<HwSha256>::new(Some(&salt), &ikm);
        let mut okm = [0u8; 42];
        hk.expand(&info, &mut okm).unwrap();
        assert_eq!(okm, expected_okm);
    }

    #[test]
    fn driver_batching_and_sram_scrubbing_verified() {
        let mut drv = ComboHashDriver::new(MockComboHashRegs::new());

        // 9 SHA-256 blocks = 576 B -> must split into 2 hardware batches (8 + 1).
        let mut s256 = SHA256_IV_BE;
        let blocks256 = [[0x5Au8; SHA256_BLOCK_LEN]; 9];
        drv.compress256(&mut s256, &blocks256);
        assert_eq!(drv.regs().stats().sha256_batches, 2);
        assert_eq!(drv.regs().stats().sha256_blocks, 9);
        assert!(
            drv.regs().seg_msg().iter().all(|&b| b == 0),
            "HW_SEG_MSG_MEM must be scrubbed to zero after compress256"
        );
        assert!(
            drv.regs().seg_hout().iter().all(|&b| b == 0),
            "HW_SEG_HOUT_MEM must be scrubbed to zero after compress256"
        );

        // 5 SHA-512 blocks = 640 B -> must split into 2 hardware batches (4 + 1).
        let mut s512 = SHA512_IV_BE;
        let blocks512 = [[0xA5u8; SHA512_BLOCK_LEN]; 5];
        drv.compress512(&mut s512, &blocks512);
        assert_eq!(drv.regs().stats().sha512_batches, 2);
        assert_eq!(drv.regs().stats().sha512_blocks, 5);
        assert!(
            drv.regs().seg_msg().iter().all(|&b| b == 0),
            "HW_SEG_MSG_MEM must be scrubbed to zero after compress512"
        );
        assert!(
            drv.regs().seg_hout().iter().all(|&b| b == 0),
            "HW_SEG_HOUT_MEM must be scrubbed to zero after compress512"
        );

        // Verify init_constants path runs cleanly.
        let words = [0x1234_5678u32; INIT_CONSTANTS_WORD_LEN];
        drv.init_constants(&words);
        assert_eq!(drv.regs().stats().init_calls, 1);
        assert!(drv.regs().constants_loaded());
    }

    #[cfg(feature = "oid")]
    #[test]
    fn associated_oids_match_nist_sha2() {
        use digest::const_oid::AssociatedOid;
        assert_eq!(HwSha256::OID.to_string(), "2.16.840.1.101.3.4.2.1");
        assert_eq!(HwSha384::OID.to_string(), "2.16.840.1.101.3.4.2.2");
        assert_eq!(HwSha512::OID.to_string(), "2.16.840.1.101.3.4.2.3");
    }
}
