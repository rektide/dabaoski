---
type: Research
title: "Umbriations Rune patterns vs. current Rune — learnings for baosk desktop tools"
description: "Comparative audit of ~/src/umbriations against the current ~/archive/anomalyco/rune framework checkout, separating durable Wayland resident, persistence, and headless-testing idioms from outdated patches and workarounds for baosk's wink popup and modular desktop workbench."
resource: /design/rune/umbriations-learnings0.gem4ch.md
status: draft
generated: { by: "model:google/gemini-4-carbon#high", at: 2026-12-15 }
sources:
  - resource: "agy://8eff1b05-653a-4b53-8c88-ec2b3d5e3a49"
    title: "Inspect Umbriations and current Rune sources and write architectural comparison and recommendations for baosk Rune tools"
  - resource: "agy://ef9de7a1-4c67-42a7-ace8-7b571148a051"
    title: "Commissioned Umbriations Rune architecture and popup research for baosk Rune desktop tools"
  - resource: "file:///home/rektide/src/umbriations/README.md"
    title: "Umbriations run guide, Wayland popup CLI contract, state persistence, and headless check commands"
  - resource: "file:///home/rektide/src/umbriations/Cargo.toml"
    title: "Umbriations Rune dependency features, Linux targets, Tracy manual-lifetime setup, and historical [patch.crates-io] block"
  - resource: "file:///home/rektide/src/umbriations/src/lib.rs"
    title: "Umbriations main viewer AppSpec setup, headless store guard, scenes, and Tracy script lifecycle"
  - resource: "file:///home/rektide/src/umbriations/src/popup.rs"
    title: "Umbriations resident windowless Wayland host, blur/Escape dismissal, and AppHandle IPC bridge"
  - resource: "file:///home/rektide/src/umbriations/src/popup/ipc.rs"
    title: "Per-Wayland-socket dev-ino lease, Unix domain socket control protocol, and XDG_ACTIVATION_TOKEN forwarding"
  - resource: "file:///home/rektide/src/umbriations/src/model.rs"
    title: "Umbriations monolithic UI state, 500 ms poll cadence, reconnect backoff, key routing, and Runtime unit tests"
  - resource: "file:///home/rektide/src/umbriations/src/view.rs"
    title: "Umbriations generic state-projection El builders, custom Shape charts, anchored menus/popovers, and find bar"
  - resource: "file:///home/rektide/src/umbriations/src/prefs.rs"
    title: "Figment2 layered TOML extraction and flock-serialized atomic state.toml persistence"
  - resource: "file:///home/rektide/src/umbriations/src/source.rs"
    title: "Child process reader thread, PR_SET_PDEATHSIG cleanup, and bounded mpsc sync_channel feed"
  - resource: "file:///home/rektide/src/umbriations/src/activate.rs"
    title: "Background activation worker thread, cancellation flag, and 25 ms polling receipt state machine"
  - resource: "file:///home/rektide/src/umbriations/src/obs.rs"
    title: "Zero-cost-when-off Tracy instrumentation macros and manual-lifetime headless flush"
  - resource: "file:///home/rektide/src/umbriations/src/bench.rs"
    title: "Doc-hidden benchmark seam over production state, view builder, and headless Runtime"
  - resource: "file:///home/rektide/src/umbriations/benches/frame.rs"
    title: "Criterion view-build and frame-rebuild benchmarks inspecting layout nodes and uber-quad instances"
  - resource: "file:///home/rektide/src/umbriations/design/popup/popup0.sol62m.md"
    title: "Initial Wayland layer-shell popup research and early Rune keyboard/focus analysis"
  - resource: "file:///home/rektide/src/umbriations/doc/popup/verification.md"
    title: "Managed toplevel and historical layer-shell verification witnesses on Umbriel, niri, and Sway"
  - resource: "file:///home/rektide/archive/anomalyco/rune/Cargo.toml"
    title: "Current Rune workspace members, profile tuning, and active wgpu/wgpu-hal/naga [patch.crates-io] set"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/Cargo.toml"
    title: "Current Rune feature flags (svg, svg-raster, svg-text, embedded-fonts, tooling, devtools, dbus, x11)"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/README.md"
    title: "Current Rune architecture, reactive Selector/Tracked/region primitives, 13-step key routing, and headless tooling"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/lib.rs"
    title: "Current Rune public API re-exports across app, overlay, image, motion, edit, and rune_core"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/app.rs"
    title: "App struct, App::overlay, App::window, and App::shared_window multi-window shared-state hosts"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/app/run.rs"
    title: "App::windowless, App::keep_running, App::release_gpu_when_closed, and App::init_send prewarm lifecycle"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/app/handle.rs"
    title: "Thread-safe AppHandle wake, open, show, hide, activate, update, and update_if contracts"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/app/options.rs"
    title: "App::on_key_capture, CpuFirst, rest_after, frame_latency, and single_instance_dbus options"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/app/options/window_policy.rs"
    title: "Per-window App::app_id, float_on_open, open_inactive, and LinuxWindowOptions"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/app/hooks.rs"
    title: "App::on_ready, on_rest, on_reopen, on_open_args, and turn_scope_with_key lifecycle hooks"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay.rs"
    title: "Cross-platform native overlay backends (Wayland layer-shell, XWayland click-through, macOS NSPanel, Win32 tool window)"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/options.rs"
    title: "OverlaySpec, OverlayOptions, KeyPolicy, OverlayInput, DisplayTarget, and OverlayCapabilities"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/configured.rs"
    title: "OverlaySpec builders: ContentSizing::Fit, animate_reveal, release_gpu_after, release_gpu_when_hidden, scenes, setup, and poll"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/handle.rs"
    title: "OverlayHandle show, hide, update_if, after_presented, after_committed, and after_hidden synchronization"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/open_url/instance.rs"
    title: "Rune first-party single_instance Unix socket and org.freedesktop.Application D-Bus handoff"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune-image/src/lib.rs"
    title: "Off-thread content-addressed SVG and raster decoding via rune-svg and ImageCache"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune-image/src/image.rs"
    title: "Image handle, intrinsic_size for 2x supersampled SVGs, and Pixels integration"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune-kit/README.md"
    title: "First-party themable component suite (TabStrip, SplitView, Table, Select, Menu, Popover, LineChart, KitExt)"
  - resource: "file:///home/rektide/archive/anomalyco/rune/examples/background/src/main.rs"
    title: "Canonical windowless resident + App::overlay non-activating HUD and clickable capsule example"
  - resource: "file:///home/rektide/archive/anomalyco/rune/examples/overlay/src/main.rs"
    title: "Zero-commit 120 Hz animation using Live<[f32; 2]> and Waker setup"
  - resource: "file:///home/rektide/archive/anomalyco/rune/examples/overlay-lab/src/main.rs"
    title: "Multi-display layer-shell overlays, OverlayInput::Regions, and Unix probe socket patterns"
  - resource: /Cargo.toml
    title: "le-baoski host workspace layout and Xous services workspace exclusion"
  - resource: /crates/baosk-signal/src/lib.rs
    title: "SignalLevel tiers, BlinkConfig (DEFAULT_WINK 4x80ms, DEFAULT_UP_PROMPT), and SignalEvent wire vocabulary"
  - resource: /crates/baosk-monitor/src/lib.rs
    title: "StreamDecoder and WireMode::Auto framing over JSONL, KV, and Postcard+COBS"
  - resource: /crates/baosk-monitor/src/serial.rs
    title: "Baochip CDC-ACM /dev/serial/by-id discovery and raw 115200 8N1 POSIX termios SerialPort"
