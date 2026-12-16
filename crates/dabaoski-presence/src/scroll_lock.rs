//! Host-testable `#![no_std]` Keyboard HID Scroll Lock Virtual-LED blinker.
//!
//! Designed for both embedded Xous firmware (`services/dabaoski-presence-svc` under
//! `signal-scroll-lock`) and host-side Linux LED driving (`crates/dabaoski-monitor`
//! under `--scroll-lock`).
//!
//! Properties:
//! - Pure integer millisecond accumulator driven by periodic `tick()` calls
//!   (20 ms by default) — zero floats, zero heap allocation, zero OS dependencies.
//! - Independent `on_ms` and `off_ms` per blink cycle (clamped to `20..=5000` ms).
//! - Supports both finite cycle counts (`count > 0`, auto-stops & restores) and
//!   continuous blinking (`count == 0`, runs until cancelled/ended).
//! - Captures the host's initial Scroll Lock LED state upon leaving `Idle` and
//!   restores it automatically on completion, cancellation, or outcome pulse end.

use crate::PresenceOutcome;

/// Minimum allowed blink half-cycle duration in milliseconds (matches 20 ms tick).
pub const MIN_SCROLL_LOCK_MS: u16 = 20;

/// Maximum allowed blink half-cycle duration in milliseconds.
pub const MAX_SCROLL_LOCK_MS: u16 = 5000;

/// Default monitor tick interval for [`ScrollLockBlinker`] (50 Hz).
pub const DEFAULT_SCROLL_LOCK_TICK_MS: u16 = 20;

/// Explicit toggle action returned by [`ScrollLockBlinker`] transitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollLockAction {
    /// Host Scroll Lock LED already matches the desired state; emit nothing.
    None,
    /// Host Scroll Lock LED must change state (send `Keyboard::ScrollLock`
    /// key-press on HID, or write [`ScrollLockBlinker::current_led`] to sysfs).
    ToggleKey,
}

/// Active high-level pattern currently rendered by [`ScrollLockBlinker`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollLockPattern {
    /// Inactive; original host LED state has been restored.
    Idle,
    /// Active user-presence prompt (`BeginCheck`).
    UpPrompt,
    /// Visual identification (`CTAPHID_WINK` or serial `wink` burst).
    Wink,
    /// Brief solid confirmation pulse after `PresenceOutcome::Confirmed`.
    Confirmed,
    /// Rapid double-blink after `PresenceOutcome::Declined`.
    Declined,
}

/// Blink cycle specification with independent ON and OFF durations.
///
/// - `count == 0`: repeat continuously while active.
/// - `count > 0`: execute `count` full `(on_ms, off_ms)` cycles, then return
///   to `Idle` and restore the original host LED state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlinkSpec {
    pub count: u8,
    pub on_ms: u16,
    pub off_ms: u16,
}

impl BlinkSpec {
    /// Default continuous blink pattern for an active user-presence prompt.
    pub const DEFAULT_UP_PROMPT: Self = Self {
        count: 0,
        on_ms: 200,
        off_ms: 300,
    };

    /// Default bounded blink pattern for `CTAPHID_WINK` / serial `wink` bursts
    /// (`10` cycles × (`1200` ms on + `750` ms off) = `19.5` s).
    pub const DEFAULT_WINK: Self = Self {
        count: 10,
        on_ms: 1200,
        off_ms: 750,
    };

    /// Construct a validated [`BlinkSpec`] with `on_ms`/`off_ms` clamped to
    /// `MIN_SCROLL_LOCK_MS..=MAX_SCROLL_LOCK_MS`.
    pub const fn new(count: u8, on_ms: u16, off_ms: u16) -> Self {
        Self {
            count,
            on_ms,
            off_ms,
        }
        .validated()
    }

    /// Clamp `on_ms` and `off_ms` into `MIN_SCROLL_LOCK_MS..=MAX_SCROLL_LOCK_MS`.
    pub const fn validated(self) -> Self {
        Self {
            count: self.count,
            on_ms: clamp_u16(self.on_ms, MIN_SCROLL_LOCK_MS, MAX_SCROLL_LOCK_MS),
            off_ms: clamp_u16(self.off_ms, MIN_SCROLL_LOCK_MS, MAX_SCROLL_LOCK_MS),
        }
    }
}

