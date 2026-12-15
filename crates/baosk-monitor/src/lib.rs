//! Host Rust reader, virtual-LED renderer, captouch tuner, and control library
//! for `le-baoski`'s USB CDC-ACM signalling protocol (`baosk-signal`).
//!
//! Speaks all 3 compile-time wire encodings (`jsonl`, `kv`, and `postcard`+COBS)
//! with automatic wire format detection on incoming streams.

pub mod render;
pub mod scroll_lock;
pub mod serial;

use baosk_signal::wire::jsonl::{decode_jsonl_line, encode_jsonl_cmd};
use baosk_signal::wire::kv::{decode_kv_line, encode_kv_cmd};
use baosk_signal::wire::postcard::{
    CobsAccumulator, MAX_POSTCARD_FRAME_LEN, PostcardHostFrame, decode_device_frame,
    encode_host_frame,
};
use baosk_signal::{HostCmd, SignalEvent, WireError, WireFormat};

/// CLI / API wire mode selection.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WireMode {
    Auto,
    Jsonl,
    Kv,
    Postcard,
}

impl WireMode {
    /// Outbound wire format to use when encoding host commands.
    ///
    /// In `Auto` mode, defaults to concise text (`WireFormat::Jsonl`), which
    /// both `wire-jsonl` and `wire-kv` device builds parse identically.
    pub const fn outbound_format(self, detected: Option<WireFormat>) -> WireFormat {
        match self {
            Self::Auto => match detected {
                Some(fmt) => fmt,
                None => WireFormat::Jsonl,
            },
            Self::Jsonl => WireFormat::Jsonl,
            Self::Kv => WireFormat::Kv,
            Self::Postcard => WireFormat::Postcard,
        }
    }
}

/// A single decoded device frame along with wire metadata and raw bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedFrame {
    pub wire: WireFormat,
    pub uptime_ms: u32,
    pub event: SignalEvent,
    pub raw: Vec<u8>,
}

/// Stateful incremental decoder for JSONL, KV, Postcard+COBS, or `Auto` streams.
pub struct StreamDecoder {
    mode: WireMode,
    detected: Option<WireFormat>,
    line_buf: Vec<u8>,
    cobs_acc: CobsAccumulator<MAX_POSTCARD_FRAME_LEN>,
}

impl StreamDecoder {
    pub fn new(mode: WireMode) -> Self {
        let detected = match mode {
            WireMode::Auto => None,
            WireMode::Jsonl => Some(WireFormat::Jsonl),
            WireMode::Kv => Some(WireFormat::Kv),
            WireMode::Postcard => Some(WireFormat::Postcard),
        };
        Self {
            mode,
            detected,
            line_buf: Vec::with_capacity(256),
            cobs_acc: CobsAccumulator::new(),
        }
    }

    /// Returns the active or auto-detected [`WireFormat`], if known.
    pub const fn detected_wire(&self) -> Option<WireFormat> {
        self.detected
    }

    /// Feed a chunk of raw bytes from the serial port and return all decoded frames.
    pub fn push_bytes(&mut self, bytes: &[u8]) -> Vec<DecodedFrame> {
        let mut out = Vec::new();
        match self.effective_mode() {
            EffectiveMode::Jsonl => self.push_text_lines(bytes, TextCodec::Jsonl, &mut out),
            EffectiveMode::Kv => self.push_text_lines(bytes, TextCodec::Kv, &mut out),
            EffectiveMode::Postcard => self.push_postcard_bytes(bytes, &mut out),
            EffectiveMode::Auto => self.push_auto_bytes(bytes, &mut out),
        }
        out
    }

    fn effective_mode(&self) -> EffectiveMode {
        match (self.mode, self.detected) {
            (WireMode::Jsonl, _) | (WireMode::Auto, Some(WireFormat::Jsonl)) => {
                EffectiveMode::Jsonl
            }
            (WireMode::Kv, _) | (WireMode::Auto, Some(WireFormat::Kv)) => EffectiveMode::Kv,
            (WireMode::Postcard, _) | (WireMode::Auto, Some(WireFormat::Postcard)) => {
                EffectiveMode::Postcard
            }
            (WireMode::Auto, None) => EffectiveMode::Auto,
        }
    }

    fn push_text_lines(&mut self, bytes: &[u8], codec: TextCodec, out: &mut Vec<DecodedFrame>) {
        for &b in bytes {
            if b == b'\n' {
                if !self.line_buf.is_empty() {
                    let raw = core::mem::take(&mut self.line_buf);
                    if let Ok(line) = core::str::from_utf8(&raw) {
                        let parsed = match codec {
                            TextCodec::Jsonl => {
                                decode_jsonl_line(line).map(|(t, ev)| (WireFormat::Jsonl, t, ev))
                            }
                            TextCodec::Kv => {
                                decode_kv_line(line).map(|(t, ev)| (WireFormat::Kv, t, ev))
                            }
                        };
                        if let Ok((wire, uptime_ms, event)) = parsed {
                            out.push(DecodedFrame {
                                wire,
                                uptime_ms,
                                event,
                                raw,
                            });
                        }
                    }
                }
            } else if self.line_buf.len() < 512 {
                self.line_buf.push(b);
            } else {
                self.line_buf.clear();
            }
        }
    }

