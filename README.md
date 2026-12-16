<!--
---
type: Overview
title: Dabaoski
description: A USB-C security key for two-factor authentication, device-bound passkeys, SSH and Linux disk unlock.
resource: /README.md
status: active
generated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - { resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI", title: "Dabaoski capabilities, touch diagram, human factors, wink service and credential isolation" }
  - { resource: /docs/OPENSSH_ES384_SK.md, title: "P-384 key type, firmware defaults and OpenSSH compatibility" }
  - { resource: /docs/WALKTHROUGH.md, title: "Dabao touch, signing and reboot walkthrough" }
  - { resource: /docs/DAILY_DRIVER_FIDO2.md, title: "Linux enrollment and recovery" }
  - { resource: /design/service-decomposition/option3-report.gem4n.md, title: "Process boundaries and build variants" }
  - { resource: /crates/dabaoski-crypto/src/vault.rs, title: "ES384 key wrapping, signing and reply" }
  - { resource: /services/dabaoski-presence-svc/README.md, title: "Input hardware, indicators and build options" }
  - { resource: /desktop/wink/src/main.rs, title: "Wink daemon control and command-line options" }
  - { resource: /docs/LIBSTD_ABORT_EXPERIMENT.md, title: "Four-service build comparison" }
  - { resource: "https://baochip.github.io/dabao/pinout/", title: "Dabao front view and pad numbering" }
---
-->

# Dabaoski — a USB-C security key for 2FA and passkeys

Dabaoski is open-source firmware that turns a [roughly $12 Baochip Dabao](https://baochip.com/dabao-intro/)
into a **FIDO2 security key**. Require a tap after your password, carry
device-bound passkeys between computers, or use the same key to sign in
over SSH and unlock a Linux disk.

**Hardware-backed ES384 comes standard.** Create a P-384 key with
[`ssh-keygen -t ecdsa384-sk`](docs/OPENSSH_ES384_SK.md) on compatible hosts.
Dabaoski keeps signing keys in an isolated vault, encrypts saved credentials
and turns [two bare pads into a touch sensor](#human-factors). No soldering
or companion app required.

**On this page**

<!-- Refresh the outline with `rkt toc --max-depth 2 README.md`. -->

<nav id="rekon-toc" aria-label="Table of contents">

- [Two-factor authentication and passkeys](#two-factor-authentication-and-passkeys)
- [Human factors](#human-factors)
- [Eight isolated services](#eight-isolated-services)
- [Build and try Dabaoski](#build-and-try-dabaoski)
- [Verified on silicon](#verified-on-silicon)
- [Resource map](#resource-map)

</nav>

## Two-factor authentication and passkeys

| Where | What Dabaoski adds |
| --- | --- |
| **WebAuthn** | Register a security key as your second factor or save a passkey on the board. [Manage individual credentials](docs/DAILY_DRIVER_FIDO2.md#14-set-a-fido2-pin--inspect-resident-keys) with your FIDO2 PIN. |
| **[OpenSSH](docs/DAILY_DRIVER_FIDO2.md#2-openssh-ecdsa384-sk-ed25519-sk--ecdsa-sk)** | Sign logins and files with `ecdsa-sk` (P-256) or `ecdsa384-sk` (P-384). The daily-driver build adds `ed25519-sk`. Use `-O verify-required` for PIN plus touch. |
| **[Linux login and sudo](docs/DAILY_DRIVER_FIDO2.md#3-pam-u2f-sudo-login-screen-unlock)** | Pair `pam-u2f` with your password to require the physical key for login, screen unlock or administrative commands. |
| **[LUKS2](docs/DAILY_DRIVER_FIDO2.md#4-systemd-cryptenroll-luks2-full-disk-encryption)** | Enroll with `systemd-cryptenroll`. Dabaoski derives an unlock secret using `hmac-secret` and can require a PIN and a touch at boot. |
| **[PIV smartcard](docs/PIV_SMARTCARD.md)** | A custom firmware build adds P-256 and P-384 keys and X.509 certificates over USB CCID (NIST SP 800-73). |

**[CTAP 2.1 options](docs/FEATURES.md)**

- **Verification:** PIN protocols 1 and 2, `minPinLength`, `alwaysUv` and all three `credProtect` levels.
- **Storage:** `credBlob` for credential-bound data and optional encrypted `largeBlobs`.
- **Attestation:** self-attestation by default or [batch attestation with lock-once provisioning](crates/dabaoski-vendor/README.md).

For custom tools, Dabaoski's optional [signing command](crates/dabaoski-vendor/README.md)
requires a fresh touch and signs under a separate application label, keeping
those signatures distinct from WebAuthn assertions.

<details>
<summary>Passkey basics: why can't a lookalike site use my key?</summary>

When you register a passkey, the site keeps a public key. At sign-in, your
browser checks which site is asking, and Dabaoski signs a fresh challenge
for that site. A lookalike domain can't request the real site's credential.
Yesterday's signature won't answer today's challenge.

</details>

<details>
<summary>What does a touch prove, and when do I need a PIN?</summary>

**Touch confirms someone is there.** Anyone holding the board can touch it.
**A PIN adds something only you should know.** Enter the key's PIN in the
browser or system prompt when asked. The key checks it locally; the website
never receives it.

You can [set a PIN and manage saved credentials](docs/DAILY_DRIVER_FIDO2.md#14-set-a-fido2-pin--inspect-resident-keys).
With `credProtect` set to require verification, someone who finds your
key needs the PIN to discover and use that credential.

</details>

<details>
<summary>Resident vs. non-resident keys: what travels with me?</summary>

- **Resident credentials** live in encrypted storage on the board. A new
  computer can discover them after verification. For SSH, create one with
  `-O resident` and load it with `ssh-add -K`. The default build allows
  32; the [Linux daily-driver build](docs/DAILY_DRIVER_FIDO2.md) allows 64.
- **Non-resident credentials** use no resident slots. For example, OpenSSH
  normally saves a file containing a wrapped key handle. Keep the file:
  signing needs both that handle and the original Dabao.

In both cases, Dabaoski wraps the signing key with a key derived from the
chip. Copying the encrypted data onto another board won't let it sign.

Enroll a second key for account recovery. For disk unlock, keep an offline
[LUKS2 recovery key](docs/DAILY_DRIVER_FIDO2.md#43-step-1-mandatory--enroll-an-offline-recovery-key-first)
and check that Dabao starts automatically at power-on.

</details>

## Human factors

| How you confirm | Input | Feedback | [Firmware option](services/dabaoski-presence-svc/README.md) |
| --- | --- | --- | --- |
| **Touch the bare board** | Bridge `PB12` and `GND` with one finger | Host prompt, optional desktop overlay | `bare-presence` (default) |
| **Touch an external pad** | Capacitive pad on `PB1` | WS2812 RGB LED on `PB5` | `bio-presence` |
| **Press a physical button** | Momentary switch from `PB1` to ground | Single-color LED on `PB5` | `gpio-presence` |

![With components facing you and USB-C at the top, touch PB12 (pin 26) and GND (pin 25) together, then lift.](docs/dabao-touch.svg)

**One tap per request.** If your finger is already on the pad, lift it and
tap again. On a [tuning build](docs/WALKTHROUGH.md#step-3--live-pb12-capacitive-touch-tuning),
watch the waveform in [Omni](desktop/README.md#choose-an-app) and
[adjust sensitivity and debounce](docs/SETTINGS.md) before saving them.

### Desktop prompts with systemd

The bare Dabao has no LED. **Dabaoski Wink** shows winks and touch requests
on your Linux desktop. Clicking the overlay dismisses it. Only a physical
touch on the key confirms a request.

With [`dabaoski-wink` installed](desktop/README.md#run-wink-as-a-systemd-user-service) in
`/usr/local/bin` and [serial status enabled](desktop/README.md#connect-a-dabao),
install the [systemd user service](desktop/systemd/dabaoski-wink.service)
from the repo root:

```sh
install -Dm644 desktop/systemd/dabaoski-wink.service \
  ~/.config/systemd/user/dabaoski-wink.service
systemctl --user daemon-reload
systemctl --user enable --now dabaoski-wink.service
dabaoski-wink trigger
```

`trigger` previews the overlay even without a board. Prefer a physical light?
The [monitor](docs/WALKTHROUGH.md#step-4--virtual-led-blink-config--wink-test)
can blink your keyboard's Scroll Lock LED instead.

## Eight isolated services

**The process that reads a login request never gets the raw signing key.**
Dabaoski separates protocol handling, touch, signing and storage into four
MMU-isolated processes. The expanded build gives USB, serial control and
feedback their own processes too. An eighth isolates experimental post-quantum signing.

| Dabaoski service | Security boundary |
| --- | --- |
| [Authenticator](services/dabaoski-ctap-svc/src/main.rs) | Applies PIN, credential and touch policy before requesting a signature by handle. |
| [Presence](services/dabaoski-presence-svc/src/hardware.rs) | Reads the physical input. Acknowledging a request to check for touch is separate from reporting a confirmed tap. |
| [Signing vault](services/dabaoski-crypto-svc/src/main.rs) | Generates keys from checked hardware entropy. Returns public keys, wrapped handles and signatures while keeping private scalars in the vault. |
| [Credential store](services/dabaoski-store-svc/src/main.rs) | Encrypts and authenticates records in on-chip RRAM with a [chip-derived key](services/dabaoski-xous-keystore/src/lib.rs) independent of the vault's wrapping key. |
| [FIDO HID](services/dabaoski-hid-svc/src/main.rs) | Handles 64-byte USB reports so the key can send keepalives and accept cancellation while waiting for a touch. |
| [Serial control](services/dabao-ctl-svc/src/main.rs) | The [tuning interface](services/dabaoski-presence-svc/src/delegated.rs) can adjust sensitivity and request samples. It has no command to confirm a touch. |
| [Indicator](services/dabao-indicator-svc/src/main.rs) | Drives physical LEDs and mirrors prompts to the desktop without blocking the touch sensor. |
| [Post-quantum vault](services/dabaoski-pqc-svc/src/main.rs) | Runs ML-DSA-44/65 (FIPS 204) with its own wrapping key and worker stack, separate from the classical signing keys. |

<details>
<summary>Inside a Dabaoski ES384 signature</summary>

Our [signing client](services/dabaoski-crypto-svc/src/lib.rs) sends the message
and a **76-byte handle** to the vault. That's a 12-byte nonce, the 48-byte
encrypted P-384 scalar and a 16-byte ChaCha20-Poly1305 tag. The tag also
binds the handle to its algorithm.

The [vault](crates/dabaoski-crypto/src/vault.rs) unwraps the scalar in private
memory and writes the DER signature back to the request page. Our
[ComboHash driver](services/dabaoski-xous-sha2/README.md#3-supported-algorithms-including-hardware-sha-384)
accelerates SHA-384 for both the message digest and RFC 6979 nonce generation.

</details>

The [CTAP 2.2 helpers](crates/dabaoski-ctap22/README.md#upstream-opensk-integration-hooks-required-for-live-fido_2_2-dispatch)
and ML-DSA vault are experimental. Neither is exposed to browsers yet.

## Build and try Dabaoski

### Without a board

Try [Omni in simulator mode](desktop/README.md#build-and-try-the-simulator)
to create a test passkey, simulate a touch and see the result of each step.
For a terminal-only check, the root Rust workspace runs on the host without
the Xous toolchain:

```sh
cargo test --locked --workspace
cargo build --locked --release -p dabaoski-monitor
```

### Prepare a Dabao

For a new board, follow [base firmware setup](docs/BUILD_AND_FLASH.md#2-obtaining-matching-loaderuf2-and-xousuf2)
and install the [Linux USB permissions](docs/DAILY_DRIVER_FIDO2.md#12-udev-rules-for-dabao-1d506197--modemmanager-ignore).
The development image needs a developer-mode board with matching `loader.uf2`
and `xous.uf2` from `xous-core@ce9a96e16`. **Entering developer mode permanently
erases factory-provisioned secrets.**

Pick the firmware for the job:

| Goal | Build |
| --- | --- |
| Try passkeys and SSH with the bare board | Use the four-service commands below. This build omits serial feedback. |
| Watch touches in the desktop apps | Use the [Postcard tuning build](docs/WALKTHROUGH.md#step-1--build-c3-ultra-small-package--flash-terminal-b), then [connect the apps](desktop/README.md#connect-a-dabao). |
| Use Ed25519 SSH keys and status-only feedback | Follow [Recipe B+](docs/DAILY_DRIVER_FIDO2.md). |

### Build, flash and check the key

From the repo root, with Rust nightly, `rust-src`, the
[packaging tools](docs/BUILD_AND_FLASH.md#5-packaging-all-four-services-into-appsuf2)
and Python's `pyserial` installed:

```sh
./scripts/build_services.sh --profile c3 --topology 4elf
./scripts/package_apps.sh --topology 4elf --xous-core /path/to/xous-core
```

Hold **PROG** while plugging in USB-C to enter `boot1`. Set `DABAO_PORT`
to the board's serial port, then flash the packaged app and boot Xous:

```sh
export DABAO_PORT=/dev/ttyACM0
python3 scripts/dabao_flash.py flash .test-agent/hil/apps.uf2
python3 scripts/dabao_flash.py cmd boot 0.5
```

Once the board reconnects, `fido2-token -L` should list a Dabao with USB ID
`1d50:6197`. Try registering a passkey at [webauthn.io](https://webauthn.io)
and signing in with it, or [create an SSH key and sign a file locally](docs/WALKTHROUGH.md#step-5--validate-openssh-ecdsa384-sk-es384--nist-p-384-end-to-end).

<details>
<summary>Build variants, image sizes and credential storage</summary>

Use the same `--topology` on both commands: `4elf` for four processes,
`opt3` for seven or `opt3-pqc` for eight. The [C3 reference images](design/service-decomposition/option3-report.gem4n.md)
use 353, 433 and 505 KiB respectively. Rebuilding [Rust's standard library](docs/LIBSTD_ABORT_EXPERIMENT.md)
saved 380 KiB across the original four services.

The 44 KiB credential store is separate from the app partition. A custom
Xous image can [expand it to 256 KiB](docs/FEATURES.md#7-opt-in-256-kib-rram-storage-expansion-keysize-256k----keysize).

</details>

## Verified on silicon

The [four-service walkthrough on Dabao X6PKYD](docs/WALKTHROUGH.md#part-2--step-by-step-live-walkthrough)
shows OpenSSH verifying a P-384 signature before and after a reboot.
It also shows the touch sensor disarming when the host cancels a request.
The [host tests](crates/dabaoski-env/tests/ctap21_extensions.rs) exercise PIN
policy, credential management and secret derivation across simulated restarts.

## Resource map

### Using the key

- [Can I unplug my security key now?](blog/wave0/using-a-key0.gpt63a.mdx) — follow a sign-in and see what stays in the browser.
- [Dabao walkthrough](docs/WALKTHROUGH.md) — compare your terminal output with a working board.
- [Desktop apps](desktop/README.md) — choose a dashboard, a single view or the wink overlay.
- [Device settings](docs/SETTINGS.md) — preview touch sensitivity and blink timing, then save them.
- [Linux setup](docs/DAILY_DRIVER_FIDO2.md) — enroll SSH, PAM and LUKS2 credentials and plan recovery.
- [OpenSSH P-384](docs/OPENSSH_ES384_SK.md) — check client and server support and choose a fallback.
- [PIV smartcard](docs/PIV_SMARTCARD.md) — use certificates and smartcard tools with a custom Xous image.

### Building and measuring firmware

- [Feature catalog](docs/FEATURES.md) — compare flags, recipes and storage costs.
- [Build and flash](docs/BUILD_AND_FLASH.md) — set up Xous, package images and troubleshoot USB.
- [Development](docs/DEVELOPMENT.md) — move from host tests to [board checks](scripts/ctap_verify.py).
- [Dabaoski architecture](docs/XOUS_ARCHITECTURE.md) — how we run [OpenSK](https://github.com/google/OpenSK) across [Xous](https://github.com/betrusted-io/xous-core) services.
- [Service design](design/service-decomposition/proposal0.gem4n.md) and [measurements](design/service-decomposition/option3-report.gem4n.md) — compare the proposed split with the resulting builds.
- [Size optimization](docs/SIZE_OPTIMIZATION.md) — see where the [standard library](docs/LIBSTD_ABORT_EXPERIMENT.md) and [Xous packaging](docs/XOUS_PACKAGING_ANALYSIS.md) spend bytes.
- [Upstream issues](docs/UPSTREAM_ISSUES.md) — look up platform workarounds and proposed fixes.

### Finding the code

The [root workspace](Cargo.toml) holds host-testable libraries and the CLI.
[Firmware services](services/README.md) and the [desktop workspace](desktop/README.md#contributor-map)
build separately.

| Area | Code and references |
| --- | --- |
| FIDO2 | [OpenSK adapter](crates/dabaoski-env/README.md), [CTAP service](services/dabaoski-ctap-svc/README.md), [2.2 extensions](crates/dabaoski-ctap22/README.md), [vendor commands](crates/dabaoski-vendor/README.md) |
| Keys and storage | [Crypto](crates/dabaoski-crypto/README.md), [hardware SHA-2](services/dabaoski-xous-sha2/README.md), [encrypted store](crates/dabaoski-store/README.md), [PIV](crates/dabaoski-piv/README.md) |
| Touch and feedback | [Presence](crates/dabaoski-presence/README.md), [signalling](crates/dabaoski-signal/README.md), [monitor CLI](crates/dabaoski-monitor/README.md) |
| Transport | [USB](crates/dabaoski-usb/README.md), [keepalives](crates/dabaoski-hid-keepalive/README.md), [platform messages](crates/dabao-platform-ipc/src/lib.rs) |
| Firmware tools | [Build](scripts/build_services.sh), [package](scripts/package_apps.sh), [flash](scripts/dabao_flash.py), [verify](scripts/ctap_verify.py) |
