# `dabaoski-store` — RRAM/ReRAM Persistent Storage for Dabao

`dabaoski-store` provides persistent key-value storage for OpenSK (`opensk::api::persist::Persist`) on the **Dabao (Baochip-1x)** board.

## Why Dabao Storage Is Different from Precursor / Baosec

On Precursor and Baosec, Xous includes **PDDB** backed by external SPI flash. **Stock Dabao has no external SPI flash and no PDDB** (`services/pddb/Cargo.toml` explicitly excludes `board-dabao`, and `libs/bao1x-api/src/offsets/dabao.rs` sets `PDDB_LEN = 0`).

Instead, Dabao gives us **on-chip RRAM (ReRAM)** exposed to ordinary Xous applications via the `keystore` service's application-slot API (`services/keystore/src/lib.rs` on `xous-core` `dev`):

```rust
keystore.read_app_key(index: usize) -> Result<[u8; 32], xous::Error>
keystore.write_app_key(index: usize, data: &[u8; 32]) -> Result<(), xous::Error>
```

## Dabao RRAM Application-Slot Geometry

From `xous-core` (`libs/bao1x-api/src/offsets/common.rs` and `dabao.rs`):

| Property | Value | Notes |
| --- | --- | --- |
| Programming unit (slot size) | **32 bytes** | Matches RRC staging/commit buffer (`ALIGNMENT = 32` in `libs/bao1x-hal/src/rram.rs`) |
| Application partition | Data slots `384..1920` | Exposed as relative app-key indices `0..1536` |
| Total application capacity | **48 KiB** (`1536 * 32` B) | Shared across all apps on Dabao |
| Reserved by Dabao BIO loader | Indices `0..123` | `0`: clk, `1`: pins, `2`: code_valid, `3..123`: BIO code (`0xf00` bytes) |
| Proposed `Dabaoski` reservation | Indices `128..1536` | **1,408 slots = 45,056 bytes (44 KiB)**, leaving `123..128` as a small guard/padding gap |

### Opt-in `keysize-256k` Extended RRAM Geometry (`xous-core-keysize`)

**OFF by default** so stock upstream-signed `xous.uf2` (`44 KiB`, slots `128..1536`) remains 100% unchanged. Enabling `dabaoski-store/keysize-256k` (or passing `--keysize` to `scripts/build_services.sh`) targets `xous.uf2` built from `xous-core-keysize` (bookmark `keysize`, commit `9479ef27`), which carves `512 KiB` of `APP_KEY_EXT` (`0x6027_0000..0x602F_0000`, slots `1,536..17,920`) from unused kernel slack without altering `APP_RRAM_START` or `APP_RRAM_LEN`:

| Property | Stock Default (`not(keysize-256k)`) | Opt-in `keysize-256k` |
| --- | --- | --- |
| Slot range (`layout::DABAOSKI_SLOT_RANGE`) | `128..1536` (`1,408` slots = `44 KiB`) | `1536..9728` (`8,192` slots = `256 KiB`, 4 KiB-aligned) |
| `wasefire-store 0.2.4` pages | `22 × 2,048 B` | `64 × 4,096 B` (exact single-bank maximum) |
| Usable KV words (`WASEFIRE_CAPACITY_WORDS`) | `10,411` (`41,644 B`) | **`64,003` (`256,012 B`, 6.15× stock)** |
| Raw / Encrypted 158 B ES384 ceiling | `252` raw / `215` encrypted | **`1,559` raw / `1,331` encrypted** |
| Reserved expansion bank | — | `9728..17920` (`256 KiB` reserved for future multi-bank/native store) |
| Stock `xous.uf2` mismatch behavior | Native | **Fail-closed (`StoreError::AccessDenied`)** before `wasefire-store` opens; `0..1536` untouched |

### Key RRAM Hardware Properties (`libs/bao1x-hal/src/rram.rs`)

- **No flash-style sector erase required:** RRAM bits can be written in either direction (`0 -> 1` and `1 -> 0`) directly in 32-byte units.
- **Asymmetric read vs. write:** Reads are memory-mapped; writes execute an RRC load/write command sequence inside an interrupt handler under Xous (`rram_handler`) with readback verification and cache flush.
- **Ownership:** In Xous, the `keystore` service owns `bao1x_hal::rram::Reram` and its IRQ. User applications must go through `keystore::Keystore`, not touch `Reram` directly (direct `Reram` access only applies to baremetal or modifying the `keystore` service itself).

## OpenSK's `Persist` Contract vs. `wasefire-store`

Modern OpenSK (`libraries/opensk/src/api/persist.rs`) decouples persistence into a clean 4-method KV trait:

- `find(&self, key: usize) -> CtapResult<Option<Vec<u8>>>`
- `insert(&mut self, key: usize, value: &[u8]) -> CtapResult<()>`
- `remove(&mut self, key: usize) -> CtapResult<()>`
- `iter(&self) -> CtapResult<PersistIter<'_>>`

Assumptions from OpenSK:
- Logical keys in `0..4096` (specifically `1..2048` in `persist/keys.rs`: attestation `1..=4`, `RESET_COMPLETION = 20`, `CREDENTIALS = 1700..2000`, `LARGE_BLOB_SHARDS = 2000..2004`, metadata `2037..2048`).
- Values up to **1023 bytes** each (up to 32 RRAM slots per max-size value).
- **Power-loss durability:** OpenSK uses a `RESET_COMPLETION` marker to recover interrupted resets; individual `insert`/`remove` calls must not corrupt existing records on sudden USB unplug.

