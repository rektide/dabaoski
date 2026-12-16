//! Hardware-independent debounce, capacitive-touch filtering, GPIO polarity,
//! LED wink/prompt animation, and bring-up auto-accept primitives.
//!
//! All types in this module are `no_std`-compatible and deterministic so they
//! can be thoroughly exercised in host unit tests without Dabao hardware.

use crate::{PresenceHardware, PresenceOutcome};

/// Default number of consecutive 20 ms ticks required to debounce a physical
/// button press or capacitive touch (3 × 20 ms = 60 ms).
pub const DEFAULT_DEBOUNCE_TICKS: u8 = 3;

/// Default capacitive-touch delta above baseline (`bio-lib/src/captouch.rs`
/// `DEFAULT_THRESHOLD`).
pub const DEFAULT_CAPTOUCH_THRESHOLD: u32 = 5;

/// Lower capacitive-touch delta threshold used when `captouch-sensitive` is
/// enabled (for thick enclosures or gloved fingers).
pub const SENSITIVE_CAPTOUCH_THRESHOLD: u32 = 2;

/// Duration of transient confirmation (green) or decline/error (red) LED
/// feedback flashes in 20 ms ticks (25 × 20 ms = 500 ms).
pub const FEEDBACK_FLASH_TICKS: u16 = 25;

/// Default number of 20 ms monitor ticks before `AutoAcceptHardware` confirms
/// a presence check in `dev-auto-presence` mode (2 × 20 ms = 40 ms).
pub const DEFAULT_AUTO_ACCEPT_DELAY_TICKS: u8 = 2;

/// Debounce and edge-qualification filter for a single physical confirmation
/// input (tactile button or capacitive touch pad).
///
/// Guarantees:
/// 1. Brief electrical glitches shorter than `confirm_ticks` consecutive active
///    samples are ignored.
/// 2. If the input was already active when [`DebounceFilter::arm`] was called,
///    the user must release it first before a fresh press confirms presence
///    (prevents a held button or resting finger from spoofing a new UP check).
/// 3. Fires at most once per armed cycle until [`DebounceFilter::disarm`] or
///    [`DebounceFilter::arm`] resets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DebounceFilter {
    confirm_ticks: u8,
    active_streak: u8,
    awaiting_release: bool,
    triggered: bool,
}

impl DebounceFilter {
    /// Create a debounce filter requiring `confirm_ticks` consecutive active
    /// samples (minimum 1).
    pub const fn new(confirm_ticks: u8) -> Self {
        Self {
            confirm_ticks: if confirm_ticks == 0 { 1 } else { confirm_ticks },
            active_streak: 0,
            awaiting_release: false,
            triggered: false,
        }
    }

    /// Arm the filter for a new user-presence check.
    ///
    /// Pass `initially_active = true` if the physical input is already asserted
    /// at the moment the check begins; the filter will wait for a release
    /// before qualifying a fresh press.
    pub fn arm(&mut self, initially_active: bool) {
        self.active_streak = 0;
        self.awaiting_release = initially_active;
        self.triggered = false;
    }

    /// Disarm the filter and clear transient state.
    pub fn disarm(&mut self) {
        self.active_streak = 0;
        self.awaiting_release = false;
        self.triggered = false;
    }

    /// Feed one periodic sample (`active == true` means pressed/touched).
    ///
    /// Returns `true` exactly once when a qualified debounced press completes.
    pub fn update(&mut self, active: bool) -> bool {
        if self.triggered {
            return false;
        }
        if self.awaiting_release {
            if !active {
                self.awaiting_release = false;
            }
            return false;
        }
        if active {
            self.active_streak = self.active_streak.saturating_add(1);
            if self.active_streak >= self.confirm_ticks {
                self.triggered = true;
                return true;
            }
        } else {
            self.active_streak = 0;
        }
        false
    }

    /// Returns `true` if a qualified press has already latched in this cycle.
    pub const fn is_triggered(&self) -> bool {
        self.triggered
    }

    /// Returns `true` if the filter is still waiting for a pre-held input to
    /// be released before accepting a press.
    pub const fn is_awaiting_release(&self) -> bool {
        self.awaiting_release
    }

    /// Configured consecutive active ticks required to confirm a press.
    pub const fn confirm_ticks(&self) -> u8 {
        self.confirm_ticks
    }