    fn push_postcard_bytes(&mut self, bytes: &[u8], out: &mut Vec<DecodedFrame>) {
        self.cobs_acc.push_bytes(bytes, |frame_buf| {
            let raw = frame_buf.to_vec();
            if let Ok(frame) = decode_device_frame(frame_buf) {
                out.push(DecodedFrame {
                    wire: WireFormat::Postcard,
                    uptime_ms: frame.uptime_ms,
                    event: frame.event,
                    raw,
                });
            }
        });
    }

    fn push_auto_bytes(&mut self, bytes: &[u8], out: &mut Vec<DecodedFrame>) {
        for &b in bytes {
            if let Some(locked) = self.detected {
                match locked {
                    WireFormat::Jsonl => self.push_text_lines(&[b], TextCodec::Jsonl, out),
                    WireFormat::Kv => self.push_text_lines(&[b], TextCodec::Kv, out),
                    WireFormat::Postcard => self.push_postcard_bytes(&[b], out),
                }
                continue;
            }

            // Feed byte to COBS accumulator first so `0x00`-terminated binary frames
            // are detected immediately.
            let mut postcard_hit = false;
            self.cobs_acc.push_bytes(&[b], |frame_buf| {
                let raw = frame_buf.to_vec();
                if let Ok(frame) = decode_device_frame(frame_buf) {
                    out.push(DecodedFrame {
                        wire: WireFormat::Postcard,
                        uptime_ms: frame.uptime_ms,
                        event: frame.event,
                        raw,
                    });
                    postcard_hit = true;
                }
            });
            if postcard_hit {
                self.detected = Some(WireFormat::Postcard);
                self.line_buf.clear();
                continue;
            }

            // Simultaneously feed text line buffer for JSONL / KV auto-detection.
            if b == b'\n' {
                if !self.line_buf.is_empty() {
                    let raw = core::mem::take(&mut self.line_buf);
                    if let Ok(line) = core::str::from_utf8(&raw) {
                        let trimmed = line.trim();
                        if trimmed.starts_with('{') {
                            if let Ok((uptime_ms, event)) = decode_jsonl_line(trimmed) {
                                self.detected = Some(WireFormat::Jsonl);
                                self.cobs_acc.clear();
                                out.push(DecodedFrame {
                                    wire: WireFormat::Jsonl,
                                    uptime_ms,
                                    event,
                                    raw,
                                });
                            }
                        } else if let Ok((uptime_ms, event)) = decode_kv_line(trimmed) {
                            self.detected = Some(WireFormat::Kv);
                            self.cobs_acc.clear();
                            out.push(DecodedFrame {
                                wire: WireFormat::Kv,
                                uptime_ms,
                                event,
                                raw,
                            });
                        }
                    }
                }
            } else if b != 0 {
                if self.line_buf.len() < 512 {
                    self.line_buf.push(b);
                } else {
                    self.line_buf.clear();
                }
            }
        }
    }
}

#[derive(Copy, Clone)]
enum EffectiveMode {
    Auto,
    Jsonl,
    Kv,
    Postcard,
}

#[derive(Copy, Clone)]
enum TextCodec {
    Jsonl,
    Kv,
}

/// Encode a [`HostCmd`] for the chosen wire format.
pub fn encode_host_command(wire: WireFormat, seq: u16, cmd: HostCmd) -> Result<Vec<u8>, WireError> {
    let mut buf = [0u8; MAX_POSTCARD_FRAME_LEN];
    let n = match wire {
        WireFormat::Jsonl => encode_jsonl_cmd(cmd, &mut buf)?,
        WireFormat::Kv => encode_kv_cmd(cmd, &mut buf)?,
        WireFormat::Postcard => encode_host_frame(&PostcardHostFrame { seq, cmd }, &mut buf)?,
    };
    Ok(buf[..n].to_vec())
}

