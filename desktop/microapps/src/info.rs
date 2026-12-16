//! Micro-App 3: **CTAP 2.1/2.2 `GetInfo` & Baochip Vendor `0x40`/`0x42` Diagnostics** (`dabaoski-app-info`).

use dabaoski_assets::{DabaoskiPalette, Persona, type_};
use dabaoski_vendor::raw_sign::RawSignAlgorithm;
use rune::{El, col, el, row, text};

use crate::UiShellState;
use crate::widgets::{
    CardMeta, Tone, badge, btn, card_shell, card_shell_from_meta, kv_pill, kv_pill_mono,
    meter_bar, text_field,
};

pub fn view_card_meta(s: &UiShellState) -> CardMeta {
    let snap = &s.session.snapshot;
    let fw = snap
        .vendor_telemetry
        .as_ref()
        .map(|v| v.report.firmware_version.as_str())
        .unwrap_or("dabaoski-0.1.0");
    CardMeta {
        card_key: "card-ctap-info",
        title: "CTAP2 & Vendor 0x40 RRAM",
        subtitle: format!("{fw} · {}", snap.ctap_transport),
        persona: Persona::Walter,
        badge_key: "card-pin-flag",
        badge_label: if snap.pin_configured {
            "PIN SET".to_string()
        } else {
            "NO PIN".to_string()
        },
        badge_tone: if snap.pin_configured {
            Tone::Green
        } else {
            Tone::Neutral
        },
    }
}

