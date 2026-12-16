//! Compact binary `postcard` + COBS (`0x00`-delimited) wire encoding (`wire-postcard`).
//!
//! Works in `#![no_std]` with zero heap allocation using stack buffers
//! (`[u8; MAX_POSTCARD_FRAME_LEN]`).

use serde::{Deserialize, Serialize};

use crate::wire::{FrameAccumulator, WireCodec};
use crate::{HostCmd, SignalEvent, WireError, WireFormat};

/// Recommended stack buffer size for COBS-framed `postcard` payloads.
pub const MAX_POSTCARD_FRAME_LEN: usize = 128;

/// Zero-sized [`WireCodec`] driver for compact binary `postcard` + COBS
/// (`0x00`-delimited) framing (`wire-postcard`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct PostcardCodec;

impl WireCodec for PostcardCodec {
    const NAME: &'static str = "postcard";
    const FORMAT: WireFormat = WireFormat::Postcard;
    const DELIMITER: u8 = 0x00;
    const IS_BINARY: bool = true;
    const MAX_FRAME_LEN: usize = MAX_POSTCARD_FRAME_LEN;

    fn encode_event<'a>(
        uptime_ms: u32,
        event: &SignalEvent,
        out: &'a mut [u8],
    ) -> Result<&'a [u8], WireError> {
        let frame = PostcardDeviceFrame {
            uptime_ms,
            event: *event,
        };
        let n = encode_device_frame(&frame, out)?;
        Ok(&out[..n])
    }

    fn decode_event(frame: &[u8]) -> Result<(u32, SignalEvent), WireError> {
        let decoded = decode_device_frame_slice(frame)?;
        Ok((decoded.uptime_ms, decoded.event))
    }

    fn encode_cmd<'a>(seq: u16, cmd: HostCmd, out: &'a mut [u8]) -> Result<&'a [u8], WireError> {
        let frame = PostcardHostFrame { seq, cmd };
        let n = encode_host_frame(&frame, out)?;
        Ok(&out[..n])
    }

    fn decode_cmd(frame: &[u8]) -> Result<Option<(u16, HostCmd)>, WireError> {
        // Silently ignore empty slices or bare 0x00 COBS resync delimiters.
        if frame.is_empty() || frame == [0x00] {
            return Ok(None);
        }
        let decoded = decode_host_frame_slice(frame)?;
        Ok(Some((decoded.seq, decoded.cmd)))
    }
}

/// Device -> Host binary frame envelope.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostcardDeviceFrame {
    pub uptime_ms: u32,
    pub event: SignalEvent,
}

/// Host -> Device binary frame envelope.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostcardHostFrame {
    pub seq: u16,
    pub cmd: HostCmd,
}

/// Serialize `frame` into `buf` using `postcard` + COBS (including trailing `0x00` delimiter).
pub fn encode_device_frame(
    frame: &PostcardDeviceFrame,
    buf: &mut [u8],
) -> Result<usize, WireError> {
    let used = postcard::to_slice_cobs(frame, buf).map_err(map_postcard_err)?;
    Ok(used.len())
}

/// Deserialize a [`PostcardDeviceFrame`] in-place from a COBS-encoded buffer.
pub fn decode_device_frame(buf: &mut [u8]) -> Result<PostcardDeviceFrame, WireError> {
    postcard::from_bytes_cobs(buf).map_err(map_postcard_err)
}

/// Deserialize a [`PostcardDeviceFrame`] from an immutable COBS slice using a stack scratch buffer.
pub fn decode_device_frame_slice(bytes: &[u8]) -> Result<PostcardDeviceFrame, WireError> {
    if bytes.is_empty() || bytes.len() > MAX_POSTCARD_FRAME_LEN {
        return Err(WireError::BufferTooSmall);
    }
    let mut scratch = [0u8; MAX_POSTCARD_FRAME_LEN];
    scratch[..bytes.len()].copy_from_slice(bytes);
    decode_device_frame(&mut scratch[..bytes.len()])
}

/// Serialize `frame` into `buf` using `postcard` + COBS (including trailing `0x00` delimiter).
pub fn encode_host_frame(frame: &PostcardHostFrame, buf: &mut [u8]) -> Result<usize, WireError> {
    let used = postcard::to_slice_cobs(frame, buf).map_err(map_postcard_err)?;
    Ok(used.len())
}

