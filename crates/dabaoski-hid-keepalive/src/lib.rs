//! Opt-in, zero-alloc FIDO `CTAPHID_KEEPALIVE` signalling wrapper for Dabaoski.
//!
//! Wraps any [`dabaoski_usb::FidoTransport`] at the 64-byte raw HID report boundary
//! without touching upstream OpenSK internals:
//! - Tracks the active unicast CTAPHID channel ID (`CID`) from incoming CTAPHID
//!   initialization packets (`cmd & 0x80 != 0`, rejecting broadcast `0xFFFFFFFF`
//!   and zero `0x00000000`).
//! - Observes outgoing `CTAPHID_KEEPALIVE` (`0xBB` = `0x80 | 0x3B`) frames sent
//!   by OpenSK (`STATUS_PROCESSING = 0x01`, `STATUS_UPNEEDED = 0x02`, or optional
//!   vendor status bytes `0x80..=0xFF`), updating [`KeepaliveStats`] and invoking
//!   a pluggable [`KeepaliveObserver`].
//! - Exposes explicit, rate-limited keepalive emission on the active channel via
//!   [`KeepaliveTransport::emit_keepalive`] and
//!   [`KeepaliveTransport::emit_keepalive_if_due`].

#![no_std]

use dabaoski_usb::{FidoTransport, HID_PACKET_SIZE, HidPacket, RecvOutcome, TransportError};
use core::fmt;

/// Bit 7 of a CTAPHID command byte indicates an initialization packet.
pub const CTAPHID_TYPE_INIT: u8 = 0x80;

/// Raw CTAPHID `KEEPALIVE` command identifier without `TYPE_INIT` (`0x3B`).
pub const CTAPHID_CMD_KEEPALIVE_RAW: u8 = 0x3B;

/// Wire command byte for `CTAPHID_KEEPALIVE` (`0x80 | 0x3B = 0xBB`).
pub const CTAPHID_CMD_KEEPALIVE: u8 = CTAPHID_TYPE_INIT | CTAPHID_CMD_KEEPALIVE_RAW;

/// CTAPHID broadcast channel identifier (`0xFFFFFFFF`).
pub const BROADCAST_CID: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

/// Reserved all-zero channel identifier (`0x00000000`).
pub const ZERO_CID: [u8; 4] = [0x00, 0x00, 0x00, 0x00];

/// Standard CTAPHID keepalive status: authenticator is still processing (`0x01`).
pub const STATUS_PROCESSING: u8 = 0x01;

/// Standard CTAPHID keepalive status: user presence confirmation needed (`0x02`).
pub const STATUS_UPNEEDED: u8 = 0x02;

/// First optional vendor-defined keepalive status byte (`0x80..=0xFF`).
pub const VENDOR_STATUS_MIN: u8 = 0x80;

/// Default minimum interval between emitted keepalive frames per CTAPHID spec (100 ms).
pub const DEFAULT_MIN_INTERVAL_MS: u64 = 100;

/// Returns `true` if `cid` is a valid allocated unicast channel ID (neither
/// all-zero nor broadcast `0xFFFFFFFF`).
#[inline]
pub const fn is_valid_channel_cid(cid: [u8; 4]) -> bool {
    let is_zero = cid[0] == 0 && cid[1] == 0 && cid[2] == 0 && cid[3] == 0;
    let is_broadcast = cid[0] == 0xFF && cid[1] == 0xFF && cid[2] == 0xFF && cid[3] == 0xFF;
    !is_zero && !is_broadcast
}

/// Decoded `CTAPHID_KEEPALIVE` 1-byte status payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeepaliveStatus {
    /// `STATUS_PROCESSING` (`0x01`): authenticator is still processing the request.
    Processing,
    /// `STATUS_UPNEEDED` (`0x02`): authenticator is waiting for physical user presence.
    UpNeeded,
    /// Optional vendor-range status byte (`0x80..=0xFF`).
    Vendor(u8),
}

