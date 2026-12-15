//! Shared zero-alloc ASCII command parser and encoder for `wire-jsonl` and `wire-kv`.
//!
//! Accepts both concise CLI-style and symmetric KV-style commands:
//! - `ping`
//! - `status` | `get status`
//! - `cap` | `get cap` | `sample_cap` | `sample cap`
//! - `level` | `get level`
//! - `level <lvl>` | `level set <lvl>` | `level set level=<lvl>` | `level level=<lvl>` | `set level <lvl>`
//! - `blink` | `get blink`
//! - `blink <count> <on_ms> <off_ms>`
//! - `blink [set] count=<c> on_ms=<on> off_ms=<off>`
//! - `wink`
//! - `reboot`

use core::fmt::Write as _;

use crate::wire::buf::BufWriter;
use crate::{BlinkConfig, CmdError, HostCmd, SignalLevel, WireError};

/// Parse a single trimmed ASCII command line into a [`HostCmd`].
pub fn parse_text_cmd(line: &str) -> Result<HostCmd, CmdError> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err(CmdError::UnknownCmd);
    }

    let mut tokens = trimmed.split_ascii_whitespace();
    let head = tokens.next().ok_or(CmdError::UnknownCmd)?;

    if head.eq_ignore_ascii_case("ping") {
        return if tokens.next().is_none() {
            Ok(HostCmd::Ping)
        } else {
            Err(CmdError::InvalidArgs)
        };
    }

    if head.eq_ignore_ascii_case("status") {
        return if tokens.next().is_none() {
            Ok(HostCmd::GetStatus)
        } else {
            Err(CmdError::InvalidArgs)
        };
    }

    if head.eq_ignore_ascii_case("cap") || head.eq_ignore_ascii_case("sample_cap") {
        return if tokens.next().is_none() {
            Ok(HostCmd::SampleCap)
        } else {
            Err(CmdError::InvalidArgs)
        };
    }

    if head.eq_ignore_ascii_case("sample") {
        return match (tokens.next(), tokens.next()) {
            (Some(arg), None) if arg.eq_ignore_ascii_case("cap") => Ok(HostCmd::SampleCap),
            _ => Err(CmdError::InvalidArgs),
        };
    }

    if head.eq_ignore_ascii_case("wink") {
        return if tokens.next().is_none() {
            Ok(HostCmd::Wink)
        } else {
            Err(CmdError::InvalidArgs)
        };
    }

    if head.eq_ignore_ascii_case("reboot") {
        return if tokens.next().is_none() {
            Ok(HostCmd::Reboot)
        } else {
            Err(CmdError::InvalidArgs)
        };
    }

    if head.eq_ignore_ascii_case("get") {
        let target = tokens.next().ok_or(CmdError::InvalidArgs)?;
        if tokens.next().is_some() {
            return Err(CmdError::InvalidArgs);
        }
        return if target.eq_ignore_ascii_case("status") {
            Ok(HostCmd::GetStatus)
        } else if target.eq_ignore_ascii_case("level") {
            Ok(HostCmd::GetLevel)
        } else if target.eq_ignore_ascii_case("blink") {
            Ok(HostCmd::GetBlink)
        } else if target.eq_ignore_ascii_case("cap") {
            Ok(HostCmd::SampleCap)
        } else {
            Err(CmdError::UnknownCmd)
        };
    }

    if head.eq_ignore_ascii_case("set") {
        let target = tokens.next().ok_or(CmdError::InvalidArgs)?;
        if target.eq_ignore_ascii_case("level") {
            return parse_level_set(tokens);
        } else if target.eq_ignore_ascii_case("blink") {
            return parse_blink_args(tokens);
        } else {
            return Err(CmdError::UnknownCmd);
        }
    }

    if head.eq_ignore_ascii_case("level") {
        let Some(first) = tokens.next() else {
            return Ok(HostCmd::GetLevel);
        };
        if first.eq_ignore_ascii_case("get") {
            return if tokens.next().is_none() {
                Ok(HostCmd::GetLevel)
            } else {
                Err(CmdError::InvalidArgs)
            };
        }
        if first.eq_ignore_ascii_case("set") {
            return parse_level_set(tokens);
        }
        if tokens.next().is_some() {
            return Err(CmdError::InvalidArgs);
        }
        return parse_level_token(first).map(HostCmd::SetLevel);
    }

    if head.eq_ignore_ascii_case("blink") {
        let mut iter = tokens.peekable();
        let Some(&first) = iter.peek() else {
            return Ok(HostCmd::GetBlink);
        };
        if first.eq_ignore_ascii_case("get") {
            let _ = iter.next();
            return if iter.next().is_none() {
                Ok(HostCmd::GetBlink)
            } else {
                Err(CmdError::InvalidArgs)
            };
        }
        if first.eq_ignore_ascii_case("set") {
            let _ = iter.next();
        }
        return parse_blink_args(iter);
    }

    Err(CmdError::UnknownCmd)
}