impl Default for BlinkSpec {
    fn default() -> Self {
        Self::DEFAULT_UP_PROMPT
    }
}

const fn clamp_u16(v: u16, min: u16, max: u16) -> u16 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// Deterministic, integer-only Scroll Lock virtual-LED blinker with automatic
/// original-state restoration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollLockBlinker {
    tick_ms: u16,
    config: BlinkSpec,
    check_active: bool,
    wink_active: bool,
    pattern: ScrollLockPattern,
    active_spec: BlinkSpec,
    in_on_phase: bool,
    phase_elapsed_ms: u16,
    cycles_completed: u8,
    original_led: Option<bool>,
    current_led: bool,
}

impl ScrollLockBlinker {
    /// Internal solid confirm pulse (300 ms ON, skip OFF gap, restore original).
    const CONFIRMED_SPEC: BlinkSpec = BlinkSpec {
        count: 1,
        on_ms: 300,
        off_ms: 0,
    };

    /// Internal rapid double-blink on decline (2 × 60 ms ON / 60 ms OFF).
    const DECLINED_SPEC: BlinkSpec = BlinkSpec {
        count: 2,
        on_ms: 60,
        off_ms: 60,
    };

    /// Construct an idle blinker driven at `tick_ms` milliseconds per tick
    /// (clamped to `>= 1`) using [`BlinkSpec::DEFAULT_UP_PROMPT`].
    pub const fn new(tick_ms: u16) -> Self {
        Self::with_config(tick_ms, BlinkSpec::DEFAULT_UP_PROMPT)
    }

    /// Construct an idle blinker with an explicit initial [`BlinkSpec`].
    pub const fn with_config(tick_ms: u16, config: BlinkSpec) -> Self {
        let safe_tick = if tick_ms == 0 { 1 } else { tick_ms };
        let valid_cfg = config.validated();
        Self {
            tick_ms: safe_tick,
            config: valid_cfg,
            check_active: false,
            wink_active: false,
            pattern: ScrollLockPattern::Idle,
            active_spec: valid_cfg,
            in_on_phase: false,
            phase_elapsed_ms: 0,
            cycles_completed: 0,
            original_led: None,
            current_led: false,
        }
    }

    /// Returns `true` while an animation is active and periodic [`Self::tick`]
    /// calls are needed.
    pub const fn is_active(&self) -> bool {
        !matches!(self.pattern, ScrollLockPattern::Idle)
    }

    /// Current high-level visual pattern.
    pub const fn pattern(&self) -> ScrollLockPattern {
        self.pattern
    }

    /// Current validated runtime [`BlinkSpec`].
    pub const fn config(&self) -> BlinkSpec {
        self.config
    }

    /// Tracked state of the host Scroll Lock LED (`true` = lit).
    pub const fn current_led(&self) -> bool {
        self.current_led
    }

    /// Captured original host Scroll Lock LED state while active, or `None` when idle.
    pub const fn original_led(&self) -> Option<bool> {
        self.original_led
    }

    /// Update the runtime blink configuration (`count`, `on_ms`, `off_ms`),
    /// clamping `on_ms` and `off_ms` to `20..=5000` ms.
    ///
    /// If an `UpPrompt` or `Wink` sequence is currently running, the new spec
    /// takes effect immediately on a fresh `On` phase while preserving
    /// `original_led`.
    pub fn set_config(&mut self, count: u8, on_ms: u16, off_ms: u16) -> ScrollLockAction {
        let valid = BlinkSpec::new(count, on_ms, off_ms);
        self.config = valid;
        match self.pattern {
            ScrollLockPattern::UpPrompt => {
                self.active_spec = valid;
                self.in_on_phase = true;
                self.phase_elapsed_ms = 0;
                self.cycles_completed = 0;
                self.sync_led(true)
            }
            ScrollLockPattern::Wink => {
                self.active_spec = if self.wink_active {
                    valid
                } else {
                    Self::burst_spec(valid)
                };
                self.in_on_phase = true;
                self.phase_elapsed_ms = 0;
                self.cycles_completed = 0;
                self.sync_led(true)
            }
            ScrollLockPattern::Idle
            | ScrollLockPattern::Confirmed
            | ScrollLockPattern::Declined => ScrollLockAction::None,
        }
    }

