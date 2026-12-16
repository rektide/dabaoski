//! Baochip-1x Xous userspace MMIO backend for SCE ComboHash.
//!
//! Maps exactly two 4 KiB physical pages into the owning Xous process via
//! `xous::syscall::map_memory`:
//! 1. `utra::combohash::HW_COMBOHASH_BASE` (`0x4002_b000`, 4096 B) — ComboHash CSRs.
//! 2. `utralib::HW_SEG_LKEY_MEM` (`0x4002_0000`, 4096 B) — SCE RAM page 0,
//!    containing both `HW_SEG_MSG_MEM` (`+0x400`, 512 B) and `HW_SEG_HOUT_MEM`
//!    (`+0x600`, 256 B), as well as the 1712-byte `HashFunction::Init` window
//!    starting at `+0x000`.
//!
//! **CRITICAL:** Only ONE Xous process (e.g., `dabaoski-crypto-svc`) may map and
//! own these two pages. Within that process, all access is serialized through
//! a process-wide `std::sync::Mutex`.

use core::ptr;
use core::sync::atomic::{Ordering, fence};

use utralib::{CSR, utra};

use crate::constants::{
    INIT_CONSTANTS_WORD_LEN, PAGE_SIZE, SEG_HOUT_LEN, SEG_HOUT_OFFSET, SEG_MSG_LEN,
    SEG_MSG_OFFSET, SFR_AR_START,
};
use crate::driver::ComboHashRegs;

/// Xous MMIO mapping of the Baochip-1x SCE ComboHash peripheral and SCE RAM page 0.
pub struct XousComboHashRegs {
    csr: CSR<u32>,
    // Held for the lifetime of the process so Xous never unmaps the pages.
    _csr_mem: xous::MemoryRange,
    sce_ram_mem: xous::MemoryRange,
}

// SAFETY: `XousComboHashRegs` owns its unique MMIO mappings and is only ever
// accessed through a process-wide `Mutex<ComboHashDriver<XousComboHashRegs>>`.
unsafe impl Send for XousComboHashRegs {}

impl XousComboHashRegs {
    /// Map the ComboHash CSR page (`0x4002_b000`) and SCE RAM page 0 (`0x4002_0000`)
    /// into the current Xous process.
    pub fn map() -> Result<Self, xous::Error> {
        let csr_mem = xous::syscall::map_memory(
            xous::MemoryAddress::new(utra::combohash::HW_COMBOHASH_BASE),
            None,
            PAGE_SIZE,
            xous::MemoryFlags::R | xous::MemoryFlags::W,
        )?;

        let sce_ram_mem = xous::syscall::map_memory(
            xous::MemoryAddress::new(utralib::HW_SEG_LKEY_MEM),
            None,
            PAGE_SIZE,
            xous::MemoryFlags::R | xous::MemoryFlags::W,
        )?;

        let csr = CSR::new(csr_mem.as_mut_ptr() as *mut u32);
        Ok(Self {
            csr,
            _csr_mem: csr_mem,
            sce_ram_mem,
        })
    }

    #[inline]
    fn sce_ram_word_ptr(&self, byte_offset: usize) -> *mut u32 {
        debug_assert!(byte_offset.is_multiple_of(4));
        debug_assert!(byte_offset < PAGE_SIZE);
        // SAFETY: `sce_ram_mem` is a valid 4 KiB page-aligned R/W MMIO mapping
        // and `byte_offset` is 4-byte aligned within `0..PAGE_SIZE`.
        unsafe { self.sce_ram_mem.as_mut_ptr().add(byte_offset) as *mut u32 }
    }
}

impl ComboHashRegs for XousComboHashRegs {
    fn write_msg(&mut self, data: &[u8]) {
        assert!(data.len() <= SEG_MSG_LEN, "message batch exceeds HW_SEG_MSG_MEM");
        assert!(data.len().is_multiple_of(4), "message batch must be 32-bit aligned");
        let base = self.sce_ram_word_ptr(SEG_MSG_OFFSET);
        for (i, chunk) in data.as_chunks::<4>().0.iter().enumerate() {
            let word = u32::from_le_bytes(*chunk);
            // SAFETY: `i * 4 < data.len() <= SEG_MSG_LEN`, strictly inside the mapped page.
            unsafe {
                ptr::write_volatile(base.add(i), word);
            }
        }
    }

    fn scrub_msg(&mut self, len: usize) {
        let words = len.min(SEG_MSG_LEN).div_ceil(4);
        let base = self.sce_ram_word_ptr(SEG_MSG_OFFSET);
        for i in 0..words {
            // SAFETY: `i * 4 < SEG_MSG_LEN`, strictly inside the mapped page.
            unsafe {
                ptr::write_volatile(base.add(i), 0);
            }
        }
    }

    fn write_hout(&mut self, state: &[u8]) {
        assert!(state.len() <= SEG_HOUT_LEN, "state exceeds HW_SEG_HOUT_MEM");
        assert!(state.len().is_multiple_of(4), "state must be 32-bit aligned");
        let base = self.sce_ram_word_ptr(SEG_HOUT_OFFSET);
        for (i, chunk) in state.as_chunks::<4>().0.iter().enumerate() {
            let word = u32::from_le_bytes(*chunk);
            // SAFETY: `i * 4 < state.len() <= SEG_HOUT_LEN`, strictly inside the mapped page.
            unsafe {
                ptr::write_volatile(base.add(i), word);
            }
        }
    }