impl KeepaliveStatus {
    /// Decode a raw `CTAPHID_KEEPALIVE` status byte.
    ///
    /// Accepts `0x01` (`Processing`), `0x02` (`UpNeeded`), and vendor-range
    /// bytes `0x80..=0xFF` (`Vendor`). Reserved bytes (`0x00`, `0x03..=0x7F`)
    /// return `None`.
    #[inline]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            STATUS_PROCESSING => Some(Self::Processing),
            STATUS_UPNEEDED => Some(Self::UpNeeded),
            VENDOR_STATUS_MIN..=0xFF => Some(Self::Vendor(byte)),
            _ => None,
        }
    }

    /// Construct a validated vendor status in `0x80..=0xFF`.
    #[inline]
    pub const fn vendor(byte: u8) -> Option<Self> {
        if byte >= VENDOR_STATUS_MIN {
            Some(Self::Vendor(byte))
        } else {
            None
        }
    }

    /// Encode this status back to its wire byte.
    #[inline]
    pub const fn as_byte(self) -> u8 {
        match self {
            Self::Processing => STATUS_PROCESSING,
            Self::UpNeeded => STATUS_UPNEEDED,
            Self::Vendor(b) => b,
        }
    }

    /// Returns `true` if this status is in the valid standard or vendor range.
    #[inline]
    pub const fn is_valid(self) -> bool {
        match self {
            Self::Processing | Self::UpNeeded => true,
            Self::Vendor(b) => b >= VENDOR_STATUS_MIN,
        }
    }
}

impl fmt::Display for KeepaliveStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Processing => f.write_str("PROCESSING"),
            Self::UpNeeded => f.write_str("UPNEEDED"),
            Self::Vendor(b) => write!(f, "VENDOR(0x{b:02x})"),
        }
    }
}

/// Event emitted to a [`KeepaliveObserver`] whenever a `CTAPHID_KEEPALIVE`
/// frame is transmitted on a valid channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeepaliveEvent {
    /// 4-byte CTAPHID channel ID on which the keepalive was sent.
    pub cid: [u8; 4],
    /// Decoded keepalive status.
    pub status: KeepaliveStatus,
    /// Monotonic 1-based counter across all keepalive events observed by this transport.
    pub counter: u64,
}

/// Cumulative counters and last-seen state for observed `CTAPHID_KEEPALIVE` frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeepaliveStats {
    /// Count of observed `STATUS_PROCESSING` (`0x01`) frames.
    pub processing_count: u64,
    /// Count of observed `STATUS_UPNEEDED` (`0x02`) frames.
    pub up_needed_count: u64,
    /// Count of observed vendor-range (`0x80..=0xFF`) keepalive frames.
    pub vendor_count: u64,
    /// Channel ID of the most recently observed keepalive frame, if any.
    pub last_cid: Option<[u8; 4]>,
    /// Status of the most recently observed keepalive frame, if any.
    pub last_status: Option<KeepaliveStatus>,
}

impl KeepaliveStats {
    /// Total number of keepalive frames recorded across all categories.
    #[inline]
    pub const fn total_count(&self) -> u64 {
        self.processing_count
            .saturating_add(self.up_needed_count)
            .saturating_add(self.vendor_count)
    }
}

/// Observer notified whenever a valid outgoing `CTAPHID_KEEPALIVE` frame is seen.
pub trait KeepaliveObserver {
    /// Called after a `CTAPHID_KEEPALIVE` packet is successfully sent.
    fn on_keepalive(&mut self, event: KeepaliveEvent);
}

/// Zero-sized default observer that compiles down to a no-op.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoopObserver;

impl KeepaliveObserver for NoopObserver {
    #[inline(always)]
    fn on_keepalive(&mut self, _event: KeepaliveEvent) {}
}

/// Rate-limiting policy for explicit keepalive emission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeepalivePolicy {
    /// Minimum spacing in milliseconds between emitted keepalives (default: `100` ms).
    pub min_interval_ms: u64,
}

impl KeepalivePolicy {
    /// Default CTAPHID specification keepalive cadence (100 ms).
    pub const DEFAULT: Self = Self {
        min_interval_ms: DEFAULT_MIN_INTERVAL_MS,
    };

    /// Create a policy with a custom minimum interval in milliseconds.
    #[inline]
    pub const fn new(min_interval_ms: u64) -> Self {
        Self { min_interval_ms }
    }
}

impl Default for KeepalivePolicy {
    #[inline]
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Monotonic-timestamp rate limiter enforcing [`KeepalivePolicy::min_interval_ms`]
/// so explicit keepalive emission never floods the USB HID IN endpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeepaliveRateLimiter {
    policy: KeepalivePolicy,
    last_sent_ms: Option<u64>,
}

impl Default for KeepaliveRateLimiter {
    #[inline]
    fn default() -> Self {
        Self::new(KeepalivePolicy::DEFAULT)
    }
}

impl KeepaliveRateLimiter {
    /// Construct a rate limiter with the given [`KeepalivePolicy`].
    #[inline]
    pub const fn new(policy: KeepalivePolicy) -> Self {
        Self {
            policy,
            last_sent_ms: None,
        }
    }

    /// Return the configured [`KeepalivePolicy`].
    #[inline]
    pub const fn policy(&self) -> KeepalivePolicy {
        self.policy
    }

    /// Update the rate-limiting policy.
    #[inline]
    pub fn set_policy(&mut self, policy: KeepalivePolicy) {
        self.policy = policy;
    }

