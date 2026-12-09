# Xous Microkernel Architecture for `baosk`

This document frames how `baosk` uses the **Xous microkernel** on Baochip Dabao (Baochip-1x / RV32IMAC), where we are already leveraging Xous effectively, where we can go further, and how our process topology fits within stock **upstream-signed** Xous firmware.

---

## 1. Current Service Topology & Trust Boundaries

Rather than shipping a monolithic authenticator binary, `baosk` splits responsibilities across isolated Xous processes using the same dual `lib.rs` (client) + `main.rs` (server) crate structure as `xous-core/services/*`:

```
                     (Untrusted USB Host: 64-byte CTAPHID)
                                      │
                             ┌────────▼────────┐
                             │    usb-bao1x    │  Base Xous OS (upstream-signed)
                             └────────┬────────┘
                                      │ IPC (PID-bound FIDO HID)
                      ┌───────────────▼────────────────┐
                      │         baosk-ctap-svc         │  Untrusted CTAPHID/CBOR
                      │   opensk::Ctap<BaoskEnv<...>>  │  protocol state machine
                      └──┬──────────┬──────────┬───────┘
                         │          │          │
     IPC (max_conns=1)   │          │ OS IPC   │ IPC (max_conns=1)
          ┌──────────────▼──┐   ┌───▼──────┐  ┌▼────────────────────┐
          │ baosk-store-svc │   │ hal/trng │  │ baosk-presence-svc  │
          │  RRAM KV store  │   │ ticktimer│  │ GPIO/BIO button +   │
          │  wasefire-store │   │ log      │  │ WS2812 wink LED     │
          │  ChaCha20-P1305 │   └──────────┘  └─────────────────────┘
          └────────┬────────┘
                   │ IPC (read/write_app_key + ParBlock AesOracle)
          ┌────────▼────────┐
          │    keystore     │  Base Xous OS (owns Reram + ROOT_SEED)
          └─────────────────┘
```

### What We Are Doing Well in Xous

1. **Deliberate Privilege & Hardware Separation:**
   - `baosk-ctap-svc` owns the untrusted USB/CBOR attack surface (`usb-bao1x` binds FIDO HID to its PID) and has no direct access to RRAM slots, `keystore`, or GPIO/BIO hardware.
   - `baosk-store-svc` is the sole writer/compactor over Dabao RRAM app slots `128..1536` (44 KiB) and holds the chip-bound `WrappingKey` in its own MMU address space.
   - `baosk-presence-svc` owns physical user-confirmation inputs and visual wink/prompt indicators, isolating hardware confirmation from USB/CBOR parsing bugs.
2. **Xous Capability Sealing (`max_conns = Some(1)`):**
   - Both `baosk-store-svc` (`_baosk rram kv store_`) and `baosk-presence-svc` (`_baosk user presence_`) register with `xous_names.register_name(..., Some(1))`. Once `baosk-ctap-svc` connects at boot (`request_connection_blocking` also provides clean startup ordering), the nameserver refuses any additional clients.
3. **Working *With* Base Xous OS Services (and Upstream Audit Mitigations):**
   - We reuse `usb-bao1x`, `keystore`, `bao1x-hal-service`, `xous-ticktimer`, `xous-log`, and `xous-names` instead of contesting hardware CSRs or IRQs.
   - Auditing `xous-core@ce9a96e16` caught and mitigated two subtle upstream gaps in our wrappers:
     - `keystore`'s `AesBlockType::SingleBlock` encrypts a by-value copy and returns plaintext (`services/keystore/src/platform/baosec/store.rs:394–400`), so `baosk-store-svc` uses `AesBlockType::ParBlock` (16-block `encrypt_blocks`) + runtime `ZeroKey`/`IdentityOracle`/`DegenerateOutput` checks.
     - `bao1x-hal-service`'s Dabao `Trng` (`dabao.rs`) has no stuck-output check on `xous::create_server_id()`, so both `baosk-ctap-svc` and `baosk-store-svc` perform startup raw kernel TRNG probes and wrap all draws in `CheckedEntropy` (continuous 32-byte CRNGT + volatile scrubbing).
4. **Single-Page Zero-`rkyv` Memory Messages:**
   - Xous memory messages lend 4 KiB pages between address spaces. `baosk-store/src/api.rs` uses fixed-size little-endian wire buffers (`≤ 1,029 B`) that fit in one Xous page without pulling `rkyv` bloat into every service.
5. **Synchronous Blocking Worker Thread (No Fake Async Runtime):**
   - OpenSK's `UserPresence` is synchronous/blocking; running `opensk::Ctap` in a dedicated Xous thread lets the Xous kernel preemptively schedule sibling services without pulling an async executor into RV32IMAC flash/RAM.

---

## 2. Staying on Upstream-Signed Xous vs. Forking `xous-core` (`baosk-kg6`)

An important security trade-off on Baochip-1x:
- Stock `loader.uf2` and `xous.uf2` are built and signed upstream by Baochip/Betrusted (dual Ed25519 + SLH-DSA-SHA2-128-24 PQ boot chain). Replacing `xous.uf2` with a self-built developer image puts the board into developer mode (erasing factory secrets and forfeiting upstream-signed OS updates / boot-chain trust unless you maintain your own full OS build and signing lifecycle).
- **Good news from our RV32IMAC measurements:** We do **not** need a custom `xous-core` fork to run a multi-service `baosk`!

