//! Micro-App 2: **PB12 Capacitive Touch Live Oscilloscope & Signal Level Tuner** (`dabaoski-app-captouch`).
//!
//! Guided by **Walter Sobchak** (`walter.svg` holding the Baochip-1x): plots rolling
//! `PB12` RC rise-time counts (`raw`, `baseline`, `baseline + threshold`), dials runtime
//! `SignalLevel` (`off` / `status` / `telemetry` / `tuning`), triggers one-shot `SampleCap`,
//! and provides a simulated `PB12 + GND` finger-bridge touch pad for offline ceremony testing.

use std::collections::VecDeque;

use dabaoski_assets::{DabaoskiPalette, Persona, type_};
use dabaoski_signal::{HostCmd, SignalLevel};
use rune::{El, LineCap, Shape, canvas_with, col, el, row, text};

use crate::UiShellState;
use crate::widgets::{
    CardMeta, Tone, badge, btn, card_shell, card_shell_from_meta, kv_pill, kv_pill_mono, meter_bar,
};

fn build_captouch_scope(
    history: VecDeque<u32>,
    baseline: u32,
    threshold: u32,
    touched: bool,
    height: f32,
) -> El {
    let p = DabaoskiPalette::dark();
    el().key("captouch-scope-box")
        .w_full()
        .h(height)
        .radius(10.0)
        .fill(p.bg_deep)
        .border(1.0, if touched { p.up_teal } else { p.border })
        .clip_rounded(10.0)
        .child(
            canvas_with(move |[w, h], _scale| {
                let mut shape = Shape::new();
                if w <= 4.0 || h <= 4.0 {
                    return shape;
                }
                let min_v = baseline.saturating_sub(6) as f32;
                let max_hist = history.iter().copied().max().unwrap_or(baseline + 16);
                let max_v = (baseline + threshold + 22).max(max_hist + 4) as f32;
                let span = (max_v - min_v).max(12.0);
                let map_y = |v: f32| -> f32 {
                    let norm = ((v - min_v) / span).clamp(0.0, 1.0);
                    (h - 6.0) - norm * (h - 12.0)
                };

                // Baseline reference line
                let y_base = map_y(baseline as f32);
                shape = shape.segment(
                    [4.0, y_base],
                    [w - 4.0, y_base],
                    1.0,
                    LineCap::Butt,
                    p.text_muted.alpha(0.45),
                );

                // Trigger threshold line (`baseline + threshold`)
                let y_thr = map_y((baseline + threshold) as f32);
                shape = shape.segment(
                    [4.0, y_thr],
                    [w - 4.0, y_thr],
                    1.5,
                    LineCap::Round,
                    p.wink_amber.alpha(0.75),
                );

                // Rolling PB12 raw waveform polyline
                if history.len() >= 2 {
                    let step_x = (w - 10.0) / (history.len().saturating_sub(1) as f32);
                    let pts: Vec<[f32; 2]> = history
                        .iter()
                        .enumerate()
                        .map(|(i, &val)| [5.0 + (i as f32) * step_x, map_y(val as f32)])
                        .collect();
                    let trace_col = if touched { p.up_teal } else { p.ok_green };
                    shape = shape.stroke(pts, 2.2, trace_col);
                }
                shape
            })
            .w_full()
            .h_full(),
        )
}

