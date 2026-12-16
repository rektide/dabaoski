---
type: Design
title: "baosk Rune desktop tools — Phase 2 reconnaissance audit, baseline-first pivot, and implementation blueprint"
description: "Consolidated Phase 2 reconnaissance report for le-baoski's Anomaly Rune desktop suite: user-directed pivot to baseline interactivity and Wayland/USB HIL verification first, visual/UX audit of all 6 Phase 1 snapshots, CTAP 2.1 LargeBlobs (0x0C) and Vendor 0x41 attestation provisioning architecture, verified Anomaly Rune Live/rune-kit/Tray/Flight-Recorder API blueprints, and sequenced execution roadmap."
resource: /design/rune/phase2-audit-and-plan0.gem4nh.md
status: draft
generated: { by: "model:google/gemini-4-neon#high", at: 2026-12-15 }
sources:
  - resource: "agy://ef9de7a1-4c67-42a7-ace8-7b571148a051"
    title: "Main orchestration session: Phase 2 reconnaissance dispatch, user baseline-first pivot, micro-app split decision, and ticket coordination"
  - resource: "agy://2a59926a-9967-4e55-ad6d-b7d9f81cd400"
    title: "UI/UX & screenshot review of all 6 headless PNG snapshots and desktop UI sources"
  - resource: "agy://57bb5038-30c9-4dd8-9f32-82bfc0305978"
    title: "Protocol and architecture research for CTAP 2.1 LargeBlobs (0x0C), largeBlobKey, and Vendor 0x41 attestation provisioning"
  - resource: "agy://1f6e53ab-085e-4501-8ffd-2f8d7ffd1fd7"
    title: "Verified Anomaly Rune API research for LiveRev/Live<T>, rune-kit Table/TabStrip, Linux StatusNotifierItem Tray, and Xous scalar IPC flight-recorder timeline"
  - resource: "agy://8f6c9c1d-a833-4626-b65b-bd4a1081f4c4"
    title: "Consolidation, OKF authoring, and rkt check verification of Phase 2 audit and blueprint document"
  - resource: /design/rune/checkin-handoff0.gem4cm.md
    title: "Phase 1 check-in record, 6-crate Rune desktop suite architecture, operator runbook, and Beads capability map"
  - resource: /design/rune/umbriations-learnings0.gem4ch.md
    title: "Comparative audit of Umbriations against current Anomaly Rune"
  - resource: /docs/HANDS_ON_ASSESSMENT.md
    title: "Hands-On Dabao Assessment Guide, USB signalling reference, and Section 3.1 cross-service Xous scalar IPC flight-recorder design"
  - resource: /crates/baosk-vendor/src/lib.rs
    title: "Isolated no_std vendor CTAP2 command suite (0x40 Telemetry, 0x41 ProvisionAttestation, 0x42 RawSign)"
  - resource: /crates/baosk-vendor/src/provisioning.rs
    title: "Vendor 0x41 lock-once attestation provisioning handler, CBOR schema, and provisioning-dev-unlock semantics"
  - resource: /crates/baosk-vendor/src/telemetry.rs
    title: "Vendor 0x40 telemetry report and capability bitflags (CAP_VENDOR_PROVISIONING, CAP_PROVISIONING_DEV_UNLOCK, CAP_BATCH_ATTESTATION)"
  - resource: /crates/baosk-crypto/src/opensk_impl.rs
    title: "DelegatedEcdsaSecretKey::import 60-byte vault-wrapped ES256 handle contract for RemoteCrypto"
  - resource: /crates/baosk-store/src/crypto.rs
    title: "EncryptedPersist ChaCha20-Poly1305 28-byte overhead and 995-byte plaintext cap per wasefire-store slot"
  - resource: /crates/baosk-env/src/customization.rs
    title: "Dabao customization constants, RFC 4122 UUIDv4 AAGUID validation, and 4-shard 3,980 B LargeBlobs budget"
  - resource: /crates/baosk-env/src/lib.rs
    title: "BaoskEnv GetInfo key 0x0B patching and vendor command dispatch"
  - resource: /crates/baosk-env/tests/vendor_commands.rs
    title: "Regression proof that disabled Vendor 0x41 falls through to legacy OpenSK CTAP 2.1-PRE credentialManagement"
  - resource: /crates/baosk-signal/src/lib.rs
    title: "Zero-cost USB CDC-ACM signalling protocol, SignalLevel tiers, and 15-variant SignalEvent enum"
  - resource: /crates/baosk-signal/src/wire/postcard.rs
    title: "Postcard+COBS 128-byte wire frame ceiling and codec"
  - resource: /desktop/Cargo.toml
    title: "Excluded Anomaly Rune desktop Cargo workspace, OpenSK/baosk-env features, and Rune feature flags"
  - resource: /desktop/assets/src/lib.rs
    title: "Embedded lebaosite League & Raster SVGs, dark Lebowski palette, and typography tokens"
  - resource: /desktop/wink/src/lib.rs
    title: "Invisible windowless Postcard+COBS Dude wink overlay"
  - resource: /desktop/wink/src/mux.rs
    title: "Per-Wayland-session flock lease and Postcard+COBS Unix domain socket fan-out hub"
  - resource: /desktop/client/src/lib.rs
    title: "Unified BaoskSession, DeviceSnapshot, wire log buffer, and deterministic demo fixture"
  - resource: /desktop/client/src/ctap.rs
    title: "Pure-Rust CTAPHID/CTAP2.1/2.2/Vendor client and SimulatedDabao engine"
  - resource: /desktop/client/src/flows.rs
    title: "Six end-to-end FIDO2/CTAP2/RRAM/Postcard+COBS test-flows"
  - resource: /desktop/client/src/prefs.rs
    title: "Atomic flock-serialized figment2 state.toml persistence"
  - resource: /desktop/microapps/src/lib.rs
    title: "Six standalone capability micro-apps, top command bar, and projection lenses"
  - resource: /desktop/microapps/src/widgets.rs
    title: "Shared Lebowski UI widgets (badge, btn, kv_pill, text_field, meter_bar)"
  - resource: /desktop/microapps/src/presence.rs
    title: "Micro-App 1: Presence, Virtual-LED & Dude Wink Studio"
  - resource: /desktop/microapps/src/captouch.rs
    title: "Micro-App 2: BIO PB12 Capacitive Touch Oscilloscope & Signal Tuner"
  - resource: /desktop/microapps/src/info.rs
    title: "Micro-App 3: CTAP 2.1/2.2 GetInfo & Vendor 0x40/0x42 Diagnostics"
  - resource: /desktop/microapps/src/creds.rs
    title: "Micro-App 4: Passkey Vault, WebAuthn PRF & ClientPIN v2 Manager"
  - resource: /desktop/microapps/src/flows.rs
    title: "Micro-App 5: Whole FIDO2/CTAP2/RRAM Test-Flow Suite Runner"
  - resource: /desktop/microapps/src/wire.rs
    title: "Micro-App 6: Postcard+COBS & CTAPHID Live Wire Frame Inspector"
  - resource: /desktop/omni/src/lib.rs
    title: "Spin 1: Single-screen at-a-glance Omni bento cockpit"
  - resource: /desktop/workbench/src/lib.rs
    title: "Spin 2: 7-tabbed management, verification, and debug workbench"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/Cargo.toml"
    title: "Rune dbus feature gate for Linux StatusNotifierItem tray support"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/tray.rs"
    title: "Standalone RAII rune::Tray, TraySpec, TrayItem, TrayEvent, and TrayError APIs"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune/src/tray/sni.rs"
    title: "Linux org.kde.StatusNotifierItem + com.canonical.dbusmenu v3 zbus backend"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune-core/src/live.rs"
    title: "Sealed LiveValue trait (f32, [f32; 2], [f32; 4], Color), Live<T>, and LiveText"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune-core/src/live/handles.rs"
    title: "LiveRev and LiveShape zero-commit reactive graphics handles"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune-kit/Cargo.toml"
    title: "rune-kit feature breakdown showing default-features = false omits syntax and studio"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune-kit-core/src/containers/table.rs"
    title: "rune-kit virtualized Table, TableColumn, TableState, Cell, and TreeGrid row nesting"
  - resource: "file:///home/rektide/archive/anomalyco/rune/crates/rune-kit-core/src/shell/tab_strip.rs"
    title: "rune-kit TabStrip, TabItem, TabOrientation, TabOverflow, and t-{id} key contract"
---

# `baosk` Rune Desktop Tools — Phase 2 Audit, Baseline-First Pivot & Architecture Plan

This document preserves every finding, pre-existing bug, architectural specification, and verified Anomaly Rune API contract from the three-stream Phase 2 reconnaissance wave, and records the operator's decision to **zoom out and fix baseline interactivity plus live Wayland/USB behavior before implementing Phase 2 features**.

---

## 1. Context & Baseline-First Pivot

### Operator Feedback & Recorded Pivot

After reviewing the Phase 1 check-in ([`checkin-handoff0.gem4cm.md`](/design/rune/checkin-handoff0.gem4cm.md)), the operator launched `baosk-omni` on a live desktop and reported:

> Tried `baosk-omni` and didn't find interactivity working; need baseline capability first.

Headless `--snap` rendering and headless `Runtime` unit tests proved Phase 1 builds and lays out widgets cleanly, **not** that live Wayland/X11 pointer clicks, text inputs, keyboard routing, scroll containers, polling cadence, and live USB serial/HID interactions actually feel responsive and reliable on a real compositor and physical Dabao (`1d50:6197`).

**Decision (Baseline-First Pivot):** Pause implementation of new Phase 2 feature surface area (`baosk-rune-largeblobs-attest` and `baosk-rune-live-scope-tray`) until **Priority 0 — Baseline Interactivity & Live Wayland/USB HIL (`baosk-rune-hil-wayland`)** is root-caused, repaired, and verified interactively on the real desktop session and USB hardware. All Phase 2 reconnaissance is captured here verbatim so zero design work is lost when execution resumes.

### Recorded Architectural Decisions