    /// Timestamp (in milliseconds) of the last recorded keepalive, if any.
    #[inline]
    pub const fn last_sent_ms(&self) -> Option<u64> {
        self.last_sent_ms
    }

    /// Returns `true` if emitting a keepalive at `now_ms` satisfies `min_interval_ms`.
    #[inline]
    pub const fn should_send(&self, now_ms: u64) -> bool {
        match self.last_sent_ms {
            None => true,
            Some(prev) => now_ms.saturating_sub(prev) >= self.policy.min_interval_ms,
        }
    }

    /// Record that a keepalive was sent at `now_ms`.
    #[inline]
    pub fn record_sent(&mut self, now_ms: u64) {
        self.last_sent_ms = Some(now_ms);
    }

    /// Atomically check `should_send(now_ms)` and record `now_ms` if allowed.
    #[inline]
    pub fn allow(&mut self, now_ms: u64) -> bool {
        if self.should_send(now_ms) {
            self.last_sent_ms = Some(now_ms);
            true
        } else {
            false
        }
    }

    /// Reset the last-sent timestamp so the next check is immediately allowed.
    #[inline]
    pub fn reset(&mut self) {
        self.last_sent_ms = None;
    }
}

/// Build a 64-byte `CTAPHID_KEEPALIVE` (`0xBB`, `BCNT = 0x0001`) report.
///
/// Layout:
/// - `pkt[0..4]`: `cid`
/// - `pkt[4]`: `0xBB` (`TYPE_INIT | CTAPHID_KEEPALIVE`)
/// - `pkt[5..7]`: `[0x00, 0x01]` (payload length = 1)
/// - `pkt[7]`: `status`
/// - `pkt[8..64]`: zero padding
#[inline]
pub const fn build_keepalive_packet(cid: [u8; 4], status: u8) -> HidPacket {
    let mut pkt = [0u8; HID_PACKET_SIZE];
    pkt[0] = cid[0];
    pkt[1] = cid[1];
    pkt[2] = cid[2];
    pkt[3] = cid[3];
    pkt[4] = CTAPHID_CMD_KEEPALIVE;
    pkt[5] = 0x00;
    pkt[6] = 0x01;
    pkt[7] = status;
    pkt
}

/// Parse a 64-byte `CTAPHID_KEEPALIVE` report into `(cid, status)`.
///
/// Returns `Some((cid, status))` iff `pkt[4] == 0xBB` and the big-endian
/// payload length (`pkt[5..7]`) equals `1`.
#[inline]
pub const fn parse_keepalive_packet(pkt: &HidPacket) -> Option<([u8; 4], u8)> {
    if pkt[4] == CTAPHID_CMD_KEEPALIVE && pkt[5] == 0x00 && pkt[6] == 0x01 {
        Some(([pkt[0], pkt[1], pkt[2], pkt[3]], pkt[7]))
    } else {
        None
    }
}

/// Transparent [`FidoTransport`] wrapper that tracks active unicast CIDs,
/// observes outgoing `CTAPHID_KEEPALIVE` frames, and supports explicit
/// rate-limited keepalive emission.
#[derive(Debug)]
pub struct KeepaliveTransport<T, O = NoopObserver> {
    inner: T,
    observer: O,
    active_cid: Option<[u8; 4]>,
    stats: KeepaliveStats,
    counter: u64,
    rate_limiter: KeepaliveRateLimiter,
}

impl<T> KeepaliveTransport<T, NoopObserver> {
    /// Wrap `inner` with the zero-cost [`NoopObserver`] and default 100 ms policy.
    #[inline]
    pub const fn new(inner: T) -> Self {
        Self::with_observer(inner, NoopObserver)
    }
}

impl<T, O> KeepaliveTransport<T, O> {
    /// Wrap `inner` with a custom [`KeepaliveObserver`] and default 100 ms policy.
    #[inline]
    pub const fn with_observer(inner: T, observer: O) -> Self {
        Self::with_observer_and_policy(inner, observer, KeepalivePolicy::DEFAULT)
    }

    /// Wrap `inner` with a custom [`KeepaliveObserver`] and [`KeepalivePolicy`].
    #[inline]
    pub const fn with_observer_and_policy(
        inner: T,
        observer: O,
        policy: KeepalivePolicy,
    ) -> Self {
        Self {
            inner,
            observer,
            active_cid: None,
            stats: KeepaliveStats {
                processing_count: 0,
                up_needed_count: 0,
                vendor_count: 0,
                last_cid: None,
                last_status: None,
            },
            counter: 0,
            rate_limiter: KeepaliveRateLimiter::new(policy),
        }
    }

