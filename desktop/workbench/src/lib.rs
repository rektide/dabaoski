//! Spin 2 (`dabaoski-workbench`): Multi-tabbed management, verification & debug workbench.
//!
//! Assembles the full-depth `dabaoski-microapps` capability modules into a cohesive
//! 7-tabbed Rune desktop application with keyboard tab switching (`1..7` / `Ctrl+1..7`),
//! Lebowski crew overview (`Dude` / `Walter` / `Donny`), persistent `figment2`
//! `$XDG_STATE_HOME/dabaoski/state.toml` tab state, and a live telemetry footer.

use std::sync::Arc;

use dabaoski_assets::{DabaoskiPalette, CutStyle, Persona, type_};
use dabaoski_microapps::widgets::{Tone, badge, btn, kv_pill};
use dabaoski_microapps::{
    UiShellState, captouch, creds, flows, info, presence, top_command_bar, wire,
};
use dabaoski_signal::HostCmd;
use rune::tok::motion;
use rune::{
    App, AppSpec, Cursor, Cx, El, Key, KeyEvent, ScrollSpec, Tx, WindowOptions, col, el, row,
    spacer, text,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum WorkbenchTab {
    Overview = 0,
    Presence = 1,
    Captouch = 2,
    Flows = 3,
    Creds = 4,
    Info = 5,
    Wire = 6,
}

impl WorkbenchTab {
    pub const ALL: [Self; 7] = [
        Self::Overview,
        Self::Presence,
        Self::Captouch,
        Self::Flows,
        Self::Creds,
        Self::Info,
        Self::Wire,
    ];

    pub const fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Presence,
            2 => Self::Captouch,
            3 => Self::Flows,
            4 => Self::Creds,
            5 => Self::Info,
            6 => Self::Wire,
            _ => Self::Overview,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Overview => "1 · Overview",
            Self::Presence => "2 · Presence & Wink",
            Self::Captouch => "3 · Captouch",
            Self::Flows => "4 · Test-Flows",
            Self::Creds => "5 · Passkeys & PIN",
            Self::Info => "6 · CTAP & Vendor",
            Self::Wire => "7 · Wire Inspector",
        }
    }
}

pub struct WorkbenchApp {
    pub tab: WorkbenchTab,
    pub shell: UiShellState,
}

impl WorkbenchApp {
    pub fn open(persist: bool) -> Self {
        let shell = UiShellState::open(persist);
        let tab = WorkbenchTab::from_index(shell.prefs.workbench_tab);
        Self { tab, shell }
    }

    pub fn select_tab(&mut self, tab: WorkbenchTab) {
        self.tab = tab;
        let idx = tab as usize;
        self.shell.prefs.workbench_tab = idx;
        let _ = self.shell.prefs_store.update(|p| p.workbench_tab = idx);
    }

    fn lens(s: &mut Self) -> &mut UiShellState {
        &mut s.shell
    }
}

fn tab_strip(s: &WorkbenchApp) -> El {
    let p = DabaoskiPalette::dark();
    let mut bar = row()
        .key("workbench-tab-strip")
        .role("tablist")
        .w_full()
        .px(14.0)
        .py(8.0)
        .flex_wrap()
        .gap(6.0)
        .center_y()
        .fill(p.bg_card)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border);

    for t in WorkbenchTab::ALL {
        let active = s.tab == t;
        bar = bar.child(
            row()
                .key(format!("wb-tab-{}", t as usize))
                .role("tab")
                .label(t.label())
                .focusable(true)
                .cursor(Cursor::Pointer)
                .h(30.0)
                .px(12.0)
                .center()
                .radius(8.0)
                .fill(if active {
                    p.wink_amber.alpha(0.22)
                } else {
                    p.bg_deep
                })
                .hover(p.bg_hover)
                .press(p.wink_amber.alpha(0.28))
                .border(
                    1.0,
                    if active { p.wink_amber } else { p.border },
                )
                .motion(motion::SNAPPY)
                .on_press(move |app: &mut WorkbenchApp| {
                    app.select_tab(t);
                })
                .child(
                    text(t.label())
                        .font(type_::LABEL)
                        .color(if active { p.wink_gold } else { p.text_secondary }),
                ),
        );
    }

    bar.child(spacer()).child(btn(
        "wb-cut-btn",
        match s.shell.cut_style {
            CutStyle::League => "Portraits: Smooth SVG",
            CutStyle::Raster => "Portraits: Pixel 32×32",
        },
        Tone::Neutral,
        true,
        |app: &mut WorkbenchApp| app.shell.toggle_cut_style(),
    ))
}

