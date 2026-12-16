<!--
---
type: guide
title: Dabaoski desktop apps
description: "Build and use Dabaoski's Linux desktop apps with the built-in simulator or a USB-connected Dabao, and find the code behind each view."
resource: /desktop/README.md
status: active
generated: { by: "model:openai/gpt-6.2-sol#high", at: 2026-12-16 }
updated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - resource: "opencode://ses_d82e1c7bcffeKrGhIMlV8BmaGg"
    title: "Dabaoski naming migration and local link updates"
  - resource: "opencode://ses_d834a553bffe1w5VSOd8WfoQIm"
    title: "Desktop guide authoring, source and CLI verification, and host workspace checks"
  - resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI"
    title: "Omni screenshot, touch diagram, Wink service and isolated Wayland prompt checks"
  - resource: /desktop/systemd/dabaoski-wink.service
    title: "Graphical session startup and serial format selection"
  - resource: /desktop/wink/src/main.rs
    title: "Wink daemon flags and commands"
  - resource: /desktop/omni/src/lib.rs
    title: "Omni rollup-demo scene and collapsed blocks"
  - resource: /desktop/Cargo.toml
    title: "Desktop workspace packages, local Rune dependencies, and host features"
  - resource: /desktop/microapps/src/lib.rs
    title: "Shared app controls, session selection, and standalone views"
  - resource: /desktop/client/src/lib.rs
    title: "Live and simulated sessions, virtual LED, and device operations"
  - resource: /desktop/wink/src/mux.rs
    title: "Serial sharing, hardware verification, and local fallback replies"
  - resource: /docs/WALKTHROUGH.md
    title: "Dabao firmware, USB signalling, and PB12 touch walkthrough"
  - resource: /docs/SETTINGS.md
    title: "Live controls and persistent on-device settings"
---
-->

# Dabaoski desktop apps

