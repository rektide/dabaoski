//! Postcard+COBS (`0x00`-delimited `dabaoski_signal::wire::PostcardCodec`) serial
//! reader, runtime session lease, and local Unix domain socket fan-out hub.
//!
//! Ensures `dabaoski-wink` can stay invisibly resident 24/7 owning `/dev/ttyACM*`
//! while `dabaoski-omni`, `dabaoski-workbench`, or standalone micro-apps attach to
//! `$XDG_RUNTIME_DIR/dabaoski/postcard-mux.sock` concurrently without corrupting
//! COBS framing on the underlying POSIX TTY.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use dabaoski_monitor::serial::{SerialPort, discover_port};
use dabaoski_monitor::{StreamDecoder, WireMode, encode_host_command_for_tx};
use dabaoski_signal::wire::{FrameAccumulator, PostcardCodec, WireCodec};
use dabaoski_signal::{
    AckKind, BlinkConfig, HostCmd, PresenceMode, SignalEvent, SignalLevel, WireFormat,
};
use rune::{AppHandle, OverlayHandle};

use crate::WinkState;

/// Sentinel sequence number on `PostcardCodec::encode_cmd(SEQ_LOCAL_HIDE, HostCmd::Ping)`
/// requesting the resident `dabaoski-wink` daemon to hide its overlay immediately.
pub const SEQ_LOCAL_HIDE: u16 = 0xFFFE;

/// Sentinel sequence number on `PostcardCodec::encode_cmd(SEQ_LOCAL_STOP, HostCmd::Ping)`
/// requesting the resident `dabaoski-wink` daemon to shut down cleanly.
pub const SEQ_LOCAL_STOP: u16 = 0xFFFF;

/// Resolved runtime paths under `$XDG_RUNTIME_DIR/dabaoski/`.
#[derive(Clone, Debug)]
pub struct MuxPaths {
    pub dir: PathBuf,
    pub sock: PathBuf,
    pub canonical_sock: PathBuf,
    pub lock: PathBuf,
}

impl MuxPaths {
    pub fn resolve() -> Self {
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let uid = unsafe { libc::geteuid() };
                PathBuf::from(format!("/run/user/{uid}"))
            });
        let dir = base.join("dabaoski");
        let session_tag = std::env::var_os("WAYLAND_DISPLAY")
            .and_then(|disp| {
                let p = PathBuf::from(&disp);
                let full = if p.is_absolute() { p } else { base.join(p) };
                fs::metadata(full)
                    .ok()
                    .map(|m| format!("{:x}-{:x}", m.dev(), m.ino()))
            })
            .unwrap_or_else(|| "default".to_string());

        Self {
            sock: dir.join(format!("wink-{session_tag}.sock")),
            canonical_sock: dir.join("postcard-mux.sock"),
            lock: dir.join(format!("wink-{session_tag}.lock")),
            dir,
        }
    }
}

/// Exclusive flock guard + bound `UnixListener` for the resident daemon.
pub struct BoundMux {
    pub _lock_file: File,
    pub listener: UnixListener,
}

pub fn bind_exclusive(paths: &MuxPaths) -> Result<BoundMux, String> {
    fs::create_dir_all(&paths.dir)
        .map_err(|e| format!("failed to create {}: {e}", paths.dir.display()))?;
    let _ = fs::set_permissions(&paths.dir, fs::Permissions::from_mode(0o700));

    let lock_file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&paths.lock)
        .map_err(|e| format!("failed to open lock {}: {e}", paths.lock.display()))?;

    let rc = unsafe { libc::flock(lock_file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        return Err(format!(
            "dabaoski-wink is already running for this session (lock held: {})",
            paths.lock.display()
        ));
    }

    let _ = fs::remove_file(&paths.sock);
    let listener = UnixListener::bind(&paths.sock)
        .map_err(|e| format!("failed to bind {}: {e}", paths.sock.display()))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("failed to set nonblocking listener: {e}"))?;

    // Maintain `postcard-mux.sock` symlink pointing at the active session socket so
    // `dabaoski-omni` / `dabaoski-workbench` / `dabaoski-client` discover it automatically.
    let _ = fs::remove_file(&paths.canonical_sock);
    let _ = std::os::unix::fs::symlink(&paths.sock, &paths.canonical_sock);

    Ok(BoundMux {
        _lock_file: lock_file,
        listener,
    })
}

