//! Dabao physical user-presence & LED wink hardware backends.
//!
//! Compile-time backend selection precedence:
//! 1. `dev-auto-presence` — bring-up auto-confirm (`AutoAcceptHardware`) with loud warning.
//! 2. `gpio-presence` — plain GPIO tactile button (`PB1`) + plain GPIO LED (`PB5`).
//! 3. `bio-presence` — breadboard BIO captouch (`BIO[1]` / `PB1`) +
//!    BIO WS2812 RGB LED (`BIO[5]` / `PB5`).
//! 4. `bare-presence` (default on `board-dabao`) — bare-board SE-corner BIO captouch
//!    (`BIO[12]` / `PB12`, directly above `GND`) with no external LED.
//! 5. Fallback — fail-safe [`dabaoski_presence::PendingHardware`] (never spoofs UP).

#[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
pub const SAFE_MIN_CAPTOUCH_THRESHOLD: u32 = 2;
#[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
pub const SAFE_MAX_CAPTOUCH_THRESHOLD: u32 = 200;
#[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
pub const SAFE_MIN_DEBOUNCE_TICKS: u8 = 1;
#[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
pub const SAFE_MAX_DEBOUNCE_TICKS: u8 = 25;

/// Hard security clamp enforced inside the trusted physical UP service so an
/// untrusted host or compromised `dabao-ctl-svc` can NEVER lower captouch
/// threshold to `0` or `1` (or debounce to `0`) to spoof physical presence.
#[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
#[inline]
pub const fn clamp_captouch_config(threshold: usize, debounce_ticks: usize) -> (u32, u8) {
    let thr = if threshold < SAFE_MIN_CAPTOUCH_THRESHOLD as usize {
        SAFE_MIN_CAPTOUCH_THRESHOLD
    } else if threshold > SAFE_MAX_CAPTOUCH_THRESHOLD as usize {
        SAFE_MAX_CAPTOUCH_THRESHOLD
    } else {
        threshold as u32
    };
    let deb = if debounce_ticks < SAFE_MIN_DEBOUNCE_TICKS as usize {
        SAFE_MIN_DEBOUNCE_TICKS
    } else if debounce_ticks > SAFE_MAX_DEBOUNCE_TICKS as usize {
        SAFE_MAX_DEBOUNCE_TICKS
    } else {
        debounce_ticks as u8
    };
    (thr, deb)
}

#[cfg(feature = "dev-auto-presence")]
mod backend {
    use dabaoski_presence::{AutoAcceptHardware, DEFAULT_AUTO_ACCEPT_DELAY_TICKS};

    pub const MODE_NAME: &str = "dev-auto-presence";
    #[cfg(feature = "signal-serial-status")]
    pub const PRESENCE_MODE: dabaoski_signal::PresenceMode = dabaoski_signal::PresenceMode::DevAuto;
    pub type ActiveHardware = AutoAcceptHardware;

    pub fn init_hardware() -> ActiveHardware {
        log::warn!("SECURITY WARNING: dev-auto-presence enabled — all UP checks auto-confirm!");
        AutoAcceptHardware::with_delay_ticks(DEFAULT_AUTO_ACCEPT_DELAY_TICKS)
    }

    #[cfg(feature = "signal-serial-status")]
    pub fn report_init_status(_hw: &ActiveHardware, _server_cid: xous::CID) {}

    #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
    pub fn read_captouch_sample(
        _hw: &mut ActiveHardware,
        _use_last_if_checked: bool,
    ) -> Option<(u8, u32, u32, u32, bool)> {
        None
    }

    #[cfg(feature = "delegated-io")]
    pub fn report_delegated_init(
        _hw: &ActiveHardware,
        _sink: &mut crate::delegated::MonitorCtlSink,
    ) {
    }

    #[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
    pub fn set_captouch_config(_hw: &mut ActiveHardware, _threshold: u32, _debounce_ticks: u8) {}

