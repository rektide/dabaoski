//! Monotonic clock abstractions and [`opensk::api::clock::Clock`] adapter.

use opensk::api::clock::Clock;

/// Platform-independent monotonic millisecond clock source.
///
/// On Dabao under Xous, implement this using `ticktimer::Ticktimer::elapsed_ms()`.
/// On the host, use [`ManualClock`] for deterministic tests.
pub trait ClockProvider {
    /// Monotonic time in milliseconds since an arbitrary epoch (e.g. boot).
    fn now_ms(&self) -> u64;
}

/// Deterministic manually-advanced millisecond clock for host tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ManualClock {
    now_ms: u64,
}

impl ManualClock {
    /// Construct a clock starting at `initial_ms`.
    pub const fn new(initial_ms: u64) -> Self {
        Self { now_ms: initial_ms }
    }

    /// Advance the clock by `delta_ms` milliseconds (saturating).
    pub fn advance(&mut self, delta_ms: u64) {
        self.now_ms = self.now_ms.saturating_add(delta_ms);
    }

    /// Set the clock to an absolute millisecond timestamp.
    pub fn set(&mut self, now_ms: u64) {
        self.now_ms = now_ms;
    }
}

impl ClockProvider for ManualClock {
    fn now_ms(&self) -> u64 {
        self.now_ms
    }
}

/// Monotonic deadline timer satisfying [`opensk::api::clock::Clock::Timer`].
///
/// `DeadlineTimer::default()` has `deadline_ms == 0`, so `is_elapsed` immediately
/// returns `true` for any `u64` timestamp, matching OpenSK's required invariant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeadlineTimer {
    deadline_ms: u64,
}

impl DeadlineTimer {
    /// Deadline timestamp in milliseconds.
    pub const fn deadline_ms(&self) -> u64 {
        self.deadline_ms
    }
}

/// Adapter bridging any [`ClockProvider`] to [`opensk::api::clock::Clock`].
#[derive(Clone, Copy, Debug, Default)]
pub struct ClockAdapter<C> {
    inner: C,
}

impl<C> ClockAdapter<C> {
    pub const fn new(inner: C) -> Self {
        Self { inner }
    }

    pub const fn inner(&self) -> &C {
        &self.inner
    }

    pub fn inner_mut(&mut self) -> &mut C {
        &mut self.inner
    }

    pub fn into_inner(self) -> C {
        self.inner
    }
}

impl<C: ClockProvider> Clock for ClockAdapter<C> {
    type Timer = DeadlineTimer;

    fn make_timer(&mut self, milliseconds: usize) -> Self::Timer {
        DeadlineTimer {
            deadline_ms: self.inner.now_ms().saturating_add(milliseconds as u64),
        }
    }

    fn is_elapsed(&mut self, timer: &Self::Timer) -> bool {
        self.inner.now_ms() >= timer.deadline_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_timer_is_elapsed_and_deadlines_advance() {
        let mut clock = ClockAdapter::new(ManualClock::new(0));
        // OpenSK invariant: default timer must already be elapsed.
        assert!(clock.is_elapsed(&DeadlineTimer::default()));

        let timer = clock.make_timer(100);
        assert!(!clock.is_elapsed(&timer));

        clock.inner_mut().advance(99);
        assert!(!clock.is_elapsed(&timer));

        clock.inner_mut().advance(1);
        assert!(clock.is_elapsed(&timer));

        // Remains elapsed on subsequent checks.
        clock.inner_mut().advance(500);
        assert!(clock.is_elapsed(&timer));
    }
}
