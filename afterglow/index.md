---
type: Article
title: "Dabaoski · A FIDO2 USB security key for Dabao"
description: "Turn a $9.50 open-hardware, IRIS-inspectable 22 nm Dabao into a FIDO2 / CTAP 2.1 + 2.2 security key running 8 MMU-isolated Xous Rust services—with native OpenSSH ecdsa384-sk, hardware crypto offload, and zero-part BIO captouch."
resource: /afterglow/index.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:google/antigravity", at: "2026-12-16" }
sources:
  - { resource: "agy://2b2b689b-2eb8-4464-b0c1-20b4eed48c3d", title: "Upgraded Afterglow copy to Dabaoski's 8-service Option 3 + PQC architecture, C3 libstd breakthrough, native OpenSSH ecdsa384-sk, live Dabao X6PKYD silicon metrics, zero-cost modularity, and opt-in frontier extensions" }
  - { resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9", title: "Parent session commissioning the Dabaoski website copy and technical accuracy pass" }
  - { resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q", title: "Updated the introduction to Dabaoski and set The Little Dabaoski in the shared masthead" }
  - { resource: "opencode://ses_d83a81695ffeXDqQlTD50rfIJ6", title: "New Da Baoski introduction: mistaken identity, sign-in, build choices, evidence, article sequence and Xous diagrams" }
  - { resource: "opencode://ses_d83f0ab2cffec6YmyLdkk0N7BC", title: "Earlier introduction: paired the two Xous schedules and selected routes into the board and host results" }
  - { resource: /design/afterglow/content0.gpt63a.md, title: "Map of the articles, hardware and diagrams" }
  - { resource: /design/pinout/README.md, title: "Linux reader, evidence in context and an introduction beyond the short plates" }
  - { resource: /design/pinout/features0.gpt63a.md, title: "Firmware inventory, experiments, hardware observations and build boundaries" }
  - { resource: /xous-diagrams/flow.ts, title: "The early and late schedules of a GetAssertion, including the worker’s first poll" }
  - { resource: /xous-diagrams/model.ts, title: "Processes, reverse callback and page loan" }
  - { resource: /pinout/index.md, title: "Linux probe, developer board and verifier" }
  - { resource: /pinout/presence.md, title: "PB12 and the optional Linux monitor" }
  - { resource: /pinout/sign-in.md, title: "Registration, account selection, local verification and sessions" }
  - { resource: /pinout/waiting.md, title: "OpenSK environment, Xous threads and the separate registration fixture" }
  - { resource: /pinout/wrapped.md, title: "Wrapped signing keys, credential IDs and development experiments" }
  - { resource: /diagrams/README.md, title: "Individual plate choices and scope" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-ctap-svc/Cargo.toml", title: "Bring-up default, alternate HID service and CTAP feature selection" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-ctap-svc/src/main.rs", title: "Direct and delegated HID workers and presence listener" }
  - { resource: "file:///home/rektide/src/le-baoski/docs/BUILD_AND_FLASH.md", title: "Section 7.5: observed GetInfo and board reboot" }
  - { resource: "file:///home/rektide/src/le-baoski/docs/FEATURES.md", title: "Full Dabao recipe, optional inputs, algorithms and profiles" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/system0.gpt63a.mdx", title: "The Env trait and the different representations of a signing key" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/using-a-key0.gpt63a.mdx", title: "The ordinary sign-in and what the browser remembers" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/README.md", title: "Earlier technical series; checked the scope of the Linux and extension examples against the later evidence inventory" }
---

::: {.introduction}
::: {.eyebrow}
OpenSK on Xous · Baochip-1x
:::

# It really ties the *identity together.* {#intro tabindex="-1"}

**Dabaoski** (`Dabao` + *The Big Lebowski*) turns a **$9.50 open-hardware, IRIS-inspectable 22 nm Dabao** into a **FIDO2 / CTAP 2.1 + 2.2 USB security key**—running **8 MMU-isolated Xous microkernel services** in pure Rust on stock upstream-signed firmware.

Carry passkeys, native OpenSSH `ecdsa384-sk` and `ed25519-sk`, `pam-u2f` sudo, and LUKS2 disk unlock with zero external parts. Right name, wrong Jeffrey Lebowski—and the Dude’s rug pays the price.
:::

::: {.reading}
::: {.copy}
## A name isn’t *proof.* {#sign-in}

Say both Jeffrey Lebowskis join the same bowling league. How does the league’s website tell them apart?

When the Dude registers his USB key, it creates a **credential** bound to his account and that site’s domain. The league gets a public key. The chip’s isolated vault uses the matching private key to sign. Even if both Jeffreys use the exact same display name, each gets a different pair.

Next time, the league sends a fresh challenge. The USB key signs an answer tied to the site and the challenge, never letting raw key material leave the vault. **The other Jeffrey’s signature won’t fit.** Neither will a phishing page, nor the Dude’s answer from last Thursday.
:::

::: {.copy}
## How do I *sign in?* {#using-the-key}

In your account’s security settings, choose **Add a security key** or **Add a passkey**, then pick the USB key. What happens next depends on where you use it.

**Password plus key (2FA).** Enter your password as usual; the site asks your Dabao to sign a fresh challenge as a phishing-resistant second factor.

**Passkey & WebAuthn PRF.** Discoverable credentials let the key look up accounts for a site—or unlock client-side encryption via `hmac-secret` and CTAP 2.2 `hmac-secret-mc` single-touch PRF.

**SSH, sudo & LUKS2.** Drive your Linux stack daily: native OpenSSH `ecdsa384-sk`, `ed25519-sk`, and `ecdsa-sk`, `pam-u2f` for login and `sudo`, and `systemd-cryptenroll` for LUKS2 full-disk encryption.

**PIN and touch.** Enter your key’s PIN locally for user verification (`ClientPIN` v1/v2). A touch proves someone is physically at the board.
:::
:::

::: {.bench}
::: {.print}
![Dabao in dark glasses with long, windswept hair and a golden halo.](art/tailwind-red.webp){width=2400 height=1200 loading=lazy}
:::

::: {.copy}
::: {.eyebrow}
Verified on live silicon
:::

## Proven on *Dabao hardware.* {#linux}

Plug a flashed Dabao (`1d50:6197`) into Linux and `fido2-token -I` answers with **FIDO 2.0 / 2.1** (and opt-in **2.2**), **`es256` and `es384` ON by default** (plus opt-in `ed25519`), `hmac-secret`, `credProtect`, `minPinLength`, `credBlob`, `CredentialManagement`, and `AuthenticatorConfig`. On live **Dabao `X6PKYD`** silicon: **`2.4–3.8 ms`** `CTAPHID_INIT`, **`3.9 ms`** `CTAPHID_PING`, **`2–4 ms`** Postcard+COBS serial RPC round-trips, and **`2.3 s`** single-USB-C flashing for 4-ELF C3 (**`6.6 s`** for 8-ELF C3), with reboot-persistent credentials and monotonic counters verified across restarts.

**Native OpenSSH ES384 (`ecdsa384-sk`) is real and verified end-to-end.** Damien Miller (`djmdjm`) landed `ssh-keygen -t ecdsa384-sk` (`sk-ecdsa-sha2-nistp384@openssh.com` / `webauthn-sk-ecdsa-sha2-nistp384@openssh.com`) in OpenSSH (December 2026, targeting 10.7+), tested against OpenSK’s ES384 implementation—now merged upstream in **`google/OpenSK`** (which Dabaoski tracks at `7d889497`, including unbounded CBOR credential ID v2).

**No onboard LED? No user buttons? No external parts needed.** Dabao’s `RESET` pulls `RUN` and `PROG` flips the USB mux—so Dabaoski turns bare hardware into a feature. Baochip-1x’s **700 MHz quad-core BIO coprocessor** senses capacitive touch across **`PB12` + `GND`** in the southeast corner, while USB CDC-ACM streams live virtual-LED status and captouch tuning to `baosk-monitor` and the desktop companion over the same USB-C cable.
:::
:::

::: {.engineering}
::: {.copy}
::: {.eyebrow}
Inside the firmware
:::

## One chip, *eight isolated services.* {#firmware}

Dabaoski started as **four** MMU-isolated Xous processes (`ctap`, `presence`, `store`, `crypto`) because every Rust `std` ELF carried an `84–119 KiB` tax inside stock Dabao’s `872.75 KiB` `APP_RRAM_LEN` partition. Rebuilding upstream Tier-3 Xous `libstd` with `-Z build-std=std,panic_abort -Z panic-immediate-abort` (**C3**) collapsed the minimal `std` service floor from **`84 KiB` to `16 KiB`** (`−380 KiB` reclaimed on 4 ELFs: **`352–365 KiB`** total, **`0`** unwind symbols)—unlocking **8 MMU-isolated Xous services** in **`505–565 KiB`** with **`+307–368 KiB` still free** on stock upstream-signed `xous.uf2`:

- **`baosk-ctap-svc`** — untrusted `google/OpenSK` CTAP 2.1/2.2 CBOR engine (**0** private-key symbols, **0** raw USB symbols).
- **`baosk-hid-svc`** — dedicated 64-byte FIDO HID + `CTAPHID_KEEPALIVE` edge (`27.4 KiB`, zero `rkyv`).
- **`baosk-crypto-svc`** — isolated classical vault: ES256, ES384, opt-in Ed25519, **hardware SCE ComboHash SHA-2** (`−41.6 KiB`, `0` software `sha2::`), **`112` RISC-V `Zkn` `aes32*`** hardware AES instructions, and TRNG CRNGT.
- **`baosk-pqc-svc`** — quarantined experimental **FIPS 204 ML-DSA-44 & ML-DSA-65** vault (`71.3 KiB`, dedicated `256 KiB` stack, `"baosk-pqc-v1"` keystore domain).
- **`baosk-store-svc`** — sole encrypted RRAM writer (`ChaCha20-Poly1305` AEAD, chip-bound `ParBlock` KDF): **44 KiB** stock (up to **215** ES384 resident keys), or opt-in **256 KiB** (`6.15×` / **~1,330** RKs via `--keysize`).
- **`baosk-presence-svc`** — purified physical UP gate (**0** `usb-bao1x`, **0** untrusted serial RX; bare-board `PB12`+`GND` BIO captouch).
- **`dabao-ctl-svc`** — reusable Dabao USB CDC-ACM telemetry, live captouch tuning & **Postcard+COBS / KV / JSONL** RPC bus (`26.5 KiB`, compile-time ceiling + runtime dial + power-cut-safe A/B RRAM settings).
- **`dabao-indicator-svc`** — reusable virtual-LED / WS2812 / GPIO / Scroll Lock output multiplexer (`19.1 KiB`, zero FIDO coupling).
:::

::: {.copy}
::: {.eyebrow}
Zero-cost modularity & frontier
:::

## Build what *you actually ship.* {#builds}

### Bare touch, breadboard, or keyboard LED {#touch}

Run bare with zero parts on **`PB12` + `GND`**, live-tune sensitivity over USB serial, and save settings atomically in power-cut-safe A/B RRAM (`slots 124/125`). Prefer external hardware? Select `bio-presence` (`PB1` touch + `PB5` WS2812 RGB) or `gpio-presence` (plain button + LED, stripping `bio-lib` for **`−23 KiB`**). With `baosk-monitor watch --scroll-lock`, Linux even mirrors touch prompts onto your keyboard’s Scroll Lock LED.

### Full CTAP 2.1 + 2.2, zero dead bytes {#storage}

Every optional feature—Postcard/KV/JSONL telemetry, HID keepalive, Scroll Lock blinker, `ed25519` (`ed25519-sk`), `ml-dsa`, `largeBlobs` (2 KiB or 3,980 B encrypted shards), CTAP 2.2 (`hmac-secret-mc`, Unicode `pinComplexity`, `thirdPartyPayment` SPC), strict PIN/UV policies, batch attestation, and vendor commands—compiles to **0 bytes and 0 symbols** when disabled.

### Opt-in frontier & upstream engineering {#services}

The entire 4-, 7-, or 8-service FIDO2 launch stack runs on **stock upstream-signed `xous.uf2`**—no OS fork needed. Opt-in frontier `xous.uf2` tracks push even further: **256 KiB (`6.15×`)** encrypted RRAM expansion (`--keysize`, ~1,330 RKs), a **1.89 MiB** app RRAM partition (`xous-core-rram`), and an isolated **USB CCID + NIST SP 800-73 ECC PIV smartcard** (`baosk-piv-svc`, P-256 & P-384 sign/ECDH + sharded X.509 certs in a second disjoint 256 KiB RRAM bank). Along the way, Dabaoski documented **10+ upstream `xous-core` and `betrusted-io/rust` findings** (`UP-1` multi-ELF `IniF`, `UP-3` HID timeout inversion, `UP-4` keystore `SingleBlock`, `UP-10` `SendKeyCode`, and prebuilt `libstd` unwind bloat).
:::
:::

::: {#pinout .reading-list}
## Five looks at *the key* {#articles}

1. [![](../rug/loom-royal-bus.svg){alt="" width=640 height=320 loading=lazy} **What survived the reboot?** [Start at a Linux terminal. Compare two builds that can ping, verify native OpenSSH `ecdsa384-sk`, and see what survives a restart.]{.teaser}](../pinout/index.html)
2. [![](../rug/dabao-pile.webp){alt="" width=640 height=320 loading=lazy} **Where do I touch?** [Find `PB12` + `GND` on the bare board, see why a pre-held finger doesn’t count, and watch live captouch telemetry.]{.teaser}](../pinout/presence.html)
3. [![](../white-russian/dusk-bside.webp){alt="" width=640 height=320 loading=lazy} **One site, three accounts, one match** [See what a PIN reveals, what `credProtect` hides, what the site checks, and why unplugging doesn’t sign you out.]{.teaser}](../pinout/sign-in.html)
4. [![](../dark-frames/tailwind.webp){alt="" width=640 height=320 loading=lazy} **Who’s listening while the key waits?** [Follow a registration through Xous IPC, see how Cancel wins without a touch, and see how C3 shrank the floor from 84 KiB to 16 KiB.]{.teaser}](../pinout/waiting.html)
5. [![](../rug/foil-kilim.webp){alt="" width=640 height=320 loading=lazy} **What left the chip?** [Unpack a 241-byte credential ID, inspect 44 KiB vs. 256 KiB RRAM, hardware `Zkn` AES + ComboHash SHA-2, and isolated ML-DSA.]{.teaser}](../pinout/wrapped.html)
:::

::: {.diagrams}
::: {.copy}
::: {.eyebrow}
[Interactive diagrams](../xous-diagrams/index.html)
:::

## What runs *on Xous?* {#xous}

Inspect the [7-service Option 3 wiring](../xous-diagrams/index.html#wiring), the [8-service PQC topology](../xous-diagrams/index.html#opt3-pqc), the [4-service baseline](../xous-diagrams/index.html#4elf), and the [isolated ECC PIV smartcard](../xous-diagrams/index.html#piv). Then trace a full sign-in on the [earlier execution map](../xous-diagrams/index.html#legacy): follow [the touch on its way back](../xous-diagrams/index.html#reverse), [the signing request](../xous-diagrams/index.html#sign), and [the 4 KiB page Xous lends the vault](../xous-diagrams/index.html#lend).

Try changing just the timing. Touch arrives first, Cancel second. If [both arrive before OpenSK checks](../xous-diagrams/index.html#early), it takes the touch. If [both arrive while it waits for USB](../xous-diagrams/index.html#race), it sees Cancel in time to stop. These are possible paths through the code, reconstructed from source.
:::

::: {.proof}
[![At step 25 the touch reaches the worker. Cancel arrives at 28. Open the diagram at step 31, where the worker takes Cancel.](xous-flow.webp){width=1496 height=1030 loading=lazy}](../xous-diagrams/index.html#race)
:::
:::