    #[cfg(feature = "signal-serial-rx")]
    pub fn set_led_dim(_hw: &mut ActiveHardware, _dim: bool) {}
}

#[cfg(all(feature = "gpio-presence", not(feature = "dev-auto-presence")))]
mod backend {
    use bao1x_api::{
        IoGpio, IoSetup, IoxDir, IoxDriveStrength, IoxEnable, IoxFunction, IoxHal, IoxPort,
        IoxValue,
    };
    use dabaoski_presence::{DEFAULT_DEBOUNCE_TICKS, GpioLogic, PresenceHardware, PresenceOutcome};

    /// Dabao header `PB1` (`BIO1`) — default plain GPIO tactile button input.
    pub const DEFAULT_BUTTON_PORT: IoxPort = IoxPort::PB;
    pub const DEFAULT_BUTTON_PIN: u8 = 1;

    /// Dabao header `PB5` (`BIO5`) — default plain GPIO status/wink LED output.
    pub const DEFAULT_LED_PORT: IoxPort = IoxPort::PB;
    pub const DEFAULT_LED_PIN: u8 = 5;

    const BUTTON_ACTIVE_HIGH: bool = cfg!(feature = "gpio-active-high");
    const LED_ACTIVE_LOW: bool = cfg!(feature = "gpio-led-active-low");

    pub const MODE_NAME: &str = "gpio-presence";
    #[cfg(feature = "signal-serial-status")]
    pub const PRESENCE_MODE: dabaoski_signal::PresenceMode = dabaoski_signal::PresenceMode::Gpio;
    pub type ActiveHardware = GpioPresenceHardware;

    /// Plain GPIO tactile confirmation button + plain GPIO status/wink LED
    /// backed by Dabao's userspace `bao1x-api` [`IoxHal`] IPC client.
    pub struct GpioPresenceHardware {
        iox: IoxHal,
        logic: GpioLogic,
        last_led_high: Option<bool>,
    }

    impl GpioPresenceHardware {
        pub fn new() -> Self {
            let iox = IoxHal::new();

            // Configure button pin as GPIO input with Schmitt trigger.
            // Enable internal pull-up for default active-low wiring; disable
            // pull-up when `gpio-active-high` is selected.
            iox.setup_pin(
                DEFAULT_BUTTON_PORT,
                DEFAULT_BUTTON_PIN,
                Some(IoxDir::Input),
                Some(IoxFunction::Gpio),
                Some(IoxEnable::Enable),
                Some(if BUTTON_ACTIVE_HIGH {
                    IoxEnable::Disable
                } else {
                    IoxEnable::Enable
                }),
                None,
                None,
            );

            // Configure LED pin as GPIO output (4 mA drive, slow slew).
            iox.setup_pin(
                DEFAULT_LED_PORT,
                DEFAULT_LED_PIN,
                Some(IoxDir::Output),
                Some(IoxFunction::Gpio),
                None,
                None,
                Some(IoxEnable::Enable),
                Some(IoxDriveStrength::Drive4mA),
            );

            let logic = GpioLogic::new(BUTTON_ACTIVE_HIGH, LED_ACTIVE_LOW, DEFAULT_DEBOUNCE_TICKS);
            let mut hw = Self {
                iox,
                logic,
                last_led_high: None,
            };
            hw.sync_led();

            log::info!(
                "dabaoski-presence-svc: gpio-presence ready (button={:?}{} active_{}, led={:?}{} active_{})",
                DEFAULT_BUTTON_PORT,
                DEFAULT_BUTTON_PIN,
                if BUTTON_ACTIVE_HIGH { "high" } else { "low" },
                DEFAULT_LED_PORT,
                DEFAULT_LED_PIN,
                if LED_ACTIVE_LOW { "low" } else { "high" },
            );
            hw
        }

        fn read_button_high(&self) -> bool {
            IoGpio::get_gpio_pin_value(&self.iox, DEFAULT_BUTTON_PORT, DEFAULT_BUTTON_PIN)
                == IoxValue::High
        }

