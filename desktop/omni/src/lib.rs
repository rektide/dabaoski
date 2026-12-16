//! Spin 1 (`dabaoski-omni`): Single-screen "at-a-glance Omni" Rune application.
//!
//! Packs all six `Dabaoski` capabilities (Presence & Dude Wink, `PB12` Captouch
//! Oscilloscope, CTAP 2.1/2.2 & Vendor `0x44` RRAM Diagnostics, Passkey & PIN v2
//! Vault, all 6 Whole Test-Flows, and the Postcard+COBS + CTAPHID Wire Ticker)
//! plus a Quick-Fire Action Ribbon onto one dense bento screen with zero tabs.
//!
//! Every capability block is both **drag-and-droppable** (reorderable within and
//! across the 3 columns) and **roll-up-able** (collapsible into a compact live
//! status header bar), with layout & collapsed state persisted in `state.toml`.

use std::collections::HashSet;
use std::sync::Arc;

use dabaoski_assets::{DabaoskiPalette, CutStyle, Persona, type_};
use dabaoski_microapps::widgets::{CardMeta, Tone, btn};
use dabaoski_microapps::{
    UiShellState, captouch, creds, flows, info, presence, top_command_bar, wire,
};
use dabaoski_signal::{HostCmd, SignalLevel};
use rune::tok::{motion, space};
use rune::{
    App, AppSpec, Cursor, Cx, El, Key, KeyEvent, PayloadHover, PointerEvent, ScrollSpec, Tx,
    WindowOptions, col, el, hairline, row, spacer, text,
};

const COL_KEYS: [&str; 3] = ["omni-col-left", "omni-col-mid", "omni-col-right"];
const COL_GROW: [f32; 3] = [1.0, 1.05, 1.15];
const COL_MIN_W: [f32; 3] = [280.0, 280.0, 290.0];
const DRAG_THRESHOLD_PT: f32 = 5.0;

/// Stable identifier for each of the 6 capability blocks in `dabaoski-omni`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum OmniBlockId {
    Presence,
    Captouch,
    Info,
    Creds,
    Flows,
    Wire,
}

impl OmniBlockId {
    pub const ALL: [Self; 6] = [
        Self::Presence,
        Self::Captouch,
        Self::Info,
        Self::Creds,
        Self::Flows,
        Self::Wire,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Presence => "presence",
            Self::Captouch => "captouch",
            Self::Info => "info",
            Self::Creds => "creds",
            Self::Flows => "flows",
            Self::Wire => "wire",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        match s {
            "presence" => Some(Self::Presence),
            "captouch" => Some(Self::Captouch),
            "info" => Some(Self::Info),
            "creds" => Some(Self::Creds),
            "flows" => Some(Self::Flows),
            "wire" => Some(Self::Wire),
            _ => None,
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Presence => "Presence & Dude Wink",
            Self::Captouch => "PB12 Captouch & Signal Dial",
            Self::Info => "CTAP2 & Vendor 0x44 RRAM",
            Self::Creds => "Passkey Vault & ClientPIN v2",
            Self::Flows => "Whole FIDO2 & RRAM Test-Flows",
            Self::Wire => "Postcard+COBS & CTAPHID Wire",
        }
    }

    pub fn default_columns() -> [Vec<Self>; 3] {
        [
            vec![Self::Presence, Self::Captouch],
            vec![Self::Info, Self::Creds],
            vec![Self::Flows, Self::Wire],
        ]
    }

    const fn default_column(self) -> usize {
        match self {
            Self::Presence | Self::Captouch => 0,
            Self::Info | Self::Creds => 1,
            Self::Flows | Self::Wire => 2,
        }
    }

    fn meta(self, s: &UiShellState) -> CardMeta {
        match self {
            Self::Presence => presence::view_card_meta(s),
            Self::Captouch => captouch::view_card_meta(s),
            Self::Info => info::view_card_meta(s),
            Self::Creds => creds::view_card_meta(s),
            Self::Flows => flows::view_card_meta(s),
            Self::Wire => wire::view_card_meta(s),
        }
    }

    fn body(self, s: &UiShellState) -> El {
        match self {
            Self::Presence => presence::view_card_body::<OmniApp>(s, OmniApp::lens),
            Self::Captouch => captouch::view_card_body::<OmniApp>(s, OmniApp::lens),
            Self::Info => info::view_card_body::<OmniApp>(s, OmniApp::lens),
            Self::Creds => creds::view_card_body::<OmniApp>(s, OmniApp::lens),
            Self::Flows => flows::view_card_body::<OmniApp>(s, OmniApp::lens),
            Self::Wire => wire::view_card_body::<OmniApp>(s, OmniApp::lens),
        }
    }
}

/// Resolved insertion target `(col, index)` where `index` is `0..=columns[col].len()`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DropSlot {
    pub col: usize,
    pub index: usize,
}

pub struct OmniApp {
    pub shell: UiShellState,
    pub columns: [Vec<OmniBlockId>; 3],
    pub collapsed: HashSet<OmniBlockId>,
    pub dragging: Option<OmniBlockId>,
    pub drop_target: Option<DropSlot>,
}

impl OmniApp {
    pub fn open(persist: bool) -> Self {
        let shell = UiShellState::open(persist);
        let columns = parse_columns(&shell.prefs.omni_columns);
        let collapsed: HashSet<OmniBlockId> = shell
            .prefs
            .omni_collapsed
            .iter()
            .filter_map(|id| OmniBlockId::from_slug(id))
            .collect();
        Self {
            shell,
            columns,
            collapsed,
            dragging: None,
            drop_target: None,
        }
    }

    fn lens(s: &mut Self) -> &mut UiShellState {
        &mut s.shell
    }

    pub fn is_collapsed(&self, id: OmniBlockId) -> bool {
        self.collapsed.contains(&id)
    }

    pub fn all_collapsed(&self) -> bool {
        self.collapsed.len() == OmniBlockId::ALL.len()
    }

    pub fn find_block(&self, id: OmniBlockId) -> Option<(usize, usize)> {
        for (c_idx, col) in self.columns.iter().enumerate() {
            if let Some(pos) = col.iter().position(|&b| b == id) {
                return Some((c_idx, pos));
            }
        }
        None
    }

    pub fn is_noop_drop(&self, block: OmniBlockId, target: DropSlot) -> bool {
        let Some((src_col, src_idx)) = self.find_block(block) else {
            return false;
        };
        src_col == target.col && (target.index == src_idx || target.index == src_idx + 1)
    }

