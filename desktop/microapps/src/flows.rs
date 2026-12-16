//! Micro-App 5: **Whole FIDO2 / CTAP 2.1 + 2.2 / Vendor Test-Flow Suite Runner** (`dabaoski-app-flows`).
//!
//! Runs 6 multi-step end-to-end verification ceremonies against live USB hardware or
//! the simulated 44 KiB encrypted-RRAM Dabao, recording sub-millisecond per-step timings
//! and cryptographic signature verification results.

use dabaoski_assets::{DabaoskiPalette, Persona, type_};
use dabaoski_client::flows::TestFlowId;
use rune::{Cursor, El, ScrollSpec, col, row, spacer, text};

use crate::UiShellState;
use crate::widgets::{CardMeta, Tone, badge, btn, card_shell, card_shell_from_meta};

pub fn view_card_meta(s: &UiShellState) -> CardMeta {
    let passed_cnt = s.session.snapshot.flow_reports.iter().filter(|r| r.passed).count();
    CardMeta {
        card_key: "card-flows",
        title: "Whole FIDO2 & RRAM Test-Flows",
        subtitle: "End-to-end CTAP 2.1/2.2, PRF, Vendor 0x42 & Reboot suite".to_string(),
        persona: Persona::Donny,
        badge_key: "card-flows-score",
        badge_label: format!("{passed_cnt}/6 PASS"),
        badge_tone: if passed_cnt == 6 { Tone::Green } else { Tone::Amber },
    }
}

