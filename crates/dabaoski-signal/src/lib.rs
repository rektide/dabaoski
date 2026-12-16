//! Zero-cost-when-disabled `#![no_std]` USB CDC-ACM serial signalling,
//! tiered telemetry, captouch tuning, and runtime configuration protocol for
//! `Dabaoski`.
//!
//! ## Compile-Time Level Ceilings
//!
//! Telemetry visibility is bounded at compile time by [`MAX_LEVEL`]:
//! - *(none)* -> [`SignalLevel::Off`]
//! - `level-status` -> [`SignalLevel::Status`] (virtual-LED events & faults)
//! - `level-telemetry` -> [`SignalLevel::Telemetry`] (snapshots, ping/pong, command acks)
//! - `level-tuning` -> [`SignalLevel::Tuning`] (live captouch calibration & raw samples)
//!
//! Use [`level_compiled`] to let the compiler dead-code-eliminate higher tiers
//! completely on resource-constrained targets.
//!
//! ## Compile-Time Wire Encodings
//!
//! Three wire formats are supported behind independent Cargo features:
//! - `wire-jsonl` — compact zero-alloc JSONL outbound, text commands inbound
//! - `wire-kv` — symmetric bidirectional `verb [name] key=val` text protocol
//! - `wire-postcard` — compact binary `postcard` + COBS (`0x00`-delimited) framing

#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod prefs;
pub mod wire;

pub use prefs::{
    DEFAULT_CAPTOUCH_DEBOUNCE_TICKS, DEFAULT_CAPTOUCH_THRESHOLD, DevicePrefs,
    MAX_CAPTOUCH_DEBOUNCE_TICKS, MAX_CAPTOUCH_THRESHOLD, MIN_CAPTOUCH_DEBOUNCE_TICKS,
    MIN_CAPTOUCH_THRESHOLD, PREFS_FLAG_LED_DIM, PREFS_MAGIC, PREFS_RECORD_LEN, PREFS_SLOT_A,
    PREFS_SLOT_B, PREFS_VERSION, PrefKey, PrefsAbState, crc32_ieee, decode_prefs_record,
    encode_prefs_record, load_ab_prefs, next_write_slot,
};

/// Telemetry & signalling verbosity tier.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum SignalLevel {
    /// All unsolicited serial signalling disabled.
    Off = 0,
    /// Virtual-LED status transitions & hardware faults only.
    Status = 1,
    /// Operational non-PII telemetry (snapshots, command acks, pong).
    Telemetry = 2,
    /// Live captouch calibration and raw sample stream for hardware tuning.
    Tuning = 3,
}

impl SignalLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Status => "status",
            Self::Telemetry => "telemetry",
            Self::Tuning => "tuning",
        }
    }

    pub fn from_str_name(s: &str) -> Option<Self> {
        if s.eq_ignore_ascii_case("off") || s == "0" {
            Some(Self::Off)
        } else if s.eq_ignore_ascii_case("status") || s == "1" {
            Some(Self::Status)
        } else if s.eq_ignore_ascii_case("telemetry") || s == "2" {
            Some(Self::Telemetry)
        } else if s.eq_ignore_ascii_case("tuning") || s == "3" {
            Some(Self::Tuning)
        } else {
            None
        }
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Off),
            1 => Some(Self::Status),
            2 => Some(Self::Telemetry),
            3 => Some(Self::Tuning),
            _ => None,
        }
    }
}

/// Highest [`SignalLevel`] compiled into this build.
#[cfg(feature = "level-tuning")]
pub const MAX_LEVEL: SignalLevel = SignalLevel::Tuning;

/// Highest [`SignalLevel`] compiled into this build.
#[cfg(all(feature = "level-telemetry", not(feature = "level-tuning")))]
pub const MAX_LEVEL: SignalLevel = SignalLevel::Telemetry;

/// Highest [`SignalLevel`] compiled into this build.
#[cfg(all(feature = "level-status", not(feature = "level-telemetry")))]
pub const MAX_LEVEL: SignalLevel = SignalLevel::Status;

/// Highest [`SignalLevel`] compiled into this build.
#[cfg(not(feature = "level-status"))]
pub const MAX_LEVEL: SignalLevel = SignalLevel::Off;

/// Compile-time check for whether `level` is within [`MAX_LEVEL`].
#[inline(always)]
pub const fn level_compiled(level: SignalLevel) -> bool {
    (level as u8) <= (MAX_LEVEL as u8)
}

/// Minimum allowed blink half-period (ms), matching the 20 ms presence tick.
pub const MIN_BLINK_MS: u16 = 20;