        fn sync_led(&mut self) {
            let high = self.logic.current_led_pin_high();
            if self.last_led_high != Some(high) {
                let val = if high { IoxValue::High } else { IoxValue::Low };
                IoGpio::set_gpio_pin_value(&self.iox, DEFAULT_LED_PORT, DEFAULT_LED_PIN, val);
                self.last_led_high = Some(high);
            }
        }
    }

    impl PresenceHardware for GpioPresenceHardware {
        fn set_check_active(&mut self, active: bool) {
            let initial_high = self.read_button_high();
            self.logic.set_check_active(active, initial_high);
            self.sync_led();
        }

        fn poll_input(&mut self) -> PresenceOutcome {
            // Debounced edge qualification runs deterministically in `tick()`.
            PresenceOutcome::Pending
        }

        fn set_wink_led(&mut self, active: bool) {
            self.logic.set_wink(active);
            self.sync_led();
        }

        fn tick(&mut self) -> PresenceOutcome {
            let pin_high = self.read_button_high();
            let outcome = self.logic.tick(pin_high);
            self.sync_led();
            outcome
        }

        fn on_outcome(&mut self, outcome: PresenceOutcome) {
            self.logic.on_outcome(outcome);
            self.sync_led();
        }

        fn needs_ticks(&self) -> bool {
            self.logic.needs_ticks()
        }
    }

    pub fn init_hardware() -> ActiveHardware {
        GpioPresenceHardware::new()
    }

    #[cfg(feature = "signal-serial-status")]
    pub fn report_init_status(_hw: &ActiveHardware, _server_cid: xous::CID) {}

    #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
    pub fn read_captouch_sample(
        _hw: &mut ActiveHardware,
        _use_last_if_checked: bool,
    ) -> Option<(u8, u32, u32, u32, bool)> {
        None
    }

    #[cfg(feature = "delegated-io")]
    pub fn report_delegated_init(
        _hw: &ActiveHardware,
        _sink: &mut crate::delegated::MonitorCtlSink,
    ) {
    }

    #[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
    pub fn set_captouch_config(_hw: &mut ActiveHardware, _threshold: u32, _debounce_ticks: u8) {}

    #[cfg(feature = "signal-serial-rx")]
    pub fn set_led_dim(_hw: &mut ActiveHardware, _dim: bool) {}
}

#[cfg(all(
    feature = "bio-presence",
    not(feature = "gpio-presence"),
    not(feature = "dev-auto-presence")
))]
mod backend {
    use std::time::Duration;

    use bao1x_api::IoxPort;
    use bao1x_api::bio::{IoConfigMode, port_and_pin_to_bio_bit};
    use dabaoski_presence::{
        CaptouchFilter, DEFAULT_CAPTOUCH_THRESHOLD, DEFAULT_DEBOUNCE_TICKS, LedStateMachine,
        PresenceHardware, PresenceOutcome, RgbColor, SENSITIVE_CAPTOUCH_THRESHOLD,
    };
    use bio_lib::captouch::Captouch;
    use bio_lib::ws2812::{LedVariant, Ws2812};

    /// Dabao default BIO captouch pad pin (`PB1` <-> `BIO[1]`, matching `dabao-console`).
    pub const DEFAULT_CAPTOUCH_PORT: IoxPort = IoxPort::PB;
    pub const DEFAULT_CAPTOUCH_PIN: u8 = 1;

    /// Dabao default BIO WS2812 RGB LED pin (`PB5` <-> `BIO[5]`, matching `dabao-console`).
    pub const DEFAULT_WS2812_PORT: IoxPort = IoxPort::PB;
    pub const DEFAULT_WS2812_PIN: u8 = 5;

    const CAPTOUCH_THRESHOLD: u32 = if cfg!(feature = "captouch-sensitive") {
        SENSITIVE_CAPTOUCH_THRESHOLD
    } else {
        DEFAULT_CAPTOUCH_THRESHOLD
    };
    const LED_DIM: bool = cfg!(feature = "led-dim");