    /// Arm or disarm the user-presence prompt pattern.
    ///
    /// Pass the current host Scroll Lock LED state as `observed_led` (used only
    /// when transitioning from `Idle` -> active; ignored while already active
    /// so `original_led` is never clobbered mid-blink).
    pub fn set_check_active(&mut self, active: bool, observed_led: bool) -> ScrollLockAction {
        self.check_active = active;
        if active {
            if self.wink_active {
                // Active CTAPHID_WINK has higher visual priority than UpPrompt.
                return ScrollLockAction::None;
            }
            self.start_pattern(ScrollLockPattern::UpPrompt, self.config, observed_led)
        } else if self.pattern == ScrollLockPattern::UpPrompt {
            if self.wink_active {
                self.start_pattern(ScrollLockPattern::Wink, self.config, observed_led)
            } else {
                self.finish_to_idle()
            }
        } else {
            // Do not cancel an in-flight Confirmed/Declined pulse or Wink.
            ScrollLockAction::None
        }
    }

    /// Start or stop a `CTAPHID_WINK` sequence using the current runtime
    /// [`BlinkSpec`].
    pub fn set_wink(&mut self, active: bool, observed_led: bool) -> ScrollLockAction {
        self.wink_active = active;
        if active {
            self.start_pattern(ScrollLockPattern::Wink, self.config, observed_led)
        } else if self.pattern == ScrollLockPattern::Wink {
            if self.check_active {
                self.start_pattern(ScrollLockPattern::UpPrompt, self.config, observed_led)
            } else {
                self.finish_to_idle()
            }
        } else {
            ScrollLockAction::None
        }
    }

    /// Trigger a finite one-shot wink burst (e.g. from serial `HostCmd::Wink`).
    ///
    /// Uses `config` directly when `config.count > 0`, or
    /// [`BlinkSpec::DEFAULT_WINK`]`'s count (10) with the configured
    /// `on_ms`/`off_ms` when `config.count == 0` so the burst always terminates
    /// cleanly and restores `original_led`.
    pub fn trigger_wink_burst(&mut self, observed_led: bool) -> ScrollLockAction {
        let spec = Self::burst_spec(self.config);
        self.start_pattern(ScrollLockPattern::Wink, spec, observed_led)
    }

    /// Render a transient confirmation pulse (`Confirmed`) or rapid double-blink
    /// (`Declined`), then automatically restore `original_led`.
    pub fn on_outcome(&mut self, outcome: PresenceOutcome, observed_led: bool) -> ScrollLockAction {
        match outcome {
            PresenceOutcome::Confirmed => {
                self.start_pattern(ScrollLockPattern::Confirmed, Self::CONFIRMED_SPEC, observed_led)
            }
            PresenceOutcome::Declined => {
                self.start_pattern(ScrollLockPattern::Declined, Self::DECLINED_SPEC, observed_led)
            }
            PresenceOutcome::Pending => ScrollLockAction::None,
        }
    }

    /// Immediately abort any active sequence and restore the original LED state.
    pub fn cancel_and_restore(&mut self) -> ScrollLockAction {
        self.check_active = false;
        self.wink_active = false;
        self.finish_to_idle()
    }

    /// Advance the blink state machine by one `tick_ms` interval.
    pub fn tick(&mut self) -> ScrollLockAction {
        if matches!(self.pattern, ScrollLockPattern::Idle) {
            return ScrollLockAction::None;
        }

        self.phase_elapsed_ms = self.phase_elapsed_ms.saturating_add(self.tick_ms);
        if self.in_on_phase {
            if self.phase_elapsed_ms < self.active_spec.on_ms {
                return ScrollLockAction::None;
            }
            self.phase_elapsed_ms = 0;
            if self.active_spec.off_ms == 0 {
                // Skip OFF phase (used by solid Confirmed pulse).
                self.on_cycle_complete()
            } else {
                self.in_on_phase = false;
                self.sync_led(false)
            }
        } else {
            if self.phase_elapsed_ms < self.active_spec.off_ms {
                return ScrollLockAction::None;
            }
            self.phase_elapsed_ms = 0;
            self.on_cycle_complete()
        }
    }

