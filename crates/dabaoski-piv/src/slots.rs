//! NIST SP 800-73 PIV slots, ECC/AES algorithms, Yubico-compatible PIN/touch
//! policies, standard data-object tags, and default CHUID/CCC/Discovery objects.

use alloc::vec::Vec;

use crate::tlv::{encode_tlv, push_tlv};

/// Standard NIST SP 800-73 PIV Application Identifier (AID) prefix (5 bytes).
pub const PIV_AID_PREFIX: &[u8] = &[0xA0, 0x00, 0x00, 0x03, 0x08];

/// Full 11-byte NIST SP 800-73 PIV AID (`A0 00 00 03 08 00 00 10 00 01 00`).
pub const PIV_AID_FULL: &[u8] = &[
    0xA0, 0x00, 0x00, 0x03, 0x08, 0x00, 0x00, 0x10, 0x00, 0x01, 0x00,
];

/// Touch-cache window in milliseconds for [`TouchPolicy::Cached`] (15 seconds,
/// matching YubiKey PIV specification).
pub const TOUCH_CACHE_WINDOW_MS: u64 = 15_000;

/// Standard NIST SP 800-73 PIV data object BER-TLV tags.
pub const OBJ_CARD_CAPABILITY_CONTAINER: u32 = 0x5FC107;
pub const OBJ_CHUID: u32 = 0x5FC102;
pub const OBJ_DISCOVERY: u32 = 0x7E;
pub const OBJ_KEY_HISTORY: u32 = 0x5FC10C;
pub const OBJ_PRINTED_INFO: u32 = 0x5FC109;
pub const OBJ_CERT_9A: u32 = 0x5FC105;
pub const OBJ_CERT_9C: u32 = 0x5FC10A;
pub const OBJ_CERT_9D: u32 = 0x5FC10B;
pub const OBJ_CERT_9E: u32 = 0x5FC101;

/// Supported PIV key slots (NIST SP 800-73-4 Table 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PivSlot {
    /// `9A` — PIV Authentication (SSH, TLS client auth, system login).
    Authentication = 0x9A,
    /// `9B` — PIV Card Application Administration (AES-256 Management Key).
    CardManagement = 0x9B,
    /// `9C` — Digital Signature (code/document/Git signing; PIN always by default).
    Signature = 0x9C,
    /// `9D` — Key Management (ECDH encryption / `age` / S/MIME).
    KeyManagement = 0x9D,
    /// `9E` — Card Authentication (PIN-less physical/device authentication).
    CardAuth = 0x9E,
}

impl PivSlot {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x9A => Some(Self::Authentication),
            0x9B => Some(Self::CardManagement),
            0x9C => Some(Self::Signature),
            0x9D => Some(Self::KeyManagement),
            0x9E => Some(Self::CardAuth),
            _ => None,
        }
    }

    #[inline]
    pub const fn is_asymmetric(self) -> bool {
        !matches!(self, Self::CardManagement)
    }

    /// NIST SP 800-73 default PIN policy for this slot when `PinPolicy::Default` is requested.
    #[inline]
    pub const fn default_pin_policy(self) -> PinPolicy {
        match self {
            Self::Authentication | Self::KeyManagement => PinPolicy::Once,
            Self::Signature => PinPolicy::Always,
            Self::CardAuth | Self::CardManagement => PinPolicy::Never,
        }
    }

    /// Default touch policy for this slot when `TouchPolicy::Default` is requested.
    #[inline]
    pub const fn default_touch_policy(self) -> TouchPolicy {
        TouchPolicy::Never
    }

    /// Corresponding X.509 certificate data object tag (`None` for `9B`).
    #[inline]
    pub const fn cert_object_tag(self) -> Option<u32> {
        match self {
            Self::Authentication => Some(OBJ_CERT_9A),
            Self::Signature => Some(OBJ_CERT_9C),
            Self::KeyManagement => Some(OBJ_CERT_9D),
            Self::CardAuth => Some(OBJ_CERT_9E),
            Self::CardManagement => None,
        }
    }
}