    pub const MODE_NAME: &str = "bio-presence";
    #[cfg(feature = "signal-serial-status")]
    pub const PRESENCE_MODE: dabaoski_signal::PresenceMode = dabaoski_signal::PresenceMode::Bio;
    pub type ActiveHardware = BioPresenceHardware;

    /// Dabao BIO capacitive touch (`bio-lib/captouch`) + BIO WS2812 RGB LED
    /// (`bio-lib/ws2812`) implementation of [`PresenceHardware`].
    pub struct BioPresenceHardware {
        captouch: Option<Captouch>,
        ws2812: Option<Ws2812>,
        filter: CaptouchFilter,
        led: LedStateMachine,
        check_active: bool,
        last_led_grb: Option<u32>,
        #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
        last_raw: u32,
    }

    impl BioPresenceHardware {
        pub fn new() -> Self {
            let cap_bio_pin = port_and_pin_to_bio_bit(DEFAULT_CAPTOUCH_PORT, DEFAULT_CAPTOUCH_PIN)
                .expect("PB1 maps to BIO[1]");
            let led_bio_pin = port_and_pin_to_bio_bit(DEFAULT_WS2812_PORT, DEFAULT_WS2812_PIN)
                .expect("PB5 maps to BIO[5]");

            // Claim and calibrate BIO captouch first (Overwrite sets BIO[1] cleanly).
            let mut baseline = 0u32;
            let captouch = match Captouch::new(cap_bio_pin, Some(IoConfigMode::Overwrite)) {
                Ok(mut cap) => {
                    cap.set_threshold(CAPTOUCH_THRESHOLD);
                    match cap.calibrate(Some(Duration::from_millis(200))) {
                        Ok(cal) if cal > 0 => {
                            baseline = cal;
                        }
                        other => {
                            log::warn!(
                                "dabaoski-presence-svc: captouch calibrate returned {other:?}; averaging raw samples"
                            );
                            let mut samples = [0u32; 16];
                            for slot in &mut samples {
                                *slot = cap.raw_status();
                                xous::yield_slice();
                            }
                            baseline = CaptouchFilter::compute_baseline(&samples);
                        }
                    }
                    Some(cap)
                }
                Err(err) => {
                    log::error!(
                        "dabaoski-presence-svc: failed to init BIO captouch on PB{}/BIO[{}]: {err:?}; failing closed",
                        DEFAULT_CAPTOUCH_PIN,
                        cap_bio_pin.value(),
                    );
                    None
                }
            };

            // Claim WS2812 with `IoConfigMode::SetOnly` so we preserve BIO[1] captouch mapping
            // (matches `apps-dabao/dabao-console/src/cmds/ws2812.rs`).
            let ws2812 = match Ws2812::new(LedVariant::B, led_bio_pin, Some(IoConfigMode::SetOnly))
            {
                Ok(mut ws) => {
                    ws.send(&[RgbColor::OFF.to_ws2812_grb()]);
                    Some(ws)
                }
                Err(err) => {
                    log::error!(
                        "dabaoski-presence-svc: failed to init BIO WS2812 on PB{}/BIO[{}]: {err:?}",
                        DEFAULT_WS2812_PIN,
                        led_bio_pin.value(),
                    );
                    None
                }
            };

            let filter = CaptouchFilter::new(baseline, CAPTOUCH_THRESHOLD, DEFAULT_DEBOUNCE_TICKS);
            let led = LedStateMachine::new(LED_DIM);

            log::info!(
                "dabaoski-presence-svc: bio-presence ready (captouch=PB{}/BIO[{}] baseline={} threshold={}, ws2812=PB{}/BIO[{}] dim={})",
                DEFAULT_CAPTOUCH_PIN,
                cap_bio_pin.value(),
                baseline,
                CAPTOUCH_THRESHOLD,
                DEFAULT_WS2812_PIN,
                led_bio_pin.value(),
                LED_DIM,
            );

            Self {
                captouch,
                ws2812,
                filter,
                led,
                check_active: false,
                last_led_grb: Some(RgbColor::OFF.to_ws2812_grb()),
                #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
                last_raw: baseline,
            }
        }

