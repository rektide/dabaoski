//! Power-cut-safe, `#![no_std]` 32-byte A/B double-buffered Device Preference
//! Store (`slots 124/125`) for `Dabaoski` on Baochip Dabao.
//!
//! ## RRAM Slot Allocation
//!
//! Dabao exposes 32-byte RRAM application slots via `keystore::Keystore`:
//! - `0..123`: Stock Dabao BIO loader reservations (`APP_BIO_*`)
//! - **`124..126` (`PREFS_SLOT_A = 124`, `PREFS_SLOT_B = 125`)**: A/B double-buffered
//!   `DevicePrefs` records (64 bytes total).
//! - `126..128`: Unused guard slots before the 4 KiB-aligned `dabaoski-store` start.
//! - `128..1536`: Stock 44 KiB FIDO2 `dabaoski-store` partition (or `1536..9728` under
//!   `keysize-256k`).
//! - `9728..17920`: Second 256 KiB extended bank (`dabaoski-piv`).
//!
//! Placing `DevicePrefs` in slots `124/125` guarantees preferences survive FIDO2
//! `Reset` and work identically on both stock `44 KiB` `xous.uf2` and opt-in
//! `--keysize` `256 KiB` firmware without colliding with BIO, FIDO2, or PIV.
//!
//! ## Fixed 32-Byte Little-Endian Record Layout
//!
//! | Offset | Len | Field | Notes |
//! |--------|-----|-------|-------|
//! | `0..4` | 4 | `magic` | `b"BPRF"` |
//! | `4` | 1 | `version` | `1` |
//! | `5` | 1 | `captouch_debounce_ticks` | clamped `1..=25` (20..=500 ms @ 20 ms/tick) |
//! | `6..8` | 2 | `captouch_threshold` | `u16` LE, clamped `2..=200` (never `0` or `1`) |
//! | `8` | 1 | `blink_count` | `u8` (`0` = continuous while active) |
//! | `9` | 1 | `boot_signal_level` | `SignalLevel as u8` (`0..=3`) |
//! | `10..12` | 2 | `blink_on_ms` | `u16` LE, clamped `20..=5000` |
//! | `12..14` | 2 | `blink_off_ms` | `u16` LE, clamped `20..=5000` |
//! | `14` | 1 | `flags` | `bit 0 = led_dim` |
//! | `15` | 1 | `reserved` | `0` |
//! | `16..20` | 4 | `seq` | `u32` LE, starts at `1`, monotonic per save |
//! | `20..28` | 8 | `reserved2` | `[0; 8]`, reserved for future prefs |
//! | `28..32` | 4 | `crc32` | `u32` LE, IEEE 802.3 CRC-32 over `[0..28]` |

use crate::{BlinkConfig, CmdError, MAX_BLINK_MS, MIN_BLINK_MS, SignalLevel};

/// First A/B RRAM application slot index for `DevicePrefs`.
pub const PREFS_SLOT_A: usize = 124;

/// Second A/B RRAM application slot index for `DevicePrefs`.
pub const PREFS_SLOT_B: usize = 125;

/// Fixed serialized size of one RRAM preference record (1 Dabao `keystore` slot).
pub const PREFS_RECORD_LEN: usize = 32;

/// 4-byte ASCII magic header (`b"BPRF"`); fixed for existing on-device preferences.
pub const PREFS_MAGIC: [u8; 4] = *b"BPRF";

/// Current on-RRAM record format version.
pub const PREFS_VERSION: u8 = 1;

/// Flags bit 0: low-brightness WS2812 RGB LED scaling (`led_dim`).
pub const PREFS_FLAG_LED_DIM: u8 = 1 << 0;

/// Minimum safe capacitive-touch threshold delta above baseline.
///
/// Hard security floor: `0` or `1` is NEVER permitted so noise cannot spoof
/// physical user presence (UP).
pub const MIN_CAPTOUCH_THRESHOLD: u16 = 2;

/// Maximum capacitive-touch threshold delta above baseline.
pub const MAX_CAPTOUCH_THRESHOLD: u16 = 200;

