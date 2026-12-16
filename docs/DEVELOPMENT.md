# `Dabaoski` Development, Emulation, and Hardware-in-the-Loop (HIL) Flows

`Dabaoski` is structured so **95%+ of logic can be developed and tested on `x86_64` in under a second**, binary budgets and hardware instruction emission can be verified without a board, and physical Dabao flashing/verification runs in a repeatable ~10-second loop over a single USB-C cable.

---

## Architecture of Host Emulation vs. Real Hardware

Every hardware or Xous OS dependency in `Dabaoski` sits behind a pure-Rust trait in `crates/`, while the thin Xous service binaries in `services/` plug in real Baochip-1x adapters:

| Subsystem | Pure-Rust Trait / Core (`crates/`) | Host Emulation / Simulator | Real Dabao Xous Adapter (`services/`) |
| --- | --- | --- | --- |
| **RRAM Storage** | `SlotBackend`, `RramPageStorage<B>`, `RramKvStore<B>`, `EncryptedPersist<P, R>` | `MemSlotBackend` (exact 32 B slot geometry, 22×2048 B pages = 44 KiB, write-count & power-cut injection) | `DabaoKeystoreBackend` (`keystore::Keystore::read_app_key`/`write_app_key` on slots `128..1536`) |
| **Chip-Bound KDF** | `AesParBlockOracle`, `derive_wrapping_key` | Deterministic software AES-256 mock + fault-injection mocks (`ZeroKey`, `Identity`, `Degenerate`) | `DabaoKeystoreOracle` (`Keystore::new_key` + `ParBlock` `encrypt_blocks`) |
| **Hardware SHA-2** | `ComboHashRegs`, `ComboHashDriver<R>` (`services/dabaoski-xous-sha2`) | `MockComboHashRegs` (register-accurate Baochip-1x SCE ComboHash CSR + SRAM state machine) | `XousComboHashRegs` (two 4 KiB Sv32 MMIO pages `0x4002_b000` + `0x4002_0000`) |
| **Crypto Vault & IPC Wire** | `CryptoVault<C, R, H>`, `CryptoTransport`, fixed binary wire codecs | In-process `LocalVaultTransport` exercising the **exact same wire byte codecs** as Xous IPC | `dabaoski-crypto-svc` over native Xous `Message::MutableBorrow(MemoryMessage)` + Zkn AES-256 + HW ComboHash |
| **USB CTAPHID** | `FidoTransport`, `BringupResponder` | `MockTransport` (64 B HID packet queues, cancellation injection, keepalive capture) | `EventUsbTransport` over `usb-bao1x` blocking `u2f_wait_incoming()` + `u2f_send()` |
| **User Presence & LED** | `PresenceHardware`, `PresenceStateMachine<H>`, `CaptouchFilter`, `GpioLogic`, `LedStateMachine` | `SimulatedHardware`, `AutoAcceptHardware`, `PendingHardware` | `BarePresenceHardware` (`PB12` captouch, default), `BioPresenceHardware` (`PB1`/`PB5`), or `GpioPresenceHardware` (`IoxHal`) in `dabaoski-presence-svc` |
| **Entropy & Clock** | `EntropySource`, `CheckedEntropy<E>`, `ClockProvider` | `TestEntropy`, `ManualClock` (deterministic ms advancement for timeouts & keepalives) | `dabaoski-xous-trng` (`"_TRNG manager_"` IPC + CRNGT) & `ticktimer::Ticktimer` |

