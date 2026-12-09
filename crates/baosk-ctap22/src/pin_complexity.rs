//! CTAP 2.2 Sections 6.5.1, 6.11.4, 7.5, and 12.6: PIN Complexity Policy (`pinComplexityPolicy`).
//!
//! Provides Unicode-aware PIN validation against baseline CTAP 2.2 composition rules
//! (4..=63 code points, <= 63 UTF-8 bytes, no NUL byte) plus opt-in complexity policies:
//! - `pin-min-classes-2`: require at least 2 distinct character classes
//!   (lowercase / uppercase / digit / symbol).
//! - `pin-forbid-trivial`: reject repeated identical characters (e.g. `"111111"`) and
//!   strictly ascending or descending Unicode code-point sequences (e.g. `"123456"`,
//!   `"654321"`, `"abcdef"`).
//!
//! All violations map to `CTAP2_ERR_PIN_POLICY_VIOLATION` (`0x37`, CTAP 2.2 Section 8.2).

use core::fmt;
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
use sk_cbor as cbor;
use sk_cbor::{cbor_bool, cbor_text};

/// CTAP 2.2 Section 12.6 extension identifier (`pinComplexityPolicy`).
pub const PIN_COMPLEXITY_POLICY_EXTENSION_ID: &str = "pinComplexityPolicy";

/// CTAP 2.2 Section 6.11.4 `setMinPINLength` subcommand parameter key (`0x04`).
pub const SET_MIN_PIN_LENGTH_PARAM_PIN_COMPLEXITY_POLICY: u64 = 0x04;

/// CTAP 2.2 Section 6.5.1 absolute maximum UTF-8 byte length for a ClientPIN.
pub const MAX_PIN_UTF8_BYTES: usize = 63;

/// CTAP 2.2 Section 6.5.1 baseline minimum PIN length in Unicode code points.
pub const BASELINE_MIN_PIN_CODE_POINTS: u8 = 4;

/// Configurable CTAP 2.2 PIN complexity policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinComplexityPolicy {
    /// Minimum distinct character classes required (`0..=4`: lowercase, uppercase, digit, symbol).
    pub min_classes: u8,
    /// Reject PINs consisting of a single repeated character (e.g. `"111111"`, `"aaaa"`).
    pub forbid_all_same: bool,
    /// Reject PINs forming a strictly ascending or descending code-point run
    /// (e.g. `"123456"`, `"987654"`, `"abcdef"`).
    pub forbid_sequential: bool,
    /// Maximum PIN length in Unicode code points (CTAP 2.2 default: `63`).
    pub max_pin_length: u8,
    /// Minimum PIN length in Unicode code points (CTAP 2.2 baseline: `4`).
    pub min_pin_length: u8,
}

impl PinComplexityPolicy {
    /// Build a policy reflecting this crate's active Cargo feature flags:
    /// - `pin-min-classes-2` sets `min_classes = 2` (otherwise `1`).
    /// - `pin-forbid-trivial` enables `forbid_all_same` and `forbid_sequential`.
    pub const fn from_features() -> Self {
        Self {
            min_classes: if cfg!(feature = "pin-min-classes-2") {
                2
            } else {
                1
            },
            forbid_all_same: cfg!(feature = "pin-forbid-trivial"),
            forbid_sequential: cfg!(feature = "pin-forbid-trivial"),
            max_pin_length: MAX_PIN_UTF8_BYTES as u8,
            min_pin_length: BASELINE_MIN_PIN_CODE_POINTS,
        }
    }

    /// Baseline CTAP 2.2 composition policy with no extra complexity rules beyond length.
    pub const fn baseline() -> Self {
        Self {
            min_classes: 1,
            forbid_all_same: false,
            forbid_sequential: false,
            max_pin_length: MAX_PIN_UTF8_BYTES as u8,
            min_pin_length: BASELINE_MIN_PIN_CODE_POINTS,
        }
    }

    /// Override `min_pin_length` (clamped to `4..=max_pin_length`).
    pub const fn with_min_pin_length(mut self, min_pin_length: u8) -> Self {
        let clamped = if min_pin_length < BASELINE_MIN_PIN_CODE_POINTS {
            BASELINE_MIN_PIN_CODE_POINTS
        } else if min_pin_length > self.max_pin_length {
            self.max_pin_length
        } else {
            min_pin_length
        };
        self.min_pin_length = clamped;
        self
    }