/// Default capacitive-touch threshold delta above baseline.
pub const DEFAULT_CAPTOUCH_THRESHOLD: u16 = 5;

/// Minimum safe debounce duration in 20 ms ticks (1 tick = 20 ms).
pub const MIN_CAPTOUCH_DEBOUNCE_TICKS: u8 = 1;

/// Maximum debounce duration in 20 ms ticks (25 ticks = 500 ms).
pub const MAX_CAPTOUCH_DEBOUNCE_TICKS: u8 = 25;

/// Default debounce duration in 20 ms ticks (3 ticks = 60 ms).
pub const DEFAULT_CAPTOUCH_DEBOUNCE_TICKS: u8 = 3;

/// Generic preference key identifier for [`crate::HostCmd::SetPref`].
///
/// Discriminants are frozen for Postcard wire compatibility; append new keys
/// only at the end.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum PrefKey {
    /// Capacitive-touch delta threshold (`2..=200`, default `5`).
    CaptouchThreshold = 0,
    /// Consecutive 20 ms ticks to confirm touch (`1..=25`, default `3` = 60 ms).
    CaptouchDebounceTicks = 1,
    /// Blink cycle count (`0` = continuous while active, `0..=255`).
    BlinkCount = 2,
    /// LED ON duration per blink cycle in ms (`20..=5000`, default `200`).
    BlinkOnMs = 3,
    /// LED OFF duration per blink cycle in ms (`20..=5000`, default `300`).
    BlinkOffMs = 4,
    /// Telemetry verbosity tier applied at boot (`0=off..=3=tuning`, default `1=status`).
    BootSignalLevel = 5,
    /// Dim WS2812 RGB LED brightness (`0=false`, `1=true`, default `false`).
    LedDim = 6,
}

impl PrefKey {
    /// Canonical lowercase ASCII wire / CLI name for this preference key.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CaptouchThreshold => "cap_threshold",
            Self::CaptouchDebounceTicks => "cap_debounce",
            Self::BlinkCount => "blink_count",
            Self::BlinkOnMs => "blink_on_ms",
            Self::BlinkOffMs => "blink_off_ms",
            Self::BootSignalLevel => "boot_level",
            Self::LedDim => "led_dim",
        }
    }

    /// Parse a canonical key name (or common alias) case-insensitively.
    pub fn from_str_name(s: &str) -> Option<Self> {
        if s.eq_ignore_ascii_case("cap_threshold")
            || s.eq_ignore_ascii_case("captouch_threshold")
            || s.eq_ignore_ascii_case("threshold")
            || s.eq_ignore_ascii_case("thr")
        {
            Some(Self::CaptouchThreshold)
        } else if s.eq_ignore_ascii_case("cap_debounce")
            || s.eq_ignore_ascii_case("captouch_debounce_ticks")
            || s.eq_ignore_ascii_case("captouch_debounce")
            || s.eq_ignore_ascii_case("debounce")
        {
            Some(Self::CaptouchDebounceTicks)
        } else if s.eq_ignore_ascii_case("blink_count") {
            Some(Self::BlinkCount)
        } else if s.eq_ignore_ascii_case("blink_on_ms") {
            Some(Self::BlinkOnMs)
        } else if s.eq_ignore_ascii_case("blink_off_ms") {
            Some(Self::BlinkOffMs)
        } else if s.eq_ignore_ascii_case("boot_level")
            || s.eq_ignore_ascii_case("boot_signal_level")
        {
            Some(Self::BootSignalLevel)
        } else if s.eq_ignore_ascii_case("led_dim") || s.eq_ignore_ascii_case("dim") {
            Some(Self::LedDim)
        } else {
            None
        }
    }

    /// Convert from raw discriminant (`0..=6`).
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::CaptouchThreshold),
            1 => Some(Self::CaptouchDebounceTicks),
            2 => Some(Self::BlinkCount),
            3 => Some(Self::BlinkOnMs),
            4 => Some(Self::BlinkOffMs),
            5 => Some(Self::BootSignalLevel),
            6 => Some(Self::LedDim),
            _ => None,
        }
    }

    /// Parse a human-friendly ASCII value string into the `u32` payload expected
    /// by [`crate::HostCmd::SetPref`].
    ///
    /// - Numeric keys accept unsigned base-10 integers (clamping happens on the device).
    /// - `BootSignalLevel` accepts `"off"|"status"|"telemetry"|"tuning"` or `"0".."3"`.
    /// - `LedDim` accepts `"true"|"false"|"1"|"0"|"on"|"off"`.
    pub fn parse_value(self, raw: &str) -> Option<u32> {
        match self {
            Self::CaptouchThreshold
            | Self::CaptouchDebounceTicks
            | Self::BlinkCount
            | Self::BlinkOnMs
            | Self::BlinkOffMs => raw.parse::<u32>().ok(),
            Self::BootSignalLevel => SignalLevel::from_str_name(raw).map(|lvl| lvl as u32),
            Self::LedDim => {
                if raw.eq_ignore_ascii_case("1")
                    || raw.eq_ignore_ascii_case("true")
                    || raw.eq_ignore_ascii_case("on")
                {
                    Some(1)
                } else if raw.eq_ignore_ascii_case("0")
                    || raw.eq_ignore_ascii_case("false")
                    || raw.eq_ignore_ascii_case("off")
                {
                    Some(0)
                } else {
                    None
                }
            }
        }
    }
}

