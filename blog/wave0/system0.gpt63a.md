---
type: ResearchNote
title: "OpenSK meets Xous — private source and verification notes"
description: "Evidence for the 241-byte credential walkthrough, the two wrapping boundaries, and the difference between host runs and a Dabao demonstration."
resource: /blog/wave0/system0.gpt63a.md
status: draft
generated:
  at: 2026-12-13
  by: model:openai/gpt-6.3-astra
sources:
  - resource: "opencode://ses_d92ad8d4fffeHmej0AM4sKuzoc"
    title: "Independent source comparison, host experiments, editorial choices and unbound Leafbud draft"
  - resource: /Cargo.toml
    title: "Project OpenSK and sk-cbor revision and features"
  - resource: /services/Cargo.toml
    title: "Dabao workspace, service clients, Xous revision and selection of baosk-env features"
  - resource: /services/baosk-ctap-svc/src/main.rs
    title: "Two workers, USB reader, presence listener, BaoskEnv composition and RemoteCrypto"
  - resource: /crates/baosk-env/src/lib.rs
    title: "Env, KeyStore helper, HID pump, request construction, host vault test and assertions"
  - resource: /crates/baosk-crypto/src/opensk_impl.rs
    title: "Delegated secret-key representation, provider transport and host loopback"
  - resource: /crates/baosk-crypto/src/vault.rs
    title: "Wrapping, public-coordinate recovery, signing and signature verification test"
  - resource: /services/baosk-crypto-svc/src/main.rs
    title: "Dabao vault startup and derivation domain"
  - resource: /services/baosk-store-svc/src/main.rs
    title: "Dabao encrypted store construction, slot backend and failure path"
  - resource: /crates/baosk-presence/src/logic.rs
    title: "Held-input behavior of the filter and GPIO logic"
  - resource: /crates/baosk-env/tests/rram_persistence.rs
    title: "Separate simulated-slot experiment with a resident ES384 credential"
  - resource: "https://github.com/google/OpenSK/blob/94b464f12d27429b7b788f222b99c14474e825ea/src/lib.rs"
    title: "Upstream Wasefire applet entry point, compared with its environment and the pinned fork"
  - resource: "https://github.com/djmdjm/OpenSK/tree/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src"
    title: "Actual library: CTAP, HID, environment, persistence, private key and helper implementation"
  - resource: "https://github.com/google/wasefire/blob/e77e91cdf70f7f1b03e030a361c00c5f7c12968b/crates/prelude/src/crypto/ecdsa.rs"
    title: "Wasefire submodule revision: export and import call the platform wrap and unwrap APIs"
  - resource: "https://github.com/betrusted-io/xous-core/tree/ce9a96e16c18aaff69a3a17635c177c3e4026df6"
    title: "Vault app precedent, kernel message dispatch, usb-bao1x client and keystore service"
---

## Editorial choice

Private companion to [the unbound article](system0.gpt63a.mdx). Follow one **non-discoverable ES256** ID home. The website can possess the credential record without possessing a usable signing key. The CTAP worker can open the record without needing the raw signing scalar. The vault can sign without deciding whether the user approved. Those three distinctions explain why the four processes are interesting.

Use the two constructors to introduce OpenSK as an independently useful library. The optional `export` detour is a design constraint a porter might otherwise discover after shipping: signatures can keep verifying while a derived secret changes. No Wasefire-versus-Xous security ranking or first-port claim. I used the commission's audience and prior-topic cues, source code, tests, manifests and Leafbud's own format material; no campaign or project prose as input.

## Revision and reading map

Local baseline `f5c7fb42fc2696d802581e4230ca0d333556bb2d`. The working tree also contained concurrent service changes. Cross-checked the relevant clients, service composition, filter hookup and derivation domains against the baseline via `git show`. No dependence on an in-flight IPC encoding, a particular default sensor or board wiring. Project paths below are navigation, not a claim that the baseline is publicly hosted.

