//! `dabaoski-presence-svc` — Xous server owning Dabao button/captouch & wink LED.
//!
//! Architecture:
//! - Main IPC thread owns [`PresenceStateMachine`] and handles `PresenceOpcode`
//!   requests from `dabaoski-ctap-svc` (`max_conns = Some(1)`), pushing non-blocking
//!   scalar [`PresenceEvent`] notifications to the client's registered callback
//!   server `SID`.
//! - A lightweight hardware monitor thread owns the active Dabao hardware
//!   backend (`BarePresenceHardware`, `BioPresenceHardware`,
//!   `GpioPresenceHardware`, `AutoAcceptHardware`, or `PendingHardware`),
//!   sleeps blocked on its private command `SID` while idle, ticks at 20 ms
//!   (`ticktimer`) only when a check, wink, or LED feedback flash is active,
//!   and posts `PRESENCE_EVENT_OPCODE` back to the server `SID` when physical
//!   user presence resolves.

mod delegated;
mod hardware;
mod scroll_lock;
mod signal;

use dabaoski_presence::api::{
    PRESENCE_EVENT_OPCODE, PresenceEvent, PresenceOpcode, SERVER_NAME_DABAOSKI_PRESENCE,
    decode_sid_words,
};
use dabaoski_presence::{PresenceHardware, PresenceOutcome, PresenceStateMachine};
use xous::{CID, Message, SID};

/// Periodic hardware debounce & LED animation tick interval (50 Hz).
pub(crate) const MONITOR_TICK_MS: usize = 20;

/// Duration of a serial-triggered `wink` burst on physical LEDs:
/// 10 cycles × (60 ticks on + 38 ticks off) = 980 × 20 ms = 19.6 s
/// (matching `DEFAULT_WINK`: 10 × (1200 ms on / 750 ms off) ≈ 19.5 s quantized to 20 ms ticks).
#[cfg(feature = "signal-serial-rx")]
const SERIAL_WINK_BURST_TICKS: u16 = 980;

/// Active-check captouch tuning sample cadence (5 × 20 ms = 100 ms).
#[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
const ACTIVE_CAP_SAMPLE_TICKS: u8 = 5;

/// Idle captouch tuning slice (50 ms) and sample cadence (5 × 50 ms = 250 ms).
#[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
const IDLE_TUNING_SLICE_MS: usize = 50;
#[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
const IDLE_TUNING_SLICES_PER_SAMPLE: u8 = 5;

/// Runtime-configurable blink pattern owned by the hardware monitor thread
/// (updated via [`HwCmd::SetBlinkConfig`] from USB serial control commands and
/// directly readable by physical or HID-LED blinkers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) struct MonitorBlinkConfig {
    pub count: u8,
    pub on_ms: u16,
    pub off_ms: u16,
}

impl MonitorBlinkConfig {
    pub const DEFAULT_UP_PROMPT: Self = Self {
        count: 0,
        on_ms: 200,
        off_ms: 300,
    };
}

/// Internal scalar opcodes from the server loop to the hardware monitor thread.
#[derive(Clone, Copy)]
#[repr(usize)]
pub(crate) enum HwCmd {
    SetCheckActive = 1,
    SetWink = 2,
    OnOutcome = 3,
    SetBlinkConfig = 4,
    #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
    SetTuningStream = 5,
    #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
    SampleCapNow = 6,
    #[cfg(feature = "signal-serial-rx")]
    TriggerWinkBurst = 7,
    #[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
    SetCaptouchConfig = 8,
    #[cfg(feature = "signal-serial-rx")]
    SetLedDim = 9,
}

impl HwCmd {
    fn from_usize(raw: usize) -> Option<Self> {
        match raw {
            1 => Some(Self::SetCheckActive),
            2 => Some(Self::SetWink),
            3 => Some(Self::OnOutcome),
            4 => Some(Self::SetBlinkConfig),
            #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
            5 => Some(Self::SetTuningStream),
            #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
            6 => Some(Self::SampleCapNow),
            #[cfg(feature = "signal-serial-rx")]
            7 => Some(Self::TriggerWinkBurst),
            #[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
            8 => Some(Self::SetCaptouchConfig),
            #[cfg(feature = "signal-serial-rx")]
            9 => Some(Self::SetLedDim),
            _ => None,
        }
    }
}

