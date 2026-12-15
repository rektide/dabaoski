---
type: Article
title: "le Baoski · A security key, inside out"
description: "Experimental FIDO2 firmware for Dabao. Follow OpenSK through four Xous processes on Baochip-1x, or start at a Linux prompt."
resource: /afterglow/index.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
sources:
  - { resource: "opencode://ses_d83f0ab2cffec6YmyLdkk0N7BC", title: "Afterglow introduction: paired the two Switchyard schedules and selected routes into the board and host results" }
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
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/system0.gpt63a.mdx", title: "The Env trait and the different representations of a signing key" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/using-a-key0.gpt63a.mdx", title: "The ordinary sign-in and what the browser remembers" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/README.md", title: "Earlier technical series; checked the scope of the Linux and extension examples against the later evidence inventory" }
---

::: {.introduction}
::: {.eyebrow}
OpenSK on Xous
:::

# A security key, *inside out.* {#intro tabindex="-1"}

**le Baoski** is experimental FIDO2 firmware for Dabao, a little RISC‑V development board built around the Baochip‑1x.

Your laptop sees one USB security key. Inside, four programs work together. The one that handles sign‑in requests can ask for a signature without ever seeing the raw signing key.
:::

::: {.feature}
::: {.copy}
::: {.eyebrow}
[Switchyard](../xous-diagrams/index.html) / Interactive diagrams
:::

## Can you take back *a touch?* {#switchyard}

You’re signing in. You touch the board, then click **Cancel**. Both messages reach the key’s inbox, in that order. Is it going to sign?

Look at [the wiring inside the key](../xous-diagrams/index.html#wiring). One process runs OpenSK, the Rust library that speaks the key’s side of the USB conversation. We give it an [environment](https://github.com/djmdjm/OpenSK/blob/46a7593d853eb9c31f2380a177610bac229c27b6/libraries/opensk/src/env/mod.rs#L62-L97) that turns ordinary function calls into messages. Xous, the operating system, delivers them to three other processes: one watches for a touch, one stores records and one signs.

Follow [the touch on its way back](../xous-diagrams/index.html#reverse). A different thread takes Cancel from USB. Now move the moment the OpenSK worker first checks their shared inbox:
:::

::: {.proof}
[![Switchyard execution detail. The red touch path reaches the worker at step 25, the green Cancel path at 28. In this schedule the worker takes the packet at 31 and aborts at 32.](switchyard.webp){width=1496 height=1030}](../xous-diagrams/index.html#race)

::: {.caption}
**GetAssertion** / Two paths into the worker. [Inspect step 31 →](../xous-diagrams/index.html#race)
:::
:::

::: {.choices}
[**Both arrive before the check.** The worker sees the touch and goes on to sign. Cancel stays in the queue.](../xous-diagrams/index.html#early)

[**Both arrive while it waits for USB.** The first check found nothing. This time OpenSK examines Cancel first and stops.](../xous-diagrams/index.html#race)
:::

::: {.coda}
Switchyard reconstructs five paths through the code. These are possible orders of events, not measurements. Follow [a successful request](../xous-diagrams/index.html#sign) down to [the page of memory Xous lends to the signer](../xous-diagrams/index.html#lend). The signer gets an encrypted key handle and the message. It’s still up to OpenSK to decide when to ask.
:::
:::

::: {.bench}
::: {.print}
![Dabao in dark glasses with long, windswept hair and a golden halo.](art/tailwind-red.webp){width=2400 height=1200 loading=lazy}
:::

::: {.copy}
::: {.eyebrow}
Pinout / Five field notes
:::

## At a Linux *prompt* {#pinout}

If you have a Dabao already running le Baoski, [ask it what it speaks](../pinout/index.html). Use `fido2-token -L` to find its FIDO device, then `fido2-token -I` followed by that path. Even a stripped-down build can echo a ping. Only the full one answers `GetInfo` with the algorithms it supports.

On a developer-mode Dabao, the project made two discoverable credentials, one ES256 and one ES384. After a reboot the host sent back their IDs with fresh requests. **Both signatures verified against the original public keys.** Finding a credential *without* its ID after a restart was [a different experiment](../diagrams/index.html#J2), with simulated storage.
:::
:::

::: {.reading}
::: {.copy}
## Which button *do I press?* {#touch}

Neither one. The newer bare-board firmware watches for a change in capacitance at [PB12, next to ground](../pinout/presence.html). That came after the reboot test. There’s no sign-in light on the board, but with the optional serial feed, Linux can even [borrow the Scroll Lock light](../pinout/presence.html#borrow-the-keyboard-light).

If you enter a username and password first, the site can ask for a particular credential as your second factor. Start with a passkey instead and the computer may ask the key which accounts it can offer.

Touch tells the key someone is there. A PIN lets it check something you know. In a host test with [three accounts at one site](../pinout/sign-in.html), verifying with the PIN changes how many matches the key reports, from one to three.

When you add a key, you can also change your mind halfway through. [Try cancelling a registration](../tailwind/side-b.html#pause), then see [who’s still listening](../pinout/waiting.html) while OpenSK waits for you.
:::

::: {.copy}
## What goes *home with you?* {#storage}

When you add a key to an account, the site keeps a public key and a credential ID. Next time, it can [check a fresh signature](../diagrams/index.html#D4) against that public key. After that you can usually unplug the key and [stay signed in](../pinout/sign-in.html#can-i-unplug-it-now).

Here’s the odd part. For one kind of credential, that ID contains an encrypted copy of the signing key. [Open the 241-byte example](../pinout/wrapped.html) to see why the site still needs your Dabao, and [look inside its storage](../diagrams/index.html#G2) to see what fits in 44 KiB of resistive memory.

Could a credential also unlock an encrypted notebook? There’s [experimental code to derive a secret at registration](../diagrams/index.html#I2). That part of CTAP 2.2, the protocol between computer and key, works in a host test. The registration command doesn’t call it yet. The board reported FIDO 2.0 and 2.1.
:::
:::