        fn sync_led(&mut self) {
            let grb = self.led.current_rgb().to_ws2812_grb();
            if self.last_led_grb != Some(grb) {
                if let Some(ws) = self.ws2812.as_mut() {
                    ws.send(&[grb]);
                }
                self.last_led_grb = Some(grb);
            }
        }
    }

    impl PresenceHardware for BioPresenceHardware {
        fn set_check_active(&mut self, active: bool) {
            self.check_active = active;
            if active {
                let initial_raw = self
                    .captouch
                    .as_ref()
                    .map(Captouch::raw_status)
                    .unwrap_or(0);
                self.filter.arm(initial_raw);
            } else {
                self.filter.disarm();
            }
            self.led.set_check_active(active);
            self.sync_led();
        }

        fn poll_input(&mut self) -> PresenceOutcome {
            // Debounced touch detection runs deterministically on 20 ms ticks.
            PresenceOutcome::Pending
        }

        fn set_wink_led(&mut self, active: bool) {
            self.led.set_wink(active);
            self.sync_led();
        }

        fn tick(&mut self) -> PresenceOutcome {
            self.led.tick();
            self.sync_led();

            let Some(cap) = self.captouch.as_ref() else {
                return PresenceOutcome::Pending;
            };
            let raw = cap.raw_status();
            #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
            {
                self.last_raw = raw;
            }
            if self.check_active {
                if self.filter.update(raw) {
                    return PresenceOutcome::Confirmed;
                }
            } else {
                self.filter.update_idle_baseline(raw);
            }
            PresenceOutcome::Pending
        }

        fn on_outcome(&mut self, outcome: PresenceOutcome) {
            self.led.trigger_feedback(outcome);
            self.sync_led();
        }

        fn needs_ticks(&self) -> bool {
            self.check_active || self.led.is_animating()
        }
    }

    pub fn init_hardware() -> ActiveHardware {
        BioPresenceHardware::new()
    }

    #[cfg(feature = "signal-serial-status")]
    pub fn report_init_status(hw: &ActiveHardware, server_cid: xous::CID) {
        if hw.captouch.is_none() {
            crate::signal::post_hw_fault(server_cid, dabaoski_signal::FaultCode::CaptouchInitFailed);
        } else {
            #[cfg(feature = "signal-serial-tuning")]
            crate::signal::post_cap_calibrated(
                server_cid,
                DEFAULT_CAPTOUCH_PIN,
                hw.filter.baseline(),
                hw.filter.threshold(),
            );
        }
        if hw.ws2812.is_none() {
            crate::signal::post_hw_fault(server_cid, dabaoski_signal::FaultCode::Ws2812InitFailed);
        }
    }

    #[cfg(feature = "delegated-io")]
    pub fn report_delegated_init(
        hw: &ActiveHardware,
        sink: &mut crate::delegated::MonitorCtlSink,
    ) {
        if hw.captouch.is_none() {
            sink.emit_fault(0); // CaptouchInitFailed
        } else {
            #[cfg(feature = "delegated-tuning")]
            sink.emit_cap_calibrated(
                DEFAULT_CAPTOUCH_PIN,
                hw.filter.baseline(),
                hw.filter.threshold(),
            );
        }
        if hw.ws2812.is_none() {
            sink.emit_fault(1); // Ws2812InitFailed
        }
    }

