//! Postcard+COBS (`0x00`-delimited `dabaoski_signal::wire::PostcardCodec`) serial,
//! Unix mux socket, and simulated Dabao signalling link.
//!
//! Ensures every outbound [`HostCmd`] and inbound [`SignalEvent`] — even against
//! the built-in simulated Dabao — runs through real `PostcardCodec` + COBS `0x00`
//! byte framing so the Wire Inspector displays genuine Postcard+COBS hex packets.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use dabaoski_monitor::serial::{SerialPort, discover_port};
use dabaoski_monitor::{DecodedFrame, StreamDecoder, WireMode, encode_host_command_for_tx};

/// Type alias for a decoded `dabaoski-signal` wire frame.
pub type SignalFrameRecord = DecodedFrame;
use dabaoski_signal::wire::{FrameAccumulator, PostcardCodec, WireCodec};
use dabaoski_signal::{
    AckKind, BlinkConfig, CmdError, HostCmd, PresenceMode, RuntimeSignalConfig, SignalEvent,
    SignalLevel, WireFormat,
};

/// Active transport backing the Postcard+COBS signalling link.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SignalBackendKind {
    /// Connected to a running `dabaoski-wink` Postcard+COBS fan-out Unix socket.
    WinkMuxSocket,
    /// Connected directly to Baochip USB CDC-ACM `/dev/ttyACM*`.
    UsbSerial,
    /// Connected to the in-process simulated Dabao over real Postcard+COBS byte frames.
    SimulatedPostcard,
}

impl SignalBackendKind {
    pub const fn badge(self) -> &'static str {
        match self {
            Self::WinkMuxSocket => "WINK-MUX (Postcard+COBS)",
            Self::UsbSerial => "USB-CDC (Postcard+COBS)",
            Self::SimulatedPostcard => "SIM-DABAO (Postcard+COBS)",
        }
    }
}

/// Direction of a captured wire frame.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WireDir {
    Tx,
    Rx,
}

/// Protocol channel of a captured wire frame.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WireChannel {
    PostcardCobs,
    CtapHid,
}

impl WireChannel {
    pub const fn label(self) -> &'static str {
        match self {
            Self::PostcardCobs => "POSTCARD+COBS",
            Self::CtapHid => "CTAPHID/CBOR",
        }
    }
}

/// A captured wire frame for the live Wire & Telemetry Inspector.
#[derive(Clone, Debug)]
pub struct WireFrameLog {
    pub id: u64,
    pub uptime_ms: u32,
    pub dir: WireDir,
    pub channel: WireChannel,
    pub summary: String,
    pub raw_hex: String,
    pub byte_len: usize,
}

pub fn bytes_to_hex(bytes: &[u8], max_bytes: usize) -> String {
    let shown = bytes.len().min(max_bytes);
    let mut s = String::with_capacity(shown * 3 + 8);
    for (i, b) in bytes[..shown].iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(&format!("{b:02x}"));
    }
    if bytes.len() > max_bytes {
        s.push_str(&format!(" …(+{}B)", bytes.len() - max_bytes));
    }
    s
}

/// In-process simulated `dabaoski-presence-svc` speaking real `PostcardCodec` COBS bytes!
pub struct SimulatedPresenceWire {
    boot: Instant,
    pub cfg: RuntimeSignalConfig,
    pub mode: PresenceMode,
    pub up_checks: u32,
    pub up_confirms: u32,
    pub baseline: u32,
    pub threshold: u32,
    pub last_raw: u32,
    pub touched: bool,
    rx_cmd_acc: FrameAccumulator<{ PostcardCodec::MAX_FRAME_LEN }>,
    tx_wire_bytes: Vec<u8>,
    phase: u32,
}

impl Default for SimulatedPresenceWire {
    fn default() -> Self {
        Self::new()
    }
}