/// Persistent user-configurable device preferences for `Dabaoski` on Dabao.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DevicePrefs {
    /// Capacitive touch delta above baseline (`2..=200`, default `5`).
    pub captouch_threshold: u16,
    /// Consecutive 20 ms ticks required to confirm touch (`1..=25`, default `3` = 60 ms).
    pub captouch_debounce_ticks: u8,
    /// Blink cycle count (`0` = continuous while active, `0..=255`).
    pub blink_count: u8,
    /// LED ON duration per blink cycle in ms (`20..=5000`, default `200`).
    pub blink_on_ms: u16,
    /// LED OFF duration per blink cycle in ms (`20..=5000`, default `300`).
    pub blink_off_ms: u16,
    /// Default USB serial telemetry level applied on boot (clamped to `MAX_LEVEL`).
    pub boot_signal_level: SignalLevel,
    /// Reduce WS2812 RGB LED brightness (`true` = 20% dim scaling).
    pub led_dim: bool,
}

impl DevicePrefs {
    /// Factory default preference values.
    pub const DEFAULT: Self = Self {
        captouch_threshold: DEFAULT_CAPTOUCH_THRESHOLD,
        captouch_debounce_ticks: DEFAULT_CAPTOUCH_DEBOUNCE_TICKS,
        blink_count: BlinkConfig::DEFAULT_UP_PROMPT.count,
        blink_on_ms: BlinkConfig::DEFAULT_UP_PROMPT.on_ms,
        blink_off_ms: BlinkConfig::DEFAULT_UP_PROMPT.off_ms,
        boot_signal_level: SignalLevel::Status,
        led_dim: false,
    };

    /// Return a copy with all fields clamped into safe, valid bounds.
    pub const fn validated(self) -> Self {
        Self {
            captouch_threshold: clamp_u16(
                self.captouch_threshold,
                MIN_CAPTOUCH_THRESHOLD,
                MAX_CAPTOUCH_THRESHOLD,
            ),
            captouch_debounce_ticks: clamp_u8(
                self.captouch_debounce_ticks,
                MIN_CAPTOUCH_DEBOUNCE_TICKS,
                MAX_CAPTOUCH_DEBOUNCE_TICKS,
            ),
            blink_count: self.blink_count,
            blink_on_ms: clamp_u16(self.blink_on_ms, MIN_BLINK_MS, MAX_BLINK_MS),
            blink_off_ms: clamp_u16(self.blink_off_ms, MIN_BLINK_MS, MAX_BLINK_MS),
            boot_signal_level: self.boot_signal_level,
            led_dim: self.led_dim,
        }
    }