    /// Override the rate-limiting policy using builder chaining.
    #[inline]
    pub const fn with_policy(mut self, policy: KeepalivePolicy) -> Self {
        self.rate_limiter = KeepaliveRateLimiter::new(policy);
        self
    }

    /// Borrow the wrapped transport.
    #[inline]
    pub const fn inner(&self) -> &T {
        &self.inner
    }

    /// Mutably borrow the wrapped transport.
    #[inline]
    pub fn inner_mut(&mut self) -> &mut T {
        &mut self.inner
    }

    /// Unwrap and return the inner transport.
    #[inline]
    pub fn into_inner(self) -> T {
        self.inner
    }

    /// Borrow the observer.
    #[inline]
    pub const fn observer(&self) -> &O {
        &self.observer
    }

    /// Mutably borrow the observer.
    #[inline]
    pub fn observer_mut(&mut self) -> &mut O {
        &mut self.observer
    }

    /// Most recently observed valid unicast incoming CID, if any.
    #[inline]
    pub const fn active_cid(&self) -> Option<[u8; 4]> {
        self.active_cid
    }

    /// Explicitly set the active CID if it is a valid unicast channel ID.
    /// Returns `false` (leaving state unchanged) for broadcast or zero CIDs.
    #[inline]
    pub fn set_active_cid(&mut self, cid: [u8; 4]) -> bool {
        if is_valid_channel_cid(cid) {
            self.active_cid = Some(cid);
            true
        } else {
            false
        }
    }

    /// Clear the tracked active CID.
    #[inline]
    pub fn clear_active_cid(&mut self) {
        self.active_cid = None;
    }

    /// Snapshot of cumulative keepalive statistics.
    #[inline]
    pub const fn stats(&self) -> KeepaliveStats {
        self.stats
    }

    /// Monotonic count of all observed keepalive events.
    #[inline]
    pub const fn counter(&self) -> u64 {
        self.counter
    }

    /// Return the configured [`KeepalivePolicy`].
    #[inline]
    pub const fn policy(&self) -> KeepalivePolicy {
        self.rate_limiter.policy()
    }

    /// Update the rate-limiting [`KeepalivePolicy`].
    #[inline]
    pub fn set_policy(&mut self, policy: KeepalivePolicy) {
        self.rate_limiter.set_policy(policy);
    }

    /// Borrow the internal [`KeepaliveRateLimiter`].
    #[inline]
    pub const fn rate_limiter(&self) -> &KeepaliveRateLimiter {
        &self.rate_limiter
    }

    /// Mutably borrow the internal [`KeepaliveRateLimiter`].
    #[inline]
    pub fn rate_limiter_mut(&mut self) -> &mut KeepaliveRateLimiter {
        &mut self.rate_limiter
    }

    fn observe_incoming(&mut self, pkt: &HidPacket) {
        let cmd = pkt[4];
        if (cmd & CTAPHID_TYPE_INIT) == 0 {
            return;
        }
        let cid = [pkt[0], pkt[1], pkt[2], pkt[3]];
        if is_valid_channel_cid(cid) {
            self.active_cid = Some(cid);
        }
    }
}

impl<T: FidoTransport, O: KeepaliveObserver> KeepaliveTransport<T, O> {
    /// Explicitly emit a `CTAPHID_KEEPALIVE` frame on the active unicast channel.
    ///
    /// Returns `Ok(())` without transmitting if no active unicast CID has been
    /// established yet (or if the CID is broadcast/zero).
    /// Returns `Err(TransportError::Internal)` if `status` is an out-of-range
    /// `KeepaliveStatus::Vendor(b)` with `b < 0x80`.
    pub fn emit_keepalive(&mut self, status: KeepaliveStatus) -> Result<(), TransportError> {
        let Some(cid) = self.active_cid else {
            return Ok(());
        };
        if !is_valid_channel_cid(cid) {
            return Ok(());
        }
        if !status.is_valid() {
            return Err(TransportError::Internal);
        }
        let pkt = build_keepalive_packet(cid, status.as_byte());
        self.send_packet(&pkt)
    }

    /// Rate-limited variant of [`Self::emit_keepalive`] enforcing
    /// [`KeepalivePolicy::min_interval_ms`] against monotonic `now_ms`.
    ///
    /// Returns `Ok(true)` if a keepalive packet was sent, or `Ok(false)` if
    /// skipped due to missing active CID or rate limiting.
    pub fn emit_keepalive_if_due(
        &mut self,
        status: KeepaliveStatus,
        now_ms: u64,
    ) -> Result<bool, TransportError> {
        let Some(cid) = self.active_cid else {
            return Ok(false);
        };
        if !is_valid_channel_cid(cid) {
            return Ok(false);
        }
        if !status.is_valid() {
            return Err(TransportError::Internal);
        }
        if !self.rate_limiter.should_send(now_ms) {
            return Ok(false);
        }
        let pkt = build_keepalive_packet(cid, status.as_byte());
        self.send_packet(&pkt)?;
        self.rate_limiter.record_sent(now_ms);
        Ok(true)
    }

