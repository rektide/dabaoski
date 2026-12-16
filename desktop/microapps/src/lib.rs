//! Six composable Rune capability micro-apps (`dabaoski-microapps`) for `Dabaoski`:
//! 1. [`presence`] (`dabaoski-app-presence`) — Virtual-LED, Dude Wink & Blink Studio
//! 2. [`captouch`] (`dabaoski-app-captouch`) — BIO `PB12` Captouch Live Scope & Signal Tuner
//! 3. [`info`] (`dabaoski-app-info`) — CTAP 2.1/2.2 `GetInfo`, 44 KiB RRAM & Vendor `0x40..0x42`
//! 4. [`creds`] (`dabaoski-app-creds`) — Passkey Vault, WebAuthn PRF & `ClientPIN` v2 Manager
//! 5. [`flows`] (`dabaoski-app-flows`) — Whole FIDO2 / CTAP2 / RRAM Test-Flow Suite Runner
//! 6. [`wire`] (`dabaoski-app-wire`) — Postcard+COBS & 64B CTAPHID Live Wire Inspector
//!
//! Each capability can be launched completely standalone ("one thing at a time") AND
//! mounts via generic state-projection lenses (`fn(&mut S) -> &mut UiShellState`) into
//! both `dabaoski-omni` (single-screen at-a-glance Omni app) and `dabaoski-workbench` (multi-tabbed app).

pub mod captouch;
pub mod creds;
pub mod flows;
pub mod info;
pub mod presence;
pub mod widgets;
pub mod wire;

use std::sync::Arc;
use std::time::Duration;

use dabaoski_assets::{DabaoskiArt, DabaoskiPalette, CutStyle, type_};
use dabaoski_client::ctap::COSE_ALG_ES384;
use dabaoski_client::flows::TestFlowId;
use dabaoski_client::prefs::{PrefsStore, UiPrefs};
use dabaoski_client::signal_link::{SignalBackendKind, WireChannel, default_blink_presets};
use dabaoski_client::{DabaoskiSession, TargetMode};
use dabaoski_monitor::WireMode;
use dabaoski_signal::{HostCmd, SignalLevel};
use dabaoski_vendor::raw_sign::RawSignAlgorithm;
use rune::{
    App, AppSpec, Cx, El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, WindowOptions, col, el, row,
    spacer, text,
};

use crate::widgets::{Tone, badge, btn, led_color};

// Only new demo enrollments use these defaults. Assertions use the stored RP ID.
const DEFAULT_RP_ID: &str = "dabaoski.test";
const DEFAULT_USER_NAME: &str = "dude@dabaoski.test";
const RAW_SIGN_RP_ID: &str = "rawsign.dabaoski.test";

/// Individual standalone-launchable capability micro-app identifier.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum MicroAppKind {
    Presence,
    Captouch,
    Info,
    Creds,
    Flows,
    Wire,
}

impl MicroAppKind {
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