    /// Extract the validated [`BlinkConfig`] from these preferences.
    pub const fn blink(&self) -> BlinkConfig {
        BlinkConfig {
            count: self.blink_count,
            on_ms: self.blink_on_ms,
            off_ms: self.blink_off_ms,
        }
        .validated()
    }

    /// Update the blink fields from a validated [`BlinkConfig`].
    pub fn set_blink(&mut self, cfg: BlinkConfig) {
        let valid = cfg.validated();
        self.blink_count = valid.count;
        self.blink_on_ms = valid.on_ms;
        self.blink_off_ms = valid.off_ms;
    }

    /// Apply a single [`PrefKey`]/`u32` update in RAM, clamping numeric ranges
    /// into safe bounds.
    ///
    /// Returns `Err(CmdError::InvalidArgs)` only for out-of-domain enum/bool
    /// values (`BootSignalLevel > 3` or `LedDim > 1`).
    pub fn apply_pref(&mut self, key: PrefKey, value: u32) -> Result<(), CmdError> {
        match key {
            PrefKey::CaptouchThreshold => {
                let raw = if value > u16::MAX as u32 {
                    u16::MAX
                } else {
                    value as u16
                };
                self.captouch_threshold =
                    clamp_u16(raw, MIN_CAPTOUCH_THRESHOLD, MAX_CAPTOUCH_THRESHOLD);
                Ok(())
            }
            PrefKey::CaptouchDebounceTicks => {
                let raw = if value > u8::MAX as u32 {
                    u8::MAX
                } else {
                    value as u8
                };
                self.captouch_debounce_ticks =
                    clamp_u8(raw, MIN_CAPTOUCH_DEBOUNCE_TICKS, MAX_CAPTOUCH_DEBOUNCE_TICKS);
                Ok(())
            }
            PrefKey::BlinkCount => {
                self.blink_count = if value > u8::MAX as u32 {
                    u8::MAX
                } else {
                    value as u8
                };
                Ok(())
            }
            PrefKey::BlinkOnMs => {
                let raw = if value > u16::MAX as u32 {
                    u16::MAX
                } else {
                    value as u16
                };
                self.blink_on_ms = clamp_u16(raw, MIN_BLINK_MS, MAX_BLINK_MS);
                Ok(())
            }
            PrefKey::BlinkOffMs => {
                let raw = if value > u16::MAX as u32 {
                    u16::MAX
                } else {
                    value as u16
                };
                self.blink_off_ms = clamp_u16(raw, MIN_BLINK_MS, MAX_BLINK_MS);
                Ok(())
            }
            PrefKey::BootSignalLevel => {
                if value > u8::MAX as u32 {
                    return Err(CmdError::InvalidArgs);
                }
                let lvl = SignalLevel::from_u8(value as u8).ok_or(CmdError::InvalidArgs)?;
                self.boot_signal_level = lvl;
                Ok(())
            }
            PrefKey::LedDim => match value {
                0 => {
                    self.led_dim = false;
                    Ok(())
                }
                1 => {
                    self.led_dim = true;
                    Ok(())
                }
                _ => Err(CmdError::InvalidArgs),
            },
        }
    }
}

impl Default for DevicePrefs {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Active A/B double-buffer tracking state for slots `124` and `125`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PrefsAbState {
    /// Highest valid persisted sequence number (`0` when neither slot is valid).
    pub seq: u32,
    /// Currently active slot (`Some(124)` or `Some(125)`), or `None` when uninitialized.
    pub active_slot: Option<usize>,
    /// Next slot to write atomically (`124` or `125`).
    pub next_slot: usize,
}

impl PrefsAbState {
    /// Initial state before any valid record has been written to RRAM.
    pub const UNINITIALIZED: Self = Self {
        seq: 0,
        active_slot: None,
        next_slot: PREFS_SLOT_A,
    };

