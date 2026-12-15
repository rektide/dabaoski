//! Minimal invisible backgrounded Rune overlay tool (`baosk-wink`) for `le-baoski`.
//!
//! Stays completely invisible at 0 Hz CPU in the background, listening for
//! Postcard+COBS (`0x00`-delimited `baosk_signal::wire::PostcardCodec`) device frames
//! over USB CDC-ACM (`/dev/serial/by-id/*Baochip*` or `/dev/ttyACM0`) and mirroring
//! them over a local Postcard+COBS fan-out Unix domain socket (`$XDG_RUNTIME_DIR/baosk/postcard-mux.sock`)
//! so management/debug tools can run simultaneously without serial TTY contention.
//!
//! When a `SignalEvent::Wink` arrives, pops up a non-focus-stealing Wayland layer-shell
//! (or XWayland click-through) [`rune::App::overlay`] built entirely around `dude.svg`
//! and the `32×32` pixel-raster Dude from `~/src/lebaosite`, pulses through the device's
//! [`BlinkConfig`] cycles, and vanishes back into invisibility.

pub mod mux;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use baosk_assets::{BaoskPalette, CutStyle, WinkArt};
use baosk_monitor::WireMode;
use baosk_signal::{AckKind, BlinkConfig, SignalEvent};
use rune::tok::motion;
use rune::{
    Align, App, AppSpec, Color, Cx, El, OverlayHandle, OverlayInput, OverlayOptions, OverlaySpec,
    ScreenEdge, Tx, col, el, row,
};

/// Logical dimensions of the floating Dude wink overlay surface (in points).
pub const WINK_OVERLAY_SIZE: (f32, f32) = (236.0, 236.0);

/// Linger duration after the final blink ON pulse before hiding the overlay.
const POST_WINK_HOLD_MS: u64 = 220;

/// Options controlling how `baosk-wink` runs.
#[derive(Clone, Debug)]
pub struct WinkDaemonConfig {
    /// Explicit serial port override (auto-discovers Baochip CDC-ACM when `None`).
    pub port: Option<PathBuf>,
    /// Wire framing mode (defaults to `WireMode::Postcard` — Postcard + COBS).
    pub wire: WireMode,
    /// Primary portrait cut (`League` smooth `dude.svg` or `Raster` 32x32 pixel Dude).
    pub primary_cut: CutStyle,
    /// Also pop up when `SignalEvent::UpPrompt` asks for physical PB12 touch.
    pub also_up_prompt: bool,
    /// Screen edge for the non-activating overlay.
    pub edge: ScreenEdge,
    /// Alignment along `edge`.
    pub align: Align,
    /// Start visible immediately for visual inspection (`--preview`).
    pub preview_on_start: bool,
}

impl Default for WinkDaemonConfig {
    fn default() -> Self {
        Self {
            port: None,
            wire: WireMode::Postcard,
            primary_cut: CutStyle::League,
            also_up_prompt: false,
            edge: ScreenEdge::Top,
            align: Align::End,
            preview_on_start: false,
        }
    }
}

/// Active blink animation state machine driven strictly while visible (0 timers at rest).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlinkBurst {
    /// Total blink cycles (`0` = continuous until explicit stop, `>0` = bounded wink).
    pub total_cycles: u8,
    /// Current 0-based cycle index.
    pub cycle_index: u8,
    /// Whether the virtual LED halo is currently in its lit ON half-period.
    pub lit: bool,
    /// Duration of each ON phase.
    pub on_ms: u16,
    /// Duration of each OFF phase.
    pub off_ms: u16,
    /// Deadline for the next phase flip (or hide), in `Instant` monotonic time.
    pub next_deadline: Option<Instant>,
    /// Whether we are in the short post-burst hold before hiding.
    pub holding_to_hide: bool,
}

impl BlinkBurst {
    pub fn start_wink(cfg: BlinkConfig, now: Instant) -> Self {
        let cycles = if cfg.count == 0 {
            BlinkConfig::DEFAULT_WINK.count
        } else {
            cfg.count
        };
        let on_ms = cfg.on_ms.clamp(40, 2000);
        let off_ms = cfg.off_ms.clamp(40, 2000);
        Self {
            total_cycles: cycles,
            cycle_index: 0,
            lit: true,
            on_ms,
            off_ms,
            next_deadline: Some(now + Duration::from_millis(u64::from(on_ms))),
            holding_to_hide: false,
        }
    }

