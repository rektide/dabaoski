//! `dabao-indicator-svc` — Reusable Baochip Dabao Human Feedback & Virtual-LED Multiplexer.
//!
//! Decouples visual/virtual output actuation (WS2812 RGB on `PB5`, plain GPIO LED
//! on `PB5`, USB HID Keyboard Scroll Lock virtual-LED, and serial virtual-LED
//! mirroring via `dabao-ctl-svc`) from physical user-presence sensing
//! (`dabaoski-presence-svc`) and CTAP2 logic (`dabaoski-ctap-svc`).
//!
//! Architecture:
//! - Main IPC loop serves `IndicatorOpcode` from peer services and optional
//!   `CtlCallbackOpcode` (`SetBlinkConfig`, `TriggerWinkBurst`) from `dabao-ctl-svc`.
//! - A lightweight native `xous::create_thread_1` animation worker drives physical
//!   LED and Scroll Lock backends at 50 Hz (20 ms) while animating, and sleeps
//!   completely blocked on `receive_message` when idle. Blocking USB HID Keyboard
//!   Scroll Lock calls (60 ms `autotype_delay_ms`) stay isolated inside this PID
//!   and can never jitter `dabaoski-presence-svc`'s 20 ms captouch loop.

use dabao_platform_ipc::ctl::CtlCallbackOpcode;
#[cfg(feature = "indicator-ctl-mirror")]
use dabao_platform_ipc::ctl::UpEventKind;
use dabao_platform_ipc::indicator::{
    INDICATOR_TICK_MS, IndicatorLedMachine, IndicatorOpcode, IndicatorOutcome,
    SERVER_NAME_DABAO_INDICATOR,
};
use xous::{CID, Message, SID};

#[cfg(feature = "indicator-ws2812")]
mod ws2812_sink {
    use bao1x_api::IoxPort;
    use bao1x_api::bio::{IoConfigMode, port_and_pin_to_bio_bit};
    use bio_lib::ws2812::{LedVariant, Ws2812};
    use dabao_platform_ipc::indicator::RgbColor;

    const WS2812_PORT: IoxPort = IoxPort::PB;
    const WS2812_PIN: u8 = 5;

    pub struct Ws2812Sink {
        ws2812: Option<Ws2812>,
        last_grb: Option<u32>,
    }

    impl Ws2812Sink {
        pub fn new() -> Self {
            let led_bio_pin =
                port_and_pin_to_bio_bit(WS2812_PORT, WS2812_PIN).expect("PB5 maps to BIO[5]");
            // Use `SetOnly` so we preserve BIO captouch pin-mux configured by sibling PIDs.
            let ws2812 = match Ws2812::new(LedVariant::B, led_bio_pin, Some(IoConfigMode::SetOnly))
            {
                Ok(mut ws) => {
                    ws.send(&[RgbColor::OFF.to_ws2812_grb()]);
                    Some(ws)
                }
                Err(err) => {
                    log::error!(
                        "dabao-indicator-svc: failed to init WS2812 on PB5/BIO[{}]: {err:?}",
                        led_bio_pin.value()
                    );
                    None
                }
            };
            Self {
                ws2812,
                last_grb: Some(RgbColor::OFF.to_ws2812_grb()),
            }
        }

        pub fn apply(&mut self, color: RgbColor) {
            let grb = color.to_ws2812_grb();
            if self.last_grb != Some(grb) {
                if let Some(ws) = self.ws2812.as_mut() {
                    ws.send(&[grb]);
                }
                self.last_grb = Some(grb);
            }
        }
    }
}

#[cfg(not(feature = "indicator-ws2812"))]
mod ws2812_sink {
    use dabao_platform_ipc::indicator::RgbColor;

    pub struct Ws2812Sink;

    impl Ws2812Sink {
        #[inline(always)]
        pub const fn new() -> Self {
            Self
        }

        #[inline(always)]
        pub fn apply(&mut self, _color: RgbColor) {}
    }
}

#[cfg(feature = "indicator-gpio")]
mod gpio_sink {
    use bao1x_api::{
        IoGpio, IoSetup, IoxDir, IoxDriveStrength, IoxEnable, IoxFunction, IoxHal, IoxPort,
        IoxValue,
    };

    const LED_PORT: IoxPort = IoxPort::PB;
    const LED_PIN: u8 = 5;
    const ACTIVE_LOW: bool = cfg!(feature = "gpio-led-active-low");

    pub struct GpioLedSink {
        iox: IoxHal,
        last_high: Option<bool>,
    }

