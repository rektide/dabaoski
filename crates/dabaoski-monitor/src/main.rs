//! CLI entrypoint for `dabaoski-monitor`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use dabaoski_monitor::render::{render_event, render_raw};
use dabaoski_monitor::scroll_lock::{HostScrollLock, SysfsScrollLock};
use dabaoski_monitor::serial::{SerialPort, discover_port};
use dabaoski_monitor::{StreamDecoder, WireMode, encode_host_command_for_tx, matches_command_reply};
use dabaoski_presence::DEFAULT_SCROLL_LOCK_TICK_MS;
use dabaoski_signal::{BlinkConfig, HostCmd, PrefKey, SignalLevel};
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Copy, Clone, Debug, ValueEnum)]
enum WireArg {
    Auto,
    #[cfg(feature = "wire-jsonl")]
    Jsonl,
    #[cfg(feature = "wire-kv")]
    Kv,
    #[cfg(feature = "wire-postcard")]
    Postcard,
}

impl WireArg {
    const fn default_compiled() -> Self {
        #[cfg(all(
            feature = "wire-jsonl",
            not(feature = "wire-kv"),
            not(feature = "wire-postcard")
        ))]
        {
            Self::Jsonl
        }
        #[cfg(all(
            feature = "wire-kv",
            not(feature = "wire-jsonl"),
            not(feature = "wire-postcard")
        ))]
        {
            Self::Kv
        }
        #[cfg(all(
            feature = "wire-postcard",
            not(feature = "wire-jsonl"),
            not(feature = "wire-kv")
        ))]
        {
            Self::Postcard
        }
        #[cfg(any(
            all(feature = "wire-jsonl", feature = "wire-kv"),
            all(feature = "wire-jsonl", feature = "wire-postcard"),
            all(feature = "wire-kv", feature = "wire-postcard"),
        ))]
        {
            Self::Auto
        }
    }
}

impl From<WireArg> for WireMode {
    fn from(value: WireArg) -> Self {
        match value {
            WireArg::Auto => Self::Auto,
            #[cfg(feature = "wire-jsonl")]
            WireArg::Jsonl => Self::Jsonl,
            #[cfg(feature = "wire-kv")]
            WireArg::Kv => Self::Kv,
            #[cfg(feature = "wire-postcard")]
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
    name = "dabaoski-monitor",
    version,
    about = "USB CDC-ACM virtual-LED monitor, captouch tuner, and control tool for Dabaoski"
)]
struct Cli {
    /// Serial device path (defaults to /dev/serial/by-id/*Baochip* or /dev/ttyACM0).
    #[arg(short, long, global = true)]
    port: Option<PathBuf>,

    /// Wire protocol mode (defaults to the single compiled codec, or `auto` when multiple codecs are compiled).
    #[arg(short, long, value_enum, default_value_t = WireArg::default_compiled(), global = true)]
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
    Watch {
        /// Mirror device UpPrompt/Wink/Outcome events onto host Linux `/sys/class/leds/*::scrolllock` LEDs.
        #[arg(long)]
        scroll_lock: bool,
    },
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
    /// Trigger a visual wink / Scroll Lock blink test burst on the device.
    Wink,
    /// Inspect, live-tune, save, or reset persistent device preferences (RRAM slots 124/125).
    Prefs {
        #[command(subcommand)]
        action: Option<PrefsAction>,
    },
    /// Request a device reboot (only honored if firmware built with `signal-serial-reboot`).
    Reboot,
}

#[derive(Subcommand, Debug)]
enum PrefsAction {
    /// Query current in-RAM and persisted device preferences.
    Get,
    /// Update a preference immediately in RAM without writing RRAM.
    Set {
        /// Key: cap_threshold, cap_debounce, blink_count, blink_on_ms, blink_off_ms, boot_level, led_dim.
        key: String,
        /// Value: unsigned integer, level name (off|status|telemetry|tuning), or bool (true|false|1|0).
        value: String,
    },
    /// Persist current RAM preferences atomically to the next A/B RRAM slot (124/125).
    Save,
    /// Reset all preferences to factory defaults, apply live, and persist to RRAM.
    Reset,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("dabaoski-monitor: {msg}");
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

