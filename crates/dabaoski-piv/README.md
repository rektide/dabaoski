# `dabaoski-piv`

Host-testable `#![no_std]` (+ `alloc`) **NIST SP 800-73-4 ECC PIV (P-256 & P-384)** smartcard applet engine for `Dabaoski`, with zero `trussed` bloat.

## Modules

- `apdu`: ISO 7816-4 Command/Response APDU parser (Cases 1, 2S, 2E, 3S, 3E, 4S, 4E), command chaining (`CLA & 0x10 != 0`, up to 4 KiB for `PUT DATA` X.509 certificates), and `GET RESPONSE` (`0xC0` / `61 XX`) response chaining.
- `tlv`: Zero-dependency BER-TLV encoder/decoder supporting 1–4-byte tags (`7C`, `7F49`, `5FC105`, …) and definite lengths up to 65,535 bytes.
- `slots`: PIV slots (`9A`, `9B`, `9C`, `9D`, `9E`), NIST SP 800-78-5 algorithms (`Aes256 = 0x0C`, `EccP256 = 0x11`, `EccP384 = 0x14`), Yubico-compatible `PinPolicy` (`0xAA`) and `TouchPolicy` (`0xAB`, 15 s cache window), and default valid CHUID (`5FC102`), CCC (`5FC107`), Discovery (`7E`), and Key History (`5FC10C`) builders.
- `crypto`: Hardware-agnostic `PivCrypto` trait + `SoftwarePivCrypto<A, R, H>` using `p256 0.14`, `p384 0.14`, `ecdsa 0.17` (RFC 6979 deterministic prehash signing), `chacha20poly1305 0.11` (opaque AEAD-wrapped scalar handles), and pluggable `PivAes256Block` (`SoftAes256` on host, RISC-V `Zkn` hardware AES-256 on Baochip Dabao).
- `storage`: `PivStore` KV trait + `MemPivStore` + encrypted `dabaoski-store` `RramPivStore` targeting `xous-core-keysize`'s reserved second 256 KiB RRAM bank (`slots 9,728..17,920`, `64 × 4,096 B` pages, `64,003` usable words) with automatic `995 B` AEAD-aligned object sharding (up to `3,980 B` per X.509 certificate).
- `applet`: `PivApplet<C, S, P, T>` dispatcher implementing `SELECT` (`0xA4`), `VERIFY` (`0x20`), `CHANGE REFERENCE DATA` (`0x24`), `RESET RETRY COUNTER` (`0x2C`), `GENERAL AUTHENTICATE` (`0x87`), `GENERATE ASYMMETRIC KEY PAIR` (`0x47`), `GET DATA` (`0xCB`), `PUT DATA` (`0xDB`), `GET RESPONSE` (`0xC0`), and Yubico management extensions `GET VERSION` (`0xFD`), `GET SERIAL` (`0xF8`), `SET MGMT KEY` (`0xFF`), and locked-out `RESET` (`0xFB`).
- `ipc`: Zero-`rkyv`, single-page (`4,096 B`) Xous IPC APDU framing contract shared with `services/dabaoski-piv-svc`.

## Host Testing

```bash
cargo test --offline -p dabaoski-piv
```

For full architecture, RRAM isolation, C3/C2 binary sizes, and OpenSC / `yubico-piv-tool` / `pkcs11-tool` / `ssh -I` / `age` workflows, see [`docs/PIV_SMARTCARD.md`](../../docs/PIV_SMARTCARD.md).
