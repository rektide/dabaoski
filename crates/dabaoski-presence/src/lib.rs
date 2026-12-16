//! User Presence (UP), hardware abstraction, LED wink primitives, and Xous IPC
//! wire types for Dabaoski.

#![cfg_attr(not(feature = "std"), no_std)]

pub mod api;
pub mod logic;
pub mod scroll_lock;

pub use crate::logic::{
    AutoAcceptHardware, CaptouchFilter, DEFAULT_AUTO_ACCEPT_DELAY_TICKS,
    DEFAULT_CAPTOUCH_THRESHOLD, DEFAULT_DEBOUNCE_TICKS, DebounceFilter, FEEDBACK_FLASH_TICKS,
    GpioLogic, LedStateMachine, LedVisualState, RgbColor, SENSITIVE_CAPTOUCH_THRESHOLD,
};
pub use crate::scroll_lock::{
    BlinkSpec, DEFAULT_SCROLL_LOCK_TICK_MS, MAX_SCROLL_LOCK_MS, MIN_SCROLL_LOCK_MS,
    ScrollLockAction, ScrollLockBlinker, ScrollLockPattern,
};

use crate::api::PresenceEvent;

/// Result of polling or receiving a physical user-presence input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum PresenceOutcome {
    /// User has not yet interacted.
    Pending = 0,
    /// User confirmed presence (button press / captouch).
    Confirmed = 1,
    /// User explicitly declined.
    Declined = 2,
}

impl TryFrom<usize> for PresenceOutcome {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Pending),
            1 => Ok(Self::Confirmed),
            2 => Ok(Self::Declined),
            other => Err(other),
        }
    }
}

/// Hardware-independent user-presence & wink interface.
///
/// Implemented over Xous IPC by `dabaoski-presence-svc`'s client library (or an
/// event-driven local SID multiplexer in `dabaoski-ctap-svc`) on Dabao, or by
/// [`AutoAcceptPresence`] in host tests.
pub trait PresenceProvider {
    /// Prepare hardware for a presence check (e.g. start LED prompt blink).
    fn begin_check(&mut self) {}

    /// Read the current user-presence state non-blockingly.
    fn poll_presence(&mut self) -> PresenceOutcome;

    /// Clean up after a presence check (e.g. turn off prompt LED).
    fn end_check(&mut self) {}

    /// Toggle visual identification (CTAPHID_WINK).
    fn set_wink(&mut self, _active: bool) {}
}

/// Host/bring-up presence provider that immediately confirms presence.
///
/// NEVER use in production firmware!
#[derive(Clone, Copy, Debug, Default)]
pub struct AutoAcceptPresence;

impl PresenceProvider for AutoAcceptPresence {
    fn poll_presence(&mut self) -> PresenceOutcome {
        PresenceOutcome::Confirmed
    }
}

/// Physical hardware abstraction for Dabao user-presence inputs (GPIO button /
/// BIO captouch) and LED indicators (UP prompt blink & `CTAPHID_WINK`).
///
/// Implemented on Dabao by the GPIO/BIO driver inside `dabaoski-presence-svc`, and
/// by [`PendingHardware`] / [`SimulatedHardware`] for bring-up and host tests.
pub trait PresenceHardware {
    /// Arm or disarm the physical presence input and prompt LED indicator.
    fn set_check_active(&mut self, active: bool);

    /// Read the current physical input state without blocking.
    fn poll_input(&mut self) -> PresenceOutcome;

    /// Drive the visual identification indicator (`CTAPHID_WINK`).
    fn set_wink_led(&mut self, active: bool);

    /// Advance periodic hardware state (debounce filters & LED animation) by
    /// one monitor tick (nominally 20 ms) and return any newly-resolved
    /// presence outcome.
    fn tick(&mut self) -> PresenceOutcome {
        self.poll_input()
    }

    /// Notify hardware of a resolved user-presence outcome so LED indicators
    /// can render brief confirmation (green) or decline/error (red) feedback.
    fn on_outcome(&mut self, _outcome: PresenceOutcome) {}

    /// Returns `true` while hardware requires periodic [`PresenceHardware::tick`]
    /// calls (active check, active wink, or finishing a transient LED flash).
    fn needs_ticks(&self) -> bool {
        false
    }
}

