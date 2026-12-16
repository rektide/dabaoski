# Upstream Issues & Candidate Fixes

Living tracker of bugs, footguns, and enhancement candidates discovered in upstream dependencies (`betrusted-io/xous-core`, `xous-tools`, `xous-ipc`) during `Dabaoski` development, code audits, and physical Baochip-1x **Dabao** (`X6PKYD`) hardware verification.

**Pinned baseline:** `betrusted-io/xous-core @ ce9a96e16c18aaff69a3a17635c177c3e4026df6` (`xous-tools 0.1.2` crates.io / `0.1.3` in-tree, `xous-ipc 0.10.12`).

---

## Summary Table

| ID | Upstream Repo / Crate | Severity | Status | Verified On | `Dabaoski` Workaround |
| --- | --- | :---: | --- | --- | --- |
| **UP-1** | `xous-core` (`tools`: `xous-app-uf2`, `xous-create-detached-app`, `xous_arguments`) | **Critical** | Open upstream | Dabao `X6PKYD` | Pass `--detached-offset 2494464` (`+0x1000`) to `xous-create-detached-app` + `xous-sign-image` |
| **UP-2** | `xous-core` (`tools/src/bin/xous-app-uf2.rs`) | High | Open upstream | Host build (`1.100.1`) | Use `xous-create-detached-app` + `xous-sign-image` instead of in-tree `xous-app-uf2 0.1.3` |
| **UP-3** | `xous-core` (`services/usb-bao1x`) | **High** | Open upstream | Dabao `X6PKYD` | Dedicated blocking `u2f_wait_incoming()` RX thread + `mpsc::recv_timeout` (`dabaoski-ctap-svc`) |
| **UP-4** | `xous-core` (`services/keystore`) | **High** | Open upstream | Code audit + Dabao `X6PKYD` | Use `AesBlockType::ParBlock` (`encrypt_blocks`) + runtime `ZeroKey`/`IdentityOracle`/`DegenerateOutput` checks |
| **UP-5** | `xous-core` (`services/keystore` `aes_kwp`) | Medium | Open upstream | Code audit | Avoid `aes_kwp` for multi-domain isolation; derive per-domain keys via `ParBlock` `AesOracle` |
| **UP-6** | `xous-core` (`services/bao1x-hal-service` Dabao TRNG) | Medium | Open upstream | Code audit + Dabao `X6PKYD` | Wrap OS `"_TRNG manager_"` IPC in `CheckedEntropy` (32 B FIPS-style CRNGT) + startup probes |
| **UP-7** | `xous-core` (`xous-ipc 0.10.12` `Buffer::new`) | Medium | Open upstream | Dabao `X6PKYD` | Use direct page-aligned `xous::MemoryRange` buffers with volatile-scrub on drop |
| **UP-8** | `xous-core` (`tools/src/sign_image.rs`) | Low | Open upstream | Host build (`1.100.1`) | Create local annotated tag (e.g. `git tag -a v0.10.2`) or set `CI=1` when building from tagless checkouts |
| **UP-9** | `xous-core` (`services/usb-bao1x` / `xous-log` / Dabao UX) | Enhancement | Open upstream | Dabao `X6PKYD` | Opt-in `hw-serial-ctl` USB CDC-ACM diagnostic & software-reboot helper in `dabaoski-ctap-svc` |
| **UP-10** | `xous-core` (`services/usb-bao1x`, `services/usb-device-xous`) | **High** | Open upstream | Code audit (`ce9a96e16`) | `signal-scroll-lock` OFF by default with startup warning; host-side `dabaoski-monitor watch --scroll-lock` drives Linux sysfs Scroll Lock LEDs over serial on stock `xous.uf2` |

---

## Detailed Issues & Candidate Fixes

### UP-1: Multi-ELF Detached `apps.uf2` Off-By-`0x1000` `IniF.load_offset` Bug

