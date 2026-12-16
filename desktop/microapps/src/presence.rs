//! Micro-App 1: **Presence, Dude Wink & Blink Studio** (`dabaoski-app-presence`).
//!
//! Guided by **The Dude** (`dude.svg` + `32×32` pixel-raster cut): visualizes the
//! virtual LED state (`READY`, `CONFIRM ON KEY`, `WINKING`, `CONFIRMED`, `FAULT`),
//! switches between smooth League vector and 1:1 pixel-raster portraits, triggers
//! both Postcard+COBS serial winks and CTAPHID USB HID winks, and reconfigures
//! runtime `BlinkConfig` (`count`, `on_ms`, `off_ms`) live.

use dabaoski_assets::{DabaoskiPalette, CutStyle, Persona, type_};
use dabaoski_client::signal_link::{SignalBackendKind, default_blink_presets};
use dabaoski_signal::{BlinkConfig, HostCmd};
use rune::tok::motion;
use rune::{El, col, el, row, spacer, text};

use crate::UiShellState;
use crate::widgets::{
    CardMeta, Tone, badge, btn, card_shell, card_shell_from_meta, kv_pill, led_color, led_tone,
};

pub fn view_card_meta(s: &UiShellState) -> CardMeta {
    let snap = &s.session.snapshot;
    CardMeta {
        card_key: "card-presence",
        title: "Presence & Dude Wink",
        subtitle: format!("mode={} · {}", snap.presence_mode.as_str(), snap.signal_backend.badge()),
        persona: Persona::Dude,
        badge_key: "presence-status-pill",
        badge_label: snap.led.label().to_string(),
        badge_tone: led_tone(snap.led),
    }
}

