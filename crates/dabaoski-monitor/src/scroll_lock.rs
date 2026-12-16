//! Host-side Linux Scroll Lock virtual-LED driver for `dabaoski-monitor watch --scroll-lock`.
//!
//! Uses the exact same [`dabaoski_presence::ScrollLockBlinker`] state machine as
//! `dabaoski-presence-svc`, driving `/sys/class/leds/*::scrolllock/brightness`
//! directly from incoming `dabaoski-signal` serial events. This provides working
//! host Scroll Lock virtual-LED blinking immediately on stock `xous.uf2`
//! firmware while upstream `UP-10` (`usb-bao1x` `Opcode::SendKeyCode`) is open.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use dabaoski_presence::{
    DEFAULT_SCROLL_LOCK_TICK_MS, PresenceOutcome, ScrollLockAction, ScrollLockBlinker,
};
use dabaoski_signal::{AckKind, SignalEvent};

/// Minimal LED I/O abstraction so [`HostScrollLock`] is 100% unit-testable
/// without touching `/sys/class/leds`.
pub trait HostLedBackend {
    fn read_led(&self) -> Option<bool>;
    fn write_led(&mut self, on: bool) -> io::Result<()>;
}

/// Linux `/sys/class/leds/*::scrolllock/brightness` backend.
pub struct SysfsScrollLock {
    paths: Vec<PathBuf>,
}

impl SysfsScrollLock {
    /// Discover writable `/sys/class/leds/*::scrolllock/brightness` files.
    pub fn discover() -> Result<Self, String> {
        Self::discover_in(Path::new("/sys/class/leds"))
    }

    /// Discover writable `*::scrolllock/brightness` files under `leds_root`.
    pub fn discover_in(leds_root: &Path) -> Result<Self, String> {
        let entries = fs::read_dir(leds_root).map_err(|e| {
            format!(
                "cannot read {}: {e} (continuing with terminal banners only)",
                leds_root.display()
            )
        })?;

        let mut candidates = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            if name_str.ends_with("::scrolllock") {
                let brightness = entry.path().join("brightness");
                if brightness.is_file() {
                    candidates.push(brightness);
                }
            }
        }
        candidates.sort();

        if candidates.is_empty() {
            return Err(format!(
                "no {}/*::scrolllock/brightness devices found (continuing with terminal banners only)",
                leds_root.display()
            ));
        }

        let mut writable = Vec::new();
        let mut last_err: Option<io::Error> = None;
        for path in &candidates {
            let current = read_brightness_file(path).unwrap_or(false);
            let probe = if current { "1\n" } else { "0\n" };
            match fs::write(path, probe) {
                Ok(()) => writable.push(path.clone()),
                Err(e) => last_err = Some(e),
            }
        }

        if writable.is_empty() {
            let first = &candidates[0];
            let reason = last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "permission denied".to_string());
            return Err(format!(
                "found {} Scroll Lock LED(s) (e.g. {}) but cannot write ({reason}); \
                 grant write access (e.g. `sudo chmod a+w /sys/class/leds/*::scrolllock/brightness` or a udev rule) \
                 — continuing with terminal banners only",
                candidates.len(),
                first.display(),
            ));
        }

        Ok(Self { paths: writable })
    }

    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }
}

fn read_brightness_file(path: &Path) -> Option<bool> {
    let raw = fs::read_to_string(path).ok()?;
    let val = raw.trim().parse::<u32>().ok()?;
    Some(val != 0)
}

impl HostLedBackend for SysfsScrollLock {
    fn read_led(&self) -> Option<bool> {
        self.paths.first().and_then(|p| read_brightness_file(p))
    }

