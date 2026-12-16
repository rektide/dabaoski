//! Opt-in USB CDC-ACM serial signalling, tiered telemetry, captouch tuning,
//! and host command RX for `dabaoski-presence-svc`.
//!
//! When none of `signal-serial-*` is enabled, this module compiles to zero-sized
//! inline no-ops so `dabaoski-presence-svc` links 0 bytes / 0 symbols from
//! `dabaoski_signal`, `usb_bao1x`, and `postcard`.

#[cfg(feature = "signal-serial-status")]
pub use enabled::*;

#[cfg(not(feature = "signal-serial-status"))]
pub use disabled::*;

#[cfg(not(feature = "signal-serial-status"))]
mod disabled {
    use xous::{CID, SID};

    pub struct SerialSignal;

    impl SerialSignal {
        #[inline(always)]
        pub fn new(_server_sid: SID, _hw_cmd_cid: CID) -> Self {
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

        #[inline(always)]
        pub fn handle_internal_msg(&mut self, _msg: &xous::MessageEnvelope) -> bool {
            false
        }
    }
}

#[cfg(feature = "signal-serial-status")]
mod enabled {
    #[cfg(feature = "signal-serial-rx")]
    use dabaoski_signal::AckKind;
    #[cfg(any(feature = "signal-serial-rx", feature = "signal-serial-tuning"))]
    use dabaoski_signal::CmdError;
    #[cfg(any(feature = "signal-serial-rx", feature = "signal-serial-tuning"))]
    use dabaoski_signal::SignalLevel;
    #[cfg(feature = "signal-serial-rx")]
    use dabaoski_signal::wire::FrameAccumulator;
    use dabaoski_signal::wire::WireCodec;
    #[cfg(feature = "signal-serial-rx")]
    use dabaoski_signal::{
        BlinkConfig, DevicePrefs, HostCmd, MAX_LEVEL, PREFS_RECORD_LEN, PREFS_SLOT_A,
        PREFS_SLOT_B, PrefKey, PrefsAbState, encode_prefs_record, load_ab_prefs, next_write_slot,
    };
    use dabaoski_signal::{FaultCode, RuntimeSignalConfig, SignalEvent};
    use usb_bao1x::UsbHid;
    use xous::{CID, Message, SID};

    #[cfg(feature = "signal-wire-postcard")]
    type ActiveCodec = dabaoski_signal::wire::PostcardCodec;
    #[cfg(all(feature = "signal-wire-kv", not(feature = "signal-wire-postcard")))]
    type ActiveCodec = dabaoski_signal::wire::KvCodec;
    #[cfg(not(any(feature = "signal-wire-postcard", feature = "signal-wire-kv")))]
    type ActiveCodec = dabaoski_signal::wire::JsonlCodec;

    #[cfg(any(feature = "signal-serial-rx", feature = "signal-serial-tuning"))]
    use crate::HwCmd;
    use crate::hardware;

    /// Internal scalar opcodes posted to `dabaoski-presence-svc`'s main server SID.
    pub const OPCODE_HW_FAULT: usize = 0x8001;
    #[cfg(feature = "signal-serial-tuning")]
    pub const OPCODE_CAP_CALIBRATED: usize = 0x8002;
    #[cfg(feature = "signal-serial-tuning")]
    pub const OPCODE_CAP_SAMPLE: usize = 0x8003;
    #[cfg(feature = "signal-serial-tuning")]
    pub const OPCODE_CAP_SAMPLE_FORCED: usize = 0x8004;
    #[cfg(feature = "signal-serial-tuning")]
    pub const OPCODE_CAP_UNAVAILABLE: usize = 0x8005;
    #[cfg(feature = "signal-serial-rx")]
    pub const OPCODE_RX_CMD: usize = 0x8010;

    /// Command discriminator packed into `arg1` of [`OPCODE_RX_CMD`].
    #[cfg(feature = "signal-serial-rx")]
    #[repr(usize)]
    enum RxCmdTag {
        Ping = 0,
        GetStatus = 1,
        GetLevel = 2,
        SetLevel = 3,
        GetBlink = 4,
        SetBlink = 5,
        SampleCap = 6,
        Reboot = 7,
        CmdErr = 8,
        Wink = 9,
        GetPrefs = 10,
        SetPref = 11,
        SavePrefs = 12,
        ResetPrefs = 13,
    }