impl SimulatedPresenceWire {
    pub fn new() -> Self {
        let mut sim = Self {
            boot: Instant::now(),
            cfg: RuntimeSignalConfig::new(),
            mode: PresenceMode::Bare,
            up_checks: 0,
            up_confirms: 0,
            baseline: 55,
            threshold: 5,
            last_raw: 56,
            touched: false,
            rx_cmd_acc: FrameAccumulator::for_codec::<PostcardCodec>(),
            tx_wire_bytes: Vec::new(),
            phase: 0,
        };
        sim.emit_event(SignalEvent::BootReady {
            mode: PresenceMode::Bare,
        });
        sim.emit_event(SignalEvent::CapCalibrated {
            pin: 12,
            baseline: 55,
            threshold: 5,
        });
        sim
    }

    pub fn uptime_ms(&self) -> u32 {
        self.boot.elapsed().as_millis() as u32
    }

    /// Encode `event` through real `PostcardCodec::encode_event` (Postcard + COBS `0x00`)
    /// into the outbound wire byte buffer.
    pub fn emit_event(&mut self, event: SignalEvent) {
        let mut buf = [0u8; PostcardCodec::MAX_FRAME_LEN];
        if let Ok(encoded) = PostcardCodec::encode_event(self.uptime_ms(), &event, &mut buf) {
            self.tx_wire_bytes.extend_from_slice(encoded);
        }
    }

    /// Inject a simulated finger press or release on Dabao SE corner `PB12` + `GND`.
    pub fn set_simulated_touch(&mut self, touching: bool) {
        self.touched = touching;
        self.phase = self.phase.wrapping_add(1);
        let jitter = (self.phase % 3) as u32;
        self.last_raw = if touching {
            self.baseline + 24 + jitter
        } else {
            self.baseline + jitter
        };
        let delta = self.last_raw.saturating_sub(self.baseline);
        self.emit_event(SignalEvent::CapSample {
            pin: 12,
            raw: self.last_raw,
            baseline: self.baseline,
            delta,
            threshold: self.threshold,
            touched: delta >= self.threshold,
        });
    }

    /// Generate one periodic idle/touch tuning sample when `SignalLevel::Tuning` is active.
    pub fn tick_tuning_sample(&mut self) {
        if self.cfg.level() < SignalLevel::Tuning {
            return;
        }
        self.phase = self.phase.wrapping_add(1);
        let wave = match self.phase % 8 {
            0 | 4 => 0,
            1 | 3 => 1,
            2 => 2,
            _ => 0,
        };
        let raw = if self.touched {
            self.baseline + 23 + wave
        } else {
            self.baseline + wave
        };
        self.last_raw = raw;
        let delta = raw.saturating_sub(self.baseline);
        self.emit_event(SignalEvent::CapSample {
            pin: 12,
            raw,
            baseline: self.baseline,
            delta,
            threshold: self.threshold,
            touched: delta >= self.threshold,
        });
    }

    /// Feed raw Postcard+COBS command bytes from the host and emit real Postcard+COBS replies!
    pub fn feed_host_tx_bytes(&mut self, raw_tx: &[u8]) {
        let mut cmds = Vec::new();
        self.rx_cmd_acc.push_bytes(raw_tx, |frame| {
            if let Ok(Some((_seq, cmd))) = PostcardCodec::decode_cmd(frame) {
                cmds.push(cmd);
            } else {
                cmds.push(HostCmd::Ping);
            }
        });
        for cmd in cmds {
            self.handle_cmd(cmd);
        }
    }