    #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
    pub fn read_captouch_sample(
        hw: &mut ActiveHardware,
        use_last_if_checked: bool,
    ) -> Option<(u8, u32, u32, u32, bool)> {
        let cap = hw.captouch.as_ref()?;
        let raw = if use_last_if_checked && hw.check_active {
            hw.last_raw
        } else {
            let r = cap.raw_status();
            hw.last_raw = r;
            if !hw.check_active {
                hw.filter.update_idle_baseline(r);
            }
            r
        };
        let baseline = hw.filter.baseline();
        let threshold = hw.filter.threshold();
        let touched = hw.filter.is_raw_touched(raw);
        Some((DEFAULT_CAPTOUCH_PIN, raw, baseline, threshold, touched))
    }

    #[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
    pub fn set_captouch_config(hw: &mut ActiveHardware, threshold: u32, debounce_ticks: u8) {
        let (thr, deb) = super::clamp_captouch_config(threshold as usize, debounce_ticks as usize);
        hw.filter.set_threshold(thr);
        hw.filter.set_confirm_ticks(deb);
        if let Some(cap) = hw.captouch.as_mut() {
            cap.set_threshold(thr);
        }
        log::info!(
            "dabaoski-presence-svc: bio captouch config updated threshold={} debounce_ticks={}",
            thr,
            deb
        );
    }

    #[cfg(feature = "signal-serial-rx")]
    pub fn set_led_dim(hw: &mut ActiveHardware, dim: bool) {
        hw.led.set_dim(dim);
        hw.sync_led();
    }
}

#[cfg(all(
    feature = "bare-presence",
    not(feature = "bio-presence"),
    not(feature = "gpio-presence"),
    not(feature = "dev-auto-presence")
))]
mod backend {
    use std::time::Duration;

    use bao1x_api::IoxPort;
    use bao1x_api::bio::{IoConfigMode, port_and_pin_to_bio_bit};
    use dabaoski_presence::{
        CaptouchFilter, DEFAULT_CAPTOUCH_THRESHOLD, DEFAULT_DEBOUNCE_TICKS, PresenceHardware,
        PresenceOutcome, SENSITIVE_CAPTOUCH_THRESHOLD,
    };
    use bio_lib::captouch::Captouch;

    /// Dabao SE-corner BIO captouch pin (`PB12` <-> `BIO[12]`), located directly
    /// above `GND` on the board edge for bare-board touch without external parts.
    pub const DEFAULT_CAPTOUCH_PORT: IoxPort = IoxPort::PB;
    pub const DEFAULT_CAPTOUCH_PIN: u8 = 12;

    const CAPTOUCH_THRESHOLD: u32 = if cfg!(feature = "captouch-sensitive") {
        SENSITIVE_CAPTOUCH_THRESHOLD
    } else {
        DEFAULT_CAPTOUCH_THRESHOLD
    };

    pub const MODE_NAME: &str = "bare-presence";
    #[cfg(feature = "signal-serial-status")]
    pub const PRESENCE_MODE: dabaoski_signal::PresenceMode = dabaoski_signal::PresenceMode::Bare;
    pub type ActiveHardware = BarePresenceHardware;

    /// Bare-board Dabao SE-corner BIO capacitive touch (`PB12` / `BIO[12]`)
    /// with no external LED (leaves `PB5` and WS2812 BIO resources untouched).
    pub struct BarePresenceHardware {
        captouch: Option<Captouch>,
        filter: CaptouchFilter,
        check_active: bool,
        #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
        last_raw: u32,
    }