    pub fn toggle_collapsed(&mut self, id: OmniBlockId) {
        if !self.collapsed.remove(&id) {
            self.collapsed.insert(id);
        }
        self.persist_collapsed();
    }

    pub fn toggle_rollup_all(&mut self) {
        if self.all_collapsed() {
            self.collapsed.clear();
        } else {
            self.collapsed.extend(OmniBlockId::ALL);
        }
        self.persist_collapsed();
    }

    pub fn reset_layout(&mut self) {
        self.columns = OmniBlockId::default_columns();
        self.collapsed.clear();
        self.dragging = None;
        self.drop_target = None;
        let serialized_cols = self.serialized_columns();
        self.shell.prefs.omni_columns = serialized_cols.clone();
        self.shell.prefs.omni_collapsed.clear();
        let _ = self.shell.prefs_store.update(|p| {
            p.omni_columns = serialized_cols;
            p.omni_collapsed.clear();
        });
    }

    /// Moves `block` to `target` (pre-removal insertion index in `columns[target.col]`).
    /// Returns `true` if the block position actually changed.
    pub fn move_block(&mut self, block: OmniBlockId, target: DropSlot) -> bool {
        let dst_col = target.col.min(self.columns.len().saturating_sub(1));
        let Some((src_col, src_idx)) = self.find_block(block) else {
            return false;
        };

        let mut insert_idx = target.index.min(self.columns[dst_col].len());
        if src_col == dst_col {
            if insert_idx == src_idx || insert_idx == src_idx + 1 {
                return false;
            }
            if insert_idx > src_idx {
                insert_idx -= 1;
            }
        }

        self.columns[src_col].remove(src_idx);
        let clamped = insert_idx.min(self.columns[dst_col].len());
        self.columns[dst_col].insert(clamped, block);
        self.persist_layout();
        true
    }

    fn serialized_columns(&self) -> Vec<Vec<String>> {
        self.columns
            .iter()
            .map(|c| c.iter().map(|b| b.slug().to_string()).collect())
            .collect()
    }

    fn serialized_collapsed(&self) -> Vec<String> {
        OmniBlockId::ALL
            .iter()
            .filter(|b| self.collapsed.contains(b))
            .map(|b| b.slug().to_string())
            .collect()
    }

    fn persist_layout(&mut self) {
        let serialized = self.serialized_columns();
        self.shell.prefs.omni_columns = serialized.clone();
        let _ = self.shell.prefs_store.update(|p| p.omni_columns = serialized);
    }

    fn persist_collapsed(&mut self) {
        let serialized = self.serialized_collapsed();
        self.shell.prefs.omni_collapsed = serialized.clone();
        let _ = self
            .shell
            .prefs_store
            .update(|p| p.omni_collapsed = serialized);
    }
}