    fn handle_cmd(&mut self, cmd: HostCmd) {
        let up = self.uptime_ms();
        match cmd {
            HostCmd::Ping => self.emit_event(SignalEvent::Pong { uptime_ms: up }),
            HostCmd::GetStatus => self.emit_event(SignalEvent::StatusSnapshot {
                mode: self.mode,
                level: self.cfg.level(),
                max_level: SignalLevel::Tuning,
                blink: self.cfg.blink(),
                up_checks: self.up_checks,
                up_confirms: self.up_confirms,
                uptime_ms: up,
            }),
            HostCmd::GetLevel => self.emit_event(SignalEvent::LevelInfo {
                level: self.cfg.level(),
                max_level: SignalLevel::Tuning,
            }),
            HostCmd::SetLevel(lvl) => {
                let eff = self.cfg.set_level(lvl);
                self.emit_event(SignalEvent::Ack {
                    cmd: AckKind::SetLevel,
                });
                self.emit_event(SignalEvent::LevelInfo {
                    level: eff,
                    max_level: SignalLevel::Tuning,
                });
            }
            HostCmd::GetBlink => self.emit_event(SignalEvent::BlinkInfo {
                blink: self.cfg.blink(),
            }),
            HostCmd::SetBlink(blink) => {
                let eff = self.cfg.set_blink(blink);
                self.emit_event(SignalEvent::Ack {
                    cmd: AckKind::SetBlink,
                });
                self.emit_event(SignalEvent::BlinkInfo { blink: eff });
            }
            HostCmd::SampleCap => {
                self.phase = self.phase.wrapping_add(1);
                let delta = self.last_raw.saturating_sub(self.baseline);
                self.emit_event(SignalEvent::CapSample {
                    pin: 12,
                    raw: self.last_raw,
                    baseline: self.baseline,
                    delta,
                    threshold: self.threshold,
                    touched: delta >= self.threshold,
                });
            }
            HostCmd::Wink => {
                self.emit_event(SignalEvent::Ack { cmd: AckKind::Wink });
                self.emit_event(SignalEvent::Wink { active: true });
            }
            HostCmd::Reboot => {
                self.emit_event(SignalEvent::Ack {
                    cmd: AckKind::Reboot,
                });
                self.emit_event(SignalEvent::BootReady { mode: self.mode });
            }
            HostCmd::GetPrefs => {
                self.emit_event(SignalEvent::PrefsSnapshot {
                    prefs: dabaoski_signal::DevicePrefs::default(),
                    persisted: true,
                    seq: 0,
                });
            }
            HostCmd::SetPref { .. } => {
                self.emit_event(SignalEvent::PrefsSnapshot {
                    prefs: dabaoski_signal::DevicePrefs::default(),
                    persisted: false,
                    seq: 1,
                });
            }
            HostCmd::SavePrefs => {
                self.emit_event(SignalEvent::Ack {
                    cmd: AckKind::SavePrefs,
                });
            }
            HostCmd::ResetPrefs => {
                self.emit_event(SignalEvent::Ack {
                    cmd: AckKind::ResetPrefs,
                });
            }
        }
    }

    pub fn drain_device_rx_bytes(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.tx_wire_bytes)
    }

    pub fn record_up_prompt(&mut self) {
        self.up_checks = self.up_checks.saturating_add(1);
        self.emit_event(SignalEvent::UpPrompt);
    }

    pub fn record_up_confirmed(&mut self) {
        self.up_confirms = self.up_confirms.saturating_add(1);
        self.set_simulated_touch(true);
        self.emit_event(SignalEvent::UpConfirmed);
        self.set_simulated_touch(false);
    }

    pub fn record_up_cancelled(&mut self) {
        self.touched = false;
        self.last_raw = self.baseline;
        self.emit_event(SignalEvent::UpCancelled);
    }

    pub fn record_fault(&mut self, _err: CmdError) {
        self.emit_event(SignalEvent::Err { code: _err });
    }
}

enum ActivePipe {
    Mux(UnixStream),
    Serial(SerialPort),
    Sim,
}

/// Unified non-blocking Postcard+COBS signalling link.
pub struct SignalLink {
    pipe: ActivePipe,
    pub kind: SignalBackendKind,
    pub wire_mode: WireMode,
    pub endpoint_label: String,
    pub fallback_note: Option<String>,
    decoder: StreamDecoder,
    sim_decoder: StreamDecoder,
    pending_frames: Vec<DecodedFrame>,
    pub sim: SimulatedPresenceWire,
    seq: u16,
}