    const fn burst_spec(cfg: BlinkSpec) -> BlinkSpec {
        if cfg.count > 0 {
            cfg
        } else {
            BlinkSpec {
                count: BlinkSpec::DEFAULT_WINK.count,
                on_ms: cfg.on_ms,
                off_ms: cfg.off_ms,
            }
        }
    }

    fn start_pattern(
        &mut self,
        pattern: ScrollLockPattern,
        spec: BlinkSpec,
        observed_led: bool,
    ) -> ScrollLockAction {
        if self.original_led.is_none() {
            self.original_led = Some(observed_led);
            self.current_led = observed_led;
        }
        self.pattern = pattern;
        self.active_spec = spec;
        self.in_on_phase = true;
        self.phase_elapsed_ms = 0;
        self.cycles_completed = 0;
        self.sync_led(true)
    }

    fn on_cycle_complete(&mut self) -> ScrollLockAction {
        if self.active_spec.count == 0 {
            self.in_on_phase = true;
            return self.sync_led(true);
        }

        self.cycles_completed = self.cycles_completed.saturating_add(1);
        if self.cycles_completed < self.active_spec.count {
            self.in_on_phase = true;
            self.sync_led(true)
        } else if self.pattern == ScrollLockPattern::Wink && self.check_active {
            // Finite wink burst ended while an UP check is still active: resume UpPrompt.
            let current = self.current_led;
            self.start_pattern(ScrollLockPattern::UpPrompt, self.config, current)
        } else {
            self.finish_to_idle()
        }
    }

    fn finish_to_idle(&mut self) -> ScrollLockAction {
        self.pattern = ScrollLockPattern::Idle;
        self.in_on_phase = false;
        self.phase_elapsed_ms = 0;
        self.cycles_completed = 0;
        if let Some(orig) = self.original_led.take() {
            self.sync_led(orig)
        } else {
            ScrollLockAction::None
        }
    }

