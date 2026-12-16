---
type: Article
title: "One site, three accounts, one match"
description: "How a PIN or a username changes which passkeys OpenSK can find, what a site verifies, and why unplugging a key leaves you signed in."
resource: /pinout/sign-in.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:openai/gpt-6.2-sol#high", at: "2026-12-16" }
sources:
  - { resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q", title: "Updated the account example’s project name to Dabaoski" }
  - { resource: "opencode://ses_d83a81695ffeXDqQlTD50rfIJ6", title: "Updated the account example’s attribution for the shared Da Baoski site" }
  - { resource: "opencode://ses_d842ba293ffeIV8KhXpw81jMFT", title: "Added the credential decision tree and set the signed-byte expression with the two-source diagram" }
  - { resource: /diagrams/E2.svg, title: "Which credentials pass the protection rule?" }
  - { resource: /diagrams/D4.svg, title: "Key and client contributions to the signature input" }
  - { resource: "opencode://ses_d84265ef5ffeqUWxcTeBVlOR1Y", title: "Traced the four host requests, PIN token state and signature input; wrote the account and recovery story" }
  - { resource: /design/pinout/features0.gpt63a.md, title: "User verification, credential policy and optional clients" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/ctap0.gpt63a.mdx", title: "Three-account teaching example and CTAP extensions" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/ctap0.gpt63a.md", title: "Host run, assertion count and direct-helper limits" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/using-a-key0.gpt63a.mdx", title: "Web sessions, second keys and recovery" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/using-a-key0.gpt63a.md", title: "Session and storage qualifications" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-env/tests/ctap21_extensions.rs", title: "Three IDs and four assertion outcomes at f9d848c7" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-env/src/customization.rs", title: "Dabao PIN and credential protection settings" }
  - { resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/token_state.rs", title: "Separate verified and present token state" }
  - { resource: "https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs", title: "Assertion selection, signing and user information filtering" }
  - { resource: "https://www.w3.org/TR/webauthn-3/#sctn-verifying-assertion", title: "WebAuthn assertion verification by the relying party" }
---

# One site, three accounts, one match

You look after a rehearsal calendar, so you’ve got three accounts on the same site: your own, the band’s and the venue’s. You saved all three on one security key. Why would it offer just one?

> **Donny.** A missing account may still be on the key. Entering a username first or verifying with the key’s PIN can change which accounts turn up.

## Two ways back in

In a Dabaoski host test, OpenSK finds one credential, then finds three. Nothing gets added in between. The difference is what the computer can tell the key about you.

Suppose the calendar uses a password and a key for two-factor authentication. You enter a username and password. Now the site knows which account you mean. It can hand the browser a list of credential IDs it registered for that account and ask for a signed answer from one of them.

Or the site offers **Sign in with a passkey** before you’ve typed a thing. The client can ask the key what it has for this site, leaving out the list. That takes a *discoverable* credential, also called a resident key. With verification and the right site policy, this can be the whole sign-in, without a site password.

Either way, the site talks to the browser through **WebAuthn**. The computer talks to the USB key through **CTAP**. When the site registered the credential, it kept a public key and a [credential ID](wrapped.md). This time it supplies a fresh challenge. The signed response is called an *assertion*.

## What the PIN changes

Two bits in the signed answer are worth getting to know.

**UP** (`0x01`), user presence, reports an interaction. On the bare Dabao the intended action is [touching PB12](presence.md). Anyone holding the board can do it.

**UV** (`0x04`), user verification, reports that the authenticator checked a local factor. Here that can be knowledge of the key’s PIN. Enter it in the browser or system security prompt. The site gets the signed flag, not your PIN. It still has to work out which account the credential belongs to.

If you’re reading [GetInfo on Linux](index.md), `clientPin: false` has a surprisingly friendly meaning here: the key supports a PIN and doesn’t have one set. The ordinary Dabao profile starts with a four-character minimum. OpenSK counts Unicode code points for that minimum, but bytes for the upper limit of 63 UTF-8 bytes.

> **Walter.** In OpenSK’s `ctap/client_pin.rs`, the PIN exchange starts a token with `begin_using_pin_uv_auth_token(env, false)`. That `false` answers “Is the user present?” In [the token state](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/token_state.rs#L114-L120) the result is `user_verified = true`, `user_present = false`. A client can get permission to request an assertion for this site and still owe the key a touch.

At registration the client can request a protection rule called `credProtect`. Give each calendar account a different one. Here’s the puzzle with those names standing in for the test’s three user IDs:

| Credential | Search by site, no UV | Name its ID, no UV | Search by site with UV |
| --- | --- | --- | --- |
| Personal · level 1 | Eligible | Eligible | Eligible |
| Band · level 2 | Hidden | Eligible | Eligible |
| Venue · level 3 | Hidden | Hidden | Eligible |

The interesting one is the band. The key won’t volunteer that credential to someone who can only touch it. But give it the exact ID and it can answer. That’s how entering a username first could make a difference. For the venue even the right ID isn’t enough.

### What came back

In `crates/baosk-env/tests/ctap21_extensions.rs`, the test `ctap21_cred_protect_levels_and_credential_management_over_rram` sends four requests through OpenSK. It uses simulated USB and storage, automatic presence and a policy that permits all three levels.

1. No list, no verification: the level 1 ID comes back alone.
2. Name level 2 without verification: success.
3. Name level 3 without verification: `CTAP2_ERR_NO_CREDENTIALS`.
4. No list, this time with PIN authorization: **one assertion and a count of three**.

Level 3 comes back first because it was created last. [OpenSK saves the other matches](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L1391-L1474) for `GetNextAssertion`. The test checks the first ID and count. How a browser presents those choices is up to the browser.

![Follow the band’s level 2 credential through the `credProtect` rule. There are two ways through: verify the user, or supply the band’s ID.](../diagrams/E2.svg)

Even an eligible credential can be discreet. Without UV, [the response code](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L1252-L1272) strips the username, display name and icon. The site can still recognize its opaque user ID.

There’s a way to make this puzzle disappear. In `crates/baosk-env/src/customization.rs`, `cred-protect-strict` sets a level 3 floor for **new** credentials. That’s distinct from `enforce-always-uv`, which makes verification a policy of the authenticator. Neither setting is needed just to have a PIN.

## What the site checks

Your browser can see the address bar. The key gets a relying party ID, usually a domain, and a hash of the browser’s client data. The signature covers exactly this concatenation:

![`authenticatorData || SHA-256(clientDataJSON)` — the key contributes the first part. The client sends the digest for the second.](../diagrams/D4.svg)

The first part starts with the relying party ID hash, flags and counter. The second commits to the original bytes containing the challenge, origin and operation type. The [site’s verification procedure](https://www.w3.org/TR/webauthn-3/#sctn-verifying-assertion) checks those values, the required flags, the credential’s relationship to the account and the signature under the saved public key.

The counter isn’t a count of visits to the calendar. This profile uses a [global counter with a random step of one to eight](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/ctap/mod.rs#L686-L692). Another site’s request can move it too.

## Can I unplug it now?

Usually, yes. Once the calendar accepts the assertion, your browser typically holds a session cookie. Pulling the key out takes away the ability to answer the next challenge. It leaves the open calendar right there. On a shared computer, **sign out**.

And if the key goes home in somebody else’s guitar case? Recovery depends on the site. A passkey on a physical key needn’t have a synced copy. Where the site supports a spare, it registers a second public key for the same account. The two devices never have to meet.
