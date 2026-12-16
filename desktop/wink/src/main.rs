//! CLI entrypoint for `dabaoski-wink`: minimal backgrounded invisible Dude wink overlay.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use dabaoski_assets::CutStyle;
use dabaoski_monitor::WireMode;
use dabaoski_signal::HostCmd;
use dabaoski_wink::mux::{MuxPaths, SEQ_LOCAL_HIDE, SEQ_LOCAL_STOP, send_ipc_command};
use dabaoski_wink::{DEFAULT_OVERLAY_WINK_MS, WinkDaemonConfig, clamp_wink_duration, run_daemon};
use clap::{Parser, Subcommand, ValueEnum};
use rune::{Align, ScreenEdge};

#[derive(Copy, Clone, Debug, ValueEnum)]
enum WireCli {
    Postcard,
    Auto,
    Jsonl,
    Kv,
}

impl From<WireCli> for WireMode {
    fn from(value: WireCli) -> Self {
        match value {
            WireCli::Postcard => Self::Postcard,
            WireCli::Auto => Self::Auto,
            WireCli::Jsonl => Self::Jsonl,
            WireCli::Kv => Self::Kv,
        }
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CutCli {
    League,
    Raster,
}

impl From<CutCli> for CutStyle {
    fn from(value: CutCli) -> Self {
        match value {
            CutCli::League => Self::League,
            CutCli::Raster => Self::Raster,
        }
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum EdgeCli {
    Top,
    Bottom,
}

impl From<EdgeCli> for ScreenEdge {
    fn from(value: EdgeCli) -> Self {
        match value {
            EdgeCli::Top => Self::Top,
            EdgeCli::Bottom => Self::Bottom,
        }
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum AlignCli {
    Start,
    Center,
    End,
}

impl From<AlignCli> for Align {
    fn from(value: AlignCli) -> Self {
        match value {
            AlignCli::Start => Self::Start,
            AlignCli::Center => Self::Center,
            AlignCli::End => Self::End,
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "dabaoski-wink",
    version,
    about = "Backgrounded invisible Rune overlay that pops up The Dude (dude.svg + pixel raster) when a Postcard+COBS wink occurs"
)]
struct Cli {
    /// USB CDC-ACM serial device path (auto-discovers /dev/serial/by-id/*Baochip* or /dev/ttyACM0 when omitted).
    #[arg(short, long, global = true)]
    port: Option<PathBuf>,

    /// Serial wire framing codec (defaults to `postcard` = Postcard + COBS `0x00` framing).
    #[arg(short, long, value_enum, default_value_t = WireCli::Postcard, global = true)]
    wire: WireCli,

    /// Primary portrait cut (`league` = smooth dude.svg with raster corner pip; `raster` = 32x32 pixel-grid Dude).
    #[arg(long, value_enum, default_value_t = CutCli::League, global = true)]
    style: CutCli,

    /// Visual wink overlay duration in seconds (default: 20, clamped 1..=120; also reads DABAOSKI_WINK_DURATION_SECS).
    #[arg(long = "duration-secs", value_name = "SECS", global = true)]
    duration_secs: Option<u64>,

    /// Also reveal the overlay during `UpPrompt` physical touch checks (default: wink events only).
    #[arg(long, global = true)]
    also_up: bool,

    /// Screen edge for the floating overlay (`top` or `bottom`).
    #[arg(long, value_enum, default_value_t = EdgeCli::Top, global = true)]
    edge: EdgeCli,

    /// Horizontal alignment along the chosen screen edge (`start`, `center`, or `end`).
    #[arg(long, value_enum, default_value_t = AlignCli::End, global = true)]
    align: AlignCli,

    /// Trigger one visual wink burst immediately on startup for previewing.
    #[arg(long, global = true)]
    preview: bool,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Run the invisible backgrounded resident wink listener (default when no subcommand is given).
    Serve,
    /// Send a Postcard+COBS `HostCmd::Wink` to the running resident (triggers both device & visual Dude wink).
    Trigger,
    /// Ping the running resident over Postcard+COBS and print its uptime.
    Status,
    /// Immediately hide the visual wink overlay if currently visible.
    Hide,
    /// Cleanly stop the running backgrounded `dabaoski-wink` resident.
    Stop,
}

fn has_rune_headless_flag() -> bool {
    std::env::args().any(|a| {
        matches!(
            a.as_str(),
            "--snap"
                | "--tree"
                | "--script"
                | "--list-scenes"
                | "--list-windows"
                | "--frames"
                | "--strip"
                | "--video"
                | "--trace"
        )
    })
}

fn main() -> ExitCode {
    // Allow Rune's built-in headless agent flags (`--snap`, `--tree`, `--scene`, `--window`, etc.)
    // to pass straight through without `clap` rejecting Rune's flags!
    if has_rune_headless_flag() {
        let style = if std::env::args().any(|a| a == "raster") {
            CutStyle::Raster
        } else {
            CutStyle::League
        };
        let cfg = WinkDaemonConfig {
            primary_cut: style,
            ..WinkDaemonConfig::default()
        };
        return match run_daemon(cfg) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("dabaoski-wink: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let cli = Cli::parse();
    let paths = MuxPaths::resolve();
    let timeout = Duration::from_millis(2000);

    let res = match cli.command.unwrap_or(Command::Serve) {
        Command::Serve => {
            let secs = cli
                .duration_secs
                .or_else(|| {
                    std::env::var("DABAOSKI_WINK_DURATION_SECS")
                        .ok()
                        .and_then(|v| v.trim().parse::<u64>().ok())
                })
                .unwrap_or(DEFAULT_OVERLAY_WINK_MS / 1000);
            run_daemon(WinkDaemonConfig {
                port: cli.port,
                wire: cli.wire.into(),
                primary_cut: cli.style.into(),
                wink_duration: clamp_wink_duration(secs),
                also_up_prompt: cli.also_up,
                edge: cli.edge.into(),
                align: cli.align.into(),
                preview_on_start: cli.preview,
            })
        }
        Command::Trigger => send_ipc_command(&paths, 1, HostCmd::Wink, timeout).map(|(up, ev)| {
            println!("dabaoski-wink: triggered Postcard+COBS wink -> {ev:?} (uptime={up}ms)");
        }),
        Command::Status => send_ipc_command(&paths, 2, HostCmd::Ping, timeout).map(|(up, ev)| {
            println!("dabaoski-wink: resident online -> {ev:?} (uptime={up}ms)");
        }),
        Command::Hide => {
            send_ipc_command(&paths, SEQ_LOCAL_HIDE, HostCmd::Ping, timeout).map(|_| {
                println!("dabaoski-wink: hidden");
            })
        }
        Command::Stop => {
            send_ipc_command(&paths, SEQ_LOCAL_STOP, HostCmd::Ping, timeout).map(|_| {
                println!("dabaoski-wink: stopped");
            })
        }
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("dabaoski-wink: {msg}");
            ExitCode::FAILURE
        }
    }
}