    pub fn start_continuous(cfg: BlinkConfig, now: Instant) -> Self {
        let on_ms = cfg.on_ms.clamp(60, 2000);
        let off_ms = cfg.off_ms.clamp(60, 2000);
        Self {
            total_cycles: 0,
            cycle_index: 0,
            lit: true,
            on_ms,
            off_ms,
            next_deadline: Some(now + Duration::from_millis(u64::from(on_ms))),
            holding_to_hide: false,
        }
    }

    /// Advance the burst at `now`, returning `(changed, should_hide, next_wake)`.
    pub fn step(&mut self, now: Instant) -> (bool, bool, Option<Duration>) {
        let Some(deadline) = self.next_deadline else {
            return (false, false, None);
        };
        if now < deadline {
            return (false, false, Some(deadline.saturating_duration_since(now)));
        }
        if self.holding_to_hide {
            self.next_deadline = None;
            self.lit = false;
            return (true, true, None);
        }
        if self.lit {
            // Finished an ON pulse.
            if self.total_cycles > 0 && self.cycle_index + 1 >= self.total_cycles {
                // Final ON pulse finished -> brief warm hold then hide.
                self.lit = false;
                self.holding_to_hide = true;
                let hold = Duration::from_millis(POST_WINK_HOLD_MS);
                self.next_deadline = Some(now + hold);
                return (true, false, Some(hold));
            }
            self.lit = false;
            let wait = Duration::from_millis(u64::from(self.off_ms));
            self.next_deadline = Some(now + wait);
            (true, false, Some(wait))
        } else {
            // Finished an OFF gap -> advance to next ON pulse.
            self.cycle_index = self.cycle_index.wrapping_add(1);
            self.lit = true;
            let wait = Duration::from_millis(u64::from(self.on_ms));
            self.next_deadline = Some(now + wait);
            (true, false, Some(wait))
        }
    }
}

/// Overlay state for `baosk-wink`.
pub struct WinkState {
    pub art: Option<WinkArt>,
    pub primary_cut: CutStyle,
    pub blink_cfg: BlinkConfig,
    pub burst: Option<BlinkBurst>,
    pub up_active: bool,
    pub visible: bool,
    pub wink_count: u64,
    pub overlay_handle: Option<OverlayHandle<WinkState>>,
}

impl WinkState {
    pub fn new(primary_cut: CutStyle) -> Self {
        Self {
            art: None,
            primary_cut,
            blink_cfg: BlinkConfig::DEFAULT_WINK,
            burst: None,
            up_active: false,
            visible: false,
            wink_count: 0,
            overlay_handle: None,
        }
    }

    pub fn ensure_art(&mut self, waker: rune::Waker) {
        if self.art.is_none() {
            self.art = WinkArt::load_warm(waker).ok();
        }
    }

    /// Apply a decoded `SignalEvent`, returning `Some(true)` to show overlay,
    /// `Some(false)` to hide overlay, or `None` for no visibility change.
    pub fn apply_signal_event(
        &mut self,
        event: SignalEvent,
        also_up_prompt: bool,
        now: Instant,
    ) -> (bool, Option<bool>, Option<Duration>) {
        match event {
            SignalEvent::BlinkInfo { blink } | SignalEvent::StatusSnapshot { blink, .. } => {
                // Keep device-configured bounded blink if count > 0, else retain DEFAULT_WINK for winks.
                if blink.count > 0 {
                    self.blink_cfg = blink.validated();
                }
                (false, None, None)
            }
            SignalEvent::Wink { active: true } | SignalEvent::Ack { cmd: AckKind::Wink } => {
                self.wink_count = self.wink_count.saturating_add(1);
                self.up_active = false;
                let burst = BlinkBurst::start_wink(self.blink_cfg, now);
                let wake = burst.next_deadline.map(|d| d.saturating_duration_since(now));
                self.burst = Some(burst);
                self.visible = true;
                (true, Some(true), wake)
            }
            SignalEvent::Wink { active: false } => {
                if self.visible && !self.up_active {
                    self.burst = None;
                    self.visible = false;
                    return (true, Some(false), None);
                }
                (false, None, None)
            }
            SignalEvent::UpPrompt if also_up_prompt => {
                self.up_active = true;
                let burst = BlinkBurst::start_continuous(BlinkConfig::DEFAULT_UP_PROMPT, now);
                let wake = burst.next_deadline.map(|d| d.saturating_duration_since(now));
                self.burst = Some(burst);
                self.visible = true;
                (true, Some(true), wake)
            }
            SignalEvent::UpConfirmed | SignalEvent::UpDeclined | SignalEvent::UpCancelled
                if also_up_prompt && self.up_active =>
            {
                self.up_active = false;
                self.burst = None;
                self.visible = false;
                (true, Some(false), None)
            }
            _ => (false, None, None),
        }
    }
}

