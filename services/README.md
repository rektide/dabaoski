<!--
---
type: Guide
title: Dabaoski firmware services
description: Process ownership, build choices and the path of a FIDO request.
resource: /services/README.md
status: active
generated: { by: "model:openai/gpt-6.3-astra", at: 2026-12-16 }
sources:
  - { resource: "opencode://ses_d834a88f1ffeJYlFQWxldy38OI", title: "Service map and verified packaging defaults" }
  - { resource: /scripts/service_topology.sh, title: "Shared service membership" }
  - { resource: /scripts/build_services.sh, title: "Board and feature selection" }
  - { resource: /services/dabaoski-ctap-svc/src/main.rs, title: "Authenticator clients, USB and presence events" }
  - { resource: /design/service-decomposition/option3-report.gem4n.md, title: "Interprocess communication and isolation" }
---
-->

# Dabaoski firmware services

The standard build packages **eight application processes** into `apps.uf2`.
Each runs in a separate MMU address space. The platform USB driver and
keystore already run in the base Xous image. They aren't part of that count.

## Service topology

```mermaid
flowchart LR
    host["Browser or SSH"] <-->|FIDO HID| hid["dabaoski-hid-svc"]
    hid <-->|64-byte reports| ctap["dabaoski-ctap-svc"]
    ctap <-->|check / outcome| presence["dabaoski-presence-svc"]
    ctap <-->|credential records| store["dabaoski-store-svc"]
    ctap <-->|handle / signature| crypto["dabaoski-crypto-svc"]
    local["Local IPC client"] -.->|ML-DSA operations| pqc["dabaoski-pqc-svc"]
    presence -->|prompts| indicator["dabao-indicator-svc"]
    indicator -->|virtual LED| control["dabao-ctl-svc"]
    control <-->|settings / samples| presence
    control <-->|Postcard over USB serial| desktop["Desktop apps"]
```

**Authentication.** The [CTAP worker](dabaoski-ctap-svc/src/main.rs) combines
USB packets and [presence events](dabaoski-presence-svc/src/main.rs) in one
queue. During a touch check, a cancel packet can arrive before the tap.
The [serial tuning channel](dabaoski-presence-svc/src/delegated.rs) can set
thresholds and request samples, but has no operation to approve the check.

**Signing.** The [signing client](dabaoski-crypto-svc/src/lib.rs) lends the
vault a page containing a wrapped handle and message. The vault unwraps the
key in its own memory and writes the signature back to the page. Its
[hardware hash engine](dabaoski-xous-sha2/README.md) and wrapping key stay
outside the protocol parser. The [store](dabaoski-store-svc/README.md)
encrypts records with a different chip-derived key.

**Post-quantum work.** The [ML-DSA service](dabaoski-pqc-svc/src/main.rs)
provides FIPS 204 key generation and signing to a [local IPC client](dabaoski-pqc-svc/src/lib.rs).
The service accepts one named connection. CTAP leaves it available for
the consuming process. `MakeCredential` and `GetAssertion` use the
classical vault. The host sees ES256, ES384 and Ed25519.

## Build and package

Run both commands from the repository root after [toolchain setup](../docs/BUILD_AND_FLASH.md):

```sh
./scripts/build_services.sh
./scripts/package_apps.sh --xous-core /path/to/xous-core
```

The [shared service list](../scripts/service_topology.sh) controls both
commands. If selecting a different topology, pass it to **both**:

| `--topology` | What changes |
| --- | --- |
| `opt3-pqc` (default) | All eight services above, with Postcard + COBS feedback and tuning. |
| `opt3` | Seven services. Omits the ML-DSA vault. |
| `4elf` | Authenticator, presence, signing vault and store. CTAP handles HID directly; serial is off unless enabled on the presence service. |

The [packager checks the build record](../docs/BUILD_AND_FLASH.md#5-package-the-firmware)
before signing so stale executables from another topology cannot silently
join the image. Rebuild when switching service sets.

The [feature guide](../docs/FEATURES.md) covers build switches and custom
recipes. For the previous size experiments, see [packaging measurements](../docs/BUILD_AND_FLASH.md#4-measured-sizes--dabao-872-kib-app_rram_len-budget-analysis).

`dabaoski-*` names the authenticator packages; `dabao-*` names the reusable
board services. Service lookup strings, keystore domains and persisted
encodings keep their original values for compatibility.
