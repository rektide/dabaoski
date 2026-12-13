---
type: ResearchNote
title: "OpenSK meets Xous: CTAP course source notes"
description: "Private editorial companion: reproduce the one-to-three discovery result, check extension history and locate the boundary between OpenSK dispatch and the 2.2 helpers."
resource: /blog/wave0/ctap0.gpt63a.md
status: draft
generated:
  at: 2026-12-13
  by: model:openai/gpt-6.3-astra
sources:
  - resource: "opencode://ses_d92b4e53bffeSJu09MPX7XMjaG"
    title: "Independent CTAP course and field guide; traced OpenSK and Xous entry points, compared three FIDO PS texts and ran three host tests"
  - resource: /blog/wave0/ctap0.gpt63a.mdx
    title: "Reader draft including the native extensions page"
  - resource: "https://fidoalliance.org/specs/fido-v2.2-ps-20250714/fido-client-to-authenticator-protocol-v2.2-ps-20250714.html"
    title: "CTAP 2.2 Proposed Standard, July 14, 2025: §§6, 7.5, 9, 11.2 and 12"
  - resource: "https://fidoalliance.org/specs/fido-v2.1-ps-20210615/fido-client-to-authenticator-protocol-v2.1-ps-20210615.html"
    title: "CTAP 2.1 PS: §9 and the five §12 definitions"
  - resource: "https://fidoalliance.org/specs/fido-v2.0-ps-20190130/fido-client-to-authenticator-protocol-v2.0-ps-20190130.html"
    title: "CTAP 2.0 PS: §9.1 hmac-secret"
  - resource: "https://www.w3.org/TR/webauthn-3/"
    title: "WebAuthn Level 3: §§6.1, 7.1–2, 10.1.4–5; retrieved text identifies the 2026-08-25 Recommendation"
  - resource: /Cargo.toml
    title: "Workspace OpenSK revision and enabled dependencies"
  - resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs"
    title: "Pinned OpenSK command handling, credential selection, assertion state and GetInfo; inspected local Cargo checkout"
  - resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/data_formats.rs"
    title: "Pinned OpenSK extension decoding; inspected local Cargo checkout"
  - resource: /crates/baosk-env/tests/ctap21_extensions.rs
    title: "Mock CTAPHID harness, permission-bound PIN flow, secret and credential protection tests"
  - resource: /crates/baosk-env/src/lib.rs
    title: "Packet path, GetInfo rewrite, direct helper and parity test"
  - resource: /crates/baosk-env/Cargo.toml
    title: "Host features and optional dependencies"
  - resource: /crates/baosk-env/src/customization.rs
    title: "Storage budget selection"
  - resource: /crates/baosk-ctap22/src/capabilities.rs
    title: "Standalone GetInfo patch and its test map"
  - resource: /services/baosk-ctap-svc/Cargo.toml
    title: "Service default and opt-in features"
  - resource: /services/baosk-ctap-svc/src/main.rs
    title: "Bring-up versus full worker; event transport, remote crypto, environment and capability logging"
  - resource: /crates/baosk-usb/src/bringup.rs
    title: "Transport-only responder"
  - resource: "file:///home/rektide/src/leafbud/crates/document/mdx/tests/fixtures/rich-authoring.mdx"
    title: "Format 5 PageLink and linear draft Page syntax"
---

# Private source notes for the CTAP course

[Reader source](ctap0.gpt63a.mdx). Keep this note out of the publication. The article starts with a test whose result depends on the protocol engine, then shows where Xous supplies what that engine needs. The native page keeps the nine-entry reference available without making it a prerequisite for finishing the course.

## What the numbers mean

Local source baseline `997e88f873b5a0bf1c07b59f1f0c86ee6bb29aca` (compared the cited project paths against Git HEAD). The [host test](../../crates/baosk-env/tests/ctap21_extensions.rs) at lines 768–946 creates three distinct user IDs for `credprotect.example.com` with `rk: true` and levels 1–3. “Personal”, “work”, “volunteer”, the notebook, the laptop and `notes.example` illustrate the roles. They are not a browser trace. The tests use fixed client data hashes rather than executing the WebAuthn protocol with a server.

The no-list, no-UV assertion checks the level-1 ID and absence of a multiple-match count. The level-2 ID succeeds by list without UV; the level-3 ID gets `CTAP2_ERR_NO_CREDENTIALS`. A PIN-authorized no-list assertion checks a count of three and the level-3 ID first. It **does not** fetch three assertions or render a picker. [OpenSK’s selection and continuation](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L1390-L1472) and CTAP §§6.2–3 explain the next step. The later enumeration in the test is credential management, a different command.