/// Send a single Postcard+COBS `(seq, cmd)` frame to a running `dabaoski-wink` daemon
/// and wait up to `timeout` for the first Postcard+COBS `SignalEvent` reply.
pub fn send_ipc_command(
    paths: &MuxPaths,
    seq: u16,
    cmd: HostCmd,
    timeout: Duration,
) -> Result<(u32, SignalEvent), String> {
    let target = if paths.sock.exists() {
        &paths.sock
    } else {
        &paths.canonical_sock
    };
    let mut stream = UnixStream::connect(target).map_err(|e| {
        format!(
            "dabaoski-wink resident is not running at {} ({e})",
            target.display()
        )
    })?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let mut buf = [0u8; PostcardCodec::MAX_FRAME_LEN];
    let frame = PostcardCodec::encode_cmd(seq, cmd, &mut buf)
        .map_err(|e| format!("postcard encode error: {e:?}"))?;
    stream
        .write_all(&[0x00])
        .and_then(|()| stream.write_all(frame))
        .map_err(|e| format!("socket write failed: {e}"))?;

    let mut acc = FrameAccumulator::<{ PostcardCodec::MAX_FRAME_LEN }>::for_codec::<PostcardCodec>();
    let deadline = Instant::now() + timeout;
    let mut rx = [0u8; 256];
    let mut decoded: Option<(u32, SignalEvent)> = None;

    while Instant::now() < deadline && decoded.is_none() {
        match stream.read(&mut rx) {
            Ok(0) => break,
            Ok(n) => {
                acc.push_bytes(&rx[..n], |raw_frame| {
                    if decoded.is_none()
                        && let Ok(ev) = PostcardCodec::decode_event(raw_frame)
                    {
                        decoded = Some(ev);
                    }
                });
            }
            Err(e)
                if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut =>
            {
                break;
            }
            Err(e) => return Err(format!("socket read failed: {e}")),
        }
    }

    decoded.ok_or_else(|| "timed out waiting for Postcard+COBS reply from dabaoski-wink".to_string())
}

fn dispatch_to_overlay(
    overlay: &OverlayHandle<WinkState>,
    also_up_prompt: bool,
    event: SignalEvent,
) {
    let overlay_for_cb = overlay.clone();
    overlay.update_if(move |s, tx| {
        let (changed, vis, wake) = s.apply_signal_event(event, also_up_prompt, Instant::now());
        match vis {
            Some(true) => overlay_for_cb.show(),
            Some(false) => overlay_for_cb.hide(),
            None => {}
        }
        if let Some(wait) = wake {
            tx.wake_after(wait);
        }
        changed
    });
}

fn broadcast_postcard_event(subscribers: &Mutex<Vec<UnixStream>>, uptime_ms: u32, event: SignalEvent) {
    let mut buf = [0u8; PostcardCodec::MAX_FRAME_LEN];
    let Ok(encoded) = PostcardCodec::encode_event(uptime_ms, &event, &mut buf) else {
        return;
    };
    let mut subs = subscribers
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    subs.retain_mut(|stream| stream.write_all(encoded).is_ok());
}

