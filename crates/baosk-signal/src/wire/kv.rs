//! Symmetric bidirectional `verb [name] key=val` text wire encoding (`wire-kv`).
//!
//! Examples:
//! - Outbound events: `ev up_prompt t=1234\n`,
//!   `ev cap pin=12 raw=142 base=128 delta=14 thr=5 touched=1 t=1254\n`
//! - Outbound replies: `ok level=tuning max=tuning t=5000\n`,
//!   `ok blink count=3 on_ms=120 off_ms=240 t=5000\n`,
//!   `ok pong uptime_ms=5000 t=5000\n`,
//!   `err code=unknown_cmd t=5000\n`
//! - Inbound commands: `level tuning\n`, `level set level=tuning\n`,
//!   `blink count=3 on_ms=120 off_ms=240\n`, `status\n`, `cap\n`, `ping\n`

use core::fmt::Write as _;

use crate::wire::WireCodec;
use crate::wire::buf::BufWriter;
use crate::wire::text_cmd::{encode_text_cmd, parse_text_cmd};
use crate::{
    AckKind, BlinkConfig, CmdError, DevicePrefs, FaultCode, HostCmd, PresenceMode, SignalEvent,
    SignalLevel, WireError, WireFormat,
};

/// Recommended stack buffer size for [`encode_kv`].
pub const MAX_KV_FRAME_LEN: usize = 256;

/// Zero-sized [`WireCodec`] driver for symmetric bidirectional `verb [name] key=val`
/// text framing (`wire-kv`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct KvCodec;

impl WireCodec for KvCodec {
    const NAME: &'static str = "kv";
    const FORMAT: WireFormat = WireFormat::Kv;
    const DELIMITER: u8 = b'\n';
    const IS_BINARY: bool = false;
    const MAX_FRAME_LEN: usize = MAX_KV_FRAME_LEN;

    fn encode_event<'a>(
        uptime_ms: u32,
        event: &SignalEvent,
        out: &'a mut [u8],
    ) -> Result<&'a [u8], WireError> {
        let n = encode_kv(uptime_ms, event, out)?;
        Ok(&out[..n])
    }

    fn decode_event(frame: &[u8]) -> Result<(u32, SignalEvent), WireError> {
        let line = core::str::from_utf8(frame).map_err(|_| WireError::InvalidFormat)?;
        decode_kv_line(line)
    }

    fn encode_cmd<'a>(_seq: u16, cmd: HostCmd, out: &'a mut [u8]) -> Result<&'a [u8], WireError> {
        let n = encode_kv_cmd(cmd, out)?;
        Ok(&out[..n])
    }

    fn decode_cmd(frame: &[u8]) -> Result<Option<(u16, HostCmd)>, WireError> {
        let line = core::str::from_utf8(frame).map_err(|_| WireError::InvalidFormat)?;
        if line.trim().is_empty() {
            return Ok(None);
        }
        match decode_kv_cmd(line) {
            Ok(cmd) => Ok(Some((0, cmd))),
            Err(CmdError::UnknownCmd) => Err(WireError::UnknownCmd),
            Err(CmdError::InvalidArgs) => Err(WireError::InvalidValue),
            Err(_) => Err(WireError::InvalidFormat),
        }
    }
}

