---
type: Overview
title: Dabaoski
description: A USB-C FIDO2 security key for passkeys, hardware-backed OpenSSH ES384, Linux login and LUKS2 disk unlock.
resource: /README.md
status: active
generated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - { resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI", title: "Product guide, touch diagram, image checks and OpenSSH capability overview" }
  - { resource: /docs/OPENSSH_ES384_SK.md, title: "P-384 key type, firmware defaults and OpenSSH compatibility" }
  - { resource: /docs/WALKTHROUGH.md, title: "Dabao touch, signing and reboot walkthrough" }
  - { resource: /docs/DAILY_DRIVER_FIDO2.md, title: "Linux enrollment and recovery" }
  - { resource: /design/service-decomposition/option3-report.gem4n.md, title: "Process boundaries and signed image sizes" }
  - { resource: /docs/LIBSTD_ABORT_EXPERIMENT.md, title: "Four-service build comparison" }
  - { resource: "https://baochip.github.io/dabao/pinout/", title: "Dabao front view and pad numbering" }
---

# Dabaoski — a FIDO2 security key you can build

Dabaoski is open-source firmware that turns a [roughly $12 Baochip Dabao](https://baochip.com/dabao-intro/)
into a **USB-C security key**. Carry your passkeys and SSH identities, sign
files and unlock an encrypted Linux disk with the same key.

**Hardware-backed ES384 comes standard.** On [compatible OpenSSH systems](docs/OPENSSH_ES384_SK.md),
`ssh-keygen -t ecdsa384-sk` creates a P-384 key on the Dabao. The default
firmware also supports `ecdsa-sk` (P-256). The [daily-driver build](docs/DAILY_DRIVER_FIDO2.md#0-recommended-le-baoski-daily-driver-build--flash-profile-recipe-b)
adds `ed25519-sk` so you can carry **all three OpenSSH security-key types** on one board.

| Use it for | What you can do |
| --- | --- |
| **[WebAuthn passkeys](#why-a-lookalike-site-cant-use-your-passkey)** | Save passkeys in encrypted storage on the board or use it as a second factor. Manage individual credentials with a PIN. |
| **[OpenSSH](docs/DAILY_DRIVER_FIDO2.md#2-openssh-ecdsa384-sk-ed25519-sk--ecdsa-sk)** | Require a PIN and touch for signing. Create a resident key with `-O resident` and load it on a new laptop with `ssh-add -K`. |
| **[Linux login and sudo](docs/DAILY_DRIVER_FIDO2.md#3-pam-u2f-sudo-login-screen-unlock)** | Require a touch alongside your password for login, screen unlock or administrative commands with `pam-u2f`. |
| **[Disk unlock](docs/DAILY_DRIVER_FIDO2.md#4-systemd-cryptenroll-luks2-full-disk-encryption)** | Enroll a LUKS2 volume with `systemd-cryptenroll`. At boot, the key derives an unlock secret using `hmac-secret`. |
| **[PIV smartcard](docs/PIV_SMARTCARD.md)** | With a custom Xous image, use P-256 and P-384 certificates over USB CCID alongside FIDO2. |

**No soldering or extra buttons.** Plug in a USB-C data cable and
[touch two gold pads](#what-a-touch-proves-and-when-a-pin-matters) to approve
a signature. An [isolated signing service](#eight-isolated-services)
returns the signature without exposing the private key to your computer.
Watch it happen in the [Linux desktop apps](desktop/README.md#choose-an-app)
or [try the simulator](desktop/README.md#build-and-try-the-simulator) without a board.

**On this page**

<!-- Refresh the outline with `rkt toc --max-depth 2 README.md`. -->

<nav id="rekon-toc" aria-label="Table of contents">

- [How the key protects a sign-in](#how-the-key-protects-a-sign-in)
- [Firmware capabilities](#firmware-capabilities)
- [Technical tidbits](#technical-tidbits)
- [Build and try Dabaoski](#build-and-try-dabaoski)
- [Eight isolated services](#eight-isolated-services)
- [Verified on silicon](#verified-on-silicon)
- [Resource map](#resource-map)

</nav>

## How the key protects a sign-in

### Why a lookalike site can't use your passkey

When you register a passkey, the site keeps a public key. At sign-in, your
browser checks which site is asking, and Dabaoski signs a fresh challenge
for that site. A lookalike domain can't request the real site's credential.
Yesterday's signature won't answer today's challenge.

### What a touch proves and when a PIN matters

**Touch confirms someone is there.** Face the components toward you and
touch [PB12 and GND](https://baochip.github.io/dabao/pinout/) together when
prompted. Cancel the request instead and the key stops waiting.

![With USB-C at the top, touch PB12 (pin 26) and GND (pin 25) together, then lift.](docs/dabao-touch.svg)

**A PIN adds something only you should know.** Anyone holding the board can
touch it. Enter the key's PIN in the browser or system prompt when asked.
The key checks it locally; the website never receives it.

You can [set a PIN and manage saved credentials](docs/DAILY_DRIVER_FIDO2.md#14-set-a-fido2-pin--inspect-resident-keys).
For SSH, `-O verify-required` requests a PIN as well as a touch.
For stricter policies, [configure the firmware](docs/FEATURES.md#3-ctap-21-policies--on-device-largeblobs-cratesbaosk-env-servicesbaosk-ctap-svc)
to require verification for every sign-in, enforce a six-character minimum
or protect credentials from discovery without a PIN.

### What travels with you

- **Resident credentials** live in encrypted storage on the board. A new
  computer can discover them after verification. The default build allows
  32; the [Linux daily-driver build](docs/DAILY_DRIVER_FIDO2.md) allows 64.
- **Non-resident credentials** use no resident slots. For example, OpenSSH
  normally saves a file containing a wrapped key handle. Keep the file:
  signing needs both that handle and the original Dabao.

In both cases, Dabaoski wraps the signing key with a key derived from the
chip. Copying the encrypted data onto another board won't let it sign.

Enroll a second key for account recovery. For disk unlock, keep an offline
[LUKS2 recovery key](docs/DAILY_DRIVER_FIDO2.md#43-step-1-mandatory--enroll-an-offline-recovery-key-first)
and check that Dabao starts automatically at power-on.

## Firmware capabilities

The standard build speaks **FIDO2 / CTAP 2.1 over USB**. Here's what you
get on the bare board and what you can [enable at build time](docs/FEATURES.md).

| Capability | Standard build | Optional features |
| --- | --- | --- |
| Signing | ES256 (P-256) and [ES384 (P-384)](docs/OPENSSH_ES384_SK.md) | Ed25519; [raw ES256/ES384 signatures](crates/baosk-vendor/README.md) with touch confirmation |
| User verification | PIN protocols 1 and 2, `minPinLength`, `credProtect` | Require verification on every sign-in or restrict PIN clients to protocol 2 |
| Credential management | List and delete resident credentials, 32 slots by default | Raise the slot limit and report usage via [device telemetry](crates/baosk-vendor/README.md) |
| Application data | Derive secrets with `hmac-secret` and store credential-bound data with `credBlob` | Store larger encrypted payloads with `largeBlobs` |
| Attestation | Self-attestation | Batch attestation with lock-once provisioning |

**Custom Xous images** can [expand the credential store to 256 KiB](docs/FEATURES.md#7-opt-in-256-kib-rram-storage-expansion-keysize-256k----keysize)
or add a [PIV smartcard over USB CCID](docs/PIV_SMARTCARD.md).

**Experimental:** The [CTAP 2.2 helpers](crates/baosk-ctap22/README.md#upstream-opensk-integration-hooks-required-for-live-fido_2_2-dispatch)
cover registration-time secret derivation, PIN complexity and payment
extensions. These and the ML-DSA vault still need OpenSK integration
before browsers can use them.

## Technical tidbits

### Eight processes, smaller than the original four

Each isolated Xous process brings along part of Rust's standard library.
Our C3 build profile rebuilds `libstd` for size and aborts immediately on
panic. That cut a [minimal service from 84 to 16 KiB](docs/LIBSTD_ABORT_EXPERIMENT.md)
and **saved 380 KiB** on the four-service key. Even the eight-service build
fits comfortably in Dabao's stock 872.75 KiB app partition.

| [Reference build](design/service-decomposition/option3-report.gem4n.md) | Signed image | Space left |
| --- | ---: | ---: |
| Four services, [prebuilt `libstd`](docs/LIBSTD_ABORT_EXPERIMENT.md#21-four-service-comparison-across-all-five-configurations) | 732.52 KiB | 140.23 KiB |
| Same four services, C3 | 352.52 KiB | 520.23 KiB |
| Seven services, C3 with USB, controls and indicators split out | 432.52 KiB | 440.23 KiB |
| [Eight services](#eight-isolated-services), C3 with experimental ML-DSA | 504.52 KiB | 368.23 KiB |

An eight-service image with Ed25519, 64 resident slots, 2 KiB of `largeBlobs`
and vendor commands came to **565 KiB**. The 44 KiB credential store is
separate from the app partition.

### Borrow your keyboard's LED

The bare board has no LED. With serial status enabled,
[`baosk-monitor watch --scroll-lock`](docs/WALKTHROUGH.md#step-4--virtual-led-blink-config--wink-test)
can blink your keyboard's Scroll Lock LED when a touch is due. Prompts
travel over USB serial while FIDO2 uses a separate HID interface on the same cable.

### Look inside the chip

Baochip publishes the [board design](https://github.com/baochip/dabao)
and [chip layouts](https://baochip.com/#layouts). The Baochip-1x supports
infrared inspection (IRIS) and supplies hardware randomness, AES instructions
and accelerated SHA-256/384.

## Build and try Dabaoski

### Without a board

Try [Omni in simulator mode](desktop/README.md#build-and-try-the-simulator)
to create a test passkey, simulate a touch and see the result of each step.
For a terminal-only check, the root Rust workspace runs on the host without
the Xous toolchain:

```sh
cargo test --locked --workspace
cargo build --locked --release -p baosk-monitor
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
| Use Ed25519 SSH keys and status-only feedback | Follow [Recipe B+](docs/DAILY_DRIVER_FIDO2.md#0-recommended-le-baoski-daily-driver-build--flash-profile-recipe-b). |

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

## Eight isolated services

[OpenSK](https://github.com/google/OpenSK) handles the FIDO2 protocol.
The [Xous microkernel](https://github.com/betrusted-io/xous-core) gives each
service its own hardware-protected address space. The protocol parser sends
the signing service a message and a wrapped handle. It gets a signature back
without needing to read the private signing key.

The first four services are the default `4elf` build. `opt3` separates
three more jobs, and `opt3-pqc` adds the eighth. Use the same `--topology`
for both build and packaging.

| Service | Responsibility | Reference size |
| --- | --- | ---: |
| [Protocol](services/baosk-ctap-svc/src/main.rs) | Parse CTAP requests, apply OpenSK policy and coordinate replies. | 157.4 KiB |
| [Presence](services/baosk-presence-svc/README.md) | Read the touch pads or an external button and report the outcome. | 46.4 KiB |
| [Signing vault](services/baosk-crypto-svc/src/main.rs) | Generate signing keys and wrap them with ChaCha20-Poly1305. | 87.2 KiB |
| [Storage](services/baosk-store-svc/README.md) | Encrypt and authenticate records with a separate chip-bound key. | 45.5 KiB |
| [USB transport](services/baosk-hid-svc/src/main.rs) | Exchange 64-byte FIDO HID packets and observe keepalives. | 26.7 KiB |
| [Control](services/dabao-ctl-svc/src/main.rs) | Handle serial commands, touch tuning and device settings. | 25.9 KiB |
| [Indicator](services/dabao-indicator-svc/src/main.rs) | Route prompts and winks to virtual or physical LEDs. | 18.7 KiB |
| [Post-quantum vault](services/baosk-pqc-svc/src/main.rs) | Run experimental ML-DSA-44/65 with its own stack and wrapping key. | 69.7 KiB |

Sizes are [individual service payloads](design/service-decomposition/option3-report.gem4n.md#3-exact-per-elf-size--inif-measurements)
from the eight-service C3 build, before package alignment and signatures.

## Verified on silicon

The [four-service hardware run](docs/SIZE_OPTIMIZATION.md#41-progressive-optimization-ladder)
on Dabao `X6PKYD` flashed a 365 KiB tuning image in **2.3 seconds**.
USB initialization took 3.8 ms and ping took 3.9–4.0 ms. These are
transport timings, not the time to sign in.

The [walkthrough](docs/WALKTHROUGH.md#part-2--step-by-step-live-walkthrough)
shows the touch readings, OpenSSH P-384 signature verification and
post-reboot checks. The [host tests](crates/baosk-env/tests/ctap21_extensions.rs)
exercise PIN policy, credential management and secret derivation across
simulated restarts.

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
- [Xous architecture](docs/XOUS_ARCHITECTURE.md) — follow messages across trust boundaries.
- [Service design](design/service-decomposition/proposal0.gem4n.md) and [measurements](design/service-decomposition/option3-report.gem4n.md) — compare the proposed split with the resulting builds.
- [Size optimization](docs/SIZE_OPTIMIZATION.md) — see where the [standard library](docs/LIBSTD_ABORT_EXPERIMENT.md) and [Xous packaging](docs/XOUS_PACKAGING_ANALYSIS.md) spend bytes.
- [Upstream issues](docs/UPSTREAM_ISSUES.md) — look up platform workarounds and proposed fixes.

### Finding the code

The [root workspace](Cargo.toml) holds host-testable libraries and the CLI.
[Xous services](services/README.md) and the [desktop workspace](desktop/README.md#contributor-map)
build separately. The `baosk-` and `dabao-` prefixes also appear in service
names and key derivation labels.

| Area | Code and references |
| --- | --- |
| FIDO2 | [OpenSK adapter](crates/baosk-env/README.md), [CTAP service](services/baosk-ctap-svc/README.md), [2.2 extensions](crates/baosk-ctap22/README.md), [vendor commands](crates/baosk-vendor/README.md) |
| Keys and storage | [Crypto](crates/baosk-crypto/README.md), [hardware SHA-2](services/baosk-xous-sha2/README.md), [encrypted store](crates/baosk-store/README.md), [PIV](crates/baosk-piv/README.md) |
| Touch and feedback | [Presence](crates/baosk-presence/README.md), [signalling](crates/baosk-signal/README.md), [monitor CLI](crates/baosk-monitor/README.md) |
| Transport | [USB](crates/baosk-usb/README.md), [keepalives](crates/baosk-hid-keepalive/README.md), [platform messages](crates/dabao-platform-ipc/src/lib.rs) |
| Firmware tools | [Build](scripts/build_services.sh), [package](scripts/package_apps.sh), [flash](scripts/dabao_flash.py), [verify](scripts/ctap_verify.py) |

*Dabaoski* is *Dabao* meets *The Big Lebowski*. A key that really ties the stack together.