    /// Returns `true` if any rule beyond baseline min/max length is actively enforced.
    pub const fn is_enforcing_complexity(&self) -> bool {
        self.min_classes >= 2 || self.forbid_all_same || self.forbid_sequential
    }

    /// Validate a candidate UTF-8 PIN string against this policy.
    ///
    /// Checks (in order):
    /// 1. No embedded or trailing NUL (`0x00`) bytes (CTAP 2.2 Section 6.5.1).
    /// 2. UTF-8 encoded length `<= 63` bytes (CTAP 2.2 Section 6.5.1 / 6.4).
    /// 3. Unicode code point count in `min_pin_length..=max_pin_length`.
    /// 4. Not all-identical code points (when `forbid_all_same` is true).
    /// 5. Not strictly ascending or descending code points (when `forbid_sequential` is true).
    /// 6. At least `min_classes` distinct Unicode character classes
    ///    (lowercase, uppercase, numeric digit, symbol/other).
    pub fn validate_pin(&self, pin: &str) -> Result<(), PinComplexityError> {
        if pin.as_bytes().contains(&0) {
            return Err(PinComplexityError::ContainsNulByte);
        }
        if pin.len() > MAX_PIN_UTF8_BYTES {
            return Err(PinComplexityError::TooLongBytes {
                bytes: pin.len(),
                max_bytes: MAX_PIN_UTF8_BYTES,
            });
        }

        let mut code_points: usize = 0;
        let mut first_char: Option<char> = None;
        let mut prev_char: Option<char> = None;
        let mut all_same = true;
        let mut all_asc = true;
        let mut all_desc = true;

        let mut has_lower = false;
        let mut has_upper = false;
        let mut has_digit = false;
        let mut has_symbol = false;

        for ch in pin.chars() {
            code_points += 1;

            match first_char {
                None => first_char = Some(ch),
                Some(first) if ch != first => all_same = false,
                _ => {}
            }

            if let Some(prev) = prev_char {
                let prev_u32 = prev as u32;
                let curr_u32 = ch as u32;
                if prev_u32.checked_add(1) != Some(curr_u32) {
                    all_asc = false;
                }
                if curr_u32.checked_add(1) != Some(prev_u32) {
                    all_desc = false;
                }
            }
            prev_char = Some(ch);

            if ch.is_lowercase() {
                has_lower = true;
            } else if ch.is_uppercase() {
                has_upper = true;
            } else if ch.is_numeric() {
                has_digit = true;
            } else {
                has_symbol = true;
            }
        }

        if code_points < self.min_pin_length as usize {
            return Err(PinComplexityError::TooShort {
                code_points,
                min_required: self.min_pin_length,
            });
        }
        if code_points > self.max_pin_length as usize {
            return Err(PinComplexityError::TooLongCodePoints {
                code_points,
                max_allowed: self.max_pin_length,
            });
        }

        if self.forbid_all_same && code_points >= 2 && all_same {
            return Err(PinComplexityError::AllIdenticalCharacters);
        }

        if self.forbid_sequential && code_points >= 2 && (all_asc || all_desc) {
            return Err(PinComplexityError::SequentialCharacters);
        }

        let found_classes =
            u8::from(has_lower) + u8::from(has_upper) + u8::from(has_digit) + u8::from(has_symbol);
        if found_classes < self.min_classes {
            return Err(PinComplexityError::InsufficientCharacterClasses {
                found: found_classes,
                required: self.min_classes,
            });
        }

        Ok(())
    }

    /// Validate raw decrypted PIN bytes (UTF-8 check + [`Self::validate_pin`]), returning
    /// CTAP 2.2 status code `CTAP2_ERR_PIN_POLICY_VIOLATION` on any violation.
    pub fn validate_pin_bytes(&self, pin_bytes: &[u8]) -> CtapResult<()> {
        let pin = core::str::from_utf8(pin_bytes)
            .map_err(|_| Ctap2StatusCode::CTAP2_ERR_PIN_POLICY_VIOLATION)?;
        self.validate_pin(pin)
            .map_err(|e| e.to_ctap_status())
    }
}

impl Default for PinComplexityPolicy {
    fn default() -> Self {
        Self::from_features()
    }
}

