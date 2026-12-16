# `dabaoski-ctap22`

Isolated, `no_std + alloc`, opt-in CTAP 2.2 capabilities crate for `Dabaoski`.

All features are **OFF by default** in `dabaoski-env` and `dabaoski-ctap-svc` so baseline CTAP 2.1 behavior and binary size on Dabao are unaffected unless explicitly enabled.

## Feature Flags

| Feature | CTAP 2.2 Spec Section | Description |
|---|---|---|
| `default = ["std"]` | — | Enables `std` (disable with `--no-default-features` for `no_std + alloc`) |
| `hmac-secret-mc` | Section 12.8 | Single-touch WebAuthn PRF secret derivation during `MakeCredential` |
| `pin-complexity` | Sections 6.4, 6.5.1, 6.11.4, 7.5, 12.6 | Unicode-aware PIN complexity policy engine & CBOR helpers |
| `pin-min-classes-2` | Sections 7.5, 12.6 | Implies `pin-complexity`; requires ≥ 2 character classes (lower / upper / digit / symbol) |
| `pin-forbid-trivial` | Sections 7.5, 12.6 | Implies `pin-complexity`; rejects all-identical chars (`"111111"`) and strictly ascending/descending code-point runs (`"123456"`, `"654321"`) |
| `third-party-payment` | Section 12.9 | Secure Payment Confirmation (`thirdPartyPayment`) boolean extension |
| `all-ctap22` | All of the above | Enables all CTAP 2.2 capabilities and PIN complexity subfeatures |

## Implemented CTAP 2.2 Sections & Exact CBOR Wire Keys

### 1. `authenticatorGetInfo` Capabilities & `FIDO_2_2` (`src/capabilities.rs`, Sections 6.4 & 9)

| CBOR Key | Member Name | Type | Description |
|---|---|---|---|
| `0x01` | `versions` | `array<tstr>` | Adds `"FIDO_2_2"` when CTAP 2.2 is dispatched |
| `0x02` | `extensions` | `array<tstr>` | Active extension IDs: `"hmac-secret-mc"`, `"pinComplexityPolicy"`, `"thirdPartyPayment"` |
| `0x1B` | `pinComplexityPolicy` | `bool` | Present when `pin-complexity` is enabled (`true` if actively enforcing complexity rules beyond `minPINLength`) |
| `0x1C` | `pinComplexityPolicyURL` | `bstr` | Optional UTF-8 URL bytes explaining the enforced PIN complexity policy |
| `0x1D` | `maxPINLength` | `uint` | Maximum PIN length in Unicode code points (`8..=63`, default `63`) |

`Ctap22Capabilities::satisfies_fido_2_2_mandatory_requirements(...)` checks Section 9's prerequisites (`hmac-secret`, PIN/UV Auth Protocol 2, `credMgmt` when `rk = true`, `credProtect` when UV supported).

### 2. `hmac-secret-mc` (`src/hmac_secret_mc.rs`, Section 12.8)

Single-touch WebAuthn PRF evaluation during `authenticatorMakeCredential` (`0x01`).

- **Prerequisite**: `"hmac-secret": true` **MUST** also be present in `MakeCredential.extensions` (`0x06`), otherwise `CTAP2_ERR_MISSING_PARAMETER` (`0x14`).
- **Input CBOR map** under `"hmac-secret-mc"`:
  - `1` (`keyAgreement`): COSE_Key (`1: 2` EC2, `3: -25` ECDH-ES+HKDF-256 [or `-7` compat], `-1: 1` P-256, `-2: bstr(32)` X, `-3: bstr(32)` Y)
  - `2` (`saltEnc`): `bstr` — AES-256-CBC encrypted `salt1` (32 B) or `salt1 || salt2` (64 B); Protocol 1 has zero IV (32 B / 64 B), Protocol 2 prepends 16 B IV (48 B / 80 B)
  - `3` (`saltAuth`): `bstr` — Protocol 1: 16 B left-truncated HMAC-SHA-256; Protocol 2: 32 B full HMAC-SHA-256
  - `4` (`pinUvAuthProtocol`): optional `uint` (`1` or `2`); if absent and Protocol 1 is enabled defaults to `1`, if absent and Protocol 1 is disabled returns `CTAP2_ERR_PIN_AUTH_INVALID` (`0x33`) per Section 12.7
- **Output CBOR map entry** in `authenticatorData.extensions`:
  - `"hmac-secret-mc": bstr` (`encrypt(sharedSecret, output1 [|| output2])`), alongside `"hmac-secret": true`
- **Crypto backend**: Generic over `opensk::api::crypto::Crypto`, working identically with `SoftwareCrypto` and `dabaoski-crypto`'s isolated `VaultCrypto` / `RemoteCrypto`.
- **OpenSK `credRandom` parity**: `derive_opensk_cred_random::<C>()` matches `opensk::ctap::CtapState::generate_cred_random` (`HKDF-SHA-256(salt = SHA-256(wrapped_private_key), IKM = key_store.cred_random(has_uv), info = "credRandom")`), guaranteeing identical 32 B PRF outputs between `MakeCredential` (`hmac-secret-mc`) and subsequent `GetAssertion` (`hmac-secret`) calls.