/// Encode `(uptime_ms, event)` as a single `\n`-terminated symmetric KV line.
pub fn encode_kv(uptime_ms: u32, event: &SignalEvent, buf: &mut [u8]) -> Result<usize, WireError> {
    let mut w = BufWriter::new(buf);
    let res = match *event {
        SignalEvent::BootReady { mode } => {
            writeln!(w, "ev boot_ready mode={} t={}", mode.as_str(), uptime_ms)
        }
        SignalEvent::UpPrompt => writeln!(w, "ev up_prompt t={}", uptime_ms),
        SignalEvent::UpConfirmed => writeln!(w, "ev up_confirmed t={}", uptime_ms),
        SignalEvent::UpDeclined => writeln!(w, "ev up_declined t={}", uptime_ms),
        SignalEvent::UpCancelled => writeln!(w, "ev up_cancelled t={}", uptime_ms),
        SignalEvent::Wink { active } => {
            writeln!(w, "ev wink active={} t={}", u8::from(active), uptime_ms)
        }
        SignalEvent::Fault { code } => {
            writeln!(w, "ev fault code={} t={}", code.as_str(), uptime_ms)
        }
        SignalEvent::StatusSnapshot {
            mode,
            level,
            max_level,
            blink,
            up_checks,
            up_confirms,
            uptime_ms: snap_uptime,
        } => writeln!(
            w,
            "ok status mode={} level={} max={} count={} on_ms={} off_ms={} up_checks={} up_confirms={} uptime_ms={} t={}",
            mode.as_str(),
            level.as_str(),
            max_level.as_str(),
            blink.count,
            blink.on_ms,
            blink.off_ms,
            up_checks,
            up_confirms,
            snap_uptime,
            uptime_ms,
        ),
        SignalEvent::LevelInfo { level, max_level } => writeln!(
            w,
            "ok level={} max={} t={}",
            level.as_str(),
            max_level.as_str(),
            uptime_ms,
        ),
        SignalEvent::BlinkInfo { blink } => writeln!(
            w,
            "ok blink count={} on_ms={} off_ms={} t={}",
            blink.count, blink.on_ms, blink.off_ms, uptime_ms,
        ),
        SignalEvent::Ack { cmd } => {
            writeln!(w, "ok ack cmd={} t={}", cmd.as_str(), uptime_ms)
        }
        SignalEvent::Err { code } => {
            writeln!(w, "err code={} t={}", code.as_str(), uptime_ms)
        }
        SignalEvent::Pong {
            uptime_ms: pong_uptime,
        } => writeln!(w, "ok pong uptime_ms={} t={}", pong_uptime, uptime_ms),
        SignalEvent::CapCalibrated {
            pin,
            baseline,
            threshold,
        } => writeln!(
            w,
            "ev cap_cal pin={} base={} thr={} t={}",
            pin, baseline, threshold, uptime_ms,
        ),
        SignalEvent::CapSample {
            pin,
            raw,
            baseline,
            delta,
            threshold,
            touched,
        } => writeln!(
            w,
            "ev cap pin={} raw={} base={} delta={} thr={} touched={} t={}",
            pin,
            raw,
            baseline,
            delta,
            threshold,
            u8::from(touched),
            uptime_ms,
        ),
        SignalEvent::PrefsSnapshot {
            prefs,
            persisted,
            seq,
        } => writeln!(
            w,
            "ok prefs cap_threshold={} cap_debounce={} blink_count={} blink_on_ms={} blink_off_ms={} boot_level={} led_dim={} saved={} seq={} t={}",
            prefs.captouch_threshold,
            prefs.captouch_debounce_ticks,
            prefs.blink_count,
            prefs.blink_on_ms,
            prefs.blink_off_ms,
            prefs.boot_signal_level.as_str(),
            u8::from(prefs.led_dim),
            u8::from(persisted),
            seq,
            uptime_ms,
        ),
    };
    if res.is_err() {
        return Err(WireError::BufferTooSmall);
    }
    w.finish()
}

/// Encode a host command in symmetric KV text style.
pub fn encode_kv_cmd(cmd: HostCmd, buf: &mut [u8]) -> Result<usize, WireError> {
    encode_text_cmd(cmd, true, buf)
}

/// Parse an inbound text command line for KV sessions.
pub fn decode_kv_cmd(line: &str) -> Result<HostCmd, CmdError> {
    parse_text_cmd(line)
}

