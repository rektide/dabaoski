# `Dabaoski` Mix-and-Match Feature & Subfeature Catalog

Because Dabao's stock upstream-signed `APP_RRAM_LEN` is **872.75 KiB** (and its RRAM application store is **44 KiB**), every optional capability in `Dabaoski` is **opt-in via Cargo features** (OFF by default unless noted) so you can compose the exact authenticator profile you want.

---

## 1. Presence & Feedback (`services/dabaoski-presence-svc`)

Precedence (highest wins): `dev-auto-presence` > `gpio-presence` > `bio-presence` > `bare-presence` (enabled by `board-dabao`) > `PendingHardware`.

| Feature | Default on `board-dabao` | Behavior & RV32IMAC Size (`panic = "abort"`) |
| --- | :---: | --- |
| `board-dabao` / `bare-presence` | **ON** | Bare-board Dabao SE-corner BIO capacitive touch (`PB12`/`BIO[12]`, directly above `GND`), no LED (`0` `ws2812` symbols). ~116.6 KiB MiniELF. |
| `bio-presence` | off | **Takes over `bare-presence`:** breadboard BIO capacitive touch (`PB1`/`BIO[1]`) + WS2812 RGB LED (`PB5`/`BIO[5]`). ~116.2 KiB MiniELF. |
| `led-dim` | off | Subfeature of `bio-presence`: scales WS2812 RGB brightness down for desk comfort. |
| `captouch-sensitive` | off | Subfeature of `bare-presence` & `bio-presence`: lowers captouch delta threshold (`5 -> 2`) for lighter touches or thicker enclosures. |
| `gpio-presence` | off | **Takes over BIO:** plain GPIO button (`PB1`) + plain GPIO LED (`PB5`) via `IoxHal`. Strips 100% of `bio-lib` (~93.3 KiB MiniELF, **−23 KiB** vs BIO). |
| `gpio-active-high` | off | Subfeature of `gpio-presence`: button is active-high instead of default active-low + pull-up. |
| `gpio-led-active-low` | off | Subfeature of `gpio-presence`: LED is active-low instead of default active-high. |
| `dev-auto-presence` | off | **Bring-up only!** Logs loud `SECURITY WARNING` and auto-confirms UP after 40 ms (~88.0 KiB MiniELF). Never ship in production. |

---

## 2. Cryptography & Accelerators (`crates/dabaoski-crypto`, `services/dabaoski-crypto-svc`, `services/dabaoski-ctap-svc`)

| Feature | Default | Scope & Notes |
| --- | :---: | --- |
| `es384` (NIST P-384 + SHA-384, COSE `-35`) | **ON** | Baseline modern ECDSA alongside mandatory ES256 (`-7`). |
| Hardware `Zkn` AES-256 (`bao1x`) | **ON** | Emits 112 RISC-V scalar `aes32*` instructions inside `dabaoski-crypto-svc`. |
| Hardware ComboHash SHA-2 (`dabaoski-xous-sha2`) | **ON** | Default on `board-dabao`: `HwSha256` + `HwSha384` drive message hashing & RFC 6979 `k` derivation (**−41.6 KiB** MiniELF, `0` software `sha2::` symbols). Runs NIST KAT `init_and_self_test()` on boot. |
| `software-sha2` (`dabaoski-crypto-svc`) | off | Opt-in fallback to RustCrypto software `sha2 0.11` for A/B silicon benchmarking (+41.6 KiB). |
| `ed25519` (COSE `-8`) | off | Opt-in on `dabaoski-crypto-svc` + `dabaoski-ctap-svc`. 60 B opaque seed handles, OpenSSH `ed25519-sk` verified (+57.1 KiB on `dabaoski-crypto-svc`, +1.45 KiB on `dabaoski-ctap-svc`, `0` `ed25519_compact` symbols in `dabaoski-ctap-svc`). |
| `ml-dsa` (`dabaoski-crypto-svc` / `dabaoski-crypto`) | off | Experimental opt-in FIPS 204 **ML-DSA-44 & ML-DSA-65** (`draft-vitap-ml-dsa-webauthn`), 60 B seed-only opaque handles, single-page Xous IPC (+43.5 KiB MiniELF / +40.0 KiB RRAM). |

---

## 3. CTAP 2.1 Policies & On-Device `largeBlobs` (`crates/dabaoski-env`, `services/dabaoski-ctap-svc`)

