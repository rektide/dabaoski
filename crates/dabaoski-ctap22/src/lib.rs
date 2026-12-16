//! Isolated `no_std + alloc` CTAP 2.2 capabilities for Dabaoski.
//!
//! Implements opt-in, composable CTAP 2.2 extensions and policies grounded in
//! the FIDO Alliance CTAP 2.2 specification while remaining completely decoupled
//! from upstream `opensk`'s command dispatch loop:
//!
//! - [`capabilities`]: CTAP 2.2 `authenticatorGetInfo` advertisement (`FIDO_2_2`,
//!   active extension identifiers, `pinComplexityPolicy`, `pinComplexityPolicyURL`,
//!   and `maxPINLength`) plus Section 9 mandatory-feature checks.
//! - [`hmac_secret_mc`] (`feature = "hmac-secret-mc"`): CTAP 2.2 Section 12.8
//!   `hmac-secret-mc` single-touch PRF derivation during `MakeCredential`, generic
//!   over [`opensk::api::crypto::Crypto`] (works identically with `SoftwareCrypto`
//!   and `dabaoski-crypto`'s isolated `VaultCrypto` / `RemoteCrypto`).
//! - [`pin_complexity`] (`feature = "pin-complexity"`): CTAP 2.2 Sections 6.5.1,
//!   7.5, and 12.6 Unicode-aware PIN complexity policy validation and CBOR helpers,
//!   with composable `pin-min-classes-2` and `pin-forbid-trivial` subfeatures.
//! - [`third_party_payment`] (`feature = "third-party-payment"`): CTAP 2.2
//!   Section 12.9 `thirdPartyPayment` (Secure Payment Confirmation) CBOR parsing
//!   and credential-flag validation.

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod capabilities;

#[cfg(feature = "hmac-secret-mc")]
pub mod hmac_secret_mc;

#[cfg(feature = "pin-complexity")]
pub mod pin_complexity;

#[cfg(feature = "third-party-payment")]
pub mod third_party_payment;

pub use capabilities::{Ctap22Capabilities, FIDO_2_2_VERSION};