/// Supported NIST SP 800-78-5 cryptographic algorithm identifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PivAlgorithm {
    /// `0x0C` — AES-256 (Card Management Key `9B`).
    Aes256 = 0x0C,
    /// `0x11` — NIST P-256 (`secp256r1` ECDSA & ECDH).
    EccP256 = 0x11,
    /// `0x14` — NIST P-384 (`secp384r1` ECDSA & ECDH).
    EccP384 = 0x14,
}

impl PivAlgorithm {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x0C => Some(Self::Aes256),
            0x11 => Some(Self::EccP256),
            0x14 => Some(Self::EccP384),
            _ => None,
        }
    }

    #[inline]
    pub const fn is_ecc(self) -> bool {
        matches!(self, Self::EccP256 | Self::EccP384)
    }

    /// Curve coordinate / scalar byte length (`32` for P-256, `48` for P-384).
    #[inline]
    pub const fn field_len(self) -> usize {
        match self {
            Self::EccP256 => 32,
            Self::EccP384 => 48,
            Self::Aes256 => 32,
        }
    }

    /// Uncompressed SEC1 public key byte length (`0x04 || X || Y`).
    #[inline]
    pub const fn sec1_pubkey_len(self) -> usize {
        match self {
            Self::EccP256 => 65,
            Self::EccP384 => 97,
            Self::Aes256 => 0,
        }
    }
}

/// Per-slot PIN policy (matches Yubico PIV `0xAA` tag values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PinPolicy {
    /// Use the slot's NIST SP 800-73 default policy.
    Default = 0x00,
    /// Never require PIN verification.
    Never = 0x01,
    /// Require PIN verification once per PIV selection session.
    Once = 0x02,
    /// Require fresh PIN verification immediately before every private-key operation.
    Always = 0x03,
}

impl PinPolicy {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x00 => Some(Self::Default),
            0x01 => Some(Self::Never),
            0x02 => Some(Self::Once),
            0x03 => Some(Self::Always),
            _ => None,
        }
    }

    pub const fn resolve(self, slot: PivSlot) -> Self {
        match self {
            Self::Default => slot.default_pin_policy(),
            other => other,
        }
    }
}

/// Per-slot physical touch policy (matches Yubico PIV `0xAB` tag values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TouchPolicy {
    /// Use the slot's default policy (`Never`).
    Default = 0x00,
    /// Never require physical touch (`PB12`).
    Never = 0x01,
    /// Require physical touch on every private-key operation.
    Always = 0x02,
    /// Require physical touch, cached for [`TOUCH_CACHE_WINDOW_MS`] (15 s).
    Cached = 0x03,
}

impl TouchPolicy {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x00 => Some(Self::Default),
            0x01 => Some(Self::Never),
            0x02 => Some(Self::Always),
            0x03 => Some(Self::Cached),
            _ => None,
        }
    }

    pub const fn resolve(self, slot: PivSlot) -> Self {
        match self {
            Self::Default => slot.default_touch_policy(),
            other => other,
        }
    }
}

/// Build the NIST SP 800-73-4 PIV Application Property Template (returned on `SELECT`).
pub fn build_application_property_template() -> Vec<u8> {
    let mut inner = Vec::with_capacity(48);
    // 4F: AID suffix (`00 00 10 00 01 00`)
    push_tlv(&mut inner, 0x4F, &PIV_AID_FULL[5..]);
    // 79: Coexistent tag allocation authority (`4F 05 A0 00 00 03 08`)
    let authority = encode_tlv(0x4F, PIV_AID_PREFIX);
    push_tlv(&mut inner, 0x79, &authority);
    // 50: Application label
    push_tlv(&mut inner, 0x50, b"baosk-piv");
    // AC: Cryptographic algorithms supported (AES-256, ECC P-256, ECC P-384)
    let mut algs = Vec::with_capacity(9);
    push_tlv(&mut algs, 0x80, &[PivAlgorithm::Aes256 as u8]);
    push_tlv(&mut algs, 0x80, &[PivAlgorithm::EccP256 as u8]);
    push_tlv(&mut algs, 0x80, &[PivAlgorithm::EccP384 as u8]);
    push_tlv(&mut inner, 0xAC, &algs);
    encode_tlv(0x61, &inner)
}

