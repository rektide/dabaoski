//! Host Rust reader, virtual-LED renderer, captouch tuner, and control library
//! for `Dabaoski`'s USB CDC-ACM signalling protocol (`dabaoski-signal`).
//!
//! Routes all framing, encoding, and decoding through `dabaoski_signal::wire::WireCodec`
//! and `dabaoski_signal::wire::FrameAccumulator`. Compile with all three codecs
//! (`default`: `wire-jsonl`, `wire-kv`, `wire-postcard`) for automatic format
//! detection, or with a single codec (`--no-default-features --features wire-jsonl`
//! / `wire-kv` / `wire-postcard`) to eliminate unused codecs and crates completely.

#[cfg(not(any(
    feature = "wire-jsonl",
    feature = "wire-kv",
    feature = "wire-postcard"
)))]
compile_error!(
    "dabaoski-monitor requires at least one wire codec feature: `wire-jsonl`, `wire-kv`, or `wire-postcard`"
);

pub mod render;
pub mod scroll_lock;
pub mod serial;

#[cfg(feature = "wire-jsonl")]
use dabaoski_signal::wire::JsonlCodec;
#[cfg(feature = "wire-kv")]
use dabaoski_signal::wire::KvCodec;
#[cfg(feature = "wire-postcard")]
use dabaoski_signal::wire::PostcardCodec;
use dabaoski_signal::wire::{FrameAccumulator, WireCodec};
use dabaoski_signal::{HostCmd, SignalEvent, WireError, WireFormat};

/// CLI / API wire mode selection (variants gated by compiled-in codec features).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WireMode {
    Auto,
    #[cfg(feature = "wire-jsonl")]
    Jsonl,
    #[cfg(feature = "wire-kv")]
    Kv,
    #[cfg(feature = "wire-postcard")]
    Postcard,
}

impl WireMode {
    /// Default wire mode for the currently compiled codec feature set:
    /// - Single-codec builds default directly to that single codec.
    /// - Multi-codec builds default to [`WireMode::Auto`].
    pub const fn default_compiled() -> Self {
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
            not(any(feature = "wire-jsonl", feature = "wire-kv", feature = "wire-postcard")),
        ))]
        {
            Self::Auto
        }
    }

    /// Outbound wire format to use when encoding host commands.
    ///
    /// In `Auto` mode, uses `detected` when already known; otherwise falls back
    /// to the first compiled codec (`Jsonl` > `Kv` > `Postcard`).
    pub const fn outbound_format(self, detected: Option<WireFormat>) -> WireFormat {
        match self {
            Self::Auto => match detected {
                Some(fmt) => fmt,
                None => default_outbound_format(),
            },
            #[cfg(feature = "wire-jsonl")]
            Self::Jsonl => WireFormat::Jsonl,
            #[cfg(feature = "wire-kv")]
            Self::Kv => WireFormat::Kv,
            #[cfg(feature = "wire-postcard")]
            Self::Postcard => WireFormat::Postcard,
        }
    }
}

const fn default_outbound_format() -> WireFormat {
    #[cfg(feature = "wire-jsonl")]
    {
        WireFormat::Jsonl
    }
    #[cfg(all(feature = "wire-kv", not(feature = "wire-jsonl")))]
    {
        WireFormat::Kv
    }
    #[cfg(all(
        feature = "wire-postcard",
        not(feature = "wire-jsonl"),
        not(feature = "wire-kv")
    ))]
    {
        WireFormat::Postcard
    }
    #[cfg(not(any(feature = "wire-jsonl", feature = "wire-kv", feature = "wire-postcard")))]
    {
        WireFormat::Jsonl
    }
}

