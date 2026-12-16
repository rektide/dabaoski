<!--
---
type: Reference
title: Dabaoski vendor commands
description: Product-specific CTAP command assignments, CBOR formats and features.
resource: /crates/dabaoski-vendor/README.md
status: active
updated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - { resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI", title: "Distinguish vendor commands from standard and legacy credential management" }
  - { resource: /crates/dabaoski-vendor/src/lib.rs, title: "Dispatch window and command bytes" }
  - { resource: /crates/dabaoski-env/tests/vendor_commands.rs, title: "Legacy command fallback" }
---
-->

# `dabaoski-vendor`

Dabaoski defines the CBOR messages and semantics for `0x42`–`0x44`.
CTAP reserves vendor command space; it does not standardize these meanings.
See [command assignments and client migration](../../docs/FEATURES.md#whose-vendor-commands-are-these).

The `Env::process_vendor_command` hook claims only enabled commands.
Everything else returns `None` for OpenSK to handle, including `0x40`
(upstream firmware Configure) and `0x41` (legacy credential management).
An enabled command returns `Some([status_byte] || canonical_cbor_payload)`
over `CTAPHID_CBOR` (`0x90`).

## Feature Flags

All vendor commands are **opt-in** and OFF by default in `dabaoski-env` and `dabaoski-ctap-svc`.

| Crate feature (`dabaoski-vendor`) | `dabaoski-env` / `dabaoski-ctap-svc` feature | Command | Purpose |
| --- | --- | --- | --- |
| `std` *(default)* | `std` | — | Enables `std` (disable with `--no-default-features` for `no_std + alloc`) |
| `telemetry` | `vendor-telemetry` | `0x44` | Read-only non-secret device info & storage counters |
| `provisioning` | `vendor-provisioning` | `0x43` | Lock-once attestation provisioning (OpenSK persistent keys `1..=4`) |
| `provisioning-dev-unlock` | `vendor-provisioning-dev-unlock` | `0x43` | **Dev-only:** allows `0x43` to overwrite already-provisioned attestation keys |
| `raw-sign` | `vendor-raw-sign` | `0x42` | UP-gated, domain-separated raw ES256/ES384 signing for non-WebAuthn CLI tools |
| `all-vendor` | — | `0x42..=0x44` | Convenience bundle enabling `telemetry`, `provisioning`, `raw-sign` (excludes `provisioning-dev-unlock`) |

---

## Command Reference

### `0x44` — `VENDOR_CMD_TELEMETRY` (`feature = "telemetry"`)

Read-only non-secret device telemetry and storage counters.

- **Request:** empty payload (`[0x44]`) or empty CBOR map (`[0x44, 0xA0]`). Any non-empty map returns `CTAP1_ERR_INVALID_PARAMETER` (`0x02`).
- **Response (`CTAP2_OK` `0x00` + canonical CBOR map):**

| CBOR Key | Type | Description |
| --- | --- | --- |
| `1` | `text` | Human-readable firmware version (e.g. `"dabaoski-0.1.0"`) |
| `2` | `u64` | Active capability bitmask (see `capability_flags`) |
| `3` | `bstr[16]` | Active 16-byte authenticator AAGUID |
| `4` | `bool` | `true` iff persistent attestation keys `1`, `2`, and `4` are all present |
| `5` | `u64` | Stored resident (discoverable) credential count (`keys::CREDENTIALS`) |
| `6` | `u64` | Total live KV entry count across persistent storage |
| `7` | `u64` | Configured `max_supported_resident_keys` capacity |
| `8` | `u64` | Numeric firmware version code |

- **Capability bitflags (`capability_flags`):**
  - `bit 0` (`0x001`): `CAP_VENDOR_TELEMETRY`
  - `bit 1` (`0x002`): `CAP_VENDOR_PROVISIONING`
  - `bit 2` (`0x004`): `CAP_VENDOR_RAW_SIGN`
  - `bit 3` (`0x008`): `CAP_PROVISIONING_DEV_UNLOCK`
  - `bit 4` (`0x010`): `CAP_BATCH_ATTESTATION`
  - `bit 5` (`0x020`): `CAP_ALWAYS_UV_ENFORCED`
  - `bit 6` (`0x040`): `CAP_PIN_PROTOCOL_V1`
  - `bit 7` (`0x080`): `CAP_ES384`
  - `bit 8` (`0x100`): `CAP_ED25519`
  - `bit 9` (`0x200`): `CAP_LARGE_BLOBS`
  - `bit 10` (`0x400`): `CAP_CTAP22`

- **Security invariant:** Counts entries solely by iterating key IDs (`Persist::iter`); **zero secret material** (private keys, master keys, PIN hashes, credential payloads) is ever read or exposed.

---

### `0x43` — `VENDOR_CMD_PROVISION_ATTESTATION` (`feature = "provisioning"`)

Factory/provisioning command writing OpenSK persistent keys `1..=4` (which sit below `NUM_PERSISTENT_KEYS = 20` and therefore **survive CTAP2 `authenticatorReset` (`0x07`)** and device reboots):
- Key `1`: `keys::ATTESTATION_PRIVATE_KEY`
- Key `2`: `keys::ATTESTATION_CERTIFICATE`
- Key `3`: `keys::AAGUID`
- Key `4`: `keys::ATTESTATION_ID` (written last for crash-safe idempotency)

- **Request (`[0x43]` + canonical CBOR map):**

| CBOR Key | Type | Constraints |
| --- | --- | --- |
| `1` | `bstr[16]` | Non-nil 16-byte AAGUID |
| `2` | `bstr` | `32 B` non-zero P-256 private scalar, or `60 B` vault-wrapped ES256 key handle validated by `EcdsaSk::import` |
| `3` | `bstr` | DER-encoded X.509 certificate (`1..=1023` bytes; `<= 995` B plaintext under `dabaoski-store::EncryptedPersist`) |
| `4` | `u8` | OpenSK `AttestationId` (`1` = Batch, `2` = Enterprise) |

- **Response (`CTAP2_OK` `0x00` + canonical CBOR map):**

| CBOR Key | Type | Description |
| --- | --- | --- |
| `1` | `bstr[16]` | Provisioned AAGUID |
| `2` | `u64` | Provisioned `AttestationId` (`1` or `2`) |
| `3` | `bool` | `true` if further overwrites are locked (`!cfg!(feature = "provisioning-dev-unlock")`) |

- **Lock-Once Security Invariant:**
  - Before writing any key, the handler checks whether `keys::ATTESTATION_CERTIFICATE` or `keys::ATTESTATION_PRIVATE_KEY` already exists in persistent storage.
  - If already provisioned, the command returns **`CTAP2_ERR_NOT_ALLOWED` (`0x30`)** without modifying storage.
  - Only when the explicit development-only feature **`provisioning-dev-unlock`** is compiled in are overwrites permitted. **NEVER enable `provisioning-dev-unlock` in production firmware.**
  - Temporary private key buffers are zeroized on drop via `zeroize`.

---

### `0x42` — `VENDOR_CMD_RAW_SIGN` (`feature = "raw-sign"`)

Domain-separated raw ECDSA (ES256 / ES384) signing for non-WebAuthn CLI tools (e.g., git signing, firmware release signing, custom SSH/age helpers).

- **Request (`[0x42]` + canonical CBOR map):**

| CBOR Key | Type | Required | Constraints |
| --- | --- | --- | --- |
| `1` | `bstr` | Yes | Resident `cred_id`, non-resident `cred_id` (with key `5`), or opaque wrapped `key_handle` |
| `2` | `i64` | Yes | COSE algorithm: `-7` (ES256) or `-35` (ES384); others return `CTAP2_ERR_UNSUPPORTED_ALGORITHM` (`0x26`) |
| `3` | `text` | Yes | Non-empty domain tag (`1..=128` UTF-8 bytes); empty returns `CTAP1_ERR_INVALID_PARAMETER` (`0x02`) |
| `4` | `bstr` | Yes | Pre-hashed digest (`32 B` for ES256, `48 B` for ES384); wrong length returns `CTAP1_ERR_INVALID_LENGTH` (`0x03`) |
| `5` | `text` | No | Optional RP ID used to unwrap non-resident OpenSK `cred_id` via `KeyStore::unwrap_credential` |

- **Response (`CTAP2_OK` `0x00` + canonical CBOR map):**

| CBOR Key | Type | Description |
| --- | --- | --- |
| `1` | `bstr` | ASN.1 DER-encoded ECDSA signature |
| `2` | `i64` | COSE algorithm (`-7` or `-35`) |
| `3` | `map` | Corresponding COSE_Key public key (`{1: 2, 3: alg, -1: crv, -2: x, -3: y}`) |

- **Security Invariants:**
  1. **Domain Separation (`"baosk-raw-v1:"`):** The authenticator ALWAYS signs the exact byte string:
     ```text
     "baosk-raw-v1:" || domain_tag || digest
     ```
     Because WebAuthn signatures sign `SHA-256(rpId) || flags || signCount || ... || clientDataHash`, a `RawSign` signature can never be replayed as a WebAuthn assertion or attestation without finding a 104-bit SHA-256 prefix preimage of `"baosk-raw-v1:"`.
  2. **Mandatory User Presence:** Every `0x42` request unconditionally invokes `opensk::ctap::check_user_presence(env, channel)` (emitting `CTAPHID_KEEPALIVE` and honoring `CTAPHID_CANCEL`) after validating inputs and resolving the key, and **before** any cryptographic signing occurs. Declining (`CTAP2_ERR_OPERATION_DENIED`), canceling (`CTAP2_ERR_KEEPALIVE_CANCEL`), or timing out (`CTAP2_ERR_USER_ACTION_TIMEOUT`) aborts without signing.
  3. **Process-Isolated Signing:** All signing delegates through `E::Crypto` (`<E::Crypto as Crypto>::Ecdsa` / `Ecdsa384`), ensuring raw private scalars remain isolated inside `dabaoski-crypto-svc` on Dabao.
