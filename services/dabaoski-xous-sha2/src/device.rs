//! Process-wide serialized ownership of the Baochip-1x SCE ComboHash engine.
//!
//! Only a single Xous process may map ComboHash (`0x4002_b000`) and SCE RAM
//! page 0 (`0x4002_0000`). Inside that process, [`DEVICE`] enforces strict
//! mutual exclusion across all threads and live streaming hashers via
//! `std::sync::Mutex`.

use core::fmt;
use std::sync::{Mutex, OnceLock};

use crate::constants::{
    SHA256_BLOCK_LEN, SHA256_STATE_LEN, SHA512_BLOCK_LEN, SHA512_STATE_LEN,
};
use crate::driver::ComboHashDriver;

#[cfg(all(target_os = "xous", feature = "bao1x"))]
type ActiveRegs = crate::xous_hw::XousComboHashRegs;

#[cfg(not(all(target_os = "xous", feature = "bao1x")))]
type ActiveRegs = crate::mock::MockComboHashRegs;

static DEVICE: OnceLock<Mutex<ComboHashDriver<ActiveRegs>>> = OnceLock::new();

/// Errors returned during explicit ComboHash initialization or startup self-tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComboHashError {
    /// Mapping `HW_COMBOHASH_BASE` or `HW_SEG_LKEY_MEM` via `xous::syscall::map_memory` failed.
    MapMemoryFailed,
    /// SHA-256 Known Answer Test failed.
    SelfTestSha256Failed,
    /// SHA-384 Known Answer Test failed.
    SelfTestSha384Failed,
    /// SHA-512 Known Answer Test failed.
    SelfTestSha512Failed,
}

impl fmt::Display for ComboHashError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MapMemoryFailed => {
                write!(f, "failed to map Baochip-1x ComboHash MMIO/SCE RAM pages")
            }
            Self::SelfTestSha256Failed => write!(f, "ComboHash SHA-256 startup KAT failed"),
            Self::SelfTestSha384Failed => write!(f, "ComboHash SHA-384 startup KAT failed"),
            Self::SelfTestSha512Failed => write!(f, "ComboHash SHA-512 startup KAT failed"),
        }
    }
}

impl core::error::Error for ComboHashError {}

/// Explicitly map ComboHash hardware pages (on Xous `bao1x`) and initialize the
/// process-wide mutex-guarded driver.
///
/// Calling `init()` at service startup is recommended so MMIO mapping failures
/// are caught early (rather than panicking lazily on first hash). Calling it
/// multiple times is a safe no-op.
pub fn init() -> Result<(), ComboHashError> {
    if DEVICE.get().is_some() {
        return Ok(());
    }
    let driver = create_driver()?;
    let _ = DEVICE.set(Mutex::new(driver));
    Ok(())
}

/// Map ComboHash (if not already initialized) and run NIST FIPS 180-4 startup
/// Known Answer Tests for SHA-256, SHA-384, and SHA-512.
///
/// Verifies:
/// 1. ComboHash clocks (`SFR_HCLKGR`, `SFR_SUBEN`) are active.
/// 2. Round constants loaded by `boot0` are intact in `SCEHASHRAM3K`.
/// 3. `IFSTART = 0` chaining-state load/save works for SHA-256, SHA-384, and SHA-512.
/// 4. Multi-batch (>512 B) streaming across `HW_SEG_MSG_MEM` works cleanly.
pub fn init_and_self_test() -> Result<(), ComboHashError> {
    init()?;
    self_test()
}