/// Fail-safe bring-up hardware stub that tracks check/wink state and always
/// reports [`PresenceOutcome::Pending`] (never spoofs physical user presence).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PendingHardware {
    check_active: bool,
    wink_active: bool,
}

impl PendingHardware {
    pub const fn new() -> Self {
        Self {
            check_active: false,
            wink_active: false,
        }
    }

    pub const fn is_check_active(&self) -> bool {
        self.check_active
    }

    pub const fn is_wink_active(&self) -> bool {
        self.wink_active
    }
}

impl PresenceHardware for PendingHardware {
    fn set_check_active(&mut self, active: bool) {
        self.check_active = active;
    }

    fn poll_input(&mut self) -> PresenceOutcome {
        PresenceOutcome::Pending
    }

    fn set_wink_led(&mut self, active: bool) {
        self.wink_active = active;
    }
}

/// Host-testable simulated hardware backend allowing deterministic injection of
/// button presses / declines and inspection of LED/check state transitions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SimulatedHardware {
    check_active: bool,
    wink_active: bool,
    next_outcome: Option<PresenceOutcome>,
    check_cycles: usize,
}

impl SimulatedHardware {
    pub const fn new() -> Self {
        Self {
            check_active: false,
            wink_active: false,
            next_outcome: None,
            check_cycles: 0,
        }
    }

    /// Inject a simulated physical input outcome (`Confirmed` or `Declined`).
    pub fn inject_outcome(&mut self, outcome: PresenceOutcome) {
        self.next_outcome = Some(outcome);
    }

    pub const fn is_check_active(&self) -> bool {
        self.check_active
    }

    pub const fn is_wink_active(&self) -> bool {
        self.wink_active
    }

    pub const fn check_cycles(&self) -> usize {
        self.check_cycles
    }
}

impl PresenceHardware for SimulatedHardware {
    fn set_check_active(&mut self, active: bool) {
        if active && !self.check_active {
            self.check_cycles = self.check_cycles.saturating_add(1);
        }
        self.check_active = active;
        if !active {
            self.next_outcome = None;
        }
    }

    fn poll_input(&mut self) -> PresenceOutcome {
        if !self.check_active {
            return PresenceOutcome::Pending;
        }
        self.next_outcome.take().unwrap_or(PresenceOutcome::Pending)
    }

    fn set_wink_led(&mut self, active: bool) {
        self.wink_active = active;
    }
}

/// Host-testable server-side presence state machine used by `dabaoski-presence-svc`.
///
/// Coordinates [`PresenceHardware`] arming/disarming, wink LED state, fallback
/// polling, and one-shot event delivery per active presence check so physical
/// button bounces or idle presses never leak across checks.
#[derive(Clone, Debug)]
pub struct PresenceStateMachine<H> {
    hardware: H,
    check_active: bool,
    wink_active: bool,
    latched_outcome: Option<PresenceOutcome>,
}

impl<H: PresenceHardware> PresenceStateMachine<H> {
    pub const fn new(hardware: H) -> Self {
        Self {
            hardware,
            check_active: false,
            wink_active: false,
            latched_outcome: None,
        }
    }

    /// Arm hardware for a new user-presence check.
    ///
    /// Returns `Some(event)` immediately if hardware already latched a
    /// non-pending outcome upon arming.
    pub fn begin_check(&mut self) -> Option<PresenceEvent> {
        self.check_active = true;
        self.latched_outcome = None;
        self.hardware.set_check_active(true);

        let polled = self.hardware.poll_input();
        self.on_hardware_event(polled)
    }

    /// Process an asynchronous physical input transition (e.g., from a GPIO or
    /// BIO captouch interrupt).
    ///
    /// Emits at most one [`PresenceEvent`] per active check and ignores
    /// `Pending` or out-of-check events.
    pub fn on_hardware_event(&mut self, outcome: PresenceOutcome) -> Option<PresenceEvent> {
        if !self.check_active || outcome == PresenceOutcome::Pending {
            return None;
        }
        if self.latched_outcome.is_some() {
            return None;
        }
        self.latched_outcome = Some(outcome);
        self.hardware.on_outcome(outcome);
        Some(PresenceEvent::new(outcome))
    }

    /// Advance periodic hardware state (debounce + LED animation) by one tick.
    pub fn tick(&mut self) -> Option<PresenceEvent> {
        let polled = self.hardware.tick();
        self.on_hardware_event(polled)
    }

