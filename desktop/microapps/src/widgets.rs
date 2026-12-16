//! Shared UI primitives (`widgets`) styled with [`DabaoskiPalette`] and `rune::tok`.

use dabaoski_assets::{DabaoskiArt, DabaoskiPalette, CutStyle, Persona, type_};
use dabaoski_client::VirtualLedState;
use rune::tok::{motion, radius, space};
use rune::{Align, Color, Cursor, El, TextEdit, col, el, hairline, row, spacer, text, text_input};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Primary,
    Amber,
    Teal,
    Green,
    Danger,
}

pub fn tone_colors(p: &DabaoskiPalette, tone: Tone) -> (Color, Color, Color) {
    match tone {
        Tone::Neutral => (p.bg_elevated, p.border, p.text),
        Tone::Primary => (p.wink_vermilion.alpha(0.24), p.wink_vermilion, p.cream),
        Tone::Amber => (p.wink_amber.alpha(0.22), p.wink_amber, p.wink_gold),
        Tone::Teal => (p.up_teal.alpha(0.18), p.up_teal, p.up_teal),
        Tone::Green => (p.ok_green.alpha(0.18), p.ok_green, p.ok_green),
        Tone::Danger => (p.err_red.alpha(0.20), p.err_red, p.err_red),
    }
}

pub fn led_color(p: &DabaoskiPalette, led: VirtualLedState) -> Color {
    match led {
        VirtualLedState::IdleReady => p.ok_green,
        VirtualLedState::UpPrompt => p.up_teal,
        VirtualLedState::Winking => p.wink_amber,
        VirtualLedState::Confirmed => p.ok_green,
        VirtualLedState::Cancelled => p.warn_orange,
        VirtualLedState::Fault(_) => p.err_red,
    }
}

pub fn led_tone(led: VirtualLedState) -> Tone {
    match led {
        VirtualLedState::IdleReady => Tone::Neutral,
        VirtualLedState::UpPrompt => Tone::Teal,
        VirtualLedState::Winking => Tone::Amber,
        VirtualLedState::Confirmed => Tone::Green,
        VirtualLedState::Cancelled | VirtualLedState::Fault(_) => Tone::Danger,
    }
}

pub fn badge(key: impl Into<String>, label: impl Into<String>, tone: Tone) -> El {
    let p = DabaoskiPalette::dark();
    let (bg, border, fg) = tone_colors(&p, tone);
    let label_str = label.into();
    row()
        .key(key.into())
        .h(22.0)
        .px(8.0)
        .center()
        .radius(11.0)
        .fill(bg)
        .border(1.0, border.alpha(0.75))
        .child(text(label_str).font(type_::CAPTION).color(fg))
}

pub fn btn<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    tone: Tone,
    compact: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let p = DabaoskiPalette::dark();
    let (bg, border, fg) = tone_colors(&p, tone);
    let label_str = label.into();
    row()
        .key(key.into())
        .role("button")
        .label(label_str.clone())
        .focusable(true)
        .cursor(Cursor::Pointer)
        .h(if compact { 26.0 } else { 30.0 })
        .px(if compact { 9.0 } else { 12.0 })
        .center()
        .radius(radius::MD)
        .fill(bg)
        .hover(p.bg_hover)
        .press(border.alpha(0.35))
        .border(1.0, border)
        .motion(motion::SNAPPY)
        .on_press(on_press)
        .child(
            text(label_str)
                .font(if compact { type_::CAPTION } else { type_::LABEL })
                .color(fg),
        )
}

/// Live header metadata for a capability card, shared between standalone compact cards
/// (`view_card`) and `dabaoski-omni`'s drag-and-drop / roll-up block chrome.
#[derive(Clone, Debug)]
pub struct CardMeta {
    pub card_key: &'static str,
    pub title: &'static str,
    pub subtitle: String,
    pub persona: Persona,
    pub badge_key: &'static str,
    pub badge_label: String,
    pub badge_tone: Tone,
}

impl CardMeta {
    /// Renders the card's live header status badge with a stable minimum width for
    /// dynamic counter badges so periodic updates do not jitter adjacent header layout.
    pub fn badge_el(&self) -> El {
        let b = badge(self.badge_key, self.badge_label.clone(), self.badge_tone);
        match self.card_key {
            "card-wire" => b.min_w(64.0),
            "card-captouch" => b.min_w(64.0),
            "card-ctap-info" => b.min_w(58.0),
            "card-creds" => b.min_w(52.0),
            "card-flows" => b.min_w(68.0),
            _ => b,
        }
    }
}

pub fn card_shell_from_meta(
    meta: &CardMeta,
    art: Option<&DabaoskiArt>,
    cut: CutStyle,
    compact: bool,
    body: El,
) -> El {
    card_shell(
        meta.card_key,
        meta.title,
        meta.subtitle.clone(),
        art,
        meta.persona,
        cut,
        compact,
        Some(meta.badge_el()),
        body,
    )
}