/// Run NIST FIPS 180-4 Known Answer Tests for SHA-256, SHA-384, and SHA-512
/// against the active backend.
pub fn self_test() -> Result<(), ComboHashError> {
    use crate::{Digest, HwSha256, HwSha384, HwSha512};

    // FIPS 180-4 "abc" KATs
    const EXPECTED_SHA256_ABC: [u8; 32] = [
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22,
        0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00,
        0x15, 0xad,
    ];
    const EXPECTED_SHA384_ABC: [u8; 48] = [
        0xcb, 0x00, 0x75, 0x3f, 0x45, 0xa3, 0x5e, 0x8b, 0xb5, 0xa0, 0x3d, 0x69, 0x9a, 0xc6, 0x50,
        0x07, 0x27, 0x2c, 0x32, 0xab, 0x0e, 0xde, 0xd1, 0x63, 0x1a, 0x8b, 0x60, 0x5a, 0x43, 0xff,
        0x5b, 0xed, 0x80, 0x86, 0x07, 0x2b, 0xa1, 0xe7, 0xcc, 0x23, 0x58, 0xba, 0xec, 0xa1, 0x34,
        0xc8, 0x25, 0xa7,
    ];
    const EXPECTED_SHA512_ABC: [u8; 64] = [
        0xdd, 0xaf, 0x35, 0xa1, 0x93, 0x61, 0x7a, 0xba, 0xcc, 0x41, 0x73, 0x49, 0xae, 0x20, 0x41,
        0x31, 0x12, 0xe6, 0xfa, 0x4e, 0x89, 0xa9, 0x7e, 0xa2, 0x0a, 0x9e, 0xee, 0xe6, 0x4b, 0x55,
        0xd3, 0x9a, 0x21, 0x92, 0x99, 0x2a, 0x27, 0x4f, 0xc1, 0xa8, 0x36, 0xba, 0x3c, 0x23, 0xa3,
        0xfe, 0xeb, 0xbd, 0x45, 0x4d, 0x44, 0x23, 0x64, 0x3c, 0xe8, 0x0e, 0x2a, 0x9a, 0xc9, 0x4f,
        0xa5, 0x4c, 0xa4, 0x9f,
    ];

    if HwSha256::digest(b"abc").as_slice() != EXPECTED_SHA256_ABC {
        return Err(ComboHashError::SelfTestSha256Failed);
    }
    if HwSha384::digest(b"abc").as_slice() != EXPECTED_SHA384_ABC {
        return Err(ComboHashError::SelfTestSha384Failed);
    }
    if HwSha512::digest(b"abc").as_slice() != EXPECTED_SHA512_ABC {
        return Err(ComboHashError::SelfTestSha512Failed);
    }

    // Multi-block streaming sanity check (> 512 B so HW_SEG_MSG_MEM wraps across 2+ batches)
    let multi = [0x61u8; 600]; // 600 × 'a'
    let mut h256 = HwSha256::new();
    h256.update(&multi[..197]);
    h256.update(&multi[197..]);
    if h256.finalize().as_slice() != HwSha256::digest(multi).as_slice() {
        return Err(ComboHashError::SelfTestSha256Failed);
    }

    let mut h384 = HwSha384::new();
    h384.update(&multi[..257]);
    h384.update(&multi[257..]);
    if h384.finalize().as_slice() != HwSha384::digest(multi).as_slice() {
        return Err(ComboHashError::SelfTestSha384Failed);
    }

    let mut h512 = HwSha512::new();
    h512.update(&multi[..257]);
    h512.update(&multi[257..]);
    if h512.finalize().as_slice() != HwSha512::digest(multi).as_slice() {
        return Err(ComboHashError::SelfTestSha512Failed);
    }

    Ok(())
}

/// Reload the 428-word round-constant table into ComboHash internal RAM
/// (`SCEHASHRAM3K`) via `HashFunction::Init`.
///
/// Normally unnecessary on Dabao because `boot0::init_hash()` already loads
/// these constants once at cold boot and they persist into Xous runtime.
/// Provided for JTAG bring-up or post-power-gate recovery.
pub fn init_constants() {
    let mut guard = device().lock().expect("ComboHash mutex poisoned");
    #[cfg(all(target_os = "xous", feature = "bao1x"))]
    {
        let table = crate::xous_hw::bao1x_init_constants_table();
        guard.init_constants(&table);
    }
    #[cfg(not(all(target_os = "xous", feature = "bao1x")))]
    {
        let table = [0u32; crate::constants::INIT_CONSTANTS_WORD_LEN];
        guard.init_constants(&table);
    }
}

/// Compress one or more 64-byte SHA-256 blocks under the process-wide hardware lock.
pub(crate) fn compress256(state: &mut [u8; SHA256_STATE_LEN], blocks: &[[u8; SHA256_BLOCK_LEN]]) {
    let mut guard = device().lock().expect("ComboHash mutex poisoned");
    guard.compress256(state, blocks);
}

/// Compress one or more 128-byte SHA-512 / SHA-384 blocks under the process-wide hardware lock.
pub(crate) fn compress512(state: &mut [u8; SHA512_STATE_LEN], blocks: &[[u8; SHA512_BLOCK_LEN]]) {
    let mut guard = device().lock().expect("ComboHash mutex poisoned");
    guard.compress512(state, blocks);
}

fn device() -> &'static Mutex<ComboHashDriver<ActiveRegs>> {
    DEVICE.get_or_init(|| {
        Mutex::new(
            create_driver()
                .expect("failed to initialize Baochip-1x ComboHash hardware device"),
        )
    })
}

fn create_driver() -> Result<ComboHashDriver<ActiveRegs>, ComboHashError> {
    #[cfg(all(target_os = "xous", feature = "bao1x"))]
    {
        let regs =
            crate::xous_hw::XousComboHashRegs::map().map_err(|_| ComboHashError::MapMemoryFailed)?;
        Ok(ComboHashDriver::new(regs))
    }

    #[cfg(not(all(target_os = "xous", feature = "bao1x")))]
    {
        Ok(ComboHashDriver::new(crate::mock::MockComboHashRegs::new()))
    }
}
