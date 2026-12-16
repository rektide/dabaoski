//! Scalar Xous IPC contract and `#![no_std]` animation state machines for
//! `dabao-indicator-svc` (`_dabao indicator_`).
//!
//! Decouples human visual/virtual feedback (WS2812 RGB, plain GPIO LED,
//! USB HID Keyboard Scroll Lock virtual-LED, and serial virtual-LED mirroring)
//! from physical input sensing (`dabaoski-presence-svc`) and application logic.

/// XousNames server registration name for the Dabao human-feedback indicator service.
pub const SERVER_NAME_DABAO_INDICATOR: &str = "_dabao indicator_";

/// Periodic indicator animation tick interval (50 Hz).
pub const INDICATOR_TICK_MS: u16 = 20;

/// Minimum allowed blink half-cycle duration (ms).
pub const MIN_BLINK_MS: u16 = 20;

/// Maximum allowed blink half-cycle duration (ms).
pub const MAX_BLINK_MS: u16 = 5000;

/// Transient confirmation/decline feedback flash duration (25 × 20 ms = 500 ms).
pub const FEEDBACK_FLASH_TICKS: u16 = 25;

/// Finite serial-triggered wink burst duration on physical LEDs (50 × 20 ms = 1.0 s).
pub const WINK_BURST_TICKS: u16 = 50;

/// Scalar Xous IPC opcodes accepted by `dabao-indicator-svc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum IndicatorOpcode {
    /// Activate or clear the user-presence / action prompt (`arg1` = `0 | 1`).
    SetCheckActive = 1,
    /// Activate or clear visual identification (`Wink`) (`arg1` = `0 | 1`).
    SetWink = 2,
    /// Report a resolved prompt outcome (`arg1` = [`IndicatorOutcome`] as `usize`).
    OnOutcome = 3,
    /// Update runtime blink cadence (`arg1` = count, `arg2` = on_ms, `arg3` = off_ms).
    SetBlinkConfig = 4,
    /// Trigger a finite one-shot wink burst (e.g. from host `wink` command).
    TriggerWinkBurst = 5,
    /// Indicate background processing / busy state (`arg1` = `0 | 1`).
    SetBusy = 6,
    /// Flash a transient fault indication (`arg1` = fault code).
    SetFault = 7,
}

impl TryFrom<usize> for IndicatorOpcode {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::SetCheckActive),
            2 => Ok(Self::SetWink),
            3 => Ok(Self::OnOutcome),
            4 => Ok(Self::SetBlinkConfig),
            5 => Ok(Self::TriggerWinkBurst),
            6 => Ok(Self::SetBusy),
            7 => Ok(Self::SetFault),
            other => Err(other),
        }
    }
}

/// Semantic prompt outcome delivered via [`IndicatorOpcode::OnOutcome`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum IndicatorOutcome {
    Pending = 0,
    Confirmed = 1,
    Declined = 2,
    Cancelled = 3,
}

impl TryFrom<usize> for IndicatorOutcome {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Pending),
            1 => Ok(Self::Confirmed),
            2 => Ok(Self::Declined),
            3 => Ok(Self::Cancelled),
            other => Err(other),
        }
    }
}

/// Blink cycle specification with independent ON and OFF durations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndicatorBlinkSpec {
    pub count: u8,
    pub on_ms: u16,
    pub off_ms: u16,
}

impl IndicatorBlinkSpec {
    pub const DEFAULT_PROMPT: Self = Self {
        count: 0,
        on_ms: 200,
        off_ms: 300,
    };

    pub const DEFAULT_WINK: Self = Self {
        count: 4,
        on_ms: 80,
        off_ms: 80,
    };

    pub const fn new(count: u8, on_ms: u16, off_ms: u16) -> Self {
        Self {
            count,
            on_ms,
            off_ms,
        }
        .validated()
    }

    pub const fn validated(self) -> Self {
        Self {
            count: self.count,
            on_ms: clamp_u16(self.on_ms, MIN_BLINK_MS, MAX_BLINK_MS),
            off_ms: clamp_u16(self.off_ms, MIN_BLINK_MS, MAX_BLINK_MS),
        }
    }
}