pub fn view_card_body<S: 'static>(
    s: &UiShellState,
    lens: fn(&mut S) -> &mut UiShellState,
) -> El {
    let p = DabaoskiPalette::dark();
    let snap = &s.session.snapshot;
    let led_col = led_color(&p, snap.led);
    let blink = snap.blink;

    let dude_box = if let Some(art) = &s.art {
        row()
            .gap(10.0)
            .center_y()
            .child(
                el().size(74.0, 74.0)
                    .radius(37.0)
                    .center()
                    .fill(led_col.alpha(0.18))
                    .border(2.0, led_col)
                    .motion(motion::SNAPPY)
                    .child(art.wink.dude_el("presence-card-dude", s.cut_style, 64.0)),
            )
            .child(
                el().size(38.0, 38.0)
                    .radius(10.0)
                    .center()
                    .fill(p.bg_deep)
                    .border(1.0, p.border)
                    .child(art.wink.dude_el(
                        "presence-card-pip",
                        match s.cut_style {
                            CutStyle::League => CutStyle::Raster,
                            CutStyle::Raster => CutStyle::League,
                        },
                        32.0,
                    )),
            )
    } else {
        el().size(74.0, 74.0)
    };

    col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(dude_box)
                .child(
                    col()
                        .shrink()
                        .items_start()
                        .gap(4.0)
                        .child(
                            row()
                                .gap(6.0)
                                .center_y()
                                .child(badge("led-state-pill", snap.led.label(), led_tone(snap.led)))
                                .child(badge(
                                    "presence-up-ms",
                                    format!("{}s", snap.uptime_ms / 1000),
                                    Tone::Teal,
                                )),
                        )
                        .child(
                            text(if blink.count == 0 {
                                format!(
                                    "Blink: Continuous ({}ms / {}ms)",
                                    blink.on_ms, blink.off_ms
                                )
                            } else {
                                format!(
                                    "Blink: {}× ({}ms / {}ms)",
                                    blink.count, blink.on_ms, blink.off_ms
                                )
                            })
                            .font(type_::CAPTION)
                            .color(p.text_secondary),
                        )
                        .child(
                            text(format!(
                                "UP checks: {} · confirms: {} · winks: {}",
                                snap.up_checks, snap.up_confirms, snap.wink_bursts
                            ))
                            .font(type_::CAPTION)
                            .color(p.text_muted),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(6.0)
                .child(btn("card-wink-postcard", "Wink (Postcard)", Tone::Primary, true, move |root: &mut S| {
                    lens(root).send_signal_cmd(HostCmd::Wink);
                }))
                .child(btn("card-wink-ctaphid", "Wink (CTAPHID)", Tone::Amber, true, move |root: &mut S| {
                    let st = lens(root);
                    let _ = st.session.ctaphid_wink();
                    st.session.poll_signal();
                }))
                .child(btn("card-blink-cycle", "Cycle Blink Preset", Tone::Neutral, true, move |root: &mut S| {
                    lens(root).cycle_blink_preset();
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
    let led_col = led_color(&p, snap.led);
    let blink = snap.blink;

    let hero = row()
        .w_full()
        .padding(14.0)
        .gap(18.0)
        .center_y()
        .radius(14.0)
        .fill(p.bg_deep)
        .border(1.5, led_col.alpha(0.75))
        .child(if let Some(art) = &s.art {
            row()
                .gap(12.0)
                .center_y()
                .child(
                    el().size(144.0, 144.0)
                        .radius(72.0)
                        .center()
                        .fill(led_col.alpha(0.20))
                        .border(2.5, led_col)
                        .child(art.wink.dude_el("full-dude-hero", s.cut_style, 128.0)),
                )
                .child(
                    col()
                        .gap(6.0)
                        .center()
                        .child(
                            el().size(72.0, 72.0)
                                .radius(14.0)
                                .center()
                                .fill(p.bg_card)
                                .border(1.0, p.border_bright)
                                .child(art.wink.dude_el("full-dude-raster64", CutStyle::Raster, 64.0)),
                        )
                        .child(text("32×32 @ 2×").font(type_::CAPTION).color(p.text_muted)),
                )
        } else {
            el().size(144.0, 144.0)
        })
        .child(
            col()
                .shrink()
                .gap(8.0)
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(badge("full-led-badge", snap.led.label(), led_tone(snap.led)))
                        .child(badge("full-mode-badge", format!("mode={}", snap.presence_mode.as_str()), Tone::Teal)),
                )
                .child(
                    text(&snap.last_status_banner)
                        .font(type_::HEADING)
                        .color(p.text)
                        .wrap(),
                )
                .child(
                    row()
                        .flex_wrap()
                        .gap(8.0)
                        .child(kv_pill("UP Checks", snap.up_checks.to_string()))
                        .child(kv_pill("Confirms", snap.up_confirms.to_string()))
                        .child(kv_pill("Wink Bursts", snap.wink_bursts.to_string()))
                        .child(kv_pill("Uptime", format!("{} ms", snap.uptime_ms))),
                )
                .child(
                    row()
                        .flex_wrap()
                        .gap(8.0)
                        .child(btn("full-wink-serial", "Trigger Postcard+COBS Wink", Tone::Primary, false, move |root: &mut S| {
                            lens(root).send_signal_cmd(HostCmd::Wink);
                        }))
                        .child(btn("full-wink-hid", "Trigger CTAPHID 0x88 Wink", Tone::Amber, false, move |root: &mut S| {
                            let st = lens(root);
                            let _ = st.session.ctaphid_wink();
                            st.session.poll_signal();
                        }))
                        .child(btn("full-ping-serial", "Postcard Ping", Tone::Teal, false, move |root: &mut S| {
                            lens(root).send_signal_cmd(HostCmd::Ping);
                        }))
                        .child(btn("full-cut-flip", match s.cut_style {
                            CutStyle::League => "Switch to Pixel-Raster Cut",
                            CutStyle::Raster => "Switch to Smooth League SVG",
                        }, Tone::Neutral, false, move |root: &mut S| {
                            lens(root).toggle_cut_style();
                        })),
                ),
        );

    let mut presets_row = row().w_full().flex_wrap().gap(8.0);
    for (idx, (label, cfg)) in default_blink_presets().into_iter().enumerate() {
        let active = blink == cfg;
        presets_row = presets_row.child(btn(
            format!("blink-preset-{idx}"),
            label,
            if active { Tone::Amber } else { Tone::Neutral },
            false,
            move |root: &mut S| {
                lens(root).send_signal_cmd(HostCmd::SetBlink(cfg));
            },
        ));
    }

    let custom_steppers = row()
        .w_full()
        .flex_wrap()
        .gap(10.0)
        .center_y()
        .child(kv_pill(
            "Blink",
            if blink.count == 0 {
                "Continuous".to_string()
            } else {
                format!("{}×", blink.count)
            },
        ))
        .child(btn("blink-cnt-dec", "Count −", Tone::Neutral, true, move |root: &mut S| {
            let st = lens(root);
            let cur = st.session.snapshot.blink;
            st.send_signal_cmd(HostCmd::SetBlink(BlinkConfig {
                count: cur.count.saturating_sub(1),
                ..cur
            }));
        }))
        .child(btn("blink-cnt-inc", "Count +", Tone::Neutral, true, move |root: &mut S| {
            let st = lens(root);
            let cur = st.session.snapshot.blink;
            st.send_signal_cmd(HostCmd::SetBlink(BlinkConfig {
                count: cur.count.saturating_add(1).min(12),
                ..cur
            }));
        }))
        .child(kv_pill("ON ms", format!("{} ms", blink.on_ms)))
        .child(btn("blink-on-dec", "ON −20ms", Tone::Neutral, true, move |root: &mut S| {
            let st = lens(root);
            let cur = st.session.snapshot.blink;
            st.send_signal_cmd(HostCmd::SetBlink(
                BlinkConfig {
                    on_ms: cur.on_ms.saturating_sub(20),
                    ..cur
                }
                .validated(),
            ));
        }))
        .child(btn("blink-on-inc", "ON +20ms", Tone::Neutral, true, move |root: &mut S| {
            let st = lens(root);
            let cur = st.session.snapshot.blink;
            st.send_signal_cmd(HostCmd::SetBlink(
                BlinkConfig {
                    on_ms: cur.on_ms.saturating_add(20),
                    ..cur
                }
                .validated(),
            ));
        }))
        .child(kv_pill("OFF ms", format!("{} ms", blink.off_ms)))
        .child(btn("blink-off-dec", "OFF −20ms", Tone::Neutral, true, move |root: &mut S| {
            let st = lens(root);
            let cur = st.session.snapshot.blink;
            st.send_signal_cmd(HostCmd::SetBlink(
                BlinkConfig {
                    off_ms: cur.off_ms.saturating_sub(20),
                    ..cur
                }
                .validated(),
            ));
        }))
        .child(btn("blink-off-inc", "OFF +20ms", Tone::Neutral, true, move |root: &mut S| {
            let st = lens(root);
            let cur = st.session.snapshot.blink;
            st.send_signal_cmd(HostCmd::SetBlink(
                BlinkConfig {
                    off_ms: cur.off_ms.saturating_add(20),
                    ..cur
                }
                .validated(),
            ));
        }))
        .child(spacer());

    let body = col()
        .w_full()
        .items_start()
        .gap(12.0)
        .child(hero)
        .child(
            text("Runtime Blink Presets & Fine Timing (HostCmd::SetBlink over Postcard+COBS)")
                .font(type_::LABEL)
                .color(p.text_secondary),
        )
        .child(presets_row)
        .child(custom_steppers);

    let link_tone = if snap.signal_backend == SignalBackendKind::SimulatedPostcard {
        Tone::Amber
    } else {
        Tone::Green
    };

    card_shell(
        "full-presence",
        "Presence, Virtual-LED & Dude Wink Studio",
        "Bare Dabao visual feedback over Postcard+COBS serial & CTAPHID 0x88",
        s.art.as_ref(),
        Persona::Dude,
        s.cut_style,
        false,
        Some(badge("full-presence-link", snap.signal_backend.badge(), link_tone)),
        body,
    )
}