    fn sync_led(&mut self, desired_led: bool) -> ScrollLockAction {
        if self.current_led != desired_led {
            self.current_led = desired_led;
            ScrollLockAction::ToggleKey
        } else {
            ScrollLockAction::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper simulating a host Scroll Lock LED toggled whenever the blinker
    /// emits `ScrollLockAction::ToggleKey`.
    fn apply(action: ScrollLockAction, host_led: &mut bool, toggles: &mut usize) {
        if action == ScrollLockAction::ToggleKey {
            *host_led = !*host_led;
            *toggles += 1;
        }
    }

    #[test]
    fn asymmetric_finite_count_exact_ticks_and_toggles_from_off() {
        let mut b = ScrollLockBlinker::new(20);
        assert_eq!(b.set_config(3, 100, 260), ScrollLockAction::None);

        let mut host_led = false;
        let mut toggles = 0usize;

        // Start: immediately turns LED ON (toggle #1).
        apply(b.set_check_active(true, host_led), &mut host_led, &mut toggles);
        assert!(b.is_active());
        assert_eq!(b.pattern(), ScrollLockPattern::UpPrompt);
        assert_eq!(b.original_led(), Some(false));
        assert!(host_led);
        assert_eq!(toggles, 1);

        // Expect exactly 3 cycles of (5 ticks ON = 100 ms, 13 ticks OFF = 260 ms).
        let mut on_ticks = 0usize;
        let mut off_ticks = 0usize;
        for cycle in 0..3 {
            // 4 ticks stay ON; 5th tick turns OFF.
            for _ in 0..4 {
                let act = b.tick();
                assert_eq!(act, ScrollLockAction::None);
                assert!(host_led);
                on_ticks += 1;
            }
            let act = b.tick();
            on_ticks += 1;
            assert_eq!(act, ScrollLockAction::ToggleKey, "cycle {cycle} ON->OFF");
            apply(act, &mut host_led, &mut toggles);
            assert!(!host_led);

            // 12 ticks stay OFF; 13th tick starts next cycle (or finishes on cycle 2).
            for _ in 0..12 {
                let act = b.tick();
                assert_eq!(act, ScrollLockAction::None);
                assert!(!host_led);
                off_ticks += 1;
            }
            let act = b.tick();
            off_ticks += 1;
            if cycle < 2 {
                assert_eq!(act, ScrollLockAction::ToggleKey, "cycle {cycle} OFF->ON");
                apply(act, &mut host_led, &mut toggles);
                assert!(host_led);
                assert!(b.is_active());
            } else {
                // Final cycle ends with host_led already false == original_led -> no extra toggle.
                assert_eq!(act, ScrollLockAction::None);
                assert!(!host_led);
                assert!(!b.is_active());
                assert_eq!(b.original_led(), None);
            }
        }

        assert_eq!(on_ticks, 3 * 5); // 3 × 100 ms
        assert_eq!(off_ticks, 3 * 13); // 3 × 260 ms
        assert_eq!(toggles, 6); // 3 ON + 3 OFF
        assert!(!host_led);
        assert_eq!(b.tick(), ScrollLockAction::None);
    }

    #[test]
    fn asymmetric_finite_count_restores_original_led_when_initially_on() {
        let mut b = ScrollLockBlinker::new(20);
        b.set_config(3, 100, 260);

        let mut host_led = true;
        let mut toggles = 0usize;

        // Already ON -> 0 toggles on entry, original_led captured as Some(true).
        let act = b.set_check_active(true, host_led);
        assert_eq!(act, ScrollLockAction::None);
        assert_eq!(b.original_led(), Some(true));
        assert!(host_led);

        // Run all 3 × (5 + 13) = 54 ticks.
        for _ in 0..(3 * 18) {
            let act = b.tick();
            apply(act, &mut host_led, &mut toggles);
        }

        // Finished, idle, and restored back to ON (6 toggles: 3 OFF, 2 ON mid-cycles, 1 restore ON).
        assert!(!b.is_active());
        assert_eq!(b.original_led(), None);
        assert!(host_led);
        assert!(b.current_led());
        assert_eq!(toggles, 6);
    }

    #[test]
    fn continuous_count_zero_blinks_until_cancelled_and_restores_both_initial_states() {
        for initial in [false, true] {
            let mut b = ScrollLockBlinker::new(20);
            b.set_config(0, 60, 100); // 3 ticks ON, 5 ticks OFF

            let mut host_led = initial;
            let mut toggles = 0usize;

            apply(b.set_check_active(true, host_led), &mut host_led, &mut toggles);
            assert!(b.is_active());

            // Run 5 full cycles (40 ticks) — must stay active in continuous mode.
            for _ in 0..40 {
                let act = b.tick();
                apply(act, &mut host_led, &mut toggles);
                assert!(b.is_active());
            }
            assert!(toggles >= 10);

            // Cancel mid-ON phase: must restore `initial` immediately.
            apply(b.set_check_active(false, host_led), &mut host_led, &mut toggles);
            assert!(!b.is_active());
            assert_eq!(b.original_led(), None);
            assert_eq!(host_led, initial);
            assert_eq!(b.current_led(), initial);

            // Now test continuous Wink cancelled mid-OFF phase.
            apply(b.set_wink(true, host_led), &mut host_led, &mut toggles);
            for _ in 0..4 {
                // 3 ticks ON + 1 tick into OFF -> host_led is now false
                let act = b.tick();
                apply(act, &mut host_led, &mut toggles);
            }
            assert!(!host_led);
            apply(b.set_wink(false, host_led), &mut host_led, &mut toggles);
            assert!(!b.is_active());
            assert_eq!(host_led, initial);
        }
    }

    #[test]
    fn mid_flight_set_config_preserves_original_led_and_applies_new_spec() {
        let mut b = ScrollLockBlinker::new(20);
        b.set_config(0, 200, 300);

        let mut host_led = true;
        let mut toggles = 0usize;

        // Start continuous prompt with original_led = true.
        apply(b.set_check_active(true, host_led), &mut host_led, &mut toggles);
        // Advance 11 ticks (past 200 ms ON into OFF -> host_led is now false).
        for _ in 0..11 {
            let act = b.tick();
            apply(act, &mut host_led, &mut toggles);
        }
        assert!(!host_led);
        assert_eq!(b.original_led(), Some(true));

        // Reconfigure mid-flight to finite count = 2, on = 40 ms (2 ticks), off = 60 ms (3 ticks).
        let act = b.set_config(2, 40, 60);
        // Should immediately toggle back ON for the fresh cycle while preserving original_led = Some(true).
        assert_eq!(act, ScrollLockAction::ToggleKey);
        apply(act, &mut host_led, &mut toggles);
        assert!(host_led);
        assert_eq!(b.original_led(), Some(true));

        // 2 cycles × (2 + 3) = 10 ticks -> auto-finishes and restores host_led = true.
        for _ in 0..10 {
            let act = b.tick();
            apply(act, &mut host_led, &mut toggles);
        }
        assert!(!b.is_active());
        assert_eq!(b.original_led(), None);
        assert!(host_led);
    }

    #[test]
    fn outcome_pulses_confirmed_and_declined_restore_original_led() {
        for initial in [false, true] {
            // Confirmed pulse interrupting an active UpPrompt and surviving EndCheck.
            let mut b = ScrollLockBlinker::new(20);
            let mut host_led = initial;
            let mut toggles = 0usize;

            apply(b.set_check_active(true, host_led), &mut host_led, &mut toggles);
            for _ in 0..12 {
                // Move into OFF phase of UpPrompt.
                let act = b.tick();
                apply(act, &mut host_led, &mut toggles);
            }
            assert!(!host_led);

            apply(
                b.on_outcome(PresenceOutcome::Confirmed, host_led),
                &mut host_led,
                &mut toggles,
            );
            assert_eq!(b.pattern(), ScrollLockPattern::Confirmed);
            assert!(host_led);
            assert_eq!(b.original_led(), Some(initial));

            // EndCheck arrives mid-pulse: must NOT abort Confirmed pulse.
            assert_eq!(b.set_check_active(false, host_led), ScrollLockAction::None);
            assert_eq!(b.pattern(), ScrollLockPattern::Confirmed);

            // 15 ticks × 20 ms = 300 ms -> finishes and restores `initial`.
            for _ in 0..15 {
                let act = b.tick();
                apply(act, &mut host_led, &mut toggles);
            }
            assert!(!b.is_active());
            assert_eq!(b.original_led(), None);
            assert_eq!(host_led, initial);

            // Declined pulse directly from idle: 2 cycles × (3 ON + 3 OFF) = 12 ticks.
            let mut d_toggles = 0usize;
            apply(
                b.on_outcome(PresenceOutcome::Declined, host_led),
                &mut host_led,
                &mut d_toggles,
            );
            assert_eq!(b.pattern(), ScrollLockPattern::Declined);
            for _ in 0..12 {
                let act = b.tick();
                apply(act, &mut host_led, &mut d_toggles);
            }
            assert!(!b.is_active());
            assert_eq!(b.original_led(), None);
            assert_eq!(host_led, initial);
            assert_eq!(d_toggles, 4);
        }
    }

    #[test]
    fn wink_burst_bounds_continuous_config_and_clamps_degenerate_values() {
        let mut b = ScrollLockBlinker::new(0); // tick_ms clamped to 1
        assert_eq!(b.set_config(0, 0, 9999), ScrollLockAction::None);
        assert_eq!(
            b.config(),
            BlinkSpec {
                count: 0,
                on_ms: MIN_SCROLL_LOCK_MS,
                off_ms: MAX_SCROLL_LOCK_MS,
            }
        );

        assert_eq!(
            BlinkSpec::DEFAULT_WINK,
            BlinkSpec {
                count: 10,
                on_ms: 1200,
                off_ms: 750,
            }
        );

        let mut b2 = ScrollLockBlinker::new(20);
        b2.set_config(0, 40, 60); // continuous config -> burst runs 10 cycles at 40/60 ms
        let mut host_led = false;
        let mut toggles = 0usize;

        apply(b2.trigger_wink_burst(host_led), &mut host_led, &mut toggles);
        assert_eq!(b2.pattern(), ScrollLockPattern::Wink);
        // 10 cycles × (2 ON + 3 OFF) = 50 ticks.
        for _ in 0..50 {
            let act = b2.tick();
            apply(act, &mut host_led, &mut toggles);
        }
        assert!(!b2.is_active());
        assert!(!host_led);
        assert_eq!(toggles, 20);
    }
}
