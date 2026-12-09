//! Block-level `digest 0.11` cores for Baochip-1x hardware SHA-256, SHA-384, and SHA-512.
//!
//! Each core stores its own big-endian chaining state (`32` bytes for SHA-256,
//! `64` bytes for SHA-384/SHA-512) and block counter locally, acquiring the
//! process-wide ComboHash mutex ONLY for the duration of each block-compression
//! batch. As a result, arbitrary numbers of hashers may coexist, be updated in
//! interleaved order, cloned, reset, or wrapped in `hmac::Hmac` / `hkdf::Hkdf`
//! without clobbering each other's state.

use core::fmt;

use digest::{
    HashMarker, Output,
    array::Array,
    block_api::{
        AlgorithmName, Block, BlockSizeUser, Buffer, BufferKindUser, Eager, FixedOutputCore,
        OutputSizeUser, Reset, UpdateCore,
    },
    typenum::{U32, U48, U64, U128, Unsigned},
};

use crate::constants::{
    SHA256_IV_BE, SHA256_STATE_LEN, SHA384_DIGEST_LEN, SHA384_IV_BE, SHA512_IV_BE,
    SHA512_STATE_LEN,
};
use crate::device::{compress256, compress512};
use crate::driver::volatile_zero;

/// Block-level hardware-accelerated SHA-256 core.
#[derive(Clone)]
pub struct HwSha256Core {
    state: [u8; SHA256_STATE_LEN],
    block_len: u64,
}

impl Default for HwSha256Core {
    #[inline]
    fn default() -> Self {
        Self {
            state: SHA256_IV_BE,
            block_len: 0,
        }
    }
}

impl HashMarker for HwSha256Core {}

impl BlockSizeUser for HwSha256Core {
    type BlockSize = U64;
}

impl BufferKindUser for HwSha256Core {
    type BufferKind = Eager;
}

impl OutputSizeUser for HwSha256Core {
    type OutputSize = U32;
}

impl UpdateCore for HwSha256Core {
    #[inline]
    fn update_blocks(&mut self, blocks: &[Block<Self>]) {
        self.block_len = self.block_len.wrapping_add(blocks.len() as u64);
        let blocks = Array::cast_slice_to_core(blocks);
        compress256(&mut self.state, blocks);
    }
}

impl FixedOutputCore for HwSha256Core {
    #[inline]
    fn finalize_fixed_core(&mut self, buffer: &mut Buffer<Self>, out: &mut Output<Self>) {
        let bs = Self::BlockSize::U64;
        let bit_len = 8u64.wrapping_mul(buffer.get_pos() as u64 + bs.wrapping_mul(self.block_len));
        let state = &mut self.state;
        buffer.len64_padding_be(bit_len, |b| compress256(state, &[b.0]));
        out.copy_from_slice(&self.state);
    }
}

impl Reset for HwSha256Core {
    #[inline]
    fn reset(&mut self) {
        self.state = SHA256_IV_BE;
        self.block_len = 0;
    }
}

impl AlgorithmName for HwSha256Core {
    #[inline]
    fn write_alg_name(f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HwSha256")
    }
}

impl fmt::Debug for HwSha256Core {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HwSha256Core { ... }")
    }
}

impl Drop for HwSha256Core {
    fn drop(&mut self) {
        volatile_zero(&mut self.state);
        // SAFETY: `self.block_len` is a valid, aligned, uniquely borrowed field.
        unsafe {
            core::ptr::write_volatile(&mut self.block_len, 0);
        }
    }
}

#[cfg(feature = "zeroize")]
impl digest::zeroize::ZeroizeOnDrop for HwSha256Core {}

/// Block-level hardware-accelerated SHA-384 core.
///
/// Executes Baochip-1x ComboHash's `HashFunction::Sha512` compression function
/// initialized with FIPS 180-4 §5.3.4 SHA-384 IVs via `IFSTART = 0` (`MFSM_LD_ST`)
/// and truncates the finalized 64-byte state to its leftmost 48 bytes.
#[derive(Clone)]
pub struct HwSha384Core {
    state: [u8; SHA512_STATE_LEN],
    block_len: u128,
}

impl Default for HwSha384Core {
    #[inline]
    fn default() -> Self {
        Self {
            state: SHA384_IV_BE,
            block_len: 0,
        }
    }
}

impl HashMarker for HwSha384Core {}