See when your [Dabaoski security key](../README.md) asks for a touch, watch
the sensor respond and test a passkey from Linux. The windowed apps use
[Anomaly Rune](https://github.com/anomalyco/rune) and include a simulated
Dabao so you can try the controls without a board.

<nav id="rekon-toc" aria-label="Table of contents">

- [Choose an app](#choose-an-app)
- [Build and try the simulator](#build-and-try-the-simulator)
- [Connect a Dabao](#connect-a-dabao)
- [Use the wink overlay](#use-the-wink-overlay)
- [Run Wink as a systemd user service](#run-wink-as-a-systemd-user-service)
- [What to expect on hardware](#what-to-expect-on-hardware)
- [Contributor map](#contributor-map)

</nav>

## Choose an app

![Omni in simulator mode with the presence indicator, six test results and a touch waveform side by side.](../docs/omni-rollup.png)

In **Omni**, look for **Target: Sim** before trying **Run 6 Flows**.
The green peaks on the right show simulated touches crossing the yellow
threshold. Roll up a block to leave just its status visible.

| App | Use it to |
| --- | --- |
| `dabaoski-omni` | Arrange all six views on one dashboard. Drag a handle to move a block or click its chevron to fold it. **Roll Up All**, **Expand All**, and **Reset Layout** act on the whole dashboard. |
| `dabaoski-workbench` | Open a full view of each capability from seven tabs (Overview plus the six views below). Click a tab or use `Ctrl+1`–`Ctrl+7`; bare digits also work outside text fields. |
| `dabaoski-micro <view>` or `dabaoski-app-<view>` | Open one full view in its own window. |
| `dabaoski-wink` | Leave a windowless companion running. It briefly shows the Dude when the key winks, can show touch prompts with `--also-up`, and shares the device's serial stream with the other apps. |

| Standalone view | What you can do |
| --- | --- |
| `presence` | Watch the virtual LED and touch counters, trigger a serial or FIDO HID wink, and try runtime blink timings. |
| `captouch` | Sample `PB12`, watch its waveform, and compare the raw count and delta against the baseline and trigger threshold. Select **Level: tuning** for the sample stream. |
| `info` | Read CTAP `GetInfo` (versions, algorithms, extensions, and options), check vendor telemetry (`0x40`), run a HID echo ping, or try vendor signing (`0x42`). |
| `creds` | Enroll, list, and delete discoverable credentials, set or change a ClientPIN v2 PIN, and try an `hmac-secret` assertion. |
| `flows` | Run individual tests or all six: transport and wink, ES256/ES384 passkeys, PIN and credential management, PRF and `credBlob`, reboot and vendor signing, and touch and cancel. Inspect each step's result and timing. |
| `wire` | Inspect and filter up to 240 serial and CTAPHID log entries, with direction, summaries, and hex previews. It is a rolling app log, not a system-wide USB capture. |

## Build and try the simulator

Use a recent host Rust toolchain and a Linux desktop session (Wayland or X11) for interactive windows. The [desktop workspace manifest](Cargo.toml) points at `../../../a/anomalyco/rune` relative to `desktop/` (`~/a/anomalyco/rune` in the usual checkout layout) and at `wgpu`, `wgpu-hal`, and `naga` under that checkout's `vendor/`. Supply a compatible Rune checkout at that path or adjust the local paths in the manifest. The desktop build does not require the Xous toolchain.

From the repository root:

```sh
cargo build --locked --manifest-path desktop/Cargo.toml --workspace --bins
DABAOSKI_UI_TARGET_MODE=sim ./desktop/target/debug/dabaoski-omni
DABAOSKI_UI_TARGET_MODE=sim ./desktop/target/debug/dabaoski-workbench
DABAOSKI_UI_TARGET_MODE=sim ./desktop/target/debug/dabaoski-micro captouch
```

Click **Run 6 Flows** in Omni or open the Workbench flow tab to see the per-step results. In Captouch, the simulated touch control toggles a sample between idle and touched. The simulator runs OpenSK with in-process credential storage and emulates a reboot within that session. Switching targets starts a new session and discards the previous simulator state. For a fully disconnected demo, unplug the board: simulated wink requests can still be mirrored through a running `dabaoski-wink`.

Regular launches remember the target, Omni layout and Workbench tab in
`$XDG_STATE_HOME/dabaoski/state.toml` (default `~/.local/state/dabaoski/state.toml`).
The apps import earlier preferences on first save. The file contains no
PINs or credential secrets. [Device settings](../docs/SETTINGS.md) have
their own live and persistent controls.

## Connect a Dabao

Plug in with a data-capable USB-C cable and boot **Xous with Dabaoski firmware**. `lsusb -d 1d50:6197` checks for Xous; `1d50:6196` is the `boot1` loader. Follow the [build and flash walkthrough](../docs/WALKTHROUGH.md#step-1--build-c3-ultra-small-package--flash-terminal-b) for a Postcard+COBS tuning build and the [Linux udev rules](../docs/DAILY_DRIVER_FIDO2.md#12-udev-rules-for-dabao-1d506197--modemmanager-ignore) for access as your desktop user.

| Path | Features needed on the board |
| --- | --- |
| FIDO HID (`/dev/hidraw*`) | Full Dabaoski CTAP firmware for `GetInfo` and credential operations. Enable `dabaoski-ctap-svc/vendor-telemetry` for `0x40` and `dabaoski-ctap-svc/vendor-raw-sign` for `0x42`; both are opt-in. Other extensions depend on the [firmware feature set](../docs/FEATURES.md). |
| CDC-ACM (`/dev/ttyACM*`) | Postcard+COBS signalling for the windowed apps. `dabaoski-wink` can watch unsolicited wink events on a TX-only image. For host requests and live sampling, enable serial RX and a `tuning` ceiling. The four-service walkthrough enables `signal-wire-postcard`, `signal-serial-rx`, and `signal-serial-tuning` on `dabaoski-presence-svc`; Option 3 enables the equivalent on `dabao-ctl-svc` by default. |
| Bare-board touch | When prompted, touch [PB12 and GND together](../docs/dabao-touch.svg). The bare board has no LED; the virtual LED shows device feedback on the host. |

1. Launch an app with **Target: Auto** (click the target button if it says **Target: Sim**). Start `dabaoski-wink` first if you want to share the serial port between apps.
2. In **Info**, check the CTAP transport and refresh `GetInfo`. In **Captouch**, check the serial source, select **Level: tuning**, and look for readings that change when you touch the pad. You can also try a wink without enrolling a credential.
3. If a link is missing, check the cable, boot mode, permissions, and firmware features. Toggle **Auto → Sim → Auto** to reopen the connections after a board or port change.

**Auto selects the two transports independently.** HID discovery prefers Dabao but can open another accessible FIDO key. Serial prefers the wink socket, then tries a direct port, then simulates. `USB LIVE` can mean only one link is live; a wink socket can also supply local replies with no hardware. Check both sources before interpreting results or changing credentials.

## Use the wink overlay

![Dabaoski Wink: a timed amber wink on the left and a teal touch request on the right.](../docs/wink-prompts.png)

An **amber wink** identifies the key. A **teal prompt** asks for physical
confirmation. Click either to dismiss it. Only the key can confirm a touch.

To try it in a terminal, run the daemon in your desktop session. `--preview`
shows one wink immediately; `--also-up` enables touch prompts from the device.

```sh
./desktop/target/debug/dabaoski-wink serve --preview --also-up --wire auto
```

## Run Wink as a systemd user service

After [setting up the desktop build](#build-and-try-the-simulator), stop
any manual `serve` process. From the repository root:

```sh
cargo build --locked --release --manifest-path desktop/Cargo.toml --bin dabaoski-wink
sudo install -Dm755 desktop/target/release/dabaoski-wink /usr/local/bin/dabaoski-wink
install -Dm644 desktop/systemd/dabaoski-wink.service \
  ~/.config/systemd/user/dabaoski-wink.service
systemctl --user daemon-reload
systemctl --user enable --now dabaoski-wink.service
dabaoski-wink trigger
```

The [reference unit](systemd/dabaoski-wink.service) starts at graphical
login. It listens for winks and touch prompts, detects Postcard, KV or JSONL
and reconnects when you plug in the board. Enable serial status on the key:
the [daily-driver image](../docs/DAILY_DRIVER_FIDO2.md) can send prompts even
with serial commands disabled. The minimal four-service build has no serial output.

- **Preview:** `dabaoski-wink trigger` works even without a board. `dabaoski-wink hide` dismisses the overlay.
- **Check the daemon:** `systemctl --user status dabaoski-wink.service`. For logs use `journalctl --user -u dabaoski-wink.service`.
- **Stop and disable:** `systemctl --user disable --now dabaoski-wink.service`.

Wink shares the serial stream with the desktop apps via
`$XDG_RUNTIME_DIR/dabaoski/postcard-mux.sock`. Close direct serial readers
such as `dabaoski-monitor watch` before starting Wink. FIDO HID uses a
separate USB interface. For a specific device, pass `--port` with its
`/dev/serial/by-id/` path to `serve`.

## What to expect on hardware

- **Verification:** The desktop tests cover simulator flows and headless interaction. The interactivity fix (`6c37293`) also records a live Wayland + Dabao wink/status smoke test.
- **Writes and tests:** Use the simulator or a spare board for **Run 6 Flows**. Live runs can create resident test credentials and set a demo PIN (`123456`). Replace the pre-filled PIN before credential operations on a live device. **Delete** has no confirmation, and the vendor signing demo enrolls a credential before signing.
- **Reboot and cancel:** The suite power-cycles only simulated RRAM. On hardware it performs another assertion without rebooting; the cancel flow exercises authenticator selection without testing cancellation. Follow the [hardware walkthrough](../docs/WALKTHROUGH.md#step-6--test-ctaphid_cancel-reboot-persistence--resident-key-roaming) to verify reboot persistence on the board.
- **Scope of the tools:** The GUIs have no LargeBlobs editor, batch-attestation provisioning UI, or firmware flasher. Use the [device settings guide](../docs/SETTINGS.md) for persistent captouch and blink settings, and the [daily-driver guide](../docs/DAILY_DRIVER_FIDO2.md) for OpenSSH, PAM, and disk unlock.

## Contributor map

| Area | Where to look |
| --- | --- |
| Shared device state and connections | [`client/src/lib.rs`](client/src/lib.rs) (`DabaoskiSession`, `DeviceSnapshot`); [`signal_link.rs`](client/src/signal_link.rs) (serial, socket, and simulated wire); [`ctap.rs`](client/src/ctap.rs) (Linux HID, CTAP commands, OpenSK simulator). |
| Tests and settings | [`client/src/flows.rs`](client/src/flows.rs) for the six end-to-end flows; [`prefs.rs`](client/src/prefs.rs) for host preference loading, layout validation, and atomic writes. |
| Reusable views and controls | [`microapps/src/lib.rs`](microapps/src/lib.rs) wires the shared shell and standalone entry points. Each capability module supplies a compact card and a full view. [`widgets.rs`](microapps/src/widgets.rs) has the shared UI controls. |
| Dashboard and tab shell | [`omni/src/lib.rs`](omni/src/lib.rs) owns block layout, drag-and-drop, and roll-up. [`workbench/src/lib.rs`](workbench/src/lib.rs) owns tab navigation and the overview. |
| Resident and artwork | [`wink/src/main.rs`](wink/src/main.rs) is the CLI, [`wink/src/lib.rs`](wink/src/lib.rs) the overlay, and [`wink/src/mux.rs`](wink/src/mux.rs) the serial reader and socket relay. [`assets/src/lib.rs`](assets/src/lib.rs) loads the embedded portraits, marks, and palette. |

The root Cargo workspace excludes `desktop/`; run the desktop tests explicitly. Rune's headless scenes use simulated authenticator data and in-memory UI preferences. To run the tests and preview a scene without a desktop session:

```sh
cargo test --locked --manifest-path desktop/Cargo.toml --workspace
./desktop/target/debug/dabaoski-omni --list-scenes
mkdir -p .test-agent/rune
./desktop/target/debug/dabaoski-omni --scene rollup-demo --snap .test-agent/rune/omni-rollup.png
```

For design context, see the [desktop check-in](../design/rune/checkin-handoff0.gem4cm.md), which records the original architecture, and the [Phase 2 audit](../design/rune/phase2-audit-and-plan0.gem4nh.md) for historical findings and proposed extensions.
