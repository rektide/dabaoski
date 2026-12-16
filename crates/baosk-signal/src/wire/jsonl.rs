//! Compact zero-alloc JSONL wire encoding (`wire-jsonl`).
//!
//! Outbound frames are compact single-line JSON objects terminated by `\n`
//! formatted directly into a caller-supplied stack buffer (`[u8; 192]`) with
//! no `serde_json` or heap allocation. Inbound host commands use
//! [`crate::wire::text_cmd::parse_text_cmd`].

use core::fmt::Write as _;

use crate::wire::WireCodec;
use crate::wire::buf::BufWriter;
use crate::wire::text_cmd::{encode_text_cmd, parse_text_cmd};
use crate::{
    AckKind, BlinkConfig, CmdError, DevicePrefs, FaultCode, HostCmd, PresenceMode, SignalEvent,
    SignalLevel, WireError, WireFormat,
};

/// Recommended stack buffer size for [`encode_jsonl`].
pub const MAX_JSONL_FRAME_LEN: usize = 256;

/// Zero-sized [`WireCodec`] driver for compact zero-alloc JSONL outbound + text
/// command inbound framing (`wire-jsonl`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct JsonlCodec;

impl WireCodec for JsonlCodec {
    const NAME: &'static str = "jsonl";
    const FORMAT: WireFormat = WireFormat::Jsonl;
    const DELIMITER: u8 = b'\n';
    const IS_BINARY: bool = false;
    const MAX_FRAME_LEN: usize = MAX_JSONL_FRAME_LEN;

    fn encode_event<'a>(
        uptime_ms: u32,
        event: &SignalEvent,
        out: &'a mut [u8],
    ) -> Result<&'a [u8], WireError> {
        let n = encode_jsonl(uptime_ms, event, out)?;
        Ok(&out[..n])
    }

    fn decode_event(frame: &[u8]) -> Result<(u32, SignalEvent), WireError> {
        let line = core::str::from_utf8(frame).map_err(|_| WireError::InvalidFormat)?;
        decode_jsonl_line(line)
    }

    fn encode_cmd<'a>(_seq: u16, cmd: HostCmd, out: &'a mut [u8]) -> Result<&'a [u8], WireError> {
        let n = encode_jsonl_cmd(cmd, out)?;
        Ok(&out[..n])
    }

    fn decode_cmd(frame: &[u8]) -> Result<Option<(u16, HostCmd)>, WireError> {
        let line = core::str::from_utf8(frame).map_err(|_| WireError::InvalidFormat)?;
        if line.trim().is_empty() {
            return Ok(None);
        }
        match decode_jsonl_cmd(line) {
            Ok(cmd) => Ok(Some((0, cmd))),
            Err(CmdError::UnknownCmd) => Err(WireError::UnknownCmd),
            Err(CmdError::InvalidArgs) => Err(WireError::InvalidValue),
            Err(_) => Err(WireError::InvalidFormat),
        }
    }
}

