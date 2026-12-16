//! Option 3 decomposed I/O delegation for `dabaoski-presence-svc`.
//!
//! When `delegated-io` is enabled (and legacy `signal-serial-*` / `signal-scroll-lock`
//! are OFF), `dabaoski-presence-svc` becomes a pure trusted physical user-presence gate:
//! - Links **0** `usb-bao1x` symbols
//! - Links **0** `dabaoski-signal` wire-parser symbols
//! - Holds **0** `"_Suspend/resume manager_"` reboot authority
//! - Keeps `max_conns = Some(1)` on `"_baosk user presence_"` exclusively for `dabaoski-ctap-svc`
//! - Pushes visual UP prompts/outcomes/winks to `dabao-indicator-svc` via non-blocking scalar IPC
//! - Pushes sensor `BootReady` / `Fault` / `CapCalibrated` / `CapSample` to `dabao-ctl-svc`
//! - Under `delegated-tuning`, exposes a **separate, unprivileged** callback `SID`
//!   to `dabao-ctl-svc` whose bridge thread strictly forwards ONLY `SetTuningStream`
//!   and `SampleCapNow` to the hardware monitor — physically unable to forge
//!   `PresenceOutcome::Confirmed` or touch `PresenceStateMachine`.

#[cfg(feature = "delegated-io")]
pub use enabled::*;

#[cfg(not(feature = "delegated-io"))]
pub use disabled::*;

#[cfg(not(feature = "delegated-io"))]
mod disabled {
    use xous::CID;

    pub struct DelegatedIo;

    impl DelegatedIo {
        #[inline(always)]
        pub fn new(_xns: &xous_names::XousNames, _hw_cmd_cid: CID) -> Self {
            Self
        }

        #[inline(always)]
        pub fn on_boot_ready(&mut self) {}

        #[inline(always)]
        pub fn on_up_prompt(&mut self) {}

        #[inline(always)]
        pub fn on_up_confirmed(&mut self) {}

        #[inline(always)]
        pub fn on_up_declined(&mut self) {}

        #[inline(always)]
        pub fn on_up_cancelled(&mut self) {}

        #[inline(always)]
        pub fn on_wink(&mut self, _active: bool) {}
    }

    pub struct MonitorCtlSink;

    #[allow(dead_code)]
    impl MonitorCtlSink {
        #[inline(always)]
        pub const fn new() -> Self {
            Self
        }

        #[inline(always)]
        pub fn emit_fault(&mut self, _fault_code: usize) {}

        #[inline(always)]
        pub fn emit_cap_calibrated(&mut self, _pin: u8, _baseline: u32, _threshold: u32) {}

        #[inline(always)]
        pub fn emit_cap_sample(
            &mut self,
            _forced: bool,
            _pin: u8,
            _raw: u32,
            _baseline: u32,
            _threshold: u32,
            _touched: bool,
        ) {
        }

        #[inline(always)]
        pub fn emit_cap_unavailable(&mut self) {}
    }
}

#[cfg(feature = "delegated-io")]
mod enabled {
    use dabao_ctl_svc::DabaoCtlClient;
    use dabao_indicator_svc::DabaoIndicatorClient;
    #[cfg(feature = "delegated-tuning")]
    use dabao_platform_ipc::TuningCmd;
    use dabao_platform_ipc::ctl::{FaultKind, PresenceModeCode};
    use dabao_platform_ipc::indicator::IndicatorOutcome;
    use xous::CID;
    #[cfg(feature = "delegated-tuning")]
    use xous::{Message, SID};

    use crate::hardware;

