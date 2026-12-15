---
type: Design
title: "baosk Rune desktop tools — Phase 1 check-in, architecture, and handoff"
description: "Check-in record and self-contained future handoff guide for le-baoski's 6-crate Anomaly Rune desktop suite: baosk-assets, invisible Postcard+COBS baosk-wink overlay + mux, pure-Rust CTAP2.1/2.2/Vendor client & 6 test-flows, 6 standalone micro-apps, one-screen baosk-omni, and 7-tab baosk-workbench."
resource: /design/rune/checkin-handoff0.gem4cm.md
status: draft
generated: { by: "model:google/gemini-4-carbon#medium", at: 2026-12-15 }
sources:
  - resource: "agy://ef9de7a1-4c67-42a7-ace8-7b571148a051"
    title: "Main orchestration session: architecture, 6-crate Rune desktop suite authoring, Beads epic/tickets, and Phase 1 check-in handoff"
  - resource: "agy://8eff1b05-653a-4b53-8c88-ec2b3d5e3a49"
    title: "Comparative audit of ~/src/umbriations against current ~/archive/anomalyco/rune"
  - resource: "agy://479e01a8-b16b-4502-8762-b1df73e7c98b"
    title: "Initial desktop/ alignment to google/OpenSK@7d889497 and baosk-client sk-cbor fixes (stopped early for Neon handoff)"
  - resource: "agy://5c5eeba7-790c-4dcf-9e5f-11b8ebb33a1e"
    title: "Neon Desktop Verifier: final typography/WindowOptions/headless fixes, full workspace tests, binary builds, and headless PNG snapshots"
  - resource: /design/rune/umbriations-learnings0.gem4ch.md
    title: "Umbriations Rune patterns vs. current Rune — learnings for baosk desktop tools"
  - resource: /docs/HANDS_ON_ASSESSMENT.md
    title: "Hands-On Dabao Assessment Guide & baosk-monitor USB signalling reference"
  - resource: /crates/baosk-signal/src/lib.rs
    title: "Zero-cost-when-disabled USB CDC-ACM signalling, SignalLevel tiers, BlinkConfig, and Postcard+COBS wire contract"
  - resource: /crates/baosk-monitor/src/lib.rs
    title: "Host StreamDecoder, WireMode, and Postcard+COBS command framing"
  - resource: /desktop/Cargo.toml
    title: "Excluded Anomaly Rune desktop Cargo workspace and wgpu/wgpu-hal/naga patches"
  - resource: /desktop/assets/src/lib.rs
    title: "Embedded lebaosite Dude/Walter/Donny League & Raster SVGs, marks, and pre-warmed Rune Image loaders"
  - resource: /desktop/wink/src/lib.rs
    title: "Minimal invisible resident Postcard+COBS Dude wink overlay"
  - resource: /desktop/wink/src/mux.rs
    title: "Per-Wayland-session flock lease and Postcard+COBS Unix domain socket fan-out hub"
  - resource: /desktop/client/src/lib.rs
    title: "Unified Postcard+COBS & CTAP2.1/2.2/Vendor client, simulated Dabao, and 6 whole test-flows"
  - resource: /desktop/microapps/src/lib.rs
    title: "Six standalone-launchable capability micro-apps and generic state-projection lenses"
  - resource: /desktop/omni/src/lib.rs
    title: "Spin 1: Single-screen at-a-glance Omni mission-control cockpit"
  - resource: /desktop/workbench/src/lib.rs
    title: "Spin 2: 7-tabbed management, credential/PIN, test-flow, and wire debug workbench"
---

# `baosk` Rune Desktop Tools — Phase 1 Check-In, Architecture & Handoff

This document captures the verified Phase 1 state of the Anomaly Rune desktop suite in [`/desktop/`](/desktop/Cargo.toml), explains the key architectural decisions derived from our [Umbriations vs. current Rune audit](/design/rune/umbriations-learnings0.gem4ch.md), provides the operator runbook for every binary, and gives a self-contained handoff brief for future sessions.

---

## 1. Phase 1 Check-In Summary & Workspace Layout

