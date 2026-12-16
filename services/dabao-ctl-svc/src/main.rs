//! `dabao-ctl-svc` — Reusable Baochip Dabao USB CDC-ACM Telemetry, Tuning & Control Bus.
//!
//! Sole owner of `usb-bao1x` CDC-ACM serial TX/RX and optional dev-only software
//! reboot (`_Suspend/resume manager_`). Isolates all untrusted host serial byte
//! parsing (`FrameAccumulator` + `WireCodec`) completely outside physical
//! user-presence (`dabaoski-presence-svc`) and CTAP2 (`dabaoski-ctap-svc`).

#[cfg(feature = "serial-rx")]
use dabaoski_signal::wire::FrameAccumulator;
use dabaoski_signal::wire::WireCodec;
#[cfg(feature = "serial-rx")]
use dabaoski_signal::{AckKind, BlinkConfig, HostCmd, MAX_LEVEL, PrefKey};
#[cfg(any(feature = "serial-rx", feature = "level-tuning"))]
use dabaoski_signal::{CmdError, SignalLevel};
#[cfg(feature = "board-dabao")]
use dabaoski_signal::{PREFS_RECORD_LEN, PREFS_SLOT_A, PREFS_SLOT_B, load_ab_prefs};
#[cfg(all(feature = "board-dabao", feature = "serial-rx"))]
use dabaoski_signal::{encode_prefs_record, next_write_slot};
use dabaoski_signal::{
    DevicePrefs, FaultCode, PrefsAbState, PresenceMode, RuntimeSignalConfig, SignalEvent,
};
use dabao_platform_ipc::TuningCmd;
use dabao_platform_ipc::ctl::{
    CtlCallbackOpcode, CtlOpcode, CtlTelemetryCounters, FaultKind, PresenceModeCode,
    SERVER_NAME_DABAO_CTL, UpEventKind, decode_cap_sample_args,
};
use dabao_platform_ipc::unpack_sid_words;
use usb_bao1x::UsbHid;
use xous::{CID, Message, SID};

#[cfg(feature = "wire-postcard")]
type ActiveCodec = dabaoski_signal::wire::PostcardCodec;
#[cfg(all(feature = "wire-kv", not(feature = "wire-postcard")))]
type ActiveCodec = dabaoski_signal::wire::KvCodec;
#[cfg(not(any(feature = "wire-postcard", feature = "wire-kv")))]
type ActiveCodec = dabaoski_signal::wire::JsonlCodec;

/// Internal scalar opcode posted from the serial RX reader thread to this
/// service's own server SID (never touches any peer service's privileged SID).
#[cfg(feature = "serial-rx")]
const OPCODE_RX_CMD: usize = 0x8010;

#[cfg(feature = "serial-rx")]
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

fn to_presence_mode(code: PresenceModeCode) -> PresenceMode {
    match code {
        PresenceModeCode::Bare => PresenceMode::Bare,
        PresenceModeCode::Bio => PresenceMode::Bio,
        PresenceModeCode::Gpio => PresenceMode::Gpio,
        PresenceModeCode::DevAuto => PresenceMode::DevAuto,
        PresenceModeCode::Pending => PresenceMode::Pending,
    }
}

fn to_fault_code(kind: FaultKind) -> FaultCode {
    match kind {
        FaultKind::CaptouchInitFailed => FaultCode::CaptouchInitFailed,
        FaultKind::Ws2812InitFailed => FaultCode::Ws2812InitFailed,
        FaultKind::TrngFault => FaultCode::TrngFault,
        FaultKind::StorageError => FaultCode::StorageError,
    }
}

#[cfg(feature = "serial-rx")]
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