    pub struct SerialSignal {
        usb: UsbHid,
        tt: ticktimer::Ticktimer,
        config: RuntimeSignalConfig,
        #[cfg(feature = "signal-serial-rx")]
        hw_cmd_cid: CID,
        #[cfg(feature = "signal-serial-rx")]
        up_checks: u32,
        #[cfg(feature = "signal-serial-rx")]
        up_confirms: u32,
        #[cfg(feature = "signal-serial-rx")]
        prefs: DevicePrefs,
        #[cfg(feature = "signal-serial-rx")]
        ab_state: PrefsAbState,
        #[cfg(feature = "signal-serial-rx")]
        prefs_persisted: bool,
        #[cfg(feature = "signal-serial-rx")]
        ks: Option<keystore::Keystore>,
    }

    impl SerialSignal {
        pub fn new(server_sid: SID, hw_cmd_cid: CID) -> Self {
            let usb = UsbHid::new();
            let tt = ticktimer::Ticktimer::new().expect("failed to connect to ticktimer");
            #[cfg(feature = "signal-serial-rx")]
            let (ks, prefs, ab_state) = {
                let ks = xous_names::XousNames::new()
                    .ok()
                    .map(|xns| keystore::Keystore::new(&xns));
                let (prefs, ab_state) = if let Some(ref ks) = ks {
                    let slot_a = ks
                        .read_app_key(PREFS_SLOT_A)
                        .unwrap_or([0xFF; PREFS_RECORD_LEN]);
                    let slot_b = ks
                        .read_app_key(PREFS_SLOT_B)
                        .unwrap_or([0xFF; PREFS_RECORD_LEN]);
                    load_ab_prefs(&slot_a, &slot_b)
                } else {
                    (DevicePrefs::default(), PrefsAbState::UNINITIALIZED)
                };
                (ks, prefs, ab_state)
            };

            #[cfg(feature = "signal-serial-rx")]
            let mut config = RuntimeSignalConfig::with_level(prefs.boot_signal_level);
            #[cfg(not(feature = "signal-serial-rx"))]
            let config = RuntimeSignalConfig::new();

            #[cfg(feature = "signal-serial-rx")]
            {
                let blink = config.set_blink(prefs.blink());
                let _ = xous::try_send_message(
                    hw_cmd_cid,
                    Message::new_scalar(
                        HwCmd::SetBlinkConfig as usize,
                        blink.count as usize,
                        blink.on_ms as usize,
                        blink.off_ms as usize,
                        0,
                    ),
                );
                let _ = xous::try_send_message(
                    hw_cmd_cid,
                    Message::new_scalar(
                        HwCmd::SetCaptouchConfig as usize,
                        prefs.captouch_threshold as usize,
                        prefs.captouch_debounce_ticks as usize,
                        0,
                        0,
                    ),
                );
                let _ = xous::try_send_message(
                    hw_cmd_cid,
                    Message::new_scalar(
                        HwCmd::SetLedDim as usize,
                        usize::from(prefs.led_dim),
                        0,
                        0,
                        0,
                    ),
                );
            }

            #[cfg(feature = "signal-serial-tuning")]
            {
                let tuning_on = usize::from(config.allows(SignalLevel::Tuning));
                let _ = xous::try_send_message(
                    hw_cmd_cid,
                    Message::new_scalar(HwCmd::SetTuningStream as usize, tuning_on, 0, 0, 0),
                );
            }

            #[cfg(feature = "signal-serial-rx")]
            spawn_rx_thread(server_sid);
            #[cfg(not(feature = "signal-serial-rx"))]
            let _ = (server_sid, hw_cmd_cid);

            Self {
                usb,
                tt,
                config,
                #[cfg(feature = "signal-serial-rx")]
                hw_cmd_cid,
                #[cfg(feature = "signal-serial-rx")]
                up_checks: 0,
                #[cfg(feature = "signal-serial-rx")]
                up_confirms: 0,
                #[cfg(feature = "signal-serial-rx")]
                prefs,
                #[cfg(feature = "signal-serial-rx")]
                ab_state,
                #[cfg(feature = "signal-serial-rx")]
                prefs_persisted: true,
                #[cfg(feature = "signal-serial-rx")]
                ks,
            }
        }