fn parse_columns(raw: &[Vec<String>]) -> [Vec<OmniBlockId>; 3] {
    let mut cols: [Vec<OmniBlockId>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut seen: HashSet<OmniBlockId> = HashSet::with_capacity(OmniBlockId::ALL.len());

    for (col_idx, raw_col) in raw.iter().enumerate() {
        let dst = col_idx.min(2);
        for slug in raw_col {
            if let Some(id) = OmniBlockId::from_slug(slug)
                && seen.insert(id)
            {
                cols[dst].push(id);
            }
        }
    }

    for id in OmniBlockId::ALL {
        if seen.insert(id) {
            cols[id.default_column()].push(id);
        }
    }
    cols
}

fn quick_ribbon(s: &OmniApp) -> El {
    let p = DabaoskiPalette::dark();
    let snap = &s.shell.session.snapshot;
    let all_rolled = s.all_collapsed();

    row()
        .key("omni-quick-ribbon")
        .w_full()
        .px(14.0)
        .py(7.0)
        .flex_wrap()
        .gap(6.0)
        .center_y()
        .fill(p.bg_card.alpha(0.7))
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .child(text("QUICK OPS:").font(type_::CAPTION).color(p.wink_gold))
        .child(btn("omni-q-ping", "Postcard Ping", Tone::Neutral, true, |a: &mut OmniApp| {
            a.shell.send_signal_cmd(HostCmd::Ping);
        }))
        .child(btn("omni-q-cap", "Sample PB12", Tone::Neutral, true, |a: &mut OmniApp| {
            a.shell.send_signal_cmd(HostCmd::SampleCap);
        }))
        .child(
            btn(
                "omni-q-tuning",
                if snap.signal_level == SignalLevel::Tuning {
                    "Tuning Stream: ON"
                } else {
                    "Enable Tuning Stream"
                },
                if snap.signal_level == SignalLevel::Tuning {
                    Tone::Teal
                } else {
                    Tone::Neutral
                },
                true,
                |a: &mut OmniApp| {
                    let next = if a.shell.session.snapshot.signal_level == SignalLevel::Tuning {
                        SignalLevel::Status
                    } else {
                        SignalLevel::Tuning
                    };
                    a.shell.send_signal_cmd(HostCmd::SetLevel(next));
                },
            )
            .min_w(136.0),
        )
        .child(btn("omni-q-passkey", "+ Quick ES384 Passkey", Tone::Primary, true, |a: &mut OmniApp| {
            a.shell.enroll_from_form();
        }))
        .child(btn("omni-q-rawsign", "Vendor 0x42 RawSign", Tone::Amber, true, |a: &mut OmniApp| {
            a.shell.run_quick_raw_sign();
        }))
        .child(btn("omni-q-reboot", "Cycle RRAM Reboot", Tone::Neutral, true, |a: &mut OmniApp| {
            if let Ok(msg) = a.shell.session.cycle_reboot_for_test() {
                a.shell.session.snapshot.last_status_banner = msg;
            }
        }))
        .child(spacer())
        .child(
            btn(
                "omni-q-rollup-all",
                if all_rolled { "Expand All" } else { "Roll Up All" },
                if all_rolled { Tone::Teal } else { Tone::Neutral },
                true,
                |a: &mut OmniApp| a.toggle_rollup_all(),
            )
            .min_w(82.0),
        )
        .child(btn(
            "omni-q-reset-layout",
            "Reset Layout",
            Tone::Neutral,
            true,
            |a: &mut OmniApp| a.reset_layout(),
        ))
        .child(
            btn(
                "omni-q-cut",
                match s.shell.cut_style {
                    CutStyle::League => "Art: Smooth SVG",
                    CutStyle::Raster => "Art: Pixel 32×32",
                },
                Tone::Neutral,
                true,
                |a: &mut OmniApp| a.shell.toggle_cut_style(),
            )
            .min_w(112.0),
        )
}

fn drag_preview_pill(id: OmniBlockId) -> El {
    let p = DabaoskiPalette::dark();
    row()
        .key(format!("omni-drag-preview-{}", id.slug()))
        .px(12.0)
        .py(7.0)
        .gap(8.0)
        .center_y()
        .radius(10.0)
        .fill(p.bg_surface.alpha(0.96))
        .border(1.5, p.wink_amber)
        .shadow(4.0, 14.0, p.bg_deep.alpha(0.75))
        .child(grip_dots(p.wink_amber))
        .child(
            text(format!("Moving: {}", id.title()))
                .font(type_::LABEL)
                .color(p.cream),
        )
}

/// Crisp 2×3 grip dots rendered from layout primitives so the drag handle looks sharp
/// regardless of font glyph coverage.
fn grip_dots(color: rune::Color) -> El {
    let dot = || el().size(2.5, 2.5).radius(1.25).fill(color);
    let pair = || row().gap(2.5).child(dot()).child(dot());
    col().gap(2.5).center().child(pair()).child(pair()).child(pair())
}

fn attach_block_drag(el_in: El, id: OmniBlockId, is_dragging: bool) -> El {
    el_in
        .cursor(if is_dragging {
            Cursor::Grabbing
        } else {
            Cursor::Grab
        })
        .drag_payload(id)
        .drag_threshold(DRAG_THRESHOLD_PT)
        .drag_preview_label(format!("Moving: {}", id.title()))
        .drag_preview(move |_: &OmniApp| drag_preview_pill(id))
        .drag_ghost_offset(12.0, 10.0)
        .on_payload_drag_start(move |app: &mut OmniApp, _, _| {
            app.dragging = Some(id);
            app.drop_target = None;
        })
        .on_payload_drag_end(move |app: &mut OmniApp, _, _| {
            app.dragging = None;
            app.drop_target = None;
        })
}

fn drop_indicator(col_idx: usize, slot_idx: usize) -> El {
    let p = DabaoskiPalette::dark();
    row()
        .key(format!("omni-drop-bar-{col_idx}-{slot_idx}"))
        .w_full()
        .h(6.0)
        .center_y()
        .gap(4.0)
        .child(el().size(6.0, 6.0).radius(3.0).fill(p.wink_amber))
        .child(
            el().grow(1.0)
                .h(3.0)
                .radius(1.5)
                .fill(p.wink_amber)
                .shadow(0.0, 6.0, p.wink_amber.alpha(0.85)),
        )
        .child(el().size(6.0, 6.0).radius(3.0).fill(p.wink_amber))
}

fn show_drop_indicator(s: &OmniApp, slot: DropSlot) -> bool {
    let (Some(dragging), Some(target)) = (s.dragging, s.drop_target) else {
        return false;
    };
    target == slot && !s.is_noop_drop(dragging, slot)
}

fn omni_block_chrome(s: &OmniApp, id: OmniBlockId, col_idx: usize, block_idx: usize) -> El {
    let p = DabaoskiPalette::dark();
    let meta = id.meta(&s.shell);
    let collapsed = s.is_collapsed(id);
    let is_dragging = s.dragging == Some(id);

    let avatar_size = if collapsed { 20.0 } else { 30.0 };
    let frame_size = avatar_size + 6.0;
    let avatar = if let Some(a) = &s.shell.art {
        a.persona_el(
            match meta.persona {
                Persona::Dude => "avatar-dude",
                Persona::Walter => "avatar-walter",
                Persona::Donny => "avatar-donny",
            },
            meta.persona,
            s.shell.cut_style,
            avatar_size,
        )
    } else {
        el().size(avatar_size, avatar_size)
            .radius(if collapsed { 5.0 } else { 7.0 })
            .fill(p.bg_elevated)
    };

    let drag_handle = attach_block_drag(
        row()
            .key(format!("omni-drag-{}", id.slug()))
            .role("button")
            .label(format!("Drag {}", id.title()))
            .w(20.0)
            .h(24.0)
            .center()
            .radius(6.0)
            .fill(if is_dragging {
                p.wink_amber.alpha(0.24)
            } else {
                p.bg_deep
            })
            .hover(p.bg_hover)
            .border(1.0, if is_dragging { p.wink_amber } else { p.border })
            .child(grip_dots(if is_dragging {
                p.wink_gold
            } else {
                p.text_muted
            })),
        id,
        is_dragging,
    );

    let rollup_btn = row()
        .key(format!("omni-rollup-{}", id.slug()))
        .role("button")
        .label(if collapsed {
            format!("Expand {}", id.title())
        } else {
            format!("Roll up {}", id.title())
        })
        .focusable(true)
        .cursor(Cursor::Pointer)
        .w(22.0)
        .h(24.0)
        .center()
        .radius(6.0)
        .fill(if collapsed {
            p.wink_amber.alpha(0.16)
        } else {
            p.bg_deep
        })
        .hover(p.bg_hover)
        .press(p.wink_amber.alpha(0.28))
        .border(
            1.0,
            if collapsed {
                p.wink_amber.alpha(0.75)
            } else {
                p.border
            },
        )
        .motion(motion::SNAPPY)
        .on_press(move |app: &mut OmniApp| {
            app.toggle_collapsed(id);
        })
        .child(
            text(if collapsed { "▸" } else { "▾" })
                .font(type_::LABEL)
                .color(if collapsed {
                    p.wink_gold
                } else {
                    p.text_secondary
                }),
        );

    // Keep title/subtitle leaves at intrinsic width (`items_start` + `max_w_full`) so
    // resizing or sibling badge width changes never stretch un-elided text across slack
    // width inside `omni-scroll`.
    let mut title_col = col()
        .key(format!("{}-title-col", meta.card_key))
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .items_start()
        .gap(2.0)
        .child(
            text(meta.title)
                .key(format!("{}-title", meta.card_key))
                .font(type_::LABEL)
                .color(p.text)
                .max_w_full()
                .truncate(),
        );
    if !collapsed {
        title_col = title_col.child(
            text(meta.subtitle.clone())
                .key(format!("{}-subtitle", meta.card_key))
                .font(type_::CAPTION)
                .color(p.text_muted)
                .max_w_full()
                .truncate(),
        );
    }

    // Allowing drag from the title strip too (while leaving click-to-toggle or clean grip).
    let draggable_title = attach_block_drag(
        row()
            .key(format!("{}-title-strip", meta.card_key))
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .center_y()
            .gap(space::S2)
            .child(
                el().size(frame_size, frame_size)
                    .radius(if collapsed { 7.0 } else { 9.0 })
                    .center()
                    .fill(p.bg_deep)
                    .border(1.0, p.border)
                    .child(avatar),
            )
            .child(title_col),
        id,
        is_dragging,
    );

    let hdr = row()
        .key(format!("{}-hdr", meta.card_key))
        .w_full()
        .center_y()
        .gap(6.0)
        .child(drag_handle)
        .child(rollup_btn)
        .child(draggable_title)
        .child(meta.badge_el());

    let mut card = col()
        .key(meta.card_key)
        .w_full()
        .min_h(0.0)
        .px(10.0)
        .py(if collapsed { 7.0 } else { 10.0 })
        .gap(if collapsed { 0.0 } else { 8.0 })
        .radius(14.0)
        .fill(if collapsed {
            p.bg_card.alpha(0.92)
        } else {
            p.bg_card
        })
        .opacity(if is_dragging { 0.42 } else { 1.0 })
        .border(
            if is_dragging { 1.5 } else { 1.0 },
            if is_dragging {
                p.wink_amber
            } else if collapsed {
                p.border_bright.alpha(0.8)
            } else {
                p.border
            },
        )
        .child(hdr);

    if is_dragging {
        card = card.border_dash(6.0, 4.0);
    }

    if !collapsed {
        card = card
            .child(hairline(p.border))
            .child(id.body(&s.shell));
    }

    col()
        .key(format!("omni-block-{}", id.slug()))
        .w_full()
        .accepts_payload(|_: &OmniApp, payload| payload.is::<OmniBlockId>())
        .on_payload_hover(move |app: &mut OmniApp, hover: &PayloadHover, _| {
            if hover.over() {
                if let Some(pt) = hover.point() {
                    let slot_idx = if pt.y < pt.h * 0.5 {
                        block_idx
                    } else {
                        block_idx + 1
                    };
                    app.drop_target = Some(DropSlot {
                        col: col_idx,
                        index: slot_idx,
                    });
                }
            } else if hover.left()
                && app.drop_target.is_some_and(|t| {
                    t.col == col_idx && (t.index == block_idx || t.index == block_idx + 1)
                })
            {
                app.drop_target = None;
            }
        })
        .on_payload_drop_as(
            move |app: &mut OmniApp, dragged: &OmniBlockId, pt: PointerEvent, _| {
                let slot_idx = if pt.y < pt.h * 0.5 {
                    block_idx
                } else {
                    block_idx + 1
                };
                app.move_block(
                    *dragged,
                    DropSlot {
                        col: col_idx,
                        index: slot_idx,
                    },
                );
                app.dragging = None;
                app.drop_target = None;
            },
        )
        .child(card)
}

fn omni_column(s: &OmniApp, col_idx: usize) -> El {
    let p = DabaoskiPalette::dark();
    let blocks = &s.columns[col_idx];
    let col_len = blocks.len();
    let end_slot = DropSlot {
        col: col_idx,
        index: col_len,
    };

    let mut column = col()
        .key(COL_KEYS[col_idx])
        .grow(COL_GROW[col_idx])
        .min_w(COL_MIN_W[col_idx])
        .min_h(120.0)
        .gap(10.0)
        .accepts_payload(|_: &OmniApp, payload| payload.is::<OmniBlockId>())
        .on_payload_hover(move |app: &mut OmniApp, hover: &PayloadHover, _| {
            if hover.over() {
                if app.drop_target.is_none_or(|t| t.col != col_idx) {
                    app.drop_target = Some(DropSlot {
                        col: col_idx,
                        index: col_len,
                    });
                }
            } else if hover.left()
                && app.drop_target
                    == Some(DropSlot {
                        col: col_idx,
                        index: col_len,
                    })
            {
                app.drop_target = None;
            }
        })
        .on_payload_drop_as(
            move |app: &mut OmniApp, dragged: &OmniBlockId, _pt: PointerEvent, _| {
                let slot = app
                    .drop_target
                    .filter(|t| t.col == col_idx)
                    .unwrap_or(DropSlot {
                        col: col_idx,
                        index: col_len,
                    });
                app.move_block(*dragged, slot);
                app.dragging = None;
                app.drop_target = None;
            },
        );

    if blocks.is_empty() {
        let hovered = show_drop_indicator(s, end_slot);
        column = column.child(
            row()
                .key(format!("omni-empty-col-{col_idx}"))
                .w_full()
                .h(92.0)
                .center()
                .radius(14.0)
                .fill(if hovered {
                    p.wink_amber.alpha(0.12)
                } else {
                    p.bg_card.alpha(0.42)
                })
                .border(
                    if hovered { 1.5 } else { 1.0 },
                    if hovered {
                        p.wink_amber
                    } else {
                        p.border_bright.alpha(0.75)
                    },
                )
                .border_dash(6.0, 4.0)
                .accepts_payload(|_: &OmniApp, payload| payload.is::<OmniBlockId>())
                .on_payload_hover(move |app: &mut OmniApp, hover: &PayloadHover, _| {
                    if hover.over() {
                        app.drop_target = Some(DropSlot {
                            col: col_idx,
                            index: 0,
                        });
                    } else if hover.left()
                        && app.drop_target
                            == Some(DropSlot {
                                col: col_idx,
                                index: 0,
                            })
                    {
                        app.drop_target = None;
                    }
                })
                .on_payload_drop_as(
                    move |app: &mut OmniApp, dragged: &OmniBlockId, _pt: PointerEvent, _| {
                        app.move_block(
                            *dragged,
                            DropSlot {
                                col: col_idx,
                                index: 0,
                            },
                        );
                        app.dragging = None;
                        app.drop_target = None;
                    },
                )
                .child(
                    text(if hovered {
                        "Release to place block in this column"
                    } else {
                        "Empty column · drag any block here"
                    })
                    .font(type_::CAPTION)
                    .color(if hovered { p.wink_gold } else { p.text_muted }),
                ),
        );
    } else {
        for (block_idx, &id) in blocks.iter().enumerate() {
            let slot = DropSlot {
                col: col_idx,
                index: block_idx,
            };
            if show_drop_indicator(s, slot) {
                column = column.child(drop_indicator(col_idx, block_idx));
            }
            column = column.child(omni_block_chrome(s, id, col_idx, block_idx));
        }

        if show_drop_indicator(s, end_slot) {
            column = column.child(drop_indicator(col_idx, col_len));
        }

        if s.dragging.is_some() {
            let tail_hovered = show_drop_indicator(s, end_slot);
            column = column.child(
                row()
                    .key(format!("omni-col-tail-{col_idx}"))
                    .w_full()
                    .h(42.0)
                    .center()
                    .radius(10.0)
                    .fill(if tail_hovered {
                        p.up_teal.alpha(0.14)
                    } else {
                        p.bg_card.alpha(0.35)
                    })
                    .border(
                        1.0,
                        if tail_hovered {
                            p.up_teal
                        } else {
                            p.border.alpha(0.8)
                        },
                    )
                    .border_dash(5.0, 4.0)
                    .accepts_payload(|_: &OmniApp, payload| payload.is::<OmniBlockId>())
                    .on_payload_hover(move |app: &mut OmniApp, hover: &PayloadHover, _| {
                        if hover.over() {
                            app.drop_target = Some(end_slot);
                        } else if hover.left() && app.drop_target == Some(end_slot) {
                            app.drop_target = None;
                        }
                    })
                    .on_payload_drop_as(
                        move |app: &mut OmniApp, dragged: &OmniBlockId, _pt: PointerEvent, _| {
                            app.move_block(*dragged, end_slot);
                            app.dragging = None;
                            app.drop_target = None;
                        },
                    )
                    .child(
                        text("Drop at bottom")
                            .font(type_::CAPTION)
                            .color(if tail_hovered {
                                p.up_teal
                            } else {
                                p.text_muted
                            }),
                    ),
            );
        }
    }

    column
}

pub fn view_omni(s: &OmniApp, _cx: &mut Cx<OmniApp>) -> El {
    let p = DabaoskiPalette::dark();

    col()
        .key("omni-root")
        .w_full()
        .h_full()
        .fill(p.bg_deep)
        .child(top_command_bar::<OmniApp>(
            &s.shell,
            "Dabaoski Omni · At-a-Glance Authenticator Cockpit",
            OmniApp::lens,
        ))
        .child(quick_ribbon(s))
        .child(
            col()
                .key("omni-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(
                    row()
                        .key("omni-bento-grid")
                        .w_full()
                        .flex_wrap()
                        .padding(12.0)
                        .gap(10.0)
                        .items_start()
                        .child(omni_column(s, 0))
                        .child(omni_column(s, 1))
                        .child(omni_column(s, 2)),
                ),
        )
}

fn on_key_capture(s: &mut OmniApp, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Escape if s.dragging.is_some() => {
            s.dragging = None;
            s.drop_target = None;
            true
        }
        Key::Command('w') => {
            s.shell.send_signal_cmd(HostCmd::Wink);
            let _ = s.shell.session.ctaphid_wink();
            s.shell.session.poll_signal();
            true
        }
        Key::Command('r') => {
            s.shell.session.run_all_flows();
            true
        }
        Key::Command('q') => {
            tx.quit();
            true
        }
        _ => false,
    }
}