### Should We Use `wasefire-store` or a Custom RRAM-Native Store?

| Option | Pros | Trade-offs / Unknowns |
| --- | --- | --- |
| **A. `wasefire-store` (`Storage` trait over RRAM)** | Battle-tested crash-safe, power-loss-atomic KV store already used by upstream OpenSK (`TestEnv` + Wasefire). Zero custom compaction bugs. | Designed for NOR flash (erased=`0xFF`, monotone bit flips, virtual pages). Requires emulating virtual pages (e.g., 10 pages x 4 KiB = 40 KiB, or 20 pages x 2 KiB) over 32-byte RRAM slots and mapping `erase_page` to writing `0xFF` slots. Check `word_size` constraints (4 bytes vs 32-byte RRAM commits — write amplification!). |
| **B. Custom RRAM-native log / double-buffered slot store** | Tailored to 32-byte overwrite-in-place RRAM (no fake `0xFF` page erases, minimal write amplification, smaller overhead inside 44 KiB). | Must design, prove, and fuzz power-loss atomicity, CRC/MAC verification, garbage collection, and key-index recovery ourselves. |

**Recommended Strategy:**
1. Start with an in-memory `MemSlotBackend` (already in this crate) for host tests and bring-up.
2. Prototype **Option A (`wasefire-store::Storage`)** over `SlotBackend` first (fast path to crash-safe OpenSK `Persist`), benchmarking virtual page size (`2 KiB` vs `4 KiB`) and write count on real Dabao RRAM.
3. Keep `SlotBackend` clean so we can swap in **Option B** if `wasefire-store`'s flash-oriented overhead is too heavy for 44 KiB RRAM or RRAM endurance.

## Security Warning: `PartitionAccess::Open`

In `xous-core`, the `APPLICATION` data range (`384..1920`) is marked `PartitionAccess::Open` — **any Xous process can read or write any application slot**, and `read_app_key`/`write_app_key` store raw plaintext bytes!

Therefore, before storing real authenticator secrets on Dabao, `dabaoski-store` (or `dabaoski-env`'s `KeyStore`) **must** protect data at rest:
- Use `keystore::Keystore::new_key(&xns, "dabaoski-store")` with `wrap_key` / `unwrap_key` (AES-KWP) or AES-GCM / ChaCha20-Poly1305 keyed from a chip-bound derived secret (anchored in `ROOT_SEED` / `UUID`) to encrypt and authenticate records written into RRAM slots.
- Verify whether `Dabaoski` is the sole user app in the Dabao image or coexists with `dabao-console`/BIO programs.

## Encrypted `largeBlobs` Shard Math & 44 KiB RRAM Budget

`EncryptedPersist` (`src/crypto.rs`) wraps every KV value with ChaCha20-Poly1305 (`12 B nonce + 16 B tag = 28 B` overhead, key-bound AAD), capping per-entry plaintext at **`1023 - 28 = 995` bytes** (`MAX_ENCRYPTED_PLAINTEXT_LEN`).

OpenSK's default `Persist::{get_large_blob, commit_large_blob_array}` uses 1,023-byte shards across `keys::LARGE_BLOB_SHARDS = 2000..2004` (4 keys), which would exceed `EncryptedPersist`'s 995-byte plaintext limit on any large blob `> 995` B. To prevent AEAD ceiling errors while remaining 100% compatible with upstream OpenSK:

- `EncryptedPersist` (and `dabaoski-store-svc`'s `StoreClient`) override `get_large_blob` and `commit_large_blob_array` via `get_large_blob_sharded` / `commit_large_blob_sharded` using **`ENCRYPTED_LARGE_BLOB_SHARD_LEN = 995` bytes** per shard.
- Across all 4 shard keys (`2000..2004`), the exact encrypted maximum is **`MAX_ENCRYPTED_LARGE_BLOB_ARRAY_SIZE = 4 × 995 = 3,980` bytes** (each full shard encrypts to exactly `1,023` bytes = `257` `wasefire-store` words).
- Measured Dabao 44 KiB RRAM (`22` virtual pages × `2 KiB` = `10,411` usable words = `41,644` B) budget alongside baseline metadata and 158 B encrypted ES384 resident credentials (`186` B ciphertext / `48` words each):
  - **No `largeBlobs` (default):** `0` words used -> **215** encrypted ES384 RKs fit.
  - **`2,048` B (`large-blobs-2k`, 3 shards: `995 + 995 + 58` B):** `537` words (`2,148` B) -> **204** encrypted ES384 RKs still fit.
  - **`3,980` B (`large-blobs-4k`, 4 shards: `4 × 995` B):** `1,028` words (`4,112` B) -> **194** encrypted ES384 RKs still fit.

## Open Questions

- [ ] What is the RRAM write endurance and latency per 32-byte `write_app_key` call on Baochip-1x?
- [ ] Does `wasefire-store 0.2.4` support 32-byte `word_size`, or must we buffer 4-byte writes into 32-byte RRAM read-modify-write commits?
- [ ] How many resident keys fit comfortably in 44 KiB after `wasefire-store` compaction headroom (~1-2 spare pages) and ES384/future ML-DSA key sizes?