    /// Advance the A/B state after a successful RRAM write to `slot` with `seq`.
    pub fn record_write(&mut self, slot: usize, seq: u32) {
        self.seq = seq;
        self.active_slot = Some(slot);
        self.next_slot = if slot == PREFS_SLOT_A {
            PREFS_SLOT_B
        } else {
            PREFS_SLOT_A
        };
    }
}

/// Standard IEEE 802.3 CRC-32 (reflected polynomial `0xEDB8_8320`, init/xor `0xFFFF_FFFF`).
pub const fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    let mut i = 0usize;
    while i < bytes.len() {
        crc ^= bytes[i] as u32;
        let mut bit = 0;
        while bit < 8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
            bit += 1;
        }
        i += 1;
    }
    !crc
}

/// Serialize `prefs` and monotonic `seq` into a 32-byte little-endian RRAM slot
/// record with trailing IEEE 802.3 CRC-32.
///
/// Always clamps `prefs` via [`DevicePrefs::validated`] before encoding.
pub fn encode_prefs_record(prefs: &DevicePrefs, seq: u32) -> [u8; PREFS_RECORD_LEN] {
    let v = prefs.validated();
    let mut out = [0u8; PREFS_RECORD_LEN];
    out[0..4].copy_from_slice(&PREFS_MAGIC);
    out[4] = PREFS_VERSION;
    out[5] = v.captouch_debounce_ticks;
    out[6..8].copy_from_slice(&v.captouch_threshold.to_le_bytes());
    out[8] = v.blink_count;
    out[9] = v.boot_signal_level as u8;
    out[10..12].copy_from_slice(&v.blink_on_ms.to_le_bytes());
    out[12..14].copy_from_slice(&v.blink_off_ms.to_le_bytes());
    out[14] = if v.led_dim { PREFS_FLAG_LED_DIM } else { 0 };
    out[15] = 0;
    out[16..20].copy_from_slice(&seq.to_le_bytes());
    // out[20..28] stays zeroed (`reserved2`).
    let crc = crc32_ieee(&out[0..28]);
    out[28..32].copy_from_slice(&crc.to_le_bytes());
    out
}

/// Decode and authenticate a single 32-byte RRAM slot record.
///
/// Rejects records with invalid magic, unsupported version, `seq == 0`,
/// invalid `boot_signal_level`, or mismatched IEEE 802.3 CRC-32. Decoded values
/// are clamped via [`DevicePrefs::validated`] for defense in depth.
pub fn decode_prefs_record(raw: &[u8; PREFS_RECORD_LEN]) -> Option<(DevicePrefs, u32)> {
    if raw[0..4] != PREFS_MAGIC || raw[4] != PREFS_VERSION {
        return None;
    }
    let stored_crc = u32::from_le_bytes([raw[28], raw[29], raw[30], raw[31]]);
    if crc32_ieee(&raw[0..28]) != stored_crc {
        return None;
    }
    let seq = u32::from_le_bytes([raw[16], raw[17], raw[18], raw[19]]);
    if seq == 0 {
        return None;
    }
    let boot_signal_level = SignalLevel::from_u8(raw[9])?;
    let prefs = DevicePrefs {
        captouch_threshold: u16::from_le_bytes([raw[6], raw[7]]),
        captouch_debounce_ticks: raw[5],
        blink_count: raw[8],
        blink_on_ms: u16::from_le_bytes([raw[10], raw[11]]),
        blink_off_ms: u16::from_le_bytes([raw[12], raw[13]]),
        boot_signal_level,
        led_dim: (raw[14] & PREFS_FLAG_LED_DIM) != 0,
    }
    .validated();
    Some((prefs, seq))
}

