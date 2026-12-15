# `baosk-signal`

Zero-cost-when-disabled `#![no_std]` USB CDC-ACM serial signalling, tiered telemetry, captouch tuning, and runtime configuration protocol for `le-baoski`.

## Compile-Time Telemetry Ceiling (`SignalLevel`)

| Feature | `MAX_LEVEL` | What Is Compiled |
| --- | --- | --- |
| *(none)* | `Off (0)` | Zero signalling code; `level_compiled(...)` evaluates to `false` for all non-`Off` levels |
| `level-status` | `Status (1)` | Virtual-LED status transitions (`BootReady`, `UpPrompt`, `UpConfirmed`, `UpDeclined`, `UpCancelled`, `Wink`, `Fault`) |
| `level-telemetry` | `Telemetry (2)` | Operational non-PII snapshots (`StatusSnapshot`, `LevelInfo`, `BlinkInfo`, `Ack`, `Err`, `Pong`) |
| `level-tuning` | `Tuning (3)` | Live captouch calibration & raw sample stream (`CapCalibrated`, `CapSample`) |

`RuntimeSignalConfig` tracks the active runtime `SignalLevel` (clamped to `MAX_LEVEL`) and validated `BlinkConfig { count, on_ms, off_ms }` (`on_ms`/`off_ms` clamped to `20..=5000`; `count == 0` blinks continuously while active, `count > 0` runs `count` cycles).

## Compile-Time Selectable Wire Encodings

Enable only ONE wire feature on embedded targets so unused codecs are never linked:

1. **`wire-jsonl`** — Zero-alloc `core::fmt::Write` compact JSONL outbound (`{"ev":"up_prompt","t":1234}\n`, `{"ev":"cap","pin":12,"raw":142,"base":128,"d":14,"thr":5,"touch":true,"t":1254}\n`), concise/KV text commands inbound (`ping`, `status`, `cap`, `level [off|status|telemetry|tuning]`, `blink [<count> <on_ms> <off_ms>]`, `wink`, `reboot`). No `serde_json` dependency.
2. **`wire-kv`** — Symmetric bidirectional `verb [name] key=val` text protocol (`ev up_prompt t=1234\n`, `ok level=tuning max=tuning t=1234\n`, `ok blink count=3 on_ms=120 off_ms=240 t=1234\n`, `err code=unknown_cmd t=1234\n`), with zero-alloc encoder and decoder.
3. **`wire-postcard`** — Compact binary `postcard` + COBS (`0x00`-delimited) framing over `PostcardDeviceFrame` and `PostcardHostFrame`, plus a streaming `CobsAccumulator<N>` for raw binary serial RX (`usb-bao1x::serial_wait_binary()`).

## Testing

```bash
cargo test --offline -p baosk-signal
cargo test --offline -p baosk-signal --no-default-features
cargo test --offline -p baosk-signal --no-default-features --features level-status,wire-jsonl
cargo test --offline -p baosk-signal --no-default-features --features level-telemetry,wire-kv
cargo test --offline -p baosk-signal --no-default-features --features level-tuning,wire-postcard
```