    /// Update the required consecutive active ticks live without resetting
    /// `awaiting_release` or `triggered` latches.
    pub fn set_confirm_ticks(&mut self, ticks: u8) {
        self.confirm_ticks = if ticks == 0 { 1 } else { ticks };
    }
}

/// Capacitive-touch threshold, saturating baseline delta, idle drift tracking,
/// and debounce filter for Dabao's BIO captouch core (`bio-lib/captouch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptouchFilter {
    baseline: u32,
    threshold: u32,
    debounce: DebounceFilter,
}

impl CaptouchFilter {
    /// Construct a captouch filter with an initial calibrated `baseline`,
    /// positive touch delta `threshold`, and consecutive `confirm_ticks`.
    pub const fn new(baseline: u32, threshold: u32, confirm_ticks: u8) -> Self {
        Self {
            baseline,
            threshold: if threshold == 0 { 1 } else { threshold },
            debounce: DebounceFilter::new(confirm_ticks),
        }
    }

    /// Compute an integer average baseline from raw calibration samples,
    /// ignoring zero sentinel readings.
    pub fn compute_baseline(samples: &[u32]) -> u32 {
        let mut sum: u64 = 0;
        let mut count: u64 = 0;
        for &s in samples {
            if s > 0 {
                sum = sum.saturating_add(u64::from(s));
                count += 1;
            }
        }
        sum.checked_div(count).unwrap_or(0) as u32
    }

    /// Replace the calibrated baseline value.
    pub fn set_baseline(&mut self, baseline: u32) {
        self.baseline = baseline;
    }

    pub const fn baseline(&self) -> u32 {
        self.baseline
    }

    pub const fn threshold(&self) -> u32 {
        self.threshold
    }

    /// Configured consecutive active ticks required to confirm a touch.
    pub const fn confirm_ticks(&self) -> u8 {
        self.debounce.confirm_ticks()
    }

    /// Update the positive touch delta threshold live without resetting the
    /// calibrated baseline.
    pub fn set_threshold(&mut self, threshold: u32) {
        self.threshold = if threshold == 0 { 1 } else { threshold };
    }

    /// Update the debounce tick count live without resetting the calibrated
    /// baseline.
    pub fn set_confirm_ticks(&mut self, ticks: u8) {
        self.debounce.set_confirm_ticks(ticks);
    }

    /// Returns `true` if `raw` exceeds `baseline` by at least `threshold`
    /// counts (using saturating subtraction so noisy dips below baseline never
    /// underflow).
    pub const fn is_raw_touched(&self, raw: u32) -> bool {
        self.baseline > 0 && raw.saturating_sub(self.baseline) >= self.threshold
    }

    /// Slowly adapt the baseline while idle if `raw` is non-zero and not a
    /// touch (prevents ambient temperature/humidity drift without absorbing an
    /// active finger touch).
    pub fn update_idle_baseline(&mut self, raw: u32) {
        if raw == 0 {
            return;
        }
        if self.baseline == 0 {
            self.baseline = raw;
            return;
        }
        if raw.saturating_sub(self.baseline) < self.threshold {
            let weighted = u64::from(self.baseline) * 3 + u64::from(raw);
            self.baseline = (weighted / 4) as u32;
        }
    }

    /// Arm touch detection for a new user-presence check.
    pub fn arm(&mut self, initial_raw: u32) {
        self.debounce.arm(self.is_raw_touched(initial_raw));
    }

    /// Disarm touch detection.
    pub fn disarm(&mut self) {
        self.debounce.disarm();
    }

    /// Feed a periodic raw captouch reading while armed.
    ///
    /// Returns `true` once when a debounced touch confirms presence.
    pub fn update(&mut self, raw: u32) -> bool {
        self.debounce.update(self.is_raw_touched(raw))
    }
}

/// 24-bit RGB color for WS2812 status & wink feedback.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const OFF: Self = Self { r: 0, g: 0, b: 0 };

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Pack into WS2812 wire order (`GRB`, matching `bio_lib::ws2812::rgb_to_u32`).
    pub const fn to_ws2812_grb(self) -> u32 {
        ((self.g as u32) << 16) | ((self.r as u32) << 8) | (self.b as u32)
    }

    /// Apply low-brightness scaling when `dim` (`led-dim` feature) is enabled.
    ///
    /// Non-zero channels stay at least `1` so dimmed colors never disappear.
    pub const fn apply_dim(self, dim: bool) -> Self {
        if !dim {
            return self;
        }
        Self {
            r: scale_channel_dim(self.r),
            g: scale_channel_dim(self.g),
            b: scale_channel_dim(self.b),
        }
    }
}

