//! CTAP 2.2 Section 12.9: Third-Party Payment Authentication (`thirdPartyPayment`).
//!
//! Supports W3C Secure Payment Confirmation (SPC) by allowing a Relying Party to mark
//! a credential (discoverable OR non-discoverable) as `thirdPartyPayment`-enabled at
//! `authenticatorMakeCredential` time and querying that flag at `authenticatorGetAssertion`
//! time.
//!
//! ## Wire Format (CTAP 2.2 Section 12.9)
//! - Extension identifier: `"thirdPartyPayment"`
//! - `MakeCredential` extension input: `"thirdPartyPayment": bool`
//! - `MakeCredential` extension output: **None**
//! - `GetAssertion` extension input: `"thirdPartyPayment": bool`
//! - `GetAssertion` extension output: when requested, `"thirdPartyPayment": true` if the
//!   credential was created with `thirdPartyPayment: true`, otherwise `"thirdPartyPayment": false`.

use core::convert::TryFrom;
use opensk::ctap::status_code::{Ctap2StatusCode, CtapResult};
use sk_cbor as cbor;
use sk_cbor::{cbor_bool, cbor_text, destructure_cbor_map};

/// CTAP 2.2 Section 12.9 extension identifier (`thirdPartyPayment`).
pub const THIRD_PARTY_PAYMENT_EXTENSION_ID: &str = "thirdPartyPayment";

/// Parsed CBOR input for the `thirdPartyPayment` extension (`MakeCredential` or `GetAssertion`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThirdPartyPaymentInput {
    /// Boolean value supplied under `"thirdPartyPayment"`.
    pub enabled: bool,
}

impl ThirdPartyPaymentInput {
    /// Validate this input during `authenticatorMakeCredential` and derive the
    /// persisted [`ThirdPartyPaymentFlag`].
    ///
    /// Per CTAP 2.2 Section 12.9:
    /// - Authenticators **MUST** support `thirdPartyPayment` for both discoverable (`rk = true`)
    ///   and non-discoverable (`rk = false`) credentials.
    /// - Interacts cleanly with both `uv = true` and `uv = false` without introducing
    ///   spurious CTAP option conflicts (SPC client platforms enforce UV policy separately).
    pub const fn validate_for_make_credential(
        self,
        _rk: bool,
        _uv: bool,
    ) -> CtapResult<ThirdPartyPaymentFlag> {
        Ok(ThirdPartyPaymentFlag(self.enabled))
    }

    /// Parse an optional `"thirdPartyPayment"` entry from a `MakeCredential` or `GetAssertion`
    /// CBOR `extensions` map.
    ///
    /// - Key absent -> `Ok(None)`
    /// - Key present with CBOR bool -> `Ok(Some(ThirdPartyPaymentInput { enabled }))`
    /// - Key present with non-bool -> `Err(CTAP2_ERR_CBOR_UNEXPECTED_TYPE)`
    pub fn parse_from_extensions_map(
        extensions_cbor: cbor::Value,
    ) -> CtapResult<Option<Self>> {
        let map = extensions_cbor
            .extract_map()
            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
        destructure_cbor_map! {
            let {
                "thirdPartyPayment" => flag,
            } = map;
        }
        flag.map(Self::try_from).transpose()
    }
}

impl TryFrom<cbor::Value> for ThirdPartyPaymentInput {
    type Error = Ctap2StatusCode;

    fn try_from(cbor_value: cbor::Value) -> CtapResult<Self> {
        let enabled = cbor_value
            .extract_bool()
            .ok_or(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)?;
        Ok(Self { enabled })
    }
}

impl From<ThirdPartyPaymentInput> for cbor::Value {
    fn from(input: ThirdPartyPaymentInput) -> Self {
        cbor_bool!(input.enabled)
    }
}

/// Persisted per-credential `thirdPartyPayment` state (stored in both discoverable
/// `PublicKeyCredentialSource` and non-discoverable wrapped `CredentialSource`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThirdPartyPaymentFlag(pub bool);

