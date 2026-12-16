---
type: Article
title: "Dabaoski · A USB security key for Dabao"
description: "Turn a Dabao into a FIDO2 security key. How second factors and passkeys work, what ran on the board, and what you can build with OpenSK on Xous."
resource: /afterglow/index.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:openai/gpt-6.2-sol#high", at: "2026-12-16" }
sources:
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
OpenSK on Xous
:::

# It really ties the *identity together.* {#intro tabindex="-1"}

**Dabaoski** is experimental firmware that turns a Dabao development board into a **FIDO2 USB security key**. Use it alongside your password or carry your passkeys from one computer to another.

In *The Big Lebowski*, two guys come to collect a debt. Right name. Wrong Jeffrey Lebowski. And it’s the Dude’s rug that pays the price.
:::

::: {.reading}
::: {.copy}
## A name isn’t *proof.* {#sign-in}

Say both Jeffrey Lebowskis join the same bowling league. How does the league’s website tell them apart?

When the Dude registers his USB key, it creates a **credential** just for his account at that site. The league gets a public key. The board uses the matching private key to sign. Even if both Jeffreys use exactly the same display name, each gets a different pair.

Next time, the league sends a fresh challenge. The USB key signs an answer tied to the site and the challenge. The league checks it against the public key on file. **The other Jeffrey’s signature won’t fit.** Neither will the Dude’s answer from last Thursday.
:::

::: {.copy}
## How do I *sign in?* {#using-the-key}

In your account’s security settings, choose **Add a security key** or **Add a passkey**. When the browser asks where to save it, pick the USB key. What happens on your next visit depends on the site.

**Password plus key (2FA).** Enter your password as usual. The site asks for the key you registered as a second factor.

**Passkey.** The key can look up accounts for this site. You may be able to choose yours and sign in without typing a username or password.

**PIN and touch.** Enter the key’s PIN in the browser or system prompt if asked. The key checks it locally. A touch tells the key someone is there. It can’t tell one Jeffrey from another.
:::
:::

::: {.bench}
::: {.print}
![Dabao in dark glasses with long, windswept hair and a golden halo.](art/tailwind-red.webp){width=2400 height=1200 loading=lazy}
:::

::: {.copy}
::: {.eyebrow}
On the board
:::

## What’s working *on Dabao?* {#linux}

On Linux, `fido2-token -L` lists connected keys. Run `fido2-token -I` with the Dabao’s device path to ask what it supports. The USB test build can echo a ping. Only the full OpenSK build answers `GetInfo` with its capabilities.

The project’s development board reported **FIDO 2.0 and 2.1**. It made two discoverable credentials, one ES256 and one ES384. After a reboot the computer supplied their IDs and asked for fresh signatures. **Both checked out against the original public keys.**

That test used a host program, not a website. The bare-board touch input came later.
:::
:::

::: {.engineering}
::: {.copy}
::: {.eyebrow}
Inside the firmware
:::

## One chip, *four programs.* {#firmware}

Your browser gives websites a standard way to ask for a credential: **WebAuthn**. Your computer talks to a USB key using **CTAP**. **OpenSK** is the Rust library that handles the key’s half of that conversation.

Can the program that reads USB packets get a signature without ever seeing the raw signing key? On Dabao’s **Baochip-1x** RISC-V chip, the **Xous** operating system gives four programs separate address spaces. Dabaoski turns OpenSK’s calls into messages between them:

- **CTAP** runs OpenSK and decides when to sign.
- **Presence** watches for a touch and reports it.
- **Storage** saves encrypted records in 44 KiB of on-chip resistive memory.
- **Crypto** makes signing keys. CTAP sends this service an encrypted handle and the message to sign. It gets a signature back.

The crypto service can use the chip’s AES instructions and SHA-2 engine. OpenSK still decides which requests to accept.
:::

::: {.copy}
::: {.eyebrow}
Build choices
:::

## What can I *change?* {#builds}

### The controls {#touch}

The bare build senses a touch at **PB12**, next to ground. Neither gold button is for sign-in. There’s no onboard prompt light. Fit an external button and LED, or a touch electrode and RGB light, and select the matching driver. With optional serial status, a Linux monitor can even blink your keyboard’s Scroll Lock light.

### The credentials {#storage}

The full build supports PINs and lets clients list and delete stored credentials. Build options include a six-character PIN minimum, mandatory verification, Ed25519 signatures and storage for larger application data blobs.

### The services {#services}

An alternative build moves USB reports into a separate service. You can also run OpenSK on a development computer with simulated inputs. In one such test, verifying the PIN changed the number of visible accounts at a single site from one to three.
:::
:::

::: {#pinout .reading-list}
## Five looks at *the key* {#articles}

1. [![](../rug/loom-royal-bus.svg){alt="" width=640 height=320 loading=lazy} **What survived the reboot?** [Start at a Linux terminal. Compare two builds that can ping and two ways to find a credential after a restart.]{.teaser}](../pinout/index.html)
2. [![](../rug/dabao-pile.webp){alt="" width=640 height=320 loading=lazy} **Where do I touch?** [Find the contact on the board and see why a finger already resting there doesn’t count.]{.teaser}](../pinout/presence.html)
3. [![](../white-russian/dusk-bside.webp){alt="" width=640 height=320 loading=lazy} **One site, three accounts, one match** [See what a PIN reveals, what the site checks and why unplugging doesn’t sign you out.]{.teaser}](../pinout/sign-in.html)
4. [![](../dark-frames/tailwind.webp){alt="" width=640 height=320 loading=lazy} **Who’s listening while the key waits?** [Follow a registration through Xous and find out who can still hear you click Cancel.]{.teaser}](../pinout/waiting.html)
5. [![](../rug/foil-kilim.webp){alt="" width=640 height=320 loading=lazy} **What left the chip?** [Unpack a 241-byte credential ID. The site has an encrypted copy of a signing key. Why does it still need your board?]{.teaser}](../pinout/wrapped.html)
:::

::: {.diagrams}
::: {.copy}
::: {.eyebrow}
[Interactive diagrams](../xous-diagrams/index.html)
:::

## What runs *on Xous?* {#xous}

Follow one sign-in through [the four programs](../xous-diagrams/index.html#wiring). Trace [the touch on its way back](../xous-diagrams/index.html#reverse), then [the request to sign](../xous-diagrams/index.html#sign) and [the page of memory Xous lends the signer](../xous-diagrams/index.html#lend).

Try changing just the timing. Touch arrives first, Cancel second. If [both arrive before OpenSK checks](../xous-diagrams/index.html#early), it takes the touch. If [both arrive while it waits for USB](../xous-diagrams/index.html#race), it sees Cancel in time to stop. These are possible paths through the code, reconstructed from source.
:::

::: {.proof}
[![At step 25 the touch reaches the worker. Cancel arrives at 28. Open the diagram at step 31, where the worker takes Cancel.](xous-flow.webp){width=1496 height=1030 loading=lazy}](../xous-diagrams/index.html#race)
:::
:::
