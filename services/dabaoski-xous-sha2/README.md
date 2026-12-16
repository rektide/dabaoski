# `dabaoski-xous-sha2`

Xous-safe, concurrency-safe hardware SHA-2 (**SHA-256**, **SHA-384**, and **SHA-512**) backed by the Baochip-1x SCE ComboHash engine, implementing [`digest 0.11`](https://docs.rs/digest/0.11) (including `EagerHash` for `hmac 0.13` / `hkdf 0.13` and zero-overhead helpers for `opensk::api::crypto::sha256::Sha256`).

Audited against:
- `betrusted-io/xous-core` (`origin/dev` @ `ce9a96e16c18aaff69a3a17635c177c3e4026df6`):
  - `libs/bao1x-api/src/sce/combohash.rs`
  - `bao1x-boot/sha2-bao1x-pq/src/{lib.rs, block_api.rs, sha256.rs, sha512.rs}`
  - `bao1x-boot/boot0/src/platform/bao1x/bao1x.rs` (`init_hash()`)
  - `loader/src/platform/bao1x/bao1x.rs` (`sce_glbsfr`)
  - `utralib/src/generated/bao1x.rs`
- `baochip/baochip-1x` silicon RTL:
  - `rtl/modules/crypto_top/rtl/combohasha.sv`
  - `rtl/modules/crypto_top/rtl/hashcore.sv`
  - `rtl/modules/crypto_top/rtl/hash_pkg.sv`
  - `rtl/modules/crypto_top/rtl/sce_dmachnl.sv`
  - `rtl/modules/crypto_top/rtl/scedma_pkg.sv`

---

## 1. Baochip-1x ComboHash MMIO Map & Xous Page Alignment

Under Xous Sv32 virtual memory, `xous::syscall::map_memory` requires **4 KiB (`0x1000`) page-aligned** physical addresses and lengths.

| Region | Physical Address | Length | Page Alignment | Contents |
| --- | --- | --- | --- | --- |
| `utra::combohash::HW_COMBOHASH_BASE` | `0x4002_b000` | `0x1000` (4 KiB) | Page-aligned (`+0x000..+0x064` used) | ComboHash CSRs (`SFR_CRFUNC`, `SFR_AR`, `SFR_FR`, `SFR_OPT1..3`, `SFR_SEGPTR_*`) |
| `utralib::HW_SEG_LKEY_MEM` (SCE RAM page 0) | `0x4002_0000` | `0x1000` (4 KiB) | Page-aligned | Shared SCE SRAM page containing all ComboHash segments below |
| └─ `HW_SEG_MSG_MEM` | `0x4002_0400` (`+0x400`) | `512 B` | Inside page `0x4002_0000` | Input message buffer (`8 × 64 B` SHA-256 blocks or `4 × 128 B` SHA-512/384 blocks) |
| └─ `HW_SEG_HOUT_MEM` | `0x4002_0600` (`+0x600`) | `256 B` | Inside page `0x4002_0000` | Chaining state input (`MFSM_LD_ST`) & output (`MFSM_WB_HOUT`): `32 B` (SHA-256) or `64 B` (SHA-384/512) |
| └─ `HashFunction::Init` window | `0x4002_0000` (`+0x000`) | `1712 B` (`428 × u32`) | Inside page `0x4002_0000` | Round-constant initialization buffer (`hash_pkg::RAMSEG_CHACHA20_H`) |

**Key MMIO findings:**
1. **`HW_SEG_MSG_MEM` and `HW_SEG_HOUT_MEM` share one 4 KiB page (`0x4002_0000`)** and are NOT individually 4 KiB-aligned. Therefore `XousComboHashRegs::map()` performs **exactly two** 4 KiB `xous::syscall::map_memory` calls (`0x4002_b000` and `0x4002_0000`), and accesses `SEG_MSG` at `+0x400` and `SEG_HOUT` at `+0x600` using strictly 32-bit aligned volatile MMIO loads/stores.
2. **No base Dabao Xous service maps `0x4002_0000` or `0x4002_b000`:** Audited across `kernel/`, `services/bao1x-hal-service`, `services/keystore`, `services/usb-bao1x`, `xous-ticktimer`, `xous-log`, and `xous-names`:
   - The kernel maps only `HW_TRNG_BASE` (`0x4002_e000`).
   - `services/aes` on `bao1x` uses RISC-V `Zkn` scalar crypto instructions rather than SCE AES MMIO.
3. **Note on future PKE co-tenancy:** `HW_SEG_PKB_MEM` (`0x4002_0800`, 1 KiB) and the first 1 KiB of `HW_SEG_PIB_MEM` (`0x4002_0C00`, 2 KiB) also reside in SCE RAM page 0 (`0x4002_0000`). Keeping SCE accelerators inside a single crypto service (`dabaoski-crypto-svc`) naturally prevents cross-process page conflicts if hardware PKE is added later.

---

## 2. Concurrency, Locking & Stateless Context Switching

### Single-Process Ownership Rule
Xous does not arbitrate concurrent hardware accesses to MMIO pages shared across processes. **Only ONE Xous process (e.g., `dabaoski-crypto-svc`) may link `dabaoski-xous-sha2` with `--features bao1x` and map ComboHash.** Other services needing hardware-accelerated digests should either run pure software SHA-2 or issue IPC calls to `dabaoski-crypto-svc`.

### Intra-Process Mutual Exclusion & Interleaved Streaming Hashers
Unlike bare-metal `bao1x-boot/sha2-bao1x-pq` (which holds a raw static pointer to `HW_SEG_HOUT_MEM` and forbids concurrency or overlapping hashers), `dabaoski-xous-sha2` is **completely safe for multi-threaded and interleaved streaming use**:

- Each `HwSha256Core` / `HwSha384Core` / `HwSha512Core` holds its own local chaining state (`[u8; 32]` or `[u8; 64]`) and block counter.
- A process-wide `OnceLock<Mutex<ComboHashDriver<...>>>` serializes hardware invocations, held **only** for the duration of each batch compression (up to 8 SHA-256 blocks or 4 SHA-512 blocks).
- Every batch explicitly sets `SFR_OPT2 = 0` (`CR_OPT_IFSTART = 0`), `SFR_SEGPTR_SEGID_MSG = 0`, `SFR_SEGPTR_SEGID_HOUT = 0`, `SFR_SEGPTR_SEGID_HOUT2 = 0`, and `SFR_OPT3 = 0xB0` (`seg_msg | seg_hout | seg_result`).
- Per `combohasha.sv` (lines 250–266, 588–596) and `hashcore.sv` (lines 221, 719), `CR_OPT_IFSTART = 0` causes the MFSM to execute `MFSM_LD_ST` (DMA-loading the caller's chaining state from `HW_SEG_HOUT_MEM` into `RAMSEG_ST`), use `RAMSEG_ST` for both initial working variables and Davies-Meyer feed-forward addition, and write the updated state back to `HW_SEG_HOUT_MEM` (`MFSM_WB_HOUT`).
- After reading back the updated chaining state, the driver **volatile-scrubs** both `HW_SEG_MSG_MEM` and `HW_SEG_HOUT_MEM` before releasing the mutex, and scrubs each hasher's local state on `Drop`.

This guarantees that `Clone`, `Reset`, `hmac::Hmac<HwSha256>` (which maintains live inner and outer hash states simultaneously), `hkdf::Hkdf<HwSha256>`, and concurrent threads never clobber one another.

---

## 3. Supported Algorithms (Including Hardware SHA-384)

| Algorithm | Type | Output | Block Size | ComboHash Hardware Mode |
| --- | --- | --- | --- | --- |
| **SHA-256** | `HwSha256` | 32 B | 64 B (up to 8/batch) | `HashFunction::Sha256` (`0x00`), `IFSTART = 0`, FIPS 180-4 SHA-256 IV |
| **SHA-384** | `HwSha384` | 48 B | 128 B (up to 4/batch) | `HashFunction::Sha512` (`0x01`), `IFSTART = 0`, FIPS 180-4 SHA-384 IV, left-48 B output |
| **SHA-512** | `HwSha512` | 64 B | 128 B (up to 4/batch) | `HashFunction::Sha512` (`0x01`), `IFSTART = 0`, FIPS 180-4 SHA-512 IV |

**Why SHA-384 works in hardware despite no `HashFunction::Sha384` enum variant:**
Baochip-1x `HashFunction` only enumerates `Sha256 = 0` and `Sha512 = 1` (with `SHA256_H` and `SHA512_H` preloaded in `SCEHASHRAM3K`). However, FIPS 180-4 §6.5 defines SHA-384 as the exact SHA-512 compression function (`SHA512_K` round constants, 80 rounds, 128-byte blocks) initialized with distinct 64-byte IVs and truncated to 48 bytes. Because `CR_OPT_IFSTART = 0` routes both the initial working variables (`rambase_mfsmin`) and feed-forward addends (`rambase_m0`) through `RAMSEG_ST` loaded from `HW_SEG_HOUT_MEM`, passing `SHA384_IV_BE` with `HashFunction::Sha512` and `IFSTART = 0` executes full hardware-accelerated SHA-384 (benefiting ES384 / NIST P-384 signing in `Dabaoski`).

---

## 4. Integration Guide

### Service Startup (Recommended)
Call `dabaoski_xous_sha2::init_and_self_test()` once during `dabaoski-crypto-svc` startup to eagerly map the MMIO pages and run NIST FIPS 180-4 KATs for SHA-256, SHA-384, and SHA-512:

```rust
dabaoski_xous_sha2::init_and_self_test()
    .expect("Baochip-1x ComboHash failed startup self-test");
```

### Wiring into `opensk::api::crypto::sha256::Sha256`

```rust
use dabaoski_xous_sha2::{Digest, HwSha256};
use opensk::api::crypto::{HASH_SIZE, sha256::Sha256};

pub struct BaochipSha256(HwSha256);

impl Sha256 for BaochipSha256 {
    fn digest(data: &[u8]) -> [u8; HASH_SIZE] {
        HwSha256::digest_array(data)
    }

    fn digest_mut(data: &[u8], output: &mut [u8; HASH_SIZE]) {
        HwSha256::digest_into(data, output);
    }

    fn new() -> Self {
        Self(HwSha256::new())
    }

    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    fn finalize(self, output: &mut [u8; HASH_SIZE]) {
        self.0.finalize_into_array(output);
    }
}
```

### Wiring into `hmac 0.13` & `hkdf 0.13`

Because `HwSha256`, `HwSha384`, and `HwSha512` implement `digest::block_api::EagerHash` (via `CoreProxy`, `UpdateCore`, `FixedOutputCore`, `BufferKind = Eager`, `Clone`, and `Default`):

```rust
use dabaoski_xous_sha2::{HwSha256, HwSha384};
use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};

let mut mac = Hmac::<HwSha256>::new_from_slice(key).unwrap();
mac.update(msg);
let tag = mac.finalize().into_bytes();

let hk = Hkdf::<HwSha256>::new(Some(salt), ikm);
hk.expand(info, &mut okm).unwrap();

// SHA-384 HMAC / HKDF also work identically:
let mut mac384 = Hmac::<HwSha384>::new_from_slice(key).unwrap();
```

---

## 5. Hardware Bring-Up Caveats to Verify on Real Dabao Silicon

All RTL and bootloader paths were audited in `xous-core@ce9a96e16` and `baochip-1x`, and should be confirmed on physical Dabao hardware via `init_and_self_test()`:

1. **SCE Clock & Sub-unit Enables:**
   - `libs/bao1x-hal/src/clocks.rs` sets `SFR_HCLKGR = 0x02` (`sce on`).
   - `loader/src/platform/bao1x/bao1x.rs` sets `sce_glbsfr::SFR_SUBEN = 0xff` (all SCE sub-units enabled) and `SFR_FFEN = 0x30` (FIFO mode enabled only on `RNGA`/`RNGB`, leaving `SEG_MSG` in normal RAM mode).
   - Verify on hardware that no runtime power-management transition in `bao1x-hal-service` gates `SFR_HCLKGR` or `SFR_SUBEN`.
2. **Persistence of `boot0` Round Constants (`SCEHASHRAM3K`):**
   - `boot0::init_hash()` loads the 428-word constant table once at boot, and `boot1` relies on it persisting. `loader` does not trigger `SFR_ARCLR`.
   - If a JTAG/dev boot skips `boot0` or a future suspend/resume cycle resets SCE RAM, `self_test()` will catch it immediately and `dabaoski_xous_sha2::init_constants()` can reload the 428-word table.
3. **`CR_OPT_IFSTART = 0` on Block 0 (`HwSha256` / `HwSha384` / `HwSha512`):**
   - Verified in `combohasha.sv` (lines 250–266, 588–596) and `hashcore.sv` (lines 221, 719), and exercised by upstream `sha2-bao1x` on every second block of multi-block hashes. `init_and_self_test()` validates `"abc"` (single-block, block 0 with `IFSTART = 0`) and 600-byte multi-batch streams for all three algorithms on startup.
4. **SCE Security Mode (`mode_sec`):**
   - `scedma_ac.sv` bypasses segment access-control rules when `scemode[1] == 0` (`mode_non`, the default on Dabao). If `mode_sec` is ever enabled in future silicon/firmware, `SEGID_HOUT` access rules in `scedma_pkg.sv` would need to be re-audited before writing `HW_SEG_HOUT_MEM` from AHB.