    impl BarePresenceHardware {
        pub fn new() -> Self {
            let cap_bio_pin = port_and_pin_to_bio_bit(DEFAULT_CAPTOUCH_PORT, DEFAULT_CAPTOUCH_PIN)
                .expect("PB12 maps to BIO[12]");

            let mut baseline = 0u32;
            let captouch = match Captouch::new(cap_bio_pin, Some(IoConfigMode::Overwrite)) {
                Ok(mut cap) => {
                    cap.set_threshold(CAPTOUCH_THRESHOLD);
                    match cap.calibrate(Some(Duration::from_millis(200))) {
                        Ok(cal) if cal > 0 => {
                            baseline = cal;
                        }
                        other => {
                            log::warn!(
                                "dabaoski-presence-svc: captouch calibrate returned {other:?}; averaging raw samples"
                            );
                            let mut samples = [0u32; 16];
                            for slot in &mut samples {
                                *slot = cap.raw_status();
                                xous::yield_slice();
                            }
                            baseline = CaptouchFilter::compute_baseline(&samples);
                        }
                    }
                    Some(cap)
                }
                Err(err) => {
                    log::error!(
                        "dabaoski-presence-svc: failed to init bare BIO captouch on PB{}/BIO[{}]: {err:?}; failing closed",
                        DEFAULT_CAPTOUCH_PIN,
                        cap_bio_pin.value(),
                    );
                    None
                }
            };

            let filter = CaptouchFilter::new(baseline, CAPTOUCH_THRESHOLD, DEFAULT_DEBOUNCE_TICKS);

            log::info!(
                "dabaoski-presence-svc: bare-presence ready (captouch=PB{}/BIO[{}] baseline={} threshold={}, no LED)",
                DEFAULT_CAPTOUCH_PIN,
                cap_bio_pin.value(),
                baseline,
                CAPTOUCH_THRESHOLD,
            );

            Self {
                captouch,
                filter,
                check_active: false,
                #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
                last_raw: baseline,
            }
        }
    }

    impl PresenceHardware for BarePresenceHardware {
        fn set_check_active(&mut self, active: bool) {
            self.check_active = active;
            if active {
                let initial_raw = self
                    .captouch
                    .as_ref()
                    .map(Captouch::raw_status)
                    .unwrap_or(0);
                self.filter.arm(initial_raw);
            } else {
                self.filter.disarm();
            }
        }

        fn poll_input(&mut self) -> PresenceOutcome {
            // Debounced touch detection runs deterministically on 20 ms ticks.
            PresenceOutcome::Pending
        }

        fn set_wink_led(&mut self, _active: bool) {
            // Bare Dabao has no onboard LED.
        }

        fn tick(&mut self) -> PresenceOutcome {
            let Some(cap) = self.captouch.as_ref() else {
                return PresenceOutcome::Pending;
            };
            let raw = cap.raw_status();
            #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
            {
                self.last_raw = raw;
            }
            if self.check_active {
                if self.filter.update(raw) {
                    return PresenceOutcome::Confirmed;
                }
            } else {
                self.filter.update_idle_baseline(raw);
            }
            PresenceOutcome::Pending
        }

        fn needs_ticks(&self) -> bool {
            self.check_active
        }
    }

    pub fn init_hardware() -> ActiveHardware {
        BarePresenceHardware::new()
    }

    #[cfg(feature = "signal-serial-status")]
    pub fn report_init_status(hw: &ActiveHardware, server_cid: xous::CID) {
        if hw.captouch.is_none() {
            crate::signal::post_hw_fault(server_cid, dabaoski_signal::FaultCode::CaptouchInitFailed);
        } else {
            #[cfg(feature = "signal-serial-tuning")]
            crate::signal::post_cap_calibrated(
                server_cid,
                DEFAULT_CAPTOUCH_PIN,
                hw.filter.baseline(),
                hw.filter.threshold(),
            );
        }
    }

    #[cfg(feature = "delegated-io")]
    pub fn report_delegated_init(
        hw: &ActiveHardware,
        sink: &mut crate::delegated::MonitorCtlSink,
    ) {
        if hw.captouch.is_none() {
            sink.emit_fault(0); // CaptouchInitFailed
        } else {
            #[cfg(feature = "delegated-tuning")]
            sink.emit_cap_calibrated(
                DEFAULT_CAPTOUCH_PIN,
                hw.filter.baseline(),
                hw.filter.threshold(),
            );
        }
    }