- **Two constructors.** Compare [Google's applet](https://github.com/google/OpenSK/blob/94b464f12d27429b7b788f222b99c14474e825ea/src/lib.rs#L28-L68) and [its environment](https://github.com/google/OpenSK/blob/94b464f12d27429b7b788f222b99c14474e825ea/src/env.rs#L48-L63) with the [pinned library](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/lib.rs#L53-L114) and [Xous worker](../../services/baosk-ctap-svc/src/main.rs). The archived Google checkout itself was on the fork revision; I read Google's `origin/develop` objects separately and compared the ECDSA traits. `git ls-tree` confirmed Wasefire `e77e91c` at the fork pin. [Xous Vault](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/apps/vault/src/main.rs#L293-L345) uses its own tree, `XousEnv`, PDDB and an older constructor. Its provenance comment at lines 43–46 dates the integration.
- **Packing.** [Creation branches](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L1066-L1115); [algorithm plus exported bytes](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/api/private_key.rs#L103-L158); [outer helper](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/api/key_store.rs#L122-L208). Version 1 uses AES-256-CBC and HMAC-SHA-256. The [vault](../../crates/baosk-crypto/src/vault.rs) wraps the scalar with ChaCha20-Poly1305 and algorithm-specific associated data; [sizes](../../crates/baosk-crypto/src/api.rs) give 60 bytes for P-256, 76 for P-384. Only the 60-byte case is diagrammed. Neither 241 nor 32 is a general WebAuthn ID size.
- **Trip back.** [HID split](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/hid/mod.rs#L392-L414): `57 + 3 × 59 = 234`, a lower-bound argument, not a trace. [Allow-list lookup, presence and counter order](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L1288-L1459), [assertion input and export-derived salt](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L1188-L1251), [Dabao policy](../../crates/baosk-env/src/customization.rs). A request needing a new presence check is deliberate; other options or prior verification can change the path. [GPIO sampling](../../services/baosk-presence-svc/src/hardware.rs) feeds [the filter](../../crates/baosk-presence/src/logic.rs). The held button is a hardware experiment proposal, not part of the automatic-presence assertion test.
- **Process boundaries.** [Environment](../../crates/baosk-env/src/lib.rs) implements `key_store::Helper` locally; [master keys](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/api/key_store.rs#L236-L274) are retrieved through [the store client](../../services/baosk-store-svc/src/lib.rs). [Per-value encryption](../../crates/baosk-store/src/crypto.rs), [store derivation](../../crates/baosk-store/src/key_wrap.rs), [slot adapter](../../services/baosk-xous-keystore/src/lib.rs) and [wasefire-store adapter](../../crates/baosk-store/src/wasefire.rs) are separate from the ID format. [Delegated ECDSA](../../crates/baosk-crypto/src/opensk_impl.rs) and [Xous transport](../../services/baosk-crypto-svc/src/lib.rs) explain the two vault calls for import and sign alone; entropy and AES can entail more calls. The [kernel](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/kernel/src/syscall.rs#L85-L117) resolves a connection to a server process. Different derivation domains and a connection limit do not prove exclusive access or trusted caller identity.

## Checks and limits

Ran from the root, with the default host features:

```sh
cargo nextest run --locked --offline -p baosk-env -p baosk-crypto -E 'test(end_to_end_ctap21_es256_and_es384_over_isolated_vault_crypto) | test(es256_generate_pubkey_sign_verify_and_tamper_checks) | test(ctap2_es384_resident_credential_persists_across_simulated_rram_reboot)'
cargo nextest run --locked --offline -p baosk-presence -E 'test(debounce_rejects_glitches_and_requires_release_if_preheld)'
```

Three passed in the first run, one in the second. The article gives the focused selector for the first test. `with_host_vault` installs a thread-local software vault. The test saves `MemPersist`, recreates `Ctap` with new test entropy, checks success with the original wrapping key, then non-success for ES256 with a different key. It does not assert a particular failure status or verify the retried assertion externally. The vault unit test independently verifies a message signature and checks `AuthFailed`. The [simulated RRAM test](../../crates/baosk-env/tests/rram_persistence.rs) uses a different credential and software crypto; these runs cannot be joined into a physical persistence result.

No target build, flash, power cycle, human input, browser ceremony or board measurement here. The [default feature](../../services/baosk-ctap-svc/Cargo.toml) selects the [small responder](../../crates/baosk-usb/src/bringup.rs). A physical run should identify the full-worker and GPIO configuration, use disposable test state and verify a new assertion with the registered public key. Check the [store startup path](../../services/baosk-store-svc/src/main.rs) before planning recovery experiments: it can format on an open error. A clean cold start would not establish torn-write recovery.