        #[inline]
        fn uptime_ms(&self) -> u32 {
            self.tt.elapsed_ms() as u32
        }

        /// Emit an unsolicited event if its tier is compiled in and enabled at runtime.
        fn emit_unsolicited(&self, event: &SignalEvent) {
            if !self.config.allows(event.level()) {
                return;
            }
            self.send_frame(self.uptime_ms(), event);
        }

        /// Emit a direct reply to a host command (always sent regardless of push level).
        #[cfg(any(feature = "signal-serial-rx", feature = "signal-serial-tuning"))]
        fn emit_reply(&self, event: &SignalEvent) {
            self.send_frame(self.uptime_ms(), event);
        }

        /// Encode `event` using the single compile-time selected [`WireCodec`]
        /// (precedence: `PostcardCodec` > `KvCodec` > `JsonlCodec`) and send via
        /// non-blocking `usb.serial_send_nb`.
        fn send_frame(&self, uptime_ms: u32, event: &SignalEvent) {
            let mut buf = [0u8; ActiveCodec::MAX_FRAME_LEN];
            if let Ok(frame) = ActiveCodec::encode_event(uptime_ms, event, &mut buf) {
                let _ = self.usb.serial_send_nb(frame);
            }
        }

        pub fn on_boot_ready(&mut self) {
            self.emit_unsolicited(&SignalEvent::BootReady {
                mode: hardware::PRESENCE_MODE,
            });
        }

        pub fn on_up_prompt(&mut self) {
            #[cfg(feature = "signal-serial-rx")]
            {
                self.up_checks = self.up_checks.saturating_add(1);
            }
            self.emit_unsolicited(&SignalEvent::UpPrompt);
        }

        pub fn on_up_confirmed(&mut self) {
            #[cfg(feature = "signal-serial-rx")]
            {
                self.up_confirms = self.up_confirms.saturating_add(1);
            }
            self.emit_unsolicited(&SignalEvent::UpConfirmed);
        }

        pub fn on_up_declined(&mut self) {
            self.emit_unsolicited(&SignalEvent::UpDeclined);
        }

        pub fn on_up_cancelled(&mut self) {
            self.emit_unsolicited(&SignalEvent::UpCancelled);
        }

        pub fn on_wink(&mut self, active: bool) {
            self.emit_unsolicited(&SignalEvent::Wink { active });
        }

        /// Handle internal hardware-telemetry or RX-command scalar messages.
        /// Returns `true` if the message was consumed.
        pub fn handle_internal_msg(&mut self, msg: &xous::MessageEnvelope) -> bool {
            match msg.body.id() {
                OPCODE_HW_FAULT => {
                    if let Some(s) = msg.body.scalar_message() {
                        if let Some(code) = fault_from_usize(s.arg1) {
                            self.emit_unsolicited(&SignalEvent::Fault { code });
                        }
                    }
                    true
                }
                #[cfg(feature = "signal-serial-tuning")]
                OPCODE_CAP_CALIBRATED => {
                    if let Some(s) = msg.body.scalar_message() {
                        // Emit the one-shot boot calibration summary whenever
                        // status signalling is active, even though periodic
                        // idle `CapSample` streaming waits for `level tuning`.
                        if self.config.allows(SignalLevel::Status) {
                            self.send_frame(
                                self.uptime_ms(),
                                &SignalEvent::CapCalibrated {
                                    pin: s.arg1 as u8,
                                    baseline: s.arg2 as u32,
                                    threshold: s.arg3 as u32,
                                },
                            );
                        }
                    }
                    true
                }
                #[cfg(feature = "signal-serial-tuning")]
                OPCODE_CAP_SAMPLE => {
                    if let Some(s) = msg.body.scalar_message() {
                        let ev = decode_cap_sample_scalar(s.arg1, s.arg2, s.arg3, s.arg4);
                        self.emit_unsolicited(&ev);
                    }
                    true
                }
                #[cfg(feature = "signal-serial-tuning")]
                OPCODE_CAP_SAMPLE_FORCED => {
                    if let Some(s) = msg.body.scalar_message() {
                        let ev = decode_cap_sample_scalar(s.arg1, s.arg2, s.arg3, s.arg4);
                        self.emit_reply(&ev);
                    }
                    true
                }
                #[cfg(feature = "signal-serial-tuning")]
                OPCODE_CAP_UNAVAILABLE => {
                    self.emit_reply(&SignalEvent::Err {
                        code: CmdError::Unavailable,
                    });
                    true
                }
                #[cfg(feature = "signal-serial-rx")]
                OPCODE_RX_CMD => {
                    if let Some(s) = msg.body.scalar_message() {
                        self.handle_rx_cmd(s.arg1, s.arg2, s.arg3, s.arg4);
                    }
                    true
                }
                _ => false,
            }
        }