/// Select the newest valid preference record from A/B RRAM slots `124` and `125`.
///
/// - If both slots validate, picks whichever has the higher `seq` (preferring A on tie).
/// - If one slot is torn, erased (`0xFF`), or corrupt, transparently falls back to the
///   other valid slot.
/// - If neither slot validates, returns `(DevicePrefs::default(), PrefsAbState::UNINITIALIZED)`.
pub fn load_ab_prefs(
    slot_a: &[u8; PREFS_RECORD_LEN],
    slot_b: &[u8; PREFS_RECORD_LEN],
) -> (DevicePrefs, PrefsAbState) {
    match (decode_prefs_record(slot_a), decode_prefs_record(slot_b)) {
        (Some((pa, sa)), Some((pb, sb))) => {
            if sb > sa {
                (
                    pb,
                    PrefsAbState {
                        seq: sb,
                        active_slot: Some(PREFS_SLOT_B),
                        next_slot: PREFS_SLOT_A,
                    },
                )
            } else {
                (
                    pa,
                    PrefsAbState {
                        seq: sa,
                        active_slot: Some(PREFS_SLOT_A),
                        next_slot: PREFS_SLOT_B,
                    },
                )
            }
        }
        (Some((pa, sa)), None) => (
            pa,
            PrefsAbState {
                seq: sa,
                active_slot: Some(PREFS_SLOT_A),
                next_slot: PREFS_SLOT_B,
            },
        ),
        (None, Some((pb, sb))) => (
            pb,
            PrefsAbState {
                seq: sb,
                active_slot: Some(PREFS_SLOT_B),
                next_slot: PREFS_SLOT_A,
            },
        ),
        (None, None) => (DevicePrefs::default(), PrefsAbState::UNINITIALIZED),
    }
}

/// Compute the `(target_slot, next_seq)` pair for the next atomic A/B RRAM save.
pub const fn next_write_slot(state: PrefsAbState) -> (usize, u32) {
    let slot = if state.next_slot == PREFS_SLOT_B {
        PREFS_SLOT_B
    } else {
        PREFS_SLOT_A
    };
    let next_seq = state.seq.saturating_add(1);
    (slot, next_seq)
}

