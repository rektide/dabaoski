---
type: proposal
title: "Xous Service Decomposition & Reusable Dabao Services Brainstorm for le-baoski"
description: "Exploratory architectural proposal examining service boundaries, reusable Dabao/Xous platform services (Postcard-RPC telemetry/control, indicators, captouch, HIL), FIDO2 security subdivisions, anti-patterns, and four candidate topologies unlocked by -Z build-std=std,panic_abort and Dabao RRAM expansion."
resource: "/design/service-decomposition/proposal0.gem4n.md"
status: draft
date: 2026-12-15
author: "Service Decomposition Architect (Antigravity)"
sources:
  - resource: "agy://62da5e67-8b7e-4b4d-8f08-5e91ad11bba9"
    title: "Parent session commissioning the Xous service decomposition and reusable Dabao services brainstorm"
  - resource: "agy://e41d574d-0923-432d-ab62-2db40952d00e"
    title: "Audit of le-baoski services and WireCodec implementation, reusable Dabao service patterns, and candidate topology proposal authoring"
  - resource: "/docs/XOUS_ARCHITECTURE.md"
    title: "Current 4-service Xous trust boundaries, capability sealing, hardware ComboHash, and ML-DSA stack analysis"
  - resource: "/docs/XOUS_PACKAGING_ANALYSIS.md"
    title: "Empirical std vs no_std probe ladder, Xous single-PID XIP mechanics, alignment padding, and original 7-topology matrix"
  - resource: "/docs/SIZE_OPTIMIZATION.md"
    title: "Canonical RV32IMAC binary size lever catalog and revised multi-service budget calculus"
  - resource: "/docs/LIBSTD_ABORT_EXPERIMENT.md"
    title: "Empirical -Z build-std=std,panic_abort C1/C2/C3 measurements (44 KiB / 16 KiB std floors) and ABI parity audit"
  - resource: "/docs/UPSTREAM_ISSUES.md"
    title: "Upstream xous-core@ce9a96e16 issues (UP-1..UP-10) affecting multi-ELF packaging, USB serial, and Scroll Lock HID"
  - resource: "/crates/baosk-signal/src/lib.rs"
    title: "SignalLevel, BlinkConfig, RuntimeSignalConfig, SignalEvent, HostCmd, and compile-time level ceilings"
  - resource: "/crates/baosk-signal/src/wire/mod.rs"
    title: "Unified zero-alloc WireCodec trait and delimiter-agnostic FrameAccumulator"
  - resource: "/crates/baosk-signal/src/wire/postcard.rs"
    title: "Postcard+COBS binary wire framing with seq-tagged host command envelopes"
  - resource: "/services/baosk-presence-svc/src/main.rs"
    title: "Current presence service IPC loop, native create_thread_1 hardware monitor, and listener SID callback push"
  - resource: "/services/baosk-presence-svc/src/signal.rs"
    title: "Current SerialSignal CDC-ACM TX/RX thread, scalar internal opcodes, and software reboot path"
  - resource: "/services/baosk-presence-svc/src/hardware.rs"
    title: "Dabao BIO captouch, WS2812 RGB, GPIO, and dev-auto hardware backends"
  - resource: "/services/baosk-presence-svc/src/scroll_lock.rs"
    title: "Opt-in USB HID Keyboard Scroll Lock virtual-LED driver and UP-10 constraints"
  - resource: "/services/baosk-ctap-svc/src/main.rs"
    title: "Current CTAP2 service bundling FIDO HID RX, OpenSK worker, presence SID callback, keepalive observer, and hw-serial-ctl"
  - resource: "/services/baosk-crypto-svc/src/main.rs"
    title: "Current isolated crypto vault bundling classical ECC/Ed25519, Zkn AES, ComboHash SHA-2, TRNG CRNGT, and opt-in ML-DSA"
  - resource: "/services/baosk-store-svc/src/main.rs"
    title: "Current RRAM KV store owning Dabao app slots 128..1536, EncryptedPersist, and hw-slot128-verify probe"
---

# Xous Service Decomposition & Reusable Dabao Services Brainstorm

> **Status & Intent:** This is an **exploratory brainstorming proposal**—not an implementation commitment or a ticket list. It maps concrete architectural options now that Xous service-count constraints on Baochip Dabao have fundamentally shifted, so the operator can choose which boundaries and reusable platform primitives are worth prototyping next.

---

## 1. Why Revisit Service Decomposition Now?

Until recently, `le-baoski`'s process topology was shaped as much by **RRAM arithmetic** as by security or modularity. Under `betrusted-io/rust`'s prebuilt `1.100.1` sysroot, every `std` Xous ELF paid an irreducible **`84.0–88.0 KiB`** `IniF` floor under `panic = "abort"` (`96–104 KiB` under `panic = "unwind"`) inside stock Dabao's **`872.75 KiB`** `APP_RRAM_LEN` (net **`864.23 KiB`** after the `768 B` Ed25519 sigblock, `3,856 B` SLH-DSA signature, and `4,096 B` multi-ELF `XArg` page). Because Xous enforces single-PID physical page ownership and cannot share `.text` pages across detached `IniF` ELFs ([`XOUS_PACKAGING_ANALYSIS.md`](/docs/XOUS_PACKAGING_ANALYSIS.md)), adding a 5th `std` service was effectively banned: it burned `88–104 KiB` and crowded out `ed25519` and `ml-dsa`.

Two breakthroughs have broken that constraint wide open:

| Breakthrough | Measured Effect | Operational Tradeoff | Source |
| --- | --- | --- | --- |
| **1. `-Z build-std=std,panic_abort`** | Minimal `std` Xous daemon (`probe-std-svc`) drops from `84.0 KiB` to **`44.0 KiB`** (**C2**, `+ optimize_for_size`, full panic strings) or **`16.0 KiB`** (**C3**, `+ panic-immediate-abort`, `unimp` trap PC). Across today's 4 services, reclaims **`220.0 KiB` (C2)** to **`380.0 KiB` (C3)**—lifting stock headroom to **`+360.2 KiB` (C2)** / **`+520.2 KiB` (C3)** inside unmodified upstream-signed `xous.uf2`. | Zero OS fork; preserves upstream dual-signed `xous.uf2` and factory secrets. Requires `+nightly` or `RUSTC_BOOTSTRAP=1` with `rust-src` and one physical Dabao HIL boot gate. | [`LIBSTD_ABORT_EXPERIMENT.md`](/docs/LIBSTD_ABORT_EXPERIMENT.md), [`SIZE_OPTIMIZATION.md`](/docs/SIZE_OPTIMIZATION.md) |
| **2. Dabao RRAM Expansion (`xous-core-rram`, `baosk-kg6`)** | Expands `APP_RRAM_LEN` from `872.75 KiB` to **`1,896.75 KiB`** (**`+1.00 MiB`** / **`2.17x`** stock; net usable dual-signed payload `~1,888.23 KiB`). | Requires custom `xous.uf2` (developer mode, self-owned OS build/signing lifecycle), while also enabling direct fixes for `UP-1..UP-10` and FIDO-only USB descriptors. | [`XOUS_ARCHITECTURE.md`](/docs/XOUS_ARCHITECTURE.md) |

**The new architectural question:** When adding a clean MMU-isolated Xous service costs only **`16–44 KiB`** in `std` (or **`4–8 KiB`** in `#![no_std]`) and `.text`/`.rodata` execute XIP directly from RRAM at **0 bytes of SRAM**, we no longer have to cram unrelated trust domains into 3–4 processes just to fit. What is the cleanest decomposition for `le-baoski`—and which pieces deserve to become **reusable Dabao / Xous ecosystem services**?

---

## 2. Honest Audit of Today's 4 Services: Where Coupling Hurts

Today's 4-service topology (`baosk-store-svc`, `baosk-presence-svc`, `baosk-crypto-svc`, `baosk-ctap-svc`) already achieves strong coarse-grained isolation ([`XOUS_ARCHITECTURE.md`](/docs/XOUS_ARCHITECTURE.md)). Reading the live service entrypoints, however, reveals real trust-boundary and ownership compromises that accumulated while we were rationing ELFs.

### 2.1 `baosk-presence-svc` — The Most Awkwardly Overloaded Boundary