### Dabao Detached App RRAM Budget (`APP_RRAM_LEN = 872.75 KiB`)

| Configuration | RRAM Payload (incl. SLH-DSA sig) | Free Headroom |
| --- | ---: | ---: |
| 3 services (`ctap-bringup`, `panic = "unwind"`) | 416.5 KiB | **456.2 KiB** |
| 3 services (full OpenSK `es384`, `panic = "unwind"`) | 724.5 KiB | **148.2 KiB** |
| 3 services (full OpenSK `es384`, `panic = "abort"` — reclaims ~128 KiB unwind tables) | ~596.5 KiB | **~276 KiB** |
| **Projected 4 services** (+ isolated `baosk-crypto-svc`, `panic = "abort"`) | **~690–710 KiB** | **~160–180 KiB** |

*(Moving `p256`/`p384`/`aes`/`hmac`/`hkdf`/`sha2` into `baosk-crypto-svc` relocates ~180–220 KiB of crypto code out of `baosk-ctap-svc` rather than duplicating it, paying mainly the ~90–100 KiB base Rust `std` footprint of the 4th ELF — and optional `--cfg aes_backend_soft="compact"` / `--cfg sha2_backend_soft="compact"` gives even more headroom.)*

---

## 3. Architectural Upgrades Roadmap

### Upgrade A — Event-Driven User Presence via Local Xous Server SID (`baosk-xqj.2`)
Currently `baosk-ctap-svc` polls `PresenceOpcode::Poll` in a loop. Because Xous has no POSIX `select()` across two blocking `send_message` calls from one thread, the idiomatic Xous way to multiplex **physical button/captouch interrupts** AND **incoming USB `CTAPHID_CANCEL` packets** is:
- Create a small **local Xous server SID** inside `baosk-ctap-svc` (acting as a single event queue).
- Register a scalar callback hook with `baosk-presence-svc` (mirroring `usb-bao1x`'s `register_u2f_observer` pattern) so GPIO/BIO interrupts push `PresenceConfirmed` / `PresenceDeclined` directly into `baosk-ctap-svc`'s local SID.
- Have a dedicated USB RX helper thread forward incoming 64-byte reports into that same local SID, and replace the startup `tt.sleep_ms(500)` with clean USB readiness handling.
- Result: zero busy-polling, immediate wake on either touch or `CTAPHID_CANCEL`, and clean keepalive (`0xBB`) pacing.

### Upgrade B — Isolated Signing & Key Vault Service: `baosk-crypto-svc` (`baosk-uyc.2`)
Currently `baosk-ctap-svc` unwraps and signs with ES256 and ES384 private keys in the same address space that parses untrusted host CBOR.

OpenSK's `api::crypto` and `api::key_store` traits give us a remarkably clean zero-fork isolation seam:
- **Opaque Wrapped Key Handles:** OpenSK calls `SecretKey::export() -> Vec<u8>` to persist a key and passes those exact bytes back to `SecretKey::import(bytes)` — OpenSK **never inspects the raw scalar bytes**.
- Inside `baosk-crypto-svc` (registered with `max_conns = Some(1)`):
  - `baosk-crypto-svc` derives its own chip-bound domain key via `keystore` (`ParBlock` `AesOracle`, domain `"baosk-crypto-v1"` — separate from `"baosk-store-v1"`!).
  - `GenerateKey(ES256 | ES384)` generates the key inside `baosk-crypto-svc` using `CheckedEntropy`, returns the public key coordinates + an **AEAD-wrapped opaque key handle** (`export()` bytes).
  - `Sign(handle, msg_hash)` unwraps the handle inside `baosk-crypto-svc`, computes the ECDSA signature, zeroizes the scalar immediately, and returns only the DER signature over Xous IPC.
  - `Ecdh` (for ClientPIN v1/v2) and `KeyStore` PIN-hash / `cred_random` operations can live in `baosk-crypto-svc` too so neither credential private keys nor master wrapping keys ever enter `baosk-ctap-svc`'s address space!
- **Security payoff:** Even a memory-disclosure or RCE bug in USB/CBOR parsing cannot exfiltrate raw ES256/ES384 private keys.

### Upgrade C — Binary Density & Hardening
- Switch `services/Cargo.toml` to `panic = "abort"` (with an optional debug profile keeping unwind when debugging panics over serial), immediately reclaiming ~128 KiB of RRAM.
- Evaluate making `baosk-presence-svc` thinner (or `no_std`) if future ML-DSA (`baosk-uyc.1`) needs additional RRAM space inside stock 872 KiB `APP_RRAM_LEN`.
- Keep `baosk-kg6` (custom `xous-core` image) strictly optional for future scenarios that genuinely need OS-level changes (e.g., PID-enforced `keystore` slot partitioning, stripping keyboard HID/CDC serial from `usb-bao1x`, or multi-megabyte PQC firmware).
