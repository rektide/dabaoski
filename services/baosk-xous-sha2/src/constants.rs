//! Hardware constants and FIPS 180-4 SHA-2 parameters for Baochip-1x SCE ComboHash.

/// Xous Sv32 virtual-memory page size (4 KiB).
pub const PAGE_SIZE: usize = 4096;

/// Physical base address of the ComboHash CSR register bank (`utra::combohash::HW_COMBOHASH_BASE`).
pub const HW_COMBOHASH_BASE_PHYS: usize = 0x4002_b000;

/// Physical base address of SCE RAM page 0 (`utralib::HW_SEG_LKEY_MEM`).
///
/// Both `HW_SEG_MSG_MEM` (`+0x400`, 512 B) and `HW_SEG_HOUT_MEM` (`+0x600`, 256 B)
/// reside inside this single 4 KiB page.
pub const HW_SCE_RAM_BASE_PHYS: usize = 0x4002_0000;

/// Byte offset of `HW_SEG_MSG_MEM` (`0x4002_0400`) relative to [`HW_SCE_RAM_BASE_PHYS`].
pub const SEG_MSG_OFFSET: usize = 0x0400;

/// Length in bytes of `HW_SEG_MSG_MEM` (512 bytes = 8 SHA-256 blocks or 4 SHA-512 blocks).
pub const SEG_MSG_LEN: usize = 512;

/// Byte offset of `HW_SEG_HOUT_MEM` (`0x4002_0600`) relative to [`HW_SCE_RAM_BASE_PHYS`].
pub const SEG_HOUT_OFFSET: usize = 0x0600;

/// Length in bytes of `HW_SEG_HOUT_MEM` (256 bytes; SHA-256 uses 32 B, SHA-384/512 use 64 B).
pub const SEG_HOUT_LEN: usize = 256;

/// SHA-256 block size in bytes (512 bits).
pub const SHA256_BLOCK_LEN: usize = 64;

/// SHA-256 digest / chaining state size in bytes (256 bits).
pub const SHA256_STATE_LEN: usize = 32;

/// Maximum SHA-256 blocks accepted in a single ComboHash hardware batch (`512 / 64 = 8`).
pub const SHA256_MAX_BATCH_BLOCKS: usize = SEG_MSG_LEN / SHA256_BLOCK_LEN;

/// SHA-512 / SHA-384 block size in bytes (1024 bits).
pub const SHA512_BLOCK_LEN: usize = 128;

/// SHA-512 / SHA-384 internal chaining state size in bytes (512 bits).
pub const SHA512_STATE_LEN: usize = 64;

/// SHA-384 truncated output size in bytes (384 bits).
pub const SHA384_DIGEST_LEN: usize = 48;

/// Maximum SHA-512 / SHA-384 blocks accepted in a single ComboHash hardware batch (`512 / 128 = 4`).
pub const SHA512_MAX_BATCH_BLOCKS: usize = SEG_MSG_LEN / SHA512_BLOCK_LEN;

/// Magic action-register value written to `SFR_AR` (`+0x04`) to start ComboHash.
pub const SFR_AR_START: u32 = 0x5a;

/// `SFR_CRFUNC` function codes (`bao1x_api::sce::combohash::HashFunction`).
pub const CR_FUNC_SHA256: u8 = 0x00;
pub const CR_FUNC_SHA512: u8 = 0x01;
pub const CR_FUNC_INIT: u8 = 0xff;

/// `SFR_OPT2` bit 2 (`CR_OPT_IFSTART`):
/// - `1`: load algorithm IV from ComboHash internal constant RAM (`SCEHASHRAM3K`).
/// - `0`: DMA-load chaining state from `HW_SEG_HOUT_MEM` (`MFSM_LD_ST`), enabling
///   stateless multi-hasher context switching AND hardware SHA-384 (custom IV).
pub const OPT2_IFSTART_BIT: u32 = 1 << 2;

/// `SFR_OPT3` endianness-swap mask for SHA-256 / SHA-384 / SHA-512:
/// - bit 4 (`seg_msg`): byte-swap 32-bit words read from `HW_SEG_MSG_MEM`
/// - bit 5 (`seg_hout`): byte-swap 32-bit words read from `HW_SEG_HOUT_MEM` on `MFSM_LD_ST`
/// - bit 7 (`seg_result` / `SEGID_HOUT2`): byte-swap 32-bit words written to `HW_SEG_HOUT_MEM`
///   on `MFSM_WB_HOUT`
///
/// With all three set (`0xB0`), both `HW_SEG_MSG_MEM` and `HW_SEG_HOUT_MEM` store
/// standard FIPS 180-4 big-endian byte streams directly in little-endian RISC-V memory.
pub const OPT3_SWAP_MSG_HOUT_RESULT: u32 = (1 << 4) | (1 << 5) | (1 << 7);

/// `SFR_FR` clear mask written before triggering `SFR_AR`.
pub const SFR_FR_CLEAR_MASK: u32 = 0x0f;