1. **Split `LargeBlobs` (`0x0C`) and `Vendor 0x41` into two separate micro-apps**:
   - **`baosk-app-blobs`** (`desktop/microapps/src/blobs.rs`): everyday credential-linked encrypted storage & inspection (`Donny` / Vault domain).
   - **`baosk-app-attest`** (`desktop/microapps/src/attest.rs`): high-stakes, irreversible lock-once factory/admin attestation provisioning wizard (`Walter` / Hardware-Admin domain).
   - Expands `MicroAppKind` to **8** standalone binaries (`baosk-micro <slug>` + `baosk-app-{presence,captouch,info,creds,blobs,attest,flows,wire}`) and expands **`baosk-workbench` to 9 tabs** (`1 · Overview` through `9 · Wire Inspector`), preserving single-key `1..9` / `Ctrl+1..9` navigation.
   - In **`baosk-omni`**, expose compact status cards for both (`blobs::view_card` with shard meter + quick `Read 0x0C`; `attest::view_card` strictly **read-only** with `SELF` / `BATCH LOCKED` / red `DEV-UNLOCK` badge and **no one-click `0x41` write trigger**).
2. **Protect live USB hardware during automated test-flows**:
   - Flow 8 (`VendorAttestProvision`) MUST NEVER fire destructive lock-once `0x41` writes against live USB hardware from `"Run All Flows"`. Live USB executes a read-only `0x40` capability/AAGUID audit; full lock-once + `CTAP2_RESET` + reboot + `x5c` signature verification executes against an isolated scratch `SimulatedDabao`.

### High-Signal Bugs & API Traps Caught Before Coding

