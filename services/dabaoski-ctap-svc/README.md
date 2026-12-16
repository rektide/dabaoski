# `dabaoski-ctap-svc` — Xous CTAP2 Protocol Service

`dabaoski-ctap-svc` is the Xous process that owns the `usb-bao1x` FIDO HID interface (PID-bound by `usb-bao1x`) and hosts the OpenSK CTAP2 protocol engine (`opensk::Ctap<DabaoskiEnv>`).

Instead of directly accessing RRAM slots or GPIO/BIO pins, `dabaoski-ctap-svc` consumes sibling Xous services over IPC:
- `usb-bao1x` — raw 64-byte FIDO HID reports (`u2f_wait_incoming*`, `u2f_send`)
- `dabaoski-store-svc` (`StoreClient`) — RRAM KV persistence (`_baosk rram kv store_`)
- `dabaoski-presence-svc` (`PresenceClient`) — physical user presence & wink LED (`_baosk user presence_`)
- `bao1x-hal-service` — hardware TRNG (`_TRNG manager_`) and `Hal::reset_reason()`
- `xous-ticktimer` — monotonic millisecond timers

## Build & Package

See [`services/README.md`](../README.md) for building all three Xous services together and packaging them into a single `apps.uf2` via `xous-app-uf2 --elf ...`.

> **Toolkit Auto-Install:** `build.rs` (ported from `bunnie/dabao-console/build.rs`) ensures the matching `riscv32imac-unknown-xous-elf` sysroot is installed. Set `SKIP_TOOLKIT_INSTALL=1` to skip or `REINSTALL_TOOLKIT=1` to force reinstall.