/// Encode `(uptime_ms, event)` as a single `\n`-terminated JSONL frame.
pub fn encode_jsonl(
    uptime_ms: u32,
    event: &SignalEvent,
    buf: &mut [u8],
) -> Result<usize, WireError> {
    let mut w = BufWriter::new(buf);
    let res = match *event {
        SignalEvent::BootReady { mode } => {
            writeln!(w, r#"{{"ev":"boot_ready","mode":"{}","t":{}}}"#, mode.as_str(), uptime_ms)
        }
        SignalEvent::UpPrompt => writeln!(w, r#"{{"ev":"up_prompt","t":{}}}"#, uptime_ms),
        SignalEvent::UpConfirmed => writeln!(w, r#"{{"ev":"up_confirmed","t":{}}}"#, uptime_ms),
        SignalEvent::UpDeclined => writeln!(w, r#"{{"ev":"up_declined","t":{}}}"#, uptime_ms),
        SignalEvent::UpCancelled => writeln!(w, r#"{{"ev":"up_cancelled","t":{}}}"#, uptime_ms),
        SignalEvent::Wink { active } => {
            writeln!(w, r#"{{"ev":"wink","active":{},"t":{}}}"#, active, uptime_ms)
        }
        SignalEvent::Fault { code } => {
            writeln!(w, r#"{{"ev":"fault","code":"{}","t":{}}}"#, code.as_str(), uptime_ms)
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
            r#"{{"ev":"status","mode":"{}","level":"{}","max":"{}","blink_count":{},"blink_on_ms":{},"blink_off_ms":{},"up_checks":{},"up_confirms":{},"uptime_ms":{},"t":{}}}"#,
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
            r#"{{"ev":"level","level":"{}","max":"{}","t":{}}}"#,
            level.as_str(),
            max_level.as_str(),
            uptime_ms,
        ),
        SignalEvent::BlinkInfo { blink } => writeln!(
            w,
            r#"{{"ev":"blink","count":{},"on_ms":{},"off_ms":{},"t":{}}}"#,
            blink.count, blink.on_ms, blink.off_ms, uptime_ms,
        ),
        SignalEvent::Ack { cmd } => {
            writeln!(w, r#"{{"ev":"ack","cmd":"{}","t":{}}}"#, cmd.as_str(), uptime_ms)
        }
        SignalEvent::Err { code } => {
            writeln!(w, r#"{{"ev":"err","code":"{}","t":{}}}"#, code.as_str(), uptime_ms)
        }
        SignalEvent::Pong {
            uptime_ms: pong_uptime,
        } => writeln!(
            w,
            r#"{{"ev":"pong","uptime_ms":{},"t":{}}}"#,
            pong_uptime, uptime_ms
        ),
        SignalEvent::CapCalibrated {
            pin,
            baseline,
            threshold,
        } => writeln!(
            w,
            r#"{{"ev":"cap_cal","pin":{},"base":{},"thr":{},"t":{}}}"#,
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
            r#"{{"ev":"cap","pin":{},"raw":{},"base":{},"d":{},"thr":{},"touch":{},"t":{}}}"#,
            pin, raw, baseline, delta, threshold, touched, uptime_ms,
        ),
        SignalEvent::PrefsSnapshot {
            prefs,
            persisted,
            seq,
        } => writeln!(
            w,
            r#"{{"ev":"prefs","cap_threshold":{},"cap_debounce":{},"blink_count":{},"blink_on_ms":{},"blink_off_ms":{},"boot_level":"{}","led_dim":{},"saved":{},"seq":{},"t":{}}}"#,
            prefs.captouch_threshold,
            prefs.captouch_debounce_ticks,
            prefs.blink_count,
            prefs.blink_on_ms,
            prefs.blink_off_ms,
            prefs.boot_signal_level.as_str(),
            prefs.led_dim,
            persisted,
            seq,
            uptime_ms,
        ),
    };
    if res.is_err() {
        return Err(WireError::BufferTooSmall);
    }
    w.finish()
}

/// Encode a host command in concise text form for JSONL sessions.
pub fn encode_jsonl_cmd(cmd: HostCmd, buf: &mut [u8]) -> Result<usize, WireError> {
    encode_text_cmd(cmd, false, buf)
}

/// Parse an inbound text command line for JSONL sessions.
pub fn decode_jsonl_cmd(line: &str) -> Result<HostCmd, CmdError> {
    parse_text_cmd(line)
}

/// Zero-alloc decoder for flat JSONL frames produced by [`encode_jsonl`].
pub fn decode_jsonl_line(line: &str) -> Result<(u32, SignalEvent), WireError> {
    let s = line.trim();
    let inner = s
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .ok_or(WireError::InvalidFormat)?;

    let mut ev: Option<&str> = None;
    let mut t: u32 = 0;

    let mut mode: Option<PresenceMode> = None;
    let mut active: Option<bool> = None;
    let mut code_str: Option<&str> = None;
    let mut cmd_str: Option<&str> = None;
    let mut level: Option<SignalLevel> = None;
    let mut max_level: Option<SignalLevel> = None;
    let mut count: Option<u8> = None;
    let mut on_ms: Option<u16> = None;
    let mut off_ms: Option<u16> = None;
    let mut up_checks: Option<u32> = None;
    let mut up_confirms: Option<u32> = None;
    let mut uptime_ms_field: Option<u32> = None;
    let mut pin: Option<u8> = None;
    let mut raw: Option<u32> = None;
    let mut base: Option<u32> = None;
    let mut delta: Option<u32> = None;
    let mut thr: Option<u32> = None;
    let mut touch: Option<bool> = None;
    let mut cap_threshold: Option<u16> = None;
    let mut cap_debounce: Option<u8> = None;
    let mut boot_level: Option<SignalLevel> = None;
    let mut led_dim: Option<bool> = None;
    let mut saved: Option<bool> = None;
    let mut seq: Option<u32> = None;

    for pair in inner.split(',') {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        let (k_raw, v_raw) = pair.split_once(':').ok_or(WireError::InvalidFormat)?;
        let key = unquote(k_raw.trim()).ok_or(WireError::InvalidFormat)?;
        let val = v_raw.trim();

        match key {
            "ev" => ev = Some(unquote(val).ok_or(WireError::InvalidValue)?),
            "t" => t = val.parse().map_err(|_| WireError::InvalidValue)?,
            "mode" => {
                let m = unquote(val).ok_or(WireError::InvalidValue)?;
                mode = Some(PresenceMode::from_str_name(m).ok_or(WireError::InvalidValue)?);
            }
            "active" => active = Some(parse_json_bool(val)?),
            "code" => code_str = Some(unquote(val).ok_or(WireError::InvalidValue)?),
            "cmd" => cmd_str = Some(unquote(val).ok_or(WireError::InvalidValue)?),
            "level" => {
                let l = unquote(val).ok_or(WireError::InvalidValue)?;
                level = Some(SignalLevel::from_str_name(l).ok_or(WireError::InvalidValue)?);
            }
            "max" => {
                let l = unquote(val).ok_or(WireError::InvalidValue)?;
                max_level = Some(SignalLevel::from_str_name(l).ok_or(WireError::InvalidValue)?);
            }
            "count" | "blink_count" => {
                count = Some(val.parse().map_err(|_| WireError::InvalidValue)?);
            }
            "on_ms" | "blink_on_ms" => {
                on_ms = Some(val.parse().map_err(|_| WireError::InvalidValue)?);
            }
            "off_ms" | "blink_off_ms" => {
                off_ms = Some(val.parse().map_err(|_| WireError::InvalidValue)?);
            }
            "up_checks" => up_checks = Some(val.parse().map_err(|_| WireError::InvalidValue)?),
            "up_confirms" => up_confirms = Some(val.parse().map_err(|_| WireError::InvalidValue)?),
            "uptime_ms" => {
                uptime_ms_field = Some(val.parse().map_err(|_| WireError::InvalidValue)?);
            }
            "pin" => pin = Some(val.parse().map_err(|_| WireError::InvalidValue)?),
            "raw" => raw = Some(val.parse().map_err(|_| WireError::InvalidValue)?),
            "base" => base = Some(val.parse().map_err(|_| WireError::InvalidValue)?),
            "d" | "delta" => delta = Some(val.parse().map_err(|_| WireError::InvalidValue)?),
            "thr" => thr = Some(val.parse().map_err(|_| WireError::InvalidValue)?),
            "touch" | "touched" => touch = Some(parse_json_bool(val)?),
            "cap_threshold" => {
                cap_threshold = Some(val.parse().map_err(|_| WireError::InvalidValue)?);
            }
            "cap_debounce" => {
                cap_debounce = Some(val.parse().map_err(|_| WireError::InvalidValue)?);
            }
            "boot_level" => {
                let l = unquote(val).ok_or(WireError::InvalidValue)?;
                boot_level = Some(SignalLevel::from_str_name(l).ok_or(WireError::InvalidValue)?);
            }
            "led_dim" => led_dim = Some(parse_json_bool(val)?),
            "saved" | "persisted" => saved = Some(parse_json_bool(val)?),
            "seq" => seq = Some(val.parse().map_err(|_| WireError::InvalidValue)?),
            _ => {}
        }
    }

    let event = match ev.ok_or(WireError::MissingField)? {
        "boot_ready" => SignalEvent::BootReady {
            mode: mode.ok_or(WireError::MissingField)?,
        },
        "up_prompt" => SignalEvent::UpPrompt,
        "up_confirmed" => SignalEvent::UpConfirmed,
        "up_declined" => SignalEvent::UpDeclined,
        "up_cancelled" => SignalEvent::UpCancelled,
        "wink" => SignalEvent::Wink {
            active: active.ok_or(WireError::MissingField)?,
        },
        "fault" => {
            let cs = code_str.ok_or(WireError::MissingField)?;
            let code = FaultCode::from_str_name(cs).ok_or(WireError::InvalidValue)?;
            SignalEvent::Fault { code }
        }
        "status" => SignalEvent::StatusSnapshot {
            mode: mode.ok_or(WireError::MissingField)?,
            level: level.ok_or(WireError::MissingField)?,
            max_level: max_level.ok_or(WireError::MissingField)?,
            blink: BlinkConfig {
                count: count.ok_or(WireError::MissingField)?,
                on_ms: on_ms.ok_or(WireError::MissingField)?,
                off_ms: off_ms.ok_or(WireError::MissingField)?,
            },
            up_checks: up_checks.ok_or(WireError::MissingField)?,
            up_confirms: up_confirms.ok_or(WireError::MissingField)?,
            uptime_ms: uptime_ms_field.ok_or(WireError::MissingField)?,
        },
        "level" => SignalEvent::LevelInfo {
            level: level.ok_or(WireError::MissingField)?,
            max_level: max_level.ok_or(WireError::MissingField)?,
        },
        "blink" => SignalEvent::BlinkInfo {
            blink: BlinkConfig {
                count: count.ok_or(WireError::MissingField)?,
                on_ms: on_ms.ok_or(WireError::MissingField)?,
                off_ms: off_ms.ok_or(WireError::MissingField)?,
            },
        },
        "ack" => {
            let cs = cmd_str.ok_or(WireError::MissingField)?;
            let cmd = AckKind::from_str_name(cs).ok_or(WireError::InvalidValue)?;
            SignalEvent::Ack { cmd }
        }
        "err" => {
            let cs = code_str.ok_or(WireError::MissingField)?;
            let code = CmdError::from_str_name(cs).ok_or(WireError::InvalidValue)?;
            SignalEvent::Err { code }
        }
        "pong" => SignalEvent::Pong {
            uptime_ms: uptime_ms_field.unwrap_or(t),
        },
        "cap_cal" => SignalEvent::CapCalibrated {
            pin: pin.ok_or(WireError::MissingField)?,
            baseline: base.ok_or(WireError::MissingField)?,
            threshold: thr.ok_or(WireError::MissingField)?,
        },
        "cap" => SignalEvent::CapSample {
            pin: pin.ok_or(WireError::MissingField)?,
            raw: raw.ok_or(WireError::MissingField)?,
            baseline: base.ok_or(WireError::MissingField)?,
            delta: delta.ok_or(WireError::MissingField)?,
            threshold: thr.ok_or(WireError::MissingField)?,
            touched: touch.ok_or(WireError::MissingField)?,
        },
        "prefs" => SignalEvent::PrefsSnapshot {
            prefs: DevicePrefs {
                captouch_threshold: cap_threshold.ok_or(WireError::MissingField)?,
                captouch_debounce_ticks: cap_debounce.ok_or(WireError::MissingField)?,
                blink_count: count.ok_or(WireError::MissingField)?,
                blink_on_ms: on_ms.ok_or(WireError::MissingField)?,
                blink_off_ms: off_ms.ok_or(WireError::MissingField)?,
                boot_signal_level: boot_level.ok_or(WireError::MissingField)?,
                led_dim: led_dim.ok_or(WireError::MissingField)?,
            },
            persisted: saved.ok_or(WireError::MissingField)?,
            seq: seq.ok_or(WireError::MissingField)?,
        },
        _ => return Err(WireError::UnknownEvent),
    };

    Ok((t, event))
}

fn unquote(s: &str) -> Option<&str> {
    s.strip_prefix('"')?.strip_suffix('"')
}

fn parse_json_bool(s: &str) -> Result<bool, WireError> {
    match s {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(WireError::InvalidValue),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_events() -> [(u32, SignalEvent); 16] {
        [
            (10, SignalEvent::BootReady { mode: PresenceMode::Bare }),
            (100, SignalEvent::UpPrompt),
            (250, SignalEvent::UpConfirmed),
            (300, SignalEvent::UpDeclined),
            (350, SignalEvent::UpCancelled),
            (400, SignalEvent::Wink { active: true }),
            (
                450,
                SignalEvent::Fault {
                    code: FaultCode::CaptouchInitFailed,
                },
            ),
            (
                5000,
                SignalEvent::StatusSnapshot {
                    mode: PresenceMode::Bio,
                    level: SignalLevel::Tuning,
                    max_level: SignalLevel::Tuning,
                    blink: BlinkConfig {
                        count: 3,
                        on_ms: 120,
                        off_ms: 240,
                    },
                    up_checks: 7,
                    up_confirms: 6,
                    uptime_ms: 5000,
                },
            ),
            (
                5100,
                SignalEvent::LevelInfo {
                    level: SignalLevel::Telemetry,
                    max_level: SignalLevel::Tuning,
                },
            ),
            (
                5200,
                SignalEvent::BlinkInfo {
                    blink: BlinkConfig {
                        count: 0,
                        on_ms: 200,
                        off_ms: 300,
                    },
                },
            ),
            (
                5300,
                SignalEvent::Ack {
                    cmd: AckKind::SetBlink,
                },
            ),
            (
                5400,
                SignalEvent::Err {
                    code: CmdError::RebootDisabled,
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
        ]
    }

    #[test]
    fn jsonl_roundtrip_all_events() {
        let mut buf = [0u8; MAX_JSONL_FRAME_LEN];
        for (uptime_ms, event) in sample_events() {
            let len = encode_jsonl(uptime_ms, &event, &mut buf).unwrap();
            let line = core::str::from_utf8(&buf[..len]).unwrap();
            assert!(line.ends_with('\n'));
            let (dec_t, dec_ev) = decode_jsonl_line(line).unwrap();
            assert_eq!(dec_t, uptime_ms);
            assert_eq!(dec_ev, event);
        }
        for ack in [AckKind::Wink, AckKind::SavePrefs, AckKind::ResetPrefs] {
            let ev = SignalEvent::Ack { cmd: ack };
            let len = encode_jsonl(5350, &ev, &mut buf).unwrap();
            assert_eq!(
                decode_jsonl_line(core::str::from_utf8(&buf[..len]).unwrap()).unwrap(),
                (5350, ev)
            );
        }
    }

    #[test]
    fn jsonl_buffer_too_small_returns_error() {
        let mut small = [0u8; 8];
        assert_eq!(
            encode_jsonl(1234, &SignalEvent::UpPrompt, &mut small),
            Err(WireError::BufferTooSmall)
        );
    }
}