/// Non-blocking proxy implementing [`PresenceHardware`] on the main IPC thread
/// by forwarding state transitions to the dedicated hardware monitor thread.
struct MonitorProxy {
    cmd_cid: CID,
}

impl MonitorProxy {
    const fn new(cmd_cid: CID) -> Self {
        Self { cmd_cid }
    }

    fn send_cmd(&self, cmd: HwCmd, arg1: usize) {
        let msg = Message::new_scalar(cmd as usize, arg1, 0, 0, 0);
        if let Err(err) = xous::try_send_message(self.cmd_cid, msg) {
            log::warn!(
                "dabaoski-presence-svc: failed to deliver hw command {}: {err:?}",
                cmd as usize
            );
        }
    }
}

impl PresenceHardware for MonitorProxy {
    fn set_check_active(&mut self, active: bool) {
        self.send_cmd(HwCmd::SetCheckActive, usize::from(active));
    }

    fn poll_input(&mut self) -> PresenceOutcome {
        // Hardware events arrive asynchronously via `PRESENCE_EVENT_OPCODE` and
        // latch in `PresenceStateMachine`.
        PresenceOutcome::Pending
    }

    fn set_wink_led(&mut self, active: bool) {
        self.send_cmd(HwCmd::SetWink, usize::from(active));
    }

    fn on_outcome(&mut self, outcome: PresenceOutcome) {
        self.send_cmd(HwCmd::OnOutcome, outcome as usize);
    }
}

struct MonitorState {
    #[allow(dead_code)]
    blink_config: MonitorBlinkConfig,
    #[cfg(feature = "signal-serial-rx")]
    external_wink_active: bool,
    #[cfg(feature = "signal-serial-rx")]
    wink_burst_ticks: u16,
    #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
    tuning_stream: bool,
    #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
    active_sample_ticks: u8,
    #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
    idle_slice_count: u8,
}

impl MonitorState {
    const fn new() -> Self {
        Self {
            blink_config: MonitorBlinkConfig::DEFAULT_UP_PROMPT,
            #[cfg(feature = "signal-serial-rx")]
            external_wink_active: false,
            #[cfg(feature = "signal-serial-rx")]
            wink_burst_ticks: 0,
            #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
            tuning_stream: false,
            #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
            active_sample_ticks: 0,
            #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
            idle_slice_count: 0,
        }
    }

    #[inline(always)]
    const fn wink_burst_active(&self) -> bool {
        #[cfg(feature = "signal-serial-rx")]
        {
            self.wink_burst_ticks > 0
        }
        #[cfg(not(feature = "signal-serial-rx"))]
        {
            false
        }
    }
}

#[inline(always)]
fn monitor_needs_ticks(
    hw: &hardware::ActiveHardware,
    scroll_lock: &scroll_lock::ScrollLockDriver,
    state: &MonitorState,
) -> bool {
    hw.needs_ticks() || scroll_lock.is_active() || state.wink_burst_active()
}