fn scene_omni_all_pass(s: &mut OmniApp) {
    s.shell.ensure_art(Arc::new(|| {}));
    s.shell.session.run_all_flows();
}

fn scene_omni_raster(s: &mut OmniApp) {
    s.shell.ensure_art(Arc::new(|| {}));
    s.shell.cut_style = CutStyle::Raster;
    s.shell.session.run_all_flows();
}

fn scene_omni_rollup_demo(s: &mut OmniApp) {
    s.shell.ensure_art(Arc::new(|| {}));
    s.shell.session.run_all_flows();
    s.columns = [
        vec![OmniBlockId::Wire, OmniBlockId::Presence],
        vec![OmniBlockId::Flows, OmniBlockId::Info],
        vec![OmniBlockId::Creds, OmniBlockId::Captouch],
    ];
    s.collapsed.clear();
    s.collapsed.insert(OmniBlockId::Wire);
    s.collapsed.insert(OmniBlockId::Info);
    s.collapsed.insert(OmniBlockId::Creds);
}

pub const OMNI_SCENES: &[(&str, fn(&mut OmniApp))] = &[
    ("all-pass", scene_omni_all_pass),
    ("raster", scene_omni_raster),
    ("rollup-demo", scene_omni_rollup_demo),
];

/// Detect Rune headless tooling flags before `App::new` so `--snap` / `--tree` runs
/// always select `persist = false` (`DabaoskiSession::deterministic_demo()`).
pub fn is_headless_cli() -> bool {
    rune::is_headless()
        || std::env::args().any(|a| {
            matches!(
                a.as_str(),
                "--snap"
                    | "--tree"
                    | "--script"
                    | "--list-scenes"
                    | "--list-windows"
                    | "--frames"
                    | "--strip"
                    | "--video"
                    | "--trace"
            )
        })
}