Because the host tests exercise **real OpenSK (`google/OpenSK` with merged ES384 PR #850), real `wasefire-store` over simulated 32 B RRAM slots, real ChaCha20-Poly1305 AEAD, real wire serialization, and register-accurate ComboHash simulation**, the only things that cannot be caught on `x86_64` are silicon/OS-specific behaviors (e.g., upstream `xous-app-uf2` offsets, `usb-bao1x` timeout bugs, `xous-ipc::Buffer` `used == 0`, and fresh RRAM non-`0xFF` contents).

---

## Tier 1 — Fast Host Test & Emulation Loop (`< 1s`, No Hardware)

```bash
# 1. Default workspace unit + E2E CTAP2.1 + encrypted RRAM reboot tests (78 tests)
cargo test --workspace

# 2. Test opt-in feature suites (Ed25519/OpenSSH, largeBlobs, CTAP 2.2, vendor commands, ML-DSA)
cargo test -p dabaoski-crypto --features ed25519,ml-dsa
cargo test -p dabaoski-env --features ed25519,large-blobs-4k,ctap22-hmac-secret-mc,ctap22-pin-complexity,ctap22-third-party-payment,vendor-telemetry,vendor-provisioning,vendor-raw-sign

# 3. Hardware ComboHash register-level mock + NIST FIPS 180-4 / RFC 4231 / RFC 5869 KATs
cargo test --manifest-path services/dabaoski-xous-sha2/Cargo.toml

# 4. Clippy + formatting check
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

---

## Tier 2 — RV32IMAC Cross-Compile, Packaging & Budget Check (`~4s`, No Hardware)

Requires Rust `1.100.1` + prebuilt `riscv32imac-unknown-xous-elf` sysroot (see [BUILD_AND_FLASH.md](BUILD_AND_FLASH.md#1-prerequisites--verified-toolchain-setup)).

```bash
# Build all 4 isolated Xous services (full OpenSK CTAP2.1, HW ComboHash + Zkn AES)
SKIP_TOOLKIT_INSTALL=1 CARGO_PROFILE_RELEASE_PANIC=abort \
cargo +1.100.1 build \
  --manifest-path services/Cargo.toml \
  --release \
  --target riscv32imac-unknown-xous-elf \
  --no-default-features \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao

# Package all 4 ELFs with exact multi-ELF alignment (--detached-offset 2494464) + PQ SLH-DSA signature
# (Run from your matching xous-core@ce9a96e16 build checkout, e.g. $XOUS_CORE)
mkdir -p /tmp/Dabaoski-out
"$XOUS_CORE/target/debug/xous-create-detached-app" /tmp/Dabaoski-out/app-presign.img \
  --detached-offset 2494464 \
  --inif "$PWD/services/target/riscv32imac-unknown-xous-elf/release/dabaoski-store-svc" \
  --inif "$PWD/services/target/riscv32imac-unknown-xous-elf/release/dabaoski-presence-svc" \
  --inif "$PWD/services/target/riscv32imac-unknown-xous-elf/release/dabaoski-crypto-svc" \
  --inif "$PWD/services/target/riscv32imac-unknown-xous-elf/release/dabaoski-ctap-svc"

(
  cd "$XOUS_CORE"
  ./target/release/xous-sign-image \
    --kernel-image /tmp/Dabaoski-out/app-presign.img \
    --kernel-key devkey/dev.key \
    --kernel-output /tmp/Dabaoski-out/apps.img \
    --min-xous-ver v0.9.8-791 \
    --sig-length 768 \
    --with-jump \
    --bao1x \
    --function-code app \
    --pq-key devkey/dev-pq.key \
    --pq-key-cache devkey/dev-pq.cache
)

# Offline sanity check: verify all 4 IniF tags map to non-zero bytes in RRAM
python3 scripts/dabao_flash.py verify /tmp/Dabaoski-out/apps.uf2
```

### Checking Symbol Isolation & Stack Frames Without Hardware

```bash
# Confirm zero p256/p384/aes symbols leaked into untrusted dabaoski-ctap-svc
llvm-nm services/target/riscv32imac-unknown-xous-elf/release/dabaoski-ctap-svc | grep -E "p256|p384|aes::" || echo "CLEAN"

# Confirm zero software sha2:: symbols in default HW ComboHash dabaoski-crypto-svc
llvm-nm services/target/riscv32imac-unknown-xous-elf/release/dabaoski-crypto-svc | grep "sha2::" || echo "CLEAN"

# Confirm hardware RISC-V Zkn aes32* instruction emission in dabaoski-crypto-svc
llvm-objdump -d services/target/riscv32imac-unknown-xous-elf/release/dabaoski-crypto-svc | grep -c "aes32"
```

---

## Tier 3 — Repeatable Dabao Hardware-in-the-Loop (HIL) Loop (`~10s`)

### How Timing Is Measured

We measure latency at **two layers**:
1. **On-device (`ticktimer::Ticktimer::elapsed_ms()`):** `1 ms`-resolution Xous kernel monotonic millisecond counter used inside `dabaoski-store-svc` and `dabaoski-ctap-svc` to time RRAM `write_app_key`/`read_app_key`, `keystore` `ParBlock` KDF, and `u2f_wait_incoming_timeout` probes directly on RV32IMAC (reported over USB CDC-ACM via `hw-serial-ctl`).
2. **Host-side end-to-end (`time.monotonic()` in [`scripts/ctap_verify.py`](../scripts/ctap_verify.py)):** Measures full wall-clock USB HID round-trip latency (host kernel `hidraw` -> USB framing -> Xous IPC across all 4 services -> crypto/RRAM -> USB response -> host verification).

### One-Button-Free Automated Dev Cycle (`hw-serial-ctl`)

When iterating on Dabao over USB without a UART cable on `PB13/PB14`, add opt-in feature `dabaoski-ctap-svc/hw-serial-ctl` (and optionally `dabaoski-presence-svc/dev-auto-presence` when running hands-free automated tests without touching `PB12`):

```bash
# 1. If Dabao is already running a `hw-serial-ctl` image, reboot straight into boot1 (1d50:6196)
python3 scripts/dabao_flash.py reboot

# 2. Flash apps.uf2 over /dev/ttyACM0 (~3-4s at ~800 blk/s, every 256B block verified)
python3 scripts/dabao_flash.py flash /tmp/Dabaoski-out/apps.uf2

# 3. Boot Xous (1d50:6197)
python3 scripts/dabao_flash.py cmd boot 0.5
sleep 3.5

# 4. Read buffered startup & RRAM stats transcript over USB CDC-ACM
python3 scripts/dabao_flash.py status

# 5. Inspect with standard libfido2 tools
fido2-token -L
fido2-token -I /dev/hidrawX

# 6. End-to-end CTAP2.1 ES256 & ES384 MakeCredential + GetAssertion + Reboot Persistence
python3 scripts/ctap_verify.py ctap2-make /tmp/Dabaoski-creds.json
python3 scripts/dabao_flash.py reboot
python3 scripts/dabao_flash.py cmd boot 0.5
sleep 3.5
python3 scripts/ctap_verify.py ctap2-assert /tmp/Dabaoski-creds.json
```

> **Production builds:** Always omit `hw-serial-ctl`, `hw-timeout-verify`, `hw-slot128-verify`, and `dev-auto-presence` when building release firmware — all four are strictly opt-in and emit zero code when disabled.

---

## How `Dabaoski` Uses Xous OS IPC

All inter-service communication in `Dabaoski` runs over **native Xous OS microkernel IPC**:
- **Service discovery & capability sealing:** `xous_names::XousNames::register_name(..., Some(1))` and `request_connection_blocking(...)`.
- **Scalar IPC:** `xous::send_message` with `Message::BlockingScalar` / `Message::Scalar` (`Init`, `Remove`, `Reset`, `PresenceOpcode`, local-SID `PresenceEvent` callbacks).
- **Page-lent memory IPC:** `xous::send_message(conn, Message::MutableBorrow(MemoryMessage { ... }))` and `xous::receive_message(sid)` for variable-length payloads (`Find`, `Insert`, `ListKeys`, `Stats`, and all `dabaoski-crypto-svc` vault operations).

Why `dabaoski-store-svc` and `dabaoski-crypto-svc` wrap `xous::MemoryRange` directly instead of `xous_ipc::Buffer`:
- `xous_ipc::Buffer` is an **`rkyv` serialization wrapper** built on top of the exact same `Message::MutableBorrow(MemoryMessage)` syscall. Every `xous-core` service using `xous_ipc::Buffer` serializes structs via `rkyv` (`Buffer::into_buf` / `Buffer::replace`), which sets `Buffer.used`.
- `Dabaoski` deliberately uses compact fixed-layout little-endian binary codecs (`<= 4 KiB`, zero `rkyv` codegen) to stay well inside Dabao's 872 KiB `APP_RRAM_LEN` budget. Using a small local `Buffer` wrapper over `xous::syscall::map_memory` + `Message::MutableBorrow(MemoryMessage)` uses the **exact same Xous OS IPC syscall**, avoids `xous_ipc::Buffer::new`'s `used == 0` pitfall, eliminates unused `rkyv` overhead, and volatile-scrubs lent crypto pages before `unmap_memory` on `Drop`.