---

# Umbriations Rune patterns vs. current Rune — learnings for `baosk` desktop tools

## Situation and inquiry scope

We are designing Anomaly Rune desktop tools in `baosk` (`le-baoski`, Dabao Baochip-1x FIDO2/CTAP2.2 authenticator) covering two distinct surface classes:

1. **Minimal resident invisible wink tool**: a backgrounded host listening for USB CDC-ACM serial events from [`baosk-signal`](/crates/baosk-signal/src/lib.rs#L410-L450) and [`baosk-monitor`](/crates/baosk-monitor/src/lib.rs#L189-L243) (`SignalEvent::Wink { active }`, `SignalEvent::UpPrompt`, `UpConfirmed`, `UpDeclined`, `UpCancelled`, `Fault`) that pops up a visual wink rendered with `dude.svg` and SVG/raster portraits from `/home/rektide/src/lebaosite`.
2. **Modular capability micro-apps + two assembled desktop apps**: standalone-launchable capability slices (presence/virtual-LED monitor, captouch live tuner, CTAP2.2 credential & config manager, Baochip vendor provisioning/telemetry, interactive FIDO2/CTAP2 test runner) composed into both:
   - a dense single-screen **"at-a-glance omni"** dashboard, and
   - a **multi-tabbed management & debug workbench**.

[`umbriations`](file:///home/rektide/src/umbriations/README.md) (built in November 2026 as a focus-history viewer and resident Wayland popup for Umbriel) is our primary first-party Rune desktop precedent. Comparing its code line-by-line against the current Rune checkout at [`~/archive/anomalyco/rune`](file:///home/rektide/archive/anomalyco/rune/Cargo.toml) reveals that **Rune has undergone major architectural maturation since Umbriations was written**—replacing vendored `winit`/`accesskit`/`parley_engine` forks with owned workspace crates, shipping `rune-kit` components, reactive `Tracked`/`Selector`/`region` memoization, `Live<T>` zero-commit animation tracks, and hardened `App::overlay` `wlr-layer-shell` lifecycle hooks (`after_presented`, `after_hidden`, `release_gpu_after`, `animate_reveal`).

Blindly copying Umbriations into `baosk` would import broken `[patch.crates-io]` entries, a 500 ms polling latency that misses half of a 640 ms CTAPHID wink, focus-stealing Wayland toplevel behavior, and monolithic raw-hex view code. Conversely, several Umbriations engineering patterns—flock-serialized Wayland-session runtime leases, `figment2` atomic `state.toml` persistence with headless guards, hex-escaped element keys, and off-screen `rune::Runtime` + Criterion frame benchmarks—are rock-solid and directly reusable.

---

## 1. Cargo integration and `[patch.crates-io]` drift

### Four of Umbriations' five Cargo patches no longer exist

In [`umbriations/Cargo.toml`](file:///home/rektide/src/umbriations/Cargo.toml#L58-L76), Rune was wired via a relative path with five vendored crate patches and a direct `wayland-client` dependency:

```toml
# HISTORICAL — DO NOT COPY INTO BAOSK (umbriations/Cargo.toml:58,67,71-76)
rune = { path = "../../a/anomalyco/rune/crates/rune", default-features = false, features = ["embedded-fonts"] }
wayland-client = "0.31"

[patch.crates-io]
wgpu-hal = { path = "../../a/anomalyco/rune/vendor/wgpu-hal" }
winit = { path = "../../a/anomalyco/rune/vendor/winit" }
parley_engine = { path = "../../a/anomalyco/rune/vendor/parley_engine" }
accesskit_windows = { path = "../../a/anomalyco/rune/vendor/accesskit_windows" }
accesskit_macos = { path = "../../a/anomalyco/rune/vendor/accesskit_macos" }
```

Against current [`rune/Cargo.toml`](file:///home/rektide/archive/anomalyco/rune/Cargo.toml#L134-L169) and [`crates/rune/README.md`](file:///home/rektide/archive/anomalyco/rune/crates/rune/README.md#depending-on-rune) (lines 18–35):

- **`winit`, `parley_engine`, `accesskit_windows`, and `accesskit_macos` are gone from `vendor/`.** Rune now hosts all 6 platforms directly through first-party `crates/rune-window` (aliased internally via `extern crate rune_window as winit` in [`crates/rune/src/lib.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/lib.rs#L19)), implements accessibility natively in `crates/rune-a11y`, shapes text with `crates/rune-text` (`harfrust` + `skrifa`), and rasterizes SVGs with `crates/rune-svg`.
- **Current Rune (`wgpu ~30.0.1`) patches exactly three crates**: `wgpu`, `wgpu-hal`, and `naga` (`vendor/wgpu`, `vendor/wgpu-hal`, `vendor/naga`).
- **Direct `wayland-client` in app manifests is unnecessary.** Even in `umbriations`, `wayland-client` in `Cargo.toml` is dead weight (unused in `src/`). Rune loads `libwayland-client.so.0` and `libxkbcommon.so.0` dynamically via `dlopen` at runtime (`wayland-dlopen` / `xkbcommon-dl` in [`crates/rune/Cargo.toml`](file:///home/rektide/archive/anomalyco/rune/crates/rune/Cargo.toml#L383-L391)), requiring zero `-dev` C headers at link time.

For `baosk` building against the local archive checkout `/home/rektide/archive/anomalyco/rune` (or a pinned git revision with `.cargo/config.toml` `url.<mirror>.insteadOf` for offline builds, per [`crates/rune/README.md`](file:///home/rektide/archive/anomalyco/rune/crates/rune/README.md#depending-on-rune) lines 36–52), the required workspace patch block is:

```toml
[patch.crates-io]
wgpu = { path = "../../archive/anomalyco/rune/vendor/wgpu" }
wgpu-hal = { path = "../../archive/anomalyco/rune/vendor/wgpu-hal" }
naga = { path = "../../archive/anomalyco/rune/vendor/naga" }
```

> [!IMPORTANT]
> Every `rune` / `rune-kit` dependency and all three `[patch.crates-io]` entries must point to the **exact same source kind** (all local `path` or all identical `(git, rev)`). Mixing a `path` dependency with `git` patches causes Cargo to either compile duplicate copies of `wgpu` or emit `Patch ... was not used in the crate graph`. Run Rune's `scripts/check_rune_pins.py` when bumping revisions.

### Feature selection for `baosk` (avoiding Umbriations' SVG blind spot)

Umbriations disabled default features and enabled only `features = ["embedded-fonts"]` ([`umbriations/Cargo.toml`](file:///home/rektide/src/umbriations/Cargo.toml#L58)) because its UI drew exclusively text and `Shape` vector lines. In current [`crates/rune/Cargo.toml`](file:///home/rektide/archive/anomalyco/rune/crates/rune/Cargo.toml#L10-L270):

- Without `"svg"`, any SVG load resolves immediately to `ImageError("SVG images need rune's svg feature")` ([`crates/rune-image/src/lib.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune-image/src/lib.rs#L146)).
- Plain `"svg"` is pure vector (`rune-svg`); SVGs containing embedded raster `<image>` bitmaps also need `"svg-raster"` ([`crates/rune/Cargo.toml`](file:///home/rektide/archive/anomalyco/rune/crates/rune/Cargo.toml#L204-L206)), and SVGs containing `<text>` tags need `"svg-text"` with explicit font bytes ([`crates/rune/Cargo.toml`](file:///home/rektide/archive/anomalyco/rune/crates/rune/Cargo.toml#L207-L210)).
- Conversely, `rune`'s full `default` feature set pulls in `hunspell`, `media` (video/audio codecs), `pdf-preview`, `icc`, and `devtools` (`rune-preview`).

Recommended feature split for `baosk`:

| Target surface | Recommended Rune crates & features | Rationale |
|---|---|---|
| **Minimal resident wink binary** | `rune` with `default-features = false, features = ["cpu-boot", "embedded-sans", "json", "png", "svg", "svg-raster", "x11"]` | Drops `hunspell`, `rune-media`, `rune-preview`, `dbus`, and `moxcms` ICC tables while supporting `dude.svg`, raster/SVG portraits, XWayland click-through fallback on GNOME, and debug headless `--snap`/`--tree` (`json` enables headless CLI in debug builds automatically; release builds stay ~3.5 MB smaller without `tooling`). |
| **Micro-apps, Omni & Workbench** | Above + `"accessibility"`, `"embedded-mono"`, `"dbus"` + `rune-kit-core` (`features = ["chart", "ansi-log", "timeline"]`) or `rune-kit` + optional `tooling = ["rune/tooling"]` | Enables AT-SPI2 accessibility, monospace hex/CBOR dumps, StatusNotifierItem tray / portal support, and virtualized tables/tabs/menus while keeping release `tooling` opt-in for benchmarks and CI captures. |

### Workspace boundary consideration in `baosk`

[`/Cargo.toml`](/Cargo.toml#L15-L27) already excludes `services/` so host `x86_64` `cargo test` runs offline without colliding with Xous `riscv32imac-unknown-xous-elf` `[patch.crates-io]` overrides. Adding Rune's `[patch.crates-io]` to the root [`/Cargo.toml`](/Cargo.toml) works cleanly on `x86_64` as long as `~/archive/anomalyco/rune` is present locally and `default-members` (or selective `-p`) keeps firmware-adjacent CLI builds (`baosk-signal`, `baosk-monitor`, `baosk-ctap22`) fast without compiling `wgpu` unless a GUI crate is requested.

---

## 2. Resident / invisible popup architecture: `umbriations/src/popup.rs` vs. native Rune

### Why Umbriations abandoned `wlr-layer-shell`—and why `baosk-wink` needs the opposite choice

Tracing [`design/popup/popup0.sol62m.md`](file:///home/rektide/src/umbriations/design/popup/popup0.sol62m.md), [`doc/popup/verification.md`](file:///home/rektide/src/umbriations/doc/popup/verification.md#historical-layer-checks), [`src/popup.rs`](file:///home/rektide/src/umbriations/src/popup.rs#L50-L144), and [`src/popup/ipc.rs`](file:///home/rektide/src/umbriations/src/popup/ipc.rs#L52-L274) clarifies a critical historical distinction:

1. Umbriations **initially built and verified** a `zwlr_layer_shell_v1` popup via `App::overlay` ([`doc/popup/verification.md`](file:///home/rektide/src/umbriations/doc/popup/verification.md#historical-layer-checks) lines 70–129). During that work, two early Rune Wayland layer bugs—missing focus enter/leave forwarding to `on_focus` and partial reads of 35 KB XKB keymap fds ([`doc/popup/verification.md`](file:///home/rektide/src/umbriations/doc/popup/verification.md#live-arrow-key-regression) lines 85–88)—were fixed upstream in Rune.
2. Umbriations later switched [`src/popup.rs`](file:///home/rektide/src/umbriations/src/popup.rs#L53-L75) to an **ordinary managed Wayland toplevel** (`App::new(...).windowless()` + `rune::set_app_id("org.rektide.Umbriations.Popup")` + `AppHandle::open()` / `activate(token)` / `hide()`) **only because Umbriations is an interactive keyboard search/switcher app** that wanted compositor-managed `Super+drag` window move/resize and immediate text-field focus.
3. That choice came with two costs explicitly documented in [`umbriations/README.md`](file:///home/rektide/src/umbriations/README.md#wayland-popup) (lines 74–75):
   - **Mandatory user compositor rules**: without configuring `default_floating` (Umbriel) or `open-floating true` (niri/Sway) for `org.rektide.Umbriations.Popup`, tiling compositors **tile the popup into the workspace layout**.
   - **Focus theft & observer effect**: opening via `AppHandle::open()` / `activate(token)` requests seat keyboard focus, defocusing whatever window the user was working in.

> [!CAUTION]
> **For `baosk`'s wink/presence popup, a focus-taking managed toplevel is actively harmful.** When `SignalEvent::UpPrompt` or `SignalEvent::Wink` fires during a browser WebAuthn ceremony, `ssh` login, or `sudo` prompt, stealing Wayland seat focus from the browser or terminal interrupts typing and can cause strict WebAuthn user-agent focus checks to abort or stall the ceremony.

### Native Rune `App::overlay` is purpose-built for `baosk-wink`

Current Rune's first-party overlay engine ([`crates/rune/src/overlay.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay.rs#L1-L24), [`crates/rune/src/overlay/options.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/options.rs#L280-L381), [`crates/rune/src/overlay/configured.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/configured.rs#L119-L645), demonstrated in [`examples/background/src/main.rs`](file:///home/rektide/archive/anomalyco/rune/examples/background/src/main.rs#L147-L246)) solves every requirement of `baosk-wink` natively:

| Capability | Umbriations (`popup.rs` + `ipc.rs`) | Current Rune native (`App::windowless()` + `App::overlay`) | Recommendation for `baosk-wink` |
|---|---|---|---|
| **Wayland surface role** | Managed `xdg_toplevel` (`org.rektide.Umbriations.Popup`); tiles unless user writes compositor rules. | `zwlr_layer_shell_v1` `Overlay` layer (`exclusive_zone = 0`); floats above windows at exact `ScreenEdge` + `Align` + `margin` with **zero compositor rules**. | **Use `App::overlay`** (`ScreenEdge::Top` or `Bottom`, `Align::End` or `Center`). |
| **GNOME / non-layer-shell fallback** | Regular window. | Automatic fallback to XWayland override-redirect ARGB click-through window (`OverlayInput::None` with `x11` feature), or degraded toplevel reported via `OverlayCapabilities` ([`overlay.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay.rs#L9-L13)). | Keep `x11` feature enabled so GNOME Wayland still gets a non-activating floating wink HUD. |
| **Focus & pointer policy** | Steals keyboard focus via `XDG_ACTIVATION_TOKEN`; closes on blur (`Popup::focus`, [`popup.rs`](file:///home/rektide/src/umbriations/src/popup.rs#L13-L24)). | `KeyPolicy::None` (default) never steals keyboard focus. `OverlayInput::None` passes 100% of clicks through; `OverlayInput::Regions` intercepts clicks *only* on elements marked `.hit()` ([`options.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/options.rs#L282-L329)). | Default to `KeyPolicy::None` + `OverlayInput::None` (pure click-through visual wink), or `OverlayInput::Regions` if a tiny `.hit()` dismiss/open-workbench pill is desired. |
| **Idle GPU & RAM footprint** | Retains `wgpu::Device` and renderer forever while hidden (did not call `.release_gpu_when_closed()`). | Wayland destroys `wl_surface` + swapchain on `overlay.hide()`. `.release_gpu_after(Duration::from_secs(30))` + `OverlayOptions { prewarm: true, .. }` keeps CPU SVG/glyph masks warm across burst winks and frees GPU resources after 30 s idle ([`configured.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/configured.rs#L442-L449)); `.frame_latency(1)` minimizes Vulkan swapchain buffers ([`configured.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/configured.rs#L573-L599)). | Use `.windowless().keep_running()` on `App` + `.release_gpu_after(Duration::from_secs(30))` and `.frame_latency(1)` on `OverlaySpec`. |
| **Reveal animation** | `tx.instant()` + `tx.resize_window_instant(...)` snaps without entrance motion ([`popup.rs`](file:///home/rektide/src/umbriations/src/popup.rs#L105-L106)). | `.animate_reveal()` plays analytic `Spring` motion from frame 1 when `overlay.show()` maps the surface ([`configured.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/configured.rs#L483-L486)); `.sizing(ContentSizing::Fit)` measures exact bounds before frame 1 with zero size flash ([`configured.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/configured.rs#L119-L140)). | Use `.animate_reveal()` for bouncy portrait/LED entrance and `.sizing(ContentSizing::Fit)` (or fixed compact card dimensions). |
| **Visibility confirmation** | Fragile **triple-nested `update_if`** chain guessing 2 event-loop turns to check `is_visible()` ([`popup.rs`](file:///home/rektide/src/umbriations/src/popup.rs#L118-L134)). | First-party `OverlayHandle::after_presented`, `after_committed`, and `after_hidden` (`wl_display.sync` roundtrip) ([`overlay/handle.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/handle.rs#L201-L316)). | **Never copy the nested `update_if` hack**; use `after_presented` / `after_hidden` whenever a CLI caller needs synchronous confirmation. |

### What *is* worth keeping from `umbriations/src/popup/ipc.rs` (and the `/dev/ttyACM0` single-reader constraint)

Even though `baosk-wink` is triggered primarily by inbound USB serial frames rather than a compositor hotkey, **two daemon concerns from [`src/popup/ipc.rs`](file:///home/rektide/src/umbriations/src/popup/ipc.rs#L52-L236) remain directly relevant**:

1. **Per-Wayland-socket `{dev:x}-{ino:x}` lease vs. `rune::single_instance`**:
   - Rune's built-in `rune::single_instance("org.rektide.Baosk.Wink")` ([`crates/rune/src/open_url/instance.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/open_url/instance.rs#L73)) locks `$XDG_RUNTIME_DIR/rune-instance-<id>.sock` globally per user (and claims `org.freedesktop.Application` on session D-Bus unless `.single_instance_dbus(false)` is set in [`app/options.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/app/options.rs#L99-L114)).
   - Umbriations' `Paths::new()` ([`popup/ipc.rs`](file:///home/rektide/src/umbriations/src/popup/ipc.rs#L53-L86)) stats `$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY` and keys `.sock`/`.lock`/`.log` by `{dev:x}-{ino:x}` inside a `0700`-verified runtime directory, plus uses `File::try_lock()` and `wait_for_shutdown` ([`popup/ipc.rs`](file:///home/rektide/src/umbriations/src/popup/ipc.rs#L149-L163)) so a compositor restart or nested disposable Wayland test compositor (`umbriel` / `niri` / `sway`) gets an isolated resident and `stop -> start` never races stale locks. That ~100-line lease hygiene is cleaner for Wayland test isolation than a user-global lock.
2. **Exclusive `/dev/ttyACM0` ownership & local frame fan-out**:
   - In Umbriations, `umbrielog` tailed an on-disk journal file, so running the main viewer alongside the resident popup did not corrupt the stream.
   - In `baosk`, [`SerialPort::open`](/crates/baosk-monitor/src/serial.rs#L47-L111) opens `/dev/serial/by-id/*Baochip*` (`/dev/ttyACM0`) and calls `tcflush(fd, TCIOFLUSH)` ([`serial.rs`](/crates/baosk-monitor/src/serial.rs#L108)). **Two processes reading the same POSIX tty character device concurrently will steal arbitrary byte chunks from each other and corrupt COBS `0x00`-delimited Postcard frames!**
   - Therefore, if `baosk-wink` is running in the background while the user launches a standalone micro-app, the Omni dashboard, or the Workbench:
     - **Recommended design**: let the resident background daemon own the physical `SerialPort` + `StreamDecoder` and expose a lightweight Unix domain socket under `$XDG_RUNTIME_DIR/baosk/` that broadcasts decoded `DecodedFrame`s (and accepts `HostCmd`s + synthetic `preview-wink` / `status` / `stop` requests) to any attached GUI clients—with direct `SerialPort::open` fallback when no daemon is running!

### Rendering `dude.svg` and `/home/rektide/src/lebaosite` portraits in the wink overlay

Current Rune provides two complementary vector/portrait paths:

- **Multi-color SVGs & raster portraits (`ImageCache`)**: [`crates/rune-image/src/image.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune-image/src/image.rs#L71-L104) decodes embedded (`include_bytes!`) or on-disk SVG, SVGZ, and PNG assets via `rune-svg` at 2× supersampling while preserving `intrinsic_size()`. Because `ImageCache::load` decodes off-thread and paints transparent until ready ([`image.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune-image/src/image.rs#L24)), **`baosk-wink` should warm `dude.svg` and portrait `Image` handles during startup (`OverlaySpec::setup` or `init` with `.wait()`)** so the very first frame of a 640 ms `CTAPHID_WINK` renders the portrait immediately with zero pop-in.
- **Animated LED ring / wink state (`Shape` / `Icon` / `Spring`)**: wrap the portrait in Rune keyed elements using analytic springs (opacity, scale bounce, border glow in OKLCH via `rune::oklch`) driven by `BlinkConfig` (`DEFAULT_WINK`: 4 cycles of 80 ms on / 80 ms off; `DEFAULT_UP_PROMPT`: continuous 200 ms on / 300 ms off from [`baosk-signal`](/crates/baosk-signal/src/lib.rs#L121-L135)).

---

## 3. Background I/O → UI state model and "zero work at rest"

### The hidden 500 ms latency & idle-wake bug in Umbriations

Inspecting [`umbriations/src/source.rs`](file:///home/rektide/src/umbriations/src/source.rs#L163-L184) alongside [`umbriations/src/model.rs`](file:///home/rektide/src/umbriations/src/model.rs#L862-L900) uncovers an important architectural flaw that `baosk` must **not** copy:

1. In [`source.rs`](file:///home/rektide/src/umbriations/src/source.rs#L165-L175), the reader thread pushes decoded records into `sync_channel(256)` **without holding an `AppHandle` or `rune::Waker`**. Arrival of a record does **not** wake the UI event loop.
2. To compensate, `State::poll` ([`model.rs`](file:///home/rektide/src/umbriations/src/model.rs#L897-L898)) unconditionally re-arms a **perpetual 500 ms timer** on every turn—even while hidden:
   ```rust
   // umbriations/src/model.rs:888-899 — DO NOT COPY THIS POLLING LOOP
   let right = s.latest.map_or(s.right, |t| if !s.following || !s.live_clock { t + 1 } else { now.max(t + 1) });
   changed |= right != s.right;
   ...
   s.due = clock + 0.5;
   tx.wake_after(Duration::from_millis(500));
   changed
   ```
3. Consequences for `baosk`:
   - **Up to 500 ms display lag**: [`BlinkConfig::DEFAULT_WINK`](/crates/baosk-signal/src/lib.rs#L130-L134) is `count: 4, on_ms: 80, off_ms: 80` (640 ms total). A 500 ms poll interval would miss 78% of the hardware wink before showing frame 1!
   - **Violates Rune's zero-work-at-rest lifecycle**: Rune trims spare layouts, GPU targets, and glibc heap (`malloc_trim(0)`) after 2–10 s of uninterrupted idle rest ([`crates/rune/README.md`](file:///home/rektide/archive/anomalyco/rune/crates/rune/README.md#launching-fast) lines 336–339, [`app/options.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/app/options.rs#L115-L132)). Umbriations' 2 Hz `right = now` mutation forces full view + `Shape` rebuilds every 500 ms whenever visible and wakes the loop twice per second forever while hidden.

### Event-driven push architecture for `baosk` (< 1 ms wake, 0 Hz at rest)

```mermaid
flowchart LR
  usb_port["Baochip CDC-ACM (/dev/ttyACM0)"] --> serial_worker["Serial Worker Thread (poll + read_timeout)"]
  serial_worker --> stream_decoder["baosk_monitor::StreamDecoder (Postcard+COBS / KV / JSONL)"]
  stream_decoder -->|"SignalEvent::Wink / UpPrompt / Fault"| overlay_handle["OverlayHandle::update + show() (<1 ms wake)"]
  stream_decoder -->|"StatusSnapshot / Ack / Events"| app_handle["AppHandle::update_if (Tracked state slices)"]
  stream_decoder -->|"SignalLevel::Tuning CapSample (high-rate)"| live_track["rune::Live<T> (zero view commits)"]
```

Current Rune gives `baosk` three distinct, zero-idle-cost primitives matched to event frequency:

1. **Immediate state transitions (`OverlayHandle::update` / `AppHandle::update_if`)**:
   - The blocking serial reader thread ([`SerialPort::read_timeout`](/crates/baosk-monitor/src/serial.rs#L116-L151) + [`StreamDecoder::push_bytes`](/crates/baosk-monitor/src/lib.rs#L225-L243)) sleeps in the kernel inside `libc::poll()` consuming **0% CPU** when the authenticator is quiet.
   - The instant a `SignalEvent::Wink { active: true }` or `SignalEvent::UpPrompt` frame decodes, the reader thread calls `overlay.update(...)` and `overlay.show()` ([`overlay/handle.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/handle.rs#L183-L344)), waking the Wayland event loop immediately (< 1 ms).
   - `Tx::wake_after` is scheduled **only** while an active multi-cycle blink pattern (`on_ms` / `off_ms`) or post-confirmation linger timeout (e.g., showing a 600 ms green `UpConfirmed` checkmark before `overlay.hide()`) is actually in flight. Once hidden and idle, **zero timers remain armed**.
2. **High-frequency tuning streams (`rune::Live<T>` + `Tx::live_only()`)**:
   - At [`SignalLevel::Tuning`](/crates/baosk-signal/src/lib.rs#L41-L42), raw capacitive-touch samples stream continuously. Instead of rebuilding the Taffy widget tree on every sample, write samples into a `Live<f32>` / `LiveShape` or shared ring buffer + `LiveRev` ([`crates/rune/src/lib.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/lib.rs#L322), [`examples/overlay/src/main.rs`](file:///home/rektide/archive/anomalyco/rune/examples/overlay/src/main.rs#L50-L64)) for zero-layout-commit 60–120 Hz oscilloscope rendering.
3. **Structured async operations (`rune::task`, `rune::Latest`, `rune::machine`)**:
   - In [`umbriations/src/activate.rs`](file:///home/rektide/src/umbriations/src/activate.rs#L23-L167), running a background RPC required hand-rolling `Attempt { receipt: Receiver, canceled: Arc<AtomicBool> }` and polling `try_recv()` on a 25 ms `tx.wake_after(CHECK)` timer loop.
   - Current `rune_core` provides `rune::task::spawn` / `rune::task::serve`, `rune::Latest<T>` (latest-wins worker pool), and `rune::machine` (`Attempt`-fenced state machines, [`crates/rune/README.md`](file:///home/rektide/archive/anomalyco/rune/crates/rune/README.md#views-state-and-background-work) lines 108–112). Use these for blocking USB HID CTAP2.2 test ceremonies (`makeCredential`, `getAssertion`, PIN retries, vendor provisioning) so results wake the UI on completion without 25 ms polling timers.
4. **Keep Umbriations' USB reconnect backoff semantics**:
   - Umbriations' exponential backoff (`1 s → 2 s → 4 s … → 30 s`, resetting to `1 s` after 30 s of healthy connection, and retaining last-known snapshot labeled `"Disconnected / Reconnecting"` rather than blanking the screen in [`model.rs`](file:///home/rektide/src/umbriations/src/model.rs#L800-L846)) maps cleanly onto Baochip USB unplug/reboot (`AckKind::Reboot`) cycles—just run the sleep/retry inside the dedicated serial worker thread (or `inotify` on `/dev/serial/by-id`) rather than waking the UI loop when nothing changed.

---

## 4. View composition, multi-view switching, key routing, persistence, and headless verification

### View composition: state-projection lenses vs. monolithic raw-hex views

- **Worth keeping — generic state-projection lens (`fn(&mut S) -> &mut SliceState`)**:
  In [`umbriations/src/view.rs`](file:///home/rektide/src/umbriations/src/view.rs#L524-L530), `pub(crate) fn view<S: 'static>(s: &State, compact: bool, model: fn(&mut S) -> &mut State, ...)` parameterizes event handlers over the root window state `S`. Both the standalone `App<State>` (`model = |s| s`, [`view.rs`](file:///home/rektide/src/umbriations/src/view.rs#L475-L477)) and the wrapped `App<Popup>` (`model = |s: &mut Popup| &mut s.model`, [`popup.rs`](file:///home/rektide/src/umbriations/src/popup.rs#L38-L40)) mount the exact same view tree with zero trait-object boxing or message-enum boilerplate.
  - **Direct win for `baosk` modular micro-apps**: if each capability module exposes `pub fn view<S: 'static>(slice: &PresenceState, compact: bool, cx: &mut Cx<S>, lens: fn(&mut S) -> &mut PresenceState) -> El`, then:
    1. Its standalone micro-app binary passes `S = PresenceState` and `lens = |s| s`.
    2. The single-screen **Omni** app passes `S = OmniState`, `compact = true`, and `lens = |s| &mut s.presence`.
    3. The **Tabbed Workbench** passes `S = WorkbenchState`, `compact = false`, and `lens = |s| &mut s.presence`.
- **Worth keeping — hex-escaped opaque `.key(...)` identifiers**:
  [`umbriations/src/model.rs`](file:///home/rektide/src/umbriations/src/model.rs#L178-L185) hex-encodes arbitrary runtime strings (`app_id`, `window_id`) before inserting them into `.key(...)` because Rune reserves `/` for `"parent/child"` key-path scoping ([`crates/rune/README.md`](file:///home/rektide/archive/anomalyco/rune/crates/rune/README.md#views-state-and-background-work) line 98). Apply this same escaping in `baosk` for `/dev/serial/by-id/...` device paths, WebAuthn RP IDs / origin URLs, and raw credential IDs.
- **Avoid — hand-rolling raw sRGB hex tokens, menus, tabs, and O(N) uncached lists**:
  - [`umbriations/src/view.rs`](file:///home/rektide/src/umbriations/src/view.rs#L8-L159) predated `rune-kit` maturity and hand-rolled `fn c(rgb: u32)`, `button`, `menu_item`, `range_menu`, and `row_menu`, while rebuilding every row and every row's `Shape` chart from scratch on every commit ([`view.rs`](file:///home/rektide/src/umbriations/src/view.rs#L649-L759)).
  - In `baosk`, build on **`rune::tok`** / **`rune-kit-core`** ([`crates/rune-kit/README.md`](file:///home/rektide/archive/anomalyco/rune/crates/rune-kit/README.md#components) lines 24–100):
    - Derive a unified Baochip palette via `Kit::from_palette(PaletteSeed { bg, fg, accent })` plus domain semantic colours (LED states, fault severity, captouch thresholds) via `rune_kit::KitExt` ([`crates/rune-kit/README.md`](file:///home/rektide/archive/anomalyco/rune/crates/rune-kit/README.md#third-party-component-libraries) line 118).
    - Use `TabStrip` or `SegmentedControl::as_tabs()` + `shell::SplitView` / `Toolbar` for the Workbench, `Table` + `TableState` (virtualized 100k+ rows, sticky resizable columns) for live signal packet logs and discoverable CTAP2.2 credentials, and `Card`, `Badge`, `Callout`, `Switch`, `Select`, `Popover`, `Dialog`, `Menu`, and `ToastRegion` for forms and test flows.
    - Wrap independent Omni dashboard cards in `rune::region("presence", ...)` / `rune::region("tuning", ...)` backed by `Tracked<T>` and `Selector<T>` ([`crates/rune/README.md`](file:///home/rektide/archive/anomalyco/rune/crates/rune/README.md#derived-data-and-reactive-regions) lines 118–160) so an incoming telemetry tick or CTAP test step only re-evaluates its own card.
    - Watch Rune's three CSS Flexbox differences ([`crates/rune/README.md`](file:///home/rektide/archive/anomalyco/rune/crates/rune/README.md#layout-rules) lines 169–190): `flex-shrink` defaults to `0` (add `.shrink()` or `.truncate()`), `.grow(1.0).scroll(...)` inside nested flex columns needs `.min_h(0.0)` on every intermediate column ancestor, and borders take `0 pt` layout width unless `.border_layout()` is set.

### Keyboard routing: avoid Umbriations' "always-focused search field" trap

In [`umbriations/src/model.rs`](file:///home/rektide/src/umbriations/src/model.rs#L939-L1074) and [`src/view.rs`](file:///home/rektide/src/umbriations/src/view.rs#L339-L344), the `Find` `text_input` stays focused permanently; `on_input_key` tunnels navigation keys (`Escape`, `Tab`, `Up`, `Down`, `Enter`) out to `State::key`, `.on_background_press(|_| {}).keeps_text_selection()` ([`view.rs`](file:///home/rektide/src/umbriations/src/view.rs#L544)) prevents clicks on chrome from blurring the input, and ~60 lines of `find_active` bookkeeping restore focus whenever a menu closes. While clever for a pure launcher, **in a multi-tabbed workbench with multiple form inputs (PIN fields, RP ID inputs, blink-ms editors), permanent focus hijacking breaks normal Tab traversal and form editing**.

Instead, use current Rune's 13-step key router ([`crates/rune/README.md`](file:///home/rektide/archive/anomalyco/rune/crates/rune/README.md#key-routing) lines 242–274):
- Register window-wide shortcuts (`Ctrl+1..5` tab switch, `Ctrl+W` wink test, `Ctrl+F` / `/` focus filter) via `App::on_key_capture` ([`app/options.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/app/options.rs#L136-L160)) or declarative `rune::Keymap` / `Chord`, checking `!tx.text_focused()` before claiming plain printable shortcuts like `/` or `?`.
- Use `.tab_visits_controls(true)` ([`app/options.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/app/options.rs#L51-L55)) and `.focus_group()` so keyboard navigation across Workbench controls works natively on Linux without custom focus-restoration state machines.

### `figment2` + atomic `state.toml` persistence (`umbriations/src/prefs.rs`)

[`umbriations/src/prefs.rs`](file:///home/rektide/src/umbriations/src/prefs.rs#L175-L269) is **exemplary Rekon Rust practice** and should be adopted nearly verbatim in a shared `baosk` UI support module:

1. **Clean state vs. config separation**: persists mutable UI preferences (active workbench tab, window dimensions per mode, collapsed sections, selected wire/display filters) in `$XDG_STATE_HOME/baosk/state.toml`, never storing sensitive CTAP2 PINs, credential material, or transient logs. (Layer user-authored read-only config separately from `$XDG_CONFIG_HOME/baosk/config.toml` + `BAOSK_*` env + explicit `clap` flags via `figment2`).
2. **Headless & demo isolation**: `Store::open(!rune::is_headless())` ([`umbriations/src/lib.rs`](file:///home/rektide/src/umbriations/src/lib.rs#L36)) disables disk reads/writes during `--snap`/`--tree`/`--script` runs so developer machine state never alters snapshot baselines, and `BAOSK_DEMO=1` routes to `demo-state.toml` ([`prefs.rs`](file:///home/rektide/src/umbriations/src/prefs.rs#L186-L190)).
3. **Debounced resize saves**: `.on_layout_tx(...)` records viewport size and schedules a 300 ms `tx.wake_after` debounce ([`model.rs`](file:///home/rektide/src/umbriations/src/model.rs#L718-L735)), plus `.on_close(|s, _| s.flush_size())` ([`lib.rs`](file:///home/rektide/src/umbriations/src/lib.rs#L57)), avoiding disk writes during live compositor drag-resizes.
4. **Multi-process atomic read-modify-rename**: [`update_file`](file:///home/rektide/src/umbriations/src/prefs.rs#L248-L269) locks a sibling `state.lock` file (`lock.lock()`), re-reads the current TOML over `Serialized::defaults`, mutates only the caller's field slice, writes pretty TOML via `toml_edit::ser::to_string_pretty` to `tempfile::NamedTempFile::new_in(parent)`, calls `sync_all()`, atomically `persist`s, and refuses to overwrite malformed user-edited TOML ([`prefs.rs`](file:///home/rektide/src/umbriations/src/prefs.rs#L360-L366)). Because `baosk` will have multiple standalone micro-apps plus Omni and Workbench sharing `$XDG_STATE_HOME/baosk/state.toml`, this field-scoped locked read-modify-rename prevents one micro-app's close from clobbering another's saved window size.

### Headless verification, scenes, Criterion frame benches, and Tracy

Umbriations demonstrates a tight verification pyramid that pairs directly with current Rune's expanded agent tooling ([`crates/rune/README.md`](file:///home/rektide/archive/anomalyco/rune/crates/rune/README.md#agent-tooling) lines 360–469):

- **Named `scenes` on both windows and overlays**: register deterministic fixture states on `AppSpec::scenes` ([`umbriations/src/lib.rs`](file:///home/rektide/src/umbriations/src/lib.rs#L50-L53)) **and** `OverlaySpec::scenes` ([`overlay/configured.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/overlay/configured.rs#L295-L298)). Every `baosk` micro-app and the `baosk-wink` overlay can render deterministic PNGs and accessibility/layout JSON with zero USB hardware or Wayland display server:
  ```sh
  cargo run -p baosk-wink -- --window baosk-wink --scene up-prompt --snap .test-agent/rune/wink-prompt.png
  cargo run -p baosk-desktop -- --scene omni-fault --tree .test-agent/rune/omni-tree.json --snap .test-agent/rune/omni.png
  ```
- **Component stories via `App::playground`**: current Rune also supports registering each capability micro-app slice in `App::playground` (`--playground`, `--list-stories`), enabling interactive theme/scale/reduced-motion browsing and cropped `--stage-only` snapshots ([`crates/rune/README.md`](file:///home/rektide/archive/anomalyco/rune/crates/rune/README.md#agent-tooling) lines 383–386, 438).
- **Fast off-screen `cargo nextest` tests (`rune::Runtime` / `App::headless_runtime`)**: Umbriations' unit tests ([`popup.rs`](file:///home/rektide/src/umbriations/src/popup.rs#L150-L207), [`model.rs`](file:///home/rektide/src/umbriations/src/model.rs#L1143-L1218)) instantiate `rune::Runtime::new(state, view, size, Env::new(true, 1.))`, drive `rt.frame(0.)`, locate elements by key (`rt.find(key)`), inject pointer/keyboard events, and assert layout rectangles (`element.rect`) and text/labels in milliseconds without a GPU or Wayland socket.
- **Criterion frame benchmark seam (`bench.rs` + `benches/frame.rs`)**: exposing a `#[doc(hidden)] pub mod bench;` wrapper ([`umbriations/src/bench.rs`](file:///home/rektide/src/umbriations/src/bench.rs#L19-L42), [`benches/frame.rs`](file:///home/rektide/src/umbriations/benches/frame.rs#L7-L36)) lets Criterion measure `view` tree construction, `rt.invalidate() + rt.frame()`, `rt.stats.layout_nodes`, and uber-quad `rt.instances.len()`—useful for keeping the dense Omni screen and captouch oscilloscope well under 1 ms CPU/frame.
- **Tracy `manual-lifetime` caveat**: if opt-in `tracing-tracy` is added later, preserve Umbriations' `features = ["enable", "ondemand", "only-localhost", "manual-lifetime"]` comment ([`umbriations/Cargo.toml`](file:///home/rektide/src/umbriations/Cargo.toml#L62-L63), [`src/obs.rs`](file:///home/rektide/src/umbriations/src/obs.rs#L129-L184)): without `manual-lifetime`, Tracy's C++ static constructor spawns a background listener socket before `main()`, even inside short-lived CLI subcommands! Also consider Rune's built-in `.dev_stats(|| ...)` with `procwatch` ([`app/options.rs`](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/app/options.rs#L173-L176)) and `--trace` before adding external profiler dependencies.

---

## 5. Summary critique & recommended architecture for `baosk`

### Copy vs. avoid matrix

| Area | Copy / adapt from Umbriations | Avoid / replace with current Rune |
|---|---|---|
| **Cargo & patches** | Opt-in `rune/tooling` feature gating for release benchmarks. | **Do not copy** `winit`/`parley_engine`/`accesskit_*` patches or `embedded-fonts`-only feature list; patch `{wgpu, wgpu-hal, naga}` and enable `svg` + `svg-raster` + `png`. |
| **Resident wink popup** | `{dev:x}-{ino:x}` `$XDG_RUNTIME_DIR` session scoping, `0700` dir check, and `File::try_lock()` shutdown barrier ([`popup/ipc.rs`](file:///home/rektide/src/umbriations/src/popup/ipc.rs#L53-L236)). | **Do not use** a focus-taking managed `xdg_toplevel` or triple-nested `update_if` visibility polling ([`popup.rs`](file:///home/rektide/src/umbriations/src/popup.rs#L53-L134)). Use `App::windowless()` + `App::overlay` (`KeyPolicy::None`, `OverlayInput::None`/`Regions`, `animate_reveal`, `release_gpu_after`, `after_presented`). |
| **Serial / background I/O** | Exponential reconnect backoff (`1s..=30s`) preserving last known snapshot with clear `"Reconnecting"` badge ([`model.rs`](file:///home/rektide/src/umbriations/src/model.rs#L800-L846)). | **Do not use** an un-woken `sync_channel` + perpetual 500 ms `tx.wake_after` loop ([`model.rs`](file:///home/rektide/src/umbriations/src/model.rs#L897-L898)) or 25 ms `Attempt` polling ([`activate.rs`](file:///home/rektide/src/umbriations/src/activate.rs#L96-L167)). Push directly via `OverlayHandle::update` / `AppHandle::update_if`, `Live<T>` for tuning streams, and `rune::task` / `rune::machine` for CTAP ceremonies. |
| **Module & view structure** | Generic `fn(&mut S) -> &mut Slice` projection lenses ([`view.rs`](file:///home/rektide/src/umbriations/src/view.rs#L524-L530)); hex-escaped `.key()` strings ([`model.rs`](file:///home/rektide/src/umbriations/src/model.rs#L178-L185)); explicit ARIA roles/labels. | **Do not build** a 2,275-line monolithic `model.rs` or raw-hex custom widgets. Split by domain capability, theme via `rune-kit` (`Kit::from_palette` + `KitExt`), and isolate redraws with `Tracked<T>`, `Selector<T>`, `region(...)`, and virtualized `Table` / `virtual_rows`. |
| **Keyboard routing** | Layered `Escape` dismissal priority (close menu/popover -> clear filter -> dismiss). | **Do not keep** a search `text_input` permanently focused with `find_active` focus-stealing workarounds. Use `App::on_key_capture` (`!tx.text_focused()`) + `Keymap` + `.tab_visits_controls(true)`. |
| **Persistence & testing** | `figment2` + `state.lock` + `NamedTempFile` atomic `state.toml` with `!rune::is_headless()` and `DEMO` guards ([`prefs.rs`](file:///home/rektide/src/umbriations/src/prefs.rs#L178-L269)); `Runtime::new` unit tests; `bench.rs` Criterion frame seam. | Supplement `AppSpec::scenes` with `OverlaySpec::scenes` (`--window baosk-wink`) and `App::playground` component stories. |

### Recommended `baosk` Rune crate & module architecture

To support **standalone capability micro-apps**, the **resident invisible wink tool**, the **one-screen at-a-glance Omni app**, and the **multi-tabbed Workbench** without code duplication or `/dev/ttyACM0` port contention:

1. **Shared domain UI library (`crates/baosk-ui`)**:
   - **`assets`**: pre-decoded `ImageCache` loader for `dude.svg` and `/home/rektide/src/lebaosite` portraits, plus reusable vector `Shape` / `Icon` virtual-LED and wink-state badges.
   - **`theme`**: `rune_kit_core::Kit` palette + `BaoskTokens` (`KitExt`) for presence/LED/fault states.
   - **`prefs`**: flock-serialized atomic `$XDG_STATE_HOME/baosk/state.toml` (`figment2` + `toml_edit` + `tempfile`), storing per-window sizes (`omni_size`, `workbench_size`, micro-app sizes) and active view settings, disabled automatically when `rune::is_headless()`.
   - **`link` (device & daemon mux)**: wraps `baosk-monitor` (`discover_port`, `SerialPort`, `StreamDecoder`). Connects to a running `baosk-wink` Unix pub/sub socket under `$XDG_RUNTIME_DIR/baosk/` when present so multiple UI tools can observe live `DecodedFrame`s and send `HostCmd`s concurrently without corrupting COBS framing on `/dev/ttyACM0`, falling back to opening `SerialPort` directly when standalone.
   - **Self-contained capability slices (`slices/*`)**—each owning `State` (with `Tracked<T>` fields), `apply_event(&mut State, &DecodedFrame)`, `view_card<S>(...)` (compact summary for Omni), `view_full<S>(...)` (full micro-app & Workbench tab), `scenes`, and off-screen `rune::Runtime` tests:
     - `slices::presence` — portrait + virtual-LED state, `UpPrompt` / `Wink` visualiser, `BlinkConfig` live preview & trigger.
     - `slices::signal` — `PresenceMode`, `SignalLevel` switcher, uptime/counters, fault callout, virtualized `rune_kit::Table` packet inspector.
     - `slices::tuning` — `SignalLevel::Tuning` live captouch oscilloscope (`Live<T>` / `Shape` canvas) and calibration controls.
     - `slices::ctap` — FIDO2/CTAP2.2 `getInfo`, discoverable credentials table, PIN status, and `rune::task`-driven test ceremonies (`makeCredential`, `getAssertion`, `CTAPHID_WINK`).
     - `slices::vendor` — Baochip-1x vendor telemetry, provisioning, and raw-sign diagnostics (`baosk-vendor`).
2. **Minimal resident wink binary (`crates/baosk-wink`, or lean binary target)**:
   - Runs `App::new(...).windowless().keep_running().single_instance_dbus(false)` with one `App::overlay(OverlaySpec::new("baosk-wink", ...))` (`KeyPolicy::None`, `OverlayInput::None`, `.animate_reveal()`, `.frame_latency(1)`, `.release_gpu_after(Duration::from_secs(30))`, `OverlaySpec::scenes`).
   - Owns the background serial follower thread (0 Hz CPU at rest; < 1 ms wake on `Wink` / `UpPrompt` / `Fault`) plus optional CLI verbs (`serve`, `preview`, `status`, `stop`) and frame broadcast socket.
3. **Desktop shell binary (`crates/baosk-desktop`, or multi-entry subcommands)**:
   - `baosk-desktop omni` (default or standalone bin): single non-scrolling CSS Grid bento layout mounting `view_card` from every capability slice inside isolated `rune::region(...)` boundaries so everything fits on one dense screen at a glance.
   - `baosk-desktop workbench`: `rune_kit::TabStrip` (with `Ctrl+1..5` `on_key_capture` shortcuts and persistent connection/LED status footer) mounting `view_full` of each capability slice.
   - `baosk-desktop <slice>` (`presence`, `signal`, `tuning`, `ctap`, `vendor`): ~25-line `AppSpec` launchers opening any single capability slice as a standalone micro-app window (and exposing `--playground` / `--scene` for headless snapshot verification).