const fn clamp_u8(v: u8, min: u8, max: u8) -> u8 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_ieee_802_3_standard_vector() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_ieee(b""), 0x0000_0000);
    }

    #[test]
    fn record_layout_exact_offsets_and_roundtrip() {
        let prefs = DevicePrefs {
            captouch_threshold: 12,
            captouch_debounce_ticks: 4,
            blink_count: 3,
            blink_on_ms: 150,
            blink_off_ms: 450,
            boot_signal_level: SignalLevel::Telemetry,
            led_dim: true,
        };
        let raw = encode_prefs_record(&prefs, 7);
        assert_eq!(raw.len(), 32);
        assert_eq!(&raw[0..4], b"BPRF");
        assert_eq!(raw[4], 1);
        assert_eq!(raw[5], 4);
        assert_eq!(u16::from_le_bytes([raw[6], raw[7]]), 12);
        assert_eq!(raw[8], 3);
        assert_eq!(raw[9], SignalLevel::Telemetry as u8);
        assert_eq!(u16::from_le_bytes([raw[10], raw[11]]), 150);
        assert_eq!(u16::from_le_bytes([raw[12], raw[13]]), 450);
        assert_eq!(raw[14], PREFS_FLAG_LED_DIM);
        assert_eq!(raw[15], 0);
        assert_eq!(u32::from_le_bytes([raw[16], raw[17], raw[18], raw[19]]), 7);
        assert_eq!(&raw[20..28], &[0u8; 8]);

        assert_eq!(decode_prefs_record(&raw), Some((prefs, 7)));
    }

    #[test]
    fn crc32_tamper_and_invalid_header_detection() {
        let raw = encode_prefs_record(&DevicePrefs::DEFAULT, 1);
        assert!(decode_prefs_record(&raw).is_some());

        // Flip every single byte position and verify CRC/header rejects it.
        for idx in 0..PREFS_RECORD_LEN {
            let mut tampered = raw;
            tampered[idx] ^= 0x01;
            assert_eq!(
                decode_prefs_record(&tampered),
                None,
                "bit flip at byte {idx} must fail validation"
            );
        }

        // seq == 0 is invalid even with a valid CRC.
        let zero_seq = encode_prefs_record(&DevicePrefs::DEFAULT, 0);
        assert_eq!(decode_prefs_record(&zero_seq), None);

        // Wrong version with valid CRC is rejected.
        let mut bad_ver = raw;
        bad_ver[4] = 2;
        let crc = crc32_ieee(&bad_ver[0..28]);
        bad_ver[28..32].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(decode_prefs_record(&bad_ver), None);

        // Invalid boot_signal_level with valid CRC is rejected.
        let mut bad_lvl = raw;
        bad_lvl[9] = 9;
        let crc = crc32_ieee(&bad_lvl[0..28]);
        bad_lvl[28..32].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(decode_prefs_record(&bad_lvl), None);
    }

    #[test]
    fn bounds_clamping_blocks_zero_and_one_threshold() {
        let mut prefs = DevicePrefs::DEFAULT;

        // Hard security floor: threshold 0 or 1 clamps to 2.
        prefs.apply_pref(PrefKey::CaptouchThreshold, 0).unwrap();
        assert_eq!(prefs.captouch_threshold, MIN_CAPTOUCH_THRESHOLD);
        prefs.apply_pref(PrefKey::CaptouchThreshold, 1).unwrap();
        assert_eq!(prefs.captouch_threshold, MIN_CAPTOUCH_THRESHOLD);
        prefs.apply_pref(PrefKey::CaptouchThreshold, 9999).unwrap();
        assert_eq!(prefs.captouch_threshold, MAX_CAPTOUCH_THRESHOLD);

        // Debounce clamps to 1..=25.
        prefs.apply_pref(PrefKey::CaptouchDebounceTicks, 0).unwrap();
        assert_eq!(prefs.captouch_debounce_ticks, MIN_CAPTOUCH_DEBOUNCE_TICKS);
        prefs.apply_pref(PrefKey::CaptouchDebounceTicks, 100).unwrap();
        assert_eq!(prefs.captouch_debounce_ticks, MAX_CAPTOUCH_DEBOUNCE_TICKS);

        // Blink bounds.
        prefs.apply_pref(PrefKey::BlinkCount, 500).unwrap();
        assert_eq!(prefs.blink_count, 255);
        prefs.apply_pref(PrefKey::BlinkOnMs, 1).unwrap();
        assert_eq!(prefs.blink_on_ms, MIN_BLINK_MS);
        prefs.apply_pref(PrefKey::BlinkOffMs, 99999).unwrap();
        assert_eq!(prefs.blink_off_ms, MAX_BLINK_MS);

        // Enum/bool domain errors.
        assert_eq!(
            prefs.apply_pref(PrefKey::BootSignalLevel, 4),
            Err(CmdError::InvalidArgs)
        );
        assert_eq!(
            prefs.apply_pref(PrefKey::LedDim, 2),
            Err(CmdError::InvalidArgs)
        );
        prefs.apply_pref(PrefKey::BootSignalLevel, 3).unwrap();
        assert_eq!(prefs.boot_signal_level, SignalLevel::Tuning);
        prefs.apply_pref(PrefKey::LedDim, 1).unwrap();
        assert!(prefs.led_dim);

        // Defense in depth: even a hand-crafted valid-CRC record with threshold=0
        // and debounce=0 is clamped upon decode.
        let mut crafted = encode_prefs_record(&DevicePrefs::DEFAULT, 3);
        crafted[5] = 0;
        crafted[6..8].copy_from_slice(&0u16.to_le_bytes());
        let crc = crc32_ieee(&crafted[0..28]);
        crafted[28..32].copy_from_slice(&crc.to_le_bytes());
        let (decoded, seq) = decode_prefs_record(&crafted).unwrap();
        assert_eq!(seq, 3);
        assert_eq!(decoded.captouch_threshold, MIN_CAPTOUCH_THRESHOLD);
        assert_eq!(decoded.captouch_debounce_ticks, MIN_CAPTOUCH_DEBOUNCE_TICKS);
    }

    #[test]
    fn ab_double_buffer_alternation_and_power_cut_recovery() {
        let erased = [0xFFu8; PREFS_RECORD_LEN];

        // 1. Fresh/erased RRAM -> defaults, seq=0, next_slot=124.
        let (p0, mut st) = load_ab_prefs(&erased, &erased);
        assert_eq!(p0, DevicePrefs::DEFAULT);
        assert_eq!(st, PrefsAbState::UNINITIALIZED);
        assert_eq!(next_write_slot(st), (PREFS_SLOT_A, 1));

        // 2. First save writes slot A (seq=1); slot B remains 0xFF.
        let mut p1 = p0;
        p1.captouch_threshold = 9;
        let (slot1, seq1) = next_write_slot(st);
        assert_eq!((slot1, seq1), (PREFS_SLOT_A, 1));
        let slot_a = encode_prefs_record(&p1, seq1);
        st.record_write(slot1, seq1);
        assert_eq!(next_write_slot(st), (PREFS_SLOT_B, 2));

        let (loaded1, st1) = load_ab_prefs(&slot_a, &erased);
        assert_eq!(loaded1, p1);
        assert_eq!(st1.seq, 1);
        assert_eq!(st1.active_slot, Some(PREFS_SLOT_A));
        assert_eq!(st1.next_slot, PREFS_SLOT_B);

        // 3. Simulated power cut mid-write to slot B (torn bytes) -> recovers slot A!
        let mut p2 = p1;
        p2.captouch_threshold = 15;
        p2.led_dim = true;
        let mut torn_b = encode_prefs_record(&p2, 2);
        torn_b[18..32].fill(0xFF);
        let (recovered, st_rec) = load_ab_prefs(&slot_a, &torn_b);
        assert_eq!(recovered, p1);
        assert_eq!(st_rec.seq, 1);
        assert_eq!(st_rec.active_slot, Some(PREFS_SLOT_A));
        assert_eq!(st_rec.next_slot, PREFS_SLOT_B);

        // 4. Clean save to slot B (seq=2) -> slot B wins, next target flips back to slot A.
        let slot_b = encode_prefs_record(&p2, 2);
        let (loaded2, st2) = load_ab_prefs(&slot_a, &slot_b);
        assert_eq!(loaded2, p2);
        assert_eq!(st2.seq, 2);
        assert_eq!(st2.active_slot, Some(PREFS_SLOT_B));
        assert_eq!(st2.next_slot, PREFS_SLOT_A);
        assert_eq!(next_write_slot(st2), (PREFS_SLOT_A, 3));

        // 5. Simulated power cut mid-write to slot A (seq=3) -> recovers slot B (seq=2)!
        let mut p3 = p2;
        p3.blink_on_ms = 500;
        let mut torn_a = encode_prefs_record(&p3, 3);
        torn_a[0..4].copy_from_slice(&[0x00; 4]);
        let (recovered2, st_rec2) = load_ab_prefs(&torn_a, &slot_b);
        assert_eq!(recovered2, p2);
        assert_eq!(st_rec2.seq, 2);
        assert_eq!(st_rec2.active_slot, Some(PREFS_SLOT_B));
        assert_eq!(st_rec2.next_slot, PREFS_SLOT_A);
    }

    #[test]
    fn pref_key_name_and_value_parsing() {
        for key in [
            PrefKey::CaptouchThreshold,
            PrefKey::CaptouchDebounceTicks,
            PrefKey::BlinkCount,
            PrefKey::BlinkOnMs,
            PrefKey::BlinkOffMs,
            PrefKey::BootSignalLevel,
            PrefKey::LedDim,
        ] {
            assert_eq!(PrefKey::from_str_name(key.as_str()), Some(key));
            assert_eq!(PrefKey::from_u8(key as u8), Some(key));
        }
        assert_eq!(PrefKey::from_u8(7), None);
        assert_eq!(
            PrefKey::from_str_name("CAPTOUCH_THRESHOLD"),
            Some(PrefKey::CaptouchThreshold)
        );
        assert_eq!(
            PrefKey::BootSignalLevel.parse_value("tuning"),
            Some(SignalLevel::Tuning as u32)
        );
        assert_eq!(PrefKey::BootSignalLevel.parse_value("bogus"), None);
        assert_eq!(PrefKey::LedDim.parse_value("true"), Some(1));
        assert_eq!(PrefKey::LedDim.parse_value("off"), Some(0));
        assert_eq!(PrefKey::LedDim.parse_value("maybe"), None);
    }
}