fn apply_hw_cmd(
    hw: &mut hardware::ActiveHardware,
    scroll_lock: &mut scroll_lock::ScrollLockDriver,
    state: &mut MonitorState,
    ctl_sink: &mut delegated::MonitorCtlSink,
    server_cid: CID,
    msg: &xous::MessageEnvelope,
) {
    #[cfg(not(feature = "signal-serial-tuning"))]
    let _ = server_cid;
    #[cfg(not(feature = "delegated-tuning"))]
    let _ = ctl_sink;

    let Some(s) = msg.body.scalar_message() else {
        return;
    };
    match HwCmd::from_usize(msg.body.id()) {
        Some(HwCmd::SetCheckActive) => {
            let active = s.arg1 != 0;
            hw.set_check_active(active);
            scroll_lock.set_check_active(active);
        }
        Some(HwCmd::SetWink) => {
            let active = s.arg1 != 0;
            #[cfg(feature = "signal-serial-rx")]
            {
                state.external_wink_active = active;
                if active {
                    state.wink_burst_ticks = 0;
                }
            }
            hw.set_wink_led(active);
            scroll_lock.set_wink(active);
        }
        Some(HwCmd::OnOutcome) => {
            if let Ok(outcome) = PresenceOutcome::try_from(s.arg1) {
                hw.on_outcome(outcome);
                scroll_lock.on_outcome(outcome);
            }
        }
        Some(HwCmd::SetBlinkConfig) => {
            let cfg = MonitorBlinkConfig {
                count: s.arg1 as u8,
                on_ms: s.arg2 as u16,
                off_ms: s.arg3 as u16,
            };
            state.blink_config = cfg;
            scroll_lock.set_config(cfg.count, cfg.on_ms, cfg.off_ms);
        }
        #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
        Some(HwCmd::SetTuningStream) => {
            state.tuning_stream = s.arg1 != 0;
            state.active_sample_ticks = 0;
            state.idle_slice_count = 0;
        }
        #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
        Some(HwCmd::SampleCapNow) => {
            if let Some((pin, raw, baseline, threshold, touched)) =
                hardware::read_captouch_sample(hw, false)
            {
                #[cfg(feature = "signal-serial-tuning")]
                signal::post_cap_sample(server_cid, true, pin, raw, baseline, threshold, touched);
                #[cfg(feature = "delegated-tuning")]
                ctl_sink.emit_cap_sample(true, pin, raw, baseline, threshold, touched);
            } else {
                #[cfg(feature = "signal-serial-tuning")]
                signal::post_cap_unavailable(server_cid);
                #[cfg(feature = "delegated-tuning")]
                ctl_sink.emit_cap_unavailable();
            }
        }
        #[cfg(feature = "signal-serial-rx")]
        Some(HwCmd::TriggerWinkBurst) => {
            scroll_lock.trigger_wink_burst();
            if !state.external_wink_active {
                hw.set_wink_led(true);
                state.wink_burst_ticks = SERIAL_WINK_BURST_TICKS;
            }
        }
        #[cfg(any(feature = "signal-serial-rx", feature = "delegated-tuning"))]
        Some(HwCmd::SetCaptouchConfig) => {
            let (thr, deb) = hardware::clamp_captouch_config(s.arg1, s.arg2);
            hardware::set_captouch_config(hw, thr, deb);
        }
        #[cfg(feature = "signal-serial-rx")]
        Some(HwCmd::SetLedDim) => {
            hardware::set_led_dim(hw, s.arg1 != 0);
        }
        None => {
            log::warn!(
                "dabaoski-presence-svc: monitor ignoring unknown cmd {}",
                msg.body.id()
            );
        }
    }
}

struct MonitorContext {
    server_sid: SID,
    cmd_sid: SID,
}