pub fn view_card_body<S: 'static>(
    s: &UiShellState,
    lens: fn(&mut S) -> &mut UiShellState,
) -> El {
    let p = DabaoskiPalette::dark();
    let snap = &s.session.snapshot;
    let total_rks = (snap.existing_rk_count + snap.remaining_rk_count).max(1);
    let rk_frac = (snap.existing_rk_count as f32) / (total_rks as f32);

    let aaguid = snap
        .ctap_info
        .as_ref()
        .map(|i| i.aaguid_uuid.as_str())
        .unwrap_or("unqueried");
    let kv_count = snap
        .vendor_telemetry
        .as_ref()
        .map(|v| v.report.total_kv_entries)
        .unwrap_or(0);

    let mut versions_row = row().flex_wrap().gap(5.0);
    if let Some(info) = &snap.ctap_info {
        for v in &info.versions {
            versions_row = versions_row.child(badge(format!("card-ver-{v}"), v.clone(), Tone::Teal));
        }
        for alg in &info.algorithms {
            versions_row =
                versions_row.child(badge(format!("card-alg-{alg}"), alg.clone(), Tone::Neutral));
        }
    }

    col()
        .w_full()
        .items_start()
        .gap(7.0)
        .child(
            text(format!("AAGUID: {aaguid}"))
                .font(type_::MONO_CAPTION)
                .color(p.text_secondary)
                .max_w_full()
                .truncate(),
        )
        .child(versions_row)
        .child(meter_bar("card-rk-meter", rk_frac, p.wink_vermilion, 8.0))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(5.0)
                .justify_between()
                .center_y()
                .child(
                    text(format!(
                        "44 KiB RRAM: {}/{} RKs · {} KV entries",
                        snap.existing_rk_count, total_rks, kv_count
                    ))
                    .font(type_::CAPTION)
                    .color(p.text_muted),
                )
                .child(
                    row()
                        .gap(5.0)
                        .child(btn("card-info-refresh", "Refresh", Tone::Neutral, true, move |root: &mut S| {
                            let st = lens(root);
                            let _ = st.session.refresh_ctap_info();
                            let _ = st.session.refresh_vendor_telemetry();
                        }))
                        .child(btn("card-info-ping", "HID Ping", Tone::Teal, true, move |root: &mut S| {
                            let _ = lens(root).session.ctaphid_ping(b"omni-ping");
                        })),
                ),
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
    let total_rks = (snap.existing_rk_count + snap.remaining_rk_count).max(1);
    let rk_frac = (snap.existing_rk_count as f32) / (total_rks as f32);

    let mut caps_row = row().flex_wrap().gap(6.0);
    if let Some(vend) = &snap.vendor_telemetry {
        for cap in &vend.active_capability_names {
            caps_row = caps_row.child(badge(format!("vcap-{cap}"), *cap, Tone::Amber));
        }
    }

    let mut ext_row = row().flex_wrap().gap(6.0);
    let mut opt_row = row().flex_wrap().gap(6.0);
    if let Some(info) = &snap.ctap_info {
        for ext in &info.extensions {
            ext_row = ext_row.child(badge(format!("ext-{ext}"), ext.clone(), Tone::Teal));
        }
        for (opt, on) in &info.options {
            opt_row = opt_row.child(badge(
                format!("opt-{opt}"),
                format!("{opt}={on}"),
                if *on { Tone::Green } else { Tone::Neutral },
            ));
        }
    }

    let raw_sign_panel = col()
        .w_full()
        .items_start()
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .fill(p.bg_deep)
        .border(1.0, p.border)
        .child(
            text("Baochip Vendor 0x42 (VENDOR_CMD_RAW_SIGN) — Domain-Separated UP-Gated ECDSA")
                .font(type_::LABEL)
                .color(p.wink_gold),
        )
        .child(
            row()
                .flex_wrap()
                .gap(10.0)
                .center_y()
                .child(text_field(
                    "raw-domain-input",
                    "Application domain tag",
                    &s.raw_domain_tag,
                    210.0,
                    move |root: &mut S| &mut lens(root).raw_domain_tag,
                ))
                .child(text_field(
                    "raw-msg-input",
                    "Payload Message (hashed w/ SHA-256/384)",
                    &s.raw_message,
                    290.0,
                    move |root: &mut S| &mut lens(root).raw_message,
                ))
                .child(btn(
                    "run-raw-sign-btn",
                    "Enroll Key & Run 0x42 RawSign",
                    Tone::Primary,
                    false,
                    move |root: &mut S| {
                        lens(root).run_quick_raw_sign();
                    },
                )),
        )
        .child(if let Some(rs) = &snap.last_raw_sign {
            text(format!(
                "Last 0x42 Signature (alg={}, verified={}, {:.1} ms): {}…",
                rs.cose_alg,
                rs.verified,
                rs.elapsed_ms,
                &rs.signature_hex[..48.min(rs.signature_hex.len())]
            ))
            .font(type_::MONO_CAPTION)
            .color(if rs.verified { p.ok_green } else { p.err_red })
            .wrap()
        } else {
            text("Dabaoski signs the application tag and digest with a dedicated prefix to separate raw signatures from WebAuthn assertions.")
                .font(type_::CAPTION)
                .color(p.text_muted)
                .wrap()
        });

    let body = col()
        .w_full()
        .items_start()
        .gap(10.0)
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .child(kv_pill_mono(
                    "AAGUID",
                    snap.ctap_info
                        .as_ref()
                        .map(|i| i.aaguid_uuid.clone())
                        .unwrap_or_else(|| "-".to_string()),
                ))
                .child(kv_pill(
                    "Firmware",
                    snap.vendor_telemetry
                        .as_ref()
                        .map(|v| v.report.firmware_version.clone())
                        .unwrap_or_else(|| "-".to_string()),
                ))
                .child(kv_pill(
                    "RRAM KV Entries",
                    snap.vendor_telemetry
                        .as_ref()
                        .map(|v| v.report.total_kv_entries.to_string())
                        .unwrap_or_else(|| "0".to_string()),
                ))
                .child(kv_pill(
                    "LargeBlobs Cap",
                    snap.ctap_info
                        .as_ref()
                        .and_then(|i| i.max_large_blob_array)
                        .map(|n| format!("{n} B"))
                        .unwrap_or_else(|| "disabled".to_string()),
                ))
                .child(kv_pill(
                    "Min PIN Len",
                    snap.ctap_info
                        .as_ref()
                        .and_then(|i| i.min_pin_length)
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "4".to_string()),
                )),
        )
        .child(
            col()
                .w_full()
                .items_start()
                .gap(4.0)
                .child(
                    text(format!(
                        "Encrypted 44 KiB RRAM Discoverable Slot Budget: {} used / {} max ({} remaining)",
                        snap.existing_rk_count, total_rks, snap.remaining_rk_count
                    ))
                    .font(type_::CAPTION)
                    .color(p.text_secondary),
                )
                .child(meter_bar("full-rk-meter", rk_frac, p.wink_vermilion, 10.0)),
        )
        .child(text("Active Extensions (authenticatorGetInfo 0x04)").font(type_::CAPTION).color(p.text_muted))
        .child(ext_row)
        .child(text("Authenticator Options").font(type_::CAPTION).color(p.text_muted))
        .child(opt_row)
        .child(text("Baochip Vendor 0x40 Compiled Capability Bitflags").font(type_::CAPTION).color(p.text_muted))
        .child(caps_row)
        .child(raw_sign_panel)
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .child(btn("full-info-query", "Refresh GetInfo & Vendor 0x40", Tone::Teal, false, move |root: &mut S| {
                    let st = lens(root);
                    let _ = st.session.refresh_ctap_info();
                    let _ = st.session.refresh_vendor_telemetry();
                    let _ = st.session.refresh_pin_retries();
                }))
                .child(btn("full-hid-init", "Re-init CTAPHID CID", Tone::Neutral, false, move |root: &mut S| {
                    let _ = lens(root).session.ctaphid_init();
                }))
                .child(btn("full-hid-ping", "CTAPHID Echo Ping", Tone::Neutral, false, move |root: &mut S| {
                    let _ = lens(root).session.ctaphid_ping(b"walter-baochip-1x");
                }))
                .child(btn("full-sim-reboot", "Cycle RRAM Reboot", Tone::Amber, false, move |root: &mut S| {
                    let st = lens(root);
                    if let Ok(msg) = st.session.cycle_reboot_for_test() {
                        st.session.snapshot.last_status_banner = msg;
                    }
                })),
        );

    let _ = RawSignAlgorithm::Es256;
    let _ = el();

    card_shell(
        "full-ctap-info",
        "CTAP 2.1 / 2.2 Identity, 44 KiB RRAM Telemetry & Vendor 0x40..0x42",
        snap.ctap_transport.clone(),
        s.art.as_ref(),
        Persona::Walter,
        s.cut_style,
        false,
        Some(badge(
            "full-attest-mode",
            if snap
                .vendor_telemetry
                .as_ref()
                .is_some_and(|v| v.report.attestation_provisioned)
            {
                "BATCH ATTEST"
            } else {
                "SELF ATTEST"
            },
            Tone::Neutral,
        )),
        body,
    )
}
