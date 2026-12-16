//! Micro-App 6: **Postcard+COBS & CTAPHID Live Wire Frame Inspector** (`dabaoski-app-wire`).
//!
//! Guided by **Walter Sobchak**: correlates raw `0x00`-delimited Postcard+COBS serial/mux
//! frames with 64-byte CTAPHID / CBOR packets in one chronological trace stream.

use dabaoski_assets::{DabaoskiPalette, Persona, type_};
use dabaoski_client::signal_link::{WireChannel, WireDir};
use dabaoski_signal::HostCmd;
use rune::{El, ScrollSpec, col, row, spacer, text};

use crate::{UiShellState, WireFilter};
use crate::widgets::{CardMeta, Tone, badge, btn, card_shell, card_shell_from_meta};

pub fn view_card_meta(s: &UiShellState) -> CardMeta {
    let count = s.session.wire_logs.len();
    CardMeta {
        card_key: "card-wire",
        title: "Postcard+COBS & CTAPHID Wire",
        subtitle: format!("{count} frames captured"),
        persona: Persona::Walter,
        badge_key: "card-wire-codec",
        badge_label: format!("{count} pkts"),
        badge_tone: Tone::Amber,
    }
}

pub fn view_card_body<S: 'static>(
    s: &UiShellState,
    lens: fn(&mut S) -> &mut UiShellState,
) -> El {
    let p = DabaoskiPalette::dark();
    let filtered: Vec<_> = s
        .session
        .wire_logs
        .iter()
        .rev()
        .filter(|entry| s.wire_filter.matches(entry.channel))
        .take(5)
        .collect();

    let mut list = col().w_full().items_start().gap(4.0);
    if filtered.is_empty() {
        list = list.child(
            text("No wire frames captured yet.")
                .font(type_::CAPTION)
                .color(p.text_muted),
        );
    } else {
        for entry in filtered {
            let dir_tone = match entry.dir {
                WireDir::Tx => Tone::Amber,
                WireDir::Rx => Tone::Teal,
            };
            list = list.child(
                row()
                    .key(format!("card-wire-{}", entry.id))
                    .w_full()
                    .px(7.0)
                    .py(3.0)
                    .gap(6.0)
                    .center_y()
                    .radius(5.0)
                    .fill(p.bg_deep)
                    .child(badge(
                        format!("cw-d-{}", entry.id),
                        match entry.dir {
                            WireDir::Tx => "TX",
                            WireDir::Rx => "RX",
                        },
                        dir_tone,
                    ))
                    .child(
                        text(format!("{} · [{}]", entry.summary, entry.raw_hex))
                            .font(type_::MONO_CAPTION)
                            .color(p.text_secondary)
                            .shrink()
                            .truncate(),
                    ),
            );
        }
    }

    col()
        .w_full()
        .gap(6.0)
        .child(list)
        .child(
            row()
                .flex_wrap()
                .gap(5.0)
                .child(btn(
                    "card-wire-flt-all",
                    "All",
                    if s.wire_filter == WireFilter::All { Tone::Teal } else { Tone::Neutral },
                    true,
                    move |root: &mut S| lens(root).wire_filter = WireFilter::All,
                ))
                .child(btn(
                    "card-wire-flt-pc",
                    "Postcard+COBS",
                    if s.wire_filter == WireFilter::PostcardOnly { Tone::Teal } else { Tone::Neutral },
                    true,
                    move |root: &mut S| lens(root).wire_filter = WireFilter::PostcardOnly,
                ))
                .child(btn(
                    "card-wire-flt-hid",
                    "CTAPHID",
                    if s.wire_filter == WireFilter::CtapHidOnly { Tone::Teal } else { Tone::Neutral },
                    true,
                    move |root: &mut S| lens(root).wire_filter = WireFilter::CtapHidOnly,
                ))
                .child(spacer())
                .child(btn("card-wire-clear", "Clear", Tone::Neutral, true, move |root: &mut S| {
                    lens(root).clear_wire_logs();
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
    let entries: Vec<_> = s
        .session
        .wire_logs
        .iter()
        .rev()
        .filter(|e| s.wire_filter.matches(e.channel))
        .take(80)
        .collect();

    let mut rows = col().w_full().gap(5.0);
    for entry in entries {
        let dir_lbl = match entry.dir {
            WireDir::Tx => "TX →",
            WireDir::Rx => "← RX",
        };
        let chan_tone = match entry.channel {
            WireChannel::PostcardCobs => Tone::Amber,
            WireChannel::CtapHid => Tone::Teal,
        };
        rows = rows.child(
            col()
                .key(format!("full-wire-row-{}", entry.id))
                .w_full()
                .padding(8.0)
                .gap(3.0)
                .radius(8.0)
                .fill(p.bg_deep)
                .border(1.0, p.border)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(badge(format!("fw-ch-{}", entry.id), entry.channel.label(), chan_tone))
                        .child(badge(
                            format!("fw-dir-{}", entry.id),
                            dir_lbl,
                            if entry.dir == WireDir::Tx { Tone::Primary } else { Tone::Green },
                        ))
                        .child(
                            text(&entry.summary)
                                .font(type_::LABEL)
                                .color(p.text)
                                .shrink()
                                .truncate(),
                        )
                        .child(spacer())
                        .child(
                            text(format!("{} B · t={}ms", entry.byte_len, entry.uptime_ms))
                                .font(type_::CAPTION)
                                .color(p.text_muted),
                        ),
                )
                .child(
                    text(format!("hex: {}", entry.raw_hex))
                        .selectable(true)
                        .font(type_::MONO_CAPTION)
                        .color(p.wink_gold)
                        .wrap(),
                ),
        );
    }

    let controls = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(btn(
            "fw-flt-all",
            "Filter: All Channels",
            if s.wire_filter == WireFilter::All { Tone::Teal } else { Tone::Neutral },
            false,
            move |root: &mut S| lens(root).wire_filter = WireFilter::All,
        ))
        .child(btn(
            "fw-flt-pc",
            "Filter: Postcard+COBS (0x00)",
            if s.wire_filter == WireFilter::PostcardOnly { Tone::Amber } else { Tone::Neutral },
            false,
            move |root: &mut S| lens(root).wire_filter = WireFilter::PostcardOnly,
        ))
        .child(btn(
            "fw-flt-hid",
            "Filter: CTAPHID / CBOR (64B)",
            if s.wire_filter == WireFilter::CtapHidOnly { Tone::Teal } else { Tone::Neutral },
            false,
            move |root: &mut S| lens(root).wire_filter = WireFilter::CtapHidOnly,
        ))
        .child(spacer())
        .child(btn("fw-send-ping", "Send Postcard Ping", Tone::Neutral, true, move |root: &mut S| {
            lens(root).send_signal_cmd(HostCmd::Ping);
        }))
        .child(btn("fw-send-status", "Send GetStatus", Tone::Neutral, true, move |root: &mut S| {
            lens(root).send_signal_cmd(HostCmd::GetStatus);
        }))
        .child(btn("fw-clear", "Clear Log", Tone::Danger, true, move |root: &mut S| {
            lens(root).clear_wire_logs();
        }));

    let body = col()
        .w_full()
        .min_h(0.0)
        .gap(10.0)
        .child(controls)
        .child(
            col()
                .key("wire-scroll")
                .w_full()
                .h(380.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows),
        );

    card_shell(
        "full-wire",
        "Correlated Postcard+COBS Serial & 64B CTAPHID Packet Inspector",
        format!(
            "{} frames buffered · {}",
            s.session.wire_logs.len(),
            s.session.snapshot.signal_backend.badge()
        ),
        s.art.as_ref(),
        Persona::Walter,
        s.cut_style,
        false,
        Some(
            badge(
                "full-wire-cnt",
                format!("{} pkts", s.session.wire_logs.len()),
                Tone::Teal,
            )
            .min_w(64.0),
        ),
        body,
    )
}