- **Location:**
  - `tools/src/xous_arguments.rs:81–90` (`XousArguments::finalize`) and `:162–207` (`XousArguments::write`)
  - `tools/src/bin/xous-app-uf2.rs:130–132` (`xous-tools 0.1.2`: `:87–89`)
  - `tools/src/bin/xous-create-detached-app.rs:51–56`
- **Symptom (verified on Dabao `X6PKYD`):**
  - When bundling 4 ELFs (`dabaoski-store-svc`, `dabaoski-presence-svc`, `dabaoski-crypto-svc`, `dabaoski-ctap-svc`) into `apps.uf2` with `xous-app-uf2`, the image passes signature verification and Xous boots cleanly, **but none of the 4 detached services execute**.
- **Root Cause:**
  1. `XousArguments::finalize()` initializes `running_offset` using `align_size_up(self.len(), 0) + detached_offset` — rounding the `XArg` header size up to `0x1000` (page 1) unconditionally.
  2. `XousArguments::write()`, however, starts payload padding from the actual stream position `pos = self.len()` (NOT `align_size_up(self.len(), 0)`):
     `pad_len = align_size_up(pos, arg.alignment_offset()) - pos`.
  3. For a **single-ELF** detached app, `self.len()` is `0x84` (132 B) `<= 0x118` (`alignment_offset`), so `write()` places ELF 0 on **page 0 (`0x6030_0118`)** while `finalize()` assumed page 1 (`0x6030_1118`). Both `xous-create-detached-app.rs:55` and `xous-app-uf2.rs:131` added a `- 0x1000` fudge factor (`// why the 0x1000 "fudge" ... I can't remember why`) to cancel that discrepancy.
  4. For a **multi-ELF** detached app (4 ELFs), `self.len()` grows to `0x1A8` (424 B) `> 0x114`, so `write()` naturally advances ELF 0 onto **page 1 (`0x6030_1114`)**. Because the `- 0x1000` fudge factor is still subtracted, `IniF.load_offset` becomes `0x0026_0114` (`cfg.base_addr 0x600A_0000 + 0x26_0114 = 0x6030_0114`), mapping every detached ELF **4,096 bytes too low** into the zero-padded `XArg` page.