impl SignalLink {
    pub fn connect_auto(wire_mode: WireMode, force_sim: bool) -> Self {
        let mut fallback_note: Option<String> = None;

        if !force_sim {
            if let Some(mux_sock) = discover_wink_mux_socket()
                && let Ok(stream) = UnixStream::connect(&mux_sock)
            {
                let _ = stream.set_nonblocking(true);
                return Self {
                    pipe: ActivePipe::Mux(stream),
                    kind: SignalBackendKind::WinkMuxSocket,
                    wire_mode: WireMode::Postcard,
                    endpoint_label: format!("Wink Mux ({})", mux_sock.display()),
                    fallback_note: None,
                    decoder: StreamDecoder::new(WireMode::Postcard),
                    sim_decoder: StreamDecoder::new(WireMode::Postcard),
                    pending_frames: Vec::new(),
                    sim: SimulatedPresenceWire::new(),
                    seq: 1,
                };
            }
            if let Some(port_path) = discover_port()
                && let Ok(port) = SerialPort::open(&port_path)
            {
                let display_port =
                    std::fs::canonicalize(&port_path).unwrap_or_else(|_| port_path.clone());
                let mut candidate = Self {
                    pipe: ActivePipe::Serial(port),
                    kind: SignalBackendKind::UsbSerial,
                    wire_mode,
                    endpoint_label: format!("USB CDC-ACM ({})", display_port.display()),
                    fallback_note: None,
                    decoder: StreamDecoder::new(wire_mode),
                    sim_decoder: StreamDecoder::new(WireMode::Postcard),
                    pending_frames: Vec::new(),
                    sim: SimulatedPresenceWire::new(),
                    seq: 1,
                };

                // Quick non-blocking Postcard+COBS handshake so a silent/non-dabaoski-signal
                // Baochip CDC-ACM port (e.g. standard Xous serial/vdisk 1d50:6196) falls
                // back cleanly to SimulatedPostcard instead of dead-ending the UI.
                let mut handshake_frames = candidate.poll_frames();
                if handshake_frames.is_empty() && candidate.send_cmd(HostCmd::Ping).is_ok() {
                    let _ = candidate.send_cmd(HostCmd::GetStatus);
                    let deadline = Instant::now() + Duration::from_millis(180);
                    while Instant::now() < deadline {
                        let frames = candidate.poll_frames();
                        if !frames.is_empty() {
                            handshake_frames.extend(frames);
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(15));
                    }
                }

                if !handshake_frames.is_empty() {
                    candidate.pending_frames = handshake_frames;
                    return candidate;
                }

                // Explicitly drop candidate to close the silent serial fd before falling back.
                drop(candidate);
                fallback_note = Some(format!(
                    "Simulated Postcard+COBS (USB {} had no dabaoski-signal reply)",
                    display_port.display()
                ));
            }
        }

        let endpoint_label = fallback_note
            .clone()
            .unwrap_or_else(|| "Simulated Postcard+COBS (In-Process Dabao)".to_string());

        Self {
            pipe: ActivePipe::Sim,
            kind: SignalBackendKind::SimulatedPostcard,
            wire_mode: WireMode::Postcard,
            endpoint_label,
            fallback_note,
            decoder: StreamDecoder::new(WireMode::Postcard),
            sim_decoder: StreamDecoder::new(WireMode::Postcard),
            pending_frames: Vec::new(),
            sim: SimulatedPresenceWire::new(),
            seq: 1,
        }
    }