| Feature | Default | Effect |
| --- | :---: | --- |
| `strict-pin-v2` | off | Disables legacy PIN/UV Auth Protocol v1 (`allows_pin_protocol_v1 = false`). |
| `enforce-always-uv` | off | Unconditionally enforces `alwaysUv = true` (cannot be toggled off). |
| `min-pin-6` | off | Sets `default_min_pin_length = 6` (NIST SP 800-63B recommendation; default `4`). |
| `cred-protect-strict` | off | Sets default `credProtect` level to 3 (`UserVerificationRequired`). |
| `rk-budget-64` / `rk-budget-128` / `rk-budget-256` / `rk-budget-300` | off (`32`) | Raises advertised `max_supported_resident_keys` from `32` up to `300` (upstream OpenSK's `keys::CREDENTIALS = 1700..2000` hard cap; highest enabled wins). Stock 44 KiB RRAM fits up to 215 encrypted ES384 RKs; pair `rk-budget-256` / `rk-budget-300` with opt-in `keysize-256k` (`--keysize`, §7). |
| `large-blobs` / `large-blobs-2k` | off | Enables `largeBlobKey` + `authenticatorLargeBlobs` (`0x0C`) at **2,048 B** (3 encrypted 995 B shards = 5.2% of 44 KiB RRAM; 204 ES384 RKs still fit). |
| `large-blobs-4k` | off | Raises `largeBlobs` to exact 4-shard encrypted ceiling **3,980 B** (`4 × 995 B` = 9.9% of 44 KiB RRAM; 194 ES384 RKs still fit). |

---

## 4. CTAP 2.2 Extensions (`crates/dabaoski-ctap22`, `dabaoski-env`, `dabaoski-ctap-svc`)

| Feature | Default | CTAP 2.2 Spec Section |
| --- | :---: | --- |
| `ctap22` | off | Enables `dabaoski-ctap22` capability descriptor (`FIDO_2_2`). |
| `ctap22-hmac-secret-mc` | off | Section 12.8: single-touch WebAuthn PRF derivation during `MakeCredential` (verified bit-for-bit against OpenSK `GetAssertion` PRF). |
| `ctap22-pin-complexity` | off | Section 7.5 & 12.6: Unicode PIN complexity validator. |
| `ctap22-pin-min-classes-2` | off | Subfeature: require ≥ 2 character classes (lower/upper/digit/symbol). |
| `ctap22-pin-forbid-trivial` | off | Subfeature: reject all-same (`111111`) and ascending/descending sequences (`123456`). |
| `ctap22-third-party-payment` | off | Section 12.9: `thirdPartyPayment` SPC credential flag. |

---

## 5. Attestation & Vendor Commands (`crates/dabaoski-vendor`, `dabaoski-env`, `dabaoski-ctap-svc`)

| Feature | Default | Effect |
| --- | :---: | --- |
| *(default)* | **ON** | Self-attestation with RFC 4122 UUIDv4 `DEFAULT_DABAO_AAGUID` (`f9ecb29a-ecd3-412e-a212-a7b62eb18a83`). |
| `attestation-batch` | off | Switches to batch attestation using X.509 cert & key provisioned in OpenSK persistent keys `1..=4`. |
| `vendor-telemetry` | off | Vendor CTAP2 `0x40`: non-secret device telemetry (version, capability flags, AAGUID, credential/KV counts). |
| `vendor-provisioning` | off | Vendor CTAP2 `0x41`: lock-once provisioning of persistent keys `1..=4` (survives CTAP2 `Reset`). |
| `vendor-provisioning-dev-unlock` | off | **Dev only:** allows re-provisioning over already-locked attestation keys `1..=4`. |
| `vendor-raw-sign` | off | Vendor CTAP2 `0x42`: domain-separated (`"baosk-raw-v1:"`) raw ES256/ES384 signing with mandatory physical UP. |

---

## 6. USB Signalling & Observability (`crates/dabaoski-hid-keepalive`, `crates/dabaoski-signal`, `crates/dabaoski-monitor`, `services/dabaoski-ctap-svc`, `services/dabaoski-presence-svc`)

| Feature | Default | Scope & RV32IMAC Size (`panic = "abort"`) |
| --- | :---: | --- |
| `signal-hid-keepalive` (`dabaoski-ctap-svc`) | off | Wraps `EventUsbTransport` in `dabaoski_hid_keepalive::KeepaliveTransport` at the 64-byte `FidoTransport` boundary (zero upstream OpenSK changes). Tracks active unicast CIDs, observes outgoing `CTAPHID_KEEPALIVE` (`0xBB`: `PROCESSING`/`UPNEEDED`/vendor `0x80..=0xFF`) frames, logs status/CID transitions at `info` (steady-state repeats at `debug`), and provides rate-limited explicit keepalive emission (100 ms default). **+1,594 B (+1.56 KiB)** loaded RV32IMAC `.text`/`.rodata` when on; **0 B / 0 `dabaoski_hid_keepalive` symbols** when off. |
| `signal-serial-status` (`dabaoski-presence-svc`) | off | Non-blocking USB CDC-ACM (`usb-bao1x::serial_send_nb`) virtual-LED status transitions (`BootReady`, `UpPrompt`, `UpConfirmed`, `UpDeclined`, `UpCancelled`, `Wink`, `Fault`). Defaults to zero-alloc JSONL (**+4,626 B / +4.52 KiB**); **0 B / 0 `dabaoski_signal`, `usb_bao1x`, `postcard` symbols** when off. |
| `signal-serial-telemetry` (`dabaoski-presence-svc`) | off | Extends `signal-serial-status` with non-PII operational telemetry (`StatusSnapshot`, `LevelInfo`, `BlinkInfo`, `Ack`, `Err`, `Pong`). |
| `signal-serial-tuning` (`dabaoski-presence-svc`) | off | Extends `signal-serial-telemetry` with captouch calibration (`CapCalibrated`) and live `CapSample` streaming (100 ms during active checks, 250 ms idle while level = `Tuning`, or on-demand `SampleCap`). |
| `signal-wire-jsonl` / `signal-wire-kv` / `signal-wire-postcard` (`dabaoski-presence-svc`) | `jsonl` *(when serial enabled)* | Compile-time wire encoding selection (`postcard` > `kv` > `jsonl`): TX-only status delta is **+4.45 KiB** (`kv`), **+4.52 KiB** (`jsonl`), **+5.94 KiB** (`postcard`+COBS). Full Tuning + RX delta is **+10.85 KiB** (`postcard`+COBS, smallest bidirectional!), **+14.03 KiB** (`kv`), **+14.25 KiB** (`jsonl`). |
| `signal-serial-rx` (`dabaoski-presence-svc`) | off | Opt-in `xous::create_thread_1` USB serial command receiver (`ping`, `status`, `cap`, `level`, `blink`, `wink`, `reboot`), using `serial_wait_ascii` for text wires and `serial_wait_binary` + COBS accumulator for `postcard`. |
| `signal-serial-reboot` (`dabaoski-presence-svc`) | off | Opt-in host-initiated reboot via USB serial `reboot` command (`_Suspend/resume manager_` opcodes `7` / `8` after 50 ms); returns `err reboot_disabled` when off. |
| `signal-scroll-lock` (`dabaoski-presence-svc`) | off | Opt-in USB HID Keyboard Scroll Lock virtual-LED blinker (`dabaoski_presence::ScrollLockBlinker`, independent `on_ms`/`off_ms` `20..=5000` ms, finite `count > 0` or continuous `count == 0`, live `blink` reconfiguration, automatic restoration of original host Scroll Lock LED). **+3,016 B (+2.95 KiB)** standalone vs `board-dabao`, **+2,194 B (+2.14 KiB)** marginal on top of `postcard`+RX (**+13.19 KiB** total); **0 B / 0 `scroll_lock` or `usb_bao1x` symbols** when off. **Note (`UP-10`):** stock `xous-core@ce9a96e16` `usb-bao1x` `Opcode::SendKeyCode` maps raw HID usage IDs as ASCII (`'g'`/`'u'`); requires a patched `xous.uf2` (see [`docs/UPSTREAM_ISSUES.md`](UPSTREAM_ISSUES.md#up-10-usb-bao1x-opcodesendkeycode-maps-raw-hid-usage-ids-as-ascii-characters)) or use `dabaoski-monitor watch --scroll-lock` over serial on stock `xous.uf2`. |

Host companion CLI: `crates/dabaoski-monitor` (`cargo run -p dabaoski-monitor -- watch [--scroll-lock] | ping | status | cap | level | blink | wink | reboot`) auto-discovers `/dev/serial/by-id/*Baochip*` or `/dev/ttyACM0` over Linux `termios` (zero `libudev` dependency), auto-detects JSONL, KV, and Postcard+COBS wire streams, and optionally mirrors device UP/Wink/Outcome events onto host `/sys/class/leds/*::scrolllock/brightness` LEDs.

---

## 7. Opt-in 256 KiB RRAM Storage Expansion (`keysize-256k` / `--keysize`)

**OFF by default:** stock `Dabaoski` builds target upstream-signed `xous.uf2` (`44 KiB` in hardware `DATA_SLOT` indices `128..1536`, `22 × 2,048 B` virtual pages = `10,411` usable `wasefire-store` words, fitting up to `215` encrypted ES384 RKs). Nobody needs a custom `xous-core` fork to build or flash `Dabaoski`.

When paired with a `xous.uf2` built from `~/src/xous-core-keysize` (bookmark `keysize`, commit `9479ef27`, which carves `512 KiB` of `APP_KEY_EXT` at `0x6027_0000..0x602F_0000` from unused kernel slack while leaving `APP_RRAM_START = 0x602F_FD00` and `APP_RRAM_LEN = 872.75 KiB` completely unchanged so stock `boot1`/`loader.uf2` stay compatible and credentials survive `loader`/`xous`/`apps` reflashes), pass `--keysize` to `scripts/build_services.sh` (or enable `dabaoski-xous-keystore/keysize-256k,dabaoski-ctap-svc/keysize-256k`):

| Property | Stock Default (`44 KiB`) | Opt-in `keysize-256k` (`--keysize`) |
| --- | --- | --- |
| Required `xous.uf2` | Stock upstream-signed `xous.uf2` | `xous-core-keysize` (`keysize`, `9479ef27`) |
| `keystore` app-key range | `128..1536` (`1,408 × 32 B`) | `1536..9728` (`8,192 × 32 B`, 4 KiB-aligned at `0x6027_0000`) |
| Virtual page geometry (`wasefire-store 0.2.4`) | `22 × 2,048 B` | `64 × 4,096 B` (single-bank maximum) |
| Usable KV capacity | `10,411` words (`41,644 B`) | **`64,003` words (`256,012 B`, 6.15× stock)** |
| Physical encrypted 158 B ES384 entries | `215` (`194` with `large-blobs-4k`) | **`1,331`** (all `300` OpenSK `CREDENTIALS` + `large-blobs-4k` leave `>75%` free!) |
| Reserved expansion bank | — | `9728..17920` (second `256 KiB` bank reserved for future use) |
| RV32IMAC C3 4-ELF LOAD delta | baseline (`344,346 B`) | **`+24 B`** (`+14 B` `dabaoski-store-svc`, `+10 B` `dabaoski-crypto-svc`, `+0 B` `dabaoski-ctap-svc`) |

- **One-flag toggle:** `./scripts/build_services.sh --profile c3 --keysize` (append `--features ...,dabaoski-ctap-svc/rk-budget-300` if you also want to advertise OpenSK's full 300-RK ceiling).
- **Fail-closed safety on mismatch:** slots `1536..9728` are completely disjoint from legacy slots `0..1536` (BIO + stock 44 KiB credentials). If a `keysize-256k` `apps.uf2` is accidentally booted on stock `xous.uf2`, `RramKvStore::open` probes the partition boundary up front and `keystore` rejects slot `1536` with `AccessDenied` — failing closed without reading or modifying a single byte of `0..1536`.

---

## 8. Opt-in ECC PIV Smartcard (`crates/dabaoski-piv`, `services/dabaoski-piv-svc`)

**OFF by default:** stock FIDO2 `apps.uf2` builds do not include `dabaoski-piv-svc` and remain 100% unchanged.

| Component / Feature | Default | Scope & RV32IMAC Size |
| --- | :---: | --- |
| `crates/dabaoski-piv` | Host crate | `#![no_std]` (+ `alloc`) NIST SP 800-73-4 ECC PIV engine (**P-256** `0x11`, **P-384** `0x14`, **AES-256** `0x0C` `9B` management key), ISO 7816-4 short/extended APDU + command/response chaining, BER-TLV, slots `9A`/`9B`/`9C`/`9D`/`9E`, Yubico PIN/touch policies (`0xAA`/`0xAB`, 15 s cache), and `995 B`-sharded X.509 certificate storage (up to `3,980 B`/cert). Zero `trussed` bloat. |
| `services/dabaoski-piv-svc` (`board-dabao,bao1x,delegated-ctl,delegated-indicator`) | off | Isolated Xous process (`"_baosk piv applet_"`, `max_conns = Some(1)`), independent `"baosk-piv-v1"` keystore domain (`ParBlock` KDF), **64** RISC-V `Zkn` `aes32*` hardware instructions (zero ComboHash MMIO contention), dedicated **second 256 KiB RRAM bank (`slots 9,728..17,920`, `64 × 4,096 B` pages)** disjoint from FIDO2 `1,536..9,728` and stock `0..1,536`, plus `dabaoski-presence-svc` (`PB12` touch). **C3: `158,651 B` (`154.93 KiB`) PT_LOAD**; **C2: `211,362 B` (`206.41 KiB`) PT_LOAD**. Default transport is zero-`rkyv` 4 KiB Xous IPC (compiles cleanly against stock `xous-core@ce9a96e16`). |
| `dabaoski-piv-svc/usb-ccid` | off | Opt-in USB CCID transport (`ccid_wait_incoming` / `ccid_send` / 500 ms `ccid_send_wtx` touch keepalives) for pairing with `xous-core-ccid`. |

See [`docs/PIV_SMARTCARD.md`](PIV_SMARTCARD.md) for architecture, RRAM bank isolation, and OpenSC / `yubico-piv-tool` / `pkcs11-tool` / `ssh -I` / `age` workflows.

---

## 9. Example Build Recipes (`services/`)

All commands assume `SKIP_TOOLKIT_INSTALL=1` once the `1.100.1` Xous sysroot is installed (see [`docs/BUILD_AND_FLASH.md`](BUILD_AND_FLASH.md)). Add `CARGO_PROFILE_RELEASE_PANIC=abort` for ~140–160 KiB extra RRAM headroom.

### Recipe A — Default Minimal Passkey Key (ES256 + ES384, Bare Dabao `PB12` Captouch, HW ComboHash + Zkn AES)
```bash
CARGO_PROFILE_RELEASE_PANIC=abort cargo +1.100.1 build \
  --manifest-path services/Cargo.toml --release \
  --target riscv32imac-unknown-xous-elf --no-default-features \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao
```

### Recipe B — Daily Driver (OpenSSH `ed25519-sk`, 2 KiB `largeBlobs`, 64 RKs, GPIO Button/LED)
```bash
CARGO_PROFILE_RELEASE_PANIC=abort cargo +1.100.1 build \
  --manifest-path services/Cargo.toml --release \
  --target riscv32imac-unknown-xous-elf --no-default-features \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-ctap-svc/ed25519,dabaoski-ctap-svc/large-blobs-2k,dabaoski-ctap-svc/rk-budget-64,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-crypto-svc/ed25519,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao,dabaoski-presence-svc/gpio-presence
```

### Recipe C — Strict Enterprise / Hardened (PIN v2 Only, Min PIN 6, Always UV, `credProtect` Strict, Telemetry, Breadboard BIO + Dim WS2812)
```bash
CARGO_PROFILE_RELEASE_PANIC=abort cargo +1.100.1 build \
  --manifest-path services/Cargo.toml --release \
  --target riscv32imac-unknown-xous-elf --no-default-features \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-ctap-svc/strict-pin-v2,dabaoski-ctap-svc/enforce-always-uv,dabaoski-ctap-svc/min-pin-6,dabaoski-ctap-svc/cred-protect-strict,dabaoski-ctap-svc/vendor-telemetry,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao,dabaoski-presence-svc/bio-presence,dabaoski-presence-svc/led-dim
```

### Recipe D — Day-1 USB Bring-Up Without Touch Hardware (`dev-auto-presence`)
```bash
CARGO_PROFILE_RELEASE_PANIC=abort cargo +1.100.1 build \
  --manifest-path services/Cargo.toml --release \
  --target riscv32imac-unknown-xous-elf --no-default-features \
  --features dabaoski-ctap-svc/bao1x,dabaoski-ctap-svc/board-dabao,dabaoski-crypto-svc/bao1x,dabaoski-crypto-svc/board-dabao,dabaoski-store-svc/board-dabao,dabaoski-presence-svc/board-dabao,dabaoski-presence-svc/dev-auto-presence
```