struct CtlBusServer {
    usb: UsbHid,
    tt: ticktimer::Ticktimer,
    config: RuntimeSignalConfig,
    counters: CtlTelemetryCounters,
    prefs: DevicePrefs,
    #[allow(dead_code)]
    ab_state: PrefsAbState,
    #[allow(dead_code)]
    prefs_persisted: bool,
    #[cfg(feature = "board-dabao")]
    #[allow(dead_code)]
    ks: keystore::Keystore,
    presence_listener_cid: Option<CID>,
    indicator_listener_cid: Option<CID>,
}

impl CtlBusServer {
    fn new(xns: &xous_names::XousNames) -> Self {
        #[cfg(feature = "board-dabao")]
        let (ks, prefs, ab_state) = {
            let ks = keystore::Keystore::new(xns);
            let slot_a = ks
                .read_app_key(PREFS_SLOT_A)
                .unwrap_or([0xFF; PREFS_RECORD_LEN]);
            let slot_b = ks
                .read_app_key(PREFS_SLOT_B)
                .unwrap_or([0xFF; PREFS_RECORD_LEN]);
            let (prefs, ab_state) = load_ab_prefs(&slot_a, &slot_b);
            (ks, prefs, ab_state)
        };
        #[cfg(not(feature = "board-dabao"))]
        let (prefs, ab_state) = {
            let _ = xns;
            (DevicePrefs::default(), PrefsAbState::UNINITIALIZED)
        };

        let mut config = RuntimeSignalConfig::with_level(prefs.boot_signal_level);
        config.set_blink(prefs.blink());
        log::info!(
            "dabao-ctl-svc: prefs loaded (cap_thr={} cap_deb={} boot_level={} seq={})",
            prefs.captouch_threshold,
            prefs.captouch_debounce_ticks,
            prefs.boot_signal_level.as_str(),
            ab_state.seq
        );

        Self {
            usb: UsbHid::new(),
            tt: ticktimer::Ticktimer::new().expect("failed to connect to ticktimer"),
            config,
            counters: CtlTelemetryCounters::new(),
            prefs,
            ab_state,
            prefs_persisted: true,
            #[cfg(feature = "board-dabao")]
            ks,
            presence_listener_cid: None,
            indicator_listener_cid: None,
        }
    }

    #[inline]
    fn uptime_ms(&self) -> u32 {
        self.tt.elapsed_ms() as u32
    }

    fn send_frame(&self, uptime_ms: u32, event: &SignalEvent) {
        let mut buf = [0u8; ActiveCodec::MAX_FRAME_LEN];
        if let Ok(frame) = ActiveCodec::encode_event(uptime_ms, event, &mut buf) {
            let _ = self.usb.serial_send_nb(frame);
        }
    }

    fn emit_unsolicited(&self, event: &SignalEvent) {
        if !self.config.allows(event.level()) {
            return;
        }
        self.send_frame(self.uptime_ms(), event);
    }

    #[cfg(any(feature = "serial-rx", feature = "level-tuning"))]
    fn emit_reply(&self, event: &SignalEvent) {
        self.send_frame(self.uptime_ms(), event);
    }

    fn push_callback(
        slot: &mut Option<CID>,
        op: CtlCallbackOpcode,
        a1: usize,
        a2: usize,
        a3: usize,
    ) -> bool {
        let Some(cid) = *slot else {
            return false;
        };
        match xous::try_send_message(cid, Message::new_scalar(op as usize, a1, a2, a3, 0)) {
            Ok(_) => true,
            Err(xous::Error::ServerNotFound | xous::Error::ProcessTerminated) => {
                if let Some(old) = slot.take() {
                    // SAFETY: `old` is exclusively owned by this server loop.
                    unsafe {
                        let _ = xous::disconnect(old);
                    }
                }
                false
            }
            Err(_) => false,
        }
    }

    fn install_listener(slot: &mut Option<CID>, args: [usize; 4]) -> bool {
        let sid = SID::from_array(unpack_sid_words(args));
        let Ok(cid) = xous::connect(sid) else {
            return false;
        };
        if let Some(old) = slot.replace(cid) {
            // SAFETY: `old` is exclusively owned by this server loop.
            unsafe {
                let _ = xous::disconnect(old);
            }
        }
        true
    }

