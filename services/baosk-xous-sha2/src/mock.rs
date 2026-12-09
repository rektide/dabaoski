//! Register-accurate host mock of Baochip-1x SCE ComboHash.
//!
//! Simulates `HW_SEG_MSG_MEM` (512 B), `HW_SEG_HOUT_MEM` (256 B),
//! `SFR_CRFUNC`, `SFR_OPT1/2/3`, `SFR_SEGPTR_*`, `SFR_FR`, and `SFR_AR = 0x5a`
//! using pure-Rust FIPS 180-4 SHA-256 and SHA-512 block compression functions.
//!
//! Because [`crate::driver::ComboHashDriver`] runs identically over this mock
//! and over `XousComboHashRegs`, host unit tests verify:
//! - FIPS 180-4 SHA-256, SHA-384, and SHA-512 Known Answer Tests
//! - Multi-batch chunking across the 512-byte `HW_SEG_MSG_MEM` boundary
//! - `IFSTART = 0` stateless chaining-state save/restore (interleaved & multi-threaded hashers)
//! - Exact register protocol invariants (`SFR_OPT3 = 0xB0`, zero segment pointers)
//! - Volatile scrubbing of `SEG_MSG` and `SEG_HOUT` after every hardware invocation

use crate::constants::{
    CR_FUNC_INIT, CR_FUNC_SHA256, CR_FUNC_SHA512, INIT_CONSTANTS_WORD_LEN, OPT2_IFSTART_BIT,
    OPT3_SWAP_MSG_HOUT_RESULT, SEG_HOUT_LEN, SEG_MSG_LEN, SFR_FR_MFSM_DONE_BIT, SHA256_BLOCK_LEN,
    SHA256_IV_BE, SHA256_K, SHA256_MAX_BATCH_BLOCKS, SHA256_STATE_LEN, SHA512_BLOCK_LEN,
    SHA512_IV_BE, SHA512_K, SHA512_MAX_BATCH_BLOCKS, SHA512_STATE_LEN,
};
use crate::driver::ComboHashRegs;

/// Telemetry counters recorded by [`MockComboHashRegs`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MockStats {
    /// Number of SHA-256 `SFR_AR` hardware batches executed.
    pub sha256_batches: u64,
    /// Total 64-byte SHA-256 blocks compressed.
    pub sha256_blocks: u64,
    /// Number of SHA-512 / SHA-384 `SFR_AR` hardware batches executed.
    pub sha512_batches: u64,
    /// Total 128-byte SHA-512 / SHA-384 blocks compressed.
    pub sha512_blocks: u64,
    /// Number of `HashFunction::Init` constant-load operations executed.
    pub init_calls: u64,
}

/// Host-side register-level simulator for Baochip-1x SCE ComboHash.
pub struct MockComboHashRegs {
    seg_msg: [u8; SEG_MSG_LEN],
    seg_hout: [u8; SEG_HOUT_LEN],
    init_ram: [u32; INIT_CONSTANTS_WORD_LEN],
    constants_loaded: bool,
    segptr_msg: u32,
    segptr_hout: u32,
    segptr_hout2: u32,
    opt1: u32,
    opt2: u32,
    opt3: u32,
    cr_func: u8,
    fr: u32,
    stats: MockStats,
}

impl Default for MockComboHashRegs {
    fn default() -> Self {
        Self::new()
    }
}

impl MockComboHashRegs {
    /// Construct a fresh mock ComboHash peripheral (simulating post-`boot0` state
    /// with round constants already loaded in internal `SCEHASHRAM3K`).
    pub const fn new() -> Self {
        Self {
            seg_msg: [0u8; SEG_MSG_LEN],
            seg_hout: [0u8; SEG_HOUT_LEN],
            init_ram: [0u32; INIT_CONSTANTS_WORD_LEN],
            constants_loaded: true,
            segptr_msg: 0,
            segptr_hout: 0,
            segptr_hout2: 0,
            opt1: 0,
            opt2: 0,
            opt3: 0,
            cr_func: 0,
            fr: 0,
            stats: MockStats {
                sha256_batches: 0,
                sha256_blocks: 0,
                sha512_batches: 0,
                sha512_blocks: 0,
                init_calls: 0,
            },
        }
    }

    /// Return current mock invocation telemetry.
    pub const fn stats(&self) -> MockStats {
        self.stats
    }

    /// Inspect `HW_SEG_MSG_MEM` contents (used in tests to verify scrubbing).
    pub fn seg_msg(&self) -> &[u8; SEG_MSG_LEN] {
        &self.seg_msg
    }

