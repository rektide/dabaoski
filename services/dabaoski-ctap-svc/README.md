<!--
---
type: Reference
title: Dabaoski CTAP service
description: HID ownership, authentication policy and IPC clients in the CTAP worker.
resource: /services/dabaoski-ctap-svc/README.md
status: active
updated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - { resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI", title: "Update delegated HID and signing service boundaries" }
  - { resource: /services/dabaoski-ctap-svc/src/main.rs, title: "CTAP worker and client connections" }
---
-->

# `dabaoski-ctap-svc` — Xous CTAP2 Protocol Service

`dabaoski-ctap-svc` hosts the OpenSK CTAP 2.1 protocol engine. It applies
credential and verification policy and asks the vault to sign by handle.

Instead of directly accessing RRAM slots or GPIO/BIO pins, `dabaoski-ctap-svc` consumes sibling Xous services over IPC:
- `dabaoski-hid-svc` — incoming and outgoing 64-byte reports in the default and seven-process builds. Only `4elf` accesses `usb-bao1x` directly.
- `dabaoski-crypto-svc` — ES256, ES384, Ed25519 and checked entropy
- `dabaoski-store-svc` (`StoreClient`) — RRAM KV persistence (`_baosk rram kv store_`)
- `dabaoski-presence-svc` (`PresenceClient`) — physical user presence & wink LED (`_baosk user presence_`)
- `bao1x-hal-service` — `Hal::reset_reason()`
- `xous-ticktimer` — monotonic millisecond timers

The `opt3-pqc` image also includes the experimental `dabaoski-pqc-svc`.
The CTAP service leaves its connection available for a local IPC client
and does not advertise ML-DSA as a credential algorithm.

## Build & Package

Use the [firmware builder and packager](../README.md#build-and-package)
for a complete image. The crate's own `ctap-bringup` default is for INIT
and PING diagnostics; the firmware builder explicitly disables it.

> **Toolkit Auto-Install:** `build.rs` (ported from `bunnie/dabao-console/build.rs`) ensures the matching `riscv32imac-unknown-xous-elf` sysroot is installed. Set `SKIP_TOOLKIT_INSTALL=1` to skip or `REINSTALL_TOOLKIT=1` to force reinstall.
