//! Hardware-agnostic ComboHash register protocol driver.
//!
//! [`ComboHashDriver`] drives any [`ComboHashRegs`] implementation (either the
//! real Xous MMIO mapping on Baochip-1x or [`crate::mock::MockComboHashRegs`] on
//! host tests) using identical chunking, register sequencing, state save/restore,
//! and SCE SRAM scrubbing logic.

use crate::constants::{
    CR_FUNC_INIT, CR_FUNC_SHA256, CR_FUNC_SHA512, INIT_CONSTANTS_WORD_LEN,
    OPT3_SWAP_MSG_HOUT_RESULT, SFR_FR_CLEAR_MASK, SHA256_BLOCK_LEN, SHA256_MAX_BATCH_BLOCKS,
    SHA256_STATE_LEN, SHA512_BLOCK_LEN, SHA512_MAX_BATCH_BLOCKS, SHA512_STATE_LEN,
};

/// Low-level register and SCE SRAM segment interface to Baochip-1x ComboHash.
///
/// Every method operates on already-mapped MMIO registers / SRAM windows (or
/// their host mock equivalents). Exclusive ownership is enforced by the caller
/// (`Mutex<ComboHashDriver<R>>`).
pub trait ComboHashRegs {
    /// Write `data` (a multiple of 4 bytes, at most 512 bytes) into `HW_SEG_MSG_MEM`.
    fn write_msg(&mut self, data: &[u8]);

    /// Zeroize the first `len` bytes of `HW_SEG_MSG_MEM` using volatile writes.
    fn scrub_msg(&mut self, len: usize);

    /// Write chaining state (`32` bytes for SHA-256, `64` bytes for SHA-384/512)
    /// into `HW_SEG_HOUT_MEM`.
    fn write_hout(&mut self, state: &[u8]);

    /// Read chaining state (`32` bytes for SHA-256, `64` bytes for SHA-384/512)
    /// from `HW_SEG_HOUT_MEM`.
    fn read_hout(&self, out: &mut [u8]);

    /// Zeroize the first `len` bytes of `HW_SEG_HOUT_MEM` using volatile writes.
    fn scrub_hout(&mut self, len: usize);

    /// Write `SFR_SEGPTR_SEGID_MSG` (`+0x30`).
    fn write_segptr_msg(&mut self, val: u32);

    /// Write `SFR_SEGPTR_SEGID_HOUT` (`+0x34`, input state pointer for `MFSM_LD_ST`).
    fn write_segptr_hout(&mut self, val: u32);

    /// Write `SFR_SEGPTR_SEGID_HOUT2` (`+0x3C`, output state pointer for `MFSM_WB_HOUT`).
    fn write_segptr_hout2(&mut self, val: u32);

    /// Write `SFR_OPT1` (`+0x10`, `hashcnt = num_blocks - 1`).
    fn write_opt1(&mut self, val: u32);

    /// Write `SFR_OPT2` (`+0x14`, option flags including `CR_OPT_IFSTART`).
    fn write_opt2(&mut self, val: u32);

    /// Write `SFR_OPT3` (`+0x18`, per-segment DMA 32-bit byte-swap flags).
    fn write_opt3(&mut self, val: u32);

    /// Write `SFR_CRFUNC` (`+0x00`, algorithm function code).
    fn write_crfunc(&mut self, func: u8);

    /// Write `SFR_FR` (`+0x0C`) to clear completion/status flags.
    fn clear_flags(&mut self, mask: u32);

    /// Write `0x5a` to `SFR_AR` (`+0x04`) to launch the hardware MFSM.
    fn trigger_start(&mut self);

    /// Busy-wait until `SFR_FR.MFSM_DONE` is set, then clear it.
    fn wait_mfsm_done(&mut self);

    /// Write the 428-word round-constant initialization table at `HW_SEG_LKEY_MEM` (`+0x000`).
    fn write_init_ram(&mut self, words: &[u32]);

    /// Zeroize the first `word_len` 32-bit words starting at `HW_SEG_LKEY_MEM`.
    fn scrub_init_ram(&mut self, word_len: usize);
}

/// Stateless, re-entrant ComboHash block-compression driver.
///
/// Every compression call explicitly restores the caller's chaining state into
/// `HW_SEG_HOUT_MEM` and runs ComboHash with `SFR_OPT2 = 0` (`CR_OPT_IFSTART = 0`).
/// Per Baochip-1x RTL (`combohasha.sv` lines 250–266, 588–596 and `hashcore.sv`
/// lines 221, 719):
/// - `MFSM_IDLE -> MFSM_LD_ST` DMA-loads the chaining state from `HW_SEG_HOUT_MEM`
///   into `RAMSEG_ST`.
/// - `hashcore` reads BOTH the initial working variables (`a..h`) AND the
///   Davies-Meyer feed-forward addends from `RAMSEG_ST`.
/// - Multi-block batches (`SFR_OPT1 = count - 1`) chain directly inside `RAMSEG_ST`.
/// - `MFSM_WB_HOUT` writes the updated chaining state back to `HW_SEG_HOUT_MEM`.
///
/// This makes the hardware completely stateless between mutex acquisitions,
/// allowing arbitrary interleaved streaming hashers (`HwSha256`, `HwSha384`,
/// `HwSha512`, `Clone`, `Hmac`, `Hkdf`) and full hardware acceleration for
/// SHA-384 (SHA-512 compression initialized with FIPS 180-4 SHA-384 IVs).
pub struct ComboHashDriver<R> {
    regs: R,
}

impl<R: ComboHashRegs> ComboHashDriver<R> {
    /// Wrap a [`ComboHashRegs`] implementation in the ComboHash protocol driver.
    pub const fn new(regs: R) -> Self {
        Self { regs }
    }