pub fn view_card_body<S: 'static>(
    s: &UiShellState,
    lens: fn(&mut S) -> &mut UiShellState,
) -> El {
    let p = DabaoskiPalette::dark();
    let snap = &s.session.snapshot;

    let passed_cnt = snap.flow_reports.iter().filter(|r| r.passed).count();
    let total_ran = snap.flow_reports.len();

    let mut rows = col().w_full().gap(4.0);
    for flow in TestFlowId::ALL {
        let report = snap.flow_reports.iter().find(|r| r.flow_id == flow);
        let status_badge = match report {
            Some(r) if r.passed => badge(
                format!("card-flow-st-{}", flow.key()),
                format!("PASS {:.0}ms", r.total_ms),
                Tone::Green,
            ),
            Some(_) => badge(format!("card-flow-st-{}", flow.key()), "FAIL", Tone::Danger),
            None => badge(format!("card-flow-st-{}", flow.key()), "READY", Tone::Neutral),
        };
        rows = rows.child(
            row()
                .key(format!("card-flow-row-{}", flow.key()))
                .w_full()
                .px(7.0)
                .py(3.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(p.bg_deep)
                .border(1.0, p.border)
                .child(
                    text(flow.short_title())
                        .font(type_::CAPTION)
                        .color(p.text)
                        .shrink()
                        .truncate(),
                )
                .child(spacer())
                .child(status_badge)
                .child(btn(
                    format!("card-flow-run-{}", flow.key()),
                    "Run",
                    Tone::Primary,
                    true,
                    move |root: &mut S| {
                        let st = lens(root);
                        st.selected_flow = flow;
                        st.session.run_flow(flow);
                    },
                )),
        );
    }

    col()
        .w_full()
        .gap(6.0)
        .child(rows)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(6.0)
                .justify_between()
                .center_y()
                .child(
                    text(format!("Executed: {passed_cnt}/{total_ran} flows passing"))
                        .font(type_::CAPTION)
                        .color(p.text_muted),
                )
                .child(btn(
                    "card-run-all-flows",
                    "Run All 6 Test-Flows",
                    Tone::Amber,
                    true,
                    move |root: &mut S| {
                        lens(root).session.run_all_flows();
                    },
                )),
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

    let mut flow_list = col().w(360.0).gap(6.0);
    for flow in TestFlowId::ALL {
        let selected = s.selected_flow == flow;
        let report = snap.flow_reports.iter().find(|r| r.flow_id == flow);
        let pill = match report {
            Some(r) if r.passed => badge(
                format!("full-fl-st-{}", flow.key()),
                format!("PASS {:.1}ms", r.total_ms),
                Tone::Green,
            ),
            Some(_) => badge(format!("full-fl-st-{}", flow.key()), "FAIL", Tone::Danger),
            None => badge(format!("full-fl-st-{}", flow.key()), "IDLE", Tone::Neutral),
        };
        flow_list = flow_list.child(
            col()
                .key(format!("full-fl-card-{}", flow.key()))
                .w_full()
                .padding(10.0)
                .gap(5.0)
                .radius(10.0)
                .focusable(true)
                .cursor(Cursor::Pointer)
                .fill(if selected { p.bg_elevated } else { p.bg_deep })
                .hover(p.bg_hover)
                .press(p.wink_amber.alpha(0.18))
                .border(1.0, if selected { p.wink_amber } else { p.border })
                .on_press(move |root: &mut S| {
                    lens(root).selected_flow = flow;
                })
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(flow.short_title())
                                .font(type_::LABEL)
                                .color(p.text)
                                .shrink()
                                .truncate(),
                        )
                        .child(spacer())
                        .child(pill)
                        .child(btn(
                            format!("full-fl-go-{}", flow.key()),
                            "Run",
                            Tone::Primary,
                            true,
                            move |root: &mut S| {
                                let st = lens(root);
                                st.selected_flow = flow;
                                st.session.run_flow(flow);
                            },
                        )),
                )
                .child(
                    text(flow.description())
                        .font(type_::CAPTION)
                        .color(p.text_muted)
                        .wrap(),
                ),
        );
    }

    let detail_panel = {
        let active = s.selected_flow;
        let mut step_rows = col().w_full().gap(6.0);
        if let Some(rep) = snap.flow_reports.iter().find(|r| r.flow_id == active) {
            for (i, step) in rep.steps.iter().enumerate() {
                step_rows = step_rows.child(
                    col()
                        .key(format!("step-detail-{i}"))
                        .w_full()
                        .padding(10.0)
                        .gap(4.0)
                        .radius(8.0)
                        .fill(p.bg_card)
                        .border(1.0, if step.passed { p.ok_green.alpha(0.55) } else { p.err_red })
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(8.0)
                                .child(badge(
                                    format!("step-st-{i}"),
                                    if step.passed { "PASS" } else { "FAIL" },
                                    if step.passed { Tone::Green } else { Tone::Danger },
                                ))
                                .child(text(&step.name).font(type_::LABEL).color(p.text))
                                .child(spacer())
                                .child(
                                    text(format!("{:.2} ms", step.elapsed_ms))
                                        .font(type_::CAPTION)
                                        .color(p.wink_gold),
                                ),
                        )
                        .child(
                            text(&step.detail)
                                .font(type_::CAPTION)
                                .color(p.text_secondary)
                                .wrap(),
                        ),
                );
            }
        } else {
            step_rows = step_rows.child(
                text("Click Run on this test-flow (or Run All 6 Flows) to inspect per-step timings, CBOR replies, ECDSA verifications, and RRAM survival.")
                    .font(type_::BODY)
                    .color(p.text_muted)
                    .wrap(),
            );
        }

        col()
            .grow(1.0)
            .min_h(0.0)
            .padding(12.0)
            .gap(8.0)
            .radius(10.0)
            .fill(p.bg_deep)
            .border(1.0, p.border)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(text(active.short_title()).font(type_::HEADING).color(p.text))
                    .child(btn(
                        "detail-run-selected",
                        "Re-run Selected Flow",
                        Tone::Primary,
                        false,
                        move |root: &mut S| {
                            let st = lens(root);
                            let f = st.selected_flow;
                            st.session.run_flow(f);
                        },
                    )),
            )
            .child(text(active.description()).font(type_::CAPTION).color(p.text_muted).wrap())
            .child(
                col()
                    .key("flows-scroll")
                    .w_full()
                    .h(300.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(step_rows),
            )
    };

    let passed_cnt = snap.flow_reports.iter().filter(|r| r.passed).count();
    let body = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(6.0)
                .justify_between()
                .center_y()
                .child(
                    text("Executes full multi-ceremony test flows over Postcard+COBS + CTAPHID CBOR.")
                        .font(type_::CAPTION)
                        .color(p.text_secondary),
                )
                .child(btn(
                    "full-run-all-suite",
                    "Run All 6 Test-Flows Now",
                    Tone::Amber,
                    false,
                    move |root: &mut S| {
                        lens(root).session.run_all_flows();
                    },
                )),
        )
        .child(row().w_full().gap(12.0).child(flow_list).child(detail_panel));

    card_shell(
        "full-flows",
        "Whole FIDO2 / CTAP 2.1 + 2.2 / RRAM Verification Suite",
        format!("{passed_cnt}/6 flows verified on {}", snap.ctap_transport),
        s.art.as_ref(),
        Persona::Donny,
        s.cut_style,
        false,
        Some(badge(
            "full-flows-pill",
            format!("{passed_cnt}/6 PASS"),
            if passed_cnt == 6 { Tone::Green } else { Tone::Amber },
        )),
        body,
    )
}
