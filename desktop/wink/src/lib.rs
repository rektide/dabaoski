//! Minimal invisible backgrounded Rune overlay tool (`dabaoski-wink`) for `Dabaoski`.
//!
//! Stays completely invisible at 0 Hz CPU in the background, listening for
//! Postcard+COBS (`0x00`-delimited `dabaoski_signal::wire::PostcardCodec`) device frames
//! over USB CDC-ACM (`/dev/serial/by-id/*Baochip*` or `/dev/ttyACM0`) and mirroring
//! them over a local Postcard+COBS fan-out Unix domain socket (`$XDG_RUNTIME_DIR/dabaoski/postcard-mux.sock`)
//! so management/debug tools can run simultaneously without serial TTY contention.
//!
//! When a `SignalEvent::Wink` arrives, pops up a non-focus-stealing Wayland layer-shell
//! (or XWayland) [`rune::App::overlay`] (`KeyPolicy::None`, `OverlayInput::Regions`) built
//! around `dude.svg` and the `32×32` pixel-raster Dude from `~/src/lebaosite`, pulses
//! through a calm 20-second visual wink cadence (`1200 ms` ON / `750 ms` OFF by default),
//! dismisses immediately on click without stealing keyboard focus, and vanishes back into
//! 0 Hz invisibility.

pub mod mux;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dabaoski_assets::{DabaoskiPalette, CutStyle, WinkArt, type_};
use dabaoski_monitor::WireMode;
use dabaoski_signal::{AckKind, BlinkConfig, SignalEvent};
use rune::tok::motion;
use rune::{
    Align, App, AppSpec, Color, Cursor, Cx, El, KeyPolicy, OverlayHandle, OverlayInput,
    OverlayOptions, OverlaySpec, ScreenEdge, Tx, col, el, row, text,
};

/// Logical dimensions of the floating Dude wink overlay surface (in points).
pub const WINK_OVERLAY_SIZE: (f32, f32) = (268.0, 284.0);

/// Default visual wink overlay duration (20 seconds).
pub const DEFAULT_OVERLAY_WINK_MS: u64 = 20_000;

/// Default visual wink ON pulse duration matching hardware defaults (1.2 seconds).
pub const DEFAULT_OVERLAY_WINK_ON_MS: u16 = 1_200;

/// Default visual wink OFF pause duration matching hardware defaults (0.75 seconds).
pub const DEFAULT_OVERLAY_WINK_OFF_MS: u16 = 750;

/// Minimum configurable visual wink duration in seconds.
pub const MIN_OVERLAY_WINK_SECS: u64 = 1;

/// Maximum configurable visual wink duration in seconds.
pub const MAX_OVERLAY_WINK_SECS: u64 = 120;

/// Clamp a requested visual wink duration in seconds to the supported desktop range (`1..=120` s).
pub const fn clamp_wink_duration(secs: u64) -> Duration {
    let clamped = if secs < MIN_OVERLAY_WINK_SECS {
        MIN_OVERLAY_WINK_SECS
    } else if secs > MAX_OVERLAY_WINK_SECS {
        MAX_OVERLAY_WINK_SECS
    } else {
        secs
    };
    Duration::from_secs(clamped)
}

/// Options controlling how `dabaoski-wink` runs.
#[derive(Clone, Debug)]
pub struct WinkDaemonConfig {
    /// Explicit serial port override (auto-discovers Baochip CDC-ACM when `None`).
    pub port: Option<PathBuf>,
    /// Wire framing mode (defaults to `WireMode::Postcard` — Postcard + COBS).
    pub wire: WireMode,
    /// Primary portrait cut (`League` smooth `dude.svg` or `Raster` 32x32 pixel Dude).
    pub primary_cut: CutStyle,
    /// Visual wink overlay duration (defaults to 20 seconds, clamped `1..=120` s).
    pub wink_duration: Duration,
    /// Also pop up when `SignalEvent::UpPrompt` asks for confirmation on the key.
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
            wink_duration: Duration::from_millis(DEFAULT_OVERLAY_WINK_MS),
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
    /// Start timestamp of this active burst.
    pub started_at: Instant,
    /// Optional total duration (`Some(d)` for timed visual wink, `None` for continuous `UpPrompt`).
    pub total_duration: Option<Duration>,
    /// Optional hard expiration timestamp (`Some(started_at + d)` for timed wink, `None` for continuous).
    pub expires_at: Option<Instant>,
    /// Current 0-based pulse cycle index.
    pub cycle_index: u32,
    /// Whether the virtual LED halo is currently in its lit ON half-period.
    pub lit: bool,
    /// Duration of each ON phase (milliseconds).
    pub on_ms: u16,
    /// Duration of each OFF phase (milliseconds).
    pub off_ms: u16,
    /// Cached remaining duration in milliseconds (`None` for continuous `UpPrompt`).
    pub remaining_ms: Option<u64>,
    /// Deadline for the next phase flip, countdown tick, or hide, in monotonic `Instant` time.
    pub next_deadline: Option<Instant>,
}