const fn scale_channel_dim(v: u8) -> u8 {
    if v == 0 {
        0
    } else {
        let scaled = v / 5;
        if scaled == 0 { 1 } else { scaled }
    }
}

/// High-level visual state currently rendered by the LED indicator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedVisualState {
    /// Authenticator idle (LED off).
    Idle,
    /// Waiting for physical user presence (pulsing blue / medium blink).
    UpPrompt,
    /// `CTAPHID_WINK` visual identification (alternating white/cyan / wink blink).
    Wink,
    /// User presence confirmed (brief green flash / solid on).
    Confirmed,
    /// User presence declined or error (brief red flash / rapid blink).
    Declined,
}

/// Deterministic, integer-only LED animation state machine clocked at 20 ms
/// ticks (50 Hz).
///
/// Priority order:
/// 1. Transient confirmation/decline flash (`Confirmed` green / `Declined` red)
/// 2. `CTAPHID_WINK` (`Wink` white/cyan flash)
/// 3. Active UP check (`UpPrompt` pulsing blue)
/// 4. `Idle` (off)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedStateMachine {
    check_active: bool,
    wink_active: bool,
    flash_outcome: Option<PresenceOutcome>,
    flash_ticks_remaining: u16,
    phase: u16,
    dim: bool,
}

impl LedStateMachine {
    /// Wink LED ON phase in 20 ms ticks (60 × 20 ms = 1200 ms = 1.2 s).
    const WINK_ON_TICKS: u16 = 60;
    /// Wink LED OFF phase in 20 ms ticks (38 × 20 ms = 760 ms ≈ 0.75 s,
    /// matching 20 ms tick quantization of 750 ms).
    const WINK_OFF_TICKS: u16 = 38;
    /// Full wink blink cycle in 20 ms ticks (`WINK_ON_TICKS + WINK_OFF_TICKS`).
    const WINK_CYCLE_TICKS: u16 = Self::WINK_ON_TICKS + Self::WINK_OFF_TICKS;

    pub const fn new(dim: bool) -> Self {
        Self {
            check_active: false,
            wink_active: false,
            flash_outcome: None,
            flash_ticks_remaining: 0,
            phase: 0,
            dim,
        }
    }

    pub fn set_check_active(&mut self, active: bool) {
        if active && !self.check_active {
            self.phase = 0;
        }
        self.check_active = active;
    }

    pub fn set_wink(&mut self, active: bool) {
        if active && !self.wink_active {
            self.phase = 0;
        }
        self.wink_active = active;
    }

    /// Update low-brightness dim mode live.
    pub fn set_dim(&mut self, dim: bool) {
        self.dim = dim;
    }

    /// Returns `true` when low-brightness dim scaling is active.
    pub const fn dim(&self) -> bool {
        self.dim
    }

    /// Start a transient confirmation (green) or decline (red) flash.
    pub fn trigger_feedback(&mut self, outcome: PresenceOutcome) {
        match outcome {
            PresenceOutcome::Confirmed | PresenceOutcome::Declined => {
                self.flash_outcome = Some(outcome);
                self.flash_ticks_remaining = FEEDBACK_FLASH_TICKS;
                self.phase = 0;
            }
            PresenceOutcome::Pending => {}
        }
    }

    /// Advance LED animation by one 20 ms tick.
    pub fn tick(&mut self) {
        self.phase = self.phase.wrapping_add(1);
        if self.flash_ticks_remaining > 0 {
            self.flash_ticks_remaining -= 1;
            if self.flash_ticks_remaining == 0 {
                self.flash_outcome = None;
            }
        }
    }

    /// Current highest-priority visual state.
    pub const fn visual_state(&self) -> LedVisualState {
        if self.flash_ticks_remaining > 0 {
            match self.flash_outcome {
                Some(PresenceOutcome::Confirmed) => return LedVisualState::Confirmed,
                Some(PresenceOutcome::Declined) => return LedVisualState::Declined,
                _ => {}
            }
        }
        if self.wink_active {
            LedVisualState::Wink
        } else if self.check_active {
            LedVisualState::UpPrompt
        } else {
            LedVisualState::Idle
        }
    }