pub fn setup_overlay(s: &mut WinkState, waker: rune::Waker) {
    s.ensure_art(waker);
}

pub fn poll_overlay(s: &mut WinkState, _t: f64, tx: &mut Tx) -> bool {
    let Some(mut burst) = s.burst else {
        return false;
    };
    let (changed, should_hide, next_wake) = burst.step(Instant::now());
    if should_hide {
        s.burst = None;
        s.visible = false;
        if let Some(handle) = &s.overlay_handle {
            handle.hide();
        }
        return true;
    }
    s.burst = Some(burst);
    if let Some(wait) = next_wake {
        tx.wake_after(wait);
    }
    changed
}

/// Pure Dude + pixel-raster visual wink interface: no buttons, no text clutter —
/// `dude.svg` and the `32×32` pixel-raster Dude are the entire visual surface.
pub fn view_wink(s: &WinkState, _cx: &mut Cx<WinkState>) -> El {
    let p = BaoskPalette::dark();
    let lit = s.burst.is_some_and(|b| b.lit);
    let accent = if s.up_active {
        p.up_teal
    } else if lit {
        p.wink_amber
    } else {
        p.border_bright
    };
    let halo_fill = if s.up_active {
        p.up_teal.alpha(if lit { 0.24 } else { 0.08 })
    } else if lit {
        p.wink_amber.alpha(0.24)
    } else {
        p.bg_card.alpha(0.92)
    };

    let secondary_cut = match s.primary_cut {
        CutStyle::League => CutStyle::Raster,
        CutStyle::Raster => CutStyle::League,
    };

    // Main centerpiece portrait: 160 pt (exact 5x multiple for 32x32 raster, crisp 144->288 for League)
    let center_dude = if let Some(art) = &s.art {
        art.dude_el("dude-primary", s.primary_cut, 152.0)
    } else {
        el().key("dude-primary").size(152.0, 152.0)
    };

    // Corner pixel-raster (or small vector) companion pip: 48 pt (exact 2x of 24x24 raster cut!)
    let corner_pip = if let Some(art) = &s.art {
        el().key("dude-pip-frame")
            .size(54.0, 54.0)
            .radius(14.0)
            .center()
            .fill(if lit { p.bg_elevated } else { p.bg_deep })
            .border(2.0, if lit { p.wink_vermilion } else { p.border })
            .motion(motion::SNAPPY)
            .pin(None, None, Some(10.0), Some(10.0))
            .child(art.dude_el("dude-secondary", secondary_cut, 48.0))
    } else {
        el().key("dude-pip-frame").size(54.0, 54.0)
    };

    // Top-left sun-in-shades spark mark (`day-trip.svg`) lighting up on wink ON pulses
    let sun_spark = if let Some(art) = &s.art {
        el().key("wink-sun-spark")
            .size(38.0, 38.0)
            .radius(19.0)
            .center()
            .fill(if lit {
                p.wink_gold.alpha(0.22)
            } else {
                Color::TRANSPARENT
            })
            .opacity(if lit { 1.0 } else { 0.35 })
            .scale(if lit { 1.08 } else { 0.90 })
            .motion(motion::SNAPPY)
            .pin(Some(12.0), Some(12.0), None, None)
            .child(art.day_trip_el("day-trip-mark", 30.0))
    } else {
        el().key("wink-sun-spark").size(38.0, 38.0)
    };

    // 4-dot bowling-frame pulse track along bottom center
    let total_dots = s
        .burst
        .map(|b| if b.total_cycles == 0 { 4 } else { b.total_cycles.clamp(1, 8) })
        .unwrap_or(4);
    let active_idx = s.burst.map(|b| b.cycle_index % total_dots).unwrap_or(0);

    let mut dots = row().key("wink-pulse-dots").gap(7.0).center();
    for i in 0..total_dots {
        let dot_on = lit && i == active_idx;
        let dot_done = s.burst.is_some_and(|b| b.total_cycles > 0 && i < b.cycle_index);
        let dot_color = if dot_on {
            accent
        } else if dot_done {
            p.wink_vermilion.alpha(0.85)
        } else {
            p.border
        };
        dots = dots.child(
            el().key(format!("dot-{i}"))
                .size(if dot_on { 14.0 } else { 8.0 }, 8.0)
                .radius(4.0)
                .fill(dot_color)
                .motion(motion::SNAPPY),
        );
    }

    let card = col()
        .key("wink-card")
        .size(212.0, 212.0)
        .radius(34.0)
        .center()
        .gap(8.0)
        .fill(p.bg_surface.alpha(0.95))
        .border(if lit { 3.0 } else { 1.5 }, accent)
        .shadow(
            10.0,
            if lit { 32.0 } else { 14.0 },
            if lit {
                accent.alpha(0.45)
            } else {
                Color::BLACK.alpha(0.45)
            },
        )
        .scale(if lit { 1.02 } else { 0.98 })
        .motion(motion::SNAPPY)
        .child(
            el().key("dude-halo")
                .size(168.0, 168.0)
                .radius(84.0)
                .center()
                .fill(halo_fill)
                .border(if lit { 2.0 } else { 1.0 }, accent.alpha(if lit { 0.9 } else { 0.35 }))
                .motion(motion::SNAPPY)
                .child(center_dude),
        )
        .child(dots)
        .child(sun_spark)
        .child(corner_pip);

    el().key("wink-overlay-root")
        .w_full()
        .h_full()
        .center()
        .child(card)
}