    fn write_led(&mut self, on: bool) -> io::Result<()> {
        let payload = if on { "1\n" } else { "0\n" };
        let mut last_err = None;
        for path in &self.paths {
            if let Err(e) = fs::write(path, payload) {
                last_err = Some(e);
            }
        }
        match last_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}

/// Host-side Scroll Lock blinker bridging decoded [`SignalEvent`]s to a
/// [`HostLedBackend`], restoring the user's original LED state on completion,
/// cancellation, or [`Drop`].
pub struct HostScrollLock<B: HostLedBackend> {
    backend: B,
    blinker: ScrollLockBlinker,
}

impl<B: HostLedBackend> HostScrollLock<B> {
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            blinker: ScrollLockBlinker::new(DEFAULT_SCROLL_LOCK_TICK_MS),
        }
    }

    pub const fn is_active(&self) -> bool {
        self.blinker.is_active()
    }

    pub const fn blinker(&self) -> &ScrollLockBlinker {
        &self.blinker
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Feed a decoded device [`SignalEvent`] into the host Scroll Lock blinker.
    pub fn handle_event(&mut self, event: &SignalEvent) {
        let obs = self.observed_led();
        let action = match *event {
            SignalEvent::UpPrompt => self.blinker.set_check_active(true, obs),
            SignalEvent::UpConfirmed => self.blinker.on_outcome(PresenceOutcome::Confirmed, obs),
            SignalEvent::UpDeclined => self.blinker.on_outcome(PresenceOutcome::Declined, obs),
            SignalEvent::UpCancelled => self.blinker.set_check_active(false, obs),
            SignalEvent::Wink { active } => self.blinker.set_wink(active, obs),
            SignalEvent::Ack { cmd: AckKind::Wink } => self.blinker.trigger_wink_burst(obs),
            SignalEvent::BlinkInfo { blink } | SignalEvent::StatusSnapshot { blink, .. } => {
                self.blinker
                    .set_config(blink.count, blink.on_ms, blink.off_ms)
            }
            _ => ScrollLockAction::None,
        };
        self.apply_action(action);
    }

    /// Advance the host blinker by one 20 ms tick.
    pub fn tick(&mut self) {
        let action = self.blinker.tick();
        self.apply_action(action);
    }

    /// Abort any active blink and restore the original LED state immediately.
    pub fn restore(&mut self) {
        let action = self.blinker.cancel_and_restore();
        self.apply_action(action);
    }

    fn observed_led(&self) -> bool {
        if self.blinker.is_active() {
            self.blinker.current_led()
        } else {
            self.backend.read_led().unwrap_or(false)
        }
    }

    fn apply_action(&mut self, action: ScrollLockAction) {
        if action == ScrollLockAction::ToggleKey {
            let _ = self.backend.write_led(self.blinker.current_led());
        }
    }
}

impl<B: HostLedBackend> Drop for HostScrollLock<B> {
    fn drop(&mut self) {
        self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dabaoski_signal::BlinkConfig;
    use std::cell::Cell;
    use std::rc::Rc;

    struct MockLed {
        state: Rc<Cell<bool>>,
        writes: Rc<Cell<usize>>,
    }

    impl MockLed {
        fn new(initial: bool) -> (Self, Rc<Cell<bool>>, Rc<Cell<usize>>) {
            let state = Rc::new(Cell::new(initial));
            let writes = Rc::new(Cell::new(0));
            (
                Self {
                    state: Rc::clone(&state),
                    writes: Rc::clone(&writes),
                },
                state,
                writes,
            )
        }
    }

    impl HostLedBackend for MockLed {
        fn read_led(&self) -> Option<bool> {
            Some(self.state.get())
        }

        fn write_led(&mut self, on: bool) -> io::Result<()> {
            self.state.set(on);
            self.writes.set(self.writes.get() + 1);
            Ok(())
        }
    }

    #[test]
    fn host_scroll_lock_tracks_blink_config_wink_burst_and_restores_on_drop() {
        let (mock, led_state, writes) = MockLed::new(true);
        {
            let mut drv = HostScrollLock::new(mock);

            // Sync finite asymmetric blink config from device BlinkInfo.
            drv.handle_event(&SignalEvent::BlinkInfo {
                blink: BlinkConfig {
                    count: 2,
                    on_ms: 40,
                    off_ms: 60,
                },
            });
            assert!(!drv.is_active());

            // Trigger wink burst via AckKind::Wink -> 2 cycles × (2 ON + 3 OFF) = 10 ticks.
            drv.handle_event(&SignalEvent::Ack { cmd: AckKind::Wink });
            assert!(drv.is_active());
            for _ in 0..10 {
                drv.tick();
            }
            assert!(!drv.is_active());
            assert!(led_state.get(), "original true state must be restored");
            assert_eq!(writes.get(), 4);

            // Start continuous UP prompt, move into OFF phase, then drop -> must restore true.
            drv.handle_event(&SignalEvent::BlinkInfo {
                blink: BlinkConfig {
                    count: 0,
                    on_ms: 40,
                    off_ms: 60,
                },
            });
            drv.handle_event(&SignalEvent::UpPrompt);
            drv.tick();
            drv.tick();
            assert!(!led_state.get());
        }
        assert!(led_state.get(), "Drop must restore original LED state");
    }
}