/// Maximum allowed blink half-period (ms).
pub const MAX_BLINK_MS: u16 = 5000;

/// Configurable LED / virtual-LED / HID-LED blink pattern.
///
/// - `count == 0`: blink continuously while the state (e.g. UP prompt) is active.
/// - `count > 0`: blink `count` cycles, each with independent `on_ms` and `off_ms`
///   durations.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BlinkConfig {
    pub count: u8,
    pub on_ms: u16,
    pub off_ms: u16,
}

impl BlinkConfig {
    /// Default continuous blink pattern for an active user-presence prompt.
    pub const DEFAULT_UP_PROMPT: Self = Self {
        count: 0,
        on_ms: 200,
        off_ms: 300,
    };

    /// Default bounded blink pattern for `CTAPHID_WINK`
    /// (`10` cycles × (`1200` ms on + `750` ms off) = `19.5` s).
    pub const DEFAULT_WINK: Self = Self {
        count: 10,
        on_ms: 1200,
        off_ms: 750,
    };

    /// Clamp `on_ms` and `off_ms` into `MIN_BLINK_MS..=MAX_BLINK_MS`.
    pub const fn validated(self) -> Self {
        Self {
            count: self.count,
            on_ms: clamp_u16(self.on_ms, MIN_BLINK_MS, MAX_BLINK_MS),
            off_ms: clamp_u16(self.off_ms, MIN_BLINK_MS, MAX_BLINK_MS),
        }
    }

    /// Returns `true` when `on_ms` and `off_ms` are already within valid bounds.
    pub const fn is_valid(self) -> bool {
        self.on_ms >= MIN_BLINK_MS
            && self.on_ms <= MAX_BLINK_MS
            && self.off_ms >= MIN_BLINK_MS
            && self.off_ms <= MAX_BLINK_MS
    }

    /// Returns `true` when `count == 0` (continuous blinking while active).
    pub const fn is_continuous(self) -> bool {
        self.count == 0
    }
}

impl Default for BlinkConfig {
    fn default() -> Self {
        Self::DEFAULT_UP_PROMPT
    }
}

const fn clamp_u16(v: u16, min: u16, max: u16) -> u16 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// Runtime signalling configuration owned by the presence service.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RuntimeSignalConfig {
    level: SignalLevel,
    blink: BlinkConfig,
}

impl RuntimeSignalConfig {
    /// Create a runtime config initialized to `SignalLevel::Status.min(MAX_LEVEL)`
    /// and [`BlinkConfig::DEFAULT_UP_PROMPT`].
    ///
    /// Starting at `Status` (rather than `MAX_LEVEL`) ensures boot-time status
    /// and virtual-LED transitions emit cleanly without flooding the serial port
    /// with idle `CapSample` frames until the host explicitly enables `level tuning`.
    pub const fn new() -> Self {
        Self {
            level: clamp_level(SignalLevel::Status),
            blink: BlinkConfig::DEFAULT_UP_PROMPT,
        }
    }

    /// Create a runtime config with an initial `level` clamped to [`MAX_LEVEL`].
    pub const fn with_level(level: SignalLevel) -> Self {
        Self {
            level: clamp_level(level),
            blink: BlinkConfig::DEFAULT_UP_PROMPT,
        }
    }

    /// Current effective runtime level (always `<= MAX_LEVEL`).
    pub const fn level(&self) -> SignalLevel {
        self.level
    }

    /// Set the runtime level, clamping to [`MAX_LEVEL`], and return the
    /// effective level.
    pub fn set_level(&mut self, requested: SignalLevel) -> SignalLevel {
        self.level = clamp_level(requested);
        self.level
    }

    /// Attempt to set the runtime level, returning `Err(CmdError::LevelNotCompiled)`
    /// without changing the current level if `requested > MAX_LEVEL`.
    pub fn try_set_level(&mut self, requested: SignalLevel) -> Result<SignalLevel, CmdError> {
        if !level_compiled(requested) {
            return Err(CmdError::LevelNotCompiled);
        }
        self.level = requested;
        Ok(self.level)
    }

    /// Returns `true` if `required` is compiled in, non-`Off`, and active at
    /// the current runtime level.
    #[inline(always)]
    pub const fn allows(&self, required: SignalLevel) -> bool {
        level_compiled(required)
            && (required as u8) > (SignalLevel::Off as u8)
            && (required as u8) <= (self.level as u8)
    }

    /// Current validated blink configuration.
    pub const fn blink(&self) -> BlinkConfig {
        self.blink
    }