fn scene_wink_on(s: &mut WinkState) {
    s.ensure_art(Arc::new(|| {}));
    s.visible = true;
    s.burst = Some(BlinkBurst {
        total_cycles: 4,
        cycle_index: 1,
        lit: true,
        on_ms: 80,
        off_ms: 80,
        next_deadline: None,
        holding_to_hide: false,
    });
}

fn scene_wink_dim(s: &mut WinkState) {
    s.ensure_art(Arc::new(|| {}));
    s.visible = true;
    s.burst = Some(BlinkBurst {
        total_cycles: 4,
        cycle_index: 1,
        lit: false,
        on_ms: 80,
        off_ms: 80,
        next_deadline: None,
        holding_to_hide: false,
    });
}

fn scene_raster_primary(s: &mut WinkState) {
    s.primary_cut = CutStyle::Raster;
    scene_wink_on(s);
}

pub const WINK_SCENES: &[(&str, fn(&mut WinkState))] = &[
    ("wink-on", scene_wink_on),
    ("wink-dim", scene_wink_dim),
    ("raster-on", scene_raster_primary),
];

/// Detect Rune headless tooling flags before `App::new` (both via Rune's process flag parser
/// and explicit CLI inspection so daemon mode never binds sockets or enters `.keep_running()`).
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