/// `SFR_FR` bit 0: `MFSM_DONE` (main FSM finished DMA load, compression, and writeback).
pub const SFR_FR_MFSM_DONE_BIT: u32 = 1 << 0;

/// Number of 32-bit words transferred by `HashFunction::Init` (`hash_pkg::RAMSEG_CHACHA20_H`).
///
/// `8 + 64 + 16 + 160 + 8 + 16 + 20 + 8 + 14 + 6 + 10 + 40 + 58 = 428` words (1712 bytes),
/// which fits entirely inside SCE RAM page 0 (`0x4002_0000..0x4002_1000`).
pub const INIT_CONSTANTS_WORD_LEN: usize = 428;

/// FIPS 180-4 §5.3.3 SHA-256 initial hash values (`H0..H7`).
pub const SHA256_H: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

/// FIPS 180-4 §5.3.3 SHA-256 initial hash values encoded as big-endian bytes.
pub const SHA256_IV_BE: [u8; SHA256_STATE_LEN] = u32x8_to_be_bytes(SHA256_H);

/// FIPS 180-4 §5.3.4 SHA-384 initial hash values (`H0..H7`).
pub const SHA384_H: [u64; 8] = [
    0xcbbb_9d5d_c105_9ed8,
    0x629a_292a_367c_d507,
    0x9159_015a_3070_dd17,
    0x152f_ecd8_f70e_5939,
    0x6733_2667_ffc0_0b31,
    0x8eb4_4a87_6858_1511,
    0xdb0c_2e0d_64f9_8fa7,
    0x47b5_481d_befa_4fa4,
];

/// FIPS 180-4 §5.3.4 SHA-384 initial hash values encoded as big-endian bytes.
pub const SHA384_IV_BE: [u8; SHA512_STATE_LEN] = u64x8_to_be_bytes(SHA384_H);

/// FIPS 180-4 §5.3.5 SHA-512 initial hash values (`H0..H7`).
pub const SHA512_H: [u64; 8] = [
    0x6a09_e667_f3bc_c908,
    0xbb67_ae85_84ca_a73b,
    0x3c6e_f372_fe94_f82b,
    0xa54f_f53a_5f1d_36f1,
    0x510e_527f_ade6_82d1,
    0x9b05_688c_2b3e_6c1f,
    0x1f83_d9ab_fb41_bd6b,
    0x5be0_cd19_137e_2179,
];

/// FIPS 180-4 §5.3.5 SHA-512 initial hash values encoded as big-endian bytes.
pub const SHA512_IV_BE: [u8; SHA512_STATE_LEN] = u64x8_to_be_bytes(SHA512_H);

/// FIPS 180-4 §4.2.2 SHA-256 round constants (`K0..K63`).
#[cfg(any(test, not(all(target_os = "xous", feature = "bao1x"))))]
pub const SHA256_K: [u32; 64] = [
    0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4,
    0xab1c_5ed5, 0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe,
    0x9bdc_06a7, 0xc19b_f174, 0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f,
    0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da, 0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7,
    0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967, 0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc,
    0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85, 0xa2bf_e8a1, 0xa81a_664b,
    0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070, 0x19a4_c116,
    0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
    0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7,
    0xc671_78f2,
];