    fn handle_bus_opcode(&mut self, op: CtlOpcode, a1: usize, a2: usize, a3: usize, a4: usize) {
        match op {
            CtlOpcode::RegisterPresenceListener => {
                if Self::install_listener(&mut self.presence_listener_cid, [a1, a2, a3, a4]) {
                    log::info!("dabao-ctl-svc: registered presence tuning listener SID");
                    self.push_captouch_config();
                    #[cfg(feature = "level-tuning")]
                    {
                        let tuning_on = self.config.allows(SignalLevel::Tuning);
                        let (op, t1, t2) = TuningCmd::SetTuningStream(tuning_on).to_scalar_parts();
                        let _ = Self::push_callback(
                            &mut self.presence_listener_cid,
                            op,
                            t1,
                            t2,
                            0,
                        );
                    }
                }
            }
            CtlOpcode::RegisterIndicatorListener => {
                if Self::install_listener(&mut self.indicator_listener_cid, [a1, a2, a3, a4]) {
                    log::info!("dabao-ctl-svc: registered indicator callback listener SID");
                    let blink = self.config.blink();
                    let _ = Self::push_callback(
                        &mut self.indicator_listener_cid,
                        CtlCallbackOpcode::SetBlinkConfig,
                        blink.count as usize,
                        blink.on_ms as usize,
                        blink.off_ms as usize,
                    );
                }
            }
            CtlOpcode::EmitBootReady => {
                if let Ok(mode) = PresenceModeCode::try_from(a1) {
                    self.counters.record_boot_ready(mode);
                    self.emit_unsolicited(&SignalEvent::BootReady {
                        mode: to_presence_mode(mode),
                    });
                }
            }
            CtlOpcode::EmitUpEvent => {
                if let Ok(kind) = UpEventKind::try_from(a1) {
                    self.counters.record_up_event(kind);
                    let ev = match kind {
                        UpEventKind::Prompt => SignalEvent::UpPrompt,
                        UpEventKind::Confirmed => SignalEvent::UpConfirmed,
                        UpEventKind::Declined => SignalEvent::UpDeclined,
                        UpEventKind::Cancelled => SignalEvent::UpCancelled,
                    };
                    self.emit_unsolicited(&ev);
                }
            }
            CtlOpcode::EmitWink => {
                self.emit_unsolicited(&SignalEvent::Wink { active: a1 != 0 });
            }
            CtlOpcode::EmitFault => {
                if let Ok(kind) = FaultKind::try_from(a1) {
                    self.counters.record_fault();
                    self.emit_unsolicited(&SignalEvent::Fault {
                        code: to_fault_code(kind),
                    });
                }
            }
            CtlOpcode::EmitCapCalibrated => {
                #[cfg(feature = "level-tuning")]
                {
                    if self.config.allows(SignalLevel::Status) {
                        self.send_frame(
                            self.uptime_ms(),
                            &SignalEvent::CapCalibrated {
                                pin: a1 as u8,
                                baseline: a2 as u32,
                                threshold: a3 as u32,
                            },
                        );
                    }
                }
            }
            CtlOpcode::EmitCapSample => {
                #[cfg(feature = "level-tuning")]
                {
                    let s = decode_cap_sample_args(a1, a2, a3, a4);
                    self.emit_unsolicited(&SignalEvent::CapSample {
                        pin: s.pin,
                        raw: s.raw,
                        baseline: s.baseline,
                        delta: s.delta,
                        threshold: s.threshold,
                        touched: s.touched,
                    });
                }
            }
            CtlOpcode::EmitCapSampleForced => {
                #[cfg(feature = "level-tuning")]
                {
                    let s = decode_cap_sample_args(a1, a2, a3, a4);
                    self.emit_reply(&SignalEvent::CapSample {
                        pin: s.pin,
                        raw: s.raw,
                        baseline: s.baseline,
                        delta: s.delta,
                        threshold: s.threshold,
                        touched: s.touched,
                    });
                }
            }
            CtlOpcode::EmitCapUnavailable => {
                #[cfg(any(feature = "serial-rx", feature = "level-tuning"))]
                self.emit_reply(&SignalEvent::Err {
                    code: CmdError::Unavailable,
                });
            }
            CtlOpcode::EmitCtapKeepalive => {
                self.counters.record_keepalive();
                log::debug!(
                    "dabao-ctl-svc: keepalive cid=0x{:08x} status=0x{:02x} #{}",
                    a1 as u32,
                    a2 as u8,
                    a3 as u32
                );
            }
            CtlOpcode::EmitCtapOp => {
                self.counters.record_ctap_op();
                log::debug!(
                    "dabao-ctl-svc: ctap op={} status={} ({}, {})",
                    a1,
                    a2,
                    a3,
                    a4
                );
            }
            CtlOpcode::EmitCustomScalar => {
                self.counters.record_custom();
                log::debug!(
                    "dabao-ctl-svc: custom src={} kind={} ({}, {})",
                    a1,
                    a2,
                    a3,
                    a4
                );
            }
        }
    }