    /// Inspect `HW_SEG_HOUT_MEM` contents (used in tests to verify scrubbing).
    pub fn seg_hout(&self) -> &[u8; SEG_HOUT_LEN] {
        &self.seg_hout
    }

    /// Whether internal constant RAM has been initialized.
    pub const fn constants_loaded(&self) -> bool {
        self.constants_loaded
    }
}

impl ComboHashRegs for MockComboHashRegs {
    fn write_msg(&mut self, data: &[u8]) {
        assert!(data.len() <= SEG_MSG_LEN, "write_msg overflow");
        assert!(data.len().is_multiple_of(4), "write_msg unaligned");
        self.seg_msg[..data.len()].copy_from_slice(data);
    }

    fn scrub_msg(&mut self, len: usize) {
        let end = len.min(SEG_MSG_LEN);
        self.seg_msg[..end].fill(0);
    }

    fn write_hout(&mut self, state: &[u8]) {
        assert!(state.len() <= SEG_HOUT_LEN, "write_hout overflow");
        assert!(state.len().is_multiple_of(4), "write_hout unaligned");
        self.seg_hout[..state.len()].copy_from_slice(state);
    }

    fn read_hout(&self, out: &mut [u8]) {
        assert!(out.len() <= SEG_HOUT_LEN, "read_hout overflow");
        assert!(out.len().is_multiple_of(4), "read_hout unaligned");
        out.copy_from_slice(&self.seg_hout[..out.len()]);
    }

    fn scrub_hout(&mut self, len: usize) {
        let end = len.min(SEG_HOUT_LEN);
        self.seg_hout[..end].fill(0);
    }

    fn write_segptr_msg(&mut self, val: u32) {
        self.segptr_msg = val;
    }

    fn write_segptr_hout(&mut self, val: u32) {
        self.segptr_hout = val;
    }

    fn write_segptr_hout2(&mut self, val: u32) {
        self.segptr_hout2 = val;
    }

    fn write_opt1(&mut self, val: u32) {
        self.opt1 = val;
    }

    fn write_opt2(&mut self, val: u32) {
        self.opt2 = val;
    }

    fn write_opt3(&mut self, val: u32) {
        self.opt3 = val;
    }

    fn write_crfunc(&mut self, func: u8) {
        self.cr_func = func;
    }

    fn clear_flags(&mut self, mask: u32) {
        self.fr &= !mask;
    }

    fn trigger_start(&mut self) {
        match self.cr_func {
            CR_FUNC_INIT => {
                assert_eq!(self.opt3, 0, "HashFunction::Init expects SFR_OPT3 == 0");
                self.constants_loaded = true;
                self.stats.init_calls += 1;
            }
            CR_FUNC_SHA256 => {
                assert!(self.constants_loaded, "ComboHash constants not initialized");
                assert_eq!(self.segptr_msg, 0, "expected segptr_msg == 0");
                assert_eq!(self.segptr_hout, 0, "expected segptr_hout == 0");
                assert_eq!(self.segptr_hout2, 0, "expected segptr_hout2 == 0");
                assert_eq!(
                    self.opt3, OPT3_SWAP_MSG_HOUT_RESULT,
                    "expected OPT3 swap mask 0xB0"
                );
                let block_count = (self.opt1 as usize) + 1;
                assert!(
                    (1..=SHA256_MAX_BATCH_BLOCKS).contains(&block_count),
                    "invalid SHA-256 block count {block_count}"
                );

                // Mirror hardware MFSM: IFSTART=1 loads IV from constant RAM,
                // IFSTART=0 DMA-loads chaining state from HW_SEG_HOUT_MEM.
                let mut state_bytes = [0u8; SHA256_STATE_LEN];
                if (self.opt2 & OPT2_IFSTART_BIT) != 0 {
                    state_bytes = SHA256_IV_BE;
                } else {
                    state_bytes.copy_from_slice(&self.seg_hout[..SHA256_STATE_LEN]);
                }

                let mut state = be_bytes_to_u32x8(&state_bytes);
                for b in 0..block_count {
                    let start = b * SHA256_BLOCK_LEN;
                    let mut block = [0u8; SHA256_BLOCK_LEN];
                    block.copy_from_slice(&self.seg_msg[start..start + SHA256_BLOCK_LEN]);
                    sha256_compress_block(&mut state, &block);
                }

                u32x8_to_be_slice(&state, &mut self.seg_hout[..SHA256_STATE_LEN]);
                self.stats.sha256_batches += 1;
                self.stats.sha256_blocks += block_count as u64;
            }
            CR_FUNC_SHA512 => {
                assert!(self.constants_loaded, "ComboHash constants not initialized");
                assert_eq!(self.segptr_msg, 0, "expected segptr_msg == 0");
                assert_eq!(self.segptr_hout, 0, "expected segptr_hout == 0");
                assert_eq!(self.segptr_hout2, 0, "expected segptr_hout2 == 0");
                assert_eq!(
                    self.opt3, OPT3_SWAP_MSG_HOUT_RESULT,
                    "expected OPT3 swap mask 0xB0"
                );
                let block_count = (self.opt1 as usize) + 1;
                assert!(
                    (1..=SHA512_MAX_BATCH_BLOCKS).contains(&block_count),
                    "invalid SHA-512 block count {block_count}"
                );

                let mut state_bytes = [0u8; SHA512_STATE_LEN];
                if (self.opt2 & OPT2_IFSTART_BIT) != 0 {
                    state_bytes = SHA512_IV_BE;
                } else {
                    state_bytes.copy_from_slice(&self.seg_hout[..SHA512_STATE_LEN]);
                }

                let mut state = be_bytes_to_u64x8(&state_bytes);
                for b in 0..block_count {
                    let start = b * SHA512_BLOCK_LEN;
                    let mut block = [0u8; SHA512_BLOCK_LEN];
                    block.copy_from_slice(&self.seg_msg[start..start + SHA512_BLOCK_LEN]);
                    sha512_compress_block(&mut state, &block);
                }

                u64x8_to_be_slice(&state, &mut self.seg_hout[..SHA512_STATE_LEN]);
                self.stats.sha512_batches += 1;
                self.stats.sha512_blocks += block_count as u64;
            }
            other => panic!("unsupported mock ComboHash CR_FUNC 0x{other:02x}"),
        }

        self.fr |= SFR_FR_MFSM_DONE_BIT;
    }

