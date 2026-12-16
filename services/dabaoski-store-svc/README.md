# `dabaoski-store-svc` — Xous RRAM Key-Value Storage Service

`dabaoski-store-svc` is a Xous service crate providing both:
- **Server (`src/main.rs`):** Registers `"_baosk rram kv store_"` with `xous-names` (`max_conns = Some(1)`), exclusively manages Dabao RRAM application slots `128..1536` (44 KiB) via `keystore::Keystore`, and handles `dabaoski_store::api::StoreOpcode` IPC requests.
- **Client (`src/lib.rs`):** `StoreClient` used by `dabaoski-ctap-svc` to satisfy `opensk::api::persist::Persist` over Xous IPC.

See [`crates/dabaoski-store/README.md`](../../crates/dabaoski-store/README.md) for the RRAM slot map, `wasefire-store` vs. custom log trade-offs, and at-rest encryption design.
