# `dabaoski-monitor`

Host Rust USB CDC-ACM serial reader, virtual-LED monitor, live captouch tuner, and control CLI for `Dabaoski`.

- Built on the shared `dabaoski_signal::wire::{WireCodec, FrameAccumulator}` driver contract used identically by the device (`dabaoski-presence-svc`).
- Compiles either with **all 3 wire codecs** (`default`: `wire-jsonl`, `wire-kv`, `wire-postcard` with `--wire auto` auto-detection) **or with a single wire codec** (completely eliminating unused codecs and crates — JSONL-only and KV-only builds do not even compile `postcard`, `cobs`, or `serde`).
- Uses Linux `termios` via `libc` (115200 8N1 raw mode, zero `libudev` C dependency), auto-discovers `/dev/serial/by-id/*Baochip*` or `/dev/ttyACM0`, flushes stale tty buffers (`tcflush(TCIOFLUSH)`) on open, drains queued bytes before one-shot commands, and prefixes a leading `0x00` COBS resync delimiter for Postcard commands.

## Feature Selection (Multi-Codec Default vs. Single-Codec Builds)

```bash
# Default: all 3 codecs compiled in (`--wire auto` default)
cargo build -p dabaoski-monitor

# Single-codec JSONL host binary (0 postcard / cobs / serde crates compiled; defaults `--wire jsonl`)
cargo build -p dabaoski-monitor --no-default-features --features wire-jsonl

# Single-codec KV host binary (0 postcard / cobs / serde crates compiled; defaults `--wire kv`)
cargo build -p dabaoski-monitor --no-default-features --features wire-kv

# Single-codec Postcard+COBS host binary (0 jsonl / kv text parsers compiled; defaults `--wire postcard`)
cargo build -p dabaoski-monitor --no-default-features --features wire-postcard
```

> Passing `--no-default-features` with zero wire codec features fails fast at compile time with a clear `compile_error!`.

## Usage

```bash
# Watch live virtual-LED status banners and captouch tuning bars (auto-detects wire format)
cargo run -p dabaoski-monitor -- watch
cargo run -p dabaoski-monitor -- --raw watch

# Watch and mirror device UpPrompt/Wink/Outcome events onto host Linux Scroll Lock LEDs
# (/sys/class/leds/*::scrolllock/brightness — works on stock xous.uf2 while UP-10 is open)
cargo run -p dabaoski-monitor -- watch --scroll-lock

# One-shot control commands (text modes: auto/jsonl/kv; binary mode: --wire postcard)
cargo run -p dabaoski-monitor -- ping
cargo run -p dabaoski-monitor -- status
cargo run -p dabaoski-monitor -- cap
cargo run -p dabaoski-monitor -- level
cargo run -p dabaoski-monitor -- level tuning
cargo run -p dabaoski-monitor -- blink
cargo run -p dabaoski-monitor -- blink --count 3 --on-ms 120 --off-ms 240
cargo run -p dabaoski-monitor -- wink
cargo run -p dabaoski-monitor -- reboot

# Explicit binary postcard+COBS mode and explicit port
cargo run -p dabaoski-monitor -- --port /dev/ttyACM0 --wire postcard status
```

## Testing

```bash
cargo test --offline -p dabaoski-monitor
cargo test --offline -p dabaoski-monitor --no-default-features --features wire-jsonl
cargo test --offline -p dabaoski-monitor --no-default-features --features wire-kv
cargo test --offline -p dabaoski-monitor --no-default-features --features wire-postcard
```
