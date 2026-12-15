//! Spin 1 (`baosk-omni`): Single-screen "at-a-glance Omni" Rune application.
//!
//! Packs all six `le-baoski` capabilities (Presence & Dude Wink, `PB12` Captouch
//! Oscilloscope, CTAP 2.1/2.2 & Vendor `0x40` RRAM Diagnostics, Passkey & PIN v2
//! Vault, all 6 Whole Test-Flows, and the Postcard+COBS + CTAPHID Wire Ticker)
//! plus a Quick-Fire Action Ribbon onto one dense bento screen with zero tabs.

use std::sync::Arc;

use baosk_assets::{BaoskPalette, CutStyle, type_};
use baosk_microapps::widgets::{Tone, btn};
use baosk_microapps::{
    UiShellState, captouch, creds, flows, info, presence, top_command_bar, wire,
};
use baosk_signal::{HostCmd, SignalLevel};
use rune::{App, AppSpec, Cx, El, Key, KeyEvent, ScrollSpec, Tx, WindowOptions, col, region, row, spacer, text};

pub struct OmniApp {
    pub shell: UiShellState,
}

impl OmniApp {
    pub fn open(persist: bool) -> Self {
        Self {
            shell: UiShellState::open(persist),
        }
    }

    fn lens(s: &mut Self) -> &mut UiShellState {
        &mut s.shell
    }
}

fn quick_ribbon(s: &OmniApp) -> El {
    let p = BaoskPalette::dark();
    let snap = &s.shell.session.snapshot;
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
            let _ = a.shell.session.send_signal_cmd(HostCmd::Ping);
        }))
        .child(btn("omni-q-cap", "Sample PB12", Tone::Neutral, true, |a: &mut OmniApp| {
            let _ = a.shell.session.send_signal_cmd(HostCmd::SampleCap);
        }))
        .child(btn(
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
                let _ = a.shell.session.send_signal_cmd(HostCmd::SetLevel(next));
            },
        ))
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
        .child(btn(
            "omni-q-cut",
            match s.shell.cut_style {
                CutStyle::League => "Art: Smooth SVG",
                CutStyle::Raster => "Art: Pixel 32×32",
            },
            Tone::Neutral,
            true,
            |a: &mut OmniApp| a.shell.toggle_cut_style(),
        ))
}

pub fn view_omni(s: &OmniApp, _cx: &mut Cx<OmniApp>) -> El {
    let p = BaoskPalette::dark();

    let col_left = col()
        .key("omni-col-left")
        .grow(1.0)
        .min_w(340.0)
        .gap(10.0)
        .child(region("card-presence", || {
            presence::view_card::<OmniApp>(&s.shell, OmniApp::lens)
        }))
        .child(region("card-captouch", || {
            captouch::view_card::<OmniApp>(&s.shell, OmniApp::lens)
        }));

    let col_mid = col()
        .key("omni-col-mid")
        .grow(1.05)
        .min_w(350.0)
        .gap(10.0)
        .child(region("card-ctap-info", || {
            info::view_card::<OmniApp>(&s.shell, OmniApp::lens)
        }))
        .child(region("card-creds", || {
            creds::view_card::<OmniApp>(&s.shell, OmniApp::lens)
        }));

    let col_right = col()
        .key("omni-col-right")
        .grow(1.15)
        .min_w(380.0)
        .gap(10.0)
        .child(region("card-flows", || {
            flows::view_card::<OmniApp>(&s.shell, OmniApp::lens)
        }))
        .child(region("card-wire", || {
            wire::view_card::<OmniApp>(&s.shell, OmniApp::lens)
        }));

    col()
        .key("omni-root")
        .w_full()
        .h_full()
        .fill(p.bg_deep)
        .child(top_command_bar::<OmniApp>(
            &s.shell,
            "le-baoski Omni · At-a-Glance Authenticator Cockpit",
            OmniApp::lens,
        ))
        .child(quick_ribbon(s))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(
                    row()
                        .key("omni-bento-grid")
                        .w_full()
                        .padding(12.0)
                        .gap(10.0)
                        .items_start()
                        .child(col_left)
                        .child(col_mid)
                        .child(col_right),
                ),
        )
}

fn on_key_capture(s: &mut OmniApp, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Command('w') => {
            let _ = s.shell.session.send_signal_cmd(HostCmd::Wink);
            let _ = s.shell.session.ctaphid_wink();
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

pub const OMNI_SCENES: &[(&str, fn(&mut OmniApp))] = &[
    ("all-pass", scene_omni_all_pass),
    ("raster", scene_omni_raster),
];

/// Detect Rune headless tooling flags before `App::new` so `--snap` / `--tree` runs
/// always select `persist = false` (`BaoskSession::deterministic_demo()`).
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
    rune::set_app_id("org.rektide.Baosk.Omni");

    let persist = !is_headless_cli();
    let (_, initial_prefs) = baosk_client::prefs::PrefsStore::open(persist);

    let app = App::new(AppSpec::<OmniApp> {
        setup: Some(|s, waker| s.shell.ensure_art(waker)),
        poll: Some(|s, _t, tx| s.shell.poll(tx)),
        min_size: Some((960.0, 640.0)),
        scenes: OMNI_SCENES,
        ..AppSpec::new(
            "le-baoski Omni",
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
    use rune::{Env, Runtime};

    #[test]
    fn omni_single_screen_mounts_all_six_capability_cards_simultaneously() {
        let mut app = OmniApp::open(false);
        scene_omni_all_pass(&mut app);
        let mut rt = Runtime::new(app, view_omni, (1280.0, 840.0), Env::new(true, 1.0));
        rt.frame(0.0);

        for expected_key in [
            "top-command-bar",
            "omni-quick-ribbon",
            "card-presence",
            "card-captouch",
            "card-ctap-info",
            "card-creds",
            "card-flows",
            "card-wire",
        ] {
            assert!(
                rt.find(expected_key).is_some(),
                "Omni dashboard missing expected card key: {expected_key}"
            );
        }
    }
}