/// Returns `Some(fmt)` when only a single codec is compiled into this binary.
const fn single_compiled_format() -> Option<WireFormat> {
    #[cfg(all(
        feature = "wire-jsonl",
        not(feature = "wire-kv"),
        not(feature = "wire-postcard")
    ))]
    {
        Some(WireFormat::Jsonl)
    }
    #[cfg(all(
        feature = "wire-kv",
        not(feature = "wire-jsonl"),
        not(feature = "wire-postcard")
    ))]
    {
        Some(WireFormat::Kv)
    }
    #[cfg(all(
        feature = "wire-postcard",
        not(feature = "wire-jsonl"),
        not(feature = "wire-kv")
    ))]
    {
        Some(WireFormat::Postcard)
    }
    #[cfg(any(
        all(feature = "wire-jsonl", feature = "wire-kv"),
        all(feature = "wire-jsonl", feature = "wire-postcard"),
        all(feature = "wire-kv", feature = "wire-postcard"),
        not(any(feature = "wire-jsonl", feature = "wire-kv", feature = "wire-postcard")),
    ))]
    {
        None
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

fn decode_with_codec<C: WireCodec>(frame: &[u8]) -> Option<DecodedFrame> {
    let (uptime_ms, event) = C::decode_event(frame).ok()?;
    Some(DecodedFrame {
        wire: C::FORMAT,
        uptime_ms,
        event,
        raw: frame.to_vec(),
    })
}

fn encode_with_codec<C: WireCodec>(seq: u16, cmd: HostCmd) -> Result<Vec<u8>, WireError> {
    let mut buf = [0u8; 192];
    let encoded = C::encode_cmd(seq, cmd, &mut buf)?;
    Ok(encoded.to_vec())
}

/// Stateful incremental decoder backed by `dabaoski_signal::wire::FrameAccumulator`
/// and `WireCodec` for all compiled-in codecs.
pub struct StreamDecoder {
    detected: Option<WireFormat>,
    #[cfg(any(feature = "wire-jsonl", feature = "wire-kv"))]
    text_acc: FrameAccumulator<512>,
    #[cfg(feature = "wire-postcard")]
    binary_acc: FrameAccumulator<{ PostcardCodec::MAX_FRAME_LEN }>,
}

impl StreamDecoder {
    pub fn new(mode: WireMode) -> Self {
        let detected = match mode {
            WireMode::Auto => single_compiled_format(),
            #[cfg(feature = "wire-jsonl")]
            WireMode::Jsonl => Some(WireFormat::Jsonl),
            #[cfg(feature = "wire-kv")]
            WireMode::Kv => Some(WireFormat::Kv),
            #[cfg(feature = "wire-postcard")]
            WireMode::Postcard => Some(WireFormat::Postcard),
        };
        Self {
            detected,
            #[cfg(any(feature = "wire-jsonl", feature = "wire-kv"))]
            text_acc: FrameAccumulator::new(b'\n'),
            #[cfg(feature = "wire-postcard")]
            binary_acc: FrameAccumulator::for_codec::<PostcardCodec>(),
        }
    }

    /// Returns the active or auto-detected [`WireFormat`], if known.
    pub const fn detected_wire(&self) -> Option<WireFormat> {
        self.detected
    }

    /// Feed a chunk of raw bytes from the serial port and return all decoded frames.
    pub fn push_bytes(&mut self, bytes: &[u8]) -> Vec<DecodedFrame> {
        let mut out = Vec::new();
        match self.detected {
            Some(locked) => self.push_locked_bytes(locked, bytes, &mut out),
            #[cfg(any(
                all(feature = "wire-jsonl", feature = "wire-kv"),
                all(feature = "wire-jsonl", feature = "wire-postcard"),
                all(feature = "wire-kv", feature = "wire-postcard"),
            ))]
            None => self.push_auto_bytes(bytes, &mut out),
            #[cfg(not(any(
                all(feature = "wire-jsonl", feature = "wire-kv"),
                all(feature = "wire-jsonl", feature = "wire-postcard"),
                all(feature = "wire-kv", feature = "wire-postcard"),
            )))]
            None => {}
        }
        out
    }

    fn push_locked_bytes(
        &mut self,
        format: WireFormat,
        bytes: &[u8],
        out: &mut Vec<DecodedFrame>,
    ) {
        match format {
            #[cfg(feature = "wire-jsonl")]
            WireFormat::Jsonl => {
                self.text_acc.push_bytes(bytes, |frame| {
                    if let Some(decoded) = decode_with_codec::<JsonlCodec>(frame) {
                        out.push(decoded);
                    }
                });
            }
            #[cfg(feature = "wire-kv")]
            WireFormat::Kv => {
                self.text_acc.push_bytes(bytes, |frame| {
                    if let Some(decoded) = decode_with_codec::<KvCodec>(frame) {
                        out.push(decoded);
                    }
                });
            }
            #[cfg(feature = "wire-postcard")]
            WireFormat::Postcard => {
                self.binary_acc.push_bytes(bytes, |frame| {
                    if let Some(decoded) = decode_with_codec::<PostcardCodec>(frame) {
                        out.push(decoded);
                    }
                });
            }
            #[allow(unreachable_patterns)]
            _ => {}
        }
    }

    #[cfg(any(
        all(feature = "wire-jsonl", feature = "wire-kv"),
        all(feature = "wire-jsonl", feature = "wire-postcard"),
        all(feature = "wire-kv", feature = "wire-postcard"),
    ))]
    fn push_auto_bytes(&mut self, bytes: &[u8], out: &mut Vec<DecodedFrame>) {
        for &b in bytes {
            if let Some(locked) = self.detected {
                self.push_locked_bytes(locked, &[b], out);
                continue;
            }

            // Feed byte to COBS accumulator first so `0x00`-terminated binary frames
            // are detected immediately.
            #[cfg(feature = "wire-postcard")]
            {
                let mut postcard_hit = false;
                self.binary_acc.push_bytes(&[b], |frame| {
                    if let Some(decoded) = decode_with_codec::<PostcardCodec>(frame) {
                        out.push(decoded);
                        postcard_hit = true;
                    }
                });
                if postcard_hit {
                    self.detected = Some(WireFormat::Postcard);
                    #[cfg(any(feature = "wire-jsonl", feature = "wire-kv"))]
                    self.text_acc.clear();
                    continue;
                }
            }

            // Simultaneously feed newline accumulator for JSONL / KV auto-detection,
            // skipping NUL bytes so COBS delimiters cannot pollute text framing.
            #[cfg(any(feature = "wire-jsonl", feature = "wire-kv"))]
            if b != 0 {
                let mut detected_text: Option<WireFormat> = None;
                self.text_acc.push_bytes(&[b], |frame| {
                    #[cfg(feature = "wire-jsonl")]
                    if let Some(decoded) = decode_with_codec::<JsonlCodec>(frame) {
                        detected_text = Some(WireFormat::Jsonl);
                        out.push(decoded);
                        return;
                    }
                    #[cfg(feature = "wire-kv")]
                    if let Some(decoded) = decode_with_codec::<KvCodec>(frame) {
                        detected_text = Some(WireFormat::Kv);
                        out.push(decoded);
                    }
                });
                if let Some(fmt) = detected_text {
                    self.detected = Some(fmt);
                    #[cfg(feature = "wire-postcard")]
                    self.binary_acc.clear();
                }
            }
        }
    }
}

