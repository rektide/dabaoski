//! Micro-App 4: **Passkey Vault & `ClientPIN` v2 Manager** (`dabaoski-app-creds`).
//!
//! Guided by **Donny** (`donny.svg` cradling the bowling ball): enrolls new ES256 / ES384
//! passkeys (with optional `credProtect` levels 1..3 and `hmac-secret` WebAuthn PRF),
//! enumerates discoverable credentials via `CredentialManagement` (`0x0A`), verifies
//! assertions and deletes keys, and manages `ClientPIN` v2 + `alwaysUv`.

use dabaoski_assets::{DabaoskiPalette, Persona, type_};
use dabaoski_client::ctap::{COSE_ALG_ES256, COSE_ALG_ES384, cose_alg_label};
use rune::{El, ScrollSpec, col, row, spacer, text};

use crate::UiShellState;
use crate::widgets::{CardMeta, Tone, badge, btn, card_shell, card_shell_from_meta, text_field};

pub fn view_card_meta(s: &UiShellState) -> CardMeta {
    let snap = &s.session.snapshot;
    let retries_str = match snap.pin_retries {
        Some(r) => r.to_string(),
        None => "n/a".to_string(),
    };
    CardMeta {
        card_key: "card-creds",
        title: "Passkey Vault & ClientPIN v2",
        subtitle: format!("{} stored · retries={retries_str}", snap.existing_rk_count),
        persona: Persona::Donny,
        badge_key: "card-creds-cnt",
        badge_label: format!("{} RKs", snap.credentials.len()),
        badge_tone: Tone::Amber,
    }
}

pub fn view_card_body<S: 'static>(
    s: &UiShellState,
    lens: fn(&mut S) -> &mut UiShellState,
) -> El {
    let p = DabaoskiPalette::dark();
    let snap = &s.session.snapshot;

    let mut list = col().w_full().gap(4.0);
    if snap.credentials.is_empty() {
        list = list.child(
            text("No enumerated passkeys yet — click + Make ES384 or Enumerate.")
                .font(type_::CAPTION)
                .color(p.text_muted),
        );
    } else {
        for (i, cred) in snap.credentials.iter().take(3).enumerate() {
            let rp_copy = cred.rp_id.clone();
            let cid_copy = cred.cred_id.clone();
            let cid_del = cred.cred_id.clone();
            list = list.child(
                row()
                    .key(format!("card-cred-{i}"))
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .gap(6.0)
                    .center_y()
                    .radius(7.0)
                    .fill(p.bg_deep)
                    .border(1.0, p.border)
                    .child(
                        col()
                            .shrink()
                            .min_w(0.0)
                            .items_start()
                            .child(
                                text(format!("{} · {}", cred.rp_id, cred.user_name))
                                    .font(type_::CAPTION)
                                    .color(p.text)
                                    .max_w_full()
                                    .truncate(),
                            )
                            .child(
                                text(format!(
                                    "{} · prot={} · {}…",
                                    cose_alg_label(cred.cose_alg),
                                    cred.cred_protect,
                                    &cred.cred_id_hex[..10.min(cred.cred_id_hex.len())]
                                ))
                                .font(type_::MONO_CAPTION)
                                .color(p.text_muted)
                                .max_w_full()
                                .truncate(),
                            ),
                    )
                    .child(spacer())
                    .child(btn(
                        format!("card-cred-assert-{i}"),
                        "Assert",
                        Tone::Teal,
                        true,
                        move |root: &mut S| {
                            let st = lens(root);
                            let pin = st.effective_pin();
                            if let Err(e) = st.session.assert_passkey(
                                &rp_copy,
                                Some(&cid_copy),
                                None,
                                None,
                                false,
                                pin.as_deref(),
                            ) {
                                st.session.snapshot.last_status_banner = e;
                            }
                        },
                    ))
                    .child(btn(
                        format!("card-cred-del-{i}"),
                        "×",
                        Tone::Danger,
                        true,
                        move |root: &mut S| {
                            let st = lens(root);
                            if let Some(pin) = st.effective_pin() {
                                if let Err(e) = st.session.delete_credential(&pin, &cid_del) {
                                    st.session.snapshot.last_status_banner = e;
                                }
                            } else {
                                st.session.snapshot.last_status_banner =
                                    "Set or enter ClientPIN v2 to delete credentials".to_string();
                            }
                        },
                    )),
            );
        }
    }

    col()
        .w_full()
        .gap(7.0)
        .child(list)
        .child(
            row()
                .flex_wrap()
                .gap(5.0)
                .child(btn("card-make-es384", "+ Make ES384", Tone::Primary, true, move |root: &mut S| {
                    lens(root).enroll_from_form();
                }))
                .child(btn("card-set-demo-pin", "Ensure PIN 123456", Tone::Amber, true, move |root: &mut S| {
                    let st = lens(root);
                    match st.session.ensure_demo_pin("123456") {
                        Ok(p) => {
                            st.pin_input = rune::TextEdit::new(p.clone());
                            let _ = st.session.refresh_credentials(&p);
                        }
                        Err(e) => st.session.snapshot.last_status_banner = e,
                    }
                }))
                .child(btn("card-enum-creds", "Enumerate", Tone::Neutral, true, move |root: &mut S| {
                    lens(root).enumerate_with_form_pin();
                })),
        )
}