/// Zero-alloc decoder for outbound KV lines produced by [`encode_kv`].
///
/// Accepts optional `t=<ms>` (defaults to `0` if omitted) and booleans as
/// `0`/`1`/`true`/`false`.
pub fn decode_kv_line(line: &str) -> Result<(u32, SignalEvent), WireError> {
    let s = line.trim();
    if s.is_empty() {
        return Err(WireError::InvalidFormat);
    }

    let mut tokens = s.split_ascii_whitespace();
    let kind = tokens.next().ok_or(WireError::InvalidFormat)?;

    match kind {
        "ev" => {
            let name = tokens.next().ok_or(WireError::InvalidFormat)?;
            let fields = KvFields::parse(tokens)?;
            let event = match name {
                "boot_ready" => SignalEvent::BootReady {
                    mode: fields.mode.ok_or(WireError::MissingField)?,
                },
                "up_prompt" => SignalEvent::UpPrompt,
                "up_confirmed" => SignalEvent::UpConfirmed,
                "up_declined" => SignalEvent::UpDeclined,
                "up_cancelled" => SignalEvent::UpCancelled,
                "wink" => SignalEvent::Wink {
                    active: fields.active.ok_or(WireError::MissingField)?,
                },
                "fault" => {
                    let cs = fields.code.ok_or(WireError::MissingField)?;
                    let code = FaultCode::from_str_name(cs).ok_or(WireError::InvalidValue)?;
                    SignalEvent::Fault { code }
                }
                "cap_cal" => SignalEvent::CapCalibrated {
                    pin: fields.pin.ok_or(WireError::MissingField)?,
                    baseline: fields.base.ok_or(WireError::MissingField)?,
                    threshold: fields.thr.ok_or(WireError::MissingField)?,
                },
                "cap" => SignalEvent::CapSample {
                    pin: fields.pin.ok_or(WireError::MissingField)?,
                    raw: fields.raw.ok_or(WireError::MissingField)?,
                    baseline: fields.base.ok_or(WireError::MissingField)?,
                    delta: fields.delta.ok_or(WireError::MissingField)?,
                    threshold: fields.thr.ok_or(WireError::MissingField)?,
                    touched: fields.touched.ok_or(WireError::MissingField)?,
                },
                _ => return Err(WireError::UnknownEvent),
            };
            Ok((fields.t, event))
        }
        "ok" => {
            let first = tokens.next().ok_or(WireError::InvalidFormat)?;
            if first.contains('=') {
                // e.g. `ok level=tuning max=tuning [t=1234]`
                let fields = KvFields::parse(core::iter::once(first).chain(tokens))?;
                let event = SignalEvent::LevelInfo {
                    level: fields.level.ok_or(WireError::MissingField)?,
                    max_level: fields.max_level.ok_or(WireError::MissingField)?,
                };
                Ok((fields.t, event))
            } else {
                let fields = KvFields::parse(tokens)?;
                let event = match first {
                    "status" => SignalEvent::StatusSnapshot {
                        mode: fields.mode.ok_or(WireError::MissingField)?,
                        level: fields.level.ok_or(WireError::MissingField)?,
                        max_level: fields.max_level.ok_or(WireError::MissingField)?,
                        blink: BlinkConfig {
                            count: fields.count.ok_or(WireError::MissingField)?,
                            on_ms: fields.on_ms.ok_or(WireError::MissingField)?,
                            off_ms: fields.off_ms.ok_or(WireError::MissingField)?,
                        },
                        up_checks: fields.up_checks.ok_or(WireError::MissingField)?,
                        up_confirms: fields.up_confirms.ok_or(WireError::MissingField)?,
                        uptime_ms: fields.uptime_ms.ok_or(WireError::MissingField)?,
                    },
                    "level" => SignalEvent::LevelInfo {
                        level: fields.level.ok_or(WireError::MissingField)?,
                        max_level: fields.max_level.ok_or(WireError::MissingField)?,
                    },
                    "blink" => SignalEvent::BlinkInfo {
                        blink: BlinkConfig {
                            count: fields.count.ok_or(WireError::MissingField)?,
                            on_ms: fields.on_ms.ok_or(WireError::MissingField)?,
                            off_ms: fields.off_ms.ok_or(WireError::MissingField)?,
                        },
                    },
                    "ack" => {
                        let cs = fields.cmd.ok_or(WireError::MissingField)?;
                        let cmd = AckKind::from_str_name(cs).ok_or(WireError::InvalidValue)?;
                        SignalEvent::Ack { cmd }
                    }
                    "pong" => SignalEvent::Pong {
                        uptime_ms: fields.uptime_ms.unwrap_or(fields.t),
                    },
                    "prefs" => SignalEvent::PrefsSnapshot {
                        prefs: DevicePrefs {
                            captouch_threshold: fields.cap_threshold.ok_or(WireError::MissingField)?,
                            captouch_debounce_ticks: fields
                                .cap_debounce
                                .ok_or(WireError::MissingField)?,
                            blink_count: fields.count.ok_or(WireError::MissingField)?,
                            blink_on_ms: fields.on_ms.ok_or(WireError::MissingField)?,
                            blink_off_ms: fields.off_ms.ok_or(WireError::MissingField)?,
                            boot_signal_level: fields.boot_level.ok_or(WireError::MissingField)?,
                            led_dim: fields.led_dim.ok_or(WireError::MissingField)?,
                        },
                        persisted: fields.saved.ok_or(WireError::MissingField)?,
                        seq: fields.seq.ok_or(WireError::MissingField)?,
                    },
                    _ => return Err(WireError::UnknownEvent),
                };
                Ok((fields.t, event))
            }
        }
        "err" => {
            let fields = KvFields::parse(tokens)?;
            let cs = fields.code.ok_or(WireError::MissingField)?;
            let code = CmdError::from_str_name(cs).ok_or(WireError::InvalidValue)?;
            Ok((fields.t, SignalEvent::Err { code }))
        }
        _ => Err(WireError::InvalidFormat),
    }
}