impl BlinkBurst {
    /// Start a timed visual wink burst spanning `total_duration` with the calm
    /// `1200 ms ON / 750 ms OFF` pulse cadence.
    pub fn start_wink(total_duration: Duration, now: Instant) -> Self {
        let total = total_duration.clamp(
            Duration::from_secs(MIN_OVERLAY_WINK_SECS),
            Duration::from_secs(MAX_OVERLAY_WINK_SECS),
        );
        let on_ms = DEFAULT_OVERLAY_WINK_ON_MS;
        let off_ms = DEFAULT_OVERLAY_WINK_OFF_MS;
        let expires_at = now + total;
        let mut burst = Self {
            started_at: now,
            total_duration: Some(total),
            expires_at: Some(expires_at),
            cycle_index: 0,
            lit: true,
            on_ms,
            off_ms,
            remaining_ms: Some(total.as_millis() as u64),
            next_deadline: None,
        };
        burst.next_deadline = Some(burst.compute_next_deadline(now, true, 0));
        burst
    }

    /// Start a continuous pulse burst (used for `SignalEvent::UpPrompt`), staying visible
    /// until confirmed/cancelled/declined or clicked away.
    pub fn start_continuous(cfg: BlinkConfig, now: Instant) -> Self {
        let on_ms = cfg.on_ms.clamp(60, 2000);
        let off_ms = cfg.off_ms.clamp(60, 2000);
        Self {
            started_at: now,
            total_duration: None,
            expires_at: None,
            cycle_index: 0,
            lit: true,
            on_ms,
            off_ms,
            remaining_ms: None,
            next_deadline: Some(now + Duration::from_millis(u64::from(on_ms))),
        }
    }

    /// Compute the earliest next wake deadline strictly after `now` across:
    /// 1) the next ON/OFF phase boundary,
    /// 2) the next whole-second countdown boundary (for timed winks), and
    /// 3) the final expiration instant.
    fn compute_next_deadline(&self, now: Instant, lit: bool, cycle: u32) -> Instant {
        let period_ms = u64::from(self.on_ms) + u64::from(self.off_ms);
        let next_phase_ms = if lit {
            u64::from(cycle) * period_ms + u64::from(self.on_ms)
        } else {
            (u64::from(cycle) + 1) * period_ms
        };
        let next_phase = self.started_at + Duration::from_millis(next_phase_ms);

        let Some(expires_at) = self.expires_at else {
            return next_phase;
        };
        let rem = expires_at.saturating_duration_since(now);
        let rem_secs_ceil = rem.as_secs() + u64::from(rem.subsec_nanos() > 0);
        let next_sec_tick = if rem_secs_ceil > 1 {
            expires_at - Duration::from_secs(rem_secs_ceil - 1)
        } else {
            expires_at
        };
        next_phase.min(next_sec_tick).min(expires_at)
    }

    /// Remaining seconds rounded up (`1..=120`) while a timed wink is active.
    pub fn remaining_secs(&self) -> Option<u64> {
        self.remaining_ms.map(|ms| ms.div_ceil(1000))
    }

    /// Fraction of remaining duration in `0.0..=1.0` for timed winks (`None` for continuous).
    pub fn remaining_fraction(&self) -> Option<f32> {
        let total_ms = self.total_duration?.as_millis() as f32;
        if total_ms <= 0.0 {
            return Some(0.0);
        }
        let rem_ms = self.remaining_ms.unwrap_or(0) as f32;
        Some((rem_ms / total_ms).clamp(0.0, 1.0))
    }