    #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
    pub fn read_captouch_sample(
        hw: &mut ActiveHardware,
        use_last_if_checked: bool,
    ) -> Option<(u8, u32, u32, u32, bool)> {
        let cap = hw.captouch.as_ref()?;
        let raw = if use_last_if_checked && hw.check_active {
            hw.last_raw
        } else {
            let r = cap.raw_status();
            hw.last_raw = r;
            if !hw.check_active {
                hw.filter.update_idle_baseline(r);
            }
            r
        };
        let baseline = hw.filter.baseline();
        let threshold = hw.filter.threshold();
        let touched = hw.filter.is_raw_touched(raw);
        Some((DEFAULT_CAPTOUCH_PIN, raw, baseline, threshold, touched))
    }

    #[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
    pub fn set_captouch_config(hw: &mut ActiveHardware, threshold: u32, debounce_ticks: u8) {
        let (thr, deb) = super::clamp_captouch_config(threshold as usize, debounce_ticks as usize);
        hw.filter.set_threshold(thr);
        hw.filter.set_confirm_ticks(deb);
        if let Some(cap) = hw.captouch.as_mut() {
            cap.set_threshold(thr);
        }
        log::info!(
            "dabaoski-presence-svc: bare captouch config updated threshold={} debounce_ticks={}",
            thr,
            deb
        );
    }

    #[cfg(feature = "signal-serial-rx")]
    pub fn set_led_dim(_hw: &mut ActiveHardware, _dim: bool) {}
}

#[cfg(all(
    not(feature = "dev-auto-presence"),
    not(feature = "gpio-presence"),
    not(feature = "bio-presence"),
    not(feature = "bare-presence")
))]
mod backend {
    use dabaoski_presence::PendingHardware;

    pub const MODE_NAME: &str = "pending-fallback";
    #[cfg(feature = "signal-serial-status")]
    pub const PRESENCE_MODE: dabaoski_signal::PresenceMode = dabaoski_signal::PresenceMode::Pending;
    pub type ActiveHardware = PendingHardware;

    pub fn init_hardware() -> ActiveHardware {
        log::info!(
            "dabaoski-presence-svc: running with fail-safe PendingHardware (no board feature enabled)"
        );
        PendingHardware::new()
    }

    #[cfg(feature = "signal-serial-status")]
    pub fn report_init_status(_hw: &ActiveHardware, _server_cid: xous::CID) {}

    #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
    pub fn read_captouch_sample(
        _hw: &mut ActiveHardware,
        _use_last_if_checked: bool,
    ) -> Option<(u8, u32, u32, u32, bool)> {
        None
    }

    #[cfg(feature = "delegated-io")]
    pub fn report_delegated_init(
        _hw: &ActiveHardware,
        _sink: &mut crate::delegated::MonitorCtlSink,
    ) {
    }

    #[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
    pub fn set_captouch_config(_hw: &mut ActiveHardware, _threshold: u32, _debounce_ticks: u8) {}

    #[cfg(feature = "signal-serial-rx")]
    pub fn set_led_dim(_hw: &mut ActiveHardware, _dim: bool) {}
}

// Acknowledge optional `bio-lib` when `board-dabao` (`bare-presence`) or
// `bio-presence` pulls it in alongside a higher-precedence takeover mode
// (`gpio-presence` or `dev-auto-presence`). LTO eliminates 100% of `bio-lib`
// symbols (verified via `llvm-nm`).
#[cfg(all(
    any(feature = "bare-presence", feature = "bio-presence"),
    any(feature = "gpio-presence", feature = "dev-auto-presence")
))]
use bio_lib as _;

#[cfg(feature = "signal-serial-status")]
pub use backend::{PRESENCE_MODE, report_init_status};
#[cfg(feature = "delegated-io")]
pub use backend::report_delegated_init;
#[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
pub use backend::read_captouch_sample;
#[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
pub use backend::set_captouch_config;
#[cfg(feature = "signal-serial-rx")]
pub use backend::set_led_dim;
pub use backend::{ActiveHardware, MODE_NAME, init_hardware};