fn hardware_monitor_thread(ctx_ptr: usize) {
    // SAFETY: `ctx_ptr` was created once by `Box::into_raw` in `spawn_hardware_monitor`.
    let MonitorContext {
        server_sid,
        cmd_sid,
    } = *unsafe { Box::from_raw(ctx_ptr as *mut MonitorContext) };

    let mut hw: hardware::ActiveHardware = hardware::init_hardware();
    let mut scroll_lock = scroll_lock::ScrollLockDriver::new();
    let server_cid =
        xous::connect(server_sid).expect("failed to connect monitor thread to server SID");
    let tt = ticktimer::Ticktimer::new().expect("failed to connect to ticktimer");
    let mut monitor = MonitorState::new();
    let mut ctl_sink = delegated::MonitorCtlSink::new();

    #[cfg(feature = "signal-serial-status")]
    hardware::report_init_status(&hw, server_cid);
    #[cfg(feature = "delegated-io")]
    hardware::report_delegated_init(&hw, &mut ctl_sink);

    loop {
        // Sleep completely idle while no check, wink, LED/Scroll-Lock animation,
        // or idle captouch tuning stream is active.
        if !monitor_needs_ticks(&hw, &scroll_lock, &monitor) {
            #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
            if monitor.tuning_stream {
                while let Ok(Some(msg)) = xous::try_receive_message(cmd_sid) {
                    apply_hw_cmd(
                        &mut hw,
                        &mut scroll_lock,
                        &mut monitor,
                        &mut ctl_sink,
                        server_cid,
                        &msg,
                    );
                }
                if monitor_needs_ticks(&hw, &scroll_lock, &monitor) || !monitor.tuning_stream {
                    continue;
                }
                let _ = tt.sleep_ms(IDLE_TUNING_SLICE_MS);
                monitor.idle_slice_count = monitor.idle_slice_count.wrapping_add(1);
                if monitor.idle_slice_count >= IDLE_TUNING_SLICES_PER_SAMPLE {
                    monitor.idle_slice_count = 0;
                    if let Some((pin, raw, baseline, threshold, touched)) =
                        hardware::read_captouch_sample(&mut hw, false)
                    {
                        #[cfg(feature = "signal-serial-tuning")]
                        signal::post_cap_sample(
                            server_cid, false, pin, raw, baseline, threshold, touched,
                        );
                        #[cfg(feature = "delegated-tuning")]
                        ctl_sink.emit_cap_sample(false, pin, raw, baseline, threshold, touched);
                    }
                }
                continue;
            }

            match xous::receive_message(cmd_sid) {
                Ok(msg) => apply_hw_cmd(
                    &mut hw,
                    &mut scroll_lock,
                    &mut monitor,
                    &mut ctl_sink,
                    server_cid,
                    &msg,
                ),
                Err(err) => {
                    log::warn!("dabaoski-presence-svc: monitor receive_message error: {err:?}");
                    continue;
                }
            }
        }

        // Active loop: drain pending control updates, tick every 20 ms, and
        // forward resolved physical outcomes back to the main server SID.
        while monitor_needs_ticks(&hw, &scroll_lock, &monitor) {
            while let Ok(Some(msg)) = xous::try_receive_message(cmd_sid) {
                apply_hw_cmd(
                    &mut hw,
                    &mut scroll_lock,
                    &mut monitor,
                    &mut ctl_sink,
                    server_cid,
                    &msg,
                );
            }
            if !monitor_needs_ticks(&hw, &scroll_lock, &monitor) {
                break;
            }

            let _ = tt.sleep_ms(MONITOR_TICK_MS);

            // Re-drain control messages after sleeping so an EndCheck arriving
            // during the 20 ms slice disarms before sampling.
            while let Ok(Some(msg)) = xous::try_receive_message(cmd_sid) {
                apply_hw_cmd(
                    &mut hw,
                    &mut scroll_lock,
                    &mut monitor,
                    &mut ctl_sink,
                    server_cid,
                    &msg,
                );
            }
            if !monitor_needs_ticks(&hw, &scroll_lock, &monitor) {
                break;
            }

            scroll_lock.tick();

            #[cfg(feature = "signal-serial-rx")]
            if monitor.wink_burst_ticks > 0 {
                monitor.wink_burst_ticks -= 1;
                if monitor.wink_burst_ticks == 0 && !monitor.external_wink_active {
                    hw.set_wink_led(false);
                }
            }

            let outcome = if hw.needs_ticks() {
                hw.tick()
            } else {
                PresenceOutcome::Pending
            };

            #[cfg(any(feature = "signal-serial-tuning", feature = "delegated-tuning"))]
            if monitor.tuning_stream {
                monitor.active_sample_ticks = monitor.active_sample_ticks.wrapping_add(1);
                if monitor.active_sample_ticks >= ACTIVE_CAP_SAMPLE_TICKS {
                    monitor.active_sample_ticks = 0;
                    if let Some((pin, raw, baseline, threshold, touched)) =
                        hardware::read_captouch_sample(&mut hw, true)
                    {
                        #[cfg(feature = "signal-serial-tuning")]
                        signal::post_cap_sample(
                            server_cid, false, pin, raw, baseline, threshold, touched,
                        );
                        #[cfg(feature = "delegated-tuning")]
                        ctl_sink.emit_cap_sample(false, pin, raw, baseline, threshold, touched);
                    }
                }
            }

            if outcome != PresenceOutcome::Pending {
                let ev = PresenceEvent::new(outcome);
                let msg = Message::new_scalar(PRESENCE_EVENT_OPCODE, ev.to_scalar_arg(), 0, 0, 0);
                if let Err(err) = xous::try_send_message(server_cid, msg) {
                    log::warn!(
                        "dabaoski-presence-svc: monitor failed to post {ev:?} to server: {err:?}"
                    );
                }
            }
        }
    }
}