pub fn view_card<S: 'static>(
    s: &UiShellState,
    lens: fn(&mut S) -> &mut UiShellState,
) -> El {
    let meta = view_card_meta(s);
    let body = view_card_body(s, lens);
    card_shell_from_meta(&meta, s.art.as_ref(), s.cut_style, true, body)
}

pub fn view_full<S: 'static>(
    s: &UiShellState,
    lens: fn(&mut S) -> &mut UiShellState,
) -> El {
    let p = DabaoskiPalette::dark();
    let snap = &s.session.snapshot;

    let pin_bar = row()
        .w_full()
        .padding(10.0)
        .flex_wrap()
        .gap(10.0)
        .center_y()
        .radius(10.0)
        .fill(p.bg_deep)
        .border(1.0, p.border)
        .child(text_field(
            "pin-cur-input",
            "Active / Current PIN",
            &s.pin_input,
            160.0,
            move |root: &mut S| &mut lens(root).pin_input,
        ))
        .child(text_field(
            "pin-new-input",
            "New PIN (set or change)",
            &s.new_pin_input,
            160.0,
            move |root: &mut S| &mut lens(root).new_pin_input,
        ))
        .child(btn("full-apply-pin", "Set / Change PIN v2", Tone::Amber, false, move |root: &mut S| {
            lens(root).apply_pin_change();
        }))
        .child(btn("full-enum-btn", "Enumerate RKs (0x0A)", Tone::Teal, false, move |root: &mut S| {
            lens(root).enumerate_with_form_pin();
        }))
        .child(btn("full-toggle-uv", "Toggle alwaysUv (0x0D)", Tone::Neutral, false, move |root: &mut S| {
            let st = lens(root);
            if let Some(pin) = st.effective_pin() {
                if let Err(e) = st.session.toggle_always_uv(&pin) {
                    st.session.snapshot.last_status_banner = e;
                }
            } else {
                st.session.snapshot.last_status_banner = "Enter PIN first for AuthenticatorConfig".to_string();
            }
        }));

    let enroll_bar = row()
        .w_full()
        .padding(10.0)
        .flex_wrap()
        .gap(10.0)
        .center_y()
        .radius(10.0)
        .fill(p.bg_deep)
        .border(1.0, p.border)
        .child(text_field(
            "enroll-rp-input",
            "Relying Party ID (rp.id)",
            &s.rp_id_input,
            200.0,
            move |root: &mut S| &mut lens(root).rp_id_input,
        ))
        .child(text_field(
            "enroll-user-input",
            "User Account (user.name)",
            &s.user_name_input,
            190.0,
            move |root: &mut S| &mut lens(root).user_name_input,
        ))
        .child(btn(
            "enroll-alg-toggle",
            if s.selected_cose_alg == COSE_ALG_ES384 {
                "Alg: ES384 (P-384)"
            } else {
                "Alg: ES256 (P-256)"
            },
            Tone::Teal,
            false,
            move |root: &mut S| {
                let st = lens(root);
                st.selected_cose_alg = if st.selected_cose_alg == COSE_ALG_ES384 {
                    COSE_ALG_ES256
                } else {
                    COSE_ALG_ES384
                };
            },
        ))
        .child(btn(
            "enroll-prot-cycle",
            format!("credProtect={}", s.selected_cred_protect),
            Tone::Neutral,
            false,
            move |root: &mut S| {
                let st = lens(root);
                st.selected_cred_protect = (st.selected_cred_protect % 3) + 1;
            },
        ))
        .child(btn(
            "enroll-prf-toggle",
            if s.enroll_hmac_secret { "PRF: ON" } else { "PRF: OFF" },
            if s.enroll_hmac_secret { Tone::Green } else { Tone::Neutral },
            false,
            move |root: &mut S| {
                let st = lens(root);
                st.enroll_hmac_secret = !st.enroll_hmac_secret;
            },
        ))
        .child(btn("enroll-submit-btn", "+ Register Discoverable Passkey", Tone::Primary, false, move |root: &mut S| {
            lens(root).enroll_from_form();
        }));

    let mut rows = col().w_full().items_start().gap(6.0);
    if snap.credentials.is_empty() {
        rows = rows.child(
            text("No discoverable credentials listed yet. Register a passkey above or click Enumerate RKs (0x0A) with your PIN.")
                .font(type_::BODY)
                .color(p.text_muted),
        );
    } else {
        for (idx, cred) in snap.credentials.iter().enumerate() {
            let rp_a = cred.rp_id.clone();
            let cid_a = cred.cred_id.clone();
            let cid_prf = cred.cred_id.clone();
            let rp_prf = cred.rp_id.clone();
            let cid_d = cred.cred_id.clone();
            rows = rows.child(
                row()
                    .key(format!("full-cred-row-{idx}"))
                    .w_full()
                    .padding(10.0)
                    .gap(10.0)
                    .center_y()
                    .radius(10.0)
                    .fill(p.bg_deep)
                    .border(1.0, p.border)
                    .child(
                        col()
                            .shrink()
                            .min_w(0.0)
                            .items_start()
                            .gap(3.0)
                            .child(
                                text(format!("{}  ·  {}", cred.rp_id, cred.user_name))
                                    .font(type_::LABEL)
                                    .color(p.text),
                            )
                            .child(
                                text(format!(
                                    "{} · credProtect={} · id={}",
                                    cose_alg_label(cred.cose_alg),
                                    cred.cred_protect,
                                    &cred.cred_id_hex[..32.min(cred.cred_id_hex.len())]
                                ))
                                .font(type_::MONO_CAPTION)
                                .color(p.text_muted),
                            ),
                    )
                    .child(spacer())
                    .child(btn(
                        format!("full-cred-assert-{idx}"),
                        "GetAssertion",
                        Tone::Teal,
                        true,
                        move |root: &mut S| {
                            let st = lens(root);
                            let pin = st.effective_pin();
                            if let Err(e) = st.session.assert_passkey(
                                &rp_a,
                                Some(&cid_a),
                                None,
                                None,
                                false,
                                pin.as_deref(),
                            ) {
                                st.session.snapshot.last_status_banner = e;
                            }
                        },
                    ))
                    .child(btn(
                        format!("full-cred-prf-{idx}"),
                        "Derive PRF (32B)",
                        Tone::Amber,
                        true,
                        move |root: &mut S| {
                            let st = lens(root);
                            let pin = st.effective_pin();
                            let salt = [0x42u8; 32];
                            match st.session.assert_passkey(
                                &rp_prf,
                                Some(&cid_prf),
                                None,
                                Some(&salt),
                                false,
                                pin.as_deref(),
                            ) {
                                Ok(rep) => {
                                    if let Some(hex) = rep.hmac_secret_hex {
                                        st.session.snapshot.last_status_banner =
                                            format!("PRF hmac-secret: {}…", &hex[..24.min(hex.len())]);
                                    }
                                }
                                Err(e) => st.session.snapshot.last_status_banner = e,
                            }
                        },
                    ))
                    .child(btn(
                        format!("full-cred-del-{idx}"),
                        "Delete",
                        Tone::Danger,
                        true,
                        move |root: &mut S| {
                            let st = lens(root);
                            if let Some(pin) = st.effective_pin() {
                                if let Err(e) = st.session.delete_credential(&pin, &cid_d) {
                                    st.session.snapshot.last_status_banner = e;
                                }
                            } else {
                                st.session.snapshot.last_status_banner =
                                    "Enter ClientPIN v2 above to delete credentials".to_string();
                            }
                        },
                    )),
            );
        }
    }

    let body = col()
        .w_full()
        .min_h(0.0)
        .gap(10.0)
        .child(pin_bar)
        .child(enroll_bar)
        .child(
            col()
                .key("creds-scroll")
                .w_full()
                .h(260.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows),
        );

    let retries_str = match snap.pin_retries {
        Some(r) => r.to_string(),
        None => "n/a".to_string(),
    };

    card_shell(
        "full-creds",
        "Discoverable Passkey Vault, WebAuthn PRF & ClientPIN v2 Manager",
        format!(
            "{} resident keys stored · {} slots free · PIN retries={retries_str}",
            snap.existing_rk_count, snap.remaining_rk_count
        ),
        s.art.as_ref(),
        Persona::Donny,
        s.cut_style,
        false,
        Some(badge(
            "full-pin-status",
            if snap.pin_configured { "PIN v2 ACTIVE" } else { "NO PIN SET" },
            if snap.pin_configured { Tone::Green } else { Tone::Neutral },
        )),
        body,
    )
}