        #[cfg(feature = "signal-serial-rx")]
        fn handle_rx_cmd(&mut self, tag: usize, arg2: usize, arg3: usize, arg4: usize) {
            match tag {
                x if x == RxCmdTag::Ping as usize => {
                    let up = self.uptime_ms();
                    self.emit_reply(&SignalEvent::Pong { uptime_ms: up });
                }
                x if x == RxCmdTag::GetStatus as usize => {
                    let up = self.uptime_ms();
                    self.emit_reply(&SignalEvent::StatusSnapshot {
                        mode: hardware::PRESENCE_MODE,
                        level: self.config.level(),
                        max_level: MAX_LEVEL,
                        blink: self.config.blink(),
                        up_checks: self.up_checks,
                        up_confirms: self.up_confirms,
                        uptime_ms: up,
                    });
                }
                x if x == RxCmdTag::GetLevel as usize => {
                    self.emit_reply(&SignalEvent::LevelInfo {
                        level: self.config.level(),
                        max_level: MAX_LEVEL,
                    });
                }
                x if x == RxCmdTag::SetLevel as usize => {
                    let Some(requested) = SignalLevel::from_u8(arg2 as u8) else {
                        self.emit_reply(&SignalEvent::Err {
                            code: CmdError::InvalidArgs,
                        });
                        return;
                    };
                    match self.config.try_set_level(requested) {
                        Ok(effective) => {
                            #[cfg(feature = "signal-serial-tuning")]
                            {
                                let tuning_on = usize::from(self.config.allows(SignalLevel::Tuning));
                                let _ = xous::try_send_message(
                                    self.hw_cmd_cid,
                                    Message::new_scalar(
                                        HwCmd::SetTuningStream as usize,
                                        tuning_on,
                                        0,
                                        0,
                                        0,
                                    ),
                                );
                            }
                            self.emit_reply(&SignalEvent::LevelInfo {
                                level: effective,
                                max_level: MAX_LEVEL,
                            });
                        }
                        Err(code) => {
                            self.emit_reply(&SignalEvent::Err { code });
                        }
                    }
                }
                x if x == RxCmdTag::GetBlink as usize => {
                    self.emit_reply(&SignalEvent::BlinkInfo {
                        blink: self.config.blink(),
                    });
                }
                x if x == RxCmdTag::SetBlink as usize => {
                    let requested = BlinkConfig {
                        count: arg2 as u8,
                        on_ms: arg3 as u16,
                        off_ms: arg4 as u16,
                    };
                    let effective = self.config.set_blink(requested);
                    self.prefs.set_blink(effective);
                    self.prefs_persisted = false;
                    let _ = xous::try_send_message(
                        self.hw_cmd_cid,
                        Message::new_scalar(
                            HwCmd::SetBlinkConfig as usize,
                            effective.count as usize,
                            effective.on_ms as usize,
                            effective.off_ms as usize,
                            0,
                        ),
                    );
                    self.emit_reply(&SignalEvent::BlinkInfo { blink: effective });
                }
                x if x == RxCmdTag::SampleCap as usize => {
                    #[cfg(feature = "signal-serial-tuning")]
                    {
                        let _ = xous::try_send_message(
                            self.hw_cmd_cid,
                            Message::new_scalar(HwCmd::SampleCapNow as usize, 0, 0, 0, 0),
                        );
                    }
                    #[cfg(not(feature = "signal-serial-tuning"))]
                    {
                        self.emit_reply(&SignalEvent::Err {
                            code: CmdError::LevelNotCompiled,
                        });
                    }
                }
                x if x == RxCmdTag::Reboot as usize => {
                    #[cfg(feature = "signal-serial-reboot")]
                    {
                        self.emit_reply(&SignalEvent::Ack {
                            cmd: AckKind::Reboot,
                        });
                        let _ = self.tt.sleep_ms(50);
                        if let Ok(xns) = xous_names::XousNames::new() {
                            if let Ok(conn) = xns.request_connection("_Suspend/resume manager_") {
                                // xous_api_susres::api::Opcode::{RebootRequest = 7, RebootSocConfirm = 8}
                                let _ = xous::send_message(
                                    conn,
                                    Message::new_scalar(7, 0, 0, 0, 0),
                                );
                                let _ = xous::send_message(
                                    conn,
                                    Message::new_scalar(8, 0, 0, 0, 0),
                                );
                            }
                        }
                    }
                    #[cfg(not(feature = "signal-serial-reboot"))]
                    {
                        self.emit_reply(&SignalEvent::Err {
                            code: CmdError::RebootDisabled,
                        });
                    }
                }
                x if x == RxCmdTag::Wink as usize => {
                    let _ = xous::try_send_message(
                        self.hw_cmd_cid,
                        Message::new_scalar(HwCmd::TriggerWinkBurst as usize, 0, 0, 0, 0),
                    );
                    self.emit_reply(&SignalEvent::Ack { cmd: AckKind::Wink });
                }
                x if x == RxCmdTag::GetPrefs as usize => {
                    self.emit_prefs_snapshot();
                }
                x if x == RxCmdTag::SetPref as usize => {
                    let Some(key) = PrefKey::from_u8(arg2 as u8) else {
                        self.emit_reply(&SignalEvent::Err {
                            code: CmdError::InvalidArgs,
                        });
                        return;
                    };
                    if let Err(code) = self.prefs.apply_pref(key, arg3 as u32) {
                        self.emit_reply(&SignalEvent::Err { code });
                        return;
                    }
                    self.prefs_persisted = false;
                    self.push_live_pref(key);
                    self.emit_prefs_snapshot();
                }
                x if x == RxCmdTag::SavePrefs as usize => {
                    if self.persist_prefs() {
                        self.emit_prefs_snapshot();
                    } else {
                        self.emit_reply(&SignalEvent::Err {
                            code: CmdError::Unavailable,
                        });
                    }
                }
                x if x == RxCmdTag::ResetPrefs as usize => {
                    self.prefs = DevicePrefs::default();
                    self.push_all_live_prefs();
                    self.prefs_persisted = false;
                    let _ = self.persist_prefs();
                    self.emit_prefs_snapshot();
                }
                x if x == RxCmdTag::CmdErr as usize => {
                    let code = cmd_err_from_usize(arg2);
                    self.emit_reply(&SignalEvent::Err { code });
                }
                _ => {}
            }
        }