    #[cfg(feature = "serial-rx")]
    fn handle_rx_cmd(&mut self, tag: usize, a2: usize, a3: usize, a4: usize) {
        match tag {
            x if x == RxCmdTag::Ping as usize => {
                let up = self.uptime_ms();
                self.emit_reply(&SignalEvent::Pong { uptime_ms: up });
            }
            x if x == RxCmdTag::GetStatus as usize => {
                let up = self.uptime_ms();
                self.emit_reply(&SignalEvent::StatusSnapshot {
                    mode: to_presence_mode(self.counters.mode),
                    level: self.config.level(),
                    max_level: MAX_LEVEL,
                    blink: self.config.blink(),
                    up_checks: self.counters.up_checks,
                    up_confirms: self.counters.up_confirms,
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
                let Some(requested) = SignalLevel::from_u8(a2 as u8) else {
                    self.emit_reply(&SignalEvent::Err {
                        code: CmdError::InvalidArgs,
                    });
                    return;
                };
                match self.config.try_set_level(requested) {
                    Ok(effective) => {
                        #[cfg(feature = "level-tuning")]
                        {
                            let tuning_on = usize::from(self.config.allows(SignalLevel::Tuning));
                            let _ = Self::push_callback(
                                &mut self.presence_listener_cid,
                                CtlCallbackOpcode::SetTuningStream,
                                tuning_on,
                                0,
                                0,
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
                    count: a2 as u8,
                    on_ms: a3 as u16,
                    off_ms: a4 as u16,
                };
                let effective = self.config.set_blink(requested);
                self.prefs.set_blink(effective);
                self.prefs_persisted = false;
                let _ = Self::push_callback(
                    &mut self.indicator_listener_cid,
                    CtlCallbackOpcode::SetBlinkConfig,
                    effective.count as usize,
                    effective.on_ms as usize,
                    effective.off_ms as usize,
                );
                self.emit_reply(&SignalEvent::BlinkInfo { blink: effective });
            }
            x if x == RxCmdTag::SampleCap as usize => {
                #[cfg(feature = "level-tuning")]
                {
                    if !Self::push_callback(
                        &mut self.presence_listener_cid,
                        CtlCallbackOpcode::SampleCapNow,
                        0,
                        0,
                        0,
                    ) {
                        self.emit_reply(&SignalEvent::Err {
                            code: CmdError::Unavailable,
                        });
                    }
                }
                #[cfg(not(feature = "level-tuning"))]
                {
                    self.emit_reply(&SignalEvent::Err {
                        code: CmdError::LevelNotCompiled,
                    });
                }
            }
            x if x == RxCmdTag::Reboot as usize => {
                #[cfg(feature = "serial-reboot")]
                {
                    self.emit_reply(&SignalEvent::Ack {
                        cmd: AckKind::Reboot,
                    });
                    let _ = self.tt.sleep_ms(50);
                    if let Ok(xns) = xous_names::XousNames::new() {
                        if let Ok(conn) = xns.request_connection("_Suspend/resume manager_") {
                            // xous_api_susres::api::Opcode::{RebootRequest = 7, RebootSocConfirm = 8}
                            let _ = xous::send_message(conn, Message::new_scalar(7, 0, 0, 0, 0));
                            let _ = xous::send_message(conn, Message::new_scalar(8, 0, 0, 0, 0));
                        }
                    }
                }
                #[cfg(not(feature = "serial-reboot"))]
                {
                    self.emit_reply(&SignalEvent::Err {
                        code: CmdError::RebootDisabled,
                    });
                }
            }
            x if x == RxCmdTag::Wink as usize => {
                let _ = Self::push_callback(
                    &mut self.indicator_listener_cid,
                    CtlCallbackOpcode::TriggerWinkBurst,
                    0,
                    0,
                    0,
                );
                self.emit_reply(&SignalEvent::Ack { cmd: AckKind::Wink });
            }
            x if x == RxCmdTag::GetPrefs as usize => {
                self.emit_prefs_snapshot();
            }
            x if x == RxCmdTag::SetPref as usize => {
                let Some(key) = PrefKey::from_u8(a2 as u8) else {
                    self.emit_reply(&SignalEvent::Err {
                        code: CmdError::InvalidArgs,
                    });
                    return;
                };
                if let Err(code) = self.prefs.apply_pref(key, a3 as u32) {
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
                let code = cmd_err_from_usize(a2);
                self.emit_reply(&SignalEvent::Err { code });
            }
            _ => {}
        }
    }

    fn push_captouch_config(&mut self) {
        let (op, a1, a2) = TuningCmd::SetCaptouchConfig {
            threshold: self.prefs.captouch_threshold,
            debounce_ticks: self.prefs.captouch_debounce_ticks,
        }
        .to_scalar_parts();
        let _ = Self::push_callback(&mut self.presence_listener_cid, op, a1, a2, 0);
    }

    #[cfg(feature = "serial-rx")]
    fn emit_prefs_snapshot(&self) {
        self.emit_reply(&SignalEvent::PrefsSnapshot {
            prefs: self.prefs,
            persisted: self.prefs_persisted,
            seq: self.ab_state.seq,
        });
    }

    #[cfg(feature = "serial-rx")]
    fn push_live_pref(&mut self, key: PrefKey) {
        match key {
            PrefKey::CaptouchThreshold | PrefKey::CaptouchDebounceTicks => {
                self.push_captouch_config();
            }
            PrefKey::BlinkCount | PrefKey::BlinkOnMs | PrefKey::BlinkOffMs => {
                let blink = self.config.set_blink(self.prefs.blink());
                let _ = Self::push_callback(
                    &mut self.indicator_listener_cid,
                    CtlCallbackOpcode::SetBlinkConfig,
                    blink.count as usize,
                    blink.on_ms as usize,
                    blink.off_ms as usize,
                );
            }
            PrefKey::BootSignalLevel | PrefKey::LedDim => {}
        }
    }

    #[cfg(feature = "serial-rx")]
    fn push_all_live_prefs(&mut self) {
        self.push_captouch_config();
        let blink = self.config.set_blink(self.prefs.blink());
        let _ = Self::push_callback(
            &mut self.indicator_listener_cid,
            CtlCallbackOpcode::SetBlinkConfig,
            blink.count as usize,
            blink.on_ms as usize,
            blink.off_ms as usize,
        );
    }

    #[cfg(feature = "serial-rx")]
    fn persist_prefs(&mut self) -> bool {
        #[cfg(feature = "board-dabao")]
        {
            let (slot, next_seq) = next_write_slot(self.ab_state);
            let record = encode_prefs_record(&self.prefs, next_seq);
            match self.ks.write_app_key(slot, &record) {
                Ok(()) => {
                    self.ab_state.record_write(slot, next_seq);
                    self.prefs_persisted = true;
                    true
                }
                Err(err) => {
                    log::error!(
                        "dabao-ctl-svc: failed to persist prefs to slot {slot}: {err:?}"
                    );
                    false
                }
            }
        }
        #[cfg(not(feature = "board-dabao"))]
        {
            false
        }
    }
}

#[cfg(feature = "serial-rx")]
struct RxContext {
    server_sid: SID,
}

#[cfg(feature = "serial-rx")]
fn spawn_rx_thread(server_sid: SID) {
    let ctx_ptr = Box::into_raw(Box::new(RxContext { server_sid })) as usize;
    let _ = xous::create_thread_1(serial_rx_thread, ctx_ptr)
        .expect("failed to spawn dabao-ctl-svc serial RX thread");
}

#[cfg(feature = "serial-rx")]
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
        HostCmd::Reboot => Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::Reboot as usize, 0, 0, 0),
        HostCmd::Wink => Message::new_scalar(OPCODE_RX_CMD, RxCmdTag::Wink as usize, 0, 0, 0),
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

#[cfg(feature = "serial-rx")]
fn serial_rx_thread(ctx_ptr: usize) {
    // SAFETY: `ctx_ptr` was allocated once by `Box::into_raw` in `spawn_rx_thread`.
    let RxContext { server_sid } = *unsafe { Box::from_raw(ctx_ptr as *mut RxContext) };
    let server_cid =
        xous::connect(server_sid).expect("failed to connect serial RX thread to dabao-ctl-svc");
    let usb = UsbHid::new();

    let mut acc = FrameAccumulator::<{ ActiveCodec::MAX_FRAME_LEN }>::for_codec::<ActiveCodec>();
    loop {
        let chunk = usb.serial_wait_binary();
        acc.push_bytes(&chunk, |frame| match ActiveCodec::decode_cmd(frame) {
            Ok(Some((_seq, cmd))) => forward_host_cmd(server_cid, cmd),
            Ok(None) => {}
            Err(err) => {
                let _ = xous::try_send_message(
                    server_cid,
                    Message::new_scalar(
                        OPCODE_RX_CMD,
                        RxCmdTag::CmdErr as usize,
                        err.to_cmd_error() as usize,
                        0,
                        0,
                    ),
                );
            }
        });
    }
}

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!(
        "dabao-ctl-svc starting (PID {}, codec={})",
        xous::process::id(),
        ActiveCodec::NAME
    );

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");
    // Open telemetry bus: multiple peer services push non-blocking scalar events.
    let sid = xns
        .register_name(SERVER_NAME_DABAO_CTL, None)
        .expect("failed to register dabao-ctl-svc");

    let mut bus = CtlBusServer::new(&xns);
    #[cfg(feature = "serial-rx")]
    spawn_rx_thread(sid);

    loop {
        let msg = xous::receive_message(sid).expect("dabao-ctl-svc receive_message failed");
        if let Some(s) = msg.body.scalar_message() {
            #[cfg(feature = "serial-rx")]
            if msg.body.id() == OPCODE_RX_CMD {
                bus.handle_rx_cmd(s.arg1, s.arg2, s.arg3, s.arg4);
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, 0).ok();
                }
                continue;
            }

            if let Ok(op) = CtlOpcode::try_from(msg.body.id()) {
                bus.handle_bus_opcode(op, s.arg1, s.arg2, s.arg3, s.arg4);
            } else {
                log::warn!("dabao-ctl-svc: unknown opcode {}", msg.body.id());
            }
        }
        if msg.body.is_blocking() {
            xous::return_scalar(msg.sender, 0).ok();
        }
    }
}