Inspecting [`services/baosk-presence-svc/src/main.rs`](/services/baosk-presence-svc/src/main.rs), [`signal.rs`](/services/baosk-presence-svc/src/signal.rs), [`hardware.rs`](/services/baosk-presence-svc/src/hardware.rs), and [`scroll_lock.rs`](/services/baosk-presence-svc/src/scroll_lock.rs) shows five distinct concerns living inside the **same MMU address space** that is supposed to be our trusted physical user-presence (UP) root:

1. **Trusted physical UP confirmation (`PresenceStateMachine` + `BarePresenceHardware`/`BioPresenceHardware`):** Owns `PB12` / `PB1` BIO captouch (or `PB1` GPIO), calibration, debouncing, and the `PRESENCE_EVENT_OPCODE` confirmation push to `baosk-ctap-svc`.
2. **Untrusted host CDC-ACM serial RX parsing (`serial_rx_thread`):** Blocks on `usb.serial_wait_binary()`, feeds host-controlled bytes through `FrameAccumulator` and `ActiveCodec::decode_cmd` (`PostcardCodec` / `KvCodec` / `JsonlCodec`), and posts `OPCODE_RX_CMD` directly into `baosk-presence-svc`'s main server `SID`—the **same** `SID` that receives `PRESENCE_EVENT_OPCODE`!
3. **Telemetry & captouch-tuning formatting (`SerialSignal`):** Owns `RuntimeSignalConfig`, `up_checks`/`up_confirms` counters, `Ticktimer` timestamps, `WireCodec::encode_event`, and `usb.serial_send_nb`.
4. **Human output & host HID keyboard actuation (`LedStateMachine`, WS2812 `BIO[5]`, `ScrollLockDriver`):** Mixes physical output state machines and USB HID Keyboard `send_keycode` (`UP-10` hazard, 60 ms blocking `autotype_delay_ms` per toggle!) onto the same 20 ms hardware monitor loop that samples `PB12`.
5. **Privileged SoC software reboot (`RxCmdTag::Reboot`):** Under `signal-serial-reboot`, the serial RX handler connects directly to `"_Suspend/resume manager_"` and sends scalar opcodes `7` (`RebootRequest`) and `8` (`RebootSocConfirm`)—giving the UP service power-management authority over the whole board.

**Why this hurts:**
- **Inverted trust boundary:** The entire point of isolating `baosk-presence-svc` from `baosk-ctap-svc` was so an untrusted USB host cannot compromise physical touch confirmation. Putting a host-facing USB CDC-ACM command parser inside `baosk-presence-svc` re-exposes the UP TCB to untrusted USB bytes.
- **Same-`SID` opcode interleaving:** `serial_rx_thread` connects to `baosk-presence-svc`'s main `SID` (`signal.rs:589–590`), and `main.rs:471–476` dispatches `serial.handle_internal_msg(&msg)` *before* `PRESENCE_EVENT_OPCODE` and `PresenceOpcode`. Any bug or flood on serial RX shares the exact same message queue as physical touch events.
- **Orphaned cross-service fault codes:** [`crates/baosk-signal/src/lib.rs`](/crates/baosk-signal/src/lib.rs) already defines `FaultCode::TrngFault` and `FaultCode::StorageError`, yet neither `baosk-crypto-svc` nor `baosk-store-svc` can emit them today because `baosk-presence-svc` seals itself at `max_conns = Some(1)` for `baosk-ctap-svc`!

### 2.2 `baosk-ctap-svc` — Protocol Core + USB Transport + Legacy Serial Duplication

Inspecting [`services/baosk-ctap-svc/src/main.rs`](/services/baosk-ctap-svc/src/main.rs) highlights four distinct couplings:

1. **CTAPHID transport & keepalive framing (`EventUsbTransport`, `KeepaliveTransport`, `MuxConsumer`, blocking `u2f_wait_incoming` thread):** Manages USB FIDO HID packet arrival, `UP-3` timeout workaround (`mpsc::recv_timeout`), `CTAPHID_KEEPALIVE` (`0xBB`) observation, and multiplexing USB reports with scalar `PresenceEvent` callbacks.
2. **Untrusted OpenSK CBOR state machine (`opensk::Ctap`):** Parses arbitrary host CBOR payloads, enforces PIN/UV token policy, handles CTAP2.1/2.2 commands, credential management, `largeBlobs`, and vendor commands.
3. **Duplicate CDC-ACM diagnostic & reboot control (`hw-serial-ctl` / `HwDiagLog`):** Lines `81–152` implement an *entirely separate* USB CDC-ACM text CLI (`status`, `reboot`) using `usb.serial_wait_ascii(Some('\n'))` and `std::thread::spawn`. Because `usb-bao1x` maintains only a **single** `serial_listener: Option<MessageEnvelope>`, enabling `hw-serial-ctl` alongside `baosk-presence-svc`'s `signal-serial-rx` causes a silent listener race where one service steals CDC-ACM RX from the other!
4. **Heavy threading & local crypto glue:** Uses `std::thread::spawn` twice (`~38 KiB` overhead vs native `xous::create_thread_1`), keeps `LocalSha256` (`~12.1 KiB`) for CTAP2 HMAC/HKDF, and holds `max_conns = Some(1)` connections to all three sibling services (`store`, `presence`, `crypto`).

### 2.3 `baosk-crypto-svc` — Production Vault + Experimental PQC + Hardware MMIO

Inspecting [`services/baosk-crypto-svc/src/main.rs`](/services/baosk-crypto-svc/src/main.rs) shows a generally clean vault boundary, with three emerging fault lines:

