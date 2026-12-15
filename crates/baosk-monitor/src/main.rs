//! CLI entrypoint for `baosk-monitor`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use baosk_monitor::render::{render_event, render_raw};
use baosk_monitor::serial::{SerialPort, discover_port};
use baosk_monitor::{StreamDecoder, WireMode, encode_host_command, matches_command_reply};
use baosk_signal::{BlinkConfig, HostCmd, SignalLevel};
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Copy, Clone, Debug, ValueEnum)]
enum WireArg {
    Auto,
    Jsonl,
    Kv,
    Postcard,
}

impl From<WireArg> for WireMode {
    fn from(value: WireArg) -> Self {
        match value {
            WireArg::Auto => Self::Auto,
            WireArg::Jsonl => Self::Jsonl,
            WireArg::Kv => Self::Kv,
            WireArg::Postcard => Self::Postcard,
        }
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum LevelArg {
    Off,
    Status,
    Telemetry,
    Tuning,
}

impl From<LevelArg> for SignalLevel {
    fn from(value: LevelArg) -> Self {
        match value {
            LevelArg::Off => Self::Off,
            LevelArg::Status => Self::Status,
            LevelArg::Telemetry => Self::Telemetry,
            LevelArg::Tuning => Self::Tuning,
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "baosk-monitor",
    version,
    about = "USB CDC-ACM virtual-LED monitor, captouch tuner, and control tool for le-baoski"
)]
struct Cli {
    /// Serial device path (defaults to /dev/serial/by-id/*Baochip* or /dev/ttyACM0).
    #[arg(short, long, global = true)]
    port: Option<PathBuf>,

    /// Wire protocol mode (auto-detects JSONL, KV, and Postcard+COBS on read).
    #[arg(short, long, value_enum, default_value_t = WireArg::Auto, global = true)]
    wire: WireArg,

    /// Also print raw wire frames (text lines or hex bytes for postcard).
    #[arg(long, global = true)]
    raw: bool,

    /// Response timeout in milliseconds for one-shot commands.
    #[arg(long, default_value_t = 2000, global = true)]
    timeout_ms: u64,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Stream device events, virtual-LED status banners, and live captouch tuning bars (default).
    Watch,
    /// Send a ping and wait for pong with device uptime.
    Ping,
    /// Query a full device status snapshot.
    Status,
    /// Request an immediate capacitive touch reading.
    Cap,
    /// Get or set the runtime telemetry level (clamped to compiled MAX_LEVEL).
    Level {
        /// New level to set; omit to query current level.
        #[arg(value_enum)]
        level: Option<LevelArg>,
    },
    /// Get or set the blink pattern (omit all flags to query current blink config).
    Blink {
        /// Number of blink cycles (0 = continuous while active).
        #[arg(long)]
        count: Option<u8>,
        /// LED ON duration per cycle in milliseconds (20..=5000).
        #[arg(long)]
        on_ms: Option<u16>,
        /// LED OFF duration per cycle in milliseconds (20..=5000).
        #[arg(long)]
        off_ms: Option<u16>,
    },
    /// Request a device reboot (only honored if firmware built with `signal-serial-reboot`).
    Reboot,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("baosk-monitor: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let port_path = match cli.port {
        Some(p) => p,
        None => discover_port().ok_or_else(|| {
            "no Baochip serial port found under /dev/serial/by-id/*Baochip* or /dev/ttyACM0 (pass --port)".to_string()
        })?,
    };

    let mut port = SerialPort::open(&port_path)
        .map_err(|e| format!("failed to open {}: {e}", port_path.display()))?;
    let wire_mode: WireMode = cli.wire.into();
    let mut decoder = StreamDecoder::new(wire_mode);

    match cli.command.unwrap_or(Command::Watch) {
        Command::Watch => run_watch(&mut port, &mut decoder, cli.raw, &port_path),
        Command::Ping => run_oneshot(&mut port, &mut decoder, wire_mode, HostCmd::Ping, cli.raw, cli.timeout_ms),
        Command::Status => run_oneshot(&mut port, &mut decoder, wire_mode, HostCmd::GetStatus, cli.raw, cli.timeout_ms),
        Command::Cap => run_oneshot(&mut port, &mut decoder, wire_mode, HostCmd::SampleCap, cli.raw, cli.timeout_ms),
        Command::Level { level } => {
            let cmd = match level {
                Some(l) => HostCmd::SetLevel(l.into()),
                None => HostCmd::GetLevel,
            };
            run_oneshot(&mut port, &mut decoder, wire_mode, cmd, cli.raw, cli.timeout_ms)
        }
        Command::Blink {
            count,
            on_ms,
            off_ms,
        } => {
            let cmd = match (count, on_ms, off_ms) {
                (None, None, None) => HostCmd::GetBlink,
                (Some(count), Some(on_ms), Some(off_ms)) => HostCmd::SetBlink(BlinkConfig {
                    count,
                    on_ms,
                    off_ms,
                }),
                _ => {
                    return Err(
                        "to set blink config, provide all of --count, --on-ms, and --off-ms (or omit all three to query)"
                            .to_string(),
                    );
                }
            };
            run_oneshot(&mut port, &mut decoder, wire_mode, cmd, cli.raw, cli.timeout_ms)
        }
        Command::Reboot => run_oneshot(&mut port, &mut decoder, wire_mode, HostCmd::Reboot, cli.raw, cli.timeout_ms),
    }
}

fn run_watch(
    port: &mut SerialPort,
    decoder: &mut StreamDecoder,
    show_raw: bool,
    port_path: &std::path::Path,
) -> Result<(), String> {
    eprintln!("baosk-monitor: watching {} ...", port_path.display());
    let mut buf = [0u8; 512];
    loop {
        let n = port
            .read_timeout(&mut buf, 250)
            .map_err(|e| format!("serial read error: {e}"))?;
        if n == 0 {
            continue;
        }
        for frame in decoder.push_bytes(&buf[..n]) {
            if show_raw {
                println!("{}", render_raw(&frame));
            }
            println!("{}", render_event(frame.uptime_ms, &frame.event));
        }
    }
}

fn run_oneshot(
    port: &mut SerialPort,
    decoder: &mut StreamDecoder,
    wire_mode: WireMode,
    cmd: HostCmd,
    show_raw: bool,
    timeout_ms: u64,
) -> Result<(), String> {
    let out_wire = wire_mode.outbound_format(decoder.detected_wire());
    let encoded = encode_host_command(out_wire, 1, cmd)
        .map_err(|e| format!("failed to encode command: {e:?}"))?;
    port.write_all(&encoded)
        .map_err(|e| format!("serial write error: {e}"))?;

    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut buf = [0u8; 512];
    while Instant::now() < deadline {
        let remaining_ms = deadline
            .saturating_duration_since(Instant::now())
            .as_millis()
            .min(200) as i32;
        let n = port
            .read_timeout(&mut buf, remaining_ms.max(1))
            .map_err(|e| format!("serial read error: {e}"))?;
        if n == 0 {
            continue;
        }
        for frame in decoder.push_bytes(&buf[..n]) {
            if show_raw {
                println!("{}", render_raw(&frame));
            }
            println!("{}", render_event(frame.uptime_ms, &frame.event));
            if matches_command_reply(cmd, &frame.event) {
                return Ok(());
            }
        }
    }
    Err(format!("timed out after {timeout_ms} ms waiting for reply to {cmd:?}"))
}