    pub const fn window_title(self) -> &'static str {
        match self {
            Self::Presence => "Dabaoski · Presence & Dude Wink Studio",
            Self::Captouch => "Dabaoski · PB12 Captouch Oscilloscope",
            Self::Info => "Dabaoski · CTAP2 & Vendor 0x40 Diagnostics",
            Self::Creds => "Dabaoski · Passkey Vault & ClientPIN v2",
            Self::Flows => "Dabaoski · Whole FIDO2 & RRAM Test-Flows",
            Self::Wire => "Dabaoski · Postcard+COBS & CTAPHID Wire Inspector",
        }
    }

    pub const fn app_id(self) -> &'static str {
        match self {
            Self::Presence => "org.rektide.Dabaoski.Presence",
            Self::Captouch => "org.rektide.Dabaoski.Captouch",
            Self::Info => "org.rektide.Dabaoski.Info",
            Self::Creds => "org.rektide.Dabaoski.Creds",
            Self::Flows => "org.rektide.Dabaoski.Flows",
            Self::Wire => "org.rektide.Dabaoski.Wire",
        }
    }

    pub const fn default_size(self) -> (f32, f32) {
        match self {
            Self::Presence => (860.0, 470.0),
            Self::Captouch => (860.0, 520.0),
            Self::Info => (920.0, 620.0),
            Self::Creds => (960.0, 620.0),
            Self::Flows => (980.0, 620.0),
            Self::Wire => (960.0, 640.0),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WireFilter {
    All,
    PostcardOnly,
    CtapHidOnly,
}

impl WireFilter {
    pub const fn matches(self, ch: WireChannel) -> bool {
        match self {
            Self::All => true,
            Self::PostcardOnly => matches!(ch, WireChannel::PostcardCobs),
            Self::CtapHidOnly => matches!(ch, WireChannel::CtapHid),
        }
    }
}

/// Shared UI domain state slice used by every standalone micro-app, `dabaoski-omni`, and `dabaoski-workbench`.
pub struct UiShellState {
    pub session: DabaoskiSession,
    pub art: Option<DabaoskiArt>,
    pub cut_style: CutStyle,
    pub prefs_store: PrefsStore,
    pub prefs: UiPrefs,
    pub rp_id_input: TextEdit,
    pub user_name_input: TextEdit,
    pub pin_input: TextEdit,
    pub new_pin_input: TextEdit,
    pub raw_domain_tag: TextEdit,
    pub raw_message: TextEdit,
    pub selected_cose_alg: i64,
    pub selected_cred_protect: u64,
    pub enroll_hmac_secret: bool,
    pub selected_flow: TestFlowId,
    pub wire_filter: WireFilter,
    blink_preset_idx: usize,
}

impl UiShellState {
    pub fn open(persist_prefs: bool) -> Self {
        let (prefs_store, prefs) = PrefsStore::open(persist_prefs);
        let cut_style = if prefs.cut_style == "raster" {
            CutStyle::Raster
        } else {
            CutStyle::League
        };
        let target_mode = if prefs.target_mode == "sim" {
            TargetMode::Simulated
        } else {
            TargetMode::Auto
        };
        let session = if !persist_prefs {
            DabaoskiSession::deterministic_demo()
        } else {
            DabaoskiSession::connect(target_mode, WireMode::Postcard, prefs.sim_auto_touch)
        };

        Self {
            session,
            art: None,
            cut_style,
            prefs_store,
            prefs,
            rp_id_input: TextEdit::new(DEFAULT_RP_ID),
            user_name_input: TextEdit::new(DEFAULT_USER_NAME),
            pin_input: TextEdit::new("123456"),
            new_pin_input: TextEdit::new("123456"),
            raw_domain_tag: TextEdit::new("ssh-agent-v1"),
            raw_message: TextEdit::new("The rug really tied the stack together."),
            selected_cose_alg: COSE_ALG_ES384,
            selected_cred_protect: 1,
            enroll_hmac_secret: true,
            selected_flow: TestFlowId::TransportAndWink,
            wire_filter: WireFilter::All,
            blink_preset_idx: 0,
        }
    }

    pub fn ensure_art(&mut self, waker: rune::Waker) {
        if self.art.is_none() {
            self.art = DabaoskiArt::load_warm(waker).ok();
        }
    }

    pub fn toggle_cut_style(&mut self) {
        self.cut_style = match self.cut_style {
            CutStyle::League => CutStyle::Raster,
            CutStyle::Raster => CutStyle::League,
        };
        let tag = match self.cut_style {
            CutStyle::League => "league",
            CutStyle::Raster => "raster",
        };
        self.prefs.cut_style = tag.to_string();
        let _ = self.prefs_store.update(|p| p.cut_style = tag.to_string());
    }

    pub fn toggle_target_mode(&mut self) {
        let next = match self.session.target_mode {
            TargetMode::Auto => TargetMode::Simulated,
            TargetMode::Simulated => TargetMode::Auto,
        };
        self.session.switch_target(next, self.prefs.sim_auto_touch);
        let tag = match next {
            TargetMode::Auto => "auto",
            TargetMode::Simulated => "sim",
        };
        let _ = self.prefs_store.update(|p| p.target_mode = tag.to_string());
    }

    pub fn send_signal_cmd(&mut self, cmd: HostCmd) {
        let _ = self.session.send_signal_cmd(cmd);
        self.session.poll_signal();
    }

    pub fn clear_wire_logs(&mut self) {
        self.session.wire_logs.clear();
        self.session.snapshot.last_status_banner = "Wire log cleared".to_string();
    }

    pub fn cycle_blink_preset(&mut self) {
        let presets = default_blink_presets();
        self.blink_preset_idx = (self.blink_preset_idx + 1) % presets.len();
        let (_, cfg) = presets[self.blink_preset_idx];
        self.send_signal_cmd(HostCmd::SetBlink(cfg));
    }

    pub fn effective_pin(&self) -> Option<String> {
        let typed = self.pin_input.text.trim();
        if !typed.is_empty() && self.session.snapshot.pin_configured {
            Some(typed.to_string())
        } else {
            self.session.active_pin_or_none()
        }
    }

    pub fn apply_pin_change(&mut self) {
        let cur = self.pin_input.text.trim().to_string();
        let new_pin = self.new_pin_input.text.trim().to_string();
        if new_pin.is_empty() {
            self.session.snapshot.last_status_banner = "Enter a non-empty New PIN".to_string();
            return;
        }
        let cur_opt = (!cur.is_empty()).then_some(cur.as_str());
        match self.session.configure_pin(cur_opt, &new_pin) {
            Ok(()) => {
                self.pin_input = TextEdit::new(new_pin);
            }
            Err(e) => self.session.snapshot.last_status_banner = e,
        }
    }

    pub fn enumerate_with_form_pin(&mut self) {
        let pin = if !self.pin_input.text.trim().is_empty() {
            self.pin_input.text.trim().to_string()
        } else {
            match self.session.ensure_demo_pin("123456") {
                Ok(p) => {
                    self.pin_input = TextEdit::new(p.clone());
                    p
                }
                Err(e) => {
                    self.session.snapshot.last_status_banner = e;
                    return;
                }
            }
        };
        if let Err(e) = self.session.refresh_credentials(&pin) {
            self.session.snapshot.last_status_banner = e;
        }
    }

    pub fn enroll_from_form(&mut self) {
        let rp = {
            let t = self.rp_id_input.text.trim();
            if t.is_empty() { DEFAULT_RP_ID } else { t }
        }
        .to_string();
        let user = {
            let t = self.user_name_input.text.trim();
            if t.is_empty() { DEFAULT_USER_NAME } else { t }
        }
        .to_string();
        let pin = self.effective_pin();
        let prot = (self.selected_cred_protect > 1).then_some(self.selected_cred_protect);
        if let Err(e) = self.session.make_passkey(
            &rp,
            &user,
            self.selected_cose_alg,
            true,
            prot,
            self.enroll_hmac_secret,
            None,
            pin.as_deref(),
        ) {
            self.session.snapshot.last_status_banner = e;
        }
    }

    pub fn run_quick_raw_sign(&mut self) {
        let tag = {
            let t = self.raw_domain_tag.text.trim();
            if t.is_empty() { "cli-sign-v1" } else { t }
        }
        .to_string();
        let msg = self.raw_message.text.as_bytes().to_vec();
        let pin = self.effective_pin();
        match self.session.make_passkey(
            RAW_SIGN_RP_ID,
            "walter@dabaoski.test",
            COSE_ALG_ES384,
            true,
            None,
            false,
            None,
            pin.as_deref(),
        ) {
            Ok(cred) => {
                if let Err(e) = self.session.vendor_raw_sign(
                    &cred.cred_id,
                    RawSignAlgorithm::Es384,
                    &tag,
                    &msg,
                    Some(RAW_SIGN_RP_ID),
                ) {
                    self.session.snapshot.last_status_banner = e;
                }
            }
            Err(e) => self.session.snapshot.last_status_banner = e,
        }
    }

    /// Poll non-blocking Postcard+COBS serial/mux frames. Schedules a timer ONLY while
    /// live `SignalLevel::Tuning` captouch sampling or USB serial polling is active.
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let mut changed = self.session.poll_signal();
        if self.session.snapshot.signal_level >= SignalLevel::Tuning {
            changed |= self.session.tick_simulated_tuning();
            tx.wake_after(Duration::from_millis(250));
        } else if self.session.signal.kind != SignalBackendKind::SimulatedPostcard
            || !self.session.is_simulated()
        {
            // Live hardware USB serial / mux check when active window is open.
            tx.wake_after(Duration::from_millis(120));
        }
        changed
    }
}

/// Shared mission-control header strip used across standalone micro-apps, Omni, and Workbench.
pub fn top_command_bar<S: 'static>(
    s: &UiShellState,
    app_title: &'static str,
    lens: fn(&mut S) -> &mut UiShellState,
) -> El {
    let p = DabaoskiPalette::dark();
    let snap = &s.session.snapshot;
    let led_col = led_color(&p, snap.led);

    let brand_mark = if let Some(art) = &s.art {
        art.counterpart_el("hdr-counterpart-mark", 26.0)
    } else {
        el().size(26.0, 26.0).radius(6.0).fill(p.wink_vermilion)
    };

    let is_live = snap.signal_backend != SignalBackendKind::SimulatedPostcard
        || !s.session.is_simulated();
    let (sig_label, sig_tone) = if is_live {
        ("USB LIVE", Tone::Green)
    } else {
        ("SIM-DABAO", Tone::Amber)
    };
    let target_label = match s.session.target_mode {
        TargetMode::Auto => "Target: Auto",
        TargetMode::Simulated => "Target: Sim",
    };

    row()
        .key("top-command-bar")
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(6.0)
        .center_y()
        .fill(p.bg_surface)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .child(brand_mark)
        .child(
            col()
                .shrink()
                .min_w(0.0)
                .items_start()
                .gap(2.0)
                .child(
                    text(app_title)
                        .font(type_::HEADING)
                        .color(p.text)
                        .max_w_full()
                        .truncate(),
                )
                .child(
                    text(&snap.last_status_banner)
                        .font(type_::CAPTION)
                        .color(p.text_secondary)
                        .max_w_full()
                        .truncate(),
                ),
        )
        .child(spacer())
        .child(
            row()
                .key("hdr-led-pill")
                .h(24.0)
                .px(8.0)
                .gap(5.0)
                .center()
                .radius(12.0)
                .fill(led_col.alpha(0.18))
                .border(1.5, led_col)
                .child(el().size(7.0, 7.0).radius(3.5).fill(led_col))
                .child(text(snap.led.label()).font(type_::CAPTION).color(p.cream)),
        )
        .child(badge("hdr-sig-link", sig_label, sig_tone))
        .child(btn(
            "hdr-target-btn",
            target_label,
            Tone::Neutral,
            true,
            move |root: &mut S| {
                lens(root).toggle_target_mode();
            },
        ))
        .child(btn("hdr-wink-btn", "Wink!", Tone::Primary, true, move |root: &mut S| {
            let st = lens(root);
            st.send_signal_cmd(HostCmd::Wink);
            let _ = st.session.ctaphid_wink();
            st.session.poll_signal();
        }))
        .child(btn("hdr-run-all-btn", "Run 6 Flows", Tone::Amber, true, move |root: &mut S| {
            lens(root).session.run_all_flows();
        }))
}