impl Default for IndicatorBlinkSpec {
    fn default() -> Self {
        Self::DEFAULT_PROMPT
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

/// 24-bit RGB color for WS2812 indicator output.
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

    /// Pack into WS2812 wire order (`GRB`).
    pub const fn to_ws2812_grb(self) -> u32 {
        ((self.g as u32) << 16) | ((self.r as u32) << 8) | (self.b as u32)
    }

    pub const fn apply_dim(self, dim: bool) -> Self {
        if !dim {
            return self;
        }
        Self {
            r: scale_dim(self.r),
            g: scale_dim(self.g),
            b: scale_dim(self.b),
        }
    }
}

const fn scale_dim(v: u8) -> u8 {
    if v == 0 {
        0
    } else {
        let s = v / 5;
        if s == 0 { 1 } else { s }
    }
}

/// High-level visual state rendered by physical LEDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndicatorVisualState {
    Idle,
    Busy,
    Prompt,
    Wink,
    Confirmed,
    Declined,
}

/// Deterministic 50 Hz LED animation state machine for WS2812 and plain GPIO LEDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndicatorLedMachine {
    check_active: bool,
    busy_active: bool,
    wink_active: bool,
    wink_burst_ticks: u16,
    flash_outcome: Option<IndicatorOutcome>,
    flash_ticks_remaining: u16,
    phase: u16,
    dim: bool,
}

impl IndicatorLedMachine {
    pub const fn new(dim: bool) -> Self {
        Self {
            check_active: false,
            busy_active: false,
            wink_active: false,
            wink_burst_ticks: 0,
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

    pub fn set_busy(&mut self, active: bool) {
        self.busy_active = active;
    }

    pub fn set_wink(&mut self, active: bool) {
        if active && !self.wink_active {
            self.phase = 0;
        }
        self.wink_active = active;
        if active {
            self.wink_burst_ticks = 0;
        }
    }

    pub fn trigger_wink_burst(&mut self) {
        self.phase = 0;
        self.wink_burst_ticks = WINK_BURST_TICKS;
    }

    pub fn on_outcome(&mut self, outcome: IndicatorOutcome) {
        match outcome {
            IndicatorOutcome::Confirmed | IndicatorOutcome::Declined => {
                self.flash_outcome = Some(outcome);
                self.flash_ticks_remaining = FEEDBACK_FLASH_TICKS;
                self.phase = 0;
            }
            IndicatorOutcome::Cancelled => {
                self.check_active = false;
            }
            IndicatorOutcome::Pending => {}
        }
    }

    pub fn tick(&mut self) {
        self.phase = self.phase.wrapping_add(1);
        if self.flash_ticks_remaining > 0 {
            self.flash_ticks_remaining -= 1;
            if self.flash_ticks_remaining == 0 {
                self.flash_outcome = None;
            }
        }
        if self.wink_burst_ticks > 0 {
            self.wink_burst_ticks -= 1;
        }
    }

    pub const fn is_animating(&self) -> bool {
        self.check_active
            || self.busy_active
            || self.wink_active
            || self.wink_burst_ticks > 0
            || self.flash_ticks_remaining > 0
    }

    pub const fn visual_state(&self) -> IndicatorVisualState {
        if self.flash_ticks_remaining > 0 {
            match self.flash_outcome {
                Some(IndicatorOutcome::Confirmed) => return IndicatorVisualState::Confirmed,
                Some(IndicatorOutcome::Declined) => return IndicatorVisualState::Declined,
                _ => {}
            }
        }
        if self.wink_active || self.wink_burst_ticks > 0 {
            IndicatorVisualState::Wink
        } else if self.check_active {
            IndicatorVisualState::Prompt
        } else if self.busy_active {
            IndicatorVisualState::Busy
        } else {
            IndicatorVisualState::Idle
        }
    }

    pub const fn current_rgb(&self) -> RgbColor {
        let base = match self.visual_state() {
            IndicatorVisualState::Idle => RgbColor::OFF,
            IndicatorVisualState::Busy => RgbColor::new(32, 24, 0),
            IndicatorVisualState::Prompt => {
                let step = self.phase % 50;
                let tri = if step < 25 { step } else { 50 - step };
                RgbColor::new(0, 0, 8 + (tri as u8) * 2)
            }
            IndicatorVisualState::Wink => match (self.phase / 4) % 4 {
                0 => RgbColor::new(64, 64, 64),
                2 => RgbColor::new(0, 56, 64),
                _ => RgbColor::OFF,
            },
            IndicatorVisualState::Confirmed => RgbColor::new(0, 64, 0),
            IndicatorVisualState::Declined => RgbColor::new(64, 0, 0),
        };
        base.apply_dim(self.dim)
    }

    pub const fn current_gpio_on(&self) -> bool {
        match self.visual_state() {
            IndicatorVisualState::Idle => false,
            IndicatorVisualState::Busy => (self.phase / 20) % 2 == 0,
            IndicatorVisualState::Prompt => (self.phase / 12) % 2 == 0,
            IndicatorVisualState::Wink => (self.phase / 4) % 2 == 0,
            IndicatorVisualState::Confirmed => true,
            IndicatorVisualState::Declined => (self.phase / 2) % 2 == 0,
        }
    }
}

/// Action returned by [`ScrollLockMachine`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollLockAction {
    None,
    ToggleKey,
}

/// Pattern active in [`ScrollLockMachine`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollLockPattern {
    Idle,
    Prompt,
    Wink,
    Confirmed,
    Declined,
}