    /// Returns `true` while the monitor thread should keep delivering 20 ms
    /// ticks (active check, active wink, or finishing a feedback flash).
    pub const fn is_animating(&self) -> bool {
        self.check_active || self.wink_active || self.flash_ticks_remaining > 0
    }

    /// Compute the current RGB color for WS2812 output.
    pub const fn current_rgb(&self) -> RgbColor {
        let base = match self.visual_state() {
            LedVisualState::Idle => RgbColor::OFF,
            LedVisualState::UpPrompt => {
                // Smooth 1.0 s triangle-wave blue pulse (50 ticks @ 20 ms).
                let step = self.phase % 50;
                let tri = if step < 25 { step } else { 50 - step };
                let blue = 8 + (tri as u8) * 2;
                RgbColor::new(0, 0, blue)
            }
            LedVisualState::Wink => {
                // Alternating white (1.2 s) / off (~0.75 s) / cyan (1.2 s) / off (~0.75 s).
                let pos = self.phase % (Self::WINK_CYCLE_TICKS * 2);
                if pos < Self::WINK_ON_TICKS {
                    RgbColor::new(64, 64, 64)
                } else if pos < Self::WINK_CYCLE_TICKS {
                    RgbColor::OFF
                } else if pos < Self::WINK_CYCLE_TICKS + Self::WINK_ON_TICKS {
                    RgbColor::new(0, 56, 64)
                } else {
                    RgbColor::OFF
                }
            }
            LedVisualState::Confirmed => RgbColor::new(0, 64, 0),
            LedVisualState::Declined => RgbColor::new(64, 0, 0),
        };
        base.apply_dim(self.dim)
    }

    /// Compute single-bit LED illumination for plain GPIO LED output.
    pub const fn current_gpio_on(&self) -> bool {
        match self.visual_state() {
            LedVisualState::Idle => false,
            LedVisualState::UpPrompt => (self.phase / 12) % 2 == 0,
            LedVisualState::Wink => (self.phase % Self::WINK_CYCLE_TICKS) < Self::WINK_ON_TICKS,
            LedVisualState::Confirmed => true,
            LedVisualState::Declined => (self.phase / 2) % 2 == 0,
        }
    }
}

/// Host-testable GPIO button polarity, debouncing, and single-LED blink logic
/// used by `GpioPresenceHardware` on Dabao.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpioLogic {
    button_active_high: bool,
    led_active_low: bool,
    check_active: bool,
    debounce: DebounceFilter,
    led: LedStateMachine,
}

impl GpioLogic {
    pub const fn new(button_active_high: bool, led_active_low: bool, confirm_ticks: u8) -> Self {
        Self {
            button_active_high,
            led_active_low,
            check_active: false,
            debounce: DebounceFilter::new(confirm_ticks),
            led: LedStateMachine::new(false),
        }
    }

    /// Translate raw electrical pin level (`true` = High) into logical button
    /// press state according to `gpio-active-high`.
    pub const fn is_button_pressed(&self, pin_high: bool) -> bool {
        if self.button_active_high {
            pin_high
        } else {
            !pin_high
        }
    }

    /// Translate logical LED illumination (`true` = lit) into electrical pin
    /// level (`true` = High) according to `gpio-led-active-low`.
    pub const fn led_pin_is_high(&self, led_on: bool) -> bool {
        if self.led_active_low { !led_on } else { led_on }
    }

    /// Current electrical pin level (`true` = High) for the status LED.
    pub const fn current_led_pin_high(&self) -> bool {
        self.led_pin_is_high(self.led.current_gpio_on())
    }

    pub fn set_check_active(&mut self, active: bool, initial_pin_high: bool) {
        self.check_active = active;
        if active {
            self.debounce.arm(self.is_button_pressed(initial_pin_high));
        } else {
            self.debounce.disarm();
        }
        self.led.set_check_active(active);
    }

    pub fn set_wink(&mut self, active: bool) {
        self.led.set_wink(active);
    }