        #[cfg(feature = "signal-serial-rx")]
        fn emit_prefs_snapshot(&self) {
            self.emit_reply(&SignalEvent::PrefsSnapshot {
                prefs: self.prefs,
                persisted: self.prefs_persisted,
                seq: self.ab_state.seq,
            });
        }

        #[cfg(feature = "signal-serial-rx")]
        fn push_live_pref(&mut self, key: PrefKey) {
            match key {
                PrefKey::CaptouchThreshold | PrefKey::CaptouchDebounceTicks => {
                    let _ = xous::try_send_message(
                        self.hw_cmd_cid,
                        Message::new_scalar(
                            HwCmd::SetCaptouchConfig as usize,
                            self.prefs.captouch_threshold as usize,
                            self.prefs.captouch_debounce_ticks as usize,
                            0,
                            0,
                        ),
                    );
                }
                PrefKey::BlinkCount | PrefKey::BlinkOnMs | PrefKey::BlinkOffMs => {
                    let blink = self.config.set_blink(self.prefs.blink());
                    let _ = xous::try_send_message(
                        self.hw_cmd_cid,
                        Message::new_scalar(
                            HwCmd::SetBlinkConfig as usize,
                            blink.count as usize,
                            blink.on_ms as usize,
                            blink.off_ms as usize,
                            0,
                        ),
                    );
                }
                PrefKey::LedDim => {
                    let _ = xous::try_send_message(
                        self.hw_cmd_cid,
                        Message::new_scalar(
                            HwCmd::SetLedDim as usize,
                            usize::from(self.prefs.led_dim),
                            0,
                            0,
                            0,
                        ),
                    );
                }
                PrefKey::BootSignalLevel => {}
            }
        }