Baseline policy explicitly turns off always-UV and clears the default protection level. `AutoAcceptPresence`, `MockTransport`, `ManualClock`, `MemSlotBackend` and host vault plumbing let the real OpenSK engine run in a controlled environment. This does not test physical presence, USB hardware, an installed Xous build, a web client or a particular picker. The assertion signature explanation follows [WebAuthn §7.2](https://www.w3.org/TR/webauthn-3/#sctn-verifying-assertion), not an inference from device tests.

## Where to look before strengthening a claim

- [Service selection and worker](../../services/baosk-ctap-svc/src/main.rs), lines 224–237 and 507–605. The [service manifest](../../services/baosk-ctap-svc/Cargo.toml) defaults to `ctap-bringup`. The other branch passes a `BaoskEnv` to OpenSK. The optional capability log is local. The eight-byte illustration is constructed from CTAP §§11.2.4 and 11.2.9.1.2 and the [packet recognizer](../../crates/baosk-env/src/lib.rs), lines 479–577. `90` is the high bit plus command `10` in hex; `cc` stands for an assigned channel byte. Padding omitted.
- [OpenSK GetInfo](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L1474-L1545) includes the two CTAP2 versions and five inherited extensions before the adapter’s large-blob policy. See the [budget](../../crates/baosk-env/src/customization.rs) and [feature selection](../../crates/baosk-env/Cargo.toml). A [standalone capabilities helper](../../crates/baosk-ctap22/src/capabilities.rs) adds 2.2 fields to a supplied map; `poll_hid_once` adjusts large-blob fields instead. No claim of `FIDO_2_2` advertisement or conformance.
- The [parity test](../../crates/baosk-env/src/lib.rs), lines 1940–2141, creates a credential with ordinary `hmac-secret: true`. It calls `evaluate_hmac_secret_mc` **directly** with wrapped key material, then compares decrypted results with CTAPHID `GetAssertion` for one and two salts, protocols 1 and 2, without UV. The separate with-UV helper check is not a browser PRF test. The [pinned decoder](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/data_formats.rs#L317-L380) has no registration input for `hmac-secret-mc`. Recheck decoder, dispatch, actual GetInfo and a registration-to-assertion exchange before changing the wording.

## Standards cross-check

Compared the published PS section lists, not implementation module names. CTAP 2.0 §9.1 already defines `hmac-secret`. The other four in 2.1 §12 are `credProtect`, `credBlob`, `largeBlobKey` and `minPinLength`. The [July 2025 list](https://fidoalliance.org/specs/fido-v2.2-ps-20250714/fido-client-to-authenticator-protocol-v2.2-ps-20250714.html#sctn-defined-extensions) adds direct `largeBlob`, `pinComplexityPolicy`, `hmac-secret-mc` and `thirdPartyPayment`. “New” compares these PS texts, not draft history or first browser availability. Both 2.1 and 2.2 §9 already require `hmac-secret` for the corresponding version claim.

Two editorial traps: §12.6’s output sentence says “minimum PIN length value” despite its boolean CDDL, processing question and §7.5; the guide follows the boolean. The two **CTAP** large-blob extensions exclude each other; [WebAuthn largeBlob](https://www.w3.org/TR/webauthn-3/#sctn-large-blob-extension) is the web-facing request. [WebAuthn prf](https://www.w3.org/TR/webauthn-3/#prf-extension) specifies context hashing and the UV branch when mapped to `hmac-secret`. A site should not treat a bare CTAP salt as equivalent to a web PRF input.

## Verification · 2026-12-13

From the project root:

```sh
cargo nextest run --offline --locked -p baosk-env --features ctap22-hmac-secret-mc \
  -E 'test(ctap21_cred_protect_levels_and_credential_management_over_rram) | test(ctap22_hmac_secret_mc_over_vault_crypto_matches_opensk_get_assertion_prf) | test(ctap21_client_pin_v2_hmac_secret_and_cred_blob_across_rram_reboot)'
leafbud check --root . blog/wave0/ctap0.gpt63a.mdx
rkt check --okf blog/wave0/ctap0.gpt63a.md
```

Nextest run `829821aa-b60a-4755-b198-cdd3bfd37f24`: 3 passed, 21 skipped. The additional secret/blob test checks repeated outputs across a simulated restart with retained backing storage. Offline Leafbud check: valid, 87 blocks, unprepared draft with no receipts. Rekon OKF check passed (16 links, 18 sources). The FIDO pages returned HTTP 200 through the harness fetch path; checked the article’s FIDO fragment IDs against those texts and the WebAuthn links against the W3C headings. No publication or device run.
