---
type: AuthorNote
title: "Can I unplug my security key now? — reader and evidence notes"
description: "A practical second entrance to OpenSK meets Xous, built around one reader’s questions about USB drives and web sessions."
resource: /blog/wave0/using-a-key0.gpt63a.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-13 }
sources:
  - { resource: "opencode://ses_d930e056fffeVGOWId7pPDKo66", title: "Recover campaign intent, research the reader question, run the host experiment and write the companion primer" }
  - { resource: "https://github.com/orgs/community/discussions/67791#discussioncomment-7106272", title: "Original questions, quoted with original capitalization" }
  - { resource: "https://docs.github.com/en/authentication/authenticating-with-a-passkey/about-passkeys", title: "Portable device-bound passkeys, sync and account authentication" }
  - { resource: "https://docs.github.com/en/authentication/authenticating-with-a-passkey/managing-your-passkeys", title: "Recovery and separate registrations" }
  - { resource: "https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/viewing-and-managing-your-sessions", title: "Web sessions and revocation" }
  - { resource: "https://www.w3.org/TR/webauthn-3/#sctn-credential-storage-modality", title: "Discoverable and wrapped credentials" }
  - { resource: "https://www.w3.org/TR/webauthn-3/#credential-key-pair", title: "Credential key pair and relying party scope" }
  - { resource: /crates/baosk-env/tests/rram_persistence.rs, title: "ES384 discovery without a credential list across simulated boots" }
  - { resource: /services/baosk-ctap-svc/src/main.rs, title: "Event and transport adapters for the OpenSK worker" }
  - { resource: /crates/baosk-env/src/lib.rs, title: "User presence wait and USB reception" }
  - { resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L390-L455", title: "OpenSK cancellation during the presence wait" }
---

# Reader notes for [Can I unplug my security key now?](using-a-key0.gpt63a.mdx)

Use this as the gentler follow-up to the launch and a recurring entry point
for people who don't write software. The open question for the Xous story is
how the key can keep listening to two parties while it waits. The question for
the CTAP course is how the computer can ask for a credential without naming it.

The excerpt comes from [a public reader question](https://github.com/orgs/community/discussions/67791#discussioncomment-7106272).
The sign-in is an illustrative ordinary web session, not a report that GitHub
has tested le-baoski. Account recovery, session lifetime and reauthentication
are site policy. The copy deliberately describes what the key can **do**:
[WebAuthn allows a wrapped credential source to leave the authenticator](https://www.w3.org/TR/webauthn-3/#sctn-credential-storage-modality).
The article describes the discoverable case.

## Evidence for the interlude

I ran `ctap2_es384_resident_credential_persists_across_simulated_rram_reboot`
as part of a passing host nextest selection. The [test](/crates/baosk-env/tests/rram_persistence.rs)
at `a68c7c2db8f41d765aed02ac651e58e50e46d2cf` uses a memory-backed store, a
known wrapping key and synthetic requests. It checks credential identity,
counter progression, signature shape and the wrong-key case. It reuses the
request hash; it is not a browser ceremony, a replay test or a physical
power cut. Fresh challenges in the main narrative refer to real web sign-in.