    fn read_hout(&self, out: &mut [u8]) {
        assert!(out.len() <= SEG_HOUT_LEN, "output exceeds HW_SEG_HOUT_MEM");
        assert!(out.len().is_multiple_of(4), "output must be 32-bit aligned");
        let base = self.sce_ram_word_ptr(SEG_HOUT_OFFSET) as *const u32;
        for (i, chunk) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            // SAFETY: `i * 4 < out.len() <= SEG_HOUT_LEN`, strictly inside the mapped page.
            let word = unsafe { ptr::read_volatile(base.add(i)) };
            *chunk = word.to_le_bytes();
        }
    }

    fn scrub_hout(&mut self, len: usize) {
        let words = len.min(SEG_HOUT_LEN).div_ceil(4);
        let base = self.sce_ram_word_ptr(SEG_HOUT_OFFSET);
        for i in 0..words {
            // SAFETY: `i * 4 < SEG_HOUT_LEN`, strictly inside the mapped page.
            unsafe {
                ptr::write_volatile(base.add(i), 0);
            }
        }
    }

    fn write_segptr_msg(&mut self, val: u32) {
        self.csr.wo(utra::combohash::SFR_SEGPTR_SEGID_MSG, val);
    }

    fn write_segptr_hout(&mut self, val: u32) {
        self.csr.wo(utra::combohash::SFR_SEGPTR_SEGID_HOUT, val);
    }

    fn write_segptr_hout2(&mut self, val: u32) {
        self.csr.wo(utra::combohash::SFR_SEGPTR_SEGID_HOUT2, val);
    }

    fn write_opt1(&mut self, val: u32) {
        self.csr.wo(utra::combohash::SFR_OPT1, val);
    }

    fn write_opt2(&mut self, val: u32) {
        self.csr.wo(utra::combohash::SFR_OPT2, val);
    }

    fn write_opt3(&mut self, val: u32) {
        self.csr.wo(utra::combohash::SFR_OPT3, val);
    }

    fn write_crfunc(&mut self, func: u8) {
        self.csr
            .wfo(utra::combohash::SFR_CRFUNC_CR_FUNC, u32::from(func));
    }

    fn clear_flags(&mut self, mask: u32) {
        self.csr.wo(utra::combohash::SFR_FR, mask);
    }

    fn trigger_start(&mut self) {
        // Ensure all SCE SRAM writes complete before launching the hardware DMA/MFSM.
        fence(Ordering::SeqCst);
        self.csr.wo(utra::combohash::SFR_AR, SFR_AR_START);
    }

    fn wait_mfsm_done(&mut self) {
        while self.csr.rf(utra::combohash::SFR_FR_MFSM_DONE) == 0 {
            core::hint::spin_loop();
        }
        self.csr.rmwf(utra::combohash::SFR_FR_MFSM_DONE, 1);
        // Ensure MFSM completion is observed before subsequent SCE SRAM reads.
        fence(Ordering::SeqCst);
    }

    fn write_init_ram(&mut self, words: &[u32]) {
        assert_eq!(words.len(), INIT_CONSTANTS_WORD_LEN);
        let base = self.sce_ram_word_ptr(0);
        for (i, &word) in words.iter().enumerate() {
            // SAFETY: `INIT_CONSTANTS_WORD_LEN * 4 == 1712 <= PAGE_SIZE`.
            unsafe {
                ptr::write_volatile(base.add(i), word);
            }
        }
    }

    fn scrub_init_ram(&mut self, word_len: usize) {
        let count = word_len.min(PAGE_SIZE / 4);
        let base = self.sce_ram_word_ptr(0);
        for i in 0..count {
            // SAFETY: `i * 4 < PAGE_SIZE`.
            unsafe {
                ptr::write_volatile(base.add(i), 0);
            }
        }
    }
}

/// Assemble the exact 428-word ComboHash constant table matching `boot0::init_hash()`.
pub fn bao1x_init_constants_table() -> [u32; INIT_CONSTANTS_WORD_LEN] {
    use bao1x_api::sce::combohash::{
        BLK2_X, BLK2B_H, BLK2S_H, BLK3_H, BLK3_X, RAMSEG_SHA3, RIPMD_H, RIPMD_K, RIPMD_X,
        SHA256_H, SHA256_K, SHA512_H, SHA512_K,
    };

    let mut table = [0u32; INIT_CONSTANTS_WORD_LEN];
    let iter = SHA256_H
        .iter()
        .chain(SHA256_K.iter())
        .chain(SHA512_H.iter())
        .chain(SHA512_K.iter())
        .chain(BLK2S_H.iter())
        .chain(BLK2B_H.iter())
        .chain(BLK2_X.iter())
        .chain(BLK3_H.iter())
        .chain(BLK3_X.iter())
        .chain(RIPMD_H.iter())
        .chain(RIPMD_K.iter())
        .chain(RIPMD_X.iter())
        .chain(RAMSEG_SHA3.iter());

    let mut count = 0;
    for (dst, &src) in table.iter_mut().zip(iter) {
        *dst = src;
        count += 1;
    }
    debug_assert_eq!(count, INIT_CONSTANTS_WORD_LEN);
    table
}
