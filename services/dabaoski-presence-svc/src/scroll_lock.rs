//! Opt-in USB HID Keyboard Scroll Lock Virtual-LED backend for `dabaoski-presence-svc`.
//!
//! When `signal-scroll-lock` is disabled (the default), this module compiles to
//! a zero-sized inline no-op so `dabaoski-presence-svc` links 0 bytes and 0
//! `scroll_lock` / `usb_bao1x` / `SendKeyCode` symbols.
//!
//! **Upstream `UP-10` Notice:** In stock `xous-core@ce9a96e16`, `usb-bao1x`'s
//! server handler for `Opcode::SendKeyCode` passes raw HID usage IDs through
//! ASCII keymap tables (causing `UsbKeyCode::ScrollLock = 0x47` to type `'g'`
//! or `'u'`). Enable `signal-scroll-lock` on hardware only with a `xous.uf2`
//! carrying the 3-line `UP-10` fix (`Keyboard::from(code as u8)`), or use
//! `dabaoski-monitor watch --scroll-lock` over `signal-serial-status` on stock
//! `xous.uf2`.

#[cfg(feature = "signal-scroll-lock")]
pub use enabled::*;

#[cfg(not(feature = "signal-scroll-lock"))]
pub use disabled::*;

#[cfg(not(feature = "signal-scroll-lock"))]
mod disabled {
    use dabaoski_presence::PresenceOutcome;

    /// Zero-sized no-op stub compiled away completely when `signal-scroll-lock` is OFF.
    pub struct ScrollLockDriver;

    impl ScrollLockDriver {
        #[inline(always)]
        pub const fn new() -> Self {
            Self
        }

        #[inline(always)]
        pub fn set_check_active(&mut self, _active: bool) {}

        #[inline(always)]
        pub fn set_wink(&mut self, _active: bool) {}

        #[cfg(feature = "signal-serial-rx")]
        #[inline(always)]
        pub fn trigger_wink_burst(&mut self) {}

        #[inline(always)]
        pub fn on_outcome(&mut self, _outcome: PresenceOutcome) {}

        #[inline(always)]
        pub fn set_config(&mut self, _count: u8, _on_ms: u16, _off_ms: u16) {}

        #[inline(always)]
        pub fn tick(&mut self) {}

        #[inline(always)]
        pub const fn is_active(&self) -> bool {
            false
        }
    }
}

#[cfg(feature = "signal-scroll-lock")]
mod enabled {
    use dabaoski_presence::{PresenceOutcome, ScrollLockAction, ScrollLockBlinker};
    use usb_bao1x::{UsbDeviceState, UsbHid, UsbKeyCode};

    /// USB HID Keyboard Scroll Lock virtual-LED driver owned by the hardware
    /// monitor thread.
    pub struct ScrollLockDriver {
        usb: UsbHid,
        blinker: ScrollLockBlinker,
    }

    impl ScrollLockDriver {
        pub fn new() -> Self {
            log::warn!(
                "dabaoski-presence-svc: signal-scroll-lock enabled (UP-10: stock xous-core@ce9a96e16 usb-bao1x SendKeyCode maps raw HID codes as ASCII and types 'g'/'u' unless xous.uf2 is patched with Keyboard::from(code as u8)!)"
            );
            Self {
                usb: UsbHid::new(),
                blinker: ScrollLockBlinker::new(crate::MONITOR_TICK_MS as u16),
            }
        }

        #[inline]
        fn is_usb_configured(&self) -> bool {
            self.usb.status() == UsbDeviceState::Configured
        }

        fn capture_host_led(&self) -> Option<bool> {
            if self.blinker.is_active() {
                return Some(self.blinker.current_led());
            }
            if !self.is_usb_configured() {
                return None;
            }
            Some(
                self.usb
                    .get_led_state()
                    .map(|r| r.scroll_lock)
                    .unwrap_or(false),
            )
        }

        fn apply_action(&self, action: ScrollLockAction) {
            if action == ScrollLockAction::ToggleKey && self.is_usb_configured() {
                let _ = self.usb.send_keycode(vec![UsbKeyCode::ScrollLock], true);
            }
        }

        pub fn set_check_active(&mut self, active: bool) {
            if active {
                let Some(obs) = self.capture_host_led() else {
                    return;
                };
                let act = self.blinker.set_check_active(true, obs);
                self.apply_action(act);
            } else {
                let obs = self.blinker.current_led();
                let act = self.blinker.set_check_active(false, obs);
                self.apply_action(act);
            }
        }

        pub fn set_wink(&mut self, active: bool) {
            if active {
                let Some(obs) = self.capture_host_led() else {
                    return;
                };
                let act = self.blinker.set_wink(true, obs);
                self.apply_action(act);
            } else {
                let obs = self.blinker.current_led();
                let act = self.blinker.set_wink(false, obs);
                self.apply_action(act);
            }
        }

        #[cfg(feature = "signal-serial-rx")]
        pub fn trigger_wink_burst(&mut self) {
            let Some(obs) = self.capture_host_led() else {
                return;
            };
            let act = self.blinker.trigger_wink_burst(obs);
            self.apply_action(act);
        }

        pub fn on_outcome(&mut self, outcome: PresenceOutcome) {
            let Some(obs) = self.capture_host_led() else {
                return;
            };
            let act = self.blinker.on_outcome(outcome, obs);
            self.apply_action(act);
        }

        pub fn set_config(&mut self, count: u8, on_ms: u16, off_ms: u16) {
            let act = self.blinker.set_config(count, on_ms, off_ms);
            self.apply_action(act);
        }

        pub fn tick(&mut self) {
            let act = self.blinker.tick();
            self.apply_action(act);
        }

        #[inline]
        pub const fn is_active(&self) -> bool {
            self.blinker.is_active()
        }
    }
}