pub fn view_card_meta(s: &UiShellState) -> CardMeta {
    let snap = &s.session.snapshot;
    CardMeta {
        card_key: "card-captouch",
        title: "PB12 Captouch & Signal Dial",
        subtitle: format!(
            "level={}/{}",
            snap.signal_level.as_str(),
            snap.max_signal_level.as_str()
        ),
        persona: Persona::Walter,
        badge_key: "cap-touch-state",
        badge_label: if snap.cap_touched {
            "TOUCHED".to_string()
        } else {
            "IDLE".to_string()
        },
        badge_tone: if snap.cap_touched {
            Tone::Teal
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
    let frac = (snap.cap_delta as f32) / ((snap.cap_threshold.max(1) * 4) as f32);

    let mut level_chips = row().flex_wrap().gap(5.0);
    for lvl in [
        SignalLevel::Off,
        SignalLevel::Status,
        SignalLevel::Telemetry,
        SignalLevel::Tuning,
    ] {
        let active = snap.signal_level == lvl;
        level_chips = level_chips.child(btn(
            format!("card-lvl-{}", lvl.as_str()),
            lvl.as_str(),
            if active { Tone::Teal } else { Tone::Neutral },
            true,
            move |root: &mut S| {
                lens(root).send_signal_cmd(HostCmd::SetLevel(lvl));
            },
        ));
    }

    col()
        .w_full()
        .gap(7.0)
        .child(build_captouch_scope(
            snap.cap_history.clone(),
            snap.cap_baseline,
            snap.cap_threshold,
            snap.cap_touched,
            66.0,
        ))
        .child(meter_bar(
            "card-cap-bar",
            frac,
            if snap.cap_touched { p.up_teal } else { p.wink_amber },
            8.0,
        ))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(5.0)
                .justify_between()
                .center_y()
                .child(
                    text(format!(
                        "PB{} raw={} base={} Δ=+{} thr={}",
                        snap.cap_pin,
                        snap.cap_raw,
                        snap.cap_baseline,
                        snap.cap_delta,
                        snap.cap_threshold
                    ))
                    .font(type_::MONO_CAPTION)
                    .color(p.text_secondary),
                )
                .child(
                    row()
                        .gap(5.0)
                        .child(btn("card-cap-sample", "Sample", Tone::Neutral, true, move |root: &mut S| {
                            lens(root).send_signal_cmd(HostCmd::SampleCap);
                        }))
                        .child(
                            btn(
                                "card-cap-simtouch",
                                if snap.cap_touched { "Release PB12" } else { "Sim Touch PB12" },
                                if snap.cap_touched { Tone::Teal } else { Tone::Amber },
                                true,
                                move |root: &mut S| {
                                    let st = lens(root);
                                    let next = !st.session.snapshot.cap_touched;
                                    st.session.set_simulated_touch(next);
                                },
                            )
                            .min_w(108.0),
                        ),
                ),
        )
        .child(level_chips)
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
    let frac = (snap.cap_delta as f32) / ((snap.cap_threshold.max(1) * 4) as f32);

    let mut level_row = row().flex_wrap().gap(8.0);
    for lvl in [
        SignalLevel::Off,
        SignalLevel::Status,
        SignalLevel::Telemetry,
        SignalLevel::Tuning,
    ] {
        let active = snap.signal_level == lvl;
        level_row = level_row.child(btn(
            format!("full-lvl-{}", lvl.as_str()),
            format!("Level: {}", lvl.as_str()),
            if active { Tone::Teal } else { Tone::Neutral },
            false,
            move |root: &mut S| {
                lens(root).send_signal_cmd(HostCmd::SetLevel(lvl));
            },
        ));
    }

    let body = col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .child(kv_pill("Pad", format!("PB{} + GND (SE corner)", snap.cap_pin)))
                .child(kv_pill_mono("Raw Count", snap.cap_raw.to_string()))
                .child(kv_pill_mono("Baseline", snap.cap_baseline.to_string()))
                .child(kv_pill_mono("Delta", format!("+{}", snap.cap_delta)))
                .child(kv_pill_mono("Threshold", format!("≥ +{}", snap.cap_threshold))),
        )
        .child(build_captouch_scope(
            snap.cap_history.clone(),
            snap.cap_baseline,
            snap.cap_threshold,
            snap.cap_touched,
            156.0,
        ))
        .child(meter_bar(
            "full-cap-meter",
            frac,
            if snap.cap_touched { p.up_teal } else { p.wink_amber },
            12.0,
        ))
        .child(
            text("Yellow line = trigger threshold (baseline + threshold). Grey line = calibrated idle baseline. Bridging PB12 + GND on Dabao's SE corner provides both strong RC rise-time delta and an ESD ground path.")
                .font(type_::CAPTION)
                .color(p.text_muted)
                .wrap(),
        )
        .child(level_row)
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .child(btn("full-cap-oneshot", "One-Shot SampleCap", Tone::Primary, false, move |root: &mut S| {
                    lens(root).send_signal_cmd(HostCmd::SampleCap);
                }))
                .child(btn("full-cap-status", "Query Device Status", Tone::Neutral, false, move |root: &mut S| {
                    lens(root).send_signal_cmd(HostCmd::GetStatus);
                }))
                .child(btn(
                    "full-cap-touch",
                    if snap.cap_touched {
                        "Release Simulated PB12 Finger"
                    } else {
                        "Hold Simulated PB12 + GND Touch"
                    },
                    if snap.cap_touched { Tone::Teal } else { Tone::Amber },
                    false,
                    move |root: &mut S| {
                        let st = lens(root);
                        let next = !st.session.snapshot.cap_touched;
                        st.session.set_simulated_touch(next);
                    },
                )),
        );

    card_shell(
        "full-captouch",
        "BIO PB12 Capacitive Touch Oscilloscope & Runtime Signal Tuner",
        format!(
            "Runtime verbosity {}/{} over {}",
            snap.signal_level.as_str(),
            snap.max_signal_level.as_str(),
            snap.signal_backend.badge()
        ),
        s.art.as_ref(),
        Persona::Walter,
        s.cut_style,
        false,
        Some(badge(
            "full-cap-badge",
            if snap.cap_touched { "PB12 TOUCHED" } else { "PB12 IDLE" },
            if snap.cap_touched { Tone::Teal } else { Tone::Neutral },
        )),
        body,
    )
}