To preserve instant offline host testing of the core `#![no_std]` authenticator libraries in [`/Cargo.toml`](/Cargo.toml) (just as [`services/`](/Cargo.toml#L15-L28) isolates the `riscv32imac-unknown-xous-elf` Xous services), all Anomaly Rune GUI tooling lives in a dedicated excluded sub-workspace at [`/desktop/Cargo.toml`](/desktop/Cargo.toml) patching only current Rune's three vendored crates (`wgpu`, `wgpu-hal`, `naga`).

| Crate (`desktop/*`) | Package / Binaries | Purpose & Ownership |
| --- | --- | --- |
| [`desktop/assets`](/desktop/assets/src/lib.rs) | `baosk-assets` | Vendors 15 standalone self-contained SVGs from `~/src/lebaosite` (`league/{dude,walter,donny}{,-small}.svg`, `raster/{dude,walter,donny}{,-small}.svg`, `marks/{counterpart,day-trip,spare}.svg`), shared dark Lebowski palette tokens, and synchronous `svg_rgba_with_options` + `Image::wait()` pre-warming (`ImageFilter::Linear` for League vectors; exact 1:1 `ImageFilter::Nearest` for 32×32 and 24×24 pixel-grid rasters). |
| [`desktop/wink`](/desktop/wink/src/lib.rs) | `baosk-wink` (`baosk-wink`) | **Minimal invisible backgrounded resident tool**: sits at 0 Hz CPU in the background, listens on USB CDC-ACM (`/dev/serial/by-id/*Baochip*` or `/dev/ttyACM0`) using Postcard+COBS (`0x00`-delimited `PostcardCodec`) by default, fans out decoded events and relays `HostCmd`s over `$XDG_RUNTIME_DIR/baosk/postcard-mux.sock`, and pops up a non-focus-stealing `App::overlay` centered solely on `dude.svg` + pixel-raster Dude when a wink fires. |
| [`desktop/client`](/desktop/client/src/lib.rs) | `baosk-client` | Zero-Rune-dependency host protocol engine: Postcard+COBS mux/serial/loopback link, pure-Rust Linux `/dev/hidraw*` (`Usage Page 0xF1D0`, preferring Dabao `1d50:6197`) CTAPHID + CTAP 2.1/2.2 + Baochip Vendor (`0x40` Telemetry, `0x42` RawSign) client, built-in cycle-accurate `opensk::Ctap<BaoskEnv<EncryptedPersist<RramKvStore>>>` simulator with simulated 44 KiB RRAM power-cycle reboots, 6 whole end-to-end test-flows ([`flows.rs`](/desktop/client/src/flows.rs)), and flock-serialized atomic `figment2` `$XDG_STATE_HOME/baosk/state.toml` preferences. |
| [`desktop/microapps`](/desktop/microapps/src/lib.rs) | `baosk-microapps` (`baosk-micro`, `baosk-app-{presence,captouch,info,creds,flows,wire}`) | Six self-contained capability slices launchable individually ("one thing at a time") and reusable via generic state-projection lenses (`fn(&mut S) -> &mut UiShellState`) inside both `baosk-omni` and `baosk-workbench`. |
| [`desktop/omni`](/desktop/omni/src/lib.rs) | `baosk-omni` (`baosk-omni`) | **Spin 1 — Single-screen at-a-glance Omni cockpit**: packs a Quick-Fire Action Ribbon and all 6 capability cards simultaneously into a zero-tab 3×2 bento grid isolated by `rune::region(...)`. |
| [`desktop/workbench`](/desktop/workbench/src/lib.rs) | `baosk-workbench` (`baosk-workbench`) | **Spin 2 — 7-tabbed management & debug workbench**: full-depth Lebowski crew overview (`Dude` / `Walter` / `Donny`) plus dedicated tabs for Presence & Wink, PB12 Captouch Scope, Test-Flow Suite, Passkeys & ClientPIN v2, CTAP & Vendor `0x40..0x42`, and Correlated Postcard+COBS + CTAPHID Wire Inspector (`1..7` / `Ctrl+1..7` shortcuts, persistent active tab). |

### Verification Receipts (Phase 1)

- **Desktop workspace tests (`cargo test --manifest-path desktop/Cargo.toml --offline --workspace`)**: **9 passed, 0 failed**, **0 warnings** across all 6 `baosk-*` desktop crates:
  - `baosk-assets`: 1 passed (all 15 embedded `lebaosite` League/Raster SVGs and marks decode synchronously at exact target dimensions)
  - `baosk-wink`: 3 passed (Postcard+COBS mux roundtrip, 4-cycle wink auto-hide state machine, headless `Runtime` mount of `dude.svg` + pixel-raster pip + `day-trip.svg`)
  - `baosk-client`: 2 passed (all 6 whole end-to-end CTAP2.1/2.2/Vendor/RRAM/Postcard+COBS test-flows + atomic `figment2` prefs)
  - `baosk-microapps`: 1 passed (all 6 standalone capability micro-apps mount and render headlessly)
  - `baosk-omni`: 1 passed (all 6 capability cards mount simultaneously with zero `region` key warnings)
  - `baosk-workbench`: 1 passed (pointer clicks switch cleanly across all 7 tabs)
- **Root workspace tests (`cargo test --offline --workspace`, sandboxed)**: **118 passed, 0 failed** across all 10 core crates (`baosk-crypto` 20, `baosk-ctap22` 4, `baosk-env` 22, `baosk-hid-keepalive` 11, `baosk-monitor` 6, `baosk-presence` 17, `baosk-signal` 17, `baosk-store` 18, `baosk-usb` 1, `baosk-vendor` 2).
- **Desktop binaries built (10, 0 warnings in our crates)**: `baosk-wink`, `baosk-micro`, `baosk-app-presence`, `baosk-app-captouch`, `baosk-app-info`, `baosk-app-creds`, `baosk-app-flows`, `baosk-app-wire`, `baosk-omni`, `baosk-workbench` in `desktop/target/debug/`.
- **Headless PNG captures (sandboxed & visually inspected in `.test-agent/rune/`)**:
  - `wink-on.png` — 93,051 B (472×472 RGBA): smooth `dude.svg` centerpiece, crisp 2× pixel-raster corner pip, `day-trip.svg` spark, 4-dot pulse track
  - `wink-raster.png` — 49,378 B (472×472 RGBA): razor-sharp 1:1 `ImageFilter::Nearest` 32×32 pixel-art Dude primary portrait
  - `omni.png` — 608,493 B (2520×1640 RGBA): full 3×2 bento layout with all 6 cards, live PB12 waveform, 6/6 PASS test-flows, and 240-frame wire ticker
  - `workbench-overview.png` — 586,963 B (2360×1560 RGBA): 7-tab chrome + Dude/Walter/Donny crew cards (smooth vector + 32×32 pixel cuts)
  - `workbench-flows.png` — 493,911 B (2360×1560 RGBA): master-detail 6-flow suite with per-step timings and verification details
  - `micro-captouch.png` — 179,801 B (1720×1040 RGBA): standalone PB12 oscilloscope micro-app
- **Phase 1 `jj` commits** (explicit owned paths only; pre-existing `services/` workstream untouched):
  - `03a123c5` (`pysxyoqp`) — `docs(rune): document Umbriations vs. current Rune learnings for baosk desktop tools`
  - `adf33873` (`qurulwzq`) — `feat(desktop): add Rune workspace, lebaosite SVG assets, and invisible Postcard+COBS baosk-wink overlay`
  - `0486e7f4` (`osyzytsv`) — `feat(desktop): add Postcard+COBS mux/serial + pure-Rust CTAP2.1/2.2/Vendor client and 6 whole test-flows`
  - `5fe725d5` (`pyltqpwv`) — `feat(desktop): add 6 standalone Rune micro-apps, one-screen baosk-omni cockpit, and 7-tab baosk-workbench`

---

## 2. Key Architectural Choices

```mermaid
flowchart LR
  dabao_acm["Dabao USB CDC-ACM (/dev/ttyACM*)"] <-->|"Postcard + COBS (0x00)"| wink_daemon["baosk-wink Resident (App::overlay)"]
  wink_daemon -->|"Visual Wink (zero focus theft)"| wayland_overlay["Wayland zwlr_layer_shell_v1 / XWayland HUD"]
  wink_daemon <-->|"Postcard + COBS Fan-Out"| mux_sock["$XDG_RUNTIME_DIR/baosk/postcard-mux.sock"]
  dabao_hid["Dabao USB FIDO HID (1d50:6197 /dev/hidraw*)"] <-->|"64B CTAPHID + CBOR"| client_engine["baosk-client (CTAP2.1/2.2/Vendor + 6 Flows)"]
  mux_sock <-->|"Events + HostCmd"| client_engine
  sim_dabao["In-Process Sim Dabao (OpenSK + 44 KiB Encrypted RRAM)"] <-->|"Offline / Headless Fallback"| client_engine
  client_engine --> microapps["baosk-microapps (6 Standalone Bins + Projection Lenses)"]
  microapps --> omni_app["baosk-omni (Spin 1: Single-Screen Bento)"]
  microapps --> workbench_app["baosk-workbench (Spin 2: 7-Tab Suite)"]
```

1. **Non-focus-stealing `App::overlay` for `baosk-wink`** ([`desktop/wink/src/lib.rs`](/desktop/wink/src/lib.rs)):
   - Unlike Umbriations (which uses a managed `xdg_toplevel` to take keyboard search focus), stealing Wayland seat focus during a WebAuthn ceremony, `ssh-keygen`, or `sudo` prompt is actively harmful.
   - `baosk-wink` runs `App::new(...).windowless().keep_running().single_instance_dbus(false)` paired with `OverlaySpec::new("baosk-wink", ...)` (`OverlayInput::None`, `KeyPolicy::None`, `.animate_reveal()`, `.frame_latency(1)`, `.release_gpu_after(30s)`).
   - `dude.svg`, the 32×32/24×24 pixel-raster Dude, and `day-trip.svg` are synchronously decoded and warmed via `WinkArt::load_warm` before reveal so frame 1 of a 640 ms `BlinkConfig::DEFAULT_WINK` burst never flashes blank.
2. **Postcard+COBS end-to-end & `/dev/ttyACM*` single-reader multiplexing** ([`desktop/wink/src/mux.rs`](/desktop/wink/src/mux.rs)):
   - Two processes reading the same POSIX TTY concurrently split raw COBS `0x00`-delimited frames.
   - `baosk-wink` holds a per-Wayland-session `{dev:x}-{ino:x}` `flock` lease in `$XDG_RUNTIME_DIR/baosk/`, owns `/dev/ttyACM*` when connected, and fans out canonical `PostcardCodec` frames (and accepts `HostCmd`s, plus offline synthetic `Wink`/`Ping` replies) over `$XDG_RUNTIME_DIR/baosk/postcard-mux.sock`.
   - `baosk-client` connects automatically to `postcard-mux.sock` if `baosk-wink` is running, falls back to direct `/dev/ttyACM*`, and falls back to an in-process `PostcardCodec` simulated presence wire when unplugged.
3. **Pure-Rust CTAPHID / CTAP2.1+2.2 / Vendor client + 6 Whole Test-Flows** ([`desktop/client/src/ctap.rs`](/desktop/client/src/ctap.rs), [`desktop/client/src/flows.rs`](/desktop/client/src/flows.rs)):
   - Avoids C `libudev-dev` and `openssl-sys` dependencies by speaking raw Linux `/dev/hidraw*` (`0xF1D0` report-descriptor discovery) alongside `sk-cbor`, `p256`/`p384`, `opensk` (`google/OpenSK@7d889497`), `baosk-env`, `baosk-ctap22`, and `baosk-vendor`.
   - Includes 6 complete multi-step test-flows verifiable in seconds:
     1. **Transport & Wink Smoke**: Postcard+COBS `Ping`/`Status`/`Wink` + `CTAPHID INIT` + 3× `PING` + `WINK` + `GetInfo`/`Vendor 0x40` AAGUID parity.
     2. **ES256 + ES384 Passkeys**: `MakeCredential` (P-256 & P-384) + verified DER ECDSA assertions + monotonic `sign_count`.
     3. **ClientPIN v2 & CredMgmt**: P-256 ECDH + HKDF-SHA-256 + AES-256-CBC `setPIN` + `credProtect=3` enforcement + `0x0A` enumerate & delete.
     4. **WebAuthn PRF (`hmac-secret`) & `credBlob`**: 1-salt (32 B) & 2-salt (64 B) deterministic PRF derivation + 32 B `credBlob` readback.
     5. **RRAM Reboot Survival & Vendor `0x42` RawSign**: ES384 enrollment + `"baosk-raw-v1:"` domain-separated `0x42` ECDSA verify + encrypted 44 KiB RRAM power-cycle reboot + post-reboot verified assertion.
     6. **PB12 Touch & `CTAPHID_CANCEL`**: `SampleCap` + `AuthenticatorSelection (0x0B)` + `CTAPHID_CANCEL` (`0x2D`) clean disarm.
4. **Composable micro-apps via generic projection lenses** ([`desktop/microapps/src/lib.rs`](/desktop/microapps/src/lib.rs)):
   - Every capability module exports `view_card<S>(s, lens)` and `view_full<S>(s, lens)` where `lens: fn(&mut S) -> &mut UiShellState`.
   - Zero code duplication across standalone single-capability binaries (`S = UiShellState`), `baosk-omni` (`S = OmniApp`), and `baosk-workbench` (`S = WorkbenchApp`).

---

## 3. Operator Runbook & Commands

Build all desktop binaries offline (requires local `~/a/anomalyco/rune` checkout):

```sh
cargo build --manifest-path desktop/Cargo.toml --offline --workspace --bins
```

### Minimal Invisible Dude Wink Resident (`baosk-wink`)

```sh
# Start invisible background resident listening on Postcard+COBS USB CDC-ACM + mux socket
./desktop/target/debug/baosk-wink serve

# Optionally use crisp 32x32 pixel-art Dude as primary portrait, or preview immediately on start
./desktop/target/debug/baosk-wink serve --style raster --preview

# Trigger a visual + device Postcard+COBS wink from another terminal (works offline too!)
./desktop/target/debug/baosk-wink trigger
./desktop/target/debug/baosk-wink status
./desktop/target/debug/baosk-wink hide
./desktop/target/debug/baosk-wink stop
```

### Standalone Capability Micro-Apps ("One Thing at a Time")

```sh
./desktop/target/debug/baosk-micro presence   # or baosk-app-presence
./desktop/target/debug/baosk-micro captouch   # or baosk-app-captouch
./desktop/target/debug/baosk-micro info       # or baosk-app-info
./desktop/target/debug/baosk-micro creds      # or baosk-app-creds
./desktop/target/debug/baosk-micro flows      # or baosk-app-flows
./desktop/target/debug/baosk-micro wire       # or baosk-app-wire
```

### Assembled Management & Debug Spins

```sh
# Spin 1: Single-screen at-a-glance Omni cockpit
./desktop/target/debug/baosk-omni

# Spin 2: 7-tabbed Management, Passkey/PIN, Test-Flow & Wire Debug Workbench
./desktop/target/debug/baosk-workbench
```

### Headless Verification Snapshots (No Display Server or Hardware Needed)

```sh
./desktop/target/debug/baosk-wink --scene wink-on --snap .test-agent/rune/wink-on.png
./desktop/target/debug/baosk-wink --scene raster-on --snap .test-agent/rune/wink-raster.png
./desktop/target/debug/baosk-omni --scene all-pass --snap .test-agent/rune/omni.png
./desktop/target/debug/baosk-workbench --scene overview --snap .test-agent/rune/workbench-overview.png
./desktop/target/debug/baosk-workbench --scene flows --snap .test-agent/rune/workbench-flows.png
./desktop/target/debug/baosk-app-captouch --snap .test-agent/rune/micro-captouch.png
```

---

## 4. Self-Contained Handoff Brief for Future Sessions

### Start-Here Reading List
1. This check-in/handoff document ([`/design/rune/checkin-handoff0.gem4cm.md`](/design/rune/checkin-handoff0.gem4cm.md)) and the Umbriations Rune audit ([`/design/rune/umbriations-learnings0.gem4ch.md`](/design/rune/umbriations-learnings0.gem4ch.md)).
2. Live Dabao hardware & signalling reference: [`/docs/HANDS_ON_ASSESSMENT.md`](/docs/HANDS_ON_ASSESSMENT.md).
3. Beads epic & open capability tickets: run `bd show baosk-rune` and `bd list --status open` from `/home/rektide/src/baosk`.

### Workspace Hygiene Reminder
- Pre-existing unrelated edits in `services/` (`baosk-crypto-svc`, `baosk-store-svc`) belong to a separate Xous service workstream; always commit explicit owned paths with `jj --no-pager commit -m "..." <paths...>`.
- `desktop/Cargo.toml` references `../../../a/anomalyco/rune/...`, which lives outside `/home/rektide/src/baosk`; sandboxed `cargo` invocations targeting `desktop/Cargo.toml` need unsandboxed execution, whereas running already-compiled `./desktop/target/debug/*` binaries for headless `--snap`/`--tree` runs cleanly inside the standard sandbox.

### Live Hardware-in-the-Loop (HIL) Verification Checklist (`baosk-rune-hil-wayland`)
1. Flash a Dabao (`1d50:6197`) with `baosk-presence-svc/signal-serial-tuning,signal-wire-postcard,signal-serial-rx,signal-serial-reboot` per [`/docs/HANDS_ON_ASSESSMENT.md`](/docs/HANDS_ON_ASSESSMENT.md#step-1--build-package--flash-terminal-b).
2. Start `baosk-wink serve` in a Wayland session (Umbriel, niri, Sway, or GNOME XWayland) and verify it stays invisible with 0% idle CPU.
3. Confirm `baosk-wink trigger` and a real browser WebAuthn / `fido2-token` wink pop up the floating Dude overlay without stealing keyboard focus from the active terminal/browser, then auto-hide after the 4×80 ms blink burst.
4. While `baosk-wink` remains running, launch `baosk-omni` and `baosk-workbench`, confirm both attach over `WINK-MUX (Postcard+COBS)` without corrupting COBS framing on `/dev/ttyACM0`, dial `level tuning`, bridge `PB12 + GND` on the SE corner, and run Test-Flows 1–4 against live silicon.

### Prioritized Next-Horizon Capabilities (Tracked Under `baosk-rune`)
1. **`baosk-rune-hil-wayland`**: Live Wayland compositor + physical Dabao `1d50:6197` HIL verification of concurrent `baosk-wink` + `baosk-omni`/`baosk-workbench` muxing and `InteractiveTouch` prompt flows.
2. **`baosk-rune-largeblobs-attest`**: Add a dedicated `LargeBlobs` (`0x0C`) inspect/read/write micro-app (e.g. storing SSH certificates or small encrypted notes inside Dabao's 4 KiB encrypted shard cap) and a `Vendor 0x41` lock-once batch attestation provisioning wizard (with safety confirmation & `dev-unlock` indicator).
3. **`baosk-rune-live-scope-tray`**:
   - Upgrade `captouch.rs` oscilloscope from full-tree `canvas_with` redraws to zero-commit `rune::LiveShape` / `LiveRev` updates for 60–120 Hz live `PB12` streams.
   - Adopt `rune-kit` virtualized `Table` + `TabStrip` for 10,000+ wire packet captures and native Linux StatusNotifierItem (`App::tray`) menu actions (`Trigger Wink`, `Open Omni`, `Open Workbench`, `Quit`) on `baosk-wink`.
   - Once the cross-service Xous scalar IPC flight recorder ([`/docs/HANDS_ON_ASSESSMENT.md`](/docs/HANDS_ON_ASSESSMENT.md#31-cross-service-scalar-ipc-flight-recorder-zero-extra-elfs-zero-rkyv-in-callers)) lands in firmware, render unified end-to-end CTAP → UP → Crypto → RRAM transaction timelines directly in the Wire Inspector.

### Beads Capability Ticket Map (`baosk-rune`)

| Ticket ID | Status | Scope |
| --- | --- | --- |
| `baosk-rune` | `open` (epic) | Parent epic for all Anomaly Rune desktop tooling in `le-baoski`. |
| `baosk-rune-umbriations` | `closed` | Umbriations vs. current Rune comparative audit (`design/rune/umbriations-learnings0.gem4ch.md`). |
| `baosk-rune-assets` | `closed` (`adf33873`) | `desktop/assets`: embedded `lebaosite` Dude/Walter/Donny League & 1:1 Raster SVGs + warm Rune loaders. |
| `baosk-rune-wink` | `closed` (`adf33873`) | `desktop/wink`: invisible resident Postcard+COBS Dude wink overlay + Unix socket fan-out mux. |
| `baosk-rune-client-flows` | `closed` (`0486e7f4`) | `desktop/client`: Postcard+COBS mux/serial + pure-Rust CTAP2.1/2.2/Vendor engine + 6 whole test-flows. |
| `baosk-rune-microapps` | `closed` (`5fe725d5`) | `desktop/microapps`: 6 standalone-launchable capability micro-apps + projection lenses. |
| `baosk-rune-omni` | `closed` (`5fe725d5`) | `desktop/omni`: Spin 1 single-screen at-a-glance Omni cockpit. |
| `baosk-rune-workbench` | `closed` (`5fe725d5`) | `desktop/workbench`: Spin 2 7-tabbed management & debug workbench. |
| `baosk-rune-hil-wayland` | `open` | Live Dabao `1d50:6197` + Wayland compositor HIL verification of concurrent `baosk-wink` mux + GUI spins. |
| `baosk-rune-largeblobs-attest` | `open` | `LargeBlobs` (`0x0C`) manager and `Vendor 0x41` batch attestation provisioning micro-apps. |
| `baosk-rune-live-scope-tray` | `open` | Zero-commit `rune::Live<T>` 120 Hz captouch scope, virtualized wire table, SNI tray menu, and Xous flight-recorder timeline. |