| Category | Exact Finding | Location |
| --- | --- | --- |
| **Protocol bug** | `get_info()` reads `max_large_blob_array` from CBOR key `0x0C` (`forcePINChange`, bool) instead of `0x0B` (`maxSerializedLargeBlobArray`, uint), so LargeBlobs capacity always shows `None`. | [`desktop/client/src/ctap.rs#L1015`](/desktop/client/src/ctap.rs#L1015) |
| **Secret leak hazard** | `ctaphid_roundtrip` logs the first 28 raw CBOR payload bytes into `WireFrameLog`; for `Vendor 0x41`, `PRIVATE_KEY` (CBOR key `2`) starts around byte `~21`, leaking private key material into the Wire Inspector unless explicitly redacted. | [`desktop/client/src/ctap.rs#L716-L721`](/desktop/client/src/ctap.rs#L716-L721) |
| **Hardware key format mismatch** | `RemoteCrypto` (`DelegatedEcdsaSecretKey::import`) only accepts `60 B` vault-wrapped ES256 handles, whereas `SimulatedDabao` (`SoftwareCrypto`) only accepts `32 B` raw P-256 scalars. Sending a 32 B raw scalar to live Dabao passes `0x41` validation but fails `MakeCredential` with `0xF2`. | [`crates/baosk-crypto/src/opensk_impl.rs#L434-L445`](/crates/baosk-crypto/src/opensk_impl.rs#L434-L445), [`crates/baosk-vendor/src/provisioning.rs#L199-L208`](/crates/baosk-vendor/src/provisioning.rs#L199-L208) |
| **Encrypted cert ceiling** | `baosk-vendor` allows up to `MAX_ATTESTATION_CERT_LEN = 1023 B`, but `EncryptedPersist` deducts 28 B ChaCha20-Poly1305 overhead and rejects `996..=1023 B` with `0xF2`. Client must enforce `<= 995 B`. | [`crates/baosk-store/src/crypto.rs#L51-L62`](/crates/baosk-store/src/crypto.rs#L51-L62) |
| **Legacy `0x41` fallthrough** | When firmware lacks `vendor-provisioning`, command `0x41` falls through to OpenSK's legacy CTAP 2.1-PRE `credentialManagement` alias. Client must pre-check `CAP_VENDOR_PROVISIONING` from `0x40`. | [`crates/baosk-env/tests/vendor_commands.rs#L385-L389`](/crates/baosk-env/tests/vendor_commands.rs#L385-L389) |
| **Rune `Tray` API & feature** | `App::tray` does **not** exist in Rune (must use standalone RAII `rune::Tray::new`), and `desktop/Cargo.toml` omits `rune`'s `"dbus"` feature, causing `Tray::new` to compile cleanly but unconditionally return `Err(TrayError::Unsupported)` on Linux. | [`desktop/Cargo.toml#L34-L43`](/desktop/Cargo.toml#L34-L43), [tray/handle.rs](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/tray/handle.rs#L10-L16) |
| **Rune `Live<T>` constraint** | `LiveValue` is sealed (`f32`, `[f32; 2]`, `[f32; 4]`, `Color` only) and `LiveShape` lacks `[w, h]`/scale awareness. High-FPS `captouch.rs` must use `LiveRev` + `canvas_with_live` + `Arc<Mutex<CaptouchRing>>`, and `poll` must return `false` on `CapSample`-only ticks. | [live.rs](file:///home/rektide/archive/anomalyco/rune/crates/rune-core/src/live.rs#L175-L390), [handles.rs](file:///home/rektide/archive/anomalyco/rune/crates/rune-core/src/live/handles.rs#L129-L172) |
| **Visual / layout regressions** | Non-integer `4.75×` raster scaling (`152.0` vs `160.0`), clipped `baosk-wink` glow shadow, horizontal bento clipping below `1114 px` (`min_size = 960`), unconfirmed single-click passkey delete, and plaintext `"123456"` PIN defaults. | Section 2 below |

---

## 2. UI/UX & Screenshot Audit + Polish Backlog

Grounded in direct visual inspection of all 6 Phase 1 headless PNG snapshots (`wink-on.png`, `wink-raster.png`, `omni.png`, `workbench-overview.png`, `workbench-flows.png`, `micro-captouch.png`) paired with the UI sources in `desktop/{assets,wink,microapps,omni,workbench,client}`.

### 2.1 Visual & Layout Findings (By Binary)

#### `baosk-wink` (`wink-on.png`, `wink-raster.png`)
- **Non-integer raster scaling causes uneven pixel widths (`wink-raster.png`)**: [`desktop/wink/src/lib.rs#L294-L296`](/desktop/wink/src/lib.rs#L294-L296) comments `160 pt (exact 5x multiple for 32x32 raster)` but passes `152.0` (`152 / 32 = 4.75`), making pixel rows/columns visibly jitter between 4 px and 5 px along the cyan border, shades, and fingers—violating the integer-scale contract in [`desktop/assets/src/lib.rs#L9-L12`](/desktop/assets/src/lib.rs#L9-L12). Fix with `160.0` (`5×`) or `128.0` (`4×`).
- **Center portrait breaks out of the circular halo (`wink-on.png`, `wink-raster.png`)**: `dude-halo` ([`desktop/wink/src/lib.rs#L383-L390`](/desktop/wink/src/lib.rs#L383-L390)) is a `168×168` circle (`radius(84.0)`) without `.clip_rounded(84.0)`. In `wink-raster.png`, all four corners of the `152×152` cyan-outlined sprite slice across the amber ring; in `wink-on.png`, the lower sleeve spills past the ring. Clip the halo or size the portrait inside the inscribed safe area (`128×128` for `4×` raster).
- **Corner overlays collide with main art and halo**:
  - Top-left `sun_spark` (`38×38`, `pin(12, 12)` at [`desktop/wink/src/lib.rs#L318-L331`](/desktop/wink/src/lib.rs#L318-L331)) tangentially overlaps the top-left halo border.
  - Bottom-right `corner_pip` (`54×54`, `pin(.., 10, 10)` at [`desktop/wink/src/lib.rs#L303-L311`](/desktop/wink/src/lib.rs#L303-L311)) covers the Dude's hand/White Russian glass in `wink-on.png`, crowds `dot-3`, and presses its `48×48` square cyan pixel border tightly into the `radius(14.0)` red corner arc.
- **Outer glow shadow clips at overlay surface edge**: `WINK_OVERLAY_SIZE` is `(236.0, 236.0)` ([`desktop/wink/src/lib.rs#L30`](/desktop/wink/src/lib.rs#L30)), while `wink-card` is `212×212` scaled `1.02` (`216.2 pt`) with `.shadow(10.0, 32.0, ...)` ([`desktop/wink/src/lib.rs#L365-L380`](/desktop/wink/src/lib.rs#L365-L380)), leaving ~10 pt margin and visibly truncating the amber glow at the image border. Enlarge the surface to `~260×260` or tighten shadow blur/offset.

#### `baosk-omni` (`omni.png`)
- **Misleading orange `CANCELLED` badge after `6/6 PASSED`**: In `omni.png`, `workbench-overview.png`, and `workbench-flows.png`, `run_all_flows()` ends with Flow 6 (`PB12 Touch & Cancel`), leaving `snap.led = VirtualLedState::Cancelled` ([`desktop/client/src/lib.rs#L299-L302`](/desktop/client/src/lib.rs#L299-L302)). Both the top header pill and Presence card show alarming orange `CANCELLED` next to `Completed all 6 test-flows: 6/6 PASSED`.
- **Presence `led-state-pill` stretches full width & hardcodes `Tone::Amber`**: Parent `col().shrink()` ([`desktop/microapps/src/presence.rs#L69-L72`](/desktop/microapps/src/presence.rs#L69-L72)) lacks `.items_start()`, stretching the badge into a full-width bar; both [`presence.rs#L72`](/desktop/microapps/src/presence.rs#L72) and [`presence.rs#L182`](/desktop/microapps/src/presence.rs#L182) hardcode `Tone::Amber` instead of mapping `snap.led` semantically (`Green` / `Teal` / `Amber` / `Danger`).
- **Raw `Blink: 0×` encoding in card**: [`desktop/microapps/src/presence.rs#L74-L76`](/desktop/microapps/src/presence.rs#L74-L76) prints `Blink: 0× (200ms / 300ms)` when `blink.count == 0` (continuous) without the `(0=cont)` hint. Render `"Continuous"` when `count == 0`.
- **Duplicate controls & orphan button wrap**:
  - Art cut toggle appears twice with inconsistent naming: `Art: Smooth SVG` in `QUICK OPS` ([`desktop/omni/src/lib.rs#L89-L97`](/desktop/omni/src/lib.rs#L89-L97)) and `Cut: Vector` inside the Presence card ([`presence.rs#L104-L109`](/desktop/microapps/src/presence.rs#L104-L109)), pushing `Cycle Blink Preset` onto an orphan second row ([`presence.rs#L110-L112`](/desktop/microapps/src/presence.rs#L110-L112)).
  - `Wink`, `Run 6 Flows`, `Sample PB12`, and `Tuning Stream` are duplicated between the top bar / `QUICK OPS` ribbon and individual cards.
- **Passkey Vault badge vs. visible list mismatch**: `card-creds` reports `4 stored` / `4 RKs`, but [`desktop/microapps/src/creds.rs#L30`](/desktop/microapps/src/creds.rs#L30) silently truncates via `.take(3)` with no `+1 more` indicator.
- **CTAP2 card badge clutter & alarming meter color**: [`desktop/microapps/src/info.rs#L35-L44`](/desktop/microapps/src/info.rs#L35-L44) mixes protocol versions (`FIDO_2_0`, `FIDO_2_1`) and COSE algorithms (`ES256`, `ES384`, `EdDSA`) in one flat row, stranding `EdDSA (Ed25519 / -8)` on row 2; `card-rk-meter` ([`info.rs#L56`](/desktop/microapps/src/info.rs#L56), [`info.rs#L248`](/desktop/microapps/src/info.rs#L248)) uses bright red-orange `wink_vermilion` even at `4/32` (12.5%).
- **Wire card truncates hex & drops channel identity**: [`desktop/microapps/src/wire.rs#L60`](/desktop/microapps/src/wire.rs#L60) concatenates raw Rust `Debug` output (`CapSample { pin: 12, raw: 55, ... }`, [`desktop/client/src/lib.rs#L257`](/desktop/client/src/lib.rs#L257)) with `[raw_hex]`, truncating `touched` and the hex suffix; unlike `view_full`, `view_card` ([`wire.rs#L51-L58`](/desktop/microapps/src/wire.rs#L51-L58)) omits the channel badge (`Postcard` vs `CTAPHID`).
- **Bento column imbalance & horizontal overflow below `1114 px`**: Left/middle columns leave ~30% blank vertical void while the right column runs lower. More critically, [`desktop/omni/src/lib.rs#L106`](/desktop/omni/src/lib.rs#L106), [`L118`](/desktop/omni/src/lib.rs#L118), and [`L130`](/desktop/omni/src/lib.rs#L130) set column `min_w` totals `340 + 350 + 380 + 44 = 1114 px` on a non-wrapping `row()` ([`L157-L166`](/desktop/omni/src/lib.rs#L157-L166)), while `min_size` is `(960.0, 640.0)` ([`L235`](/desktop/omni/src/lib.rs#L235))—clipping the right column off-screen when narrowed.

#### `baosk-workbench` (`workbench-overview.png`, `workbench-flows.png`)
- **KPI strip orphan wrap & 3× duplicated wire count**: [`desktop/workbench/src/lib.rs#L252-L279`](/desktop/workbench/src/lib.rs#L252-L279) wraps 6 `kv_pill`s as 5+1, stranding `Wire Frames 240 pkts` on row 2 even though `240` is already in the Wire card subtitle and bottom-left footer ([`L341`](/desktop/workbench/src/lib.rs#L341)).
- **Crew cards ignore `Portraits: Smooth SVG` toggle & have ragged heights**: [`desktop/workbench/src/lib.rs#L167-L193`](/desktop/workbench/src/lib.rs#L167-L193) hardcodes `CutStyle::League` and `CutStyle::Raster`, ignoring `s.shell.cut_style`. `items_start()` on [`L285`](/desktop/workbench/src/lib.rs#L285) and [`L315`](/desktop/workbench/src/lib.rs#L315) produces mismatched bottom edges across crew and summary cards, and `Run All 6 Test-Flows` crowds the footer bar.
- **Fixed-height nested scroll boxes create dead space**: In [`desktop/microapps/src/flows.rs#L256-L261`](/desktop/microapps/src/flows.rs#L256-L261), `detail_panel` puts step rows in a fixed `.h(300.0)` scroll box while the 6 left flow cards force the outer row to `~530 px`, creating `~220 px` of dead void and nested scrolling inside [`workbench/src/lib.rs#L387`](/desktop/workbench/src/lib.rs#L387). The same pattern repeats in [`creds.rs#L387`](/desktop/microapps/src/creds.rs#L387) (`h(260.0)`) and [`wire.rs#L231`](/desktop/microapps/src/wire.rs#L231) (`h(380.0)`).
- **Flow timing inconsistency**: [`flows.rs#L30`](/desktop/microapps/src/flows.rs#L30) formats `{:.0}ms` (`PASS 1ms`) while [`flows.rs#L126`](/desktop/microapps/src/flows.rs#L126) formats `{:.1}ms` (`PASS 0.7ms`, `PASS 0.0ms`). Use `<0.1ms` or `{:.2}ms` so fast steps do not read as unexecuted.

#### Standalone Micro-Apps (`micro-captouch.png`) & Shared Typography
- **Window title truncates at default micro-app width**: At `Captouch`'s default `(860.0, 520.0)` ([`desktop/microapps/src/lib.rs#L94`](/desktop/microapps/src/lib.rs#L94)), `top_command_bar` ([`L356-L410`](/desktop/microapps/src/lib.rs#L356-L410)) packs ~530 px of right-side controls, clipping the title to `le-baoski · PB12 Captouch Oscill...`; at `min_size` `(640.0, 420.0)` ([`L493`](/desktop/microapps/src/lib.rs#L493)), title and status banner collapse.
- **Unrelated startup banner in standalone micro-app**: Header subtitle shows `ClientPIN v2 set successfully` inside `baosk-app-captouch` because `deterministic_demo()` ([`desktop/client/src/lib.rs#L195`](/desktop/client/src/lib.rs#L195)) runs PIN setup last.
- **Oscilloscope & delta meter lack scales, labels, and threshold ticks**:
  - `build_captouch_scope` ([`desktop/microapps/src/captouch.rs#L33-L79`](/desktop/microapps/src/captouch.rs#L33-L79)) has no Y-axis ticks, gridlines, sample-rate label, or live endpoint dot (in `omni.png`, the final return to baseline is obscured by the right border).
  - `meter_bar` ([`captouch.rs#L122-L127`](/desktop/microapps/src/captouch.rs#L122-L127), [`L231-L236`](/desktop/microapps/src/captouch.rs#L231-L236)) lacks a label and threshold tick mark; idle `Δ=+1` reads as an unexplained empty trough.
  - `level=tuning/tuning` / `Runtime verbosity tuning/tuning` ([`captouch.rs#L169`](/desktop/microapps/src/captouch.rs#L169), [`L275`](/desktop/microapps/src/captouch.rs#L275)) is cryptic; prefer `tuning (max: tuning)`.
- **Literal Markdown backticks & Rust `Debug` leaks in UI text**:
  - Backticks render verbatim in [`captouch.rs#L238`](/desktop/microapps/src/captouch.rs#L238), [`workbench/src/lib.rs#L350`](/desktop/workbench/src/lib.rs#L350), [`presence.rs#L310`](/desktop/microapps/src/presence.rs#L310), and [`info.rs#L140`](/desktop/microapps/src/info.rs#L140), [`L151`](/desktop/microapps/src/info.rs#L151), [`L185`](/desktop/microapps/src/info.rs#L185), [`L250`](/desktop/microapps/src/info.rs#L250), [`L254`](/desktop/microapps/src/info.rs#L254).
  - [`creds.rs#L397`](/desktop/microapps/src/creds.rs#L397) renders `PIN retries={:?}` → `PIN retries=Some(8)` / `None`.
- **`MONO_CAPTION` exported but unused everywhere**: [`desktop/assets/src/lib.rs#L24`](/desktop/assets/src/lib.rs#L24) re-exports `MONO_CAPTION`, yet AAGUIDs ([`info.rs#L50`](/desktop/microapps/src/info.rs#L50)), credential IDs ([`creds.rs#L59`](/desktop/microapps/src/creds.rs#L59), [`L303`](/desktop/microapps/src/creds.rs#L303)), hex wire frames ([`wire.rs#L60`](/desktop/microapps/src/wire.rs#L60), [`L177`](/desktop/microapps/src/wire.rs#L177)), and live `PB12` counters ([`captouch.rs#L134`](/desktop/microapps/src/captouch.rs#L134)) all use proportional `CAPTION`, causing ragged hex columns and horizontal jitter during polling.

### 2.2 Interaction, Safety & UX Gaps

1. **Missing safety confirmations on destructive / hardware-mutating operations**:
   - **Passkey delete ([`creds.rs#L87-L103`](/desktop/microapps/src/creds.rs#L87-L103), [`L357-L373`](/desktop/microapps/src/creds.rs#L357-L373))**: Single-click `×` / `Delete` immediately deletes the credential with zero confirmation—permanent loss on live USB hardware.
   - **Plaintext default PIN `"123456"` & `Ensure PIN 123456` ([`microapps/src/lib.rs#L168-L169`](/desktop/microapps/src/lib.rs#L168-L169), [`creds.rs#L119-L128`](/desktop/microapps/src/creds.rs#L119-L128))**: Pre-filled in cleartext (no masking/visibility toggle) even in `TargetMode::Auto`; clicking `Ensure PIN 123456` on live hardware can set a weak PIN or burn retries.
   - **`Toggle alwaysUv (0x0D)` ([`creds.rs#L189-L198`](/desktop/microapps/src/creds.rs#L189-L198))**: Mutates authenticator-wide UV policy without showing the current `alwaysUv` boolean state on the button.
   - **`Clear Log` ([`wire.rs#L100`](/desktop/microapps/src/wire.rs#L100), [`L219`](/desktop/microapps/src/wire.rs#L219))**: Wipes buffered frames immediately with no undo (and uses `Tone::Neutral` in `view_card` vs `Tone::Danger` in `view_full`).
2. **Weak live-hardware vs. simulated-Dabao distinction**:
   - `SIM-DABAO (Postcard+COBS)` uses cool positive `Tone::Teal` ([`microapps/src/lib.rs#L392`](/desktop/microapps/src/lib.rs#L392)), visually indistinguishable from a live USB session.
   - `TargetMode` only toggles `Auto` ↔ `Sim Dabao` ([`microapps/src/lib.rs#L200-L211`](/desktop/microapps/src/lib.rs#L200-L211))—no **Rescan / Reconnect USB** button and no `"usb"`-only mode (despite [`prefs.rs#L19`](/desktop/client/src/prefs.rs#L19) documenting `"usb"`).
   - Sim-only controls (`Hold Simulated PB12 + GND Touch`, `Cycle RRAM Reboot`, `Ensure PIN 123456`) stay visible and active on live USB hardware, where they silently no-op or mutate only the background simulator ([`desktop/client/src/lib.rs#L389-L396`](/desktop/client/src/lib.rs#L389-L396), [`L658`](/desktop/client/src/lib.rs#L658)).
   - `Hold Simulated PB12 + GND Touch` ([`captouch.rs#L259`](/desktop/microapps/src/captouch.rs#L259)) is a click-toggle latch, not press-and-hold.
   - `UiPrefs::sim_auto_touch` ([`prefs.rs#L32`](/desktop/client/src/prefs.rs#L32)) has no UI toggle, preventing interactive manual PB12 touch-gating tests on the simulator.
3. **Keyboard navigation & shortcut gaps**:
   - Standalone micro-apps ([`microapps/src/lib.rs#L490-L505`](/desktop/microapps/src/lib.rs#L490-L505)) attach no `.on_key_capture(...)` at all—no `Ctrl+Q`, `Ctrl+R`, or `Esc`.
   - `Ctrl+W` (standard desktop close window/tab) is bound to trigger Wink ([`omni/src/lib.rs#L172`](/desktop/omni/src/lib.rs#L172), [`workbench/src/lib.rs#L403`](/desktop/workbench/src/lib.rs#L403)), and Omni exposes no shortcut legend.
   - Left flow list cards ([`flows.rs#L133-L143`](/desktop/microapps/src/flows.rs#L133-L143)) handle `.on_press` without `.focusable(true)`, `.role(...)`, or `.hover(...)`, giving zero hover feedback and blocking keyboard navigation.
   - No `Enter` submit or focus ring on `text_field` ([`widgets.rs#L181-L211`](/desktop/microapps/src/widgets.rs#L181-L211)).
4. **Missing copy, export & inspect affordances**:
   - No one-click copy for AAGUID ([`info.rs#L50`](/desktop/microapps/src/info.rs#L50), [`L198`](/desktop/microapps/src/info.rs#L198)), full `0x42` RawSign signature ([`info.rs#L173-L183`](/desktop/microapps/src/info.rs#L173-L183), truncated to 48 chars & unselectable), PRF `hmac-secret` output ([`creds.rs#L348-L351`](/desktop/microapps/src/creds.rs#L348-L351), flashed truncated in status banner and lost), or credential IDs.
   - Wire Inspector ([`wire.rs`](/desktop/microapps/src/wire.rs)) lacks Pause/Freeze, search, TX/RX direction filter, JSONL/hex export, and caps rendered rows at 80 of 240 ([`wire.rs#L129`](/desktop/microapps/src/wire.rs#L129)).
5. **Status & error feedback gaps**:
   - `last_status_banner` ([`microapps/src/lib.rs#L372`](/desktop/microapps/src/lib.rs#L372)) renders all severities in uniform `p.text_secondary` and is clobbered by background `CapSample` / `Pong` events.
   - `run_quick_raw_sign` ([`microapps/src/lib.rs#L292-L323`](/desktop/microapps/src/lib.rs#L292-L323)) enrolls a brand-new throwaway credential on every click (burning `1/32` RRAM slots each time) instead of signing with a selected vault key or choosing ES256 vs ES384 (dead `RawSignAlgorithm::Es256` at [`info.rs#L281`](/desktop/microapps/src/info.rs#L281)).
   - `presence::view_full` ([`presence.rs#L167`](/desktop/microapps/src/presence.rs#L167)) hardcodes the companion portrait to `CutStyle::Raster`, producing duplicate pixel Dudes when `cut_style == CutStyle::Raster`.
   - `enroll-alg-toggle` ([`creds.rs#L223-L240`](/desktop/microapps/src/creds.rs#L223-L240)) only toggles ES256/ES384 despite `GetInfo` advertising `EdDSA (Ed25519 / -8)`.
   - `UiPrefs` loads `omni_size` / `workbench_size` ([`prefs.rs#L28-L30`](/desktop/client/src/prefs.rs#L28-L30)) on startup but never persists window resizes.

### 2.3 Polish Backlog & High-Leverage Capability Ideas

#### Quick Visual & UX Wins (Priority 1)
1. **Pixel-perfect `baosk-wink` composition pass**: Snap `dude-primary` to `128.0` (`4×`) or `160.0` (`5×`) inside a clipped halo (or enlarge surface to `260×260` so the `32 pt` glow never clips), pull `sun_spark` and `corner_pip` clear of the halo arc, and enlarge `corner_pip` frame to `58×58` (`radius(12.0)`).
2. **Semantic status language & live-vs-sim banner**: Distinguish `SIMULATED` (amber/violet) from `USB LIVE` (green) + add **Rescan USB**; hide/disable or clearly tag sim-only controls on live USB; severity-color `last_status_banner`; map `led-state-pill` to semantic `Tone` (and don't leave an alarming orange `CANCELLED` badge after Flow 6 succeeds); switch hex/AAGUID/cred ID/PB12 readouts to `type_::MONO_CAPTION`; strip literal Markdown backticks; fix `PIN retries={:?}` and `Blink: 0×` → `Continuous`.
3. **Header & layout de-crowding**: Trim standalone `top_command_bar` to fit `640 px` (drop `Run 6 Flows` from non-Flow micro-apps, compact backend badge); remove duplicate `Cut` button from Omni Presence card; make `omni-bento-grid` responsive (`2` columns below `1120 px`) so `min_size (960, 640)` never clips; add `+N more` on `card-creds`; drop redundant KPI `Wire Frames` pill in Workbench Overview, honor `cut_style` in crew cards, equalize card heights, and replace fixed `h(260/300/380)` nested scroll regions with flex-growing panels.
4. **Inline two-step safety guardrails**: Two-click inline `Delete` → `Confirm?` / `Cancel` for passkeys; mask PIN fields by default with a `Show` toggle and leave PIN empty on live USB; display live `alwaysUv: ON/OFF` on the toggle button.

#### High-Leverage Capabilities (Priorities 1–3)
5. **Interactive PB12 Scope + Live Calibration Helper**: Y-axis numeric gridlines, live endpoint dot, peak-hold marker, threshold tick on delta meter, **Touch Margin** readout (`peak Δ / threshold`), and a `sim_auto_touch` toggle for manual PB12 touch-gating tests.
6. **Wire Inspector Power Tools**: Pause/Resume capture, text/opcode search, TX/RX direction filter, compact single-line human-readable event formatting with expandable COBS/CBOR breakdown, and Copy / Export JSONL.
7. **Full PRF & Vendor `0x42` RawSign Playground**: Sign using an existing vault credential (with ES256/ES384 selector) instead of burning RRAM slots, custom 1-salt / 2-salt WebAuthn PRF inputs with persistent copyable output card, plus `EdDSA (Ed25519)` and `credBlob` in enrollment.
8. **Unified Keyboard & Cross-App Launch Bridge**: Consistent shortcuts across all standalone micro-apps (`Ctrl+Q` quit, `Ctrl+R` refresh/run, `Alt+W` wink instead of `Ctrl+W`, `Ctrl+Shift+C` toggle art cut), `baosk-wink` daemon/mux liveness indicator in Presence, and Omni card pop-out buttons launching standalone `baosk-micro <slug>` windows.

---

## 3. `baosk-rune-largeblobs-attest` Protocol & Architecture Spec

Grounded in [`crates/baosk-vendor/`](/crates/baosk-vendor/src/lib.rs), [`crates/baosk-env/`](/crates/baosk-env/src/lib.rs), [`crates/baosk-store/`](/crates/baosk-store/src/crypto.rs), [`crates/baosk-crypto/`](/crates/baosk-crypto/src/opensk_impl.rs), [`desktop/client/`](/desktop/client/src/ctap.rs), and upstream `google/OpenSK` (`7d8894978439727363d0aa0399b06e8b26f4dfaa`).

### 3.1 Immediate Pre-Existing Bug & Missing Constants (`desktop/client/src/ctap.rs`)

1. **Bug ([`desktop/client/src/ctap.rs#L1015`](/desktop/client/src/ctap.rs#L1015))**: `get_info()` parses `max_large_blob_array` from CBOR key **`0x0C`** (`forcePINChange`, bool) instead of **`0x0B`** (`maxSerializedLargeBlobArray`, unsigned). Confirmed against OpenSK `response.rs:210` and [`crates/baosk-env/src/lib.rs#L574`](/crates/baosk-env/src/lib.rs#L574) (`cbor_int!(0x0B)`).
   - Fix: `0x0B => info.max_large_blob_array = v.extract_unsigned(),` (and optionally `0x0C => info.force_pin_change = v.extract_bool(),`).
2. **Missing constants & status name ([`ctap.rs#L57-L79`](/desktop/client/src/ctap.rs#L57-L79), [`L518-L568`](/desktop/client/src/ctap.rs#L518-L568))**:
   - `pub const CTAP2_LARGE_BLOBS: u8 = 0x0C;`
   - `pub const VENDOR_PROVISION_ATTESTATION: u8 = baosk_vendor::VENDOR_CMD_PROVISION_ATTESTATION;` (`0x41`)
   - `pub const PERM_LBW: u64 = 0x10;` (LargeBlobWrite permission bit)
   - `0x3D => Some("CTAP2_ERR_INTEGRITY_FAILURE"),` in `ctap_status_name()`

### 3.2 CTAP 2.1 `authenticatorLargeBlobs` (`0x0C`) + `largeBlobKey`

#### Wire Format & Fragmentation
Command byte: `0x0C` inside `CTAPHID_CBOR` (`0x10`).

| Request Key | Name | Type | Rules |
| --- | --- | --- | --- |
| `0x01` | `get` | `uint` (`usize`) | Max bytes to read (`<= max_msg_size - 64`). Mutually exclusive with `set` (`0x02`); must NOT combine with `0x04`, `0x05`, or `0x06`. |
| `0x02` | `set` | `bstr` | Fragment bytes to write (`len <= max_msg_size - 64`). Mutually exclusive with `get` (`0x01`). |
| `0x03` | `offset` | `uint` (`usize`) | **Always required.** Byte offset into serialized array (`0` on first fragment). |
| `0x04` | `length` | `uint` (`usize`) | Total serialized array length (`> 16` and `<= maxSerializedLargeBlobArray`). **Required iff `set` is present AND `offset == 0`**; omit when `offset > 0` or on `get`. |
| `0x05` | `pinUvAuthParam` | `bstr` | Required on `set` whenever PIN/UV is configured or `alwaysUv == true`; omit otherwise. |
| `0x06` | `pinUvAuthProtocol` | `uint` | `2` (`PIN_PROTOCOL_V2`) whenever `0x05` is present. |

- **Response CBOR map**: `get` returns `{ 0x01 => config (bstr) }`; `set` returns empty body (`None`) with `CTAP2_OK` (`0x00`).
- **Fragment sizing**: OpenSK enforces `max_fragment_size = max_msg_size - 64` (`1,984 B` on Dabao). Client derives `chunk_size = info.max_msg_size.unwrap_or(1024).saturating_sub(64).clamp(64, 1024)`.
- **Chunked `get`**: Loop from `offset = 0`, requesting `get = chunk_size`, advancing `offset += piece.len()`, stopping when `piece.len() < chunk_size`.
- **Chunked `set`**: Acquire one `pinUvAuthToken` via `acquire_pin_token(pin, PERM_LBW, None, ...)` (`rp_id` MUST be `None`). For each fragment `frag = &serialized[offset..end]`, compute Protocol v2 MAC:
  ```text
  msg = [0xFF; 32] || [0x0C, 0x00] || (offset as u32).to_le_bytes() || SHA-256(frag)
  pin_uv_auth_param = HMAC-SHA-256(lbw_token, msg)
  ```
- **Atomicity & SHA-256 tail**: OpenSK buffers chunks in RAM (`LargeBlobState`, enforcing strict sequence `offset == expected_next_offset`, else `CTAP1_ERR_INVALID_SEQ` `0x04`) and commits only on the final chunk after verifying the 16-byte SHA-256 tail (`serialized = cbor_array_bytes || LEFT(SHA-256(cbor_array_bytes), 16)`, min length `17 B`).
  - Empty array constant: `EMPTY_LARGE_BLOB_ARRAY = [0x80, 0x76, 0xBE, 0x8B, 0x52, 0x8D, 0x00, 0x75, 0xF7, 0xAA, 0xE9, 0x8D, 0x6F, 0xA5, 0x7A, 0x6D, 0x3C]`.
  - Client verifies `serialized.len() >= 17` and `SHA-256(&serialized[..n-16])[..16] == serialized[n-16..]` on every `get`, displaying tail validity explicitly.

#### Client-Side DEFLATE + AES-256-GCM (CTAP 2.1 §6.10.3)
Each element of the decoded CBOR array is a map:
- `1` (`ciphertext`, `bstr`): `AES-256-GCM(key = largeBlobKey[32], nonce = nonce[12], aad = b"blob" || (origSize as u64).to_le_bytes(), plaintext = raw_deflate(data))` (`ct || 16 B tag`).
- `2` (`nonce`, `bstr[12]`): fresh random 12-byte GCM nonce per write (**never reuse with the same `largeBlobKey`**).
- `3` (`origSize`, `uint`): uncompressed byte length.
- **Offline-cached crates**: `flate2 = { version = "1.1", default-features = false, features = ["rust_backend"] }` (raw RFC 1951 `DeflateEncoder`/`DeflateDecoder`, NOT zlib/gzip; already in `desktop/Cargo.lock` via `miniz_oxide 0.9`) and `aes-gcm = { version = "0.11", default-features = false, features = ["aes", "alloc", "zeroize"] }` (cached as `0.11.1`, shares `aes 0.9.4` / `aead 0.6` / `zeroize 1.9.2`).
- **Decompression bomb guard**: Bound `DeflateDecoder` via `.take(orig_size + 1)`, enforce `orig_size <= 65_536`, and require exact decompressed length `== orig_size`.

#### `largeBlobKey` Wiring & Dabao 4-Shard RRAM Budget
- **`MakeCredential` (`0x01`)**: Add `enable_large_blob_key: bool` (requires `resident_key == true`, else `CTAP2_ERR_INVALID_OPTION` `0x2C`). Request extension (`0x06`): `"largeBlobKey" => true`; parse response key **`0x05`** (`largeBlobKey: Option<[u8; 32]>`) and `x5c: Option<Vec<Vec<u8>>>`.
- **`GetAssertion` (`0x02`)**: Add `request_large_blob_key: bool`. Request extension (`0x04`): `"largeBlobKey" => true`; parse response key **`0x07`** (`largeBlobKey: Option<[u8; 32]>`).
- **`CredentialManagement` (`0x0A`)**: Parse response key **`0x0B`** (`largeBlobKey: bstr[32]`) into `StoredCredentialSummary { has_large_blob_key, large_blob_key }` so the UI shows which passkeys unlock LargeBlob entries.
- **Dabao RRAM budget ([`crates/baosk-store/src/crypto.rs#L53-L62`](/crates/baosk-store/src/crypto.rs#L53-L62), [`crates/baosk-env/src/customization.rs#L30-L45`](/crates/baosk-env/src/customization.rs#L30-L45))**:
  - `wasefire-store` slot cap = `1,023 B`; `EncryptedPersist` ChaCha20-Poly1305 overhead = `28 B` → **`995 B` max plaintext per shard** across OpenSK `LARGE_BLOB_SHARDS` keys `2000..2004` (4 shards).
  - `large-blobs-2k` = `2,048 B` (`3` shards: `995 + 995 + 58`, 5.2% of 44 KiB RRAM).
  - `large-blobs-4k` = **`3,980 B`** (`4 × 995 B`, exact 4-shard encrypted ceiling, 9.9% of 44 KiB RRAM).
  - `SimulatedDabao` already enables `baosk-env/large-blobs-4k` ([`desktop/Cargo.toml#L21`](/desktop/Cargo.toml#L21)) and handles `0x0C` + `largeBlobKey` end-to-end with zero new feature flags.

### 3.3 Vendor `0x41` (`VENDOR_CMD_PROVISION_ATTESTATION`)

Reuse `baosk_vendor::provisioning::{ProvisionAttestationRequest, request_keys, response_keys, MAX_ATTESTATION_CERT_LEN, VAULT_WRAPPED_ES256_KEY_LEN}` and `opensk::api::persist::AttestationId` directly in `baosk-client`.

| Request Key | Const | Type | Validation & Hardware Rules |
| --- | --- | --- | --- |
| `1` | `request_keys::AAGUID` | `bstr[16]` | Exact 16 B, non-zero (`CTAP1_ERR_INVALID_PARAMETER` `0x02`); validate RFC 4122 UUIDv4 via `baosk_env::customization::is_valid_rfc4122_v4_aaguid()`. |
| `2` | `request_keys::PRIVATE_KEY` | `bstr[32]` or `bstr[60]` | `32 B` raw P-256 scalar (`SoftwareCrypto` / sim) **OR** `60 B` AEAD-wrapped `VaultCrypto`/`RemoteCrypto` ES256 handle (`12 B nonce \|\| 32 B ct \|\| 16 B tag`). Else `CTAP1_ERR_INVALID_LENGTH` (`0x03`). |
| `3` | `request_keys::CERTIFICATE` | `bstr` | DER X.509 cert (`0x30` ASN.1 SEQUENCE; wizard also accepts PEM and strips/base64-decodes). **Client MUST enforce `<= 995 B`** (`EncryptedPersist` cap) — `996..=1023 B` fails with `0xF2`. |
| `4` | `request_keys::ATTESTATION_ID` | `uint` | `1` = `AttestationId::Batch`, `2` = `AttestationId::Enterprise`. |

- **Response CBOR map (`0x41`)**: `{ 1 => aaguid (bstr[16]), 2 => attestation_id (uint), 3 => locked (bool) }` (`locked == !cfg!(feature = "provisioning-dev-unlock")`).
- **Lock-once persistence**: Writes OpenSK persistent keys `1..=4` (`AAGUID=3`, `ATTESTATION_PRIVATE_KEY=1`, `ATTESTATION_CERTIFICATE=2`, `ATTESTATION_ID=4` last for crash safety). All `< NUM_PERSISTENT_KEYS (20)` and survive `CTAP2_RESET` (`0x07`) and cold reboot. Once key `1` or `2` exists, subsequent `0x41` calls fail immediately with `CTAP2_ERR_NOT_ALLOWED` (`0x30`) unless `provisioning-dev-unlock` is compiled in.
- **Detection via Vendor `0x40`**: Read `report.attestation_provisioned` (CBOR key `4`) and `report.capabilities` (key `2`):
  - `CAP_VENDOR_PROVISIONING` (`1 << 1`): `0x41` compiled in. **Mandatory gate** — never dispatch `0x41` if unset (prevents legacy CTAP 2.1-PRE `credentialManagement` fallthrough).
  - `CAP_PROVISIONING_DEV_UNLOCK` (`1 << 3`, `"dev-unlock"`): lock-once bypassed; highlight with `Tone::Danger` (also upgrade [`info.rs#L113`](/desktop/microapps/src/info.rs#L113) from `Tone::Amber` to `Tone::Danger`).
  - `CAP_BATCH_ATTESTATION` (`1 << 4`, `"batch-attestation"`): firmware's `use_batch_attestation() == true` (otherwise `MakeCredential` continues self-attesting even after keys `1..=4` are written).
- **Mandatory security rails**:
  1. **RemoteCrypto 60 B vs SoftwareCrypto 32 B mismatch guard**: Display explicit key-kind badge (`32 B Raw P-256 (SoftwareCrypto)` vs `60 B Vault Handle (Dabao RemoteCrypto)`) and loudly warn/block if sending a `32 B` raw scalar to live USB Dabao or a `60 B` handle to `SoftwareCrypto` sim.
  2. **Wire log redaction ([`desktop/client/src/ctap.rs#L716-L721`](/desktop/client/src/ctap.rs#L716-L721))**: When `cmd == CTAPHID_CBOR && payload.first() == Some(&VENDOR_PROVISION_ATTESTATION)`, log summary `"CTAPHID cmd=0x90 Vendor 0x41 ProvisionAttestation [PRIVATE KEY REDACTED]"` and `raw_hex: "[redacted]"`.
  3. **Zeroize & never persist secrets**: Zeroize `private_key` wizard buffers after commit/cancel and `large_blob_key` arrays on drop/clear; never write `largeBlobKey`, PINs, or private keys to `state.toml`.

### 3.4 `baosk-client` API, Simulator Hooks, Flows 7–8 & Split Micro-App UX

- **New `desktop/client/src/large_blobs.rs`**: `EMPTY_LARGE_BLOB_ARRAY`, `LargeBlobEntryRaw`, `LargeBlobEntryDecoded`, `LargeBlobArraySnapshot`, `verify_and_parse_large_blob_array`, `serialize_large_blob_array`, `encrypt_large_blob_entry`, `decrypt_large_blob_entry`.
- **New `CtapEngine` / `SimulatedDabao` APIs (`ctap.rs`)**:
  - `large_blobs_get_raw`, `large_blobs_set_raw`, `vendor_provision_attestation`, `generate_dev_p256_attestation_bundle(aaguid, cn)` (generates P-256 key + ~350–450 B DER X.509v3 cert using already-locked `p256` + `der`).
  - Simulator hooks: `batch_attestation: bool` (preserved across `reboot_preserving_rram`) + `set_batch_attestation(bool)` and `factory_wipe_sim_rram()` (resets simulated `MemSlotBackend` to test lock-once provisioning without restarting the app).
- **New `BaoskSession` APIs (`lib.rs`)**: `read_large_blobs`, `write_large_blob_entry`, `clear_large_blobs`, `provision_attestation`, `attestation_status`, plus `DeviceSnapshot` fields `large_blob_snapshot`, in-memory `known_large_blob_keys`, and `last_provision_result`.
- **Flows 7 & 8 (`desktop/client/src/flows.rs`, 8 flows total)**:
  - **Flow 7 — `LargeBlobsCtap21` (`"large-blobs"`)**: Verify `GetInfo` advertises `largeBlobs`, `"largeBlobKey"`, and `maxSerializedLargeBlobArray`; ensure PIN; `MakeCredential(ES384, rk=true, largeBlobKey=true)`; `0x0C get` + tail check; negative corrupted-tail write rejected with `CTAP2_ERR_INTEGRITY_FAILURE` (`0x3D`); DEFLATE + AES-256-GCM encrypt `~1.4 KiB` payload spanning 2+ `995 B` shards → chunked `0x0C set` (`PERM_LBW`) → sim RRAM reboot → `GetAssertion(largeBlobKey=true)` → `0x0C get` + decrypt + inflate exact match.
  - **Flow 8 — `VendorAttestProvision` (`"vendor-attest"`)**: On **Live USB**, read-only `0x40` audit only (`SKIPPED (live hardware protected — use Attestation Wizard)`). On **Simulated Dabao**, uses an isolated scratch `SimulatedDabao`: generate UUIDv4 + P-256 bundle (`<= 995 B`) → `0x41` (`Batch`, `locked == true`) → `CTAP2_RESET` (`0x07`) + RRAM cold reboot (proves keys `1..=4` survive) → second `0x41` rejected with `CTAP2_ERR_NOT_ALLOWED` (`0x30`) → enable `batch_attestation = true` → `MakeCredential` verifies `x5c[0] == cert_der` and packed attestation ECDSA signature.
- **Micro-App 7 (`baosk-app-blobs` / `blobs.rs`)**: 4-shard RRAM budget meter (`used / 3,980 B · N/4 shards · 995 B/shard AEAD cap`), `SHA-256 TAIL OK/BAD` badge, passkey `largeBlobKey` binding bar (`+ Enroll ES384 RK w/ largeBlobKey` + `GetAssertion Unlock`), entry inspector (`origSize`, compressed+GCM ratio, 12 B nonce, `LOCKED`/`DECRYPTED` preview), write panel with live pre-flight size estimator, and two-step `Reset Array (Empty 17 B)`.
- **Micro-App 8 (`baosk-app-attest` / `attest.rs`)**: Always-visible `0x40` status banner (`0x41 Supported`, `Provisioned/Locked`, `Batch Mode`, AAGUID, prominent red `DEV-UNLOCK` warning if `1 << 3` set, disabled with fallthrough warning if `!CAP_VENDOR_PROVISIONING`), plus a **3-Step Guided Wizard**:
  1. **Identity & Material**: `Batch`/`Enterprise` selector, AAGUID + `Generate RFC 4122 UUIDv4`, private key (hex/PEM with `32 B` vs `60 B` badge), cert (PEM/DER/path with `X / 995 B` meter + `0x30` ASN.1 check), and `Generate Self-Signed Dev P-256 Bundle (Sim/Test)`.
  2. **Safety Review & Typed Confirmation Gate**: Target warning (`USB HARDWARE` in red vs `Simulated Dabao` in teal), lock outcome, and mandatory typed confirmation (`"PROVISION"` or first 8 AAGUID hex chars) before arming `Commit 0x41 Provisioning`.
  3. **Result & Post-Provision Verification**: `0x41` response, refreshed `GetInfo` + `0x40` proof, and `Verify MakeCredential x5c`.
- **9-Tab `baosk-workbench` layout (`1..9` / `Ctrl+1..9`)**:
  `1 Overview` · `2 Presence` · `3 Captouch` · `4 Test-Flows` · `5 Passkeys & PIN` · `6 LargeBlobs 0x0C` · `7 Attest 0x41` · `8 CTAP & Vendor` · `9 Wire Inspector` (plus `"blobs"` and `"attest"` scenes in `WORKBENCH_SCENES`).

#### Open Design Questions (To Confirm Before Priority 2)
1. **Dabao hardware `32 B` raw attestation key import**: Keep firmware untouched in Priority 2 (surfacing the `32 B` vs `60 B` format distinction + warning in the wizard), or open a firmware follow-up ticket to add an explicit wrap-on-import path in `baosk-crypto-svc`?
2. **Cert/key file loading**: Since Rune has no native OS file-picker dialog, are hex/PEM paste + file-path `TextEdit` + `Generate Dev Bundle` sufficient?
3. **Demo fixture**: Should `deterministic_demo()` pre-populate 1 encrypted LargeBlob entry so `--snap` captures of `baosk-app-blobs`, `baosk-omni`, and `baosk-workbench` show a live decoded entry and non-zero shard meter?

---

## 4. `baosk-rune-live-scope-tray` Verified Rune API Blueprint

Every type, feature flag, and signature below was verified directly against `/home/rektide/archive/anomalyco/rune`.

### 4.1 Cargo Feature & Compatibility Wiring (`desktop/Cargo.toml`)

1. **Enable `rune`'s `"dbus"` feature**: [`desktop/Cargo.toml#L34-L43`](/desktop/Cargo.toml#L34-L43) sets `default-features = false` without `"dbus"`. Per [crates/rune/Cargo.toml](file:///home/rektide/archive/anomalyco/rune/crates/rune/Cargo.toml#L254-L262), Linux StatusNotifierItem requires `"dbus"` (`zbus 5.19`, `async-io`, `async-channel`, `async-executor`, `futures-lite`); without it, `Tray::new` compiles cleanly but returns `Err(TrayError::Unsupported)` at runtime. Keep `.single_instance_dbus(false)` on `baosk-wink`.
2. **Add lean `rune-kit` (`default-features = false`)**:
   ```toml
   rune-kit = { path = "../../../a/anomalyco/rune/crates/rune-kit", default-features = false }
   ```
   Disabling default features omits `["syntax", "studio"]` (80 `rune-highlights` lexers, `code-editor`, `node-graph`, `media-viewer`, `timeline`, `chart`) while retaining all needed `rune-kit-core` primitives (`Kit`, `PaletteSeed`, `PaletteFocus`, `KitTheme`, `KitCx`, `Table`, `TableColumn`, `TableState`, `TableStyle`, `TableRowNesting`, `Cell`, `SortDir`, `TabStrip`, `TabItem`, `TabOrientation`, `TabOverflow`, `TabItemStatus`, `SegmentedControl`, `FindBar`, `CopyButton`, `ScrollBar`, `Badge`, `Button`, `Tooltip`, `Popover`, `SplitView`, `MasterDetail`). Unifies cleanly with `desktop/Cargo.toml`'s `[patch.crates-io]` (`wgpu`, `wgpu-hal`, `naga`).
3. **API correction (`App::tray` does not exist)**: System tray is a standalone RAII handle **`rune::Tray`** constructed via `Tray::new(spec, on_event)` before `app.run()`.

### 4.2 Zero-Commit 60–120 Hz `PB12` Captouch Scope (`captouch.rs`)

- **Why `LiveRev` + `canvas_with_live` beats `LiveShape` and `LineChart`**:
  - `LiveValue` ([live.rs](file:///home/rektide/archive/anomalyco/rune/crates/rune-core/src/live.rs#L175-L390)) is sealed to `f32`, `[f32; 2]`, `[f32; 4]`, and `Color` (cannot hold `Vec<u32>`).
  - `LiveShape` (`canvas_live`) does not receive laid-out `[w, h]` or `scale`, so `Shape::view_box` stretches stroke widths anisotropically across `view_card` (66 pt) vs `view_full` (156 pt) and window resizes.
  - `rune_kit::LineChart` uses static `canvas(marks.view_box(100, 100))` and rebuilds elements per commit—**not** zero-commit.
  - **`LiveRev` + `canvas_with_live(&rev, |[w, h], scale, mut shape| -> Shape)`** ([handles.rs](file:///home/rektide/archive/anomalyco/rune/crates/rune-core/src/live/handles.rs#L129-L172), [paint.rs](file:///home/rektide/archive/anomalyco/rune/crates/rune/src/el/visuals/paint.rs#L232-L244)) receives exact `[w, h]` and `scale`, passes back a cleared, capacity-recycled `Shape` buffer, invalidates **only that leaf** (zero `view()` rebuild, zero Taffy layout), and draws opaque `Shape::stroke` directly in the uber-quad `KIND_SEGMENT` pass with zero triangulation overhead.
- **State bundle (`CaptouchLive`) on `UiShellState`**:
  - `ring: Arc<Mutex<CaptouchRing>>` (128–256 sample `VecDeque<u32>` + `pin`, `raw`, `baseline`, `delta`, `threshold`, `touched`)
  - `rev: rune::LiveRev` (call `rev.bump()` on each sample; never inside the draw closure)
  - `meter_frac: rune::Live<f32>` wired to **`El::live_w_frac(live.meter_frac.smooth(Spring::new(0.12, 0.0)))`** anchored at `.origin(0.0, 0.5)` (zero-commit replacement for `meter_bar`'s `.grow(...)`)
  - `meter_color: rune::Live<Color>` / `scope_border: rune::Live<Color>` wired to `El::live_fill` / `El::live_border`
  - `readout`, `raw_text`, `delta_text: rune::LiveText` wired to `El::live_text` with tabular numerals `.font(type_::CAPTION.features("'tnum' 1"))`
- **Zero-commit `poll` & 60–120 Hz pacing**:
  - Split `BaoskSession::poll_signal()` into `(structural_changed: bool, cap_updated: bool)`.
  - On `SignalEvent::CapSample`: update `CaptouchLive` (`ring`, `rev.bump()`, `Live<T>`, `LiveText`) and return `structural_changed = false` unless `touched` flipped or a non-throttled wire log entry was recorded.
  - Schedule display-rate ticks during active `SignalLevel::Tuning` via **`tx.wake_after(Duration::ZERO)`** (display-synced 60–120 Hz, pauses automatically when hidden).
  - Verify zero commits in unit tests via `rt.set_live_waker(...)`, pushing 60–120 samples, asserting `rt.live_pending() == true`, stepping `rt.frame(1.0 / 120.0)`, and confirming commit count is unchanged.

### 4.3 Lean `rune-kit` Upgrades (`wire.rs`, `workbench`, Shared Dark Lebowski `Kit`)

- **Shared `baosk_kit() -> rune_kit::Kit`**: Seed via `Kit::from_palette_focus(PaletteSeed { bg: p.bg_deep, fg: p.text, accent: p.wink_amber }, PaletteFocus::Custom(p.up_teal))` with `BaoskPalette::dark()` surface/border overrides, optionally mounted via `KitTheme::fixed(baosk_kit())` + `cx.with_kit(...)`.
- **Virtualized `Table` for 10,000+ wire frames ([`desktop/microapps/src/wire.rs`](/desktop/microapps/src/wire.rs))**:
  - Switch `BaoskSession::wire_logs` from `Vec` (`MAX_WIRE_LOGS = 240`, `O(N)` `drain`) to `VecDeque` with `MAX_WIRE_LOGS = 16_384` (or `32_768`) and `O(1)` `pop_front()`.
  - Maintain a dirty-tracked cached `wire_view_indices: Vec<usize>` (never `.iter().rev().filter(...)` inside `Table` closures) and pre-format `id_key: String` (`"w-42"`) on `WireFrameLog` for zero-alloc `Cow::Borrowed` `row_id`.
  - Refactor `wire::view_full` signature to accept `root: &S` plus both immutable `get: fn(&S) -> &UiShellState` and mutable `get_mut: fn(&mut S) -> &mut UiShellState` (required by `Table::new` and `Table::build(root, &kit)`).
  - Enable `.zebra(true)`, `.stick_bottom(true)` (auto-follow live traffic, detach on scroll-up), `.scroll_bar(true)` (live-value scrollbar), `.selectable_cells(true)` (drag-select + `Ctrl+C` hex), and `Cell::text(...).mono()` (auto-truncation tooltips).
  - **Bounded-height layout fix**: Mount `WorkbenchTab::Wire` inside a non-scrolling `col().w_full().grow(1.0).min_h(0.0).padding(14.0)` container (or give `Table` an explicit height) so `Table`'s internal `.grow(1.0).scroll(...)` viewport virtualizes cleanly instead of expanding inside an outer scrolling parent.
- **`TabStrip` for [`desktop/workbench/src/lib.rs`](/desktop/workbench/src/lib.rs)**:
  - Pass `cx: &Cx<WorkbenchApp>` into `tab_strip(s, cx)` to supply `.viewport_width(cx.layout_size("workbench-tab-strip").map(|sz| sz[0]))` with `TabOverflow::Scroll { fade_width: 24.0 }` and `.intrinsic_widths(true)`.
  - Use `TabItem::new(id, title).closable(false).avatar(...)` (16 pt crew portraits) + `.status(Option<TabItemStatus>)` (`Busy`, `Attention`, `Failed`, `Saved`).
  - Keep `Portraits` toggle button as a sibling in the outer header `row()` so `TabStrip` gets clean `grow(1.0).min_w(0.0)` width.
  - **Test update**: `TabStrip` keys tab slots as **`"t-{id}"`** ([tab.rs](file:///home/rektide/archive/anomalyco/rune/crates/rune-kit-core/src/shell/tab_strip/tab.rs#L201)); update [`workbench/src/lib.rs#L530`](/desktop/workbench/src/lib.rs#L530) from `wb-tab-{idx}` to `t-{id}`.
- **Additional zero-extra-dep `rune-kit` primitives**:
  - `SegmentedControl` for `wire.rs` channel/view filters (`All | Postcard+COBS | CTAPHID | Flight Timeline`) and `captouch.rs` `SignalLevel` selector.
  - `FindBar` + `rune_kit::search::Fold` for fast search across 10,000+ wire frames.
  - `CopyButton` for selected frame hex, AAGUID, PRF outputs, and timeline exports.
  - **Do NOT enable `rune-kit`'s `timeline` feature** — it is a frame-quantized NLE video/audio editor, not a protocol span viewer.

### 4.4 Linux StatusNotifierItem Tray (`rune::Tray`) on `baosk-wink`

- **Icon**: Rasterize embedded `baosk_assets::DUDE_RASTER_32_SVG` (or `DUDE_SMALL_SVG`) via `rune::svg_rgba_with_options` at `32×32` and attach `64×64` via `TrayIcon::rgba(...).with_rgba(64, 64, rgba64)` so Linux SNI publishes multi-scale `IconPixmap` entries.
- **Menu (`TrayItem`)**: `Trigger Wink` (`action`), `Pixel Raster Style (32×32)` (`check`, synced on `TrayEvent::MenuOpened`), separator, `Open Omni`, `Open Workbench`, separator, `Hide Overlay`, `Quit`.
- **Headless & zero-focus-theft contract**:
  - **Strictly gate `Tray::new(...)` inside `if !headless`** so CI / `--snap` / `--tree` never blocks on `RPC_TIMEOUT = 5s` waiting for D-Bus.
  - Treat `Err(err)` from `Tray::new` as **non-fatal** (log to stderr and keep the overlay + mux running).
  - Keep `Arc<Mutex<Option<Tray>>>` alive across `app.run()` and drop on exit so D-Bus tears down cleanly.
  - Expose `MuxControl { pub stop: Arc<AtomicBool>, pub tx_cmd: mpsc::Sender<(u16, HostCmd)> }` from `spawn_serial_and_mux_workers` ([`desktop/wink/src/mux.rs#L208-L221`](/desktop/wink/src/mux.rs#L208-L221)) so `"trigger-wink"` forwards real USB `HostCmd::Wink` and `"quit"` cleanly shuts down serial/mux workers and removes socket files.
  - For `"open-omni"` / `"open-workbench"`, resolve sibling binary next to `std::env::current_exe()` (falling back to `PATH`) and forward `XDG_ACTIVATION_TOKEN` from `TrayEvent::Activate { token }` when present.

### 4.5 Xous Scalar IPC Flight-Recorder Timeline (`TreeGrid` Waterfall)

Per [`/docs/HANDS_ON_ASSESSMENT.md`](/docs/HANDS_ON_ASSESSMENT.md#31-cross-service-scalar-ipc-flight-recorder-zero-extra-elfs-zero-rkyv-in-callers) and [`crates/baosk-signal/src/lib.rs#L411-L470`](/crates/baosk-signal/src/lib.rs#L411-L470):

- **Postcard wire-compatibility rule**: `postcard` encodes `SignalEvent` by 0-based enum index (`0..=14` currently). Any future `SignalEvent::Flight(FlightRecord)` variant **MUST be appended strictly after `CapSample` (index 14 → index 15)** at tier `SignalLevel::Telemetry` (~10–14 B encoded, well within `MAX_POSTCARD_FRAME_LEN = 128 B`).
- **Fixed-size, `Copy`, non-PII scalar IPC schema** (packs 1:1 into Xous `EmitTelemetry` scalar args `arg1 = (service << 24) | (kind << 16) | tx_id`, `arg2 = arg0`, `arg3 = arg1`):
  - `FlightService`: `Ctap = 0`, `Presence = 1`, `Crypto = 2`, `Store = 3`.
  - `FlightEventKind`: `CtapCmdStart (0)`, `CtapCmdDone (1)`, `KeepaliveSent (2)`, `CtapCancel (3)`, `UpPrompt (4)`, `UpResolved (5)`, `CryptoOp (6)`, `Sha2KatOk (7)`, `TrngHealthWarn (8)`, `RramWrite (9)`, `RramStats (10)`.
  - `FlightRecord { service, kind, tx_id: u16, arg0: u16, arg1: u32 }`.
- **Dual-source `FlightRecorder` in `baosk-client`**:
  - **Today**: Instrument `BaoskSession` operations + `UpPrompt`/`UpConfirmed`/`UpCancelled` events to emit `FlightRecord`s tagged `FlightSource::Simulated` (or `HostObserved` on live USB HID).
  - **Tomorrow**: Incoming firmware `SignalEvent::Flight(rec)` feeds the exact same `FlightRecorder::push(uptime_ms, rec, FlightSource::DeviceIpc)` path with zero UI changes.
- **UI rendering in `wire.rs`**: Mode switcher (`Wire Frames (10k+)` vs `Flight Timeline (CTAP→UP→Crypto→RRAM)`) using `rune_kit::Table::row_nesting` (`TreeGrid`):
  - Parent branch row: `TX #N · MakeCredential (0x01) · 918 ms · OK · [SIM | XOUS IPC]`
  - Child leaf rows: per-service spans (`CTAP`, `UP`, `CRYPTO`, `RRAM`) with a color-coded service pill and a **`Cell::el(...)` proportional Gantt waterfall bar** at `(span.offset_ms / tx.total_ms)` with width `(span.duration_ms / tx.total_ms)`.

### 4.6 Summary of Verified Rune API Gaps & Fixes

| Area | Gap / Trap | Verified Fix |
| --- | --- | --- |
| **Tray API name** | `App::tray` does not exist in Rune | Standalone `rune::Tray::new(TraySpec, on_event)` kept alive across `app.run()` |
| **Linux Tray feature** | `desktop/Cargo.toml` omits `"dbus"` on `rune` → `TrayError::Unsupported` | Add `"dbus"` to `rune` features in `desktop/Cargo.toml` |
| **Headless `--snap` + Tray** | `Tray::new` blocks for 5 s D-Bus `RPC_TIMEOUT` without a session bus | Gate `Tray::new` strictly behind `if !headless` |
| **`Live<T>` types** | `LiveValue` sealed (`f32`, `[f32; 2]`, `[f32; 4]`, `Color` only) | `LiveRev` + `canvas_with_live` + `Arc<Mutex<CaptouchRing>>` for waveform; `Live<f32>` (`live_w_frac`) + `Live<Color>` + `LiveText` for meter/readouts |
| **Zero-commit `poll`** | `UiShellState::poll` returns `true` on every `CapSample` | Return `false` on `CapSample`-only ticks; use `tx.wake_after(Duration::ZERO)`; decouple/throttle `CapSample` wire-log commits |
| **`wire::view_full` lens** | `Table::new` needs immutable `Fn(&S) -> &TableState` & `&S` | Pass `root: &S` and `get: fn(&S) -> &UiShellState` to `wire::view_full` |
| **10,000+ wire frames** | `MAX_WIRE_LOGS = 240`, `Vec::drain`, per-frame `.filter()` | `VecDeque` (`>= 16_384`), cached `wire_view_indices`, bounded `Table` container height |
| **`TabStrip` element keys** | Keys tabs `"t-{id}"`, breaking `wb-tab-{idx}` tests | Pass `cx` for `.viewport_width(...)`; update workbench test keys to `t-{id}` |
| **Postcard compatibility** | `postcard` encodes `SignalEvent` by enum index | Append future `SignalEvent::Flight` strictly after `CapSample` (index 14) |

---

## 5. Sequenced Execution Roadmap

```mermaid
flowchart TD
  p0_baseline["Priority 0: Baseline Interactivity & Live Wayland/USB HIL (baosk-rune-hil-wayland)"]
  p1_polish["Priority 1: Core UI/UX & Safety Polish (Visuals, Live-vs-Sim, Confirmations, Shortcuts)"]
  p2_blobs_attest["Priority 2: LargeBlobs 0x0C & Vendor 0x41 (baosk-rune-largeblobs-attest)"]
  p3_live_tray["Priority 3: Live<T> 120 Hz Scope, Virtualized Table, Tray & Flight Timeline (baosk-rune-live-scope-tray)"]

  p0_baseline --> p1_polish
  p1_polish --> p2_blobs_attest
  p1_polish --> p3_live_tray
```

### Priority 0 — Baseline Interactivity & Live Wayland/USB HIL (`baosk-rune-hil-wayland`)
*Goal: Make the existing Phase 1 suite genuinely interactive, responsive, and trustworthy on a real Wayland/X11 compositor and physical Dabao (`1d50:6197`) before adding any new features.*
- Diagnose and fix why live interactivity failed when launching `baosk-omni` (audit pointer hit-testing, scroll/region clipping, event/poll loop blocking on serial/HID I/O, focus/keyboard capture, and live button click state mutations across `baosk-omni`, `baosk-workbench`, and `baosk-microapps`).
- Verify non-focus-stealing `baosk-wink serve` + `postcard-mux.sock` fan-out concurrently with `baosk-omni` and `baosk-workbench` on a live Wayland compositor and physical Dabao (`1d50:6197`), including real `PB12 + GND` touch prompts (`InteractiveTouch`), `baosk-wink trigger`, and live Flows 1–4.
- Land two low-risk pre-existing bug fixes immediately during Priority 0/1:
  - Fix [`desktop/client/src/ctap.rs#L1015`](/desktop/client/src/ctap.rs#L1015) `GetInfo` key `0x0C` → `0x0B` so `maxSerializedLargeBlobArray` displays accurately.
  - Ensure `ctaphid_roundtrip` never logs sensitive key payloads unredacted and add explicit `USB LIVE` vs `SIMULATED` target visibility + Rescan USB.
- **Exit gate**: Every button, text field, tab, scroll container, and keyboard shortcut responds reliably in live `baosk-omni`, `baosk-workbench`, `baosk-micro`, and `baosk-wink` on Wayland, verified with interactive tests + physical Dabao HIL receipts.

### Priority 1 — Core UI/UX & Safety Polish
*Goal: Eliminate all visual regressions and live-hardware footguns found in the Section 2 audit.*
- `baosk-wink` pixel-perfect pass (`128.0`/`160.0` integer raster scaling, halo clipping, corner pip/spark spacing, unclipped shadow surface).
- Safety rails: inline two-step passkey delete confirmation, masked PIN input with empty default on live USB, live `alwaysUv: ON/OFF` label, sim-only controls disabled/tagged on live USB, severity-colored status banner.
- Layout & typography cleanup: `type_::MONO_CAPTION` on all hex/IDs/numeric readouts, strip literal Markdown backticks, fix `PIN retries={:?}` and `Blink: 0×` → `Continuous`, responsive `baosk-omni` bento (`min_size` safe), de-crowded `top_command_bar`, Workbench Overview `cut_style` + KPI cleanup + flex-growing panels, consistent standalone micro-app shortcuts (`Alt+W`, `Ctrl+R`, `Ctrl+Q`) and focusable flow cards.
- **Exit gate**: Re-captured headless PNGs and live interactive spot-check confirm zero clipping, zero raw debug/Markdown leaks, and guarded destructive actions.

### Priority 2 — `baosk-rune-largeblobs-attest` (`0x0C` + `0x41`)
*Goal: Deliver full CTAP 2.1 LargeBlobs management and safe, guided Vendor `0x41` attestation provisioning across two dedicated micro-apps.*
- Implement `desktop/client/src/large_blobs.rs` (raw DEFLATE + AES-256-GCM + SHA-256 tail + bomb guard), `0x0C` chunked `get`/`set` (`PERM_LBW`), `largeBlobKey` wiring (`0x01`/`0x02`/`0x0A`), `Vendor 0x41` dispatch with `CAP_VENDOR_PROVISIONING` fallthrough guard & wire log redaction, `995 B` cert enforcement, `32 B` vs `60 B` crypto-backend warning, and simulator `batch_attestation` + `factory_wipe_sim_rram` hooks.
- Add Flows 7 (`LargeBlobsCtap21`) and 8 (`VendorAttestProvision` — strictly read-only on live USB, full lock-once + Reset + reboot + `x5c` verify on scratch sim).
- Build `baosk-app-blobs` and `baosk-app-attest`, expand `baosk-workbench` to 9 tabs (`1..9`), and add compact `blobs` + read-only `attest` cards to `baosk-omni`.
- **Exit gate**: All 8 test-flows pass offline, headless `--snap` verifies new micro-apps and 9-tab Workbench, and wire log redaction + lock-once rejection + `995 B` cap + live-USB Flow 8 read-only guard are unit-tested.

### Priority 3 — `baosk-rune-live-scope-tray` (`Live<T>`, `rune-kit`, `Tray`, Flight Timeline)
*Goal: Upgrade live telemetry performance, dense log inspection, desktop tray ergonomics, and Xous observability readiness.*
- Enable `rune` `"dbus"` feature + lean `rune-kit` (`default-features = false`) in [`desktop/Cargo.toml`](/desktop/Cargo.toml) and define shared `baosk_kit()`.
- Add headless-gated RAII `rune::Tray` (multi-scale Dude icon + `Trigger Wink` / `Pixel Raster Style` / `Open Omni` / `Open Workbench` / `Hide` / `Quit` + `MuxControl`) to `baosk-wink`.
- Upgrade `captouch.rs` to zero-commit 60–120 Hz `LiveRev` + `canvas_with_live` + `Live<f32>` (`live_w_frac`) + `LiveText` with zero-commit `Runtime` regression test.
- Upgrade `wire.rs` to `VecDeque` (`16_384+` frames), cached index view, virtualized `rune_kit::Table`, `FindBar`, `CopyButton`, `SegmentedControl`, and dual-source Xous scalar IPC flight-recorder `TreeGrid` Gantt waterfall; upgrade `baosk-workbench` tab chrome to `rune_kit::TabStrip` (`t-{id}`).
- **Exit gate**: Zero-commit 120 Hz scope test passes, 10,000+ wire frame virtualization runs smoothly, `baosk-wink` tray works on Linux Wayland while staying 100% safe under `--snap`/`--tree`, and simulated + host-observed `CTAP → UP → Crypto → RRAM` waterfalls render in `wire.rs`.