    pub const fn active_presence_mode_code() -> PresenceModeCode {
        #[cfg(feature = "dev-auto-presence")]
        {
            PresenceModeCode::DevAuto
        }
        #[cfg(all(feature = "gpio-presence", not(feature = "dev-auto-presence")))]
        {
            PresenceModeCode::Gpio
        }
        #[cfg(all(
            feature = "bio-presence",
            not(feature = "gpio-presence"),
            not(feature = "dev-auto-presence")
        ))]
        {
            PresenceModeCode::Bio
        }
        #[cfg(all(
            feature = "bare-presence",
            not(feature = "bio-presence"),
            not(feature = "gpio-presence"),
            not(feature = "dev-auto-presence")
        ))]
        {
            PresenceModeCode::Bare
        }
        #[cfg(all(
            not(feature = "dev-auto-presence"),
            not(feature = "gpio-presence"),
            not(feature = "bio-presence"),
            not(feature = "bare-presence")
        ))]
        {
            PresenceModeCode::Pending
        }
    }

    pub struct DelegatedIo {
        ctl: DabaoCtlClient,
        indicator: DabaoIndicatorClient,
        #[cfg(feature = "delegated-tuning")]
        tuning_sid: SID,
        #[cfg(feature = "delegated-tuning")]
        tuning_registered: bool,
    }

    impl DelegatedIo {
        pub fn new(xns: &xous_names::XousNames, hw_cmd_cid: CID) -> Self {
            let mut ctl = DabaoCtlClient::try_connect(xns);
            let indicator = DabaoIndicatorClient::try_connect(xns);

            #[cfg(feature = "delegated-tuning")]
            let (tuning_sid, tuning_registered) = {
                let sid = spawn_unprivileged_tuning_bridge(hw_cmd_cid);
                let registered = ctl.register_presence_listener(sid);
                (sid, registered)
            };
            #[cfg(not(feature = "delegated-tuning"))]
            let _ = hw_cmd_cid;

            let _ = hardware::MODE_NAME;
            Self {
                ctl,
                indicator,
                #[cfg(feature = "delegated-tuning")]
                tuning_sid,
                #[cfg(feature = "delegated-tuning")]
                tuning_registered,
            }
        }

        #[cfg(feature = "delegated-tuning")]
        fn ensure_tuning_registered(&mut self) {
            if !self.tuning_registered {
                self.tuning_registered = self.ctl.register_presence_listener(self.tuning_sid);
            }
        }

        pub fn on_boot_ready(&mut self) {
            #[cfg(feature = "delegated-tuning")]
            self.ensure_tuning_registered();
            self.ctl.emit_boot_ready(active_presence_mode_code());
        }

        pub fn on_up_prompt(&mut self) {
            #[cfg(feature = "delegated-tuning")]
            self.ensure_tuning_registered();
            self.indicator.set_check_active(true);
        }

        pub fn on_up_confirmed(&mut self) {
            self.indicator.on_outcome(IndicatorOutcome::Confirmed);
            self.indicator.set_check_active(false);
        }

        pub fn on_up_declined(&mut self) {
            self.indicator.on_outcome(IndicatorOutcome::Declined);
            self.indicator.set_check_active(false);
        }

        pub fn on_up_cancelled(&mut self) {
            self.indicator.on_outcome(IndicatorOutcome::Cancelled);
            self.indicator.set_check_active(false);
        }

        pub fn on_wink(&mut self, active: bool) {
            #[cfg(feature = "delegated-tuning")]
            self.ensure_tuning_registered();
            self.indicator.set_wink(active);
        }
    }

    /// Lightweight monitor-thread telemetry emitter pushing captouch samples &
    /// init faults straight to `dabao-ctl-svc` without touching the main UP SID.
    pub struct MonitorCtlSink {
        ctl: DabaoCtlClient,
    }

    impl MonitorCtlSink {
        pub const fn new() -> Self {
            Self {
                ctl: DabaoCtlClient::new_lazy(),
            }
        }

        pub fn emit_fault(&mut self, fault_code: usize) {
            if let Ok(kind) = FaultKind::try_from(fault_code) {
                self.ctl.emit_fault(kind);
            }
        }

        pub fn emit_cap_calibrated(&mut self, pin: u8, baseline: u32, threshold: u32) {
            self.ctl.emit_cap_calibrated(pin, baseline, threshold);
        }

        pub fn emit_cap_sample(
            &mut self,
            forced: bool,
            pin: u8,
            raw: u32,
            baseline: u32,
            threshold: u32,
            touched: bool,
        ) {
            self.ctl
                .emit_cap_sample(forced, pin, raw, baseline, threshold, touched);
        }

        pub fn emit_cap_unavailable(&mut self) {
            self.ctl.emit_cap_unavailable();
        }
    }

    #[cfg(feature = "delegated-tuning")]
    struct TuningBridgeCtx {
        tuning_sid: SID,
        hw_cmd_cid: CID,
    }

    /// Spawn a strictly unprivileged callback bridge thread listening on a
    /// private `tuning_sid` shared with `dabao-ctl-svc`.
    ///
    /// Security guarantee: this thread ONLY recognizes `SetTuningStream`,
    /// `SampleCapNow`, and hard-clamped `SetCaptouchConfig` (`threshold in 2..=200`,
    /// `debounce_ticks in 1..=25`). It cannot invoke `SetCheckActive`, `OnOutcome`,
    /// or `PRESENCE_EVENT_OPCODE`, so even full compromise of `dabao-ctl-svc`
    /// cannot forge physical user presence.
    #[cfg(feature = "delegated-tuning")]
    fn spawn_unprivileged_tuning_bridge(hw_cmd_cid: CID) -> SID {
        let tuning_sid =
            xous::create_server().expect("failed to create unprivileged tuning callback SID");
        let ctx_ptr = Box::into_raw(Box::new(TuningBridgeCtx {
            tuning_sid,
            hw_cmd_cid,
        })) as usize;
        let _ = xous::create_thread_1(tuning_bridge_thread, ctx_ptr)
            .expect("failed to spawn unprivileged tuning bridge thread");
        tuning_sid
    }

    #[cfg(feature = "delegated-tuning")]
    fn tuning_bridge_thread(ctx_ptr: usize) {
        // SAFETY: `ctx_ptr` was created once by `Box::into_raw` above.
        let TuningBridgeCtx {
            tuning_sid,
            hw_cmd_cid,
        } = *unsafe { Box::from_raw(ctx_ptr as *mut TuningBridgeCtx) };

        loop {
            let Ok(msg) = xous::receive_message(tuning_sid) else {
                continue;
            };
            if let Some(s) = msg.body.scalar_message() {
                match TuningCmd::from_scalar(msg.body.id(), s.arg1, s.arg2) {
                    Some(TuningCmd::SetTuningStream(enabled)) => {
                        let _ = xous::try_send_message(
                            hw_cmd_cid,
                            Message::new_scalar(
                                crate::HwCmd::SetTuningStream as usize,
                                usize::from(enabled),
                                0,
                                0,
                                0,
                            ),
                        );
                    }
                    Some(TuningCmd::SampleCapNow) => {
                        let _ = xous::try_send_message(
                            hw_cmd_cid,
                            Message::new_scalar(crate::HwCmd::SampleCapNow as usize, 0, 0, 0, 0),
                        );
                    }
                    Some(TuningCmd::SetCaptouchConfig {
                        threshold,
                        debounce_ticks,
                    }) => {
                        let (thr, deb) = hardware::clamp_captouch_config(
                            threshold as usize,
                            debounce_ticks as usize,
                        );
                        let _ = xous::try_send_message(
                            hw_cmd_cid,
                            Message::new_scalar(
                                crate::HwCmd::SetCaptouchConfig as usize,
                                thr as usize,
                                deb as usize,
                                0,
                                0,
                            ),
                        );
                    }
                    None => {}
                }
            }
            if msg.body.is_blocking() {
                xous::return_scalar(msg.sender, 0).ok();
            }
        }
    }
}