- **Candidate Upstream Fixes:**
  - **Option A (recommended — make `finalize()` and `write()` use the exact same math):**
    1. In `XousArguments::finalize()`, start `running_offset` at `self.len() as usize + self.detached_offset.unwrap_or(0) as usize` (matching `write()`'s starting `pos = self.len()`), **or** explicitly pad `write()` to `align_size_up(self.len(), 0)` before writing payloads so `XArg` always occupies a dedicated 4 KiB page.
    2. Remove the `- 0x1000` subtraction in `xous-create-detached-app.rs:55` and `xous-app-uf2.rs:131` (pass the true `APP_RRAM_START - KERNEL_START = 0x26_0000`).
    3. Extend the `IniS` alignment assertion in `XousArguments::write()` (`:177–204`) to assert `IniF` as well:
       ```rust
       assert_eq!(
           arg.load_offset() as u64,
           (w.stream_position()? - header_offset) + self.detached_offset.unwrap_or(0) as u64,
           "IniF load_offset diverged from physical stream position"
       );
       ```
  - **Option B (minimal):** Only pad `write()` to `align_size_up(self.len(), 0)` and drop `- 0x1000`. Note: adds up to 4 KiB to tiny single-ELF detached apps, so Option A (starting `finalize()` from `self.len()` + removing `- 0x1000`) saves 4 KiB for small apps AND is exact for all `XArg` sizes.

---

### UP-2: `xous-app-uf2` `0.1.3` Fails to Compile in `xous-core@ce9a96e16`

- **Location:** `tools/src/bin/xous-app-uf2.rs:161, 162, 178`
- **Symptom:** Running `cargo build --release -p xous-tools --bin xous-app-uf2` fails with 3 compile errors:
  1. Line 161: `cannot find type Params in this scope` (imported `slh_dsa::Sha2_128_24` on line 11 without `type Params = Sha2_128_24;`).
  2. Line 162: `cannot find function die in this scope`.
  3. Line 178: `swap_buffer.encrypt_to(...)` called with 5 arguments; `SwapWriter::encrypt_to` (`tools/src/swap_writer.rs:108`) now takes 6 arguments (added `pq_private_key`).
- **Candidate Upstream Fix:**
  - Add `type Params = Sha2_128_24;` (or use `SigningKey::<Sha2_128_24>`), replace `die(...)` with `return Err(...into())`, pass the PQ signing key argument to `swap_buffer.encrypt_to(...)`, and add `cargo check -p xous-tools --bins` to CI so `xous-app-uf2` cannot drift when `xous-sign-image` / `swap_writer` evolve.

---

### UP-3: `usb_bao1x::UsbHid::u2f_wait_incoming_timeout` Inverted Comparison & Pump Ordering Race

- **Location:** `services/usb-bao1x/src/main.rs:204` and `:371–392`
- **Symptom (empirically verified on Dabao `X6PKYD`):**
  - Calling `usb.u2f_wait_incoming_timeout(250)` with no host USB traffic returns `Err(xous::Error::Timeout)` in **`0–1 ms`** (3/3 probes). Calling it in a loop spins the CPU at 100%.
- **Root Cause:**
  1. Line 372 sets `target = tt.elapsed_ms() + to` (`target > now`).
  2. Line 204 checks:
     ```rust
     if tt_lsb >= (now as u32) || (now as u32) - tt_lsb > MAX_TIMEOUT_LIMIT_MS
     ```
     The comparison is **inverted**: `tt_lsb >= (now as u32)` is immediately `true` before any time has elapsed, so the timeout thread fires `Opcode::U2fRxTimeout` right away. (Furthermore, `(now as u32) - tt_lsb` risks integer underflow in checked arithmetic.)
  3. Lines 378–391 send `TimeoutOp::Pump` to the timeout thread **before** storing `fido_listener = msg_opt.take()`, creating an unnecessary ordering hazard if preemption/scheduling changes.
  4. `to_run` is never cleared on normal `IrqFidoRx` wake, so a stale timer can still fire `U2fRxTimeout` against a *subsequent* `U2fRxDeferred` call.
- **Candidate Upstream Fix:**
  1. Store full `u64` target time (or signed wrapping delta `(now as u32).wrapping_sub(tt_lsb) as i32 >= 0`, avoiding both inversion and 49-day `u32` rollover bugs):
     ```rust
     // Using wrapping signed difference (valid for all timeouts < 2^31 ms):
     let expired = (now as u32).wrapping_sub(tt_lsb) as i32 >= 0;
     ```
     (Or store `AtomicU64` / two `AtomicU32`s or send `target` inside the `Pump` scalar args `(target_lo, target_hi, generation)` — passing a monotonic `generation: usize` in `Pump` and `U2fRxTimeout` eliminates stale-timeout races completely!)
  2. Assign `fido_listener = msg_opt.take();` **before** notifying `to_conn`.
  3. Clear `to_run.store(false, Ordering::SeqCst)` (and advance `generation`) whenever `IrqFidoRx` delivers a packet to `fido_listener`.

---

### UP-4: `keystore` `AesBlockType::SingleBlock` Encrypts By-Value Copy & Returns Plaintext

- **Location:** `services/keystore/src/platform/baosec/store.rs:394–400`
- **Symptom:** Calling `keystore::Keystore::encrypt_block` / `decrypt_block` (single 16-byte block) silently returns the **unmodified input plaintext**.
- **Root Cause:**
  ```rust
  AesBlockType::SingleBlock(b) => {
      match op {
          AesOpType::Decrypt => cipher.decrypt_block(&mut b.try_into().unwrap()),
          AesOpType::Encrypt => cipher.encrypt_block(&mut b.try_into().unwrap()),
      }
      aes_op.block = AesBlockType::SingleBlock(b);
  }
  ```
  `b` is `[u8; 16]` (`Copy`). `b.try_into().unwrap()` converts a **copy** of `b` into a temporary `GenericArray<u8, U16>`, encrypts/decrypts that temporary, drops it, and writes the original unmodified `b` back into `aes_op.block`. (In contrast, `ParBlock` on lines 401–415 iterates `pb.iter_mut()` using `GenericArray::from_mut_slice`, mutating in place.)
- **Candidate Upstream Fix:**
  ```rust
  AesBlockType::SingleBlock(mut b) => {
      let block = GenericArray::from_mut_slice(&mut b);
      match op {
          AesOpType::Decrypt => cipher.decrypt_block(block),
          AesOpType::Encrypt => cipher.encrypt_block(block),
      }
      aes_op.block = AesBlockType::SingleBlock(b);
  }
  ```
  Add a unit test asserting `encrypt_block(zero) != zero` and `decrypt_block(encrypt_block(pt)) == pt`.

---

### UP-5: `keystore` `aes_kwp` Ignores `domain`

- **Location:** `services/keystore/src/platform/baosec/store.rs:317–320`
- **Symptom:** `aes_kwp()` initializes `KekAes256` directly from `self.master_key` instead of expanding `HKDF-SHA256(self.master_key, kwp.domain)` the way `aes_op()` (`:387–390`) does.
- **Impact:** Distinct services/domains calling `wrap_key` / `unwrap_key` share the exact same raw KEK, defeating domain separation.
- **Candidate Upstream Fix:**
  - Derive the KEK with `HKDF-SHA256(self.master_key, kwp.domain)` (matching `aes_op`), gated behind a versioned domain or explicit opt-in if backward compatibility with existing wrapped blobs on Baosec is required.

---

### UP-6: Dabao `Trng` Lacks Continuous Stuck-Output Health Checks (CRNGT)

- **Location:** `services/bao1x-hal-service/src/trng/dabao.rs:23–65`
- **Symptom:** On Dabao, `Trng::new` and `Trng::reseed` draw raw 128-bit values from `xous::create_server_id()` without checking for all-zero, all-`0xFF`, or repeated consecutive outputs (unlike Baosec's `HwTrng` which runs health tests).
- **Candidate Upstream Fix:**
  - Add a lightweight FIPS 140-3 / NIST SP 800-90B Repetition Count Test (or 16-byte CRNGT) plus all-zero / all-ones rejection on the `create_server_id()` seed draws in `dabao.rs`, retrying or faulting closed if the kernel entropy source ever stalls.
  - Zeroize the local `seed` stack array on `Trng::new` and `Trng::reseed` exit.

---

### UP-7: `xous-ipc` `Buffer::new(len)` Initializes `used = 0` (Non-`rkyv` Raw Byte Footgun)

- **Location:** `xous-ipc-0.10.12/src/buffer.rs:31–45` and `:447–463`
- **Clarification:** Xous OS IPC itself (`xous::send_message` + `Message::MutableBorrow(MemoryMessage)` + `xous::receive_message`) works reliably. Nobody in `xous-core` hits this because every in-tree caller (`services/pddb/src/lib.rs`, `services/ipc-tests/src/tests.rs`) uses `xous_ipc::Buffer` strictly with `rkyv` (`Buffer::into_buf` or `Buffer::new` followed by `buf.replace(rkyv_struct)`), which updates `self.used`.
- **Symptom (caught on Dabao `X6PKYD`):**
  - Calling `let mut buf = xous_ipc::Buffer::new(N); buf.as_mut()` without going through `rkyv::replace()` yields a **0-length slice `&mut []`** even though a full 4 KiB page was mapped, because `Buffer::new` initializes `used: 0` and `AsMut<[u8]>` / `DerefMut` slice `&mut self.slice[..self.used]`.
  - Any service using fixed-layout binary codecs (avoiding `rkyv` code-size overhead) silently gets an empty slice from `buf.as_mut()`.
- **`Dabaoski` approach:** `dabaoski-store-svc` and `dabaoski-crypto-svc` still use native Xous OS IPC (`xous::send_message` with `Message::MutableBorrow(MemoryMessage)` — the exact same kernel syscall `xous_ipc::Buffer::lend_mut` uses), backed by a minimal page-aligned `xous::MemoryRange` wrapper that exposes `&mut [u8]` of length `len` and volatile-scrubs the page on `Drop`.
- **Candidate Upstream Fixes:**
  - **Option A:** Add an explicit `Buffer::new_raw(len: usize)` (setting `used = len`) or `set_used(&mut self, used: usize)` / `as_capacity_mut(&mut self) -> &mut [u8]` API for non-`rkyv` binary IPC callers.
  - **Option B:** Document clearly on `Buffer::new` and `AsMut<[u8]>` that `used` starts at `0` until `replace()` is called (and that `as_mut()` returns `&mut []` immediately after `Buffer::new`).

---

### UP-8: `xous-sign-image` Fails on Tagless / Shallow Git Checkouts Outside CI

- **Location:** `tools/src/sign_image.rs:113–141` (`semver_for_sign_embed`)
- **Symptom:** Building `cargo xtask dabao --no-verify` from a Cargo git checkout or shallow clone without annotated tags fails at the final signing step with `Error: "SemVer::from_git: no major version"`, because `semver_for_sign_embed` only falls back when `CI=true` or `GITHUB_ACTIONS=true`.
- **Candidate Upstream Fix:**
  - Allow an explicit `--semver` / `--git-describe` fallback flag in `xtask dabao` or fall back to `git rev-parse --short=8 HEAD` (`v0.0.0-0-g<sha>`) with a warning whenever no annotated tag exists locally.

---

### UP-9: Dabao Headless / USB-Only Bring-Up & FIDO2 Ergonomics (Enhancement Candidates)

Observed while running automated hardware-in-the-loop (HIL) verification over USB without a separate UART adapter on `PB13/PB14`:
1. **Optional USB CDC-ACM log mirror at boot:** `xous-log` writes to physical UART2 (`PB13/PB14`) until an app calls `usb.serial_console_input_injection()` (`Opcode::SerialHookConsole` -> `TryHookUsbMirror`). Having an optional Dabao `xtask` feature (or boot flag) to enable USB log mirroring early would make headless USB-only bring-up much smoother.
2. **Optional FIDO-only USB composite profile:** Stock `usb-bao1x` always exposes FIDO HID + Keyboard HID + CDC-ACM serial. For dedicated FIDO2 authenticators, an opt-in feature to strip Keyboard HID and/or CDC-ACM descriptors would reduce host attack surface and eliminate unneeded `/dev/hidraw` / `/dev/ttyACM` nodes.
3. **Optional `boot1` serial UF2 CRC / framing parity:** Dabao's stock `boot1` (`v0.10.0-61-g5397e1b48`) works reliably over `/dev/ttyACM0` via base64 `uf2` at `~700–900 blk/s` (`~3–6 s` per image), which is actually faster and cleaner for Linux automation than mounting/unmounting mass storage. Documenting `uf2send.py` (or shipping a zero-extra-dep version without `progressbar`) in Dabao docs would help developers automate flashing.

---

### UP-10: `usb-bao1x` `Opcode::SendKeyCode` Maps Raw HID Usage IDs as ASCII Characters

- **Location:**
  - `services/usb-bao1x/src/lib.rs:112–135` (`UsbHid::send_keycode`)
  - `services/usb-bao1x/src/main.rs:479–521` (`Opcode::SendKeyCode` server handler)
  - `services/usb-bao1x/src/mappings.rs:6–229` (`char_to_hid_code_us101` / `char_to_hid_code_dvorak`)
  - Same bug also exists in `services/usb-device-xous/src/main_hw.rs:1218–1265`
- **Symptom:**
  - `UsbHid::send_keycode(&self, code: Vec<UsbKeyCode>, auto_keyup: bool)` documents and transmits raw USB HID Keyboard/Keypad usage IDs (`code[i] as usize`, e.g., `UsbKeyCode::ScrollLock = 0x47`).
  - On the server side, `Opcode::SendKeyCode` erroneously casts `codeN as u8 as char` and looks it up in the ASCII keymap tables instead of decoding it as a `xous_usb_hid::page::Keyboard` usage ID:
    ```rust
    if code0 != 0 {
        cu.kbd_tx_queue.borrow_mut().push_back(match key_map {
            KeyMap::Dvorak => mappings::char_to_hid_code_dvorak(code0 as u8 as char)[0],
            _ => mappings::char_to_hid_code_us101(code0 as u8 as char)[0],
        });
    }
    ```
  - **Wrong keystrokes:** `UsbKeyCode::ScrollLock` (`0x47` = ASCII `'G'`) looks up `'G'` and enqueues `UsbKeyCode::G` — typing `'g'` (US101) or `'u'` (Dvorak) into the user's focused host window instead of toggling Scroll Lock.
  - **Impossible to send lock/modifier/function keys:** Neither `char_to_hid_code_us101` nor `char_to_hid_code_dvorak` maps `ScrollLock`, `CapsLock`, or `KeypadNumLockAndClear`, and `HIDSetDescriptor`/`HIDWriteReport` are unimplemented in `usb-bao1x/src/main.rs`, so detached apps cannot emit raw HID `ScrollLock` on stock `xous.uf2`.
  - **USB server panic on unmapped codes:** Any `UsbKeyCode` whose numeric byte is not present in `mappings.rs` (for example `UsbKeyCode::A = 0x04`) returns an empty `Vec`, causing `[0]` to panic `usb-bao1x` with index-out-of-bounds.
- **Secondary Timing Note:**
  - `Opcode::SendKeyCode` (`services/usb-bao1x/src/main.rs:510,517`) sleeps `autotype_delay_ms` (default 30 ms) synchronously after key-down and again after `auto_keyup` (60 ms blocking IPC per toggle).
- **What Works on Stock `xous.uf2`:**
  - `UsbHid::status()` (`Opcode::LinkStatus` -> `UsbDeviceState::Configured`) and `UsbHid::get_led_state()` (`Opcode::GetLedState` -> `KeyboardLedsReport { num_lock, caps_lock, scroll_lock, .. }`, updated in `hw.rs:340–343`) work cleanly.
- **`Dabaoski` Workaround:**
  - `signal-scroll-lock` in `dabaoski-presence-svc` is **OFF by default** and logs a startup `UP-10` warning when enabled so it is only flashed with a patched `xous.uf2`.
  - On stock `xous.uf2`, use `dabaoski-monitor watch --scroll-lock` over `signal-serial-status` to drive host Linux `/sys/class/leds/*::scrolllock/brightness` LEDs directly using the same `dabaoski_presence::ScrollLockBlinker` engine.
- **Candidate Upstream Fix (3 lines in `usb-bao1x/src/main.rs:489–506` and `usb-device-xous/src/main_hw.rs:1224–1247`):**
  `xous_usb_hid::page::Keyboard` already derives `num_enum::FromPrimitive` with `#[num_enum(default)] NoEventIndicated = 0x00`:
  ```rust
  for raw in [code0, code1, code2] {
      if raw != 0 {
          let k = Keyboard::from(raw as u8);
          if k != Keyboard::NoEventIndicated {
              cu.kbd_tx_queue.borrow_mut().push_back(k);
          }
      }
  }
  ```
  (Keep `char_to_hid_code_*` strictly for `Opcode::SendString`, which actually receives UTF-8 characters.)

---

## Maintenance Notes

- Update this document whenever a new upstream discrepancy is found, a workaround changes, or an upstream PR/issue link is filed or merged.
- Keep `Dabaoski` workarounds self-contained in `services/` so they can be cleanly removed once upstream fixes land and `services/Cargo.toml` bumps its pinned `xous-core` revision.