/// Encode a single [`HostCmd`] frame for `wire` using its [`WireCodec`].
pub fn encode_host_command(wire: WireFormat, seq: u16, cmd: HostCmd) -> Result<Vec<u8>, WireError> {
    match wire {
        #[cfg(feature = "wire-jsonl")]
        WireFormat::Jsonl => encode_with_codec::<JsonlCodec>(seq, cmd),
        #[cfg(feature = "wire-kv")]
        WireFormat::Kv => encode_with_codec::<KvCodec>(seq, cmd),
        #[cfg(feature = "wire-postcard")]
        WireFormat::Postcard => encode_with_codec::<PostcardCodec>(seq, cmd),
        #[allow(unreachable_patterns)]
        _ => Err(WireError::InvalidFormat),
    }
}

/// Encode a [`HostCmd`] ready for serial transmission on a freshly opened port.
///
/// For binary Postcard+COBS commands, prefixes a leading `0x00` COBS resync
/// delimiter so that:
/// - an already-aligned device RX accumulator silently ignores the empty `0x00`,
/// - a misaligned RX accumulator flushes any partial stale frame before decoding
///   the command cleanly.
pub fn encode_host_command_for_tx(
    wire: WireFormat,
    seq: u16,
    cmd: HostCmd,
) -> Result<Vec<u8>, WireError> {
    let payload = encode_host_command(wire, seq, cmd)?;
    if wire == WireFormat::Postcard {
        let mut out = Vec::with_capacity(1 + payload.len());
        out.push(0x00);
        out.extend_from_slice(&payload);
        Ok(out)
    } else {
        Ok(payload)
    }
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
        HostCmd::GetPrefs | HostCmd::SetPref { .. } => {
            matches!(event, SignalEvent::PrefsSnapshot { .. })
        }
        HostCmd::SavePrefs | HostCmd::ResetPrefs => {
            matches!(event, SignalEvent::PrefsSnapshot { .. } | SignalEvent::Ack { .. })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dabaoski_signal::{BlinkConfig, PrefKey, PresenceMode, SignalLevel};

    fn all_cmds() -> [HostCmd; 13] {
        [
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
            HostCmd::GetPrefs,
            HostCmd::SetPref {
                key: PrefKey::CaptouchThreshold,
                value: 8,
            },
            HostCmd::SavePrefs,
            HostCmd::ResetPrefs,
        ]
    }

    #[cfg(feature = "wire-jsonl")]
    #[test]
    fn decoder_detects_and_decodes_jsonl_stream() {
        let mut wire_bytes = Vec::new();
        let mut buf = [0u8; JsonlCodec::MAX_FRAME_LEN];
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
        wire_bytes.extend_from_slice(JsonlCodec::encode_event(10, &e1, &mut buf).unwrap());
        wire_bytes.extend_from_slice(JsonlCodec::encode_event(1254, &e2, &mut buf).unwrap());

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

    #[cfg(feature = "wire-kv")]
    #[test]
    fn decoder_detects_and_decodes_kv_stream() {
        let mut wire_bytes = Vec::new();
        let mut buf = [0u8; KvCodec::MAX_FRAME_LEN];
        let e1 = SignalEvent::UpPrompt;
        let e2 = SignalEvent::BlinkInfo {
            blink: BlinkConfig {
                count: 3,
                on_ms: 120,
                off_ms: 240,
            },
        };
        wire_bytes.extend_from_slice(KvCodec::encode_event(500, &e1, &mut buf).unwrap());
        wire_bytes.extend_from_slice(KvCodec::encode_event(600, &e2, &mut buf).unwrap());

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

    #[cfg(feature = "wire-postcard")]
    #[test]
    fn decoder_detects_and_decodes_postcard_cobs_stream() {
        let mut wire_bytes = Vec::new();
        let mut buf = [0u8; PostcardCodec::MAX_FRAME_LEN];
        let e1 = SignalEvent::UpConfirmed;
        let e2 = SignalEvent::CapSample {
            pin: 12,
            raw: 150,
            baseline: 128,
            delta: 22,
            threshold: 5,
            touched: true,
        };
        wire_bytes.extend_from_slice(PostcardCodec::encode_event(42, &e1, &mut buf).unwrap());
        wire_bytes.extend_from_slice(PostcardCodec::encode_event(900, &e2, &mut buf).unwrap());

        let mut dec = StreamDecoder::new(WireMode::Auto);
        let mut frames = Vec::new();
        for chunk in wire_bytes.chunks(3) {
            frames.extend(dec.push_bytes(chunk));
        }

        assert_eq!(dec.detected_wire(), Some(WireFormat::Postcard));
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].uptime_ms, 42);
        assert_eq!(frames[0].event, e1);
        assert_eq!(frames[1].uptime_ms, 900);
        assert_eq!(frames[1].event, e2);
    }

    #[test]
    fn command_encoding_roundtrips_for_compiled_codecs() {
        let _ = PresenceMode::Bare;
        for cmd in all_cmds() {
            #[cfg(feature = "wire-jsonl")]
            {
                let j = encode_host_command(WireFormat::Jsonl, 1, cmd).unwrap();
                assert_eq!(JsonlCodec::decode_cmd(&j), Ok(Some((0, cmd))));
            }

            #[cfg(feature = "wire-kv")]
            {
                let k = encode_host_command(WireFormat::Kv, 2, cmd).unwrap();
                assert_eq!(KvCodec::decode_cmd(&k), Ok(Some((0, cmd))));
            }

            #[cfg(feature = "wire-postcard")]
            {
                let p = encode_host_command(WireFormat::Postcard, 7, cmd).unwrap();
                assert_eq!(PostcardCodec::decode_cmd(&p), Ok(Some((7, cmd))));

                // Verify tx-framed Postcard command prefixes 0x00 resync byte
                // and cleanly recovers through FrameAccumulator even after stale bytes.
                let tx = encode_host_command_for_tx(WireFormat::Postcard, 7, cmd).unwrap();
                assert_eq!(tx.first(), Some(&0x00));
                assert_eq!(tx.last(), Some(&0x00));

                let mut acc =
                    FrameAccumulator::<{ PostcardCodec::MAX_FRAME_LEN }>::for_codec::<PostcardCodec>(
                    );
                let mut got = None;
                acc.push_bytes(&tx, |frame| {
                    got = PostcardCodec::decode_cmd(frame).unwrap();
                });
                assert_eq!(got, Some((7, cmd)));
            }
        }
    }
}