fn parse_level_set<'a>(mut tokens: impl Iterator<Item = &'a str>) -> Result<HostCmd, CmdError> {
    let tok = tokens.next().ok_or(CmdError::InvalidArgs)?;
    if tokens.next().is_some() {
        return Err(CmdError::InvalidArgs);
    }
    parse_level_token(tok).map(HostCmd::SetLevel)
}

fn parse_level_token(tok: &str) -> Result<SignalLevel, CmdError> {
    let val = if let Some((k, v)) = tok.split_once('=') {
        if !k.eq_ignore_ascii_case("level") {
            return Err(CmdError::InvalidArgs);
        }
        v
    } else {
        tok
    };
    SignalLevel::from_str_name(val).ok_or(CmdError::InvalidArgs)
}

fn parse_blink_args<'a>(mut tokens: impl Iterator<Item = &'a str>) -> Result<HostCmd, CmdError> {
    let first = tokens.next().ok_or(CmdError::InvalidArgs)?;
    if first.contains('=') {
        let mut count: Option<u8> = None;
        let mut on_ms: Option<u16> = None;
        let mut off_ms: Option<u16> = None;

        for tok in core::iter::once(first).chain(tokens) {
            let (k, v) = tok.split_once('=').ok_or(CmdError::InvalidArgs)?;
            if k.eq_ignore_ascii_case("count") {
                count = Some(v.parse::<u8>().map_err(|_| CmdError::InvalidArgs)?);
            } else if k.eq_ignore_ascii_case("on_ms") {
                on_ms = Some(v.parse::<u16>().map_err(|_| CmdError::InvalidArgs)?);
            } else if k.eq_ignore_ascii_case("off_ms") {
                off_ms = Some(v.parse::<u16>().map_err(|_| CmdError::InvalidArgs)?);
            } else {
                return Err(CmdError::InvalidArgs);
            }
        }

        let (Some(count), Some(on_ms), Some(off_ms)) = (count, on_ms, off_ms) else {
            return Err(CmdError::InvalidArgs);
        };
        Ok(HostCmd::SetBlink(BlinkConfig {
            count,
            on_ms,
            off_ms,
        }))
    } else {
        let second = tokens.next().ok_or(CmdError::InvalidArgs)?;
        let third = tokens.next().ok_or(CmdError::InvalidArgs)?;
        if tokens.next().is_some() {
            return Err(CmdError::InvalidArgs);
        }
        let count = first.parse::<u8>().map_err(|_| CmdError::InvalidArgs)?;
        let on_ms = second.parse::<u16>().map_err(|_| CmdError::InvalidArgs)?;
        let off_ms = third.parse::<u16>().map_err(|_| CmdError::InvalidArgs)?;
        Ok(HostCmd::SetBlink(BlinkConfig {
            count,
            on_ms,
            off_ms,
        }))
    }
}