    impl GpioLedSink {
        pub fn new() -> Self {
            let iox = IoxHal::new();
            iox.setup_pin(
                LED_PORT,
                LED_PIN,
                Some(IoxDir::Output),
                Some(IoxFunction::Gpio),
                None,
                None,
                Some(IoxEnable::Enable),
                Some(IoxDriveStrength::Drive4mA),
            );
            let mut s = Self {
                iox,
                last_high: None,
            };
            s.apply(false);
            s
        }

        pub fn apply(&mut self, on: bool) {
            let high = if ACTIVE_LOW { !on } else { on };
            if self.last_high != Some(high) {
                let val = if high { IoxValue::High } else { IoxValue::Low };
                IoGpio::set_gpio_pin_value(&self.iox, LED_PORT, LED_PIN, val);
                self.last_high = Some(high);
            }
        }
    }
}

#[cfg(not(feature = "indicator-gpio"))]
mod gpio_sink {
    pub struct GpioLedSink;

    impl GpioLedSink {
        #[inline(always)]
        pub const fn new() -> Self {
            Self
        }

        #[inline(always)]
        pub fn apply(&mut self, _on: bool) {}
    }
}

#[cfg(feature = "indicator-scroll-lock")]
mod scroll_lock_sink {
    use dabao_platform_ipc::indicator::{
        INDICATOR_TICK_MS, IndicatorOutcome, ScrollLockAction, ScrollLockMachine,
    };
    use usb_bao1x::{UsbDeviceState, UsbHid, UsbKeyCode};

    pub struct ScrollLockSink {
        usb: UsbHid,
        blinker: ScrollLockMachine,
    }

    impl ScrollLockSink {
        pub fn new() -> Self {
            log::warn!(
                "dabao-indicator-svc: indicator-scroll-lock enabled (UP-10: stock xous-core@ce9a96e16 usb-bao1x SendKeyCode requires Keyboard::from(code as u8) patch before flashing!)"
            );
            Self {
                usb: UsbHid::new(),
                blinker: ScrollLockMachine::new(INDICATOR_TICK_MS),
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

        fn apply(&self, act: ScrollLockAction) {
            if act == ScrollLockAction::ToggleKey && self.is_usb_configured() {
                let _ = self.usb.send_keycode(vec![UsbKeyCode::ScrollLock], true);
            }
        }

        pub fn set_check_active(&mut self, active: bool) {
            if active {
                if let Some(obs) = self.capture_host_led() {
                    let act = self.blinker.set_check_active(true, obs);
                    self.apply(act);
                }
            } else {
                let obs = self.blinker.current_led();
                let act = self.blinker.set_check_active(false, obs);
                self.apply(act);
            }
        }

        pub fn set_wink(&mut self, active: bool) {
            if active {
                if let Some(obs) = self.capture_host_led() {
                    let act = self.blinker.set_wink(true, obs);
                    self.apply(act);
                }
            } else {
                let obs = self.blinker.current_led();
                let act = self.blinker.set_wink(false, obs);
                self.apply(act);
            }
        }

        pub fn trigger_wink_burst(&mut self) {
            if let Some(obs) = self.capture_host_led() {
                let act = self.blinker.trigger_wink_burst(obs);
                self.apply(act);
            }
        }

        pub fn on_outcome(&mut self, outcome: IndicatorOutcome) {
            if let Some(obs) = self.capture_host_led() {
                let act = self.blinker.on_outcome(outcome, obs);
                self.apply(act);
            }
        }

        pub fn set_config(&mut self, count: u8, on_ms: u16, off_ms: u16) {
            let act = self.blinker.set_config(count, on_ms, off_ms);
            self.apply(act);
        }

        pub fn tick(&mut self) {
            let act = self.blinker.tick();
            self.apply(act);
        }

        pub const fn is_active(&self) -> bool {
            self.blinker.is_active()
        }
    }
}

#[cfg(not(feature = "indicator-scroll-lock"))]
mod scroll_lock_sink {
    use dabao_platform_ipc::indicator::IndicatorOutcome;

    pub struct ScrollLockSink;

    impl ScrollLockSink {
        #[inline(always)]
        pub const fn new() -> Self {
            Self
        }

        #[inline(always)]
        pub fn set_check_active(&mut self, _active: bool) {}

        #[inline(always)]
        pub fn set_wink(&mut self, _active: bool) {}

        #[inline(always)]
        pub fn trigger_wink_burst(&mut self) {}