/// Reason a candidate PIN violated [`PinComplexityPolicy`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinComplexityError {
    /// PIN contains fewer Unicode code points than `min_pin_length`.
    TooShort { code_points: usize, min_required: u8 },
    /// PIN contains more Unicode code points than `max_pin_length`.
    TooLongCodePoints { code_points: usize, max_allowed: u8 },
    /// UTF-8 byte length exceeds CTAP 2.2's 63-byte ceiling.
    TooLongBytes { bytes: usize, max_bytes: usize },
    /// PIN contains a NUL (`0x00`) byte.
    ContainsNulByte,
    /// PIN contains fewer distinct character classes than required.
    InsufficientCharacterClasses { found: u8, required: u8 },
    /// Every character in the PIN is identical (e.g. `"111111"`).
    AllIdenticalCharacters,
    /// Characters form a strictly ascending or descending code-point sequence
    /// (e.g. `"123456"` or `"987654"`).
    SequentialCharacters,
}

impl PinComplexityError {
    /// Map this violation to the normative CTAP 2.2 status code (`0x37`).
    pub const fn to_ctap_status(self) -> Ctap2StatusCode {
        Ctap2StatusCode::CTAP2_ERR_PIN_POLICY_VIOLATION
    }
}

impl fmt::Display for PinComplexityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort {
                code_points,
                min_required,
            } => write!(
                f,
                "PIN too short: {code_points} code points (minimum {min_required})"
            ),
            Self::TooLongCodePoints {
                code_points,
                max_allowed,
            } => write!(
                f,
                "PIN too long: {code_points} code points (maximum {max_allowed})"
            ),
            Self::TooLongBytes { bytes, max_bytes } => {
                write!(f, "PIN UTF-8 length {bytes} bytes exceeds maximum {max_bytes}")
            }
            Self::ContainsNulByte => write!(f, "PIN must not contain NUL (0x00) bytes"),
            Self::InsufficientCharacterClasses { found, required } => write!(
                f,
                "PIN has {found} character class(es); at least {required} required"
            ),
            Self::AllIdenticalCharacters => {
                write!(f, "PIN must not consist of identical repeated characters")
            }
            Self::SequentialCharacters => {
                write!(f, "PIN must not be a strictly ascending or descending sequence")
            }
        }
    }
}

impl core::error::Error for PinComplexityError {}

/// Parse the CTAP 2.2 Section 12.6 `"pinComplexityPolicy"` `MakeCredential` extension input.
///
/// Expects a CBOR boolean (`"pinComplexityPolicy": true`). Non-boolean values yield
/// `CTAP2_ERR_CBOR_UNEXPECTED_TYPE`.
pub fn parse_extension_input(cbor_value: cbor::Value) -> CtapResult<bool> {
    cbor_value
        .extract_bool()
        .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)
}