#[derive(Default)]
struct KvFields<'a> {
    t: u32,
    mode: Option<PresenceMode>,
    active: Option<bool>,
    code: Option<&'a str>,
    cmd: Option<&'a str>,
    level: Option<SignalLevel>,
    max_level: Option<SignalLevel>,
    count: Option<u8>,
    on_ms: Option<u16>,
    off_ms: Option<u16>,
    up_checks: Option<u32>,
    up_confirms: Option<u32>,
    uptime_ms: Option<u32>,
    pin: Option<u8>,
    raw: Option<u32>,
    base: Option<u32>,
    delta: Option<u32>,
    thr: Option<u32>,
    touched: Option<bool>,
    cap_threshold: Option<u16>,
    cap_debounce: Option<u8>,
    boot_level: Option<SignalLevel>,
    led_dim: Option<bool>,
    saved: Option<bool>,
    seq: Option<u32>,
}

impl<'a> KvFields<'a> {
    fn parse(tokens: impl Iterator<Item = &'a str>) -> Result<Self, WireError> {
        let mut f = Self::default();
        for tok in tokens {
            let (k, v) = tok.split_once('=').ok_or(WireError::InvalidFormat)?;
            match k {
                "t" => f.t = v.parse().map_err(|_| WireError::InvalidValue)?,
                "mode" => {
                    f.mode = Some(PresenceMode::from_str_name(v).ok_or(WireError::InvalidValue)?);
                }
                "active" => f.active = Some(parse_kv_bool(v)?),
                "code" => f.code = Some(v),
                "cmd" => f.cmd = Some(v),
                "level" => {
                    f.level = Some(SignalLevel::from_str_name(v).ok_or(WireError::InvalidValue)?);
                }
                "max" => {
                    f.max_level =
                        Some(SignalLevel::from_str_name(v).ok_or(WireError::InvalidValue)?);
                }
                "count" | "blink_count" => {
                    f.count = Some(v.parse().map_err(|_| WireError::InvalidValue)?);
                }
                "on_ms" | "blink_on_ms" => {
                    f.on_ms = Some(v.parse().map_err(|_| WireError::InvalidValue)?);
                }
                "off_ms" | "blink_off_ms" => {
                    f.off_ms = Some(v.parse().map_err(|_| WireError::InvalidValue)?);
                }
                "up_checks" => {
                    f.up_checks = Some(v.parse().map_err(|_| WireError::InvalidValue)?);
                }
                "up_confirms" => {
                    f.up_confirms = Some(v.parse().map_err(|_| WireError::InvalidValue)?);
                }
                "uptime_ms" => {
                    f.uptime_ms = Some(v.parse().map_err(|_| WireError::InvalidValue)?);
                }
                "pin" => f.pin = Some(v.parse().map_err(|_| WireError::InvalidValue)?),
                "raw" => f.raw = Some(v.parse().map_err(|_| WireError::InvalidValue)?),
                "base" => f.base = Some(v.parse().map_err(|_| WireError::InvalidValue)?),
                "delta" | "d" => f.delta = Some(v.parse().map_err(|_| WireError::InvalidValue)?),
                "thr" => f.thr = Some(v.parse().map_err(|_| WireError::InvalidValue)?),
                "touched" | "touch" => f.touched = Some(parse_kv_bool(v)?),
                "cap_threshold" => {
                    f.cap_threshold = Some(v.parse().map_err(|_| WireError::InvalidValue)?);
                }
                "cap_debounce" => {
                    f.cap_debounce = Some(v.parse().map_err(|_| WireError::InvalidValue)?);
                }
                "boot_level" => {
                    f.boot_level =
                        Some(SignalLevel::from_str_name(v).ok_or(WireError::InvalidValue)?);
                }
                "led_dim" => f.led_dim = Some(parse_kv_bool(v)?),
                "saved" | "persisted" => f.saved = Some(parse_kv_bool(v)?),
                "seq" => f.seq = Some(v.parse().map_err(|_| WireError::InvalidValue)?),
                _ => {}
            }
        }
        Ok(f)
    }
}

