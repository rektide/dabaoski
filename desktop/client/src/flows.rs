//! Six whole end-to-end FIDO2 / CTAP 2.1 + 2.2 / Vendor / Postcard+COBS test-flows
//! executable from standalone micro-apps, the one-screen Omni app, the Tabbed Workbench,
//! or automated `cargo test` suites.

use std::time::Instant;

use dabaoski_signal::HostCmd;
use dabaoski_vendor::raw_sign::RawSignAlgorithm;
use opensk::ctap::status_code::Ctap2StatusCode;

use crate::DabaoskiSession;
use crate::ctap::{COSE_ALG_ES256, COSE_ALG_ES384};

/// Identifier for each of the 6 whole test-flows.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum TestFlowId {
    /// 1. Postcard+COBS Serial & CTAPHID Transport + Wink Smoke
    TransportAndWink,
    /// 2. Passkey Make + Verified ECDSA Assert (ES256 P-256 & ES384 P-384)
    PasskeyEs256Es384,
    /// 3. ClientPIN v2 ECDH, credProtect=3 & CredentialManagement Lifecycle
    PinV2AndCredMgmt,
    /// 4. WebAuthn PRF (`hmac-secret` 1 & 2 salts) + 32B `credBlob` Determinism
    HmacSecretPrfVault,
    /// 5. ChaCha20-Poly1305 Encrypted 44 KiB RRAM Reboot & Vendor `0x42` RawSign
    RramRebootAndRawSign,
    /// 6. Captouch Sample & `CTAPHID_CANCEL` Ceremony Disarm
    PresenceAndCancel,
}