    /// Borrow the underlying register interface (primarily for host test telemetry).
    #[cfg(any(test, not(all(target_os = "xous", feature = "bao1x"))))]
    pub const fn regs(&self) -> &R {
        &self.regs
    }

    /// Compress `blocks` (64-byte SHA-256 message blocks) into the 32-byte
    /// big-endian chaining state `state`.
    pub fn compress256(&mut self, state: &mut [u8; SHA256_STATE_LEN], blocks: &[[u8; SHA256_BLOCK_LEN]]) {
        if blocks.is_empty() {
            return;
        }
        let mut msg_buf = [0u8; SHA256_MAX_BATCH_BLOCKS * SHA256_BLOCK_LEN];

        for chunk in blocks.chunks(SHA256_MAX_BATCH_BLOCKS) {
            let byte_len = chunk.len() * SHA256_BLOCK_LEN;
            for (i, block) in chunk.iter().enumerate() {
                let start = i * SHA256_BLOCK_LEN;
                msg_buf[start..start + SHA256_BLOCK_LEN].copy_from_slice(block);
            }

            self.run_batch(
                CR_FUNC_SHA256,
                state,
                &msg_buf[..byte_len],
                chunk.len(),
            );
        }

        volatile_zero(&mut msg_buf);
    }

    /// Compress `blocks` (128-byte SHA-512 / SHA-384 message blocks) into the
    /// 64-byte big-endian chaining state `state`.
    pub fn compress512(&mut self, state: &mut [u8; SHA512_STATE_LEN], blocks: &[[u8; SHA512_BLOCK_LEN]]) {
        if blocks.is_empty() {
            return;
        }
        let mut msg_buf = [0u8; SHA512_MAX_BATCH_BLOCKS * SHA512_BLOCK_LEN];

        for chunk in blocks.chunks(SHA512_MAX_BATCH_BLOCKS) {
            let byte_len = chunk.len() * SHA512_BLOCK_LEN;
            for (i, block) in chunk.iter().enumerate() {
                let start = i * SHA512_BLOCK_LEN;
                msg_buf[start..start + SHA512_BLOCK_LEN].copy_from_slice(block);
            }

            self.run_batch(
                CR_FUNC_SHA512,
                state,
                &msg_buf[..byte_len],
                chunk.len(),
            );
        }

        volatile_zero(&mut msg_buf);
    }

    /// Execute one hardware batch of `block_count` blocks (`<= 8` for SHA-256,
    /// `<= 4` for SHA-512), restoring and saving `state` via `HW_SEG_HOUT_MEM`,
    /// then scrubbing both `HW_SEG_MSG_MEM` and `HW_SEG_HOUT_MEM`.
    fn run_batch(
        &mut self,
        cr_func: u8,
        state: &mut [u8],
        msg_bytes: &[u8],
        block_count: usize,
    ) {
        debug_assert!(block_count >= 1);
        debug_assert!(msg_bytes.len() <= crate::constants::SEG_MSG_LEN);

        // 1. Load caller's chaining state into HW_SEG_HOUT_MEM and message blocks into HW_SEG_MSG_MEM.
        self.regs.write_hout(state);
        self.regs.write_msg(msg_bytes);

        // 2. Configure segment pointers, block count, mode, IFSTART=0, and DMA endianness swap.
        self.regs.write_segptr_msg(0);
        self.regs.write_segptr_hout(0);
        self.regs.write_segptr_hout2(0);
        self.regs.write_opt1((block_count - 1) as u32);
        // IFSTART = 0, IFSOB = 0, SCRTCHK = 0, OPT_SCHNR = 0, TSMODE = 0, IFSKEY = 0
        self.regs.write_opt2(0);
        self.regs.write_crfunc(cr_func);
        self.regs.write_opt3(OPT3_SWAP_MSG_HOUT_RESULT);

        // 3. Clear flags, trigger execution, and wait for MFSM completion.
        self.regs.clear_flags(SFR_FR_CLEAR_MASK);
        self.regs.trigger_start();
        self.regs.wait_mfsm_done();

        // 4. Read back updated chaining state.
        self.regs.read_hout(state);

        // 5. Scrub SCE SRAM windows so no plaintext or intermediate state remains.
        self.regs.scrub_msg(msg_bytes.len());
        self.regs.scrub_hout(state.len());
    }

    /// Load the 428-word round-constant table into ComboHash's internal RAM
    /// (`SCEHASHRAM3K`) using `HashFunction::Init` (`0xff`).
    ///
    /// On normal Dabao boots, `boot0` already runs this once at startup and the
    /// constants persist into Xous runtime. Use this only for bring-up, JTAG
    /// sessions that bypass `boot0`, or recovery after a power-gating reset.
    pub fn init_constants(&mut self, words: &[u32]) {
        assert_eq!(
            words.len(),
            INIT_CONSTANTS_WORD_LEN,
            "ComboHash init table must contain exactly {INIT_CONSTANTS_WORD_LEN} u32 words"
        );

        self.regs.write_init_ram(words);
        // Big-endian u32 constant load (matches boot0::init_hash).
        self.regs.write_opt3(0);
        self.regs.write_crfunc(CR_FUNC_INIT);
        self.regs.clear_flags(SFR_FR_CLEAR_MASK);
        self.regs.trigger_start();
        self.regs.wait_mfsm_done();
        self.regs.scrub_init_ram(words.len());
    }
}

/// Scrub sensitive bytes using volatile writes that cannot be elided by the compiler.
#[inline]
pub(crate) fn volatile_zero(buf: &mut [u8]) {
    for byte in buf.iter_mut() {
        // SAFETY: `byte` is a valid, aligned, uniquely borrowed mutable reference.
        unsafe {
            core::ptr::write_volatile(byte, 0);
        }
    }
}