/// Build a valid NIST SP 800-73-4 CHUID (`5FC102`) wrapped in tag `0x53`,
/// embedding a freshly generated 16-byte random GUID.
pub fn build_default_chuid(guid: &[u8; 16]) -> Vec<u8> {
    // Minimal well-formed 25-byte FASC-N (NIST SP 800-73-4 / OpenSC compatible)
    const DEFAULT_FASCN: [u8; 25] = [
        0xD4, 0xE7, 0x39, 0xDA, 0x73, 0x9C, 0xED, 0x39, 0xCE, 0x73, 0x9D, 0x83, 0x68, 0x58, 0x21,
        0x08, 0x42, 0x10, 0x84, 0x21, 0xC8, 0x42, 0x10, 0xC3, 0xEB,
    ];
    let mut inner = Vec::with_capacity(64);
    push_tlv(&mut inner, 0x30, &DEFAULT_FASCN);
    push_tlv(&mut inner, 0x34, guid);
    push_tlv(&mut inner, 0x35, b"20351231");
    push_tlv(&mut inner, 0x3E, &[]);
    push_tlv(&mut inner, 0xFE, &[]);
    encode_tlv(0x53, &inner)
}

/// Build a valid NIST SP 800-73-4 Card Capability Container (`5FC107`) wrapped in `0x53`.
pub fn build_default_ccc(card_id_rand: &[u8; 14]) -> Vec<u8> {
    let mut card_id = [0u8; 21];
    // GSI (0xF0): 0xA0 00 00 01 16 0xFF 0x02 || 14 random bytes
    card_id[..7].copy_from_slice(&[0xA0, 0x00, 0x00, 0x01, 0x16, 0xFF, 0x02]);
    card_id[7..].copy_from_slice(card_id_rand);

    let mut inner = Vec::with_capacity(64);
    push_tlv(&mut inner, 0xF0, &card_id);
    push_tlv(&mut inner, 0xF1, &[0x21]); // Card Identifier / Container version 2.1
    push_tlv(&mut inner, 0xF2, &[0x21]); // Grammar version 2.1
    push_tlv(&mut inner, 0xF3, &[]); // Applications CardURL
    push_tlv(&mut inner, 0xF4, &[0x00]); // PKCS#15
    push_tlv(&mut inner, 0xF5, &[0x10]); // Registered Data Model number
    push_tlv(&mut inner, 0xF6, &[]); // Access Control Rule Table
    push_tlv(&mut inner, 0xF7, &[]); // Card APDUs
    push_tlv(&mut inner, 0xFA, &[]); // Redirection Tag
    push_tlv(&mut inner, 0xFB, &[]); // Capability Tuples
    push_tlv(&mut inner, 0xFC, &[]); // Status Tuples
    push_tlv(&mut inner, 0xFD, &[]); // Next CCC
    push_tlv(&mut inner, 0xFE, &[]); // Error Detection Code
    encode_tlv(0x53, &inner)
}

/// Build the NIST SP 800-73-4 PIV Discovery Object (`0x7E`, returned directly without `0x53`).
pub fn build_default_discovery() -> Vec<u8> {
    let mut inner = Vec::with_capacity(20);
    // 4F: Full 11-byte PIV AID
    push_tlv(&mut inner, 0x4F, PIV_AID_FULL);
    // 5F2F: PIN Usage Policy (0x40 0x00 = PIV Application PIN primary; global PIN unused)
    push_tlv(&mut inner, 0x5F2F, &[0x40, 0x00]);
    encode_tlv(0x7E, &inner)
}

/// Build an empty NIST SP 800-73-4 Key History Object (`5FC10C`) wrapped in `0x53`.
pub fn build_default_key_history() -> Vec<u8> {
    let mut inner = Vec::with_capacity(16);
    push_tlv(&mut inner, 0xC1, &[0x00]); // 0 on-card retired keys
    push_tlv(&mut inner, 0xC2, &[0x00]); // 0 off-card retired keys
    push_tlv(&mut inner, 0xFE, &[]);
    encode_tlv(0x53, &inner)
}