        #[inline(always)]
        pub fn on_outcome(&mut self, _outcome: IndicatorOutcome) {}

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

struct AnimContext {
    cmd_sid: SID,
}

fn apply_anim_msg(
    led: &mut IndicatorLedMachine,
    ws2812: &mut ws2812_sink::Ws2812Sink,
    gpio: &mut gpio_sink::GpioLedSink,
    scroll: &mut scroll_lock_sink::ScrollLockSink,
    msg: &xous::MessageEnvelope,
) {
    let Some(s) = msg.body.scalar_message() else {
        return;
    };
    match IndicatorOpcode::try_from(msg.body.id()) {
        Ok(IndicatorOpcode::SetCheckActive) => {
            let active = s.arg1 != 0;
            led.set_check_active(active);
            scroll.set_check_active(active);
        }
        Ok(IndicatorOpcode::SetWink) => {
            let active = s.arg1 != 0;
            led.set_wink(active);
            scroll.set_wink(active);
        }
        Ok(IndicatorOpcode::OnOutcome) => {
            if let Ok(outcome) = IndicatorOutcome::try_from(s.arg1) {
                led.on_outcome(outcome);
                scroll.on_outcome(outcome);
            }
        }
        Ok(IndicatorOpcode::SetBlinkConfig) => {
            scroll.set_config(s.arg1 as u8, s.arg2 as u16, s.arg3 as u16);
        }
        Ok(IndicatorOpcode::TriggerWinkBurst) => {
            led.trigger_wink_burst();
            scroll.trigger_wink_burst();
        }
        Ok(IndicatorOpcode::SetBusy) => {
            led.set_busy(s.arg1 != 0);
        }
        Ok(IndicatorOpcode::SetFault) => {
            led.on_outcome(IndicatorOutcome::Declined);
            scroll.on_outcome(IndicatorOutcome::Declined);
        }
        Err(_) => {}
    }
    ws2812.apply(led.current_rgb());
    gpio.apply(led.current_gpio_on());
}

fn anim_worker_thread(ctx_ptr: usize) {
    // SAFETY: `ctx_ptr` was allocated once by `Box::into_raw` in `spawn_anim_worker`.
    let AnimContext { cmd_sid } = *unsafe { Box::from_raw(ctx_ptr as *mut AnimContext) };

    let tt = ticktimer::Ticktimer::new().expect("failed to connect to ticktimer");
    let mut led = IndicatorLedMachine::new(cfg!(feature = "led-dim"));
    let mut ws2812 = ws2812_sink::Ws2812Sink::new();
    let mut gpio = gpio_sink::GpioLedSink::new();
    let mut scroll = scroll_lock_sink::ScrollLockSink::new();

    loop {
        if !led.is_animating() && !scroll.is_active() {
            if let Ok(msg) = xous::receive_message(cmd_sid) {
                apply_anim_msg(&mut led, &mut ws2812, &mut gpio, &mut scroll, &msg);
            }
        }

        while led.is_animating() || scroll.is_active() {
            while let Ok(Some(msg)) = xous::try_receive_message(cmd_sid) {
                apply_anim_msg(&mut led, &mut ws2812, &mut gpio, &mut scroll, &msg);
            }
            if !led.is_animating() && !scroll.is_active() {
                break;
            }
            let _ = tt.sleep_ms(INDICATOR_TICK_MS as usize);
            while let Ok(Some(msg)) = xous::try_receive_message(cmd_sid) {
                apply_anim_msg(&mut led, &mut ws2812, &mut gpio, &mut scroll, &msg);
            }
            if !led.is_animating() && !scroll.is_active() {
                break;
            }
            led.tick();
            scroll.tick();
            ws2812.apply(led.current_rgb());
            gpio.apply(led.current_gpio_on());
        }
    }
}

fn spawn_anim_worker() -> CID {
    let cmd_sid = xous::create_server().expect("failed to create indicator anim command server");
    let cmd_cid = xous::connect(cmd_sid).expect("failed to connect to indicator anim command server");
    let ctx_ptr = Box::into_raw(Box::new(AnimContext { cmd_sid })) as usize;
    let _ = xous::create_thread_1(anim_worker_thread, ctx_ptr)
        .expect("failed to spawn indicator anim worker thread");
    cmd_cid
}

fn forward_to_anim(anim_cid: CID, op: IndicatorOpcode, a1: usize, a2: usize, a3: usize) {
    let _ = xous::try_send_message(anim_cid, Message::new_scalar(op as usize, a1, a2, a3, 0));
}

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!(
        "dabao-indicator-svc starting (PID {}, ws2812={}, gpio={}, scroll_lock={}, ctl_mirror={})",
        xous::process::id(),
        cfg!(feature = "indicator-ws2812"),
        cfg!(feature = "indicator-gpio"),
        cfg!(feature = "indicator-scroll-lock"),
        cfg!(feature = "indicator-ctl-mirror"),
    );

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");
    let sid = xns
        .register_name(SERVER_NAME_DABAO_INDICATOR, Some(4))
        .expect("failed to register dabao-indicator-svc");

