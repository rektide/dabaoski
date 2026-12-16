# `dabaoski-signal`

Zero-cost-when-disabled `#![no_std]` USB CDC-ACM serial signalling, tiered telemetry, captouch tuning, and runtime configuration protocol for `Dabaoski`.

## Unified `WireCodec` & `FrameAccumulator` Architecture

Device (`dabaoski-presence-svc`) and host (`dabaoski-monitor`) share one `no_std` framing/codec contract in `dabaoski_signal::wire`:

- **`WireCodec` trait** (`NAME`, `FORMAT`, `DELIMITER`, `IS_BINARY`, `MAX_FRAME_LEN`, `encode_event`, `decode_event`, `encode_cmd`, `decode_cmd`):
  - `decode_cmd` returns `Ok(None)` for empty/whitespace-only text lines (`\n`, `\r\n`) and empty `0x00` COBS resync frames so both text and binary transports resynchronize cleanly without emitting spurious `unknown_cmd` / `decode_error` replies.
- **`FrameAccumulator<const N: usize>`**:
  - Incremental delimiter-based framing (`FrameAccumulator::for_codec::<C>()`) shared identically by embedded USB RX (`usb-bao1x::serial_wait_binary()`) and Linux host `termios` RX (`dabaoski-monitor`).
  - Handles arbitrary USB/TTY chunk boundaries, concatenated frames, empty resync delimiters, and oversized-frame discard/resync.

## Compile-Time Telemetry Ceiling (`SignalLevel`)

| Feature | `MAX_LEVEL` | What Is Compiled |
| --- | --- | --- |
| *(none)* | `Off (0)` | Zero signalling code; `level_compiled(...)` evaluates to `false` for all non-`Off` levels |
| `level-status` | `Status (1)` | Virtual-LED status transitions (`BootReady`, `UpPrompt`, `UpConfirmed`, `UpDeclined`, `UpCancelled`, `Wink`, `Fault`) |
| `level-telemetry` | `Telemetry (2)` | Operational non-PII snapshots (`StatusSnapshot`, `LevelInfo`, `BlinkInfo`, `Ack`, `Err`, `Pong`) |
| `level-tuning` | `Tuning (3)` | Live captouch calibration & raw sample stream (`CapCalibrated`, `CapSample`) |

`RuntimeSignalConfig::new()` initializes the active runtime level to **`SignalLevel::Status.min(MAX_LEVEL)`** (not `MAX_LEVEL`) and `BlinkConfig::DEFAULT_UP_PROMPT`, so devices boot cleanly with status events and one-shot `CapCalibrated` summaries without flooding the serial buffer with periodic idle `CapSample` frames until the host explicitly requests `level tuning`.

## Compile-Time Selectable Wire Encodings

Enable only ONE wire feature on embedded targets (or single-codec host builds) so unused codecs and dependencies are never compiled or linked:

1. **`wire-jsonl` (`JsonlCodec`)** — Zero-alloc `core::fmt::Write` compact JSONL outbound (`{"ev":"up_prompt","t":1234}\n`), concise/KV text commands inbound (`ping`, `status`, `cap`, `level [off|status|telemetry|tuning]`, `blink [<count> <on_ms> <off_ms>]`, `wink`, `reboot`). Zero external crate dependencies (`serde` / `postcard` / `cobs` not compiled).
2. **`wire-kv` (`KvCodec`)** — Symmetric bidirectional `verb [name] key=val` text protocol (`ev up_prompt t=1234\n`, `ok level=tuning max=tuning t=1234\n`, `err code=unknown_cmd t=1234\n`). Zero external crate dependencies.
3. **`wire-postcard` (`PostcardCodec`)** — Compact binary `postcard` + COBS (`0x00`-delimited) framing over `PostcardDeviceFrame` and `PostcardHostFrame`.

## Testing

```bash
cargo test --offline -p dabaoski-signal
cargo test --offline -p dabaoski-signal --no-default-features
cargo test --offline -p dabaoski-signal --no-default-features --features level-status,wire-jsonl
cargo test --offline -p dabaoski-signal --no-default-features --features level-telemetry,wire-kv
cargo test --offline -p dabaoski-signal --no-default-features --features level-tuning,wire-postcard
```