    fn wait_mfsm_done(&mut self) {
        assert_ne!(
            self.fr & SFR_FR_MFSM_DONE_BIT,
            0,
            "wait_mfsm_done called without trigger_start"
        );
        self.fr &= !SFR_FR_MFSM_DONE_BIT;
    }

    fn write_init_ram(&mut self, words: &[u32]) {
        assert_eq!(words.len(), INIT_CONSTANTS_WORD_LEN);
        self.init_ram.copy_from_slice(words);
    }

    fn scrub_init_ram(&mut self, word_len: usize) {
        let count = word_len.min(INIT_CONSTANTS_WORD_LEN);
        self.init_ram[..count].fill(0);
    }
}

/// Pure-Rust FIPS 180-4 §6.2.2 SHA-256 single-block compression function.
fn sha256_compress_block(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    let mut w = [0u32; 64];
    for (slot, chunk) in w[..16].iter_mut().zip(block.as_chunks::<4>().0.iter()) {
        *slot = u32::from_be_bytes(*chunk);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;

    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(SHA256_K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

/// Pure-Rust FIPS 180-4 §6.4.2 SHA-512 (and SHA-384) single-block compression function.
fn sha512_compress_block(state: &mut [u64; 8], block: &[u8; SHA512_BLOCK_LEN]) {
    let mut w = [0u64; 80];
    for (slot, chunk) in w[..16].iter_mut().zip(block.as_chunks::<8>().0.iter()) {
        *slot = u64::from_be_bytes(*chunk);
    }
    for i in 16..80 {
        let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
        let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;

    for i in 0..80 {
        let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(SHA512_K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

fn be_bytes_to_u32x8(bytes: &[u8; 32]) -> [u32; 8] {
    let mut out = [0u32; 8];
    for (dst, chunk) in out.iter_mut().zip(bytes.as_chunks::<4>().0.iter()) {
        *dst = u32::from_be_bytes(*chunk);
    }
    out
}

fn u32x8_to_be_slice(words: &[u32; 8], out: &mut [u8]) {
    for (dst, &word) in out.as_chunks_mut::<4>().0.iter_mut().zip(words.iter()) {
        *dst = word.to_be_bytes();
    }
}

fn be_bytes_to_u64x8(bytes: &[u8; 64]) -> [u64; 8] {
    let mut out = [0u64; 8];
    for (dst, chunk) in out.iter_mut().zip(bytes.as_chunks::<8>().0.iter()) {
        *dst = u64::from_be_bytes(*chunk);
    }
    out
}

fn u64x8_to_be_slice(words: &[u64; 8], out: &mut [u8]) {
    for (dst, &word) in out.as_chunks_mut::<8>().0.iter_mut().zip(words.iter()) {
        *dst = word.to_be_bytes();
    }
}