    /// Advance the burst at `now`, returning `(changed, should_hide, next_wake)`.
    pub fn step(&mut self, now: Instant) -> (bool, bool, Option<Duration>) {
        if let Some(expires_at) = self.expires_at
            && now >= expires_at
        {
            self.lit = false;
            self.remaining_ms = Some(0);
            self.next_deadline = None;
            return (true, true, None);
        }

        let Some(deadline) = self.next_deadline else {
            return (false, false, None);
        };
        if now < deadline {
            return (false, false, Some(deadline.saturating_duration_since(now)));
        }

        let on_nanos = Duration::from_millis(u64::from(self.on_ms)).as_nanos();
        let period_nanos = Duration::from_millis(u64::from(self.on_ms) + u64::from(self.off_ms))
            .as_nanos()
            .max(1);
        let elapsed_nanos = now.saturating_duration_since(self.started_at).as_nanos();
        let cycle = (elapsed_nanos / period_nanos) as u32;
        let in_period_nanos = elapsed_nanos % period_nanos;
        let lit = in_period_nanos < on_nanos;

        self.cycle_index = cycle;
        self.lit = lit;
        if let Some(expires_at) = self.expires_at {
            self.remaining_ms = Some(expires_at.saturating_duration_since(now).as_millis() as u64);
        }

        let next_dl = self.compute_next_deadline(now, lit, cycle);
        self.next_deadline = Some(next_dl);
        (true, false, Some(next_dl.saturating_duration_since(now)))
    }
}

/// Overlay state for `dabaoski-wink`.
pub struct WinkState {
    pub art: Option<WinkArt>,
    pub primary_cut: CutStyle,
    pub blink_cfg: BlinkConfig,
    pub wink_duration: Duration,
    pub burst: Option<BlinkBurst>,
    pub up_active: bool,
    pub visible: bool,
    pub wink_count: u64,
    pub overlay_handle: Option<OverlayHandle<WinkState>>,
}

impl WinkState {
    pub fn new(primary_cut: CutStyle) -> Self {
        Self::with_duration(primary_cut, Duration::from_millis(DEFAULT_OVERLAY_WINK_MS))
    }