    pub fn on_outcome(&mut self, outcome: PresenceOutcome) {
        self.led.trigger_feedback(outcome);
    }

    /// Advance LED animation and sample the button pin on one 20 ms tick.
    pub fn tick(&mut self, pin_high: bool) -> PresenceOutcome {
        self.led.tick();
        if self.check_active && self.debounce.update(self.is_button_pressed(pin_high)) {
            PresenceOutcome::Confirmed
        } else {
            PresenceOutcome::Pending
        }
    }

    pub const fn needs_ticks(&self) -> bool {
        self.check_active || self.led.is_animating()
    }

    pub const fn visual_state(&self) -> LedVisualState {
        self.led.visual_state()
    }
}

/// Development bring-up [`PresenceHardware`] implementation that automatically
/// confirms every user-presence check after `delay_ticks` monitor ticks.
///
/// **NEVER enable in production firmware!** Intended strictly for day-1 USB
/// CTAP2 bring-up (`dev-auto-presence`) and host testing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoAcceptHardware {
    check_active: bool,
    wink_active: bool,
    delay_ticks: u8,
    remaining_ticks: u8,
    confirmed_this_check: bool,
}

impl AutoAcceptHardware {
    /// Auto-confirm immediately on `BeginCheck` (`delay_ticks = 0`).
    pub const fn immediate() -> Self {
        Self::with_delay_ticks(0)
    }

    /// Auto-confirm after `delay_ticks` periodic monitor ticks (20 ms each).
    pub const fn with_delay_ticks(delay_ticks: u8) -> Self {
        Self {
            check_active: false,
            wink_active: false,
            delay_ticks,
            remaining_ticks: 0,
            confirmed_this_check: false,
        }
    }

    pub const fn is_check_active(&self) -> bool {
        self.check_active
    }

    pub const fn is_wink_active(&self) -> bool {
        self.wink_active
    }

    pub const fn delay_ticks(&self) -> u8 {
        self.delay_ticks
    }
}

impl Default for AutoAcceptHardware {
    fn default() -> Self {
        Self::with_delay_ticks(DEFAULT_AUTO_ACCEPT_DELAY_TICKS)
    }
}

impl PresenceHardware for AutoAcceptHardware {
    fn set_check_active(&mut self, active: bool) {
        self.check_active = active;
        self.confirmed_this_check = false;
        self.remaining_ticks = if active { self.delay_ticks } else { 0 };
    }

    fn poll_input(&mut self) -> PresenceOutcome {
        if self.check_active && !self.confirmed_this_check && self.remaining_ticks == 0 {
            self.confirmed_this_check = true;
            PresenceOutcome::Confirmed
        } else {
            PresenceOutcome::Pending
        }
    }

    fn set_wink_led(&mut self, active: bool) {
        self.wink_active = active;
    }

    fn tick(&mut self) -> PresenceOutcome {
        if !self.check_active || self.confirmed_this_check {
            return PresenceOutcome::Pending;
        }
        if self.remaining_ticks > 0 {
            self.remaining_ticks -= 1;
        }
        if self.remaining_ticks == 0 {
            self.confirmed_this_check = true;
            PresenceOutcome::Confirmed
        } else {
            PresenceOutcome::Pending
        }
    }