        #[cfg(feature = "signal-serial-rx")]
        fn push_all_live_prefs(&mut self) {
            self.push_live_pref(PrefKey::CaptouchThreshold);
            self.push_live_pref(PrefKey::BlinkCount);
            self.push_live_pref(PrefKey::LedDim);
        }

        #[cfg(feature = "signal-serial-rx")]
        fn persist_prefs(&mut self) -> bool {
            let Some(ref ks) = self.ks else {
                return false;
            };
            let (slot, next_seq) = next_write_slot(self.ab_state);
            let record = encode_prefs_record(&self.prefs, next_seq);
            match ks.write_app_key(slot, &record) {
                Ok(()) => {
                    self.ab_state.record_write(slot, next_seq);
                    self.prefs_persisted = true;
                    true
                }
                Err(err) => {
                    log::error!(
                        "dabaoski-presence-svc: failed to persist prefs to slot {slot}: {err:?}"
                    );
                    false
                }
            }
        }
    }

    pub fn post_hw_fault(server_cid: CID, code: FaultCode) {
        let _ = xous::try_send_message(
            server_cid,
            Message::new_scalar(OPCODE_HW_FAULT, code as usize, 0, 0, 0),
        );
    }

    #[cfg(feature = "signal-serial-tuning")]
    pub fn post_cap_calibrated(server_cid: CID, pin: u8, baseline: u32, threshold: u32) {
        let _ = xous::try_send_message(
            server_cid,
            Message::new_scalar(
                OPCODE_CAP_CALIBRATED,
                pin as usize,
                baseline as usize,
                threshold as usize,
                0,
            ),
        );
    }

    #[cfg(feature = "signal-serial-tuning")]
    pub fn post_cap_sample(
        server_cid: CID,
        forced: bool,
        pin: u8,
        raw: u32,
        baseline: u32,
        threshold: u32,
        touched: bool,
    ) {
        let opcode = if forced {
            OPCODE_CAP_SAMPLE_FORCED
        } else {
            OPCODE_CAP_SAMPLE
        };
        let packed = ((pin as usize) << 1) | usize::from(touched);
        let _ = xous::try_send_message(
            server_cid,
            Message::new_scalar(
                opcode,
                packed,
                raw as usize,
                baseline as usize,
                threshold as usize,
            ),
        );
    }

    #[cfg(feature = "signal-serial-tuning")]
    pub fn post_cap_unavailable(server_cid: CID) {
        let _ = xous::try_send_message(
            server_cid,
            Message::new_scalar(OPCODE_CAP_UNAVAILABLE, 0, 0, 0, 0),
        );
    }

    #[cfg(feature = "signal-serial-tuning")]
    fn decode_cap_sample_scalar(
        arg1: usize,
        arg2: usize,
        arg3: usize,
        arg4: usize,
    ) -> SignalEvent {
        let pin = (arg1 >> 1) as u8;
        let touched = (arg1 & 1) != 0;
        let raw = arg2 as u32;
        let baseline = arg3 as u32;
        let threshold = arg4 as u32;
        let delta = raw.saturating_sub(baseline);
        SignalEvent::CapSample {
            pin,
            raw,
            baseline,
            delta,
            threshold,
            touched,
        }
    }

    fn fault_from_usize(v: usize) -> Option<FaultCode> {
        match v {
            0 => Some(FaultCode::CaptouchInitFailed),
            1 => Some(FaultCode::Ws2812InitFailed),
            2 => Some(FaultCode::TrngFault),
            3 => Some(FaultCode::StorageError),
            _ => None,
        }
    }

    #[cfg(feature = "signal-serial-rx")]
    fn cmd_err_from_usize(v: usize) -> CmdError {
        match v {
            0 => CmdError::UnknownCmd,
            1 => CmdError::InvalidArgs,
            2 => CmdError::LevelNotCompiled,
            3 => CmdError::RebootDisabled,
            4 => CmdError::DecodeError,
            5 => CmdError::Unavailable,
            _ => CmdError::UnknownCmd,
        }
    }