### 3. `pinComplexityPolicy` (`src/pin_complexity.rs`, Sections 6.5.1, 6.11.4, 7.5 & 12.6)

- **Baseline composition rules** (Section 6.5.1):
  - No NUL (`0x00`) bytes
  - UTF-8 byte length ≤ 63 bytes
  - Unicode code point count in `min_pin_length..=max_pin_length` (default `4..=63`)
- **Opt-in complexity rules**:
  - `forbid_all_same` (`pin-forbid-trivial`): rejects repeated identical code points (`"111111"`, `"aaaa"`, `"éééé"`)
  - `forbid_sequential` (`pin-forbid-trivial`): rejects strictly ascending or descending code-point sequences (`"123456"`, `"987654"`, `"abcd"`, `"DCBA"`)
  - `min_classes` (`pin-min-classes-2`): counts 4 Unicode-aware classes (`is_lowercase`, `is_uppercase`, `is_numeric`, symbol/other)
- **Wire keys**:
  - `authenticatorConfig.setMinPINLength` (`0x0D` / `0x03`) `subCommandParams` key `0x04`: `pinComplexityPolicy: bool`
  - `MakeCredential` extension `"pinComplexityPolicy"`: input `bool`, output `bool` (for RPs on `minPinLengthRPIDs`; note Section 12.6 prose contains a spec erratum copying "minimum PIN length" in one sentence while the CDDL normatively specifies `"pinComplexityPolicy": boolean`)
  - Error status code on any violation: `CTAP2_ERR_PIN_POLICY_VIOLATION` (`0x37`).

### 4. `thirdPartyPayment` (`src/third_party_payment.rs`, Section 12.9)

- **Wire keys**:
  - `MakeCredential` extension input: `"thirdPartyPayment": bool` (non-bool -> `CTAP2_ERR_CBOR_UNEXPECTED_TYPE`)
  - `MakeCredential` extension output: none
  - `GetAssertion` extension input: `"thirdPartyPayment": bool`
  - `GetAssertion` extension output: `"thirdPartyPayment": bool` (echoes persisted credential flag when requested with `true`)
- Must be supported for both discoverable (`rk = true`) and non-discoverable (`rk = false`) credentials.

## Upstream OpenSK Integration Hooks Required for Live `FIDO_2_2` Dispatch

Current upstream `opensk` (`google/OpenSK@7d889497`) implements CTAP 2.1 (`FIDO_2_0`, `FIDO_2_1`) and ignores unknown CBOR extension keys during `MakeCredential`, `GetAssertion`, and `authenticatorConfig`. To activate live wire-level CTAP 2.2 dispatch when upstream `opensk` (or a `Dabaoski` fork of `opensk`) adds `FIDO_2_2` support, wire these exact hooks:

1. **`ctap/data_formats.rs`**:
   - Add `pub hmac_secret_mc: Option<HmacSecretMcInput>`, `pub pin_complexity_policy: bool`, and `pub third_party_payment: Option<bool>` to `MakeCredentialExtensions` (and parse them in `TryFrom<cbor::Value>`).
   - Add `pub third_party_payment: bool` to `GetAssertionExtensions`.
   - Add `pub third_party_payment: Option<bool>` to `PublicKeyCredentialSource` (and `CredentialSource` in `api/key_store.rs` so non-discoverable credentials persist the flag too).
   - Add `0x04 => pin_complexity_policy: Option<bool>` to `SetMinPinLengthParams`.
2. **`ctap/client_pin.rs`**:
   - Call `PinComplexityPolicy::validate_pin_bytes(&pin)` inside `check_and_store_new_pin()` before hashing and storing the PIN in `SetPin` (`0x03`) and `ChangePin` (`0x04`).
   - Expose the active `PinProtocol` key-agreement secret key (or delegate directly via `ClientPin::process_hmac_secret`) to `process_make_credential` for `hmac-secret-mc`.
3. **`ctap/config_command.rs` & `api/persist.rs`**:
   - Persist the `pinComplexityPolicy` boolean flag across reboots (cleared only on `authenticatorReset`) and honor `setMinPINLength` param `0x04`.
4. **`ctap/mod.rs`**:
   - `process_make_credential`: validate `"hmac-secret": true` when `hmac-secret-mc` is present (`CTAP2_ERR_MISSING_PARAMETER`), call `process_hmac_secret_mc` with `generate_cred_random(env, &private_key, has_uv)`, emit `"hmac-secret-mc": bstr` in `authData.extensions`, emit `"pinComplexityPolicy": bool` when authorized via `minPinLengthRPIDs`, and persist `thirdPartyPayment`.
   - `assertion_response`: emit `"thirdPartyPayment": bool` in `authData.extensions` when requested.
   - `process_get_info`: invoke `Ctap22Capabilities::apply_to_get_info_map` (or add `"FIDO_2_2"`, active extensions, `0x1B`, `0x1C`, `0x1D` directly to `AuthenticatorGetInfoResponse`).