/// Encode the CTAP 2.2 Section 12.6 `"pinComplexityPolicy"` `MakeCredential` extension output.
///
/// Per Section 12.6 CDDL (`"pinComplexityPolicy": boolean`), returns the current boolean
/// enforcement state for RPs authorized on `minPinLengthRPIDs`.
/// (Note: CTAP 2.2 Section 12.6 prose contains a copy-paste typo mentioning "minimum PIN
/// length" in one sentence, while the section header, introductory paragraph, and CDDL
/// normatively define the output as a boolean indicating PIN complexity enforcement.)
pub fn encode_extension_output(enforced: bool) -> (cbor::Value, cbor::Value) {
    (
        cbor_text!(PIN_COMPLEXITY_POLICY_EXTENSION_ID),
        cbor_bool!(enforced),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;
    use sk_cbor::cbor_int;

    fn strict_policy() -> PinComplexityPolicy {
        PinComplexityPolicy {
            min_classes: 2,
            forbid_all_same: true,
            forbid_sequential: true,
            max_pin_length: 63,
            min_pin_length: 4,
        }
    }

    #[test]
    fn from_features_reflects_compile_flags() {
        let p = PinComplexityPolicy::from_features();
        assert_eq!(p.min_pin_length, 4);
        assert_eq!(p.max_pin_length, 63);
        assert_eq!(
            p.min_classes,
            if cfg!(feature = "pin-min-classes-2") {
                2
            } else {
                1
            }
        );
        assert_eq!(p.forbid_all_same, cfg!(feature = "pin-forbid-trivial"));
        assert_eq!(p.forbid_sequential, cfg!(feature = "pin-forbid-trivial"));
    }

    #[test]
    fn rejects_short_and_overlong_pins() {
        let p = strict_policy();
        assert_eq!(
            p.validate_pin("Ab1"),
            Err(PinComplexityError::TooShort {
                code_points: 3,
                min_required: 4
            })
        );
        assert_eq!(
            p.validate_pin("Ab1").unwrap_err().to_ctap_status(),
            Ctap2StatusCode::CTAP2_ERR_PIN_POLICY_VIOLATION
        );

        // 64 ASCII bytes -> TooLongBytes.
        let mut s64 = String::from("A1");
        while s64.len() < 64 {
            s64.push('a');
        }
        assert_eq!(
            p.validate_pin(&s64),
            Err(PinComplexityError::TooLongBytes {
                bytes: 64,
                max_bytes: 63
            })
        );

        // 63 ASCII bytes -> Ok.
        assert!(p.validate_pin(&s64[..63]).is_ok());

        // NUL byte rejected.
        assert_eq!(
            p.validate_pin("Ab12\0"),
            Err(PinComplexityError::ContainsNulByte)
        );
    }

    #[test]
    fn rejects_all_same_and_sequential_pins() {
        let p = PinComplexityPolicy {
            min_classes: 1,
            forbid_all_same: true,
            forbid_sequential: true,
            max_pin_length: 63,
            min_pin_length: 4,
        };

        assert_eq!(
            p.validate_pin("111111"),
            Err(PinComplexityError::AllIdenticalCharacters)
        );
        assert_eq!(
            p.validate_pin("aaaa"),
            Err(PinComplexityError::AllIdenticalCharacters)
        );
        assert_eq!(
            p.validate_pin("éééé"),
            Err(PinComplexityError::AllIdenticalCharacters)
        );

        assert_eq!(
            p.validate_pin("123456"),
            Err(PinComplexityError::SequentialCharacters)
        );
        assert_eq!(
            p.validate_pin("654321"),
            Err(PinComplexityError::SequentialCharacters)
        );
        assert_eq!(
            p.validate_pin("987654"),
            Err(PinComplexityError::SequentialCharacters)
        );
        assert_eq!(
            p.validate_pin("abcd"),
            Err(PinComplexityError::SequentialCharacters)
        );
        assert_eq!(
            p.validate_pin("DCBA"),
            Err(PinComplexityError::SequentialCharacters)
        );

        // Non-trivial single-class PIN passes when min_classes = 1.
        assert!(p.validate_pin("135792").is_ok());
    }

    #[test]
    fn enforces_character_classes_and_unicode_code_points() {
        let p = strict_policy();

        // Single-class non-trivial PIN fails min_classes = 2.
        assert_eq!(
            p.validate_pin("135792"),
            Err(PinComplexityError::InsufficientCharacterClasses {
                found: 1,
                required: 2
            })
        );
        assert_eq!(
            p.validate_pin("qzxp"),
            Err(PinComplexityError::InsufficientCharacterClasses {
                found: 1,
                required: 2
            })
        );

        // Multi-class PIN passes.
        assert!(p.validate_pin("Abc123").is_ok());
        assert!(p.validate_pin("9021!").is_ok());

        // Unicode code points: 4 multi-byte code points (2-byte UTF-8 each = 8 bytes)
        // with lowercase 'é', uppercase 'É', and digits.
        assert!(p.validate_pin("éÉ12").is_ok());
        // 3 emoji + 1 digit = 4 code points (13 UTF-8 bytes), 2 classes (symbol + digit).
        assert!(p.validate_pin("🔑🔒🛡7").is_ok());
        // 3 code points of multi-byte UTF-8 (12 bytes) is STILL TooShort (counts code points, not bytes!).
        assert_eq!(
            p.validate_pin("🔑🔒7"),
            Err(PinComplexityError::TooShort {
                code_points: 3,
                min_required: 4
            })
        );
        // 16 4-byte emoji = 64 UTF-8 bytes > 63 byte cap even though 16 <= 63 code points!
        let emoji_64b = "🔑🔒🛡🔐🔑🔒🛡🔐🔑🔒🛡🔐🔑🔒🛡🔐";
        assert_eq!(emoji_64b.chars().count(), 16);
        assert_eq!(emoji_64b.len(), 64);
        assert_eq!(
            p.validate_pin(emoji_64b),
            Err(PinComplexityError::TooLongBytes {
                bytes: 64,
                max_bytes: 63
            })
        );
    }

    #[test]
    fn cbor_extension_helpers_roundtrip() {
        assert_eq!(parse_extension_input(cbor_bool!(true)), Ok(true));
        assert_eq!(parse_extension_input(cbor_bool!(false)), Ok(false));
        assert_eq!(
            parse_extension_input(cbor_int!(1)),
            Err(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)
        );
        let (k, v) = encode_extension_output(true);
        assert_eq!(k, cbor_text!("pinComplexityPolicy"));
        assert_eq!(v, cbor_bool!(true));
    }
}