    /// Returns `true` while periodic 20 ms monitor ticks are needed.
    pub fn needs_ticks(&self) -> bool {
        self.check_active || self.wink_active || self.hardware.needs_ticks()
    }

    /// Fallback non-blocking poll query (used by `PresenceOpcode::Poll`).
    pub fn poll(&mut self) -> PresenceOutcome {
        if !self.check_active {
            return PresenceOutcome::Pending;
        }
        if let Some(outcome) = self.latched_outcome {
            return outcome;
        }
        let polled = self.hardware.poll_input();
        if polled != PresenceOutcome::Pending {
            self.latched_outcome = Some(polled);
        }
        polled
    }

    /// Disarm hardware and clear any latched outcome from the finished check.
    pub fn end_check(&mut self) {
        self.check_active = false;
        self.latched_outcome = None;
        self.hardware.set_check_active(false);
    }

    /// Update `CTAPHID_WINK` visual identification state.
    pub fn set_wink(&mut self, active: bool) {
        self.wink_active = active;
        self.hardware.set_wink_led(active);
    }

    pub const fn is_check_active(&self) -> bool {
        self.check_active
    }

    pub const fn is_wink_active(&self) -> bool {
        self.wink_active
    }

    pub const fn hardware(&self) -> &H {
        &self.hardware
    }

    pub fn hardware_mut(&mut self) -> &mut H {
        &mut self.hardware
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_outcome_encoding() {
        assert_eq!(PresenceOutcome::try_from(0), Ok(PresenceOutcome::Pending));
        assert_eq!(PresenceOutcome::try_from(1), Ok(PresenceOutcome::Confirmed));
        assert_eq!(PresenceOutcome::try_from(2), Ok(PresenceOutcome::Declined));
        assert_eq!(PresenceOutcome::try_from(9), Err(9));
    }

    #[test]
    fn pending_hardware_tracks_state_without_spoofing_presence() {
        let mut sm = PresenceStateMachine::new(PendingHardware::new());
        assert!(!sm.is_check_active());
        assert!(!sm.is_wink_active());

        assert_eq!(sm.begin_check(), None);
        assert!(sm.is_check_active());
        assert!(sm.hardware().is_check_active());
        assert_eq!(sm.poll(), PresenceOutcome::Pending);

        sm.set_wink(true);
        assert!(sm.is_wink_active());
        assert!(sm.hardware().is_wink_active());
        sm.set_wink(false);
        assert!(!sm.hardware().is_wink_active());

        sm.end_check();
        assert!(!sm.is_check_active());
        assert!(!sm.hardware().is_check_active());
    }

    #[test]
    fn simulated_hardware_event_driven_state_transitions() {
        let mut sm = PresenceStateMachine::new(SimulatedHardware::new());

        // Hardware events while idle must be ignored.
        assert_eq!(sm.on_hardware_event(PresenceOutcome::Confirmed), None);
        assert_eq!(sm.poll(), PresenceOutcome::Pending);

        // Start check #1: asynchronous confirmation fires exactly once (debounced/latched).
        assert_eq!(sm.begin_check(), None);
        assert_eq!(sm.hardware().check_cycles(), 1);
        assert_eq!(sm.on_hardware_event(PresenceOutcome::Pending), None);
        assert_eq!(
            sm.on_hardware_event(PresenceOutcome::Confirmed),
            Some(PresenceEvent::new(PresenceOutcome::Confirmed))
        );
        // Duplicate bounce during the same check does not re-fire.
        assert_eq!(sm.on_hardware_event(PresenceOutcome::Confirmed), None);
        assert_eq!(sm.on_hardware_event(PresenceOutcome::Declined), None);
        // Fallback poll still observes the latched result until end_check.
        assert_eq!(sm.poll(), PresenceOutcome::Confirmed);

        sm.end_check();
        assert_eq!(sm.poll(), PresenceOutcome::Pending);

        // Start check #2 with a pre-injected decline observed immediately on arming.
        sm.hardware_mut().inject_outcome(PresenceOutcome::Declined);
        assert_eq!(
            sm.begin_check(),
            Some(PresenceEvent::new(PresenceOutcome::Declined))
        );
        assert_eq!(sm.hardware().check_cycles(), 2);
        assert_eq!(sm.poll(), PresenceOutcome::Declined);

        sm.end_check();
        assert!(!sm.hardware().is_check_active());
    }
}