impl ThirdPartyPaymentFlag {
    /// Returns `true` if the credential is third-party payment enabled.
    pub const fn is_enabled(self) -> bool {
        self.0
    }

    /// CTAP 2.2 Section 12.9 `authenticatorMakeCredential` extension output: always `None`.
    pub const fn make_credential_extension_output(self) -> Option<(cbor::Value, cbor::Value)> {
        None
    }

    /// CTAP 2.2 Section 12.9 `authenticatorGetAssertion` extension output.
    ///
    /// When the platform requests `"thirdPartyPayment": true`, returns
    /// `Some(("thirdPartyPayment", self.0))` (i.e. `true` if the credential was created
    /// with `thirdPartyPayment: true`, else `false`). When not requested (or `false`),
    /// returns `None`.
    pub fn get_assertion_extension_output(
        self,
        request: Option<ThirdPartyPaymentInput>,
    ) -> Option<(cbor::Value, cbor::Value)> {
        match request {
            Some(ThirdPartyPaymentInput { enabled: true }) => Some((
                cbor_text!(THIRD_PARTY_PAYMENT_EXTENSION_ID),
                cbor_bool!(self.0),
            )),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sk_cbor::{cbor_int, cbor_map};

    #[test]
    fn parses_boolean_and_rejects_non_boolean() {
        assert_eq!(
            ThirdPartyPaymentInput::try_from(cbor_bool!(true)),
            Ok(ThirdPartyPaymentInput { enabled: true })
        );
        assert_eq!(
            ThirdPartyPaymentInput::try_from(cbor_bool!(false)),
            Ok(ThirdPartyPaymentInput { enabled: false })
        );
        assert_eq!(
            ThirdPartyPaymentInput::try_from(cbor_int!(1)),
            Err(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)
        );
        assert_eq!(
            ThirdPartyPaymentInput::try_from(cbor_text!("true")),
            Err(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)
        );
    }

    #[test]
    fn parses_from_extensions_map_and_handles_missing_key() {
        let with_true = cbor_map! {
            "hmac-secret" => cbor_bool!(true),
            "thirdPartyPayment" => cbor_bool!(true),
        };
        assert_eq!(
            ThirdPartyPaymentInput::parse_from_extensions_map(with_true),
            Ok(Some(ThirdPartyPaymentInput { enabled: true }))
        );

        let absent = cbor_map! {
            "hmac-secret" => cbor_bool!(true),
        };
        assert_eq!(
            ThirdPartyPaymentInput::parse_from_extensions_map(absent),
            Ok(None)
        );

        let wrong_type = cbor_map! {
            "thirdPartyPayment" => cbor_int!(0),
        };
        assert_eq!(
            ThirdPartyPaymentInput::parse_from_extensions_map(wrong_type),
            Err(Ctap2StatusCode::CTAP2_ERR_CBOR_UNEXPECTED_TYPE)
        );
    }

    #[test]
    fn credential_flag_works_for_all_rk_uv_combinations_and_outputs() {
        let input_true = ThirdPartyPaymentInput { enabled: true };
        let input_false = ThirdPartyPaymentInput { enabled: false };

        for rk in [false, true] {
            for uv in [false, true] {
                let flag = input_true.validate_for_make_credential(rk, uv).unwrap();
                assert!(flag.is_enabled());
                assert!(flag.make_credential_extension_output().is_none());
                assert_eq!(
                    flag.get_assertion_extension_output(Some(input_true)),
                    Some((cbor_text!("thirdPartyPayment"), cbor_bool!(true)))
                );
                assert_eq!(flag.get_assertion_extension_output(None), None);
                assert_eq!(flag.get_assertion_extension_output(Some(input_false)), None);

                let disabled_flag = input_false.validate_for_make_credential(rk, uv).unwrap();
                assert!(!disabled_flag.is_enabled());
                assert_eq!(
                    disabled_flag.get_assertion_extension_output(Some(input_true)),
                    Some((cbor_text!("thirdPartyPayment"), cbor_bool!(false)))
                );
            }
        }
    }
}