1. **Classical production vault vs. experimental large-stack PQC:** Production ES256/ES384/Ed25519 + ECDH + `Zkn` AES-256 live in the same address space and keystore domain (`"baosk-crypto-v1"`) as experimental `ml-dsa` (`ML-DSA-44`/`ML-DSA-65`). As documented in [`XOUS_ARCHITECTURE.md`](/docs/XOUS_ARCHITECTURE.md), `ml-dsa` requires `#[inline(never)]` frame surgery and still peaks at **`86.52 KiB`** stack frames (`~109 KiB` total call stack vs Xous's `128 KiB` default stack) plus `~118 KiB` transient heap—putting classical signing availability at risk from a PQC stack overflow or OOM unless given a dedicated `256 KiB` thread or its own process.
2. **Hardware SHA-2 MMIO ownership:** `baosk-crypto-svc` is the sole process mapping Baochip-1x SCE ComboHash (`0x4002_b000` + `0x4002_0000`). Note that ML-DSA uses Keccak/SHAKE, not SHA-2, so splitting PQC does **not** create MMIO contention on ComboHash.
3. **IPC serialization weight (`dispatch_rkyv`):** The working-copy `rkyv` dispatch function alone measured **`14,590 B`** (`18.49 KiB` total `rkyv`+`bytecheck`+`xous-ipc` in `baosk-crypto-svc`, vs `~4.6 KiB` base in other `std` services), and every `Sign*` response allocates a `Vec<u8>` on the heap before copying into the lent page.

### 2.4 `baosk-store-svc` — Cleanest Today, Minor Dev-Probe & Telemetry Gaps

Inspecting [`services/baosk-store-svc/src/main.rs`](/services/baosk-store-svc/src/main.rs), `baosk-store-svc` is the cleanest existing service: sole owner of Dabao RRAM app slots `128..1536` (`44 KiB`), `wasefire-store`, `EncryptedPersist`, and the `"baosk-store-v1"` wrapping key. Its only friction points are:
- Dev hardware-verification code (`hw-slot128-verify`, lines `205–329`) compiled inline via feature gates rather than dispatched through a dedicated dev/HIL service.
- No structured telemetry path to emit `FaultCode::StorageError`, compaction wear stats, or slot utilization without routing everything back through `baosk-ctap-svc`.

### 2.5 How `baosk-signal`'s `WireCodec` & `FrameAccumulator` Work Today—and Why Lifting Them Out Matters

[`crates/baosk-signal/src/lib.rs`](/crates/baosk-signal/src/lib.rs) and [`crates/baosk-signal/src/wire/mod.rs`](/crates/baosk-signal/src/wire/mod.rs) already contain an unusually clean, `#![no_std]`, zero-allocation framing architecture:

- **`WireCodec` trait (`wire/mod.rs:36–73`):** Unifies three compile-time selectable codecs behind one contract (`NAME`, `FORMAT`, `DELIMITER`, `IS_BINARY`, `MAX_FRAME_LEN`, `encode_event`, `decode_event`, `encode_cmd`, `decode_cmd`):
  - `JsonlCodec` (`b'\n'`-delimited JSONL outbound, text commands inbound)
  - `KvCodec` (`b'\n'`-delimited `verb [name] key=val` bidirectional text)
  - `PostcardCodec` (`0x00`-delimited COBS + `postcard` binary, `MAX_POSTCARD_FRAME_LEN = 128`, wrapping `PostcardDeviceFrame { uptime_ms, event }` and `PostcardHostFrame { seq: u16, cmd }`)
- **`FrameAccumulator<const N: usize>` (`wire/mod.rs:85–157`):** Delimiter-agnostic streaming framer that handles arbitrary USB chunk boundaries, back-to-back concatenated frames, silent empty-delimiter resync (`0x00` or blank lines), and clean discard-until-delimiter recovery on oversized garbage.
- **Compile-time ceiling + runtime dial (`MAX_LEVEL` + `RuntimeSignalConfig`):** Lets LTO dead-code-eliminate entire verbosity tiers (`Off`, `Status`, `Telemetry`, `Tuning`) while allowing runtime dialing up to `MAX_LEVEL`.
- **Empirical wire-encoding crossover ([`XOUS_PACKAGING_ANALYSIS.md`](/docs/XOUS_PACKAGING_ANALYSIS.md)):** For TX-only status, `kv` (`+4.45 KiB`) and `jsonl` (`+4.51 KiB`) edge out `postcard`+COBS (`+5.93 KiB`); for **bidirectional control + telemetry**, **`postcard`+COBS (`+11.05 KiB`) beats `kv` (`+14.26 KiB`) and `jsonl` (`+14.48 KiB`) by `3.2–3.4 KiB`**.

**What is currently holding `baosk-signal` back from ecosystem reuse:**
1. `WireCodec` is hardcoded to FIDO/presence-specific `SignalEvent` and `HostCmd` enums (`PresenceMode`, `UpPrompt`, `CapSample`, `BlinkConfig`).
2. `PostcardHostFrame` already carries a `seq: u16` correlation ID (`wire/postcard.rs:70`), yet [`signal.rs:603`](/services/baosk-presence-svc/src/signal.rs) drops it as `_seq` because there is no generic request/response RPC router.
3. Because `SerialSignal` lives inside `baosk-presence-svc`, no other service (`baosk-ctap-svc`, `baosk-store-svc`, `baosk-crypto-svc`, or any non-FIDO Dabao app) can publish structured telemetry or expose runtime control endpoints over `/dev/ttyACM*` without colliding on `usb-bao1x`'s single `serial_listener`.

Splitting `baosk-signal` into a **generic wire/framing core** (`dabao-wire`: `FrameAccumulator`, COBS+`postcard` / KV / JSONL envelopes, `(endpoint_id, seq, payload)`) plus **schema crates** (`baosk-signal-schema`, `dabao-cap-schema`, `dabao-sys-schema`) immediately unlocks a reusable Dabao management plane.

---

## 3. Reusable Dabao / Xous Ecosystem Services (The Big Opportunity)

With a `16–44 KiB` `std` floor (or `4–8 KiB` in `#![no_std]`), several capabilities we built for `le-baoski` aren't FIDO-specific at all—they are missing building blocks for *any* headless Baochip Dabao Xous application.

### 3.1 `dabao-ctl-svc` / `dabao-rpc-svc` — Reusable Telemetry, Debugging & Management Plane

Any Dabao app needs structured observability, runtime configuration, and headless USB control without colliding on `usb-bao1x`'s single CDC-ACM stream or dragging `usb-bao1x` + `rkyv` into every service. There are **three distinct architectural patterns** for turning our `WireCodec` stack into a standalone reusable service:

#### Pattern A — Scalar-IPC Telemetry Sink (TX-Only / Minimal)

```mermaid
flowchart LR
  ctap_caller["baosk-ctap-svc (zero usb-bao1x serial)"] -->|"try_send_message scalar (src, kind, a1, a2)"| telem_sink["dabao-telemetry-svc (single CDC-ACM writer)"]
  store_caller["baosk-store-svc (zero usb-bao1x)"] -->|"try_send_message scalar (FaultCode::StorageError)"| telem_sink
  crypto_caller["baosk-crypto-svc (zero usb-bao1x)"] -->|"try_send_message scalar (FaultCode::TrngFault)"| telem_sink
  pres_caller["baosk-presence-svc (zero usb-bao1x)"] -->|"try_send_message scalar (UpPrompt / CapSample)"| telem_sink
  telem_sink -->|"serial_send_nb (Postcard+COBS / KV / JSONL)"| usb_os["usb-bao1x (Base Xous OS)"]
```

- **How it works:** `dabao-telemetry-svc` registers `_dabao telemetry sink_` (`max_conns = None`, or fixed cap `Some(8)`). Any sibling service sends non-blocking 4-word scalar messages: `EmitScalar { opcode = (src_id << 8) | event_kind, a1, a2, a3, a4 }`.
- **Caller cost:** **`~0.1–0.3 KiB`**, **zero `rkyv`**, **zero `usb-bao1x`**, **zero heap allocation**, and **never blocks** (drops gracefully if `ServerQueueFull` so a stalled USB host can never stall crypto, storage, or presence!).
- **Server cost:** `~48–52 KiB` (C2) / `~20–24 KiB` (C3). Owns timestamps (`Ticktimer`), compile-time/runtime verbosity filtering (`SignalLevel`), single-writer CDC-ACM framing, and optional `WireCodec` selection.
- **Strengths & limits:** Rock-solid security (strictly one-way outbound data flow—no untrusted host RX bytes ever enter the service), solves `FaultCode::TrngFault` / `FaultCode::StorageError` across all services immediately, **but** cannot accept host commands (`set level`, `sample cap`, `wink`, `reboot`).

#### Pattern B — Bidirectional Postcard-RPC Service Bus

```mermaid
flowchart LR
  host_tool["Host CLI / baosk-monitor (/dev/ttyACM0 or Vendor HID 0xFF00)"] <-->|"COBS + Postcard (seq, ns_id, op, payload)"| rpc_bus["dabao-ctl-svc (WireCodec + FrameAccumulator + Router)"]
  rpc_bus <-->|"local callback SID: cap.*"| cap_ep["dabao-captouch-svc / presence"]
  rpc_bus <-->|"local callback SID: blink.*"| ind_ep["dabao-indicator-svc"]
  rpc_bus <-->|"local callback SID: ctap.*"| ctap_ep["baosk-ctap-svc"]
  rpc_bus <-->|"local callback SID: store.*"| store_ep["baosk-store-svc"]
  rpc_bus <-->|"local callback SID: sys.*"| sys_ep["dabao-hil-svc / sys"]
```

- **How it works:** `dabao-ctl-svc` is the sole owner of `/dev/ttyACM*` (or a future custom vendor HID usage page `0xFF00` on `xous-core-rram`). Peer services connect at startup and register a **namespace ID** (`cap.*`, `blink.*`, `ctap.*`, `store.*`, `sys.*`) together with a **private local callback `SID`** and their compiled `MAX_LEVEL`.
- **Per-subsystem runtime dialing:** Because `dabao-ctl-svc` maintains a small table `[(ns_id, max_level, active_level, callback_cid); 8]`, the host can send `level set cap tuning` while keeping `ctap` at `status` and `store` at `off`—pushing a single scalar `SetLevel(new_level)` back to the owning service only when its tier changes.
- **Correlated RPC replies:** Preserves `PostcardHostFrame.seq: u16` all the way through the router so concurrent host tools (`baosk-monitor` watching events + CLI running `store.stats` or `cap.sample`) cleanly match replies without races.
- **Two-tier IPC transport inside the bus:** Hot/tiny notifications still use **4-word scalar IPC** (`EmitScalar`, zero `rkyv`), while structured RPC requests/responses (`<= 128 B` Postcard payloads) use a **single fixed-layout `MemoryRange` lend**—keeping every peer service free of `usb-bao1x` and free of `WireCodec` duplication!
- **Server cost:** `~56–62 KiB` (C2) / `~26–32 KiB` (C3).
- **Security nuance:** Every peer service must treat incoming callbacks from `dabao-ctl-svc` as **untrusted host input**—exposing only safe telemetry/config handlers on its `dabao-ctl` callback `SID`, never security-critical state transitions like `PresenceOutcome::Confirmed`.

#### Pattern C — Split Read-Only Telemetry vs. Privileged Control/HIL Plane

- **How it works:** Separates observability (`dabao-telemetry-svc`, Pattern A) from active/privileged control (`dabao-hil-svc` or `dabao-ctl-svc`).
- **The packaging superpower:** Because Xous detached `apps.uf2` is assembled from discrete `IniF` ELFs in `scripts/package_apps.sh`, **production builds simply omit the privileged control/HIL ELF completely!** No `#![cfg(feature = ...)]` sprawl inside 4 different services, zero dead reboot or injection paths in release binaries, and auditable binary-level proof (`dabao_flash.py verify` shows the exact ELF manifest).
- **The USB caveat on stock `xous.uf2`:** Because `usb-bao1x` exposes only **one** CDC-ACM channel (with one `serial_listener`), Pattern C cannot have *both* `dabao-telemetry-svc` and `dabao-hil-svc` simultaneously owning `/dev/ttyACM0` directly. Either:
  1. **Production** ships `dabao-telemetry-svc` (TX-only on CDC-ACM) while **Dev** swaps in `dabao-hil-svc` (bidirectional CDC-ACM, which also absorbs telemetry sink opcodes under the same `_dabao telemetry sink_` XousName!), **or**
  2. `dabao-telemetry-svc` always owns CDC-ACM framing, and dev-only `dabao-hil-svc` registers as an optional RX consumer when present—yielding a clean separation of privileges even in dev builds, at the cost of 1 extra ELF (`+44 KiB` C2 / `+16 KiB` C3).

### 3.2 `dabao-indicator-svc` — Pluggable Virtual-LED & Human Output Multiplexer

Today, LED state machines (`LedStateMachine`, `ScrollLockBlinker`, `MonitorBlinkConfig`, `SERIAL_WINK_BURST_TICKS`) are tangled inside `baosk-presence-svc`'s hardware monitor loop. Lifting them into a reusable **`dabao-indicator-svc`** gives any Dabao project a clean semantic output service:

- **Semantic API (scalar IPC, zero `rkyv`):** Callers send *intent*, not pin numbers: `SetState(Channel, Intent::{Idle, Prompt, Busy, Wink, Success, Failure, Fault})`, `SetBlinkConfig(count, on_ms, off_ms)`, `TriggerBurst(Intent, duration_ms)`.
- **Pluggable output sinks (compile-time or multi-sink fan-out):**
  - BIO WS2812 RGB (`PB5` / `BIO[5]`)
  - Plain GPIO LED (`PB5`)
  - USB HID Keyboard Scroll Lock (`usb-bao1x` once `UP-10` is fixed—isolating its 60 ms blocking `autotype_delay_ms` away from the 20 ms captouch polling loop!)
  - Serial virtual-LED emission (forwarding semantic transitions via scalar IPC to `dabao-ctl-svc` for host `baosk-monitor`)
  - Future hardware: I2C OLED status icon, piezo buzzer, or haptic motor.
- **Reusability win:** Any Dabao firmware (authenticator, wallet, SSH agent, sensor logger) wants standardized blink/color/wink feedback without re-implementing `ScrollLockBlinker` or WS2812 timing.
- **Note on BIO pin sharing:** `bio-lib` uses `IoConfigMode::Overwrite` vs `IoConfigMode::SetOnly` when two drivers share the BIO peripheral (`hardware.rs:248, 281`). If `dabao-captouch-svc` (BIO[1]) and `dabao-indicator-svc` (BIO[5] WS2812) run in **separate processes**, we must verify that `bio-server` cleanly isolates per-core/per-pin BIO claims across distinct PIDs without clobbering pin-mux masks (a great low-cost HIL check before splitting BIO inputs from BIO outputs!).

### 3.3 `dabao-captouch-svc` — Reusable BIO Captouch Sensor Service

Dabao's bare-board SE-corner pad (`PB12` / `BIO[12]`) is one of the board's signature hardware features, and tuning capacitive touch across environments (USB grounding, humidity, finger capacitance) is non-trivial. A reusable **`dabao-captouch-svc`** would own:
- BIO captouch initialization, boot calibration, and fallback averaging (`hardware.rs:487–505`).
- Idle baseline drift tracking (`update_idle_baseline`), debounce qualification, and a **damp-finger / stuck-pad watchdog** (detecting permanently elevated capacitance and re-basing safely without false-confirming).
- Runtime threshold/debounce tuning (optionally exposed to `dabao-ctl-svc` in dev/tuning builds via a separate tuning interface).
- **Dual-interface security model:**
  - **Primary consumer server (`_dabao captouch_`, `max_conns = Some(1)`):** Exclusive arm/disarm (`BeginArmed`, `Disarm`) and edge-triggered `TouchConfirmed` push to a single authorized app (`baosk-presence-svc` or directly `baosk-ctap-svc`).
  - **Optional read-only telemetry push:** Emits `CapCalibrated` / `CapSample` scalars outbound to `dabao-ctl-svc`—never accepting any "fake touch" command over the tuning channel.

### 3.4 `dabao-hil-svc` — Dev-Only Hardware-in-the-Loop & Diagnostics Service

Running automated hardware-in-the-loop (HIL) tests on a bare USB-connected Dabao currently requires compiling `hw-serial-ctl` into `baosk-ctap-svc`, `signal-serial-reboot` into `baosk-presence-svc`, `hw-slot128-verify` into `baosk-store-svc`, and `dev-auto-presence` into `baosk-presence-svc`—scattering dev hacks across **all four** production crates!

A dedicated, **dev-only `dabao-hil-svc`** (included in dev `apps.uf2`, **omitted completely** from release `apps.uf2`) consolidates every bring-up & CI primitive in one place:
1. **Clean software reboot to `boot1`:** Sole holder of `"_Suspend/resume manager_"` opcodes `7`/`8`, eliminating reboot code from `baosk-presence-svc` and `baosk-ctap-svc`.
2. **USB CDC-ACM boot/diagnostic ring buffer (solves `UP-9` on stock `xous.uf2`!):** Instead of modifying `xous-core` or colliding via `TryHookUsbMirror`, cooperating services push compact startup/fault milestones (or panic-hook snippets) into `dabao-hil-svc`'s RAM ring buffer, which dumps them on host request (`hil.log_dump`) over the same `WireCodec` framing.
3. **Heap & stack watermark inspection:** Queries cooperating services' peak stack/heap usage and `Ticktimer` uptime—invaluable when validating `ml-dsa`'s `86.5 KiB` stack frames or C2/C3 memory footprints on real hardware.
4. **Deterministic CI fault & touch injection:** In dev builds, `baosk-presence-svc` (or `baosk-crypto-svc` / `baosk-store-svc`) can optionally accept a signed/dev-feature-gated injection hook from `dabao-hil-svc` (`InjectTouch`, `InjectTrngFault`, `InjectStorageFull`) so automated pytest suites test both happy-path FIDO2 and fail-closed error handling without ever compiling `dev-auto-presence` into a production binary.

---

## 4. Security & Domain Subdivisions Specific to `le-baoski`

Beyond reusable Dabao platform services, `16–44 KiB` per service lets us evaluate finer FIDO2-specific trust boundaries inside `le-baoski`.

### 4.1 High-Value Split: Untrusted Serial RX (`dabao-ctl-svc`) vs. Trusted Physical UP (`baosk-presence-svc`)

- **Security gain:** **Very High.** Strips `usb-bao1x`, `baosk-signal` codecs, `FrameAccumulator`, host command parsing, Scroll Lock keyboard HID, and `"_Suspend/resume manager_"` reboot authority completely out of `baosk-presence-svc`.
- **Resulting `baosk-presence-svc` TCB:** Tiny, auditable process owning *only* physical touch qualification (`PB12` BIO or `PB1` GPIO), `PresenceStateMachine`, `max_conns = Some(1)` for `baosk-ctap-svc`, and one-way non-blocking scalar notifications to `dabao-ctl-svc` / `dabao-indicator-svc`. Even a full RCE in serial command parsing cannot forge `PresenceOutcome::Confirmed`.
- **Bonus Xous superpower worth exploring — Hardware-Gated Signing (`presence -> crypto` attestation):** Today, `baosk-ctap-svc` asks `baosk-presence-svc` for touch and then asks `baosk-crypto-svc` to sign; a compromised `baosk-ctap-svc` could skip `baosk-presence-svc` and call `SignEcdsa256` directly! Because `baosk-presence-svc` and `baosk-crypto-svc` are separate Xous processes, `baosk-presence-svc` could push a **single-use 128-bit UP authorization nonce** (or a direct `UpArm(window_ms)` scalar) straight to `baosk-crypto-svc` on physical touch—making silent signing without physical presence **architecturally impossible** even under total compromise of OpenSK CBOR! (Note: requires careful handling of CTAP2 silent-assertion / `up=false` probes and `makeCredential`/`getAssertion` policy rules, e.g., distinguishing UV/UP-required keys from `up=false` probes.)

### 4.2 Medium-Value Split: CTAPHID Transport (`baosk-hid-svc`) vs. OpenSK CBOR (`baosk-ctap-svc`)

- **What it isolates:** Moves `usb-bao1x` FIDO HID ownership, 64-byte packet assembly/fragmentation, CID allocation & channel locking, `CTAPHID_PING`, `CTAPHID_WINK`, `CTAPHID_CANCEL`, and `CTAPHID_KEEPALIVE` (`0xBB`) pacing into `baosk-hid-svc`, leaving `baosk-ctap-svc` strictly as a message-level CBOR processor with zero direct `usb-bao1x` handle.
- **Concrete benefits:**
  - `baosk-hid-svc` can emit deterministic `CTAPHID_KEEPALIVE` (`PROCESSING` / `UPNEEDED`) every 100 ms even while `baosk-ctap-svc` is blocked inside a slow `ML-DSA` or `ES384` signing call or RRAM compaction!
  - `CTAPHID_WINK` and `CTAPHID_PING` work cleanly without waking OpenSK, and malformed 64-byte HID frames are rejected before reaching CBOR parsing.
- **Honest OpenSK seam caveat:** Today `opensk::Ctap` owns the `CtapHid` framing state machine internally (`opensk::ctap::hid`) and expects 64-byte `HidPacket`s via `poll_hid_once`. Splitting `baosk-hid-svc` therefore has two implementation paths:
  1. **Zero-fork OpenSK path:** `baosk-hid-svc` owns `usb-bao1x` FIDO HID, handles `UP-3` blocking RX + `CTAPHID_KEEPALIVE` observation + rate-limiting, and forwards 64-byte packets over IPC to `baosk-ctap-svc` (easy, zero OpenSK fork, modest security gain).
  2. **Deep CTAPHID-decoupled path:** Extract `CtapHid` framing out of OpenSK so `baosk-hid-svc` sends reassembled CBOR messages (`<= 4 KiB` single Xous page!) to `baosk-ctap-svc` (stronger isolation + true independent keepalives, **but** requires maintaining a patch seam against upstream OpenSK).

### 4.3 High-Value Optional Split: Classical Vault (`baosk-crypto-svc`) vs. Experimental PQC (`baosk-pqc-svc`)

- **What it isolates:** Moves FIPS 204 `ML-DSA-44` / `ML-DSA-65` (and any future `SLH-DSA`) into a dedicated `baosk-pqc-svc` with its own keystore derivation domain (`"baosk-pqc-v1"`), its own `256 KiB` worker thread stack, and its own `dlmalloc` heap.
- **Why this is uniquely compelling on Xous:**
  - **Stack & heap blast-radius containment:** As measured in [`XOUS_ARCHITECTURE.md`](/docs/XOUS_ARCHITECTURE.md), `MlDsa65` seed expansion consumes **`86.52 KiB`** of stack (`~109 KiB` call stack) plus **`~118 KiB`** transient heap. If an experimental PQC crate panics, exhausts stack, or triggers an allocator bug, `baosk-crypto-svc` (holding production ES256/ES384/Ed25519 keys and hardware ComboHash MMIO) stays 100% untouched!
  - **Zero hardware MMIO conflict:** Classical `baosk-crypto-svc` keeps exclusive ownership of SCE ComboHash (`0x4002_b000`) and `Zkn` AES-256; `baosk-pqc-svc` only needs software Keccak/SHAKE + OS `"_TRNG manager_"` + `keystore` `ParBlock`.
  - **Optional ELF packaging:** Just like `dabao-hil-svc`, shipping a PQC-capable build becomes adding `baosk-pqc-svc` to `apps.uf2` instead of recompiling and re-auditing the classical crypto vault!
  - **Cost:** Only `+44 KiB` (C2) / `+16 KiB` (C3) on top of the `+40 KiB` `ml-dsa` payload itself.

### 4.4 Marginal / Deferrable Subdivisions: `baosk-attest-svc` and `baosk-uv-svc`

- **`baosk-attest-svc` (Factory / Enterprise Attestation Provisioning):**
  - *When it makes sense:* If `le-baoski` later supports factory-provisioned batch or enterprise X.509 attestation certificates where attestation private keys must be strictly inaccessible to day-to-day credential signing code (and perhaps locked behind one-time provisioning opcodes).
  - *Assessment today:* OpenSK uses self-attestation by default, and attestation signing runs only during `MakeCredential`. A separate keystore HKDF domain (`"baosk-attest-v1"`) inside `baosk-crypto-svc` achieves cryptographic separation at `0 B` extra ELF cost until real enterprise attestation provisioning is built.
- **`baosk-uv-svc` (PIN / User-Verification Policy Gatekeeper):**
  - *Assessment today:* **Not recommended.** In OpenSK, `PinUvAuthToken`, PIN retry counters, `uvToken` permissions, and `ClientPin` subcommands are deeply intertwined with `opensk::CtapState` and `Persist`. Splitting `baosk-uv-svc` out would require intrusive forks of upstream OpenSK and add round-trip IPC latency on every authenticated CTAP2 command while `baosk-ctap-svc` still parses the untrusted CBOR anyway. Better to keep PIN/UV policy inside OpenSK and—if stronger hardware enforcement is ever desired—use the direct `presence -> crypto` UP-token pattern from Section 4.1.

### 4.5 Anti-Patterns: When Splitting *Hurts* in Xous

Small per-service floors make over-fragmentation tempting. Six concrete Xous anti-patterns mark where **not** to split:

1. **Hot-loop micro-IPC:** Offloading 32-byte `LocalSha256` calls (CTAP2 `pinUvAuthParam`, HMAC, HKDF) from `baosk-ctap-svc` to `baosk-crypto-svc` would trade `12 KiB` of code for dozens of synchronous cross-process page-lend round-trips per CTAP2 request and serialize unrelated hashes behind ComboHash MMIO. Keep tiny stateless symmetric helpers local.
2. **`XousNames` startup ordering cycles:** `request_connection_blocking` deadlocks permanently if Service A blocks waiting for Service B while Service B blocks waiting for Service A (e.g., `baosk-presence-svc` blocking on `dabao-ctl-svc` to emit `BootReady`, while `dabao-ctl-svc` blocks on `baosk-presence-svc` to fetch initial status!). **Rule:** All blocking `XousNames` dependencies must form a strict **DAG**; any back-edge (telemetry push or RPC callback registration) must use non-blocking `try_connect` with lazy retry or a callback-SID registration handshake initiated by the lower-layer/leaf service.
3. **`rkyv` bloat multiplying across new IPC edges:** Deriving `rkyv` across rich multi-variant enums cost **`14.6 KiB`** in `baosk-crypto-svc` alone (`dispatch_rkyv`). If every new platform service adds `8–15 KiB` of `rkyv` glue on both client and server sides, a 7-service design silently burns `60–100 KiB` in serialization boilerplate. **Rule:** Use 4-word scalar IPC for control/events and tiny fixed-layout single-page `MemoryRange` buffers (or raw Postcard slices) for payloads.
4. **`max_conns` capability leaks & confused-deputy bugs:** Raising `baosk-presence-svc` from `max_conns = Some(1)` to `Some(2)` so `dabao-ctl-svc` can connect lets the untrusted serial control plane share the same `SID` and opcodes as `baosk-ctap-svc`! **Rule:** Never relax `max_conns = Some(1)` on a security-critical server. If a service needs a secondary telemetry or tuning channel, either (a) push outbound scalars *to* `dabao-ctl-svc`, or (b) expose a **distinct Xous server `SID`** whose handler physically cannot invoke privileged opcodes.
5. **Multi-PID debugging & `IniF` alignment friction:** Debugging crashes across 8+ PIDs is harder than 4—especially under **C3 (`immediate-abort`)**, where panics log only `Illegal instruction 0x00000000 at 0x<epc>` and require offline `llvm-addr2line` matched to the right ELF. Also remember the **`IniF` `align_off` phase-wrap trap** ([`LIBSTD_ABORT_EXPERIMENT.md`](/docs/LIBSTD_ABORT_EXPERIMENT.md)): placing an `0x0f8` ELF before an `0x0f4` ELF wastes `4,092 B` per transition, so `scripts/package_apps.sh` must sort ELFs by ascending `align_off` automatically as service count grows.
6. **SRAM & BIO resource ceilings:** While `MAX_PROCESS_COUNT = 64` leaves ample PID headroom and `.text`/`.rodata` execute XIP from RRAM, every process still consumes Sv32 page tables, 1 SRAM page for `.data`/`.bss`, a heap, and demand-paged thread stacks inside Dabao's **`2.0 MiB` SRAM** (`HW_SRAM_MEM_LEN`). Keep thread counts lean (prefer native `xous::create_thread_1`) and verify cross-PID `bio-lib` pin-mux isolation before splitting BIO captouch and BIO WS2812 into separate PIDs.

---

## 5. Four Concrete Candidate Service Topologies

All RRAM figures below include the fixed **`8.52 KiB`** dual-signed multi-ELF overhead (`768 B` Ed25519 sigblock + `3,856 B` SLH-DSA signature + `4,096 B` `XArg` page) and **full bidirectional USB signalling + Scroll Lock + CTAP HID keepalive** (`+14.5 KiB` over the `512.52 KiB` C2 / `352.52 KiB` C3 measured 4-service baselines from [`LIBSTD_ABORT_EXPERIMENT.md`](/docs/LIBSTD_ABORT_EXPERIMENT.md)). The **"Everything"** column adds `+115 KiB` more (`ed25519` `+58.6 KiB`, `ml-dsa` `+40.0 KiB` RRAM, `large-blobs-4k` + `ctap22` + `vendor-*` `~+16 KiB`). Each added `std` service is budgeted conservatively at **`+48 KiB` (C2)** (`44 KiB` floor + `~4 KiB` IPC/domain glue) and **`+20 KiB` (C3)** (`16 KiB` floor + `~4 KiB` glue).

---

### Option 1 — "Clean 5-Service" (Split Presence from Comms/Telemetry)

**Core idea:** Fix the single biggest trust-boundary smell in today's codebase with minimal disruption. Lift `SerialSignal`, `WireCodec`, `FrameAccumulator`, `ScrollLockDriver`, `HwDiagLog`, and optional `Reboot` out of `baosk-presence-svc` and `baosk-ctap-svc` into a reusable **`dabao-ctl-svc`**. `baosk-presence-svc` shrinks back to a pure physical UP root with zero `usb-bao1x` and zero untrusted RX parsing.

```mermaid
flowchart TB
  usb_os["usb-bao1x (Base Xous OS)"]
  keystore_os["keystore (Base Xous OS)"]

  usb_os <-->|"FIDO HID (PID-bound)"| ctap_svc["baosk-ctap-svc (OpenSK CBOR + Keepalive)"]
  usb_os <-->|"CDC-ACM + KBD HID"| ctl_svc["dabao-ctl-svc (Reusable Postcard-RPC / Telemetry / Blink / HIL)"]

  ctap_svc -->|"IPC max_conns=1"| store_svc["baosk-store-svc (RRAM 44 KiB + WrapKey)"]
  ctap_svc -->|"IPC max_conns=1"| crypto_svc["baosk-crypto-svc (ECC / Ed25519 / Zkn / ComboHash)"]
  ctap_svc <-->|"max_conns=1 + local SID"| pres_svc["baosk-presence-svc (Trusted Physical UP Only: PB12 / GPIO)"]

  store_svc -->|"ParBlock + App Slots"| keystore_os
  crypto_svc -->|"ParBlock Domain Key"| keystore_os

  pres_svc -.->|"Scalar IPC (UP events / CapSample)"| ctl_svc
  store_svc -.->|"Scalar IPC (StorageError / Stats)"| ctl_svc
  crypto_svc -.->|"Scalar IPC (TrngFault)"| ctl_svc
  ctap_svc -.->|"Scalar IPC (Keepalive / Status)"| ctl_svc
```

- **RRAM Estimate (5 ELFs):**
  - *Baseline + Full Signal:* **`~575 KiB` (C2)** / **`~387 KiB` (C3)**
  - *With Everything (`ed25519` + `ml-dsa` + `ctap22` + `large-blobs-4k`):* **`~690 KiB` (C2)** / **`~502 KiB` (C3)**
  - *Stock `872.75 KiB` Free (Baseline / Everything):* **`+298 KiB` / `+183 KiB` (C2)**; **`+486 KiB` / `+371 KiB` (C3)**
  - *`xous-core-rram` `1,896.75 KiB` Free (Everything):* **`+1,207 KiB` (C2)** / **`+1,395 KiB` (C3)**
- **Why choose it:** Highest security-per-kilobyte improvement; zero OpenSK changes; eliminates CDC-ACM listener conflict (`hw-serial-ctl` vs `signal-serial-rx`); unlocks `FaultCode::TrngFault` and `FaultCode::StorageError` across all services; fits comfortably inside stock `xous.uf2` even with *every* crypto feature enabled on C2.

---

### Option 2 — "Platform + App 6-Service" (Reusable Dabao Platform Layer)

**Core idea:** Establish a clean two-layer architecture where **reusable Dabao platform services** (`dabao-ctl-svc` + `dabao-indicator-svc`) sit alongside **FIDO2 domain services** (`baosk-presence-svc` + `baosk-store-svc` + `baosk-crypto-svc` + `baosk-ctap-svc`). Physical output actuation (WS2812, GPIO LED, Scroll Lock `UP-10` 60 ms blocking toggles, future OLED/buzzer) is completely decoupled from touch sensing and from FIDO2 logic.

```mermaid
flowchart TB
  usb_os["usb-bao1x (Base Xous OS)"]
  keystore_os["keystore (Base Xous OS)"]

  subgraph Platform["Reusable Dabao Platform Layer"]
    ctl_svc["dabao-ctl-svc (Postcard-RPC Bus + Telemetry Sink + Dev Reboot)"]
    ind_svc["dabao-indicator-svc (WS2812 / GPIO LED / ScrollLock / Virtual-LED)"]
  end

  subgraph App["le-baoski FIDO2 Domain Services"]
    ctap_svc["baosk-ctap-svc (OpenSK CBOR + FIDO HID)"]
    pres_svc["baosk-presence-svc (Trusted Physical UP Input Only)"]
    store_svc["baosk-store-svc (RRAM 44 KiB + EncryptedPersist)"]
    crypto_svc["baosk-crypto-svc (Keys + Zkn + ComboHash + TRNG)"]
  end

  usb_os <-->|"FIDO HID"| ctap_svc
  usb_os <-->|"CDC-ACM"| ctl_svc
  ind_svc -->|"KBD HID ScrollLock"| usb_os

  ctap_svc -->|"IPC max_conns=1"| store_svc
  ctap_svc -->|"IPC max_conns=1"| crypto_svc
  ctap_svc <-->|"max_conns=1 + local SID"| pres_svc

  pres_svc -->|"Scalar Semantic Intent"| ind_svc
  ctap_svc -->|"Scalar Wink / Busy"| ind_svc
  ind_svc -.->|"Scalar Virtual-LED"| ctl_svc
  pres_svc -.->|"Scalar CapSample / UP"| ctl_svc
  store_svc -.->|"Scalar Faults"| ctl_svc
  crypto_svc -.->|"Scalar Faults"| ctl_svc

  store_svc --> keystore_os
  crypto_svc --> keystore_os
```

- **RRAM Estimate (6 ELFs):**
  - *Baseline + Full Signal:* **`~623 KiB` (C2)** / **`~407 KiB` (C3)**
  - *With Everything:* **`~738 KiB` (C2)** / **`~522 KiB` (C3)**
  - *Stock `872.75 KiB` Free (Baseline / Everything):* **`+250 KiB` / `+135 KiB` (C2)**; **`+466 KiB` / `+351 KiB` (C3)**
  - *`xous-core-rram` `1,896.75 KiB` Free (Everything):* **`+1,159 KiB` (C2)** / **`+1,375 KiB` (C3)**
- **Why choose it:** Cleanest conceptual split between reusable Dabao infrastructure and FIDO2 application logic; keeps blocking 60 ms Scroll Lock HID calls off the 20 ms captouch monitor thread; still fits *Everything* inside stock `xous.uf2` under C2 (`+135 KiB` free). *Watch-out:* verify cross-PID `bio-lib` pin sharing if using BIO captouch (`PB1`) alongside BIO WS2812 (`PB5`).

---

### Option 3 — "Max-Isolation 7–8 Service" (Defense-in-Depth + PQC Sandbox + Dev HIL)

**Core idea:** Push Xous microkernel compartmentalization to its logical defense-in-depth limit. Splits USB CTAPHID framing (`baosk-hid-svc`) from OpenSK CBOR (`baosk-ctap-svc`), quarantines experimental large-stack PQC (`baosk-pqc-svc`) from classical keys (`baosk-crypto-svc`), and adds a **dev-only 9th ELF (`dabao-hil-svc`)** that vanishes completely in production builds.

```mermaid
flowchart TB
  usb_os["usb-bao1x (Base Xous OS)"]
  keystore_os["keystore (Base Xous OS)"]

  subgraph Edge["Untrusted USB & Platform Edge"]
    hid_svc["baosk-hid-svc (CTAPHID Framing, CID, Keepalive, Cancel)"]
    ctl_svc["dabao-ctl-svc (Read-Only Telemetry / Postcard-RPC)"]
    ind_svc["dabao-indicator-svc (WS2812 / GPIO / ScrollLock)"]
    hil_svc["dabao-hil-svc (Dev-Only: Reboot, Log Ring, Fault Inject)"]
  end

  subgraph Core["Protocol & Trusted Vaults"]
    ctap_svc["baosk-ctap-svc (OpenSK CBOR Policy Engine Only)"]
    pres_svc["baosk-presence-svc (Trusted Physical UP Root)"]
    store_svc["baosk-store-svc (RRAM 44 KiB + WrapKey)"]
    crypto_svc["baosk-crypto-svc (Classical ECC / Ed25519 / Zkn / ComboHash)"]
    pqc_svc["baosk-pqc-svc (ML-DSA-44/65 Sandbox, 256 KiB Stack)"]
  end

  usb_os <-->|"FIDO HID 64B"| hid_svc
  usb_os <-->|"CDC-ACM"| ctl_svc
  ind_svc -->|"KBD HID"| usb_os

  hid_svc <-->|"Message / Packet IPC"| ctap_svc
  ctap_svc -->|"max_conns=1"| store_svc
  ctap_svc -->|"max_conns=1"| crypto_svc
  ctap_svc -->|"max_conns=1"| pqc_svc
  ctap_svc <-->|"max_conns=1 + SID"| pres_svc
  pres_svc -.->|"Optional Direct UP Token"| crypto_svc

  hid_svc -->|"Wink / Keepalive"| ind_svc
  pres_svc -->|"Prompt / Outcome"| ind_svc
  ctl_svc -.->|"Dev RX Hook"| hil_svc

  store_svc --> keystore_os
  crypto_svc --> keystore_os
  pqc_svc --> keystore_os
```

- **RRAM Estimate (7–8 Production ELFs + Optional 9th Dev ELF):**
  - *7-Service (no `pqc`, baseline + full signal):* **`~671 KiB` (C2, `+202 KiB` stock)** / **`~427 KiB` (C3, `+446 KiB` stock)**
  - *8-Service (`+ baosk-pqc-svc` w/ `ml-dsa` + full signal):* **`~759 KiB` (C2, `+114 KiB` stock)** / **`~487 KiB` (C3, `+386 KiB` stock)**
  - *8-Service + Everything (`+ ed25519` + `ctap22` + `large-blobs-4k`):* **`~834 KiB` (C2, `+39 KiB` stock — tight!)** / **`~562 KiB` (C3, `+311 KiB` stock)**
  - *8-Service + Everything + Dev `dabao-hil-svc` (9 ELFs):* **`~882 KiB` (C2 — overflows stock by `~9 KiB`; fits `xous-core-rram` with `+1,015 KiB` free!)** / **`~582 KiB` (C3 — fits stock with `+291 KiB` free!)**
- **Why choose it:** Strongest possible microkernel isolation; isolates PQC stack/heap risk completely; makes `dabao-hil-svc` and `baosk-pqc-svc` cleanly composable packaging units; shines on **C3** or **`xous-core-rram`** (`1,896.75 KiB`). *Tradeoff:* highest IPC/startup complexity, and deep `baosk-hid-svc` extraction requires touching OpenSK's `CtapHid` boundary.

---

### Option 4 — "Hybrid `#![no_std]` Edge + `std` Core"

**Core idea:** Keep services that need `alloc`, `opensk`, `usb-bao1x`, or `bio-lib` in **C2 `std`** (`44 KiB` floor, full formatted panics), while writing ultra-thin, pure-MMIO / raw-SID edge services in **`#![no_std]` `#![no_main]`** (`4–8 KiB` each, listed *first* in `IniF` order so `0x0f4 -> 0x0f8` costs only `4 B`).

```mermaid
flowchart TB
  usb_os["usb-bao1x (Base Xous OS)"]
  iox_mmio["Dabao IOX / GPIO MMIO"]

  subgraph NoStdEdge["#![no_std] Hardware Edge (4-8 KiB each, IniF-first)"]
    pres_nostd["baosk-presence-gpio (#![no_std] PB1 Button + Raw SID)"]
    ind_nostd["dabao-indicator-gpio (#![no_std] PB5 LED + Raw SID)"]
  end

  subgraph StdCore["C2 std Core (Full Panic Strings + OS Clients)"]
    ctl_svc["dabao-ctl-svc (CDC-ACM + WireCodec + ScrollLock)"]
    ctap_svc["baosk-ctap-svc (OpenSK CBOR + FIDO HID)"]
    store_svc["baosk-store-svc (RRAM 44 KiB + EncryptedPersist)"]
    crypto_svc["baosk-crypto-svc (ECC / Ed25519 / ML-DSA / Zkn / ComboHash)"]
  end

  iox_mmio <-->|"Direct MMIO / Raw Syscall"| pres_nostd
  iox_mmio <-->|"Direct MMIO / Raw Syscall"| ind_nostd
  usb_os <-->|"FIDO HID"| ctap_svc
  usb_os <-->|"CDC-ACM + KBD HID"| ctl_svc

  ctap_svc <-->|"Raw Scalar IPC"| pres_nostd
  ctap_svc -->|"Raw Scalar IPC"| ind_nostd
  ctap_svc -->|"IPC max_conns=1"| store_svc
  ctap_svc -->|"IPC max_conns=1"| crypto_svc
  pres_nostd -.->|"Raw Scalar Telemetry"| ctl_svc
```

- **RRAM Estimate (6 ELFs: 4 C2 `std` + 2 `#![no_std]` Edge):**
  - *Baseline + Full Signal:* **`~543 KiB` (C2 core + `no_std` edge, `+330 KiB` stock free)** — saves `~80 KiB` vs pure-C2 Option 2 (`~623 KiB`)!
  - *With Everything:* **`~658 KiB` (`+215 KiB` stock free / `+1,239 KiB` `xous-core-rram`)**
- **Honest Xous reality check:** As verified in [`XOUS_PACKAGING_ANALYSIS.md`](/docs/XOUS_PACKAGING_ANALYSIS.md), `xous-api-names`, `xous-api-ticktimer`, `usb-bao1x`, and `bio-lib` all hard-depend on `std` + `rkyv`. Therefore:
  - `#![no_std]` works cleanly for **pure GPIO/MMIO** edge daemons speaking raw well-known 128-bit SIDs (or raw `xous::send_message` to `b"xous-name-server"` and `"ticktimer-server"`).
  - It **cannot** directly use `bio-lib` (`PB12` bare-board captouch) or `usb-bao1x` without re-implementing BIO firmware loading or `rkyv 0.8` wire frames by hand.
  - Under **C3** (`16 KiB` `std` floor), the savings over `std` shrink to just `~8–12 KiB` per service—making Option 4 mainly attractive if we stay on **C2** (wanting full panic strings in core services) *and* ship a pure-GPIO hardware carrier board.

---

## 6. Side-by-Side Tradeoff Matrix

| Dimension | Today (4-ELF) | Option 1: Clean 5-Svc | Option 2: Platform+App 6-Svc | Option 3: Max-Iso 8-Svc (+HIL) | Option 4: Hybrid `no_std`+`std` |
| --- | :---: | :---: | :---: | :---: | :---: |
| **ELF Count (Prod / Dev)** | 4 / 4 | 5 / 5 | 6 / 6 | 8 / 9 | 6 / 6 |
| **RRAM C2 (Base + Full Sig)** | `~527 KiB` | **`~575 KiB`** | **`~623 KiB`** | `~759 KiB` *(incl. ml-dsa)* | **`~543 KiB`** |
| **RRAM C2 (Everything)** | `~642 KiB` | **`~690 KiB`** | **`~738 KiB`** | `~834 KiB` *(9-ELF: `~882`)* | **`~658 KiB`** |
| **RRAM C3 (Everything)** | `~482 KiB` | **`~502 KiB`** | **`~522 KiB`** | **`~562 KiB`** *(9-ELF: `~582`)* | `~494 KiB` |
| **Fits Stock `872.75 KiB` w/ Everything?** | Yes (C2/C3) | **Yes (C2 `+183`, C3 `+371`)** | **Yes (C2 `+135`, C3 `+351`)** | Tight C2 (`+39`), **Yes C3 (`+311`)** | **Yes (C2 `+215`)** |
| **Fits `xous-core-rram` `1,896.75 KiB`?** | Easily | **Easily (`+1.2 MiB`)** | **Easily (`+1.16 MiB`)** | **Easily (`+1.0 MiB` even 9-ELF)** | **Easily (`+1.2 MiB`)** |
| **UP Isolated from Serial RX?** | **No** (shared PID!) | **Yes** | **Yes** | **Yes** | **Yes** |
| **Blocking ScrollLock Off Touch Loop?** | No | **Yes** | **Yes** | **Yes** | **Yes** |
| **PQC Stack/Heap Isolated from ECC?** | No | No | No | **Yes** | No |
| **Reusability Across Dabao Projects** | Low (FIDO-coupled) | **High** (`dabao-ctl`) | **Very High** (`ctl` + `indicator`) | **Very High** (`ctl` + `ind` + `hil`) | Medium (GPIO-only edge) |
| **OpenSK Upstream Fork Friction** | Zero | **Zero** | **Zero** | Low (64B proxy) to High (CBOR split) | **Zero** |
| **IPC & Startup DAG Complexity** | Low | **Low–Medium** | Medium (check BIO split) | High (8–9 PIDs, DAG discipline) | High (hand-rolled `no_std` IPC) |
| **Works on Stock `PB12` Bare Dabao?** | Yes | **Yes** | **Yes** | **Yes** | Needs `std` for `bio-lib` |

---

## 7. Open Questions for the Operator

Before designing any IPC schema or moving code, five directional choices will determine which path fits your goals best:

1. **Stock `xous.uf2` first, or `xous-core-rram` (`1,896.75 KiB`) as the primary target?**
   - Under C2, Options 1 and 2 fit *Everything* inside stock `872.75 KiB` with `135–183 KiB` to spare. Do you want stock upstream-signed `xous.uf2` compatibility to remain a hard invariant (favoring C2 + Options 1–2, or C3 + Option 3), or are you planning to run `xous-core-rram` as your daily OS (which also lets us fix `UP-10` Scroll Lock and add a custom vendor HID `0xFF00` control interface alongside FIDO HID)?
2. **Which `dabao-ctl-svc` pattern excites you most: Pattern A (TX-only scalar sink), Pattern B (bidirectional Postcard-RPC service bus), or Pattern C (split read-only telemetry vs. dev-only `dabao-hil-svc`)?**
   - Pattern B (`dabao-ctl-svc` with `cap.*`, `blink.*`, `ctap.*`, `store.*`, `sys.*` namespaces + seq-correlated Postcard-RPC) is the richest reusable Dabao primitive, while Pattern C gives the cleanest production/dev security boundary via ELF omission. (Note: they compose nicely—a shared `dabao-wire` codec + production TX-only sink ELF vs. dev bidirectional RPC+HIL ELF!)
3. **Should reusable Dabao services live as workspace crates inside `le-baoski` first, or be designed for extraction into a standalone `dabao-services` repo?**
   - Keeping them in `le-baoski/services/dabao-*` first lets us iterate rapidly on real hardware while enforcing zero `baosk-*` imports inside `dabao-*` crates so extraction later is a clean move.
4. **How important is hardware-enforced UP-to-Crypto authorization (`presence -> crypto` direct UP token) or PQC sandboxing (`baosk-pqc-svc`) right now?**
   - Direct `presence -> crypto` authorization raises Xous's security story well beyond standard monolithic authenticators, while `baosk-pqc-svc` directly solves the `ML-DSA-65` `86.5 KiB` stack-safety tension without risking classical keys.
5. **On `baosk-hid-svc`: worth the OpenSK seam, or keep CTAPHID inside `baosk-ctap-svc`?**
   - Keeping CTAPHID in `baosk-ctap-svc` (Options 1 & 2) preserves zero OpenSK patches; splitting `baosk-hid-svc` only pays its largest dividend if we decouple `CtapHid` from `CtapState` (or if an upcoming OpenSK upgrade already makes that seam cleaner).

---

## 8. Recommended Lowest-Regret Next Prototype (Proposal)

If we want maximum immediate security cleanup, ecosystem reusability, and empirical evidence with minimal risk, **Option 1 ("Clean 5-Service") structured as a stepping stone to Option 2** is the sharpest first prototype:

1. **Gate 0 (Prerequisite):** Run one physical Dabao HIL boot + `ctap_verify.py` pass on a **C2 (`-Z build-std=std,panic_abort -Z build-std-features=optimize_for_size`)** 4-service `apps.uf2` to promote C2 from offline-verified to hardware-verified.
2. **Prototype 1 (`dabao-ctl-svc`, Option 1):**
   - Split generic framing (`FrameAccumulator`, `PostcardCodec`/`KvCodec`/`JsonlCodec` generic envelopes with `seq` + `ns_id`) from FIDO-specific event schemas.
   - Move `SerialSignal`, `ScrollLockDriver`, `hw-serial-ctl` (`HwDiagLog`), and dev-only `Reboot` into `services/dabao-ctl-svc` (zero `baosk-*` crate dependencies!).
   - Strip `usb-bao1x`, `baosk-signal`, `scroll_lock.rs`, and `"_Suspend/resume manager_"` out of `baosk-presence-svc`, restoring `baosk-presence-svc` to a pure physical UP TCB with `max_conns = Some(1)`.
   - Wire non-blocking scalar telemetry (`EmitScalar`) from `presence`, `store`, `crypto`, and `ctap` into `dabao-ctl-svc` (resolving `FaultCode::TrngFault` and `FaultCode::StorageError` and deleting the competing `hw-serial-ctl` CDC-ACM listener!).
3. **Optional Follow-On Experiments (Once Option 1 Is Proven on Hardware):**
   - Test cross-PID `bio-lib` pin sharing (`BIO[1]` captouch + `BIO[5]` WS2812) to validate **Option 2's `dabao-indicator-svc`** split.
   - Prototype **dev-only `dabao-hil-svc`** (ELF-omission security model + USB boot-log ring buffer for `UP-9`) and/or **`baosk-pqc-svc`** (quarantining `ml-dsa`'s `256 KiB` stack away from classical keys) once PQC OpenSK integration advances.