pub fn view_standalone(kind: MicroAppKind, s: &UiShellState) -> El {
    let p = DabaoskiPalette::dark();
    let content = match kind {
        MicroAppKind::Presence => presence::view_full::<UiShellState>(s, |x| x),
        MicroAppKind::Captouch => captouch::view_full::<UiShellState>(s, |x| x),
        MicroAppKind::Info => info::view_full::<UiShellState>(s, |x| x),
        MicroAppKind::Creds => creds::view_full::<UiShellState>(s, |x| x),
        MicroAppKind::Flows => flows::view_full::<UiShellState>(s, |x| x),
        MicroAppKind::Wire => wire::view_full::<UiShellState>(s, |x| x),
    };

    col()
        .key("microapp-root")
        .w_full()
        .h_full()
        .fill(p.bg_deep)
        .child(top_command_bar::<UiShellState>(s, kind.window_title(), |x| x))
        .child(
            col()
                .key("micro-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(14.0)
                .scroll(ScrollSpec::default())
                .child(content),
        )
}

fn scene_raster(s: &mut UiShellState) {
    s.ensure_art(Arc::new(|| {}));
    s.cut_style = CutStyle::Raster;
}

fn scene_all_flows(s: &mut UiShellState) {
    s.ensure_art(Arc::new(|| {}));
    s.session.run_all_flows();
}

pub const MICRO_SCENES: &[(&str, fn(&mut UiShellState))] = &[
    ("raster", scene_raster),
    ("all-flows", scene_all_flows),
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

fn on_micro_key_capture(s: &mut UiShellState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Command('q') => {
            tx.quit();
            true
        }
        Key::Command('r') => {
            s.send_signal_cmd(HostCmd::GetStatus);
            s.send_signal_cmd(HostCmd::SampleCap);
            let _ = s.session.refresh_ctap_info();
            let _ = s.session.refresh_vendor_telemetry();
            s.session.run_all_flows();
            true
        }
        Key::Command('w') => {
            s.send_signal_cmd(HostCmd::Wink);
            let _ = s.session.ctaphid_wink();
            s.session.poll_signal();
            true
        }
        Key::Text(txt) if ev.mods.alt && txt.eq_ignore_ascii_case("w") => {
            s.send_signal_cmd(HostCmd::Wink);
            let _ = s.session.ctaphid_wink();
            s.session.poll_signal();
            true
        }
        _ => false,
    }
}

/// Launch a single capability micro-app window ("one thing at a time").
pub fn run_standalone_microapp(kind: MicroAppKind) {
    #[cfg(target_os = "linux")]
    rune::set_app_id(kind.app_id());

    let persist = !is_headless_cli();
    let view_fn: fn(&UiShellState, &mut Cx<UiShellState>) -> El = match kind {
        MicroAppKind::Presence => |s, _| view_standalone(MicroAppKind::Presence, s),
        MicroAppKind::Captouch => |s, _| view_standalone(MicroAppKind::Captouch, s),
        MicroAppKind::Info => |s, _| view_standalone(MicroAppKind::Info, s),
        MicroAppKind::Creds => |s, _| view_standalone(MicroAppKind::Creds, s),
        MicroAppKind::Flows => |s, _| view_standalone(MicroAppKind::Flows, s),
        MicroAppKind::Wire => |s, _| view_standalone(MicroAppKind::Wire, s),
    };

    let app = App::new(AppSpec::<UiShellState> {
        setup: Some(|s, waker| s.ensure_art(waker)),
        poll: Some(|s, _t, tx| s.poll(tx)),
        min_size: Some((640.0, 420.0)),
        scenes: MICRO_SCENES,
        ..AppSpec::new(
            kind.window_title(),
            kind.default_size(),
            || UiShellState::open(false),
            view_fn,
        )
    })
    .init(move || UiShellState::open(persist))
    .on_key_capture(on_micro_key_capture)
    .tab_visits_controls(true)
    .window_options(WindowOptions::default().resizable(true));

    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn all_six_standalone_microapps_mount_and_render_headlessly() {
        for kind in MicroAppKind::ALL {
            let mut state = UiShellState::open(false);
            state.ensure_art(Arc::new(|| {}));
            let view_fn: fn(&UiShellState, &mut Cx<UiShellState>) -> El = match kind {
                MicroAppKind::Presence => |s, _| view_standalone(MicroAppKind::Presence, s),
                MicroAppKind::Captouch => |s, _| view_standalone(MicroAppKind::Captouch, s),
                MicroAppKind::Info => |s, _| view_standalone(MicroAppKind::Info, s),
                MicroAppKind::Creds => |s, _| view_standalone(MicroAppKind::Creds, s),
                MicroAppKind::Flows => |s, _| view_standalone(MicroAppKind::Flows, s),
                MicroAppKind::Wire => |s, _| view_standalone(MicroAppKind::Wire, s),
            };
            let mut rt = Runtime::new(state, view_fn, kind.default_size(), Env::new(true, 1.0));
            rt.set_paint_keep_strict(true);
            rt.frame(0.0);
            assert!(
                rt.find("top-command-bar").is_some(),
                "micro-app {kind:?} missing top command bar"
            );
            assert!(
                rt.find("microapp-root").is_some(),
                "micro-app {kind:?} missing root"
            );
            let (w, h) = kind.default_size();
            rt.set_viewport((w + 23.0, h), 1.0);
            rt.frame(1.0 / 60.0);
            rt.set_viewport((w, h), 1.0);
            rt.frame(1.0 / 60.0);
            assert_eq!(
                rt.paint_keep_mismatches(),
                0,
                "micro-app {kind:?} triggered paint keep mismatch on resize"
            );
        }
    }
}