    #[cfg(feature = "signal-serial-rx")]
    struct RxContext {
        server_sid: SID,
    }

    #[cfg(feature = "signal-serial-rx")]
    fn spawn_rx_thread(server_sid: SID) {
        let ctx_ptr = Box::into_raw(Box::new(RxContext { server_sid })) as usize;
        let _ = xous::create_thread_1(serial_rx_thread, ctx_ptr)
            .expect("failed to spawn serial RX thread");
    }

    #[cfg(feature = "signal-serial-rx")]
    fn forward_host_cmd(server_cid: CID, cmd: HostCmd) {
        let msg = match cmd {
            HostCmd::Ping => Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::Ping as usize, 0, 0, 0),
            HostCmd::GetStatus => {
                Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::GetStatus as usize, 0, 0, 0)
            }
            HostCmd::GetLevel => {
                Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::GetLevel as usize, 0, 0, 0)
            }
            HostCmd::SetLevel(lvl) => Message::new_scalar(
                OPCODE_RX_CMD,
                RxCmdTag::SetLevel as usize,
                lvl as usize,
                0,
                0,
            ),
            HostCmd::GetBlink => {
                Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::GetBlink as usize, 0, 0, 0)
            }
            HostCmd::SetBlink(cfg) => Message::new_scalar(
                OPCODE_RX_CMD,
                RxCmdTag::SetBlink as usize,
                cfg.count as usize,
                cfg.on_ms as usize,
                cfg.off_ms as usize,
            ),
            HostCmd::SampleCap => {
                Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::SampleCap as usize, 0, 0, 0)
            }
            HostCmd::Reboot => {
                Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::Reboot as usize, 0, 0, 0)
            }
            HostCmd::Wink => {
                Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::Wink as usize, 0, 0, 0)
            }
            HostCmd::GetPrefs => {
                Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::GetPrefs as usize, 0, 0, 0)
            }
            HostCmd::SetPref { key, value } => Message::new_scalar(
                OPCODE_RX_CMD,
                RxCmdTag::SetPref as usize,
                key as usize,
                value as usize,
                0,
            ),
            HostCmd::SavePrefs => {
                Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::SavePrefs as usize, 0, 0, 0)
            }
            HostCmd::ResetPrefs => {
                Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::ResetPrefs as usize, 0, 0, 0)
            }
        };
        let _ = xous::try_send_message(server_cid, msg);
    }

    #[cfg(feature = "signal-serial-rx")]
    fn forward_cmd_err(server_cid: CID, err: CmdError) {
        let _ = xous::try_send_message(
            server_cid,
            Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::CmdErr as usize, err as usize, 0, 0),
        );
    }

    #[cfg(feature = "signal-serial-rx")]
    fn serial_rx_thread(ctx_ptr: usize) {
        // SAFETY: `ctx_ptr` was allocated once by `Box::into_raw` in `spawn_rx_thread`.
        let RxContext { server_sid } = *unsafe { Box::from_raw(ctx_ptr as *mut RxContext) };
        let server_cid =
            xous::connect(server_sid).expect("failed to connect serial RX thread to server SID");
        let usb = UsbHid::new();

        // Read raw bytes via `serial_wait_binary()` and frame with the shared
        // `FrameAccumulator` for ALL codecs (text and binary):
        // - Avoids `usb-bao1x`'s `from_utf8_lossy` ASCII hook (which corrupts
        //   binary Postcard bytes >= 0x80 and concatenates multi-line bursts).
        // - Silently ignores empty delimiters / whitespace-only lines / `0x00`
        //   COBS resync frames (`Ok(None)`) without emitting spurious errors.
        let mut acc = FrameAccumulator::<{ ActiveCodec::MAX_FRAME_LEN }>::for_codec::<ActiveCodec>();
        loop {
            let chunk = usb.serial_wait_binary();
            acc.push_bytes(&chunk, |frame| match ActiveCodec::decode_cmd(frame) {
                Ok(Some((_seq, cmd))) => forward_host_cmd(server_cid, cmd),
                Ok(None) => {}
                Err(err) => forward_cmd_err(server_cid, err.to_cmd_error()),
            });
        }
    }
}