impl BlockSizeUser for HwSha384Core {
    type BlockSize = U128;
}

impl BufferKindUser for HwSha384Core {
    type BufferKind = Eager;
}

impl OutputSizeUser for HwSha384Core {
    type OutputSize = U48;
}

impl UpdateCore for HwSha384Core {
    #[inline]
    fn update_blocks(&mut self, blocks: &[Block<Self>]) {
        self.block_len = self.block_len.wrapping_add(blocks.len() as u128);
        let blocks = Array::cast_slice_to_core(blocks);
        compress512(&mut self.state, blocks);
    }
}

impl FixedOutputCore for HwSha384Core {
    #[inline]
    fn finalize_fixed_core(&mut self, buffer: &mut Buffer<Self>, out: &mut Output<Self>) {
        let bs = Self::BlockSize::U64 as u128;
        let bit_len = 8u128.wrapping_mul(buffer.get_pos() as u128 + bs.wrapping_mul(self.block_len));
        let state = &mut self.state;
        buffer.len128_padding_be(bit_len, |b| compress512(state, &[b.0]));
        out.copy_from_slice(&self.state[..SHA384_DIGEST_LEN]);
    }
}

impl Reset for HwSha384Core {
    #[inline]
    fn reset(&mut self) {
        self.state = SHA384_IV_BE;
        self.block_len = 0;
    }
}

impl AlgorithmName for HwSha384Core {
    #[inline]
    fn write_alg_name(f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HwSha384")
    }
}

impl fmt::Debug for HwSha384Core {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HwSha384Core { ... }")
    }
}

impl Drop for HwSha384Core {
    fn drop(&mut self) {
        volatile_zero(&mut self.state);
        // SAFETY: `self.block_len` is a valid, aligned, uniquely borrowed field.
        unsafe {
            core::ptr::write_volatile(&mut self.block_len, 0);
        }
    }
}

#[cfg(feature = "zeroize")]
impl digest::zeroize::ZeroizeOnDrop for HwSha384Core {}

/// Block-level hardware-accelerated SHA-512 core.
#[derive(Clone)]
pub struct HwSha512Core {
    state: [u8; SHA512_STATE_LEN],
    block_len: u128,
}

impl Default for HwSha512Core {
    #[inline]
    fn default() -> Self {
        Self {
            state: SHA512_IV_BE,
            block_len: 0,
        }
    }
}

impl HashMarker for HwSha512Core {}

impl BlockSizeUser for HwSha512Core {
    type BlockSize = U128;
}

impl BufferKindUser for HwSha512Core {
    type BufferKind = Eager;
}

impl OutputSizeUser for HwSha512Core {
    type OutputSize = U64;
}

impl UpdateCore for HwSha512Core {
    #[inline]
    fn update_blocks(&mut self, blocks: &[Block<Self>]) {
        self.block_len = self.block_len.wrapping_add(blocks.len() as u128);
        let blocks = Array::cast_slice_to_core(blocks);
        compress512(&mut self.state, blocks);
    }
}

impl FixedOutputCore for HwSha512Core {
    #[inline]
    fn finalize_fixed_core(&mut self, buffer: &mut Buffer<Self>, out: &mut Output<Self>) {
        let bs = Self::BlockSize::U64 as u128;
        let bit_len = 8u128.wrapping_mul(buffer.get_pos() as u128 + bs.wrapping_mul(self.block_len));
        let state = &mut self.state;
        buffer.len128_padding_be(bit_len, |b| compress512(state, &[b.0]));
        out.copy_from_slice(&self.state);
    }
}

impl Reset for HwSha512Core {
    #[inline]
    fn reset(&mut self) {
        self.state = SHA512_IV_BE;
        self.block_len = 0;
    }
}

impl AlgorithmName for HwSha512Core {
    #[inline]
    fn write_alg_name(f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HwSha512")
    }
}

impl fmt::Debug for HwSha512Core {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HwSha512Core { ... }")
    }
}

impl Drop for HwSha512Core {
    fn drop(&mut self) {
        volatile_zero(&mut self.state);
        // SAFETY: `self.block_len` is a valid, aligned, uniquely borrowed field.
        unsafe {
            core::ptr::write_volatile(&mut self.block_len, 0);
        }
    }
}

#[cfg(feature = "zeroize")]
impl digest::zeroize::ZeroizeOnDrop for HwSha512Core {}