pub fn card_shell(
    key: impl Into<String>,
    title: &'static str,
    subtitle: impl Into<String>,
    art: Option<&DabaoskiArt>,
    persona: Persona,
    cut: CutStyle,
    compact: bool,
    header_right: Option<El>,
    body: El,
) -> El {
    let p = DabaoskiPalette::dark();
    let avatar_size = if compact { 32.0 } else { 44.0 };
    let key_str = key.into();
    let avatar = if let Some(a) = art {
        a.persona_el(
            match persona {
                Persona::Dude => "avatar-dude",
                Persona::Walter => "avatar-walter",
                Persona::Donny => "avatar-donny",
            },
            persona,
            cut,
            avatar_size,
        )
    } else {
        el().size(avatar_size, avatar_size)
            .radius(8.0)
            .fill(p.bg_elevated)
    };

    let mut hdr = row()
        .key(format!("{key_str}-hdr"))
        .w_full()
        .center_y()
        .gap(space::S2)
        .child(
            el().size(avatar_size + 6.0, avatar_size + 6.0)
                .radius(10.0)
                .center()
                .fill(p.bg_deep)
                .border(1.0, p.border)
                .child(avatar),
        )
        .child(
            col()
                .shrink()
                .min_w(0.0)
                .items_start()
                .gap(2.0)
                .child(
                    text(title)
                        .font(if compact { type_::LABEL } else { type_::HEADING })
                        .color(p.text)
                        .max_w_full()
                        .truncate(),
                )
                .child(
                    text(subtitle.into())
                        .font(type_::CAPTION)
                        .color(p.text_muted)
                        .max_w_full()
                        .truncate(),
                ),
        )
        .child(spacer());

    if let Some(right) = header_right {
        hdr = hdr.child(right);
    }

    col()
        .key(key_str)
        .w_full()
        .min_h(0.0)
        .padding(if compact { 10.0 } else { 14.0 })
        .gap(if compact { 8.0 } else { 10.0 })
        .radius(14.0)
        .fill(p.bg_card)
        .border(1.0, p.border)
        .child(hdr)
        .child(hairline(p.border))
        .child(body)
}

pub fn kv_pill(label: &'static str, value: impl Into<String>) -> El {
    let p = DabaoskiPalette::dark();
    row()
        .px(8.0)
        .py(4.0)
        .gap(6.0)
        .center_y()
        .radius(8.0)
        .fill(p.bg_deep)
        .border(1.0, p.border)
        .child(text(label).font(type_::CAPTION).color(p.text_muted))
        .child(text(value.into()).font(type_::LABEL).color(p.text))
}

pub fn kv_pill_mono(label: &'static str, value: impl Into<String>) -> El {
    let p = DabaoskiPalette::dark();
    row()
        .px(8.0)
        .py(4.0)
        .gap(6.0)
        .center_y()
        .radius(8.0)
        .fill(p.bg_deep)
        .border(1.0, p.border)
        .child(text(label).font(type_::CAPTION).color(p.text_muted))
        .child(text(value.into()).font(type_::MONO_CAPTION).color(p.text))
}

pub fn text_field<S: 'static>(
    key: &'static str,
    label_txt: &'static str,
    edit: &TextEdit,
    width: f32,
    lens: impl Fn(&mut S) -> &mut TextEdit + 'static,
) -> El {
    let p = DabaoskiPalette::dark();
    col()
        .key(format!("{key}-wrap"))
        .w(width)
        .gap(3.0)
        .child(text(label_txt).font(type_::CAPTION).color(p.text_muted))
        .child(
            text_input(edit, type_::BODY)
                .key(key)
                .label(label_txt)
                .w_full()
                .h(28.0)
                .px(8.0)
                .align_y(Align::Center)
                .single_line()
                .cursor(Cursor::Text)
                .radius(6.0)
                .fill(p.bg_deep)
                .border(1.0, p.border_bright)
                .color(p.text)
                .on_edit(lens),
        )
}

pub fn meter_bar(key: impl Into<String>, frac: f32, fill_color: Color, height: f32) -> El {
    let p = DabaoskiPalette::dark();
    let clamped = frac.clamp(0.0, 1.0);
    row()
        .key(key.into())
        .w_full()
        .h(height)
        .radius(height * 0.5)
        .fill(p.bg_deep)
        .border(1.0, p.border)
        .clip_rounded(height * 0.5)
        .child(
            el().h_full()
                .grow(clamped.max(0.001))
                .fill(fill_color)
                .motion(motion::SNAPPY),
        )
        .child(el().h_full().grow((1.0 - clamped).max(0.001)))
}