    pub fn with_duration(primary_cut: CutStyle, wink_duration: Duration) -> Self {
        let clamped = wink_duration.clamp(
            Duration::from_secs(MIN_OVERLAY_WINK_SECS),
            Duration::from_secs(MAX_OVERLAY_WINK_SECS),
        );
        Self {
            art: None,
            primary_cut,
            blink_cfg: BlinkConfig {
                on_ms: DEFAULT_OVERLAY_WINK_ON_MS,
                off_ms: DEFAULT_OVERLAY_WINK_OFF_MS,
                count: 0,
            },
            wink_duration: clamped,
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

    /// Immediately dismiss the overlay (used by pointer click-to-dismiss and `dabaoski-wink hide`).
    pub fn dismiss(&mut self) {
        self.burst = None;
        self.up_active = false;
        self.visible = false;
        if let Some(handle) = &self.overlay_handle {
            handle.hide();
        }
    }

    /// Apply a decoded `SignalEvent`, returning `(changed, visibility_change, next_wake)`
    /// where `visibility_change` is `Some(true)` to show, `Some(false)` to hide, or `None`.
    pub fn apply_signal_event(
        &mut self,
        event: SignalEvent,
        also_up_prompt: bool,
        now: Instant,
    ) -> (bool, Option<bool>, Option<Duration>) {
        match event {
            SignalEvent::BlinkInfo { blink } | SignalEvent::StatusSnapshot { blink, .. } => {
                if blink.count > 0 {
                    self.blink_cfg = blink.validated();
                }
                (false, None, None)
            }
            SignalEvent::Wink { active: true } | SignalEvent::Ack { cmd: AckKind::Wink } => {
                self.wink_count = self.wink_count.saturating_add(1);
                self.up_active = false;
                let burst = BlinkBurst::start_wink(self.wink_duration, now);
                let wake = burst.next_deadline.map(|d| d.saturating_duration_since(now));
                self.burst = Some(burst);
                self.visible = true;
                (true, Some(true), wake)
            }
            SignalEvent::Wink { active: false } => {
                // Firmware may finish a shorter onboard blink before the 20s desktop visual
                // wink completes; keep the desktop overlay visible until its own timer expires,
                // the user clicks it away, or `dabaoski-wink hide` (`SEQ_LOCAL_HIDE`) runs.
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
        s.dismiss();
        return true;
    }
    s.burst = Some(burst);
    if let Some(wait) = next_wake {
        tx.wake_after(wait);
    }
    changed
}

/// Visual Dude + pixel-raster wink card: click anywhere on the card to dismiss immediately
/// without stealing keyboard focus (`KeyPolicy::None`, `OverlayInput::Regions`).
pub fn view_wink(s: &WinkState, _cx: &mut Cx<WinkState>) -> El {
    let p = DabaoskiPalette::dark();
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

    // Main centerpiece portrait: exact 160 pt (5x integer multiple of 32x32 raster for razor-sharp
    // nearest-neighbor cells; crisp supersampled vector for League).
    let center_dude = if let Some(art) = &s.art {
        art.dude_el("dude-primary", s.primary_cut, 160.0)
    } else {
        el().key("dude-primary").size(160.0, 160.0)
    };

    // Corner pixel-raster (or small vector) companion pip: 48 pt (exact 2x of 24x24 raster cut).
    let corner_pip = if let Some(art) = &s.art {
        el().key("dude-pip-frame")
            .size(54.0, 54.0)
            .radius(14.0)
            .center()
            .fill(if lit { p.bg_elevated } else { p.bg_deep })
            .border(2.0, if lit { p.wink_vermilion } else { p.border })
            .motion(motion::SNAPPY)
            .pin(None, None, Some(0.0), Some(0.0))
            .child(art.dude_el("dude-secondary", secondary_cut, 48.0))
    } else {
        el().key("dude-pip-frame").size(54.0, 54.0)
    };

    // Top-left sun-in-shades spark mark (`day-trip.svg`) lighting up on wink ON pulses.
    let sun_spark = if let Some(art) = &s.art {
        el().key("wink-sun-spark")
            .size(36.0, 36.0)
            .radius(18.0)
            .center()
            .fill(if lit {
                p.wink_gold.alpha(0.24)
            } else {
                Color::TRANSPARENT
            })
            .opacity(if lit { 1.0 } else { 0.35 })
            .scale(if lit { 1.08 } else { 0.90 })
            .motion(motion::SNAPPY)
            .pin(Some(2.0), Some(2.0), None, None)
            .child(art.day_trip_el("day-trip-mark", 28.0))
    } else {
        el().key("wink-sun-spark").size(36.0, 36.0)
    };

    // Portrait stage keeps sun-spark and corner-pip anchored cleanly above the footer track.
    let portrait_stage = el()
        .key("wink-portrait-stage")
        .size(200.0, 168.0)
        .center()
        .child(
            el().key("dude-halo")
                .size(166.0, 166.0)
                .radius(83.0)
                .center()
                .fill(halo_fill)
                .border(
                    if lit { 2.0 } else { 1.0 },
                    accent.alpha(if lit { 0.9 } else { 0.35 }),
                )
                .motion(motion::SNAPPY)
                .child(center_dude),
        )
        .child(sun_spark)
        .child(corner_pip);

    // 4-dot bowling-frame pulse beacon sweeping continuously across the active wink.
    let total_dots: u32 = 4;
    let active_idx = s.burst.map(|b| b.cycle_index % total_dots).unwrap_or(0);
    let trail_idx = (active_idx + total_dots - 1) % total_dots;

    let mut dots = row().key("wink-pulse-dots").gap(7.0).center();
    for i in 0..total_dots {
        let dot_on = lit && i == active_idx;
        let dot_active_dim = !lit && i == active_idx;
        let dot_trail = s.burst.is_some() && i == trail_idx;
        let dot_color = if dot_on {
            accent
        } else if dot_active_dim {
            accent.alpha(0.65)
        } else if dot_trail {
            if s.up_active {
                p.up_teal.alpha(0.45)
            } else {
                p.wink_vermilion.alpha(0.80)
            }
        } else {
            p.border
        };
        let dot_w = if dot_on {
            16.0
        } else if dot_active_dim {
            10.0
        } else {
            7.0
        };
        dots = dots.child(
            el().key(format!("dot-{i}"))
                .size(dot_w, 7.0)
                .radius(3.5)
                .fill(dot_color)
                .motion(motion::SNAPPY),
        );
    }

    // Smooth countdown bar + remaining-seconds / click-to-dismiss hint.
    let track_w = 172.0;
    let (fill_w, fill_color) = if s.up_active {
        (
            track_w,
            if lit {
                p.up_teal
            } else {
                p.up_teal.alpha(0.35)
            },
        )
    } else if let Some(frac) = s.burst.and_then(|b| b.remaining_fraction()) {
        let w = if frac > 0.0 {
            (track_w * frac).clamp(4.0, track_w)
        } else {
            0.0
        };
        (w, if lit { p.wink_amber } else { p.wink_vermilion.alpha(0.75) })
    } else {
        (0.0, p.border)
    };

    let progress_bar = el()
        .key("wink-progress-track")
        .size(track_w, 4.0)
        .radius(2.0)
        .fill(p.border.alpha(0.65))
        .child(
            el().key("wink-progress-fill")
                .size(fill_w, 4.0)
                .radius(2.0)
                .fill(fill_color)
                .motion(motion::SNAPPY),
        );

    let footer_label = if s.up_active {
        "Confirm on key · click to dismiss".to_string()
    } else if let Some(secs) = s.burst.and_then(|b| b.remaining_secs()) {
        let display_secs = secs.max(1);
        format!("{display_secs}s · click to dismiss")
    } else {
        "click to dismiss".to_string()
    };

    let footer = text(footer_label)
        .key("wink-footer")
        .font(type_::CAPTION)
        .color(if lit { p.text_secondary } else { p.text_muted });

    let card = col()
        .key("wink-card")
        .role("button")
        .label(if s.up_active {
            "Touch or press the key to confirm. Activate to dismiss this prompt."
        } else {
            "Dismiss wink overlay"
        })
        .hit()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut WinkState| s.dismiss())
        .size(224.0, 240.0)
        .px(12.0)
        .py(10.0)
        .radius(30.0)
        .center()
        .gap(6.0)
        .fill(p.bg_surface.alpha(0.95))
        .border(if lit { 3.0 } else { 1.5 }, accent)
        .shadow(
            4.0,
            if lit { 20.0 } else { 12.0 },
            if lit {
                accent.alpha(0.45)
            } else {
                Color::BLACK.alpha(0.45)
            },
        )
        .motion(motion::SNAPPY)
        .child(portrait_stage)
        .child(dots)
        .child(progress_bar)
        .child(footer);

    el().key("wink-overlay-root")
        .w_full()
        .h_full()
        .center()
        .child(card)
}

fn scene_wink_on(s: &mut WinkState) {
    s.ensure_art(Arc::new(|| {}));
    s.visible = true;
    s.up_active = false;
    let now = Instant::now();
    let total = Duration::from_millis(DEFAULT_OVERLAY_WINK_MS);
    s.burst = Some(BlinkBurst {
        started_at: now,
        total_duration: Some(total),
        expires_at: None,
        cycle_index: 1,
        lit: true,
        on_ms: DEFAULT_OVERLAY_WINK_ON_MS,
        off_ms: DEFAULT_OVERLAY_WINK_OFF_MS,
        remaining_ms: Some(18_000),
        next_deadline: None,
    });
}

fn scene_wink_dim(s: &mut WinkState) {
    s.ensure_art(Arc::new(|| {}));
    s.visible = true;
    s.up_active = false;
    let now = Instant::now();
    let total = Duration::from_millis(DEFAULT_OVERLAY_WINK_MS);
    s.burst = Some(BlinkBurst {
        started_at: now,
        total_duration: Some(total),
        expires_at: None,
        cycle_index: 1,
        lit: false,
        on_ms: DEFAULT_OVERLAY_WINK_ON_MS,
        off_ms: DEFAULT_OVERLAY_WINK_OFF_MS,
        remaining_ms: Some(18_000),
        next_deadline: None,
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

/// Run the backgrounded windowless `dabaoski-wink` resident overlay daemon.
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
    let wink_duration = cfg.wink_duration;
    let mut app = App::new(AppSpec::<WinkState> {
        setup: Some(setup_overlay),
        poll: Some(poll_overlay),
        scenes: WINK_SCENES,
        ..AppSpec::new(
            "dabaoski-wink",
            WINK_OVERLAY_SIZE,
            || WinkState::new(CutStyle::League),
            view_wink,
        )
    })
    .init(move || WinkState::with_duration(primary_cut, wink_duration))
    .single_instance_dbus(false);

    if !headless {
        app = app.windowless().keep_running();
    }

    let overlay_spec = OverlaySpec::new("dabaoski-wink", WINK_OVERLAY_SIZE, view_wink)
        .edge(cfg.edge)
        .align(cfg.align)
        .margin(20.0)
        .inset(20.0)
        .interactive(true)
        .options(OverlayOptions {
            keys: KeyPolicy::None,
            input: OverlayInput::Regions,
            ..OverlayOptions::default()
        })
        .animate_reveal()
        .frame_latency(1)
        .release_gpu_after(Duration::from_secs(30))
        .setup(setup_overlay)
        .poll(poll_overlay)
        .scenes(WINK_SCENES);

    let overlay = app.overlay(
        overlay_spec,
        WinkState::with_duration(cfg.primary_cut, cfg.wink_duration),
    );
    let overlay_self = overlay.clone();
    overlay.update(move |s, _| {
        s.overlay_handle = Some(overlay_self);
    });

    if cfg.preview_on_start && !headless {
        let overlay_preview = overlay.clone();
        overlay.update(move |s, tx| {
            let (_, show, wake) = s.apply_signal_event(
                SignalEvent::Wink { active: true },
                cfg.also_up_prompt,
                Instant::now(),
            );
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
    fn wink_event_spans_twenty_seconds_with_1200_750_cadence_and_auto_hides() {
        let mut state = WinkState::new(CutStyle::League);
        let t0 = Instant::now();
        let (changed, vis, wake) =
            state.apply_signal_event(SignalEvent::Wink { active: true }, false, t0);
        assert!(changed);
        assert_eq!(vis, Some(true));
        assert!(state.visible);
        assert_eq!(state.wink_count, 1);
        // First wake is the 1s countdown boundary (1000ms < 1200ms ON phase).
        assert_eq!(wake, Some(Duration::from_secs(1)));

        let b0 = state.burst.expect("burst active");
        assert_eq!(b0.on_ms, 1_200);
        assert_eq!(b0.off_ms, 750);
        assert!(b0.lit);
        assert_eq!(b0.remaining_secs(), Some(20));

        // Verify exact 1200ms ON / 750ms OFF transitions.
        let mut burst = b0;
        let (c1, h1, _) = burst.step(t0 + Duration::from_millis(1_000));
        assert!(c1 && !h1);
        assert!(burst.lit, "still ON at 1000ms (< 1200ms)");
        assert_eq!(burst.remaining_secs(), Some(19));

        let (c2, h2, _) = burst.step(t0 + Duration::from_millis(1_200));
        assert!(c2 && !h2);
        assert!(!burst.lit, "switches OFF at 1200ms");

        let (c3, h3, _) = burst.step(t0 + Duration::from_millis(1_950));
        assert!(c3 && !h3);
        assert!(burst.lit, "switches back ON at 1950ms (1200 + 750)");
        assert_eq!(burst.cycle_index, 1);

        // Stays active at t = 5s and t = 19s.
        let (_, hide_5s, _) = burst.step(t0 + Duration::from_secs(5));
        assert!(!hide_5s, "wink must stay active at t = 5s");
        assert_eq!(burst.remaining_secs(), Some(15));

        let (_, hide_19s, _) = burst.step(t0 + Duration::from_secs(19));
        assert!(!hide_19s, "wink must stay active at t = 19s");
        assert_eq!(burst.remaining_secs(), Some(1));

        // Early firmware Wink { active: false } does not cut short the 20s visual hold.
        state.burst = Some(burst);
        let (c_early, v_early, _) =
            state.apply_signal_event(SignalEvent::Wink { active: false }, false, t0 + Duration::from_secs(5));
        assert!(!c_early);
        assert_eq!(v_early, None);
        assert!(state.visible);

        // Re-triggering mid-wink resets the full 20s timer cleanly.
        let t_retrigger = t0 + Duration::from_secs(12);
        let (c_re, v_re, _) =
            state.apply_signal_event(SignalEvent::Wink { active: true }, false, t_retrigger);
        assert!(c_re);
        assert_eq!(v_re, Some(true));
        let mut b_re = state.burst.expect("retriggered burst");
        assert_eq!(b_re.remaining_secs(), Some(20));
        let (_, hide_after_retrigger_19s, _) = b_re.step(t_retrigger + Duration::from_secs(19));
        assert!(!hide_after_retrigger_19s);

        // Auto-hides cleanly at t = 20s after trigger.
        let (c_end, hide_20s, wake_end) = b_re.step(t_retrigger + Duration::from_secs(20));
        assert!(c_end);
        assert!(hide_20s, "burst must auto-hide at t = 20s");
        assert_eq!(wake_end, None);
    }

    #[test]
    fn up_prompt_stays_active_until_outcome_or_dismiss() {
        let t0 = Instant::now();
        // Ignored when also_up_prompt == false.
        let mut quiet = WinkState::new(CutStyle::League);
        let (c, v, _) = quiet.apply_signal_event(SignalEvent::UpPrompt, false, t0);
        assert!(!c);
        assert_eq!(v, None);
        assert!(!quiet.visible);

        // Continuous when also_up_prompt == true, stays visible well past 20s.
        let mut up = WinkState::new(CutStyle::League);
        let (c1, v1, _) = up.apply_signal_event(SignalEvent::UpPrompt, true, t0);
        assert!(c1);
        assert_eq!(v1, Some(true));
        assert!(up.up_active);
        let mut b = up.burst.expect("continuous burst");
        let (_, hide_60s, _) = b.step(t0 + Duration::from_secs(60));
        assert!(!hide_60s, "UpPrompt must remain visible until confirmed/cancelled/dismissed");

        let (c2, v2, _) = up.apply_signal_event(SignalEvent::UpConfirmed, true, t0 + Duration::from_secs(61));
        assert!(c2);
        assert_eq!(v2, Some(false));
        assert!(!up.visible);
        assert!(!up.up_active);
        assert!(up.burst.is_none());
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
        assert!(rt.find("wink-progress-track").is_some());
        assert!(rt.find("wink-progress-fill").is_some());
        assert!(rt.find("wink-footer").is_some());
    }

    #[test]
    fn pointer_click_on_wink_card_dismisses_overlay_immediately() {
        let mut state = WinkState::new(CutStyle::League);
        scene_wink_on(&mut state);
        assert!(state.visible);
        assert!(state.burst.is_some());

        let mut rt = Runtime::new(state, view_wink, WINK_OVERLAY_SIZE, Env::new(true, 2.0));
        rt.frame(0.0);

        let (cx, cy) = rt.find("wink-card").expect("wink-card center");

        rt.pointer_move(cx, cy);
        rt.frame(0.016);
        assert_eq!(rt.cursor(), Cursor::Pointer);

        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(0.032);

        assert!(!rt.state.visible, "clicking wink-card must dismiss visibility");
        assert!(rt.state.burst.is_none(), "clicking wink-card must clear active burst");
        assert!(!rt.state.up_active);

        // Clicking on the footer hint area also bubbles to wink-card and dismisses UpPrompt.
        rt.update(|state, _| {
            state.apply_signal_event(SignalEvent::UpPrompt, true, Instant::now());
        });
        rt.frame(0.048);
        assert!(rt.state.visible && rt.state.up_active);
        let elements = rt.elements();
        let card = elements
            .iter()
            .find(|el| !el.exiting && el.key.as_deref() == Some("wink-card"))
            .expect("live wink card");
        let footer = elements
            .iter()
            .find(|el| !el.exiting && el.key.as_deref() == Some("wink-footer"))
            .expect("live wink footer");
        assert_eq!(
            card.accessible_name.as_deref(),
            Some("Touch or press the key to confirm. Activate to dismiss this prompt."),
        );
        assert_eq!(
            footer.text.as_deref(),
            Some("Confirm on key · click to dismiss"),
        );
        let (fx, fy) = rt.find("wink-footer").expect("wink-footer center");
        rt.pointer_down(fx, fy);
        rt.pointer_up(fx, fy);
        rt.frame(0.064);
        assert!(!rt.state.visible, "clicking wink-footer must dismiss UpPrompt");
        assert!(!rt.state.up_active);
        assert!(rt.state.burst.is_none());
    }

    #[test]
    fn clamp_wink_duration_bounds_input() {
        assert_eq!(clamp_wink_duration(0), Duration::from_secs(1));
        assert_eq!(clamp_wink_duration(20), Duration::from_secs(20));
        assert_eq!(clamp_wink_duration(999), Duration::from_secs(120));
    }
}