/// Standalone `#![no_std]` Scroll Lock virtual-LED state machine with
/// automatic original host-LED state capture and restoration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollLockMachine {
    tick_ms: u16,
    config: IndicatorBlinkSpec,
    check_active: bool,
    wink_active: bool,
    pattern: ScrollLockPattern,
    active_spec: IndicatorBlinkSpec,
    in_on_phase: bool,
    phase_elapsed_ms: u16,
    cycles_completed: u8,
    original_led: Option<bool>,
    current_led: bool,
}

impl ScrollLockMachine {
    const CONFIRMED_SPEC: IndicatorBlinkSpec = IndicatorBlinkSpec {
        count: 1,
        on_ms: 300,
        off_ms: 0,
    };
    const DECLINED_SPEC: IndicatorBlinkSpec = IndicatorBlinkSpec {
        count: 2,
        on_ms: 60,
        off_ms: 60,
    };

    pub const fn new(tick_ms: u16) -> Self {
        let safe_tick = if tick_ms == 0 { 1 } else { tick_ms };
        let valid_cfg = IndicatorBlinkSpec::DEFAULT_PROMPT;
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

    pub const fn is_active(&self) -> bool {
        !matches!(self.pattern, ScrollLockPattern::Idle)
    }

    pub const fn pattern(&self) -> ScrollLockPattern {
        self.pattern
    }

    pub const fn current_led(&self) -> bool {
        self.current_led
    }

    pub const fn config(&self) -> IndicatorBlinkSpec {
        self.config
    }

    pub fn set_config(&mut self, count: u8, on_ms: u16, off_ms: u16) -> ScrollLockAction {
        let valid = IndicatorBlinkSpec::new(count, on_ms, off_ms);
        self.config = valid;
        match self.pattern {
            ScrollLockPattern::Prompt => {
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

    pub fn set_check_active(&mut self, active: bool, observed_led: bool) -> ScrollLockAction {
        self.check_active = active;
        if active {
            if self.wink_active {
                return ScrollLockAction::None;
            }
            self.start_pattern(ScrollLockPattern::Prompt, self.config, observed_led)
        } else if self.pattern == ScrollLockPattern::Prompt {
            if self.wink_active {
                self.start_pattern(ScrollLockPattern::Wink, self.config, observed_led)
            } else {
                self.finish_to_idle()
            }
        } else {
            ScrollLockAction::None
        }
    }

    pub fn set_wink(&mut self, active: bool, observed_led: bool) -> ScrollLockAction {
        self.wink_active = active;
        if active {
            self.start_pattern(ScrollLockPattern::Wink, self.config, observed_led)
        } else if self.pattern == ScrollLockPattern::Wink {
            if self.check_active {
                self.start_pattern(ScrollLockPattern::Prompt, self.config, observed_led)
            } else {
                self.finish_to_idle()
            }
        } else {
            ScrollLockAction::None
        }
    }

    pub fn trigger_wink_burst(&mut self, observed_led: bool) -> ScrollLockAction {
        let spec = Self::burst_spec(self.config);
        self.start_pattern(ScrollLockPattern::Wink, spec, observed_led)
    }

    pub fn on_outcome(
        &mut self,
        outcome: IndicatorOutcome,
        observed_led: bool,
    ) -> ScrollLockAction {
        match outcome {
            IndicatorOutcome::Confirmed => {
                self.start_pattern(ScrollLockPattern::Confirmed, Self::CONFIRMED_SPEC, observed_led)
            }
            IndicatorOutcome::Declined => {
                self.start_pattern(ScrollLockPattern::Declined, Self::DECLINED_SPEC, observed_led)
            }
            IndicatorOutcome::Cancelled => self.set_check_active(false, observed_led),
            IndicatorOutcome::Pending => ScrollLockAction::None,
        }
    }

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

    const fn burst_spec(cfg: IndicatorBlinkSpec) -> IndicatorBlinkSpec {
        if cfg.count > 0 {
            cfg
        } else {
            IndicatorBlinkSpec {
                count: IndicatorBlinkSpec::DEFAULT_WINK.count,
                on_ms: cfg.on_ms,
                off_ms: cfg.off_ms,
            }
        }
    }

    fn start_pattern(
        &mut self,
        pattern: ScrollLockPattern,
        spec: IndicatorBlinkSpec,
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
            let cur = self.current_led;
            self.start_pattern(ScrollLockPattern::Prompt, self.config, cur)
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

    fn sync_led(&mut self, desired: bool) -> ScrollLockAction {
        if self.current_led != desired {
            self.current_led = desired;
            ScrollLockAction::ToggleKey
        } else {
            ScrollLockAction::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indicator_opcodes_and_outcomes_roundtrip() {
        for raw in 1..=7 {
            let op = IndicatorOpcode::try_from(raw).unwrap();
            assert_eq!(op as usize, raw);
        }
        assert_eq!(IndicatorOpcode::try_from(0), Err(0));
        assert_eq!(IndicatorOpcode::try_from(8), Err(8));

        for raw in 0..=3 {
            let o = IndicatorOutcome::try_from(raw).unwrap();
            assert_eq!(o as usize, raw);
        }
        assert_eq!(IndicatorOutcome::try_from(4), Err(4));
    }

    #[test]
    fn led_machine_priority_and_wink_burst() {
        let mut led = IndicatorLedMachine::new(false);
        assert_eq!(led.visual_state(), IndicatorVisualState::Idle);
        assert!(!led.is_animating());

        led.set_busy(true);
        assert_eq!(led.visual_state(), IndicatorVisualState::Busy);
        assert!(led.is_animating());

        led.set_check_active(true);
        assert_eq!(led.visual_state(), IndicatorVisualState::Prompt);

        led.trigger_wink_burst();
        assert_eq!(led.visual_state(), IndicatorVisualState::Wink);
        for _ in 0..WINK_BURST_TICKS {
            led.tick();
        }
        assert_eq!(led.visual_state(), IndicatorVisualState::Prompt);

        led.on_outcome(IndicatorOutcome::Confirmed);
        assert_eq!(led.visual_state(), IndicatorVisualState::Confirmed);
        assert_eq!(led.current_rgb(), RgbColor::new(0, 64, 0));
        assert_eq!(led.current_rgb().to_ws2812_grb(), 0x0040_0000);

        led.set_check_active(false);
        led.set_busy(false);
        for _ in 0..FEEDBACK_FLASH_TICKS {
            led.tick();
        }
        assert_eq!(led.visual_state(), IndicatorVisualState::Idle);
        assert!(!led.is_animating());
    }

    #[test]
    fn scroll_lock_machine_burst_restores_initial_state() {
        let mut sm = ScrollLockMachine::new(20);
        sm.set_config(2, 40, 40);
        let mut led = true;
        if sm.trigger_wink_burst(led) == ScrollLockAction::ToggleKey {
            led = !led;
        }
        assert!(sm.is_active());
        assert_eq!(sm.pattern(), ScrollLockPattern::Wink);
        for _ in 0..8 {
            if sm.tick() == ScrollLockAction::ToggleKey {
                led = !led;
            }
        }
        assert!(!sm.is_active());
        assert!(led);
    }
}