fn view_overview(s: &WorkbenchApp) -> El {
    let p = DabaoskiPalette::dark();
    let snap = &s.shell.session.snapshot;
    let passed_flows = snap.flow_reports.iter().filter(|r| r.passed).count();

    let crew_card = |key: &'static str,
                     persona: Persona,
                     headline: &'static str,
                     blurb: &'static str,
                     t1: WorkbenchTab,
                     t2: WorkbenchTab|
     -> El {
        let alt_cut = match s.shell.cut_style {
            CutStyle::League => CutStyle::Raster,
            CutStyle::Raster => CutStyle::League,
        };
        let portrait = if let Some(art) = &s.shell.art {
            row()
                .gap(8.0)
                .center_y()
                .child(art.persona_el(
                    match persona {
                        Persona::Dude => "ov-dude-lg",
                        Persona::Walter => "ov-walter-lg",
                        Persona::Donny => "ov-donny-lg",
                    },
                    persona,
                    s.shell.cut_style,
                    72.0,
                ))
                .child(
                    el().size(38.0, 38.0)
                        .radius(8.0)
                        .center()
                        .fill(p.bg_deep)
                        .border(1.0, p.border)
                        .child(art.persona_el(
                            match persona {
                                Persona::Dude => "ov-dude-px",
                                Persona::Walter => "ov-walter-px",
                                Persona::Donny => "ov-donny-px",
                            },
                            persona,
                            alt_cut,
                            32.0,
                        )),
                )
        } else {
            el().size(72.0, 72.0)
        };

        col()
            .key(key)
            .grow(1.0)
            .min_w(300.0)
            .padding(14.0)
            .gap(10.0)
            .radius(14.0)
            .fill(p.bg_card)
            .border(1.0, p.border)
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .center_y()
                    .child(portrait)
                    .child(
                        col()
                            .shrink()
                            .gap(3.0)
                            .child(text(persona.label()).font(type_::HEADING).color(p.text))
                            .child(
                                text(headline)
                                    .font(type_::CAPTION)
                                    .color(p.wink_gold),
                            ),
                    ),
            )
            .child(text(blurb).font(type_::BODY).color(p.text_secondary).wrap())
            .child(
                row()
                    .flex_wrap()
                    .gap(8.0)
                    .child(btn(
                        format!("{key}-go1"),
                        format!("Open {}", t1.label()),
                        Tone::Primary,
                        true,
                        move |app: &mut WorkbenchApp| app.select_tab(t1),
                    ))
                    .child(btn(
                        format!("{key}-go2"),
                        format!("Open {}", t2.label()),
                        Tone::Neutral,
                        true,
                        move |app: &mut WorkbenchApp| app.select_tab(t2),
                    )),
            )
    };

    col()
        .key("wb-overview-panel")
        .w_full()
        .gap(14.0)
        .child(
            row()
                .w_full()
                .padding(14.0)
                .flex_wrap()
                .gap(10.0)
                .center_y()
                .radius(14.0)
                .fill(p.bg_card)
                .border(1.0, p.border_bright)
                .child(kv_pill("Serial / Mux", snap.signal_backend.badge()))
                .child(kv_pill("FIDO HID", snap.ctap_transport.clone()))
                .child(kv_pill(
                    "Captouch",
                    format!("PB{} raw={} (Δ=+{})", snap.cap_pin, snap.cap_raw, snap.cap_delta),
                ))
                .child(kv_pill(
                    "44 KiB RRAM",
                    format!(
                        "{} RKs / {} free",
                        snap.existing_rk_count, snap.remaining_rk_count
                    ),
                ))
                .child(kv_pill("Test-Flows", format!("{passed_flows}/6 passing")))
                .child(kv_pill(
                    "Wire Frames",
                    format!("{} pkts", s.shell.session.wire_logs.len()),
                )),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(12.0)
                .items_start()
                .child(crew_card(
                    "crew-dude",
                    Persona::Dude,
                    "Presence, Virtual-LED & Wink",
                    "Bare Dabao has no onboard LED. The Dude drives Postcard+COBS virtual-LED states, runtime blink cadences, and shares the serial stream cleanly with dabaoski-wink.",
                    WorkbenchTab::Presence,
                    WorkbenchTab::Captouch,
                ))
                .child(crew_card(
                    "crew-walter",
                    Persona::Walter,
                    "Baochip-1x RRAM, Vendor & Wire",
                    "Inspects CTAP 2.1/2.2 GetInfo, encrypted 44 KiB RRAM KV budgets, Vendor 0x44 capability bitmasks, domain-separated 0x42 RawSign, and raw COBS 0x00 / 64B CTAPHID hex packets.",
                    WorkbenchTab::Info,
                    WorkbenchTab::Wire,
                ))
                .child(crew_card(
                    "crew-donny",
                    Persona::Donny,
                    "Passkeys, ClientPIN v2 & Test-Flows",
                    "Enrolls ES256 & ES384 discoverable passkeys, derives WebAuthn PRF secrets, manages ClientPIN v2 & alwaysUv, and runs all 6 multi-ceremony verification test-flows.",
                    WorkbenchTab::Flows,
                    WorkbenchTab::Creds,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .items_start()
                .child(
                    col()
                        .grow(1.0)
                        .child(flows::view_card::<WorkbenchApp>(&s.shell, WorkbenchApp::lens)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .child(wire::view_card::<WorkbenchApp>(&s.shell, WorkbenchApp::lens)),
                ),
        )
}

fn footer_bar(s: &WorkbenchApp) -> El {
    let p = DabaoskiPalette::dark();
    let snap = &s.shell.session.snapshot;
    row()
        .key("workbench-footer")
        .w_full()
        .px(14.0)
        .py(6.0)
        .gap(10.0)
        .center_y()
        .fill(p.bg_surface)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border)
        .child(badge("ft-wire-cnt", format!("{} wire frames", s.shell.session.wire_logs.len()), Tone::Neutral))
        .child(
            text("Keys: 1–7 switch tabs · Ctrl+W trigger wink · Ctrl+R run all 6 test-flows")
                .font(type_::CAPTION)
                .color(p.text_muted),
        )
        .child(spacer())
        .child(
            text(format!(
                "Standalone micro-apps: dabaoski-micro <presence|captouch|info|creds|flows|wire> · Uptime {} ms",
                snap.uptime_ms
            ))
            .font(type_::CAPTION)
            .color(p.text_muted),
        )
}

pub fn view_workbench(s: &WorkbenchApp, _cx: &mut Cx<WorkbenchApp>) -> El {
    let p = DabaoskiPalette::dark();
    let active_panel = match s.tab {
        WorkbenchTab::Overview => view_overview(s),
        WorkbenchTab::Presence => presence::view_full::<WorkbenchApp>(&s.shell, WorkbenchApp::lens),
        WorkbenchTab::Captouch => captouch::view_full::<WorkbenchApp>(&s.shell, WorkbenchApp::lens),
        WorkbenchTab::Flows => flows::view_full::<WorkbenchApp>(&s.shell, WorkbenchApp::lens),
        WorkbenchTab::Creds => creds::view_full::<WorkbenchApp>(&s.shell, WorkbenchApp::lens),
        WorkbenchTab::Info => info::view_full::<WorkbenchApp>(&s.shell, WorkbenchApp::lens),
        WorkbenchTab::Wire => wire::view_full::<WorkbenchApp>(&s.shell, WorkbenchApp::lens),
    };

    col()
        .key("workbench-root")
        .w_full()
        .h_full()
        .fill(p.bg_deep)
        .child(top_command_bar::<WorkbenchApp>(
            &s.shell,
            "Dabaoski Workbench · Multi-Tab Authenticator Management & Debug",
            WorkbenchApp::lens,
        ))
        .child(tab_strip(s))
        .child(
            col()
                .key("wb-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(14.0)
                .scroll(ScrollSpec::default())
                .child(active_panel),
        )
        .child(footer_bar(s))
}

fn on_key_capture(s: &mut WorkbenchApp, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Command(ch @ '1'..='7') => {
            s.select_tab(WorkbenchTab::from_index((*ch as usize) - ('1' as usize)));
            true
        }
        Key::Text(txt) if !tx.text_focused() && matches!(txt.as_bytes(), [b'1'..=b'7']) => {
            s.select_tab(WorkbenchTab::from_index((txt.as_bytes()[0] - b'1') as usize));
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

fn scene_overview(s: &mut WorkbenchApp) {
    s.shell.ensure_art(Arc::new(|| {}));
    s.tab = WorkbenchTab::Overview;
    s.shell.session.run_all_flows();
}

fn scene_flows(s: &mut WorkbenchApp) {
    s.shell.ensure_art(Arc::new(|| {}));
    s.tab = WorkbenchTab::Flows;
    s.shell.session.run_all_flows();
}

fn scene_creds(s: &mut WorkbenchApp) {
    s.shell.ensure_art(Arc::new(|| {}));
    s.tab = WorkbenchTab::Creds;
}

fn scene_wire(s: &mut WorkbenchApp) {
    s.shell.ensure_art(Arc::new(|| {}));
    s.tab = WorkbenchTab::Wire;
}

fn scene_captouch(s: &mut WorkbenchApp) {
    s.shell.ensure_art(Arc::new(|| {}));
    s.tab = WorkbenchTab::Captouch;
}

fn scene_info(s: &mut WorkbenchApp) {
    s.shell.ensure_art(Arc::new(|| {}));
    s.tab = WorkbenchTab::Info;
}

pub const WORKBENCH_SCENES: &[(&str, fn(&mut WorkbenchApp))] = &[
    ("overview", scene_overview),
    ("flows", scene_flows),
    ("creds", scene_creds),
    ("wire", scene_wire),
    ("captouch", scene_captouch),
    ("info", scene_info),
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
    rune::set_app_id("org.rektide.Dabaoski.Workbench");

    let persist = !is_headless_cli();
    let (_, initial_prefs) = dabaoski_client::prefs::PrefsStore::open(persist);

    let app = App::new(AppSpec::<WorkbenchApp> {
        setup: Some(|s, waker| s.shell.ensure_art(waker)),
        poll: Some(|s, _t, tx| s.shell.poll(tx)),
        min_size: Some((900.0, 620.0)),
        scenes: WORKBENCH_SCENES,
        ..AppSpec::new(
            "Dabaoski Workbench",
            initial_prefs.workbench_size,
            || WorkbenchApp::open(false),
            view_workbench,
        )
    })
    .init(move || WorkbenchApp::open(persist))
    .on_key_capture(on_key_capture)
    .tab_visits_controls(true)
    .window_options(WindowOptions::default().resizable(true));

    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use dabaoski_client::ctap::{COSE_ALG_ES256, COSE_ALG_ES384};
    use rune::{Env, Runtime, TextEdit};

    fn subtree_text(rt: &Runtime<WorkbenchApp>, root_key: &str) -> String {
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

    #[test]
    fn workbench_switches_across_all_seven_tabs_cleanly() {
        let mut app = WorkbenchApp::open(false);
        scene_overview(&mut app);
        let mut rt = Runtime::new(app, view_workbench, (1220.0, 800.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("wb-overview-panel").is_some());
        assert!(rt.find("wb-scroll").is_some());

        for (tab_idx, expected_panel_key) in [
            (1, "full-presence"),
            (2, "full-captouch"),
            (3, "full-flows"),
            (4, "full-creds"),
            (5, "full-ctap-info"),
            (6, "full-wire"),
        ] {
            let (x, y) = rt
                .find(&format!("wb-tab-{tab_idx}"))
                .expect("tab button present");
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1.0 / 60.0);
            assert!(
                rt.find(expected_panel_key).is_some(),
                "clicking tab {tab_idx} did not mount {expected_panel_key}"
            );
        }
    }

    #[test]
    fn workbench_text_fields_span_full_width_and_buttons_update_state() {
        let mut app = WorkbenchApp::open(false);
        scene_overview(&mut app);
        let mut rt = Runtime::new(app, view_workbench, (1220.0, 800.0), Env::new(true, 1.0));
        rt.frame(0.0);

        // Toggle portrait cut style from tab strip and verify live state + label update
        assert_eq!(rt.state.shell.cut_style, CutStyle::League);
        assert!(subtree_text(&rt, "wb-cut-btn").contains("Portraits: Smooth SVG"));
        rt.click("wb-cut-btn");
        assert_eq!(rt.state.shell.cut_style, CutStyle::Raster);
        assert!(
            subtree_text(&rt, "wb-cut-btn").contains("Portraits: Pixel 32×32"),
            "wb-cut-btn label did not update after click"
        );

        // Switch to Passkeys & PIN tab and verify text_field bounds span full width
        rt.click("wb-tab-4");
        assert!(rt.find("full-creds").is_some());

        for (field_key, expected_w) in [
            ("pin-cur-input", 160.0f32),
            ("enroll-rp-input", 200.0f32),
            ("enroll-user-input", 190.0f32),
        ] {
            let (rect, _) = rt
                .presented(field_key)
                .unwrap_or_else(|| panic!("missing text field {field_key}"));
            assert!(
                (rect[2] - expected_w).abs() <= 1.0,
                "text field {field_key} width {} did not span full width {expected_w}",
                rect[2]
            );
        }

        // Clear the RP ID field, confirm it STILL spans full width when empty,
        // click near its right edge, type, and verify text updates!
        rt.update(|s, _| s.shell.rp_id_input = TextEdit::new(""));
        rt.frame(1.0 / 60.0);
        let (empty_rect, _) = rt
            .presented("enroll-rp-input")
            .expect("empty enroll-rp-input presented");
        assert!(
            (empty_rect[2] - 200.0).abs() <= 1.0,
            "empty text field collapsed to width {}",
            empty_rect[2]
        );
        let click_x = empty_rect[0] + empty_rect[2] - 12.0;
        let click_y = empty_rect[1] + empty_rect[3] * 0.5;
        rt.pointer_move(click_x, click_y);
        rt.pointer_down(click_x, click_y);
        rt.pointer_up(click_x, click_y);
        rt.frame(1.0 / 60.0);
        rt.key(KeyEvent::from(Key::Text("example.test".to_string())));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.shell.rp_id_input.text, "example.test",
            "clicking right half of empty text_field did not focus & accept typing"
        );

        // Click algorithm toggle button inside Creds tab and verify state + text update
        assert_eq!(rt.state.shell.selected_cose_alg, COSE_ALG_ES384);
        rt.click("enroll-alg-toggle");
        assert_eq!(rt.state.shell.selected_cose_alg, COSE_ALG_ES256);
        assert!(
            subtree_text(&rt, "enroll-alg-toggle").contains("Alg: ES256 (P-256)"),
            "enroll-alg-toggle did not update text after click"
        );
    }
}