pub fn run() {
    #[cfg(target_os = "linux")]
    rune::set_app_id("org.rektide.Dabaoski.Omni");

    let persist = !is_headless_cli();
    let (_, initial_prefs) = dabaoski_client::prefs::PrefsStore::open(persist);

    let app = App::new(AppSpec::<OmniApp> {
        setup: Some(|s, waker| s.shell.ensure_art(waker)),
        poll: Some(|s, _t, tx| s.shell.poll(tx)),
        min_size: Some((960.0, 640.0)),
        scenes: OMNI_SCENES,
        ..AppSpec::new(
            "Dabaoski Omni",
            initial_prefs.omni_size,
            || OmniApp::open(false),
            view_omni,
        )
    })
    .init(move || OmniApp::open(persist))
    .on_key_capture(on_key_capture)
    .tab_visits_controls(true)
    .window_options(WindowOptions::default().resizable(true));

    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Mods, Runtime};

    fn subtree_text(rt: &Runtime<OmniApp>, root_key: &str) -> String {
        let els = rt.elements();
        let Some(root_idx) = els
            .iter()
            .position(|e| !e.exiting && e.key.as_deref() == Some(root_key))
        else {
            return String::new();
        };
        let mut out = Vec::new();
        for (idx, el) in els.iter().enumerate() {
            if el.exiting {
                continue;
            }
            let mut cur = Some(idx);
            let mut inside = false;
            while let Some(i) = cur {
                if i == root_idx {
                    inside = true;
                    break;
                }
                cur = els[i].parent;
            }
            if inside && let Some(txt) = &el.text {
                out.push(txt.as_str());
            }
        }
        out.join(" | ")
    }

    fn subtree_keys(rt: &Runtime<OmniApp>, root_key: &str) -> Vec<String> {
        let els = rt.elements();
        let Some(root_idx) = els
            .iter()
            .position(|e| !e.exiting && e.key.as_deref() == Some(root_key))
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (idx, el) in els.iter().enumerate() {
            if el.exiting || idx == root_idx {
                continue;
            }
            let mut cur = el.parent;
            let mut inside = false;
            while let Some(i) = cur {
                if i == root_idx {
                    inside = true;
                    break;
                }
                cur = els[i].parent;
            }
            if inside && let Some(k) = &el.key {
                out.push(k.clone());
            }
        }
        out
    }

    #[test]
    fn omni_single_screen_mounts_all_six_capability_cards_simultaneously() {
        let mut app = OmniApp::open(false);
        scene_omni_all_pass(&mut app);
        let mut rt = Runtime::new(app, view_omni, (1280.0, 840.0), Env::new(true, 1.0));
        rt.frame(0.0);

        for expected_key in [
            "top-command-bar",
            "omni-quick-ribbon",
            "omni-scroll",
            "omni-block-presence",
            "omni-block-captouch",
            "omni-block-info",
            "omni-block-creds",
            "omni-block-flows",
            "omni-block-wire",
            "card-presence",
            "card-captouch",
            "card-ctap-info",
            "card-creds",
            "card-flows",
            "card-wire",
            "omni-drag-presence",
            "omni-rollup-presence",
            "omni-q-rollup-all",
            "omni-q-reset-layout",
        ] {
            assert!(
                rt.find(expected_key).is_some(),
                "Omni dashboard missing expected key: {expected_key}"
            );
        }
    }

    #[test]
    fn omni_cards_and_quick_ribbon_update_live_on_click() {
        let mut app = OmniApp::open(false);
        app.shell.ensure_art(Arc::new(|| {}));
        let mut rt = Runtime::new(app, view_omni, (1280.0, 900.0), Env::new(true, 1.0));
        rt.frame(0.0);

        // 1. Toggle Smooth SVG <-> Pixel 32×32 cut from quick ribbon
        assert_eq!(rt.state.shell.cut_style, CutStyle::League);
        assert!(subtree_text(&rt, "omni-q-cut").contains("Art: Smooth SVG"));
        rt.click("omni-q-cut");
        assert_eq!(rt.state.shell.cut_style, CutStyle::Raster);
        assert!(
            subtree_text(&rt, "omni-q-cut").contains("Art: Pixel 32×32"),
            "quick ribbon cut button did not repaint after click"
        );

        // 2. Click inside PB12 Captouch card to simulate touch and verify live card DOM updates
        assert!(!rt.state.shell.session.snapshot.cap_touched);
        assert!(subtree_text(&rt, "cap-touch-state").contains("IDLE"));
        assert!(subtree_text(&rt, "card-cap-simtouch").contains("Sim Touch PB12"));
        rt.click("card-cap-simtouch");
        assert!(rt.state.shell.session.snapshot.cap_touched);
        assert!(
            subtree_text(&rt, "cap-touch-state").contains("TOUCHED"),
            "captouch card badge stayed frozen after click: {}",
            subtree_text(&rt, "card-captouch")
        );
        assert!(
            subtree_text(&rt, "card-cap-simtouch").contains("Release PB12"),
            "captouch toggle button stayed frozen after click"
        );

        // 3. Click Run All 6 Test-Flows inside Flows card and verify score updates from 2/6 -> 6/6
        assert!(subtree_text(&rt, "card-flows-score").contains("2/6"));
        rt.click("card-run-all-flows");
        assert!(
            subtree_text(&rt, "card-flows-score").contains("6/6"),
            "flows card score stayed frozen after click: {}",
            subtree_text(&rt, "card-flows")
        );

        // 4. Click Clear inside Wire card and verify card text & status banner update live
        assert!(!rt.state.shell.session.wire_logs.is_empty());
        rt.click("card-wire-clear");
        assert!(rt.state.shell.session.wire_logs.is_empty());
        let wire_txt = subtree_text(&rt, "card-wire");
        assert!(
            wire_txt.contains("0 frames captured") && wire_txt.contains("No wire frames captured yet."),
            "wire card stayed frozen after clear: {wire_txt}"
        );
        assert!(
            subtree_text(&rt, "top-command-bar").contains("Wire log cleared"),
            "status banner did not report wire log cleared"
        );

        // 5. Click Wink! in header and verify Presence card & Wire card both update immediately
        let winks_before = rt.state.shell.session.snapshot.wink_bursts;
        rt.click("hdr-wink-btn");
        assert!(rt.state.shell.session.snapshot.wink_bursts > winks_before);
        let presence_txt = subtree_text(&rt, "card-presence");
        assert!(
            presence_txt.contains(&format!("winks: {}", rt.state.shell.session.snapshot.wink_bursts)),
            "presence card did not update wink count live: {presence_txt}"
        );
        assert!(
            !rt.state.shell.session.wire_logs.is_empty()
                && !subtree_text(&rt, "card-wire").contains("0 frames captured"),
            "wire card did not repaint newly captured wink frames"
        );
    }

    #[test]
    fn omni_bento_layout_fits_within_min_size_without_right_edge_clipping() {
        let mut app = OmniApp::open(false);
        scene_omni_all_pass(&mut app);
        let mut rt = Runtime::new(app, view_omni, (960.0, 640.0), Env::new(true, 1.0));
        rt.frame(0.0);

        for col_key in COL_KEYS {
            let (rect, _) = rt
                .presented(col_key)
                .unwrap_or_else(|| panic!("missing column {col_key}"));
            assert!(
                rect[0] >= 0.0 && rect[0] + rect[2] <= 960.5,
                "column {col_key} clipped horizontally at 960px: rect={rect:?}"
            );
        }
    }

    fn settle(rt: &mut Runtime<OmniApp>) {
        for _ in 0..40 {
            rt.frame(1.0 / 30.0);
        }
    }

    #[test]
    fn omni_rollup_toggle_collapses_and_expands_single_block_with_live_badge() {
        let mut app = OmniApp::open(false);
        scene_omni_all_pass(&mut app);
        let mut rt = Runtime::new(app, view_omni, (1280.0, 900.0), Env::new(true, 1.0));
        rt.frame(0.0);

        let (expanded_rect, _) = rt
            .presented("card-presence")
            .expect("expanded presence card");
        assert!(rt.find("card-wink-postcard").is_some());
        assert!(rt.find("presence-status-pill").is_some());

        // Click roll-up toggle -> collapses body while keeping header & live status badge.
        rt.click("omni-rollup-presence");
        settle(&mut rt);
        assert!(rt.state.is_collapsed(OmniBlockId::Presence));
        assert!(
            rt.find("card-wink-postcard").is_none(),
            "body button should unmount when Presence is rolled up"
        );
        assert!(
            rt.find("presence-status-pill").is_some(),
            "live status badge must remain visible when rolled up"
        );
        assert!(subtree_text(&rt, "omni-rollup-presence").contains("▸"));
        let (collapsed_rect, _) = rt
            .presented("card-presence")
            .expect("collapsed presence card");
        assert!(
            collapsed_rect[3] < expanded_rect[3] * 0.5,
            "rolled-up card should shrink dramatically: expanded={}, collapsed={}",
            expanded_rect[3],
            collapsed_rect[3]
        );

        // Click roll-up toggle again -> expands body back.
        rt.click("omni-rollup-presence");
        settle(&mut rt);
        assert!(!rt.state.is_collapsed(OmniBlockId::Presence));
        assert!(rt.find("card-wink-postcard").is_some());
        assert!(subtree_text(&rt, "omni-rollup-presence").contains("▾"));
    }

    #[test]
    fn omni_rollup_all_and_expand_all_toggle_all_six_blocks() {
        let mut app = OmniApp::open(false);
        scene_omni_all_pass(&mut app);
        let mut rt = Runtime::new(app, view_omni, (1280.0, 900.0), Env::new(true, 1.0));
        rt.frame(0.0);

        assert!(!rt.state.all_collapsed());
        assert!(subtree_text(&rt, "omni-q-rollup-all").contains("Roll Up All"));

        rt.click("omni-q-rollup-all");
        assert!(rt.state.all_collapsed());
        assert!(subtree_text(&rt, "omni-q-rollup-all").contains("Expand All"));
        for body_btn in [
            "card-wink-postcard",
            "card-cap-simtouch",
            "card-info-refresh",
            "card-make-es384",
            "card-run-all-flows",
            "card-wire-clear",
        ] {
            assert!(
                rt.find(body_btn).is_none(),
                "body button {body_btn} should be hidden when all blocks are rolled up"
            );
        }
        // All 6 live header badges stay mounted!
        for live_badge in [
            "presence-status-pill",
            "cap-touch-state",
            "card-pin-flag",
            "card-creds-cnt",
            "card-flows-score",
            "card-wire-codec",
        ] {
            assert!(
                rt.find(live_badge).is_some(),
                "live header badge {live_badge} disappeared when rolled up"
            );
        }

        // Expand all back
        rt.click("omni-q-rollup-all");
        assert!(!rt.state.all_collapsed());
        assert!(rt.state.collapsed.is_empty());
        assert!(rt.find("card-wink-postcard").is_some());
        assert!(rt.find("card-wire-clear").is_some());
    }

    #[test]
    fn omni_drag_and_drop_across_and_within_columns_and_reset_layout() {
        let mut app = OmniApp::open(false);
        scene_omni_all_pass(&mut app);
        let mut rt = Runtime::new(app, view_omni, (1280.0, 900.0), Env::new(true, 1.0));
        rt.frame(0.0);

        // 1. Cross-column drag: drag Wire (col 2, idx 1) onto upper half of Presence (col 0, idx 0).
        let (sx, sy) = rt.find("omni-drag-wire").expect("wire drag handle");
        let (pres_rect, _) = rt
            .presented("omni-block-presence")
            .expect("presence block rect");
        let tx = pres_rect[0] + pres_rect[2] * 0.5;
        let ty = pres_rect[1] + pres_rect[3] * 0.2;

        rt.pointer_move(sx, sy);
        rt.pointer_down(sx, sy);
        rt.frame(1.0 / 60.0);
        rt.pointer_move(tx, ty);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.dragging, Some(OmniBlockId::Wire));
        assert_eq!(rt.state.drop_target, Some(DropSlot { col: 0, index: 0 }));
        assert!(
            rt.find("omni-drop-bar-0-0").is_some(),
            "expected drop indicator bar above Presence"
        );

        rt.pointer_up(tx, ty);
        settle(&mut rt);
        assert_eq!(rt.state.dragging, None);
        assert_eq!(
            rt.state.columns[0],
            vec![OmniBlockId::Wire, OmniBlockId::Presence, OmniBlockId::Captouch]
        );
        assert_eq!(rt.state.columns[2], vec![OmniBlockId::Flows]);

        // Verify the rendered tree inside omni-col-left matches the new order.
        let left_blocks: Vec<String> = subtree_keys(&rt, "omni-col-left")
            .into_iter()
            .filter(|k| k.starts_with("omni-block-"))
            .collect();
        assert_eq!(
            left_blocks,
            vec![
                "omni-block-wire".to_string(),
                "omni-block-presence".to_string(),
                "omni-block-captouch".to_string(),
            ]
        );

        // 2. Within-column drag: drag Wire (col 0, idx 0) onto lower half of Presence (col 0, idx 1).
        let (wsx, wsy) = rt.find("omni-drag-wire").expect("wire drag handle in col 0");
        let (pres_rect2, _) = rt
            .presented("omni-block-presence")
            .expect("presence block rect after move");
        let tx2 = pres_rect2[0] + pres_rect2[2] * 0.5;
        let ty2 = pres_rect2[1] + pres_rect2[3] * 0.8;

        rt.pointer_move(wsx, wsy);
        rt.pointer_down(wsx, wsy);
        rt.frame(1.0 / 60.0);
        rt.pointer_move(tx2, ty2);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(tx2, ty2);
        settle(&mut rt);
        assert_eq!(
            rt.state.columns[0],
            vec![OmniBlockId::Presence, OmniBlockId::Wire, OmniBlockId::Captouch]
        );

        // 3. Empty column 2 (drag Flows -> col 1), then drag Info into the empty column 2!
        let (fsx, fsy) = rt.find("omni-drag-flows").expect("flows drag handle");
        let (info_rect, _) = rt.presented("omni-block-info").expect("info block rect");
        rt.pointer_move(fsx, fsy);
        rt.pointer_down(fsx, fsy);
        rt.frame(1.0 / 60.0);
        rt.pointer_move(info_rect[0] + info_rect[2] * 0.5, info_rect[1] + info_rect[3] * 0.2);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(info_rect[0] + info_rect[2] * 0.5, info_rect[1] + info_rect[3] * 0.2);
        settle(&mut rt);
        assert!(rt.state.columns[2].is_empty());
        assert!(
            rt.find("omni-empty-col-2").is_some(),
            "empty column 2 drop placeholder should mount"
        );

        let (isx, isy) = rt.find("omni-drag-info").expect("info drag handle");
        let (ex, ey) = rt.find("omni-empty-col-2").expect("empty col 2 target");
        rt.pointer_move(isx, isy);
        rt.pointer_down(isx, isy);
        rt.frame(1.0 / 60.0);
        rt.pointer_move(ex, ey);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(ex, ey);
        settle(&mut rt);
        assert_eq!(rt.state.columns[2], vec![OmniBlockId::Info]);

        // 4. Escape cancels an in-progress drag without mutating layout.
        let cols_before_esc = rt.state.columns.clone();
        let (isx2, isy2) = rt.find("omni-drag-info").expect("info drag handle in col 2");
        let (pres_rect3, _) = rt
            .presented("omni-block-presence")
            .expect("presence block rect for esc test");
        rt.pointer_move(isx2, isy2);
        rt.pointer_down(isx2, isy2);
        rt.frame(1.0 / 60.0);
        rt.pointer_move(pres_rect3[0] + 40.0, pres_rect3[1] + 16.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.dragging, Some(OmniBlockId::Info));
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        rt.pointer_up(pres_rect3[0] + 40.0, pres_rect3[1] + 16.0);
        settle(&mut rt);
        assert_eq!(rt.state.dragging, None);
        assert_eq!(rt.state.columns, cols_before_esc);

        // 5. Roll up one block, then click Reset Layout -> restores default 3×2 & expands all.
        rt.click("omni-rollup-wire");
        assert!(rt.state.is_collapsed(OmniBlockId::Wire));
        rt.click("omni-q-reset-layout");
        settle(&mut rt);
        assert_eq!(rt.state.columns, OmniBlockId::default_columns());
        assert!(rt.state.collapsed.is_empty());
        assert!(rt.find("card-wire-clear").is_some());
    }

    #[test]
    fn omni_wire_and_headers_never_trigger_paint_keep_shift_bounds_mismatch() {
        let push_n = |app: &mut OmniApp, n: usize, base: u64| {
            for k in 0..n {
                let id = base + k as u64;
                app.shell.session.wire_logs.push(
                    dabaoski_client::signal_link::WireFrameLog {
                        id,
                        uptime_ms: (id as u32) * 120,
                        dir: dabaoski_client::signal_link::WireDir::Rx,
                        channel: dabaoski_client::signal_link::WireChannel::PostcardCobs,
                        summary: format!("CapSample raw={}", 55 + (id % 5)),
                        raw_hex: "01 02 03 04 00".to_string(),
                        byte_len: 5,
                    },
                );
            }
            if app.shell.session.wire_logs.len() > dabaoski_client::MAX_WIRE_LOGS {
                let drain = app.shell.session.wire_logs.len() - dabaoski_client::MAX_WIRE_LOGS;
                app.shell.session.wire_logs.drain(0..drain);
            }
        };

        for (size, scale, reduced_motion, left_col) in [
            (
                (1441.0, 900.0),
                1.0f32,
                false,
                vec![OmniBlockId::Wire, OmniBlockId::Presence, OmniBlockId::Captouch],
            ),
            (
                (1441.0, 900.0),
                1.5f32,
                true,
                vec![OmniBlockId::Wire, OmniBlockId::Info, OmniBlockId::Creds],
            ),
            (
                (1280.0, 900.0),
                1.25f32,
                false,
                vec![OmniBlockId::Wire, OmniBlockId::Flows, OmniBlockId::Presence],
            ),
            (
                (1600.0, 900.0),
                1.0f32,
                false,
                vec![OmniBlockId::Presence, OmniBlockId::Wire],
            ),
        ] {
            let mut app = OmniApp::open(false);
            app.shell.ensure_art(Arc::new(|| {}));
            let remaining: Vec<OmniBlockId> = OmniBlockId::ALL
                .into_iter()
                .filter(|b| !left_col.contains(b))
                .collect();
            let mid = remaining.len() / 2;
            app.columns = [
                left_col,
                remaining[..mid].to_vec(),
                remaining[mid..].to_vec(),
            ];

            let mut rt = Runtime::new(app, view_omni, size, Env::new(true, scale));
            rt.set_system_reduced_motion(reduced_motion);
            rt.set_paint_keep_strict(true);
            rt.frame(0.0);
            settle(&mut rt);

            // 1. Viewport width resize (previously triggered `shift bounds` on every
            //    card header title & subtitle in `omni-col-left`).
            rt.set_viewport((size.0 + 19.0, size.1), scale);
            rt.frame(1.0 / 60.0);
            rt.set_viewport(size, scale);
            rt.frame(1.0 / 60.0);

            // 2. Scroll `omni-scroll` and stream live wire packets across 0 -> 1 -> 10 -> 100 -> 240
            //    plus live Tuning poll ticks with idle settle intervals.
            if let Some((sx, sy)) = rt.find("omni-scroll") {
                rt.wheel(sx, sy, -37.0);
            }
            settle(&mut rt);

            rt.update(|app, _| app.shell.clear_wire_logs());
            rt.frame(1.0 / 60.0);
            let mut base = 1000u64;
            for delta in [1, 1, 8, 1, 1, 88, 1, 1, 138, 1] {
                rt.update(|app, _| push_n(app, delta, base));
                base += delta as u64;
                rt.frame(1.0 / 60.0);
                rt.frame(0.25);
            }

            rt.update(|app, _| {
                app.shell.send_signal_cmd(HostCmd::SetLevel(SignalLevel::Tuning));
            });
            rt.frame(1.0 / 60.0);
            for _ in 0..4 {
                rt.update(|app, tx| {
                    let _ = app.shell.poll(tx);
                });
                rt.frame(1.0 / 60.0);
                rt.frame(0.25);
            }

            // 3. Toggle dynamic badges & buttons across Captouch, Flows, Presence, and Info
            //    (previously triggered `inherited state` on `card-cap-sample` at 1.25x).
            rt.update(|app, _| app.shell.session.set_simulated_touch(true));
            rt.frame(1.0 / 60.0);
            rt.update(|app, _| app.shell.session.set_simulated_touch(false));
            rt.frame(1.0 / 60.0);
            rt.update(|app, _| {
                app.shell.session.run_all_flows();
            });
            rt.frame(1.0 / 60.0);
            rt.update(|app, _| {
                let _ = app.shell.session.ctaphid_wink();
            });
            rt.frame(1.0 / 60.0);

            // 4. Resize once more while scrolled and after live updates.
            rt.set_viewport((size.0 + 23.0, size.1), scale);
            rt.frame(1.0 / 60.0);

            assert_eq!(
                rt.paint_keep_mismatches(),
                0,
                "expected zero paint keep mismatches at size={size:?} scale={scale}"
            );
        }
    }
}