/// Returns `true` when `event` is a direct reply expected for `cmd`.
pub fn matches_command_reply(cmd: HostCmd, event: &SignalEvent) -> bool {
    if matches!(event, SignalEvent::Err { .. }) {
        return true;
    }
    match cmd {
        HostCmd::Ping => matches!(event, SignalEvent::Pong { .. }),
        HostCmd::GetStatus => matches!(event, SignalEvent::StatusSnapshot { .. }),
        HostCmd::GetLevel | HostCmd::SetLevel(_) => {
            matches!(event, SignalEvent::LevelInfo { .. } | SignalEvent::Ack { .. })
        }
        HostCmd::GetBlink | HostCmd::SetBlink(_) => {
            matches!(event, SignalEvent::BlinkInfo { .. } | SignalEvent::Ack { .. })
        }
        HostCmd::SampleCap => matches!(event, SignalEvent::CapSample { .. }),
        HostCmd::Reboot => matches!(event, SignalEvent::Ack { .. }),
        HostCmd::Wink => matches!(event, SignalEvent::Ack { .. } | SignalEvent::Wink { .. }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use baosk_signal::wire::jsonl::encode_jsonl;
    use baosk_signal::wire::kv::encode_kv;
    use baosk_signal::wire::postcard::{PostcardDeviceFrame, decode_host_frame_slice, encode_device_frame};
    use baosk_signal::wire::text_cmd::parse_text_cmd;
    use baosk_signal::{BlinkConfig, PresenceMode, SignalLevel};

    #[test]
    fn auto_decoder_detects_and_decodes_jsonl_stream() {
        let mut wire_bytes = Vec::new();
        let mut buf = [0u8; 192];
        let e1 = SignalEvent::BootReady {
            mode: PresenceMode::Bare,
        };
        let e2 = SignalEvent::CapSample {
            pin: 12,
            raw: 142,
            baseline: 128,
            delta: 14,
            threshold: 5,
            touched: true,
        };
        let n1 = encode_jsonl(10, &e1, &mut buf).unwrap();
        wire_bytes.extend_from_slice(&buf[..n1]);
        let n2 = encode_jsonl(1254, &e2, &mut buf).unwrap();
        wire_bytes.extend_from_slice(&buf[..n2]);

        let mut dec = StreamDecoder::new(WireMode::Auto);
        let mut frames = Vec::new();
        for chunk in wire_bytes.chunks(7) {
            frames.extend(dec.push_bytes(chunk));
        }

        assert_eq!(dec.detected_wire(), Some(WireFormat::Jsonl));
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].uptime_ms, 10);
        assert_eq!(frames[0].event, e1);
        assert_eq!(frames[1].uptime_ms, 1254);
        assert_eq!(frames[1].event, e2);
    }

    #[test]
    fn auto_decoder_detects_and_decodes_kv_stream() {
        let mut wire_bytes = Vec::new();
        let mut buf = [0u8; 192];
        let e1 = SignalEvent::UpPrompt;
        let e2 = SignalEvent::BlinkInfo {
            blink: BlinkConfig {
                count: 3,
                on_ms: 120,
                off_ms: 240,
            },
        };
        let n1 = encode_kv(500, &e1, &mut buf).unwrap();
        wire_bytes.extend_from_slice(&buf[..n1]);
        let n2 = encode_kv(600, &e2, &mut buf).unwrap();
        wire_bytes.extend_from_slice(&buf[..n2]);

        let mut dec = StreamDecoder::new(WireMode::Auto);
        let mut frames = Vec::new();
        for chunk in wire_bytes.chunks(5) {
            frames.extend(dec.push_bytes(chunk));
        }

        assert_eq!(dec.detected_wire(), Some(WireFormat::Kv));
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].event, e1);
        assert_eq!(frames[1].event, e2);
    }

    #[test]
    fn auto_decoder_detects_and_decodes_postcard_cobs_stream() {
        let mut wire_bytes = Vec::new();
        let mut buf = [0u8; MAX_POSTCARD_FRAME_LEN];
        let f1 = PostcardDeviceFrame {
            uptime_ms: 42,
            event: SignalEvent::UpConfirmed,
        };
        let f2 = PostcardDeviceFrame {
            uptime_ms: 900,
            event: SignalEvent::CapSample {
                pin: 12,
                raw: 150,
                baseline: 128,
                delta: 22,
                threshold: 5,
                touched: true,
            },
        };
        let n1 = encode_device_frame(&f1, &mut buf).unwrap();
        wire_bytes.extend_from_slice(&buf[..n1]);
        let n2 = encode_device_frame(&f2, &mut buf).unwrap();
        wire_bytes.extend_from_slice(&buf[..n2]);

        let mut dec = StreamDecoder::new(WireMode::Auto);
        let mut frames = Vec::new();
        for chunk in wire_bytes.chunks(3) {
            frames.extend(dec.push_bytes(chunk));
        }

        assert_eq!(dec.detected_wire(), Some(WireFormat::Postcard));
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].uptime_ms, 42);
        assert_eq!(frames[0].event, f1.event);
        assert_eq!(frames[1].uptime_ms, 900);
        assert_eq!(frames[1].event, f2.event);
    }

    #[test]
    fn command_encoding_roundtrips_for_all_three_wires() {
        let cmds = [
            HostCmd::Ping,
            HostCmd::GetStatus,
            HostCmd::GetLevel,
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

        for cmd in cmds {
            let j = encode_host_command(WireFormat::Jsonl, 1, cmd).unwrap();
            assert_eq!(parse_text_cmd(core::str::from_utf8(&j).unwrap()), Ok(cmd));

            let k = encode_host_command(WireFormat::Kv, 2, cmd).unwrap();
            assert_eq!(parse_text_cmd(core::str::from_utf8(&k).unwrap()), Ok(cmd));

            let p = encode_host_command(WireFormat::Postcard, 7, cmd).unwrap();
            let decoded = decode_host_frame_slice(&p).unwrap();
            assert_eq!(decoded.seq, 7);
            assert_eq!(decoded.cmd, cmd);
        }
    }
}