/// FIPS 180-4 §4.2.3 SHA-512 / SHA-384 round constants (`K0..K79`).
#[cfg(any(test, not(all(target_os = "xous", feature = "bao1x"))))]
pub const SHA512_K: [u64; 80] = [
    0x428a_2f98_d728_ae22, 0x7137_4491_23ef_65cd, 0xb5c0_fbcf_ec4d_3b2f, 0xe9b5_dba5_8189_dbbc,
    0x3956_c25b_f348_b538, 0x59f1_11f1_b605_d019, 0x923f_82a4_af19_4f9b, 0xab1c_5ed5_da6d_8118,
    0xd807_aa98_a303_0242, 0x1283_5b01_4570_6fbe, 0x2431_85be_4ee4_b28c, 0x550c_7dc3_d5ff_b4e2,
    0x72be_5d74_f27b_896f, 0x80de_b1fe_3b16_96b1, 0x9bdc_06a7_25c7_1235, 0xc19b_f174_cf69_2694,
    0xe49b_69c1_9ef1_4ad2, 0xefbe_4786_384f_25e3, 0x0fc1_9dc6_8b8c_d5b5, 0x240c_a1cc_77ac_9c65,
    0x2de9_2c6f_592b_0275, 0x4a74_84aa_6ea6_e483, 0x5cb0_a9dc_bd41_fbd4, 0x76f9_88da_8311_53b5,
    0x983e_5152_ee66_dfab, 0xa831_c66d_2db4_3210, 0xb003_27c8_98fb_213f, 0xbf59_7fc7_beef_0ee4,
    0xc6e0_0bf3_3da8_8fc2, 0xd5a7_9147_930a_a725, 0x06ca_6351_e003_826f, 0x1429_2967_0a0e_6e70,
    0x27b7_0a85_46d2_2ffc, 0x2e1b_2138_5c26_c926, 0x4d2c_6dfc_5ac4_2aed, 0x5338_0d13_9d95_b3df,
    0x650a_7354_8baf_63de, 0x766a_0abb_3c77_b2a8, 0x81c2_c92e_47ed_aee6, 0x9272_2c85_1482_353b,
    0xa2bf_e8a1_4cf1_0364, 0xa81a_664b_bc42_3001, 0xc24b_8b70_d0f8_9791, 0xc76c_51a3_0654_be30,
    0xd192_e819_d6ef_5218, 0xd699_0624_5565_a910, 0xf40e_3585_5771_202a, 0x106a_a070_32bb_d1b8,
    0x19a4_c116_b8d2_d0c8, 0x1e37_6c08_5141_ab53, 0x2748_774c_df8e_eb99, 0x34b0_bcb5_e19b_48a8,
    0x391c_0cb3_c5c9_5a63, 0x4ed8_aa4a_e341_8acb, 0x5b9c_ca4f_7763_e373, 0x682e_6ff3_d6b2_b8a3,
    0x748f_82ee_5def_b2fc, 0x78a5_636f_4317_2f60, 0x84c8_7814_a1f0_ab72, 0x8cc7_0208_1a64_39ec,
    0x90be_fffa_2363_1e28, 0xa450_6ceb_de82_bde9, 0xbef9_a3f7_b2c6_7915, 0xc671_78f2_e372_532b,
    0xca27_3ece_ea26_619c, 0xd186_b8c7_21c0_c207, 0xeada_7dd6_cde0_eb1e, 0xf57d_4f7f_ee6e_d178,
    0x06f0_67aa_7217_6fba, 0x0a63_7dc5_a2c8_98a6, 0x113f_9804_bef9_0dae, 0x1b71_0b35_131c_471b,
    0x28db_77f5_2304_7d84, 0x32ca_ab7b_40c7_2493, 0x3c9e_be0a_15c9_bebc, 0x431d_67c4_9c10_0d4c,
    0x4cc5_d4be_cb3e_42b6, 0x597f_299c_fc65_7e2a, 0x5fcb_6fab_3ad6_faec, 0x6c44_198c_4a47_5817,
];

const fn u32x8_to_be_bytes(words: [u32; 8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < 8 {
        let b = words[i].to_be_bytes();
        out[i * 4] = b[0];
        out[i * 4 + 1] = b[1];
        out[i * 4 + 2] = b[2];
        out[i * 4 + 3] = b[3];
        i += 1;
    }
    out
}

const fn u64x8_to_be_bytes(words: [u64; 8]) -> [u8; 64] {
    let mut out = [0u8; 64];
    let mut i = 0;
    while i < 8 {
        let b = words[i].to_be_bytes();
        out[i * 8] = b[0];
        out[i * 8 + 1] = b[1];
        out[i * 8 + 2] = b[2];
        out[i * 8 + 3] = b[3];
        out[i * 8 + 4] = b[4];
        out[i * 8 + 5] = b[5];
        out[i * 8 + 6] = b[6];
        out[i * 8 + 7] = b[7];
        i += 1;
    }
    out
}

#[cfg(all(target_os = "xous", feature = "bao1x"))]
const _: () = {
    use bao1x_api::sce::combohash;
    use utralib::utra;

    assert!(HW_COMBOHASH_BASE_PHYS == utra::combohash::HW_COMBOHASH_BASE);
    assert!(HW_COMBOHASH_BASE_PHYS.is_multiple_of(PAGE_SIZE));
    assert!(HW_SCE_RAM_BASE_PHYS == utralib::HW_SEG_LKEY_MEM);
    assert!(HW_SCE_RAM_BASE_PHYS.is_multiple_of(PAGE_SIZE));
    assert!(HW_SCE_RAM_BASE_PHYS + SEG_MSG_OFFSET == utralib::HW_SEG_MSG_MEM);
    assert!(SEG_MSG_LEN == utralib::HW_SEG_MSG_MEM_LEN);
    assert!(HW_SCE_RAM_BASE_PHYS + SEG_HOUT_OFFSET == utralib::HW_SEG_HOUT_MEM);
    assert!(SEG_HOUT_LEN == utralib::HW_SEG_HOUT_MEM_LEN);
    assert!(SEG_MSG_OFFSET + SEG_MSG_LEN <= PAGE_SIZE);
    assert!(SEG_HOUT_OFFSET + SEG_HOUT_LEN <= PAGE_SIZE);
    assert!(INIT_CONSTANTS_WORD_LEN * core::mem::size_of::<u32>() <= PAGE_SIZE);
    assert!(CR_FUNC_SHA256 == combohash::HashFunction::Sha256 as u8);
    assert!(CR_FUNC_SHA512 == combohash::HashFunction::Sha512 as u8);
    assert!(CR_FUNC_INIT == combohash::HashFunction::Init as u8);
};