fn parse_kv_bool(s: &str) -> Result<bool, WireError> {
    match s {
        "1" | "true" => Ok(true),
        "0" | "false" => Ok(false),
        _ => Err(WireError::InvalidValue),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kv_roundtrip_all_events() {
        let events = [
            (10, SignalEvent::BootReady { mode: PresenceMode::Bare }),
            (1234, SignalEvent::UpPrompt),
            (1300, SignalEvent::UpConfirmed),
            (1400, SignalEvent::UpDeclined),
            (1500, SignalEvent::UpCancelled),
            (1600, SignalEvent::Wink { active: false }),
            (
                1700,
                SignalEvent::Fault {
                    code: FaultCode::TrngFault,
                },
            ),
            (
                5000,
                SignalEvent::StatusSnapshot {
                    mode: PresenceMode::Gpio,
                    level: SignalLevel::Telemetry,
                    max_level: SignalLevel::Tuning,
                    blink: BlinkConfig {
                        count: 4,
                        on_ms: 80,
                        off_ms: 80,
                    },
                    up_checks: 2,
                    up_confirms: 2,
                    uptime_ms: 5000,
                },
            ),
            (
                5100,
                SignalEvent::LevelInfo {
                    level: SignalLevel::Tuning,
                    max_level: SignalLevel::Tuning,
                },
            ),
            (
                5200,
                SignalEvent::BlinkInfo {
                    blink: BlinkConfig {
                        count: 3,
                        on_ms: 120,
                        off_ms: 240,
                    },
                },
            ),
            (
                5300,
                SignalEvent::Ack {
                    cmd: AckKind::SetLevel,
                },
            ),
            (
                5400,
                SignalEvent::Err {
                    code: CmdError::UnknownCmd,
                },
            ),
            (5500, SignalEvent::Pong { uptime_ms: 5500 }),
            (
                600,
                SignalEvent::CapCalibrated {
                    pin: 12,
                    baseline: 128,
                    threshold: 5,
                },
            ),
            (
                1254,
                SignalEvent::CapSample {
                    pin: 12,
                    raw: 142,
                    baseline: 128,
                    delta: 14,
                    threshold: 5,
                    touched: true,
                },
            ),
            (
                6000,
                SignalEvent::PrefsSnapshot {
                    prefs: DevicePrefs {
                        captouch_threshold: 8,
                        captouch_debounce_ticks: 4,
                        blink_count: 2,
                        blink_on_ms: 150,
                        blink_off_ms: 350,
                        boot_signal_level: SignalLevel::Telemetry,
                        led_dim: true,
                    },
                    persisted: true,
                    seq: 42,
                },
            ),
        ];

        let mut buf = [0u8; MAX_KV_FRAME_LEN];
        for (t, ev) in events {
            let n = encode_kv(t, &ev, &mut buf).unwrap();
            let line = core::str::from_utf8(&buf[..n]).unwrap();
            assert!(line.ends_with('\n'));
            let (dec_t, dec_ev) = decode_kv_line(line).unwrap();
            assert_eq!(dec_t, t);
            assert_eq!(dec_ev, ev);
        }
        for ack in [AckKind::Wink, AckKind::SavePrefs, AckKind::ResetPrefs] {
            let ev = SignalEvent::Ack { cmd: ack };
            let n = encode_kv(5350, &ev, &mut buf).unwrap();
            assert_eq!(
                decode_kv_line(core::str::from_utf8(&buf[..n]).unwrap()).unwrap(),
                (5350, ev)
            );
        }
    }

    #[test]
    fn kv_accepts_compact_replies_without_t() {
        assert_eq!(
            decode_kv_line("ok level=tuning max=tuning\n"),
            Ok((
                0,
                SignalEvent::LevelInfo {
                    level: SignalLevel::Tuning,
                    max_level: SignalLevel::Tuning,
                }
            ))
        );
        assert_eq!(
            decode_kv_line("ok blink count=3 on_ms=120 off_ms=240\n"),
            Ok((
                0,
                SignalEvent::BlinkInfo {
                    blink: BlinkConfig {
                        count: 3,
                        on_ms: 120,
                        off_ms: 240,
                    }
                }
            ))
        );
        assert_eq!(
            decode_kv_line("ok pong uptime_ms=5000\n"),
            Ok((0, SignalEvent::Pong { uptime_ms: 5000 }))
        );
        assert_eq!(
            decode_kv_line("err code=unknown_cmd\n"),
            Ok((
                0,
                SignalEvent::Err {
                    code: CmdError::UnknownCmd
                }
            ))
        );
    }
}