    fn observe_outgoing(&mut self, pkt: &HidPacket) {
        if let Some((cid, raw_status)) = parse_keepalive_packet(pkt) {
            if !is_valid_channel_cid(cid) {
                return;
            }
            if let Some(status) = KeepaliveStatus::from_byte(raw_status) {
                self.record_keepalive(cid, status);
            }
        }
    }

    fn record_keepalive(&mut self, cid: [u8; 4], status: KeepaliveStatus) {
        match status {
            KeepaliveStatus::Processing => {
                self.stats.processing_count = self.stats.processing_count.saturating_add(1);
            }
            KeepaliveStatus::UpNeeded => {
                self.stats.up_needed_count = self.stats.up_needed_count.saturating_add(1);
            }
            KeepaliveStatus::Vendor(_) => {
                self.stats.vendor_count = self.stats.vendor_count.saturating_add(1);
            }
        }
        self.stats.last_cid = Some(cid);
        self.stats.last_status = Some(status);
        self.counter = self.counter.saturating_add(1);
        self.observer.on_keepalive(KeepaliveEvent {
            cid,
            status,
            counter: self.counter,
        });
    }
}

impl<T: FidoTransport, O: KeepaliveObserver> FidoTransport for KeepaliveTransport<T, O> {
    fn send_packet(&mut self, packet: &HidPacket) -> Result<(), TransportError> {
        self.inner.send_packet(packet)?;
        self.observe_outgoing(packet);
        Ok(())
    }