/// Run the backgrounded windowless `baosk-wink` resident overlay daemon.
pub fn run_daemon(cfg: WinkDaemonConfig) -> Result<(), String> {
    let headless = is_headless_cli();
    let paths = mux::MuxPaths::resolve();
    let listener = if !headless {
        Some(mux::bind_exclusive(&paths)?)
    } else {
        None
    };

    // Minimal dummy primary window spec (never opened because `.windowless()` is set;
    // headless `--snap` without `--window` also renders `view_wink` for convenience!).
    let primary_cut = cfg.primary_cut;
    let mut app = App::new(AppSpec::<WinkState> {
        setup: Some(setup_overlay),
        poll: Some(poll_overlay),
        scenes: WINK_SCENES,
        ..AppSpec::new(
            "baosk-wink",
            WINK_OVERLAY_SIZE,
            || WinkState::new(CutStyle::League),
            view_wink,
        )
    })
    .init(move || WinkState::new(primary_cut))
    .single_instance_dbus(false);

    if !headless {
        app = app.windowless().keep_running();
    }

    let overlay_spec = OverlaySpec::new("baosk-wink", WINK_OVERLAY_SIZE, view_wink)
        .edge(cfg.edge)
        .align(cfg.align)
        .margin(20.0)
        .inset(20.0)
        .interactive(false)
        .options(OverlayOptions {
            input: OverlayInput::None,
            ..OverlayOptions::default()
        })
        .animate_reveal()
        .frame_latency(1)
        .release_gpu_after(Duration::from_secs(30))
        .setup(setup_overlay)
        .poll(poll_overlay)
        .scenes(WINK_SCENES);

    let overlay = app.overlay(overlay_spec, WinkState::new(cfg.primary_cut));
    let overlay_self = overlay.clone();
    overlay.update(move |s, _| {
        s.overlay_handle = Some(overlay_self);
    });

    if cfg.preview_on_start && !headless {
        let overlay_preview = overlay.clone();
        overlay.update(move |s, tx| {
            let (_, show, wake) =
                s.apply_signal_event(SignalEvent::Wink { active: true }, cfg.also_up_prompt, Instant::now());
            if show == Some(true) {
                overlay_preview.show();
            }
            if let Some(wait) = wake {
                tx.wake_after(wait);
            }
        });
    }

    if !headless {
        let app_handle = app.handle();
        mux::spawn_serial_and_mux_workers(
            cfg.port,
            cfg.wire,
            cfg.also_up_prompt,
            listener,
            paths,
            overlay,
            app_handle,
        );
    }

    app.run();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn wink_event_starts_four_cycle_burst_and_auto_hides() {
        let mut state = WinkState::new(CutStyle::League);
        let t0 = Instant::now();
        let (changed, vis, wake) =
            state.apply_signal_event(SignalEvent::Wink { active: true }, false, t0);
        assert!(changed);
        assert_eq!(vis, Some(true));
        assert!(state.visible);
        assert_eq!(state.wink_count, 1);
        assert_eq!(wake, Some(Duration::from_millis(80)));

        // Non-wink UpPrompt is ignored by default when `also_up_prompt == false`.
        let mut quiet = WinkState::new(CutStyle::League);
        let (c2, v2, _) = quiet.apply_signal_event(SignalEvent::UpPrompt, false, t0);
        assert!(!c2);
        assert_eq!(v2, None);
        assert!(!quiet.visible);

        // Step through all 4x (80ms ON + 80ms OFF) cycles + post-wink hold.
        let mut now = t0;
        let mut saw_hide = false;
        for _ in 0..12 {
            now += Duration::from_millis(250);
            if let Some(mut b) = state.burst {
                let (_, hide, _) = b.step(now);
                if hide {
                    saw_hide = true;
                    state.burst = None;
                    state.visible = false;
                    break;
                }
                state.burst = Some(b);
            }
        }
        assert!(saw_hide, "burst must auto-hide after completing wink cycles");
        assert!(!state.visible);
    }

    #[test]
    fn wink_view_mounts_dude_svg_and_raster_elements_headlessly() {
        let mut state = WinkState::new(CutStyle::League);
        scene_wink_on(&mut state);
        let mut rt = Runtime::new(state, view_wink, WINK_OVERLAY_SIZE, Env::new(true, 2.0));
        rt.frame(0.0);

        assert!(rt.find("wink-card").is_some());
        assert!(rt.find("dude-primary").is_some());
        assert!(rt.find("dude-secondary").is_some());
        assert!(rt.find("day-trip-mark").is_some());
        assert!(rt.find("dot-0").is_some());
        assert!(rt.find("dot-3").is_some());
    }
}