/// Deserialize a [`PostcardHostFrame`] in-place from a COBS-encoded buffer.
pub fn decode_host_frame(buf: &mut [u8]) -> Result<PostcardHostFrame, WireError> {
    postcard::from_bytes_cobs(buf).map_err(map_postcard_err)
}

/// Deserialize a [`PostcardHostFrame`] from an immutable COBS slice using a stack scratch buffer.
pub fn decode_host_frame_slice(bytes: &[u8]) -> Result<PostcardHostFrame, WireError> {
    if bytes.is_empty() || bytes.len() > MAX_POSTCARD_FRAME_LEN {
        return Err(WireError::BufferTooSmall);
    }
    let mut scratch = [0u8; MAX_POSTCARD_FRAME_LEN];
    scratch[..bytes.len()].copy_from_slice(bytes);
    decode_host_frame(&mut scratch[..bytes.len()])
}

fn map_postcard_err(err: postcard::Error) -> WireError {
    match err {
        postcard::Error::SerializeBufferFull => WireError::BufferTooSmall,
        postcard::Error::DeserializeBadEncoding => WireError::CobsError,
        _ => WireError::PostcardError,
    }
}

/// Incremental `0x00`-delimited COBS frame accumulator for byte-stream transports
/// (thin compatibility wrapper around [`FrameAccumulator`]).
#[derive(Debug)]
pub struct CobsAccumulator<const N: usize> {
    inner: FrameAccumulator<N>,
}

impl<const N: usize> Default for CobsAccumulator<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> CobsAccumulator<N> {
    pub const fn new() -> Self {
        Self {
            inner: FrameAccumulator::for_codec::<PostcardCodec>(),
        }
    }

    /// Reset accumulator state.
    pub fn clear(&mut self) {
        self.inner.clear();
    }

