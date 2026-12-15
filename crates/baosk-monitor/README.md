# `baosk-monitor`

Host Rust USB CDC-ACM serial reader, virtual-LED monitor, live captouch tuner, and control CLI for `le-baoski`.

- Speaks all 3 `baosk-signal` wire encodings (`jsonl`, `kv`, and `postcard`+COBS) with automatic incoming format detection (`--wire auto`).
- Uses Linux `termios` via `libc` (115200 8N1 raw mode, zero `libudev` C dependency) and auto-discovers `/dev/serial/by-id/*Baochip*` or `/dev/ttyACM0`.

## Usage

```bash
# Watch live virtual-LED status banners and captouch tuning bars (auto-detects wire format)
cargo run -p baosk-monitor -- watch
cargo run -p baosk-monitor -- --raw watch

# One-shot control commands (text modes: auto/jsonl/kv; binary mode: --wire postcard)
cargo run -p baosk-monitor -- ping
cargo run -p baosk-monitor -- status
cargo run -p baosk-monitor -- cap
cargo run -p baosk-monitor -- level
cargo run -p baosk-monitor -- level tuning
cargo run -p baosk-monitor -- blink
cargo run -p baosk-monitor -- blink --count 3 --on-ms 120 --off-ms 240
cargo run -p baosk-monitor -- reboot

# Explicit binary postcard+COBS mode and explicit port
cargo run -p baosk-monitor -- --port /dev/ttyACM0 --wire postcard status
```

## Testing

```bash
cargo test --offline -p baosk-monitor
```
