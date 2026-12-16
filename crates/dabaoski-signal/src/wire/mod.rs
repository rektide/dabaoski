//! Unified `no_std` wire codec contract ([`WireCodec`]), shared streaming frame
//! accumulator ([`FrameAccumulator`]), and compile-time selectable wire codecs:
//! - [`jsonl`] / [`JsonlCodec`] (`wire-jsonl`)
//! - [`kv`] / [`KvCodec`] (`wire-kv`)
//! - [`postcard`] / [`PostcardCodec`] (`wire-postcard`)
//! - [`text_cmd`] (shared by `wire-jsonl` and `wire-kv`)

use crate::{HostCmd, SignalEvent, WireError, WireFormat};

#[cfg(any(feature = "wire-jsonl", feature = "wire-kv"))]
pub(crate) mod buf;

#[cfg(any(feature = "wire-jsonl", feature = "wire-kv"))]
pub mod text_cmd;

#[cfg(feature = "wire-jsonl")]
pub mod jsonl;

#[cfg(feature = "wire-kv")]
pub mod kv;

#[cfg(feature = "wire-postcard")]
pub mod postcard;

#[cfg(feature = "wire-jsonl")]
pub use jsonl::JsonlCodec;

#[cfg(feature = "wire-kv")]
pub use kv::KvCodec;

#[cfg(feature = "wire-postcard")]
pub use postcard::PostcardCodec;

/// Zero-allocation device + host wire driver contract implemented by each
/// compile-time selectable codec ([`JsonlCodec`], [`KvCodec`], [`PostcardCodec`]).
pub trait WireCodec {
    /// Human-readable lowercase codec name (`"jsonl"`, `"kv"`, `"postcard"`).
    const NAME: &'static str;

    /// Corresponding [`WireFormat`] enum variant.
    const FORMAT: WireFormat;

    /// Frame delimiter byte (`b'\n'` for text codecs, `0x00` for Postcard+COBS).
    const DELIMITER: u8;

    /// `false` for newline-delimited text codecs, `true` for binary COBS codecs.
    const IS_BINARY: bool;

    /// Recommended stack buffer size in bytes for encoding/accumulating a single frame.
    const MAX_FRAME_LEN: usize;

    /// Encode a device outbound `(uptime_ms, event)` frame into `out`, returning
    /// the delimiter-terminated encoded slice.
    fn encode_event<'a>(
        uptime_ms: u32,
        event: &SignalEvent,
        out: &'a mut [u8],
    ) -> Result<&'a [u8], WireError>;

    /// Decode a complete device outbound frame into `(uptime_ms, event)`.
    fn decode_event(frame: &[u8]) -> Result<(u32, SignalEvent), WireError>;

    /// Encode a host inbound `(seq, cmd)` command frame into `out`, returning
    /// the delimiter-terminated encoded slice.
    fn encode_cmd<'a>(seq: u16, cmd: HostCmd, out: &'a mut [u8]) -> Result<&'a [u8], WireError>;

    /// Decode a host inbound command frame into `Some((seq, cmd))`.
    ///
    /// Returns `Ok(None)` for empty/whitespace-only text lines and empty `0x00`
    /// COBS resync frames so both text and binary transports ignore resync
    /// delimiters identically without emitting spurious errors.
    fn decode_cmd(frame: &[u8]) -> Result<Option<(u16, HostCmd)>, WireError>;
}

/// Incremental delimiter-based frame accumulator shared by both device RX
/// (`dabaoski-presence-svc`) and host RX (`dabaoski-monitor`).
///
/// Works identically for newline-delimited text codecs (`b'\n'`) and
/// `0x00`-delimited binary COBS codecs:
/// - Handles arbitrary USB/TTY chunk boundaries and concatenated back-to-back frames.
/// - Silently skips empty delimiter / resync bytes (never emits an empty frame).
/// - Discards oversized frames cleanly until the next delimiter to resynchronize.
/// - Delivers each complete frame slice **including** its trailing delimiter byte.
#[derive(Debug)]
pub struct FrameAccumulator<const N: usize> {
    buf: [u8; N],
    len: usize,
    delimiter: u8,
    discarding: bool,
}

impl<const N: usize> FrameAccumulator<N> {
    /// Create a new accumulator splitting frames on `delimiter`.
    pub const fn new(delimiter: u8) -> Self {
        Self {
            buf: [0u8; N],
            len: 0,
            delimiter,
            discarding: false,
        }
    }

    /// Create a new accumulator configured with `C::DELIMITER`.
    pub const fn for_codec<C: WireCodec>() -> Self {
        Self::new(C::DELIMITER)
    }

    /// Configured delimiter byte.
    pub const fn delimiter(&self) -> u8 {
        self.delimiter
    }

