# `services/` — Xous Microkernel Services for Dabao

Instead of bundling everything into one monolithic application binary, `Dabaoski` splits the authenticator along **real Xous trust and hardware-ownership boundaries** — following the exact `lib.rs` (client) + `main.rs` (server) crate convention used in `xous-core/services/*`.

`dabaoski-*` names the project packages and binaries. `dabao-*` names the reusable board services and platform IPC. The Xous service lookup strings (`_baosk …_`), keystore domains, key-derivation labels, and persisted data encodings retain their existing values for compatibility.

## Service Topology

```
                        (USB Host: CTAPHID 64B reports)
                                      │
                             ┌────────▼────────┐
                             │    usb-bao1x    │  (base Xous OS service)
                             └────────┬────────┘
                                      │ IPC (u2f_*)
                      ┌───────────────▼────────────────┐
                      │        dabaoski-ctap-svc       │   Untrusted USB/CBOR parser
                      │  (opensk::Ctap<DabaoskiEnv> +  │   + ES256/ES384/Ed25519
                      │   CTAPHID worker thread)       │
                      └──┬──────────┬──────────┬───────┘
                         │          │          │
     IPC (max_conns=1)   │          │ IPC      │ IPC (max_conns=1)
          ┌──────────────▼───┐  ┌───▼──────┐  ┌▼────────────────────┐
          │dabaoski-store-svc│  │ hal/trng │  │dabaoski-presence-svc│
          │  RRAM KV store   │  │ ticktimer│  │ GPIO/BIO button +   │
          │  slots 128..1536 │  │ log      │  │ WS2812 wink LED     │
          └────────┬─────────┘  └──────────┘  └─────────────────────┘
                   │ IPC (read_app_key / write_app_key / wrap_key)
          ┌────────▼────────┐
          │    keystore     │  (base Xous OS service owning Reram + ROOT_SEED)
          └─────────────────┘
```

### Why These Three Services?

| Service / Crate | Owned Resource / Responsibility | Isolation Gain |
| --- | --- | --- |
| [`dabaoski-store-svc`](dabaoski-store-svc/README.md) | Exclusive writer over Dabao RRAM app slots `128..1536` (44 KiB) + `keystore` wrapping (`domain = "baosk-store-v1"`) | Prevents multi-process slot corruption; isolates RRAM layout/compaction and storage wrapping key (`max_conns = Some(1)`). |
| [`dabaoski-presence-svc`](dabaoski-presence-svc/README.md) | Physical confirmation input (GPIO button or BIO captouch) + WS2812 LED wink/prompt | Isolates hardware I/O and pushes event-driven callbacks to `dabaoski-ctap-svc`'s local SID (`max_conns = Some(1)`). |
| `dabaoski-crypto-svc` | Isolated ES256/ES384 keygen & signing, ECDH, hardware RISC-V `Zkn` AES-256, `GetRandom`, opaque wrapped key handles (`domain = "baosk-crypto-v1"`) | Zero raw ES256/ES384 private keys or crypto tables ever enter `dabaoski-ctap-svc` (`max_conns = Some(1)`). |
| [`dabaoski-ctap-svc`](dabaoski-ctap-svc/README.md) | Owns the `usb-bao1x` FIDO HID endpoint (PID-bound) and runs `opensk::Ctap<DabaoskiEnv>` | Confines untrusted host CBOR/CTAPHID parsing to an unprivileged process with narrow IPC capabilities. |
| [`dabaoski-xous-sha2`](dabaoski-xous-sha2/README.md) *(lib)* | Xous-safe Baochip-1x SCE ComboHash hardware SHA-256 / SHA-384 / SHA-512 (`digest 0.11`) | Ready for single-owner MMIO use inside `dabaoski-crypto-svc` once verified on Dabao silicon. |

*(See [`docs/XOUS_ARCHITECTURE.md`](../docs/XOUS_ARCHITECTURE.md) for the full microkernel trust-boundary analysis, event-driven presence SID design, and how a 4th isolated `dabaoski-crypto-svc` fits inside stock Dabao's 872 KiB `APP_RRAM_LEN` via `panic = "abort"` without forking upstream-signed `xous-core`.)*

## Building & Packaging Multi-ELF `apps.uf2`

For the full verified build, flashing, udev, serial console, and CTAPHID testing runbook, see **[`docs/BUILD_AND_FLASH.md`](../docs/BUILD_AND_FLASH.md)**.

`xous-app-uf2` natively accepts **multiple `--elf` arguments** (`tools/src/bin/xous-app-uf2.rs`), packaging all three Xous services into a single detached `apps.uf2`:

```bash
# One-time setup (pinned to 1.100.1 in services/rust-toolchain.toml)
rustup toolchain install 1.100.1
rustup target add --toolchain 1.100.1 riscv32imac-unknown-none-elf
cargo +1.100.1 install xous-tools

# Mode A: Milestone 1 CTAPHID bring-up (INIT + PING)
cargo +1.100.1 build \
  --manifest-path services/Cargo.toml \
  --release \
  --target riscv32imac-unknown-xous-elf \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-ctap-svc/ctap-bringup,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao

# Mode B: Full OpenSK CTAP2.1 + ES256 + ES384
cargo +1.100.1 build \
  --manifest-path services/Cargo.toml \
  --release \
  --target riscv32imac-unknown-xous-elf \
  --no-default-features \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao

# Package all 3 services into one apps.uf2
xous-app-uf2 \
  --elf services/target/riscv32imac-unknown-xous-elf/release/dabaoski-store-svc \
  --elf services/target/riscv32imac-unknown-xous-elf/release/dabaoski-presence-svc \
  --elf services/target/riscv32imac-unknown-xous-elf/release/dabaoski-ctap-svc
```

### Measured Dabao 872 KiB `APP_RRAM_LEN` Footprint

On Dabao (`libs/bao1x-api/src/offsets/dabao.rs`), the detached application RRAM segment is **`0xDA000` + `768 B` sigblock = `893,696 B` (`872.75 KiB`)**. With `opt-level = "z"`, `lto = true`, `codegen-units = 1` (and default `panic = "unwind"`):

- **Mode A (`ctap-bringup`):** `422,656 B` (`412.75 KiB`, ~47.7% used with SLH-DSA sig) — **~456 KiB headroom**.
- **Mode B (full OpenSK `es384`):** `738,048 B` (`720.75 KiB`, ~83.0% used with SLH-DSA sig) — **~148 KiB headroom** (reclaimable to ~276 KiB via `panic = "abort"`).

See [`docs/BUILD_AND_FLASH.md`](../docs/BUILD_AND_FLASH.md#4-measured-sizes--dabao-872-kib-app_rram_len-budget-analysis) for the complete per-service breakdown and when to use a custom integrated `xous-core` image (`baosk-kg6`).