    /// Feed raw bytes from the serial stream and invoke `on_frame` with a
    /// mutable slice containing each complete `0x00`-terminated COBS frame.
    pub fn push_bytes<F>(&mut self, bytes: &[u8], on_frame: F)
    where
        F: FnMut(&mut [u8]),
    {
        self.inner.push_bytes(bytes, on_frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AckKind, BlinkConfig, CmdError, DevicePrefs, FaultCode, PrefKey, PresenceMode, SignalLevel,
    };

    #[test]
    fn postcard_device_frame_roundtrip_all_events() {
        let events = [
            (10, SignalEvent::BootReady { mode: PresenceMode::Bare }),
            (100, SignalEvent::UpPrompt),
            (200, SignalEvent::UpConfirmed),
            (300, SignalEvent::UpDeclined),
            (400, SignalEvent::UpCancelled),
            (500, SignalEvent::Wink { active: true }),
            (
                600,
                SignalEvent::Fault {
                    code: FaultCode::Ws2812InitFailed,
                },
            ),
            (
                5000,
                SignalEvent::StatusSnapshot {
                    mode: PresenceMode::Bare,
                    level: SignalLevel::Tuning,
                    max_level: SignalLevel::Tuning,
                    blink: BlinkConfig {
                        count: 3,
                        on_ms: 120,
                        off_ms: 240,
                    },
                    up_checks: 11,
                    up_confirms: 9,
                    uptime_ms: 5000,
                },
            ),
            (
                5100,
                SignalEvent::LevelInfo {
                    level: SignalLevel::Status,
                    max_level: SignalLevel::Tuning,
                },
            ),
            (
                5200,
                SignalEvent::BlinkInfo {
                    blink: BlinkConfig::DEFAULT_WINK,
                },
            ),
            (
                5300,
                SignalEvent::Ack {
                    cmd: AckKind::Reboot,
                },
            ),
            (
                5400,
                SignalEvent::Err {
                    code: CmdError::LevelNotCompiled,
                },
            ),
            (5500, SignalEvent::Pong { uptime_ms: 5500 }),
            (
                700,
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

        let mut buf = [0u8; MAX_POSTCARD_FRAME_LEN];
        for (uptime_ms, event) in events {
            let frame = PostcardDeviceFrame { uptime_ms, event };
            let n = encode_device_frame(&frame, &mut buf).unwrap();
            assert_eq!(buf[n - 1], 0x00, "COBS frame must end with 0x00 delimiter");
            assert!(
                !buf[..n - 1].contains(&0x00),
                "COBS body must not contain interior 0x00 bytes"
            );
            let decoded = decode_device_frame_slice(&buf[..n]).unwrap();
            assert_eq!(decoded, frame);
        }
        for ack in [AckKind::Wink, AckKind::SavePrefs, AckKind::ResetPrefs] {
            let frame = PostcardDeviceFrame {
                uptime_ms: 5350,
                event: SignalEvent::Ack { cmd: ack },
            };
            let n = encode_device_frame(&frame, &mut buf).unwrap();
            assert_eq!(decode_device_frame_slice(&buf[..n]).unwrap(), frame);
        }
    }

    #[test]
    fn postcard_host_frame_roundtrip_all_cmds() {
        let cmds = [
            HostCmd::Ping,
            HostCmd::GetStatus,
            HostCmd::GetLevel,
            HostCmd::SetLevel(SignalLevel::Tuning),
            HostCmd::GetBlink,
            HostCmd::SetBlink(BlinkConfig {
                count: 2,
                on_ms: 150,
                off_ms: 250,
            }),
            HostCmd::SampleCap,
            HostCmd::Reboot,
            HostCmd::Wink,
            HostCmd::GetPrefs,
            HostCmd::SetPref {
                key: PrefKey::CaptouchThreshold,
                value: 8,
            },
            HostCmd::SetPref {
                key: PrefKey::LedDim,
                value: 1,
            },
            HostCmd::SavePrefs,
            HostCmd::ResetPrefs,
        ];
        let mut buf = [0u8; MAX_POSTCARD_FRAME_LEN];
        for (seq, cmd) in cmds.into_iter().enumerate() {
            let frame = PostcardHostFrame {
                seq: seq as u16 + 1,
                cmd,
            };
            let n = encode_host_frame(&frame, &mut buf).unwrap();
            assert_eq!(buf[n - 1], 0x00);
            let decoded = decode_host_frame_slice(&buf[..n]).unwrap();
            assert_eq!(decoded, frame);
        }
    }

    #[test]
    fn cobs_accumulator_handles_split_concatenated_and_overflow_frames() {
        let mut stream = [0u8; 256];
        let mut pos = 0usize;

        // Leading sync 0x00
        stream[pos] = 0x00;
        pos += 1;

        let f1 = PostcardHostFrame {
            seq: 1,
            cmd: HostCmd::Ping,
        };
        let n1 = encode_host_frame(&f1, &mut stream[pos..]).unwrap();
        pos += n1;

        let f2 = PostcardHostFrame {
            seq: 2,
            cmd: HostCmd::SetBlink(BlinkConfig {
                count: 5,
                on_ms: 100,
                off_ms: 200,
            }),
        };
        let n2 = encode_host_frame(&f2, &mut stream[pos..]).unwrap();
        pos += n2;

        // Feed 3 bytes at a time to test arbitrary fragmentation.
        let mut acc = CobsAccumulator::<64>::new();
        let mut decoded = [None, None];
        let mut count = 0usize;
        for chunk in stream[..pos].chunks(3) {
            acc.push_bytes(chunk, |frame_buf| {
                if let Ok(frame) = decode_host_frame(frame_buf) {
                    decoded[count] = Some(frame);
                    count += 1;
                }
            });
        }
        assert_eq!(count, 2);
        assert_eq!(decoded[0], Some(f1));
        assert_eq!(decoded[1], Some(f2));

        // Now feed an oversized garbage burst followed by 0x00 and a valid frame.
        let garbage = [0xAAu8; 80];
        acc.push_bytes(&garbage, |_| panic!("garbage should be discarded"));
        acc.push_bytes(&[0x00], |_| panic!("terminated garbage should be discarded"));

        let mut valid_buf = [0u8; 64];
        let nv = encode_host_frame(&f1, &mut valid_buf).unwrap();
        let mut got = None;
        acc.push_bytes(&valid_buf[..nv], |frame_buf| {
            got = decode_host_frame(frame_buf).ok();
        });
        assert_eq!(got, Some(f1));
    }
}