    let anim_cid = spawn_anim_worker();

    #[cfg(feature = "indicator-ctl-mirror")]
    let mut ctl = dabao_ctl_svc::DabaoCtlClient::try_connect(&xns);
    #[cfg(feature = "indicator-ctl-mirror")]
    let mut ctl_registered = ctl.register_indicator_listener(sid);

    loop {
        let msg = xous::receive_message(sid).expect("dabao-indicator-svc receive_message failed");

        #[cfg(feature = "indicator-ctl-mirror")]
        if !ctl_registered {
            ctl_registered = ctl.register_indicator_listener(sid);
        }

        if let Some(s) = msg.body.scalar_message() {
            // Handle callbacks pushed from `dabao-ctl-svc` (`SetBlinkConfig` / `TriggerWinkBurst`).
            match CtlCallbackOpcode::try_from(msg.body.id()) {
                Ok(CtlCallbackOpcode::SetBlinkConfig) => {
                    forward_to_anim(
                        anim_cid,
                        IndicatorOpcode::SetBlinkConfig,
                        s.arg1,
                        s.arg2,
                        s.arg3,
                    );
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, 0).ok();
                    }
                    continue;
                }
                Ok(CtlCallbackOpcode::TriggerWinkBurst) => {
                    forward_to_anim(anim_cid, IndicatorOpcode::TriggerWinkBurst, 0, 0, 0);
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, 0).ok();
                    }
                    continue;
                }
                Ok(_) => {
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, 0).ok();
                    }
                    continue;
                }
                Err(_) => {}
            }

            match IndicatorOpcode::try_from(msg.body.id()) {
                Ok(IndicatorOpcode::SetCheckActive) => {
                    let active = s.arg1 != 0;
                    forward_to_anim(anim_cid, IndicatorOpcode::SetCheckActive, s.arg1, 0, 0);
                    #[cfg(feature = "indicator-ctl-mirror")]
                    if active {
                        ctl.emit_up_event(UpEventKind::Prompt);
                    }
                }
                Ok(IndicatorOpcode::SetWink) => {
                    let active = s.arg1 != 0;
                    forward_to_anim(anim_cid, IndicatorOpcode::SetWink, s.arg1, 0, 0);
                    #[cfg(feature = "indicator-ctl-mirror")]
                    ctl.emit_wink(active);
                }
                Ok(IndicatorOpcode::OnOutcome) => {
                    forward_to_anim(anim_cid, IndicatorOpcode::OnOutcome, s.arg1, 0, 0);
                    #[cfg(feature = "indicator-ctl-mirror")]
                    if let Ok(outcome) = IndicatorOutcome::try_from(s.arg1) {
                        match outcome {
                            IndicatorOutcome::Confirmed => ctl.emit_up_event(UpEventKind::Confirmed),
                            IndicatorOutcome::Declined => ctl.emit_up_event(UpEventKind::Declined),
                            IndicatorOutcome::Cancelled => ctl.emit_up_event(UpEventKind::Cancelled),
                            IndicatorOutcome::Pending => {}
                        }
                    }
                }
                Ok(IndicatorOpcode::SetBlinkConfig) => {
                    forward_to_anim(
                        anim_cid,
                        IndicatorOpcode::SetBlinkConfig,
                        s.arg1,
                        s.arg2,
                        s.arg3,
                    );
                }
                Ok(IndicatorOpcode::TriggerWinkBurst) => {
                    forward_to_anim(anim_cid, IndicatorOpcode::TriggerWinkBurst, 0, 0, 0);
                }
                Ok(IndicatorOpcode::SetBusy) => {
                    forward_to_anim(anim_cid, IndicatorOpcode::SetBusy, s.arg1, 0, 0);
                }
                Ok(IndicatorOpcode::SetFault) => {
                    forward_to_anim(anim_cid, IndicatorOpcode::SetFault, s.arg1, 0, 0);
                }
                Err(unknown) => {
                    log::warn!("dabao-indicator-svc: unknown opcode {unknown}");
                }
            }
        }
        if msg.body.is_blocking() {
            xous::return_scalar(msg.sender, 0).ok();
        }
    }
}