    match cli.command.unwrap_or(Command::Watch { scroll_lock: false }) {
        Command::Watch { scroll_lock } => {
            run_watch(&mut port, &mut decoder, cli.raw, scroll_lock, &port_path)
        }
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
        Command::Wink => run_oneshot(&mut port, &mut decoder, wire_mode, HostCmd::Wink, cli.raw, cli.timeout_ms),
        Command::Prefs { action } => {
            let cmd = match action {
                None | Some(PrefsAction::Get) => HostCmd::GetPrefs,
                Some(PrefsAction::Set { key, value }) => {
                    let pref_key = PrefKey::from_str_name(&key).ok_or_else(|| {
                        format!(
                            "unknown preference key '{key}' (expected one of: cap_threshold, cap_debounce, blink_count, blink_on_ms, blink_off_ms, boot_level, led_dim)"
                        )
                    })?;
                    let parsed = pref_key.parse_value(&value).ok_or_else(|| {
                        format!("invalid value '{value}' for preference '{}'", pref_key.as_str())
                    })?;
                    HostCmd::SetPref {
                        key: pref_key,
                        value: parsed,
                    }
                }
                Some(PrefsAction::Save) => HostCmd::SavePrefs,
                Some(PrefsAction::Reset) => HostCmd::ResetPrefs,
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
    enable_scroll_lock: bool,
    port_path: &std::path::Path,
) -> Result<(), String> {
    let mut host_sl = if enable_scroll_lock {
        match SysfsScrollLock::discover() {
            Ok(sysfs) => {
                eprintln!(
                    "dabaoski-monitor: --scroll-lock active on {} LED device(s)",
                    sysfs.paths().len()
                );
                Some(HostScrollLock::new(sysfs))
            }
            Err(hint) => {
                eprintln!("dabaoski-monitor: --scroll-lock: {hint}");
                None
            }
        }
    } else {
        None
    };

    eprintln!("dabaoski-monitor: watching {} ...", port_path.display());
    let tick_dur = Duration::from_millis(u64::from(DEFAULT_SCROLL_LOCK_TICK_MS));
    let mut last_tick = Instant::now();
    let mut buf = [0u8; 512];
    loop {
        let timeout_ms = if host_sl.as_ref().is_some_and(HostScrollLock::is_active) {
            i32::from(DEFAULT_SCROLL_LOCK_TICK_MS)
        } else {
            250
        };
        let n = port
            .read_timeout(&mut buf, timeout_ms)
            .map_err(|e| format!("serial read error: {e}"))?;
        if n > 0 {
            for frame in decoder.push_bytes(&buf[..n]) {
                if show_raw {
                    println!("{}", render_raw(&frame));
                }
                println!("{}", render_event(frame.uptime_ms, &frame.event));
                if let Some(sl) = host_sl.as_mut() {
                    let was_active = sl.is_active();
                    sl.handle_event(&frame.event);
                    if !was_active && sl.is_active() {
                        last_tick = Instant::now();
                    }
                }
            }
        }
        if let Some(sl) = host_sl.as_mut() {
            if sl.is_active() {
                while last_tick.elapsed() >= tick_dur {
                    last_tick += tick_dur;
                    sl.tick();
                    if !sl.is_active() {
                        break;
                    }
                }
            } else {
                last_tick = Instant::now();
            }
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
    // Drain any stale buffered bytes before sending (also lets `--wire auto`
    // detect the device's wire format if unsolicited frames arrived right after open).
    port.drain_rx(|chunk| {
        let _ = decoder.push_bytes(chunk);
    })
    .map_err(|e| format!("serial drain error: {e}"))?;

    let out_wire = wire_mode.outbound_format(decoder.detected_wire());
    let encoded = encode_host_command_for_tx(out_wire, 1, cmd)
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