    /// Update blink configuration (clamping `on_ms`/`off_ms` into valid bounds)
    /// and return the stored configuration.
    pub fn set_blink(&mut self, cfg: BlinkConfig) -> BlinkConfig {
        self.blink = cfg.validated();
        self.blink
    }
}

impl Default for RuntimeSignalConfig {
    fn default() -> Self {
        Self::new()
    }
}

const fn clamp_level(requested: SignalLevel) -> SignalLevel {
    if (requested as u8) > (MAX_LEVEL as u8) {
        MAX_LEVEL
    } else {
        requested
    }
}

/// Active physical user-presence backend compiled into `dabaoski-presence-svc`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum PresenceMode {
    Bare = 0,
    Bio = 1,
    Gpio = 2,
    DevAuto = 3,
    Pending = 4,
}

impl PresenceMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bare => "bare",
            Self::Bio => "bio",
            Self::Gpio => "gpio",
            Self::DevAuto => "dev_auto",
            Self::Pending => "pending",
        }
    }

    pub fn from_str_name(s: &str) -> Option<Self> {
        match s {
            "bare" | "bare-presence" => Some(Self::Bare),
            "bio" | "bio-presence" => Some(Self::Bio),
            "gpio" | "gpio-presence" => Some(Self::Gpio),
            "dev_auto" | "dev-auto" | "dev-auto-presence" => Some(Self::DevAuto),
            "pending" | "pending-fallback" => Some(Self::Pending),
            _ => None,
        }
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Bare),
            1 => Some(Self::Bio),
            2 => Some(Self::Gpio),
            3 => Some(Self::DevAuto),
            4 => Some(Self::Pending),
            _ => None,
        }
    }
}

/// Non-PII hardware/service fault codes reported at [`SignalLevel::Status`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum FaultCode {
    CaptouchInitFailed = 0,
    Ws2812InitFailed = 1,
    TrngFault = 2,
    StorageError = 3,
}

impl FaultCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CaptouchInitFailed => "captouch_init_failed",
            Self::Ws2812InitFailed => "ws2812_init_failed",
            Self::TrngFault => "trng_fault",
            Self::StorageError => "storage_error",
        }
    }

    pub fn from_str_name(s: &str) -> Option<Self> {
        match s {
            "captouch_init_failed" => Some(Self::CaptouchInitFailed),
            "ws2812_init_failed" => Some(Self::Ws2812InitFailed),
            "trng_fault" => Some(Self::TrngFault),
            "storage_error" => Some(Self::StorageError),
            _ => None,
        }
    }
}

/// Host command kinds acknowledged via [`SignalEvent::Ack`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum AckKind {
    SetLevel = 0,
    SetBlink = 1,
    Reboot = 2,
    Wink = 3,
    SavePrefs = 4,
    ResetPrefs = 5,
}

impl AckKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SetLevel => "set_level",
            Self::SetBlink => "set_blink",
            Self::Reboot => "reboot",
            Self::Wink => "wink",
            Self::SavePrefs => "save_prefs",
            Self::ResetPrefs => "reset_prefs",
        }
    }

    pub fn from_str_name(s: &str) -> Option<Self> {
        match s {
            "set_level" => Some(Self::SetLevel),
            "set_blink" => Some(Self::SetBlink),
            "reboot" => Some(Self::Reboot),
            "wink" => Some(Self::Wink),
            "save_prefs" => Some(Self::SavePrefs),
            "reset_prefs" => Some(Self::ResetPrefs),
            _ => None,
        }
    }
}

/// Error codes returned in [`SignalEvent::Err`] or text command parsing.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum CmdError {
    UnknownCmd = 0,
    InvalidArgs = 1,
    LevelNotCompiled = 2,
    RebootDisabled = 3,
    DecodeError = 4,
    Unavailable = 5,
}

impl CmdError {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnknownCmd => "unknown_cmd",
            Self::InvalidArgs => "invalid_args",
            Self::LevelNotCompiled => "level_not_compiled",
            Self::RebootDisabled => "reboot_disabled",
            Self::DecodeError => "decode_error",
            Self::Unavailable => "unavailable",
        }
    }

    pub fn from_str_name(s: &str) -> Option<Self> {
        match s {
            "unknown_cmd" => Some(Self::UnknownCmd),
            "invalid_args" => Some(Self::InvalidArgs),
            "level_not_compiled" => Some(Self::LevelNotCompiled),
            "reboot_disabled" => Some(Self::RebootDisabled),
            "decode_error" => Some(Self::DecodeError),
            "unavailable" => Some(Self::Unavailable),
            _ => None,
        }
    }
}