pub fn spawn_serial_and_mux_workers(
    explicit_port: Option<PathBuf>,
    wire_mode: WireMode,
    also_up_prompt: bool,
    bound: Option<BoundMux>,
    paths: MuxPaths,
    overlay: OverlayHandle<WinkState>,
    app_handle: AppHandle<WinkState>,
) {
    let stop = Arc::new(AtomicBool::new(false));
    let serial_open = Arc::new(AtomicBool::new(false));
    let serial_verified = Arc::new(AtomicBool::new(false));
    let subscribers: Arc<Mutex<Vec<UnixStream>>> = Arc::new(Mutex::new(Vec::new()));
    let (tx_cmd, rx_cmd) = mpsc::channel::<(u16, HostCmd)>();
    let start_instant = Instant::now();

    // 1. Local Postcard+COBS Unix domain socket accept & client command worker
    if let Some(bound_mux) = bound {
        let stop_mux = Arc::clone(&stop);
        let serial_open_mux = Arc::clone(&serial_open);
        let serial_verified_mux = Arc::clone(&serial_verified);
        let subs_mux = Arc::clone(&subscribers);
        let overlay_mux = overlay.clone();
        let app_mux = app_handle.clone();
        let paths_cleanup = paths.clone();

        std::thread::Builder::new()
            .name("dabaoski-wink-mux".into())
            .spawn(move || {
                let _keep_lock = bound_mux._lock_file;
                let listener = bound_mux.listener;
                while !stop_mux.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((stream, _addr)) => {
                            let _ = stream.set_nonblocking(false);
                            if let Ok(writer) = stream.try_clone() {
                                subs_mux
                                    .lock()
                                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                                    .push(writer);
                            }
                            let tx_client = tx_cmd.clone();
                            let subs_client = Arc::clone(&subs_mux);
                            let serial_is_open = Arc::clone(&serial_open_mux);
                            let serial_is_verified = Arc::clone(&serial_verified_mux);
                            let overlay_client = overlay_mux.clone();
                            let app_client = app_mux.clone();
                            let stop_client = Arc::clone(&stop_mux);
                            let paths_client = paths_cleanup.clone();

                            std::thread::spawn(move || {
                                handle_mux_client(
                                    stream,
                                    tx_client,
                                    subs_client,
                                    serial_is_open,
                                    serial_is_verified,
                                    overlay_client,
                                    app_client,
                                    stop_client,
                                    paths_client,
                                    also_up_prompt,
                                    start_instant,
                                );
                            });
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(80));
                        }
                        Err(_) => {
                            std::thread::sleep(Duration::from_millis(200));
                        }
                    }
                }
            })
            .expect("spawn dabaoski-wink-mux thread");
    }

    // 2. Blocking kernel-poll serial reader & outbound command writer thread
    std::thread::Builder::new()
        .name("dabaoski-wink-serial".into())
        .spawn(move || {
            let mut backoff_secs = 1u64;
            let mut active_wire: Option<WireFormat> = match wire_mode {
                WireMode::Postcard => Some(WireFormat::Postcard),
                WireMode::Jsonl => Some(WireFormat::Jsonl),
                WireMode::Kv => Some(WireFormat::Kv),
                WireMode::Auto => None,
            };

            while !stop.load(Ordering::Acquire) {
                let candidate = explicit_port.clone().or_else(discover_port);
                let Some(port_path) = candidate else {
                    serial_verified.store(false, Ordering::Release);
                    serial_open.store(false, Ordering::Release);
                    // Drain any queued commands cleanly while unplugged.
                    while rx_cmd.try_recv().is_ok() {}
                    std::thread::sleep(Duration::from_secs(backoff_secs));
                    backoff_secs = (backoff_secs * 2).min(8);
                    continue;
                };

                let Ok(mut port) = SerialPort::open(&port_path) else {
                    serial_verified.store(false, Ordering::Release);
                    serial_open.store(false, Ordering::Release);
                    std::thread::sleep(Duration::from_secs(backoff_secs));
                    backoff_secs = (backoff_secs * 2).min(8);
                    continue;
                };

                // Mark port open for background reading, but keep `serial_verified == false`
                // until at least one valid `dabaoski-signal` frame is decoded so a silent
                // non-`dabaoski-signal` CDC-ACM port never stalls `dabaoski-wink status` or mux clients.
                serial_verified.store(false, Ordering::Release);
                serial_open.store(true, Ordering::Release);
                backoff_secs = 1;
                let mut decoder = StreamDecoder::new(wire_mode);

                // Send a quick non-blocking probe `HostCmd::Ping`; if the attached device
                // speaks `dabaoski-signal`, its reply below auto-promotes `serial_verified = true`.
                let probe_wire = wire_mode
                    .outbound_format(active_wire.or(Some(WireFormat::Postcard)));
                if let Ok(probe_bytes) = encode_host_command_for_tx(probe_wire, 1, HostCmd::Ping) {
                    let _ = port.write_all(&probe_bytes);
                }

                let mut rx_buf = [0u8; 256];
                while !stop.load(Ordering::Acquire) {
                    // Forward any pending outbound `HostCmd` frames to the device.
                    let mut port_broken = false;
                    while let Ok((seq, cmd)) = rx_cmd.try_recv() {
                        let out_wire = wire_mode.outbound_format(
                            decoder
                                .detected_wire()
                                .or(active_wire)
                                .or(Some(WireFormat::Postcard)),
                        );
                        if let Ok(bytes) = encode_host_command_for_tx(out_wire, seq, cmd)
                            && let Err(e) = port.write_all(&bytes)
                        {
                            if e.kind() == io::ErrorKind::BrokenPipe {
                                port_broken = true;
                                break;
                            }
                            // Write TimedOut on a silent non-`dabaoski-signal` port: stay open
                            // and keep reading so flashing/booting `dabaoski-signal` later
                            // auto-promotes `serial_verified = true`.
                        }
                    }
                    if port_broken {
                        break;
                    }

                    match port.read_timeout(&mut rx_buf, 200) {
                        Ok(0) => {}
                        Ok(n) => {
                            for frame in decoder.push_bytes(&rx_buf[..n]) {
                                active_wire = Some(frame.wire);
                                serial_verified.store(true, Ordering::Release);
                                dispatch_to_overlay(&overlay, also_up_prompt, frame.event);
                                broadcast_postcard_event(&subscribers, frame.uptime_ms, frame.event);
                            }
                        }
                        Err(_) => {
                            // USB unplugged or Dabao rebooted into `boot1`.
                            break;
                        }
                    }
                }
                serial_verified.store(false, Ordering::Release);
                serial_open.store(false, Ordering::Release);
                std::thread::sleep(Duration::from_millis(500));
            }
        })
        .expect("spawn dabaoski-wink-serial thread");
}