    fn needs_ticks(&self) -> bool {
        self.check_active && !self.confirmed_this_check
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PresenceStateMachine;
    use crate::api::PresenceEvent;

    #[test]
    fn debounce_rejects_glitches_and_requires_release_if_preheld() {
        let mut f = DebounceFilter::new(3);
        f.arm(false);

        // Two active ticks followed by idle glitch do not trigger.
        assert!(!f.update(true));
        assert!(!f.update(true));
        assert!(!f.update(false));

        // Three consecutive active ticks trigger exactly once.
        assert!(!f.update(true));
        assert!(!f.update(true));
        assert!(f.update(true));
        assert!(f.is_triggered());
        assert!(!f.update(true));

        // Re-arming while still held requires release first.
        f.arm(true);
        assert!(f.is_awaiting_release());
        assert!(!f.update(true));
        assert!(!f.update(true));
        assert!(!f.update(true));
        // Release clears the guard.
        assert!(!f.update(false));
        assert!(!f.is_awaiting_release());
        // Fresh debounced press now confirms.
        assert!(!f.update(true));
        assert!(!f.update(true));
        assert!(f.update(true));
    }

    #[test]
    fn captouch_filter_threshold_underflow_and_idle_drift() {
        let baseline = CaptouchFilter::compute_baseline(&[0, 100, 102, 98, 100]);
        assert_eq!(baseline, 100);

        let mut normal = CaptouchFilter::new(baseline, DEFAULT_CAPTOUCH_THRESHOLD, 2);
        let mut sensitive = CaptouchFilter::new(baseline, SENSITIVE_CAPTOUCH_THRESHOLD, 2);

        // Reading below baseline must not underflow or trigger.
        assert!(!normal.is_raw_touched(90));
        assert!(!sensitive.is_raw_touched(90));

        // Delta of +3 triggers sensitive (threshold=2) but not normal (threshold=5).
        assert!(!normal.is_raw_touched(103));
        assert!(sensitive.is_raw_touched(103));

        // Idle baseline tracks small ambient drift, ignores touches.
        normal.update_idle_baseline(104); // within threshold (<5)
        assert_eq!(normal.baseline(), 101);
        normal.update_idle_baseline(130); // touch spike ignored
        assert_eq!(normal.baseline(), 101);

        // Debounced touch confirmation.
        sensitive.arm(100);
        assert!(!sensitive.update(102));
        assert!(sensitive.update(103));
        assert!(!sensitive.update(104)); // one-shot
    }

    #[test]
    fn captouch_filter_live_threshold_and_debounce_tuning_preserves_baseline() {
        let mut f = CaptouchFilter::new(120, 10, 3);
        assert_eq!(f.baseline(), 120);
        assert_eq!(f.threshold(), 10);
        assert_eq!(f.confirm_ticks(), 3);

        // Delta +6 does not qualify at threshold 10.
        assert!(!f.is_raw_touched(126));

        // Lower threshold live to 5 -> takes effect immediately, baseline preserved.
        f.set_threshold(5);
        assert_eq!(f.baseline(), 120);
        assert_eq!(f.threshold(), 5);
        assert!(f.is_raw_touched(126));

        // Change debounce live from 3 ticks to 1 tick without resetting baseline.
        f.set_confirm_ticks(1);
        assert_eq!(f.baseline(), 120);
        assert_eq!(f.confirm_ticks(), 1);
        f.arm(120);
        assert!(f.update(126));

        // Increase debounce live to 4 ticks -> requires 4 consecutive active samples.
        f.set_confirm_ticks(4);
        assert_eq!(f.confirm_ticks(), 4);
        f.arm(120);
        assert!(!f.update(126));
        assert!(!f.update(126));
        assert!(!f.update(126));
        assert!(f.update(126));

        // Raising threshold above delta immediately stops touch detection.
        f.set_threshold(20);
        assert_eq!(f.baseline(), 120);
        assert!(!f.is_raw_touched(126));
        assert!(f.is_raw_touched(140));
    }

    #[test]
    fn led_state_machine_priorities_colors_and_dim_scaling() {
        let mut led = LedStateMachine::new(false);
        assert_eq!(led.visual_state(), LedVisualState::Idle);
        assert_eq!(led.current_rgb(), RgbColor::OFF);
        assert!(!led.is_animating());

        // UP prompt pulses blue.
        led.set_check_active(true);
        assert_eq!(led.visual_state(), LedVisualState::UpPrompt);
        assert!(led.is_animating());
        let p0 = led.current_rgb();
        assert_eq!((p0.r, p0.g), (0, 0));
        assert!(p0.b > 0);
        for _ in 0..25 {
            led.tick();
        }
        let peak = led.current_rgb();
        assert!(peak.b > p0.b);

        // Wink overrides UP prompt with white/cyan flashing (1.2 s on / ~0.75 s off).
        led.set_wink(true);
        assert_eq!(led.visual_state(), LedVisualState::Wink);
        assert_eq!(led.current_rgb(), RgbColor::new(64, 64, 64));
        assert!(led.current_gpio_on());
        for _ in 0..60 {
            led.tick();
        }
        assert_eq!(led.current_rgb(), RgbColor::OFF);
        assert!(!led.current_gpio_on());
        for _ in 0..38 {
            led.tick();
        }
        assert_eq!(led.current_rgb(), RgbColor::new(0, 56, 64));
        assert!(led.current_gpio_on());

        // Confirmed flash overrides wink and stays lit briefly even after check/wink end.
        led.set_wink(false);
        led.trigger_feedback(PresenceOutcome::Confirmed);
        led.set_check_active(false);
        assert_eq!(led.visual_state(), LedVisualState::Confirmed);
        assert_eq!(led.current_rgb(), RgbColor::new(0, 64, 0));
        assert_eq!(led.current_rgb().to_ws2812_grb(), 0x0040_0000);
        assert!(led.is_animating());

        for _ in 0..FEEDBACK_FLASH_TICKS {
            led.tick();
        }
        assert_eq!(led.visual_state(), LedVisualState::Idle);
        assert_eq!(led.current_rgb(), RgbColor::OFF);
        assert!(!led.is_animating());

        // Declined flash shows red.
        led.trigger_feedback(PresenceOutcome::Declined);
        assert_eq!(led.visual_state(), LedVisualState::Declined);
        assert_eq!(led.current_rgb(), RgbColor::new(64, 0, 0));

        // Dim mode scales non-zero channels down without turning them off.
        let mut dim_led = LedStateMachine::new(true);
        dim_led.trigger_feedback(PresenceOutcome::Confirmed);
        let dim_green = dim_led.current_rgb();
        assert!(dim_green.g > 0 && dim_green.g < 64);
        assert_eq!((dim_green.r, dim_green.b), (0, 0));
    }

    #[test]
    fn gpio_logic_polarities_and_debounce() {
        // Default: active-low button (pull-up), active-high LED.
        let mut default_gpio = GpioLogic::new(false, false, 2);
        assert!(!default_gpio.is_button_pressed(true));
        assert!(default_gpio.is_button_pressed(false));
        assert!(!default_gpio.current_led_pin_high()); // idle off -> low

        default_gpio.set_check_active(true, true);
        assert!(default_gpio.current_led_pin_high()); // prompt blink starts on -> high
        assert_eq!(default_gpio.tick(false), PresenceOutcome::Pending);
        assert_eq!(default_gpio.tick(false), PresenceOutcome::Confirmed);
        default_gpio.on_outcome(PresenceOutcome::Confirmed);
        assert_eq!(default_gpio.visual_state(), LedVisualState::Confirmed);
        assert!(default_gpio.current_led_pin_high());

        // Inverted: active-high button + active-low LED.
        let mut inv_gpio = GpioLogic::new(true, true, 2);
        assert!(inv_gpio.is_button_pressed(true));
        assert!(!inv_gpio.is_button_pressed(false));
        assert!(inv_gpio.current_led_pin_high()); // idle off -> high for active-low LED

        inv_gpio.set_check_active(true, false);
        assert!(!inv_gpio.current_led_pin_high()); // prompt blink on -> low
        assert_eq!(inv_gpio.tick(true), PresenceOutcome::Pending);
        assert_eq!(inv_gpio.tick(true), PresenceOutcome::Confirmed);
    }

    #[test]
    fn auto_accept_hardware_immediate_and_delayed() {
        // Immediate mode confirms on begin_check().
        let mut sm_imm = PresenceStateMachine::new(AutoAcceptHardware::immediate());
        assert_eq!(
            sm_imm.begin_check(),
            Some(PresenceEvent::new(PresenceOutcome::Confirmed))
        );
        assert!(!sm_imm.hardware().needs_ticks());
        sm_imm.end_check();

        // Delayed mode confirms after N ticks and stops needing ticks once confirmed.
        let mut sm_del = PresenceStateMachine::new(AutoAcceptHardware::with_delay_ticks(2));
        assert_eq!(sm_del.begin_check(), None);
        assert!(sm_del.needs_ticks());
        assert_eq!(sm_del.tick(), None);
        assert_eq!(
            sm_del.tick(),
            Some(PresenceEvent::new(PresenceOutcome::Confirmed))
        );
        assert!(!sm_del.hardware().needs_ticks());
        assert_eq!(sm_del.tick(), None);

        // Ending check early cancels pending confirmation.
        sm_del.end_check();
        assert_eq!(sm_del.begin_check(), None);
        assert_eq!(sm_del.tick(), None);
        sm_del.end_check();
        assert_eq!(sm_del.tick(), None);
    }
}