/// Zero-PII outbound device event emitted over USB CDC-ACM serial.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SignalEvent {
    // --- Level::Status ---
    BootReady {
        mode: PresenceMode,
    },
    UpPrompt,
    UpConfirmed,
    UpDeclined,
    UpCancelled,
    Wink {
        active: bool,
    },
    Fault {
        code: FaultCode,
    },

    // --- Level::Telemetry ---
    StatusSnapshot {
        mode: PresenceMode,
        level: SignalLevel,
        max_level: SignalLevel,
        blink: BlinkConfig,
        up_checks: u32,
        up_confirms: u32,
        uptime_ms: u32,
    },
    LevelInfo {
        level: SignalLevel,
        max_level: SignalLevel,
    },
    BlinkInfo {
        blink: BlinkConfig,
    },
    Ack {
        cmd: AckKind,
    },
    Err {
        code: CmdError,
    },
    Pong {
        uptime_ms: u32,
    },

    // --- Level::Tuning ---
    CapCalibrated {
        pin: u8,
        baseline: u32,
        threshold: u32,
    },
    CapSample {
        pin: u8,
        raw: u32,
        baseline: u32,
        delta: u32,
        threshold: u32,
        touched: bool,
    },

    // --- Device Preferences (appended to preserve Postcard discriminants 0..=14) ---
    PrefsSnapshot {
        prefs: DevicePrefs,
        persisted: bool,
        seq: u32,
    },
}

impl SignalEvent {
    /// Minimum [`SignalLevel`] tier to which this event belongs.
    pub const fn level(&self) -> SignalLevel {
        match self {
            Self::BootReady { .. }
            | Self::UpPrompt
            | Self::UpConfirmed
            | Self::UpDeclined
            | Self::UpCancelled
            | Self::Wink { .. }
            | Self::Fault { .. } => SignalLevel::Status,

            Self::StatusSnapshot { .. }
            | Self::LevelInfo { .. }
            | Self::BlinkInfo { .. }
            | Self::Ack { .. }
            | Self::Err { .. }
            | Self::Pong { .. }
            | Self::PrefsSnapshot { .. } => SignalLevel::Telemetry,

            Self::CapCalibrated { .. } | Self::CapSample { .. } => SignalLevel::Tuning,
        }
    }
}

/// Inbound host control command received over USB CDC-ACM serial.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum HostCmd {
    Ping,
    GetStatus,
    GetLevel,
    SetLevel(SignalLevel),
    GetBlink,
    SetBlink(BlinkConfig),
    SampleCap,
    Reboot,
    Wink,
    // --- Device Preferences (appended to preserve Postcard discriminants 0..=8) ---
    GetPrefs,
    SetPref { key: PrefKey, value: u32 },
    SavePrefs,
    ResetPrefs,
}

/// Wire format selector (useful for host tools and multi-codec tests).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum WireFormat {
    Jsonl,
    Kv,
    Postcard,
}

/// Wire encoding / decoding failure.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WireError {
    BufferTooSmall,
    InvalidFormat,
    MissingField,
    InvalidValue,
    UnknownEvent,
    UnknownCmd,
    CobsError,
    PostcardError,
}

impl WireError {
    /// Map a wire decoding error into the device-side [`CmdError`] reply code.
    pub const fn to_cmd_error(self) -> CmdError {
        match self {
            Self::UnknownCmd => CmdError::UnknownCmd,
            Self::InvalidValue | Self::MissingField => CmdError::InvalidArgs,
            Self::BufferTooSmall
            | Self::InvalidFormat
            | Self::UnknownEvent
            | Self::CobsError
            | Self::PostcardError => CmdError::DecodeError,
        }
    }
}

/// Sink abstraction for emitting device events.
pub trait SignalSink {
    fn emit(&mut self, uptime_ms: u32, event: &SignalEvent);
}

/// Zero-sized no-op sink compiled away completely when signalling is disabled.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct NoopSink;