    fn recv_packet(&mut self, timeout_ms: Option<u64>) -> Result<RecvOutcome, TransportError> {
        let outcome = self.inner.recv_packet(timeout_ms)?;
        if let RecvOutcome::Packet(ref pkt) = outcome {
            self.observe_incoming(pkt);
        }
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dabaoski_usb::MockTransport;
    use core::mem::size_of;

    fn make_init_packet(cid: [u8; 4], cmd: u8) -> HidPacket {
        let mut pkt = [0u8; HID_PACKET_SIZE];
        pkt[0..4].copy_from_slice(&cid);
        pkt[4] = cmd;
        pkt
    }

    fn make_cont_packet(cid: [u8; 4], seq: u8) -> HidPacket {
        let mut pkt = [0u8; HID_PACKET_SIZE];
        pkt[0..4].copy_from_slice(&cid);
        pkt[4] = seq & 0x7F;
        pkt
    }

    struct RecordingObserver {
        events: [Option<KeepaliveEvent>; 16],
        len: usize,
    }

    impl RecordingObserver {
        const fn new() -> Self {
            Self {
                events: [None; 16],
                len: 0,
            }
        }

        fn slice(&self) -> &[Option<KeepaliveEvent>] {
            &self.events[..self.len]
        }
    }

    impl KeepaliveObserver for RecordingObserver {
        fn on_keepalive(&mut self, event: KeepaliveEvent) {
            if self.len < self.events.len() {
                self.events[self.len] = Some(event);
                self.len += 1;
            }
        }
    }

    #[derive(Default)]
    struct FailingTransport {
        fail_send: bool,
    }

    impl FidoTransport for FailingTransport {
        fn send_packet(&mut self, _packet: &HidPacket) -> Result<(), TransportError> {
            if self.fail_send {
                Err(TransportError::Disconnected)
            } else {
                Ok(())
            }
        }

        fn recv_packet(&mut self, _timeout_ms: Option<u64>) -> Result<RecvOutcome, TransportError> {
            Ok(RecvOutcome::Timeout)
        }
    }

    #[test]
    fn packet_build_and_parse_roundtrip() {
        let cid = [0x12, 0x34, 0x56, 0x78];
        for status in [STATUS_PROCESSING, STATUS_UPNEEDED, 0x80, 0xFE, 0xFF] {
            let pkt = build_keepalive_packet(cid, status);
            assert_eq!(&pkt[0..4], &cid);
            assert_eq!(pkt[4], CTAPHID_CMD_KEEPALIVE);
            assert_eq!(&pkt[5..7], &[0x00, 0x01]);
            assert_eq!(pkt[7], status);
            assert!(pkt[8..].iter().all(|&b| b == 0));
            assert_eq!(parse_keepalive_packet(&pkt), Some((cid, status)));
        }
    }

    #[test]
    fn parse_rejects_non_keepalive_and_bad_lengths() {
        let cid = [0x01, 0x02, 0x03, 0x04];

        // Wrong command (e.g., CTAPHID_CBOR 0x90)
        let mut cbor = build_keepalive_packet(cid, STATUS_PROCESSING);
        cbor[4] = 0x90;
        assert_eq!(parse_keepalive_packet(&cbor), None);

        // Missing TYPE_INIT bit (0x3B instead of 0xBB)
        let mut cont = build_keepalive_packet(cid, STATUS_PROCESSING);
        cont[4] = CTAPHID_CMD_KEEPALIVE_RAW;
        assert_eq!(parse_keepalive_packet(&cont), None);

        // BCNT = 0
        let mut bcnt0 = build_keepalive_packet(cid, STATUS_PROCESSING);
        bcnt0[6] = 0x00;
        assert_eq!(parse_keepalive_packet(&bcnt0), None);

        // BCNT = 2
        let mut bcnt2 = build_keepalive_packet(cid, STATUS_PROCESSING);
        bcnt2[6] = 0x02;
        assert_eq!(parse_keepalive_packet(&bcnt2), None);

        // BCNT = 0x0101
        let mut bcnt_hi = build_keepalive_packet(cid, STATUS_PROCESSING);
        bcnt_hi[5] = 0x01;
        assert_eq!(parse_keepalive_packet(&bcnt_hi), None);
    }

    #[test]
    fn status_encoding_and_validation() {
        assert_eq!(
            KeepaliveStatus::from_byte(0x01),
            Some(KeepaliveStatus::Processing)
        );
        assert_eq!(
            KeepaliveStatus::from_byte(0x02),
            Some(KeepaliveStatus::UpNeeded)
        );
        assert_eq!(
            KeepaliveStatus::from_byte(0x80),
            Some(KeepaliveStatus::Vendor(0x80))
        );
        assert_eq!(
            KeepaliveStatus::from_byte(0xFF),
            Some(KeepaliveStatus::Vendor(0xFF))
        );
        assert_eq!(KeepaliveStatus::from_byte(0x00), None);
        assert_eq!(KeepaliveStatus::from_byte(0x03), None);
        assert_eq!(KeepaliveStatus::from_byte(0x7F), None);

        assert_eq!(KeepaliveStatus::vendor(0x7F), None);
        assert_eq!(
            KeepaliveStatus::vendor(0x80),
            Some(KeepaliveStatus::Vendor(0x80))
        );
        assert!(KeepaliveStatus::Processing.is_valid());
        assert!(KeepaliveStatus::UpNeeded.is_valid());
        assert!(KeepaliveStatus::Vendor(0xA5).is_valid());
        assert!(!KeepaliveStatus::Vendor(0x05).is_valid());
    }

    #[test]
    fn cid_tracking_ignores_broadcast_zero_and_continuation_packets() {
        let mut mock = MockTransport::default();
        // Broadcast CTAPHID_INIT (0x86) must not set active_cid
        mock.push_incoming(make_init_packet(BROADCAST_CID, 0x86));
        // Zero CID init must not set active_cid
        mock.push_incoming(make_init_packet(ZERO_CID, 0x90));
        // Continuation packet on a unicast CID must not set active_cid
        mock.push_incoming(make_cont_packet([0x11, 0x22, 0x33, 0x44], 0x00));
        // Valid unicast CTAPHID_CBOR init sets active_cid
        let cid1 = [0x11, 0x22, 0x33, 0x44];
        mock.push_incoming(make_init_packet(cid1, 0x90));
        // Subsequent broadcast init does not clobber active_cid
        mock.push_incoming(make_init_packet(BROADCAST_CID, 0x86));
        // Subsequent continuation on different CID does not clobber active_cid
        mock.push_incoming(make_cont_packet([0x55, 0x66, 0x77, 0x88], 0x01));
        // New unicast init updates active_cid
        let cid2 = [0xAA, 0xBB, 0xCC, 0xDD];
        mock.push_incoming(make_init_packet(cid2, 0x81));

        let mut transport = KeepaliveTransport::new(mock);
        assert_eq!(transport.active_cid(), None);

        assert!(matches!(
            transport.recv_packet(Some(0)),
            Ok(RecvOutcome::Packet(_))
        ));
        assert_eq!(transport.active_cid(), None);

        assert!(matches!(
            transport.recv_packet(Some(0)),
            Ok(RecvOutcome::Packet(_))
        ));
        assert_eq!(transport.active_cid(), None);

        assert!(matches!(
            transport.recv_packet(Some(0)),
            Ok(RecvOutcome::Packet(_))
        ));
        assert_eq!(transport.active_cid(), None);

        assert!(matches!(
            transport.recv_packet(Some(0)),
            Ok(RecvOutcome::Packet(_))
        ));
        assert_eq!(transport.active_cid(), Some(cid1));

        assert!(matches!(
            transport.recv_packet(Some(0)),
            Ok(RecvOutcome::Packet(_))
        ));
        assert_eq!(transport.active_cid(), Some(cid1));

        assert!(matches!(
            transport.recv_packet(Some(0)),
            Ok(RecvOutcome::Packet(_))
        ));
        assert_eq!(transport.active_cid(), Some(cid1));

        assert!(matches!(
            transport.recv_packet(Some(0)),
            Ok(RecvOutcome::Packet(_))
        ));
        assert_eq!(transport.active_cid(), Some(cid2));
    }

    #[test]
    fn set_active_cid_rejects_broadcast_and_zero() {
        let mut transport = KeepaliveTransport::new(MockTransport::default());
        assert!(!transport.set_active_cid(BROADCAST_CID));
        assert!(!transport.set_active_cid(ZERO_CID));
        assert_eq!(transport.active_cid(), None);

        let cid = [0x00, 0x00, 0x00, 0x01];
        assert!(transport.set_active_cid(cid));
        assert_eq!(transport.active_cid(), Some(cid));

        // Rejecting invalid CID leaves existing valid CID untouched
        assert!(!transport.set_active_cid(BROADCAST_CID));
        assert_eq!(transport.active_cid(), Some(cid));
    }

    #[test]
    fn emit_keepalive_is_safe_noop_without_active_cid() {
        let mut transport = KeepaliveTransport::with_observer(
            MockTransport::default(),
            RecordingObserver::new(),
        );
        assert_eq!(transport.emit_keepalive(KeepaliveStatus::Processing), Ok(()));
        assert_eq!(
            transport.emit_keepalive_if_due(KeepaliveStatus::UpNeeded, 500),
            Ok(false)
        );
        assert!(transport.inner_mut().pop_outgoing().is_none());
        assert_eq!(transport.stats(), KeepaliveStats::default());
        assert_eq!(transport.observer().len, 0);
        // Rate limiter must remain untouched when skipped for missing CID
        assert_eq!(transport.rate_limiter().last_sent_ms(), None);
    }

    #[test]
    fn observes_opensk_keepalive_frames_and_counts_stats() {
        let cid = [0xDE, 0xAD, 0xBE, 0xEF];
        let mut transport = KeepaliveTransport::with_observer(
            MockTransport::default(),
            RecordingObserver::new(),
        );

        // Non-keepalive CBOR response is passed through untouched and not counted.
        let cbor_resp = make_init_packet(cid, 0x90);
        transport.send_packet(&cbor_resp).unwrap();
        assert_eq!(transport.inner_mut().pop_outgoing(), Some(cbor_resp));
        assert_eq!(transport.stats().total_count(), 0);

        // OpenSK emits PROCESSING, UPNEEDED, UPNEEDED, and a vendor keepalive.
        let p1 = build_keepalive_packet(cid, STATUS_PROCESSING);
        let p2 = build_keepalive_packet(cid, STATUS_UPNEEDED);
        let p3 = build_keepalive_packet(cid, STATUS_UPNEEDED);
        let p4 = build_keepalive_packet(cid, 0x99);
        // Invalid status byte (0x03) and broadcast keepalive must not be counted.
        let bad_status = build_keepalive_packet(cid, 0x03);
        let bad_cid = build_keepalive_packet(BROADCAST_CID, STATUS_PROCESSING);

        for pkt in [&p1, &p2, &p3, &p4, &bad_status, &bad_cid] {
            transport.send_packet(pkt).unwrap();
        }

        let stats = transport.stats();
        assert_eq!(stats.processing_count, 1);
        assert_eq!(stats.up_needed_count, 2);
        assert_eq!(stats.vendor_count, 1);
        assert_eq!(stats.total_count(), 4);
        assert_eq!(stats.last_cid, Some(cid));
        assert_eq!(stats.last_status, Some(KeepaliveStatus::Vendor(0x99)));

        let events = transport.observer().slice();
        assert_eq!(events.len(), 4);
        assert_eq!(
            events[0],
            Some(KeepaliveEvent {
                cid,
                status: KeepaliveStatus::Processing,
                counter: 1,
            })
        );
        assert_eq!(
            events[1],
            Some(KeepaliveEvent {
                cid,
                status: KeepaliveStatus::UpNeeded,
                counter: 2,
            })
        );
        assert_eq!(
            events[2],
            Some(KeepaliveEvent {
                cid,
                status: KeepaliveStatus::UpNeeded,
                counter: 3,
            })
        );
        assert_eq!(
            events[3],
            Some(KeepaliveEvent {
                cid,
                status: KeepaliveStatus::Vendor(0x99),
                counter: 4,
            })
        );
    }

    #[test]
    fn explicit_emit_and_rate_limiting() {
        let cid = [0x01, 0x02, 0x03, 0x04];
        let mut mock = MockTransport::default();
        mock.push_incoming(make_init_packet(cid, 0x90));

        let mut transport = KeepaliveTransport::with_observer_and_policy(
            mock,
            RecordingObserver::new(),
            KeepalivePolicy::default(), // 100 ms
        );
        assert_eq!(transport.policy().min_interval_ms, 100);
        transport.recv_packet(Some(0)).unwrap();
        assert_eq!(transport.active_cid(), Some(cid));

        // First emit at t=1000 succeeds.
        assert_eq!(
            transport.emit_keepalive_if_due(KeepaliveStatus::Processing, 1000),
            Ok(true)
        );
        // Within 100 ms window (t=1050, t=1099): rate-limited.
        assert_eq!(
            transport.emit_keepalive_if_due(KeepaliveStatus::UpNeeded, 1050),
            Ok(false)
        );
        assert_eq!(
            transport.emit_keepalive_if_due(KeepaliveStatus::UpNeeded, 1099),
            Ok(false)
        );
        // At exact 100 ms boundary (t=1100): allowed.
        assert_eq!(
            transport.emit_keepalive_if_due(KeepaliveStatus::UpNeeded, 1100),
            Ok(true)
        );
        // Rejects out-of-range Vendor status without sending or updating limiter.
        assert_eq!(
            transport.emit_keepalive_if_due(KeepaliveStatus::Vendor(0x10), 1500),
            Err(TransportError::Internal)
        );
        assert_eq!(transport.rate_limiter().last_sent_ms(), Some(1100));

        // Verify exact packets transmitted on wire.
        let pkt1 = transport.inner_mut().pop_outgoing().unwrap();
        let pkt2 = transport.inner_mut().pop_outgoing().unwrap();
        assert!(transport.inner_mut().pop_outgoing().is_none());
        assert_eq!(parse_keepalive_packet(&pkt1), Some((cid, STATUS_PROCESSING)));
        assert_eq!(parse_keepalive_packet(&pkt2), Some((cid, STATUS_UPNEEDED)));
        assert_eq!(transport.stats().processing_count, 1);
        assert_eq!(transport.stats().up_needed_count, 1);
        assert_eq!(transport.observer().len, 2);
    }

    #[test]
    fn failed_send_does_not_record_stats_or_consume_rate_limit() {
        let mut transport = KeepaliveTransport::with_observer(
            FailingTransport { fail_send: true },
            RecordingObserver::new(),
        );
        transport.set_active_cid([0x42, 0x42, 0x42, 0x42]);

        assert_eq!(
            transport.emit_keepalive_if_due(KeepaliveStatus::Processing, 500),
            Err(TransportError::Disconnected)
        );
        assert_eq!(transport.stats().total_count(), 0);
        assert_eq!(transport.observer().len, 0);
        assert_eq!(transport.rate_limiter().last_sent_ms(), None);

        // Once transport recovers, immediate retry at the same timestamp succeeds.
        transport.inner_mut().fail_send = false;
        assert_eq!(
            transport.emit_keepalive_if_due(KeepaliveStatus::Processing, 500),
            Ok(true)
        );
        assert_eq!(transport.stats().processing_count, 1);
        assert_eq!(transport.rate_limiter().last_sent_ms(), Some(500));
    }

    #[test]
    fn standalone_rate_limiter_behavior() {
        let mut rl = KeepaliveRateLimiter::default();
        assert_eq!(rl.policy().min_interval_ms, DEFAULT_MIN_INTERVAL_MS);
        assert!(rl.should_send(0));
        assert!(rl.allow(0));
        assert!(!rl.allow(50));
        assert!(!rl.allow(99));
        assert!(rl.allow(100));
        rl.reset();
        assert!(rl.allow(100));

        // Zero-interval policy always allows.
        rl.set_policy(KeepalivePolicy::new(0));
        assert!(rl.allow(100));
        assert!(rl.allow(100));
    }

    #[test]
    fn noop_observer_is_zero_sized() {
        assert_eq!(size_of::<NoopObserver>(), 0);
        let mut transport = KeepaliveTransport::new(MockTransport::default());
        let cid = [0x10, 0x20, 0x30, 0x40];
        transport.set_active_cid(cid);
        transport.emit_keepalive(KeepaliveStatus::UpNeeded).unwrap();
        assert_eq!(transport.stats().up_needed_count, 1);
    }
}