impl TestFlowId {
    pub const ALL: [Self; 6] = [
        Self::TransportAndWink,
        Self::PasskeyEs256Es384,
        Self::PinV2AndCredMgmt,
        Self::HmacSecretPrfVault,
        Self::RramRebootAndRawSign,
        Self::PresenceAndCancel,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::TransportAndWink => "transport-wink",
            Self::PasskeyEs256Es384 => "passkey-es256-es384",
            Self::PinV2AndCredMgmt => "pin-cred-mgmt",
            Self::HmacSecretPrfVault => "hmac-prf-vault",
            Self::RramRebootAndRawSign => "rram-reboot-rawsign",
            Self::PresenceAndCancel => "presence-cancel",
        }
    }

    pub const fn short_title(self) -> &'static str {
        match self {
            Self::TransportAndWink => "1 · Transport & Wink Smoke",
            Self::PasskeyEs256Es384 => "2 · ES256 + ES384 Passkeys",
            Self::PinV2AndCredMgmt => "3 · PIN v2 & CredMgmt",
            Self::HmacSecretPrfVault => "4 · PRF hmac-secret & credBlob",
            Self::RramRebootAndRawSign => "5 · RRAM Reboot & RawSign 0x42",
            Self::PresenceAndCancel => "6 · Presence & Cancel",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::TransportAndWink => {
                "Postcard+COBS Ping/Status/Wink + CTAPHID INIT/PING/WINK + GetInfo & Vendor 0x44 cross-check"
            }
            Self::PasskeyEs256Es384 => {
                "Registers ES256 & ES384 passkeys, verifies P-256/P-384 ECDSA signatures and monotonic sign_count"
            }
            Self::PinV2AndCredMgmt => {
                "Establishes ClientPIN v2 ECDH, enrolls credProtect=3 RK, enumerates RPs/Creds, and deletes cleanly"
            }
            Self::HmacSecretPrfVault => {
                "Evaluates 1-salt (32B) & 2-salt (64B) WebAuthn PRF secrets + 32B credBlob and verifies determinism"
            }
            Self::RramRebootAndRawSign => {
                "Enrolls ES384 key, executes domain-separated Vendor 0x42 RawSign, reboots RRAM, and verifies survival"
            }
            Self::PresenceAndCancel => {
                "Samples captouch telemetry, triggers a presence prompt, and verifies clean CTAPHID_CANCEL disarm"
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct FlowStepResult {
    pub name: String,
    pub passed: bool,
    pub elapsed_ms: f64,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct FlowRunReport {
    pub flow_id: TestFlowId,
    pub passed: bool,
    pub total_ms: f64,
    pub steps: Vec<FlowStepResult>,
}

fn run_step<T>(
    steps: &mut Vec<FlowStepResult>,
    name: &str,
    f: impl FnOnce() -> Result<(T, String), String>,
) -> Option<T> {
    let t0 = Instant::now();
    match f() {
        Ok((val, detail)) => {
            steps.push(FlowStepResult {
                name: name.to_string(),
                passed: true,
                elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
                detail,
            });
            Some(val)
        }
        Err(err) => {
            steps.push(FlowStepResult {
                name: name.to_string(),
                passed: false,
                elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
                detail: err,
            });
            None
        }
    }
}

/// Execute one complete multi-step test-flow against `session` (updating live wire logs & state).
pub fn execute_test_flow(session: &mut DabaoskiSession, flow: TestFlowId) -> FlowRunReport {
    let t_flow = Instant::now();
    let mut steps = Vec::new();

    match flow {
        TestFlowId::TransportAndWink => {
            let _ = run_step(&mut steps, "Postcard+COBS Ping & Status", || {
                session.send_signal_cmd(HostCmd::Ping)?;
                session.send_signal_cmd(HostCmd::GetStatus)?;
                session.poll_signal();
                Ok((
                    (),
                    format!(
                        "mode={} lvl={} checks={}",
                        session.snapshot.presence_mode.as_str(),
                        session.snapshot.signal_level.as_str(),
                        session.snapshot.up_checks
                    ),
                ))
            });
            let _ = run_step(&mut steps, "Postcard+COBS Wink Burst", || {
                session.send_signal_cmd(HostCmd::Wink)?;
                session.poll_signal();
                Ok(((), "Postcard+COBS HostCmd::Wink acknowledged".to_string()))
            });
            let _ = run_step(&mut steps, "CTAPHID INIT + 3× PING", || {
                let init = session.ctaphid_init()?;
                let r0 = session.ctaphid_ping(b"Dabaoski-flow-0")?;
                let r1 = session.ctaphid_ping(b"Dabaoski-flow-1")?;
                let r2 = session.ctaphid_ping(b"Dabaoski-flow-2")?;
                Ok((
                    (),
                    format!(
                        "CID={:02x}{:02x}{:02x}{:02x} caps=0x{:02x} avg={:.2}ms",
                        init.cid[0],
                        init.cid[1],
                        init.cid[2],
                        init.cid[3],
                        init.capabilities,
                        (r0 + r1 + r2) / 3.0
                    ),
                ))
            });
            let _ = run_step(&mut steps, "CTAPHID WINK + GetInfo + Vendor 0x44", || {
                let wink_ms = session.ctaphid_wink()?;
                let info = session.refresh_ctap_info()?;
                let vend = session.refresh_vendor_telemetry()?;
                if info.aaguid_bytes != vend.report.aaguid {
                    return Err("GetInfo AAGUID != Vendor 0x44 AAGUID".to_string());
                }
                Ok((
                    (),
                    format!(
                        "wink={wink_ms:.1}ms fw={} aaguid={} rks={}/{}",
                        vend.report.firmware_version,
                        info.aaguid_uuid,
                        vend.report.stored_credential_count,
                        vend.report.max_resident_keys
                    ),
                ))
            });
        }

        TestFlowId::PasskeyEs256Es384 => {
            let pin = session.active_pin_or_none();
            if let Some(es256) = run_step(&mut steps, "MakeCredential ES256 (P-256)", || {
                let c = session.make_passkey(
                    "flow-es256.dabaoski.test",
                    "dude@dabaoski.test",
                    COSE_ALG_ES256,
                    true,
                    None,
                    false,
                    None,
                    pin.as_deref(),
                )?;
                Ok((
                    c.clone(),
                    format!("cred={}… ({}B)", &c.cred_id_hex[..16.min(c.cred_id_hex.len())], c.cred_id.len()),
                ))
            }) {
                let _ = run_step(&mut steps, "GetAssertion ×2 ES256 + ECDSA Verify", || {
                    let a1 = session.assert_passkey(
                        "flow-es256.dabaoski.test",
                        Some(&es256.cred_id),
                        Some((COSE_ALG_ES256, &es256.pub_x, &es256.pub_y)),
                        None,
                        false,
                        pin.as_deref(),
                    )?;
                    let a2 = session.assert_passkey(
                        "flow-es256.dabaoski.test",
                        Some(&es256.cred_id),
                        Some((COSE_ALG_ES256, &es256.pub_x, &es256.pub_y)),
                        None,
                        false,
                        pin.as_deref(),
                    )?;
                    if a1.signature_verified != Some(true) || a2.signature_verified != Some(true) {
                        return Err("P-256 ECDSA signature verification failed".to_string());
                    }
                    if a2.sign_count <= a1.sign_count {
                        return Err(format!(
                            "sign_count did not advance: {} -> {}",
                            a1.sign_count, a2.sign_count
                        ));
                    }
                    Ok((
                        (),
                        format!(
                            "P-256 DER verified ✓ sign_count {} -> {}",
                            a1.sign_count, a2.sign_count
                        ),
                    ))
                });
            }

            if let Some(es384) = run_step(&mut steps, "MakeCredential ES384 (P-384)", || {
                let c = session.make_passkey(
                    "flow-es384.dabaoski.test",
                    "walter@dabaoski.test",
                    COSE_ALG_ES384,
                    true,
                    None,
                    false,
                    None,
                    pin.as_deref(),
                )?;
                Ok((
                    c.clone(),
                    format!("cred={}… ({}B)", &c.cred_id_hex[..16.min(c.cred_id_hex.len())], c.cred_id.len()),
                ))
            }) {
                let _ = run_step(&mut steps, "GetAssertion ES384 + P-384 Verify", || {
                    let a = session.assert_passkey(
                        "flow-es384.dabaoski.test",
                        Some(&es384.cred_id),
                        Some((COSE_ALG_ES384, &es384.pub_x, &es384.pub_y)),
                        None,
                        false,
                        pin.as_deref(),
                    )?;
                    if a.signature_verified != Some(true) {
                        return Err("P-384 ECDSA signature verification failed".to_string());
                    }
                    Ok(((), format!("P-384 DER verified ✓ sign_count={}", a.sign_count)))
                });
            }
        }

        TestFlowId::PinV2AndCredMgmt => {
            let flow_pin = run_step(&mut steps, "Ensure ClientPIN v2 Configured", || {
                let pin = session.ensure_demo_pin("123456")?;
                let (retries, _) = session.refresh_pin_retries()?;
                Ok((pin, format!("ClientPIN v2 active (retries={retries})")))
            });

            if let Some(pin) = flow_pin
                && let Some(strict_cred) =
                    run_step(&mut steps, "Enroll credProtect=3 Discoverable RK", || {
                        let c = session.make_passkey(
                            "vault-cm.dabaoski.test",
                            "donny@dabaoski.test",
                            COSE_ALG_ES256,
                            true,
                            Some(3),
                            false,
                            None,
                            Some(&pin),
                        )?;
                        Ok((
                            c.clone(),
                            format!(
                                "credProtect=3 RK id={}…",
                                &c.cred_id_hex[..16.min(c.cred_id_hex.len())]
                            ),
                        ))
                    })
            {
                let _ = run_step(&mut steps, "Verify Unauthenticated Assertion Blocked", || {
                    let unauth = session.assert_passkey(
                        "vault-cm.dabaoski.test",
                        Some(&strict_cred.cred_id),
                        None,
                        None,
                        false,
                        None,
                    );
                    if unauth.is_ok() {
                        return Err("credProtect=3 credential allowed assertion without PIN!".to_string());
                    }
                    Ok(((), "Unauthenticated allowList rejected as required ✓".to_string()))
                });

                let _ = run_step(&mut steps, "Enumerate & Delete via CredMgmt (0x0A)", || {
                    let before = session.refresh_credentials(&pin)?;
                    let found = before
                        .credentials
                        .iter()
                        .any(|c| c.cred_id == strict_cred.cred_id && c.cred_protect == 3);
                    if !found {
                        return Err("enrolled credProtect=3 credential missing in enumerateCredentials".to_string());
                    }
                    session.delete_credential(&pin, &strict_cred.cred_id)?;
                    let after = session.refresh_credentials(&pin)?;
                    if after.credentials.iter().any(|c| c.cred_id == strict_cred.cred_id) {
                        return Err("deleted credential still returned!".to_string());
                    }
                    Ok((
                        (),
                        format!(
                            "enumerated & deleted cleanly (RKs {} -> {}, rem={})",
                            before.existing_rk_count,
                            after.existing_rk_count,
                            after.remaining_rk_count
                        ),
                    ))
                });
            }
        }

        TestFlowId::HmacSecretPrfVault => {
            let pin = run_step(&mut steps, "Prepare PIN v2 Session for PRF", || {
                let p = session.ensure_demo_pin("123456")?;
                Ok((p, "PIN v2 ready".to_string()))
            });
            let blob_expected = b"dabaoski-rug-ties-room-32-bytes!";
            if let Some(pin) = pin
                && let Some(prf_cred) =
                    run_step(&mut steps, "Enroll ES384 RK w/ hmac-secret + credBlob", || {
                        let c = session.make_passkey(
                            "prf-luks.dabaoski.test",
                            "dude-vault@dabaoski.test",
                            COSE_ALG_ES384,
                            true,
                            None,
                            true,
                            Some(blob_expected),
                            Some(&pin),
                        )?;
                        Ok((c, "hmac-secret + 32B credBlob enrolled".to_string()))
                    })
            {
                let salt1 = [0x11u8; 32];
                let salt2 = [0x22u8; 32];
                let mut two_salts = Vec::with_capacity(64);
                two_salts.extend_from_slice(&salt1);
                two_salts.extend_from_slice(&salt2);

                let _ = run_step(&mut steps, "Evaluate 1-Salt & 2-Salt PRF + Determinism", || {
                    let r1 = session.assert_passkey(
                        "prf-luks.dabaoski.test",
                        Some(&prf_cred.cred_id),
                        Some((COSE_ALG_ES384, &prf_cred.pub_x, &prf_cred.pub_y)),
                        Some(&salt1),
                        true,
                        Some(&pin),
                    )?;
                    let r2 = session.assert_passkey(
                        "prf-luks.dabaoski.test",
                        Some(&prf_cred.cred_id),
                        Some((COSE_ALG_ES384, &prf_cred.pub_x, &prf_cred.pub_y)),
                        Some(&two_salts),
                        true,
                        Some(&pin),
                    )?;
                    let out1 = r1
                        .hmac_secret_bytes
                        .ok_or_else(|| "missing 1-salt PRF output".to_string())?;
                    let out2 = r2
                        .hmac_secret_bytes
                        .ok_or_else(|| "missing 2-salt PRF output".to_string())?;
                    if out1.len() != 32 || out2.len() != 64 {
                        return Err("unexpected PRF output lengths".to_string());
                    }
                    if out2[..32] != out1[..] || out2[..32] == out2[32..64] {
                        return Err("PRF determinism or salt separation failed".to_string());
                    }
                    if r1.cred_blob.as_deref() != Some(blob_expected.as_slice()) {
                        return Err("32B credBlob mismatch".to_string());
                    }
                    let hex_preview = &r1.hmac_secret_hex.unwrap_or_default()[..16];
                    Ok(((), format!("PRF[0..8]={hex_preview}… deterministic ✓ credBlob ✓")))
                });
            }
        }

        TestFlowId::RramRebootAndRawSign => {
            let pin = session.active_pin_or_none();
            if let Some(cred) = run_step(&mut steps, "Enroll Persistent ES384 Key in RRAM", || {
                let c = session.make_passkey(
                    "reboot-rram.dabaoski.test",
                    "walter-rram@dabaoski.test",
                    COSE_ALG_ES384,
                    true,
                    None,
                    false,
                    None,
                    pin.as_deref(),
                )?;
                let vend = session.refresh_vendor_telemetry()?;
                Ok((
                    c,
                    format!(
                        "stored in encrypted 44 KiB RRAM (kv_entries={})",
                        vend.report.total_kv_entries
                    ),
                ))
            }) {
                let _ = run_step(&mut steps, "Vendor 0x42 Domain-Separated RawSign", || {
                    let raw = session.vendor_raw_sign(
                        &cred.cred_id,
                        RawSignAlgorithm::Es384,
                        "git-commit-v1",
                        b"tree 4b825dc642cb6eb9a060e54bf8d69288fbee4904",
                        Some("reboot-rram.dabaoski.test"),
                    )?;
                    if !raw.verified {
                        return Err("Vendor 0x42 RawSign P-384 verification failed".to_string());
                    }
                    Ok((
                        (),
                        format!(
                            "Raw signature for {} ({}B DER) verified ✓",
                            raw.domain_tag,
                            raw.signature_der.len()
                        ),
                    ))
                });

                let pre_assert = run_step(&mut steps, "Pre-Reboot Baseline Assertion", || {
                    let a = session.assert_passkey(
                        "reboot-rram.dabaoski.test",
                        Some(&cred.cred_id),
                        Some((COSE_ALG_ES384, &cred.pub_x, &cred.pub_y)),
                        None,
                        false,
                        pin.as_deref(),
                    )?;
                    Ok((a.sign_count, format!("pre-reboot sign_count={}", a.sign_count)))
                });

                if let Some(prev_count) = pre_assert {
                    let _ = run_step(&mut steps, "Reboot Authenticator & Verify RRAM Survival", || {
                        let note = session.cycle_reboot_for_test()?;
                        let post = session.assert_passkey(
                            "reboot-rram.dabaoski.test",
                            Some(&cred.cred_id),
                            Some((COSE_ALG_ES384, &cred.pub_x, &cred.pub_y)),
                            None,
                            false,
                            pin.as_deref(),
                        )?;
                        if post.signature_verified != Some(true) {
                            return Err("post-reboot ECDSA signature failed".to_string());
                        }
                        if post.sign_count <= prev_count {
                            return Err(format!(
                                "sign_count regressed across reboot: {prev_count} -> {}",
                                post.sign_count
                            ));
                        }
                        Ok((
                            (),
                            format!(
                                "{note}; post-reboot sign_count {prev_count} -> {} ✓",
                                post.sign_count
                            ),
                        ))
                    });
                }
            }
        }

        TestFlowId::PresenceAndCancel => {
            let _ = run_step(&mut steps, "Sample Captouch", || {
                session.send_signal_cmd(HostCmd::SampleCap)?;
                session.poll_signal();
                Ok((
                    (),
                    format!(
                        "PB{} raw={} base={} delta=+{} thr={}",
                        session.snapshot.cap_pin,
                        session.snapshot.cap_raw,
                        session.snapshot.cap_baseline,
                        session.snapshot.cap_delta,
                        session.snapshot.cap_threshold
                    ),
                ))
            });
            let _ = run_step(&mut steps, "AuthenticatorSelection & CTAPHID_CANCEL", || {
                let code = session.test_cancel_ceremony()?;
                if session.is_simulated()
                    && code != Ctap2StatusCode::CTAP2_ERR_KEEPALIVE_CANCEL as u8
                {
                    return Err(format!("expected KEEPALIVE_CANCEL (0x2d), got 0x{code:02x}"));
                }
                session.poll_signal();
                Ok((
                    (),
                    format!("clean cancel status 0x{code:02x} & presence check disarmed ✓"),
                ))
            });
        }
    }

    let passed = !steps.is_empty() && steps.iter().all(|s| s.passed);
    let report = FlowRunReport {
        flow_id: flow,
        passed,
        total_ms: t_flow.elapsed().as_secs_f64() * 1000.0,
        steps,
    };
    session.record_flow_report(report.clone());
    report
}