/// Spawn the isolated hardware monitor thread using native Xous `create_thread_1`
/// (avoiding `std::thread::spawn`'s ~38 KiB `std::env`/`HashMap` overhead while
/// keeping `!Send` BIO CSR handles local to the monitor thread).
fn spawn_hardware_monitor(server_sid: SID) -> CID {
    let cmd_sid = xous::create_server().expect("failed to create hw monitor command server");
    let cmd_cid = xous::connect(cmd_sid).expect("failed to connect to hw monitor command server");
    let ctx_ptr = Box::into_raw(Box::new(MonitorContext {
        server_sid,
        cmd_sid,
    })) as usize;

    let _handle = xous::create_thread_1(hardware_monitor_thread, ctx_ptr)
        .expect("failed to spawn hw monitor thread");

    cmd_cid
}

/// Push a non-blocking scalar [`PresenceEvent`] to the registered client SID.
///
/// Uses `try_send_message` so a stalled or terminated client can never block
/// the hardware presence server.
fn notify_listener(listener_cid: &mut Option<CID>, event: PresenceEvent) {
    let Some(cid) = *listener_cid else {
        return;
    };
    let msg = Message::new_scalar(PRESENCE_EVENT_OPCODE, event.to_scalar_arg(), 0, 0, 0);
    match xous::try_send_message(cid, msg) {
        Ok(_) => {}
        Err(xous::Error::ServerQueueFull) => {
            log::warn!("dabaoski-presence-svc: listener event queue full, dropping {event:?}");
        }
        Err(err @ (xous::Error::ServerNotFound | xous::Error::ProcessTerminated)) => {
            log::warn!(
                "dabaoski-presence-svc: listener disconnected ({err:?}); clearing registration"
            );
            if let Some(old_cid) = listener_cid.take() {
                // SAFETY: `old_cid` was exclusively owned by this server loop.
                unsafe {
                    let _ = xous::disconnect(old_cid);
                }
            }
        }
        Err(err) => {
            log::warn!("dabaoski-presence-svc: failed to push {event:?} to listener: {err:?}");
        }
    }
}

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!(
        "dabaoski-presence-svc starting (PID {}, mode={})",
        xous::process::id(),
        hardware::MODE_NAME
    );

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");

    // Cap connections at 1 so only `dabaoski-ctap-svc` can drive presence/wink state.
    let sid = xns
        .register_name(SERVER_NAME_DABAOSKI_PRESENCE, Some(1))
        .expect("failed to register dabaoski-presence-svc");

    let hw_cmd_cid = spawn_hardware_monitor(sid);
    let mut serial = signal::SerialSignal::new(sid, hw_cmd_cid);
    serial.on_boot_ready();
    let mut delegated_io = delegated::DelegatedIo::new(&xns, hw_cmd_cid);
    delegated_io.on_boot_ready();

    let mut state = PresenceStateMachine::new(MonitorProxy::new(hw_cmd_cid));
    let mut listener_cid: Option<CID> = None;
    let mut check_resolved = false;

    loop {
        let msg = xous::receive_message(sid).expect("receive_message failed");

        // Internal serial telemetry / RX control messages (zero-cost no-op when disabled).
        if serial.handle_internal_msg(&msg) {
            if msg.body.is_blocking() {
                xous::return_scalar(msg.sender, 0).ok();
            }
            continue;
        }

        // Internal hardware monitor notification routed into the server loop.
        if msg.body.id() == PRESENCE_EVENT_OPCODE {
            if let Some(s) = msg.body.scalar_message() {
                match PresenceEvent::from_scalar(msg.body.id(), s.arg1) {
                    Some(Ok(ev)) => {
                        if let Some(notify) = state.on_hardware_event(ev.outcome) {
                            check_resolved = true;
                            match notify.outcome {
                                PresenceOutcome::Confirmed => {
                                    serial.on_up_confirmed();
                                    delegated_io.on_up_confirmed();
                                }
                                PresenceOutcome::Declined => {
                                    serial.on_up_declined();
                                    delegated_io.on_up_declined();
                                }
                                PresenceOutcome::Pending => {}
                            }
                            log::info!("dabaoski-presence-svc: hardware event -> {:?}", notify.outcome);
                            notify_listener(&mut listener_cid, notify);
                        }
                    }
                    Some(Err(raw)) => {
                        log::warn!("dabaoski-presence-svc: ignoring invalid hardware outcome {raw}");
                    }
                    None => {}
                }
            }
            if msg.body.is_blocking() {
                xous::return_scalar(msg.sender, 0).ok();
            }
            continue;
        }

        match PresenceOpcode::try_from(msg.body.id()) {
            Ok(PresenceOpcode::BeginCheck) => {
                check_resolved = false;
                serial.on_up_prompt();
                delegated_io.on_up_prompt();
                let immediate = state.begin_check();
                log::info!("dabaoski-presence-svc: BeginCheck (waiting for physical UP)");
                xous::return_scalar(msg.sender, 0).ok();
                if let Some(ev) = immediate {
                    check_resolved = true;
                    match ev.outcome {
                        PresenceOutcome::Confirmed => {
                            serial.on_up_confirmed();
                            delegated_io.on_up_confirmed();
                        }
                        PresenceOutcome::Declined => {
                            serial.on_up_declined();
                            delegated_io.on_up_declined();
                        }
                        PresenceOutcome::Pending => {}
                    }
                    notify_listener(&mut listener_cid, ev);
                }
            }
            Ok(PresenceOpcode::Poll) => {
                let outcome = state.poll();
                xous::return_scalar(msg.sender, outcome as usize).ok();
            }
            Ok(PresenceOpcode::EndCheck) => {
                if state.is_check_active() && !check_resolved {
                    serial.on_up_cancelled();
                    delegated_io.on_up_cancelled();
                }
                check_resolved = false;
                state.end_check();
                log::info!("dabaoski-presence-svc: EndCheck");
                xous::return_scalar(msg.sender, 0).ok();
            }
            Ok(PresenceOpcode::SetWink) => {
                let wink_active = msg
                    .body
                    .scalar_message()
                    .map(|s| s.arg1 != 0)
                    .unwrap_or(false);
                state.set_wink(wink_active);
                serial.on_wink(wink_active);
                delegated_io.on_wink(wink_active);
                log::info!("dabaoski-presence-svc: SetWink={wink_active}");
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, 0).ok();
                }
            }
            Ok(PresenceOpcode::RegisterListener) => {
                let Some(s) = msg.body.scalar_message() else {
                    log::warn!("dabaoski-presence-svc: RegisterListener expected scalar message");
                    if msg.body.is_blocking() {
                        xous::return_scalar(msg.sender, xous::Error::InvalidArgument as usize).ok();
                    }
                    continue;
                };
                let client_sid =
                    xous::SID::from_array(decode_sid_words([s.arg1, s.arg2, s.arg3, s.arg4]));
                let status = match xous::connect(client_sid) {
                    Ok(cid) => {
                        if let Some(old_cid) = listener_cid.replace(cid) {
                            // SAFETY: `old_cid` was exclusively owned by this server loop.
                            unsafe {
                                let _ = xous::disconnect(old_cid);
                            }
                        }
                        log::info!("dabaoski-presence-svc: registered local event listener SID");
                        0usize
                    }
                    Err(err) => {
                        log::warn!(
                            "dabaoski-presence-svc: failed to connect to listener SID: {err:?}"
                        );
                        err as usize
                    }
                };
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, status).ok();
                }
            }
            Err(unknown) => {
                log::warn!("dabaoski-presence-svc: unknown opcode {unknown}");
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, usize::MAX).ok();
                }
            }
        }
    }
}