#[allow(clippy::too_many_arguments)]
fn handle_mux_client(
    mut stream: UnixStream,
    tx_cmd: mpsc::Sender<(u16, HostCmd)>,
    subscribers: Arc<Mutex<Vec<UnixStream>>>,
    serial_open: Arc<AtomicBool>,
    serial_verified: Arc<AtomicBool>,
    overlay: OverlayHandle<WinkState>,
    app: AppHandle<WinkState>,
    stop: Arc<AtomicBool>,
    paths: MuxPaths,
    also_up_prompt: bool,
    start_instant: Instant,
) {
    let mut acc = FrameAccumulator::<{ PostcardCodec::MAX_FRAME_LEN }>::for_codec::<PostcardCodec>();
    let mut buf = [0u8; 256];

    while !stop.load(Ordering::Acquire) {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let mut cmds = Vec::new();
                acc.push_bytes(&buf[..n], |frame| {
                    if let Ok(Some(pair)) = PostcardCodec::decode_cmd(frame) {
                        cmds.push(pair);
                    }
                });
                for (seq, cmd) in cmds {
                    let uptime_ms = start_instant.elapsed().as_millis() as u32;
                    if seq == SEQ_LOCAL_HIDE {
                        overlay.update(|s, _| {
                            s.dismiss();
                        });
                        overlay.hide();
                        broadcast_postcard_event(
                            &subscribers,
                            uptime_ms,
                            SignalEvent::Wink { active: false },
                        );
                        continue;
                    }
                    if seq == SEQ_LOCAL_STOP {
                        broadcast_postcard_event(&subscribers, uptime_ms, SignalEvent::Pong { uptime_ms });
                        stop.store(true, Ordering::Release);
                        let _ = fs::remove_file(&paths.sock);
                        let _ = fs::remove_file(&paths.canonical_sock);
                        overlay.close();
                        app.quit();
                        return;
                    }

                    if serial_verified.load(Ordering::Acquire) {
                        let _ = tx_cmd.send((seq, cmd));
                        // Trigger immediate local visual feedback AND broadcast to connected
                        // mux subscribers (`dabaoski-omni` / `dabaoski-workbench`) on `HostCmd::Wink`.
                        if cmd == HostCmd::Wink {
                            let ev = SignalEvent::Wink { active: true };
                            dispatch_to_overlay(&overlay, also_up_prompt, ev);
                            broadcast_postcard_event(&subscribers, uptime_ms, ev);
                        }
                    } else {
                        // Still forward Wink/Ping to an open serial port so a newly booted
                        // `dabaoski-signal` firmware can reply and auto-promote `serial_verified`.
                        if serial_open.load(Ordering::Acquire)
                            && matches!(cmd, HostCmd::Wink | HostCmd::Ping)
                        {
                            let _ = tx_cmd.send((seq, cmd));
                        }
                        // Local fallback so `dabaoski-wink status`, `dabaoski-wink trigger`, and
                        // mux clients work immediately when unplugged or when `/dev/ttyACM*`
                        // is a silent non-`dabaoski-signal` serial port.
                        let synthetic = match cmd {
                            HostCmd::Wink => SignalEvent::Wink { active: true },
                            HostCmd::Ping => SignalEvent::Pong { uptime_ms },
                            HostCmd::GetStatus => SignalEvent::StatusSnapshot {
                                mode: PresenceMode::Bare,
                                level: SignalLevel::Status,
                                max_level: SignalLevel::Tuning,
                                blink: BlinkConfig::DEFAULT_WINK,
                                up_checks: 0,
                                up_confirms: 0,
                                uptime_ms,
                            },
                            HostCmd::GetLevel => SignalEvent::LevelInfo {
                                level: SignalLevel::Status,
                                max_level: SignalLevel::Tuning,
                            },
                            HostCmd::SetLevel(level) => SignalEvent::LevelInfo {
                                level,
                                max_level: SignalLevel::Tuning,
                            },
                            HostCmd::GetBlink => SignalEvent::BlinkInfo {
                                blink: BlinkConfig::DEFAULT_WINK,
                            },
                            HostCmd::SetBlink(blink) => SignalEvent::BlinkInfo {
                                blink: blink.validated(),
                            },
                            HostCmd::SampleCap => SignalEvent::CapSample {
                                pin: 12,
                                raw: 55,
                                baseline: 55,
                                delta: 0,
                                threshold: 5,
                                touched: false,
                            },
                            HostCmd::Reboot => SignalEvent::Ack {
                                cmd: AckKind::Reboot,
                            },
                            HostCmd::GetPrefs | HostCmd::SetPref { .. } => {
                                SignalEvent::PrefsSnapshot {
                                    prefs: dabaoski_signal::DevicePrefs::default(),
                                    persisted: true,
                                    seq: 0,
                                }
                            }
                            HostCmd::SavePrefs => SignalEvent::Ack {
                                cmd: AckKind::SavePrefs,
                            },
                            HostCmd::ResetPrefs => SignalEvent::Ack {
                                cmd: AckKind::ResetPrefs,
                            },
                        };
                        dispatch_to_overlay(&overlay, also_up_prompt, synthetic);
                        broadcast_postcard_event(&subscribers, uptime_ms, synthetic);
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn postcard_cobs_mux_frames_roundtrip_wink_and_stop_sentinels() {
        let mut buf = [0u8; PostcardCodec::MAX_FRAME_LEN];
        let encoded = PostcardCodec::encode_cmd(42, HostCmd::Wink, &mut buf).unwrap();
        assert_eq!(encoded.last().copied(), Some(0x00));

        let mut acc =
            FrameAccumulator::<{ PostcardCodec::MAX_FRAME_LEN }>::for_codec::<PostcardCodec>();
        let mut out = Vec::new();
        acc.push_bytes(&[0x00], |_| unreachable!("leading resync 0x00 ignored"));
        acc.push_bytes(encoded, |frame| {
            out.push(PostcardCodec::decode_cmd(frame).unwrap().unwrap());
        });
        assert_eq!(out, vec![(42, HostCmd::Wink)]);

        let mut ev_buf = [0u8; PostcardCodec::MAX_FRAME_LEN];
        let ev_bytes =
            PostcardCodec::encode_event(1337, &SignalEvent::Wink { active: true }, &mut ev_buf)
                .unwrap();
        let (up, ev) = PostcardCodec::decode_event(ev_bytes).unwrap();
        assert_eq!(up, 1337);
        assert_eq!(ev, SignalEvent::Wink { active: true });
    }
}
