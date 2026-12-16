---
type: Article
title: "Where do I touch?"
description: "Find PB12 on a bare Dabao, follow a touch through the filter, and see how Linux can lend the board a light."
resource: /pinout/presence.md
status: draft
generated: { by: "model:openai/gpt-6.3-astra", at: "2026-12-15" }
updated: { by: "model:google/antigravity", at: "2026-12-16" }
sources:
  - { resource: "agy://2b2b689b-2eb8-4464-b0c1-20b4eed48c3d", title: "Updated bare PB12 touch status with live Dabao X6PKYD measurements, A/B RRAM preference store, and Option 3 platform service separation" }
  - { resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9", title: "Parent session commissioning the Dabaoski website copy and technical accuracy pass" }
  - { resource: "opencode://ses_d83796ff0ffeTdaV8zvNhMHikj", title: "Linked public touch, feature selection, monitoring and filter sources" }
  - { resource: "opencode://ses_d83a70dd1ffeBZXnQFShDOVh0Q", title: "Updated the touch article’s project name to Dabaoski" }
  - { resource: "opencode://ses_d83a81695ffeXDqQlTD50rfIJ6", title: "Updated the project name in the touch and monitor article for the shared Da Baoski site" }
  - { resource: "opencode://ses_d842ba293ffeIV8KhXpw81jMFT", title: "Paired the filter’s glitch example with the pre-held input drawing" }
  - { resource: /diagrams/B4.svg, title: "Release and a new streak after arming while held" }
  - { resource: "opencode://ses_d84265ef5ffeqUWxcTeBVlOR1Y", title: "Reconciled the contact plate with the hardware choices, filter, monitor and feedback paths" }
  - { resource: /design/pinout/features0.gpt63a.md, title: "Physical inputs, serial tiers and indicator alternatives" }
  - { resource: /dabao/README.md, title: "Dabao v3c orientation, contacts and artwork provenance" }
  - { resource: "file:///home/rektide/r/le-baoski/campaign/presence-without-async.mdx", title: "External button and electrode designs before bare-board sensing" }
  - { resource: "file:///home/rektide/src/le-baoski/blog/wave0/xous0.gpt63a.mdx", title: "Physical action versus the presence service’s report" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-presence-svc/Cargo.toml", title: "Feature selection and stock Scroll Lock limitation at f9d848c7" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-presence-svc/src/hardware.rs", title: "Bare PB12 and two PB1 implementations" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-presence/src/logic.rs", title: "Filter, timing constants, indicators and host tests" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-presence-svc/src/main.rs", title: "Sampling cadence and event delivery" }
  - { resource: "file:///home/rektide/src/le-baoski/services/baosk-presence-svc/src/signal.rs", title: "Status stream and optional commands" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-monitor/README.md", title: "Monitor invocation and wire choices" }
  - { resource: "file:///home/rektide/src/le-baoski/crates/baosk-monitor/src/scroll_lock.rs", title: "Linux LED backend and event handling" }
---

# Where do I touch?

Look at the Dabao v3c on the rug. The two gold buttons are an excellent distraction. On a bare board running Dabaoski’s `board-dabao` presence profile, the sign-in input is one of the little gold holes along the edge. The Baochip-1x can sense a change in capacitance there.

> **Donny.** Wait for a prompt you started, then touch **PB12** beside ground. If your finger was already there, lift it and touch again.

![Dabao v3c, component side up, USB-C on the left. At the upper right, contact 26 (PB12) is immediately left of ground (25). The other marks show the optional external input (29) and light (35).](../dabao/presence.svg)

The bare board has no sign-in light. `PB12` means bit 12 of port B. It’s contact **26** in [Baochip’s numbering](https://github.com/baochip/dabao/blob/501ca3e0aac3ca84ece96a9212e0b49d3a6cd8cd/docs/pinout/pins.csv) and [bit 12 in the programmable I/O engine](https://github.com/betrusted-io/xous-core/blob/ce9a96e16c18aaff69a3a17635c177c3e4026df6/libs/bao1x-api/src/bio.rs#L626-L648), called BIO. No fingerprint reader is involved. Ground is a landmark. Neither **PROG** nor **RESET** is sampled for a touch.

This is the layout the [bare-board driver](https://github.com/rektide/dabaoski/blob/main/services/baosk-presence-svc/README.md#dabao-default-pinout) uses—turning Dabao’s lack of onboard buttons or LEDs into a zero-component feature powered by Baochip-1x’s **700 MHz quad-core BIO coprocessor**. On live Dabao **X6PKYD** silicon, bare `PB12` + `GND` settles to an untouched baseline around `51–55` counts (`delta=+0..+2` idle) and jumps to `delta=+10..+15` under a fingertip, confirming end-to-end OpenSSH `ecdsa384-sk` and WebAuthn prompts with no external parts.

## What counts as a touch?

Imagine the sensor settles at 100 counts on the desk. The ordinary threshold is five counts above that baseline. With the pad clear at the start of a check, what would the following readings do?

```text
sample       105   106   104   106   105   107
streak         1     2     0     1     2     3
                                             ↑ confirmed
```

This is a worked example. The dip to 104 wipes out the first two good readings. Three in a row earn **one** confirmation. Keeping your finger there won’t earn another. If the first reading when the check opens is already high, the filter waits for a release before it even starts counting.

![Now start with a finger already on PB12. Three high samples count for nothing until you lift it. The next three count. This is a filter example, not a timing measurement.](../diagrams/B4.svg)

The monitor aims to sample every 20 ms while active. That’s a sampling interval, not a promise of a 60 ms response. The host test `debounce_rejects_glitches_and_requires_release_if_preheld` in [`crates/baosk-presence/src/logic.rs`](https://github.com/rektide/dabaoski/blob/main/crates/baosk-presence/src/logic.rs) feeds the filter both a glitch and a held input.

> **Walter.** In [`services/baosk-presence-svc/src/hardware.rs`](https://github.com/rektide/dabaoski/blob/main/services/baosk-presence-svc/src/hardware.rs), `BarePresenceHardware::new` gives calibration 200 ms. If it gets no usable baseline, it averages the nonzero readings out of 16 samples. The filter requires a positive baseline and uses saturating subtraction: a dip below baseline counts as zero, not a huge positive delta. `captouch-sensitive` lowers the threshold from five to two counts. A failed sensor initialization leaves the check pending.
>
> The ordinary bare monitor sleeps between checks. With the optional tuning stream active, it can take idle readings and slowly adjust the baseline. Even watching the sensor changes when it samples.

## Two ways to add a light

The same Xous service can run with external parts. Both alternatives move the input to **PB1** and use **PB5** for feedback. Here’s how the drivers tell three different stories with the same light:

| Meaning | External electrode + RGB LED | External button + plain LED |
| --- | --- | --- |
| Waiting for you | Blue pulse, one second per cycle | Toggles every 240 ms |
| Locate this key | White, off, cyan, off in 80 ms steps | Toggles every 80 ms |
| Action recognized | Green for half a second | Steady on for half a second |

`bio-presence` drives the WS2812 RGB part. `gpio-presence` reads a switch, normally pulled high and active low. They’re alternatives. If several features are selected, GPIO wins over external BIO, which wins over bare PB12. With no backend selected the service stays pending. The [presence manifest](https://github.com/rektide/dabaoski/blob/main/services/baosk-presence-svc/Cargo.toml) lists the feature switches.

One development option beats them all: `dev-auto-presence` confirms after two active ticks **without a person**. It can be paired with the full OpenSK worker. That’s why a signed [user-presence bit](sign-in.md) alone can’t tell you which pad somebody touched.

## Borrow the keyboard light

On the bare board, watch the computer’s prompt. A FIDO `WINK` asks the key to identify itself; the bare driver’s `set_wink_led` does nothing. The separate CTAP `Selection` command actually asks for presence. Neither signs you into a site.

There’s a third way to see the wait. An image with `signal-serial-status` can send presence events over USB serial, alongside the FIDO interface. From the firmware checkout on Linux, choose one of [`baosk-monitor`’s views](https://github.com/rektide/dabaoski/blob/main/crates/baosk-monitor/README.md#usage):

```sh
cargo run -p baosk-monitor -- watch
cargo run -p baosk-monitor -- --raw watch
cargo run -p baosk-monitor -- watch --scroll-lock
```

The first draws terminal banners. The second adds the frames. The third can mirror events onto writable Linux keyboard LEDs under `/sys/class/leds/*::scrolllock/brightness`. Here **Linux** blinks the lamp. The separate device-driven `signal-scroll-lock` option expects keyboard behavior the pinned Xous USB service doesn’t provide; see [UP-10](https://github.com/rektide/dabaoski/blob/main/docs/UPSTREAM_ISSUES.md). The [Linux mirror](https://github.com/rektide/dabaoski/blob/main/crates/baosk-monitor/src/scroll_lock.rs) has a mock-backend test; results depend on the keyboard and permissions.

### Reading the stream

In the [status stream](https://github.com/rektide/dabaoski/blob/main/services/baosk-presence-svc/src/signal.rs), `BootReady` identifies the presence mode. `UpPrompt` means a check opened. `UpConfirmed` means the service recognized an action. Only the site can say whether it accepted a signature. The stream is best effort, and it’s off unless selected in the image.

With `signal-serial-tuning`, the monitor can also draw the difference between raw readings and baseline. Samples come about every 100 ms during active checks and 250 ms while streaming at idle. A sample marked `touched` means one reading met the threshold. The three-reading filter can finish between two lines of output.

Passive watching needs only transmission from the board. Commands such as `status`, `cap`, `level`, and `blink` also need `signal-serial-rx`, and `cap` needs tuning support and a sensor. The monitor recognizes JSON lines, key-value text and Postcard+COBS binary as they arrive (`2–4 ms` RPC round-trips on live silicon), and live sensitivity and blink preferences persist atomically in a **power-cut-safe A/B RRAM store** (`slots 124/125`, CRC-32 protected). In the 7- and 8-service Option 3 topologies, USB CDC-ACM telemetry (`dabao-ctl-svc`) and indicator multiplexing (`dabao-indicator-svc`) move into reusable Dabao platform services, leaving `baosk-presence-svc` completely purified with **0** `usb-bao1x` and **0** untrusted serial parser symbols. For a first binary command, specify `--wire postcard` before the command.

One last wrinkle: `UpCancelled` means a check ended unresolved. To tell a timeout from a cancellation sent by the computer, [follow the original USB request](waiting.md).