    /// Reset accumulator state, discarding any buffered partial frame.
    pub fn clear(&mut self) {
        self.len = 0;
        self.discarding = false;
    }

    /// Feed raw bytes from the serial stream and invoke `on_frame` with a
    /// mutable slice containing each complete delimiter-terminated frame.
    pub fn push_bytes<F>(&mut self, bytes: &[u8], mut on_frame: F)
    where
        F: FnMut(&mut [u8]),
    {
        for &b in bytes {
            if b == self.delimiter {
                if self.discarding {
                    self.discarding = false;
                    self.len = 0;
                    continue;
                }
                if self.len == 0 {
                    // Empty delimiter / resync byte.
                    continue;
                }
                if self.len < N {
                    self.buf[self.len] = self.delimiter;
                    let frame_len = self.len + 1;
                    self.len = 0;
                    on_frame(&mut self.buf[..frame_len]);
                } else {
                    self.len = 0;
                }
            } else if !self.discarding {
                // Reserve 1 byte for the trailing delimiter sentinel.
                if self.len + 1 < N {
                    self.buf[self.len] = b;
                    self.len += 1;
                } else {
                    // Oversized frame: discard until next delimiter.
                    self.discarding = true;
                    self.len = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(any(feature = "wire-jsonl", feature = "wire-kv", feature = "wire-postcard"))]
    use crate::{BlinkConfig, CmdError, DevicePrefs, PrefKey, PresenceMode, SignalLevel};

    #[test]
    fn frame_accumulator_splits_and_skips_empty_delimiters() {
        let mut acc = FrameAccumulator::<16>::new(b'\n');
        assert_eq!(acc.delimiter(), b'\n');

        let mut seen_lens = [0usize; 4];
        let mut count = 0usize;
        acc.push_bytes(b"\n\nabc\n\nde\n", |frame| {
            seen_lens[count] = frame.len();
            count += 1;
        });
        assert_eq!(count, 2);
        assert_eq!(seen_lens[0], 4); // "abc\n"
        assert_eq!(seen_lens[1], 3); // "de\n"

        // Oversized frame is discarded until delimiter, then resyncs cleanly.
        acc.push_bytes(b"0123456789abcdefXYZ\nok\n", |frame| {
            assert_eq!(frame, b"ok\n");
            count += 1;
        });
        assert_eq!(count, 3);
    }

    #[cfg(any(feature = "wire-jsonl", feature = "wire-kv", feature = "wire-postcard"))]
    fn verify_codec_contract<C: WireCodec>() {
        let mut buf = [0u8; 256];

        // Event encode/decode roundtrip through FrameAccumulator
        let ev = SignalEvent::CapSample {
            pin: 12,
            raw: 56,
            baseline: 54,
            delta: 2,
            threshold: 5,
            touched: false,
        };
        let encoded_ev = C::encode_event(4321, &ev, &mut buf).unwrap();
        assert_eq!(encoded_ev.last(), Some(&C::DELIMITER));

        let mut acc = FrameAccumulator::<256>::for_codec::<C>();
        let mut decoded_ev = None;
        // Feed leading resync delimiters + fragmented frame + trailing resync delimiters
        acc.push_bytes(&[C::DELIMITER, C::DELIMITER], |_| {
            panic!("empty resync delimiters must be skipped")
        });
        for chunk in encoded_ev.chunks(3) {
            acc.push_bytes(chunk, |frame| {
                decoded_ev = Some(C::decode_event(frame).unwrap());
            });
        }
        acc.push_bytes(&[C::DELIMITER], |_| {
            panic!("trailing empty delimiter must be skipped")
        });
        assert_eq!(decoded_ev, Some((4321, ev)));

        // Command encode/decode roundtrip (including empty resync frame -> Ok(None))
        assert_eq!(C::decode_cmd(&[]), Ok(None));
        assert_eq!(C::decode_cmd(&[C::DELIMITER]), Ok(None));

        let cmd = HostCmd::SetBlink(BlinkConfig {
            count: 3,
            on_ms: 120,
            off_ms: 240,
        });
        let encoded_cmd = C::encode_cmd(7, cmd, &mut buf).unwrap();
        assert_eq!(encoded_cmd.last(), Some(&C::DELIMITER));

        let mut decoded_cmd = None;
        for chunk in encoded_cmd.chunks(2) {
            acc.push_bytes(chunk, |frame| {
                decoded_cmd = C::decode_cmd(frame).unwrap();
            });
        }
        let (seq, got_cmd) = decoded_cmd.expect("expected decoded command");
        assert_eq!(got_cmd, cmd);
        if C::IS_BINARY {
            assert_eq!(seq, 7);
        }

        // Oversized garbage followed by delimiter resynchronizes cleanly
        let garbage = [0x55u8; 300];
        acc.push_bytes(&garbage, |_| panic!("oversized garbage should be discarded"));
        acc.push_bytes(&[C::DELIMITER], |_| {
            panic!("terminated oversized garbage should be discarded")
        });

        let ping_bytes = C::encode_cmd(9, HostCmd::Ping, &mut buf).unwrap();
        let mut got_ping = None;
        acc.push_bytes(ping_bytes, |frame| {
            got_ping = C::decode_cmd(frame).unwrap();
        });
        assert_eq!(got_ping.map(|(_, c)| c), Some(HostCmd::Ping));

        // Sanity-check BootReady & PrefsSnapshot events and prefs commands
        let boot = SignalEvent::BootReady {
            mode: PresenceMode::Bare,
        };
        let encoded_boot = C::encode_event(10, &boot, &mut buf).unwrap();
        assert_eq!(C::decode_event(encoded_boot), Ok((10, boot)));

        let prefs_ev = SignalEvent::PrefsSnapshot {
            prefs: DevicePrefs::DEFAULT,
            persisted: false,
            seq: 3,
        };
        let encoded_prefs = C::encode_event(20, &prefs_ev, &mut buf).unwrap();
        assert_eq!(C::decode_event(encoded_prefs), Ok((20, prefs_ev)));

        for pcmd in [
            HostCmd::GetPrefs,
            HostCmd::SetPref {
                key: PrefKey::CaptouchThreshold,
                value: 9,
            },
            HostCmd::SavePrefs,
            HostCmd::ResetPrefs,
        ] {
            let enc = C::encode_cmd(11, pcmd, &mut buf).unwrap();
            let decoded = C::decode_cmd(enc).unwrap().expect("decoded pref cmd");
            assert_eq!(decoded.1, pcmd);
        }
        let _ = (SignalLevel::Tuning, CmdError::DecodeError);
    }

    #[cfg(feature = "wire-jsonl")]
    #[test]
    fn jsonl_codec_satisfies_wire_codec_contract() {
        assert_eq!(JsonlCodec::NAME, "jsonl");
        assert_eq!(JsonlCodec::FORMAT, WireFormat::Jsonl);
        assert_eq!(JsonlCodec::DELIMITER, b'\n');
        assert!(!JsonlCodec::IS_BINARY);
        verify_codec_contract::<JsonlCodec>();

        // Whitespace-only / CRLF lines silently return Ok(None)
        assert_eq!(JsonlCodec::decode_cmd(b"\r\n"), Ok(None));
        assert_eq!(JsonlCodec::decode_cmd(b"   \t\r\n"), Ok(None));
        // Bad commands preserve CmdError distinction via WireError::to_cmd_error
        assert_eq!(
            JsonlCodec::decode_cmd(b"bogus\n").unwrap_err().to_cmd_error(),
            CmdError::UnknownCmd
        );
        assert_eq!(
            JsonlCodec::decode_cmd(b"blink 1 2\n").unwrap_err().to_cmd_error(),
            CmdError::InvalidArgs
        );
    }

    #[cfg(feature = "wire-kv")]
    #[test]
    fn kv_codec_satisfies_wire_codec_contract() {
        assert_eq!(KvCodec::NAME, "kv");
        assert_eq!(KvCodec::FORMAT, WireFormat::Kv);
        assert_eq!(KvCodec::DELIMITER, b'\n');
        assert!(!KvCodec::IS_BINARY);
        verify_codec_contract::<KvCodec>();

        assert_eq!(KvCodec::decode_cmd(b"\r\n"), Ok(None));
        assert_eq!(KvCodec::decode_cmd(b"  \n"), Ok(None));
    }

    #[cfg(feature = "wire-postcard")]
    #[test]
    fn postcard_codec_satisfies_wire_codec_contract() {
        assert_eq!(PostcardCodec::NAME, "postcard");
        assert_eq!(PostcardCodec::FORMAT, WireFormat::Postcard);
        assert_eq!(PostcardCodec::DELIMITER, 0x00);
        assert!(PostcardCodec::IS_BINARY);
        verify_codec_contract::<PostcardCodec>();

        // Multiple empty 0x00 resync bytes never error
        assert_eq!(PostcardCodec::decode_cmd(&[0x00]), Ok(None));
        assert_eq!(PostcardCodec::decode_cmd(&[]), Ok(None));
        assert_eq!(
            PostcardCodec::decode_cmd(&[0xFF, 0xFF, 0x00])
                .unwrap_err()
                .to_cmd_error(),
            CmdError::DecodeError
        );
    }
}