    /// Send a [`HostCmd`] encoded with `PostcardCodec` + COBS (`0x00` delimiter) and return
    /// the raw transmitted bytes for wire logging.
    pub fn send_cmd(&mut self, cmd: HostCmd) -> Result<Vec<u8>, String> {
        let seq = self.seq;
        self.seq = self.seq.wrapping_add(1).max(1);
        let out_wire = match self.kind {
            SignalBackendKind::WinkMuxSocket | SignalBackendKind::SimulatedPostcard => {
                WireFormat::Postcard
            }
            SignalBackendKind::UsbSerial => self
                .wire_mode
                .outbound_format(self.decoder.detected_wire().or(Some(WireFormat::Postcard))),
        };
        let bytes = encode_host_command_for_tx(out_wire, seq, cmd)
            .map_err(|e| format!("Postcard+COBS encode failed: {e:?}"))?;

        match &mut self.pipe {
            ActivePipe::Mux(stream) => {
                stream
                    .write_all(&bytes)
                    .map_err(|e| format!("wink mux write failed ({cmd:?}): {e}"))?;
            }
            ActivePipe::Serial(port) => {
                port.write_all(&bytes).map_err(|e| {
                    if e.kind() == io::ErrorKind::TimedOut {
                        format!("USB serial write timed out ({cmd:?})")
                    } else {
                        format!("USB serial write failed ({cmd:?}): {e}")
                    }
                })?;
            }
            ActivePipe::Sim => {
                self.sim.feed_host_tx_bytes(&bytes);
                // Also mirror `HostCmd::Wink` to a running `dabaoski-wink` overlay if present!
                if cmd == HostCmd::Wink
                    && let Some(mux_sock) = discover_wink_mux_socket()
                    && let Ok(mut s) = UnixStream::connect(mux_sock)
                {
                    let _ = s.set_write_timeout(Some(Duration::from_millis(100)));
                    let _ = s.write_all(&bytes);
                }
            }
        }
        Ok(bytes)
    }

    /// Drain all currently available inbound frames without blocking the UI thread.
    pub fn poll_frames(&mut self) -> Vec<DecodedFrame> {
        let mut all = std::mem::take(&mut self.pending_frames);
        match &mut self.pipe {
            ActivePipe::Mux(stream) => {
                let mut buf = [0u8; 512];
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => all.extend(self.decoder.push_bytes(&buf[..n])),
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                        Err(_) => break,
                    }
                }
            }
            ActivePipe::Serial(port) => {
                let mut buf = [0u8; 512];
                while let Ok(n) = port.read_timeout(&mut buf, 0) {
                    if n == 0 {
                        break;
                    }
                    all.extend(self.decoder.push_bytes(&buf[..n]));
                }
            }
            ActivePipe::Sim => {
                all.extend(self.drain_sim_frames());
            }
        }
        all
    }

    /// Drain pending frames from the in-process [`SimulatedPresenceWire`] using an isolated
    /// Postcard+COBS decoder so simulated CTAP / PB12 touch events can be delivered even when
    /// the primary signalling transport is `WinkMuxSocket` or `UsbSerial`.
    pub fn drain_sim_frames(&mut self) -> Vec<SignalFrameRecord> {
        let bytes = self.sim.drain_device_rx_bytes();
        if bytes.is_empty() {
            Vec::new()
        } else {
            self.sim_decoder.push_bytes(&bytes)
        }
    }
}

pub fn discover_wink_mux_socket() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let uid = unsafe { libc::geteuid() };
            PathBuf::from(format!("/run/user/{uid}"))
        });
    let canonical = base.join("dabaoski").join("postcard-mux.sock");
    if canonical.exists() {
        Some(canonical)
    } else {
        None
    }
}

pub fn default_blink_presets() -> [(&'static str, BlinkConfig); 4] {
    [
        ("Default Wink (4×80ms)", BlinkConfig::DEFAULT_WINK),
        (
            "Snappy Double (2×60ms)",
            BlinkConfig {
                count: 2,
                on_ms: 60,
                off_ms: 90,
            },
        ),
        (
            "Bowling Strike (6×100ms)",
            BlinkConfig {
                count: 6,
                on_ms: 100,
                off_ms: 100,
            },
        ),
        ("Continuous UP (0×200/300)", BlinkConfig::DEFAULT_UP_PROMPT),
    ]
}