impl SignalSink for NoopSink {
    #[inline(always)]
    fn emit(&mut self, _uptime_ms: u32, _event: &SignalEvent) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blink_config_validation_and_defaults() {
        assert!(BlinkConfig::DEFAULT_UP_PROMPT.is_continuous());
        assert!(BlinkConfig::DEFAULT_UP_PROMPT.is_valid());
        assert!(!BlinkConfig::DEFAULT_WINK.is_continuous());
        assert!(BlinkConfig::DEFAULT_WINK.is_valid());
        assert_eq!(
            BlinkConfig::DEFAULT_WINK,
            BlinkConfig {
                count: 10,
                on_ms: 1200,
                off_ms: 750,
            }
        );

        let too_low = BlinkConfig {
            count: 2,
            on_ms: 0,
            off_ms: 19,
        };
        assert!(!too_low.is_valid());
        assert_eq!(
            too_low.validated(),
            BlinkConfig {
                count: 2,
                on_ms: MIN_BLINK_MS,
                off_ms: MIN_BLINK_MS,
            }
        );

        let too_high = BlinkConfig {
            count: 5,
            on_ms: 9999,
            off_ms: 5001,
        };
        assert!(!too_high.is_valid());
        assert_eq!(
            too_high.validated(),
            BlinkConfig {
                count: 5,
                on_ms: MAX_BLINK_MS,
                off_ms: MAX_BLINK_MS,
            }
        );
    }

    #[test]
    fn runtime_config_level_clamping_and_filtering() {
        let mut cfg = RuntimeSignalConfig::new();
        // Default boot level is Status clamped to MAX_LEVEL (never floods Tuning samples on boot).
        let expected_boot = if level_compiled(SignalLevel::Status) {
            SignalLevel::Status
        } else {
            SignalLevel::Off
        };
        assert_eq!(cfg.level(), expected_boot);
        assert!(!cfg.allows(SignalLevel::Tuning));

        // Clamping via set_level always obeys MAX_LEVEL.
        assert_eq!(cfg.set_level(SignalLevel::Tuning), MAX_LEVEL);
        if level_compiled(SignalLevel::Tuning) {
            assert!(cfg.allows(SignalLevel::Tuning));
        }
        assert_eq!(cfg.set_level(SignalLevel::Off), SignalLevel::Off);
        assert!(!cfg.allows(SignalLevel::Status));
        assert!(!cfg.allows(SignalLevel::Off));

        if level_compiled(SignalLevel::Status) {
            assert_eq!(cfg.try_set_level(SignalLevel::Status), Ok(SignalLevel::Status));
            assert!(cfg.allows(SignalLevel::Status));
            assert!(!cfg.allows(SignalLevel::Telemetry));
            assert!(!cfg.allows(SignalLevel::Tuning));
        } else {
            assert_eq!(
                cfg.try_set_level(SignalLevel::Status),
                Err(CmdError::LevelNotCompiled)
            );
        }

        if level_compiled(SignalLevel::Tuning) {
            assert_eq!(cfg.try_set_level(SignalLevel::Tuning), Ok(SignalLevel::Tuning));
            assert!(cfg.allows(SignalLevel::Status));
            assert!(cfg.allows(SignalLevel::Telemetry));
            assert!(cfg.allows(SignalLevel::Tuning));
        }

        let blink = cfg.set_blink(BlinkConfig {
            count: 3,
            on_ms: 5,
            off_ms: 8000,
        });
        assert_eq!(
            blink,
            BlinkConfig {
                count: 3,
                on_ms: MIN_BLINK_MS,
                off_ms: MAX_BLINK_MS,
            }
        );
        assert_eq!(cfg.blink(), blink);
    }

    #[test]
    fn noop_sink_is_zero_sized() {
        assert_eq!(core::mem::size_of::<NoopSink>(), 0);
        let mut sink = NoopSink;
        sink.emit(1234, &SignalEvent::UpPrompt);
    }

    #[test]
    fn signal_level_and_enum_roundtrips() {
        for lvl in [
            SignalLevel::Off,
            SignalLevel::Status,
            SignalLevel::Telemetry,
            SignalLevel::Tuning,
        ] {
            assert_eq!(SignalLevel::from_str_name(lvl.as_str()), Some(lvl));
            assert_eq!(SignalLevel::from_u8(lvl as u8), Some(lvl));
        }
        assert_eq!(SignalLevel::from_str_name("TUNING"), Some(SignalLevel::Tuning));
        assert_eq!(SignalLevel::from_str_name("2"), Some(SignalLevel::Telemetry));
        assert_eq!(SignalLevel::from_str_name("bogus"), None);

        for mode in [
            PresenceMode::Bare,
            PresenceMode::Bio,
            PresenceMode::Gpio,
            PresenceMode::DevAuto,
            PresenceMode::Pending,
        ] {
            assert_eq!(PresenceMode::from_str_name(mode.as_str()), Some(mode));
            assert_eq!(PresenceMode::from_u8(mode as u8), Some(mode));
        }
    }
}