/// Encode a [`HostCmd`] as a newline-terminated ASCII line into `buf`.
///
/// When `kv_style == true`, emits explicit symmetric `key=val` arguments
/// (e.g. `level set level=tuning\n`, `blink count=3 on_ms=120 off_ms=240\n`).
/// When `kv_style == false`, emits concise text commands (`level tuning\n`,
/// `blink 3 120 240\n`).
pub fn encode_text_cmd(cmd: HostCmd, kv_style: bool, buf: &mut [u8]) -> Result<usize, WireError> {
    let mut w = BufWriter::new(buf);
    let res = match cmd {
        HostCmd::Ping => writeln!(w, "ping"),
        HostCmd::GetStatus => writeln!(w, "status"),
        HostCmd::GetLevel => {
            if kv_style {
                writeln!(w, "get level")
            } else {
                writeln!(w, "level")
            }
        }
        HostCmd::SetLevel(lvl) => {
            if kv_style {
                writeln!(w, "level set level={}", lvl.as_str())
            } else {
                writeln!(w, "level {}", lvl.as_str())
            }
        }
        HostCmd::GetBlink => {
            if kv_style {
                writeln!(w, "get blink")
            } else {
                writeln!(w, "blink")
            }
        }
        HostCmd::SetBlink(cfg) => {
            if kv_style {
                writeln!(
                    w,
                    "blink count={} on_ms={} off_ms={}",
                    cfg.count, cfg.on_ms, cfg.off_ms
                )
            } else {
                writeln!(w, "blink {} {} {}", cfg.count, cfg.on_ms, cfg.off_ms)
            }
        }
        HostCmd::SampleCap => writeln!(w, "cap"),
        HostCmd::Reboot => writeln!(w, "reboot"),
        HostCmd::Wink => writeln!(w, "wink"),
    };
    if res.is_err() {
        return Err(WireError::BufferTooSmall);
    }
    w.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_all_command_variants_and_aliases() {
        assert_eq!(parse_text_cmd("ping\n"), Ok(HostCmd::Ping));
        assert_eq!(parse_text_cmd("  PING \r\n"), Ok(HostCmd::Ping));
        assert_eq!(parse_text_cmd("status"), Ok(HostCmd::GetStatus));
        assert_eq!(parse_text_cmd("get status"), Ok(HostCmd::GetStatus));
        assert_eq!(parse_text_cmd("cap"), Ok(HostCmd::SampleCap));
        assert_eq!(parse_text_cmd("get cap"), Ok(HostCmd::SampleCap));
        assert_eq!(parse_text_cmd("sample cap"), Ok(HostCmd::SampleCap));
        assert_eq!(parse_text_cmd("sample_cap"), Ok(HostCmd::SampleCap));
        assert_eq!(parse_text_cmd("level"), Ok(HostCmd::GetLevel));
        assert_eq!(parse_text_cmd("get level"), Ok(HostCmd::GetLevel));
        assert_eq!(parse_text_cmd("level get"), Ok(HostCmd::GetLevel));
        assert_eq!(
            parse_text_cmd("level tuning"),
            Ok(HostCmd::SetLevel(SignalLevel::Tuning))
        );
        assert_eq!(
            parse_text_cmd("level set level=telemetry"),
            Ok(HostCmd::SetLevel(SignalLevel::Telemetry))
        );
        assert_eq!(
            parse_text_cmd("set level status"),
            Ok(HostCmd::SetLevel(SignalLevel::Status))
        );
        assert_eq!(
            parse_text_cmd("level level=off"),
            Ok(HostCmd::SetLevel(SignalLevel::Off))
        );
        assert_eq!(parse_text_cmd("blink"), Ok(HostCmd::GetBlink));
        assert_eq!(parse_text_cmd("get blink"), Ok(HostCmd::GetBlink));
        assert_eq!(
            parse_text_cmd("blink 3 120 240"),
            Ok(HostCmd::SetBlink(BlinkConfig {
                count: 3,
                on_ms: 120,
                off_ms: 240,
            }))
        );
        assert_eq!(
            parse_text_cmd("blink count=3 on_ms=120 off_ms=240"),
            Ok(HostCmd::SetBlink(BlinkConfig {
                count: 3,
                on_ms: 120,
                off_ms: 240,
            }))
        );
        assert_eq!(
            parse_text_cmd("blink set off_ms=240 count=0 on_ms=120"),
            Ok(HostCmd::SetBlink(BlinkConfig {
                count: 0,
                on_ms: 120,
                off_ms: 240,
            }))
        );
        assert_eq!(parse_text_cmd("wink"), Ok(HostCmd::Wink));
        assert_eq!(parse_text_cmd("  WINK\r\n"), Ok(HostCmd::Wink));
        assert_eq!(parse_text_cmd("wink extra"), Err(CmdError::InvalidArgs));
        assert_eq!(parse_text_cmd("reboot"), Ok(HostCmd::Reboot));

        // Invalid commands / args
        assert_eq!(parse_text_cmd(""), Err(CmdError::UnknownCmd));
        assert_eq!(parse_text_cmd("bogus"), Err(CmdError::UnknownCmd));
        assert_eq!(parse_text_cmd("ping extra"), Err(CmdError::InvalidArgs));
        assert_eq!(parse_text_cmd("level nope"), Err(CmdError::InvalidArgs));
        assert_eq!(parse_text_cmd("blink 1 2"), Err(CmdError::InvalidArgs));
        assert_eq!(
            parse_text_cmd("blink count=3 on_ms=120"),
            Err(CmdError::InvalidArgs)
        );
        assert_eq!(
            parse_text_cmd("blink count=3 on_ms=abc off_ms=200"),
            Err(CmdError::InvalidArgs)
        );
    }

    #[test]
    fn encode_decode_text_cmds_roundtrip() {
        let cmds = [
            HostCmd::Ping,
            HostCmd::GetStatus,
            HostCmd::GetLevel,
            HostCmd::SetLevel(SignalLevel::Off),
            HostCmd::SetLevel(SignalLevel::Status),
            HostCmd::SetLevel(SignalLevel::Telemetry),
            HostCmd::SetLevel(SignalLevel::Tuning),
            HostCmd::GetBlink,
            HostCmd::SetBlink(BlinkConfig {
                count: 3,
                on_ms: 120,
                off_ms: 240,
            }),
            HostCmd::SampleCap,
            HostCmd::Reboot,
            HostCmd::Wink,
        ];
        let mut buf = [0u8; 96];
        for kv_style in [false, true] {
            for cmd in cmds {
                let n = encode_text_cmd(cmd, kv_style, &mut buf).unwrap();
                let line = core::str::from_utf8(&buf[..n]).unwrap();
                assert!(line.ends_with('\n'));
                assert_eq!(parse_text_cmd(line), Ok(cmd));
            }
        }
    }
}
